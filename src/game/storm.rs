//! Storm.dll's string functions (1.26a, by ordinal: SStrCopy #501, SStrLen
//! #506, SStrCmp #508, SStrCmpI #509, SStrPrintf #578) in Rust. Each is a
//! check of its pointers around the C library's function (strncmp,
//! _strnicmp, _vsnprintf ... ours already, `win/msvcr80.rs`): the game
//! calls them millions of times as a map loads (its tables' names compared,
//! copied, made), and each was Storm's code emulated and the library's
//! called from it. A null pointer (Storm's error, SErrSetLastError) is
//! left to the original.

use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::win::msvcr80::{bytes, cmp_at, put_bytes, with_format};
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

pub const CMP: Replacement = Replacement { eax: false, name: "SStrCmp", at: 0x1503_3C60, starts: &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x57], pop: 12, handler: cmp, check: Some(check) };
pub const CMP_I: Replacement = Replacement { eax: false, name: "SStrCmpI", at: 0x1503_3CA0, starts: &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x57], pop: 12, handler: cmp_i, check: Some(check) };
pub const COPY: Replacement = Replacement { eax: false, name: "SStrCopy", at: 0x1503_3CE0, starts: &[0x8B, 0x4C, 0x24, 0x04, 0x8B, 0x54, 0x24, 0x08], pop: 12, handler: copy, check: Some(check) };
pub const LEN: Replacement = Replacement { eax: false, name: "SStrLen", at: 0x1503_3E50, starts: &[0x8B, 0x54, 0x24, 0x04, 0x85, 0xD2], pop: 4, handler: len, check: Some(check) };
pub const PRINTF: Replacement = Replacement { eax: false, name: "SStrPrintf", at: 0x1503_4150, starts: &[0x8B, 0x4C, 0x24, 0x0C, 0x57, 0x8B, 0x7C, 0x24, 0x08], pop: 0, handler: printf, check: Some(check) };
