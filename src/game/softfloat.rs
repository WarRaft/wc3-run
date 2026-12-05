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

pub(super) fn sar(v: u32, n: u32) -> u32 {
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
    let p = ((((fa | 0xFF80_0000) << 8) as u64 * ((fb | 0xFF80_0000) << 8) as u64) >> 32) as u32;
    let top = p >> 31;
    let e = eb.wrapping_add(ea).wrapping_sub(0x3F80_0000);
    let m = (p >> top) >> 7 & 0x7F_FFFF;
    let keep = !sar(e.wrapping_add(0xFF80_0000), 31);
    (m | (top << 23).wrapping_add(e) | sign) & keep
}

/// 1 / a, from a table and one correction.
pub fn reciprocal(a: u32) -> u32 {
    reciprocal_with(a, |k| unsafe { mem::read_u32(RECIPROCAL_TABLE + 4 * k) })
}

/// [`reciprocal`] with the table's entries from `t` (its index): the game's
/// table, or another (tests/matching.rs).
pub fn reciprocal_with(a: u32, t: impl Fn(u32) -> u32) -> u32 {
    let f = a & 0x7F_FFFF;
    let i = f >> 13;
    let (t0, t1) = (t(i), t(i + 1));
    let low = f << 19;
    let x = ((low >> 13 | low) >> 13) | low;
    let step = ((t0.wrapping_sub(t1) as u64 * x as u64) >> 32) as u32;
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

pub(super) fn rd(p: u32) -> u32 {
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
pub(super) struct Floats(pub u64);

impl Floats {
    pub fn bits(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 as u32
    }
    pub fn near(&mut self, e: u32) -> u32 {
        let r = self.bits();
        let e = (e as i32 + (r % 61) as i32 - 30).clamp(0, 255) as u32;
        (r & 0x8000_0000) | e << 23 | (self.bits() & 0x7F_FFFF) >> ((r >> 8 & 0x1F).min(23) * (r >> 13 & 1))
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

pub(super) const N: usize = 1_000_000;

/// The original and ours on the same pairs: `call` runs the original
/// (out, a, b in a page of the guest's), `ours` the Rust one.
pub(super) fn check_with(cpu: &mut dyn Cpu, at: u32, ours: impl Fn(u32, u32) -> u32, two: bool, by_value: bool) -> Result<usize, String> {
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

pub const ADD: Replacement = Replacement { eax: false,
    name: "SoftFloat_Add",
    at: 0x6F6E_F000,
    // push ecx; push ebx; push ebp; push esi; push edi; mov edi, [edx]
    starts: &[0x51, 0x53, 0x55, 0x56, 0x57, 0x8B, 0x3A, 0x8B, 0xDF],
    pop: 4,
    handler: add_h,
    check: Some(check_add),
};

pub const SUB: Replacement = Replacement { eax: false,
    name: "SoftFloat_Sub",
    at: 0x6F6E_EEF0,
    // push ecx; push ebx; mov ebx, [edx]; push ebp; mov eax, ecx
    starts: &[0x51, 0x53, 0x8B, 0x1A, 0x55, 0x8B, 0xC1],
    pop: 4,
    handler: sub_h,
    check: Some(check_sub),
};

pub const MUL: Replacement = Replacement { eax: false,
    name: "SoftFloat_Mul",
    at: 0x6F6E_EE20,
    // mov eax, [edx]; push ebx; push ebp; mov ebp, ecx
    starts: &[0x8B, 0x02, 0x53, 0x55, 0x8B, 0xE9],
    pop: 4,
    handler: mul_h,
    check: Some(check_mul),
};

pub const DIV: Replacement = Replacement { eax: false,
    name: "SoftFloat_Div",
    at: 0x6F6E_FE10,
    // push esi; push edi; mov edi, edx; mov eax, [edi]
    starts: &[0x56, 0x57, 0x8B, 0xFA, 0x8B, 0x07],
    pop: 4,
    handler: div_h,
    check: Some(check_div),
};

pub const RECIPROCAL: Replacement = Replacement { eax: false,
    name: "SoftFloat_Reciprocal",
    at: 0x6F6E_F100,
    // push ebx; push esi; mov esi, [edx]; mov eax, esi
    starts: &[0x53, 0x56, 0x8B, 0x32, 0x8B, 0xC6],
    pop: 0,
    handler: reciprocal_h,
    check: Some(check_reciprocal),
};

pub const FROM_INT: Replacement = Replacement { eax: false,
    name: "SoftFloat_FromInt",
    at: 0x6F6E_F350,
    // push esi; mov esi, edx; test esi, esi; push edi; mov edi, ecx
    starts: &[0x56, 0x8B, 0xF2, 0x85, 0xF6, 0x57, 0x8B, 0xF9],
    pop: 0,
    handler: from_int_h,
    check: Some(check_from_int),
};

pub const TO_INT: Replacement = Replacement { eax: false,
    name: "SoftFloat_ToInt",
    at: 0x6F6E_EC20,
    // push esi; mov esi, [ecx]; mov edx, esi; shr edx, 0x17
    starts: &[0x56, 0x8B, 0x31, 0x8B, 0xD6, 0xC1, 0xEA, 0x17],
    pop: 0,
    handler: to_int_h,
    check: Some(check_to_int),
};

/// A float as an integer, towards zero, saturated from 2^31 (R2I's).
pub fn to_int_saturated(f: u32) -> u32 {
    let e = f >> 23 & 0xFF;
    if e < 0x7F {
        return 0;
    }
    if e >= 0x9E {
        return 0x8000_0000u32.wrapping_sub(!f >> 31);
    }
    to_int(f)
}

// Trigonometry: an angle times SINE_SCALE (2^20 / 2pi: a turn is 2^20)
// as an integer: its top two bits of the 20 the quadrant, the next 10 an
// entry of a quarter sine's table, the low 8 a step to the next entry.

/// The angle's scale (computed as Game.dll starts).
const SINE_SCALE: u32 = 0x6FAD_A910;
/// The quarter sine: 1025 words, sin as a fraction of 2^31.
const SINE_TABLE: u32 = 0x6F97_84D0;

fn sine_of_turn(n: u32, quarter: u32) -> u32 {
    let q = ((n as i32 >> 18) as u32).wrapping_add(quarter) & 3;
    let i = (n as i32 >> 8) as u32 & 0x3FF;
    let step = (n & 0xFF).wrapping_mul(0x0101_0101);
    let t = |k: u32| rd(SINE_TABLE + 4 * k);
    let hi = |d: u32| ((d as u64 * step as u64) >> 32) as u32;
    let v = if q & 1 != 0 {
        let e = t(1024 - i);
        e.wrapping_sub(hi(e.wrapping_sub(t(1023 - i))))
    } else {
        let e = t(i);
        e.wrapping_add(hi(t(i + 1).wrapping_sub(e)))
    };
    let s = if q & 2 != 0 { u32::MAX } else { 0 };
    let f = from_int((v ^ s).wrapping_sub(s));
    // / 2^31: the exponent less 31 (a zero stays zero).
    if f & 0x7F80_0000 != 0 { f.wrapping_sub(0x0F80_0000) } else { f }
}

fn turn(x: u32) -> u32 {
    to_int(mul(x, rd(SINE_SCALE)))
}

pub fn sin(x: u32) -> u32 {
    sine_of_turn(turn(x), 0)
}

pub fn cos(x: u32) -> u32 {
    sine_of_turn(turn(x), 1)
}

/// sin / cos, by SoftFloat_Div (1.0 when their bits are the same).
pub fn tan(x: u32) -> u32 {
    div(sin(x), cos(x))
}

/// The integer square root of a 32-bit word, as a 16-bit root (two bits a
/// step).
pub fn isqrt(mut v: u32) -> u32 {
    let (mut rem, mut root) = (0u32, 0u32);
    for _ in 0..16 {
        rem = rem << 2 | v >> 30;
        v <<= 2;
        root <<= 1;
        if root < rem {
            rem = rem.wrapping_sub(root).wrapping_sub(1);
            root += 2;
        }
    }
    root >> 1
}

/// The square root: 0 for zero and the negative; the mantissa's root by
/// isqrt, the exponent halved (an odd one times sqrt 2).
pub fn sqrt(x: u32) -> u32 {
    if (x << 1) & !sar(x, 31) == 0 {
        return 0;
    }
    let f = x & 0x7F_FFFF;
    let e = (x >> 23 & 0xFF) as i32 - 0x7F;
    let r = isqrt((f | 0xFF80_0000) << 8 | f >> 15);
    let m = (r.wrapping_sub(0xB504).wrapping_mul(0xB505) >> 8) | 0x3F80_0000;
    let odd = (e << 31) >> 31;
    let half = (odd + e) / 2;
    let scale = ((half + 0x7F) as u32) << 23 | (odd as u32 & 0x35_04F3);
    mul(scale, m)
}

fn unary_h(c: &Call, op: fn(u32) -> u32) -> u64 {
    unsafe { mem::write_u32(c.ecx, op(rd(c.edx))) };
    c.ecx as u64
}
fn sin_h(c: &mut Call) -> u64 {
    unary_h(c, sin)
}
fn cos_h(c: &mut Call) -> u64 {
    unary_h(c, cos)
}
fn tan_h(c: &mut Call) -> u64 {
    unary_h(c, tan)
}
fn sqrt_h(c: &mut Call) -> u64 {
    unary_h(c, sqrt)
}
/// (x, sin out, cos out).
fn sin_cos_h(c: &mut Call) -> u64 {
    let x = rd(c.ecx);
    let n = turn(x);
    let (s, co) = (sine_of_turn(n, 0), sine_of_turn(n, 1));
    unsafe {
        mem::write_u32(c.edx, s);
        mem::write_u32(c.arg(0), co);
    }
    // EAX as the original leaves it: the cosine's bits.
    co as u64
}
fn isqrt_h(c: &mut Call) -> u64 {
    isqrt(c.edx) as u64
}
fn to_int_saturated_h(c: &mut Call) -> u64 {
    to_int_saturated(rd(c.ecx)) as u64
}

fn check_unary(c: &mut dyn Cpu, at: u32, op: fn(u32) -> u32) -> Result<usize, String> {
    check_with(c, at, move |a, _| op(a), false, false)
}
/// Constants of the trigonometry, logarithms and powers, as Game.dll's
/// static initializers (+0x863af0 ...) write them: they run later than
/// its DllMain, so for the checks they're put there meanwhile (both sides
/// read them) and given back after.
const LATE_CONSTANTS: [(u32, u32); 22] = [
    (0x6FAD_A8BC, 0x3F61_2AD1),
    (0x6FAD_A8C0, 0x3FA8_E5A3),
    (0x6FAD_A8C4, 0x3F28_E5A3),
    (0x6FAD_A8C8, 0x3FDE_DC67),
    (0x6FAD_A8CC, 0xBE8D_F4E0),
    (0x6FAD_A8D0, 0xBF0D_F4E0),
    (0x6FAD_A8D4, 0xBE88_D424),
    (0x6FAD_A8D8, 0xBF19_BF59),
    (0x6FAD_A8DC, 0x3FA4_5AF2),
    (0x6FAD_A8E0, 0x3EFF_FFBD),
    (0x6FAD_A8E4, 0x3E2A_B479),
    (0x6FAD_A8E8, 0x3D29_6EC9),
    (0x6FAD_A8EC, 0x3C1A_534C),
    (0x6FAD_A8F0, 0x3F7F_FFF0),
    (0x6FAD_A8F4, 0x3E84_15A6),
    (0x6FAD_A8F8, 0x3F17_592E),
    (0x6FAD_A8FC, 0x3E89_30A3),
    (0x6FAD_A900, 0x3F13_CD3A),
    (0x6FAD_A904, 0xBF13_CD3A),
    (SINE_SCALE, 0x4822_F983),
    (0, 0),
    (0, 0),
];

pub fn with_sine_scale<T>(f: impl FnOnce() -> T) -> T {
    let old: Vec<(u32, u32)> = LATE_CONSTANTS.iter().filter(|c| c.0 != 0).map(|&(at, _)| (at, rd(at))).collect();
    for &(at, v) in LATE_CONSTANTS.iter().filter(|c| c.0 != 0) {
        if rd(at) == 0 {
            unsafe { mem::write_u32(at, v) };
        }
    }
    let r = f();
    for (at, v) in old {
        unsafe { mem::write_u32(at, v) };
    }
    r
}
fn check_sin(c: &mut dyn Cpu) -> Result<usize, String> {
    with_sine_scale(|| check_unary(c, SIN.at, sin))
}
fn check_cos(c: &mut dyn Cpu) -> Result<usize, String> {
    with_sine_scale(|| check_unary(c, COS.at, cos))
}
fn check_tan(c: &mut dyn Cpu) -> Result<usize, String> {
    with_sine_scale(|| check_unary(c, TAN.at, tan))
}
fn check_sqrt(c: &mut dyn Cpu) -> Result<usize, String> {
    check_unary(c, SQRT.at, sqrt)
}
fn check_sin_cos(c: &mut dyn Cpu) -> Result<usize, String> {
    with_sine_scale(|| check_sin_cos_(c))
}
fn check_sin_cos_(c: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x0BAD_5EED_1234_4321);
    let mut r = Ok(N);
    for i in 0..N {
        let x = if i % 2 == 0 { fl.bits() } else { fl.near(0x7F) };
        unsafe { mem::write_u32(page, x) };
        hook::call_fast(c, SIN_COS.at, page, page + 4, &[page + 8]);
        let theirs = (rd(page + 4), rd(page + 8));
        let ours = (sin(x), cos(x));
        if theirs != ours {
            r = Err(format!("{x:#010x}: the original {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    mem::unmap(page);
    r
}
fn check_isqrt(c: &mut dyn Cpu) -> Result<usize, String> {
    let mut fl = Floats(0x5151_7777_0000_1111);
    for i in 0..N {
        let v = if i % 2 == 0 { fl.bits() } else { fl.bits() >> (fl.bits() % 32) };
        let theirs = hook::call_fast(c, ISQRT.at, 0, v, &[]);
        if theirs != isqrt(v) {
            return Err(format!("{v:#x}: the original {theirs:#x}, ours {:#x}", isqrt(v)));
        }
    }
    Ok(N)
}
fn check_to_int_saturated(c: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x7777_1357_2468_0000);
    let mut r = Ok(N);
    for i in 0..N {
        let f = if i % 2 == 0 { fl.bits() } else { fl.near(0x9A) };
        unsafe { mem::write_u32(page, f) };
        let theirs = hook::call_fast(c, TO_INT_SATURATED.at, page, 0, &[]);
        if theirs != to_int_saturated(f) {
            r = Err(format!("{f:#010x}: the original {theirs:#x}, ours {:#x}", to_int_saturated(f)));
            break;
        }
    }
    mem::unmap(page);
    r
}

pub const TO_INT_SATURATED: Replacement = Replacement { eax: false,
    name: "SoftFloat_ToIntSaturated",
    at: 0x6F6E_EC70,
    // push esi; mov esi, [ecx]; mov edx, esi; shr edx, 0x17
    starts: &[0x56, 0x8B, 0x31, 0x8B, 0xD6, 0xC1, 0xEA, 0x17],
    pop: 0,
    handler: to_int_saturated_h,
    check: Some(check_to_int_saturated),
};

pub const ISQRT: Replacement = Replacement { eax: false,
    name: "SoftFloat_Isqrt",
    at: 0x6F6E_ED10,
    // push esi; xor ecx, ecx; push edi; xor eax, eax
    starts: &[0x56, 0x33, 0xC9, 0x57, 0x33, 0xC0],
    pop: 0,
    handler: isqrt_h,
    check: Some(check_isqrt),
};

pub const SQRT: Replacement = Replacement { eax: false,
    name: "SoftFloat_Sqrt",
    at: 0x6F6E_F750,
    // mov eax, [edx]; sub esp, 0xc; push edi; mov edi, ecx
    starts: &[0x8B, 0x02, 0x83, 0xEC, 0x0C, 0x57, 0x8B, 0xF9],
    pop: 0,
    handler: sqrt_h,
    check: Some(check_sqrt),
};

pub const SIN: Replacement = Replacement { eax: false,
    name: "SoftFloat_Sin",
    at: 0x6F6E_F820,
    // push ecx; push ebx; push esi; push edi; mov esi, ecx; push SINE_SCALE
    starts: &[0x51, 0x53, 0x56, 0x57, 0x8B, 0xF1, 0x68, 0x10, 0xA9, 0xAD, 0x6F],
    pop: 0,
    handler: sin_h,
    check: Some(check_sin),
};

pub const COS: Replacement = Replacement { eax: false,
    name: "SoftFloat_Cos",
    at: 0x6F6E_F8D0,
    starts: &[0x51, 0x53, 0x56, 0x57, 0x8B, 0xF1, 0x68, 0x10, 0xA9, 0xAD, 0x6F],
    pop: 0,
    handler: cos_h,
    check: Some(check_cos),
};

pub const SIN_COS: Replacement = Replacement { eax: false,
    name: "SoftFloat_SinCos",
    at: 0x6F6E_F990,
    // sub esp, 0xc; push ebx; push ebp; push esi; push edi; mov [esp+0x14], edx
    starts: &[0x83, 0xEC, 0x0C, 0x53, 0x55, 0x56, 0x57, 0x89, 0x54, 0x24, 0x14],
    pop: 4,
    handler: sin_cos_h,
    check: Some(check_sin_cos),
};

pub const TAN: Replacement = Replacement { eax: false,
    name: "SoftFloat_Tan",
    at: 0x6F6F_0140,
    // sub esp, 8; push esi; mov esi, ecx; mov eax, edx
    starts: &[0x83, 0xEC, 0x08, 0x56, 0x8B, 0xF1, 0x8B, 0xC2],
    pop: 0,
    handler: tan_h,
    check: Some(check_tan),
};
