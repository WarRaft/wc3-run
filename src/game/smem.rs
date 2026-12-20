//! Storm's SMem.cpp in Rust: Storm406 (#406), how many bytes its heaps
//! have given out, SMem496 (#496), its flags, and SMemFindNextHeap
//! (#482), its heaps one by one.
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
/// 1. A null info (Storm reads it): None.
fn find_next(cpu: &mut dyn Cpu, prev: u32, id: u32, info: u32) -> Option<u32> {
    if rd(READY) == 0 {
        super::sfile::set_error(cpu, 0x8510_007D);
        if rd(SHOW_ERRORS) != 0 {
            cpu.call(DISPLAY_ERROR, &[0x8510_007D, FIND_NEXT_NAME, u32::MAX, 0, 1, 1]);
        }
        return Some(0);
    }
    if info == 0 {
        return None;
    }
    if id == 0 || rd(info) != 0x128 {
        super::sfile::set_error(cpu, 0x57);
        return Some(0);
    }
    import(cpu, MEMSET, &[info + 4, 0, 0x124]);
    let mut held = u32::MAX;
    let mut h = next_heap(cpu, prev, &mut held);
    if h == 0 {
        wr(id, 0);
        return Some(0);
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
    Some(1)
}

fn find_next_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2)];
    match find_next(c.cpu, a[0], a[1], a[2]) {
        Some(r) => r as u64,
        None => {
            let original = super::original_of(FIND_NEXT.name).expect("the original's way");
            c.cpu.call(original, &a) as u64
        }
    }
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
            let v = if ours { find_next(cpu, prev, idp, info) } else { Some(cpu.call(original, &[prev, idp, info])) };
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
