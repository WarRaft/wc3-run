//! MMX: the instructions the game's modules have (Game.dll's blending runs
//! them without asking CPUID; Miles' mixer's behind its check). An MMX
//! register is the x87's physical register of its number, its 64 bits the
//! x87's mantissa: an MMX instruction sets the x87's TOP to 0 and every
//! register full, `emms` every one empty. Kept as 64 bits of their own
//! (`Fpu::mm`): the x87's value of a register MMX wrote isn't a double.
//! What the game doesn't have (a module told of SSE2 may) is done as
//! SSE2's of the same name (`sse::integers`); what has an XMM register or
//! converts to or from MMX's is `sse`'s.

use super::exec::{read, write};
use super::State;
use iced_x86::{Instruction, Mnemonic, OpKind, Register};

fn mm(r: Register) -> usize {
    r.number() - Register::MM0.number()
}

fn read64(a: u32) -> u64 {
    read(a, 4) as u64 | (read(a + 4, 4) as u64) << 32
}

/// Operand `i` as 64 bits (a general register or 32 bits of memory
/// zero-extended for `movd`).
fn get(s: &State, ins: &Instruction, i: u32) -> u64 {
    match ins.op_kind(i) {
        OpKind::Register => {
            let r = ins.op_register(i);
            if r.is_mm() { s.fpu.mm[mm(r)] } else { s.r[r.number() - Register::EAX.number()] as u64 }
        }
        OpKind::Memory if ins.memory_size().size() == 4 => read(s.addr(ins), 4) as u64,
        OpKind::Memory => read64(s.addr(ins)),
        _ => ins.immediate(i),
    }
}

fn put(s: &mut State, ins: &Instruction, v: u64) {
    match ins.op_kind(0) {
        OpKind::Register => {
            let r = ins.op_register(0);
            if r.is_mm() {
                s.fpu.mm[mm(r)] = v;
            } else {
                s.r[r.number() - Register::EAX.number()] = v as u32;
            }
        }
        _ => {
            let a = s.addr(ins);
            write(a, 4, v as u32);
            if ins.memory_size().size() == 8 {
                write(a + 4, 4, (v >> 32) as u32);
            }
        }
    }
}

/// `f` on each `bits`-wide lane of `a` and `b`.
fn lanes(a: u64, b: u64, bits: u32, f: impl Fn(u64, u64) -> u64) -> u64 {
    let m = if bits == 64 { u64::MAX } else { (1 << bits) - 1 };
    (0..64 / bits).fold(0, |r, i| r | (f(a >> (i * bits) & m, b >> (i * bits) & m) & m) << (i * bits))
}

fn sext(v: u64, bits: u32) -> i64 {
    (v << (64 - bits)) as i64 >> (64 - bits)
}

/// Signed lanes of `bits` packed to half as wide, saturated: `a`'s then `b`'s.
fn pack(a: u64, b: u64, bits: u32) -> u64 {
    let half = bits / 2;
    let (lo, hi) = (-(1i64 << (half - 1)), (1i64 << (half - 1)) - 1);
    let n = 64 / bits;
    let m = (1u64 << bits) - 1;
    let mut r = 0u64;
    for (k, v) in [a, b].into_iter().enumerate() {
        for i in 0..n {
            let x = sext(v >> (i * bits) & m, bits).clamp(lo, hi) as u64 & ((1 << half) - 1);
            r |= x << ((k as u32 * n + i) * half);
        }
    }
    r
}

pub fn is_mmx(ins: &Instruction) -> bool {
    ins.mnemonic() == Mnemonic::Emms || (0..ins.op_count()).any(|i| ins.op_kind(i) == OpKind::Register && ins.op_register(i).is_mm())
}

pub fn exec(s: &mut State, ins: &Instruction) {
    use Mnemonic as M;
    let m = ins.mnemonic();
    if m == M::Emms {
        s.fpu.free_all();
        return;
    }
    s.fpu.mmx();
    if m == M::Maskmovq {
        let to = s.r[super::EDI].wrapping_add(if ins.memory_segment() == Register::FS { s.fs } else { 0 });
        let (v, mask) = (get(s, ins, 1), get(s, ins, 2));
        for i in (0..8).filter(|i| mask >> (8 * i + 7) & 1 != 0) {
            write(to.wrapping_add(i), 1, (v >> (8 * i)) as u32);
        }
        return;
    }
    let a = get(s, ins, 0);
    let b = get(s, ins, 1);
    let shift = |bits: u32, f: &dyn Fn(u64, u32) -> u64| {
        let c = b.min(bits as u64) as u32;
        lanes(a, 0, bits, |x, _| f(x, c))
    };
    let v = match m {
        M::Movq | M::Movd => b,
        M::Por => a | b,
        M::Pand => a & b,
        M::Pandn => !a & b,
        M::Pxor => a ^ b,
        M::Psllq => shift(64, &|x, c| if c >= 64 { 0 } else { x << c }),
        M::Psrlq => shift(64, &|x, c| if c >= 64 { 0 } else { x >> c }),
        M::Psrad => shift(32, &|x, c| (sext(x, 32) >> c.min(31)) as u64),
        M::Psraw => shift(16, &|x, c| (sext(x, 16) >> c.min(15)) as u64),
        M::Pcmpeqb => lanes(a, b, 8, |x, y| if x == y { 0xFF } else { 0 }),
        M::Paddusb => lanes(a, b, 8, |x, y| (x + y).min(0xFF)),
        M::Pavgb => lanes(a, b, 8, |x, y| (x + y + 1) >> 1),
        M::Pminsw => lanes(a, b, 16, |x, y| if sext(x, 16) < sext(y, 16) { x } else { y }),
        M::Packssdw => pack(a, b, 32),
        M::Packsswb => pack(a, b, 16),
        M::Pmaddwd => lanes(a, b, 32, |x, y| {
            let p = |i: u32| sext(x >> (16 * i) & 0xFFFF, 16) * sext(y >> (16 * i) & 0xFFFF, 16);
            (p(0) + p(1)) as u64
        }),
        M::Movntq => b,
        M::Pshufw => super::sse::shuffled(b as u128, 16, 0, ins.immediate8()) as u64,
        M::Pmovmskb => super::sse::signs(b as u128, 8, 64) as u64,
        M::Pextrw => b >> (16 * (ins.immediate8() & 3)) & 0xFFFF,
        M::Pinsrw => {
            let at = 16 * (ins.immediate8() & 3);
            a & !(0xFFFF << at) | (b & 0xFFFF) << at
        }
        _ => match super::sse::integers(m, a as u128, b as u128, 64) {
            Some(v) => v as u64,
            None => panic!("emu: no instruction {m:?} ({ins}) at {:#x}", ins.ip32()),
        },
    };
    put(s, ins, v);
}
