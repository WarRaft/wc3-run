//! The x87's instructions as the interpreter runs them; its registers and
//! operations are `wc3_guest::fpu`'s.

use super::exec::{read, write, CF, OF, PF, ZF};
use super::{State, EAX};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
pub use wc3_guest::fpu::*;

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
