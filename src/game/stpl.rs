//! Storm's templates (`Storm\H\stpl.h`) as the game's code has them: the
//! compiler made a copy of each in every object that used it, so one
//! function of Rust replaces hundreds of the same code (`wc3-run
//! inventory`'s twins: the same instructions, the same offsets). The sites
//! are in `stpl_sites.rs`, from `inventory/game.dll/functions.tsv`.
//!
//! An intrusive doubly linked list, `TSList<T>` / `TSLink<T>`:
//!
//! - a link (in its object, at the list's offset) is `{prev: *TSLink,
//!   next}`; `next` is the next object (a pointer, > 0 as an int) or, at
//!   the end, the terminator's link complemented (`~link`, ≤ 0);
//! - a list is `{offset, terminator: TSLink}`: the link's offset in its
//!   objects, then the terminator (its `next` the first object);
//! - the next object's link: `next + (link - prev.next)` (the link's
//!   offset taken from the object the previous link names).
//!
//! Each step as the original's: memory read and written in its order (a
//! link written can be the one read next), and what it leaves in EAX and
//! EDX (the rest kept for the caller).

use super::Replacement;
use super::stpl_sites as sites;
use crate::cpu::{Call, Cpu};
use crate::hook;
use crate::mem;

fn rd(p: u32) -> u32 {
    unsafe { mem::read_u32(p) }
}

fn wr(p: u32, v: u32) {
    unsafe { mem::write_u32(p, v) };
}

/// `TSLink::Unlink` with the link's `prev` read (not 0): `eax` the link,
/// `edi` its prev. What's left: (EDX, ESI) as the original's registers
/// (`mov edx, [eax]; mov esi, [eax+4]` last).
fn unlink_known(link: u32, prev: u32) -> (u32, u32) {
    let next = rd(link + 4);
    let at = if next as i32 > 0 { next.wrapping_add(link.wrapping_sub(rd(prev + 4))) } else { !next };
    wr(at, prev);
    let p = rd(link);
    let n = rd(link + 4);
    wr(p.wrapping_add(4), n);
    wr(link, 0);
    wr(link + 4, 0);
    (p, n)
}

/// `TSList::UnlinkAll` (ECX the list): while the terminator's next is an
/// object, its link unlinked. A first link with no prev is never unlinked:
/// the original spins on it for ever (a list broken already), and so does
/// this. Left: EAX the last link (none: the caller's, unknown here: 0),
/// EDX the terminator's last next.
pub fn unlink_all(list: u32) -> (u32, u32) {
    let mut eax = 0;
    loop {
        let edx = rd(list + 8);
        if edx as i32 <= 0 {
            return (eax, edx);
        }
        eax = rd(list).wrapping_add(edx);
        let prev = rd(eax);
        if prev != 0 {
            unlink_known(eax, prev);
        }
    }
}

/// `TSList::Clear` (ECX the list): every object unlinked (`unlink_all`),
/// then the terminator's own link. Left: EAX the terminator; EDX its next
/// if it was linked, else the last next `unlink_all` read.
pub fn clear(list: u32) -> (u32, u32) {
    let (_, mut edx) = unlink_all(list);
    let term = list + 4;
    let prev = rd(term);
    if prev != 0 {
        edx = unlink_known(term, prev).1;
    }
    (term, edx)
}

fn clear_h(c: &mut Call) -> u64 {
    let (eax, edx) = clear(c.ecx);
    eax as u64 | (edx as u64) << 32
}

/// Two links of an object unlinked (ECX the object): its link at +0xc,
/// then its link at +4 (an object in two lists). Left: EAX this + 4; EDX
/// the second's next if it was linked, else the first's prev if it was,
/// else the caller's.
pub fn unlink_two(this: u32, edx_in: u32) -> (u32, u32) {
    let mut edx = edx_in;
    let a = this + 0xC;
    let prev = rd(a);
    if prev != 0 {
        edx = unlink_known(a, prev).0;
    }
    let b = this + 4;
    let prev = rd(b);
    if prev != 0 {
        // The second's registers: EDX next, ECX the prev's (`mov ecx, [eax];
        // mov edx, [eax+4]`).
        edx = unlink_known(b, prev).1;
    }
    (b, edx)
}

fn unlink_two_h(c: &mut Call) -> u64 {
    let (eax, edx) = unlink_two(c.ecx, c.edx);
    eax as u64 | (edx as u64) << 32
}

/// (this, n): n's highest power of two (0: 1); `max` or more: `max`, also
/// written to this + 0xc. A table's size asked (rounded down, capped).
pub fn pow2_capped(this: u32, n: u32, max: u32) -> u32 {
    if n >= max {
        wr(this + 0xC, max);
        return max;
    }
    let mut v = n;
    while v & v.wrapping_sub(1) != 0 {
        v &= v - 1;
    }
    if v == 0 { 1 } else { v }
}

fn pow2_21_h(c: &mut Call) -> u64 {
    pow2_capped(c.ecx, c.arg(0), 0x15) as u64 | (c.edx as u64) << 32
}

fn pow2_64_h(c: &mut Call) -> u64 {
    pow2_capped(c.ecx, c.arg(0), 0x40) as u64 | (c.edx as u64) << 32
}

// Checks: the original and ours on copies of the same memory (lists built
// in it: wild pointers would be read through), compared after, with EAX.

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }
}

const WORDS: u32 = 0x100;

/// A list at `base + list` of `count` objects of 0x20 bytes at `base +
/// 0x100 + 0x20 * k` (in a random order), its links at `offset`; the
/// objects' other words left as they are.
fn build_list(base: u32, list: u32, offset: u32, objects: &[u32]) {
    let l = base + list;
    wr(l, offset);
    let term = l + 4;
    let link = |o: u32| base + o + offset;
    let mut prev = term;
    for (k, &o) in objects.iter().enumerate() {
        wr(link(o), prev);
        wr(prev + 4, base + o);
        prev = link(o);
        if k + 1 == objects.len() {
            wr(link(o) + 4, !term);
        }
    }
    wr(term, prev);
    if objects.is_empty() {
        wr(term + 4, !term);
    }
}

fn check_with(cpu: &mut dyn Cpu, seed: u64, n: usize, mut setup: impl FnMut(&mut Rng, u32) -> Vec<u32>, mut theirs: impl FnMut(&mut dyn Cpu, u32, &[u32]) -> u32, ours: impl Fn(u32, &[u32]) -> u32) -> Result<usize, String> {
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let (a, b) = (page, page + 0x1000);
    let mut rng = Rng(seed);
    let mut r = Ok(n);
    for i in 0..n {
        for w in 0..WORDS {
            let mut v = rng.next();
            // Never like a pointer into either copy (moved, or moved back).
            if (page..page + 0x2000).contains(&v) || (page..page + 0x2000).contains(&!v) {
                v ^= 0x8000_0000;
            }
            wr(a + 4 * w, v);
        }
        let args = setup(&mut rng, a);
        let rebased: Vec<u32> = args.iter().map(|x| x - a + b).collect();
        // The same memory at b, its pointers into a moved to b.
        for w in 0..WORDS {
            let v = rd(a + 4 * w);
            wr(b + 4 * w, if (a..a + 0x400).contains(&v) { v - a + b } else if (a..a + 0x400).contains(&!v) { !(!v - a + b) } else { v });
        }
        let t = theirs(cpu, a, &args);
        let o = ours(b, &rebased);
        let back = |v: u32| if (b..b + 0x400).contains(&v) { v - b + a } else if (b..b + 0x400).contains(&!v) { !(!v - b + a) } else { v };
        let tw: Vec<u32> = (0..WORDS).map(|w| rd(a + 4 * w)).collect();
        let ow: Vec<u32> = (0..WORDS).map(|w| back(rd(b + 4 * w))).collect();
        if tw != ow || t != back(o) {
            let w = (0..WORDS as usize).find(|&w| tw[w] != ow[w]);
            r = Err(match w {
                Some(w) => format!("input {i}: word {w:#x} the original {:#010x}, ours {:#010x}", tw[w], ow[w]),
                None => format!("input {i}: EAX the original {t:#010x}, ours {:#010x}", back(o)),
            });
            break;
        }
    }
    mem::unmap(page);
    r
}

/// Objects for a list: `count` of the eight slots at 0x100.., shuffled.
fn objects(rng: &mut Rng, count: u32) -> Vec<u32> {
    let mut o: Vec<u32> = (0..8).map(|k| 0x100 + 0x20 * k).collect();
    for k in (1..o.len()).rev() {
        o.swap(k, rng.next() as usize % (k + 1));
    }
    o.truncate(count as usize);
    o
}

fn check_clear(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::CLEAR[0];
    check_with(
        cpu,
        0x5EED_0001_2345_6789,
        100_000,
        |rng, base| {
            let n = rng.next() % 9;
            let offset = 4 * (rng.next() % 6);
            let objs = objects(rng, n);
            build_list(base, 0x40, offset, &objs);
            vec![base + 0x40]
        },
        |cpu, _, args| hook::call_this(cpu, at, args[0]),
        |_, args| clear(args[0]).0,
    )
}

fn check_unlink_two(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let at = sites::UNLINK_TWO[0];
    check_with(
        cpu,
        0x5EED_0002_2345_6789,
        100_000,
        |rng, base| {
            // Two lists through the same objects (links at +4 and +0xc),
            // the object unlinked one of theirs, either link maybe unlinked
            // already (prev 0).
            let n = 1 + rng.next() % 8;
            let objs = objects(rng, n);
            build_list(base, 0x40, 4, &objs);
            let mut other = objs.clone();
            for k in (1..other.len()).rev() {
                other.swap(k, rng.next() as usize % (k + 1));
            }
            build_list(base, 0x60, 0xC, &other);
            let this = base + objs[rng.next() as usize % objs.len()];
            for off in [4, 0xC] {
                if rng.next() % 4 == 0 {
                    wr(this + off, 0);
                }
            }
            vec![this]
        },
        |cpu, _, args| hook::call_this(cpu, at, args[0]),
        |_, args| unlink_two(args[0], 0).0,
    )
}

fn check_pow2(cpu: &mut dyn Cpu, at: u32, max: u32, seed: u64) -> Result<usize, String> {
    let n = std::cell::Cell::new(0);
    check_with(
        cpu,
        seed,
        100_000,
        |rng, base| {
            n.set(match rng.next() % 4 {
                0 => rng.next(),
                1 => rng.next() % (2 * max),
                2 => max,
                _ => rng.next() % 4,
            });
            vec![base + 0x80]
        },
        |cpu, _, args| hook::call_fast(cpu, at, args[0], 0, &[n.get()]),
        |_, args| pow2_capped(args[0], n.get(), max),
    )
}

fn check_pow2_21(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2(cpu, sites::POW2_21[0], 0x15, 0x5EED_0003_2345_6789)
}

fn check_pow2_64(cpu: &mut dyn Cpu) -> Result<usize, String> {
    check_pow2(cpu, sites::POW2_64[0], 0x40, 0x5EED_0004_2345_6789)
}

/// A family: one name, its sites, one check (run once a name: on the
/// first, the others the same code; each shadowed under WC3RUN_SHADOW).
fn family(name: &'static str, sites: &[u32], starts: &'static [u8], pop: u16, handler: fn(&mut Call) -> u64, check: fn(&mut dyn Cpu) -> Result<usize, String>) -> Vec<Replacement> {
    sites.iter().map(|&at| Replacement { name, at, starts, pop, handler, check: Some(check), eax: false }).collect()
}

pub fn all() -> Vec<Replacement> {
    let mut v = Vec::new();
    // TSList_UnlinkAll (`unlink_all`) isn't put in: its loop jumps back to
    // +2, into the jump a switch puts at its start (`hook::trampoline`
    // refuses it). Its callers' copies (`TSList::Clear`, 473) are the way.
    // push esi; mov esi, ecx; call (an UnlinkAll's copy: the sites checked)
    v.extend(family("TSList_Clear", sites::CLEAR, &[0x56, 0x8B, 0xF1, 0xE8], 0, clear_h, check_clear));
    // push esi; lea eax, [ecx+0xc]; push edi; mov edi, [eax]
    v.extend(family("TSLink_UnlinkTwo", sites::UNLINK_TWO, &[0x56, 0x8D, 0x41, 0x0C, 0x57, 0x8B, 0x38], 0, unlink_two_h, check_unlink_two));
    // mov eax, [esp+4]; cmp eax, 0x15
    v.extend(family("Pow2Capped21", sites::POW2_21, &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x15], 4, pow2_21_h, check_pow2_21));
    // mov eax, [esp+4]; cmp eax, 0x40
    v.extend(family("Pow2Capped64", sites::POW2_64, &[0x8B, 0x44, 0x24, 0x04, 0x83, 0xF8, 0x40], 4, pow2_64_h, check_pow2_64));
    v
}
