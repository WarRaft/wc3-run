//! Storm.dll's reading of a file in an MPQ archive (1.26a: #291, the
//! reading under SFileReadFile #269 and SFileLoadFile #279) by storm-rs:
//! the first of our own loading's replacements (docs/windows-api.md, "A map's loading"). Storm still finds the file (its archives, their priorities,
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
//! Done here the same.
//! An archive: +8 its path, +0x10c its file's handle, +0x130 where the
//! MPQ starts in its file,
//! +0x13c its blocks (0x2c bytes each: where, packed size, size, flags,
//! as the file has them, the place from the file's start).
//!
//! An overlapped (asynchronous) read, which Storm queues for its own thread
//! (`AUREQUEST`) to read and set its event, is done at once, the event set.
//!
//! A read that ends the check with a CRC not (attributes)'s is done too,
//! then Storm's fatal error 0x85100083 (SErrDisplayError, the file's
//! name, line -4) as Storm gives it: after a read made at once (an archive
//! not read by requests, or one not overlapped); not after an overlapped
//! one its thread reads (it gives it only to a read with a callback).
//!
//! What it leaves goes by Storm's own steps in Rust (`sfile::read_steps`:
//! the sectors read from the archive's file, decrypted, unpacked; requests
//! queued for the thread): a completion's callback, a read by requests past
//! the end, an archive or block storm-rs sees otherwise than Storm, bad
//! data, a flag this Storm doesn't know (a file in one unit, sectors'
//! CRCs, a patch's). Storm's code is only the self-tests' reference (and
//! what a shadowed call left alone runs).

use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::win::msvcr80::bytes;
use crate::{loader, mem};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use storm_rs::MpqArchive;

/// The flags this Storm reads by (exists, imploded, compressed, encrypted,
/// its key adjusted): a file with another (in one unit, sectors' CRCs, a
/// patch's, deleted) goes by Storm's steps (`sfile::read_steps`: 1.26a's
/// Storm doesn't look at them: sectors' CRCs do no harm, a file in one
/// unit has no table of sectors, what's there read as one).
const KNOWN: u32 = 0x8000_0000 | 0x100 | 0x200 | 0x1_0000 | 0x2_0000;

/// The archives opened, by Storm's archive and its path.
static ARCHIVES: Mutex<Option<HashMap<(u32, String), Option<Arc<MpqArchive>>>>> = Mutex::new(None);

/// Files read lately (an archive, a block, its key): their bytes.
static FILES: Mutex<Vec<((u32, u32, u32), Arc<Vec<u8>>)>> = Mutex::new(Vec::new());
const KEPT: usize = 8;

/// Files' sectors' compression methods (an archive, a block, its key).
static METHODS: Mutex<Vec<((u32, u32, u32), Arc<Vec<Option<u8>>>)>> = Mutex::new(Vec::new());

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
                    log::warn!("{path}: storm-rs can't open it ({} at {at:#x}: {e}): read by Storm's steps", host.display());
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
    METHODS.lock().unwrap().retain(|((h, _, _), _)| *h != a);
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
            log::warn!("{}: block {index}: storm-rs can't read it ({e}): read by Storm's steps", m.path);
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
/// reads them; None when it's for Storm's steps (`sfile::read_steps`).
fn read_into(cpu: &mut dyn Cpu, f: u32, buf: u32, size: u32, read: u32) -> Option<u64> {
    read_at(cpu, f, buf, size, read, 0)
}

/// SErrDisplayError (ours, by its address).
const DISPLAY_ERROR: u32 = 0x1501_5E40;

/// `read_into`, or with `overlapped` (an OVERLAPPED: +8 where to read
/// from, +0x10 an event) as Storm reads asynchronously: its requests
/// queued for its thread, which reads them and sets the event (`*read`
/// left 0; an archive not read by requests is read at once, `*read` how
/// much; the file's place not moved, nothing of the OVERLAPPED written,
/// the high half of its place not looked at, its buffer not used); done
/// at once here, the event set.
///
/// Read as Storm does (#291): first what its buffer (+0x138, from +0x13c
/// to +0x140) has; then, the rest less than what's left of the sector (at
/// most 0x1000), that much into its buffer, the rest given from it; else
/// straight in. Each piece read goes into the check against (attributes).
/// Past the file's end: what's there read (ReadSectors stops at its end),
/// given, its place and `*read` moved by it, then Storm's error 0x26 and 0
/// (the check's end not looked at). All worked out before anything is
/// written: a read that's Storm's leaves the handle as it was. The check
/// ended with a CRC not
/// (attributes)'s: all written, then Storm's fatal error (not after an
/// overlapped read of an archive read by requests; shadowed: Storm's).
fn read_at(cpu: &mut dyn Cpu, f: u32, buf: u32, size: u32, read: u32, overlapped: u32) -> Option<u64> {
    let why = |w: &str| {
        log::debug!("read of {size} bytes left to Storm's steps: {w}");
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
        // ReadSectors reads to the file's end at most (nothing from past
        // it). Short, by requests: their thread's way, Storm's.
        piece = if at >= len { &[] } else { &data[at as usize..(at as usize + want as usize).min(data.len())] };
        if (piece.len() as u32) < rest && unsafe { mem::read_u32(field(0x114) + 0x110) } != 0 {
            return why("past its end, by requests");
        }
        if ahead {
            fill = Some(piece);
        }
        out.extend_from_slice(&piece[..(rest as usize).min(piece.len())]);
    }
    // Less than asked for: Storm's error 0x26, 0 (the check's end not
    // looked at).
    let copied = rest.min(piece.len() as u32);
    let short = copied < rest;
    // Storm's reading of the piece (its ReadSectors, 0x15018340): one
    // call; for an archive read by requests, one a request of
    // [0x150495fc] bytes from where it starts, its thread's, in turn.
    let arch = field(0x114);
    let sector = unsafe { mem::read_u32(arch + 0x124) };
    let calls: Vec<(u32, u32)> = if piece.is_empty() {
        Vec::new()
    } else if unsafe { mem::read_u32(arch + 0x110) } != 0 {
        let each = unsafe { mem::read_u32(REQUEST_SIZE) }.max(1);
        (0..(piece.len() as u32).div_ceil(each)).map(|k| (at + k * each, (piece.len() as u32 - k * each).min(each))).collect()
    } else {
        vec![(at, piece.len() as u32)]
    };
    let checking = field(0x14c) != 0;
    let methods = (checking && unsafe { mem::read_u32(field(0x118) + 0xC) } & 0xFF00 == 0x200).then(|| file_methods(f)).flatten();
    let mut sim = Sectors {
        f,
        data: &data,
        sector,
        packed: unsafe { mem::read_u32(field(0x118) + 0xC) } & 0xFF00 != 0,
        checking,
        lossy: &|p: u32| methods.as_ref().is_some_and(|m| m.get((p / sector) as usize).copied().flatten().is_some_and(|b| b & 0xC0 != 0)),
        crc: (field(0x148), field(0x150), field(0x154)),
        cache: unsafe { (mem::read_u32(arch + 0x11C), mem::read_u32(arch + 0x120), mem::read_u32(arch + 0x12C)) },
        cached: false,
    };
    for &(p, n) in &calls {
        sim.read(p, n);
        // After each: the whole file seen in order, the check ended.
        if checking && sim.crc.1 == 2 && sim.crc.2 == len {
            sim.crc = (!sim.crc.0, 4, sim.crc.2);
        }
    }
    let crc = checking.then_some(sim.crc);
    let cache = sim.cached.then_some(sim.cache);
    // (War3X.mpq's (attributes) has 27 of its sounds' wrong: packed by
    // ADPCM, which loses, so Storm gives up checking them.)
    let wrong = !short && matches!(crc, Some((reg, 4, _)) if reg != unsafe { mem::read_u32(field(0x118) + 0x18) });
    let fatal = wrong && (overlapped == 0 || unsafe { mem::read_u32(arch + 0x110) } == 0);
    if fatal && super::shadowing() {
        return why("its CRC isn't (attributes)'s, shadowed");
    }
    if wrong {
        log::debug!("{}: its CRC isn't (attributes)'s{}", String::from_utf8_lossy(&bytes(f + 8)), if fatal { ": Storm's fatal error" } else { "" });
    }
    log::trace!("read of {size} bytes by storm-rs");
    unsafe {
        mem::write(buf, &out);
        if let Some(fill) = fill {
            mem::write(buffer, fill);
            (from, to) = (copied, fill.len() as u32);
        }
        if overlapped == 0 {
            mem::write(f + 0x120, &(pos + copied).to_le_bytes());
            mem::write(f + 0x13c, &from.to_le_bytes());
            mem::write(f + 0x140, &to.to_le_bytes());
        }
        if read != 0 {
            // (Queued, Storm counts nothing.)
            let n = if overlapped != 0 && mem::read_u32(arch + 0x110) != 0 { 0 } else { out.len() as u32 };
            mem::write(read, &n.to_le_bytes());
        }
        if let Some((file, at, n)) = cache {
            mem::write(arch + 0x11C, &file.to_le_bytes());
            mem::write(arch + 0x120, &at.to_le_bytes());
            mem::write(arch + 0x12C, &n.to_le_bytes());
            mem::write(mem::read_u32(arch + 0x128), &data[at as usize..((at + n) as usize).min(data.len())]);
        }
        if let Some((reg, state, seen)) = crc {
            mem::write(f + 0x148, &reg.to_le_bytes());
            mem::write(f + 0x150, &state.to_le_bytes());
            mem::write(f + 0x154, &seen.to_le_bytes());
        }
    }
    if overlapped == 0 && !calls.is_empty() && unsafe { mem::read_u32(arch + 0x110) } != 0 {
        // (Storm makes an event to wait on: CreateEventA clears it.)
        super::sfile::clear_system_error(cpu);
    }
    if overlapped != 0 {
        set_event(unsafe { mem::read_u32(overlapped + 0x10) });
    }
    if short {
        super::sfile::set_error(cpu, 0x26);
        return Some(0);
    }
    if fatal {
        cpu.call(DISPLAY_ERROR, &[0x8510_0083, f + 8, (-4i32) as u32, 0, 0, 1]);
    }
    Some(1)
}

/// A request's size (Storm's thread reads an archive's file in these).
pub(super) const REQUEST_SIZE: u32 = 0x1504_95FC;

/// Storm's ReadSectors (0x15018340) as it touches the check against
/// (attributes) and the archive's one sector kept unpacked (+0x11c the
/// file, +0x120 its place, +0x12c its size, +0x128 its buffer): a read
/// from 0 starts the check (the register ~0, seen 0, state 2); then a
/// head up to a sector's end by the kept sector, whole sectors unpacked,
/// a tail by the kept sector, each part first giving the check up when
/// it isn't where it has seen to, its bytes into the CRC in state 2. A
/// sector unpacked (whole, or kept anew) whose methods are ADPCM's (0x40,
/// 0x80: they lose) gives it up (15017dc0).
struct Sectors<'a> {
    f: u32,
    data: &'a [u8],
    sector: u32,
    /// Packed or imploded (flags & 0xff00).
    packed: bool,
    checking: bool,
    lossy: &'a dyn Fn(u32) -> bool,
    crc: (u32, u32, u32),
    cache: (u32, u32, u32),
    cached: bool,
}

impl Sectors<'_> {
    fn at(&mut self, p: u32) {
        if self.checking && self.crc.1 != 1 && self.crc.2 != p {
            self.crc.1 = 1;
        }
    }

    fn unpacked(&mut self, s: u32) {
        if self.checking && self.crc.1 != 1 && (self.lossy)(s) {
            self.crc.1 = 1;
        }
    }

    fn add(&mut self, p: u32, n: u32) {
        if self.checking && self.crc.1 == 2 {
            let mut h = crc32fast::Hasher::new_with_initial(!self.crc.0);
            h.update(&self.data[p as usize..(p + n) as usize]);
            self.crc.0 = !h.finalize();
            self.crc.2 = self.crc.2.wrapping_add(n);
        }
    }

    /// The kept sector at `s` (the file's, else unpacked and kept): its size.
    fn kept(&mut self, s: u32) -> u32 {
        if self.cache.0 == self.f && self.cache.1 == s {
            return self.cache.2;
        }
        // (A packed file's last sector kept as a whole one: what Storm asked for.)
        self.cache = (self.f, s, if self.packed { self.sector } else { self.sector.min(self.data.len() as u32 - s) });
        self.cached = true;
        self.unpacked(s);
        self.cache.2
    }

    fn read(&mut self, pos: u32, n: u32) {
        let len = self.data.len() as u32;
        if pos >= len {
            return;
        }
        let (mut p, mut left) = (pos, n.min(len - pos));
        if self.checking && p == 0 {
            self.crc = (u32::MAX, 2, 0);
        }
        let s = self.sector;
        if p % s != 0 {
            self.at(p);
            let got = self.kept(p - p % s);
            let k = left.min(s - p % s);
            self.add(p, k);
            (p, left) = (p + k, left - k);
            if got != s || left == 0 {
                return;
            }
        }
        if left == 0 {
            return;
        }
        self.at(p);
        let whole = left & !(s - 1);
        for k in (0..whole).step_by(s as usize) {
            self.unpacked(p + k);
        }
        self.add(p, whole);
        (p, left) = (p + whole, left - whole);
        if left == 0 {
            return;
        }
        self.at(p);
        let got = self.kept(p);
        self.add(p, left.min(got));
    }
}

/// Its sectors' compression methods (storm-rs), for the file whose handle
/// is `f`; kept as its bytes are.
fn file_methods(f: u32) -> Option<Arc<Vec<Option<u8>>>> {
    let (a, entry, key) = unsafe { (mem::read_u32(f + 0x114), mem::read_u32(f + 0x118), mem::read_u32(f + 0x11c)) };
    let m = archive(a)?;
    let off = entry.checked_sub(unsafe { mem::read_u32(a + 0x13c) })?;
    let index = off / 0x2c;
    let id = (a, index, key);
    let mut kept = METHODS.lock().unwrap();
    if let Some((_, v)) = kept.iter().find(|(k, _)| *k == id) {
        return Some(v.clone());
    }
    let v = Arc::new(m.block_sector_methods(index, key).ok()?);
    if kept.len() == KEPT {
        kept.remove(0);
    }
    kept.push((id, v.clone()));
    Some(v)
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

/// SFileReadFileEx's (file, buffer, size, read*, overlapped, one Storm
/// doesn't look at, a completion): no file or buffer and a file on disk
/// as Storm reads them (`sfile::read_plain`), one on disk overlapped
/// (`sfile::read_disk_overlapped`), an archive's file by storm-rs
/// (`read_at`, under Storm's lock); what these leave, and a read queued
/// with a completion (only a queued one calls it), by Storm's steps
/// (`sfile::read_steps`).
pub(super) fn read_ex(cpu: &mut dyn Cpu, args: &[u32; 7]) -> u64 {
    let [f, buf, size, read, overlapped, unused, done] = *args;
    if super::shadowing() {
        // A file's place on disk moves, a queued read's bytes come later:
        // the original's, nothing compared.
        if unused == 0 && done == 0 && overlapped == 0 {
            if let Some(r) = read_at(cpu, f, buf, size, read, 0) {
                return r;
            }
        }
        super::decline();
        return 0;
    }
    if let Some(r) = super::sfile::read_plain(cpu, f, buf, size, read, overlapped) {
        return r as u64;
    }
    let word = |at: u32| unsafe { mem::read_u32(at) };
    let on_disk = word(f + 0x110) != u32::MAX;
    if done == 0 || !on_disk && word(word(f + 0x114) + 0x110) == 0 {
        let r = if on_disk {
            super::sfile::read_disk_overlapped(cpu, f, buf, size, read, overlapped).map(u64::from)
        } else {
            super::sfile::locked(cpu, |cpu| read_at(cpu, f, buf, size, read, overlapped))
        };
        if let Some(r) = r {
            return r;
        }
    }
    super::sfile::read_steps(cpu, f, buf, size, read, overlapped, done) as u64
}

/// A file of `name` in sectors of `sector` bytes as Blizzard's packed
/// sounds are (Storm gives up checking them): a sine's samples, its first
/// and sixth sectors by zlib, the rest by ADPCM (mono, method 0x40);
/// stored, and its bytes as they unpack (ADPCM loses).
fn lossy_file(name: &str, sector: usize) -> Result<(storm_rs::archive::carry::RawFile, Vec<u8>), String> {
    use storm_rs::*;
    let samples: Vec<u8> = (0..20_000u32).flat_map(|i| (((i as f32 * 0.05).sin() * 12000.0) as i16).to_le_bytes()).collect();
    let n = samples.len().div_ceil(sector);
    let mut stored = vec![0u8; (n + 1) * 4];
    let mut unpacked = Vec::new();
    for i in 0..n {
        let part = &samples[i * sector..((i + 1) * sector).min(samples.len())];
        let packed = if i == 0 || i == 5 { compression::compress(part, MPQ_COMPRESSION_ZLIB) } else { compression::adpcm::compress_adpcm(part, 1).map(|d| [&[0x40u8][..], &d].concat()) }.map_err(|e| e.to_string())?;
        let off = stored.len() as u32;
        stored[i * 4..i * 4 + 4].copy_from_slice(&off.to_le_bytes());
        if packed.len() < part.len() {
            unpacked.extend(compression::decompress(&packed, part.len(), MPQ_FILE_COMPRESS).map_err(|e| e.to_string())?);
            stored.extend(packed);
        } else {
            unpacked.extend_from_slice(part);
            stored.extend_from_slice(part);
        }
    }
    let end = stored.len() as u32;
    stored[n * 4..n * 4 + 4].copy_from_slice(&end.to_le_bytes());
    let hash = MpqHash { hash_check_a: hash_string(name, MPQ_HASH_NAME_A), hash_check_b: hash_string(name, MPQ_HASH_NAME_B), locale: 0, platform: 0, flags: 0, block_index: 0 };
    let raw = archive::carry::RawFile {
        entries: vec![(hash, vec![hash_string(name, MPQ_HASH_TABLE_INDEX) % 16])],
        table: 16,
        data: stored,
        file_size: samples.len() as u32,
        flags: MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS,
        keyed: None,
        crc32: crc32fast::hash(&unpacked),
        file_time: 0,
        md5: [0; 16],
    };
    Ok((raw, unpacked))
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
    let (raw, unpacked) = lossy_file("lossy.wav", 0x1000)?;
    b = b.add_raw(raw);
    b.build().map_err(|e| e.to_string())?;
    let mut files = files;
    files.push(("lossy.wav", unpacked, MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS));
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
                    let ours = read_into(cpu, b, bb, part, rb).map(|r| r as u32);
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
                // In a row on one handle, Storm's all, then ours (the
                // archive's kept sector found again): the same each time,
                // the kept sector too.
                if parts.len() == 1 && *flags & !KNOWN == 0 {
                    let seek = export(271)?;
                    let run = |cpu: &mut dyn Cpu, f: u32, ours: bool| -> Vec<(u32, u32, u32, Vec<u8>, [u32; 5], (bool, u32, u32, Vec<u8>))> {
                        let arch = unsafe { mem::read_u32(f + 0x114) };
                        cpu.call(seek, &[f, 0, 0, 0]);
                        let mut pos = 0;
                        let mut v = Vec::new();
                        // (Twice from 0 over a sector's end: the second
                        // time its tail's sector kept, not unpacked again.)
                        for (k, want) in [0x1010u32, 0x1010, 0x10, 0x2000, 0x20, 0x3000, 0x40, 0x1001, len].into_iter().enumerate() {
                            if k < 2 {
                                cpu.call(seek, &[f, 0, 0, 0]);
                                pos = 0;
                            }
                            let part = want.min(len - pos);
                            if part == 0 {
                                break;
                            }
                            let (bf, rf) = (crate::win::heap::alloc(part + 4), crate::win::heap::alloc(4));
                            let r = if ours { read_into(cpu, f, bf, part, rf).unwrap_or(0xDEAD) } else { cpu.call(original, &[f, bf, part, rf, 0, 0, 0]) as u64 } as u32;
                            let got = unsafe { mem::read_u32(rf) };
                            let w = unsafe { [0x13c, 0x140, 0x148, 0x150, 0x154].map(|k| mem::read_u32(f + k)) };
                            let kept = unsafe { (mem::read_u32(arch + 0x11c) == f, mem::read_u32(arch + 0x120), mem::read_u32(arch + 0x12c), mem::slice(mem::read_u32(arch + 0x128), mem::read_u32(arch + 0x12c).min(len.saturating_sub(mem::read_u32(arch + 0x120)))).to_vec()) };
                            v.push((r, unsafe { mem::read_u32(f + 0x120) }, got, unsafe { mem::slice(bf, got) }.to_vec(), w, kept));
                            crate::win::heap::free(bf);
                            crate::win::heap::free(rf);
                            pos += part;
                        }
                        v
                    };
                    let theirs = run(cpu, a, false);
                    let ours = run(cpu, b, true);
                    for (i, (t, o)) in theirs.iter().zip(&ours).enumerate() {
                        if t != o {
                            return Err(format!("{fname}: in a row, read {i}: Storm returned {} at {:#x} read {} words {:x?} kept ({}, {:#x}, {:#x}); ours {} at {:#x} read {} words {:x?} kept ({}, {:#x}, {:#x}); bytes the same {}, kept bytes the same {}", t.0, t.1, t.2, t.4, t.5.0, t.5.1, t.5.2, o.0, o.1, o.2, o.4, o.5.0, o.5.1, o.5.2, t.3 == o.3, t.5.3 == o.5.3));
                        }
                        n += 1;
                    }
                    cpu.call(seek, &[a, 0, 0, 0]);
                    cpu.call(seek, &[b, 0, 0, 0]);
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
                    let ours = read_at(cpu, b, bb, part, rb, ob).map(|r| r as u32);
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
            // A CRC not (attributes)'s: read whole, in two parts, and
            // overlapped from 0, by Storm and by ours, SErrDisplayError
            // quieted: the bytes, the handles' words and its calls the same.
            if *flags & !KNOWN == 0 {
                let fs = crate::win::new_cstr(fname);
                for (k, pieces) in [vec![len], vec![len / 2, len - len / 2], vec![0]].into_iter().enumerate() {
                    let (fa, fb) = (crate::win::heap::alloc(4), crate::win::heap::alloc(4));
                    cpu.call(open_file, &[h, fs, 0, fa]);
                    cpu.call(open_file, &[h, fs, 0, fb]);
                    let (a, b) = unsafe { (mem::read_u32(fa), mem::read_u32(fb)) };
                    if a == 0 || b == 0 || unsafe { mem::read_u32(a + 0x14c) } == 0 {
                        for f in [a, b] {
                            if f != 0 {
                                cpu.call(close_file, &[f]);
                            }
                        }
                        crate::win::heap::free(fa);
                        crate::win::heap::free(fb);
                        break;
                    }
                    let entry = unsafe { mem::read_u32(a + 0x118) };
                    let right = unsafe { mem::read_u32(entry + 0x18) };
                    unsafe { mem::write(entry + 0x18, &(!right).to_le_bytes()) };
                    let (ba, bb, ra, rb, oa, ob) = (crate::win::heap::alloc(len + 4), crate::win::heap::alloc(len + 4), crate::win::heap::alloc(4), crate::win::heap::alloc(4), crate::win::heap::alloc(20), crate::win::heap::alloc(20));
                    let mut out = Ok(());
                    for (i, &part) in pieces.iter().enumerate() {
                        let over = k == 2;
                        let part = if over { len } else { part };
                        let (ea, eb) = (crate::win::sync::add(crate::win::sync::Obj::Event { manual: true, set: false }), crate::win::sync::add(crate::win::sync::Obj::Event { manual: true, set: false }));
                        for (o, e) in [(oa, ea), (ob, eb)] {
                            unsafe {
                                mem::write(o, &[0u8; 20]);
                                mem::write(o + 0x10, &e.to_le_bytes());
                            }
                        }
                        let (theirs, nt) = super::serr::quietly(|| cpu.call(original, &[a, ba, part, ra, if over { oa } else { 0 }, 0, 0]));
                        if over {
                            crate::win::sync::wait(&[ea], false, 10_000);
                        }
                        let (ours, no) = super::serr::quietly(|| read_at(cpu, b, bb, part, rb, if over { ob } else { 0 }).map(|r| r as u32));
                        let words = |f: u32| unsafe { [0x120, 0x13c, 0x140, 0x148, 0x150, 0x154].map(|w| mem::read_u32(f + w)) };
                        let same = unsafe { mem::slice(ba, len) == mem::slice(bb, len) && mem::read_u32(ra) == mem::read_u32(rb) };
                        if ours != Some(theirs) || nt != no || words(a) != words(b) || !same {
                            out = Err(format!("{fname}: its CRC wrong, piece {i} of {k} ({part} bytes): Storm returned {theirs} and called SErrDisplayError {nt} times, words {:x?}; ours {ours:?}, {no}, {:x?}; bytes and read the same {same}", words(a), words(b)));
                            break;
                        }
                        n += 1;
                        crate::win::sync::close(ea);
                        crate::win::sync::close(eb);
                    }
                    unsafe { mem::write(entry + 0x18, &right.to_le_bytes()) };
                    cpu.call(close_file, &[a]);
                    cpu.call(close_file, &[b]);
                    for p in [fa, fb, ba, bb, ra, rb, oa, ob] {
                        crate::win::heap::free(p);
                    }
                    out?;
                }
                crate::win::heap::free(fs);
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
    result?;
    let m = super::sfile::check_disk_overlapped(cpu, original).map_err(|e| format!("a file on disk overlapped: {e}"))?;
    log::info!("SFileReadFileEx: a file on disk overlapped, {m} cases the same as Storm's thread's");
    let k = super::sfile::check_steps(cpu, original)?;
    Ok(n + m + k)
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
