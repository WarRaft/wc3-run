//! Two of Game.dll's (1.26a) that a map's loading calls millions of times,
//! each a few instructions around Storm's, now ours (Storm's hash and
//! comparison were already, `strings.rs`, `storm.rs`: the calls between
//! were what was left).
//!
//! - `Names_Find` (+0x706b40, `thiscall`: the table; the name; pops 4): a
//!   hash table of named entries (the hash's mask at +0x24, -1 empty; its
//!   buckets at +0x1c, 12 bytes each: the link's offset in an entry at +0,
//!   the first entry at +8, none if not above 0), an entry's hash at +0 and
//!   name at +0x14; the entry with the name (SStrHashHT equal, SStrCmpI
//!   0), 0 if none.
//! - `Slk_Value` (+0x4cb320, `thiscall`: a table read; the column, the
//!   row; pops 8): the cell's text (+0x14: rows of 0x61 pointers, the
//!   first at +4) as a value at +0x2c, its type there ('B' blank, 'S' a
//!   string: the pointer at +0x30; 'I' atoi's; 'F' SoftFloat_Parse's, a
//!   '.', 'd', 'D', 'e' or 'E' in it); +0x2c returned.

use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::win::msvcr80::cmp_at;
use crate::{hook, mem};

fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

/// The entry, or `None` if Storm's would be asked about a null name (its
/// error's way: the original's).
fn find(table: u32, name: u32) -> Option<u32> {
    let mask = rd(table + 0x24);
    if mask == u32::MAX {
        return Some(0);
    }
    if name == 0 {
        return None;
    }
    let h = super::strings::storm_hash_at(name);
    let bucket = rd(table + 0x1C) + (h & mask) * 12;
    let first = rd(bucket + 8) as i32;
    let mut e = if first < 1 { 0 } else { first };
    while e > 0 {
        let at = e as u32;
        if rd(at) == h {
            let n = rd(at + 0x14);
            if n == 0 {
                return None;
            }
            if cmp_at(n, name, 0x7FFF_FFFF, true) == 0 {
                return Some(at);
            }
        }
        e = rd(at.wrapping_add(rd(bucket)) + 4) as i32;
    }
    Some(0)
}

/// `find` of a name not in the guest's memory (not null, no NUL in it).
pub(super) fn find_name(table: u32, name: &[u8]) -> u32 {
    let mask = rd(table + 0x24);
    if mask == u32::MAX {
        return 0;
    }
    let h = super::strings::storm_hash(name);
    let bucket = rd(table + 0x1C) + (h & mask) * 12;
    let first = rd(bucket + 8) as i32;
    let mut e = if first < 1 { 0 } else { first };
    while e > 0 {
        let at = e as u32;
        if rd(at) == h {
            let n = rd(at + 0x14);
            // (A null name: Storm's error's way, the original's: as not found.)
            if n != 0 && same_folded(n, name) {
                return at;
            }
        }
        e = rd(at.wrapping_add(rd(bucket)) + 4) as i32;
    }
    0
}

/// The C string at `p` is `name`, case aside (SStrCmpI's 0).
fn same_folded(p: u32, name: &[u8]) -> bool {
    let s = unsafe { std::ffi::CStr::from_ptr(p as usize as *const std::ffi::c_char) }.to_bytes();
    s.eq_ignore_ascii_case(name)
}

/// `"%s_%d"` of an id (its four bytes, to the first 0) and a level.
pub(super) fn level_name(id: u32, level: u32, out: &mut [u8; 32]) -> usize {
    use std::io::Write;
    let b = id.to_le_bytes();
    let n = b.iter().position(|&c| c == 0).unwrap_or(4);
    out[..n].copy_from_slice(&b[..n]);
    let mut w = &mut out[n..];
    write!(w, "_{}", level as i32).unwrap();
    32 - w.len()
}

/// An object's value of a field at a level, kept (Game.dll +0x711520,
/// `thiscall`: the object; the field's id, the level; pops 8): with its
/// keeping on (+0x1a0) the name `"%s_%d"` of the id and level (SStrPrintf)
/// looked up in its table (+0x1a4, `Names_Find`): found, its value (+0x18
/// of the entry). Not found (worked out and kept) or keeping off: the
/// original's.
fn level_value_h(c: &mut Call) -> u64 {
    let (this, id, level) = (c.ecx, c.arg(0), c.arg(1));
    if rd(this + 0x1A0) != 0 {
        let mut name = [0u8; 32];
        let n = level_name(id, level, &mut name);
        let e = find_name(this + 0x1A4, &name[..n]);
        if e != 0 {
            return rd(e + 0x18) as u64;
        }
    }
    if super::shadowing() {
        super::decline();
        return 0;
    }
    hook::call_fast(c.cpu, super::original_of(LEVEL_VALUE.name).expect("the original's way"), this, 0, &[id, level]) as u64
}

fn find_h(c: &mut Call) -> u64 {
    let name = c.arg(0);
    match find(c.ecx, name) {
        Some(e) => e as u64,
        None => hook::call_fast(c.cpu, super::original_of(FIND.name).expect("the original's way"), c.ecx, 0, &[name]) as u64,
    }
}

/// The value read into `this` (+0x2c): +0x2c.
pub(super) fn value(this: u32, col: u32, row: u32) -> u32 {
    let s = rd(rd(this + 0x14) + 4 + row.wrapping_mul(0x61).wrapping_add(col).wrapping_mul(4));
    let text = crate::win::msvcr80::bytes(s);
    let (kind, v) = match text.first() {
        None => (b'B', 0),
        Some(&c) if !(c.is_ascii_digit() || c == b'.' || c == b'-') => (b'S', s),
        Some(_) if text.iter().any(|c| matches!(c, b'.' | b'd' | b'D' | b'e' | b'E')) => (b'F', super::strings::parse_real(text)),
        Some(_) => (b'I', crate::win::msvcr80::atoi(text)),
    };
    unsafe {
        mem::write(this + 0x2C, &[kind]);
        mem::write_u32(this + 0x30, v);
    }
    this + 0x2C
}

fn value_h(c: &mut Call) -> u64 {
    value(c.ecx, c.arg(0), c.arg(1)) as u64
}

/// The original and ours on a table of names (buckets of every length,
/// names differing in case, names not there) and on cells of every kind.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x40000, false).map_err(|e| e.to_string())?;
    let r = check_in(cpu, page);
    mem::unmap(page);
    r
}

fn check_in(cpu: &mut dyn Cpu, page: u32) -> Result<usize, String> {
    let put = |at: u32, s: &[u8]| unsafe {
        mem::write(at, s);
        mem::write(at + s.len() as u32, &[0]);
    };
    let mut n = 0;
    // A table: 8 buckets, the link at +8 of an entry (entries 0x20 bytes).
    let (table, buckets, entries, strs) = (page, page + 0x100, page + 0x1000, page + 0x8000);
    let names: Vec<Vec<u8>> = (0..200).map(|i| format!("Name{i}_{}", "x".repeat(i % 13)).into_bytes()).collect();
    unsafe {
        mem::write_u32(table + 0x24, 7);
        mem::write_u32(table + 0x1C, buckets);
        for b in 0..8 {
            mem::write_u32(buckets + b * 12, 8);
            mem::write_u32(buckets + b * 12 + 8, 0);
        }
    }
    let mut tails = [0u32; 8];
    for (i, name) in names.iter().enumerate().take(150) {
        let s = strs + i as u32 * 0x40;
        put(s, name);
        let e = entries + i as u32 * 0x20;
        let h = super::strings::storm_hash_at(s);
        let b = buckets + (h & 7) * 12;
        unsafe {
            mem::write_u32(e, h);
            mem::write_u32(e + 0x14, s);
            mem::write_u32(e + 8 + 4, 0);
            let tail = tails[(h & 7) as usize];
            if tail == 0 { mem::write_u32(b + 8, e) } else { mem::write_u32(tail + 8 + 4, e) }
        }
        tails[(h & 7) as usize] = e;
    }
    let q = strs + 0x7000;
    for (i, name) in names.iter().enumerate() {
        for v in [name.clone(), name.to_ascii_uppercase(), name.iter().map(|&c| if c == b'_' { b'/' } else { c }).collect()] {
            put(q, &v);
            let theirs = hook::call_fast(cpu, FIND.at, table, 0, &[q]);
            let ours = find(table, q).unwrap_or(u32::MAX);
            if theirs != ours {
                return Err(format!("Names_Find {:?} ({i}): the original {theirs:#x}, ours {ours:#x}", String::from_utf8_lossy(&v)));
            }
            n += 1;
        }
    }
    unsafe { mem::write_u32(table + 0x24, u32::MAX) };
    if hook::call_fast(cpu, FIND.at, table, 0, &[q]) != 0 || find(table, q) != Some(0) {
        return Err("Names_Find on an empty table".into());
    }
    // Kept values: an object whose table (the one above) has "<id>_<level>"
    // names; found (a value, 0) and, keeping on, by ours and the original
    // alike (a name not there is the original's either way).
    let obj = page + 0x38000;
    let kept: Vec<(u32, i32, u32)> = vec![(u32::from_le_bytes(*b"AHbz"), 1, 0x1234), (u32::from_le_bytes(*b"AHbz"), 2, 0), (u32::from_le_bytes(*b"hfoo"), -1, 0xDEAD), (u32::from_le_bytes(*b"A0\0\0"), 10, 7), (u32::from_le_bytes(*b"x\0yz"), 3, 9)];
    unsafe {
        mem::write_u32(obj + 0x1A0, 1);
        mem::write(obj + 0x1A4, &mem::slice(table, 0x28).to_vec());
        mem::write_u32(obj + 0x1A4 + 0x24, 7);
    }
    for (i, &(id, level, v)) in kept.iter().enumerate() {
        let mut name = [0u8; 32];
        let k = level_name(id, level as u32, &mut name);
        let s = strs + 0x7800 + i as u32 * 0x20;
        put(s, &name[..k]);
        let e = entries + (150 + i as u32) * 0x20;
        let h = super::strings::storm_hash_at(s);
        unsafe {
            mem::write_u32(e, h);
            mem::write_u32(e + 0x14, s);
            mem::write_u32(e + 0x18, v);
            let b = buckets + (h & 7) * 12;
            mem::write_u32(e + 8 + 4, mem::read_u32(b + 8));
            mem::write_u32(b + 8, e);
        }
    }
    for &(id, level, v) in &kept {
        let theirs = hook::call_fast(cpu, LEVEL_VALUE.at, obj, 0, &[id, level as u32]);
        let mut name = [0u8; 32];
        let k = level_name(id, level as u32, &mut name);
        let e = find_name(obj + 0x1A4, &name[..k]);
        let ours = if e == 0 { None } else { Some(rd(e + 0x18)) };
        if ours != Some(theirs) || theirs != v {
            return Err(format!("LevelValue {:?}: the original {theirs:#x}, ours {ours:x?}", String::from_utf8_lossy(&name[..k])));
        }
        n += 1;
    }
    // Cells.
    let (this, rows, texts) = (page + 0x20000, page + 0x21000, page + 0x30000);
    let cells: &[&[u8]] = &[b"", b"0", b"12", b"-7", b"1.5", b".5", b"-", b"-.25", b"3e2", b"7d", b"1D", b"2E1", b"abc", b"_x", b"+1", b" 1", b"99999999999", b"12abc", b"1.2.3", b"0.000001", b"-0", b"123456789.987"];
    unsafe { mem::write_u32(this + 0x14, rows) };
    for (i, cell) in cells.iter().enumerate() {
        let s = texts + i as u32 * 0x20;
        put(s, cell);
        let (col, row) = (i as u32 % 5, i as u32 / 5);
        unsafe { mem::write_u32(rows + 4 + (row * 0x61 + col) * 4, s) };
        unsafe { mem::write(this + 0x2C, &[0xAA; 8]) };
        let rt = hook::call_fast(cpu, VALUE.at, this, 0, &[col, row]);
        let theirs = unsafe { mem::slice(this + 0x2C, 8) }.to_vec();
        unsafe { mem::write(this + 0x2C, &[0xAA; 8]) };
        let ro = value(this, col, row);
        let ours = unsafe { mem::slice(this + 0x2C, 8) }.to_vec();
        if rt != ro || theirs[0] != ours[0] || theirs[4..] != ours[4..] {
            return Err(format!("Slk_Value {:?}: the original {rt:#x} {theirs:x?}, ours {ro:#x} {ours:x?}", String::from_utf8_lossy(cell)));
        }
        n += 1;
    }
    Ok(n)
}

pub const FIND: Replacement = Replacement {
    eax: false,
    name: "Names_Find",
    at: 0x6F70_6B40,
    starts: &[0x57, 0x8B, 0xF9, 0x83, 0x7F, 0x24, 0xFF],
    pop: 4,
    handler: find_h,
    check: Some(check),
};

pub const LEVEL_VALUE: Replacement = Replacement {
    eax: false,
    name: "LevelValue",
    at: 0x6F71_1520,
    starts: &[0x81, 0xEC, 0x10, 0x01, 0x00, 0x00, 0xA1, 0x40, 0xE1, 0xAA, 0x6F],
    pop: 8,
    handler: level_value_h,
    check: Some(check),
};

pub const VALUE: Replacement = Replacement {
    eax: false,
    name: "Slk_Value",
    at: 0x6F4C_B320,
    starts: &[0x8B, 0x44, 0x24, 0x08, 0x6B, 0xC0, 0x61],
    pop: 8,
    handler: value_h,
    check: Some(check),
};
