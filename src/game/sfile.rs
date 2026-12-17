//! Storm.dll's closing of an archive (1.26a: SFileCloseArchive #252, and
//! under it SFileCloseFile #253's work for an archive in another's file)
//! in Rust: Storm's steps as its code takes them; what they call of the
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
