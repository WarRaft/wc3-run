//! The simulation's floats: IEEE single precision bits, computed with
//! integers (the same on any CPU, how the game played between PC and
//! PowerPC Macs). Not IEEE arithmetic: results are truncated, not rounded;
//! zero exponents are zero (no subnormals); no infinities or NaNs, an
//! exponent too large wraps. Each is written as the original computes it,
//! word by word.
//!
//! The functions take pointers: ECX the result, EDX the first operand,
//! the second on the stack (popped); the result's pointer returned.

use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

/// Words of the reciprocal's table (1025, by the top 10 bits of the
/// mantissa) in Game.dll's data.
const RECIPROCAL_TABLE: u32 = 0x6F97_74C8;

fn sar(v: u32, n: u32) -> u32 {
    (v as i32).wrapping_shr(n) as u32
}

/// The mantissa with its hidden bit, doubled, signed as the float.
fn signed_mantissa(f: u32) -> u32 {
    let s = sar(f, 31);
    (((f & 0x7F_FFFF) | 0x80_0000) << 1 ^ s).wrapping_sub(s)
}

/// a + b.
pub fn add(a: u32, b: u32) -> u32 {
    let (ea, eb) = (a & 0x7F80_0000, b & 0x7F80_0000);
    if ea == 0 {
        return b;
    }
    if eb == 0 {
        return a;
    }
    let (mut ma, mut mb) = (signed_mantissa(a), signed_mantissa(b));
    let diff = eb.wrapping_sub(ea) as i32;
    let exp;
    if diff > 0 {
        if diff >= 0x0B80_0000 {
            return b;
        }
        ma = sar(ma, diff as u32 >> 23);
        exp = eb;
    } else {
        if diff <= 0xF480_0000u32 as i32 {
            return a;
        }
        mb = sar(mb, ea.wrapping_sub(eb) >> 23);
        exp = ea;
    }
    let mut sum = mb.wrapping_add(ma);
    if sum == 0 {
        return 0;
    }
    let sign = sum & 0x8000_0000;
    if (sum as i32) < 0 {
        sum = sum.wrapping_neg();
    }
    let shift = 8i32 - sum.leading_zeros() as i32;
    sum = if shift >= 0 { sar(sum, shift as u32) } else { sum.wrapping_shl((-shift) as u32) };
    ((shift - 1) as u32).wrapping_shl(23).wrapping_add(exp) | (sum & 0x7F_FFFF) | sign
}

/// a - b: a + (-b), the original's own way.
pub fn sub(a: u32, b: u32) -> u32 {
    add(a, b ^ 0x8000_0000)
}

/// a * b.
pub fn mul(a: u32, b: u32) -> u32 {
    let sign = (a ^ b) & 0x8000_0000;
    let (fa, fb) = (a & 0x7F_FFFF, b & 0x7F_FFFF);
    let (ea, eb) = (a & 0x7F80_0000, b & 0x7F80_0000);
    if fa == 0 || fb == 0 {
        if ea == 0 || eb == 0 {
            return 0;
        }
        let e = eb.wrapping_add(ea).wrapping_sub(0x3F80_0000);
        let keep = !sar(e.wrapping_add(0xFF80_0000), 31);
        return (e | fb | fa | sign) & keep;
    }
    let p = (((fa | 0xFF80_0000) << 8) as u64 * ((fb | 0xFF80_0000) << 8) as u64 >> 32) as u32;
    let top = p >> 31;
    let e = eb.wrapping_add(ea).wrapping_sub(0x3F80_0000);
    let m = (p >> top) >> 7 & 0x7F_FFFF;
    let keep = !sar(e.wrapping_add(0xFF80_0000), 31);
    (m | (top << 23).wrapping_add(e) | sign) & keep
}

/// 1 / a, from a table and one correction.
pub fn reciprocal(a: u32) -> u32 {
    let f = a & 0x7F_FFFF;
    let i = f >> 13;
    let t = |k: u32| unsafe { mem::read_u32(RECIPROCAL_TABLE + 4 * k) };
    let (t0, t1) = (t(i), t(i + 1));
    let low = f << 19;
    let x = ((low >> 13 | low) >> 13) | low;
    let step = (t0.wrapping_sub(t1) as u64 * x as u64 >> 32) as u32;
    let e = t0.wrapping_sub(step).wrapping_sub(a & 0x7F80_0000).wrapping_add(0x7E80_0000);
    let keep = !sar(e.wrapping_sub(0x80_0000), 31);
    ((a & 0x8000_0000) | e) & keep
}

/// a / b: 1.0 when they're the same bits, else a times b's reciprocal.
pub fn div(a: u32, b: u32) -> u32 {
    if a == b {
        return 0x3F80_0000;
    }
    mul(a, reciprocal(b))
}

/// An integer as a float (truncated).
pub fn from_int(v: u32) -> u32 {
    if v == 0 {
        return 0;
    }
    let sign = v & 0x8000_0000;
    let m = if (v as i32) < 0 { v.wrapping_neg() } else { v };
    let z = m.leading_zeros();
    let s = z as i32 - 8;
    let m = if s >= 0 { m.wrapping_shl(s as u32) } else { sar(m, (-s) as u32) };
    (31 - z + 0x7F) << 23 | (m & 0x7F_FFFF) | sign
}

/// A float as an integer, towards zero (past 2^31 the shift wraps, as the
/// original's does).
pub fn to_int(f: u32) -> u32 {
    let e = f >> 23 & 0xFF;
    if e < 0x7F {
        return 0;
    }
    let m = (f & 0x7F_FFFF) | 0x80_0000;
    let s = 0x96i32 - e as i32;
    let m = if s >= 0 { m.wrapping_shr(s as u32) } else { m.wrapping_shl((-s) as u32) };
    let sg = sar(f, 31);
    (m ^ sg).wrapping_sub(sg)
}

fn rd(p: u32) -> u32 {
    unsafe { mem::read_u32(p) }
}

/// (out, a, b): *out = op(*a, *b), out returned.
fn binary(c: &Call, op: fn(u32, u32) -> u32) -> u64 {
    let v = op(rd(c.edx), rd(c.arg(0)));
    unsafe { mem::write_u32(c.ecx, v) };
    c.ecx as u64
}

fn add_h(c: &mut Call) -> u64 {
    binary(c, add)
}
fn sub_h(c: &mut Call) -> u64 {
    binary(c, sub)
}
fn mul_h(c: &mut Call) -> u64 {
    binary(c, mul)
}
fn div_h(c: &mut Call) -> u64 {
    // The original leaves b's reciprocal in its argument's slot; nothing
    // reads it after.
    binary(c, div)
}
fn reciprocal_h(c: &mut Call) -> u64 {
    unsafe { mem::write_u32(c.ecx, reciprocal(rd(c.edx))) };
    c.ecx as u64
}
fn from_int_h(c: &mut Call) -> u64 {
    unsafe { mem::write_u32(c.ecx, from_int(c.edx)) };
    c.ecx as u64
}
fn to_int_h(c: &mut Call) -> u64 {
    to_int(rd(c.ecx)) as u64
}

/// Floats to try: any bits, and ones near each other (exponents within
/// the 23 the sums shift through), zeros, small integers.
struct Floats(u64);

impl Floats {
    fn bits(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 as u32
    }
    fn near(&mut self, e: u32) -> u32 {
        let r = self.bits();
        let e = (e as i32 + (r % 61) as i32 - 30).clamp(0, 255) as u32;
        (r & 0x8000_0000) | e << 23 | (self.bits() & 0x7F_FFFF) >> (r >> 8 & 0x1F).min(23) * (r >> 13 & 1)
    }
    fn pair(&mut self, i: usize) -> (u32, u32) {
        match i % 8 {
            0 => (self.bits(), self.bits()),
            1 => {
                let a = self.near(0x7F);
                (a, a)
            }
            2 => (0, self.near(0x7F)),
            3 => (self.near(0x7F), self.bits() & 0x807F_FFFF),
            _ => {
                let a = self.near(0x7F);
                (a, self.near(a >> 23 & 0xFF))
            }
        }
    }
}

const N: usize = 1_000_000;

/// The original and ours on the same pairs: `call` runs the original
/// (out, a, b in a page of the guest's), `ours` the Rust one.
fn check_with(cpu: &mut dyn Cpu, at: u32, ours: impl Fn(u32, u32) -> u32, two: bool, by_value: bool) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let (out, pa, pb) = (page, page + 4, page + 8);
    let mut fl = Floats(0x2545_F491_4F6C_DD1D ^ at as u64);
    let mut r = Ok(N);
    for i in 0..N {
        let (a, b) = fl.pair(i);
        let a = if by_value && i % 3 == 0 { (fl.bits() as i32 >> (fl.bits() % 31)) as u32 } else { a };
        unsafe {
            mem::write_u32(out, 0xDEAD_BEEF);
            mem::write_u32(pa, a);
            mem::write_u32(pb, b);
        }
        let ret = if two {
            hook::call_fast(cpu, at, out, pa, &[pb])
        } else if by_value {
            hook::call_fast(cpu, at, out, a, &[])
        } else {
            hook::call_fast(cpu, at, out, pa, &[])
        };
        let theirs = rd(out);
        let want = ours(a, b);
        if theirs != want || ret != out {
            r = Err(format!("{a:#010x}, {b:#010x}: the original {theirs:#010x}, ours {want:#010x}"));
            break;
        }
    }
    mem::unmap(page);
    r
}

fn check_add(c: &mut dyn Cpu) -> Result<usize, String> {
    check_with(c, ADD.at, add, true, false)
}
fn check_sub(c: &mut dyn Cpu) -> Result<usize, String> {
    check_with(c, SUB.at, sub, true, false)
}
fn check_mul(c: &mut dyn Cpu) -> Result<usize, String> {
    check_with(c, MUL.at, mul, true, false)
}
fn check_div(c: &mut dyn Cpu) -> Result<usize, String> {
    check_with(c, DIV.at, div, true, false)
}
fn check_reciprocal(c: &mut dyn Cpu) -> Result<usize, String> {
    check_with(c, RECIPROCAL.at, |a, _| reciprocal(a), false, false)
}
fn check_from_int(c: &mut dyn Cpu) -> Result<usize, String> {
    check_with(c, FROM_INT.at, |a, _| from_int(a), false, true)
}
fn check_to_int(c: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x1357_9BDF_2468_ACE0);
    let mut r = Ok(N);
    for i in 0..N {
        let f = if i % 2 == 0 { fl.bits() } else { fl.near(0x8F) };
        unsafe { mem::write_u32(page, f) };
        let theirs = hook::call_fast(c, TO_INT.at, page, 0, &[]);
        if theirs != to_int(f) {
            r = Err(format!("{f:#010x}: the original {theirs:#x}, ours {:#x}", to_int(f)));
            break;
        }
    }
    mem::unmap(page);
    r
}

pub const ADD: Replacement = Replacement {
    name: "SoftFloat_Add",
    at: 0x6F6E_F000,
    // push ecx; push ebx; push ebp; push esi; push edi; mov edi, [edx]
    starts: &[0x51, 0x53, 0x55, 0x56, 0x57, 0x8B, 0x3A, 0x8B, 0xDF],
    pop: 4,
    handler: add_h,
    check: Some(check_add),
};

pub const SUB: Replacement = Replacement {
    name: "SoftFloat_Sub",
    at: 0x6F6E_EEF0,
    // push ecx; push ebx; mov ebx, [edx]; push ebp; mov eax, ecx
    starts: &[0x51, 0x53, 0x8B, 0x1A, 0x55, 0x8B, 0xC1],
    pop: 4,
    handler: sub_h,
    check: Some(check_sub),
};

pub const MUL: Replacement = Replacement {
    name: "SoftFloat_Mul",
    at: 0x6F6E_EE20,
    // mov eax, [edx]; push ebx; push ebp; mov ebp, ecx
    starts: &[0x8B, 0x02, 0x53, 0x55, 0x8B, 0xE9],
    pop: 4,
    handler: mul_h,
    check: Some(check_mul),
};

pub const DIV: Replacement = Replacement {
    name: "SoftFloat_Div",
    at: 0x6F6E_FE10,
    // push esi; push edi; mov edi, edx; mov eax, [edi]
    starts: &[0x56, 0x57, 0x8B, 0xFA, 0x8B, 0x07],
    pop: 4,
    handler: div_h,
    check: Some(check_div),
};

pub const RECIPROCAL: Replacement = Replacement {
    name: "SoftFloat_Reciprocal",
    at: 0x6F6E_F100,
    // push ebx; push esi; mov esi, [edx]; mov eax, esi
    starts: &[0x53, 0x56, 0x8B, 0x32, 0x8B, 0xC6],
    pop: 0,
    handler: reciprocal_h,
    check: Some(check_reciprocal),
};

pub const FROM_INT: Replacement = Replacement {
    name: "SoftFloat_FromInt",
    at: 0x6F6E_F350,
    // push esi; mov esi, edx; test esi, esi; push edi; mov edi, ecx
    starts: &[0x56, 0x8B, 0xF2, 0x85, 0xF6, 0x57, 0x8B, 0xF9],
    pop: 0,
    handler: from_int_h,
    check: Some(check_from_int),
};

pub const TO_INT: Replacement = Replacement {
    name: "SoftFloat_ToInt",
    at: 0x6F6E_EC20,
    // push esi; mov esi, [ecx]; mov edx, esi; shr edx, 0x17
    starts: &[0x56, 0x8B, 0x31, 0x8B, 0xD6, 0xC1, 0xEA, 0x17],
    pop: 0,
    handler: to_int_h,
    check: Some(check_to_int),
};
