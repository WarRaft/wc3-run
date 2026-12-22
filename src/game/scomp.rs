//! Storm's compression (SComp) in Rust: SCompDecompress #552's way through
//! a sector's methods (its first byte's flags), each method's own still
//! Storm's: PKWARE DCL 8 (0x1500d590), zlib 2 (0x1500d8d0), Huffman 1
//! (0x1500eb80), IMA ADPCM stereo 0x80 (0x1500d9f0) and mono 0x40
//! (0x1500d960) (sounds: ADPCM with Huffman), in that order; 0x04, 0x10
//! (bzip2), 0x20 not known to 1.26a's: refused. SCompCompress #551's the
//! same way back (its methods: ADPCM mono 0x40 (0x1500d8f0), stereo 0x80
//! (0x1500d980), Huffman 1 (0x1500eb10), zlib 2 (0x1500d790), PKWARE 8
//! (0x1500d4c0), in that order).

use crate::cpu::{Call, Cpu};
use crate::mem;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) -> u32 {
    let f = rd(slot);
    cpu.call(f, args)
}

/// The methods in the order they're undone: their flag, Storm's function
/// (fastcall: ECX the output, EDX its size's place (in: room, out: made);
/// input, its size, the last argument).
const METHODS: [(u8, u32); 5] = [(8, 0x1500_D590), (2, 0x1500_D8D0), (1, 0x1500_EB80), (0x80, 0x1500_D9F0), (0x40, 0x1500_D960)];
/// The flags no method of 1.26a's is for.
const UNKNOWN: u8 = 0x34;

/// The work buffer kept between calls: its size, where, the thread using
/// it (0 free), and its lock.
const WORK_SIZE: u32 = 0x1504_BB20;
const WORK: u32 = 0x1504_BB24;
const WORK_USER: u32 = 0x1504_BB28;
const WORK_LOCK: u32 = 0x1504_BB2C;
/// ".\\SComp.cpp", SMemAlloc(size, file, line, flags), SMemFree(p, file,
/// line, flags), Storm's memcpy (cdecl).
const FILE: u32 = 0x1504_2C8C;
const ALLOC: u32 = 0x1502_5F30;
const FREE: u32 = 0x1502_4880;
const MEMCPY: u32 = 0x1503_86F8;
const ENTER: u32 = 0x1504_10F8;
const LEAVE: u32 = 0x1504_10E8;
const GET_CURRENT_THREAD_ID: u32 = 0x1504_1144;
const ERROR: u32 = 0x1504_C008;
const SET_LAST_ERROR: u32 = 0x1504_119C;

/// A work buffer of `size` (0x1500da40): under its lock the kept one when
/// free (made, or made again bigger, first) and taken by this thread
/// (kept: true); in use, a new one (kept: false).
fn work_buffer(cpu: &mut dyn Cpu, size: u32) -> (u32, bool) {
    import(cpu, ENTER, &[WORK_LOCK]);
    let tid = import(cpu, GET_CURRENT_THREAD_ID, &[]);
    if rd(WORK) != 0 && rd(WORK_USER) != 0 {
        let p = cpu.call(ALLOC, &[size, FILE, 0x626, 0]);
        import(cpu, LEAVE, &[WORK_LOCK]);
        return (p, false);
    }
    if rd(WORK) == 0 {
        wr(WORK_SIZE, size);
        let p = cpu.call(ALLOC, &[size, FILE, 0x620, 0]);
        wr(WORK, p);
        wr(WORK_USER, 0);
    }
    if rd(WORK_SIZE) < size {
        cpu.call(FREE, &[rd(WORK), FILE, 0x62F, 0]);
        wr(WORK_SIZE, size);
        let p = cpu.call(ALLOC, &[size, FILE, 0x631, 0]);
        wr(WORK, p);
    }
    wr(WORK_USER, tid);
    let p = rd(WORK);
    import(cpu, LEAVE, &[WORK_LOCK]);
    (p, true)
}

fn overlap(a: u32, b: u32, n: u32) -> bool {
    a.wrapping_add(n) > b && b.wrapping_add(n) > a
}

/// `SCompDecompress(out, size*, in, in size)` (#552, 0x1500e090; through
/// 0x1500dd30 with 0 last): no output or input, no input size, or more
/// input than `*size`, error 0x57 and 0. As much input as room: a copy
/// (none to itself), 1 (`*size` kept). Else its first byte the methods:
/// one not known, 0; each method the flag says, last first, from the
/// input (after that byte) into the output or the work buffer by turns
/// (the last into the output; one that would overlap what it reads the
/// other), each given `*size`'s room and leaving its size; the last
/// result copied to the output (not there yet), its size in `*size`, the
/// work buffer given back (the kept one freed for others, a new one
/// freed), 1. A null size (Storm reads it): None.
fn decompress(cpu: &mut dyn Cpu, out: u32, size_at: u32, input: u32, in_size: u32, last: u32) -> Option<u32> {
    if size_at == 0 {
        return None;
    }
    let room = rd(size_at);
    if out == 0 || input == 0 || in_size == 0 || room < in_size {
        wr(ERROR, 0x57);
        import(cpu, SET_LAST_ERROR, &[0x57]);
        return Some(0);
    }
    if in_size == room {
        if out != input {
            cpu.call(MEMCPY, &[out, input, in_size]);
        }
        return Some(1);
    }
    let flags = unsafe { mem::slice(input, 1)[0] };
    let mut src = input + 1;
    let mut n = in_size - 1;
    let mut steps = METHODS.iter().filter(|(f, _)| flags & f != 0).count() as u32;
    if flags & UNKNOWN != 0 {
        return Some(0);
    }
    let (mut work, mut kept) = (0, false);
    if steps >= 2 || (steps != 0 && overlap(out, src, n)) {
        (work, kept) = work_buffer(cpu, room);
    }
    let made = crate::win::heap::alloc(4);
    for &(f, method) in &METHODS {
        if flags & f == 0 {
            continue;
        }
        steps -= 1;
        let mut dst = if steps & 1 != 0 { work } else { out };
        if overlap(dst, src, n) {
            dst = if dst.wrapping_add(n) <= work || work.wrapping_add(n) <= dst { work } else { out };
        }
        wr(made, room);
        crate::hook::call_fast(cpu, method, dst, made, &[src, n, last]);
        n = rd(made);
        src = dst;
    }
    crate::win::heap::free(made);
    if src != out {
        cpu.call(MEMCPY, &[out, src, n]);
    }
    wr(size_at, n);
    if work != 0 {
        import(cpu, ENTER, &[WORK_LOCK]);
        if kept {
            wr(WORK_USER, 0);
        } else {
            cpu.call(FREE, &[work, FILE, 0x647, 0]);
        }
        import(cpu, LEAVE, &[WORK_LOCK]);
    }
    Some(1)
}

fn decompress_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    match decompress(c.cpu, a[0], a[1], a[2], a[3], 0) {
        Some(r) => r as u64,
        None => {
            let original = super::original_of(DECOMPRESS.name).expect("the original's way");
            c.cpu.call(original, &a) as u64
        }
    }
}

/// SCompCompress(out, size*, in, in size, methods, type, level).
const COMPRESS: u32 = 0x1500_DB10;

/// The methods in the order they're done (Storm's table at 0x15042c3c):
/// their flag, Storm's function (fastcall: ECX the output, EDX its size's
/// place (in: room, out: made); input, its size, the type's place, the
/// level).
const PACKERS: [(u32, u32); 5] = [(0x40, 0x1500_D8F0), (0x80, 0x1500_D980), (1, 0x1500_EB10), (2, 0x1500_D790), (8, 0x1500_D4C0)];

/// `SCompCompress(out, size*, in, in size, methods, type, level)` (#551,
/// 0x1500db10): no output or input, or less room (`*size`) than input,
/// error 0x57 and 0; a method not known (past 0x40, 0x80, 1, 2, 8), 0.
/// Two methods or more, or one whose output (after the flags' byte) would
/// overlap the input: a work buffer of the input's size. Each method
/// asked for, in the table's order, from what the last made (the input
/// first) into the work buffer or the output's second byte by turns (the
/// last into the output; one that would overlap what it reads the other,
/// or the output when the work buffer overlaps too), room one less than
/// what it reads: kept when it made it smaller, else dropped from the
/// flags (what it read goes on). Then the flags' byte before it (when any
/// method's left; what's in the output's second byte already, the byte
/// alone), else what's left copied as it is; its size in `*size`; the
/// work buffer given back. A null size (Storm reads it): None.
fn compress(cpu: &mut dyn Cpu, out: u32, size_at: u32, input: u32, in_size: u32, mut methods: u32, kind: u32, level: u32) -> Option<u32> {
    if size_at == 0 {
        return None;
    }
    if out == 0 || input == 0 || rd(size_at) < in_size {
        wr(ERROR, 0x57);
        import(cpu, SET_LAST_ERROR, &[0x57]);
        return Some(0);
    }
    if methods & !(0x40 | 0x80 | 1 | 2 | 8) != 0 {
        return Some(0);
    }
    let mut steps = PACKERS.iter().filter(|(f, _)| methods & f != 0).count() as u32;
    let (mut work, mut kept) = (0, false);
    if steps >= 2 || (steps != 0 && overlap(out, input, in_size)) {
        (work, kept) = work_buffer(cpu, in_size);
    }
    let (mut src, mut n) = (input, in_size);
    // The type's place (a method may change it for those after) and the room.
    let cells = crate::win::heap::alloc(8);
    wr(cells, kind);
    for &(f, method) in &PACKERS {
        if methods & f == 0 {
            continue;
        }
        steps -= 1;
        let mut dst = if steps & 1 != 0 { work } else { out.wrapping_add(1) };
        if overlap(dst, src, n) {
            dst = if overlap(dst, work, n) { out.wrapping_add(1) } else { work };
        }
        wr(cells + 4, n.wrapping_sub(1));
        crate::hook::call_fast(cpu, method, dst, cells + 4, &[src, n, cells, level]);
        let made = rd(cells + 4);
        if made.wrapping_add(1) < n {
            src = dst;
            n = made;
        } else {
            methods &= !f;
        }
    }
    crate::win::heap::free(cells);
    if src != out {
        if src == out.wrapping_add(1) {
            unsafe { mem::write(out, &[methods as u8]) };
            n += 1;
        } else if methods != 0 {
            cpu.call(MEMCPY, &[out.wrapping_add(1), src, n]);
            unsafe { mem::write(out, &[methods as u8]) };
            n += 1;
        } else {
            cpu.call(MEMCPY, &[out, src, n]);
        }
    }
    wr(size_at, n);
    if work != 0 {
        import(cpu, ENTER, &[WORK_LOCK]);
        if kept {
            wr(WORK_USER, 0);
        } else {
            cpu.call(FREE, &[work, FILE, 0x647, 0]);
        }
        import(cpu, LEAVE, &[WORK_LOCK]);
    }
    Some(1)
}

fn compress_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4), c.arg(5), c.arg(6)];
    match compress(c.cpu, a[0], a[1], a[2], a[3], a[4], a[5], a[6]) {
        Some(r) => r as u64,
        None => {
            let original = super::original_of(COMPRESS_R.name).expect("the original's way");
            c.cpu.call(original, &a) as u64
        }
    }
}

/// SCompCompress's: SCompDecompress's data (text, runs, noise, a 16-bit
/// wave; up to 4 KB, sometimes 1 byte or none) with each method, pairs and
/// runs of three to five, methods not known; room as much as the input,
/// more, less; the output apart, the same as the input, one byte before
/// or after it, overlapping; the work buffer free, in use, smaller (made
/// bigger); types 0 to 2 (ADPCM's); no output, no input. What's returned,
/// `*size`, the output's bytes, Storm's error, the work buffer's size and
/// whether in use. Storm's must compress some.
fn check_compress(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(COMPRESS_R.name).ok_or("no original")?;
    let page = mem::map(0, 0x40000, false).map_err(|e| e.to_string())?;
    let (data, size_at, area) = (page, page + 0x3FFF0, page + 0x10000);
    let kept = [rd(WORK_USER)];
    let mut fl = super::softfloat::Floats(0x5EED_0551_0000_0001);
    let methods: [u32; 18] = [2, 8, 1, 0x41, 0x81, 0x40, 0x80, 0x0A, 0x03, 0x09, 0x42, 0x0B, 0x43, 0x83, 0x4B, 0xCB, 0x10, 0x24];
    let n = 3000;
    let mut r = Ok(n);
    let mut smaller = 0;
    for t in 0..n {
        let len = match fl.bits() % 20 {
            0 => fl.bits() % 2,
            _ => 2 + (fl.bits() % 0x1000 & !1),
        };
        let kind = fl.bits() % 4;
        let v: Vec<u8> = (0..len)
            .map(|i| match kind {
                0 => b"The quick brown fox jumps over the lazy dog. "[i as usize % 45],
                1 => (i / (1 + fl.bits() % 64)) as u8,
                2 => fl.bits() as u8,
                _ => (((i as f32 / 9.0).sin() * 9000.0) as i16).to_le_bytes()[i as usize % 2],
            })
            .collect();
        unsafe { mem::write(data, &v) };
        let m = methods[fl.bits() as usize % methods.len()];
        let room = match fl.bits() % 8 {
            0 => len.saturating_sub(1),
            1 => len,
            _ => len + fl.bits() % 0x200,
        };
        // Where the input and the output are in the area.
        let (src, dst) = match fl.bits() % 7 {
            0 => (area, area),
            1 => (area + 1, area),
            2 => (area, area + 1),
            3 => (area, area + 0x100),
            4 => (area + 0x100, area),
            _ => (area, area + 0x9000),
        };
        let (dst, src) = match fl.bits() % 40 {
            0 => (0, src),
            1 => (dst, 0),
            _ => (dst, src),
        };
        let work_state = fl.bits() % 4;
        let typ = fl.bits() % 3;
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Option<Vec<u32>> {
            unsafe {
                mem::write(area, &[0xAA; 0x12000]);
                if src != 0 {
                    mem::write(src, &v);
                }
            }
            match work_state {
                0 => wr(WORK_USER, 0),
                1 => wr(WORK_USER, 0x1234),
                _ => {}
            }
            if rd(WORK) != 0 {
                unsafe { mem::write(rd(WORK), &vec![0x55; rd(WORK_SIZE) as usize]) };
            }
            wr(size_at, room);
            wr(ERROR, 0xDEAD);
            let args = [dst, size_at, src, len, m, typ, 0];
            let ret = if ours { compress(cpu, dst, size_at, src, len, m, typ, 0)? } else { cpu.call(original, &args) };
            let mut v = vec![ret, rd(size_at), rd(ERROR), rd(WORK_SIZE), rd(WORK_USER), (rd(WORK) != 0) as u32];
            let bytes = unsafe { mem::slice(area, 0x12000) };
            v.extend(bytes.chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])));
            Some(v)
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        smaller += theirs.as_ref().is_some_and(|v| v[0] == 1 && v[1] < len) as u32;
        if theirs != ours {
            let (a, b) = (theirs.unwrap_or_default(), ours.unwrap_or_default());
            let at = a.iter().zip(&b).position(|(x, y)| x != y);
            r = Err(format!("SCompCompress case {t} (methods {m:#x}, {len} bytes, room {room:#x}, in {src:#x} out {dst:#x}, work {work_state}): Storm's and ours differ at word {at:?}: Storm's {:x?}, ours {:x?}", &a[..a.len().min(6)], &b[..b.len().min(6)]));
            break;
        }
    }
    wr(WORK_USER, kept[0]);
    mem::unmap(page);
    if r.is_ok() && smaller == 0 {
        return Err("SCompCompress: Storm's made nothing smaller".to_string());
    }
    r
}

pub const COMPRESS_R: super::Replacement = super::Replacement {
    eax: false,
    name: "SCompCompress",
    at: COMPRESS,
    starts: &[0x8B, 0x44, 0x24, 0x08, 0x83, 0xEC, 0x08, 0x55, 0x8B, 0x6C, 0x24, 0x18],
    pop: 28,
    handler: compress_r,
    check: Some(check_compress),
};

/// SCompDecompress's: data (text, runs, noise, a WAV-like 16-bit wave)
/// compressed by Storm's SCompCompress with each method, pairs and runs
/// of three and four (zlib, PKWARE, Huffman, ADPCM mono and stereo with
/// Huffman ...: the work buffer and the output by turns), and
/// made-up sectors (no method, ones not known, every flag); room as much,
/// more, the exact size, less than the input (what's stored as it was:
/// copied only); the output apart, the same
/// as the input, overlapping it; the work buffer free, in use, smaller:
/// what's returned, `*size`, the output's bytes, Storm's error, the work
/// buffer's size and whether in use. Storm's must decompress some.
fn check_decompress(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(DECOMPRESS.name).ok_or("no original")?;
    let page = mem::map(0, 0x40000, false).map_err(|e| e.to_string())?;
    let (data, packed, out, size_at) = (page, page + 0x8000, page + 0x10000, page + 0x3FFF0);
    let kept = [rd(WORK_USER)];
    let mut fl = super::softfloat::Floats(0x5EED_0552_0000_0001);
    let methods: [u32; 15] = [2, 8, 1, 0x41, 0x81, 0x40, 0x80, 0x0A, 0x03, 0x09, 0x42, 0x0B, 0x43, 0x83, 0x4B];
    let n = 3000;
    let mut r = Ok(n);
    let mut decompressed = 0;
    for t in 0..n {
        // The data.
        let len = 2 + (fl.bits() % 0x1000 & !1);
        let kind = fl.bits() % 4;
        let v: Vec<u8> = (0..len)
            .map(|i| match kind {
                0 => b"The quick brown fox jumps over the lazy dog. "[i as usize % 45],
                1 => (i / (1 + fl.bits() % 64)) as u8,
                2 => fl.bits() as u8,
                _ => (((i as f32 / 9.0).sin() * 9000.0) as i16).to_le_bytes()[i as usize % 2],
            })
            .collect();
        unsafe { mem::write(data, &v) };
        // The sector: Storm's compressed, or made up.
        // Storm's stores what doesn't get smaller as it is (no flags
        // byte): only copied (as much room as it), its first byte read as
        // flags would give the methods bad input.
        let mut stored = false;
        let sector: Vec<u8> = if fl.bits() % 5 != 0 {
            let m = methods[fl.bits() as usize % methods.len()];
            wr(size_at, 0x8000);
            let ok = cpu.call(COMPRESS, &[packed, size_at, data, len, m, 0, 0]);
            if ok == 0 {
                continue;
            }
            stored = rd(size_at) >= len;
            unsafe { mem::slice(packed, rd(size_at)) }.to_vec()
        } else {
            let mut s: Vec<u8> = (0..1 + fl.bits() % 64).map(|_| fl.bits() as u8).collect();
            s[0] = match fl.bits() % 3 {
                0 => 0,
                1 => [4, 0x10, 0x20, 0x14, 0x34][fl.bits() as usize % 5],
                _ => s[0],
            };
            if s[0] & UNKNOWN == 0 && s[0] != 0 {
                s[0] = 0;
            }
            s
        };
        let room = match if stored { 0 } else { fl.bits() % 6 } {
            0 => sector.len() as u32,
            1 => sector.len() as u32 - (sector.len() > 1) as u32,
            2 => len.max(sector.len() as u32) + fl.bits() % 0x100,
            _ => len.max(sector.len() as u32),
        };
        let place = match fl.bits() % 6 {
            0 => 0,
            1 => 1,
            2 => 0x100,
            _ => 0x8000,
        };
        let (dst, src) = match place {
            0 => (out, out),
            1 => (out, out + 1),
            2 => (out + 0x100, out),
            _ => (out, packed),
        };
        let work_state = fl.bits() % 4;
        let in_size = if fl.bits() % 30 == 0 { 0 } else { sector.len() as u32 };
        let run = |cpu: &mut dyn Cpu, ours: bool| -> Option<Vec<u32>> {
            unsafe {
                mem::write(out, &[0xAA; 0x9000]);
                mem::write(src, &sector);
            }
            match work_state {
                0 => wr(WORK_USER, 0),
                1 => wr(WORK_USER, 0x1234),
                _ => {}
            }
            // The kept work buffer's bytes the same for both (what a
            // method reads past its own output, on bad input).
            if rd(WORK) != 0 {
                unsafe { mem::write(rd(WORK), &vec![0x55; rd(WORK_SIZE) as usize]) };
            }
            wr(size_at, room);
            wr(ERROR, 0xDEAD);
            let ret = if ours { decompress(cpu, dst, size_at, src, in_size, 0)? } else { cpu.call(original, &[dst, size_at, src, in_size]) };
            let mut v = vec![ret, rd(size_at), rd(ERROR), rd(WORK_SIZE), rd(WORK_USER), (rd(WORK) != 0) as u32];
            let bytes = unsafe { mem::slice(out, 0x9000) };
            v.extend(bytes.chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])));
            Some(v)
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        decompressed += theirs.as_ref().is_some_and(|v| v[0] == 1 && sector.first().is_some_and(|&f| f & !UNKNOWN != 0) && room != in_size) as u32;
        if theirs != ours {
            let (a, b) = (theirs.unwrap_or_default(), ours.unwrap_or_default());
            let at = a.iter().zip(&b).position(|(x, y)| x != y);
            r = Err(format!("SCompDecompress case {t} (flags {:#x}, {} bytes in, room {room:#x}, place {place:#x}, work {work_state}): Storm's and ours differ at word {at:?}: Storm's {:x?}, ours {:x?}", sector.first().copied().unwrap_or(0), sector.len(), &a[..a.len().min(6)], &b[..b.len().min(6)]));
            break;
        }
    }
    // The work buffer kept as the cases left it (only bigger: the one
    // before may be freed), free again as before.
    wr(WORK_USER, kept[0]);
    mem::unmap(page);
    if r.is_ok() && decompressed == 0 {
        return Err("SCompDecompress: Storm's decompressed nothing".to_string());
    }
    r
}

pub const DECOMPRESS: super::Replacement = super::Replacement {
    eax: false,
    name: "SCompDecompress",
    at: 0x1500_E090,
    starts: &[0x8B, 0x44, 0x24, 0x10, 0x8B, 0x4C, 0x24, 0x0C, 0x8B, 0x54, 0x24, 0x08],
    pop: 16,
    handler: decompress_r,
    check: Some(check_decompress),
};
