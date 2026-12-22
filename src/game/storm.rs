//! Storm.dll's string functions (1.26a, by ordinal: SStrCopy #501, SStrLen
//! #506, SStrCmp #508, SStrCmpI #509, SStrPrintf #578, SStrToFloat #574,
//! SStrToInt #575, SStrToUnsigned #576, SStrToInt64 #577, SStrPack #503, SStrTokenize #504, SStrChr #569/#571,
//! SStrChrR #570/#572, SStrLower #579, SStrHash64 #580)
//! in Rust. The first five are a
//! check of its pointers around the C library's function (strncmp,
//! _strnicmp, _vsnprintf ... ours already, `win/msvcr80.rs`): the game
//! calls them millions of times as a map loads (its tables' names compared,
//! copied, made), and each was Storm's code emulated and the library's
//! called from it. A null pointer (Storm's error, SErrSetLastError) is
//! left to the original. SStrToFloat and SStrToInt are Storm's own
//! (below): the numbers Game.dll reads most (its tables' cells); SStrPack
//! and SStrTokenize too.

use super::Replacement;
use crate::cpu::{Call, Cpu};
use super::softfloat::Floats;
use crate::cpu::emu::fpu::{self, Fpu};
use crate::win::msvcr80::{bytes, cmp_at, put_bytes, with_format};
use crate::win::x87;
use crate::mem;

fn original(c: &mut Call, name: &str, args: &[u32]) -> u64 {
    let f = super::original_of(name).expect("the original's way");
    c.cpu.call(f, args) as u64
}

fn cmp(c: &mut Call) -> u64 {
    let (a, b, n) = (c.arg(0), c.arg(1), c.arg(2));
    if a == 0 || b == 0 {
        // Storm's: error 0x57, the pointers' difference.
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return a.wrapping_sub(b) as u64;
    }
    cmp_at(a, b, n as usize, false) as u32 as u64
}

fn cmp_i(c: &mut Call) -> u64 {
    let (a, b, n) = (c.arg(0), c.arg(1), c.arg(2));
    if a == 0 || b == 0 {
        // Storm's: error 0x57, the pointers' difference.
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return a.wrapping_sub(b) as u64;
    }
    cmp_at(a, b, n as usize, true) as u32 as u64
}

/// At most `max - 1` characters and a NUL: the characters copied.
fn copy(c: &mut Call) -> u64 {
    let (dst, src, max) = (c.arg(0), c.arg(1), c.arg(2));
    if dst == 0 || src == 0 {
        // Storm's: error 0x57, nothing copied.
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    if max == 0 {
        return 0;
    }
    let s = bytes(src);
    let n = s.len().min(max as usize - 1);
    put_bytes(dst, &s[..n]);
    n as u64
}

fn len(c: &mut Call) -> u64 {
    let s = c.arg(0);
    if s == 0 {
        // Storm's: error 0x57, 0.
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    bytes(s).len() as u64
}

/// Storm's own formatter instead of the C library's when this is set.
const OWN_PRINTF: u32 = 0x1505_7718;

/// `SStrPrintf(dst, max, format, ...)`: at most `max - 1` characters and a
/// NUL (all of them for 0x7fffffff); the characters written.
fn printf(c: &mut Call) -> u64 {
    let (dst, max, fmt) = (c.arg(0), c.arg(1), c.arg(2));
    if dst == 0 || fmt == 0 {
        // Storm's: error 0x57, 0.
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    if unsafe { mem::read_u32(OWN_PRINTF) } != 0 {
        // The original, its variable arguments passed on (16 words: more
        // than the game's formats take).
        let mut args = vec![dst, max, fmt];
        args.extend((0..16).map(|i| c.arg(3 + i)));
        return original(c, PRINTF.name, &args);
    }
    if max == 0 {
        return 0;
    }
    with_format(bytes(fmt), c.esp + 16, |s| {
        let n = if max == 0x7FFF_FFFF { s.len() } else { s.len().min(max as usize - 1) };
        put_bytes(dst, &s[..n]);
        n as u64
    })
}

/// Ours and Storm's on the same strings (sizes, cases, lengths cut).
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    if unsafe { mem::read_u32(OWN_PRINTF) } != 0 {
        return Err("Storm's own formatter is on".into());
    }
    let page = mem::map(0, 0x3000, false).map_err(|e| e.to_string())?;
    let (a, b, d) = (page, page + 0x400, page + 0x800);
    let words: [&[u8]; 8] = [b"", b"a", b"Ab", b"aB", b"Profile", b"profile", b"Units\\UnitData.slk", b"units\\unitdata.SLK"];
    let mut n = 0;
    let put = |at: u32, s: &[u8]| unsafe {
        mem::write(at, s);
        mem::write(at + s.len() as u32, &[0]);
    };
    for x in words {
        for y in words {
            put(a, x);
            put(b, y);
            for max in [0u32, 1, 2, 3, 5, 0x7FFF_FFFF] {
                for (name, at, ours) in [("SStrCmp", CMP.at, cmp_at(a, b, max as usize, false)), ("SStrCmpI", CMP_I.at, cmp_at(a, b, max as usize, true))] {
                    let theirs = cpu.call(at, &[a, b, max]) as i32;
                    if theirs.signum() != ours.signum() {
                        return Err(format!("{name}({:?}, {:?}, {max}): Storm's {theirs}, ours {ours}", String::from_utf8_lossy(x), String::from_utf8_lossy(y)));
                    }
                    n += 1;
                }
                // SStrCopy: Storm's, then ours on the same.
                unsafe { mem::write(d, &[0xAA; 64]) };
                let theirs = cpu.call(COPY.at, &[d, a, max.min(64)]);
                let t = unsafe { mem::slice(d, 64) }.to_vec();
                unsafe { mem::write(d, &[0xAA; 64]) };
                let s = bytes(a);
                let ours = if max == 0 { 0 } else { s.len().min(max.min(64) as usize - 1) };
                if max != 0 {
                    put_bytes(d, &s[..ours]);
                }
                let o = unsafe { mem::slice(d, 64) }.to_vec();
                if theirs as usize != ours || t != o {
                    return Err(format!("SStrCopy({:?}, {max}): Storm's {theirs} {t:x?}, ours {ours} {o:x?}", String::from_utf8_lossy(x)));
                }
                n += 1;
            }
        }
    }
    let r = nulls(cpu, page);
    mem::unmap(page);
    Ok(n + r?)
}

/// The string functions given null pointers (each that can be, alone and
/// together; SStrTokenize's null `*s`, whitespace, buffer with a size),
/// Storm's and ours: what's returned and Storm's error the same. Not
/// SStrLower/SStrUpper's (both give it to the C library's) nor a null `s`
/// of SStrTokenize's (both read through it).
fn nulls(cpu: &mut dyn Cpu, page: u32) -> Result<usize, String> {
    let (a, d, fmt, white, sp, spz) = (page + 0x1000, page + 0x1100, page + 0x1200, page + 0x1300, page + 0x1400, page + 0x1404);
    unsafe {
        mem::write(a, b"word\0");
        mem::write(fmt, b"%d\0");
        mem::write(white, b" \0");
        mem::write_u32(sp, a);
        mem::write_u32(spz, 0);
    }
    let cases: &[(&str, &[u32])] = &[
        ("SStrCmp", &[0, a, 5]), ("SStrCmp", &[a, 0, 5]), ("SStrCmp", &[0, 0, 5]),
        ("SStrCmpI", &[0, a, 5]), ("SStrCmpI", &[a, 0, 5]), ("SStrCmpI", &[0, 0, 5]),
        ("SStrCopy", &[0, a, 5]), ("SStrCopy", &[d, 0, 5]), ("SStrCopy", &[0, 0, 0]),
        ("SStrLen", &[0]),
        ("SStrPack", &[0, a, 5]), ("SStrPack", &[d, 0, 5]),
        ("SStrToInt", &[0]), ("SStrToUnsigned", &[0]), ("SStrToFloat", &[0]),
        ("SStrPrintf", &[0, 5, fmt, 7]), ("SStrPrintf", &[d, 5, 0, 7]),
        ("SStrVPrintf", &[0, 5, fmt, 0]), ("SStrVPrintf", &[d, 5, 0, 0]),
        ("SStrTokenize", &[spz, d, 5, white, 0]), ("SStrTokenize", &[sp, d, 5, 0, 0]), ("SStrTokenize", &[sp, 0, 5, white, 0]),
        ("SStrToInt64", &[0]), ("SStrHash", &[0, 0, 0]), ("SStrHash", &[0, 1, 7]), ("SStrHash64", &[0, 0, 0, 0]), ("SStrHash64", &[0, 1, 7, 9]),
    ];
    for (name, args) in cases {
        let original = super::original_of(name).ok_or("no original")?;
        super::sfile_error_set(0xDEAD);
        let theirs = (cpu.call(original, args), super::sfile_error());
        if *name == "SStrToFloat" {
            x87::pop();
        }
        super::sfile_error_set(0xDEAD);
        let ours = (super::call_ours(cpu, name, args).ok_or("no replacement")?, super::sfile_error());
        if *name == "SStrToFloat" {
            x87::pop();
        }
        if theirs != ours {
            return Err(format!("{name}{args:x?}: Storm's {:#x} error {:#x}, ours {:#x} error {:#x}", theirs.0, theirs.1, ours.0, ours.1));
        }
    }
    // The fastcall ones (ECX, EDX).
    let fast: &[(&Replacement, u32, u32)] = &[(&CHR, 0, 0x41), (&CHR_R, 0, 0x41), (&STR, 0, a), (&STR, a, 0), (&STR, 0, 0), (&STR_I, 0, a), (&STR_I, a, 0), (&STR_I, 0, 0)];
    for (r, ecx, edx) in fast {
        let original = super::original_of(r.name).ok_or("no original")?;
        super::sfile_error_set(0xDEAD);
        let theirs = (crate::hook::call_fast(cpu, original, *ecx, *edx, &[]), super::sfile_error());
        super::sfile_error_set(0xDEAD);
        let ours = (super::with_on(r.name, || crate::hook::call_fast(cpu, r.at, *ecx, *edx, &[])), super::sfile_error());
        if theirs != ours {
            return Err(format!("{}({ecx:#x}, {edx:#x}): Storm's {:#x} error {:#x}, ours {:#x} error {:#x}", r.name, theirs.0, theirs.1, ours.0, ours.1));
        }
    }
    Ok(cases.len() + fast.len())
}

/// A digit as Storm takes it: the character signed, less '0', unsigned
/// below 10.
fn digit(c: u8) -> u32 {
    (c as i8 as i32 - 0x30) as u32
}

/// `SStrToInt(s)`: a '-', then the digits (wrapping at 32 bits); 0 when
/// none.
fn parse_int(s: &[u8]) -> u32 {
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    let neg = at(0) == b'-';
    let mut i = neg as usize;
    let mut v = 0u32;
    while digit(at(i)) < 10 {
        v = v.wrapping_mul(10).wrapping_add(digit(at(i)));
        i += 1;
    }
    if neg { v.wrapping_neg() } else { v }
}

/// `SStrToUnsigned(s)` (#576): the digits (wrapping at 32 bits), no
/// sign; 0 when none.
fn parse_unsigned(s: &[u8]) -> u32 {
    let mut v = 0u32;
    for &c in s.iter().take_while(|&&c| digit(c) < 10) {
        v = v.wrapping_mul(10).wrapping_add(digit(c));
    }
    v
}

fn to_unsigned(c: &mut Call) -> u64 {
    let s = c.arg(0);
    if s == 0 {
        // Storm's: error 0x57, 0.
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    parse_unsigned(&bytes(s)) as u64
}

/// SStrToUnsigned's: SStrToInt's 100,000 strings (signs, digits past 32
/// bits, bytes over 0x7F, none), and Storm's own.
fn check_to_unsigned(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let original = super::original_of(TO_UNSIGNED.name).ok_or("no original")?;
    let mut fl = Floats(0x5EED_0576_0000_0001);
    let mut r = Ok(0);
    for i in 0..100_000 {
        let mut s = number_text(&mut fl, i);
        if i % 7 == 0 {
            s.retain(|&c| c != b'-');
        }
        unsafe {
            mem::write(page, &s);
            mem::write(page + s.len() as u32, &[0]);
        }
        let theirs = cpu.call(original, &[page]);
        let ours = parse_unsigned(&s);
        if theirs != ours {
            r = Err(format!("SStrToUnsigned({:?}): Storm's {theirs}, ours {ours}", String::from_utf8_lossy(&s)));
            break;
        }
        r = Ok(i + 1);
    }
    mem::unmap(page);
    r
}

fn to_int(c: &mut Call) -> u64 {
    let s = c.arg(0);
    if s == 0 {
        // Storm's: error 0x57, 0.
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    parse_int(&bytes(s)) as u64
}

/// The x87's arithmetic, rounded as the guest's control word says (the
/// emulator's: the x87's own in the precisions the game runs in).
struct X87(Fpu);

impl X87 {
    fn new() -> Self {
        let mut f = Fpu::default();
        f.cw = x87::cw();
        Self(f)
    }

    /// `a op b`, `op` as [`fpu::arith_with`] numbers it.
    fn op(&mut self, op: u32, a: f64, b: f64) -> f64 {
        self.0.push(a);
        fpu::arith_with(&mut self.0, op, 0, b, false);
        self.0.pop()
    }

    fn add(&mut self, a: f64, b: f64) -> f64 {
        self.op(0, a, b)
    }

    fn mul(&mut self, a: f64, b: f64) -> f64 {
        self.op(3, a, b)
    }

    fn div(&mut self, a: f64, b: f64) -> f64 {
        self.op(4, a, b)
    }

    /// `base` to the `n`th, as Storm's loops take it: squares of the base
    /// multiplied in by the bits of |n|, then 1 over that for n < 0.
    fn pow(&mut self, base: f64, n: i32) -> f64 {
        let mut k = n.unsigned_abs();
        let (mut r, mut p) = (1.0, base);
        loop {
            if k & 1 != 0 {
                r = self.mul(r, p);
            }
            k >>= 1;
            if k == 0 {
                break;
            }
            p = self.mul(p, p);
        }
        if n < 0 { self.div(1.0, r) } else { r }
    }

    /// An int as `fild` takes it, 2^32 added when negative (Storm's
    /// unsigned).
    fn unsigned(&mut self, v: u32) -> f64 {
        let f = v as i32 as f64;
        if (v as i32) < 0 { self.add(f, rd_f64(TWO_32)) } else { f }
    }
}

/// Storm's 10.0 and 2^32 (doubles), and its table of a fraction's digits
/// (20 places of 10 doubles: digit d at place k is d / 10^(k+1), made when
/// Storm starts).
const TEN: u32 = 0x1504_3F88;
const TWO_32: u32 = 0x1504_3F90;
const FRACTIONS: u32 = 0x1505_77D0;

fn rd_f64(at: u32) -> f64 {
    f64::from_bits(unsafe { mem::read_u32(at) } as u64 | (unsafe { mem::read_u32(at + 4) } as u64) << 32)
}

/// `SStrToFloat(s)`: a '-'; digits, taken 32 bits at a time (a part of
/// 0x19999999 or more is put into the whole, which is multiplied by 10 to
/// the digits since the last); a '.' and digits, each the table's (from
/// the 21st, 10 to its place times it); 'e' or 'E', a '+', SStrToInt's
/// power of 10. Every step on the x87 as Storm's code takes it; the
/// result stored to a float (a float's bits).
fn parse_float(x: &mut X87, s: &[u8]) -> u32 {
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    let ten = rd_f64(TEN);
    let neg = at(0) == b'-';
    let mut i = neg as usize;
    let mut part = 0;
    let mut whole = 0.0;
    let mut mark = i;
    if digit(at(i)) < 10 {
        part = digit(at(i));
        i += 1;
        while digit(at(i)) < 10 {
            part = digit(at(i)).wrapping_add(part.wrapping_mul(10));
            i += 1;
            if part >= 0x1999_9999 {
                let r = x.pow(ten, (i - mark) as i32);
                whole = x.mul(whole, r);
                let p = x.unsigned(part);
                whole = x.add(whole, p);
                part = 0;
                mark = i;
            }
        }
    }
    let mut v = if whole == 0.0 {
        x.unsigned(part)
    } else {
        let r = x.pow(ten, (i - mark) as i32);
        let w = x.mul(r, whole);
        let p = x.unsigned(part);
        x.add(w, p)
    };
    if at(i) == b'.' {
        i += 1;
        let mut d = digit(at(i));
        if d < 10 {
            let mut place = 0u32;
            loop {
                i += 1;
                let t = if place < 20 {
                    rd_f64(FRACTIONS + 8 * (10 * place + d))
                } else {
                    let r = x.pow(ten, -(place as i32) - 1);
                    x.mul(r, d as f64)
                };
                d = digit(at(i));
                v = x.add(v, t);
                place += 1;
                if d >= 10 {
                    break;
                }
            }
        }
    }
    if matches!(at(i), b'e' | b'E') {
        i += 1;
        if at(i) == b'+' {
            i += 1;
        }
        let n = parse_int(s.get(i..).unwrap_or(&[])) as i32;
        let r = x.pow(ten, n);
        v = x.mul(r, v);
    }
    x.0.to_f32(if neg { -v } else { v })
}

/// The result on the x87's stack (a float loaded), as Storm leaves it.
fn to_float(c: &mut Call) -> u64 {
    let s = c.arg(0);
    if s == 0 {
        // Storm's: error 0x57, 0.0 loaded.
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        x87::push(0.0);
        return 0;
    }
    let v = parse_float(&mut X87::new(), &bytes(s));
    x87::push(f32::from_bits(v) as f64);
    0
}

/// Storm's 0.5 (a double): added before a power of 10 is made an int.
const HALF: u32 = 0x1504_3F98;

/// MSVC's `_ftol2` (0x15038796): a double truncated to 64 bits; NaN or
/// out of range its "indefinite", 0x8000000000000000.
fn ftol(v: f64) -> u64 {
    if v.is_nan() || v >= 9_223_372_036_854_775_808.0 || v < -9_223_372_036_854_775_808.0 { 1 << 63 } else { v.trunc() as i64 as u64 }
}

/// `SStrToInt64(s)` (#577, 0x15035460): a '-'; digits, taken 32 bits at
/// a time (a part of 0x19999999 or more is put into the whole: the whole
/// times 10 to the digits since the last, that power on the x87 with 0.5
/// added and truncated (`_ftol2`), 64 bits wrapping, the part added);
/// at the end the same with the part left, unless the whole is 0 (then
/// the part alone). Negated for the '-'.
fn parse_int64(x: &mut X87, s: &[u8]) -> u64 {
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    let (ten, half) = (rd_f64(TEN), rd_f64(HALF));
    let neg = at(0) == b'-';
    let mut i = neg as usize;
    let (mut part, mut whole, mut mark) = (0u32, 0u64, i);
    let power = |x: &mut X87, n: usize| {
        let r = x.pow(ten, n as i32);
        ftol(x.add(r, half))
    };
    if digit(at(i)) < 10 {
        part = digit(at(i));
        i += 1;
        while digit(at(i)) < 10 {
            part = digit(at(i)).wrapping_add(part.wrapping_mul(10));
            i += 1;
            if part >= 0x1999_9999 {
                whole = power(x, i - mark).wrapping_mul(whole).wrapping_add(part as u64);
                part = 0;
                mark = i;
            }
        }
    }
    let v = if whole == 0 { part as u64 } else { power(x, i - mark).wrapping_mul(whole).wrapping_add(part as u64) };
    if neg { v.wrapping_neg() } else { v }
}

/// EDX:EAX. A null string: Storm's error 0x57, 0.
fn to_int64(c: &mut Call) -> u64 {
    let s = c.arg(0);
    if s == 0 {
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    parse_int64(&mut X87::new(), &bytes(s))
}

/// Ours and Storm's on the same strings (`number_text`'s, and runs of
/// digits up to 60 long: zeros, a part of 0x19999999 and more, past 64
/// bits) in four control words (24 and 53 bits' precision, rounding to
/// nearest, down, to zero): EDX:EAX.
fn check_to_int64(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let original = super::original_of(TO_INT64.name).ok_or("no original")?;
    let mut fl = Floats(0x5EED_0577_0000_0001);
    let saved = x87::cw();
    let mut n = 0;
    let mut r = Ok(());
    'all: for i in 0..50_000 {
        let s = if i % 3 == 0 {
            let mut s = if fl.bits() % 3 == 0 { b"-".to_vec() } else { Vec::new() };
            let zeros = fl.bits() % 12;
            s.extend((0..zeros).map(|_| b'0'));
            let len = fl.bits() % 50;
            s.extend((0..len).map(|_| b"0123456789000999"[fl.bits() as usize % 16]));
            if fl.bits() % 4 == 0 {
                s.push(b'x');
            }
            s
        } else {
            number_text(&mut fl, i)
        };
        unsafe {
            mem::write(page, &s);
            mem::write(page + s.len() as u32, &[0]);
        }
        for cw in [0x027F, 0x007F, 0x067F, 0x0C7F] {
            x87::set_cw(cw);
            let (a, d) = crate::hook::call_regs_edx(cpu, original, crate::hook::Regs32::default(), &[page]);
            let theirs = a as u64 | (d as u64) << 32;
            let ours = parse_int64(&mut X87::new(), &s);
            if theirs != ours {
                r = Err(format!("SStrToInt64({:?}) at {cw:#06x}: Storm's {theirs:#x}, ours {ours:#x}", String::from_utf8_lossy(&s)));
                break 'all;
            }
            n += 1;
        }
    }
    x87::set_cw(saved);
    mem::unmap(page);
    r.map(|()| n)
}

/// Numbers as the game's tables and scripts have them, and anything: signs,
/// points, exponents, too many digits (past 32 bits, past the table's 20
/// places), characters of 128 and up.
fn number_text(fl: &mut Floats, i: usize) -> Vec<u8> {
    let digits = |fl: &mut Floats, n: u32| (0..fl.bits() % n).map(|_| b'0' + (fl.bits() % 10) as u8).collect::<Vec<u8>>();
    match i % 6 {
        0 | 1 => {
            let mut s = Vec::new();
            if fl.bits() % 3 == 0 {
                s.push(b'-');
            }
            s.extend(digits(fl, if i % 6 == 0 { 8 } else { 40 }));
            if fl.bits() % 2 == 0 {
                s.push(b'.');
                s.extend(digits(fl, if i % 6 == 0 { 8 } else { 30 }));
            }
            if fl.bits() % 4 == 0 {
                s.push(if fl.bits() % 2 == 0 { b'e' } else { b'E' });
                s.extend(match fl.bits() % 3 {
                    0 => &b"-"[..],
                    1 => b"+",
                    _ => b"",
                });
                s.extend(digits(fl, 5));
            }
            s
        }
        2 => format!("{}", f32::from_bits(fl.bits())).into_bytes(),
        3 => format!("{}", fl.bits() as i32).into_bytes(),
        4 => {
            let pick = b"0123456789.-+eE ";
            (0..fl.bits() % 20).map(|_| pick[(fl.bits() as usize) % pick.len()]).collect()
        }
        _ => (0..fl.bits() % 12).map(|_| (fl.bits() % 255 + 1) as u8).collect(),
    }
}

/// Ours and Storm's on the same strings; SStrToFloat's in four control
/// words (24 and 53 bits' precision, rounding to nearest, down, to zero).
fn check_numbers(cpu: &mut dyn Cpu, float: bool) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x5EED_0574_0575_0001 ^ float as u64);
    let saved = x87::cw();
    let mut n = 0;
    let mut r = Ok(());
    'all: for i in 0..100_000 {
        let s = number_text(&mut fl, i);
        unsafe {
            mem::write(page, &s);
            mem::write(page + s.len() as u32, &[0]);
        }
        if !float {
            let theirs = cpu.call(TO_INT.at, &[page]);
            let ours = parse_int(&s);
            if theirs != ours {
                r = Err(format!("SStrToInt({:?}): Storm's {theirs}, ours {ours}", String::from_utf8_lossy(&s)));
                break;
            }
            n += 1;
            continue;
        }
        for cw in [0x027F, 0x007F, 0x067F, 0x0C7F] {
            x87::set_cw(cw);
            cpu.call(TO_FLOAT.at, &[page]);
            let theirs = (x87::peek() as f32).to_bits();
            x87::pop();
            let ours = parse_float(&mut X87::new(), &s);
            if theirs != ours {
                r = Err(format!("SStrToFloat({:?}) at {cw:#06x}: Storm's {theirs:#010x}, ours {ours:#010x}", String::from_utf8_lossy(&s)));
                break 'all;
            }
            n += 1;
        }
    }
    x87::set_cw(saved);
    mem::unmap(page);
    r.map(|()| n)
}

fn check_to_int(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_numbers(cpu, false)
}

fn check_to_float(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_numbers(cpu, true)
}

fn rb(at: u32) -> u8 {
    unsafe { mem::slice(at, 1)[0] }
}

fn wb(at: u32, v: u8) {
    unsafe { mem::write(at, &[v]) }
}

/// Where SStrPack's word scan leaves its mask when a word it took for one
/// with a NUL has none (a byte of 0x80 or more): written as Storm does.
const PACK_MASK: u32 = 0x1505_77CC;

/// One word of SStrPack's scan (MSVC's strlen trick): the word, the mask
/// (non-zero: a NUL may be in it), `edi` carried from word to word.
fn pack_word(at: u32, edi: &mut u32) -> (u32, u32) {
    let w = unsafe { mem::read_u32(at) };
    *edi = edi.wrapping_sub(w);
    let m = w.wrapping_add(0x7EFE_FEFF) ^ *edi;
    *edi |= w;
    (w, m & 0x8101_0101)
}

/// `SStrPack(dst, src, max)`: `src` put after `dst`'s characters, the
/// whole no more than `max - 1` and a NUL (a NUL put at `max - 1` first,
/// the string cut there; 0x7fffffff: no bound); the length. Storm's code
/// step by step: its word reads and writes, the mask it leaves.
fn pack_at(dst: u32, src: u32, max: u32) -> u32 {
    let mut edi = u32::MAX;
    let mut ebp = dst.wrapping_add(max).wrapping_sub(1);
    if max != 0x7FFF_FFFF {
        wb(ebp, 0);
    }
    // dst's length: bytes to a word's start, then words.
    let mut eax = dst;
    let mut end = false;
    while eax & 3 != 0 {
        if rb(eax) == 0 {
            end = true;
            break;
        }
        eax = eax.wrapping_add(1);
    }
    while !end {
        let (w, m) = pack_word(eax, &mut edi);
        eax = eax.wrapping_add(4);
        if m == 0 {
            continue;
        }
        end = true;
        if w & 0xFF == 0 {
            eax = eax.wrapping_sub(4);
        } else if w & 0xFF00 == 0 {
            eax = eax.wrapping_sub(3);
        } else if w & 0xFF_0000 == 0 {
            eax = eax.wrapping_sub(2);
        } else if w & 0xFF00_0000 == 0 {
            eax = eax.wrapping_sub(1);
        } else {
            unsafe { mem::write_u32(PACK_MASK, m) };
            end = false;
        }
    }
    // From here `eax` counts from the end (`ebp`): what's left, negative.
    let ret = |eax: u32, ebp: u32| eax.wrapping_add(ebp).wrapping_sub(dst);
    let mut eax = eax.wrapping_sub(ebp);
    let mut edx = src;
    while edx & 3 != 0 && eax != 0 {
        let c = rb(edx);
        edx = edx.wrapping_add(1);
        wb(eax.wrapping_add(ebp), c);
        if c == 0 {
            return ret(eax, ebp);
        }
        eax = eax.wrapping_add(1);
    }
    eax = eax.wrapping_add(3);
    // Words while four fit; `tail`: the rest byte by byte (`ebp` as it was).
    let tail = 'words: {
        if (eax as i32) >= 0 {
            break 'words false;
        }
        ebp = ebp.wrapping_sub(3);
        let (mut w, mut m) = pack_word(edx, &mut edi);
        edx = edx.wrapping_add(4);
        while m == 0 {
            eax = eax.wrapping_add(4);
            unsafe { mem::write_u32(eax.wrapping_add(ebp).wrapping_sub(4), w) };
            if (eax as i32) >= 0 {
                break 'words true;
            }
            (w, m) = pack_word(edx, &mut edi);
            edx = edx.wrapping_add(4);
        }
        // A NUL, maybe: the word's bytes looked at, words from here on so.
        loop {
            let at = eax.wrapping_add(ebp);
            if w & 0xFF == 0 {
                wb(at, 0);
                return ret(eax, ebp);
            }
            if w & 0xFF00 == 0 {
                unsafe { mem::write(at, &(w as u16).to_le_bytes()) };
                return ret(eax.wrapping_add(1), ebp);
            }
            if w & 0xFF_0000 == 0 {
                unsafe { mem::write(at, &(w as u16).to_le_bytes()) };
                wb(at.wrapping_add(2), 0);
                return ret(eax.wrapping_add(2), ebp);
            }
            unsafe { mem::write_u32(at, w) };
            if w & 0xFF00_0000 == 0 {
                return ret(eax.wrapping_add(3), ebp);
            }
            eax = eax.wrapping_add(4);
            unsafe { mem::write_u32(PACK_MASK, m) };
            if (eax as i32) >= 0 {
                break 'words true;
            }
            w = unsafe { mem::read_u32(edx) };
            edx = edx.wrapping_add(4);
        }
    };
    if tail {
        ebp = ebp.wrapping_add(3);
    }
    eax = eax.wrapping_sub(3);
    while eax != 0 {
        let c = rb(edx);
        edx = edx.wrapping_add(1);
        wb(eax.wrapping_add(ebp), c);
        if c == 0 {
            return ret(eax, ebp);
        }
        eax = eax.wrapping_add(1);
    }
    wb(ebp, 0);
    ret(eax, ebp)
}

fn pack(c: &mut Call) -> u64 {
    let (dst, src, max) = (c.arg(0), c.arg(1), c.arg(2));
    if dst == 0 || src == 0 {
        // Storm's: error 0x57, 0.
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    if max == 0 {
        return 0;
    }
    pack_at(dst, src, max) as u64
}

/// Whether `c` is one of the NUL-ended characters at `set`.
fn in_set(set: u32, c: u8) -> bool {
    let mut at = set;
    loop {
        match rb(at) {
            0 => return false,
            x if x == c => return true,
            _ => at = at.wrapping_add(1),
        }
    }
}

/// `SStrTokenize(&s, buffer, size, whitespace, quoted)`: the whitespace at
/// `s` skipped, then a token's characters into `buffer` (no more than
/// `size - 1`, a NUL after when it fits) to the next whitespace (passed
/// over); `s` moved on. With '"' among the whitespace a quote begins and
/// ends a token that keeps its whitespace (a quote after a token's first
/// characters ends it, left for the next); `*quoted` (when given) whether
/// one was. A null `*s`, `whitespace` or `buffer` (with a size): Storm's
/// error 0x57, EAX what SErrSetLastError left (a null `s` read first: a
/// fault). EAX `quoted`, as Storm leaves it.
fn tokenize(c: &mut Call) -> u64 {
    let a = c.args();
    match tokenize_at(a[0], a[1], a[2], a[3], a[4]) {
        Some(eax) => eax as u64,
        None if a[0] != 0 => c.cpu.call(SET_LAST_ERROR, &[0x57]) as u64,
        // A null `s`: Storm reads `*s` first (a fault).
        None => super::fault_read(c.cpu, 0) as u64,
    }
}

/// [`tokenize`]'s work; none for Storm's errors.
fn tokenize_at(sp: u32, buffer: u32, size: u32, white: u32, quoted: u32) -> Option<u32> {
    if sp == 0 || unsafe { mem::read_u32(sp) } == 0 || white == 0 || (buffer == 0 && size != 0) {
        return None;
    }
    let quotes = in_set(white, b'"');
    let mut s = unsafe { mem::read_u32(sp) };
    let (mut inside, mut was) = (false, false);
    loop {
        let ch = rb(s);
        if ch == 0 || !in_set(white, ch) {
            break;
        }
        if quotes && ch == b'"' {
            inside = true;
            was = true;
            s = s.wrapping_add(1);
            break;
        }
        s = s.wrapping_add(1);
    }
    let mut n = 0u32;
    loop {
        let ch = rb(s);
        if ch == 0 {
            break;
        }
        if quotes && ch == b'"' {
            if n != 0 && !inside {
                break;
            }
            s = s.wrapping_add(1);
            was = true;
            inside = !inside;
            if !inside {
                break;
            }
            continue;
        }
        if !inside && in_set(white, ch) {
            s = s.wrapping_add(1);
            break;
        }
        if n.wrapping_add(1) < size {
            wb(buffer.wrapping_add(n), ch);
            n += 1;
        }
        s = s.wrapping_add(1);
    }
    if n < size {
        wb(buffer.wrapping_add(n), 0);
    }
    unsafe { mem::write_u32(sp, s) };
    if quoted != 0 {
        unsafe { mem::write_u32(quoted, was as u32) };
    }
    Some(quoted)
}

/// Characters for SStrPack and SStrTokenize: letters, whitespace, quotes,
/// and any (0x80 and up: words SStrPack's scan takes for ones with a NUL).
fn chars(fl: &mut Floats, most: u32, pick: &[u8]) -> Vec<u8> {
    let n = fl.bits() % most;
    (0..n)
        .map(|_| if pick.is_empty() { (fl.bits() % 255 + 1) as u8 } else { pick[fl.bits() as usize % pick.len()] })
        .collect()
}

const PICKS: [&[u8]; 4] = [b"abcXYZ", b"ab \t,\"", b"\x80\xFFa\x7F", b""];

/// Ours and Storm's on the same strings at every alignment: the length,
/// the page's bytes, the mask left.
fn check_pack(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x5EED_0503_0000_0001);
    let mut r = Ok(100_000);
    for i in 0..100_000usize {
        let a = chars(&mut fl, 40, PICKS[i % 4]);
        let b = chars(&mut fl, 40, PICKS[(i / 4) % 4]);
        let dst = page + 0x100 + fl.bits() % 4;
        let src = page + 0x1000 + fl.bits() % 4;
        let max = match fl.bits() % 4 {
            0 => fl.bits() % 8,
            1 => fl.bits() % 90,
            2 => (a.len() + b.len()) as u32 + 1 - fl.bits() % 3,
            _ => 0x7FFF_FFFF,
        };
        let mask = fl.bits();
        let set = || unsafe {
            mem::write(page, &[0xAA; 0x2000]);
            mem::write(dst, &a);
            mem::write(dst + a.len() as u32, &[0]);
            mem::write(src, &b);
            mem::write(src + b.len() as u32, &[0]);
            mem::write_u32(PACK_MASK, mask);
        };
        set();
        let theirs = cpu.call(PACK.at, &[dst, src, max]);
        let t = (unsafe { mem::slice(page, 0x2000) }.to_vec(), unsafe { mem::read_u32(PACK_MASK) });
        set();
        let ours = if max == 0 { 0 } else { pack_at(dst, src, max) };
        let o = (unsafe { mem::slice(page, 0x2000) }.to_vec(), unsafe { mem::read_u32(PACK_MASK) });
        if theirs != ours || t != o {
            let at = t.0.iter().zip(&o.0).position(|(x, y)| x != y);
            r = Err(format!("SStrPack({:x?}, {:x?}, {max:#x}) at {dst:#x}, {src:#x}: Storm's {theirs} (mask {:#x}), ours {ours} (mask {:#x}); bytes differ at {at:?}", a, b, t.1, o.1));
            break;
        }
    }
    unsafe { mem::write_u32(PACK_MASK, 0) };
    mem::unmap(page);
    r
}

/// Ours and Storm's on the same strings, token after token: EAX, the
/// buffer, the string's place, `quoted`.
fn check_tokenize(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x5EED_0504_0000_0001);
    let whites: [&[u8]; 6] = [b" ", b" \t", b" ,\"", b"\"", b",;", b""];
    let (sp, buffer, quoted, white, text) = (page, page + 0x10, page + 0x8, page + 0x100, page + 0x200);
    let mut n = 0;
    let mut r = Ok(());
    'all: for i in 0..20_000usize {
        let s = chars(&mut fl, 40, [&b"ab \t,\";"[..], b"a \"", b"\x80\xFFa \"", b""][i % 4]);
        let w = whites[i % 6];
        let size = match fl.bits() % 3 {
            0 => fl.bits() % 6,
            1 => fl.bits() % 50,
            _ => 0x100,
        };
        let buf = if size == 0 && fl.bits() % 2 == 0 { 0 } else { buffer };
        let q = if fl.bits() % 4 == 0 { 0 } else { quoted };
        unsafe {
            mem::write(page, &[0xAA; 0x1000]);
            mem::write(white, w);
            mem::write(white + w.len() as u32, &[0]);
            mem::write(text, &s);
            mem::write(text + s.len() as u32, &[0]);
            mem::write_u32(sp, text);
        }
        // Token after token to the string's end (and once past it).
        for _ in 0..=s.len() {
            let before = unsafe { mem::slice(page, 0x1000) }.to_vec();
            let theirs = cpu.call(TOKENIZE.at, &[sp, buf, size, white, q]);
            let t = unsafe { mem::slice(page, 0x1000) }.to_vec();
            unsafe { mem::write(page, &before) };
            let ours = tokenize_at(sp, buf, size, white, q);
            n += 1;
            let o = unsafe { mem::slice(page, 0x1000) }.to_vec();
            if t != o || Some(theirs) != ours {
                let at = t.iter().zip(&o).position(|(x, y)| x != y);
                r = Err(format!("SStrTokenize({:?}, {size}, {:?}): Storm's EAX {theirs:#x}, ours {ours:x?}; bytes differ at {at:?}", String::from_utf8_lossy(&s), String::from_utf8_lossy(w)));
                break 'all;
            }
        }
    }
    mem::unmap(page);
    r.map(|()| n)
}

/// The first (`last`: the last) `ch` in the string at `s` before its
/// end, its address; 0 none (the NUL never found).
fn chr_at(s: u32, ch: u8, last: bool) -> u32 {
    let b = bytes(s);
    let i = if last { b.iter().rposition(|&x| x == ch) } else { b.iter().position(|&x| x == ch) };
    i.map_or(0, |i| s + i as u32)
}

/// `SStrChr`/`SStrChrR(string, char)` (fastcall, ECX the string, DL the
/// character): EDX as it was. A null string: Storm's error 0x57, 0.
fn chr_either(c: &mut Call, last: bool) -> u64 {
    let (s, ch) = (c.ecx, c.edx as u8);
    let r = if s == 0 {
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        0
    } else {
        chr_at(s, ch, last)
    };
    r as u64 | (c.edx as u64) << 32
}

/// `SStrChr` (#569, #571): the first.
fn chr(c: &mut Call) -> u64 {
    chr_either(c, false)
}

/// `SStrChrR` (#570, #572): the last.
fn chr_r(c: &mut Call) -> u64 {
    chr_either(c, true)
}

fn check_chr(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_chr_either(cpu, CHR.name, false)
}

fn check_chr_r(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_chr_either(cpu, CHR_R.name, true)
}

/// Ours and Storm's on the same strings at every alignment (characters
/// of each kind, above 0x7f, the one looked for in them or not, NUL),
/// EDX's other bytes anything.
fn check_chr_either(cpu: &mut dyn Cpu, name: &str, last: bool) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let original = super::original_of(name).ok_or("no original")?;
    let mut fl = Floats(0x5EED_0572_0000_0001 ^ last as u64);
    let n = 100_000;
    let mut r = Ok(n);
    for i in 0..n {
        let a = chars(&mut fl, 60, PICKS[i % 4]);
        let s = page + 0x100 + fl.bits() % 4;
        let ch = match fl.bits() % 4 {
            0 => 0,
            1 => (fl.bits() % 256) as u8,
            _ if !a.is_empty() => a[fl.bits() as usize % a.len()],
            _ => b'a',
        };
        unsafe {
            mem::write(page, &[0xAA; 0x1000]);
            mem::write(s, &a);
            mem::write(s + a.len() as u32, &[0]);
        }
        let edx = (fl.bits() & !0xFF) | ch as u32;
        let theirs = crate::hook::call_fast(cpu, original, s, edx, &[]);
        let ours = chr_at(s, ch, last);
        if theirs != ours {
            r = Err(format!("{name}({a:x?} at {s:#x}, {ch:#x}): Storm's {theirs:#x}, ours {ours:#x}"));
            break;
        }
    }
    mem::unmap(page);
    r
}

/// The first place in the string at `s` where `sub` starts (strncmp of
/// its length at each place before the end, so an empty one at the
/// first), its address; 0 none (or the string empty).
fn str_at(s: u32, sub: u32) -> u32 {
    let (b, t) = (bytes(s), bytes(sub));
    (0..b.len()).find(|&i| b[i..].starts_with(t)).map_or(0, |i| s + i as u32)
}

/// `SStrStr(string, sub)` (#588, #596, 0x15034950; fastcall, ECX the
/// string, EDX what's looked for): EDX as it was. A null one: Storm's
/// error 0x57, 0.
fn str_r(c: &mut Call) -> u64 {
    let (s, sub) = (c.ecx, c.edx);
    let r = if s == 0 || sub == 0 {
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        0
    } else {
        str_at(s, sub)
    };
    r as u64 | (c.edx as u64) << 32
}

/// SStrStrI's: the first place where `sub` starts, by the C library's
/// `_strnicmp` of its length at each place before the end (as Storm
/// calls it: `win/msvcr80.rs`' cmp_at, folded); 0 none.
fn str_i_at(s: u32, sub: u32) -> u32 {
    let (n, len) = (bytes(s).len(), bytes(sub).len());
    (0..n as u32).find(|&i| cmp_at(s + i, sub, len, true) == 0).map_or(0, |i| s + i)
}

/// `SStrStrI(string, sub)` (#589, #597, 0x150349d0; fastcall, ECX the
/// string, EDX what's looked for): SStrStr's with `_strnicmp`. EDX as it
/// was; a null one: Storm's error 0x57, 0.
fn str_i_r(c: &mut Call) -> u64 {
    let (s, sub) = (c.ecx, c.edx);
    let r = if s == 0 || sub == 0 {
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        0
    } else {
        str_i_at(s, sub)
    };
    r as u64 | (c.edx as u64) << 32
}

fn check_str_i(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_str_either(cpu, true)
}

/// Ours and Storm's on the same strings at every alignment: what's looked
/// for taken out of the string (whole, a piece, at its end), changed a
/// little, made up, empty; characters above 0x7f, few kinds (so it's
/// often almost there).
fn check_str(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_str_either(cpu, false)
}

/// SStrStr's and SStrStrI's (`folded`: what's looked for with letters'
/// cases turned at times, letters and characters around them: '@' '[' '`'
/// '{', 0xc0-0xff).
fn check_str_either(cpu: &mut dyn Cpu, folded: bool) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let (name, ours_at): (&str, fn(u32, u32) -> u32) = if folded { (STR_I.name, str_i_at) } else { (STR.name, str_at) };
    let original = super::original_of(name).ok_or("no original")?;
    let mut fl = Floats(if folded { 0x5EED_0589_0000_0001 } else { 0x5EED_0588_0000_0001 });
    let n = 100_000;
    let mut r = Ok(n);
    for i in 0..n {
        let a: Vec<u8> = if fl.bits() % 3 == 0 {
            let pick: &[u8] = if folded { b"abAB@[`{\xc1\xe1" } else { b"ab" };
            (0..fl.bits() % 40).map(|_| pick[fl.bits() as usize % pick.len()]).collect()
        } else {
            chars(&mut fl, 60, PICKS[i % 4])
        };
        let mut t: Vec<u8> = match fl.bits() % 5 {
            0 if !a.is_empty() => {
                let from = fl.bits() as usize % a.len();
                let len = fl.bits() as usize % (a.len() - from + 1);
                a[from..from + len].to_vec()
            }
            1 if !a.is_empty() => a[fl.bits() as usize % a.len()..].to_vec(),
            2 => (0..fl.bits() % 5).map(|_| b"ab"[fl.bits() as usize % 2]).collect(),
            3 => Vec::new(),
            _ => chars(&mut fl, 8, PICKS[i % 4]),
        };
        if !t.is_empty() && fl.bits() % 4 == 0 {
            let k = fl.bits() as usize % t.len();
            t[k] = t[k].wrapping_add(1).max(1);
        }
        if fl.bits() % 8 == 0 {
            t.push(b'z');
        }
        if folded && fl.bits() % 2 == 0 {
            for c in t.iter_mut() {
                if fl.bits() % 2 == 0 {
                    *c = if c.is_ascii_lowercase() { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() };
                }
            }
        }
        let s = page + 0x100 + fl.bits() % 4;
        let sub = page + 0x800 + fl.bits() % 4;
        unsafe {
            mem::write(page, &[0xAA; 0x1000]);
            mem::write(s, &a);
            mem::write(s + a.len() as u32, &[0]);
            mem::write(sub, &t);
            mem::write(sub + t.len() as u32, &[0]);
        }
        let theirs = crate::hook::call_fast(cpu, original, s, sub, &[]);
        let ours = ours_at(s, sub);
        if theirs != ours {
            r = Err(format!("{name}({a:x?} at {s:#x}, {t:x?}): Storm's {theirs:#x}, ours {ours:#x}"));
            break;
        }
    }
    mem::unmap(page);
    r
}

/// `SStrLower(s)` (#579, 0x15034940): the C library's `_strlwr` (the C
/// locale's: A-Z alone, as `win/msvcr80.rs`' is) in place, `s` returned.
/// A null string to the C library's, as Storm gives it.
fn lower(c: &mut Call) -> u64 {
    let s = c.arg(0);
    if s == 0 {
        // Storm's: the C library's _strlwr given it (its import).
        return c.cpu.call(unsafe { mem::read_u32(STRLWR_IMPORT) }, &[s]) as u64;
    }
    lower_at(s) as u64
}

fn lower_at(s: u32) -> u32 {
    let mut b = bytes(s).to_vec();
    b.make_ascii_lowercase();
    put_bytes(s, &b);
    s
}

/// Ours and Storm's on the same strings at every alignment (letters of
/// both cases, above 0x7f, none): what's returned, the page's bytes.
fn check_lower(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let original = super::original_of(LOWER.name).ok_or("no original")?;
    let mut fl = Floats(0x5EED_0579_0000_0001);
    let n = 100_000;
    let mut r = Ok(n);
    let picks: [&[u8]; 4] = [b"abcXYZ@[`{", b"AZaz \t,", b"\x80\xC0\xC9\xFFA\x7F", b""];
    for i in 0..n {
        let a = chars(&mut fl, 60, picks[i % 4]);
        let s = page + 0x100 + fl.bits() % 4;
        let run = |cpu: &mut dyn Cpu, ours: bool| -> (u32, Vec<u8>) {
            unsafe {
                mem::write(page, &[0xAA; 0x1000]);
                mem::write(s, &a);
                mem::write(s + a.len() as u32, &[0]);
            }
            let r = if ours { lower_at(s) } else { cpu.call(original, &[s]) };
            (r, unsafe { mem::slice(page, 0x1000) }.to_vec())
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            r = Err(format!("SStrLower({a:x?} at {s:#x}): Storm's {:#x}, ours {:#x}{}", theirs.0, ours.0, if theirs.1 != ours.1 { ", the bytes differ" } else { "" }));
            break;
        }
    }
    mem::unmap(page);
    r
}

pub const LOWER: Replacement = Replacement { eax: false, name: "SStrLower", at: 0x1503_4940, starts: &[0x8B, 0x44, 0x24, 0x04, 0x50, 0xFF, 0x15, 0x4C, 0x12, 0x04, 0x15], pop: 4, handler: lower, check: Some(check_lower) };
/// `SStrUpper(s)` (#510, 0x15034930): the C library's `_strupr` (the C
/// locale's: a-z alone) in place, `s` returned. A null string to the C
/// library's, as Storm gives it.
fn upper(c: &mut Call) -> u64 {
    let s = c.arg(0);
    if s == 0 {
        // Storm's: the C library's _strupr given it (its import).
        return c.cpu.call(unsafe { mem::read_u32(STRUPR_IMPORT) }, &[s]) as u64;
    }
    upper_at(s) as u64
}

fn upper_at(s: u32) -> u32 {
    let mut b = bytes(s).to_vec();
    b.make_ascii_uppercase();
    put_bytes(s, &b);
    s
}

/// Ours and Storm's on the same strings at every alignment (letters of
/// both cases, above 0x7f, none): what's returned, the page's bytes.
fn check_upper(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let original = super::original_of(UPPER.name).ok_or("no original")?;
    let mut fl = Floats(0x5EED_0510_0000_0001);
    let n = 100_000;
    let mut r = Ok(n);
    let picks: [&[u8]; 4] = [b"abcXYZ@[`{", b"AZaz \t,", b"\x80\xE0\xE9\xFFa\x7F", b""];
    for i in 0..n {
        let a = chars(&mut fl, 60, picks[i % 4]);
        let s = page + 0x100 + fl.bits() % 4;
        let run = |cpu: &mut dyn Cpu, ours: bool| -> (u32, Vec<u8>) {
            unsafe {
                mem::write(page, &[0xAA; 0x1000]);
                mem::write(s, &a);
                mem::write(s + a.len() as u32, &[0]);
            }
            let r = if ours { upper_at(s) } else { cpu.call(original, &[s]) };
            (r, unsafe { mem::slice(page, 0x1000) }.to_vec())
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            r = Err(format!("SStrUpper({a:x?} at {s:#x}): Storm's {:#x}, ours {:#x}{}", theirs.0, ours.0, if theirs.1 != ours.1 { ", the bytes differ" } else { "" }));
            break;
        }
    }
    mem::unmap(page);
    r
}

pub const UPPER: Replacement = Replacement { eax: false, name: "SStrUpper", at: 0x1503_4930, starts: &[0x8B, 0x44, 0x24, 0x04, 0x50, 0xFF, 0x15, 0x9C, 0x12, 0x04, 0x15], pop: 4, handler: upper, check: Some(check_upper) };
/// SStrHash's table: 16 words (Storm's .rdata).
const HASH_TABLE: u32 = 0x1504_3EB8;

/// `SStrHash(s, flags, seed)` (#502, 0x15034440): Storm's hash of 32
/// bits. The seed 0x7fed7fed when 0, a second one 0xeeeeeeee; each
/// character (flags & 1: as it is; else a-z upper, '/' '\\') its high
/// half's word less its low half's, the seed that xor the two seeds'
/// sum, the second ×0x21 + the character + the seed + 3. 0 made 1. A null
/// string: error 0x57, 0 (the original's).
fn hash_at(s: u32, flags: u32, seed: u32) -> u32 {
    let t = |i: u32| unsafe { mem::read_u32(HASH_TABLE + 4 * i) };
    let mut a = if seed == 0 { 0x7FED_7FED } else { seed };
    let mut b: u32 = 0xEEEE_EEEE;
    for &c in bytes(s) {
        let mut c = c as u32;
        if flags & 1 == 0 {
            if c.wrapping_sub(0x61) <= 0x19 {
                c -= 0x20;
            }
            if c == 0x2F {
                c = 0x5C;
            }
        }
        a = t(c >> 4).wrapping_sub(t(c & 0xF)) ^ a.wrapping_add(b);
        b = b.wrapping_mul(0x21).wrapping_add(c).wrapping_add(a).wrapping_add(3);
    }
    if a == 0 { 1 } else { a }
}

fn hash(c: &mut Call) -> u64 {
    let (s, flags, seed) = (c.arg(0), c.arg(1), c.arg(2));
    if s == 0 {
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    hash_at(s, flags, seed) as u64
}

/// Ours and Storm's on the same strings at every alignment (letters of
/// both cases, '/', '\\', above 0x7f, empty), flags 0, 1 and any, seeds
/// 0 and any.
fn check_hash(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let original = super::original_of(HASH.name).ok_or("no original")?;
    let mut fl = Floats(0x5EED_0502_0000_0001);
    let n = 100_000;
    let mut r = Ok(n);
    let picks: [&[u8]; 4] = [b"abzAZ/\\`{@[", b"Units\\Human/a.mdx", b"\x80\xFF\xE9a/", b""];
    for i in 0..n {
        let a = chars(&mut fl, 80, picks[i % 4]);
        let s = page + 0x100 + fl.bits() % 4;
        unsafe {
            mem::write(page, &[0xAA; 0x1000]);
            mem::write(s, &a);
            mem::write(s + a.len() as u32, &[0]);
        }
        let flags = [0, 1, fl.bits()][fl.bits() as usize % 3];
        let seed = if fl.bits() % 3 == 0 { 0 } else { fl.bits() };
        let theirs = cpu.call(original, &[s, flags, seed]);
        let ours = hash_at(s, flags, seed);
        if theirs != ours {
            r = Err(format!("SStrHash({a:x?}, {flags:#x}, {seed:#x}): Storm's {theirs:#x}, ours {ours:#x}"));
            break;
        }
    }
    mem::unmap(page);
    r
}

pub const HASH: Replacement = Replacement { eax: false, name: "SStrHash", at: 0x1503_4440, starts: &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x85, 0xF6, 0x75, 0x0D], pop: 12, handler: hash, check: Some(check_hash) };
/// SStrHash64's table: 16 words of 64 bits (Storm's .rdata).
const HASH64_TABLE: u32 = 0x1504_3EF8;

/// `SStrHash64(s, flags, seed_lo, seed_hi)` (#580, 0x15034520): Storm's
/// hash of 64 bits. The seed 0x7fed7fed7fed7fed when 0, a second one
/// 0xeeeeeeeeeeeeeeee; each character (flags & 1: as it is; else a-z
/// upper, '/' '\\') its two halves' words added, the seed that xor the
/// two seeds' sum, the second ×0x21 + the character + the seed + 3. 0
/// made 1. A null string: error 0x57, 0 (the original's).
fn hash64_at(s: u32, flags: u32, seed: u64) -> u64 {
    let t = |i: u32| unsafe { mem::read_u32(HASH64_TABLE + 8 * i) as u64 | (mem::read_u32(HASH64_TABLE + 8 * i + 4) as u64) << 32 };
    let mut a = if seed == 0 { 0x7FED_7FED_7FED_7FED } else { seed };
    let mut b: u64 = 0xEEEE_EEEE_EEEE_EEEE;
    for &c in bytes(s) {
        let mut c = c as u32;
        if flags & 1 == 0 {
            if c.wrapping_sub(0x61) <= 0x19 {
                c -= 0x20;
            }
            if c == 0x2F {
                c = 0x5C;
            }
        }
        a = t(c >> 4).wrapping_add(t(c & 0xF)) ^ a.wrapping_add(b);
        b = b.wrapping_mul(0x21).wrapping_add(c as u64).wrapping_add(a).wrapping_add(3);
    }
    if a == 0 { 1 } else { a }
}

fn hash64(c: &mut Call) -> u64 {
    let (s, flags, lo, hi) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3));
    if s == 0 {
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    hash64_at(s, flags, lo as u64 | (hi as u64) << 32)
}

/// Ours and Storm's on the same strings at every alignment (letters of
/// both cases, '/', '\\', above 0x7f), flags 0, 1 and any, seeds 0, one
/// half 0, any: EDX:EAX.
fn check_hash64(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let original = super::original_of(HASH64.name).ok_or("no original")?;
    let mut fl = Floats(0x5EED_0580_0000_0001);
    let n = 100_000;
    let mut r = Ok(n);
    let picks: [&[u8]; 4] = [b"abzAZ/\\`{@[", b"Units\\Human/a.mdx", b"\x80\xFF\xE9a/", b""];
    for i in 0..n {
        let a = chars(&mut fl, 80, picks[i % 4]);
        let s = page + 0x100 + fl.bits() % 4;
        unsafe {
            mem::write(page, &[0xAA; 0x1000]);
            mem::write(s, &a);
            mem::write(s + a.len() as u32, &[0]);
        }
        let flags = [0, 1, fl.bits()][fl.bits() as usize % 3];
        let (lo, hi) = match fl.bits() % 4 {
            0 => (0, 0),
            1 => (fl.bits(), 0),
            2 => (0, fl.bits()),
            _ => (fl.bits(), fl.bits()),
        };
        let (ta, td) = crate::hook::call_regs_edx(cpu, original, crate::hook::Regs32::default(), &[s, flags, lo, hi]);
        let theirs = ta as u64 | (td as u64) << 32;
        let ours = hash64_at(s, flags, lo as u64 | (hi as u64) << 32);
        if theirs != ours {
            r = Err(format!("SStrHash64({a:x?}, {flags:#x}, {hi:#x}:{lo:#x}): Storm's {theirs:#x}, ours {ours:#x}"));
            break;
        }
    }
    mem::unmap(page);
    r
}

pub const HASH64: Replacement = Replacement { eax: false, name: "SStrHash64", at: 0x1503_4520, starts: &[0x8B, 0x4C, 0x24, 0x04, 0x85, 0xC9, 0x75, 0x0E, 0x6A, 0x57], pop: 16, handler: hash64, check: Some(check_hash64) };
pub const TO_INT64: Replacement = Replacement { eax: false, name: "SStrToInt64", at: 0x1503_5460, starts: &[0x57, 0x8B, 0x7C, 0x24, 0x08, 0x85, 0xFF], pop: 4, handler: to_int64, check: Some(check_to_int64) };
pub const CHR: Replacement = Replacement { eax: false, name: "SStrChr", at: 0x1503_3C00, starts: &[0x8B, 0xC1, 0x85, 0xC0, 0x75, 0x0A], pop: 0, handler: chr, check: Some(check_chr) };
pub const CHR_R: Replacement = Replacement { eax: false, name: "SStrChrR", at: 0x1503_3C30, starts: &[0x85, 0xC9, 0x75, 0x0A, 0x6A, 0x57], pop: 0, handler: chr_r, check: Some(check_chr_r) };
pub const STR_I: Replacement = Replacement { eax: false, name: "SStrStrI", at: 0x1503_49D0, starts: &[0x51, 0x53, 0x8B, 0xDA, 0x8B, 0xC3, 0xF7, 0xD8], pop: 0, handler: str_i_r, check: Some(check_str_i) };
pub const STR: Replacement = Replacement { eax: false, name: "SStrStr", at: 0x1503_4950, starts: &[0x51, 0x53, 0x8B, 0xDA, 0x8B, 0xC3, 0xF7, 0xD8], pop: 0, handler: str_r, check: Some(check_str) };
pub const CMP: Replacement = Replacement { eax: false, name: "SStrCmp", at: 0x1503_3C60, starts: &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x57], pop: 12, handler: cmp, check: Some(check) };
pub const CMP_I: Replacement = Replacement { eax: false, name: "SStrCmpI", at: 0x1503_3CA0, starts: &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x57], pop: 12, handler: cmp_i, check: Some(check) };
pub const COPY: Replacement = Replacement { eax: false, name: "SStrCopy", at: 0x1503_3CE0, starts: &[0x8B, 0x4C, 0x24, 0x04, 0x8B, 0x54, 0x24, 0x08], pop: 12, handler: copy, check: Some(check) };
pub const LEN: Replacement = Replacement { eax: false, name: "SStrLen", at: 0x1503_3E50, starts: &[0x8B, 0x54, 0x24, 0x04, 0x85, 0xD2], pop: 4, handler: len, check: Some(check) };
/// `SStrVPrintf(dst, max, format, va_list)` (#581, 0x15034190):
/// SStrPrintf's with the arguments given (Storm's 0x150340f0 the same
/// for both): a null destination or format, error 0x57 and 0; max 0, 0;
/// 0x7fffffff all of it; else at most max - 1 and a NUL; the characters
/// written. Storm's own formatter on (0x15057718): the original's.
fn vprintf_at(dst: u32, max: u32, fmt: u32, args: u32) -> Option<u32> {
    if dst == 0 || fmt == 0 || unsafe { mem::read_u32(OWN_PRINTF) } != 0 {
        return None;
    }
    if max == 0 {
        return Some(0);
    }
    Some(with_format(bytes(fmt), args, |s| {
        let n = if max == 0x7FFF_FFFF { s.len() } else { s.len().min(max as usize - 1) };
        put_bytes(dst, &s[..n]);
        n as u32
    }))
}

fn vprintf(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    match vprintf_at(a[0], a[1], a[2], a[3]) {
        Some(n) => n as u64,
        // Storm's: error 0x57, 0.
        None if a[0] == 0 || a[2] == 0 => {
            c.cpu.call(SET_LAST_ERROR, &[0x57]);
            0
        }
        None => original(c, VPRINTF.name, &a),
    }
}

/// SStrVPrintf's, and SStrPrintf's on the same: formats of the game's
/// kinds (%s %d %u %x %X %c %%, widths, precisions, flags, `*`) with
/// arguments, every size around the result's length (0, 1, cut, exact,
/// 0x7fffffff), a null destination or format: what's returned, Storm's
/// error, the buffer's bytes. (The C library under Storm's is wc3-run's
/// own: the formatting itself is checked against the game elsewhere.)
fn check_vprintf(cpu: &mut dyn Cpu) -> Result<usize, String> {
    if unsafe { mem::read_u32(OWN_PRINTF) } != 0 {
        return Err("Storm's own formatter is on".into());
    }
    let original = super::original_of(VPRINTF.name).ok_or("no original")?;
    let printf_original = super::original_of(PRINTF.name).ok_or("no original")?;
    let page = mem::map(0, 0x3000, false).map_err(|e| e.to_string())?;
    let (fmt_at, dst, args, strs) = (page, page + 0x400, page + 0x800, page + 0xC00);
    let printf_thunk = cpu.thunk(0, std::sync::Arc::new(printf)).map_err(|e| e.to_string())?;
    let formats: [&[u8]; 12] = [b"", b"plain", b"%s_%d", b"%c_%s_%d_%d", b"%u%%", b"%08X|%-6x|%+d", b"[%*d]", b"%.3s/%5.2s", b"%#x %o", b"%-10s|", b"%d %d %d %d", b"%s\\%s.%s"];
    let words: [&[u8]; 4] = [b"", b"Units", b"Human\\Footman", b"a very long string that goes on"];
    let mut fl = Floats(0x5EED_0581_0000_0001);
    let n = 20_000;
    for t in 0..n {
        let f = formats[t % formats.len()];
        unsafe {
            mem::write(fmt_at, f);
            mem::write(fmt_at + f.len() as u32, &[0]);
        }
        let mut a = Vec::new();
        for i in 0..8u32 {
            let w = words[fl.bits() as usize % 4];
            let at = strs + 0x40 * i;
            unsafe {
                mem::write(at, w);
                mem::write(at + w.len() as u32, &[0]);
            }
            a.push(if fl.bits() % 2 == 0 { at } else { [0, 1, 0x41, 0xFFFF_FFFF, 12, fl.bits()][fl.bits() as usize % 6] });
        }
        // Strings where the format wants them.
        let mut k = 0;
        let mut i = 0;
        while i < f.len() {
            if f[i] == b'%' {
                let mut j = i + 1;
                while j < f.len() && !f[j].is_ascii_alphabetic() && f[j] != b'%' {
                    if f[j] == b'*' {
                        a[k] = fl.bits() % 12;
                        k += 1;
                    }
                    j += 1;
                }
                if j < f.len() {
                    if f[j] == b's' {
                        a[k] = strs + 0x40 * (k as u32);
                    }
                    if f[j] != b'%' {
                        k += 1;
                    }
                }
                i = j + 1;
            } else {
                i += 1;
            }
        }
        unsafe { mem::write(args, &a.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()) };
        let full = super::super::win::msvcr80::format(f, args).len() as u32;
        let max = match fl.bits() % 7 {
            0 => 0,
            1 => 1,
            2 => full,
            3 => full + 1,
            4 => 1 + fl.bits() % (full + 2),
            5 => 0x7FFF_FFFF,
            _ => 0x200,
        };
        let (d, fp) = match fl.bits() % 20 {
            0 => (0, fmt_at),
            1 => (dst, 0),
            _ => (dst, fmt_at),
        };
        for printf_too in [false, true] {
            let run = |cpu: &mut dyn Cpu, ours: bool| {
                unsafe { mem::write(dst, &[0xAA; 0x300]) };
                super::sfile_error_set(0xDEAD);
                let r = match (printf_too, ours) {
                    (false, false) => cpu.call(original, &[d, max, fp, args]),
                    (false, true) => vprintf_at(d, max, fp, args).unwrap_or_else(|| cpu.call(original, &[d, max, fp, args])),
                    (true, false) => cpu.call(printf_original, &[&[d, max, fp][..], &a].concat()),
                    (true, true) => cpu.call(printf_thunk, &[&[d, max, fp][..], &a].concat()),
                };
                (r, super::sfile_error(), unsafe { mem::slice(dst, 0x300) }.to_vec())
            };
            let theirs = run(cpu, false);
            let ours = run(cpu, true);
            if theirs != ours {
                mem::unmap(page);
                let name = if printf_too { "SStrPrintf" } else { "SStrVPrintf" };
                return Err(format!("{name} case {t} ({:?}, max {max:#x}, dst {d:#x}, format {fp:#x}): Storm's {:#x} error {:#x} {:?}, ours {:#x} error {:#x} {:?}", String::from_utf8_lossy(f), theirs.0, theirs.1, String::from_utf8_lossy(&theirs.2[..64]), ours.0, ours.1, String::from_utf8_lossy(&ours.2[..64])));
            }
        }
    }
    mem::unmap(page);
    Ok(2 * n)
}

pub const VPRINTF: Replacement = Replacement { eax: false, name: "SStrVPrintf", at: 0x1503_4190, starts: &[0x8B, 0x4C, 0x24, 0x0C, 0x57, 0x8B, 0x7C, 0x24, 0x08], pop: 0, handler: vprintf, check: Some(check_vprintf) };
pub const PRINTF: Replacement = Replacement { eax: false, name: "SStrPrintf", at: 0x1503_4150, starts: &[0x8B, 0x4C, 0x24, 0x0C, 0x57, 0x8B, 0x7C, 0x24, 0x08], pop: 0, handler: printf, check: Some(check) };
pub const TO_UNSIGNED: Replacement = Replacement { eax: false, name: "SStrToUnsigned", at: 0x1503_4240, starts: &[0x8B, 0x54, 0x24, 0x04, 0x85, 0xD2, 0x75, 0x0C], pop: 4, handler: to_unsigned, check: Some(check_to_unsigned) };
pub const TO_INT: Replacement = Replacement { eax: false, name: "SStrToInt", at: 0x1503_41D0, starts: &[0x8B, 0x54, 0x24, 0x04, 0x85, 0xD2], pop: 4, handler: to_int, check: Some(check_to_int) };
pub const TO_FLOAT: Replacement = Replacement { eax: false, name: "SStrToFloat", at: 0x1503_5220, starts: &[0x83, 0xEC, 0x08, 0x56, 0x8B, 0x74, 0x24, 0x10], pop: 4, handler: to_float, check: Some(check_to_float) };
pub const PACK: Replacement = Replacement { eax: false, name: "SStrPack", at: 0x1503_3F20, starts: &[0x8B, 0x44, 0x24, 0x04, 0x8B, 0x54, 0x24, 0x08], pop: 12, handler: pack, check: Some(check_pack) };
pub const TOKENIZE: Replacement = Replacement { eax: false, name: "SStrTokenize", at: 0x1503_4290, starts: &[0x83, 0xEC, 0x10, 0x53, 0x56, 0x8B, 0x74, 0x24, 0x1C], pop: 20, handler: tokenize, check: Some(check_tokenize) };

/// Storm's CRC table (0x15049000: CRC-32's, 0xedb88320).
const CRC_TABLE: u32 = 0x1504_9000;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

/// `SCrc32(data, size, crc*, flags)` (#595, 0x15001070 by 0x15001000): from
/// *crc (none: 0), flag 1 from 0xffffffff, flag 2 the data's bytes through
/// Storm's table, flag 4 inverted; put back in *crc (when given) and
/// returned.
fn crc32_at(data: u32, size: u32, at: u32, flags: u32) -> u32 {
    let mut crc = if at != 0 { rd(at) } else { 0 };
    if flags & 1 != 0 {
        crc = u32::MAX;
    }
    if flags & 2 != 0 && size != 0 {
        let table = unsafe { mem::slice(CRC_TABLE, 0x400) }.to_vec();
        for &b in unsafe { mem::slice(data, size) } {
            let i = ((b as u32 ^ crc) & 0xFF) as usize * 4;
            crc = crc >> 8 ^ u32::from_le_bytes([table[i], table[i + 1], table[i + 2], table[i + 3]]);
        }
    }
    if flags & 4 != 0 {
        crc = !crc;
    }
    if at != 0 {
        wr(at, crc);
    }
    crc
}

fn crc32(c: &mut Call) -> u64 {
    crc32_at(c.arg(0), c.arg(1), c.arg(2), c.arg(3)) as u64
}

/// SCrc32's: data of 0-0x2000 bytes made up (sizes 0, 1, ...), *crc given
/// or not and made up, flags 0-7 and any; runs of calls carrying the crc
/// as callers do (1|2, then 2s, 2|4): what's returned, *crc; the zlib
/// CRC-32 of the data the same as Storm's 1|2|4 (the guard).
fn check_crc32(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(CRC32.name).ok_or("no original")?;
    let buf = crate::win::heap::alloc(0x2010);
    let mut fl = Floats(0x5EED_0595_0000_0001);
    let n = 20_000;
    let mut r = Ok(n);
    for t in 0..n {
        let len = match fl.bits() % 4 {
            0 => fl.bits() % 4,
            1 => fl.bits() % 0x2000,
            _ => fl.bits() % 0x40,
        };
        let data: Vec<u8> = (0..len).map(|_| fl.bits() as u8).collect();
        unsafe { mem::write(buf + 0x10, &data) };
        let start = fl.bits();
        let given = fl.bits() % 8 != 0;
        let split = fl.bits() % 3 == 0;
        let steps: Vec<(u32, u32)> = if split {
            // A run: the data in pieces.
            let mut cuts: Vec<u32> = (0..fl.bits() % 4).map(|_| if len == 0 { 0 } else { fl.bits() % (len + 1) }).collect();
            cuts.push(0);
            cuts.push(len);
            cuts.sort();
            let k = cuts.len() - 1;
            (0..k).map(|i| (cuts[i], (cuts[i + 1] - cuts[i]) | if i == 0 { 1 << 31 } else { 0 } | if i + 1 == k { 1 << 30 } else { 0 })).collect()
        } else {
            vec![(0, len)]
        };
        let flags_one = if fl.bits() % 2 == 0 { fl.bits() % 8 } else { fl.bits() };
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Vec<u32> {
            wr(buf, start);
            let at = if given { buf } else { 0 };
            let mut v = Vec::new();
            for &(from, sz) in &steps {
                let (size, flags) = if !split {
                    (sz, flags_one)
                } else {
                    (sz & 0x3FFF_FFFF, 2 | (sz >> 31) | (sz >> 30 & 1) << 2)
                };
                let args = [buf + 0x10 + from, size, at, flags];
                v.push(if ours { crc32_at(args[0], args[1], args[2], args[3]) } else { cpu.call(original, &args) });
                v.push(rd(buf));
            }
            v
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            r = Err(format!("SCrc32 case {t} ({len} bytes, start {start:#x}, given {given}, steps {steps:x?}, flags {flags_one:#x}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
        if t % 100 == 0 {
            wr(buf, 0);
            let s = cpu.call(original, &[buf + 0x10, len, buf, 7]);
            let want = !data.iter().fold(u32::MAX, |c, &b| (0..8).fold(c ^ b as u32, |c, _| if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
            if s != want {
                r = Err(format!("SCrc32: Storm's CRC-32 of {len} bytes {s:#x}, zlib's {want:#x}"));
                break;
            }
        }
    }
    crate::win::heap::free(buf);
    r
}

pub const CRC32: super::Replacement = super::Replacement {
    eax: false,
    name: "SCrc32",
    at: 0x1500_1070,
    starts: &[0x8B, 0x44, 0x24, 0x10, 0x8B, 0x4C, 0x24, 0x0C, 0x8B, 0x54, 0x24, 0x08],
    pop: 16,
    handler: crc32,
    check: Some(check_crc32),
};

/// SMemAlloc(size, file, line, flags), SMemFree(p, file, line, flags),
/// SErrSetLastError.
const SMEM_ALLOC: u32 = 0x1502_5F30;
const SMEM_FREE: u32 = 0x1502_4880;
const SET_LAST_ERROR: u32 = 0x1501_5720;
/// Storm's imports of the C library's _strlwr and _strupr.
const STRLWR_IMPORT: u32 = 0x1504_124C;
const STRUPR_IMPORT: u32 = 0x1504_129C;

/// `SStrDup(s, file, line)` (#507, 0x15034f00): no string, Storm's error
/// 0x57 and 0; else a block of its length and the NUL by SMemAlloc (the
/// caller's file and line, flags 0) with it copied in.
fn dup(c: &mut Call) -> u64 {
    let (s, file, line) = (c.arg(0), c.arg(1), c.arg(2));
    if s == 0 {
        c.cpu.call(SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    let n = bytes(s).len() as u32 + 1;
    let p = c.cpu.call(SMEM_ALLOC, &[n, file, line, 0]);
    unsafe { mem::copy(p, s, n) };
    p as u64
}

/// SStrDup's: strings of 0 to 300 characters (any byte but NUL), names
/// and lines of the game's and others; no string. The copy's bytes and
/// the block's header before it (SMem's: its size and heap, which the
/// file and line choose) the same, Storm's error; both freed after.
fn check_dup(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(DUP.name).ok_or("no original")?;
    let ours_at = cpu.thunk(12, std::sync::Arc::new(dup)).map_err(|e| e.to_string())?;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let names = [page + 0x800, page + 0x900, 0x1504_373C];
    unsafe {
        mem::write(page + 0x800, b"..\\Test\\Dup.cpp\0");
        mem::write(page + 0x900, b"other.cpp\0");
    }
    let mut fl = Floats(0x5EED_0507_0000_0001);
    let n = 2000;
    let mut r = Ok(n);
    for t in 0..n {
        let len = if fl.bits() % 4 == 0 { fl.bits() % 301 } else { fl.bits() % 24 };
        let text: Vec<u8> = (0..len).map(|_| 1 + (fl.bits() % 255) as u8).chain([0]).collect();
        unsafe { mem::write(page, &text) };
        let s = if fl.bits() % 15 == 0 { 0 } else { page };
        let (file, line) = (names[fl.bits() as usize % 3], [0, 1, 0x50, fl.bits() % 3000][fl.bits() as usize % 4]);
        let run = |cpu: &mut dyn Cpu, f: u32| {
            super::sfile_error_set(0xDEAD);
            let p = cpu.call(f, &[s, file, line]);
            let got = if p != 0 { unsafe { (mem::slice(p, len + 1).to_vec(), mem::slice(p - 8, 8).to_vec()) } } else { (Vec::new(), Vec::new()) };
            if p != 0 {
                cpu.call(SMEM_FREE, &[p, file, line, 0]);
            }
            ((p != 0) as u32, super::sfile_error(), got)
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        if theirs != ours {
            r = Err(format!("SStrDup case {t} ({len} characters, string {s:#x}, line {line}): Storm's {:?}, ours {:?}", (theirs.0, theirs.1, &theirs.2 .1), (ours.0, ours.1, &ours.2 .1)));
            break;
        }
    }
    mem::unmap(page);
    r
}

pub const DUP: Replacement = Replacement { eax: false, name: "SStrDup", at: 0x1503_4F00, starts: &[0x53, 0x8B, 0x5C, 0x24, 0x08, 0x85, 0xDB, 0x75, 0x0D], pop: 12, handler: dup, check: Some(check_dup) };
