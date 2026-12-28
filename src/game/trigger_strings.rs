//! A map's strings (`war3map.wts`) read in a time that grows with their
//! number, not with its square. The game's list of them (its entries 0x144
//! bytes, `CTriggerString`) grows by 8 at a time, everything copied to a
//! new place each time; and the file is read anew some ten times as a map
//! loads. Of a map with thousands of strings it was a quarter of the
//! loading.
//!
//! Game.dll's: a new entry (+0x708cc0, fastcall, ECX the list: +0 the room,
//! +4 how many, +8 the entries, +0xc how many the room grows by, 0: chosen,
//! at most 8). Ours: a full list grows by as many as it has. The entries
//! are the same; only the room past them is larger.

use crate::cpu::{Call, Cpu};
use crate::{hook, loader, mem};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

const NEW_ENTRY: u32 = 0x6F70_8CC0;
/// What the game grows by.
const LEAST: u32 = 8;

pub fn install(cpu: &mut dyn Cpu) {
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler = Arc::new(move |c: &mut Call| {
        let list = c.ecx;
        let (room, n) = unsafe { (mem::read_u32(list), mem::read_u32(list + 4)) };
        if n >= room && n >= 2 * LEAST {
            unsafe { mem::write_u32(list + 0xC, n.next_power_of_two()) };
        }
        hook::call_fast(c.cpu, o.load(Ordering::Relaxed), list, 0, &[]) as u64
    });
    match hook::switchable(cpu, NEW_ENTRY, 0, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::error!("trigger_strings: a new entry at {}: {e}", loader::describe(NEW_ENTRY)),
    }
}
