//! The guest's FPU, as Windows and MSVC's C runtime use it.
//!
//! The x87 is the same in both modes and the host's Rust doesn't use it,
//! so what's done here works on the guest's own registers: its stack, its
//! control word. The C runtime's math (`_CIsin` ...) is the x87's own
//! instructions in the guest's precision, as msvcr80's x87 code does (an
//! `fsqrt` with single precision set rounds to a float); the control
//! word's functions (`_controlfp` ...) set the real one.
//!
//! Windows starts a thread with the control word 0x27F (53-bit precision,
//! round to nearest, exceptions masked); a host thread has 0x37F. Direct3D
//! sets single precision when it makes a device (unless told to keep it).

#![cfg_attr(not(all(target_os = "macos", target_arch = "x86_64")), allow(unreachable_code, unused_mut, unused_variables, unused_unsafe))]

use crate::cpu::emu::fpu::Fpu;
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
use std::arch::asm;

// The host's own x87 is the guest's only with compat32 (an Intel Mac);
// everywhere else the guest is always emulated (`emu()` is always some),
// so the host's instructions are never reached: they're left out.
#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
macro_rules! asm {
    ($($t:tt)*) => {
        unreachable!("the guest's FPU is emulated here")
    };
}

/// The emulated FPU of this thread's guest, when the guest is emulated.
fn emu() -> Option<&'static mut Fpu> {
    if crate::cpu::emulated() { crate::cpu::emu::state().map(|s| &mut s.fpu) } else { None }
}

/// The C runtime's operations on the emulated FPU's ST(0) (and ST(1)):
/// the host's functions on doubles; `sqrt` rounded to the precision set,
/// as `fsqrt`.
fn emu_op(f: &mut Fpu, name: &str) {
    let x = f.pop();
    let r = match name {
        "sqrt" => {
            let v = x.sqrt();
            if f.cw >> 8 & 3 == 0 { v as f32 as f64 } else { v }
        }
        "abs" => x.abs(),
        "sin" => x.sin(),
        "cos" => x.cos(),
        "tan" => x.tan(),
        "atan" => x.atan(),
        // ST(1) y, ST(0) x.
        "atan2" => f.pop().atan2(x),
        "asin" => x.asin(),
        "acos" => x.acos(),
        "log" => x.ln(),
        "log10" => x.log10(),
        "exp" => x.exp(),
        // ST(1) x, ST(0) y.
        "fmod" => f.pop() % x,
        "floor" => x.floor(),
        "ceil" => x.ceil(),
        _ => panic!("x87 op {name}"),
    };
    f.push(r);
}

/// The C runtime's `pow`: its own cases, else 2^(y·log2 x).
fn crt_pow(x: f64, y: f64) -> f64 {
    if y == 0.0 {
        return 1.0;
    }
    if x == 0.0 {
        return if y < 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x < 0.0 && y.fract() != 0.0 {
        return f64::NAN;
    }
    let v = (y * x.abs().log2()).exp2();
    if x < 0.0 && (y % 2.0).abs() == 1.0 { -v } else { v }
}

pub const WINDOWS_CW: u16 = 0x27F;

pub fn cw() -> u16 {
    if let Some(f) = emu() {
        return f.cw;
    }
    let mut v = 0u16;
    unsafe { asm!("fnstcw [{}]", in(reg) &mut v, options(nostack)) };
    v
}

pub fn set_cw(v: u16) {
    if let Some(f) = emu() {
        f.cw = v;
        return;
    }
    unsafe { asm!("fldcw [{}]", in(reg) &v, options(nostack)) };
}

pub fn sw() -> u16 {
    if let Some(f) = emu() {
        return f.sw();
    }
    let s: u16;
    unsafe { asm!("fnstsw ax", out("ax") s, options(nomem, nostack)) };
    s
}

/// A thread's FPU as Windows starts it.
pub fn windows_defaults() {
    if let Some(f) = emu() {
        f.init();
        f.cw = WINDOWS_CW;
        return;
    }
    unsafe { asm!("fninit", options(nomem, nostack)) };
    set_cw(WINDOWS_CW);
}

/// What Direct3D does to the thread's FPU making a device: single
/// precision, round to nearest, exceptions masked (Wine's `setup_fpu`).
pub fn direct3d() {
    set_cw((cw() & !0xF3F) | 0x3F);
}

/// MSVC's abstract control word from the x87's.
pub fn to_abstract(x: u16) -> u32 {
    let x = x as u32;
    let mut a = 0;
    for (xb, ab) in [(1, 0x10), (2, 0x80000), (4, 0x8), (8, 0x4), (0x10, 0x2), (0x20, 0x1)] {
        if x & xb != 0 {
            a |= ab;
        }
    }
    a |= match x >> 10 & 3 {
        1 => 0x100,
        2 => 0x200,
        3 => 0x300,
        _ => 0,
    };
    a |= match x >> 8 & 3 {
        0 => 0x20000,
        2 => 0x10000,
        _ => 0,
    };
    if x & 0x1000 != 0 {
        a |= 0x40000;
    }
    a
}

/// The x87's control word from MSVC's abstract one.
pub fn from_abstract(a: u32, old: u16) -> u16 {
    let mut x = old as u32 & !0x1F3F;
    for (xb, ab) in [(1, 0x10), (2, 0x80000), (4, 0x8), (8, 0x4), (0x10, 0x2), (0x20, 0x1)] {
        if a & ab != 0 {
            x |= xb;
        }
    }
    x |= match a & 0x300 {
        0x100 => 0x400,
        0x200 => 0x800,
        0x300 => 0xC00,
        _ => 0,
    };
    x |= match a & 0x30000 {
        0x20000 => 0,
        0x10000 => 0x200,
        _ => 0x300,
    };
    if a & 0x40000 != 0 {
        x |= 0x1000;
    }
    x as u16
}

/// `_control87`: the abstract word's `mask` bits set from `new`; the new
/// word.
pub fn control87(new: u32, mask: u32) -> u32 {
    let old = cw();
    let cur = to_abstract(old);
    let want = (cur & !mask) | (new & mask);
    set_cw(from_abstract(want, old));
    to_abstract(cw())
}

/// The status word's exceptions as MSVC's `_SW_*`.
pub fn status() -> u32 {
    let s = sw() as u32;
    let mut a = 0;
    for (xb, ab) in [(1, 0x10), (2, 0x80000), (4, 0x8), (8, 0x4), (0x10, 0x2), (0x20, 0x1)] {
        if s & xb != 0 {
            a |= ab;
        }
    }
    a
}

pub fn clear() -> u32 {
    if let Some(f) = emu() {
        let s = status();
        f.clear_exceptions();
        return s;
    }
    let s = status();
    unsafe { asm!("fnclex", options(nomem, nostack)) };
    s
}

/// Pushes a double on the guest's stack.
pub fn push(v: f64) {
    if let Some(f) = emu() {
        f.push(v);
        return;
    }
    unsafe { asm!("fld qword ptr [{}]", in(reg) &v, options(nostack)) }
}

/// ST(0) without popping it, as a double (for looking at it).
pub fn peek() -> f64 {
    if let Some(f) = emu() {
        return f.st(0);
    }
    let mut v = 0f64;
    unsafe { asm!("fst qword ptr [{}]", in(reg) &mut v, options(nostack)) };
    v
}

pub fn pop() {
    if let Some(f) = emu() {
        f.pop();
        return;
    }
    unsafe { asm!("fstp st(0)", options(nomem, nostack)) }
}

/// The C runtime's x87 operations on ST(0) (and ST(1)), in place: the
/// result left in ST(0), the arguments popped.
pub fn op(name: &str) {
    if let Some(f) = emu() {
        return emu_op(f, name);
    }
    unsafe {
        match name {
            "sqrt" => asm!("fsqrt", options(nomem, nostack)),
            "abs" => asm!("fabs", options(nomem, nostack)),
            // fsin/fcos/fptan take |x| < 2^63; past it, reduced by 2π
            // (fprem1), as the C runtime does.
            "sin" => asm!(
                "fsin", "fnstsw ax", "test ah, 4", "jz 3f",
                "fldpi", "fadd st(0), st(0)", "fxch st(1)",
                "2:", "fprem1", "fnstsw ax", "test ah, 4", "jnz 2b",
                "fstp st(1)", "fsin", "3:",
                out("ax") _, options(nomem, nostack)
            ),
            "cos" => asm!(
                "fcos", "fnstsw ax", "test ah, 4", "jz 3f",
                "fldpi", "fadd st(0), st(0)", "fxch st(1)",
                "2:", "fprem1", "fnstsw ax", "test ah, 4", "jnz 2b",
                "fstp st(1)", "fcos", "3:",
                out("ax") _, options(nomem, nostack)
            ),
            "tan" => asm!(
                "fptan", "fnstsw ax", "test ah, 4", "jz 3f",
                "fldpi", "fadd st(0), st(0)", "fxch st(1)",
                "2:", "fprem1", "fnstsw ax", "test ah, 4", "jnz 2b",
                "fstp st(1)", "fptan", "3:", "fstp st(0)",
                out("ax") _, options(nomem, nostack)
            ),
            "atan" => asm!("fld1", "fpatan", options(nomem, nostack)),
            // ST(1) y, ST(0) x: atan(y / x) in y's and x's quadrant.
            "atan2" => asm!("fpatan", options(nomem, nostack)),
            "asin" => asm!("fld st(0)", "fmul st(0), st(0)", "fld1", "fsubrp st(1), st(0)", "fsqrt", "fpatan", options(nomem, nostack)),
            "acos" => asm!("fld st(0)", "fmul st(0), st(0)", "fld1", "fsubrp st(1), st(0)", "fsqrt", "fxch st(1)", "fpatan", options(nomem, nostack)),
            "log" => asm!("fldln2", "fxch st(1)", "fyl2x", options(nomem, nostack)),
            "log10" => asm!("fldlg2", "fxch st(1)", "fyl2x", options(nomem, nostack)),
            "exp" => {
                asm!("fldl2e", "fmulp st(1), st(0)", options(nomem, nostack));
                exp2();
            }
            // ST(1) x, ST(0) y: x mod y (fprem: truncated, as fmod).
            "fmod" => asm!(
                "fxch st(1)",
                "2:", "fprem", "fnstsw ax", "test ah, 4", "jnz 2b",
                "fstp st(1)",
                out("ax") _, options(nomem, nostack)
            ),
            "floor" => round(0x400),
            "ceil" => round(0x800),
            _ => panic!("x87 op {name}"),
        }
    }
}

/// 2^ST(0) in place.
fn exp2() {
    unsafe {
        asm!(
            "fld st(0)", "frndint", "fsub st(1), st(0)", "fxch st(1)", "f2xm1", "fld1", "faddp st(1), st(0)", "fscale", "fstp st(1)",
            options(nomem, nostack)
        )
    }
}

/// ST(0) rounded to an integer in a rounding mode (0x400 down, 0x800 up).
fn round(rc: u16) {
    let old = cw();
    set_cw((old & !0xC00) | rc);
    unsafe { asm!("frndint", options(nomem, nostack)) };
    set_cw(old);
}

/// `pow` on ST(1) x, ST(0) y, as the C runtime's: y·log2(x) then 2^,
/// with the cases it handles itself (y 0, x 0, x negative with an integer
/// y; a NaN otherwise).
pub fn pow() {
    if emu().is_some() {
        let y = peek();
        pop();
        let x = peek();
        pop();
        push(crt_pow(x, y));
        return;
    }
    let y = peek();
    unsafe { asm!("fxch st(1)", options(nomem, nostack)) };
    let x = peek();
    // Now ST(0) x, ST(1) y.
    if y == 0.0 {
        pop();
        pop();
        push(1.0);
        return;
    }
    if x == 0.0 {
        pop();
        pop();
        push(if y < 0.0 { f64::INFINITY } else { 0.0 });
        return;
    }
    let neg = x < 0.0;
    if neg && y.fract() != 0.0 {
        pop();
        pop();
        push(f64::NAN);
        return;
    }
    unsafe {
        if neg {
            asm!("fabs", options(nomem, nostack));
        }
        // fyl2x: ST(1) · log2(ST(0)), popped.
        asm!("fyl2x", options(nomem, nostack));
    }
    exp2();
    if neg && (y % 2.0).abs() == 1.0 {
        unsafe { asm!("fchs", options(nomem, nostack)) };
    }
}

/// `_ftol`: ST(0) truncated to a 64-bit integer, popped.
pub fn ftol() -> u64 {
    if let Some(f) = emu() {
        let v = f.pop().trunc();
        return if v.is_nan() || v.abs() >= 9.223_372_036_854_776e18 { 1 << 63 } else { v as i64 as u64 };
    }
    let mut v = 0i64;
    unsafe { asm!("fisttp qword ptr [{}]", in(reg) &mut v, options(nostack)) };
    v as u64
}
