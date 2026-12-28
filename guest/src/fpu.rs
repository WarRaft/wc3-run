//! The x87 in software. A register is a double: in the precisions the game
//! may run in (Windows' 53 bits: its Direct3D device is made with
//! D3DCREATE_FPU_PRESERVE; 24 where one sets it) a double holds
//! the x87's register exactly (but for the exponent's range: the x87's is
//! wider). An addition, subtraction, multiplication, division or square
//! root is done in doubles and its error found exactly (`TwoSum`, `fma`):
//! the two give the result rounded as the control word says, its
//! precision and its rounding (to nearest, down, up, to zero), and a
//! store to a float likewise. With 64-bit precision (the control word's
//! 3, which the game doesn't set) the extra bits are lost. An empty
//! register read or a full one pushed to is the stack's fault: the
//! "indefinite" NaN. The transcendental instructions (`fsin` ...) are the
//! host's functions on doubles, not the x87's own bits.


pub const C0: u16 = 0x100;
pub const C1: u16 = 0x200;
pub const C2: u16 = 0x400;
pub const C3: u16 = 0x4000;
/// The invalid operation's and the stack fault's exception bits.
pub const IE: u16 = 0x1;
pub const SF: u16 = 0x40;
/// What an invalid operation gives (masked): the "real indefinite".
pub const INDEFINITE: f64 = f64::from_bits(0xFFF8_0000_0000_0000);

/// A control word as the x87 keeps it: bit 6 set, 13 to 15 clear.
pub fn control(v: u16) -> u16 {
    v & 0x1F7F | 0x40
}

#[derive(Clone)]
pub struct Fpu {
    pub st: [f64; 8],
    pub top: u32,
    /// Bit `i` set: physical register `i` is empty.
    pub empty: u8,
    pub cw: u16,
    /// The status word's condition and exception bits (TOP is `top`).
    pub sw: u16,
    /// The MMX registers (`mmx`).
    pub mm: [u64; 8],
}

/// Where the x87's registers are, for compiled code.
pub const OFF_ST: usize = std::mem::offset_of!(Fpu, st);
pub const OFF_TOP: usize = std::mem::offset_of!(Fpu, top);
pub const OFF_EMPTY: usize = std::mem::offset_of!(Fpu, empty);
pub const OFF_CW: usize = std::mem::offset_of!(Fpu, cw);
pub const OFF_SW: usize = std::mem::offset_of!(Fpu, sw);

impl Default for Fpu {
    /// As `fninit` leaves it.
    fn default() -> Self {
        Self { st: [0.0; 8], top: 0, empty: 0xFF, cw: 0x37F, sw: 0, mm: [0; 8] }
    }
}

impl Fpu {
    /// `fninit` (the MMX registers, the x87's bits, stay).
    pub fn init(&mut self) {
        *self = Self { mm: self.mm, ..Self::default() };
    }

    /// The state as the processor has it: ST(0)..ST(7) `st`, `valid` the
    /// physical registers not empty (bit `i` register `i`, FXSAVE's
    /// abridged tag word).
    pub fn load(&mut self, cw: u16, sw: u16, valid: u8, st: [f64; 8]) {
        self.cw = cw;
        self.sw = sw & !0x3800;
        self.top = (sw >> 11 & 7) as u32;
        self.empty = !valid;
        for (i, v) in st.into_iter().enumerate() {
            let p = self.phys(i as u32);
            self.st[p] = v;
        }
    }

    /// An MMX instruction: TOP 0, every register full.
    pub fn mmx(&mut self) {
        self.top = 0;
        self.empty = 0;
    }

    /// `emms`: every register empty, TOP 0 (as the processor leaves it).
    pub fn free_all(&mut self) {
        self.empty = 0xFF;
        self.top = 0;
    }

    /// Whether ST(i) is empty.
    /// What a check compares of two runs: TOP, the empty bits, the status
    /// and control words, the registers' bits (an empty one's 0).
    pub fn snapshot(&self) -> (u32, u8, u16, u16, [u64; 8]) {
        let st = std::array::from_fn(|p| if self.empty & 1 << p != 0 { 0 } else { self.st[p].to_bits() });
        (self.top, self.empty, self.sw, self.cw, st)
    }

    #[inline]
    pub fn is_empty(&self, i: u32) -> bool {
        self.empty & 1 << self.phys(i) != 0
    }

    pub fn sw(&self) -> u16 {
        self.sw & !0x3800 | (self.top as u16) << 11
    }

    pub fn clear_exceptions(&mut self) {
        self.sw &= !0x80FF;
    }

    #[inline]
    pub fn phys(&self, i: u32) -> usize {
        ((self.top + i) & 7) as usize
    }

    #[inline]
    pub fn st(&self, i: u32) -> f64 {
        self.st[self.phys(i)]
    }

    #[inline]
    pub fn set(&mut self, i: u32, v: f64) {
        let p = self.phys(i);
        self.st[p] = v;
        self.empty &= !(1 << p);
    }

    /// ST(i) as an operand: an empty one underflows the stack (the
    /// indefinite).
    #[inline]
    pub fn get(&mut self, i: u32) -> f64 {
        if self.is_empty(i) {
            self.sw = self.sw & !C1 | IE | SF;
            INDEFINITE
        } else {
            self.st(i)
        }
    }

    /// A push: onto a full register it overflows the stack (the indefinite).
    #[inline]
    pub fn push(&mut self, v: f64) {
        self.top = (self.top + 7) & 7;
        if self.is_empty(0) {
            self.set(0, v);
        } else {
            self.sw |= IE | SF | C1;
            self.set(0, INDEFINITE);
        }
    }

    #[inline]
    pub fn pop(&mut self) -> f64 {
        let v = self.st(0);
        self.empty |= 1 << self.phys(0);
        self.top = (self.top + 1) & 7;
        v
    }

    /// A result as the control word says (its precision and rounding):
    /// `r` the double nearest to it, `e` the rest (the result `r + e`
    /// exactly; only its sign is used).
    fn round(&self, r: f64, e: f64) -> f64 {
        round_bits(r, e, if self.cw >> 8 & 3 == 0 { 29 } else { 0 }, self.cw >> 10 & 3)
    }

    /// `a op b` (or `a`'s square root) as the x87 gives it.
    #[inline]
    pub fn arith(&self, op: Op, a: f64, b: f64) -> f64 {
        // Rounding to nearest, the rest isn't needed: at 53 bits the
        // double is the x87's result; at 24, with operands of 24 bits,
        // the double rounded again is (53 ≥ 2·24 + 2: no double rounding).
        if self.cw >> 10 & 3 == 0 {
            let fits = |v: f64| v.to_bits() & ((1 << 29) - 1) == 0;
            let precision = self.cw >> 8 & 3;
            if precision != 0 || fits(a) && (op == Op::Sqrt || fits(b)) {
                let r = match op {
                    Op::Add => a + b,
                    Op::Sub => a - b,
                    Op::Mul => a * b,
                    Op::Div => a / b,
                    Op::Sqrt => a.sqrt(),
                };
                return if precision == 0 { round_bits(r, 0.0, 29, 0) } else { r };
            }
        }
        let (r, e) = match op {
            Op::Add => two_sum(a, b),
            Op::Sub => two_sum(a, -b),
            // A rest that would be below a double's range is found scaled
            // by 2^600 (exact: only its sign is used).
            Op::Mul => {
                let r = a * b;
                let (a, r2) = if r.abs() < TINY { (a * BIG, r * BIG) } else { (a, r) };
                (r, a.mul_add(b, -r2))
            }
            Op::Div => {
                let r = a / b;
                let (a, r2) = if a.abs() < TINY { (a * BIG, r * BIG) } else { (a, r) };
                // a − r·b exactly: the rest's sign over b's.
                let rest = (-r2).mul_add(b, a);
                (r, if rest == 0.0 || !rest.is_finite() { 0.0 } else { rest * b.signum() })
            }
            Op::Sqrt => {
                let r = a.sqrt();
                let (a, r2) = if a.abs() < TINY { (a * BIG, r * BIG_ROOT) } else { (a, r) };
                (r, (-r2).mul_add(r2, a))
            }
        };
        // An exact zero of opposite signs' sum: −0 rounding down, else +0.
        if r == 0.0 && e == 0.0 && matches!(op, Op::Add | Op::Sub) {
            let b = if op == Op::Sub { -b } else { b };
            if a.is_sign_negative() != b.is_sign_negative() || a != 0.0 {
                return if self.cw >> 10 & 3 == 1 { -0.0 } else { 0.0 };
            }
        }
        self.round(r, if e.is_finite() { e } else { 0.0 })
    }

    /// A store to a float: rounded as the control word's rounding says
    /// (not its precision), to the float's range.
    #[inline]
    pub fn to_f32(&self, v: f64) -> u32 {
        let rc = self.cw >> 10 & 3;
        // To nearest: the host's conversion is the x87's.
        if rc == 0 {
            return (v as f32).to_bits();
        }
        if !v.is_finite() || v == 0.0 {
            return (v as f32).to_bits();
        }
        let a = v.abs();
        let r = if a < f32::MIN_POSITIVE as f64 {
            // Subnormal: a multiple of 2^-149.
            self.rint(v * 2f64.powi(149)) * 2f64.powi(-149)
        } else {
            round_bits(v, 0.0, 29, rc)
        };
        if r.abs() > f32::MAX as f64 {
            // Overflow: infinity, or the largest float rounding toward zero.
            let toward_zero = rc == 3 || (rc == 1 && v > 0.0) || (rc == 2 && v < 0.0);
            let m = if toward_zero { f32::MAX } else { f32::INFINITY };
            return (if v < 0.0 { -m } else { m }).to_bits();
        }
        (r as f32).to_bits()
    }

    /// `v` rounded to an integer as the control word says.
    pub fn rint(&self, v: f64) -> f64 {
        match self.cw >> 10 & 3 {
            0 => v.round_ties_even(),
            1 => v.floor(),
            2 => v.ceil(),
            _ => v.trunc(),
        }
    }

    #[inline]
    // `!(a >= b)`: a NaN too.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn compare(&mut self, a: f64, b: f64) {
        // (No jumps: what's compared is seldom foreseen.)
        let below = !(a >= b) as u16;
        let unordered = (a.is_nan() | b.is_nan()) as u16;
        let same = !((a < b) | (a > b)) as u16;
        let c = below << 8 | unordered << 10 | same << 14;
        self.sw = self.sw & !(C3 | C2 | C1 | C0) | c;
    }
}

/// 2^-900: below it a rest is found scaled by [`BIG`].
const TINY: f64 = f64::from_bits((1023 - 900) << 52);
/// 2^600, and its square root.
const BIG: f64 = f64::from_bits((1023 + 600) << 52);
const BIG_ROOT: f64 = f64::from_bits((1023 + 300) << 52);

#[derive(Clone, Copy, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Sqrt,
}

/// `a + b`: the double nearest and the rest (Knuth's TwoSum).
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let r = a + b;
    if !r.is_finite() {
        return (r, 0.0);
    }
    let bb = r - a;
    (r, (a - (r - bb)) + (b - bb))
}

/// `r + e` (`r` nearest to it, `e` the rest, only its sign used) rounded
/// to 53 − `drop` bits of mantissa, `rc` the control word's rounding.
fn round_bits(r: f64, e: f64, drop: u32, rc: u16) -> f64 {
    if !r.is_finite() || r == 0.0 || (drop == 0 && (rc == 0 || e == 0.0)) {
        return r;
    }
    let neg = r < 0.0;
    let bits = r.abs().to_bits();
    // The rest's sign on the magnitude: above (1), below (−1).
    let s = if e == 0.0 { 0 } else if (e > 0.0) != neg { 1 } else { -1 };
    let step = 1u64 << drop;
    let mut t = bits & !(step - 1);
    let mut low = bits - t;
    if low == 0 && s < 0 {
        // Just below t: the step below and all of it but a little.
        t -= step;
        low = step;
    }
    let inexact = low != 0 || s != 0;
    let half = step / 2;
    let up = match rc {
        0 => low > half || low == half && (s > 0 || s == 0 && t & step != 0),
        1 => neg && inexact,
        2 => !neg && inexact,
        _ => false,
    };
    let v = f64::from_bits(if up { t + step } else { t });
    if neg { -v } else { v }
}

pub fn to_int(f: &Fpu, v: f64, bits: u32, trunc: bool) -> u64 {
    let r = if trunc { v.trunc() } else { f.rint(v) };
    let lim = (1u64 << (bits - 1)) as f64;
    if r.is_nan() || r >= lim || r < -lim {
        1u64 << (bits - 1)
    } else {
        r as i64 as u64
    }
}

/// A packed BCD (`fbld`): 18 digits two a byte, the lowest first, the
/// sign the last byte's top bit. A digit above 9 counts as its value, as
/// the processor takes it.
pub fn from_bcd(b: &[u8]) -> f64 {
    let mut v: u128 = 0;
    for &d in b[..9].iter().rev() {
        v = v * 100 + (d >> 4) as u128 * 10 + (d & 0xF) as u128;
    }
    let v = v as f64;
    if b[9] & 0x80 != 0 { -v } else { v }
}

/// An integral value as a packed BCD (`fbstp`); past 18 digits (or a NaN)
/// the BCD indefinite.
// `!(x < y)`: a NaN too (the x87 stores the indefinite).
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn to_bcd(r: f64) -> [u8; 10] {
    let mut b = [0u8; 10];
    if !(r.abs() < 1e18) {
        b[7] = 0xC0;
        b[8] = 0xFF;
        b[9] = 0xFF;
        return b;
    }
    let mut v = r.abs() as u64;
    for d in &mut b[..9] {
        *d = (v % 10) as u8 | ((v / 10 % 10) as u8) << 4;
        v /= 100;
    }
    b[9] = if r.is_sign_negative() { 0x80 } else { 0 };
    b
}

/// An 80-bit extended real as a double.
pub fn from_ext(b: &[u8]) -> f64 {
    let mant = u64::from_le_bytes(b[..8].try_into().unwrap());
    let se = u16::from_le_bytes([b[8], b[9]]);
    let neg = se & 0x8000 != 0;
    let e = (se & 0x7FFF) as i32;
    let v = if e == 0x7FFF {
        if mant << 1 == 0 {
            f64::INFINITY
        } else {
            // A NaN keeps its payload's top bits (quiet if they're all 0).
            let frac = mant << 1 >> 12;
            return f64::from_bits((neg as u64) << 63 | 0x7FF << 52 | if frac == 0 { 1 << 51 } else { frac });
        }
    } else if mant == 0 {
        0.0
    } else {
        scale(mant as f64, e - 16383 - 63)
    };
    if neg { -v } else { v }
}

/// A double as an 80-bit extended real.
pub fn to_ext(v: f64) -> [u8; 10] {
    let bits = v.to_bits();
    let neg = (bits >> 63) as u16;
    let e = (bits >> 52 & 0x7FF) as i32;
    let frac = bits & ((1 << 52) - 1);
    let (se, mant) = if e == 0x7FF {
        (0x7FFF, 1 << 63 | frac << 11)
    } else if e == 0 && frac == 0 {
        (0, 0)
    } else if e == 0 {
        let lz = frac.leading_zeros() - 11;
        ((1 - 1023 + 16383 - lz as i32) as u16, frac << (11 + lz))
    } else {
        ((e - 1023 + 16383) as u16, 1 << 63 | frac << 11)
    };
    let mut b = [0u8; 10];
    b[..8].copy_from_slice(&mant.to_le_bytes());
    b[8..].copy_from_slice(&(se | neg << 15).to_le_bytes());
    b
}

/// `v · 2^e`, in steps that stay in range.
pub fn scale(mut v: f64, mut e: i32) -> f64 {
    while e > 1000 {
        v *= 2f64.powi(1000);
        e -= 1000;
    }
    while e < -1000 {
        v *= 2f64.powi(-1000);
        e += 1000;
    }
    v * 2f64.powi(e)
}


// The usual operations, the emulator's, the JIT's and the native
// functions' (called with their operands made ready).

/// ST(dst) = ST(dst) op `b` (operation `op`, [`arith_number`]), then a pop.
#[inline]
pub fn arith_with(f: &mut Fpu, op: u32, dst: u32, b: f64, pop: bool) {
    let a = f.get(dst);
    let r = match op {
        0 => f.arith(Op::Add, a, b),
        1 => f.arith(Op::Sub, a, b),
        2 => f.arith(Op::Sub, b, a),
        3 => f.arith(Op::Mul, a, b),
        4 => f.arith(Op::Div, a, b),
        _ => f.arith(Op::Div, b, a),
    };
    f.set(dst, r);
    if pop {
        f.pop();
    }
}

/// `fld st(i)`.
#[inline]
pub fn load_st(f: &mut Fpu, i: u32) {
    let v = f.get(i);
    f.push(v);
}

/// `fst st(i)` (`pop`: `fstp st(i)`).
#[inline]
pub fn store_st(f: &mut Fpu, i: u32, pop: bool) {
    let v = f.get(0);
    f.set(i, v);
    if pop {
        f.pop();
    }
}

/// ST(0) compared with `b`, then `pops` pops.
#[inline]
pub fn compare_with(f: &mut Fpu, b: f64, pops: u32) {
    let a = f.get(0);
    f.compare(a, b);
    for _ in 0..pops {
        f.pop();
    }
}

#[inline]
pub fn exchange(f: &mut Fpu, i: u32) {
    let (a, b) = (f.get(0), f.get(i));
    f.set(0, b);
    f.set(i, a);
}

/// `fchs` (`abs`: `fabs`).
#[inline]
pub fn sign(f: &mut Fpu, abs: bool) {
    let v = f.get(0);
    f.set(0, if abs { v.abs() } else { -v });
}
