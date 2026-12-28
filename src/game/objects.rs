//! An object's fields read from its SLK rows (Game.dll 1.26a), each a
//! chain of small functions the loading calls millions of times (a
//! unit's, an ability's text, number at a level): done in one here, the
//! guest's calls into ours (`LevelValue`, `Slk_Value`, SStrCopy) and the
//! virtual calls between gone.
//!
//! - `Slk_Cell` (+0x4cb3f0, `thiscall`: an SLK table, vtable 0x6f954a08;
//!   the column, the row; pops 8): the cell's value (`Slk_Value` of its
//!   reader, +0x60) if the column is below the reader's columns (+0x28,
//!   the vtable's +0xc) and the row below its rows (+0x24, +0x10), else 0.
//! - A row's cell (+0x4c8820 its text, +0x4c8790 its integer; `fastcall`:
//!   the row, the field): the row's table at +0x20 and its index at +0x24,
//!   the field's column at +0x24, the cell got by the table's +0x14
//!   (`Slk_Cell`); a text its 'S' value, an integer its 'I' value or its
//!   'F' value made an integer (`_ftol2`: toward 0, 0x80000000 out of
//!   range), else 0.
//! - `Object_Text` (+0x711770, `thiscall`: the object; the field's id, the
//!   field, the level, a buffer, its size; pops 0x14): the buffer emptied,
//!   the row (`LevelValue`) its text copied in (SStrCopy) and, starting
//!   `WESTRING_`, made the editor's string (+0x71a610, `fastcall`: the
//!   buffer, its size); whether there was a text.
//! - `Object_Int` (+0x7117d0, `thiscall`: the object; the id, the field,
//!   the level; pops 0xc): the row's integer.
//! - `Object_TextAt` (+0x711890; the id, a field's index, a buffer, its
//!   size; pops 0x10) and `Object_IntAt` (+0x7118c0; the id, the index;
//!   pops 8): the field and level at that index of the object's list
//!   (+0x190, 0x6c bytes each) given to `Object_Text`, `Object_Int`.
//!
//! The object's row released after (+0x6f1a00) when it keeps none
//! (+0x1a0 0): left to the original, as a row not kept yet, one that's 0,
//! a table of another kind.

use super::Replacement;
use super::names::{find_name, level_name, value};
use crate::cpu::{Call, Cpu};
use crate::win::msvcr80::{bytes, put_bytes};
use crate::{hook, mem};

/// The SLK table's vtable, and what it has at +0xc, +0x10, +0x14.
const SLK_VTABLE: u32 = 0x6F95_4A08;
const COLUMNS: u32 = 0x6F4C_B300;
const ROWS: u32 = 0x6F4C_B310;
/// The editor's strings (`WESTRING_...`) made the text they stand for.
const WESTRING: u32 = 0x6F71_A610;

fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

/// `Slk_Cell` of `table`: None if it isn't the SLK table we know.
fn cell(table: u32, col: u32, row: u32) -> Option<u32> {
    let vt = rd(table);
    if rd(vt + 0xC) != COLUMNS || rd(vt + 0x10) != ROWS {
        return None;
    }
    let reader = rd(table + 0x60);
    if (col as i32) < 0 || col as i32 >= rd(reader + 0x28) as i32 || (row as i32) < 0 || row as i32 >= rd(reader + 0x24) as i32 {
        return Some(0);
    }
    Some(value(reader, col, row))
}

/// A row's cell for a field (its table's +0x14 `Slk_Cell`): None if not.
fn row_cell(row: u32, field: u32) -> Option<u32> {
    let table = rd(row + 0x20);
    if rd(rd(table) + 0x14) != SLK_CELL.at {
        return None;
    }
    cell(table, rd(field + 0x24), rd(row + 0x24))
}

/// The object's kept row for an id at a level: None if it's the
/// original's to give (not kept, keeping off, 0).
fn kept_row(this: u32, id: u32, level: u32) -> Option<u32> {
    if rd(this + 0x1A0) == 0 {
        return None;
    }
    let mut name = [0u8; 32];
    let n = level_name(id, level, &mut name);
    let e = find_name(this + 0x1A4, &name[..n]);
    if e == 0 {
        return None;
    }
    Some(rd(e + 0x18)).filter(|&r| r != 0)
}

/// The object's kept row by an index (+0x711630: `"INDEX_%04d"`): None
/// if it's the original's to give.
fn kept_index_row(this: u32, index: u32) -> Option<u32> {
    if rd(this + 0x1A0) == 0 {
        return None;
    }
    // (On the stack: a `format!` was an allocation a call, millions.)
    use std::io::Write;
    let mut name = [0u8; 24];
    let mut w = &mut name[..];
    write!(w, "INDEX_{:04}", index as i32).unwrap();
    let n = 24 - w.len();
    let e = find_name(this + 0x1A4, &name[..n]);
    if e == 0 {
        return None;
    }
    Some(rd(e + 0x18)).filter(|&r| r != 0)
}

/// Four characters made an id as Game.dll's +0x6f19e0 does (each byte
/// sign-extended, the first the lowest).
fn id_of(p: u32) -> u32 {
    let b = unsafe { mem::slice(p, 4) };
    let sx = |i: usize| b[i] as i8 as i32 as u32;
    (((sx(3) << 8 | sx(2)) << 8 | sx(1)) << 8) | sx(0)
}

/// `Object_IndexId` (+0x711720, `thiscall`: the object; an index; pops 4):
/// the id its row at the index has in the object's id field (+0x11c), 0 if
/// none.
pub(super) fn index_id(this: u32, index: u32) -> Option<u32> {
    let row = kept_index_row(this, index)?;
    let v = row_cell(row, rd(this + 0x11C))?;
    let t = if v != 0 && unsafe { *(v as usize as *const u8) } == b'S' { rd(v + 4) } else { 0 };
    Some(if t == 0 { 0 } else { id_of(t) })
}

fn index_id_h(c: &mut Call) -> u64 {
    let index = c.arg(0);
    match index_id(c.ecx, index) {
        Some(v) => v as u64,
        None => decline_or(c, &INDEX_ID, &[index]),
    }
}

/// `_ftol2` of a float: toward 0, 0x80000000 when it doesn't fit.
fn ftol(bits: u32) -> u32 {
    let f = f32::from_bits(bits) as f64;
    if f.is_finite() && f > -2_147_483_649.0 && f < 2_147_483_648.0 { f.trunc() as i32 as u32 } else { 0x8000_0000 }
}

fn decline_or(c: &mut Call, r: &Replacement, args: &[u32]) -> u64 {
    if super::shadowing() {
        super::decline();
        return 0;
    }
    hook::call_fast(c.cpu, super::original_of(r.name).expect("the original's way"), c.ecx, c.edx, args) as u64
}

fn slk_cell_h(c: &mut Call) -> u64 {
    let (col, row) = (c.arg(0), c.arg(1));
    match cell(c.ecx, col, row) {
        Some(v) => v as u64,
        None => decline_or(c, &SLK_CELL, &[col, row]),
    }
}

/// The text of a field at a level, worked out (None: the original's).
fn text(this: u32, id: u32, field: u32, level: u32) -> Option<u32> {
    let row = kept_row(this, id, level)?;
    let v = row_cell(row, field)?;
    Some(if v != 0 && unsafe { *(v as usize as *const u8) } == b'S' { rd(v + 4) } else { 0 })
}

/// `Object_Text` done (None: the original's).
fn object_text(cpu: &mut dyn Cpu, this: u32, id: u32, field: u32, level: u32, buf: u32, size: u32) -> Option<u32> {
    let t = text(this, id, field, level)?;
    unsafe { mem::write(buf, &[0]) };
    if t == 0 {
        return Some(0);
    }
    if size != 0 {
        let s = bytes(t);
        put_bytes(buf, &s[..s.len().min(size as usize - 1)]);
    }
    // (Its own check of the prefix decides; one not there in any case
    // isn't worth the call.)
    if bytes(buf).len() >= 9 && bytes(buf)[..9].eq_ignore_ascii_case(b"WESTRING_") {
        hook::call_fast(cpu, WESTRING, buf, size, &[]);
    }
    Some(1)
}

fn object_text_h(c: &mut Call) -> u64 {
    let args: Vec<u32> = (0..5).map(|i| c.arg(i)).collect();
    match object_text(c.cpu, c.ecx, args[0], args[1], args[2], args[3], args[4]) {
        Some(r) => r as u64,
        None => decline_or(c, &OBJECT_TEXT, &args),
    }
}

/// `Object_Int` done (None: the original's).
fn object_int(this: u32, id: u32, field: u32, level: u32) -> Option<u32> {
    let v = row_cell(kept_row(this, id, level)?, field)?;
    if v == 0 {
        return Some(0);
    }
    Some(match unsafe { *(v as usize as *const u8) } {
        b'I' => rd(v + 4),
        b'F' => ftol(rd(v + 4)),
        _ => 0,
    })
}

fn object_int_h(c: &mut Call) -> u64 {
    let args: Vec<u32> = (0..3).map(|i| c.arg(i)).collect();
    match object_int(c.ecx, args[0], args[1], args[2]) {
        Some(v) => v as u64,
        None => decline_or(c, &OBJECT_INT, &args),
    }
}

/// An object's field by its index in the object's list (+0x190, 0x6c
/// bytes each: the field, the level).
fn field_at(this: u32, index: u32) -> (u32, u32) {
    let e = rd(this + 0x190).wrapping_add(index.wrapping_mul(0x6C));
    (rd(e), rd(e + 4))
}

/// Shadowed: the original's (`decline_or`'s way); else `Object_Text` or
/// `Object_Int` called as the original does (ours or theirs, as switched).
fn or_call(c: &mut Call, func: u32, args: &[u32]) -> u64 {
    if super::shadowing() {
        super::decline();
        return 0;
    }
    hook::call_fast(c.cpu, func, c.ecx, 0, args) as u64
}

fn text_at_h(c: &mut Call) -> u64 {
    let (id, index, buf, size) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3));
    let (field, level) = field_at(c.ecx, index);
    match object_text(c.cpu, c.ecx, id, field, level, buf, size) {
        Some(r) => r as u64,
        None => or_call(c, OBJECT_TEXT.at, &[id, field, level, buf, size]),
    }
}

fn int_at_h(c: &mut Call) -> u64 {
    let (id, index) = (c.arg(0), c.arg(1));
    let (field, level) = field_at(c.ecx, index);
    match object_int(c.ecx, id, field, level) {
        Some(v) => v as u64,
        None => or_call(c, OBJECT_INT.at, &[id, field, level]),
    }
}

/// The twelve tables a field's metadata can name (Game.dll's list at
/// 0x6f97b634).
const PROFILES: [&[u8]; 12] = [b"Profile", b"UnitData", b"UnitUI", b"UnitBalance", b"UnitAbilities", b"UnitWeapons", b"ItemData", b"AbilityData", b"AbilityBuffData", b"DestructableData", b"DoodadData", b"UpgradeData"];

thread_local! {
    /// A buffer in the guest for a field's table's name (0x400 bytes, the
    /// original's on its stack).
    static NAME_BUF: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// `Object_TextAt` with the layers of a map's changes (+0x714840): with
/// none (+0x1cc 0) `Object_TextAt` itself.
const TEXT_AT_LAYERED: u32 = 0x6F71_4840;

/// The text of the field at `index` of the object's list for an id, as
/// its +0x14 gives it (the id, the index, a buffer of 0x400, its size):
/// read here when that's `Object_TextAt` (or the layered one with no
/// layers) and the row is kept, else the guest's own into a buffer of
/// ours (good until the next call).
pub(super) fn field_text(cpu: &mut dyn Cpu, this: u32, id: u32, index: u32) -> &'static [u8] {
    let get = rd(rd(this) + 0x14);
    if get == TEXT_AT.at || get == TEXT_AT_LAYERED && rd(this + 0x1CC) == 0 {
        let (field, level) = field_at(this, index);
        if let Some(t) = text(this, id, field, level) {
            let s = if t == 0 { &[][..] } else { bytes(t) };
            // (What a buffer of 0x400 would have; one `WESTRING_` made
            // another text: the original's way.)
            let s = &s[..s.len().min(0x3FF)];
            if !(s.len() >= 9 && s[..9].eq_ignore_ascii_case(b"WESTRING_")) {
                return s;
            }
        }
    }
    let buf = NAME_BUF.get();
    let buf = if buf != 0 {
        buf
    } else {
        let b = crate::win::heap::alloc(0x400);
        NAME_BUF.set(b);
        b
    };
    // (Straight, not through `mem::write`: a buffer of ours, not the game's
    // state for a shadowed call to see.)
    unsafe { *(buf as usize as *mut u8) = 0 };
    hook::call_fast(cpu, get, this, 0, &[id, index, buf, 0x400]);
    bytes(buf)
}

/// `Profile_Index` (+0x6f3ab0, `thiscall`: a field's metadata; its key;
/// pops 4): the name of the table it's in (`field_text` at 1) the first
/// of `PROFILES` it is (SStrCmp), else 0.
pub(super) fn profile_index(cpu: &mut dyn Cpu, this: u32, key: u32) -> u32 {
    let name = field_text(cpu, this, key, 1);
    PROFILES.iter().position(|p| *p == name).unwrap_or(0) as u32
}

fn profile_index_h(c: &mut Call) -> u64 {
    let key = c.arg(0);
    profile_index(c.cpu, c.ecx, key) as u64
}

/// `Object_ListHas` (+0x6fec10, `thiscall`: the object; an id, another,
/// what an empty list gives, a layer; pops 0x10): whether the list in the
/// id's field at 0x17 (`field_text`) has the other id's four characters
/// (+0x6f43f0: strstr; 0 an empty string, in any list); else whether it
/// has either id the other is through the layer (or the game's,
/// +0x71c410): +0x6fdc80 (`thiscall`: the layer; the id, where the other
/// goes; pops 8) gives one and writes the other. Shadowed, that last way
/// the original's (the game's own made if it wasn't yet: not undone).
fn list_has(cpu: &mut dyn Cpu, this: u32, id: u32, other: u32, empty: u32, layer: u32) -> Option<u32> {
    let list = field_text(cpu, this, id, 0x17);
    if list.is_empty() {
        return Some(empty);
    }
    if list_names(list, other) {
        return Some(1);
    }
    if super::shadowing() {
        return None;
    }
    // (A copy: the calls below may read another field into the buffer.)
    let list = list.to_vec();
    Some(layer_ids(cpu, layer, other).iter().any(|&id| list_names(&list, id)) as u32)
}

/// Whether a field's list of ids has one (+0x6f43f0: strstr of its four
/// characters; 0 an empty string, in any list).
pub(super) fn list_names(list: &[u8], id: u32) -> bool {
    let b = id.to_le_bytes();
    let needle = &b[..b.iter().position(|&c| c == 0).unwrap_or(4)];
    needle.is_empty() || list.windows(needle.len()).any(|w| w == needle)
}

/// The two ids one goes by through a layer (0: the game's).
pub(super) fn layer_ids(cpu: &mut dyn Cpu, layer: u32, id: u32) -> [u32; 2] {
    let layer = if layer != 0 { layer } else { hook::call_fast(cpu, GAME_LAYER, 0, 0, &[]) };
    let tmp = LAYER_TMP.with(|t| {
        if t.get() == 0 {
            t.set(crate::win::heap::alloc(4));
        }
        t.get()
    });
    unsafe { *(tmp as usize as *mut u32) = u32::MAX };
    let one = hook::call_fast(cpu, LAYER_ID, layer, 0, &[id, tmp]);
    [one, rd(tmp)]
}

/// The game's layer of ids (no arguments), an id through a layer.
const GAME_LAYER: u32 = 0x6F71_C410;
const LAYER_ID: u32 = 0x6F6F_DC80;

thread_local! {
    /// Where +0x6fdc80 writes its other id (the original's on its stack).
    static LAYER_TMP: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn list_has_h(c: &mut Call) -> u64 {
    let args: Vec<u32> = (0..4).map(|i| c.arg(i)).collect();
    match list_has(c.cpu, c.ecx, args[0], args[1], args[2], args[3]) {
        Some(v) => v as u64,
        None => decline_or(c, &LIST_HAS, &args),
    }
}

/// An object of our making (its kept rows' table, rows of an SLK table of
/// the game's own kind, cells of every kind) read by the originals and by
/// ours: the cells in and out of bounds, texts (one `WESTRING_`-less in
/// another case), integers, floats made integers.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x40000, false).map_err(|e| e.to_string())?;
    let r = check_in(cpu, page);
    mem::unmap(page);
    r
}

fn check_in(cpu: &mut dyn Cpu, page: u32) -> Result<usize, String> {
    let w = |a: u32, v: u32| unsafe { mem::write_u32(a, v) };
    let put = |at: u32, s: &[u8]| unsafe {
        mem::write(at, s);
        mem::write(at + s.len() as u32, &[0]);
    };
    let (obj, buckets, entries, strs, table, reader, rows, cells, fields, rowobjs, buf) =
        (page, page + 0x1000, page + 0x2000, page + 0x4000, page + 0x8000, page + 0x8100, page + 0x9000, page + 0x10000, page + 0x18000, page + 0x19000, page + 0x1A000);
    // The SLK table: the game's vtable, its reader 4 columns by 6 rows.
    let cols = 4u32;
    let nrows = 6u32;
    w(table, SLK_VTABLE);
    w(table + 0x60, reader);
    w(reader + 0x14, rows);
    w(reader + 0x28, cols);
    w(reader + 0x24, nrows);
    let texts: &[&[u8]] = &[b"", b"12", b"-7", b"1.5", b"-2.75", b"3e9", b"abc", b"Hero", b"westring_x", b"1e40", b"-0.5", b"text with spaces", b"UnitBalance", b"abilitydata", b"DoodadData", b"unitdata"];
    for r in 0..nrows {
        for col in 0..cols {
            let i = (r * cols + col) as usize % texts.len();
            let s = cells + (r * cols + col) * 0x20;
            put(s, texts[(i + r as usize) % texts.len()]);
            w(rows + 4 + (r * 0x61 + col) * 4, s);
        }
    }
    // Fields: their columns (one past the end, one negative).
    let fcols: Vec<u32> = vec![0, 1, 2, 3, 4, u32::MAX];
    for (i, &col) in fcols.iter().enumerate() {
        w(fields + i as u32 * 0x30 + 0x24, col);
    }
    // Row objects: the table and an index (one past the rows).
    let ridx: Vec<u32> = vec![0, 1, 2, 3, 4, 5, 6];
    for (i, &r) in ridx.iter().enumerate() {
        w(rowobjs + i as u32 * 0x30 + 0x20, table);
        w(rowobjs + i as u32 * 0x30 + 0x24, r);
    }
    // The object: keeping on, its table of "<id>_<level>" → a row object.
    w(obj + 0x1A0, 1);
    w(obj + 0x1A4 + 0x24, 7);
    w(obj + 0x1A4 + 0x1C, buckets);
    for b in 0..8 {
        w(buckets + b * 12, 8);
        w(buckets + b * 12 + 8, 0);
    }
    let id = u32::from_le_bytes(*b"AHbz");
    for (i, _) in ridx.iter().enumerate() {
        let mut name = [0u8; 32];
        let k = level_name(id, i as u32, &mut name);
        let s = strs + i as u32 * 0x20;
        put(s, &name[..k]);
        let e = entries + i as u32 * 0x20;
        let h = super::strings::storm_hash_at(s);
        w(e, h);
        w(e + 0x14, s);
        w(e + 0x18, rowobjs + i as u32 * 0x30);
        let b = buckets + (h & 7) * 12;
        w(e + 8 + 4, rd(b + 8));
        w(b + 8, e);
    }
    // Rows by index too ("INDEX_0000" ...), the id field the first column.
    w(obj + 0x11C, fields);
    for (i, _) in ridx.iter().enumerate() {
        let name = format!("INDEX_{:04}", i as i32);
        let s = strs + 0x800 + i as u32 * 0x20;
        put(s, name.as_bytes());
        let e = entries + 0x800 + i as u32 * 0x20;
        let h = super::strings::storm_hash_at(s);
        w(e, h);
        w(e + 0x14, s);
        w(e + 0x18, rowobjs + i as u32 * 0x30);
        let b = buckets + (h & 7) * 12;
        w(e + 8 + 4, rd(b + 8));
        w(b + 8, e);
    }
    let mut n = 0;
    // (An index not kept is the original's to work out, from tables this
    // object hasn't: not asked.)
    for index in 0..ridx.len() as u32 {
        let theirs = hook::call_fast(cpu, INDEX_ID.at, obj, 0, &[index]);
        let ours = index_id(obj, index);
        if ours != Some(theirs) {
            return Err(format!("Object_IndexId {index}: the original {theirs:#x}, ours {ours:x?}"));
        }
        n += 1;
    }
    if index_id(obj, ridx.len() as u32).is_some() {
        return Err("Object_IndexId: an index not kept read by ours".into());
    }
    let reader_state = || unsafe { mem::slice(reader + 0x2C, 8).to_vec() };
    for level in 0..ridx.len() as u32 {
        for f in 0..fcols.len() as u32 {
            let field = fields + f * 0x30;
            // Cells.
            let (col, row) = (rd(field + 0x24), level);
            let theirs = hook::call_fast(cpu, SLK_CELL.at, table, 0, &[col, row]);
            let st = reader_state();
            let ours = cell(table, col, row);
            if ours != Some(theirs) || st != reader_state() {
                return Err(format!("Slk_Cell {col} {row}: the original {theirs:#x}, ours {ours:x?}"));
            }
            // Texts, into a big buffer and a small one.
            for size in [0x100u32, 4] {
                unsafe { mem::write(buf, &[0xAA; 0x110]) };
                let theirs = hook::call_fast(cpu, OBJECT_TEXT.at, obj, 0, &[id, field, level, buf, size]);
                let tb = unsafe { mem::slice(buf, 0x110).to_vec() };
                unsafe { mem::write(buf, &[0xAA; 0x110]) };
                let ours = object_text(cpu, obj, id, field, level, buf, size);
                let ob = unsafe { mem::slice(buf, 0x110).to_vec() };
                if ours != Some(theirs) || ob != tb {
                    return Err(format!("Object_Text level {level} field {f} size {size}: the original {theirs} {:?}, ours {ours:x?} {:?}", String::from_utf8_lossy(&tb[..16]), String::from_utf8_lossy(&ob[..ob.len().min(16)])));
                }
                n += 1;
            }
            let theirs = hook::call_fast(cpu, OBJECT_INT.at, obj, 0, &[id, field, level]);
            let ours = kept_row(obj, id, level).and_then(|r| row_cell(r, field)).map(|v| {
                if v == 0 {
                    0
                } else {
                    match unsafe { *(v as usize as *const u8) } {
                        b'I' => rd(v + 4),
                        b'F' => ftol(rd(v + 4)),
                        _ => 0,
                    }
                }
            });
            if ours != Some(theirs) {
                return Err(format!("Object_Int level {level} field {f}: the original {theirs:#x}, ours {ours:x?}"));
            }
            n += 1;
        }
    }
    // By an index in the object's list of fields (+0x190): each field at
    // each level (one not kept the original's to work out, from tables
    // this object hasn't: not asked).
    let list = page + 0x1B000;
    let mut k = 0u32;
    for level in 0..ridx.len() as u32 {
        for f in 0..fcols.len() as u32 {
            w(list + k * 0x6C, fields + f * 0x30);
            w(list + k * 0x6C + 4, level);
            k += 1;
        }
    }
    w(obj + 0x190, list);
    for index in 0..k {
        for size in [0x100u32, 4] {
            unsafe { mem::write(buf, &[0xAA; 0x110]) };
            let theirs = hook::call_fast(cpu, TEXT_AT.at, obj, 0, &[id, index, buf, size]);
            let tb = unsafe { mem::slice(buf, 0x110).to_vec() };
            unsafe { mem::write(buf, &[0xAA; 0x110]) };
            let (field, level) = field_at(obj, index);
            let ours = object_text(cpu, obj, id, field, level, buf, size);
            let ob = unsafe { mem::slice(buf, 0x110).to_vec() };
            if ours != Some(theirs) || ob != tb {
                return Err(format!("Object_TextAt {index} size {size}: the original {theirs}, ours {ours:x?}"));
            }
            n += 1;
        }
        let theirs = hook::call_fast(cpu, INT_AT.at, obj, 0, &[id, index]);
        let (field, level) = field_at(obj, index);
        let ours = object_int(obj, id, field, level);
        if ours != Some(theirs) {
            return Err(format!("Object_IntAt {index}: the original {theirs:#x}, ours {ours:x?}"));
        }
        n += 1;
    }
    // Which table a field is in, its name read by `Object_TextAt` (the
    // object's +0x14) from the field at index 1, at each level: ours read
    // straight.
    let vt = page + 0x1C000;
    w(obj, vt);
    w(vt + 0x14, TEXT_AT.at);
    w(obj + 0x1CC, 0);
    for level in 0..ridx.len() as u32 {
        for f in 0..fcols.len() as u32 {
            w(list + 0x6C, fields + f * 0x30);
            w(list + 0x6C + 4, level);
            let theirs = hook::call_fast(cpu, PROFILE_INDEX.at, obj, 0, &[id]);
            let ours = profile_index(cpu, obj, id);
            if ours != theirs {
                return Err(format!("Profile_Index level {level} field {f}: the original {theirs}, ours {ours}"));
            }
            n += 1;
        }
    }
    // Whether the list at 0x17 has an id: found, an empty list, an empty
    // id (one not found the original's, through the game's own tables:
    // not asked).
    for level in 0..ridx.len() as u32 {
        for f in 0..fcols.len() as u32 {
            w(list + 0x17 * 0x6C, fields + f * 0x30);
            w(list + 0x17 * 0x6C + 4, level);
            for other in [b"Hero", b"abc\0", b"ext ", b"12\0\0", b"\0\0\0\0", b"zzzz", b"unit"] {
                let other = u32::from_le_bytes(*other);
                // (Not found: the game's own layer, made at a check's time:
                // not asked.)
                let list = field_text(cpu, obj, id, 0x17).to_vec();
                let b = other.to_le_bytes();
                let needle = &b[..b.iter().position(|&c| c == 0).unwrap_or(4)];
                if !list.is_empty() && !needle.is_empty() && !list.windows(needle.len()).any(|w| w == needle) {
                    continue;
                }
                let Some(ours) = list_has(cpu, obj, id, other, 7, 0) else { continue };
                let theirs = hook::call_fast(cpu, LIST_HAS.at, obj, 0, &[id, other, 7, 0]);
                if ours != theirs {
                    return Err(format!("Object_ListHas level {level} field {f} {other:#x}: the original {theirs}, ours {ours}"));
                }
                n += 1;
            }
        }
    }
    Ok(n)
}

pub const PROFILE_INDEX: Replacement = Replacement {
    eax: false,
    name: "Profile_Index",
    at: 0x6F6F_3AB0,
    starts: &[0x81, 0xEC, 0x04, 0x04, 0x00, 0x00, 0xA1, 0x40, 0xE1, 0xAA, 0x6F],
    pop: 4,
    handler: profile_index_h,
    check: Some(check_profiles_both),
};

/// Both ways ours has: the name got by the guest's (`check_profiles`), read
/// straight (`check`'s object).
fn check_profiles_both(cpu: &mut dyn Cpu) -> Result<usize, String> {
    Ok(check_profiles(cpu)? + check(cpu)?)
}

/// A field's metadata of our making (its +0x14 a function that gives a
/// name) with each of the twelve names, others, in another case, empty.
fn check_profiles(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x2000, true).map_err(|e| e.to_string())?;
    let (obj, vt, code, src) = (page, page + 0x100, page + 0x200, page + 0x400);
    unsafe {
        mem::write_u32(obj, vt);
        mem::write_u32(vt + 0x14, code);
        // push esi; push edi; mov esi, src; mov edi, [esp+0x14]; copy to
        // the NUL; pop edi; pop esi; ret 0x10
        let mut k = vec![0x56, 0x57, 0xBE];
        k.extend(src.to_le_bytes());
        k.extend([0x8B, 0x7C, 0x24, 0x14, 0xAC, 0xAA, 0x84, 0xC0, 0x75, 0xFA, 0x5F, 0x5E, 0xC2, 0x10, 0x00]);
        mem::write(code, &k);
    }
    let mut names: Vec<Vec<u8>> = PROFILES.iter().map(|p| p.to_vec()).collect();
    names.extend([b"unitdata".to_vec(), b"".to_vec(), b"UnitDataX".to_vec(), b"Unit".to_vec(), b"AbilityBuffDat".to_vec()]);
    let mut n = 0;
    let mut result = Ok(0);
    for name in &names {
        unsafe {
            mem::write(src, name);
            mem::write(src + name.len() as u32, &[0]);
        }
        let theirs = hook::call_fast(cpu, PROFILE_INDEX.at, obj, 0, &[7]);
        let ours = PROFILES.iter().position(|p| *p == name.as_slice()).unwrap_or(0) as u32;
        if theirs != ours {
            result = Err(format!("Profile_Index {:?}: the original {theirs}, ours {ours}", String::from_utf8_lossy(name)));
            break;
        }
        n += 1;
    }
    mem::unmap(page);
    result.map(|_| n)
}

pub const INDEX_ID: Replacement = Replacement {
    eax: false,
    name: "Object_IndexId",
    at: 0x6F71_1720,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0x56, 0x57, 0x50, 0x8B, 0xF1],
    pop: 4,
    handler: index_id_h,
    check: Some(check),
};

pub const TEXT_AT: Replacement = Replacement {
    eax: false,
    name: "Object_TextAt",
    at: 0x6F71_1890,
    starts: &[0x8B, 0x44, 0x24, 0x08, 0x8B, 0x91, 0x90, 0x01, 0x00, 0x00, 0x6B, 0xC0, 0x6C],
    pop: 0x10,
    handler: text_at_h,
    check: Some(check),
};

pub const INT_AT: Replacement = Replacement {
    eax: false,
    name: "Object_IntAt",
    at: 0x6F71_18C0,
    starts: &[0x8B, 0x44, 0x24, 0x08, 0x8B, 0x91, 0x90, 0x01, 0x00, 0x00, 0x6B, 0xC0, 0x6C],
    pop: 8,
    handler: int_at_h,
    check: Some(check),
};

pub const LIST_HAS: Replacement = Replacement {
    eax: false,
    name: "Object_ListHas",
    at: 0x6F6F_EC10,
    starts: &[0x81, 0xEC, 0x08, 0x04, 0x00, 0x00, 0xA1, 0x40, 0xE1, 0xAA, 0x6F],
    pop: 0x10,
    handler: list_has_h,
    check: Some(check),
};

pub const SLK_CELL: Replacement = Replacement {
    eax: false,
    name: "Slk_Cell",
    at: 0x6F4C_B3F0,
    starts: &[0x53, 0x8B, 0x5C, 0x24, 0x08, 0x85, 0xDB, 0x56, 0x57],
    pop: 8,
    handler: slk_cell_h,
    check: Some(check),
};

pub const OBJECT_TEXT: Replacement = Replacement {
    eax: false,
    name: "Object_Text",
    at: 0x6F71_1770,
    starts: &[0x8B, 0x44, 0x24, 0x0C, 0x53, 0x55, 0x8B, 0x6C, 0x24, 0x18],
    pop: 0x14,
    handler: object_text_h,
    check: Some(check),
};

pub const OBJECT_INT: Replacement = Replacement {
    eax: false,
    name: "Object_Int",
    at: 0x6F71_17D0,
    starts: &[0x8B, 0x44, 0x24, 0x0C, 0x53, 0x56, 0x57, 0x8B, 0xF1],
    pop: 0xC,
    handler: object_int_h,
    check: Some(check),
};
