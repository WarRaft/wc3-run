//! A field of an item's or a unit's data by its id: the id's Storm hash
//! (`leaves::fourcc_hash`), its node in the game's table of them
//! (`stpl::hash_find`: the hash and the id at +0x14), the field's word
//! (none: 0). Behind the natives IsItemIdPowerup, IsItemIdSellable,
//! IsItemIdPawnable, GetFoodMade, GetFoodUsed, GetUnitPointValueByType
//! (each `mov ecx, [esp+4]; jmp` here) and their other callers: 87 of the
//! same code but for the table and the field (`object_fields_sites.rs`,
//! by `tools/field-getters.py`), each site's read in its code.
//! `fastcall` (ECX the id); left as the original's: EAX the field, ECX
//! the id (its copy popped), EDX the hash lookup's.

use super::Replacement;
use super::object_fields_sites as sites;
use super::leaves::fourcc_hash;
use super::stpl::{hash_find, Rng};
use crate::cpu::{Call, Cpu};
use crate::hook;
use crate::mem;

fn rd(p: u32) -> u32 {
    unsafe { mem::read_u32(p) }
}

fn wr(p: u32, v: u32) {
    unsafe { mem::write_u32(p, v) };
}

/// The field at `off` of the data of `id` in `table` (the id put in guest
/// memory at `slot`: the hash and the key read through it, as the
/// original's local). (EAX, EDX).
pub fn field(table: u32, id: u32, off: u32, slot: u32) -> (u32, u32) {
    wr(slot, id);
    let h = fourcc_hash(slot).0;
    let (node, edx) = hash_find(table, h, Some(slot), 0);
    (if node != 0 { rd(node + off) } else { 0 }, edx)
}

/// The original's local: the 4 bytes below the return address (its
/// `push ecx`), free when called.
fn slot(c: &Call) -> u32 {
    c.esp - 4
}

/// A site's table (`mov ecx, table` at +0x11) and field (`mov eax,
/// [eax+off]` at +0x1e: a byte's or a word's displacement).
pub fn site_field(at: u32) -> (u32, u32) {
    let code = unsafe { mem::slice(at + 0x1E, 6) };
    let off = if code[1] == 0x40 { code[2] as u32 } else { u32::from_le_bytes([code[2], code[3], code[4], code[5]]) };
    (rd(at + 0x11), off)
}

fn field_h(c: &mut Call) -> u64 {
    let (table, off) = site_field(super::site());
    let (a, d) = field(table, c.ecx, off, slot(c));
    a as u64 | (d as u64) << 32
}

macro_rules! table {
    ($c:ident, $sites:expr) => {
        fn $c(cpu: &mut dyn Cpu) -> Result<usize, String> {
            // Each site of the table: its own field.
            let mut n = 0;
            for &at in $sites {
                let (table, off) = site_field(at);
                n += check(cpu, at, table, off)?;
            }
            Ok(n)
        }
    };
}

table!(check_items, sites::T6FAB4BCC);
table!(check_units, sites::T6FAB445C);
table!(check_4218, sites::T6FAB4218);

pub fn all() -> Vec<Replacement> {
    let mut v = Vec::new();
    for (name, sites, check) in [
        ("ItemData_Field", sites::T6FAB4BCC, check_items as fn(&mut dyn Cpu) -> Result<usize, String>),
        ("UnitData_Field", sites::T6FAB445C, check_units),
        ("Data4218_Field", sites::T6FAB4218, check_4218),
    ] {
        v.extend(sites.iter().map(|&at| Replacement {
            name,
            at,
            // push ecx; lea eax, [esp]; mov [esp], ecx; push eax; mov ecx, eax; call
            starts: &[0x51, 0x8D, 0x04, 0x24, 0x89, 0x0C, 0x24, 0x50, 0x8B, 0xC8, 0xE8],
            pop: 0,
            handler: field_h,
            check: Some(check),
            eax: false,
        }));
    }
    v
}

/// The game's table swapped for a made-up one for each input (its words
/// put back after): 8 buckets of a chain each of up to 3 nodes (0x200
/// bytes: the field far in), some of the ids asked, some not; the
/// original's EAX and ours compared (both only read).
fn check(cpu: &mut dyn Cpu, at: u32, table: u32, off: u32) -> Result<usize, String> {
    let page = mem::map(0, 0x4000, false).map_err(|e| e.to_string())?;
    let saved: Vec<u32> = (0..10).map(|k| rd(table + 4 * k)).collect();
    let mut rng = Rng(0x5EED_3000 ^ at as u64);
    let ids: Vec<u32> = (0..12).map(|_| 0x6800_0000 | rng.next() & 0x00FF_FFFF).collect();
    let n = 2_000;
    let mut r = Ok(n);
    let buckets = page;
    for i in 0..n {
        let mask = [0xFFFF_FFFF, 0, 3, 7, 7][rng.next() as usize % 5];
        wr(table + 0x1C, buckets);
        wr(table + 0x24, mask);
        // Chains: link offset 8 (next at +0xc); nodes 0x200 apart from 0x100.
        for b in 0..8 {
            wr(buckets + 12 * b, 8);
            wr(buckets + 12 * b + 8, 0);
        }
        for k in 0..24u32 {
            let node = page + 0x100 + 0x200 * k;
            let id = ids[rng.next() as usize % ids.len()];
            wr(page + 0x3FF8, id);
            let h = fourcc_hash(page + 0x3FF8).0;
            wr(node, h);
            wr(node + 0x14, if rng.next() % 4 == 0 { id ^ 1 } else { id });
            wr(node + off, rng.next());
            // Pushed on its bucket's chain (a node's next: the old head).
            let b = h & if mask == 0xFFFF_FFFF { 7 } else { mask };
            wr(node + 0xC, rd(buckets + 12 * b + 8));
            wr(buckets + 12 * b + 8, node);
        }
        let id = if rng.next() % 5 == 0 { rng.next() } else { ids[rng.next() as usize % ids.len()] };
        let t = hook::call_fast(cpu, at, id, 0, &[]);
        let o = field(table, id, off, page + 0x3FF0).0;
        if t != o {
            r = Err(format!("input {i}: id {id:#x}: the original {t:#x}, ours {o:#x}"));
            break;
        }
    }
    for (k, v) in saved.iter().enumerate() {
        wr(table + 4 * k as u32, *v);
    }
    mem::unmap(page);
    r
}
