//! Storm's SErr.cpp in Rust: SErrGetErrorStr (#462), SErrGetLastError
//! (#463).
//!
//! An error's text by the system's FormatMessageA: from the module of its
//! facility (code >> 16 & 0xfff) when one is registered for it (Storm's
//! list at 0x1504bffc: { u16 facility, module, next }; Storm's own
//! 0x510, 0x876, 0x878, registered the first time), else the system's.
//! Storm's lock (its critical section, made at the first use as Storm
//! makes it), the system's calls through Storm's imports.

use crate::cpu::{Call, Cpu};
use crate::mem;
use std::sync::Arc;

/// Once: a counter from -1 (InterlockedIncrement to 0 makes the locks).
const ONCE: u32 = 0x1504_95B0;
const LOCK: u32 = 0x1504_BFD8;
const LOCK2: u32 = 0x1504_BFBC;
/// The facilities' list, and whether Storm's are registered.
const LIST: u32 = 0x1504_BFFC;
const REGISTERED: u32 = 0x1504_C000;
/// Storm's module (its instance).
const MODULE: u32 = 0x1505_8E34;
const ERROR: u32 = 0x1504_C008;

const INTERLOCKED_INCREMENT: u32 = 0x1504_1130;
const INTERLOCKED_DECREMENT: u32 = 0x1504_1128;
const INITIALIZE_CS: u32 = 0x1504_10FC;
const ENTER: u32 = 0x1504_10F8;
const LEAVE: u32 = 0x1504_10E8;
const GET_PROCESS_HEAP: u32 = 0x1504_1188;
const HEAP_ALLOC: u32 = 0x1504_1184;
const FORMAT_MESSAGE: u32 = 0x1504_1194;
const SET_LAST_ERROR: u32 = 0x1504_119C;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write(at, &v.to_le_bytes()) }
}

fn import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) -> u32 {
    let f = rd(slot);
    cpu.call(f, args)
}

/// A facility's module put at the list's end (0x15014d00): Storm's.
fn register(cpu: &mut dyn Cpu, facility: u16) {
    let mut at = LIST;
    while rd(at) != 0 {
        at = rd(at) + 8;
    }
    let heap = import(cpu, GET_PROCESS_HEAP, &[]);
    let node = import(cpu, HEAP_ALLOC, &[heap, 4, 0xC]);
    wr(at, node);
    unsafe { mem::write(node, &facility.to_le_bytes()) };
    wr(rd(at) + 4, rd(MODULE));
    wr(rd(at) + 8, 0);
}

/// `SErrGetErrorStr(code, buffer, size)`: the text into the buffer (its
/// first byte 0 before), FormatMessageA's result as 1 or 0; no buffer or
/// size, Storm's error 0x57 and 0.
pub fn error_str(cpu: &mut dyn Cpu, code: u32, buffer: u32, size: u32) -> u32 {
    if buffer == 0 || size == 0 {
        wr(ERROR, 0x57);
        import(cpu, SET_LAST_ERROR, &[0x57]);
        return 0;
    }
    if import(cpu, INTERLOCKED_INCREMENT, &[ONCE]) == 0 {
        import(cpu, INITIALIZE_CS, &[LOCK]);
        import(cpu, INITIALIZE_CS, &[LOCK2]);
    } else {
        import(cpu, INTERLOCKED_DECREMENT, &[ONCE]);
    }
    import(cpu, ENTER, &[LOCK]);
    if rd(REGISTERED) == 0 {
        wr(REGISTERED, 1);
        for f in [0x510, 0x876, 0x878] {
            register(cpu, f);
        }
    }
    let facility = (code >> 16 & 0xFFF) as u16;
    let mut node = rd(LIST);
    let mut module = 0;
    while node != 0 {
        if unsafe { mem::slice(node, 2) } == facility.to_le_bytes() {
            module = rd(node + 4);
            break;
        }
        node = rd(node + 8);
    }
    import(cpu, LEAVE, &[LOCK]);
    unsafe { mem::write(buffer, &[0]) };
    let flags = if module != 0 { 0x800 } else { 0x1000 };
    (import(cpu, FORMAT_MESSAGE, &[flags, module, code, 0x400, buffer, size, 0]) != 0) as u32
}

fn get_error_str(c: &mut Call) -> u64 {
    let (code, buffer, size) = (c.arg(0), c.arg(1), c.arg(2));
    error_str(c.cpu, code, buffer, size) as u64
}

thread_local! {
    static SEEN: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Storm's and ours with the system's calls stand-ins that note them
/// (InterlockedIncrement and Decrement on the counter, HeapAlloc giving
/// places in a page, FormatMessageA giving 0 or not), from the same
/// state: the counter, registered or not, a list made up in the page
/// (facilities met or not), codes of those facilities and others, no
/// buffer, no size. What's returned, the calls, the page, Storm's globals
/// and error the same.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(GET_ERROR_STR.name).ok_or("no original")?;
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let note = |v: Vec<u32>| SEEN.with(|s| s.borrow_mut().push(v));
    let next = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let n2 = next.clone();
    let mk = |cpu: &mut dyn Cpu, pop: u16, f: Arc<dyn Fn(&mut Call) -> u64 + Send + Sync>| cpu.thunk(pop, f).map_err(|e| e.to_string());
    let stands = [
        (INTERLOCKED_INCREMENT, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            let v = rd(c.arg(0)).wrapping_add(1);
            wr(c.arg(0), v);
            note(vec![0, c.arg(0)]);
            v as u64
        }))?),
        (INTERLOCKED_DECREMENT, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            let v = rd(c.arg(0)).wrapping_sub(1);
            wr(c.arg(0), v);
            note(vec![1, c.arg(0)]);
            v as u64
        }))?),
        (INITIALIZE_CS, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            note(vec![2, c.arg(0)]);
            0
        }))?),
        (ENTER, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            note(vec![3, c.arg(0)]);
            0
        }))?),
        (LEAVE, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            note(vec![4, c.arg(0)]);
            0
        }))?),
        (GET_PROCESS_HEAP, mk(cpu, 0, Arc::new(move |_c: &mut Call| {
            note(vec![5]);
            0x5150
        }))?),
        (HEAP_ALLOC, mk(cpu, 12, Arc::new(move |c: &mut Call| {
            note(vec![6, c.arg(0), c.arg(1), c.arg(2)]);
            (page + 0x1000 + 0x10 * n2.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) as u64
        }))?),
        (FORMAT_MESSAGE, mk(cpu, 28, Arc::new(move |c: &mut Call| {
            let a: Vec<u32> = (0..7).map(|i| c.arg(i)).collect();
            note([vec![7], a.clone()].concat());
            (a[2] % 3 != 0) as u64 * 17
        }))?),
        (SET_LAST_ERROR, mk(cpu, 4, Arc::new(move |c: &mut Call| {
            note(vec![8, c.arg(0)]);
            0
        }))?),
    ];
    let kept_slots: Vec<u32> = stands.iter().map(|&(s, _)| rd(s)).collect();
    for &(s, t) in &stands {
        wr(s, t);
    }
    let globals = [ONCE, REGISTERED, LIST, ERROR];
    let kept: Vec<u32> = globals.iter().map(|&g| rd(g)).collect();
    let mut fl = super::softfloat::Floats(0x5EED_0462_0000_0001);
    let n = 20_000;
    let mut r = Ok(n);
    for i in 0..n {
        unsafe { mem::write(page, &[0xAA; 0x2000]) };
        // A list of up to 5 nodes in the page, facilities from a few.
        let facilities = [0x510u16, 0x876, 0x878, 0, 7, 0xFFF];
        let len = fl.bits() % 6;
        let mut head = 0;
        for k in (0..len).rev() {
            let node = page + 0x100 + 0x10 * k;
            unsafe { mem::write(node, &facilities[fl.bits() as usize % 6].to_le_bytes()) };
            wr(node + 4, if fl.bits() % 4 == 0 { 0 } else { 0x0600_0000 + fl.bits() % 0x100 });
            wr(node + 8, head);
            head = node;
        }
        let state = [[u32::MAX, 0, 5][fl.bits() as usize % 3], fl.bits() % 2, head, 0xDEAD];
        let code = match fl.bits() % 3 {
            0 => (facilities[fl.bits() as usize % 6] as u32) << 16 | fl.bits() % 0x100 | (fl.bits() % 2) << 31,
            1 => fl.bits() % 0x2000,
            _ => fl.bits(),
        };
        let buffer = if fl.bits() % 10 == 0 { 0 } else { page + 0x800 };
        let size = if fl.bits() % 10 == 0 { 0 } else { fl.bits() % 0x400 };
        // Each from the same page (the list in it) and globals.
        let before: Vec<u8> = unsafe { mem::slice(page, 0x2000) }.to_vec();
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            unsafe { mem::write(page, &before) };
            for (&g, &v) in globals.iter().zip(&state) {
                wr(g, v);
            }
            next.store(0, std::sync::atomic::Ordering::Relaxed);
            let e = if ours { error_str(cpu, code, buffer, size) } else { cpu.call(original, &[code, buffer, size]) };
            let after = (e, globals.iter().map(|&g| rd(g)).collect::<Vec<u32>>(), SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())));
            (after, unsafe { mem::slice(page, 0x2000) }.to_vec())
        };
        let (theirs, t_list) = run(cpu, false);
        let (ours, o_list) = run(cpu, true);
        if theirs != ours || t_list != o_list {
            let at = t_list.iter().zip(&o_list).position(|(x, y)| x != y);
            r = Err(format!("case {i}: SErrGetErrorStr({code:#x}, {buffer:#x}, {size:#x}) from {state:x?}: Storm's {} {:x?} {:x?}, ours {} {:x?} {:x?}; the page differs at {at:x?}", theirs.0, theirs.1, theirs.2, ours.0, ours.1, ours.2));
            break;
        }
    }
    for (&(s, _), &v) in stands.iter().zip(&kept_slots) {
        wr(s, v);
    }
    for (&g, &v) in globals.iter().zip(&kept) {
        wr(g, v);
    }
    mem::unmap(page);
    r
}

pub const GET_ERROR_STR: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrGetErrorStr",
    at: 0x1501_5AF0,
    starts: &[0x53, 0x8B, 0x5C, 0x24, 0x0C, 0x55],
    pop: 12,
    handler: get_error_str,
    check: Some(check),
};

/// `SErrGetLastError()` (#463, 0x15015610): Storm's last error (what
/// SErrSetLastError stored, not the system's).
fn get_last_error(_c: &mut Call) -> u64 {
    rd(ERROR) as u64
}

/// Storm's and ours on errors stored there: anything.
fn check_last_error(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(GET_LAST_ERROR.name).ok_or("no original")?;
    let kept = rd(ERROR);
    let mut fl = super::softfloat::Floats(0x5EED_0463_0000_0001);
    let n = 1000;
    let mut r = Ok(n);
    for _ in 0..n {
        let e = if fl.bits() % 4 == 0 { fl.bits() % 0x100 } else { fl.bits() };
        wr(ERROR, e);
        let theirs = cpu.call(original, &[]);
        let ours = rd(ERROR);
        if theirs != ours {
            r = Err(format!("SErrGetLastError with {e:#x}: Storm's {theirs:#x}, ours {ours:#x}"));
            break;
        }
    }
    wr(ERROR, kept);
    r
}

/// Whether Storm's error is being shown (SErrDisplayError's, 0x1504bfd4).
const DISPLAYING: u32 = 0x1504_BFD4;

/// `SErrIsDisplayingError()` (#563, 0x15015620): its word.
fn is_displaying(_c: &mut Call) -> u64 {
    rd(DISPLAYING) as u64
}

/// SErrIsDisplayingError's: 1000 words made up (put back after).
fn check_displaying(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(IS_DISPLAYING.name).ok_or("no original")?;
    let kept = rd(DISPLAYING);
    let mut fl = super::softfloat::Floats(0x5EED_0563_0000_0001);
    let n = 1000;
    let mut r = Ok(n);
    for _ in 0..n {
        let v = if fl.bits() % 2 == 0 { fl.bits() % 2 } else { fl.bits() };
        wr(DISPLAYING, v);
        let theirs = cpu.call(original, &[]);
        let ours = rd(DISPLAYING);
        if theirs != ours {
            r = Err(format!("SErrIsDisplayingError with {v:#x}: Storm's {theirs:#x}, ours {ours:#x}"));
            break;
        }
    }
    wr(DISPLAYING, kept);
    r
}

pub const IS_DISPLAYING: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrIsDisplayingError",
    at: 0x1501_5620,
    starts: &[0xA1, 0xD4, 0xBF, 0x04, 0x15, 0xC3],
    pop: 0,
    handler: is_displaying,
    check: Some(check_displaying),
};

pub const GET_LAST_ERROR: super::Replacement = super::Replacement {
    eax: false,
    name: "SErrGetLastError",
    at: 0x1501_5610,
    starts: &[0xA1, 0x08, 0xC0, 0x04, 0x15, 0xC3],
    pop: 0,
    handler: get_last_error,
    check: Some(check_last_error),
};
