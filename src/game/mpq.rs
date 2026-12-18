//! Storm.dll's reading of a file in an MPQ archive (1.26a: #291, the
//! reading under SFileReadFile #269 and SFileLoadFile #279) by storm-rs:
//! the first of our own loading's replacements (README, "Our own
//! loading"). Storm still finds the file (its archives, their priorities,
//! the locale) and keeps its handle; what it reads is storm-rs's, the
//! archive opened once, a file's bytes unpacked once and kept while it's
//! read (a map loads ~1400 files whole and reads ~1200 in parts).
//!
//! A file's handle (Storm's, from SFileOpenFileEx): +0x110 its own disk
//! file (-1 for one in an archive), +0x114 the archive, +0x118 its block's
//! entry, +0x11c its key (adjusted by its place when the block says so),
//! +0x120 where it's read to, +0x14c its check against `(attributes)` on
//! (its block's CRC, entry +0x18, not 0 and Storm's checking on), +0x148
//! the CRC so far, +0x150 the check's state, +0x154 how much it has seen.
//!
//! The check, as Storm does it under each read (#291 and its thread's): a
//! read from 0 starts it (CRC ~0, seen 0, state 2); one from elsewhere
//! than where it has seen to gives it up (state 1); in state 2 what's read
//! goes into the CRC (the reflected one, table at 0x15049000, its register
//! kept as is) and into seen; seen the whole file, the register inverted,
//! state 4; in state 4 a CRC not the block's is Storm's error 0x85100083.
//! Done here the same, a read that would end in that error left to Storm.
//! An archive: +8 its path, +0x10c its file's handle, +0x130 where the
//! MPQ starts in its file,
//! +0x13c its blocks (0x2c bytes each: where, packed size, size, flags,
//! as the file has them, the place from the file's start).
//!
//! An overlapped (asynchronous) read, which Storm queues for its own thread
//! (`AUREQUEST`) to read and set its event, is done at once, the event set.
//!
//! What it doesn't do is the original's: a file on disk, a read with a
//! completion's callback, a read past the end, one whose CRC isn't
//! (attributes)'s, an archive or block storm-rs sees otherwise than Storm,
//! a flag this Storm doesn't know.

use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::win::msvcr80::bytes;
use crate::{loader, mem};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use storm_rs::MpqArchive;

/// The flags this Storm reads by (exists, imploded, compressed, encrypted,
/// its key adjusted): a file with another (in one unit, sectors' CRCs, a
/// patch's, deleted) is the original's (1.26a's Storm reads none of them
/// as storm-rs would: one in one unit it doesn't read at all).
const KNOWN: u32 = 0x8000_0000 | 0x100 | 0x200 | 0x1_0000 | 0x2_0000;

/// The archives opened, by Storm's archive and its path.
static ARCHIVES: Mutex<Option<HashMap<(u32, String), Option<Arc<MpqArchive>>>>> = Mutex::new(None);

/// Files read lately (an archive, a block, its key): their bytes.
static FILES: Mutex<Vec<((u32, u32, u32), Arc<Vec<u8>>)>> = Mutex::new(Vec::new());
const KEPT: usize = 8;

fn archive(a: u32) -> Option<Arc<MpqArchive>> {
    let path = String::from_utf8_lossy(&bytes(a + 8)).into_owned();
    let mut all = ARCHIVES.lock().unwrap();
    let all = all.get_or_insert_with(HashMap::new);
    all.entry((a, path.clone()))
        .or_insert_with(|| {
            // Its file: the one Storm has open for it (+0x10c), its name
            // (+8) another's for an archive in another's file (War3.mpq's
            // War3_low.mpq, C.mpq ...); the MPQ where Storm found it.
            let disk = crate::win::sync::file(unsafe { mem::read_u32(a + 0x10c) }).map(|f| f.lock().unwrap().name.clone());
            let host = crate::win::fs::host(disk.as_deref().unwrap_or(&path));
            let at = unsafe { mem::read_u32(a + 0x130) } as u64;
            match MpqArchive::open_at(&host, at) {
                Ok(m) => {
                    log::info!("{path}: read by storm-rs ({} at {at:#x})", host.display());
                    Some(Arc::new(m))
                }
                Err(e) => {
                    log::warn!("{path}: storm-rs can't open it ({} at {at:#x}: {e}): read by Storm", host.display());
                    None
                }
            }
        })
        .clone()
}

/// An archive closed: its handle's address may come again as another's.
pub fn forget(a: u32) {
    if let Some(m) = ARCHIVES.lock().unwrap().as_mut() {
        m.retain(|(h, _), _| *h != a);
    }
    FILES.lock().unwrap().retain(|((h, _, _), _)| *h != a);
}

/// The bytes of the file whose handle is `f`, if storm-rs reads it as
/// Storm would.
fn file_bytes(f: u32) -> Option<Arc<Vec<u8>>> {
    let (a, entry, key) = unsafe { (mem::read_u32(f + 0x114), mem::read_u32(f + 0x118), mem::read_u32(f + 0x11c)) };
    block_bytes(a, entry, key, true)
}

/// The bytes of the block whose entry (in Storm's block table) is
/// `entry` in archive `a`, decrypted with `key` (as Storm made it of the
/// name), if storm-rs reads it as Storm would; `keep`: among the last
/// few read (a file read in parts).
pub(super) fn block_bytes(a: u32, entry: u32, key: u32, keep: bool) -> Option<Arc<Vec<u8>>> {
    let m = archive(a)?;
    let blocks = unsafe { mem::read_u32(a + 0x13c) };
    let off = entry.checked_sub(blocks)?;
    if off % 0x2c != 0 {
        return None;
    }
    let index = off / 0x2c;
    let block = m.block_table.get(index as usize)?;
    let [pos, packed, size, flags] = [0, 4, 8, 12].map(|k| unsafe { mem::read_u32(entry + k) });
    if block.compressed_size != packed || block.file_size != size || block.flags != flags || block.file_pos as u64 + m.mpq_offset != pos as u64 {
        return None;
    }
    if flags & !KNOWN != 0 {
        return None;
    }
    let id = (a, index, key);
    let mut files = FILES.lock().unwrap();
    if let Some(i) = files.iter().position(|(k, _)| *k == id) {
        let hit = files.remove(i);
        let data = hit.1.clone();
        files.push(hit);
        return Some(data);
    }
    drop(files);
    let data = match m.read_block_keyed(index, key) {
        Ok(d) => Arc::new(d),
        Err(e) => {
            log::warn!("{}: block {index}: storm-rs can't read it ({e}): read by Storm", m.path);
            return None;
        }
    };
    if !keep {
        return Some(data);
    }
    let mut files = FILES.lock().unwrap();
    if files.len() == KEPT {
        files.remove(0);
    }
    files.push((id, data.clone()));
    Some(data)
}

/// `size` bytes of file `f` into `buf` (`read` told how many), as Storm
/// reads them; None when it's the original's to do.
fn read_into(f: u32, buf: u32, size: u32, read: u32) -> Option<u64> {
    read_at(f, buf, size, read, 0)
}

/// `read_into`, or with `overlapped` (an OVERLAPPED: +8 where to read
/// from, +0x10 an event) as Storm reads asynchronously: its requests
/// queued for its thread, which reads them, adds what it read to `read`
/// (0 first) and sets the event (the file's place not moved, nothing of
/// the OVERLAPPED written, its buffer not used); done at once here, the
/// event set.
///
/// Read as Storm does (#291): first what its buffer (+0x138, from +0x13c
/// to +0x140) has; then, the rest less than what's left of the sector (at
/// most 0x1000), that much into its buffer, the rest given from it; else
/// straight in. Each piece read goes into the check against (attributes).
/// All worked out before anything is written: a read that's Storm's (past
/// the end, its CRC not (attributes)'s) leaves the handle as it was.
fn read_at(f: u32, buf: u32, size: u32, read: u32, overlapped: u32) -> Option<u64> {
    let why = |w: &str| {
        log::debug!("read of {size} bytes left to Storm: {w}");
        None
    };
    if f == 0 || buf == 0 || size == 0 {
        return why("no file, buffer or size");
    }
    let field = |k: u32| unsafe { mem::read_u32(f + k) };
    if field(0x110) != u32::MAX {
        return why("a file on disk");
    }
    let Some(data) = file_bytes(f) else { return why("its block") };
    let len = data.len() as u32;
    let (mut pos, buffer, mut from, mut to) = (field(0x120), field(0x138), field(0x13c), field(0x140));
    let mut out: Vec<u8> = Vec::with_capacity(size as usize);
    let mut rest = size;
    if overlapped == 0 && buffer != 0 && from < to {
        let n = (to - from).min(rest);
        out.extend_from_slice(unsafe { mem::slice(buffer + from, n) });
        (pos, from, rest) = (pos + n, from + n, rest - n);
    }
    let at = if overlapped == 0 {
        pos
    } else {
        if unsafe { mem::read_u32(overlapped + 12) } != 0 {
            return why("past 4 GB");
        }
        unsafe { mem::read_u32(overlapped + 8) }
    };
    // What's read from the archive this time: into Storm's buffer, or straight.
    let mut fill: Option<&[u8]> = None;
    let mut piece: &[u8] = &[];
    if rest > 0 {
        let sector = unsafe { mem::read_u32(field(0x114) + 0x124) };
        let left = sector - (at & (sector - 1));
        let chunk = left.min(0x1000);
        let ahead = overlapped == 0 && rest < chunk;
        if ahead && buffer == 0 {
            return why("no buffer of Storm's");
        }
        let want = if ahead { chunk } else { rest };
        if at >= len {
            return why("past its end");
        }
        piece = &data[at as usize..(at as usize + want as usize).min(data.len())];
        if (piece.len() as u32) < rest {
            return why("past its end");
        }
        if ahead {
            fill = Some(piece);
        }
        out.extend_from_slice(&piece[..rest as usize]);
    }
    // The check against (attributes): its state after this read.
    let crc = (field(0x14c) != 0).then(|| {
        let (mut reg, mut state, mut seen) = (field(0x148), field(0x150), field(0x154));
        if !piece.is_empty() {
            if at == 0 {
                (reg, seen, state) = (u32::MAX, 0, 2);
            }
            if state != 1 && seen != at {
                state = 1;
            }
            if state == 2 {
                let mut h = crc32fast::Hasher::new_with_initial(!reg);
                h.update(piece);
                reg = !h.finalize();
                seen = seen.wrapping_add(piece.len() as u32);
            }
        }
        if state == 2 && seen == len {
            (reg, state) = (!reg, 4);
        }
        (reg, state, seen)
    });
    if let Some((reg, 4, _)) = crc
        && reg != unsafe { mem::read_u32(field(0x118) + 0x18) }
    {
        // (War3X.mpq's (attributes) has 27 of its sounds' wrong, the bytes
        // Storm's and storm-rs's the same: Storm's error to give.)
        log::debug!("{}: its CRC isn't (attributes)'s", String::from_utf8_lossy(&bytes(f + 8)));
        return why("its CRC isn't (attributes)'s");
    }
    log::trace!("read of {size} bytes by storm-rs");
    unsafe {
        mem::write(buf, &out);
        if let Some(fill) = fill {
            mem::write(buffer, fill);
            (from, to) = (rest, fill.len() as u32);
        }
        if overlapped == 0 {
            mem::write(f + 0x120, &(pos + rest).to_le_bytes());
            mem::write(f + 0x13c, &from.to_le_bytes());
            mem::write(f + 0x140, &to.to_le_bytes());
        }
        if read != 0 {
            mem::write(read, &size.to_le_bytes());
        }
        if let Some((reg, state, seen)) = crc {
            mem::write(f + 0x148, &reg.to_le_bytes());
            mem::write(f + 0x150, &state.to_le_bytes());
            mem::write(f + 0x154, &seen.to_le_bytes());
        }
    }
    if overlapped != 0 {
        set_event(unsafe { mem::read_u32(overlapped + 0x10) });
    }
    Some(1)
}

/// An OVERLAPPED's event (if it has one) set: what Storm's thread does
/// when it has read a request.
pub(super) fn set_event(event: u32) {
    if event != 0 {
        crate::win::sync::change(event, |o| match o {
            crate::win::sync::Obj::Event { set, .. } => {
                *set = true;
                true
            }
            _ => false,
        });
    }
}

/// `SFileReadFileEx(file, buffer, size, read*, overlapped, ?, ?)`.
fn read_file(c: &mut Call) -> u64 {
    let args: [u32; 7] = std::array::from_fn(|i| c.arg(i as u32));
    read_ex(c.cpu, &args)
}

/// SFileReadFileEx's (file, buffer, size, read*, overlapped, callback,
/// its argument): an archive's file by storm-rs (`read_at`), no file or
/// buffer and a file on disk as Storm reads them (`sfile::read_plain`, not
/// shadowed: a file's place on disk moves); else the original's.
pub(super) fn read_ex(cpu: &mut dyn Cpu, args: &[u32; 7]) -> u64 {
    if args[5] == 0 && args[6] == 0 && !super::shadowing() {
        if let Some(r) = super::sfile::read_plain(cpu, args[0], args[1], args[2], args[3], args[4]) {
            return r as u64;
        }
    }
    // (The last two: a completion's callback and its argument, Storm's
    // own asynchronous reading's: left to it.)
    // Shadowed, an overlapped one is the original's: its bytes come after
    // it returns, from its thread, nothing to compare ours with then.
    if args[5] == 0 && args[6] == 0 && !(args[4] != 0 && super::shadowing()) {
        if let Some(r) = read_at(args[0], args[1], args[2], args[3], args[4]) {
            return r;
        }
    } else {
        log::debug!("read left to Storm: a callback");
    }
    if super::shadowing() {
        super::decline();
        return 0;
    }
    let original = super::original_of(READ.name).expect("the original's way");
    cpu.call(original, args) as u64
}

/// An archive of every kind of file (packed, not, encrypted, its key
/// adjusted, in one unit, several sectors) made by storm-rs, opened by the
/// game's Storm; each file read whole and in parts by Storm and by ours,
/// compared.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use storm_rs::*;
    let storm = loader::find("storm.dll").ok_or("no Storm")?;
    let export = |n: u32| loader::export(storm, &format!("#{n}")).ok_or(format!("Storm has no #{n}"));
    let (open_archive, close_archive, open_file, close_file) = (export(266)?, export(252)?, export(268)?, export(253)?);
    let original = super::original_of(READ.name).ok_or("no original")?;
    let dir = std::env::temp_dir().join(format!("wc3run-mpq-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("check.mpq");
    let big: Vec<u8> = (0..40_000u32).map(|i| if i < 20_000 { (i % 13) as u8 } else { (i.wrapping_mul(2_654_435_761) >> 9) as u8 }).collect();
    let files: Vec<(&str, Vec<u8>, u32)> = vec![
        ("plain.txt", b"just bytes".to_vec(), MPQ_FILE_EXISTS),
        ("packed.j", big.clone(), MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS),
        ("secret.j", big.clone(), MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS | MPQ_FILE_ENCRYPTED),
        ("fixed.w3e", big.clone(), MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS | MPQ_FILE_ENCRYPTED | MPQ_FILE_KEY_V2),
        ("one.blp", big[..5000].to_vec(), MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS | MPQ_FILE_SINGLE_UNIT),
    ];
    let mut b = archive::MpqArchiveBuilder::new(&path).options(archive::create::MpqCreateOptions::v1().create_attributes(true));
    for (name, data, flags) in &files {
        b = b.add_file_with_flags(*name, data.clone(), *flags);
    }
    b.build().map_err(|e| e.to_string())?;
    let name = crate::win::new_cstr(&crate::win::fs::guest(&path));
    let out = crate::win::heap::alloc(4);
    if cpu.call(open_archive, &[name, 0, 0, out]) == 0 {
        return Err("Storm can't open the archive".into());
    }
    let h = unsafe { mem::read_u32(out) };
    let mut n = 0;
    let mut checked = 0;
    let result = (|| -> Result<(), String> {
        for (fname, data, flags) in &files {
            let len = data.len() as u32;
            // Whole, in odd parts, a part to the end, past it.
            for parts in [vec![len], vec![1, 4095, 4097, len - 8193], vec![len - 3, 3], vec![len - 3, 4]] {
                let fs = crate::win::new_cstr(fname);
                let (fa, fb) = (crate::win::heap::alloc(4), crate::win::heap::alloc(4));
                cpu.call(open_file, &[h, fs, 0, fa]);
                cpu.call(open_file, &[h, fs, 0, fb]);
                let (a, b) = unsafe { (mem::read_u32(fa), mem::read_u32(fb)) };
                if a == 0 || b == 0 {
                    return Err(format!("{fname}: Storm can't open it"));
                }
                for &part in &parts {
                    let (ba, bb, ra, rb) = (crate::win::heap::alloc(part + 4), crate::win::heap::alloc(part + 4), crate::win::heap::alloc(4), crate::win::heap::alloc(4));
                    let theirs = cpu.call(original, &[a, ba, part, ra, 0, 0, 0]);
                    let ours = read_into(b, bb, part, rb).map(|r| r as u32);
                    let (pa, pb) = unsafe { (mem::read_u32(a + 0x120), mem::read_u32(b + 0x120)) };
                    let (ga, gb) = unsafe { (mem::read_u32(ra), mem::read_u32(rb)) };
                    let (da, db) = unsafe { (mem::slice(ba, ga).to_vec(), mem::slice(bb, gb).to_vec()) };
                    // Its buffer's place and the check's state (on, CRC, state, seen).
                    let (ca, cb) = unsafe { ([0x13c, 0x140, 0x14c, 0x148, 0x150, 0x154].map(|k| mem::read_u32(a + k)), [0x13c, 0x140, 0x14c, 0x148, 0x150, 0x154].map(|k| mem::read_u32(b + k))) };
                    if ours.is_some() && ca != cb {
                        return Err(format!("{fname}: {part} bytes at {pb}: buffer and check {ca:x?}, ours {cb:x?}"));
                    }
                    if ca[2] != 0 {
                        checked += 1;
                    }
                    match ours {
                        // Ours declined: the original's then (past the end,
                        // a flag this Storm reads otherwise).
                        None if pa + part > len || pb + part > len || *flags & !KNOWN != 0 => {}
                        None => return Err(format!("{fname}: {part} bytes at {pb}: ours declined")),
                        Some(r) if r != theirs || pa != pb || ga != gb || da != db => {
                            return Err(format!("{fname}: {part} bytes: Storm returned {theirs}, read {ga} to {pa}; ours {r}, {gb} to {pb}{}", if da != db { ", other bytes" } else { "" }));
                        }
                        Some(_) => n += 1,
                    }
                    for p in [ba, bb, ra, rb] {
                        crate::win::heap::free(p);
                    }
                    if pa + part > len {
                        break;
                    }
                }
                // Overlapped: Storm's thread reads it and sets the event; ours at once.
                for (at, part) in [(0, len.min(3000)), (len / 3, len / 2), (len - 7, 7)] {
                    if *flags & !KNOWN != 0 {
                        break;
                    }
                    let (ba, bb, ra, rb, oa, ob) = (crate::win::heap::alloc(part + 4), crate::win::heap::alloc(part + 4), crate::win::heap::alloc(4), crate::win::heap::alloc(4), crate::win::heap::alloc(20), crate::win::heap::alloc(20));
                    let (ea, eb) = (crate::win::sync::add(crate::win::sync::Obj::Event { manual: true, set: false }), crate::win::sync::add(crate::win::sync::Obj::Event { manual: true, set: false }));
                    for (o, e) in [(oa, ea), (ob, eb)] {
                        unsafe {
                            mem::write(o, &[0u8; 20]);
                            mem::write(o + 8, &at.to_le_bytes());
                            mem::write(o + 0x10, &e.to_le_bytes());
                        }
                    }
                    let (pa, pb) = unsafe { (mem::read_u32(a + 0x120), mem::read_u32(b + 0x120)) };
                    let theirs = cpu.call(original, &[a, ba, part, ra, oa, 0, 0]);
                    let done = crate::win::sync::wait(&[ea], false, 10_000) == 0;
                    let ours = read_at(b, bb, part, rb, ob).map(|r| r as u32);
                    let set = crate::win::sync::wait(&[eb], false, 0) == 0;
                    let (bytes_same, read_same, ov_same) = unsafe { (mem::slice(ba, part) == mem::slice(bb, part), mem::read_u32(ra) == mem::read_u32(rb), mem::slice(oa, 16) == mem::slice(ob, 16)) };
                    let same = bytes_same && read_same && ov_same;
                    if !same {
                        log::error!("{fname} overlapped: bytes {bytes_same}, read {} / {}, OVERLAPPED {:x?} / {:x?}", unsafe { mem::read_u32(ra) }, unsafe { mem::read_u32(rb) }, unsafe { mem::slice(oa, 20) }, unsafe { mem::slice(ob, 20) });
                    }
                    let moved = unsafe { mem::read_u32(a + 0x120) != pa || mem::read_u32(b + 0x120) != pb };
                    if ours != Some(theirs) || !done || !set || !same || moved {
                        return Err(format!("{fname}: {part} bytes at {at} overlapped: Storm returned {theirs} (done {done}), ours {ours:?} (set {set}); same {same}, a place moved {moved}"));
                    }
                    n += 1;
                    for p in [ba, bb, ra, rb, oa, ob] {
                        crate::win::heap::free(p);
                    }
                    crate::win::sync::close(ea);
                    crate::win::sync::close(eb);
                }
                cpu.call(close_file, &[a]);
                cpu.call(close_file, &[b]);
                for p in [fs, fa, fb] {
                    crate::win::heap::free(p);
                }
            }
            // A CRC not (attributes)'s: the read is Storm's, the handle untouched.
            if *flags & !KNOWN == 0 {
                let (fs, fh, bb) = (crate::win::new_cstr(fname), crate::win::heap::alloc(4), crate::win::heap::alloc(len + 4));
                cpu.call(open_file, &[h, fs, 0, fh]);
                let f = unsafe { mem::read_u32(fh) };
                if f != 0 && unsafe { mem::read_u32(f + 0x14c) } != 0 {
                    let entry = unsafe { mem::read_u32(f + 0x118) };
                    let right = unsafe { mem::read_u32(entry + 0x18) };
                    let before = unsafe { mem::slice(f, 0x158).to_vec() };
                    unsafe { mem::write(entry + 0x18, &(!right).to_le_bytes()) };
                    let ours = read_into(f, bb, len, 0);
                    let after = unsafe { mem::slice(f, 0x158).to_vec() };
                    unsafe { mem::write(entry + 0x18, &right.to_le_bytes()) };
                    if ours.is_some() || before != after {
                        return Err(format!("{fname}: its CRC wrong, ours read it ({ours:?}) or changed its handle"));
                    }
                    n += 1;
                }
                cpu.call(close_file, &[f]);
                for p in [fs, fh, bb] {
                    crate::win::heap::free(p);
                }
            }
        }
        if checked == 0 {
            log::warn!("SFileReadFileEx: Storm checked no file against (attributes) here (its checking off): that read untested");
        }
        Ok(())
    })();
    cpu.call(close_archive, &[h]);
    crate::win::heap::free(name);
    crate::win::heap::free(out);
    // (Its archive forgotten: its handle's address may come again.)
    forget(h);
    std::fs::remove_dir_all(&dir).ok();
    result.map(|_| n)
}

pub const READ: Replacement = Replacement {
    eax: false,
    name: "SFileReadFileEx",
    at: 0x1501_B370,
    starts: &[0x8B, 0x44, 0x24, 0x10, 0x83, 0xEC, 0x28],
    pop: 0x1c,
    handler: read_file,
    check: Some(check),
};
