//! The units of a player put in a group (`GroupEnumUnitsOfPlayer`,
//! `GroupEnumUnitsOfType`): Game.dll 1.26a walks every unit of the map
//! (`Agents_Walk`, +0x46d0b0) and asks its callback (`Group_EnumUnit`,
//! +0x3e7610) of each, which holds the unit, finds it another player's and
//! lets it go. Blizzard.j's `GetUnitsOfTypeIdAll` does it for each of 16
//! players: 5 ms at once in Diablo III beta, most of it for units passed
//! over. Ours reads the type and the owner first, and gives the callback only the units
//! it would do something with, in the same order.
//!
//! `WC3RUN_ENUMERATE=0`: the game's; `=check`: the callback given each unit
//! passed over too, whether it does nothing with it.

use super::bones::rd;
use crate::cpu::{Call, Cpu};
use crate::hook;
use std::sync::atomic::{AtomicU64, Ordering};

/// ECX a class's node; EDX the callback; what it's given, the classes'
/// table, whether its children's too; pops 12.
const WALK: u32 = 0x6F46_D0B0;
const WALK_STARTS: [u8; 8] = [0x83, 0xEC, 0x08, 0x8B, 0x41, 0x6C, 0x85, 0xC0];
/// The callback (fastcall: the unit, the enumeration: +0x40 the type or -1,
/// +0x44 the player or -1, +0x48 the most wanted or 0, +0x4c how many so
/// far); 0 ends the walk.
const UNIT: u32 = 0x6F3E_7610;
/// The live objects by their ids: `[+0xc]` (and `[+0x2c]` with the high bit)
/// a row each, -2 one in use, then the object; of an agent (+0xc).
const OBJECTS: u32 = 0x6FAB_7788;
/// A unit's owner (its class's method +0xec): its +0x58.
const OWNER: u32 = 0x6F28_B1D0;
const AGENT: u32 = 0x2B61_676C;
/// A class's name's hash (ECX where the name is), its node (thiscall: the
/// table + 0xc; the hash, where the name is).
const HASH: u32 = 0x6F4C_8520;
const NODE: u32 = 0x6F00_1EC0;

/// Whether the callback would do something with `unit`: of the type and the
/// player asked for, or one whose owner isn't a unit's own.
fn wanted(unit: u32, to: u32) -> bool {
    let (kind, player) = (rd(to + 0x40), rd(to + 0x44));
    if kind != u32::MAX && kind != rd(unit + 0x30) {
        return false;
    }
    player == u32::MAX || rd(rd(unit) + 0xEC) != OWNER || player == rd(unit + 0x58)
}

/// The object of an id's two halves (+0x03fa30).
fn object(low: u32, high: u32) -> u32 {
    let table = rd(OBJECTS);
    let (rows, many) = if low >> 31 != 0 { (0x2C, 0x3C) } else { (0xC, 0x1C) };
    let i = low & 0x7FFF_FFFF;
    if i >= rd(table + many) {
        return 0;
    }
    let row = rd(table + rows) + 8 * i;
    if rd(row) != 0xFFFF_FFFE {
        return 0;
    }
    let o = rd(row + 4);
    if rd(o + 0x18) == high { o } else { 0 }
}

fn walk(c: &mut Call, original: u32, check: bool) -> u64 {
    let (class, callback) = (c.ecx, c.edx);
    let [to, classes, children] = [c.arg(0), c.arg(1), c.arg(2)];
    if callback != UNIT {
        return hook::call_fast(c.cpu, original, class, callback, &[to, classes, children]) as u64;
    }
    if rd(class + 0x6C) == 0 {
        return 0;
    }
    let mut at = rd(rd(class + 0x6C) + 0x58);
    while at != 0 {
        let unit = rd(at + 0x54);
        let id = if rd(at + 0x20) == 0 { object(rd(unit + 0xC), rd(unit + 0x10)) } else { 0 };
        if id != 0 && rd(id + 0xC) == AGENT && rd(id + 0x20) == 0 {
            let most = rd(to + 0x48);
            let full = most != 0 && rd(to + 0x4C) >= most;
            if full || wanted(unit, to) {
                if hook::call_fast(c.cpu, UNIT, unit, to, &[]) == 0 {
                    return 0;
                }
            } else if check {
                passed(c.cpu, unit, to);
            }
        }
        // (After the callback: a filter may take units away.)
        at = rd(at + 8);
    }
    if children == 0 {
        return 0;
    }
    let link = |v: u32| if v as i32 > 0 { v } else { 0 };
    let mut child = link(rd(class + 0x50));
    while child != 0 {
        let next = link(rd(rd(class + 0x48) + child + 4));
        if rd(child + 0x1C) == 0 {
            let name = crate::win::heap::alloc(4);
            unsafe { crate::mem::write_u32(name, rd(child + 0x18)) };
            let hash = hook::call_fast(c.cpu, HASH, name, 0, &[]);
            let node = hook::call_fast(c.cpu, NODE, classes + 0xC, 0, &[hash, name]);
            crate::win::heap::free(name);
            unsafe { crate::mem::write_u32(child + 0x1C, node) };
        }
        hook::call_fast(c.cpu, WALK, rd(child + 0x1C), callback, &[to, classes, children]);
        child = next;
    }
    0
}

/// A unit passed over given to the callback all the same: it goes on, and
/// nothing's other than it was.
fn passed(cpu: &mut dyn Cpu, unit: u32, to: u32) {
    static SEEN: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    let state = || [rd(unit + 4), rd(to + 0x4C), rd(to + 0x28)];
    let was = state();
    let r = hook::call_fast(cpu, UNIT, unit, to, &[]);
    if r != 1 || state() != was {
        let k = SEEN[1].fetch_add(1, Ordering::Relaxed);
        if k < 20 {
            log::warn!("enumerate: unit {unit:#x} passed over, the game's gives {r}: {was:x?} to {:x?}", state());
        }
    }
    let n = SEEN[0].fetch_add(1, Ordering::Relaxed) + 1;
    if n % 100_000 == 0 {
        log::info!("enumerate: {n} units passed over checked, {} differ", SEEN[1].load(Ordering::Relaxed));
    }
}

pub fn install(cpu: &mut dyn Cpu) {
    match std::env::var("WC3RUN_ENUMERATE").unwrap_or_default().as_str() {
        "0" => {}
        "check" => super::put_in(cpu, WALK, &WALK_STARTS, 12, |c, o| walk(c, o, true)),
        _ => super::put_in(cpu, WALK, &WALK_STARTS, 12, |c, o| walk(c, o, false)),
    }
}
