//! Which of the UI's frames a draw is (for the layers view,
//! `WC3RUN_LAYERS`), from Game.dll 1.26a's own drawing:
//!
//! - **A CSimpleTop's batches** (+0x60C580, the simple frames: the
//!   console, the portrait's, the info panel, the command card): 50 (10
//!   strata, 5 draw layers each, at the top's +0x2CC, 0x1C each: +0x10 its
//!   items' count, +0x14 the items, 0x1C each: one quad, one draw, its +4
//!   the region's vertices; +8 its text's fonts). A batch whose frames
//!   changed is filled again: emptied (+0x60C5D6), then each frame of its
//!   stratum (a list at the top's +0x194 + stratum * 0xC) adds its
//!   regions' items and its strings (its vtable's +0x3C), then the items
//!   sorted (by texture and blending: their places change). Probed before
//!   each frame's call (+0x60C5F0: ESI the list's node, its +8 the frame;
//!   EBP the batch) and after it (+0x60C608): the items it added (known by
//!   their vertices, which the sort keeps) and the strings now in the
//!   batch's fonts no other frame added are its.
//! - **A batch drawn** (+0x60D1B0): an item a loop (+0x60D240: [ESP+0x68]
//!   the batch, EBP the item's offset), each a draw; after the last
//!   (+0x60D38B) no frame. Then its text (+0x7C60E0 a font's strings: a
//!   string at +0x7C62E5, EBX; its draws, the shadow and the text, after;
//!   the font's done at +0x7C6415): a font's list of strings at its +0x24
//!   (the link at its +0x1C + 4), the batch's fonts at its fonts' +0x14
//!   (the link at +0xC + 4).
//! - **A frame (CFrame) drawn** (+0x5FD650, its Render: `this` in EDI):
//!   itself by its vtable's +0x2C, +0x30, +0x34 (its models queued and
//!   drawn there, +0x50B570), then its children. Probed before the first
//!   (+0x5FD82F) and after the last (+0x5FD85D, before the children).
//! - **Names** from the game's tables of named frames (what
//!   `BlzGetFrameByName` finds): a TSHashTable by context (+0xACE964 the
//!   simple frames', +0xACE608 the others'), each node's +0x18 one by name
//!   (a node's +0x14 its name, +0x18 its frame).

use crate::cpu::Cpu;
use crate::{hook, loader, mem};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

const BATCH_EMPTIED: (u32, [u8; 7]) = (0x6F60_C5D6, [0x8b, 0x4c, 0x24, 0x18, 0x8d, 0x04, 0x76]);
const FRAME_ADDS: (u32, [u8; 5]) = (0x6F60_C5F0, [0x8b, 0x4e, 0x08, 0x8b, 0x11]);
const FRAME_ADDED: (u32, [u8; 5]) = (0x6F60_C608, [0x8b, 0x76, 0x04, 0x85, 0xf6]);
const ITEM_DRAWN: (u32, [u8; 10]) = (0x6F60_D240, [0x8b, 0x4c, 0x24, 0x68, 0xdd, 0x05, 0xf8, 0xe3, 0x96, 0x6f]);
const ITEMS_DONE: (u32, [u8; 7]) = (0x6F60_D38B, [0x8b, 0x4c, 0x24, 0x5c, 0x8b, 0x49, 0x08]);
const FRAME_DRAWS: (u32, [u8; 5]) = (0x6F5F_D82F, [0xd9, 0x46, 0x04, 0x8b, 0x07]);
const FRAME_DREW: (u32, [u8; 5]) = (0x6F5F_D85D, [0xd9, 0x46, 0x04, 0x33, 0xdb]);
const STRING_DRAWN: (u32, [u8; 9]) = (0x6F7C_62E5, [0x8b, 0x53, 0x70, 0x8b, 0x35, 0x80, 0xcf, 0xaa, 0x6f]);
const FONT_DONE: (u32, [u8; 6]) = (0x6F7C_6415, [0x8b, 0x74, 0x24, 0x2c, 0x8b, 0xe9]);
/// The tables of named frames, by context then name.
const SIMPLE_NAMES: u32 = 0x6FAC_E964;
const FRAME_NAMES: u32 = 0x6FAC_E608;

/// The frame drawing now (0: none known).
static CURRENT: AtomicU32 = AtomicU32::new(0);

/// What's drawn (an item's vertices, a string) and its frame, and each
/// batch's.
#[derive(Default)]
struct Owners {
    of: HashMap<u32, u32>,
    batch: HashMap<u32, Vec<u32>>,
}

static OWNERS: Mutex<Option<Owners>> = Mutex::new(None);

fn owners<R>(f: impl FnOnce(&mut Owners) -> R) -> R {
    f(OWNERS.lock().unwrap().get_or_insert_with(Owners::default))
}

/// A linked list's nodes (the first, the link's offset in a node: the next
/// at +4 there; none: not above 0).
fn list(first: u32, link: u32, out: &mut Vec<u32>) {
    let mut node = first;
    while (node as i32) > 0 && out.len() < 100_000 {
        out.push(node);
        node = rd(node + link + 4);
    }
}

/// The strings of a batch's fonts.
fn strings(batch: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let fonts = rd(batch + 8);
    if fonts == 0 {
        return out;
    }
    let mut each = Vec::new();
    list(rd(fonts + 0x14), rd(fonts + 0xC), &mut each);
    for f in each {
        list(rd(f + 0x24), rd(f + 0x1C), &mut out);
    }
    out
}
/// The frame adding items now and the batch's count before.
static ADDING: Mutex<(u32, u32, u32)> = Mutex::new((0, 0, 0));

/// The frame drawing now (0: none known).
pub fn current() -> u32 {
    CURRENT.load(Ordering::Relaxed)
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

/// Probes Game.dll's drawing of the simple frames (`WC3RUN_LAYERS` only).
pub fn install(cpu: &mut dyn Cpu) {
    let known = |at: u32, b: &[u8]| (unsafe { mem::slice(at, b.len() as u32) }) == b;
    if !known(BATCH_EMPTIED.0, &BATCH_EMPTIED.1) || !known(FRAME_ADDS.0, &FRAME_ADDS.1) || !known(FRAME_ADDED.0, &FRAME_ADDED.1) || !known(ITEM_DRAWN.0, &ITEM_DRAWN.1) || !known(ITEMS_DONE.0, &ITEMS_DONE.1) || !known(STRING_DRAWN.0, &STRING_DRAWN.1) || !known(FONT_DONE.0, &FONT_DONE.1) || !known(FRAME_DRAWS.0, &FRAME_DRAWS.1) || !known(FRAME_DREW.0, &FRAME_DREW.1) {
        log::warn!("drawers: not the bytes known at {} (another build?): the layers' frames unknown", loader::describe(FRAME_ADDS.0));
        return;
    }
    let probes = [
        hook::probe(cpu, BATCH_EMPTIED.0, 7, |r| {
            owners(|o| {
                for k in o.batch.remove(&r.ebp).unwrap_or_default() {
                    o.of.remove(&k);
                }
            })
        }),
        hook::probe(cpu, FRAME_ADDS.0, 5, |r| {
            *ADDING.lock().unwrap() = (rd(r.esi + 8), r.ebp, rd(r.ebp + 0x10));
        }),
        hook::probe(cpu, FRAME_ADDED.0, 5, |r| {
            let (frame, batch, before) = *ADDING.lock().unwrap();
            if batch != r.ebp {
                return;
            }
            let items = rd(batch + 0x14);
            let mut keys: Vec<u32> = (before..rd(batch + 0x10)).map(|i| rd(items + i * 0x1C + 4)).collect();
            owners(|o| {
                keys.extend(strings(batch).into_iter().filter(|s| !o.of.contains_key(s)));
                for &k in &keys {
                    o.of.insert(k, frame);
                }
                o.batch.entry(batch).or_default().extend(keys);
            });
        }),
        hook::probe(cpu, ITEM_DRAWN.0, 10, |r| {
            let item = rd(rd(r.esp + 0x68) + 0x14) + r.ebp;
            let frame = owners(|o| o.of.get(&rd(item + 4)).copied().unwrap_or(0));
            CURRENT.store(frame, Ordering::Relaxed);
        }),
        hook::probe(cpu, ITEMS_DONE.0, 7, |_| CURRENT.store(0, Ordering::Relaxed)),
        hook::probe(cpu, STRING_DRAWN.0, 9, |r| {
            let frame = owners(|o| o.of.get(&r.ebx).copied().unwrap_or(0));
            CURRENT.store(frame, Ordering::Relaxed);
        }),
        hook::probe(cpu, FONT_DONE.0, 6, |_| CURRENT.store(0, Ordering::Relaxed)),
        hook::probe(cpu, FRAME_DRAWS.0, 5, |r| CURRENT.store(r.edi, Ordering::Relaxed)),
        hook::probe(cpu, FRAME_DREW.0, 5, |_| CURRENT.store(0, Ordering::Relaxed)),
    ];
    for p in probes {
        if let Err(e) = p {
            log::error!("drawers: {e}");
        }
    }
    log::info!("drawers: the frames' drawing probed");
}

/// A TSHashTable's nodes (its buckets at +0x1C, 0xC each: the link's
/// offset in a node, then the first node at +8; its mask at +0x24; a node's
/// next at its link + 4; none: not above 0).
fn nodes(table: u32, out: &mut Vec<u32>) {
    let mask = rd(table + 0x24);
    let buckets = rd(table + 0x1C);
    if mask == u32::MAX || buckets == 0 || mask > 0xFFFF {
        return;
    }
    for b in 0..=mask {
        let bucket = buckets + b * 0xC;
        list(rd(bucket + 8), rd(bucket), out);
    }
}

/// A named frame: its name and context, and whether it's a simple one.
#[derive(Clone, Debug)]
pub struct Named {
    pub name: String,
    pub context: u32,
    pub simple: bool,
}

/// Every named frame, by its address.
pub fn names() -> HashMap<u32, Named> {
    let mut out = HashMap::new();
    for (table, simple) in [(SIMPLE_NAMES, true), (FRAME_NAMES, false)] {
        let mut contexts = Vec::new();
        nodes(table, &mut contexts);
        for c in contexts {
            let mut named = Vec::new();
            nodes(c + 0x18, &mut named);
            for n in named {
                let (s, frame) = (rd(n + 0x14), rd(n + 0x18));
                if s != 0 && frame != 0 {
                    out.insert(frame, Named { name: unsafe { mem::read_cstr(s) }, context: rd(c), simple });
                }
            }
        }
    }
    out
}

/// A frame's (CFrame's) children: its list at +0x1C (a node's +0xC the
/// child, +8 the next), as its Render goes through them.
fn children(frame: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut node = rd(frame + 0x1C);
    while (node as i32) > 0 && out.len() < 10_000 {
        out.push(rd(node + 0xC));
        node = rd(node + 8);
    }
    out
}

/// What a frame is called: its name, or its nearest named ancestor's and
/// the way down from there (each child's place among its parent's, from
/// 0); a simple frame with no name, its address.
pub fn describe(frame: u32) -> String {
    let names = names();
    if let Some(n) = names.get(&frame) {
        return format!("{} (context {}, {})", n.name, n.context, if n.simple { "simple" } else { "frame" });
    }
    // Down from the named frames (not the simple ones: their children
    // aren't known yet).
    let mut parent: HashMap<u32, (u32, usize)> = HashMap::new();
    let mut todo: Vec<u32> = names.iter().filter(|(_, n)| !n.simple).map(|(&f, _)| f).collect();
    while let Some(f) = todo.pop() {
        for (i, c) in children(f).into_iter().enumerate() {
            if c != 0 && !parent.contains_key(&c) && !names.contains_key(&c) {
                parent.insert(c, (f, i));
                todo.push(c);
            }
        }
    }
    let mut way = Vec::new();
    let mut at = frame;
    while let Some(&(p, i)) = parent.get(&at) {
        way.push(i);
        at = p;
        if let Some(n) = names.get(&at) {
            let path: Vec<String> = way.iter().rev().map(|i| format!("#{i}")).collect();
            return format!("{} > {} (context {}, frame, {frame:#x})", n.name, path.join(" > "), n.context);
        }
    }
    format!("a frame with no name ({frame:#x})")
}
