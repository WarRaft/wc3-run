//! The VM: a program's bytecode run with explicit frames, so a thread
//! that waits (a native's sleep) is kept as it is and goes on later. The
//! game is reached through [`Host`]; nothing here knows Game.dll.
//!
//! What it does is the game's interpreter's (Game.dll 1.26a, `Interpret`
//! at 0x6F45E9D0, its handlers read one by one): integers wrap; reals are
//! the game's softfloat ([`Reals`]); `==` of reals is a difference under
//! 0.001, `!=` their bits; an integer or real divided by zero ends the
//! thread (code 7); a variable read before it's set ends it (code 6);
//! `not` is "not above zero"; handles held by variables, arrays and
//! parameters are counted (set: the old one let go, the new one held, if
//! they differ), and when a function returns only its parameters let go
//! (the game's leak of locals, kept).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A string's bytes (the game's are bytes, not UTF-8 text); `None` the
/// null string.
pub type Str = Option<Rc<[u8]>>;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i32),
    /// Its bits.
    Real(u32),
    Bool(bool),
    Str(Str),
    /// Its id; 0 null.
    Handle(u32),
    /// A function of the program; `None` null.
    Code(Option<u32>),
    /// A variable not set yet.
    Unset,
}

impl Value {
    /// The value the game keeps (a register's, a variable's) where a
    /// change is decided: the same of two means nothing changed.
    fn raw(&self) -> Option<u32> {
        match *self {
            Value::Handle(h) => Some(h),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Int,
    Real,
    Bool,
    Str,
    Code,
    Handle,
    /// `nothing`.
    Nothing,
}

impl Ty {
    /// An array's element before it's set; a `null` of the type.
    pub fn zero(self) -> Value {
        match self {
            Ty::Int => Value::Int(0),
            Ty::Real => Value::Real(0),
            Ty::Bool => Value::Bool(false),
            Ty::Str => Value::Str(None),
            Ty::Code => Value::Code(None),
            Ty::Handle => Value::Handle(0),
            Ty::Nothing => Value::Unset,
        }
    }
}

/// What `==` and `!=` compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Int,
    Real,
    Bool,
    Str,
    Handle,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Int(i32),
    Real(u32),
    Bool(bool),
    /// A string of the program's.
    Str(u32),
    Zero(Ty),
    Code(u32),
    Local(u16),
    SetLocal(u16),
    Global(u32),
    SetGlobal(u32),
    /// The index on the stack (the value after it for a set).
    LocalArray(u16),
    SetLocalArray(u16),
    GlobalArray(u32),
    SetGlobalArray(u32),
    I2R,
    AddI,
    AddR,
    Concat,
    SubI,
    SubR,
    MulI,
    MulR,
    DivI,
    DivR,
    ModI,
    NegI,
    NegR,
    Not,
    Eq(Cmp),
    Ne(Cmp),
    LtI,
    LeI,
    GtI,
    GeI,
    LtR,
    LeR,
    GtR,
    GeR,
    Jump(u32),
    JumpIfFalse(u32),
    JumpIfTrue(u32),
    /// `and`: false left on the stack and a jump, else it's dropped.
    AndJump(u32),
    /// `or`: true left on the stack and a jump, else it's dropped.
    OrJump(u32),
    Call(u32),
    Native(u32),
    Pop,
    Return,
    ReturnValue,
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub params: Vec<Ty>,
    pub returns: Ty,
    /// Every local's type, the parameters first.
    pub locals: Vec<Ty>,
    /// Local arrays' element types.
    pub arrays: Vec<Ty>,
    pub code: Vec<Op>,
    /// Each op's source line (1-based; 0 none).
    pub lines: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct Native {
    pub name: String,
    pub params: Vec<Ty>,
    pub returns: Ty,
}

#[derive(Debug, Clone)]
pub struct Global {
    pub name: String,
    pub ty: Ty,
    pub array: bool,
}

#[derive(Debug, Default)]
pub struct Program {
    pub functions: Vec<Function>,
    pub natives: Vec<Native>,
    pub globals: Vec<Global>,
    pub strings: Vec<Rc<[u8]>>,
    /// The function setting the globals that have a value (in their
    /// order).
    pub init: u32,
}

impl Program {
    pub fn function(&self, name: &str) -> Option<u32> {
        self.functions.iter().position(|f| f.name == name).map(|i| i as u32)
    }
}

/// The game's arithmetic of reals (bits in, bits out).
#[derive(Clone, Copy)]
pub struct Reals {
    pub add: fn(u32, u32) -> u32,
    pub sub: fn(u32, u32) -> u32,
    pub mul: fn(u32, u32) -> u32,
    pub div: fn(u32, u32) -> u32,
    pub from_int: fn(u32) -> u32,
}

/// IEEE single precision (tests; the game's are softfloat's).
pub const IEEE: Reals = Reals {
    add: |a, b| (f32::from_bits(a) + f32::from_bits(b)).to_bits(),
    sub: |a, b| (f32::from_bits(a) - f32::from_bits(b)).to_bits(),
    mul: |a, b| (f32::from_bits(a) * f32::from_bits(b)).to_bits(),
    div: |a, b| (f32::from_bits(a) / f32::from_bits(b)).to_bits(),
    from_int: |v| (v as i32 as f32).to_bits(),
};

/// The game's arrays: 8192 elements (JASS_MAX_ARRAY_SIZE), each read
/// before it's set its type's zero; past the end read as zero, set not.
pub const ARRAY_SIZE: i32 = 8192;

#[derive(Debug, Clone)]
pub struct Array {
    elems: Vec<Value>,
    ty: Ty,
}

impl Array {
    pub fn new(ty: Ty) -> Self {
        Array { elems: Vec::new(), ty }
    }

    pub fn get(&self, i: i32) -> Value {
        if i < 0 {
            return self.ty.zero();
        }
        self.elems.get(i as usize).cloned().unwrap_or_else(|| self.ty.zero())
    }

    /// The value it held, if it was set.
    fn set(&mut self, i: i32, v: Value) -> Option<Value> {
        if !(0..ARRAY_SIZE).contains(&i) {
            return None;
        }
        let i = i as usize;
        if self.elems.len() <= i {
            self.elems.resize(i + 1, self.ty.zero());
        }
        Some(std::mem::replace(&mut self.elems[i], v))
    }
}

/// Why a native stops the thread after it returns.
#[derive(Debug, Clone, PartialEq)]
pub enum Stop {
    /// It waits (TriggerSleepAction ...): the thread goes on later, the
    /// native's value had.
    Sleep(Value),
    /// The thread ends.
    Abort,
}

/// The game, as the VM sees it.
pub trait Host {
    /// Native `n` of the program called with `args` (each of its
    /// parameter's type); its value of its type (`Unset` for nothing).
    fn native(&mut self, vm: &Vm, n: u32, args: Vec<Value>) -> Result<Value, Stop>;
    /// A handle held (`true`) or let go by a variable.
    fn handle(&mut self, id: u32, hold: bool);
    /// A global that isn't an array changed (the game tells it on, for
    /// TriggerRegisterVariableEvent).
    fn global_changed(&mut self, _vm: &Vm, _g: u32, _v: &Value) {}
}

/// Why a thread ended without its function's value.
#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    /// Code 6: a variable read before it was set.
    Unset { function: String, line: u32 },
    /// Code 7: divided by zero.
    DivisionByZero { function: String, line: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Its function returned (`Unset` for nothing): code 1.
    Done(Value),
    /// Waiting: code 3; [`Vm::run`] the thread again to go on.
    Slept,
    /// Its operations' limit reached: code 2.
    Limit,
    /// A native ended it: code 4.
    Aborted,
    Fault(Fault),
}

#[derive(Debug)]
struct Frame {
    function: u32,
    pc: u32,
    locals: Vec<Value>,
    arrays: Vec<Array>,
}

/// A thread: its calls and what they compute.
#[derive(Debug, Default)]
pub struct Thread {
    frames: Vec<Frame>,
    stack: Vec<Value>,
}

impl Thread {
    pub fn function(&self) -> Option<u32> {
        self.frames.first().map(|f| f.function)
    }
}

/// A program's run: its globals. Shared by its threads; borrowed only
/// between natives (a native may run the script again: a callback).
pub struct Vm {
    pub program: Rc<Program>,
    pub reals: Reals,
    globals: RefCell<Vec<Value>>,
    arrays: RefCell<Vec<Array>>,
    /// Global index → its array's or value's index.
    slots: Vec<u32>,
    pub initialized: Cell<bool>,
}

fn hold(host: &mut dyn Host, ty: Ty, old: &Value, new: &Value) {
    if ty != Ty::Handle {
        return;
    }
    let (o, n) = (old.raw().unwrap_or(0), new.raw().unwrap_or(0));
    if o != n {
        if o != 0 {
            host.handle(o, false);
        }
        if n != 0 {
            host.handle(n, true);
        }
    }
}

fn truth(v: &Value) -> bool {
    match *v {
        Value::Bool(b) => b,
        Value::Int(i) => i != 0,
        Value::Handle(h) => h != 0,
        _ => false,
    }
}

impl Vm {
    pub fn new(program: Rc<Program>, reals: Reals) -> Self {
        let (mut values, mut arrays, mut slots) = (Vec::new(), Vec::new(), Vec::new());
        for g in &program.globals {
            if g.array {
                slots.push(arrays.len() as u32);
                arrays.push(Array::new(g.ty));
            } else {
                slots.push(values.len() as u32);
                values.push(Value::Unset);
            }
        }
        Vm { program, reals, globals: RefCell::new(values), arrays: RefCell::new(arrays), slots, initialized: Cell::new(false) }
    }

    /// A global's value (`Unset` before it's set).
    pub fn global(&self, g: u32) -> Value {
        self.globals.borrow()[self.slots[g as usize] as usize].clone()
    }

    pub fn global_element(&self, g: u32, i: i32) -> Value {
        self.arrays.borrow()[self.slots[g as usize] as usize].get(i)
    }

    /// A thread to call function `f` with `args` (its parameters' types),
    /// held as parameters are.
    pub fn thread(&self, f: u32, args: Vec<Value>, host: &mut dyn Host) -> Thread {
        let mut t = Thread::default();
        self.enter(&mut t, f, args, host);
        t
    }

    fn enter(&self, t: &mut Thread, f: u32, args: Vec<Value>, host: &mut dyn Host) {
        let func = &self.program.functions[f as usize];
        let mut locals = args;
        for (v, &ty) in locals.iter().zip(&func.params) {
            hold(host, ty, &Value::Handle(0), v);
        }
        locals.resize(func.locals.len(), Value::Unset);
        let arrays = func.arrays.iter().map(|&ty| Array::new(ty)).collect();
        t.frames.push(Frame { function: f, pc: 0, locals, arrays });
    }

    /// Runs `t` until it ends or waits, at most `limit` operations.
    pub fn run(&self, t: &mut Thread, host: &mut dyn Host, limit: u32) -> Outcome {
        let program = self.program.clone();
        let mut count = 0u32;
        loop {
            if count >= limit {
                return Outcome::Limit;
            }
            count += 1;
            let Some(frame) = t.frames.last_mut() else { return Outcome::Done(Value::Unset) };
            let func = &program.functions[frame.function as usize];
            let pc = frame.pc as usize;
            frame.pc += 1;
            let op = func.code[pc];
            let fault = |unset: bool| {
                let (function, line) = (func.name.clone(), func.lines.get(pc).copied().unwrap_or(0));
                Outcome::Fault(if unset { Fault::Unset { function, line } } else { Fault::DivisionByZero { function, line } })
            };
            let s = &mut t.stack;
            macro_rules! pop {
                () => {
                    s.pop().expect("the stack")
                };
            }
            macro_rules! int {
                () => {
                    match pop!() {
                        Value::Int(i) => i,
                        v => panic!("an integer, not {v:?}"),
                    }
                };
            }
            macro_rules! real {
                () => {
                    match pop!() {
                        Value::Real(r) => r,
                        v => panic!("a real, not {v:?}"),
                    }
                };
            }
            match op {
                Op::Int(i) => s.push(Value::Int(i)),
                Op::Real(r) => s.push(Value::Real(r)),
                Op::Bool(b) => s.push(Value::Bool(b)),
                Op::Str(i) => s.push(Value::Str(Some(program.strings[i as usize].clone()))),
                Op::Zero(ty) => s.push(ty.zero()),
                Op::Code(f) => s.push(Value::Code(Some(f))),
                Op::Local(i) => {
                    let v = frame.locals[i as usize].clone();
                    if v == Value::Unset {
                        return fault(true);
                    }
                    s.push(v);
                }
                Op::SetLocal(i) => {
                    let v = pop!();
                    let old = std::mem::replace(&mut frame.locals[i as usize], v.clone());
                    hold(host, func.locals[i as usize], &old, &v);
                }
                Op::Global(g) => {
                    let v = self.global(g);
                    if v == Value::Unset {
                        return fault(true);
                    }
                    s.push(v);
                }
                Op::SetGlobal(g) => {
                    let v = pop!();
                    let old = std::mem::replace(&mut self.globals.borrow_mut()[self.slots[g as usize] as usize], v.clone());
                    hold(host, program.globals[g as usize].ty, &old, &v);
                    if old != v {
                        host.global_changed(self, g, &v);
                    }
                }
                Op::LocalArray(a) => {
                    let i = int!();
                    s.push(frame.arrays[a as usize].get(i));
                }
                Op::SetLocalArray(a) => {
                    let v = pop!();
                    let i = int!();
                    let array = &mut frame.arrays[a as usize];
                    let ty = array.ty;
                    if let Some(old) = array.set(i, v.clone()) {
                        hold(host, ty, &old, &v);
                    }
                }
                Op::GlobalArray(g) => {
                    let i = int!();
                    s.push(self.global_element(g, i));
                }
                Op::SetGlobalArray(g) => {
                    let v = pop!();
                    let i = int!();
                    let old = self.arrays.borrow_mut()[self.slots[g as usize] as usize].set(i, v.clone());
                    if let Some(old) = old {
                        hold(host, program.globals[g as usize].ty, &old, &v);
                    }
                }
                Op::I2R => {
                    let i = int!();
                    s.push(Value::Real((self.reals.from_int)(i as u32)));
                }
                Op::AddI | Op::SubI | Op::MulI | Op::DivI | Op::ModI => {
                    let b = int!();
                    let a = int!();
                    let r = match op {
                        Op::AddI => a.wrapping_add(b),
                        Op::SubI => a.wrapping_sub(b),
                        Op::MulI => a.wrapping_mul(b),
                        Op::DivI if b == 0 => return fault(false),
                        // i32::MIN / -1: the game's idiv faults (the
                        // process ends); here it wraps.
                        Op::DivI => a.wrapping_div(b),
                        _ if b == 0 => 0,
                        _ => a.wrapping_rem(b),
                    };
                    s.push(Value::Int(r));
                }
                Op::AddR | Op::SubR | Op::MulR | Op::DivR => {
                    let b = real!();
                    let a = real!();
                    let r = match op {
                        Op::AddR => (self.reals.add)(a, b),
                        Op::SubR => (self.reals.sub)(a, b),
                        Op::MulR => (self.reals.mul)(a, b),
                        _ if b & 0x7FFF_FFFF == 0 => return fault(false),
                        _ => (self.reals.div)(a, b),
                    };
                    s.push(Value::Real(r));
                }
                Op::Concat => {
                    let b = pop!();
                    let a = pop!();
                    let bytes = |v: &Value| match v {
                        Value::Str(Some(s)) => s.to_vec(),
                        _ => Vec::new(),
                    };
                    let mut r = bytes(&a);
                    r.extend(bytes(&b));
                    s.push(Value::Str(Some(r.into())));
                }
                Op::NegI => {
                    let a = int!();
                    s.push(Value::Int(a.wrapping_neg()));
                }
                Op::NegR => {
                    let a = real!();
                    s.push(Value::Real(a ^ 0x8000_0000));
                }
                Op::Not => {
                    let a = pop!();
                    s.push(Value::Bool(!truth(&a)));
                }
                Op::Eq(c) | Op::Ne(c) => {
                    let b = pop!();
                    let a = pop!();
                    let eq = matches!(op, Op::Eq(_));
                    let r = match (c, &a, &b) {
                        // ==: a difference under 0.001; !=: the bits.
                        (Cmp::Real, Value::Real(x), Value::Real(y)) if eq => {
                            let d = (self.reals.sub)(*x, *y) & 0x7FFF_FFFF;
                            f32::from_bits(d) < f32::from_bits(0x3A83_126F)
                        }
                        (Cmp::Bool, _, _) => truth(&a) == truth(&b),
                        _ => a == b,
                    };
                    s.push(Value::Bool(r == eq));
                }
                Op::LtI | Op::LeI | Op::GtI | Op::GeI => {
                    let b = int!();
                    let a = int!();
                    s.push(Value::Bool(match op {
                        Op::LtI => a < b,
                        Op::LeI => a <= b,
                        Op::GtI => a > b,
                        _ => a >= b,
                    }));
                }
                Op::LtR | Op::LeR | Op::GtR | Op::GeR => {
                    let b = f32::from_bits(real!());
                    let a = f32::from_bits(real!());
                    s.push(Value::Bool(match op {
                        Op::LtR => a < b,
                        Op::LeR => a <= b,
                        Op::GtR => a > b,
                        _ => a >= b,
                    }));
                }
                Op::Jump(to) => frame.pc = to,
                Op::JumpIfFalse(to) => {
                    if !truth(&pop!()) {
                        frame.pc = to;
                    }
                }
                Op::JumpIfTrue(to) => {
                    if truth(&pop!()) {
                        frame.pc = to;
                    }
                }
                Op::AndJump(to) | Op::OrJump(to) => {
                    let v = truth(s.last().expect("the stack"));
                    if v == matches!(op, Op::OrJump(_)) {
                        frame.pc = to;
                    } else {
                        s.pop();
                    }
                }
                Op::Pop => {
                    s.pop();
                }
                Op::Call(f) => {
                    let n = program.functions[f as usize].params.len();
                    let args = s.split_off(s.len() - n);
                    self.enter(t, f, args, host);
                }
                Op::Native(n) => {
                    let native = &program.natives[n as usize];
                    let args = s.split_off(s.len() - native.params.len());
                    let returns = native.returns;
                    match host.native(self, n, args) {
                        Ok(v) => {
                            if returns != Ty::Nothing {
                                t.stack.push(v);
                            }
                        }
                        Err(Stop::Sleep(v)) => {
                            if returns != Ty::Nothing {
                                t.stack.push(v);
                            }
                            return Outcome::Slept;
                        }
                        Err(Stop::Abort) => return Outcome::Aborted,
                    }
                }
                Op::Return | Op::ReturnValue => {
                    let v = if op == Op::ReturnValue { pop!() } else { Value::Unset };
                    let frame = t.frames.pop().expect("a frame");
                    // Only the parameters let go (the game's leak of
                    // locals).
                    for (v, &ty) in frame.locals.iter().zip(&func.params) {
                        hold(host, ty, v, &Value::Handle(0));
                    }
                    if t.frames.is_empty() {
                        return Outcome::Done(v);
                    }
                    if func.returns != Ty::Nothing {
                        t.stack.push(v);
                    }
                }
            }
        }
    }
}

/// A run's state as bytes (a saved game), read back by a VM of the same
/// program: values, arrays, threads, globals. Handles are kept as their
/// ids (the game's save keeps its handles, and what they're held by).
pub mod saved {
    use super::*;

    pub fn u32(w: &mut Vec<u8>, v: u32) {
        w.extend(v.to_le_bytes());
    }

    pub fn bytes(w: &mut Vec<u8>, b: &[u8]) {
        u32(w, b.len() as u32);
        w.extend(b);
    }

    /// What's read: a part of the bytes, gone through.
    pub struct Reader<'a>(pub &'a [u8]);

    impl<'a> Reader<'a> {
        pub fn u32(&mut self) -> Result<u32, String> {
            let (h, t) = self.0.split_at_checked(4).ok_or("the saved state ends early")?;
            self.0 = t;
            Ok(u32::from_le_bytes(h.try_into().unwrap()))
        }

        pub fn bytes(&mut self) -> Result<&'a [u8], String> {
            let n = self.u32()? as usize;
            let (h, t) = self.0.split_at_checked(n).ok_or("the saved state ends early")?;
            self.0 = t;
            Ok(h)
        }

        fn value(&mut self) -> Result<Value, String> {
            Ok(match self.u32()? {
                0 => Value::Unset,
                1 => Value::Int(self.u32()? as i32),
                2 => Value::Real(self.u32()?),
                3 => Value::Bool(self.u32()? != 0),
                4 => Value::Str(None),
                5 => Value::Str(Some(self.bytes()?.into())),
                6 => Value::Handle(self.u32()?),
                7 => Value::Code(None),
                8 => Value::Code(Some(self.u32()?)),
                t => return Err(format!("a value of kind {t}")),
            })
        }

        fn values(&mut self) -> Result<Vec<Value>, String> {
            (0..self.u32()?).map(|_| self.value()).collect()
        }

        fn array(&mut self, ty: Ty) -> Result<Array, String> {
            Ok(Array { elems: self.values()?, ty })
        }
    }

    fn value(w: &mut Vec<u8>, v: &Value) {
        match v {
            Value::Unset => u32(w, 0),
            Value::Int(i) => [1, *i as u32].iter().for_each(|&x| u32(w, x)),
            Value::Real(r) => [2, *r].iter().for_each(|&x| u32(w, x)),
            Value::Bool(b) => [3, *b as u32].iter().for_each(|&x| u32(w, x)),
            Value::Str(None) => u32(w, 4),
            Value::Str(Some(s)) => {
                u32(w, 5);
                bytes(w, s);
            }
            Value::Handle(h) => [6, *h].iter().for_each(|&x| u32(w, x)),
            Value::Code(None) => u32(w, 7),
            Value::Code(Some(f)) => [8, *f].iter().for_each(|&x| u32(w, x)),
        }
    }

    fn values(w: &mut Vec<u8>, vs: &[Value]) {
        u32(w, vs.len() as u32);
        vs.iter().for_each(|v| value(w, v));
    }

    impl Thread {
        pub fn save(&self, w: &mut Vec<u8>) {
            u32(w, self.frames.len() as u32);
            for f in &self.frames {
                u32(w, f.function);
                u32(w, f.pc);
                values(w, &f.locals);
                u32(w, f.arrays.len() as u32);
                f.arrays.iter().for_each(|a| values(w, &a.elems));
            }
            values(w, &self.stack);
        }

        pub fn load(r: &mut Reader, program: &Program) -> Result<Thread, String> {
            let mut frames = Vec::new();
            for _ in 0..r.u32()? {
                let function = r.u32()?;
                let func = program.functions.get(function as usize).ok_or("a function the program hasn't")?;
                let pc = r.u32()?;
                if pc as usize >= func.code.len() {
                    return Err(format!("{} has no operation {pc}", func.name));
                }
                let locals = r.values()?;
                let n = r.u32()? as usize;
                if n != func.arrays.len() || locals.len() != func.locals.len() {
                    return Err(format!("{}'s locals aren't those saved", func.name));
                }
                let arrays = func.arrays.iter().map(|&ty| r.array(ty)).collect::<Result<_, _>>()?;
                frames.push(Frame { function, pc, locals, arrays });
            }
            Ok(Thread { frames, stack: r.values()? })
        }
    }

    impl Vm {
        /// Its globals (set or not) and arrays.
        pub fn save(&self, w: &mut Vec<u8>) {
            u32(w, self.initialized.get() as u32);
            values(w, &self.globals.borrow());
            let arrays = self.arrays.borrow();
            u32(w, arrays.len() as u32);
            arrays.iter().for_each(|a| values(w, &a.elems));
        }

        pub fn load(&self, r: &mut Reader) -> Result<(), String> {
            self.initialized.set(r.u32()? != 0);
            let globals = r.values()?;
            if globals.len() != self.globals.borrow().len() {
                return Err("the globals aren't those saved".into());
            }
            *self.globals.borrow_mut() = globals;
            let n = r.u32()? as usize;
            let mut arrays = self.arrays.borrow_mut();
            if n != arrays.len() {
                return Err("the global arrays aren't those saved".into());
            }
            for a in arrays.iter_mut() {
                a.elems = r.values()?;
            }
            Ok(())
        }
    }
}
