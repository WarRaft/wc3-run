//! Game.dll's destructors that only free memory (Storm's SMemFree, #403,
//! through the import's jump) and store constants (`tools/frees.py`: 1006
//! of them, pure trees but for Storm, their contract clean): a field's
//! block freed (`if (p) SMemFree(p, file, line, 0)`), the fields cleared
//! or a vtable put, and the deleting ones' `if (flags & 1) SMemFree(this)`,
//! `this` back. Their numbers (offsets, the source file and line given to
//! Storm) are in `frees_sites.rs`, read from the DLL's code. EAX as the
//! original's (a field's value, or SMemFree's answer; this); EDX as it came
//! (the original's SMemFree's, no caller reads it: the contract).

use super::Replacement;
use super::frees_sites::SITES;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

/// Storm's SMemFree through Game.dll's import (`jmp [slot]`).
const FREE: u32 = 0x6F6E_B558;

/// What a destructor does, in order.
#[derive(Clone, Copy, Debug)]
pub enum Op {
    /// A constant stored at this + offset.
    Store(u32, u32),
    /// The block at this + offset freed if not null (file, line, flags):
    /// EAX its value, or SMemFree's answer.
    Field(u32, u32, u32, u32),
    /// The same, the original's in ESI (EAX left as it was).
    FieldEsi(u32, u32, u32, u32),
    /// This freed when the stack's argument's bit 0 is set: EAX this.
    Delete(u32, u32, u32),
    /// The same, not when this is null.
    DeleteNonNull(u32, u32, u32),
}

use Op::*;

fn rd(p: u32) -> u32 {
    unsafe { mem::read_u32(p) }
}

/// A destructor's ops on this, the stack's argument `flags`; `free` the
/// SMemFree to call (ptr, file, line, flags). EAX.
pub fn run(ops: &[Op], this: u32, flags: u32, mut free: impl FnMut([u32; 4]) -> u32) -> u32 {
    let mut eax = 0;
    for &op in ops {
        match op {
            Store(o, c) => unsafe { mem::write_u32(this.wrapping_add(o), c) },
            Field(o, file, line, f) => {
                eax = rd(this.wrapping_add(o));
                if eax != 0 {
                    eax = free([eax, file, line, f]);
                }
            }
            FieldEsi(o, file, line, f) => {
                let p = rd(this.wrapping_add(o));
                if p != 0 {
                    eax = free([p, file, line, f]);
                }
            }
            Delete(file, line, f) | DeleteNonNull(file, line, f) => {
                if flags & 1 != 0 && (this != 0 || matches!(op, Delete(..))) {
                    free([this, file, line, f]);
                }
                eax = this;
            }
        }
    }
    eax
}

fn frees_h(c: &mut Call) -> u64 {
    let Ok(k) = SITES.binary_search_by_key(&super::site(), |s| s.0) else { return (c.edx as u64) << 32 };
    let (_, pop, _, ops) = SITES[k];
    let flags = if pop == 4 { c.arg(0) } else { 0 };
    let cpu = &mut *c.cpu;
    let eax = run(ops, c.ecx, flags, |a| hook::call_fast(cpu, FREE, 0, 0, &a));
    eax as u64 | (c.edx as u64) << 32
}

thread_local! {
    /// The frees a check's stand-in for SMemFree saw.
    static SEEN: std::cell::RefCell<Vec<[u32; 4]>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// SMemFree's stand-in while checking: each call noted, a different
/// answer each time (EAX passed on as the original's).
fn seen_h(c: &mut Call) -> u64 {
    let a = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    SEEN.with(|s| {
        let mut s = s.borrow_mut();
        s.push(a);
        0x5100 + s.len() as u64
    })
}

/// Every site of a name, the original against ours: on two copies of a
/// page of random words (this at its start, the freed fields null or
/// not), with SMemFree's import pointed at a stand-in that notes its
/// calls; the pages, the calls (pointers into a page moved back) and EAX
/// compared. The flags argument 0 to 3.
fn check(cpu: &mut dyn Cpu, deleting: bool) -> Result<usize, String> {
    let sites: Vec<_> = SITES.iter().filter(|s| (s.1 == 4) == deleting).collect();
    let span = sites
        .iter()
        .flat_map(|s| s.3.iter())
        .map(|op| match *op {
            Store(o, _) | Field(o, ..) | FieldEsi(o, ..) => o,
            _ => 0,
        })
        .max()
        .unwrap_or(0)
        + 8;
    let size = (span + 0xFFF) & !0xFFF;
    let page = mem::map(0, 2 * size, false).map_err(|e| e.to_string())?;
    let (pa, pb) = (page, page + size);
    let stand_in = cpu.thunk(16, std::sync::Arc::new(seen_h)).map_err(|e| e.to_string())?;
    let slot = unsafe { mem::read_u32(FREE + 2) };
    let keep = rd(slot);
    unsafe { mem::write_u32(slot, stand_in) };
    let mut seed = 0x5EED_F4EEu32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        super::stpl::away(seed, page)
    };
    let mut r = Ok(sites.len());
    'sites: for &&(at, _, _, ops) in &sites {
        for round in 0..4 {
            for w in (0..size).step_by(4) {
                let v = next();
                unsafe {
                    mem::write_u32(pa + w, v);
                    mem::write_u32(pb + w, v);
                }
            }
            // A freed field null in one round of two.
            for op in ops {
                if let Field(o, ..) | FieldEsi(o, ..) = *op
                    && (next() & 1 == 0 || round == 0)
                {
                    unsafe {
                        mem::write_u32(pa + o, 0);
                        mem::write_u32(pb + o, 0);
                    }
                }
            }
            let flags = round as u32 ^ (next() & !3);
            SEEN.with(|s| s.borrow_mut().clear());
            let t = hook::call_fast(cpu, at, pa, 0, &[flags]);
            let theirs = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
            let o = run(ops, pb, flags, |a| hook::call_fast(cpu, FREE, 0, 0, &a));
            let ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
            let back = |v: u32| if v.wrapping_sub(pb) < size { v - pb + pa } else { v };
            let ours: Vec<[u32; 4]> = ours.iter().map(|c| c.map(back)).collect();
            let differs = (0..size).step_by(4).find(|&w| rd(pa + w) != rd(pb + w));
            if t != back(o) || theirs != ours || differs.is_some() {
                r = Err(format!("{at:#x}: EAX the original {t:#x}, ours {:#x}; frees the original {theirs:x?}, ours {ours:x?}; a word differs at {differs:x?}", back(o)));
                break 'sites;
            }
        }
    }
    unsafe { mem::write_u32(slot, keep) };
    mem::unmap(page);
    r
}

fn check_deleting(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, true)
}

fn check_free(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, false)
}

pub fn all() -> Vec<Replacement> {
    SITES
        .iter()
        .map(|&(at, pop, starts, _)| {
            let (name, check): (&'static str, fn(&mut dyn Cpu) -> Result<usize, String>) = if pop == 4 { ("Frees_Deleting", check_deleting) } else { ("Frees_Fields", check_free) };
            Replacement { name, at, starts, pop, handler: frees_h, check: Some(check), eax: false }
        })
        .collect()
}
