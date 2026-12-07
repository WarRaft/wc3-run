//! Game.dll's constructors that call their base's and store constants
//! (`tools/ctors.py`: the vtable, mostly): `push esi; mov esi, ecx; call
//! B; mov dword [esi+o], c ...; mov eax, esi; pop esi; ret`. Ours calls B
//! (ECX and ESI this, the caller's EDX, EBX, EDI) and stores; EAX this, EDX
//! B's. The base's constructor and the stores in `ctors_sites.rs`, read
//! from the DLL's code.

use super::Replacement;
use super::ctors_sites::SITES;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

fn ctor_h(c: &mut Call) -> u64 {
    let Ok(k) = SITES.binary_search_by_key(&super::site(), |s| s.0) else { return (c.edx as u64) << 32 };
    let (_, base, stores) = SITES[k];
    let this = c.ecx;
    let r = hook::Regs32 { ecx: this, edx: c.edx, ebx: c.ebx, esi: this, edi: c.edi };
    let (_, edx) = hook::call_regs_edx(c.cpu, base, r, &[]);
    for &(o, v) in stores {
        unsafe { mem::write_u32(this + o, v) };
    }
    this as u64 | (edx as u64) << 32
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
/// a stand-in (put back after) that notes ECX, EDX, ESI and leaves EDX
/// 0x0ed00002; on two pages of 0x5a, what each saw, EAX and EDX (less the
/// page), and the pages compared.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let stand = cpu.thunk(0, std::sync::Arc::new(seen_h)).map_err(|e| e.to_string())?;
    let page = mem::map(0, 0x4000, false).map_err(|e| e.to_string())?;
    let (a, b) = (page, page + 0x2000);
    for &(at, base, stores) in SITES {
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
        let o = {
            let r = hook::Regs32 { ecx: b, edx, ebx: 0, esi: b, edi: 0 };
            let (_, e) = hook::call_regs_edx(cpu, base, r, &[]);
            for &(o, v) in stores {
                unsafe { mem::write_u32(b + o, v) };
            }
            (b, e)
        };
        let ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
        unsafe { mem::write(base, &kept) };
        let same_pages = unsafe { std::slice::from_raw_parts(a as usize as *const u8, 0x2000) == std::slice::from_raw_parts(b as usize as *const u8, 0x2000) };
        let rel = |v: Vec<[u32; 3]>, p: u32| v.into_iter().map(|[c, d, s]| [c.wrapping_sub(p), d, s.wrapping_sub(p)]).collect::<Vec<_>>();
        if t.0.wrapping_sub(a) != o.0.wrapping_sub(b) || t.1 != o.1 || rel(theirs.clone(), a) != rel(ours.clone(), b) || !same_pages {
            return Err(format!("{at:#x}: EAX, EDX the original {t:x?}, ours {o:x?}; the base saw {theirs:x?}, ours {ours:x?}; pages the same: {same_pages}"));
        }
    }
    Ok(SITES.len())
}

pub fn all() -> Vec<Replacement> {
    SITES.iter().map(|&(at, ..)| Replacement { name: "Ctor_BaseThenStores", at, starts: &[0x56, 0x8B, 0xF1, 0xE8], pop: 0, handler: ctor_h, check: Some(check), eax: false }).collect()
}
