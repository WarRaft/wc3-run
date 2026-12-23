//! SSE and SSE2: the instructions of the modules that are told they have
//! them ([`sees_sse2`]: a mod's DLL built by a newer MSVC). Game.dll,
//! Storm.dll and what else comes with the game are told of none and never
//! get here.
//!
//! The arithmetic is done in integers ([`round`] the one place a result is
//! rounded): MXCSR's rounding, flush-to-zero, denormals-are-zeros and its
//! sticky flags as the processor's, whatever the host is (a game's players
//! may be on x86-64 and arm64). Where the host's own operation surely
//! gives the same (rounding to nearest, the inexact flag set already, the
//! operands and the result normal numbers) it's done by the host
//! ([`plain`]): the compiled code's condition too (`jit.rs`).
//!
//! Not as the processor: an exception MXCSR doesn't mask isn't raised
//! (only its flag set); `movaps` and the like don't fault on an address
//! that isn't a multiple of 16; `rcpps` and `rsqrtps` (each maker's
//! processor its own approximation) are the exact value rounded, within
//! what the manual allows. SSE3 and later, AVX: not known, and CPUID
//! doesn't say they are.

use super::exec::{AF, CF, OF, PF, SF, ZF};
use super::State;
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use std::cmp::Ordering;
use std::sync::RwLock;

/// MXCSR: its flags (invalid, denormal, divide by zero, overflow,
/// underflow, precision: sticky), denormals are zeros, the rounding (as
/// the x87's), flush to zero.
pub const IE: u32 = 0x1;
pub const DE: u32 = 0x2;
pub const ZE: u32 = 0x4;
pub const OE: u32 = 0x8;
pub const UE: u32 = 0x10;
pub const PE: u32 = 0x20;
pub const DAZ: u32 = 0x40;
pub const RC: u32 = 0x6000;
pub const FZ: u32 = 0x8000;
/// What a thread starts with: every exception masked, to nearest.
pub const MXCSR: u32 = 0x1F80;

/// The modules told of SSE2: where each is and its length.
static SEEING: RwLock<Vec<(u32, u32)>> = RwLock::new(Vec::new());

/// CPUID run by code in `at..at + len` (a module's image) says SSE and
/// SSE2 from here on. To be called before the module's first code runs
/// (its C runtime asks once, at its start). Nothing is so by default: the
/// game has paths of its own behind CPUID, and must go on as it did.
pub fn sees_sse2(at: u32, len: u32) {
    let mut v = SEEING.write().unwrap();
    v.retain(|&(a, _)| a != at);
    v.push((at, len));
}

/// The module at `at` is gone: another there isn't told of SSE2.
pub fn forget_sse2(at: u32) {
    SEEING.write().unwrap().retain(|&(a, _)| a != at);
}

/// Whether the code at `eip` is told of SSE2.
pub fn seen_from(eip: u32) -> bool {
    SEEING.read().unwrap().iter().any(|&(a, n)| eip.wrapping_sub(a) < n)
}

// The arithmetic.

/// A floating-point format: its fraction's and exponent's bits. A value
/// is its bits in a `u64`.
#[derive(Clone, Copy, PartialEq)]
struct Format {
    frac: u32,
    exp: u32,
}

const SINGLE: Format = Format { frac: 23, exp: 8 };
const DOUBLE: Format = Format { frac: 52, exp: 11 };

impl Format {
    fn sign(self) -> u64 {
        1 << (self.frac + self.exp)
    }
    fn bias(self) -> i32 {
        (1 << (self.exp - 1)) - 1
    }
    fn inf(self) -> u64 {
        ((1 << self.exp) - 1) << self.frac
    }
    fn quiet(self) -> u64 {
        1 << (self.frac - 1)
    }
    /// The NaN an invalid operation gives.
    fn indefinite(self) -> u64 {
        self.sign() | self.inf() | self.quiet()
    }
    fn abs(self, v: u64) -> u64 {
        v & (self.sign() - 1)
    }
    fn is_nan(self, v: u64) -> bool {
        self.abs(v) > self.inf()
    }
    fn is_signaling(self, v: u64) -> bool {
        self.is_nan(v) && v & self.quiet() == 0
    }
    fn is_denormal(self, v: u64) -> bool {
        self.abs(v) != 0 && self.abs(v) < 1 << self.frac
    }
    /// A denormal made zero if MXCSR says so.
    fn daz(self, v: u64, csr: u32) -> u64 {
        if csr & DAZ != 0 && self.is_denormal(v) { v & self.sign() } else { v }
    }
    /// A finite value but zero as `m * 2^e`, `m`'s top bit at `frac`.
    fn parts(self, v: u64) -> (i32, u64) {
        let (e, m) = ((self.abs(v) >> self.frac) as i32, v & ((1 << self.frac) - 1));
        let least = 1 - self.bias() - self.frac as i32;
        if e == 0 {
            let up = m.leading_zeros() - (63 - self.frac);
            (least - up as i32, m << up)
        } else {
            (least + e - 1, m | 1 << self.frac)
        }
    }
    /// A compare of two values (none: a NaN's), denormals as they are.
    fn order(self, a: u64, b: u64) -> Option<Ordering> {
        if self == SINGLE { f32::from_bits(a as u32).partial_cmp(&f32::from_bits(b as u32)) } else { f64::from_bits(a).partial_cmp(&f64::from_bits(b)) }
    }
}

/// `m` without its low `shift` bits, rounded as MXCSR says (`more`:
/// something is left below `m`); whether anything was lost.
fn dropped(m: u128, shift: i32, more: bool, neg: bool, csr: u32) -> (u128, bool) {
    if shift <= 0 {
        debug_assert!(!more);
        return (m << -shift, false);
    }
    let (q, rest) = if shift > 128 {
        (0, Ordering::Less)
    } else {
        let half = 1u128 << (shift - 1);
        let low = m & (half | (half - 1));
        let rest = if low == 0 && !more { return (m >> shift, false) } else { low.cmp(&half) };
        (m.checked_shr(shift as u32).unwrap_or(0), if rest.is_eq() && more { Ordering::Greater } else { rest })
    };
    let up = match (csr & RC) >> 13 {
        0 => rest.is_gt() || rest.is_eq() && q & 1 != 0,
        1 => neg,
        2 => !neg,
        _ => false,
    };
    (q + up as u128, true)
}

/// `m * 2^e` (`m` not 0; `more`: and something less than its last bit) in
/// the format: rounded, its flags set.
fn round(f: Format, neg: bool, e: i32, m: u128, more: bool, csr: &mut u32) -> u64 {
    let sign = if neg { f.sign() } else { 0 };
    let bits = 128 - m.leading_zeros() as i32;
    let mut top = e + bits - 1;
    let (mut q, inexact) = dropped(m, bits - 1 - f.frac as i32, more, neg, *csr);
    if q >> (f.frac + 1) != 0 {
        q >>= 1;
        top += 1;
    }
    let least = 1 - f.bias();
    // Tiny: said of the value rounded as if its exponent had no end.
    if top < least {
        if *csr & FZ != 0 {
            *csr |= UE | PE;
            return sign;
        }
        let (q, inexact) = dropped(m, least - f.frac as i32 - e, more, neg, *csr);
        if inexact {
            *csr |= UE | PE;
        }
        return sign | q as u64;
    }
    if top > f.bias() {
        *csr |= OE | PE;
        let to_inf = match (*csr & RC) >> 13 {
            0 => true,
            1 => neg,
            2 => !neg,
            _ => false,
        };
        return sign | if to_inf { f.inf() } else { f.inf() - 1 };
    }
    if inexact {
        *csr |= PE;
    }
    sign | ((top + f.bias()) as u64) << f.frac | q as u64 & ((1 << f.frac) - 1)
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    /// Of the second operand alone.
    Sqrt,
}

impl Op {
    pub fn from(n: u32) -> Op {
        [Op::Add, Op::Sub, Op::Mul, Op::Div, Op::Sqrt][n as usize]
    }
}

/// The operation by the host where that's surely the same, flags too:
/// rounding to nearest with the inexact flag set already (whether this one
/// is needn't be known), the operands no denormals, the result a normal
/// number past the least one (or a zero that's exact).
fn plain(op: Op, f: Format, a: u64, b: u64, csr: u32) -> Option<u64> {
    if csr & (RC | FZ | DAZ | PE) != PE || f.is_denormal(b) || op != Op::Sqrt && f.is_denormal(a) {
        return None;
    }
    macro_rules! host {
        ($t:ty, $b:ty) => {{
            let (x, y) = (<$t>::from_bits(a as $b), <$t>::from_bits(b as $b));
            (match op {
                Op::Add => x + y,
                Op::Sub => x - y,
                Op::Mul => x * y,
                Op::Div => x / y,
                Op::Sqrt => y.sqrt(),
            })
            .to_bits() as u64
        }};
    }
    let r = if f == SINGLE { host!(f32, u32) } else { host!(f64, u64) };
    let abs = f.abs(r);
    let exact_zero = abs == 0
        && match op {
            Op::Add | Op::Sub => true,
            Op::Mul => f.abs(a) == 0 || f.abs(b) == 0,
            Op::Div => f.abs(a) == 0,
            Op::Sqrt => f.abs(b) == 0,
        };
    (abs > 1 << f.frac && abs < f.inf() || exact_zero).then_some(r)
}

/// `a op b`, MXCSR's flags set.
fn arith(op: Op, f: Format, a: u64, b: u64, csr: &mut u32) -> u64 {
    if let Some(r) = plain(op, f, a, b, *csr) {
        return r;
    }
    let (a, b) = (f.daz(a, *csr), f.daz(b, *csr));
    // One operand's: both the same.
    let a = if op == Op::Sqrt { b } else { a };
    if f.is_nan(a) || f.is_nan(b) {
        if f.is_signaling(a) || f.is_signaling(b) {
            *csr |= IE;
        }
        return f.quiet() | if f.is_nan(a) { a } else { b };
    }
    let b = if op == Op::Sub { b ^ f.sign() } else { b };
    let (na, nb) = (a & f.sign() != 0, b & f.sign() != 0);
    let (za, zb) = (f.abs(a) == 0, f.abs(b) == 0);
    let (ia, ib) = (f.abs(a) == f.inf(), f.abs(b) == f.inf());
    let invalid = match op {
        Op::Add | Op::Sub => ia && ib && na != nb,
        Op::Mul => ia && zb || za && ib,
        Op::Div => ia && ib || za && zb,
        Op::Sqrt => nb && !zb,
    };
    if invalid {
        *csr |= IE;
        return f.indefinite();
    }
    let sign = if na != nb { f.sign() } else { 0 };
    if op == Op::Div && zb && !ia {
        *csr |= ZE;
        return sign | f.inf();
    }
    if f.is_denormal(a) || f.is_denormal(b) {
        *csr |= DE;
    }
    match op {
        Op::Add | Op::Sub => {
            if ia {
                return a;
            }
            if ib {
                return b;
            }
            let down = *csr & RC == 0x2000;
            if za && zb {
                return if na == nb { a } else if down { f.sign() } else { 0 };
            }
            // One zero: the other, but a denormal is still tiny (flushed).
            let one = if za { Some((nb, f.parts(b))) } else if zb { Some((na, f.parts(a))) } else { None };
            if let Some((n, (e, m))) = one {
                return round(f, n, e, m as u128, false, csr);
            }
            let (pa, pb) = (f.parts(a), f.parts(b));
            let ((nx, (ex, mx)), (ny, (ey, my))) = if (pa.0, pa.1) >= (pb.0, pb.1) { ((na, pa), (nb, pb)) } else { ((nb, pb), (na, pa)) };
            // The bigger one moved up to the smaller one's last bit; too
            // far apart, the smaller one only says which side it's on.
            let gap = (ex - ey) as u32;
            let (big, small, e) = if gap <= 66 { ((mx as u128) << gap, my as u128, ey) } else { ((mx as u128) << 66, 1, ex - 66) };
            let m = if nx == ny { big + small } else { big - small };
            if m == 0 {
                return if down { f.sign() } else { 0 };
            }
            round(f, nx, e, m, false, csr)
        }
        Op::Mul => {
            if ia || ib {
                return sign | f.inf();
            }
            if za || zb {
                return sign;
            }
            let ((ea, ma), (eb, mb)) = (f.parts(a), f.parts(b));
            round(f, na != nb, ea + eb, ma as u128 * mb as u128, false, csr)
        }
        Op::Div => {
            if ia {
                return sign | f.inf();
            }
            if za || ib {
                return sign;
            }
            let ((ea, ma), (eb, mb)) = (f.parts(a), f.parts(b));
            let n = (ma as u128) << 74;
            round(f, na != nb, ea - 74 - eb, n / mb as u128, n % mb as u128 != 0, csr)
        }
        Op::Sqrt => {
            if zb || ib {
                return b;
            }
            let (e, m) = f.parts(b);
            // An even exponent, over 100 bits: a root of over 50 past them.
            let up = 72 + (e & 1);
            let m = (m as u128) << up;
            let r = m.isqrt();
            round(f, false, (e - up) / 2, r, r * r != m, csr)
        }
    }
}

/// `minps`' and `maxps`': the second operand where either is a NaN or
/// both are zeros.
fn least(f: Format, max: bool, a: u64, b: u64, csr: &mut u32) -> u64 {
    let (a, b) = (f.daz(a, *csr), f.daz(b, *csr));
    let Some(o) = f.order(a, b) else {
        *csr |= IE;
        return b;
    };
    if f.is_denormal(a) || f.is_denormal(b) {
        *csr |= DE;
    }
    if if max { o.is_gt() } else { o.is_lt() } { a } else { b }
}

/// A compare, its flags set (`quiet`: only a signaling NaN is invalid).
fn compare(f: Format, quiet: bool, a: u64, b: u64, csr: &mut u32) -> Option<Ordering> {
    let (a, b) = (f.daz(a, *csr), f.daz(b, *csr));
    let o = f.order(a, b);
    if o.is_none() {
        if !quiet || f.is_signaling(a) || f.is_signaling(b) {
            *csr |= IE;
        }
    } else if f.is_denormal(a) || f.is_denormal(b) {
        *csr |= DE;
    }
    o
}

/// `cmpps`' predicate `p`: all ones where it holds.
fn holds(f: Format, p: u8, a: u64, b: u64, csr: &mut u32) -> u64 {
    let o = compare(f, matches!(p & 3, 0 | 3), a, b, csr);
    let r = match p & 3 {
        0 => o == Some(Ordering::Equal),
        1 => o == Some(Ordering::Less),
        2 => matches!(o, Some(Ordering::Less | Ordering::Equal)),
        _ => o.is_none(),
    };
    if r != (p & 4 != 0) { u64::MAX } else { 0 }
}

/// `comiss`' and `ucomiss`' (`quiet`) EFLAGS.
fn ordered_flags(f: Format, quiet: bool, a: u64, b: u64, csr: &mut u32) -> u32 {
    match compare(f, quiet, a, b, csr) {
        None => ZF | PF | CF,
        Some(Ordering::Greater) => 0,
        Some(Ordering::Less) => CF,
        Some(Ordering::Equal) => ZF,
    }
}

/// A value in the other format.
fn converted(from: Format, to: Format, v: u64, csr: &mut u32) -> u64 {
    let v = from.daz(v, *csr);
    let neg = v & from.sign() != 0;
    let sign = if neg { to.sign() } else { 0 };
    if from.is_nan(v) {
        if from.is_signaling(v) {
            *csr |= IE;
        }
        let m = v & ((1 << from.frac) - 1);
        let m = if to.frac > from.frac { m << (to.frac - from.frac) } else { m >> (from.frac - to.frac) };
        return sign | to.inf() | to.quiet() | m;
    }
    match from.abs(v) {
        0 => sign,
        a if a == from.inf() => sign | to.inf(),
        _ => {
            if from.is_denormal(v) {
                *csr |= DE;
            }
            let (e, m) = from.parts(v);
            round(to, neg, e, m as u128, false, csr)
        }
    }
}

fn from_int(f: Format, v: u32, csr: &mut u32) -> u64 {
    let v = v as i32;
    if v == 0 { 0 } else { round(f, v < 0, 0, v.unsigned_abs() as u128, false, csr) }
}

/// A value as a signed 32-bit integer (`trunc`: towards zero whatever
/// MXCSR says); one that has none 0x80000000.
fn to_int(f: Format, v: u64, trunc: bool, csr: &mut u32) -> u32 {
    let v = f.daz(v, *csr);
    if f.abs(v) == 0 {
        return 0;
    }
    let neg = v & f.sign() != 0;
    if f.abs(v) < f.inf() {
        let (e, m) = f.parts(v);
        // Past 2^32 whatever it rounds to.
        if e + (f.frac as i32) < 33 {
            let (q, inexact) = dropped(m as u128, -e, false, neg, if trunc { RC } else { *csr });
            if q < 1 << 31 || neg && q == 1 << 31 {
                if inexact {
                    *csr |= PE;
                }
                return if neg { (q as u32).wrapping_neg() } else { q as u32 };
            }
        }
    }
    *csr |= IE;
    0x8000_0000
}

/// `rcpss`' and `rsqrtss`': no flags, a denormal a zero.
fn estimate(root: bool, v: u64) -> u64 {
    let v = SINGLE.daz(v, DAZ);
    let x = f32::from_bits(v as u32) as f64;
    if SINGLE.is_nan(v) {
        return v | SINGLE.quiet();
    }
    if root && x < 0.0 {
        return SINGLE.indefinite();
    }
    let r = (if root { 1.0 / x.sqrt() } else { 1.0 / x }) as f32;
    SINGLE.daz(r.to_bits() as u64, DAZ)
}

// The scalars for compiled code, where it can't do them itself: on the
// state's register `dst` (its low lane) and its MXCSR.

fn format(double: bool) -> Format {
    if double { DOUBLE } else { SINGLE }
}

fn lane(s: &State, i: usize, double: bool) -> u64 {
    if double { s.xmm[i] as u64 } else { s.xmm[i] as u32 as u64 }
}

fn set_lane(s: &mut State, i: usize, double: bool, v: u64) {
    let m = low(if double { 64 } else { 32 });
    s.xmm[i] = s.xmm[i] & !m | v as u128 & m;
}

pub(super) fn arith_with(s: &mut State, op: u32, double: bool, dst: usize, b: u64) {
    let v = arith(Op::from(op), format(double), lane(s, dst, double), b, &mut s.mxcsr);
    set_lane(s, dst, double, v);
}

pub(super) fn compare_with(s: &mut State, double: bool, quiet: bool, a: usize, b: u64) -> u32 {
    ordered_flags(format(double), quiet, lane(s, a, double), b, &mut s.mxcsr)
}

pub(super) fn to_int_with(s: &mut State, double: bool, v: u64) -> u32 {
    to_int(format(double), v, true, &mut s.mxcsr)
}

pub(super) fn convert_with(s: &mut State, to_double: bool, int: bool, dst: usize, v: u64) {
    let v = if int { from_int(format(to_double), v as u32, &mut s.mxcsr) } else { converted(format(!to_double), format(to_double), v, &mut s.mxcsr) };
    set_lane(s, dst, to_double, v);
}

// The registers' lanes.

/// `f` on each `bits`-wide lane of `a` and `b` (`width` bits of them).
fn lanes(a: u128, b: u128, bits: u32, width: u32, mut f: impl FnMut(u64, u64) -> u64) -> u128 {
    let m = low(bits);
    (0..width / bits).fold(0, |r, i| r | (f((a >> (i * bits) & m) as u64, (b >> (i * bits) & m) as u64) as u128 & m) << (i * bits))
}

/// `bits` ones.
fn low(bits: u32) -> u128 {
    if bits == 128 { u128::MAX } else { (1 << bits) - 1 }
}

fn sext(v: u64, bits: u32) -> i64 {
    (v << (64 - bits)) as i64 >> (64 - bits)
}

/// The lanes `at` of `a` (to `half` of them) and then of `b`.
fn picked(a: u128, b: u128, bits: u32, at: &[(bool, u32)]) -> u128 {
    at.iter().enumerate().fold(0, |r, (i, &(second, k))| r | (if second { b } else { a } >> (k * bits) & low(bits)) << (i as u32 * bits))
}

/// Lanes of `a` and `b` by turns: the low halves', or the high ones'.
fn interleaved(a: u128, b: u128, bits: u32, width: u32, high: bool) -> u128 {
    let n = width / bits / 2;
    let from = if high { n } else { 0 };
    (0..n).fold(0, |r, i| r | (a >> ((from + i) * bits) & low(bits) | (b >> ((from + i) * bits) & low(bits)) << bits) << (2 * i * bits))
}

/// Signed lanes of `bits` made half as wide, saturated (to signed or
/// unsigned ones): `a`'s, then `b`'s.
fn packed(a: u128, b: u128, bits: u32, width: u32, signed: bool) -> u128 {
    let half = bits / 2;
    let (least, most) = if signed { (-(1i64 << (half - 1)), (1i64 << (half - 1)) - 1) } else { (0, (1 << half) - 1) };
    let n = width / bits;
    [a, b].into_iter().enumerate().fold(0, |r, (k, v)| {
        (0..n).fold(r, |r, i| {
            let x = sext((v >> (i * bits) & low(bits)) as u64, bits).clamp(least, most) as u128 & low(half);
            r | x << ((k as u32 * n + i) * half)
        })
    })
}

/// The integer instructions of two operands, MMX's (`width` 64) and
/// SSE2's (128) alike; none for one that isn't such.
pub(super) fn integers(m: Mnemonic, a: u128, b: u128, width: u32) -> Option<u128> {
    use Mnemonic as M;
    let each = |bits: u32, f: &dyn Fn(u64, u64) -> u64| lanes(a, b, bits, width, f);
    let ones = |c: bool| if c { u64::MAX } else { 0 };
    let clamp = |v: i64, bits: u32| v.clamp(-(1 << (bits - 1)), (1 << (bits - 1)) - 1) as u64;
    // A shift's count is the operand's low 64 bits.
    let count = (b as u64).min(255) as u32;
    let shift = |bits: u32, f: &dyn Fn(u64) -> u64| lanes(a, 0, bits, width, |x, _| f(x));
    let left = |bits: u32| shift(bits, &|x| if count >= bits { 0 } else { x << count });
    let right = |bits: u32| shift(bits, &|x| if count >= bits { 0 } else { x >> count });
    let signed = |bits: u32| shift(bits, &|x| (sext(x, bits) >> count.min(bits - 1)) as u64);
    Some(match m {
        M::Pand => a & b,
        M::Pandn => !a & b & low(width),
        M::Por => a | b,
        M::Pxor => a ^ b,
        M::Paddb => each(8, &|x, y| x + y),
        M::Paddw => each(16, &|x, y| x + y),
        M::Paddd => each(32, &|x, y| x + y),
        M::Paddq => each(64, &|x, y| x.wrapping_add(y)),
        M::Psubb => each(8, &|x, y| x.wrapping_sub(y)),
        M::Psubw => each(16, &|x, y| x.wrapping_sub(y)),
        M::Psubd => each(32, &|x, y| x.wrapping_sub(y)),
        M::Psubq => each(64, &|x, y| x.wrapping_sub(y)),
        M::Paddsb => each(8, &|x, y| clamp(sext(x, 8) + sext(y, 8), 8)),
        M::Paddsw => each(16, &|x, y| clamp(sext(x, 16) + sext(y, 16), 16)),
        M::Psubsb => each(8, &|x, y| clamp(sext(x, 8) - sext(y, 8), 8)),
        M::Psubsw => each(16, &|x, y| clamp(sext(x, 16) - sext(y, 16), 16)),
        M::Paddusb => each(8, &|x, y| (x + y).min(0xFF)),
        M::Paddusw => each(16, &|x, y| (x + y).min(0xFFFF)),
        M::Psubusb | M::Psubusw => each(if m == M::Psubusb { 8 } else { 16 }, &|x, y| x.saturating_sub(y)),
        M::Pavgb | M::Pavgw => each(if m == M::Pavgb { 8 } else { 16 }, &|x, y| (x + y + 1) >> 1),
        M::Pminub => each(8, &|x, y| x.min(y)),
        M::Pmaxub => each(8, &|x, y| x.max(y)),
        M::Pminsw => each(16, &|x, y| sext(x, 16).min(sext(y, 16)) as u64),
        M::Pmaxsw => each(16, &|x, y| sext(x, 16).max(sext(y, 16)) as u64),
        M::Pcmpeqb | M::Pcmpeqw | M::Pcmpeqd => each(if m == M::Pcmpeqb { 8 } else if m == M::Pcmpeqw { 16 } else { 32 }, &|x, y| ones(x == y)),
        M::Pcmpgtb => each(8, &|x, y| ones(sext(x, 8) > sext(y, 8))),
        M::Pcmpgtw => each(16, &|x, y| ones(sext(x, 16) > sext(y, 16))),
        M::Pcmpgtd => each(32, &|x, y| ones(sext(x, 32) > sext(y, 32))),
        M::Pmullw => each(16, &|x, y| x * y),
        M::Pmulhuw => each(16, &|x, y| x * y >> 16),
        M::Pmulhw => each(16, &|x, y| (sext(x, 16) * sext(y, 16) >> 16) as u64),
        M::Pmuludq => each(64, &|x, y| (x & 0xFFFF_FFFF) * (y & 0xFFFF_FFFF)),
        M::Pmaddwd => each(32, &|x, y| {
            let p = |i: u32| sext(x >> (16 * i) & 0xFFFF, 16) * sext(y >> (16 * i) & 0xFFFF, 16);
            (p(0) + p(1)) as u64
        }),
        M::Psadbw => each(64, &|x, y| (0..8).map(|i| (x >> (8 * i) & 0xFF).abs_diff(y >> (8 * i) & 0xFF)).sum()),
        M::Psllw => left(16),
        M::Pslld => left(32),
        M::Psllq => left(64),
        M::Psrlw => right(16),
        M::Psrld => right(32),
        M::Psrlq => right(64),
        M::Psraw => signed(16),
        M::Psrad => signed(32),
        M::Packsswb => packed(a, b, 16, width, true),
        M::Packssdw => packed(a, b, 32, width, true),
        M::Packuswb => packed(a, b, 16, width, false),
        M::Punpcklbw => interleaved(a, b, 8, width, false),
        M::Punpcklwd => interleaved(a, b, 16, width, false),
        M::Punpckldq => interleaved(a, b, 32, width, false),
        M::Punpckhbw => interleaved(a, b, 8, width, true),
        M::Punpckhwd => interleaved(a, b, 16, width, true),
        M::Punpckhdq => interleaved(a, b, 32, width, true),
        _ => return None,
    })
}

/// The top bit of each `bits`-wide lane.
pub(super) fn signs(v: u128, bits: u32, width: u32) -> u32 {
    (0..width / bits).fold(0, |r, i| r | ((v >> (i * bits + bits - 1)) as u32 & 1) << i)
}

/// Four lanes of `v` from bit `at` on picked by `imm`'s pairs of bits
/// (the others as they are).
pub(super) fn shuffled(v: u128, bits: u32, at: u32, imm: u8) -> u128 {
    let from = v >> at;
    let four = picked(from, 0, bits, &[0, 2, 4, 6].map(|s| (false, imm as u32 >> s & 3)));
    let all = low(4 * bits) << at;
    v & !all | four << at
}

// The instructions.

fn read(a: u32, size: u32) -> u128 {
    let mut b = [0u8; 16];
    // SAFETY: the guest's memory, mapped (else the crash's report).
    unsafe { std::ptr::copy_nonoverlapping(a as usize as *const u8, b.as_mut_ptr(), size as usize) };
    u128::from_le_bytes(b)
}

fn write(a: u32, size: u32, v: u128) {
    super::written(a, size);
    // SAFETY: as `read`'s.
    unsafe { std::ptr::copy_nonoverlapping(v.to_le_bytes().as_ptr(), a as usize as *mut u8, size as usize) };
}

/// Operand `i`: an XMM, MMX or general register, memory (its size's
/// bytes), an immediate; zeros above.
fn get(s: &State, ins: &Instruction, i: u32) -> u128 {
    match ins.op_kind(i) {
        OpKind::Register => {
            let r = ins.op_register(i);
            if r.is_xmm() {
                s.xmm[r.number()]
            } else if r.is_mm() {
                s.fpu.mm[r.number()] as u128
            } else {
                s.r[r.number()] as u128
            }
        }
        OpKind::Memory => read(s.addr(ins), ins.memory_size().size() as u32),
        _ => ins.immediate(i) as u128,
    }
}

/// Operand 0 made `v`: a register whole (an XMM one zeros above), memory
/// its size's bytes.
fn put(s: &mut State, ins: &Instruction, v: u128) {
    match ins.op_kind(0) {
        OpKind::Register => {
            let r = ins.op_register(0);
            if r.is_xmm() {
                s.xmm[r.number()] = v;
            } else if r.is_mm() {
                s.fpu.mm[r.number()] = v as u64;
            } else {
                s.r[r.number()] = v as u32;
            }
        }
        _ => write(s.addr(ins), ins.memory_size().size() as u32, v),
    }
}

pub fn is_sse(ins: &Instruction) -> bool {
    use Mnemonic as M;
    // Those that may have no XMM register, their source memory.
    matches!(ins.mnemonic(), M::Ldmxcsr | M::Stmxcsr | M::Movnti | M::Cvtps2pi | M::Cvttps2pi | M::Cvtpd2pi | M::Cvttpd2pi | M::Cvtss2si | M::Cvttss2si | M::Cvtsd2si | M::Cvttsd2si)
        || (0..ins.op_count()).any(|i| ins.op_kind(i) == OpKind::Register && ins.op_register(i).is_xmm())
}

/// An arithmetic instruction: its operation, its format, whether it's of
/// every lane.
fn operation(m: Mnemonic) -> Option<(Op, Format, bool)> {
    use Mnemonic as M;
    Some(match m {
        M::Addss => (Op::Add, SINGLE, false),
        M::Subss => (Op::Sub, SINGLE, false),
        M::Mulss => (Op::Mul, SINGLE, false),
        M::Divss => (Op::Div, SINGLE, false),
        M::Sqrtss => (Op::Sqrt, SINGLE, false),
        M::Addps => (Op::Add, SINGLE, true),
        M::Subps => (Op::Sub, SINGLE, true),
        M::Mulps => (Op::Mul, SINGLE, true),
        M::Divps => (Op::Div, SINGLE, true),
        M::Sqrtps => (Op::Sqrt, SINGLE, true),
        M::Addsd => (Op::Add, DOUBLE, false),
        M::Subsd => (Op::Sub, DOUBLE, false),
        M::Mulsd => (Op::Mul, DOUBLE, false),
        M::Divsd => (Op::Div, DOUBLE, false),
        M::Sqrtsd => (Op::Sqrt, DOUBLE, false),
        M::Addpd => (Op::Add, DOUBLE, true),
        M::Subpd => (Op::Sub, DOUBLE, true),
        M::Mulpd => (Op::Mul, DOUBLE, true),
        M::Divpd => (Op::Div, DOUBLE, true),
        M::Sqrtpd => (Op::Sqrt, DOUBLE, true),
        _ => return None,
    })
}

/// A scalar arithmetic instruction: its operation and whether it's of
/// doubles (the compiler's).
pub(super) fn scalar(m: Mnemonic) -> Option<(Op, bool)> {
    operation(m).filter(|o| !o.2).map(|(op, f, _)| (op, f == DOUBLE))
}

pub fn exec(s: &mut State, ins: &Instruction) {
    use Mnemonic as M;
    let m = ins.mnemonic();
    // An MMX register read or written: the x87's registers MMX's.
    if (0..ins.op_count()).any(|i| ins.op_kind(i) == OpKind::Register && ins.op_register(i).is_mm()) {
        s.fpu.mmx();
    }
    let memory = |i: u32| ins.op_kind(i) == OpKind::Memory;
    let mut csr = s.mxcsr;
    // The low lane of `a` made `v`, the rest kept.
    let merged = |a: u128, v: u64, bits: u32| a & !low(bits) | v as u128 & low(bits);
    match m {
        M::Ldmxcsr => {
            s.mxcsr = get(s, ins, 0) as u32 & 0xFFFF;
            return;
        }
        M::Stmxcsr => return put(s, ins, csr as u128),
        M::Movaps | M::Movups | M::Movapd | M::Movupd | M::Movdqa | M::Movdqu | M::Movntps | M::Movntpd | M::Movntdq | M::Movnti | M::Movd | M::Movdq2q | M::Movq2dq => {
            let v = get(s, ins, 1);
            return put(s, ins, v);
        }
        M::Movq => {
            let v = get(s, ins, 1) & low(64);
            return put(s, ins, v);
        }
        // From memory zeros above, from a register the rest kept.
        M::Movss | M::Movsd => {
            let bits = if m == M::Movss { 32 } else { 64 };
            let b = get(s, ins, 1);
            let v = if memory(0) || memory(1) { b } else { merged(get(s, ins, 0), b as u64, bits) };
            return put(s, ins, v);
        }
        M::Movlps | M::Movlpd => {
            let b = get(s, ins, 1);
            let v = if memory(0) { b } else { merged(get(s, ins, 0), b as u64, 64) };
            return put(s, ins, v);
        }
        M::Movhps | M::Movhpd => {
            let b = get(s, ins, 1);
            let v = if memory(0) { b >> 64 } else { get(s, ins, 0) & low(64) | b << 64 };
            return put(s, ins, v);
        }
        M::Maskmovdqu => {
            let (v, mask) = (get(s, ins, 1), get(s, ins, 2));
            let at = s.r[super::EDI].wrapping_add(if ins.memory_segment() == Register::FS { s.fs } else { 0 });
            for i in (0..16).filter(|i| mask >> (8 * i + 7) & 1 != 0) {
                write(at.wrapping_add(i), 1, v >> (8 * i));
            }
            return;
        }
        _ => {}
    }
    let a = get(s, ins, 0);
    let b = get(s, ins, 1);
    let imm = if ins.op_count() == 3 { ins.immediate8() } else { 0 };
    let (sa, sb) = (a as u32 as u64, b as u32 as u64);
    let (da, db) = (a as u64, b as u64);
    let int = |r: u32| r as u128;
    let v = if let Some((op, f, all)) = operation(m) {
        let bits = 1 + f.frac + f.exp;
        if all { lanes(a, b, bits, 128, |x, y| arith(op, f, x, y, &mut csr)) } else { merged(a, arith(op, f, (a & low(bits)) as u64, (b & low(bits)) as u64, &mut csr), bits) }
    } else {
        match m {
            M::Andps | M::Andpd => a & b,
            M::Andnps | M::Andnpd => !a & b,
            M::Orps | M::Orpd => a | b,
            M::Xorps | M::Xorpd => a ^ b,
            M::Minss | M::Maxss => merged(a, least(SINGLE, m == M::Maxss, sa, sb, &mut csr), 32),
            M::Minsd | M::Maxsd => merged(a, least(DOUBLE, m == M::Maxsd, da, db, &mut csr), 64),
            M::Minps | M::Maxps => lanes(a, b, 32, 128, |x, y| least(SINGLE, m == M::Maxps, x, y, &mut csr)),
            M::Minpd | M::Maxpd => lanes(a, b, 64, 128, |x, y| least(DOUBLE, m == M::Maxpd, x, y, &mut csr)),
            M::Cmpss => merged(a, holds(SINGLE, imm, sa, sb, &mut csr), 32),
            M::Cmpsd => merged(a, holds(DOUBLE, imm, da, db, &mut csr), 64),
            M::Cmpps => lanes(a, b, 32, 128, |x, y| holds(SINGLE, imm, x, y, &mut csr)),
            M::Cmppd => lanes(a, b, 64, 128, |x, y| holds(DOUBLE, imm, x, y, &mut csr)),
            M::Comiss | M::Ucomiss | M::Comisd | M::Ucomisd => {
                let quiet = matches!(m, M::Ucomiss | M::Ucomisd);
                let f = if matches!(m, M::Comiss | M::Ucomiss) { ordered_flags(SINGLE, quiet, sa, sb, &mut csr) } else { ordered_flags(DOUBLE, quiet, da, db, &mut csr) };
                s.flags = s.flags & !(CF | PF | AF | ZF | SF | OF) | f;
                s.mxcsr = csr;
                return;
            }
            M::Rcpss | M::Rsqrtss => merged(a, estimate(m == M::Rsqrtss, sb), 32),
            M::Rcpps | M::Rsqrtps => lanes(b, 0, 32, 128, |x, _| estimate(m == M::Rsqrtps, x)),
            // The conversions.
            M::Cvtss2sd => merged(a, converted(SINGLE, DOUBLE, sb, &mut csr), 64),
            M::Cvtsd2ss => merged(a, converted(DOUBLE, SINGLE, db, &mut csr), 32),
            M::Cvtps2pd => lanes(interleaved(b, 0, 32, 128, false), 0, 64, 128, |x, _| converted(SINGLE, DOUBLE, x, &mut csr)),
            M::Cvtpd2ps => halves(b, |x| converted(DOUBLE, SINGLE, x, &mut csr) as u32),
            M::Cvtsi2ss => merged(a, from_int(SINGLE, b as u32, &mut csr), 32),
            M::Cvtsi2sd => merged(a, from_int(DOUBLE, b as u32, &mut csr), 64),
            M::Cvtdq2ps => lanes(b, 0, 32, 128, |x, _| from_int(SINGLE, x as u32, &mut csr)),
            M::Cvtdq2pd | M::Cvtpi2pd => lanes(interleaved(b, 0, 32, 128, false), 0, 64, 128, |x, _| from_int(DOUBLE, x as u32, &mut csr)),
            M::Cvtpi2ps => a & !low(64) | lanes(b, 0, 32, 64, |x, _| from_int(SINGLE, x as u32, &mut csr)),
            M::Cvtss2si | M::Cvttss2si => int(to_int(SINGLE, sb, m == M::Cvttss2si, &mut csr)),
            M::Cvtsd2si | M::Cvttsd2si => int(to_int(DOUBLE, db, m == M::Cvttsd2si, &mut csr)),
            M::Cvtps2dq | M::Cvttps2dq => lanes(b, 0, 32, 128, |x, _| to_int(SINGLE, x, m == M::Cvttps2dq, &mut csr) as u64),
            M::Cvtps2pi | M::Cvttps2pi => lanes(b, 0, 32, 64, |x, _| to_int(SINGLE, x, m == M::Cvttps2pi, &mut csr) as u64),
            M::Cvtpd2dq | M::Cvttpd2dq | M::Cvtpd2pi | M::Cvttpd2pi => halves(b, |x| to_int(DOUBLE, x, matches!(m, M::Cvttpd2dq | M::Cvttpd2pi), &mut csr)),
            // The lanes moved about.
            M::Movlhps => a & low(64) | b << 64,
            M::Movhlps => a & !low(64) | b >> 64,
            M::Unpcklps => interleaved(a, b, 32, 128, false),
            M::Unpckhps => interleaved(a, b, 32, 128, true),
            M::Unpcklpd | M::Punpcklqdq => interleaved(a, b, 64, 128, false),
            M::Unpckhpd | M::Punpckhqdq => interleaved(a, b, 64, 128, true),
            M::Shufps => {
                let k = |s: u32| imm as u32 >> s & 3;
                picked(a, b, 32, &[(false, k(0)), (false, k(2)), (true, k(4)), (true, k(6))])
            }
            M::Shufpd => picked(a, b, 64, &[(false, imm as u32 & 1), (true, imm as u32 >> 1 & 1)]),
            M::Pshufd => shuffled(b, 32, 0, imm),
            M::Pshuflw => shuffled(b, 16, 0, imm),
            M::Pshufhw => shuffled(b, 16, 64, imm),
            M::Pslldq => if b as u32 > 15 { 0 } else { a << (8 * b as u32) },
            M::Psrldq => if b as u32 > 15 { 0 } else { a >> (8 * b as u32) },
            M::Pextrw => b >> (16 * (imm as u32 & 7)) & 0xFFFF,
            M::Pinsrw => {
                let at = 16 * (imm as u32 & 7);
                a & !(0xFFFF << at) | (b & 0xFFFF) << at
            }
            M::Pmovmskb => int(signs(b, 8, 128)),
            M::Movmskps => int(signs(b, 32, 128)),
            M::Movmskpd => int(signs(b, 64, 128)),
            _ => integers(m, a, b, 128).unwrap_or_else(|| panic!("emu: no instruction {m:?} ({ins}) at {:#x}", ins.ip32())),
        }
    };
    s.mxcsr = csr;
    put(s, ins, v);
}

/// `f` of `v`'s two doubles as the two low lanes of 32 bits, zeros above.
fn halves(v: u128, mut f: impl FnMut(u64) -> u32) -> u128 {
    let l = f(v as u64) as u128;
    l | (f((v >> 64) as u64) as u128) << 32
}
