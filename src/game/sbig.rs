//! Storm's SBig.cpp (its big numbers) in Rust: SBigNew (#624), SBigDel
//! (#606), SBigFromUnsigned (#612).
//!
//! A big number (0x168 bytes, SBigNew's): +8 its digits' buffer, +0x14
//! 16 temporaries of 0x14 bytes (each +8 a buffer), +0x160 another
//! buffer; each freed by Storm's SMemFree with its file (SBig's sources'
//! names, line -2), the number itself as C++'s delete frees it.

use crate::cpu::{Call, Cpu};
use crate::mem;
use std::sync::Arc;

const FREE: u32 = 0x1502_4880;
/// The files SMemFree is given: the number's buffer's, the digits', delete's.
const BUFFER_FILE: u32 = 0x1504_9448;
const DIGITS_FILE: u32 = 0x1504_943C;
const DELETE: u32 = 0x1504_1B7C;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

/// `SBigDel(big)` (0x15006620): its destructor (0x15004b30: +0x160, the
/// temporaries from the last, +8), then the number freed. EAX: the last
/// SMemFree's; none, as it was.
fn del(c: &mut Call) -> u64 {
    let b = c.arg(0);
    if b == 0 {
        return c.eax as u64;
    }
    let cpu = &mut *c.cpu;
    let p = rd(b + 0x160);
    if p != 0 {
        cpu.call(FREE, &[p, BUFFER_FILE, u32::MAX - 1, 0]);
    }
    for i in (0..16).rev() {
        let p = rd(b + 0x14 + 0x14 * i + 8);
        if p != 0 {
            cpu.call(FREE, &[p, DIGITS_FILE, u32::MAX - 1, 0]);
        }
    }
    let p = rd(b + 8);
    if p != 0 {
        cpu.call(FREE, &[p, DIGITS_FILE, u32::MAX - 1, 0]);
    }
    cpu.call(FREE, &[b, DELETE, u32::MAX, 0]) as u64
}

thread_local! {
    static SEEN: std::cell::RefCell<Vec<[u32; 4]>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Storm's and ours on numbers made up in a page (each buffer there or
/// not), SMemFree a stand-in noting its calls (its result made up): EAX,
/// the calls and the page the same; a null number.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(DEL.name).ok_or("no original")?;
    let result = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let r2 = result.clone();
    let stand = cpu
        .thunk(16, Arc::new(move |c: &mut Call| {
            SEEN.with(|s| s.borrow_mut().push([c.arg(0), c.arg(1), c.arg(2), c.arg(3)]));
            r2.load(std::sync::atomic::Ordering::Relaxed) as u64
        }))
        .map_err(|e| e.to_string())?;
    let ours_at = cpu.thunk(4, Arc::new(del)).map_err(|e| e.to_string())?;
    let mut kept = [0u8; 5];
    let mut j = [0xE9, 0, 0, 0, 0];
    j[1..].copy_from_slice(&stand.wrapping_sub(FREE + 5).to_le_bytes());
    unsafe {
        kept.copy_from_slice(mem::slice(FREE, 5));
        mem::write(FREE, &j);
    }
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut fl = super::softfloat::Floats(0x5EED_0606_0000_0001);
    let n = 10_000;
    let mut r = Ok(n);
    for i in 0..n {
        let b = if i % 20 == 0 { 0 } else { page + 0x100 + (fl.bits() % 0x40) * 4 };
        let mut bytes: Vec<u8> = (0..0x1000).map(|_| fl.bits() as u8).collect();
        let mut put = |at: u32, v: u32| bytes[at as usize..at as usize + 4].copy_from_slice(&v.to_le_bytes());
        if b != 0 {
            let off = b - page;
            for k in std::iter::once(0x160).chain((0..16).map(|i| 0x14 + 0x14 * i + 8)).chain(std::iter::once(8)) {
                put(off + k, if fl.bits() % 3 == 0 { 0 } else { 0x0550_0000 + fl.bits() % 0x1000 });
            }
        }
        let eax = fl.bits();
        result.store(fl.bits() % 3, std::sync::atomic::Ordering::Relaxed);
        let run = |cpu: &mut dyn Cpu, f: u32| {
            unsafe { mem::write(page, &bytes) };
            let e = crate::hook::call_regs_eax(cpu, f, eax, crate::hook::Regs32::default(), &[b]);
            (e, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())), unsafe { mem::slice(page, 0x1000) }.to_vec())
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        if theirs != ours {
            r = Err(format!("case {i}: SBigDel({b:#x}): Storm's {:#x} {:x?}, ours {:#x} {:x?}", theirs.0, theirs.1, ours.0, ours.1));
            break;
        }
    }
    mem::unmap(page);
    unsafe { mem::write(FREE, &kept) };
    r
}

pub const DEL: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigDel",
    at: 0x1500_6620,
    starts: &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x85, 0xF6],
    pop: 4,
    handler: del,
    check: Some(check),
};

const ALLOC: u32 = 0x1502_5F30;
/// SBigNew's file for SMemAlloc.
const NEW_FILE: u32 = 0x1504_1B88;

/// `SBigNew(big*)` (0x15005750): 0x168 bytes of Storm's (SMemAlloc, its
/// file, line 0x52b), all made 0 by its constructor (0x15004d20); the
/// number (or 0) given and in EAX.
fn new(c: &mut Call) -> u64 {
    let out = c.arg(0);
    let p = c.cpu.call(ALLOC, &[0x168, NEW_FILE, 0x52B, 0]);
    if p != 0 {
        unsafe { mem::write(p, &[0u8; 0x168]) };
    }
    unsafe { mem::write(out, &p.to_le_bytes()) };
    p as u64
}

/// Storm's and ours with an SMemAlloc stand-in (its place in a page
/// filled with anything, or 0): EAX, the calls, the page the same.
fn check_new(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(NEW.name).ok_or("no original")?;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let result = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let r2 = result.clone();
    let stand = cpu
        .thunk(16, Arc::new(move |c: &mut Call| {
            SEEN.with(|s| s.borrow_mut().push([c.arg(0), c.arg(1), c.arg(2), c.arg(3)]));
            r2.load(std::sync::atomic::Ordering::Relaxed) as u64
        }))
        .map_err(|e| e.to_string())?;
    let ours_at = cpu.thunk(4, Arc::new(new)).map_err(|e| e.to_string())?;
    let mut kept = [0u8; 5];
    let mut j = [0xE9, 0, 0, 0, 0];
    j[1..].copy_from_slice(&stand.wrapping_sub(ALLOC + 5).to_le_bytes());
    unsafe {
        kept.copy_from_slice(mem::slice(ALLOC, 5));
        mem::write(ALLOC, &j);
    }
    let mut fl = super::softfloat::Floats(0x5EED_0624_0000_0001);
    let n = 1000;
    let mut r = Ok(n);
    for i in 0..n {
        let bytes: Vec<u8> = (0..0x1000).map(|_| fl.bits() as u8).collect();
        result.store(if i % 5 == 0 { 0 } else { page + 0x10 + fl.bits() % 0x100 }, std::sync::atomic::Ordering::Relaxed);
        let out = page + 0xF00 + (fl.bits() % 0x40) * 4;
        let run = |cpu: &mut dyn Cpu, f: u32| {
            unsafe { mem::write(page, &bytes) };
            let e = cpu.call(f, &[out]);
            (e, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())), unsafe { mem::slice(page, 0x1000) }.to_vec())
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        if theirs != ours {
            let at = theirs.2.iter().zip(&ours.2).position(|(x, y)| x != y);
            r = Err(format!("case {i}: SBigNew: Storm's {:#x} {:x?}, ours {:#x} {:x?}; the page differs at {at:x?}", theirs.0, theirs.1, ours.0, ours.1));
            break;
        }
    }
    mem::unmap(page);
    unsafe { mem::write(ALLOC, &kept) };
    r
}

pub const NEW: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigNew",
    at: 0x1500_5750,
    starts: &[0x6A, 0x00, 0x68, 0x2B, 0x05, 0x00, 0x00],
    pop: 4,
    handler: new,
    check: Some(check_new),
};

const REALLOC: u32 = 0x1502_6230;

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

/// A number's digits (+0 how many there's room for, +4 how many, +8
/// them, +0xc the step it grows by (0: by 0x15002fa0's), +0x10 where
/// the lowest is): the step for `n` (0x15002fa0): 0x40 at 0x40 and past
/// (kept as the step), else the largest power of two not above it (1 at
/// least).
fn step(arr: u32, n: u32) -> u32 {
    if n >= 0x40 {
        wr(arr + 0xC, 0x40);
        return 0x40;
    }
    let mut a = n;
    while a & a.wrapping_sub(1) != 0 {
        a &= a.wrapping_sub(1);
    }
    a.max(1)
}

/// Room for `m` (0x15002fe0): SMemReAlloc in place (flags 0x10), else
/// SMemAlloc, the digits copied (as many as there are, `m` at most) and
/// the old freed; SBig's digits' file, line -2.
fn reallocate(cpu: &mut dyn Cpu, arr: u32, m: u32) {
    let old = rd(arr + 8);
    wr(arr, m);
    let p = cpu.call(REALLOC, &[old, m.wrapping_mul(4), DIGITS_FILE, u32::MAX - 1, 0x10]);
    wr(arr + 8, p);
    if p != 0 {
        return;
    }
    let p = cpu.call(ALLOC, &[m.wrapping_mul(4), DIGITS_FILE, u32::MAX - 1, 0]);
    wr(arr + 8, p);
    if old == 0 {
        return;
    }
    for i in 0..m.min(rd(arr + 4)) {
        let to = rd(arr + 8).wrapping_add(4 * i);
        if to != 0 {
            wr(to, rd(old + 4 * i));
        }
    }
    cpu.call(FREE, &[old, DIGITS_FILE, u32::MAX - 1, 0]);
}

/// Room for `n` digits (more than there's room for: a multiple of the
/// step).
fn room_for(cpu: &mut dyn Cpu, arr: u32, n: u32) {
    if n <= rd(arr) {
        return;
    }
    let s = if rd(arr + 0xC) != 0 { rd(arr + 0xC) } else { step(arr, n) };
    let rem = n % s;
    reallocate(cpu, arr, if rem != 0 { s - rem + n } else { n });
}

/// The digit `n` past the lowest there (0x150035d0): none yet, room made
/// for it, the new ones 0, as many as up to it.
fn reach(cpu: &mut dyn Cpu, arr: u32, n: u32) {
    let top = rd(arr + 0x10).wrapping_add(n);
    let count = rd(arr + 4);
    if top < count {
        return;
    }
    room_for(cpu, arr, top + 1);
    let at = rd(arr + 8).wrapping_add(4 * count);
    unsafe { mem::write(at, &vec![0u8; ((top - count) * 4 + 4) as usize]) };
    wr(arr + 4, top + 1);
}

/// `SBigFromUnsigned(big, value)` (#612, 0x15004c40, by 0x15004940): its
/// lowest digit reached, the value in it, the digits as many as up to
/// it. EAX where the lowest is, EDX the value.
fn from_unsigned_at(cpu: &mut dyn Cpu, b: u32, v: u32) -> u64 {
    reach(cpu, b, 0);
    let low = rd(b + 0x10);
    wr(rd(b + 8).wrapping_add(4 * low), v);
    let n = low + 1;
    if n > rd(b + 4) {
        room_for(cpu, b, n);
    }
    wr(b + 4, n);
    low as u64 | (v as u64) << 32
}

fn from_unsigned(c: &mut Call) -> u64 {
    let (b, v) = (c.arg(0), c.arg(1));
    from_unsigned_at(c.cpu, b, v)
}

/// Storm's and ours on numbers made up in a page (room for none, some,
/// 0x40; digits none, some, as many as there's room for; steps 0, 1-4,
/// 0x10, 0x40; the lowest at 0, 1-5), SMemReAlloc (failing, in place,
/// elsewhere), SMemAlloc and SMemFree stand-ins noting their calls:
/// EDX:EAX, the calls, the page.
fn check_from_unsigned(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(FROM_UNSIGNED.name).ok_or("no original")?;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let results = Arc::new([std::sync::atomic::AtomicU32::new(0), std::sync::atomic::AtomicU32::new(0)]);
    let mut stands = Vec::new();
    for (k, &(at, pop)) in [(REALLOC, 20u16), (ALLOC, 16), (FREE, 16)].iter().enumerate() {
        let r = results.clone();
        let t = cpu
            .thunk(pop, Arc::new(move |c: &mut Call| {
                SEEN.with(|s| s.borrow_mut().push([k as u32, c.arg(0), c.arg(1), c.arg(2) ^ c.arg(3) ^ c.arg(if k == 0 { 4 } else { 3 })]));
                if k < 2 { r[k].load(std::sync::atomic::Ordering::Relaxed) as u64 } else { 0 }
            }))
            .map_err(|e| e.to_string())?;
        let mut j = [0xE9, 0, 0, 0, 0];
        j[1..].copy_from_slice(&t.wrapping_sub(at + 5).to_le_bytes());
        let kept: Vec<u8> = unsafe { mem::slice(at, 5) }.to_vec();
        unsafe { mem::write(at, &j) };
        stands.push((at, kept));
    }
    let ours_at = cpu.thunk(8, Arc::new(from_unsigned)).map_err(|e| e.to_string())?;
    let mut fl = super::softfloat::Floats(0x5EED_0612_0000_0001);
    let n = 10_000;
    let mut r = Ok(n);
    for i in 0..n {
        let b = page + 0x40 + (fl.bits() % 8) * 4;
        let max = [0, 1, 2, 3, 5, 8, 0x40, fl.bits() % 0x30][fl.bits() as usize % 8];
        let count = if max == 0 { 0 } else { [0, max, fl.bits() % (max + 1)][fl.bits() as usize % 3] };
        let data = if max == 0 && fl.bits() % 2 == 0 { 0 } else { page + 0x400 + (fl.bits() % 4) * 4 };
        let s = [0, 0, 1, 2, 3, 4, 0x10, 0x40][fl.bits() as usize % 8];
        let low = [0, 0, 0, 1, 2, 5][fl.bits() as usize % 6];
        let low = if data == 0 { 0 } else { low };
        let v = fl.bits();
        let bytes: Vec<u8> = (0..0x1000).map(|_| fl.bits() as u8).collect();
        results[0].store([0, data, page + 0x900][fl.bits() as usize % 3], std::sync::atomic::Ordering::Relaxed);
        results[1].store(page + 0xA00 + (fl.bits() % 8) * 4, std::sync::atomic::Ordering::Relaxed);
        let run = |cpu: &mut dyn Cpu, f: u32| {
            unsafe { mem::write(page, &bytes) };
            for (o, x) in [(0, max), (4, count), (8, data), (0xC, s), (0x10, low)] {
                wr(b + o, x);
            }
            let (a, d) = crate::hook::call_regs_edx(cpu, f, crate::hook::Regs32::default(), &[b, v]);
            (a, d, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())), unsafe { mem::slice(page, 0x1000) }.to_vec())
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        if theirs != ours {
            let at = theirs.3.iter().zip(&ours.3).position(|(x, y)| x != y);
            r = Err(format!("case {i}: SBigFromUnsigned (room {max}, {count} digits, data {data:#x}, step {s}, lowest {low}): Storm's {:#x}:{:#x} {:x?}, ours {:#x}:{:#x} {:x?}; the page differs at {at:x?}", theirs.1, theirs.0, theirs.2, ours.1, ours.0, ours.2));
            break;
        }
    }
    mem::unmap(page);
    for (at, kept) in stands {
        unsafe { mem::write(at, &kept) };
    }
    r
}

pub const FROM_UNSIGNED: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigFromUnsigned",
    at: 0x1500_4C40,
    starts: &[0x8B, 0x44, 0x24, 0x08, 0x57, 0x8B, 0x7C, 0x24, 0x08, 0x50, 0xE8],
    pop: 8,
    handler: from_unsigned,
    check: Some(check_from_unsigned),
};
