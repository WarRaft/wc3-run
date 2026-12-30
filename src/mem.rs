//! The guest's memory: its low 4 GB, addressed by `u32`.
//!
//! Every backend keeps the guest's memory at the same host addresses as the
//! guest sees (guest address `a` is host address `a`), so a host pointer to
//! guest memory is `a as *mut T` whatever runs the guest's code.
//!
//! The guest's range is reserved at once ([`reserve`], before anything of
//! the host's can land in it) and handed out from here, as `VirtualAlloc`
//! does: pages, regions 64 KB aligned when the place is ours to choose.

use std::collections::BTreeMap;
use std::io;
use std::sync::Mutex;

/// The guest's range (below: the system's malloc metadata; the first
/// 64 KB stay unmapped as on Windows).
pub const LOW: u32 = 0x0010_0000;
pub const HIGH: u32 = 0xFFF0_0000;
const PAGE: u32 = 0x1000;
const GRANULE: u32 = 0x1_0000;

/// Regions handed out: start → end (the system's too, never handed out).
static USED: Mutex<Option<BTreeMap<u32, u32>>> = Mutex::new(None);

/// Guard pages in regions handed out (a stack's lowest): not readable.
static GUARDS: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

/// Makes `at..at + len` of a region handed out a guard (no access).
pub fn guard(at: u32, len: u32) {
    GUARDS.lock().unwrap().push((at, at + len));
    crate::cpu::emu::mapped(at, len, false);
    crate::os::guard(at as usize, len as usize);
}

/// The regions in the guest's range the system had taken (not ours).
static SYSTEM: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

/// Reserves the guest's range (once; later calls do nothing). What's
/// already taken in it (by the system, a test harness ...) is left alone
/// and never handed out: the range is then reserved 64 KB at a time.
pub fn reserve() -> io::Result<()> {
    let mut used = USED.lock().unwrap();
    if used.is_some() {
        return Ok(());
    }
    let mut taken = BTreeMap::new();
    if !crate::os::reserve(LOW as usize, (HIGH - LOW) as usize) {
        let mut at = LOW;
        while at < HIGH {
            if !crate::os::reserve(at as usize, GRANULE as usize) {
                // Taken: joined to the region before it if they touch.
                match taken.iter_mut().next_back() {
                    Some((_, e)) if *e == at => *e = at + GRANULE,
                    _ => {
                        taken.insert(at, at + GRANULE);
                    }
                }
            }
            at += GRANULE;
        }
        log::debug!("the guest's range: {} regions already taken", taken.len());
    }
    *SYSTEM.lock().unwrap() = taken.iter().map(|(&s, &e)| (s, e)).collect();
    *used = Some(taken);
    Ok(())
}

fn round_up(x: u32, to: u32) -> u32 {
    x.div_ceil(to) * to
}

fn free(used: &BTreeMap<u32, u32>, at: u32, len: u32) -> bool {
    at >= LOW
        && at.checked_add(len).is_some_and(|end| end <= HIGH)
        && used.range(..at + len).next_back().is_none_or(|(_, &e)| e <= at)
}

/// Maps a free region (the lock held: finding a place and taking it is
/// one step, or two threads could pick the same place).
fn take(used: &mut BTreeMap<u32, u32>, at: u32, len: u32, exec: bool) -> io::Result<()> {
    crate::os::commit(at as usize, len as usize, exec)?;
    crate::cpu::emu::written(at, len);
    crate::cpu::emu::mapped(at, len, true);
    used.insert(at, at + len);
    Ok(())
}

/// Maps `len` bytes (zeroed) for the guest at `at` exactly; an error if
/// any of it is taken.
pub fn map_at(at: u32, len: u32, exec: bool) -> io::Result<()> {
    reserve()?;
    let mut used = USED.lock().unwrap();
    let used = used.as_mut().unwrap();
    let (at, len) = (at / PAGE * PAGE, round_up(len + at % PAGE, PAGE));
    if !free(used, at, len) {
        return Err(io::Error::other(format!("{at:#x}..{:#x} is taken", at as u64 + len as u64)));
    }
    take(used, at, len, exec)
}

/// Maps `len` bytes (zeroed) for the guest at `at` if it's free, else
/// wherever there's room (`at` 0: anywhere); where.
pub fn map(at: u32, len: u32, exec: bool) -> io::Result<u32> {
    reserve()?;
    let len = round_up(len, PAGE);
    let mut used = USED.lock().unwrap();
    let used = used.as_mut().unwrap();
    let at = if at != 0 && free(used, at, len) {
        at
    } else {
        let mut a = LOW;
        for (&s, &e) in used.iter() {
            if a + len <= s {
                break;
            }
            a = a.max(round_up(e, GRANULE));
        }
        if !free(used, a, len) {
            return Err(io::Error::other(format!("no room for {len:#x} bytes")));
        }
        a
    };
    take(used, at, len, exec)?;
    Ok(at)
}

/// How much is handed out (bytes): what a check left behind is seen by it.
pub fn handed_out() -> u64 {
    USED.lock().unwrap().as_ref().map_or(0, |u| u.iter().map(|(&s, &e)| (e - s) as u64).sum())
}

/// Gives back a region from [`map`] or [`map_at`] (the reservation kept).
pub fn unmap(at: u32) {
    let mut used = USED.lock().unwrap();
    if let Some(end) = used.as_mut().and_then(|u| u.remove(&at)) {
        GUARDS.lock().unwrap().retain(|&(s, _)| !(at..end).contains(&s));
        crate::cpu::emu::written(at, end - at);
        crate::cpu::emu::mapped(at, end - at, false);
        crate::os::decommit(at as usize, (end - at) as usize);
    }
}

/// Whether `at..at + len` can be read: in regions handed out (ours: the
/// system's in the range aren't), each system alike (debugging). A
/// stack's guard page counts as readable.
pub fn readable(at: u32, len: u32) -> bool {
    let Some(end) = at.checked_add(len.max(1)) else { return false };
    if SYSTEM.lock().unwrap().iter().any(|&(s, e)| at < e && s < end) || GUARDS.lock().unwrap().iter().any(|&(s, e)| at < e && s < end) {
        return false;
    }
    let used = USED.lock().unwrap();
    let Some(used) = used.as_ref() else { return false };
    // Regions may touch: walk them from the one `at` is in.
    let mut from = at;
    while from < end {
        match used.range(..=from).next_back() {
            Some((_, &e)) if e > from => from = e,
            _ => return false,
        }
    }
    true
}

/// What a page is part of (`VirtualQuery`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Free,
    /// Handed out.
    Ours,
    /// The host's own, or below the range: never handed out.
    System,
}

pub struct Region {
    pub start: u32,
    pub end: u32,
    pub kind: Kind,
}

/// The region a page below [`HIGH`] is in: one handed out, or the free
/// place between two.
pub fn region(at: u32) -> Region {
    if at < LOW {
        return Region { start: 0, end: LOW, kind: Kind::System };
    }
    let used = USED.lock().unwrap();
    let Some(used) = used.as_ref() else { return Region { start: LOW, end: HIGH, kind: Kind::Free } };
    let before = used.range(..=at).next_back().map(|(&s, &e)| (s, e));
    if let Some((start, end)) = before
        && end > at
    {
        let system = SYSTEM.lock().unwrap().iter().any(|&(s, e)| (s..e).contains(&at));
        return Region { start, end, kind: if system { Kind::System } else { Kind::Ours } };
    }
    let end = used.range(at..).next().map_or(HIGH, |(&s, _)| s);
    Region { start: before.map_or(LOW, |b| b.1), end, kind: Kind::Free }
}

/// Whether the page at `at` is a guard ([`guard`]).
pub fn guarded(at: u32) -> bool {
    GUARDS.lock().unwrap().iter().any(|&(s, e)| (s..e).contains(&at))
}

/// The regions handed out (start, end), for scanning (debugging).
pub fn regions() -> Vec<(u32, u32)> {
    USED.lock().unwrap().as_ref().map(|u| u.iter().map(|(&s, &e)| (s, e)).collect()).unwrap_or_default()
}

/// Copies `bytes` into the guest's memory at `at`.
///
/// # Safety
/// `at..at + bytes.len()` must be mapped and writable.
pub unsafe fn write(at: u32, bytes: &[u8]) {
    crate::cpu::emu::written(at, bytes.len() as u32);
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as usize as *mut u8, bytes.len()) }
}

/// Copies `len` bytes of the guest's memory from `from` to `to`, the two
/// free to overlap (as the C library's memmove, and MSVC's memcpy, which is
/// the same code).
///
/// # Safety
/// Both ranges must be mapped, `to`'s writable.
pub unsafe fn copy(to: u32, from: u32, len: u32) {
    let bytes = unsafe { slice(from, len) }.to_vec();
    unsafe { write(to, &bytes) }
}

// A journal of this thread's writes to the guest's memory (the shadow
// checks: a replacement run, what it wrote noted and undone, the original
// run, the two compared). Frames nest: a write goes to the innermost.
thread_local! {
    static JOURNALS: std::cell::RefCell<Vec<Journal>> = const { std::cell::RefCell::new(Vec::new()) };
    /// How much more it takes.
    static JOURNAL_LEFT: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };
    static JOURNALING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Writes in order, their bytes one after the other: what they overwrote,
/// what they wrote (as far as [`journal_fill`] was called).
#[derive(Default)]
pub struct Journal {
    /// Where, how many bytes, from where in `old` and `new`.
    pub writes: Vec<(u32, u32, u32)>,
    pub old: Vec<u8>,
    pub new: Vec<u8>,
}

impl Journal {
    pub fn bytes(of: &[u8], w: (u32, u32, u32)) -> &[u8] {
        &of[w.2 as usize..(w.2 + w.1) as usize]
    }
}

#[inline]
pub fn journal(at: u32, len: usize) {
    if !JOURNALING.get() {
        return;
    }
    let left = JOURNAL_LEFT.get();
    if left == 0 {
        return;
    }
    JOURNAL_LEFT.set(left.saturating_sub(1 + len / 16));
    let old = unsafe { std::slice::from_raw_parts(at as usize as *const u8, len) };
    JOURNALS.with_borrow_mut(|j| {
        if let Some(top) = j.last_mut() {
            top.writes.push((at, len as u32, top.old.len() as u32));
            top.old.extend_from_slice(old);
        }
    });
}

/// Writes from here noted (with what they overwrote) till [`journal_end`].
pub fn journal_begin() {
    JOURNAL_LEFT.set(usize::MAX);
    JOURNALS.with_borrow_mut(|j| j.push(Journal::default()));
    JOURNALING.set(true);
}

/// The journal begun takes `most` from here (writes, and their every 16
/// bytes), then no more ([`journal_full`]).
pub fn journal_most(most: usize) {
    JOURNAL_LEFT.set(most);
}

/// Whether the journal took no more (what's noted isn't all).
pub fn journal_full() -> bool {
    JOURNAL_LEFT.get() == 0
}

/// The writes noted so far in the innermost journal.
pub fn journal_len() -> usize {
    JOURNALS.with_borrow(|j| j.last().map_or(0, |t| t.writes.len()))
}

/// What the writes noted since the last such call wrote, read now they're
/// made (another thread may write there later). Nothing there any more (a
/// block given back to the system): as it was.
pub fn journal_fill() {
    JOURNALS.with_borrow_mut(|j| {
        let Some(top) = j.last_mut() else { return };
        while top.new.len() < top.old.len() {
            let done = top.new.len() as u32;
            let k = top.writes.partition_point(|w| w.2 < done);
            let Some(&(at, len, from)) = top.writes[k..].iter().find(|w| w.1 != 0) else { return };
            if len <= 16 || readable(at, len) {
                let now = unsafe { std::slice::from_raw_parts(at as usize as *const u8, len as usize) };
                top.new.extend_from_slice(now);
            } else {
                top.new.extend_from_slice(&top.old[from as usize..(from + len) as usize]);
            }
        }
    });
}

/// The writes since the matching [`journal_begin`].
pub fn journal_take() -> Journal {
    let (top, more) = JOURNALS.with_borrow_mut(|j| (j.pop().unwrap_or_default(), !j.is_empty()));
    JOURNALING.set(more);
    top
}

/// [`journal_take`]'s: (where, what was there before), in order.
pub fn journal_end() -> Vec<(u32, Vec<u8>)> {
    let j = journal_take();
    j.writes.iter().map(|&w| (w.0, Journal::bytes(&j.old, w).to_vec())).collect()
}

/// # Safety
/// `at..at + 4` must be mapped and writable.
pub unsafe fn write_u32(at: u32, v: u32) {
    crate::cpu::emu::written(at, 4);
    unsafe { (at as usize as *mut u32).write_unaligned(v) }
}

/// # Safety
/// `at..at + 4` must be mapped.
pub unsafe fn read_u32(at: u32) -> u32 {
    unsafe { (at as usize as *const u32).read_unaligned() }
}

/// # Safety
/// `at..at + 2` must be mapped.
pub unsafe fn read_u16(at: u32) -> u16 {
    unsafe { (at as usize as *const u16).read_unaligned() }
}

/// A NUL-terminated byte string at `at` (Latin-1 to `String`).
///
/// # Safety
/// The string must be mapped up to its NUL.
pub unsafe fn read_cstr(at: u32) -> String {
    let s = unsafe { std::ffi::CStr::from_ptr(at as usize as *const libc::c_char) };
    s.to_bytes().iter().map(|&b| b as char).collect()
}

/// A NUL-terminated text at `at` as the game has its texts (a map's
/// strings, frames' names): UTF-8.
///
/// # Safety
/// The string must be mapped up to its NUL.
pub unsafe fn read_text(at: u32) -> String {
    let s = unsafe { std::ffi::CStr::from_ptr(at as usize as *const libc::c_char) };
    String::from_utf8_lossy(s.to_bytes()).into_owned()
}

/// Its bytes as they are; none at 0.
///
/// # Safety
/// As `read_text`'s.
pub unsafe fn read_bytes(at: u32) -> Vec<u8> {
    if at == 0 {
        return Vec::new();
    }
    unsafe { std::ffi::CStr::from_ptr(at as usize as *const libc::c_char) }.to_bytes().to_vec()
}

/// A guest slice.
///
/// # Safety
/// `at..at + len` must be mapped, and not changed while the slice lives.
pub unsafe fn slice<'a>(at: u32, len: u32) -> &'a [u8] {
    if at == 0 || len == 0 {
        return &[];
    }
    unsafe { std::slice::from_raw_parts(at as usize as *const u8, len as usize) }
}
