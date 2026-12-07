//! A class's number (`virtual int Kind()`-like, its argument unused): a
//! root `xor eax, eax; ret 4` (0), each subclass's `mov eax, [esp+4]; push
//! eax; call parent; add eax, N; ret 4`. One handler for all: the chain
//! walked in the site's code down to its root (the sites, by
//! `tools/class-chains.py`, every chain ending at one). EAX the number;
//! nothing else touched (the original's ECX, EDX as they came).

use super::Replacement;
use super::chains_sites as sites;
use crate::cpu::{Call, Cpu};
use crate::hook;
use crate::mem;

/// The number of the class whose function is at `at`: N added for each
/// link, 0 at a root. A root known by the list (its first bytes are a
/// switch's jump once replaced); a link's call (+5) and N (+0xc) are past
/// the jump.
pub fn number(mut at: u32) -> u32 {
    let mut n = 0u32;
    for _ in 0..64 {
        if sites::ROOTS.binary_search(&at).is_ok() {
            return n;
        }
        let b = unsafe { mem::slice(at, 16) };
        n = n.wrapping_add(b[12] as u32);
        at = at.wrapping_add(10).wrapping_add(i32::from_le_bytes([b[6], b[7], b[8], b[9]]) as u32);
    }
    n
}

fn number_h(c: &mut Call) -> u64 {
    number(super::site()) as u64 | (c.edx as u64) << 32
}

/// Every site's original against ours (each a constant: one call).
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let all: Vec<u32> = sites::ROOTS.iter().chain(sites::LINKS).copied().collect();
    for &at in &all {
        let t = hook::call_fast(cpu, at, 0, 0, &[0x1234_5678]);
        let o = number(at);
        if t != o {
            return Err(format!("{at:#x}: the original {t}, ours {o}"));
        }
    }
    Ok(all.len())
}

pub fn all() -> Vec<Replacement> {
    let root = sites::ROOTS.iter().map(|&at| Replacement { name: "Class_Root", at, starts: &[0x33, 0xC0, 0xC2, 0x04, 0x00], pop: 4, handler: number_h, check: Some(check), eax: false });
    // mov eax, [esp+4]; push eax; call
    let link = sites::LINKS.iter().map(|&at| Replacement { name: "Class_Number", at, starts: &[0x8B, 0x44, 0x24, 0x04, 0x50, 0xE8], pop: 4, handler: number_h, check: Some(check), eax: false });
    root.chain(link).collect()
}
