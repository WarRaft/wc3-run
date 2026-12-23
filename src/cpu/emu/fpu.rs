//! The x87 in software. A register is a double: in the precisions the game
//! runs in (24 bits, which Direct3D sets, and Windows' 53) a double holds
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

use super::exec::{read, write, CF, OF, PF, ZF};
use super::{State, EAX};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};

pub(super) const C0: u16 = 0x100;
pub(super) const C1: u16 = 0x200;
pub(super) const C2: u16 = 0x400;
pub(super) const C3: u16 = 0x4000;
/// The invalid operation's and the stack fault's exception bits.
const IE: u16 = 0x1;
const SF: u16 = 0x40;
/// What an invalid operation gives (masked): the "real indefinite".
pub const INDEFINITE: f64 = f64::from_bits(0xFFF8_0000_0000_0000);

/// A control word as the x87 keeps it: bit 6 set, 13 to 15 clear.
pub fn control(v: u16) -> u16 {
    v & 0x1F7F | 0x40
}

#[derive(Clone)]
pub struct Fpu {
    st: [f64; 8],
    top: u32,
    /// Bit `i` set: physical register `i` is empty.
    empty: u8,
    pub cw: u16,
    /// The status word's condition and exception bits (TOP is `top`).
    sw: u16,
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

    pub fn is_empty(&self, i: u32) -> bool {
        self.empty & 1 << self.phys(i) != 0
    }

    pub fn sw(&self) -> u16 {
        self.sw & !0x3800 | (self.top as u16) << 11
    }

    pub fn clear_exceptions(&mut self) {
        self.sw &= !0x80FF;
    }

    fn phys(&self, i: u32) -> usize {
        ((self.top + i) & 7) as usize
    }

    pub fn st(&self, i: u32) -> f64 {
        self.st[self.phys(i)]
    }

    fn set(&mut self, i: u32, v: f64) {
        let p = self.phys(i);
        self.st[p] = v;
        self.empty &= !(1 << p);
    }

    /// ST(i) as an operand: an empty one underflows the stack (the
    /// indefinite).
    pub fn get(&mut self, i: u32) -> f64 {
        if self.is_empty(i) {
            self.sw = self.sw & !C1 | IE | SF;
            INDEFINITE
        } else {
            self.st(i)
        }
    }

    /// A push: onto a full register it overflows the stack (the indefinite).
    pub fn push(&mut self, v: f64) {
        self.top = (self.top + 7) & 7;
        if self.is_empty(0) {
            self.set(0, v);
        } else {
            self.sw |= IE | SF | C1;
            self.set(0, INDEFINITE);
        }
    }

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
    fn arith(&self, op: Op, a: f64, b: f64) -> f64 {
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

    fn compare(&mut self, a: f64, b: f64) {
        let c = if a.is_nan() || b.is_nan() {
            C3 | C2 | C0
        } else if a > b {
            0
        } else if a < b {
            C0
        } else {
            C3
        };
        self.sw = self.sw & !(C3 | C2 | C1 | C0) | c;
    }
}

/// 2^-900: below it a rest is found scaled by [`BIG`].
const TINY: f64 = f64::from_bits((1023 - 900) << 52);
/// 2^600, and its square root.
const BIG: f64 = f64::from_bits((1023 + 600) << 52);
const BIG_ROOT: f64 = f64::from_bits((1023 + 300) << 52);

#[derive(Clone, Copy, PartialEq)]
enum Op {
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
fn scale(mut v: f64, mut e: i32) -> f64 {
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

pub fn sti(r: Register) -> u32 {
    r.number() as u32 - Register::ST0.number() as u32
}

/// A memory operand's value as a real (an integer one for `fi...`).
fn mem_value(s: &State, ins: &Instruction, int: bool) -> f64 {
    let a = s.addr(ins);
    let size = ins.memory_size().size();
    if int {
        match size {
            2 => read(a, 2) as u16 as i16 as f64,
            4 => read(a, 4) as i32 as f64,
            _ => (read(a, 4) as u64 | (read(a + 4, 4) as u64) << 32) as i64 as f64,
        }
    } else {
        match size {
            4 => f32::from_bits(read(a, 4)) as f64,
            8 => f64::from_bits(read(a, 4) as u64 | (read(a + 4, 4) as u64) << 32),
            _ => from_ext(unsafe { std::slice::from_raw_parts(a as usize as *const u8, 10) }),
        }
    }
}

fn write_u64(a: u32, v: u64) {
    write(a, 4, v as u32);
    write(a + 4, 4, (v >> 32) as u32);
}

// The usual operations, `exec`'s and the JIT's (called with their
// operands made ready).

/// An arithmetic operation's number: add, sub, subr, mul, div, divr.
pub fn arith_number(m: Mnemonic) -> Option<u32> {
    use Mnemonic as M;
    Some(match m {
        M::Fadd | M::Faddp | M::Fiadd => 0,
        M::Fsub | M::Fsubp | M::Fisub => 1,
        M::Fsubr | M::Fsubrp | M::Fisubr => 2,
        M::Fmul | M::Fmulp | M::Fimul => 3,
        M::Fdiv | M::Fdivp | M::Fidiv => 4,
        M::Fdivr | M::Fdivrp | M::Fidivr => 5,
        _ => return None,
    })
}

/// ST(dst) = ST(dst) op `b` (operation `op`, [`arith_number`]), then a pop.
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
pub fn load_st(f: &mut Fpu, i: u32) {
    let v = f.get(i);
    f.push(v);
}

/// `fst` (`pop`: `fstp`) to a float, a double.
pub fn store_f32(s: &mut State, a: u32, pop: bool) {
    let v = s.fpu.get(0);
    write(a, 4, s.fpu.to_f32(v));
    if pop {
        s.fpu.pop();
    }
}

pub fn store_f64(s: &mut State, a: u32, pop: bool) {
    let v = s.fpu.get(0);
    // A signaling NaN stored quiet (as to a float).
    write_u64(a, if v.is_nan() { v.to_bits() | 1 << 51 } else { v.to_bits() });
    if pop {
        s.fpu.pop();
    }
}

/// `fst st(i)` (`pop`: `fstp st(i)`).
pub fn store_st(f: &mut Fpu, i: u32, pop: bool) {
    let v = f.get(0);
    f.set(i, v);
    if pop {
        f.pop();
    }
}

/// ST(0) compared with `b`, then `pops` pops.
pub fn compare_with(f: &mut Fpu, b: f64, pops: u32) {
    let a = f.get(0);
    f.compare(a, b);
    for _ in 0..pops {
        f.pop();
    }
}

pub fn exchange(f: &mut Fpu, i: u32) {
    let (a, b) = (f.get(0), f.get(i));
    f.set(0, b);
    f.set(i, a);
}

/// `fchs` (`abs`: `fabs`).
pub fn sign(f: &mut Fpu, abs: bool) {
    let v = f.get(0);
    f.set(0, if abs { v.abs() } else { -v });
}

/// The pops of a comparison.
pub fn compare_pops(m: Mnemonic) -> u32 {
    use Mnemonic as M;
    match m {
        M::Fcomp | M::Fucomp | M::Ficomp => 1,
        M::Fcompp | M::Fucompp => 2,
        _ => 0,
    }
}

pub fn exec(s: &mut State, ins: &Instruction) {
    use Mnemonic as M;
    let m = ins.mnemonic();
    let n = ins.op_count();
    let mem = n >= 1 && ins.op_kind(0) == OpKind::Memory;
    match m {
        M::Fld if mem => {
            let v = mem_value(s, ins, false);
            s.fpu.push(v);
        }
        M::Fld => load_st(&mut s.fpu, sti(ins.op_register(0))),
        M::Fild => {
            let v = mem_value(s, ins, true);
            s.fpu.push(v);
        }
        M::Fbld => {
            let a = s.addr(ins);
            let b = unsafe { std::slice::from_raw_parts(a as usize as *const u8, 10) };
            s.fpu.push(from_bcd(b));
        }
        M::Fbstp => {
            let a = s.addr(ins);
            let v = s.fpu.get(0);
            let r = s.fpu.rint(v);
            unsafe { crate::mem::write(a, &to_bcd(r)) };
            s.fpu.pop();
        }
        M::Fld1 => s.fpu.push(1.0),
        M::Fldz => s.fpu.push(0.0),
        M::Fldpi => s.fpu.push(std::f64::consts::PI),
        M::Fldl2e => s.fpu.push(std::f64::consts::LOG2_E),
        M::Fldl2t => s.fpu.push(std::f64::consts::LOG2_10),
        M::Fldlg2 => s.fpu.push(std::f64::consts::LOG10_2),
        M::Fldln2 => s.fpu.push(std::f64::consts::LN_2),
        M::Fst | M::Fstp => {
            let pop = m == M::Fstp;
            if mem {
                let a = s.addr(ins);
                match ins.memory_size().size() {
                    4 => store_f32(s, a, pop),
                    8 => store_f64(s, a, pop),
                    _ => {
                        let v = s.fpu.get(0);
                        unsafe { crate::mem::write(a, &to_ext(v)) };
                        if pop {
                            s.fpu.pop();
                        }
                    }
                }
            } else {
                store_st(&mut s.fpu, sti(ins.op_register(0)), pop);
            }
        }
        M::Fist | M::Fistp | M::Fisttp => {
            let v = s.fpu.get(0);
            let a = s.addr(ins);
            let size = ins.memory_size().size() as u32;
            let i = to_int(&s.fpu, v, size * 8, m == M::Fisttp);
            match size {
                2 => write(a, 2, i as u32),
                4 => write(a, 4, i as u32),
                _ => write_u64(a, i),
            }
            if m != M::Fist {
                s.fpu.pop();
            }
        }
        M::Fadd | M::Faddp | M::Fiadd | M::Fsub | M::Fsubp | M::Fisub | M::Fsubr | M::Fsubrp | M::Fisubr | M::Fmul | M::Fmulp | M::Fimul | M::Fdiv
        | M::Fdivp | M::Fidiv | M::Fdivr | M::Fdivrp | M::Fidivr => {
            let int = matches!(m, M::Fiadd | M::Fisub | M::Fisubr | M::Fimul | M::Fidiv | M::Fidivr);
            let pop = matches!(m, M::Faddp | M::Fsubp | M::Fsubrp | M::Fmulp | M::Fdivp | M::Fdivrp);
            let op = arith_number(m).unwrap();
            if mem {
                let b = mem_value(s, ins, int);
                arith_with(&mut s.fpu, op, 0, b, pop);
            } else {
                let b = s.fpu.get(sti(ins.op_register(1)));
                arith_with(&mut s.fpu, op, sti(ins.op_register(0)), b, pop);
            }
        }
        M::Fcom | M::Fcomp | M::Fcompp | M::Fucom | M::Fucomp | M::Fucompp | M::Ficom | M::Ficomp | M::Ftst => {
            let b = match m {
                M::Ftst => 0.0,
                M::Fcompp | M::Fucompp => s.fpu.get(1),
                _ if mem => mem_value(s, ins, matches!(m, M::Ficom | M::Ficomp)),
                _ if n == 0 => s.fpu.get(1),
                _ => s.fpu.get(sti(ins.op_register(n - 1))),
            };
            compare_with(&mut s.fpu, b, compare_pops(m));
        }
        M::Fcomi | M::Fcomip | M::Fucomi | M::Fucomip => {
            let (a, b) = (s.fpu.get(0), s.fpu.get(sti(ins.op_register(1))));
            let f = if a.is_nan() || b.is_nan() {
                ZF | PF | CF
            } else if a > b {
                0
            } else if a < b {
                CF
            } else {
                ZF
            };
            s.flags = s.flags & !(ZF | PF | CF | OF | 0x80 | 0x10) | f;
            if matches!(m, M::Fcomip | M::Fucomip) {
                s.fpu.pop();
            }
        }
        M::Fxam => {
            let v = s.fpu.st(0);
            let c = if s.fpu.empty & 1 << s.fpu.phys(0) != 0 {
                C3 | C0
            } else if v.is_nan() {
                C0
            } else if v.is_infinite() {
                C2 | C0
            } else if v == 0.0 {
                C3
            } else if v.is_subnormal() {
                C3 | C2
            } else {
                C2
            };
            let c1 = if v.is_sign_negative() { C1 } else { 0 };
            s.fpu.sw = s.fpu.sw & !(C3 | C2 | C1 | C0) | c | c1;
        }
        M::Fxch => exchange(&mut s.fpu, sti(ins.op_register(n - 1))),
        M::Fchs | M::Fabs => sign(&mut s.fpu, m == M::Fabs),
        M::Fsqrt => {
            let v = s.fpu.get(0);
            let v = s.fpu.arith(Op::Sqrt, v, 0.0);
            s.fpu.set(0, v);
        }
        M::Frndint => {
            let v = s.fpu.get(0);
            let v = s.fpu.rint(v);
            s.fpu.set(0, v);
        }
        M::Fscale => {
            let v = scale(s.fpu.get(0), s.fpu.get(1).trunc().clamp(-100000.0, 100000.0) as i32);
            s.fpu.set(0, v);
        }
        M::Fprem | M::Fprem1 => {
            let (a, b) = (s.fpu.get(0), s.fpu.get(1));
            let q = if m == M::Fprem { (a / b).trunc() } else { (a / b).round_ties_even() };
            let r = a - q * b;
            let q = q.abs() as u64;
            s.fpu.set(0, if m == M::Fprem { a % b } else { r });
            let c = (if q & 1 != 0 { C1 } else { 0 }) | (if q & 2 != 0 { C3 } else { 0 }) | (if q & 4 != 0 { C0 } else { 0 });
            s.fpu.sw = s.fpu.sw & !(C3 | C2 | C1 | C0) | c;
        }
        M::Fsin | M::Fcos => {
            let v = s.fpu.get(0);
            s.fpu.set(0, if m == M::Fsin { v.sin() } else { v.cos() });
            s.fpu.sw &= !C2;
        }
        M::Fsincos => {
            let v = s.fpu.get(0);
            s.fpu.set(0, v.sin());
            s.fpu.push(v.cos());
            s.fpu.sw &= !C2;
        }
        M::Fptan => {
            let v = s.fpu.get(0);
            s.fpu.set(0, v.tan());
            s.fpu.push(1.0);
            s.fpu.sw &= !C2;
        }
        M::Fpatan => {
            let (x, y) = (s.fpu.get(0), s.fpu.get(1));
            s.fpu.set(1, y.atan2(x));
            s.fpu.pop();
        }
        M::Fyl2x => {
            let (x, y) = (s.fpu.get(0), s.fpu.get(1));
            s.fpu.set(1, y * x.log2());
            s.fpu.pop();
        }
        M::F2xm1 => {
            let v = s.fpu.get(0);
            // exp_m1: -0 stays -0, exact near 0 as the x87 is.
            s.fpu.set(0, (v * std::f64::consts::LN_2).exp_m1());
        }
        M::Fnstsw | M::Fstsw => {
            let v = s.fpu.sw() as u32;
            if mem {
                write(s.addr(ins), 2, v);
            } else {
                s.r[EAX] = s.r[EAX] & !0xFFFF | v;
            }
        }
        M::Fnstcw | M::Fstcw => write(s.addr(ins), 2, s.fpu.cw as u32),
        M::Fldcw => s.fpu.cw = control(read(s.addr(ins), 2) as u16),
        M::Fninit | M::Finit => s.fpu.init(),
        M::Fnclex | M::Fclex => s.fpu.clear_exceptions(),
        M::Ffree => {
            let p = s.fpu.phys(sti(ins.op_register(0)));
            s.fpu.empty |= 1 << p;
        }
        M::Fincstp => s.fpu.top = (s.fpu.top + 1) & 7,
        M::Fdecstp => s.fpu.top = (s.fpu.top + 7) & 7,
        M::Fcmovb | M::Fcmove | M::Fcmovbe | M::Fcmovu | M::Fcmovnb | M::Fcmovne | M::Fcmovnbe | M::Fcmovnu => {
            let f = |b: u32| s.flags & b != 0;
            let c = match m {
                M::Fcmovb => f(CF),
                M::Fcmove => f(ZF),
                M::Fcmovbe => f(CF) || f(ZF),
                M::Fcmovu => f(PF),
                M::Fcmovnb => !f(CF),
                M::Fcmovne => !f(ZF),
                M::Fcmovnbe => !f(CF) && !f(ZF),
                _ => !f(PF),
            };
            // An empty register is the stack's fault whatever the condition.
            let i = sti(ins.op_register(1));
            if s.fpu.is_empty(0) || s.fpu.is_empty(i) {
                s.fpu.sw = s.fpu.sw & !C1 | IE | SF;
                s.fpu.set(0, INDEFINITE);
            } else if c {
                let v = s.fpu.st(i);
                s.fpu.set(0, v);
            }
        }
        M::Fnstenv | M::Fstenv | M::Fnsave | M::Fsave => {
            let a = s.addr(ins);
            if matches!(m, M::Fnsave | M::Fsave) {
                save(&s.fpu, a);
                s.fpu.init();
            } else {
                store_env(&s.fpu, a);
            }
        }
        M::Fldenv | M::Frstor => {
            let a = s.addr(ins);
            if m == M::Frstor {
                restore(&mut s.fpu, a);
            } else {
                load_env(&mut s.fpu, a);
            }
        }
        _ => panic!("emu: no instruction {m:?} ({ins}) at {:#x}", ins.ip32()),
    }
}

/// `fnsave`'s 108 bytes: the environment, ST(0)..ST(7) (the FPU as it is).
/// A CONTEXT's FloatSave is these.
pub fn save(f: &Fpu, a: u32) {
    store_env(f, a);
    for i in 0..8 {
        unsafe { crate::mem::write(a + 28 + 10 * i, &to_ext(f.st(i))) };
    }
}

/// `frstor`: what [`save`] wrote.
pub fn restore(f: &mut Fpu, a: u32) {
    load_env(f, a);
    for i in 0..8u32 {
        let v = from_ext(unsafe { std::slice::from_raw_parts((a + 28 + 10 * i) as usize as *const u8, 10) });
        let p = f.phys(i);
        f.st[p] = v;
    }
}

/// `fldenv`'s: the control, status and tag words.
fn load_env(f: &mut Fpu, a: u32) {
    f.cw = control(read(a, 2) as u16);
    let sw = read(a + 4, 2) as u16;
    f.sw = sw & !0x3800;
    f.top = (sw >> 11 & 7) as u32;
    let tags = read(a + 8, 2);
    f.empty = (0..8).filter(|i| tags >> (2 * i) & 3 == 3).fold(0, |e, i| e | 1 << i);
}

/// `fnstenv`'s 28 bytes (32-bit protected mode): the control, status and
/// tag words, the last instruction's and operand's pointers (0).
fn store_env(f: &Fpu, a: u32) {
    let mut tags = 0u32;
    for p in 0..8 {
        let t = if f.empty & 1 << p != 0 {
            3
        } else if f.st[p] == 0.0 {
            1
        } else if !f.st[p].is_finite() {
            2
        } else {
            0
        };
        tags |= t << (2 * p);
    }
    for (i, v) in [f.cw as u32 | 0xFFFF_0000, f.sw() as u32 | 0xFFFF_0000, tags | 0xFFFF_0000, 0, 0, 0, 0].into_iter().enumerate() {
        write(a + 4 * i as u32, 4, v);
    }
}
