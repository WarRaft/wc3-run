//! Game.dll's deletes into a static pool (`tools/pooldel.py`: 1075, a
//! class's `delete` of a pooled object): `obj->vtable[v](a)` (its
//! destructor; EDX its address, as the original's `call edx`), then
//! `Free(obj, p2, p1)` of the pool at C + d (`K`: `mov eax, C; ret`).
//! stdcall, the object on the stack; EAX, EDX Free's. The offsets,
//! arguments, pool and Free in `pooldel_sites.rs`, read from the DLL's
//! code.

use super::Replacement;
use super::pooldel_sites::SITES;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

fn delete(cpu: &mut dyn Cpu, at: u32, obj: u32, edx: u32, ebx: u32, edi: u32) -> (u32, u32) {
    let Ok(k) = SITES.binary_search_by_key(&at, |s| s.0) else { return (0, edx) };
    let (_, v, a, pool, free, p2, p1) = SITES[k];
    let f = rd(rd(obj).wrapping_add(v));
    let r = hook::Regs32 { ecx: obj, edx: f, ebx, esi: obj, edi };
    let (_, edx) = hook::call_regs_edx(cpu, f, r, &[a]);
    let r = hook::Regs32 { ecx: pool, edx, ebx, esi: obj, edi };
    hook::call_regs_edx(cpu, free, r, &[obj, p2, p1])
}

fn delete_h(c: &mut Call) -> u64 {
    let obj = c.arg(0);
    let (eax, edx) = delete(c.cpu, super::site(), obj, c.edx, c.ebx, c.edi);
    eax as u64 | (edx as u64) << 32
}

thread_local! {
    /// What the stand-ins saw: which (0 the destructor, 1 Free), ECX, EDX,
    /// the arguments.
    static SEEN: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn seen(which: u32, c: &mut Call, n: u32) -> u64 {
    let mut v = vec![which, c.ecx, c.edx];
    v.extend((0..n).map(|i| c.arg(i)));
    let k = SEEN.with(|s| {
        let mut s = s.borrow_mut();
        s.push(v);
        s.len() as u64
    });
    (0x5EE0_0000 + k) | (0x0ED0_0000 + k) << 32
}

/// Each site, the original against ours (EBX, EDI 0 for both): an object of a vtable whose
/// slot is a stand-in (pop 4), Free's first bytes a jump to another (pop
/// 12, put back after); what each saw (the object at the same address),
/// EAX and EDX compared.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let dtor = cpu.thunk(4, std::sync::Arc::new(|c: &mut Call| seen(0, c, 1))).map_err(|e| e.to_string())?;
    let stand = cpu.thunk(12, std::sync::Arc::new(|c: &mut Call| seen(1, c, 3))).map_err(|e| e.to_string())?;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let (obj, vt) = (page, page + 0x100);
    for &(at, v, ..) in SITES {
        let free = SITES[SITES.binary_search_by_key(&at, |s| s.0).unwrap()].4;
        unsafe {
            mem::write_u32(obj, vt);
            mem::write_u32(vt + v, dtor);
        }
        let mut kept = [0u8; 5];
        let mut j = [0xE9, 0, 0, 0, 0];
        j[1..].copy_from_slice(&stand.wrapping_sub(free + 5).to_le_bytes());
        unsafe {
            kept.copy_from_slice(std::slice::from_raw_parts(free as usize as *const u8, 5));
            mem::write(free, &j);
        }
        let edx = 0x0ED0_0000 ^ at;
        let r = hook::Regs32 { ecx: 0x0EC0_0000, edx, ..Default::default() };
        let t = hook::call_regs_edx(cpu, at, r, &[obj]);
        let theirs = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
        let o = delete(cpu, at, obj, edx, 0, 0);
        let ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
        unsafe { mem::write(free, &kept) };
        if t != o || theirs != ours {
            return Err(format!("{at:#x}: EAX, EDX the original {t:x?}, ours {o:x?}; the stand-ins saw {theirs:x?}, ours {ours:x?}"));
        }
    }
    Ok(SITES.len())
}

pub fn all() -> Vec<Replacement> {
    SITES
        .iter()
        .map(|&(at, ..)| Replacement { name: "Pool_Delete", at, starts: &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x8B, 0x06, 0x8B, 0x50], pop: 4, handler: delete_h, check: Some(check), eax: false })
        .collect()
}
