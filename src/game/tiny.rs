//! Game.dll's tiny functions of a few shapes, one handler for all
//! (`tools/tiny.py`: the shapes of `wc3-run inventory`, pure leaves whose
//! contract is clean): a constant returned (`mov eax, a; ret [n]`, 4595),
//! a constant stored at this (+b), a field set from an argument, a field
//! read, a field's address. Their numbers are in `tiny_sites.rs`, read from
//! the DLL's code (a replaced one's first bytes are a jump). Left: EAX as
//! the original's (a store's: 0, the original's the caller's, which no
//! caller reads: the contract), EDX as it came.

use super::Replacement;
use super::tiny_sites::SITES;
use crate::cpu::{Call, Cpu};
use crate::hook;
use crate::mem;

fn rd(p: u32) -> u32 {
    unsafe { mem::read_u32(p) }
}

fn wr(p: u32, v: u32) {
    unsafe { mem::write_u32(p, v) };
}

/// A tiny function run: (kind, a, b) on ECX this and the stack's
/// arguments (`arg(i)`). EAX.
pub fn run(kind: u8, a: u32, b: u32, this: u32, arg: impl Fn(u32) -> u32) -> u32 {
    match kind {
        0 => a,
        1 => {
            wr(this, a);
            0
        }
        2 => {
            wr(this.wrapping_add(b), a);
            0
        }
        3 => {
            let v = arg((a - 4) / 4);
            wr(this.wrapping_add(b), v);
            v
        }
        4 => rd(this.wrapping_add(b)),
        _ => this.wrapping_add(b),
    }
}

fn tiny_h(c: &mut Call) -> u64 {
    let at = super::site();
    let Ok(k) = SITES.binary_search_by_key(&at, |s| s.0) else { return (c.edx as u64) << 32 };
    let (_, kind, a, b, _) = SITES[k];
    run(kind, a, b, c.ecx, |i| c.arg(i)) as u64 | (c.edx as u64) << 32
}

/// Every site of a kind, the original against ours: constants by their
/// EAX; the rest on two copies of a page (this at its start, random
/// words), the words at this + b and EAX compared.
fn check(cpu: &mut dyn Cpu, kind: u8) -> Result<usize, String> {
    let sites: Vec<_> = SITES.iter().filter(|s| s.1 == kind).collect();
    let span = sites.iter().map(|s| s.3).max().unwrap_or(0) + 8;
    let size = (span + 0xFFF) & !0xFFF;
    let page = mem::map(0, 2 * size, false).map_err(|e| e.to_string())?;
    let (pa, pb) = (page, page + size);
    let mut seed = 0x5EED_4000u32 ^ kind as u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut r = Ok(sites.len());
    for &&(at, _, a, b, _) in &sites {
        let (old, arg) = (next(), next());
        wr(pa + b, old);
        wr(pb + b, old);
        let t = hook::call_fast(cpu, at, pa, 0, &[arg, arg, arg]);
        let o = run(kind, a, b, pb, |_| arg);
        let o = if kind == 5 { o - pb + pa } else { o };
        // A store's EAX is the caller's: not compared.
        let eax_same = matches!(kind, 1 | 2) || t == o;
        if !eax_same || rd(pa + b) != rd(pb + b) {
            r = Err(format!("{at:#x}: EAX the original {t:#x}, ours {o:#x}; the word the original {:#x}, ours {:#x}", rd(pa + b), rd(pb + b)));
            break;
        }
    }
    mem::unmap(page);
    r
}

fn check0(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, 0)
}
fn check1(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, 1)
}
fn check2(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, 2)
}
fn check3(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, 3)
}
fn check4(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, 4)
}
fn check5(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check(cpu, 5)
}

pub fn all() -> Vec<Replacement> {
    SITES
        .iter()
        .map(|&(at, kind, _, _, pop)| {
            let (name, starts, check): (&'static str, &'static [u8], fn(&mut dyn Cpu) -> Result<usize, String>) = match kind {
                0 => ("Tiny_Const", &[0xB8], check0),
                1 => ("Tiny_StoreConst", &[0xC7, 0x01], check1),
                2 => ("Tiny_StoreConstAt", &[0xC7], check2),
                3 => ("Tiny_Setter", &[0x8B, 0x44, 0x24], check3),
                4 => ("Tiny_Getter", &[0x8B, 0x81], check4),
                _ => ("Tiny_FieldAddress", &[0x8D, 0x81], check5),
            };
            Replacement { name, at, starts, pop, handler: tiny_h, check: Some(check), eax: false }
        })
        .collect()
}
