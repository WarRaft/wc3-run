//! Game.dll's tiny functions of a few shapes, one handler for all
//! (`tools/tiny.py`: the shapes of `wc3-run inventory`, pure leaves whose
//! contract is clean): a constant returned (`mov eax, a; ret [n]`, most of them),
//! a constant stored at this (+b), a field set from an argument, a field
//! read, a field's address. Their numbers are in `tiny_sites.rs`, read from
//! the DLL's code (a replaced one's first bytes are a jump). Left: EAX as
//! the original's (a store's: 0, the original's the caller's, which no
//! caller reads: the contract), EDX as it came. AL's, AX's and `or eax`'s
//! have the caller's EAX as the call gives it (`Call::eax`), not through
//! `hook::switchable_eax`: that one puts the return address in ECX, and
//! `mov ax, [ecx+n]` read the code there (until 2026-12-24).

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

/// A tiny function run: (kind, a, b) on ECX this, EDX as it came and the
/// stack's arguments (`arg(i)`). EAX and EDX.
pub fn run(kind: u8, a: u32, b: u32, this: u32, edx: u32, arg: impl Fn(u32) -> u32) -> (u32, u32) {
    let eax = match kind {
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
        5 => this.wrapping_add(b),
        6 => rd(a),
        7 => rd(a).wrapping_add(b),
        8 => {
            wr(a, this);
            0
        }
        9 => {
            let (p, v) = (arg(0), rd(a));
            wr(p, v);
            p
        }
        10 => {
            let v = rd(a) & b;
            wr(a, v);
            v
        }
        11 => {
            wr(a, b);
            0
        }
        14 => this,
        15 => rd(this.wrapping_add(b & 0xFFFF)) >> (b >> 16) & a,
        16 => !(rd(this.wrapping_add(b & 0xFFFF)) >> (b >> 16)) & a,
        17 => {
            let p = arg(0);
            wr(p, rd(this.wrapping_add(b)));
            p
        }
        18 => {
            let p = arg(0);
            let v = rd(p);
            wr(this.wrapping_add(b), v);
            return (p, v);
        }
        19 => arg((a - 4) / 4),
        20 => arg(0) & !0xFF | a,
        21 => arg(0) | a,
        22 => arg(0) & !0xFFFF | rd(this.wrapping_add(b)) & 0xFFFF,
        23 => (arg(0) == a) as u32,
        24 => (rd(this.wrapping_add(b)) != 0) as u32,
        25 => (rd(this.wrapping_add(b)) == 0) as u32,
        26 => ((rd(this.wrapping_add(b)) as i32) > 0) as u32,
        27 => {
            if this == 0 {
                0
            } else {
                rd(this.wrapping_add(b))
            }
        }
        28 => {
            let p = arg(0);
            wr(p, a);
            p
        }
        29 => rd(rd(this.wrapping_add(b)).wrapping_add(a)),
        _ => 0,
    };
    (eax, edx)
}

fn tiny_h(c: &mut Call) -> u64 {
    let at = super::site();
    let Ok(k) = SITES.binary_search_by_key(&at, |s| s.0) else { return (c.edx as u64) << 32 };
    let (_, kind, a, b, _) = SITES[k];
    // 20..22: EAX's other bits are the caller's (their argument 0).
    let (eax, edx) = run(kind, a, b, c.ecx, c.edx, |i| if matches!(kind, 20..=22) { c.eax } else { c.arg(i) });
    eax as u64 | (edx as u64) << 32
}

/// Every site of a kind, the original against ours: on two copies of a
/// page (this at its start, a pointer argument near its end, random
/// words), the words at this + b and at the pointer, EAX (a pointer's
/// moved back) and EDX compared; a global's from the same word, it put
/// back after.
fn check(cpu: &mut dyn Cpu, kind: u8) -> Result<usize, String> {
    let global = (6..=11).contains(&kind);
    let sites: Vec<_> = SITES.iter().filter(|s| s.1 == kind).collect();
    let span = if global { 8 } else { sites.iter().map(|s| s.3 & 0xFFFF).max().unwrap_or(0) + 8 };
    let size = (span + 16 + 0xFFF) & !0xFFF;
    let page = mem::map(0, 2 * size, false).map_err(|e| e.to_string())?;
    let (pa, pb) = (page, page + size);
    let slot = size - 8;
    let mut seed = 0x5EED_4000u32 ^ kind as u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        super::stpl::away(seed, page)
    };
    let regs = |ecx: u32, edx: u32| hook::Regs32 { ecx, edx, ..Default::default() };
    let mut thunks = std::collections::HashMap::new();
    let mut r = Ok(sites.len());
    for &&(at, _, a, b, pop) in &sites {
        let edx = next();
        if global {
            let keep = rd(a);
            let start = next();
            wr(pa, 0);
            if matches!(kind, 8 | 10 | 11) {
                wr(a, start);
            }
            let (t, te) = hook::call_regs_edx(cpu, at, regs(start, edx), &[pa]);
            let (ta, tp) = (rd(a), rd(pa));
            if matches!(kind, 8 | 10 | 11) {
                wr(a, start);
            }
            wr(pa, 0);
            let (o, oe) = run(kind, a, b, start, edx, |_| pa);
            let (oa, op) = (rd(a), rd(pa));
            wr(a, keep);
            // 8 and 11 leave the caller's EAX: not compared.
            if (!matches!(kind, 8 | 11) && t != o) || te != oe || ta != oa || tp != op {
                r = Err(format!("{at:#x}: EAX the original {t:#x}, ours {o:#x}; EDX {te:#x}, {oe:#x}; the global the original {ta:#x}, ours {oa:#x}"));
                break;
            }
            continue;
        }
        let off = b & 0xFFFF;
        let (mut old, at_slot, plain) = (next(), next(), next());
        // Comparisons: 0, 1, the sign, any.
        if matches!(kind, 24..=26) {
            old = [0, 1, 0x8000_0000, old][(old % 4) as usize];
        }
        for (p, v) in [(off, old), (slot, at_slot)] {
            wr(pa + p, v);
            wr(pb + p, v);
        }
        let pointer = matches!(kind, 17 | 18 | 28);
        let (arg_t, arg_o) = if pointer { (pa + slot, pb + slot) } else { (plain, plain) };
        // 29: a pointer at this + b, to a word at half the page + a.
        let half = size / 2;
        if kind == 29 {
            wr(pa + off, pa + half);
            wr(pb + off, pb + half);
            let v = next();
            wr(pa + half + a, v);
            wr(pb + half + a, v);
        }
        // 23: the argument the constant half the time.
        let arg_t = if kind == 23 && plain % 2 == 0 { a } else { arg_t };
        let arg_o = if kind == 23 && plain % 2 == 0 { a } else { arg_o };
        let (t, te, o, oe) = if matches!(kind, 20..=22) {
            // EAX's other bits the caller's: given in EAX, ours its first
            // argument.
            // Ours by a thunk, as the game calls it (EAX and this in their
            // registers); ECX compared too.
            let e = next();
            let ours = *thunks.entry(pop).or_insert(cpu.thunk(pop, std::sync::Arc::new(tiny_h)).map_err(|e| e.to_string())?);
            let (t, tc, te) = hook::call_regs_out(cpu, at, e, regs(pa, edx), &[arg_t, arg_t, arg_t]);
            super::SITE.set(at);
            let (o, oc, oe) = hook::call_regs_out(cpu, ours, e, regs(pb, edx), &[arg_o, arg_o, arg_o]);
            if tc - pa != oc - pb {
                r = Err(format!("{at:#x}: ECX the original {tc:#x} of {pa:#x}, ours {oc:#x} of {pb:#x}"));
                break;
            }
            (t, te, o, oe)
        } else {
            let (t, te) = hook::call_regs_edx(cpu, at, regs(pa, edx), &[arg_t, arg_t, arg_t]);
            let (o, oe) = run(kind, a, b, pb, edx, |_| arg_o);
            (t, te, o, oe)
        };
        // 27 on a null this too.
        if kind == 27 {
            let (z, _) = hook::call_regs_edx(cpu, at, regs(0, edx), &[]);
            if z != run(kind, a, b, 0, edx, |_| 0).0 {
                r = Err(format!("{at:#x}: on a null this the original {z:#x}"));
                break;
            }
        }
        // This or a pointer into the page returned: moved back.
        let o = if matches!(kind, 5 | 14 | 17 | 18 | 28) { o.wrapping_sub(pb).wrapping_add(pa) } else { o };
        // A store's EAX is the caller's (and nothing's): not compared.
        let eax_same = matches!(kind, 1 | 2 | 12) || t == o;
        let words = if kind == 29 { (rd(pa + off) - pa, rd(pb + off) - pb, rd(pa + slot), rd(pb + slot)) } else { (rd(pa + off), rd(pb + off), rd(pa + slot), rd(pb + slot)) };
        if !eax_same || te != oe || words.0 != words.1 || words.2 != words.3 {
            r = Err(format!("{at:#x}: EAX the original {t:#x}, ours {o:#x}; EDX {te:#x}, {oe:#x}; the words the original {:#x} {:#x}, ours {:#x} {:#x}", words.0, words.2, words.1, words.3));
            break;
        }
    }
    mem::unmap(page);
    r
}

macro_rules! checks {
    ($($f:ident $k:expr),*) => {
        $(fn $f(cpu: &mut dyn Cpu) -> Result<usize, String> {
            check(cpu, $k)
        })*
    };
}
checks!(check20 20, check21 21, check22 22, check23 23, check24 24, check25 25, check26 26, check27 27, check28 28, check29 29);
checks!(check0 0, check1 1, check2 2, check3 3, check4 4, check5 5, check6 6, check7 7, check8 8, check9 9, check10 10, check11 11, check12 12, check13 13, check14 14, check15 15, check16 16, check17 17, check18 18, check19 19);

pub fn all() -> Vec<Replacement> {
    SITES
        .iter()
        .map(|&(at, kind, _, _, pop)| {
            let (name, starts, check): (&'static str, &'static [u8], fn(&mut dyn Cpu) -> Result<usize, String>) = match kind {
                0 => ("Tiny_Const", &[0xB8], check0),
                1 => ("Tiny_StoreConst", &[0xC7, 0x01], check1),
                2 => ("Tiny_StoreConstAt", &[0xC7], check2),
                3 => ("Tiny_Setter", &[0x8B, 0x44, 0x24], check3),
                4 => ("Tiny_Getter", &[0x8B], check4),
                5 => ("Tiny_FieldAddress", &[0x8D], check5),
                6 => ("Tiny_Global", &[0xA1], check6),
                7 => ("Tiny_GlobalPlus", &[0xA1], check7),
                8 => ("Tiny_SetGlobal", &[0x89, 0x0D], check8),
                9 => ("Tiny_GlobalOut", &[0x8B, 0x44, 0x24, 0x04, 0x8B, 0x0D], check9),
                10 => ("Tiny_GlobalAnd", &[0xA1], check10),
                11 => ("Tiny_SetGlobalConst", &[0xC7, 0x05], check11),
                12 if pop == 0 => ("Tiny_Nothing", &[0xC3], check12),
                12 => ("Tiny_Nothing", &[0xC2], check12),
                13 => ("Tiny_Zero", &[0x33, 0xC0], check13),
                14 => ("Tiny_This", &[0x8B, 0xC1], check14),
                15 => ("Tiny_BitField", &[0x8B], check15),
                16 => ("Tiny_BitFieldNot", &[0x8B], check16),
                17 => ("Tiny_FieldOut", &[0x8B], check17),
                18 => ("Tiny_FieldIn", &[0x8B, 0x44, 0x24, 0x04, 0x8B, 0x10], check18),
                19 => ("Tiny_Arg", &[0x8B, 0x44, 0x24], check19),
                20 => ("Tiny_Al", &[], check20),
                21 => ("Tiny_OrEax", &[], check21),
                22 => ("Tiny_Ax", &[0x66, 0x8B, 0x41], check22),
                23 => ("Tiny_ArgIs", &[0x33, 0xC0], check23),
                24 => ("Tiny_FieldNonZero", &[0x33, 0xC0, 0x39], check24),
                25 => ("Tiny_FieldZero", &[0x33, 0xC0, 0x39], check25),
                26 => ("Tiny_FieldPositive", &[0x33, 0xC0, 0x39], check26),
                27 => ("Tiny_GetterOrNull", &[0x85, 0xC9, 0x75, 0x03], check27),
                28 => ("Tiny_StoreOut", &[0x8B, 0x44, 0x24, 0x04, 0xC7, 0x00], check28),
                _ => ("Tiny_Getter2", &[0x8B, 0x41], check29),
            };
            Replacement { name, at, starts, pop, handler: tiny_h, check: Some(check), eax: false }
        })
        .collect()
}
