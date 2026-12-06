//! A field's metadata found by a name (Game.dll 1.26a): a column of an SLK
//! table (`Meta_Data`), a key of a profile (`Meta_Profile`). Each answer
//! is kept in the object's table at +0x1cc (Names_Find's kind) under a key
//! `"%c_%s_%d_%d"` ('D' or 'P', the name, two of the arguments); one not
//! kept yet is looked for through every field the object has (its count
//! +0x6f1a20, `Object_IndexId`, `Profile_Index`), each the guest's calls
//! into ours twice: millions in a map's loading, most of the time these
//! took (Last Guards: a second and more). The search done here, the
//! guest's own small functions (a field's name, its type, the table's new
//! entry, the object's virtual ones) called as they were.
//!
//! - `Meta_Data` (+0x7127a0, `thiscall`: the object; the name, the table's
//!   kind, a filter, the answer, a level; pops 0x14): kept under
//!   `D_<name>_<kind>_<filter>`. Not kept: "name" (kind 0) the object's
//!   +0x30, an id field's name (the list at 0x6f97b664) its +0x2c, else the
//!   fields in a table (`Profile_Index` not 0, its kind: 1-5 0, 6 1, 7 4,
//!   8 5, 9 2, 10 3, 11 6) of that kind (and the filter's, +0x44 the id,
//!   the kind, the filter) whose column names (+0x6f3700 of the field at a
//!   level) start like the name: each level's name (+0x6fa9c0) kept, the
//!   one that is the name the answer.
//! - `Meta_Profile` (+0x712430, `thiscall`: the object; the name, a type,
//!   two filters, the answer, a level; pops 0x18): kept under
//!   `P_<name>_<type>_<filter>`. Not kept: "Requirescount" of an object of
//!   kind 6 (+0x24) 'maxl', else the fields in a profile (`Profile_Index`
//!   0, the filters' +0x44) whose type at a level (+0x6faa90) is the type
//!   (or -1): their names kept, the one that is the name the answer.
//!
//! The answer (+4 the id, +8 the field's +0x34, +0xc the level) kept even
//! when nothing was found (0s).

use super::Replacement;
use super::names::find_name;
use super::objects::{INDEX_ID, index_id, profile_index};
use crate::cpu::{Call, Cpu};
use crate::win::msvcr80::{bytes, cmp_at};
use crate::{hook, mem};

/// The object's fields' count (`thiscall`: the object).
const COUNT: u32 = 0x6F6F_1A20;
/// A field at a level (`{0, id, its +0x34, level}`): its name in a
/// profile (`thiscall`: the object; it, a buffer, its size, 0), its
/// column's name (the same less the 0), its type (it).
const NAME: u32 = 0x6F6F_A9C0;
const COLUMN: u32 = 0x6F6F_3700;
const TYPE: u32 = 0x6F6F_AA90;
/// A new entry of a table (`thiscall`: the table; the hash, 0, 0).
const NEW_ENTRY: u32 = 0x6F70_ED80;
/// Storm's SMemFree (#403) and SStrDupA (#507), through Game.dll's
/// imports, and the source file name it gives them.
const FREE: u32 = 0x6F6E_B558;
const DUP: u32 = 0x6F6E_B5DC;
const SOURCE: u32 = 0x6F87_5C68;
/// "name", "Requirescount", the id fields' names (12, a null among them).
const NAME_KEY: u32 = 0x6F92_E41C;
const REQUIRES: u32 = 0x6F97_BD98;
const ID_NAMES: u32 = 0x6F97_B664;
/// 'maxl', the answer for "Requirescount".
const MAXL: u32 = 0x6D61_786C;

const SIZE: u32 = 0x400;

fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

fn wr(a: u32, v: u32) {
    unsafe { mem::write_u32(a, v) }
}

/// The guest's buffers a search uses (the original's on its stack): two
/// keys, two names, a field at a level. One set for each depth of calls
/// within calls (the object's virtual functions are the guest's).
struct Scratch {
    key0: u32,
    key: u32,
    column: u32,
    name: u32,
    field: u32,
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
    static DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct Depth;

impl Drop for Depth {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get() - 1);
    }
}

fn scratch() -> (Scratch, Depth) {
    let d = DEPTH.get();
    DEPTH.set(d + 1);
    let base = SCRATCH.with(|s| {
        let mut s = s.borrow_mut();
        while s.len() <= d {
            s.push(crate::win::heap::alloc(4 * SIZE + 0x10));
        }
        s[d]
    });
    (Scratch { key0: base, key: base + SIZE, column: base + 2 * SIZE, name: base + 3 * SIZE, field: base + 4 * SIZE }, Depth)
}

/// `"%c_%s_%d_%d"` into a buffer of `SIZE` (+0x6f3fc0's, SStrPrintf's).
fn put_key(at: u32, c: u8, name: &[u8], a: u32, b: u32) {
    use std::io::Write;
    let mut v = Vec::with_capacity(name.len() + 24);
    v.push(c);
    v.push(b'_');
    v.extend_from_slice(name);
    write!(v, "_{}_{}", a as i32, b as i32).unwrap();
    v.truncate(SIZE as usize - 1);
    v.push(0);
    unsafe { mem::write(at, &v) };
}

/// The answer kept under the key in the buffer `key` (a new entry, its
/// name a copy of the key's: Storm's).
fn keep(cpu: &mut dyn Cpu, table: u32, key: u32, id: u32, level: u32, x: u32) {
    let h = super::strings::storm_hash(bytes(key));
    let e = hook::call_fast(cpu, NEW_ENTRY, table, 0, &[h, 0, 0]);
    wr(e, h);
    let n = rd(e + 0x14);
    if n != key {
        if n != 0 {
            hook::call_fast(cpu, FREE, 0, 0, &[n, SOURCE, 0xA38, 0]);
        }
        let d = hook::call_fast(cpu, DUP, 0, 0, &[key, SOURCE, 0xA39]);
        wr(e + 0x14, d);
    }
    wr(e + 0x18, id);
    wr(e + 0x20, x);
    wr(e + 0x1C, level);
}

fn answer(out: u32, id: u32, level: u32, x: u32) {
    wr(out + 4, id);
    wr(out + 8, x);
    wr(out + 0xC, level);
}

/// SStrCmpI's 0 (the whole strings).
fn same(a: u32, b: u32) -> bool {
    cmp_at(a, b, 0x7FFF_FFFF, true) == 0
}

/// The object's virtual function at `off` called.
fn virt(cpu: &mut dyn Cpu, this: u32, off: u32, args: &[u32]) -> u32 {
    hook::call_fast(cpu, rd(rd(this) + off), this, 0, args)
}

fn field_id(cpu: &mut dyn Cpu, this: u32, i: u32) -> u32 {
    index_id(this, i).unwrap_or_else(|| hook::call_fast(cpu, INDEX_ID.at, this, 0, &[i]))
}

/// The field at a level `{0, id, its +0x34, level}` begun: its levels
/// (+0x38: one past `level` if it has more than that many), the first.
fn begin_field(cpu: &mut dyn Cpu, this: u32, f: u32, id: u32, level: u32) -> i32 {
    wr(f, 0);
    wr(f + 0xC, 0);
    wr(f + 4, id);
    let x = virt(cpu, this, 0x34, &[id]);
    wr(f + 8, x);
    let mut levels = virt(cpu, this, 0x38, &[id]) as i32;
    if levels > 0 && levels <= level as i32 {
        levels = level as i32;
    }
    levels
}

/// The level a field at `k` (counted down from its levels less 1) is
/// asked at: 0 for one without levels.
fn level_of(levels: i32, k: i32) -> u32 {
    if levels == 0 { 0 } else { (k + 1) as u32 }
}

fn data(cpu: &mut dyn Cpu, this: u32, name: u32, kind: u32, filter: u32, out: u32, level: u32) {
    let table = this + 0x1CC;
    let (s, _depth) = scratch();
    put_key(s.key0, b'D', bytes(name), kind, filter);
    let e = find_name(table, bytes(s.key0));
    if e != 0 {
        return answer(out, rd(e + 0x18), rd(e + 0x1C), rd(e + 0x20));
    }
    let (mut id, mut lv, mut x) = (0, 0, 0);
    'found: {
        if kind == 0 && same(name, NAME_KEY) {
            id = virt(cpu, this, 0x30, &[]);
            if id != 0 {
                break 'found;
            }
        }
        for k in 0..12 {
            let p = rd(ID_NAMES + 4 * k);
            if p != 0 && same(name, p) {
                id = virt(cpu, this, 0x2C, &[]);
                if id != 0 {
                    break 'found;
                }
                break;
            }
        }
        let n = hook::call_fast(cpu, COUNT, this, 0, &[]) as i32;
        for i in 0..n.max(0) as u32 {
            let fid = field_id(cpu, this, i);
            let p = profile_index(cpu, this, fid);
            if p == 0 {
                continue;
            }
            if filter != 0 && virt(cpu, this, 0x44, &[fid, kind, filter]) == 0 {
                continue;
            }
            let of = match p {
                1..=5 => 0,
                6 => 1,
                7 => 4,
                8 => 5,
                9 => 2,
                10 => 3,
                11 => 6,
                _ => -1i32,
            };
            if kind != of as u32 {
                continue;
            }
            let levels = begin_field(cpu, this, s.field, fid, level);
            let mut k = if levels == 0 { 0 } else { levels - 1 };
            while k >= 0 {
                wr(s.field + 0xC, level_of(levels, k));
                hook::call_fast(cpu, COLUMN, this, 0, &[s.field, s.column, SIZE]);
                let len = bytes(s.column).len();
                if cmp_at(s.column, name, len, true) != 0 {
                    break;
                }
                hook::call_fast(cpu, NAME, this, 0, &[s.field, s.name, SIZE, 0]);
                put_key(s.key, b'D', bytes(s.name), kind, filter);
                let kept = find_name(table, bytes(s.key));
                let at = rd(s.field + 0xC);
                if kept == 0 {
                    keep(cpu, table, s.key, fid, at, rd(s.field + 8));
                }
                if same(s.name, name) {
                    (id, lv, x) = (fid, at, rd(s.field + 8));
                    break;
                }
                k -= 1;
            }
            if id != 0 {
                break;
            }
        }
    }
    keep(cpu, table, s.key0, id, lv, x);
    answer(out, id, lv, x)
}

#[allow(clippy::too_many_arguments)]
fn profile(cpu: &mut dyn Cpu, this: u32, name: u32, ty: u32, fa: u32, fb: u32, out: u32, level: u32) {
    let table = this + 0x1CC;
    let (s, _depth) = scratch();
    put_key(s.key0, b'P', bytes(name), ty, fb);
    let e = find_name(table, bytes(s.key0));
    if e != 0 {
        return answer(out, rd(e + 0x18), rd(e + 0x1C), rd(e + 0x20));
    }
    let (mut id, mut lv, mut x) = (0, 0, 0);
    if virt(cpu, this, 0x24, &[]) == 6 && same(name, REQUIRES) {
        id = MAXL;
    } else {
        let n = hook::call_fast(cpu, COUNT, this, 0, &[]) as i32;
        for i in 0..n.max(0) as u32 {
            let fid = field_id(cpu, this, i);
            if profile_index(cpu, this, fid) != 0 {
                continue;
            }
            if fb != 0 && virt(cpu, this, 0x44, &[fid, fa, fb]) == 0 {
                continue;
            }
            let levels = begin_field(cpu, this, s.field, fid, level);
            let mut k = if levels == 0 { 0 } else { levels - 1 };
            while k >= 0 {
                wr(s.field + 0xC, level_of(levels, k));
                let t = hook::call_fast(cpu, TYPE, this, 0, &[s.field]);
                if t != u32::MAX && t != ty {
                    k -= 1;
                    continue;
                }
                hook::call_fast(cpu, NAME, this, 0, &[s.field, s.name, SIZE, 0]);
                put_key(s.key, b'P', bytes(s.name), ty, fb);
                let kept = find_name(table, bytes(s.key));
                let at = rd(s.field + 0xC);
                if kept == 0 {
                    keep(cpu, table, s.key, fid, at, rd(s.field + 8));
                }
                if same(s.name, name) {
                    (id, lv, x) = (fid, at, rd(s.field + 8));
                    break;
                }
                k -= 1;
            }
            if id != 0 {
                break;
            }
        }
    }
    keep(cpu, table, s.key0, id, lv, x);
    answer(out, id, lv, x)
}

fn data_h(c: &mut Call) -> u64 {
    let a: Vec<u32> = (0..5).map(|i| c.arg(i)).collect();
    data(c.cpu, c.ecx, a[0], a[1], a[2], a[3], a[4]);
    0
}

fn profile_h(c: &mut Call) -> u64 {
    let a: Vec<u32> = (0..6).map(|i| c.arg(i)).collect();
    profile(c.cpu, c.ecx, a[0], a[1], a[2], a[3], a[4], a[5]);
    0
}

pub const DATA: Replacement = Replacement {
    eax: false,
    name: "Meta_Data",
    at: 0x6F71_27A0,
    starts: &[0xB8, 0x40, 0x10, 0x00, 0x00, 0xE8],
    pop: 0x14,
    handler: data_h,
    check: None,
};

pub const PROFILE: Replacement = Replacement {
    eax: false,
    name: "Meta_Profile",
    at: 0x6F71_2430,
    starts: &[0x81, 0xEC, 0x40, 0x0C, 0x00, 0x00, 0xA1, 0x40, 0xE1, 0xAA, 0x6F],
    pop: 0x18,
    handler: profile_h,
    check: None,
};
