//! The software floats' inverse trigonometry, logarithm, exponent and
//! powers (Atan, Atan2, Asin, Acos, Pow and what's under them): series
//! and tables over the arithmetic in `softfloat`, each step as Game.dll
//! takes it (the order of operands kept: SoftFloat_Add isn't symmetric
//! for zero exponents). Comparisons the original makes on the x87 are
//! made as it makes them: the status word's C0, C2, C3 and the jump.

use super::softfloat::{self as sf, add, div, from_int, mul, rd, reciprocal, sub, to_int, Floats, N};
use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

const ONE: u32 = 0x6FAA_E4F4;
const ZERO: u32 = 0x6FAA_E470;
const MINUS_ONE: u32 = 0x6FAA_E464;
const EPSILON: u32 = 0x6FAA_E47C;
const LN2: u32 = 0x6FAA_E5D8;
const LOG2_SCALE: u32 = 0x6FAA_E5DC;
const MINUS_HALF_PI: u32 = 0x6FAA_E5E4;
const SIXTH_PI: u32 = 0x6FAA_E5F4;
const HALF_PI: u32 = 0x6FAA_E5FC;
const PI: u32 = 0x6FAA_E600;
/// The arc tables (after the quarter sine): by an index of 10 bits, and
/// near 1 by the leading zeros of 1 - |x|.
const ARC_TABLE: u32 = 0x6F97_94D8;
const ARC_EDGE_TABLE: u32 = 0x6F97_A4E0;

fn k(at: u32) -> u32 {
    rd(at)
}

/// `fld b; fld a; fcompp` (a in ST0): the status word's high byte's C0
/// (0x01), C2 (0x04), C3 (0x40).
pub(super) fn fcom(st0: u32, st1: u32) -> u32 {
    let (a, b) = (f32::from_bits(st0), f32::from_bits(st1));
    if a.is_nan() || b.is_nan() {
        0x45
    } else if a < b {
        0x01
    } else if a == b {
        0x40
    } else {
        0
    }
}

/// `jp`: the bits tested even.
pub(super) fn parity_even(v: u32) -> bool {
    v.count_ones().is_multiple_of(2)
}

pub(super) fn negative_nonzero(v: u32) -> bool {
    (v << 1) & ((v as i32 >> 31) as u32) != 0
}

fn double(f: u32) -> u32 {
    if f & 0x7F80_0000 != 0 { f.wrapping_add(0x80_0000) } else { f }
}

/// A float's integer part, as a float (SoftFloat_Trunc).
pub fn trunc(v: u32) -> u32 {
    let e = (v >> 23 & 0xFF) as i32 - 0x7F;
    if e < 0 {
        0
    } else if e >= 23 {
        v
    } else {
        v & ((0x8000_0000u32 as i32) >> (e + 8)) as u32
    }
}

/// b to an integer power by squaring (n >= 0: the game's own loops never
/// end for a negative one; here they stop at -1).
pub fn powi(mut b: u32, n: u32) -> u32 {
    let mut out = 0x3F80_0000;
    let mut n = n as i32;
    while n != 0 && n != -1 {
        if n & 1 != 0 {
            out = mul(out, b);
        }
        b = mul(b, b);
        n >>= 1;
    }
    out
}

pub fn atan(x: u32, alias: bool) -> u32 {
    let mut a = x & 0x7FFF_FFFF;
    let inverted = !parity_even(fcom(k(ONE), a) & 5);
    if inverted {
        a = reciprocal(a);
    }
    let shifted = !parity_even(fcom(k(0x6FAD_A8FC), a) & 5);
    if shifted {
        a = div(add(a, k(0x6FAD_A904)), add(k(ONE), mul(k(0x6FAD_A900), a)));
    }
    let s = mul(a, a);
    let num = mul(a, add(k(0x6FAD_A8F0), mul(k(0x6FAD_A8F4), s)));
    let den = add(k(ONE), mul(k(0x6FAD_A8F8), s));
    let mut r = div(num, den);
    if shifted {
        r = add(r, k(SIXTH_PI));
    }
    if inverted {
        r = sub(k(HALF_PI), r);
    }
    if negative_nonzero(if alias { r } else { x }) {
        r ^= 0x8000_0000;
    }
    r
}

/// atan2(y, x); `alias_y`, `alias_x`: the result's pointer is y's, x's
/// (the original reads them again after writing it).
pub fn atan2(y: u32, x: u32, alias_y: bool, alias_x: bool) -> u32 {
    let mut o = if x & 0x7F80_0000 != 0 { atan(div(y, x) & 0x7FFF_FFFF, false) } else { k(HALF_PI) };
    if negative_nonzero(if alias_x { o } else { x }) {
        o = sub(k(PI), o);
    }
    if negative_nonzero(if alias_y { o } else { y }) {
        o ^= 0x8000_0000;
    }
    o
}

fn arc_table(i: u32) -> u32 {
    rd(ARC_TABLE + 4 * i)
}

/// Asin's and Acos's way for |x| up to 0x3f7e8000: x * 2^30 as an
/// integer (clamped), into the arc table; `negate` for asin.
fn arc_middle(xv: u32, negate: bool, offset: u32) -> u32 {
    let mut n = to_int(xv.wrapping_add(0x0F00_0000));
    let c = n.wrapping_add(0x3FFF_FFFF);
    if c > 0x7FFF_FFFE {
        n = (!((c as i32 >> 31) as u32) & 0x7FFF_FFFE).wrapping_sub(0x3FFF_FFFF);
    }
    if negate {
        n = n.wrapping_neg();
    }
    let step = n << 12 | (n << 12) >> 20;
    let i = (n as i32 >> 20) as u32 & 0x3FF;
    let (d, base) = if (n as i32) >= 0 {
        let e = arc_table(i);
        (e.wrapping_sub(arc_table(i + 1)), e)
    } else {
        let e = arc_table(1024 - i);
        (arc_table(1023 - i).wrapping_sub(e), 0x6487_ED51u32.wrapping_sub(e))
    };
    let hi = ((d as u64 * step as u64) >> 32) as u32;
    let f = from_int(base.wrapping_sub(hi).wrapping_sub(offset));
    if f & 0x7F80_0000 != 0 { f.wrapping_sub(0x0E80_0000) } else { f }
}

/// Near |x| = 1: by the leading zeros of 1 - |x|.
fn arc_edge(a: u32) -> u32 {
    let a = if a > 0x3F80_0000 { !((a as i32 >> 31) as u32) & 0x3F80_0000 } else { a };
    let e = 0x3F80_0000 - a;
    let z = e.leading_zeros();
    let m = if z < 32 { (!e) << z } else { 0 };
    let i = (8 * z).wrapping_sub(0x78) | m >> 28;
    let t0 = rd(ARC_EDGE_TABLE + 4 * i);
    let d = t0.wrapping_sub(rd(ARC_EDGE_TABLE + 4 * i + 4));
    let hi = ((d as u64 * (m << 4) as u64) >> 32) as u32;
    let f = from_int(t0.wrapping_sub(hi));
    if f & 0x7F80_0000 != 0 { f.wrapping_sub(0x1100_0000) } else { f }
}

pub fn acos(x: u32, alias: bool) -> u32 {
    let a = x & 0x7FFF_FFFF;
    if a <= 0x3F7E_8000 {
        return arc_middle(if alias { a } else { x }, false, 0);
    }
    let f = arc_edge(a);
    if (if alias { f } else { x }) & 0x8000_0000 != 0 { sub(k(PI), f) } else { f }
}

pub fn asin(x: u32, alias: bool) -> u32 {
    let a = x & 0x7FFF_FFFF;
    if a <= 0x3F7E_8000 {
        return arc_middle(if alias { a } else { x }, true, 0x3243_F6A8);
    }
    let f = arc_edge(a);
    if (if alias { f } else { x }) & 0x8000_0000 != 0 { add(k(MINUS_HALF_PI), f) } else { sub(k(HALF_PI), f) }
}

/// ln near 1: t = (u - 1) / (u + 1), 2t (1 + c t^2) / (1 + d t^2).
fn log_series(u: u32) -> u32 {
    let t = div(add(u, k(MINUS_ONE)), add(u, k(ONE)));
    let s = mul(t, t);
    let p = double(mul(t, add(k(ONE), mul(k(0x6FAD_A8D4), s))));
    div(p, add(k(ONE), mul(k(0x6FAD_A8D8), s)))
}

/// ln of a mantissa in [1, 2): moved nearer 1 by one of two factors first.
fn log_mantissa(m: u32) -> u32 {
    if !parity_even(fcom(k(0x6FAD_A8BC), m) & 0x41) {
        log_series(m)
    } else if !parity_even(fcom(k(0x6FAD_A8C4), m) & 0x41) {
        add(log_series(mul(m, k(0x6FAD_A8C0))), k(0x6FAD_A8CC))
    } else {
        add(log_series(mul(m, k(0x6FAD_A8C8))), k(0x6FAD_A8D0))
    }
}

/// ln x: (the exponent + log2 of the mantissa) * ln 2.
pub fn ln(x: u32) -> u32 {
    let l = log_mantissa(x & 0x7F_FFFF | 0x3F80_0000);
    let e = from_int((x >> 23 & 0xFF).wrapping_sub(0x7F));
    mul(k(LN2), add(e, mul(l, k(LOG2_SCALE))))
}

/// e^x for x >= 0: 4x's integer part as a power of e^(1/4), the rest's
/// quarter by a polynomial.
fn exp_positive(x: u32) -> u32 {
    let v = if x & 0x7F80_0000 != 0 { x.wrapping_add(0x100_0000) } else { x };
    let i = trunc(v);
    let fr = sub(v, i);
    let keep = !((((fr.wrapping_sub(0x180_0000)) ^ fr) as i32 >> 31) as u32);
    let q = fr.wrapping_add(0xFF00_0000) & keep;
    let mut p = mul(k(0x6FAD_A8EC), q);
    for c in [0x6FAD_A8E8, 0x6FAD_A8E4, 0x6FAD_A8E0, ONE] {
        p = mul(add(p, k(c)), q);
    }
    p = add(p, k(ONE));
    mul(p, powi(k(0x6FAD_A8DC), to_int(i)))
}

pub fn exp(x: u32) -> u32 {
    if negative_nonzero(x) { reciprocal(exp_positive(x ^ 0x8000_0000)) } else { exp_positive(x) }
}

/// base^y: an integer y >= 0 by squaring; else e^(y ln base) (0 for a zero
/// exponent's base).
pub fn pow(base: u32, y: u32) -> u32 {
    let t = trunc(y);
    if !parity_even(fcom(y, t) & 0x44) && !negative_nonzero(y) {
        return powi(base, to_int(y));
    }
    if base & 0x7F80_0000 == 0 {
        return 0;
    }
    exp(mul(y, ln(base)))
}

// Replacing them.

fn rp(p: u32) -> u32 {
    rd(p)
}
fn put(c: &Call, v: u32) -> u64 {
    unsafe { mem::write_u32(c.ecx, v) };
    c.ecx as u64
}
fn atan_h(c: &mut Call) -> u64 {
    put(c, atan(rp(c.edx), c.ecx == c.edx))
}
fn atan2_h(c: &mut Call) -> u64 {
    let x = c.arg(0);
    put(c, atan2(rp(c.edx), rp(x), c.ecx == c.edx, c.ecx == x))
}
fn acos_h(c: &mut Call) -> u64 {
    put(c, acos(rp(c.edx), c.ecx == c.edx))
}
fn asin_h(c: &mut Call) -> u64 {
    put(c, asin(rp(c.edx), c.ecx == c.edx))
}
fn pow_h(c: &mut Call) -> u64 {
    put(c, pow(rp(c.edx), rp(c.arg(0))))
}
fn powi_h(c: &mut Call) -> u64 {
    put(c, powi(rp(c.edx), c.arg(0)))
}
fn trunc_h(c: &mut Call) -> u64 {
    put(c, trunc(rp(c.edx)))
}
fn ln_h(c: &mut Call) -> u64 {
    put(c, ln(rp(c.edx)))
}
fn exp_h(c: &mut Call) -> u64 {
    put(c, exp(rp(c.edx)))
}

// Checks.

fn real(fl: &mut Floats, i: usize) -> u32 {
    match i % 6 {
        0 => fl.bits(),
        1 => fl.near(0x7E),
        2 => fl.near(0x7E) & 0x807F_FFFF | 0x3F00_0000 | (fl.bits() & 0x0080_0000),
        3 => sf::from_int((fl.bits() as i32 >> (fl.bits() % 28)) as u32),
        _ => fl.near(0x7F),
    }
}

/// An exponent no larger than `e` (the original's powers loop forever when
/// a count wraps negative: e^x past 2^29, a power's y too large).
fn cap(v: u32, e: u32) -> u32 {
    if (v >> 23 & 0xFF) > e { v & 0x807F_FFFF | e << 23 } else { v }
}

fn check_unary(c: &mut dyn Cpu, at: u32, op: fn(u32) -> u32, e_max: u32) -> Result<usize, String> {
    sf::with_sine_scale(|| {
        let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
        let mut fl = Floats(0xA5A5_5A5A_0F0F_F0F0 ^ at as u64);
        let mut r = Ok(N / 4);
        for i in 0..N / 4 {
            let x = cap(real(&mut fl, i), e_max);
            unsafe {
                mem::write_u32(page, 0xDEAD_BEEF);
                mem::write_u32(page + 4, x);
            }
            hook::call_fast(c, at, page, page + 4, &[]);
            let (theirs, ours) = (rd(page), op(x));
            if theirs != ours {
                r = Err(format!("{x:#010x}: the original {theirs:#010x}, ours {ours:#010x}"));
                break;
            }
        }
        mem::unmap(page);
        r
    })
}

/// A function taking a pointer in place: out == the argument.
fn check_in_place(c: &mut dyn Cpu, at: u32, op: fn(u32, bool) -> u32) -> Result<usize, String> {
    sf::with_sine_scale(|| {
        let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
        let mut fl = Floats(0x1111_2222_3333_4444 ^ at as u64);
        let mut r = Ok(N / 4);
        for i in 0..N / 4 {
            let x = real(&mut fl, i);
            unsafe {
                mem::write_u32(page, 0xDEAD_BEEF);
                mem::write_u32(page + 4, x);
            }
            hook::call_fast(c, at, page, page + 4, &[]);
            let theirs = rd(page);
            unsafe { mem::write_u32(page + 8, x) };
            hook::call_fast(c, at, page + 8, page + 8, &[]);
            let theirs_in_place = rd(page + 8);
            let (ours, ours_in_place) = (op(x, false), op(x, true));
            if theirs != ours || theirs_in_place != ours_in_place {
                r = Err(format!("{x:#010x}: the original {theirs:#010x} (in place {theirs_in_place:#010x}), ours {ours:#010x} ({ours_in_place:#010x})"));
                break;
            }
        }
        mem::unmap(page);
        r
    })
}

fn check_binary(c: &mut dyn Cpu, at: u32, op: fn(u32, u32) -> u32, b_int: bool, b_max: u32) -> Result<usize, String> {
    sf::with_sine_scale(|| {
        let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
        let mut fl = Floats(0x9999_8888_7777_6666 ^ at as u64);
        let mut r = Ok(N / 4);
        for i in 0..N / 4 {
            let a = real(&mut fl, i);
            let b = if b_int {
                fl.bits() % 40
            } else if i % 5 == 0 {
                sf::from_int(fl.bits() % 9)
            } else {
                cap(real(&mut fl, i / 6 + i), b_max)
            };
            unsafe {
                mem::write_u32(page, 0xDEAD_BEEF);
                mem::write_u32(page + 4, a);
                mem::write_u32(page + 8, b);
            }
            let arg = if b_int { b } else { page + 8 };
            hook::call_fast(c, at, page, page + 4, &[arg]);
            let (theirs, ours) = (rd(page), op(a, b));
            if theirs != ours {
                r = Err(format!("{a:#010x}, {b:#010x}: the original {theirs:#010x}, ours {ours:#010x}"));
                break;
            }
        }
        mem::unmap(page);
        r
    })
}

fn check_atan(c: &mut dyn Cpu) -> Result<usize, String> {
    check_in_place(c, ATAN.at, atan)
}
fn check_acos(c: &mut dyn Cpu) -> Result<usize, String> {
    check_in_place(c, ACOS.at, acos)
}
fn check_asin(c: &mut dyn Cpu) -> Result<usize, String> {
    check_in_place(c, ASIN.at, asin)
}
fn check_atan2(c: &mut dyn Cpu) -> Result<usize, String> {
    check_binary(c, ATAN2.at, |y, x| atan2(y, x, false, false), false, 0xFF)
}
fn check_pow(c: &mut dyn Cpu) -> Result<usize, String> {
    check_binary(c, POW.at, pow, false, 0x86)
}
fn check_powi(c: &mut dyn Cpu) -> Result<usize, String> {
    check_binary(c, POWI.at, powi, true, 0xFF)
}
fn check_trunc(c: &mut dyn Cpu) -> Result<usize, String> {
    check_unary(c, TRUNC.at, trunc, 0xFF)
}
fn check_ln(c: &mut dyn Cpu) -> Result<usize, String> {
    check_unary(c, LN.at, ln, 0xFF)
}
fn check_exp(c: &mut dyn Cpu) -> Result<usize, String> {
    check_unary(c, EXP.at, exp, 0x9A)
}

macro_rules! replacement {
    ($konst:ident, $name:literal, $at:literal, $starts:expr, $pop:literal, $handler:ident, $check:ident) => {
        pub const $konst: Replacement =
            Replacement { eax: false, name: $name, at: $at, starts: $starts, pop: $pop, handler: $handler, check: Some($check) };
    };
}

replacement!(TRUNC, "SoftFloat_Trunc", 0x6F6E_F290, &[0x8B, 0x12, 0x8B, 0xC1, 0x8B, 0xCA, 0xC1, 0xE9, 0x17], 0, trunc_h, check_trunc);
replacement!(POWI, "SoftFloat_PowInt", 0x6F6F_00E0, &[0x83, 0xEC, 0x08, 0x8B, 0x02, 0x53, 0x8B, 0x5C, 0x24, 0x10], 4, powi_h, check_powi);
replacement!(LN, "SoftFloat_Ln", 0x6F6F_0060, &[0x83, 0xEC, 0x0C, 0x53, 0x56, 0x57, 0x8B, 0x3A, 0x8B, 0xC7], 0, ln_h, check_ln);
replacement!(EXP, "SoftFloat_Exp", 0x6F6F_07B0, &[0x83, 0xEC, 0x10, 0x56, 0x8B, 0xC2, 0x57, 0x8B, 0xF9], 0, exp_h, check_exp);
replacement!(POW, "SoftFloat_Pow", 0x6F6F_0810, &[0x83, 0xEC, 0x08, 0x53, 0x56, 0x57, 0x8B, 0x7C, 0x24, 0x18, 0x8B, 0xDA], 4, pow_h, check_pow);
replacement!(ATAN, "SoftFloat_Atan", 0x6F6F_0170, &[0x83, 0xEC, 0x1C, 0x53, 0x55, 0x8B, 0xEA, 0x8B, 0x45, 0x00], 0, atan_h, check_atan);
replacement!(ATAN2, "SoftFloat_Atan2", 0x6F6F_02D0, &[0x83, 0xEC, 0x08, 0x53, 0x56, 0x57, 0x8B, 0x7C, 0x24, 0x18, 0xF7, 0x07], 4, atan2_h, check_atan2);
replacement!(ACOS, "SoftFloat_Acos", 0x6F6E_FB00, &[0x51, 0x53, 0x8B, 0xDA, 0x8B, 0x03, 0x56, 0x25, 0xFF, 0xFF, 0xFF, 0x7F], 0, acos_h, check_acos);
replacement!(ASIN, "SoftFloat_Asin", 0x6F6E_FC70, &[0x83, 0xEC, 0x08, 0x53, 0x8B, 0xDA, 0x8B, 0x03, 0x56, 0x25, 0xFF, 0xFF], 0, asin_h, check_asin);

// The natives.

fn gt(a: u32, b: u32) -> bool {
    fcom(a, b) & 0x41 == 0
}
fn near_zero(v: u32) -> bool {
    gt(k(EPSILON), sub(v, k(ZERO)) & 0x7FFF_FFFF)
}

pub fn atan2_native(y: u32, x: u32) -> u32 {
    if near_zero(x) && near_zero(y) {
        return k(ZERO);
    }
    atan2(y, x, false, false)
}

fn arc_native(x: u32, f: fn(u32, bool) -> u32) -> u32 {
    if gt(k(MINUS_ONE), x) || !parity_even(fcom(k(ONE), x) & 5) {
        return k(ZERO);
    }
    f(x, false)
}

pub fn asin_native(x: u32) -> u32 {
    arc_native(x, asin)
}
pub fn acos_native(x: u32) -> u32 {
    arc_native(x, acos)
}

pub fn pow_native(base: u32, y: u32) -> u32 {
    if near_zero(base) {
        if gt(k(ZERO), y) {
            return k(ZERO);
        }
    } else if near_zero(y) {
        return k(ONE);
    }
    pow(base, y)
}

fn a(c: &Call, i: u32) -> u32 {
    rd(c.arg(i))
}
fn atan_n(c: &mut Call) -> u64 {
    atan(a(c, 0), false) as u64
}
fn atan2_n(c: &mut Call) -> u64 {
    atan2_native(a(c, 0), a(c, 1)) as u64
}
fn asin_n(c: &mut Call) -> u64 {
    asin_native(a(c, 0)) as u64
}
fn acos_n(c: &mut Call) -> u64 {
    acos_native(a(c, 0)) as u64
}
fn pow_n(c: &mut Call) -> u64 {
    pow_native(a(c, 0), a(c, 1)) as u64
}

fn check_native(cpu: &mut dyn Cpu, at: u32, two: bool, ours: fn(u32, u32) -> u32, y_max: u32) -> Result<usize, String> {
    sf::with_sine_scale(|| {
        let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
        let mut fl = Floats(0x4242_4242_1717_1717 ^ at as u64);
        let n = 100_000;
        let mut r = Ok(n);
        for i in 0..n {
            let x = if i % 7 == 0 { 0 } else { real(&mut fl, i) };
            let y = if i % 11 == 0 { 0 } else if i % 5 == 0 { sf::from_int(fl.bits() % 7) } else { cap(real(&mut fl, i + 3), y_max) };
            unsafe {
                mem::write_u32(page, x);
                mem::write_u32(page + 4, y);
            }
            let theirs = if two { cpu.call(at, &[page, page + 4]) } else { cpu.call(at, &[page]) };
            let o = ours(x, y);
            if theirs != o {
                r = Err(format!("{x:#010x}, {y:#010x}: the original {theirs:#010x}, ours {o:#010x}"));
                break;
            }
        }
        mem::unmap(page);
        r
    })
}

fn check_atan_n(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, ATAN_N.at, false, |x, _| atan(x, false), 0xFF)
}
fn check_atan2_n(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, ATAN2_N.at, true, atan2_native, 0xFF)
}
fn check_asin_n(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, ASIN_N.at, false, |x, _| asin_native(x), 0xFF)
}
fn check_acos_n(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, ACOS_N.at, false, |x, _| acos_native(x), 0xFF)
}
fn check_pow_n(c: &mut dyn Cpu) -> Result<usize, String> {
    check_native(c, POW_N.at, true, pow_native, 0x86)
}

replacement!(ATAN_N, "Atan", 0x6F3B_2AF0, &[0x51, 0x8B, 0x54, 0x24, 0x08, 0x8D, 0x0C, 0x24, 0xE8, 0x73, 0xD6, 0x33], 0, atan_n, check_atan_n);
replacement!(ATAN2_N, "Atan2", 0x6F3B_2B10, &[0x51, 0x56, 0x57, 0x8B, 0x7C, 0x24, 0x14, 0x68, 0x70, 0xE4, 0xAA, 0x6F], 0, atan2_n, check_atan2_n);
replacement!(ASIN_N, "Asin", 0x6F3B_2A70, &[0x8B, 0x54, 0x24, 0x04, 0xD9, 0x02, 0xD9, 0x05, 0x64, 0xE4, 0xAA, 0x6F], 0, asin_n, check_asin_n);
replacement!(ACOS_N, "Acos", 0x6F3B_2AB0, &[0x8B, 0x54, 0x24, 0x04, 0xD9, 0x02, 0xD9, 0x05, 0x64, 0xE4, 0xAA, 0x6F], 0, acos_n, check_acos_n);
replacement!(POW_N, "Pow", 0x6F3B_2C00, &[0x51, 0x53, 0x8B, 0x5C, 0x24, 0x0C, 0x57, 0x68, 0x70, 0xE4, 0xAA, 0x6F], 0, pow_n, check_pow_n);

/// A few values to read (WC3RUN_SELFTEST): that they're the functions
/// they're named.
pub fn samples() -> String {
    let f = |v: f32| v.to_bits();
    let g = |b: u32| f32::from_bits(b);
    sf::with_sine_scale(|| {
        format!(
            "atan(1) {} atan2(1, -1) {} asin(0.5) {} acos(0.5) {} ln(10) {} exp(1) {} pow(2, 0.5) {} pow(3, 4) {} sin(1) {} sqrt(2) {}",
            g(atan(f(1.0), false)),
            g(atan2(f(1.0), f(-1.0), false, false)),
            g(asin(f(0.5), false)),
            g(acos(f(0.5), false)),
            g(ln(f(10.0))),
            g(exp(f(1.0))),
            g(pow(f(2.0), f(0.5))),
            g(pow(f(3.0), f(4.0))),
            g(sf::sin(f(1.0))),
            g(sf::sqrt(f(2.0))),
        )
    })
}
