//! The ground, its cliffs and the fog of war drawn: Game.dll 1.26a
//! +0x751d20 (`Terrain_DrawTiles`), +0x760e70 (`Terrain_DrawCliffs`),
//! +0x762720 (`Terrain_DrawFog`), the world's stages 1 and 2.
//!
//! The ground's view (ECX): the pieces the camera sees (+0x110 how many,
//! +0x114), their meshes (+0x14C: +0xC the first, 0x4C bytes each), its
//! flags (+0x970: 1 drawn at all, 0x40 by lines, 0x80 the fog of war's,
//! 0x400 a piece's last layer, 0x8000 drawn whatever the rest say). A
//! mesh: how many vertices (+0x10), positions (+0x14), normals (+0x24),
//! coordinates (+0x34), indices (+0x40 how many, +0x44), a list of
//! triangles. A piece: its layers (+8 how many, +0xC, 0x1C bytes each, one
//! more at +0x14), its cliffs (+0x58, +0x5C, 0x24 each: a list from +0x1C,
//! the next at +4), its fog's texture (+0x78, there +8) and triangles
//! (+0x80, +0x84). A layer: its tile's picture (+0), its place in the
//! order (+4, a byte; 0 not blended, 0xF0 none), its mesh (+0x18). A
//! cliff's kind: its textures (+0xC how many, +0x10, 0x18 each: the
//! picture, at +0x10 the coordinates), vertices (+0x40, +0x44), normals
//! (+0x54), the fog's coordinates (+0x64), parts (+0x70, +0x74, 0x18 each:
//! 3 a list or 4 a strip, +0xC how many indices, +0x10).
//!
//! The game goes through its device for each: in a dungeon 230 draws of the
//! ground, a few triangles each, by a dozen textures, and 80 of the fog of
//! war, each with a small texture of its own. Here the first of each look is
//! drawn by the game and kept; those of its texture that come one after
//! another are one draw of all their triangles (`d3d8::draw_parts`), another
//! texture's the same draw with that texture. The layers go in the game's
//! order (its heap's, to the last of the equal ones: they're blended).
//!
//! Only the picture. `WC3RUN_GROUND=0`: the game's; `=check`: the game draws
//! every one, what ours would have drawn compared with it.

use crate::cpu::{Call, Cpu};
use crate::win::d3d8::{self, Drawn, Part};
use crate::{hook, mem};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

const TILES: (u32, [u8; 6]) = (0x6F75_1D20, [0x83, 0xEC, 0x0C, 0x56, 0x8B, 0xF1]);
const CLIFFS: (u32, [u8; 4]) = (0x6F76_0E70, [0x57, 0x8B, 0xF9, 0xE8]);
/// `thiscall`: the fog of war, the ground's shadows, which; pops 12.
const FOG: (u32, [u8; 5]) = (0x6F76_2720, [0x53, 0x8B, 0xD9, 0xF6, 0x83]);

/// The layers by their order (else piece by piece); the cliffs' normals
/// drawn (both the game's own switches).
const ORDERED: u32 = 0x6FAA_1734;
const NORMALS: u32 = 0x6FAA_1700;
const DEVICE: u32 = 0x6FAC_BD40;
const SET_SKINNED: u32 = 0x6F52_6190;
const SET_FORMAT: u32 = 0x6F52_61B0;
/// (A piece) the lights near it the device's.
const LIGHTS: u32 = 0x6F73_B1C0;
/// (A texture, 0, how it's blended).
const LOOK: u32 = 0x6F72_B330;
const VERTICES: u32 = 0x6F52_6330;
const VERTICES_DONE: u32 = 0x6F52_6450;
/// (What, how many, the indices).
const TRIANGLES: u32 = 0x6F52_6430;

/// The layers' heap filled (`thiscall` the view), its first taken (the
/// heap; where to).
const FILL_HEAP: u32 = 0x6F75_1C70;
const TAKE_HEAP: u32 = 0x6F74_B620;

static ORIGINALS: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];

#[inline]
fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

fn byte(a: u32) -> u8 {
    (unsafe { mem::slice(a, 1) })[0]
}

/// A draw of the game's: its piece (0: no lights asked for it), its texture
/// and how it's blended, its lights (`lit`), its triangles.
struct Item {
    piece: u32,
    look: (u32, u32),
    lit: u32,
    part: Part,
}

/// What one draw differs from another in, but for the picture itself: how
/// it's blended, its lights, its texture's flags and kind.
type Kind = (u32, u32, u32, d3d8::TextureKind);

/// The stages' draws by themselves: how many of the game's, how many of
/// ours, those not the same (the check's).
static COUNTS: Mutex<[u64; 4]> = Mutex::new([0; 4]);

fn lights(cpu: &mut dyn Cpu, piece: u32) {
    if piece != 0 {
        hook::call_fast(cpu, LIGHTS, 0, 0, &[piece]);
    }
}

/// Lit by point lights: with all of the world's by our renderer, whichever
/// the game chose.
const LAMPS: u32 = 1;

/// The lights the game sets for a piece: `LAMPS`, or a number of its own
/// for those without a point one (the sun's, the same all over the map).
fn lit(cpu: &mut dyn Cpu, piece: u32) -> u32 {
    use std::hash::{Hash, Hasher};
    lights(cpu, piece);
    // The device's: whether it's on, whether it's a point's, the rest.
    let at = rd(DEVICE) + 0x22C;
    let mut h = std::hash::DefaultHasher::new();
    for l in (0..8).map(|i| at + 0x24 * i).filter(|&l| rd(l) != 0) {
        if rd(l + 4) != 0 {
            return LAMPS;
        }
        unsafe { mem::slice(l, 0x24) }.hash(&mut h);
    }
    h.finish() as u32 | 2
}

/// The game's draw of an item, everything set anew.
fn game(cpu: &mut dyn Cpu, i: &Item) {
    lights(cpu, i.piece);
    hook::call_fast(cpu, LOOK, i.look.0, 0, &[i.look.1]);
    let p = &i.part;
    hook::call_fast(cpu, VERTICES, p.vertices, p.positions, &[0xC, p.normals, 0xC, 0, 0, 0, 0, p.uv, 8, 0, 0]);
    hook::call_fast(cpu, TRIANGLES, 3 + p.strip as u32, p.count, &[p.indices]);
    hook::call_fast(cpu, VERTICES_DONE, 0, 0, &[]);
}

/// A texture of the game's made ready, as before each draw with it: D3D's.
fn ready(cpu: &mut dyn Cpu, t: u32) -> u32 {
    let device = rd(DEVICE);
    let table = rd(device);
    hook::call_fast(cpu, rd(table), device, table, &[t]);
    rd(t + 0x30)
}

fn draw(cpu: &mut dyn Cpu, items: &mut [Item], check: bool) {
    let mut before = (0, 0);
    for i in items.iter_mut().filter(|i| i.piece != 0) {
        if before.0 != i.piece {
            before = (i.piece, lit(cpu, i.piece));
        }
        i.lit = before.1;
    }
    let items = &*items;
    let Some(last) = items.last() else { return };
    hook::call_fast(cpu, SET_SKINNED, 0, 0, &[]);
    hook::call_fast(cpu, SET_FORMAT, 2, 0, &[]);
    let mut kinds: HashMap<Kind, Drawn> = HashMap::new();
    let (mut ours, mut bad) = (0, 0);
    for run in items.chunk_by(|a, b| a.look == b.look && a.lit == b.lit && !check) {
        let (first, parts) = (&run[0], run.iter().map(|i| i.part).collect::<Vec<_>>());
        let texture = ready(cpu, first.look.0);
        let kind = d3d8::texture_kind(texture).map(|k| (first.look.1, first.lit, rd(first.look.0 + 0x20), k));
        let alike = first.lit != LAMPS;
        let known = kind.as_ref().and_then(|k| kinds.get(k));
        if check {
            let mine = known.and_then(|d| d3d8::parted(d, texture, &parts, alike));
            d3d8::keep();
            game(cpu, first);
            let mut theirs = d3d8::kept();
            if let (Some(mine), [theirs]) = (mine, &theirs[..]) {
                match d3d8::same_triangles(&mine, theirs) {
                    Ok(true) => ours += 1,
                    Ok(false) => {}
                    Err(e) => {
                        bad += 1;
                        if COUNTS.lock().unwrap()[3] + bad <= 20 {
                            log::error!("ground: stage {}, {:?}: {e}", super::stages::current(), first.look);
                        }
                    }
                }
            }
            if let (Some(k), Some(d), 1) = (kind, theirs.pop(), theirs.len() + 1) {
                kinds.entry(k).or_insert(d);
            }
            continue;
        }
        if known.is_some_and(|d| d3d8::draw_parts(d, texture, &parts, alike, false)) {
            ours += run.len() as u64;
            continue;
        }
        d3d8::keep();
        game(cpu, first);
        let mut kept = d3d8::kept();
        let drawn = if kept.len() == 1 { kept.pop() } else { None };
        if run.len() > 1 {
            if drawn.as_ref().is_some_and(|d| d3d8::draw_parts(d, texture, &parts, alike, true)) {
                ours += run.len() as u64 - 1;
            } else {
                run[1..].iter().for_each(|i| game(cpu, i));
            }
        }
        if let (Some(k), Some(d)) = (kind, drawn) {
            kinds.insert(k, d);
        }
    }
    // What's set after the last, as the game leaves it.
    lights(cpu, last.piece);
    hook::call_fast(cpu, LOOK, last.look.0, 0, &[last.look.1]);
    let mut n = COUNTS.lock().unwrap();
    n[0] += 1;
    n[1] += items.len() as u64;
    n[2] += ours;
    n[3] += bad;
    if n[0].is_multiple_of(3000) {
        let line = format!("ground: {} draws, {} ours{}", n[1], n[2], if check { format!(", {} not the same", n[3]) } else { String::new() });
        if check {
            log::info!("{line}");
        } else {
            log::debug!("{line}");
        }
    }
}

/// The pieces the camera sees.
fn pieces(view: u32) -> impl Iterator<Item = u32> {
    let (n, at) = (rd(view + 0x110), rd(view + 0x114));
    (0..n).map(move |i| rd(at + 4 * i))
}

/// Whether the ground's drawn, and as it always is: no lines, no meshes in
/// buffers of their own (the game's ways never taken in 1.26a).
fn plain(view: u32) -> bool {
    let flags = rd(view + 0x970);
    d3d8::copies() && flags & 0x8041 == 1 && rd(rd(view + 0x14C)) == 0 && rd(view + 0x150) == 0
}

fn mesh(view: u32, n: u32) -> u32 {
    rd(rd(view + 0x14C) + 0xC) + 0x4C * n
}

/// The layers in the order they're drawn in: pushed in the game's heap
/// (+0x74b5c0) and taken from it (+0x74b620), by their byte alone.
fn ordered(all: Vec<(u32, u32, u8)>) -> Vec<(u32, u32, u8)> {
    let mut h = vec![(0, 0, 0)];
    for x in all {
        h.push(x);
        let mut i = h.len() - 1;
        while i > 1 && h[i / 2].2 >= x.2 {
            h[i] = h[i / 2];
            i /= 2;
        }
        h[i] = x;
    }
    let mut out = Vec::with_capacity(h.len());
    while h.len() > 1 {
        out.push(h[1]);
        let x = h.pop().expect("more than one");
        let last = h.len();
        if last < 2 {
            break;
        }
        // `last`: where x was; the game looks at it as at any other.
        let (mut i, half) = (1, (last - 1) / 2);
        while i <= half {
            let mut child = 2 * i;
            if child < last - 1 && h[child + 1].2 <= h[child].2 {
                child += 1;
            }
            if x.2 <= h[child].2 {
                break;
            }
            h[i] = h[child];
            i = child;
        }
        h[i] = x;
    }
    out
}

/// The check: the game's own heap filled and emptied, in the same order?
fn same_order(cpu: &mut dyn Cpu, view: u32, ours: &[(u32, u32, u8)]) {
    hook::call_fast(cpu, FILL_HEAP, view, 0, &[]);
    let heap = view + 0x154;
    let mut n = 0;
    while rd(heap + 0x1C) > 1 {
        let at = rd(heap + 0xC);
        let theirs = (rd(at + 8), rd(at + 12));
        if ours.get(n).map(|o| (o.0, o.1)) != Some(theirs) {
            log::error!("ground: another layer in the order at {n} of {}", ours.len());
            return;
        }
        // (What's taken is written to its first place, never used.)
        hook::call_fast(cpu, TAKE_HEAP, heap, 0, &[at]);
        n += 1;
    }
    if n != ours.len() {
        log::error!("ground: {} layers in the order, the game's {n}", ours.len());
    }
}

fn tiles(c: &mut Call, check: bool) -> u64 {
    let view = c.ecx;
    if !plain(view) || rd(ORDERED) == 0 {
        return hook::call_fast(c.cpu, ORIGINALS[0].load(Ordering::Relaxed), view, c.edx, &[]) as u64;
    }
    let more = rd(view + 0x970) & 0x400 != 0;
    let mut layers = Vec::new();
    for p in pieces(view) {
        let own = (0..rd(p + 8)).map(|i| rd(p + 0xC) + 0x1C * i);
        layers.extend(own.chain(more.then_some(p + 0x14)).map(|l| (p, l, byte(l + 4))).filter(|l| l.2 != 0xF0));
    }
    let layers = ordered(layers);
    if check {
        same_order(c.cpu, view, &layers);
    }
    let mut items = Vec::with_capacity(layers.len());
    let (mut order, mut look) = (0xF0, None);
    for (piece, layer, at) in layers {
        let new = std::mem::replace(&mut order, at) != at;
        let n = rd(layer + 0x18);
        if n == u32::MAX {
            continue;
        }
        let m = mesh(view, n);
        if rd(m + 0x40) == 0 {
            continue;
        }
        // (Only the order's first sets it: not, if it has no triangles.)
        if new {
            look = Some((rd(rd(layer) + 0xC), if at == 0 { 0 } else { 2 }));
        }
        let Some(look) = look else { continue };
        items.push(Item { piece, look, lit: 0, part: Part { vertices: rd(m + 0x10), positions: rd(m + 0x14), normals: rd(m + 0x24), uv: rd(m + 0x34), strip: false, count: rd(m + 0x40), indices: rd(m + 0x44) } });
    }
    draw(c.cpu, &mut items, check);
    0
}

/// A piece's cliffs' kinds.
fn cliffs_of(piece: u32) -> impl Iterator<Item = u32> {
    let at = rd(piece + 0x5C);
    let next = |a: u32| (a as i32 > 0).then_some(a);
    (0..rd(piece + 0x58)).flat_map(move |i| std::iter::successors(next(rd(at + 0x24 * i + 0x1C)), move |&a| next(rd(a + 4))))
}

/// A cliff's parts, by these coordinates.
fn parts_of(cliff: u32, uv: u32) -> impl Iterator<Item = Part> {
    let at = rd(cliff + 0x74);
    (0..rd(cliff + 0x70)).map(move |i| at + 0x18 * i).map(move |p| Part {
        vertices: rd(cliff + 0x40),
        positions: rd(cliff + 0x44),
        normals: rd(cliff + 0x54),
        uv,
        strip: rd(p) == 4,
        count: rd(p + 0xC),
        indices: rd(p + 0x10),
    })
}

fn cliffs(c: &mut Call, check: bool) -> u64 {
    let view = c.ecx;
    if !plain(view) || rd(NORMALS) != 0 {
        return hook::call_fast(c.cpu, ORIGINALS[1].load(Ordering::Relaxed), view, c.edx, &[]) as u64;
    }
    let mut items = Vec::new();
    for piece in pieces(view) {
        for cliff in cliffs_of(piece) {
            for t in (0..rd(cliff + 0xC)).map(|i| rd(cliff + 0x10) + 0x18 * i) {
                let look = (rd(rd(t) + 0xC), 2);
                items.extend(parts_of(cliff, rd(t + 0x10)).map(|part| Item { piece, look, lit: 0, part }));
            }
        }
    }
    draw(c.cpu, &mut items, check);
    if let Some(p) = pieces(view).last() {
        lights(c.cpu, p);
    }
    0
}

fn fog(c: &mut Call, check: bool) -> u64 {
    let view = c.ecx;
    let mut args = [c.arg(0), c.arg(1), c.arg(2)];
    if args[0] != 0 && plain(view) && rd(view + 0x970) & 0x80 != 0 {
        let mut items = Vec::new();
        for p in pieces(view).filter(|&p| rd(p) != u32::MAX) {
            let look = (rd(rd(p + 0x78) + 8), 2);
            if rd(p + 0x80) != 0 {
                let m = mesh(view, rd(p));
                items.push(Item { piece: 0, look, lit: 0, part: Part { vertices: rd(m + 0x10), positions: rd(m + 0x14), normals: rd(m + 0x24), uv: rd(m + 0x34), strip: false, count: rd(p + 0x80), indices: rd(p + 0x84) } });
            }
            for cliff in cliffs_of(p) {
                items.extend(parts_of(cliff, rd(cliff + 0x64)).map(|part| Item { piece: 0, look, lit: 0, part }));
            }
        }
        draw(c.cpu, &mut items, check);
        args[0] = 0;
    }
    hook::call_fast(c.cpu, ORIGINALS[2].load(Ordering::Relaxed), view, c.edx, &args) as u64
}

pub fn install(cpu: &mut dyn Cpu) {
    let how = std::env::var("WC3RUN_GROUND").unwrap_or_default();
    if how == "0" {
        return;
    }
    let check = how == "check";
    type Ours = fn(&mut Call, bool) -> u64;
    let hooks: [(u32, &[u8], u16, Ours); 3] = [(TILES.0, &TILES.1, 0, tiles), (CLIFFS.0, &CLIFFS.1, 0, cliffs), (FOG.0, &FOG.1, 12, fog)];
    for ((at, starts, pop, ours), original) in hooks.into_iter().zip(&ORIGINALS) {
        let now = unsafe { mem::slice(at, starts.len() as u32) };
        // A chain of calls may already be ours there (`call_chains`).
        if now != starts && now[0] != 0xE9 {
            log::error!("ground: Game.dll's {at:#x} isn't what's expected");
            continue;
        }
        match hook::switchable(cpu, at, pop, Arc::new(move |c: &mut Call| ours(c, check)), true) {
            Ok(s) => original.store(s.original, Ordering::Relaxed),
            Err(e) => log::error!("ground: {at:#x}: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The heap's order: by the byte, all there.
    #[test]
    fn in_order() {
        let all: Vec<_> = (0..200u32).map(|i| (i, i, (i * 7 % 11) as u8)).collect();
        let out = ordered(all.clone());
        assert!(out.windows(2).all(|w| w[0].2 <= w[1].2));
        let mut ids: Vec<_> = out.iter().map(|x| x.0).collect();
        ids.sort();
        assert_eq!(ids, (0..200).collect::<Vec<_>>());
    }
}
