//! Storm.dll's closing of an archive (1.26a: SFileCloseArchive #252, and
//! under it SFileCloseFile #253's work for an archive in another's file)
//! and its loading of a file whole (SFileLoadFile #279, below: finding it
//! as SFileOpenFileEx #268 does) in Rust: Storm's steps as its code takes them; what they call of the
//! system (its lock, `CloseHandle`) through Storm's imports and its memory
//! freed by its SMemFree (#403: Storm's own heap), in the same order.
//!
//! An archive: +0 its link in Storm's list of archives (TSLink: the
//! previous link, the next: a node's address plus the list's offset, or
//! not of a terminator), +0x10c its file's handle, +0x128, +0x138, +0x13c,
//! +0x140 its tables, +0x148 its references, +0x14c the file it's in
//! (an archive in another's), +0x150 the archive it shares (opened again).
//! A file: +0 its link, +0x10c, +0x12c, +0x138 its buffers, +0x110 its own
//! disk file, +0x114 its archive, +0x144 its references.
//!
//! A null archive (Storm unlinks a list's head of its own then) is the
//! original's.

use super::softfloat::Floats;
use crate::cpu::{Call, Cpu};
use crate::mem;
use std::sync::Arc;

/// Storm's lock of its archives and files.
const LOCK: u32 = 0x1504_C420;
/// Storm's imports: EnterCriticalSection, LeaveCriticalSection, CloseHandle.
const ENTER: u32 = 0x1504_10F8;
const LEAVE: u32 = 0x1504_10E8;
const CLOSE_HANDLE: u32 = 0x1504_1138;
/// SMemFree(ptr, file, line, flags) and the names it's given.
const FREE: u32 = 0x1502_4880;
const DELETE: u32 = 0x1504_1B7C;
const SFILE_CPP: u32 = 0x1504_373C;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) {
    let f = rd(slot);
    cpu.call(f, args);
}

fn free(cpu: &mut dyn Cpu, p: u32, file: u32, line: u32) {
    cpu.call(FREE, &[p, file, line, 0]);
}

/// A TSLink taken out of its list.
fn unlink(link: u32) {
    let prev = rd(link);
    if prev == 0 {
        return;
    }
    let next = rd(link + 4);
    let at = if (next as i32) > 0 { next.wrapping_add(link.wrapping_sub(rd(prev + 4))) } else { !next };
    wr(at, prev);
    wr(rd(link) + 4, rd(link + 4));
    wr(link, 0);
    wr(link + 4, 0);
}

/// An archive's own (0x15019740): its file closed and tables freed when it
/// shares none, then unlinked.
fn destroy_archive(cpu: &mut dyn Cpu, a: u32) {
    if rd(a + 0x150) == 0 {
        let h = rd(a + 0x10C);
        if h != u32::MAX && rd(a + 0x14C) == 0 {
            import(cpu, CLOSE_HANDLE, &[h]);
        }
        for (off, line) in [(0x128, 0x260), (0x138, 0x261), (0x13C, 0x269), (0x140, 0x26A)] {
            let p = rd(a + off);
            if p != 0 {
                free(cpu, p, SFILE_CPP, line);
            }
        }
    }
    unlink(a);
}

/// One reference fewer to the archive `a`: destroyed and freed at none.
fn release_archive(cpu: &mut dyn Cpu, a: u32) {
    let n = rd(a + 0x148).wrapping_sub(1);
    wr(a + 0x148, n);
    if n == 0 {
        destroy_archive(cpu, a);
        free(cpu, a, DELETE, u32::MAX);
    }
}

/// A file's own (0x15019900).
fn destroy_file(cpu: &mut dyn Cpu, f: u32) {
    let h = rd(f + 0x110);
    if h != u32::MAX {
        import(cpu, CLOSE_HANDLE, &[h]);
    }
    let a = rd(f + 0x114);
    if a != 0 {
        wr(a + 0x11C, 0);
    }
    for (off, line) in [(0x12C, 0x14B), (0x138, 0x14C)] {
        let p = rd(f + off);
        if p != 0 {
            free(cpu, p, SFILE_CPP, line);
        }
    }
    let a = rd(f + 0x114);
    if a != 0 {
        release_archive(cpu, a);
    }
    let p = rd(f + 0x10C);
    if p != 0 {
        free(cpu, p, SFILE_CPP, 0x14E);
    }
    unlink(f);
}

/// SFileCloseFile's work (0x1501a0a0) for a file that isn't null.
fn close_file(cpu: &mut dyn Cpu, f: u32) {
    import(cpu, ENTER, &[LOCK]);
    unlink(f);
    let n = rd(f + 0x144).wrapping_sub(1);
    wr(f + 0x144, n);
    if n == 0 {
        destroy_file(cpu, f);
        free(cpu, f, DELETE, u32::MAX);
    }
    import(cpu, LEAVE, &[LOCK]);
}

/// `SFileCloseArchive(a)` for an archive that isn't null: 1.
pub fn close_archive(cpu: &mut dyn Cpu, a: u32) -> u32 {
    import(cpu, ENTER, &[LOCK]);
    let file = rd(a + 0x14C);
    if file != 0 {
        close_file(cpu, file);
    } else {
        let shared = rd(a + 0x150);
        if shared != 0 {
            release_archive(cpu, shared);
        }
    }
    unlink(a);
    release_archive(cpu, a);
    import(cpu, LEAVE, &[LOCK]);
    1
}

thread_local! {
    /// What the stand-ins saw: which (0 Enter, 1 Leave, 2 CloseHandle,
    /// 3 SMemFree) and the arguments.
    static SEEN: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn seen(which: u32, c: &mut Call, n: u32) -> u64 {
    let mut v = vec![which];
    v.extend((0..n).map(|i| c.arg(i)));
    SEEN.with(|s| s.borrow_mut().push(v));
    1
}

/// Storm's and ours on the same archives made up in a page (an archive,
/// the one it shares, the file it's in and that file's archive: their
/// references, handles, tables, links of each kind), the system's and
/// SMemFree's calls stand-ins that note them: the calls and the page the
/// same.
pub fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let stand = |cpu: &mut dyn Cpu, which: u32, n: u32| cpu.thunk(4 * n as u16, Arc::new(move |c: &mut Call| seen(which, c, n))).map_err(|e| e.to_string());
    let (enter, leave, close, free_s) = (stand(cpu, 0, 1)?, stand(cpu, 1, 1)?, stand(cpu, 2, 1)?, stand(cpu, 3, 4)?);
    let slots = [(ENTER, enter), (LEAVE, leave), (CLOSE_HANDLE, close)];
    let kept_slots: Vec<u32> = slots.iter().map(|&(s, _)| rd(s)).collect();
    let mut kept = [0u8; 5];
    let mut j = [0xE9, 0, 0, 0, 0];
    j[1..].copy_from_slice(&free_s.wrapping_sub(FREE + 5).to_le_bytes());
    unsafe {
        kept.copy_from_slice(mem::slice(FREE, 5));
        mem::write(FREE, &j);
    }
    for &(s, t) in &slots {
        wr(s, t);
    }
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let (a, shared, file, file_archive) = (page, page + 0x200, page + 0x400, page + 0x600);
    let mut fl = Floats(0x5EED_0252_0000_0001);
    let n = 20_000;
    let mut r = Ok(n);
    for i in 0..n {
        unsafe { mem::write(page, &[0u8; 0x2000]) };
        // A link: none, a terminator's (not of its target), a node's (its
        // address and the offset at the previous link's +4).
        let link = |fl: &mut Floats, at: u32, k: u32| {
            let prev = page + 0x800 + 0x10 * k;
            let target = page + 0x900 + 0x10 * k;
            match fl.bits() % 3 {
                0 => {}
                1 => {
                    wr(at, prev);
                    wr(at + 4, !target);
                }
                _ => {
                    let off = fl.bits() % 0x40;
                    wr(prev + 4, off);
                    wr(at, prev);
                    wr(at + 4, target.wrapping_add(off).wrapping_sub(at));
                }
            }
        };
        let ptr = |fl: &mut Floats| if fl.bits() % 2 == 0 { 0 } else { 0x0770_0000 + fl.bits() % 0x1000 };
        let refs = |fl: &mut Floats| 1 + fl.bits() % 2;
        let handle = |fl: &mut Floats| if fl.bits() % 2 == 0 { u32::MAX } else { 0x4400 + fl.bits() % 0x100 };
        for (k, x) in [a, shared, file_archive].into_iter().enumerate() {
            link(&mut fl, x, k as u32);
            wr(x + 0x10C, handle(&mut fl));
            for off in [0x11C, 0x128, 0x138, 0x13C, 0x140] {
                wr(x + off, ptr(&mut fl));
            }
            wr(x + 0x148, refs(&mut fl));
            if x != a && fl.bits() % 4 == 0 {
                wr(x + 0x150, 0x0880_0000);
            }
            if x != a && fl.bits() % 4 == 0 {
                wr(x + 0x14C, 0x0990_0000);
            }
        }
        link(&mut fl, file, 3);
        wr(file + 0x10C, ptr(&mut fl));
        wr(file + 0x110, handle(&mut fl));
        wr(file + 0x114, if fl.bits() % 3 == 0 { 0 } else { file_archive });
        wr(file + 0x12C, ptr(&mut fl));
        wr(file + 0x138, ptr(&mut fl));
        wr(file + 0x144, refs(&mut fl));
        match fl.bits() % 3 {
            0 => wr(a + 0x14C, file),
            1 => wr(a + 0x150, shared),
            _ => {}
        }
        let before = unsafe { mem::slice(page, 0x2000) }.to_vec();
        let te = cpu.call(CLOSE_ARCHIVE_AT, &[a]);
        let theirs = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
        let t = unsafe { mem::slice(page, 0x2000) }.to_vec();
        unsafe { mem::write(page, &before) };
        let oe = close_archive(cpu, a);
        let ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
        let o = unsafe { mem::slice(page, 0x2000) }.to_vec();
        if te != oe || theirs != ours || t != o {
            let at = t.iter().zip(&o).position(|(x, y)| x != y);
            r = Err(format!("case {i}: EAX Storm's {te}, ours {oe}; calls Storm's {theirs:x?}, ours {ours:x?}; the page differs at {at:x?}"));
            break;
        }
    }
    mem::unmap(page);
    unsafe { mem::write(FREE, &kept) };
    for (&(s, _), &v) in slots.iter().zip(&kept_slots) {
        wr(s, v);
    }
    r
}

/// SFileCloseArchive's address (its replacement is `assets`', which closes
/// a map's assets with it).
pub const CLOSE_ARCHIVE_AT: u32 = 0x1501_A230;

// SFileLoadFile (#279): a file found in Storm's archives (as
// SFileOpenFileEx #268 finds one, 0x15018e20), read whole into Storm's
// memory (SMemAlloc #401) with `extra` zeros after it.

/// Storm's crypt table (0x500 words, made as the first file is opened).
const CRYPT: u32 = 0x1504_C2E4;
/// Its first archive (in priority order; not one: not above 0).
const FIRST: u32 = 0x1504_9610;
/// Files on disk before the archives (1 and 2: SFileSetBasePath's ways).
const DIRECT: u32 = 0x1504_C2F0;
/// The locale (a word, the language; at +2 a byte, the platform).
const LOCALE: u32 = 0x1504_C414;
/// What's called for each file opened (the name and +4 its argument).
const OPENED: u32 = 0x1504_C418;
/// Its files checked against (attributes) (not 0: on).
const CHECKING: u32 = 0x1505_7714;
/// SErrSetLastError's own copy of the error, and SetLastError.
const ERROR: u32 = 0x1504_C008;
const SET_LAST_ERROR: u32 = 0x1504_119C;
/// SMemAlloc(size, file, line, flags).
const ALLOC: u32 = 0x1502_5F30;

/// SErrSetLastError (0x15015720).
fn set_error(cpu: &mut dyn Cpu, code: u32) {
    wr(ERROR, code);
    import(cpu, SET_LAST_ERROR, &[code]);
}

/// Storm's hash of a name (0x150175e0): its characters upper-cased (the C
/// library's toupper of each, signed: the ASCII letters) through the crypt
/// table's `kind`-th part.
fn hash(name: &[u8], kind: u32) -> u32 {
    let table = rd(CRYPT);
    let (mut a, mut b) = (0x7FED_7FEDu32, 0xEEEE_EEEEu32);
    for &c in name {
        let c = c.to_ascii_uppercase() as u32;
        a = rd(table + 4 * (kind * 0x100 + c)) ^ a.wrapping_add(b);
        b = b.wrapping_mul(33).wrapping_add(c).wrapping_add(a).wrapping_add(3);
    }
    a
}

/// The entry of `name` in archive `a`'s hash table (0x15017860): from its
/// first hash's place on to an empty one (or round), not a deleted one;
/// one of the locale's language and platform at once, else the last one
/// whose language and platform are the locale's or neutral.
fn hash_entry(a: u32, name: &[u8], language: u16, platform: u8) -> Option<u32> {
    let (first, b, c) = (hash(name, 0), hash(name, 1), hash(name, 2));
    let table = rd(a + 0x140);
    let mask = rd(rd(a + 0x138) + 0x18).wrapping_sub(1);
    let start = first & mask;
    let at = |i: u32| table.wrapping_add(i << 4);
    let mut i = start;
    let mut found = None;
    if rd(at(i) + 0xC) == u32::MAX {
        return None;
    }
    loop {
        let e = at(i);
        if rd(e) == b && rd(e + 4) == c && rd(e + 0xC) != 0xFFFF_FFFE {
            let (lang, plat) = unsafe { (u16::from_le_bytes([mem::slice(e + 8, 2)[0], mem::slice(e + 9, 1)[0]]), mem::slice(e + 0xA, 1)[0]) };
            if lang == language && plat == platform {
                return Some(i);
            }
            if (lang == 0 || lang == language) && (plat == 0 || plat == platform) {
                found = Some(i);
            }
        }
        i = (i + 1) & mask;
        if i == start || rd(at(i) + 0xC) == u32::MAX {
            return found;
        }
    }
}

/// Where Storm finds `name` in its archives (0x15018e20, none on disk):
/// the archive (the one shared, for an archive opened again) and its
/// block's entry; else Storm's error (2: none has it, 0x3ee: its entry's
/// block isn't one that exists). None: it's the original's (too long a
/// name with a prefix).
fn find(name: &[u8]) -> Option<Result<(u32, u32), u32>> {
    let (language, platform) = unsafe { (u16::from_le_bytes([mem::slice(LOCALE, 1)[0], mem::slice(LOCALE + 1, 1)[0]]), mem::slice(LOCALE + 2, 1)[0]) };
    let mut a = rd(FIRST);
    while (a as i32) > 0 {
        if (rd(a + 0x258) as i32) <= 0 {
            let at = if rd(a + 0x150) != 0 { rd(a + 0x150) } else { a };
            // A prefix (+0x154): the name under it.
            let prefix = crate::win::msvcr80::bytes(a + 0x154);
            let full: Vec<u8>;
            let looked = if prefix.is_empty() {
                name
            } else {
                if prefix.len() + 1 + name.len() > 0x103 {
                    return None;
                }
                full = [prefix, b"\\", name].concat();
                &full
            };
            if let Some(i) = hash_entry(at, looked, language, platform) {
                let block = rd(rd(at + 0x140) + (i << 4) + 0xC);
                let entry = block.wrapping_mul(0x2C).wrapping_add(rd(at + 0x13C));
                if (rd(entry + 0xC) as i32) >= 0 {
                    return Some(Err(0x3EE));
                }
                return Some(Ok((at, entry)));
            }
        }
        a = rd(a + 4);
    }
    Some(Err(2))
}

/// A file's key as Storm makes it (0x15019b60): of its name after the
/// last ':' and of that after the last '\', adjusted by its place in the
/// archive and its size when its block says so.
fn key(name: &[u8], a: u32, entry: u32) -> u32 {
    let after = |s: &[u8], c: u8| s.iter().rposition(|&x| x == c).map_or(s, |i| &s[i + 1..]).to_vec();
    let base = after(&after(name, b':'), b'\\');
    let k = hash(&base, 3);
    if rd(entry + 0xC) & 0x2_0000 != 0 { rd(entry).wrapping_sub(rd(a + 0x130)).wrapping_add(k) ^ rd(entry + 8) } else { k }
}

/// `SFileLoadFile(name, void** buffer, size*, extra, overlapped)` as
/// Storm does it (0x1501b7e0 over SFileOpenFileEx, SFileReadFileEx,
/// SFileCloseFile): the file found, opened (its archive's references one
/// more), Storm's callback for a file opened called, its size, a buffer
/// of it and `extra` more, the file read into it, the zeros, closed (the
/// archive's sector kept for a file +0x11c forgotten); the found
/// file's bytes storm-rs's (`mpq`); an overlapped read (the game's
/// loading's way) done at once, its event set. None: it's the original's
/// (files on disk first, or no archive; overlapped from elsewhere than
/// 0; the crypt table not
/// made; a block storm-rs doesn't read as Storm, its CRC not
/// (attributes)').
pub fn load_file(cpu: &mut dyn Cpu, name: u32, buffer: u32, size: u32, extra: u32, overlapped: u32) -> Option<u32> {
    let direct = rd(DIRECT);
    if direct & 3 != 0 || (rd(FIRST) as i32 <= 0 && direct == 0) || rd(CRYPT) == 0 {
        return None;
    }
    // Overlapped: read from its +8 (+12 the high half) by Storm's thread,
    // its event (+0x10) set when it's done; here at once. From 0 only.
    if overlapped != 0 && (rd(overlapped + 8) != 0 || rd(overlapped + 12) != 0) {
        return None;
    }
    if buffer == 0 || name == 0 {
        if buffer != 0 {
            wr(buffer, 0);
        }
        set_error(cpu, 0x57);
        return Some(0);
    }
    let n = crate::win::msvcr80::bytes(name);
    if n.is_empty() {
        wr(buffer, 0);
        if size != 0 {
            wr(size, 0);
        }
        set_error(cpu, 0x57);
        return Some(0);
    }
    import(cpu, ENTER, &[LOCK]);
    let found = match find(n) {
        None => {
            import(cpu, LEAVE, &[LOCK]);
            return None;
        }
        Some(Err(code)) => {
            wr(buffer, 0);
            if size != 0 {
                wr(size, 0);
            }
            set_error(cpu, code);
            import(cpu, LEAVE, &[LOCK]);
            return Some(0);
        }
        Some(Ok(f)) => f,
    };
    let (a, entry) = found;
    let len = rd(entry + 8);
    let data = if len == 0 {
        None
    } else {
        let Some(d) = super::mpq::block_bytes(a, entry, key(n, a, entry), false).filter(|d| d.len() as u32 == len) else {
            import(cpu, LEAVE, &[LOCK]);
            return None;
        };
        // The check against (attributes): a CRC not its is Storm's error.
        let crc = rd(entry + 0x18);
        if crc != 0 && rd(CHECKING) != 0 && crc32fast::hash(&d) != crc {
            log::debug!("{}: its CRC isn't (attributes)'s", String::from_utf8_lossy(n));
            import(cpu, LEAVE, &[LOCK]);
            return None;
        }
        Some(d)
    };
    wr(buffer, 0);
    if size != 0 {
        wr(size, 0);
    }
    import(cpu, LEAVE, &[LOCK]);
    let opened = rd(OPENED);
    if opened != 0 {
        cpu.call(opened, &[name, rd(OPENED + 4)]);
    }
    let p = cpu.call(ALLOC, &[len.wrapping_add(extra), SFILE_CPP, 0xFE8, 0]);
    if p == 0 {
        set_error(cpu, 0x57);
    } else {
        if let Some(d) = &data {
            unsafe { mem::write(p, d) };
        }
        if extra != 0 {
            unsafe { mem::write(p + len, &vec![0u8; extra as usize]) };
        }
        wr(buffer, p);
        if size != 0 {
            wr(size, len);
        }
        if overlapped != 0 {
            super::mpq::set_event(rd(overlapped + 0x10));
        }
    }
    import(cpu, ENTER, &[LOCK]);
    wr(a + 0x11C, 0);
    import(cpu, LEAVE, &[LOCK]);
    Some((p != 0) as u32)
}

fn load(c: &mut Call) -> u64 {
    let args: Vec<u32> = (0..5).map(|i| c.arg(i)).collect();
    if let Some(r) = load_file(c.cpu, args[0], args[1], args[2], args[3], args[4]) {
        return r as u64;
    }
    log::debug!("SFileLoadFile({}) left to Storm (direct {}, first {:#x}, crypt {:#x}, overlapped {:#x})", String::from_utf8_lossy(crate::win::msvcr80::bytes(args[0])), rd(DIRECT), rd(FIRST), rd(CRYPT), args[4]);
    let original = super::original_of(LOAD_FILE.name).expect("the original's way");
    c.cpu.call(original, &args) as u64
}

pub const LOAD_FILE: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileLoadFile",
    at: 0x1501_CF30,
    starts: &[0x8B, 0x15, 0xF0, 0xC2, 0x04, 0x15],
    pop: 0x14,
    handler: load,
    check: Some(check_load),
};

/// A name in the guest's memory, as its bytes.
fn guest_name(s: &[u8]) -> u32 {
    let p = crate::win::heap::alloc(s.len() as u32 + 1);
    unsafe {
        mem::write(p, s);
        mem::write(p + s.len() as u32, &[0]);
    }
    p
}

/// Storm's and ours on two archives made by storm-rs and opened by
/// Storm (SFileOpenArchive, the first over the second): files of every
/// kind (packed, encrypted, their key adjusted, in one unit, empty, under
/// a directory, with a ':', in several locales, in both archives, in one),
/// names of other case, with '/', of bytes above 0x7f, missing, empty,
/// none; the locale, the platform of the entries, a prefix, an archive
/// disabled, the checking against (attributes), a CRC wrong, files on
/// disk first, Storm's callback for files opened, no size or no buffer
/// asked, zeros after it, overlapped (Storm's thread waited for): what's
/// returned, its event, the bytes, the size, Storm's
/// error, the callback's calls and the archives' fields the same; ours
/// declines only where it should.
pub fn check_load(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use storm_rs::*;
    let storm = crate::loader::find("storm.dll").ok_or("no Storm")?;
    let export = |n: u32| crate::loader::export(storm, &format!("#{n}")).ok_or(format!("Storm has no #{n}"));
    let (open_archive, close_archive_s) = (export(266)?, export(252)?);
    let original = super::original_of(LOAD_FILE.name).ok_or("no original")?;
    let dir = std::env::temp_dir().join(format!("wc3run-load-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let big: Vec<u8> = (0..40_000u32).map(|i| if i < 20_000 { (i % 13) as u8 } else { (i.wrapping_mul(2_654_435_761) >> 9) as u8 }).collect();
    let packed = MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS;
    let a_files: Vec<(&str, Vec<u8>, u32, u16)> = vec![
        ("plain.txt", b"just bytes".to_vec(), MPQ_FILE_EXISTS, 0),
        ("packed.j", big.clone(), packed, 0),
        ("secret.j", big[..30_000].to_vec(), packed | MPQ_FILE_ENCRYPTED, 0),
        ("Units\\fixed.w3e", big[..9000].to_vec(), packed | MPQ_FILE_ENCRYPTED | MPQ_FILE_KEY_V2, 0),
        ("c:dir\\colon.j", big[100..7000].to_vec(), packed | MPQ_FILE_ENCRYPTED | MPQ_FILE_KEY_V2, 0),
        ("one.blp", big[..5000].to_vec(), packed | MPQ_FILE_SINGLE_UNIT, 0),
        ("empty.txt", Vec::new(), MPQ_FILE_EXISTS, 0),
        ("both.txt", b"of the first".to_vec(), MPQ_FILE_EXISTS, 0),
        ("pre\\plain.txt", b"under its prefix".to_vec(), MPQ_FILE_EXISTS, 0),
        ("\u{e9}t\u{e9}.txt", b"high".to_vec(), MPQ_FILE_EXISTS, 0),
        ("loc.txt", b"neutral".to_vec(), MPQ_FILE_EXISTS, 0),
        ("loc.txt", b"english".to_vec(), MPQ_FILE_EXISTS, 0x409),
        ("loc.txt", b"german".to_vec(), packed, 0x407),
    ];
    let b_files: Vec<(&str, Vec<u8>, u32, u16)> = vec![
        ("both.txt", b"of the second".to_vec(), MPQ_FILE_EXISTS, 0),
        ("onlyb.txt", big[..3000].to_vec(), packed, 0),
        ("loc.txt", b"russian".to_vec(), MPQ_FILE_EXISTS, 0x419),
    ];
    let mut handles = Vec::new();
    for (k, files) in [&a_files, &b_files].into_iter().enumerate() {
        let path = dir.join(format!("{k}.mpq"));
        let mut b = archive::MpqArchiveBuilder::new(&path).options(archive::create::MpqCreateOptions::v1().create_attributes(k == 0));
        for (name, data, flags, locale) in files {
            b = b.add_file_localized(*name, data.clone(), *flags, *locale);
        }
        b.build().map_err(|e| e.to_string())?;
        let (name, out) = (crate::win::new_cstr(&crate::win::fs::guest(&path)), crate::win::heap::alloc(4));
        let ok = cpu.call(open_archive, &[name, 2 - k as u32, 0, out]);
        handles.push(rd(out));
        crate::win::heap::free(name);
        crate::win::heap::free(out);
        if ok == 0 {
            return Err(format!("Storm can't open {}", path.display()));
        }
    }
    let (a, b) = (handles[0], handles[1]);
    let pool: Vec<&[u8]> = vec![
        b"plain.txt", b"PLAIN.TXT", b"packed.j", b"secret.j", b"Units\\fixed.w3e", b"units\\FIXED.W3E", b"Units/fixed.w3e", b"c:dir\\colon.j", b"C:DIR\\COLON.J", b"one.blp", b"empty.txt", b"both.txt", b"onlyb.txt",
        b"loc.txt", b"pre\\plain.txt", b"missing.txt", b"", "\u{e9}t\u{e9}.txt".as_bytes(), "\u{c9}T\u{c9}.TXT".as_bytes(), b"(attributes)", b"(listfile)",
    ];
    let names: Vec<u32> = pool.iter().map(|s| guest_name(s)).collect();
    let callback = cpu.thunk(8, Arc::new(|c: &mut Call| seen(9, c, 2))).map_err(|e| e.to_string())?;
    let (slots, table_of) = (crate::win::heap::alloc(8), |x: u32| (rd(x + 0x140), rd(rd(x + 0x138) + 0x18) * 16));
    let kept: Vec<u32> = [DIRECT, LOCALE, OPENED, OPENED + 4, CHECKING].iter().map(|&g| rd(g)).collect();
    let mut fl = Floats(0x5EED_0279_0000_0001);
    let (mut n, mut declined) = (0, 0);
    let trials = 4000;
    let result = (|| -> Result<(), String> {
        for t in 0..trials {
            let pick = fl.bits() as usize % pool.len();
            let name = if fl.bits() % 40 == 0 { 0 } else { names[pick] };
            let (buf, size) = (if fl.bits() % 40 == 0 { 0 } else { slots }, if fl.bits() % 5 == 0 { 0 } else { slots + 4 });
            let extra = [0, 1, 4, 13][fl.bits() as usize % 4];
            let direct = if fl.bits() % 20 == 0 { 1 + fl.bits() % 2 } else { 0 };
            let language = [0u16, 0x409, 0x407, 0x419][fl.bits() as usize % 4];
            let platform = (fl.bits() % 2) as u8;
            let checking = fl.bits() % 2;
            let (table, len) = table_of(a);
            let table_kept = unsafe { mem::slice(table, len) }.to_vec();
            if fl.bits() % 4 == 0 {
                for e in (0..len).step_by(16) {
                    if rd(table + e + 0xC) < 0x8000 && fl.bits() % 2 == 0 {
                        unsafe { mem::write(table + e + 0xA, &[1]) };
                    }
                }
            }
            let prefix = fl.bits() % 4 == 0;
            if prefix {
                unsafe { mem::write(a + 0x154, b"pre\0") };
            }
            wr(a + 0x258, (fl.bits() % 8 == 0) as u32);
            let corrupt_at = (fl.bits() % 8 == 0).then(|| rd(a + 0x13C) + (fl.bits() % rd(rd(a + 0x138) + 0x1C)) * 0x2C + 0x18);
            if let Some(at) = corrupt_at {
                wr(at, !rd(at));
            }
            wr(DIRECT, direct);
            unsafe { mem::write(LOCALE, &[language as u8, (language >> 8) as u8, platform]) };
            wr(CHECKING, checking);
            // Overlapped (as the game loads): from 0, or from elsewhere (ours declines).
            let overlapped = match fl.bits() % 4 {
                0 | 1 => None,
                2 => Some(0),
                _ => Some(if fl.bits() % 4 == 0 { 1 + fl.bits() % 100 } else { 0 }),
            };
            let with_callback = fl.bits() % 2 == 0;
            wr(OPENED, if with_callback { callback } else { 0 });
            wr(OPENED + 4, fl.bits());
            let refs = (rd(a + 0x148), rd(b + 0x148));
            let run = |cpu: &mut dyn Cpu, ours: bool| -> Option<(u32, Vec<u32>, Vec<u8>, Vec<Vec<u32>>)> {
                wr(ERROR, 0xDEAD);
                for x in [a, b] {
                    wr(x + 0x11C, 0x1234);
                }
                wr(slots, 0xAAAA);
                wr(slots + 4, 0xBBBB);
                let (ov, event) = match overlapped {
                    Some(at) => {
                        let ov = crate::win::heap::alloc(20);
                        let e = crate::win::sync::add(crate::win::sync::Obj::Event { manual: true, set: false });
                        unsafe { mem::write(ov, &[0u8; 20]) };
                        wr(ov + 8, at);
                        wr(ov + 0x10, e);
                        (ov, e)
                    }
                    None => (0, 0),
                };
                let r = if ours {
                    load_file(cpu, name, buf, size, extra, ov)
                } else {
                    Some(cpu.call(original, &[name, buf, size, extra, ov]))
                };
                // Storm's thread: its event, then the file closed (the
                // archive's references back).
                let set = if ov != 0 && r.is_some() {
                    let set = crate::win::sync::wait(&[event], false, if r != Some(0) { 10_000 } else { 0 }) == 0;
                    for _ in 0..400 {
                        if (rd(a + 0x148), rd(b + 0x148)) == refs && (rd(a + 0x11C) != 0x1234 || rd(b + 0x11C) != 0x1234 || r == Some(0)) {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    set as u32
                } else {
                    2
                };
                let unchanged = ov == 0 || unsafe { mem::slice(ov, 8) } == [0u8; 8] && rd(ov + 8) == overlapped.unwrap_or(0) && rd(ov + 0x10) == event;
                if ov != 0 {
                    crate::win::heap::free(ov);
                    crate::win::sync::close(event);
                }
                let r = r?;
                let p = rd(slots);
                let got = if r != 0 && buf != 0 && p != 0 { unsafe { mem::slice(p, if size != 0 { rd(slots + 4) } else { 0 } + extra) }.to_vec() } else { Vec::new() };
                // The buffer: one given, 0, untouched (not its address).
                let given = if p == 0xAAAA { 2 } else { (p != 0) as u32 };
                let fields = vec![given, rd(slots + 4), rd(ERROR), rd(a + 0x11C), rd(b + 0x11C), rd(a + 0x148), rd(b + 0x148), set, unchanged as u32];
                if r != 0 && buf != 0 && p != 0 {
                    free(cpu, p, SFILE_CPP, 0);
                }
                Some((r, fields, got, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))))
            };
            // Ours first: one it declines isn't the original's to run here
            // (a CRC not (attributes)'s is Storm's fatal error).
            let ours = run(cpu, true);
            let theirs = if ours.is_some() { run(cpu, false).expect("the original's") } else { Default::default() };
            let what = || format!("case {t}: {:?} (locale {language:#x}/{platform}, prefix {prefix}, direct {direct}, checking {checking}, a CRC wrong {})", String::from_utf8_lossy(if name == 0 { b"(null)" } else { pool[pick] }), corrupt_at.is_some());
            unsafe { mem::write(table, &table_kept) };
            unsafe { mem::write(a + 0x154, &[0]) };
            if let Some(at) = corrupt_at {
                wr(at, !rd(at));
            }
            match ours {
                None if direct != 0 || pool[pick] == b"one.blp" || (corrupt_at.is_some() && checking != 0) || overlapped.is_some_and(|o| o != 0) => declined += 1,
                None => return Err(format!("{}: ours declined", what())),
                Some(o) if o != theirs => return Err(format!("{}: Storm's {:x?}, ours {:x?}", what(), (theirs.0, &theirs.1, theirs.2.len(), &theirs.3), (o.0, &o.1, o.2.len(), &o.3))),
                Some(_) => n += 1,
            }
        }
        Ok(())
    })();
    for (&g, &v) in [DIRECT, LOCALE, OPENED, OPENED + 4, CHECKING].iter().zip(&kept) {
        wr(g, v);
    }
    wr(a + 0x258, 0);
    for h in [a, b] {
        cpu.call(close_archive_s, &[h]);
        super::mpq::forget(h);
    }
    for p in names.into_iter().chain([slots]) {
        crate::win::heap::free(p);
    }
    std::fs::remove_dir_all(&dir).ok();
    log::debug!("SFileLoadFile: {declined} left to the original");
    result.map(|_| n)
}
