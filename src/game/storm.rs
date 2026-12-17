//! Storm.dll's string functions (1.26a, by ordinal: SStrCopy #501, SStrLen
//! #506, SStrCmp #508, SStrCmpI #509, SStrPrintf #578, SStrToFloat #574,
//! SStrToInt #575) in Rust. The first five are a
//! check of its pointers around the C library's function (strncmp,
//! _strnicmp, _vsnprintf ... ours already, `win/msvcr80.rs`): the game
//! calls them millions of times as a map loads (its tables' names compared,
//! copied, made), and each was Storm's code emulated and the library's
//! called from it. A null pointer (Storm's error, SErrSetLastError) is
//! left to the original. SStrToFloat and SStrToInt are Storm's own
//! (below): the numbers Game.dll reads most (its tables' cells).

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
        return original(c, CMP.name, &[a, b, n]);
    }
    cmp_at(a, b, n as usize, false) as u32 as u64
}

fn cmp_i(c: &mut Call) -> u64 {
    let (a, b, n) = (c.arg(0), c.arg(1), c.arg(2));
    if a == 0 || b == 0 {
        return original(c, CMP_I.name, &[a, b, n]);
    }
    cmp_at(a, b, n as usize, true) as u32 as u64
}

/// At most `max - 1` characters and a NUL: the characters copied.
fn copy(c: &mut Call) -> u64 {
    let (dst, src, max) = (c.arg(0), c.arg(1), c.arg(2));
    if dst == 0 || src == 0 {
        return original(c, COPY.name, &[dst, src, max]);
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
        return original(c, LEN.name, &[s]);
    }
    bytes(s).len() as u64
}

/// Storm's own formatter instead of the C library's when this is set.
const OWN_PRINTF: u32 = 0x1505_7718;

/// `SStrPrintf(dst, max, format, ...)`: at most `max - 1` characters and a
/// NUL (all of them for 0x7fffffff); the characters written.
fn printf(c: &mut Call) -> u64 {
    let (dst, max, fmt) = (c.arg(0), c.arg(1), c.arg(2));
    if dst == 0 || fmt == 0 || unsafe { mem::read_u32(OWN_PRINTF) } != 0 {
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
    mem::unmap(page);
    Ok(n)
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

fn to_int(c: &mut Call) -> u64 {
    let s = c.arg(0);
    if s == 0 {
        return original(c, TO_INT.name, &[s]);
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
        return original(c, TO_FLOAT.name, &[s]);
    }
    let v = parse_float(&mut X87::new(), &bytes(s));
    x87::push(f32::from_bits(v) as f64);
    0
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

pub const CMP: Replacement = Replacement { eax: false, name: "SStrCmp", at: 0x1503_3C60, starts: &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x57], pop: 12, handler: cmp, check: Some(check) };
pub const CMP_I: Replacement = Replacement { eax: false, name: "SStrCmpI", at: 0x1503_3CA0, starts: &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x57], pop: 12, handler: cmp_i, check: Some(check) };
pub const COPY: Replacement = Replacement { eax: false, name: "SStrCopy", at: 0x1503_3CE0, starts: &[0x8B, 0x4C, 0x24, 0x04, 0x8B, 0x54, 0x24, 0x08], pop: 12, handler: copy, check: Some(check) };
pub const LEN: Replacement = Replacement { eax: false, name: "SStrLen", at: 0x1503_3E50, starts: &[0x8B, 0x54, 0x24, 0x04, 0x85, 0xD2], pop: 4, handler: len, check: Some(check) };
pub const PRINTF: Replacement = Replacement { eax: false, name: "SStrPrintf", at: 0x1503_4150, starts: &[0x8B, 0x4C, 0x24, 0x0C, 0x57, 0x8B, 0x7C, 0x24, 0x08], pop: 0, handler: printf, check: Some(check) };
pub const TO_INT: Replacement = Replacement { eax: false, name: "SStrToInt", at: 0x1503_41D0, starts: &[0x8B, 0x54, 0x24, 0x04, 0x85, 0xD2], pop: 4, handler: to_int, check: Some(check_to_int) };
pub const TO_FLOAT: Replacement = Replacement { eax: false, name: "SStrToFloat", at: 0x1503_5220, starts: &[0x83, 0xEC, 0x08, 0x56, 0x8B, 0x74, 0x24, 0x10], pop: 4, handler: to_float, check: Some(check_to_float) };
