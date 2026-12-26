//! Storm.dll's closing of an archive (1.26a: SFileCloseArchive #252, and
//! under it SFileCloseFile #253's work for an archive in another's file)
//! and its loading of a file whole (SFileLoadFile #279, below: finding it
//! as SFileOpenFileEx #268 does) in Rust: Storm's steps as its code takes them; and the
//! rest of SFile: opening archives and files, SFileReadFile, sizes and
//! pointers, signatures, the locale, the base path. What they call of the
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
//! A read by Storm's own steps, its sectors, its requests and their thread
//! at the end (`read_steps`, `requests_thread`). Storm's code is reached by
//! the self-tests alone, as what ours is compared with.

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
    if a == 0 {
        // Storm's for a null one: its list's own link taken out.
        unlink(ARCHIVES);
        import(cpu, LEAVE, &[LOCK]);
        return 1;
    }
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
    check_close(cpu, false)
}

/// SFileCloseFile's: the file of those made up closed (by Storm's, by ours).
fn check_close_file(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_close(cpu, true)
}

fn check_close(cpu: &mut dyn Cpu, file_only: bool) -> Result<usize, String> {
    let original_close = if file_only { super::original_of(CLOSE_FILE_R.name).ok_or("no original")? } else { 0 };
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
    let mut fl = Floats(0x5EED_0252_0000_0001 ^ file_only as u64);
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
        let te = if file_only { cpu.call(original_close, &[file]) } else { cpu.call(CLOSE_ARCHIVE_AT, &[a]) };
        let theirs = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
        let t = unsafe { mem::slice(page, 0x2000) }.to_vec();
        unsafe { mem::write(page, &before) };
        let oe = if file_only {
            close_file(cpu, file);
            1
        } else {
            close_archive(cpu, a)
        };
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

/// `SFileCloseFile(file)` (#253, 0x1501a0a0): 1. A null file: Storm
/// takes its list's own link out (0x15049624), as ours.
fn close_file_r(c: &mut Call) -> u64 {
    let f = c.arg(0);
    if f == 0 {
        import(c.cpu, ENTER, &[LOCK]);
        unlink(FILES_HEAD);
        import(c.cpu, LEAVE, &[LOCK]);
        return 1;
    }
    close_file(c.cpu, f);
    1
}

/// `SFileGetFileSize(file, high*)` (#265, 0x15018c20): the high word
/// 0 first; a file on disk: the system's GetFileSize of its handle (the
/// high word too), one in an archive: its block's size.
fn file_size(cpu: &mut dyn Cpu, f: u32, high: u32) -> u32 {
    if high != 0 {
        wr(high, 0);
    }
    import(cpu, ENTER, &[LOCK]);
    if rd(f + 0x110) == u32::MAX {
        let size = rd(rd(f + 0x118) + 8);
        import(cpu, LEAVE, &[LOCK]);
        size
    } else {
        import(cpu, LEAVE, &[LOCK]);
        call_import(cpu, GET_FILE_SIZE, &[rd(f + 0x110), high])
    }
}

/// SFileGetFileSize's replacement: a null file as Storm's (the high word
/// 0, the lock taken, its +0x110 read: a fault).
fn file_size_r(c: &mut Call) -> u64 {
    let (f, high) = (c.arg(0), c.arg(1));
    if f == 0 {
        if high != 0 {
            wr(high, 0);
        }
        import(c.cpu, ENTER, &[LOCK]);
        return super::fault_read(c.cpu, 0x110) as u64;
    }
    file_size(c.cpu, f, high) as u64
}

/// SFileGetFileSize's: of files opened by Storm's SFileOpenFile (in the
/// archives, on disk), the high word's pointer given or not: what's
/// returned, the high word, Storm's error.
fn check_file_size(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_loads(cpu, Which::Size)
}

pub const FILE_SIZE: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileGetFileSize",
    at: 0x1501_8C20,
    starts: &[0x56, 0x57, 0x8B, 0x7C, 0x24, 0x10, 0x85, 0xFF],
    pop: 8,
    handler: file_size_r,
    check: Some(check_file_size),
};

/// `SFileSetFilePointer(file, distance, high*, method)` (#271,
/// 0x15018d30): a high word given and not 0: Storm's error 0x57, -1. A
/// file on disk: the system's SetFilePointer of its handle (with no high
/// word). One in an archive: its place (+0x120) the distance (method 0,
/// as it is, even negative), from where it is (1) or its end (2, its
/// block's size), there a place before the start 0; another method none; its sector's buffer forgotten
/// (+0x13c, +0x140); the place returned.
fn set_pointer(cpu: &mut dyn Cpu, f: u32, distance: u32, high: u32, method: u32) -> u32 {
    if high != 0 && rd(high) != 0 {
        set_error(cpu, 0x57);
        return u32::MAX;
    }
    import(cpu, ENTER, &[LOCK]);
    let h = rd(f + 0x110);
    if h != u32::MAX {
        import(cpu, LEAVE, &[LOCK]);
        return call_import(cpu, SET_FILE_POINTER, &[h, distance, 0, method]);
    }
    let d = distance as i32;
    let from = match method {
        1 => Some(rd(f + 0x120)),
        2 => Some(rd(rd(f + 0x118) + 8)),
        _ => None,
    };
    if method == 0 {
        wr(f + 0x120, distance);
    } else if let Some(from) = from {
        let to = if d < 0 && from < d.unsigned_abs() { 0 } else { from.wrapping_add(distance) };
        wr(f + 0x120, to);
    }
    wr(f + 0x13C, 0);
    wr(f + 0x140, 0);
    let at = rd(f + 0x120);
    import(cpu, LEAVE, &[LOCK]);
    at
}

/// SFileSetFilePointer's replacement: a null file (with no high word
/// asked for) as Storm's (the lock taken, its +0x110 read: a fault).
fn set_pointer_r(c: &mut Call) -> u64 {
    let (f, distance, high, method) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3));
    if f == 0 && (high == 0 || rd(high) == 0) {
        import(c.cpu, ENTER, &[LOCK]);
        let _ = (distance, method);
        return super::fault_read(c.cpu, 0x110) as u64;
    }
    set_pointer(c.cpu, f, distance, high, method) as u64
}

/// SFileSetFilePointer's: of files opened by Storm's SFileOpenFile (in
/// the archives, on disk), read a little first, then moved (every method,
/// before the start, past the end, a high word given 0 or not) and read
/// again (an archive's file not past its end): what's returned, the file's place and buffer, Storm's error,
/// the bytes read.
fn check_set_pointer(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_loads(cpu, Which::Pointer)
}

pub const SET_POINTER: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileSetFilePointer",
    at: 0x1501_8D30,
    starts: &[0x8B, 0x44, 0x24, 0x0C, 0x57, 0x33, 0xFF],
    pop: 16,
    handler: set_pointer_r,
    check: Some(check_set_pointer),
};

/// `SFileGetFileArchive(file, archive*)` (#264, 0x15018a80): none to put
/// it in, Storm's error 0x57 and 0; else 0 there first, the file's
/// archive (+0x114, 0 for one on disk) in it under Storm's lock, 1.
fn file_archive(cpu: &mut dyn Cpu, f: u32, out: u32) -> u32 {
    if out == 0 {
        set_error(cpu, 0x57);
        return 0;
    }
    wr(out, 0);
    import(cpu, ENTER, &[LOCK]);
    wr(out, rd(f + 0x114));
    import(cpu, LEAVE, &[LOCK]);
    1
}

/// SFileGetFileArchive's replacement: a null file as Storm's (`*out`
/// 0, the lock taken, its +0x114 read: a fault).
fn file_archive_r(c: &mut Call) -> u64 {
    let (f, out) = (c.arg(0), c.arg(1));
    if f == 0 && out != 0 {
        wr(out, 0);
        import(c.cpu, ENTER, &[LOCK]);
        return super::fault_read(c.cpu, 0x114) as u64;
    }
    file_archive(c.cpu, f, out) as u64
}

/// SFileGetFileArchive's: of files opened by Storm's SFileOpenFile (in
/// the archives, on disk), the place given or not: what's returned,
/// what's put there, Storm's error.
fn check_file_archive(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_loads(cpu, Which::Archive)
}

pub const FILE_ARCHIVE: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileGetFileArchive",
    at: 0x1501_8A80,
    starts: &[0x56, 0x8B, 0x74, 0x24, 0x0C, 0x85, 0xF6],
    pop: 8,
    handler: file_archive_r,
    check: Some(check_file_archive),
};

/// SFileAuthenticateArchive's: its name "(signature)", the BLIZZARDKEY
/// resource ("#256", its name at 0x15043734), and what a weak one that
/// checks gives (0x15043738).
const SIGNATURE: &[u8] = b"(signature)";
const KEY_NAME: u32 = 0x1504_3734;
const KEY_TYPE: u32 = 0x1504_2E80;
const WEAK_OK: u32 = 0x1504_3738;
const FIND_RESOURCE: u32 = 0x1504_1170;
const LOAD_RESOURCE: u32 = 0x1504_116C;
const LOCK_RESOURCE: u32 = 0x1504_1168;
const SIZEOF_RESOURCE: u32 = 0x1504_1180;
const FREE_RESOURCE: u32 = 0x1504_117C;

/// A file's bytes by its handle (Storm's mapping of it: all of it), its
/// pointer left as it was.
fn file_bytes(h: u32) -> Option<Vec<u8>> {
    let f = crate::win::sync::file(h)?;
    let mut f = f.lock().unwrap();
    let was = f.seek(std::io::SeekFrom::Current(0)).ok()?;
    let mut v = vec![0; f.size().ok()? as usize];
    let r = f.seek(std::io::SeekFrom::Start(0)).and_then(|_| f.read(&mut v));
    let _ = f.seek(std::io::SeekFrom::Start(was));
    r.ok()?;
    Some(v)
}

/// The archive's "(signature)": its block's entry (Storm's extended
/// table, 0x2c bytes: the position, ..., the size at +8, the flags at
/// +0xc).
fn signature_entry(a: u32) -> Option<u32> {
    let i = hash_entry(a, SIGNATURE, 0, 0)?;
    Some(rd(rd(a + 0x140) + 16 * i + 0xC).wrapping_mul(0x2C).wrapping_add(rd(a + 0x13C)))
}

/// `SFileAuthenticateArchive(archive, result*)` (#251, 0x15019020):
/// SFileAuthenticateArchiveEx's when it says 1; else the result 0, and
/// with no "(signature)", 1, Storm's error 0x4dc and 0. Its weak check
/// (Storm's by CryptoAPI and the file mapped, here the file's bytes):
/// the signature stored as it is (not packed, more than 8 bytes, a
/// position), else 2; its first word 0, else 3; the key Storm's resource
/// BLIZZARDKEY (a PUBLICKEYBLOB); the archive's MD5 from its start
/// (+0x130) to the end its header says, the signature's bytes zeros; the
/// signature (from its 8th byte) RSA's of it: the result 0x15043738's and
/// 1, else 2. Not checked: error 0x4dc, 0. No archive: Ex's (a fault).
/// The file seen as Storm's view of it maps it (zeros past its end to the
/// page's): a signature or end past that, Storm reads outside its view
/// (a fault, after the result's 0).
fn authenticate(cpu: &mut dyn Cpu, a: u32, out: u32) -> u32 {
    if a == 0 {
        return authenticate_ex(cpu, a, out, 0, 0, 0, 0);
    }
    let mut data = file_bytes(rd(a + 0x10C));
    let mut outside = false;
    if let (Some(e), Some(d)) = (signature_entry(a), &mut data) {
        let view = (d.len() as u64).div_ceil(0x1000) * 0x1000;
        let (pos, size, base) = (rd(e) as u64, rd(e + 8) as u64, rd(a + 0x130) as u64);
        let end = rd(rd(a + 0x138) + 8) as u64 + base;
        let flags = rd(e + 0xC);
        let read = flags & 0x1_FF00 == 0 && size > 8 && pos != 0;
        outside = read && (pos < base || pos + size.max(4) > view || end > view && pos + size < end);
        d.resize(view as usize, 0);
    }
    if authenticate_ex(cpu, a, out, 0, 0, 0, 0) != 0 {
        return 1;
    }
    if outside {
        if out != 0 {
            wr(out, 0);
        }
        return super::fault_read(cpu, 0);
    }
    let put = |v: u32| {
        if out != 0 {
            wr(out, v);
        }
    };
    put(0);
    if signature_entry(a).is_none() {
        put(1);
        set_error(cpu, 0x4DC);
        return 0;
    }
    let checked = (|| {
        let d = data?;
        let e = signature_entry(a)?;
        let (pos, size, flags) = (rd(e), rd(e + 8), rd(e + 0xC));
        if flags & 0x1_FF00 != 0 || size <= 8 || pos == 0 {
            put(2);
            return None;
        }
        let word = u32::from_le_bytes(d[pos as usize..pos as usize + 4].try_into().unwrap());
        if word != 0 {
            put(3);
            return None;
        }
        let inst = rd(super::serr::MODULE);
        let res = call_import(cpu, FIND_RESOURCE, &[inst, rd(KEY_NAME), KEY_TYPE]);
        let inst = rd(super::serr::MODULE);
        let loaded = call_import(cpu, LOAD_RESOURCE, &[inst, res]);
        let locked = call_import(cpu, LOCK_RESOURCE, &[loaded]);
        let key = if locked != 0 {
            let inst = rd(super::serr::MODULE);
            let n = call_import(cpu, SIZEOF_RESOURCE, &[inst, res]);
            crate::win::crypt::public_key_blob(unsafe { mem::slice(locked, n) })
        } else {
            None
        };
        call_import(cpu, FREE_RESOURCE, &[loaded]);
        let (n, exp) = key?;
        use md5::{Digest, Md5};
        let base = rd(a + 0x130);
        let end = rd(rd(a + 0x138) + 8).wrapping_add(base);
        let mut h = Md5::new();
        h.update(&d[base as usize..pos as usize]);
        h.update(vec![0u8; size as usize]);
        if pos + size < end {
            h.update(&d[(pos + size) as usize..end as usize]);
        }
        let sig = &d[pos as usize + 8..(pos + size) as usize];
        if sig.len() == n.len() && crate::win::crypt::verify_md5(&n, exp, &h.finalize(), sig) {
            put(rd(WEAK_OK));
            Some(())
        } else {
            put(2);
            None
        }
    })();
    if checked.is_some() {
        return 1;
    }
    set_error(cpu, 0x4DC);
    0
}

fn authenticate_r(c: &mut Call) -> u64 {
    let (a, out) = (c.arg(0), c.arg(1));
    authenticate(c.cpu, a, out) as u64
}

/// A test key's primes (512 bits, openssl's; e 65537): archives signed
/// weakly by it, its public key put in Storm's BLIZZARDKEY for the check.
const TEST_P: &str = "fcfb1b2bc5f3c8f0d6c145cd7bfe6b210523038873ed4cd871c902434bbd1f29";
const TEST_Q: &str = "d2aeb2c343db09b21053147db2c14af62cd94ff74d44db578eec9936ea495819";

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// SFileAuthenticateArchive's: Storm's (by our CryptoAPI and mappings)
/// and ours on archives opened by Storm's: maps of Blizzard's strongly
/// signed (SFileAuthenticateArchiveEx's), archives signed weakly by the
/// test key (its public key in BLIZZARDKEY for the check, put back after;
/// at 0 and after 0x200 bytes as maps are; the signature last or not),
/// one packed, one of 8 bytes, none; each weak one as made (Storm's must
/// say 1), its data, its signature, its first word or what's after the
/// archive changed: the result, what's put (and a null place), Storm's
/// error.
fn check_authenticate(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use rsa::traits::PublicKeyParts;
    use rsa::{BoxedUint, Pkcs1v15Sign, PrivateKey};
    use storm_rs::*;
    let original = super::original_of(AUTHENTICATE.name).ok_or("no original")?;
    let storm = crate::loader::find("storm.dll").ok_or("no Storm")?;
    let open_archive = crate::loader::export(storm, "#266").ok_or("Storm has no #266")?;
    // The key in BLIZZARDKEY.
    let inst = rd(super::serr::MODULE);
    let res = call_import(cpu, FIND_RESOURCE, &[inst, rd(KEY_NAME), KEY_TYPE]);
    let loaded = call_import(cpu, LOAD_RESOURCE, &[inst, res]);
    let key_at = call_import(cpu, LOCK_RESOURCE, &[loaded]);
    let key_len = call_import(cpu, SIZEOF_RESOURCE, &[inst, res]);
    if key_at == 0 || key_len != 84 {
        return Err(format!("BLIZZARDKEY: at {key_at:#x}, {key_len} bytes (a 512-bit PUBLICKEYBLOB's 84 wanted)"));
    }
    let kept_key = unsafe { mem::slice(key_at, 84) }.to_vec();
    let private = PrivateKey::from_p_q(BoxedUint::from_be_slice_vartime(&unhex(TEST_P)), BoxedUint::from_be_slice_vartime(&unhex(TEST_Q)), BoxedUint::from(65537u64)).map_err(|e| e.to_string())?;
    let n = private.as_public_key().n().to_be_bytes().to_vec();
    let n: Vec<u8> = n[n.len() - 64..].to_vec();
    let mut blob = vec![6, 2, 0, 0, 0, 0xA4, 0, 0];
    blob.extend_from_slice(b"RSA1");
    blob.extend_from_slice(&512u32.to_le_bytes());
    blob.extend_from_slice(&65537u32.to_le_bytes());
    blob.extend(n.iter().rev());
    unsafe { mem::write(key_at, &blob) };
    let dir = std::env::temp_dir().join(format!("wc3run-auth-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let slot = crate::win::heap::alloc(0x40);
    let r = (|| -> Result<usize, String> {
        // name, prefix, the signature (data, flags), more files after it
        let kinds: [(&str, usize, usize, u32, bool); 7] = [
            ("weak.mpq", 0, 72, MPQ_FILE_EXISTS, false),
            ("weak-prefix.mpq", 0x200, 72, MPQ_FILE_EXISTS, false),
            ("weak-first.mpq", 0, 72, MPQ_FILE_EXISTS, true),
            ("packed.mpq", 0, 72, MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS, false),
            ("short.mpq", 0, 8, MPQ_FILE_EXISTS, false),
            ("long.mpq", 0, 136, MPQ_FILE_EXISTS, false),
            ("none.mpq", 0, 0, 0, false),
        ];
        let mut archives = Vec::new();
        for (name, prefix, sig, flags, first) in kinds {
            let path = dir.join(name);
            let raw = dir.join(format!("raw-{name}"));
            let mut b = archive::MpqArchiveBuilder::new(&raw).options(archive::create::MpqCreateOptions::v1());
            if first && sig != 0 {
                b = b.add_file_localized("(signature)", vec![0; sig], flags, 0);
            }
            for (f, d) in [("war3map.j", vec![b'j'; 3000]), ("Units\\a.txt", b"some text".to_vec())] {
                b = b.add_file_localized(f, d, MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS, 0);
            }
            if !first && sig != 0 {
                b = b.add_file_localized("(signature)", vec![0; sig], flags, 0);
            }
            b.build().map_err(|e| e.to_string())?;
            let mut bytes = vec![0x5Au8; prefix];
            bytes.extend(std::fs::read(&raw).map_err(|e| e.to_string())?);
            std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
            archives.push((path, sig == 72 && flags == MPQ_FILE_EXISTS));
        }
        let game = crate::win::fs::game();
        let mut maps: Vec<std::path::PathBuf> = ["(2)EchoIsles.w3x", "(4)LostTemple.w3m", "(2)Harrow.w3m"]
            .iter()
            .flat_map(|m| [game.join("Maps/Melee").join(m), game.join("Maps/Download").join(m), game.join("Maps/FrozenThrone").join(m)])
            .filter(|p| p.exists())
            .collect();
        maps.truncate(3);
        // Copies: the game's own files never written.
        let maps: Vec<std::path::PathBuf> = maps
            .iter()
            .map(|m| {
                let to = dir.join(m.file_name().unwrap());
                std::fs::copy(m, &to).map(|_| to)
            })
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        let mut n_cases = 0;
        for (path, signs) in archives.iter().map(|(p, s)| (p.clone(), *s)).chain(maps.into_iter().map(|p| (p, false))) {
            let name = crate::win::new_cstr(&crate::win::fs::guest(&path));
            let ok = cpu.call(open_archive, &[name, 0, 0, slot]);
            crate::win::heap::free(name);
            if ok == 0 {
                return Err(format!("Storm can't open {}", path.display()));
            }
            let a = rd(slot);
            let mut bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let sig = signature_entry(a);
            if signs {
                // Signed by the test key as Storm hashes it.
                let e = sig.ok_or("no (signature) found")?;
                let (pos, size, base) = (rd(e) as usize, rd(e + 8) as usize, rd(a + 0x130) as usize);
                let end = rd(rd(a + 0x138) + 8) as usize + base;
                use md5::{Digest, Md5};
                let mut h = Md5::new();
                h.update(&bytes[base..pos]);
                h.update(vec![0u8; size]);
                if pos + size < end {
                    h.update(&bytes[pos + size..end]);
                }
                let signed = [&crate::win::crypt::MD5_INFO[..], &h.finalize()].concat();
                let mut s = private.sign(Pkcs1v15Sign::new_unprefixed(), &signed).map_err(|e| e.to_string())?;
                s.reverse();
                bytes[pos + 8..pos + 72].copy_from_slice(&s);
            }
            let signed_bytes = bytes.clone();
            let changes: Vec<Box<dyn Fn(&mut Vec<u8>)>> = {
                let e = sig.map(|e| (rd(e) as usize, rd(e + 8) as usize));
                let base = rd(a + 0x130) as usize;
                let end = rd(rd(a + 0x138) + 8) as usize + base;
                let mut v: Vec<Box<dyn Fn(&mut Vec<u8>)>> = vec![Box::new(|_| {}), Box::new(move |b: &mut Vec<u8>| b.extend_from_slice(b"after the archive"))];
                v.push(Box::new(move |b: &mut Vec<u8>| b[base + 0x40] ^= 1));
                v.push(Box::new(move |b: &mut Vec<u8>| b[end - 1] ^= 0x80));
                if let Some((pos, size)) = e {
                    v.push(Box::new(move |b: &mut Vec<u8>| b[pos + 8 + (size.saturating_sub(9)) / 2] ^= 4));
                    v.push(Box::new(move |b: &mut Vec<u8>| b[pos] = 1));
                    v.push(Box::new(move |b: &mut Vec<u8>| b[pos + 4] ^= 0xFF));
                }
                v
            };
            for (k, change) in changes.iter().enumerate() {
                let mut b = signed_bytes.clone();
                change(&mut b);
                std::fs::write(&path, &b).map_err(|e| e.to_string())?;
                for place in [slot + 4, 0] {
                    let run = |cpu: &mut dyn Cpu, ours: bool| {
                        wr(slot + 4, 0xBBBB);
                        wr(ERROR, 0xDEAD);
                        let r = if ours { authenticate(cpu, a, place) } else { cpu.call(original, &[a, place]) };
                        (r, rd(slot + 4), rd(ERROR))
                    };
                    let theirs = run(cpu, false);
                    if signs && k == 0 && theirs.0 != 1 {
                        return Err(format!("{}: Storm's says {theirs:x?} for its test signature (the check's signing isn't Storm's)", path.display()));
                    }
                    let ours = run(cpu, true);
                    if theirs != ours {
                        return Err(format!("SFileAuthenticateArchive {} change {k} place {place:#x}: Storm's {theirs:x?}, ours {ours:x?}", path.display()));
                    }
                    n_cases += 1;
                }
            }
            cpu.call(CLOSE_ARCHIVE_AT, &[a]);
        }
        Ok(n_cases)
    })();
    unsafe { mem::write(key_at, &kept_key) };
    crate::win::heap::free(slot);
    let _ = std::fs::remove_dir_all(&dir);
    r
}

/// Blizzard's key of strong signatures: its modulus (0x100 bytes) and
/// exponent (4), little-endian.
const STRONG_N: u32 = 0x1504_3630;
const STRONG_E: u32 = 0x1504_3730;

/// Little-endian numbers as 32-bit words: `a` >= `b`.
fn ge(a: &[u32], b: &[u32]) -> bool {
    for i in (0..a.len()).rev() {
        if a[i] != b[i] {
            return a[i] > b[i];
        }
    }
    true
}

fn sub_in(a: &mut [u32], b: &[u32]) {
    let mut borrow = 0u64;
    for i in 0..a.len() {
        let d = (a[i] as u64).wrapping_sub(b[i] as u64).wrapping_sub(borrow);
        a[i] = d as u32;
        borrow = (d >> 63) & 1;
    }
}

/// `r` = 2r + bit, less `m` when it's not below it (r < m before).
fn double_mod(r: &mut [u32], bit: u32, m: &[u32]) {
    let mut carry = bit;
    for w in r.iter_mut() {
        let next = *w >> 31;
        *w = *w << 1 | carry;
        carry = next;
    }
    if ge(r, m) {
        sub_in(r, m);
    }
}

fn bits(x: &[u32]) -> impl DoubleEndedIterator<Item = u32> + '_ {
    (0..x.len() * 32).rev().map(move |i| x[i / 32] >> (i % 32) & 1)
}

fn words(b: &[u8], n: usize) -> Vec<u32> {
    let mut v = vec![0u32; n];
    for (i, &x) in b.iter().enumerate() {
        v[i / 4] |= (x as u32) << (8 * (i % 4));
    }
    v
}

/// `base` ^ `exp` mod `m`, all little-endian bytes (Storm's SBigPowMod
/// as its strong signatures use it); `m` 0: 0.
fn pow_mod_bytes(base: &[u8], exp: &[u8], m: &[u8]) -> Vec<u8> {
    let n = m.len().max(base.len()).div_ceil(4) + 1;
    let m = words(m, n);
    if m.iter().all(|&w| w == 0) {
        return Vec::new();
    }
    let reduce = |x: &[u32]| {
        let mut r = vec![0u32; n];
        for b in bits(x) {
            double_mod(&mut r, b, &m);
        }
        r
    };
    let mul = |a: &[u32], b: &[u32]| {
        let mut r = vec![0u32; n];
        for bit in bits(b) {
            double_mod(&mut r, 0, &m);
            if bit != 0 {
                let mut carry = 0u64;
                for i in 0..n {
                    let s = r[i] as u64 + a[i] as u64 + carry;
                    r[i] = s as u32;
                    carry = s >> 32;
                }
                if ge(&r, &m) {
                    sub_in(&mut r, &m);
                }
            }
        }
        r
    };
    let b = reduce(&words(base, n));
    let mut r = reduce(&words(&[1], n));
    for bit in bits(&words(exp, exp.len().div_ceil(4))) {
        r = mul(&r, &r);
        if bit != 0 {
            r = mul(&r, &b);
        }
    }
    r.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// `SFileAuthenticateArchiveEx(archive, result*, n, n_len, e, e_len)` as
/// Storm does it (0x150187c0; Storm649-653 its signature's context): no
/// key (`n` and `e` null), Blizzard's; `*result` 0; under Storm's lock
/// the archive's file read from where the archive starts (+0x130) over
/// its size (its header's +8) and `n_len` + 4 bytes more, 0x10000 at a
/// time (SMemAlloc's buffer), its pointer put back after (not when a read
/// fell short). The last `n_len` + 4 bytes read "NGIS" and a signature,
/// all before them SHA-1's: the signature ^ e mod n (little-endian) the
/// digest, 0xbb to the last byte, 0x0b: `*result` 5 and 1, else 1 and 0.
pub fn authenticate_ex(cpu: &mut dyn Cpu, a: u32, out: u32, n_at: u32, n_len: u32, e_at: u32, e_len: u32) -> u32 {
    let (n_at, n_len, e_at, e_len) = if n_at == 0 && e_at == 0 { (STRONG_N, 0x100, STRONG_E, 4) } else { (n_at, n_len, e_at, e_len) };
    let cap = n_len.wrapping_add(4);
    let local = crate::win::heap::alloc(8);
    let (out, got) = (if out == 0 { local } else { out }, local + 4);
    wr(out, 0);
    import(cpu, ENTER, &[LOCK]);
    let buf = alloc(cpu, 0x1_0000, SFILE_CPP, 0xB31, 0);
    if a == 0 {
        // Storm's: its file's handle read through the null (a fault).
        return super::fault_read(cpu, 0x10C);
    }
    let h = rd(a + 0x10C);
    let mut data = Vec::new();
    let was = call_import(cpu, SET_FILE_POINTER, &[h, 0, 0, 1]);
    if was != u32::MAX && call_import(cpu, SET_FILE_POINTER, &[h, rd(a + 0x130), 0, 0]) != u32::MAX {
        let mut total = cap.wrapping_add(rd(rd(a + 0x138) + 8));
        let mut whole = true;
        while total != 0 {
            let chunk = total.min(0x1_0000);
            wr(got, 0);
            if call_import(cpu, READ_FILE, &[h, buf, chunk, got, 0]) == 0 || rd(got) != chunk {
                whole = false;
                break;
            }
            data.extend_from_slice(unsafe { mem::slice(buf, chunk) });
            total -= chunk;
        }
        if whole {
            call_import(cpu, SET_FILE_POINTER, &[h, was, 0, 0]);
        }
    }
    free(cpu, buf, SFILE_CPP, 0xB57);
    import(cpu, LEAVE, &[LOCK]);
    let tail = data.len().min(cap as usize);
    let (signed, kept) = data.split_at(data.len() - tail);
    let ok = tail == cap as usize && kept.starts_with(b"NGIS") && {
        use sha1::{Digest, Sha1};
        let mut want = vec![0xBBu8; (n_len as usize).max(20)];
        want[n_len as usize - 1] = 0x0B;
        want[..20].copy_from_slice(&Sha1::digest(signed));
        let n = unsafe { mem::slice(n_at, n_len) };
        let e = if e_len == 0 { &[][..] } else { unsafe { mem::slice(e_at, e_len) } };
        let mut m = pow_mod_bytes(&kept[4..], e, n);
        m.resize(n_len as usize, 0);
        m[..] == want[..n_len as usize]
    };
    let r = if ok { 5 } else { 1 };
    wr(out, r);
    crate::win::heap::free(local);
    ok as u32
}

fn authenticate_ex_r(c: &mut Call) -> u64 {
    let v: Vec<u32> = (0..6).map(|i| c.arg(i)).collect();
    authenticate_ex(c.cpu, v[0], v[1], v[2], v[3], v[4], v[5]) as u64
}

pub const AUTHENTICATE_EX: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileAuthenticateArchiveEx",
    at: 0x1501_87C0,
    starts: &[0x83, 0xEC, 0x08, 0x83, 0x7C, 0x24, 0x14, 0x00, 0x75, 0x27],
    pop: 0x18,
    handler: authenticate_ex_r,
    check: Some(check_authenticate_ex),
};

/// Storm's and ours on Blizzard's maps (copies: strongly signed) and
/// archives storm-rs made, "NGIS" and a signature after them by a key of
/// exponent 1 (the signature its own message), at 0 and after 0x200
/// bytes: as made, a byte of the data or the signature changed, "NGIX",
/// the signature cut short, bytes after it, none; Blizzard's key, the
/// test key (its exponent 1 in 4 bytes and in 1), a key with no exponent
/// (null, and of no bytes),
/// no result's place: what's returned, `*result`, the file's pointer
/// after, Storm's error the same.
fn check_authenticate_ex(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use sha1::{Digest, Sha1};
    use storm_rs::*;
    let original = super::original_of(AUTHENTICATE_EX.name).ok_or("no original")?;
    let dir = std::env::temp_dir().join(format!("wc3run-authex-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let n_len = 0x80usize;
    let n_bytes: Vec<u8> = (0..n_len).map(|i| if i == n_len - 1 { 0xF7 } else { (i * 37 + 11) as u8 }).collect();
    let key = crate::win::heap::alloc(n_len as u32 + 8);
    unsafe {
        mem::write(key, &n_bytes);
        mem::write(key + n_len as u32, &[1, 0, 0, 0, 1, 0, 0, 0]);
    }
    let mut files = Vec::new();
    let raw = dir.join("raw.mpq");
    archive::MpqArchiveBuilder::new(&raw)
        .options(archive::create::MpqCreateOptions::v1())
        .add_file_with_flags("war3map.j", vec![b'j'; 70_000], MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS)
        .add_file_with_flags("a.txt", b"text".to_vec(), MPQ_FILE_EXISTS)
        .build()
        .map_err(|e| e.to_string())?;
    let mpq = std::fs::read(&raw).map_err(|e| e.to_string())?;
    let size = u32::from_le_bytes(mpq[8..12].try_into().unwrap()) as usize;
    for prefix in [0usize, 0x200] {
        let mut want = vec![0xBBu8; n_len];
        want[n_len - 1] = 0x0B;
        want[..20].copy_from_slice(&Sha1::digest(&mpq[..size]));
        let signed = [vec![0x5A; prefix], mpq[..size].to_vec(), b"NGIS".to_vec(), want].concat();
        let changes: [(&str, Box<dyn Fn(&mut Vec<u8>)>); 7] = [
            ("signed", Box::new(|_| {})),
            ("data", Box::new(move |b: &mut Vec<u8>| b[prefix + 0x300] ^= 1)),
            ("signature", Box::new(move |b: &mut Vec<u8>| b[prefix + size + 4 + 30] ^= 2)),
            ("ngix", Box::new(move |b: &mut Vec<u8>| b[prefix + size + 3] = b'X')),
            ("short", Box::new(move |b: &mut Vec<u8>| b.truncate(prefix + size + 40))),
            ("after", Box::new(|b: &mut Vec<u8>| b.extend_from_slice(b"more bytes"))),
            ("none", Box::new(move |b: &mut Vec<u8>| b.truncate(prefix + size))),
        ];
        for (what, change) in changes {
            let mut b = signed.clone();
            change(&mut b);
            let path = dir.join(format!("{what}-{prefix}.mpq"));
            std::fs::write(&path, &b).map_err(|e| e.to_string())?;
            files.push(path);
        }
    }
    let game = crate::win::fs::game();
    for m in ["(2)EchoIsles.w3x", "(4)LostTemple.w3m", "(2)Harrow.w3m", "(8)Northshire.w3m"] {
        for sub in ["Maps/Melee", "Maps/Download", "Maps/FrozenThrone"] {
            let from = game.join(sub).join(m);
            if from.exists() {
                let to = dir.join(m);
                std::fs::copy(&from, &to).map_err(|e| e.to_string())?;
                files.push(to);
                break;
            }
        }
    }
    let slot = crate::win::heap::alloc(8);
    let mut n = 0;
    let r = (|| -> Result<(), String> {
        for path in &files {
            let name = crate::win::new_cstr(&crate::win::fs::guest(path));
            let ok = open_archive(cpu, name, 0, 0, slot);
            crate::win::heap::free(name);
            if ok == 0 {
                return Err(format!("can't open {}", path.display()));
            }
            let a = rd(slot);
            let h = rd(a + 0x10C);
            let keys: [[u32; 4]; 5] = [[0, 0, 0, 0], [key, n_len as u32, key + n_len as u32, 4], [key, n_len as u32, key + n_len as u32 + 4, 1], [key, n_len as u32, 0, 0], [key, n_len as u32, key + n_len as u32, 0]];
            for (k, kv) in keys.iter().enumerate() {
                for to in [slot + 4, 0] {
                    let run = |cpu: &mut dyn Cpu, ours: bool| {
                        call_import(cpu, SET_FILE_POINTER, &[h, 0x33, 0, 0]);
                        wr(ERROR, 0xDEAD);
                        wr(slot + 4, 0xAAAA);
                        let args = [a, to, kv[0], kv[1], kv[2], kv[3]];
                        let r = if ours { authenticate_ex(cpu, args[0], args[1], args[2], args[3], args[4], args[5]) } else { cpu.call(original, &args) };
                        (r, rd(slot + 4), call_import(cpu, SET_FILE_POINTER, &[h, 0, 0, 1]), rd(ERROR))
                    };
                    let theirs = run(cpu, false);
                    let ours = run(cpu, true);
                    if theirs != ours {
                        return Err(format!("{} key {k} result at {to:#x}: Storm's {theirs:x?}, ours {ours:x?}", path.display()));
                    }
                    n += 1;
                }
            }
            cpu.call(CLOSE_ARCHIVE_AT, &[a]);
        }
        Ok(())
    })();
    crate::win::heap::free(slot);
    crate::win::heap::free(key);
    std::fs::remove_dir_all(&dir).ok();
    r.map(|_| n)
}

pub const AUTHENTICATE: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileAuthenticateArchive",
    at: 0x1501_9020,
    starts: &[0x83, 0xEC, 0x28, 0x55, 0x56, 0x8B, 0x74, 0x24, 0x38],
    pop: 8,
    handler: authenticate_r,
    check: Some(check_authenticate),
};

/// Storm's load notification: the function and its argument
/// (SFileRegisterLoadNotifyProc's).
const NOTIFY: u32 = 0x1504_C418;
const NOTIFY_ARG: u32 = 0x1504_C41C;

/// `SFileRegisterLoadNotifyProc(proc, arg)` (#295, 0x15017c00): both
/// kept (0x1504c418, 0x1504c41c); returns what EAX had, the first.
fn register_notify(c: &mut Call) -> u64 {
    let (f, a) = (c.arg(0), c.arg(1));
    wr(NOTIFY, f);
    wr(NOTIFY_ARG, a);
    f as u64
}

/// SFileRegisterLoadNotifyProc's: 1000 pairs (put back after).
fn check_register_notify(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(REGISTER_NOTIFY.name).ok_or("no original")?;
    let kept = (rd(NOTIFY), rd(NOTIFY_ARG));
    let t = cpu.thunk(8, Arc::new(register_notify)).map_err(|e| e.to_string())?;
    let mut fl = super::softfloat::Floats(0x5EED_0295_0000_0001);
    let n = 1000;
    let mut r = Ok(n);
    for _ in 0..n {
        let (f, a) = (if fl.bits() % 4 == 0 { 0 } else { fl.bits() }, if fl.bits() % 4 == 0 { 0 } else { fl.bits() });
        let run = |cpu: &mut dyn Cpu, at: u32| {
            wr(NOTIFY, 0xDEAD);
            wr(NOTIFY_ARG, 0xBEEF);
            let r = cpu.call(at, &[f, a]);
            (r, rd(NOTIFY), rd(NOTIFY_ARG))
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, t));
        if theirs != ours {
            r = Err(format!("SFileRegisterLoadNotifyProc({f:#x}, {a:#x}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    wr(NOTIFY, kept.0);
    wr(NOTIFY_ARG, kept.1);
    r
}

pub const REGISTER_NOTIFY: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileRegisterLoadNotifyProc",
    at: 0x1501_7C00,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0x8B, 0x4C, 0x24, 0x08, 0xA3, 0x18, 0xC4, 0x04, 0x15],
    pop: 8,
    handler: register_notify,
    check: Some(check_register_notify),
};

/// `SFileEnableDirectAccess(flags)` (#263, 0x15017c50): Storm's direct
/// access (files on disk before the archives' and how), 1.
fn enable_direct(c: &mut Call) -> u64 {
    wr(DIRECT, c.arg(0));
    1
}

/// SFileEnableDirectAccess's: 1000 values (put back after).
fn check_enable_direct(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(ENABLE_DIRECT.name).ok_or("no original")?;
    let kept = rd(DIRECT);
    let t = cpu.thunk(4, Arc::new(enable_direct)).map_err(|e| e.to_string())?;
    let mut fl = super::softfloat::Floats(0x5EED_0263_0000_0001);
    let n = 1000;
    let mut r = Ok(n);
    for _ in 0..n {
        let v = if fl.bits() % 2 == 0 { fl.bits() % 4 } else { fl.bits() };
        wr(DIRECT, 0xDEAD);
        let theirs = (cpu.call(original, &[v]), rd(DIRECT));
        wr(DIRECT, 0xDEAD);
        let ours = (cpu.call(t, &[v]), rd(DIRECT));
        if theirs != ours {
            r = Err(format!("SFileEnableDirectAccess({v:#x}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    wr(DIRECT, kept);
    r
}

pub const ENABLE_DIRECT: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileEnableDirectAccess",
    at: 0x1501_7C50,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0xA3, 0xF0, 0xC2, 0x04, 0x15],
    pop: 4,
    handler: enable_direct,
    check: Some(check_enable_direct),
};

/// Storm's crypt table made from `seed` (0x15017650, the seed in EAX;
/// its memory SMemAlloc's the first time): 0x100 rows of 5, each word
/// two steps of seed * 125 + 3 mod 0x2aaaab (the first's low half high).
fn init_crypt(cpu: &mut dyn Cpu, mut seed: u32) {
    if rd(CRYPT) == 0 {
        let t = cpu.call(ALLOC, &[0x1400, SFILE_CPP, 0x340, 0]);
        wr(CRYPT, t);
    }
    let t = rd(CRYPT);
    for i in 0..0x100 {
        for j in 0..5 {
            let a = (seed * 0x7D + 3) % 0x2A_AAAB;
            seed = (a * 0x7D + 3) % 0x2A_AAAB;
            wr(t + 4 * (i + 0x100 * j), a << 16 | seed & 0xFFFF);
        }
    }
}

/// `SFileOpenPathAsArchive(archive, path, priority, flags, archive*)`
/// (#300, 0x150199e0): an archive of a folder in another (its names under
/// the path, a prefix): no place for it or an empty path, Storm's error
/// 0x57 and 0; under Storm's lock (the crypt table made first): no
/// archive, 0x57 and 0; else its record (0x25c bytes, Storm's) with the
/// other's name and file, the other at +0x150 (one more reference), the
/// priority, the path at +0x154, one reference; put in the archives'
/// list before the first of a priority not above its (else last); 1. A
/// null path: `*out` 0, then read as Storm reads it (a fault).
fn open_path(cpu: &mut dyn Cpu, archive: u32, path: u32, priority: u32, out: u32) -> Option<u32> {
    if path == 0 {
        if out != 0 {
            wr(out, 0);
        }
        return Some(super::fault_read(cpu, 0));
    }
    if out != 0 {
        wr(out, 0);
    }
    if out == 0 || unsafe { mem::slice(path, 1) }[0] == 0 {
        set_error(cpu, 0x57);
        return Some(0);
    }
    import(cpu, ENTER, &[LOCK]);
    if rd(CRYPT) == 0 {
        init_crypt(cpu, 0x10_0001);
    }
    if archive == 0 {
        set_error(cpu, 0x57);
        import(cpu, LEAVE, &[LOCK]);
        return Some(0);
    }
    let rec = alloc(cpu, 0x25C, ARCHIVE_REC, u32::MAX - 1, 8);
    if rec != 0 {
        wr(rec, 0);
        wr(rec + 4, 0);
    }
    cpu.call(STR_COPY, &[rec + 8, archive + 8, 0x104]);
    wr(rec + 0x10C, rd(archive + 0x10C));
    wr(rec + 0x150, archive);
    wr(rec + 0x118, priority);
    wr(rec + 0x258, 0);
    cpu.call(STR_COPY, &[rec + 0x154, path, 0x7FFF_FFFF]);
    wr(rec + 0x148, 1);
    wr(archive + 0x148, rd(archive + 0x148).wrapping_add(1));
    let mut before = rd(FIRST);
    while (before as i32) > 0 && (rd(before + 0x118) as i32) > (priority as i32) {
        before = rd(before + 4);
    }
    let at = if (before as i32) > 0 { before } else { ARCHIVES };
    unlink(rec);
    let prev = rd(at);
    wr(rec, prev);
    wr(rec + 4, rd(prev + 4));
    wr(prev + 4, rec);
    wr(at, rec);
    wr(out, rec);
    import(cpu, LEAVE, &[LOCK]);
    Some(1)
}

fn open_path_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4)];
    open_path(c.cpu, a[0], a[1], a[2], a[4]).unwrap_or(0) as u64
}

/// SFileOpenPathAsArchive's: Storm's and ours on archives opened by
/// Storm's (and none), paths (some, nested, empty), priorities (above,
/// between, below, equal to the archives'; negative), the place given or
/// not, the crypt table made or not (ours then compared with Storm's):
/// what's returned, Storm's error, the record's fields and texts, its
/// place in the list, the other's references; then a file read through
/// the new archive by Storm's SFileOpenFileEx (its prefix) and both
/// closed by Storm's.
fn check_open_path(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use storm_rs::*;
    let original = super::original_of(OPEN_PATH.name).ok_or("no original")?;
    let storm = crate::loader::find("storm.dll").ok_or("no Storm")?;
    let export = |n: u32| crate::loader::export(storm, &format!("#{n}")).ok_or(format!("Storm has no #{n}"));
    let open_archive = export(266)?;
    let dir = std::env::temp_dir().join(format!("wc3run-path-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("p.mpq");
    let mut b = archive::MpqArchiveBuilder::new(&path).options(archive::create::MpqCreateOptions::v1());
    for (name, data) in [("Units\\a.txt", &b"under units"[..]), ("Units\\Sub\\b.txt", b"deeper"), ("top.txt", b"at the top")] {
        b = b.add_file_localized(name, data.to_vec(), MPQ_FILE_EXISTS, 0);
    }
    b.build().map_err(|e| e.to_string())?;
    let (name, slot) = (crate::win::new_cstr(&crate::win::fs::guest(&path)), crate::win::heap::alloc(0x400));
    let ok = cpu.call(open_archive, &[name, 3, 0, slot]);
    let parent = rd(slot);
    crate::win::heap::free(name);
    if ok == 0 {
        return Err(format!("Storm can't open {}", path.display()));
    }
    let paths: Vec<&[u8]> = vec![b"Units", b"Units\\Sub", b"Units\\", b"", b"missing"];
    let files: Vec<&[u8]> = vec![b"a.txt", b"b.txt", b"Sub\\b.txt", b"top.txt"];
    let kept_crypt = rd(CRYPT);
    let crypt_kept = unsafe { mem::slice(kept_crypt, 0x1400) }.to_vec();
    let mut fl = super::softfloat::Floats(0x5EED_0300_0000_0001);
    let n = 400;
    let mut r = Ok(n);
    for t in 0..n {
        let p = paths[fl.bits() as usize % paths.len()];
        let f = files[fl.bits() as usize % files.len()];
        let priority = [0u32, 1, 2, 3, 4, 0x100, u32::MAX, fl.bits()][fl.bits() as usize % 8];
        let given = fl.bits() % 8 != 0;
        let none = fl.bits() % 10 == 0;
        let no_crypt = fl.bits() % 6 == 0;
        let run = |cpu: &mut dyn Cpu, ours: bool| -> (Vec<u32>, Vec<u8>) {
            let (pp, fp, out, read) = (slot + 0x10, slot + 0x100, slot + 4, slot + 8);
            unsafe {
                mem::write(pp, p);
                mem::write(pp + p.len() as u32, &[0]);
                mem::write(fp, f);
                mem::write(fp + f.len() as u32, &[0]);
            }
            if no_crypt {
                wr(CRYPT, 0);
            }
            wr(ERROR, 0xDEAD);
            wr(out, 0xBBBB);
            let (a, o) = (if none { 0 } else { parent }, if given { out } else { 0 });
            let refs = rd(parent + 0x148);
            let r = if ours { open_path(cpu, a, pp, priority, o).unwrap_or(0xF00D) } else { cpu.call(original, &[a, pp, priority, 0, o]) };
            let mut v = vec![r, rd(ERROR), rd(out), rd(parent + 0x148).wrapping_sub(refs)];
            let mut bytes = Vec::new();
            if no_crypt {
                let made = rd(CRYPT);
                bytes.extend_from_slice(unsafe { mem::slice(made, 0x1400) });
                v.push((made != 0) as u32);
                cpu.call(FREE, &[made, SFILE_CPP, 0, 0]);
                wr(CRYPT, kept_crypt);
            }
            let rec = rd(out);
            if r == 1 && given && rec != 0 && rec != 0xBBBB {
                for off in [0x10C, 0x110, 0x114, 0x118, 0x148, 0x258] {
                    v.push(rd(rec + off));
                }
                v.push((rd(rec + 0x150) == parent) as u32);
                bytes.extend_from_slice(crate::win::msvcr80::bytes(rec + 8));
                bytes.push(0);
                bytes.extend_from_slice(crate::win::msvcr80::bytes(rec + 0x154));
                // Its place: how many before it.
                let (mut k, mut x) = (0, rd(FIRST));
                while (x as i32) > 0 && x != rec {
                    k += 1;
                    x = rd(x + 4);
                }
                v.push(k);
                let h = slot + 0x300;
                let opened = cpu.call(OPEN_FILE_EX, &[rec, fp, 0, h]);
                v.push(opened);
                if opened != 0 {
                    let buf = slot + 0x200;
                    let got = cpu.call(READ_FILE_EX, &[rd(h), buf, 0x40, read, 0, 0, 0]);
                    v.extend([got, rd(read)]);
                    bytes.extend_from_slice(unsafe { mem::slice(buf, rd(read).min(0x40)) });
                    cpu.call(CLOSE_FILE, &[rd(h)]);
                }
                cpu.call(CLOSE_ARCHIVE_AT, &[rec]);
                v.push(rd(parent + 0x148).wrapping_sub(refs));
            }
            (v, bytes)
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            r = Err(format!("SFileOpenPathAsArchive case {t} ({:?}, {priority:#x}, given {given}, none {none}, no crypt {no_crypt}): Storm's {:x?}, ours {:x?}", String::from_utf8_lossy(p), theirs.0, ours.0));
            break;
        }
    }
    unsafe { mem::write(kept_crypt, &crypt_kept) };
    cpu.call(CLOSE_ARCHIVE_AT, &[parent]);
    crate::win::heap::free(slot);
    let _ = std::fs::remove_dir_all(&dir);
    r
}

pub const OPEN_PATH: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileOpenPathAsArchive",
    at: 0x1501_99E0,
    starts: &[0x8B, 0x4C, 0x24, 0x14, 0x83, 0xC8, 0xFF, 0x85, 0xC9],
    pop: 20,
    handler: open_path_r,
    check: Some(check_open_path),
};

pub const CLOSE_FILE_R: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileCloseFile",
    at: 0x1501_A0A0,
    starts: &[0x57, 0x68, 0x20, 0xC4, 0x04, 0x15],
    pop: 4,
    handler: close_file_r,
    check: Some(check_close_file),
};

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
pub(super) const ERROR: u32 = 0x1504_C008;
const SET_LAST_ERROR: u32 = 0x1504_119C;
/// SMemAlloc(size, file, line, flags).
const ALLOC: u32 = 0x1502_5F30;

/// SErrSetLastError (0x15015720).
pub(super) fn set_error(cpu: &mut dyn Cpu, code: u32) {
    wr(ERROR, code);
    import(cpu, SET_LAST_ERROR, &[code]);
}

/// SetLastError(0), Storm's copy left.
pub(super) fn clear_system_error(cpu: &mut dyn Cpu) {
    import(cpu, SET_LAST_ERROR, &[0]);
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

/// What Storm finds for a name: a file of an archive (the archive, the
/// one shared for an archive opened again, and its block's entry), or one
/// on disk (its path).
enum Found {
    Archive(u32, u32),
    Disk(Vec<u8>),
}

/// Where Storm finds `name` (0x15018e20), in `only` when it's given (an
/// archive among them, else none): for each archive (none: once, with no
/// archive), the name under its prefix on disk first for `flags` & 3
/// (unless its shared one's +0x114 says not), then in it; else Storm's
/// error (2: nothing has it, 0x3ee: its entry's block isn't one that
/// exists, or with flags & 4 one packed or encrypted). Under a prefix the
/// name is put together in Storm's buffer of 0x104 (the prefix and the
/// name each up to 0x103 characters): a longer one runs on into the
/// buffer of the path on disk after it (not up to the stack's cookie),
/// which Storm then writes when it looks on disk (written down: ours looks
/// up the name whole).
fn find(cpu: &mut dyn Cpu, name: &[u8], only: u32, flags: u32) -> Result<Found, u32> {
    let (language, platform) = unsafe { (u16::from_le_bytes([mem::slice(LOCALE, 1)[0], mem::slice(LOCALE + 1, 1)[0]]), mem::slice(LOCALE + 2, 1)[0]) };
    let first = rd(FIRST);
    let mut a = if (first as i32) > 0 { first } else { 0 };
    loop {
        if (only == 0 || a == only) && (a == 0 || (rd(a + 0x258) as i32) <= 0) {
            let at = if a != 0 && rd(a + 0x150) != 0 { rd(a + 0x150) } else { a };
            // A prefix (+0x154): the name under it.
            let prefix = if a != 0 { crate::win::msvcr80::bytes(a + 0x154) } else { &[] };
            let full: Vec<u8>;
            let looked = if prefix.is_empty() {
                name
            } else {
                full = [&prefix[..prefix.len().min(0x103)], b"\\", &name[..name.len().min(0x103)]].concat();
                &full
            };
            if flags & 3 != 0 && (at == 0 || rd(at + 0x114) == 0) {
                if looked.len() >= 0x104 {
                    log::warn!("{}: {} characters under a prefix, looked for on disk: Storm's path there writes over the name's end", String::from_utf8_lossy(looked), looked.len());
                }
                if let Some(path) = on_disk(cpu, looked, flags) {
                    return Ok(Found::Disk(path));
                }
            }
            if a == 0 {
                break;
            }
            if let Some(i) = hash_entry(at, looked, language, platform) {
                let block = rd(rd(at + 0x140) + (i << 4) + 0xC);
                let entry = block.wrapping_mul(0x2C).wrapping_add(rd(at + 0x13C));
                if (rd(entry + 0xC) as i32) >= 0 || flags & 4 != 0 && rd(entry + 0xC) & 0x1_FF00 != 0 {
                    return Err(0x3EE);
                }
                return Ok(Found::Archive(at, entry));
            }
        }
        if a == 0 {
            break;
        }
        a = rd(a + 4);
        if (a as i32) <= 0 {
            break;
        }
    }
    Err(2)
}

/// The C library's and the system's that Storm calls for files on disk.
const FULL_PATH: u32 = 0x1504_1280;
const GET_FILE_ATTRIBUTES: u32 = 0x1504_118C;
const GET_MODULE_HANDLE: u32 = 0x1504_1114;
const GET_MODULE_FILE_NAME: u32 = 0x1504_1104;
const WSPRINTF: u32 = 0x1504_13E8;
const CREATE_FILE: u32 = 0x1504_114C;
const GET_FILE_SIZE: u32 = 0x1504_1154;
const GET_LAST_ERROR: u32 = 0x1504_110C;
/// The program's folder (made once, with its '\\'), "%s%s", "\\".
const PROGRAM_DIR: u32 = 0x1504_C310;
const FORMAT_SS: u32 = 0x1504_374C;
const BACKSLASH: u32 = 0x1504_3748;
/// SStrPack(to, from, max): `from` put after `to`.
const STR_PACK: u32 = 0x1503_3F20;
/// The I/O error mode (SFileSetIoErrorMode: 0 fail, 1 ask its callback,
/// 2 Storm's fatal error; any other: try again) and its callback.
const IO_MODE: u32 = 0x1504_9600;
const IO_CALLBACK: u32 = 0x1504_C2E0;
const FATAL: u32 = 0x1501_5E40;

fn call_import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) -> u32 {
    let f = rd(slot);
    cpu.call(f, args)
}

/// A name in the guest's memory for a while (0x400 bytes, the name in it).
fn scratch(s: &[u8]) -> u32 {
    let p = crate::win::heap::alloc(0x400);
    unsafe {
        mem::write(p, &s[..s.len().min(0x3FF)]);
        mem::write(p + s.len().min(0x3FF) as u32, &[0]);
    }
    p
}

/// A name in the program's folder (0x15017a90): the folder made the first
/// time (the program's file's, to its last '\\', and a '\\'); `strip`, the
/// name after its last '\\'; the two put together (wsprintfA) and made a
/// full path (_fullpath, 0x104) into `out`.
fn in_program_dir(cpu: &mut dyn Cpu, name: &[u8], strip: bool, out: u32) {
    if unsafe { mem::slice(PROGRAM_DIR, 1)[0] } == 0 {
        let h = call_import(cpu, GET_MODULE_HANDLE, &[0]);
        call_import(cpu, GET_MODULE_FILE_NAME, &[h, PROGRAM_DIR, 0x104]);
        let dir = crate::win::msvcr80::bytes(PROGRAM_DIR);
        if let Some(i) = dir.iter().rposition(|&c| c == b'\\') {
            unsafe { mem::write(PROGRAM_DIR + i as u32, &[0]) };
        }
        cpu.call(STR_PACK, &[PROGRAM_DIR, BACKSLASH, 0x104]);
    }
    let name = if strip { name.iter().rposition(|&c| c == b'\\').map_or(name, |i| &name[i + 1..]) } else { name };
    let (n, tmp) = (scratch(name), crate::win::heap::alloc(0x400));
    call_import(cpu, WSPRINTF, &[tmp, FORMAT_SS, PROGRAM_DIR, n]);
    call_import(cpu, FULL_PATH, &[out, tmp, 0x104]);
    crate::win::heap::free(n);
    crate::win::heap::free(tmp);
}

/// A name on disk (0x15017b50): `flags` & 2 its file's name in the
/// program's folder; then & 1 the name as it is (from the root, a drive's
/// or a share's) or in the program's folder. A file that's there and not a
/// folder: its path.
fn on_disk(cpu: &mut dyn Cpu, name: &[u8], flags: u32) -> Option<Vec<u8>> {
    let out = crate::win::heap::alloc(0x104);
    let there = |cpu: &mut dyn Cpu| (call_import(cpu, GET_FILE_ATTRIBUTES, &[out]) >> 4) & 1 == 0;
    let has = |w: &[u8]| name.windows(w.len()).any(|x| x == w);
    let mut found = false;
    if flags & 2 != 0 {
        in_program_dir(cpu, name, true, out);
        found = there(cpu);
    }
    if !found && flags & 1 != 0 {
        if name.first() == Some(&b'\\') || has(b":\\") || has(b"\\\\") {
            let n = &name[..name.len().min(0x103)];
            unsafe {
                mem::write(out, n);
                mem::write(out + n.len() as u32, &[0]);
            }
        } else {
            in_program_dir(cpu, name, false, out);
        }
        found = there(cpu);
    }
    let path = found.then(|| crate::win::msvcr80::bytes(out).to_vec());
    crate::win::heap::free(out);
    path
}

/// A file on disk read whole as SFileReadFileEx reads one (0x15017810):
/// SFile_ReadAt from where it is.
fn read_disk(cpu: &mut dyn Cpu, handle: u32, buf: u32, len: u32, name: u32) -> (bool, u32) {
    read_disk_at(cpu, handle, u32::MAX, buf, len, name, 0, false)
}

/// SFile_ReadAt (0x15017770): ReadFile, from `at` (SetFilePointer before
/// each try; -1: from where it is); failing, the I/O error mode's way (its
/// callback asked with the name, the error and the tries; Storm's fatal
/// error; tried again). At `place` (not 0: an archive's +0x144) where it
/// has read to, each try. The bytes read: all (else Storm's error 0x26;
/// `thread`: as its requests' thread sets it, Storm's copy alone, the
/// system's last error being that thread's).
#[allow(clippy::too_many_arguments)]
fn read_disk_at(cpu: &mut dyn Cpu, handle: u32, at: u32, buf: u32, len: u32, name: u32, place: u32, thread: bool) -> (bool, u32) {
    let read = crate::win::heap::alloc(4);
    let mut tries = 0;
    let ok = loop {
        wr(read, 0);
        if at != u32::MAX {
            call_import(cpu, SET_FILE_POINTER, &[handle, at, 0, 0]);
        }
        let r = call_import(cpu, READ_FILE, &[handle, buf, len, read, 0]);
        if place != 0 {
            wr(place, rd(read).wrapping_add(at));
        }
        if r != 0 {
            if rd(read) != len {
                if thread {
                    wr(ERROR, 0x26);
                } else {
                    set_error(cpu, 0x26);
                }
            }
            break rd(read) == len;
        }
        let e = call_import(cpu, GET_LAST_ERROR, &[]);
        match rd(IO_MODE) {
            0 => break rd(read) == len,
            1 => {
                let f = rd(IO_CALLBACK);
                if f == 0 || cpu.call(f, &[name, e, tries]) == 0 {
                    break rd(read) == len;
                }
                tries += 1;
            }
            2 => {
                cpu.call(FATAL, &[e, name, (-4i32) as u32, 0, 0, 1]);
            }
            _ => {}
        }
    };
    let n = rd(read);
    crate::win::heap::free(read);
    (ok, n)
}

/// SFileReadFileEx's (0x1501b370) without an archive's file to read:
/// `read` 0; no buffer, Storm's error 0x57, 0; nothing asked for (size
/// 0), the OVERLAPPED's event set (SetEvent), 1; a file on disk read not
/// overlapped as Storm reads it (`read_disk`, the record's name for the
/// I/O error's callback), how many read given; a null file with
/// something to read: its +0x110 read under the lock (a fault). Under
/// Storm's lock. None: an archive's file, one on disk overlapped (Storm
/// reads that as an archive's).
pub(super) fn read_plain(cpu: &mut dyn Cpu, f: u32, buf: u32, size: u32, read: u32, overlapped: u32) -> Option<u32> {
    if f != 0 && buf != 0 && size != 0 && (rd(f + 0x110) == u32::MAX || overlapped != 0) {
        return None;
    }
    if read != 0 {
        wr(read, 0);
    }
    if buf == 0 {
        set_error(cpu, 0x57);
        return Some(0);
    }
    import(cpu, ENTER, &[LOCK]);
    let r = if size == 0 {
        if overlapped != 0 && rd(overlapped + 0x10) != 0 {
            import(cpu, SET_EVENT, &[rd(overlapped + 0x10)]);
        }
        1
    } else if f == 0 {
        return Some(super::fault_read(cpu, 0x110));
    } else {
        let (ok, n) = read_disk(cpu, rd(f + 0x110), buf, size, f + 8);
        if read != 0 {
            wr(read, n);
        }
        ok as u32
    };
    import(cpu, LEAVE, &[LOCK]);
    Some(r)
}

const SET_EVENT: u32 = 0x1504_11D8;
/// GetTickCount, and the name Storm's requests are SMemAlloc'd by
/// ("AUREQUEST").
const GET_TICK_COUNT: u32 = 0x1504_1174;
const REQUEST_REC: u32 = 0x1504_96A4;

/// SFileReadFileEx's (0x1501b370) overlapped read of a file on disk
/// (`f`'s +0x110 its handle; a buffer, something to read, no completion
/// callback): Storm's steps, its requests' thread's done at once. `*read`
/// 0 (and left so: Storm counts nothing for a queued read); under its
/// lock the requests' thread made when there's none (`ensure_requests`),
/// the read cut in requests of [0x150495fc] bytes from the OVERLAPPED's
/// +8 (SFile_QueueRequests, 0x15019f50, each under the lock again: an
/// AUREQUEST SMemAlloc'd, GetTickCount for its deadline, the file's
/// references one more; the last with the OVERLAPPED's event, and the
/// thread's event set), 1. Then as the thread reads them (0x1501abd0, its
/// choice SFile_TakeRequest 0x1501aad0: a file on disk has no archive,
/// so by their places, the first first): each by SFile_ReadAt from its
/// place (SetFilePointer, ReadFile; a short one Storm's error 0x26 in its
/// copy), freed under the lock (the file's references one less, SMemFree
/// "delete" -1), the last's event set. None: no requests' size (Storm
/// divides by it), a request record not made (Storm writes over its
/// queue's head then).
pub(super) fn read_disk_overlapped(cpu: &mut dyn Cpu, f: u32, buf: u32, size: u32, read: u32, overlapped: u32) -> Option<u32> {
    let each = rd(super::mpq::REQUEST_SIZE);
    if each == 0 || f == 0 || buf == 0 || size == 0 || overlapped == 0 || rd(f + 0x110) == u32::MAX {
        return None;
    }
    if read != 0 {
        wr(read, 0);
    }
    import(cpu, ENTER, &[LOCK]);
    ensure_requests(cpu);
    let event = rd(overlapped + 0x10);
    let from = rd(overlapped + 8);
    let n = size.wrapping_add(each - 1) / each;
    let mut queued = Vec::with_capacity(n as usize);
    for k in 0..n {
        let last = k + 1 == n;
        let at = from.wrapping_add(k.wrapping_mul(each));
        let piece = each.min(size - k * each);
        import(cpu, ENTER, &[LOCK]);
        let req = alloc(cpu, 0x44, REQUEST_REC, u32::MAX - 1, 8);
        if req == 0 {
            import(cpu, LEAVE, &[LOCK]);
            import(cpu, LEAVE, &[LOCK]);
            for (r, _, _, _) in queued {
                wr(f + 0x144, rd(f + 0x144).wrapping_sub(1));
                free(cpu, r, DELETE, u32::MAX);
            }
            return None;
        }
        let tick = call_import(cpu, GET_TICK_COUNT, &[]);
        let fields = [0, 0, if last { event } else { 0 }, f, at, at, tick.wrapping_add(0x7FFF_FFFF), 0, buf + k * each, buf, 0, 0, 0, piece, 1, 0, 0];
        for (i, v) in fields.into_iter().enumerate() {
            wr(req + 4 * i as u32, v);
        }
        wr(f + 0x144, rd(f + 0x144).wrapping_add(1));
        import(cpu, LEAVE, &[LOCK]);
        if last {
            import(cpu, SET_EVENT, &[rd(REQUESTS_EVENT)]);
        }
        queued.push((req, at, buf + k * each, piece));
    }
    import(cpu, LEAVE, &[LOCK]);
    for (req, at, to, piece) in queued {
        let (_, got) = read_disk_at(cpu, rd(f + 0x110), at, to, piece, f + 8, 0, true);
        wr(req + 0x3C, got);
        import(cpu, ENTER, &[LOCK]);
        let refs = rd(f + 0x144).wrapping_sub(1);
        wr(f + 0x144, refs);
        let event = rd(req + 8);
        free(cpu, req, DELETE, u32::MAX);
        import(cpu, LEAVE, &[LOCK]);
        if event != 0 {
            import(cpu, SET_EVENT, &[event]);
        }
    }
    Some(1)
}

/// SFileReadFileEx's overlapped read of a file on disk, Storm's (`original`:
/// its requests' thread reads it; its event waited for) and ours
/// (`read_disk_overlapped`), on a file made here opened twice (each its
/// own handle): one request, a request's size exactly, over one by a
/// byte, several, the last short, past the end, from past the end, a
/// read arg's null: what's returned, the event set, the buffer (and the
/// bytes after it), `*read`, Storm's error's copy, the handle's place on
/// disk after, the file's place and references, the OVERLAPPED (its
/// event its own) the same.
pub(super) fn check_disk_overlapped(cpu: &mut dyn Cpu, original: u32) -> Result<usize, String> {
    let dir = std::env::temp_dir().join(format!("wc3run-ondisk-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("ondisk.bin");
    let len = 0x6_0000u32;
    let bytes: Vec<u8> = (0..len).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    let name = crate::win::new_cstr(&crate::win::fs::guest(&path));
    let slot = crate::win::heap::alloc(4);
    let mut files = [0u32; 2];
    for f in files.iter_mut() {
        wr(slot, 0);
        if open_file_ex(cpu, 0, name, 1, slot) != 2 {
            crate::win::heap::free(slot);
            return Err("the file on disk not opened".into());
        }
        *f = rd(slot);
    }
    crate::win::heap::free(slot);
    thread_of(cpu, true);
    let each = rd(super::mpq::REQUEST_SIZE);
    let cases = [(0, 0x10, true), (0x123, 0x1000, true), (0, each, true), (5, each + 1, true), (0x1000, 2 * each + 0x777, true), (len - 0x800, 0x2000, true), (len + 0x10, 0x10, true), (7, 0x300, false)];
    let mut n = 0;
    let result = (|| -> Result<(), String> {
        for (i, &(at, size, with_read)) in cases.iter().enumerate() {
            let mut got = Vec::new();
            for (k, &f) in files.iter().enumerate() {
                let (b, r, o) = (crate::win::heap::alloc(size + 4), crate::win::heap::alloc(4), crate::win::heap::alloc(20));
                let e = crate::win::sync::add(crate::win::sync::Obj::Event { manual: true, set: false });
                unsafe {
                    mem::write(b, &vec![0xCCu8; size as usize + 4]);
                    mem::write(o, &[0u8; 20]);
                }
                wr(r, 0x55);
                wr(o + 8, at);
                wr(o + 0x10, e);
                wr(ERROR, 0xC0DE);
                let h = rd(f + 0x110);
                call_import(cpu, SET_FILE_POINTER, &[h, 0x33, 0, 0]);
                let read = if with_read { r } else { 0 };
                let ret = if k == 0 { cpu.call(original, &[f, b, size, read, o, 0, 0]) } else { read_disk_overlapped(cpu, f, b, size, read, o).unwrap_or(0xF00D) };
                let set = crate::win::sync::wait(&[e], false, 30_000) == 0;
                let place = call_import(cpu, SET_FILE_POINTER, &[h, 0, 0, 1]);
                got.push((ret, set, unsafe { mem::slice(b, size + 4) }.to_vec(), rd(r), rd(ERROR), place, rd(f + 0x120), rd(f + 0x144), unsafe { mem::slice(o, 16) }.to_vec(), rd(o + 0x10) == e));
                crate::win::sync::close(e);
                for p in [b, r, o] {
                    crate::win::heap::free(p);
                }
            }
            let (t, o) = (&got[0], &got[1]);
            if t != o {
                return Err(format!(
                    "case {i} ({size:#x} bytes at {at:#x}): Storm returned {} (set {}), read {:#x}, error {:#x}, the handle at {:#x}, place {:#x}, references {}; ours {} ({}), {:#x}, {:#x}, {:#x}, {:#x}, {}; bytes the same {}, OVERLAPPED the same {}",
                    t.0, t.1, t.3, t.4, t.5, t.6, t.7, o.0, o.1, o.3, o.4, o.5, o.6, o.7, t.2 == o.2, t.8 == o.8 && t.9 == o.9
                ));
            }
            n += 1;
        }
        Ok(())
    })();
    thread_of(cpu, false);
    for f in files {
        cpu.call(CLOSE_FILE, &[f]);
    }
    crate::win::heap::free(name);
    std::fs::remove_dir_all(&dir).ok();
    result.map(|_| n)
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
/// loading's way) done at once, its event set. The rest by Storm's own
/// steps with ours (`load_steps`).
pub fn load_file(cpu: &mut dyn Cpu, name: u32, buffer: u32, size: u32, extra: u32, overlapped: u32) -> u32 {
    load_file2(cpu, 0, name, buffer, size, extra, direct_flags(), overlapped)
}

/// The flags SFileLoadFile and SFileFileExists give (0x1501cf30): the
/// direct-access flags' 1 and 2, 1 when there's no archive and none.
fn direct_flags() -> u32 {
    let direct = rd(DIRECT);
    (direct & 3) | ((rd(FIRST) as i32 <= 0 && direct == 0) as u32)
}

/// SFileLoadFile2 (0x1501b7e0): SFileLoadFileEx's (archive, name,
/// buffer, size, extra, flags, overlapped), `archive` 0 any. A file on
/// disk (flags & 3): opened (CreateFileA), Storm's callback, its size,
/// the buffer, read as Storm reads one, closed. The rest (flags & 4, no
/// crypt table yet, an overlapped read not from 0, a file on disk
/// overlapped, a block storm-rs can't give, a CRC not (attributes)'s):
/// Storm's own steps with ours (`load_steps`).
pub fn load_file2(cpu: &mut dyn Cpu, archive: u32, name: u32, buffer: u32, size: u32, extra: u32, flags: u32, overlapped: u32) -> u32 {
    if flags & 4 != 0 || rd(CRYPT) == 0 {
        return load_steps(cpu, archive, name, buffer, size, extra, flags, overlapped);
    }
    // Overlapped: read from its +8 (+12 the high half) by Storm's thread,
    // its event (+0x10) set when it's done; here at once. From 0 only.
    if overlapped != 0 && (rd(overlapped + 8) != 0 || rd(overlapped + 12) != 0) {
        return load_steps(cpu, archive, name, buffer, size, extra, flags, overlapped);
    }
    if buffer == 0 || name == 0 {
        if buffer != 0 {
            wr(buffer, 0);
        }
        set_error(cpu, 0x57);
        return 0;
    }
    let n = crate::win::msvcr80::bytes(name);
    if n.is_empty() {
        wr(buffer, 0);
        if size != 0 {
            wr(size, 0);
        }
        set_error(cpu, 0x57);
        return 0;
    }
    import(cpu, ENTER, &[LOCK]);
    let found = match find(cpu, n, archive, flags) {
        Ok(Found::Disk(path)) => {
            if overlapped != 0 {
                import(cpu, LEAVE, &[LOCK]);
                return load_steps(cpu, archive, name, buffer, size, extra, flags, overlapped);
            }
            return load_disk(cpu, &path, name, buffer, size, extra);
        }
        Err(code) => {
            wr(buffer, 0);
            if size != 0 {
                wr(size, 0);
            }
            set_error(cpu, code);
            import(cpu, LEAVE, &[LOCK]);
            return 0;
        }
        Ok(Found::Archive(a, entry)) => (a, entry),
    };
    let (a, entry) = found;
    let len = rd(entry + 8);
    let data = if len == 0 {
        None
    } else {
        let Some(d) = super::mpq::block_bytes(a, entry, key(n, a, entry), false).filter(|d| d.len() as u32 == len) else {
            import(cpu, LEAVE, &[LOCK]);
            return load_steps(cpu, archive, name, buffer, size, extra, flags, overlapped);
        };
        // The check against (attributes): a CRC not its, Storm's steps
        // (its read ends in the fatal error).
        let crc = rd(entry + 0x18);
        if crc != 0 && rd(CHECKING) != 0 && crc32fast::hash(&d) != crc {
            log::debug!("{}: its CRC isn't (attributes)'s", String::from_utf8_lossy(n));
            import(cpu, LEAVE, &[LOCK]);
            return load_steps(cpu, archive, name, buffer, size, extra, flags, overlapped);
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
    (p != 0) as u32
}

/// SFileLoadFile2 as Storm does it (0x1501b7e0), with ours for what it
/// calls: no buffer or name, error 0x57 (`*buffer` 0 first when given);
/// `*buffer` and `*size` 0; the file opened (SFileOpenFileEx); its size
/// (on disk the system's GetFileSize of its handle, else its block's,
/// under the lock; flags & 4's `*file` is the system's handle, read as a
/// record: a fault);
/// that and `extra` allocated (line 0xfe8), read (SFileReadFileEx, the
/// OVERLAPPED given on), `extra` zeros after, `*buffer` and `*size`; not
/// read, the block freed (line 0xffe); the file closed; whether
/// `*buffer` is set.
fn load_steps(cpu: &mut dyn Cpu, archive: u32, name: u32, buffer: u32, size: u32, extra: u32, flags: u32, overlapped: u32) -> u32 {
    if buffer != 0 {
        wr(buffer, 0);
    }
    if buffer == 0 || name == 0 {
        set_error(cpu, 0x57);
        return 0;
    }
    if size != 0 {
        wr(size, 0);
    }
    let slot = crate::win::heap::alloc(4);
    wr(slot, 0);
    let opened = open_file_ex(cpu, archive, name, flags, slot);
    let f = rd(slot);
    crate::win::heap::free(slot);
    if opened != 0 && flags & 4 != 0 {
        // The system's handle read as a record: Windows maps nothing in
        // the first 64 KB, where handles are; a fault (reported at 0:
        // here the guest's memory there may be mapped).
        import(cpu, ENTER, &[LOCK]);
        return super::fault_read(cpu, 0);
    }
    if opened != 0 {
        import(cpu, ENTER, &[LOCK]);
        let field = |cpu: &mut dyn Cpu, at: u32| if mem::readable(at, 4) { rd(at) } else { super::fault_read(cpu, at) };
        let len = if field(cpu, f + 0x110) != u32::MAX {
            import(cpu, LEAVE, &[LOCK]);
            let h = rd(f + 0x110);
            call_import(cpu, GET_FILE_SIZE, &[h, 0])
        } else {
            let e = rd(f + 0x118);
            let l = field(cpu, e + 8);
            import(cpu, LEAVE, &[LOCK]);
            l
        };
        let p = cpu.call(ALLOC, &[len.wrapping_add(extra), SFILE_CPP, 0xFE8, 0]);
        if super::mpq::read_ex(cpu, &[f, p, len, 0, overlapped, 0, 0]) != 0 {
            if extra != 0 {
                unsafe { mem::write(p.wrapping_add(len), &vec![0u8; extra as usize]) };
            }
            wr(buffer, p);
            if size != 0 {
                wr(size, len);
            }
        } else if p != 0 {
            free(cpu, p, SFILE_CPP, 0xFFE);
        }
    }
    if f != 0 {
        cpu.call(CLOSE_FILE, &[f]);
    }
    (rd(buffer) != 0) as u32
}

/// SFileLoadFile2's for a file on disk, from inside the lock (SFileOpenFileEx's).
fn load_disk(cpu: &mut dyn Cpu, path: &[u8], name: u32, buffer: u32, size: u32, extra: u32) -> u32 {
    let p = scratch(path);
    let h = call_import(cpu, CREATE_FILE, &[p, 0x8000_0000, 1, 0, 3, 0x800_0000, 0]);
    crate::win::heap::free(p);
    import(cpu, LEAVE, &[LOCK]);
    if h == u32::MAX {
        return 0;
    }
    let opened = rd(OPENED);
    if opened != 0 {
        cpu.call(opened, &[name, rd(OPENED + 4)]);
    }
    import(cpu, ENTER, &[LOCK]);
    import(cpu, LEAVE, &[LOCK]);
    let len = call_import(cpu, GET_FILE_SIZE, &[h, 0]);
    let p = cpu.call(ALLOC, &[len.wrapping_add(extra), SFILE_CPP, 0xFE8, 0]);
    let ok = if p == 0 {
        set_error(cpu, 0x57);
        false
    } else {
        import(cpu, ENTER, &[LOCK]);
        let (ok, _) = read_disk(cpu, h, p, len, name);
        import(cpu, LEAVE, &[LOCK]);
        ok
    };
    if ok {
        if extra != 0 {
            unsafe { mem::write(p + len, &vec![0u8; extra as usize]) };
        }
        wr(buffer, p);
        if size != 0 {
            wr(size, len);
        }
    } else if p != 0 {
        free(cpu, p, SFILE_CPP, 0xFFE);
    }
    import(cpu, ENTER, &[LOCK]);
    import(cpu, CLOSE_HANDLE, &[h]);
    import(cpu, LEAVE, &[LOCK]);
    ok as u32
}

fn load(c: &mut Call) -> u64 {
    let args: Vec<u32> = (0..5).map(|i| c.arg(i)).collect();
    load_file(c.cpu, args[0], args[1], args[2], args[3], args[4]) as u64
}

/// `SFileLoadFileEx(archive, name, buffer, size, extra, flags,
/// overlapped)` (#281, 0x1501cf90).
fn load_ex(c: &mut Call) -> u64 {
    let a: Vec<u32> = (0..7).map(|i| c.arg(i)).collect();
    load_file2(c.cpu, a[0], a[1], a[2], a[3], a[4], a[5], a[6]) as u64
}

pub const LOAD_FILE_EX: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileLoadFileEx",
    at: 0x1501_CF90,
    starts: &[0x8B, 0x44, 0x24, 0x1C, 0x8B, 0x4C, 0x24, 0x18],
    pop: 0x1C,
    handler: load_ex,
    check: Some(check_load_ex),
};

/// Storm's list of files (a TSList: its link's offset, then its
/// terminator's link), and the name its nodes are SMemAlloc'd by.
const FILES: u32 = 0x1504_9620;
const FILE_REC: u32 = 0x1504_9674;

/// A node linked into a TSList after the link `at` (0x15028c70 with a
/// node unlinked and "after"): its link points back at `at` and on at
/// what `at` pointed at, which points back at it (a terminator's ~link,
/// else a node at the list's offset: Storm's own, or the distance of
/// `at` from its node when that's negative); `at` on at it.
fn link_after(list: u32, at: u32, node: u32) {
    let next = rd(at + 4);
    wr(node, at);
    wr(node + 4, next);
    let back = if (next as i32) <= 0 {
        !next
    } else {
        let off = rd(list);
        next.wrapping_add(if (off as i32) >= 0 { off } else { at.wrapping_sub(rd(rd(at) + 4)) })
    };
    wr(back, node);
    wr(at + 4, node);
}

/// Storm's record of a file (TSList_NewFile, 0x15019890, as SFile calls
/// it: thiscall on the files' list, (1, 0, 0)): 0x158 bytes SMemAlloc'd
/// zeroed, its own disk file none (+0x110 -1), first in the list.
fn new_file(cpu: &mut dyn Cpu) -> u32 {
    let rec = alloc(cpu, 0x158, FILE_REC, u32::MAX - 1, 8);
    if rec != 0 {
        for off in [0, 4, 0x10C, 0x114, 0x12C, 0x138] {
            wr(rec + off, 0);
        }
        wr(rec + 0x110, u32::MAX);
        link_after(FILES, FILES + 4, rec);
    }
    rec
}

/// Storm's TSList_NewFile and ours, one after the other, 300 times on
/// the files' list as it is (and SMemAlloc's memory full of what was
/// there): each record's bytes, its links and its neighbours' links back
/// at it the same (one only, the other let go between: the same place).
pub fn check_new_file(cpu: &mut dyn Cpu) -> Result<usize, String> {
    const ORIGINAL: u32 = 0x1501_9890;
    let starts = [0x8B, 0x44, 0x24, 0x0C, 0x56, 0x57, 0x83, 0xC8, 0x08];
    if unsafe { mem::slice(ORIGINAL, 9) } != starts {
        return Err("TSList_NewFile isn't Storm 1.26a's".into());
    }
    import(cpu, ENTER, &[LOCK]);
    let mut n = 0;
    let result = (|| -> Result<(), String> {
        for t in 0..300 {
            let mut got = Vec::new();
            for ours in [false, true] {
                let head = rd(FILES + 8);
                let rec = if ours { new_file(cpu) } else { crate::hook::call_regs(cpu, ORIGINAL, crate::hook::Regs32 { ecx: FILES, ..Default::default() }, &[1, 0, 0]) };
                let mut v: Vec<u32> = (0..0x158 / 4).map(|i| rd(rec + 4 * i)).collect();
                let next = rd(rec + 4);
                v.extend([rd(FILES + 8) == rec, rd(rec) == FILES + 4, next == head, if (next as i32) > 0 { rd(next) == rec } else { rd(!next) == rec }].map(u32::from));
                got.push(v);
                unlink(rec);
                free(cpu, rec, FILE_REC, u32::MAX - 1);
            }
            if got[0] != got[1] {
                let at = got[0].iter().zip(&got[1]).position(|(x, y)| x != y);
                return Err(format!("case {t}: the records differ at word {at:?}: Storm's {:x?}, ours {:x?}", &got[0][got[0].len() - 4..], &got[1][got[1].len() - 4..]));
            }
            n += 1;
        }
        Ok(())
    })();
    import(cpu, LEAVE, &[LOCK]);
    result.map(|_| n)
}
/// SStrDup(string, file, line).
const STR_DUP: u32 = 0x1503_4F00;

/// `SFileOpenFileEx(archive, name, flags, file*)` as Storm does it
/// (0x15019b60): the file found (`find`); one of an archive: its key, its
/// sectors, their table (when packed or encrypted, line 0x122e), the
/// record (Storm's node, the name copied, its buffer of 0x1000, line
/// 0x1239; the archive's references one more), 1; one on disk: opened
/// (CreateFileA), its record (the path copied by SStrDup, line 0x11f4,
/// its handle), 2; Storm's callback for a file opened. No file* or name,
/// Storm's error 0x57; a null name read (a fault). The crypt table made
/// first when it isn't. Flags & 4: the system's handle in `*file`, not a
/// record (on disk: the file opened, 2; in an archive: the archive's file
/// opened again and moved to the block's place, 1; not opened, error 2).
fn open_file_ex(cpu: &mut dyn Cpu, archive: u32, name: u32, flags: u32, out: u32) -> u32 {
    if out != 0 {
        wr(out, 0);
    }
    if name == 0 {
        return super::fault_read(cpu, 0);
    }
    let n = crate::win::msvcr80::bytes(name);
    if out == 0 || n.is_empty() {
        set_error(cpu, 0x57);
        return 0;
    }
    import(cpu, ENTER, &[LOCK]);
    if rd(CRYPT) == 0 {
        init_crypt(cpu, 0x10_0001);
    }
    let r = match find(cpu, n, archive, flags) {
        Err(code) => {
            set_error(cpu, code);
            0
        }
        Ok(Found::Archive(a, entry)) if flags & 4 != 0 => {
            let h = call_import(cpu, CREATE_FILE, &[a + 8, 0x8000_0000, 1, 0, 3, 0x800_0000, 0]);
            wr(out, h);
            if h != u32::MAX {
                call_import(cpu, SET_FILE_POINTER, &[h, rd(entry), 0, 0]);
                1
            } else {
                set_error(cpu, 2);
                0
            }
        }
        Ok(Found::Disk(path)) => {
            let p = scratch(&path);
            let h = call_import(cpu, CREATE_FILE, &[p, 0x8000_0000, 1, 0, 3, 0x800_0000, 0]);
            let r = if h == u32::MAX {
                0
            } else if flags & 4 != 0 {
                wr(out, h);
                2
            } else {
                let rec = new_file(cpu);
                cpu.call(STR_COPY, &[rec + 8, name, 0x104]);
                let copy = cpu.call(STR_DUP, &[p, SFILE_CPP, 0x11F4]);
                wr(rec + 0x10C, copy);
                wr(rec + 0x110, h);
                wr(rec + 0x144, 1);
                wr(rec + 0x14C, 0);
                wr(out, rec);
                2
            };
            crate::win::heap::free(p);
            r
        }
        Ok(Found::Archive(a, entry)) => {
            let k = key(n, a, entry);
            let sector = rd(a + 0x124);
            let sectors = rd(entry + 8).wrapping_add(sector).wrapping_sub(1) / sector;
            let table = if rd(entry + 0xC) & 0xFF00 != 0 { cpu.call(ALLOC, &[4u32.wrapping_mul(sectors).wrapping_add(4), SFILE_CPP, 0x122E, 0]) } else { 0 };
            let rec = new_file(cpu);
            cpu.call(STR_COPY, &[rec + 8, name, 0x104]);
            for (off, v) in [(0x110, u32::MAX), (0x114, a), (0x118, entry), (0x11C, k), (0x128, sectors), (0x12C, table)] {
                wr(rec + off, v);
            }
            let buf = cpu.call(ALLOC, &[0x1000, SFILE_CPP, 0x1239, 0]);
            wr(rec + 0x138, buf);
            wr(rec + 0x144, 1);
            wr(rec + 0x150, 1);
            wr(rec + 0x14C, if rd(entry + 0x18) != 0 { rd(CHECKING) } else { 0 });
            wr(a + 0x148, rd(a + 0x148).wrapping_add(1));
            wr(out, rec);
            1
        }
    };
    import(cpu, LEAVE, &[LOCK]);
    let opened = rd(OPENED);
    if r != 0 && opened != 0 {
        cpu.call(opened, &[name, rd(OPENED + 4)]);
    }
    r
}

/// `SFileOpenFile(name, file*)` (#267, 0x1501a130): SFileOpenFileEx with
/// no archive and SFileLoadFile's flags.
fn open_file(c: &mut Call) -> u64 {
    let (name, out) = (c.arg(0), c.arg(1));
    open_file_ex(c.cpu, 0, name, direct_flags(), out) as u64
}

pub const OPEN_FILE: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileOpenFile",
    at: 0x1501_A130,
    starts: &[0x8B, 0x15, 0xF0, 0xC2, 0x04, 0x15],
    pop: 8,
    handler: open_file,
    check: Some(check_open),
};

/// `SFileOpenFileEx(archive, name, flags, file*)` (#268): ours above.
fn open_file_ex_r(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    open_file_ex(c.cpu, a[0], a[1], a[2], a[3]) as u64
}

/// SFileOpenFileEx's: SFileOpenFile's self-test with SFileLoadFileEx's
/// archives (0, either, one not among them) and flags (0, 1-3, 4, unused
/// bits).
fn check_open_ex(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_loads(cpu, Which::OpenEx)
}

pub const OPEN_FILE_EX_R: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileOpenFileEx",
    at: 0x1501_9B60,
    starts: &[0x81, 0xEC, 0x1C, 0x01, 0x00, 0x00, 0xA1, 0xF8, 0x9C, 0x04, 0x15],
    pop: 16,
    handler: open_file_ex_r,
    check: Some(check_open_ex_and_new_file),
};

/// SFileOpenFileEx's check, after TSList_NewFile's (ours under it).
fn check_open_ex_and_new_file(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let n = check_new_file(cpu).map_err(|e| format!("TSList_NewFile: {e}"))?;
    Ok(n + check_open_ex(cpu)?)
}

/// `SFileFileExists(name)` (#288, 0x15019810): SFileFileExistsEx (0x150196e0)
/// with no archive and SFileLoadFile's flags: 1 an archive has it, 2 it's
/// on disk; else 0 and Storm's error (an empty name 0x57).
fn file_exists(cpu: &mut dyn Cpu, name: u32) -> u32 {
    file_exists_ex(cpu, 0, name, direct_flags())
}

/// `SFileFileExistsEx(archive, name, flags)` (#289, 0x150196e0): in that
/// archive (0 any); flags & 4 a packed or encrypted one not found
/// (0x3ee). A null name read (a fault); the crypt table made first when
/// it isn't.
fn file_exists_ex(cpu: &mut dyn Cpu, archive: u32, name: u32, flags: u32) -> u32 {
    if name == 0 {
        return super::fault_read(cpu, 0);
    }
    let n = crate::win::msvcr80::bytes(name);
    if n.is_empty() {
        set_error(cpu, 0x57);
        return 0;
    }
    import(cpu, ENTER, &[LOCK]);
    if rd(CRYPT) == 0 {
        init_crypt(cpu, 0x10_0001);
    }
    let r = match find(cpu, n, archive, flags) {
        Ok(Found::Archive(..)) => 1,
        Ok(Found::Disk(_)) => 2,
        Err(code) => {
            set_error(cpu, code);
            0
        }
    };
    import(cpu, LEAVE, &[LOCK]);
    r
}

fn exists(c: &mut Call) -> u64 {
    let name = c.arg(0);
    file_exists(c.cpu, name) as u64
}

fn exists_ex(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2)];
    file_exists_ex(c.cpu, a[0], a[1], a[2]) as u64
}

pub const FILE_EXISTS_EX: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileFileExistsEx",
    at: 0x1501_96E0,
    starts: &[0x56, 0x8B, 0x74, 0x24, 0x0C, 0x80, 0x3E, 0x00],
    pop: 12,
    handler: exists_ex,
    check: Some(check_exists_ex),
};

/// `SFileReadFile(file, buffer, size, read*, overlapped)` (#269,
/// 0x1501b910): SFileReadFileEx's with no callback.
fn read_file(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3), c.arg(4), 0, 0];
    super::mpq::read_ex(c.cpu, &a)
}

pub const READ_FILE_R: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileReadFile",
    at: 0x1501_B910,
    starts: &[0x8B, 0x44, 0x24, 0x14, 0x8B, 0x4C, 0x24, 0x10],
    pop: 0x14,
    handler: read_file,
    check: Some(check_read),
};

pub const FILE_EXISTS: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileFileExists",
    at: 0x1501_9810,
    starts: &[0x8B, 0x15, 0xF0, 0xC2, 0x04, 0x15],
    pop: 4,
    handler: exists,
    check: Some(check_exists),
};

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
    check_loads(cpu, Which::Load)
}

/// SFileLoadFileEx's: the archive 0, either, or none of them; flags 0,
/// one or more of 1 2 4 (Storm's, ours declines) and others.
fn check_load_ex(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_loads(cpu, Which::LoadEx)
}

/// SFileOpenFile's: what's returned, the record (its fields, its name,
/// its path, the file read through it whole by SFileReadFileEx), Storm's
/// error, the callback, the archives' references after it's closed.
fn check_open(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_loads(cpu, Which::Open)
}

/// SFileFileExistsEx's: with SFileLoadFileEx's archives and flags.
fn check_exists_ex(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_loads(cpu, Which::ExistsEx)
}

/// SFileReadFile's: each file opened twice (SFileOpenFile), read by
/// Storm's through one and ours through the other in the same pieces (of
/// every size, none, past the end, no buffer, no file): what's returned,
/// the bytes, how many read, Storm's error, the records' places.
fn check_read(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_loads(cpu, Which::Read)
}

/// SFileFileExists's: what's returned and Storm's error (no null name:
/// Storm reads it).
fn check_exists(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_loads(cpu, Which::Exists)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Which {
    Load,
    LoadEx,
    Exists,
    Open,
    ExistsEx,
    Read,
    Size,
    OpenEx,
    Pointer,
    Archive,
}

fn check_loads(cpu: &mut dyn Cpu, which: Which) -> Result<usize, String> {
    use storm_rs::*;
    let storm = crate::loader::find("storm.dll").ok_or("no Storm")?;
    let export = |n: u32| crate::loader::export(storm, &format!("#{n}")).ok_or(format!("Storm has no #{n}"));
    let (open_archive, close_archive_s) = (export(266)?, export(252)?);
    let original = super::original_of(match which {
        Which::Load => LOAD_FILE.name,
        Which::LoadEx => LOAD_FILE_EX.name,
        Which::Exists => FILE_EXISTS.name,
        Which::Open => OPEN_FILE.name,
        Which::ExistsEx => FILE_EXISTS_EX.name,
        Which::Read => READ_FILE_R.name,
        Which::Size => FILE_SIZE.name,
        Which::OpenEx => OPEN_FILE_EX_R.name,
        Which::Pointer => SET_POINTER.name,
        Which::Archive => FILE_ARCHIVE.name,
    })
    .ok_or("no original")?;
    let dir = std::env::temp_dir().join(format!("wc3run-load-{}-{which:?}", std::process::id()));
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
    let kept_114 = rd(a + 0x114);
    let pool: Vec<&[u8]> = vec![
        b"plain.txt", b"PLAIN.TXT", b"packed.j", b"secret.j", b"Units\\fixed.w3e", b"units\\FIXED.W3E", b"Units/fixed.w3e", b"c:dir\\colon.j", b"C:DIR\\COLON.J", b"one.blp", b"empty.txt", b"both.txt", b"onlyb.txt",
        b"loc.txt", b"pre\\plain.txt", b"missing.txt", b"", "\u{e9}t\u{e9}.txt".as_bytes(), "\u{c9}T\u{c9}.TXT".as_bytes(), b"(attributes)", b"(listfile)",
    ];
    // Files on disk: by their full paths, the program's (War3.exe: in its
    // folder; under a folder, its name's for flags & 2), a folder, none.
    std::fs::write(dir.join("disk.txt"), &big[..12_345]).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("empty disk.txt"), b"").map_err(|e| e.to_string())?;
    let g = crate::win::fs::guest(&dir);
    let disk: Vec<Vec<u8>> = vec![format!("{g}\\disk.txt"), format!("{g}\\EMPTY DISK.TXT"), format!("{g}\\missing.txt"), g.clone(), "War3.exe".into(), "Maps\\War3.exe".into(), format!("{g}\\..\\{}\\disk.txt", dir.file_name().unwrap().to_string_lossy())].into_iter().map(String::into_bytes).collect();
    let pool: Vec<&[u8]> = pool.into_iter().chain(disk.iter().map(|d| d.as_slice())).collect();
    let names: Vec<u32> = pool.iter().map(|s| guest_name(s)).collect();
    let callback = cpu.thunk(8, Arc::new(|c: &mut Call| seen(9, c, 2))).map_err(|e| e.to_string())?;
    let (slots, table_of) = (crate::win::heap::alloc(8), |x: u32| (rd(x + 0x140), rd(rd(x + 0x138) + 0x18) * 16));
    let kept: Vec<u32> = [DIRECT, LOCALE, OPENED, OPENED + 4, CHECKING].iter().map(|&g| rd(g)).collect();
    let mut fl = Floats(0x5EED_0279_0000_0001 ^ (which as u64) << 8);
    let (mut n, mut declined) = (0, 0);
    let trials = 4000;
    let result = (|| -> Result<(), String> {
        for t in 0..trials {
            let pick = fl.bits() as usize % pool.len();
            let name = if fl.bits() % 40 == 0 && !matches!(which, Which::Exists | Which::Open | Which::ExistsEx | Which::Read | Which::Size | Which::OpenEx | Which::Pointer | Which::Archive) { 0 } else { names[pick] };
            // SFileLoadFileEx's archive (one not among them: 0x1234) and flags.
            let archive = [0, a, b, 0x1234][fl.bits() as usize % 4];
            let flags = match fl.bits() % 6 {
                0 => [4, 5, 8, 0x10, 0x100][fl.bits() as usize % 5],
                1 | 2 => 1 + fl.bits() % 3,
                _ => 0,
            };
            let (buf, size) = (if fl.bits() % 40 == 0 { 0 } else { slots }, if fl.bits() % 5 == 0 { 0 } else { slots + 4 });
            let (buf, size) = if matches!(which, Which::Exists | Which::ExistsEx) { (0, 0) } else { (buf, size) };
            // SFileOpenFile's file*: given or not.
            let out = if matches!(which, Which::Open | Which::OpenEx) && fl.bits() % 40 == 0 { 0 } else { slots };
            let extra = [0, 1, 4, 13][fl.bits() as usize % 4];
            let direct = if fl.bits() % 5 == 0 { 1 + fl.bits() % 3 } else { 0 };
            // An archive's +0x114: none of its names looked for on disk.
            let no_disk = fl.bits() % 4 == 0;
            wr(a + 0x114, if no_disk { 1 } else { kept_114 });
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
            // (SFileSetFilePointer's reads are Storm's: a CRC wrong is its fatal error.)
            let corrupt_at = (fl.bits() % 8 == 0 && which != Which::Pointer).then(|| rd(a + 0x13C) + (fl.bits() % rd(rd(a + 0x138) + 0x1C)) * 0x2C + 0x18);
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
            let overlapped = overlapped.filter(|_| !matches!(which, Which::Exists | Which::Open | Which::ExistsEx | Which::Read | Which::Size | Which::OpenEx | Which::Pointer | Which::Archive));
            // SFileReadFile's pieces.
            let pieces: Vec<u32> = (0..1 + fl.bits() % 6).map(|_| match fl.bits() % 6 {
                0 => 0,
                1 => 1 + fl.bits() % 16,
                2 => fl.bits() % 0x1000,
                3 => 0x1000 + fl.bits() % 0x4000,
                4 => 0x10000,
                _ => u32::MAX,
            }).collect();
            // SFileSetFilePointer's moves: (distance, high word, method).
            let seeks: Vec<(u32, Option<u32>, u32)> = (0..if which == Which::Pointer { 1 + fl.bits() % 6 } else { 0 }).map(|_| {
                let distance = match fl.bits() % 8 {
                    0 => 0,
                    1 => fl.bits() % 0x40,
                    2 => (fl.bits() % 0x40).wrapping_neg(),
                    3 => fl.bits() % 0x10000,
                    4 => (fl.bits() % 0x10000).wrapping_neg(),
                    5 => [0x8000_0000, 0x7FFF_FFFF, u32::MAX, 12_345, 12_344, 40_000, 30_000][fl.bits() as usize % 7],
                    _ => fl.bits(),
                };
                let high = match fl.bits() % 6 {
                    0 => Some(0),
                    1 => Some(1 + fl.bits() % 3),
                    _ => None,
                };
                let method = match fl.bits() % 8 {
                    0 => 3 + fl.bits() % 5,
                    m => (m - 1) % 3,
                };
                (distance, high, method)
            }).collect();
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
                let r = match (which, ours) {
                    (Which::Load, true) => Some(load_file(cpu, name, buf, size, extra, ov)),
                    (Which::Load, false) => Some(cpu.call(original, &[name, buf, size, extra, ov])),
                    (Which::LoadEx, true) => Some(load_file2(cpu, archive, name, buf, size, extra, flags, ov)),
                    (Which::LoadEx, false) => Some(cpu.call(original, &[archive, name, buf, size, extra, flags, ov])),
                    (Which::Exists, true) => Some(file_exists(cpu, name)),
                    (Which::Exists, false) => Some(cpu.call(original, &[name])),
                    (Which::Open, true) => Some(open_file_ex(cpu, 0, name, direct_flags(), out)),
                    (Which::Open, false) => Some(cpu.call(original, &[name, out])),
                    (Which::OpenEx, true) => Some(open_file_ex(cpu, archive, name, flags, out)),
                    (Which::OpenEx, false) => Some(cpu.call(original, &[archive, name, flags, out])),
                    (Which::ExistsEx, true) => Some(file_exists_ex(cpu, archive, name, flags)),
                    (Which::ExistsEx, false) => Some(cpu.call(original, &[archive, name, flags])),
                    (Which::Archive, _) => {
                        // Opened by Storm's; its archive by Storm's or ours.
                        let open = super::original_of(OPEN_FILE.name).expect("SFileOpenFile's");
                        let opened = cpu.call(open, &[name, slots]);
                        let f = if opened != 0 { rd(slots) } else { 0 };
                        let mut fields = vec![opened];
                        if f != 0 {
                            for given in [true, false] {
                                let out = if given { slots + 4 } else { 0 };
                                wr(slots + 4, 0xBBBB);
                                wr(ERROR, 0xDEAD);
                                let r = if ours { file_archive(cpu, f, out) } else { cpu.call(original, &[f, out]) };
                                // The archive: which of the two, else as it is.
                                let got = rd(slots + 4);
                                fields.extend([r, if got == a { 1 } else if got == b { 2 } else { got }, rd(ERROR)]);
                            }
                            cpu.call(CLOSE_FILE, &[f]);
                        }
                        fields.extend([rd(a + 0x148), rd(b + 0x148)]);
                        return Some((opened, fields, Vec::new(), SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))));
                    }
                    (Which::Size, _) => {
                        // Opened by Storm's; its size by Storm's or ours.
                        let open = super::original_of(OPEN_FILE.name).expect("SFileOpenFile's");
                        let opened = cpu.call(open, &[name, slots]);
                        let f = if opened != 0 { rd(slots) } else { 0 };
                        let mut fields = vec![opened];
                        if f != 0 {
                            for given in [true, false] {
                                let high = if given { slots + 4 } else { 0 };
                                wr(slots + 4, 0xBBBB);
                                wr(ERROR, 0xDEAD);
                                let r = if ours { file_size(cpu, f, high) } else { cpu.call(original, &[f, high]) };
                                fields.extend([r, rd(slots + 4), rd(ERROR)]);
                            }
                            cpu.call(CLOSE_FILE, &[f]);
                        }
                        fields.extend([rd(a + 0x148), rd(b + 0x148)]);
                        return Some((opened, fields, Vec::new(), SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))));
                    }
                    (Which::Pointer, _) => {
                        // Opened by Storm's, read a little by Storm's; moved by
                        // Storm's or ours, read again.
                        let open = super::original_of(OPEN_FILE.name).expect("SFileOpenFile's");
                        let opened = cpu.call(open, &[name, slots]);
                        let f = if opened != 0 { rd(slots) } else { 0 };
                        let (whole, read) = (crate::win::heap::alloc(0x100), crate::win::heap::alloc(4));
                        let mut fields = vec![opened];
                        let mut got = Vec::new();
                        if f != 0 {
                            cpu.call(READ_FILE_EX, &[f, whole, pieces[0] % 0x100, read, 0, 0, 0]);
                            for &(distance, high, method) in &seeks {
                                let high_at = match high {
                                    None => 0,
                                    Some(v) => {
                                        wr(slots + 4, v);
                                        slots + 4
                                    }
                                };
                                wr(ERROR, 0xDEAD);
                                let r = if ours { set_pointer(cpu, f, distance, high_at, method) } else { cpu.call(original, &[f, distance, high_at, method]) };
                                fields.extend([r, rd(ERROR), rd(slots + 4), rd(f + 0x120), rd(f + 0x13C), rd(f + 0x140)]);
                                // Read again (not past an archive's file's end: Storm's
                                // read seeks its archive there, its fatal error 131).
                                if rd(f + 0x110) != u32::MAX || rd(f + 0x120) <= rd(rd(f + 0x118) + 8) {
                                    wr(read, 0xBBBB);
                                    unsafe { mem::write(whole, &[0xAA; 0x100]) };
                                    let ok = cpu.call(READ_FILE_EX, &[f, whole, 0x10, read, 0, 0, 0]);
                                    fields.extend([ok, rd(read), rd(f + 0x120)]);
                                    got.extend_from_slice(unsafe { mem::slice(whole, 0x10) });
                                }
                            }
                            cpu.call(CLOSE_FILE, &[f]);
                        }
                        crate::win::heap::free(whole);
                        crate::win::heap::free(read);
                        fields.extend([rd(a + 0x148), rd(b + 0x148)]);
                        return Some((opened, fields, got, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))));
                    }
                    (Which::Read, _) => {
                        // Opened by Storm's; read by Storm's or ours.
                        let open = super::original_of(OPEN_FILE.name).expect("SFileOpenFile's");
                        let opened = cpu.call(open, &[name, slots]);
                        let f = if opened != 0 { rd(slots) } else { 0 };
                        let (whole, read) = (crate::win::heap::alloc(0x10000), crate::win::heap::alloc(4));
                        let mut fields = vec![opened];
                        let mut got = Vec::new();
                        // (A null file Storm doesn't read: it reads its +0x110.)
                        for &p in pieces.iter().filter(|_| f != 0) {
                            // No buffer (u32::MAX): 0x10 bytes from none.
                            let (b, len) = if p == u32::MAX { (0, 0x10) } else { (whole, p) };
                            wr(ERROR, 0xDEAD);
                            wr(read, 0xBBBB);
                            unsafe { mem::write(whole, &vec![0xAA; 0x10000]) };
                            let r = if ours {
                                let a = [f, b, len, read, 0, 0, 0];
                                Some(super::mpq::read_ex(cpu, &a) as u32)
                            } else {
                                // Storm's own SFileReadFileEx (ours is at its address).
                                let storm_read = super::original_of(super::mpq::READ.name).expect("SFileReadFileEx's");
                                Some(cpu.call(storm_read, &[f, b, len, read, 0, 0, 0]))
                            };
                            let r = r?;
                            fields.extend([r, rd(read), rd(ERROR)]);
                            if f != 0 {
                                fields.extend([rd(f + 0x120), rd(f + 0x13C), rd(f + 0x140)]);
                            }
                            got.extend_from_slice(unsafe { mem::slice(whole, len.min(0x10000)) });
                        }
                        crate::win::heap::free(whole);
                        crate::win::heap::free(read);
                        if f != 0 {
                            cpu.call(CLOSE_FILE, &[f]);
                        }
                        fields.extend([rd(a + 0x148), rd(b + 0x148)]);
                        return Some((opened, fields, got, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))));
                    }
                };
                if matches!(which, Which::Open | Which::OpenEx) {
                    let r = r?;
                    let f = if out != 0 { rd(out) } else { 0 };
                    let mut fields = vec![r, (f != 0) as u32, rd(ERROR), rd(a + 0x148), rd(b + 0x148)];
                    let mut got = Vec::new();
                    if r != 0 && f != 0 && which == Which::OpenEx && flags & 4 != 0 {
                        // The system's handle: where it stands, then closed.
                        fields.extend([(f != u32::MAX) as u32, call_import(cpu, SET_FILE_POINTER, &[f, 0, 0, 1])]);
                        call_import(cpu, CLOSE_HANDLE, &[f]);
                    } else if r != 0 && f != 0 {
                        for off in [0x114, 0x118, 0x11C, 0x128, 0x144, 0x14C, 0x150] {
                            fields.push(rd(f + off));
                        }
                        fields.extend([(rd(f + 0x110) == u32::MAX) as u32, (rd(f + 0x12C) != 0) as u32, (rd(f + 0x138) != 0) as u32]);
                        got.extend_from_slice(crate::win::msvcr80::bytes(f + 8));
                        got.push(0);
                        if rd(f + 0x10C) != 0 {
                            got.extend_from_slice(crate::win::msvcr80::bytes(rd(f + 0x10C)));
                        }
                        let (whole, read) = (crate::win::heap::alloc(0x10000), crate::win::heap::alloc(4));
                        let ok = cpu.call(READ_FILE_EX, &[f, whole, 0x10000, read, 0, 0, 0]);
                        fields.extend([ok, rd(read)]);
                        got.extend_from_slice(unsafe { mem::slice(whole, rd(read).min(0x10000)) });
                        crate::win::heap::free(whole);
                        crate::win::heap::free(read);
                        cpu.call(CLOSE_FILE, &[f]);
                        fields.extend([rd(a + 0x148), rd(b + 0x148)]);
                    }
                    return Some((r, fields, got, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))));
                }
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
            // Ours first: one it declines isn't the original's to run here.
            // A load with a CRC made wrong and the check on not run at all:
            // its read may end in Storm's fatal error (the process ended).
            // Nor SFileLoadFileEx's flags & 4: a file found, its handle is
            // read as a record (a fault). Nor a file on disk looked for
            // overlapped: Storm reads it by its requests' thread,
            // seconds a case (`check_steps` has those reads).
            let fatal = matches!(which, Which::Load | Which::LoadEx) && corrupt_at.is_some() && checking != 0
                || which == Which::LoadEx && flags & 4 != 0
                || overlapped.is_some() && (which == Which::Load && direct != 0 || which == Which::LoadEx && flags & 3 != 0);
            let ours = if fatal { None } else { run(cpu, true) };
            let theirs = if ours.is_some() { run(cpu, false).expect("the original's") } else { Default::default() };
            let what = || format!("{which:?} case {t}: {:?} (no disk {no_disk}, locale {language:#x}/{platform}, prefix {prefix}, direct {direct}, checking {checking}, a CRC wrong {}, archive {archive:#x}, flags {flags:#x})", String::from_utf8_lossy(if name == 0 { b"(null)" } else { pool[pick] }), corrupt_at.is_some());
            unsafe { mem::write(table, &table_kept) };
            unsafe { mem::write(a + 0x154, &[0]) };
            if let Some(at) = corrupt_at {
                wr(at, !rd(at));
            }
            match ours {
                None if fatal => declined += 1,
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
    wr(a + 0x114, kept_114);
    for h in [a, b] {
        cpu.call(close_archive_s, &[h]);
        super::mpq::forget(h);
    }
    for p in names.into_iter().chain([slots]) {
        crate::win::heap::free(p);
    }
    std::fs::remove_dir_all(&dir).ok();
    log::debug!("{which:?}: {declined} not run (a fatal error or a fault)");
    result.map(|_| n)
}

// SFileOpenFileAsArchive (#293): an archive in a file of another's, the
// file stored as it is (War3.mpq's War3_low.mpq ...): Storm's record of
// it made (0x1501d600), its header found and its tables read from the
// other's file (0x1501cfc0), put among the archives by its priority, its
// (attributes) read into its blocks (0x1501b970). What Storm calls of its
// own (SFileOpenFileEx, SFileCloseFile, SFileReadFileEx, SFileCloseArchive,
// its memory's functions) and of the system (its imports: the file's
// SetFilePointer and ReadFile, the thread of its requests) called the
// same, in its order.

/// SFileOpenFileEx(archive, name, flags, file*) and SFileCloseFile(file).
const OPEN_FILE_EX: u32 = 0x1501_9B60;
/// SFileOpenArchive (ours, by its address).
const OPEN_ARCHIVE: u32 = 0x1501_D3B0;
const CLOSE_FILE: u32 = 0x1501_A0A0;
/// SFileReadFileEx (#291: ours, `mpq`, when it's on).
const READ_FILE_EX: u32 = 0x1501_B370;
/// The system's: SetFilePointer, ReadFile, CreateEventA, CreateThread,
/// SetThreadPriority.
const SET_FILE_POINTER: u32 = 0x1504_11B4;
const READ_FILE: u32 = 0x1504_1150;
const CREATE_EVENT: u32 = 0x1504_11E0;
const CREATE_THREAD: u32 = 0x1504_1140;
const SET_THREAD_PRIORITY: u32 = 0x1504_11DC;
/// The link of Storm's list of open files (its own, in the list).
const FILES_HEAD: u32 = 0x1504_9624;
/// The head of Storm's list of archives (a TSLink: its first at +4).
const ARCHIVES: u32 = 0x1504_960C;
/// Storm's thread of requests (its handle, its id, its event), and where
/// Storm's starts (ours: [`requests_thread`]; Storm's in a self-test only).
const REQUESTS: u32 = 0x1504_C2FC;
const REQUESTS_ID: u32 = 0x1504_C2F8;
const REQUESTS_EVENT: u32 = 0x1504_C308;
const REQUESTS_START: u32 = 0x1501_ABD0;
/// Names Storm gives: "AUARCHIVEREC" (the record's type, SMemAlloc's
/// file), "(hash table)", "(block table)", "(attributes)".
const ARCHIVE_REC: u32 = 0x1504_964C;
const HASH_TABLE: &[u8] = b"(hash table)";
const BLOCK_TABLE: &[u8] = b"(block table)";
const ATTRIBUTES: u32 = 0x1504_387C;

fn alloc(cpu: &mut dyn Cpu, size: u32, file: u32, line: u32, flags: u32) -> u32 {
    cpu.call(ALLOC, &[size, file, line, flags])
}

/// Storm's decryption of `len` bytes at `at` (0x15017570).
fn decrypt(at: u32, len: u32, mut key: u32) {
    let table = rd(CRYPT);
    let mut seed = 0xEEEE_EEEEu32;
    for i in 0..len / 4 {
        let p = at + 4 * i;
        seed = seed.wrapping_add(rd(table + 0x1000 + 4 * (key & 0xFF)));
        let v = rd(p) ^ key.wrapping_add(seed);
        wr(p, v);
        seed = v.wrapping_add(seed).wrapping_add(seed << 5).wrapping_add(3);
        key = ((!key) << 0x15).wrapping_add(0x1111_1111) | (key >> 0xB);
    }
}

/// Storm's read of a table from an archive's file (0x15017770): from
/// `pos` (-1: where it is), the place after it in the archive's +0x144; a
/// short one Storm's error 0x26.
fn read_table(cpu: &mut dyn Cpu, rec: u32, handle: u32, pos: u32, to: u32, len: u32, got: u32) {
    if pos != u32::MAX {
        cpu.call(rd(SET_FILE_POINTER), &[handle, pos, 0, 0]);
    }
    let ok = cpu.call(rd(READ_FILE), &[handle, to, len, got, 0]);
    wr(rec + 0x144, rd(got).wrapping_add(pos));
    if ok != 0 && rd(got) != len {
        set_error(cpu, 0x26);
    } else if ok == 0 {
        log::warn!("SFileOpenFileAsArchive: Storm's ReadFile of {len} bytes at {pos:#x} failed");
    }
}

/// The archive `rec` (its file, where it starts +0x130 and ends +0x134,
/// its header's buffer +0x138 made) loaded (0x1501cfc0): its header found
/// (from where it starts, every 0x200 bytes, read 0x1000 at a time: 'MPQ\x1a'
/// and a size of 0x20 at least), its sectors' size and buffer, its hash
/// table and its block table read and decrypted, the blocks spread to
/// Storm's 0x2c bytes each and placed in the file, the archive put before
/// the first of a priority not above its, Storm's thread of requests made
/// if it reads so and hasn't one, `out` given it, its (attributes) read
/// out of the lock. 0: not an archive (freed, Storm's error 0x8510006c;
/// the file it's in left open as Storm leaves it), or one Storm closes
/// again (`flags` & 1 and not read by requests: error 0xf).
fn load_archive(cpu: &mut dyn Cpu, rec: u32, flags: u32, out: u32) -> u32 {
    let handle = rd(rec + 0x10C);
    let got = crate::win::heap::alloc(4);
    let buf = alloc(cpu, 0x1000, SFILE_CPP, 0x10C0, 0);
    let (mut start, mut len) = (0u32, 0u32);
    let found = loop {
        let base = rd(rec + 0x130);
        if base >= start.wrapping_add(len) {
            cpu.call(rd(SET_FILE_POINTER), &[handle, base, 0, 0]);
            start = base;
            wr(got, 0);
            cpu.call(rd(READ_FILE), &[handle, buf, 0x1000, got, 0]);
            if rd(got) < 0x20 || base.wrapping_add(0x20) >= rd(rec + 0x134) {
                break false;
            }
            len = rd(got);
        }
        let header = rd(rec + 0x138);
        unsafe { mem::write(header, &mem::slice(buf + base.wrapping_sub(start), 0x20).to_vec()) };
        if rd(header) == 0x1A51_504D && rd(header + 4) >= 0x20 {
            break true;
        }
        wr(rec + 0x130, base.wrapping_add(0x200));
    };
    if !found {
        destroy_archive(cpu, rec);
        free(cpu, rec, DELETE, u32::MAX);
        set_error(cpu, 0x8510_006C);
        free(cpu, buf, SFILE_CPP, 0x10DD);
        crate::win::heap::free(got);
        return 0;
    }
    free(cpu, buf, SFILE_CPP, 0x1104);
    let header = rd(rec + 0x138);
    let sector = 0x200u32 << (unsafe { mem::slice(header + 0xE, 1)[0] } & 31);
    wr(rec + 0x124, sector);
    let sectors = alloc(cpu, sector, SFILE_CPP, 0x1109, 0);
    wr(rec + 0x128, sectors);
    let hashes = rd(header + 0x18) << 4;
    let table = alloc(cpu, hashes, SFILE_CPP, 0x1112, 0);
    wr(rec + 0x140, table);
    read_table(cpu, rec, handle, rd(header + 0x10).wrapping_add(rd(rec + 0x130)), table, hashes, got);
    decrypt(table, hashes, hash(HASH_TABLE, 3));
    let n = rd(header + 0x1C);
    let blocks = alloc(cpu, n.wrapping_mul(0x2C), SFILE_CPP, 0x1131, 0);
    wr(rec + 0x13C, blocks);
    read_table(cpu, rec, handle, rd(header + 0x14).wrapping_add(rd(rec + 0x130)), blocks, n << 4, got);
    decrypt(blocks, n << 4, hash(BLOCK_TABLE, 3));
    // Spread (0x15018600): the last first, each 0x10 bytes moved to its
    // 0x2c and the rest zeros.
    for i in (0..n).rev() {
        let (to, from) = (blocks + i * 0x2C, blocks + i * 0x10);
        if i != 0 {
            let e = unsafe { mem::slice(from, 0x10) }.to_vec();
            unsafe { mem::write(to, &e) };
        }
        unsafe { mem::write(to + 0x10, &[0u8; 0x1C]) };
    }
    let base = rd(rec + 0x130);
    if base != 0 {
        for i in 0..n {
            let e = blocks + i * 0x2C;
            if rd(e) != 0 {
                wr(e, rd(e).wrapping_add(base));
            }
        }
    }
    crate::win::heap::free(got);
    // Before the first of a priority not above its (else last).
    let mut before = rd(FIRST);
    while (before as i32) > 0 && (rd(before + 0x118) as i32) > (rd(rec + 0x118) as i32) {
        before = rd(before + 4);
    }
    let at = if (before as i32) > 0 { before } else { ARCHIVES };
    unlink(rec);
    let prev = rd(at);
    wr(rec, prev);
    wr(rec + 4, rd(prev + 4));
    wr(prev + 4, rec);
    wr(at, rec);
    if rd(rec + 0x110) != 0 {
        ensure_requests(cpu);
    } else if flags & 1 != 0 {
        cpu.call(CLOSE_ARCHIVE_AT, &[rec]);
        set_error(cpu, 0xF);
        return 0;
    }
    wr(out, rec);
    import(cpu, LEAVE, &[LOCK]);
    load_attributes(cpu, rec, blocks, n);
    import(cpu, ENTER, &[LOCK]);
    1
}

/// The requests' thread made when there's none (0x1501af30): its event
/// (CreateEventA, auto-reset), the thread (CreateThread, its start ours:
/// [`requests_thread`]), its priority above normal.
fn ensure_requests(cpu: &mut dyn Cpu) {
    if rd(REQUESTS) == 0 {
        let event = cpu.call(rd(CREATE_EVENT), &[0, 0, 0, 0]);
        wr(REQUESTS_EVENT, event);
        let start = requests_start(cpu);
        let thread = cpu.call(rd(CREATE_THREAD), &[0, 0, start, 0, 0, REQUESTS_ID]);
        wr(REQUESTS, thread);
        cpu.call(rd(SET_THREAD_PRIORITY), &[thread, 1]);
    }
}

/// An archive's (attributes) into its blocks (0x1501b970): opened in it,
/// read whole (into Storm's memory), and when its size is what its flags
/// say (+4: 1 CRCs, 2 times, 4 MD5s, a block each) given to the blocks
/// (+0x18 the CRC, +0x10 the time, +0x1c the MD5).
fn load_attributes(cpu: &mut dyn Cpu, rec: u32, blocks: u32, n: u32) {
    let slot = crate::win::heap::alloc(8);
    if cpu.call(OPEN_FILE_EX, &[rec, ATTRIBUTES, 0, slot]) == 0 {
        crate::win::heap::free(slot);
        return;
    }
    let f = rd(slot);
    let size = file_size(cpu, f, 0);
    let buf = alloc(cpu, size, SFILE_CPP, 0x583, 0);
    if buf == 0 {
        set_error(cpu, 0x57);
        cpu.call(CLOSE_FILE, &[f]);
        crate::win::heap::free(slot);
        return;
    }
    let read = size == 0 || cpu.call(READ_FILE_EX, &[f, buf, size, slot + 4, 0, 0, 0]) != 0;
    if read && size >= 8 {
        let kinds = rd(buf + 4);
        let mut want = 8u32;
        if kinds & 1 != 0 {
            want = n.wrapping_mul(4).wrapping_add(8);
        }
        if kinds & 2 != 0 {
            want = want.wrapping_add(n.wrapping_mul(8));
        }
        if kinds & 4 != 0 {
            want = want.wrapping_add(n.wrapping_mul(0x10));
        }
        if size == want {
            let mut from = buf + 8;
            for (kind, words, at) in [(1, 1, 0x18), (2, 2, 0x10), (4, 4, 0x1C)] {
                if kinds & kind != 0 {
                    for i in 0..n {
                        for w in 0..words {
                            wr(blocks + i * 0x2C + at + 4 * w, rd(from + 4 * w));
                        }
                        from += 4 * words;
                    }
                }
            }
        }
    }
    free(cpu, buf, SFILE_CPP, 0x5AA);
    cpu.call(CLOSE_FILE, &[f]);
    crate::win::heap::free(slot);
}

/// `SFileOpenFileAsArchive(archive, name, priority, flags, HANDLE*)` as
/// Storm does it (0x1501d600): the file opened (SFileOpenFileEx, in
/// `archive` or any), one stored as it is made an archive: Storm's record
/// (SMemAlloc's "AUARCHIVEREC", zeroed), its name, the other's file's
/// handle and its way of reading (+0x110), +0x114 `flags` & 4, its
/// priority, one reference, the file it's in kept (+0x14c), its header's
/// buffer, where it starts and ends in the other's file; loaded
/// (`load_archive`): 1 even when that fails, as Storm returns. A file
/// packed or encrypted: closed, Storm's error 0x3ee, 0. Opened with
/// SFileLoadFile's flags: one found on disk is closed, its path looked
/// for again (as Storm does, not used) and the name opened as an archive
/// of its own (SFileOpenArchive with the priority and `flags`).
pub fn open_file_as_archive(cpu: &mut dyn Cpu, archive: u32, name: u32, priority: u32, flags: u32, out: u32) -> Option<u32> {
    let slot = crate::win::heap::alloc(4);
    wr(slot, 0);
    let opened = open_file_ex(cpu, archive, name, direct_flags(), slot);
    let f = rd(slot);
    crate::win::heap::free(slot);
    if opened == 0 {
        return Some(0);
    }
    import(cpu, ENTER, &[LOCK]);
    if rd(f + 0x110) != u32::MAX {
        cpu.call(CLOSE_FILE, &[f]);
        import(cpu, LEAVE, &[LOCK]);
        let n = crate::win::msvcr80::bytes(name).to_vec();
        on_disk(cpu, &n, direct_flags());
        return Some(cpu.call(OPEN_ARCHIVE, &[name, priority, flags, out]));
    }
    let entry = rd(f + 0x118);
    if rd(entry + 0xC) & 0x1_FF00 != 0 {
        cpu.call(CLOSE_FILE, &[f]);
        set_error(cpu, 0x3EE);
        import(cpu, LEAVE, &[LOCK]);
        return Some(0);
    }
    let rec = alloc(cpu, 0x25C, ARCHIVE_REC, u32::MAX - 1, 8);
    if rec != 0 {
        wr(rec, 0);
        wr(rec + 4, 0);
    }
    let n = crate::win::msvcr80::bytes(name);
    let n = &n[..n.len().min(0x103)];
    unsafe {
        mem::write(rec + 8, n);
        mem::write(rec + 8 + n.len() as u32, &[0]);
    }
    let a = rd(f + 0x114);
    wr(rec + 0x10C, rd(a + 0x10C));
    wr(rec + 0x110, rd(a + 0x110));
    wr(rec + 0x114, (flags >> 2) & 1);
    wr(rec + 0x118, priority);
    wr(rec + 0x258, 0);
    wr(rec + 0x148, 1);
    wr(rec + 0x14C, f);
    let header = alloc(cpu, 0x20, SFILE_CPP, 0x11AA, 0);
    wr(rec + 0x138, header);
    wr(rec + 0x130, rd(entry));
    wr(rec + 0x134, rd(entry + 8).wrapping_add(rd(entry)));
    load_archive(cpu, rec, flags, out);
    import(cpu, LEAVE, &[LOCK]);
    Some(1)
}

fn open_as_archive(c: &mut Call) -> u64 {
    let args: Vec<u32> = (0..5).map(|i| c.arg(i)).collect();
    log::debug!("SFileOpenFileAsArchive({:#x}, {}, {}, {:#x})", args[0], String::from_utf8_lossy(crate::win::msvcr80::bytes(args[1])), args[2], args[3]);
    open_file_as_archive(c.cpu, args[0], args[1], args[2], args[3], args[4]).unwrap_or(0) as u64
}

pub const OPEN_FILE_AS_ARCHIVE: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileOpenFileAsArchive",
    at: 0x1501_D600,
    starts: &[0x81, 0xEC, 0x10, 0x01, 0x00, 0x00],
    pop: 0x14,
    handler: open_as_archive,
    check: Some(check_open_as_archive),
};

// SFileOpenArchive (#266, 0x1501d3b0): an archive on disk, all of it
// Storm's steps (no call to the original): its name made a path (as it
// is when it's a file there, else from the root or in the program's
// folder), a CD's drive told apart, the file opened (CreateFileA),
// Storm's record made and loaded as SFileOpenFileAsArchive's
// (`load_archive`).

/// The system's: GetDriveTypeA, GetVolumeInformationA, GetDiskFreeSpaceA.
const GET_DRIVE_TYPE: u32 = 0x1504_11C8;
const GET_VOLUME_INFORMATION: u32 = 0x1504_11C4;
const GET_DISK_FREE_SPACE: u32 = 0x1504_11C0;

/// Whether the path's drive is the game's CD (0x15017990): its root's
/// drive type, file system's flags & 4, the file system's name's first
/// word, free clusters and bytes per sector xored, folded to 16 bits:
/// 0x1f00 or 0x805. Its volume's information or free space not got: no.
fn on_cd(cpu: &mut dyn Cpu, path: u32) -> bool {
    let b = crate::win::heap::alloc(0x140);
    let (root, bytes, free, fs_flags, sectors, total, fs) = (b, b + 4, b + 8, b + 0xC, b + 0x10, b + 0x14, b + 0x18);
    cpu.call(STR_COPY, &[root, path, 4]);
    let drive = call_import(cpu, GET_DRIVE_TYPE, &[root]);
    unsafe { mem::write(fs, &[0u8; 0x104]) };
    wr(fs_flags, 0);
    let mut yes = false;
    if call_import(cpu, GET_VOLUME_INFORMATION, &[root, 0, 0, 0, 0, fs_flags, fs, 0x104]) != 0 {
        for at in [sectors, bytes, free, total] {
            wr(at, 0);
        }
        if call_import(cpu, GET_DISK_FREE_SPACE, &[root, sectors, bytes, free, total]) != 0 {
            let v = (rd(fs_flags) & 4) ^ rd(fs) ^ rd(free) ^ rd(bytes) ^ drive;
            let h = (v >> 16 ^ v) & 0xFFFF;
            yes = h == 0x1F00 || h == 0x805;
        }
    }
    crate::win::heap::free(b);
    yes
}

/// `SFileOpenArchive(name, priority, flags, HANDLE*)` as Storm does it:
/// `*out` 0 first; no name or no `out`: Storm's error 0x57, 0. Under
/// Storm's lock (its crypt table made the first time): the name a path,
/// flags & 1 (only from a CD) and not on one: error 0xf, 0; not opened: 0
/// (CreateFileA's error). Storm's record ("AUARCHIVEREC", zeroed): its
/// path, file, way of reading (+0x110: 3 on a CD, else flags & 2), +0x114
/// flags & 4, its priority, one reference, its header's buffer, its
/// file's size where it ends; loaded (`load_archive`): what that returns.
pub fn open_archive(cpu: &mut dyn Cpu, name: u32, priority: u32, flags: u32, out: u32) -> u32 {
    if out != 0 {
        wr(out, 0);
    }
    if out == 0 || unsafe { mem::slice(name, 1)[0] } == 0 {
        set_error(cpu, 0x57);
        return 0;
    }
    import(cpu, ENTER, &[LOCK]);
    if rd(CRYPT) == 0 {
        init_crypt(cpu, 0x10_0001);
    }
    let path = crate::win::heap::alloc(0x104);
    cpu.call(STR_COPY, &[path, name, 0x104]);
    unsafe { mem::write(path + 0x103, &[0]) };
    if (call_import(cpu, GET_FILE_ATTRIBUTES, &[path]) >> 4) & 1 != 0 {
        let n = crate::win::msvcr80::bytes(name).to_vec();
        let has = |w: &[u8]| n.windows(w.len()).any(|x| x == w);
        if n[0] == b'\\' || has(b":\\") || has(b"\\\\") {
            cpu.call(STR_COPY, &[path, name, 0x104]);
        } else {
            in_program_dir(cpu, &n, false, path);
        }
    }
    let cd = on_cd(cpu, path);
    let fail = |cpu: &mut dyn Cpu, error: Option<u32>| {
        if let Some(e) = error {
            set_error(cpu, e);
        }
        import(cpu, LEAVE, &[LOCK]);
        crate::win::heap::free(path);
        0
    };
    if flags & 1 != 0 && !cd {
        return fail(cpu, Some(0xF));
    }
    let h = call_import(cpu, CREATE_FILE, &[path, 0x8000_0000, 1, 0, 3, 0, 0]);
    if h == u32::MAX {
        return fail(cpu, None);
    }
    let rec = alloc(cpu, 0x25C, ARCHIVE_REC, u32::MAX - 1, 8);
    if rec != 0 {
        wr(rec, 0);
        wr(rec + 4, 0);
    }
    cpu.call(STR_COPY, &[rec + 8, path, 0x104]);
    crate::win::heap::free(path);
    wr(rec + 0x10C, h);
    wr(rec + 0x110, if cd { 3 } else { (flags >> 1) & 1 });
    wr(rec + 0x118, priority);
    wr(rec + 0x148, 1);
    wr(rec + 0x114, (flags >> 2) & 1);
    let header = alloc(cpu, 0x20, SFILE_CPP, 0x1050, 0);
    wr(rec + 0x138, header);
    wr(rec + 0x130, 0);
    let size = call_import(cpu, GET_FILE_SIZE, &[h, 0]);
    wr(rec + 0x134, size);
    wr(rec + 0x258, 0);
    let r = load_archive(cpu, rec, flags, out);
    import(cpu, LEAVE, &[LOCK]);
    r
}

/// Storm's and ours on archives on disk: storm-rs's MPQs (with
/// (attributes) and without, one after 0x600 bytes of others, a map), the
/// game's own by their names in its folder (War3Patch.mpq, war3.MPQ),
/// bytes that aren't an MPQ, a file too short, an empty one, a folder,
/// one missing, an empty name, no `out`; priorities 0-9, flags 0-7,
/// Storm's callback for files opened: what's returned, Storm's error,
/// `*out`, the archive made (its record but its links, buffers and
/// file's handle; its place among the archives, header, tables, blocks
/// with their (attributes)) and the callback's calls the same.
pub fn check_open_archive(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use storm_rs::*;
    let original = super::original_of("SFileOpenArchive").ok_or("no original")?;
    let dir = std::env::temp_dir().join(format!("wc3run-openarchive-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("folder.mpq")).map_err(|e| e.to_string())?;
    let big: Vec<u8> = (0..20_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 9) as u8).collect();
    let make = |name: &str, attributes: bool, prefix: usize| -> Result<(), String> {
        let path = dir.join(format!("{name}.part"));
        let mut b = archive::MpqArchiveBuilder::new(&path).options(archive::create::MpqCreateOptions::v1().create_attributes(attributes));
        b = b
            .add_file_with_flags("a.txt", b"bytes".to_vec(), MPQ_FILE_EXISTS)
            .add_file_with_flags("war3map.j", big.clone(), MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS | MPQ_FILE_ENCRYPTED)
            .add_file_localized("c.txt", b"german".to_vec(), MPQ_FILE_EXISTS, 0x407);
        b.build().map_err(|e| e.to_string())?;
        let bytes = [vec![0x5A; prefix], std::fs::read(&path).map_err(|e| e.to_string())?].concat();
        std::fs::remove_file(&path).ok();
        std::fs::write(dir.join(name), bytes).map_err(|e| e.to_string())
    };
    make("attrs.mpq", true, 0)?;
    make("plain.mpq", false, 0)?;
    make("later.mpq", true, 0x600)?;
    make("map.w3x", true, 0x200)?;
    std::fs::write(dir.join("junk.mpq"), &big[..3000]).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("tiny.mpq"), b"MPQ\x1a").map_err(|e| e.to_string())?;
    std::fs::write(dir.join("empty.mpq"), b"").map_err(|e| e.to_string())?;
    let mut pool: Vec<String> = ["attrs.mpq", "plain.mpq", "later.mpq", "map.w3x", "junk.mpq", "tiny.mpq", "empty.mpq", "folder.mpq", "missing.mpq"]
        .iter()
        .map(|n| crate::win::fs::guest(&dir.join(n)))
        .collect();
    pool.extend(["War3Patch.mpq", "war3.MPQ", "missing.mpq", ""].map(String::from));
    let names: Vec<u32> = pool.iter().map(|s| crate::win::new_cstr(s)).collect();
    let callback = cpu.thunk(8, Arc::new(|c: &mut Call| seen(9, c, 2))).map_err(|e| e.to_string())?;
    let out = crate::win::heap::alloc(4);
    let kept = [rd(OPENED), rd(OPENED + 4)];
    let mut fl = Floats(0x5EED_0266_0000_0001);
    let mut n = 0;
    let result = (|| -> Result<(), String> {
        for t in 0..400 {
            let pick = fl.bits() as usize % pool.len();
            let priority = fl.bits() % 10;
            let flags = fl.bits() % 8;
            let to = if fl.bits() % 25 == 0 { 0 } else { out };
            wr(OPENED, if fl.bits() % 2 == 0 { callback } else { 0 });
            wr(OPENED + 4, fl.bits());
            let run = |cpu: &mut dyn Cpu, ours: bool| -> (u32, Vec<u32>, Vec<u32>, Vec<Vec<u32>>) {
                wr(ERROR, 0xDEAD);
                wr(out, 0xAAAA);
                let r = if ours { open_archive(cpu, names[pick], priority, flags, to) } else { cpu.call(original, &[names[pick], priority, flags, to]) };
                let rec = rd(out);
                let made = if rec != 0xAAAA && rec != 0 { describe_archive(rec) } else { Vec::new() };
                let calls = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
                if !made.is_empty() {
                    cpu.call(CLOSE_ARCHIVE_AT, &[rec]);
                }
                SEEN.with(|s| s.borrow_mut().clear());
                (r, vec![rd(ERROR), (rec == 0xAAAA) as u32, (rec == 0) as u32], made, calls)
            };
            let theirs = run(cpu, false);
            let ours = run(cpu, true);
            if ours != theirs {
                let at = theirs.2.iter().zip(&ours.2).position(|(x, y)| x != y);
                return Err(format!(
                    "case {t}: {:?} (priority {priority}, flags {flags}, out {to:#x}): Storm's {:x?}, ours {:x?}; the archives made differ at word {at:?} ({} / {} words)",
                    pool[pick],
                    (theirs.0, &theirs.1, &theirs.3),
                    (ours.0, &ours.1, &ours.3),
                    theirs.2.len(),
                    ours.2.len()
                ));
            }
            n += 1;
        }
        Ok(())
    })();
    wr(OPENED, kept[0]);
    wr(OPENED + 4, kept[1]);
    for x in names.into_iter().chain([out]) {
        crate::win::heap::free(x);
    }
    std::fs::remove_dir_all(&dir).ok();
    result.map(|_| n)
}

/// What's compared of an archive on disk Storm or ours made: its record
/// (not its links, buffers or file's handle), its place among the
/// archives, header, tables.
fn describe_archive(rec: u32) -> Vec<u32> {
    let mut v: Vec<u32> = (0..0x25C / 4).map(|i| rd(rec + 4 * i)).collect();
    for k in [0, 4, 0x10C, 0x128, 0x138, 0x13C, 0x140] {
        v[k / 4] = 0;
    }
    let mut a = rd(FIRST);
    let mut place = 0;
    while (a as i32) > 0 && a != rec {
        place += 1;
        a = rd(a + 4);
    }
    v.push(place);
    let header = rd(rec + 0x138);
    v.extend((0..8).map(|i| rd(header + 4 * i)));
    let (hashes, blocks) = (rd(header + 0x18), rd(header + 0x1C));
    v.extend((0..hashes * 4).map(|i| rd(rd(rec + 0x140) + 4 * i)));
    v.extend((0..blocks * 11).map(|i| rd(rd(rec + 0x13C) + 4 * i)));
    v
}

/// What's compared of an archive Storm or ours made of a file: the
/// record (its links, buffers and file as their place in the list and
/// what they hold), its header, tables, the file it keeps (not its links
/// and buffers).
fn describe(rec: u32) -> Vec<u32> {
    let mut v: Vec<u32> = (0..0x25C / 4).map(|i| rd(rec + 4 * i)).collect();
    for k in [0, 4, 0x128, 0x138, 0x13C, 0x140, 0x14C] {
        v[k / 4] = 0;
    }
    let mut a = rd(FIRST);
    let mut place = 0;
    while (a as i32) > 0 && a != rec {
        place += 1;
        a = rd(a + 4);
    }
    v.push(place);
    // An archive on disk (no file of another kept): SFileOpenArchive's,
    // its record alone (not its file's handle).
    if rd(rec + 0x14C) == 0 {
        v[0x10C / 4] = 0;
        return v;
    }
    let header = rd(rec + 0x138);
    v.extend((0..8).map(|i| rd(header + 4 * i)));
    let (hashes, blocks) = (rd(header + 0x18), rd(header + 0x1C));
    v.extend((0..hashes * 4).map(|i| rd(rd(rec + 0x140) + 4 * i)));
    v.extend((0..blocks * 11).map(|i| rd(rd(rec + 0x13C) + 4 * i)));
    let f = rd(rec + 0x14C);
    let mut fv: Vec<u32> = (0..0x158 / 4).map(|i| rd(f + 4 * i)).collect();
    for k in [0, 4, 0x12C, 0x138] {
        fv[k / 4] = 0;
    }
    v.extend(fv);
    v
}

/// Storm's and ours on archives in files of an archive made by storm-rs
/// (opened by Storm over another): an MPQ with (attributes), one without,
/// one after 0x600 bytes of others (its header found later), one packed
/// (Storm's error), bytes that aren't an MPQ (not found in the file: Storm
/// frees it and leaves the file open), a file too short, a name missing;
/// in any archive or the first, priorities below, between and above the
/// two, flags 1 and 4, direct access 0-3 (MPQs on disk among the names),
/// Storm's callback for files opened: what's returned,
/// Storm's error, the archive made (its place, header, tables, blocks
/// with their (attributes), the file it keeps), the archives'
/// references and the callback's calls the same.
pub fn check_open_as_archive(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use storm_rs::*;
    let storm = crate::loader::find("storm.dll").ok_or("no Storm")?;
    let open_archive = crate::loader::export(storm, "#266").ok_or("Storm has no #266")?;
    let original = super::original_of(OPEN_FILE_AS_ARCHIVE.name).ok_or("no original")?;
    let dir = std::env::temp_dir().join(format!("wc3run-asarchive-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let big: Vec<u8> = (0..20_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 9) as u8).collect();
    let inner = |name: &str, attributes: bool, prefix: usize| -> Result<Vec<u8>, String> {
        let path = dir.join(name);
        let mut b = archive::MpqArchiveBuilder::new(&path).options(archive::create::MpqCreateOptions::v1().create_attributes(attributes));
        b = b
            .add_file_with_flags("a.txt", b"inner bytes".to_vec(), MPQ_FILE_EXISTS)
            .add_file_with_flags("b.j", big.clone(), MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS | MPQ_FILE_ENCRYPTED)
            .add_file_localized("c.txt", b"german".to_vec(), MPQ_FILE_EXISTS, 0x407);
        b.build().map_err(|e| e.to_string())?;
        // (Its tables are from its header: bytes before it move nothing.)
        Ok([vec![0x5A; prefix], std::fs::read(&path).map_err(|e| e.to_string())?].concat())
    };
    let outer = dir.join("outer.mpq");
    let mut b = archive::MpqArchiveBuilder::new(&outer).options(archive::create::MpqCreateOptions::v1().create_attributes(true));
    for (name, data, flags) in [
        ("War3_low.mpq", inner("i1", true, 0)?, MPQ_FILE_EXISTS),
        ("plain.mpq", inner("i2", false, 0)?, MPQ_FILE_EXISTS),
        ("later.mpq", inner("i3", true, 0x600)?, MPQ_FILE_EXISTS),
        ("packed.mpq", inner("i4", true, 0)?, MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS),
        ("junk.mpq", big[..3000].to_vec(), MPQ_FILE_EXISTS),
        ("tiny.mpq", b"MPQ\x1a".to_vec(), MPQ_FILE_EXISTS),
    ] {
        b = b.add_file_with_flags(name, data, flags);
    }
    b.build().map_err(|e| e.to_string())?;
    let other = dir.join("other.mpq");
    archive::MpqArchiveBuilder::new(&other).add_file_with_flags("x.txt", b"x".to_vec(), MPQ_FILE_EXISTS).build().map_err(|e| e.to_string())?;
    let mut handles = Vec::new();
    for (path, priority) in [(&outer, 5), (&other, 3)] {
        let (name, out) = (crate::win::new_cstr(&crate::win::fs::guest(path)), crate::win::heap::alloc(4));
        let ok = cpu.call(open_archive, &[name, priority, 0, out]);
        handles.push(rd(out));
        crate::win::heap::free(name);
        crate::win::heap::free(out);
        if ok == 0 {
            return Err(format!("Storm can't open {}", path.display()));
        }
    }
    let (p, q) = (handles[0], handles[1]);
    // With direct access on, archives on disk too (by their full paths:
    // opened as archives of their own).
    let on_disk = |n: &str| crate::win::fs::guest(&dir.join(n));
    let pool: Vec<String> = ["War3_low.mpq", "war3_LOW.MPQ", "plain.mpq", "later.mpq", "packed.mpq", "junk.mpq", "tiny.mpq", "missing.mpq"].iter().map(|s| s.to_string()).chain([on_disk("i1"), on_disk("i2"), on_disk("none")]).collect();
    let names: Vec<u32> = pool.iter().map(|s| crate::win::new_cstr(s)).collect();
    let direct_kept = rd(DIRECT);
    let callback = cpu.thunk(8, Arc::new(|c: &mut Call| seen(9, c, 2))).map_err(|e| e.to_string())?;
    let out = crate::win::heap::alloc(4);
    let kept = [rd(OPENED), rd(OPENED + 4)];
    let mut fl = Floats(0x5EED_0293_0000_0001);
    let mut n = 0;
    let result = (|| -> Result<(), String> {
        for t in 0..600 {
            let pick = fl.bits() as usize % pool.len();
            let archive = if fl.bits() % 3 == 0 { p } else { 0 };
            let priority = fl.bits() % 8;
            let flags = [0, 1, 4, 5][fl.bits() as usize % 4];
            let direct = [0, 0, 1, 2, 3][fl.bits() as usize % 5];
            wr(DIRECT, direct);
            wr(OPENED, if fl.bits() % 2 == 0 { callback } else { 0 });
            wr(OPENED + 4, fl.bits());
            let run = |cpu: &mut dyn Cpu, ours: bool| -> Option<(u32, Vec<u32>, Vec<u32>, Vec<Vec<u32>>)> {
                wr(ERROR, 0xDEAD);
                wr(out, 0xAAAA);
                let refs = (rd(p + 0x148), rd(q + 0x148));
                let args = [archive, names[pick], priority, flags, out];
                let r = if ours { open_file_as_archive(cpu, args[0], args[1], args[2], args[3], args[4])? } else { cpu.call(original, &args) };
                let rec = rd(out);
                let made = if rec != 0xAAAA && rec != 0 { describe(rec) } else { Vec::new() };
                let calls = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
                if !made.is_empty() {
                    cpu.call(CLOSE_ARCHIVE_AT, &[rec]);
                }
                SEEN.with(|s| s.borrow_mut().clear());
                let fields = vec![rd(ERROR), (rec == 0xAAAA) as u32, rd(p + 0x148).wrapping_sub(refs.0), rd(q + 0x148).wrapping_sub(refs.1), rd(p + 0x11C), rd(q + 0x11C)];
                Some((r, fields, made, calls))
            };
            let theirs = run(cpu, false).expect("the original's");
            let ours = run(cpu, true).ok_or(format!("case {t}: ours declined"))?;
            if ours != theirs {
                let at = theirs.2.iter().zip(&ours.2).position(|(x, y)| x != y);
                return Err(format!(
                    "case {t}: {} (priority {priority}, flags {flags}, direct {direct}, in {archive:#x}): Storm's {:x?}, ours {:x?}; the archives made differ at word {at:?} ({} / {} words)",
                    pool[pick],
                    (theirs.0, &theirs.1, &theirs.3),
                    (ours.0, &ours.1, &ours.3),
                    theirs.2.len(),
                    ours.2.len()
                ));
            }
            n += 1;
        }
        Ok(())
    })();
    wr(OPENED, kept[0]);
    wr(OPENED + 4, kept[1]);
    wr(DIRECT, direct_kept);
    for h in [p, q] {
        cpu.call(CLOSE_ARCHIVE_AT, &[h]);
    }
    for x in names.into_iter().chain([out]) {
        crate::win::heap::free(x);
    }
    std::fs::remove_dir_all(&dir).ok();
    result.map(|_| n)
}

/// `SFileUnloadFile(buffer)` (#280, 0x15017d00): a buffer of
/// SFileLoadFile's freed (SMemFree with Storm's file and line), 1; a null
/// one Storm's error 0x57, 0.
fn unload(c: &mut Call) -> u64 {
    let p = c.arg(0);
    if p == 0 {
        set_error(c.cpu, 0x57);
        return 0;
    }
    free(c.cpu, p, SFILE_CPP, 0x1404);
    1
}

/// Storm's and ours on buffers made up and null, SMemFree and
/// SetLastError stand-ins noting their calls: what's returned, the calls,
/// Storm's error the same.
fn check_unload(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(UNLOAD_FILE.name).ok_or("no original")?;
    let stand = |cpu: &mut dyn Cpu, which: u32, n: u32| cpu.thunk(4 * n as u16, Arc::new(move |c: &mut Call| seen(which, c, n))).map_err(|e| e.to_string());
    let (free_s, error_s) = (stand(cpu, 3, 4)?, stand(cpu, 4, 1)?);
    let kept_slot = rd(SET_LAST_ERROR);
    let mut kept = [0u8; 5];
    let mut j = [0xE9, 0, 0, 0, 0];
    j[1..].copy_from_slice(&free_s.wrapping_sub(FREE + 5).to_le_bytes());
    unsafe {
        kept.copy_from_slice(mem::slice(FREE, 5));
        mem::write(FREE, &j);
    }
    wr(SET_LAST_ERROR, error_s);
    let kept_error = rd(ERROR);
    // Ours called as the game calls it (its handler behind a thunk).
    let ours_at = cpu.thunk(4, Arc::new(unload)).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x5EED_0280_0000_0001);
    let n = 1000;
    let mut r = Ok(n);
    for i in 0..n {
        let p = if i % 5 == 0 { 0 } else { fl.bits() };
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            wr(ERROR, 0xDEAD);
            let e = cpu.call(if ours { ours_at } else { original }, &[p]);
            (e, rd(ERROR), SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())))
        };
        let (theirs, ours) = (run(cpu, false), run(cpu, true));
        if theirs != ours {
            r = Err(format!("SFileUnloadFile({p:#x}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    unsafe { mem::write(FREE, &kept) };
    wr(SET_LAST_ERROR, kept_slot);
    wr(ERROR, kept_error);
    r
}

pub const UNLOAD_FILE: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileUnloadFile",
    at: 0x1501_7D00,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0x85, 0xC0, 0x75, 0x0C],
    pop: 4,
    handler: unload,
    check: Some(check_unload),
};

/// `SFileGetArchiveName(archive, buffer, size)` (#275, 0x15018b30): the
/// archive's name (+8) copied out under Storm's lock (SStrCopy: ours), 1;
/// the buffer emptied first; a null buffer Storm's error 0x57, 0. A null
/// archive: address 8 read, as Storm does (a fault).
fn archive_name(c: &mut Call) -> u64 {
    let (a, buf, size) = (c.arg(0), c.arg(1), c.arg(2));
    if buf == 0 {
        set_error(c.cpu, 0x57);
        return 0;
    }
    if a == 0 {
        // Storm's: the buffer's first byte 0, the lock taken, the name
        // copied from address 8 (a fault).
        unsafe { mem::write(buf, &[0]) };
        import(c.cpu, ENTER, &[LOCK]);
        return super::fault_read(c.cpu, 8) as u64;
    }
    unsafe { mem::write(buf, &[0]) };
    import(c.cpu, ENTER, &[LOCK]);
    c.cpu.call(STR_COPY, &[buf, a + 8, size]);
    import(c.cpu, LEAVE, &[LOCK]);
    1
}

/// SStrCopy(to, from, max).
const STR_COPY: u32 = 0x1503_3CE0;

/// Storm's and ours on names made up (empty, long, of bytes above 0x7f)
/// in a page, sizes 0 to past the name, null buffers; the lock's and
/// SetLastError's stand-ins noting their calls: what's returned, the
/// page, the calls, Storm's error the same.
fn check_archive_name(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(ARCHIVE_NAME.name).ok_or("no original")?;
    let stand = |cpu: &mut dyn Cpu, which: u32, n: u32| cpu.thunk(4 * n as u16, Arc::new(move |c: &mut Call| seen(which, c, n))).map_err(|e| e.to_string());
    let (enter, leave, error_s) = (stand(cpu, 0, 1)?, stand(cpu, 1, 1)?, stand(cpu, 4, 1)?);
    let slots = [(ENTER, enter), (LEAVE, leave), (SET_LAST_ERROR, error_s)];
    let kept: Vec<u32> = slots.iter().map(|&(s, _)| rd(s)).collect();
    for &(s, t) in &slots {
        wr(s, t);
    }
    let kept_error = rd(ERROR);
    let ours_at = cpu.thunk(12, Arc::new(archive_name)).map_err(|e| e.to_string())?;
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let (a, buf) = (page, page + 0x1000);
    let mut fl = Floats(0x5EED_0275_0000_0001);
    let n = 20_000;
    let mut r = Ok(n);
    for i in 0..n {
        let len = match fl.bits() % 4 {
            0 => 0,
            1 => fl.bits() % 8,
            2 => fl.bits() % 0x104,
            _ => 0x100 + fl.bits() % 0x200,
        };
        let name: Vec<u8> = (0..len).map(|_| (fl.bits() % 255 + 1) as u8).collect();
        let size = match fl.bits() % 4 {
            0 => fl.bits() % 3,
            1 => len + 1,
            2 => fl.bits() % 0x300,
            _ => 0x104,
        };
        let b = if i % 10 == 0 { 0 } else { buf + fl.bits() % 4 };
        let set = || unsafe {
            mem::write(page, &[0xAA; 0x2000]);
            mem::write(a + 8, &name);
            mem::write(a + 8 + len, &[0]);
        };
        let run = |cpu: &mut dyn Cpu, f: u32| {
            set();
            wr(ERROR, 0xDEAD);
            let e = cpu.call(f, &[a, b, size]);
            (e, rd(ERROR), unsafe { mem::slice(page, 0x2000) }.to_vec(), SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())))
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        if theirs != ours {
            let at = theirs.2.iter().zip(&ours.2).position(|(x, y)| x != y);
            r = Err(format!("SFileGetArchiveName(a name of {len}, {b:#x}, {size}): Storm's {} {:x} {:x?}, ours {} {:x} {:x?}; the page differs at {at:x?}", theirs.0, theirs.1, theirs.3, ours.0, ours.1, ours.3));
            break;
        }
    }
    mem::unmap(page);
    for (&(s, _), &v) in slots.iter().zip(&kept) {
        wr(s, v);
    }
    wr(ERROR, kept_error);
    r
}

pub const ARCHIVE_NAME: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileGetArchiveName",
    at: 0x1501_8B30,
    starts: &[0x56, 0x8B, 0x74, 0x24, 0x0C, 0x85, 0xF6],
    pop: 12,
    handler: archive_name,
    check: Some(check_archive_name),
};

/// `SFileSetLocale(locale)` (#272, 0x15017cd0): its low word put in the
/// locale's word (the platform's byte after it kept); EAX that word over
/// the caller's EAX's high word (Storm's `mov ax`).
fn set_locale(c: &mut Call) -> u64 {
    let v = c.arg(0) as u16;
    unsafe { mem::write(LOCALE, &v.to_le_bytes()) };
    ((c.eax & 0xFFFF_0000) | v as u32) as u64
}

/// SFileSetLocale's: locales (the game's, 0, made up with high words) over
/// the locale and its platform's byte made up: the 4 bytes after and
/// EAX's low word (its high word the caller's: neither call's here).
fn check_set_locale(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(SET_LOCALE.name).ok_or("no original")?;
    let kept = rd(LOCALE);
    let ours_at = cpu.thunk(4, Arc::new(set_locale)).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x5EED_0272_0000_0001);
    let n = 2000;
    let mut r = Ok(n);
    for t in 0..n {
        let v = match fl.bits() % 4 {
            0 => [0, 0x409, 0x407, 0x419, 0x804][fl.bits() as usize % 5],
            1 => fl.bits(),
            _ => fl.bits() & 0xFFFF,
        };
        let before = fl.bits();
        let theirs = {
            wr(LOCALE, before);
            let e = cpu.call(original, &[v]);
            (e & 0xFFFF, rd(LOCALE))
        };
        let ours = {
            wr(LOCALE, before);
            let e = cpu.call(ours_at, &[v]);
            (e & 0xFFFF, rd(LOCALE))
        };
        if theirs != ours {
            r = Err(format!("SFileSetLocale case {t} ({v:#x} over {before:#x}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    wr(LOCALE, kept);
    r
}

pub const SET_LOCALE: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileSetLocale",
    at: 0x1501_7CD0,
    starts: &[0x66, 0x8B, 0x44, 0x24, 0x04, 0x66, 0xA3, 0x14, 0xC4, 0x04, 0x15],
    pop: 4,
    handler: set_locale,
    check: Some(check_set_locale),
};

/// `SFileSetBasePath(path)` (#270, 0x15018c80): no path, error 0x57 and
/// 0; an empty one: the program's folder emptied (no lock: made again
/// from the module's at the next use), 1; one with its backslash (one put
/// after when it has none) and NUL over 0x104 bytes: error
/// ERROR_BAD_PATHNAME (0xa1) and 0; else under the lock it the folder
/// (SStrCopy), a backslash put after (SStrPack: the folder's last byte
/// made 0 too), 1.
fn set_base_path(cpu: &mut dyn Cpu, path: u32) -> u32 {
    if path == 0 {
        set_error(cpu, 0x57);
        return 0;
    }
    let s = crate::win::msvcr80::bytes(path).to_vec();
    if s.is_empty() {
        unsafe { mem::write(PROGRAM_DIR, &[0]) };
        return 1;
    }
    let ends = s.last() == Some(&b'\\');
    if s.len() + !ends as usize + 1 > 0x104 {
        set_error(cpu, 0xA1);
        return 0;
    }
    import(cpu, ENTER, &[LOCK]);
    let mut v = s;
    if !ends {
        // SStrPack's: its last byte (0x103) a NUL first.
        unsafe { mem::write(PROGRAM_DIR + 0x103, &[0]) };
        v.push(b'\\');
    }
    v.push(0);
    unsafe { mem::write(PROGRAM_DIR, &v) };
    import(cpu, LEAVE, &[LOCK]);
    1
}

fn set_base_path_r(c: &mut Call) -> u64 {
    let path = c.arg(0);
    set_base_path(c.cpu, path) as u64
}

/// SFileSetBasePath's: paths (none, empty, with and without a backslash,
/// slashes, of 0x101-0x104 bytes with and without one, made up), the
/// folder made up before: what's returned, Storm's error, the folder's
/// 0x104 bytes and the 4 after (the folder put back after).
fn check_set_base_path(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(SET_BASE_PATH.name).ok_or("no original")?;
    let kept = unsafe { mem::slice(PROGRAM_DIR, 0x108) }.to_vec();
    let buf = crate::win::heap::alloc(0x200);
    let mut fl = Floats(0x5EED_0270_0000_0001);
    let n = 3000;
    let mut r = Ok(n);
    for t in 0..n {
        let path: Option<Vec<u8>> = match fl.bits() % 9 {
            0 => None,
            1 => Some(vec![]),
            2 => Some(b"C:\\Games\\WC3\\".to_vec()),
            3 => Some(b"C:/Games/WC3".to_vec()),
            4 | 5 => {
                let mut v = vec![b'p'; 0x100 + fl.bits() as usize % 6];
                if fl.bits() % 2 == 0 {
                    let l = v.len();
                    v[l - 1] = b'\\';
                }
                Some(v)
            }
            _ => Some((0..fl.bits() % 40).map(|_| [b'a', b'\\', b'/', b':', 0xC1, b'Z'][fl.bits() as usize % 6]).collect()),
        };
        let before: Vec<u8> = (0..0x108).map(|_| fl.bits() as u8 | 1).collect();
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            let p = match &path {
                None => 0,
                Some(v) => {
                    unsafe {
                        mem::write(buf, v);
                        mem::write(buf + v.len() as u32, &[0]);
                    }
                    buf
                }
            };
            unsafe { mem::write(PROGRAM_DIR, &before) };
            wr(ERROR, 0xDEAD);
            let ret = if ours { set_base_path(cpu, p) } else { cpu.call(original, &[p]) };
            (ret, rd(ERROR), unsafe { mem::slice(PROGRAM_DIR, 0x108) }.to_vec())
        };
        let (theirs, ours) = (run(cpu, false), run(cpu, true));
        if theirs != ours {
            let at = theirs.2.iter().zip(&ours.2).position(|(a, b)| a != b);
            r = Err(format!("SFileSetBasePath case {t} ({:?} bytes): Storm's {:#x} error {:#x}, ours {:#x} error {:#x}; the folder differs at {at:?}", path.as_ref().map(|v| v.len()), theirs.0, theirs.1, ours.0, ours.1));
            break;
        }
    }
    unsafe { mem::write(PROGRAM_DIR, &kept) };
    crate::win::heap::free(buf);
    r
}

pub const SET_BASE_PATH: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileSetBasePath",
    at: 0x1501_8C80,
    starts: &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x85, 0xF6, 0x75, 0x0D],
    pop: 4,
    handler: set_base_path_r,
    check: Some(check_set_base_path),
};

/// `SFileGetLocale()` (#294, 0x15017ce0): the locale's word in AX (EAX's
/// high word the caller's: Storm's `mov ax`).
fn get_locale(c: &mut Call) -> u64 {
    let v = u16::from_le_bytes(unsafe { [mem::slice(LOCALE, 2)[0], mem::slice(LOCALE + 1, 1)[0]] });
    ((c.eax & 0xFFFF_0000) | v as u32) as u64
}

/// SFileGetLocale's: the locale and the platform's byte made up: EAX's low
/// word (its high word the caller's).
fn check_get_locale(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(GET_LOCALE.name).ok_or("no original")?;
    let kept = rd(LOCALE);
    let ours_at = cpu.thunk(0, Arc::new(get_locale)).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x5EED_0294_0000_0001);
    let n = 2000;
    let mut r = Ok(n);
    for t in 0..n {
        let v = if fl.bits() % 3 == 0 { [0, 0x409, 0x407, 0x419][fl.bits() as usize % 4] } else { fl.bits() };
        wr(LOCALE, v);
        let theirs = cpu.call(original, &[]) & 0xFFFF;
        let ours = cpu.call(ours_at, &[]) & 0xFFFF;
        if theirs != ours || rd(LOCALE) != v {
            r = Err(format!("SFileGetLocale case {t} ({v:#x}): Storm's {theirs:#x}, ours {ours:#x}"));
            break;
        }
    }
    wr(LOCALE, kept);
    r
}

pub const GET_LOCALE: super::Replacement = super::Replacement {
    eax: false,
    name: "SFileGetLocale",
    at: 0x1501_7CE0,
    starts: &[0x66, 0xA1, 0x14, 0xC4, 0x04, 0x15, 0xC3],
    pop: 0,
    handler: get_locale,
    check: Some(check_get_locale),
};

/// `Storm151(archive, release)` (#151, 0x15018960): under SFile's lock the
/// archive's references (+0x258) one more (release 0) or one less; 1.
fn storm151(c: &mut Call) -> u64 {
    let (archive, release) = (c.arg(0), c.arg(1));
    import(c.cpu, ENTER, &[LOCK]);
    let at = archive.wrapping_add(0x258);
    wr(at, rd(at).wrapping_add(if release == 0 { 1 } else { u32::MAX }));
    import(c.cpu, LEAVE, &[LOCK]);
    1
}

/// Storm151's: made-up archives' words (0, 1, any, wrapping), release 0,
/// 1, any: what's returned and the word.
fn check_151(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(STORM_151.name).ok_or("no original")?;
    let ours_at = cpu.thunk(8, Arc::new(storm151)).map_err(|e| e.to_string())?;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut fl = Floats(0x5EED_0151_0000_0001);
    let n = 1000;
    let mut r = Ok(n);
    for t in 0..n {
        let word = [0, 1, u32::MAX, fl.bits()][fl.bits() as usize % 4];
        let release = [0, 1, fl.bits()][fl.bits() as usize % 3];
        let archive = page + 4 * (fl.bits() % 0x100);
        let run = |cpu: &mut dyn Cpu, f: u32| {
            wr(archive + 0x258, word);
            let ret = cpu.call(f, &[archive, release]);
            (ret, rd(archive + 0x258))
        };
        let (theirs, ours) = (run(cpu, original), run(cpu, ours_at));
        if theirs != ours {
            r = Err(format!("Storm151 case {t} ({word:#x}, release {release:#x}): Storm's {theirs:x?}, ours {ours:x?}"));
            break;
        }
    }
    mem::unmap(page);
    r
}

pub const STORM_151: super::Replacement = super::Replacement {
    eax: false,
    name: "Storm151",
    at: 0x1501_8960,
    starts: &[0x68, 0x20, 0xC4, 0x04, 0x15, 0xFF, 0x15, 0xF8, 0x10, 0x04, 0x15],
    pop: 8,
    handler: storm151,
    check: Some(check_151),
};

/// The requests' thread's stop flag, its queue, its list of done
/// requests, its Dda streams (each list's first at these), and
/// WaitForSingleObject.
const REQUESTS_STOP: u32 = 0x1504_C300;
const REQUESTS_QUEUE: u32 = 0x1504_961C;
/// Its last link (where a request is put), the one being read.
const REQUESTS_LAST: u32 = 0x1504_9618;
const REQUESTS_NOW: u32 = 0x1504_C304;
/// Whether it chooses by the place on disk; its bytes a second (0: as
/// fast as it can: SFileSetIoRate's).
const REQUESTS_BY_PLACE: u32 = 0x1504_9604;
const REQUESTS_RATE: u32 = 0x1504_C30C;
const REQUESTS_DONE: u32 = 0x1504_9634;
const DDA_STREAMS: u32 = 0x1504_9640;
const WAIT: u32 = 0x1504_113C;

/// Our start of the requests' thread (its address made once).
fn requests_start(cpu: &mut dyn Cpu) -> u32 {
    static AT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *AT.get_or_init(|| cpu.thunk(4, Arc::new(requests_thread)).expect("the requests' thread's start"))
}

/// The self-tests' alone: the requests' thread runs Storm's code
/// (0x1501abd0) rather than ours.
static STORMS_THREAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The requests' thread (Storm's 0x1501abd0), each turn: the queue's
/// next request (`take_request`) read under no lock (`serve`); none, or
/// the last one too lately for the rate asked ([0x1504c30c] bytes a
/// second), its event waited for (250 ms, or till it's time); until the
/// stop flag is set (cleared then, 0 returned). What queues: our
/// SFileReadFileEx's (`read_steps`) alone.
///
/// Not done: Dda's streams (their list, their done ones' events, a
/// request's +0x28 and +0x30). Only #255-#261, #283, #287 and #290 make or
/// feed them, and neither Game.dll, War3.exe nor worldedit.exe imports one
/// of these: a stream there is an error in the log (once), left alone.
fn requests_thread(c: &mut Call) -> u64 {
    if STORMS_THREAD.load(std::sync::atomic::Ordering::SeqCst) {
        let param = c.arg(0);
        return c.cpu.call(REQUESTS_START, &[param]) as u64;
    }
    let cpu = &mut *c.cpu;
    let mut before = call_import(cpu, GET_TICK_COUNT, &[]);
    // The last request's archive and its place on disk.
    let (mut archive, mut place) = (0, 0);
    while rd(REQUESTS_STOP) == 0 {
        let now = call_import(cpu, GET_TICK_COUNT, &[]);
        let rate = rd(REQUESTS_RATE);
        let gap = if rate != 0 { rd(super::mpq::REQUEST_SIZE).wrapping_mul(1000) / rate } else { 0 };
        import(cpu, ENTER, &[LOCK]);
        if [REQUESTS_DONE, DDA_STREAMS].iter().any(|&l| (rd(l) as i32) > 0) {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| log::error!("the requests' thread: a Dda stream (done {:#x}, streams {:#x}): not done by ours", rd(REQUESTS_DONE), rd(DDA_STREAMS)));
        }
        let (near, urgent) = take_request(cpu, archive, place);
        let req = if urgent != 0 {
            urgent
        } else if near != 0 && now.wrapping_sub(before) >= gap {
            near
        } else {
            import(cpu, LEAVE, &[LOCK]);
            let ms = if near != 0 { gap.wrapping_sub(now).wrapping_add(before) } else { 0xFA };
            call_import(cpu, WAIT, &[rd(REQUESTS_EVENT), ms]);
            continue;
        };
        (before, archive, place) = (now, rd(rd(req + 0xC) + 0x114), rd(req + 0x14));
        wr(REQUESTS_NOW, req);
        unlink(req);
        import(cpu, LEAVE, &[LOCK]);
        serve(cpu, req);
    }
    wr(REQUESTS_STOP, 0);
    0
}

/// The queue's next request (SFile_TakeRequest, 0x1501aad0): the nearest
/// on disk to the last one's place (in its archive on from a sector before
/// it, then from the archive's start, then another archive's; the last of
/// them without [0x15049604]) and the one due soonest when that's in a
/// second (a read waited for always is; 0 when not). A piece of a read
/// isn't taken while the piece before it is queued just before it.
fn take_request(cpu: &mut dyn Cpu, archive: u32, place: u32) -> (u32, u32) {
    let now = call_import(cpu, GET_TICK_COUNT, &[]);
    let (mut near, mut best) = (0, u32::MAX);
    let (mut urgent, mut soonest) = (0, i32::MAX);
    let mut r = rd(REQUESTS_QUEUE);
    while (r as i32) > 0 {
        let base = rd(r + 0x24);
        let previous = rd(rd(rd(r)) + 4);
        if base == 0 || (previous as i32) <= 0 || rd(previous + 0x24) != base {
            let way = if rd(REQUESTS_BY_PLACE) == 0 || rd(r + 0x30) != 0 {
                None
            } else {
                let a = rd(rd(r + 0xC) + 0x114);
                let from = if a != 0 { place.saturating_sub(rd(a + 0x124)) } else { 0 };
                let at = rd(r + 0x14);
                Some(if a != archive {
                    0xFFFF_FFFE
                } else if at < from {
                    at.wrapping_add(0x800_0000)
                } else {
                    at - from
                })
            };
            if way.is_none_or(|w| w <= best) {
                (near, best) = (r, way.unwrap_or(0));
            }
            let mut due = rd(r + 0x18).wrapping_sub(now) as i32;
            if rd(r + 0x1C) != 0 {
                due = due.min(1000);
            }
            if due < soonest {
                (urgent, soonest) = (r, due);
            }
        }
        r = rd(r + 4);
    }
    (near, if soonest <= 1000 { urgent } else { 0 })
}

/// A request taken off the queue, read as the requests' thread does: an
/// archive's file by its sectors (its check ended when it's all seen),
/// one on disk by SFile_ReadAt; how much at +0x3c. Its completion (+0x40,
/// its first word a function) called with the read's buffer, what's read
/// from its start to this request's end, and itself (first Storm's fatal
/// error when the file's CRC isn't (attributes)'s). Freed under the lock
/// unless it's waited for (+0x38 0: the reader frees it); its event set.
fn serve(cpu: &mut dyn Cpu, req: u32) {
    let field = |k: u32| rd(req + k);
    let (f, to, len) = (field(0xC), field(0x20), field(0x34));
    let got = if to == 0 {
        0
    } else if rd(f + 0x110) == u32::MAX {
        let n = read_sectors(cpu, f, to, field(0x10), len);
        end_check(f);
        n
    } else {
        read_disk_at(cpu, rd(f + 0x110), field(0x10), to, len, f + 8, 0, false).1
    };
    wr(req + 0x3C, got);
    let done = field(0x40);
    if done != 0 && rd(done) != 0 {
        wrong_check(cpu, f);
        let base = field(0x24);
        cpu.call(rd(done), &[base, field(0x3C).wrapping_add(field(0x20)).wrapping_sub(base), done]);
    }
    let event = field(8);
    import(cpu, ENTER, &[LOCK]);
    if field(0x38) != 0 {
        release_request(cpu, req);
    }
    wr(REQUESTS_NOW, 0);
    import(cpu, LEAVE, &[LOCK]);
    if event != 0 {
        import(cpu, SET_EVENT, &[event]);
    }
}

/// A request done with (SFile_ReleaseRequest, 0x1501a720, and its
/// SMemFree): its file's references one less (the last: destroyed),
/// unlinked, freed.
fn release_request(cpu: &mut dyn Cpu, req: u32) {
    let f = rd(req + 0xC);
    if f != 0 {
        let n = rd(f + 0x144).wrapping_sub(1);
        wr(f + 0x144, n);
        if n == 0 {
            destroy_file(cpu, f);
            free(cpu, f, DELETE, u32::MAX);
        }
    }
    unlink(req);
    free(cpu, req, DELETE, u32::MAX);
}

/// `f` under Storm's lock of its archives and files.
pub(super) fn locked<R>(cpu: &mut dyn Cpu, f: impl FnOnce(&mut dyn Cpu) -> R) -> R {
    import(cpu, ENTER, &[LOCK]);
    let r = f(cpu);
    import(cpu, LEAVE, &[LOCK]);
    r
}

/// SFileReadFileEx (0x1501b370) by Storm's own steps, from inside: what
/// `mpq::read_at` leaves (a block storm-rs doesn't give, a read by
/// requests past the file's end, a completion's callback); an archive's
/// file, or one on disk overlapped, with a buffer and something to read.
/// What Storm's buffer (+0x138) has first; then less than what's left of
/// the sector (0x1000 at most) through that buffer, else straight; the
/// archive's file read here under the lock, or, for one read by requests
/// or on disk, queued in requests of [0x150495fc] bytes for its thread:
/// overlapped 1 at once (`*read` left 0), else the last one waited for
/// out of the lock (the ones before it taken as whole). `done` (Storm's
/// seventh argument, a completion: its first word a function) goes with
/// the last request; a read not queued never calls it. Short: Storm's
/// error 0x26, 0.
pub(super) fn read_steps(cpu: &mut dyn Cpu, f: u32, to: u32, size: u32, read: u32, overlapped: u32, done: u32) -> u32 {
    if read != 0 {
        wr(read, 0);
    }
    import(cpu, ENTER, &[LOCK]);
    let (mut to, mut size) = (to, size);
    let (buffer, from, end) = (rd(f + 0x138), rd(f + 0x13C), rd(f + 0x140));
    if buffer != 0 && from < end && overlapped == 0 {
        let n = size.min(end - from);
        unsafe { mem::copy(to, buffer + from, n) };
        wr(f + 0x120, rd(f + 0x120).wrapping_add(n));
        wr(f + 0x13C, from + n);
        (to, size) = (to + n, size - n);
        if read != 0 {
            wr(read, n);
        }
    }
    if size != 0 {
        let a = rd(f + 0x114);
        let (mut into, mut want) = (to, size);
        if overlapped == 0 {
            let sector = rd(a + 0x124);
            let chunk = (sector - (rd(f + 0x120) & (sector - 1))).min(0x1000);
            if size < chunk {
                (into, want) = (buffer, chunk);
            }
        }
        let at = if overlapped != 0 { rd(overlapped + 8) } else { rd(f + 0x120) };
        let got = if rd(f + 0x110) == u32::MAX && rd(a + 0x110) == 0 {
            let n = read_sectors(cpu, f, into, at, want);
            end_check(f);
            if overlapped != 0 && rd(overlapped + 0x10) != 0 {
                import(cpu, SET_EVENT, &[rd(overlapped + 0x10)]);
            }
            n
        } else {
            ensure_requests(cpu);
            let waited = overlapped == 0;
            let event = if waited { call_import(cpu, CREATE_EVENT, &[0, 1, 0, 0]) } else { rd(overlapped + 0x10) };
            let each = rd(super::mpq::REQUEST_SIZE).max(1);
            let pieces = want.div_ceil(each);
            let (mut req, mut whole) = (0, 0u32);
            for k in 0..pieces {
                let (off, last) = (k * each, k + 1 == pieces);
                let n = each.min(want - off);
                let on_last = |v: u32| if last { v } else { 0 };
                req = queue_request(cpu, f, at.wrapping_add(off), into + off, into, n, waited, on_last(event), !(waited && last), last, on_last(done));
                if !last {
                    whole += n;
                }
            }
            import(cpu, LEAVE, &[LOCK]);
            if !waited {
                return 1;
            }
            call_import(cpu, WAIT, &[event, u32::MAX]);
            import(cpu, ENTER, &[LOCK]);
            import(cpu, CLOSE_HANDLE, &[event]);
            let n = whole.wrapping_add(rd(req + 0x3C));
            release_request(cpu, req);
            n
        };
        let given = size.min(got);
        if into != to {
            unsafe { mem::copy(to, into, given) };
            wr(f + 0x13C, given);
            wr(f + 0x140, got);
        }
        if overlapped == 0 {
            wr(f + 0x120, rd(f + 0x120).wrapping_add(given));
        }
        if read != 0 {
            wr(read, rd(read).wrapping_add(given));
        }
        if given != size {
            set_error(cpu, 0x26);
            import(cpu, LEAVE, &[LOCK]);
            return 0;
        }
    }
    wrong_check(cpu, f);
    import(cpu, LEAVE, &[LOCK]);
    1
}

/// An AUREQUEST put last in the queue (SFile_QueueRequests, 0x15019f50;
/// no Dda stream's): `n` bytes from `at` into `to`, of a read into
/// `base`; `waited`: due in a second at most; `freed`: by the thread;
/// `wake`: its event set.
#[allow(clippy::too_many_arguments)]
fn queue_request(cpu: &mut dyn Cpu, f: u32, at: u32, to: u32, base: u32, n: u32, waited: bool, event: u32, freed: bool, wake: bool, done: u32) -> u32 {
    import(cpu, ENTER, &[LOCK]);
    let req = alloc(cpu, 0x44, REQUEST_REC, u32::MAX - 1, 8);
    if req == 0 {
        // Storm writes through it.
        return super::fault_read(cpu, 8);
    }
    let prev = rd(REQUESTS_LAST);
    wr(req, prev);
    wr(req + 4, rd(prev + 4));
    wr(prev + 4, req);
    wr(REQUESTS_LAST, req);
    let place = if rd(f + 0x110) == u32::MAX { (at >> 1).wrapping_add(rd(rd(f + 0x118))) } else { at };
    let due = call_import(cpu, GET_TICK_COUNT, &[]).wrapping_add(0x7FFF_FFFF);
    for (k, v) in [(8, event), (0xC, f), (0x10, at), (0x14, place), (0x18, due), (0x1C, waited as u32), (0x20, to), (0x24, base), (0x28, 0), (0x2C, 0), (0x30, 0), (0x34, n), (0x38, freed as u32), (0x40, done)] {
        wr(req + k, v);
    }
    wr(f + 0x144, rd(f + 0x144).wrapping_add(1));
    import(cpu, LEAVE, &[LOCK]);
    if wake {
        import(cpu, SET_EVENT, &[rd(REQUESTS_EVENT)]);
    }
    req
}

/// The check against (attributes) ended when the whole file is seen in
/// order: its register inverted, state 4.
fn end_check(f: u32) {
    if rd(f + 0x14C) != 0 && rd(f + 0x150) == 2 && rd(f + 0x154) == rd(rd(f + 0x118) + 8) {
        wr(f + 0x148, !rd(f + 0x148));
        wr(f + 0x150, 4);
    }
}

/// Storm's fatal error for a check ended with a CRC not (attributes)'s.
fn wrong_check(cpu: &mut dyn Cpu, f: u32) {
    if rd(f + 0x14C) != 0 && rd(f + 0x150) == 4 && rd(f + 0x148) != rd(rd(f + 0x118) + 0x18) {
        cpu.call(FATAL, &[0x8510_0083, f + 8, (-4i32) as u32, 0, 0, 1]);
    }
}

/// The check given up (state 1) when `at` isn't where it has seen to.
fn check_at(f: u32, at: u32) {
    if rd(f + 0x14C) != 0 && rd(f + 0x150) != 1 && rd(f + 0x154) != at {
        wr(f + 0x150, 1);
    }
}

/// `n` bytes at `p` into the check.
fn check_add(f: u32, p: u32, n: u32) {
    if rd(f + 0x14C) != 0 && rd(f + 0x150) == 2 {
        let mut h = crc32fast::Hasher::new_with_initial(!rd(f + 0x148));
        if n != 0 {
            h.update(unsafe { mem::slice(p, n) });
        }
        wr(f + 0x148, !h.finalize());
        wr(f + 0x154, rd(f + 0x154).wrapping_add(n));
    }
}

/// SFile_ReadSectors (0x15018340): `n` bytes of an archive's file from
/// `at` into `to` (to its end at most): a head up to a sector's end out
/// of the archive's kept sector, whole sectors straight, a tail out of
/// the kept one; each into the check. How many.
fn read_sectors(cpu: &mut dyn Cpu, f: u32, to: u32, at: u32, n: u32) -> u32 {
    let size = rd(rd(f + 0x118) + 8);
    if size <= at {
        return 0;
    }
    let (mut to, mut at, mut n) = (to, at, n.min(size - at));
    if rd(f + 0x14C) != 0 && at == 0 {
        wr(f + 0x148, u32::MAX);
        wr(f + 0x154, 0);
        wr(f + 0x150, 2);
    }
    let a = rd(f + 0x114);
    let sector = rd(a + 0x124);
    let off = at & (sector - 1);
    let mut head = 0;
    if off != 0 {
        check_at(f, at);
        let kept = kept_sector(cpu, f, at - off);
        head = n.min(sector - off);
        unsafe { mem::copy(to, rd(a + 0x128) + off, head) };
        check_add(f, to, head);
        (to, n) = (to + head, n - head);
        if kept != sector || n == 0 {
            return head.min(kept.saturating_sub(off));
        }
        at += head;
    }
    let mut whole = 0;
    if n != 0 {
        check_at(f, at);
        let asked = n & !(sector - 1);
        whole = whole_sectors(cpu, f, at, to, asked);
        check_add(f, to, whole);
        (to, at, n) = (to + asked, at + asked, n - asked);
        if asked != whole || n == 0 {
            return whole + head;
        }
    }
    let mut tail = 0;
    if n != 0 {
        check_at(f, at);
        let kept = kept_sector(cpu, f, at);
        unsafe { mem::copy(to, rd(a + 0x128), n) };
        tail = n.min(kept);
        check_add(f, to, tail);
    }
    tail + whole + head
}

/// SFile_CachedSector (0x150182b0): the archive's kept sector (+0x11c the
/// file, +0x120 its place, +0x12c its size, +0x128 its bytes) made the
/// file's one at `at` when it isn't: its size.
fn kept_sector(cpu: &mut dyn Cpu, f: u32, at: u32) -> u32 {
    let a = rd(f + 0x114);
    if rd(a + 0x11C) != f || rd(a + 0x120) != at {
        let entry = rd(f + 0x118);
        let (sector, size) = (rd(a + 0x124), rd(entry + 8));
        // (A packed one's last asked for whole.)
        let want = if at + sector > size && rd(entry + 0xC) & 0xFF00 == 0 { size - at } else { sector };
        wr(a + 0x11C, f);
        wr(a + 0x120, at);
        let n = whole_sectors(cpu, f, at, rd(a + 0x128), want);
        wr(a + 0x12C, n);
    }
    rd(a + 0x12C)
}

/// SFile_ReadWholeSectors (0x15017dc0): the sectors from `at` (a
/// sector's start) of `n` bytes read from the archive's file, decrypted
/// and unpacked into `to`: how many bytes. A packed file's table of
/// sectors read the first time (+0x130; one short or out of order: 0, as
/// a file in one unit, which has none, mostly ends). Sectors read short:
/// the whole ones among them. Of the block's flags only the methods'
/// (0xff00), encrypted and adjusted key's are looked at.
fn whole_sectors(cpu: &mut dyn Cpu, f: u32, at: u32, to: u32, n: u32) -> u32 {
    let a = rd(f + 0x114);
    let (sector, handle) = (rd(a + 0x124), rd(a + 0x10C));
    if at & (sector - 1) != 0 {
        set_error(cpu, 0x57);
        return 0;
    }
    if n == 0 {
        return 0;
    }
    let entry = rd(f + 0x118);
    let (pos, size, flags) = (rd(entry), rd(entry + 8), rd(entry + 0xC));
    let (packed, encrypted) = (flags & 0xFF00, flags & 0x1_0000 != 0);
    let (count, table, key) = (rd(f + 0x128), rd(f + 0x12C), rd(f + 0x11C));
    let start = |i: u32| rd(table + 4 * i);
    if packed != 0 && rd(f + 0x130) == 0 {
        let (ok, got) = read_disk_at(cpu, handle, pos, table, 4 * count + 4, a + 8, a + 0x144, false);
        if !ok {
            return 0;
        }
        if encrypted {
            decrypt(table, got, key.wrapping_sub(1));
        }
        if (0..count).any(|i| start(i) > start(i + 1)) {
            return 0;
        }
        wr(f + 0x130, 1);
    }
    let first = at / sector;
    let (place, stored) = if packed != 0 { (start(first), start((at + n) / sector).wrapping_sub(start(first))) } else { (at, n) };
    let raw = if packed != 0 { alloc(cpu, stored.wrapping_add(4), SFILE_CPP, 0x382, 0) } else { to };
    let (_, got) = read_disk_at(cpu, handle, pos.wrapping_add(place), raw, stored, a + 8, a + 0x144, false);
    let made = if got >= stored {
        n
    } else if packed != 0 {
        sector * (first + 1..=count).take_while(|&i| got >= start(i).wrapping_sub(place)).count() as u32
    } else {
        got
    };
    let sectors = first..count.min(first + made.div_ceil(sector));
    if encrypted {
        let mut off = 0;
        for i in sectors.clone() {
            let len = if packed != 0 {
                start(i + 1).wrapping_sub(start(i))
            } else {
                let tail = if i == count - 1 { size & (sector - 1) } else { 0 };
                (made - off).min(sector).min(if tail != 0 { tail } else { u32::MAX })
            };
            decrypt(raw + off, len & !3, key.wrapping_add(i));
            off += len;
        }
    }
    if packed != 0 {
        let (mut from, mut into) = (raw, to);
        for i in sectors {
            let len = start(i + 1).wrapping_sub(start(i));
            let room = if i != count - 1 || size != 0 && size & (sector - 1) == 0 { sector } else { size & (sector - 1) };
            if room <= len {
                if raw != to {
                    unsafe { mem::copy(into, from, room) };
                }
            } else if packed == 0x100 {
                explode(cpu, into, from, len, to + n - into);
            } else if packed == 0x200 {
                // ADPCM's lose: the check given up.
                if rd(f + 0x14C) != 0 && rd(f + 0x150) != 1 && unsafe { mem::slice(from, 1)[0] } & 0xC0 != 0 {
                    wr(f + 0x150, 1);
                }
                let cell = crate::win::heap::alloc(4);
                wr(cell, room);
                let ok = cpu.call(DECOMPRESS, &[into, cell, from, len]);
                crate::win::heap::free(cell);
                if ok == 0 {
                    cpu.call(FATAL, &[0x8510_0083, a + 8, (-4i32) as u32, 0, 0, 1]);
                }
            }
            (from, into) = (from + len, into + room);
        }
    }
    if raw != to {
        free(cpu, raw, SFILE_CPP, 0x3EF);
    }
    made
}

/// SCompDecompress(out, size*, in, in size) (ours, by its address;
/// Storm's sectors go to what's under it, 0x1500dd30, with a name that no
/// method looks at).
const DECOMPRESS: u32 = 0x1500_E090;

/// An imploded sector (0x15017d30: the DCL's explode straight, what it
/// returns not looked at) by SCompDecompress's method 8, the same code of
/// Storm's: what it gives, up to `room` (what's left of the read; Storm's
/// has no bound: bad data that unpacks to more runs over what follows).
fn explode(cpu: &mut dyn Cpu, to: u32, from: u32, len: u32, room: u32) {
    // (As much input as room would be a copy, more an error.)
    let whole = room.max(len + 2);
    let page = crate::win::heap::alloc(8 + len + whole);
    let (input, out) = (page + 4, page + 8 + len);
    wr(page, whole);
    unsafe {
        mem::write(input, &[8]);
        mem::copy(input + 1, from, len);
    }
    if cpu.call(DECOMPRESS, &[out, page, input, len + 1]) != 0 {
        unsafe { mem::copy(to, out, rd(page).min(room)) };
    }
    crate::win::heap::free(page);
}

/// The requests' thread ended (as SFileDestroy ends it) and begun again,
/// Storm's code in it (`storms`) or ours.
fn thread_of(cpu: &mut dyn Cpu, storms: bool) {
    if rd(REQUESTS) != 0 {
        wr(REQUESTS_STOP, 1);
        import(cpu, SET_EVENT, &[rd(REQUESTS_EVENT)]);
        call_import(cpu, WAIT, &[rd(REQUESTS), 10_000]);
        for h in [REQUESTS_EVENT, REQUESTS] {
            import(cpu, CLOSE_HANDLE, &[rd(h)]);
            wr(h, 0);
        }
        wr(REQUESTS_STOP, 0);
    }
    STORMS_THREAD.store(storms, std::sync::atomic::Ordering::SeqCst);
    ensure_requests(cpu);
}

/// One read of [`check_steps`].
#[derive(Clone, Copy, Debug)]
struct TestRead {
    /// SFileSetFilePointer's place first.
    seek: Option<u32>,
    /// Overlapped from here; with an event.
    over: Option<(u32, bool)>,
    size: u32,
    read: bool,
    /// 0 none, 1 a completion, 2 one with no function.
    done: u32,
}

/// Who reads in [`check_steps`]: Storm, our steps alone, all of ours.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Reader {
    Storm,
    Steps,
    Ours,
}

/// A file of an MPQ put together of its sectors as they're stored (each
/// smaller than what it unpacks to, or that itself), encrypted or not by
/// `flags`' word; `crcs`: one place more in its table (sectors' CRCs).
fn raw_file(name: &str, bytes: &[u8], stored: &[Vec<u8>], flags: u32, crcs: bool) -> storm_rs::archive::carry::RawFile {
    use storm_rs::*;
    let words = stored.len() + 1 + crcs as usize;
    let mut data = vec![0u8; words * 4];
    for (i, s) in stored.iter().enumerate() {
        let at = data.len() as u32;
        data[i * 4..i * 4 + 4].copy_from_slice(&at.to_le_bytes());
        data.extend_from_slice(s);
    }
    let end = data.len() as u32;
    data[stored.len() * 4..stored.len() * 4 + 4].copy_from_slice(&end.to_le_bytes());
    if crcs {
        for s in stored {
            data.extend_from_slice(&adler2(s).to_le_bytes());
        }
        let end = data.len() as u32;
        data[words * 4 - 4..words * 4].copy_from_slice(&end.to_le_bytes());
    }
    let hash = MpqHash { hash_check_a: hash_string(name, MPQ_HASH_NAME_A), hash_check_b: hash_string(name, MPQ_HASH_NAME_B), locale: 0, platform: 0, flags: 0, block_index: 0 };
    archive::carry::RawFile {
        entries: vec![(hash, vec![hash_string(name, MPQ_HASH_TABLE_INDEX) % 32])],
        table: 32,
        data,
        file_size: bytes.len() as u32,
        flags,
        keyed: None,
        crc32: crc32fast::hash(bytes),
        file_time: 0,
        md5: [0; 16],
    }
}

/// Adler-32 (an MPQ's sectors' CRC).
fn adler2(s: &[u8]) -> u32 {
    let (a, b) = s.iter().fold((1u32, 0u32), |(a, b), &x| ((a + x as u32) % 65521, (b + a + x as u32) % 65521));
    b << 16 | a
}

/// SFileReadFileEx whole, Storm's (`original`, its thread running Storm's
/// code) against our steps alone and all of ours (our thread): files of
/// every kind (stored, packed, imploded, encrypted, with sectors' CRCs, in
/// one unit; one of three requests) in an archive made here, read at once
/// and by requests, their block's entry as it is and spoilt (its CRC;
/// flags of one unit, of CRCs and a patch, both methods, imploded for
/// packed; its place 7 bytes on, at the archive's end; its size twice),
/// one with sectors of bad data and of an unknown method, one the archive
/// is cut in at a sector's end,
/// and one on disk: reads in a row on a handle (from its place, moved
/// before, past the end; overlapped, with an event and without; a
/// completion). The same: what's returned, `*read`, the buffer and what's
/// after it, Storm's error and the system's, the handle's words and its
/// buffer, the archive's kept sector and references, the OVERLAPPED, the
/// event, the completion's calls (buffer, size, argument, on the
/// requests' thread), SErrDisplayError's, the queue empty after. Then
/// several queued at once, the lock held: the order they're done in.
pub(super) fn check_steps(cpu: &mut dyn Cpu, original: u32) -> Result<usize, String> {
    use storm_rs::*;
    let dir = std::env::temp_dir().join(format!("wc3run-steps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("steps.mpq");
    let bytes = |n: u32| -> Vec<u8> { (0..n).map(|i| if i / 3000 % 2 == 0 { (i % 13) as u8 } else { (i.wrapping_mul(2_654_435_761) >> 9) as u8 }).collect() };
    let big = bytes(20_000);
    let (e, p) = (MPQ_FILE_EXISTS, MPQ_FILE_EXISTS | MPQ_FILE_COMPRESS);
    let files: Vec<(&str, Vec<u8>, u32)> = vec![
        ("stored", bytes(9_000), e),
        ("sealed", bytes(9_001), e | MPQ_FILE_ENCRYPTED),
        ("packed", big.clone(), p),
        ("secret", big.clone(), p | MPQ_FILE_ENCRYPTED | MPQ_FILE_KEY_V2),
        ("exact", bytes(8192), p),
        ("large", bytes(0x4_1234), p | MPQ_FILE_ENCRYPTED),
        ("largest", bytes(0x5_0000), e),
        ("one", big[..5000].to_vec(), p | MPQ_FILE_SINGLE_UNIT),
        ("oneless", big[..3000].to_vec(), p | MPQ_FILE_SINGLE_UNIT),
        ("oneraw", bytes(6000), e | MPQ_FILE_SINGLE_UNIT),
    ];
    let mut names: Vec<(&str, u32)> = files.iter().map(|(n, d, _)| (*n, d.len() as u32)).collect();
    let mut b = archive::MpqArchiveBuilder::new(&path).options(archive::create::MpqCreateOptions::v1().create_attributes(true));
    for (name, data, flags) in &files {
        b = b.add_file_with_flags(*name, data.clone(), *flags);
    }
    // Sectors with CRCs, and imploded ones (Storm's own packing, its
    // method's byte off).
    let zlib: Vec<Vec<u8>> = big.chunks(0x1000).map(|c| compression::compress(c, MPQ_COMPRESSION_ZLIB).ok().filter(|d| d.len() < c.len()).unwrap_or(c.to_vec())).collect();
    b = b.add_raw(raw_file("crcs", &big, &zlib, p | MPQ_FILE_SECTOR_CRC, true));
    let storm = crate::loader::find("storm.dll").ok_or("no Storm")?;
    let compress = crate::loader::export(storm, "#551").ok_or("Storm has no #551")?;
    let page = crate::win::heap::alloc(0x3000);
    let imploded: Vec<Vec<u8>> = big
        .chunks(0x1000)
        .map(|c| {
            unsafe { mem::write(page, c) };
            wr(page + 0x2FF0, c.len() as u32);
            let ok = cpu.call(compress, &[page + 0x1000, page + 0x2FF0, page, c.len() as u32, 8, 0, 0]);
            let n = rd(page + 0x2FF0);
            if ok != 0 && n < c.len() as u32 { unsafe { mem::slice(page + 0x1001, n - 1) }.to_vec() } else { c.to_vec() }
        })
        .collect();
    crate::win::heap::free(page);
    if imploded.iter().all(|s| s.len() == 0x1000) {
        return Err("no sector imploded".into());
    }
    b = b.add_raw(raw_file("imploded", &big, &imploded, e | MPQ_FILE_IMPLODE, false));
    // Sectors spoilt: a method 1.26a's doesn't know, zlib's bytes changed.
    let mut bad = zlib.clone();
    for (i, s) in bad.iter_mut().enumerate().filter(|(_, s)| s.len() < 0x1000) {
        let at = if i == 0 { s.len() / 2 } else { 0 };
        s[at] = if i == 0 { !s[at] } else { 0x10 };
    }
    b = b.add_raw(raw_file("bad", &big, &bad, p, false));
    b.build().map_err(|e| e.to_string())?;
    names.extend([("crcs", big.len() as u32), ("imploded", big.len() as u32), ("bad", big.len() as u32)]);
    std::fs::write(dir.join("ondisk.bin"), bytes(0x4_1000)).map_err(|e| e.to_string())?;

    let packed = std::fs::read(&path).map_err(|e| e.to_string())?;
    let slot = crate::win::heap::alloc(4);
    let name = crate::win::new_cstr(&crate::win::fs::guest(&path));
    let r = open_archive(cpu, name, 0, 0, slot);
    crate::win::heap::free(name);
    let arch = rd(slot);
    if r == 0 {
        return Err("the archive not opened".into());
    }
    let disk_name = crate::win::new_cstr(&crate::win::fs::guest(&dir.join("ondisk.bin")));
    let calls: Arc<std::sync::Mutex<Vec<(u32, u32, u32, u32)>>> = Default::default();
    let noted = calls.clone();
    let done = cpu
        .thunk(
            12,
            Arc::new(move |c: &mut Call| {
                let id = call_import(c.cpu, GET_THREAD_ID, &[]);
                noted.lock().unwrap().push((c.arg(0), c.arg(1), c.arg(2), id));
                0
            }),
        )
        .map_err(|e| e.to_string())?;
    let rate = rd(REQUESTS_RATE);
    let mut fl = Floats(0x5EED_0291_0000_0001);
    let result = (|| -> Result<usize, String> {
        let mut n = 0;
        let mut fatal = 0;
        // What a run saw: how it went, and the words the two ways of ours
        // may leave otherwise than Storm (its place in the file, the table).
        type Seen = (Vec<u32>, Vec<Vec<u8>>, Vec<u32>);
        let run = |cpu: &mut dyn Cpu, who: Reader, name: u32, only: u32, reads: &[TestRead], requests: bool| -> Result<Vec<Seen>, String> {
            for (k, v) in [(0x110, requests as u32), (0x11C, 0), (0x120, 0), (0x12C, 0), (0x144, 0)] {
                wr(arch + k, v);
            }
            unsafe { mem::write(rd(arch + 0x128), &vec![0xEE; rd(arch + 0x124) as usize]) };
            wr(slot, 0);
            if open_file_ex(cpu, only, name, if only == 0 { 1 } else { 0 }, slot) == 0 {
                return Err("a file not opened".into());
            }
            let f = rd(slot);
            if rd(f + 0x138) != 0 {
                unsafe { mem::write(rd(f + 0x138), &[0xEE; 0x1000]) };
            }
            let mut all = Vec::new();
            for t in reads {
                if let Some(at) = t.seek {
                    set_pointer(cpu, f, at, 0, 0);
                }
                let cells = crate::win::heap::alloc(0x40);
                let (read, over, cb) = (cells, cells + 8, cells + 0x20);
                let to = crate::win::heap::alloc(t.size + 16);
                unsafe {
                    mem::write(cells, &[0u8; 0x40]);
                    mem::write(to, &vec![0xCC; t.size as usize + 16]);
                }
                wr(read, 0x55);
                wr(cb, if t.done == 1 { done } else { 0 });
                let mut event = 0;
                if let Some((at, with)) = t.over {
                    wr(over + 8, at);
                    // (The high half of its place: not looked at.)
                    wr(over + 12, at & 1);
                    if with {
                        event = crate::win::sync::add(crate::win::sync::Obj::Event { manual: true, set: false });
                    }
                    wr(over + 16, event);
                }
                calls.lock().unwrap().clear();
                set_error(cpu, 0xC0DE);
                let args = [f, to, t.size, if t.read { read } else { 0 }, if t.over.is_some() { over } else { 0 }, 0x77, if t.done != 0 { cb } else { 0 }];
                let (r, shown) = super::serr::quietly(|| {
                    let r = match who {
                        Reader::Storm => cpu.call(original, &args),
                        Reader::Ours => super::mpq::read_ex(cpu, &args) as u32,
                        Reader::Steps => match read_plain(cpu, f, args[1], args[2], args[3], args[4]) {
                            Some(r) => r,
                            None => read_steps(cpu, f, args[1], args[2], args[3], args[4], args[6]),
                        },
                    };
                    let error = call_import(cpu, GET_LAST_ERROR, &[]);
                    if event != 0 {
                        call_import(cpu, WAIT, &[event, 30_000]);
                    }
                    let till = std::time::Instant::now() + std::time::Duration::from_secs(30);
                    while (rd(REQUESTS_QUEUE) as i32) > 0 || rd(REQUESTS_NOW) != 0 {
                        if std::time::Instant::now() > till {
                            break;
                        }
                        std::thread::yield_now();
                    }
                    (r, error)
                });
                let set = event == 0 || crate::win::sync::wait(&[event], false, 0) == 0;
                let mut v = vec![r.0, r.1, shown, set as u32, (rd(REQUESTS_QUEUE) as i32 > 0) as u32, rd(read), rd(ERROR)];
                v.extend([0x120, 0x128, 0x13C, 0x140, 0x144, 0x148, 0x14C, 0x150, 0x154].map(|k| rd(f + k)));
                for &(base, len, arg, id) in calls.lock().unwrap().iter() {
                    v.extend([base.wrapping_sub(to), len, arg.wrapping_sub(cells), (id == rd(REQUESTS_ID)) as u32]);
                }
                let mut b = vec![unsafe { mem::slice(to, t.size + 16) }.to_vec(), unsafe { mem::slice(over, 16) }.to_vec()];
                let mut own = Vec::new();
                if only != 0 {
                    b.push(unsafe { mem::slice(rd(f + 0x138), 0x1000) }.to_vec());
                    v.extend([(rd(arch + 0x11C) == f) as u32, rd(arch + 0x120), rd(arch + 0x12C), rd(arch + 0x148)]);
                    // (Past the file's end in the kept sector: what was there.)
                    let kept = unsafe { mem::slice(rd(arch + 0x128), rd(arch + 0x124)) };
                    let valid = rd(arch + 0x12C).min(rd(rd(f + 0x118) + 8).saturating_sub(rd(arch + 0x120)));
                    b.push(kept[..valid as usize].to_vec());
                    own.extend([rd(arch + 0x144), rd(f + 0x130), crc32fast::hash(kept)]);
                    if rd(f + 0x130) != 0 {
                        own.extend((0..=rd(f + 0x128)).map(|i| rd(rd(f + 0x12C) + 4 * i)));
                    }
                }
                all.push((v, b, own));
                if event != 0 {
                    crate::win::sync::close(event);
                }
                crate::win::heap::free(to);
                crate::win::heap::free(cells);
            }
            close_file(cpu, f);
            Ok(all)
        };
        let spoils = 9;
        for (which, &(fname, len)) in names.iter().chain([&("on disk", 0x4_1000), &("crcs", big.len() as u32)]).enumerate() {
            let on_disk = which == names.len();
            let cut = which > names.len();
            let gname = if on_disk { disk_name } else { crate::win::new_cstr(fname) };
            let entry = if on_disk {
                0
            } else {
                match find(cpu, fname.as_bytes(), arch, 0) {
                    Ok(Found::Archive(_, e)) => e,
                    _ => return Err(format!("{fname} not found")),
                }
            };
            if cut {
                // The archive cut where the file's third sector would start.
                let at = rd(entry) as usize;
                let third = u32::from_le_bytes(packed[at + 8..at + 12].try_into().unwrap());
                std::fs::OpenOptions::new().write(true).open(&path).and_then(|f| f.set_len((at as u32 + third) as u64)).map_err(|e| e.to_string())?;
                super::mpq::forget(arch);
            }
            for spoil in 0..if on_disk || cut { 1 } else { spoils } {
                let was: Vec<u32> = if on_disk { Vec::new() } else { (0..11).map(|i| rd(entry + 4 * i)).collect() };
                let set = |k: u32, v: u32| wr(entry + k, v);
                match spoil {
                    1 => set(0x18, !was[6]),
                    2 => set(0xC, was[3] ^ 0x100_0000),
                    3 => set(0xC, was[3] | 0x410_0000),
                    4 => set(0xC, was[3] | 0x300),
                    5 => set(0xC, was[3] & !0xFF00 | 0x100),
                    6 => set(0, was[0] + 7),
                    7 => set(0, rd(arch + 0x134) - 0x800),
                    8 => set(8, was[2] * 2),
                    _ => {}
                }
                // A table that isn't one, by chance in order with a sector
                // of more than memory has: Storm's SMemAlloc ends the game
                // (ours calls the same).
                if !on_disk && rd(entry + 0xC) & 0xFF00 != 0 {
                    let at = rd(entry) as usize;
                    let len = 4 * rd(entry + 8).div_ceil(0x1000) + 4;
                    let got = packed.get(at..(at + len as usize).min(packed.len())).unwrap_or_default();
                    let table = crate::win::heap::alloc(len);
                    unsafe { mem::write(table, got) };
                    if rd(entry + 0xC) & 0x1_0000 != 0 {
                        decrypt(table, got.len() as u32, key(fname.as_bytes(), arch, entry).wrapping_sub(1));
                    }
                    let t: Vec<u32> = (0..got.len() as u32 / 4).map(|i| rd(table + 4 * i)).collect();
                    crate::win::heap::free(table);
                    if t.windows(2).all(|w| w[0] <= w[1]) && t.last().is_some_and(|l| l - t[0] > 0x100_0000) {
                        log::info!("{fname}, spoilt {spoil}: not read (sectors of {:#x} bytes)", t[t.len() - 1] - t[0]);
                        for (i, v) in was.iter().enumerate() {
                            wr(entry + 4 * i as u32, *v);
                        }
                        continue;
                    }
                }
                for mode in 0..3 {
                    // At once, by requests, by requests with a rate (some 2 ms each).
                    let requests = mode != 0;
                    wr(REQUESTS_RATE, if mode == 2 { 0x400_0000 } else { 0 });
                    let rows: Vec<Vec<TestRead>> = (0..if len > 0x2_0000 { 6 } else { 5 })
                        .map(|_| {
                            (0..5)
                                .map(|_| {
                                    let size = match fl.bits() % 8 {
                                        0 => 1 + fl.bits() % 16,
                                        1 => len,
                                        2 => 0x1000,
                                        3 => len + 1 + fl.bits() % 0x2000,
                                        4 => 0x2_0000 + fl.bits() % 0x2_1000,
                                        _ => 1 + fl.bits() % 0x2800,
                                    };
                                    let mut place = || match fl.bits() % 4 {
                                        0 => 0,
                                        1 => (fl.bits() % (len / 0x1000 + 1)) * 0x1000,
                                        2 => len - 1 - fl.bits() % 0x20,
                                        _ => fl.bits() % (len + 0x100),
                                    };
                                    let (a, b) = (place(), place());
                                    let over = on_disk || fl.bits() % 3 == 0;
                                    TestRead { seek: (fl.bits() % 3 == 0 && !on_disk).then_some(a), over: over.then_some((b, fl.bits() % 2 == 0)), size, read: fl.bits() % 5 != 0, done: [0, 0, 1, 1, 2][fl.bits() as usize % 5] }
                                })
                                .collect()
                        })
                        .collect();
                    let only = if on_disk { 0 } else { arch };
                    let mut seen: Vec<Vec<Vec<Seen>>> = Vec::new();
                    for who in [Reader::Storm, Reader::Steps, Reader::Ours] {
                        thread_of(cpu, who == Reader::Storm);
                        log::debug!("{fname}, spoilt {spoil}, mode {mode}: {who:?}");
                        let got: Result<Vec<_>, _> = rows.iter().map(|row| run(cpu, who, gname, only, row, requests)).collect();
                        seen.push(got.map_err(|e| format!("{fname}: {e}"))?);
                    }
                    for (who, ours) in [(Reader::Steps, &seen[1]), (Reader::Ours, &seen[2])] {
                        for (row, (t, o)) in seen[0].iter().zip(ours).enumerate() {
                            for (i, (t, o)) in t.iter().zip(o).enumerate() {
                                if t.0 != o.0 || t.1 != o.1 || who == Reader::Steps && t.2 != o.2 {
                                    let at: Vec<_> = t.1.iter().zip(&o.1).map(|(x, y)| x.iter().zip(y).position(|(x, y)| x != y)).collect();
                                    return Err(format!(
                                        "{fname}, spoilt {spoil}, mode {mode}, row {row} read {i} of {:x?} ({who:?}): Storm's {:x?}, ours {:x?}; the buffer, OVERLAPPED, handle's buffer and kept sector differ at {at:x?}; the rest {:x?} / {:x?}",
                                        &rows[row][..=i],
                                        t.0,
                                        o.0,
                                        &t.2[..t.2.len().min(8)],
                                        &o.2[..o.2.len().min(8)]
                                    ));
                                }
                                fatal += (t.0[2] != 0) as usize;
                                n += 1;
                            }
                        }
                    }
                }
                for (i, v) in was.iter().enumerate() {
                    wr(entry + 4 * i as u32, *v);
                }
            }
            if !on_disk {
                crate::win::heap::free(gname);
            }
        }
        wr(REQUESTS_RATE, 0);
        // The order several queued are done in: by place, and not.
        wr(arch + 0x110, 1);
        let by_place = rd(REQUESTS_BY_PLACE);
        let mut handles = Vec::new();
        for (fname, only) in [("largest", arch), ("large", arch), ("packed", arch), ("", 0)] {
            let g = if only == 0 { disk_name } else { crate::win::new_cstr(fname) };
            wr(slot, 0);
            if open_file_ex(cpu, only, g, if only == 0 { 1 } else { 0 }, slot) == 0 {
                return Err(format!("{fname} not opened"));
            }
            handles.push(rd(slot));
            if only != 0 {
                crate::win::heap::free(g);
            }
        }
        let mut orders = 0;
        for t in 0..60 {
            wr(REQUESTS_BY_PLACE, (t % 4 != 0) as u32);
            let reads: Vec<(usize, u32, u32)> = (0..7).map(|_| (fl.bits() as usize % 4, fl.bits() % 0x4000, 1 + if fl.bits() % 3 == 0 { 0x2_0000 } else { fl.bits() % 0x1000 })).collect();
            let mut got = Vec::new();
            for storms in [true, false] {
                thread_of(cpu, storms);
                calls.lock().unwrap().clear();
                let mem_at = crate::win::heap::alloc(7 * 0x30);
                let mut buffers = Vec::new();
                import(cpu, ENTER, &[LOCK]);
                for (i, &(h, at, size)) in reads.iter().enumerate() {
                    let over = mem_at + 0x30 * i as u32;
                    unsafe { mem::write(over, &[0u8; 0x30]) };
                    wr(over + 8, at);
                    wr(over + 0x20, done);
                    let to = crate::win::heap::alloc(size);
                    buffers.push(to);
                    let args = [handles[h], to, size, 0, over, 0, over + 0x20];
                    if storms {
                        cpu.call(original, &args);
                    } else {
                        super::mpq::read_ex(cpu, &args);
                    }
                }
                import(cpu, LEAVE, &[LOCK]);
                let till = std::time::Instant::now() + std::time::Duration::from_secs(30);
                while calls.lock().unwrap().len() < reads.len() && std::time::Instant::now() < till || rd(REQUESTS_NOW) != 0 {
                    std::thread::yield_now();
                }
                got.push(calls.lock().unwrap().iter().map(|c| ((c.2 - mem_at) / 0x30, c.1)).collect::<Vec<_>>());
                for b in buffers.into_iter().chain([mem_at]) {
                    crate::win::heap::free(b);
                }
            }
            if got[0] != got[1] || got[0].len() != reads.len() {
                return Err(format!("the order of {reads:x?}: Storm's {:x?}, ours {:x?}", got[0], got[1]));
            }
            orders += got[0].iter().enumerate().any(|(i, c)| c.0 != i as u32) as usize;
            n += 1;
        }
        wr(REQUESTS_BY_PLACE, by_place);
        for f in handles {
            close_file(cpu, f);
        }
        log::info!("SFileReadFileEx by Storm's steps: {n} reads the same ({fatal} with a fatal error, {orders} of 60 queues not done in their order)");
        Ok(n)
    })();
    wr(REQUESTS_RATE, rate);
    thread_of(cpu, false);
    wr(arch + 0x110, 0);
    cpu.call(CLOSE_ARCHIVE_AT, &[arch]);
    super::mpq::forget(arch);
    crate::win::heap::free(slot);
    crate::win::heap::free(disk_name);
    std::fs::remove_dir_all(&dir).ok();
    result
}

/// GetCurrentThreadId.
const GET_THREAD_ID: u32 = 0x1504_1144;
