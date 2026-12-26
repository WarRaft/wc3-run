//! Game.dll's destructors that only free memory (Storm's SMemFree, #403,
//! through the import's jump), store constants and call a base's
//! destructor (`tools/frees.py`: pure trees but for Storm and the calls,
//! their contract clean): a field's block freed (`if (p) SMemFree(p, file,
//! line, 0)`), the fields cleared or a vtable put, a function called on
//! this, the deleting ones' `if (flags & 1) SMemFree(this)` (`this` back),
//! a `stdcall` one's `f(p); SMemFree(p)`. Their ops (offsets, the source
//! file and line given to Storm, the function called) are in
//! `frees_sites.rs`, read from the DLL's code. EAX as the original's (a
//! field's value, SMemFree's or the call's answer, 0, this); EDX as it
//! came (the original's what its last call left: no caller reads it, the
//! contract; one site is left for it: the caller at 0x6F67012C reads it).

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
    /// A `thiscall` function of no arguments called on this (a base's
    /// destructor ...): EAX its answer.
    Call(u32),
    /// EAX 0.
    Zero,
    /// EAX stored at this + offset.
    StoreEax(u32),
    /// This the stack's argument (a `stdcall` one's), not ECX.
    ThisArg,
    /// This freed: EAX SMemFree's answer.
    FreeThis(u32, u32, u32),
    /// The link at this + offset out of its list (`TSLink::Unlink`
    /// inlined): EAX the link.
    Unlink(u32),
}

use Op::*;

/// What a destructor calls: SMemFree (ptr, file, line, flags), or a
/// function on this.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    Free([u32; 4]),
    Call(u32, u32),
}

fn rd(p: u32) -> u32 {
    unsafe { mem::read_u32(p) }
}

/// A destructor's ops on ECX this, the stack's first argument (the
/// flags, or this); `out` its calls made. EAX.
pub fn run(ops: &[Op], ecx: u32, arg: u32, mut out: impl FnMut(Out) -> u32) -> u32 {
    let (mut eax, mut this) = (0, ecx);
    for &op in ops {
        match op {
            ThisArg => this = arg,
            Unlink(o) => {
                let link = this.wrapping_add(o);
                super::stpl::unlink(link, 0);
                eax = link;
            }
            Zero => eax = 0,
            Store(o, c) => unsafe { mem::write_u32(this.wrapping_add(o), c) },
            StoreEax(o) => unsafe { mem::write_u32(this.wrapping_add(o), eax) },
            Call(f) => eax = out(Out::Call(f, this)),
            FreeThis(file, line, f) => eax = out(Out::Free([this, file, line, f])),
            Field(o, file, line, f) => {
                eax = rd(this.wrapping_add(o));
                if eax != 0 {
                    eax = out(Out::Free([eax, file, line, f]));
                }
            }
            FieldEsi(o, file, line, f) => {
                let p = rd(this.wrapping_add(o));
                if p != 0 {
                    eax = out(Out::Free([p, file, line, f]));
                }
            }
            Delete(file, line, f) | DeleteNonNull(file, line, f) => {
                if arg & 1 != 0 && (this != 0 || matches!(op, Delete(..))) {
                    out(Out::Free([this, file, line, f]));
                }
                eax = this;
            }
        }
    }
    eax
}

/// The guest's: SMemFree, or the function.
pub(super) fn guest(cpu: &mut dyn Cpu, o: Out) -> u32 {
    match o {
        Out::Free(a) => hook::call_fast(cpu, FREE, 0, 0, &a),
        Out::Call(f, this) => hook::call_this(cpu, f, this),
    }
}

fn frees_h(c: &mut Call) -> u64 {
    let Ok(k) = SITES.binary_search_by_key(&super::site(), |s| s.0) else { return (c.edx as u64) << 32 };
    let (_, pop, _, ops) = SITES[k];
    let arg = if pop == 4 { c.arg(0) } else { 0 };
    let cpu = &mut *c.cpu;
    let eax = run(ops, c.ecx, arg, |o| guest(cpu, o));
    eax as u64 | (c.edx as u64) << 32
}

thread_local! {
    /// The calls a check's stand-ins saw.
    static SEEN: std::cell::RefCell<Vec<Out>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A different answer for each call seen (EAX passed on as the original's).
fn note(o: Out) -> u64 {
    SEEN.with(|s| {
        let mut s = s.borrow_mut();
        s.push(o);
        0x5100 + s.len() as u64
    })
}

/// SMemFree's stand-in while checking.
fn free_seen(c: &mut Call) -> u64 {
    note(Out::Free([c.arg(0), c.arg(1), c.arg(2), c.arg(3)]))
}

/// SMemFree's import pointed at a stand-in that notes its calls
/// ([`take_seen`]) while this lives.
pub(super) struct FreeSeen {
    slot: u32,
    keep: u32,
}

impl FreeSeen {
    pub(super) fn new(cpu: &mut dyn Cpu) -> Result<FreeSeen, String> {
        let stand = cpu.thunk(16, std::sync::Arc::new(free_seen)).map_err(|e| e.to_string())?;
        let slot = rd(FREE + 2);
        let keep = rd(slot);
        unsafe { mem::write_u32(slot, stand) };
        Ok(FreeSeen { slot, keep })
    }
}

impl Drop for FreeSeen {
    fn drop(&mut self) {
        unsafe { mem::write_u32(self.slot, self.keep) };
    }
}

/// A function's first bytes a jump to a stand-in of `pop` bytes of
/// arguments, noting it, ECX and its arguments ([`take_called`]), answering
/// `answer`, while this lives (put back after: `mem::write` tells the JIT).
pub(super) struct CallSeen {
    f: u32,
    kept: [u8; 5],
}

thread_local! {
    static CALLED: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl CallSeen {
    pub(super) fn new(cpu: &mut dyn Cpu, f: u32, pop: u16, answer: u32) -> Result<CallSeen, String> {
        let n = pop as u32 / 4;
        let stand = cpu
            .thunk(
                pop,
                std::sync::Arc::new(move |c: &mut Call| {
                    let mut v = vec![f, c.ecx];
                    v.extend((0..n).map(|i| c.arg(i)));
                    CALLED.with(|s| s.borrow_mut().push(v));
                    answer as u64
                }),
            )
            .map_err(|e| e.to_string())?;
        let mut kept = [0u8; 5];
        let mut j = [0xE9, 0, 0, 0, 0];
        j[1..].copy_from_slice(&stand.wrapping_sub(f + 5).to_le_bytes());
        unsafe {
            kept.copy_from_slice(std::slice::from_raw_parts(f as usize as *const u8, 5));
            mem::write(f, &j);
        }
        Ok(CallSeen { f, kept })
    }
}

impl Drop for CallSeen {
    fn drop(&mut self) {
        unsafe { mem::write(self.f, &self.kept) };
    }
}

/// The calls a [`CallSeen`] noted since the last time: the function, ECX,
/// the arguments.
pub(super) fn take_called() -> Vec<Vec<u32>> {
    CALLED.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// An import's jump (`jmp [slot]`) pointed at a stand-in of `pop` bytes
/// of arguments while this lives: each call noted (the import, its
/// arguments: [`take_imports`]), its answer the next of [`answers`] (none
/// left: 0).
pub(super) struct ImportSeen {
    slot: u32,
    keep: u32,
}

thread_local! {
    static IMPORTS: std::cell::RefCell<Vec<(u32, Vec<u32>)>> = const { std::cell::RefCell::new(Vec::new()) };
    static ANSWERS: std::cell::RefCell<std::collections::VecDeque<u32>> = const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

impl ImportSeen {
    pub(super) fn new(cpu: &mut dyn Cpu, import: u32, pop: u16) -> Result<ImportSeen, String> {
        let n = pop as u32 / 4;
        let stand = cpu
            .thunk(
                pop,
                std::sync::Arc::new(move |c: &mut Call| {
                    IMPORTS.with(|s| s.borrow_mut().push((import, (0..n).map(|i| c.arg(i)).collect())));
                    ANSWERS.with(|a| a.borrow_mut().pop_front()).unwrap_or(0) as u64
                }),
            )
            .map_err(|e| e.to_string())?;
        let slot = rd(import + 2);
        let keep = rd(slot);
        unsafe { mem::write_u32(slot, stand) };
        Ok(ImportSeen { slot, keep })
    }
}

impl Drop for ImportSeen {
    fn drop(&mut self) {
        unsafe { mem::write_u32(self.slot, self.keep) };
    }
}

/// The stand-ins' answers from now on, in order.
pub(super) fn answers(v: &[u32]) {
    ANSWERS.with(|a| *a.borrow_mut() = v.iter().copied().collect());
}

/// The imports' calls noted since the last time.
pub(super) fn take_imports() -> Vec<(u32, Vec<u32>)> {
    IMPORTS.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// The calls noted since the last time.
pub(super) fn take_seen() -> Vec<Out> {
    SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// The sites of a name, the original against ours: on two copies of a
/// page of random words (this at its start, the freed fields null or
/// not), SMemFree's import pointed at a stand-in, the called function's
/// first bytes a jump to another (put back after), each noting its calls;
/// the pages, the calls (pointers into a page moved back) and EAX
/// compared. The flags argument 0 to 3 (a `stdcall` one's this).
fn check(cpu: &mut dyn Cpu, name: &str) -> Result<usize, String> {
    let sites: Vec<_> = SITES.iter().filter(|s| name_of(s.1, s.3) == name).collect();
    let span = sites
        .iter()
        .flat_map(|s| s.3.iter())
        .map(|op| match *op {
            Store(o, _) | Field(o, ..) | FieldEsi(o, ..) | StoreEax(o) | Unlink(o) => o,
            _ => 0,
        })
        .max()
        .unwrap_or(0)
        + 8;
    // Room after for the lists of the links unlinked.
    let size = (span + 0x100 + 0xFFF) & !0xFFF;
    let page = mem::map(0, 2 * size, false).map_err(|e| e.to_string())?;
    let (pa, pb) = (page, page + size);
    let free_seen = FreeSeen::new(cpu)?;
    let mut stands = std::collections::HashMap::new();
    let mut seed = 0x5EED_F4EEu32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        super::stpl::away(seed, page)
    };
    let mut r = Ok(sites.len());
    for &&(at, _, _, ops) in &sites {
        // Each called function a jump to a stand-in of its own.
        let mut called: Vec<u32> = ops.iter().filter_map(|op| if let Call(f) = *op { Some(f) } else { None }).collect();
        called.dedup();
        let mut kept = Vec::new();
        for &f in &called {
            let stand = match stands.get(&f) {
                Some(&t) => t,
                None => {
                    let t = cpu.thunk(0, std::sync::Arc::new(move |c: &mut Call| note(Out::Call(f, c.ecx)))).map_err(|e| e.to_string())?;
                    stands.insert(f, t);
                    t
                }
            };
            let mut j = [0xE9, 0, 0, 0, 0];
            j[1..].copy_from_slice(&stand.wrapping_sub(f + 5).to_le_bytes());
            let mut k = [0u8; 5];
            unsafe {
                k.copy_from_slice(std::slice::from_raw_parts(f as usize as *const u8, 5));
                mem::write(f, &j);
            }
            kept.push((f, k));
        }
        let this_arg = matches!(ops[0], ThisArg);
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
            // Each link unlinked: in a list of its own (a terminator near
            // the page's end, this the one object), or not linked.
            for (n, op) in ops.iter().enumerate() {
                if let Unlink(o) = *op {
                    let linked = next() & 1 == 0 || round == 1;
                    for p in [pa, pb] {
                        let (link, list) = (p + o, p + size - 0x10 - 0x10 * n as u32);
                        if linked {
                            unsafe {
                                mem::write_u32(list, o);
                                mem::write_u32(list + 4, link);
                                mem::write_u32(list + 8, p);
                                mem::write_u32(link, list + 4);
                                mem::write_u32(link + 4, !(list + 4));
                            }
                        } else {
                            unsafe { mem::write_u32(link, 0) };
                        }
                    }
                }
            }
            let flags = round as u32 ^ (next() & !3);
            let (ecx_t, ecx_o, arg_t, arg_o) = if this_arg { (flags, flags, pa, pb) } else { (pa, pb, flags, flags) };
            SEEN.with(|s| s.borrow_mut().clear());
            let t = hook::call_fast(cpu, at, ecx_t, 0, &[arg_t]);
            let theirs = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
            let o = run(ops, ecx_o, arg_o, |o| guest(cpu, o));
            let ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
            let back = |v: u32| {
                if v.wrapping_sub(pb) < size {
                    v - pb + pa
                } else if (!v).wrapping_sub(pb) < size {
                    !(!v - pb + pa)
                } else {
                    v
                }
            };
            let ours: Vec<Out> = ours
                .iter()
                .map(|c| match *c {
                    Out::Free(a) => Out::Free(a.map(back)),
                    Out::Call(f, this) => Out::Call(f, back(this)),
                })
                .collect();
            let differs = (0..size).step_by(4).find(|&w| rd(pa + w) != back(rd(pb + w)));
            if (t != back(o) && t != o) || theirs != ours || differs.is_some() {
                r = Err(format!("{at:#x}: EAX the original {t:#x}, ours {:#x}; calls the original {theirs:x?}, ours {ours:x?}; a word differs at {differs:x?}", back(o)));
                break;
            }
        }
        for (f, k) in kept.into_iter().rev() {
            unsafe { mem::write(f, &k) };
        }
        if r.is_err() {
            break;
        }
    }
    drop(free_seen);
    mem::unmap(page);
    r
}

fn name_of(pop: u16, ops: &[Op]) -> &'static str {
    if ops.iter().any(|op| matches!(op, Call(_))) {
        "Frees_Calling"
    } else if pop == 4 {
        "Frees_Deleting"
    } else {
        "Frees_Fields"
    }
}

fn check_deleting(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, "Frees_Deleting")
}

fn check_fields(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, "Frees_Fields")
}

fn check_calling(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, "Frees_Calling")
}

pub fn all() -> Vec<Replacement> {
    SITES
        .iter()
        .map(|&(at, pop, starts, ops)| {
            let name = name_of(pop, ops);
            let check: fn(&mut dyn Cpu) -> Result<usize, String> = match name {
                "Frees_Calling" => check_calling,
                "Frees_Deleting" => check_deleting,
                _ => check_fields,
            };
            Replacement { name, at, starts, pop, handler: frees_h, check: Some(check), eax: false }
        })
        .collect()
}
