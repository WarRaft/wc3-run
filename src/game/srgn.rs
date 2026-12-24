//! Storm's regions (SRgn) in Rust: SRgnDeleteRegion #525, SRgnCreateRegion
//! #524, SRgn534 (SRgnCombineRectf), SRgn537f (SRgnGetBoundingRectf).
//!
//! A region's record: +0 its handle, +0x18 its rectangles (a growable
//! array: +0x1c how many, +0x20 where; each 0x1c bytes: left, top,
//! right, bottom as floats, +0x10 its parameter, +0x14 its sequence, +0x18
//! flags, 0x10000 a hole), +0x48..+0x54 bounds kept (FLT_MAX: none yet),
//! +0x58 the sequence, +0x5c changed.

use super::softfloat::Floats;
use crate::cpu::{Call, Cpu};
use crate::mem;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

const ENTER: u32 = 0x1504_10F8;
const LEAVE: u32 = 0x1504_10E8;

fn import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) {
    let f = rd(slot);
    cpu.call(f, args);
}

/// Storm's table of regions (a TSExportTableSync): its vtable at +0 (the
/// first a record's delete), the hash's buckets at +0x1c (12 bytes each:
/// the link's offset in a record, ..., the first record) and its mask at
/// +0x24 (-1 while empty), its lock at +0x50.
const TABLE: u32 = 0x1505_7720;
/// The table's delete by handle (0x15032ff0, ECX the table): where
/// SRgnDeleteRegion jumps.
const DELETE: u32 = 0x1503_2FF0;
const CREATE: u32 = 0x1503_3490;
/// The table's lookup (0x15031910, ECX the table; the handle, +0x44).
const FIND: u32 = 0x1503_1910;

/// A handle's record in the table (0x15031910): its bucket's chain
/// walked (each record's handle at +0, the next by the link at the
/// bucket's offset); 0 when none.
fn find(h: u32) -> u32 {
    find_in(TABLE, h)
}

fn find_in(t: u32, h: u32) -> u32 {
    let mask = rd(t + 0x24);
    if mask == u32::MAX {
        return 0;
    }
    let bucket = rd(t + 0x1C).wrapping_add(12 * (h & mask));
    let mut e = rd(bucket + 8);
    while (e as i32) > 0 {
        if rd(e) == h {
            return e;
        }
        e = rd(rd(bucket).wrapping_add(e) + 4);
    }
    0
}

/// A TSLink taken out of its list (its neighbours joined), cleared.
fn unlink(link: u32) {
    let prev = rd(link);
    if prev == 0 {
        return;
    }
    let next = rd(link + 4);
    let at = if (next as i32) > 0 { next.wrapping_add(link.wrapping_sub(rd(prev + 4))) } else { !next };
    wr(at, prev);
    wr(rd(link) + 4, rd(link + 4));
    wr(link, 0);
    wr(link + 4, 0);
}

/// `SRgnDeleteRegion(handle)` (#525, 0x15033240): a null handle, Storm's
/// error 0x57; else under the table's lock its record found, taken out of
/// the hash (its two links, +4 and +0xc, when linked) and given to the
/// table's delete (its vtable's first). A handle not there: None (Storm's
/// reads the null record: the original's way).
fn delete(cpu: &mut dyn Cpu, h: u32) -> Option<()> {
    if h == 0 {
        super::sfile::set_error(cpu, 0x57);
        return Some(());
    }
    import(cpu, ENTER, &[TABLE + 0x50]);
    let rec = find(h);
    if rec == 0 {
        import(cpu, LEAVE, &[TABLE + 0x50]);
        return None;
    }
    if rd(rec + 8) != 0 {
        unlink(rec + 4);
        unlink(rec + 0xC);
    }
    vt_free(cpu, TABLE, rec);
    import(cpu, LEAVE, &[TABLE + 0x50]);
    Some(())
}

/// The table's delete by handle (0x15032ff0) on table `t`: under its
/// lock its record found (one there: else Storm's reads the null record),
/// taken out of the hash (+4, +0xc when linked) and given to its
/// vtable's first.
fn table_delete(cpu: &mut dyn Cpu, t: u32, h: u32) {
    import(cpu, ENTER, &[t + 0x50]);
    let rec = find_in(t, h);
    if rd(rec + 8) != 0 {
        unlink(rec + 4);
        unlink(rec + 0xC);
    }
    vt_free(cpu, t, rec);
    import(cpu, LEAVE, &[t + 0x50]);
}

// The table (TSExportTableSync of regions, its code Storm's generic
// one): +0 vtable (a record freed, made), +4 its records' list (the
// link's offset; head +8, +0xc), +0x10 a count for the chains' length,
// +0x14 the buckets (a growable array: room, count, where, step; 12
// bytes each, a list: offset 4, head), +0x24 mask (-1: none yet), +0x28
// the free records' list (offset 4; head +0x2c, +0x30), +0x34 how many
// records the next block has (doubled each), +0x38 the blocks' list
// (offset 0x10; head +0x3c, +0x40). A block: 0x18 bytes, a growable
// array of records (0x60 bytes each) and its link. A link: the previous
// link, then the next record (or the list's head's address inverted at
// the end).

const VT_FREE: u32 = 0x1503_1E60;
const VT_NEW: u32 = 0x1503_3050;
const BLOCK_NAME: u32 = 0x1504_9AF0;
const RECORDS_NAME: u32 = 0x1504_9A6C;
const BUCKETS_NAME: u32 = 0x1504_9A38;
const LINE: u32 = 0xFFFF_FFFE;

/// A list's link of `rec`: at the list's offset in it; none, the head.
fn link_at(list: u32, rec: u32) -> u32 {
    if rec != 0 { rd(list).wrapping_add(rec) } else { list + 4 }
}

/// Link `l` (of `rec`) put first in `list`.
fn link_to_head(list: u32, l: u32, rec: u32) {
    let head = list + 4;
    wr(l, head);
    wr(l + 4, rd(head + 4));
    let next = rd(head + 4);
    if (next as i32) > 0 {
        let mut off = rd(list);
        if (off as i32) < 0 {
            off = head.wrapping_sub(rd(rd(head) + 4));
        }
        wr(next.wrapping_add(off), l);
    } else {
        wr(!next, l);
    }
    wr(head + 4, rec);
}

/// Link `l` (of `rec`) put last in the list whose head is `head`.
fn link_to_tail(head: u32, l: u32, rec: u32) {
    let last = rd(head);
    wr(l, last);
    wr(l + 4, rd(last + 4));
    wr(last + 4, rec);
    wr(head, l);
}

/// A list emptied (0x150304f0): its first one's link taken out while
/// there's one (a link not in a list: Storm's spins; here, stopped).
fn clear_list(list: u32) {
    loop {
        let next = rd(list + 8);
        if (next as i32) <= 0 {
            return;
        }
        let l = rd(list).wrapping_add(next);
        if rd(l) == 0 {
            return;
        }
        unlink(l);
    }
}

/// A bucket's list made empty with the offset 4.
fn init_bucket(b: u32) {
    wr(b + 4, b + 4);
    wr(b, 4);
    wr(b + 8, !(b + 4));
}

/// The buckets' array (`a`) holding `room` (0x150316b0): those past it
/// emptied; SMemReAlloc in place, else a new block with the lists made
/// again empty (their offsets kept) and the old ones emptied and freed.
fn realloc_buckets(cpu: &mut dyn Cpu, a: u32, room: u32) {
    let (old, count) = (rd(a + 8), rd(a + 4));
    for i in room..count {
        let b = old.wrapping_add(12 * i);
        clear_list(b);
        unlink(b + 4);
    }
    wr(a, room);
    let p = super::smem::realloc(cpu, old, room.wrapping_mul(12), BUCKETS_NAME, LINE, 0x10);
    wr(a + 8, p);
    if p != 0 {
        return;
    }
    let p = super::smem::alloc(cpu, room.wrapping_mul(12), BUCKETS_NAME, LINE, 0);
    wr(a + 8, p);
    if old == 0 {
        return;
    }
    for i in 0..room.min(count) {
        let (nb, ob) = (p.wrapping_add(12 * i), old.wrapping_add(12 * i));
        if nb != 0 {
            wr(nb + 4, 0);
            wr(nb + 8, 0);
            let off = rd(ob);
            wr(nb + 4, nb + 4);
            wr(nb, off);
            wr(nb + 8, !(nb + 4));
        }
        clear_list(ob);
        unlink(ob + 4);
    }
    super::smem::free(cpu, old, BUCKETS_NAME, LINE);
}

/// The buckets' array (`a`) made `n` long (0x15031b10): more, the room
/// the next multiple of the step (none: `n`'s highest bit under 0x15,
/// else 0x15 kept), the new lists empty (offset 0xdddddddd); fewer, those
/// past emptied.
fn resize_buckets(cpu: &mut dyn Cpu, a: u32, n: u32) {
    let count = rd(a + 4);
    if n > count {
        if n > rd(a) {
            let mut step = rd(a + 0xC);
            if step == 0 {
                step = if n >= 0x15 {
                    wr(a + 0xC, 0x15);
                    0x15
                } else {
                    let mut m = n;
                    while m & (m - 1) != 0 {
                        m &= m - 1;
                    }
                    m.max(1)
                };
            }
            let room = if n % step != 0 { n - n % step + step } else { n };
            realloc_buckets(cpu, a, room);
        }
        for i in rd(a + 4)..n {
            let b = rd(a + 8).wrapping_add(12 * i);
            if b != 0 {
                wr(b + 8, 0);
                wr(b + 4, b + 4);
                wr(b, 0xDDDD_DDDD);
                wr(b + 8, !(b + 4));
            }
        }
    } else {
        for i in n..count {
            let b = rd(a + 8).wrapping_add(12 * i);
            clear_list(b);
            unlink(b + 4);
        }
    }
    wr(a + 4, n);
}

/// The buckets made (0x15032160): mask 3, four, each not of offset 4
/// emptied and made so.
fn init_table(cpu: &mut dyn Cpu, t: u32) {
    wr(t + 0x24, 3);
    resize_buckets(cpu, t + 0x14, 4);
    let mut i = 0;
    while i <= rd(t + 0x24) {
        let b = rd(t + 0x1C).wrapping_add(12 * i);
        if rd(b) != 4 {
            clear_list(b);
            init_bucket(b);
        }
        i += 1;
    }
}

/// Link `l` taken out of its list's neighbours (the head's own's way:
/// left as it is).
fn unlink_kept(l: u32) {
    let prev = rd(l);
    if prev == 0 {
        return;
    }
    let next = rd(l + 4);
    let at = if (next as i32) > 0 { next.wrapping_add(l.wrapping_sub(rd(prev + 4))) } else { !next };
    wr(at, prev);
    wr(prev + 4, next);
}

/// A list's head made empty (itself the last link, itself inverted next).
fn init_head(head: u32) {
    wr(head, head);
    wr(head + 4, !head);
}

/// The records put in `n` buckets (0x150321c0): each moved to the end of
/// a list on Storm's stack (`tmp`: its offset, head), the buckets made
/// `n` (those not of offset 4 emptied and made so), mask `n` - 1, each
/// moved to the end of its bucket; then the list's head taken out of its
/// neighbours (itself, empty).
fn rehash(cpu: &mut dyn Cpu, t: u32, n: u32, tmp: u32) {
    let buckets = rd(t + 0x24).wrapping_add(1);
    wr(tmp, 0xDDDD_DDDD);
    init_head(tmp + 4);
    clear_list(tmp);
    wr(tmp, 4);
    init_head(tmp + 4);
    for i in 0..buckets {
        loop {
            let b = rd(t + 0x1C).wrapping_add(12 * i);
            let e = rd(b + 8);
            if (e as i32) <= 0 {
                break;
            }
            let l = rd(tmp).wrapping_add(e);
            unlink(l);
            link_to_tail(tmp + 4, l, e);
        }
    }
    resize_buckets(cpu, t + 0x14, n);
    for i in 0..n {
        let b = rd(t + 0x1C).wrapping_add(12 * i);
        if rd(b) != 4 {
            clear_list(b);
            init_bucket(b);
        }
    }
    wr(t + 0x24, n.wrapping_sub(1));
    loop {
        let e = rd(tmp + 8);
        if (e as i32) <= 0 {
            break;
        }
        let b = rd(t + 0x1C).wrapping_add(12 * (rd(e) & rd(t + 0x24)));
        let l = rd(b).wrapping_add(e);
        unlink(l);
        link_to_tail(b + 4, l, e);
    }
    clear_list(tmp);
    unlink_kept(tmp + 4);
}

/// Whether the buckets were made more (0x150331a0): under 0x1fff
/// buckets, the count down 3 (not under 0), up one for each record in
/// bucket `idx`; past 13, twice the buckets (the count 0).
fn grow_check(cpu: &mut dyn Cpu, t: u32, idx: u32, tmp: u32) -> bool {
    if rd(t + 0x24) >= 0x1FFF {
        return false;
    }
    let c = rd(t + 0x10);
    wr(t + 0x10, if c > 3 { c - 3 } else { 0 });
    let mut e = rd(rd(t + 0x1C).wrapping_add(12 * idx) + 8);
    while (e as i32) > 0 {
        wr(t + 0x10, rd(t + 0x10).wrapping_add(1));
        if rd(t + 0x10) > 0xD {
            let n = rd(t + 0x24).wrapping_mul(2).wrapping_add(2);
            wr(t + 0x10, 0);
            rehash(cpu, t, n, tmp);
            return true;
        }
        let b = rd(t + 0x1C).wrapping_add(12 * idx);
        e = rd(link_at(b, e) + 4);
    }
    false
}

/// The records' step for `n` (0x15031d70, ECX the block): from 8 on, 8
/// (kept at +0xc); else `n`'s highest bit (none: 1).
fn record_step(blk: u32, n: u32) -> u32 {
    if n >= 8 {
        wr(blk + 0xC, 8);
        return 8;
    }
    let mut m = n;
    while m & m.wrapping_sub(1) != 0 {
        m &= m - 1;
    }
    m.max(1)
}

/// A block's next record (0x15032070): its room full, room for one more
/// made the next multiple of the step (none: `record_step`); then +4..+0x10
/// and +0x18..+0x44 0 (none at all: 0).
fn take_record(cpu: &mut dyn Cpu, blk: u32) -> u32 {
    let mut n = rd(blk + 4).wrapping_add(1);
    if n > rd(blk) {
        let mut step = rd(blk + 0xC);
        if step == 0 {
            step = record_step(blk, n);
        }
        if n % step != 0 {
            n = step.wrapping_sub(n % step).wrapping_add(n);
        }
        grow_records(cpu, blk, n);
    }
    let c = rd(blk + 4);
    let rec = rd(blk + 8).wrapping_add(c.wrapping_mul(0x60));
    wr(blk + 4, c.wrapping_add(1));
    if rec == 0 {
        return 0;
    }
    for o in (4..=0x10).step_by(4).chain((0x18..=0x44).step_by(4)) {
        wr(rec + o, 0);
    }
    rec
}

/// A record's three arrays (+0x18 its rectangles of 0x1c bytes, +0x28
/// RECTFs of 0x10, +0x38 found parameters of 8): the offset, an element's
/// size, SMem's name.
const RECORD_ARRAYS: [(u32, u32, u32); 3] = [(0x18, 0x1C, SOURCE_NAME), (0x28, 0x10, RECTF_NAME), (0x38, 8, FOUND_NAME)];
const RECTF_NAME: u32 = 0x1504_9A08;
const FOUND_NAME: u32 = 0x1504_9A1C;

/// A record destroyed (as 0x15031f20 does it): its arrays freed (the
/// last first), then its links taken out (0x150302c0: +0xc, then +4).
fn destroy_record(cpu: &mut dyn Cpu, rec: u32) {
    for &(o, _, name) in RECORD_ARRAYS.iter().rev() {
        let p = rd(rec + o + 8);
        if p != 0 {
            super::smem::free(cpu, p, name, LINE);
        }
    }
    unlink(rec + 0xC);
    unlink(rec + 4);
}

/// An array (`a`: room, count, where, step) made a copy of `count`
/// elements of `size` at `src` (0x15030390, 0x15030400, 0x15030480): the
/// room `count`, SMemReAlloc (moving) unless it had none and needs none,
/// each element copied.
fn copy_array(cpu: &mut dyn Cpu, a: u32, count: u32, src: u32, size: u32, name: u32) {
    wr(a, count);
    if rd(a + 8) != 0 || count != 0 {
        let p = super::smem::realloc(cpu, rd(a + 8), count.wrapping_mul(size), name, LINE, 0);
        wr(a + 8, p);
    }
    for i in 0..count {
        let d = rd(a + 8).wrapping_add(i.wrapping_mul(size));
        if d != 0 {
            let s = src.wrapping_add(i.wrapping_mul(size));
            for w in (0..size).step_by(4) {
                wr(d + w, rd(s + w));
            }
        }
    }
    wr(a + 4, count);
}

/// A record copied to `dst` (0x15031db0): +4..+0x10 0 (+0 and +0x14 not
/// written), its arrays empty and made copies (their steps kept),
/// +0x48..+0x5c copied.
fn copy_record(cpu: &mut dyn Cpu, dst: u32, src: u32) {
    for o in (4..=0x10).step_by(4) {
        wr(dst + o, 0);
    }
    for &(o, size, name) in &RECORD_ARRAYS {
        let a = dst + o;
        wr(a, 0);
        wr(a + 4, 0);
        wr(a + 8, 0);
        copy_array(cpu, a, rd(src + o + 4), rd(src + o + 8), size, name);
        wr(a + 0xC, rd(src + o + 0xC));
    }
    for o in (0x48..=0x5C).step_by(4) {
        wr(dst + o, rd(src + o));
    }
}

/// A block's room made `n` records (0x15031f20): those past `n`
/// destroyed; SMemReAlloc in place, else a new block (SMemAlloc) with
/// those there copied into it, destroyed and the old block freed.
fn grow_records(cpu: &mut dyn Cpu, b: u32, n: u32) {
    let old = rd(b + 8);
    let mut i = n;
    while i < rd(b + 4) {
        destroy_record(cpu, old.wrapping_add(i.wrapping_mul(0x60)));
        i += 1;
    }
    wr(b, n);
    let p = super::smem::realloc(cpu, old, n.wrapping_mul(0x60), RECORDS_NAME, LINE, 0x10);
    wr(b + 8, p);
    if p != 0 {
        return;
    }
    let p = super::smem::alloc(cpu, n.wrapping_mul(0x60), RECORDS_NAME, LINE, 0);
    wr(b + 8, p);
    if old == 0 {
        return;
    }
    for i in 0..n.min(rd(b + 4)) {
        let src = old.wrapping_add(i.wrapping_mul(0x60));
        let dst = rd(b + 8).wrapping_add(i.wrapping_mul(0x60));
        if dst != 0 {
            copy_record(cpu, dst, src);
        }
        destroy_record(cpu, src);
    }
    super::smem::free(cpu, old, RECORDS_NAME, LINE);
}

/// The vtable's record made (0x15033050) for `bucket`: the first free
/// one, else the first block's next (blocks not full), else a new block
/// first in the list (0x18 bytes, room for the block size's records, the
/// size doubled) and the blocks looked at again; put first in the bucket
/// (a null record: the bucket's head, as Storm's). 0 when SMem gave no
/// block (Storm's: no check, it crashes).
fn new_record(cpu: &mut dyn Cpu, t: u32, bucket: u32) -> u32 {
    let free = rd(t + 0x30);
    let rec = if (free as i32) > 0 {
        free
    } else {
        loop {
            let blk = rd(t + 0x40);
            if (blk as i32) > 0 && rd(blk) != rd(blk + 4) {
                break take_record(cpu, blk);
            }
            let b = super::smem::alloc(cpu, 0x18, BLOCK_NAME, LINE, 8);
            if b == 0 {
                return 0;
            }
            for o in (0..0x18).step_by(4) {
                wr(b + o, 0);
            }
            let l = rd(t + 0x38).wrapping_add(b);
            unlink(l);
            link_to_head(t + 0x38, l, b);
            let need = rd(b + 4).wrapping_add(rd(t + 0x34));
            if need > rd(b) {
                grow_records(cpu, b, need);
            }
            wr(t + 0x34, rd(t + 0x34).wrapping_mul(2));
        }
    };
    let l = link_at(bucket, rec);
    unlink(l);
    link_to_head(bucket, l, rec);
    rec
}

/// The table's new record for handle `h` (0x15033380): the buckets made
/// at first, made more when the bucket's chains are long, the record
/// made by the vtable's second and put last in the table's list. `tmp`:
/// where Storm's rehash has its list (its stack).
fn new_entry(cpu: &mut dyn Cpu, t: u32, h: u32, tmp: u32) -> u32 {
    if rd(t + 0x24) == u32::MAX {
        init_table(cpu, t);
    }
    let mut idx = h & rd(t + 0x24);
    if grow_check(cpu, t, idx, tmp) {
        idx = h & rd(t + 0x24);
    }
    let bucket = rd(t + 0x1C).wrapping_add(12 * idx);
    let f = rd(rd(t) + 4);
    let rec = if f == VT_NEW { new_record(cpu, t, bucket) } else { crate::hook::call_fast(cpu, f, t, 0, &[bucket, 0, 0]) };
    let l = link_at(t + 4, rec);
    unlink(l);
    link_to_tail(t + 8, l, rec);
    rec
}

/// The vtable's record freed (0x15031e60): out of the table's list, first
/// in the free ones (its arrays kept).
fn free_record(t: u32, rec: u32) {
    unlink(link_at(t + 4, rec));
    let l = link_at(t + 0x28, rec);
    unlink(l);
    link_to_head(t + 0x28, l, rec);
}

fn vt_free(cpu: &mut dyn Cpu, t: u32, rec: u32) {
    let f = rd(rd(t));
    if f == VT_FREE {
        free_record(t, rec);
    } else {
        crate::hook::call_fast(cpu, f, t, 0, &[rec]);
    }
}

fn delete_r(c: &mut Call) -> u64 {
    let h = c.arg(0);
    if delete(c.cpu, h).is_none() {
        crate::hook::call_fast(c.cpu, DELETE, TABLE, 0, &[h]);
    }
    0
}

/// SRgnDeleteRegion's: runs of regions made by Storm's SRgnCreateRegion
/// (each found by ours, else the check fails),
/// some deleted (Storm's, then ours on a run alike) in any order, a null
/// handle among them; then: Storm's error, which of the run's handles
/// are still found, the buckets' records counted, the mask, the table's
/// records and free ones counted, the records' links cleared, and where
/// the regions made next are (which deleted records they take: the free
/// list as the delete left it); all deleted by Storm's after.
fn check_delete(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(DELETE_REGION.name).ok_or("no original")?;
    let slot = crate::win::heap::alloc(4);
    // Storm's lookup (0x15031910), not ours: the check its own.
    let find = |cpu: &mut dyn Cpu, h: u32| crate::hook::call_fast(cpu, FIND, TABLE, 0, &[h, TABLE + 0x44]);
    let mut fl = Floats(0x5EED_0525_0000_0001);
    let n = 400;
    let mut r = Ok(n);
    let make = |cpu: &mut dyn Cpu| {
        cpu.call(CREATE, &[slot, 0]);
        rd(slot)
    };
    let count = || {
        let mask = rd(TABLE + 0x24);
        if mask == u32::MAX {
            return 0;
        }
        (0..=mask).map(|b| {
            let bucket = rd(TABLE + 0x1C) + 12 * b;
            let (mut e, mut k) = (rd(bucket + 8), 0);
            while (e as i32) > 0 && k < 100_000 {
                k += 1;
                e = rd(rd(bucket).wrapping_add(e) + 4);
            }
            k
        }).sum::<u32>()
    };
    // The table's lists: its records' (the link at +4's offset, the head
    // at +8) and the free ones' (+0x28's, +0x2c).
    let list = |off: u32, head: u32| {
        let (mut e, mut k) = (rd(head + 4), 0u32);
        while (e as i32) > 0 && k < 100_000 {
            k += 1;
            e = rd(e.wrapping_add(rd(off)) + 4);
        }
        k
    };
    for t in 0..n {
        let k = 1 + fl.bits() as usize % 40;
        let picks: Vec<bool> = (0..k).map(|_| fl.bits() % 3 != 0).collect();
        let order = fl.bits();
        let null = fl.bits() % 5 == 0;
        let after = fl.bits() as usize % 6;
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Vec<u32> {
            let before = count();
            let hs: Vec<u32> = (0..k).map(|_| make(cpu)).collect();
            // After they're made (they take the free ones Storm's left).
            let (used, free) = (list(TABLE + 4, TABLE + 8), list(TABLE + 0x28, TABLE + 0x2C));
            let recs: Vec<u32> = hs.iter().map(|&h| find(cpu, h)).collect();
            if hs.contains(&0) || recs.contains(&0) {
                return vec![u32::MAX];
            }
            let mut del: Vec<usize> = (0..k).filter(|&i| picks[i]).collect();
            if order % 2 == 1 {
                del.reverse();
            }
            let mut v = Vec::new();
            let go = |cpu: &mut dyn Cpu, h: u32| {
                if ours {
                    delete(cpu, h);
                } else {
                    cpu.call(original, &[h]);
                }
            };
            if null {
                wr(super::sfile::ERROR, 0xDEAD);
                go(cpu, 0);
                v.push(rd(super::sfile::ERROR));
            }
            for &i in &del {
                go(cpu, hs[i]);
            }
            v.extend(hs.iter().map(|&h| (find(cpu, h) != 0) as u32));
            v.push(count() - before);
            v.push(rd(TABLE + 0x24));
            v.push(list(TABLE + 4, TABLE + 8).wrapping_sub(used));
            v.push(list(TABLE + 0x28, TABLE + 0x2C).wrapping_sub(free));
            v.extend(recs.iter().flat_map(|&x| [rd(x + 4) == 0, rd(x + 8) == 0, rd(x + 0xC) == 0, rd(x + 0x10) == 0].map(|b| b as u32)));
            let more: Vec<u32> = (0..after).map(|_| make(cpu)).collect();
            v.extend(more.iter().map(|&h| recs.iter().position(|&x| x == find(cpu, h)).map_or(u32::MAX, |p| p as u32)));
            for (i, &h) in hs.iter().enumerate() {
                if !picks[i] {
                    cpu.call(original, &[h]);
                }
            }
            for &h in &more {
                cpu.call(original, &[h]);
            }
            v.push(count() - before);
            v
        };
        let theirs = run(cpu, false);
        if theirs == [u32::MAX] {
            r = Err(format!("SRgnDeleteRegion case {t}: Storm's SRgnCreateRegion made none (or not found)"));
            break;
        }
        let ours = run(cpu, true);
        if theirs != ours {
            r = Err(format!("SRgnDeleteRegion case {t} ({k} regions, deleted {picks:?}, reversed {}, null {null}, {after} after): Storm's {theirs:x?}, ours {ours:x?}", order % 2 == 1));
            break;
        }
    }
    crate::win::heap::free(slot);
    r
}

pub const DELETE_REGION: super::Replacement = super::Replacement {
    eax: false,
    name: "SRgnDeleteRegion",
    at: 0x1503_3240,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0x85, 0xC0, 0x75, 0x0D],
    pop: 4,
    handler: delete_r,
    check: Some(check_delete),
};

/// The table's new record for a handle (0x15033380, ECX the table; the
/// handle, 0, 0): Storm's (its buckets made or grown, the record by the
/// vtable's second, linked).
const NEW: u32 = 0x1503_3380;
/// The handles' counter (+0x48) and whether it went round (+0x4c).
const COUNTER: u32 = TABLE + 0x48;
const WRAPPED: u32 = TABLE + 0x4C;
/// FLT_MAX, a region's bounds at first.
const BOUND: u32 = 0x1504_3E38;

/// The next handle (0x15031980): the counter up (past 0, marked gone
/// round), once round past those in use.
fn next_handle() -> u32 {
    loop {
        let h = rd(COUNTER).wrapping_add(1);
        wr(COUNTER, h);
        if h == 0 {
            wr(WRAPPED, 1);
            continue;
        }
        if rd(WRAPPED) == 0 || find(h) == 0 {
            return h;
        }
    }
}

/// `SRgnCreateRegion(handle*, flags)` (#524, 0x15033490): the place 0
/// first; no place or flags not 0, Storm's error 0x57; else under the
/// table's lock the next handle put there and its record made: handle,
/// no rectangles (+0x1c, +0x2c, +0x3c), bounds FLT_MAX (+0x48..+0x54, by
/// the FPU: the bytes as they are), +0x58 and +0x5c 0.
fn create(cpu: &mut dyn Cpu, slot: u32, flags: u32, tmp: u32) {
    if slot != 0 {
        wr(slot, 0);
    }
    if slot == 0 || flags != 0 {
        super::sfile::set_error(cpu, 0x57);
        return;
    }
    import(cpu, ENTER, &[TABLE + 0x50]);
    let h = next_handle();
    wr(slot, h);
    let rec = new_entry(cpu, TABLE, h, tmp);
    let bound = rd(BOUND);
    wr(rec, h);
    for o in [0x1C, 0x2C, 0x3C, 0x58, 0x5C] {
        wr(rec + o, 0);
    }
    for o in [0x48, 0x4C, 0x50, 0x54] {
        wr(rec + o, bound);
    }
    import(cpu, LEAVE, &[TABLE + 0x50]);
}

/// Where Storm's rehash has its list when SRgnCreateRegion's ESP (its
/// return address) is `esp`: SRgnCreateRegion's 3 pushes and New's 3
/// arguments and return, New's 3 pushes and its argument and return, the
/// check's push and argument and return, the rehash's 0x14 of locals and
/// 4 pushes, the list 0x18 above: 0x48 below.
const TMP_BELOW: u32 = 0x48;
/// The stack Storm's code takes under SRgnCreateRegion's ESP till the
/// rehash's own calls.
const FRAMES: u32 = 0x60;

fn create_r(c: &mut Call) -> u64 {
    let (slot, flags) = (c.arg(0), c.arg(1));
    let tmp = c.esp - TMP_BELOW;
    c.cpu.reserve(FRAMES);
    create(c.cpu, slot, flags, tmp);
    c.cpu.release();
    0
}

/// SRgnCreateRegion's: Storm's and ours from the same counter (as it is,
/// just under regions made before so that once round they're passed,
/// and about to go round), runs of up to 30 calls (now and then no place
/// or flags not 0): the places, Storm's error, the counter and its mark,
/// each region found by Storm's lookup and its record's fields; each
/// run's regions deleted by Storm's after, the counter put back.
fn check_create(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(CREATE_REGION.name).ok_or("no original")?;
    let slot = crate::win::heap::alloc(4);
    let find = |cpu: &mut dyn Cpu, h: u32| crate::hook::call_fast(cpu, FIND, TABLE, 0, &[h, TABLE + 0x44]);
    let delete = |cpu: &mut dyn Cpu, h: u32| {
        crate::hook::call_fast(cpu, DELETE, TABLE, 0, &[h]);
    };
    let kept = (rd(COUNTER), rd(WRAPPED));
    // Regions made before (Storm's), their handles in a row.
    let made: Vec<u32> = (0..6).map(|_| {
        cpu.call(original, &[slot, 0]);
        rd(slot)
    }).collect();
    let mut fl = Floats(0x5EED_0524_0000_0001);
    let n = 400;
    let mut r = Ok(n);
    if made.contains(&0) {
        r = Err("SRgnCreateRegion: Storm's made none".to_string());
    }
    for t in 0..if r.is_ok() { n } else { 0 } {
        let counter = match fl.bits() % 4 {
            0 => kept.0,
            1 => made[fl.bits() as usize % made.len()].wrapping_sub(1 + fl.bits() % 2),
            2 => u32::MAX - fl.bits() % 4,
            _ => fl.bits(),
        };
        let wrapped = fl.bits() % 2;
        let calls: Vec<(u32, u32)> = (0..1 + fl.bits() % 30).map(|_| match fl.bits() % 12 {
            0 => (0, fl.bits() % 2),
            1 => (slot, 1 + fl.bits() % 4),
            _ => (slot, 0),
        }).collect();
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Vec<u32> {
            wr(COUNTER, counter);
            wr(WRAPPED, wrapped);
            let mut v = Vec::new();
            let mut hs = Vec::new();
            for &(at, flags) in &calls {
                if at != 0 {
                    wr(at, 0xDEAD_BEEF);
                }
                wr(super::sfile::ERROR, 0xDEAD);
                if ours {
                    super::call_ours(cpu, CREATE_REGION.name, &[at, flags]);
                } else {
                    cpu.call(original, &[at, flags]);
                }
                let h = if at != 0 { rd(at) } else { 0 };
                v.extend([h, rd(super::sfile::ERROR), rd(COUNTER), rd(WRAPPED)]);
                if at != 0 && flags == 0 {
                    let rec = find(cpu, h);
                    v.push((rec != 0) as u32);
                    if rec != 0 {
                        v.extend([0, 0x1C, 0x2C, 0x3C, 0x48, 0x4C, 0x50, 0x54, 0x58, 0x5C].map(|o| rd(rec + o)));
                    }
                    hs.push(h);
                }
            }
            for &h in &hs {
                delete(cpu, h);
            }
            v
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            let at = theirs.iter().zip(&ours).position(|(x, y)| x != y);
            r = Err(format!("SRgnCreateRegion case {t} (counter {counter:#x}, wrapped {wrapped}, calls {calls:x?}): Storm's and ours differ at {at:?}: Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    for &h in &made {
        delete(cpu, h);
    }
    wr(COUNTER, kept.0);
    wr(WRAPPED, kept.1);
    crate::win::heap::free(slot);
    r
}

/// A table made as Storm's static one is (0x150401e0): Storm's
/// constructor (0x15031d10), the vtable, the lock (InitializeCriticalSection).
fn new_table(cpu: &mut dyn Cpu) -> u32 {
    let t = crate::win::heap::alloc(0x80);
    unsafe { mem::write(t, &[0; 0x80]) };
    crate::hook::call_fast(cpu, 0x1503_1D10, t, 0, &[]);
    wr(t, rd(TABLE));
    import(cpu, 0x1504_10FC, &[t + 0x50]);
    t
}

/// A table's state without addresses: every word of the table, its
/// buckets, its blocks and their records (each record by its block's
/// place in the blocks' list and its own in the block) as what it points
/// at (a record, a block, a bucket, the table, each inverted; Storm's
/// stack and SMem's blocks alike, "other").
fn table_state(t: u32) -> Vec<u64> {
    let mut ranges: Vec<(u32, u32, u64)> = vec![(t, 0x80, 1 << 40)];
    let (bd, bc) = (rd(t + 0x1C), rd(t + 0x18));
    if bd != 0 {
        ranges.push((bd, 12 * bc, 2 << 40));
    }
    let mut blocks = Vec::new();
    let mut b = rd(t + 0x40);
    while (b as i32) > 0 && blocks.len() < 64 {
        blocks.push(b);
        b = rd(b + 0x14);
    }
    for (j, &b) in blocks.iter().enumerate() {
        ranges.push((b, 0x18, (3 << 40) | ((j as u64) << 24)));
        if rd(b + 8) != 0 {
            ranges.push((rd(b + 8), 0x60 * rd(b + 4), (4 << 40) | ((j as u64) << 24)));
        }
    }
    let tok = |v: u32| -> u64 {
        for inv in [false, true] {
            let x = if inv { !v } else { v };
            for &(at, len, tag) in &ranges {
                if x >= at && x < at.wrapping_add(len) {
                    return tag | ((inv as u64) << 39) | (x - at) as u64;
                }
            }
        }
        if v == 0 || v < 0x1_0000 || v == 0xDDDD_DDDD { v as u64 } else { 5 << 40 }
    };
    let mut out: Vec<u64> = (1..0x11).map(|i| tok(rd(t + 4 * i))).collect();
    for i in 0..3 * bc {
        out.push(tok(rd(bd + 4 * i)));
    }
    for &b in &blocks {
        out.extend((0..6).map(|i| tok(rd(b + 4 * i))));
        for k in 0..rd(b + 4) {
            let rec = rd(b + 8) + 0x60 * k;
            out.extend((0..0x18).map(|i| tok(rd(rec + 4 * i))));
        }
    }
    out
}

/// The table's code (0x15033380 its new record, 0x15032ff0 its delete
/// by handle, the vtable's two, the buckets made, made more, the blocks):
/// two tables made new, runs of up to 300 records made (handles alike in
/// their low bits, many in a bucket, or any) and deleted (those there)
/// by Storm's in one and ours in the other: after each, both tables'
/// state (`table_state`).
fn check_table(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let mut fl = Floats(0x5EED_0524_7AB1_0001);
    let tmp = crate::win::heap::alloc(0x10);
    let n = 60;
    let mut r = Ok(n);
    'cases: for t in 0..n {
        let (a, b) = (new_table(cpu), new_table(cpu));
        let mut live: Vec<u32> = Vec::new();
        let ops = 1 + fl.bits() % 300;
        let low = fl.bits() % 3;
        for k in 0..ops {
            let del = !live.is_empty() && fl.bits() % 3 == 0;
            let h = if del {
                live.remove(fl.bits() as usize % live.len())
            } else {
                let h = match low {
                    0 => fl.bits(),
                    1 => (fl.bits() << 6) | (fl.bits() % 3),
                    _ => fl.bits() % 0x40 + 1,
                };
                live.push(h);
                h
            };
            if del {
                crate::hook::call_fast(cpu, DELETE, a, 0, &[h]);
                table_delete(cpu, b, h);
            } else {
                let x = crate::hook::call_fast(cpu, NEW, a, 0, &[h, 0, 0]);
                let y = new_entry(cpu, b, h, tmp);
                wr(x, h);
                wr(y, h);
            }
            let (sa, sb) = (table_state(a), table_state(b));
            if sa != sb {
                let at = sa.iter().zip(&sb).position(|(x, y)| x != y);
                r = Err(format!("SRgn's table case {t} op {k} ({} {h:#x}): Storm's and ours differ at {at:?} of {}: Storm's {:x?}, ours {:x?}", if del { "delete" } else { "new" }, sa.len(), &sa[at.unwrap_or(0).saturating_sub(2)..sa.len().min(at.unwrap_or(0) + 6)], &sb[at.unwrap_or(0).saturating_sub(2)..sb.len().min(at.unwrap_or(0) + 6)]));
                break 'cases;
            }
        }
    }
    crate::win::heap::free(tmp);
    r
}

/// Storm's block's next record (0x15032070, ECX the block): its check's.
const TAKE_RECORD: u32 = 0x1503_2070;

/// A block made up from `seed` for `take_record`'s check (the same one
/// twice): its room (the count, more, or less), count, step (0 or 1-12),
/// records of words made up, those under the count with their three
/// arrays (SMem's, up to 4 elements made up, or none) and linked or not
/// at +4 and +0xc into `ctx`'s two lists (offset 4, head +4; offset 0xc,
/// head +0x10). None at all (count and room 0) at times.
fn made_block(cpu: &mut dyn Cpu, seed: u64, ctx: u32) -> u32 {
    let mut fl = Floats(seed);
    wr(ctx, 4);
    init_head(ctx + 4);
    wr(ctx + 0xC, 0xC);
    init_head(ctx + 0x10);
    let b = crate::win::heap::alloc(0x18);
    unsafe { mem::write(b, &[0; 0x18]) };
    let count = fl.bits() % 20;
    let room = match fl.bits() % 4 {
        0 => count + 1 + fl.bits() % 3,
        1 => count.saturating_sub(1 + fl.bits() % 3),
        _ => count,
    };
    let step = if fl.bits() % 2 == 0 { 0 } else { 1 + fl.bits() % 12 };
    let all = room.max(count);
    let data = if all == 0 && fl.bits() % 2 == 0 { 0 } else { super::smem::alloc(cpu, all.max(1) * 0x60, RECORDS_NAME, LINE, 0) };
    wr(b, room);
    wr(b + 4, count);
    wr(b + 8, data);
    wr(b + 0xC, step);
    for i in 0..all {
        let rec = data + i * 0x60;
        for w in 0..0x18 {
            wr(rec + 4 * w, fl.bits());
        }
        if i >= count {
            continue;
        }
        for o in (4..=0x10).step_by(4) {
            wr(rec + o, 0);
        }
        for &(o, size, name) in &RECORD_ARRAYS {
            let c = fl.bits() % 5;
            let p = if c == 0 && fl.bits() % 2 == 0 { 0 } else { super::smem::alloc(cpu, c.max(1) * size, name, LINE, 0) };
            for w in (0..c * size).step_by(4) {
                wr(p + w, fl.bits());
            }
            wr(rec + o, if p == 0 { 0 } else { c + fl.bits() % 3 });
            wr(rec + o + 4, if p == 0 { 0 } else { c });
            wr(rec + o + 8, p);
            wr(rec + o + 0xC, fl.bits() % 10);
        }
        if fl.bits() % 4 != 0 {
            link_to_tail(ctx + 4, rec + 4, rec);
        }
        if fl.bits() % 4 != 0 {
            link_to_tail(ctx + 0x10, rec + 0xC, rec);
        }
    }
    b
}

/// A made-up block's state after its next record was taken (`rec`):
/// its words, `ctx`'s lists, each record's words with its arrays'
/// elements, as what they point at (`ctx`, a record, inverted); the words
/// no one wrote left out (a moved record's +0 and +0x14, a new record's
/// +0, +0x14 and +0x48.. when the room was made more). Each with the word
/// itself: a made-up one may happen to be an address in one block.
fn block_state(b: u32, ctx: u32, rec: u32, grown: bool, moved: bool) -> Vec<(u64, u32)> {
    let (data, count) = (rd(b + 8), rd(b + 4));
    let ranges = [(ctx, 0x20, 1u64 << 40), (data, 0x60 * count, 2 << 40)];
    let plain = |v: u32| (v as u64, v);
    let tok = |v: u32| -> (u64, u32) {
        for inv in [false, true] {
            let x = if inv { !v } else { v };
            for &(at, len, tag) in &ranges {
                if x >= at && x < at.wrapping_add(len) {
                    return (tag | ((inv as u64) << 39) | (x - at) as u64, v);
                }
            }
        }
        plain(v)
    };
    let mut out = vec![plain(rd(b)), plain(count), plain((data != 0) as u32), plain(rd(b + 0xC)), plain(rd(b + 0x10)), plain(rd(b + 0x14)), tok(rec)];
    out.extend((0..6).map(|i| tok(rd(ctx + 4 * i))));
    for k in 0..count {
        let r = data + 0x60 * k;
        let new = k + 1 == count;
        for w in 0..0x18u32 {
            let o = 4 * w;
            if (o == 0 || o == 0x14) && (moved || (new && grown)) || (o >= 0x48 && new && grown) {
                continue;
            }
            if RECORD_ARRAYS.iter().any(|&(a, _, _)| o == a + 8) {
                out.push(plain((rd(r + o) != 0) as u32));
                continue;
            }
            out.push(tok(rd(r + o)));
        }
        for &(o, size, _) in &RECORD_ARRAYS {
            let p = rd(r + o + 8);
            if p != 0 {
                out.extend((0..rd(r + o + 4) * size / 4).map(|i| plain(rd(p + 4 * i))));
            }
        }
    }
    out
}

/// A made-up block's SMem blocks given back: its records' arrays (those
/// under the count but the new one), its records.
fn free_block(cpu: &mut dyn Cpu, b: u32) {
    let (data, count) = (rd(b + 8), rd(b + 4));
    for k in 0..count.saturating_sub(1) {
        for &(o, _, name) in &RECORD_ARRAYS {
            let p = rd(data + 0x60 * k + o + 8);
            if p != 0 {
                super::smem::free(cpu, p, name, LINE);
            }
        }
    }
    if data != 0 {
        super::smem::free(cpu, data, RECORDS_NAME, LINE);
    }
    crate::win::heap::free(b);
}

/// A block's next record (0x15032070: the room made more by 0x15031d70's
/// step and 0x15031f20, in place or the records copied by 0x15031db0 and
/// their arrays by 0x15030390/400/480, the old destroyed): blocks made
/// up alike (`made_block`), Storm's on one, ours on the other, their
/// states compared (`block_state`). SMem moving one block's records and
/// not the other's (its heaps as the runs before left them): not
/// compared, counted; at least half must be.
fn check_records(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let n = 2000;
    let (ca, cb) = (crate::win::heap::alloc(0x20), crate::win::heap::alloc(0x20));
    let mut fl = Floats(0x5EED_2070_1F20_0001);
    let (mut done, mut moves) = (0, 0);
    let mut r = Ok(0);
    for t in 0..n {
        let seed = (fl.bits() as u64) << 32 | fl.bits() as u64;
        let (a, b) = (made_block(cpu, seed, ca), made_block(cpu, seed, cb));
        let (room, olda, oldb) = (rd(a), rd(a + 8), rd(b + 8));
        let x = crate::hook::call_fast(cpu, TAKE_RECORD, a, 0, &[]);
        let y = take_record(cpu, b);
        let grown = rd(a) != room || rd(b) != room;
        let (ma, mb) = (olda != 0 && rd(a + 8) != olda, oldb != 0 && rd(b + 8) != oldb);
        if ma == mb {
            let (sa, sb) = (block_state(a, ca, x, grown, ma), block_state(b, cb, y, grown, mb));
            let differ = |(x, y): (&(u64, u32), &(u64, u32))| x.0 != y.0 && x.1 != y.1;
            if sa.len() != sb.len() || sa.iter().zip(&sb).any(differ) {
                let at = sa.iter().zip(&sb).position(differ).unwrap_or(sa.len().min(sb.len()));
                r = Err(format!("SRgn's next record case {t} (seed {seed:#x}, room {room}, moved {ma}): Storm's and ours differ at {at} of {}/{}: Storm's {:x?}, ours {:x?}", sa.len(), sb.len(), &sa[at.saturating_sub(2)..sa.len().min(at + 6)], &sb[at.saturating_sub(2)..sb.len().min(at + 6)]));
            }
            done += 1;
            moves += ma as usize;
        }
        free_block(cpu, a);
        free_block(cpu, b);
        if r.is_err() {
            break;
        }
    }
    crate::win::heap::free(ca);
    crate::win::heap::free(cb);
    r?;
    if done < n / 2 || moves == 0 {
        return Err(format!("SRgn's next record: {done} of {n} cases compared ({moves} moved)"));
    }
    Ok(done)
}

fn check_create_and_table(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let n = check_table(cpu)?;
    let n = n + check_records(cpu)?;
    Ok(n + check_create(cpu)?)
}

pub const CREATE_REGION: super::Replacement = super::Replacement {
    eax: false,
    name: "SRgnCreateRegion",
    at: 0x1503_3490,
    starts: &[0x53, 0x8B, 0x5C, 0x24, 0x08, 0x57, 0x33, 0xFF, 0x83, 0xC8, 0xFF, 0x3B],
    pop: 8,
    handler: create_r,
    check: Some(check_create_and_table),
};

/// -FLT_MAX.
const NO_BOUND: u32 = 0x1504_3E64;
/// The table's lookup's second argument (its place for the bucket).
const FIND_AT: u32 = TABLE + 0x44;

/// The rectangles' growable array (TSGrowableArray<_SOURCE>, at a
/// record's +0x18): +0 room, +4 how many, +8 where, +0xc the step (0: by
/// the size); 0x1c bytes each. Its type's name as SMem's "file".
const SOURCE_NAME: u32 = 0x1504_99F0;

/// One more rectangle's place (0x15030330): past the room, the room made
/// the next multiple of the step (none: the size's highest bit under 9,
/// else 9, kept) by 0x1502ffb0: SMemReAlloc in place (0x10), else a new
/// block, the rectangles copied (no more than the new room) and the old
/// one freed.
fn grow_one(cpu: &mut dyn Cpu, a: u32) -> u32 {
    let need = rd(a + 4).wrapping_add(1);
    if need > rd(a) {
        let mut step = rd(a + 0xC);
        if step == 0 {
            step = if need >= 9 {
                wr(a + 0xC, 9);
                9
            } else {
                let mut n = need;
                while n & (n - 1) != 0 {
                    n &= n - 1;
                }
                n.max(1)
            };
        }
        let room = if need % step != 0 { need - need % step + step } else { need };
        let old = rd(a + 8);
        wr(a, room);
        let bytes = room.wrapping_mul(0x1C);
        let p = super::smem::realloc(cpu, old, bytes, SOURCE_NAME, 0xFFFF_FFFE, 0x10);
        wr(a + 8, p);
        if p == 0 {
            let p = super::smem::alloc(cpu, bytes, SOURCE_NAME, 0xFFFF_FFFE, 0);
            wr(a + 8, p);
            if old != 0 {
                let n = room.min(rd(a + 4));
                if p != 0 {
                    let v = unsafe { mem::slice(old, n * 0x1C) }.to_vec();
                    unsafe { mem::write(p, &v) };
                }
                super::smem::free(cpu, old, SOURCE_NAME, 0xFFFF_FFFE);
            }
        }
    }
    let n = rd(a + 4);
    wr(a + 4, n + 1);
    rd(a + 8).wrapping_add(n * 0x1C)
}

/// SRgn_AddRect (0x15030620): a rectangle at the array's end: its four
/// floats as they are, the parameter, sequence, flags.
fn add_rect(cpu: &mut dyn Cpu, a: u32, rect: u32, param: u32, seq: u32, flags: u32) {
    let at = grow_one(cpu, a);
    for i in 0..4 {
        wr(at + 4 * i, rd(rect + 4 * i));
    }
    wr(at + 0x10, param);
    wr(at + 0x14, seq);
    wr(at + 0x18, flags);
}

/// SRgn_CombineStep2 (0x15030220): the mode on each rectangle's flags
/// (1 in the region before, 2 in the new): 1 (and) gone without 2, 3
/// (diff) gone with 2, 4 (xor) with either, 5 with 1; 2 and 6 none. Gone:
/// FLT_MAX four times, parameter 0, sequence -1. Flags 0 after.
fn apply_mode(a: u32, mode: u32) {
    let bound = rd(BOUND);
    for i in 0..rd(a + 4) {
        let r = rd(a + 8).wrapping_add(i * 0x1C);
        let fl = rd(r + 0x18);
        let gone = match mode {
            1 => fl & 2 == 0,
            3 => fl & 2 != 0,
            4 => fl & 3 != 0,
            5 => fl & 1 != 0,
            _ => false,
        };
        if gone {
            for o in [0, 4, 8, 0xC] {
                wr(r + o, bound);
            }
            wr(r + 0x10, 0);
            wr(r + 0x14, u32::MAX);
        }
        wr(r + 0x18, 0);
    }
}

fn floats(r: [u32; 4]) -> [f32; 4] {
    r.map(f32::from_bits)
}

/// Whether rectangle `p` and `q` overlap (each side strictly: NaNs don't).
fn overlap(p: [f32; 4], q: [f32; 4]) -> bool {
    q[2] > p[0] && q[3] > p[1] && q[0] < p[2] && q[1] < p[3]
}

/// SRgn_CombineStep1 (0x15030dc0, ECX the rectangles, EDX `i`; `end`,
/// `flag`, the rectangle, parameter, sequence): the new rectangle `s`
/// against those from `i` to `end` (those there before): one it overlaps
/// the same (by ==) flagged 2 (and `flag` set); one it overlaps otherwise
/// cut (`split`), and that's all; none, `s` added (parameter, sequence;
/// flags 1, 3 with `flag`), as it is.
fn combine1(cpu: &mut dyn Cpu, a: u32, mut i: u32, end: u32, mut flag: bool, s: [u32; 4], param: u32, seq: u32) {
    let sf = floats(s);
    while i < end {
        let r = rd(a + 8).wrapping_add(i * 0x1C);
        let rf = floats([rd(r), rd(r + 4), rd(r + 8), rd(r + 0xC)]);
        if overlap(sf, rf) {
            if sf == rf {
                wr(r + 0x18, rd(r + 0x18) | 2);
                flag = true;
            } else {
                split(cpu, a, i, end, flag, s, param, seq);
                return;
            }
        }
        i += 1;
    }
    let at = grow_one(cpu, a);
    for (j, v) in s.into_iter().enumerate() {
        wr(at + 4 * j as u32, v);
    }
    wr(at + 0x10, param);
    wr(at + 0x14, seq);
    wr(at + 0x18, if flag { 3 } else { 1 });
}

/// Step 1's cut of `s` and the rectangle at `i` (`r`) they overlap in:
/// five pieces of the two through the FPU (the band above the lower top,
/// the band under the upper bottom, left, right, the middle), each with
/// room: in `s`, step 1 again from `i + 1` (flagged when in `r` too or
/// `flag`); in `r`, added with `r`'s parameter, sequence and flags (but
/// 1, 2; 2 when in `s` too). `r` then gone: FLT_MAX four times, parameter
/// 0, sequence -1, flags 0.
fn split(cpu: &mut dyn Cpu, a: u32, i: u32, end: u32, flag: bool, s: [u32; 4], param: u32, seq: u32) {
    let r0 = rd(a + 8).wrapping_add(i * 0x1C);
    let rb = [rd(r0), rd(r0 + 4), rd(r0 + 8), rd(r0 + 0xC)];
    let (sf, rf) = (floats(s), floats(rb));
    let pick = |c: bool| c as usize;
    let min_left = pick(rf[0] < sf[0]);
    let max_left = pick(sf[0] < rf[0]);
    let min_top = pick(rf[1] < sf[1]);
    let max_top = pick(sf[1] < rf[1]);
    let min_right = pick(rf[2] < sf[2]);
    let max_right = pick(sf[2] < rf[2]);
    let min_bottom = pick(rf[3] < sf[3]);
    let max_bottom = pick(sf[3] < rf[3]);
    let both = [s, rb];
    let q = |k: usize, j: usize| fpu(both[k][j]);
    let pieces = [
        [q(min_top, 0), q(min_top, 1), q(min_top, 2), q(max_top, 1)],
        [q(max_bottom, 0), q(min_bottom, 3), q(max_bottom, 2), q(max_bottom, 3)],
        [q(min_left, 0), q(max_top, 1), q(max_left, 0), q(min_bottom, 3)],
        [q(min_right, 2), q(max_top, 1), q(max_right, 2), q(min_bottom, 3)],
        [q(max_left, 0), q(max_top, 1), q(min_right, 2), q(min_bottom, 3)],
    ];
    let inside: Vec<(bool, bool)> = pieces
        .iter()
        .map(|&p| {
            let pf = floats(p);
            if pf[2] <= pf[0] || pf[3] <= pf[1] {
                (false, false)
            } else {
                (overlap(pf, sf), overlap(pf, rf))
            }
        })
        .collect();
    for (k, &p) in pieces.iter().enumerate() {
        let (in_s, in_r) = inside[k];
        if in_s {
            combine1(cpu, a, i + 1, end, flag || in_r, p, param, seq);
        }
        if in_r {
            let r = rd(a + 8).wrapping_add(i * 0x1C);
            let (rp, rs, rfl) = (rd(r + 0x10), rd(r + 0x14), rd(r + 0x18));
            let at = grow_one(cpu, a);
            for (j, v) in p.into_iter().enumerate() {
                wr(at + 4 * j as u32, v);
            }
            wr(at + 0x10, rp);
            wr(at + 0x14, rs);
            wr(at + 0x18, (rfl & !3) | if in_s { 2 } else { 0 });
        }
    }
    let r = rd(a + 8).wrapping_add(i * 0x1C);
    let bound = rd(BOUND);
    for o in [0, 4, 8, 0xC] {
        wr(r + o, bound);
    }
    wr(r + 0x10, 0);
    wr(r + 0x14, u32::MAX);
    wr(r + 0x18, 0);
}

/// SRgn_CombineStep3 (0x15031360): rectangles with no room (`empty`,
/// by the FPU's compare: NaNs keep) taken out, the last one put in each
/// one's place (itself when it's the last) and looked at again.
fn drop_empty(a: u32) {
    let mut i = 0;
    while i < rd(a + 4) {
        let data = rd(a + 8);
        let r = data.wrapping_add(i * 0x1C);
        if empty(r) {
            let n = rd(a + 4);
            let last = unsafe { mem::slice(data.wrapping_add((n - 1) * 0x1C), 0x1C) }.to_vec();
            unsafe { mem::write(r, &last) };
            wr(a + 4, n - 1);
        } else {
            i += 1;
        }
    }
}

fn f(bits: u32) -> f32 {
    f32::from_bits(bits)
}

/// A float as the FPU leaves it, loaded and stored: a signalling NaN made
/// quiet.
fn fpu(bits: u32) -> u32 {
    if bits & 0x7F80_0000 == 0x7F80_0000 && bits & 0x7F_FFFF != 0 { bits | 0x40_0000 } else { bits }
}

/// A rectangle with no room (0x1502fee0's, and SRgnCombineRectf's for
/// modes 2 and 6): right at or left of left, or bottom at or above top
/// (NaNs: room).
fn empty(rect: u32) -> bool {
    f(rd(rect + 8)) <= f(rd(rect)) || f(rd(rect + 0xC)) <= f(rd(rect + 4))
}

/// `SRgn534(handle, rect*, param, mode)` (#534, 0x15032410: Storm's
/// SRgnCombineRectf): no handle or rect, a mode not 1-6, error 0x57;
/// else under the table's lock the region found: modes 2 (or) and 6 (copy)
/// a rectangle with room added (6: flagged 0x10000, left out of the
/// bounds) with the next sequence;
/// the others (the rectangle with room: the sequence up) the three
/// steps (`combine1`, `apply_mode`, `drop_empty`); its bounds forgotten, marked changed.
fn combine(cpu: &mut dyn Cpu, h: u32, rect: u32, param: u32, mode: u32) {
    if h == 0 || rect == 0 || (mode as i32) < 1 || (mode as i32) > 6 {
        super::sfile::set_error(cpu, 0x57);
        return;
    }
    import(cpu, ENTER, &[TABLE + 0x50]);
    let rec = find(h);
    if rec != 0 {
        let rects = rec + 0x18;
        if mode == 2 || mode == 6 {
            if !empty(rect) {
                wr(rec + 0x58, rd(rec + 0x58).wrapping_add(1));
                let flags = if mode == 6 { 0x1_0000 } else { 0 };
                add_rect(cpu, rects, rect, param, rd(rec + 0x58), flags);
            }
        } else {
            if !empty(rect) {
                wr(rec + 0x58, rd(rec + 0x58).wrapping_add(1));
                let s = [rd(rect), rd(rect + 4), rd(rect + 8), rd(rect + 0xC)];
                combine1(cpu, rects, 0, rd(rec + 0x1C), false, s, param, rd(rec + 0x58));
            }
            apply_mode(rects, mode);
            drop_empty(rects);
        }
        let bound = rd(BOUND);
        wr(rec + 0x5C, 1);
        for o in [0x48, 0x4C, 0x50, 0x54] {
            wr(rec + o, bound);
        }
    }
    import(cpu, LEAVE, &[TABLE + 0x50]);
}

fn combine_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    combine(c.cpu, a[0], a[1], a[2], a[3]);
    0
}

/// `SRgn537f(handle, rect*)` (#537, 0x15032580: Storm's
/// SRgnGetBoundingRectf): no handle or rect, error 0x57; else the rect
/// FLT_MAX, FLT_MAX, -FLT_MAX, -FLT_MAX, and under the table's lock the
/// region found: over its rectangles not holes the least left and top
/// (one at or under taken, NaNs too) and the most right and bottom (one
/// not under taken, NaNs too), each through the FPU; then no room (right
/// at or left of left, bottom at or above top): all 0. Not found: as
/// first put.
fn bounding(cpu: &mut dyn Cpu, h: u32, out: u32) {
    if h == 0 || out == 0 {
        super::sfile::set_error(cpu, 0x57);
        return;
    }
    let (most, least) = (rd(BOUND), rd(NO_BOUND));
    for (o, v) in [(0, most), (4, most), (8, least), (0xC, least)] {
        wr(out + o, fpu(v));
    }
    import(cpu, ENTER, &[TABLE + 0x50]);
    let rec = find(h);
    if rec == 0 {
        import(cpu, LEAVE, &[TABLE + 0x50]);
        return;
    }
    let (n, data) = (rd(rec + 0x1C), rd(rec + 0x20));
    for i in 0..n {
        let r = data.wrapping_add(0x1C * i);
        if rd(r + 0x18) & 0x1_0000 != 0 {
            continue;
        }
        for o in [0, 4] {
            let (v, cur) = (rd(r + o), rd(out + o));
            wr(out + o, fpu(if !(f(v) > f(cur)) { v } else { cur }));
        }
        for o in [8, 0xC] {
            let (v, cur) = (rd(r + o), rd(out + o));
            wr(out + o, fpu(if f(v) < f(cur) { cur } else { v }));
        }
    }
    import(cpu, LEAVE, &[TABLE + 0x50]);
    if f(rd(out + 8)) <= f(rd(out)) || f(rd(out + 0xC)) <= f(rd(out + 4)) {
        for o in [0, 4, 8, 0xC] {
            wr(out + o, 0);
        }
    }
}

fn bounding_r(c: &mut Call) -> u64 {
    let (h, out) = (c.arg(0), c.arg(1));
    bounding(c.cpu, h, out);
    0
}

/// Floats for rectangles: small whole numbers mostly (so they meet), and
/// halves, -0, infinities, NaNs (quiet and signalling), FLT_MAX, tiny
/// ones.
fn coord(fl: &mut Floats) -> u32 {
    match fl.bits() % 16 {
        0 => [0x8000_0000, 0x7F80_0000, 0xFF80_0000, 0x7FC0_0000, 0x7FA0_0001, 0xFFC0_1234, 0x7F7F_FFFF, 0xFF7F_FFFF, 1, 0x8000_0001][fl.bits() as usize % 10],
        1 => fl.bits(),
        2 | 3 => ((fl.bits() % 40) as f32 / 2.0 - 5.0).to_bits(),
        _ => ((fl.bits() % 12) as f32).to_bits(),
    }
}

/// A rectangle (left, top, right, bottom) made up: often with room.
fn rect_of(fl: &mut Floats) -> [u32; 4] {
    let (l, t) = (coord(fl), coord(fl));
    if fl.bits() % 3 == 0 {
        [l, t, coord(fl), coord(fl)]
    } else {
        let w = (1 + fl.bits() % 6) as f32;
        let h = (1 + fl.bits() % 6) as f32;
        [l, t, (f(l) + w).to_bits(), (f(t) + h).to_bits()]
    }
}

/// SRgn537f's: regions made by Storm (SRgnCreateRegion), their
/// rectangles by Storm's SRgn534 (1-12 calls, any mode) or made up in a
/// page (0-12, holes or not, any floats), Storm's bounds and ours from
/// the same: the rect, Storm's error; no handle, no rect, a handle not
/// there.
fn check_bounding(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(BOUNDING.name).ok_or("no original")?;
    let combine_s = super::original_of(COMBINE_RECT.name).ok_or("no original")?;
    let slot = crate::win::heap::alloc(0x40);
    let page = crate::win::heap::alloc(0x400);
    let mut fl = Floats(0x5EED_0537_0000_0001);
    let n = 3000;
    let mut r = Ok(n);
    for t in 0..n {
        cpu.call(CREATE, &[slot, 0]);
        let h = rd(slot);
        let rec = crate::hook::call_fast(cpu, FIND, TABLE, 0, &[h, FIND_AT]);
        if h == 0 || rec == 0 {
            r = Err("SRgn537f: Storm's SRgnCreateRegion made none".to_string());
            break;
        }
        let made = fl.bits() % 3 == 0;
        let kept = (rd(rec + 0x1C), rd(rec + 0x20));
        if made {
            let k = fl.bits() % 13;
            for i in 0..k {
                let rr = page + 0x1C * i;
                for (j, v) in rect_of(&mut fl).into_iter().enumerate() {
                    wr(rr + 4 * j as u32, v);
                }
                wr(rr + 0x10, fl.bits());
                wr(rr + 0x14, i);
                wr(rr + 0x18, if fl.bits() % 4 == 0 { 0x1_0000 } else { fl.bits() % 3 });
            }
            wr(rec + 0x1C, k);
            wr(rec + 0x20, page);
        } else {
            for _ in 0..1 + fl.bits() % 12 {
                let rr = rect_of(&mut fl);
                for (j, v) in rr.into_iter().enumerate() {
                    wr(slot + 8 + 4 * j as u32, v);
                }
                cpu.call(combine_s, &[h, slot + 8, fl.bits(), 1 + fl.bits() % 6]);
            }
        }
        let (hh, outp) = match fl.bits() % 20 {
            0 => (0, slot + 0x20),
            1 => (h, 0),
            2 => (h.wrapping_add(0x1000), slot + 0x20),
            _ => (h, slot + 0x20),
        };
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Vec<u32> {
            unsafe { mem::write(slot + 0x20, &[0xAA; 0x10]) };
            wr(super::sfile::ERROR, 0xDEAD);
            if ours {
                bounding(cpu, hh, outp);
            } else {
                cpu.call(original, &[hh, outp]);
            }
            vec![rd(slot + 0x20), rd(slot + 0x24), rd(slot + 0x28), rd(slot + 0x2C), rd(super::sfile::ERROR)]
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if made {
            wr(rec + 0x1C, kept.0);
            wr(rec + 0x20, kept.1);
        }
        crate::hook::call_fast(cpu, DELETE, TABLE, 0, &[h]);
        if theirs != ours {
            r = Err(format!("SRgn537f case {t} ({} rectangles, made up {made}, {hh:#x}, {outp:#x}): Storm's {theirs:x?}, ours {ours:x?}", rd(rec + 0x1C)));
            break;
        }
    }
    crate::win::heap::free(slot);
    crate::win::heap::free(page);
    r
}

/// SRgn534's: two regions made alike (Storm's SRgnCreateRegion, then the
/// same 0-8 rectangles combined by Storm's), the next combined in one by
/// Storm's and in the other by ours: the rectangles (how many, their
/// bytes), the bounds kept and changed (both made up before), the
/// sequence, Storm's error; modes
/// 0-7, no handle, no rect, a handle not there.
fn check_combine(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(COMBINE_RECT.name).ok_or("no original")?;
    let slot = crate::win::heap::alloc(0x40);
    let mut fl = Floats(0x5EED_0534_0000_0001);
    let n = 3000;
    let mut r = Ok(n);
    for t in 0..n {
        let mut hs = [0u32; 2];
        for h in hs.iter_mut() {
            cpu.call(CREATE, &[slot, 0]);
            *h = rd(slot);
        }
        let recs: Vec<u32> = hs.iter().map(|&h| crate::hook::call_fast(cpu, FIND, TABLE, 0, &[h, FIND_AT])).collect();
        if hs.contains(&0) || recs.contains(&0) {
            r = Err("SRgn534: Storm's SRgnCreateRegion made none".to_string());
            break;
        }
        // A record's taken again from the table's free ones with its
        // array as it was (room, place, step): both made new, alike.
        for &rec in &recs {
            let data = rd(rec + 0x20);
            if data != 0 {
                super::smem::free(cpu, data, SOURCE_NAME, 0xFFFF_FFFE);
            }
            for o in [0x18, 0x1C, 0x20, 0x24] {
                wr(rec + o, 0);
            }
        }
        for _ in 0..fl.bits() % if t % 4 == 0 { 30 } else { 9 } {
            let rr = rect_of(&mut fl);
            let (param, mode) = (fl.bits(), 1 + fl.bits() % 6);
            for &h in &hs {
                for (j, v) in rr.into_iter().enumerate() {
                    wr(slot + 8 + 4 * j as u32, v);
                }
                cpu.call(original, &[h, slot + 8, param, mode]);
            }
        }
        let rr = rect_of(&mut fl);
        let param = fl.bits();
        let mode = if fl.bits() % 10 == 0 { [0, 7, u32::MAX, 0x8000_0002][fl.bits() as usize % 4] } else { 1 + fl.bits() % 6 };
        let which = fl.bits() % 20;
        // The bounds kept and the mark made up (as SRgnGetBoundingRect's
        // callers leave them).
        let cache: Vec<u32> = (0..5).map(|_| fl.bits()).collect();
        let run = |cpu: &mut dyn Cpu, k: usize| -> Vec<u32> {
            let ours = k == 1;
            let (h, rec) = (hs[k], recs[k]);
            for (o, &v) in [0x48, 0x4C, 0x50, 0x54, 0x5C].iter().zip(&cache) {
                wr(rec + o, v);
            }
            for (j, v) in rr.into_iter().enumerate() {
                wr(slot + 8 + 4 * j as u32, v);
            }
            let (hh, rp) = match which {
                0 => (0, slot + 8),
                1 => (h, 0),
                2 => (h.wrapping_add(0x1000), slot + 8),
                _ => (h, slot + 8),
            };
            wr(super::sfile::ERROR, 0xDEAD);
            if ours {
                combine(cpu, hh, rp, param, mode);
            } else {
                cpu.call(original, &[hh, rp, param, mode]);
            }
            let (count, data) = (rd(rec + 0x1C), rd(rec + 0x20));
            let mut v = vec![rd(super::sfile::ERROR), count, rd(rec + 0x18), rd(rec + 0x24), rd(rec + 0x48), rd(rec + 0x4C), rd(rec + 0x50), rd(rec + 0x54), rd(rec + 0x58), rd(rec + 0x5C)];
            v.extend((0..count.min(0x1000) * 7).map(|i| rd(data + 4 * i)));
            v
        };
        let theirs = run(cpu, 0);
        let ours = run(cpu, 1);
        for &h in &hs {
            crate::hook::call_fast(cpu, DELETE, TABLE, 0, &[h]);
        }
        if theirs != ours {
            let at = theirs.iter().zip(&ours).position(|(x, y)| x != y);
            r = Err(format!("SRgn534 case {t} ({rr:x?}, {param:#x}, mode {mode:#x}, which {which}): Storm's and ours differ at {at:?}: Storm's {:x?}, ours {:x?}", &theirs[..theirs.len().min(24)], &ours[..ours.len().min(24)]));
            break;
        }
    }
    crate::win::heap::free(slot);
    r
}

pub const COMBINE_RECT: super::Replacement = super::Replacement {
    eax: false,
    name: "SRgn534",
    at: 0x1503_2410,
    starts: &[0x53, 0x8B, 0x5C, 0x24, 0x14, 0x56, 0x8B, 0x74, 0x24, 0x10, 0x57],
    pop: 16,
    handler: combine_r,
    check: Some(check_combine),
};

pub const BOUNDING: super::Replacement = super::Replacement {
    eax: false,
    name: "SRgn537f",
    at: 0x1503_2580,
    starts: &[0x56, 0x8B, 0x74, 0x24, 0x0C, 0x57, 0x8B, 0x7C, 0x24, 0x0C, 0x8B, 0xC7],
    pop: 8,
    handler: bounding_r,
    check: Some(check_bounding),
};
