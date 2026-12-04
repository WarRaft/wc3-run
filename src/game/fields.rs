//! A field's place in an object's list of fields, by its id (game.dll
//! 1.26a +0x6fa2d0, `thiscall`: the list; the id, by id or not; pops 8):
//! the list's count at +0x18, its entries at +0x1c (0x18 bytes each, the
//! id at +4); the first entry with the id, -1 if none. By name (the
//! second argument 0) the ids are made names and compared as text: left to
//! the original.
//!
//! The game looks fields up this way as a map's object data are read and
//! applied (a field at a time, the list gone through from its start):
//! about a million times in the loading of a big map (Last Guards: lists
//! of 3 to 971 fields, 360 million entries looked at), a third of the
//! loading's time emulated.

use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

const AT: u32 = 0x6F6F_A2D0;

/// The first entry of `list` with `id`: its index, or -1.
fn find(list: u32, id: u32) -> u32 {
    let (count, entries) = unsafe { (mem::read_u32(list + 0x18) as i32, mem::read_u32(list + 0x1C)) };
    (0..count.max(0) as u32).find(|&i| unsafe { mem::read_u32(entries + i * 0x18 + 4) } == id).unwrap_or(u32::MAX)
}

fn handler(c: &mut Call) -> u64 {
    let (id, by_id) = (c.arg(0), c.arg(1));
    if by_id != 0 {
        return find(c.ecx, id) as u64;
    }
    let original = super::original_of(FIND.name).expect("the original's way");
    hook::call_fast(c.cpu, original, c.ecx, 0, &[id, by_id]) as u64
}

/// The original and ours on lists of every size up to 300, ids there
/// (twice too: the first found) and not.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let list = mem::map(0, 0x10000, false).map_err(|e| e.to_string())?;
    let entries = list + 0x100;
    let mut n = 0;
    for count in 0..300u32 {
        unsafe {
            mem::write_u32(list + 0x18, count);
            mem::write_u32(list + 0x1C, entries);
            for i in 0..count {
                mem::write_u32(entries + i * 0x18 + 4, 0x4100_0000 + i % 200);
            }
        }
        for id in [0x4100_0000, 0x4100_0000 + count / 2, 0x4100_0000 + 199, 0x4100_0000 + count, 7] {
            let theirs = hook::call_fast(cpu, AT, list, 0, &[id, 1]);
            let ours = find(list, id);
            if theirs != ours {
                mem::unmap(list);
                return Err(format!("{count} entries, id {id:#x}: the original {theirs:#x}, ours {ours:#x}"));
            }
            n += 1;
        }
    }
    mem::unmap(list);
    Ok(n)
}

pub const FIND: Replacement = Replacement {
    eax: false,
    name: "Fields_Find",
    at: AT,
    starts: &[0x83, 0xEC, 0x18, 0xA1, 0x40, 0xE1, 0xAA, 0x6F],
    pop: 8,
    handler,
    check: Some(check),
};
