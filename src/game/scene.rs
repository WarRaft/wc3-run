//! The scene's models drawn: Game.dll 1.26a +0x50b1a0
//! (`Scene_DrawOpaque`) and +0x50b3a0 (`Scene_DrawTranslucent`), two lists
//! of what the world's stages put there (`stages`), sorted and drawn at
//! the scene's flush.
//!
//! An opaque entry (0x14 bytes): the piece (+0), its flags (+4; both low
//! bits: all its layers at once, else the one +8), its order in the geoset
//! (+0xC), its layer's look (+0x10: 0x18 bytes, the texture at +0xC). A
//! translucent one (0x18 bytes): what it is (+0; 0 a piece with all its
//! layers, the rest particles, ribbons and others of their own), its
//! priority (+4), how far it is, squared (+8), the thing (+0xC): the lower
//! priorities first, the farther first.
//!
//! A piece: its matrix (+8, a number in the table 0x6FACBC68, -1 none), its
//! geoset (+0xC), hidden (+0x10, the translucent's), its model's instance
//! (+0x14). A geoset: how many vertices (+0xC), positions (+0x10), normals
//! (+0x58), each one's bone (+0x4C, +0x48 how many), coordinates (+0x94),
//! indices (+0xC8, +0xCC, +0xE0), +0x104 a vertex's bones (none: the
//! piece's matrix moves it; one: the matrices from the piece's on are its
//! bones', +0xF0 how many), +0x108 its material in the instance's (+0x30),
//! +0x11C its colour in the instance's (+0x20, 0x10 each). A material: how
//! many looks (+0xC), where (+0x10, 0x24 bytes each: at +4 the 0x18 the
//! device is given), its layers (+0x38). A layer (0x2C bytes): the numbers
//! of its coordinates' matrices (+0xC, from the instance's +0xA0, used if
//! +0x24 is 12 or more and the instance's +0x94 has 0x10), of its alpha in
//! the instance's (+0x50) at +0x1C.
//!
//! The game goes through its device for each: lights, states, vertices
//! written in a buffer, though in a dungeon 350 opaque pieces are 40
//! different ones at different places. Here the first of each kind in a
//! flush is drawn by the game and what it drew kept (`d3d8::Drawn`); the
//! others are that with their own matrix: no states asked, no vertices
//! written, and those that come one after another are one draw of several
//! copies (`d3d8::draw_run`). The kind is everything the game's draw reads but the matrix
//! (`kind`), so nothing of its materials is guessed here. A piece with bones
//! is a copy with its own bones' matrices (`d3d8::skin`).
//!
//! Only the picture: nothing here is read by the game's state.
//! `WC3RUN_SCENE=0`: the game's loops; `=check`: the game draws every one,
//! what ours would have drawn compared with it (its log every 1000
//! flushes), and the translucent's order with its.

use crate::cpu::{Call, Cpu};
use crate::win::d3d8::{self, Drawn, Place};
use crate::{hook, mem};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

const DRAW_TRANSLUCENT: u32 = 0x6F50_B3A0;
const TRANSLUCENT_STARTS: [u8; 9] = [0x8B, 0x0D, 0xF0, 0xBB, 0xAC, 0x6F, 0x81, 0xF9, 0x10];
/// Its things drawn: a piece (EAX it, EDI the instance), then what's of
/// their own (ECX it), and one with ESI it.
const DRAW_PIECE: u32 = 0x6F50_B120;
const DRAW_OTHERS: [u32; 3] = [0x6F4F_4D70, 0x6F4F_4630, 0x6F7E_6460];
const DRAW_OBJECT: u32 = 0x6F50_8620;
const TRANSLUCENT_COUNT: u32 = 0x6FAC_BBF0;
const TRANSLUCENT_LIST: u32 = 0x6FAC_BBF4;
const TRANSLUCENT_DRAWN: u32 = 0x6FAC_BBCC;
/// The game's sort, for the check: its own array, `qsort`, what compares.
const SORTED: u32 = 0x6FAB_8348;
const QSORT: u32 = 0x6F86_D3C0;
const FARTHER: u32 = 0x6F50_86D0;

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
static TRANSLUCENT_ORIGINAL: AtomicU32 = AtomicU32::new(0);

#[inline]
fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

fn words<const N: usize>(a: u32) -> [u32; N] {
    std::array::from_fn(|i| rd(a + 4 * i as u32))
}

/// All that the game's draw of a piece reads, its matrix aside.
type Kind = Vec<u32>;

/// A piece's kind: `of` what the list says of it (its stage, flags), one
/// of its layers or all. None: the game's to draw.
fn kind(piece: u32, of: &[u32], layer: Option<u32>) -> Option<Kind> {
    let (geoset, instance) = (rd(piece + 0xC), rd(piece + 0x14));
    let states = rd(instance + 0x94);
    let bones = rd(geoset + 0x104);
    if bones != 0 && (!d3d8::skin::on_gpu() || rd(piece + 8) == u32::MAX) {
        return None;
    }
    let material = rd(rd(instance + 0x30) + 4 * rd(geoset + 0x108));
    let layers = rd(material + 0x38);
    let (n, first) = (rd(layers + 0xC), rd(layers + 0x10));
    let (looks, look) = (rd(material + 0xC), rd(material + 0x10));
    if n > 16 || looks > 16 || layer.is_some_and(|l| l >= n || l >= looks) {
        return None;
    }
    let mut k = Vec::with_capacity(96);
    k.extend_from_slice(of);
    k.extend([states, n, looks, bones]);
    // Its colours, its vertices and indices.
    k.extend(words::<2>(rd(instance + 0x20) + 0x10 * rd(geoset + 0x11C)));
    k.extend([0xC, 0x10, 0x48, 0x4C, 0x58, 0x94, 0xC8, 0xCC, 0xE0].map(|at| rd(geoset + at)));
    // Its material: the looks' and the layers' own words (each instance
    // has a copy of the same: where it is isn't in the kind).
    let (alphas, moved) = (rd(instance + 0x50), rd(instance + 0xA0));
    for i in layer.map_or(0..n.min(looks), |l| l..l + 1) {
        k.extend(words::<9>(look + 0x24 * i));
        let l = words::<11>(first + 0x2C * i);
        k.extend(l);
        k.push(unsafe { mem::slice(alphas + l[7], 1) }[0] as u32);
        for c in 0..2 {
            if states & 0x10 != 0 && l[9 + c] as i32 >= 12 {
                if moved == u32::MAX {
                    return None;
                }
                k.extend(words::<12>(rd(MATRICES) + 0x30 * (moved + l[3 + c])));
            }
        }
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

/// Where a piece is: its matrix, or its bones' (one after another there).
fn place(piece: u32) -> Place {
    if rd(rd(piece + 0xC) + 0x104) != 0 { Place::Bones(rd(MATRICES) + 0x30 * rd(piece + 8)) } else { Place::World(matrix(piece)) }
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

/// What a flush has drawn, by kinds, and the check's counts.
#[derive(Default)]
struct Pieces {
    kinds: HashMap<Kind, Vec<Drawn>>,
    /// Copies of one kind come one after another, not drawn yet: the kind,
    /// their matrices, their entries.
    run: (Kind, Vec<[f32; 16]>, Vec<u32>),
    flushes: u64,
    /// Opaque, translucent: the entries, the pieces with bones, what
    /// isn't a piece, the copies, those not the same (the check's).
    counts: [[u64; 5]; 2],
}

/// What the lists differ in: an entry's piece, its stage made the current
/// one, the game's draw of it.
struct List {
    nth: usize,
    piece: fn(u32) -> u32,
    stage: fn(u32) -> u32,
    game: fn(&mut dyn Cpu, u32),
}

const OPAQUE: List = List { nth: 0, piece: rd, stage: super::stages::opaque, game };
const TRANSLUCENT: List = List { nth: 1, piece: |e| rd(e + 0xC), stage: super::stages::translucent, game: game_translucent };

/// The copies that wait drawn (`d3d8::draw_run`), one by one if they can't
/// be together. `then`: the entry drawn next.
fn run_over(c: &mut Call, p: &mut Pieces, list: &List, then: Option<u32>) {
    if p.run.1.is_empty() {
        return;
    }
    let (k, places, entries) = std::mem::take(&mut p.run);
    if p.kinds.get(&k).is_some_and(|drawn| d3d8::draw_run(drawn, &places)) {
        p.counts[list.nth][3] += places.len() as u64;
        return;
    }
    for e in entries {
        (list.stage)(e);
        piece(c, p, list, e, k.clone(), false);
    }
    if let Some(e) = then {
        (list.stage)(e);
    }
}

/// A piece to be drawn: with the copies before it if it's another of them.
fn next(c: &mut Call, p: &mut Pieces, list: &List, entry: u32, k: Kind, check: bool) {
    let same = !p.run.1.is_empty() && p.run.0 == k;
    if !same {
        run_over(c, p, list, Some(entry));
    }
    if !check
        && (same || p.kinds.contains_key(&k))
        && let Place::World(m) = place((list.piece)(entry))
    {
        p.run.0 = k;
        p.run.1.push(m);
        p.run.2.push(entry);
        return;
    }
    piece(c, p, list, entry, k, check);
}

thread_local! {
    static PIECES: RefCell<Pieces> = RefCell::default();
}

/// A piece drawn: `game`'s draw kept as its kind's first, or a copy of it.
fn piece(c: &mut Call, p: &mut Pieces, list: &List, entry: u32, k: Kind, check: bool) {
    let count = &mut p.counts[list.nth];
    let place = place((list.piece)(entry));
    if let Some(drawn) = p.kinds.get(&k) {
        if check {
            let ours = d3d8::copied(drawn, place);
            d3d8::keep();
            (list.game)(c.cpu, entry);
            let theirs = d3d8::kept();
            // (None, false: another batch, nothing to compare.)
            let same = ours.map_or(Ok(false), |o| d3d8::same(&o, &theirs));
            if same != Ok(false) {
                count[3] += 1;
            }
            if let Err(e) = same {
                count[4] += 1;
                if count[4] <= 20 {
                    log::error!("scene: a copy of list {}, stage {}: {e}", list.nth, k[0]);
                }
            }
            return;
        }
        if d3d8::draw_copies(drawn, place) {
            count[3] += 1;
            return;
        }
    }
    d3d8::keep();
    (list.game)(c.cpu, entry);
    p.kinds.insert(k, d3d8::kept());
}

fn opaque(c: &mut Call, check: bool) -> u64 {
    if !d3d8::copies() {
        return hook::call_fast(c.cpu, ORIGINAL.load(Ordering::Relaxed), c.ecx, c.edx, &[]) as u64;
    }
    let n = rd(COUNT).min(MOST);
    if n == 0 {
        return 0;
    }
    unsafe { mem::write_u32(DRAWN, n) };
    let list = rd(LIST);
    let mut entries: Vec<_> = (0..n).map(|i| list + 0x14 * i).map(|e| (order(e), e)).collect();
    entries.sort();
    let mut p = PIECES.take();
    p.counts[0][0] += n as u64;
    // Those of one place in the order (one geoset's, however the game's
    // sort left them) by their kinds: copies come together.
    let mut all: Vec<((u32, [u32; 9]), usize, u32, Option<Kind>)> = Vec::with_capacity(entries.len());
    let mut from = 0;
    for (order, entry) in entries {
        let stage = super::stages::opaque(entry);
        let [at, flags, layer] = words::<3>(entry);
        let flags = flags & 3;
        let mut of = [stage, flags, layer, 0, 0, 0, 0, 0, 0];
        of[3..].copy_from_slice(&words::<6>(rd(entry + 0x10)));
        let k = kind(at, &of, (flags != 3).then_some(layer));
        if all.get(from).is_some_and(|f| f.0 != order) {
            from = all.len();
        }
        let first = all[from..].iter().position(|x| x.3 == k && k.is_some()).map_or(all.len(), |i| all[from + i].1);
        all.push((order, first, entry, k));
    }
    all.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    for (_, _, entry, k) in all {
        super::stages::opaque(entry);
        match k {
            Some(k) => next(c, &mut p, &OPAQUE, entry, k, check),
            None => {
                run_over(c, &mut p, &OPAQUE, Some(entry));
                p.counts[0][1] += 1;
                game(c.cpu, entry);
            }
        }
    }
    run_over(c, &mut p, &OPAQUE, None);
    p.kinds.clear();
    PIECES.set(p);
    if rd(GIVEN) != 0 {
        hook::call_fast(c.cpu, INDICES_DONE, 0, 0, &[]);
        hook::call_fast(c.cpu, VERTICES_DONE, 0, 0, &[]);
        unsafe { mem::write_u32(GIVEN, 0) };
    }
    0
}

/// The game's draw of a translucent entry.
fn game_translucent(cpu: &mut dyn Cpu, entry: u32) {
    let [what, _, _, thing, ecx, edx] = words::<6>(entry);
    let none = hook::Regs32::default();
    match what {
        0 => {
            let edi = rd(thing + 0x14);
            hook::call_regs_eax(cpu, DRAW_PIECE, thing, hook::Regs32 { edi, ..none }, &[]);
        }
        1..=3 => {
            hook::call_fast(cpu, DRAW_OTHERS[what as usize - 1], thing, 0, &[]);
        }
        4 => {
            hook::call_regs(cpu, DRAW_OBJECT, hook::Regs32 { esi: thing, ..none }, &[]);
        }
        5 => {
            hook::call_fast(cpu, thing, ecx, edx, &[]);
        }
        _ => {}
    }
    hook::call_fast(cpu, RESET_COORDINATES, 0, 0, &[0]);
}

fn translucent(c: &mut Call, check: bool) -> u64 {
    if !d3d8::copies() {
        return hook::call_fast(c.cpu, TRANSLUCENT_ORIGINAL.load(Ordering::Relaxed), c.ecx, c.edx, &[]) as u64;
    }
    let n = rd(TRANSLUCENT_COUNT).min(MOST);
    unsafe { mem::write_u32(TRANSLUCENT_DRAWN, n) };
    let list = rd(TRANSLUCENT_LIST);
    // Those as far as one another in the list's order, as the game's.
    let mut entries: Vec<_> = (0..n).map(|i| list + 0x18 * i).map(|e| (rd(e + 4) as i32, f32::from_bits(rd(e + 8)), e)).collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    if check && n > 0 {
        for i in 0..n {
            unsafe { mem::write_u32(SORTED + 4 * i, list + 0x18 * i) };
        }
        c.cpu.call(rd(QSORT), &[SORTED, n, 4, FARTHER]);
        if let Some(i) = (0..n).find(|i| rd(SORTED + 4 * i) != entries[*i as usize].2) {
            log::error!("scene: the translucent's order: another at {i} of {n}");
        }
    }
    let mut p = PIECES.take();
    p.flushes += 1;
    p.counts[1][0] += n as u64;
    for (_, _, entry) in entries {
        let stage = super::stages::translucent(entry);
        let at = rd(entry + 0xC);
        if rd(entry) != 0 {
            p.counts[1][2] += 1;
        } else if rd(at + 0x10) != 0 {
            continue;
        } else if let Some(k) = kind(at, &[stage, u32::MAX], None) {
            next(c, &mut p, &TRANSLUCENT, entry, k, check);
            continue;
        } else {
            p.counts[1][1] += 1;
        }
        run_over(c, &mut p, &TRANSLUCENT, Some(entry));
        game_translucent(c.cpu, entry);
    }
    run_over(c, &mut p, &TRANSLUCENT, None);
    p.kinds.clear();
    if p.flushes.is_multiple_of(1000) {
        let line = |[all, bones, others, copies, bad]: [u64; 5]| format!("{all} ({bones} with bones, {others} not pieces, {copies} copies{})", if check { format!(", {bad} not the same") } else { String::new() });
        let line = format!("scene: {} flushes; opaque {}; translucent {}", p.flushes, line(p.counts[0]), line(p.counts[1]));
        if check {
            log::info!("{line}");
        } else {
            log::debug!("{line}");
        }
    }
    PIECES.set(p);
    0
}

pub fn install(cpu: &mut dyn Cpu) {
    let how = std::env::var("WC3RUN_SCENE").unwrap_or_default();
    if how == "0" {
        return;
    }
    let check = how == "check";
    type Ours = fn(&mut Call, bool) -> u64;
    let hooks: [(u32, &[u8], Ours, &AtomicU32); 2] = [(DRAW_OPAQUE, &STARTS, opaque, &ORIGINAL), (DRAW_TRANSLUCENT, &TRANSLUCENT_STARTS, translucent, &TRANSLUCENT_ORIGINAL)];
    for (at, starts, ours, original) in hooks {
        if unsafe { mem::slice(at, starts.len() as u32) } != starts {
            log::error!("scene: Game.dll's {at:#x} isn't what's expected");
            continue;
        }
        match hook::switchable(cpu, at, 0, Arc::new(move |c: &mut Call| ours(c, check)), true) {
            Ok(s) => original.store(s.original, Ordering::Relaxed),
            Err(e) => log::error!("scene: {at:#x}: {e}"),
        }
    }
}
