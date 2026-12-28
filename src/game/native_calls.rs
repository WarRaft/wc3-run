//! Game.dll's functions of straight x86 (`tools/native_calls.py`): the
//! JASS natives (Native_Calls: `native_calls_sites.rs`) and the others
//! (Call_Chain: `call_chains_sites.rs`), as ops read from the DLL's code.
//! Ours runs them on the registers as the original does: the same reads
//! and writes of memory, the same branches, the same calls with the same
//! registers and arguments (the caller's EBX, ESI, EDI kept), its locals
//! where the original has them; a tail jump a call given the function's
//! own arguments.

use super::Replacement;
#[cfg(feature = "tables")]
use super::{call_chains_sites as chains, native_calls_sites as natives};
use crate::cpu::{Call, Cpu};
use super::live;
use crate::{hook, mem};

/// An op (r, s: registers by number: EAX 0, ECX 1, EDX 2, EBX 3, EBP 5,
/// ESI 6, EDI 7; 4 a scaled index's address, ours only). An operand is three words (kind, x, y): 0 register x, 1 the
/// constant x, 2 the dword at register x + y, 3 the byte there, 4 the
/// local at y, 5 the argument y, 6 the dword at x. A jump's target is an
/// op's index.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(feature = "tables"), allow(dead_code))]
pub enum Op {
    /// After a call that never returns (`exit`): never come to.
    Never,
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
    /// `mov ah..bh, operand`: r's bits 8 to 16.
    SetHigh(u32, u32, u32, u32),
    /// `op [s+o], r` (add 0, or 1, and 4, sub 5, xor 6).
    AluMemReg(u32, u32, u32, u32),
    /// `mov r, c` / `xor r, r`
    Imm(u32, u32),
    /// `mov r, [g]`
    Global(u32, u32),
    /// `mov [g], s`
    StoreGlobal(u32, u32),
    /// `mov dword [g], c`
    StoreGlobalImm(u32, u32),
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
    /// `mov [s+o], ah..bh`: r's bits 8 to 16
    StoreByteHigh(u32, u32, u32),
    /// `setcc byte [s+o]` (x86's condition number)
    StoreCC(u32, u32, u32),
    /// 16 bits (the 66 prefix). An operand (k, x, y): k 0 register x's
    /// low word, 1 the constant x, 2 the word at [x+y].
    /// `mov r16, w` (the register's high word kept)
    MovW(u32, u32, u32, u32),
    /// `mov word [s+o], r16`
    StoreW(u32, u32, u32),
    /// `mov word [s+o], c`
    StoreWImm(u32, u32, u32),
    /// `op r16, w` (add 0, or 1, and 4, sub 5, xor 6)
    AluW(u32, u32, u32, u32, u32),
    /// `op [s+o], (0 register x / 1 constant x)` at once for other threads
    /// too (`lock`; add 0, or 1, and 4, sub 5, xor 6, adc 24, sbb 25)
    AluMemAt(u32, u32, u32, u32, u32),
    /// `lock xadd [s+o], r`
    Xadd(u32, u32, u32),
    /// `xchg [s+o], r`
    Xchg(u32, u32, u32),
    /// `lock cmpxchg [s+o], r` (EAX)
    Cmpxchg(u32, u32, u32),
    /// `lock cmpxchg8b [s+o]` (EDX:EAX, ECX:EBX; after it only ZF read)
    Cmpxchg8b(u32, u32),
    /// `shld` (0) / `shrd` (1) `d, s, c` (c 0x100: CL)
    Shd(u32, u32, u32, u32),
    /// `bswap r`
    Bswap(u32),
    /// `mul`/`imul r8` (signed: 1): AX = AL * r8
    Mul8(u32, u32),
    /// `cmp a16, b16`
    CmpW(u32, u32, u32, u32, u32, u32),
    /// `test a16, b16`
    TestW(u32, u32, u32, u32, u32, u32),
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
    /// `op r8, operand` of AL, CL, DL, BL (add 0, or 1, and 4, sub 5, xor
    /// 6, neg 15, not 16; an operand's byte: k 3 the byte at [x+y]), the
    /// rest of the register kept
    AluB(u32, u32, u32, u32, u32),
    /// `op dword [g], c` of a global (add 0, or 1, and 4, sub 5, xor 6)
    AluGlobal(u32, u32, u32),
    /// `op dword [g], r` of a global
    AluGlobalReg(u32, u32, u32),
    /// `mul r` / `imul r` (signed 1): EDX:EAX EAX times r
    Mul(u32, u32),
    /// `op dword [s+o], c` (add 0, or 1, and 4, sub 5, xor 6).
    AluMem(u32, u32, u32, u32),
    /// `op byte [s+o], c` (80 /n): as [`Op::AluMem`], of a byte.
    AluMemB(u32, u32, u32, u32),
    /// `op word [s+o], c`.
    AluMemW(u32, u32, u32, u32),
    /// `op byte [s+o], r8` (al..bl).
    AluMemBR(u32, u32, u32, u32),
    /// `op word [s+o], r16`.
    AluMemWR(u32, u32, u32, u32),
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
    /// `push r`, written where the original's is: d bytes below the
    /// return address (an aligned frame's base), as the calls' `Esp`.
    Push(u32, u32),
    /// `push c` (d)
    PushImm(u32, u32),
    /// `sub esp, n` mid-way: a word of room at d (0 written), what the
    /// original has there the stack's leavings (the check compares it
    /// only once an op stores it).
    Room(u32),
    /// `push operand` (d; none in 1.26a's sites yet: MSVC loads first)
    #[allow(dead_code)]
    PushVal(u32, u32, u32, u32),
    /// `call T` of the last n pushed (the bytes T pops: the check's).
    Call(u32, u32, u32),
    /// `call r` of the last n pushed (the bytes it pops).
    CallReg(u32, u32, u32),
    /// `call [s+o]` of the last n pushed (the bytes it pops; none in
    /// 1.26a's sites yet: MSVC loads the method first).
    #[allow(dead_code)]
    CallMem(u32, u32, u32, u32),
    /// `call [g]` of a function's pointer in a global (not an import's
    /// slot), a method's way: the last n pushed (the bytes it pops).
    CallGlobal(u32, u32, u32),
    /// `call [g]` of an import's slot of the last n pushed (the bytes it
    /// pops).
    CallImport(u32, u32, u32),
    /// `jmp T` (the bytes T pops).
    Tail(u32, u32),
    /// `jmp r` (a native's)
    TailReg(u32),
    /// EAX not known at the `ret` after it (garbage the original leaves:
    /// a cookie's, `__alloca_probe`'s): the check doesn't compare it.
    EaxUndef,
    /// `__alloca_probe`'s leavings (after `Frame`): ECX and its return
    /// address, 8 and 4 bytes under the place `d` bytes below the
    /// function's return address (its `push ecx`, its call's). A function
    /// may read the first as a local its callee writes (0x6F5C25C0).
    Probe(u32, u32),
    /// `jmp [g]`: a tail call of a function's pointer in a global (not
    /// an import's slot)
    TailGlobal(u32),
    /// `seto r8` after a Mul: r's low byte its overflow
    SetO(u32),
    /// An aligned frame's start (`push ebp; mov ebp, esp; and esp, -a; sub
    /// esp, n`): the locals n bytes below the base aligned to a
    AlignFrame(u32, u32),
    /// r the return address's place plus o (an aligned frame's EBP: -4)
    EspAddr(u32, u32),
    /// `jmp [slot]`: a tail call of an import (the bytes it pops)
    TailImport(u32, u32),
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
    /// `div r` (0) / `idiv r` (1): EDX:EAX by r, the quotient in EAX, the
    /// remainder in EDX (by 0, or a quotient past 32 bits: the original's
    /// #DE; the check's input left out, the game's a panic).
    Div(u32, u32),
    /// `cdq`: EDX EAX's sign.
    Cdq,
    // The x87, on the guest's own FPU (`emu::fpu`, as its `exec` does
    // each). A memory operand: kind (2 [r+o], 4 a local, 5 an argument,
    // 6 a global), x, y; a size 4/8 (float, double), 0x100 | 2/4/8 an
    // integer's.
    /// `fld m`
    FLd(u32, u32, u32, u32),
    /// `fild m`
    FILd(u32, u32, u32, u32),
    /// `fld st(i)`
    FLdSt(u32),
    /// `fldz` (0), `fld1` (1)
    FConst(u32),
    /// ST0 = ST0 op m (op: add, sub, subr, mul, div, divr).
    FArith(u32, u32, u32, u32, u32),
    /// ST(dst) = ST(dst) op ST(src), then a pop if the last.
    FArithSt(u32, u32, u32, u32),
    /// `fst`/`fstp m` (a float, a double)
    FSt(u32, u32, u32, u32, u32),
    /// `fist`/`fistp m`
    FISt(u32, u32, u32, u32, u32),
    /// `fst`/`fstp st(i)`
    FStSt(u32, u32),
    /// `fcom`/`fcomp m`: ST0 with it, then the pops.
    FCom(u32, u32, u32, u32, u32),
    /// `fcom`/`fucom` `st(i)`, `fcompp`: ST0 with ST(i), then the pops.
    FComSt(u32, u32),
    /// `ftst`
    #[allow(dead_code)]
    FTst,
    /// `fxch st(i)`
    FXch(u32),
    /// `fchs` (0), `fabs` (1)
    FChs(u32),
    /// `fnstsw ax`
    FStsw,
    /// `fldcw m16`
    FLdcw(u32, u32, u32),
    /// `fnstcw m16`
    FStcw(u32, u32, u32),
    /// `test ah/ch/dh/bh, c` (the register's second byte)
    TestHigh(u32, u32),
    /// `add esp, 4n` of words pushed (calls' that left them): nothing to
    /// do, the pushes being where the original's are.
    #[allow(dead_code)]
    Drop(u32),
    /// `movzx r, s8/s16` / `movsx`: `bits | shift << 8 | signed << 16`
    /// (al 8, ah `8 | 8 << 8`, ax 16; no flags)
    Movzx(u32, u32, u32),
    /// `[rep] movsd` (4) / `movsb` (1): ESI to EDI, ECX times with rep
    /// (forward: the direction flag clear).
    Movs(u32, u32),
    /// `[rep] stosd` / `stosb`: EAX to EDI.
    Stos(u32, u32),
    /// `pop r` of a kept register: as it came.
    RestoreReg(u32),
}

/// The check's: whether `a..a + n` may be read or written (not: the
/// original faults there too; ours goes on reading 0, noted).
/// The check's: an input ours leaves out, and why (`fault`'s numbers,
/// counted over the sites with none compared): 0 a call given up inside
/// ours, 1 a read where nothing is, 2 a write outside the object, the
/// globals and the stack, 3 past `STEPS`, 4 a divide's fault, 5 a `rep`
/// count past `STEPS`, 6 a method not the object's, 7 past `CALLS_MOST`, 8
/// a tail jump through a pointer not the object's.
fn fault(why: u8) {
    FAULTED.set(true);
    WHY.set(why);
}

thread_local! {
    static WHY: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    /// The first address of the run where nothing is (0: none).
    static NOWHERE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn nowhere(a: u32, n: u32) {
    if FAULTED.get() {
        return;
    }
    if !mem::readable(a, n) {
        NOWHERE.set(if mem::readable(a, 1) { a.wrapping_add(n - 1) } else { a });
    } else if DATA.contains(&a) {
        // A write into Game.dll's own data (`mov [t + eax*4], ecx`).
        NOWHERE.set(a);
    }
}

fn fine(a: u32, n: u32) -> bool {
    if !PROBE.get() || mem::readable(a, n) {
        return true;
    }
    nowhere(a, n);
    fault(1);
    false
}

/// `WC3RUN_LIVE`'s: ours's reads and writes, on its view of the memory.
#[cold]
fn live_rd(a: u32, n: u32) -> u32 {
    live::read(a, n).unwrap_or_else(|| {
        fault(1);
        0
    })
}

#[cold]
fn live_wr(a: u32, n: u32, v: u32) {
    if !live::write(a, n, v) {
        fault(2);
    }
}

fn rd(a: u32) -> u32 {
    if PROBE.get() && live::on() {
        return live_rd(a, 4);
    }
    if !fine(a, 4) {
        return 0;
    }
    unsafe { mem::read_u32(a) }
}

fn rd8(a: u32) -> u32 {
    if PROBE.get() && live::on() {
        return live_rd(a, 1);
    }
    if !fine(a, 1) {
        return 0;
    }
    unsafe { *(a as usize as *const u8) as u32 }
}

fn rd16(a: u32) -> u32 {
    if PROBE.get() && live::on() {
        return live_rd(a, 2);
    }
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
        nowhere(a, n);
        fault(2);
        return false;
    }
    fine(a, n)
}

fn wr(a: u32, v: u32) {
    if PROBE.get() && live::on() {
        return live_wr(a, 4, v);
    }
    if fine_w(a, 4) {
        unsafe { mem::write_u32(a, v) }
    }
}

fn wr16(a: u32, v: u32) {
    if PROBE.get() && live::on() {
        return live_wr(a, 2, v);
    }
    if fine_w(a, 2) {
        unsafe { mem::write(a, &(v as u16).to_le_bytes()) }
    }
}

fn wr8(a: u32, v: u32) {
    if PROBE.get() && live::on() {
        return live_wr(a, 1, v);
    }
    if fine_w(a, 1) {
        unsafe { mem::write(a, &[v as u8]) }
    }
}

/// The word at `a` made `f` of it, no other thread's write between (the
/// emulator's own `lock`); what it was.
fn at_once(a: u32, f: impl Fn(u32) -> u32) -> u32 {
    if live::on() {
        let was = rd(a);
        wr(a, f(was));
        return was;
    }
    if !fine_w(a, 4) {
        return 0;
    }
    mem::journal(a, 4);
    crate::cpu::emu::exec::atomic(a, 4, f).0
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
    /// 16 bits wide
    word: bool,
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
        let (sign, mask) = if self.byte {
            (0x80, 0xFF)
        } else if self.word {
            (0x8000, 0xFFFF)
        } else {
            (0x8000_0000, u32::MAX)
        };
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
            // Parity: of the result's low byte, an even count of ones.
            _ => (res & 0xFF).count_ones() % 2 == 0,
        };
        v != (cc & 1 == 1)
    }
}

/// The ops of a function of n stack words called with ESP `esp` (its
/// return address; the arguments above, read where they are each time),
/// the registers as they came, the locals at `frame`;
/// `call(f, registers, args)` a call (EAX, ECX, EDX back; EBX, ESI, EDI
/// kept). (EAX, EDX) at the end.
/// `top`: the return address's place (an aligned frame's base), the pushes
/// `Push`'s bytes below it. `call(f, registers, how)`: `Ok(k)` the k words
/// pushed last its arguments, in place; `Err(args)` these (a tail call's).
pub fn run(ops: &[Op], n: u32, esp: u32, top: u32, regs: [u32; 8], frame: u32, mut call: impl FnMut(u32, [u32; 8], Result<u32, Vec<u32>>) -> (u32, u32, u32)) -> (u32, u32, u32) {
    // A site whose exits are all tail jumps through pointers: its own (the
    // check's runs call the target and return).
    let real_tail = REAL_TAIL.replace(false) && !PROBE.get();
    let mut r = regs;
    let kept = regs;
    let mut fl = Flags::default();
    // The overflow of the last Mul (for SetO).
    let mut over = false;
    let arg = |i: u32| esp + 4 + 4 * i;
    let args = || (0..n).map(|i| rd(arg(i))).collect::<Vec<u32>>();
    let val = |r: &[u32; 8], k: u32, x: u32, y: u32| -> u32 {
        match k {
            0 => r[x as usize],
            1 => x,
            2 => rd(r[x as usize].wrapping_add(y)),
            3 => rd8(r[x as usize].wrapping_add(y)),
            4 => rd(frame.wrapping_add(y)),
            5 => rd(arg(y)),
            // ah..bh
            9 => r[x as usize] >> 8 & 0xFF,
            _ => rd(x),
        }
    };
    // A 16-bit operand: a register's low word, a constant, the word at
    // [x+y].
    let w16 = |r: &[u32; 8], k: u32, x: u32, y: u32| -> u32 {
        match k {
            0 => r[x as usize] & 0xFFFF,
            1 => x & 0xFFFF,
            _ => rd16(r[x as usize].wrapping_add(y)),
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
        if steps > STEPS && PROBE.get() && !live::on() {
            fault(3);
            return (0, 0, 0);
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
            Op::SetHigh(d, k, x, y) => r[d as usize] = r[d as usize] & !0xFF00 | (val(&r, k, x, y) & 0xFF) << 8,
            Op::AluMemReg(kind, s, o, v) => {
                let at = r[s as usize].wrapping_add(o);
                let (a, b) = (rd(at), r[v as usize]);
                let res = alu(kind, a, b);
                wr(at, res);
                fl = Flags { a, b, res, by: by(kind), byte: false, word: false };
            }
            Op::Imm(d, c) => r[d as usize] = c,
            Op::Global(d, g) => r[d as usize] = rd(g),
            Op::StoreGlobal(g, s) => wr(g, r[s as usize]),
            Op::StoreGlobalImm(g, c) => wr(g, c),
            Op::Field(d, s, o) => r[d as usize] = rd(r[s as usize].wrapping_add(o)),
            Op::FieldB(d, s, o) => r[d as usize] = rd8(r[s as usize].wrapping_add(o)),
            Op::FieldW(d, s, o) => r[d as usize] = rd16(r[s as usize].wrapping_add(o)),
            Op::StoreField(s, o, v) => wr(r[s as usize].wrapping_add(o), r[v as usize]),
            Op::StoreFieldImm(s, o, c) => wr(r[s as usize].wrapping_add(o), c),
            Op::StoreByte(s, o, v) => wr8(r[s as usize].wrapping_add(o), r[v as usize]),
            Op::StoreByteHigh(s, o, v) => wr8(r[s as usize].wrapping_add(o), r[v as usize] >> 8 & 0xFF),
            Op::StoreCC(s, o, cc) => wr8(r[s as usize].wrapping_add(o), fl.cc(cc) as u32),
            Op::MovW(d, k, x, y) => r[d as usize] = r[d as usize] & !0xFFFF | w16(&r, k, x, y),
            Op::StoreW(s, o, v) => wr16(r[s as usize].wrapping_add(o), r[v as usize] & 0xFFFF),
            Op::StoreWImm(s, o, c) => wr16(r[s as usize].wrapping_add(o), c & 0xFFFF),
            Op::AluW(kind, d, k, x, y) => {
                let a = r[d as usize] & 0xFFFF;
                let b = w16(&r, k, x, y);
                let res = alu(kind, a, b) & 0xFFFF;
                r[d as usize] = r[d as usize] & !0xFFFF | res;
                // neg: `cmp 0, a`'s flags.
                fl = if kind == 15 {
                    Flags { a: 0, b: a, res, by: By::Sub, byte: false, word: true }
                } else {
                    Flags { a, b, res, by: by(kind), byte: false, word: true }
                };
            }
            Op::AluMemAt(kind, s, o, k, x) => {
                let b = if k == 0 { r[x as usize] } else { x };
                let carry = fl.carry() as u32;
                let f = |a: u32| match kind {
                    24 => a.wrapping_add(b).wrapping_add(carry),
                    25 => a.wrapping_sub(b).wrapping_sub(carry),
                    _ => alu(kind, a, b),
                };
                let a = at_once(r[s as usize].wrapping_add(o), f);
                fl = Flags { a, b, res: f(a), by: by(kind), byte: false, word: false };
            }
            Op::Xadd(s, o, v) => {
                let b = r[v as usize];
                let a = at_once(r[s as usize].wrapping_add(o), |a| a.wrapping_add(b));
                r[v as usize] = a;
                fl = Flags { a, b, res: a.wrapping_add(b), by: By::Add, byte: false, word: false };
            }
            Op::Xchg(s, o, v) => {
                let b = r[v as usize];
                r[v as usize] = at_once(r[s as usize].wrapping_add(o), |_| b);
            }
            Op::Cmpxchg(s, o, v) => {
                let (want, new) = (r[0], r[v as usize]);
                let a = at_once(r[s as usize].wrapping_add(o), |a| if a == want { new } else { a });
                r[0] = a;
                fl = Flags { a: want, b: a, res: want.wrapping_sub(a), by: By::Sub, byte: false, word: false };
            }
            Op::Cmpxchg8b(s, o) => {
                let at = r[s as usize].wrapping_add(o);
                let (want, new) = (r[0] as u64 | (r[2] as u64) << 32, r[3] as u64 | (r[1] as u64) << 32);
                let was = if live::on() {
                    let was = rd(at) as u64 | (rd(at + 4) as u64) << 32;
                    if was == want {
                        wr(at, new as u32);
                        wr(at + 4, (new >> 32) as u32);
                    }
                    was
                } else if !fine_w(at, 8) {
                    0
                } else {
                    mem::journal(at, 8);
                    crate::cpu::emu::exec::atomic8(at, want, new)
                };
                (r[0], r[2]) = (was as u32, (was >> 32) as u32);
                fl = Flags { a: 0, b: 0, res: (was != want) as u32, by: By::Other, byte: false, word: false };
            }
            Op::Shd(right, d, s, c) => {
                let c = if c == 0x100 { r[1] } else { c } & 31;
                let (a, b) = (r[d as usize], r[s as usize]);
                if c != 0 {
                    r[d as usize] = if right == 1 { a >> c | b << (32 - c) } else { a << c | b >> (32 - c) };
                }
            }
            Op::Bswap(d) => r[d as usize] = r[d as usize].swap_bytes(),
            Op::Mul8(signed, s) => {
                let (a, b) = (r[0], r[s as usize]);
                let v = if signed != 0 { (a as i8 as i32 * b as i8 as i32) as u32 } else { (a & 0xFF) * (b & 0xFF) };
                r[0] = a & !0xFFFF | v & 0xFFFF;
            }
            Op::CmpW(k, x, y, k2, x2, y2) | Op::TestW(k, x, y, k2, x2, y2) => {
                let (a, b) = (w16(&r, k, x, y), w16(&r, k2, x2, y2));
                fl = if matches!(op, Op::CmpW(..)) {
                    Flags { a, b, res: a.wrapping_sub(b) & 0xFFFF, by: By::Sub, byte: false, word: true }
                } else {
                    Flags { a, b, res: a & b, by: By::Other, byte: false, word: true }
                };
            }
            Op::StoreByteImm(s, o, c) => wr8(r[s as usize].wrapping_add(o), c),
            Op::Lea(d, s, o) => r[d as usize] = r[s as usize].wrapping_add(o),
            Op::Move(d, s) => r[d as usize] = r[s as usize],
            Op::Alu(kind, d, k, x, y) => {
                let a = r[d as usize];
                let b = val(&r, k, x, y);
                // sbb r, r; adc, sbb (the carry in; the flags after not
                // read, the decoder's).
                let carry = fl.carry() as u32;
                let res = match kind {
                    18 => if fl.carry() { u32::MAX } else { 0 },
                    24 => a.wrapping_add(b).wrapping_add(fl.carry() as u32),
                    25 => a.wrapping_sub(b).wrapping_sub(fl.carry() as u32),
                    _ => alu(kind, a, b),
                };
                r[d as usize] = res;
                if kind == 19 || kind == 20 {
                    // rol, ror: the flags not known after (the decoder's).
                } else if kind == 15 {
                    // neg: the flags of `0 - a`.
                    fl = Flags { a: 0, b: a, res, by: By::Sub, byte: false, word: false };
                } else if kind == 18 {
                    // sbb r, r: of `0 - the carry`.
                    fl = Flags { a: 0, b: carry, res, by: By::Sub, byte: false, word: false };
                } else if kind != 16 {
                    fl = Flags { a, b, res, by: by(kind), byte: false, word: false };
                }
            }
            Op::AluB(kind, d, k, x, y) => {
                let a = r[d as usize] & 0xFF;
                let b = val(&r, k, x, y) & 0xFF;
                let carry = fl.carry() as u32;
                // sar of a byte: its sign.
                let res = if kind == 18 {
                    if fl.carry() { 0xFF } else { 0 }
                } else if kind == 12 {
                    ((a as u8 as i8 as i32) >> (b & 31)) as u32 & 0xFF
                } else {
                    alu(kind, a, b) & 0xFF
                };
                r[d as usize] = r[d as usize] & !0xFF | res;
                if kind == 15 {
                    fl = Flags { a: 0, b: a, res, by: By::Sub, byte: true, word: false };
                } else if kind == 18 {
                    fl = Flags { a: 0, b: carry, res, by: By::Sub, byte: true, word: false };
                } else if kind != 16 {
                    fl = Flags { a, b, res, by: by(kind), byte: true, word: false };
                }
            }
            Op::AluGlobalReg(kind, g, v) => {
                let (a, b) = (rd(g), r[v as usize]);
                let res = alu(kind, a, b);
                wr(g, res);
                fl = Flags { a, b, res, by: by(kind), byte: false, word: false };
            }
            Op::AluGlobal(kind, g, c) => {
                let a = rd(g);
                let res = alu(kind, a, c);
                wr(g, res);
                fl = Flags { a, b: c, res, by: by(kind), byte: false, word: false };
            }
            Op::Mul(signed, s) => {
                let p = if signed != 0 { (r[0] as i32 as i64).wrapping_mul(r[s as usize] as i32 as i64) as u64 } else { r[0] as u64 * r[s as usize] as u64 };
                r[0] = p as u32;
                r[2] = (p >> 32) as u32;
                over = if signed != 0 { r[2] != ((r[0] as i32) >> 31) as u32 } else { r[2] != 0 };
            }
            Op::SetO(d) => r[d as usize] = r[d as usize] & !0xFF | over as u32,
            Op::AluMemB(kind, s, o, c) => {
                let at = r[s as usize].wrapping_add(o);
                let a = rd8(at);
                let res = alu(kind, a, c) & 0xFF;
                wr8(at, res);
                fl = Flags { a, b: c, res, by: by(kind), byte: true, word: false };
            }
            Op::AluMemBR(kind, s, o, v) => {
                let at = r[s as usize].wrapping_add(o);
                let (a, b) = (rd8(at), r[v as usize] & 0xFF);
                let res = alu(kind, a, b) & 0xFF;
                wr8(at, res);
                fl = Flags { a, b, res, by: by(kind), byte: true, word: false };
            }
            Op::AluMemWR(kind, s, o, v) => {
                let at = r[s as usize].wrapping_add(o);
                let (a, b) = (rd16(at), r[v as usize] & 0xFFFF);
                let res = alu(kind, a, b) & 0xFFFF;
                wr16(at, res);
                fl = Flags { a, b, res, by: by(kind), byte: false, word: true };
            }
            Op::AluMemW(kind, s, o, c) => {
                let at = r[s as usize].wrapping_add(o);
                let a = rd16(at);
                let res = alu(kind, a, c) & 0xFFFF;
                wr16(at, res);
                fl = Flags { a, b: c, res, by: by(kind), byte: false, word: true };
            }
            Op::AluMem(kind, s, o, c) => {
                let at = r[s as usize].wrapping_add(o);
                let a = rd(at);
                let res = alu(kind, a, c);
                wr(at, res);
                fl = Flags { a, b: c, res, by: by(kind), byte: false, word: false };
            }
            Op::Cmp(k, x, y, k2, x2, y2) | Op::CmpB(k, x, y, k2, x2, y2) => {
                let (a, b) = (val(&r, k, x, y), val(&r, k2, x2, y2));
                fl = Flags { a, b, res: a.wrapping_sub(b), by: By::Sub, byte: matches!(op, Op::CmpB(..)), word: false };
            }
            Op::Test(k, x, y, k2, x2, y2) | Op::TestB(k, x, y, k2, x2, y2) => {
                let (a, b) = (val(&r, k, x, y), val(&r, k2, x2, y2));
                fl = Flags { a, b, res: a & b, by: By::Other, byte: matches!(op, Op::TestB(..)), word: false };
            }
            Op::SetCC(d, cc) => r[d as usize] = r[d as usize] & !0xFF | fl.cc(cc) as u32,
            Op::Jcc(cc, to) => {
                if fl.cc(cc) {
                    pc = to as usize;
                }
            }
            Op::Jmp(to) => pc = to as usize,
            Op::Div(signed, s) => {
                let d = r[s as usize];
                let q = if signed != 0 {
                    let n = ((r[2] as u64) << 32 | r[0] as u64) as i64;
                    let d = d as i32 as i64;
                    n.checked_div(d).zip(n.checked_rem(d)).filter(|&(q, _)| i32::try_from(q).is_ok()).map(|(q, m)| (q as u32, m as u32))
                } else {
                    let n = (r[2] as u64) << 32 | r[0] as u64;
                    let d = d as u64;
                    (d != 0).then(|| (n / d, n % d)).filter(|&(q, _)| q <= u32::MAX as u64).map(|(q, m)| (q as u32, m as u32))
                };
                match q {
                    Some((q, m)) => {
                        r[0] = q;
                        r[2] = m;
                    }
                    None if PROBE.get() => {
                        fault(4);
                        return (0, 0, 0);
                    }
                    None => panic!("a division the original faults on (#DE): {:#x}:{:#x} by {d:#x}", r[2], r[0]),
                }
            }
            Op::Cdq => r[2] = ((r[0] as i32) >> 31) as u32,
            Op::FLd(..)
            | Op::FILd(..)
            | Op::FLdSt(_)
            | Op::FConst(_)
            | Op::FArith(..)
            | Op::FArithSt(..)
            | Op::FSt(..)
            | Op::FISt(..)
            | Op::FStSt(..)
            | Op::FCom(..)
            | Op::FComSt(..)
            | Op::FTst
            | Op::FXch(_)
            | Op::FChs(_)
            | Op::FStsw
            | Op::FLdcw(..)
            | Op::FStcw(..) => {
                use crate::cpu::emu::fpu;
                let at = |r: &[u32; 8], k: u32, x: u32, y: u32| match k {
                    2 => r[x as usize].wrapping_add(y),
                    4 => frame.wrapping_add(y),
                    8 => top.wrapping_sub(y),
                    5 => arg(y),
                    _ => x,
                };
                let real = |a: u32, code: u32| -> f64 {
                    match code {
                        4 => f32::from_bits(rd(a)) as f64,
                        8 => f64::from_bits(rd(a) as u64 | (rd(a + 4) as u64) << 32),
                        0x102 => rd16(a) as u16 as i16 as f64,
                        0x104 => rd(a) as i32 as f64,
                        _ => (rd(a) as u64 | (rd(a + 4) as u64) << 32) as i64 as f64,
                    }
                };
                let f = &mut crate::cpu::emu::state().expect("the emulator's state (x87 ops)").fpu;
                match op {
                    Op::FLd(k, x, y, c) => f.push(real(at(&r, k, x, y), c)),
                    Op::FILd(k, x, y, c) => f.push(real(at(&r, k, x, y), 0x100 | c)),
                    Op::FLdSt(i) => fpu::load_st(f, i),
                    Op::FConst(c) => f.push(c as f64),
                    Op::FArith(o, k, x, y, c) => fpu::arith_with(f, o, 0, real(at(&r, k, x, y), c), false),
                    Op::FArithSt(o, d, s, pop) => {
                        let b = f.get(s);
                        fpu::arith_with(f, o, d, b, pop != 0);
                    }
                    Op::FSt(k, x, y, c, pop) => {
                        let a = at(&r, k, x, y);
                        let v = f.get(0);
                        if c == 4 {
                            wr(a, f.to_f32(v));
                        } else {
                            // A signaling NaN stored quiet (as to a float).
                            let b = if v.is_nan() { v.to_bits() | 1 << 51 } else { v.to_bits() };
                            wr(a, b as u32);
                            wr(a + 4, (b >> 32) as u32);
                        }
                        if pop != 0 {
                            f.pop();
                        }
                    }
                    Op::FISt(k, x, y, c, pop) => {
                        let a = at(&r, k, x, y);
                        let v = f.get(0);
                        let i = fpu::to_int(f, v, c * 8, false);
                        match c {
                            2 => wr16(a, i as u32),
                            4 => wr(a, i as u32),
                            _ => {
                                wr(a, i as u32);
                                wr(a + 4, (i >> 32) as u32);
                            }
                        }
                        if pop != 0 {
                            f.pop();
                        }
                    }
                    Op::FStSt(i, pop) => fpu::store_st(f, i, pop != 0),
                    Op::FCom(k, x, y, c, pops) => fpu::compare_with(f, real(at(&r, k, x, y), c), pops),
                    Op::FComSt(i, pops) => {
                        let b = f.get(i);
                        fpu::compare_with(f, b, pops);
                    }
                    Op::FTst => fpu::compare_with(f, 0.0, 0),
                    Op::FXch(i) => fpu::exchange(f, i),
                    Op::FChs(abs) => fpu::sign(f, abs != 0),
                    Op::FStsw => r[0] = r[0] & !0xFFFF | f.sw() as u32,
                    Op::FLdcw(k, x, y) => f.cw = fpu::control(rd16(at(&r, k, x, y)) as u16),
                    Op::FStcw(k, x, y) => wr16(at(&r, k, x, y), f.cw as u32),
                    _ => unreachable!(),
                }
                if PROBE.get() && FAULTED.get() {
                    return (0, 0, 0);
                }
            }
            Op::Drop(_) => {}
            Op::Movzx(d, s, how) => {
                let bits = how & 0xFF;
                let v = (r[s as usize] >> (how >> 8 & 0xFF)) & ((1u32 << bits) - 1);
                r[d as usize] = if how >> 16 & 1 != 0 { (((v << (32 - bits)) as i32) >> (32 - bits)) as u32 } else { v };
            }
            Op::TestHigh(s, c) => {
                let a = r[s as usize] >> 8 & 0xFF;
                fl = Flags { a, b: c, res: a & c, by: By::Other, byte: true, word: false };
            }
            Op::Movs(sz, rep) | Op::Stos(sz, rep) => {
                let count = if rep != 0 { r[1] } else { 1 };
                if PROBE.get() && count > STEPS && !live::on() {
                    fault(5);
                    return (0, 0, 0);
                }
                let movs = matches!(op, Op::Movs(..));
                for _ in 0..count {
                    let v = if !movs {
                        r[0]
                    } else if sz == 4 {
                        rd(r[6])
                    } else if sz == 2 {
                        rd16(r[6])
                    } else {
                        rd8(r[6])
                    };
                    if sz == 4 {
                        wr(r[7], v)
                    } else if sz == 2 {
                        wr16(r[7], v)
                    } else {
                        wr8(r[7], v)
                    }
                    if PROBE.get() && FAULTED.get() {
                        return (0, 0, 0);
                    }
                    if movs {
                        r[6] = r[6].wrapping_add(sz);
                    }
                    r[7] = r[7].wrapping_add(sz);
                }
                if rep != 0 {
                    r[1] = 0;
                }
            }
            Op::Switch(s, n) => {
                let v = r[s as usize];
                assert!(v < n, "a switch's {v} past its {n} (bounded before it)");
                pc += v as usize;
            }
            Op::Push(s, d) => wr(top.wrapping_sub(d), r[s as usize]),
            Op::PushImm(c, d) => wr(top.wrapping_sub(d), c),
            // (`live`: what the original has there, the stack's leavings.)
            Op::Room(d) => {
                if !live::on() {
                    wr(top.wrapping_sub(d), 0)
                }
            }
            Op::PushVal(k, x, y, d) => {
                let v = val(&r, k, x, y);
                wr(top.wrapping_sub(d), v)
            }
            Op::Call(f, n, _) | Op::CallReg(f, n, _) | Op::CallMem(f, _, n, _) | Op::CallImport(f, n, _) | Op::CallGlobal(f, n, _) => {
                let f = match op {
                    Op::CallReg(s, ..) => r[s as usize],
                    Op::CallGlobal(g, ..) => rd(g),
                    Op::CallMem(s, o, ..) => rd(r[s as usize].wrapping_add(o)),
                    Op::CallImport(g, ..) => rd(g),
                    _ => f,
                };
                // KEEP: a cdecl call whose words a later call pops with its
                // own: passed, left for it.
                let k = n & !KEEP;
                if RECORD.get() {
                    CALL_OPS.with_borrow_mut(|v| v.push(pc - 1));
                }
                // A method not the object's (nowhere in it, nor in the first
                // 64 KB, which go to its stand-in too): the game's code on
                // the check's inputs (the original's too): not run.
                // But a method of Game.dll's the check put a stand-in at
                // (`PATCHED`): as a direct call's.
                let mut patched = false;
                if PROBE.get()
                    && !live::on()
                    && let Op::CallReg(_, _, pop) | Op::CallMem(_, _, _, pop) | Op::CallGlobal(_, _, pop) = op
                    && !(low()..code()).contains(&f)
                    && f >= 0x1_0000
                {
                    patched = PATCHED.with_borrow(|p| p.contains(&(f, pop)));
                    if !patched {
                        if !FAULTED.get() && PATCHED.with_borrow(|p| p.iter().all(|m| m.0 != f)) {
                            METHOD_IN.set(Some((f, pop, k)));
                        }
                        fault(6);
                    }
                }
                // Calls past CALLS_MOST: a loop the 0x90 fill makes long (its
                // answers, written into the object, are the methods' NOP
                // slide's bytes then: `enter`): as a loop not ending.
                if PROBE.get() && !live::on() && CALLS.get() > if WIDE.get().is_some() { CALLS_WIDE } else { CALLS_MOST }.max(ops.len() as u32) {
                    fault(7);
                }
                // (Only the check's: its last input may leave it set, and the
                // game goes on after it.)
                if PROBE.get() && FAULTED.get() {
                    return (0, 0, 0);
                }
                if RECORD.get()
                    && !patched
                    && let Op::CallReg(_, _, pop) | Op::CallMem(_, _, _, pop) | Op::CallGlobal(_, _, pop) = op
                {
                    METHODS.with_borrow_mut(|m| m.push((pop, k)));
                }
                (r[0], r[1], r[2]) = call(f, r, Ok(k));
            }
            Op::Tail(_, _) | Op::TailImport(_, _) => {
                let f = match op {
                    Op::Tail(f, _) => f,
                    Op::TailImport(g, _) => rd(g),
                    _ => unreachable!(),
                };
                if real_tail {
                    // A `TAIL_ONLY` site's jump to a function whose exits
                    // are all such: on to it, ESP as it came.
                    TAIL_TO.set(Some((f, r)));
                    return (0, 0, 0);
                }
                if RECORD.get() {
                    CALL_OPS.with_borrow_mut(|v| v.push(pc - 1));
                }
                ESP.set(0);
                return call(f, r, Err(args()));
            }
            Op::TailReg(_) | Op::TailGlobal(_) => {
                let f = match op {
                    Op::TailReg(s) => r[s as usize],
                    Op::TailGlobal(g) => rd(g),
                    _ => unreachable!(),
                };
                if PROBE.get() && !live::on() && !(low()..code()).contains(&f) {
                    fault(8);
                    return (0, 0, 0);
                }
                if real_tail {
                    TAIL_TO.set(Some((f, r)));
                    return (0, 0, 0);
                }
                if RECORD.get() {
                    CALL_OPS.with_borrow_mut(|v| v.push(pc - 1));
                    // The stub pops as the function's other exits (`ret n`).
                    let pop = ops.iter().find_map(|o| if let Op::RetN(k) = *o { Some(k) } else { None }).unwrap_or(0);
                    METHODS.with_borrow_mut(|m| m.push((pop, n)));
                }
                ESP.set(0);
                return call(f, r, Err(args()));
            }
            Op::EaxUndef => EAX_UNDEF.set(true),
            Op::Never => {
                assert!(PROBE.get(), "past a call of `exit`");
                fault(9);
                return (0, 0, 0);
            }
            // (`live`: the original's `_chkstk` was called from its
            // trampoline: another return address.)
            Op::Probe(..) if live::on() => {}
            Op::Probe(d, ret) => {
                wr(esp.wrapping_sub(d + 8), r[1]);
                wr(esp.wrapping_sub(d + 4), ret);
            }
            Op::Ret | Op::RetN(_) => return (r[0], r[1], r[2]),
            Op::Frame(_) | Op::AlignFrame(..) => {}
            Op::EspAddr(d, o) => r[d as usize] = esp.wrapping_add(o),
            Op::Esp(b) => ESP.set(b),
            Op::Local(d, o) => r[d as usize] = frame.wrapping_add(o),
            Op::LoadLocal(d, o) => r[d as usize] = rd(frame.wrapping_add(o)),
            Op::StoreLocal(o, s) => wr(frame.wrapping_add(o), r[s as usize]),
            Op::StoreLocalImm(o, c) => wr(frame.wrapping_add(o), c),
            Op::RestoreReg(d) => r[d as usize] = kept[d as usize],
        }
    }
    (r[0], r[1], r[2])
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
        19 => a.rotate_left(b & 31),
        20 => a.rotate_right(b & 31),
        _ => !a,
    }
}

/// Built without the tables: nothing to interpret or to check.
#[cfg(not(feature = "tables"))]
mod natives {
    pub const SITES: &[super::Site] = &[];
    pub const REGS: &[u32] = &[];
}
#[cfg(not(feature = "tables"))]
use natives as chains;

type Site = (u32, u32, u16, &'static [Op]);

fn native_h(c: &mut Call) -> u64 {
    run_site(c, natives::SITES)
}

fn chain_h(c: &mut Call) -> u64 {
    run_site(c, chains::SITES)
}

/// A site its callers read ECX or EDX of (or its tail's callee may write
/// what they take for left alone): every register as the original leaves it.
pub fn exact(at: u32) -> bool {
    natives::REGS.binary_search(&at).is_ok() || chains::REGS.binary_search(&at).is_ok()
}

/// Whether a handler is one of the sites' (so `native` has it too, but
/// one whose bytes popped its thunk doesn't know).
pub fn ops_of(h: fn(&mut Call) -> u64) -> bool {
    [native_h as fn(&mut Call) -> u64, chain_h, exact_native_h, exact_chain_h].into_iter().any(|o| std::ptr::fn_addr_eq(o, h))
}

/// Where a call of `at` goes: there, but the check's of a recursive site's
/// own start to its stand-in (`SELF_TO`).
#[inline]
pub fn stands_for(at: u32) -> u32 {
    let (me, to) = SELF_TO.get();
    if me != 0 && at == me { to } else { at }
}

fn exact_native_h(c: &mut Call) -> u64 {
    run_site_as(c, natives::SITES, true)
}

fn exact_chain_h(c: &mut Call) -> u64 {
    run_site_as(c, chains::SITES, true)
}

fn run_site(c: &mut Call, sites: &[Site]) -> u64 {
    run_site_as(c, sites, false)
}

fn run_site_as(c: &mut Call, sites: &[Site], exact: bool) -> u64 {
    let Ok(k) = sites.binary_search_by_key(&super::site(), |s| s.0) else { return (c.edx as u64) << 32 };
    let (_, n, pop, ops) = sites[k];
    if live::wanted(sites[k].0) {
        return live::check(c, sites[k].0, n, ops, exact);
    }
    REAL_TAIL.set(pop == TAIL_ONLY);
    exec(c, n, ops, exact)
}

/// How far below a function's return address the check fills the stack and
/// lets it write, its locals `size` bytes.
fn deep(size: u32) -> u32 {
    if size < 0xF000 { 0x10000 } else { (size + 0x4000).next_multiple_of(0x1000) }
}

/// The bytes of a site's locals below the return address at `esp`, and of
/// them those above an aligned frame's base.
fn locals(ops: &[Op], esp: u32) -> (u32, u32) {
    match ops.first() {
        Some(&Op::Frame(k)) => (k, 0),
        Some(&Op::AlignFrame(a, k)) => {
            let top = (esp - 4) & !(a - 1);
            (esp - top + k, esp - top)
        }
        _ => (0, 0),
    }
}

/// What [`run_live`] came to: EAX, ECX, EDX, whether EAX isn't known, why
/// it stopped before its end.
pub struct Live {
    pub regs: (u32, u32, u32),
    pub eax_undef: bool,
    pub stopped: Option<String>,
}

/// A site's ops on `live`'s view, as [`exec`] runs them; `call` (the
/// function, the registers, ESP at the call, its words) answers its calls
/// (None: stop).
pub fn run_live(ops: &[Op], n: u32, regs: [u32; 8], mut call: impl FnMut(u32, [u32; 8], u32, Result<u32, Vec<u32>>) -> Option<(u32, u32, u32)>) -> Live {
    let esp = regs[4];
    let (size, bias) = locals(ops, esp);
    PROBE.set(true);
    FAULTED.set(false);
    EAX_UNDEF.set(false);
    if bias != 0 {
        wr(esp - 4, regs[5]);
    }
    ESP.set(size - bias);
    let mut stopped = false;
    let mut r0 = regs;
    r0[4] = 0;
    let regs = run(ops, n, esp, esp - bias, r0, esp - size, |f, r, how| {
        let words = 4 * how.as_ref().copied().unwrap_or(0);
        call(f, r, esp - bias - ESP.get() - words, how).unwrap_or_else(|| {
            stopped = true;
            fault(0);
            (0, 0, 0)
        })
    });
    PROBE.set(false);
    let why = (FAULTED.replace(false) && !stopped).then(|| format!("ours stopped ({})", WHY.get()));
    Live { regs, eax_undef: EAX_UNDEF.replace(false), stopped: why }
}

/// A site's ops for a call to it: its locals where the original has them
/// (below the return address), the guest's calls below them; `exact`, ECX
/// left as the ops leave it (`REGS`), not the caller's.
fn exec(c: &mut Call, n: u32, ops: &[Op], exact: bool) -> u64 {
    // The locals: `size` bytes below the return address; an aligned
    // frame's below the aligned base (`bias` bytes below the return
    // address: EBP's word and the padding), which the calls' `Esp` count
    // from.
    let (size, bias) = locals(ops, c.esp);
    let regs = [c.eax, c.ecx, c.edx, c.ebx, 0, c.ebp, c.esi, c.edi];
    let frame = c.esp - size;
    if PROBE.get() {
        // The check's: the stack ours may write, below its return address
        // (not the frames above it), and its arguments.
        WRITABLE.with_borrow_mut(|w| {
            w.push((c.esp - deep(size), c.esp));
            w.push((c.esp + 4, c.esp + 4 + 4 * n));
        });
    }
    if bias != 0 {
        // The caller's EBP where the original's `push ebp` puts it (after
        // the check made the stack writable).
        wr(c.esp - 4, c.ebp);
    }
    let cpu = &mut *c.cpu;
    // Each call at the original's ESP (Op::Esp), the locals kept till then.
    let mut held = size;
    cpu.reserve(held);
    ESP.set(size - bias);
    let (eax, ecx, edx) = run(ops, n, c.esp, c.esp - bias, regs, frame, |f, r, how| {
        // In place: the function's return address right under the k words
        // pushed last, as the original's call puts it. A tail call's
        // arguments: the stub's return address the word above them; with
        // none above the locals, below them (not the original's).
        let e = ESP.get() + bias;
        let want = match how {
            Ok(k) => e + 4 * k,
            Err(_) if e >= size + 4 => e - 4,
            Err(_) => size,
        };
        if want != held {
            cpu.release();
            cpu.reserve(want);
            held = want;
        }
        let (me, to) = SELF_TO.get();
        let f = if PROBE.get() && me != 0 && f == me { to } else { f };
        hook::CALL_EBP.set(Some(r[5]));
        let regs = hook::Regs32 { ecx: r[1], edx: r[2], ebx: r[3], esi: r[6], edi: r[7] };
        match how {
            Ok(_) => hook::call_in_place(&mut *cpu, f, r[0], regs),
            Err(a) => hook::call_regs_out(&mut *cpu, f, r[0], regs, &a),
        }
    });
    cpu.release();
    if let Some((f, r)) = TAIL_TO.take() {
        crate::cpu::emu::tail(f, r);
    } else if exact {
        crate::cpu::emu::leave_ecx(ecx);
    }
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
    /// The check's: this round's stand-ins answer small numbers (an
    /// index, a count), each call its own, from this one.
    /// Game.dll's methods a stand-in is put at for the site (through a table
    /// the function itself wrote into the object, a constructor's), what
    /// each pops; and the one the last run stopped at (its pop, its words).
    static PATCHED: std::cell::RefCell<Vec<(u32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
    static METHOD_IN: std::cell::Cell<Option<(u32, u32, u32)>> = const { std::cell::Cell::new(None) };
    /// Past PLAIN, in every other round: answers of every kind (0 often: a
    /// list's end, a search's nothing).
    static MIXED_ANSWERS: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    static SMALL_ANSWERS: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    /// A wide round's number (`ROUNDS_WIDE`).
    static WIDE: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    /// The site's return address's place (`fill_out`: its locals below it).
    static STACK_TOP: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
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
    /// The check's: the methods ours called, in turn (the bytes each pops,
    /// its words), and how many of them the run so far called: the
    /// original's k-th method call pops as ours's k-th (`stub`).
    static METHODS: std::cell::RefCell<Vec<(u32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Ours's last run returned by a `ret` EAX isn't known at (`EaxUndef`).
    static EAX_UNDEF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static METHOD_AT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The site the check's thunk for ours runs: its stack words, ops, whether `exact`.
/// `deep` of the site checked now.
    static DEEP: std::cell::Cell<u32> = const { std::cell::Cell::new(0x10000) };
    static OURS: std::cell::Cell<(u32, &'static [Op], bool)> = const { std::cell::Cell::new((0, &[], false)) };
}

thread_local! {
    /// The check's: a recursive site's start and its stand-in, where
    /// ours's calls of it go (the original's copy's do too).
    static SELF_TO: std::cell::Cell<(u32, u32)> = const { std::cell::Cell::new((0, 0)) };
    /// The site about to run is `TAIL_ONLY`'s (read by `run` once).
    static REAL_TAIL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// `run`'s tail jump for `exec`: where to, the registers.
    static TAIL_TO: std::cell::Cell<Option<(u32, [u32; 8])>> = const { std::cell::Cell::new(None) };
}

/// The check's stand-in slot of a recursive site's own start.
const SELF_SLOT: usize = 0x200;

/// The bytes a site pops whose exits are all tail jumps through pointers
/// (`jmp r`, `jmp [g]`): not known; its stand-in jumps on as the original
/// does (the emulator's thunk, `emu::tail`), its thunk popping none.
pub const TAIL_ONLY: u16 = 0xFFFF;

/// The bytes a site's thunk pops.
fn thunk_pop(pop: u16) -> u16 {
    if pop == TAIL_ONLY { 0 } else { pop }
}

/// A call's count with this: its words passed and left on the stack (the
/// decoder's `KEEP`).
const KEEP: u32 = 0x100;
/// The check's rounds of mixed objects for each site.
const ROUNDS: u64 = 24;
/// The most rounds of mixed objects for a site none of ROUNDS reached.
const ROUNDS_MOST: u64 = 384;
/// The rounds past ROUNDS of the same kind; the ones after them take
/// everything else: memory made where nothing is (`MADE_MOST`), stand-ins
/// at Game.dll's methods (`PATCHED`), answers and words of other mixes.
const PLAIN: u64 = 128;
/// The rounds past ROUNDS_MOST, for a site still compared on none (`WIDE`):
/// each register, argument and word of the stack below a small number or
/// the object by itself (a count in EBX, a local a callee was to fill), and
/// the stand-ins write as the callees would (`fill_out`).
const ROUNDS_WIDE: u64 = ROUNDS_MOST + 640;
/// The check's: the most ops ours runs on an input.
const STEPS: u32 = 100_000;
/// The most calls of the check's stand-ins one run of ours makes.
const CALLS_MOST: u32 = 256;
/// As `CALLS_MOST`, in the wide rounds (a loop of a constant count).
const CALLS_WIDE: u32 = 4096;
/// Past PLAIN, a site few were compared of: memory made where the input
/// reads or writes and nothing is (`[t + i*0x16C]`, `i` a pointer's size),
/// `MADE_LEN` around it, the input run again, up to `MADE_MOST` pieces.
const MADE_MOST: usize = 48;
const MADE_LEN: u32 = 0x8000;

/// Game.dll's `.data` (written, no code): a piece of it is kept, given back
/// before each run and after the site.
const DATA: std::ops::Range<u32> = 0x6FA4_F000..0x6FAE_8000;
/// Game.dll's code.
const TEXT: std::ops::Range<u32> = 0x6F00_1000..0x6F86_C60A;
/// Rounds go on past ROUNDS until so many inputs are compared.
const ENOUGH: usize = 8;

/// A wide round's word: by the round, the place, the index.
fn wide(seed: u32, a: u32, i: u32) -> u32 {
    // splitmix64's end: not a linear one (xorshift alone: two registers'
    // kinds then the same or opposite in every round).
    let mut x = ((seed as u64) << 40 | (a as u64) << 16 | i as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ x >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ x >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    (x ^ x >> 31) as u32
}

/// A small number (a count, an index) or the object.
fn small_or_object(h: u32) -> u32 {
    if h % 32 == 31 {
        u32::MAX
    } else if h % 2 == 0 {
        (h >> 8) % 16
    } else { object() + 0x40 * ((h >> 8) % 8) }
}

/// What a callee would write, by the stand-ins in the wide rounds: a word
/// at each pointer into the caller's locals it's given (`lea ecx, [esp+k];
/// push ecx; call read`), and in one of each 2 the words that are 0 (in one
/// of each 8 all) of the first 16 at each one into the object (a buffer
/// allocated: `mov [esi+8], 0; call grow; mov ecx, [esi+8]; mov [ecx], 0`).
/// The original's and ours's calls are given the same, so each writes the
/// same.
fn fill_out(esp: u32, words: &[u32]) {
    let Some(seed) = WIDE.get() else { return };
    let k = CALLS.get();
    for (i, &a) in words.iter().enumerate() {
        if a % 4 != 0 {
            continue;
        }
        if a > esp && a < STACK_TOP.get() {
            unsafe { mem::write_u32(a, small_or_object(wide(seed, k, i as u32))) };
            // A small object's of its fields too, those 0 (an array's
            // `{capacity, count, data}` cleared, then grown by the callee).
            for w in 1..4 {
                let p = a + 4 * w;
                if seed % 4 != 0 && p < STACK_TOP.get() && unsafe { mem::read_u32(p) } == 0 {
                    unsafe { mem::write_u32(p, object() + 0x40 * w) };
                }
            }
        } else if seed % 2 == 0 && a >= low() && a < code() - 0x40 {
            for w in 0..16 {
                let h = wide(seed, k, 0x100 * (i as u32 + 1) + w);
                if unsafe { mem::read_u32(a + 4 * w) } == 0 || seed % 8 == 4 {
                    unsafe { mem::write_u32(a + 4 * w, if h % 4 == 3 { h >> 16 } else { small_or_object(h >> 2) }) };
                }
            }
        }
    }
}

/// Such a piece at `a`: its start, its length; None in the first 64 KB (a
/// method there is the trap's) or where something is.
fn make_at(a: u32) -> Option<(u32, u32)> {
    if DATA.contains(&a) {
        return Some((a & !0xFFF, 0x1000));
    }
    let at = a & !0x3FFF;
    if a < 0x1_0000 {
        return None;
    }
    [MADE_LEN, 0x4000].into_iter().find(|&len| mem::map_at(at, len, false).is_ok()).map(|len| (at, len))
}
/// The check's objects' bytes, a pass of the sites with each: every word
/// of the object, and of the stack below. 0x90: a negative word (a link
/// the end of its list, its `not` the list's owner in the game's DLL:
/// Storm's `TSList`), 0x50 a positive one; a site the first compares on
/// no input is tried with the second.
const FILLS: [u8; 2] = [0x90, 0x50];

thread_local! {
    static FILL: std::cell::Cell<u8> = const { std::cell::Cell::new(FILLS[0]) };
}

/// The check's object's 128 KB.
fn low() -> u32 {
    u32::from_le_bytes([0, 0, FILL.get(), FILL.get()])
}

/// The check's object: its every word.
fn object() -> u32 {
    u32::from_le_bytes([FILL.get(); 4])
}

/// The methods' stub's place, at the object's end.
fn code() -> u32 {
    low() + LEN - 0x20
}
const LEN: u32 = 0x2_0000;
/// 1.26a's `__security_cookie`. Not made a small number in the globals'
/// round: its zero bytes ended a string read past a buffer at the original's
/// cookie word, which ours hasn't (0x6F7E2B50).
const COOKIE: u32 = 0x6FAA_E140;

/// The registers an op reads memory through (a 0 there: a fault).
fn derefs(op: Op) -> u32 {
    let m = |k: u32, x: u32| if k == 2 || k == 3 { 1 << x } else { 0 };
    match op {
        Op::Field(_, s, _) | Op::FieldB(_, s, _) | Op::FieldW(_, s, _) | Op::StoreField(s, ..) | Op::StoreFieldImm(s, ..) | Op::StoreByte(s, ..) | Op::StoreByteHigh(s, ..) | Op::StoreCC(s, ..) | Op::StoreByteImm(s, ..) | Op::StoreW(s, ..) | Op::StoreWImm(s, ..) | Op::AluMem(_, s, ..) | Op::AluMemB(_, s, ..) | Op::AluMemW(_, s, ..) | Op::AluMemBR(_, s, ..) | Op::AluMemWR(_, s, ..) | Op::CallMem(s, ..) => 1 << s,
        Op::AluMemAt(_, s, ..) | Op::Xadd(s, ..) | Op::Xchg(s, ..) | Op::Cmpxchg(s, ..) | Op::Cmpxchg8b(s, _) => 1 << s,
        Op::MovW(_, 2, x, _) | Op::AluW(_, _, 2, x, _) => 1 << x,
        Op::CmpW(k, x, _, k2, x2, _) | Op::TestW(k, x, _, k2, x2, _) => (if k == 2 { 1 << x } else { 0 }) | (if k2 == 2 { 1 << x2 } else { 0 }),
        Op::CallReg(s, ..) | Op::TailReg(s) => 1 << s,
        Op::Alu(_, _, k, x, _) | Op::AluB(_, _, k, x, _) | Op::PushVal(k, x, _, _) | Op::Load(_, k, x, _) | Op::SetLow(_, k, x, _) | Op::SetHigh(_, k, x, _) => m(k, x),
        Op::AluMemReg(_, s, ..) => 1 << s,
        Op::Movs(..) => 1 << 6 | 1 << 7,
        Op::Stos(..) => 1 << 7,
        Op::Cmp(k, x, _, k2, x2, _) | Op::CmpB(k, x, _, k2, x2, _) | Op::Test(k, x, _, k2, x2, _) | Op::TestB(k, x, _, k2, x2, _) => m(k, x) | m(k2, x2),
        _ => 0,
    }
}

/// The register an op writes.
fn writes(op: Op) -> Option<u32> {
    match op {
        Op::Movzx(d, ..) | Op::ArgAddr(d, _) | Op::Scaled(d, ..) | Op::Load(d, ..) | Op::SetLow(d, ..) | Op::SetHigh(d, ..) | Op::Arg(d, _) | Op::Imm(d, _) | Op::Global(d, _) | Op::Field(d, ..) | Op::FieldB(d, ..) | Op::FieldW(d, ..) | Op::Lea(d, ..) | Op::Move(d, _) | Op::Alu(_, d, ..) | Op::SetCC(d, _) | Op::MovW(d, ..) | Op::AluW(_, d, ..) | Op::AluB(_, d, ..) | Op::EspAddr(d, _) | Op::SetO(d) | Op::Local(d, _) | Op::LoadLocal(d, _) | Op::RestoreReg(d) => Some(d),
        _ => None,
    }
}

/// Whether the answer of the call at `at` (EAX after it) is compared
/// (`test`, `cmp`) by the ops after it before anything reads through it
/// (jumps followed, a branch's way on the one not taken).
/// The check's: the words above the return address a call at `ops[i]`
/// is noted with: its pushes; one given none right over the locals (the
/// ESP before it the locals' bottom: `mov [esp], eax; call f`) up to 4 of
/// them, which may be its arguments (not the top one, the cookie's; those
/// it writes).
fn seen_words(ops: &[Op], i: usize) -> u32 {
    let k = match ops[i] {
        Op::Call(_, k, _) | Op::CallImport(_, k, _) => k & !KEEP,
        _ => return 0,
    };
    let frame = match ops.first() {
        Some(&Op::Frame(f)) => f,
        _ => 0,
    };
    match (k, i.checked_sub(1).map(|j| ops[j])) {
        // Not the locals' top word: the /GS cookie's where there's one
        // (ours writes none: nothing reads it but the original's check).
        // And only those the function writes, from the bottom (the rest
        // the stack as earlier calls left it: their return addresses).
        (0, Some(Op::Esp(e))) if frame != 0 && e == frame => {
            let written = |o: u32| ops.iter().any(|op| matches!(*op, Op::StoreLocal(w, _) | Op::StoreLocalImm(w, _) if w == o));
            (0..(frame / 4 - 1).min(4)).take_while(|&w| written(4 * w)).count() as u32
        }
        _ => room_written(ops, i, k),
    }
}

/// Of a call's `k` words, those noted: from the bottom, while none is a
/// [`Op::Room`] word no op stored since (the original's are the stack's
/// leavings there; a constructor it's passed to builds them).
fn room_written(ops: &[Op], i: usize, k: u32) -> u32 {
    let Some(Op::Esp(e)) = i.checked_sub(1).map(|j| ops[j]) else { return k };
    let frame = match ops.first() {
        Some(&Op::Frame(f)) => f,
        _ => 0,
    };
    (0..k)
        .take_while(|&w| {
            // Esp: the pushes' top; word w (0 the last pushed) under it.
            let d = e.wrapping_add(4 * (k - w));
            match ops[..i].iter().rposition(|op| matches!(*op, Op::Room(x) if x == d)) {
                None => true,
                Some(at) => ops[at..i].iter().any(|op| matches!(*op, Op::StoreLocal(o, _) | Op::StoreLocalImm(o, _) if o == frame.wrapping_sub(d))),
            }
        })
        .count() as u32
}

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
            Op::Div(..) | Op::Mul(..) => holds &= !0b101,
            Op::Cdq => holds &= !0b100,
            Op::Movs(..) | Op::Stos(..) => holds &= !(1 << 1 | 1 << 6 | 1 << 7),
            Op::Call(..) | Op::CallReg(..) | Op::CallMem(..) | Op::CallImport(..) | Op::CallGlobal(..) => holds &= !0b111,
            Op::Never | Op::Ret | Op::RetN(_) | Op::Tail(..) | Op::TailImport(..) | Op::TailReg(_) | Op::TailGlobal(_) | Op::Switch(..) => return false,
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
    if k == ZERO_AT.get() {
        0
    } else if let Some(seed) = MIXED_ANSWERS.get() {
        let x = (seed.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B)).wrapping_mul(0xC2B2_AE35);
        match x >> 28 {
            0..=6 => 0,
            7 | 8 => 1,
            9 => (x >> 20) % 16,
            10 => u32::MAX,
            _ => object() + 0x100 + 4 * k,
        }
    } else if let Some(b) = SMALL_ANSWERS.get() {
        (b + 5 * k) % 16
    } else {
        object() + 0x100 + 4 * k
    }
}

/// The global an op reads or writes.
fn global(op: Op) -> Option<u32> {
    match op {
        Op::Global(_, g) | Op::StoreGlobal(g, _) | Op::StoreGlobalImm(g, _) | Op::CallGlobal(g, ..) | Op::TailGlobal(g) | Op::AluGlobal(_, g, _) | Op::AluGlobalReg(_, g, _) => Some(g),
        Op::Alu(_, _, 6, g, _) | Op::PushVal(6, g, _, _) | Op::Load(_, 6, g, _) => Some(g),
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
    check_sites(cpu, &of(natives::SITES, false))
}

/// The sites `exact` or not.
fn of(sites: &[Site], which: bool) -> Vec<Site> {
    sites.iter().copied().filter(|s| exact(s.0) == which).collect()
}

/// Every site leaving its own ECX, of both lists.
fn check_exact(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_sites(cpu, &[of(natives::SITES, true), of(chains::SITES, true)].concat())
}

fn check_chains(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_sites(cpu, &of(chains::SITES, false))
}

fn check_sites(cpu: &mut dyn Cpu, sites: &[Site]) -> Result<usize, String> {
    // A stand-in for each (the site's k-th function, pop, count): the
    // function it notes the site's (`SLOTS`), so few thunks for all.
    let mut stands = std::collections::HashMap::new();
    // (`least` the words every call of it is given: `fill_out` looks at no
    // more, what's past a call's own being the frame's, ours not the original's.)
    let mut stand = |cpu: &mut dyn Cpu, slot: usize, f: u32, pop: u32, n: u32, least: u32| -> Result<u32, String> {
        SLOTS.with_borrow_mut(|s| {
            if s.len() <= slot {
                s.resize(slot + 1, 0);
            }
            s[slot] = f;
        });
        if let Some(&t) = stands.get(&(slot, pop, n, least)) {
            return Ok(t);
        }
        let t = cpu
            .thunk(
                pop as u16,
                std::sync::Arc::new(move |c: &mut Call| {
                    let f = SLOTS.with_borrow(|s| s[slot]);
                    let mut v = vec![f, c.ecx, c.edx, c.ebx, c.esi, c.edi];
                    v.extend((0..n).map(|i| c.arg(i)));
                    fill_out(c.esp + 4 * n, &[&v[1..3], &v[6..6 + least as usize]].concat());
                    SEEN.with(|s| s.borrow_mut().push(v));
                    // EDX left as it came (ECX too: the thunk's).
                    answer() as u64 | (c.edx as u64) << 32
                }),
            )
            .map_err(|e| e.to_string())?;
        stands.insert((slot, pop, n, least), t);
        Ok(t)
    };
    // The object: 0x90909090 (or 0x50505050), in 128 KB of its bytes. Every word of it
    // 0x90909090 (any field of any object read is one), and its code NOPs
    // down to a jump at the end to the stand-in of a method called (any
    // pointer called runs into it). Pointers into it given apart: the
    // arguments, ECX, EDX, EBX, ESI, EDI, each call's answer.
    // Mapped once and kept (code that ran there may be the JIT's still).
    static MAPPED: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    MAPPED.get_or_init(|| FILLS.iter().try_for_each(|&b| mem::map_at(u32::from_le_bytes([0, 0, b, b]), LEN, true).map(|_| ())).map_err(|e| e.to_string())).clone()?;
    // The stub's two words (the return address, the bytes to pop): out of
    // the object, not compared.
    static SLOTS_PAGE: std::sync::OnceLock<Result<u32, String>> = std::sync::OnceLock::new();
    let slots = SLOTS_PAGE.get_or_init(|| mem::map(0, 0x1000, false).map_err(|e| e.to_string())).clone()?;
    let method = cpu
        .thunk(
            0,
            std::sync::Arc::new(move |c: &mut Call| {
                let k = METHOD_AT.get();
                METHOD_AT.set(k + 1);
                // One past ours's: noted apart (the calls then differ),
                // popping none.
                let (pop, n) = METHODS.with_borrow(|m| m.get(k).copied()).unwrap_or((0, 0));
                unsafe { mem::write_u32(slots + 4, pop) };
                // The method's own address (its vtable's word), not the stub's.
                let mut v = vec![crate::cpu::emu::trapped(), c.ecx, c.edx, c.ebx, c.esi, c.edi];
                v.extend((0..n).map(|i| c.arg(i)));
                fill_out(c.esp + 4 * n, &[&v[1..3], &v[6..]].concat());
                SEEN.with(|s| s.borrow_mut().push(v));
                answer() as u64 | (c.edx as u64) << 32
            }),
        )
        .map_err(|e| e.to_string())?;
    // Ours: a thunk (one for each pop) running `OURS`, called as the
    // original is, so its locals are where the original's are and its
    // calls reach the same stand-ins.
    let (mut native_thunks, mut natives) = (std::collections::HashMap::<u16, u32>::new(), 0usize);
    let mut ours_thunks: std::collections::HashMap<u16, u32> = std::collections::HashMap::new();
    // The stack below: 0x90 bytes (the locals a call of a stand-in was
    // to make: the object too), by a thunk called as the site is.
    let fill = cpu
        .thunk(
            0,
            std::sync::Arc::new(|c: &mut Call| {
                let n = DEEP.get();
                unsafe { mem::write(c.esp - n, &vec![FILL.get(); n as usize]) };
                if let Some(seed) = WIDE.get() {
                    // The locals of most: 4 KB of them.
                    for i in 1..0x400 {
                        unsafe { mem::write_u32(c.esp - 4 * i, small_or_object(wide(seed, 0, i))) };
                    }
                    STACK_TOP.set(c.esp);
                }
                0
            }),
        )
        .map_err(|e| e.to_string())?;
    let mut total = 0;
    let mut skipped = 0;
    let from = std::env::var("WC3RUN_CHECK_FROM").ok().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
    // WC3RUN_CHECK_TO=<hex>: up to there (one site: both the same).
    let to = std::env::var("WC3RUN_CHECK_TO").ok().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()).unwrap_or(u32::MAX);
    let mut pass: Vec<Site> = sites.iter().copied().filter(|&(at, _, pop, ops)| at >= from && at <= to && runs(at, ops, pop)).collect();
    for (i, &byte) in FILLS.iter().enumerate() {
        let last = i + 1 == FILLS.len();
        FILL.set(byte);
        let object = object();
        let code = code();
        let blank = vec![byte; LEN as usize];
        let mut left = Vec::new();
        for &(at, n, pop, ops) in &pass {
            log::trace!("{at:#x}");
            let pop = thunk_pop(pop);
            let native_at = match native_thunks.get(&pop) {
                Some(&t) => t,
                None => {
                    let t = cpu.thunk(thunk_pop(pop), std::sync::Arc::new(|_: &mut Call| unreachable!("a native's thunk"))).map_err(|e| e.to_string())?;
                    native_thunks.insert(pop, t);
                    t
                }
            };
            let ours_at = match ours_thunks.get(&pop) {
                Some(&t) => t,
                None => {
                    let t = cpu
                        .thunk(
                            pop,
                            std::sync::Arc::new(|c: &mut Call| {
                                let (n, ops, exact) = OURS.get();
                                exec(c, n, ops, exact)
                            }),
                        )
                        .map_err(|e| e.to_string())?;
                    ours_thunks.insert(pop, t);
                    t
                }
            };
            let exact = exact(at);
            OURS.set((n, ops, exact));
            DEEP.set(deep(locals(ops, 0x1000_0000).0));
            for op in ops {
                if let Op::RetN(k) = *op
                    && k != pop as u32
                {
                    return Err(format!("{at:#x}: pops {pop}, its ret {k}"));
                }
            }
            // The methods' stand-in: the stub at `code` (the object's NOPs
            // slide down to it) calls `method` (popping none), which notes the
            // call by the k-th of ours's (`METHODS`): its words, and the bytes
            // the stub then pops.
            let mut jump = [0u8; 23];
            jump[0..2].copy_from_slice(&[0x8F, 0x05]);
            jump[2..6].copy_from_slice(&slots.to_le_bytes());
            jump[6] = 0xE8;
            jump[7..11].copy_from_slice(&method.wrapping_sub(code + 11).to_le_bytes());
            jump[11..13].copy_from_slice(&[0x03, 0x25]);
            jump[13..17].copy_from_slice(&(slots + 4).to_le_bytes());
            jump[17..19].copy_from_slice(&[0xFF, 0x25]);
            jump[19..23].copy_from_slice(&slots.to_le_bytes());
            let mut kept: Vec<(u32, [u8; 5])> = Vec::new();
            let mut imports: Vec<(u32, u32)> = Vec::new();
            for op in ops {
                let (f, pop) = match *op {
                    Op::Call(f, _, pop) | Op::Tail(f, pop) => (f, pop),
                    _ => continue,
                };
                // A tail jump to a function popping as its pointers'
                // targets: the stand-in pops as the site's other exits.
                let pop = if pop == TAIL_ONLY as u32 { ops.iter().find_map(|o| if let Op::RetN(k) = *o { Some(k) } else { None }).unwrap_or(0) } else { pop };
                if f == at || kept.iter().any(|(g, _)| *g == f) {
                    continue;
                }
                let given = || ops
                    .iter()
                    .enumerate()
                    .filter_map(|(i, o)| match *o {
                        Op::Call(g, ..) if g == f => Some(seen_words(ops, i)),
                        Op::Tail(g, _) if g == f => Some(n),
                        _ => None,
                    });
                let (most, least) = (given().max().unwrap_or(0), given().min().unwrap_or(0));
                let t = match stand(cpu, kept.len() + 1, f, pop, most, least) {
                    Ok(t) => t,
                    Err(e) => {
                        // The functions patched so far put back first.
                        for (f, k5) in kept.into_iter().rev() {
                            unsafe { mem::write(f, &k5) };
                        }
                        return Err(e);
                    }
                };
                let mut j = [0xE9, 0, 0, 0, 0];
                j[1..].copy_from_slice(&t.wrapping_sub(f + 5).to_le_bytes());
                let mut k5 = [0u8; 5];
                unsafe {
                    k5.copy_from_slice(std::slice::from_raw_parts(f as usize as *const u8, 5));
                    mem::write(f, &j);
                }
                kept.push((f, k5));
            }
            // A recursion: the original run from a copy whose calls of its
            // start go to a stand-in, as ours's do (`SELF_TO`); its start
            // not patched (the copy's own branches to it are its loops).
            let mut original = at;
            SELF_TO.set((0, 0));
            if let Some(&Op::Call(_, _, spop)) = ops.iter().find(|o| matches!(**o, Op::Call(f, ..) if f == at)) {
                let most = ops.iter().filter_map(|o| if let Op::Call(g, k, _) = *o && g == at { Some(k & !KEEP) } else { None }).max().unwrap_or(0);
                // A slot of its own (the callees' and imports' count from 1).
                let copy = stand(cpu, SELF_SLOT, at, spop, most, most.min(spop / 4)).ok().and_then(|t| hook::moved_whole_calling(at, Some(t)).map(|c| (t, c)));
                let Some((t, c)) = copy else {
                    for (f, k5) in kept.into_iter().rev() {
                        unsafe { mem::write(f, &k5) };
                    }
                    left.push((at, n, pop, ops));
                    if last {
                        log::debug!("{at:#x}: no input compared (why: its copy not made)");
                    }
                    continue;
                };
                SELF_TO.set((at, t));
                original = c;
            }
            // The imports it calls: their slots a stand-in's for now.
            for op in ops {
                let (Op::CallImport(g, _, pop) | Op::TailImport(g, pop)) = *op else { continue };
                if imports.iter().any(|(h, _)| *h == g) {
                    continue;
                }
                let given = || ops
                    .iter()
                    .enumerate()
                    .filter_map(|(i, o)| match *o {
                        Op::CallImport(h, ..) if h == g => Some(seen_words(ops, i)),
                        Op::TailImport(h, _) if h == g => Some(n),
                        _ => None,
                    });
                let (most, least) = (given().max().unwrap_or(0), given().min().unwrap_or(0));
                let t = match stand(cpu, kept.len() + imports.len() + 1, g, pop, most, least) {
                    Ok(t) => t,
                    Err(e) => {
                        for (g, v) in imports.into_iter().rev() {
                            wr(g, v);
                        }
                        for (f, k5) in kept.into_iter().rev() {
                            unsafe { mem::write(f, &k5) };
                        }
                        return Err(e);
                    }
                };
                imports.push((g, rd(g)));
                wr(g, t);
            }
            // The globals it reads or writes: the object for now (the game's
            // may not be made yet), put back after.
            let mut gs: Vec<(u32, u32)> = Vec::new();
            for &op in ops {
                // The x87's stores into a global (`fstp [g]`): each word it
                // writes (a double's two).
                let stored: &[u32] = match op {
                    Op::FSt(6, g, _, 8, _) | Op::FISt(6, g, _, 8, _) => &[g, g + 4],
                    Op::FSt(6, g, ..) | Op::FISt(6, g, ..) | Op::FStcw(6, g, _) => &[g],
                    _ => &[],
                };
                // Not an import's slot it also calls (its stand-in there).
                for g in global(op).into_iter().chain(stored.iter().copied()) {
                    if !gs.iter().any(|(h, _)| *h == g) && !imports.iter().any(|(h, _)| *h == g) {
                        gs.push((g, rd(g)));
                    }
                }
            }
            WRITABLE.with_borrow_mut(|w| {
                w.clear();
                w.push((low(), low() + LEN));
                w.extend(gs.iter().map(|&(g, _)| (g, g + 4)));
            });
            // A method called anywhere in the object (its word, or one the
            // function wrote over its methods' words, the object its own
            // methods' table): on to the stand-in at once (not sliding over
            // what's written into the object, as code).
            crate::cpu::emu::trap(low(), code - low(), code);
            // Seeded (a round past the first ones): the object's first 16 KB of
            // words mixed (the object, 0, 1, small, 16 bits, a word of it), so
            // the ways 0x90909090 never takes are taken too.
            let made_at = std::cell::RefCell::new(Vec::<(u32, u32)>::new());
            let data_was = std::cell::RefCell::new(Vec::<(u32, Vec<u8>)>::new());
            let fresh = |seed: u64| unsafe {
                mem::write(low(), &blank);
                if seed != 0 {
                    let mut x = seed ^ (at as u64) << 20;
                    let mut word = || {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        let r = (x >> 16) as u32;
                        // Past PLAIN some rounds mostly the object, some
                        // mostly small numbers.
                        let r = match (seed > PLAIN, seed % 3) {
                            (true, 1) if (r >> 20) % 4 != 0 => r & !7,
                            (true, 2) if (r >> 20) % 2 != 0 => r & !7 | 5,
                            _ => r,
                        };
                        match r % 8 {
                            0..=2 => object,
                            3 => 0,
                            4 => 1,
                            5 => (r >> 3) % 16,
                            6 => (r >> 3) & 0xFFFF,
                            _ => object + 4 * ((r >> 3) % 0x400),
                        }
                    };
                    for i in 0..0x1000u32 {
                        mem::write_u32(object + 4 * i, word());
                    }
                    // A wide round: nearly all of the object (a count at its
                    // 0x5460th byte), -1 among the words (a list's end).
                    if let Some(w) = WIDE.get() {
                        for i in 0..0x3800u32 {
                            let h = wide(w, 2, i);
                            let v = match h % 8 {
                                0 => 0,
                                1 => u32::MAX,
                                2 => h >> 16,
                                _ => small_or_object(h >> 3),
                            };
                            mem::write_u32(object + 4 * i, v);
                        }
                    }
                    for &(a, len) in made_at.borrow().iter().filter(|m| !DATA.contains(&m.0)) {
                        for i in 0..len / 4 {
                            mem::write_u32(a + 4 * i, word());
                        }
                    }
                }
                for (a, was) in data_was.borrow().iter() {
                    mem::write(*a, was);
                }
                mem::write(code, &jump);
                // The globals the object, or in one of each 4 mixed rounds
                // small numbers (an index, a count: `mov eax, [g]; mov eax,
                // [t + eax*4]`): all of them, or those at even words, or
                // at odd ones, in turn (an array's base and count side by
                // side: `[g] + [g+4]*4`); not the /GS cookie (a random
                // word: a small one's zero bytes end a string read past a
                // buffer a stand-in never wrote, at the cookie's word the
                // original's frame has and ours's not).
                for (i, &(g, _)) in gs.iter().enumerate() {
                    let small = (seed as u32 / 4 + 3 * i as u32) % 16;
                    let mode = seed as u32 / 4 % 3;
                    let here = seed % 4 == 1 && g != COOKIE && (mode == 0 || (g / 4) % 2 == mode - 1);
                    mem::write_u32(g, if here { small } else { object });
                }
            };
            let after = || {
                let mut bytes = unsafe { mem::slice(low(), LEN) }.to_vec();
                // The pieces made (after the object's in what's compared).
                for &(a, len) in made_at.borrow().iter() {
                    bytes.extend_from_slice(unsafe { mem::slice(a, len) });
                }
                let g: Vec<u32> = gs.iter().map(|&(g, _)| rd(g)).collect();
                (bytes, g)
            };
            let mut r = Ok(());
            let before = total;
            // First none answered 0, ours noting its calls; then those of them
            // a 0 is compared after answered 0 in turn (a 0 elsewhere the
            // original's fault too), the calls before the same.
            log::debug!("{at:#x}: checked");
            let mut whys = [0u32; 16];
            let mut zeros = vec![u32::MAX];
            let mut next = 0;
            let mut seed = 0u64;
            let mut within = 0;
            loop {
                if seed <= ROUNDS {
                    within = total - before;
                }
                // Then rounds of mixed objects, no call answered 0.
                let zero = if next < zeros.len() {
                    next += 1;
                    zeros[next - 1]
                } else if seed < ROUNDS || (within == 0 && total - before < ENOUGH && seed < ROUNDS_MOST) || (total == before && seed < ROUNDS_WIDE) {
                    // Past ROUNDS only for a site none was compared of
                    // within them, till a few are.
                    seed += 1;
                    u32::MAX
                } else {
                    break;
                };
                // Arguments into the object (a real's a pointer to its float, a
                // handle's read by some): each its own word.
                // Some mixed rounds give small numbers (an index, a count)
                // instead: the arguments in one of each 4, ECX and EDX in
                // another (the ways a pointer never takes).
                WIDE.set((seed > ROUNDS_MOST).then_some(seed as u32));
                let small = |i: u32| (seed as u32 / 4 + 3 * i) % 16;
                let args: Vec<u32> = (0..n).map(|i| if seed % 4 == 3 { small(i) } else { object + 0x800 + 0x10 * i + 4 * (zero.wrapping_add(1) % 4) }).collect();
                // ECX, EDX, EBX, ESI, EDI into it too (a method's this is read,
                // some read the caller's).
                let (ecx, edx) = if seed % 4 == 2 { (small(0), small(1)) } else { (object + 0x40, object + 0x80) };
                let regs = hook::Regs32 { ecx, edx, ebx: object + 0xC0, esi: object + 0xE0, edi: object + 0x140 };
                // EAX too in the round ECX and EDX are small numbers in; in
                // the last of each 4 the stand-ins' answers (`mov eax, [t +
                // eax*4]` after a call; not the globals' round: `t` may be
                // one).
                let eax = if seed % 4 == 2 { small(2) } else { object + 0x180 };
                let (args, regs, eax) = match WIDE.get() {
                    Some(w) => {
                        let v = |i: u32| small_or_object(wide(w, 1, i));
                        ((0..n).map(|i| v(8 + i)).collect(), hook::Regs32 { ecx: v(1), edx: v(2), ebx: v(3), esi: v(4), edi: v(5) }, v(0))
                    }
                    None => (args, regs, eax),
                };
                MIXED_ANSWERS.set((seed > PLAIN && seed % 2 == 0).then_some(seed as u32));
                SMALL_ANSWERS.set((seed % 4 == 0 && seed != 0).then_some(seed as u32 / 4 % 16));
                ZERO_AT.set(zero);
                // Ours first: where it reads or writes where nothing is, the
                // original faults too (the inputs not the game's): not run.
                fresh(seed);
                hook::call_regs(cpu, fill, regs, &[]);
                // The stack: ours's own (`exec`'s) below its return address,
                // and its arguments.
                WRITABLE.with_borrow_mut(|w| {
                    w.truncate(1 + gs.len());
                    w.extend(made_at.borrow().iter().map(|&(a, len)| (a, a + len)));
                });
                CALLS.set(0);
                log::trace!("{at:#x}: ours, 0 at {zero}");
                RECORD.set(true);
                PROBE.set(true);
                FAULTED.set(false);
                NOWHERE.set(0);
                METHOD_IN.set(None);
                CALL_OPS.with_borrow_mut(Vec::clear);
                METHODS.with_borrow_mut(Vec::clear);
                METHOD_AT.set(0);
                EAX_UNDEF.set(false);
                // The x87 as it was before each run, compared after.
                let fpu0 = crate::cpu::emu::state().map(|s| s.fpu.clone());
                // EBP too (an unwind funclet's frame), both sides of it mixed.
                hook::CALL_EBP.set(Some(object + 0x2000));
                let (o, oc, od) = hook::call_regs_out(cpu, ours_at, eax, regs, &args);
                let fo = crate::cpu::emu::state().map(|s| s.fpu.snapshot());
                if let (Some(s), Some(f)) = (crate::cpu::emu::state(), &fpu0) {
                    s.fpu = f.clone();
                }
                RECORD.set(false);
                PROBE.set(false);
                let mut ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
                let (om, og) = after();
                if FAULTED.get() {
                    if seed > PLAIN && NOWHERE.get() != 0 && made_at.borrow().len() < MADE_MOST {
                        if let Some(m) = make_at(NOWHERE.get()).filter(|m| !made_at.borrow().contains(m)) {
                            if DATA.contains(&m.0) {
                                // As it was: this run wrote none of it,
                                // but the globals set (put back over it
                                // after the site).
                                data_was.borrow_mut().push((m.0, unsafe { mem::slice(m.0, m.1) }.to_vec()));
                            }
                            made_at.borrow_mut().push(m);
                            // The same round again.
                            seed -= 1;
                            continue;
                        }
                    }
                    if seed > PLAIN
                        && let Some((f, pop, k)) = METHOD_IN.get()
                        && (TEXT.contains(&f) && f != at && kept.iter().all(|(g, _)| *g != f))
                        && let Ok(t) = stand(cpu, kept.len() + imports.len() + 1, f, pop, k, k.min(pop / 4))
                    {
                        let mut j = [0xE9, 0, 0, 0, 0];
                        j[1..].copy_from_slice(&t.wrapping_sub(f + 5).to_le_bytes());
                        let mut k5 = [0u8; 5];
                        unsafe {
                            k5.copy_from_slice(std::slice::from_raw_parts(f as usize as *const u8, 5));
                            mem::write(f, &j);
                        }
                        kept.push((f, k5));
                        PATCHED.with_borrow_mut(|p| p.push((f, pop)));
                        seed -= 1;
                        continue;
                    }
                    skipped += 1;
                    whys[WHY.get() as usize & 15] += 1;
                    // The first run left out too (a loop on till a call
                    // answers 0, past `CALLS_MOST`): the first 8 calls a 0
                    // is compared after answer 0 in turn all the same.
                    if zero == u32::MAX && seed == 0 {
                        let made = CALL_OPS.with_borrow_mut(std::mem::take);
                        zeros.extend(made.iter().enumerate().filter(|&(_, &i)| matches!(ops[i], Op::Call(..) | Op::CallReg(..) | Op::CallMem(..) | Op::CallImport(..) | Op::CallGlobal(..)) && tested(ops, i)).map(|(k, _)| k as u32).take(8));
                    }
                    continue;
                }
                let made = CALL_OPS.with_borrow_mut(std::mem::take);
                if zero == u32::MAX && seed == 0 {
                    zeros.extend(made.iter().enumerate().filter(|&(_, &i)| matches!(ops[i], Op::Call(..) | Op::CallReg(..) | Op::CallMem(..) | Op::CallImport(..) | Op::CallGlobal(..)) && tested(ops, i)).map(|(k, _)| k as u32));
                }
                fresh(seed);
                hook::call_regs(cpu, fill, regs, &[]);
                CALLS.set(0);
                METHOD_AT.set(0);
                log::trace!("{at:#x}: the original");
                hook::CALL_EBP.set(Some(object + 0x2000));
                let (t, tc, td) = hook::call_regs_out(cpu, original, eax, regs, &args);
                let ft = crate::cpu::emu::state().map(|s| s.fpu.snapshot());
                if let (Some(s), Some(f)) = (crate::cpu::emu::state(), &fpu0) {
                    s.fpu = f.clone();
                }
                let mut theirs = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
                let (tm, tg) = after();
                // Each call's own arguments (a stand-in notes the most its
                // function is given here): the op ours made it by says.
                for (i, &at_op) in made.iter().enumerate() {
                    let k = match ops[at_op] {
                        Op::Call(..) | Op::CallImport(..) => seen_words(ops, at_op),
                        Op::CallReg(_, k, _) | Op::CallMem(_, _, k, _) | Op::CallGlobal(_, k, _) => k & !KEEP,
                        _ => n,
                    } as usize;
                    for v in [theirs.get_mut(i), ours.get_mut(i)].into_iter().flatten() {
                        v.truncate(6 + k);
                    }
                }
                if (t != o && !EAX_UNDEF.get()) || theirs != ours {
                    r = Err(format!("{at:#x} (0 at call {zero}, round {seed}): EAX the original {t:#x}, ours {o:#x}; calls the original {theirs:x?}, ours {ours:x?}"));
                    break;
                }
                if exact && (tc, td) != (oc, od) {
                    r = Err(format!("{at:#x} (0 at call {zero}, round {seed}): ECX, EDX the original {tc:#x}, {td:#x}, ours {oc:#x}, {od:#x}"));
                    break;
                }
                if ft != fo {
                    r = Err(format!("{at:#x} (0 at call {zero}, round {seed}): the x87 (TOP, empty, status, control, registers) the original {ft:x?}, ours {fo:x?}"));
                    break;
                }
                if tg != og {
                    r = Err(format!("{at:#x} (0 at call {zero}, round {seed}): globals {:x?} the original {tg:x?}, ours {og:x?}", gs.iter().map(|g| g.0).collect::<Vec<_>>()));
                    break;
                }
                if let Some(i) = (0..tm.len()).find(|&i| tm[i] != om[i]) {
                    r = Err(format!("{at:#x} (0 at call {zero}, round {seed}): the object at {:#x}: the original {:x?}, ours {:x?}", low() + i as u32, &tm[i..(i + 8).min(tm.len())], &om[i..(i + 8).min(om.len())]));
                    break;
                }
                total += 1;
                // The native one (`native`) on the same input, against the
                // original too.
                if let Some((_, f)) = super::native::of(at) {
                    crate::cpu::emu::native(native_at, f);
                    fresh(seed);
                    hook::call_regs(cpu, fill, regs, &[]);
                    CALLS.set(0);
                    METHOD_AT.set(0);
                    log::trace!("{at:#x}: the native one");
                    hook::CALL_EBP.set(Some(object + 0x2000));
                    let (o, oc, od) = hook::call_regs_out(cpu, native_at, eax, regs, &args);
                    let fo = crate::cpu::emu::state().map(|s| s.fpu.snapshot());
                    if let (Some(s), Some(f)) = (crate::cpu::emu::state(), &fpu0) {
                        s.fpu = f.clone();
                    }
                    let mut ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
                    let (om, og) = after();
                    for (i, v) in theirs.iter().enumerate() {
                        if let Some(o) = ours.get_mut(i) {
                            o.truncate(v.len());
                        }
                    }
                    let what = if t != o && !EAX_UNDEF.get() {
                        format!("EAX {t:#x}, the native's {o:#x}")
                    } else if theirs != ours {
                        format!("calls {theirs:x?}, the native's {ours:x?}")
                    } else if exact && (tc, td) != (oc, od) {
                        format!("ECX, EDX {tc:#x}, {td:#x}, the native's {oc:#x}, {od:#x}")
                    } else if ft != fo {
                        format!("the x87 {ft:x?}, the native's {fo:x?}")
                    } else if tg != og {
                        format!("globals {tg:x?}, the native's {og:x?}")
                    } else if let Some(i) = (0..tm.len()).find(|&i| tm[i] != om[i]) {
                        format!("the object at {:#x}: {:x?}, the native's {:x?}", low() + i as u32, &tm[i..(i + 8).min(tm.len())], &om[i..(i + 8).min(om.len())])
                    } else {
                        natives += 1;
                        continue;
                    };
                    r = Err(format!("{at:#x} (0 at call {zero}, round {seed}): the original's {what}"));
                    break;
                }
            }
            for (a, was) in data_was.take() {
                unsafe { mem::write(a, &was) };
            }
            for (a, _) in made_at.take().into_iter().filter(|m| !DATA.contains(&m.0)) {
                mem::unmap(a);
            }
            if total == before {
                left.push((at, n, pop, ops));
                if last {
                    log::debug!("{at:#x}: no input compared (why: {whys:?})");
                }
            }
            crate::cpu::emu::trap(0, 0, 0);
            MIXED_ANSWERS.set(None);
            WIDE.set(None);
            SMALL_ANSWERS.set(None);
            PATCHED.with_borrow_mut(Vec::clear);
            SELF_TO.set((0, 0));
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
        pass = left;
    }
    FILL.set(FILLS[0]);
    let untried = pass.len();
    log::info!("{} sites: {skipped} inputs where the original faults (or a loop doesn't end) left out; {untried} sites with none compared; {natives} inputs the native functions' too", sites.len());
    Ok(total)
}

/// Whether a site's ops use the x87: run on the emulator's FPU, so only
/// there (not on compat32).
fn x87(ops: &[Op]) -> bool {
    ops.iter().any(|o| {
        matches!(
            o,
            Op::FLd(..)
                | Op::FILd(..)
                | Op::FLdSt(_)
                | Op::FConst(_)
                | Op::FArith(..)
                | Op::FArithSt(..)
                | Op::FSt(..)
                | Op::FISt(..)
                | Op::FStSt(..)
                | Op::FCom(..)
                | Op::FComSt(..)
                | Op::FTst
                | Op::FXch(_)
                | Op::FChs(_)
                | Op::FStsw
                | Op::FLdcw(..)
                | Op::FStcw(..)
        )
    })
}

/// A site this backend runs: an x87 one, and one leaving its own ECX, on
/// the emulator only.
fn runs(at: u32, ops: &[Op], pop: u16) -> bool {
    !(x87(ops) || pop == TAIL_ONLY || exact(at)) || crate::cpu::emulated()
}

pub fn all() -> Vec<Replacement> {
    let family = |sites: &'static [Site], name: &'static str, h: fn(&mut Call) -> u64, exact_h: fn(&mut Call) -> u64, check: fn(&mut dyn Cpu) -> Result<usize, String>| {
        sites.iter().filter(|s| runs(s.0, s.3, s.2)).map(move |&(at, _, pop, _)| {
            let (name, handler, check) = if exact(at) { (crate::contract::EXACT, exact_h, check_exact as fn(&mut dyn Cpu) -> Result<usize, String>) } else { (name, h, check) };
            Replacement { name, at, starts: &[], pop: thunk_pop(pop), handler, check: Some(check), eax: false }
        })
    };
    let mut v: Vec<Replacement> = family(natives::SITES, "Native_Calls", native_h, exact_native_h, check).collect();
    v.extend(family(chains::SITES, "Call_Chain", chain_h, exact_chain_h, check_chains));
    // Without the tables: those `native` has, run by it alone.
    #[cfg(not(feature = "tables"))]
    v.extend(super::native::all().into_iter().filter(|s| s.1 != TAIL_ONLY).map(|(at, pop)| Replacement { name: "Call_Chain", at, starts: &[], pop, handler: chain_h, check: None, eax: false }));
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
