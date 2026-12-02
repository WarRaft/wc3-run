//! The x87 in software. A register is a double: in the precisions the game
//! runs in (24 bits, which Direct3D sets, and Windows' 53) a double holds
//! the x87's register exactly, and an addition, subtraction,
//! multiplication, division or square root done in doubles then rounded to
//! 24 bits is the x87's (53 ≥ 2·24 + 2: no double rounding). With 64-bit
//! precision (the control word's 3, which the game doesn't set) the extra
//! bits are lost. The transcendental instructions (`fsin` ...) are the
//! host's functions on doubles, not the x87's own bits.

use super::exec::{read, write, CF, OF, PF, ZF};
use super::{State, EAX};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};

const C0: u16 = 0x100;
const C1: u16 = 0x200;
const C2: u16 = 0x400;
const C3: u16 = 0x4000;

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

    /// `emms`: every register empty.
    pub fn free_all(&mut self) {
        self.empty = 0xFF;
    }

    /// Whether ST(i) is empty.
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

    pub fn push(&mut self, v: f64) {
        self.top = (self.top + 7) & 7;
        self.set(0, v);
    }

    pub fn pop(&mut self) -> f64 {
        let v = self.st(0);
        self.empty |= 1 << self.phys(0);
        self.top = (self.top + 1) & 7;
        v
    }

    /// `v` rounded to the precision the control word says.
    fn round(&self, v: f64) -> f64 {
        match self.cw >> 8 & 3 {
            0 => v as f32 as f64,
            _ => v,
        }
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

fn to_int(f: &Fpu, v: f64, bits: u32, trunc: bool) -> u64 {
    let r = if trunc { v.trunc() } else { f.rint(v) };
    let lim = (1u64 << (bits - 1)) as f64;
    if r.is_nan() || r >= lim || r < -lim {
        1u64 << (bits - 1)
    } else {
        r as i64 as u64
    }
}

/// An 80-bit extended real as a double.
pub fn from_ext(b: &[u8]) -> f64 {
    let mant = u64::from_le_bytes(b[..8].try_into().unwrap());
    let se = u16::from_le_bytes([b[8], b[9]]);
    let neg = se & 0x8000 != 0;
    let e = (se & 0x7FFF) as i32;
    let v = if e == 0x7FFF {
        if mant << 1 == 0 { f64::INFINITY } else { f64::NAN }
    } else if mant == 0 {
        0.0
    } else {
        scale(mant as f64, e - 16383 - 63)
    };
    if neg { -v } else { v }
}

/// A double as an 80-bit extended real.
fn to_ext(v: f64) -> [u8; 10] {
    let bits = v.to_bits();
    let neg = (bits >> 63) as u16;
    let e = (bits >> 52 & 0x7FF) as i32;
    let frac = bits & ((1 << 52) - 1);
    let (se, mant) = if e == 0x7FF {
        (0x7FFF, if frac == 0 { 1 << 63 } else { 0xC000_0000_0000_0000 })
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

fn sti(r: Register) -> u32 {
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

pub fn exec(s: &mut State, ins: &Instruction) {
    use Mnemonic as M;
    let m = ins.mnemonic();
    let n = ins.op_count();
    let mem = n >= 1 && ins.op_kind(0) == OpKind::Memory;
    match m {
        M::Fld => {
            let v = if mem { mem_value(s, ins, false) } else { s.fpu.st(sti(ins.op_register(0))) };
            s.fpu.push(v);
        }
        M::Fild => {
            let v = mem_value(s, ins, true);
            s.fpu.push(v);
        }
        M::Fld1 => s.fpu.push(1.0),
        M::Fldz => s.fpu.push(0.0),
        M::Fldpi => s.fpu.push(std::f64::consts::PI),
        M::Fldl2e => s.fpu.push(std::f64::consts::LOG2_E),
        M::Fldl2t => s.fpu.push(std::f64::consts::LOG2_10),
        M::Fldlg2 => s.fpu.push(std::f64::consts::LOG10_2),
        M::Fldln2 => s.fpu.push(std::f64::consts::LN_2),
        M::Fst | M::Fstp => {
            let v = s.fpu.st(0);
            if mem {
                let a = s.addr(ins);
                match ins.memory_size().size() {
                    4 => write(a, 4, (v as f32).to_bits()),
                    8 => write_u64(a, v.to_bits()),
                    _ => unsafe { crate::mem::write(a, &to_ext(v)) },
                }
            } else {
                s.fpu.set(sti(ins.op_register(0)), v);
            }
            if m == M::Fstp {
                s.fpu.pop();
            }
        }
        M::Fist | M::Fistp | M::Fisttp => {
            let v = s.fpu.st(0);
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
            let (dst, a, b) = if mem {
                (0, s.fpu.st(0), mem_value(s, ins, int))
            } else {
                let d = sti(ins.op_register(0));
                (d, s.fpu.st(d), s.fpu.st(sti(ins.op_register(1))))
            };
            let r = match m {
                M::Fadd | M::Faddp | M::Fiadd => a + b,
                M::Fsub | M::Fsubp | M::Fisub => a - b,
                M::Fsubr | M::Fsubrp | M::Fisubr => b - a,
                M::Fmul | M::Fmulp | M::Fimul => a * b,
                M::Fdiv | M::Fdivp | M::Fidiv => a / b,
                _ => b / a,
            };
            let r = s.fpu.round(r);
            s.fpu.set(dst, r);
            if matches!(m, M::Faddp | M::Fsubp | M::Fsubrp | M::Fmulp | M::Fdivp | M::Fdivrp) {
                s.fpu.pop();
            }
        }
        M::Fcom | M::Fcomp | M::Fcompp | M::Fucom | M::Fucomp | M::Fucompp | M::Ficom | M::Ficomp | M::Ftst => {
            let b = match m {
                M::Ftst => 0.0,
                M::Fcompp | M::Fucompp => s.fpu.st(1),
                _ if mem => mem_value(s, ins, matches!(m, M::Ficom | M::Ficomp)),
                _ if n == 0 => s.fpu.st(1),
                _ => s.fpu.st(sti(ins.op_register(n - 1))),
            };
            let a = s.fpu.st(0);
            s.fpu.compare(a, b);
            match m {
                M::Fcomp | M::Fucomp | M::Ficomp => {
                    s.fpu.pop();
                }
                M::Fcompp | M::Fucompp => {
                    s.fpu.pop();
                    s.fpu.pop();
                }
                _ => {}
            }
        }
        M::Fcomi | M::Fcomip | M::Fucomi | M::Fucomip => {
            let (a, b) = (s.fpu.st(0), s.fpu.st(sti(ins.op_register(1))));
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
        M::Fxch => {
            let i = sti(ins.op_register(n - 1));
            let (a, b) = (s.fpu.st(0), s.fpu.st(i));
            s.fpu.set(0, b);
            s.fpu.set(i, a);
        }
        M::Fchs => {
            let v = -s.fpu.st(0);
            s.fpu.set(0, v);
        }
        M::Fabs => {
            let v = s.fpu.st(0).abs();
            s.fpu.set(0, v);
        }
        M::Fsqrt => {
            let v = s.fpu.round(s.fpu.st(0).sqrt());
            s.fpu.set(0, v);
        }
        M::Frndint => {
            let v = s.fpu.rint(s.fpu.st(0));
            s.fpu.set(0, v);
        }
        M::Fscale => {
            let v = scale(s.fpu.st(0), s.fpu.st(1).trunc().clamp(-100000.0, 100000.0) as i32);
            s.fpu.set(0, v);
        }
        M::Fprem | M::Fprem1 => {
            let (a, b) = (s.fpu.st(0), s.fpu.st(1));
            let q = if m == M::Fprem { (a / b).trunc() } else { (a / b).round_ties_even() };
            let r = a - q * b;
            let q = q.abs() as u64;
            s.fpu.set(0, if m == M::Fprem { a % b } else { r });
            let c = (if q & 1 != 0 { C1 } else { 0 }) | (if q & 2 != 0 { C3 } else { 0 }) | (if q & 4 != 0 { C0 } else { 0 });
            s.fpu.sw = s.fpu.sw & !(C3 | C2 | C1 | C0) | c;
        }
        M::Fsin | M::Fcos => {
            let v = s.fpu.st(0);
            s.fpu.set(0, if m == M::Fsin { v.sin() } else { v.cos() });
            s.fpu.sw &= !C2;
        }
        M::Fsincos => {
            let v = s.fpu.st(0);
            s.fpu.set(0, v.sin());
            s.fpu.push(v.cos());
            s.fpu.sw &= !C2;
        }
        M::Fptan => {
            let v = s.fpu.st(0);
            s.fpu.set(0, v.tan());
            s.fpu.push(1.0);
            s.fpu.sw &= !C2;
        }
        M::Fpatan => {
            let (x, y) = (s.fpu.st(0), s.fpu.st(1));
            s.fpu.set(1, y.atan2(x));
            s.fpu.pop();
        }
        M::Fyl2x => {
            let (x, y) = (s.fpu.st(0), s.fpu.st(1));
            s.fpu.set(1, y * x.log2());
            s.fpu.pop();
        }
        M::F2xm1 => {
            let v = s.fpu.st(0);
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
        M::Fldcw => s.fpu.cw = read(s.addr(ins), 2) as u16,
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
            if c {
                let v = s.fpu.st(sti(ins.op_register(1)));
                s.fpu.set(0, v);
            }
        }
        M::Fnstenv | M::Fstenv | M::Fnsave | M::Fsave => {
            let a = s.addr(ins);
            store_env(&s.fpu, a);
            if matches!(m, M::Fnsave | M::Fsave) {
                for i in 0..8 {
                    unsafe { crate::mem::write(a + 28 + 10 * i, &to_ext(s.fpu.st(i))) };
                }
                s.fpu.init();
            }
        }
        M::Fldenv | M::Frstor => {
            let a = s.addr(ins);
            s.fpu.cw = read(a, 2) as u16;
            let sw = read(a + 4, 2) as u16;
            s.fpu.sw = sw & !0x3800;
            s.fpu.top = (sw >> 11 & 7) as u32;
            let tags = read(a + 8, 2);
            s.fpu.empty = (0..8).filter(|i| tags >> (2 * i) & 3 == 3).fold(0, |e, i| e | 1 << i);
            if m == M::Frstor {
                for i in 0..8u32 {
                    let v = from_ext(unsafe { std::slice::from_raw_parts((a + 28 + 10 * i) as usize as *const u8, 10) });
                    let p = s.fpu.phys(i);
                    s.fpu.st[p] = v;
                }
            }
        }
        _ => panic!("emu: no instruction {m:?} ({ins}) at {:#x}", ins.ip32()),
    }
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
