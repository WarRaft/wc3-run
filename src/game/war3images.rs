//! UjAPI's natives of what has a place in the world: its `war3image` (a unit,
//! an item, a destructable, an effect, a trackable), and the same ones by the
//! names of each (`SetSpecialEffectPitch`, `GetItemZ`); docs/ujapi.md says where ours
//! differ. One way of doing each for all: `place!` gives the names out.
//!
//! What the game has no place for is kept here by the agent's number and goes
//! in the save: how high something is put, a model of its own, how it's
//! turned (with an effect's, `reforged_effects`). A unit's place and turn are
//! made anew each frame, so the height goes in where the game asks for it
//! (`HEIGHTS`: whatever's put at a unit, its bar and circle too, goes along),
//! the turn after the ground's (`STAND`); both off till one's set.
//!
//! Angles are degrees. What a getter gives is what's been set, never what's
//! on the screen: the same on every machine.

use super::reforged_abilities::{agent, id_of, method};
use super::reforged_camera::text;
use super::reforged_effects::{self as effects, Look, is_effect};
use super::reforged_unit_fields::in_fpu;
use super::reforged_units as units;
use super::sprites;
use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

const WIDGET_OF: u32 = 0x6F3B_E5B0;
const EFFECT_OF: u32 = 0x6F3C_0710;
/// What each is, by its methods.
const A_UNIT: u32 = 0x6F93_1934;
const AN_ITEM: u32 = 0x6F93_20B4;
const A_DESTRUCTABLE: u32 = 0x6F92_EAF4;

/// Of all of them: flags (1 hidden), the player's colour (a byte; the top
/// bit: its animation's stopped), its sprite; methods: hidden, shown, its
/// model (a file, 1), its animation stopped (whether, 1); of widgets: where
/// it is, how high (fastcall: x and y, -1, 0, anew; a real in the FPU), how high it flies by itself (so too), a
/// unit's axes (where to, its place).
const FLAGS: u32 = 0x20;
const COLOR: u32 = 0x24;
const SPRITE: u32 = 0x28;
const M_SHOW: u32 = 0x80;
const M_HIDE: u32 = 0x84;
const M_MODEL: u32 = 0x88;
const M_STOP: u32 = 0x94;
const M_WHERE: u32 = 0xB8;
const M_HEIGHT: u32 = 0xE4;
const M_FLIES: u32 = 0xE8;
const M_STAND: u32 = 0x1B8;
/// A unit's speed of animations, its colour (ARGB).
const UNIT_SPEED: u32 = 0x300;
const UNIT_TINT: u32 = 0x2D4;

/// How high a unit is, an item or a destructable (`M_HEIGHT`); a unit's
/// axes (`M_STAND`).
const HEIGHTS: [u32; 2] = [0x6F28_1F50, 0x6F2A_B680];
const STAND: u32 = 0x6F28_2160;
/// A sprite's player's colour (fastcall: the sprite, -1; the colour).
const SPRITE_COLOR: u32 = 0x6F31_4C80;
/// A trackable's model put where it is: on the ground, turned by its facing
/// alone (thiscall; once loaded too).
const TRACKABLE_PUT: u32 = 0x6F3D_C740;

/// What moves a unit (0: it doesn't move); a sprite's place, its turn, given
/// each frame by a function (fastcall: the sprite, which; the function,
/// whose, 0), a unit's.
const MOVER: u32 = 0x1EC;
const PLACED_BY: u32 = 0x6F4E_86C0;
const PLACED: u32 = 1;
const TURNED_BY: u32 = 0x6F4E_86E0;
const TURNED: u32 = 4;
const UNIT_PLACE_NOW: u32 = 0x6F28_1F20;
const UNIT_TURN_NOW: u32 = 0x6F26_DD90;

/// Where a place is (thiscall: where to), put (thiscall: x, y, z); a sprite's (thiscall: x, y, z), drawn or
/// not (fastcall: 1; whether), an animation by its number (fastcall: which;
/// how); an animation not begun yet begun.
const PLACE: u32 = 0x6F47_43A0;
const PUT: u32 = 0x6F47_43C0;
const SPRITE_PUT: u32 = 0x6F4D_3180;
const SPRITE_DRAWN: u32 = 0x6F4D_3200;
const ANIMATE: u32 = 0x6F4D_7C00;
const BEGIN: u32 = 0x6F4D_3F80;
const TIME: u32 = 0x6F50_D560;
const WIDGET_COLOR: u32 = 0x6F26_B890;
/// A sprite's: its model's instance, its animation, the model's file (a
/// text at +0x1C), a unit's or an effect's colour; methods: the axes (9
/// reals), the scale, the speed put; the axes read (where to), the scale and
/// the speed (in the FPU).
const INSTANCE: u32 = 0x20;
const ANIMATION: u32 = 0x2C;
const FILE: u32 = 0x60;
const FILE_NAME: u32 = 0x1C;
const TINT: u32 = 0x148;
const M_AXES: u32 = 0x18;
const M_SCALE: u32 = 0x24;
const M_SPEED: u32 = 0x28;
const M_AXES_NOW: u32 = 0x38;
const M_SCALE_NOW: u32 = 0x44;
const M_SPEED_NOW: u32 = 0x48;
/// Its step, by which one kind is told from the other.
const M_STEP: u32 = 0xC;
const STEPS: [u32; 2] = [0x6F4D_4340, 0x6F4D_4100];
/// Its colour, its alpha (fastcall: ARGB on the stack; the alpha, 0).
const SPRITE_TINT: u32 = 0x6F4D_3220;
const SPRITE_ALPHA: u32 = 0x6F4D_3250;
/// An instance's animations: their times (16 bytes each, now first), the
/// model's (how many at +0x1C, the list at +0x18: from, to, the name).
const ANIMATED: u32 = 0x98;
const TIMES: u32 = 0x8;
const MODEL: u32 = 0x44;
const ANIMATIONS: u32 = 0x18;
const HOW_MANY: u32 = 0x1C;
const ANIMATION_SIZE: u32 = 0x8C;
const ANIMATION_NAME: u32 = 0x3C;

/// The game's natives.
const N_UNIT_X: u32 = 0x6F3C_5970;
const N_UNIT_Y: u32 = 0x6F3C_59E0;
const N_ITEM_PLACE: u32 = 0x6F3C_4C80;
const N_UNIT_FACING: u32 = 0x6F3C_5790;
const N_SET_UNIT_FACING: u32 = 0x6F3C_5AF0;
const N_UNIT_SPEED: u32 = 0x6F3C_6300;
const N_UNIT_TINT: u32 = 0x6F3C_6340;
const N_SHOW_UNIT: u32 = 0x6F3C_E730;
const N_SHOW_ITEM: u32 = 0x6F3C_4F20;
const N_SHOW_DESTRUCTABLE: u32 = 0x6F3C_4A60;
const N_ANIMATE_UNIT: u32 = 0x6F3C_61A0;
const N_QUEUE_UNIT: u32 = 0x6F3C_6180;
const N_ANIMATE_UNIT_RARITY: u32 = 0x6F3C_61C0;
const N_SAFE_UNIT: u32 = 0x6F3C_72F0;
const N_SAFE_ITEM: u32 = 0x6F3C_4EE0;
const N_IS_SAFE_ITEM: u32 = 0x6F3C_4F00;
const N_SAFE_DESTRUCTABLE: u32 = 0x6F3C_4770;
const N_IS_SAFE_DESTRUCTABLE: u32 = 0x6F3C_4790;
const N_LOCATION: u32 = 0x6F3D_03B0;
const N_LOCATION_X: u32 = 0x6F3C_0E10;
const N_LOCATION_Y: u32 = 0x6F3C_0E30;
const N_SAVE_AGENT: u32 = 0x6F3C_EA40;
const N_LOAD_EFFECT: u32 = 0x6F3C_EA80;

type Id = (u32, u32);

/// What's kept of one.
#[derive(Clone, Default, PartialEq, Debug)]
struct Put {
    /// Over where the game has it.
    up: f32,
    /// Where it is, whatever the ground.
    z: Option<f32>,
    model: String,
    /// An item's colour (ARGB).
    tint: Option<u32>,
    /// An effect's that says it's invulnerable.
    safe: bool,
}

static KEPT: Mutex<BTreeMap<Id, Put>> = Mutex::new(BTreeMap::new());
static HOOKS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

/// Words in the guest's memory for a call.
fn with<R>(words: &[u32], f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(words.len() as u32 * 4);
    words.iter().zip(0..).for_each(|(&w, i)| wr(at + i * 4, w));
    let r = f(at);
    heap::free(at);
    r
}

fn put_of(id: Id) -> Put {
    KEPT.lock().unwrap().get(&id).cloned().unwrap_or_default()
}

/// What's kept of one changed; the game's asked with ours from now.
fn change(cpu: &mut dyn Cpu, o: u32, f: impl FnOnce(&mut Put)) {
    let id = id_of(o);
    let many: Vec<Id> = {
        let k = KEPT.lock().unwrap();
        if !k.contains_key(&id) && k.len() % 256 == 255 { k.keys().copied().collect() } else { Vec::new() }
    };
    for id in many {
        if agent(cpu, id).is_none() {
            KEPT.lock().unwrap().remove(&id);
        }
    }
    let mut k = KEPT.lock().unwrap();
    let p = k.entry(id).or_default();
    f(p);
    if *p == Put::default() {
        k.remove(&id);
    } else {
        switch(true);
    }
}

/// What a handle's of, not one gone: its object. (A sprite's is whose it is.)
pub(super) fn thing(cpu: &mut dyn Cpu, handle: u32) -> Option<u32> {
    if let Some(key) = sprites::key_of(handle) {
        return sprites::thing_of(cpu, &key);
    }
    let o = match hook::call_fast(cpu, WIDGET_OF, handle, 0, &[]) {
        0 => hook::call_fast(cpu, EFFECT_OF, handle, 0, &[]),
        o => o,
    };
    if o == 0 {
        return super::handlelists::object(cpu, handle).filter(|&o| effects::is_trackable(o));
    }
    agent(cpu, id_of(o))
}

fn first(c: &mut Call) -> Option<u32> {
    let handle = c.arg(0);
    thing(c.cpu, handle)
}

/// The handle of a native's first argument, of whose it is for a sprite's.
fn own(c: &mut Call) -> u32 {
    let h = c.arg(0);
    match sprites::key_of(h) {
        Some(_) => {
            let o = thing(c.cpu, h);
            super::handlelists::handle(c.cpu, o) as u32
        }
        None => h,
    }
}

fn kind(o: u32) -> u32 {
    rd(o)
}

/// Its sprite: a unit's and an effect's have more (`CSpriteUber`) than an
/// item's and a destructable's (`CSpriteMini`); what's asked by methods
/// both answer.
pub(super) fn sprite(o: u32) -> Option<u32> {
    Some(rd(o + SPRITE)).filter(|&s| s != 0 && STEPS.contains(&rd(rd(s) + M_STEP)))
}

/// A native's real, None for one that's no number.
pub(super) fn number(c: &mut Call, n: u32) -> Option<f32> {
    let at = c.arg(n);
    Some(real(at)).filter(|v| v.is_finite())
}

pub(super) fn bits(r: f32) -> u64 {
    r.to_bits() as u64
}

/// 0 to 360.
pub(super) fn degrees(radians: f32) -> f32 {
    let d = radians.to_degrees() % 360.0;
    if d < 0.0 { d + 360.0 } else { d }
}

/// A native of the game's on a handle and words.
fn native(c: &mut Call, f: u32, args: &[u32]) -> u32 {
    c.cpu.call(f, args)
}

/// One on a handle and a real.
fn with_real(c: &mut Call, f: u32, v: f32) -> u32 {
    let h = own(c);
    with(&[v.to_bits()], |at| c.cpu.call(f, &[h, at]))
}

// Where it is.

pub(super) fn at_place(cpu: &mut dyn Cpu, o: u32) -> [f32; 2] {
    if is_effect(o) {
        return effects::place_of(o).map_or([0.0; 2], |[x, y, _]| [x, y]);
    }
    let place = method(cpu, o, M_WHERE, &[]);
    with(&[0; 3], |at| {
        hook::call_fast(cpu, PLACE, place, 0, &[at]);
        [real(at), real(at + 4)]
    })
}

/// A function of the game's that leaves a real in the FPU (ECX, EDX 0, four
/// words), the real taken.
pub(super) fn asked(cpu: &mut dyn Cpu, f: u32, this: u32, args: [u32; 4]) -> f32 {
    static STUB: AtomicU32 = AtomicU32::new(0);
    let mut stub = STUB.load(Ordering::Relaxed);
    if stub == 0 {
        // (this, f, out, the four): push them, the last first; ecx this,
        // edx 0; call f; fstp [out]. ESP is put back from EBP.
        let Ok(page) = mem::map(0, 0x1000, true) else { return 0.0 };
        let code = [
            0x55, 0x89, 0xE5, 0xFF, 0x75, 0x20, 0xFF, 0x75, 0x1C, 0xFF, 0x75, 0x18, 0xFF, 0x75, 0x14, 0x8B, 0x4D, 0x08, 0x33, 0xD2, 0xFF, 0x55, 0x0C,
            0x8B, 0x45, 0x10, 0xD9, 0x18, 0x89, 0xEC, 0x5D, 0xC3,
        ];
        unsafe { mem::write(page, &code) };
        STUB.store(page, Ordering::Relaxed);
        stub = page;
    }
    with(&[0], |out| {
        cpu.call(stub, &[this, f, out, args[0], args[1], args[2], args[3]]);
        real(out)
    })
}

/// How high the game has a widget at a point, with what's put.
fn height_at(cpu: &mut dyn Cpu, o: u32, [x, y]: [f32; 2]) -> f32 {
    let f = rd(rd(o) + M_HEIGHT);
    with(&[x.to_bits(), y.to_bits()], |at| asked(cpu, f, o, [at, u32::MAX, 0, 1]))
}

/// The game asks how high one is: a value kept from before has ours in it
/// already, so it's always asked anew.
fn on_height(c: &mut Call, original: u32) -> u32 {
    let o = c.ecx;
    let mut args = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    let put = put_of(id_of(o));
    if put != Put::default() && args[3] == 0 {
        args[3] = 1;
    }
    let own = asked(c.cpu, original, o, args);
    in_fpu(c.cpu, put.z.unwrap_or(own + put.up).to_bits());
    0
}

/// A widget's sprite put where the widget is, turned as it's to be: a unit
/// that moves has it done each frame, the others when something changes.
fn place(cpu: &mut dyn Cpu, o: u32) {
    let Some(s) = sprite(o).filter(|_| !is_effect(o)) else { return };
    let at = at_place(cpu, o);
    let z = height_at(cpu, o, at);
    hook::call_fast(cpu, SPRITE_PUT, s, 0, &[at[0].to_bits(), at[1].to_bits(), z.to_bits()]);
    if kind(o) == A_UNIT {
        with(&[0; 12], |m| {
            wr(m + 36, at[0].to_bits());
            wr(m + 40, at[1].to_bits());
            wr(m + 44, z.to_bits());
            method(cpu, o, M_STAND, &[m, m + 36]);
            method(cpu, s, M_AXES, &[m]);
        });
        // Put by hand, it's no longer put each frame where the unit is: one
        // that can move left its look behind.
        if rd(o + MOVER) != 0 {
            hook::call_fast(cpu, PLACED_BY, s, PLACED, &[UNIT_PLACE_NOW, o, 0]);
            hook::call_fast(cpu, TURNED_BY, s, TURNED, &[UNIT_TURN_NOW, o, 0]);
        }
    } else if let Some(look) = effects::look_of(o) {
        dress(cpu, s, &look);
    }
}

fn dress(cpu: &mut dyn Cpu, s: u32, look: &Look) {
    with(&look.axes().map(f32::to_bits), |m| method(cpu, s, M_AXES, &[m]));
}

fn x(c: &mut Call) -> u64 {
    first(c).map_or(0, |o| bits(at_place(c.cpu, o)[0]))
}

fn y(c: &mut Call) -> u64 {
    first(c).map_or(0, |o| bits(at_place(c.cpu, o)[1]))
}

/// Moved to a point, as high over it as it was; an effect keeps its height,
/// whatever the ground (`SetSpecialEffectPosition`). A destructable takes no
/// ground there: what's blocked is where it was made.
fn move_to(c: &mut Call, x: Option<f32>, y: Option<f32>) {
    let h = own(c);
    let Some(o) = first(c) else { return };
    let now = at_place(c.cpu, o);
    let to = [x.unwrap_or(now[0]), y.unwrap_or(now[1])];
    match kind(o) {
        A_UNIT => {
            // (Each alone too: one on the edge stays by the other.)
            if x.is_some() {
                with_real(c, N_UNIT_X, to[0]);
            }
            if y.is_some() {
                with_real(c, N_UNIT_Y, to[1]);
            }
        }
        AN_ITEM => drop(with(&to.map(f32::to_bits), |at| c.cpu.call(N_ITEM_PLACE, &[h, at, at + 4]))),
        A_DESTRUCTABLE => with(&[0; 3], |at| {
            let place = method(c.cpu, o, M_WHERE, &[]);
            to.iter().zip(0..).for_each(|(v, i)| wr(at + i * 4, v.to_bits()));
            hook::call_fast(c.cpu, PUT, place, 0, &[at]);
        }),
        _ if effects::is_trackable(o) => {
            let z = match put_of(id_of(o)).z {
                Some(z) => z,
                None => with(&[to[0].to_bits(), to[1].to_bits(), 0], |at| units::ground(c.cpu, at)),
            };
            return effects::move_to_point(c.cpu, o, to, Some(z));
        }
        _ => return effects::move_to_point(c.cpu, o, to, None),
    }
    place(c.cpu, o);
}

fn set_x(c: &mut Call) -> u64 {
    if let Some(v) = number(c, 1) {
        move_to(c, Some(v), None);
    }
    0
}

fn set_y(c: &mut Call) -> u64 {
    if let Some(v) = number(c, 1) {
        move_to(c, None, Some(v));
    }
    0
}

fn set_position(c: &mut Call) -> u64 {
    if let (Some(x), Some(y)) = (number(c, 1), number(c, 2)) {
        move_to(c, Some(x), Some(y));
    }
    0
}

/// A location's x and y.
pub(super) fn location(c: &mut Call, n: u32) -> Option<[f32; 2]> {
    let l = c.arg(n);
    (l != 0).then(|| [N_LOCATION_X, N_LOCATION_Y].map(|f| f32::from_bits(c.cpu.call(f, &[l]))))
}

fn set_position_loc(c: &mut Call) -> u64 {
    if let Some([x, y]) = location(c, 1) {
        move_to(c, Some(x), Some(y));
    }
    0
}

fn set_position_with_z(c: &mut Call) -> u64 {
    if let (Some(x), Some(y), Some(z)) = (number(c, 1), number(c, 2), number(c, 3)) {
        move_to(c, Some(x), Some(y));
        put_z(c, z);
    }
    0
}

fn position(c: &mut Call) -> u64 {
    let Some(o) = first(c) else { return 0 };
    let at = at_place(c.cpu, o).map(f32::to_bits);
    with(&at, |at| c.cpu.call(N_LOCATION, &[at, at + 4])) as u64
}

fn z_of(cpu: &mut dyn Cpu, o: u32) -> f32 {
    if is_effect(o) {
        return effects::place_of(o).map_or(0.0, |p| p[2]);
    }
    let at = at_place(cpu, o);
    height_at(cpu, o, at)
}

fn ground_under(cpu: &mut dyn Cpu, o: u32) -> f32 {
    let [x, y] = at_place(cpu, o);
    with(&[x.to_bits(), y.to_bits(), 0], |at| units::ground(cpu, at))
}

fn z(c: &mut Call) -> u64 {
    first(c).map_or(0, |o| bits(z_of(c.cpu, o)))
}

fn put_z(c: &mut Call, z: f32) {
    let Some(o) = first(c) else { return };
    if effects::is_trackable(o) {
        change(c.cpu, o, |p| p.z = Some(z));
    }
    if is_effect(o) {
        return effects::move_to_point(c.cpu, o, effects::place_of(o).map_or([0.0; 2], |[x, y, _]| [x, y]), Some(z));
    }
    change(c.cpu, o, |p| p.z = Some(z));
    place(c.cpu, o);
}

fn set_z(c: &mut Call) -> u64 {
    if let Some(z) = number(c, 1) {
        put_z(c, z);
    }
    0
}

/// The game has its height again, what `SetWar3ImageHeight` put over the
/// ground with it.
fn reset_z(c: &mut Call) -> u64 {
    if let Some(o) = first(c).filter(|&o| !is_effect(o)) {
        change(c.cpu, o, |p| p.z = None);
        place(c.cpu, o);
    }
    0
}

/// How high a unit flies by itself.
fn flies(cpu: &mut dyn Cpu, o: u32) -> f32 {
    let f = rd(rd(o) + M_FLIES);
    asked(cpu, f, o, [0; 4])
}

/// Over the ground: what's been set, a unit's flying with it. (UjAPI's has
/// what's set twice in it for a unit, an item.)
fn height(c: &mut Call) -> u64 {
    let Some(o) = first(c) else { return 0 };
    let put = put_of(id_of(o));
    if is_effect(o) || put.z.is_some() {
        return bits(z_of(c.cpu, o) - ground_under(c.cpu, o));
    }
    bits(flies(c.cpu, o) + put.up)
}

fn set_height(c: &mut Call) -> u64 {
    let (Some(o), Some(v)) = (first(c), number(c, 1)) else { return 0 };
    if is_effect(o) {
        let z = ground_under(c.cpu, o) + v;
        put_z(c, z);
        return 0;
    }
    let up = v - flies(c.cpu, o);
    change(c.cpu, o, |p| {
        p.up = up;
        p.z = None;
    });
    place(c.cpu, o);
    0
}

/// What's between two, by the ground.
fn in_range(a: Option<[f32; 2]>, b: Option<[f32; 2]>, far: Option<f32>) -> u64 {
    let (Some(a), Some(b), Some(far)) = (a, b, far) else { return 0 };
    let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
    (dx * dx + dy * dy <= far * far && far >= 0.0) as u64
}

fn point(c: &mut Call, n: u32) -> Option<[f32; 2]> {
    let h = c.arg(n);
    super::doodads::place_of(h).or_else(|| thing(c.cpu, h).map(|o| at_place(c.cpu, o)))
}

fn is_in_range(c: &mut Call) -> u64 {
    let (a, b, far) = (point(c, 0), point(c, 1), number(c, 2));
    in_range(a, b, far)
}

fn is_in_range_xy(c: &mut Call) -> u64 {
    let a = point(c, 0);
    let b = number(c, 1).zip(number(c, 2)).map(|(x, y)| [x, y]);
    let far = number(c, 3);
    in_range(a, b, far)
}

fn is_in_range_loc(c: &mut Call) -> u64 {
    let (a, b, far) = (point(c, 0), location(c, 1), number(c, 2));
    in_range(a, b, far)
}

// How it's turned, its size.

/// How one's turned now, what's not been set taken from its sprite: an
/// item's, a destructable's way it stands, an effect's none.
fn look(cpu: &mut dyn Cpu, o: u32) -> Look {
    effects::look_of(o).unwrap_or_else(|| {
        let mut l = Look { uj: true, ..Look::default() };
        if effects::is_trackable(o) {
            l.turn[0] = effects::facing_of(o);
        }
        if let (AN_ITEM | A_DESTRUCTABLE, Some(s)) = (kind(o), sprite(o)) {
            l.turn[0] = with(&[0; 9], |m| {
                method(cpu, s, M_AXES_NOW, &[m]);
                libm::atan2f(real(m + 4), real(m))
            });
        }
        l
    })
}

fn turn(c: &mut Call, f: impl FnOnce(&mut Look)) -> u64 {
    let Some((o, s)) = first(c).and_then(|o| Some((o, sprite(o)?))) else { return 0 };
    let from = look(c.cpu, o);
    let now = effects::change(c.cpu, id_of(o), |l| {
        *l = from;
        l.uj = true;
        f(l);
    });
    if is_effect(o) {
        if effects::is_trackable(o) {
            effects::face_trackable(c.cpu, o, now.turn[0]);
        }
        effects::dress(c.cpu, o, s, &now);
    } else {
        if kind(o) == A_UNIT {
            switch(true);
        }
        place(c.cpu, o);
        // (All as it was: nothing kept to be dressed in.)
        if kind(o) != A_UNIT {
            dress(c.cpu, s, &now);
        }
    }
    0
}

/// A unit's own turn: at once, or as it turns.
fn face(c: &mut Call, degrees: f32, now: bool) {
    let h = own(c);
    match first(c) {
        Some(o) if kind(o) == A_UNIT => {
            if now {
                with(&[degrees.to_bits()], |at| units::face(c.cpu, o, at));
            } else {
                with(&[degrees.to_bits()], |at| c.cpu.call(N_SET_UNIT_FACING, &[h, at]));
            }
        }
        Some(_) => drop(turn(c, |l| l.turn[0] = degrees.to_radians())),
        None => {}
    }
}

fn set_facing(c: &mut Call) -> u64 {
    let now = c.arg(2) != 0;
    if let Some(v) = number(c, 1) {
        face(c, v, now);
    }
    0
}

pub(super) fn set_yaw(c: &mut Call) -> u64 {
    if let Some(v) = number(c, 1) {
        face(c, v, true);
    }
    0
}

pub(super) fn yaw(c: &mut Call) -> u64 {
    let h = own(c);
    match first(c) {
        Some(o) if kind(o) == A_UNIT => c.cpu.call(N_UNIT_FACING, &[h]) as u64,
        Some(o) => bits(degrees(look(c.cpu, o).turn[0])),
        None => 0,
    }
}

pub(super) fn angle<const AXIS: usize>(c: &mut Call) -> u64 {
    first(c).map_or(0, |o| bits(degrees(look(c.cpu, o).turn[AXIS])))
}

pub(super) fn set_angle<const AXIS: usize>(c: &mut Call) -> u64 {
    let Some(v) = number(c, 1) else { return 0 };
    turn(c, |l| l.turn[AXIS] = v.to_radians())
}

pub(super) fn set_orientation(c: &mut Call) -> u64 {
    let (Some(yaw), Some(pitch), Some(roll)) = (number(c, 1), number(c, 2), number(c, 3)) else { return 0 };
    orient(c, [yaw, pitch, roll]);
    0
}

pub(super) fn orient(c: &mut Call, [yaw, pitch, roll]: [f32; 3]) {
    face(c, yaw, true);
    turn(c, |l| l.turn = [l.turn[0], pitch.to_radians(), roll.to_radians()]);
}

pub(super) fn size<const AXIS: usize>(c: &mut Call) -> u64 {
    first(c).map_or(0, |o| bits(look(c.cpu, o).size[AXIS]))
}

pub(super) fn set_matrix(c: &mut Call) -> u64 {
    let (Some(x), Some(y), Some(z)) = (number(c, 1), number(c, 2), number(c, 3)) else { return 0 };
    turn(c, |l| l.size = [x, y, z])
}

/// Its turns and size all as they were (a unit keeps its way).
pub(super) fn reset_matrix(c: &mut Call) -> u64 {
    // (An item, a tree stands turned of itself: to be turned none is kept.)
    let turned = first(c).is_some_and(|o| [AN_ITEM, A_DESTRUCTABLE].contains(&kind(o)));
    turn(c, |l| *l = Look { tags: std::mem::take(&mut l.tags), uj: turned, ..Look::default() })
}

fn on_stand(c: &mut Call, original: u32) -> u32 {
    let (o, out, at) = (c.ecx, c.arg(0), c.arg(1));
    let r = hook::call_fast(c.cpu, original, o, c.edx, &[out, at]);
    if let Some(look) = effects::look_of(o) {
        let own = std::array::from_fn(|i| real(out + i as u32 * 4));
        look.over(own).iter().zip(0..).for_each(|(v, i)| wr(out + i * 4, v.to_bits()));
    }
    r
}

/// A real of its sprite's, by the method that gives it.
fn of_sprite(c: &mut Call, m: u32) -> u64 {
    first(c).and_then(sprite).map_or(0, |s| {
        let f = rd(rd(s) + m);
        bits(asked(c.cpu, f, s, [0; 4]))
    })
}

pub(super) fn scale(c: &mut Call) -> u64 {
    of_sprite(c, M_SCALE_NOW)
}

fn set_on_sprite(c: &mut Call, m: u32) -> u64 {
    if let (Some((o, s)), Some(v)) = (first(c).and_then(|o| Some((o, sprite(o)?))), number(c, 1)) {
        method(c.cpu, s, m, &[v.to_bits()]);
        if is_effect(o) {
            effects::attach(c.cpu, o, s);
        }
    }
    0
}

pub(super) fn set_scale(c: &mut Call) -> u64 {
    set_on_sprite(c, M_SCALE)
}

// Its look.

pub(super) fn speed(c: &mut Call) -> u64 {
    match first(c) {
        Some(o) if kind(o) == A_UNIT => rd(o + UNIT_SPEED) as u64,
        _ => of_sprite(c, M_SPEED_NOW),
    }
}

pub(super) fn set_speed(c: &mut Call) -> u64 {
    if first(c).is_some_and(|o| kind(o) == A_UNIT) {
        if let Some(v) = number(c, 1) {
            with_real(c, N_UNIT_SPEED, v);
        }
        return 0;
    }
    set_on_sprite(c, M_SPEED)
}

/// ARGB.
pub(super) fn tint(c: &mut Call) -> u64 {
    match first(c) {
        Some(o) if kind(o) == A_UNIT => rd(o + UNIT_TINT) as u64,
        Some(o) if is_effect(o) => sprite(o).map_or(0, |s| rd(s + TINT)) as u64,
        Some(o) if kind(o) == A_DESTRUCTABLE => super::reforged_objects::tint_of(o).unwrap_or(u32::MAX) as u64,
        Some(o) => put_of(id_of(o)).tint.unwrap_or(u32::MAX) as u64,
        None => 0,
    }
}

fn paint(c: &mut Call, argb: u32) {
    let h = own(c);
    let [a, r, g, b] = argb.to_be_bytes().map(u32::from);
    match first(c) {
        Some(o) if kind(o) == A_UNIT => drop(native(c, N_UNIT_TINT, &[h, r, g, b, a])),
        Some(o) if kind(o) == A_DESTRUCTABLE => super::reforged_objects::paint_as(c.cpu, h, argb),
        Some(o) => {
            if !is_effect(o) {
                change(c.cpu, o, |p| p.tint = Some(argb));
                tint_item(c.cpu, o, argb);
            } else if let Some(s) = sprite(o) {
                effects::paint(c.cpu, s, argb);
            }
        }
        None => {}
    }
}

fn tint_item(cpu: &mut dyn Cpu, o: u32, argb: u32) {
    if let Some(s) = sprite(o) {
        hook::call_fast(cpu, SPRITE_TINT, s, 0, &[argb]);
        hook::call_fast(cpu, SPRITE_ALPHA, s, argb >> 24, &[0]);
    }
}

pub(super) fn set_tint(c: &mut Call) -> u64 {
    let part = |v: u32| (v as i32).clamp(0, 255) as u8;
    let [r, g, b, a] = [1, 2, 3, 4].map(|n| part(c.arg(n)));
    paint(c, u32::from_be_bytes([a, r, g, b]));
    0
}

pub(super) fn set_colour(c: &mut Call) -> u64 {
    let argb = c.arg(1);
    paint(c, argb);
    0
}

pub(super) fn set_alpha(c: &mut Call) -> u64 {
    let a = (c.arg(1) as i32).clamp(0, 255) as u32;
    let now = tint(c) as u32;
    paint(c, now & 0xFF_FFFF | a << 24);
    0
}

pub(super) fn player_colour(c: &mut Call) -> u64 {
    first(c).map_or(0, |o| rd(o + COLOR) & 0xFF) as u64
}

fn set_player_colour(c: &mut Call) -> u64 {
    let color = c.arg(1);
    if let Some(o) = first(c) {
        hook::call_fast(c.cpu, WIDGET_COLOR, o, 0, &[u32::MAX, color]);
    }
    0
}

fn is_visible(c: &mut Call) -> u64 {
    first(c).is_some_and(|o| rd(o + FLAGS) & 1 == 0) as u64
}

fn set_visible(c: &mut Call) -> u64 {
    let (h, on) = (own(c), (c.arg(1) != 0) as u32);
    let Some(o) = first(c) else { return 0 };
    let f = match kind(o) {
        A_UNIT => N_SHOW_UNIT,
        AN_ITEM => N_SHOW_ITEM,
        A_DESTRUCTABLE => N_SHOW_DESTRUCTABLE,
        _ => {
            method(c.cpu, o, if on != 0 { M_SHOW } else { M_HIDE }, &[]);
            if let Some(s) = sprite(o) {
                hook::call_fast(c.cpu, SPRITE_DRAWN, s, 1, &[on]);
            }
            return 0;
        }
    };
    native(c, f, &[h, on]);
    0
}

fn is_invulnerable(c: &mut Call) -> u64 {
    let h = own(c);
    let Some(o) = first(c) else { return 0 };
    match kind(o) {
        A_UNIT => units::invulnerable(c),
        AN_ITEM => (native(c, N_IS_SAFE_ITEM, &[h]) != 0) as u64,
        A_DESTRUCTABLE => (native(c, N_IS_SAFE_DESTRUCTABLE, &[h]) != 0) as u64,
        _ => put_of(id_of(o)).safe as u64,
    }
}

fn set_invulnerable(c: &mut Call) -> u64 {
    let (h, on) = (own(c), (c.arg(1) != 0) as u32);
    let Some(o) = first(c) else { return 0 };
    let f = match kind(o) {
        A_UNIT => N_SAFE_UNIT,
        AN_ITEM => N_SAFE_ITEM,
        A_DESTRUCTABLE => N_SAFE_DESTRUCTABLE,
        _ => {
            change(c.cpu, o, |p| p.safe = on != 0);
            return 0;
        }
    };
    native(c, f, &[h, on]);
    0
}

/// The file its model's of, as the game was asked for it.
fn model_of(o: u32) -> String {
    sprite(o).map_or(String::new(), file_of)
}

/// The file of a sprite's model, "" for none.
pub(super) fn file_of(s: u32) -> String {
    let file = rd(s + FILE);
    let name = if file == 0 { 0 } else { rd(file + FILE_NAME) };
    if name == 0 { String::new() } else { unsafe { mem::read_text(name) } }
}

pub(super) fn model(c: &mut Call) -> u64 {
    let name = first(c).map(model_of).unwrap_or_default();
    super::frames::give_string(c.cpu, name)
}

fn put_model(cpu: &mut dyn Cpu, o: u32, file: &str) {
    let name = super::frames::guest_cstr(file);
    method(cpu, o, M_MODEL, &[name, 1]);
    heap::free(name);
}

pub(super) fn set_model(c: &mut Call) -> u64 {
    let file = c.arg(1);
    let file = text(c.cpu, file);
    if let Some(o) = first(c).filter(|_| !file.is_empty()) {
        set_model_by(c.cpu, o, &file);
    }
    0
}

pub(super) fn set_model_by(cpu: &mut dyn Cpu, o: u32, file: &str) {
    put_model(cpu, o, file);
    change(cpu, o, |p| p.model = file.into());
}

/// The one the script gave it is no more its: another's put.
pub(super) fn no_model(cpu: &mut dyn Cpu, o: u32) {
    if !put_of(id_of(o)).model.is_empty() {
        change(cpu, o, |p| p.model.clear());
    }
}

/// With a player's colour, for one that is.
pub(super) fn set_model_ex(c: &mut Call) -> u64 {
    set_model(c);
    let color = c.arg(2);
    if let Some(o) = first(c).filter(|_| color < 16) {
        hook::call_fast(c.cpu, WIDGET_COLOR, o, 0, &[u32::MAX, color]);
    }
    0
}

// Its animations.

/// The one that's played (what's chosen and not begun yet is begun): its
/// sprite's instance, its number, where the model has it.
fn played(c: &mut Call) -> Option<(u32, u32, u32)> {
    let s = first(c).and_then(sprite)?;
    played_by(c.cpu, s)
}

fn played_by(cpu: &mut dyn Cpu, s: u32) -> Option<(u32, u32, u32)> {
    if rd(s + ANIMATION) as u16 == 0xFFFE {
        hook::call_fast(cpu, BEGIN, s, 0, &[]);
    }
    let (instance, n) = (rd(s + INSTANCE), rd(s + ANIMATION) as i16);
    let animated = if instance == 0 { 0 } else { rd(instance + ANIMATED) };
    if animated == 0 || n < 0 {
        return None;
    }
    let model = rd(animated + MODEL);
    (model != 0 && (n as u32) < rd(model + HOW_MANY)).then(|| (instance, n as u32, rd(model + ANIMATIONS) + n as u32 * ANIMATION_SIZE))
}

fn animation(c: &mut Call) -> u64 {
    played(c).map_or(0, |p| p.1) as u64
}

pub(super) fn animation_by(cpu: &mut dyn Cpu, s: u32) -> u32 {
    played_by(cpu, s).map_or(0, |p| p.1)
}

pub(super) fn animation_name_by(cpu: &mut dyn Cpu, s: u32) -> String {
    played_by(cpu, s).map(|(_, _, of)| unsafe { mem::read_text(of + ANIMATION_NAME) }).unwrap_or_default()
}

fn animation_name(c: &mut Call) -> u64 {
    let name = played(c).map(|(_, _, of)| unsafe { mem::read_text(of + ANIMATION_NAME) });
    super::frames::give_string(c.cpu, name.unwrap_or_default())
}

/// How far it is, 0 to 1. The screen's: not the same on every machine.
fn offset(c: &mut Call) -> u64 {
    let p = played(c);
    bits(offset_of(p))
}

pub(super) fn offset_by(cpu: &mut dyn Cpu, s: u32) -> f32 {
    let p = played_by(cpu, s);
    offset_of(p)
}

fn offset_of(p: Option<(u32, u32, u32)>) -> f32 {
    let Some((instance, n, of)) = p else { return 0.0 };
    let (from, to) = (rd(of) as i32, rd(of + 4) as i32);
    let now = rd(rd(rd(instance + ANIMATED) + TIMES) + n * 16) as i32;
    if to <= from { 0.0 } else { ((now - from) as f32 / (to - from) as f32).clamp(0.0, 1.0) }
}

fn set_offset(c: &mut Call) -> u64 {
    if let (Some(s), Some(v)) = (first(c).and_then(sprite), number(c, 1)) {
        set_offset_by(c.cpu, s, v);
    }
    0
}

pub(super) fn set_offset_by(cpu: &mut dyn Cpu, s: u32, v: f32) {
    if let Some((instance, n, of)) = played_by(cpu, s) {
        let long = (rd(of + 4) as i32 - rd(of) as i32).max(0);
        hook::call_fast(cpu, TIME, instance, n, &[(v.clamp(0.0, 1.0) * long as f32).round() as u32]);
    }
}

/// By a text's words: a unit's as `SetUnitAnimation`'s.
fn by_name(c: &mut Call, unit: u32, how: u32, rarity: Option<u32>) -> u64 {
    let (h, name) = (own(c), c.arg(1));
    let Some((o, s)) = first(c).and_then(|o| Some((o, sprite(o)?))) else { return 0 };
    if kind(o) == A_UNIT {
        let args = [h, name, rarity.unwrap_or(0)];
        native(c, unit, &args[..2 + rarity.is_some() as usize]);
        return 0;
    }
    let name = text(c.cpu, name);
    let words = units::words(c.cpu, &name);
    effects::animate(c.cpu, s, &words, how);
    0
}

pub(super) fn set_animation(c: &mut Call) -> u64 {
    by_name(c, N_ANIMATE_UNIT, 0, None)
}

pub(super) fn queue_animation(c: &mut Call) -> u64 {
    by_name(c, N_QUEUE_UNIT, 2, None)
}

/// (`RARITY_RARE` 1: the rarest there is.)
pub(super) fn set_animation_rarity(c: &mut Call) -> u64 {
    let rarity = c.arg(2);
    by_name(c, N_ANIMATE_UNIT_RARITY, if rarity == 1 { 0x20 } else { 0x10 }, Some(rarity))
}

fn by_number(c: &mut Call, how: u32) -> u64 {
    let n = c.arg(1);
    if let Some(s) = first(c).and_then(sprite) {
        hook::call_fast(c.cpu, ANIMATE, s, n, &[how]);
    }
    0
}

pub(super) fn set_animation_by_index(c: &mut Call) -> u64 {
    by_number(c, 0)
}

pub(super) fn queue_animation_by_index(c: &mut Call) -> u64 {
    by_number(c, 2)
}

pub(super) fn is_frozen(c: &mut Call) -> u64 {
    first(c).map_or(0, |o| rd(o + COLOR) >> 31) as u64
}

pub(super) fn set_frozen(c: &mut Call) -> u64 {
    let on = (c.arg(1) != 0) as u32;
    if let Some(o) = first(c) {
        method(c.cpu, o, M_STOP, &[on, 1]);
    }
    0
}

// In a hashtable.

fn save_handle(c: &mut Call) -> u64 {
    if sprites::key_of(c.arg(3)).is_some() {
        return super::reforged_interface::save_frame(c);
    }
    let args = [0, 1, 2, 3].map(|n| c.arg(n));
    native(c, N_SAVE_AGENT, &args) as u64
}

/// (Whatever's saved there: the game's own don't ask what it is.)
fn load_handle(c: &mut Call) -> u64 {
    let args = [0, 1, 2].map(|n| c.arg(n));
    // (A number of ours the game would take for an agent's.)
    let ours = super::reforged_interface::load_frame(c);
    if sprites::key_of(ours as u32).is_some() { ours } else { native(c, N_LOAD_EFFECT, &args) as u64 }
}

// The hooks, the save.

fn on_trackable_put(c: &mut Call, original: u32) -> u32 {
    let o = c.ecx;
    let r = hook::call_fast(c.cpu, original, o, c.edx, &[]);
    put_trackable(c.cpu, o);
    r
}

/// Its own height, its turn and size, which the game doesn't know of.
fn put_trackable(cpu: &mut dyn Cpu, o: u32) {
    if let (Some([x, y, _]), Some(z)) = (effects::place_of(o), put_of(id_of(o)).z) {
        effects::move_to_point(cpu, o, [x, y], Some(z));
    }
    let Some(s) = sprite(o) else { return };
    // (Loaded, its model has no player's textures.)
    hook::call_fast(cpu, SPRITE_COLOR, s, u32::MAX, &[rd(o + COLOR) & 0xFF]);
    if let Some(look) = effects::look_of(o) {
        effects::dress(cpu, o, s, &look);
    }
}

type Around = fn(&mut Call, u32) -> u32;

/// Off till something's kept; always on: a trackable's, whose player's colour
/// a load leaves out.
const AROUND: &[(u32, u16, Around)] = &[(HEIGHTS[0], 16, on_height), (HEIGHTS[1], 16, on_height), (STAND, 8, on_stand), (TRACKABLE_PUT, 0, on_trackable_put)];

pub fn install(cpu: &mut dyn Cpu) {
    for &(at, pop, f) in AROUND {
        let original = std::sync::Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, at == TRACKABLE_PUT) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                if at != TRACKABLE_PUT {
                    HOOKS.lock().unwrap().push(sw);
                }
            }
            Err(e) => log::error!("war3images: the hook at {at:#x}: {e}"),
        }
    }
}

fn switch(on: bool) {
    HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    KEPT.lock().unwrap().clear();
    switch(false);
}

pub fn save(w: &mut Vec<u8>) {
    let k = KEPT.lock().unwrap();
    saved::u32(w, k.len() as u32);
    for (id, p) in k.iter() {
        for v in [id.0, id.1, p.up.to_bits(), p.z.is_some() as u32, p.z.unwrap_or(0.0).to_bits(), p.safe as u32, p.tint.is_some() as u32, p.tint.unwrap_or(0)] {
            saved::u32(w, v);
        }
        saved::bytes(w, p.model.as_bytes());
    }
}

/// After the effects' (the turns are with theirs): everything put again, as
/// the game's put it without ours.
pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let mut all = BTreeMap::new();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let up = f32::from_bits(r.u32()?);
        let set = r.u32()? != 0;
        let z = f32::from_bits(r.u32()?);
        let safe = r.u32()? != 0;
        let tinted = r.u32()? != 0;
        let tint = Some(r.u32()?).filter(|_| tinted);
        all.insert(id, Put { up, z: set.then_some(z), safe, tint, model: String::from_utf8_lossy(&r.bytes()?).into_owned() });
    }
    *KEPT.lock().unwrap() = all.clone();
    let turned: Vec<Id> = effects::all_looks();
    if all.is_empty() && turned.is_empty() {
        return Ok(());
    }
    switch(true);
    for (id, p) in &all {
        if let Some(o) = agent(cpu, *id).filter(|_| !p.model.is_empty()) {
            put_model(cpu, o, &p.model);
        }
    }
    for (id, p) in &all {
        if let (Some(o), Some(argb)) = (agent(cpu, *id), p.tint) {
            tint_item(cpu, o, argb);
        }
    }
    for id in all.keys().chain(turned.iter().filter(|id| !all.contains_key(id))) {
        match agent(cpu, *id) {
            Some(o) if !is_effect(o) => place(cpu, o),
            Some(o) if effects::is_trackable(o) => put_trackable(cpu, o),
            _ => {}
        }
    }
    Ok(())
}

// The names.

/// The natives of a few ops for one name of theirs and its type: what's
/// before the name and after it, the arguments (`$` the type), the result.
macro_rules! place {
    ($name:literal, $type:literal, $($before:literal $after:literal ($($arg:literal)*) $ret:tt $f:expr;)+) => {
        &[$(Native { name: concat!($before, $name, $after), signature: concat!("(", $($arg,)* ")", $ret), handler: |c| super::doodads::or_own(c, concat!($before, "Doodad", $after), $f) }),+]
    };
}

macro_rules! points {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Get" "X" ("H" $type ";") "R" x;
            "Get" "Y" ("H" $type ";") "R" y;
        }
    };
}

macro_rules! all {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Get" "Z" ("H" $type ";") "R" z;
            "Get" "Height" ("H" $type ";") "R" height;
            "Get" "Yaw" ("H" $type ";") "R" yaw;
            "Get" "Pitch" ("H" $type ";") "R" angle::<1>;
            "Get" "Roll" ("H" $type ";") "R" angle::<2>;
            "Set" "Z" ("H" $type ";" "R") "V" set_z;
            "Set" "Height" ("H" $type ";" "R") "V" set_height;
            "Set" "PositionWithZ" ("H" $type ";" "RRR") "V" set_position_with_z;
            "Set" "Yaw" ("H" $type ";" "R") "V" set_yaw;
            "Set" "Pitch" ("H" $type ";" "R") "V" set_angle::<1>;
            "Set" "Roll" ("H" $type ";" "R") "V" set_angle::<2>;
            "Set" "Orientation" ("H" $type ";" "RRR") "V" set_orientation;
            "Get" "MatrixScaleX" ("H" $type ";") "R" size::<0>;
            "Get" "MatrixScaleY" ("H" $type ";") "R" size::<1>;
            "Get" "MatrixScaleZ" ("H" $type ";") "R" size::<2>;
            "Set" "MatrixScale" ("H" $type ";" "RRR") "V" set_matrix;
            "Reset" "Matrix" ("H" $type ";") "V" reset_matrix;
            "Get" "Scale" ("H" $type ";") "R" scale;
            "Get" "TimeScale" ("H" $type ";") "R" speed;
            "Get" "PlayerColour" ("H" $type ";") "Hplayercolor;" player_colour;
            "Set" "PlayerColour" ("H" $type ";" "Hplayercolor;") "V" set_player_colour;
            "Get" "Model" ("H" $type ";") "S" model;
            "Set" "Model" ("H" $type ";" "S") "V" set_model;
            "Set" "ModelEx" ("H" $type ";" "SI") "V" set_model_ex;
            "Get" "CurrentAnimationId" ("H" $type ";") "I" animation;
            "Get" "CurrentAnimationName" ("H" $type ";") "S" animation_name;
            "Get" "AnimationOffsetPercent" ("H" $type ";") "R" offset;
            "Set" "AnimationOffsetPercent" ("H" $type ";" "R") "V" set_offset;
            "Is" "AnimationFrozen" ("H" $type ";") "B" is_frozen;
            "Set" "AnimationFrozen" ("H" $type ";" "B") "V" set_frozen;
            "Queue" "AnimationByIndex" ("H" $type ";" "I") "V" queue_animation_by_index;
            "Set" "AnimationWithRarityByIndex" ("H" $type ";" "IHraritycontrol;") "V" set_animation_by_index;
        }
    };
}

macro_rules! but_units {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Get" "Facing" ("H" $type ";") "R" yaw;
            "Set" "X" ("H" $type ";" "R") "V" set_x;
            "Set" "Y" ("H" $type ";" "R") "V" set_y;
            "Set" "Scale" ("H" $type ";" "R") "V" set_scale;
            "Is" "InRange" ("H" $type ";" "H" $type ";" "R") "B" is_in_range;
            "Is" "InRangeXY" ("H" $type ";" "RRR") "B" is_in_range_xy;
            "Is" "InRangeLoc" ("H" $type ";" "Hlocation;R") "B" is_in_range_loc;
            "Set" "TimeScale" ("H" $type ";" "R") "V" set_speed;
            "Set" "VertexColour" ("H" $type ";" "IIII") "V" set_tint;
            "Set" "AnimationWithRarity" ("H" $type ";" "SHraritycontrol;") "V" set_animation_rarity;
            "Set" "AnimationByIndex" ("H" $type ";" "I") "V" set_animation_by_index;
        }
    };
}

macro_rules! settable_points {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Get" "PositionLoc" ("H" $type ";") "Hlocation;" position;
            "Set" "Position" ("H" $type ";" "RR") "V" set_position;
            "Set" "PositionLoc" ("H" $type ";" "Hlocation;") "V" set_position_loc;
        }
    };
}

macro_rules! over_ground {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Reset" "Z" ("H" $type ";") "V" reset_z;
            "Get" "VertexColour" ("H" $type ";") "I" tint;
        }
    };
}

macro_rules! faced {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Set" "Facing" ("H" $type ";" "RB") "V" set_facing;
        }
    };
}

macro_rules! effects_own {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Set" "Facing" ("H" $type ";" "R") "V" set_yaw;
            "Get" "Colour" ("H" $type ";") "I" tint;
            "Set" "Colour" ("H" $type ";" "I") "V" set_colour;
            "Set" "Alpha" ("H" $type ";" "I") "V" set_alpha;
        }
    };
}

macro_rules! seen {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Is" "Visible" ("H" $type ";") "B" is_visible;
            "Set" "Visible" ("H" $type ";" "B") "V" set_visible;
        }
    };
}

macro_rules! safe {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Is" "Invulnerable" ("H" $type ";") "B" is_invulnerable;
        }
    };
}

macro_rules! made_safe {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Set" "Invulnerable" ("H" $type ";" "B") "V" set_invulnerable;
        }
    };
}

macro_rules! animated {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Set" "Animation" ("H" $type ";" "S") "V" set_animation;
            "Queue" "Animation" ("H" $type ";" "S") "V" queue_animation;
        }
    };
}

macro_rules! in_hashtables {
    ($name:literal, $type:literal) => {
        place! { $name, $type,
            "Save" "Handle" ("Hhashtable;II" "H" $type ";") "B" save_handle;
            "Load" "Handle" ("Hhashtable;II") "Hwar3image;" load_handle;
        }
    };
}

pub const NATIVES: &[&[Native]] = &[
    points!("War3Image", "war3image"),
    points!("SpecialEffect", "effect"),
    points!("Trackable", "trackable"),
    all!("War3Image", "war3image"),
    all!("SpecialEffect", "effect"),
    all!("Trackable", "trackable"),
    all!("Widget", "widget"),
    all!("Unit", "unit"),
    all!("Item", "item"),
    all!("Destructable", "destructable"),
    but_units!("War3Image", "war3image"),
    but_units!("SpecialEffect", "effect"),
    but_units!("Trackable", "trackable"),
    but_units!("Widget", "widget"),
    but_units!("Item", "item"),
    but_units!("Destructable", "destructable"),
    settable_points!("War3Image", "war3image"),
    settable_points!("SpecialEffect", "effect"),
    settable_points!("Trackable", "trackable"),
    settable_points!("Widget", "widget"),
    settable_points!("Destructable", "destructable"),
    over_ground!("War3Image", "war3image"),
    over_ground!("Widget", "widget"),
    over_ground!("Unit", "unit"),
    over_ground!("Item", "item"),
    over_ground!("Destructable", "destructable"),
    faced!("War3Image", "war3image"),
    faced!("Widget", "widget"),
    faced!("Item", "item"),
    faced!("Destructable", "destructable"),
    effects_own!("SpecialEffect", "effect"),
    effects_own!("Trackable", "trackable"),
    seen!("War3Image", "war3image"),
    seen!("SpecialEffect", "effect"),
    seen!("Trackable", "trackable"),
    seen!("Widget", "widget"),
    safe!("War3Image", "war3image"),
    safe!("Widget", "widget"),
    safe!("Unit", "unit"),
    made_safe!("War3Image", "war3image"),
    made_safe!("Widget", "widget"),
    animated!("War3Image", "war3image"),
    animated!("SpecialEffect", "effect"),
    animated!("Trackable", "trackable"),
    animated!("Widget", "widget"),
    animated!("Item", "item"),
    in_hashtables!("War3Image", "war3image"),
];
