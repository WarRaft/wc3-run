//! Reforged's natives of special effects, a hero's glow
//! (docs/reforged-api.md), on the game's own functions of an effect's sprite,
//! as its natives of units do. The game saves an effect's place, scale,
//! colour, speed and animation itself; what it has no place for (how it's
//! turned, its size by the axes, its tags of animations) is kept here, by
//! the effect's number that a save keeps, and goes in the save with ours.
//! An effect attached to something the game places at its point as large as
//! that something is, at its speed: its own scale and speed are put in there.
//! A null effect, or one gone, does nothing (0).

use super::reforged_abilities::{agent, id_of, method};
use super::reforged_units as units;
use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// Game.dll's: an effect by its handle, 0 for none (fastcall); an effect at
/// a point (`CEffectImagePos`; the others are attached), moved (thiscall:
/// the x, the y, where they are); its sprite, its timer, its place; gone at
/// once (a method).
const EFFECT_OF: u32 = 0x6F3C_0710;
const AT_POINT: u32 = 0x6F87_86CC;
const MOVE: u32 = 0x6F2A_8700;
const SPRITE: u32 = 0x28;
const TIMER: u32 = 0x2C;
const X: u32 = 0x94;
const Y: u32 = 0x98;
const Z: u32 = 0x9C;
const M_GONE: u32 = 0x5C;
const STOP_TIMER: u32 = 0x6F47_7D30;
/// A trackable (its methods): a sprite as an effect's, its x, y and facing
/// (radians) each a value with its own method to put it (where the real is, 1). On the
/// ground, whatever height's put.
const A_TRACKABLE: u32 = 0x6F94_C33C;
const TRACKABLE_VALUES: [u32; 3] = [0x2C, 0x34, 0x3C];
const SPRITE_PLACE: u32 = 0xC0;
const SPRITE_PUT: u32 = 0x6F4D_3180;
/// A widget's: its colour of a player (thiscall: the player, -1 for none;
/// the colour), the seconds between two animations (thiscall: a real).
const WIDGET_COLOR: u32 = 0x6F26_B890;
const BLEND: u32 = 0x6F2A_B790;
/// `GetPlayerColor`, `GetLocationX`, `GetLocationY`: the game's natives.
const N_PLAYER_COLOR: u32 = 0x6F3C_1240;
const N_LOCATION_X: u32 = 0x6F3C_0E10;
const N_LOCATION_Y: u32 = 0x6F3C_0E30;
const PLAYER_OF: u32 = 0x6F3B_D4D0;

/// A sprite's (`CSpriteUber`, told by its step): its model's instance, its
/// animation (-1 none, -2 not begun yet), its scale, colour (ARGB), speed;
/// its methods: the colours brought up to it, its axes (9 floats' place), its
/// scale, its speed (a real), its alpha.
const SPRITE_STEP: u32 = 0x6F4D_4340;
const M_STEP: u32 = 0xC;
const INSTANCE: u32 = 0x20;
const ANIMATION: u32 = 0x2C;
const SCALE: u32 = 0xE8;
const COLOR: u32 = 0x148;
const SPEED: u32 = 0x190;
const M_COLORS: u32 = 0x14;
const M_AXES: u32 = 0x18;
const M_SCALE: u32 = 0x24;
const M_SPEED: u32 = 0x28;
const M_ALPHA: u32 = 0x34;
const SET_COLOR: u32 = 0x6F4D_3220;
/// An animation by its words' numbers (fastcall: the sprite, the words; how
/// many, 2 after those there are); the one chosen begun; an instance's time
/// (fastcall: the instance, the animation; ms).
const ANIMATE: u32 = 0x6F4D_7E50;
const BEGIN: u32 = 0x6F4D_3F80;
const TIME: u32 = 0x6F50_D560;
const AFTER: u32 = 2;
/// `cinematic`'s number, Reforged's.
const CINEMATIC: u32 = 0x8000_0000;
const THEIR_CINEMATIC: u32 = 0x80_0000;

/// A model attached placed (EAX its place's number, EBX its instance;
/// whether it's scaled, two colours); the places' matrices: how many there's
/// room for, where they are; an instance's speed, with what's attached
/// (fastcall: the instance, 1; a real).
const PLACE_ATTACHED: u32 = 0x6F50_CD40;
const PLACES: u32 = 0x6FAC_BC84;
const MATRIX: u32 = 0x30;
const INSTANCE_SPEED: u32 = 0x6F50_D480;

type Id = (u32, u32);

/// What's kept of an effect; of a unit, an item, a destructable turned by
/// UjAPI's natives too (`war3images`).
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Look {
    /// Yaw, pitch, roll, in radians.
    pub(super) turn: [f32; 3],
    /// Its size by its own axes.
    pub(super) size: [f32; 3],
    pub(super) tags: Vec<u32>,
    /// Turned as UjAPI does: by the yaw, then by the pitch and the roll about
    /// the world's own axes, whichever way it looks.
    pub(super) uj: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look { turn: [0.0; 3], size: [1.0; 3], tags: Vec::new(), uj: false }
    }
}

impl Look {
    /// Its axes in the world, one after another: turned about its own x by
    /// the roll, then about y by the pitch, z by the yaw.
    pub(super) fn axes(&self) -> [f32; 9] {
        if self.uj {
            let (sy, cy) = libm::sincosf(self.turn[0]);
            return self.over([cy, sy, 0.0, -sy, cy, 0.0, 0.0, 0.0, 1.0]);
        }
        axes(self.turn, self.size)
    }

    /// Axes one has already, tilted by the pitch and the roll about the
    /// world's axes, sized by its own.
    pub(super) fn over(&self, own: [f32; 9]) -> [f32; 9] {
        let ((sp, cp), (sr, cr)) = (libm::sincosf(self.turn[1]), libm::sincosf(self.turn[2]));
        let mut out = [0.0; 9];
        for (i, a) in own.chunks_exact(3).enumerate() {
            let (x, z) = (a[0] * cp - a[2] * sp, a[0] * sp + a[2] * cp);
            let (y, z) = (a[1] * cr - z * sr, a[1] * sr + z * cr);
            [x, y, z].iter().zip(0..).for_each(|(v, k)| out[i * 3 + k] = v * self.size[i]);
        }
        out
    }
}

/// The axes of something turned (yaw, pitch, roll in radians), of this size.
pub(super) fn axes(turn: [f32; 3], [x, y, z]: [f32; 3]) -> [f32; 9] {
    let [(sy, cy), (sp, cp), (sr, cr)] = turn.map(f32::sin_cos);
    [
        x * cp * cy, x * cp * sy, -x * sp,
        y * (sr * sp * cy - cr * sy), y * (sr * sp * sy + cr * cy), y * sr * cp,
        z * (cr * sp * cy + sr * sy), z * (cr * sp * sy - sr * cy), z * cr * cp,
    ]
}

#[derive(Default)]
struct Kept {
    looks: BTreeMap<Id, Look>,
    /// Those attached whose scale or speed was set, by their model's
    /// instance.
    attached: HashMap<u32, Id>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
static HOOKS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());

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

/// The effect of a native's first argument, not one gone.
fn effect(c: &mut Call) -> Option<u32> {
    let handle = c.arg(0);
    let e = hook::call_fast(c.cpu, EFFECT_OF, handle, 0, &[]);
    if e == 0 { None } else { agent(c.cpu, id_of(e)) }
}

pub(super) fn sprite_of(effect: u32) -> Option<u32> {
    Some(rd(effect + SPRITE)).filter(|&s| s != 0 && rd(rd(s) + M_STEP) == SPRITE_STEP)
}

fn sprite(c: &mut Call) -> Option<(u32, u32)> {
    let e = effect(c)?;
    sprite_of(e).map(|s| (e, s))
}

/// Not a unit, an item, a destructable (told by their methods).
pub(super) fn is_effect(o: u32) -> bool {
    ![0x6F93_1934, 0x6F93_20B4, 0x6F92_EAF4].contains(&rd(o))
}

fn at_point(effect: u32) -> bool {
    rd(effect) == AT_POINT
}

pub(super) fn is_trackable(o: u32) -> bool {
    rd(o) == A_TRACKABLE
}

/// Not on something: in the world by itself.
fn by_itself(o: u32) -> bool {
    at_point(o) || is_trackable(o)
}

/// A trackable's facing, in radians.
pub(super) fn facing_of(trackable: u32) -> f32 {
    real(trackable + TRACKABLE_VALUES[2] + 4)
}

fn put_value(cpu: &mut dyn Cpu, trackable: u32, which: usize, v: f32) {
    let value = trackable + TRACKABLE_VALUES[which];
    let at = heap::alloc(4);
    wr(at, v.to_bits());
    hook::call_fast(cpu, rd(rd(value)), value, 0, &[at, 1]);
    heap::free(at);
}

pub(super) fn face_trackable(cpu: &mut dyn Cpu, trackable: u32, radians: f32) {
    put_value(cpu, trackable, 2, radians);
}

/// A native's real, None for one that's no number.
fn number(c: &mut Call, n: u32) -> Option<f32> {
    let at = c.arg(n);
    Some(real(at)).filter(|v| v.is_finite())
}

/// What's kept of an effect changed; those of effects gone let go first,
/// now and then.
pub(super) fn change(cpu: &mut dyn Cpu, id: Id, f: impl FnOnce(&mut Look)) -> Look {
    let many = kept(|k| if !k.looks.contains_key(&id) && k.looks.len() % 256 == 255 { k.looks.keys().copied().collect() } else { Vec::new() });
    sweep(cpu, many);
    kept(|k| {
        let look = k.looks.entry(id).or_default();
        f(look);
        let now = look.clone();
        if now == Look::default() {
            k.looks.remove(&id);
        }
        now
    })
}

fn sweep(cpu: &mut dyn Cpu, ids: Vec<Id>) {
    for id in ids {
        if agent(cpu, id).is_none() {
            kept(|k| k.looks.remove(&id));
        }
    }
}

/// How one of ours is turned, if it is.
pub(super) fn look_of(o: u32) -> Option<Look> {
    let id = id_of(o);
    kept(|k| k.looks.get(&id).cloned())
}

pub(super) fn all_looks() -> Vec<Id> {
    kept(|k| k.looks.keys().copied().collect())
}

// Its place.

/// Where one at a point is; none for one that's attached.
pub(super) fn place_of(e: u32) -> Option<[f32; 3]> {
    if is_trackable(e) {
        let [x, y, _] = TRACKABLE_VALUES.map(|v| real(e + v + 4));
        return Some([x, y, sprite_of(e).map_or(0.0, |s| real(s + SPRITE_PLACE + 8))]);
    }
    at_point(e).then(|| [X, Y, Z].map(|p| real(e + p)))
}

/// Moved there, its height as it was for none.
pub(super) fn move_to_point(cpu: &mut dyn Cpu, e: u32, [x, y]: [f32; 2], z: Option<f32>) {
    if at_point(e) {
        return move_to(cpu, e, [x, y, z.unwrap_or(real(e + Z))]);
    }
    if let Some(s) = sprite_of(e).filter(|_| is_trackable(e)) {
        put_value(cpu, e, 0, x);
        put_value(cpu, e, 1, y);
        let z = z.unwrap_or(real(s + SPRITE_PLACE + 8));
        hook::call_fast(cpu, SPRITE_PUT, s, 0, &[x, y, z].map(f32::to_bits));
    }
}

fn move_to(cpu: &mut dyn Cpu, e: u32, [x, y, z]: [f32; 3]) {
    let at = heap::alloc(8);
    wr(at, x.to_bits());
    wr(at + 4, y.to_bits());
    wr(e + Z, z.to_bits());
    hook::call_fast(cpu, MOVE, e, 0, &[at, at + 4]);
    heap::free(at);
}

fn place(c: &mut Call, axis: usize) -> u64 {
    effect(c).filter(|&e| at_point(e)).map_or(0, |e| rd(e + [X, Y, Z][axis])) as u64
}

fn set_place(c: &mut Call, axis: usize) -> u64 {
    if let (Some(e), Some(v)) = (effect(c).filter(|&e| at_point(e)), number(c, 1)) {
        let mut at = [X, Y, Z].map(|p| real(e + p));
        at[axis] = v;
        move_to(c.cpu, e, at);
    }
    0
}

fn x(c: &mut Call) -> u64 {
    place(c, 0)
}

fn y(c: &mut Call) -> u64 {
    place(c, 1)
}

fn z(c: &mut Call) -> u64 {
    place(c, 2)
}

fn set_x(c: &mut Call) -> u64 {
    set_place(c, 0)
}

fn set_y(c: &mut Call) -> u64 {
    set_place(c, 1)
}

fn set_z(c: &mut Call) -> u64 {
    set_place(c, 2)
}

fn set_position(c: &mut Call) -> u64 {
    if let (Some(e), Some(x), Some(y), Some(z)) = (effect(c).filter(|&e| at_point(e)), number(c, 1), number(c, 2), number(c, 3)) {
        move_to(c.cpu, e, [x, y, z]);
    }
    0
}

/// Its height stays.
fn set_position_loc(c: &mut Call) -> u64 {
    let loc = c.arg(1);
    if let Some(e) = effect(c).filter(|&e| at_point(e) && loc != 0) {
        let [x, y] = [N_LOCATION_X, N_LOCATION_Y].map(|n| f32::from_bits(c.cpu.call(n, &[loc])));
        move_to(c.cpu, e, [x, y, real(e + Z)]);
    }
    0
}

// How it's turned, its size.

/// Its axes given to its sprite; one attached has its size alone, put in as
/// it's placed.
pub(super) fn dress(cpu: &mut dyn Cpu, e: u32, s: u32, look: &Look) {
    if !by_itself(e) {
        return attach(cpu, e, s);
    }
    let at = heap::alloc(36);
    look.axes().iter().zip(0..).for_each(|(v, i)| wr(at + i * 4, v.to_bits()));
    method(cpu, s, M_AXES, &[at]);
    heap::free(at);
}

fn set_look(c: &mut Call, turns: bool, f: impl FnOnce(&mut Look)) -> u64 {
    if let Some((e, s)) = sprite(c).filter(|(e, _)| !turns || at_point(*e)) {
        let look = change(c.cpu, id_of(e), f);
        dress(c.cpu, e, s, &look);
    }
    0
}

fn set_turn(c: &mut Call, axis: usize) -> u64 {
    let Some(v) = number(c, 1) else { return 0 };
    set_look(c, true, |l| (l.turn[axis], l.uj) = (v, false))
}

fn set_yaw(c: &mut Call) -> u64 {
    set_turn(c, 0)
}

fn set_pitch(c: &mut Call) -> u64 {
    set_turn(c, 1)
}

fn set_roll(c: &mut Call) -> u64 {
    set_turn(c, 2)
}

fn set_orientation(c: &mut Call) -> u64 {
    let (Some(yaw), Some(pitch), Some(roll)) = (number(c, 1), number(c, 2), number(c, 3)) else { return 0 };
    set_look(c, true, |l| (l.turn, l.uj) = ([yaw, pitch, roll], false))
}

fn set_matrix(c: &mut Call) -> u64 {
    let (Some(x), Some(y), Some(z)) = (number(c, 1), number(c, 2), number(c, 3)) else { return 0 };
    set_look(c, false, |l| l.size = [x, y, z])
}

/// Its turn stays (Reforged's goes too: a bug by its post).
fn reset_matrix(c: &mut Call) -> u64 {
    set_look(c, false, |l| l.size = [1.0; 3])
}

fn scale(c: &mut Call) -> u64 {
    sprite(c).map_or(0, |(_, s)| rd(s + SCALE)) as u64
}

fn set_scale(c: &mut Call) -> u64 {
    set_number(c, M_SCALE)
}

/// A real of the sprite's by its method.
fn set_number(c: &mut Call, m: u32) -> u64 {
    if let (Some((e, s)), Some(v)) = (sprite(c), number(c, 1)) {
        method(c.cpu, s, m, &[v.to_bits()]);
        attach(c.cpu, e, s);
    }
    0
}

// One attached.

/// Its scale and speed put in from now, for one that's attached: the game
/// steps it with what it's on, and gives it a speed only where that passes
/// its own on (the hook puts both together).
pub(super) fn attach(cpu: &mut dyn Cpu, e: u32, s: u32) {
    let instance = rd(s + INSTANCE);
    if !by_itself(e) && instance != 0 {
        kept(|k| k.attached.insert(instance, id_of(e)));
        switch(true);
        hook::call_fast(cpu, INSTANCE_SPEED, instance, 1, &[1.0f32.to_bits()]);
    }
}

/// The sprite of one attached of ours whose instance this is.
fn attached(cpu: &mut dyn Cpu, instance: u32) -> Option<(Id, u32)> {
    let id = kept(|k| k.attached.get(&instance).copied())?;
    let s = agent(cpu, id).and_then(sprite_of).filter(|&s| rd(s + INSTANCE) == instance);
    if s.is_none() {
        kept(|k| k.attached.remove(&instance));
    }
    s.map(|s| (id, s))
}

/// (EAX, its place's number, is the first argument: `switchable_eax`.)
fn on_place_attached(c: &mut Call, original: u32) -> u32 {
    let (at, mut args) = (c.arg(0), [c.arg(1), c.arg(2), c.arg(3)]);
    let regs = hook::Regs32 { ecx: 0, edx: c.edx, ebx: c.ebx, esi: c.esi, edi: c.edi };
    let size = attached(c.cpu, c.ebx).map(|(id, s)| {
        let whole = real(s + SCALE);
        kept(|k| k.looks.get(&id).map_or([1.0; 3], |l| l.size)).map(|v| v * whole)
    });
    let Some(size) = size.filter(|v| *v != [1.0; 3] && rd(PLACES) != 0) else { return hook::call_regs_eax(c.cpu, original, at, regs, &args) };
    // The place's axes longer for the call.
    let matrix = rd(PLACES + 4) + at * MATRIX;
    let was: Vec<u32> = (0..9).map(|i| rd(matrix + i * 4)).collect();
    for (i, v) in (0u32..).zip(&was) {
        wr(matrix + i * 4, (f32::from_bits(*v) * size[i as usize / 3]).to_bits());
    }
    args[0] |= 4;
    let r = hook::call_regs_eax(c.cpu, original, at, regs, &args);
    // (The list may have grown elsewhere, a copy.)
    let matrix = rd(PLACES + 4) + at * MATRIX;
    was.iter().zip(0..).for_each(|(&v, i)| wr(matrix + i * 4, v));
    r
}

fn on_instance_speed(c: &mut Call, original: u32) -> u32 {
    let (instance, edx, mut speed) = (c.ecx, c.edx, c.arg(0));
    if let Some((_, s)) = attached(c.cpu, instance) {
        speed = (f32::from_bits(speed) * real(s + SPEED)).to_bits();
    }
    hook::call_fast(c.cpu, original, instance, edx, &[speed])
}

// Its colours.

/// 0 to 255, else nothing's done.
fn byte(c: &mut Call, n: u32) -> Option<u32> {
    let v = c.arg(n);
    (v <= 255).then_some(v)
}

fn set_color(c: &mut Call) -> u64 {
    if let (Some((_, s)), Some(r), Some(g), Some(b)) = (sprite(c), byte(c, 1), byte(c, 2), byte(c, 3)) {
        let to = rd(s + COLOR) & 0xFF00_0000 | r << 16 | g << 8 | b;
        hook::call_fast(c.cpu, SET_COLOR, s, 1, &[to]);
    }
    0
}

fn set_alpha(c: &mut Call) -> u64 {
    if let (Some((_, s)), Some(a)) = (sprite(c), byte(c, 1)) {
        method(c.cpu, s, M_ALPHA, &[a]);
        method(c.cpu, s, M_COLORS, &[]);
    }
    0
}

/// ARGB.
pub(super) fn paint(cpu: &mut dyn Cpu, s: u32, argb: u32) {
    hook::call_fast(cpu, SET_COLOR, s, 1, &[rd(s + COLOR) & 0xFF00_0000 | argb & 0xFF_FFFF]);
    method(cpu, s, M_ALPHA, &[argb >> 24]);
    method(cpu, s, M_COLORS, &[]);
}

fn set_player_color(c: &mut Call) -> u64 {
    let player = c.arg(1);
    if let Some((e, _)) = sprite(c)
        && hook::call_fast(c.cpu, PLAYER_OF, player, 0, &[]) != 0
    {
        let color = c.cpu.call(N_PLAYER_COLOR, &[player]);
        hook::call_fast(c.cpu, WIDGET_COLOR, e, 0, &[u32::MAX, color]);
    }
    0
}

// Its animations.

fn set_speed(c: &mut Call) -> u64 {
    set_number(c, M_SPEED)
}

fn set_blend(c: &mut Call) -> u64 {
    if let (Some((e, _)), Some(v)) = (sprite(c), number(c, 1)) {
        hook::call_fast(c.cpu, BLEND, e, 0, &[v.to_bits()]);
    }
    0
}

fn set_time(c: &mut Call) -> u64 {
    if let (Some((_, s)), Some(v)) = (sprite(c), number(c, 1)) {
        if rd(s + ANIMATION) as u16 == 0xFFFE {
            hook::call_fast(c.cpu, BEGIN, s, 0, &[]);
        }
        let (instance, animation) = (rd(s + INSTANCE), rd(s + ANIMATION) as i16);
        if instance != 0 && animation >= 0 {
            hook::call_fast(c.cpu, TIME, instance, animation as u32, &[(v.max(0.0) * 1000.0).round() as i32 as u32]);
        }
    }
    0
}

pub(super) fn animate(cpu: &mut dyn Cpu, s: u32, words: &[u32], how: u32) {
    if words.is_empty() {
        return;
    }
    let at = heap::alloc(words.len() as u32 * 4);
    words.iter().zip(0..).for_each(|(&w, i)| wr(at + i * 4, w));
    begin(cpu, &[s, at, words.len() as u32, how]);
    heap::free(at);
}

/// `ANIMATE` (a sprite, words, how many, how), how long it lasts taken off the
/// FPU.
pub(super) fn begin(cpu: &mut dyn Cpu, args: &[u32; 4]) {
    static STUB: AtomicU32 = AtomicU32::new(0);
    let mut stub = STUB.load(Ordering::Relaxed);
    if stub == 0 {
        // (sprite, words, many, how): push how, many; edx words; ecx sprite;
        // call; fstp st0. ESP is put back from EBP.
        let Ok(page) = mem::map(0, 0x1000, true) else { return };
        let mut code = vec![0x55, 0x89, 0xE5, 0xFF, 0x75, 0x14, 0xFF, 0x75, 0x10, 0x8B, 0x55, 0x0C, 0x8B, 0x4D, 0x08, 0xE8];
        code.extend(ANIMATE.wrapping_sub(page + code.len() as u32 + 4).to_le_bytes());
        code.extend([0xDD, 0xD8, 0x89, 0xEC, 0x5D, 0xC3]);
        unsafe { mem::write(page, &code) };
        STUB.store(page, Ordering::Relaxed);
        stub = page;
    }
    cpu.call(stub, args);
}

/// An animation's kind with the effect's tags.
fn play(c: &mut Call) -> u64 {
    if let Some((e, s)) = sprite(c) {
        let kind = match c.arg(1) {
            THEIR_CINEMATIC => CINEMATIC,
            k => k,
        };
        let mut words = vec![kind];
        kept(|k| k.looks.get(&id_of(e)).map(|l| words.extend(&l.tags)));
        animate(c.cpu, s, &words, 0);
    }
    0
}

fn play_at_speed(c: &mut Call) -> u64 {
    play(c);
    if let (Some((e, s)), Some(v)) = (sprite(c), number(c, 2)) {
        method(c.cpu, s, M_SPEED, &[v.to_bits()]);
        attach(c.cpu, e, s);
    }
    0
}

/// By a text's words, as `SetUnitAnimation`'s.
fn by_name(c: &mut Call, how: u32) -> u64 {
    let Some((_, s)) = sprite(c) else { return 0 };
    let text = c.arg(1);
    let text = super::frames::text(c.cpu, text);
    let words = units::words(c.cpu, &text);
    animate(c.cpu, s, &words, how);
    0
}

fn set_animation(c: &mut Call) -> u64 {
    by_name(c, 0)
}

fn queue_animation(c: &mut Call) -> u64 {
    by_name(c, AFTER)
}

fn tag(c: &mut Call, f: impl FnOnce(&mut Vec<u32>, u32)) -> u64 {
    let t = c.arg(1);
    if let Some(e) = effect(c) {
        change(c.cpu, id_of(e), |l| f(&mut l.tags, t));
    }
    0
}

fn add_tag(c: &mut Call) -> u64 {
    // (As many as an animation's words are weighed by.)
    tag(c, |tags, t| {
        if !tags.contains(&t) && tags.len() < 16 {
            tags.push(t);
        }
    })
}

fn remove_tag(c: &mut Call) -> u64 {
    tag(c, |tags, t| tags.retain(|&x| x != t))
}

fn clear_tags(c: &mut Call) -> u64 {
    if let Some(e) = effect(c) {
        change(c.cpu, id_of(e), |l| l.tags.clear());
    }
    0
}

/// Gone now, as one with no animation of death.
fn remove(c: &mut Call) -> u64 {
    if let Some(e) = effect(c) {
        let id = id_of(e);
        hook::call_fast(c.cpu, STOP_TIMER, e + TIMER, 0, &[]);
        method(c.cpu, e, M_GONE, &[]);
        kept(|k| k.looks.remove(&id));
    }
    0
}

// A hero's glow: its texture, as BlzShowUnitTeamGlow's, by itself.

fn glow(c: &mut Call, allow: bool) -> u64 {
    if let Some(u) = units::unit(c) {
        units::allow_glow(c.cpu, u, allow);
    }
    0
}

fn allow_glow(c: &mut Call) -> u64 {
    glow(c, true)
}

fn disallow_glow(c: &mut Call) -> u64 {
    glow(c, false)
}

fn glow_allowed(c: &mut Call) -> u64 {
    units::unit(c).is_some_and(|u| units::glow_allowed(u)) as u64
}

// The hooks, the save.

type Around = fn(&mut Call, u32) -> u32;

const AROUND: &[(u32, u16, Around)] = &[(PLACE_ATTACHED, 12, on_place_attached), (INSTANCE_SPEED, 4, on_instance_speed)];

pub fn install(cpu: &mut dyn Cpu) {
    for &(at, pop, f) in AROUND {
        let original = std::sync::Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        let put = if at == PLACE_ATTACHED { hook::switchable_eax } else { hook::switchable };
        match put(cpu, at, pop, handler, false) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                HOOKS.lock().unwrap().push(sw);
            }
            Err(e) => log::error!("effects: the hook at {at:#x}: {e}"),
        }
    }
}

fn switch(on: bool) {
    HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    if KEPT.lock().unwrap().take().is_some() {
        switch(false);
    }
}

pub fn save(w: &mut Vec<u8>) {
    kept(|k| {
        saved::u32(w, k.looks.len() as u32);
        for (id, l) in &k.looks {
            saved::u32(w, id.0);
            saved::u32(w, id.1);
            l.turn.iter().chain(&l.size).for_each(|v| saved::u32(w, v.to_bits()));
            saved::u32(w, l.uj as u32);
            saved::u32(w, l.tags.len() as u32);
            l.tags.iter().for_each(|&t| saved::u32(w, t));
        }
        saved::u32(w, k.attached.len() as u32);
        for id in k.attached.values() {
            saved::u32(w, id.0);
            saved::u32(w, id.1);
        }
    });
    units::save_glow(w);
}

pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let mut looks = BTreeMap::new();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let mut l = Look::default();
        for v in l.turn.iter_mut().chain(&mut l.size) {
            *v = f32::from_bits(r.u32()?);
        }
        l.uj = r.u32()? != 0;
        for _ in 0..r.u32()? {
            l.tags.push(r.u32()?);
        }
        looks.insert(id, l);
    }
    let mut attached = Vec::new();
    for _ in 0..r.u32()? {
        attached.push((r.u32()?, r.u32()?));
    }
    units::load_glow(cpu, r)?;
    if looks.is_empty() && attached.is_empty() {
        return Ok(());
    }
    kept(|k| k.looks = looks.clone());
    for (id, l) in &looks {
        match agent(cpu, *id) {
            Some(e) => {
                if let Some(s) = sprite_of(e).filter(|_| is_effect(e)) {
                    dress(cpu, e, s, l);
                }
            }
            None => kept(|k| drop(k.looks.remove(id))),
        }
    }
    for id in attached {
        if let Some((e, s)) = agent(cpu, id).and_then(|e| sprite_of(e).map(|s| (e, s))) {
            attach(cpu, e, s);
        }
    }
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "AllowHeroGlowOnUnit", signature: "(Hunit;)V", handler: allow_glow },
    Native { name: "DisallowHeroGlowOnUnit", signature: "(Hunit;)V", handler: disallow_glow },
    Native { name: "HeroGlowIsAllowedOnUnit", signature: "(Hunit;)B", handler: glow_allowed },
    Native { name: "BlzGetLocalSpecialEffectX", signature: "(Heffect;)R", handler: x },
    Native { name: "BlzGetLocalSpecialEffectY", signature: "(Heffect;)R", handler: y },
    Native { name: "BlzGetLocalSpecialEffectZ", signature: "(Heffect;)R", handler: z },
    Native { name: "BlzSetSpecialEffectX", signature: "(Heffect;R)V", handler: set_x },
    Native { name: "BlzSetSpecialEffectY", signature: "(Heffect;R)V", handler: set_y },
    Native { name: "BlzSetSpecialEffectZ", signature: "(Heffect;R)V", handler: set_z },
    Native { name: "BlzSetSpecialEffectHeight", signature: "(Heffect;R)V", handler: set_z },
    Native { name: "BlzSetSpecialEffectPosition", signature: "(Heffect;RRR)V", handler: set_position },
    Native { name: "BlzSetSpecialEffectPositionLoc", signature: "(Heffect;Hlocation;)V", handler: set_position_loc },
    Native { name: "BlzSetSpecialEffectYaw", signature: "(Heffect;R)V", handler: set_yaw },
    Native { name: "BlzSetSpecialEffectPitch", signature: "(Heffect;R)V", handler: set_pitch },
    Native { name: "BlzSetSpecialEffectRoll", signature: "(Heffect;R)V", handler: set_roll },
    Native { name: "BlzSetSpecialEffectOrientation", signature: "(Heffect;RRR)V", handler: set_orientation },
    Native { name: "BlzGetSpecialEffectScale", signature: "(Heffect;)R", handler: scale },
    Native { name: "BlzSetSpecialEffectScale", signature: "(Heffect;R)V", handler: set_scale },
    Native { name: "BlzSetSpecialEffectMatrixScale", signature: "(Heffect;RRR)V", handler: set_matrix },
    Native { name: "BlzResetSpecialEffectMatrix", signature: "(Heffect;)V", handler: reset_matrix },
    Native { name: "BlzSetSpecialEffectColor", signature: "(Heffect;III)V", handler: set_color },
    Native { name: "BlzSetSpecialEffectAlpha", signature: "(Heffect;I)V", handler: set_alpha },
    Native { name: "BlzSetSpecialEffectColorByPlayer", signature: "(Heffect;Hplayer;)V", handler: set_player_color },
    Native { name: "BlzSetSpecialEffectTime", signature: "(Heffect;R)V", handler: set_time },
    Native { name: "BlzSetSpecialEffectTimeScale", signature: "(Heffect;R)V", handler: set_speed },
    Native { name: "BlzSetSpecialEffectAnimationBlendTime", signature: "(Heffect;R)V", handler: set_blend },
    Native { name: "BlzPlaySpecialEffect", signature: "(Heffect;Hanimtype;)V", handler: play },
    Native { name: "BlzPlaySpecialEffectWithTimeScale", signature: "(Heffect;Hanimtype;R)V", handler: play_at_speed },
    Native { name: "BlzSetSpecialEffectAnimation", signature: "(Heffect;S)V", handler: set_animation },
    Native { name: "BlzQueueSpecialEffectAnimation", signature: "(Heffect;S)V", handler: queue_animation },
    Native { name: "BlzSpecialEffectAddSubAnimation", signature: "(Heffect;Hsubanimtype;)V", handler: add_tag },
    Native { name: "BlzSpecialEffectRemoveSubAnimation", signature: "(Heffect;Hsubanimtype;)V", handler: remove_tag },
    Native { name: "BlzSpecialEffectClearSubAnimations", signature: "(Heffect;)V", handler: clear_tags },
    Native { name: "BlzRemoveEffect", signature: "(Heffect;)V", handler: remove },
];
