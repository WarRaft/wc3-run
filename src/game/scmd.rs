//! Storm's SCmd.cpp (the command line's arguments) in Rust: SCmdGetString
//! (#474), SCmdGetBool (#472), SCmdRegisterArgList (#476), SCmdRegisterArgument
//! (#477), SCmdProcess (#475),
//! SCmdProcessCommandLine (#479).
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

/// SCmdRegisterArgument (#477, stdcall, 8 words), SCmdProcess (#475,
/// stdcall, 4), GetCommandLineA's slot; whether a 0x1000000 argument is
/// registered (SCmdRegisterArgument sets it).
const REGISTER: u32 = 0x1500_A200;
const PROCESS_AT: u32 = 0x1500_AC10;
const GET_COMMAND_LINE: u32 = 0x1504_1158;
const ANY_KIND_1: u32 = 0x1504_BB00;

/// `SCmdRegisterArgList(list, count)` (#476, 0x1500aad0): no list,
/// Storm's error 0x57 and 0; else each of the `count` entries (16 bytes:
/// flags, id, name, the variable) registered in turn,
/// `SCmdRegisterArgument(flags, id, name, 0, 0, 1, -1, variable)`, the
/// first that fails ending it with 0; all, 1.
fn register_list(cpu: &mut dyn Cpu, list: u32, count: u32) -> u32 {
    if list == 0 {
        super::sfile::set_error(cpu, 0x57);
        return 0;
    }
    for i in 0..count {
        let e = list.wrapping_add(16 * i);
        if cpu.call(REGISTER, &[rd(e), rd(e + 4), rd(e + 8), 0, 0, 1, u32::MAX, rd(e + 12)]) == 0 {
            return 0;
        }
    }
    1
}

fn register_list_h(c: &mut Call) -> u64 {
    let (list, count) = (c.arg(0), c.arg(1));
    register_list(c.cpu, list, count) as u64
}

/// The lists as they are (each one's 12 bytes and its last link's 8) and
/// the flag, to put back after a check's registering.
fn lists_kept() -> Vec<(u32, Vec<u8>)> {
    let mut v: Vec<(u32, Vec<u8>)> = LISTS.iter().map(|&l| (l, unsafe { mem::slice(l, 12) }.to_vec())).collect();
    for &l in &LISTS {
        let last = rd(l + 4);
        if last != l + 4 && last != 0 {
            v.push((last, unsafe { mem::slice(last, 8) }.to_vec()));
        }
    }
    v.push((ANY_KIND_1, unsafe { mem::slice(ANY_KIND_1, 4) }.to_vec()));
    v
}

fn lists_back(kept: &[(u32, Vec<u8>)]) {
    for (at, b) in kept {
        unsafe { mem::write(*at, b) };
    }
}

/// What the lists hold: each node's words past its link (flags, id, name,
/// numbers, the variable; nodes made by SMemAlloc, their addresses left out).
fn lists_now() -> Vec<Vec<u8>> {
    let mut v = Vec::new();
    for list in LISTS {
        let mut node = rd(list + 8);
        while (node as i32) > 0 && v.len() < 400 {
            v.push(unsafe { mem::slice(node + 8, 0x38) }.to_vec());
            node = rd(node + 4);
        }
        v.push(Vec::new());
    }
    v
}

/// Storm's and ours from the same lists (the game's, put back before each
/// run): entries of flags from those SCmdRegisterArgument tells apart
/// (0x1000000, 0x2000000, 0x3000000, 0x10000, 0x20000, bit 0), ids,
/// names of 0 to 20 characters (16 and more refused) or none, variables;
/// counts 0 to all; no list. What's returned, Storm's error, the lists'
/// nodes and the flag the same.
fn check_register_list(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(REGISTER_LIST.name).ok_or("no original")?;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let kept = lists_kept();
    let flags = [0u32, 1, 0x100_0000, 0x200_0000, 0x300_0000, 0x1_0000, 0x2_0000, 0x100_0001, 0x200_0001, 0x1_0001];
    let mut fl = super::softfloat::Floats(0x5EED_0476_0000_0001);
    let n = 3000;
    let mut r = Ok(n);
    for i in 0..n {
        unsafe { mem::write(page, &[0; 0x1000]) };
        let len = fl.bits() % 7;
        for j in 0..len {
            let e = page + 16 * j;
            let name = if fl.bits() % 6 == 0 {
                0
            } else {
                let at = page + 0x200 + 0x20 * j;
                let k = if fl.bits() % 3 == 0 { fl.bits() % 21 } else { fl.bits() % 12 };
                let text: Vec<u8> = (0..k).map(|_| b'a' + (fl.bits() % 26) as u8).chain([0]).collect();
                unsafe { mem::write(at, &text) };
                at
            };
            let var = [0, page + 0xF00, 4, fl.bits()][fl.bits() as usize % 4];
            for (k, w) in [flags[fl.bits() as usize % flags.len()], fl.bits() % 8, name, var].into_iter().enumerate() {
                wr(e + 4 * k as u32, w);
            }
        }
        let list = if fl.bits() % 10 == 0 { 0 } else { page };
        let count = if len == 0 { 0 } else { fl.bits() % (len + 1) };
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            lists_back(&kept);
            super::sfile_error_set(0xDEAD);
            let v = if ours { register_list(cpu, list, count) } else { cpu.call(original, &[list, count]) };
            (v, super::sfile_error(), rd(ANY_KIND_1), lists_now())
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            let at = theirs.3.iter().zip(&ours.3).position(|(x, y)| x != y);
            r = Err(format!("SCmdRegisterArgList case {i} ({count} of {len}, list {list:#x}): Storm's {} error {:#x} flag {}, ours {} error {:#x} flag {}; the nodes differ at {at:?}", theirs.0, theirs.1, theirs.2, ours.0, ours.1, ours.2));
            break;
        }
    }
    lists_back(&kept);
    mem::unmap(page);
    r
}

pub const REGISTER_LIST: super::Replacement = super::Replacement {
    eax: false,
    name: "SCmdRegisterArgList",
    at: 0x1500_AAD0,
    starts: &[0x56, 0x8B, 0x74, 0x24, 0x08, 0x85, 0xF6, 0x75, 0x0D],
    pop: 8,
    handler: register_list_h,
    check: Some(check_register_list),
};

/// `SCmdProcessCommandLine(a, b)` (#479, 0x1500ad30): the process's
/// command line (GetCommandLineA) given to SCmdProcess, its first word
/// (the program) skipped: `SCmdProcess(line, 1, a, b)`.
fn process_command_line(cpu: &mut dyn Cpu, a: u32, b: u32) -> u32 {
    let slot = rd(GET_COMMAND_LINE);
    let line = cpu.call(slot, &[]);
    cpu.call(PROCESS_AT, &[line, 1, a, b])
}

fn process_command_line_h(c: &mut Call) -> u64 {
    let (a, b) = (c.arg(0), c.arg(1));
    process_command_line(c.cpu, a, b) as u64
}

/// Storm's and ours on the lists made empty (no argument's callback
/// called again; the game's put back after): the line's words all
/// unknown, none shown (`b` 0). What's returned, Storm's error and the
/// lists the same.
fn check_process_command_line(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(PROCESS_COMMAND_LINE.name).ok_or("no original")?;
    let kept = lists_kept();
    let mut r = Ok(0);
    for i in 0..4 {
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            lists_back(&kept);
            for &l in &LISTS {
                wr(l + 4, l + 4);
                wr(l + 8, !(l + 4));
            }
            super::sfile_error_set(0xDEAD);
            let v = if ours { process_command_line(cpu, 0, 0) } else { cpu.call(original, &[0, 0]) };
            (v, super::sfile_error(), lists_now())
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            r = Err(format!("SCmdProcessCommandLine case {i}: Storm's {} error {:#x}, ours {} error {:#x}", theirs.0, theirs.1, ours.0, ours.1));
            break;
        }
        r = Ok(i + 1);
    }
    lists_back(&kept);
    r
}

pub const PROCESS_COMMAND_LINE: super::Replacement = super::Replacement {
    eax: false,
    name: "SCmdProcessCommandLine",
    at: 0x1500_AD30,
    starts: &[0x8B, 0x44, 0x24, 0x08, 0x8B, 0x4C, 0x24, 0x04, 0x50, 0x51, 0x6A, 0x01, 0xFF, 0x15],
    pop: 8,
    handler: process_command_line_h,
    check: Some(check_process_command_line),
};

/// Storm's own (by their addresses, ours): SStrLen, SStrTokenize, SStrPack,
/// SMemAlloc, SMemFree, StormGetInstance; the C library's and the
/// system's through Storm's imports: strncmp, _strnicmp, strtol, strtoul,
/// strstr, wsprintfA, LoadStringA, CreateFileA, GetFileSize, ReadFile,
/// CloseHandle.
const STR_LEN: u32 = 0x1503_3E50;
const STR_TOKENIZE: u32 = 0x1503_4290;
const STR_PACK: u32 = 0x1503_3F20;
const ALLOC: u32 = 0x1502_5F30;
const FREE: u32 = 0x1502_4880;
const GET_INSTANCE: u32 = 0x1503_5900;
const STRNCMP: u32 = 0x1504_12A4;
const STRNICMP: u32 = 0x1504_12A8;
const STRTOL: u32 = 0x1504_12B0;
const STRTOUL: u32 = 0x1504_12B4;
const STRSTR: u32 = 0x1504_12AC;
const WSPRINTF: u32 = 0x1504_13E8;
const LOAD_STRING: u32 = 0x1504_13EC;
const CREATE_FILE: u32 = 0x1504_114C;
const GET_FILE_SIZE: u32 = 0x1504_1154;
const READ_FILE: u32 = 0x1504_1150;
const CLOSE_HANDLE: u32 = 0x1504_1138;
/// SMemAlloc's names: a node's class (TSLink's), "..\SCmd.cpp".
const NODE_NAME: u32 = 0x1504_9460;
const SCMD_CPP: u32 = 0x1504_1F9C;
/// "" ; " ,;\"\t\n\r\x1a" (the words' separators); "-/" (a switch's
/// start); "=:" (after a switch's name); "%s"; "\n"; the three messages
/// (invalid argument, the syntax, a response file not opened).
const EMPTY: u32 = 0x1504_15FF;
const SEPARATORS: u32 = 0x1504_1FB4;
const SWITCHES: &[u8] = b"-/";
const AFTER_NAME: &[u8] = b"=:";
const PERCENT_S: u32 = 0x1504_15F4;
const NEW_LINE: u32 = 0x1504_1FA8;
const MESSAGES: u32 = 0x1504_1F90;

fn import(cpu: &mut dyn Cpu, slot: u32, args: &[u32]) -> u32 {
    cpu.call(rd(slot), args)
}

fn str_len(cpu: &mut dyn Cpu, s: u32) -> u32 {
    cpu.call(STR_LEN, &[s])
}

fn byte(at: u32) -> u8 {
    unsafe { mem::slice(at, 1)[0] }
}

/// The first node of a list (its first link, 0 when it's the end).
fn first(list: u32) -> u32 {
    let n = rd(list + 8);
    if (n as i32) > 0 { n } else { 0 }
}

fn next(node: u32) -> u32 {
    let n = rd(node + 4);
    if (n as i32) > 0 { n } else { 0 }
}

/// `SCmdRegisterArgument(flags, id, name, variable, size, set, mask,
/// callback)` (#477, 0x1500a200): refused (Storm's error 0x57, 0) for a
/// name of 16 characters or more, a size without a variable, a required
/// one (kind 0x2000000) after an optional one (0x1000000), a switch (kind
/// 0) without a name, a flag's (type 0) variable not of 4 bytes. Else a
/// node (0x40 bytes, SMemAlloc's flags 8) last in its list (switches the
/// second, 0x1504947c; the rest the first): +8 flags, +0xc id, +0x10 the
/// name (at most 15), +0x20 its length, +0x24 set, +0x28 mask, +0x2c the
/// variable, +0x30 its size, +0x34 the callback, +0x3c the value (a flag
/// switch with flags & 1: set, else 0); an optional one noted (0x1504bb00).
fn register_argument(cpu: &mut dyn Cpu, a: [u32; 8]) -> u32 {
    let (flags, id, name, variable, size, set, mask, callback) = (a[0], a[1], if a[2] == 0 { EMPTY } else { a[2] }, a[3], a[4], a[5], a[6], a[7]);
    let len = str_len(cpu, name);
    let kind = flags & 0x300_0000;
    let ty = flags & 0x3_0000;
    let ok = (len as i32) < 0x10
        && !(size != 0 && variable == 0)
        && !(kind == 0x200_0000 && rd(ANY_KIND_1) != 0)
        && !(kind == 0 && (len as i32) <= 0)
        && !(ty == 0 && variable != 0 && size != 4);
    if !ok {
        super::sfile::set_error(cpu, 0x57);
        return 0;
    }
    let node = cpu.call(ALLOC, &[0x40, NODE_NAME, (-2i32) as u32, 8]);
    let list = if kind == 0 { LISTS[1] } else { LISTS[0] };
    // (None made: Storm links the list's own head; as it does.)
    let link = if node != 0 {
        wr(node, 0);
        wr(node + 4, 0);
        node
    } else {
        list + 4
    };
    link_last(list, link, node);
    cpu.call(STR_COPY, &[node + 0x10, name, 0x10]);
    for (k, v) in [(0xC, id), (0x20, len), (0x2C, variable), (0x30, size), (0x28, mask), (8, flags), (0x24, set), (0x34, callback)] {
        wr(node + k, v);
    }
    wr(node + 0x3C, if ty == 0 && flags & 1 != 0 { set } else { 0 });
    if kind == 0x100_0000 {
        wr(ANY_KIND_1, 1);
    }
    1
}

/// TSList's link to its end (Storm's inlined): `link` out of where it is
/// (when it's in one), then before the list's head (`list + 4`), its node
/// `node` (0: none) the one the last link now goes to.
fn link_last(list: u32, link: u32, node: u32) {
    let head = list + 4;
    let prev = rd(link);
    if prev != 0 {
        let nx = rd(link + 4);
        let to = if (nx as i32) > 0 { nx.wrapping_add(link.wrapping_sub(rd(prev + 4))) } else { !nx };
        wr(to, prev);
        wr(prev + 4, rd(link + 4));
        wr(link, 0);
        wr(link + 4, 0);
    }
    let last = rd(head);
    wr(link, last);
    wr(link + 4, rd(last + 4));
    wr(last + 4, node);
    wr(head, link);
}

fn register_argument_h(c: &mut Call) -> u64 {
    let a: [u32; 8] = std::array::from_fn(|i| c.arg(i as u32));
    register_argument(c.cpu, a) as u64
}

/// SCmdProcess's state while it reads (on Storm's stack): the switch
/// waiting for its value (+0), its name as matched (+4, 16 bytes), the
/// length matched (+0x14).
struct Pending {
    at: u32,
}

impl Pending {
    fn node(&self) -> u32 {
        rd(self.at)
    }
}

/// An error given to the caller's function (0x15009f50): 0x6e (a response
/// file not opened, message 0x5203, else "Unable to open response file:
/// %s"), 0x85100065 (0x5201, "Invalid argument: %s"), 0x8510006d (0x5202,
/// "The syntax of the command is incorrect."), others none. The message
/// (Storm's resource, else its own) with the word put in when it has %s,
/// then "\n" when it isn't empty; Storm's error set; `report({code,
/// word, message})`.
fn report(cpu: &mut dyn Cpu, code: u32, word: u32, report: u32) {
    let (k, id) = match code {
        0x6E => (2, 0x5203),
        0x8510_0065 => (0, 0x5201),
        0x8510_006D => (1, 0x5202),
        _ => return,
    };
    // (Storm's message has 256 bytes: a message of 256 characters or more
    // runs over it onto its stack's cookie, and the process ends when it
    // returns; ours has the room wsprintf can fill, then ends it so.)
    let frame = crate::win::heap::alloc(0x620);
    let (text, msg, info) = (frame, frame + 0x100, frame + 0x600);
    unsafe { mem::write(text, &[0]) };
    let instance = cpu.call(GET_INSTANCE, &[]);
    import(cpu, LOAD_STRING, &[instance, id, text, 0x100]);
    if byte(text) == 0 {
        cpu.call(STR_COPY, &[text, rd(MESSAGES + 4 * k), 0x100]);
    }
    if import(cpu, STRSTR, &[text, PERCENT_S]) != 0 {
        import(cpu, WSPRINTF, &[msg, text, word]);
    } else {
        cpu.call(STR_COPY, &[msg, text, 0x100]);
    }
    if byte(msg) != 0 {
        cpu.call(STR_PACK, &[msg, NEW_LINE, 0x100]);
    }
    super::sfile::set_error(cpu, code);
    for (j, v) in [code, word, msg].into_iter().enumerate() {
        wr(info + 4 * j as u32, v);
    }
    cpu.call(report, &[info]);
    let long = str_len(cpu, msg) >= 0x100;
    crate::win::heap::free(frame);
    if long {
        super::stack_overrun(cpu, "SCmdProcess's error message");
    }
}

/// The node after `from` (in its list) whose name is the longest of more
/// than `min - 1` characters that `name` starts with (case kept when its
/// flags have 0x100), 0 none (0x1500a140).
fn find_named(cpu: &mut dyn Cpu, from: u32, name: u32, min: u32) -> u32 {
    let len = str_len(cpu, name);
    let mut best_len = min.wrapping_sub(1);
    let mut best = 0;
    let mut node = from;
    while node != 0 {
        let nl = rd(node + 0x20);
        if (nl as i32) > (best_len as i32) && (nl as i32) <= (len as i32) {
            let cmp = if rd(node + 8) & 0x100 != 0 { STRNCMP } else { STRNICMP };
            if import(cpu, cmp, &[node + 0x10, name, nl]) == 0 {
                best_len = nl;
                best = node;
            }
        }
        node = next(node);
    }
    best
}

/// A value given to a node (0x1500a440); how much of it was read in
/// `*used`: a flag ('-' off, '+' on, else on unless flags & 1: the value
/// and the variable lose the mask, then get set), a number (strtol with
/// flags & 1, else strtoul, base 0; read up to where it stopped; the
/// variable given up to 4 bytes of it), a string (its copy, SMemAlloc'd,
/// the old one freed; the variable given it, at most its size). Then seen
/// (+0x38), its callback (its {flags, id, name, variable, set, mask,
/// value} and the word: 0 refuses), and every other node of its id and
/// type in both lists seen with the same value (a string copied).
fn give(cpu: &mut dyn Cpu, node: u32, word: u32, used: u32) -> u32 {
    wr(used, 0);
    match rd(node + 8) & 0x3_0000 {
        0 => {
            let on = match byte(word) {
                b'-' => {
                    wr(used, 1);
                    false
                }
                b'+' => {
                    wr(used, 1);
                    true
                }
                _ => rd(node + 8) & 1 == 0,
            };
            let keep = !rd(node + 0x28);
            let v = rd(node + 0x3C) & keep;
            wr(node + 0x3C, if on { v | rd(node + 0x24) } else { v });
            let var = rd(node + 0x2C);
            if var != 0 {
                let w = rd(var) & keep;
                wr(var, if on { w | rd(node + 0x24) } else { w });
            }
        }
        0x1_0000 => {
            let end = crate::win::heap::alloc(4);
            wr(end, 0);
            let f = if rd(node + 8) & 1 != 0 { STRTOL } else { STRTOUL };
            let v = import(cpu, f, &[word, end, 0]);
            wr(node + 0x3C, v);
            let e = rd(end);
            wr(used, if e != 0 { e.wrapping_sub(word) } else { str_len(cpu, word) });
            crate::win::heap::free(end);
            let var = rd(node + 0x2C);
            if var != 0 {
                let n = rd(node + 0x30).min(4);
                let b = unsafe { mem::slice(node + 0x3C, n) }.to_vec();
                unsafe { mem::write(var, &b) };
            }
        }
        0x2_0000 => {
            wr(used, str_len(cpu, word));
            let old = rd(node + 0x3C);
            if old != 0 {
                cpu.call(FREE, &[old, SCMD_CPP, 0x8B, 0]);
            }
            let n = str_len(cpu, word) + 1;
            let s = cpu.call(ALLOC, &[n, SCMD_CPP, 0x8C, 0]);
            wr(node + 0x3C, s);
            cpu.call(STR_COPY, &[s, word, 0x7FFF_FFFF]);
            let var = rd(node + 0x2C);
            if var != 0 {
                cpu.call(STR_COPY, &[var, word, rd(node + 0x30)]);
            }
        }
        _ => return 0,
    }
    wr(node + 0x38, 1);
    let callback = rd(node + 0x34);
    if callback != 0 {
        let info = crate::win::heap::alloc(0x1C);
        for (j, v) in [rd(node + 8), rd(node + 0xC), node + 0x10, rd(node + 0x2C), rd(node + 0x24), rd(node + 0x28), rd(node + 0x3C)].into_iter().enumerate() {
            wr(info + 4 * j as u32, v);
        }
        let r = cpu.call(callback, &[info, word]);
        crate::win::heap::free(info);
        if r == 0 {
            return 0;
        }
    }
    let ty = rd(node + 8) & 0x3_0000;
    for list in LISTS {
        let mut n = first(list);
        while n != 0 {
            if rd(n + 0xC) == rd(node + 0xC) && rd(n + 8) & 0x3_0000 == ty && n != node {
                wr(n + 0x38, 1);
                if ty == 0x2_0000 {
                    let old = rd(n + 0x3C);
                    if old != 0 {
                        cpu.call(FREE, &[old, SCMD_CPP, 0x120, 0]);
                    }
                    let len = str_len(cpu, rd(node + 0x3C)) + 1;
                    let s = cpu.call(ALLOC, &[len, SCMD_CPP, 0x121, 0]);
                    wr(n + 0x3C, s);
                    cpu.call(STR_COPY, &[s, rd(node + 0x3C), 0x7FFF_FFFF]);
                } else {
                    wr(n + 0x3C, rd(node + 0x3C));
                }
            }
            n = next(n);
        }
    }
    1
}

/// The waiting switch given `word` (0x1500a5a0): it and each node after
/// it matching its name as matched; how much was read (the most) in
/// `*used`. None waiting: 1.
fn give_pending(cpu: &mut dyn Cpu, p: &Pending, word: u32, used: u32) -> u32 {
    wr(used, 0);
    let mut node = p.node();
    wr(p.at, 0);
    let each = crate::win::heap::alloc(4);
    let mut r = 1;
    while node != 0 {
        if give(cpu, node, word, each) == 0 {
            r = 0;
            break;
        }
        if (rd(used) as i32) <= (rd(each) as i32) {
            wr(used, rd(each));
        }
        node = find_named(cpu, next(node), p.at + 4, rd(p.at + 0x14));
    }
    crate::win::heap::free(each);
    r
}

/// How many times a switch's word ended before its name (Storm reads on
/// past it then).
static OVERRUNS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A switch's word after its '-' or '/' (0x1500a620): the switches' names
/// it starts with, the longest (a buffer of what was matched before, less
/// a character at a time, with the rest after it); none, the error
/// 0x85100065 (0). Found: the name's length past it, then any '=' or ':';
/// the switch waiting; nothing after and a value it needs (a number, a
/// string): seen, the next word its value. Else what's after its value,
/// and on with the rest (several flags in one word).
fn switch(cpu: &mut dyn Cpu, mut text: u32, p: &Pending, error: u32) -> u32 {
    let buf = crate::win::heap::alloc(0x100);
    let used = crate::win::heap::alloc(4);
    unsafe { mem::write(buf, &[0]) };
    let r = loop {
        if byte(text) == 0 {
            break 1;
        }
        let tl = str_len(cpu, text);
        let bl = str_len(cpu, buf);
        let mut e = if bl < 1 { 1 } else { bl };
        let mut found = 0;
        while e != 0 {
            e -= 1;
            if tl.wrapping_add(e) < 0x100 {
                cpu.call(STR_COPY, &[buf + e, text, 0x100]);
                found = find_named(cpu, first(LISTS[1]), buf, 0);
                if found != 0 {
                    e = rd(found + 0x20);
                    unsafe { mem::write(buf + e, &[0]) };
                    break;
                }
            }
        }
        if found == 0 {
            if error != 0 {
                report(cpu, 0x8510_0065, text, error);
            }
            break 0;
        }
        // Storm goes past by the name's whole length, the part matched
        // before too: past the word's end then, into its stack's leftovers
        // (the words read before). Ours stops at the end, and counts it.
        if e > tl {
            OVERRUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            text = text.wrapping_add(tl);
        } else {
            text = text.wrapping_add(e);
        }
        while byte(text) != 0 && AFTER_NAME.contains(&byte(text)) {
            text += 1;
        }
        wr(p.at, found);
        wr(p.at + 0x14, e);
        cpu.call(STR_COPY, &[p.at + 4, buf, 0x7FFF_FFFF]);
        if byte(text) == 0 && rd(found + 8) & 0x3_0000 != 0 {
            wr(found + 0x38, 1);
            break 1;
        }
        if give_pending(cpu, p, text, used) == 0 {
            break 0;
        }
        text = text.wrapping_add(rd(used));
        if byte(text) == 0 {
            break 1;
        }
    };
    crate::win::heap::free(buf);
    crate::win::heap::free(used);
    r
}

/// A response file's words (0x1500a080, after its '@'): CreateFileA
/// (read, shared for reading, existing, sequential); not opened, the
/// error 0x6e (0). Read whole into SMemAlloc's (line 0x153), each word
/// read as the line's, freed (0x164).
fn response_file(cpu: &mut dyn Cpu, name: u32, p: &Pending, positional: u32, extra: u32, error: u32) -> u32 {
    let h = import(cpu, CREATE_FILE, &[name, 0x8000_0000, 1, 0, 3, 0x800_0000, 0]);
    if h == u32::MAX {
        if error != 0 {
            report(cpu, 0x6E, name, error);
        }
        return 0;
    }
    let size = import(cpu, GET_FILE_SIZE, &[h, 0]);
    let text = cpu.call(ALLOC, &[size.wrapping_add(1), SCMD_CPP, 0x153, 0]);
    let read = crate::win::heap::alloc(8);
    wr(read, 0);
    import(cpu, READ_FILE, &[h, text, size, read, 0]);
    import(cpu, CLOSE_HANDLE, &[h]);
    unsafe { mem::write(text + rd(read), &[0]) };
    wr(read + 4, text);
    let r = words(cpu, read + 4, p, positional, extra, error);
    crate::win::heap::free(read);
    cpu.call(FREE, &[text, SCMD_CPP, 0x164, 0]);
    r
}

/// One word (0x1500a7c0): not quoted, '@' a response file's, '-' or '/' a
/// switch's (none waiting then); a switch waiting, its value; the next
/// positional one's value (then the one after); else `extra(word)` when
/// given, else the error 0x85100065 (0).
fn word(cpu: &mut dyn Cpu, w: u32, quoted: u32, p: &Pending, positional: u32, extra: u32, error: u32) -> u32 {
    let used = crate::win::heap::alloc(4);
    let r = (|| {
        if byte(w) == b'@' && quoted == 0 {
            return response_file(cpu, w + 1, p, positional, extra, error);
        }
        if byte(w) != 0 && SWITCHES.contains(&byte(w)) && quoted == 0 {
            wr(p.at, 0);
            return switch(cpu, w + 1, p, error);
        }
        if p.node() != 0 {
            return give_pending(cpu, p, w, used);
        }
        let node = rd(positional);
        if node != 0 {
            if give(cpu, node, w, used) == 0 {
                return 0;
            }
            wr(positional, next(rd(positional)));
            return 1;
        }
        if extra != 0 {
            return cpu.call(extra, &[w]);
        }
        if error != 0 {
            report(cpu, 0x8510_0065, w, error);
        }
        0
    })();
    crate::win::heap::free(used);
    r
}

/// The words of the line at `*line` (0x1500ab30): SStrTokenize's (256
/// characters at most, the separators), each one not empty read; the
/// first refused ends it. 1 when the whole line was read.
fn words(cpu: &mut dyn Cpu, line: u32, p: &Pending, positional: u32, extra: u32, error: u32) -> u32 {
    let frame = crate::win::heap::alloc(0x110);
    let (buf, cur, quoted) = (frame, frame + 0x100, frame + 0x104);
    while byte(rd(line)) != 0 {
        wr(cur, rd(line));
        wr(quoted, 0);
        cpu.call(STR_TOKENIZE, &[cur, buf, 0x100, SEPARATORS, quoted]);
        if byte(buf) != 0 && word(cpu, buf, rd(quoted), p, positional, extra, error) == 0 {
            break;
        }
        wr(line, rd(cur));
    }
    let r = (byte(rd(line)) == 0) as u32;
    crate::win::heap::free(frame);
    r
}

/// `SCmdProcess(line, skip, extra, error)` (#475, 0x1500ac10): no line,
/// Storm's error 0x57 (0). The first word skipped when asked (the
/// program); the words read (the positional ones given values in turn,
/// from the first list's first); then 0 if a required one (kind
/// 0x2000000) is left from where they stopped (the error 0x8510006d with
/// "" when `error` is given), else 1.
fn process(cpu: &mut dyn Cpu, line: u32, skip: u32, extra: u32, error: u32) -> u32 {
    if line == 0 {
        super::sfile::set_error(cpu, 0x57);
        return 0;
    }
    let frame = crate::win::heap::alloc(0x20);
    let (positional, cur, pending) = (frame, frame + 4, frame + 8);
    wr(cur, line);
    if skip != 0 {
        cpu.call(STR_TOKENIZE, &[cur, 0, 0, SEPARATORS, 0]);
    }
    unsafe { mem::write(pending, &[0u8; 0x18]) };
    wr(positional, first(LISTS[0]));
    let p = Pending { at: pending };
    let mut ok = 0;
    if words(cpu, cur, &p, positional, extra, error) != 0 {
        ok = 1;
        let mut node = rd(positional);
        while node != 0 && ok != 0 {
            if rd(node + 8) & 0x300_0000 == 0x200_0000 {
                ok = 0;
            } else {
                node = next(node);
            }
        }
        if error != 0 && ok == 0 {
            report(cpu, 0x8510_006D, EMPTY, error);
        }
    }
    crate::win::heap::free(frame);
    ok
}

fn process_h(c: &mut Call) -> u64 {
    let (line, skip, extra, error) = (c.arg(0), c.arg(1), c.arg(2), c.arg(3));
    process(c.cpu, line, skip, extra, error) as u64
}

/// The lists made empty (their heads ending at themselves) and no
/// optional one noted.
fn lists_empty() {
    for &l in &LISTS {
        wr(l + 4, l + 4);
        wr(l + 8, !(l + 4));
    }
    wr(ANY_KIND_1, 0);
}

/// What the lists hold, with no address made by SMemAlloc in it: each
/// node's words past its link, a string's value as its text.
fn lists_read() -> Vec<Vec<u8>> {
    let mut v = Vec::new();
    for list in LISTS {
        let mut node = first(list);
        while node != 0 && v.len() < 400 {
            let mut b = unsafe { mem::slice(node + 8, 0x34) }.to_vec();
            let value = rd(node + 0x3C);
            if rd(node + 8) & 0x3_0000 == 0x2_0000 && value != 0 {
                b.extend(crate::win::cstr(value).into_bytes());
                b.push(0xFF);
            } else {
                b.extend(value.to_le_bytes());
            }
            v.push(b);
            node = next(node);
        }
        v.push(Vec::new());
    }
    v
}

/// The lists' nodes and their strings freed (SMemFree), the lists empty.
fn lists_free(cpu: &mut dyn Cpu) {
    for list in LISTS {
        let mut node = first(list);
        let mut n = 0;
        while node != 0 && n < 400 {
            let nx = next(node);
            let value = rd(node + 0x3C);
            if rd(node + 8) & 0x3_0000 == 0x2_0000 && value != 0 {
                cpu.call(FREE, &[value, SCMD_CPP, 0, 0]);
            }
            cpu.call(FREE, &[node, NODE_NAME, (-2i32) as u32, 0]);
            node = nx;
            n += 1;
        }
    }
    lists_empty();
}

/// Names that start one another (the longest found), of every length to 16.
const NAMES: &[&[u8]] = &[b"w", b"wi", b"window", b"W", b"o", b"opengl", b"n", b"num", b"s", b"str", b"x", b"ab", b"abc", b"fifteenletters1", b"sixteenletters12", b""];

/// Storm's and ours from the same lists (emptied, the game's put back
/// after), one argument each case: flags of every kind and type (and bit
/// 0, 0x100), ids, names (none, empty, up to 16 characters), variables
/// and sizes (none, 4, others), set, mask, callbacks, an optional one
/// noted or not. What's returned, Storm's error, the lists and the note.
fn check_register(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let original = super::original_of(REGISTER_ARGUMENT.name).ok_or("no original")?;
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let kept = lists_kept();
    let mut fl = super::softfloat::Floats(0x5EED_0477_0000_0001);
    let n = 3000;
    let mut r = Ok(n);
    for i in 0..n {
        let flags = [0u32, 0x100_0000, 0x200_0000, 0x300_0000][fl.bits() as usize % 4] | [0u32, 0x1_0000, 0x2_0000, 0x3_0000][fl.bits() as usize % 4] | if fl.bits() % 2 == 0 { 1 } else { 0 } | if fl.bits() % 3 == 0 { 0x100 } else { 0 };
        let name = if fl.bits() % 8 == 0 {
            0
        } else {
            let at = page + 0x100;
            let nm = NAMES[fl.bits() as usize % NAMES.len()];
            unsafe { mem::write(at, &[nm, &[0]].concat()) };
            at
        };
        let variable = if fl.bits() % 3 == 0 { 0 } else { page + 0x800 };
        let size = [0u32, 4, 4, 1, 8, 0x40][fl.bits() as usize % 6];
        let noted = fl.bits() % 3 == 0;
        let a = [flags, fl.bits() % 6, name, variable, size, fl.bits(), [0, u32::MAX, fl.bits()][fl.bits() as usize % 3], if fl.bits() % 4 == 0 { 0x1234_5678 } else { 0 }];
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            lists_empty();
            wr(ANY_KIND_1, noted as u32);
            super::sfile_error_set(0xDEAD);
            let v = if ours { register_argument(cpu, a) } else { cpu.call(original, &a) };
            let out = (v, super::sfile_error(), rd(ANY_KIND_1), lists_read());
            lists_free(cpu);
            out
        };
        let theirs = run(cpu, false);
        let ours = run(cpu, true);
        if theirs != ours {
            r = Err(format!("SCmdRegisterArgument case {i} ({a:x?}): Storm's {} error {:#x} note {} nodes {:x?}; ours {} error {:#x} note {} nodes {:x?}", theirs.0, theirs.1, theirs.2, theirs.3, ours.0, ours.1, ours.2, ours.3));
            break;
        }
    }
    lists_back(&kept);
    mem::unmap(page);
    r
}

pub const REGISTER_ARGUMENT: super::Replacement = super::Replacement {
    eax: false,
    name: "SCmdRegisterArgument",
    at: REGISTER,
    starts: &[0x83, 0xEC, 0x08, 0x53, 0x55, 0x33, 0xED, 0x39, 0x6C, 0x24, 0x1C],
    pop: 0x20,
    handler: register_argument_h,
    check: Some(check_register),
};

/// Storm's and ours on the same arguments registered (Storm's
/// SCmdRegisterArgument, both times, on lists emptied; the game's put
/// back after): 1 to 8 of them (switches and positional ones, flags,
/// numbers signed or not, strings, case kept or not, names that start
/// one another, variables, set and mask, a callback that logs and may
/// refuse), lines of words of every kind (switches with '-' or '/', '='
/// or ':', several flags in one word, '+' and '-', numbers in any base,
/// quoted words, separators, response files there and not), the first
/// word skipped or not, an extra function and an error function (both
/// log) or not. What's returned, Storm's error, the lists (strings as
/// text), the variables and what the functions were given, in order; not
/// the lines where Storm reads a switch's word past its end.
fn check_process(cpu: &mut dyn Cpu) -> Result<usize, String> {
    use std::sync::{Arc, Mutex};
    let original = super::original_of(PROCESS.name).ok_or("no original")?;
    let register = super::original_of(REGISTER_ARGUMENT.name).ok_or("no original")?;
    let page = mem::map(0, 0x2000, false).map_err(|e| e.to_string())?;
    let kept = lists_kept();
    let log: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    // What the callback says next: refuses when its count of calls hits.
    let refuse_at: Arc<Mutex<(u32, u32)>> = Arc::new(Mutex::new((0, u32::MAX)));
    let text = |p: u32| crate::win::cstr(p);
    let (l1, r1) = (log.clone(), refuse_at.clone());
    let callback = cpu.thunk(8, Arc::new(move |c: &mut Call| {
        let (info, w) = (c.arg(0), c.arg(1));
        let words: Vec<u32> = (0..7).map(|j| rd(info + 4 * j)).collect();
        let value = if words[0] & 0x3_0000 == 0x2_0000 && words[6] != 0 { text(words[6]) } else { format!("{:#x}", words[6]) };
        l1.lock().unwrap().push(format!("callback {:x} {:x} {} {:x} {:x} {:x} {value} {:?}", words[0], words[1], text(words[2]), words[3], words[4], words[5], text(w)));
        let mut g = r1.lock().unwrap();
        g.0 += 1;
        (g.0 != g.1) as u64
    })).map_err(|e| e.to_string())?;
    let (l2, r2) = (log.clone(), refuse_at.clone());
    let extra = cpu.thunk(4, Arc::new(move |c: &mut Call| {
        l2.lock().unwrap().push(format!("extra {:?}", text(c.arg(0))));
        let mut g = r2.lock().unwrap();
        g.0 += 1;
        (g.0 != g.1) as u64
    })).map_err(|e| e.to_string())?;
    let l3 = log.clone();
    let error = cpu.thunk(4, Arc::new(move |c: &mut Call| {
        let info = c.arg(0);
        l3.lock().unwrap().push(format!("error {:x} {:?} {:?}", rd(info), text(rd(info + 4)), text(rd(info + 8))));
        0
    })).map_err(|e| e.to_string())?;
    let dir = std::env::temp_dir().join(format!("wc3run-scmd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let respond = dir.join("words.txt");
    std::fs::write(&respond, b"-w +\r\n/num=0x1f str \"two words\" 77,-s:x\r\n").map_err(|e| e.to_string())?;
    let respond = crate::win::fs::guest(&respond);
    let missing = crate::win::fs::guest(&dir.join("none.txt"));
    let mut fl = super::softfloat::Floats(0x5EED_0475_0000_0001);
    let n = 3000;
    let mut r = Ok(n);
    let mut past = 0;
    for i in 0..n {
        // The arguments.
        let count = 1 + fl.bits() % 8;
        let mut args = Vec::new();
        for j in 0..count {
            let kind = if fl.bits() % 3 == 0 { [0x100_0000u32, 0x200_0000, 0x300_0000][fl.bits() as usize % 3] } else { 0 };
            let ty = [0u32, 0x1_0000, 0x2_0000][fl.bits() as usize % 3];
            let flags = kind | ty | (fl.bits() % 2) | if fl.bits() % 4 == 0 { 0x100 } else { 0 };
            let nm = NAMES[fl.bits() as usize % (NAMES.len() - 2)];
            let var = if fl.bits() % 3 == 0 { 0 } else { page + 0x1000 + 0x40 * j };
            let size = if ty == 0 { 4 } else { [4u32, 2, 0x10, 0x40][fl.bits() as usize % 4] };
            let set = [1u32, 2, 0x80, fl.bits()][fl.bits() as usize % 4];
            let mask = [0u32, 1, u32::MAX, fl.bits()][fl.bits() as usize % 4];
            let cb = if fl.bits() % 3 == 0 { callback } else { 0 };
            args.push((flags, fl.bits() % 5, nm.to_vec(), var, if var == 0 { 0 } else { size }, set, mask, cb));
        }
        // The line.
        let mut line = Vec::new();
        if fl.bits() % 2 == 0 {
            line.extend_from_slice(b"war3.exe ");
        }
        for _ in 0..fl.bits() % 9 {
            let nm = NAMES[fl.bits() as usize % NAMES.len()];
            let w: Vec<u8> = match fl.bits() % 14 {
                0 | 1 => [b"-", nm].concat(),
                2 => [b"/", nm].concat(),
                3 => [b"-", nm, b"=", format!("{}", fl.bits() % 300).as_bytes()].concat(),
                4 => [b"-", nm, b":", [&b"0x1F"[..], b"-7", b"017", b"abc", b"+", b"-"][fl.bits() as usize % 6]].concat(),
                5 => [b"-", nm, NAMES[fl.bits() as usize % NAMES.len()]].concat(),
                6 => format!("{}", fl.bits() as i32 % 1000).into_bytes(),
                7 => b"\"quoted -w @x\"".to_vec(),
                8 => [&b"+"[..], b"-", b"--", b"/", b"@", b"="][fl.bits() as usize % 6].to_vec(),
                9 => nm.to_vec(),
                10 if fl.bits() % 3 == 0 => format!("@{respond}").into_bytes(),
                10 => format!("@{missing}").into_bytes(),
                11 => [b"-", nm, b"+"].concat(),
                12 => [b"-", nm, b"-", NAMES[fl.bits() as usize % NAMES.len()]].concat(),
                // (Not past 237: Storm's own message runs over then.)
                _ => b"x".repeat((fl.bits() % 238) as usize),
            };
            line.extend(w);
            line.extend_from_slice([&b" "[..], b",", b";", b"\t", b"  "][fl.bits() as usize % 5]);
        }
        line.push(0);
        let skip = fl.bits() % 2;
        let ex = if fl.bits() % 2 == 0 { extra } else { 0 };
        let er = if fl.bits() % 3 != 0 { error } else { 0 };
        let refuse = if fl.bits() % 5 == 0 { 1 + fl.bits() % 4 } else { u32::MAX };
        let null_line = fl.bits() % 50 == 0;
        let run = |cpu: &mut dyn Cpu, ours: bool| {
            lists_empty();
            unsafe { mem::write(page, &[0u8; 0x2000]) };
            for (j, (flags, id, nm, var, size, set, mask, cb)) in args.iter().enumerate() {
                let at = page + 0x20 * j as u32;
                unsafe { mem::write(at, &[&nm[..], &[0]].concat()) };
                cpu.call(register, &[*flags, *id, at, *var, *size, *set, *mask, *cb]);
            }
            let at = page + 0x400;
            unsafe { mem::write(at, &line) };
            log.lock().unwrap().clear();
            *refuse_at.lock().unwrap() = (0, refuse);
            super::sfile_error_set(0xDEAD);
            let l = if null_line { 0 } else { at };
            let v = if ours { process(cpu, l, skip, ex, er) } else { cpu.call(original, &[l, skip, ex, er]) };
            let out = (v, super::sfile_error(), lists_read(), unsafe { mem::slice(page + 0x1000, 0x400) }.to_vec(), log.lock().unwrap().clone());
            lists_free(cpu);
            out
        };
        let theirs = run(cpu, false);
        let before = OVERRUNS.load(std::sync::atomic::Ordering::Relaxed);
        let ours = run(cpu, true);
        if OVERRUNS.load(std::sync::atomic::Ordering::Relaxed) != before {
            past += 1;
            continue;
        }
        if theirs != ours {
            let what = if theirs.0 != ours.0 || theirs.1 != ours.1 { format!("Storm's {} error {:#x}, ours {} error {:#x}", theirs.0, theirs.1, ours.0, ours.1) } else if theirs.2 != ours.2 { format!("lists {:x?} / {:x?}", theirs.2, ours.2) } else if theirs.3 != ours.3 { "the variables".to_string() } else { format!("given {:?} / {:?}", theirs.4, ours.4) };
            r = Err(format!("SCmdProcess case {i} ({:?}, skip {skip}, extra {}, error {}, refusing at {refuse}): {what}", String::from_utf8_lossy(&line[..line.len() - 1]), ex != 0, er != 0));
            break;
        }
    }
    if r.is_ok() {
        log::info!("SCmdProcess: {past} of {n} lines not compared (a switch's word read past its end by Storm)");
        r = Ok(n - past);
    }
    lists_back(&kept);
    std::fs::remove_dir_all(&dir).ok();
    mem::unmap(page);
    r
}

pub const PROCESS: super::Replacement = super::Replacement {
    eax: false,
    name: "SCmdProcess",
    at: PROCESS_AT,
    starts: &[0x83, 0xEC, 0x24, 0xA1, 0xF8, 0x9C, 0x04, 0x15],
    pop: 0x10,
    handler: process_h,
    check: Some(check_process),
};
