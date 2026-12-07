//! Game.dll's functions of straight x86 (`tools/native_calls.py`): the
//! JASS natives (Native_Calls: `native_calls_sites.rs`) and the others
//! (Call_Chain: `call_chains_sites.rs`), as ops read from the DLL's code.
//! Ours runs them on the registers as the original does: the same reads
//! and writes of memory, the same branches, the same calls with the same
//! registers and arguments (the caller's EBX, ESI, EDI kept), its locals
//! where the original has them; a tail jump a call given the function's
//! own arguments.

use super::Replacement;
use super::native_calls_sites::SITES;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

/// An op (r, s: registers by number: EAX 0, ECX 1, EDX 2, EBX 3, EBP 5,
/// ESI 6, EDI 7; 4 a scaled index's address, ours only). An operand is three words (kind, x, y): 0 register x, 1 the
/// constant x, 2 the dword at register x + y, 3 the byte there, 4 the
/// local at y, 5 the argument y, 6 the dword at x. A jump's target is an
/// op's index (always further on).
#[derive(Clone, Copy, Debug)]
pub enum Op {
    /// `mov r, [esp+k]`: the argument i.
    Arg(u32, u32),
    /// `lea r, [esp+k]`: the argument i's address.
    ArgAddr(u32, u32),
    /// `mov [esp+k], s`: into the argument i.
    StoreArg(u32, u32),
    /// `mov dword [esp+k], c`: into the argument i.
    StoreArgImm(u32, u32),
    /// A scaled index's address into r: base (8: none) + index (8: none)
    /// << scale.
    Scaled(u32, u32, u32, u32),
    /// `mov r, operand` (an `imul`'s source)
    #[allow(dead_code)]
    Load(u32, u32, u32, u32),
    /// `mov r8, operand`: r's low byte.
    SetLow(u32, u32, u32, u32),
    /// `op [s+o], r` (add 0, or 1, and 4, sub 5, xor 6).
    AluMemReg(u32, u32, u32, u32),
    /// `mov r, c` / `xor r, r`
    Imm(u32, u32),
    /// `mov r, [g]`
    Global(u32, u32),
    /// `mov [g], s`
    StoreGlobal(u32, u32),
    /// `mov r, [s+o]`
    Field(u32, u32, u32),
    /// `movzx r, byte [s+o]`
    FieldB(u32, u32, u32),
    /// `movzx r, word [s+o]`
    FieldW(u32, u32, u32),
    /// `mov [s+o], r`
    StoreField(u32, u32, u32),
    /// `mov dword [s+o], c`
    StoreFieldImm(u32, u32, u32),
    /// `mov [s+o], r8`
    StoreByte(u32, u32, u32),
    /// `mov byte [s+o], c`
    StoreByteImm(u32, u32, u32),
    /// `lea r, [s+o]`
    Lea(u32, u32, u32),
    /// `mov r, s`
    Move(u32, u32),
    /// `op r, operand`: kind add 0, or 1, and 4, sub 5, xor 6, shl 10, shr
    /// 11, sar 12, inc 13, dec 14, neg 15, not 16, imul 17, `sbb r, r` 18
    /// (the flags of the result; `not` none; `imul`'s not known).
    Alu(u32, u32, u32, u32, u32),
    /// `op dword [s+o], c` (add 0, or 1, and 4, sub 5, xor 6).
    AluMem(u32, u32, u32, u32),
    /// `cmp a, b` (two operands)
    Cmp(u32, u32, u32, u32, u32, u32),
    /// `cmp byte a, b`
    CmpB(u32, u32, u32, u32, u32, u32),
    /// `test a, b`
    Test(u32, u32, u32, u32, u32, u32),
    /// `test byte a, b`
    TestB(u32, u32, u32, u32, u32, u32),
    /// `setcc r8` (x86's condition number)
    SetCC(u32, u32),
    /// `jcc` to the op
    Jcc(u32, u32),
    /// `jmp` to the op
    Jmp(u32),
    /// `jmp [T + r*4]`, r below n (bounded just before: `cmp r, n-1;
    /// ja`): the r-th of the n `Jmp`s after it.
    Switch(u32, u32),
    /// `push r`
    Push(u32),
    /// `push c`
    PushImm(u32),
    /// `push operand` (none in 1.26a's sites yet: MSVC loads first)
    #[allow(dead_code)]
    PushVal(u32, u32, u32),
    /// `call T` of the last n pushed (the bytes T pops: the check's).
    Call(u32, u32, u32),
    /// `call r` of the last n pushed (the bytes it pops).
    CallReg(u32, u32, u32),
    /// `call [s+o]` of the last n pushed (the bytes it pops; none in
    /// 1.26a's sites yet: MSVC loads the method first).
    #[allow(dead_code)]
    CallMem(u32, u32, u32, u32),
    /// `call [g]` of an import's slot of the last n pushed (the bytes it
    /// pops).
    CallImport(u32, u32, u32),
    /// `jmp T` (the bytes T pops).
    Tail(u32, u32),
    /// `jmp r` (a native's)
    TailReg(u32),
    /// `ret`
    Ret,
    /// `ret n`
    RetN(u32),
    /// First: n bytes of locals (an SEH record's with them), below the
    /// return address (ours: the same place, `Cpu::reserve`).
    Frame(u32),
    /// The next call's ESP: this many bytes below the return address, as
    /// the original's (its saved registers and cookie, its pushes under
    /// the call's own): a callee's stack where the original's is.
    Esp(u32),
    /// `lea r, [esp+k]`: the local at offset o of the frame.
    Local(u32, u32),
    /// `mov r, [esp+k]` of a local.
    LoadLocal(u32, u32),
    /// `mov [esp+k], s` of a local.
    StoreLocal(u32, u32),
    /// `mov dword [esp+k], c` of a local.
    StoreLocalImm(u32, u32),
    /// `pop r` of a kept register: as it came.
    RestoreReg(u32),
}

/// The check's: whether `a..a + n` may be read or written (not: the
/// original faults there too; ours goes on reading 0, noted).
fn fine(a: u32, n: u32) -> bool {
    if !PROBE.get() || mem::readable(a, n) {
        return true;
    }
    FAULTED.set(true);
    false
}

fn rd(a: u32) -> u32 {
    if !fine(a, 4) {
        return 0;
    }
    unsafe { mem::read_u32(a) }
}

fn rd8(a: u32) -> u32 {
    if !fine(a, 1) {
        return 0;
    }
    unsafe { *(a as usize as *const u8) as u32 }
}

fn rd16(a: u32) -> u32 {
    if !fine(a, 2) {
        return 0;
    }
    unsafe { mem::read_u16(a) as u32 }
}

/// The check's: whether `a..a + n` may be written: within the object,
/// the stack or a global the check put back after (`WRITABLE`); else the
/// input's left out (ours stops writing the game's memory, and the
/// original isn't run on it).
fn fine_w(a: u32, n: u32) -> bool {
    if !PROBE.get() {
        return true;
    }
    if !WRITABLE.with_borrow(|w| w.iter().any(|&(lo, hi)| lo <= a && a.wrapping_add(n) <= hi && a.wrapping_add(n) >= a)) {
        FAULTED.set(true);
        return false;
    }
    fine(a, n)
}

fn wr(a: u32, v: u32) {
    if fine_w(a, 4) {
        unsafe { mem::write_u32(a, v) }
    }
}

fn wr8(a: u32, v: u32) {
    if fine_w(a, 1) {
        unsafe { mem::write(a, &[v as u8]) }
    }
}

/// What set the flags: `cmp`/`sub`, `add`, the rest (the logic ops:
/// carry and overflow 0; `inc`, `dec`, `neg`, shifts: those not asked).
#[derive(Clone, Copy, Default, PartialEq)]
enum By {
    Sub,
    Add,
    #[default]
    Other,
}

/// The flags of the last op setting them: (a, b, the result, what set
/// them, 8 bits wide).
#[derive(Clone, Copy, Default)]
struct Flags {
    a: u32,
    b: u32,
    res: u32,
    by: By,
    byte: bool,
}

fn by(kind: u32) -> By {
    match kind {
        0 => By::Add,
        5 => By::Sub,
        _ => By::Other,
    }
}

impl Flags {
    fn carry(&self) -> bool {
        self.cc(2)
    }

    fn cc(&self, cc: u32) -> bool {
        let (sign, mask) = if self.byte { (0x80, 0xFF) } else { (0x8000_0000, u32::MAX) };
        let (a, b, res) = (self.a & mask, self.b & mask, self.res & mask);
        let z = res == 0;
        let s = res & sign != 0;
        let (c, o) = match self.by {
            By::Sub => (a < b, (a ^ b) & (a ^ res) & sign != 0),
            By::Add => (res < a, !(a ^ b) & (a ^ res) & sign != 0),
            By::Other => (false, false),
        };
        let v = match cc >> 1 {
            0 => o,
            1 => c,
            2 => z,
            3 => c || z,
            4 => s,
            6 => s != o,
            7 => z || s != o,
            _ => unreachable!("parity"),
        };
        v != (cc & 1 == 1)
    }
}

/// The ops of a function of n stack words called with ESP `esp` (its
/// return address; the arguments above, read where they are each time),
/// the registers as they came, the locals at `frame`;
/// `call(f, registers, args)` a call (EAX, ECX, EDX back; EBX, ESI, EDI
/// kept). (EAX, EDX) at the end.
pub fn run(ops: &[Op], n: u32, esp: u32, regs: [u32; 8], frame: u32, mut call: impl FnMut(u32, [u32; 8], &[u32]) -> (u32, u32, u32)) -> (u32, u32) {
    let mut r = regs;
    let kept = regs;
    let mut pushed: Vec<u32> = Vec::new();
    let mut fl = Flags::default();
    let arg = |i: u32| esp + 4 + 4 * i;
    let args = || (0..n).map(|i| rd(arg(i))).collect::<Vec<u32>>();
    let val = |r: &[u32; 8], k: u32, x: u32, y: u32| -> u32 {
        match k {
            0 => r[x as usize],
            1 => x,
            2 => rd(r[x as usize].wrapping_add(y)),
            3 => rd8(r[x as usize].wrapping_add(y)),
            4 => rd(frame + y),
            5 => rd(arg(y)),
            _ => rd(x),
        }
    };
    let mut pc = 0;
    let mut steps = 0u32;
    let tracing = log::log_enabled!(target: "wc3_run::game::native_calls::ops", log::Level::Trace);
    while pc < ops.len() {
        let op = ops[pc];
        // The check's: a loop the inputs never end (a list of the object's
        // words, a count of 0x90909090) cut, the input left out (the
        // original not run on it).
        steps += 1;
        if steps > STEPS && PROBE.get() {
            FAULTED.set(true);
            return (0, 0);
        }
        if tracing {
            log::trace!(target: "wc3_run::game::native_calls::ops", "{pc:#x} {op:x?} {r:x?}");
        }
        pc += 1;
        match op {
            Op::Arg(d, i) => r[d as usize] = rd(arg(i)),
            Op::ArgAddr(d, i) => r[d as usize] = arg(i),
            Op::StoreArg(i, s) => wr(arg(i), r[s as usize]),
            Op::StoreArgImm(i, c) => wr(arg(i), c),
            Op::Scaled(d, b, i, sc) => {
                let base = if b == 8 { 0 } else { r[b as usize] };
                let index = if i == 8 { 0 } else { r[i as usize] << sc };
                r[d as usize] = base.wrapping_add(index);
            }
            Op::Load(d, k, x, y) => r[d as usize] = val(&r, k, x, y),
            Op::SetLow(d, k, x, y) => r[d as usize] = r[d as usize] & !0xFF | val(&r, k, x, y) & 0xFF,
            Op::AluMemReg(kind, s, o, v) => {
                let at = r[s as usize].wrapping_add(o);
                let (a, b) = (rd(at), r[v as usize]);
                let res = alu(kind, a, b);
                wr(at, res);
                fl = Flags { a, b, res, by: by(kind), byte: false };
            }
            Op::Imm(d, c) => r[d as usize] = c,
            Op::Global(d, g) => r[d as usize] = rd(g),
            Op::StoreGlobal(g, s) => wr(g, r[s as usize]),
            Op::Field(d, s, o) => r[d as usize] = rd(r[s as usize].wrapping_add(o)),
            Op::FieldB(d, s, o) => r[d as usize] = rd8(r[s as usize].wrapping_add(o)),
            Op::FieldW(d, s, o) => r[d as usize] = rd16(r[s as usize].wrapping_add(o)),
            Op::StoreField(s, o, v) => wr(r[s as usize].wrapping_add(o), r[v as usize]),
            Op::StoreFieldImm(s, o, c) => wr(r[s as usize].wrapping_add(o), c),
            Op::StoreByte(s, o, v) => wr8(r[s as usize].wrapping_add(o), r[v as usize]),
            Op::StoreByteImm(s, o, c) => wr8(r[s as usize].wrapping_add(o), c),
            Op::Lea(d, s, o) => r[d as usize] = r[s as usize].wrapping_add(o),
            Op::Move(d, s) => r[d as usize] = r[s as usize],
            Op::Alu(kind, d, k, x, y) => {
                let a = r[d as usize];
                let b = val(&r, k, x, y);
                let res = if kind == 18 { if fl.carry() { u32::MAX } else { 0 } } else { alu(kind, a, b) };
                r[d as usize] = res;
                if kind == 15 {
                    // neg: the flags of `0 - a`.
                    fl = Flags { a: 0, b: a, res, by: By::Sub, byte: false };
                } else if kind != 16 {
                    fl = Flags { a, b, res, by: by(kind), byte: false };
                }
            }
            Op::AluMem(kind, s, o, c) => {
                let at = r[s as usize].wrapping_add(o);
                let a = rd(at);
                let res = alu(kind, a, c);
                wr(at, res);
                fl = Flags { a, b: c, res, by: by(kind), byte: false };
            }
            Op::Cmp(k, x, y, k2, x2, y2) | Op::CmpB(k, x, y, k2, x2, y2) => {
                let (a, b) = (val(&r, k, x, y), val(&r, k2, x2, y2));
                fl = Flags { a, b, res: a.wrapping_sub(b), by: By::Sub, byte: matches!(op, Op::CmpB(..)) };
            }
            Op::Test(k, x, y, k2, x2, y2) | Op::TestB(k, x, y, k2, x2, y2) => {
                let (a, b) = (val(&r, k, x, y), val(&r, k2, x2, y2));
                fl = Flags { a, b, res: a & b, by: By::Other, byte: matches!(op, Op::TestB(..)) };
            }
            Op::SetCC(d, cc) => r[d as usize] = r[d as usize] & !0xFF | fl.cc(cc) as u32,
            Op::Jcc(cc, to) => {
                if fl.cc(cc) {
                    pc = to as usize;
                }
            }
            Op::Jmp(to) => pc = to as usize,
            Op::Switch(s, n) => {
                let v = r[s as usize];
                assert!(v < n, "a switch's {v} past its {n} (bounded before it)");
                pc += v as usize;
            }
            Op::Push(s) => pushed.push(r[s as usize]),
            Op::PushImm(c) => pushed.push(c),
            Op::PushVal(k, x, y) => pushed.push(val(&r, k, x, y)),
            Op::Call(f, n, _) | Op::CallReg(f, n, _) | Op::CallMem(f, _, n, _) | Op::CallImport(f, n, _) => {
                let f = match op {
                    Op::CallReg(s, ..) => r[s as usize],
                    Op::CallMem(s, o, ..) => rd(r[s as usize].wrapping_add(o)),
                    Op::CallImport(g, ..) => rd(g),
                    _ => f,
                };
                // KEEP: a cdecl call whose words a later call pops with its
                // own: passed, left for it.
                let k = (n & !KEEP) as usize;
                let a: Vec<u32> = if n & KEEP != 0 { pushed[pushed.len() - k..].iter().rev().copied().collect() } else { pushed.drain(pushed.len() - k..).rev().collect() };
                if RECORD.get() {
                    CALL_OPS.with_borrow_mut(|v| v.push(pc - 1));
                }
                // A method not the object's: the game's code on the check's
                // inputs (the original's too): not run.
                if PROBE.get() && matches!(op, Op::CallReg(..) | Op::CallMem(..)) && f != OBJECT {
                    FAULTED.set(true);
                }
                if FAULTED.get() {
                    return (0, 0);
                }
                (r[0], r[1], r[2]) = call(f, r, &a);
            }
            Op::Tail(f, _) => {
                if RECORD.get() {
                    CALL_OPS.with_borrow_mut(|v| v.push(pc - 1));
                }
                ESP.set(0);
                let (eax, _, edx) = call(f, r, &args());
                return (eax, edx);
            }
            Op::TailReg(s) => {
                if PROBE.get() && r[s as usize] != OBJECT {
                    FAULTED.set(true);
                    return (0, 0);
                }
                if RECORD.get() {
                    CALL_OPS.with_borrow_mut(|v| v.push(pc - 1));
                }
                ESP.set(0);
                let (eax, _, edx) = call(r[s as usize], r, &args());
                return (eax, edx);
            }
            Op::Ret | Op::RetN(_) => return (r[0], r[2]),
            Op::Frame(_) => {}
            Op::Esp(b) => ESP.set(b),
            Op::Local(d, o) => r[d as usize] = frame + o,
            Op::LoadLocal(d, o) => r[d as usize] = rd(frame + o),
            Op::StoreLocal(o, s) => wr(frame + o, r[s as usize]),
            Op::StoreLocalImm(o, c) => wr(frame + o, c),
            Op::RestoreReg(d) => r[d as usize] = kept[d as usize],
        }
    }
    (r[0], r[2])
}

fn alu(kind: u32, a: u32, b: u32) -> u32 {
    match kind {
        0 => a.wrapping_add(b),
        1 => a | b,
        4 => a & b,
        5 => a.wrapping_sub(b),
        6 => a ^ b,
        10 => a << (b & 31),
        11 => a >> (b & 31),
        12 => ((a as i32) >> (b & 31)) as u32,
        13 => a.wrapping_add(1),
        14 => a.wrapping_sub(1),
        15 => a.wrapping_neg(),
        17 => a.wrapping_mul(b),
        _ => !a,
    }
}

type Site = (u32, u32, u16, &'static [Op]);

fn native_h(c: &mut Call) -> u64 {
    run_site(c, SITES)
}

fn chain_h(c: &mut Call) -> u64 {
    run_site(c, super::call_chains_sites::SITES)
}

fn run_site(c: &mut Call, sites: &[Site]) -> u64 {
    let Ok(k) = sites.binary_search_by_key(&super::site(), |s| s.0) else { return (c.edx as u64) << 32 };
    let (_, n, _, ops) = sites[k];
    exec(c, n, ops)
}

/// A site's ops for a call to it: its locals where the original has them
/// (below the return address), the guest's calls below them.
fn exec(c: &mut Call, n: u32, ops: &[Op]) -> u64 {
    let size = match ops.first() {
        Some(&Op::Frame(k)) => k,
        _ => 0,
    };
    let regs = [c.eax, c.ecx, c.edx, c.ebx, 0, c.ebp, c.esi, c.edi];
    let frame = c.esp - size;
    if PROBE.get() {
        // The check's: the stack ours may write, below its return address
        // (not the frames above it), and its arguments.
        WRITABLE.with_borrow_mut(|w| {
            w.push((c.esp - 0x10000, c.esp));
            w.push((c.esp + 4, c.esp + 4 + 4 * n));
        });
    }
    let cpu = &mut *c.cpu;
    // Each call at the original's ESP (Op::Esp), the locals kept till then.
    let mut held = size;
    cpu.reserve(held);
    ESP.set(size);
    let (eax, edx) = run(ops, n, c.esp, regs, frame, |f, r, a| {
        // The stub's return address the word above the arguments (the
        // original's kept register, cookie or a later call's push there);
        // with none above the locals, below them (not the original's).
        let e = ESP.get();
        let want = if e >= size + 4 { e - 4 } else { size };
        if want != held {
            cpu.release();
            cpu.reserve(want);
            held = want;
        }
        hook::CALL_EBP.set(Some(r[5]));
        hook::call_regs_out(&mut *cpu, f, r[0], hook::Regs32 { ecx: r[1], edx: r[2], ebx: r[3], esi: r[6], edi: r[7] }, a)
    });
    cpu.release();
    eax as u64 | (edx as u64) << 32
}

thread_local! {
    /// What the stand-ins saw: the function, ECX, EDX, EBX, ESI, EDI, its
    /// arguments.
    static SEEN: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The calls answered so far, and the one answered 0 (the rest the
    /// object).
    static CALLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static ZERO_AT: std::cell::Cell<u32> = const { std::cell::Cell::new(u32::MAX) };
    /// The check's: the function each stand-in stands for now.
    static SLOTS: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The check's: the ops' calls made (their indices), noted when on.
    static RECORD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The check's places ours may write (`fine_w`).
    static WRITABLE: std::cell::RefCell<Vec<(u32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The ESP the next call is made at (`Op::Esp`), bytes below the
    /// return address.
    static ESP: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// The check's: ours's reads and writes looked at first, and whether
    /// one was where nothing is.
    static PROBE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static FAULTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CALL_OPS: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The site the check's thunk for ours runs: its stack words, ops.
    static OURS: std::cell::Cell<(u32, &'static [Op])> = const { std::cell::Cell::new((0, &[])) };
}

/// A call's count with this: its words passed and left on the stack (the
/// decoder's `KEEP`).
const KEEP: u32 = 0x100;
/// The check's rounds of mixed objects for each site.
const ROUNDS: u64 = 24;
/// The check's: the most ops ours runs on an input.
const STEPS: u32 = 100_000;
const LOW: u32 = 0x9090_0000;
const OBJECT: u32 = 0x9090_9090;
const LEN: u32 = 0x2_0000;

/// The registers an op reads memory through (a 0 there: a fault).
fn derefs(op: Op) -> u32 {
    let m = |k: u32, x: u32| if k == 2 || k == 3 { 1 << x } else { 0 };
    match op {
        Op::Field(_, s, _) | Op::FieldB(_, s, _) | Op::FieldW(_, s, _) | Op::StoreField(s, ..) | Op::StoreFieldImm(s, ..) | Op::StoreByte(s, ..) | Op::StoreByteImm(s, ..) | Op::AluMem(_, s, ..) | Op::CallMem(s, ..) => 1 << s,
        Op::CallReg(s, ..) | Op::TailReg(s) => 1 << s,
        Op::Alu(_, _, k, x, _) | Op::PushVal(k, x, _) | Op::Load(_, k, x, _) | Op::SetLow(_, k, x, _) => m(k, x),
        Op::AluMemReg(_, s, ..) => 1 << s,
        Op::Cmp(k, x, _, k2, x2, _) | Op::CmpB(k, x, _, k2, x2, _) | Op::Test(k, x, _, k2, x2, _) | Op::TestB(k, x, _, k2, x2, _) => m(k, x) | m(k2, x2),
        _ => 0,
    }
}

/// The register an op writes.
fn writes(op: Op) -> Option<u32> {
    match op {
        Op::ArgAddr(d, _) | Op::Scaled(d, ..) | Op::Load(d, ..) | Op::SetLow(d, ..) | Op::Arg(d, _) | Op::Imm(d, _) | Op::Global(d, _) | Op::Field(d, ..) | Op::FieldB(d, ..) | Op::FieldW(d, ..) | Op::Lea(d, ..) | Op::Move(d, _) | Op::Alu(_, d, ..) | Op::SetCC(d, _) | Op::Local(d, _) | Op::LoadLocal(d, _) | Op::RestoreReg(d) => Some(d),
        _ => None,
    }
}

/// Whether the answer of the call at `at` (EAX after it) is compared
/// (`test`, `cmp`) by the ops after it before anything reads through it
/// (jumps followed, a branch's way on the one not taken).
fn tested(ops: &[Op], at: usize) -> bool {
    let mut holds = 1u32 << 0;
    let mut pc = at + 1;
    // A loop back: not followed round again.
    let mut left = ops.len();
    while pc < ops.len() && left > 0 {
        left -= 1;
        let op = ops[pc];
        pc += 1;
        if let Op::Jmp(to) = op {
            pc = to as usize;
            continue;
        }
        if derefs(op) & holds != 0 {
            return false;
        }
        match op {
            Op::Cmp(k, x, _, k2, x2, _) | Op::CmpB(k, x, _, k2, x2, _) | Op::Test(k, x, _, k2, x2, _) | Op::TestB(k, x, _, k2, x2, _) => {
                if (k == 0 && holds >> x & 1 == 1) || (k2 == 0 && holds >> x2 & 1 == 1) {
                    return true;
                }
            }
            Op::Move(d, s) => holds = holds & !(1 << d) | (holds >> s & 1) << d,
            Op::Call(..) | Op::CallReg(..) | Op::CallMem(..) | Op::CallImport(..) => holds &= !0b111,
            Op::Ret | Op::RetN(_) | Op::Tail(..) | Op::TailReg(_) | Op::Switch(..) => return false,
            _ => {
                if let Some(d) = writes(op) {
                    holds &= !(1 << d);
                }
            }
        }
        if holds == 0 {
            return false;
        }
    }
    false
}

/// A stand-in's answer: a pointer into the object (each call's its own),
/// or 0 for the call `ZERO_AT`.
fn answer() -> u32 {
    let k = CALLS.get();
    CALLS.set(k + 1);
    if k == ZERO_AT.get() { 0 } else { OBJECT + 0x100 + 4 * k }
}

/// The global an op reads or writes.
fn global(op: Op) -> Option<u32> {
    match op {
        Op::Global(_, g) | Op::StoreGlobal(g, _) => Some(g),
        Op::Alu(_, _, 6, g, _) | Op::PushVal(6, g, _) | Op::Load(_, 6, g, _) => Some(g),
        Op::Cmp(6, g, ..) | Op::Test(6, g, ..) => Some(g),
        Op::Cmp(_, _, _, 6, g, _) | Op::Test(_, _, _, 6, g, _) => Some(g),
        _ => None,
    }
}

/// Each site, the original against ours: every function it calls (and
/// its tail's) a jump to a stand-in popping what that one pops (put back
/// after), a method reaching one through the object; the stand-ins note
/// what they're given and answer an object (every word of it its vtable,
/// every word of the vtable a stand-in's code) or, one call at a time, 0
/// (those a 0 is compared after); the arguments words of the object, the
/// globals it reads or writes and the stack below the object for the
/// while. The calls (the
/// function, ECX, EDX, EBX, ESI, EDI, the arguments), EAX, the object's
/// bytes and the globals after compared.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_sites(cpu, SITES)
}

fn check_chains(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_sites(cpu, super::call_chains_sites::SITES)
}

fn check_sites(cpu: &mut dyn Cpu, sites: &[Site]) -> Result<usize, String> {
    // A stand-in for each (the site's k-th function, pop, count): the
    // function it notes the site's (`SLOTS`), so few thunks for all.
    let mut stands = std::collections::HashMap::new();
    let mut stand = |cpu: &mut dyn Cpu, slot: usize, f: u32, pop: u32, n: u32| -> Result<u32, String> {
        SLOTS.with_borrow_mut(|s| {
            if s.len() <= slot {
                s.resize(slot + 1, 0);
            }
            s[slot] = f;
        });
        if let Some(&t) = stands.get(&(slot, pop, n)) {
            return Ok(t);
        }
        let t = cpu
            .thunk(
                pop as u16,
                std::sync::Arc::new(move |c: &mut Call| {
                    let f = SLOTS.with_borrow(|s| s[slot]);
                    let mut v = vec![f, c.ecx, c.edx, c.ebx, c.esi, c.edi];
                    v.extend((0..n).map(|i| c.arg(i)));
                    SEEN.with(|s| s.borrow_mut().push(v));
                    // EDX left as it came (ECX too: the thunk's).
                    answer() as u64 | (c.edx as u64) << 32
                }),
            )
            .map_err(|e| e.to_string())?;
        stands.insert((slot, pop, n), t);
        Ok(t)
    };
    // The object: 0x90909090, in 128 KB of 0x90 bytes. Every word of it
    // 0x90909090 (any field of any object read is one), and its code NOPs
    // down to a jump at the end to the stand-in of a method called (any
    // pointer called runs into it). Pointers into it given apart: the
    // arguments, ECX, EDX, EBX, ESI, EDI, each call's answer.
    // Mapped once and kept (code that ran there may be the JIT's still).
    static MAPPED: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    MAPPED.get_or_init(|| mem::map_at(LOW, LEN, true).map_err(|e| e.to_string())).clone()?;
    let object = OBJECT;
    let code = LOW + LEN - 0x10;
    let blank = vec![0x90u8; LEN as usize];
    // Ours: a thunk (one for each pop) running `OURS`, called as the
    // original is, so its locals are where the original's are and its
    // calls reach the same stand-ins.
    let mut ours_thunks: std::collections::HashMap<u16, u32> = std::collections::HashMap::new();
    // The stack below: 0x90 bytes (the locals a call of a stand-in was
    // to make: the object too), by a thunk called as the site is.
    let fill = cpu
        .thunk(
            0,
            std::sync::Arc::new(|c: &mut Call| {
                unsafe { mem::write(c.esp - 0x4000, &[0x90u8; 0x4000]) };
                0
            }),
        )
        .map_err(|e| e.to_string())?;
    let mut total = 0;
    let mut skipped = 0;
    let mut untried = 0;
    let from = std::env::var("WC3RUN_CHECK_FROM").ok().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
    for &(at, n, pop, ops) in sites {
        if at < from {
            continue;
        }
        log::trace!("{at:#x}");
        let ours_at = match ours_thunks.get(&pop) {
            Some(&t) => t,
            None => {
                let t = cpu
                    .thunk(
                        pop,
                        std::sync::Arc::new(|c: &mut Call| {
                            let (n, ops) = OURS.get();
                            exec(c, n, ops)
                        }),
                    )
                    .map_err(|e| e.to_string())?;
                ours_thunks.insert(pop, t);
                t
            }
        };
        OURS.set((n, ops));
        for op in ops {
            if let Op::RetN(k) = *op
                && k != pop as u32
            {
                return Err(format!("{at:#x}: pops {pop}, its ret {k}"));
            }
        }
        // The method's (one: its pop and arguments) or a tail jump's
        // through a register (the native's arguments, none popped).
        let virt = ops.iter().find_map(|o| match *o {
            Op::CallReg(_, k, pop) | Op::CallMem(_, _, k, pop) => Some((pop, k & !KEEP)),
            Op::TailReg(_) => Some((0, n)),
            _ => None,
        });
        let (vpop, vn) = virt.unwrap_or((0, n));
        let v = stand(cpu, 0, code, vpop, vn)?;
        let mut jump = [0xE9, 0, 0, 0, 0];
        jump[1..].copy_from_slice(&v.wrapping_sub(code + 5).to_le_bytes());
        let mut kept = Vec::new();
        let mut imports: Vec<(u32, u32)> = Vec::new();
        for op in ops {
            let (f, pop) = match *op {
                Op::Call(f, _, pop) | Op::Tail(f, pop) => (f, pop),
                _ => continue,
            };
            if kept.iter().any(|(g, _)| *g == f) {
                continue;
            }
            let most = ops
                .iter()
                .filter_map(|o| match *o {
                    Op::Call(g, k, _) if g == f => Some(k & !KEEP),
                    Op::Tail(g, _) if g == f => Some(n),
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            let t = stand(cpu, kept.len() + 1, f, pop, most)?;
            let mut j = [0xE9, 0, 0, 0, 0];
            j[1..].copy_from_slice(&t.wrapping_sub(f + 5).to_le_bytes());
            let mut k5 = [0u8; 5];
            unsafe {
                k5.copy_from_slice(std::slice::from_raw_parts(f as usize as *const u8, 5));
                mem::write(f, &j);
            }
            kept.push((f, k5));
        }
        // The imports it calls: their slots a stand-in's for now.
        for op in ops {
            let Op::CallImport(g, _, pop) = *op else { continue };
            if imports.iter().any(|(h, _)| *h == g) {
                continue;
            }
            let most = ops.iter().filter_map(|o| if let Op::CallImport(h, k, _) = *o && h == g { Some(k & !KEEP) } else { None }).max().unwrap_or(0);
            let t = stand(cpu, kept.len() + imports.len() + 1, g, pop, most)?;
            imports.push((g, rd(g)));
            wr(g, t);
        }
        // The globals it reads or writes: the object for now (the game's
        // may not be made yet), put back after.
        let mut gs: Vec<(u32, u32)> = Vec::new();
        for &op in ops {
            if let Some(g) = global(op)
                && !gs.iter().any(|(h, _)| *h == g)
            {
                gs.push((g, rd(g)));
            }
        }
        WRITABLE.with_borrow_mut(|w| {
            w.clear();
            w.push((LOW, LOW + LEN));
            w.extend(gs.iter().map(|&(g, _)| (g, g + 4)));
        });
        // A method called at the object's word: on to the stand-in at once
        // (not sliding over what's written into the object, as code).
        crate::cpu::emu::trap(object, v);
        // Seeded (a round past the first ones): the object's first 16 KB of
        // words mixed (the object, 0, 1, small, 16 bits, a word of it), so
        // the ways 0x90909090 never takes are taken too.
        let fresh = |seed: u64| unsafe {
            mem::write(LOW, &blank);
            if seed != 0 {
                let mut x = seed ^ (at as u64) << 20;
                for i in 0..0x1000u32 {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    let r = (x >> 16) as u32;
                    let v = match r % 8 {
                        0..=2 => object,
                        3 => 0,
                        4 => 1,
                        5 => (r >> 3) % 16,
                        6 => (r >> 3) & 0xFFFF,
                        _ => object + 4 * ((r >> 3) % 0x400),
                    };
                    mem::write_u32(object + 4 * i, v);
                }
            }
            mem::write(code, &jump);
            for &(g, _) in &gs {
                mem::write_u32(g, object);
            }
        };
        let after = || {
            let bytes = unsafe { mem::slice(LOW, LEN) }.to_vec();
            let g: Vec<u32> = gs.iter().map(|&(g, _)| rd(g)).collect();
            (bytes, g)
        };
        let mut r = Ok(());
        let before = total;
        // First none answered 0, ours noting its calls; then those of them
        // a 0 is compared after answered 0 in turn (a 0 elsewhere the
        // original's fault too), the calls before the same.
        let mut zeros = vec![u32::MAX];
        let mut next = 0;
        let mut seed = 0u64;
        loop {
            // Then rounds of mixed objects, no call answered 0.
            let zero = if next < zeros.len() {
                next += 1;
                zeros[next - 1]
            } else if seed < ROUNDS {
                seed += 1;
                u32::MAX
            } else {
                break;
            };
            // Arguments into the object (a real's a pointer to its float, a
            // handle's read by some): each its own word.
            let args: Vec<u32> = (0..n).map(|i| object + 0x800 + 0x10 * i + 4 * (zero.wrapping_add(1) % 4)).collect();
            // ECX, EDX, EBX, ESI, EDI into it too (a method's this is read,
            // some read the caller's).
            let regs = hook::Regs32 { ecx: object + 0x40, edx: object + 0x80, ebx: object + 0xC0, esi: object + 0xE0, edi: object + 0x140 };
            let eax = object + 0x180;
            ZERO_AT.set(zero);
            // Ours first: where it reads or writes where nothing is, the
            // original faults too (the inputs not the game's): not run.
            fresh(seed);
            hook::call_regs(cpu, fill, regs, &[]);
            // The stack: ours's own (`exec`'s) below its return address,
            // and its arguments.
            WRITABLE.with_borrow_mut(|w| w.truncate(1 + gs.len()));
            CALLS.set(0);
            log::trace!("{at:#x}: ours, 0 at {zero}");
            RECORD.set(true);
            PROBE.set(true);
            FAULTED.set(false);
            CALL_OPS.with_borrow_mut(Vec::clear);
            let o = hook::call_regs_eax(cpu, ours_at, eax, regs, &args);
            RECORD.set(false);
            PROBE.set(false);
            let mut ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
            let (om, og) = after();
            if FAULTED.get() {
                skipped += 1;
                continue;
            }
            let made = CALL_OPS.with_borrow_mut(std::mem::take);
            if zero == u32::MAX && seed == 0 {
                zeros.extend(made.iter().enumerate().filter(|&(_, &i)| matches!(ops[i], Op::Call(..) | Op::CallReg(..) | Op::CallMem(..) | Op::CallImport(..)) && tested(ops, i)).map(|(k, _)| k as u32));
            }
            fresh(seed);
            hook::call_regs(cpu, fill, regs, &[]);
            CALLS.set(0);
            log::trace!("{at:#x}: the original");
            let t = hook::call_regs_eax(cpu, at, eax, regs, &args);
            let mut theirs = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
            let (tm, tg) = after();
            // Each call's own arguments (a stand-in notes the most its
            // function is given here): the op ours made it by says.
            for (i, &at_op) in made.iter().enumerate() {
                let k = match ops[at_op] {
                    Op::Call(_, k, _) | Op::CallReg(_, k, _) | Op::CallMem(_, _, k, _) | Op::CallImport(_, k, _) => k & !KEEP,
                    _ => n,
                } as usize;
                for v in [theirs.get_mut(i), ours.get_mut(i)].into_iter().flatten() {
                    v.truncate(6 + k);
                }
            }
            if t != o || theirs != ours {
                r = Err(format!("{at:#x} (0 at call {zero}, round {seed}): EAX the original {t:#x}, ours {o:#x}; calls the original {theirs:x?}, ours {ours:x?}"));
                break;
            }
            if tg != og {
                r = Err(format!("{at:#x} (0 at call {zero}, round {seed}): globals {:x?} the original {tg:x?}, ours {og:x?}", gs.iter().map(|g| g.0).collect::<Vec<_>>()));
                break;
            }
            if let Some(i) = (0..tm.len()).find(|&i| tm[i] != om[i]) {
                r = Err(format!("{at:#x} (0 at call {zero}, round {seed}): the object at {:#x}: the original {:x?}, ours {:x?}", LOW + i as u32, &tm[i..(i + 8).min(tm.len())], &om[i..(i + 8).min(om.len())]));
                break;
            }
            total += 1;
        }
        if total == before {
            untried += 1;
            log::debug!("{at:#x}: no input compared");
        }
        crate::cpu::emu::trap(0, 0);
        for (g, v) in imports.into_iter().rev() {
            wr(g, v);
        }
        for (f, k5) in kept.into_iter().rev() {
            unsafe { mem::write(f, &k5) };
        }
        for (g, v) in gs.into_iter().rev() {
            unsafe { mem::write_u32(g, v) };
        }
        r?;
    }
    log::info!("{} sites: {skipped} inputs where the original faults (or a loop doesn't end) left out; {untried} sites with none compared", sites.len());
    Ok(total)
}

pub fn all() -> Vec<Replacement> {
    let mut v: Vec<Replacement> = SITES.iter().map(|&(at, _, pop, _)| Replacement { name: "Native_Calls", at, starts: &[], pop, handler: native_h, check: Some(check), eax: false }).collect();
    v.extend(super::call_chains_sites::SITES.iter().map(|&(at, _, pop, _)| Replacement { name: "Call_Chain", at, starts: &[], pop, handler: chain_h, check: Some(check_chains), eax: false }));
    // WC3RUN_DESYNC: the function its probe is in (the turn's checksum
    // computed there) left the original's.
    if std::env::var_os("WC3RUN_DESYNC").is_some() {
        v.retain(|r| r.at != hook::DESYNC_IN);
    }
    // WC3RUN_SITES_OFF=<file>: the sites at its addresses (hex, one a
    // line) left off: finding which one a run goes wrong by.
    if let Some(off) = std::env::var_os("WC3RUN_SITES_OFF").and_then(|p| std::fs::read_to_string(p).ok()) {
        let off: std::collections::HashSet<u32> = off.lines().filter_map(|l| u32::from_str_radix(l.trim(), 16).ok()).collect();
        v.retain(|r| !off.contains(&r.at));
    }
    v
}
