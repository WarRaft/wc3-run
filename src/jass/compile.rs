//! Strict JASS (what the game reads: `common.j`, `Blizzard.j`, the map's
//! `war3map.j`, parsed by jass-rs) compiled to [`vm`](super::vm)'s
//! bytecode, typed as the game's compiler types it: an integer where a
//! real is wanted made one (`I2R`), `null` of the type wanted, every
//! handle type one (the game checked the script when it compiled it).
//! `debug` statements aren't run (the game's aren't). vJASS and Zinc
//! aren't JASS: refused.

use super::vm::{Cmp, Function, Global, Native, Op, Program, Ty};
use jass_rs::ast::{BinOp, Expr, ExprKind, FunctionSig, Stmt, TopLevel, UnaryOp};
use std::collections::HashMap;
use std::rc::Rc;

/// A source of the program: its name (for errors) and text.
pub struct Source<'a> {
    pub name: &'a str,
    pub text: &'a [u8],
}

/// A script's bytes as text jass-rs reads: UTF-8 if they are, else each
/// byte a character (Latin-1), so a string's bytes come back as they were
/// ([`bytes_of`]).
fn text_of(b: &[u8]) -> (String, bool) {
    match std::str::from_utf8(b) {
        Ok(s) => (s.to_string(), false),
        Err(_) => (b.iter().map(|&c| c as char).collect(), true),
    }
}

fn bytes_of(s: &str, latin1: bool) -> Rc<[u8]> {
    if latin1 { s.chars().map(|c| c as u32 as u8).collect::<Vec<_>>().into() } else { s.as_bytes().into() }
}

#[derive(Clone)]
enum Callee {
    Function(u32),
    Native(u32),
}

struct Sig {
    params: Vec<Ty>,
    returns: Ty,
}

struct Compiler {
    types: HashMap<String, Ty>,
    callees: HashMap<String, (Callee, Sig)>,
    globals: HashMap<String, u32>,
    program: Program,
    strings: HashMap<Rc<[u8]>, u32>,
    latin1: bool,
}

/// Where a name's value is.
enum Place {
    Local(u16, Ty),
    LocalArray(u16, Ty),
    Global(u32, Ty),
    GlobalArray(u32, Ty),
}

struct Body<'a> {
    c: &'a mut Compiler,
    name: String,
    locals: Vec<(String, Ty)>,
    arrays: Vec<(String, Ty)>,
    returns: Ty,
    code: Vec<Op>,
    lines: Vec<u32>,
    line: u32,
    /// Each loop's `exitwhen` jumps to patch.
    exits: Vec<Vec<usize>>,
}

fn err(src: &str, line: usize, msg: impl std::fmt::Display) -> String {
    format!("{src}:{line}: {msg}")
}

impl Compiler {
    fn ty(&self, name: &str) -> Result<Ty, String> {
        self.types.get(name).copied().ok_or_else(|| format!("unknown type {name}"))
    }

    fn sig(&self, s: &FunctionSig) -> Result<Sig, String> {
        Ok(Sig {
            params: s.params.iter().map(|p| self.ty(&p.type_name)).collect::<Result<_, _>>()?,
            returns: match &s.returns {
                Some(t) => self.ty(t)?,
                None => Ty::Nothing,
            },
        })
    }

    fn string(&mut self, s: &str) -> u32 {
        let b = bytes_of(s, self.latin1);
        if let Some(&i) = self.strings.get(&b) {
            return i;
        }
        let i = self.program.strings.len() as u32;
        self.program.strings.push(b.clone());
        self.strings.insert(b, i);
        i
    }
}

impl Body<'_> {
    fn emit(&mut self, op: Op) -> usize {
        self.code.push(op);
        self.lines.push(self.line);
        self.code.len() - 1
    }

    fn here(&self) -> u32 {
        self.code.len() as u32
    }

    fn patch(&mut self, at: usize, to: u32) {
        self.code[at] = match self.code[at] {
            Op::Jump(_) => Op::Jump(to),
            Op::JumpIfFalse(_) => Op::JumpIfFalse(to),
            Op::JumpIfTrue(_) => Op::JumpIfTrue(to),
            Op::AndJump(_) => Op::AndJump(to),
            Op::OrJump(_) => Op::OrJump(to),
            op => unreachable!("{op:?}"),
        };
    }

    fn place(&self, name: &str) -> Result<Place, String> {
        if let Some(i) = self.locals.iter().position(|l| l.0 == name) {
            return Ok(Place::Local(i as u16, self.locals[i].1));
        }
        if let Some(i) = self.arrays.iter().position(|l| l.0 == name) {
            return Ok(Place::LocalArray(i as u16, self.arrays[i].1));
        }
        let &g = self.c.globals.get(name).ok_or_else(|| format!("unknown variable {name}"))?;
        let global = &self.c.program.globals[g as usize];
        Ok(if global.array { Place::GlobalArray(g, global.ty) } else { Place::Global(g, global.ty) })
    }

    fn callee(&self, name: &str) -> Result<(Callee, Vec<Ty>, Ty), String> {
        let (c, s) = self.c.callees.get(name).ok_or_else(|| format!("unknown function {name}"))?;
        Ok((c.clone(), s.params.clone(), s.returns))
    }

    /// An expression's type (`None`: `null`, the type wanted).
    fn type_of(&self, e: &Expr) -> Result<Option<Ty>, String> {
        Ok(Some(match &e.kind {
            ExprKind::IntLiteral(_) => Ty::Int,
            ExprKind::RealLiteral(_) => Ty::Real,
            ExprKind::StringLiteral(_) => Ty::Str,
            ExprKind::BoolLiteral(_) => Ty::Bool,
            ExprKind::Null => return Ok(None),
            ExprKind::Var(n) => match self.place(n)? {
                Place::Local(_, t) | Place::Global(_, t) => t,
                _ => return Err(format!("{n} is an array")),
            },
            ExprKind::ArrayAccess(n, _) => match self.place(n)? {
                Place::LocalArray(_, t) | Place::GlobalArray(_, t) => t,
                _ => return Err(format!("{n} isn't an array")),
            },
            ExprKind::Call(n, _) => self.callee(n)?.2,
            ExprKind::FuncRef(_) => Ty::Code,
            ExprKind::Unary(UnaryOp::Not, _) => Ty::Bool,
            ExprKind::Unary(_, x) => self.type_of(x)?.unwrap_or(Ty::Int),
            ExprKind::Binary(a, op, b) => match op {
                BinOp::Eq | BinOp::NotEq | BinOp::Gt | BinOp::Lt | BinOp::GtEq | BinOp::LtEq | BinOp::And | BinOp::Or => Ty::Bool,
                _ => {
                    let (a, b) = (self.type_of(a)?, self.type_of(b)?);
                    match (a, b) {
                        (Some(Ty::Real), _) | (_, Some(Ty::Real)) => Ty::Real,
                        (Some(Ty::Str), _) | (_, Some(Ty::Str)) => Ty::Str,
                        _ => Ty::Int,
                    }
                }
            },
            _ => return Err("vJASS isn't JASS".into()),
        }))
    }

    /// `e`'s code, its value of type `want`.
    fn expr_as(&mut self, e: &Expr, want: Ty) -> Result<(), String> {
        if matches!(e.kind, ExprKind::Null) {
            self.emit(Op::Zero(want));
            return Ok(());
        }
        let got = self.expr(e)?;
        match (got, want) {
            (Ty::Int, Ty::Real) => {
                self.emit(Op::I2R);
            }
            (a, b) if a == b => {}
            (a, b) => return Err(format!("{a:?} where {b:?} is wanted")),
        }
        Ok(())
    }

    fn expr(&mut self, e: &Expr) -> Result<Ty, String> {
        Ok(match &e.kind {
            ExprKind::IntLiteral(v) => {
                self.emit(Op::Int(*v as u32 as i32));
                Ty::Int
            }
            ExprKind::RealLiteral(v) => {
                self.emit(Op::Real((*v as f32).to_bits()));
                Ty::Real
            }
            ExprKind::StringLiteral(s) => {
                let i = self.c.string(s);
                self.emit(Op::Str(i));
                Ty::Str
            }
            ExprKind::BoolLiteral(b) => {
                self.emit(Op::Bool(*b));
                Ty::Bool
            }
            ExprKind::Null => {
                self.emit(Op::Zero(Ty::Handle));
                Ty::Handle
            }
            ExprKind::Var(n) => match self.place(n)? {
                Place::Local(i, t) => {
                    self.emit(Op::Local(i));
                    t
                }
                Place::Global(g, t) => {
                    self.emit(Op::Global(g));
                    t
                }
                _ => return Err(format!("{n} is an array")),
            },
            ExprKind::ArrayAccess(n, i) => {
                let p = self.place(n)?;
                self.expr_as(i, Ty::Int)?;
                match p {
                    Place::LocalArray(a, t) => {
                        self.emit(Op::LocalArray(a));
                        t
                    }
                    Place::GlobalArray(g, t) => {
                        self.emit(Op::GlobalArray(g));
                        t
                    }
                    _ => return Err(format!("{n} isn't an array")),
                }
            }
            ExprKind::Call(n, args) => self.call(n, args)?,
            ExprKind::FuncRef(n) => match self.c.callees.get(n.as_str()) {
                Some((Callee::Function(f), _)) => {
                    self.emit(Op::Code(*f));
                    Ty::Code
                }
                _ => return Err(format!("function {n}: not a function of the script")),
            },
            ExprKind::Unary(op, x) => {
                let t = self.type_of(x)?.unwrap_or(Ty::Int);
                match op {
                    UnaryOp::Not => {
                        self.expr_as(x, Ty::Bool)?;
                        self.emit(Op::Not);
                        Ty::Bool
                    }
                    UnaryOp::Plus => {
                        self.expr(x)?;
                        t
                    }
                    UnaryOp::Neg => {
                        self.expr(x)?;
                        match t {
                            Ty::Real => self.emit(Op::NegR),
                            Ty::Int => self.emit(Op::NegI),
                            t => return Err(format!("-{t:?}")),
                        };
                        t
                    }
                }
            }
            ExprKind::Binary(a, op, b) => self.binary(a, *op, b)?,
            _ => return Err("vJASS isn't JASS".into()),
        })
    }

    fn binary(&mut self, a: &Expr, op: BinOp, b: &Expr) -> Result<Ty, String> {
        if matches!(op, BinOp::And | BinOp::Or) {
            self.expr_as(a, Ty::Bool)?;
            let j = self.emit(if op == BinOp::And { Op::AndJump(0) } else { Op::OrJump(0) });
            self.expr_as(b, Ty::Bool)?;
            let h = self.here();
            self.patch(j, h);
            return Ok(Ty::Bool);
        }
        let (ta, tb) = (self.type_of(a)?, self.type_of(b)?);
        // Both of the one type: an integer made a real beside a real; a
        // null the other's.
        let t = match (ta, tb) {
            (Some(Ty::Real), Some(Ty::Int)) | (Some(Ty::Int), Some(Ty::Real)) => Ty::Real,
            (Some(x), _) => x,
            (None, Some(y)) => y,
            (None, None) => Ty::Handle,
        };
        self.expr_as(a, t)?;
        self.expr_as(b, t)?;
        let cmp = match t {
            Ty::Int => Cmp::Int,
            Ty::Real => Cmp::Real,
            Ty::Bool => Cmp::Bool,
            Ty::Str => Cmp::Str,
            Ty::Code => Cmp::Code,
            _ => Cmp::Handle,
        };
        let (op, ty) = match (op, t) {
            (BinOp::Add, Ty::Int) => (Op::AddI, Ty::Int),
            (BinOp::Add, Ty::Real) => (Op::AddR, Ty::Real),
            (BinOp::Add, Ty::Str) => (Op::Concat, Ty::Str),
            (BinOp::Sub, Ty::Int) => (Op::SubI, Ty::Int),
            (BinOp::Sub, Ty::Real) => (Op::SubR, Ty::Real),
            (BinOp::Mul, Ty::Int) => (Op::MulI, Ty::Int),
            (BinOp::Mul, Ty::Real) => (Op::MulR, Ty::Real),
            (BinOp::Div, Ty::Int) => (Op::DivI, Ty::Int),
            (BinOp::Div, Ty::Real) => (Op::DivR, Ty::Real),
            (BinOp::Mod, Ty::Int) => (Op::ModI, Ty::Int),
            (BinOp::Eq, _) => (Op::Eq(cmp), Ty::Bool),
            (BinOp::NotEq, _) => (Op::Ne(cmp), Ty::Bool),
            (BinOp::Lt, Ty::Int) => (Op::LtI, Ty::Bool),
            (BinOp::LtEq, Ty::Int) => (Op::LeI, Ty::Bool),
            (BinOp::Gt, Ty::Int) => (Op::GtI, Ty::Bool),
            (BinOp::GtEq, Ty::Int) => (Op::GeI, Ty::Bool),
            (BinOp::Lt, Ty::Real) => (Op::LtR, Ty::Bool),
            (BinOp::LtEq, Ty::Real) => (Op::LeR, Ty::Bool),
            (BinOp::Gt, Ty::Real) => (Op::GtR, Ty::Bool),
            (BinOp::GtEq, Ty::Real) => (Op::GeR, Ty::Bool),
            (op, t) => return Err(format!("{op:?} of {t:?}")),
        };
        self.emit(op);
        Ok(ty)
    }

    fn call(&mut self, name: &str, args: &[Expr]) -> Result<Ty, String> {
        let (callee, params, returns) = self.callee(name)?;
        if params.len() != args.len() {
            return Err(format!("{name} takes {} arguments, given {}", params.len(), args.len()));
        }
        for (a, &t) in args.iter().zip(&params) {
            self.expr_as(a, t)?;
        }
        self.emit(match callee {
            Callee::Function(f) => Op::Call(f),
            Callee::Native(n) => Op::Native(n),
        });
        Ok(returns)
    }

    fn set(&mut self, name: &str, index: Option<&Expr>, value: &Expr) -> Result<(), String> {
        match (self.place(name)?, index) {
            (Place::Local(i, t), None) => {
                self.expr_as(value, t)?;
                self.emit(Op::SetLocal(i));
            }
            (Place::Global(g, t), None) => {
                self.expr_as(value, t)?;
                self.emit(Op::SetGlobal(g));
            }
            (Place::LocalArray(a, t), Some(i)) => {
                self.expr_as(i, Ty::Int)?;
                self.expr_as(value, t)?;
                self.emit(Op::SetLocalArray(a));
            }
            (Place::GlobalArray(g, t), Some(i)) => {
                self.expr_as(i, Ty::Int)?;
                self.expr_as(value, t)?;
                self.emit(Op::SetGlobalArray(g));
            }
            _ => return Err(format!("set {name}: an array and its index don't match")),
        }
        Ok(())
    }

    fn stmts(&mut self, body: &[Stmt]) -> Result<(), String> {
        for s in body {
            self.stmt(s)?;
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> Result<(), String> {
        self.line = s.line() as u32;
        match s {
            Stmt::Local { type_name, is_array, name, initializer, .. } => {
                let t = self.c.ty(type_name)?;
                if *is_array {
                    self.arrays.push((name.clone(), t));
                } else {
                    self.locals.push((name.clone(), t));
                    if let Some(e) = initializer {
                        self.set(name, None, e)?;
                    }
                }
            }
            Stmt::Set { name, index, op: None, value, .. } => self.set(name, index.as_ref(), value)?,
            Stmt::Call { name, args, .. } => {
                if self.call(name, args)? != Ty::Nothing {
                    self.emit(Op::Pop);
                }
            }
            Stmt::If { branches, else_branch, .. } => {
                let mut ends = Vec::new();
                for (cond, body) in branches {
                    self.expr_as(cond, Ty::Bool)?;
                    let skip = self.emit(Op::JumpIfFalse(0));
                    self.stmts(body)?;
                    ends.push(self.emit(Op::Jump(0)));
                    let h = self.here();
                    self.patch(skip, h);
                }
                if let Some(body) = else_branch {
                    self.stmts(body)?;
                }
                let h = self.here();
                for j in ends {
                    self.patch(j, h);
                }
            }
            Stmt::Loop { body, .. } => {
                let start = self.here();
                self.exits.push(Vec::new());
                self.stmts(body)?;
                self.emit(Op::Jump(start));
                let h = self.here();
                for j in self.exits.pop().unwrap_or_default() {
                    self.patch(j, h);
                }
            }
            Stmt::ExitWhen { cond, .. } => {
                self.expr_as(cond, Ty::Bool)?;
                let j = self.emit(Op::JumpIfTrue(0));
                self.exits.last_mut().ok_or("exitwhen outside a loop")?.push(j);
            }
            Stmt::Return { value, .. } => {
                match (value, self.returns) {
                    (Some(v), t) if t != Ty::Nothing => {
                        self.expr_as(v, t)?;
                        self.emit(Op::ReturnValue);
                    }
                    (None, _) => {
                        self.emit(Op::Return);
                    }
                    (Some(_), _) => return Err("a value returned from a function returning nothing".into()),
                };
            }
            Stmt::Debug { .. } => {}
            _ => return Err("vJASS isn't JASS".into()),
        }
        Ok(())
    }

    /// The function's end: its type's zero if it returns a value (the game
    /// gives what was last computed).
    fn end(&mut self) {
        if self.returns == Ty::Nothing {
            self.emit(Op::Return);
        } else {
            self.emit(Op::Zero(self.returns));
            self.emit(Op::ReturnValue);
        }
    }
}

/// The sources compiled into one program, in their order (`common.j`,
/// `Blizzard.j`, `war3map.j`).
pub fn compile(sources: &[Source]) -> Result<Program, String> {
    let mut c = Compiler {
        types: HashMap::from([
            ("integer".into(), Ty::Int),
            ("real".into(), Ty::Real),
            ("boolean".into(), Ty::Bool),
            ("string".into(), Ty::Str),
            ("code".into(), Ty::Code),
            ("handle".into(), Ty::Handle),
        ]),
        callees: HashMap::new(),
        globals: HashMap::new(),
        program: Program::default(),
        strings: HashMap::new(),
        latin1: false,
    };
    let mut parsed = Vec::new();
    for s in sources {
        let (text, latin1) = text_of(s.text);
        let p = jass_rs::parse(&text).map_err(|e| format!("{}:{}:{}: {}", s.name, e.line, e.col, e.message))?;
        parsed.push((s.name, p, latin1));
    }
    // Every name first: types, natives, functions, globals.
    for (src, p, _) in &parsed {
        for item in &p.items {
            match item {
                TopLevel::TypeDef { name, .. } => {
                    c.types.insert(name.clone(), Ty::Handle);
                }
                TopLevel::Native(s) => {
                    let sig = c.sig(s).map_err(|e| err(src, s.line, e))?;
                    let n = c.program.natives.len() as u32;
                    c.program.natives.push(Native { name: s.name.clone(), params: sig.params.clone(), returns: sig.returns });
                    c.callees.insert(s.name.clone(), (Callee::Native(n), sig));
                }
                TopLevel::Function(f) => {
                    let sig = c.sig(&f.sig).map_err(|e| err(src, f.sig.line, e))?;
                    let i = c.program.functions.len() as u32;
                    c.program.functions.push(Function {
                        name: f.sig.name.clone(),
                        params: sig.params.clone(),
                        returns: sig.returns,
                        locals: Vec::new(),
                        arrays: Vec::new(),
                        code: Vec::new(),
                        lines: Vec::new(),
                    });
                    c.callees.insert(f.sig.name.clone(), (Callee::Function(i), sig));
                }
                TopLevel::Globals(gs) => {
                    for g in gs {
                        let ty = c.ty(&g.type_name).map_err(|e| err(src, g.line, e))?;
                        c.globals.insert(g.name.clone(), c.program.globals.len() as u32);
                        c.program.globals.push(Global { name: g.name.clone(), ty, array: g.is_array });
                    }
                }
                TopLevel::Global(_) | TopLevel::Stmt(_) => {}
                _ => return Err(err(src, item.line(), "vJASS isn't JASS")),
            }
        }
    }
    // The globals' values, in their order: one function.
    let init = c.program.functions.len() as u32;
    c.program.init = init;
    let mut b = Body { c: &mut c, name: "<globals>".into(), locals: Vec::new(), arrays: Vec::new(), returns: Ty::Nothing, code: Vec::new(), lines: Vec::new(), line: 0, exits: Vec::new() };
    for (src, p, latin1) in &parsed {
        b.c.latin1 = *latin1;
        for item in &p.items {
            if let TopLevel::Globals(gs) = item {
                for g in gs {
                    if let Some(e) = &g.initializer {
                        b.line = g.line as u32;
                        b.set(&g.name, None, e).map_err(|e| err(src, g.line, e))?;
                    }
                }
            }
        }
    }
    b.end();
    let (code, lines) = (b.code, b.lines);
    c.program.functions.push(Function { name: "<globals>".into(), params: Vec::new(), returns: Ty::Nothing, locals: Vec::new(), arrays: Vec::new(), code, lines });
    // The functions' bodies.
    let mut i = 0;
    for (src, p, latin1) in &parsed {
        c.latin1 = *latin1;
        for item in &p.items {
            let TopLevel::Function(f) = item else { continue };
            let func = &c.program.functions[i];
            let (params, returns) = (func.params.clone(), func.returns);
            let locals = f.sig.params.iter().map(|p| p.name.clone()).zip(params).collect();
            let mut b = Body { c: &mut c, name: f.sig.name.clone(), locals, arrays: Vec::new(), returns, code: Vec::new(), lines: Vec::new(), line: f.sig.line as u32, exits: Vec::new() };
            b.stmts(&f.body).map_err(|e| err(src, b.line as usize, format!("{}: {e}", b.name)))?;
            b.end();
            let (locals, arrays, code, lines) = (b.locals, b.arrays, b.code, b.lines);
            let func = &mut c.program.functions[i];
            func.locals = locals.into_iter().map(|l| l.1).collect();
            func.arrays = arrays.into_iter().map(|l| l.1).collect();
            func.code = code;
            func.lines = lines;
            i += 1;
        }
    }
    Ok(c.program)
}
