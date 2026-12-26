//! Storm's SMem.cpp in Rust: Storm406 (#406), how many bytes its heaps
//! have given out, SMem496 (#496), its flags, and SMemFindNextHeap
//! (#482), its heaps one by one; and the heap itself: SMemAlloc (#401),
//! SMemFree (#403), SMemReAlloc (#405), SMem399 (its layout: "SMem's heap",
//! below).
//!
//! SMem keeps one word of it (0x1505535c): SMemAlloc adds a block's
//! size (0x15025de6, 0x15025e80), SMemFree takes it away (0x150242a8).

use crate::cpu::{Call, Cpu};
use crate::mem;

/// SMem's bytes given out.
const USED: u32 = 0x1505_535C;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

/// `Storm406(a*, b*, c*)` (0x150249e0): SMem's bytes given out into each
/// one given (none: not written), and returned.
fn used(c: &mut Call) -> u64 {
    used_into([c.arg(0), c.arg(1), c.arg(2)]) as u64
}

fn used_into(out: [u32; 3]) -> u32 {
    let v = rd(USED);
    for p in out {
        if p != 0 {
            wr(p, v);
        }
    }
    v
}

/// Storm406's: what's returned and what's written to each of three
/// words, given or not, with the word made up (put back after, with what
/// other threads' SMemAlloc and SMemFree did to it meanwhile).
fn check_used(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(USED_R.name).ok_or("no original")?;
    let real = std::cell::Cell::new(rd(USED));
    let last = std::cell::Cell::new(real.get());
    let set = |v: u32| {
        real.set(real.get().wrapping_add(rd(USED).wrapping_sub(last.get())));
        wr(USED, v);
        last.set(v);
    };
    let slots = crate::win::heap::alloc(12);
    let mut fl = super::softfloat::Floats(0x5EED_0406_0000_0001);
    let n = 1000;
    let run = |cpu: &mut dyn Cpu, ours: bool, v: u32, given: u32| -> (u32, [u32; 3]) {
        set(v);
        let mut args = [0u32; 3];
        for (i, a) in args.iter_mut().enumerate() {
            wr(slots + 4 * i as u32, 0xAAAA_0000 + i as u32);
            if given >> i & 1 != 0 {
                *a = slots + 4 * i as u32;
            }
        }
        let r = if ours {
            used_into(args)
        } else {
            cpu.call(original, &args)
        };
        (r, [rd(slots), rd(slots + 4), rd(slots + 8)])
    };
    let mut r = Ok(n);
    for t in 0..n {
        let v = if fl.bits() % 4 == 0 { fl.bits() % 0x1000 } else { fl.bits() };
        let given = fl.bits() % 8;
        let theirs = run(cpu, false, v, given);
        let ours = run(cpu, true, v, given);
        if theirs != ours {
            r = Err(format!("Storm406 case {t} ({v:#x}, given {given:03b}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    set(0);
    wr(USED, real.get());
    crate::win::heap::free(slots);
    r
}

pub const USED_R: super::Replacement = super::Replacement {
    eax: false,
    name: "Storm406",
    at: 0x1502_49E0,
    starts: &[0x8B, 0x4C, 0x24, 0x04, 0x85, 0xC9, 0xA1, 0x5C, 0x53, 0x05, 0x15],
    pop: 12,
    handler: used,
    check: Some(check_used),
};

/// SMem's flags (SMem496's): +0x1505577c, 0x15055778, 0x15055774, and
/// whether its errors are shown (0x15055360).
const FLAG_1: u32 = 0x1505_577C;
const FLAG_8: u32 = 0x1505_5778;
const FLAG_4: u32 = 0x1505_5774;
const SHOW_ERRORS: u32 = 0x1505_5360;

/// `SMem496(value, mask)` (#496, 0x150250d0): each of SMem's four flags
/// the mask's low byte names (1, 8, 4, 2) set to the value's bit.
fn set_flags(value: u32, mask: u32) {
    for (bit, at) in [(0, FLAG_1), (3, FLAG_8), (2, FLAG_4), (1, SHOW_ERRORS)] {
        if mask & 1 << bit != 0 {
            wr(at, value >> bit & 1);
        }
    }
}

/// EAX as Storm leaves it: the value, its bit 1 when the mask names it.
fn set_flags_r_at(value: u32, mask: u32) -> u32 {
    set_flags(value, mask);
    if mask & 2 != 0 { value >> 1 & 1 } else { value }
}

fn set_flags_r(c: &mut Call) -> u64 {
    set_flags_r_at(c.arg(0), c.arg(1)) as u64
}

/// SMem496's: values and masks made up (the mask's high bytes too), the
/// four flags from words made up: the flags and EAX the same (put back
/// after).
fn check_set_flags(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(SET_FLAGS.name).ok_or("no original")?;
    let flags = [FLAG_1, FLAG_8, FLAG_4, SHOW_ERRORS];
    let kept: Vec<u32> = flags.iter().map(|&f| rd(f)).collect();
    let mut fl = super::softfloat::Floats(0x5EED_0496_0000_0001);
    let n = 4000;
    let mut r = Ok(n);
    for t in 0..n {
        let start: Vec<u32> = flags.iter().map(|_| if fl.bits() % 2 == 0 { fl.bits() % 2 } else { fl.bits() }).collect();
        let value = if fl.bits() % 2 == 0 { fl.bits() % 0x20 } else { fl.bits() };
        let mask = if fl.bits() % 2 == 0 { fl.bits() % 0x20 } else { fl.bits() };
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Vec<u32> {
            for (&f, &v) in flags.iter().zip(&start) {
                wr(f, v);
            }
            let eax = if ours { set_flags_r_at(value, mask) } else { cpu.call(original, &[value, mask]) };
            flags.iter().map(|&f| rd(f)).chain([eax]).collect()
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            r = Err(format!("SMem496 case {t} ({value:#x}, {mask:#x}) from {start:x?}: Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    for (&f, &v) in flags.iter().zip(&kept) {
        wr(f, v);
    }
    r
}

pub const SET_FLAGS: super::Replacement = super::Replacement {
    eax: false,
    name: "SMem496",
    at: 0x1502_50D0,
    starts: &[0x8A, 0x4C, 0x24, 0x08, 0xF6, 0xC1, 0x01, 0x8B, 0x44, 0x24, 0x04],
    pop: 8,
    handler: set_flags_r,
    check: Some(check_set_flags),
};

/// Whether SMem is set up; its heaps' 256 lists (a word each: the first
/// heap { +0 next, +4 its id, +0x10 in use, +0x14, +0x18, +0x2c, +0x30,
/// +0x34 its counts, +0x68 a word, +0x6c its name }) and their locks
/// (0x18 bytes each).
const READY: u32 = 0x1505_536C;
const HEAPS: u32 = 0x1505_5370;
const HEAP_LOCKS: u32 = 0x1505_5780;
const ENTER: u32 = 0x1504_10F8;
const LEAVE: u32 = 0x1504_10E8;
const MEMSET: u32 = 0x1504_1204;
/// SErrDisplayError, SStrCopy (ours, by their addresses), and
/// "SMemFindNextHeap()".
const DISPLAY_ERROR: u32 = 0x1501_5E40;
const STR_COPY: u32 = 0x1503_3CE0;
const FIND_NEXT_NAME: u32 = 0x1504_3B58;

fn import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) -> u32 {
    let f = rd(slot);
    cpu.call(f, args)
}

/// The heap after the one with id `prev` (0x15023dd0): from list `prev`'s
/// low byte (0: the first) on, each under its lock, the first heap in use
/// whose id isn't `prev` met after one with `prev` (from the start, as if
/// met); found, its list's lock held (`*held` its list), else none held
/// (-1).
fn next_heap(cpu: &mut dyn Cpu, prev: u32, held: &mut u32) -> u32 {
    let mut last = 0u32;
    for list in (prev & 0xFF)..0x100 {
        let lock = HEAP_LOCKS + 0x18 * list;
        import(cpu, ENTER, &[lock]);
        *held = list;
        let mut h = rd(HEAPS + 4 * list);
        while h != 0 {
            if rd(h + 0x10) != 0 {
                if last == prev && rd(h + 4) != prev {
                    return h;
                }
                last = rd(h + 4);
            }
            h = rd(h);
        }
        import(cpu, LEAVE, &[lock]);
        *held = u32::MAX;
    }
    0
}

/// `SMemFindNextHeap(prev, id*, info*)` (#482, 0x150245e0): SMem not set
/// up, Storm's error 0x8510007d (shown when its errors are) and 0; no id*
/// or info's size (its first word) not 0x128, error 0x57 and 0; else the
/// info past its size zeroed (memset), the next heap after `prev`: none,
/// *id 0 and 0; else *id and info +4 its id, +0x10c its +0x68, +0x11c
/// 0x7fffffff, +8 its name (SStrCopy, 0x104), and over it and the heaps
/// after it in its list with that id: +0x114 its +0x2c and +0x34, +0x118
/// +0x30 and +0x34, +0x120 +0x14, +0x124 +0x18; its list's lock let go;
/// 1. A null info: read (a fault), as Storm reads its size first.
fn find_next(cpu: &mut dyn Cpu, prev: u32, id: u32, info: u32) -> u32 {
    if rd(READY) == 0 {
        super::sfile::set_error(cpu, 0x8510_007D);
        if rd(SHOW_ERRORS) != 0 {
            cpu.call(DISPLAY_ERROR, &[0x8510_007D, FIND_NEXT_NAME, u32::MAX, 0, 1, 1]);
        }
        return 0;
    }
    if info == 0 {
        return super::fault_read(cpu, 0);
    }
    if id == 0 || rd(info) != 0x128 {
        super::sfile::set_error(cpu, 0x57);
        return 0;
    }
    import(cpu, MEMSET, &[info + 4, 0, 0x124]);
    let mut held = u32::MAX;
    let mut h = next_heap(cpu, prev, &mut held);
    if h == 0 {
        wr(id, 0);
        return 0;
    }
    wr(id, rd(h + 4));
    wr(info + 4, rd(h + 4));
    wr(info + 0x10C, rd(h + 0x68));
    wr(info + 0x11C, 0x7FFF_FFFF);
    cpu.call(STR_COPY, &[info + 8, h + 0x6C, 0x104]);
    while h != 0 {
        if rd(h + 4) == rd(id) {
            let add = |at: u32, v: u32| wr(at, rd(at).wrapping_add(v));
            add(info + 0x114, rd(h + 0x2C).wrapping_add(rd(h + 0x34)));
            add(info + 0x118, rd(h + 0x30).wrapping_add(rd(h + 0x34)));
            add(info + 0x120, rd(h + 0x14));
            add(info + 0x124, rd(h + 0x18));
        }
        h = rd(h);
    }
    if held != u32::MAX {
        import(cpu, LEAVE, &[HEAP_LOCKS + 0x18 * held]);
    }
    1
}

fn find_next_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2)];
    find_next(c.cpu, a[0], a[1], a[2]) as u64
}

thread_local! {
    static NOTED: std::cell::RefCell<Vec<[u32; 3]>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// SMemFindNextHeap's on the game's heaps as they are (1000 cases), then
/// on made-up lists (3000, each its own: 0-4 heaps in a few lists, in use
/// or not, ids shared, their low byte the list's or not, names up to
/// 0x110; every list's lock held meanwhile, the lists put back after):
/// the ids met walking from 0 (Storm's; some: the guard), ids made up
/// (each list's, past one, any), no id*, sizes off, the info's words made
/// up before; a few with SMem not set up, its errors shown or not
/// (SErrDisplayError a stand-in noting them). EnterCriticalSection and
/// LeaveCriticalSection noted (this thread's) and passed on: what's
/// returned, *id, the info, Storm's error, the locks taken and let go.
/// Other threads' heaps change meanwhile: a case differing is run again,
/// up to 4 times.
fn check_find_next(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use std::sync::Arc;
    let original = super::original_of(FIND_NEXT.name).ok_or("no original")?;
    let note = |v: [u32; 3]| NOTED.with(|n| n.borrow_mut().push(v));
    let mut slots = Vec::new();
    for (k, slot) in [ENTER, LEAVE].into_iter().enumerate() {
        let real = rd(slot);
        let t = cpu
            .thunk(4, Arc::new(move |c: &mut Call| {
                note([k as u32, c.arg(0), 0]);
                c.cpu.call(real, &[c.arg(0)]) as u64
            }))
            .map_err(|e| e.to_string())?;
        slots.push((slot, real));
        wr(slot, t);
    }
    let display = cpu
        .thunk(24, Arc::new(move |c: &mut Call| {
            note([2, c.arg(0), c.arg(1) ^ c.arg(2).rotate_left(8) ^ c.arg(3).rotate_left(16) ^ c.arg(4) << 24 ^ c.arg(5) << 28]);
            0
        }))
        .map_err(|e| e.to_string())?;
    let mut jump = [0xE9u8, 0, 0, 0, 0];
    jump[1..].copy_from_slice(&display.wrapping_sub(DISPLAY_ERROR + 5).to_le_bytes());
    let kept_display: Vec<u8> = unsafe { mem::slice(DISPLAY_ERROR, 5) }.to_vec();
    unsafe { mem::write(DISPLAY_ERROR, &jump) };
    let page = crate::win::heap::alloc(0x200);
    let (id, info) = (page, page + 0x10);
    // The ids met walking from 0 (Storm's).
    let mut ids = Vec::new();
    let mut prev = 0;
    while ids.len() < 10_000 {
        wr(info, 0x128);
        if cpu.call(original, &[prev, id, info]) == 0 {
            break;
        }
        prev = rd(id);
        ids.push(prev);
    }
    let mut fl = super::softfloat::Floats(0x5EED_0482_0000_0001);
    let (n_real, n_made) = (1000, 3000);
    let n = n_real + n_made;
    let mut r = Ok(n);
    if ids.is_empty() {
        r = Err("SMemFindNextHeap: Storm's found no heap".to_string());
    }
    let kept = (rd(READY), rd(SHOW_ERRORS));
    // The made-up heaps' cases: every list's lock held meanwhile (other
    // threads' SMem waits; ours enter again), the lists put back after.
    let made = crate::win::heap::alloc(0x8000);
    let kept_lists: Vec<u8> = unsafe { mem::slice(HEAPS, 0x400) }.to_vec();
    let real_heaps = ids.len();
    let mut ids = ids;
    let mut locked = false;
    for t in 0..if r.is_ok() { n } else { 0 } {
        if t == n_real {
            for list in 0..0x100 {
                cpu.call(slots[0].1, &[HEAP_LOCKS + 0x18 * list]);
            }
            locked = true;
        }
        if t >= n_real {
            // Lists of 0-4 heaps (in use or not) in a few lists, ids from a
            // few (their low byte the list's or not), names of up to 0x110.
            unsafe { mem::write(HEAPS, &[0; 0x400]) };
            unsafe { mem::write(made, &vec![0u8; 0x8000]) };
            let lists = [0u32, 1, 2, 5, 0x7F, 0xFF];
            let mut at = made;
            for &list in &lists {
                if fl.bits() % 3 == 0 {
                    continue;
                }
                let mut next = 0;
                for _ in 0..fl.bits() % 5 {
                    let h = at;
                    at += 0x200;
                    wr(h, next);
                    let idk = match fl.bits() % 4 {
                        0 => 0,
                        1 => list,
                        2 => 0x100 | list,
                        _ => (fl.bits() % 3) << 8 | (fl.bits() % 0x100),
                    };
                    wr(h + 4, idk);
                    wr(h + 0x10, (fl.bits() % 4 != 0) as u32);
                    for o in [0x14, 0x18, 0x2C, 0x30, 0x34, 0x68] {
                        wr(h + o, fl.bits());
                    }
                    let len = [0, 5, 0x103, 0x104, 0x110][fl.bits() as usize % 5];
                    let name: Vec<u8> = (0..len).map(|_| 0x21 + (fl.bits() % 0x5E) as u8).chain([0]).collect();
                    unsafe { mem::write(h + 0x6C, &name) };
                    next = h;
                }
                wr(HEAPS + 4 * list, next);
            }
            ids.clear();
            let mut prev = 0;
            while ids.len() < 100 {
                wr(info, 0x128);
                if cpu.call(original, &[prev, id, info]) == 0 {
                    break;
                }
                prev = rd(id);
                ids.push(prev);
            }
            NOTED.with(|x| x.borrow_mut().clear());
            if ids.is_empty() {
                ids.push(0);
            }
        }
        let unready = t % 100 == 0;
        let prev = match fl.bits() % 6 {
            0 | 1 => ids[fl.bits() as usize % ids.len()],
            2 => 0,
            3 => fl.bits() % 0x100,
            4 => ids[fl.bits() as usize % ids.len()].wrapping_add([1, u32::MAX][fl.bits() as usize % 2]),
            _ => fl.bits(),
        };
        let given = fl.bits() % 20 != 0;
        let size = if fl.bits() % 20 == 0 { [0, 0x124, 0x12C, 0x127][fl.bits() as usize % 4] } else { 0x128 };
        let words: Vec<u8> = (0..0x130).map(|_| fl.bits() as u8).collect();
        let show = fl.bits() % 2;
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Option<(u32, Vec<u8>, u32, Vec<[u32; 3]>)> {
            unsafe { mem::write(info, &words) };
            wr(info, size);
            wr(id, 0xAAAA);
            wr(super::sfile::ERROR, 0xDEAD);
            if unready {
                wr(SHOW_ERRORS, show);
                wr(READY, 0);
            }
            let idp = if given { id } else { 0 };
            let v = if ours { Some(find_next(cpu, prev, idp, info)) } else { Some(cpu.call(original, &[prev, idp, info])) };
            if unready {
                wr(READY, kept.0);
                wr(SHOW_ERRORS, kept.1);
            }
            let noted = NOTED.with(|x| std::mem::take(&mut *x.borrow_mut()));
            Some((v?, unsafe { mem::slice(page, 0x140) }.to_vec(), rd(super::sfile::ERROR), noted))
        };
        let mut same = false;
        let mut last = (None, None);
        for _ in 0..4 {
            let theirs = run(cpu, false);
            let ours = run(cpu, true);
            same = theirs == ours;
            last = (theirs, ours);
            if same {
                break;
            }
        }
        if !same {
            let (th, ou) = last;
            let at = th.as_ref().zip(ou.as_ref()).and_then(|(a, b)| a.1.iter().zip(&b.1).position(|(x, y)| x != y));
            r = Err(format!(
                "SMemFindNextHeap case {t} ({prev:#x}, given {given}, size {size:#x}, unready {unready}, show {show}): Storm's {:x?}, ours {:x?}; the page differs at {at:x?}",
                th.map(|v| (v.0, v.2, v.3.len())),
                ou.map(|v| (v.0, v.2, v.3.len()))
            ));
            break;
        }
    }
    unsafe { mem::write(HEAPS, &kept_lists) };
    if locked {
        for list in (0..0x100).rev() {
            cpu.call(slots[1].1, &[HEAP_LOCKS + 0x18 * list]);
        }
    }
    log::info!("SMemFindNextHeap: the game's {real_heaps} heaps and made-up ones");
    crate::win::heap::free(made);
    unsafe { mem::write(DISPLAY_ERROR, &kept_display) };
    for (slot, real) in slots {
        wr(slot, real);
    }
    crate::win::heap::free(page);
    r
}

pub const FIND_NEXT: super::Replacement = super::Replacement {
    eax: false,
    name: "SMemFindNextHeap",
    at: 0x1502_45E0,
    starts: &[0x83, 0x3D, 0x6C, 0x53, 0x05, 0x15, 0x00, 0x75, 0x2F],
    pop: 12,
    handler: find_next_r,
    check: Some(check_find_next),
};

/// SMem399's walk's names ("SMemDumpHeaps"'s and its leak check's, as
/// Storm's error shows them).
const WALK_NAME: u32 = 0x1504_3C80;
const LEAK_CHECK_NAME: u32 = 0x1504_3B2C;

/// SMem not set up: Storm's error 0x8510007d (shown when its errors are).
fn unready(cpu: &mut dyn Cpu, name: u32) -> bool {
    if rd(READY) != 0 {
        return false;
    }
    super::sfile::set_error(cpu, 0x8510_007D);
    if rd(SHOW_ERRORS) != 0 {
        cpu.call(DISPLAY_ERROR, &[0x8510_007D, name, u32::MAX, 0, 1, 1]);
    }
    true
}

/// SMem's callers one by one (0x150257b0): `kind` 1: 0; no callback:
/// error 0x57 and 0; `kind` 0: for each id (a file and line's heaps,
/// `next_heap`'s order) `found(ctx, record)` (stdcall) with no lock held:
/// +0 its heaps, +4 allocations (their +0x38), +8 frees (+0x3c), +0xc
/// reallocations (+0x40), +0x10 blocks (+0x14), +0x14 their bytes
/// (+0x18), +0x18 committed and big blocks' bytes (+0x2c, +0x34), +0x1c
/// reserved and big (+0x30, +0x34), +0x20 the line, +0x24 the name (0x100
/// with its NUL): the sums over the id's heaps in its list from the first
/// on, the line and name its first's; 1 (another `kind` too).
fn walk_callers(cpu: &mut dyn Cpu, kind: u32, found: u32, ctx: u32) -> u32 {
    if unready(cpu, WALK_NAME) {
        return 0;
    }
    if found == 0 {
        super::sfile::set_error(cpu, 0x57);
        return 0;
    }
    if kind != 0 {
        return (kind != 1) as u32;
    }
    let rec = crate::win::heap::alloc(0x124);
    let mut prev = 0;
    loop {
        let mut held = u32::MAX;
        let mut h = next_heap(cpu, prev, &mut held);
        if h == 0 {
            break;
        }
        prev = rd(h + 4);
        let mut sums = [0u32; 8];
        wr(rec + 0x20, rd(h + 0x68));
        cpu.call(STR_COPY, &[rec + 0x24, h + 0x6C, 0x100]);
        while h != 0 {
            if rd(h + 4) == prev {
                let big = rd(h + 0x34);
                let of = [1, rd(h + 0x38), rd(h + 0x3C), rd(h + 0x40), rd(h + 0x14), rd(h + 0x18), rd(h + 0x2C).wrapping_add(big), rd(h + 0x30).wrapping_add(big)];
                for (sum, v) in sums.iter_mut().zip(of) {
                    *sum = sum.wrapping_add(v);
                }
            }
            h = rd(h);
        }
        for (i, v) in (0..).zip(sums) {
            wr(rec + 4 * i, v);
        }
        if held != u32::MAX {
            import(cpu, LEAVE, &[HEAP_LOCKS + 0x18 * held]);
        }
        cpu.call(found, &[ctx, rec]);
    }
    crate::win::heap::free(rec);
    1
}

/// A number with commas by threes into `out` of `size` (0x15034a50; no
/// more than 0x20 used): divided by ten signed, so a negative one's
/// digits are '0' less each ("+" for 5); one that doesn't fit: `size` - 1
/// '*'s (a size of 0: 2^32 - 1 of them, a fault, as Storm's); 0 written
/// whatever the size. Storm's copy takes a byte too many, the last
/// remainder's top one: 0xFF after a negative number, else a NUL (after 0
/// what its stack had there; ours a NUL).
fn with_commas(cpu: &mut dyn Cpu, mut v: i64, out: u32, size: u32) {
    let size = size.min(0x20);
    let negative = v < 0;
    let mut digits = Vec::new();
    let mut run = 0;
    if v == 0 {
        digits.push(b'0');
    }
    while v != 0 {
        if digits.len() as i64 >= size as i64 - 1 {
            import(cpu, MEMSET, &[out, b'*' as u32, size.wrapping_sub(1)]);
            wb(out.wrapping_add(size).wrapping_sub(1), 0);
            return;
        }
        digits.push(b'0'.wrapping_add((v % 10) as u8));
        v /= 10;
        run += 1;
        if run == 3 && v != 0 {
            digits.push(b',');
            run = 0;
        }
    }
    digits.reverse();
    digits.extend([if negative { 0xFF } else { 0 }, 0]);
    unsafe { mem::write(out, &digits) };
}

/// `SMem399(what, ...)` (0x15035970, cdecl): 1 `*a` = 0 and 1; 2 the
/// callers one by one (`walk_callers`: `a`, `b`, `c`); 3 the 64-bit
/// number `a`, `b` with commas into `c` of `d` bytes, 1; 4 SMem's leak
/// check, empty in 1.26a: 1 (SMem not set up, its error and 0); another,
/// 0.
fn storm_399(c: &mut Call) -> u64 {
    let [what, a, b, x, y] = [c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4)];
    match what {
        1 => {
            if a == 0 {
                return super::fault_read(c.cpu, 0) as u64;
            }
            wr(a, 0);
            1
        }
        2 => walk_callers(c.cpu, a, b, x) as u64,
        3 => {
            with_commas(c.cpu, (a as u64 | (b as u64) << 32) as i64, x, y);
            1
        }
        4 => !unready(c.cpu, LEAK_CHECK_NAME) as u64,
        _ => 0,
    }
}

/// SMem399's, Storm's and ours: every `what` around the four; numbers of
/// every length, both signs, sizes 1 to 0x28; the callers with no
/// callback, kinds 0 to 2, SMem not set up, its errors shown or not; the
/// game's heaps as they are (their lists' locks held, so no other
/// thread's changes them), then made-up ones (500 cases: ids of their
/// list, an id's heaps side by side): what's returned, Storm's error,
/// the callback's every record, the buffer.
fn check_399(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use std::sync::Arc;
    thread_local! {
        static SEEN: std::cell::RefCell<Vec<(u32, Vec<u8>)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let original = super::original_of(STORM_399.name).ok_or("no original")?;
    let e = |e: std::io::Error| e.to_string();
    let ours_at = cpu.thunk(0, Arc::new(storm_399)).map_err(e)?;
    let found = cpu
        .thunk(8, Arc::new(|c: &mut Call| {
            let rec = c.arg(1);
            let mut v = unsafe { mem::slice(rec, 0x24) }.to_vec();
            v.extend(crate::win::msvcr80::bytes(rec + 0x24));
            SEEN.with(|s| s.borrow_mut().push((c.arg(0), v)));
            0
        }))
        .map_err(e)?;
    let display = cpu
        .thunk(24, Arc::new(|c: &mut Call| {
            let v = (0..6).flat_map(|i| c.arg(i).to_le_bytes()).collect();
            SEEN.with(|s| s.borrow_mut().push((u32::MAX, v)));
            0
        }))
        .map_err(e)?;
    let mut jump = [0xE9u8, 0, 0, 0, 0];
    jump[1..].copy_from_slice(&display.wrapping_sub(DISPLAY_ERROR + 5).to_le_bytes());
    let kept_display: Vec<u8> = unsafe { mem::slice(DISPLAY_ERROR, 5) }.to_vec();
    unsafe { mem::write(DISPLAY_ERROR, &jump) };
    let page = crate::win::heap::alloc(0x40);
    let made = crate::win::heap::alloc(0x8000);
    for list in 0..0x100 {
        import(cpu, ENTER, &[HEAP_LOCKS + 0x18 * list]);
    }
    let kept_lists: Vec<u8> = unsafe { mem::slice(HEAPS, 0x400) }.to_vec();
    let kept = (rd(READY), rd(SHOW_ERRORS));
    let mut fl = super::softfloat::Floats(0x5EED_0399_0000_0001);
    let n = 6000;
    let mut r = Ok(n);
    let mut walked = 0;
    for t in 0..n {
        let mut ready = true;
        let args: [u32; 5] = if t < 3 {
            [2, 0, found, 0x1234_5678 + t as u32, 0]
        } else if t < 5000 {
            let v = (fl.bits() as u64 | (fl.bits() as u64) << 32) as i64 >> (fl.bits() % 64);
            let v = [v, v, v, v % 1_000_000, [0, 999, 1000, -1, i64::MIN, i64::MAX][fl.bits() as usize % 6]][fl.bits() as usize % 5];
            [3, v as u32, (v >> 32) as u32, page, 1 + fl.bits() % 0x28]
        } else if t < 5500 {
            ready = fl.bits() % 4 != 0;
            match fl.bits() % 4 {
                0 => [1, page, 0, 0, 0],
                1 => [2, 1 + fl.bits() % 2, found, 0, 0],
                2 => [2, fl.bits() % 3, 0, 0, 0],
                _ => [[0, 4, 5, u32::MAX][fl.bits() as usize % 4], 0, 0, 0, 0],
            }
        } else {
            unsafe { mem::write(HEAPS, &[0; 0x400]) };
            unsafe { mem::write(made, &vec![0u8; 0x8000]) };
            let mut at = made;
            for list in [0u32, 1, 2, 5, 0x7F, 0xFF] {
                let (mut next, mut key) = (0, list | 0x5000);
                for _ in 0..fl.bits() % 7 {
                    let h = at;
                    at += 0x200;
                    if fl.bits() % 2 == 0 {
                        key += 0x100;
                    }
                    wr(h, next);
                    wr(h + 4, key);
                    wr(h + 0x10, (fl.bits() % 4 != 0) as u32);
                    for o in [0x14, 0x18, 0x2C, 0x30, 0x34, 0x38, 0x3C, 0x40, 0x68] {
                        wr(h + o, fl.bits());
                    }
                    let len = [0, 5, 0xFF, 0x100, 0x110][fl.bits() as usize % 5];
                    let name: Vec<u8> = (0..len).map(|_| 0x21 + (fl.bits() % 0x5E) as u8).chain([0]).collect();
                    unsafe { mem::write(h + 0x6C, &name) };
                    next = h;
                }
                wr(HEAPS + 4 * list, next);
            }
            [2, 0, found, t as u32, 0]
        };
        let show = fl.bits() % 2;
        let run = |cpu: &mut dyn Cpu, f: u32| {
            unsafe { mem::write(page, &[0xAA; 0x40]) };
            wr(super::sfile::ERROR, 0xDEAD);
            if !ready {
                wr(SHOW_ERRORS, show);
                wr(READY, 0);
            }
            let v = cpu.call(f, &args);
            wr(READY, kept.0);
            wr(SHOW_ERRORS, kept.1);
            let seen = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
            // (After a 0 what Storm's stack had.)
            if args[..3] == [3, 0, 0] {
                unsafe { mem::write(page + 1, &[0, 0]) };
            }
            (v, rd(super::sfile::ERROR), unsafe { mem::slice(page, 0x40) }.to_vec(), seen)
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        walked += theirs.3.len();
        if theirs != ours {
            let at = theirs.3.iter().zip(&ours.3).position(|(a, b)| a != b);
            r = Err(format!(
                "SMem399 case {t} ({args:x?}, ready {ready}, show {show}): Storm's {:x?} {} records, ours {:x?} {}; the first other {at:?}: {:x?}",
                (theirs.0, theirs.1, &theirs.2),
                theirs.3.len(),
                (ours.0, ours.1, &ours.2),
                ours.3.len(),
                at.map(|i| (&theirs.3[i], &ours.3[i]))
            ));
            break;
        }
    }
    unsafe { mem::write(HEAPS, &kept_lists) };
    for list in (0..0x100).rev() {
        import(cpu, LEAVE, &[HEAP_LOCKS + 0x18 * list]);
    }
    log::info!("SMem399: {walked} records and errors compared");
    unsafe { mem::write(DISPLAY_ERROR, &kept_display) };
    crate::win::heap::free(made);
    crate::win::heap::free(page);
    r
}

pub const STORM_399: super::Replacement = super::Replacement {
    eax: false,
    name: "SMem399",
    at: 0x1503_5970,
    starts: &[0x8B, 0x4C, 0x24, 0x04, 0x83, 0xC1, 0xFF, 0x33, 0xC0],
    pop: 0,
    handler: storm_399,
    check: Some(check_399),
};

// SMem's heap: SMemAlloc, SMemFree, SMemReAlloc and what they call, laid
// out as Storm's (its heaps' records and blocks read by Storm's other code
// and by the game through SMemFindNextHeap).
//
// A heap (VirtualAlloc'd, reserved whole, committed as it grows; its
// address a multiple of 0x10000): +0 the next in its list, +4 its key,
// +8 its list, +0xc its mark (its address's high word, then "mo"), +0x10
// the one blocks are carved from (a full one's next takes over), +0x14
// blocks, +0x18 their bytes, +0x1c the first block, +0x20 the top (the
// rest unused), +0x24 free blocks beside free ones, +0x28 the step it's
// committed by, +0x2c committed, +0x30 reserved, +0x34 big blocks' bytes,
// +0x38 allocations, +0x3c frees, +0x40 reallocations, +0x44 nine free
// lists (by size / 32, the last for the rest), +0x68 the line, +0x6c the
// name.
//
// A block: +0 its size (a word, its header and padding in), +2 its
// padding, +3 flags (1 a mark after it, 2 free, 4 big, 8 a big one's
// header, 0x10 the one before it free, 0x40/0x80 the caller's), +4 its
// heap's mark; the caller's bytes at +8 (a free one: +4 the next in its
// list). A big block's bytes are VirtualAlloc'd apart, after a header of
// 0x10 (+0 their size, +4 the small block, +8 their 64 KiB pages, +0xb
// flags 0xc, +0xc the mark): the small one keeps them at +8.

/// SMem's words: "fatal" (before an error that ends the process), its
/// heaps emptied (a list's mark each, the last one), the page's size,
/// another threshold (0x15055770: no reallocation in place), and the
/// last key's cache (whether on, the file, the line, its first word, the
/// key).
const FATAL: u32 = 0x1505_5358;
const EMPTIED: u32 = 0x1505_6F80;
const LAST_EMPTIED: u32 = 0x1505_5368;
const PAGE: u32 = 0x1505_5364;
const NOT_IN_PLACE: u32 = 0x1505_5770;
const CACHE_ON: u32 = 0x1504_97F4;
const CACHE_FILE: u32 = 0x1505_738C;
const CACHE_LINE: u32 = 0x1505_7388;
const CACHE_FIRST: u32 = 0x1505_7384;
const CACHE_KEY: u32 = 0x1505_7380;
/// How many allocations and frees (0x1502f010, 0x1502f020).
const ALLOCS: u32 = 0x1505_76F8;
const FREES: u32 = 0x1505_76F4;
/// SErrSetLastError, SStrHash, SStrLen (ours, by their addresses).
const SET_LAST_ERROR: u32 = 0x1501_5720;
const STR_HASH: u32 = 0x1503_4440;
const STR_LEN: u32 = 0x1503_3E50;
const VIRTUAL_ALLOC: u32 = 0x1504_10CC;
const VIRTUAL_FREE: u32 = 0x1504_10C8;
const GET_SYSTEM_INFO: u32 = 0x1504_11EC;
const EXIT_PROCESS: u32 = 0x1504_1198;
/// The texts its errors name: SMemAlloc's, SMemFree's, SMemReAlloc's,
/// an allocation that failed.
const ALLOC_NAME: u32 = 0x1504_3CB8;
const FREE_NAME: u32 = 0x1504_3B80;
const REALLOC_NAME: u32 = 0x1504_3CD8;
const NO_ROOM_NAME: u32 = 0x1504_3CA8;
/// A block's mark after it and a heap's after its address.
const TAIL: u16 = 0x12B1;
const MO: u32 = 0x6F6D;

fn rb(at: u32) -> u8 {
    unsafe { mem::slice(at, 1)[0] }
}

fn wb(at: u32, v: u8) {
    unsafe { mem::write(at, &[v]) }
}

fn rw(at: u32) -> u32 {
    let b = unsafe { mem::slice(at, 2) };
    u16::from_le_bytes([b[0], b[1]]) as u32
}

fn ww(at: u32, v: u32) {
    unsafe { mem::write(at, &(v as u16).to_le_bytes()) }
}

fn fill(at: u32, v: u8, n: u32) {
    if n != 0 {
        unsafe { mem::write(at, &vec![v; n as usize]) };
    }
}

fn lock_of(list: u32) -> u32 {
    HEAP_LOCKS.wrapping_add(list.wrapping_mul(0x18))
}

/// An error that ends the process (SErrDisplayError, then ExitProcess(1)).
fn fatal(cpu: &mut dyn Cpu, fatal: u32, args: [u32; 3]) -> ! {
    wr(FATAL, fatal);
    cpu.call(DISPLAY_ERROR, &[args[0], args[1], args[2], 0, 0, 1]);
    import(cpu, EXIT_PROCESS, &[1]);
    unreachable!("ExitProcess came back")
}

/// Storm's error set, shown when its errors are (0x15023e60).
fn report(cpu: &mut dyn Cpu, code: u32, file: u32, line: u32) {
    cpu.call(SET_LAST_ERROR, &[code]);
    if rd(SHOW_ERRORS) != 0 {
        cpu.call(DISPLAY_ERROR, &[code, file, line, 0, 1, 1]);
    }
}

/// The heap's key of a caller (0x15023d20): SStrHash(file, 1, line) (no
/// file: the line), its high bit off, 0 made 1; the last one's kept (and
/// given while the file, the line and the file's first word are the
/// same; a file the same with another first word stops that for good).
fn key_of(cpu: &mut dyn Cpu, file: u32, line: u32) -> u32 {
    let first = if file != 0 { rd(file) } else { 0 };
    if rd(CACHE_ON) != 0 && file == rd(CACHE_FILE) && line == rd(CACHE_LINE) {
        if first == rd(CACHE_FIRST) {
            return rd(CACHE_KEY);
        }
        wr(CACHE_ON, 0);
    }
    let mut k = if file != 0 { cpu.call(STR_HASH, &[file, 1, line]) } else { line } & 0x7FFF_FFFF;
    if k == 0 {
        k = 1;
    }
    wr(CACHE_FIRST, first);
    wr(CACHE_FILE, file);
    wr(CACHE_LINE, line);
    wr(CACHE_KEY, k);
    k
}

/// A heap made (0x15023eb0): the key's low byte not its list, error 0x57
/// and none; else `reserve` bytes reserved and `commit` committed (either
/// failing: the end), its record (the name after it, rounded to 8) and
/// it put in its list: before the first heap with its key, else first.
fn heap_create(cpu: &mut dyn Cpu, name: u32, line: u32, key: u32, list: u32, step: u32, commit: u32, reserve: u32) -> u32 {
    if key & 0xFF != list {
        cpu.call(SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    let h = import(cpu, VIRTUAL_ALLOC, &[0, reserve, 0x2000, 1]);
    if h == 0 || import(cpu, VIRTUAL_ALLOC, &[h, commit, 0x1000, 4]) == 0 {
        fatal(cpu, 1, [8, name, line]);
    }
    let n = if name != 0 { cpu.call(STR_LEN, &[name]) } else { 0 }.wrapping_add(1);
    let mut size = n.wrapping_add(0x6F);
    if size & 7 != 0 {
        size = size.wrapping_add(8 - (size & 7));
    }
    let first = size.wrapping_add(h);
    wr(h + 0x1C, first);
    wr(h + 0x20, first);
    wr(h + 0x28, step);
    wr(h + 4, key);
    wr(h + 0x2C, commit);
    wr(h + 8, list);
    wr(h + 0x10, 1);
    wr(h + 0x24, 0);
    wr(h + 0x30, reserve);
    wr(h + 0x68, line);
    for k in 0..9 {
        wr(h + 0x44 + 4 * k, 0);
    }
    if name != 0 {
        let s = unsafe { mem::slice(name, n) }.to_vec();
        unsafe { mem::write(h + 0x6C, &s) };
    } else {
        wb(h + 0x6C, 0);
    }
    wr(h + 0xC, h >> 16 | MO << 16);
    let slot = HEAPS.wrapping_add(4 * list);
    let head = rd(slot);
    if head != 0 && rd(head + 4) != key {
        let mut at = head;
        while rd(at) != 0 && rd(rd(at) + 4) != key {
            at = rd(at);
        }
        let next = rd(at);
        if next != 0 {
            wr(h, next);
            wr(at, h);
            return h;
        }
    }
    wr(h, head);
    wr(slot, h);
    h
}

/// A block's sizes for `size` bytes (0x15024040): big (all are with flag
/// 4, else past 0xfe7b: the block keeps a word, its bytes apart), a mark
/// after it (flag 1, not big): its whole size (a header of 8, the bytes,
/// the mark's 2, to a multiple of 8) and its padding.
fn sizes(size: u32) -> (u32, u32, bool, bool) {
    let big = rd(FLAG_4) != 0 || size > 0xFE7B;
    let sig = rd(FLAG_1) != 0 && !big;
    let bare = (if sig { 2u32 } else { 0 }).wrapping_add(if big { 4 } else { size }).wrapping_add(8);
    let total = (bare.wrapping_neg() & 7).wrapping_add(bare);
    (total, total.wrapping_sub(bare), big, sig)
}

fn class(size: u32) -> u32 {
    (size >> 5).min(8)
}

/// A free block put first in its list.
fn push_free(heap: u32, block: u32) {
    let slot = heap + 0x44 + 4 * class(rw(block));
    wr(block + 4, rd(slot));
    wr(slot, block);
}

/// The free lists made again (0x15025120): the blocks from the first to
/// the top, each free one joined to the free one before it when right
/// after it (to 0xffff), each put last in its list; none beside free ones.
fn coalesce(heap: u32) {
    let mut tails: [u32; 9] = std::array::from_fn(|k| heap + 0x44 + 4 * k as u32);
    let mut b = rd(heap + 0x1C);
    if b != rd(heap + 0x20) {
        let mut last = 0u32;
        loop {
            if rb(b + 3) & 2 != 0 {
                wr(b + 4, 0);
                let mut joined = false;
                if last != 0 {
                    let s = rw(last);
                    if b == last.wrapping_add(s) && rw(b) + s <= 0xFFFF {
                        ww(last, rw(b) + s);
                        joined = true;
                    } else {
                        let k = class(s) as usize;
                        wr(tails[k], last);
                        tails[k] = last + 4;
                    }
                }
                if !joined {
                    last = b;
                }
            }
            b = b.wrapping_add(rw(b));
            if b == rd(heap + 0x20) {
                break;
            }
        }
        if last != 0 {
            let k = class(rw(last)) as usize;
            wr(tails[k], last);
            tails[k] = last + 4;
        }
    }
    for t in tails {
        wr(t, 0);
    }
    wr(heap + 0x24, 0);
}

/// A block cut to `total` (0x150242c0): the rest given back to the top
/// when it's last, else a free block of its own when 0x10 or more, else
/// kept as padding (the next block's "before it free" off).
fn split(heap: u32, block: u32, total: &mut u32, pad: &mut u32) {
    let size = rw(block);
    let next = block.wrapping_add(size);
    let rest = size.wrapping_sub(*total);
    if next == rd(heap + 0x20) {
        wr(heap + 0x20, block.wrapping_add(*total));
        return;
    }
    if rest >= 0x10 {
        let b = block.wrapping_add(*total);
        ww(b, rest);
        wb(b + 2, 0);
        wb(b + 3, 2);
        push_free(heap, b);
        return;
    }
    wb(next + 3, rb(next + 3) & !0x10);
    *total = total.wrapping_add(rest);
    *pad = pad.wrapping_add(rest);
}

/// More committed for `need` bytes from the heap's start (0x15024210): by
/// its step, the reserved at most.
fn grow(cpu: &mut dyn Cpu, heap: u32, need: u32) -> bool {
    let done = rd(heap + 0x2C);
    let step = rd(heap + 0x28);
    let mut more = need.wrapping_sub(done);
    let off = step.wrapping_sub(1) & more;
    if off != 0 {
        more = more.wrapping_add(step.wrapping_sub(off));
    }
    if done.wrapping_add(more) > rd(heap + 0x30) {
        more = rd(heap + 0x30).wrapping_sub(done);
    }
    if import(cpu, VIRTUAL_ALLOC, &[done.wrapping_add(heap), more, 0x1000, 4]) == 0 {
        return false;
    }
    wr(heap + 0x2C, done.wrapping_add(more));
    true
}

/// The page's size (0x150240b0): GetSystemInfo's, up to a power of two.
fn set_page(cpu: &mut dyn Cpu) {
    let info = crate::win::heap::alloc(0x24);
    import(cpu, GET_SYSTEM_INFO, &[info]);
    let size = rd(info + 4);
    crate::win::heap::free(info);
    let mut p = 1u32;
    wr(PAGE, p);
    if size > 1 {
        while p < size {
            p = p.wrapping_add(p);
        }
        wr(PAGE, p);
    }
}

/// The caller's bytes in a block (its size less header, padding, mark; a
/// big one's from its own header).
fn bytes_of(block: u32, big_bytes: u32) -> u32 {
    let f = rb(block + 3);
    if f & 4 != 0 {
        return rd(big_bytes.wrapping_sub(0x10));
    }
    rw(block).wrapping_sub(rb(block + 2) as u32 + 8 + if f & 1 != 0 { 2 } else { 0 })
}

/// A block freed (0x150240e0): a big one's bytes released; given back to
/// the top when last, else first in its list (the next's "before it
/// free" on; one beside free ones counted); the heap emptied: all of it
/// free again, and (a key's of the game's: high bit off) marked for its
/// release.
fn free_block(cpu: &mut dyn Cpu, heap: u32, block: u32) {
    let f = rb(block + 3);
    let bytes = if f & 4 != 0 {
        let p = rd(block + 8);
        if p != 0 {
            let n = rd(p - 0x10);
            wr(heap + 0x34, rd(heap + 0x34).wrapping_sub(n));
            let page = rd(PAGE);
            import(cpu, VIRTUAL_FREE, &[!page.wrapping_sub(1) & p.wrapping_sub(0x10), 0, 0x8000]);
            n
        } else {
            0
        }
    } else {
        bytes_of(block, 0)
    };
    wr(heap + 0x14, rd(heap + 0x14).wrapping_sub(1));
    wr(heap + 0x18, rd(heap + 0x18).wrapping_sub(bytes));
    wb(block + 3, rb(block + 3) & 0x10 | 2);
    let next = block.wrapping_add(rw(block));
    wb(block + 2, 0);
    if rd(heap + 0x20) == next {
        wr(block + 4, 0);
        wr(heap + 0x20, block);
    } else {
        wb(next + 3, rb(next + 3) | 0x10);
        push_free(heap, block);
        if rb(block + 3) & 0x10 != 0 || rb(next + 3) & 2 != 0 {
            wr(heap + 0x24, rd(heap + 0x24).wrapping_add(1));
        }
    }
    if rd(heap + 0x14) == 0 {
        wr(heap + 0x20, rd(heap + 0x1C));
        for k in 0..9 {
            wr(heap + 0x44 + 4 * k, 0);
        }
        wr(heap + 0x24, 0);
        if rd(heap + 4) < 0x8000_0000 {
            wr(EMPTIED.wrapping_add(4 * rd(heap + 8)), 1);
            wr(LAST_EMPTIED, heap);
        }
    }
}

/// A block of `p` let go (0x15024260): its bytes filled with 0xdd (flag
/// 8, not big), SMem's bytes less its size, a free counted, it freed.
fn release(cpu: &mut dyn Cpu, heap: u32, block: u32, p: u32) {
    let big = rb(block + 3) & 4 != 0;
    let bytes = bytes_of(block, p);
    if rd(FLAG_8) != 0 && !big {
        fill(p, 0xDD, bytes);
    }
    wr(USED, rd(USED).wrapping_sub(rw(block)));
    wr(heap + 0x3C, rd(heap + 0x3C).wrapping_add(1));
    free_block(cpu, heap, block);
    wr(FREES, rd(FREES).wrapping_add(1));
}

/// A block for `size` bytes carved from the heap (0x15025a00): the
/// lists rebuilt when 4 or more blocks are beside free ones and its own
/// list is empty; the best fit from its list or the first nonempty one
/// after (the walk ends at one within 0x10, then 0x14 ...), cut to
/// size; none, from the top (past its reserved: a heap of twice it made
/// to carry on; more committed as needed). Big: its bytes VirtualAlloc'd
/// (a page's multiple, the end at the page's end with flag 1 or 4,
/// reserved apart with 4). `fl` the caller's flags 0x40, 0x80.
fn carve(cpu: &mut dyn Cpu, mut heap: u32, size: u32, fl: u32) -> u32 {
    let (mut total, mut pad, big, sig) = sizes(size);
    let c = class(total);
    if rd(heap + 0x24) >= 4 && rd(heap + 0x44 + 4 * c) == 0 {
        coalesce(heap);
    }
    let mut at = heap + 0x44 + 4 * c;
    if rd(at) == 0 {
        let mut k = c + 1;
        while k < 9 {
            at = at.wrapping_add(4);
            k += 1;
            if rd(at) != 0 {
                break;
            }
        }
    }
    let mut best = 0x7FFF_FFFFu32;
    let mut link = 0u32;
    let mut near = 0x10u32;
    let mut b = rd(at);
    while b != 0 {
        let d = rw(b).wrapping_sub(total);
        if d < best {
            best = d;
            link = at;
            if d < near {
                break;
            }
            near = near.wrapping_add(4);
        }
        at = b + 4;
        b = rd(at);
    }
    let block;
    let before_free;
    if link != 0 {
        block = rd(link);
        wr(link, rd(block + 4));
        before_free = rb(block + 3) >> 4 & 1 != 0;
        let next = block.wrapping_add(rw(block));
        if rd(heap + 0x24) != 0 && (before_free || (next != rd(heap + 0x20) && rb(next + 3) & 2 != 0)) {
            wr(heap + 0x24, rd(heap + 0x24).wrapping_sub(1));
        }
        split(heap, block, &mut total, &mut pad);
    } else {
        let mut need = rd(heap + 0x20).wrapping_sub(heap).wrapping_add(total);
        let reserved = rd(heap + 0x30);
        if need > reserved {
            let more = if reserved < 0x1000_0000 { reserved.wrapping_add(reserved) } else { reserved };
            let h = heap_create(cpu, heap + 0x6C, rd(heap + 0x68), rd(heap + 4), rd(heap + 8), more >> 3, more >> 3, more);
            if h == 0 {
                return 0;
            }
            wr(heap + 0x10, 0);
            heap = h;
            need = rd(h + 0x20).wrapping_sub(h).wrapping_add(total);
        }
        if need > rd(heap + 0x2C) && !grow(cpu, heap, need) {
            return 0;
        }
        block = rd(heap + 0x20);
        wr(heap + 0x20, block.wrapping_add(total));
        before_free = false;
    }
    wr(heap + 0x14, rd(heap + 0x14).wrapping_add(1));
    wr(heap + 0x18, rd(heap + 0x18).wrapping_add(size));
    let flags = if before_free { 0x10 } else { 0 } | if big { 4 } else { 0 } | sig as u32 | (fl & 0xFF);
    ww(block, total);
    wb(block + 2, pad as u8);
    wb(block + 3, flags as u8);
    wr(block + 4, rd(heap + 0xC));
    if flags & 1 != 0 {
        ww(block.wrapping_sub(pad).wrapping_add(total).wrapping_sub(2), TAIL as u32);
    }
    if !big {
        return block + 8;
    }
    wr(block + 8, 0);
    if rd(PAGE) == 0 {
        set_page(cpu);
    }
    let page = rd(PAGE);
    let n = size.wrapping_add(0x10);
    let mut base = 0u32;
    let mut skip = 0u32;
    if rd(FLAG_1) != 0 || rd(FLAG_4) != 0 {
        let mask = page.wrapping_sub(1);
        skip = page.wrapping_sub(mask & n);
        if rd(FLAG_4) != 0 {
            skip &= mask;
            base = import(cpu, VIRTUAL_ALLOC, &[0, skip.wrapping_add(n).wrapping_add(4), 0x2000, 1]);
        } else {
            skip &= rd(PAGE).wrapping_sub(4);
        }
    }
    let at = import(cpu, VIRTUAL_ALLOC, &[base, skip.wrapping_add(n), 0x1000, 4]);
    if at == 0 {
        free_block(cpu, heap, block);
        return 0;
    }
    let h = at.wrapping_add(skip);
    wr(h + 4, block);
    wr(h, size);
    ww(h + 8, size.wrapping_add(0xFFFF) >> 16);
    wb(h + 0xA, 0);
    wb(h + 0xB, 0xC);
    wr(h + 0xC, rd(heap + 0xC));
    wr(block + 8, h + 0x10);
    wr(heap + 0x34, rd(heap + 0x34).wrapping_add(size));
    h + 0x10
}

/// A block of the heap's (0x15025cc0): past 0x7fffffff bytes or none to
/// be had, the end (its list's lock let go first); zeroed (flag 8) or
/// filled with 0xee (SMem's flag 8); counted, SMem's bytes more.
fn block_alloc(cpu: &mut dyn Cpu, heap: u32, held: &mut u32, flags: u32, size: u32) -> u32 {
    let leave = |cpu: &mut dyn Cpu, held: &mut u32| {
        if *held != u32::MAX {
            import(cpu, LEAVE, &[lock_of(*held)]);
            *held = u32::MAX;
        }
    };
    if size > 0x7FFF_FFFF {
        leave(cpu, held);
        fatal(cpu, 1, [8, heap + 0x6C, rd(heap + 0x68)]);
    }
    let p = if heap != 0 {
        let fl = if flags & 0x400_0000 != 0 { 0x40 } else { 0 } | if flags & 0x800_0000 != 0 { 0x80 } else { 0 };
        carve(cpu, heap, size, fl)
    } else {
        0
    };
    if p == 0 {
        leave(cpu, held);
        if rb(heap + 0x6C) != 0 {
            fatal(cpu, 1, [8, heap + 0x6C, rd(heap + 0x68)]);
        }
        fatal(cpu, 1, [8, NO_ROOM_NAME, u32::MAX]);
    }
    if flags & 8 != 0 {
        fill(p, 0, size);
    } else if rd(FLAG_8) != 0 {
        fill(p, 0xEE, size);
    }
    wr(ALLOCS, rd(ALLOCS).wrapping_add(1));
    wr(heap + 0x38, rd(heap + 0x38).wrapping_add(1));
    wr(USED, rd(USED).wrapping_add(size));
    p
}

/// Emptied heaps released (0x15025320): each marked list's (under its
/// lock, the mark off) emptied heaps of the game's keys.
fn release_emptied(cpu: &mut dyn Cpu) {
    wr(LAST_EMPTIED, 0);
    for list in 0..0x100u32 {
        if rd(EMPTIED + 4 * list) == 0 {
            continue;
        }
        import(cpu, ENTER, &[lock_of(list)]);
        wr(EMPTIED + 4 * list, 0);
        let mut slot = HEAPS + 4 * list;
        while rd(slot) != 0 {
            let h = rd(slot);
            if rd(h + 0x14) == 0 && rd(h + 4) < 0x8000_0000 {
                wr(slot, rd(h));
                import(cpu, VIRTUAL_FREE, &[h, 0, 0x8000]);
            } else {
                slot = h;
            }
        }
        import(cpu, LEAVE, &[lock_of(list)]);
    }
}

/// `SMemAlloc(size, file, line, flags)` (#401, 0x15025f30): SMem not set
/// up, the end; else under its list's lock a block of the caller's heap
/// (by its key: made when none); after, emptied heaps released when the
/// last emptied isn't this one.
pub fn alloc(cpu: &mut dyn Cpu, size: u32, file: u32, line: u32, flags: u32) -> u32 {
    if rd(READY) == 0 {
        fatal(cpu, 0, [0x8510_007D, ALLOC_NAME, u32::MAX]);
    }
    let key = key_of(cpu, file, line);
    let list = key & 0xFF;
    import(cpu, ENTER, &[lock_of(list)]);
    let mut h = rd(HEAPS + 4 * list);
    while h != 0 && rd(h + 4) != key {
        h = rd(h);
    }
    if h == 0 {
        h = heap_create(cpu, file, line, key, list, 0x1000, 0x1000, 0x1_0000);
    }
    let mut held = list;
    let p = block_alloc(cpu, h, &mut held, flags, size);
    if held != u32::MAX {
        import(cpu, LEAVE, &[lock_of(held)]);
    }
    let last = rd(LAST_EMPTIED);
    if last != 0 && last != h {
        release_emptied(cpu);
    }
    p
}

fn alloc_r(c: &mut Call) -> u64 {
    let (size, file, line, flags) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3));
    alloc(c.cpu, size, file, line, flags) as u64
}

/// The block of a caller's pointer checked as SMemFree and SMemReAlloc
/// do: no "mo" before it, error 0x8510007c (shown when errors are) and
/// none; freed already, error 0x8510007a and none; its mark after it
/// gone, error 0x8510007b (it carries on). Its small block (a big one's)
/// and its heap.
fn block_of(cpu: &mut dyn Cpu, p: u32, file: u32, line: u32) -> Option<(u32, u32)> {
    if rw(p.wrapping_sub(2)) != MO {
        report(cpu, 0x8510_007C, file, line);
        return None;
    }
    let mut block = p.wrapping_sub(8);
    let f = rb(block + 3);
    if f & 2 != 0 {
        report(cpu, 0x8510_007A, file, line);
        return None;
    }
    if f & 1 != 0 && rw(block.wrapping_add(rw(block)).wrapping_sub(rb(block + 2) as u32).wrapping_sub(2)) != TAIL as u32 {
        report(cpu, 0x8510_007B, file, line);
    }
    if rb(block + 3) & 8 != 0 {
        block = rd(block.wrapping_sub(4));
    }
    Some((block, rw(block + 4) << 16))
}

/// `SMemFree(p, file, line, flags)` (#403, 0x15024880): SMem not set up,
/// error 0x8510007d (shown so) and 0; no pointer, 0x85100081 and 0; its
/// block checked (block_of: none, 0); under its heap's list's lock it let
/// go; 1.
pub fn free(cpu: &mut dyn Cpu, p: u32, file: u32, line: u32) -> u32 {
    if rd(READY) == 0 {
        cpu.call(SET_LAST_ERROR, &[0x8510_007D]);
        if rd(SHOW_ERRORS) != 0 {
            cpu.call(DISPLAY_ERROR, &[0x8510_007D, FREE_NAME, u32::MAX, 0, 1, 1]);
        }
        return 0;
    }
    if p == 0 {
        report(cpu, 0x8510_0081, file, line);
        return 0;
    }
    let Some((block, heap)) = block_of(cpu, p, file, line) else { return 0 };
    let list = rd(heap + 8);
    import(cpu, ENTER, &[lock_of(list)]);
    release(cpu, heap, block, p);
    if list != u32::MAX {
        import(cpu, LEAVE, &[lock_of(list)]);
    }
    1
}

fn free_r(c: &mut Call) -> u64 {
    let (p, file, line) = (c.arg(0), c.arg(1), c.arg(2));
    free(c.cpu, p, file, line) as u64
}

/// A block grown in place (0x150253b0): not past 0xffff, not big; within
/// its size (the rest as padding), else the free blocks after it (or the
/// top, committing more) taken, the rest cut off, the lists rebuilt.
fn grow_in_place(cpu: &mut dyn Cpu, heap: u32, block: u32, old: u32, new: u32) -> bool {
    let (mut total, mut pad, big, sig) = sizes(new);
    if total > 0xFFFF || big {
        return false;
    }
    let size = rw(block);
    if total <= size {
        pad = pad.wrapping_add(size - total);
        total = size;
    } else {
        let need = total - size;
        let end = total.wrapping_add(block);
        let mut got = 0u32;
        let mut b = block.wrapping_add(size);
        while b != rd(heap + 0x20) {
            if rb(b + 3) & 2 == 0 {
                return false;
            }
            got = got.wrapping_add(rw(b));
            b = b.wrapping_add(rw(b));
            if got >= need {
                break;
            }
        }
        let whole = size.wrapping_add(got.max(need));
        if whole > 0xFFFF {
            return false;
        }
        if got < need {
            let at = end.wrapping_sub(heap);
            if at > rd(heap + 0x2C) && (at > rd(heap + 0x30) || !grow(cpu, heap, at)) {
                return false;
            }
            wr(heap + 0x20, end);
        }
        ww(block, whole);
        split(heap, block, &mut total, &mut pad);
        ww(block, total);
        if end != rd(heap + 0x20) {
            wb(end + 3, rb(end + 3) & !0x10);
            if rb(end + 3) & 2 != 0 && rd(heap + 0x24) != 0 {
                wr(heap + 0x24, rd(heap + 0x24) - 1);
            }
        }
        coalesce(heap);
    }
    let f = sig as u8 | rb(block + 3) & !1;
    ww(block, total);
    wb(block + 2, pad as u8);
    wb(block + 3, f);
    wr(block + 4, rd(heap + 0xC));
    if f & 1 != 0 {
        ww(block.wrapping_add(total.wrapping_sub(pad)).wrapping_sub(2), TAIL as u32);
    }
    wr(heap + 0x18, rd(heap + 0x18).wrapping_add(new.wrapping_sub(old)));
    true
}

/// A block shrunk in place (0x15025530): cut to its new size.
fn shrink(heap: u32, block: u32, old: u32, new: u32) {
    let (mut total, mut pad, _, sig) = sizes(new);
    let f = sig as u8 | rb(block + 3) & !1;
    split(heap, block, &mut total, &mut pad);
    ww(block, total);
    wb(block + 2, pad as u8);
    wb(block + 3, f);
    wr(block + 4, rd(heap + 0xC));
    if f & 1 != 0 {
        ww(total.wrapping_sub(pad).wrapping_add(block).wrapping_sub(2), TAIL as u32);
    }
    wr(heap + 0x18, rd(heap + 0x18).wrapping_add(new.wrapping_sub(old)));
}

/// A block of `p` made `new` bytes (0x15025e00): in place when it can
/// (not big, not SMem's 0x15055770: shrunk, or grown; the same size
/// isn't), counted; else none with flag 0x10, else a new block of the
/// heap's (the bytes copied, the old let go). Grown: the new bytes zeroed
/// (flag 8) or filled with 0xee (SMem's flag 8).
fn realloc_in(cpu: &mut dyn Cpu, held: &mut u32, heap: u32, p: u32, block: u32, flags: u32, new: u32) -> u32 {
    let big = rb(block + 3) & 4 != 0;
    let old = bytes_of(block, p);
    let mut q = 0u32;
    if rd(NOT_IN_PLACE) == 0 && !big {
        if new < old {
            shrink(heap, block, old, new);
            q = p;
        } else if new > old && grow_in_place(cpu, heap, block, old, new) {
            q = p;
        }
    }
    wr(heap + 0x40, rd(heap + 0x40).wrapping_add(1));
    if q != 0 {
        wr(USED, rd(USED).wrapping_add(new.wrapping_sub(old)));
        wr(heap + 0x38, rd(heap + 0x38).wrapping_add(1));
    } else {
        if flags & 0x10 != 0 {
            return 0;
        }
        q = block_alloc(cpu, heap, held, 0, new);
        if q != 0 && old != 0 && new != 0 {
            let v = unsafe { mem::slice(p, old.min(new)) }.to_vec();
            unsafe { mem::write(q, &v) };
        }
        release(cpu, heap, block, p);
        if q == 0 {
            return 0;
        }
    }
    if new > old {
        if flags & 8 != 0 {
            fill(q.wrapping_add(old), 0, new - old);
        } else if rd(FLAG_8) != 0 {
            fill(q.wrapping_add(old), 0xEE, new - old);
        }
    }
    q
}

/// `SMemReAlloc(p, size, file, line, flags)` (#405, 0x15026230): SMem not
/// set up, the end; no pointer or its block not right (block_of), a new
/// block (SMemAlloc); else under its heap's list's lock realloc_in.
pub fn realloc(cpu: &mut dyn Cpu, p: u32, size: u32, file: u32, line: u32, flags: u32) -> u32 {
    if rd(READY) == 0 {
        fatal(cpu, 0, [0x8510_007D, REALLOC_NAME, u32::MAX]);
    }
    let found = if p != 0 { block_of(cpu, p, file, line) } else { None };
    let Some((block, heap)) = found else { return alloc(cpu, size, file, line, flags) };
    let mut held = rd(heap + 8);
    import(cpu, ENTER, &[lock_of(held)]);
    let q = realloc_in(cpu, &mut held, heap, p, block, flags, size);
    if held != u32::MAX {
        import(cpu, LEAVE, &[lock_of(held)]);
    }
    q
}

fn realloc_r(c: &mut Call) -> u64 {
    let (p, size, file, line, flags) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4));
    realloc(c.cpu, p, size, file, line, flags) as u64
}

/// A check's step: alloc (size, key, flags), free (which, key), realloc
/// (which: past the live ones none, size, key, flags), free the last
/// freed again, free inside a block (which), free none.
#[derive(Clone, Copy, Debug)]
enum Step {
    Alloc(u32, usize, u32),
    Free(u32, usize),
    Realloc(u32, u32, usize, u32),
    Again,
    Inside(u32),
    Zero,
}

/// The region VirtualAlloc's stand-in gives out (the checking thread's
/// calls; others' go to Windows'), from its start again each run.
struct Pool {
    end: u32,
    next: u32,
    thread: Option<std::thread::ThreadId>,
}

thread_local! {
    /// What the stand-ins saw: (0 VirtualAlloc, 1 VirtualFree, 2
    /// SErrDisplayError) and their arguments (addresses from the region's
    /// start).
    static HEAP_SEEN: std::cell::RefCell<Vec<[u32; 4]>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// SMemAlloc's, SMemFree's and SMemReAlloc's: Storm's three and ours on
/// the same steps (500 cases of 20-120): blocks of 0 to 0x2000 bytes (a
/// third of the cases 0x100 to 0x280, 40 of them, then as many frees as
/// allocations: the last list long, of many sizes, the best fit's walk
/// going on),
/// around the big ones' 0xfe7b, big ones to 0x30000, by three callers
/// (two in one list: a heap filled has its next put before the first of
/// its key), flags 8, 0x10, 0x4000000, 0x8000000; frees in any order,
/// a block freed twice (right after, not big: later its place may be
/// another's, and a big one's bytes are gone; freeing either breaks the
/// heap, Storm's as ours), inside a
/// block, none; reallocations smaller,
/// the same, larger (in place over free blocks and the top, or moved),
/// of none; SMem's flags 1, 4, 8 and no-in-place set or not, its errors
/// shown or not; at the end every block freed (the heaps emptied, then
/// released by a caller of another). VirtualAlloc and VirtualFree
/// stand-ins (a region given out the same each run), SErrDisplayError's
/// noting the calls; the callers' lists' locks held meanwhile, their
/// heads, the emptied marks, the key's cache and SMem's counts put back
/// after each run. Each step's result, Storm's error and the calls; at
/// the end the region, the lists' heads, the marks, the cache and the
/// counts' changes. A case differing (other threads' SMem meanwhile) is
/// run again, up to 4 times.
fn check_heap(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use std::sync::{Arc, Mutex};
    let originals = [ALLOC_R.name, FREE_R.name, REALLOC_R.name].map(super::original_of);
    let [Some(o_alloc), Some(o_free), Some(o_realloc)] = originals else { return Err("no original".into()) };
    const SIZE: u32 = 0x200_0000;
    let raw = mem::map(0, SIZE + 0x1_0000, false).map_err(|e| e.to_string())?;
    let base = (raw + 0xFFFF) & !0xFFFF;
    let pool = Arc::new(Mutex::new(Pool { end: base + SIZE, next: base, thread: None }));
    let note = |v: [u32; 4]| HEAP_SEEN.with(|s| s.borrow_mut().push(v));
    let rel = move |a: u32| if a >= base && a < base + SIZE { a - base } else { a };
    let (real_va, real_vf) = (rd(VIRTUAL_ALLOC), rd(VIRTUAL_FREE));
    let p1 = pool.clone();
    let va = cpu
        .thunk(16, Arc::new(move |c: &mut Call| {
            let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
            let mut p = p1.lock().unwrap();
            if p.thread != Some(std::thread::current().id()) {
                drop(p);
                return c.cpu.call(real_va, &a) as u64;
            }
            note([0, rel(a[0]), a[1], a[2] << 8 | a[3]]);
            if a[0] != 0 {
                return a[0] as u64;
            }
            let n = a[1].wrapping_add(0xFFFF) & !0xFFFF;
            if n == 0 || p.next.wrapping_add(n) > p.end || p.next.wrapping_add(n) < p.next {
                return 0;
            }
            let at = p.next;
            p.next += n;
            at as u64
        }))
        .map_err(|e| e.to_string())?;
    let p2 = pool.clone();
    let vf = cpu
        .thunk(12, Arc::new(move |c: &mut Call| {
            let a = [c.arg(0), c.arg(1), c.arg(2)];
            if p2.lock().unwrap().thread != Some(std::thread::current().id()) {
                return c.cpu.call(real_vf, &a) as u64;
            }
            note([1, rel(a[0]), a[1], a[2]]);
            1
        }))
        .map_err(|e| e.to_string())?;
    let display = cpu
        .thunk(24, Arc::new(move |c: &mut Call| {
            note([2, c.arg(0), rel(c.arg(1)) ^ c.arg(3).rotate_left(16) ^ c.arg(4) << 24 ^ c.arg(5) << 28, c.arg(2)]);
            0
        }))
        .map_err(|e| e.to_string())?;
    let mut jump = [0xE9u8, 0, 0, 0, 0];
    jump[1..].copy_from_slice(&display.wrapping_sub(DISPLAY_ERROR + 5).to_le_bytes());
    let kept_display: Vec<u8> = unsafe { mem::slice(DISPLAY_ERROR, 5) }.to_vec();
    if rd(PAGE) == 0 {
        set_page(cpu);
    }
    // The callers: two files and no file (the key the line), the second's
    // line found to share the first's list.
    let names = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    unsafe {
        mem::write(names, b"..\\Test\\SMemCheck.cpp\0");
        mem::write(names + 0x40, b"..\\Test\\SMemOther.cpp\0");
    }
    let key = |cpu: &mut dyn Cpu, f: u32, l: u32| (if f != 0 { cpu.call(STR_HASH, &[f, 1, l]) } else { l } & 0x7FFF_FFFF).max(1);
    let k0 = key(cpu, names, 0x101);
    let line1 = (1..5000).find(|&l| key(cpu, names + 0x40, l) & 0xFF == k0 & 0xFF && key(cpu, names + 0x40, l) != k0).unwrap_or(7);
    let callers = [(names, 0x101u32), (names + 0x40, line1), (0, 0x5A_0333)];
    let mut lists: Vec<u32> = callers.iter().map(|&(f, l)| key(cpu, f, l) & 0xFF).collect();
    lists.sort();
    lists.dedup();
    let words = [FLAG_1, FLAG_8, FLAG_4, NOT_IN_PLACE, SHOW_ERRORS];
    let kept_words: Vec<u32> = words.iter().map(|&w| rd(w)).collect();
    pool.lock().unwrap().thread = Some(std::thread::current().id());
    wr(VIRTUAL_ALLOC, va);
    wr(VIRTUAL_FREE, vf);
    unsafe { mem::write(DISPLAY_ERROR, &jump) };
    let mut fl = super::softfloat::Floats(0x5EED_0401_0000_0001);
    let n = 500;
    let mut done = 0;
    let mut r = Ok(());
    let mut high = 0u32;
    'cases: for case in 0..n {
        let set: Vec<u32> = (0..5).map(|k| (fl.bits() % [3, 3, 6, 4, 2][k] == 0) as u32).collect();
        let few = set[2] != 0;
        // A narrow band at times: 40 blocks, then as many frees as
        // allocations (the last list long).
        let narrow = fl.bits() % 3 == 0;
        let count = if few { 20 + fl.bits() % 20 } else if narrow { 80 + fl.bits() % 80 } else { 20 + fl.bits() % 100 };
        let mut steps = Vec::new();
        let mut live = 0u32;
        for _ in 0..count {
            let k = (fl.bits() % 3) as usize;
            let flags = [0, 0, 0, 8, 0x400_0000, 0x800_0000, 0xC00_0008, 0x10][fl.bits() as usize % 8];
            let size = match fl.bits() % 20 {
                _ if narrow => 0x100 + fl.bits() % 0x180,
                0 => 0,
                1..=6 => fl.bits() % 33,
                7..=12 => fl.bits() % 300,
                13..=16 => fl.bits() % 0x2000,
                17 | 18 => 0xFE60 + fl.bits() % 0x40,
                _ => 0x1_0000 + fl.bits() % 0x2_0000,
            };
            let step = match fl.bits() % 20 {
                _ if live == 0 || (narrow && steps.len() < 40) => Step::Alloc(size, k, flags),
                n if narrow && n <= 9 => Step::Free(fl.bits(), k),
                0..=8 => Step::Alloc(size, k, flags),
                9..=13 => Step::Free(fl.bits(), k),
                14..=17 => Step::Realloc(fl.bits() % (live + 1), size, k, flags),
                18 => [Step::Again, Step::Inside(fl.bits()), Step::Zero][fl.bits() as usize % 3],
                _ => Step::Realloc(fl.bits(), if fl.bits() % 2 == 0 { 0 } else { size / 4 }, k, flags & !0x10),
            };
            match step {
                Step::Alloc(..) => live += 1,
                Step::Free(..) => live -= 1,
                Step::Realloc(w, _, _, f) if w >= live && f & 0x10 == 0 => live += 1,
                _ => {}
            }
            steps.push(step);
        }
        for _ in 0..live {
            steps.push(Step::Free(fl.bits(), (fl.bits() % 3) as usize));
        }
        steps.push(Step::Alloc(8, 2, 0));
        steps.push(Step::Free(0, 2));
        for &l in &lists {
            import(cpu, ENTER, &[lock_of(l)]);
        }
        let heads: Vec<u32> = lists.iter().map(|&l| rd(HEAPS + 4 * l)).collect();
        let cache: Vec<u32> = [CACHE_ON, CACHE_FILE, CACHE_LINE, CACHE_FIRST, CACHE_KEY].iter().map(|&w| rd(w)).collect();
        let marks: Vec<u8> = unsafe { mem::slice(EMPTIED, 0x400) }.to_vec();
        let last = rd(LAST_EMPTIED);
        for (&w, &v) in words.iter().zip(&set) {
            wr(w, v);
        }
        let mut tries = 0;
        let outcome = loop {
            let mut runs = Vec::new();
            for side in 0..2 {
                fill(base, 0, high);
                pool.lock().unwrap().next = base;
                for (&l, &h) in lists.iter().zip(&heads) {
                    wr(HEAPS + 4 * l, h);
                }
                for (&w, &v) in [CACHE_ON, CACHE_FILE, CACHE_LINE, CACHE_FIRST, CACHE_KEY].iter().zip(&cache) {
                    wr(w, v);
                }
                fill(EMPTIED, 0, 0x400);
                wr(LAST_EMPTIED, 0);
                let counts0 = [rd(USED), rd(ALLOCS), rd(FREES)];
                let mut log = Vec::new();
                let mut alive: Vec<u32> = Vec::new();
                let mut freed = 0u32;
                for &step in &steps {
                    super::sfile_error_set(0xDEAD);
                    HEAP_SEEN.with(|s| s.borrow_mut().clear());
                    let ret = match step {
                        Step::Alloc(size, k, flags) => {
                            let (f, l) = callers[k];
                            let p = if side == 0 { cpu.call(o_alloc, &[size, f, l, flags]) } else { alloc(cpu, size, f, l, flags) };
                            alive.push(p);
                            p
                        }
                        Step::Free(..) | Step::Inside(_) if alive.is_empty() => 0,
                        Step::Free(w, k) => {
                            let p = alive.remove(w as usize % alive.len());
                            let (f, l) = callers[k];
                            // A big one's bytes are released: not freed again.
                            freed = if rb(p.wrapping_sub(5)) & 8 != 0 { 0 } else { p };
                            if side == 0 { cpu.call(o_free, &[p, f, l, 0]) } else { free(cpu, p, f, l) }
                        }
                        Step::Inside(w) => {
                            let p = alive[w as usize % alive.len()].wrapping_add(4);
                            if side == 0 { cpu.call(o_free, &[p, names, 1, 0]) } else { free(cpu, p, names, 1) }
                        }
                        Step::Again | Step::Zero => {
                            let p = if matches!(step, Step::Again) { freed } else { 0 };
                            if side == 0 { cpu.call(o_free, &[p, names, 2, 0]) } else { free(cpu, p, names, 2) }
                        }
                        Step::Realloc(w, size, k, flags) => {
                            let (f, l) = callers[k];
                            let at = if (w as usize) < alive.len() { Some(w as usize) } else { None };
                            let p = at.map_or(0, |i| alive[i]);
                            let q = if side == 0 { cpu.call(o_realloc, &[p, size, f, l, flags]) } else { realloc(cpu, p, size, f, l, flags) };
                            match at {
                                Some(i) if q != 0 => alive[i] = q,
                                Some(_) => {}
                                None if q != 0 => alive.push(q),
                                None => {}
                            }
                            q
                        }
                    };
                    if !matches!(step, Step::Free(..)) {
                        freed = 0;
                    }
                    log.push((rel(ret), super::sfile_error(), HEAP_SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))));
                }
                let next = pool.lock().unwrap().next;
                high = high.max(next - base);
                let counts = [rd(USED), rd(ALLOCS), rd(FREES)];
                let changed: Vec<u32> = counts.iter().zip(&counts0).map(|(a, b)| a.wrapping_sub(*b)).collect();
                wr(USED, rd(USED).wrapping_sub(changed[0]));
                wr(ALLOCS, rd(ALLOCS).wrapping_sub(changed[1]));
                wr(FREES, rd(FREES).wrapping_sub(changed[2]));
                let mut end: Vec<u32> = lists.iter().map(|&l| rel(rd(HEAPS + 4 * l))).collect();
                end.extend(lists.iter().map(|&l| rd(EMPTIED + 4 * l)));
                end.push(rel(rd(LAST_EMPTIED)));
                end.extend([CACHE_ON, CACHE_FILE, CACHE_LINE, CACHE_FIRST, CACHE_KEY].iter().map(|&w| rd(w)));
                end.extend(changed);
                let region = unsafe { mem::slice(base, next - base) }.to_vec();
                runs.push((log, end, region));
            }
            if runs[0] == runs[1] {
                break Ok(());
            }
            tries += 1;
            if tries < 4 {
                continue;
            }
            let (a, b) = (&runs[0], &runs[1]);
            let at = a.0.iter().zip(&b.0).position(|(x, y)| x != y);
            let what = match at {
                Some(i) => format!("step {i} {:?}: Storm's {:x?}, ours {:x?}", steps[i], a.0[i], b.0[i]),
                None => {
                    let byte = a.2.iter().zip(&b.2).position(|(x, y)| x != y);
                    format!("the end: Storm's {:x?}, ours {:x?}; the region ({:#x}, {:#x} bytes) at {byte:x?}", a.1, b.1, a.2.len(), b.2.len())
                }
            };
            break Err(format!("case {case} (flags {set:?}, {} steps): {what}", steps.len()));
        };
        for (&l, &h) in lists.iter().zip(&heads) {
            wr(HEAPS + 4 * l, h);
        }
        let now: Vec<u8> = unsafe { mem::slice(EMPTIED, 0x400) }.to_vec();
        let mut put: Vec<u8> = marks.iter().zip(&now).map(|(a, b)| a | b).collect();
        for &l in &lists {
            put[4 * l as usize..4 * l as usize + 4].copy_from_slice(&marks[4 * l as usize..4 * l as usize + 4]);
        }
        unsafe { mem::write(EMPTIED, &put) };
        let l_now = rd(LAST_EMPTIED);
        wr(LAST_EMPTIED, if l_now == 0 || (l_now >= base && l_now < base + SIZE) { last } else { l_now });
        for (&w, &v) in words.iter().zip(&kept_words) {
            wr(w, v);
        }
        for &l in &lists {
            import(cpu, LEAVE, &[lock_of(l)]);
        }
        match outcome {
            Ok(()) => done += 1,
            Err(e) => {
                r = Err(e);
                break 'cases;
            }
        }
    }
    unsafe { mem::write(DISPLAY_ERROR, &kept_display) };
    wr(VIRTUAL_ALLOC, real_va);
    wr(VIRTUAL_FREE, real_vf);
    pool.lock().unwrap().thread = None;
    mem::unmap(names);
    mem::unmap(raw);
    r.map(|_| done)
}

pub const ALLOC_R: super::Replacement = super::Replacement {
    eax: false,
    name: "SMemAlloc",
    at: 0x1502_5F30,
    starts: &[0x83, 0x3D, 0x6C, 0x53, 0x05, 0x15, 0x00, 0x75, 0x29],
    pop: 16,
    handler: alloc_r,
    check: Some(check_heap),
};

pub const FREE_R: super::Replacement = super::Replacement {
    eax: false,
    name: "SMemFree",
    at: 0x1502_4880,
    starts: &[0x83, 0x3D, 0x6C, 0x53, 0x05, 0x15, 0x00, 0x75, 0x2F],
    pop: 16,
    handler: free_r,
    check: None,
};

pub const REALLOC_R: super::Replacement = super::Replacement {
    eax: false,
    name: "SMemReAlloc",
    at: 0x1502_6230,
    starts: &[0x83, 0x3D, 0x6C, 0x53, 0x05, 0x15, 0x00, 0x75, 0x29],
    pop: 20,
    handler: realloc_r,
    check: None,
};
