//! A field's metadata found by a name (Game.dll 1.26a): a column of an SLK
//! table (`Meta_Data`), a key of a profile (`Meta_Profile`). Each answer
//! is kept in the object's table at +0x1cc (Names_Find's kind) under a key
//! `"%c_%s_%d_%d"` ('D' or 'P', the name, two of the arguments); one not
//! kept yet is looked for through every field the object has (its count
//! +0x6f1a20, `Object_IndexId`, `Profile_Index`), each the guest's calls
//! into ours twice: millions in a map's loading, most of the time these
//! took (Last Guards: a second and more). The search done here.
//!
//! What a field is (`Field`: its group, column, levels, its names and types
//! at them, the ids it's only for) is the object's own and never changes:
//! asked of the guest once an object (`Index`), not for each name and each
//! unit; what's kept is the same, in the same order. An object's index is
//! good while its table has the first key kept since it was made (one freed,
//! another at its place: a table without it). `WC3RUN_META=check`: made
//! anew at every 16th search and compared.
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
use super::objects::{INDEX_ID, field_text, index_id, layer_ids, list_names, profile_index};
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

/// `"%c_%s_%d_%d"`, for a buffer of `SIZE` (+0x6f3fc0's, SStrPrintf's).
fn key_of(c: u8, name: &[u8], a: u32, b: u32) -> Vec<u8> {
    use std::io::Write;
    let mut v = Vec::with_capacity(name.len() + 24);
    v.push(c);
    v.push(b'_');
    v.extend_from_slice(name);
    write!(v, "_{}_{}", a as i32, b as i32).unwrap();
    v.truncate(SIZE as usize - 1);
    v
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

/// Whether a field is for an id (+0x44: the field, the kind, the id): its
/// list at 0x17 empty or with the id (`Object_ListHas`, 1 an empty one),
/// and the one at 0x18 without it (+0x6fed00: 0 an empty one).
const IS_FOR: u32 = 0x6F6F_EDE0;

/// A field of an object.
#[derive(Clone, PartialEq, Debug)]
struct Field {
    id: u32,
    /// Its table (`Profile_Index`).
    group: u32,
    x: u32,
    levels: i32,
    column: Vec<u8>,
    /// The ids it's only for, those it isn't for (asked where they count: a
    /// table without such ids hasn't those columns).
    ids: Option<[Vec<u8>; 2]>,
    /// At a level: its type, its name.
    at: Vec<Option<(u32, Vec<u8>)>>,
}

impl Field {
    fn read(cpu: &mut dyn Cpu, this: u32, i: u32, s: &Scratch) -> Field {
        let id = index_id(this, i).unwrap_or_else(|| hook::call_fast(cpu, INDEX_ID.at, this, 0, &[i]));
        let group = profile_index(cpu, this, id);
        let x = virt(cpu, this, 0x34, &[id]);
        let levels = virt(cpu, this, 0x38, &[id]) as i32;
        let mut f = Field { id, group, x, levels, column: Vec::new(), ids: None, at: Vec::new() };
        f.put(s, 0);
        hook::call_fast(cpu, COLUMN, this, 0, &[s.field, s.column, SIZE]);
        f.column = bytes(s.column).to_vec();
        f
    }

    /// The field at a level as the guest's functions take it.
    fn put(&self, s: &Scratch, level: u32) {
        wr(s.field, 0);
        wr(s.field + 4, self.id);
        wr(s.field + 8, self.x);
        wr(s.field + 0xC, level);
    }

    fn ids(&mut self, cpu: &mut dyn Cpu, this: u32) -> &[Vec<u8>; 2] {
        let id = self.id;
        self.ids.get_or_insert_with(|| [0x17, 0x18].map(|at| field_text(cpu, this, id, at).to_vec()))
    }

    /// Its type and name at a level.
    fn at(&mut self, cpu: &mut dyn Cpu, this: u32, s: &Scratch, level: u32) -> &(u32, Vec<u8>) {
        let i = level as usize;
        if self.at.len() <= i {
            self.at.resize(i + 1, None);
        }
        if self.at[i].is_none() {
            self.put(s, level);
            let ty = hook::call_fast(cpu, TYPE, this, 0, &[s.field]);
            hook::call_fast(cpu, NAME, this, 0, &[s.field, s.name, SIZE, 0]);
            self.at[i] = Some((ty, bytes(s.name).to_vec()));
        }
        self.at[i].as_ref().unwrap()
    }

    /// The levels it's asked at (one past `level` if it has more than none
    /// but not that many), the last first.
    fn asked(&self, level: u32) -> impl Iterator<Item = u32> + use<> {
        let mut levels = self.levels;
        if levels > 0 && levels <= level as i32 {
            levels = level as i32;
        }
        // (Below 0: none.)
        let last = if levels == 0 { 0 } else { levels - 1 };
        (0..=last).rev().map(move |k| if levels == 0 { 0 } else { (k + 1) as u32 })
    }
}

/// An object's fields, as they are in it.
#[derive(Clone, PartialEq, Debug)]
struct Index {
    count: i32,
    list: u32,
    /// The first key kept in the object's table since.
    witness: Vec<u8>,
    fields: Vec<Field>,
}

thread_local! {
    static INDEXES: std::cell::RefCell<std::collections::HashMap<u32, Index>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

fn checking() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("WC3RUN_META").is_ok_and(|v| v == "check"))
}

fn read_index(cpu: &mut dyn Cpu, this: u32, count: i32, s: &Scratch) -> Index {
    let fields = (0..count.max(0) as u32).map(|i| Field::read(cpu, this, i, s)).collect();
    Index { count, list: rd(this + 0x190), witness: Vec::new(), fields }
}

/// The object's index, taken out while it's used (the guest's functions
/// may search too): [`put_back`] after.
fn take_index(cpu: &mut dyn Cpu, this: u32, s: &Scratch) -> Index {
    let count = hook::call_fast(cpu, COUNT, this, 0, &[]) as i32;
    let had = INDEXES.with(|m| m.borrow_mut().remove(&this));
    let good = had.filter(|x| x.count == count && x.list == rd(this + 0x190) && find_name(this + 0x1CC, &x.witness) != 0);
    let Some(mut x) = good else { return read_index(cpu, this, count, s) };
    if checking() {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 16 == 0 {
            let mut now = read_index(cpu, this, count, s);
            for (a, b) in now.fields.iter_mut().zip(&mut x.fields) {
                for l in 0..b.at.len() as u32 {
                    if b.at[l as usize].is_some() {
                        a.at(cpu, this, s, l);
                    }
                }
                a.at.resize(b.at.len(), None);
                if b.ids.is_some() {
                    a.ids(cpu, this);
                }
                if a != b {
                    log::error!("meta: object {this:#x}: a field was {b:?}, is {a:?}");
                }
            }
        }
    }
    x
}

/// (`key`: what was kept by the search.)
fn put_back(this: u32, mut x: Index, key: &[u8]) {
    if x.witness.is_empty() {
        x.witness = key.to_vec();
    }
    INDEXES.with(|m| m.borrow_mut().insert(this, x));
}

/// Whether fields are for the id asked: the ids it goes by (the game's
/// layer, `Objects_LayerId`) asked once a search.
struct For {
    kind: u32,
    id: u32,
    by: Option<[u32; 2]>,
}

impl For {
    fn is(&mut self, cpu: &mut dyn Cpu, this: u32, f: &mut Field) -> bool {
        if self.id == 0 {
            return true;
        }
        if rd(rd(this) + 0x44) != IS_FOR {
            return virt(cpu, this, 0x44, &[f.id, self.kind, self.id]) != 0;
        }
        let [only, not] = f.ids(cpu, this);
        (only.is_empty() || self.among(cpu, only)) && (not.is_empty() || !self.among(cpu, not))
    }

    fn among(&mut self, cpu: &mut dyn Cpu, list: &[u8]) -> bool {
        list_names(list, self.id) || {
            let by = *self.by.get_or_insert_with(|| layer_ids(cpu, 0, self.id));
            by.iter().any(|&b| list_names(list, b))
        }
    }
}

/// The key put where the guest reads it, and the answer kept.
fn keep_as(cpu: &mut dyn Cpu, table: u32, at: u32, key: &[u8], id: u32, level: u32, x: u32) {
    unsafe {
        mem::write(at, key);
        mem::write(at + key.len() as u32, &[0]);
    }
    keep(cpu, table, at, id, level, x);
}

fn data(cpu: &mut dyn Cpu, this: u32, name: u32, kind: u32, filter: u32, out: u32, level: u32) {
    let table = this + 0x1CC;
    let key0 = key_of(b'D', bytes(name), kind, filter);
    let e = find_name(table, &key0);
    if e != 0 {
        return answer(out, rd(e + 0x18), rd(e + 0x1C), rd(e + 0x20));
    }
    let (s, _depth) = scratch();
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
        let name = bytes(name).to_vec();
        let mut index = take_index(cpu, this, &s);
        let mut of = For { kind, id: filter, by: None };
        for f in &mut index.fields {
            let group = match f.group {
                0 => continue,
                1..=5 => 0,
                6 => 1,
                7 => 4,
                8 => 5,
                9 => 2,
                10 => 3,
                11 => 6,
                _ => -1i32,
            };
            let n = f.column.len();
            if kind != group as u32 || name.len() < n || !name[..n].eq_ignore_ascii_case(&f.column) || !of.is(cpu, this, f) {
                continue;
            }
            for at in f.asked(level) {
                let (_, full) = f.at(cpu, this, &s, at);
                let key = key_of(b'D', full, kind, filter);
                let is = full.eq_ignore_ascii_case(&name);
                if find_name(table, &key) == 0 {
                    keep_as(cpu, table, s.key, &key, f.id, at, f.x);
                }
                if is {
                    (id, lv, x) = (f.id, at, f.x);
                    break;
                }
            }
            if id != 0 {
                break;
            }
        }
        put_back(this, index, &key0);
    }
    keep_as(cpu, table, s.key0, &key0, id, lv, x);
    answer(out, id, lv, x)
}

#[allow(clippy::too_many_arguments)]
fn profile(cpu: &mut dyn Cpu, this: u32, name: u32, ty: u32, fa: u32, fb: u32, out: u32, level: u32) {
    let table = this + 0x1CC;
    let key0 = key_of(b'P', bytes(name), ty, fb);
    let e = find_name(table, &key0);
    if e != 0 {
        return answer(out, rd(e + 0x18), rd(e + 0x1C), rd(e + 0x20));
    }
    let (s, _depth) = scratch();
    let (mut id, mut lv, mut x) = (0, 0, 0);
    if virt(cpu, this, 0x24, &[]) == 6 && same(name, REQUIRES) {
        id = MAXL;
    } else {
        let name = bytes(name).to_vec();
        let mut index = take_index(cpu, this, &s);
        let mut of = For { kind: fa, id: fb, by: None };
        for f in &mut index.fields {
            if f.group != 0 || !of.is(cpu, this, f) {
                continue;
            }
            for at in f.asked(level) {
                let (t, full) = f.at(cpu, this, &s, at);
                if *t != u32::MAX && *t != ty {
                    continue;
                }
                let key = key_of(b'P', full, ty, fb);
                let is = full.eq_ignore_ascii_case(&name);
                if find_name(table, &key) == 0 {
                    keep_as(cpu, table, s.key, &key, f.id, at, f.x);
                }
                if is {
                    (id, lv, x) = (f.id, at, f.x);
                    break;
                }
            }
            if id != 0 {
                break;
            }
        }
        put_back(this, index, &key0);
    }
    keep_as(cpu, table, s.key0, &key0, id, lv, x);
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
