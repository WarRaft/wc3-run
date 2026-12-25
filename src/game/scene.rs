//! The scene's opaque models drawn: Game.dll 1.26a +0x50b1a0
//! (`Scene_DrawOpaque`), a list of what the world's stages put there
//! (`stages`), sorted and drawn at the scene's flush.
//!
//! An entry (0x14 bytes): the piece (+0), its flags (+4; both low bits:
//! all its layers at once, else the one +8), its order in the geoset
//! (+0xC), its layer's look (+0x10: 0x18 bytes, the texture at +0xC). A
//! piece: its matrix (+8, a number in the table 0x6FACBC68, -1 none), its
//! geoset (+0xC), its model's instance (+0x14). A geoset: normals (+0x4C),
//! positions (+0x58), coordinates (+0x94), indices (+0xC8, +0xCC, +0xE0),
//! +0x104 its bones (none: the piece's matrix moves it), +0x108 its
//! material in the instance's (+0x30), +0x11C its colour in the instance's
//! (+0x20, 0x10 each). The instance's layers' alphas are at +0x50, a
//! layer's (0x2C bytes) number of them at +0x1C.
//!
//! The game goes through its device for each: lights, states, vertices
//! written in a buffer, though in a dungeon 350 pieces are 40 different
//! ones at different places. Here the first of each kind in a flush is
//! drawn by the game and what it drew kept (`d3d8::Drawn`); the others are
//! that with their own matrix: no states asked, no vertices written. The
//! kind is everything the game's draw reads but the matrix (`kind`), so
//! nothing of its materials is guessed here. Pieces with bones (their
//! vertices moved on the CPU) and with moving coordinates are the game's.
//!
//! Only the picture: nothing here is read by the game's state.
//! `WC3RUN_SCENE=0`: the game's loop; `=check`: the game draws every one,
//! what ours would have drawn compared with it (its log every 1000
//! flushes).

use crate::cpu::{Call, Cpu};
use crate::win::d3d8::{self, Drawn};
use crate::{hook, mem};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

const DRAW_OPAQUE: u32 = 0x6F50_B1A0;
const STARTS: [u8; 12] = [0x8B, 0x0D, 0xE0, 0xBB, 0xAC, 0x6F, 0x83, 0xEC, 0x14, 0x57, 0x33, 0xFF];
/// A piece drawn: all its layers (the instance, the entry's layer, its
/// vertices given anew; EAX the piece), or one (the layer, its look set
/// anew, its vertices given anew; EAX the piece, EDI the instance).
const DRAW_LAYERS: u32 = 0x6F50_B060;
const DRAW_LAYER: u32 = 0x6F50_AEE0;
/// The coordinates' matrices put back (0: those that were changed).
const RESET_COORDINATES: u32 = 0x6F50_8300;
/// What's after the last: 1 if vertices were given, the device told.
const GIVEN: u32 = 0x6FAB_8330;
const INDICES_DONE: u32 = 0x6F52_6410;
const VERTICES_DONE: u32 = 0x6F52_6450;

const COUNT: u32 = 0x6FAC_BBE0;
const LIST: u32 = 0x6FAC_BBE4;
/// How many of them the game's loop draws.
const DRAWN: u32 = 0x6FAC_BBC8;
const MOST: u32 = 10000;
const MATRICES: u32 = 0x6FAC_BC68;

static ORIGINAL: AtomicU32 = AtomicU32::new(0);

#[inline]
fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

fn words<const N: usize>(a: u32) -> [u32; N] {
    std::array::from_fn(|i| rd(a + 4 * i as u32))
}

/// All that the game's draw of a piece reads, its matrix aside.
type Kind = Vec<u32>;

/// An entry's kind; none: the game's to draw.
fn kind(entry: u32, stage: u32) -> Option<Kind> {
    let (piece, flags, layer, look) = (rd(entry), rd(entry + 4) & 3, rd(entry + 8), rd(entry + 0x10));
    let (geoset, instance) = (rd(piece + 0xC), rd(piece + 0x14));
    let states = rd(instance + 0x94);
    if rd(geoset + 0x104) != 0 || states & 0x10 != 0 {
        return None;
    }
    let all = flags == 3;
    let material = rd(rd(instance + 0x30) + 4 * rd(geoset + 0x108));
    let layers = rd(material + 0x38);
    let (n, first) = (rd(layers + 0xC), rd(layers + 0x10));
    if n > 16 || layer >= n {
        return None;
    }
    let mut k = Vec::with_capacity(64);
    k.extend([stage, flags, layer, states]);
    k.extend(words::<6>(look));
    // Its colours, its vertices and indices, its material (each instance
    // has its own of the same: +0x10 points into it, its address left out).
    k.extend(words::<2>(rd(instance + 0x20) + 0x10 * rd(geoset + 0x11C)));
    k.extend([0x48, 0x4C, 0x58, 0x94, 0xC8, 0xCC, 0xE0].map(|at| rd(geoset + at)));
    k.extend(words::<14>(material).iter().enumerate().filter(|(i, _)| *i != 4).map(|(_, w)| w));
    let alphas = rd(instance + 0x50);
    for i in if all { 0..n } else { layer..layer + 1 } {
        let at = first + 0x2C * i;
        k.extend(words::<11>(at));
        k.push(unsafe { mem::slice(alphas + rd(at + 0x1C), 1) }[0] as u32);
    }
    Some(k)
}

/// A piece's matrix, as D3D's.
fn matrix(piece: u32) -> [f32; 16] {
    let m = rd(piece + 8);
    if m == u32::MAX {
        return [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    }
    let m = words::<12>(rd(MATRICES) + 0x30 * m).map(f32::from_bits);
    [m[0], m[1], m[2], 0.0, m[3], m[4], m[5], 0.0, m[6], m[7], m[8], 0.0, m[9], m[10], m[11], 1.0]
}

/// The order they're drawn in, the game's (+0x5083c0): those of all their
/// layers, then the alpha-tested, both by their geoset and their order in
/// it; the rest by their look (the texture first), then their geoset.
fn order(entry: u32) -> (u32, [u32; 9]) {
    let [piece, flags, _, nth, look] = words::<5>(entry);
    let geoset = rd(piece + 0xC);
    let l = words::<6>(look);
    if flags & 2 != 0 {
        (if flags & 3 == 3 { 0 } else { 1 }, [geoset, nth, l[3], l[0], l[1], l[2], l[4], l[5], 0])
    } else {
        (2, [l[3], l[0], l[1], l[2], l[4], l[5], geoset, 0, 0])
    }
}

/// The game's draw of an entry, everything set anew.
fn game(cpu: &mut dyn Cpu, entry: u32) {
    let (piece, flags, layer) = (rd(entry), rd(entry + 4) & 3, rd(entry + 8));
    let instance = rd(piece + 0x14);
    if flags == 3 {
        hook::call_regs_eax(cpu, DRAW_LAYERS, piece, hook::Regs32::default(), &[instance, layer, 1]);
    } else {
        hook::call_regs_eax(cpu, DRAW_LAYER, piece, hook::Regs32 { edi: instance, ..Default::default() }, &[layer, 1, 1]);
    }
    hook::call_fast(cpu, RESET_COORDINATES, 0, 0, &[0]);
}

fn draw(c: &mut Call, check: bool) -> u64 {
    if !d3d8::copies() {
        return hook::call_fast(c.cpu, ORIGINAL.load(Ordering::Relaxed), c.ecx, c.edx, &[]) as u64;
    }
    let n = rd(COUNT);
    if n == 0 {
        return 0;
    }
    let n = n.min(MOST);
    unsafe { mem::write_u32(DRAWN, n) };
    let list = rd(LIST);
    let mut entries: Vec<_> = (0..n).map(|i| list + 0x14 * i).map(|e| (order(e), e)).collect();
    entries.sort();
    thread_local! {
        static KINDS: RefCell<HashMap<Kind, Vec<Drawn>>> = RefCell::default();
        /// Flushes, entries, the game's own to draw, copies, those that
        /// differ (the check's).
        static COUNTS: RefCell<[u64; 5]> = const { RefCell::new([0; 5]) };
    }
    let mut kinds = KINDS.take();
    let mut counts = COUNTS.take();
    counts[0] += 1;
    counts[1] += n as u64;
    for (_, entry) in entries {
        let stage = super::stages::opaque(entry);
        let Some(k) = kind(entry, stage) else {
            counts[2] += 1;
            game(c.cpu, entry);
            continue;
        };
        let world = matrix(rd(entry));
        if let Some(drawn) = kinds.get(&k) {
            if check {
                let ours = d3d8::copied(drawn, &world);
                d3d8::keep();
                game(c.cpu, entry);
                let theirs = d3d8::kept();
                match ours.map(|o| d3d8::same(&o, &theirs)) {
                    Some(Ok(true)) => counts[3] += 1,
                    Some(Err(e)) => {
                        counts[3] += 1;
                        counts[4] += 1;
                        if counts[4] <= 20 {
                            log::error!("scene: a copy of stage {stage}, flags {}: {e}", k[1]);
                        }
                    }
                    // Another batch: nothing to compare.
                    _ => {}
                }
                continue;
            }
            if d3d8::draw_copies(drawn, &world) {
                counts[3] += 1;
                continue;
            }
        }
        d3d8::keep();
        game(c.cpu, entry);
        kinds.insert(k, d3d8::kept());
    }
    kinds.clear();
    if counts[0].is_multiple_of(1000) {
        let line = format!("scene: {} flushes, {} opaque pieces, {} the game's (bones, moving coordinates), {} copies", counts[0], counts[1], counts[2], counts[3]);
        if check {
            log::info!("{line}, {} of them not the same", counts[4]);
        } else {
            log::debug!("{line}");
        }
    }
    KINDS.set(kinds);
    COUNTS.set(counts);
    if rd(GIVEN) != 0 {
        hook::call_fast(c.cpu, INDICES_DONE, 0, 0, &[]);
        hook::call_fast(c.cpu, VERTICES_DONE, 0, 0, &[]);
        unsafe { mem::write_u32(GIVEN, 0) };
    }
    0
}

pub fn install(cpu: &mut dyn Cpu) {
    let how = std::env::var("WC3RUN_SCENE").unwrap_or_default();
    if how == "0" {
        return;
    }
    let now = unsafe { mem::slice(DRAW_OPAQUE, STARTS.len() as u32) };
    if now != STARTS {
        log::error!("scene: Game.dll's {DRAW_OPAQUE:#x} isn't what's expected");
        return;
    }
    let check = how == "check";
    match hook::switchable(cpu, DRAW_OPAQUE, 0, Arc::new(move |c: &mut Call| draw(c, check)), true) {
        Ok(s) => ORIGINAL.store(s.original, Ordering::Relaxed),
        Err(e) => log::error!("scene: {e}"),
    }
}
