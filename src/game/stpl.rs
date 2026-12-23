//! Storm's templates (`Storm\H\stpl.h`) as the game's code has them: the
//! compiler made a copy of each in every object that used it, so one
//! function of Rust replaces hundreds of the same code (`wc3-run
//! inventory`'s twins: the same instructions, the same offsets). The sites
//! are in `stpl_sites.rs`, from `inventory/game.dll/functions.tsv`.
//!
//! An intrusive doubly linked list, `TSList<T>` / `TSLink<T>`:
//!
//! - a link (in its object, at the list's offset) is `{prev: *TSLink,
//!   next}`; `next` is the next object (a pointer, > 0 as an int) or, at
//!   the end, the terminator's link complemented (`~link`, ≤ 0);
//! - a list is `{offset, terminator: TSLink}`: the link's offset in its
//!   objects, then the terminator (its `next` the first object);
//! - the next object's link: `next + (link - prev.next)` (the link's
//!   offset taken from the object the previous link names).
//!
//! Each step as the original's: memory read and written in its order (a
//! link written can be the one read next), and what it leaves in EAX and
//! EDX (the rest kept for the caller).

use super::Replacement;
use super::stpl_sites as sites;
use crate::cpu::{Call, Cpu};
use crate::hook;
use crate::mem;

fn rd(p: u32) -> u32 {
    unsafe { mem::read_u32(p) }
}

fn wr(p: u32, v: u32) {
    unsafe { mem::write_u32(p, v) };
}

/// `TSLink::Unlink` with the link's `prev` read (not 0): `eax` the link,
/// `edi` its prev. What's left: (EDX, ESI) as the original's registers
/// (`mov edx, [eax]; mov esi, [eax+4]` last).
fn unlink_known(link: u32, prev: u32) -> (u32, u32) {
    let next = rd(link + 4);
    let at = if next as i32 > 0 { next.wrapping_add(link.wrapping_sub(rd(prev + 4))) } else { !next };
    wr(at, prev);
    let p = rd(link);
    let n = rd(link + 4);
    wr(p.wrapping_add(4), n);
    wr(link, 0);
    wr(link + 4, 0);
    (p, n)
}

/// `TSList::UnlinkAll` (ECX the list): while the terminator's next is an
/// object, its link unlinked. A first link with no prev is never unlinked:
/// the original spins on it for ever (a list broken already), and so does
/// this. Left: EAX the last link (none: the caller's, unknown here: 0),
/// EDX the terminator's last next.
pub fn unlink_all(list: u32) -> (u32, u32) {
    let mut eax = 0;
    loop {
        let edx = rd(list + 8);
        if edx as i32 <= 0 {
            return (eax, edx);
        }
        eax = rd(list).wrapping_add(edx);
        let prev = rd(eax);
        if prev != 0 {
            unlink_known(eax, prev);
        }
    }
}

fn unlink_all_h(c: &mut Call) -> u64 {
    let (eax, edx) = unlink_all(c.ecx);
    eax as u64 | (edx as u64) << 32
}

/// `unlink_all` of a list whose objects' link is at their start (+0: no
/// offset read). Left: EAX the terminator's last next, EDX the last
/// unlinked's prev (none: the caller's).
pub fn unlink_all_0(list: u32, edx_in: u32) -> (u32, u32) {
    let mut edx = edx_in;
    loop {
        let link = rd(list + 8);
        if link as i32 <= 0 {
            return (link, edx);
        }
        let prev = rd(link);
        if prev != 0 {
            edx = unlink_known(link, prev).0;
        }
    }
}

fn unlink_all_0_h(c: &mut Call) -> u64 {
    let (eax, edx) = unlink_all_0(c.ecx, c.edx);
    eax as u64 | (edx as u64) << 32
}

/// `TSList::Clear` (ECX the list): every object unlinked (`unlink_all`),
/// then the terminator's own link. Left: EAX the terminator; EDX its next
/// if it was linked, else the last next `unlink_all` read.
pub fn clear(list: u32) -> (u32, u32) {
    let (_, mut edx) = unlink_all(list);
    let term = list + 4;
    let prev = rd(term);
    if prev != 0 {
        edx = unlink_known(term, prev).1;
    }
    (term, edx)
}

/// `clear` of a list whose links are at their objects' start
/// (`unlink_all_0`).
pub fn clear_0(list: u32, edx_in: u32) -> (u32, u32) {
    let (_, mut edx) = unlink_all_0(list, edx_in);
    let term = list + 4;
    let prev = rd(term);
    if prev != 0 {
        edx = unlink_known(term, prev).1;
    }
    (term, edx)
}

fn clear_0_h(c: &mut Call) -> u64 {
    let (eax, edx) = clear_0(c.ecx, c.edx);
    eax as u64 | (edx as u64) << 32
}

fn clear_h(c: &mut Call) -> u64 {
    let (eax, edx) = clear(c.ecx);
    eax as u64 | (edx as u64) << 32
}

/// Two links of an object unlinked (ECX the object): its link at +0xc,
/// then its link at +4 (an object in two lists). Left: EAX this + 4; EDX
/// the second's next if it was linked, else the first's prev if it was,
/// else the caller's.
pub fn unlink_two(this: u32, edx_in: u32) -> (u32, u32) {
    let mut edx = edx_in;
    let a = this + 0xC;
    let prev = rd(a);
    if prev != 0 {
        edx = unlink_known(a, prev).0;
    }
    let b = this + 4;
    let prev = rd(b);
    if prev != 0 {
        // The second's registers: EDX next, ECX the prev's (`mov ecx, [eax];
        // mov edx, [eax+4]`).
        edx = unlink_known(b, prev).1;
    }
    (b, edx)
}

fn unlink_two_h(c: &mut Call) -> u64 {
    let (eax, edx) = unlink_two(c.ecx, c.edx);
    eax as u64 | (edx as u64) << 32
}

/// `TSLink::Unlink` (ECX the link): out of its list if in one. Left: EAX
/// its prev, EDX its next (not linked: 0 and the caller's EDX; the
/// original leaves EAX as it came, which no caller reads).
pub fn unlink(link: u32, edx_in: u32) -> (u32, u32) {
    let prev = rd(link);
    if prev == 0 {
        return (0, edx_in);
    }
    unlink_known(link, prev)
}

fn unlink_h(c: &mut Call) -> u64 {
    let (eax, edx) = unlink(c.ecx, c.edx);
    eax as u64 | (edx as u64) << 32
}

/// (object) on the stack: if its link at +4 has a next (+8 not 0), that
/// link and then its link at +0xc unlinked. Left: EAX object + 0xc (not:
/// 0), EDX the last unlinked's next (none: the caller's).
pub fn unlink_two_if(this: u32, edx_in: u32) -> (u32, u32) {
    if rd(this + 8) == 0 {
        return (0, edx_in);
    }
    let mut edx = edx_in;
    for a in [this + 4, this + 0xC] {
        let prev = rd(a);
        if prev != 0 {
            edx = unlink_known(a, prev).1;
        }
    }
    (this + 0xC, edx)
}

fn unlink_two_if_h(c: &mut Call) -> u64 {
    let (eax, edx) = unlink_two_if(c.arg(0), c.edx);
    eax as u64 | (edx as u64) << 32
}

/// `TSList`'s deleting destructor (ECX the list, the flags on the stack):
/// its objects unlinked ([`unlink_all`]), its terminator unlinked, and
/// with flags bit 0 (and the list not null) the list freed: `free` (the
/// original's SMemFree, its file, line and flags read from the site's
/// code). Left: EAX the list; EDX the terminator's next if it was linked,
/// else UnlinkAll's (a free's: Storm's, no caller reads it).
pub fn list_delete(list: u32, flags: u32, free: impl FnOnce(u32) -> u32) -> (u32, u32) {
    let mut edx = unlink_all(list).1;
    let term = list.wrapping_add(4);
    let prev = rd(term);
    if prev != 0 {
        edx = unlink_known(term, prev).1;
    }
    if flags & 1 != 0 && list != 0 {
        free(list);
    }
    (list, edx)
}

/// A list-delete site's SMemFree's arguments after the pointer: (file,
/// line, flags) from `push flags; push line; push file` at +0x47.
fn list_delete_free(at: u32) -> [u32; 3] {
    let b = |k: u32| rd(at + k) as u8;
    [rd(at + 0x4C), b(0x4A) as i8 as u32, b(0x48) as i8 as u32]
}

fn list_delete_h(c: &mut Call) -> u64 {
    let [file, line, flags] = list_delete_free(super::site());
    let (ecx, flags_arg) = (c.ecx, c.arg(0));
    let cpu = &mut *c.cpu;
    let (eax, edx) = list_delete(ecx, flags_arg, |p| super::frees::guest(cpu, super::frees::Out::Free([p, file, line, flags])));
    eax as u64 | (edx as u64) << 32
}

/// An array of lists freed (ECX `{.., +4 count, +8 data}`, its elements
/// 12-byte `TSList`s): each list's objects unlinked and its terminator
/// (the count and the data read again each time), then the data freed if
/// not null (`free`: SMemFree, its file from the site's code). Left: EAX
/// SMemFree's answer, else the last terminator, else 0 (the caller's: a
/// void's, unread); EDX the last unlink's.
pub fn lists_free(this: u32, edx_in: u32, free: impl FnOnce(u32) -> u32) -> (u32, u32) {
    let (mut eax, mut edx) = (0, edx_in);
    let mut i = 0u32;
    while i < rd(this + 4) {
        let list = rd(this + 8).wrapping_add(12 * i);
        unlink_all(list);
        let term = list.wrapping_add(4);
        let prev = rd(term);
        // `mov edx, [esi+4]` the terminator's prev
        edx = prev;
        if prev != 0 {
            edx = unlink_known(term, prev).1;
        }
        eax = term;
        i += 1;
    }
    let data = rd(this + 8);
    if data != 0 {
        eax = free(data);
    }
    (eax, edx)
}

/// A lists-free site's SMemFree's (file, line, flags), `push flags; push
/// line; push file` at +0x63.
fn lists_free_args(at: u32) -> [u32; 3] {
    [rd(at + 0x68), rd(at + 0x66) as u8 as i8 as u32, rd(at + 0x64) as u8 as i8 as u32]
}

fn lists_free_h(c: &mut Call) -> u64 {
    let [file, line, flags] = lists_free_args(super::site());
    let (ecx, edx) = (c.ecx, c.edx);
    let cpu = &mut *c.cpu;
    let (eax, edx) = lists_free(ecx, edx, |p| super::frees::guest(cpu, super::frees::Out::Free([p, file, line, flags])));
    eax as u64 | (edx as u64) << 32
}

/// `TSHashTable::MonitorFullness` (ECX the table `{.., +0x10 fullness,
/// +0x1c buckets, +0x24 mask}`, a bucket on the stack): with the mask
/// below 0x1fff, the fullness 3 less (at least 0), then one more for each
/// node along the bucket's chain; past 0xd: 0, and `resize` (the site's
/// own call, `InternalResize`) with mask * 2 + 2, EAX 1. Else EAX 0.
pub fn hash_monitor(this: u32, bucket: u32, resize: impl FnOnce(u32)) -> u32 {
    if rd(this + 0x24) >= 0x1FFF {
        return 0;
    }
    let f = rd(this + 0x10);
    wr(this + 0x10, if f > 3 { f - 3 } else { 0 });
    let b = bucket.wrapping_mul(12);
    let next = rd(rd(this + 0x1C).wrapping_add(b).wrapping_add(8));
    let mut edx = if next as i32 > 0 { next } else { 0 };
    while edx as i32 > 0 {
        wr(this + 0x10, rd(this + 0x10).wrapping_add(1));
        if rd(this + 0x10) > 0xD {
            let size = rd(this + 0x24).wrapping_mul(2).wrapping_add(2);
            wr(this + 0x10, 0);
            resize(size);
            return 1;
        }
        let at = rd(this + 0x1C).wrapping_add(b);
        let link = if edx != 0 { rd(at).wrapping_add(edx) } else { at + 4 };
        edx = rd(link.wrapping_add(4));
    }
    0
}

/// A monitor site's resize: its call at +0x88.
fn hash_monitor_resize(at: u32) -> u32 {
    (at + 0x8D).wrapping_add(rd(at + 0x89))
}

fn hash_monitor_h(c: &mut Call) -> u64 {
    let resize = hash_monitor_resize(super::site());
    let (ecx, bucket, edx) = (c.ecx, c.arg(0), c.edx);
    let cpu = &mut *c.cpu;
    let eax = hash_monitor(ecx, bucket, |size| {
        hook::call_fast(cpu, resize, ecx, 0, &[size]);
    });
    eax as u64 | (edx as u64) << 32
}

/// A hash table's buckets made anew (ECX the table `{.., +0x14 buckets'
/// array, +0x1c their data, +0x24 mask}`): the mask 3, the array's count
/// 4 (`set_count`: the site's own call, `TSGrowableArray::SetCount`), then
/// each bucket whose list's offset isn't 4 already: its objects unlinked
/// ([`unlink_all`]), it empty with offset 4. Left: EAX the last emptied
/// one's terminator complemented (none: SetCount's or UnlinkAll's, a
/// void's: unread), EDX as it came.
pub fn hash_init(this: u32, set_count: impl FnOnce(u32, u32)) -> u32 {
    wr(this + 0x24, 3);
    set_count(this + 0x14, 4);
    let mut eax = 0;
    let mut i = 0u32;
    while i <= rd(this + 0x24) {
        let b = rd(this + 0x1C).wrapping_add(12 * i);
        if rd(b) != 4 {
            unlink_all(b);
            let term = b.wrapping_add(4);
            wr(term, term);
            wr(b, 4);
            wr(b.wrapping_add(8), !term);
            eax = !term;
        }
        i += 1;
    }
    eax
}

/// A hash-init site's SetCount: its call at +0x12.
fn hash_init_set_count(at: u32) -> u32 {
    (at + 0x17).wrapping_add(rd(at + 0x13))
}

fn hash_init_h(c: &mut Call) -> u64 {
    let set_count = hash_init_set_count(super::site());
    let (ecx, edx) = (c.ecx, c.edx);
    let cpu = &mut *c.cpu;
    let eax = hash_init(ecx, |array, n| {
        hook::call_fast(cpu, set_count, array, 0, &[n]);
    });
    eax as u64 | (edx as u64) << 32
}

/// Storm's SMemAlloc (size, file, line, flags), SMemReAlloc (ptr, size,
/// file, line, flags) and SMemFree (ptr, file, line, flags) through
/// Game.dll's imports.
const MEM_ALLOC: u32 = 0x6F6E_B5B2;
const MEM_REALLOC: u32 = 0x6F6E_B5CA;
const MEM_FREE: u32 = 0x6F6E_B558;

/// What [`reallocate`] asks of Storm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mem {
    Realloc(u32, u32, u32, u32, u32),
    Alloc(u32, u32, u32, u32),
    Free(u32, u32, u32, u32),
}

fn storm_mem(cpu: &mut dyn Cpu, m: Mem) -> u32 {
    match m {
        Mem::Realloc(p, n, f, l, g) => cpu.call(MEM_REALLOC, &[p, n, f, l, g]),
        Mem::Alloc(n, f, l, g) => cpu.call(MEM_ALLOC, &[n, f, l, g]),
        Mem::Free(p, f, l, g) => cpu.call(MEM_FREE, &[p, f, l, g]),
    }
}

/// `TSGrowableArray<T>::Reallocate` (ECX `{+0 max, +4 count, +8 data}`,
/// the new max on the stack; `size` T's, a multiple of 4): the max set,
/// the data grown in place (SMemReAlloc, flag 0x10: never moved); failing,
/// a new block (SMemAlloc), the elements up to the lesser of the count and
/// the max copied a word at a time (each to a non-null address), the old
/// one freed. `file` the site's. EAX Storm's last answer.
pub fn reallocate(this: u32, max: u32, size: u32, file: u32, mut storm: impl FnMut(Mem) -> u32) -> u32 {
    let old = rd(this + 8);
    wr(this, max);
    let bytes = max.wrapping_mul(size);
    let p = storm(Mem::Realloc(old, bytes, file, 0xFFFF_FFFE, 0x10));
    wr(this + 8, p);
    if p != 0 {
        return p;
    }
    let p = storm(Mem::Alloc(bytes, file, 0xFFFF_FFFE, 0));
    wr(this + 8, p);
    if old == 0 {
        return p;
    }
    let n = max.min(rd(this + 4));
    for i in 0..n {
        let to = rd(this + 8).wrapping_add(size * i);
        if to != 0 {
            for w in (0..size).step_by(4) {
                wr(to + w, rd(old.wrapping_add(size * i + w)));
            }
        }
    }
    storm(Mem::Free(old, file, 0xFFFF_FFFE, 0))
}

/// `TSGrowableArray<TSList>::Reallocate` (ECX `{+0 max, +4 count, +8
/// data}`, the new max on the stack; its elements 12-byte lists): fewer
/// than the count, the lists past it emptied (their objects and
/// terminators unlinked); the max set; the data grown in place
/// (SMemReAlloc, flag 0x10); failing, a new block (SMemAlloc) whose lists,
/// up to the lesser of the count and the max, start empty with the old
/// ones' offsets while the old ones are emptied, the old block freed.
/// `file` the site's. EAX Storm's last answer.
pub fn lists_reallocate(this: u32, max: u32, file: u32, mut storm: impl FnMut(Mem) -> u32) -> u32 {
    let old = rd(this + 8);
    let empty = |l: u32| {
        unlink_all(l);
        unlink(l.wrapping_add(4), 0);
    };
    let mut i = max;
    while i < rd(this + 4) {
        empty(old.wrapping_add(12 * i));
        i += 1;
    }
    wr(this, max);
    let bytes = max.wrapping_mul(12);
    let p = storm(Mem::Realloc(old, bytes, file, 0xFFFF_FFFE, 0x10));
    wr(this + 8, p);
    if p != 0 {
        return p;
    }
    let p = storm(Mem::Alloc(bytes, file, 0xFFFF_FFFE, 0));
    wr(this + 8, p);
    if old == 0 {
        return p;
    }
    let n = max.min(rd(this + 4));
    for i in 0..n {
        let to = rd(this + 8).wrapping_add(12 * i);
        let from = old.wrapping_add(12 * i);
        if to != 0 {
            let term = to + 4;
            wr(term, 0);
            wr(term + 4, 0);
            wr(term, term);
            wr(to, rd(from));
            wr(to + 8, !term);
        }
        empty(from);
    }
    storm(Mem::Free(old, file, 0xFFFF_FFFE, 0))
}

/// Where a lists-reallocate site pushes its file (three times).
const LISTS_REALLOCATE_FILE: [u32; 3] = [112, 142, 300];

fn lists_reallocate_h(c: &mut Call) -> u64 {
    let file = rd(super::site() + LISTS_REALLOCATE_FILE[0]);
    let (this, max, edx) = (c.ecx, c.arg(0), c.edx);
    let cpu = &mut *c.cpu;
    let eax = lists_reallocate(this, max, file, |m| storm_mem(cpu, m));
    eax as u64 | (edx as u64) << 32
}

/// Each site's three files the same; the first's original against ours
/// (the sites' calls UnlinkAll's copies and Storm's imports: `twins.py`),
/// Storm's three a stand-in each: 0 to 4 lists at 0x200 (each of its own
/// objects, links at 0, 8, 0x10, 0x18), the max 0 to 5, grown in place or
/// not, the new block at 0x300; the calls asked and the page compared.
fn check_lists_reallocate(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::LISTS_REALLOCATE {
        if LISTS_REALLOCATE_FILE.iter().any(|&o| rd(at + o) != rd(at + LISTS_REALLOCATE_FILE[0])) {
            return Err(format!("{at:#x}: its files differ"));
        }
    }
    let at = sites::LISTS_REALLOCATE[0];
    let file = rd(at + LISTS_REALLOCATE_FILE[0]);
    let _r = super::frees::ImportSeen::new(cpu, MEM_REALLOC, 20)?;
    let _a = super::frees::ImportSeen::new(cpu, MEM_ALLOC, 16)?;
    let _f = super::frees::ImportSeen::new(cpu, MEM_FREE, 16)?;
    let in_place = std::cell::Cell::new(false);
    let theirs = std::cell::RefCell::new(Vec::new());
    let rel = |m: Mem, base: u32| {
        let r = |p: u32| if p.wrapping_sub(base) < 0x1000 { p - base } else { p };
        match m {
            Mem::Realloc(p, n, f, l, g) => Mem::Realloc(r(p), n, f, l, g),
            Mem::Alloc(n, f, l, g) => Mem::Alloc(n, f, l, g),
            Mem::Free(p, f, l, g) => Mem::Free(r(p), f, l, g),
        }
    };
    check_with(
        cpu,
        0x5EED_000F_2345_6789,
        100_000,
        |rng, base| {
            let count = rng.next() % 5;
            let mut objs = objects(rng, 8);
            for k in 0..count {
                let take = (rng.next() % 3) as usize;
                let these: Vec<u32> = objs.drain(..take.min(objs.len())).collect();
                build_list(base, 0x200 + 12 * k, 8 * k, &these);
            }
            wr(base + 0x48, if count > 0 || rng.next() % 2 == 0 { base + 0x200 } else { 0 });
            wr(base + 0x44, count);
            wr(base + 0x40, count + rng.next() % 3);
            in_place.set(rng.next() % 3 == 0);
            let max = rng.next() % 6;
            wr(base + 0x3C, max);
            vec![base + 0x40, max]
        },
        |cpu, base, args| {
            super::frees::answers(&[if in_place.get() { base + 0x200 } else { 0 }, base + 0x300, 0x5EE1]);
            let t = hook::call_fast(cpu, at, args[0], 0, &[args[1]]);
            *theirs.borrow_mut() = super::frees::take_imports()
                .into_iter()
                .map(|(f, a)| match f {
                    MEM_REALLOC => Mem::Realloc(a[0], a[1], a[2], a[3], a[4]),
                    MEM_ALLOC => Mem::Alloc(a[0], a[1], a[2], a[3]),
                    _ => Mem::Free(a[0], a[1], a[2], a[3]),
                })
                .map(|m| rel(m, base))
                .collect::<Vec<_>>();
            t
        },
        |base, args| {
            let mut ours = Vec::new();
            let eax = lists_reallocate(args[0], rd(base + 0x3C), file, |m| {
                ours.push(rel(m, base));
                match m {
                    Mem::Realloc(..) => if in_place.get() { base + 0x200 } else { 0 },
                    Mem::Alloc(..) => base + 0x300,
                    Mem::Free(..) => 0x5EE1,
                }
            });
            if ours == *theirs.borrow() { eax } else { 0xBAD0_F4EE }
        },
    )
}

/// `TSGrowableArray<TSList>::SetCount` (ECX `{+0 max, +4 count, +8 data,
/// +0xc granularity}`, the count on the stack): more, room made past the
/// max ([`grow_to`]: the site's own `Pow2Capped` and `Reallocate`) and the
/// new lists empty (offset 0xdddddddd, each at a non-null address); fewer,
/// the lists past it emptied (objects and terminator unlinked); the count
/// set. EAX as the original's last (a void's).
pub fn lists_set_count(this: u32, n: u32, pow2: impl FnOnce(u32) -> u32, reallocate: impl FnOnce(u32)) -> u32 {
    let mut eax = rd(this + 4);
    if n > eax {
        if n > rd(this) {
            grow_to(n, rd(this + 0xC), pow2, reallocate);
        }
        let count = rd(this + 4);
        eax = count;
        let mut i = count;
        while i < n {
            let l = rd(this + 8).wrapping_add(12 * i);
            if l != 0 {
                let term = l + 4;
                wr(term + 4, 0);
                wr(term, term);
                wr(l, 0xDDDD_DDDD);
                wr(l + 8, !term);
                eax = !term;
            }
            i += 1;
        }
    } else if n < eax {
        let mut i = n;
        loop {
            let l = rd(this + 8).wrapping_add(12 * i);
            unlink_all(l);
            unlink(l.wrapping_add(4), 0);
            eax = l.wrapping_add(4);
            i += 1;
            if i >= rd(this + 4) {
                break;
            }
        }
    }
    wr(this + 4, n);
    eax
}

fn lists_set_count_h(c: &mut Call) -> u64 {
    let at = super::site();
    let (pow2, realloc) = (call_at(at, 0x1F), call_at(at, 0x3B));
    let (this, n, edx) = (c.ecx, c.arg(0), c.edx);
    let cpu = std::cell::RefCell::new(&mut *c.cpu);
    let eax = lists_set_count(this, n, |n| hook::call_fast(*cpu.borrow_mut(), pow2, this, 0, &[n]), |n| {
        hook::call_fast(*cpu.borrow_mut(), realloc, this, 0, &[n]);
    });
    eax as u64 | (edx as u64) << 32
}

/// The first site's original against ours, its Pow2Capped (at +0x1f,
/// answer 8) and Reallocate (+0x3b) stand-ins: 0 to 4 lists at 0x200
/// (each of its own objects), room for 8, a max of the count to 2 more, a
/// granularity 0, 1 or 3, the count asked 0 to 8; the calls and the page
/// compared, EAX not (a void's).
fn check_lists_set_count(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::LISTS_SET_COUNT {
        if rd(at + 0x1F) as u8 != 0xE8 || rd(at + 0x3B) as u8 != 0xE8 {
            return Err(format!("{at:#x}: its calls aren't where the first's are"));
        }
    }
    let at = sites::LISTS_SET_COUNT[0];
    let (pow2, realloc) = (call_at(at, 0x1F), call_at(at, 0x3B));
    let _p = super::frees::CallSeen::new(cpu, pow2, 4, 8)?;
    let _r = super::frees::CallSeen::new(cpu, realloc, 4, 0x5EE1)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        0x5EED_0010_2345_6789,
        100_000,
        |rng, base| {
            let count = rng.next() % 5;
            let mut objs = objects(rng, 8);
            for k in 0..count {
                let take = (rng.next() % 3) as usize;
                let these: Vec<u32> = objs.drain(..take.min(objs.len())).collect();
                build_list(base, 0x200 + 12 * k, 8 * k, &these);
            }
            wr(base + 0x40, count + rng.next() % 3);
            wr(base + 0x44, count);
            wr(base + 0x48, base + 0x200);
            wr(base + 0x4C, [0, 1, 3][rng.next() as usize % 3]);
            let n = rng.next() % 9;
            wr(base + 0x3C, n);
            vec![base + 0x40, n]
        },
        |cpu, base, args| {
            hook::call_fast(cpu, at, args[0], 0, &[args[1]]);
            *theirs.borrow_mut() = super::frees::take_called().into_iter().map(|v| vec![v[0], v[1].wrapping_sub(base), v[2]]).collect::<Vec<_>>();
            0
        },
        |base, args| {
            let ours = std::cell::RefCell::new(Vec::new());
            let this = args[0];
            lists_set_count(
                this,
                rd(base + 0x3C),
                |n| {
                    ours.borrow_mut().push(vec![pow2, this.wrapping_sub(base), n]);
                    8
                },
                |n| ours.borrow_mut().push(vec![realloc, this.wrapping_sub(base), n]),
            );
            if *ours.borrow() == *theirs.borrow() { 0 } else { 0xBAD0_F4EE }
        },
    )
}

/// A link put last in a list (`TSList::LinkNode` after its last): `term`
/// the list's terminator, `link` the object's link, `object` the object.
fn link_last(term: u32, link: u32, object: u32) {
    let last = rd(term);
    wr(link, last);
    wr(link + 4, rd(last.wrapping_add(4)));
    wr(last.wrapping_add(4), object);
    wr(term, link);
}

thread_local! {
    /// [`hash_resize`]'s list of every node, one for each depth of calls
    /// within calls (the original's on its stack; none left pointing at it).
    static HOLD: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
    static HOLD_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// `TSHashTable::InternalResize` (ECX the table `{.., +0x14 buckets'
/// array {max, count, data, granularity}, +0x24 mask}`, the bucket count
/// on the stack): every node (its link at +4) taken out of its bucket, in
/// order, into a list of its own; the buckets' array resized
/// (`set_count`: the site's own `ListsSetCount`); each bucket not of
/// offset 4 emptied with offset 4; the mask the count less one; each node
/// in turn linked last in its bucket (its hash at +0 and-ed with the
/// mask). EAX as the original's last (a void's): not kept.
pub fn hash_resize(this: u32, n: u32, set_count: impl FnOnce(u32, u32)) {
    let depth = HOLD_DEPTH.get();
    HOLD_DEPTH.set(depth + 1);
    // Put back however it ends (an exception may leave it).
    struct Back(usize);
    impl Drop for Back {
        fn drop(&mut self) {
            HOLD_DEPTH.set(self.0);
        }
    }
    let _back = Back(depth);
    let hold = HOLD.with(|h| {
        let mut h = h.borrow_mut();
        while h.len() <= depth {
            h.push(crate::win::heap::alloc(16));
        }
        h[depth]
    });
    let term = hold + 4;
    // An empty list, its offset 4.
    wr(hold, 4);
    wr(term, term);
    wr(term + 4, !term);
    let buckets = rd(this + 0x24).wrapping_add(1);
    for i in 0..buckets {
        loop {
            let node = rd(rd(this + 0x1C).wrapping_add(12 * i + 8));
            if node as i32 <= 0 {
                break;
            }
            let link = rd(hold).wrapping_add(node);
            unlink(link, 0);
            link_last(term, link, node);
        }
    }
    set_count(this + 0x14, n);
    for i in 0..n {
        let b = rd(this + 0x1C).wrapping_add(12 * i);
        if rd(b) != 4 {
            unlink_all(b);
            let t = b.wrapping_add(4);
            wr(t, t);
            wr(b, 4);
            wr(b.wrapping_add(8), !t);
        }
    }
    wr(this + 0x24, n.wrapping_sub(1));
    loop {
        let node = rd(term + 4);
        if node as i32 <= 0 {
            break;
        }
        let b = rd(this + 0x1C).wrapping_add((rd(node) & rd(this + 0x24)).wrapping_mul(12));
        let link = rd(b).wrapping_add(node);
        unlink(link, 0);
        link_last(b.wrapping_add(4), link, node);
    }
    unlink_all(hold);
}

fn hash_resize_h(c: &mut Call) -> u64 {
    let set_count = call_at(super::site(), 0xDC);
    let (this, n, edx) = (c.ecx, c.arg(0), c.edx);
    let cpu = &mut *c.cpu;
    hash_resize(this, n, |array, n| {
        hook::call_fast(cpu, set_count, array, 0, &[n]);
    });
    (edx as u64) << 32
}

/// The first site's original against ours, its ListsSetCount (at +0xdc)
/// a stand-in: a table of 1 to 4 buckets at 0x200 (room for 8, the rest
/// empty lists of offset 0 or 4), 0 to 8 nodes (their link at +4, a random
/// hash at +0) among them, the count asked 1 to 8; the calls and the page
/// compared (the original's own list on its stack, ours elsewhere: not).
fn check_hash_resize(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::HASH_RESIZE {
        if rd(at + 0xDC) as u8 != 0xE8 {
            return Err(format!("{at:#x}: its call isn't where the first's is"));
        }
    }
    let at = sites::HASH_RESIZE[0];
    let set_count = call_at(at, 0xDC);
    let _s = super::frees::CallSeen::new(cpu, set_count, 4, 0x5EE1)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        0x5EED_0011_2345_6789,
        100_000,
        |rng, base| {
            let mask = [0, 1, 3][rng.next() as usize % 3];
            let count = rng.next() % 9;
            let nodes = objects(rng, count);
            let mut at = 0;
            for k in 0..8u32 {
                let these: Vec<u32> = if k <= mask {
                    let take = if k == mask { nodes.len() - at } else { (rng.next() as usize % 3).min(nodes.len() - at) };
                    at += take;
                    nodes[at - take..at].to_vec()
                } else {
                    Vec::new()
                };
                build_list(base, 0x200 + 12 * k, if k <= mask || rng.next() % 2 == 0 { 4 } else { 0 }, &these);
            }
            for &o in &nodes {
                wr(base + o, rng.next() % 16);
            }
            wr(base + 0x40 + 0x1C, base + 0x200);
            wr(base + 0x40 + 0x24, mask);
            let n = 1 + rng.next() % 8;
            wr(base + 0x3C, n);
            vec![base + 0x40, n]
        },
        |cpu, base, args| {
            hook::call_fast(cpu, at, args[0], 0, &[args[1]]);
            *theirs.borrow_mut() = super::frees::take_called().into_iter().map(|v| vec![v[0], v[1].wrapping_sub(base), v[2]]).collect::<Vec<_>>();
            0
        },
        |base, args| {
            let mut ours = Vec::new();
            hash_resize(args[0], rd(base + 0x3C), |array, n| ours.push(vec![set_count, array.wrapping_sub(base), n]));
            if ours == *theirs.borrow() { 0 } else { 0xBAD0_F4EE }
        },
    )
}

/// A scalar deleting destructor (ECX this, the flags on the stack; `vt`
/// the site's at +9, `file` at +0x48): the vtable written, the link at +4
/// unlinked; flag 1, this freed (SMemFree, line -1). EAX this.
pub fn link_dtor_free(this: u32, flags: u32, vt: u32, file: u32, edx_in: u32, mut storm: impl FnMut(Mem) -> u32) -> (u32, u32) {
    wr(this, vt);
    let (_, edx) = unlink(this + 4, edx_in);
    if flags & 1 != 0 {
        storm(Mem::Free(this, file, 0xFFFF_FFFF, 0));
    }
    (this, edx)
}

fn link_dtor_free_h(c: &mut Call) -> u64 {
    let at = super::site();
    let (this, flags, edx) = (c.ecx, c.arg(0), c.edx);
    let cpu = &mut *c.cpu;
    let (eax, edx) = link_dtor_free(this, flags, rd(at + 9), rd(at + 0x48), edx, |m| storm_mem(cpu, m));
    eax as u64 | (edx as u64) << 32
}

/// The first site's original against ours, SMemFree a stand-in: objects
/// (link at +4) in a list, one destroyed (linked or not), flags 0 to 3;
/// the frees and the page compared, EAX.
fn check_link_dtor_free(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::LINK_DTOR_FREE {
        if rd(at + 0x4D) as u8 != 0xE8 {
            return Err(format!("{at:#x}: its free isn't where the first's is"));
        }
    }
    let at = sites::LINK_DTOR_FREE[0];
    let (vt, file) = (rd(at + 9), rd(at + 0x48));
    let _f = super::frees::ImportSeen::new(cpu, MEM_FREE, 16)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        0x5EED_0012_2345_6789,
        100_000,
        |rng, base| {
            let n = 1 + rng.next() % 8;
            let objs = objects(rng, n);
            build_list(base, 0x40, 4, &objs);
            let this = base + objs[rng.next() as usize % objs.len()];
            if rng.next() % 4 == 0 {
                wr(this + 4, 0);
            }
            let flags = rng.next() % 4;
            wr(base + 0x3C, flags);
            vec![this, flags]
        },
        |cpu, base, args| {
            super::frees::answers(&[0x5EE1]);
            let t = hook::call_fast(cpu, at, args[0], 0, &[args[1]]);
            *theirs.borrow_mut() = super::frees::take_imports().into_iter().map(|(_, a)| vec![a[0].wrapping_sub(base), a[1], a[2], a[3]]).collect::<Vec<_>>();
            t
        },
        |base, args| {
            let mut ours = Vec::new();
            let (eax, _) = link_dtor_free(args[0], rd(base + 0x3C), vt, file, 0, |m| {
                if let Mem::Free(p, f, l, g) = m {
                    ours.push(vec![p.wrapping_sub(base), f, l, g]);
                }
                0x5EE1
            });
            if ours == *theirs.borrow() { eax } else { 0xBAD0_F4EE }
        },
    )
}

/// `TSFixedArray<T>::SetMax` of 4-byte elements (ECX `{+0 max, .., +8
/// data}`, the max on the stack; `file` the site's at +0x1b): the max set;
/// data or a max, the data reallocated (SMemReAlloc, line -2, flags 0).
/// EAX the data.
pub fn set_max4(this: u32, max: u32, file: u32, mut storm: impl FnMut(Mem) -> u32) -> u32 {
    wr(this, max);
    let data = rd(this + 8);
    if data == 0 && max == 0 {
        return 0;
    }
    let p = storm(Mem::Realloc(data, max.wrapping_mul(4), file, 0xFFFF_FFFE, 0));
    wr(this + 8, p);
    p
}

fn set_max4_h(c: &mut Call) -> u64 {
    let file = rd(super::site() + 0x1B);
    let (this, max, edx) = (c.ecx, c.arg(0), c.edx);
    let cpu = &mut *c.cpu;
    let eax = set_max4(this, max, file, |m| storm_mem(cpu, m));
    eax as u64 | (edx as u64) << 32
}

/// The first site's original against ours, SMemReAlloc a stand-in
/// (answering 0x300 into the page): data null or not, the max 0 to 9;
/// the calls and the page compared, EAX.
fn check_set_max4(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::SET_MAX4[0];
    let file = rd(at + 0x1B);
    let _r = super::frees::ImportSeen::new(cpu, MEM_REALLOC, 20)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    let r = |p: u32, base: u32| if p.wrapping_sub(base) < 0x1000 { p - base } else { p };
    check_with(
        cpu,
        0x5EED_0013_2345_6789,
        100_000,
        |rng, base| {
            wr(base + 0x40, rng.next() % 10);
            wr(base + 0x48, if rng.next() % 2 == 0 { base + 0x200 } else { 0 });
            let max = rng.next() % 10;
            wr(base + 0x3C, max);
            vec![base + 0x40, max]
        },
        |cpu, base, args| {
            super::frees::answers(&[base + 0x300]);
            let t = hook::call_fast(cpu, at, args[0], 0, &[args[1]]);
            *theirs.borrow_mut() = super::frees::take_imports().into_iter().map(|(_, a)| vec![r(a[0], base), a[1], a[2], a[3], a[4]]).collect::<Vec<_>>();
            r(t, base)
        },
        |base, args| {
            let mut ours = Vec::new();
            let eax = set_max4(args[0], rd(base + 0x3C), file, |m| {
                if let Mem::Realloc(p, n, f, l, g) = m {
                    ours.push(vec![r(p, base), n, f, l, g]);
                }
                base + 0x300
            });
            if ours == *theirs.borrow() { r(eax, base) } else { 0xBAD0_F4EE }
        },
    )
}

/// `TSFixedArray<T>::Set` of 4-byte elements (ECX `{+0 max, +4 count, +8
/// data}`, the count and the source on the stack; `file` the site's at
/// +0x1a): the max set; data or a count, the data reallocated (as
/// [`set_max4`]); the words copied (each to a non-null address), the count
/// set. EAX, EDX as the original's last.
pub fn set_copy4(this: u32, n: u32, src: u32, file: u32, mut storm: impl FnMut(Mem) -> u32) -> (u32, u32) {
    wr(this, n);
    let mut eax = rd(this + 8);
    if eax != 0 || n != 0 {
        eax = storm(Mem::Realloc(eax, n.wrapping_mul(4), file, 0xFFFF_FFFE, 0));
        wr(this + 8, eax);
    }
    let mut edx = 0;
    while edx < n {
        eax = rd(this + 8).wrapping_add(edx * 4);
        if eax != 0 {
            wr(eax, rd(src.wrapping_add(edx * 4)));
        }
        edx += 1;
    }
    wr(this + 4, n);
    (eax, edx)
}

fn set_copy4_h(c: &mut Call) -> u64 {
    let file = rd(super::site() + 0x1A);
    let (this, n, src) = (c.ecx, c.arg(0), c.arg(1));
    let cpu = &mut *c.cpu;
    let (eax, edx) = set_copy4(this, n, src, file, |m| storm_mem(cpu, m));
    eax as u64 | (edx as u64) << 32
}

/// The first site's original against ours, SMemReAlloc a stand-in
/// (answering 0x300 into the page; failing, the original writes at 4):
/// data null or not, a count 0 to 9
/// of a source at 0x200; the calls, the page and EAX, EDX compared.
fn check_set_copy4(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::SET_COPY4[0];
    let file = rd(at + 0x1A);
    let _r = super::frees::ImportSeen::new(cpu, MEM_REALLOC, 20)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    let answer = std::cell::Cell::new(0x300);
    let r = |p: u32, base: u32| if p.wrapping_sub(base) < 0x1000 { p - base } else { p };
    check_with(
        cpu,
        0x5EED_0014_2345_6789,
        100_000,
        |rng, base| {
            wr(base + 0x40, rng.next() % 10);
            wr(base + 0x44, rng.next() % 10);
            wr(base + 0x48, if rng.next() % 2 == 0 { base + 0x300 } else { 0 });
            for k in 0..10 {
                wr(base + 0x200 + 4 * k, rng.next() & 0xF_FFFF);
            }
            answer.set(0x300);
            let n = rng.next() % 10;
            wr(base + 0x3C, n);
            vec![base + 0x40, n, base + 0x200]
        },
        |cpu, base, args| {
            let a = answer.get();
            super::frees::answers(&[if a == 0 { 0 } else { base + a }]);
            let t = cpu_call_eax_edx(cpu, at, args[0], &[args[1], args[2]]);
            *theirs.borrow_mut() = super::frees::take_imports().into_iter().map(|(_, a)| vec![r(a[0], base), a[1], a[2], a[3], a[4]]).collect::<Vec<_>>();
            r(t.0, base) ^ t.1.rotate_left(16)
        },
        |base, args| {
            let mut ours = Vec::new();
            let (eax, edx) = set_copy4(args[0], rd(base + 0x3C), args[2], file, |m| {
                if let Mem::Realloc(p, n, f, l, g) = m {
                    ours.push(vec![r(p, base), n, f, l, g]);
                }
                let a = answer.get();
                if a == 0 { 0 } else { base + a }
            });
            if ours == *theirs.borrow() { r(eax, base) ^ edx.rotate_left(16) } else { 0xBAD0_F4EE }
        },
    )
}

/// A guest thiscall's EAX and EDX.
fn cpu_call_eax_edx(cpu: &mut dyn Cpu, f: u32, this: u32, args: &[u32]) -> (u32, u32) {
    hook::call_regs_edx(cpu, f, hook::Regs32 { ecx: this, edx: 0, ebx: 0, esi: 0, edi: 0 }, args)
}

/// A copy constructor (ECX this, the source on the stack): the first three
/// words 0, the site's own `Set` (its call at `k`) given the source's
/// count (+4) and data (+8); `extra`, the source's +0xc copied too. EAX
/// this.
fn copy_ctor(c: &mut Call, k: u32, extra: bool) -> u64 {
    let set = call_at(super::site(), k);
    let (this, src) = (c.ecx, c.arg(0));
    wr(this, 0);
    wr(this + 4, 0);
    wr(this + 8, 0);
    let (_, mut edx) = cpu_call_eax_edx(c.cpu, set, this, &[rd(src + 4), rd(src + 8)]);
    if extra {
        edx = rd(src + 0xC);
        wr(this + 0xC, edx);
    }
    this as u64 | (edx as u64) << 32
}

fn copy_ctor_h(c: &mut Call) -> u64 {
    copy_ctor(c, 0x1B, false)
}

fn copy_ctor_c_h(c: &mut Call) -> u64 {
    copy_ctor(c, 0x1C, true)
}

/// The first site's original against ours, its `Set` a stand-in: a source
/// of random words (small: none taken for the page's); the call, the page
/// and EAX compared.
fn check_copy_ctor_at(cpu: &mut dyn Cpu, sites: &[u32], k: u32, extra: bool, seed: u64) -> Result<usize, String> {
    for &at in sites {
        if rd(at + k) as u8 != 0xE8 {
            return Err(format!("{at:#x}: its call isn't where the first's is"));
        }
    }
    let at = sites[0];
    let set = call_at(at, k);
    let _s = super::frees::CallSeen::new(cpu, set, 8, 0x5EE1)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        seed,
        100_000,
        |rng, base| {
            for k in 0..4 {
                wr(base + 0x40 + 4 * k, rng.next() & 0xF_FFFF);
                wr(base + 0x80 + 4 * k, rng.next() & 0xF_FFFF);
            }
            vec![base + 0x40, base + 0x80]
        },
        |cpu, base, args| {
            let t = hook::call_fast(cpu, at, args[0], 0, &[args[1]]);
            *theirs.borrow_mut() = super::frees::take_called().into_iter().map(|v| vec![v[0], v[1].wrapping_sub(base), v[2], v[3]]).collect::<Vec<_>>();
            t.wrapping_sub(base)
        },
        |base, args| {
            let (this, src) = (args[0], args[1]);
            for k in 0..3 {
                wr(this + 4 * k, 0);
            }
            let ours = vec![vec![set, this.wrapping_sub(base), rd(src + 4), rd(src + 8)]];
            if extra {
                wr(this + 0xC, rd(src + 0xC));
            }
            if ours == *theirs.borrow() { this.wrapping_sub(base) } else { 0xBAD0_F4EE }
        },
    )
}

fn check_copy_ctor(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_copy_ctor_at(cpu, sites::COPY_CTOR, 0x1B, false, 0x5EED_0016_2345_6789)
}

fn check_copy_ctor_c(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_copy_ctor_at(cpu, sites::COPY_CTOR_C, 0x1C, true, 0x5EED_0017_2345_6789)
}

/// A pointer field at 0 freed (SMemFree, line -1; `file` the site's at
/// +0xe) and zeroed when set. EAX 0, or SMemFree's.
pub fn free_field0(this: u32, file: u32, mut storm: impl FnMut(Mem) -> u32) -> u32 {
    let p = rd(this);
    if p == 0 {
        return 0;
    }
    let eax = storm(Mem::Free(p, file, 0xFFFF_FFFF, 0));
    wr(this, 0);
    eax
}

fn free_field0_h(c: &mut Call) -> u64 {
    let file = rd(super::site() + 0xE);
    let (this, edx) = (c.ecx, c.edx);
    let cpu = &mut *c.cpu;
    let eax = free_field0(this, file, |m| storm_mem(cpu, m));
    eax as u64 | (edx as u64) << 32
}

fn check_free_field0(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::FREE_FIELD0[0];
    let file = rd(at + 0xE);
    let _f = super::frees::ImportSeen::new(cpu, MEM_FREE, 16)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        0x5EED_0018_2345_6789,
        100_000,
        |rng, base| {
            // Not a pointer into the page (ours's copy would be moved).
            wr(base + 0x40, if rng.next() % 3 == 0 { 0 } else { away(rng.next(), base) | 1 });
            vec![base + 0x40]
        },
        |cpu, _, args| {
            super::frees::answers(&[0x5EE1]);
            let t = hook::call_this(cpu, at, args[0]);
            *theirs.borrow_mut() = super::frees::take_imports().into_iter().map(|(_, a)| a).collect::<Vec<_>>();
            t
        },
        |_, args| {
            let mut ours = Vec::new();
            let eax = free_field0(args[0], file, |m| {
                if let Mem::Free(p, f, l, g) = m {
                    ours.push(vec![p, f, l, g]);
                }
                0x5EE1
            });
            if ours == *theirs.borrow() { eax } else { 0xBAD0_F4EE }
        },
    )
}

/// `TRefCntPtr<T>::operator=(T* p)` with a type check (ECX the pointer's
/// holder, p on the stack): p kept only if it is a T (`is_a(p's
/// GetTypeId (vtable +0x1c), the class's id (`class_id`, the site's own
/// call))`), else null; when it changes, the old one's count (+4) one
/// less (at 0 its `release`: vtable +0), the new one's one more. EAX the
/// holder. The calls in the original's order.
pub fn ref_assign(this: u32, p: u32, class_id: impl FnOnce() -> u32, type_id: impl FnOnce(u32) -> u32, is_a: impl FnOnce(u32, u32) -> u32, release: impl FnOnce(u32)) -> u32 {
    let keep = if p != 0 {
        let k = class_id();
        let id = type_id(p);
        if is_a(id, k) != 0 { p } else { 0 }
    } else {
        0
    };
    let old = rd(this);
    if old != keep {
        if old != 0 {
            let n = rd(old + 4).wrapping_sub(1);
            wr(old + 4, n);
            if n == 0 {
                release(old);
            }
        }
        if keep != 0 && p != 0 {
            wr(p + 4, rd(p + 4).wrapping_add(1));
        }
        wr(this, keep);
    }
    this
}

/// A virtual method (vtable offset `o`) of no arguments as the game calls
/// it: ECX the object, EAX its vtable, EDX the method. Its EAX.
fn virtual0(cpu: &mut dyn Cpu, obj: u32, o: u32) -> u32 {
    let vt = rd(obj);
    let f = rd(vt.wrapping_add(o));
    hook::call_regs_eax(cpu, f, vt, hook::Regs32 { ecx: obj, edx: f, ..Default::default() }, &[])
}

fn ref_assign_h(c: &mut Call) -> u64 {
    let at = super::site();
    let (class, is_a) = (call_at(at, 0xD), call_at(at, 0x21));
    let (this, p) = (c.ecx, c.arg(0));
    let cpu = std::cell::RefCell::new(&mut *c.cpu);
    let eax = ref_assign(
        this,
        p,
        || hook::call_fast(*cpu.borrow_mut(), class, 0, 0, &[]),
        |p| virtual0(*cpu.borrow_mut(), p, 0x1C),
        |id, k| hook::call_fast(*cpu.borrow_mut(), is_a, id, k, &[]),
        |old| {
            virtual0(*cpu.borrow_mut(), old, 0);
        },
    );
    eax as u64
}

/// `TRefCntPtr<T>::TRefCntPtr(T* p)` (ECX this, p on the stack): null,
/// then the site's own `operator=` (its call at +0x3b) given p. EAX this.
/// (The original's exception frame: nothing throws through it.)
fn ref_ctor_h(c: &mut Call) -> u64 {
    let assign = call_at(super::site(), 0x3B);
    let (this, p) = (c.ecx, c.arg(0));
    wr(this, 0);
    hook::call_fast(c.cpu, assign, this, c.edx, &[p]);
    this as u64
}

thread_local! {
    /// What `check_ref_assign`'s stand-ins saw: which (0 the class's id,
    /// 1 GetTypeId, 2 IsA, 3 release), ECX, EDX.
    static REF_SEEN: std::cell::RefCell<Vec<[u32; 3]>> = const { std::cell::RefCell::new(Vec::new()) };
    static REF_IS_A: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn ref_seen(which: u32, c: &Call) -> u32 {
    REF_SEEN.with(|s| s.borrow_mut().push([which, c.ecx, c.edx]));
    match which {
        0 => 0x2B77_3364,
        1 => 0x1D00_0000 + c.ecx % 0x1000,
        2 => REF_IS_A.get(),
        _ => 0x5EE1,
    }
}

/// A function's first bytes a jump to `stand` (put back on drop).
struct Patched(u32, [u8; 5]);

impl Patched {
    fn new(f: u32, stand: u32) -> Patched {
        let mut kept = [0u8; 5];
        let mut j = [0xE9, 0, 0, 0, 0];
        j[1..].copy_from_slice(&stand.wrapping_sub(f + 5).to_le_bytes());
        unsafe {
            kept.copy_from_slice(std::slice::from_raw_parts(f as usize as *const u8, 5));
            mem::write(f, &j);
        }
        Patched(f, kept)
    }
}

impl Drop for Patched {
    fn drop(&mut self) {
        unsafe { mem::write(self.0, &self.1) };
    }
}

/// The first site's original against ours, its two calls (the class's id,
/// IsA) and the objects' two methods stand-ins noting ECX and EDX: a
/// holder of null, an old object or the one given; the one given null,
/// another or the old; counts 1 or 2; IsA 0 or 1. The calls, the page and
/// EAX compared.
fn check_ref_assign(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::REF_ASSIGN[0];
    let (class, is_a) = (call_at(at, 0xD), call_at(at, 0x21));
    let thunk = |cpu: &mut dyn Cpu, which: u32| cpu.thunk(0, std::sync::Arc::new(move |c: &mut Call| ref_seen(which, c) as u64)).map_err(|e| e.to_string());
    let (t_class, t_id, t_is_a, t_release) = (thunk(cpu, 0)?, thunk(cpu, 1)?, thunk(cpu, 2)?, thunk(cpu, 3)?);
    let _c = Patched::new(class, t_class);
    let _i = Patched::new(is_a, t_is_a);
    let theirs = std::cell::RefCell::new(Vec::new());
    // The class's id: its ECX and EDX whatever came (not compared); IsA's
    // ECX an id, the others' an object.
    let rel = |v: Vec<[u32; 3]>, base: u32| {
        v.into_iter()
            .map(|[w, c, d]| match w {
                0 => [0, 0, 0],
                2 => [w, c, d],
                _ => [w, c.wrapping_sub(base), d],
            })
            .collect::<Vec<_>>()
    };
    check_with(
        cpu,
        0x5EED_0019_2345_6789,
        100_000,
        |rng, base| {
            let (old, new) = (base + 0x100, base + 0x180);
            for o in [old, new] {
                wr(o, base + 0x300);
                wr(o + 4, 1 + rng.next() % 2);
            }
            wr(base + 0x300, t_release);
            wr(base + 0x31C, t_id);
            wr(base + 0x40, [0, old, new][rng.next() as usize % 3]);
            REF_IS_A.set(rng.next() % 2);
            let p = [0, new, old][rng.next() as usize % 3];
            wr(base + 0x3C, p);
            vec![base + 0x40]
        },
        |cpu, base, args| {
            let t = hook::call_fast(cpu, at, args[0], 0, &[rd(base + 0x3C)]);
            *theirs.borrow_mut() = rel(REF_SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())), base);
            t
        },
        |base, args| {
            let seen = std::cell::RefCell::new(Vec::new());
            let p = rd(base + 0x3C);
            let note = |w: u32, c: u32, d: u32| seen.borrow_mut().push(if w == 2 { [w, c, d] } else { [w, c.wrapping_sub(base), d] });
            let eax = ref_assign(
                args[0],
                p,
                || {
                    seen.borrow_mut().push([0, 0, 0]);
                    0x2B77_3364
                },
                |p| {
                    note(1, p, t_id);
                    0x1D00_0000 + p % 0x1000
                },
                |id, k| {
                    note(2, id, k);
                    REF_IS_A.get()
                },
                |old| note(3, old, t_release),
            );
            if *seen.borrow() == *theirs.borrow() { eax } else { 0xBAD0_F4EE }
        },
    )
}

fn check_ref_ctor(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::REF_CTOR {
        if rd(at + 0x3B) as u8 != 0xE8 {
            return Err(format!("{at:#x}: its call isn't where the first's is"));
        }
    }
    let at = sites::REF_CTOR[0];
    let assign = call_at(at, 0x3B);
    let _s = super::frees::CallSeen::new(cpu, assign, 4, 0x5EE1)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        0x5EED_001A_2345_6789,
        10_000,
        |rng, base| {
            let p = rng.next() & 0xF_FFFF;
            wr(base + 0x3C, p);
            vec![base + 0x40]
        },
        |cpu, base, args| {
            let t = hook::call_fast(cpu, at, args[0], 0, &[rd(base + 0x3C)]);
            *theirs.borrow_mut() = super::frees::take_called().into_iter().map(|v| vec![v[0], v[1].wrapping_sub(base), v[2]]).collect::<Vec<_>>();
            t
        },
        |base, args| {
            wr(args[0], 0);
            let ours = vec![vec![assign, args[0].wrapping_sub(base), rd(base + 0x3C)]];
            if ours == *theirs.borrow() { args[0] } else { 0xBAD0_F4EE }
        },
    )
}

/// A pool's `New` (ECX the pool, the size on the stack): the site's own
/// allocation (its call at +0x2e: the pool's `Alloc(size, file (the
/// site's, +0x29), -2)`, thiscall), then on a block the site's own
/// constructor (+0x4b). EAX the block. (The original's exception frame:
/// nothing throws through it.)
fn pool_new_h(c: &mut Call) -> u64 {
    let at = super::site();
    let (alloc, file, ctor) = (call_at(at, 0x2E), rd(at + 0x29), call_at(at, 0x4B));
    let (pool, size, edx) = (c.ecx, c.arg(0), c.edx);
    let p = hook::call_fast(c.cpu, alloc, pool, edx, &[size, file, 0xFFFF_FFFE]);
    if p != 0 {
        hook::call_fast(c.cpu, ctor, p, edx, &[]);
    }
    p as u64
}

/// [`pool_new_h`] with the vtable (the site's, +0x52) written after the
/// constructor.
fn pool_new_vt_h(c: &mut Call) -> u64 {
    let at = super::site();
    let (alloc, file, ctor, vt) = (call_at(at, 0x2E), rd(at + 0x29), call_at(at, 0x4B), rd(at + 0x52));
    let (pool, size, edx) = (c.ecx, c.arg(0), c.edx);
    let p = hook::call_fast(c.cpu, alloc, pool, edx, &[size, file, 0xFFFF_FFFE]);
    if p != 0 {
        hook::call_fast(c.cpu, ctor, p, edx, &[]);
        wr(p, vt);
    }
    p as u64
}

/// Each site's file and vtable stored and its calls where the first's
/// are; the first site's original against ours, both calls stand-ins (the
/// block one in the page, or null); the calls, the page and EAX compared.
fn check_pool_new_vt(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::POOL_NEW_VT {
        if rd(at + 0x28) as u8 != 0x68 || rd(at + 0x2E) as u8 != 0xE8 || rd(at + 0x4B) as u8 != 0xE8 || rd(at + 0x50) as u16 != 0x06C7 {
            return Err(format!("{at:#x}: its file, calls or vtable aren't where the first's are"));
        }
    }
    let at = sites::POOL_NEW_VT[0];
    let (alloc, file, ctor, vt) = (call_at(at, 0x2E), rd(at + 0x29), call_at(at, 0x4B), rd(at + 0x52));
    let mut n = 0;
    // The block: a fixed page of our own (the stand-in's answer is fixed).
    let block_page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    for block in [block_page, 0] {
        let _a = super::frees::CallSeen::new(cpu, alloc, 12, block)?;
        let _c = super::frees::CallSeen::new(cpu, ctor, 0, 0x5EE2)?;
        let theirs = std::cell::RefCell::new(Vec::new());
        n += check_with(
            cpu,
            0x5EED_001F_2345_6789 ^ block as u64,
            2_000,
            |rng, base| {
                wr(base + 0x3C, rng.next() & 0xFFF);
                if block != 0 {
                    wr(block, 0x1234_5678);
                }
                vec![base + 0x40]
            },
            |cpu, base, args| {
                let t = hook::call_fast(cpu, at, args[0], 0, &[rd(base + 0x3C)]);
                let w = if block != 0 { rd(block) } else { 0 };
                *theirs.borrow_mut() = super::frees::take_called().into_iter().map(|mut v| {
                    if v[0] == alloc {
                        v[1] = v[1].wrapping_sub(base);
                    }
                    v
                }).chain(std::iter::once(vec![w])).collect::<Vec<_>>();
                t
            },
            |base, args| {
                let mut ours = vec![vec![alloc, args[0].wrapping_sub(base), rd(base + 0x3C), file, 0xFFFF_FFFE]];
                if block != 0 {
                    ours.push(vec![ctor, block]);
                    ours.push(vec![vt]);
                } else {
                    ours.push(vec![0]);
                }
                if ours == *theirs.borrow() { block } else { 0xBAD0_F4EE }
            },
        )?;
    }
    mem::unmap(block_page);
    Ok(n)
}

/// `TSHashTable::New(hash, a, b)` (ECX the table `{vtable, +4 the list of
/// all's offset, +8 its terminator, .., +0x1c buckets, +0x24 mask}`): the
/// buckets made first (`init`: the site's own InitBuckets) when the mask
/// is -1; the bucket `hash & mask`, again after `monitor(bucket)` (the
/// site's own MonitorFullness) says it grew; the node made by the table's
/// `vtable[1](bucket, a, b)`, its link in the list of all unlinked and
/// put last (a null node: the terminator, as the original). EAX the node.
pub fn hash_new(this: u32, hash: u32, a: u32, b: u32, init: impl FnOnce(), monitor: impl FnOnce(u32) -> u32, new_node: impl FnOnce(u32, u32, u32) -> u32) -> u32 {
    if rd(this + 0x24) == 0xFFFF_FFFF {
        init();
    }
    let mut bucket = hash & rd(this + 0x24);
    if monitor(bucket) != 0 {
        bucket = hash & rd(this + 0x24);
    }
    let at = rd(this + 0x1C).wrapping_add(bucket.wrapping_mul(12));
    let node = new_node(at, a, b);
    let link = if node != 0 { rd(this + 4).wrapping_add(node) } else { this + 8 };
    unlink(link, 0);
    link_last(this + 8, link, node);
    node
}

fn hash_new_h(c: &mut Call) -> u64 {
    let at = super::site();
    let (init, monitor) = (call_at(at, 0xB), call_at(at, 0x1C));
    let (this, hash, a, b) = (c.ecx, c.arg(0), c.arg(1), c.arg(2));
    let cpu = std::cell::RefCell::new(&mut *c.cpu);
    let eax = hash_new(
        this,
        hash,
        a,
        b,
        || {
            hook::call_fast(*cpu.borrow_mut(), init, this, 0, &[]);
        },
        |bucket| hook::call_fast(*cpu.borrow_mut(), monitor, this, 0, &[bucket]),
        |at, a, b| virtual_n(*cpu.borrow_mut(), this, 4, &[at, a, b]),
    );
    eax as u64
}

thread_local! {
    /// `check_hash_new`'s node maker's answer (an offset in the page, 0
    /// for null) and what it saw.
    static NEW_NODE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static NEW_SEEN: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The first site's original against ours, its two calls stand-ins
/// (MonitorFullness's answer 0, then 1), the node maker a stand-in
/// answering a node of the page (a new one, one already in the list of
/// all; never null: the original then reads at 4): a list of all of 0 to 3 nodes (link at +8), a mask of 0
/// to 3 or -1; the calls, the page and EAX compared.
fn check_hash_new(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::HASH_NEW {
        if rd(at + 0xB) as u8 != 0xE8 || rd(at + 0x1C) as u8 != 0xE8 {
            return Err(format!("{at:#x}: its calls aren't where the first's are"));
        }
    }
    let at = sites::HASH_NEW[0];
    let (init, monitor) = (call_at(at, 0xB), call_at(at, 0x1C));
    let maker = cpu
        .thunk(
            12,
            std::sync::Arc::new(|c: &mut Call| {
                let base = c.ecx - 0x40;
                NEW_SEEN.with(|s| s.borrow_mut().push(vec![2, c.ecx - base, c.edx, c.arg(0).wrapping_sub(base), c.arg(1), c.arg(2)]));
                let n = NEW_NODE.get();
                (if n == 0 { 0 } else { base + n }) as u64
            }),
        )
        .map_err(|e| e.to_string())?;
    let mut n = 0;
    for grew in [0, 1] {
        let _i = super::frees::CallSeen::new(cpu, init, 0, 0x5EE1)?;
        let _m = super::frees::CallSeen::new(cpu, monitor, 4, grew)?;
        let theirs = std::cell::RefCell::new(Vec::new());
        n += check_with(
            cpu,
            0x5EED_0020_2345_6789 ^ grew as u64,
            50_000,
            |rng, base| {
                let this = base + 0x40;
                let count = rng.next() % 4;
                let objs = objects(rng, 4);
                // Not in the list: its link not linked.
                for &o in &objs {
                    wr(base + o + 8, 0);
                }
                build_list(base, 0x44, 8, &objs[..count as usize]);
                wr(this, base + 0x300);
                wr(base + 0x304, maker);
                wr(this + 0x1C, base + 0x200);
                wr(this + 0x24, [0, 1, 3, 0xFFFF_FFFF][rng.next() as usize % 4]);
                NEW_NODE.set(if rng.next() % 2 == 0 { objs[3] } else { objs[0] });
                for k in 0..3 {
                    wr(base + 0x30 + 4 * k, rng.next() & 0xFFFF);
                }
                vec![this]
            },
            |cpu, base, args| {
                let t = hook::call_fast(cpu, at, args[0], 0, &[rd(base + 0x30), rd(base + 0x34), rd(base + 0x38)]);
                let mut v = super::frees::take_called().into_iter().map(|mut v| {
                    v[1] = v[1].wrapping_sub(base);
                    v
                }).collect::<Vec<_>>();
                v.extend(NEW_SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())));
                *theirs.borrow_mut() = v;
                t
            },
            |base, args| {
                let this = args[0];
                let ours = std::cell::RefCell::new(Vec::new());
                let eax = hash_new(
                    this,
                    rd(base + 0x30),
                    rd(base + 0x34),
                    rd(base + 0x38),
                    || ours.borrow_mut().push(vec![init, this - base]),
                    |bucket| {
                        ours.borrow_mut().push(vec![monitor, this - base, bucket]);
                        grew
                    },
                    |at, a, b| {
                        ours.borrow_mut().push(vec![2, this - base, maker, at.wrapping_sub(base), a, b]);
                        let n = NEW_NODE.get();
                        if n == 0 { 0 } else { base + n }
                    },
                );
                // The stand-ins' calls first, then the maker's (theirs as
                // gathered).
                let mut o = ours.into_inner();
                o.sort_by_key(|v| v[0] == 2);
                if o == *theirs.borrow() { eax } else { 0xBAD0_F4EE }
            },
        )?;
    }
    Ok(n)
}

/// Each site's file pushed and its calls where the first's are; the first
/// site's original against ours, both calls stand-ins (the allocation's
/// answer a block or null, two passes); the calls and EAX compared.
fn check_pool_new(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::POOL_NEW {
        if rd(at + 0x28) as u8 != 0x68 || rd(at + 0x2E) as u8 != 0xE8 || rd(at + 0x4B) as u8 != 0xE8 {
            return Err(format!("{at:#x}: its file or calls aren't where the first's are"));
        }
    }
    let at = sites::POOL_NEW[0];
    let (alloc, file, ctor) = (call_at(at, 0x2E), rd(at + 0x29), call_at(at, 0x4B));
    let mut n = 0;
    for block in [0x5EE1_0000u32, 0] {
        let _a = super::frees::CallSeen::new(cpu, alloc, 12, block)?;
        let _c = super::frees::CallSeen::new(cpu, ctor, 0, 0x5EE2)?;
        let theirs = std::cell::RefCell::new(Vec::new());
        n += check_with(
            cpu,
            0x5EED_001B_2345_6789 ^ block as u64,
            2_000,
            |rng, base| {
                let size = rng.next() & 0xFFF;
                wr(base + 0x3C, size);
                vec![base + 0x40]
            },
            |cpu, base, args| {
                let t = hook::call_fast(cpu, at, args[0], 0, &[rd(base + 0x3C)]);
                *theirs.borrow_mut() = super::frees::take_called().into_iter().map(|mut v| {
                    if v[0] == alloc {
                        v[1] = v[1].wrapping_sub(base);
                    }
                    v
                }).collect::<Vec<_>>();
                t
            },
            |base, args| {
                let mut ours = vec![vec![alloc, args[0].wrapping_sub(base), rd(base + 0x3C), file, 0xFFFF_FFFE]];
                if block != 0 {
                    ours.push(vec![ctor, block]);
                }
                if ours == *theirs.borrow() { block } else { 0xBAD0_F4EE }
            },
        )?;
    }
    Ok(n)
}

/// `TSHashTable::InternalClear(warn)` (ECX the table `{vtable, +4 a list
/// of all nodes, +0x10 count, +0x14 buckets' array {max, count (+0x18),
/// data (+0x1c)}}`, warn on the stack): the count 0, the list of all
/// emptied (`unlink_all`: the site's own call, an UnlinkAll's copy); each
/// bucket's nodes (the count and data read anew each time) unlinked
/// (warn: a node whose link isn't linked is the original's endless loop
/// too) or given to the table's `delete` (vtable +0, stdcall, EAX the
/// vtable, EDX the method).
pub fn hash_clear(this: u32, warn: u32, mut delete: impl FnMut(u32)) {
    wr(this + 0x10, 0);
    unlink_all(this + 4);
    let mut i = 0;
    while i < rd(this + 0x18) {
        loop {
            let b = rd(this + 0x1C).wrapping_add(12 * i);
            let node = rd(b + 8);
            if node as i32 <= 0 {
                break;
            }
            if warn != 0 {
                unlink(rd(b).wrapping_add(node), 0);
            } else {
                delete(node);
            }
        }
        i += 1;
    }
}

/// A virtual method (vtable offset `o`) of the arguments `args` as the
/// game calls it: ECX the object, EAX its vtable, EDX the method. Its EAX.
fn virtual_n(cpu: &mut dyn Cpu, obj: u32, o: u32, args: &[u32]) -> u32 {
    let vt = rd(obj);
    let f = rd(vt.wrapping_add(o));
    hook::call_regs_eax(cpu, f, vt, hook::Regs32 { ecx: obj, edx: f, ..Default::default() }, args)
}

fn hash_clear_h(c: &mut Call) -> u64 {
    let (this, warn) = (c.ecx, c.arg(0));
    let cpu = &mut *c.cpu;
    hash_clear(this, warn, |node| {
        virtual_n(cpu, this, 0, &[node]);
    });
    0
}

/// `TSHashTable::Destroy` (ECX the table): the site's own InternalClear
/// (+5) given 1, the count 0, the mask -1, the site's own lists' free
/// (+0x1d) on the buckets' array, which is then zeroed. EAX the free's.
fn hash_destroy_h(c: &mut Call) -> u64 {
    let at = super::site();
    let (clear, free) = (call_at(at, 5), call_at(at, 0x1D));
    let (this, edx) = (c.ecx, c.edx);
    hook::call_fast(c.cpu, clear, this, edx, &[1]);
    wr(this + 0x10, 0);
    wr(this + 0x24, 0xFFFF_FFFF);
    let eax = hook::call_fast(c.cpu, free, this + 0x14, edx, &[]);
    for o in [0x14, 0x18, 0x1C] {
        wr(this + o, 0);
    }
    eax as u64
}

/// `TSHashTable::~TSHashTable` (ECX the table; the vtable the site's at
/// +0x2a): the vtable written, the site's own InternalClear (+0x38) given
/// 1, its lists' free (+0x40) on the buckets' array, its UnlinkAll (+0x4a)
/// on the list of all, whose terminator is then unlinked. EAX this + 8.
/// (The original's exception frame: nothing throws through it.)
fn hash_dtor_h(c: &mut Call) -> u64 {
    let at = super::site();
    let (vt, clear, free, all) = (rd(at + 0x2A), call_at(at, 0x38), call_at(at, 0x40), call_at(at, 0x4A));
    let (this, edx) = (c.ecx, c.edx);
    wr(this, vt);
    hook::call_fast(c.cpu, clear, this, edx, &[1]);
    hook::call_fast(c.cpu, free, this + 0x14, edx, &[]);
    hook::call_fast(c.cpu, all, this + 4, edx, &[]);
    unlink(this + 8, 0);
    (this + 8) as u64
}

thread_local! {
    /// The nodes `check_hash_clear`'s delete stand-in was given.
    static CLEAR_SEEN: std::cell::RefCell<Vec<[u32; 3]>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The first site's original against ours: a table of 0 to 4 buckets at
/// 0x200 (lists of offset 4 of the objects at 0x100..), a list of all at
/// +4 (offset 0x10: the objects' other link), warn 0 or 1; the table's
/// delete a stand-in noting ECX, EDX and the node, unlinking it (a real
/// delete's work). The deletes, the page compared.
fn check_hash_clear(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::HASH_CLEAR[0];
    let del = cpu
        .thunk(
            4,
            std::sync::Arc::new(|c: &mut Call| {
                let node = c.arg(0);
                CLEAR_SEEN.with(|s| s.borrow_mut().push([c.ecx, c.edx, node]));
                unlink(node + 4, 0);
                0
            }),
        )
        .map_err(|e| e.to_string())?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        0x5EED_001C_2345_6789,
        100_000,
        |rng, base| {
            let this = base + 0x40;
            let buckets = rng.next() % 5;
            let mut objs = objects(rng, 8);
            let all = objs.clone();
            for k in 0..buckets {
                let take = (rng.next() % 3) as usize;
                let these: Vec<u32> = objs.drain(..take.min(objs.len())).collect();
                build_list(base, 0x200 + 12 * k, 4, &these);
            }
            build_list(base, 0x44, 0x10, &all[..(rng.next() % 4) as usize]);
            wr(this, base + 0x300);
            wr(base + 0x300, del);
            wr(this + 0x10, rng.next() % 9);
            wr(this + 0x14, buckets);
            wr(this + 0x18, buckets);
            wr(this + 0x1C, base + 0x200);
            let warn = rng.next() % 2;
            wr(base + 0x3C, warn);
            vec![this]
        },
        |cpu, base, args| {
            hook::call_fast(cpu, at, args[0], 0, &[rd(base + 0x3C)]);
            *theirs.borrow_mut() = CLEAR_SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())).into_iter().map(|[c, d, n]| [c.wrapping_sub(base), d, n.wrapping_sub(base)]).collect::<Vec<_>>();
            0
        },
        |base, args| {
            let mut ours = Vec::new();
            let this = args[0];
            hash_clear(this, rd(base + 0x3C), |node| {
                ours.push([this.wrapping_sub(base), del, node.wrapping_sub(base)]);
                unlink(node + 4, 0);
            });
            if ours == *theirs.borrow() { 0 } else { 0xBAD0_F4EE }
        },
    )
}

/// The first site's original against ours, its calls stand-ins: the
/// calls, the page and EAX compared.
fn check_hash_destroy(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::HASH_DESTROY {
        if rd(at + 5) as u8 != 0xE8 || rd(at + 0x1D) as u8 != 0xE8 {
            return Err(format!("{at:#x}: its calls aren't where the first's are"));
        }
    }
    let at = sites::HASH_DESTROY[0];
    let (clear, free) = (call_at(at, 5), call_at(at, 0x1D));
    let _c = super::frees::CallSeen::new(cpu, clear, 4, 0x5EE1)?;
    let _f = super::frees::CallSeen::new(cpu, free, 0, 0x5EE2)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        0x5EED_001D_2345_6789,
        1_000,
        |_, base| vec![base + 0x40],
        |cpu, base, args| {
            let t = hook::call_fast(cpu, at, args[0], 0, &[]);
            *theirs.borrow_mut() = super::frees::take_called().into_iter().map(|mut v| {
                v[1] = v[1].wrapping_sub(base);
                v
            }).collect::<Vec<_>>();
            t
        },
        |base, args| {
            let this = args[0];
            let ours = vec![vec![clear, this - base, 1], vec![free, this + 0x14 - base]];
            wr(this + 0x10, 0);
            wr(this + 0x24, 0xFFFF_FFFF);
            for o in [0x14, 0x18, 0x1C] {
                wr(this + o, 0);
            }
            if ours == *theirs.borrow() { 0x5EE2 } else { 0xBAD0_F4EE }
        },
    )
}

/// The first site's original against ours, its calls stand-ins: the list
/// of all's terminator linked (in a list of its own near the page's end)
/// or not; the calls, the page and EAX compared.
fn check_hash_dtor(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::HASH_DTOR {
        if rd(at + 0x28) as u16 != 0x06C7 || [0x38, 0x40, 0x4A].iter().any(|&k| rd(at + k) as u8 != 0xE8) {
            return Err(format!("{at:#x}: its vtable or calls aren't where the first's are"));
        }
    }
    let at = sites::HASH_DTOR[0];
    let (vt, clear, free, all) = (rd(at + 0x2A), call_at(at, 0x38), call_at(at, 0x40), call_at(at, 0x4A));
    let _c = super::frees::CallSeen::new(cpu, clear, 4, 0x5EE1)?;
    let _f = super::frees::CallSeen::new(cpu, free, 0, 0x5EE2)?;
    let _a = super::frees::CallSeen::new(cpu, all, 0, 0x5EE3)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        0x5EED_001E_2345_6789,
        10_000,
        |rng, base| {
            let this = base + 0x40;
            if rng.next() % 2 == 0 {
                // this + 4 a list's offset word: its terminator at this + 8,
                // linked after a one-object list's terminator at 0x380.
                let (term, other) = (this + 8, base + 0x384);
                wr(base + 0x380, 0);
                wr(other, term);
                wr(other + 4, !term);
                wr(term, other);
                wr(term + 4, !other);
            } else {
                wr(this + 8, 0);
            }
            vec![this]
        },
        |cpu, base, args| {
            let t = hook::call_fast(cpu, at, args[0], 0, &[]);
            *theirs.borrow_mut() = super::frees::take_called().into_iter().map(|mut v| {
                v[1] = v[1].wrapping_sub(base);
                v
            }).collect::<Vec<_>>();
            t
        },
        |base, args| {
            let this = args[0];
            wr(this, vt);
            let ours = vec![vec![clear, this - base, 1], vec![free, this + 0x14 - base], vec![all, this + 4 - base]];
            unlink(this + 8, 0);
            if ours == *theirs.borrow() { this + 8 } else { 0xBAD0_F4EE }
        },
    )
}

/// The copies of `Reallocate` by T's size: their sites, T's size, where
/// the source file is pushed (three times, the same).
const REALLOCATES: [(&[u32], u32, [u32; 3]); 6] = [
    (sites::REALLOCATE4, 4, [18, 49, 112]),
    (sites::REALLOCATE8, 8, [18, 49, 119]),
    (sites::REALLOCATE12, 12, [24, 50, 121]),
    (sites::REALLOCATE16, 16, [20, 47, 126]),
    (sites::REALLOCATE20, 20, [24, 50, 135]),
    (sites::REALLOCATE24, 24, [26, 52, 144]),
];

fn reallocate_at<const K: usize>(c: &mut Call) -> u64 {
    let (_, size, file) = REALLOCATES[K];
    let file = rd(super::site() + file[0]);
    let (this, max, edx) = (c.ecx, c.arg(0), c.edx);
    let cpu = &mut *c.cpu;
    let eax = reallocate(this, max, size, file, |m| storm_mem(cpu, m));
    eax as u64 | (edx as u64) << 32
}

/// A growable array `{+0 max, +4 count, +8 data, +0xc granularity}` made
/// room for `n` elements: the granularity (0: `pow2(n)`, the site's own
/// call, a `Pow2Capped`'s copy) rounded up to, then `reallocate` (the
/// site's own) to that many. (A granularity of 0 from pow2 would be the
/// original's divide fault: none here, 0's remainder taken as 0.)
fn grow_to(n: u32, granularity: u32, pow2: impl FnOnce(u32) -> u32, reallocate: impl FnOnce(u32)) {
    let g = if granularity == 0 { pow2(n) } else { granularity };
    let rem = n.checked_rem(g).unwrap_or(0);
    reallocate(if rem != 0 { g.wrapping_sub(rem).wrapping_add(n) } else { n });
}

/// `TSGrowableArray<T>::New` (ECX the array; `size` T's): room for one
/// more ([`grow_to`] when past the max), the count one more. EAX the new
/// element's address (data + the old count * size).
pub fn grow_new(this: u32, size: u32, pow2: impl FnOnce(u32) -> u32, reallocate: impl FnOnce(u32)) -> u32 {
    let n = rd(this + 4).wrapping_add(1);
    if n > rd(this) {
        grow_to(n, rd(this + 0xC), pow2, reallocate);
    }
    let count = rd(this + 4);
    let at = rd(this + 8).wrapping_add(count.wrapping_mul(size));
    wr(this + 4, count.wrapping_add(1));
    at
}

/// `TSGrowableArray<T>::SetCount` of plain elements (ECX the array, the
/// count on the stack): more than the count and the max, room made
/// ([`grow_to`]); the count set (fewer: nothing destroyed).
pub fn set_count_pod(this: u32, n: u32, pow2: impl FnOnce(u32) -> u32, reallocate: impl FnOnce(u32)) {
    if n > rd(this + 4) && n > rd(this) {
        grow_to(n, rd(this + 0xC), pow2, reallocate);
    }
    wr(this + 4, n);
}

/// A site's call at `k` (an `E8`): its target.
fn call_at(at: u32, k: u32) -> u32 {
    (at + k + 5).wrapping_add(rd(at + k + 1))
}

fn grow_new_at<const SIZE: u32>(c: &mut Call) -> u64 {
    let at = super::site();
    let (pow2, realloc) = (call_at(at, 0x18), call_at(at, 0x32));
    let (this, edx) = (c.ecx, c.edx);
    let cpu = std::cell::RefCell::new(&mut *c.cpu);
    let eax = grow_new(this, SIZE, |n| hook::call_fast(*cpu.borrow_mut(), pow2, this, 0, &[n]), |n| {
        hook::call_fast(*cpu.borrow_mut(), realloc, this, 0, &[n]);
    });
    eax as u64 | (edx as u64) << 32
}

fn set_count_pod_h(c: &mut Call) -> u64 {
    let at = super::site();
    let (pow2, realloc) = (call_at(at, 0x1B), call_at(at, 0x38));
    let (this, n, edx) = (c.ecx, c.arg(0), c.edx);
    let cpu = std::cell::RefCell::new(&mut *c.cpu);
    set_count_pod(this, n, |n| hook::call_fast(*cpu.borrow_mut(), pow2, this, 0, &[n]), |n| {
        hook::call_fast(*cpu.borrow_mut(), realloc, this, 0, &[n]);
    });
    (edx as u64) << 32
}

/// The first site's original against ours, its two calls (pow2 at `p`,
/// reallocate at `r`) stand-ins (pow2's answer 8): an array of a max and a
/// count 0 to 9, a granularity 0, 1, 3 or 8, the count asked 0 to 19
/// (`set_count`); the calls compared, and EAX (`new`'s).
fn check_grow(cpu: &mut dyn Cpu, sites: &[u32], p: u32, r: u32, size: Option<u32>, seed: u64) -> Result<usize, String> {
    for &at in sites {
        if rd(at + p) as u8 != 0xE8 || rd(at + r) as u8 != 0xE8 {
            return Err(format!("{at:#x}: its calls aren't where the first's are"));
        }
    }
    let at = sites[0];
    let (pow2, realloc) = (call_at(at, p), call_at(at, r));
    let _p = super::frees::CallSeen::new(cpu, pow2, 4, 8)?;
    let _r = super::frees::CallSeen::new(cpu, realloc, 4, 0x5EE1)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    let note = |v: Vec<u32>, base: u32| vec![v[0], v[1].wrapping_sub(base), v[2]];
    check_with(
        cpu,
        seed,
        100_000,
        |rng, base| {
            wr(base + 0x40, rng.next() % 10);
            wr(base + 0x44, rng.next() % 10);
            wr(base + 0x48, base + 0x100);
            wr(base + 0x4C, [0, 1, 3, 8][rng.next() as usize % 4]);
            let n = rng.next() % 20;
            wr(base + 0x3C, n);
            vec![base + 0x40, n]
        },
        |cpu, base, args| {
            let t = hook::call_fast(cpu, at, args[0], 0, &[args[1]]);
            *theirs.borrow_mut() = super::frees::take_called().into_iter().map(|v| note(v, base)).collect::<Vec<_>>();
            if size.is_some() { t } else { 0 }
        },
        |base, args| {
            let ours = std::cell::RefCell::new(Vec::new());
            let this = args[0];
            let pow2_f = |n| {
                ours.borrow_mut().push(vec![pow2, this.wrapping_sub(base), n]);
                8
            };
            let realloc_f = |n| ours.borrow_mut().push(vec![realloc, this.wrapping_sub(base), n]);
            let eax = match size {
                Some(s) => grow_new(this, s, pow2_f, realloc_f),
                None => {
                    set_count_pod(this, rd(base + 0x3C), pow2_f, realloc_f);
                    0
                }
            };
            if *ours.borrow() == *theirs.borrow() { eax } else { 0xBAD0_F4EE }
        },
    )
}

fn check_grow_new4(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_grow(cpu, sites::GROW_NEW4, 0x18, 0x32, Some(4), 0x5EED_000C_2345_6789)
}

fn check_grow_new8(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_grow(cpu, sites::GROW_NEW8, 0x18, 0x32, Some(8), 0x5EED_000D_2345_6789)
}

fn check_set_count_pod(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_grow(cpu, sites::SET_COUNT_POD, 0x1B, 0x38, None, 0x5EED_000E_2345_6789)
}

/// Storm's SStrHashHT, SStrCmpI and SStrCmp through Game.dll's imports.
const STR_HASH: u32 = 0x6F6E_B630;
const STR_CMP_I: u32 = 0x6F6E_B5E2;
const STR_CMP: u32 = 0x6F6E_B68A;

/// `TSHashTable::Ptr` by a name (ECX the table, the name on the stack):
/// its hash Storm's (SStrHashHT), along the bucket's chain the first node
/// of that hash at +0 whose name (+0x14) is the same but for case
/// (SStrCmpI, at most 0x7fffffff; some copies SStrCmp: case too). An
/// empty table (mask -1): 0, no hash. `cmp_i` the compare (a name, the
/// name): 0 the same. EAX the node or 0.
pub fn hash_find_name(this: u32, name: u32, hash: impl FnOnce(u32) -> u32, mut cmp_i: impl FnMut(u32, u32) -> u32) -> u32 {
    if rd(this + 0x24) == 0xFFFF_FFFF {
        return 0;
    }
    let h = hash(name);
    let v = rd(rd(this + 0x1C).wrapping_add((h & rd(this + 0x24)).wrapping_mul(12)).wrapping_add(8));
    let mut node = if v as i32 > 0 { v } else { 0 };
    while node as i32 > 0 {
        if rd(node) == h && cmp_i(rd(node + 0x14), name) == 0 {
            return node;
        }
        let bucket = rd(this + 0x1C).wrapping_add((h & rd(this + 0x24)).wrapping_mul(12));
        node = rd(rd(bucket).wrapping_add(node).wrapping_add(4));
    }
    0
}

fn hash_find_name_with(c: &mut Call, fold: bool) -> u64 {
    let (this, name, edx) = (c.ecx, c.arg(0), c.edx);
    let cpu = &mut *c.cpu;
    let eax = hash_find_name(this, name, super::strings::storm_hash_at, |a, b| {
        if a == 0 || b == 0 {
            // Storm's error (SErrSetLastError): the original's.
            cpu.call(if fold { STR_CMP_I } else { STR_CMP }, &[a, b, 0x7FFF_FFFF])
        } else {
            crate::win::msvcr80::cmp_at(a, b, 0x7FFF_FFFF, fold) as u32
        }
    });
    eax as u64 | (edx as u64) << 32
}

fn hash_find_name_h(c: &mut Call) -> u64 {
    hash_find_name_with(c, true)
}

fn hash_find_name_case_h(c: &mut Call) -> u64 {
    hash_find_name_with(c, false)
}

/// `TSHashTable::Ptr` (this, hash[, &key]): a table `{.., +0x1c buckets,
/// +0x24 mask}` (mask -1: empty), each bucket 12 bytes `{link offset, ..,
/// head}`; along the bucket's chain (a node's next at its link + 4, the
/// end ≤ 0) the first node of the hash at +0 (and, with a key, the key's
/// word at +0x14). Left: EAX the node (none: 0); EDX as the original's.
pub fn hash_find(this: u32, hash: u32, key: Option<u32>, edx_in: u32) -> (u32, u32) {
    hash_find_at(this, hash, key, edx_in, 0, 0x14)
}

/// [`hash_find`] of a node whose hash is at `hoff` and key word at `koff`.
pub fn hash_find_at(this: u32, hash: u32, key: Option<u32>, edx_in: u32, hoff: u32, koff: u32) -> (u32, u32) {
    let mask = rd(this + 0x24);
    if mask == 0xFFFF_FFFF {
        return (0, edx_in);
    }
    let v = rd(rd(this + 0x1C) + (mask & hash) * 12 + 8);
    let mut edx = ((v as i32 <= 0) as u32).wrapping_sub(1);
    let mut node = v & edx;
    loop {
        if node as i32 <= 0 {
            return (0, edx);
        }
        if rd(node + hoff) == hash {
            match key {
                None => return (node, edx),
                Some(k) => {
                    edx = rd(node + koff);
                    if edx == rd(k) {
                        return (node, edx);
                    }
                }
            }
        }
        edx = rd(rd(this + 0x1C) + (hash & rd(this + 0x24)) * 12).wrapping_add(node);
        node = rd(edx + 4);
    }
}

fn hash_find_h(c: &mut Call) -> u64 {
    let (eax, edx) = hash_find(c.ecx, c.arg(0), None, c.edx);
    eax as u64 | (edx as u64) << 32
}

fn hash_find_key4_h(c: &mut Call) -> u64 {
    let (eax, edx) = hash_find_at(c.ecx, c.arg(0), Some(c.arg(1)), c.edx, 4, 0x18);
    eax as u64 | (edx as u64) << 32
}

fn hash_find_key_h(c: &mut Call) -> u64 {
    let (eax, edx) = hash_find(c.ecx, c.arg(0), Some(c.arg(1)), c.edx);
    eax as u64 | (edx as u64) << 32
}

/// `TSList::LinkNode` (ECX the list; object, how, relative): the object's
/// link (0: the terminator's) out of where it is, then in before the
/// relative's (0: the terminator: last), or after it when how is 1 (0:
/// first). Each read and write as the original's (a list's offset < 0:
/// the next's link found from its prev). Left: EAX the link, EDX the
/// relative's link.
pub fn link_node(list: u32, obj: u32, how: u32, rel: u32) -> (u32, u32) {
    link_node_at(list, obj, how, rel, true)
}

/// [`link_node`]; `offset` false: the object is its link and so is the
/// relative (the list's offset 0: `TSList<T, 0>`'s copy, its offset read
/// only to link after one).
pub fn link_node_at(list: u32, obj: u32, how: u32, rel: u32, offset: bool) -> (u32, u32) {
    let at = |o: u32| if offset { rd(list).wrapping_add(o) } else { o };
    let link = if obj != 0 { at(obj) } else { list + 4 };
    let prev = rd(link);
    if prev != 0 {
        unlink_known(link, prev);
    }
    let rl = if rel != 0 { at(rel) } else { list + 4 };
    if how != 1 {
        let p = rd(rl);
        wr(link, p);
        wr(link + 4, rd(p + 4));
        wr(p + 4, obj);
        wr(rl, link);
    } else {
        wr(link, rl);
        wr(link + 4, rd(rl + 4));
        let off = rd(list);
        let mut c = rd(rl + 4);
        if c as i32 > 0 {
            let d = if (off as i32) < 0 { rl.wrapping_sub(rd(rd(rl) + 4)) } else { off };
            c = c.wrapping_add(d);
        } else {
            c = !c;
        }
        wr(c, link);
        wr(rl + 4, obj);
    }
    (link, rl)
}

fn link_node_0_h(c: &mut Call) -> u64 {
    let a = c.args();
    let (eax, edx) = link_node_at(c.ecx, a[0], a[1], a[2], false);
    eax as u64 | (edx as u64) << 32
}

/// `TSGrowableArray::Fill` (this: +0xc the data, +0x1c the count; first,
/// &value, count): elements first .. min(first + count, the count) set to
/// the value (`size` 4 or 8 bytes, read again for each: it can be one of
/// them). Left: EAX the index after the last; EDX the data (none set: the
/// end, as the original's registers).
pub fn fill(this: u32, first: u32, value: u32, count: u32, size: u32) -> (u32, u32) {
    let end = first.wrapping_add(count).min(rd(this + 0x1C));
    let mut i = first;
    let mut edx = end;
    while i < end {
        edx = rd(this + 0xC);
        if size == 8 {
            wr(edx.wrapping_add(i.wrapping_mul(8)), rd(value));
            wr(edx.wrapping_add(i.wrapping_mul(8)) + 4, rd(value + 4));
        } else {
            wr(edx.wrapping_add(i.wrapping_mul(4)), rd(value));
            edx = end;
        }
        i += 1;
    }
    (i, edx)
}

fn fill8_h(c: &mut Call) -> u64 {
    let a = c.args();
    let (eax, edx) = fill(c.ecx, a[0], a[1], a[2], 8);
    eax as u64 | (edx as u64) << 32
}

fn fill4_h(c: &mut Call) -> u64 {
    let a = c.args();
    let (eax, edx) = fill(c.ecx, a[0], a[1], a[2], 4);
    eax as u64 | (edx as u64) << 32
}

fn link_node_h(c: &mut Call) -> u64 {
    let a = c.args();
    let (eax, edx) = link_node(c.ecx, a[0], a[1], a[2]);
    eax as u64 | (edx as u64) << 32
}

/// `TSHashTable`'s constructor (ECX this; `vt` its vtable, each site's
/// own: `mov dword [esi], vt` at +3): the vtable, its list at +4 made
/// empty with the offset `off` (an empty list's every link unlinked
/// first, as the original's `ChangeLinkOffset`), +0x10 .. +0x20 0, the
/// mask (+0x24) -1. Left: EAX this, EDX the terminator's next.
pub fn hash_table_new(this: u32, vt: u32, off: u32) -> (u32, u32) {
    wr(this, vt);
    let l = this + 4;
    wr(l + 8, 0);
    wr(l + 4, l + 4);
    wr(l, 0xDDDD_DDDD);
    wr(l + 8, !(l + 4));
    for o in [0x14, 0x18, 0x1C, 0x20, 0x10] {
        wr(this + o, 0);
    }
    let mut edx = 0;
    if rd(l) != off {
        edx = unlink_all(l).1;
        wr(l + 4, l + 4);
        wr(l, off);
        wr(l + 8, !(l + 4));
    }
    wr(this + 0x24, 0xFFFF_FFFF);
    (this, edx)
}

fn hash_table_new_c_h(c: &mut Call) -> u64 {
    let (eax, edx) = hash_table_new(c.ecx, rd(super::site() + 5), 0xC);
    eax as u64 | (edx as u64) << 32
}

fn hash_table_new_10_h(c: &mut Call) -> u64 {
    let (eax, edx) = hash_table_new(c.ecx, rd(super::site() + 5), 0x10);
    eax as u64 | (edx as u64) << 32
}

/// A destructor (ECX this; `vt` the site's, at +6 of its code): the
/// vtable written, the link at +4 unlinked. Left: EAX this + 4, EDX its
/// next (not linked: the caller's).
pub fn link_dtor(this: u32, vt: u32, edx_in: u32) -> (u32, u32) {
    wr(this, vt);
    let l = this + 4;
    let prev = rd(l);
    let edx = if prev != 0 { unlink_known(l, prev).1 } else { edx_in };
    (l, edx)
}

fn link_dtor_h(c: &mut Call) -> u64 {
    let (eax, edx) = link_dtor(c.ecx, rd(super::site() + 6), c.edx);
    eax as u64 | (edx as u64) << 32
}

/// `TRefCnt` release (ECX a holder: its word the object): the object's
/// count (+4) one less; at 0 its vtable's first method (its delete) run as
/// the original's tail jump does (ECX the object, the caller's stack), its
/// EAX returned. Left otherwise: EAX 0 (the original's: the caller's, no
/// caller reads it), EDX the caller's.
pub fn release(cpu: &mut dyn Cpu, holder: u32, edx: u32) -> u64 {
    let p = rd(holder);
    if p == 0 {
        return (edx as u64) << 32;
    }
    let n = rd(p + 4).wrapping_sub(1);
    wr(p + 4, n);
    if n != 0 {
        return (edx as u64) << 32;
    }
    let f = rd(rd(p));
    hook::call_this(cpu, f, p) as u64
}

fn release_h(c: &mut Call) -> u64 {
    release(c.cpu, c.ecx, c.edx)
}

fn check_release(cpu: &mut dyn Cpu) -> Result<usize, String> {
    // Two copies of a holder (0x40) and its object (0x80, vtable at 0x90)
    // whose delete is a function of the game's that only reads
    // (VersionGet: `mov eax, [version]; ret`): memory and EAX compared.
    let at = sites::RELEASE[0];
    let delete = super::natives_simple::VERSION_GET;
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let mut rng = Rng(0x5EED_0016_2345_6789);
    let n = 100_000;
    let mut r = Ok(n);
    for i in 0..n {
        let count = [0, 1, 1, 2, rng.next()][rng.next() as usize % 5];
        let held = rng.next() % 5 != 0;
        for base in [page, page + 0x1000] {
            wr(base + 0x80, base + 0x90);
            wr(base + 0x90, delete);
            wr(base + 0x84, count);
            wr(base + 0x40, if held { base + 0x80 } else { 0 });
        }
        let t = hook::call_this(cpu, at, page + 0x40);
        let o = release(cpu, page + 0x1040, 0) as u32;
        let (tc, oc) = (rd(page + 0x84), rd(page + 0x1084));
        // EAX only when deleted (else the caller's).
        let deleted = held && count == 1;
        if deleted && t != o || tc != oc {
            r = Err(format!("input {i}: count {count:#x}: EAX the original {t:#x}, ours {o:#x}; count {tc:#x}, ours {oc:#x}"));
            break;
        }
    }
    mem::unmap(page);
    r
}

/// (this, n): n's highest power of two (0: 1); `max` or more: `max`, also
/// written to this + 0xc (`write`). A table's size asked (rounded down,
/// capped).
pub fn pow2_capped(this: u32, n: u32, max: u32) -> u32 {
    pow2_capped_w(this, n, max, true)
}

pub fn pow2_capped_w(this: u32, n: u32, max: u32, write: bool) -> u32 {
    if n >= max {
        if write {
            wr(this + 0xC, max);
        }
        return max;
    }
    let mut v = n;
    while v & v.wrapping_sub(1) != 0 {
        v &= v - 1;
    }
    if v == 0 { 1 } else { v }
}

fn pow2_21_h(c: &mut Call) -> u64 {
    pow2_capped(c.ecx, c.arg(0), 0x15) as u64 | (c.edx as u64) << 32
}

fn pow2_32_h(c: &mut Call) -> u64 {
    pow2_capped(c.ecx, c.arg(0), 0x20) as u64 | (c.edx as u64) << 32
}

fn pow2_16_h(c: &mut Call) -> u64 {
    pow2_capped(c.ecx, c.arg(0), 0x10) as u64 | (c.edx as u64) << 32
}

fn pow2_12_h(c: &mut Call) -> u64 {
    pow2_capped(c.ecx, c.arg(0), 0xC) as u64 | (c.edx as u64) << 32
}

/// The cap not written (ECX left as it came: the caller's).
fn pow2_8_nw_h(c: &mut Call) -> u64 {
    pow2_capped_w(c.ecx, c.arg(0), 8, false) as u64 | (c.edx as u64) << 32
}

fn pow2_128_h(c: &mut Call) -> u64 {
    pow2_capped(c.ecx, c.arg(0), 0x80) as u64 | (c.edx as u64) << 32
}

fn check_pow2_128(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2(cpu, 0x6F4D_BED0, 0x80, 0x5EED_0018_2345_6789)
}

fn pow2_10_h(c: &mut Call) -> u64 {
    pow2_capped(c.ecx, c.arg(0), 0xA) as u64 | (c.edx as u64) << 32
}

fn pow2_64_nw_h(c: &mut Call) -> u64 {
    pow2_capped_w(c.ecx, c.arg(0), 0x40, false) as u64 | (c.edx as u64) << 32
}

fn pow2_8_h(c: &mut Call) -> u64 {
    pow2_capped(c.ecx, c.arg(0), 8) as u64 | (c.edx as u64) << 32
}

fn pow2_64_h(c: &mut Call) -> u64 {
    pow2_capped(c.ecx, c.arg(0), 0x40) as u64 | (c.edx as u64) << 32
}

// Checks: the original and ours on copies of the same memory (lists built
// in it: wild pointers would be read through), compared after, with EAX.

pub(super) struct Rng(pub(super) u64);

impl Rng {
    pub(super) fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }
}

const WORDS: u32 = 0x100;

/// A list at `base + list` of `count` objects of 0x20 bytes at `base +
/// 0x100 + 0x20 * k` (in a random order), its links at `offset`; the
/// objects' other words left as they are.
fn build_list(base: u32, list: u32, offset: u32, objects: &[u32]) {
    let l = base + list;
    wr(l, offset);
    let term = l + 4;
    let link = |o: u32| (base + o).wrapping_add(offset);
    let mut prev = term;
    for (k, &o) in objects.iter().enumerate() {
        wr(link(o), prev);
        wr(prev + 4, base + o);
        prev = link(o);
        if k + 1 == objects.len() {
            wr(link(o) + 4, !term);
        }
    }
    wr(term, prev);
    if objects.is_empty() {
        wr(term + 4, !term);
    }
}

/// A random word made never like a pointer into a check's copies (moved,
/// or moved back), nor one a few bits or-ed in make so: its high half not
/// the page's, nor its complement's.
pub(super) fn away(v: u32, page: u32) -> u32 {
    let near = |x: u32| (x >> 16).abs_diff(page >> 16) <= 1;
    if near(v) || near(!v) { v ^ 0x4000_0000 } else { v }
}

pub(super) fn check_with(cpu: &mut dyn Cpu, seed: u64, n: usize, mut setup: impl FnMut(&mut Rng, u32) -> Vec<u32>, mut theirs: impl FnMut(&mut dyn Cpu, u32, &[u32]) -> u32, ours: impl Fn(u32, &[u32]) -> u32) -> Result<usize, String> {
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let (a, b) = (page, page + 0x1000);
    let mut rng = Rng(seed);
    let mut r = Ok(n);
    for i in 0..n {
        for w in 0..WORDS {
            let mut v = rng.next();
            v = away(v, page);
            wr(a + 4 * w, v);
        }
        let args = setup(&mut rng, a);
        let rebased: Vec<u32> = args.iter().map(|x| x - a + b).collect();
        // The same memory at b, its pointers into a moved to b.
        for w in 0..WORDS {
            let v = rd(a + 4 * w);
            wr(b + 4 * w, if (a..a + 0x400).contains(&v) { v - a + b } else if (a..a + 0x400).contains(&!v) { !(!v - a + b) } else { v });
        }
        let t = theirs(cpu, a, &args);
        let o = ours(b, &rebased);
        let back = |v: u32| if (b..b + 0x400).contains(&v) { v - b + a } else if (b..b + 0x400).contains(&!v) { !(!v - b + a) } else { v };
        let tw: Vec<u32> = (0..WORDS).map(|w| rd(a + 4 * w)).collect();
        let ow: Vec<u32> = (0..WORDS).map(|w| back(rd(b + 4 * w))).collect();
        // EAX the same as it is or moved back (a value that only looks like
        // a pointer into ours's page: a hash, a count).
        if tw != ow || (t != back(o) && t != o) {
            let w = (0..WORDS as usize).find(|&w| tw[w] != ow[w]);
            r = Err(match w {
                Some(w) => format!("input {i}: word {w:#x} the original {:#010x}, ours {:#010x}", tw[w], ow[w]),
                None => format!("input {i}: EAX the original {t:#010x}, ours {:#010x}", back(o)),
            });
            break;
        }
    }
    mem::unmap(page);
    r
}

/// Objects for a list: `count` of the eight slots at 0x100.., shuffled.
fn objects(rng: &mut Rng, count: u32) -> Vec<u32> {
    let mut o: Vec<u32> = (0..8).map(|k| 0x100 + 0x20 * k).collect();
    for k in (1..o.len()).rev() {
        o.swap(k, rng.next() as usize % (k + 1));
    }
    o.truncate(count as usize);
    o
}

fn check_clear(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::CLEAR[0];
    check_with(
        cpu,
        0x5EED_0001_2345_6789,
        100_000,
        |rng, base| {
            let n = rng.next() % 9;
            let offset = 4 * (rng.next() % 6);
            let objs = objects(rng, n);
            build_list(base, 0x40, offset, &objs);
            vec![base + 0x40]
        },
        |cpu, _, args| hook::call_this(cpu, at, args[0]),
        |_, args| clear(args[0]).0,
    )
}

fn check_unlink_all_at(cpu: &mut dyn Cpu, at: u32, zero: bool, seed: u64) -> Result<usize, String> {
    // An empty list: EAX the caller's in the original (not compared).
    let empty = std::cell::Cell::new(false);
    check_with(
        cpu,
        seed,
        100_000,
        |rng, base| {
            let n = rng.next() % 9;
            empty.set(n == 0);
            let offset = if zero { 0 } else { 4 * (rng.next() % 6) };
            let objs = objects(rng, n);
            build_list(base, 0x40, offset, &objs);
            vec![base + 0x40]
        },
        |cpu, _, args| {
            let t = hook::call_this(cpu, at, args[0]);
            if empty.get() { 0 } else { t }
        },
        |_, args| {
            let o = if zero { unlink_all_0(args[0], 0).0 } else { unlink_all(args[0]).0 };
            if empty.get() { 0 } else { o }
        },
    )
}

/// Every site's free (the call at +0x51 SMemFree's import, `push 0; push
/// -1; push file`); the first's original against ours on lists of 0 to 8
/// objects, flags 0 to 3, SMemFree's import a stand-in: the frees (their
/// pointer less the list) compared too.
fn check_list_delete(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::LIST_DELETE {
        let call = (at + 0x56).wrapping_add(rd(at + 0x52));
        let [_, line, flags] = list_delete_free(at);
        if rd(at + 0x51) as u8 != 0xE8 || call != 0x6F6E_B558 || line != 0xFFFF_FFFF || flags != 0 {
            return Err(format!("{at:#x}: not SMemFree's call of the first's"));
        }
    }
    let at = sites::LIST_DELETE[0];
    let _seen = super::frees::FreeSeen::new(cpu)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    let r = check_with(
        cpu,
        0x5EED_0006_2345_6789,
        100_000,
        |rng, base| {
            let n = rng.next() % 9;
            let offset = 4 * (rng.next() % 6);
            let objs = objects(rng, n);
            build_list(base, 0x40, offset, &objs);
            vec![base + 0x40, rng.next() % 4]
        },
        |cpu, _, args| {
            let t = hook::call_fast(cpu, at, args[0], 0, &[args[1]]);
            *theirs.borrow_mut() = super::frees::take_seen().iter().map(|o| if let super::frees::Out::Free(a) = o { [a[0].wrapping_sub(args[0]), a[1], a[2], a[3]] } else { [0; 4] }).collect::<Vec<_>>();
            t
        },
        |_, args| {
            let [file, line, flags] = list_delete_free(at);
            let mut ours = Vec::new();
            let (eax, _) = list_delete(args[0], args[1], |p| {
                ours.push([p.wrapping_sub(args[0]), file, line, flags]);
                0
            });
            if ours == *theirs.borrow() { eax } else { 0xBAD0_F4EE }
        },
    );
    r
}

/// Every site's free (SMemFree's import called at +0x6d, `push 0; push
/// -2`); the first's original against ours on arrays of 0 to 3 lists (the
/// objects' links at 0, 8, 0x10), the data sometimes null, SMemFree's
/// import a stand-in: the frees compared too.
fn check_lists_free(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::LISTS_FREE {
        let [_, line, flags] = lists_free_args(at);
        if rd(at + 0x6D) as u8 != 0xE8 || (at + 0x72).wrapping_add(rd(at + 0x6E)) != 0x6F6E_B558 || line != 0xFFFF_FFFE || flags != 0 {
            return Err(format!("{at:#x}: not SMemFree's call of the first's"));
        }
    }
    let at = sites::LISTS_FREE[0];
    let _seen = super::frees::FreeSeen::new(cpu)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        0x5EED_0007_2345_6789,
        100_000,
        |rng, base| {
            let n = rng.next() % 4;
            let mut objs = objects(rng, 8);
            for k in 0..n {
                let take = (rng.next() % 4) as usize;
                let these: Vec<u32> = objs.drain(..take.min(objs.len())).collect();
                build_list(base, 0x60 + 12 * k, 8 * k, &these);
            }
            wr(base + 0x44, n);
            wr(base + 0x48, if n == 0 && rng.next() % 2 == 0 { 0 } else { base + 0x60 });
            vec![base + 0x40]
        },
        |cpu, base, args| {
            let t = hook::call_this(cpu, at, args[0]);
            *theirs.borrow_mut() = super::frees::take_seen().iter().map(|o| if let super::frees::Out::Free(a) = o { [a[0].wrapping_sub(base), a[1], a[2], a[3]] } else { [0; 4] }).collect::<Vec<_>>();
            // The free's answer, else what isn't SMemFree's: not compared.
            if theirs.borrow().is_empty() { 0 } else { t }
        },
        |base, args| {
            let [file, line, flags] = lists_free_args(at);
            let mut ours = Vec::new();
            let (eax, _) = lists_free(args[0], 0, |p| {
                ours.push([p.wrapping_sub(base), file, line, flags]);
                0x5101
            });
            if ours != *theirs.borrow() {
                0xBAD0_F4EE
            } else if ours.is_empty() {
                0
            } else {
                eax
            }
        },
    )
}

/// Every site's resize call at +0x88; the first's original against ours
/// on tables of 4 buckets (one of 0 to 8 objects, their links at 8), the
/// mask, the fullness and the bucket random, the resize a stand-in: its
/// calls compared too.
fn check_hash_monitor(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::HASH_MONITOR {
        if rd(at + 0x88) as u8 != 0xE8 {
            return Err(format!("{at:#x}: no call at +0x88"));
        }
    }
    let at = sites::HASH_MONITOR[0];
    let _seen = super::frees::CallSeen::new(cpu, hash_monitor_resize(at), 4, 0x5EE0)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        0x5EED_0008_2345_6789,
        100_000,
        |rng, base| {
            for k in 0..4 {
                build_list(base, 0x80 + 12 * k, 8, &[]);
            }
            let bucket = rng.next() % 4;
            let n = rng.next() % 9;
            let objs = objects(rng, n);
            build_list(base, 0x80 + 12 * bucket, 8, &objs);
            wr(base + 0x50, rng.next() % 20);
            wr(base + 0x5C, base + 0x80);
            wr(base + 0x64, if rng.next() % 8 == 0 { 0x1FFF + rng.next() % 3 } else { rng.next() % 0x2000 });
            // (The bucket in a word too: check_with moves arguments as pointers.)
            wr(base + 0x3C, bucket);
            vec![base + 0x40, bucket]
        },
        |cpu, base, args| {
            let t = hook::call_fast(cpu, at, args[0], 0, &[args[1]]);
            *theirs.borrow_mut() = super::frees::take_called().into_iter().map(|v| vec![v[1].wrapping_sub(base), v[2]]).collect::<Vec<_>>();
            t
        },
        |base, args| {
            let mut ours = Vec::new();
            let eax = hash_monitor(args[0], rd(base + 0x3C), |size| ours.push(vec![args[0].wrapping_sub(base), size]));
            if ours == *theirs.borrow() { eax } else { 0xBAD0_F4EE }
        },
    )
}

/// Every site's SetCount call at +0x12; the first's original against
/// ours on 4 buckets (each a list of its own objects, its offset 0, 4, 8
/// or 0x10), SetCount a stand-in: its calls compared too. EAX not (a
/// void's).
fn check_hash_init(cpu: &mut dyn Cpu) -> Result<usize, String> {
    for &at in sites::HASH_INIT {
        if rd(at + 0x12) as u8 != 0xE8 {
            return Err(format!("{at:#x}: no call at +0x12"));
        }
    }
    let at = sites::HASH_INIT[0];
    let _seen = super::frees::CallSeen::new(cpu, hash_init_set_count(at), 4, 0x5EE0)?;
    let theirs = std::cell::RefCell::new(Vec::new());
    check_with(
        cpu,
        0x5EED_0009_2345_6789,
        100_000,
        |rng, base| {
            let mut objs = objects(rng, 8);
            for k in 0..4 {
                let take = (rng.next() % 3) as usize;
                let these: Vec<u32> = objs.drain(..take.min(objs.len())).collect();
                build_list(base, 0x80 + 12 * k, [0, 4, 8, 0x10][(rng.next() % 4) as usize], &these);
            }
            wr(base + 0x5C, base + 0x80);
            vec![base + 0x40]
        },
        |cpu, base, args| {
            hook::call_this(cpu, at, args[0]);
            *theirs.borrow_mut() = super::frees::take_called().into_iter().map(|v| vec![v[1].wrapping_sub(base), v[2]]).collect::<Vec<_>>();
            0
        },
        |base, args| {
            let mut ours = Vec::new();
            hash_init(args[0], |array, n| ours.push(vec![array.wrapping_sub(base), n]));
            if ours == *theirs.borrow() { 0 } else { 0xBAD0_F4EE }
        },
    )
}

fn check_unlink_all(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_unlink_all_at(cpu, sites::UNLINK_ALL[0], false, 0x5EED_0003_2345_6789)
}

fn check_unlink_all_0(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_unlink_all_at(cpu, sites::UNLINK_ALL_0[0], true, 0x5EED_0004_2345_6789)
}

fn check_clear_0(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::CLEAR_0[0];
    check_with(
        cpu,
        0x5EED_0005_2345_6789,
        100_000,
        |rng, base| {
            let n = rng.next() % 9;
            let objs = objects(rng, n);
            build_list(base, 0x40, 0, &objs);
            vec![base + 0x40]
        },
        |cpu, _, args| hook::call_this(cpu, at, args[0]),
        |_, args| clear_0(args[0], 0).0,
    )
}

fn check_unlink_two(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::UNLINK_TWO[0];
    check_with(
        cpu,
        0x5EED_0002_2345_6789,
        100_000,
        |rng, base| {
            // Two lists through the same objects (links at +4 and +0xc),
            // the object unlinked one of theirs, either link maybe unlinked
            // already (prev 0).
            let n = 1 + rng.next() % 8;
            let objs = objects(rng, n);
            build_list(base, 0x40, 4, &objs);
            let mut other = objs.clone();
            for k in (1..other.len()).rev() {
                other.swap(k, rng.next() as usize % (k + 1));
            }
            build_list(base, 0x60, 0xC, &other);
            let this = base + objs[rng.next() as usize % objs.len()];
            for off in [4, 0xC] {
                if rng.next() % 4 == 0 {
                    wr(this + off, 0);
                }
            }
            vec![this]
        },
        |cpu, _, args| hook::call_this(cpu, at, args[0]),
        |_, args| unlink_two(args[0], 0).0,
    )
}

fn check_pow2(cpu: &mut dyn Cpu, at: u32, max: u32, seed: u64) -> Result<usize, String> {
    check_pow2_w(cpu, at, max, true, seed)
}

fn check_pow2_w(cpu: &mut dyn Cpu, at: u32, max: u32, write: bool, seed: u64) -> Result<usize, String> {
    let n = std::cell::Cell::new(0);
    check_with(
        cpu,
        seed,
        100_000,
        |rng, base| {
            n.set(match rng.next() % 4 {
                0 => rng.next(),
                1 => rng.next() % (2 * max),
                2 => max,
                _ => rng.next() % 4,
            });
            vec![base + 0x80]
        },
        |cpu, _, args| hook::call_fast(cpu, at, args[0], 0, &[n.get()]),
        |_, args| pow2_capped_w(args[0], n.get(), max, write),
    )
}

fn check_pow2_32(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2(cpu, sites::POW2_32[0], 0x20, 0x5EED_000A_2345_6789)
}

fn check_pow2_16(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2(cpu, sites::POW2_16[0], 0x10, 0x5EED_000B_2345_6789)
}

fn check_pow2_12(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2(cpu, sites::POW2_12[0], 0xC, 0x5EED_000C_2345_6789)
}

fn check_pow2_8_nw(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2_w(cpu, sites::POW2_8_NW[0], 8, false, 0x5EED_000D_2345_6789)
}

fn check_link_node(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_link_node_at(cpu, sites::LINK_NODE[0], true)
}

fn check_link_node_0(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_link_node_at(cpu, sites::LINK_NODE_0[0], false)
}

fn check_link_node_at(cpu: &mut dyn Cpu, at: u32, with_offset: bool) -> Result<usize, String> {
    // How, and the relative as an offset in the copy (0: none).
    let (how, rel) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
    let abs = |base: u32, r: u32| if r == 0 { 0 } else { base + r };
    check_with(
        cpu,
        0x5EED_000E_2345_6789,
        100_000,
        |rng, base| {
            // Objects of 0x20 at 0x120.., the first n in the list (links
            // at an offset -8 .. 0x14), the rest not linked (prev 0). The
            // object moved: any (none, the terminator out, is a broken
            // list); the relative: a linked one but it, or none.
            let offset = if with_offset { (4 * (rng.next() % 8)).wrapping_sub(8) } else { 0 };
            let mut all: Vec<u32> = (0..8).map(|k| 0x120 + 0x20 * k).collect();
            for k in (1..all.len()).rev() {
                all.swap(k, rng.next() as usize % (k + 1));
            }
            let n = (rng.next() % 9) as usize;
            for &o in &all[n..] {
                wr((base + o).wrapping_add(offset), 0);
            }
            build_list(base, 0x40, offset, &all[..n]);
            let obj = all[rng.next() as usize % 8];
            let others: Vec<u32> = all[..n].iter().copied().filter(|&o| o != obj).collect();
            rel.set(if others.is_empty() || rng.next() % 4 == 0 { 0 } else { others[rng.next() as usize % others.len()] });
            how.set([1, 1, 2, 0, rng.next()][rng.next() as usize % 5]);
            // After the terminator with an offset < 0: the next's link
            // found from the terminator's prev, the last link (not an
            // object's): a wild write in the original too. Not asked.
            if (offset as i32) < 0 && rel.get() == 0 && how.get() == 1 {
                how.set(0);
            }
            vec![base + 0x40, base + obj]
        },
        |cpu, base, args| {
            hook::call_fast(cpu, at, args[0], 0, &[args[1], how.get(), abs(base, rel.get())]);
            0
        },
        |base, args| {
            link_node_at(args[0], args[1], how.get(), abs(base, rel.get()), with_offset);
            0
        },
    )
}

fn check_pow2_10(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2(cpu, sites::POW2_10[0], 0xA, 0x5EED_000F_2345_6789)
}

fn check_pow2_64_nw(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2_w(cpu, sites::POW2_64_NW[0], 0x40, false, 0x5EED_0010_2345_6789)
}

fn check_fill(cpu: &mut dyn Cpu, at: u32, size: u32, seed: u64) -> Result<usize, String> {
    // this at 0x40 (+0xc the data at 0x100, +0x1c a count up to 0x20);
    // the value at 0x80, or in the data.
    let a = std::cell::Cell::new([0u32; 3]);
    check_with(
        cpu,
        seed,
        100_000,
        |rng, base| {
            wr(base + 0x4C, base + 0x100);
            wr(base + 0x5C, rng.next() % 0x21);
            let first = [rng.next() % 0x24, rng.next()][(rng.next() % 8 == 0) as usize];
            let count = [rng.next() % 0x24, rng.next()][(rng.next() % 8 == 0) as usize];
            let value = if rng.next() % 4 == 0 { 0x100 + size * (rng.next() % 0x20) } else { 0x80 };
            a.set([first, value, count]);
            vec![base + 0x40]
        },
        |cpu, base, args| {
            let [f, v, n] = a.get();
            hook::call_fast(cpu, at, args[0], 0, &[f, base + v, n])
        },
        |base, args| {
            let [f, v, n] = a.get();
            fill(args[0], f, base + v, n, size).0
        },
    )
}

fn check_fill8(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_fill(cpu, sites::FILL8[0], 8, 0x5EED_0011_2345_6789)
}

fn check_fill4(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_fill(cpu, sites::FILL4[0], 4, 0x5EED_0012_2345_6789)
}

fn check_hash_table_new(cpu: &mut dyn Cpu, at: u32, off: u32, seed: u64) -> Result<usize, String> {
    let vt = rd(at + 5);
    check_with(
        cpu,
        seed,
        10_000,
        |_, base| vec![base + 0x40],
        |cpu, _, args| hook::call_this(cpu, at, args[0]),
        |_, args| hash_table_new(args[0], vt, off).0,
    )
}

fn check_hash_table_new_c(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_hash_table_new(cpu, sites::HASH_TABLE_NEW_C[0], 0xC, 0x5EED_0013_2345_6789)
}

fn check_hash_table_new_10(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_hash_table_new(cpu, sites::HASH_TABLE_NEW_10[0], 0x10, 0x5EED_0014_2345_6789)
}

fn check_link_dtor(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::LINK_DTOR[0];
    let vt = rd(at + 6);
    check_with(
        cpu,
        0x5EED_0015_2345_6789,
        100_000,
        |rng, base| {
            // Objects with their link at +4 in a list; one destroyed,
            // linked or not.
            let n = 1 + rng.next() % 8;
            let objs = objects(rng, n);
            build_list(base, 0x40, 4, &objs);
            let this = base + objs[rng.next() as usize % objs.len()];
            if rng.next() % 4 == 0 {
                wr(this + 4, 0);
            }
            vec![this]
        },
        |cpu, _, args| hook::call_this(cpu, at, args[0]),
        |_, args| link_dtor(args[0], vt, 0).0,
    )
}

fn check_pow2_8(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2(cpu, sites::POW2_8[0], 8, 0x5EED_0005_2345_6789)
}

fn check_unlink(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::UNLINK[0];
    // Not linked: EAX the caller's (not compared).
    let linked = std::cell::Cell::new(true);
    check_with(
        cpu,
        0x5EED_0006_2345_6789,
        100_000,
        |rng, base| {
            let n = 1 + rng.next() % 8;
            let offset = 4 * (rng.next() % 6);
            let objs = objects(rng, n);
            build_list(base, 0x40, offset, &objs);
            let link = base + objs[rng.next() as usize % objs.len()] + offset;
            if rng.next() % 4 == 0 {
                wr(link, 0);
            }
            linked.set(rd(link) != 0);
            vec![link]
        },
        |cpu, _, args| {
            let r = hook::call_this(cpu, at, args[0]);
            if linked.get() { r } else { 0 }
        },
        |_, args| unlink(args[0], 0).0,
    )
}

fn check_unlink_two_if(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::UNLINK_TWO_IF[0];
    let linked = std::cell::Cell::new(true);
    check_with(
        cpu,
        0x5EED_0007_2345_6789,
        100_000,
        |rng, base| {
            let n = 1 + rng.next() % 8;
            let objs = objects(rng, n);
            build_list(base, 0x40, 4, &objs);
            let mut other = objs.clone();
            for k in (1..other.len()).rev() {
                other.swap(k, rng.next() as usize % (k + 1));
            }
            build_list(base, 0x60, 0xC, &other);
            let this = base + objs[rng.next() as usize % objs.len()];
            for off in [4, 8, 0xC] {
                if rng.next() % 5 == 0 {
                    wr(this + off, 0);
                }
            }
            linked.set(rd(this + 8) != 0);
            vec![this]
        },
        |cpu, _, args| {
            let r = hook::call_fast(cpu, at, 0, 0, &[args[0]]);
            if linked.get() { r } else { 0 }
        },
        |_, args| unlink_two_if(args[0], 0).0,
    )
}

fn check_hash(cpu: &mut dyn Cpu, at: u32, keyed: bool, seed: u64) -> Result<usize, String> {
    check_hash_at(cpu, at, keyed, seed, 0, 0x14)
}

fn check_hash_find_key4(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_hash_at(cpu, sites::HASH_FIND_KEY4[0], true, 0x5EED_0017_2345_6789, 4, 0x18)
}

fn check_hash_at(cpu: &mut dyn Cpu, at: u32, keyed: bool, seed: u64, hoff: u32, koff: u32) -> Result<usize, String> {
    // this at 0 (+0x1c the buckets at 0x40, +0x24 the mask); 8 buckets of
    // 12; nodes of 0x20 at 0x100.., chains only forward (no cycles: a
    // search for a missing node ends); the key at 0x3f0.
    let hash = std::cell::Cell::new(0);
    check_with(
        cpu,
        seed,
        100_000,
        |rng, base| {
            let mask = [0xFFFF_FFFF, 0, 1, 3, 7, 7][rng.next() as usize % 6];
            wr(base + 0x1C, base + 0x40);
            wr(base + 0x24, mask);
            let off = 4 * (rng.next() % 4);
            // An end: 0, any negative (never one whose complement points into
            // the copies: moved as a pointer), the terminator's.
            let end = |rng: &mut Rng| {
                let mut v = 0x8000_0000 | rng.next();
                if (base..base + 0x2000).contains(&!v) {
                    v = 0x8000_0000;
                }
                [0, v, !(base + 0x40)][rng.next() as usize % 3]
            };
            for k in 0..8u32 {
                let node = base + 0x100 + 0x20 * k;
                wr(node + hoff, rng.next() % 8);
                wr(node + koff, rng.next() % 3);
                let next = if k < 7 && rng.next() % 3 != 0 { base + 0x100 + 0x20 * (k + 1 + rng.next() % (7 - k)) } else { end(rng) };
                wr(node + off + 4, next);
            }
            for b in 0..8u32 {
                let bucket = base + 0x40 + 12 * b;
                wr(bucket, off);
                let head = if rng.next() % 4 != 0 { base + 0x100 + 0x20 * (rng.next() % 8) } else { end(rng) };
                wr(bucket + 8, head);
            }
            wr(base + 0x3F0, rng.next() % 3);
            hash.set(rng.next() % 9);
            vec![base, base + 0x3F0]
        },
        |cpu, _, args| hook::call_fast(cpu, at, args[0], 0, &[hash.get(), args[1]]),
        |_, args| hash_find_at(args[0], hash.get(), keyed.then_some(args[1]), 0, hoff, koff).0,
    )
}

/// Every site's calls (SStrHashHT at +0x17, SStrCmpI (or SStrCmp) at
/// +0x4e, the imports'); the first's original against ours (Storm's own hash and
/// compare: replacements aren't in yet) on tables of 8 buckets, nodes
/// named among a few names that differ by case or not at all, their hash
/// the name's or not, chains only forward; the name looked for one of them
/// or another.
fn check_hash_find_name(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_hash_find_name_at(cpu, sites::HASH_FIND_NAME, true)
}

fn check_hash_find_name_case(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_hash_find_name_at(cpu, sites::HASH_FIND_NAME_CASE, false)
}

fn check_hash_find_name_at(cpu: &mut dyn Cpu, sites: &[u32], fold: bool) -> Result<usize, String> {
    for &at in sites {
        let call = |k: u32| (rd(at + k) as u8 == 0xE8).then(|| (at + k + 5).wrapping_add(rd(at + k + 1)));
        if call(0x17) != Some(STR_HASH) || call(0x4E) != Some(if fold { STR_CMP_I } else { STR_CMP }) {
            return Err(format!("{at:#x}: not Storm's hash and compare"));
        }
    }
    let at = sites[0];
    const NAMES: [&[u8]; 6] = [b"Unit", b"UNIT", b"unit2", b"A/b", b"a\\B", b""];
    check_with(
        cpu,
        0x5EED_000A_2345_6789,
        100_000,
        |rng, base| {
            // The names at 0x380.. (8 bytes each), 0x3e0 a name not among the nodes'.
            for (k, n) in NAMES.iter().enumerate() {
                let p = base + 0x380 + 8 * k as u32;
                unsafe { mem::write(p, n) };
                unsafe { mem::write(p + n.len() as u32, &[0]) };
            }
            unsafe { mem::write(base + 0x3E0, b"other\0") };
            let mask = [0xFFFF_FFFF, 0, 1, 3, 7, 7][rng.next() as usize % 6];
            wr(base + 0x1C, base + 0x40);
            wr(base + 0x24, mask);
            let off = 4 * (rng.next() % 4);
            for k in 0..8u32 {
                let node = base + 0x100 + 0x20 * k;
                let n = rng.next() % 6;
                let name = base + 0x380 + 8 * n;
                wr(node + 0x14, name);
                wr(node, if rng.next() % 4 == 0 { rng.next() % 8 } else { super::strings::storm_hash(NAMES[n as usize]) });
                let next = if k < 7 && rng.next() % 3 != 0 { base + 0x100 + 0x20 * (k + 1 + rng.next() % (7 - k)) } else { [0, 0x8000_0000, !(base + 0x40)][rng.next() as usize % 3] };
                wr(node + off + 4, next);
            }
            for b in 0..8u32 {
                let bucket = base + 0x40 + 12 * b;
                wr(bucket, off);
                let head = if rng.next() % 4 != 0 { base + 0x100 + 0x20 * (rng.next() % 8) } else { [0, 0x8000_0000, !(base + 0x40)][rng.next() as usize % 3] };
                wr(bucket + 8, head);
            }
            let key = if rng.next() % 7 == 0 { base + 0x3E0 } else { base + 0x380 + 8 * (rng.next() % 6) };
            vec![base, key]
        },
        |cpu, _, args| hook::call_fast(cpu, at, args[0], 0, &[args[1]]),
        |_, args| hash_find_name(args[0], args[1], super::strings::storm_hash_at, |a, b| crate::win::msvcr80::cmp_at(a, b, 0x7FFF_FFFF, fold) as u32),
    )
}

/// Each copy's sites the same file three times; its first site's original
/// against ours (the sites' calls those imports': `twins.py`), Storm's
/// three a stand-in each: the data at 0x200 (a count of 0 to 8 elements of
/// random words), grown in place or not, the new block at 0x300, the max 0
/// to 9; the calls asked compared (their pointers less the page's) and the
/// page.
fn check_reallocate_at<const K: usize>(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let (sites, size, files) = REALLOCATES[K];
    for &at in sites {
        if files.iter().any(|&o| rd(at + o) != rd(at + files[0])) {
            return Err(format!("{at:#x}: its files differ"));
        }
    }
    let at = sites[0];
    let file = rd(at + files[0]);
    let _r = super::frees::ImportSeen::new(cpu, MEM_REALLOC, 20)?;
    let _a = super::frees::ImportSeen::new(cpu, MEM_ALLOC, 16)?;
    let _f = super::frees::ImportSeen::new(cpu, MEM_FREE, 16)?;
    let choice = std::cell::Cell::new((false, false));
    let theirs = std::cell::RefCell::new(Vec::new());
    // A pointer into the page less the page's.
    let rel = |m: Mem, base: u32| {
        let r = |p: u32| if p.wrapping_sub(base) < 0x1000 { p - base } else { p };
        match m {
            Mem::Realloc(p, n, f, l, g) => Mem::Realloc(r(p), n, f, l, g),
            Mem::Alloc(n, f, l, g) => Mem::Alloc(n, f, l, g),
            Mem::Free(p, f, l, g) => Mem::Free(r(p), f, l, g),
        }
    };
    check_with(
        cpu,
        0x5EED_000B_2345_6789,
        100_000,
        |rng, base| {
            let has = rng.next() % 5 != 0;
            wr(base + 0x48, if has { base + 0x200 } else { 0 });
            wr(base + 0x44, rng.next() % if size > 16 { 6 } else { 9 });
            wr(base + 0x40, rng.next() % 9);
            // (A new block always: the original writes through a null one's
            // elements after the first.)
            choice.set((rng.next() % 3 == 0, true));
            // (The max in a word too: check_with moves arguments as pointers.)
            let max = rng.next() % if size > 16 { 6 } else { 10 };
            wr(base + 0x3C, max);
            vec![base + 0x40, max]
        },
        |cpu, base, args| {
            let (in_place, new) = choice.get();
            super::frees::answers(&[if in_place { base + 0x200 } else { 0 }, if new { base + 0x300 } else { 0 }, 0x5EE1]);
            let t = hook::call_fast(cpu, at, args[0], 0, &[args[1]]);
            *theirs.borrow_mut() = super::frees::take_imports()
                .into_iter()
                .map(|(f, a)| match f {
                    MEM_REALLOC => Mem::Realloc(a[0], a[1], a[2], a[3], a[4]),
                    MEM_ALLOC => Mem::Alloc(a[0], a[1], a[2], a[3]),
                    _ => Mem::Free(a[0], a[1], a[2], a[3]),
                })
                .map(|m| rel(m, base))
                .collect::<Vec<_>>();
            t
        },
        |base, args| {
            let (in_place, new) = choice.get();
            let mut ours = Vec::new();
            let max = rd(base + 0x3C);
            let eax = reallocate(args[0], max, size, file, |m| {
                ours.push(rel(m, base));
                match m {
                    Mem::Realloc(..) => if in_place { base + 0x200 } else { 0 },
                    Mem::Alloc(..) => if new { base + 0x300 } else { 0 },
                    Mem::Free(..) => 0x5EE1,
                }
            });
            if ours == *theirs.borrow() {
                eax
            } else {
                log::error!("Reallocate{size}: Storm asked by the original {:x?}, by ours {ours:x?}", theirs.borrow());
                0xBAD0_F4EE
            }
        },
    )
}

fn check_hash_find(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_hash(cpu, sites::HASH_FIND[0], false, 0x5EED_0008_2345_6789)
}

fn check_hash_find_key(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_hash(cpu, sites::HASH_FIND_KEY[0], true, 0x5EED_0009_2345_6789)
}

fn check_pow2_21(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2(cpu, sites::POW2_21[0], 0x15, 0x5EED_0003_2345_6789)
}

fn check_pow2_64(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2(cpu, sites::POW2_64[0], 0x40, 0x5EED_0004_2345_6789)
}

/// A family: one name, its sites, one check (run once a name: on the
/// first, the others the same code; each shadowed under WC3RUN_SHADOW).
fn family(name: &'static str, sites: &[u32], starts: &'static [u8], pop: u16, handler: fn(&mut Call) -> u64, check: fn(&mut dyn Cpu) -> Result<usize, String>) -> Vec<Replacement> {
    sites.iter().map(|&at| Replacement { name, at, starts, pop, handler, check: Some(check), eax: false }).collect()
}

pub fn all() -> Vec<Replacement> {
    let mut v = Vec::new();
    // TSList_UnlinkAll: its loop jumps back to +2, into the jump a switch
    // puts at its start: its original moved whole (`hook::trampoline`).
    // push esi; push edi; mov edx, [ecx+8]
    v.extend(family("TSList_UnlinkAll", sites::UNLINK_ALL, &[0x56, 0x57, 0x8B, 0x51, 0x08], 0, unlink_all_h, check_unlink_all));
    // push esi; push edi; mov eax, [ecx+8]
    v.extend(family("TSList_UnlinkAll0", sites::UNLINK_ALL_0, &[0x56, 0x57, 0x8B, 0x41, 0x08], 0, unlink_all_0_h, check_unlink_all_0));
    // push esi; push edi; mov edi, ecx; call (an UnlinkAll's copy)
    v.extend(family("TSList_Delete", sites::LIST_DELETE, &[0x56, 0x57, 0x8B, 0xF9, 0xE8], 4, list_delete_h, check_list_delete));
    // push ebp; push edi; mov edi, ecx; xor ebp, ebp
    v.extend(family("TSList_ArrayFree", sites::LISTS_FREE, &[0x55, 0x57, 0x8B, 0xF9, 0x33, 0xED], 0, lists_free_h, check_lists_free));
    // cmp dword [ecx+0x24], 0x1fff
    v.extend(family("TSHashTable_MonitorFullness", sites::HASH_MONITOR, &[0x81, 0x79, 0x24, 0xFF, 0x1F, 0x00, 0x00], 4, hash_monitor_h, check_hash_monitor));
    // push ebx; push ebp; push esi; push edi; mov edi, ecx; push 4
    v.extend(family("TSHashTable_InitBuckets", sites::HASH_INIT, &[0x53, 0x55, 0x56, 0x57, 0x8B, 0xF9, 0x6A, 0x04], 0, hash_init_h, check_hash_init));
    // push esi; mov esi, ecx; call (an UnlinkAll's copy: the sites checked)
    // push edi; mov edi, ecx; cmp dword [edi+0x24], -1
    v.extend(family("TSHashTable_PtrName", sites::HASH_FIND_NAME, &[0x57, 0x8B, 0xF9, 0x83, 0x7F, 0x24, 0xFF], 4, hash_find_name_h, check_hash_find_name));
    v.extend(family("TSHashTable_PtrNameCase", sites::HASH_FIND_NAME_CASE, &[0x57, 0x8B, 0xF9, 0x83, 0x7F, 0x24, 0xFF], 4, hash_find_name_case_h, check_hash_find_name_case));
    // push ecx; push ebx; push ebp; push esi; mov ebx, ecx
    v.extend(family("TSGrowableArray_ListsReallocate", sites::LISTS_REALLOCATE, &[0x51, 0x53, 0x55, 0x56, 0x8B, 0xD9], 4, lists_reallocate_h, check_lists_reallocate));
    // push ebx; push ebp; mov ebp, [esp+0xc]; push esi; push edi; mov edi, ecx; mov eax, [edi+4]
    v.extend(family("TSGrowableArray_ListsSetCount", sites::LISTS_SET_COUNT, &[0x53, 0x55, 0x8B, 0x6C, 0x24, 0x0C, 0x56, 0x57, 0x8B, 0xF9, 0x8B, 0x47, 0x04], 4, lists_set_count_h, check_lists_set_count));
    // sub esp, 0x14; push ebx; push ebp; push esi; lea eax, [esp+0x18]
    v.extend(family("TSHashTable_InternalResize", sites::HASH_RESIZE, &[0x83, 0xEC, 0x14, 0x53, 0x55, 0x56, 0x8D, 0x44, 0x24, 0x18], 4, hash_resize_h, check_hash_resize));
    // push esi; push edi; mov edi, ecx; lea eax, [edi+4]; mov dword [edi], vt
    v.extend(family("TSLink_DeletingDtor", sites::LINK_DTOR_FREE, &[0x56, 0x57, 0x8B, 0xF9, 0x8D, 0x47, 0x04, 0xC7, 0x07], 4, link_dtor_free_h, check_link_dtor_free));
    // push esi; mov esi, ecx; mov eax, [esi+8]; test eax, eax
    v.extend(family("TSFixedArray_SetMax4", sites::SET_MAX4, &[0x56, 0x8B, 0xF1, 0x8B, 0x46, 0x08, 0x85, 0xC0], 4, set_max4_h, check_set_max4));
    // push esi; mov esi, ecx; mov eax, [esi+8]; test eax, eax; push edi
    v.extend(family("TSFixedArray_Set4", sites::SET_COPY4, &[0x56, 0x8B, 0xF1, 0x8B, 0x46, 0x08, 0x85, 0xC0, 0x57], 8, set_copy4_h, check_set_copy4));
    // push esi; mov esi, ecx; xor eax, eax; mov [esi], eax
    v.extend(family("TSFixedArray_CopyCtor", sites::COPY_CTOR, &[0x56, 0x8B, 0xF1, 0x33, 0xC0, 0x89, 0x06], 4, copy_ctor_h, check_copy_ctor));
    // push esi; mov esi, ecx; xor eax, eax; push edi
    v.extend(family("TSGrowableArray_CopyCtor", sites::COPY_CTOR_C, &[0x56, 0x8B, 0xF1, 0x33, 0xC0, 0x57], 4, copy_ctor_c_h, check_copy_ctor_c));
    // push esi; mov esi, ecx; mov eax, [esi]; test eax, eax
    v.extend(family("Frees_Field0", sites::FREE_FIELD0, &[0x56, 0x8B, 0xF1, 0x8B, 0x06, 0x85, 0xC0], 0, free_field0_h, check_free_field0));
    // push ebx; push esi; push edi; mov edi, [esp+0x10]; test edi, edi
    v.extend(family("TRefCntPtr_AssignTyped", sites::REF_ASSIGN, &[0x53, 0x56, 0x57, 0x8B, 0x7C, 0x24, 0x10, 0x85, 0xFF], 4, ref_assign_h, check_ref_assign));
    // push -1; push handler; mov eax, fs:[0]
    v.extend(family("TRefCntPtr_CtorTyped", sites::REF_CTOR, &[0x6A, 0xFF, 0x68], 4, ref_ctor_h, check_ref_ctor));
    // push -1; push handler; mov eax, fs:[0]
    v.extend(family("Pool_New", sites::POOL_NEW, &[0x6A, 0xFF, 0x68], 4, pool_new_h, check_pool_new));
    // push ebx; push ebp; push edi; mov edi, ecx; xor ebx, ebx
    v.extend(family("TSHashTable_InternalClear", sites::HASH_CLEAR, &[0x53, 0x55, 0x57, 0x8B, 0xF9, 0x33, 0xDB], 4, hash_clear_h, check_hash_clear));
    // push esi; push 1; mov esi, ecx; call (an InternalClear)
    v.extend(family("TSHashTable_Destroy", sites::HASH_DESTROY, &[0x56, 0x6A, 0x01, 0x8B, 0xF1, 0xE8], 0, hash_destroy_h, check_hash_destroy));
    // push -1; push handler; mov eax, fs:[0]
    v.extend(family("TSHashTable_Dtor", sites::HASH_DTOR, &[0x6A, 0xFF, 0x68], 0, hash_dtor_h, check_hash_dtor));
    v.extend(family("Pool_NewVt", sites::POOL_NEW_VT, &[0x6A, 0xFF, 0x68], 4, pool_new_vt_h, check_pool_new_vt));
    // push ebx; push esi; mov esi, ecx; cmp dword [esi+0x24], -1
    v.extend(family("TSHashTable_Insert", sites::HASH_NEW, &[0x53, 0x56, 0x8B, 0xF1, 0x83, 0x7E, 0x24, 0xFF], 12, hash_new_h, check_hash_new));
    // push esi; push edi; mov edi, ecx; mov esi, [edi+4]; add esi, 1
    v.extend(family("TSGrowableArray_New4", sites::GROW_NEW4, &[0x56, 0x57, 0x8B, 0xF9, 0x8B, 0x77, 0x04], 0, grow_new_at::<4>, check_grow_new4));
    v.extend(family("TSGrowableArray_New8", sites::GROW_NEW8, &[0x56, 0x57, 0x8B, 0xF9, 0x8B, 0x77, 0x04], 0, grow_new_at::<8>, check_grow_new8));
    // push esi; mov esi, [esp+8]; push edi; mov edi, ecx
    v.extend(family("TSGrowableArray_SetCountPod", sites::SET_COUNT_POD, &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x57, 0x8B, 0xF9], 4, set_count_pod_h, check_set_count_pod));
    // push ebx; push ebp; mov ebp, [esp+0xc]; push esi; push edi; push 0x10
    let starts: &[u8] = &[0x53, 0x55, 0x8B, 0x6C, 0x24, 0x0C, 0x56, 0x57, 0x6A, 0x10];
    v.extend(family("TSGrowableArray_Reallocate4", sites::REALLOCATE4, starts, 4, reallocate_at::<0>, check_reallocate_at::<0>));
    v.extend(family("TSGrowableArray_Reallocate8", sites::REALLOCATE8, starts, 4, reallocate_at::<1>, check_reallocate_at::<1>));
    v.extend(family("TSGrowableArray_Reallocate12", sites::REALLOCATE12, starts, 4, reallocate_at::<2>, check_reallocate_at::<2>));
    v.extend(family("TSGrowableArray_Reallocate16", sites::REALLOCATE16, starts, 4, reallocate_at::<3>, check_reallocate_at::<3>));
    v.extend(family("TSGrowableArray_Reallocate20", sites::REALLOCATE20, starts, 4, reallocate_at::<4>, check_reallocate_at::<4>));
    v.extend(family("TSGrowableArray_Reallocate24", sites::REALLOCATE24, starts, 4, reallocate_at::<5>, check_reallocate_at::<5>));
    v.extend(family("TSList_Clear0", sites::CLEAR_0, &[0x56, 0x8B, 0xF1, 0xE8], 0, clear_0_h, check_clear_0));
    v.extend(family("TSList_Clear", sites::CLEAR, &[0x56, 0x8B, 0xF1, 0xE8], 0, clear_h, check_clear));
    // push esi; lea eax, [ecx+0xc]; push edi; mov edi, [eax]
    v.extend(family("TSLink_UnlinkTwo", sites::UNLINK_TWO, &[0x56, 0x8D, 0x41, 0x0C, 0x57, 0x8B, 0x38], 0, unlink_two_h, check_unlink_two));
    // mov eax, [esp+4]; cmp eax, 0x15
    v.extend(family("Pow2Capped21", sites::POW2_21, &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x15], 4, pow2_21_h, check_pow2_21));
    // mov eax, [esp+4]; cmp eax, 8
    v.extend(family("Pow2Capped32", sites::POW2_32, &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x20], 4, pow2_32_h, check_pow2_32));
    v.extend(family("Pow2Capped16", sites::POW2_16, &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x10], 4, pow2_16_h, check_pow2_16));
    v.extend(family("Pow2Capped12", sites::POW2_12, &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x0C], 4, pow2_12_h, check_pow2_12));
    v.extend(family("Pow2Capped8NoWrite", sites::POW2_8_NW, &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x08], 4, pow2_8_nw_h, check_pow2_8_nw));
    // The whole function (19 bytes): mov ecx, [ecx]; test; je; add dword
    // [ecx+4], -1; jne; mov eax, [ecx]; mov edx, [eax]; jmp edx; ret
    v.extend(family("TRefCnt_Release", sites::RELEASE, &[0x8B, 0x09, 0x85, 0xC9, 0x74, 0x0C, 0x83, 0x41, 0x04, 0xFF, 0x75, 0x06, 0x8B, 0x01, 0x8B, 0x10, 0xFF, 0xE2, 0xC3], 0, release_h, check_release));
    // push esi; mov esi, ecx; mov dword [esi], (the site's vtable)
    v.extend(family("TSHashTable_New", sites::HASH_TABLE_NEW_C, &[0x56, 0x8B, 0xF1, 0xC7, 0x06], 0, hash_table_new_c_h, check_hash_table_new_c));
    v.extend(family("TSHashTable_New10", sites::HASH_TABLE_NEW_10, &[0x56, 0x8B, 0xF1, 0xC7, 0x06], 0, hash_table_new_10_h, check_hash_table_new_10));
    // lea eax, [ecx+4]; push esi; mov dword [ecx], (the site's vtable)
    v.extend(family("LinkedObject_Delete", sites::LINK_DTOR, &[0x8D, 0x41, 0x04, 0x56, 0xC7, 0x01], 0, link_dtor_h, check_link_dtor));
    // mov eax, [esp+4]; cmp eax, 0x80 (imm32): one site
    v.extend(family("Pow2Capped128", &[0x6F4D_BED0], &[0x8B, 0x44, 0x24, 0x04, 0x3D, 0x80, 0x00, 0x00, 0x00], 4, pow2_128_h, check_pow2_128));
    v.extend(family("Pow2Capped10", sites::POW2_10, &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x0A], 4, pow2_10_h, check_pow2_10));
    v.extend(family("Pow2Capped64NoWrite", sites::POW2_64_NW, &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x40], 4, pow2_64_nw_h, check_pow2_64_nw));
    // push ebx; mov ebx, [esp+8]; test ebx, ebx; push esi; push edi; mov eax, ebx
    v.extend(family("TSList_LinkNode0", sites::LINK_NODE_0, &[0x53, 0x8B, 0x5C, 0x24, 0x08, 0x85, 0xDB, 0x56, 0x57, 0x8B, 0xC3], 0xC, link_node_0_h, check_link_node_0));
    // mov eax, [esp+4]; mov edx, [esp+0xc]; push edi
    v.extend(family("TSGrowableArray_Fill8", sites::FILL8, &[0x8B, 0x44, 0x24, 0x04, 0x8B, 0x54, 0x24, 0x0C, 0x57], 0xC, fill8_h, check_fill8));
    // mov eax, [esp+4]; mov edx, [esp+0xc]; push esi
    v.extend(family("TSGrowableArray_Fill4", sites::FILL4, &[0x8B, 0x44, 0x24, 0x04, 0x8B, 0x54, 0x24, 0x0C, 0x56], 0xC, fill4_h, check_fill4));
    // push ebx; mov ebx, [esp+8]; test ebx, ebx; push esi; push edi
    v.extend(family("TSList_LinkNode", sites::LINK_NODE, &[0x53, 0x8B, 0x5C, 0x24, 0x08, 0x85, 0xDB, 0x56, 0x57], 0xC, link_node_h, check_link_node));
    v.extend(family("Pow2Capped8", sites::POW2_8, &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x08], 4, pow2_8_h, check_pow2_8));
    // push esi; mov esi, [ecx]; test esi, esi
    v.extend(family("TSLink_Unlink", sites::UNLINK, &[0x56, 0x8B, 0x31, 0x85, 0xF6], 0, unlink_h, check_unlink));
    // push edi; mov edi, [esp+8]; cmp dword [edi+8], 0
    v.extend(family("TSLink_UnlinkTwoIf", sites::UNLINK_TWO_IF, &[0x57, 0x8B, 0x7C, 0x24, 0x08, 0x83, 0x7F, 0x08, 0x00], 4, unlink_two_if_h, check_unlink_two_if));
    // mov eax, [ecx+0x24]; cmp eax, -1; jne; xor eax, eax; ret 8; mov edx, [ecx+0x1c]; push esi
    v.extend(family("TSHashTable_Ptr", sites::HASH_FIND, &[0x8B, 0x41, 0x24, 0x83, 0xF8, 0xFF, 0x75, 0x05, 0x33, 0xC0, 0xC2, 0x08, 0x00, 0x8B, 0x51, 0x1C, 0x56], 8, hash_find_h, check_hash_find));
    // ... mov edx, [ecx+0x1c]; push ebx
    v.extend(family("TSHashTable_PtrKey", sites::HASH_FIND_KEY, &[0x8B, 0x41, 0x24, 0x83, 0xF8, 0xFF, 0x75, 0x05, 0x33, 0xC0, 0xC2, 0x08, 0x00, 0x8B, 0x51, 0x1C, 0x53], 8, hash_find_key_h, check_hash_find_key));
    // ... mov edx, [ecx+0x1c]; push ebx; push esi; mov esi, [esp+0xc]
    v.extend(family("TSHashTable_PtrKey4", sites::HASH_FIND_KEY4, &[0x8B, 0x41, 0x24, 0x83, 0xF8, 0xFF, 0x75, 0x05, 0x33, 0xC0, 0xC2, 0x08, 0x00, 0x8B, 0x51, 0x1C, 0x53, 0x56], 8, hash_find_key4_h, check_hash_find_key4));
    // mov eax, [esp+4]; cmp eax, 0x40
    v.extend(family("Pow2Capped64", sites::POW2_64, &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x40], 4, pow2_64_h, check_pow2_64));
    v
}
