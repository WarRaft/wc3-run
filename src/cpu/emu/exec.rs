//! The integer instructions: each as the processor does it, its flags
//! exact (those Intel leaves undefined as the processor sets them where
//! that's known: checked against compat32).

use super::{fpu, State, EAX, EBX, ECX, EDI, EDX, ESI, ESP, LOCK};
use crate::win::seh::{self, DIVIDE_BY_ZERO, INTEGER_OVERFLOW};
use iced_x86::{ConditionCode, Instruction, Mnemonic, OpKind, Register};

pub const CF: u32 = 0x1;
pub const PF: u32 = 0x4;
pub const AF: u32 = 0x10;
pub const ZF: u32 = 0x40;
pub const SF: u32 = 0x80;
pub const DF: u32 = 0x400;
pub const OF: u32 = 0x800;
const ARITH: u32 = CF | PF | AF | ZF | SF | OF;

/// Where an operand is.
#[derive(Clone, Copy)]
enum Loc {
    /// A register's number and which part: 4 all, 2 the low word, 1 the low
    /// byte, 0 the second byte (AH ...).
    Reg(usize, u8),
    Mem(u32),
    Imm(u32),
}

fn mask(size: u32) -> u32 {
    match size {
        1 => 0xFF,
        2 => 0xFFFF,
        _ => 0xFFFF_FFFF,
    }
}

fn sign(size: u32) -> u32 {
    1 << (size * 8 - 1)
}

fn parity(v: u32) -> u32 {
    if (v as u8).count_ones().is_multiple_of(2) { PF } else { 0 }
}

/// ZF, SF and PF of a result.
fn szp(r: u32, size: u32) -> u32 {
    let r = r & mask(size);
    (if r == 0 { ZF } else { 0 }) | (if r & sign(size) != 0 { SF } else { 0 }) | parity(r)
}

pub fn read(a: u32, size: u32) -> u32 {
    let p = a as usize;
    unsafe {
        match size {
            1 => *(p as *const u8) as u32,
            2 => (p as *const u16).read_unaligned() as u32,
            _ => (p as *const u32).read_unaligned(),
        }
    }
}

/// The 8 bytes at `a` made `new` if they are `want`, as one step (`lock
/// cmpxchg8b`); what they were.
pub fn atomic8(a: u32, want: u64, new: u64) -> u64 {
    if a.is_multiple_of(8) {
        super::written(a, 8);
        // SAFETY: the guest's memory, mapped, 8-aligned.
        let at = unsafe { std::sync::atomic::AtomicU64::from_ptr(a as usize as *mut u64) };
        match at.compare_exchange(want, new, std::sync::atomic::Ordering::SeqCst, std::sync::atomic::Ordering::SeqCst) {
            Ok(o) | Err(o) => o,
        }
    } else {
        let _g = LOCK.lock().unwrap();
        let old = (read(a + 4, 4) as u64) << 32 | read(a, 4) as u64;
        if old == want {
            write(a, 4, new as u32);
            write(a + 4, 4, (new >> 32) as u32);
        }
        old
    }
}

/// A locked read-modify-write of the guest's memory, atomic as on x86:
/// against every other access, the plain stores of other threads included
/// (a lock released by `mov [x], 0` while another thread's `lock cmpxchg`
/// is under way must not be lost: Game.dll's locks wake their waiters by
/// such words). `f` makes the new value of the old (and may set flags);
/// done again if another thread changed it meanwhile. Unaligned: the
/// global lock (as good as it gets).
pub fn atomic(a: u32, size: u32, mut f: impl FnMut(u32) -> u32) -> (u32, u32) {
    use std::sync::atomic::{AtomicU8, AtomicU16, AtomicU32, Ordering::SeqCst};
    super::written(a, size);
    let p = a as usize;
    macro_rules! cas {
        ($t:ty, $n:ty) => {{
            // SAFETY: the guest's memory, mapped, aligned for the type.
            let at = unsafe { <$t>::from_ptr(p as *mut $n) };
            let mut old = at.load(SeqCst);
            loop {
                let new = f(old as u32) & mask(size);
                match at.compare_exchange(old, new as $n, SeqCst, SeqCst) {
                    Ok(_) => return (old as u32, new),
                    Err(o) => old = o,
                }
            }
        }};
    }
    if p.is_multiple_of(size as usize) {
        match size {
            1 => cas!(AtomicU8, u8),
            2 => cas!(AtomicU16, u16),
            _ => cas!(AtomicU32, u32),
        }
    }
    let _g = LOCK.lock().unwrap();
    let old = read(a, size);
    let new = f(old) & mask(size);
    write(a, size, new);
    (old, new)
}

pub fn write(a: u32, size: u32, v: u32) {
    super::written(a, size);
    let p = a as usize;
    unsafe {
        match size {
            1 => *(p as *mut u8) = v as u8,
            2 => (p as *mut u16).write_unaligned(v as u16),
            _ => (p as *mut u32).write_unaligned(v),
        }
    }
}

fn reg_loc(r: Register) -> Loc {
    use Register::*;
    let (n, part) = match r {
        EAX => (0, 4), ECX => (1, 4), EDX => (2, 4), EBX => (3, 4), ESP => (4, 4), EBP => (5, 4), ESI => (6, 4), EDI => (7, 4),
        AX => (0, 2), CX => (1, 2), DX => (2, 2), BX => (3, 2), SP => (4, 2), BP => (5, 2), SI => (6, 2), DI => (7, 2),
        AL => (0, 1), CL => (1, 1), DL => (2, 1), BL => (3, 1),
        AH => (0, 0), CH => (1, 0), DH => (2, 0), BH => (3, 0),
        _ => panic!("emu: register {r:?}"),
    };
    Loc::Reg(n, part)
}

fn reg32(r: Register) -> usize {
    match reg_loc(r) {
        Loc::Reg(n, 4) => n,
        _ => panic!("emu: {r:?} isn't a 32-bit register"),
    }
}

impl State {
    fn get(&self, l: Loc, size: u32) -> u32 {
        match l {
            Loc::Reg(n, 4) => self.r[n],
            Loc::Reg(n, 2) => self.r[n] & 0xFFFF,
            Loc::Reg(n, 1) => self.r[n] & 0xFF,
            Loc::Reg(n, _) => self.r[n] >> 8 & 0xFF,
            Loc::Mem(a) => read(a, size),
            Loc::Imm(v) => v & mask(size),
        }
    }

    fn put(&mut self, l: Loc, size: u32, v: u32) {
        match l {
            Loc::Reg(n, 4) => self.r[n] = v,
            Loc::Reg(n, 2) => self.r[n] = self.r[n] & !0xFFFF | v & 0xFFFF,
            Loc::Reg(n, 1) => self.r[n] = self.r[n] & !0xFF | v & 0xFF,
            Loc::Reg(n, _) => self.r[n] = self.r[n] & !0xFF00 | (v & 0xFF) << 8,
            Loc::Mem(a) => write(a, size, v),
            Loc::Imm(_) => panic!("emu: writing an immediate"),
        }
        let _ = size;
    }

    fn reg_value(&self, r: Register) -> u32 {
        if r == Register::None {
            return 0;
        }
        self.get(reg_loc(r), 4)
    }

    /// A memory operand's address (its segment's base added: FS's).
    pub fn addr(&self, ins: &Instruction) -> u32 {
        self.lea(ins).wrapping_add(if ins.memory_segment() == Register::FS { self.fs } else { 0 })
    }

    fn lea(&self, ins: &Instruction) -> u32 {
        let base = self.reg_value(ins.memory_base());
        let index = self.reg_value(ins.memory_index()).wrapping_mul(ins.memory_index_scale());
        base.wrapping_add(index).wrapping_add(ins.memory_displacement32())
    }

    fn loc(&self, ins: &Instruction, i: u32) -> Loc {
        match ins.op_kind(i) {
            OpKind::Register => reg_loc(ins.op_register(i)),
            OpKind::Memory => Loc::Mem(self.addr(ins)),
            OpKind::Immediate8 | OpKind::Immediate16 | OpKind::Immediate32 | OpKind::Immediate8to16 | OpKind::Immediate8to32 | OpKind::Immediate8_2nd => {
                Loc::Imm(ins.immediate(i) as u32)
            }
            k => panic!("emu: operand {k:?} of {ins}"),
        }
    }

    /// An operand's size in bytes.
    fn size(&self, ins: &Instruction, i: u32) -> u32 {
        match ins.op_kind(i) {
            OpKind::Register => ins.op_register(i).size() as u32,
            OpKind::Memory => ins.memory_size().size() as u32,
            _ => 4,
        }
    }

    fn push(&mut self, v: u32) {
        self.r[ESP] = self.r[ESP].wrapping_sub(4);
        write(self.r[ESP], 4, v);
    }

    fn pop(&mut self) -> u32 {
        let v = read(self.r[ESP], 4);
        self.r[ESP] = self.r[ESP].wrapping_add(4);
        v
    }

    fn set_flags(&mut self, which: u32, v: u32) {
        self.flags = self.flags & !which | v & which;
    }

    fn cond(&self, c: ConditionCode) -> bool {
        let f = |b: u32| self.flags & b != 0;
        match c {
            ConditionCode::o => f(OF),
            ConditionCode::no => !f(OF),
            ConditionCode::b => f(CF),
            ConditionCode::ae => !f(CF),
            ConditionCode::e => f(ZF),
            ConditionCode::ne => !f(ZF),
            ConditionCode::be => f(CF) || f(ZF),
            ConditionCode::a => !f(CF) && !f(ZF),
            ConditionCode::s => f(SF),
            ConditionCode::ns => !f(SF),
            ConditionCode::p => f(PF),
            ConditionCode::np => !f(PF),
            ConditionCode::l => f(SF) != f(OF),
            ConditionCode::ge => f(SF) == f(OF),
            ConditionCode::le => f(ZF) || f(SF) != f(OF),
            ConditionCode::g => !f(ZF) && f(SF) == f(OF),
            ConditionCode::None => panic!("emu: no condition"),
        }
    }

    /// `a + b + carry`, its flags set.
    fn add(&mut self, a: u32, b: u32, carry: u32, size: u32) -> u32 {
        let m = mask(size);
        let wide = (a as u64) + (b as u64) + carry as u64;
        let r = wide as u32 & m;
        let mut f = szp(r, size);
        if wide > m as u64 {
            f |= CF;
        }
        if (a ^ r) & (b ^ r) & sign(size) != 0 {
            f |= OF;
        }
        f |= (a ^ b ^ r) & AF;
        self.set_flags(ARITH, f);
        r
    }

    /// `a - b - borrow`, its flags set.
    fn sub(&mut self, a: u32, b: u32, borrow: u32, size: u32) -> u32 {
        let m = mask(size);
        let r = a.wrapping_sub(b).wrapping_sub(borrow) & m;
        let mut f = szp(r, size);
        if (b as u64) + borrow as u64 > a as u64 {
            f |= CF;
        }
        if (a ^ b) & (a ^ r) & sign(size) != 0 {
            f |= OF;
        }
        f |= (a ^ b ^ r) & AF;
        self.set_flags(ARITH, f);
        r
    }

    fn logic(&mut self, r: u32, size: u32) -> u32 {
        let r = r & mask(size);
        self.set_flags(ARITH, szp(r, size));
        r
    }

    fn string_step(&self, size: u32) -> u32 {
        if self.flags & DF != 0 { size.wrapping_neg() } else { size }
    }
}

fn sext(v: u32, size: u32) -> i64 {
    match size {
        1 => v as u8 as i8 as i64,
        2 => v as u16 as i16 as i64,
        _ => v as i32 as i64,
    }
}

/// `ins` can't be done (nothing of it is yet): the guest's exception if
/// it's wanted, else the emulator stops, saying `what`.
#[cold]
fn fault(s: &mut State, ins: &Instruction, code: u32, what: &str) {
    if !seh::fault(s, ins.ip32(), code, &[]) {
        panic!("emu: {what} at {:#x}", ins.ip32());
    }
}

pub fn exec(s: &mut State, ins: &Instruction) {
    use Mnemonic as M;
    let m = ins.mnemonic();
    // String instructions (with their repeats).
    if (0..ins.op_count()).any(|i| matches!(ins.op_kind(i), OpKind::MemoryESEDI | OpKind::MemorySegESI)) {
        return string(s, ins);
    }
    match m {
        M::Mov => {
            let size = s.size(ins, 0);
            let (src, dst) = (ins.op_kind(1), ins.op_kind(0));
            if src == OpKind::Register && ins.op_register(1).is_segment_register() {
                let v = if ins.op_register(1) == Register::FS { 0x3B } else { 0x23 };
                let l = s.loc(ins, 0);
                s.put(l, size, v);
            } else if dst == OpKind::Register && ins.op_register(0).is_segment_register() {
                // Segments are flat; FS stays the TEB's.
            } else {
                let v = s.get(s.loc(ins, 1), size);
                let l = s.loc(ins, 0);
                s.put(l, size, v);
            }
        }
        M::Movzx | M::Movsx => {
            let ss = s.size(ins, 1);
            let v = s.get(s.loc(ins, 1), ss);
            let v = if m == M::Movsx { sext(v, ss) as u32 } else { v };
            let (size, l) = (s.size(ins, 0), s.loc(ins, 0));
            s.put(l, size, v);
        }
        M::Lea => {
            let v = s.lea(ins);
            let (size, l) = (s.size(ins, 0), s.loc(ins, 0));
            s.put(l, size, v);
        }
        M::Push if ins.op_kind(0) == OpKind::Register && ins.op_register(0).is_segment_register() => {
            s.push(if ins.op_register(0) == Register::FS { 0x3B } else { 0x23 });
        }
        M::Pop if ins.op_kind(0) == OpKind::Register && ins.op_register(0).is_segment_register() => {
            s.pop();
        }
        M::Push => {
            let size = if ins.op_kind(0) == OpKind::Register { s.size(ins, 0) } else { s.size(ins, 0).max(4) };
            let v = s.get(s.loc(ins, 0), size);
            if size == 2 {
                s.r[ESP] = s.r[ESP].wrapping_sub(2);
                write(s.r[ESP], 2, v);
            } else {
                s.push(v);
            }
        }
        M::Pop => {
            let size = s.size(ins, 0);
            let v = if size == 2 {
                let v = read(s.r[ESP], 2);
                s.r[ESP] = s.r[ESP].wrapping_add(2);
                v
            } else {
                s.pop()
            };
            // pop [esp+x]: the address is computed after ESP is incremented.
            let l = s.loc(ins, 0);
            s.put(l, size, v);
        }
        M::Pushad => {
            let sp = s.r[ESP];
            for n in [EAX, ECX, EDX, EBX] {
                s.push(s.r[n]);
            }
            s.push(sp);
            for n in [5, ESI, EDI] {
                s.push(s.r[n]);
            }
        }
        M::Popad => {
            for n in [EDI, ESI, 5] {
                s.r[n] = s.pop();
            }
            s.pop();
            for n in [EBX, EDX, ECX, EAX] {
                s.r[n] = s.pop();
            }
        }
        M::Pushfd => s.push(s.flags),
        M::Popfd => s.flags = s.pop() & 0x0024_7FD7 | 0x2,
        M::Lahf => {
            let v = s.flags & (SF | ZF | AF | PF | CF) | 2;
            s.r[EAX] = s.r[EAX] & !0xFF00 | v << 8;
        }
        M::Sahf => {
            let v = s.r[EAX] >> 8 & 0xFF;
            s.set_flags(SF | ZF | AF | PF | CF, v);
        }
        M::Add | M::Adc | M::Sub | M::Sbb | M::Cmp => {
            let size = s.size(ins, 0);
            let (l, b) = (s.loc(ins, 0), s.get(s.loc(ins, 1), size));
            let c = s.flags & CF;
            let op = |s: &mut State, a: u32| match m {
                M::Add => s.add(a, b, 0, size),
                M::Adc => s.add(a, b, c, size),
                M::Sub | M::Cmp => s.sub(a, b, 0, size),
                _ => s.sub(a, b, c, size),
            };
            match l {
                Loc::Mem(at) if ins.has_lock_prefix() && m != M::Cmp => {
                    atomic(at, size, |a| op(s, a));
                }
                _ => {
                    let a = s.get(l, size);
                    let r = op(s, a);
                    if m != M::Cmp {
                        s.put(l, size, r);
                    }
                }
            }
        }
        M::And | M::Or | M::Xor | M::Test => {
            let size = s.size(ins, 0);
            let (l, b) = (s.loc(ins, 0), s.get(s.loc(ins, 1), size));
            let op = |s: &mut State, a: u32| {
                s.logic(
                    match m {
                        M::And | M::Test => a & b,
                        M::Or => a | b,
                        _ => a ^ b,
                    },
                    size,
                )
            };
            match l {
                Loc::Mem(at) if ins.has_lock_prefix() && m != M::Test => {
                    atomic(at, size, |a| op(s, a));
                }
                _ => {
                    let a = s.get(l, size);
                    let r = op(s, a);
                    if m != M::Test {
                        s.put(l, size, r);
                    }
                }
            }
        }
        M::Inc | M::Dec => {
            let (size, l) = (s.size(ins, 0), s.loc(ins, 0));
            let cf = s.flags & CF;
            let op = |s: &mut State, a: u32| if m == M::Inc { s.add(a, 1, 0, size) } else { s.sub(a, 1, 0, size) };
            match l {
                Loc::Mem(at) if ins.has_lock_prefix() => {
                    atomic(at, size, |a| op(s, a));
                }
                _ => {
                    let a = s.get(l, size);
                    let r = op(s, a);
                    s.put(l, size, r);
                }
            }
            s.set_flags(CF, cf);
        }
        M::Neg => {
            let (size, l) = (s.size(ins, 0), s.loc(ins, 0));
            let a = s.get(l, size);
            let r = s.sub(0, a, 0, size);
            s.put(l, size, r);
        }
        M::Not => {
            let (size, l) = (s.size(ins, 0), s.loc(ins, 0));
            let a = s.get(l, size);
            s.put(l, size, !a);
        }
        M::Shl | M::Sal | M::Shr | M::Sar | M::Rol | M::Ror | M::Rcl | M::Rcr => shift(s, ins, m),
        M::Shld | M::Shrd => {
            let (size, l) = (s.size(ins, 0), s.loc(ins, 0));
            assert!(size == 4, "emu: {ins} on {size} bytes");
            let (a, b) = (s.get(l, 4), s.get(s.loc(ins, 1), 4));
            let n = s.get(s.loc(ins, 2), 1) & 0x1F;
            if n == 0 {
                return;
            }
            let (r, cf) = if m == M::Shld {
                (a << n | ((b as u64) >> (32 - n)) as u32, a >> (32 - n) & 1)
            } else {
                (a >> n | ((b as u64) << (32 - n)) as u32, a >> (n - 1) & 1)
            };
            let mut f = szp(r, 4) | cf;
            if (r ^ a) & 0x8000_0000 != 0 {
                f |= OF;
            }
            s.set_flags(ARITH, f);
            s.put(l, 4, r);
        }
        M::Mul | M::Imul if ins.op_count() == 1 => {
            let size = s.size(ins, 0);
            let b = s.get(s.loc(ins, 0), size);
            let a = s.get(Loc::Reg(EAX, if size == 4 { 4 } else if size == 2 { 2 } else { 1 }), size);
            let (lo, hi, over) = if m == M::Mul {
                let w = a as u64 * b as u64;
                (w as u32 & mask(size), (w >> (size * 8)) as u32 & mask(size), (w >> (size * 8)) != 0)
            } else {
                let w = sext(a, size) * sext(b, size);
                let lo = w as u32 & mask(size);
                (lo, (w >> (size * 8)) as u32 & mask(size), w != sext(lo, size))
            };
            match size {
                1 => s.r[EAX] = s.r[EAX] & !0xFFFF | hi << 8 | lo,
                2 => {
                    s.r[EAX] = s.r[EAX] & !0xFFFF | lo;
                    s.r[EDX] = s.r[EDX] & !0xFFFF | hi;
                }
                _ => {
                    s.r[EAX] = lo;
                    s.r[EDX] = hi;
                }
            }
            let f = szp(lo, size) | if over { CF | OF } else { 0 };
            s.set_flags(ARITH, f);
        }
        M::Imul => {
            let size = s.size(ins, 0);
            let (a, b) = if ins.op_count() == 3 {
                (s.get(s.loc(ins, 1), size), s.get(s.loc(ins, 2), size))
            } else {
                (s.get(s.loc(ins, 0), size), s.get(s.loc(ins, 1), size))
            };
            let w = sext(a, size) * sext(b, size);
            let lo = w as u32 & mask(size);
            let f = szp(lo, size) | if w != sext(lo, size) { CF | OF } else { 0 };
            s.set_flags(ARITH, f);
            let l = s.loc(ins, 0);
            s.put(l, size, lo);
        }
        M::Div | M::Idiv => {
            let size = s.size(ins, 0);
            let d = s.get(s.loc(ins, 0), size);
            let (lo, hi) = match size {
                1 => (s.r[EAX] & 0xFF, s.r[EAX] >> 8 & 0xFF),
                2 => (s.r[EAX] & 0xFFFF, s.r[EDX] & 0xFFFF),
                _ => (s.r[EAX], s.r[EDX]),
            };
            let bits = size * 8;
            let n = (hi as u64) << bits | lo as u64;
            if d == 0 {
                return fault(s, ins, DIVIDE_BY_ZERO, "divide by zero");
            }
            let (q, r) = if m == M::Div {
                let q = n / d as u64;
                if q > mask(size) as u64 {
                    return fault(s, ins, INTEGER_OVERFLOW, "divide overflow");
                }
                (q as u32, (n % d as u64) as u32)
            } else {
                let n = if bits == 32 { n as i64 } else { ((n << (64 - 2 * bits)) as i64) >> (64 - 2 * bits) };
                let d = sext(d, size);
                match n.checked_div(d) {
                    Some(q) if q == sext(q as u32 & mask(size), size) => (q as u32 & mask(size), (n % d) as u32 & mask(size)),
                    _ => return fault(s, ins, INTEGER_OVERFLOW, "divide overflow"),
                }
            };
            match size {
                1 => s.r[EAX] = s.r[EAX] & !0xFFFF | r << 8 | q,
                2 => {
                    s.r[EAX] = s.r[EAX] & !0xFFFF | q;
                    s.r[EDX] = s.r[EDX] & !0xFFFF | r;
                }
                _ => {
                    s.r[EAX] = q;
                    s.r[EDX] = r;
                }
            }
        }
        M::Cdq => s.r[EDX] = if s.r[EAX] & 0x8000_0000 != 0 { u32::MAX } else { 0 },
        M::Cwde => s.r[EAX] = s.r[EAX] as u16 as i16 as i32 as u32,
        M::Cbw => s.r[EAX] = s.r[EAX] & !0xFFFF | (s.r[EAX] as u8 as i8 as i16 as u16 as u32),
        M::Cwd => s.r[EDX] = s.r[EDX] & !0xFFFF | if s.r[EAX] & 0x8000 != 0 { 0xFFFF } else { 0 },
        M::Xchg => {
            let size = s.size(ins, 0);
            let (a, b) = (s.loc(ins, 0), s.loc(ins, 1));
            // With memory: locked whether said or not (x86's own).
            match (a, b) {
                (Loc::Mem(at), r) | (r, Loc::Mem(at)) => {
                    let v = s.get(r, size);
                    let (old, _) = atomic(at, size, |_| v);
                    s.put(r, size, old);
                }
                _ => {
                    let (va, vb) = (s.get(a, size), s.get(b, size));
                    s.put(a, size, vb);
                    s.put(b, size, va);
                }
            }
        }
        M::Xadd => {
            let size = s.size(ins, 0);
            let (a, b) = (s.loc(ins, 0), s.loc(ins, 1));
            let vb = s.get(b, size);
            match a {
                Loc::Mem(at) => {
                    let (old, _) = atomic(at, size, |va| s.add(va, vb, 0, size));
                    s.put(b, size, old);
                }
                _ => {
                    let va = s.get(a, size);
                    let r = s.add(va, vb, 0, size);
                    s.put(b, size, va);
                    s.put(a, size, r);
                }
            }
        }
        M::Cmpxchg => {
            let size = s.size(ins, 0);
            let (a, b) = (s.loc(ins, 0), s.loc(ins, 1));
            let eax = Loc::Reg(EAX, if size == 4 { 4 } else if size == 2 { 2 } else { 1 });
            let (acc, vb) = (s.get(eax, size), s.get(b, size));
            // The memory written either way (its old value back if unequal),
            // as one atomic step.
            let va = match a {
                Loc::Mem(at) => atomic(at, size, |va| if va == acc { vb } else { va }).0,
                _ => {
                    let va = s.get(a, size);
                    s.put(a, size, if va == acc { vb } else { va });
                    va
                }
            };
            s.sub(acc, va, 0, size);
            if acc != va {
                s.put(eax, size, va);
            }
        }
        M::Cmpxchg8b => {
            let a = s.addr(ins);
            let want = (s.r[EDX] as u64) << 32 | s.r[EAX] as u64;
            let new = (s.r[ECX] as u64) << 32 | s.r[EBX] as u64;
            let old = atomic8(a, want, new);
            if old == want {
                s.flags |= ZF;
            } else {
                s.r[EAX] = old as u32;
                s.r[EDX] = (old >> 32) as u32;
                s.flags &= !ZF;
            }
        }
        M::Bt | M::Bts | M::Btr | M::Btc => {
            let size = s.size(ins, 0);
            let bit = s.get(s.loc(ins, 1), size);
            let l = match (s.loc(ins, 0), ins.op_kind(1)) {
                // A register's bit offset reaches past the operand in memory.
                (Loc::Mem(a), OpKind::Register) => Loc::Mem(a.wrapping_add(((bit as i32) >> 5 << 2) as u32)),
                (l, _) => l,
            };
            let n = bit & (size * 8 - 1);
            let op = |v: u32| match m {
                M::Bts => v | 1 << n,
                M::Btr => v & !(1 << n),
                M::Btc => v ^ 1 << n,
                _ => v,
            };
            match l {
                Loc::Mem(at) if ins.has_lock_prefix() && m != M::Bt => {
                    let (old, _) = atomic(at, size, op);
                    s.set_flags(CF, old >> n & 1);
                }
                _ => {
                    let v = s.get(l, size);
                    s.set_flags(CF, v >> n & 1);
                    if m != M::Bt {
                        s.put(l, size, op(v));
                    }
                }
            }
        }
        // `tzcnt` is `rep bsf` where it isn't known (CPUID doesn't say it is).
        M::Bsf | M::Bsr | M::Tzcnt => {
            let size = s.size(ins, 0);
            let v = s.get(s.loc(ins, 1), size);
            if v == 0 {
                s.flags |= ZF;
            } else {
                s.flags &= !ZF;
                let r = if m != M::Bsr { v.trailing_zeros() } else { 31 - v.leading_zeros() };
                let l = s.loc(ins, 0);
                s.put(l, size, r);
            }
        }
        M::Bswap => {
            let n = reg32(ins.op_register(0));
            s.r[n] = s.r[n].swap_bytes();
        }
        M::Jmp => s.eip = target(s, ins),
        M::Call => {
            let t = target(s, ins);
            if super::calls_on() && !matches!(ins.op_kind(0), OpKind::NearBranch32 | OpKind::NearBranch16) {
                super::note_call(ins.ip32(), t);
            }
            s.push(s.eip);
            s.eip = t;
        }
        M::Ret => {
            s.eip = s.pop();
            if ins.op_count() == 1 {
                s.r[ESP] = s.r[ESP].wrapping_add(ins.immediate(0) as u32);
            }
        }
        M::Enter => {
            let (size, level) = (ins.immediate(0) as u32, ins.immediate(1) as u32);
            assert!(level == 0, "emu: enter with a level");
            s.push(s.r[5]);
            s.r[5] = s.r[ESP];
            s.r[ESP] = s.r[ESP].wrapping_sub(size);
        }
        M::Leave => {
            s.r[ESP] = s.r[5];
            s.r[5] = s.pop();
        }
        M::Loop | M::Loope | M::Loopne => {
            s.r[ECX] = s.r[ECX].wrapping_sub(1);
            let z = s.flags & ZF != 0;
            if s.r[ECX] != 0 && (m == M::Loop || (m == M::Loope && z) || (m == M::Loopne && !z)) {
                s.eip = ins.near_branch32();
            }
        }
        M::Jecxz => {
            if s.r[ECX] == 0 {
                s.eip = ins.near_branch32();
            }
        }
        // Decimal adjustments of AL (and AH).
        M::Daa | M::Das => {
            let (al, cf) = (s.r[EAX] & 0xFF, s.flags & CF != 0);
            let mut v = al;
            let mut f = 0;
            if al & 0xF > 9 || s.flags & AF != 0 {
                let borrow = m == M::Das && v < 6;
                v = if m == M::Daa { v + 6 } else { v.wrapping_sub(6) } & 0xFF;
                f |= AF;
                if cf || borrow || m == M::Daa && al + 6 > 0xFF {
                    f |= CF;
                }
            }
            if al > 0x99 || cf {
                v = if m == M::Daa { v + 0x60 } else { v.wrapping_sub(0x60) } & 0xFF;
                f |= CF;
            } else if m == M::Daa {
                f &= !CF;
            }
            s.r[EAX] = s.r[EAX] & !0xFF | v;
            s.set_flags(CF | AF | SF | ZF | PF, f | szp(v, 1));
        }
        M::Aaa | M::Aas => {
            let mut ax = s.r[EAX] & 0xFFFF;
            let f = if ax & 0xF > 9 || s.flags & AF != 0 {
                ax = if m == M::Aaa { ax + 0x106 } else { ax.wrapping_sub(6).wrapping_sub(0x100) } & 0xFFFF;
                AF | CF
            } else {
                0
            };
            s.r[EAX] = s.r[EAX] & !0xFFFF | ax & 0xFF0F;
            s.set_flags(CF | AF, f);
        }
        M::Aam => {
            let (al, base) = (s.r[EAX] & 0xFF, ins.immediate8() as u32);
            let v = al % base;
            s.r[EAX] = s.r[EAX] & !0xFFFF | (al / base) << 8 | v;
            s.set_flags(SF | ZF | PF, szp(v, 1));
        }
        M::Aad => {
            let (al, ah) = (s.r[EAX] & 0xFF, s.r[EAX] >> 8 & 0xFF);
            let v = (al + ah * ins.immediate8() as u32) & 0xFF;
            s.r[EAX] = s.r[EAX] & !0xFFFF | v;
            s.set_flags(SF | ZF | PF, szp(v, 1));
        }
        M::Xlatb => {
            let a = s.r[EBX].wrapping_add(s.r[EAX] & 0xFF);
            s.r[EAX] = s.r[EAX] & !0xFF | read(a, 1);
        }
        M::Salc => s.r[EAX] = s.r[EAX] & !0xFF | if s.flags & CF != 0 { 0xFF } else { 0 },
        M::Cld => s.flags &= !DF,
        M::Std => s.flags |= DF,
        M::Clc => s.flags &= !CF,
        M::Stc => s.flags |= CF,
        M::Cmc => s.flags ^= CF,
        M::Nop | M::Wait | M::Pause | M::Lfence | M::Sfence | M::Mfence | M::Prefetchnta | M::Prefetcht0 | M::Prefetcht1 | M::Prefetcht2 => {}
        M::Cpuid => cpuid(s, super::sse::seen_from(ins.ip32())),
        M::Rdtsc => {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
            s.r[EAX] = t as u32;
            s.r[EDX] = (t >> 32) as u32;
        }
        M::Int3 if seh::fault(s, ins.ip32(), seh::BREAKPOINT, &[0]) => {}
        M::Int3 => {
            // The stack's first words (return addresses among them): who
            // got here (an int3 is where Storm's code was: `game::sstart`).
            let esp = s.r[ESP];
            let words: Vec<String> = (0..12u32).filter(|i| crate::mem::readable(esp + 4 * i, 4)).map(|i| crate::loader::describe(unsafe { crate::mem::read_u32(esp + 4 * i) })).collect();
            panic!("emu: int3 at {:#x}; the stack: {}", ins.ip32(), words.join(", "))
        }
        M::Ud2 if seh::fault(s, ins.ip32(), seh::ILLEGAL_INSTRUCTION, &[]) => {}
        _ if ins.condition_code() != ConditionCode::None => {
            let c = s.cond(ins.condition_code());
            match m {
                _ if ins.is_jcc_short_or_near() => {
                    if c {
                        s.eip = ins.near_branch32();
                    }
                }
                M::Seto | M::Setno | M::Setb | M::Setae | M::Sete | M::Setne | M::Setbe | M::Seta | M::Sets | M::Setns | M::Setp | M::Setnp | M::Setl | M::Setge | M::Setle | M::Setg => {
                    let l = s.loc(ins, 0);
                    s.put(l, 1, c as u32);
                }
                M::Cmovo | M::Cmovno | M::Cmovb | M::Cmovae | M::Cmove | M::Cmovne | M::Cmovbe | M::Cmova | M::Cmovs | M::Cmovns | M::Cmovp | M::Cmovnp | M::Cmovl | M::Cmovge | M::Cmovle | M::Cmovg => {
                    let size = s.size(ins, 0);
                    let v = s.get(s.loc(ins, 1), size);
                    if c {
                        let l = s.loc(ins, 0);
                        s.put(l, size, v);
                    }
                }
                _ => fpu::exec(s, ins),
            }
        }
        _ if super::sse::is_sse(ins) => super::sse::exec(s, ins),
        _ if super::mmx::is_mmx(ins) => super::mmx::exec(s, ins),
        _ => fpu::exec(s, ins),
    }
}

fn target(s: &State, ins: &Instruction) -> u32 {
    match ins.op_kind(0) {
        OpKind::NearBranch32 | OpKind::NearBranch16 => ins.near_branch32(),
        _ => s.get(s.loc(ins, 0), 4),
    }
}

fn shift(s: &mut State, ins: &Instruction, m: Mnemonic) {
    use Mnemonic as M;
    let (size, l) = (s.size(ins, 0), s.loc(ins, 0));
    let n = if ins.op_count() == 1 { 1 } else { s.get(s.loc(ins, 1), 1) & 0x1F };
    let bits = size * 8;
    let a = s.get(l, size);
    let msb = |v: u32| v >> (bits - 1) & 1;
    match m {
        M::Shl | M::Sal | M::Shr | M::Sar => {
            if n == 0 {
                return;
            }
            let (r, cf) = match m {
                M::Shr => (if n >= bits { 0 } else { a >> n }, if n > bits { 0 } else { (a as u64 >> (n - 1)) as u32 & 1 }),
                M::Sar => {
                    let v = sext(a, size);
                    ((v >> n.min(63)) as u32 & mask(size), (v >> (n - 1).min(63)) as u32 & 1)
                }
                _ => (((a as u64) << n) as u32 & mask(size), if n > bits { 0 } else { ((a as u64) << n >> bits) as u32 & 1 }),
            };
            let of = match m {
                M::Shr => msb(a),
                M::Sar => 0,
                _ => msb(r) ^ cf,
            };
            let f = szp(r, size) | cf | if of != 0 { OF } else { 0 };
            s.set_flags(ARITH, f);
            s.put(l, size, r);
        }
        M::Rol | M::Ror => {
            if n == 0 {
                return;
            }
            let k = n % bits;
            let r = if k == 0 {
                a
            } else if m == M::Rol {
                (a << k | a >> (bits - k)) & mask(size)
            } else {
                (a >> k | a << (bits - k)) & mask(size)
            };
            let (cf, of) = if m == M::Rol { (r & 1, msb(r) ^ (r & 1)) } else { (msb(r), msb(r) ^ (r >> (bits - 2) & 1)) };
            s.set_flags(CF | OF, cf | if of != 0 { OF } else { 0 });
            s.put(l, size, r);
        }
        _ => {
            let k = n % (bits + 1);
            if k == 0 {
                return;
            }
            let c = (s.flags & CF) as u64;
            let w = (c << bits) | a as u64; // bits+1 bits: carry above
            let total = bits + 1;
            let wm = (1u64 << total) - 1;
            let w = if m == M::Rcl { (w << k | w >> (total - k)) & wm } else { (w >> k | w << (total - k)) & wm };
            let r = w as u32 & mask(size);
            let cf = (w >> bits) as u32 & 1;
            let of = if m == M::Rcl { msb(r) ^ cf } else { msb(r) ^ (r >> (bits - 2) & 1) };
            s.set_flags(CF | OF, cf | if of != 0 { OF } else { 0 });
            s.put(l, size, r);
        }
    }
}

fn string(s: &mut State, ins: &Instruction) {
    use Mnemonic as M;
    let m = ins.mnemonic();
    let size = match m {
        M::Movsb | M::Stosb | M::Lodsb | M::Scasb | M::Cmpsb => 1,
        M::Movsw | M::Stosw | M::Lodsw | M::Scasw | M::Cmpsw => 2,
        _ => 4,
    };
    let rep = ins.has_rep_prefix() || ins.has_repne_prefix();
    let src_seg = if ins.memory_segment() == Register::FS { s.fs } else { 0 };
    loop {
        if rep && s.r[ECX] == 0 {
            return;
        }
        let step = s.string_step(size);
        let mut stop = false;
        match m {
            M::Movsb | M::Movsw | M::Movsd => {
                let v = read(s.r[ESI].wrapping_add(src_seg), size);
                write(s.r[EDI], size, v);
                s.r[ESI] = s.r[ESI].wrapping_add(step);
                s.r[EDI] = s.r[EDI].wrapping_add(step);
            }
            M::Stosb | M::Stosw | M::Stosd => {
                write(s.r[EDI], size, s.r[EAX] & mask(size));
                s.r[EDI] = s.r[EDI].wrapping_add(step);
            }
            M::Lodsb | M::Lodsw | M::Lodsd => {
                let v = read(s.r[ESI].wrapping_add(src_seg), size);
                let l = Loc::Reg(EAX, if size == 4 { 4 } else if size == 2 { 2 } else { 1 });
                s.put(l, size, v);
                s.r[ESI] = s.r[ESI].wrapping_add(step);
            }
            M::Scasb | M::Scasw | M::Scasd => {
                let v = read(s.r[EDI], size);
                s.sub(s.r[EAX] & mask(size), v, 0, size);
                s.r[EDI] = s.r[EDI].wrapping_add(step);
                stop = true;
            }
            M::Cmpsb | M::Cmpsw | M::Cmpsd => {
                let a = read(s.r[ESI].wrapping_add(src_seg), size);
                let b = read(s.r[EDI], size);
                s.sub(a, b, 0, size);
                s.r[ESI] = s.r[ESI].wrapping_add(step);
                s.r[EDI] = s.r[EDI].wrapping_add(step);
                stop = true;
            }
            _ => panic!("emu: string instruction {ins} at {:#x}, {:x?}; the stack: {}", ins.ip32(), s.r, crate::win::guest_stack(s.r[ESP], 256).join(", ")),
        }
        if !rep {
            return;
        }
        s.r[ECX] = s.r[ECX].wrapping_sub(1);
        if stop {
            let z = s.flags & ZF != 0;
            if (ins.has_repe_prefix() && !z) || (ins.has_repne_prefix() && z) {
                return;
            }
        }
    }
}

/// CPUID as a Pentium Pro's with the x87 and nothing newer: the game's
/// MMX, SSE and 3DNow! paths left alone. Run by a module told of SSE2
/// ([`super::sse::sees_sse2`]) a Pentium M's: MMX, SSE and SSE2, nothing
/// after (no FXSR: `fxsave` isn't known).
fn cpuid(s: &mut State, sse2: bool) {
    let (a, b, c, d) = match s.r[EAX] {
        0 => (1, u32::from_le_bytes(*b"Genu"), u32::from_le_bytes(*b"ntel"), u32::from_le_bytes(*b"ineI")),
        // Family 6, the FPU, TSC, CX8, CMOV.
        1 if sse2 => (0x0000_06D8, 0, 0, 0x0680_8111),
        1 => (0x0000_0611, 0, 0, 0x0000_8111),
        _ => (0, 0, 0, 0),
    };
    s.r[EAX] = a;
    s.r[EBX] = b;
    s.r[ECX] = c;
    s.r[EDX] = d;
}
