//! What the emulator (wc3-run) and the game's functions made native
//! (wc3-native, made of wc3-run's op tables) share: the x87, the guest's
//! memory (guest address `a` is host address `a`), the way a function
//! calls another.
//!
//! A native function ([`F`]) has the guest's registers as its arguments
//! and works on the guest's stack where the original does: its arguments,
//! locals and pushes are where the original has them, the word of its
//! return address left as it is. It calls what's in [`TABLE`] for another
//! site of the tables: that site's own function when it's on, else [`go`],
//! wc3-run's way to any address (ours, or the guest's code emulated).

pub mod fpu;

use fpu::Fpu;
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU8, Ordering};

/// A value about to go into a register's low part, kept in a register of
/// its own. LLVM (rustc 1.100, x86-64) makes `d & !0xFF | [d]` a `movzbl`
/// over `d` when the byte is read through the very register it goes into,
/// and `d`'s upper bits are gone (its X86FixupBWInsts pass).
#[inline(always)]
fn part(v: u32) -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        let mut v = v;
        // SAFETY: no instruction at all.
        unsafe { std::arch::asm!("/* {0:e} */", inout(reg) v, options(pure, nomem, nostack, preserves_flags)) };
        v
    }
    #[cfg(not(target_arch = "x86_64"))]
    v
}

/// `d` with its low 8 bits `v`'s.
#[inline(always)]
pub fn low8(d: u32, v: u32) -> u32 {
    d & !0xFF | part(v & 0xFF)
}

/// `d` with its low 16 bits `v`'s.
#[inline(always)]
pub fn low16(d: u32, v: u32) -> u32 {
    d & !0xFFFF | part(v & 0xFFFF)
}

/// A page that's code or before one (1; never cleared): a store (16 bytes
/// at most: in its first byte's page or the next) looks at its first
/// byte's page here only, wc3-run's `written` then telling.
pub static NEAR_CODE: [AtomicU8; 1 << 20] = [const { AtomicU8::new(0) }; 1 << 20];

/// Two 32-bit words in one of the host's registers.
#[inline(always)]
pub const fn pair(low: u32, high: u32) -> u64 {
    low as u64 | (high as u64) << 32
}

/// A native function: the x87, EAX and ECX, EDX and EBX, ESI and EDI, EBP
/// and ESP (at the return address's word), the address it's called at (for
/// [`go`]). Back: EAX and EDX, ECX.
pub type F = unsafe fn(*mut Fpu, u64, u64, u64, u64, u32) -> (u64, u64);

/// The most sites.
pub const SITES: usize = 1 << 16;

/// Each site's function by its number, [`go`] when it's off or hooked.
pub struct Table(UnsafeCell<[F; SITES]>);

// Written while the game's one thread installs or switches; a word each.
unsafe impl Sync for Table {}

pub static TABLE: Table = Table(UnsafeCell::new([go; SITES]));

impl Table {
    /// # Safety
    /// `i` below [`SITES`].
    #[inline(always)]
    pub unsafe fn get(&self, i: usize) -> F {
        unsafe { *(self.0.get() as *const F).add(i) }
    }

    pub fn set(&self, i: usize, f: F) {
        assert!(i < SITES);
        unsafe { (self.0.get() as *mut F).add(i).write(f) }
    }
}

unsafe extern "Rust" {
    /// wc3-run's: a call to any address.
    fn wc3_go(regs: [u32; 8], at: u32) -> [u32; 8];
    /// wc3-run's: `len` bytes at `at` about to be written, their page (or
    /// the next) code once.
    fn wc3_written(at: u32, len: u32);
}

/// The way to an address that's no native function.
///
/// # Safety
/// As [`F`].
pub unsafe fn go(_: *mut Fpu, ac: u64, db: u64, sd: u64, bs: u64, at: u32) -> (u64, u64) {
    let hi = |v: u64| (v >> 32) as u32;
    let r = unsafe { wc3_go([ac as u32, hi(ac), db as u32, hi(db), hi(bs), bs as u32, sd as u32, hi(sd)], at) };
    (pair(r[0], r[2]), r[1] as u64)
}

/// Words of the guest's, at any address.
#[repr(C, packed)]
pub struct D(pub u32);
#[repr(C, packed)]
pub struct W(pub u16);

#[cold]
#[inline(never)]
pub fn code_near(at: u32, len: u32) {
    unsafe { wc3_written(at, len) }
}

#[inline(always)]
fn near(at: u32) -> bool {
    NEAR_CODE[(at >> 12) as usize].load(Ordering::Relaxed) != 0
}

/// # Safety
/// The guest's memory, writable (all of the stores).
#[inline(always)]
pub unsafe fn wr(at: u32, v: u32) {
    if near(at) {
        code_near(at, 4);
    }
    unsafe { (*(at as usize as *mut D)).0 = v }
}

/// # Safety
/// As [`wr`].
#[inline(always)]
pub unsafe fn wr16(at: u32, v: u32) {
    if near(at) {
        code_near(at, 2);
    }
    unsafe { (*(at as usize as *mut W)).0 = v as u16 }
}

/// # Safety
/// As [`wr`].
#[inline(always)]
pub unsafe fn wr8(at: u32, v: u32) {
    if near(at) {
        code_near(at, 1);
    }
    unsafe { *(at as usize as *mut u8) = v as u8 }
}

/// `[rep] movs` of `size` bytes `n` times, forward; as x86 does it where
/// the two overlap too.
///
/// # Safety
/// As [`wr`].
pub unsafe fn movs(to: u32, from: u32, n: u32, size: u32) {
    unsafe {
        for i in 0..n {
            let (t, f) = (to.wrapping_add(i * size), from.wrapping_add(i * size));
            match size {
                4 => wr(t, (*(f as usize as *const D)).0),
                2 => wr16(t, (*(f as usize as *const W)).0 as u32),
                _ => wr8(t, *(f as usize as *const u8) as u32),
            }
        }
    }
}

/// `[rep] stos`.
///
/// # Safety
/// As [`wr`].
pub unsafe fn stos(to: u32, v: u32, n: u32, size: u32) {
    unsafe {
        for i in 0..n {
            let t = to.wrapping_add(i * size);
            match size {
                4 => wr(t, v),
                2 => wr16(t, v),
                _ => wr8(t, v),
            }
        }
    }
}

/// `div`, `idiv`: EDX:EAX by `by`, the quotient and the remainder.
#[inline]
pub fn div(high: u32, low: u32, by: u32) -> (u32, u32) {
    let n = pair(low, high);
    if by == 0 || high >= by {
        no_quotient(high, low, by)
    }
    ((n / by as u64) as u32, (n % by as u64) as u32)
}

#[inline]
pub fn idiv(high: u32, low: u32, by: u32) -> (u32, u32) {
    let (n, d) = (pair(low, high) as i64, by as i32 as i64);
    match n.checked_div(d) {
        Some(q) if i32::try_from(q).is_ok() => (q as u32, (n - q * d) as u32),
        _ => no_quotient(high, low, by),
    }
}

#[cold]
fn no_quotient(high: u32, low: u32, by: u32) -> ! {
    panic!("a division the original faults on (#DE): {high:#x}:{low:#x} by {by:#x}")
}

/// A switch's value past its cases, code after a call that never returns.
#[cold]
pub fn never() -> ! {
    panic!("a native function where the original never comes")
}

/// Whether a condition (x86's number) holds after an operation: `kind` 0
/// an addition's, 1 a subtraction's, 2 another's (no carry, no overflow);
/// its operands and result, `bits` wide, nothing above them.
#[inline(always)]
pub fn cc(kind: u32, bits: u32, a: u32, b: u32, r: u32, cc: u32) -> bool {
    let sign = 1u32 << (bits - 1);
    let (z, s) = (r == 0, r & sign != 0);
    let (c, o) = match kind {
        1 => (a < b, (a ^ b) & (a ^ r) & sign != 0),
        0 => (r < a, !(a ^ b) & (a ^ r) & sign != 0),
        _ => (false, false),
    };
    let v = match cc >> 1 {
        0 => o,
        1 => c,
        2 => z,
        3 => c || z,
        4 => s,
        6 => s != o,
        7 => z || s != o,
        _ => (r & 0xFF).count_ones() % 2 == 0,
    };
    v != (cc & 1 == 1)
}

/// A real in the guest's memory: 4 a float, 8 a double, 0x100 | 2, 4, 8 an
/// integer.
///
/// # Safety
/// The guest's memory.
#[inline(always)]
pub unsafe fn real(at: u32, code: u32) -> f64 {
    unsafe {
        let d = |o: u32| (*(at.wrapping_add(o) as usize as *const D)).0;
        match code {
            4 => f32::from_bits(d(0)) as f64,
            8 => f64::from_bits(pair(d(0), d(4))),
            0x102 => (*(at as usize as *const W)).0 as i16 as f64,
            0x104 => d(0) as i32 as f64,
            _ => pair(d(0), d(4)) as i64 as f64,
        }
    }
}

/// `fst`/`fstp` to a float (4) or a double.
///
/// # Safety
/// As [`wr`].
#[inline]
pub unsafe fn fst(f: &mut Fpu, at: u32, code: u32, pop: u32) {
    unsafe {
        let v = f.get(0);
        if code == 4 {
            wr(at, f.to_f32(v));
        } else {
            // A signaling NaN stored quiet (as to a float).
            let b = if v.is_nan() { v.to_bits() | 1 << 51 } else { v.to_bits() };
            wr(at, b as u32);
            wr(at.wrapping_add(4), (b >> 32) as u32);
        }
        if pop != 0 {
            f.pop();
        }
    }
}

/// `fist`/`fistp` to an integer of `code` bytes.
///
/// # Safety
/// As [`wr`].
pub unsafe fn fist(f: &mut Fpu, at: u32, code: u32, pop: u32) {
    unsafe {
        let v = f.get(0);
        let i = fpu::to_int(f, v, code * 8, false);
        match code {
            2 => wr16(at, i as u32),
            4 => wr(at, i as u32),
            _ => {
                wr(at, i as u32);
                wr(at.wrapping_add(4), (i >> 32) as u32);
            }
        }
        if pop != 0 {
            f.pop();
        }
    }
}
