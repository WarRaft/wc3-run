//! Makes a Rust function of each site of wc3-run's op tables
//! (`src/game/*_sites.rs`, themselves read from Game.dll by
//! `tools/native_calls.py`): what `native_calls::run` does op by op,
//! written out, the jumps as Rust's own blocks and loops ("Beyond
//! Relooper", Ramsey 2022: a dominator tree walked). Each op's meaning is
//! in `src/game/native_calls.rs`.
//!
//! In a function `a c d b p s t` are EAX ECX EDX EBX EBP ESI EDI, `x` a
//! scaled index's address, `e` ESP as it came (the return address's word),
//! `fr` its locals, `top` what its pushes count from; `fa fb fs` the last
//! flags' operands and result, their kind known where they're read (`fk`
//! where it isn't one).
//!
//! The x87 is in variables (`v0` ST(0) at its start, `v7` the first
//! pushed) through a stretch of a block with no call in it, where its
//! registers are full and empty as it needs them (`fast::ready`): written
//! twice, so and one by one (`slow`).

use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;

/// (name, operands) of an op.
type Op<'a> = (&'a str, Vec<u32>);

struct Site<'a> {
    at: u32,
    /// The bytes it pops.
    pop: u32,
    ops: Vec<Op<'a>>,
}

/// The tables' lines: `    (0x6F001000, 1, 0, &[Arg(0x0, 0x0), Ret]),`.
fn parse(text: &str) -> Vec<Site<'_>> {
    let number = |s: &str| {
        let s = s.trim();
        s.strip_prefix("0x").map_or_else(|| s.parse(), |h| u32::from_str_radix(h, 16)).unwrap_or_else(|_| panic!("a number: {s}"))
    };
    text.lines()
        .filter_map(|l| {
            let (head, ops) = l.strip_prefix("    (0x")?.split_once("&[")?;
            // (at, stack words, pop, the ops)
            let mut head = head.split(',');
            let at = u32::from_str_radix(head.next()?, 16).ok()?;
            let pop = number(head.nth(1)?);
            let mut ops = ops.trim_end().trim_end_matches("]),").trim();
            let mut v = Vec::new();
            while !ops.is_empty() {
                let end = ops.find([',', '(']).unwrap_or(ops.len());
                let name = &ops[..end];
                let mut args = Vec::new();
                let mut next = end;
                if ops[end..].starts_with('(') {
                    let close = end + ops[end..].find(')').expect("an op's )");
                    args = ops[end + 1..close].split(',').map(number).collect();
                    next = close + 1;
                }
                v.push((name, args));
                ops = ops[next..].trim_start_matches([',', ' ']);
            }
            Some(Site { at, pop, ops: v })
        })
        .collect()
}

/// Ops left to the interpreted tables: other threads' atomics (`lock`), a
/// few sites.
const NOT_YET: &[&str] = &["AluMemAt", "Xadd", "Xchg", "Cmpxchg", "Cmpxchg8b"];

const REG: [&str; 8] = ["a", "c", "d", "b", "x", "p", "s", "t"];

fn r(i: u32) -> &'static str {
    REG[i as usize]
}

/// `[register + offset]`'s address.
fn plus(base: &str, o: u32) -> String {
    match o {
        0 => base.into(),
        _ if o >= 0x8000_0000 => format!("{base}.wrapping_sub({:#x})", o.wrapping_neg()),
        _ => format!("{base}.wrapping_add({o:#x})"),
    }
}

fn arg(i: u32) -> String {
    plus("e", 4 + 4 * i)
}

/// An operand of 32 bits (`val`'s kinds).
fn val(k: u32, x: u32, y: u32) -> String {
    match k {
        0 => r(x).into(),
        1 => format!("{x:#x}u32"),
        2 => format!("rd!({})", plus(r(x), y)),
        3 => format!("rd8!({})", plus(r(x), y)),
        4 => format!("rd!({})", plus("fr", y)),
        5 => format!("rd!({})", arg(y)),
        9 => format!("({} >> 8 & 0xFF)", r(x)),
        _ => format!("rd!({x:#x}u32)"),
    }
}

/// One of 16 bits.
fn w16(k: u32, x: u32, y: u32) -> String {
    match k {
        0 => format!("({} & 0xFFFF)", r(x)),
        1 => format!("{:#x}u32", x & 0xFFFF),
        _ => format!("rd16!({})", plus(r(x), y)),
    }
}

/// An x87 op's place in memory.
fn place(k: u32, x: u32, y: u32) -> String {
    match k {
        2 => plus(r(x), y),
        4 => plus("fr", y),
        8 => plus("top", y.wrapping_neg()),
        5 => arg(y),
        _ => format!("{x:#x}u32"),
    }
}

fn alu(kind: u32, a: &str, b: &str) -> String {
    match kind {
        0 => format!("{a}.wrapping_add({b})"),
        1 => format!("{a} | {b}"),
        4 => format!("{a} & {b}"),
        5 => format!("{a}.wrapping_sub({b})"),
        6 => format!("{a} ^ {b}"),
        10 => format!("{a} << ({b} & 31)"),
        11 => format!("{a} >> ({b} & 31)"),
        12 => format!("(({a} as i32) >> ({b} & 31)) as u32"),
        13 => format!("{a}.wrapping_add(1)"),
        14 => format!("{a}.wrapping_sub(1)"),
        15 => format!("{a}.wrapping_neg()"),
        17 => format!("{a}.wrapping_mul({b})"),
        19 => format!("{a}.rotate_left({b} & 31)"),
        20 => format!("{a}.rotate_right({b} & 31)"),
        _ => format!("!{a}"),
    }
}

/// What set the flags: 0 an addition, 1 a subtraction, 2 another; how wide.
type Kind = (u32, u32);

fn by(kind: u32) -> u32 {
    match kind {
        0 => 0,
        5 => 1,
        _ => 2,
    }
}

/// The kind of the flags an op leaves (none: it leaves them be).
fn sets(op: &Op) -> Option<Kind> {
    let v = &op.1;
    Some(match op.0 {
        "AluMemReg" | "AluMem" | "AluGlobal" | "AluGlobalReg" => (by(v[0]), 32),
        "AluW" => (if v[0] == 15 { 1 } else { by(v[0]) }, 16),
        "AluMemW" | "AluMemWR" => (by(v[0]), 16),
        "AluMemB" | "AluMemBR" => (by(v[0]), 8),
        "CmpW" => (1, 16),
        "TestW" => (2, 16),
        "Cmp" => (1, 32),
        "CmpB" => (1, 8),
        "Test" => (2, 32),
        "TestB" | "TestHigh" => (2, 8),
        "Alu" => match v[0] {
            16 | 19 | 20 => return None,
            15 | 18 => (1, 32),
            k => (by(k), 32),
        },
        "AluB" => match v[0] {
            16 => return None,
            15 | 18 => (1, 8),
            k => (by(k), 8),
        },
        _ => return None,
    })
}

/// Whether an op reads the flags.
fn reads(op: &Op) -> bool {
    match op.0 {
        "Jcc" | "SetCC" | "StoreCC" => true,
        "Alu" | "AluB" => matches!(op.1[0], 18 | 24 | 25),
        _ => false,
    }
}

/// How a block ends.
#[derive(Clone, Debug)]
enum End {
    Goto(usize),
    /// The condition's number, taken, not.
    If(usize, usize),
    Switch(u32, Vec<usize>),
    /// A return, a tail call: said by its last op.
    Leave,
}

/// What's known going through a block: its flags' kind, the next call's ESP
/// (`Op::Esp`, right before it).
#[derive(Clone)]
struct Now {
    kind: Option<Kind>,
    esp: Option<u32>,
}

/// What an x87 op does with the registers: those it reads, whether it
/// pushes one, the one it writes, how many it pops; whether it rounds.
struct X87 {
    reads: Vec<u32>,
    push: bool,
    writes: Option<u32>,
    pops: u32,
    rounds: bool,
}

fn x87(op: &Op) -> Option<X87> {
    let v = &op.1;
    let x = |reads: &[u32], push: bool, writes: Option<u32>, pops: u32, rounds: bool| Some(X87 { reads: reads.to_vec(), push, writes, pops, rounds });
    match op.0 {
        "FLd" | "FILd" | "FConst" => x(&[], true, None, 0, false),
        "FLdSt" => x(&[v[0]], true, None, 0, false),
        "FArith" => x(&[0], false, Some(0), 0, true),
        "FArithSt" => x(&[v[1], v[2]], false, Some(v[1]), (v[3] != 0) as u32, true),
        // (A float stored rounds, unless it's known to be one: `plan`.)
        "FSt" => x(&[0], false, None, (v[4] != 0) as u32, v[3] == 4),
        "FISt" => x(&[0], false, None, (v[4] != 0) as u32, false),
        "FStSt" => x(&[0], false, Some(v[0]), (v[1] != 0) as u32, false),
        "FCom" => x(&[0], false, None, v[4], false),
        "FComSt" => x(&[0, v[0]], false, None, v[1], false),
        "FTst" => x(&[0], false, None, 0, false),
        "FXch" => x(&[0, v[0]], false, Some(v[0]), 0, false),
        "FChs" => x(&[0], false, Some(0), 0, false),
        "FStsw" | "FLdcw" | "FStcw" => x(&[], false, None, 0, false),
        _ => None,
    }
}

/// An x87 register in a stretch, by its number from ST(0) at its start: as
/// it was, full, empty.
#[derive(Clone, Copy, PartialEq)]
enum Reg {
    Same,
    Full,
    Empty,
}

/// A stretch of x87 ops done on variables: the registers it needs full and
/// empty, those it has a variable for, whether it rounds.
struct Plan {
    full: u8,
    empty: u8,
    uses: u8,
    rounds: bool,
}

/// A stretch being written: TOP's move, each register's state and whether
/// it's been set.
struct Virt {
    d: u32,
    kind: [Reg; 8],
    dirty: u8,
}

impl Virt {
    fn new(plan: &Plan) -> Self {
        Virt { d: 0, kind: std::array::from_fn(|q| if plan.full >> q & 1 != 0 { Reg::Full } else { Reg::Same }), dirty: 0 }
    }

    fn slot(&self, i: u32) -> usize {
        (self.d + i) as usize & 7
    }

    fn set(&mut self, i: u32) {
        let q = self.slot(i);
        self.kind[q] = Reg::Full;
        self.dirty |= 1 << q;
    }

    fn pop(&mut self, n: u32) {
        for _ in 0..n {
            self.kind[self.slot(0)] = Reg::Empty;
            self.d = (self.d + 1) & 7;
        }
    }

    fn real(at: String, code: u32) -> String {
        if code == 4 { format!("fast::single({at})") } else { format!("real({at}, {code})") }
    }

    /// An op written, on the variables.
    fn op(&mut self, op: &Op) -> String {
        let v = &op.1;
        let n = |i: usize| v[i];
        let zero = self.slot(0);
        match op.0 {
            "FLd" | "FILd" | "FConst" | "FLdSt" => {
                let value = match op.0 {
                    "FConst" => format!("{}f64", n(0)),
                    "FLdSt" => format!("v{}", self.slot(n(0))),
                    _ => Self::real(place(n(0), n(1), n(2)), if op.0 == "FLd" { n(3) } else { 0x100 | n(3) }),
                };
                self.d = (self.d + 7) & 7;
                self.set(0);
                format!("v{} = {value};", self.slot(0))
            }
            "FArith" => {
                self.set(0);
                format!("let m = {}; v{zero} = fast::arith({}, v{zero}, m);", Self::real(place(n(1), n(2), n(3)), n(4)), n(0))
            }
            "FArithSt" => {
                let (a, b) = (self.slot(n(1)), self.slot(n(2)));
                self.set(n(1));
                self.pop((n(3) != 0) as u32);
                format!("v{a} = fast::arith({}, v{a}, v{b});", n(0))
            }
            "FSt" => {
                self.pop((n(4) != 0) as u32);
                format!("fast::{}({}, v{zero});", if n(3) == 4 { "to_single" } else { "to_double" }, place(n(0), n(1), n(2)))
            }
            "FISt" => {
                self.pop((n(4) != 0) as u32);
                format!("fast::to_int(&*f, {}, {}, v{zero});", place(n(0), n(1), n(2)), n(3))
            }
            "FStSt" => {
                let to = self.slot(n(0));
                self.set(n(0));
                self.pop((n(1) != 0) as u32);
                format!("v{to} = v{zero};")
            }
            "FCom" => {
                self.pop(n(4));
                format!("let m = {}; (*f).compare(v{zero}, m);", Self::real(place(n(0), n(1), n(2)), n(3)))
            }
            "FComSt" => {
                let b = self.slot(n(0));
                self.pop(n(1));
                format!("(*f).compare(v{zero}, v{b});")
            }
            "FTst" => format!("(*f).compare(v{zero}, 0.0);"),
            "FXch" => {
                let b = self.slot(n(0));
                self.set(n(0));
                self.set(0);
                format!("(v{zero}, v{b}) = (v{b}, v{zero});")
            }
            "FChs" => {
                self.set(0);
                if n(0) != 0 { format!("v{zero} = v{zero}.abs();") } else { format!("v{zero} = -v{zero};") }
            }
            "FStsw" => format!("a = low16(a, ((*f).sw & !0x3800) as u32 | (((*f).top + {}) & 7) << 11);", self.d),
            "FLdcw" => format!("(*f).cw = fpu::control(rd16!({}) as u16);", place(n(0), n(1), n(2))),
            "FStcw" => format!("wr16({}, (*f).cw as u32);", place(n(0), n(1), n(2))),
            other => unreachable!("{other}"),
        }
    }

    /// The registers put back: those set and still full, TOP, the empty bits.
    fn leave(&self, plan: &Plan) -> String {
        let mut s = String::new();
        let (mut clear, mut set) = (0u8, 0u8);
        for q in 0..8 {
            let bit = 1u8 << q;
            match self.kind[q] {
                Reg::Full => {
                    if self.dirty & bit != 0 {
                        let _ = writeln!(s, "let m = (*f).phys({q}); (*f).st[m] = v{q};");
                    }
                    if plan.full & bit == 0 {
                        clear |= bit;
                    }
                }
                Reg::Empty if plan.empty & bit == 0 => set |= bit,
                _ => {}
            }
        }
        if self.d != 0 || clear | set != 0 {
            let _ = writeln!(s, "fast::leave(&mut *f, {}, {clear:#x}, {set:#x});", self.d);
        }
        s
    }
}

/// The plan of the stretch `ops[from..]` up to `to`, and where it ends:
/// before a call, or before one that rounds after the control word's been
/// set; past its last x87 op. No plan: it would fault whatever the
/// registers (or has the control word's ops alone).
fn stretch(ops: &[Op], from: usize, to: usize) -> (usize, Option<Plan>) {
    let mut kind = [Reg::Same; 8];
    // Whether a register's value is a float's (stored as one it's itself).
    let mut float = [false; 8];
    let mut p = Plan { full: 0, empty: 0, uses: 0, rounds: false };
    let (mut d, mut end, mut good, mut set, mut any) = (0u32, from, true, false, false);
    for i in from..to {
        let op = &ops[i];
        if op.0.starts_with("Call") {
            break;
        }
        let Some(x) = x87(op) else { continue };
        let slot = |d: u32, i: u32| (d + i) as usize & 7;
        // A float's own value is stored as it is, whatever the rounding.
        let rounds = x.rounds && !(op.0 == "FSt" && float[slot(d, 0)]);
        if rounds && set {
            break;
        }
        end = i + 1;
        p.rounds |= rounds;
        set |= op.0 == "FLdcw";
        any |= x.push || !x.reads.is_empty();
        for &k in &x.reads {
            let q = slot(d, k);
            p.uses |= 1 << q;
            match kind[q] {
                Reg::Same => {
                    p.full |= 1 << q;
                    kind[q] = Reg::Full;
                }
                Reg::Full => {}
                Reg::Empty => good = false,
            }
        }
        let top = float[slot(d, 0)];
        if x.push {
            let of = match op.0 {
                "FConst" => true,
                "FLdSt" => float[slot(d, op.1[0])],
                "FLd" => op.1[3] == 4,
                _ => op.1[3] == 2,
            };
            d = (d + 7) & 7;
            let q = slot(d, 0);
            match kind[q] {
                Reg::Same => p.empty |= 1 << q,
                Reg::Empty => {}
                Reg::Full => good = false,
            }
            kind[q] = Reg::Full;
            float[q] = of;
            p.uses |= 1 << q;
        }
        if let Some(k) = x.writes {
            let q = slot(d, k);
            let was = float[q];
            kind[q] = Reg::Full;
            p.uses |= 1 << q;
            float[q] = match op.0 {
                "FArith" | "FArithSt" => false,
                "FXch" => {
                    float[slot(d, 0)] = was;
                    top
                }
                _ => top,
            };
        }
        for _ in 0..x.pops {
            kind[slot(d, 0)] = Reg::Empty;
            d = (d + 1) & 7;
        }
    }
    (end, (good && any).then_some(p))
}

/// The stretches of a block's ops worth variables: (from, to, plan).
fn stretches(ops: &[Op], from: usize, to: usize) -> Vec<(usize, usize, Plan)> {
    let mut v = Vec::new();
    let mut i = from;
    while i < to {
        if x87(&ops[i]).is_none() {
            i += 1;
            continue;
        }
        let (end, plan) = stretch(ops, i, to);
        if let Some(p) = plan {
            v.push((i, end, p));
        }
        i = end;
    }
    v
}

struct Block {
    from: usize,
    to: usize,
    end: End,
}

struct Function<'a> {
    site: &'a Site<'a>,
    numbers: &'a HashMap<u32, usize>,
    blocks: Vec<Block>,
    /// The flags' kind as each block starts (none: not one).
    kinds: Vec<Option<Kind>>,
    /// Some reader's flags are of several kinds: `fk` kept.
    mixed: bool,
    over: bool,
    /// Reverse postorder's number; the dominator tree's children; blocks
    /// come to by two ways or more; loops' starts.
    order: Vec<usize>,
    children: Vec<Vec<usize>>,
    merge: Vec<bool>,
    header: Vec<bool>,
    out: String,
}

fn blocks(ops: &[Op]) -> Vec<Block> {
    let n = ops.len();
    let mut start = vec![false; n + 1];
    start[0] = true;
    for (i, (name, v)) in ops.iter().enumerate() {
        match *name {
            "Jcc" => {
                start[v[1] as usize] = true;
                start[i + 1] = true;
            }
            "Jmp" => {
                start[v[0] as usize] = true;
                start[i + 1] = true;
            }
            "Switch" => (0..=v[1] as usize).for_each(|k| start[i + 1 + k] = true),
            "Ret" | "RetN" | "Tail" | "TailReg" | "TailGlobal" | "TailImport" | "Never" => start[i + 1] = true,
            _ => {}
        }
    }
    let starts: Vec<usize> = (0..n).filter(|&i| start[i]).collect();
    // The end of the ops: a return of what's there (`run`'s).
    let at = |i: usize| if i >= n { starts.len() } else { starts.binary_search(&i).expect("a block's start") };
    let mut v: Vec<Block> = starts
        .iter()
        .enumerate()
        .map(|(k, &from)| {
            let to = starts.get(k + 1).copied().unwrap_or(n);
            let (name, a) = &ops[to - 1];
            let end = match *name {
                "Jcc" => End::If(at(a[1] as usize), at(to)),
                "Jmp" => End::Goto(at(a[0] as usize)),
                "Switch" => End::Switch(a[0], (0..a[1] as usize).map(|i| at(to + i)).collect()),
                "Ret" | "RetN" | "Tail" | "TailReg" | "TailGlobal" | "TailImport" | "Never" => End::Leave,
                _ => End::Goto(at(to)),
            };
            Block { from, to, end }
        })
        .collect();
    v.push(Block { from: n, to: n, end: End::Leave });
    v
}

fn next(b: &Block) -> Vec<usize> {
    match &b.end {
        End::Goto(a) => vec![*a],
        End::If(a, b) => vec![*a, *b],
        End::Switch(_, v) => v.clone(),
        End::Leave => vec![],
    }
}

impl<'a> Function<'a> {
    fn new(site: &'a Site<'a>, numbers: &'a HashMap<u32, usize>) -> Self {
        let blocks = blocks(&site.ops);
        let n = blocks.len();
        let mut f = Function { site, numbers, blocks, kinds: vec![None; n], mixed: false, over: site.ops.iter().any(|o| o.0 == "SetO"), order: vec![usize::MAX; n], children: vec![Vec::new(); n], merge: vec![false; n], header: vec![false; n], out: String::new() };
        f.flags();
        f
    }

    /// The kinds of the flags each block may start with.
    fn flags(&mut self) {
        // None: not come to yet; a kind; 9: several, or the caller's.
        let several = (9, 0);
        let n = self.blocks.len();
        let mut at: Vec<Option<Kind>> = vec![None; n];
        at[0] = Some(several);
        let mut work = vec![0];
        while let Some(k) = work.pop() {
            let b = &self.blocks[k];
            let last = self.site.ops[b.from..b.to].iter().rev().find_map(sets).or(at[k]);
            for m in next(b) {
                let new = match (at[m], last) {
                    (None, l) => l,
                    (o, l) if o == l => o,
                    _ => Some(several),
                };
                if new != at[m] {
                    at[m] = new;
                    work.push(m);
                }
            }
        }
        self.kinds = at.into_iter().map(|k| k.filter(|&k| k != several)).collect();
        for (k, b) in self.blocks.iter().enumerate() {
            let mut now = self.kinds[k];
            for op in &self.site.ops[b.from..b.to] {
                self.mixed |= reads(op) && now.is_none();
                now = sets(op).or(now);
            }
        }
    }

    /// The order, the dominators, the merges and loops; false: a loop come
    /// into by two ways (not Rust's blocks').
    fn shape(&mut self) -> bool {
        let n = self.blocks.len();
        let succ: Vec<Vec<usize>> = self.blocks.iter().map(next).collect();
        let (mut post, mut seen) = (Vec::new(), vec![false; n]);
        let mut stack = vec![(0, 0)];
        seen[0] = true;
        while let Some((k, i)) = stack.pop() {
            if let Some(&m) = succ[k].get(i) {
                stack.push((k, i + 1));
                if !std::mem::replace(&mut seen[m], true) {
                    stack.push((m, 0));
                }
            } else {
                post.push(k);
            }
        }
        post.reverse();
        for (i, &k) in post.iter().enumerate() {
            self.order[k] = i;
        }
        let order = &self.order;
        let mut from: Vec<Vec<usize>> = vec![Vec::new(); n];
        for &k in &post {
            for &m in &succ[k] {
                if !from[m].contains(&k) {
                    from[m].push(k);
                }
            }
        }
        let mut idom = vec![usize::MAX; n];
        idom[0] = 0;
        loop {
            let mut changed = false;
            for &k in &post[1..] {
                let mut new = usize::MAX;
                for &p in from[k].iter().filter(|&&p| idom[p] != usize::MAX) {
                    if new == usize::MAX {
                        new = p;
                        continue;
                    }
                    let mut p = p;
                    while p != new {
                        while order[p] > order[new] {
                            p = idom[p];
                        }
                        while order[new] > order[p] {
                            new = idom[new];
                        }
                    }
                }
                if idom[k] != new {
                    idom[k] = new;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for &k in &post[1..] {
            self.children[idom[k]].push(k);
        }
        for &k in &post {
            let mut ahead = 0;
            for &p in &from[k] {
                if self.order[p] < self.order[k] {
                    ahead += 1;
                    continue;
                }
                self.header[k] = true;
                let mut d = p;
                while d != k && d != 0 {
                    d = idom[d];
                }
                if d != k {
                    return false;
                }
            }
            // (A block two of a switch's cases go to is one of its edges.)
            let several = from[k].iter().any(|&p| succ[p].iter().filter(|&&m| m == k).count() > 1);
            self.merge[k] = ahead > 1 || several;
        }
        true
    }

    fn tree(&mut self, k: usize) {
        let mut ys: Vec<usize> = self.children[k].iter().copied().filter(|&y| self.merge[y]).collect();
        // The last in the order outermost.
        ys.sort_by_key(|&y| std::cmp::Reverse(self.order[y]));
        if self.header[k] {
            let _ = write!(self.out, "'l{k}: loop {{\n");
        }
        for y in &ys {
            let _ = write!(self.out, "'b{y}: {{\n");
        }
        self.block(k);
        match self.blocks[k].end.clone() {
            End::Leave => {}
            End::Goto(to) => self.branch(k, to),
            End::If(a, b) => {
                let c = self.condition(k);
                // What's a jump alone inside, the rest after it.
                let jump = |f: &Self, m: usize| f.merge[m] || f.order[m] <= f.order[k];
                let (not, inside, after) = if jump(self, a) || !jump(self, b) { ("", a, b) } else { ("!", b, a) };
                let _ = write!(self.out, "if {not}{c} {{\n");
                self.branch(k, inside);
                self.out.push_str("}\n");
                self.branch(k, after);
            }
            End::Switch(v, to) => {
                let _ = write!(self.out, "match {} {{\n", r(v));
                for (i, m) in to.into_iter().enumerate() {
                    let _ = write!(self.out, "{i} => {{\n");
                    self.branch(k, m);
                    self.out.push_str("}\n");
                }
                self.out.push_str("_ => never(),\n}\n");
            }
        }
        for y in ys.iter().rev() {
            self.out.push_str("}\n");
            self.tree(*y);
        }
        if self.header[k] {
            self.out.push_str("}\n");
        }
    }

    fn branch(&mut self, from: usize, to: usize) {
        if self.order[to] <= self.order[from] {
            let _ = writeln!(self.out, "continue 'l{to};");
        } else if self.merge[to] {
            let _ = writeln!(self.out, "break 'b{to};");
        } else {
            self.tree(to);
        }
    }

    /// The condition a block ends by.
    fn condition(&self, k: usize) -> String {
        let b = &self.blocks[k];
        let ops = &self.site.ops[b.from..b.to];
        let kind = ops.iter().rev().find_map(sets).or(self.kinds[k]);
        self.cc(kind, ops.last().unwrap().1[0])
    }

    fn cc(&self, kind: Option<Kind>, cc: u32) -> String {
        let Some((k, bits)) = kind else { return format!("cc(fk & 3, fk >> 2, fa, fb, fs, {cc})") };
        let signed = |v: &str| if bits == 32 { format!("({v} as i32)") } else { format!("({v} as i{bits})") };
        match (k, cc) {
            (_, 4) if k != 1 => "(fs == 0)".into(),
            (_, 5) if k != 1 => "(fs != 0)".into(),
            (1, 2) => "(fa < fb)".into(),
            (1, 3) => "(fa >= fb)".into(),
            (1, 4) => "(fa == fb)".into(),
            (1, 5) => "(fa != fb)".into(),
            (1, 6) => "(fa <= fb)".into(),
            (1, 7) => "(fa > fb)".into(),
            (1, 12) => format!("({} < {})", signed("fa"), signed("fb")),
            (1, 13) => format!("({} >= {})", signed("fa"), signed("fb")),
            (1, 14) => format!("({} <= {})", signed("fa"), signed("fb")),
            (1, 15) => format!("({} > {})", signed("fa"), signed("fb")),
            (2, 8 | 12) => format!("({} < 0)", signed("fs")),
            (2, 9 | 13) => format!("({} >= 0)", signed("fs")),
            (2, 14) => format!("({} <= 0)", signed("fs")),
            (2, 15) => format!("({} > 0)", signed("fs")),
            _ => format!("cc({k}, {bits}, fa, fb, fs, {cc})"),
        }
    }

    /// The word `d` bytes below what the calls' ESP counts from (an
    /// aligned frame's base).
    fn esp(&self, d: u32) -> String {
        plus("top", d.wrapping_neg())
    }

    fn block(&mut self, k: usize) {
        let (from, to) = (self.blocks[k].from, self.blocks[k].to);
        let mut now = Now { kind: self.kinds[k], esp: None };
        let ops = &self.site.ops;
        let mut i = from;
        for (start, end, plan) in stretches(ops, from, to) {
            self.ops(i, start, &mut now, None);
            // On variables, or one by one: the rest of the ops in it twice.
            let _ = writeln!(self.out, "if fast::ready(&*f, {:#x}, {:#x}, {}) {{", plan.full, plan.empty, plan.rounds);
            let mut v = Virt::new(&plan);
            for q in 0..8 {
                if plan.uses >> q & 1 != 0 {
                    let from = if plan.full >> q & 1 != 0 { format!("(*f).st({q})") } else { "0f64".into() };
                    let _ = writeln!(self.out, "let mut v{q} = {from};");
                }
            }
            let mut other = now.clone();
            self.ops(start, end, &mut other, Some(&mut v));
            self.out.push_str(&v.leave(&plan));
            self.out.push_str("} else {\n");
            self.ops(start, end, &mut now, None);
            self.out.push_str("}\n");
            i = end;
        }
        self.ops(i, to, &mut now, None);
        if from == to {
            self.out.push_str("return ret!(a, c, d);\n");
        }
    }

    /// The ops `from..to` of a block written, an x87 stretch's on its
    /// variables (`virt`).
    fn ops(&mut self, from: usize, to: usize, now: &mut Now, mut virt: Option<&mut Virt>) {
        for i in from..to {
            let op = &self.site.ops[i];
            if op.0 == "Esp" {
                now.esp = Some(op.1[0]);
                continue;
            }
            let s = match &mut virt {
                Some(v) if x87(op).is_some() => v.op(op),
                _ => self.op(op, now.kind, now.esp),
            };
            self.out.push_str(&s);
            self.out.push('\n');
            if let Some(new) = sets(op) {
                if self.mixed {
                    let _ = writeln!(self.out, "fk = {};", new.0 | new.1 << 2);
                }
                now.kind = Some(new);
            }
        }
    }

    /// `a`, `b` and the result of an op kept as its flags, `bits` wide.
    fn op(&self, op: &Op, kind: Option<Kind>, esp: Option<u32>) -> String {
        let v = &op.1;
        let n = |i: usize| v[i];
        // A read-modify-write of memory: its address, width, second operand.
        let memory = |at: String, bits: u32, b: String| {
            let (rd, wr, mask) = match bits {
                32 => ("rd!", "wr", ""),
                16 => ("rd16!", "wr16", " & 0xFFFF"),
                _ => ("rd8!", "wr8", " & 0xFF"),
            };
            format!("let m = {at}; fa = {rd}(m); fb = {b}; fs = ({}){mask}; {wr}(m, fs);", alu(n(0), "fa", "fb"))
        };
        let call = |(to, at): (String, String), k: u32| {
            let e = esp.expect("a call's ESP");
            format!("let m = {to}(f, pair(a, c), pair(d, b), pair(s, t), pair(p, {}), {}); a = m.0 as u32; d = (m.0 >> 32) as u32; c = m.1 as u32;", self.esp(e + 4 * (k & 0xFF) + 4), at)
        };
        let tail = |(to, at): (String, String)| format!("return {to}(f, pair(a, c), pair(d, b), pair(s, t), pair(p, e), {at});");
        let direct = |t: u32| match self.numbers.get(&t) {
            Some(i) => (format!("TABLE.get({i})"), format!("{t:#x}")),
            None => ("go".into(), format!("{t:#x}")),
        };
        // (A block: its `m` its own, `at` read once, before the arguments.)
        let any = |at: String| (format!("{{ to = {at}; way(to) }}"), "to".to_string());
        match op.0 {
            "Arg" => format!("{} = rd!({});", r(n(0)), arg(n(1))),
            "ArgAddr" => format!("{} = {};", r(n(0)), arg(n(1))),
            "StoreArg" => format!("st!({}, {});", arg(n(0)), r(n(1))),
            "StoreArgImm" => format!("st!({}, {:#x});", arg(n(0)), n(1)),
            "Scaled" => {
                let base = if n(1) == 8 { "0u32" } else { r(n(1)) };
                let index = if n(2) == 8 { "0".into() } else { format!("{} << {}", r(n(2)), n(3)) };
                format!("{} = {base}.wrapping_add({index});", r(n(0)))
            }
            "Load" => format!("{} = {};", r(n(0)), val(n(1), n(2), n(3))),
            "SetLow" => format!("{0} = low8({0}, {1});", r(n(0)), val(n(1), n(2), n(3))),
            "SetHigh" => format!("{0} = {0} & !0xFF00 | ({1} & 0xFF) << 8;", r(n(0)), val(n(1), n(2), n(3))),
            "AluMemReg" => memory(plus(r(n(1)), n(2)), 32, r(n(3)).into()),
            "AluMem" => memory(plus(r(n(1)), n(2)), 32, format!("{:#x}", n(3))),
            "AluMemB" => memory(plus(r(n(1)), n(2)), 8, format!("{:#x}", n(3) & 0xFF)),
            "AluMemBR" => memory(plus(r(n(1)), n(2)), 8, format!("{} & 0xFF", r(n(3)))),
            "AluMemW" => memory(plus(r(n(1)), n(2)), 16, format!("{:#x}", n(3) & 0xFFFF)),
            "AluMemWR" => memory(plus(r(n(1)), n(2)), 16, format!("{} & 0xFFFF", r(n(3)))),
            "AluGlobal" => memory(format!("{:#x}u32", n(1)), 32, format!("{:#x}", n(2))),
            "AluGlobalReg" => memory(format!("{:#x}u32", n(1)), 32, r(n(2)).into()),
            "Imm" => format!("{} = {:#x};", r(n(0)), n(1)),
            "Global" => format!("{} = rd!({:#x}u32);", r(n(0)), n(1)),
            "StoreGlobal" => format!("wr({:#x}, {});", n(0), r(n(1))),
            "StoreGlobalImm" => format!("wr({:#x}, {:#x});", n(0), n(1)),
            "Field" => format!("{} = rd!({});", r(n(0)), plus(r(n(1)), n(2))),
            "FieldB" => format!("{} = rd8!({});", r(n(0)), plus(r(n(1)), n(2))),
            "FieldW" => format!("{} = rd16!({});", r(n(0)), plus(r(n(1)), n(2))),
            "StoreField" => format!("wr({}, {});", plus(r(n(0)), n(1)), r(n(2))),
            "StoreFieldImm" => format!("wr({}, {:#x});", plus(r(n(0)), n(1)), n(2)),
            "StoreByte" => format!("wr8({}, {});", plus(r(n(0)), n(1)), r(n(2))),
            "StoreByteImm" => format!("wr8({}, {:#x});", plus(r(n(0)), n(1)), n(2)),
            "StoreByteHigh" => format!("wr8({}, {} >> 8);", plus(r(n(0)), n(1)), r(n(2))),
            "StoreCC" => format!("wr8({}, {} as u32);", plus(r(n(0)), n(1)), self.cc(kind, n(2))),
            "MovW" => format!("{0} = low16({0}, {1});", r(n(0)), w16(n(1), n(2), n(3))),
            "StoreW" => format!("wr16({}, {});", plus(r(n(0)), n(1)), r(n(2))),
            "StoreWImm" => format!("wr16({}, {:#x});", plus(r(n(0)), n(1)), n(2)),
            "AluW" => {
                let (d, b) = (r(n(1)), w16(n(2), n(3), n(4)));
                let set = if n(0) == 15 { "fb = fa; fa = 0;" } else { "" };
                format!("fa = {d} & 0xFFFF; fb = {b}; fs = ({}) & 0xFFFF; {d} = low16({d}, fs); {set}", alu(n(0), "fa", "fb"))
            }
            "Shd" => {
                let (d, s) = (r(n(1)), r(n(2)));
                let c = if n(3) == 0x100 { "c & 31".into() } else { format!("{:#x}u32", n(3) & 31) };
                let res = if n(0) == 1 { format!("{d} >> m | {s} << (32 - m)") } else { format!("{d} << m | {s} >> (32 - m)") };
                format!("let m = {c}; if m != 0 {{ {d} = {res}; }}")
            }
            "Bswap" => format!("{0} = {0}.swap_bytes();", r(n(0))),
            "Mul8" => {
                let s = r(n(1));
                let p = if n(0) != 0 { format!("(a as i8 as i32 * {s} as i8 as i32) as u32") } else { format!("(a & 0xFF) * ({s} & 0xFF)") };
                format!("let m = {p}; a = low16(a, m);")
            }
            "CmpW" => format!("fa = {}; fb = {}; fs = fa.wrapping_sub(fb) & 0xFFFF;", w16(n(0), n(1), n(2)), w16(n(3), n(4), n(5))),
            "TestW" => format!("fa = {}; fb = {}; fs = fa & fb;", w16(n(0), n(1), n(2)), w16(n(3), n(4), n(5))),
            "Cmp" => format!("fa = {}; fb = {}; fs = fa.wrapping_sub(fb);", val(n(0), n(1), n(2)), val(n(3), n(4), n(5))),
            "Test" => format!("fa = {}; fb = {}; fs = fa & fb;", val(n(0), n(1), n(2)), val(n(3), n(4), n(5))),
            "CmpB" => format!("fa = {} & 0xFF; fb = {} & 0xFF; fs = fa.wrapping_sub(fb) & 0xFF;", val(n(0), n(1), n(2)), val(n(3), n(4), n(5))),
            "TestB" => format!("fa = {} & 0xFF; fb = {} & 0xFF; fs = fa & fb;", val(n(0), n(1), n(2)), val(n(3), n(4), n(5))),
            "TestHigh" => format!("fa = {} >> 8 & 0xFF; fb = {:#x}; fs = fa & fb;", r(n(0)), n(1) & 0xFF),
            "Lea" => format!("{} = {};", r(n(0)), plus(r(n(1)), n(2))),
            "Move" => format!("{} = {};", r(n(0)), r(n(1))),
            "Alu" => {
                let (d, b) = (r(n(1)), val(n(2), n(3), n(4)));
                match n(0) {
                    16 => format!("{d} = !{d};"),
                    k @ (19 | 20) => format!("{d} = {};", alu(k, d, &b)),
                    15 => format!("fa = 0; fb = {d}; fs = {d}.wrapping_neg(); {d} = fs;"),
                    18 => format!("fb = {} as u32; fa = 0; fs = fb.wrapping_neg(); {d} = fs;", self.cc(kind, 2)),
                    24 => format!("let m = {} as u32; fa = {d}; fb = {b}; fs = fa.wrapping_add(fb).wrapping_add(m); {d} = fs;", self.cc(kind, 2)),
                    25 => format!("let m = {} as u32; fa = {d}; fb = {b}; fs = fa.wrapping_sub(fb).wrapping_sub(m); {d} = fs;", self.cc(kind, 2)),
                    k => format!("fa = {d}; fb = {b}; fs = {}; {d} = fs;", alu(k, "fa", "fb")),
                }
            }
            "AluB" => {
                let (d, b) = (r(n(1)), val(n(2), n(3), n(4)));
                let low = format!("{d} = low8({d}, fs);");
                match n(0) {
                    16 => format!("{d} = {d} ^ 0xFF;"),
                    15 => format!("fa = 0; fb = {d} & 0xFF; fs = fb.wrapping_neg() & 0xFF; {low}"),
                    18 => format!("fb = {} as u32; fa = 0; fs = fb.wrapping_neg() & 0xFF; {low}", self.cc(kind, 2)),
                    12 => format!("fa = {d} & 0xFF; fb = {b} & 0xFF; fs = ((fa as i8 as i32) >> (fb & 31)) as u32 & 0xFF; {low}"),
                    k => format!("fa = {d} & 0xFF; fb = {b} & 0xFF; fs = ({}) & 0xFF; {low}", alu(k, "fa", "fb")),
                }
            }
            "Mul" => {
                let s = r(n(1));
                let p = if n(0) != 0 { format!("(a as i32 as i64).wrapping_mul({s} as i32 as i64) as u64") } else { format!("a as u64 * {s} as u64") };
                let over = match (self.over, n(0)) {
                    (false, _) => "",
                    (_, 0) => " over = d != 0;",
                    _ => " over = d != ((a as i32) >> 31) as u32;",
                };
                format!("let m = {p}; a = m as u32; d = (m >> 32) as u32;{over}")
            }
            "SetO" => format!("{0} = {0} & !0xFF | over as u32;", r(n(0))),
            "SetCC" => format!("{0} = {0} & !0xFF | {1} as u32;", r(n(0)), self.cc(kind, n(1))),
            "Div" => format!("(a, d) = {}(d, a, {});", if n(0) != 0 { "idiv" } else { "div" }, r(n(1))),
            "Cdq" => "d = ((a as i32) >> 31) as u32;".into(),
            "Jcc" | "Jmp" | "Switch" | "Frame" | "AlignFrame" | "EaxUndef" | "Drop" => String::new(),
            "Push" => format!("st!({}, {});", plus("top", n(1).wrapping_neg()), r(n(0))),
            "PushImm" => format!("st!({}, {:#x});", plus("top", n(1).wrapping_neg()), n(0)),
            "Room" => format!("st!({}, 0);", plus("top", n(0).wrapping_neg())),
            "PushVal" => format!("st!({}, {});", plus("top", n(3).wrapping_neg()), val(n(0), n(1), n(2))),
            "Call" => call(direct(n(0)), n(1)),
            "CallReg" => call(any(r(n(0)).into()), n(1)),
            "CallMem" => call(any(format!("rd!({})", plus(r(n(0)), n(1)))), n(2)),
            "CallImport" | "CallGlobal" => call(any(format!("rd!({:#x}u32)", n(0))), n(1)),
            "Tail" => tail(direct(n(0))),
            "TailReg" => tail(any(r(n(0)).into())),
            "TailGlobal" | "TailImport" => tail(any(format!("rd!({:#x}u32)", n(0)))),
            "Never" => "never();".into(),
            "Probe" => format!("st!({}, c); st!({}, {:#x});", plus("e", (n(0) + 8).wrapping_neg()), plus("e", (n(0) + 4).wrapping_neg()), n(1)),
            "EspAddr" => format!("{} = {};", r(n(0)), plus("e", n(1))),
            "Ret" | "RetN" => "return ret!(a, c, d);".into(),
            "Local" => format!("{} = {};", r(n(0)), plus("fr", n(1))),
            "LoadLocal" => format!("{} = rd!({});", r(n(0)), plus("fr", n(1))),
            "StoreLocal" => format!("st!({}, {});", plus("fr", n(0)), r(n(1))),
            "StoreLocalImm" => format!("st!({}, {:#x});", plus("fr", n(0)), n(1)),
            "RestoreReg" => format!("{0} = k{0};", r(n(0))),
            "Movzx" => {
                let (bits, shift) = (n(2) & 0xFF, n(2) >> 8 & 0xFF);
                let part = if shift == 0 { r(n(1)).into() } else { format!("({} >> {shift})", r(n(1))) };
                if n(2) >> 16 & 1 != 0 {
                    format!("{} = {part} as i{bits} as i32 as u32;", r(n(0)))
                } else {
                    format!("{} = {part} & {:#x};", r(n(0)), (1u32 << bits) - 1)
                }
            }
            "Movs" => format!("let m = {}; movs(t, s, m, {2}); s = s.wrapping_add(m.wrapping_mul({2})); t = t.wrapping_add(m.wrapping_mul({2}));{1}", if n(1) != 0 { "c" } else { "1" }, if n(1) != 0 { " c = 0;" } else { "" }, n(0)),
            "Stos" => format!("let m = {}; stos(t, a, m, {2}); t = t.wrapping_add(m.wrapping_mul({2}));{1}", if n(1) != 0 { "c" } else { "1" }, if n(1) != 0 { " c = 0;" } else { "" }, n(0)),
            "FLd" => format!("slow::load(&mut *f, {}, {});", place(n(0), n(1), n(2)), n(3)),
            "FILd" => format!("slow::load(&mut *f, {}, {});", place(n(0), n(1), n(2)), 0x100 | n(3)),
            "FLdSt" => format!("slow::load_st(&mut *f, {});", n(0)),
            "FConst" => format!("slow::push(&mut *f, {}f64);", n(0)),
            "FArith" => format!("let m = real({}, {}); slow::arith(&mut *f, {}, m);", place(n(1), n(2), n(3)), n(4), n(0)),
            "FArithSt" => format!("slow::arith_st(&mut *f, {}, {}, {}, {});", n(0), n(1), n(2), n(3) != 0),
            "FSt" => format!("fst(&mut *f, {}, {}, {});", place(n(0), n(1), n(2)), n(3), n(4)),
            "FISt" => format!("fist(&mut *f, {}, {}, {});", place(n(0), n(1), n(2)), n(3), n(4)),
            "FStSt" => format!("slow::store_st(&mut *f, {}, {});", n(0), n(1) != 0),
            "FCom" => format!("let m = real({}, {}); slow::compare(&mut *f, m, {});", place(n(0), n(1), n(2)), n(3), n(4)),
            "FComSt" => format!("slow::compare_st(&mut *f, {}, {});", n(0), n(1)),
            "FTst" => "slow::compare(&mut *f, 0.0, 0);".into(),
            "FXch" => format!("slow::exchange(&mut *f, {});", n(0)),
            "FChs" => format!("slow::sign(&mut *f, {});", n(0) != 0),
            "FStsw" => "a = low16(a, (*f).sw() as u32);".into(),
            "FLdcw" => format!("(*f).cw = fpu::control(rd16!({}) as u16);", place(n(0), n(1), n(2))),
            "FStcw" => format!("wr16({}, (*f).cw as u32);", place(n(0), n(1), n(2))),
            other => panic!("{:#x}: an op not known: {other}", self.site.at),
        }
    }

    fn write(mut self) -> String {
        let at = self.site.at;
        let _ = write!(self.out, "unsafe fn f{at:x}(f: *mut Fpu, ac: u64, db: u64, sd: u64, bs: u64, _: u32) -> (u64, u64) {{ unsafe {{\nregs!(ac, db, sd, bs => a c d b s t p e x fa fb fs kc kd kb kp ks kt);\nlet mut to = 0u32;\n");
        if self.mixed {
            self.out.push_str("let mut fk = 2 | 32 << 2;\n");
        }
        if self.over {
            self.out.push_str("let mut over = false;\n");
        }
        match self.site.ops.first() {
            Some(("Frame", v)) => {
                let _ = writeln!(self.out, "let (fr, top) = ({}, e);", plus("e", v[0].wrapping_neg()));
            }
            Some(("AlignFrame", v)) => {
                let _ = writeln!(self.out, "let top = e.wrapping_sub(4) & !{:#x}; let fr = top.wrapping_sub({:#x}); st!(e.wrapping_sub(4), p);", v[0] - 1, v[1]);
            }
            _ => self.out.push_str("let (fr, top) = (e, e);\n"),
        }
        if self.shape() {
            self.tree(0);
        } else {
            // A loop come into by two ways: the blocks by number.
            self.out.push_str("let mut at = 0u32;\nloop { match at {\n");
            for k in 0..self.blocks.len() {
                let _ = write!(self.out, "{k} => {{\n");
                self.block(k);
                match self.blocks[k].end.clone() {
                    End::Leave => {}
                    End::Goto(to) => {
                        let _ = writeln!(self.out, "at = {to};");
                    }
                    End::If(a, b) => {
                        let c = self.condition(k);
                        let _ = writeln!(self.out, "at = if {c} {{ {a} }} else {{ {b} }};");
                    }
                    End::Switch(v, to) => {
                        let _ = write!(self.out, "at = match {} {{ ", r(v));
                        for (i, m) in to.iter().enumerate() {
                            let _ = write!(self.out, "{i} => {m}, ");
                        }
                        self.out.push_str("_ => never() };\n");
                    }
                }
                self.out.push_str("}\n");
            }
            self.out.push_str("_ => never(),\n} }\n");
        }
        self.out.push_str("} }\n");
        self.out
    }
}

/// The crates they're in (`parts/`).
const CRATES: usize = 8;

/// The functions a module has (a unit of the compiler's work each).
const PART: usize = 500;

fn main() {
    println!("cargo:rerun-if-changed=../../build.rs");
    println!("cargo:rerun-if-env-changed=WC3_NATIVE_MOST");
    let tables = ["call_chains_sites.rs", "native_calls_sites.rs"].map(|n| {
        let p = Path::new("../../../src/game").join(n);
        println!("cargo:rerun-if-changed={}", p.display());
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
    });
    let mut sites: Vec<Site> = tables.iter().flat_map(|t| parse(t)).filter(|s| !s.ops.iter().any(|o| NOT_YET.contains(&o.0))).collect();
    sites.sort_by_key(|s| s.at);
    // To try the generator: so many of them alone, spread over the DLL.
    if let Some(most) = std::env::var("WC3_NATIVE_MOST").ok().and_then(|v| v.parse().ok()) {
        let step = (sites.len() / usize::max(most, 1)).max(1);
        sites = sites.into_iter().step_by(step).collect();
    }
    assert!(!sites.is_empty() && sites.len() <= 1 << 16, "{} sites", sites.len());
    let numbers: HashMap<u32, usize> = sites.iter().enumerate().map(|(i, s)| (s.at, i)).collect();
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let mut all = String::new();
    // This crate's eighth of them.
    let this: usize = std::env::var("CARGO_PKG_NAME").unwrap().rsplit('-').next().unwrap().parse().expect("wc3-native-<part>");
    let each = sites.len().div_ceil(CRATES);
    let sites = &sites[(this * each).min(sites.len())..((this + 1) * each).min(sites.len())];
    for (k, part) in sites.chunks(PART).enumerate() {
        let mut text = String::from("use super::*;\n");
        for s in part {
            text.push_str(&Function::new(s, &numbers).write());
        }
        let _ = writeln!(text, "pub static SITES: [(u32, u16, F); {}] = [", part.len());
        for s in part {
            let _ = writeln!(text, "({0:#x}, {1}, f{0:x}),", s.at, s.pop);
        }
        text.push_str("];\n");
        std::fs::write(out.join(format!("p{k}.rs")), text).unwrap();
        let _ = writeln!(all, "#[path = {:?}] mod p{k};", out.join(format!("p{k}.rs")));
    }
    let parts = sites.len().div_ceil(PART);
    let _ = writeln!(all, "pub static PARTS: &[&[(u32, u16, F)]] = &[{}];", (0..parts).map(|k| format!("&p{k}::SITES")).collect::<Vec<_>>().join(", "));
    std::fs::write(out.join("all.rs"), all).unwrap();
}
