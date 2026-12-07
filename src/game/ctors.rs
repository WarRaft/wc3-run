//! Game.dll's constructors that call their base's then set fields
//! (`tools/ctors.py`): `push esi; mov esi, ecx; call B`, then stores of
//! constants (the vtable, mostly), of globals' values and of registers
//! set since, then `mov eax, esi; pop esi; ret` (or `pop esi; ret`: EAX
//! as left). Ours calls B (ECX and ESI this, the caller's EDX, EBX, EDI)
//! and runs the ops on EAX, ECX, EDX as B left them; EDX as left. The base's
//! constructor and the ops in `ctors_sites.rs`, read from the DLL's code.

use super::Replacement;
use super::ctors_sites::SITES;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

/// An op after the base's call (r: 0 EAX, 1 ECX, 2 EDX).
#[derive(Clone, Copy)]
pub enum Op {
    /// `mov dword [esi+o], c`
    Store(u32, u32),
    /// `mov r, [g]`
    Load(u32, u32),
    /// `mov [esi+o], r`
    StoreReg(u32, u32),
    /// `xor r, r` / `mov r, c`
    Set(u32, u32),
}

/// The ops on this, the registers as the base left them `[eax, ecx,
/// edx]`; EAX this or as left, EDX as left.
pub fn run(ops: &[Op], this: u32, mut regs: [u32; 3], back_this: bool) -> (u32, u32) {
    for op in ops {
        match *op {
            Op::Store(o, c) => unsafe { mem::write_u32(this.wrapping_add(o), c) },
            Op::Load(r, g) => regs[r as usize] = unsafe { mem::read_u32(g) },
            Op::StoreReg(o, r) => unsafe { mem::write_u32(this.wrapping_add(o), regs[r as usize]) },
            Op::Set(r, c) => regs[r as usize] = c,
        }
    }
    (if back_this { this } else { regs[0] }, regs[2])
}

/// B called on this (ECX, ESI): its EAX, ECX (never read: 0), EDX.
fn base_call(cpu: &mut dyn Cpu, base: u32, this: u32, edx: u32, ebx: u32, edi: u32) -> [u32; 3] {
    let r = hook::Regs32 { ecx: this, edx, ebx, esi: this, edi };
    let (eax, edx) = hook::call_regs_edx(cpu, base, r, &[]);
    [eax, 0, edx]
}

fn ctor_h(c: &mut Call) -> u64 {
    let Ok(k) = SITES.binary_search_by_key(&super::site(), |s| s.0) else { return (c.edx as u64) << 32 };
    let (_, base, ops, back_this) = SITES[k];
    let this = c.ecx;
    let regs = base_call(c.cpu, base, this, c.edx, c.ebx, c.edi);
    let (eax, edx) = run(ops, this, regs, back_this);
    eax as u64 | (edx as u64) << 32
}

thread_local! {
    /// What a base's stand-in saw: ECX, EDX, ESI.
    static SEEN: std::cell::RefCell<Vec<[u32; 3]>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn seen_h(c: &mut Call) -> u64 {
    SEEN.with(|s| s.borrow_mut().push([c.ecx, c.edx, c.esi]));
    0x5EE0_0001 | 0x0ED0_0002u64 << 32
}

/// Each site, the original against ours: the base's first bytes a jump to
/// a stand-in (put back after) that notes ECX, EDX, ESI and leaves EAX
/// 0x5ee00001, EDX 0x0ed00002; on two pages of 0x5a, what each saw, EAX
/// (less the page when this) and EDX, and the pages compared (a global's
/// value stored: the game's, the same for both).
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let stand = cpu.thunk(0, std::sync::Arc::new(seen_h)).map_err(|e| e.to_string())?;
    let page = mem::map(0, 0x4000, false).map_err(|e| e.to_string())?;
    let (a, b) = (page, page + 0x2000);
    for &(at, base, ops, back_this) in SITES {
        let mut kept = [0u8; 5];
        let mut j = [0xE9, 0, 0, 0, 0];
        j[1..].copy_from_slice(&stand.wrapping_sub(base + 5).to_le_bytes());
        unsafe {
            std::ptr::write_bytes(a as usize as *mut u8, 0x5A, 0x4000);
            kept.copy_from_slice(std::slice::from_raw_parts(base as usize as *const u8, 5));
            mem::write(base, &j);
        }
        let edx = 0x0ED0_0000 ^ at;
        let r = hook::Regs32 { ecx: a, edx, ..Default::default() };
        let t = hook::call_regs_edx(cpu, at, r, &[]);
        let theirs = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
        let regs = base_call(cpu, base, b, edx, 0, 0);
        let o = run(ops, b, regs, back_this);
        let ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
        unsafe { mem::write(base, &kept) };
        let same_pages = unsafe { std::slice::from_raw_parts(a as usize as *const u8, 0x2000) == std::slice::from_raw_parts(b as usize as *const u8, 0x2000) };
        let rel = |v: Vec<[u32; 3]>, p: u32| v.into_iter().map(|[c, d, s]| [c.wrapping_sub(p), d, s.wrapping_sub(p)]).collect::<Vec<_>>();
        let eax_same = if back_this { t.0.wrapping_sub(a) == o.0.wrapping_sub(b) } else { t.0 == o.0 };
        if !eax_same || t.1 != o.1 || rel(theirs.clone(), a) != rel(ours.clone(), b) || !same_pages {
            return Err(format!("{at:#x}: EAX, EDX the original {t:x?}, ours {o:x?}; the base saw {theirs:x?}, ours {ours:x?}; pages the same: {same_pages}"));
        }
    }
    Ok(SITES.len())
}

pub fn all() -> Vec<Replacement> {
    SITES.iter().map(|&(at, ..)| Replacement { name: "Ctor_BaseThenStores", at, starts: &[0x56, 0x8B, 0xF1, 0xE8], pop: 0, handler: ctor_h, check: Some(check), eax: false }).collect()
}
