//! Game.dll's unwind funclets (`tools/unwind.py`: what the C++ runtime
//! calls with a frame's EBP to destroy its locals as an exception passes):
//! `mov ecx, [ebp+d]` or `lea ecx, [ebp+d]`, `add ecx, k`, `jmp T` (kinds
//! 0, 1); `T(*(ebp+d2), *(ebp+d))`, cdecl (kind 2). Ours reads the frame
//! through the caller's EBP and calls T (the caller's EBX, ESI, EDI); EAX,
//! EDX T's. The sites in `unwind_sites.rs`, read from the DLL's code.

use super::Replacement;
use super::unwind_sites::SITES;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

/// One funclet on the frame `ebp`: T called, its (EAX, EDX).
fn run(cpu: &mut dyn Cpu, site: (u32, u8, u32, u32, u32, u32), ebp: u32, edx: u32, ebx: u32, esi: u32, edi: u32) -> (u32, u32) {
    let (_, kind, d, k, d2, t) = site;
    if kind == 2 {
        let (v1, v2) = (rd(ebp.wrapping_add(d)), rd(ebp.wrapping_add(d2)));
        return hook::call_regs_edx(cpu, t, hook::Regs32 { ecx: v2, edx, ebx, esi, edi }, &[v2, v1]);
    }
    let at = ebp.wrapping_add(d);
    let ecx = if kind == 0 { rd(at) } else { at }.wrapping_add(k);
    hook::call_regs_edx(cpu, t, hook::Regs32 { ecx, edx, ebx, esi, edi }, &[])
}

fn unwind_h(c: &mut Call) -> u64 {
    let Ok(k) = SITES.binary_search_by_key(&super::site(), |s| s.0) else { return (c.edx as u64) << 32 };
    let (eax, edx) = run(c.cpu, SITES[k], c.ebp, c.edx, c.ebx, c.esi, c.edi);
    eax as u64 | (edx as u64) << 32
}

thread_local! {
    /// What T's stand-in saw: ECX, EDX (and the two arguments, kind 2).
    static SEEN: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(Vec::new()) };
    static ARGS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn seen_h(c: &mut Call) -> u64 {
    let mut v = vec![c.ecx, c.edx];
    v.extend((0..ARGS.get()).map(|i| c.arg(i)));
    let n = SEEN.with(|s| {
        let mut s = s.borrow_mut();
        s.push(v);
        s.len() as u64
    });
    (0x5EE0_0000 + n) | (0x0ED0_0000 + n) << 32
}

/// Each site, the original against ours on a made-up frame (EBP in the
/// middle of 64 KB of random words): the original through a
/// trampoline that sets EBP, ECX and EDX (`push ebp ...; mov ebp, [D];
/// mov ecx, [D+4]; mov edx, [D+8]; call [D+12]; mov [D+16], edx; ...`),
/// T's first bytes a jump to a stand-in (once for all its sites, put back
/// after) that notes ECX, EDX and kind 2's arguments; those, EAX and EDX
/// compared.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let stand = cpu.thunk(0, std::sync::Arc::new(seen_h)).map_err(|e| e.to_string())?;
    let frame = mem::map(0, 0x10000, false).map_err(|e| e.to_string())?;
    let mut seed = 0x5EED_0D0Du32;
    for w in (0..0x10000).step_by(4) {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        unsafe { mem::write_u32(frame + w, seed) };
    }
    // Frames of up to 22 KB below EBP: 32 KB either side.
    let ebp = frame + 0x8000;
    let data = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let tramp = mem::map(0, 0x1000, true).map_err(|e| e.to_string())?;
    let mut c = vec![0x55, 0x53, 0x56, 0x57];
    for (op, o) in [(&[0x8B, 0x2D][..], 0u32), (&[0x8B, 0x0D], 4), (&[0x8B, 0x15], 8), (&[0xFF, 0x15], 12), (&[0x89, 0x15], 16)] {
        c.extend(op);
        c.extend((data + o).to_le_bytes());
    }
    c.extend([0x5F, 0x5E, 0x5B, 0x5D, 0xC3]);
    unsafe { mem::write(tramp, &c) };
    let mut by_t: Vec<&(u32, u8, u32, u32, u32, u32)> = SITES.iter().collect();
    by_t.sort_by_key(|s| (s.5, s.0));
    let mut i = 0;
    while i < by_t.len() {
        let t = by_t[i].5;
        let mut kept = [0u8; 5];
        let mut j = [0xE9, 0, 0, 0, 0];
        j[1..].copy_from_slice(&stand.wrapping_sub(t + 5).to_le_bytes());
        unsafe {
            kept.copy_from_slice(std::slice::from_raw_parts(t as usize as *const u8, 5));
            mem::write(t, &j);
        }
        let mut r = Ok(());
        while i < by_t.len() && by_t[i].5 == t {
            let site = *by_t[i];
            i += 1;
            ARGS.set(if site.1 == 2 { 2 } else { 0 });
            let (ecx, edx) = (0x0EC0_0000 ^ site.0, 0x0ED0_0000 ^ site.0);
            unsafe {
                for (o, v) in [(0, ebp), (4, ecx), (8, edx), (12, site.0), (16, 0)] {
                    mem::write_u32(data + o, v);
                }
            }
            let te = cpu.call(tramp, &[]);
            let theirs = (te, rd(data + 16), SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())));
            let (oe, od) = run(cpu, site, ebp, edx, 0, 0, 0);
            let ours = (oe, od, SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())));
            if theirs != ours {
                r = Err(format!("{:#x}: the original {theirs:x?}, ours {ours:x?}", site.0));
                break;
            }
        }
        unsafe { mem::write(t, &kept) };
        r?;
    }
    Ok(SITES.len())
}

pub fn all() -> Vec<Replacement> {
    SITES.iter().map(|&(at, ..)| Replacement { name: "Unwind_Funclet", at, starts: &[], pop: 0, handler: unwind_h, check: Some(check), eax: false }).collect()
}
