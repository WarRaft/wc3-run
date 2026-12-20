//! Storm's regions (SRgn) in Rust: SRgnDeleteRegion #525, SRgnCreateRegion
//! #524.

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
    let mask = rd(TABLE + 0x24);
    if mask == u32::MAX {
        return 0;
    }
    let bucket = rd(TABLE + 0x1C).wrapping_add(12 * (h & mask));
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
    let f = rd(rd(TABLE));
    crate::hook::call_fast(cpu, f, TABLE, 0, &[rec]);
    import(cpu, LEAVE, &[TABLE + 0x50]);
    Some(())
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
fn create(cpu: &mut dyn Cpu, slot: u32, flags: u32) {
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
    let rec = crate::hook::call_fast(cpu, NEW, TABLE, 0, &[h, 0, 0]);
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

fn create_r(c: &mut Call) -> u64 {
    let (slot, flags) = (c.arg(0), c.arg(1));
    create(c.cpu, slot, flags);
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
                    create(cpu, at, flags);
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

pub const CREATE_REGION: super::Replacement = super::Replacement {
    eax: false,
    name: "SRgnCreateRegion",
    at: 0x1503_3490,
    starts: &[0x53, 0x8B, 0x5C, 0x24, 0x08, 0x57, 0x33, 0xFF, 0x83, 0xC8, 0xFF, 0x3B],
    pop: 8,
    handler: create_r,
    check: Some(check_create),
};
