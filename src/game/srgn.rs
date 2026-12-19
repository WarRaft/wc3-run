//! Storm's regions (SRgn) in Rust: SRgnDeleteRegion #525.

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
