//! kernel32's VirtualAlloc and the rest: `mem`'s regions as the guest asks
//! of them, and what it was told of their pages.
//!
//! Every page of the guest's is there and open whole (`mem`): a page's
//! protection, and whether it is only reserved, are kept as notes for
//! `VirtualQuery` and `VirtualProtect`'s old one (who hooks the game's
//! functions looks for free places, checks that its own tables are still
//! read-only, puts back what was). Nothing stops a write to a page noted
//! read-only.

use super::*;
use crate::mem::Kind;
use std::collections::BTreeMap;

const COMMIT: u32 = 0x1000;
const RESERVE: u32 = 0x2000;
const FREE: u32 = 0x1_0000;
const PRIVATE: u32 = 0x2_0000;
const IMAGE: u32 = 0x100_0000;
const READWRITE: u32 = 4;
const PAGE: u32 = 0x1000;
const ERROR_INVALID_ADDRESS: u32 = 487;

/// Pages' state and protection, where they aren't what their region's are.
#[derive(Default)]
struct Notes(BTreeMap<u32, (u32, u32, u32)>);

impl Notes {
    /// The note at `at` (its state and protection) or none, and where that
    /// ends (as far as `end`).
    fn at(&self, at: u32, end: u32) -> (Option<(u32, u32)>, u32) {
        if let Some((_, &(e, s, p))) = self.0.range(..=at).next_back()
            && e > at
        {
            return (Some((s, p)), e.min(end));
        }
        (None, self.0.range(at..).next().map_or(end, |(&s, _)| s.min(end)))
    }

    fn clear(&mut self, from: u32, to: u32) {
        let over: Vec<u32> = self.0.range(..to).rev().take_while(|(_, n)| n.0 > from).map(|(&s, _)| s).collect();
        for s in over {
            let (e, state, protect) = self.0.remove(&s).unwrap();
            if s < from {
                self.0.insert(s, (from, state, protect));
            }
            if e > to {
                self.0.insert(to, (e, state, protect));
            }
        }
    }

    /// Joined to the notes beside it that say the same (Storm commits its
    /// heaps a few pages at a time).
    fn set(&mut self, mut from: u32, mut to: u32, state: u32, protect: u32) {
        self.clear(from, to);
        if let Some((&s, &n)) = self.0.range(..from).next_back()
            && n == (from, state, protect)
        {
            from = s;
        }
        if let Some(&(e, s, p)) = self.0.get(&to)
            && (s, p) == (state, protect)
        {
            self.0.remove(&to);
            to = e;
        }
        self.0.insert(from, (to, state, protect));
    }
}

static NOTES: Mutex<Notes> = Mutex::new(Notes(BTreeMap::new()));

fn notes() -> std::sync::MutexGuard<'static, Notes> {
    NOTES.lock().unwrap_or_else(|e| e.into_inner())
}

/// A region about to be given back: nothing noted of who has it next.
pub fn forget(from: u32, to: u32) {
    notes().clear(from, to);
}

/// The pages `at..at + len` touches.
fn pages(at: u32, len: u32) -> Option<(u32, u32)> {
    let end = at.checked_add(len.max(1))?.checked_next_multiple_of(PAGE)?;
    Some((at & !(PAGE - 1), end))
}

/// A page of an image as its headers have it: its section's protection,
/// and where that ends.
fn image_page(base: u32, at: u32, end: u32) -> (u32, u32) {
    let pe = base + unsafe { mem::read_u32(base + 0x3C) };
    let (count, optional) = unsafe { (mem::read_u16(pe + 6) as u32, mem::read_u16(pe + 20) as u32) };
    let mut until = end;
    for i in 0..count {
        let s = pe + 24 + optional + 40 * i;
        let (size, va, raw, bits) = unsafe { (mem::read_u32(s + 8), mem::read_u32(s + 12), mem::read_u32(s + 16), mem::read_u32(s + 36)) };
        let from = base + va;
        let to = (from + size.max(if size == 0 { raw } else { 0 })).next_multiple_of(PAGE).min(end);
        if (from..to).contains(&at) {
            let protect = match (bits >> 29) & 7 {
                5 | 7 => 0x40, // written and run
                1 | 3 => 0x20, // run (and read)
                4 | 6 => READWRITE,
                _ => 2,
            };
            return (protect, to);
        }
        if from > at {
            until = until.min(from);
        }
    }
    (2, until) // the headers, or between sections: read-only
}

/// A page's state and protection in region `r`, and where that ends.
fn page(n: &Notes, r: &mem::Region, image: Option<u32>, at: u32) -> ((u32, u32), u32) {
    let (note, until) = n.at(at, r.end);
    if let Some(x) = note {
        return (x, until);
    }
    if mem::guarded(at) {
        return ((COMMIT, READWRITE | 0x100), at + PAGE); // a stack's lowest
    }
    match image {
        Some(base) => {
            let (protect, to) = image_page(base, at, r.end);
            ((COMMIT, protect), to.min(until))
        }
        None => ((COMMIT, READWRITE), until),
    }
}

/// VirtualQuery's MEMORY_BASIC_INFORMATION: base, the allocation's base and
/// protection, size, state, protection, type. None past the guest's range.
fn query(at: u32) -> Option<[u32; 7]> {
    let at = at & !(PAGE - 1);
    if at >= mem::HIGH {
        return None;
    }
    let r = mem::region(at);
    match r.kind {
        Kind::Free => Some([at, 0, 0, r.end - at, FREE, 1, 0]),
        // The host's own in the range, and what is below it: not to be had.
        Kind::System => Some([at, r.start, 1, r.end - at, RESERVE, 0, PRIVATE]),
        Kind::Ours => {
            let image = loader::base_of(at).filter(|&b| b == r.start);
            let n = notes();
            let (is, mut end) = page(&n, &r, image, at);
            while end < r.end {
                let (next, to) = page(&n, &r, image, end);
                if next != is {
                    break;
                }
                end = to;
            }
            let (alloc, kind) = if image.is_some() { (0x80, IMAGE) } else { (READWRITE, PRIVATE) };
            Some([at, r.start, alloc, end - at, is.0, is.1, kind])
        }
    }
}

/// `at..at + len` all in one region of the guest's: its pages.
fn own(at: u32, len: u32) -> Option<(u32, u32)> {
    let (from, to) = pages(at, len)?;
    if from >= mem::HIGH {
        return None;
    }
    let r = mem::region(from);
    (r.kind == Kind::Ours && to <= r.end).then_some((from, to))
}

fn protect(at: u32, len: u32, new: u32) -> Option<u32> {
    let (from, to) = own(at, len)?;
    let old = query(from)?;
    if old[4] != COMMIT {
        return None;
    }
    notes().set(from, to, COMMIT, new);
    Some(old[5])
}

pub fn get(name: &str) -> Imp {
    match name {
        // (where, size, how, protection)
        "VirtualAlloc" => stdcall(4, |c| {
            let (at, size, kind, protect) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3));
            if at != 0 && kind & RESERVE == 0 {
                // Committing what was reserved: it's all mapped.
                let Some((from, to)) = own(at, size) else {
                    log::warn!("VirtualAlloc({at:#x}, {size:#x}, {kind:#x}): not reserved");
                    set_last_error(ERROR_INVALID_ADDRESS);
                    return 0;
                };
                notes().set(from, to, COMMIT, protect);
                return from as u64;
            }
            match mem::map(at, size, true) {
                Ok(a) => {
                    let (state, protect) = if kind & COMMIT != 0 { (COMMIT, protect) } else { (RESERVE, 0) };
                    if let Some((from, to)) = pages(a, size) {
                        notes().set(from, to, state, protect);
                    }
                    a as u64
                }
                Err(e) => {
                    log::warn!("VirtualAlloc({at:#x}, {size:#x}, {kind:#x}): {e}");
                    set_last_error(8);
                    0
                }
            }
        }),
        // (where, size, how): released whole, or its pages decommitted
        // (they stay as they are, only noted so).
        "VirtualFree" => stdcall(3, |c| {
            let at = c.arg(0);
            if c.arg(2) & 0x8000 != 0 {
                if own(at, 1).is_some() {
                    let r = mem::region(at);
                    if r.start == at {
                        forget(r.start, r.end);
                    }
                }
                mem::unmap(at);
            } else if let Some((from, to)) = own(at, c.arg(1)) {
                let to = if c.arg(1) == 0 { mem::region(from).end } else { to };
                notes().set(from, to, RESERVE, 0);
            }
            1
        }),
        // (where, size, protection, the old one's address)
        "VirtualProtect" => stdcall(4, |c| {
            if c.arg(3) == 0 {
                set_last_error(998); // ERROR_NOACCESS
                return 0;
            }
            match protect(c.arg(0), c.arg(1), c.arg(2)) {
                Some(old) => {
                    unsafe { mem::write_u32(c.arg(3), old) };
                    1
                }
                None => {
                    log::warn!("VirtualProtect({:#x}, {:#x}, {:#x}): not the guest's", c.arg(0), c.arg(1), c.arg(2));
                    set_last_error(ERROR_INVALID_ADDRESS);
                    0
                }
            }
        }),
        "VirtualQuery" => stdcall(3, |c| match query(c.arg(0)) {
            Some(v) if c.arg(2) >= 28 => {
                let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
                unsafe { mem::write(c.arg(1), &b) };
                28
            }
            Some(_) => {
                set_last_error(24); // ERROR_BAD_LENGTH
                0
            }
            None => {
                set_last_error(87);
                0
            }
        }),
        // (process, where, size): code written without our knowing (none:
        // the guest's writes and ours are both seen) decoded again.
        "FlushInstructionCache" => stdcall(3, |c| {
            if own(c.arg(1), c.arg(2)).is_some() && c.arg(1) != 0 {
                crate::cpu::emu::written(c.arg(1), c.arg(2));
            }
            1
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_split_and_join() {
        let mut n = Notes::default();
        n.set(0x1000, 0x5000, COMMIT, 4);
        n.set(0x2000, 0x3000, COMMIT, 0x40);
        assert_eq!(n.at(0x1000, 0x9000), (Some((COMMIT, 4)), 0x2000));
        assert_eq!(n.at(0x2000, 0x9000), (Some((COMMIT, 0x40)), 0x3000));
        assert_eq!(n.at(0x3000, 0x9000), (Some((COMMIT, 4)), 0x5000));
        assert_eq!(n.at(0x5000, 0x9000), (None, 0x9000));
        // Put back: one note again.
        n.set(0x2000, 0x3000, COMMIT, 4);
        assert_eq!(n.0.len(), 1);
        n.clear(0x4000, 0x8000);
        assert_eq!(n.at(0x1000, 0x9000), (Some((COMMIT, 4)), 0x4000));
        assert_eq!(n.at(0x0, 0x9000), (None, 0x1000));
    }

    #[test]
    fn a_region_queried() {
        let at = mem::map(0, 0x4000, true).unwrap();
        assert_eq!(query(at + 0x1234), Some([at + 0x1000, at, READWRITE, 0x3000, COMMIT, READWRITE, PRIVATE]));
        assert_eq!(protect(at + 0x1FFF, 2, 0x40), Some(READWRITE));
        assert_eq!(query(at + 0x1000).unwrap()[3..6], [0x2000, COMMIT, 0x40]);
        assert_eq!(query(at).unwrap()[3], 0x1000);
        assert_eq!(protect(at + 0x3000, 0x2000, 2), None, "past its end");
        forget(at, at + 0x4000);
        mem::unmap(at);
        let q = query(at).unwrap();
        assert_eq!((q[0], q[4]), (at, FREE));
        assert!(q[3] >= 0x4000);
        assert_eq!(query(0xFFFF_0000), None);
        assert_eq!(query(0).unwrap()[4], RESERVE);
    }
}
