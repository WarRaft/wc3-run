//! UjAPI's natives of a `sprite`: the model the game draws for a unit, an
//! item, a destructable, an effect, a trackable, a projectile, a frame; one the script
//! makes and attaches to another; and what of a model all of them ask by
//! their own names (`SetUnitTexture`, `GetItemModelObjectX`, `Is...SpriteFlag`).
//! docs/ujapi.md says where ours differ.
//!
//! A sprite's no agent, so its handle's a number of ours: whose it is
//! ([`Key`]) hashed, the same on every machine whoever asked first. An odd
//! one, high: no agent's handle, no object's place (`handlelists` holds both).
//!
//! What's done to the sprite of something of the world goes to its own
//! natives (`war3images`): they keep it, a save has it. The rest is done on
//! the sprite here, by the ways the game does it, and kept ([`State`]): a
//! save has only what the game knows of, a frame's sprite and one the
//! script made not at all. A unit's own place and turn are the game's to
//! put: another set holds till it does (it moves, a load). A sprite of the
//! script's own is held by one
//! reference of ours till `RemoveSprite`, whatever becomes of what it's on.

use super::handlelists;
use super::model_parts::{self, Parts};
use super::reforged_abilities::{agent, id_of, method};
use super::reforged_camera::text;
use super::reforged_effects::{self as effects, Look};
use super::war3images::{self as images, asked, bits, degrees, number, sprite};
use super::{bones, frame_looks, frames, inspector, projectiles, reforged_units as units, unit_ways};
use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::Mutex;

type Id = (u32, u32);

/// Made (fastcall: 1 a `CSpriteUber`, 0 a `CSpriteMini`), given a model (the
/// file; the words of its animations, 0, 0, 0), a reference taken, let go.
const MAKE: u32 = 0x6F4D_9830;
const GIVE_MODEL: u32 = 0x6F4D_8D60;
const WORDS: u32 = 0x6F30_FFE0;
const REF: u32 = 0x6F4C_40E0;
const UNREF: u32 = 0x6F4C_40A0;
/// Attached (fastcall: to which, at which point; the one), off what it's on.
const ATTACH: u32 = 0x6F4D_4BD0;
const DETACH: u32 = 0x6F4D_3400;
/// Its place (thiscall), its colour (fastcall: whether at once; ARGB), its
/// alpha, a player's colour (fastcall: the player, -1 none; the colour), a
/// texture in place of the model's of a number (fastcall: the texture; the
/// number), an animation by its number (fastcall: which; how), its time
/// stopped (fastcall: whether).
const PUT: u32 = 0x6F4D_3180;
const TINT_IT: u32 = 0x6F4D_3220;
const ALPHA: u32 = 0x6F4D_3250;
const PLAYER_COLOR: u32 = 0x6F31_4C80;
const REPLACE: u32 = 0x6F4D_32E0;
const ANIMATE: u32 = 0x6F4D_7C00;
const STOP: u32 = 0x6F4D_31D0;
const STAND: u32 = 0;

/// Its methods: a step (0 ms, 0, 0, 1: placed as it is), its colours
/// brought up to it, its axes, scale, speed; what they're now.
const M_STEP: u32 = 0xC;
const M_COLORS: u32 = 0x14;
const M_AXES: u32 = 0x18;
const M_SCALE: u32 = 0x24;
const M_SPEED: u32 = 0x28;
const M_AXES_NOW: u32 = 0x38;
const M_PLACE_NOW: u32 = 0x3C;
const M_SCALE_NOW: u32 = 0x44;
const M_SPEED_NOW: u32 = 0x48;
/// Its model's instance, what it's on, its flags, its colour (a uber's),
/// those on it (the first; each: +4 the next, +8 the sprite).
const INSTANCE: u32 = 0x20;
const ON: u32 = 0x24;
const FLAGS: u32 = 0x28;
const TINT: u32 = 0x148;
const FIRST: u32 = 0x80;
const NEXT: u32 = 0x4;
const THE_SPRITE: u32 = 0x8;
/// Flags: it's on another; its time's stopped; which of the two it is.
const LINKED: u32 = 0x1_0000;
/// Whether it's been in this machine's picture: never told, as it isn't the
/// same at another player's.
const UPDATED: u32 = 0x20_0000;
const PAUSED: u32 = 0x8_0000;
const UBER: u32 = 0x40_0000;
const MINI: u32 = 0x80_0000;
/// What it is, not to be said by a script: the game goes by it.
const ITS_OWN: u32 = LINKED | UBER | MINI;

/// An instance's: its materials (how many, they), its place in the world.
const MATERIALS: u32 = 0x2C;
const PLACED_AT: u32 = 0x64 + 36;
/// A material's references; its layers (how many, they: 0x24 each, +0x10 the
/// device's texture, +0x1C the texture); a copy of one (stdcall); a
/// texture's of the device.
const REFERENCES: u32 = 0x4;
const LAYERS: u32 = 0xC;
const LAYER: u32 = 0x24;
const DEVICE: u32 = 0x10;
const TEXTURE: u32 = 0x1C;
const COPY: u32 = 0x6F50_5130;
const OF_DEVICE: u32 = 0xC;

const N_LOCATION: u32 = 0x6F3D_03B0;

/// Whose a sprite is.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Key {
    /// An agent's, by its numbers.
    Of(Id),
    /// A frame's, by its number.
    Frame(u32),
    /// The script's own, by when it was made.
    Made(u32),
    /// No sprite: a doodad's handle, by its number (`doodads`).
    Doodad(u32),
}

/// One the script made: which of the two, its model, what it's on and where.
#[derive(Clone, Default, Debug, PartialEq)]
struct Made {
    uber: bool,
    on: Option<(Key, String)>,
    sprite: u32,
}

/// A texture of a model's: by its number there, a material's layer's, the
/// one the game puts in by its number.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Which {
    Texture(u32),
    Layer(u32, u32),
    Replaced(u32),
}

/// What's been set of a sprite that the game doesn't keep: of an agent's its
/// textures and its player's colour alone.
#[derive(Clone, Default, Debug, PartialEq)]
struct State {
    /// The model the textures are of: another's are its own again.
    of: String,
    textures: Vec<(Which, String)>,
    model: String,
    player: Option<u32>,
    place: Option<[f32; 3]>,
    turn: Option<([f32; 3], [f32; 3])>,
    scale: Option<f32>,
    speed: Option<f32>,
    tint: Option<u32>,
    animation: Option<u32>,
    stopped: bool,
    on: u32,
    off: u32,
}

#[derive(Default)]
struct Kept {
    numbers: BTreeMap<u32, Key>,
    states: BTreeMap<Key, State>,
    made: BTreeMap<u32, Made>,
    /// How many the script has made.
    count: u32,
}

/// A save's been loaded, its interface not made yet.
static LOADED: Mutex<bool> = Mutex::new(false);
static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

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
    words.iter().zip(0..).for_each(|(&w, i)| wr(at + i * 4, w));
    let r = f(at);
    heap::free(at);
    r
}

// The handles.

const NUMBERS: u32 = 0x4000_0000;

/// A sprite's handle.
pub(super) fn handle(key: &Key) -> u64 {
    let words = match key {
        Key::Of((row, serial)) => [0, *row, *serial],
        Key::Frame(h) => [1, *h, 0],
        Key::Made(n) => [2, *n, 0],
        Key::Doodad(n) => [3, *n, 0],
    };
    let hash = words.iter().flat_map(|w| w.to_le_bytes()).fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    let mut n = NUMBERS | hash & 0x0FFF_FFFE | 1;
    kept(|k| {
        while k.numbers.get(&n).is_some_and(|x| x != key) {
            n = NUMBERS | (n + 2) & 0x0FFF_FFFF;
        }
        k.numbers.insert(n, key.clone());
    });
    n as u64
}

/// Whose a handle's, if it's a sprite's.
pub(super) fn key_of(handle: u32) -> Option<Key> {
    if handle & 0xF000_0001 != NUMBERS | 1 {
        return None;
    }
    kept(|k| k.numbers.get(&handle).cloned())
}

/// Whether a handle's a sprite, a doodad there is still (`handlelists`).
pub(super) fn is_there(cpu: &mut dyn Cpu, handle: u32) -> bool {
    match key_of(handle) {
        Some(Key::Doodad(i)) => super::doodads::is_there(i),
        k => k.is_some_and(|k| find(cpu, &k).is_some()),
    }
}

/// The same with nothing of the game's called: its owner's there.
pub(super) fn is_left(handle: u32) -> bool {
    match key_of(handle) {
        Some(Key::Of(id)) => handlelists::live(id).is_some(),
        Some(Key::Made(n)) => kept(|k| k.made.contains_key(&n)),
        Some(Key::Frame(_)) => true,
        Some(Key::Doodad(i)) => super::doodads::is_there(i),
        None => false,
    }
}

/// What of the world a sprite's of: a widget, an effect.
pub(super) fn thing_of(cpu: &mut dyn Cpu, key: &Key) -> Option<u32> {
    let Key::Of(id) = key else { return None };
    let o = agent(cpu, *id)?;
    [handlelists::WIDGET, handlelists::EFFECT, handlelists::TRACKABLE].into_iter().any(|k| handlelists::is_a(cpu, o, k)).then_some(o)
}

/// The sprite, if there's one now.
fn find(cpu: &mut dyn Cpu, key: &Key) -> Option<u32> {
    match key {
        Key::Of(id) => agent(cpu, *id).and_then(sprite),
        Key::Frame(h) => {
            let (f, complex) = frames::frame(cpu, *h)?;
            (complex && inspector::is_a(f, "CSpriteFrame") && rd(f + 0x174) != 0).then(|| rd(rd(f + 0x178))).filter(|&s| s != 0)
        }
        Key::Made(n) => kept(|k| k.made.get(n).map(|m| m.sprite)).filter(|&s| s != 0),
        Key::Doodad(_) => None,
    }
}

/// What a native's first argument is: any of the world's (or a sprite), a
/// projectile, a frame, a sprite.
const THING: u8 = 0;
const PROJECTILE: u8 = 1;
const FRAME: u8 = 2;
const SPRITE: u8 = 3;

fn first<const W: u8>(c: &mut Call) -> Option<Key> {
    let h = c.arg(0);
    match W {
        THING => key_of(h).or_else(|| images::thing(c.cpu, h).map(|o| Key::Of(id_of(o)))),
        PROJECTILE => projectiles::projectile(c).map(|p| Key::Of(id_of(p))),
        FRAME => (h != 0).then_some(Key::Frame(h)),
        _ => key_of(h),
    }
}

fn target<const W: u8>(c: &mut Call) -> Option<(Key, u32)> {
    let key = first::<W>(c)?;
    let s = find(c.cpu, &key)?;
    Some((key, s))
}

/// Whether the call's for something of the world's own natives.
fn its(c: &mut Call) -> bool {
    let h = c.arg(0);
    key_of(h).is_some_and(|k| thing_of(c.cpu, &k).is_some())
}

/// What's set of one kept: of an agent's sprite only what the game doesn't
/// keep itself.
fn keep(cpu: &mut dyn Cpu, key: &Key, f: impl FnOnce(&mut State)) {
    if kept(|k| k.states.len() % 256 == 255 && !k.states.contains_key(key)) {
        let all: Vec<Key> = kept(|k| k.states.keys().cloned().collect());
        for k in all {
            if matches!(k, Key::Of(id) if agent(cpu, id).is_none()) {
                kept(|s| s.states.remove(&k));
            }
        }
    }
    kept(|k| {
        let s = k.states.entry(key.clone()).or_default();
        f(s);
        if *s == State::default() {
            k.states.remove(key);
        }
    });
}

fn keep_own(cpu: &mut dyn Cpu, key: &Key, f: impl FnOnce(&mut State)) {
    if !matches!(key, Key::Of(_)) {
        keep(cpu, key, f);
    }
}

fn state(key: &Key) -> State {
    kept(|k| k.states.get(key).cloned()).unwrap_or_default()
}

fn is_uber(s: u32) -> bool {
    rd(s + FLAGS) & UBER != 0
}

fn own<const W: u8>(c: &mut Call) -> u64 {
    first::<W>(c).filter(|k| find(c.cpu, k).is_some()).map_or(0, |k| handle(&k))
}

// Its flags.

fn flags<const W: u8>(c: &mut Call) -> u64 {
    target::<W>(c).map_or(0, |(_, s)| rd(s + FLAGS) & !UPDATED) as u64
}

fn is_flag<const W: u8>(c: &mut Call) -> u64 {
    let flag = c.arg(1);
    target::<W>(c).is_some_and(|(_, s)| flag != 0 && rd(s + FLAGS) & !UPDATED & flag == flag) as u64
}

fn set_flag<const W: u8>(c: &mut Call) -> u64 {
    let (flag, on) = (c.arg(1) & !ITS_OWN, c.arg(2) != 0);
    let Some((key, s)) = target::<W>(c) else { return 0 };
    if flag & PAUSED != 0 {
        hook::call_fast(c.cpu, STOP, s, on as u32, &[]);
    }
    let now = rd(s + FLAGS);
    wr(s + FLAGS, if on { now | flag } else { now & !flag });
    keep_own(c.cpu, &key, |k| {
        k.on = if on { k.on | flag } else { k.on & !flag };
        k.off = if on { k.off & !flag } else { k.off | flag };
    });
    0
}

fn uber(c: &mut Call) -> u64 {
    target::<SPRITE>(c).is_some_and(|(_, s)| is_uber(s)) as u64
}

fn convert_flag(c: &mut Call) -> u64 {
    c.arg(0) as u64
}

// Where it is.

/// Of one on another: where that has it.
fn place(cpu: &mut dyn Cpu, s: u32) -> [f32; 3] {
    let instance = rd(s + INSTANCE);
    if rd(s + FLAGS) & LINKED != 0 && instance != 0 {
        placed(cpu, s);
        return std::array::from_fn(|i| real(instance + PLACED_AT + i as u32 * 4));
    }
    with(&[0; 3], |at| {
        let p = method(cpu, s, M_PLACE_NOW, &[at]);
        std::array::from_fn(|i| real(p + i as u32 * 4))
    })
}

/// The one it's all on placed as it is now, what's on it too.
fn placed(cpu: &mut dyn Cpu, s: u32) {
    let mut root = s;
    while rd(root + FLAGS) & LINKED != 0 && rd(root + ON) != 0 {
        root = rd(root + ON);
    }
    method(cpu, root, M_STEP, &[0, 0, 0, 1]);
}

fn axis<const AXIS: usize>(c: &mut Call) -> u64 {
    target::<SPRITE>(c).map_or(0, |(_, s)| bits(place(c.cpu, s)[AXIS]))
}

fn move_to(c: &mut Call, to: [Option<f32>; 3]) -> u64 {
    if let Some((key, s)) = target::<SPRITE>(c) {
        let now = place(c.cpu, s);
        let at: [f32; 3] = std::array::from_fn(|i| to[i].unwrap_or(now[i]));
        hook::call_fast(c.cpu, PUT, s, 0, &at.map(f32::to_bits));
        keep_own(c.cpu, &key, |k| k.place = Some(at));
    }
    0
}

fn set_axis<const AXIS: usize>(c: &mut Call) -> u64 {
    let Some(v) = number(c, 1) else { return 0 };
    let mut to = [None; 3];
    to[AXIS] = Some(v);
    move_to(c, to)
}

fn set_position(c: &mut Call) -> u64 {
    let (Some(x), Some(y)) = (number(c, 1), number(c, 2)) else { return 0 };
    move_to(c, [Some(x), Some(y), None])
}

fn set_position_with_z(c: &mut Call) -> u64 {
    let (Some(x), Some(y), Some(z)) = (number(c, 1), number(c, 2), number(c, 3)) else { return 0 };
    move_to(c, [Some(x), Some(y), Some(z)])
}

fn set_position_loc(c: &mut Call) -> u64 {
    let Some([x, y]) = images::location(c, 1) else { return 0 };
    move_to(c, [Some(x), Some(y), None])
}

pub(super) fn location(cpu: &mut dyn Cpu, [x, y, _]: [f32; 3]) -> u64 {
    with(&[x.to_bits(), y.to_bits()], |at| cpu.call(N_LOCATION, &[at, at + 4])) as u64
}

fn position(c: &mut Call) -> u64 {
    let Some((_, s)) = target::<SPRITE>(c) else { return 0 };
    let at = place(c.cpu, s);
    location(c.cpu, at)
}

fn on_screen<const W: u8, const SIDE: u32>(c: &mut Call) -> u64 {
    let Some((_, s)) = target::<W>(c) else { return 0 };
    let at = place(c.cpu, s);
    unit_ways::point_on_screen(c.cpu, at, SIDE)
}

// The model's parts.

fn parts(cpu: &mut dyn Cpu, s: u32) -> Arc<Parts> {
    let file = images::file_of(s);
    if file.is_empty() { Arc::default() } else { model_parts::of(cpu, &file) }
}

/// Where a part of the model is in the world, by its name; where the sprite
/// is with none of it.
fn part(c: &mut Call, s: u32) -> [f32; 3] {
    let name = c.arg(1);
    let name = text(c.cpu, name);
    let instance = rd(s + INSTANCE);
    if let Some(n) = model_parts::named(&parts(c.cpu, s).nodes, &name).filter(|_| instance != 0) {
        let all = bones::places(c.cpu, instance, |cpu| placed(cpu, s));
        if let Some((_, at)) = all.iter().find(|p| p.0 == n) {
            return *at;
        }
    }
    place(c.cpu, s)
}

fn part_axis<const W: u8, const AXIS: usize>(c: &mut Call) -> u64 {
    target::<W>(c).map_or(0, |(_, s)| bits(part(c, s)[AXIS]))
}

fn part_position<const W: u8>(c: &mut Call) -> u64 {
    let at = target::<W>(c).map_or([0.0; 3], |(_, s)| part(c, s));
    location(c.cpu, at)
}

// Its textures.

/// A material's layer, where the instance has it.
fn layer(s: u32, m: u32, l: u32) -> Option<u32> {
    let instance = rd(s + INSTANCE);
    if instance == 0 || m >= rd(instance + MATERIALS) {
        return None;
    }
    let material = rd(rd(instance + MATERIALS + 4) + m * 4);
    (material != 0 && l < rd(material + LAYERS)).then(|| rd(material + LAYERS + 4) + l * LAYER)
}

/// What a layer draws, by the texture's own file: none for one the game
/// drew itself (a player's colour).
fn drawn(s: u32, m: u32, l: u32) -> String {
    let t = layer(s, m, l).map_or(0, |at| rd(at + TEXTURE));
    inspector::texture(t).filter(|n| t != 0 && n != &inspector::class(t)).unwrap_or_default()
}

/// The layers that draw a texture of the model's.
pub(super) fn drawing(parts: &Parts, texture: u32) -> Vec<(u32, u32)> {
    let layers = |(m, ls): (usize, &Vec<u32>)| {
        ls.iter().enumerate().filter(|(_, t)| **t == texture).map(|(l, _)| (m as u32, l as u32)).collect::<Vec<_>>()
    };
    parts.materials.iter().enumerate().flat_map(layers).collect()
}

fn material_texture<const W: u8>(c: &mut Call) -> u64 {
    let (m, l) = (c.arg(1), c.arg(2));
    let name = target::<W>(c).map_or(String::new(), |(_, s)| drawn(s, m, l));
    frames::give_string(c.cpu, name)
}

fn texture<const W: u8>(c: &mut Call) -> u64 {
    let n = c.arg(1);
    let name = match target::<W>(c) {
        Some((_, s)) => {
            let parts = parts(c.cpu, s);
            match drawing(&parts, n).first() {
                Some(&(m, l)) => drawn(s, m, l),
                None => parts.textures.get(n as usize).cloned().unwrap_or_default(),
            }
        }
        None => String::new(),
    };
    frames::give_string(c.cpu, name)
}

/// A texture put in: a layer's into a copy of the material of the sprite's
/// own (others of the model draw by the same).
/// (Of the sprite its instance alone is asked: a doodad has no more.)
pub(super) fn put_texture(cpu: &mut dyn Cpu, s: u32, parts: &Parts, which: Which, file: &str) -> bool {
    let layers = match which {
        Which::Layer(m, l) => vec![(m, l)],
        Which::Texture(n) => drawing(parts, n),
        Which::Replaced(_) => Vec::new(),
    };
    let layers: Vec<_> = layers.into_iter().filter(|&(m, l)| layer(s, m, l).is_some()).collect();
    if layers.is_empty() && !matches!(which, Which::Replaced(_)) || rd(s + INSTANCE) == 0 {
        return false;
    }
    let t = match inspector::load_texture(cpu, file) {
        Ok(t) => t,
        Err(e) => {
            log::warn!("sprites: {e}");
            return false;
        }
    };
    if let Which::Replaced(n) = which {
        hook::call_fast(cpu, REPLACE, s, t, &[n]);
    }
    for (m, l) in layers {
        let slot = rd(rd(s + INSTANCE) + MATERIALS + 4) + m * 4;
        let material = rd(slot);
        if rd(material + REFERENCES) != 1 {
            let own = hook::call_fast(cpu, COPY, 0, 0, &[material]);
            if own == 0 {
                continue;
            }
            wr(slot, own);
            hook::call_fast(cpu, UNREF, material, 0, &[]);
        }
        let Some(at) = layer(s, m, l) else { continue };
        let was = rd(at + TEXTURE);
        hook::call_fast(cpu, REF, t, 0, &[]);
        wr(at + TEXTURE, t);
        wr(at + DEVICE, rd(t + OF_DEVICE));
        if was != 0 {
            hook::call_fast(cpu, UNREF, was, 0, &[]);
        }
    }
    hook::call_fast(cpu, UNREF, t, 0, &[]);
    true
}

fn set_texture_of<const W: u8>(c: &mut Call, which: Which) -> u64 {
    let file = c.arg(1);
    let file = text(c.cpu, file);
    let Some((key, s)) = target::<W>(c).filter(|_| !file.is_empty()) else { return 0 };
    let parts = parts(c.cpu, s);
    if put_texture(c.cpu, s, &parts, which, &file) {
        let of = images::file_of(s);
        keep(c.cpu, &key, |k| {
            if k.of != of {
                k.textures.clear();
                k.of = of;
            }
            k.textures.retain(|t| t.0 != which);
            k.textures.push((which, file));
        });
    }
    0
}

fn set_texture<const W: u8>(c: &mut Call) -> u64 {
    let n = c.arg(2);
    set_texture_of::<W>(c, Which::Texture(n))
}

fn set_material_texture<const W: u8>(c: &mut Call) -> u64 {
    let (m, l) = (c.arg(2), c.arg(3));
    set_texture_of::<W>(c, Which::Layer(m, l))
}

fn set_replaceable_texture<const W: u8>(c: &mut Call) -> u64 {
    let n = c.arg(2);
    set_texture_of::<W>(c, Which::Replaced(n))
}

// Its look: a thing's by its own natives, the others' here.

/// A native that a sprite of the world's has done by its thing's.
macro_rules! or_its {
    ($c:ident, $f:expr) => {
        if W == SPRITE && its($c) {
            return $f($c);
        }
    };
}

fn by_method(cpu: &mut dyn Cpu, s: u32, m: u32) -> f32 {
    let f = rd(rd(s) + m);
    asked(cpu, f, s, [0; 4])
}

fn scale<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::scale);
    target::<W>(c).map_or(0, |(_, s)| bits(by_method(c.cpu, s, M_SCALE_NOW)))
}

fn set_scale<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_scale);
    if let (Some((key, s)), Some(v)) = (target::<W>(c), number(c, 1)) {
        method(c.cpu, s, M_SCALE, &[v.to_bits()]);
        keep_own(c.cpu, &key, |k| k.scale = Some(v));
    }
    0
}

fn speed<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::speed);
    target::<W>(c).map_or(0, |(_, s)| bits(by_method(c.cpu, s, M_SPEED_NOW)))
}

fn set_speed<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_speed);
    if let (Some((key, s)), Some(v)) = (target::<W>(c), number(c, 1)) {
        method(c.cpu, s, M_SPEED, &[v.to_bits()]);
        keep_own(c.cpu, &key, |k| k.speed = Some(v));
    }
    0
}

/// The sprite's: what it's on or of keeps its own.
fn player_colour<const W: u8>(c: &mut Call) -> u64 {
    let Some((key, _)) = target::<W>(c) else { return 0 };
    if let Some(p) = state(&key).player {
        return p as u64;
    }
    match key {
        Key::Of(id) => agent(c.cpu, id).map_or(0, |o| rd(o + 0x24) & 0xFF) as u64,
        _ => 0,
    }
}

fn set_player_colour<const W: u8>(c: &mut Call) -> u64 {
    let color = c.arg(1);
    if let Some((key, s)) = target::<W>(c).filter(|_| color < 16) {
        hook::call_fast(c.cpu, PLAYER_COLOR, s, u32::MAX, &[color]);
        keep(c.cpu, &key, |k| k.player = Some(color));
    }
    0
}

/// ARGB. (A mini has none to read: what's been set.)
fn tint_now(key: &Key, s: u32) -> u32 {
    if is_uber(s) { rd(s + TINT) } else { state(key).tint.unwrap_or(u32::MAX) }
}

fn tint<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::tint);
    target::<W>(c).map_or(0, |(key, s)| tint_now(&key, s)) as u64
}

fn alpha<const W: u8>(c: &mut Call) -> u64 {
    tint::<W>(c) >> 24
}

fn paint(cpu: &mut dyn Cpu, s: u32, argb: u32) {
    hook::call_fast(cpu, TINT_IT, s, is_uber(s) as u32, &[argb]);
    if is_uber(s) {
        method(cpu, s, M_COLORS, &[]);
    } else {
        hook::call_fast(cpu, ALPHA, s, argb >> 24, &[0]);
    }
}

fn painted<const W: u8>(c: &mut Call, argb: impl FnOnce(u32) -> u32) -> u64 {
    if let Some((key, s)) = target::<W>(c) {
        let argb = argb(tint_now(&key, s));
        paint(c.cpu, s, argb);
        keep_own(c.cpu, &key, |k| k.tint = Some(argb));
    }
    0
}

fn set_tint<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_colour);
    let argb = c.arg(1);
    painted::<W>(c, |_| argb)
}

fn set_alpha<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_alpha);
    let a = (c.arg(1) as i32).clamp(0, 255) as u32;
    painted::<W>(c, |now| now & 0xFF_FFFF | a << 24)
}

fn set_vertex_tint<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_tint);
    let [r, g, b, a] = [1, 2, 3, 4].map(|n| (c.arg(n) as i32).clamp(0, 255) as u8);
    painted::<W>(c, |_| u32::from_be_bytes([a, r, g, b]))
}

// How it's turned.

/// How a sprite of ours is turned: what's been set, else as its axes are.
fn turned(cpu: &mut dyn Cpu, key: &Key, s: u32) -> ([f32; 3], [f32; 3]) {
    state(key).turn.unwrap_or_else(|| {
        let yaw = with(&[0; 9], |at| {
            let m = method(cpu, s, M_AXES_NOW, &[at]);
            libm::atan2f(real(m + 4), real(m))
        });
        ([yaw, 0.0, 0.0], [1.0; 3])
    })
}

fn dress(cpu: &mut dyn Cpu, s: u32, (turn, size): ([f32; 3], [f32; 3])) {
    let axes = Look { turn, size, uj: true, ..Look::default() }.axes();
    with(&axes.map(f32::to_bits), |m| method(cpu, s, M_AXES, &[m]));
}

fn turn<const W: u8>(c: &mut Call, f: impl FnOnce(&mut [f32; 3], &mut [f32; 3])) -> u64 {
    if let Some((key, s)) = target::<W>(c) {
        let (mut turn, mut size) = turned(c.cpu, &key, s);
        f(&mut turn, &mut size);
        dress(c.cpu, s, (turn, size));
        keep_own(c.cpu, &key, |k| k.turn = Some((turn, size)));
    }
    0
}

fn angle<const W: u8, const AXIS: usize>(c: &mut Call) -> u64 {
    or_its!(c, if AXIS == 0 { images::yaw } else { images::angle::<AXIS> });
    target::<W>(c).map_or(0, |(key, s)| bits(degrees(turned(c.cpu, &key, s).0[AXIS])))
}

fn set_angle<const W: u8, const AXIS: usize>(c: &mut Call) -> u64 {
    or_its!(c, if AXIS == 0 { images::set_yaw } else { images::set_angle::<AXIS> });
    let Some(v) = number(c, 1) else { return 0 };
    turn::<W>(c, |t, _| t[AXIS] = v.to_radians())
}

fn set_orientation<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_orientation);
    let (Some(yaw), Some(pitch), Some(roll)) = (number(c, 1), number(c, 2), number(c, 3)) else { return 0 };
    turn::<W>(c, |t, _| *t = [yaw, pitch, roll].map(f32::to_radians))
}

/// The yaw, the pitch, the roll (degrees) that turn by the pitch and the roll
/// last ([`Look`]) as these do in an order: 0 XYZ, 1 YZX, 2 ZXY, 3 ZYX (as
/// they are), 4 YXZ, 5 XZY. None for another.
pub(super) fn in_order(turn: [f32; 3], order: u32) -> Option<[f32; 3]> {
    const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0], [1, 0, 2], [0, 2, 1]];
    let order = *ORDERS.get(order as usize)?;
    if order == [2, 1, 0] {
        return Some(turn);
    }
    let about = |axis: usize| {
        let (s, c) = libm::sincosf([turn[2], turn[1], turn[0]][axis].to_radians());
        match axis {
            0 => [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]],
            1 => [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
            _ => [[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]],
        }
    };
    let by = |a: [[f32; 3]; 3], b: [[f32; 3]; 3]| -> [[f32; 3]; 3] {
        std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
    };
    let [x, y, z] = by(by(about(order[2]), about(order[1])), about(order[0]));
    Some([libm::atan2f(x[1], x[0]), libm::asinf(x[2].clamp(-1.0, 1.0)), libm::atan2f(y[2], z[2])].map(f32::to_degrees))
}

pub(super) fn angles(c: &mut Call) -> Option<[f32; 3]> {
    let turn = [number(c, 1)?, number(c, 2)?, number(c, 3)?];
    in_order(turn, c.arg(4))
}

fn set_orientation_ex<const W: u8>(c: &mut Call) -> u64 {
    let Some([yaw, pitch, roll]) = angles(c) else { return 0 };
    if W == THING || W == SPRITE && its(c) {
        images::orient(c, [yaw, pitch, roll]);
        return 0;
    }
    if W == PROJECTILE {
        projectiles::orient(c, [yaw, pitch, roll]);
        return 0;
    }
    turn::<W>(c, |t, _| *t = [yaw, pitch, roll].map(f32::to_radians))
}

fn size<const W: u8, const AXIS: usize>(c: &mut Call) -> u64 {
    or_its!(c, images::size::<AXIS>);
    target::<W>(c).map_or(0, |(key, s)| bits(turned(c.cpu, &key, s).1[AXIS]))
}

fn set_size<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_matrix);
    let (Some(x), Some(y), Some(z)) = (number(c, 1), number(c, 2), number(c, 3)) else { return 0 };
    turn::<W>(c, |_, size| *size = [x, y, z])
}

fn reset_size<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::reset_matrix);
    turn::<W>(c, |turn, size| (*turn, *size) = ([0.0; 3], [1.0; 3]))
}

// Its model, its animations.

fn model<const W: u8>(c: &mut Call) -> u64 {
    let name = target::<W>(c).map_or(String::new(), |(_, s)| images::file_of(s));
    frames::give_string(c.cpu, name)
}

/// A model given to a sprite; it stands. What's on it is off (the points are
/// the old one's), what the script put there put again.
fn give_model(cpu: &mut dyn Cpu, key: &Key, s: u32, file: &str) {
    let on = rd(s + ON) != 0;
    if on {
        hook::call_fast(cpu, DETACH, s, 0, &[]);
    }
    for child in children(s) {
        hook::call_fast(cpu, DETACH, child, 0, &[]);
    }
    let name = frames::guest_cstr(file);
    let words = cpu.call(WORDS, &[]);
    hook::call_fast(cpu, GIVE_MODEL, s, name, &[words, 0, 0, 0]);
    heap::free(name);
    if is_uber(s) {
        if let Err(e) = frame_looks::animate_sprite(cpu, s, STAND, 0) {
            log::warn!("sprites: {file}: {e}");
        }
    } else {
        hook::call_fast(cpu, ANIMATE, s, 0, &[0]);
    }
    attach_all(cpu, key);
}

/// Those the script has on something, and one of its own on another, put
/// where they aren't.
fn attach_all(cpu: &mut dyn Cpu, of: &Key) {
    let all: Vec<(u32, Made)> = kept(|k| k.made.iter().map(|(n, m)| (*n, m.clone())).collect());
    for (n, m) in all {
        let Some((on, point)) = m.on.filter(|(on, _)| on == of || Key::Made(n) == *of) else { continue };
        if rd(m.sprite + ON) == 0
            && let Some(to) = find(cpu, &on)
        {
            attach(cpu, m.sprite, to, &point);
        }
    }
}

fn set_model<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_model);
    let file = c.arg(1);
    let file = text(c.cpu, file);
    if let Some((key, s)) = target::<W>(c).filter(|_| !file.is_empty()) {
        if matches!(key, Key::Of(_)) {
            return projectiles::set_model_by(c.cpu, &key, &file);
        }
        give_model(c.cpu, &key, s, &file);
        keep(c.cpu, &key, |k| {
            k.model = file;
            k.textures.clear();
            k.of.clear();
            k.animation = None;
        });
        let state = state(&key);
        put(c.cpu, s, &state);
    }
    0
}

fn set_model_ex<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_model_ex);
    set_model::<W>(c);
    let color = c.arg(2);
    if let Some((key, s)) = target::<W>(c).filter(|_| color < 16) {
        hook::call_fast(c.cpu, PLAYER_COLOR, s, u32::MAX, &[color]);
        keep(c.cpu, &key, |k| k.player = Some(color));
    }
    0
}

fn animation<const W: u8>(c: &mut Call) -> u64 {
    target::<W>(c).map_or(0, |(_, s)| images::animation_by(c.cpu, s)) as u64
}

fn animation_name<const W: u8>(c: &mut Call) -> u64 {
    let name = target::<W>(c).map(|(_, s)| images::animation_name_by(c.cpu, s)).unwrap_or_default();
    frames::give_string(c.cpu, name)
}

fn offset<const W: u8>(c: &mut Call) -> u64 {
    target::<W>(c).map_or(0, |(_, s)| bits(images::offset_by(c.cpu, s)))
}

fn set_offset<const W: u8>(c: &mut Call) -> u64 {
    if let (Some((_, s)), Some(v)) = (target::<W>(c), number(c, 1)) {
        images::set_offset_by(c.cpu, s, v);
    }
    0
}

/// By a text's words (`how`: 2 after those there are; the rarest, any).
fn by_name<const W: u8>(c: &mut Call, how: u32) -> u64 {
    let name = c.arg(1);
    let name = text(c.cpu, name);
    if let Some((key, s)) = target::<W>(c) {
        let words = units::words(c.cpu, &name);
        effects::animate(c.cpu, s, &words, how);
        began(c.cpu, &key, s, how);
    }
    0
}

/// The one that's played kept, for a sprite the game's save hasn't.
fn began(cpu: &mut dyn Cpu, key: &Key, s: u32, how: u32) {
    if how & 2 == 0 && !matches!(key, Key::Of(_)) {
        let n = images::animation_by(cpu, s);
        keep(cpu, key, |k| k.animation = Some(n));
    }
}

fn set_animation<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_animation);
    by_name::<W>(c, 0)
}

fn queue_animation<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::queue_animation);
    by_name::<W>(c, 2)
}

fn set_animation_rarity<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_animation_rarity);
    let how = if c.arg(2) == 1 { 0x20 } else { 0x10 };
    by_name::<W>(c, how)
}

fn by_number<const W: u8>(c: &mut Call, how: u32) -> u64 {
    let n = c.arg(1);
    if let Some((key, s)) = target::<W>(c).filter(|t| rd(t.1 + INSTANCE) != 0) {
        hook::call_fast(c.cpu, ANIMATE, s, n, &[how]);
        began(c.cpu, &key, s, how);
    }
    0
}

fn set_animation_by_index<const W: u8>(c: &mut Call) -> u64 {
    by_number::<W>(c, 0)
}

fn queue_animation_by_index<const W: u8>(c: &mut Call) -> u64 {
    by_number::<W>(c, 2)
}

fn is_stopped<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::is_frozen);
    target::<W>(c).is_some_and(|(_, s)| rd(s + FLAGS) & PAUSED != 0) as u64
}

fn set_stopped<const W: u8>(c: &mut Call) -> u64 {
    or_its!(c, images::set_frozen);
    let on = c.arg(1) != 0;
    if let Some((key, s)) = target::<W>(c) {
        hook::call_fast(c.cpu, STOP, s, on as u32, &[]);
        keep_own(c.cpu, &key, |k| k.stopped = on);
    }
    0
}

// One on another.

/// What's on a sprite, the last put there first.
fn children(s: u32) -> Vec<u32> {
    let mut all = Vec::new();
    if !is_uber(s) {
        return all;
    }
    let mut node = rd(s + FIRST);
    while (node as i32) > 0 && all.len() < 1000 {
        all.push(rd(node + THE_SPRITE));
        node = rd(node + NEXT);
    }
    all.reverse();
    all
}

/// Whose a sprite on another is: the script's own, an agent's.
fn whose(cpu: &mut dyn Cpu, s: u32) -> Option<Key> {
    kept(|k| k.made.iter().find(|(_, m)| m.sprite == s).map(|(n, _)| Key::Made(*n)))
        .or_else(|| handlelists::with_sprite(cpu, s).map(|o| Key::Of(id_of(o))))
}

fn count(c: &mut Call) -> u64 {
    target::<SPRITE>(c).map_or(0, |(_, s)| children(s).len()) as u64
}

fn child(c: &mut Call) -> u64 {
    let n = c.arg(1) as usize;
    let Some(s) = target::<SPRITE>(c).and_then(|(_, s)| children(s).get(n).copied()) else { return 0 };
    whose(c.cpu, s).map_or(0, |k| handle(&k))
}

fn attach(cpu: &mut dyn Cpu, s: u32, to: u32, point: &str) -> bool {
    // (Not on itself, nor on what's on it.)
    let mut up = to;
    while up != 0 {
        if up == s {
            return false;
        }
        up = rd(up + ON);
    }
    let Some(n) = model_parts::named(&parts(cpu, to).points, point) else { return false };
    hook::call_fast(cpu, DETACH, s, 0, &[]);
    hook::call_fast(cpu, ATTACH, to, n, &[s]);
    rd(s + ON) == to
}

fn create(c: &mut Call) -> u64 {
    let uber = c.arg(0) != 0;
    made(c.cpu, uber).map_or(0, |k| handle(&k))
}

fn made(cpu: &mut dyn Cpu, uber: bool) -> Option<Key> {
    let sprite = hook::call_fast(cpu, MAKE, uber as u32, 0, &[]);
    (sprite != 0).then(|| {
        kept(|k| {
            k.count += 1;
            k.made.insert(k.count, Made { uber, on: None, sprite });
            Key::Made(k.count)
        })
    })
}

fn put_on(c: &mut Call, key: &Key, s: u32, target: u32, point: u32) {
    let point = text(c.cpu, point);
    let Some(on) = key_of(target) else { return };
    let Some(to) = find(c.cpu, &on) else { return };
    if attach(c.cpu, s, to, &point) || rd(s + INSTANCE) == 0 {
        if let Key::Made(n) = key {
            kept(|k| _ = k.made.entry(*n).and_modify(|m| m.on = Some((on, point))));
        }
    }
}

fn attach_to(c: &mut Call) -> u64 {
    let [h, to, point, ..] = c.args();
    let Some((key, s)) = target::<SPRITE>(c) else { return 0 };
    if !is_there(c.cpu, to) {
        return 0;
    }
    put_on(c, &key, s, to, point);
    h as u64
}

fn add_to(c: &mut Call) -> u64 {
    let [file, to, point, ..] = c.args();
    let file = text(c.cpu, file);
    if file.is_empty() || !is_there(c.cpu, to) {
        return 0;
    }
    let Some(key) = made(c.cpu, true) else { return 0 };
    let Some(s) = find(c.cpu, &key) else { return 0 };
    give_model(c.cpu, &key, s, &file);
    keep(c.cpu, &key, |k| k.model = file);
    put_on(c, &key, s, to, point);
    handle(&key)
}

fn detach(c: &mut Call) -> u64 {
    if let Some((key, s)) = target::<SPRITE>(c) {
        hook::call_fast(c.cpu, DETACH, s, 0, &[]);
        if let Key::Made(n) = key {
            kept(|k| _ = k.made.entry(n).and_modify(|m| m.on = None));
        }
    }
    0
}

/// One the script made gone; any other's its owner's, only taken off what
/// it's on.
fn remove(c: &mut Call) -> u64 {
    detach(c);
    let h = c.arg(0);
    if let Some(Key::Made(n)) = key_of(h) {
        let one = kept(|k| {
            k.states.remove(&Key::Made(n));
            k.numbers.remove(&h);
            k.made.remove(&n)
        });
        if let Some(m) = one {
            for child in children(m.sprite) {
                hook::call_fast(c.cpu, DETACH, child, 0, &[]);
            }
            hook::call_fast(c.cpu, UNREF, m.sprite, 0, &[]);
        }
    }
    0
}

// Lists of handles.

fn is_sprite(handle: u32) -> bool {
    key_of(handle).is_some_and(|k| !matches!(k, Key::Doodad(_)))
}

fn listed(c: &mut Call) -> Vec<u32> {
    handlelists::held_by(c).into_iter().filter(|&o| is_sprite(o)).collect()
}

fn list_count(c: &mut Call) -> u64 {
    listed(c).len() as u64
}

fn list_at(c: &mut Call) -> u64 {
    let n = c.arg(1) as usize;
    listed(c).get(n).copied().unwrap_or(0) as u64
}

fn list_now<const BY: usize>(_: &mut Call) -> u64 {
    handlelists::asked_now(BY).filter(|&o| is_sprite(o)).unwrap_or(0) as u64
}

// The save.

/// Everything set of a sprite put on it.
fn put(cpu: &mut dyn Cpu, s: u32, k: &State) {
    if let Some(at) = k.place {
        hook::call_fast(cpu, PUT, s, 0, &at.map(f32::to_bits));
    }
    if let Some(turn) = k.turn {
        dress(cpu, s, turn);
    }
    for (v, m) in [(k.scale, M_SCALE), (k.speed, M_SPEED)] {
        if let Some(v) = v {
            method(cpu, s, m, &[v.to_bits()]);
        }
    }
    if let Some(p) = k.player {
        hook::call_fast(cpu, PLAYER_COLOR, s, u32::MAX, &[p]);
    }
    if k.of == images::file_of(s) && !k.textures.is_empty() {
        let parts = parts(cpu, s);
        for (which, file) in &k.textures {
            put_texture(cpu, s, &parts, *which, file);
        }
    }
    if let Some(argb) = k.tint {
        paint(cpu, s, argb);
    }
    if let Some(n) = k.animation.filter(|_| rd(s + INSTANCE) != 0) {
        hook::call_fast(cpu, ANIMATE, s, n, &[0]);
    }
    let now = rd(s + FLAGS);
    wr(s + FLAGS, (now | k.on) & !k.off);
    let stopped = k.stopped || k.on & PAUSED != 0;
    if stopped || k.off & PAUSED != 0 {
        hook::call_fast(cpu, STOP, s, stopped as u32, &[]);
    }
}

/// The frames of an interface made again: their sprites as they were; after
/// a load all the others too: the game places and colours its units' ones
/// once more past ours.
pub(super) fn frames_made(cpu: &mut dyn Cpu) {
    let loaded = std::mem::take(&mut *LOADED.lock().unwrap());
    let all: Vec<(Key, State)> = kept(|k| k.states.iter().filter(|(k, _)| loaded || matches!(k, Key::Frame(_))).map(|(k, s)| (k.clone(), s.clone())).collect());
    for (key, state) in all {
        if let Some(s) = find(cpu, &key) {
            if !state.model.is_empty() && matches!(key, Key::Frame(_)) {
                give_model(cpu, &key, s, &state.model);
            }
            put(cpu, s, &state);
        }
    }
    let on: Vec<Key> = kept(|k| k.made.values().filter_map(|m| m.on.as_ref().map(|o| o.0.clone())).filter(|k| matches!(k, Key::Frame(_))).collect());
    on.iter().for_each(|k| attach_all(cpu, k));
}

/// Nothing of the last game's carried into the next. (Its sprites went with
/// the game's memory.)
pub fn forget() {
    *LOADED.lock().unwrap() = false;
    *KEPT.lock().unwrap() = None;
    model_parts::forget();
}

fn save_key(w: &mut Vec<u8>, key: &Key) {
    let words = match key {
        Key::Of((a, b)) => [0, *a, *b],
        Key::Frame(h) => [1, *h, 0],
        Key::Made(n) => [2, *n, 0],
        Key::Doodad(n) => [3, *n, 0],
    };
    words.iter().for_each(|&v| saved::u32(w, v));
}

fn load_key(r: &mut saved::Reader) -> Result<Key, String> {
    Ok(match (r.u32()?, r.u32()?, r.u32()?) {
        (0, a, b) => Key::Of((a, b)),
        (1, h, _) => Key::Frame(h),
        (2, n, _) => Key::Made(n),
        (3, n, _) => Key::Doodad(n),
        (k, ..) => return Err(format!("a sprite of no kind known ({k})")),
    })
}

pub(super) fn maybe(w: &mut Vec<u8>, v: Option<u32>) {
    saved::u32(w, v.is_some() as u32);
    saved::u32(w, v.unwrap_or(0));
}

pub(super) fn load_maybe(r: &mut saved::Reader) -> Result<Option<u32>, String> {
    let there = r.u32()? != 0;
    let v = r.u32()?;
    Ok(there.then_some(v))
}

pub(super) fn load_text(r: &mut saved::Reader) -> Result<String, String> {
    Ok(String::from_utf8_lossy(r.bytes()?).into_owned())
}

pub(super) fn save_textures(w: &mut Vec<u8>, all: &[(Which, String)]) {
    saved::u32(w, all.len() as u32);
    for (which, file) in all {
        let words = match which {
            Which::Texture(n) => [0, *n, 0],
            Which::Layer(m, l) => [1, *m, *l],
            Which::Replaced(n) => [2, *n, 0],
        };
        words.iter().for_each(|&v| saved::u32(w, v));
        saved::bytes(w, file.as_bytes());
    }
}

pub(super) fn load_textures(r: &mut saved::Reader) -> Result<Vec<(Which, String)>, String> {
    let mut all = Vec::new();
    for _ in 0..r.u32()? {
        let which = match (r.u32()?, r.u32()?, r.u32()?) {
            (0, n, _) => Which::Texture(n),
            (1, m, l) => Which::Layer(m, l),
            (_, n, _) => Which::Replaced(n),
        };
        all.push((which, load_text(r)?));
    }
    Ok(all)
}

impl State {
    fn save(&self, w: &mut Vec<u8>) {
        saved::bytes(w, self.of.as_bytes());
        save_textures(w, &self.textures);
        saved::bytes(w, self.model.as_bytes());
        let turn = self.turn.map(|(a, b)| [a, b].concat());
        let reals = self.place.iter().flatten().chain(turn.iter().flatten());
        saved::u32(w, self.place.is_some() as u32 | (self.turn.is_some() as u32) << 1);
        reals.for_each(|v| saved::u32(w, v.to_bits()));
        for v in [self.player, self.scale.map(f32::to_bits), self.speed.map(f32::to_bits), self.tint, self.animation] {
            maybe(w, v);
        }
        [self.stopped as u32, self.on, self.off].iter().for_each(|&v| saved::u32(w, v));
    }

    fn load(r: &mut saved::Reader) -> Result<State, String> {
        let mut s = State { of: load_text(r)?, textures: load_textures(r)?, ..State::default() };
        s.model = load_text(r)?;
        let there = r.u32()?;
        let mut three = || -> Result<[f32; 3], String> { Ok([r.u32()?, r.u32()?, r.u32()?].map(f32::from_bits)) };
        if there & 1 != 0 {
            s.place = Some(three()?);
        }
        if there & 2 != 0 {
            s.turn = Some((three()?, three()?));
        }
        s.player = load_maybe(r)?;
        s.scale = load_maybe(r)?.map(f32::from_bits);
        s.speed = load_maybe(r)?.map(f32::from_bits);
        s.tint = load_maybe(r)?;
        s.animation = load_maybe(r)?;
        (s.stopped, s.on, s.off) = (r.u32()? != 0, r.u32()?, r.u32()?);
        Ok(s)
    }
}

impl Kept {
    fn save(&self, w: &mut Vec<u8>) {
        saved::u32(w, self.numbers.len() as u32);
        for (n, key) in &self.numbers {
            saved::u32(w, *n);
            save_key(w, key);
        }
        saved::u32(w, self.states.len() as u32);
        for (key, state) in &self.states {
            save_key(w, key);
            state.save(w);
        }
        saved::u32(w, self.count);
        saved::u32(w, self.made.len() as u32);
        for (n, m) in &self.made {
            [*n, m.uber as u32, m.on.is_some() as u32].iter().for_each(|&v| saved::u32(w, v));
            if let Some((key, point)) = &m.on {
                save_key(w, key);
                saved::bytes(w, point.as_bytes());
            }
        }
    }

    fn load(r: &mut saved::Reader) -> Result<Kept, String> {
        let mut k = Kept::default();
        for _ in 0..r.u32()? {
            let n = r.u32()?;
            k.numbers.insert(n, load_key(r)?);
        }
        for _ in 0..r.u32()? {
            let key = load_key(r)?;
            k.states.insert(key, State::load(r)?);
        }
        k.count = r.u32()?;
        for _ in 0..r.u32()? {
            let (n, uber, on) = (r.u32()?, r.u32()? != 0, r.u32()? != 0);
            let on = if on { Some((load_key(r)?, load_text(r)?)) } else { None };
            k.made.insert(n, Made { uber, on, sprite: 0 });
        }
        Ok(k)
    }
}

pub fn save(w: &mut Vec<u8>) {
    kept(|k| k.save(w));
}

/// Last of all: the agents have their sprites and models already; the frames
/// make theirs when they're made (`frames_made`).
pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let k = Kept::load(r)?;
    let made: Vec<(u32, bool)> = k.made.iter().map(|(n, m)| (*n, m.uber)).collect();
    let states: Vec<(Key, State)> = k.states.iter().map(|(k, s)| (k.clone(), s.clone())).collect();
    *KEPT.lock().unwrap() = Some(k);
    for (n, uber) in &made {
        let s = hook::call_fast(cpu, MAKE, *uber as u32, 0, &[]);
        kept(|k| _ = k.made.entry(*n).and_modify(|m| m.sprite = s));
    }
    // (All have their models before any's on another.)
    for (key, state) in states.iter().filter(|(k, _)| !matches!(k, Key::Frame(_))) {
        if let Some(s) = find(cpu, key) {
            if !state.model.is_empty() {
                give_model(cpu, key, s, &state.model);
            }
            put(cpu, s, state);
        }
    }
    for (n, _) in made {
        attach_all(cpu, &Key::Made(n));
    }
    *LOADED.lock().unwrap() = true;
    Ok(())
}

// The names.

macro_rules! place {
    ($name:literal, $type:literal, $($before:literal $after:literal ($($arg:literal)*) $ret:tt $f:expr;)+) => {
        &[$(Native { name: concat!($before, $name, $after), signature: concat!("(", $($arg,)* ")", $ret), handler: |c| super::doodads::or_own(c, concat!($before, "Doodad", $after), $f) }),+]
    };
}

/// What a model is asked by any name.
macro_rules! models {
    ($name:literal, $type:literal, $w:ident) => {
        place! { $name, $type,
            "Get" "MaterialTexture" ("H" $type ";" "II") "S" material_texture::<$w>;
            "Set" "MaterialTexture" ("H" $type ";" "SII") "V" set_material_texture::<$w>;
            "Get" "Texture" ("H" $type ";" "I") "S" texture::<$w>;
            "Set" "Texture" ("H" $type ";" "SI") "V" set_texture::<$w>;
            "Set" "ReplaceableTexture" ("H" $type ";" "SI") "V" set_replaceable_texture::<$w>;
            "Set" "OrientationEx" ("H" $type ";" "RRRI") "V" set_orientation_ex::<$w>;
        }
    };
}

macro_rules! in_world {
    ($name:literal, $type:literal, $w:ident) => {
        place! { $name, $type,
            "Get" "ModelObjectX" ("H" $type ";" "S") "R" part_axis::<$w, 0>;
            "Get" "ModelObjectY" ("H" $type ";" "S") "R" part_axis::<$w, 1>;
            "Get" "ModelObjectZ" ("H" $type ";" "S") "R" part_axis::<$w, 2>;
            "Get" "ModelObjectPositionLoc" ("H" $type ";" "S") "Hlocation;" part_position::<$w>;
        }
    };
}

macro_rules! flagged {
    ($name:literal, $type:literal, $w:ident) => {
        place! { $name, $type,
            "Get" "Sprite" ("H" $type ";") "Hsprite;" own::<$w>;
            "Get" "SpriteFlag" ("H" $type ";") "Hspriteflag;" flags::<$w>;
            "Set" "SpriteFlag" ("H" $type ";" "Hspriteflag;B") "V" set_flag::<$w>;
            "Is" "SpriteFlag" ("H" $type ";" "Hspriteflag;") "B" is_flag::<$w>;
        }
    };
}

macro_rules! screened {
    ($name:literal, $type:literal, $w:ident) => {
        place! { $name, $type,
            "Get" "ScreenX" ("H" $type ";") "R" on_screen::<$w, 0>;
            "Get" "ScreenY" ("H" $type ";") "R" on_screen::<$w, 1>;
        }
    };
}

/// A sprite's own look, a frame's.
macro_rules! looks {
    ($name:literal, $type:literal, $w:ident) => {
        place! { $name, $type,
            "Get" "Scale" ("H" $type ";") "R" scale::<$w>;
            "Set" "Scale" ("H" $type ";" "R") "V" set_scale::<$w>;
            "Get" "TimeScale" ("H" $type ";") "R" speed::<$w>;
            "Set" "TimeScale" ("H" $type ";" "R") "V" set_speed::<$w>;
            "Get" "PlayerColour" ("H" $type ";") "Hplayercolor;" player_colour::<$w>;
            "Set" "PlayerColour" ("H" $type ";" "Hplayercolor;") "V" set_player_colour::<$w>;
            "Get" "Colour" ("H" $type ";") "I" tint::<$w>;
            "Set" "Colour" ("H" $type ";" "I") "V" set_tint::<$w>;
            "Set" "Alpha" ("H" $type ";" "I") "V" set_alpha::<$w>;
            "Set" "VertexColour" ("H" $type ";" "IIII") "V" set_vertex_tint::<$w>;
            "Get" "MatrixScaleX" ("H" $type ";") "R" size::<$w, 0>;
            "Get" "MatrixScaleY" ("H" $type ";") "R" size::<$w, 1>;
            "Get" "MatrixScaleZ" ("H" $type ";") "R" size::<$w, 2>;
            "Set" "MatrixScale" ("H" $type ";" "RRR") "V" set_size::<$w>;
            "Reset" "Matrix" ("H" $type ";") "V" reset_size::<$w>;
            "Get" "Yaw" ("H" $type ";") "R" angle::<$w, 0>;
            "Set" "Yaw" ("H" $type ";" "R") "V" set_angle::<$w, 0>;
            "Get" "Facing" ("H" $type ";") "R" angle::<$w, 0>;
            "Set" "Facing" ("H" $type ";" "R") "V" set_angle::<$w, 0>;
            "Get" "Pitch" ("H" $type ";") "R" angle::<$w, 1>;
            "Set" "Pitch" ("H" $type ";" "R") "V" set_angle::<$w, 1>;
            "Get" "Roll" ("H" $type ";") "R" angle::<$w, 2>;
            "Set" "Roll" ("H" $type ";" "R") "V" set_angle::<$w, 2>;
            "Set" "Orientation" ("H" $type ";" "RRR") "V" set_orientation::<$w>;
            "Get" "Model" ("H" $type ";") "S" model::<$w>;
            "Set" "Model" ("H" $type ";" "S") "V" set_model::<$w>;
            "Set" "ModelEx" ("H" $type ";" "SI") "V" set_model_ex::<$w>;
        }
    };
}

/// What it plays.
macro_rules! animated {
    ($name:literal, $type:literal, $w:ident) => {
        place! { $name, $type,
            "Get" "CurrentAnimationId" ("H" $type ";") "I" animation::<$w>;
            "Get" "CurrentAnimationName" ("H" $type ";") "S" animation_name::<$w>;
            "Set" "AnimationWithRarityByIndex" ("H" $type ";" "IHraritycontrol;") "V" set_animation_by_index::<$w>;
            "Set" "AnimationWithRarity" ("H" $type ";" "SHraritycontrol;") "V" set_animation_rarity::<$w>;
            "Set" "AnimationByIndex" ("H" $type ";" "I") "V" set_animation_by_index::<$w>;
            "Set" "Animation" ("H" $type ";" "S") "V" set_animation::<$w>;
            "Queue" "AnimationByIndex" ("H" $type ";" "I") "V" queue_animation_by_index::<$w>;
            "Queue" "Animation" ("H" $type ";" "S") "V" queue_animation::<$w>;
            "Get" "AnimationOffsetPercent" ("H" $type ";") "R" offset::<$w>;
            "Set" "AnimationOffsetPercent" ("H" $type ";" "R") "V" set_offset::<$w>;
            "Is" "AnimationFrozen" ("H" $type ";") "B" is_stopped::<$w>;
            "Set" "AnimationFrozen" ("H" $type ";" "B") "V" set_stopped::<$w>;
        }
    };
}

const ITS: &[Native] = &[
    Native { name: "ConvertSpriteFlag", signature: "(I)Hspriteflag;", handler: convert_flag },
    Native { name: "SaveSpriteHandle", signature: "(Hhashtable;IIHsprite;)B", handler: super::reforged_interface::save_frame },
    Native { name: "LoadSpriteHandle", signature: "(Hhashtable;II)Hsprite;", handler: super::reforged_interface::load_frame },
    Native { name: "HandleListGetSpriteCount", signature: "(Hhandlelist;)I", handler: list_count },
    Native { name: "HandleListGetSpriteByIndex", signature: "(Hhandlelist;I)Hsprite;", handler: list_at },
    Native { name: "HandleListGetFilterSprite", signature: "()Hsprite;", handler: list_now::<{ handlelists::BY_FILTER }> },
    Native { name: "HandleListGetEnumSprite", signature: "()Hsprite;", handler: list_now::<{ handlelists::BY_CODE }> },
    Native { name: "CreateSprite", signature: "(B)Hsprite;", handler: create },
    Native { name: "AttachSpriteToTarget", signature: "(Hsprite;Hsprite;S)Hsprite;", handler: attach_to },
    Native { name: "AddSpriteToTarget", signature: "(SHsprite;S)Hsprite;", handler: add_to },
    Native { name: "GetSpriteChildrenCount", signature: "(Hsprite;)I", handler: count },
    Native { name: "GetSpriteChildById", signature: "(Hsprite;I)Hsprite;", handler: child },
    Native { name: "GetSpriteFlag", signature: "(Hsprite;)Hspriteflag;", handler: flags::<SPRITE> },
    Native { name: "SetSpriteFlag", signature: "(Hsprite;Hspriteflag;B)V", handler: set_flag::<SPRITE> },
    Native { name: "IsSpriteFlag", signature: "(Hsprite;Hspriteflag;)B", handler: is_flag::<SPRITE> },
    Native { name: "DetachSprite", signature: "(Hsprite;)V", handler: detach },
    Native { name: "RemoveSprite", signature: "(Hsprite;)V", handler: remove },
    Native { name: "IsSpriteUber", signature: "(Hsprite;)B", handler: uber },
    Native { name: "GetSpriteX", signature: "(Hsprite;)R", handler: axis::<0> },
    Native { name: "GetSpriteY", signature: "(Hsprite;)R", handler: axis::<1> },
    Native { name: "GetSpriteZ", signature: "(Hsprite;)R", handler: axis::<2> },
    Native { name: "GetSpriteHeight", signature: "(Hsprite;)R", handler: axis::<2> },
    Native { name: "GetSpritePositionLoc", signature: "(Hsprite;)Hlocation;", handler: position },
    Native { name: "SetSpritePosition", signature: "(Hsprite;RR)V", handler: set_position },
    Native { name: "SetSpritePositionWithZ", signature: "(Hsprite;RRR)V", handler: set_position_with_z },
    Native { name: "SetSpritePositionLoc", signature: "(Hsprite;Hlocation;)V", handler: set_position_loc },
    Native { name: "SetSpriteX", signature: "(Hsprite;R)V", handler: set_axis::<0> },
    Native { name: "SetSpriteY", signature: "(Hsprite;R)V", handler: set_axis::<1> },
    Native { name: "SetSpriteZ", signature: "(Hsprite;R)V", handler: set_axis::<2> },
    Native { name: "SetSpriteHeight", signature: "(Hsprite;R)V", handler: set_axis::<2> },
    Native { name: "GetFrameSprite", signature: "(Hframehandle;)Hsprite;", handler: own::<FRAME> },
    Native { name: "GetFrameSpriteAlpha", signature: "(Hframehandle;)I", handler: alpha::<FRAME> },
];

pub const NATIVES: &[&[Native]] = &[
    ITS,
    models!("War3Image", "war3image", THING),
    models!("SpecialEffect", "effect", THING),
    models!("Trackable", "trackable", THING),
    models!("Widget", "widget", THING),
    models!("Destructable", "destructable", THING),
    models!("Item", "item", THING),
    models!("Unit", "unit", THING),
    models!("Projectile", "projectile", PROJECTILE),
    models!("Sprite", "sprite", SPRITE),
    models!("FrameSprite", "framehandle", FRAME),
    in_world!("War3Image", "war3image", THING),
    in_world!("SpecialEffect", "effect", THING),
    in_world!("Trackable", "trackable", THING),
    in_world!("Widget", "widget", THING),
    in_world!("Destructable", "destructable", THING),
    in_world!("Item", "item", THING),
    in_world!("Unit", "unit", THING),
    in_world!("Projectile", "projectile", PROJECTILE),
    in_world!("Sprite", "sprite", SPRITE),
    flagged!("War3Image", "war3image", THING),
    flagged!("SpecialEffect", "effect", THING),
    flagged!("Trackable", "trackable", THING),
    flagged!("Widget", "widget", THING),
    flagged!("Destructable", "destructable", THING),
    flagged!("Item", "item", THING),
    flagged!("Unit", "unit", THING),
    flagged!("Projectile", "projectile", PROJECTILE),
    screened!("War3Image", "war3image", THING),
    screened!("SpecialEffect", "effect", THING),
    screened!("Trackable", "trackable", THING),
    screened!("Widget", "widget", THING),
    screened!("Destructable", "destructable", THING),
    screened!("Item", "item", THING),
    screened!("Projectile", "projectile", PROJECTILE),
    screened!("Sprite", "sprite", SPRITE),
    looks!("Sprite", "sprite", SPRITE),
    animated!("Projectile", "projectile", PROJECTILE),
    animated!("Sprite", "sprite", SPRITE),
    looks!("FrameSprite", "framehandle", FRAME),
    animated!("FrameSprite", "framehandle", FRAME),
];

#[cfg(test)]
#[path = "sprites.test.rs"]
mod tests;
