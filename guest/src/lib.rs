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
//! wc3-run's way to any address (ours, or the guest's code emulated); a
//! pointer's function by [`way`].

pub mod fpu;

use fpu::Fpu;
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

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

    /// Site `i`, at `at`: `f`, or (none) by its address, [`go`].
    pub fn set(&self, i: usize, at: u32, f: Option<F>) {
        assert!(i < SITES);
        unsafe { (self.0.get() as *mut F).add(i).write(f.unwrap_or(go)) }
        if let Some(a) = AT.get(place(at)) {
            a.store(f.map_or(0, |f| f as usize), Ordering::Release);
        }
    }
}

/// Game.dll's code, as it's loaded.
const CODE: std::ops::Range<u32> = 0x6F00_0000..0x6F87_0000;

/// [`TABLE`]'s functions that are on by their addresses' 16 bytes (0: none):
/// for a call by a pointer (a method's).
static AT: [AtomicUsize; ((CODE.end - CODE.start) >> 4) as usize] = [const { AtomicUsize::new(0) }; ((CODE.end - CODE.start) >> 4) as usize];

/// `at`'s place in [`AT`]; past its end: outside the code, or not at 16
/// bytes (the few such sites go by [`go`]).
#[inline(always)]
fn place(at: u32) -> usize {
    at.wrapping_sub(CODE.start).rotate_right(4) as usize
}

/// The way to the function at `at`: its own, or [`go`].
#[inline(always)]
pub fn way(at: u32) -> F {
    match AT.get(place(at)).map_or(0, |a| a.load(Ordering::Relaxed)) {
        0 => go,
        // SAFETY: an `F` stored by `Table::set`.
        f => unsafe { std::mem::transmute::<usize, F>(f) },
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
#[cold]
#[inline(never)]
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
#[cold]
#[inline(never)]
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

/// The x87 on variables: a stretch of a native function's x87 operations
/// where its registers are full and empty as it needs them ([`ready`]) and,
/// if it rounds, the control word says 53 bits (or 64, `fpu`'s the same), to
/// nearest: the game's, which asks Direct3D to leave it so. An operation is
/// then the host's on doubles. Else the operations above, one by one.
pub mod fast {
    use super::fpu::Fpu;
    use super::{D, near, wr, wr16};

    /// The registers `full` and `empty` (bit `i`: ST(i)) are so, and
    /// (`rounds`) the control word 53 or 64 bits' and to nearest.
    #[inline(always)]
    pub fn ready(f: &Fpu, full: u8, empty: u8, rounds: bool) -> bool {
        f.empty.rotate_right(f.top) & (full | empty) == empty && (!rounds || f.cw & 0xE00 == 0x200)
    }

    /// A stretch's end: TOP moved by `d`, the registers `clear` full now
    /// and `set` empty (bit `i`: ST(i) at its start).
    #[inline(always)]
    pub fn leave(f: &mut Fpu, d: u32, clear: u8, set: u8) {
        if clear | set != 0 {
            f.empty = f.empty & !clear.rotate_left(f.top) | set.rotate_left(f.top);
        }
        if d != 0 {
            f.top = (f.top + d) & 7;
        }
    }

    /// `fld` of a float: a signaling NaN read quiet. (Said in bits: a
    /// float made a double and back is for LLVM the float itself.)
    ///
    /// # Safety
    /// The guest's memory.
    #[inline(always)]
    pub unsafe fn single(at: u32) -> f64 {
        let b = unsafe { (*(at as usize as *const D)).0 };
        let nan = b & 0x7FFF_FFFF > 0x7F80_0000;
        f32::from_bits(if nan { b | 1 << 22 } else { b }) as f64
    }

    /// `fst` to a float, rounding to nearest (or of a float's value).
    ///
    /// # Safety
    /// As [`wr`].
    #[inline(always)]
    pub unsafe fn to_single(at: u32, v: f64) {
        unsafe { wr(at, (v as f32).to_bits()) }
    }

    /// `fst` to a double: a signaling NaN stored quiet.
    ///
    /// # Safety
    /// As [`wr`].
    #[inline(always)]
    pub unsafe fn to_double(at: u32, v: f64) {
        #[repr(C, packed)]
        struct Q(u64);
        let b = if v.is_nan() { v.to_bits() | 1 << 51 } else { v.to_bits() };
        if near(at) {
            super::code_near(at, 8);
        }
        unsafe { (*(at as usize as *mut Q)).0 = b }
    }

    /// `v` an integer of `code` bytes as the control word rounds.
    #[inline]
    pub fn integer(f: &Fpu, code: u32, v: f64) -> u64 {
        // 1.5 · 2^52: added and taken away, a double's nearest integer
        // (ties to even) where it's below 2^51.
        const NEAREST: f64 = 6755399441055744.0;
        let small = v.abs() < (1u64 << (code * 8 - 1).min(50)) as f64 - 1.0;
        match f.cw >> 10 & 3 {
            // SAFETY: in an i64's range.
            3 if small => unsafe { v.to_int_unchecked::<i64>() as u64 },
            0 if small => unsafe { (v + NEAREST - NEAREST).to_int_unchecked::<i64>() as u64 },
            _ => super::fpu::to_int(f, v, code * 8, false),
        }
    }

    /// `fist` to an integer of `code` bytes.
    ///
    /// # Safety
    /// As [`wr`].
    #[inline]
    pub unsafe fn to_int(f: &Fpu, at: u32, code: u32, v: f64) {
        let i = integer(f, code, v);
        unsafe {
            match code {
                2 => wr16(at, i as u32),
                4 => wr(at, i as u32),
                _ => {
                    wr(at, i as u32);
                    wr(at.wrapping_add(4), (i >> 32) as u32);
                }
            }
        }
    }

    /// `a op b` (x87's numbers, as `fpu::arith_with`'s: 0 +, 1 −, 2 − the
    /// other way, 3 ·, 4 /, 5 / the other way).
    #[inline(always)]
    pub fn arith(op: u32, a: f64, b: f64) -> f64 {
        match op {
            0 => a + b,
            1 => a - b,
            2 => b - a,
            3 => a * b,
            4 => a / b,
            _ => b / a,
        }
    }
}

/// The x87's operations one by one, for where [`fast`] isn't ready: seldom
/// come to, so each a call, for the size of what calls them.
pub mod slow {
    use super::fpu::{self, Fpu};

    #[cold]
    #[inline(never)]
    pub fn push(f: &mut Fpu, v: f64) {
        f.push(v)
    }

    #[cold]
    #[inline(never)]
    pub fn load_st(f: &mut Fpu, i: u32) {
        fpu::load_st(f, i)
    }

    #[cold]
    #[inline(never)]
    pub fn store_st(f: &mut Fpu, i: u32, pop: bool) {
        fpu::store_st(f, i, pop)
    }

    #[cold]
    #[inline(never)]
    pub fn arith(f: &mut Fpu, op: u32, b: f64) {
        fpu::arith_with(f, op, 0, b, false)
    }

    /// ST(dst) = ST(dst) op ST(i).
    #[cold]
    #[inline(never)]
    pub fn arith_st(f: &mut Fpu, op: u32, dst: u32, i: u32, pop: bool) {
        let b = f.get(i);
        fpu::arith_with(f, op, dst, b, pop)
    }

    #[cold]
    #[inline(never)]
    pub fn compare(f: &mut Fpu, b: f64, pops: u32) {
        fpu::compare_with(f, b, pops)
    }

    #[cold]
    #[inline(never)]
    pub fn compare_st(f: &mut Fpu, i: u32, pops: u32) {
        let b = f.get(i);
        fpu::compare_with(f, b, pops)
    }

    #[cold]
    #[inline(never)]
    pub fn exchange(f: &mut Fpu, i: u32) {
        fpu::exchange(f, i)
    }

    #[cold]
    #[inline(never)]
    pub fn sign(f: &mut Fpu, abs: bool) {
        fpu::sign(f, abs)
    }

    /// `real`, then `fld` (what it's read as: `real`'s code).
    ///
    /// # Safety
    /// The guest's memory.
    #[cold]
    #[inline(never)]
    pub unsafe fn load(f: &mut Fpu, at: u32, code: u32) {
        f.push(unsafe { super::real(at, code) })
    }
}

#[cfg(test)]
mod tests {
    use super::fast;
    use super::fpu::{self, Fpu};

    /// xorshift: the values the same each run.
    fn numbers() -> impl FnMut() -> u64 {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        }
    }

    const EDGES: [u32; 18] = [0, 0x8000_0000, 1, 0x7F_FFFF, 0x80_0000, 0x80_0001, 0x7F7F_FFFF, 0x7F80_0000, 0xFF80_0000, 0x7FC0_0000, 0xFFC0_1234, 0x3F80_0000, 0xBF80_0000, 0x3F7F_FFFF, 0x3F00_0000, 0x0080_0000, 0x2000_0000, 0x1FFF_FFFF];

    /// The arithmetic on variables is the x87's of 53 bits, to nearest.
    #[test]
    fn arith() {
        let mut next = numbers();
        let slow = |op: u32, a: f64, b: f64| {
            let mut f = Fpu { cw: 0x27F, ..Fpu::default() };
            f.push(a);
            fpu::arith_with(&mut f, op, 0, b, false);
            f.st(0)
        };
        let mut one = |i: u32| -> f64 {
            let r = next();
            match i {
                // A float of any bits, an edge, one near the least, a double.
                0 => f32::from_bits(r as u32 | if r as u32 & 0x7FFF_FFFF > 0x7F80_0000 { 1 << 22 } else { 0 }) as f64,
                1 => f32::from_bits(EDGES[r as usize % EDGES.len()]) as f64,
                2 => f32::from_bits((r as u32 & 0x80FF_FFFF) | 0x1F80_0000) as f64,
                3 => f32::from_bits((r as u32 & 0x807F_FFFF) | 0x3F80_0000) as f64,
                _ => f64::from_bits(r),
            }
        };
        for i in 0..3_000_000u32 {
            let (a, b) = (one(i % 5), one(i / 5 % 5));
            let op = i / 25 % 6;
            let (x, y) = (slow(op, a, b), fast::arith(op, a, b));
            assert_eq!(x.to_bits(), y.to_bits(), "{op}: {a:e} {b:e}: {x:e}, {y:e}");
        }
    }

    /// `fist` as the control word rounds, at an integer's ends too.
    #[test]
    fn integers() {
        let mut next = numbers();
        let near = [0.5, 1.5, 2.5, -0.5, -1.5, 32767.4, 32767.5, -32768.5, 2147483647.4, 2147483647.5, -2147483648.5, 9.3e18, -9.3e18, 1e300, f64::NAN, f64::INFINITY, -0.0, 4503599627370495.5, 1125899906842623.5];
        for i in 0..1_000_000usize {
            let v = if i % 2 == 0 { near[i / 2 % near.len()] } else { (next() as i64 >> (next() % 64)) as f64 / 8.0 };
            for rc in 0..4u16 {
                let f = Fpu { cw: 0x7F | rc << 10, ..Fpu::default() };
                for code in [2, 4, 8] {
                    let mask = if code == 8 { u64::MAX } else { (1 << (code * 8)) - 1 };
                    assert_eq!(fpu::to_int(&f, v, code * 8, false) & mask, fast::integer(&f, code, v) & mask, "{v} {rc} {code}");
                }
            }
        }
    }
}
