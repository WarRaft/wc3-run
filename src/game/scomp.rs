//! Storm's compression (SComp) in Rust: SCompDecompress #552's way through
//! a sector's methods (its first byte's flags) and SCompCompress #551's
//! the same way back, and the methods: undoing, PKWARE DCL 8, zlib 2,
//! Huffman 1, IMA ADPCM stereo 0x80 and mono 0x40, in that order (storm-rs's
//! explode, Huffman and ADPCM, flate2's inflate; Storm's on bad input,
//! where a method's output is what it made so far); packing, ADPCM mono
//! 0x40 and stereo 0x80 (Storm's steps, `adpcm_pack`), Huffman 1
//! (storm-rs's; Storm's when it passes the room), zlib 2 (zlib 1.1.4's
//! deflate, `deflate`), PKWARE 8 (Storm's implode, `implode`), in
//! that order. 0x04, 0x10 (bzip2), 0x20 not known to 1.26a's: refused.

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
/// line, flags).
const FILE: u32 = 0x1504_2C8C;
const ALLOC: u32 = 0x1502_5F30;
const FREE: u32 = 0x1502_4880;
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
/// freed), 1. A null size: read first, as Storm does (a fault).
fn decompress(cpu: &mut dyn Cpu, out: u32, size_at: u32, input: u32, in_size: u32, last: u32) -> Option<u32> {
    if size_at == 0 {
        return Some(super::fault_read(cpu, 0));
    }
    let room = rd(size_at);
    if out == 0 || input == 0 || in_size == 0 || room < in_size {
        wr(ERROR, 0x57);
        import(cpu, SET_LAST_ERROR, &[0x57]);
        return Some(0);
    }
    if in_size == room {
        if out != input {
            unsafe { mem::copy(out, input, in_size) };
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
        unpack(cpu, f, method, dst, made, src, n, last);
        n = rd(made);
        src = dst;
    }
    crate::win::heap::free(made);
    if src != out {
        unsafe { mem::copy(out, src, n) };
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

/// A method's undoing in Rust (storm-rs's: PKWARE's explode, Huffman,
/// IMA ADPCM; zlib's inflate by flate2): `src`'s `n` bytes into `dst`, as
/// much as `*made` has room for, `*made` what it made. Storm's answers on
/// good data only (bad input: what it made so far).
fn unpack_bytes(flag: u8, input: &[u8], room: usize) -> Option<Vec<u8>> {
    use storm_rs::compression::{adpcm, huffman, pkware};
    let mut v = match flag {
        8 => pkware::explode(input, room).ok()?,
        2 => {
            let mut d = flate2::Decompress::new(true);
            let mut out = vec![0u8; room];
            match d.decompress(input, &mut out, flate2::FlushDecompress::Finish) {
                Ok(flate2::Status::StreamEnd) => {
                    out.truncate(d.total_out() as usize);
                    out
                }
                _ => return None,
            }
        }
        1 => huffman::decompress_huffman(input, room).ok()?,
        0x80 => adpcm::decompress_adpcm(input, room, 2).ok()?,
        0x40 => adpcm::decompress_adpcm(input, room, 1).ok()?,
        _ => return None,
    };
    v.truncate(room);
    Some(v)
}

/// One method undone: ours when it gives an answer, else Storm's.
#[allow(clippy::too_many_arguments)]
fn unpack(cpu: &mut dyn Cpu, flag: u8, storm: u32, dst: u32, made: u32, src: u32, n: u32, last: u32) {
    let input = unsafe { mem::slice(src, n) }.to_vec();
    match unpack_bytes(flag, &input, rd(made) as usize) {
        Some(v) => {
            unsafe { mem::write(dst, &v) };
            wr(made, v.len() as u32);
        }
        None => {
            crate::hook::call_fast(cpu, storm, dst, made, &[src, n, last]);
        }
    }
}

/// Each method's undoing, Storm's and ours, on what Storm's own packing
/// made of text, runs, noise and 16-bit waves (PKWARE binary and ASCII
/// of each dictionary, zlib's levels, Huffman's types 0-8, ADPCM's
/// levels): `*made` and the bytes the same. Room: the size it was, and
/// more.
fn check_unpack(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x40000, false).map_err(|e| e.to_string())?;
    let (data, packed, out, cells) = (page, page + 0x8000, page + 0x18000, page + 0x3FF00);
    let mut fl = super::softfloat::Floats(0x5EED_0552_0000_0002);
    let mut n = 0;
    let mut r = Ok(());
    let keep_going = std::env::var_os("WC3RUN_SCOMP_DUMP").is_some();
    'cases: for t in 0..2000 {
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
        let k = fl.bits() as usize % PACKERS.len();
        let (flag, packer) = PACKERS[k];
        let (unflag, unpacker) = *METHODS.iter().find(|(f, _)| *f as u32 == flag).unwrap();
        wr(cells, fl.bits() % 9);
        wr(cells + 4, 0x10000);
        crate::hook::call_fast(cpu, packer, packed, cells + 4, &[data, len, cells, fl.bits() % 4]);
        let size = rd(cells + 4);
        let room = if fl.bits() % 3 == 0 { len + fl.bits() % 0x100 } else { len };
        let mut got = Vec::new();
        for ours in [false, true] {
            unsafe { mem::write(out, &[0xAA; 0x1200]) };
            wr(cells + 8, room);
            if ours {
                let input = unsafe { mem::slice(packed, size) }.to_vec();
                let Some(v) = unpack_bytes(unflag, &input, room as usize) else {
                    r = Err(format!("method {flag:#x} case {t} ({len} bytes of kind {kind}, {size} packed, room {room}): ours gave no answer"));
                    break 'cases;
                };
                unsafe { mem::write(out, &v) };
                wr(cells + 8, v.len() as u32);
            } else {
                crate::hook::call_fast(cpu, unpacker, out, cells + 8, &[packed, size, 0]);
            }
            let made = rd(cells + 8);
            got.push((made, unsafe { mem::slice(out, 0x1200) }.to_vec()));
        }
        if got[0] != got[1] {
            if let Some(d) = std::env::var_os("WC3RUN_SCOMP_DUMP") {
                let d = std::path::PathBuf::from(d);
                let _ = std::fs::write(d.join(format!("m{flag:02x}-{t}.in")), unsafe { mem::slice(packed, size) });
                let _ = std::fs::write(d.join(format!("m{flag:02x}-{t}.data")), &v);
                let _ = std::fs::write(d.join(format!("m{flag:02x}-{t}.storm")), &got[0].1[..got[0].0.min(0x1200) as usize]);
            }
            let at = got[0].1.iter().zip(&got[1].1).position(|(x, y)| x != y);
            if keep_going {
                n += 0;
                continue;
            }
            r = Err(format!("method {flag:#x} case {t} ({len} bytes of kind {kind}, {size} packed, room {room}): made {} / {}, bytes differ at {at:?}", got[0].0, got[1].0));
            break 'cases;
        }
        n += 1;
    }
    mem::unmap(page);
    r.map(|_| n)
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
/// work buffer given back. A null size: read first, as Storm does (a
/// fault).
fn compress(cpu: &mut dyn Cpu, out: u32, size_at: u32, input: u32, in_size: u32, mut methods: u32, kind: u32, level: u32) -> Option<u32> {
    if size_at == 0 {
        return Some(super::fault_read(cpu, 0));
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
        pack(cpu, f, method, dst, cells + 4, src, n, cells, level);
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
            unsafe { mem::copy(out.wrapping_add(1), src, n) };
            unsafe { mem::write(out, &[methods as u8]) };
            n += 1;
        } else {
            unsafe { mem::copy(out, src, n) };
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

/// IMA ADPCM's steps and their changes by a sample's bits.
const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724,
    796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350,
    22385, 24623, 27086, 29794, 32767,
];
const STEP_CHANGES: [i32; 32] = [-1, 0, -1, 4, -1, 2, -1, 6, -1, 1, -1, 5, -1, 3, -1, 7, -1, 1, -1, 5, -1, 3, -1, 7, -1, 2, -1, 4, -1, 6, -1, 8];

/// Storm's IMA ADPCM packing (0x1500cfa0): 16-bit samples of `channels`
/// (taking turns) into a byte 0 and `shift` - 1, the first sample of each
/// channel as it is, then a byte a sample: 0x80 (smaller than the step >>
/// shift: the step down), 0x81s before it (the step up by 8, as many as
/// the samples left over the bytes made at the start allow), else the
/// sign 0x40 and `shift` - 1 bits of the difference over the step. Room
/// under 2: 2, nothing written; the start past the room: its size,
/// only the first two bytes written; a sample whose two bytes more would
/// pass the room: what's made and 2 (written: what was). `input`: at
/// least the first sample of each channel, read past `n` as Storm does.
fn adpcm_pack(input: &[u8], n: u32, room: u32, channels: u32, shift: u32) -> (Vec<u8>, u32) {
    let mut out = Vec::new();
    if room < 2 {
        return (out, 2);
    }
    out.extend_from_slice(&[0, (shift as u8).wrapping_sub(1)]);
    if 2 * channels + 2 > room {
        return (out, 2 * channels + 2);
    }
    let sample = |i: usize| i16::from_le_bytes([input[2 * i], input[2 * i + 1]]) as i32;
    let (mut step, mut predicted) = ([0x2Cusize; 2], [0i32; 2]);
    for c in 0..channels as usize {
        let s = sample(c);
        predicted[c.min(1)] = s;
        out.extend_from_slice(&(s as i16).to_le_bytes());
    }
    let samples = n / 2;
    let mut budget = ((n as i32 / 2) - out.len() as i32).max(0) as u32;
    let mut ch = channels as usize - 1;
    let mut i = channels;
    if i >= samples {
        return (out.clone(), out.len() as u32);
    }
    loop {
        if out.len() as u32 + 2 > room {
            return (out.clone(), out.len() as u32 + 2);
        }
        if channels == 2 {
            ch = (ch == 0) as usize;
        }
        let s = sample(i as usize);
        let p = predicted[ch];
        let diff = (s - p).unsigned_abs();
        let sign: u8 = if s >= p { 0 } else { 0x40 };
        let mut size = STEPS[step[ch]] as u32;
        if diff < size >> shift {
            if step[ch] != 0 {
                step[ch] -= 1;
            }
            out.push(0x80);
        } else {
            while diff > 2 * size {
                if step[ch] >= 0x58 || budget == 0 {
                    break;
                }
                step[ch] = (step[ch] + 8).min(0x58);
                size = STEPS[step[ch]] as u32;
                out.push(0x81);
                budget -= 1;
            }
            let base = size >> (shift - 1);
            let limit = (1u32 << (shift - 2)).min(0x20);
            let (mut bits, mut acc, mut mask) = (0u32, 0u32, 1u32);
            loop {
                if acc.wrapping_add(size) <= diff {
                    acc = acc.wrapping_add(size);
                    bits |= mask;
                }
                if mask == limit {
                    break;
                }
                size >>= 1;
                mask <<= 1;
            }
            let d = (acc + base) as i32;
            let v = if sign != 0 { (p - d).max(-0x8000) } else { (p + d).min(0x7FFF) };
            out.push(sign | bits as u8);
            let next = step[ch] as i32 + STEP_CHANGES[(bits & 0x1F) as usize];
            predicted[ch] = v;
            step[ch] = next.clamp(0, 0x58) as usize;
        }
        i += 1;
        if i >= samples {
            return (out.clone(), out.len() as u32);
        }
    }
}

/// A method's packing in Rust: `input` into as much as `room`: what it
/// writes, what it says it made (more than the room: not smaller) and
/// the type it leaves for those after (ADPCM's level gives Huffman its
/// tree: 6, 7 or 8). None: Storm's way (zlib, PKWARE; Huffman's output
/// past the room). Storm's ADPCM levels: 1-2 shift 4, 3 shift 6, else 5.
fn pack_bytes(flag: u32, input: &[u8], room: usize, kind: u32, level: u32) -> Option<(Vec<u8>, u32, u32)> {
    use storm_rs::compression::huffman;
    let fits = |v: Vec<u8>| (v.len() <= room).then(|| {
        let n = v.len() as u32;
        (v, n)
    });
    let (v, made, kind) = match flag {
        0x40 | 0x80 => {
            let (shift, kind) = match level {
                1 | 2 => (4, 6),
                3 => (6, 8),
                _ => (5, 7),
            };
            let (v, made) = adpcm_pack(input, input.len() as u32, room as u32, if flag == 0x80 { 2 } else { 1 }, shift);
            (v, made, kind)
        }
        1 => {
            let (v, n) = fits(huffman::compress_huffman_type(input, kind as u8).ok()?)?;
            (v, n, kind)
        }
        // zlib (Storm's deflate 1.1.4) and PKWARE's implode: Storm's still.
        _ => return None,
    };
    Some((v, made, kind))
}

/// zlib's packing as Storm's method 2 (0x1500d790): level 1 as 9, 2 as
/// 1, else the default; deflate 1.1.4 (`deflate`) with Z_FINISH once into
/// the room: what fits written, and what's made when all of it did (else
/// Z_BUF_ERROR: `*size` kept).
fn zlib_pack(input: &[u8], room: usize, level: u32) -> (Vec<u8>, Option<u32>) {
    let mut v = super::deflate::compress(input, match level {
        1 => 9,
        2 => 1,
        _ => -1,
    });
    let made = (v.len() <= room).then_some(v.len() as u32);
    v.truncate(room);
    (v, made)
}

/// PKWARE's packing as Storm's method 8 (0x1500d4c0): ASCII when the
/// type is 2, a dictionary by the input's size (0xc00 on 0x1000, 0x600
/// on 0x800, else 0x400), its state SMemAlloc'd (not zeroed: implode
/// reads past its data, `implode`) and freed as Storm does; what fits the
/// room written.
fn pkware_pack(cpu: &mut dyn Cpu, input: &[u8], room: usize, ascii: bool) -> Vec<u8> {
    let state = cpu.call(ALLOC, &[0x8DD8, FILE, 0x440, 0]);
    let memory = unsafe { mem::slice(state + 0x27CC, 0x660C) }.to_vec();
    let dict = if input.len() >= 0xC00 { 0x1000 } else if input.len() >= 0x600 { 0x800 } else { 0x400 };
    let v = super::implode::implode(input, ascii, dict, room, &memory);
    cpu.call(FREE, &[state, FILE, 0x467, 0]);
    v
}

/// One method's packing: ours when it gives an answer, else Storm's.
#[allow(clippy::too_many_arguments)]
fn pack(cpu: &mut dyn Cpu, flag: u32, storm: u32, dst: u32, made: u32, src: u32, n: u32, kind_at: u32, level: u32) {
    let input = unsafe { mem::slice(src, n) }.to_vec();
    if matches!(flag, 0x40 | 0x80) {
        let (shift, kind) = match level {
            1 | 2 => (4, 6),
            3 => (6, 8),
            _ => (5, 7),
        };
        let channels = if flag == 0x80 { 2 } else { 1 };
        let memory = unsafe { mem::slice(src, n.max(2 * channels)) }.to_vec();
        let (v, m) = adpcm_pack(&memory, n, rd(made), channels, shift);
        unsafe { mem::write(dst, &v) };
        wr(made, m);
        wr(kind_at, kind);
        return;
    }
    if flag == 2 {
        let (v, m) = zlib_pack(&input, rd(made) as usize, level);
        unsafe { mem::write(dst, &v) };
        if let Some(m) = m {
            wr(made, m);
        }
        wr(kind_at, 0);
        return;
    }
    if flag == 8 {
        let v = pkware_pack(cpu, &input, rd(made) as usize, rd(kind_at) == 2);
        unsafe { mem::write(dst, &v) };
        wr(made, v.len() as u32);
        wr(kind_at, 0);
        return;
    }
    match pack_bytes(flag, &input, rd(made) as usize, rd(kind_at), level) {
        Some((v, m, kind)) => {
            unsafe { mem::write(dst, &v) };
            wr(made, m);
            wr(kind_at, kind);
        }
        None => {
            crate::hook::call_fast(cpu, storm, dst, made, &[src, n, kind_at, level]);
        }
    }
}

/// Each method's packing, Storm's and ours, on text, runs, noise and
/// 16-bit waves, each type (0-8) and level (0-3), room one less than the
/// input: when Storm's made it smaller, ours the same bytes, size and
/// type left.
fn check_pack(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x40000, false).map_err(|e| e.to_string())?;
    let (data, out, cells) = (page, page + 0x18000, page + 0x3FF00);
    let mut fl = super::softfloat::Floats(0x5EED_0551_0000_0002);
    let mut n = 0;
    let mut r = Ok(());
    let dump = std::env::var_os("WC3RUN_SCOMP_DUMP").map(std::path::PathBuf::from);
    let mut bad = [0u32; 0x100];
    for t in 0..2000 {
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
        let (flag, packer) = PACKERS[fl.bits() as usize % PACKERS.len()];
        let (typ, level) = (fl.bits() % 9, fl.bits() % 4);
        wr(cells, typ);
        wr(cells + 4, len - 1);
        unsafe { mem::write(out, &[0xAA; 0x1200]) };
        crate::hook::call_fast(cpu, packer, out, cells + 4, &[data, len, cells, level]);
        let (made, typ_left) = (rd(cells + 4), rd(cells));
        let theirs = unsafe { mem::slice(out, 0x1200) }.to_vec();
        let exact = matches!(flag, 0x40 | 0x80 | 2);
        if !exact && made + 1 >= len {
            continue;
        }
        let ours = if flag == 2 {
            let (o, m) = zlib_pack(&v, len as usize - 1, level);
            Some((o, m.unwrap_or(len - 1), 0))
        } else if flag == 8 {
            let o = pkware_pack(cpu, &v, len as usize - 1, typ == 2);
            let m = o.len() as u32;
            Some((o, m, 0))
        } else {
            pack_bytes(flag, &v, len as usize - 1, typ, level)
        };
        let ours = ours.map(|(o, m, k)| {
            let mut area = o;
            area.resize(0x1200.max(area.len()), 0xAA);
            area.truncate(0x1200);
            (area, m, k)
        });
        if ours.as_ref() != Some(&(theirs.clone(), made, typ_left)) {
            if let Some(d) = &dump {
                let _ = std::fs::write(d.join(format!("p{flag:02x}-t{typ}-l{level}-{t}.data")), &v);
                let _ = std::fs::write(d.join(format!("p{flag:02x}-t{typ}-l{level}-{t}.storm")), &theirs[..(made as usize).min(0x1200)]);
                bad[flag as usize] += 1;
                continue;
            }
            let at = ours.as_ref().and_then(|(o, _, _)| o.iter().zip(&theirs).position(|(x, y)| x != y));
            r = Err(format!("method {flag:#x} case {t} ({len} bytes of kind {kind}, type {typ}, level {level}): Storm's {made} made type {typ_left}, ours {:?}, first different byte {at:?}", ours.as_ref().map(|(_, m, k)| (*m, *k))));
            break;
        }
        n += 1;
    }
    mem::unmap(page);
    if dump.is_some() && bad.iter().any(|&b| b != 0) {
        return Err(format!("differing: {:?}", bad.iter().enumerate().filter(|(_, b)| **b != 0).collect::<Vec<_>>()));
    }
    r.map(|_| n)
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
    check: Some(check_pack_and_compress),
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
    check: Some(check_unpack_and_decompress),
};

fn check_unpack_and_decompress(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let n = check_unpack(cpu)?;
    Ok(n + check_decompress(cpu)?)
}

fn check_pack_and_compress(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let n = check_pack(cpu)?;
    Ok(n + check_compress(cpu)?)
}
