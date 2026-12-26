//! Storm's SBig.cpp (its big numbers) in Rust: SBigNew (#624), SBigDel
//! (#606), SBigFromUnsigned (#612), SBigFromBinary (#609),
//! SBigToBinaryBuffer (#638), SBigPowMod (#628), SBigMul (#622),
//! SBigCompare (#603), SBigAdd (#601), SBigSub (#636), SBigMod (#621),
//! SBigDiv (#607), SBigShl (#633), SBigIsPrime (#619).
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

/// An array of Storm's: +0 how many there's room for, +4 how many, +8
/// them, +0xc the step it grows by (0: by `step`'s). A number's digits
/// (words, the step 0x40 at most, SBig's digits' file; +0x10 where the
/// lowest is) and its buffer at +0x158 (bytes, 0x100, the buffer's file).
struct Kind {
    unit: u32,
    most: u32,
    file: u32,
}

const WORDS: Kind = Kind { unit: 4, most: 0x40, file: DIGITS_FILE };
const BYTES: Kind = Kind { unit: 1, most: 0x100, file: BUFFER_FILE };

/// The step for `n` (0x15002fa0, the bytes' 0x150030f0): the most at the
/// most and past (kept as the step), else the largest power of two not
/// above it (1 at least).
fn step(arr: u32, n: u32, k: &Kind) -> u32 {
    if n >= k.most {
        wr(arr + 0xC, k.most);
        return k.most;
    }
    let mut a = n;
    while a & a.wrapping_sub(1) != 0 {
        a &= a.wrapping_sub(1);
    }
    a.max(1)
}

/// Room for `m` (0x15002fe0, the bytes' 0x15003070): SMemReAlloc in
/// place (flags 0x10), else SMemAlloc, the old ones copied (as many as
/// there are, `m` at most; none to a null place) and the old freed; the
/// kind's file, line -2.
fn reallocate(cpu: &mut dyn Cpu, arr: u32, m: u32, k: &Kind) {
    let old = rd(arr + 8);
    wr(arr, m);
    let size = m.wrapping_mul(k.unit);
    let p = cpu.call(REALLOC, &[old, size, k.file, u32::MAX - 1, 0x10]);
    wr(arr + 8, p);
    if p != 0 {
        return;
    }
    let p = cpu.call(ALLOC, &[size, k.file, u32::MAX - 1, 0]);
    wr(arr + 8, p);
    if old == 0 {
        return;
    }
    for i in 0..m.min(rd(arr + 4)) {
        let to = rd(arr + 8).wrapping_add(k.unit * i);
        if to != 0 {
            let (from, n) = (old.wrapping_add(k.unit * i), k.unit);
            let v = unsafe { mem::slice(from, n) }.to_vec();
            unsafe { mem::write(to, &v) };
        }
    }
    cpu.call(FREE, &[old, k.file, u32::MAX - 1, 0]);
}

/// Room for `n` (more than there's room for: a multiple of the step).
fn room_for(cpu: &mut dyn Cpu, arr: u32, n: u32, k: &Kind) {
    if n <= rd(arr) {
        return;
    }
    let s = if rd(arr + 0xC) != 0 { rd(arr + 0xC) } else { step(arr, n, k) };
    let rem = n % s;
    reallocate(cpu, arr, if rem != 0 { s - rem + n } else { n }, k);
}

/// The digit `n` past the lowest there (0x150035d0): none yet, room made
/// for it, the new ones 0, as many as up to it.
fn reach(cpu: &mut dyn Cpu, arr: u32, n: u32) {
    let top = rd(arr + 0x10).wrapping_add(n);
    let count = rd(arr + 4);
    if top < count {
        return;
    }
    room_for(cpu, arr, top + 1, &WORDS);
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
        room_for(cpu, b, n, &WORDS);
    }
    wr(b + 4, n);
    low as u64 | (v as u64) << 32
}

fn from_unsigned(c: &mut Call) -> u64 {
    let (b, v) = (c.arg(0), c.arg(1));
    from_unsigned_at(c.cpu, b, v)
}

type Results = Arc<[std::sync::atomic::AtomicU32; 2]>;

/// SMemReAlloc, SMemAlloc and SMemFree jumping to stand-ins noting their
/// calls (which, the place, the size, the rest xored), the first two
/// giving `results`' (SMemFree 0); what they started with.
fn smem_stands(cpu: &mut dyn Cpu, results: &Results) -> Result<Vec<(u32, Vec<u8>)>, String> {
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
    Ok(stands)
}

fn unstand(stands: Vec<(u32, Vec<u8>)>) {
    for (at, kept) in stands {
        unsafe { mem::write(at, &kept) };
    }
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
    let stands = smem_stands(cpu, &results)?;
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
    unstand(stands);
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

/// `SBigToBinaryBuffer(big, out, size, written*)` (#638, 0x150057f0):
/// the number's buffer (+0x158) emptied and its bytes put in it, the
/// lowest first (0x150049a0: as many as the digits from the lowest have,
/// the highest digit's high zeros left out; the buffer grown as the
/// digits are, by bytes), as many of them as fit copied out and how many
/// in `written` (if given). EAX `written`.
fn to_binary_buffer_at(cpu: &mut dyn Cpu, b: u32, out: u32, size: u32, written: u32) -> u32 {
    let buf = b + 0x158;
    wr(buf + 4, 0);
    let mut i = 0u32;
    loop {
        let words = rd(b + 4).wrapping_sub(rd(b + 0x10));
        if i >= words.wrapping_mul(4) {
            break;
        }
        let at = rd(b + 0x10).wrapping_add(i >> 2);
        let d = if at < rd(b + 4) { rd(rd(b + 8).wrapping_add(4 * at)) } else { 0 };
        let v = d >> ((i & 3) * 8);
        if v != 0 || (i >> 2) + 1 < words {
            room_for(cpu, buf, rd(buf + 4).wrapping_add(1), &BYTES);
            let n = rd(buf + 4);
            wr(buf + 4, n.wrapping_add(1));
            unsafe { mem::write(rd(buf + 8).wrapping_add(n), &[v as u8]) };
        }
        i += 1;
    }
    let n = size.min(rd(buf + 4));
    let bytes = unsafe { mem::slice(rd(buf + 8), n) }.to_vec();
    unsafe { mem::write(out, &bytes) };
    if written != 0 {
        wr(written, n);
    }
    written
}

fn to_binary_buffer(c: &mut Call) -> u64 {
    let (b, out, size, written) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3));
    to_binary_buffer_at(c.cpu, b, out, size, written) as u64
}

/// `SBigFromBinary(big, bytes, n)` (#609, 0x15004bc0, by 0x15004810):
/// the digits as many as up to the lowest (room made for them if more;
/// the new ones as they were), then each byte added in at its place
/// past the lowest (its digit reached, 0 at a digit's first byte). EAX
/// as it falls (none, as Storm's).
fn from_binary(c: &mut Call) -> u64 {
    let (b, bytes, n) = (c.arg(0), c.arg(1), c.arg(2));
    let cpu = &mut *c.cpu;
    let low = rd(b + 0x10);
    if low > rd(b + 4) {
        room_for(cpu, b, low, &WORDS);
    }
    wr(b + 4, low);
    for i in 0..n {
        let (w, sh) = (i >> 2, i & 3);
        let byte = unsafe { mem::slice(bytes.wrapping_add(i), 1) }[0] as u32;
        let was = if sh == 0 {
            0
        } else {
            reach(cpu, b, w);
            rd(rd(b + 8).wrapping_add(4 * rd(b + 0x10).wrapping_add(w)))
        };
        reach(cpu, b, w);
        wr(rd(b + 8).wrapping_add(4 * rd(b + 0x10).wrapping_add(w)), (byte << (sh * 8)).wrapping_add(was));
    }
    0
}

/// A number's digits made up in a page: room, how many, their place,
/// the step, the lowest (past them too).
fn made_up(fl: &mut super::softfloat::Floats, page: u32) -> [u32; 5] {
    let max = [0, 1, 2, 3, 5, 8, 0x40, fl.bits() % 0x30][fl.bits() as usize % 8];
    let count = if max == 0 { 0 } else { [0, max, fl.bits() % (max + 1)][fl.bits() as usize % 3] };
    let data = if max == 0 && fl.bits() % 2 == 0 { 0 } else { page + 0x400 + (fl.bits() % 4) * 4 };
    let s = [0, 0, 1, 2, 3, 4, 0x10, 0x40][fl.bits() as usize % 8];
    let low = [0, 0, 0, 1, 2, 5][fl.bits() as usize % 6];
    let low = if data == 0 { 0 } else { low };
    [max, count, data, s, low]
}

/// Storm's and ours on numbers made up in a page (their digits up to 20
/// past the lowest, the high ones' high bytes often 0; the buffer room
/// for none, some, 0x100, steps 0, 1-4, 0x100), sizes 0-0x60, `written`
/// given or not, SMemReAlloc (failing, in place, elsewhere), SMemAlloc
/// and SMemFree stand-ins noting their calls: EAX, the calls, the page.
fn check_to_binary_buffer(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(TO_BINARY_BUFFER.name).ok_or("no original")?;
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let results = Arc::new([std::sync::atomic::AtomicU32::new(0), std::sync::atomic::AtomicU32::new(0)]);
    let stands = smem_stands(cpu, &results)?;
    let ours_at = cpu.thunk(16, Arc::new(to_binary_buffer)).map_err(|e| e.to_string())?;
    let mut fl = super::softfloat::Floats(0x5EED_0638_0000_0001);
    let n = 10_000;
    let mut r = Ok(n);
    for i in 0..n {
        let b = page + 0x1000 + (fl.bits() % 8) * 4;
        let low = [0, 0, 1, 3][fl.bits() as usize % 4];
        let count = low + [fl.bits() % 9, fl.bits() % 0x15][fl.bits() as usize % 2];
        let data = page + 0x400 + (fl.bits() % 4) * 4;
        let digits: Vec<u32> = (0..count)
            .map(|_| {
                let v = fl.bits();
                [v, v & 0xFFFFFF, v & 0xFFFF, v & 0xFF, 0][fl.bits() as usize % 5]
            })
            .collect();
        let room = [0, 1, 4, 7, 0x20, 0x100][fl.bits() as usize % 6];
        let had = if room == 0 { 0 } else { fl.bits() % (room + 1) };
        let bdata = if room == 0 && fl.bits() % 2 == 0 { 0 } else { page + 0x600 + fl.bits() % 0x10 };
        let bstep = [0, 0, 1, 2, 3, 4, 0x100][fl.bits() as usize % 7];
        let out = page + 0x800 + fl.bits() % 0x10;
        let size = [0, 1, 4, 0x60, fl.bits() % 0x61][fl.bits() as usize % 5];
        let written = if fl.bits() % 4 == 0 { 0 } else { page + 0xF00 + (fl.bits() % 8) * 4 };
        let bytes: Vec<u8> = (0..0x2000).map(|_| fl.bits() as u8).collect();
        results[0].store([0, bdata, page + 0x900][fl.bits() as usize % 3], std::sync::atomic::Ordering::Relaxed);
        results[1].store(page + 0xA00 + fl.bits() % 0x10, std::sync::atomic::Ordering::Relaxed);
        let run = |cpu: &mut dyn Cpu, f: u32| {
            unsafe { mem::write(page, &bytes) };
            for (o, x) in [(4, count), (8, data), (0x10, low), (0x158, room), (0x15C, had), (0x160, bdata), (0x164, bstep)] {
                wr(b + o, x);
            }
            for (k, &d) in digits.iter().enumerate() {
                wr(data + 4 * k as u32, d);
            }
            let e = cpu.call(f, &[b, out, size, written]);
            (e, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())), unsafe { mem::slice(page, 0x2000) }.to_vec())
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        if theirs != ours {
            let at = theirs.2.iter().zip(&ours.2).position(|(x, y)| x != y);
            r = Err(format!("case {i}: SBigToBinaryBuffer ({count} digits, the lowest {low}, buffer room {room} had {had} step {bstep}, size {size}): Storm's {:#x} {:x?}, ours {:#x} {:x?}; the page differs at {at:x?}", theirs.0, theirs.1, ours.0, ours.1));
            break;
        }
    }
    mem::unmap(page);
    unstand(stands);
    r
}

pub const TO_BINARY_BUFFER: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigToBinaryBuffer",
    at: 0x1500_57F0,
    starts: &[0x53, 0x56, 0x8B, 0x74, 0x24, 0x0C, 0x57, 0x8D, 0x9E, 0x58, 0x01, 0x00, 0x00],
    pop: 16,
    handler: to_binary_buffer,
    check: Some(check_to_binary_buffer),
};

/// Storm's and ours on numbers made up in a page (as SBigFromUnsigned's,
/// the lowest past the digits too), 0-24 bytes of anything, the SMem
/// stand-ins: the calls and the page (EAX not: Storm's falls as it may).
fn check_from_binary(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(FROM_BINARY.name).ok_or("no original")?;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let results = Arc::new([std::sync::atomic::AtomicU32::new(0), std::sync::atomic::AtomicU32::new(0)]);
    let stands = smem_stands(cpu, &results)?;
    let ours_at = cpu.thunk(12, Arc::new(from_binary)).map_err(|e| e.to_string())?;
    let mut fl = super::softfloat::Floats(0x5EED_0609_0000_0001);
    let n = 10_000;
    let mut r = Ok(n);
    for i in 0..n {
        let b = page + 0x40 + (fl.bits() % 8) * 4;
        let [max, count, data, s, low] = made_up(&mut fl, page);
        let len = [0, 1, 3, 4, 5, 8, 24, fl.bits() % 25][fl.bits() as usize % 8];
        let from = page + 0xC00 + fl.bits() % 0x10;
        let bytes: Vec<u8> = (0..0x1000).map(|_| fl.bits() as u8).collect();
        results[0].store([0, data, page + 0x900][fl.bits() as usize % 3], std::sync::atomic::Ordering::Relaxed);
        results[1].store(page + 0xA00 + (fl.bits() % 8) * 4, std::sync::atomic::Ordering::Relaxed);
        let run = |cpu: &mut dyn Cpu, f: u32| {
            unsafe { mem::write(page, &bytes) };
            for (o, x) in [(0, max), (4, count), (8, data), (0xC, s), (0x10, low)] {
                wr(b + o, x);
            }
            cpu.call(f, &[b, from, len]);
            (SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())), unsafe { mem::slice(page, 0x1000) }.to_vec())
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        if theirs != ours {
            let at = theirs.1.iter().zip(&ours.1).position(|(x, y)| x != y);
            r = Err(format!("case {i}: SBigFromBinary (room {max}, {count} digits, data {data:#x}, step {s}, lowest {low}, {len} bytes): Storm's {:x?}, ours {:x?}; the page differs at {at:x?}", theirs.0, ours.0));
            break;
        }
    }
    mem::unmap(page);
    unstand(stands);
    r
}

pub const FROM_BINARY: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigFromBinary",
    at: 0x1500_4BC0,
    starts: &[0x8B, 0x44, 0x24, 0x0C, 0x8B, 0x4C, 0x24, 0x08, 0x57],
    pop: 12,
    handler: from_binary,
    check: Some(check_from_binary),
};

// SBig's arithmetic under SBigPowMod, as Storm's: each array read and
// written where and when Storm's code does (a number may be another
// one given, or the result's), the digits grown by `reach` and
// `set_count`. A number's temporaries: 16 at +0x14 (0x14 bytes each),
// how many are in use at +0x154 (the temporaries' +0x140).

fn get(x: u32, i: u32) -> u32 {
    rd(rd(x + 8).wrapping_add(i.wrapping_mul(4)))
}

fn put(x: u32, i: u32, v: u32) {
    wr(rd(x + 8).wrapping_add(i.wrapping_mul(4)), v)
}

/// The digit at `i` (where the lowest is counted in), 0 past them.
fn word(x: u32, i: u32) -> u32 {
    if i < rd(x + 4) { get(x, i) } else { 0 }
}

/// The digit `i` past the lowest (0x15003220).
fn digit(x: u32, i: u32) -> u32 {
    word(x, rd(x + 0x10).wrapping_add(i))
}

fn low(x: u32) -> u32 {
    rd(x + 0x10)
}

/// The digits as many as `n` (0x15003660's): room made if more, the new
/// ones as they were.
fn set_count(cpu: &mut dyn Cpu, x: u32, n: u32) {
    if rd(x + 4) < n {
        room_for(cpu, x, n, &WORDS);
    }
    wr(x + 4, n);
}

/// The high 0 digits left out (0x150036b0), down to the lowest.
fn trim(cpu: &mut dyn Cpu, x: u32) {
    while rd(x + 4) != low(x) {
        let c = rd(x + 4);
        let top = if c == 0 { 0 } else { rd(x + 8).wrapping_add(4 * c).wrapping_sub(4) };
        if rd(top) != 0 {
            return;
        }
        set_count(cpu, x, c.wrapping_sub(1));
    }
}

/// 1 (0x150040a0): the digits up to the lowest, it 1.
fn set_one(cpu: &mut dyn Cpu, x: u32) {
    set_count(cpu, x, low(x).wrapping_add(1));
    reach(cpu, x, 0);
    put(x, low(x), 1);
}

/// `n` digits from `from` (0x15003130): room for exactly them
/// (SMemReAlloc, flags 0, unless there's none and none wanted), copied
/// (none to a null place).
fn assign(cpu: &mut dyn Cpu, x: u32, n: u32, from: u32) {
    wr(x, n);
    if rd(x + 8) != 0 || n != 0 {
        let p = cpu.call(REALLOC, &[rd(x + 8), n.wrapping_mul(4), DIGITS_FILE, u32::MAX - 1, 0]);
        wr(x + 8, p);
    }
    for i in 0..n {
        let to = rd(x + 8).wrapping_add(4 * i);
        if to != 0 {
            wr(to, rd(from.wrapping_add(4 * i)));
        }
    }
    wr(x + 4, n);
}

/// A temporary taken: the next of `t`'s.
fn take(t: u32) -> u32 {
    let n = rd(t + 0x140);
    wr(t + 0x140, n.wrapping_add(1));
    t.wrapping_add(n.wrapping_mul(0x14))
}

fn give_back(t: u32, n: u32) {
    wr(t + 0x140, rd(t + 0x140).wrapping_sub(n));
}

/// A result made in a temporary put where it was wanted.
fn settle(cpu: &mut dyn Cpu, d: u32, this: u32, t: u32) {
    if d != this {
        assign(cpu, d, rd(this + 4), rd(this + 8));
        wr(d + 0xC, rd(this + 0xC));
        wr(d + 0x10, low(this));
        give_back(t, 1);
    }
}

/// `d = a * b` (0x15005a70), in a temporary when `d` is one of them.
fn mul(cpu: &mut dyn Cpu, d: u32, a: u32, b: u32, t: u32) {
    let this = if d == a || d == b { take(t) } else { d };
    set_count(cpu, this, low(this));
    let mut i = 0u32;
    if low(a) < rd(a + 4) {
        loop {
            let mut carry = 0u32;
            let mut j = 0u32;
            if low(b) < rd(b + 4) {
                loop {
                    let bj = word(b, low(b).wrapping_add(j));
                    let k = i.wrapping_add(j);
                    reach(cpu, this, k);
                    let at = low(this).wrapping_add(k);
                    let ai = digit(a, i);
                    let v = ai as u64 * bj as u64 + get(this, at) as u64 + carry as u64;
                    carry = (v >> 32) as u32;
                    reach(cpu, this, k);
                    put(this, low(this).wrapping_add(k), v as u32);
                    j = j.wrapping_add(1);
                    if j.wrapping_add(low(b)) >= rd(b + 4) {
                        break;
                    }
                }
            }
            let k = j.wrapping_add(i);
            reach(cpu, this, k);
            put(this, low(this).wrapping_add(k), carry);
            i = i.wrapping_add(1);
            if low(a).wrapping_add(i) >= rd(a + 4) {
                break;
            }
        }
    }
    settle(cpu, d, this, t);
}

/// `d = a * a` (0x15006290): each product of two digits once, doubled
/// by adding it twice into a carry of 64 bits.
fn square(cpu: &mut dyn Cpu, d: u32, a: u32, t: u32) {
    let this = if d == a { take(t) } else { d };
    set_count(cpu, this, low(this));
    let mut i = 0u32;
    if low(a) < rd(a + 4) {
        loop {
            let mut c = 0u64;
            let mut j = 0u32;
            loop {
                let aj = word(a, low(a).wrapping_add(j));
                let ai = digit(a, i);
                let k = j.wrapping_add(i);
                reach(cpu, this, k);
                let p = ai as u64 * aj as u64;
                let u2 = (get(this, low(this).wrapping_add(k)) as u64).wrapping_add(p);
                if j < i {
                    c = c.wrapping_add(p);
                }
                let u3 = c.wrapping_add(u2);
                c = ((u3 < u2) as u64) << 32 | u3 >> 32;
                reach(cpu, this, k);
                put(this, low(this).wrapping_add(k), u3 as u32);
                j = j.wrapping_add(1);
                if j > i {
                    break;
                }
            }
            let k = j.wrapping_add(i);
            reach(cpu, this, k);
            put(this, low(this).wrapping_add(k), c as u32);
            i = i.wrapping_add(1);
            if rd(a + 4) <= low(a).wrapping_add(i) {
                break;
            }
        }
    }
    settle(cpu, d, this, t);
}

/// -1, 0, 1 as `a` is below, the same as, above `b` (0x15003260).
fn compare(a: u32, b: u32) -> i32 {
    let bc = rd(b + 4);
    let (mut ai, mut bi) = (low(a), low(b));
    let mut r = 0;
    loop {
        let x = if ai < rd(a + 4) {
            get(a, ai)
        } else {
            if bc <= bi {
                return r;
            }
            0
        };
        let y = if bi < bc { get(b, bi) } else { 0 };
        if x != y {
            r = if y < x { 1 } else { -1 };
        }
        ai = ai.wrapping_add(1);
        bi = bi.wrapping_add(1);
    }
}

/// The highest bit set (0x15003320), 0 when none.
fn top_bit(x: u32) -> u32 {
    let mut w = rd(x + 4).wrapping_sub(low(x));
    if w != 0 {
        let mut at = low(x).wrapping_add(w);
        loop {
            at = at.wrapping_sub(1);
            w = w.wrapping_sub(1);
            if at < rd(x + 4) && get(x, at) != 0 {
                let mut mask = 0x8000_0000u32;
                let mut b = 32u32;
                loop {
                    b -= 1;
                    if mask & digit(x, w) != 0 {
                        return w.wrapping_mul(32).wrapping_add(b);
                    }
                    mask >>= 1;
                    if b == 0 {
                        break;
                    }
                }
            }
            if w == 0 {
                break;
            }
        }
    }
    0
}

/// `d = s << sh` (0x15004100, d in EDI, sh in EAX), from the top.
fn shl(cpu: &mut dyn Cpu, d: u32, s: u32, sh: u32) {
    let (ws, b) = (sh >> 5, sh & 31);
    let n = rd(s + 4).wrapping_sub(low(s)).wrapping_add(1).wrapping_add(ws);
    if n != 0 {
        let mut k = n.wrapping_sub(ws);
        let mut j = n;
        loop {
            j = j.wrapping_sub(1);
            let k5 = k.wrapping_sub(1);
            let mut v = 0u32;
            if ws <= j {
                v = word(s, low(s).wrapping_add(k5)) << b;
                if ws < j && b != 0 {
                    let u = if k.wrapping_sub(2).wrapping_add(low(s)) < rd(s + 4) { rd(rd(s + 8).wrapping_add(k5.wrapping_add(low(s)).wrapping_mul(4)).wrapping_sub(4)) } else { 0 };
                    v = v.wrapping_add(u >> (32 - b));
                }
            }
            reach(cpu, d, j);
            put(d, low(d).wrapping_add(j), v);
            if j == 0 {
                break;
            }
            k = k5;
        }
    }
    set_count(cpu, d, low(d).wrapping_add(n));
    trim(cpu, d);
}

/// `d = s >> sh` (0x150042b0, s in EBX, sh in EAX), from the bottom.
fn shr(cpu: &mut dyn Cpu, d: u32, s: u32, sh: u32) {
    let (ws, b) = (sh >> 5, sh & 31);
    let mut i = 0u32;
    while low(s).wrapping_add(i).wrapping_add(ws) < rd(s + 4) {
        let (lo, cnt) = (low(s), rd(s + 4));
        let at = lo.wrapping_add(i).wrapping_add(ws);
        let mut v = if at < cnt { get(s, at) } else { 0 } >> b;
        if b != 0 {
            let at = lo.wrapping_add(i).wrapping_add(1).wrapping_add(ws);
            let u = if at < cnt { get(s, at) } else { 0 };
            v = v.wrapping_add(u << (32 - b));
        }
        reach(cpu, d, i);
        put(d, low(d).wrapping_add(i), v);
        i = i.wrapping_add(1);
    }
    set_count(cpu, d, low(d).wrapping_add(i));
}

/// `d = s * m` for a digit (0x15003cc0, d in ESI).
fn mul_digit(cpu: &mut dyn Cpu, d: u32, s: u32, m: u32) {
    let mut carry = 0u32;
    let mut i = 0u32;
    while carry != 0 || low(s).wrapping_add(i) < rd(s + 4) {
        let p = word(s, low(s).wrapping_add(i)) as u64 * m as u64;
        reach(cpu, d, i);
        let v = p.wrapping_add(carry as u64);
        carry = (v >> 32) as u32;
        put(d, low(d).wrapping_add(i), v as u32);
        i = i.wrapping_add(1);
    }
    set_count(cpu, d, low(d).wrapping_add(i));
}

/// `d = a - b` (0x15004450, d in EDI), the borrow signed of 64 bits,
/// up to the longer.
fn sub(cpu: &mut dyn Cpu, d: u32, a: u32, b: u32) {
    let mut i = 0u32;
    let mut acc = 0i64;
    loop {
        let at = low(a).wrapping_add(i);
        let x = if at < rd(a + 4) {
            get(a, at)
        } else {
            if rd(b + 4) <= low(b).wrapping_add(i) {
                set_count(cpu, d, low(d).wrapping_add(i));
                return;
            }
            0
        };
        let y = word(b, low(b).wrapping_add(i));
        let sum = acc.wrapping_add(x as i64 - y as i64);
        acc = sum >> 32;
        reach(cpu, d, i);
        put(d, low(d).wrapping_add(i), sum as u32);
        i = i.wrapping_add(1);
    }
}

/// `d = a + b` (0x15003880, `d` in ESI): digit by digit with the carry
/// while either has one or a carry is left, `d`'s reached (new ones 0)
/// for each; its digits then as many as were made (fewer too).
fn add(cpu: &mut dyn Cpu, d: u32, a: u32, b: u32) {
    let mut i = 0u32;
    let mut carry = 0u64;
    loop {
        let (at, bt) = (low(a).wrapping_add(i), low(b).wrapping_add(i));
        if carry == 0 && at >= rd(a + 4) && bt >= rd(b + 4) {
            set_count(cpu, d, low(d).wrapping_add(i));
            return;
        }
        let sum = word(a, at) as u64 + word(b, bt) as u64 + carry;
        reach(cpu, d, i);
        put(d, low(d).wrapping_add(i), sum as u32);
        carry = sum >> 32;
        i = i.wrapping_add(1);
    }
}

/// `q = dd / d` for a digit (0x15003b50, q in ESI), the remainder at
/// `out`.
fn short_div(cpu: &mut dyn Cpu, q: u32, out: u32, dd: u32, d: u32) -> u32 {
    let n = rd(dd + 4).wrapping_sub(low(dd));
    set_count(cpu, q, n.wrapping_add(low(q)));
    let mut rem = 0u32;
    let mut w = n;
    while w != 0 {
        w -= 1;
        let x = word(dd, low(dd).wrapping_add(w));
        let v = (rem as u64) << 32 | x as u64;
        reach(cpu, q, w);
        put(q, low(q).wrapping_add(w), (v / d as u64) as u32);
        rem = (v % d as u64) as u32;
    }
    trim(cpu, q);
    if out != 0 {
        wr(out, rem);
    }
    rem
}

/// `q = dd / dv`, `r` the remainder (0x15004f60, dd in EAX): the long
/// division of Knuth's, both shifted for the divisor's top bit to be
/// set, each digit of the quotient guessed by the top two over the
/// divisor's top + 1 and made right by subtracting.
fn div(cpu: &mut dyn Cpu, q: u32, r: u32, dv: u32, t: u32, dd: u32) {
    trim(cpu, dd);
    trim(cpu, dv);
    let words = rd(dv + 4).wrapping_sub(low(dv));
    let dw = rd(dd + 4).wrapping_sub(low(dd));
    if words > dw {
        if r != dd {
            assign(cpu, r, rd(dd + 4), rd(dd + 8));
        }
        wr(r + 0xC, rd(dd + 0xC));
        wr(r + 0x10, low(dd));
        set_count(cpu, q, low(q));
        return;
    }
    if words <= 1 {
        let d = word(dv, low(dv));
        reach(cpu, r, 0);
        let out = rd(r + 8).wrapping_add(4 * low(r));
        short_div(cpu, q, out, dd, d);
        set_count(cpu, r, low(r).wrapping_add(1));
        return;
    }
    let (t0, t1, t2) = (take(t), take(t), take(t));
    let sh = 31 - (top_bit(dv) & 31);
    shl(cpu, t0, dd, sh);
    shl(cpu, t1, dv, sh);
    reach(cpu, t1, words - 1);
    let top = get(t1, low(t1).wrapping_add(words - 1)).wrapping_add(1);
    let mut i = dw.wrapping_sub(words).wrapping_add(1);
    set_count(cpu, q, low(q).wrapping_add(i));
    while i != 0 {
        i -= 1;
        wr(q + 0x10, i);
        if i != 0 {
            reach(cpu, q, u32::MAX);
        }
        wr(t0 + 0x10, i);
        if i != 0 {
            reach(cpu, t0, u32::MAX);
        }
        reach(cpu, t0, words);
        let p = rd(t0 + 8).wrapping_add(4 * low(t0).wrapping_add(words));
        if top == 0 {
            reach(cpu, q, 0);
            put(q, low(q), rd(p));
        } else {
            reach(cpu, t0, words - 1);
            let lo = get(t0, low(t0).wrapping_add(words - 1));
            let v = ((rd(p) as u64) << 32).wrapping_add(lo as u64);
            reach(cpu, q, 0);
            put(q, low(q), (v / top as u64) as u32);
        }
        reach(cpu, q, 0);
        if get(q, low(q)) != 0 {
            reach(cpu, q, 0);
            let qd = get(q, low(q));
            mul_digit(cpu, t2, t1, qd);
            sub(cpu, t0, t0, t2);
        }
        loop {
            reach(cpu, t0, words);
            if get(t0, low(t0).wrapping_add(words)) == 0 && compare(t0, t1) < 0 {
                break;
            }
            reach(cpu, q, 0);
            put(q, low(q), get(q, low(q)).wrapping_add(1));
            sub(cpu, t0, t0, t1);
        }
    }
    shr(cpu, r, t0, sh);
    trim(cpu, r);
    give_back(t, 3);
}

/// `SBigPowMod(d, base, exp, mod)` (#628, 0x15006b90, by 0x15006910 on
/// d's temporaries): `base ^ exp % mod` by two bits of `exp` at a time
/// from the top (the top digit's high zero pairs left out), with base,
/// base², base³ (each % mod) to multiply by; 1 for an `exp` of none. In
/// a temporary when `d` is one of the others. EAX as it falls (none, as
/// Storm's).
fn pow_mod_at(cpu: &mut dyn Cpu, d: u32, base: u32, exp: u32, m: u32, t: u32) {
    trim(cpu, exp);
    if rd(exp + 4) == low(exp) {
        set_one(cpu, d);
        return;
    }
    let (t0, t1, t2) = (take(t), take(t), take(t));
    let acc = if d == base || d == exp || d == m { take(t) } else { d };
    let sq = take(t);
    mul(cpu, sq, base, base, t);
    div(cpu, sq, t1, m, t, sq);
    mul(cpu, sq, t1, base, t);
    div(cpu, sq, t2, m, t, sq);
    give_back(t, 1);
    let table = [0, base, t1, t2];
    set_one(cpu, acc);
    let mut w = rd(exp + 4).wrapping_sub(low(exp));
    if w != 0 {
        let mut left = w.wrapping_add(1);
        loop {
            left = left.wrapping_sub(1);
            w = w.wrapping_sub(1);
            let mut e = word(exp, low(exp).wrapping_add(w));
            let mut bits = 0x20u32;
            let mut none = false;
            if left == rd(exp + 4).wrapping_sub(low(exp)) && e & 0xC000_0000 == 0 {
                loop {
                    e = e.wrapping_mul(4);
                    bits = bits.wrapping_sub(2);
                    if e & 0xC000_0000 != 0 {
                        break;
                    }
                }
                none = bits == 0;
            }
            if !none {
                let mut rounds = (bits.wrapping_sub(1) >> 1).wrapping_add(1);
                loop {
                    square(cpu, acc, acc, t);
                    div(cpu, t0, acc, m, t, acc);
                    square(cpu, acc, acc, t);
                    div(cpu, t0, acc, m, t, acc);
                    let k = (e >> 30) as usize;
                    if k != 0 {
                        let y = take(t);
                        mul(cpu, y, acc, table[k], t);
                        div(cpu, y, acc, m, t, y);
                        give_back(t, 1);
                    }
                    e = e.wrapping_mul(4);
                    rounds = rounds.wrapping_sub(1);
                    if rounds == 0 {
                        break;
                    }
                }
            }
            if w == 0 {
                break;
            }
        }
    }
    settle(cpu, d, acc, t);
    give_back(t, 3);
}

/// `d = s - v` for a digit (0x15004390, d in EBX): from the lowest while
/// `s` has digits, the borrow signed of 64 bits (left over at the end).
fn sub_digit(cpu: &mut dyn Cpu, d: u32, s: u32, v: u32) {
    let mut acc = (v as i64).wrapping_neg();
    let mut i = 0u32;
    while low(s).wrapping_add(i) < rd(s + 4) {
        let sum = acc.wrapping_add(get(s, low(s).wrapping_add(i)) as i64);
        acc = sum >> 32;
        reach(cpu, d, i);
        put(d, low(d).wrapping_add(i), sum as u32);
        i = i.wrapping_add(1);
    }
    set_count(cpu, d, low(d).wrapping_add(i));
}

/// The lowest bit set (0x150033b0), 0 when none.
fn low_bit(x: u32) -> u32 {
    let n = rd(x + 4).wrapping_sub(low(x));
    let mut b = 0u32;
    while b < n {
        let at = low(x).wrapping_add(b);
        if at < rd(x + 4) && get(x, at) != 0 {
            for bit in 0..32 {
                if digit(x, b) & (1 << bit) != 0 {
                    return b.wrapping_mul(32).wrapping_add(bit);
                }
            }
        }
        b = b.wrapping_add(1);
    }
    0
}

/// Whether it's one digit, 1.
fn is_one(x: u32) -> bool {
    rd(x + 4).wrapping_sub(low(x)) == 1 && low(x) < rd(x + 4) && get(x, low(x)) == 1
}

/// One digit, `v` (inlined: the lowest reached, it `v`, the digits up to it).
fn set_digit(cpu: &mut dyn Cpu, x: u32, v: u32) {
    reach(cpu, x, 0);
    put(x, low(x), v);
    set_count(cpu, x, low(x).wrapping_add(1));
}

/// The primes Storm tries: 2, then the 171 odd ones to 1021.
const PRIMES: u32 = 0x1504_1BA4;

/// Whether `n` is prime (0x15006bc0, on `t`'s temporaries, 4 taken): odd
/// and none of the 171 odd primes divides it (or it's one of them); then
/// (whatever came) n - 1 = 2^s * b; Miller-Rabin's rounds with the odd
/// primes 3 to 17 below it; a Fermat's with 2 (2^n mod n = 2).
fn is_prime_at(cpu: &mut dyn Cpu, n: u32, t: u32) -> u32 {
    let k = rd(t + 0x140);
    let at = |i: u32| t.wrapping_add(k.wrapping_add(i).wrapping_mul(0x14));
    let (a, b, c, dd) = (at(0), at(1), at(2), at(3));
    wr(t + 0x140, k.wrapping_add(4));
    let mut ok = 1u32;
    trim(cpu, n);
    trim(cpu, n);
    if rd(n + 4) == low(n) || word(n, low(n)) & 1 == 0 {
        ok = 0;
    }
    let mut i = 0;
    while ok != 0 && i < 171 {
        let p = rd(PRIMES + 4 + 4 * i);
        if short_div(cpu, c, 0, n, p) == 0 {
            trim(cpu, c);
            if !is_one(c) {
                ok = 0;
            }
        }
        i += 1;
    }
    sub_digit(cpu, a, n, 1);
    if b != a {
        assign(cpu, b, rd(a + 4), rd(a + 8));
    }
    wr(b + 0xC, rd(a + 0xC));
    wr(b + 0x10, low(a));
    let s = low_bit(b);
    if s != 0 {
        shr(cpu, b, b, s);
    }
    if ok != 0 {
        for j in 0..6 {
            set_digit(cpu, dd, rd(PRIMES + 4 + 4 * j));
            if compare(dd, n) >= 0 {
                break;
            }
            pow_mod_at(cpu, c, dd, b, n, t);
            trim(cpu, c);
            if !is_one(c) && compare(c, a) != 0 {
                let mut r = 0u32;
                loop {
                    r = r.wrapping_add(1);
                    if r == s {
                        ok = 0;
                        break;
                    }
                    let e = take(t);
                    mul(cpu, e, c, c, t);
                    div(cpu, e, c, n, t, e);
                    give_back(t, 1);
                    trim(cpu, c);
                    if is_one(c) {
                        ok = 0;
                        break;
                    }
                    if compare(c, a) == 0 {
                        break;
                    }
                }
            }
            if ok == 0 {
                break;
            }
        }
    }
    if ok != 0 {
        set_digit(cpu, dd, rd(PRIMES));
        pow_mod_at(cpu, c, dd, n, n, t);
        if compare(c, dd) != 0 {
            ok = 0;
        }
    }
    give_back(t, 4);
    ok
}

/// `SBigIsPrime(n)` (#619, 0x15007100): on its own temporaries.
fn is_prime_r(c: &mut Call) -> u64 {
    let n = c.arg(0);
    is_prime_at(c.cpu, n, n.wrapping_add(0x14)) as u64
}

fn check_is_prime(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_big(cpu, Op::IsPrime)
}

pub const IS_PRIME: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigIsPrime",
    at: 0x1500_7100,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0x8D, 0x48, 0x14, 0x51, 0x50, 0xE8],
    pop: 4,
    handler: is_prime_r,
    check: Some(check_is_prime),
};

fn pow_mod(c: &mut Call) -> u64 {
    let (d, base, exp, m) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3));
    pow_mod_at(c.cpu, d, base, exp, m, d + 0x14);
    0
}

/// A heap the SMem stand-ins give from, the same each run: blocks past
/// each other, each with some room past its size (by the seed); in
/// place while that room lasts, else moved (SMemReAlloc's flags 0x10:
/// refused); none past the end.
#[derive(Clone)]
struct Heap {
    top: u32,
    end: u32,
    seed: u32,
    blocks: std::collections::HashMap<u32, (u32, u32)>,
}

impl Heap {
    fn alloc(&mut self, size: u32) -> u32 {
        let cap = (size.wrapping_add(((size ^ self.seed) % 3) * 4).wrapping_add(7)) & !7;
        let cap = cap.max(8);
        if cap > self.end - self.top {
            return 0;
        }
        let p = self.top;
        self.top += cap;
        self.blocks.insert(p, (size, cap));
        p
    }

    fn realloc(&mut self, old: u32, size: u32, flags: u32) -> u32 {
        let Some(&(had, cap)) = self.blocks.get(&old) else {
            return if old == 0 && flags & 0x10 == 0 { self.alloc(size) } else { 0 };
        };
        if size <= cap {
            self.blocks.insert(old, (size, cap));
            return old;
        }
        if flags & 0x10 != 0 {
            return 0;
        }
        let p = self.alloc(size);
        if p != 0 {
            let v = unsafe { mem::slice(old, had.min(size)) }.to_vec();
            unsafe { mem::write(p, &v) };
            self.blocks.remove(&old);
        }
        p
    }
}

/// Storm's and ours on numbers made up in a region: `d`'s temporaries
/// (none, or with digits of their own; 0-2 in use), base 0-8 digits, exp
/// 0-3 (its top digit often small), mod 1-6 (the lowest not 0), each
/// with its lowest at 0 or 1, high 0 digits sometimes, room past them;
/// `d` sometimes one of them, base sometimes exp or a multiple of mod. SMemReAlloc,
/// SMemAlloc and SMemFree stand-ins giving from a heap of the region
/// and noting their calls: the calls, the region, the heap's top.
fn check_pow_mod(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_big(cpu, Op::PowMod)
}

/// The SBig functions checked on numbers made up in a region.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Op {
    PowMod,
    Mul,
    Compare,
    Add,
    Sub,
    Mod,
    Div,
    Shl,
    IsPrime,
}

/// Storm's and ours (`op`) on numbers made up in a region (as
/// check_pow_mod's): SBigMul's `d`, `a`, `b` (0-8 digits; `d` sometimes
/// one of them, `a` sometimes `b`), SBigCompare's `a`, `b` (0-6 digits,
/// often the same digits at another lowest or with high 0 digits, or
/// one digit off; sometimes one number), SBigAdd's as SBigMul's (all of
/// a number's digits 0xffffffff at times, carries all the way up),
/// SBigSub's as SBigAdd's (`b` above `a` too: the borrow left over; all
/// of a number's digits 0 or 0xffffffff, borrows all the way up): what's
/// returned too.
fn check_big(cpu: &mut dyn Cpu, op: Op) -> Result<usize, String> {
    use std::sync::Mutex;
    let (name, pop, ours): (&str, u16, fn(&mut Call) -> u64) = match op {
        Op::PowMod => (POW_MOD.name, 16, pow_mod),
        Op::Mul => (MUL.name, 12, mul_r),
        Op::Compare => (COMPARE.name, 8, compare_r),
        Op::Add => (ADD.name, 12, add_r),
        Op::Sub => (SUB.name, 12, sub_r),
        Op::Mod => (MOD.name, 12, mod_r),
        Op::Div => (DIV.name, 12, div_r),
        Op::Shl => (SHL.name, 12, shl_r),
        Op::IsPrime => (IS_PRIME.name, 4, is_prime_r),
    };
    let original = super::original_of(name).ok_or("no original")?;
    const SIZE: u32 = 0x10_0000;
    let region = mem::map(0, SIZE, false).map_err(|e| e.to_string())?;
    let heap = Arc::new(Mutex::new(Heap { top: 0, end: 0, seed: 0, blocks: Default::default() }));
    let mut stands = Vec::new();
    for (k, &(at, pop)) in [(REALLOC, 20u16), (ALLOC, 16), (FREE, 16)].iter().enumerate() {
        let h = heap.clone();
        let t = cpu
            .thunk(pop, Arc::new(move |c: &mut Call| {
                let mut h = h.lock().unwrap();
                let r = match k {
                    0 => h.realloc(c.arg(0), c.arg(1), c.arg(4)),
                    1 => h.alloc(c.arg(0)),
                    _ => {
                        h.blocks.remove(&c.arg(0));
                        0
                    }
                };
                SEEN.with(|s| s.borrow_mut().push([k as u32, c.arg(0), c.arg(1), c.arg(2) ^ c.arg(3).rotate_left(8) ^ if k == 0 { c.arg(4).rotate_left(16) } else { 0 }]));
                r as u64
            }))
            .map_err(|e| e.to_string())?;
        let mut j = [0xE9, 0, 0, 0, 0];
        j[1..].copy_from_slice(&t.wrapping_sub(at + 5).to_le_bytes());
        let kept: Vec<u8> = unsafe { mem::slice(at, 5) }.to_vec();
        unsafe { mem::write(at, &j) };
        stands.push((at, kept));
    }
    let ours_at = cpu.thunk(pop, Arc::new(ours)).map_err(|e| e.to_string())?;
    let mut fl = super::softfloat::Floats(match op {
        Op::PowMod => 0x5EED_0628_0000_0001,
        Op::Mul => 0x5EED_0622_0000_0001,
        Op::Compare => 0x5EED_0603_0000_0001,
        Op::Add => 0x5EED_0601_0000_0001,
        Op::Sub => 0x5EED_0636_0000_0001,
        Op::Mod => 0x5EED_0621_0000_0001,
        Op::Div => 0x5EED_0607_0000_0001,
        Op::Shl => 0x5EED_0633_0000_0001,
        Op::IsPrime => 0x5EED_0619_0000_0001,
    });
    let n = match op {
        Op::PowMod => 2000,
        Op::IsPrime => 3000,
        _ => 20_000,
    };
    let mut r = Ok(n);
    let d = region + 0x100;
    let others = [region + 0x300, region + 0x320, region + 0x340];
    for i in 0..n {
        let mut h = Heap { top: region + 0x1000, end: region + SIZE, seed: fl.bits(), blocks: Default::default() };
        let bytes: Vec<u8> = (0..0x2000).map(|_| fl.bits() as u8).collect();
        unsafe { mem::write(region, &bytes) };
        // A number at `x`: `words` digits (`top` the highest's mask), its
        // lowest at `lo`, room past them.
        let number = |fl: &mut super::softfloat::Floats, h: &mut Heap, x: u32, words: u32, lo: u32, top: u32| -> Vec<u32> {
            let count = lo + words;
            let room = count + [0, 0, 1, 3][fl.bits() as usize % 4];
            let data = if room == 0 { 0 } else { h.alloc(room * 4) };
            let mut ds: Vec<u32> = (0..words).map(|_| fl.bits()).collect();
            if let Some(t) = ds.last_mut() {
                *t &= top;
            }
            for (k, &v) in ds.iter().enumerate() {
                wr(data + 4 * (lo + k as u32), v);
            }
            for (o, v) in [(0, room), (4, count), (8, data), (0xC, [0, 0, 1, 4, 0x40][fl.bits() as usize % 5]), (0x10, lo)] {
                wr(x + o, v);
            }
            ds
        };
        for k in 0..16 {
            let tk = d + 0x14 + 0x14 * k;
            if fl.bits() % 3 == 0 {
                for o in (0..0x14).step_by(4) {
                    wr(tk + o, 0);
                }
            } else {
                let w = fl.bits() % 10;
                number(&mut fl, &mut h, tk, w, 0, u32::MAX);
            }
        }
        wr(d + 0x154, [0, 0, 0, 1, 2][fl.bits() as usize % 5]);
        let lo = |fl: &mut super::softfloat::Floats| [0, 0, 0, 1][fl.bits() as usize % 4];
        let mut args: Vec<u32> = match op {
            Op::PowMod => Vec::new(),
            Op::Mul | Op::Add | Op::Sub | Op::Mod | Op::Div => {
                let alias = fl.bits() % 8;
                let a = if alias == 0 { d } else { others[0] };
                let b = if alias == 1 { d } else if alias == 2 { a } else { others[1] };
                let (w, l, top) = (fl.bits() % 9, lo(&mut fl), [u32::MAX, 0, 1][fl.bits() as usize % 3]);
                number(&mut fl, &mut h, a, w, l, top);
                if b != a {
                    let (w, l, top) = (fl.bits() % 9, lo(&mut fl), [u32::MAX, 0, 1][fl.bits() as usize % 3]);
                    number(&mut fl, &mut h, b, w, l, top);
                }
                if d != a && d != b {
                    let (w, l) = (fl.bits() % 6, lo(&mut fl));
                    number(&mut fl, &mut h, d, w, l, u32::MAX);
                }
                if matches!(op, Op::Mod | Op::Div) && b != d {
                    // The divisor: 1-6 digits, not 0; the dividend at times
                    // a multiple of it (it a digit or two up).
                    let (bw, bl, btop) = (1 + fl.bits() % 6, lo(&mut fl), [u32::MAX, 0xFFFF, 1, 0][fl.bits() as usize % 4]);
                    let ds = number(&mut fl, &mut h, b, bw, bl, btop);
                    if ds[0] == 0 || (bw == 1 && btop == 0) {
                        wr(rd(b + 8) + 4 * bl, ds[0] | 1);
                    }
                    if a != b && a != d && fl.bits() % 4 == 0 {
                        let up = fl.bits() % 3;
                        let l = lo(&mut fl);
                        let bs: Vec<u32> = (0..bw).map(|k| rd(rd(b + 8) + 4 * (bl + k))).collect();
                        number(&mut fl, &mut h, a, up + bw, l, u32::MAX);
                        for k in 0..up + bw {
                            wr(rd(a + 8) + 4 * (l + k), if k < up { 0 } else { bs[(k - up) as usize] });
                        }
                    }
                }
                if matches!(op, Op::Mod | Op::Div) {
                    // A divisor of 0 (a, or d as the divisor, made so): one digit 1.
                    let x = b;
                    if (low(x)..rd(x + 4)).all(|k| get(x, k) == 0) {
                        if rd(x + 4) == low(x) {
                            number(&mut fl, &mut h, x, 1, 0, 0);
                        }
                        put(x, low(x), 1);
                    }
                }
                if op == Op::Add || op == Op::Sub {
                    for x in [a, b] {
                        if fl.bits() % 3 == 0 {
                            let v = if op == Op::Sub && fl.bits() % 2 == 0 { 0 } else { u32::MAX };
                            for k in low(x)..rd(x + 4) {
                                put(x, k, v);
                            }
                        }
                    }
                }
                vec![d, a, b]
            }
            Op::IsPrime => {
                // Primes and composites known (strong pseudoprimes to the
                // bases Storm tries among them), or made up: 0-4 digits,
                // most odd.
                const KNOWN: [u128; 26] = [
                    0, 1, 2, 3, 5, 9, 15, 1021, 1023, 1031, 561, 1105, 1729, 2047, 1_373_653, 25_326_001, 3_215_031_751, 1_042_441, 1_065_023,
                    2_147_483_647, 4_294_967_291, 18_446_744_073_709_551_557, (1 << 61) - 1, (1 << 89) - 1, 341_550_071_728_321, 4_294_967_291 * 4_294_967_279,
                ];
                let l = lo(&mut fl);
                if fl.bits() % 5 < 2 {
                    let v = KNOWN[fl.bits() as usize % KNOWN.len()];
                    let mut ds: Vec<u32> = (0..4).map(|k| (v >> (32 * k)) as u32).collect();
                    while ds.last() == Some(&0) {
                        ds.pop();
                    }
                    let more = fl.bits() % 3 / 2;
                    number(&mut fl, &mut h, d, ds.len() as u32 + more, l, u32::MAX);
                    for k in 0..ds.len() as u32 + more {
                        wr(rd(d + 8) + 4 * (l + k), ds.get(k as usize).copied().unwrap_or(0));
                    }
                } else {
                    let (w, top) = (fl.bits() % 5, [u32::MAX, 0xFFFF, 0xFF, 1][fl.bits() as usize % 4]);
                    number(&mut fl, &mut h, d, w, l, top);
                    if w != 0 && fl.bits() % 6 != 0 {
                        let at = rd(d + 8) + 4 * l;
                        wr(at, rd(at) | 1);
                    }
                }
                vec![d]
            }
            Op::Shl => {
                // d, s (d sometimes s), the shift: 0-99, whole digits at times.
                let s = if fl.bits() % 6 == 0 { d } else { others[0] };
                let (w, l, top) = (fl.bits() % 9, lo(&mut fl), [u32::MAX, 0, 1, 0x8000_0000][fl.bits() as usize % 4]);
                number(&mut fl, &mut h, s, w, l, top);
                if s != d {
                    let (w, l) = (fl.bits() % 6, lo(&mut fl));
                    number(&mut fl, &mut h, d, w, l, u32::MAX);
                }
                let sh = match fl.bits() % 4 {
                    0 => 32 * (fl.bits() % 4),
                    _ => fl.bits() % 100,
                };
                vec![d, s, sh]
            }
            Op::Compare => {
                let (a, b) = (others[0], if fl.bits() % 10 == 0 { others[0] } else { others[1] });
                let (w, l, top) = (fl.bits() % 7, lo(&mut fl), [u32::MAX, 0, 1][fl.bits() as usize % 3]);
                let ds = number(&mut fl, &mut h, a, w, l, top);
                if b != a {
                    let (w2, l2, top2) = (fl.bits() % 7, lo(&mut fl), [u32::MAX, 0, 1][fl.bits() as usize % 3]);
                    match fl.bits() % 3 {
                        // The same digits (high 0 ones more or fewer), one maybe off.
                        0 | 1 => {
                            let more = fl.bits() % 3;
                            let mut same: Vec<u32> = ds.iter().copied().chain((0..more).map(|_| 0)).collect();
                            if fl.bits() % 2 == 0 {
                                while same.last() == Some(&0) {
                                    same.pop();
                                }
                            }
                            if !same.is_empty() && fl.bits() % 3 == 0 {
                                let k = fl.bits() as usize % same.len();
                                same[k] = same[k].wrapping_add([1, u32::MAX][fl.bits() as usize % 2]);
                            }
                            number(&mut fl, &mut h, b, same.len() as u32, l2, u32::MAX);
                            for (k, &v) in same.iter().enumerate() {
                                wr(rd(b + 8) + 4 * (l2 + k as u32), v);
                            }
                        }
                        _ => {
                            number(&mut fl, &mut h, b, w2, l2, top2);
                        }
                    }
                }
                vec![a, b]
            }
        };
        if op == Op::PowMod {
            let alias = fl.bits() % 8;
            let base = if alias == 0 { d } else { others[0] };
            let exp = if alias == 1 { d } else if alias == 2 { base } else { others[1] };
            let m = if alias == 3 { d } else { others[2] };
            {
                let (w, l, top) = (fl.bits() % 9, lo(&mut fl), [u32::MAX, 0][fl.bits() as usize % 2]);
                number(&mut fl, &mut h, base, w, l, top);
            }
            let mw = 1 + fl.bits() % 6;
            let ml = lo(&mut fl);
            let mtop = [u32::MAX, 0xFFFF, 0][fl.bits() as usize % 3];
            let ds = number(&mut fl, &mut h, m, mw, ml, mtop);
            if ds[0] == 0 || (mw == 1 && mtop == 0) {
                wr(rd(m + 8) + 4 * ml, ds[0] | 1);
            }
            // base a multiple of mod (mod, or it a digit or two up) at times:
            // the remainders then come to the divisor itself.
            if base != d && fl.bits() % 4 == 0 {
                let up = fl.bits() % 3;
                let l = lo(&mut fl);
                let ms: Vec<u32> = (0..mw).map(|k| rd(rd(m + 8) + 4 * (ml + k))).collect();
                number(&mut fl, &mut h, base, up + mw, l, u32::MAX);
                for k in 0..up + mw {
                    wr(rd(base + 8) + 4 * (l + k), if k < up { 0 } else { ms[(k - up) as usize] });
                }
            }
            if exp != base && exp != m {
                let (w, l, top) = (fl.bits() % 4, lo(&mut fl), [u32::MAX, 7, 1, 0x30][fl.bits() as usize % 4]);
                number(&mut fl, &mut h, exp, w, l, top);
                let top = rd(exp + 8).wrapping_add(4 * (rd(exp + 4).wrapping_sub(1)));
                if w != 0 && rd(top) == 0 && fl.bits() % 2 == 0 {
                    wr(top, 1);
                }
            }
            if d != base && d != exp && d != m {
                let (w, l) = (fl.bits() % 6, lo(&mut fl));
                number(&mut fl, &mut h, d, w, l, u32::MAX);
            }
            args = vec![d, base, exp, m];
        }
        let start: Vec<u8> = unsafe { mem::slice(region, h.top - region) }.to_vec();
        let run = |cpu: &mut dyn Cpu, f: u32| {
            unsafe { mem::write(region, &start) };
            *heap.lock().unwrap() = h.clone();
            let r = cpu.call(f, &args);
            let r = if matches!(op, Op::Compare | Op::IsPrime) { r } else { 0 };
            let top = heap.lock().unwrap().top;
            (r, top, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())), unsafe { mem::slice(region, top - region) }.to_vec())
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        if theirs != ours {
            let at = theirs.3.iter().zip(&ours.3).position(|(x, y)| x != y);
            let calls = theirs.2.iter().zip(&ours.2).position(|(x, y)| x != y);
            r = Err(format!(
                "case {i}: {name} {args:x?}: Storm's {:#x}, heap to {:#x}, {} calls, ours {:#x}, {:#x}, {}; the calls differ at {calls:?}, the region at {at:x?}",
                theirs.0,
                theirs.1,
                theirs.2.len(),
                ours.0,
                ours.1,
                ours.2.len()
            ));
            break;
        }
    }
    mem::unmap(region);
    unstand(stands);
    r
}

pub const POW_MOD: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigPowMod",
    at: 0x1500_6B90,
    starts: &[0x8B, 0x4C, 0x24, 0x10, 0x8B, 0x54, 0x24, 0x0C, 0x8B, 0x44, 0x24, 0x04, 0x56],
    pop: 16,
    handler: pow_mod,
    check: Some(check_pow_mod),
};

/// `SBigMul(d, a, b)` (#622, 0x15006650): SBig_Mul with `d`'s
/// temporaries.
fn mul_r(c: &mut Call) -> u64 {
    let (d, a, b) = (c.arg(0), c.arg(1), c.arg(2));
    mul(c.cpu, d, a, b, d.wrapping_add(0x14));
    0
}

fn check_mul(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_big(cpu, Op::Mul)
}

pub const MUL: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigMul",
    at: 0x1500_6650,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0x8B, 0x54, 0x24, 0x0C, 0x8D, 0x48, 0x14],
    pop: 12,
    handler: mul_r,
    check: Some(check_mul),
};

/// `SBigCompare(a, b)` (#603, 0x15003440: a jump to SBig_Compare, where
/// it's replaced, Storm's own callers with it): -1, 0, 1.
fn compare_r(c: &mut Call) -> u64 {
    compare(c.arg(0), c.arg(1)) as u32 as u64
}

fn check_compare(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_big(cpu, Op::Compare)
}

pub const COMPARE: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigCompare",
    at: 0x1500_3260,
    starts: &[0x83, 0xEC, 0x0C, 0x53, 0x55, 0x8B, 0x6C, 0x24, 0x1C],
    pop: 8,
    handler: compare_r,
    check: Some(check_compare),
};

/// `SBigAdd(d, a, b)` (#601, 0x15004a70): 0x15003880.
fn add_r(c: &mut Call) -> u64 {
    let (d, a, b) = (c.arg(0), c.arg(1), c.arg(2));
    add(c.cpu, d, a, b);
    0
}

fn check_add(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_big(cpu, Op::Add)
}

pub const ADD: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigAdd",
    at: 0x1500_4A70,
    starts: &[0x8B, 0x44, 0x24, 0x0C, 0x8B, 0x4C, 0x24, 0x08, 0x56, 0x8B, 0x74, 0x24, 0x08],
    pop: 12,
    handler: add_r,
    check: Some(check_add),
};

/// `SBigSub(d, a, b)` (#636, 0x15004eb0): 0x15004450.
fn sub_r(c: &mut Call) -> u64 {
    let (d, a, b) = (c.arg(0), c.arg(1), c.arg(2));
    sub(c.cpu, d, a, b);
    0
}

fn check_sub(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_big(cpu, Op::Sub)
}

pub const SUB: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigSub",
    at: 0x1500_4EB0,
    starts: &[0x8B, 0x44, 0x24, 0x0C, 0x8B, 0x4C, 0x24, 0x08, 0x57, 0x8B, 0x7C, 0x24, 0x08],
    pop: 12,
    handler: sub_r,
    check: Some(check_sub),
};

/// `SBigMod(d, a, b)` (#621, 0x15005710): `d = a mod b` by SBig_Div, its
/// quotient in one of `d`'s temporaries (taken, given back).
fn mod_r(c: &mut Call) -> u64 {
    let (d, a, b) = (c.arg(0), c.arg(1), c.arg(2));
    let t = d.wrapping_add(0x14);
    let q = take(t);
    div(c.cpu, q, d, b, t, a);
    give_back(t, 1);
    0
}

fn check_mod(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_big(cpu, Op::Mod)
}

pub const MOD: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigMod",
    at: 0x1500_5710,
    starts: &[0x8B, 0x4C, 0x24, 0x04, 0x8B, 0x81, 0x54, 0x01, 0x00, 0x00, 0x56],
    pop: 12,
    handler: mod_r,
    check: Some(check_mod),
};

/// `SBigDiv(q, a, b)` (#607, 0x150056b0): `q = a / b` by SBig_Div, the
/// remainder in one of `q`'s temporaries (taken, given back).
fn div_r(c: &mut Call) -> u64 {
    let (q, a, b) = (c.arg(0), c.arg(1), c.arg(2));
    let t = q.wrapping_add(0x14);
    let r = take(t);
    div(c.cpu, q, r, b, t, a);
    give_back(t, 1);
    0
}

fn check_div(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_big(cpu, Op::Div)
}

pub const DIV: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigDiv",
    at: 0x1500_56B0,
    starts: &[0x8B, 0x4C, 0x24, 0x04, 0x8B, 0x81, 0x54, 0x01, 0x00, 0x00, 0x56, 0x8D, 0x71, 0x14],
    pop: 12,
    handler: div_r,
    check: Some(check_div),
};

/// `SBigShl(d, s, n)` (#633, 0x15004e70): `d = s << n` (0x15004100).
fn shl_r(c: &mut Call) -> u64 {
    let (d, s, n) = (c.arg(0), c.arg(1), c.arg(2));
    shl(c.cpu, d, s, n);
    0
}

fn check_shl(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_big(cpu, Op::Shl)
}

pub const SHL: super::Replacement = super::Replacement {
    eax: false,
    name: "SBigShl",
    at: 0x1500_4E70,
    starts: &[0x8B, 0x44, 0x24, 0x08, 0x57, 0x8B, 0x7C, 0x24, 0x08, 0x50, 0x8B, 0x44, 0x24, 0x14],
    pop: 12,
    handler: shl_r,
    check: Some(check_shl),
};
