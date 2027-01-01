//! UjAPI's natives and events of projectiles (docs/extensions.md) on the
//! game's own missiles.
//!
//! A missile is an agent (`CBullet`): its look, whose it is, what its hit
//! does (as an attack's record has it), its flight. The game makes one of a
//! record and lets it fly at once; here it's made of the same record and
//! stands where it is until the script launches it. What the game keeps of
//! it is set there, so its flight, its hit, its save are the game's. What it
//! has no place for (how it's turned while it stands, where it goes with no
//! target) is kept here by the agent's numbers, that a save keeps.
//!
//! The launch is told after the game's own functions of it, the hit before
//! its own effect: a projectile the event's action killed, or launched
//! again, does nothing. The events' numbers are `reforged_damage`'s.
//!
//! One moved, turned to another target or given another speed in flight
//! flies on from where it is: a new flight. A null projectile, or one gone,
//! does nothing (0).

use super::reforged_abilities::{agent, id_of, method, referred, with_word};
use super::reforged_damage::{self as damage, LOADED, LOADED_EVENT, PLAYER_TELL, TOLD, UNIT_TELL};
use super::softmath;
use crate::cpu::{Call, Cpu, Handler};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const fn id(c: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*c)
}

/// The classes: any missile; one that goes along the ground (a line's, a
/// wave's); one that flies: at a widget, a splash, an ability's of the two,
/// at a point.
const ANY: u32 = id(b"+w3B");
const PATH: u32 = id(b"+wbp");
const BULLET: u32 = id(b"+wbu");
const MISSILE: u32 = id(b"B-Mi");
const SPLASH: u32 = id(b"B-Ms");
const ARTILLERY: u32 = id(b"B-Ar");
const OF_ABILITY: u32 = id(b"BfMi");
const SPLASH_OF_ABILITY: u32 = id(b"BfMs");
const WIDGET: u32 = id(b"+w3w");
const UNIT: u32 = id(b"+w3u");
const ITEM: u32 = id(b"item");
const DESTRUCTABLE: u32 = id(b"+w3d");
const AN_ABILITY: u32 = id(b"abil");
const IS_CLASS: u32 = 0x6F47_1910;

/// A missile's: its flags (2 an attack's, 0x10000000 its source gone), its
/// owner's colour, its sprite, its source; 1 << the damages' types, reals
/// (a method sets each, its value 4 after): the damages, the speed; the
/// weapon's, the attack's type, the damage's flags; its flight; its arc.
const FLAGS: u32 = 0x20;
const ATTACKS: u32 = 2;
const SOURCE_GONE: u32 = 0x1000_0000;
const COLOR: u32 = 0x24;
const SPRITE: u32 = 0x28;
const SOURCE: u32 = 0x2C;
const TYPES: [u32; 2] = [0x38, 0x3C];
const DAMAGES: [u32; 2] = [0x40, 0x48];
const SPEED: u32 = 0x50;
const WEAPON: u32 = 0x58;
const ATTACK: u32 = 0x5C;
const DAMAGE_FLAGS: u32 = 0x60;
const FLIGHT: u32 = 0x78;
const ARC: u32 = 0x88;
/// Its target: a missile's, an artillery's.
const TARGET: u32 = 0xA0;
const ARTILLERY_TARGET: u32 = 0x94;
/// The ability's of the two of an ability.
const ABILITY: u32 = 0xDC;
const SPLASH_ABILITY: u32 = 0x114;

/// Where a splash's numbers are: whose it is, whom it hurts, the parts of
/// the damage (medium, small), how far (full, medium, small).
struct Area {
    owner: u32,
    allowed: u32,
    parts: [u32; 2],
    far: [u32; 3],
}
const OF_SPLASH: Area = Area { owner: 0xAC, allowed: 0xB0, parts: [0xB4, 0xBC], far: [0xC4, 0xCC, 0xD4] };
const OF_ARTILLERY: Area = Area { owner: 0x90, allowed: 0xA0, parts: [0xA4, 0xAC], far: [0xB4, 0xBC, 0xC4] };

/// Its methods, a widget's: its class, gone at once, its mover, its owner's
/// number; its model (the file, 1), an animation's kind begun and one after
/// it (the kind, 0, 0; how long it lasts on the FPU), where it is, its death,
/// its target's place (0: it isn't followed).
const M_CLASS: u32 = 0x1C;
const M_GONE: u32 = 0x5C;
const M_MOVER: u32 = 0xB8;
const M_OWNER: u32 = 0xEC;
const M_MODEL: u32 = 0x88;
const M_ANIMATION: u32 = 0x8C;
const M_NEXT_ANIMATION: u32 = 0x90;
const M_PLACE: u32 = 0xA0;
const M_DIE: u32 = 0xA8;
const M_FOLLOWED: u32 = 0xC4;
/// Where a missile aims at a widget: how high the widget is (a point, -1,
/// 0, 0; on the FPU), what's added to it (where to).
const M_HIGH: u32 = 0xE4;
const M_AIM: u32 = 0x118;

/// An agent made by its class: the class's hash, its row, what it's made of,
/// it made.
const HASH: u32 = 0x6F4C_8520;
const CLASSES: u32 = 0x6FAB_7368;
const ROW: u32 = 0x6F00_1EC0;
const MAKING: u32 = 0x6F47_2C20;
const MAKE: u32 = 0x6F48_AB80;
/// A missile made of a record (thiscall), the record's size, its places:
/// where from, its facing, scale, colour, blend (none), its sprite's kind,
/// its look's team.
const INIT: u32 = 0x6F2C_3C40;
const RECORD: u32 = 0xA0;
mod record {
    pub const FACING: u32 = 0xC;
    pub const SCALE: u32 = 0x10;
    pub const TINT: u32 = 0x14;
    pub const BLEND: u32 = 0x1C;
    pub const SPRITE: u32 = 0x20;
}
const NO_BLEND: u32 = 0x6F92_ED98;
/// Its source, its target set (thiscall: the widget, 0 none), an
/// artillery's.
const SET_SOURCE: u32 = 0x6F2C_2AC0;
const SET_TARGET: u32 = 0x6F2C_1B50;
const SET_ARTILLERY_TARGET: u32 = 0x6F2C_29F0;
/// It flies (thiscall: from what height, where to, the target's place or 0).
const FLY: u32 = 0x6F2B_CC50;
/// Its sprite's place, axes given by a function (fastcall: the sprite, which
/// of them; the function, whose, 0): the missile's own two.
const PLACED_BY: u32 = 0x6F4E_86C0;
const TURNED_BY: u32 = 0x6F4E_86E0;
const ITS_PLACE: u32 = 0x6F2B_B4A0;
const ITS_AXES: u32 = 0x6F2B_CCE0;
/// Its flight (thiscall, all of `FLIGHT`): put at a point, its row of the
/// flight itself (0 none; the height it stands at, in 32nds, in it), whether
/// it flies, where it's going (where to, how long ago: a direction), kept
/// off the map's paths (1).
const PUT: u32 = 0x6F47_A560;
const ROW_OF_FLIGHT: u32 = 0x6F47_A540;
const STANDS_AT: u32 = 0x4C;
const FLIES: u32 = 0x6F47_A840;
const GOES: u32 = 0x6F47_A8A0;
const A_MOMENT_AGO: u32 = 0x6F92_ED04;
const OFF_PATHS: u32 = 0x6F47_A990;
const STOP: u32 = 0x6F47_A860;
/// Who its end is told by (a method of its flight), one that's told no more
/// (thiscall: who).
const M_TELLS: u32 = 0x14;
const NOT_TOLD: u32 = 0x6F47_1AD0;
/// The end that's to come forgotten (fastcall: the row of the flight): it
/// flies no more, and nothing's told of it.
const NO_END: u32 = 0x6F4A_A510;
/// A mover's place (thiscall: where to), the ground's height (fastcall: -1,
/// 0; a point, 0; on the FPU).
const POSITION: u32 = 0x6F47_43A0;
const GROUND: u32 = 0x6F01_26F0;
/// Missiles launched (thiscall: the record, where to; along the ground four),
/// one's hit (fastcall): its own then (`CMissile`'s, `CArtillery`'s, thiscall).
const LAUNCH: u32 = 0x6F2C_3CF0;
const LAUNCH_PATH: u32 = 0x6F2C_3E90;
const HIT: u32 = 0x6F2B_B570;
const MISSILE_HIT: u32 = 0x6F2B_ECB0;
const ARTILLERY_HIT: u32 = 0x6F2B_E2D0;

/// A sprite's: its methods (as `reforged_effects` has them), its scale,
/// colour, speed, its flags (its layers: 7 shown), its model's file; its
/// animation by its number (fastcall: which; 0; on the FPU).
const M_COLORS: u32 = 0x14;
const M_AXES: u32 = 0x18;
const M_SCALE: u32 = 0x24;
const M_SPEED: u32 = 0x28;
const S_SCALE: u32 = 0xE8;
const S_COLOR: u32 = 0x148;
const S_SPEED: u32 = 0x190;
const S_FLAGS: u32 = 0x28;
const S_INSTANCE: u32 = 0x20;
const S_MODEL: u32 = 0x30;
const M_FILE: u32 = 0x14;
const SHOWN: u32 = 7;
const LAYERS: u32 = 0x6F4D_3200;
const SET_COLOR: u32 = 0x6F4D_3220;
const ANIMATE_BY_NUMBER: u32 = 0x6F4D_7C00;
const PLAYER_COLOR: u32 = 0x6F26_B890;

/// The script's state, an object of a handle, a handle of an object
/// (`reforged_damage`'s); what's answered by GetFilter..., GetEnum...
/// (thiscall: which), given and taken back; a filter by its handle
/// (fastcall), whether it lets through; a `code`'s own (thiscall), run
/// (thiscall: two results' places, 1, 0, 0), its thread's end.
const SCRIPT_STATE: u32 = 0x6F3A_8060;
const GAME: u32 = 0x6FAB_65F4;
const OF_HANDLE: u32 = 0x6F42_8050;
const HANDLE_OF: u32 = 0x6F43_0C80;
const ANSWER: u32 = 0x6F42_80B0;
const PUSH: u32 = 0x6F43_0DB0;
const POP: u32 = 0x6F42_DEE0;
const ENUM: u32 = 13;
const FILTER: u32 = 14;
const FILTER_OF: u32 = 0x6F3B_D950;
const M_LETS: u32 = 0x78;
const OF_CODE: u32 = 0x6F43_09A0;
const RUN: u32 = 0x6F3B_A890;
const END_THREAD: u32 = 0x6F45_3C50;
/// A hashtable by its handle (fastcall), the hashtables, a handle put in one
/// (thiscall: its number, the two keys, the handle, 1), taken.
const TABLE_OF: u32 = 0x6F3B_ED90;
const TABLES: u32 = 0x6F3A_F140;
const TABLE_NUMBER: u32 = 0x24;
const TABLE_PUT: u32 = 0x6F40_5170;
const TABLE_GET: u32 = 0x6F40_52A0;
const TABLE_PUT_TEXT: u32 = 0x6F40_51A0;
const TABLE_GET_TEXT: u32 = 0x6F40_5270;
/// All the agents: how many rows, the rows (-2 one in use, the agent).
const AGENTS: u32 = 0x6FAB_7788;
/// The game's natives: a location made, its place; a rect's sides.
const N_LOCATION: u32 = 0x6F3D_03B0;
const N_PLACE: [u32; 2] = [0x6F3C_0E10, 0x6F3C_0E30];
const N_SIDES: [u32; 4] = [0x6F3C_1940, 0x6F3C_1960, 0x6F3C_1980, 0x6F3C_19A0];
const EVENT_DATA: u32 = 0x6F3C_1D60;

type Id = (u32, u32);
const NONE: Id = (u32::MAX, u32::MAX);

/// What's kept of a projectile.
#[derive(Clone, PartialEq, Debug)]
struct Own {
    /// The script made it; it isn't launched yet; it was killed.
    made: bool,
    stands: bool,
    dead: bool,
    /// Yaw, pitch (up), roll, in degrees, while it stands; its size by its
    /// own axes.
    turn: [f32; 3],
    size: [f32; 3],
    /// Where it goes with no target.
    to: [f32; 3],
    /// The ability the script said it's of.
    ability: Id,
    /// A plain missile's target (the game has no place for it).
    target: Id,
}

impl Default for Own {
    fn default() -> Self {
        Own { made: false, stands: false, dead: false, turn: [0.0; 3], size: [1.0; 3], to: [0.0; 3], ability: NONE, target: NONE }
    }
}

impl Own {
    /// Its axes in the world, one after another.
    fn axes(&self) -> [f32; 9] {
        let [yaw, pitch, roll] = self.turn;
        super::reforged_effects::axes([yaw, -pitch, roll].map(f32::to_radians), self.size)
    }
}

/// An event told, or kept for an action that waits: whose data it is, the
/// projectile, its source, its target.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Event {
    data: Id,
    projectile: Id,
    source: Id,
    target: Id,
}

#[derive(Default)]
struct Kept {
    of: BTreeMap<Id, Own>,
    /// The events told now (the last the one in all others), those after.
    now: Vec<Event>,
    after: Vec<Event>,
    /// Those whose hit is being told.
    hitting: Vec<Id>,
    /// Those launched again by it.
    again: Vec<Id>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
/// A map uses projectiles (its launches are followed), it hears their
/// events.
static USED: AtomicU32 = AtomicU32::new(0);
const SEEN: u32 = 1;
const HEARD: u32 = 2;
static LAUNCHES: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());
static HITS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());
/// The copies of the game's functions that tell: a unit's launch, hit, a
/// player's.
static TELLS: Mutex<Option<[u32; 4]>> = Mutex::new(None);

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

fn fast(cpu: &mut dyn Cpu, f: u32, this: u32, args: &[u32]) -> u32 {
    hook::call_fast(cpu, f, this, 0, args)
}

/// Room of the guest's for `f`, zeros, freed after.
fn room<R>(words: u32, f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(words * 4);
    (0..words).for_each(|i| wr(at + i * 4, 0));
    let r = f(at);
    heap::free(at);
    r
}

/// A function that leaves a real on the FPU, of up to four words on the
/// stack.
fn on_fpu(cpu: &mut dyn Cpu, f: u32, ecx: u32, edx: u32, args: [u32; 4]) -> f32 {
    static STUB: AtomicU32 = AtomicU32::new(0);
    let mut stub = STUB.load(Ordering::Relaxed);
    if stub == 0 {
        // (f, ecx, edx, where to, a, b, c, d): push d, c, b, a; edx, ecx;
        // call f; fstp [where to]. ESP is put back from EBP.
        let Ok(page) = mem::map(0, 0x1000, true) else { return 0.0 };
        let code = [
            0x55, 0x89, 0xE5, 0xFF, 0x75, 0x24, 0xFF, 0x75, 0x20, 0xFF, 0x75, 0x1C, 0xFF, 0x75, 0x18, 0x8B, 0x55, 0x10, 0x8B, 0x4D, 0x0C, 0xFF, 0x55, 0x08, 0x8B, 0x45, 0x14, 0xD9, 0x18, 0x89, 0xEC,
            0x5D, 0xC3,
        ];
        unsafe { mem::write(page, &code) };
        STUB.store(page, Ordering::Relaxed);
        stub = page;
    }
    room(1, |out| {
        cpu.call(stub, &[f, ecx, edx, out, args[0], args[1], args[2], args[3]]);
        real(out)
    })
}

fn state(cpu: &mut dyn Cpu) -> u32 {
    fast(cpu, SCRIPT_STATE, rd(GAME), &[])
}

fn is(cpu: &mut dyn Cpu, class: u32, base: u32) -> bool {
    class == base || hook::call_fast(cpu, IS_CLASS, class, base, &[]) != 0
}

fn class_of(cpu: &mut dyn Cpu, object: u32) -> u32 {
    method(cpu, object, M_CLASS, &[])
}

fn is_a(cpu: &mut dyn Cpu, object: u32, base: u32) -> bool {
    let class = class_of(cpu, object);
    is(cpu, class, base)
}

/// The object of a handle, of a class, not one gone.
fn object(cpu: &mut dyn Cpu, handle: u32, base: u32) -> Option<u32> {
    if handle == 0 {
        return None;
    }
    let state = state(cpu);
    let o = Some(fast(cpu, OF_HANDLE, state, &[handle])).filter(|o| *o != 0)?;
    agent(cpu, id_of(o))?;
    is_a(cpu, o, base).then_some(o)
}

fn handle(cpu: &mut dyn Cpu, object: Option<u32>) -> u64 {
    let Some(o) = object else { return 0 };
    let state = state(cpu);
    fast(cpu, HANDLE_OF, state, &[o, 0]) as u64
}

fn argument(c: &mut Call, n: u32, base: u32) -> Option<u32> {
    let h = c.arg(n);
    object(c.cpu, h, base)
}

/// A native's first argument.
pub(super) fn projectile(c: &mut Call) -> Option<u32> {
    argument(c, 0, ANY)
}

/// A native's real, None for one that's no number.
fn number(c: &mut Call, n: u32) -> Option<f32> {
    let at = c.arg(n);
    Some(real(at)).filter(|v| v.is_finite())
}

fn numbers<const N: usize>(c: &mut Call, from: u32) -> Option<[f32; N]> {
    let mut all = [0.0; N];
    for (v, i) in all.iter_mut().zip(from..) {
        *v = number(c, i)?;
    }
    Some(all)
}

fn give(v: f32) -> u64 {
    v.to_bits() as u64
}

/// What's kept of it changed; those gone let go first, now and then.
fn change(cpu: &mut dyn Cpu, p: Id, f: impl FnOnce(&mut Own)) {
    let many: Vec<Id> = kept(|k| if !k.of.contains_key(&p) && k.of.len() % 256 == 255 { k.of.keys().copied().collect() } else { Vec::new() });
    for id in many {
        if agent(cpu, id).is_none() {
            kept(|k| k.of.remove(&id));
        }
    }
    kept(|k| f(k.of.entry(p).or_default()));
}

fn own(p: u32) -> Option<Own> {
    kept(|k| k.of.get(&id_of(p)).cloned())
}

/// The map uses projectiles from here on.
fn used(bit: u32) {
    if USED.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
        switch();
    }
}

fn switch() {
    let used = USED.load(Ordering::Relaxed);
    LAUNCHES.lock().unwrap().iter().for_each(|s| hook::set_switch(s, used != 0));
    HITS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, used != 0));
}

/// A trigger of theirs is registered (`reforged_damage`).
pub(super) fn hear() {
    used(SEEN | HEARD);
}

// Its place, its flight.

fn along_ground(cpu: &mut dyn Cpu, p: u32) -> bool {
    is_a(cpu, p, PATH)
}

fn flies(cpu: &mut dyn Cpu, p: u32) -> bool {
    !along_ground(cpu, p) && fast(cpu, FLIES, p + FLIGHT, &[]) != 0
}

fn alive(cpu: &mut dyn Cpu, p: u32) -> bool {
    let own = own(p).unwrap_or_default();
    !own.dead && (own.stands || kept(|k| k.hitting.contains(&id_of(p))) || along_ground(cpu, p) || flies(cpu, p))
}

fn place_of(cpu: &mut dyn Cpu, p: u32) -> [f32; 3] {
    room(3, |at| {
        method(cpu, p, M_PLACE, &[at]);
        [real(at), real(at + 4), real(at + 8)]
    })
}

pub(super) fn position_of(cpu: &mut dyn Cpu, widget: u32) -> [f32; 3] {
    let mover = method_of(cpu, widget, M_MOVER);
    room(3, |at| {
        fast(cpu, POSITION, mover, &[at]);
        [real(at), real(at + 4), real(at + 8)]
    })
}

fn method_of(cpu: &mut dyn Cpu, object: u32, m: u32) -> u32 {
    method(cpu, object, m, &[])
}

fn ground(cpu: &mut dyn Cpu, x: f32, y: f32) -> f32 {
    on_fpu(cpu, GROUND, u32::MAX, 0, [x.to_bits(), y.to_bits(), 0, 0])
}

/// Where a missile goes to hit a widget, as an attack's does.
fn aim(cpu: &mut dyn Cpu, widget: u32) -> [f32; 3] {
    let [x, y, _] = position_of(cpu, widget);
    let z = room(2, |at| {
        wr(at, x.to_bits());
        wr(at + 4, y.to_bits());
        let high = on_fpu(cpu, rd(rd(widget) + M_HIGH), widget, 0, [at, u32::MAX, 0, 0]);
        method(cpu, widget, M_AIM, &[at]);
        high + real(at)
    });
    [x, y, z]
}

/// Where its target is kept, of the class it is.
fn target_at(cpu: &mut dyn Cpu, p: u32) -> Option<u32> {
    let class = class_of(cpu, p);
    if is(cpu, class, MISSILE) {
        Some(TARGET)
    } else if is(cpu, class, ARTILLERY) {
        Some(ARTILLERY_TARGET)
    } else {
        None
    }
}

fn target(cpu: &mut dyn Cpu, p: u32) -> Option<u32> {
    match target_at(cpu, p) {
        Some(at) => {
            let t = referred(cpu, p + at)?;
            agent(cpu, id_of(t))
        }
        None => own(p).and_then(|o| agent(cpu, o.target)),
    }
}

fn source(cpu: &mut dyn Cpu, p: u32) -> Option<u32> {
    let s = referred(cpu, p + SOURCE)?;
    agent(cpu, id_of(s))
}

fn aimed(cpu: &mut dyn Cpu, p: u32, at: Option<u32>) {
    match target_at(cpu, p) {
        Some(place) => {
            // The game's own leaves a target taken away where it was.
            let set = if place == TARGET { SET_TARGET } else { SET_ARTILLERY_TARGET };
            fast(cpu, set, p, &[at.unwrap_or(0)]);
            if at.is_none() {
                wr(p + place, u32::MAX);
                wr(p + place + 4, u32::MAX);
            }
        }
        None => change(cpu, id_of(p), |o| o.target = at.map_or(NONE, id_of)),
    }
}

/// Its flight's end is no arrival: every flight begun is told of apart, and
/// one stopped ends too.
fn hushed(cpu: &mut dyn Cpu, p: u32) {
    let by = method_of(cpu, p + FLIGHT, M_TELLS);
    if by != 0 {
        fast(cpu, NOT_TOLD, by, &[p]);
    }
}

/// It flies from where it is, from the height `z`, to its target or its
/// place; false: the game's own, of which where it goes isn't known.
fn fly(cpu: &mut dyn Cpu, p: u32, z: f32) -> bool {
    let at = target(cpu, p);
    let to = match at {
        Some(t) => aim(cpu, t),
        None => match own(p) {
            Some(o) => o.to,
            None => return false,
        },
    };
    // One begun over another would tell of the other's end as its own.
    hushed(cpu, p);
    let row = fast(cpu, ROW_OF_FLIGHT, p + FLIGHT, &[]);
    if row != 0 {
        fast(cpu, NO_END, row, &[]);
    }
    let followed = if at.is_some() { method_of(cpu, p, M_FOLLOWED) } else { 0 };
    room(4, |r| {
        wr(r, z.to_bits());
        to.iter().zip(1..).for_each(|(v, i)| wr(r + i * 4, v.to_bits()));
        fast(cpu, FLY, p, &[r, r + 4, followed]);
    });
    looks_ahead(cpu, p);
    true
}

fn looks_ahead(cpu: &mut dyn Cpu, p: u32) {
    let s = rd(p + SPRITE);
    if s != 0 {
        hook::call_fast(cpu, TURNED_BY, s, 4, &[ITS_AXES, p, 0]);
    }
}

/// What a flight goes by changed: it flies on by that.
fn again(cpu: &mut dyn Cpu, p: u32) {
    if flies(cpu, p) {
        let z = place_of(cpu, p)[2];
        fly(cpu, p, z);
    }
}

fn put(cpu: &mut dyn Cpu, p: u32, [x, y, z]: [f32; 3]) {
    if along_ground(cpu, p) {
        return;
    }
    let flies = flies(cpu, p);
    room(3, |at| {
        [x, y, z].iter().zip(0..).for_each(|(v, i)| wr(at + i * 4, v.to_bits()));
        fast(cpu, PUT, p + FLIGHT, &[at]);
    });
    if flies {
        fly(cpu, p, z);
    } else {
        stand_at(cpu, p, z);
    }
}

fn stand_at(cpu: &mut dyn Cpu, p: u32, z: f32) {
    let row = fast(cpu, ROW_OF_FLIGHT, p + FLIGHT, &[]);
    if row != 0 {
        wr(row + STANDS_AT, (z / 32.0).to_bits());
    }
}

/// How it's turned, in degrees: by where it flies, or as it was set.
fn turn(cpu: &mut dyn Cpu, p: u32) -> [f32; 3] {
    if !flies(cpu, p) {
        return own(p).map_or([0.0; 3], |o| o.turn);
    }
    let [x, y, z] = room(4, |at| {
        wr(at + 12, (-real(A_MOMENT_AGO)).to_bits());
        fast(cpu, GOES, p + FLIGHT, &[at, at + 12]);
        [real(at), real(at + 4), real(at + 8)]
    });
    turned(x, y, z)
}

/// A direction's yaw and pitch. (The game's own arctangent: every player's
/// the same.)
fn turned(x: f32, y: f32, z: f32) -> [f32; 3] {
    let angle = |a: f32, b: f32| if a == 0.0 && b >= 0.0 { 0.0 } else { round(f32::from_bits(softmath::atan2(a.to_bits(), b.to_bits(), false, false)) * (180.0 / std::f32::consts::PI)) };
    [angle(y, x), angle(z, (x * x + y * y).sqrt()), 0.0]
}

/// 0 to 360.
fn round(degrees: f32) -> f32 {
    let r = degrees % 360.0;
    let r = if r < 0.0 { r + 360.0 } else { r };
    if r >= 360.0 { 0.0 } else { r }
}

// Made, gone.

/// What the game knows of a class, 0 of none (the game's own functions crash
/// on one it doesn't know).
fn row_of(cpu: &mut dyn Cpu, class: u32) -> u32 {
    with_word(class, |at| {
        let hash = fast(cpu, HASH, at, &[]);
        fast(cpu, ROW, rd(CLASSES) + 0xC, &[hash, at])
    })
}

fn make(cpu: &mut dyn Cpu, class: u32, at: [f32; 3], facing: f32) -> Option<u32> {
    // One that flies.
    let row = row_of(cpu, class);
    if row == 0 || !is(cpu, class, BULLET) || is(cpu, class, PATH) {
        return None;
    }
    used(SEEN);
    let p = room(16, |of| {
        hook::call_fast(cpu, MAKING, of, class, &[rd(row + 0x70)]);
        wr(of + 0x28, u32::MAX);
        let a = hook::call_fast(cpu, MAKE, of, 1, &[1]);
        if a == 0 { 0 } else { rd(a + 0x54) }
    });
    if p == 0 {
        return None;
    }
    room(RECORD / 4, |r| {
        at.iter().zip(0..).for_each(|(v, i)| wr(r + i * 4, v.to_bits()));
        wr(r + record::FACING, facing.to_radians().to_bits());
        wr(r + record::SCALE, 1.0f32.to_bits());
        wr(r + record::TINT, u32::MAX);
        wr(r + record::BLEND, (rd(NO_BLEND) as i32 as f32).to_bits());
        wr(r + record::SPRITE, 1);
        fast(cpu, INIT, p, &[r]);
    });
    fast(cpu, OFF_PATHS, p + FLIGHT, &[1]);
    change(cpu, id_of(p), |o| {
        o.made = true;
        o.stands = true;
        o.turn = [round(facing), 0.0, 0.0];
    });
    set_model(cpu, p, "");
    put(cpu, p, at);
    dress(cpu, p);
    if let Some(a) = area(cpu, p) {
        wr(p + a.owner, u32::MAX);
        wr(p + a.allowed, ANYTHING);
    }
    Some(p)
}

/// Whom a splash hurts, unless a unit's data say: the ground's, the air's,
/// structures, wards, trees.
const ANYTHING: u32 = 0x2 | 0x4 | 0x8 | 0x10 | 0x40;

/// Killed: it dies as one that hit, with no hit.
fn kill(cpu: &mut dyn Cpu, p: u32) {
    if !alive(cpu, p) {
        return;
    }
    aimed(cpu, p, None);
    DAMAGES.iter().for_each(|&d| set_real(cpu, p + d, 0.0));
    change(cpu, id_of(p), |o| {
        o.dead = true;
        o.stands = false;
    });
    if !along_ground(cpu, p) {
        hushed(cpu, p);
    }
    method(cpu, p, M_DIE, &[]);
}

fn remove(cpu: &mut dyn Cpu, p: u32) {
    aimed(cpu, p, None);
    if !along_ground(cpu, p) {
        hushed(cpu, p);
        fast(cpu, STOP, p + FLIGHT, &[]);
    }
    fast(cpu, SET_SOURCE, p, &[0]);
    change(cpu, id_of(p), |o| o.dead = true);
    method(cpu, p, M_GONE, &[]);
}

/// Its flight begun by the script.
fn launch(cpu: &mut dyn Cpu, p: u32, at: Option<u32>, to: Option<[f32; 3]>) {
    if along_ground(cpu, p) || !alive(cpu, p) {
        return;
    }
    if at.is_some() || to.is_some() {
        aimed(cpu, p, at);
    }
    change(cpu, id_of(p), |o| {
        o.stands = false;
        if let Some(to) = to {
            o.to = to;
        }
    });
    let z = place_of(cpu, p)[2];
    fly(cpu, p, z);
    kept(|k| {
        if k.hitting.contains(&id_of(p)) {
            k.again.push(id_of(p));
        }
    });
    tell(cpu, p, 0);
}

// Its numbers.

fn set_real(cpu: &mut dyn Cpu, at: u32, v: f32) {
    with_word(v.to_bits(), |w| method(cpu, at, 0, &[w, 1]));
}

/// Where its area's numbers are, one that has any.
fn area(cpu: &mut dyn Cpu, p: u32) -> Option<&'static Area> {
    let class = class_of(cpu, p);
    if is(cpu, class, ARTILLERY) {
        Some(&OF_ARTILLERY)
    } else if is(cpu, class, SPLASH) {
        Some(&OF_SPLASH)
    } else {
        None
    }
}

fn set_source(cpu: &mut dyn Cpu, p: u32, unit: Option<u32>) {
    fast(cpu, SET_SOURCE, p, &[unit.unwrap_or(0)]);
    if unit.is_none() {
        wr(p + SOURCE, u32::MAX);
        wr(p + SOURCE + 4, u32::MAX);
    }
    wr(p + FLAGS, rd(p + FLAGS) & !SOURCE_GONE);
    if let Some(a) = area(cpu, p) {
        let owner = unit.map_or(u32::MAX, |u| method_of(cpu, u, M_OWNER));
        wr(p + a.owner, owner);
    }
}

fn set_flags(p: u32, flags: u32) {
    wr(p + DAMAGE_FLAGS, flags);
    let of = rd(p + FLAGS) & !ATTACKS;
    wr(p + FLAGS, if flags & damage::IS_ATTACK != 0 { of | ATTACKS } else { of });
}

// Its look.

fn sprite(p: u32) -> Option<u32> {
    Some(rd(p + SPRITE)).filter(|&s| s != 0)
}

/// Its axes given to its sprite while it stands (in flight the game's own).
fn dress(cpu: &mut dyn Cpu, p: u32) {
    let (Some(o), Some(s)) = (own(p).filter(|o| o.stands), sprite(p)) else { return };
    room(9, |at| {
        o.axes().iter().zip(0..).for_each(|(v, i)| wr(at + i * 4, v.to_bits()));
        method(cpu, s, M_AXES, &[at]);
    });
}

fn set_model(cpu: &mut dyn Cpu, p: u32, file: &str) {
    let text = super::frames::guest_cstr(file);
    method(cpu, p, M_MODEL, &[text, 1]);
    heap::free(text);
    let Some(s) = sprite(p) else { return };
    // Its birth, then it flies.
    for (m, kind) in [(M_ANIMATION, 0), (M_NEXT_ANIMATION, 4)] {
        on_fpu(cpu, rd(rd(p) + m), p, 0, [kind, 0, 0, 0]);
    }
    let color = rd(s + S_COLOR);
    hook::call_fast(cpu, SET_COLOR, s, 1, &[color]);
    dress(cpu, p);
}

fn model(p: u32) -> String {
    let file = |s: u32| Some(rd(s + S_MODEL)).filter(|m| *m != 0 && rd(s + S_INSTANCE) != 0).map(|m| rd(m + M_FILE)).filter(|f| *f != 0);
    sprite(p).and_then(file).map_or(String::new(), |f| String::from_utf8_lossy(&unsafe { mem::read_bytes(f) }).into_owned())
}

fn set_player_color(cpu: &mut dyn Cpu, p: u32, color: u32) {
    fast(cpu, PLAYER_COLOR, p, &[u32::MAX, color]);
}

fn set_color(cpu: &mut dyn Cpu, p: u32, color: u32) {
    if let Some(s) = sprite(p) {
        hook::call_fast(cpu, SET_COLOR, s, 1, &[color]);
        method(cpu, s, M_COLORS, &[]);
    }
}

// The events.

/// `what` (0 launched, 1 hit) told to its source's triggers, the player's
/// first, as UjAPI has them. One with no source is nobody's.
fn tell(cpu: &mut dyn Cpu, p: u32, what: usize) {
    if USED.load(Ordering::Relaxed) & HEARD == 0 {
        return;
    }
    let (Some(tells), Some(unit)) = (*TELLS.lock().unwrap(), source(cpu, p)) else { return };
    let target = target(cpu, p);
    let event = Event { data: NONE, projectile: id_of(p), source: id_of(unit), target: target.map_or(NONE, id_of) };
    let all = [p, unit, target.unwrap_or(0)];
    all.iter().for_each(|&o| damage::keep(o));
    TELLING.lock().unwrap().push(event);
    let owner = fast(cpu, damage::OWNER_OF, unit, &[]);
    if owner != 0 {
        fast(cpu, tells[2 + what], owner, &[unit, unit]);
    }
    room(1, |none| fast(cpu, tells[what], unit, &[none, unit]));
    TELLING.lock().unwrap().pop();
    all.iter().for_each(|&o| damage::let_go(cpu, o));
}

/// What the copies being called tell of.
static TELLING: Mutex<Vec<Event>> = Mutex::new(Vec::new());

/// A copy's call that tells the triggers by `original`: the event's the
/// natives' meanwhile, and after, for an action that waits.
fn told(c: &mut Call, original: u32) -> u64 {
    let [event, data, ..] = c.args();
    let who = c.ecx;
    let of = TELLING.lock().unwrap().last().copied();
    let Some(mut of) = of else { return fast(c.cpu, original, who, &[event, data]) as u64 };
    of.data = id_of(data);
    let references = rd(data + 4);
    kept(|k| k.now.push(of));
    let r = fast(c.cpu, original, who, &[event, data]);
    kept(|k| k.now.pop());
    if rd(data + 4) > references {
        let all = kept(|k| k.after.clone());
        let left: Vec<Event> = all.into_iter().filter(|e| e.data != of.data && agent(c.cpu, e.data).is_some()).collect();
        kept(|k| {
            k.after = left;
            k.after.push(of);
        });
    }
    r as u64
}

/// The event whose action or condition runs, if it's a projectile's.
fn event(cpu: &mut dyn Cpu) -> Option<Event> {
    let id = cpu.call(damage::event_id(), &[]);
    if !damage::PROJECTILES.contains(&id) {
        return None;
    }
    let data = Some(cpu.call(EVENT_DATA, &[])).filter(|d| *d != 0)?;
    let data = id_of(data);
    kept(|k| k.now.iter().rev().chain(&k.after).find(|e| e.data == data).copied())
}

fn on_launch(c: &mut Call, original: u32, words: u32) -> u64 {
    let args: Vec<u32> = (0..words).map(|i| c.arg(i)).collect();
    let p = c.ecx;
    let r = fast(c.cpu, original, p, &args);
    // (Where it goes, for one moved in flight.)
    if words == 2 && target(c.cpu, p).is_none() {
        let to = [0, 4, 8].map(|i| real(args[1] + i));
        change(c.cpu, id_of(p), |o| o.to = to);
    }
    tell(c.cpu, p, 0);
    r as u64
}

fn on_hit(c: &mut Call, original: u32) -> u64 {
    let p = c.ecx;
    let id = id_of(p);
    let made = own(p).is_some_and(|o| o.made);
    damage::keep(p);
    kept(|k| k.hitting.push(id));
    tell(c.cpu, p, 1);
    kept(|k| k.hitting.pop());
    let stopped = kept(|k| std::mem::take(&mut k.again).contains(&id)) || agent(c.cpu, id).is_none() || own(p).is_some_and(|o| o.dead);
    let r = if stopped {
        0
    } else {
        // What a spell's own does is of its ability's data, which one the
        // script made has none of.
        let class = class_of(c.cpu, p);
        let hit = if !made || [BULLET, MISSILE, SPLASH, ARTILLERY].contains(&class) {
            original
        } else if is(c.cpu, class, MISSILE) {
            MISSILE_HIT
        } else if is(c.cpu, class, ARTILLERY) {
            ARTILLERY_HIT
        } else {
            original
        };
        let r = fast(c.cpu, hit, p, &[]);
        // (A plain one's hit is nothing at all, not its end either.)
        if made && target_at(c.cpu, p).is_none() {
            kill(c.cpu, p);
        }
        r
    };
    damage::let_go(c.cpu, p);
    r as u64
}

// The natives: made, launched, gone.

fn create(c: &mut Call) -> u64 {
    let Some([x, y, z, facing]) = numbers(c, 1) else { return 0 };
    let class = c.arg(0);
    let p = make(c.cpu, class, [x, y, z], facing);
    handle(c.cpu, p)
}

/// What its hit does, whose it is, its flight's numbers.
fn copy_stats(cpu: &mut dyn Cpu, to: u32, from: u32) {
    let of = source(cpu, from);
    set_source(cpu, to, of);
    set_flags(to, rd(from + DAMAGE_FLAGS));
    for at in [TYPES[0], TYPES[1], WEAPON, ATTACK] {
        wr(to + at, rd(from + at));
    }
    for at in [DAMAGES[0], DAMAGES[1], SPEED, ARC] {
        set_real(cpu, to + at, real(from + at + 4));
    }
    if let (Some(a), Some(b)) = (area(cpu, to), area(cpu, from)) {
        wr(to + a.allowed, rd(from + b.allowed));
        for (a, b) in a.parts.iter().chain(&a.far).zip(b.parts.iter().chain(&b.far)) {
            set_real(cpu, to + a, real(from + b + 4));
        }
    }
    let ability = ability_of(cpu, from);
    change(cpu, id_of(to), |o| o.ability = ability);
    again(cpu, to);
}

fn copy(c: &mut Call) -> u64 {
    let Some(p) = projectile(c) else { return 0 };
    let at = place_of(c.cpu, p);
    let [yaw, pitch, roll] = turn(c.cpu, p);
    let class = class_of(c.cpu, p);
    let Some(q) = make(c.cpu, class, at, yaw) else { return 0 };
    copy_stats(c.cpu, q, p);
    let size = own(p).map_or([1.0; 3], |o| o.size);
    change(c.cpu, id_of(q), |o| {
        o.turn = [yaw, pitch, roll];
        o.size = size;
    });
    let file = model(p);
    if !file.is_empty() {
        set_model(c.cpu, q, &file);
    }
    set_player_color(c.cpu, q, rd(p + COLOR) & 0xFF);
    if let (Some(a), Some(b)) = (sprite(p), sprite(q)) {
        method(c.cpu, b, M_SCALE, &[rd(a + S_SCALE)]);
        method(c.cpu, b, M_SPEED, &[rd(a + S_SPEED)]);
        set_color(c.cpu, q, rd(a + S_COLOR));
        show(c.cpu, b, rd(a + S_FLAGS) & SHOWN == SHOWN);
    }
    dress(c.cpu, q);
    handle(c.cpu, Some(q))
}

fn copy_stats_of(c: &mut Call) -> u64 {
    if let (Some(to), Some(from)) = (projectile(c), argument(c, 1, ANY)) {
        copy_stats(c.cpu, to, from);
    }
    0
}

/// As the unit's attack has it: the damage the most it does with no bonus,
/// what's shown of it.
fn set_unit_data(c: &mut Call) -> u64 {
    let (Some(p), Some(unit)) = (projectile(c), argument(c, 1, UNIT)) else { return 0 };
    let (handle, which) = (c.arg(1), c.arg(2));
    if which > 1 {
        return 0;
    }
    let cpu = &mut *c.cpu;
    let mut of = |code: &[u8; 4]| super::reforged_unit_fields::of_weapon(cpu, unit, handle, which, id(code));
    let most = (of(b"ua1b") as i32).wrapping_add((of(b"ua1d") as i32).wrapping_mul(of(b"ua1s") as i32));
    let (attack, weapon, speed, arc) = (of(b"ua1t"), of(b"ucs1"), of(b"ua1z"), of(b"uma1"));
    let numbers = [b"uhd1", b"uqd1", b"ua1f", b"ua1h", b"ua1q"].map(&mut of);
    let (allowed, file) = (of(b"ua1p"), of(b"ua1m"));
    let file = if file == 0 { String::new() } else { String::from_utf8_lossy(&unsafe { mem::read_bytes(file) }).into_owned() };
    set_source(c.cpu, p, Some(unit));
    set_real(c.cpu, p + DAMAGES[0], most as f32);
    wr(p + ATTACK, attack);
    wr(p + WEAPON, weapon);
    wr(p + TYPES[0], 1 << 4);
    set_flags(p, damage::IS_ATTACK);
    set_real(c.cpu, p + SPEED, f32::from_bits(speed));
    set_real(c.cpu, p + ARC, f32::from_bits(arc));
    if let Some(a) = area(c.cpu, p) {
        if allowed != 0 {
            wr(p + a.allowed, allowed);
        }
        for (at, v) in a.parts.iter().chain(&a.far).zip(numbers) {
            set_real(c.cpu, p + at, f32::from_bits(v));
        }
    }
    if !file.is_empty() {
        set_model(c.cpu, p, &file);
    }
    again(c.cpu, p);
    0
}

fn kill_it(c: &mut Call) -> u64 {
    if let Some(p) = projectile(c) {
        kill(c.cpu, p);
    }
    0
}

fn remove_it(c: &mut Call) -> u64 {
    if let Some(p) = projectile(c) {
        remove(c.cpu, p);
    }
    0
}

fn launch_it(c: &mut Call) -> u64 {
    if let Some(p) = projectile(c) {
        launch(c.cpu, p, None, None);
    }
    0
}

fn launch_target(c: &mut Call) -> u64 {
    if let (Some(p), Some(at)) = (projectile(c), argument(c, 1, WIDGET)) {
        launch(c.cpu, p, Some(at), None);
    }
    0
}

fn launch_at(c: &mut Call) -> u64 {
    if let (Some(p), Some(to)) = (projectile(c), numbers(c, 1)) {
        launch(c.cpu, p, None, Some(to));
    }
    0
}

fn type_id(c: &mut Call) -> u64 {
    projectile(c).map_or(0, |p| class_of(c.cpu, p)) as u64
}

/// PROJECTILE_TYPE_...
fn is_type(c: &mut Call) -> u64 {
    let Some(p) = projectile(c) else { return 0 };
    let class = class_of(c.cpu, p);
    (match c.arg(1) {
        0 => !is(c.cpu, class, MISSILE) && !is(c.cpu, class, ARTILLERY),
        1 => is(c.cpu, class, MISSILE),
        2 => is(c.cpu, class, ARTILLERY),
        4 => shown(p),
        5 => !alive(c.cpu, p),
        _ => false,
    }) as u64
}

fn convert_type(c: &mut Call) -> u64 {
    c.arg(0) as u64
}

fn is_alive(c: &mut Call) -> u64 {
    projectile(c).is_some_and(|p| alive(c.cpu, p)) as u64
}

fn shown(p: u32) -> bool {
    sprite(p).is_some_and(|s| rd(s + S_FLAGS) & SHOWN == SHOWN)
}

fn show(cpu: &mut dyn Cpu, sprite: u32, on: bool) {
    hook::call_fast(cpu, LAYERS, sprite, if on { SHOWN } else { 0xFFFF }, &[on as u32]);
}

fn is_visible(c: &mut Call) -> u64 {
    projectile(c).is_some_and(shown) as u64
}

fn set_visible(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(s) = projectile(c).and_then(sprite) {
        show(c.cpu, s, on);
    }
    0
}

// Its place.

fn place(c: &mut Call, axis: usize) -> u64 {
    projectile(c).map_or(0, |p| give(place_of(c.cpu, p)[axis]))
}

fn set_place(c: &mut Call, f: impl FnOnce(&mut dyn Cpu, &mut [f32; 3])) -> u64 {
    if let Some(p) = projectile(c) {
        let mut at = place_of(c.cpu, p);
        f(c.cpu, &mut at);
        put(c.cpu, p, at);
    }
    0
}

fn set_axis(c: &mut Call, axis: usize) -> u64 {
    let Some(v) = number(c, 1) else { return 0 };
    set_place(c, |_, at| at[axis] = v)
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
    set_axis(c, 0)
}

fn set_y(c: &mut Call) -> u64 {
    set_axis(c, 1)
}

fn set_z(c: &mut Call) -> u64 {
    set_axis(c, 2)
}

/// Over the ground.
fn height(c: &mut Call) -> u64 {
    let Some(p) = projectile(c) else { return 0 };
    let [x, y, z] = place_of(c.cpu, p);
    give(z - ground(c.cpu, x, y))
}

fn set_height(c: &mut Call) -> u64 {
    let Some(v) = number(c, 1) else { return 0 };
    set_place(c, |cpu, at| at[2] = ground(cpu, at[0], at[1]) + v)
}

/// Its height stays.
fn set_position(c: &mut Call) -> u64 {
    let Some([x, y]) = numbers(c, 1) else { return 0 };
    set_place(c, |_, at| (at[0], at[1]) = (x, y))
}

fn set_position_with_z(c: &mut Call) -> u64 {
    let Some(to) = numbers(c, 1) else { return 0 };
    set_place(c, |_, at| *at = to)
}

fn of_location(c: &mut Call, n: u32) -> Option<[f32; 2]> {
    let loc = Some(c.arg(n)).filter(|l| *l != 0)?;
    Some(N_PLACE.map(|n| f32::from_bits(c.cpu.call(n, &[loc]))))
}

fn location(cpu: &mut dyn Cpu, [x, y, _]: [f32; 3]) -> u64 {
    room(2, |at| {
        wr(at, x.to_bits());
        wr(at + 4, y.to_bits());
        cpu.call(N_LOCATION, &[at, at + 4]) as u64
    })
}

fn set_position_loc(c: &mut Call) -> u64 {
    let Some([x, y]) = of_location(c, 1) else { return 0 };
    set_place(c, |_, at| (at[0], at[1]) = (x, y))
}

fn position_loc(c: &mut Call) -> u64 {
    let Some(p) = projectile(c) else { return 0 };
    let at = place_of(c.cpu, p);
    location(c.cpu, at)
}

// Its look.

fn of_sprite(c: &mut Call, at: u32) -> u64 {
    projectile(c).and_then(sprite).map_or(0, |s| rd(s + at)) as u64
}

fn set_of_sprite(c: &mut Call, m: u32) -> u64 {
    if let (Some(s), Some(v)) = (projectile(c).and_then(sprite), number(c, 1)) {
        method(c.cpu, s, m, &[v.to_bits()]);
    }
    0
}

fn scale(c: &mut Call) -> u64 {
    of_sprite(c, S_SCALE)
}

fn set_scale(c: &mut Call) -> u64 {
    set_of_sprite(c, M_SCALE)
}

fn time_scale(c: &mut Call) -> u64 {
    of_sprite(c, S_SPEED)
}

fn set_time_scale(c: &mut Call) -> u64 {
    set_of_sprite(c, M_SPEED)
}

fn player_color(c: &mut Call) -> u64 {
    projectile(c).map_or(0, |p| rd(p + COLOR) & 0xFF) as u64
}

fn set_player_color_of(c: &mut Call) -> u64 {
    let color = c.arg(1);
    if let Some(p) = projectile(c).filter(|_| color < 16) {
        set_player_color(c.cpu, p, color);
    }
    0
}

/// ARGB.
fn color(c: &mut Call) -> u64 {
    of_sprite(c, S_COLOR)
}

fn set_color_of(c: &mut Call) -> u64 {
    let to = c.arg(1);
    if let Some(p) = projectile(c) {
        set_color(c.cpu, p, to);
    }
    0
}

fn set_alpha(c: &mut Call) -> u64 {
    let to = c.arg(1);
    if let Some(p) = projectile(c).filter(|_| to <= 255) {
        let now = sprite(p).map_or(0, |s| rd(s + S_COLOR));
        set_color(c.cpu, p, now & 0xFF_FFFF | to << 24);
    }
    0
}

fn set_vertex_color(c: &mut Call) -> u64 {
    let [r, g, b, a] = [1, 2, 3, 4].map(|n| c.arg(n));
    if let Some(p) = projectile(c).filter(|_| [r, g, b, a].iter().all(|v| *v <= 255)) {
        set_color(c.cpu, p, a << 24 | r << 16 | g << 8 | b);
    }
    0
}

fn size(c: &mut Call, axis: usize) -> u64 {
    projectile(c).map_or(0, |p| give(own(p).map_or(1.0, |o| o.size[axis])))
}

fn size_x(c: &mut Call) -> u64 {
    size(c, 0)
}

fn size_y(c: &mut Call) -> u64 {
    size(c, 1)
}

fn size_z(c: &mut Call) -> u64 {
    size(c, 2)
}

fn look(c: &mut Call, f: impl FnOnce(&mut Own)) -> u64 {
    if let Some(p) = projectile(c) {
        change(c.cpu, id_of(p), f);
        dress(c.cpu, p);
    }
    0
}

fn set_size(c: &mut Call) -> u64 {
    let Some(to) = numbers(c, 1) else { return 0 };
    look(c, |o| o.size = to)
}

/// Its turn stays, as an effect's.
fn reset_size(c: &mut Call) -> u64 {
    look(c, |o| o.size = [1.0; 3])
}

fn turn_of(c: &mut Call, axis: usize) -> u64 {
    projectile(c).map_or(0, |p| give(turn(c.cpu, p)[axis]))
}

fn set_turn(c: &mut Call, axis: usize) -> u64 {
    let Some(v) = number(c, 1) else { return 0 };
    look(c, |o| o.turn[axis] = round(v))
}

fn yaw(c: &mut Call) -> u64 {
    turn_of(c, 0)
}

fn pitch(c: &mut Call) -> u64 {
    turn_of(c, 1)
}

fn roll(c: &mut Call) -> u64 {
    turn_of(c, 2)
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
    let Some(to) = numbers(c, 1) else { return 0 };
    look(c, |o| o.turn = to.map(round))
}

/// The same with the angles given (`sprites`), its model.
pub(super) fn orient(c: &mut Call, to: [f32; 3]) {
    look(c, |o| o.turn = to.map(round));
}

pub(super) fn set_model_by(cpu: &mut dyn Cpu, key: &super::sprites::Key, file: &str) -> u64 {
    if let super::sprites::Key::Of(id) = key
        && let Some(p) = agent(cpu, *id)
    {
        set_model(cpu, p, file);
    }
    0
}

fn model_of(c: &mut Call) -> u64 {
    let file = projectile(c).map_or(String::new(), model);
    super::frames::give_string(c.cpu, &file)
}

fn set_model_of(c: &mut Call) -> u64 {
    if let Some(p) = projectile(c) {
        let file = c.arg(1);
        let file = super::frames::text(c.cpu, file);
        set_model(c.cpu, p, &file);
    }
    0
}

fn set_model_ex(c: &mut Call) -> u64 {
    set_model_of(c);
    let color = c.arg(2);
    if let Some(p) = projectile(c).filter(|_| color < 16) {
        set_player_color(c.cpu, p, color);
    }
    0
}

/// By a text's words, as SetUnitAnimation's.
fn animate(c: &mut Call, how: u32) -> u64 {
    let Some(s) = projectile(c).and_then(sprite) else { return 0 };
    let text = c.arg(1);
    let text = super::frames::text(c.cpu, text);
    let words = super::reforged_units::words(c.cpu, &text);
    if !words.is_empty() {
        room(words.len() as u32, |at| {
            words.iter().zip(0..).for_each(|(&w, i)| wr(at + i * 4, w));
            super::reforged_effects::begin(c.cpu, &[s, at, words.len() as u32, how]);
        });
    }
    0
}

fn set_animation(c: &mut Call) -> u64 {
    animate(c, 0)
}

fn queue_animation(c: &mut Call) -> u64 {
    animate(c, 2)
}

/// As SetUnitAnimationWithRarity's: the least rare, the most.
fn set_animation_with_rarity(c: &mut Call) -> u64 {
    let how = if c.arg(2) == 1 { 0x20 } else { 0x10 };
    animate(c, how)
}

fn set_animation_by_number(c: &mut Call) -> u64 {
    let which = c.arg(1);
    if let Some(s) = projectile(c).and_then(sprite).filter(|s| rd(s + S_INSTANCE) != 0) {
        on_fpu(c.cpu, ANIMATE_BY_NUMBER, s, which, [0; 4]);
    }
    0
}

// Whose it is, where it goes.

fn source_of(c: &mut Call) -> u64 {
    let s = projectile(c).and_then(|p| source(c.cpu, p));
    handle(c.cpu, s)
}

fn set_source_of(c: &mut Call) -> u64 {
    if let Some(p) = projectile(c) {
        let unit = argument(c, 1, UNIT);
        set_source(c.cpu, p, unit);
    }
    0
}

/// The ability it was said to be of, or a spell's own.
fn ability_of(cpu: &mut dyn Cpu, p: u32) -> Id {
    if let Some(o) = own(p).filter(|o| o.made || o.ability != NONE) {
        return o.ability;
    }
    let class = class_of(cpu, p);
    let at = if is(cpu, class, OF_ABILITY) {
        ABILITY
    } else if is(cpu, class, SPLASH_OF_ABILITY) {
        SPLASH_ABILITY
    } else {
        return NONE;
    };
    referred(cpu, p + at).map_or(NONE, id_of)
}

fn source_ability(c: &mut Call) -> u64 {
    let a = projectile(c).map(|p| ability_of(c.cpu, p)).and_then(|a| agent(c.cpu, a));
    let a = a.filter(|&a| is_a(c.cpu, a, AN_ABILITY));
    handle(c.cpu, a)
}

fn set_source_ability(c: &mut Call) -> u64 {
    if let Some(p) = projectile(c) {
        let a = argument(c, 1, AN_ABILITY).map_or(NONE, id_of);
        change(c.cpu, id_of(p), |o| o.ability = a);
    }
    0
}

fn destination(cpu: &mut dyn Cpu, p: u32) -> [f32; 3] {
    match target(cpu, p) {
        Some(t) => position_of(cpu, t),
        None => own(p).map_or([0.0; 3], |o| o.to),
    }
}

fn target_axis(c: &mut Call, axis: usize) -> u64 {
    projectile(c).map_or(0, |p| give(destination(c.cpu, p)[axis]))
}

/// To a point, with no target; in flight at once.
fn set_destination(c: &mut Call, f: impl FnOnce(&mut [f32; 3])) -> u64 {
    if let Some(p) = projectile(c) {
        let mut to = destination(c.cpu, p);
        f(&mut to);
        aimed(c.cpu, p, None);
        change(c.cpu, id_of(p), |o| o.to = to);
        again(c.cpu, p);
    }
    0
}

fn set_target_axis(c: &mut Call, axis: usize) -> u64 {
    let Some(v) = number(c, 1) else { return 0 };
    set_destination(c, |to| to[axis] = v)
}

fn target_x(c: &mut Call) -> u64 {
    target_axis(c, 0)
}

fn target_y(c: &mut Call) -> u64 {
    target_axis(c, 1)
}

fn target_z(c: &mut Call) -> u64 {
    target_axis(c, 2)
}

fn set_target_x(c: &mut Call) -> u64 {
    set_target_axis(c, 0)
}

fn set_target_y(c: &mut Call) -> u64 {
    set_target_axis(c, 1)
}

fn set_target_z(c: &mut Call) -> u64 {
    set_target_axis(c, 2)
}

fn target_loc(c: &mut Call) -> u64 {
    let Some(p) = projectile(c) else { return 0 };
    let at = destination(c.cpu, p);
    location(c.cpu, at)
}

fn set_target_loc(c: &mut Call) -> u64 {
    let Some([x, y]) = of_location(c, 1) else { return 0 };
    set_destination(c, |to| (to[0], to[1]) = (x, y))
}

fn set_target_position(c: &mut Call) -> u64 {
    let Some([x, y]) = numbers(c, 1) else { return 0 };
    set_destination(c, |to| (to[0], to[1]) = (x, y))
}

fn set_target_position_with_z(c: &mut Call) -> u64 {
    let Some(at) = numbers(c, 1) else { return 0 };
    set_destination(c, |to| *to = at)
}

fn target_as(c: &mut Call, base: u32) -> u64 {
    let t = projectile(c).and_then(|p| target(c.cpu, p)).filter(|&t| is_a(c.cpu, t, base));
    handle(c.cpu, t)
}

fn target_widget(c: &mut Call) -> u64 {
    target_as(c, WIDGET)
}

fn target_unit(c: &mut Call) -> u64 {
    target_as(c, UNIT)
}

fn target_item(c: &mut Call) -> u64 {
    target_as(c, ITEM)
}

fn target_destructable(c: &mut Call) -> u64 {
    target_as(c, DESTRUCTABLE)
}

/// None: it flies on to where that one is.
fn set_target(c: &mut Call) -> u64 {
    if let Some(p) = projectile(c).filter(|&p| alive(c.cpu, p) && !along_ground(c.cpu, p)) {
        let at = argument(c, 1, WIDGET);
        if at.is_none()
            && let Some(t) = target(c.cpu, p)
        {
            let to = aim(c.cpu, t);
            change(c.cpu, id_of(p), |o| o.to = to);
        }
        aimed(c.cpu, p, at);
        again(c.cpu, p);
    }
    0
}

// Its hit.

fn word(c: &mut Call, at: u32) -> u64 {
    projectile(c).map_or(0, |p| rd(p + at)) as u64
}

fn set_word(c: &mut Call, at: u32, count: u32) -> u64 {
    let to = c.arg(1);
    if let Some(p) = projectile(c).filter(|_| to < count) {
        wr(p + at, to);
    }
    0
}

fn attack_type(c: &mut Call) -> u64 {
    word(c, ATTACK)
}

fn set_attack_type(c: &mut Call) -> u64 {
    set_word(c, ATTACK, damage::ATTACKS)
}

fn weapon_type(c: &mut Call) -> u64 {
    word(c, WEAPON)
}

fn set_weapon_type(c: &mut Call) -> u64 {
    set_word(c, WEAPON, damage::WEAPONS)
}

fn flags(c: &mut Call) -> u64 {
    word(c, DAMAGE_FLAGS)
}

fn set_flags_of(c: &mut Call) -> u64 {
    let to = c.arg(1);
    if let Some(p) = projectile(c) {
        set_flags(p, to);
    }
    0
}

fn damage_of(c: &mut Call) -> u64 {
    let which = c.arg(1) as usize;
    match (projectile(c), DAMAGES.get(which)) {
        (Some(p), Some(at)) => rd(p + at + 4) as u64,
        _ => 0,
    }
}

fn set_damage(c: &mut Call) -> u64 {
    let which = c.arg(1) as usize;
    if let (Some(p), Some(at), Some(v)) = (projectile(c), DAMAGES.get(which), number(c, 2)) {
        set_real(c.cpu, p + at, v);
    }
    0
}

fn damage_type(c: &mut Call) -> u64 {
    let which = c.arg(1) as usize;
    match (projectile(c), TYPES.get(which)) {
        (Some(p), Some(at)) => (rd(p + at).trailing_zeros() % 32) as u64,
        _ => 0,
    }
}

fn set_damage_type(c: &mut Call) -> u64 {
    let (which, to) = (c.arg(1) as usize, c.arg(2));
    if let (Some(p), Some(at)) = (projectile(c).filter(|_| to < damage::DAMAGES), TYPES.get(which)) {
        wr(p + at, 1 << to);
    }
    0
}

fn a_real(c: &mut Call, at: u32) -> u64 {
    projectile(c).map_or(0, |p| rd(p + at + 4)) as u64
}

/// The flight's: it flies on by it.
fn set_a_real(c: &mut Call, at: u32) -> u64 {
    if let (Some(p), Some(v)) = (projectile(c), number(c, 1).filter(|v| *v >= 0.0)) {
        set_real(c.cpu, p + at, v);
        again(c.cpu, p);
    }
    0
}

fn speed(c: &mut Call) -> u64 {
    a_real(c, SPEED)
}

fn set_speed(c: &mut Call) -> u64 {
    set_a_real(c, SPEED)
}

fn arc(c: &mut Call) -> u64 {
    match projectile(c).filter(|&p| !along_ground(c.cpu, p)) {
        Some(p) => rd(p + ARC + 4) as u64,
        None => 0,
    }
}

fn set_arc(c: &mut Call) -> u64 {
    match projectile(c) {
        Some(p) if !along_ground(c.cpu, p) => set_a_real(c, ARC),
        _ => 0,
    }
}

fn area_at(c: &mut Call, of: fn(&Area) -> u32) -> Option<u32> {
    let p = projectile(c)?;
    area(c.cpu, p).map(|a| p + of(a))
}

fn an_area(c: &mut Call, of: fn(&Area) -> u32) -> u64 {
    area_at(c, of).map_or(0, |at| rd(at + 4)) as u64
}

fn set_an_area(c: &mut Call, of: fn(&Area) -> u32) -> u64 {
    if let (Some(at), Some(v)) = (area_at(c, of), number(c, 1).filter(|v| *v >= 0.0)) {
        set_real(c.cpu, at, v);
    }
    0
}

fn full(c: &mut Call) -> u64 {
    an_area(c, |a| a.far[0])
}

fn medium(c: &mut Call) -> u64 {
    an_area(c, |a| a.far[1])
}

fn small(c: &mut Call) -> u64 {
    an_area(c, |a| a.far[2])
}

fn medium_part(c: &mut Call) -> u64 {
    an_area(c, |a| a.parts[0])
}

fn small_part(c: &mut Call) -> u64 {
    an_area(c, |a| a.parts[1])
}

fn set_full(c: &mut Call) -> u64 {
    set_an_area(c, |a| a.far[0])
}

fn set_medium(c: &mut Call) -> u64 {
    set_an_area(c, |a| a.far[1])
}

fn set_small(c: &mut Call) -> u64 {
    set_an_area(c, |a| a.far[2])
}

fn set_medium_part(c: &mut Call) -> u64 {
    set_an_area(c, |a| a.parts[0])
}

fn set_small_part(c: &mut Call) -> u64 {
    set_an_area(c, |a| a.parts[1])
}

// What an event, an enumeration is of.

fn of_event(c: &mut Call, which: fn(&Event) -> Id, base: u32) -> u64 {
    let o = event(c.cpu).and_then(|e| agent(c.cpu, which(&e))).filter(|&o| is_a(c.cpu, o, base));
    handle(c.cpu, o)
}

fn trigger_projectile(c: &mut Call) -> u64 {
    of_event(c, |e| e.projectile, ANY)
}

fn trigger_source(c: &mut Call) -> u64 {
    of_event(c, |e| e.source, UNIT)
}

fn trigger_target(c: &mut Call) -> u64 {
    of_event(c, |e| e.target, WIDGET)
}

fn trigger_target_unit(c: &mut Call) -> u64 {
    of_event(c, |e| e.target, UNIT)
}

fn trigger_target_item(c: &mut Call) -> u64 {
    of_event(c, |e| e.target, ITEM)
}

fn trigger_target_destructable(c: &mut Call) -> u64 {
    of_event(c, |e| e.target, DESTRUCTABLE)
}

fn answered(c: &mut Call, which: u32) -> u64 {
    let state = state(c.cpu);
    let h = fast(c.cpu, ANSWER, state, &[which]);
    if object(c.cpu, h, ANY).is_some() { h as u64 } else { 0 }
}

fn filter_projectile(c: &mut Call) -> u64 {
    answered(c, FILTER)
}

fn enum_projectile(c: &mut Call) -> u64 {
    answered(c, ENUM)
}

/// All there are, in the order made: by the second of their numbers, which
/// every player has the same (those of one player alone have another table;
/// a row, the first, is taken again).
fn all(cpu: &mut dyn Cpu) -> Vec<Id> {
    let table = rd(AGENTS);
    let (many, rows) = (rd(table + 0x1C), rd(table + 0xC));
    let mut classes: HashMap<u32, bool> = HashMap::new();
    let mut found = Vec::new();
    for row in (0..many).map(|i| rows + i * 8).filter(|&r| rd(r) == -2i32 as u32) {
        let a = rd(row + 4);
        if a == 0 || rd(a + 0xC) != id(b"+agl") || rd(a + 0x20) != 0 {
            continue;
        }
        let o = rd(a + 0x54);
        if o == 0 {
            continue;
        }
        let ours = match classes.get(&rd(o)) {
            Some(v) => *v,
            None => {
                let v = is_a(cpu, o, ANY);
                classes.insert(rd(o), v);
                v
            }
        };
        if ours {
            found.push(id_of(o));
        }
    }
    found.sort_by_key(|&(row, made)| (made, row));
    found
}

/// Those that `within` has, through the filter, each given to the `code`.
fn enumerate(cpu: &mut dyn Cpu, filter: u32, code: u32, within: impl Fn(f32, f32) -> bool) {
    let filter = hook::call_fast(cpu, FILTER_OF, filter, 0, &[]);
    let state = state(cpu);
    let code = if code == 0 { 0 } else { fast(cpu, OF_CODE, state, &[code]) };
    damage::keep(filter);
    damage::keep(code);
    for id in all(cpu) {
        let Some(p) = agent(cpu, id) else { continue };
        let [x, y, _] = place_of(cpu, p);
        if !within(x, y) {
            continue;
        }
        fast(cpu, PUSH, state, &[FILTER, p, 0]);
        if (filter == 0 || method_of(cpu, filter, M_LETS) != 0) && code != 0 {
            fast(cpu, PUSH, state, &[ENUM, p, 0]);
            room(2, |r| {
                fast(cpu, RUN, code, &[r, r + 4, 1, 0, 0]);
                if rd(r + 4) != 0 {
                    fast(cpu, END_THREAD, rd(r + 4), &[]);
                }
            });
            fast(cpu, POP, state, &[ENUM, 1]);
        }
        fast(cpu, POP, state, &[FILTER, 1]);
    }
    damage::let_go(cpu, code);
    damage::let_go(cpu, filter);
}

fn in_range(c: &mut Call) -> u64 {
    if let Some([x, y, r]) = numbers(c, 0) {
        let (filter, code) = (c.arg(3), c.arg(4));
        enumerate(c.cpu, filter, code, |a, b| (a - x) * (a - x) + (b - y) * (b - y) <= r * r && r >= 0.0);
    }
    0
}

fn in_rect(c: &mut Call) -> u64 {
    let [rect, filter, code, ..] = c.args();
    if rect != 0 {
        let [left, bottom, right, top] = N_SIDES.map(|n| f32::from_bits(c.cpu.call(n, &[rect])));
        enumerate(c.cpu, filter, code, |x, y| (left..=right).contains(&x) && (bottom..=top).contains(&y));
    }
    0
}

// In a hashtable, with the game's other handles.

/// A handle put in a hashtable (its handle), read from one.
pub(super) fn save_in(cpu: &mut dyn Cpu, table: u32, parent: u32, child: u32, h: u32) -> u32 {
    let table = hook::call_fast(cpu, TABLE_OF, table, 0, &[]);
    if table == 0 {
        return 0;
    }
    let tables = fast(cpu, TABLES, rd(GAME), &[]);
    fast(cpu, TABLE_PUT, tables, &[rd(table + TABLE_NUMBER), parent, child, h, 1])
}

pub(super) fn loaded(cpu: &mut dyn Cpu, table: u32, parent: u32, child: u32) -> u32 {
    let table = hook::call_fast(cpu, TABLE_OF, table, 0, &[]);
    if table == 0 {
        return 0;
    }
    let tables = fast(cpu, TABLES, rd(GAME), &[]);
    fast(cpu, TABLE_GET, tables, &[rd(table + TABLE_NUMBER), parent, child])
}

/// A string put in a hashtable (its handle), its characters read from one.
pub(super) fn save_text(cpu: &mut dyn Cpu, table: u32, parent: u32, child: u32, text: &[u8]) {
    let table = hook::call_fast(cpu, TABLE_OF, table, 0, &[]);
    if table != 0 {
        let tables = fast(cpu, TABLES, rd(GAME), &[]);
        let s = super::frames::guest_cstr(text);
        fast(cpu, TABLE_PUT_TEXT, tables, &[rd(table + TABLE_NUMBER), parent, child, s]);
        crate::win::heap::free(s);
    }
}

pub(super) fn loaded_text(cpu: &mut dyn Cpu, table: u32, parent: u32, child: u32) -> Vec<u8> {
    let table = hook::call_fast(cpu, TABLE_OF, table, 0, &[]);
    if table == 0 {
        return Vec::new();
    }
    let tables = fast(cpu, TABLES, rd(GAME), &[]);
    match fast(cpu, TABLE_GET_TEXT, tables, &[rd(table + TABLE_NUMBER), parent, child]) {
        0 => Vec::new(),
        s => unsafe { mem::read_bytes(s) },
    }
}

fn save_handle(c: &mut Call) -> u64 {
    let [table, parent, child, h, ..] = c.args();
    if object(c.cpu, h, ANY).is_none() {
        return 0;
    }
    save_in(c.cpu, table, parent, child, h) as u64
}

fn load_handle(c: &mut Call) -> u64 {
    let [table, parent, child, ..] = c.args();
    let h = loaded(c.cpu, table, parent, child);
    if object(c.cpu, h, ANY).is_some() { h as u64 } else { 0 }
}

// The hooks, the save.

/// Before `reforged_damage`'s: the copies are of the game's own code.
pub fn install(cpu: &mut dyn Cpu) {
    if let Err(e) = hooks(cpu) {
        log::error!("projectiles: {e}");
    }
}

fn hooks(cpu: &mut dyn Cpu) -> std::io::Result<()> {
    let of_unit = cpu.thunk(8, Arc::new(|c: &mut Call| told(c, UNIT_TELL)))?;
    let of_player = cpu.thunk(8, Arc::new(|c: &mut Call| told(c, PLAYER_TELL)))?;
    let [launch, hit, player_launch, player_hit] = damage::PROJECTILES;
    let unit = |e| damage::copy(TOLD, damage::DAMAGED, e, UNIT_TELL, of_unit);
    let player = |e| damage::copy(LOADED, LOADED_EVENT, e, PLAYER_TELL, of_player);
    let (Some(a), Some(b), Some(c), Some(d)) = (unit(launch), unit(hit), player(player_launch), player(player_hit)) else {
        return Err(std::io::Error::other("the game's code isn't as known"));
    };
    *TELLS.lock().unwrap() = Some([a, b, c, d]);
    let mut put = |at: u32, pop: u16, f: fn(&mut Call, u32) -> u64| -> std::io::Result<hook::Switch> {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: Handler = Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)));
        let s = hook::switchable(cpu, at, pop, handler, false)?;
        original.store(s.original, Ordering::Relaxed);
        Ok(s)
    };
    let launches = vec![put(LAUNCH, 8, |c, o| on_launch(c, o, 2))?, put(LAUNCH_PATH, 16, |c, o| on_launch(c, o, 4))?];
    let hits = vec![put(HIT, 0, on_hit)?];
    *LAUNCHES.lock().unwrap() = launches;
    *HITS.lock().unwrap() = hits;
    Ok(())
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    KEPT.lock().unwrap().take();
    TELLING.lock().unwrap().clear();
    if USED.swap(0, Ordering::Relaxed) != 0 {
        switch();
    }
}

fn write_id(w: &mut Vec<u8>, id: Id) {
    saved::u32(w, id.0);
    saved::u32(w, id.1);
}

fn read_id(r: &mut saved::Reader) -> Result<Id, String> {
    Ok((r.u32()?, r.u32()?))
}

impl Own {
    fn write(&self, w: &mut Vec<u8>) {
        saved::u32(w, self.made as u32 | (self.stands as u32) << 1 | (self.dead as u32) << 2);
        self.turn.iter().chain(&self.size).chain(&self.to).for_each(|v| saved::u32(w, v.to_bits()));
        write_id(w, self.ability);
        write_id(w, self.target);
    }

    fn read(r: &mut saved::Reader) -> Result<Own, String> {
        let is = r.u32()?;
        let mut o = Own { made: is & 1 != 0, stands: is & 2 != 0, dead: is & 4 != 0, ..Own::default() };
        for v in o.turn.iter_mut().chain(&mut o.size).chain(&mut o.to) {
            *v = f32::from_bits(r.u32()?);
        }
        o.ability = read_id(r)?;
        o.target = read_id(r)?;
        Ok(o)
    }
}

pub fn save(w: &mut Vec<u8>) {
    saved::u32(w, USED.load(Ordering::Relaxed));
    kept(|k| {
        saved::u32(w, k.of.len() as u32);
        for (id, o) in &k.of {
            write_id(w, *id);
            o.write(w);
        }
        saved::u32(w, k.after.len() as u32);
        for e in &k.after {
            [e.data, e.projectile, e.source, e.target].into_iter().for_each(|id| write_id(w, id));
        }
    });
}

pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let used = r.u32()?;
    let mut of = BTreeMap::new();
    for _ in 0..r.u32()? {
        of.insert(read_id(r)?, Own::read(r)?);
    }
    let mut after = Vec::new();
    for _ in 0..r.u32()? {
        after.push(Event { data: read_id(r)?, projectile: read_id(r)?, source: read_id(r)?, target: read_id(r)? });
    }
    kept(|k| {
        k.of = of.clone();
        k.after = after;
    });
    for id in of.keys() {
        let Some(p) = agent(cpu, *id) else {
            kept(|k| k.of.remove(id));
            continue;
        };
        let s = rd(p + SPRITE);
        if s != 0 && !along_ground(cpu, p) {
            hook::call_fast(cpu, PLACED_BY, s, 1, &[ITS_PLACE, p, 0]);
            if flies(cpu, p) { looks_ahead(cpu, p) } else { dress(cpu, p) }
        }
    }
    if used != 0 {
        USED.store(used, Ordering::Relaxed);
        switch();
    }
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "CreateProjectile", signature: "(IRRRR)Hprojectile;", handler: create },
    Native { name: "CopyProjectile", signature: "(Hprojectile;)Hprojectile;", handler: copy },
    Native { name: "CopyProjectileStats", signature: "(Hprojectile;Hprojectile;)V", handler: copy_stats_of },
    Native { name: "SetProjectileUnitData", signature: "(Hprojectile;Hunit;I)V", handler: set_unit_data },
    Native { name: "KillProjectile", signature: "(Hprojectile;)V", handler: kill_it },
    Native { name: "RemoveProjectile", signature: "(Hprojectile;)V", handler: remove_it },
    Native { name: "LaunchProjectile", signature: "(Hprojectile;)V", handler: launch_it },
    Native { name: "LaunchProjectileTarget", signature: "(Hprojectile;Hwidget;)V", handler: launch_target },
    Native { name: "LaunchProjectileAt", signature: "(Hprojectile;RRR)V", handler: launch_at },
    Native { name: "GetProjectileTypeId", signature: "(Hprojectile;)I", handler: type_id },
    Native { name: "IsProjectileType", signature: "(Hprojectile;Hprojectiletype;)B", handler: is_type },
    Native { name: "IsProjectileAlive", signature: "(Hprojectile;)B", handler: is_alive },
    Native { name: "IsProjectileVisible", signature: "(Hprojectile;)B", handler: is_visible },
    Native { name: "SetProjectileVisible", signature: "(Hprojectile;B)V", handler: set_visible },
    Native { name: "GetProjectileX", signature: "(Hprojectile;)R", handler: x },
    Native { name: "SetProjectileX", signature: "(Hprojectile;R)V", handler: set_x },
    Native { name: "GetProjectileY", signature: "(Hprojectile;)R", handler: y },
    Native { name: "SetProjectileY", signature: "(Hprojectile;R)V", handler: set_y },
    Native { name: "GetProjectileZ", signature: "(Hprojectile;)R", handler: z },
    Native { name: "SetProjectileZ", signature: "(Hprojectile;R)V", handler: set_z },
    Native { name: "GetProjectileHeight", signature: "(Hprojectile;)R", handler: height },
    Native { name: "SetProjectileHeight", signature: "(Hprojectile;R)V", handler: set_height },
    Native { name: "GetProjectilePositionLoc", signature: "(Hprojectile;)Hlocation;", handler: position_loc },
    Native { name: "SetProjectilePosition", signature: "(Hprojectile;RR)V", handler: set_position },
    Native { name: "SetProjectilePositionWithZ", signature: "(Hprojectile;RRR)V", handler: set_position_with_z },
    Native { name: "SetProjectilePositionLoc", signature: "(Hprojectile;Hlocation;)V", handler: set_position_loc },
    Native { name: "GetProjectileScale", signature: "(Hprojectile;)R", handler: scale },
    Native { name: "SetProjectileScale", signature: "(Hprojectile;R)V", handler: set_scale },
    Native { name: "GetProjectileTimeScale", signature: "(Hprojectile;)R", handler: time_scale },
    Native { name: "SetProjectileTimeScale", signature: "(Hprojectile;R)V", handler: set_time_scale },
    Native { name: "GetProjectilePlayerColour", signature: "(Hprojectile;)Hplayercolor;", handler: player_color },
    Native { name: "SetProjectilePlayerColour", signature: "(Hprojectile;Hplayercolor;)V", handler: set_player_color_of },
    Native { name: "GetProjectileColour", signature: "(Hprojectile;)I", handler: color },
    Native { name: "SetProjectileColour", signature: "(Hprojectile;I)V", handler: set_color_of },
    Native { name: "SetProjectileAlpha", signature: "(Hprojectile;I)V", handler: set_alpha },
    Native { name: "SetProjectileVertexColour", signature: "(Hprojectile;IIII)V", handler: set_vertex_color },
    Native { name: "GetProjectileMatrixScaleX", signature: "(Hprojectile;)R", handler: size_x },
    Native { name: "GetProjectileMatrixScaleY", signature: "(Hprojectile;)R", handler: size_y },
    Native { name: "GetProjectileMatrixScaleZ", signature: "(Hprojectile;)R", handler: size_z },
    Native { name: "SetProjectileMatrixScale", signature: "(Hprojectile;RRR)V", handler: set_size },
    Native { name: "ResetProjectileMatrix", signature: "(Hprojectile;)V", handler: reset_size },
    Native { name: "GetProjectileYaw", signature: "(Hprojectile;)R", handler: yaw },
    Native { name: "SetProjectileYaw", signature: "(Hprojectile;R)V", handler: set_yaw },
    Native { name: "GetProjectileFacing", signature: "(Hprojectile;)R", handler: yaw },
    Native { name: "SetProjectileFacing", signature: "(Hprojectile;R)V", handler: set_yaw },
    Native { name: "GetProjectilePitch", signature: "(Hprojectile;)R", handler: pitch },
    Native { name: "SetProjectilePitch", signature: "(Hprojectile;R)V", handler: set_pitch },
    Native { name: "GetProjectileRoll", signature: "(Hprojectile;)R", handler: roll },
    Native { name: "SetProjectileRoll", signature: "(Hprojectile;R)V", handler: set_roll },
    Native { name: "SetProjectileOrientation", signature: "(Hprojectile;RRR)V", handler: set_orientation },
    Native { name: "GetProjectileModel", signature: "(Hprojectile;)S", handler: model_of },
    Native { name: "SetProjectileModel", signature: "(Hprojectile;S)V", handler: set_model_of },
    Native { name: "SetProjectileModelEx", signature: "(Hprojectile;SI)V", handler: set_model_ex },
    Native { name: "SetProjectileAnimationWithRarity", signature: "(Hprojectile;SHraritycontrol;)V", handler: set_animation_with_rarity },
    Native { name: "SetProjectileAnimationByIndex", signature: "(Hprojectile;I)V", handler: set_animation_by_number },
    Native { name: "SetProjectileAnimation", signature: "(Hprojectile;S)V", handler: set_animation },
    Native { name: "QueueProjectileAnimation", signature: "(Hprojectile;S)V", handler: queue_animation },
    Native { name: "GetProjectileSource", signature: "(Hprojectile;)Hunit;", handler: source_of },
    Native { name: "SetProjectileSource", signature: "(Hprojectile;Hunit;)V", handler: set_source_of },
    Native { name: "GetProjectileSourceAbility", signature: "(Hprojectile;)Hability;", handler: source_ability },
    Native { name: "SetProjectileSourceAbility", signature: "(Hprojectile;Hability;)V", handler: set_source_ability },
    Native { name: "GetProjectileTargetX", signature: "(Hprojectile;)R", handler: target_x },
    Native { name: "SetProjectileTargetX", signature: "(Hprojectile;R)V", handler: set_target_x },
    Native { name: "GetProjectileTargetY", signature: "(Hprojectile;)R", handler: target_y },
    Native { name: "SetProjectileTargetY", signature: "(Hprojectile;R)V", handler: set_target_y },
    Native { name: "GetProjectileTargetZ", signature: "(Hprojectile;)R", handler: target_z },
    Native { name: "SetProjectileTargetZ", signature: "(Hprojectile;R)V", handler: set_target_z },
    Native { name: "GetProjectileTargetPositionLoc", signature: "(Hprojectile;)Hlocation;", handler: target_loc },
    Native { name: "SetProjectileTargetPositionLoc", signature: "(Hprojectile;Hlocation;)V", handler: set_target_loc },
    Native { name: "SetProjectileTargetPosition", signature: "(Hprojectile;RR)V", handler: set_target_position },
    Native { name: "SetProjectileTargetPositionWithZ", signature: "(Hprojectile;RRR)V", handler: set_target_position_with_z },
    Native { name: "GetProjectileTarget", signature: "(Hprojectile;)Hwidget;", handler: target_widget },
    Native { name: "GetProjectileTargetUnit", signature: "(Hprojectile;)Hunit;", handler: target_unit },
    Native { name: "GetProjectileTargetItem", signature: "(Hprojectile;)Hitem;", handler: target_item },
    Native { name: "GetProjectileTargetDestructable", signature: "(Hprojectile;)Hdestructable;", handler: target_destructable },
    Native { name: "SetProjectileTarget", signature: "(Hprojectile;Hwidget;)V", handler: set_target },
    Native { name: "GetProjectileAttackType", signature: "(Hprojectile;)Hattacktype;", handler: attack_type },
    Native { name: "SetProjectileAttackType", signature: "(Hprojectile;Hattacktype;)V", handler: set_attack_type },
    Native { name: "GetProjectileDamage", signature: "(Hprojectile;I)R", handler: damage_of },
    Native { name: "SetProjectileDamage", signature: "(Hprojectile;IR)V", handler: set_damage },
    Native { name: "GetProjectileAreaOfEffectFullDamage", signature: "(Hprojectile;)R", handler: full },
    Native { name: "SetProjectileAreaOfEffectFullDamage", signature: "(Hprojectile;R)V", handler: set_full },
    Native { name: "GetProjectileAreaOfEffectMediumDamage", signature: "(Hprojectile;)R", handler: medium },
    Native { name: "SetProjectileAreaOfEffectMediumDamage", signature: "(Hprojectile;R)V", handler: set_medium },
    Native { name: "GetProjectileAreaOfEffectSmallDamage", signature: "(Hprojectile;)R", handler: small },
    Native { name: "SetProjectileAreaOfEffectSmallDamage", signature: "(Hprojectile;R)V", handler: set_small },
    Native { name: "GetProjectileAreaOfEffectMediumDamageFactor", signature: "(Hprojectile;)R", handler: medium_part },
    Native { name: "SetProjectileAreaOfEffectMediumDamageFactor", signature: "(Hprojectile;R)V", handler: set_medium_part },
    Native { name: "GetProjectileAreaOfEffectSmallDamageFactor", signature: "(Hprojectile;)R", handler: small_part },
    Native { name: "SetProjectileAreaOfEffectSmallDamageFactor", signature: "(Hprojectile;R)V", handler: set_small_part },
    Native { name: "GetProjectileSpeed", signature: "(Hprojectile;)R", handler: speed },
    Native { name: "SetProjectileSpeed", signature: "(Hprojectile;R)V", handler: set_speed },
    Native { name: "GetProjectileArc", signature: "(Hprojectile;)R", handler: arc },
    Native { name: "SetProjectileArc", signature: "(Hprojectile;R)V", handler: set_arc },
    Native { name: "GetProjectileWeaponType", signature: "(Hprojectile;)Hweapontype;", handler: weapon_type },
    Native { name: "SetProjectileWeaponType", signature: "(Hprojectile;Hweapontype;)V", handler: set_weapon_type },
    Native { name: "GetProjectileDamageType", signature: "(Hprojectile;I)Hdamagetype;", handler: damage_type },
    Native { name: "SetProjectileDamageType", signature: "(Hprojectile;IHdamagetype;)V", handler: set_damage_type },
    Native { name: "GetProjectileDamageFlags", signature: "(Hprojectile;)I", handler: flags },
    Native { name: "SetProjectileDamageFlags", signature: "(Hprojectile;I)V", handler: set_flags_of },
    Native { name: "GetTriggerProjectile", signature: "()Hprojectile;", handler: trigger_projectile },
    Native { name: "GetFilterProjectile", signature: "()Hprojectile;", handler: filter_projectile },
    Native { name: "GetEnumProjectile", signature: "()Hprojectile;", handler: enum_projectile },
    Native { name: "GetTriggerProjectileSource", signature: "()Hunit;", handler: trigger_source },
    Native { name: "GetTriggerProjectileTarget", signature: "()Hwidget;", handler: trigger_target },
    Native { name: "GetTriggerProjectileTargetUnit", signature: "()Hunit;", handler: trigger_target_unit },
    Native { name: "GetTriggerProjectileTargetItem", signature: "()Hitem;", handler: trigger_target_item },
    Native { name: "GetTriggerProjectileTargetDestructable", signature: "()Hdestructable;", handler: trigger_target_destructable },
    Native { name: "EnumProjectilesInRange", signature: "(RRRHboolexpr;C)V", handler: in_range },
    Native { name: "EnumProjectilesInRect", signature: "(Hrect;Hboolexpr;C)V", handler: in_rect },
    Native { name: "SaveProjectileHandle", signature: "(Hhashtable;IIHprojectile;)B", handler: save_handle },
    Native { name: "LoadProjectileHandle", signature: "(Hhashtable;II)Hprojectile;", handler: load_handle },
    Native { name: "ConvertProjectileType", signature: "(I)Hprojectiletype;", handler: convert_type },
];

#[cfg(test)]
#[path = "projectiles.test.rs"]
mod tests;
