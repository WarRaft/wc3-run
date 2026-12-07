//! Game.dll's calls of a static object's method (`tools/wrappers.py`, the
//! pools' `atexit` destructors: 2150): `push` constants, `call K` (`mov
//! eax, C; ret`: the object's base), `add eax, d; mov ecx, eax; call Y;
//! ret`. Ours calls Y on C + d with the constants (EDX as it came: K
//! leaves it); EAX Y's. The object, method and arguments in
//! `wrappers_sites.rs`, read from the DLL's code.

use super::Replacement;
use super::wrappers_sites::SITES;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

fn wrap_h(c: &mut Call) -> u64 {
    let Ok(k) = SITES.binary_search_by_key(&super::site(), |s| s.0) else { return (c.edx as u64) << 32 };
    let (_, this, method, args) = SITES[k];
    let edx = c.edx;
    let eax = hook::call_fast(c.cpu, method, this, edx, args);
    eax as u64 | (edx as u64) << 32
}

/// The bytes of arguments a function pops: its first `ret`'s (decoded
/// from its start), or None.
fn pops(f: u32) -> Option<u16> {
    use iced_x86::{Decoder, DecoderOptions, Mnemonic};
    let code = unsafe { std::slice::from_raw_parts(f as usize as *const u8, 0x1000) };
    let mut d = Decoder::with_ip(32, code, f as u64, DecoderOptions::NONE);
    for _ in 0..1000 {
        let i = d.decode();
        if i.is_invalid() {
            return None;
        }
        if i.mnemonic() == Mnemonic::Ret {
            return Some(if i.op_count() == 1 { i.immediate16() } else { 0 });
        }
    }
    None
}

thread_local! {
    /// What a method's stand-in saw: ECX, EDX, its arguments.
    static SEEN: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(Vec::new()) };
    static ARGS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn seen_h(c: &mut Call) -> u64 {
    let mut v = vec![c.ecx, c.edx];
    v.extend((0..ARGS.get()).map(|i| c.arg(i)));
    SEEN.with(|s| s.borrow_mut().push(v));
    0x5EE0_0001
}

/// Each site, the original against ours: the method's first bytes a
/// jump to a stand-in of its pops (put back after; the objects are the
/// game's own) that notes ECX, EDX and the arguments; those and EAX
/// compared.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let mut thunks = std::collections::HashMap::new();
    for &(at, this, method, args) in SITES {
        let Some(pop) = pops(method) else { return Err(format!("{at:#x}: no ret in {method:#x}")) };
        if pop as usize != 4 * args.len() {
            return Err(format!("{at:#x}: {method:#x} pops {pop}, {} pushed", 4 * args.len()));
        }
        let stand = match thunks.get(&pop) {
            Some(&t) => t,
            None => {
                let t = cpu.thunk(pop, std::sync::Arc::new(seen_h)).map_err(|e| e.to_string())?;
                thunks.insert(pop, t);
                t
            }
        };
        ARGS.set(pop as u32 / 4);
        let mut kept = [0u8; 5];
        let mut j = [0xE9, 0, 0, 0, 0];
        j[1..].copy_from_slice(&stand.wrapping_sub(method + 5).to_le_bytes());
        unsafe {
            kept.copy_from_slice(std::slice::from_raw_parts(method as usize as *const u8, 5));
            mem::write(method, &j);
        }
        let edx = 0x0ED0_0000 ^ at;
        let r = hook::Regs32 { ecx: 0x0EC0_0000, edx, ..Default::default() };
        let t = hook::call_regs(cpu, at, r, &[]);
        let theirs = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
        let o = hook::call_fast(cpu, method, this, edx, args);
        let ours = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
        unsafe { mem::write(method, &kept) };
        if t != o || theirs != ours {
            return Err(format!("{at:#x}: EAX the original {t:#x}, ours {o:#x}; the method saw {theirs:x?}, ours {ours:x?}"));
        }
    }
    Ok(SITES.len())
}

pub fn all() -> Vec<Replacement> {
    SITES.iter().map(|&(at, ..)| Replacement { name: "Wrap_StaticMethod", at, starts: &[], pop: 0, handler: wrap_h, check: Some(check), eax: false }).collect()
}
