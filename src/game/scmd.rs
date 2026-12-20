//! Storm's SCmd.cpp (the command line's arguments) in Rust: SCmdGetString
//! (#474), SCmdGetBool (#472).
//!
//! The registered arguments are in two lists (TSLists of 12 bytes at
//! 0x15049470 and 0x1504947c, their first nodes at +8), each node { +4
//! the next (none: not above 0), +0xc the argument's id, +0x3c its string
//! (none: 0), or its number }.

use crate::cpu::{Call, Cpu};
use crate::mem;

const LISTS: [u32; 2] = [0x1504_9470, 0x1504_947C];
/// SStrCopy(to, from, max): ours, by its address.
const STR_COPY: u32 = 0x1503_3CE0;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write(at, &v.to_le_bytes()) }
}

/// `SCmdGetString(id, buffer, size)` (#474, 0x1500a9a0): the buffer's
/// first byte 0; no buffer or no size, Storm's error 0x57 and 0; else the
/// first node with this id in the lists (the first list first): its
/// string copied in (when it has one) and 1; none, 0.
pub fn get_string(cpu: &mut dyn Cpu, id: u32, buffer: u32, size: u32) -> u32 {
    if buffer != 0 {
        unsafe { mem::write(buffer, &[0]) };
    }
    if buffer == 0 || size == 0 {
        super::sfile::set_error(cpu, 0x57);
        return 0;
    }
    for list in LISTS {
        let mut node = rd(list + 8);
        while (node as i32) > 0 {
            if rd(node + 0xC) == id {
                let s = rd(node + 0x3C);
                if s != 0 {
                    cpu.call(STR_COPY, &[buffer, s, size]);
                }
                return 1;
            }
            node = rd(node + 4);
        }
    }
    0
}

fn get_string_h(c: &mut Call) -> u64 {
    let (id, buffer, size) = (c.arg(0), c.arg(1), c.arg(2));
    get_string(c.cpu, id, buffer, size) as u64
}

/// Storm's and ours from the same state: the game's lists as they are and
/// lists made up in a page (up to 6 nodes each, ids from a few so none,
/// one or both lists have it, strings of up to 40 characters or none),
/// ids of theirs and others, no buffer, sizes 0 to 48. What's returned,
/// the page (the buffer in it) and Storm's error the same.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(GET_STRING.name).ok_or("no original")?;
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let kept: Vec<u32> = LISTS.iter().flat_map(|&l| [rd(l), rd(l + 4), rd(l + 8)]).collect();
    let real: Vec<u32> = LISTS.iter().flat_map(|&l| {
        let mut ids = Vec::new();
        let mut node = rd(l + 8);
        while (node as i32) > 0 && ids.len() < 100 {
            ids.push(rd(node + 0xC));
            node = rd(node + 4);
        }
        ids
    }).collect();
    let ids = [0u32, 1, 2, 3, 0x10, u32::MAX];
    let mut fl = super::softfloat::Floats(0x5EED_0474_0000_0001);
    let n = 4000;
    let mut r = Ok(n);
    for i in 0..n {
        unsafe { mem::write(page, &[0xAA; 0x2000]) };
        let made = i % 4 != 0;
        if made {
            for (k, &list) in LISTS.iter().enumerate() {
                let len = fl.bits() % 7;
                let nodes: Vec<u32> = (0..len).map(|j| page + 0x100 + 0x400 * k as u32 + 0x80 * j).collect();
                for (j, &node) in nodes.iter().enumerate() {
                    wr(node + 4, nodes.get(j + 1).copied().unwrap_or(!(list + 4)));
                    wr(node + 0xC, ids[fl.bits() as usize % ids.len()]);
                    let s = if fl.bits() % 5 == 0 {
                        0
                    } else {
                        let at = node + 0x40;
                        let len = fl.bits() % 41;
                        let text: Vec<u8> = (0..len).map(|_| 0x20 + (fl.bits() % 0x5F) as u8).chain([0]).collect();
                        unsafe { mem::write(at, &text) };
                        at
                    };
                    wr(node + 0x3C, s);
                }
                wr(list + 8, nodes.first().copied().unwrap_or(!(list + 4)));
            }
        } else {
            for (k, &list) in LISTS.iter().enumerate() {
                wr(list + 8, kept[3 * k + 2]);
            }
        }
        let id = match fl.bits() % 4 {
            0 if !real.is_empty() => real[fl.bits() as usize % real.len()],
            1 => fl.bits(),
            _ => ids[fl.bits() as usize % ids.len()],
        };
        let buffer = if fl.bits() % 10 == 0 { 0 } else { page + 0x1800 + fl.bits() % 0x100 };
        let size = if fl.bits() % 10 == 0 { 0 } else { fl.bits() % 49 };
        let before: Vec<u8> = unsafe { mem::slice(page, 0x2000) }.to_vec();
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            unsafe { mem::write(page, &before) };
            super::sfile_error_set(0xDEAD);
            let v = if ours { get_string(cpu, id, buffer, size) } else { cpu.call(original, &[id, buffer, size]) };
            (v, super::sfile_error(), unsafe { mem::slice(page, 0x2000) }.to_vec())
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            let at = theirs.2.iter().zip(&ours.2).position(|(x, y)| x != y);
            r = Err(format!("case {i}: SCmdGetString({id:#x}, {buffer:#x}, {size}) on {} lists: Storm's {} error {:#x}, ours {} error {:#x}; the page differs at {at:x?}", if made { "made-up" } else { "the game's" }, theirs.0, theirs.1, ours.0, ours.1));
            break;
        }
    }
    for (k, &list) in LISTS.iter().enumerate() {
        for j in 0..3 {
            wr(list + 4 * j as u32, kept[3 * k + j]);
        }
    }
    mem::unmap(page);
    r
}

pub const GET_STRING: super::Replacement = super::Replacement {
    eax: false,
    name: "SCmdGetString",
    at: 0x1500_A9A0,
    starts: &[0x56, 0x8B, 0x74, 0x24, 0x0C, 0x83, 0xC8, 0xFF, 0x85, 0xF6, 0x57, 0x75],
    pop: 12,
    handler: get_string_h,
    check: Some(check),
};

/// SCmdGetNum's (0x1500a960): the first node with this id's +0x3c (the
/// first list first); none, 0.
fn get_num(id: u32) -> u32 {
    for list in LISTS {
        let mut node = rd(list + 8);
        while (node as i32) > 0 {
            if rd(node + 0xC) == id {
                return rd(node + 0x3C);
            }
            node = rd(node + 4);
        }
    }
    0
}

/// `SCmdGetBool(id)` (#472, 0x1500abf0): SCmdGetNum's not 0.
fn get_bool(c: &mut Call) -> u64 {
    (get_num(c.arg(0)) != 0) as u64
}

/// SCmdGetBool's: the game's lists as they are and made up (up to 6 nodes
/// each, ids from a few, words 0, 1, any), ids of theirs and others:
/// what's returned the same.
fn check_bool(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(GET_BOOL.name).ok_or("no original")?;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let kept: Vec<u32> = LISTS.iter().map(|&l| rd(l + 8)).collect();
    let real: Vec<u32> = LISTS.iter().flat_map(|&l| {
        let mut ids = Vec::new();
        let mut node = rd(l + 8);
        while (node as i32) > 0 && ids.len() < 100 {
            ids.push(rd(node + 0xC));
            node = rd(node + 4);
        }
        ids
    }).collect();
    let ids = [0u32, 1, 2, 3, 0x10, u32::MAX];
    let mut fl = super::softfloat::Floats(0x5EED_0472_0000_0001);
    let n = 4000;
    let mut r = Ok(n);
    for i in 0..n {
        let made = i % 4 != 0;
        for (k, &list) in LISTS.iter().enumerate() {
            if !made {
                wr(list + 8, kept[k]);
                continue;
            }
            let len = fl.bits() % 7;
            let nodes: Vec<u32> = (0..len).map(|j| page + 0x100 + 0x400 * k as u32 + 0x80 * j).collect();
            for (j, &node) in nodes.iter().enumerate() {
                wr(node + 4, nodes.get(j + 1).copied().unwrap_or(!(list + 4)));
                wr(node + 0xC, ids[fl.bits() as usize % ids.len()]);
                wr(node + 0x3C, [0, 1, fl.bits(), 0x8000_0000][fl.bits() as usize % 4]);
            }
            wr(list + 8, nodes.first().copied().unwrap_or(!(list + 4)));
        }
        let id = match fl.bits() % 4 {
            0 if !real.is_empty() => real[fl.bits() as usize % real.len()],
            1 => fl.bits(),
            _ => ids[fl.bits() as usize % ids.len()],
        };
        let theirs = cpu.call(original, &[id]);
        let ours = (get_num(id) != 0) as u32;
        if theirs != ours {
            r = Err(format!("SCmdGetBool case {i} ({id:#x}) on {} lists: Storm's {theirs}, ours {ours}", if made { "made-up" } else { "the game's" }));
            break;
        }
    }
    for (k, &list) in LISTS.iter().enumerate() {
        wr(list + 8, kept[k]);
    }
    mem::unmap(page);
    r
}

pub const GET_BOOL: super::Replacement = super::Replacement {
    eax: false,
    name: "SCmdGetBool",
    at: 0x1500_ABF0,
    starts: &[0x8B, 0x44, 0x24, 0x04, 0x50, 0xE8],
    pop: 4,
    handler: get_bool,
    check: Some(check_bool),
};
