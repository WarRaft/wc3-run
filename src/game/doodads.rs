//! Doodads: Reforged's natives of them by their numbers
//! (docs/reforged-api.md), UjAPI's by their handles (docs/ujapi.md, where
//! ours differ too). A doodad's one of the map's (war3map.doo) by its place
//! in the game's list, or one a script made, after them. No agent: its
//! handle's a number of ours (`sprites::Key::Doodad`), and it's a `war3image`
//! too ([`or_own`]).
//!
//! The game draws a doodad straight by its model's instance, no sprite, and
//! has an instance only of those in view: so what's set is kept here, put on
//! the instance as it's made (`on_instance`, `on_begin`), and what a getter
//! gives is what's been set or what its type and file say: the same on every
//! machine. A number stays its doodad's: one removed leaves it empty.
//!
//! A save has of the game only the animations and what's hidden, of the
//! map's own alone (one the map hasn't would be written past the list as
//! it's loaded: `on_save` tells it of none); all the rest is ours, done again
//! in order after a load.

use super::features::Native;
use super::handlelists::{self, BY_CODE, BY_FILTER};
use super::model_parts::{self, Parts};
use super::reforged_camera::text;
use super::reforged_effects::Look;
use super::sprites::{self, Key, Which};
use super::war3images::{bits, degrees, location, number};
use super::{frames, inspector, reforged_units as units, unit_ways};
use crate::cpu::{Call, Cpu};
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// The map's doodads: how many, where they are, one's size; the types'
/// table (the destructables' is the next); one's number, type (its bytes the
/// other way), variation, place, angle, scales, its model's instance, flags.
const WORLD: u32 = 0x6FAA_E794;
const COUNT: u32 = 0x10;
const LIST: u32 = 0x14;
const DOODAD: u32 = 0x188;
const TYPES: u32 = 0xF4;
const M_VARIATIONS: u32 = 0xDC;
const D_INDEX: u32 = 0;
const D_TYPE: u32 = 4;
const D_VARIATION: u32 = 8;
const D_PLACE: u32 = 0xC;
const D_ANGLE: u32 = 0x18;
const D_SCALE: u32 = 0x1C;
const D_INSTANCE: u32 = 0x58;
/// Its colour (ARGB, its type's own), which the game draws it by, the fog's
/// and the water's over it.
const D_COLOUR: u32 = 0x80;
const D_FLAGS: u32 = 0x84;
/// Of its animation: what it's doing (5 to 7: one it was given by name), which
/// of the world's list is its (whether by chance, its name).
const D_DOING: u32 = 0x150;
const D_NAMED: u32 = 0x154;
const NAMED: u32 = 0x148;
const ONE_NAMED: u32 = 0x6C;
/// Flags: it has no model's file; its height's its own, whatever the
/// ground; hidden.
const NO_MODEL: u32 = 0x10;
const OWN_HEIGHT: u32 = 8;
const HIDDEN: u32 = 0x800_0000;

/// Whether a type's in a table (thiscall: the type, 1, 0).
const HAS_TYPE: u32 = 0x6F6F_EFB0;
/// Theirs (thiscall: the world): one added (type, variation, x, y, z, angle,
/// three scales; 0, 0, 0, flags: 0x10, and `OWN_HEIGHT`), taken out before a
/// change and put after it (the doodad; what's changed); told when its
/// animation ends (the doodad); in a circle (where its x and y are, the
/// radius, the list to, the type, whether by how near), in a rect (4 floats'
/// place, the list to, the type); one's animation (its number, the name,
/// whether by chance, 0).
const ADD: u32 = 0x6F78_33D0;
const TAKE_OUT: u32 = 0x6F77_F3F0;
const PUT_BACK: u32 = 0x6F77_F4E0;
const LISTEN: u32 = 0x6F77_1CC0;
const IN_CIRCLE: u32 = 0x6F77_98F0;
const IN_RECT: u32 = 0x6F77_9BD0;
const ANIMATE: u32 = 0x6F77_91B0;
/// What's changed: its place, its looks (all it has is let go), its model.
const PLACE: u32 = 1;
const LOOKS: u32 = 8;
const MODEL: u32 = 0x10;
/// Theirs, ours around them: one's model just made (the doodad), its textures
/// of no player put (the doodad), its
/// animation begun, as it's made or the last has ended (the doodad), its
/// model's file (the doodad, where to, how much room), its matrix (the
/// doodad, where to), what a save has of them (the save), one in view
/// coloured each frame (the doodad; 0x1000 of its flags: not seen, and 0x80:
/// drawn all the same).
const INSTANCE_MADE: u32 = 0x6F77_1870;
const REPLACED: u32 = 0x6F77_C680;
const ANIMATION_BEGUN: u32 = 0x6F77_7870;
const MODEL_FILE: u32 = 0x6F77_17F0;
const MATRIX: u32 = 0x6F77_5510;
const SAVED: u32 = 0x6F77_9370;
const COLOURED: u32 = 0x6F77_7D00;
const UNSEEN: u32 = 0x1000;
const SEEN_ALL: u32 = 0x80;

/// An instance's: its animation (thiscall: 0; EDX which), its time (so: ms),
/// how many it has, its speed (EDX 1: with what's on it; a real), its time
/// stopped (EDX whether), its alpha (DL; 1).
const SET_ANIMATION: u32 = 0x6F50_C2E0;
const SET_TIME: u32 = 0x6F50_D560;
const ANIMATIONS: u32 = 0x6F50_C350;
const SET_SPEED: u32 = 0x6F50_D480;
const STOP: u32 = 0x6F50_D8C0;
const SET_ALPHA: u32 = 0x6F50_7740;
/// An instance's animations: the model's (how many at +0x1C, the list at
/// +0x18: from, to).
const ANIMATED: u32 = 0x98;
const ITS_MODEL: u32 = 0x44;
const INTERVALS: u32 = 0x18;
const INTERVAL: u32 = 0x8C;

/// A sprite's player's colour (fastcall: the sprite, -1; the colour), of
/// which it asks the instance alone.
const SPRITE_COLOR: u32 = 0x6F31_4C80;
const SPRITE_INSTANCE: u32 = 0x20;
/// A rect by its handle, its sides; memory let go.
const RECT_OF: u32 = 0x6F3B_DB90;
const RECT: u32 = 0x24;
const FREE: u32 = 0x6F6E_B558;
const N_LOCATION: u32 = 0x6F3D_03B0;

/// By its number, by its name (whether by chance).
#[derive(Clone, PartialEq, Debug)]
enum Play {
    Number(u32),
    Named(String, bool),
}

/// What's been set of one.
#[derive(Clone, Default, PartialEq, Debug)]
struct State {
    /// Where, and whether whatever the ground.
    place: Option<([f32; 3], bool)>,
    /// Radians: its angle; the pitch, the roll.
    yaw: Option<f32>,
    lean: [f32; 2],
    /// By the axes, in the place of its own; over them.
    size: Option<[f32; 3]>,
    scale: Option<f32>,
    speed: Option<f32>,
    /// ARGB.
    tint: Option<u32>,
    player: Option<u32>,
    model: String,
    textures: Vec<(Which, String)>,
    /// None: as the game has it.
    play: Option<Play>,
    next: Vec<Play>,
    offset: Option<f32>,
    frozen: bool,
    /// Of one made alone: the map's the game keeps.
    hidden: bool,
    removed: bool,
}

/// One made: its type, its variation, where, its angle (radians).
#[derive(Clone, PartialEq, Debug)]
struct Made {
    of: u32,
    variation: u32,
    place: [f32; 3],
    own_height: bool,
    angle: f32,
}

#[derive(Default)]
struct Kept {
    states: BTreeMap<u32, State>,
    /// Those changed as they were: the angle, the scales. (The same after a
    /// load: not in a save.)
    were: BTreeMap<u32, [f32; 4]>,
    /// How many the map has, once one's made; the ones made, in order.
    own: Option<u32>,
    made: Vec<Made>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
static HOOKS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());
/// Whose animation begins anew (its model's just made, it's been given one):
/// not by the last's end.
static ANEW: Mutex<Option<u32>> = Mutex::new(None);

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(KEPT.lock().unwrap().get_or_insert_default())
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

fn with<R>(words: &[u32], f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(words.len() as u32 * 4);
    words.iter().zip(0..).for_each(|(w, i)| wr(at + i * 4, *w));
    let r = f(at);
    heap::free(at);
    r
}

fn many() -> u32 {
    let world = rd(WORLD);
    if world == 0 { 0 } else { rd(world + COUNT) }
}

fn at(i: u32) -> u32 {
    rd(rd(WORLD) + LIST) + i * DOODAD
}

fn state(i: u32) -> State {
    kept(|k| k.states.get(&i).cloned()).unwrap_or_default()
}

fn keep(i: u32, f: impl FnOnce(&mut State)) {
    switch(true);
    kept(|k| {
        let s = k.states.entry(i).or_default();
        f(s);
        if *s == State::default() {
            k.states.remove(&i);
        }
    });
}

// Reforged's, by their numbers.

/// The doodad by a native's first argument, its number; 0 for none.
fn by_number(c: &Call) -> u32 {
    let i = c.arg(0);
    if i < many() { at(i) } else { 0 }
}

fn field(c: &Call, offset: u32) -> u64 {
    let d = by_number(c);
    if d == 0 { 0 } else { rd(d + offset) as u64 }
}

fn count(_: &mut Call) -> u64 {
    many() as u64
}

fn type_by_number(c: &mut Call) -> u64 {
    (field(c, D_TYPE) as u32).swap_bytes() as u64
}

fn variation_by_number(c: &mut Call) -> u64 {
    field(c, D_VARIATION)
}

fn place_by_number<const AXIS: u32>(c: &mut Call) -> u64 {
    field(c, D_PLACE + AXIS * 4)
}

fn scale_by_number<const AXIS: u32>(c: &mut Call) -> u64 {
    field(c, D_SCALE + AXIS * 4)
}

/// In degrees, 0 to 360: the file's and the game's is in radians.
fn yaw_by_number(c: &mut Call) -> u64 {
    bits(degrees(f32::from_bits(field(c, D_ANGLE) as u32)))
}

/// 1.26a's war3map.doo has an angle alone: no pitch, no roll, not by the
/// model's axes.
fn none(_: &mut Call) -> u64 {
    0
}

fn animate_by_number(c: &mut Call) -> u64 {
    let (d, name, by_chance) = (by_number(c), c.arg(1), c.arg(2));
    let name = frames::text(c.cpu, name);
    if d != 0 && !name.is_empty() {
        let i = c.arg(0);
        animate(c.cpu, i, &name, by_chance != 0);
    }
    0
}

fn colour_by_number(c: &mut Call) -> u64 {
    if by_number(c) != 0 {
        let (i, color) = (c.arg(0), c.arg(1));
        set_player(c.cpu, i, color);
    }
    0
}

/// Those the game finds (`f` with where its list goes), as `SetDoodadAnimation` does.
fn found(cpu: &mut dyn Cpu, f: impl FnOnce(&mut dyn Cpu, u32)) -> Vec<u32> {
    with(&[0; 4], |list| {
        f(cpu, list);
        let at = rd(list + 8);
        let all = (0..rd(list + 4)).map(|i| rd(at + i * 4)).collect();
        if at != 0 {
            hook::call_fast(cpu, FREE, 0, 0, &[at, 0x6F87_5C68, 0xA29, 0]);
        }
        all
    })
}

fn colour_in_circle(c: &mut Call) -> u64 {
    let [x, y, radius] = [0, 1, 2].map(|n| rd(c.arg(n)));
    let (of, nearest, color) = (c.arg(3), c.arg(4), c.arg(5));
    let world = rd(WORLD);
    if world == 0 {
        return 0;
    }
    let all = with(&[x, y], |at| found(c.cpu, |cpu, list| {
        hook::call_fast(cpu, IN_CIRCLE, world, 0, &[at, radius, list, of, nearest]);
    }));
    let many = if nearest != 0 { 1 } else { all.len() };
    all.into_iter().take(many).for_each(|i| set_player(c.cpu, i, color));
    0
}

fn colour_in_rect(c: &mut Call) -> u64 {
    let (rect, of, color) = (c.arg(0), c.arg(1), c.arg(2));
    let (r, world) = (hook::call_fast(c.cpu, RECT_OF, rect, 0, &[]), rd(WORLD));
    if r == 0 || world == 0 {
        return 0;
    }
    let all = found(c.cpu, |cpu, list| {
        hook::call_fast(cpu, IN_RECT, world, 0, &[r + RECT, list, of]);
    });
    all.into_iter().for_each(|i| set_player(c.cpu, i, color));
    0
}

// By their handles.

/// Whether there's one of this number, not removed.
pub(super) fn is_there(i: u32) -> bool {
    i < many() && !kept(|k| k.states.get(&i).is_some_and(|s| s.removed))
}

fn of_handle(h: u32) -> Option<u32> {
    match sprites::key_of(h) {
        Some(Key::Doodad(i)) if is_there(i) => Some(i),
        _ => None,
    }
}

/// A handle's place, if it's a doodad's.
pub(super) fn place_of(h: u32) -> Option<[f32; 2]> {
    of_handle(h).map(|i| {
        let [x, y, _] = place(i);
        [x, y]
    })
}

fn handle(i: u32) -> u32 {
    sprites::handle(&Key::Doodad(i)) as u32
}

fn first(c: &Call) -> Option<u32> {
    of_handle(c.arg(0))
}

fn by_index(c: &mut Call) -> u64 {
    let i = c.arg(0);
    if is_there(i) { handle(i) as u64 } else { 0 }
}

fn index(c: &mut Call) -> u64 {
    first(c).map_or(u32::MAX, |i| i) as u64
}

fn type_of(i: u32) -> u32 {
    rd(at(i) + D_TYPE).swap_bytes()
}

fn type_id(c: &mut Call) -> u64 {
    first(c).map_or(0, type_of) as u64
}

fn to_doodad(c: &mut Call) -> u64 {
    first(c).map_or(0, handle) as u64
}

/// A native of any `war3image`, done on a doodad by the one of its own of
/// this name.
pub(super) fn or_own(c: &mut Call, name: &'static str, f: fn(&mut Call) -> u64) -> u64 {
    if !matches!(sprites::key_of(c.arg(0)), Some(Key::Doodad(_))) {
        return f(c);
    }
    static ITS: OnceLock<HashMap<&str, fn(&mut Call) -> u64>> = OnceLock::new();
    let its = ITS.get_or_init(|| NATIVES.iter().chain(AS_IMAGES).map(|n| (n.name, n.handler)).collect());
    its.get(name).unwrap_or(&f)(c)
}

// Made, removed.

fn make(cpu: &mut dyn Cpu, m: &Made) -> Option<u32> {
    let world = rd(WORLD);
    let of = m.of.swap_bytes();
    if world == 0 || hook::call_fast(cpu, HAS_TYPE, rd(world + TYPES), 0, &[of, 1, 0]) == 0 {
        return None;
    }
    // (One the type hasn't the game would choose by its own chance.)
    let has = hook::call_fast(cpu, rd(rd(world) + M_VARIATIONS), world, 0, &[of]);
    let variation = if m.variation < has { m.variation } else { 0 };
    let [x, y, z] = m.place.map(f32::to_bits);
    let one = 1.0f32.to_bits();
    let flags = 0x10 | if m.own_height { OWN_HEIGHT } else { 0 };
    let d = with(&[of, variation, x, y, z, m.angle.to_bits(), one, one, one], |at| hook::call_fast(cpu, ADD, world, 0, &[at, 0, 0, 0, flags]));
    if d == 0 {
        return None;
    }
    // The list may be elsewhere now: an animation's end is told to where
    // each was.
    for i in 0..many() {
        if rd(at(i) + D_INSTANCE) != 0 {
            hook::call_fast(cpu, LISTEN, world, 0, &[at(i)]);
        }
    }
    Some(rd(d + D_INDEX))
}

fn create_at(c: &mut Call, z: Option<f32>, from: u32) -> u64 {
    let (of, variation) = (c.arg(0), c.arg(from + 2));
    let (Some(x), Some(y), Some(facing), Some(scale)) = (number(c, 1), number(c, 2), number(c, from), number(c, from + 1)) else { return 0 };
    let ground = ground(c.cpu, [x, y]);
    let m = Made { of, variation, place: [x, y, z.unwrap_or(ground)], own_height: z.is_some(), angle: facing.to_radians().rem_euclid(std::f32::consts::TAU) };
    let had = many();
    let Some(i) = make(c.cpu, &m) else { return 0 };
    switch(true);
    kept(|k| {
        k.own.get_or_insert(had);
        k.made.push(m);
    });
    keep(i, |s| s.scale = Some(scale));
    change(c.cpu, i, PLACE);
    handle(i) as u64
}

fn create(c: &mut Call) -> u64 {
    create_at(c, None, 3)
}

fn create_z(c: &mut Call) -> u64 {
    let Some(z) = number(c, 3) else { return 0 };
    create_at(c, Some(z), 4)
}

fn let_go(cpu: &mut dyn Cpu, i: u32) {
    hook::call_fast(cpu, TAKE_OUT, rd(WORLD), 0, &[at(i), PLACE | LOOKS]);
    wr(at(i) + D_FLAGS, rd(at(i) + D_FLAGS) | HIDDEN);
}

fn remove(c: &mut Call) -> u64 {
    if let Some(i) = first(c) {
        let_go(c.cpu, i);
        keep(i, |s| *s = State { removed: true, ..State::default() });
    }
    0
}

// Where it is, how it's turned, its size.

fn place(i: u32) -> [f32; 3] {
    let d = at(i);
    std::array::from_fn(|n| real(d + D_PLACE + n as u32 * 4))
}

pub(super) fn ground(cpu: &mut dyn Cpu, [x, y]: [f32; 2]) -> f32 {
    with(&[x.to_bits(), y.to_bits(), 0], |at| units::ground(cpu, at))
}

/// All that's kept of where one is, its turn, its size given to the game.
fn change(cpu: &mut dyn Cpu, i: u32, what: u32) {
    let (world, d, s) = (rd(WORLD), at(i), state(i));
    let were = kept(|k| {
        // (One made has the scale its type lets it: what's asked is over 1.)
        let own = k.own.is_none_or(|n| i < n);
        *k.were.entry(i).or_insert_with(|| std::array::from_fn(|n| if own || n == 0 { real(d + D_ANGLE + n as u32 * 4) } else { 1.0 }))
    });
    hook::call_fast(cpu, TAKE_OUT, world, 0, &[d, what]);
    if let Some((place, _)) = s.place {
        place.iter().zip(0..).for_each(|(v, n)| wr(d + D_PLACE + n * 4, v.to_bits()));
    }
    wr(d + D_ANGLE, s.yaw.unwrap_or(were[0]).to_bits());
    let size = s.size.unwrap_or([were[1], were[2], were[3]]);
    size.iter().zip(0..).for_each(|(v, n)| wr(d + D_SCALE + n * 4, (v * s.scale.unwrap_or(1.0)).to_bits()));
    if !s.model.is_empty() {
        wr(d + D_FLAGS, rd(d + D_FLAGS) & !NO_MODEL);
    }
    hook::call_fast(cpu, PUT_BACK, world, 0, &[d, what]);
    if let Some((_, own)) = s.place {
        let flags = rd(d + D_FLAGS);
        wr(d + D_FLAGS, if own { flags | OWN_HEIGHT } else { flags & !OWN_HEIGHT });
    }
}

fn set(c: &mut Call, f: impl FnOnce(&mut State)) -> u64 {
    if let Some(i) = first(c) {
        keep(i, f);
        change(c.cpu, i, PLACE);
    }
    0
}

/// As high over the ground as it was, for no height said.
fn move_to(c: &mut Call, x: Option<f32>, y: Option<f32>, z: Option<f32>) -> u64 {
    let Some(i) = first(c) else { return 0 };
    let now = place(i);
    let to = [x.unwrap_or(now[0]), y.unwrap_or(now[1])];
    let own = rd(at(i) + D_FLAGS) & OWN_HEIGHT != 0;
    let (z, own) = match z {
        Some(z) => (z, true),
        None => (now[2] - ground(c.cpu, [now[0], now[1]]) + ground(c.cpu, to), own),
    };
    set(c, |s| s.place = Some(([to[0], to[1], z], own)))
}

fn axis<const AXIS: usize>(c: &mut Call) -> u64 {
    first(c).map_or(0, |i| bits(place(i)[AXIS]))
}

fn set_axis<const AXIS: usize>(c: &mut Call) -> u64 {
    let v = number(c, 1);
    if v.is_none() {
        return 0;
    }
    let to = |n| if n == AXIS { v } else { None };
    move_to(c, to(0), to(1), to(2))
}

fn set_position(c: &mut Call) -> u64 {
    let (Some(x), Some(y)) = (number(c, 1), number(c, 2)) else { return 0 };
    move_to(c, Some(x), Some(y), None)
}

fn set_position_with_z(c: &mut Call) -> u64 {
    let (Some(x), Some(y), Some(z)) = (number(c, 1), number(c, 2), number(c, 3)) else { return 0 };
    move_to(c, Some(x), Some(y), Some(z))
}

fn set_position_loc(c: &mut Call) -> u64 {
    let Some([x, y]) = location(c, 1) else { return 0 };
    move_to(c, Some(x), Some(y), None)
}

fn position(c: &mut Call) -> u64 {
    let Some(i) = first(c) else { return 0 };
    let [x, y, _] = place(i).map(f32::to_bits);
    with(&[x, y], |at| c.cpu.call(N_LOCATION, &[at, at + 4])) as u64
}

fn on_screen<const SIDE: u32>(c: &mut Call) -> u64 {
    first(c).map_or(0, |i| unit_ways::point_on_screen(c.cpu, place(i), SIDE))
}

fn height(c: &mut Call) -> u64 {
    let Some(i) = first(c) else { return 0 };
    let [x, y, z] = place(i);
    bits(z - ground(c.cpu, [x, y]))
}

fn set_height(c: &mut Call) -> u64 {
    let (Some(i), Some(v)) = (first(c), number(c, 1)) else { return 0 };
    let [x, y, _] = place(i);
    let z = ground(c.cpu, [x, y]) + v;
    move_to(c, None, None, Some(z))
}

fn reset_z(c: &mut Call) -> u64 {
    let Some(i) = first(c) else { return 0 };
    let [x, y, _] = place(i);
    let z = ground(c.cpu, [x, y]);
    set(c, |s| s.place = Some(([x, y, z], false)))
}

fn yaw(c: &mut Call) -> u64 {
    first(c).map_or(0, |i| bits(degrees(real(at(i) + D_ANGLE))))
}

fn set_yaw(c: &mut Call) -> u64 {
    let Some(v) = number(c, 1) else { return 0 };
    set(c, |s| s.yaw = Some(v.to_radians()))
}

/// The pitch, the roll.
fn lean<const AXIS: usize>(c: &mut Call) -> u64 {
    first(c).map_or(0, |i| bits(degrees(state(i).lean[AXIS])))
}

fn set_lean<const AXIS: usize>(c: &mut Call) -> u64 {
    let Some(v) = number(c, 1) else { return 0 };
    set(c, |s| s.lean[AXIS] = v.to_radians())
}

fn orient(c: &mut Call, turn: [f32; 3]) -> u64 {
    let [yaw, pitch, roll] = turn.map(f32::to_radians);
    set(c, |s| (s.yaw, s.lean) = (Some(yaw), [pitch, roll]))
}

fn set_orientation(c: &mut Call) -> u64 {
    let (Some(yaw), Some(pitch), Some(roll)) = (number(c, 1), number(c, 2), number(c, 3)) else { return 0 };
    orient(c, [yaw, pitch, roll])
}

fn set_orientation_ex(c: &mut Call) -> u64 {
    sprites::angles(c).map_or(0, |turn| orient(c, turn))
}

/// Over its own size: 1 till it's set.
fn scale(c: &mut Call) -> u64 {
    first(c).map_or(0, |i| bits(state(i).scale.unwrap_or(1.0)))
}

fn set_scale(c: &mut Call) -> u64 {
    let Some(v) = number(c, 1) else { return 0 };
    set(c, |s| s.scale = Some(v))
}

/// Its own size by an axis: the map's file's, 1 of one made.
fn size<const AXIS: usize>(c: &mut Call) -> u64 {
    let Some(i) = first(c) else { return 0 };
    let were = kept(|k| k.were.get(&i).map(|w| w[1 + AXIS]));
    bits(state(i).size.map(|s| s[AXIS]).or(were).unwrap_or_else(|| real(at(i) + D_SCALE + AXIS as u32 * 4)))
}

fn set_matrix(c: &mut Call) -> u64 {
    let (Some(x), Some(y), Some(z)) = (number(c, 1), number(c, 2), number(c, 3)) else { return 0 };
    set(c, |s| s.size = Some([x, y, z]))
}

fn reset_matrix(c: &mut Call) -> u64 {
    set(c, |s| (s.yaw, s.lean, s.size) = (None, [0.0; 2], None))
}

fn on_matrix(c: &mut Call, original: u32) -> u32 {
    let (world, d, out) = (c.ecx, c.arg(0), c.arg(1));
    let r = hook::call_fast(c.cpu, original, world, c.edx, &[d, out]);
    let lean = kept(|k| k.states.get(&rd(d + D_INDEX)).map(|s| s.lean)).unwrap_or_default();
    if lean != [0.0; 2] {
        let own = std::array::from_fn(|i| real(out + i as u32 * 4));
        let look = Look { turn: [0.0, lean[0], lean[1]], uj: true, ..Look::default() };
        look.over(own).iter().zip(0..).for_each(|(v, i)| wr(out + i * 4, v.to_bits()));
    }
    r
}

// Its look.

fn speed(c: &mut Call) -> u64 {
    first(c).map_or(0, |i| bits(state(i).speed.unwrap_or(1.0)))
}

fn put_speed(cpu: &mut dyn Cpu, instance: u32, speed: f32) {
    hook::call_fast(cpu, SET_SPEED, instance, 1, &[speed.to_bits()]);
}

fn instance(i: u32) -> Option<u32> {
    Some(rd(at(i) + D_INSTANCE)).filter(|&n| n != 0)
}

fn set_speed(c: &mut Call) -> u64 {
    if let (Some(i), Some(v)) = (first(c), number(c, 1)) {
        keep(i, |s| s.speed = Some(v));
        if let Some(n) = instance(i) {
            put_speed(c.cpu, n, v);
        }
    }
    0
}

/// ARGB.
fn tint(c: &mut Call) -> u64 {
    first(c).map_or(0, |i| state(i).tint.unwrap_or_else(|| rd(at(i) + D_COLOUR) | 0xFF00_0000)) as u64
}

/// Its alpha isn't in its colour: put after the game's each frame.
fn on_coloured(c: &mut Call, original: u32) -> u32 {
    let (world, edx, d) = (c.ecx, c.edx, c.arg(0));
    let r = hook::call_fast(c.cpu, original, world, edx, &[d]);
    let tint = kept(|k| k.states.get(&rd(d + D_INDEX)).and_then(|s| s.tint));
    let (instance, flags) = (rd(d + D_INSTANCE), rd(d + D_FLAGS));
    if let Some(argb) = tint.filter(|t| t >> 24 != 0xFF && instance != 0 && (flags & UNSEEN == 0 || flags & SEEN_ALL != 0)) {
        hook::call_fast(c.cpu, SET_ALPHA, instance, argb >> 24, &[1]);
    }
    r
}

fn paint(c: &mut Call, argb: u32) -> u64 {
    if let Some(i) = first(c) {
        keep(i, |s| s.tint = Some(argb));
        wr(at(i) + D_COLOUR, argb | 0xFF00_0000);
    }
    0
}

fn set_tint(c: &mut Call) -> u64 {
    let argb = c.arg(1);
    paint(c, argb)
}

fn set_vertex_tint(c: &mut Call) -> u64 {
    let [r, g, b, a] = [1, 2, 3, 4].map(|n| (c.arg(n) as i32).clamp(0, 255) as u8);
    paint(c, u32::from_be_bytes([a, r, g, b]))
}

fn player(c: &mut Call) -> u64 {
    first(c).map_or(0, |i| state(i).player.unwrap_or(0)) as u64
}

/// What asks of a sprite its instance alone does a doodad so.
fn as_sprite(d: u32) -> u32 {
    d + D_INSTANCE - SPRITE_INSTANCE
}

fn put_player(cpu: &mut dyn Cpu, d: u32, color: u32) {
    if rd(d + D_INSTANCE) != 0 {
        hook::call_fast(cpu, SPRITE_COLOR, as_sprite(d), u32::MAX, &[color]);
    }
}

fn set_player(cpu: &mut dyn Cpu, i: u32, color: u32) {
    if color < 16 && is_there(i) {
        keep(i, |s| s.player = Some(color));
        put_player(cpu, at(i), color);
    }
}

fn set_player_colour(c: &mut Call) -> u64 {
    let color = c.arg(1);
    if let Some(i) = first(c) {
        set_player(c.cpu, i, color);
    }
    0
}

/// The file its model's of: as it's been set, or its type's.
fn file_of(cpu: &mut dyn Cpu, i: u32) -> String {
    const ROOM: u32 = 0x104;
    let name = heap::alloc(ROOM);
    wr(name, 0);
    hook::call_fast(cpu, MODEL_FILE, rd(WORLD), 0, &[at(i), name, ROOM]);
    let file = unsafe { mem::read_text(name) };
    heap::free(name);
    file
}

fn on_model_file(c: &mut Call, original: u32) -> u32 {
    let (world, edx, d, to, room) = (c.ecx, c.edx, c.arg(0), c.arg(1), c.arg(2));
    let model = kept(|k| k.states.get(&rd(d + D_INDEX)).map(|s| s.model.clone())).unwrap_or_default();
    if model.is_empty() || model.len() as u32 >= room {
        return hook::call_fast(c.cpu, original, world, edx, &[d, to, room]);
    }
    unsafe { mem::write(to, &[model.as_bytes(), &[0]].concat()) };
    1
}

fn model(c: &mut Call) -> u64 {
    let name = first(c).map_or(String::new(), |i| file_of(c.cpu, i));
    frames::give_string(c.cpu, name)
}

fn set_model(c: &mut Call) -> u64 {
    let file = c.arg(1);
    let file = text(c.cpu, file);
    if let Some(i) = first(c).filter(|_| !file.is_empty()) {
        keep(i, |s| {
            s.model = file;
            s.textures.clear();
            s.play = None;
            s.next.clear();
            s.offset = None;
        });
        change(c.cpu, i, MODEL);
    }
    0
}

fn set_model_ex(c: &mut Call) -> u64 {
    set_model(c);
    let color = c.arg(2);
    if let Some(i) = first(c) {
        set_player(c.cpu, i, color);
    }
    0
}

// Its textures.

fn parts(cpu: &mut dyn Cpu, i: u32) -> Arc<Parts> {
    let file = file_of(cpu, i);
    if file.is_empty() { Arc::default() } else { model_parts::of(cpu, &file) }
}

/// What a layer draws: the last set for it or for its texture, its own.
fn drawn(parts: &Parts, set: &[(Which, String)], layer: (u32, u32)) -> String {
    let own = parts.materials.get(layer.0 as usize).and_then(|m| m.get(layer.1 as usize)).copied();
    let is = |w: &Which| *w == Which::Layer(layer.0, layer.1) || own.is_some_and(|n| *w == Which::Texture(n));
    let last = set.iter().rev().find(|(w, _)| is(w)).map(|(_, file)| file.clone());
    last.or_else(|| parts.textures.get(own? as usize).cloned()).unwrap_or_default()
}

fn material_texture(c: &mut Call) -> u64 {
    let layer = (c.arg(1), c.arg(2));
    let name = first(c).map_or(String::new(), |i| drawn(&parts(c.cpu, i), &state(i).textures, layer));
    frames::give_string(c.cpu, name)
}

fn texture(c: &mut Call) -> u64 {
    let n = c.arg(1);
    let name = first(c).map_or(String::new(), |i| {
        let parts = parts(c.cpu, i);
        match sprites::drawing(&parts, n).first() {
            Some(&layer) => drawn(&parts, &state(i).textures, layer),
            None => parts.textures.get(n as usize).cloned().unwrap_or_default(),
        }
    });
    frames::give_string(c.cpu, name)
}

fn put_textures(c: &mut Call, which: Which) -> u64 {
    let file = c.arg(1);
    let file = text(c.cpu, file);
    let Some(i) = first(c).filter(|_| !file.is_empty()) else { return 0 };
    let parts = parts(c.cpu, i);
    let there = match which {
        Which::Layer(m, l) => parts.materials.get(m as usize).is_some_and(|m| (l as usize) < m.len()),
        Which::Texture(n) => !sprites::drawing(&parts, n).is_empty(),
        Which::Replaced(_) => true,
    };
    if !there || !inspector::is_texture(c.cpu, &file) {
        return 0;
    }
    if instance(i).is_some() {
        sprites::put_texture(c.cpu, as_sprite(at(i)), &parts, which, &file);
    }
    keep(i, |s| {
        s.textures.retain(|t| t.0 != which);
        s.textures.push((which, file));
    });
    0
}

fn set_texture(c: &mut Call) -> u64 {
    let n = c.arg(2);
    put_textures(c, Which::Texture(n))
}

fn set_material_texture(c: &mut Call) -> u64 {
    let (m, l) = (c.arg(2), c.arg(3));
    put_textures(c, Which::Layer(m, l))
}

fn set_replaceable_texture(c: &mut Call) -> u64 {
    let n = c.arg(2);
    put_textures(c, Which::Replaced(n))
}

// Shown, its animations.

fn is_visible(c: &mut Call) -> u64 {
    first(c).is_some_and(|i| rd(at(i) + D_FLAGS) & HIDDEN == 0) as u64
}

/// By the game's own words for it.
fn show(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(i) = first(c) {
        animate(c.cpu, i, if on { "show" } else { "hide" }, false);
    }
    0
}

fn animate(cpu: &mut dyn Cpu, i: u32, name: &str, by_chance: bool) {
    if !is_there(i) {
        return;
    }
    let name = frames::guest_cstr(name);
    hook::call_fast(cpu, ANIMATE, rd(WORLD), 0, &[i, name, by_chance as u32, 0]);
    heap::free(name);
}

/// The game's way of animating one, `SetDoodadAnimation`'s too: in the place
/// of ours; of one made it's kept, as a save hasn't it.
fn on_animate(c: &mut Call, original: u32) -> u32 {
    let (world, edx, args) = (c.ecx, c.edx, [0, 1, 2, 3].map(|n| c.arg(n)));
    let [i, name, by_chance, _] = args;
    let name = unsafe { mem::read_text(name) };
    let made = kept(|k| k.own.is_some_and(|n| i >= n));
    match name.to_ascii_lowercase().as_str() {
        "show" | "hide" => {
            if made {
                keep(i, |s| s.hidden = !name.eq_ignore_ascii_case("show"));
            }
        }
        "soundon" | "soundoff" => {}
        _ => {
            if made || kept(|k| k.states.contains_key(&i)) {
                keep(i, |s| {
                    s.play = made.then_some(Play::Named(name, by_chance != 0));
                    s.next.clear();
                    s.offset = None;
                });
            }
            *ANEW.lock().unwrap() = Some(i);
        }
    }
    let r = hook::call_fast(c.cpu, original, world, edx, &args);
    ANEW.lock().unwrap().take();
    r
}

fn play_number(cpu: &mut dyn Cpu, instance: u32, n: u32) {
    if n < hook::call_fast(cpu, ANIMATIONS, instance, 0, &[]) {
        hook::call_fast(cpu, SET_ANIMATION, instance, n, &[0]);
        hook::call_fast(cpu, SET_TIME, instance, n, &[0]);
    }
}

/// The time of whichever's played, a part of its own.
fn put_offset(cpu: &mut dyn Cpu, instance: u32, offset: f32) {
    let animated = rd(instance + ANIMATED);
    let model = if animated == 0 { 0 } else { rd(animated + ITS_MODEL) };
    if model == 0 {
        return;
    }
    for n in 0..hook::call_fast(cpu, ANIMATIONS, instance, 0, &[]) {
        let of = rd(model + INTERVALS) + n * INTERVAL;
        let long = (rd(of + 4) as i32 - rd(of) as i32).max(0);
        hook::call_fast(cpu, SET_TIME, instance, n, &[(offset * long as f32).round() as u32]);
    }
}

fn set_number(c: &mut Call) -> u64 {
    let n = c.arg(1);
    let Some(i) = first(c) else { return 0 };
    if n as usize >= parts(c.cpu, i).animations.len() {
        return 0;
    }
    keep(i, |s| {
        s.play = Some(Play::Number(n));
        s.next.clear();
        s.offset = None;
    });
    if let Some(instance) = instance(i) {
        play_number(c.cpu, instance, n);
    }
    0
}

fn queue(c: &mut Call, play: Play) -> u64 {
    if let Some(i) = first(c) {
        keep(i, |s| s.next.push(play));
    }
    0
}

fn queue_number(c: &mut Call) -> u64 {
    let n = c.arg(1);
    let Some(i) = first(c) else { return 0 };
    if (n as usize) < parts(c.cpu, i).animations.len() { queue(c, Play::Number(n)) } else { 0 }
}

fn by_name(c: &mut Call, by_chance: bool) -> u64 {
    let name = c.arg(1);
    let name = text(c.cpu, name);
    if let Some(i) = first(c).filter(|_| !name.is_empty()) {
        animate(c.cpu, i, &name, by_chance);
    }
    0
}

fn set_animation(c: &mut Call) -> u64 {
    by_name(c, false)
}

fn queue_animation(c: &mut Call) -> u64 {
    let name = c.arg(1);
    let name = text(c.cpu, name);
    if name.is_empty() { 0 } else { queue(c, Play::Named(name, false)) }
}

/// (`RARITY_RARE` 1: the rarest there is.)
fn set_animation_rarity(c: &mut Call) -> u64 {
    let (name, rare) = (c.arg(1), c.arg(2) == 1);
    let name = text(c.cpu, name);
    let Some(i) = first(c) else { return 0 };
    let Some(n) = rarest(&parts(c.cpu, i).animations, &name).filter(|_| rare) else { return by_name(c, true) };
    keep(i, |s| {
        s.play = Some(Play::Number(n));
        s.next.clear();
        s.offset = None;
    });
    if let Some(instance) = instance(i) {
        play_number(c.cpu, instance, n);
    }
    0
}

/// Of the animations of a name ("Stand", "Stand - 2"), the one that comes
/// the least often; the first of such.
fn rarest(all: &[(String, f32)], name: &str) -> Option<u32> {
    let words = |s: &str| s.to_ascii_lowercase().split([' ', '-']).filter(|w| !w.is_empty() && !w.bytes().all(|b| b.is_ascii_digit())).map(str::to_string).collect::<Vec<_>>();
    let asked = words(name);
    let its = all.iter().zip(0..).filter(|((n, _), _)| !asked.is_empty() && words(n) == asked);
    its.fold(None, |best: Option<(f32, u32)>, ((_, rarity), i)| if best.is_some_and(|b| b.0 >= *rarity) { best } else { Some((*rarity, i)) }).map(|b| b.1)
}

/// What's been set. (How far one is now is the screen's.)
fn offset(c: &mut Call) -> u64 {
    first(c).map_or(0, |i| bits(state(i).offset.unwrap_or(0.0)))
}

fn set_offset(c: &mut Call) -> u64 {
    if let (Some(i), Some(v)) = (first(c), number(c, 1)) {
        let v = v.clamp(0.0, 1.0);
        keep(i, |s| s.offset = Some(v));
        if let Some(n) = instance(i) {
            put_offset(c.cpu, n, v);
        }
    }
    0
}

fn is_frozen(c: &mut Call) -> u64 {
    first(c).is_some_and(|i| state(i).frozen) as u64
}

fn set_frozen(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(i) = first(c) {
        keep(i, |s| s.frozen = on);
        if let Some(n) = instance(i) {
            hook::call_fast(c.cpu, STOP, n, on as u32, &[]);
        }
    }
    0
}

/// Its model's made: its looks put on it. (Its animation begins next.)
fn on_instance(c: &mut Call, original: u32) -> u32 {
    let (world, edx, d) = (c.ecx, c.edx, c.arg(0));
    let r = hook::call_fast(c.cpu, original, world, edx, &[d]);
    let i = rd(d + D_INDEX);
    *ANEW.lock().unwrap() = Some(i);
    let Some(s) = kept(|k| k.states.get(&i).cloned()) else { return r };
    dress(c.cpu, d, &s);
    r
}

fn dress(cpu: &mut dyn Cpu, d: u32, s: &State) {
    let instance = rd(d + D_INSTANCE);
    if instance == 0 {
        return;
    }
    put_textures_of(cpu, d, s, |_| true);
    if let Some(argb) = s.tint {
        wr(d + D_COLOUR, argb | 0xFF00_0000);
    }
    if s.frozen {
        hook::call_fast(cpu, STOP, instance, 1, &[]);
    }
}

fn put_textures_of(cpu: &mut dyn Cpu, d: u32, s: &State, those: impl Fn(&Which) -> bool) {
    if let Some(color) = s.player {
        put_player(cpu, d, color);
    }
    if s.textures.iter().any(|t| those(&t.0)) {
        let parts = parts(cpu, rd(d + D_INDEX));
        for (which, file) in s.textures.iter().filter(|t| those(&t.0)) {
            sprites::put_texture(cpu, as_sprite(d), &parts, *which, file);
        }
    }
}

/// The game puts its textures for a player's colour and the like on a model
/// just made: ours over them.
fn on_replaced(c: &mut Call, original: u32) -> u32 {
    let (world, edx, d) = (c.ecx, c.edx, c.arg(0));
    let r = hook::call_fast(c.cpu, original, world, edx, &[d]);
    if let Some(s) = kept(|k| k.states.get(&rd(d + D_INDEX)).cloned()).filter(|_| rd(d + D_INSTANCE) != 0) {
        put_textures_of(c.cpu, d, &s, |w| matches!(w, Which::Replaced(_)));
    }
    r
}

/// Its animation begins, as its model's made, as it's given one; or the last
/// has ended.
fn on_begin(c: &mut Call, original: u32) -> u32 {
    let (world, edx, d) = (c.ecx, c.edx, c.arg(0));
    let i = rd(d + D_INDEX);
    let anew = ANEW.lock().unwrap().take_if(|n| *n == i).is_some();
    let Some(s) = kept(|k| k.states.get(&i).cloned()).filter(|_| rd(d + D_INSTANCE) != 0) else {
        return hook::call_fast(c.cpu, original, world, edx, &[d]);
    };
    let instance = rd(d + D_INSTANCE);
    if !anew && !s.next.is_empty() {
        let mut next = s.next.clone();
        match next.remove(0) {
            Play::Named(name, by_chance) => {
                animate(c.cpu, i, &name, by_chance);
                keep(i, |s| s.next = next);
                return 0;
            }
            n => keep(i, |s| {
                s.play = Some(n);
                s.next = next;
                s.offset = None;
            }),
        }
        return play_kept(c.cpu, instance, i);
    }
    match s.play {
        // (Ended: it stays as it is, one that goes round goes on.)
        Some(Play::Number(_)) if !anew => 0,
        Some(Play::Number(_)) => play_kept(c.cpu, instance, i),
        _ => {
            let r = hook::call_fast(c.cpu, original, world, edx, &[d]);
            again(c.cpu, instance, &s, anew);
            r
        }
    }
}

fn play_kept(cpu: &mut dyn Cpu, instance: u32, i: u32) -> u32 {
    let s = state(i);
    if let Some(Play::Number(n)) = s.play {
        put_speed(cpu, instance, 1.0);
        play_number(cpu, instance, n);
        again(cpu, instance, &s, true);
    }
    0
}

/// The speed, which the game puts as an animation begins; how far it's in.
fn again(cpu: &mut dyn Cpu, instance: u32, s: &State, anew: bool) {
    if let Some(v) = s.speed {
        put_speed(cpu, instance, v);
    }
    if let Some(v) = s.offset.filter(|_| anew) {
        put_offset(cpu, instance, v);
    }
}

// Those round a place, in lists.

/// Of these places, a type's (0, -1: any), in order of their numbers.
fn those(of: u32, within: impl Fn(f32, f32) -> bool) -> Vec<u32> {
    let is = |i: &u32| {
        let [x, y, _] = place(*i);
        within(x, y) && ([0, u32::MAX].contains(&of) || type_of(*i) == of) && is_there(*i)
    };
    (0..many()).filter(is).collect()
}

struct Around {
    all: Vec<u32>,
    /// What's nearest is by.
    to: [f32; 2],
}

fn circle([x, y, r]: [f32; 3], of: u32) -> Around {
    Around { all: those(of, |a, b| r > 0.0 && (a - x) * (a - x) + (b - y) * (b - y) < r * r), to: [x, y] }
}

fn rect(c: &mut Call, n: u32, of: u32) -> Option<Around> {
    let rect = c.arg(n);
    let [left, bottom, right, top] = handlelists::sides(c, rect)?;
    let all = those(of, |x, y| (left..=right).contains(&x) && (bottom..=top).contains(&y));
    Some(Around { all, to: [(left + right) / 2.0, (bottom + top) / 2.0] })
}

fn round(c: &mut Call, from: u32, of: u32) -> Option<Around> {
    let (Some(x), Some(y), Some(r)) = (number(c, from), number(c, from + 1), number(c, from + 2)) else { return None };
    Some(circle([x, y, r], of))
}

/// Those the filter lets, to the code one by one; the nearest of them alone.
fn through(c: &mut Call, found: Option<Around>, nearest: bool, from: u32) -> u64 {
    let Some(Around { all, to }) = found else { return 0 };
    let (filter, code) = (c.arg(from), c.arg(from + 1));
    let mut lets = handlelists::let_through(c, all.into_iter().map(handle).collect(), filter);
    if nearest {
        let far = |h: &u32| place_of(*h).map_or(f32::MAX, |[x, y]| (x - to[0]) * (x - to[0]) + (y - to[1]) * (y - to[1]));
        lets = lets.into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).into_iter().collect();
    }
    handlelists::run(c, lets, code);
    0
}

fn in_range(c: &mut Call) -> u64 {
    let found = round(c, 0, 0);
    through(c, found, false, 3)
}

fn in_range_ex(c: &mut Call) -> u64 {
    let (of, nearest) = (c.arg(3), c.arg(4) != 0);
    let found = round(c, 0, of);
    through(c, found, nearest, 5)
}

fn in_rect(c: &mut Call) -> u64 {
    let found = rect(c, 0, 0);
    through(c, found, false, 1)
}

fn in_rect_ex(c: &mut Call) -> u64 {
    let (of, nearest) = (c.arg(1), c.arg(2) != 0);
    let found = rect(c, 0, of);
    through(c, found, nearest, 3)
}

fn to_list(c: &mut Call, found: Option<Around>, filter: u32) -> u64 {
    if let Some(a) = found {
        handlelists::put(c, a.all.into_iter().map(handle).collect(), filter);
    }
    0
}

fn list_range(c: &mut Call) -> u64 {
    let (found, filter) = (round(c, 1, 0), c.arg(4));
    to_list(c, found, filter)
}

fn list_range_of(c: &mut Call) -> u64 {
    let (at, r, filter) = (location(c, 1), number(c, 2), c.arg(3));
    to_list(c, at.zip(r).map(|([x, y], r)| circle([x, y, r], 0)), filter)
}

fn list_rect(c: &mut Call) -> u64 {
    let (found, filter) = (rect(c, 1, 0), c.arg(2));
    to_list(c, found, filter)
}

fn listed(c: &mut Call) -> Vec<u32> {
    handlelists::held_by(c).into_iter().filter(|&h| of_handle(h).is_some()).collect()
}

fn list_count(c: &mut Call) -> u64 {
    listed(c).len() as u64
}

fn list_at(c: &mut Call) -> u64 {
    let n = c.arg(1) as usize;
    listed(c).get(n).copied().unwrap_or(0) as u64
}

fn now<const BY: usize>(_: &mut Call) -> u64 {
    handlelists::asked_now(BY).filter(|&h| of_handle(h).is_some()).unwrap_or(0) as u64
}

fn load_handle(c: &mut Call) -> u64 {
    let h = super::reforged_interface::load_frame(c) as u32;
    if of_handle(h).is_some() { h as u64 } else { 0 }
}

// The hooks, the save.

/// A save of the game's told of the map's own alone.
fn on_save(c: &mut Call, original: u32) -> u32 {
    let (world, edx, to) = (c.ecx, c.edx, c.arg(0));
    let all = rd(world + COUNT);
    wr(world + COUNT, kept(|k| k.own).unwrap_or(all));
    let r = hook::call_fast(c.cpu, original, world, edx, &[to]);
    wr(world + COUNT, all);
    r
}

type Ours = fn(&mut Call, u32) -> u32;

/// Off till something's kept.
const AROUND: &[(u32, u16, Ours)] = &[
    (INSTANCE_MADE, 4, on_instance),
    (REPLACED, 4, on_replaced),
    (ANIMATION_BEGUN, 4, on_begin),
    (MODEL_FILE, 12, on_model_file),
    (MATRIX, 8, on_matrix),
    (ANIMATE, 16, on_animate),
    (SAVED, 4, on_save),
    (COLOURED, 4, on_coloured),
];

pub fn install(cpu: &mut dyn Cpu) {
    for &(at, pop, f) in AROUND {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, false) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                HOOKS.lock().unwrap().push(sw);
            }
            Err(e) => log::error!("doodads: the hook at {at:#x}: {e}"),
        }
    }
}

fn switch(on: bool) {
    HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    *ANEW.lock().unwrap() = None;
    if KEPT.lock().unwrap().take().is_some() {
        switch(false);
    }
}

impl Play {
    fn save(&self, w: &mut Vec<u8>) {
        match self {
            Play::Number(n) => [0, *n].iter().for_each(|&v| saved::u32(w, v)),
            Play::Named(name, by_chance) => {
                [1, *by_chance as u32].iter().for_each(|&v| saved::u32(w, v));
                saved::bytes(w, name.as_bytes());
            }
        }
    }

    fn load(r: &mut saved::Reader) -> Result<Play, String> {
        Ok(match (r.u32()?, r.u32()?) {
            (0, n) => Play::Number(n),
            (_, by_chance) => Play::Named(sprites::load_text(r)?, by_chance != 0),
        })
    }
}

fn reals<const N: usize>(r: &mut saved::Reader) -> Result<[f32; N], String> {
    let mut all = [0.0; N];
    for v in &mut all {
        *v = f32::from_bits(r.u32()?);
    }
    Ok(all)
}

impl State {
    fn save(&self, w: &mut Vec<u8>) {
        let there = [self.place.is_some(), self.place.is_some_and(|p| p.1), self.size.is_some(), self.frozen, self.hidden, self.removed];
        saved::u32(w, there.iter().zip(0..).fold(0, |all, (&is, n)| all | (is as u32) << n));
        let place = self.place.map(|p| p.0);
        for v in place.iter().flatten().chain(self.size.iter().flatten()).chain(&self.lean) {
            saved::u32(w, v.to_bits());
        }
        for v in [self.yaw, self.scale, self.speed, self.offset] {
            sprites::maybe(w, v.map(f32::to_bits));
        }
        sprites::maybe(w, self.tint);
        sprites::maybe(w, self.player);
        saved::bytes(w, self.model.as_bytes());
        sprites::save_textures(w, &self.textures);
        saved::u32(w, self.play.is_some() as u32 + self.next.len() as u32);
        saved::u32(w, self.play.is_some() as u32);
        self.play.iter().chain(&self.next).for_each(|p| p.save(w));
    }

    fn load(r: &mut saved::Reader) -> Result<State, String> {
        let there = r.u32()?;
        let is = |n: u32| there >> n & 1 != 0;
        let mut s = State { frozen: is(3), hidden: is(4), removed: is(5), ..State::default() };
        if is(0) {
            s.place = Some((reals(r)?, is(1)));
        }
        if is(2) {
            s.size = Some(reals(r)?);
        }
        s.lean = reals(r)?;
        let mut maybe = || Ok::<_, String>(sprites::load_maybe(r)?.map(f32::from_bits));
        (s.yaw, s.scale, s.speed, s.offset) = (maybe()?, maybe()?, maybe()?, maybe()?);
        s.tint = sprites::load_maybe(r)?;
        s.player = sprites::load_maybe(r)?;
        s.model = sprites::load_text(r)?;
        s.textures = sprites::load_textures(r)?;
        let (all, played) = (r.u32()?, r.u32()? != 0);
        s.next = (0..all).map(|_| Play::load(r)).collect::<Result<_, _>>()?;
        if played && !s.next.is_empty() {
            s.play = Some(s.next.remove(0));
        }
        Ok(s)
    }
}

impl Kept {
    fn save(&self, w: &mut Vec<u8>) {
        sprites::maybe(w, self.own);
        saved::u32(w, self.made.len() as u32);
        for m in &self.made {
            let [x, y, z] = m.place.map(f32::to_bits);
            [m.of, m.variation, x, y, z, m.own_height as u32, m.angle.to_bits()].iter().for_each(|&v| saved::u32(w, v));
        }
        saved::u32(w, self.states.len() as u32);
        for (&i, s) in &self.states {
            saved::u32(w, i);
            s.save(w);
        }
    }

    fn load(r: &mut saved::Reader) -> Result<Kept, String> {
        let mut k = Kept { own: sprites::load_maybe(r)?, ..Kept::default() };
        for _ in 0..r.u32()? {
            k.made.push(Made { of: r.u32()?, variation: r.u32()?, place: reals(r)?, own_height: r.u32()? != 0, angle: f32::from_bits(r.u32()?) });
        }
        for _ in 0..r.u32()? {
            k.states.insert(r.u32()?, State::load(r)?);
        }
        Ok(k)
    }
}

pub fn save(w: &mut Vec<u8>) {
    kept(|k| k.save(w));
}

/// The game has the map's own again: those made are made again, as many and
/// in order, then all that's kept done.
pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let k = Kept::load(r)?;
    if k.made.is_empty() && k.states.is_empty() {
        return Ok(());
    }
    let (made, states) = (k.made.clone(), k.states.clone());
    if k.own.is_some_and(|n| n != many()) {
        return Err(format!("the map has {} doodads, the save's had {}", many(), k.own.unwrap_or(0)));
    }
    *KEPT.lock().unwrap() = Some(k);
    switch(true);
    for m in &made {
        make(cpu, m).ok_or("a doodad made can't be made again")?;
    }
    let all = many();
    for (i, s) in states.into_iter().filter(|s| s.0 < all) {
        put(cpu, i, &s);
    }
    Ok(())
}

/// The animation the game's been given for one by its name.
fn named(i: u32) -> Option<Play> {
    let (d, which) = (at(i), rd(at(i) + D_NAMED));
    if !(5..=7).contains(&rd(d + D_DOING)) || which == u32::MAX {
        return None;
    }
    let its = rd(rd(WORLD) + NAMED) + which * ONE_NAMED;
    Some(Play::Named(unsafe { mem::read_text(its + 8) }, rd(its + 4) != 0))
}

/// All that's kept of one done to it as the game has it.
fn put(cpu: &mut dyn Cpu, i: u32, s: &State) {
    if s.removed {
        return let_go(cpu, i);
    }
    // (Its model's let go: made anew, it has all the rest put on; the name
    // the game has for its animation goes with it.)
    let named = named(i).filter(|_| s.play.is_none());
    change(cpu, i, PLACE | MODEL);
    if s.hidden {
        wr(at(i) + D_FLAGS, rd(at(i) + D_FLAGS) | HIDDEN);
    }
    if let Some(Play::Named(name, by_chance)) = s.play.clone().or(named) {
        animate(cpu, i, &name, by_chance);
        keep(i, |now| *now = s.clone());
    }
}

/// The colours a save from before had with the destructables'.
pub fn load_colours(cpu: &mut dyn Cpu, all: Vec<(u32, u32)>) {
    let many = many();
    all.into_iter().filter(|d| d.0 < many).for_each(|(i, color)| set_player(cpu, i, color));
}

macro_rules! natives {
    ($($name:literal $signature:literal $f:expr;)+) => {
        &[$(Native { name: $name, signature: $signature, handler: $f }),+]
    };
}

pub const NATIVES: &[Native] = natives! {
    "BlzGetNumDoodads" "()I" count;
    "BlzGetDoodadId" "(I)I" type_by_number;
    "BlzGetDoodadVariation" "(I)I" variation_by_number;
    "BlzGetDoodadX" "(I)R" place_by_number::<0>;
    "BlzGetDoodadY" "(I)R" place_by_number::<1>;
    "BlzGetDoodadZ" "(I)R" place_by_number::<2>;
    "BlzGetDoodadScaleX" "(I)R" scale_by_number::<0>;
    "BlzGetDoodadScaleY" "(I)R" scale_by_number::<1>;
    "BlzGetDoodadScaleZ" "(I)R" scale_by_number::<2>;
    "BlzGetDoodadYaw" "(I)R" yaw_by_number;
    "BlzGetDoodadPitch" "(I)R" none;
    "BlzGetDoodadRoll" "(I)R" none;
    "BlzGetDoodadIsUsingModelAxes" "(I)B" none;
    "BlzSetSingleDoodadAnimation" "(ISB)V" animate_by_number;
    "BlzSetSingleDoodadColor" "(IHplayercolor;)V" colour_by_number;
    "SetDoodadColor" "(RRRIBHplayercolor;)V" colour_in_circle;
    "SetDoodadColorRect" "(Hrect;IHplayercolor;)V" colour_in_rect;
    "HandleToDoodad" "(Hhandle;)Hdoodad;" to_doodad;
    "SaveDoodadHandle" "(Hhashtable;IIHdoodad;)B" super::reforged_interface::save_frame;
    "LoadDoodadHandle" "(Hhashtable;II)Hdoodad;" load_handle;
    "HandleListGetDoodadCount" "(Hhandlelist;)I" list_count;
    "HandleListGetDoodadByIndex" "(Hhandlelist;I)Hdoodad;" list_at;
    "HandleListGetFilterDoodad" "()Hdoodad;" now::<BY_FILTER>;
    "HandleListGetEnumDoodad" "()Hdoodad;" now::<BY_CODE>;
    "HandleListEnumDoodadsInRange" "(Hhandlelist;RRRHboolexpr;)V" list_range;
    "HandleListEnumDoodadsInRangeOfLoc" "(Hhandlelist;Hlocation;RHboolexpr;)V" list_range_of;
    "HandleListEnumDoodadsInRect" "(Hhandlelist;Hrect;Hboolexpr;)V" list_rect;
    "CreateDoodad" "(IRRRRI)Hdoodad;" create;
    "CreateDoodadZ" "(IRRRRRI)Hdoodad;" create_z;
    "RemoveDoodad" "(Hdoodad;)V" remove;
    "GetDoodadCount" "()I" count;
    "GetDoodadByIndex" "(I)Hdoodad;" by_index;
    "GetDoodadIndex" "(Hdoodad;)I" index;
    "GetDoodadTypeId" "(Hdoodad;)I" type_id;
    "GetDoodadColour" "(Hdoodad;)I" tint;
    "SetDoodadColour" "(Hdoodad;I)V" set_tint;
    "SetDoodadVertexColour" "(Hdoodad;IIII)V" set_vertex_tint;
    "GetDoodadScale" "(Hdoodad;)R" scale;
    "SetDoodadScale" "(Hdoodad;R)V" set_scale;
    "GetDoodadTimeScale" "(Hdoodad;)R" speed;
    "SetDoodadTimeScale" "(Hdoodad;R)V" set_speed;
    "GetDoodadX" "(Hdoodad;)R" axis::<0>;
    "SetDoodadX" "(Hdoodad;R)V" set_axis::<0>;
    "GetDoodadY" "(Hdoodad;)R" axis::<1>;
    "SetDoodadY" "(Hdoodad;R)V" set_axis::<1>;
    "GetDoodadZ" "(Hdoodad;)R" axis::<2>;
    "SetDoodadZ" "(Hdoodad;R)V" set_axis::<2>;
    "SetDoodadPosition" "(Hdoodad;RR)V" set_position;
    "SetDoodadPositionWithZ" "(Hdoodad;RRR)V" set_position_with_z;
    "GetDoodadPositionLoc" "(Hdoodad;)Hlocation;" position;
    "SetDoodadPositionLoc" "(Hdoodad;Hlocation;)V" set_position_loc;
    "GetDoodadScreenX" "(Hdoodad;)R" on_screen::<0>;
    "GetDoodadScreenY" "(Hdoodad;)R" on_screen::<1>;
    "GetDoodadMatrixScaleX" "(Hdoodad;)R" size::<0>;
    "GetDoodadMatrixScaleY" "(Hdoodad;)R" size::<1>;
    "GetDoodadMatrixScaleZ" "(Hdoodad;)R" size::<2>;
    "SetDoodadMatrixScale" "(Hdoodad;RRR)V" set_matrix;
    "ResetDoodadMatrix" "(Hdoodad;)V" reset_matrix;
    "SetDoodadOrientationEx" "(Hdoodad;RRRI)V" set_orientation_ex;
    "GetDoodadYaw" "(Hdoodad;)R" yaw;
    "SetDoodadYaw" "(Hdoodad;R)V" set_yaw;
    "GetDoodadFacing" "(Hdoodad;)R" yaw;
    "SetDoodadFacing" "(Hdoodad;R)V" set_yaw;
    "GetDoodadPitch" "(Hdoodad;)R" lean::<0>;
    "SetDoodadPitch" "(Hdoodad;R)V" set_lean::<0>;
    "GetDoodadRoll" "(Hdoodad;)R" lean::<1>;
    "SetDoodadRoll" "(Hdoodad;R)V" set_lean::<1>;
    "SetDoodadOrientation" "(Hdoodad;RRR)V" set_orientation;
    "GetDoodadPlayerColour" "(Hdoodad;)Hplayercolor;" player;
    "SetDoodadPlayerColour" "(Hdoodad;Hplayercolor;)V" set_player_colour;
    "GetDoodadModel" "(Hdoodad;)S" model;
    "SetDoodadModel" "(Hdoodad;S)V" set_model;
    "SetDoodadModelEx" "(Hdoodad;SI)V" set_model_ex;
    "GetDoodadMaterialTexture" "(Hdoodad;II)S" material_texture;
    "SetDoodadMaterialTexture" "(Hdoodad;SII)V" set_material_texture;
    "GetDoodadTexture" "(Hdoodad;I)S" texture;
    "SetDoodadTexture" "(Hdoodad;SI)V" set_texture;
    "SetDoodadReplaceableTexture" "(Hdoodad;SI)V" set_replaceable_texture;
    "IsDoodadVisible" "(Hdoodad;)B" is_visible;
    "ShowDoodad" "(Hdoodad;B)V" show;
    "SetDoodadAnimationWithRarityByIndex" "(Hdoodad;IHraritycontrol;)V" set_number;
    "SetDoodadAnimationWithRarity" "(Hdoodad;SHraritycontrol;)V" set_animation_rarity;
    "SetDoodadAnimationByIndex" "(Hdoodad;I)V" set_number;
    "SetDoodadAnimationEx" "(Hdoodad;S)V" set_animation;
    "QueueDoodadAnimationByIndex" "(Hdoodad;I)V" queue_number;
    "QueueDoodadAnimation" "(Hdoodad;S)V" queue_animation;
    "GetDoodadAnimationOffsetPercent" "(Hdoodad;)R" offset;
    "SetDoodadAnimationOffsetPercent" "(Hdoodad;R)V" set_offset;
    "IsDoodadAnimationFrozen" "(Hdoodad;)B" is_frozen;
    "SetDoodadAnimationFrozen" "(Hdoodad;B)V" set_frozen;
    "GetFilterDoodad" "()Hdoodad;" now::<BY_FILTER>;
    "GetEnumDoodad" "()Hdoodad;" now::<BY_CODE>;
    "EnumDoodadsInRange" "(RRRHboolexpr;C)V" in_range;
    "EnumDoodadsInRangeEx" "(RRRIBHboolexpr;C)V" in_range_ex;
    "EnumDoodadsInRect" "(Hrect;Hboolexpr;C)V" in_rect;
    "EnumDoodadsInRectEx" "(Hrect;IBHboolexpr;C)V" in_rect_ex;
};

/// What a `war3image`'s asked that no native of theirs alone does.
const AS_IMAGES: &[Native] = natives! {
    "GetDoodadHeight" "(Hdoodad;)R" height;
    "SetDoodadHeight" "(Hdoodad;R)V" set_height;
    "ResetDoodadZ" "(Hdoodad;)V" reset_z;
    "GetDoodadVertexColour" "(Hdoodad;)I" tint;
    "SetDoodadVisible" "(Hdoodad;B)V" show;
    "SetDoodadAnimation" "(Hdoodad;S)V" set_animation;
    "GetDoodadModelObjectX" "(Hdoodad;S)R" axis::<0>;
    "GetDoodadModelObjectY" "(Hdoodad;S)R" axis::<1>;
    "GetDoodadModelObjectZ" "(Hdoodad;S)R" axis::<2>;
    "GetDoodadModelObjectPositionLoc" "(Hdoodad;S)Hlocation;" position;
};

#[cfg(test)]
#[path = "doodads.test.rs"]
mod tests;
