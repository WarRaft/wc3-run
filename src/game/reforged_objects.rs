//! Reforged's natives of destructables, doodads (docs/reforged-api.md). A
//! destructable is made by the game's own native, then given its looks: a
//! skin, a player's colour, a tint, a lean. The game brings a destructable's
//! look up by its type in few places, the same ones when it dies, is raised
//! and is loaded: around them the skin's type stands for its own, and the
//! rest is put again. Its pathing, life, sounds stay its type's. What's
//! given is kept here, by the number that a save keeps, and goes in the save
//! with ours. A doodad is one of the map's (war3map.doo) by its place in the
//! game's list; its animation the game saves itself, its colour is kept here.
//! A null destructable, one removed, an index out of the list: nothing (0).

use super::reforged_abilities::{agent, id_of, method};
use super::reforged_items::{animate, record};
use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// Game.dll's: a destructable by its handle, 0 for none (fastcall); the
/// natives that make one.
const DESTRUCTABLE_OF: u32 = 0x6F3B_E010;
const N_CREATE: u32 = 0x6F3B_B790;
const N_CREATE_Z: u32 = 0x6F3B_B7E0;
const N_CREATE_DEAD: u32 = 0x6F3B_B840;
const N_CREATE_DEAD_Z: u32 = 0x6F3B_B890;

/// A destructable's: its sprite, its type, its variation (a byte), its place
/// (a position), its shadow (-2: shown); its methods: its model set (the
/// file, 1), whether it's dead; a position's place (thiscall: 3 floats'
/// place), its facing (a method: the float's place).
const SPRITE: u32 = 0x28;
const TYPE: u32 = 0x30;
const VARIATION: u32 = 0x54;
const POSITION: u32 = 0x70;
const SHADOW_STATE: u32 = 0x84;
const SHADOW_SHOWN: u32 = -2i32 as u32;
const M_MODEL: u32 = 0x88;
const M_DEAD: u32 = 0x13C;
const PLACE: u32 = 0x6F47_43A0;
const M_FACING: u32 = 0x1C;

/// The types of destructables: their table, a record (as units' and items').
const TYPES: (u32, u32) = (0x6FAB_4218, 0x6F26_86C0);
/// A type's: whether its models are those of a tree (one still, one that
/// moves, one dead), the radius it leans by, its variations, its tint, the
/// most it leans to the ground's slope (pitch, roll).
const LIGHT: u32 = 0x44;
const RADIUS: u32 = 0x50;
const VARIATIONS: u32 = 0x58;
const TINT: u32 = 0x74;
const MAX_ROLL: u32 = 0x94;
const MAX_PITCH: u32 = 0x98;
/// A type's model (fastcall: where to, how much room; the type, the
/// variation, whether the one that moves, whether dead).
const MODEL: u32 = 0x6F26_8E20;
/// A type with no model to be seen: for a skin that's no destructable, as
/// Reforged's post says.
const NOTHING: u32 = u32::from_be_bytes(*b"YTpb");

/// A destructable's look brought up: the model that moves put (thiscall: a
/// time's place, whether at once), the still or dead one put back, its
/// texture (1: the blight looked at first), its tint by the ground's light,
/// its shadow shown (thiscall: whether); all of it after a save's load. A
/// type's name (fastcall), and where the mouse's hint has it from (the
/// destructable in EAX).
const MOVES: u32 = 0x6F26_9EA0;
const STILL: u32 = 0x6F26_A010;
const TEXTURE: u32 = 0x6F26_9750;
const LIT: u32 = 0x6F26_9120;
const SHADOW: u32 = 0x6F26_8F90;
const LOADED: u32 = 0x6F26_A170;
const NAME: u32 = 0x6F26_8DF0;
pub const HINT: u32 = 0x6F35_BD16;
/// The image left in the fog of one that has died or gone there (thiscall:
/// it; the destructable, 4 more), its light put on it (thiscall: whether
/// it's shown), all of it after a save's load; its sprite.
const IMAGE: u32 = 0x6F2C_6E20;
const IMAGE_LIT: u32 = 0x6F2C_64D0;
const IMAGE_LOADED: u32 = 0x6F2C_66B0;
const IMAGE_SPRITE: u32 = 0x2C;
/// A destructable made, by a script or the map (fastcall: the type, its
/// place's; 6 more).
const MADE: u32 = 0x6F26_A830;
/// The clocks: the game's, its time.
const CLOCKS: u32 = 0x6FAB_73D8;
const TIME_NOW: u32 = 0x14 + 0x40;
/// What's looked through: the GameUI's frame of the world; there the players
/// it looks for (bits), whom each of the 12 sees by (bits each). The game,
/// its fog, whether a place is seen (thiscall: the fog; 3 reals, bits).
const GAME_UI: u32 = 0x6FAB_4F80;
const WORLD_FRAME: u32 = 0x3BC;
const LOOKS_FOR: u32 = 0x1F4;
const SEES_BY: u32 = 0x1FC;
const GAME: u32 = 0x6FAB_65F4;
const FOG: u32 = 0x34;
const IS_VISIBLE: u32 = 0x6F3B_A430;
/// The axes of a destructable on the ground (fastcall: where to, EAX its
/// facing's place; its x's and y's places, the radius, the most it leans).
const ON_GROUND: u32 = 0x6F26_7690;
/// A sprite's axes (a method: 9 floats' place), its time (thiscall: a real),
/// whether what the animation fires is held (fastcall), its step (fastcall:
/// the sprite, 0; the seconds, 0). A widget's colour of a player (thiscall:
/// the player, -1 for none; the colour).
const M_AXES: u32 = 0x18;
const TIME: u32 = 0x6F4D_3010;
const HELD: u32 = 0x6F4D_31D0;
const STEP: u32 = 0x6F4D_2CF0;
/// A sprite's colour asked (fastcall: where to), put (fastcall: 0; the
/// colour), its alpha (fastcall; 0).
const COLOR_OF: u32 = 0x6F4D_4BB0;
const COLOR: u32 = 0x6F4D_3220;
const ALPHA: u32 = 0x6F4D_3250;
const DEATH_TIME: u32 = 0x6F92_ED00;
const DEATH_STEP: u32 = 0x6F92_ED04;
const WIDGET_COLOR: u32 = 0x6F26_B890;
/// Animations: one's death, its stand.
const DEATH: u32 = 1;
const STAND: u32 = 4;

/// The map's doodads: how many, where they are, one's size; one's number,
/// type (its bytes the other way), variation, place, angle, scales, its
/// model's instance.
const WORLD: u32 = 0x6FAA_E794;
const COUNT: u32 = 0x10;
const LIST: u32 = 0x14;
const DOODAD: u32 = 0x188;
const D_INDEX: u32 = 0;
const D_TYPE: u32 = 4;
const D_VARIATION: u32 = 8;
const D_PLACE: u32 = 0xC;
const D_ANGLE: u32 = 0x18;
const D_SCALE: u32 = 0x1C;
const D_INSTANCE: u32 = 0x58;
/// Theirs (thiscall: the world): those in a circle (where its x and y are,
/// the radius, the list to, the type, whether by how near), in a rect (4
/// floats' place, the list to, the type), one's animation (its number, the
/// name, whether by chance, 0), one's model just made (the doodad).
const IN_CIRCLE: u32 = 0x6F77_98F0;
const IN_RECT: u32 = 0x6F77_9BD0;
const ANIMATE: u32 = 0x6F77_91B0;
const INSTANCE_MADE: u32 = 0x6F77_1870;
/// A sprite's colour of a player (fastcall: the sprite, the player; the
/// colour): of a sprite it takes its instance alone.
const SPRITE_COLOR: u32 = 0x6F31_4C80;
const SPRITE_INSTANCE: u32 = 0x20;
/// A rect by its handle (fastcall), its 4 floats; storm's `SMemFree`.
const RECT_OF: u32 = 0x6F3B_DB90;
const RECT: u32 = 0x24;
const FREE: u32 = 0x6F6E_B558;

type Id = (u32, u32);

/// What's kept of a destructable.
#[derive(Clone, Default, PartialEq, Debug)]
struct Look {
    /// Whose looks it has, 0 for its own type's.
    skin: u32,
    /// ARGB, in place of its type's.
    tint: Option<u32>,
    color: Option<u32>,
    /// Pitch, roll, in radians.
    lean: [f32; 2],
}

impl Look {
    /// `ground`'s axes with it leant: turned about its own x by the roll,
    /// then about y by the pitch (as an effect).
    fn axes(&self, ground: [f32; 9]) -> [f32; 9] {
        let [(sp, cp), (sr, cr)] = self.lean.map(f32::sin_cos);
        let own = [[cp, 0.0, -sp], [sr * sp, cr, sr * cp], [cr * sp, -sr, cr * cp]];
        std::array::from_fn(|i| (0..3).map(|k| own[i / 3][k] * ground[k * 3 + i % 3]).sum())
    }
}

#[derive(Default)]
struct Kept {
    looks: BTreeMap<Id, Look>,
    /// Those changed out of sight, as this machine's player last saw them:
    /// drawn so till they're seen again.
    last: BTreeMap<Id, Look>,
    /// The images in the fog, as what they are of was.
    images: BTreeMap<Id, Look>,
    /// Those by where they are.
    at: HashMap<u32, Id>,
    /// Doodads' colours by their numbers.
    doodads: BTreeMap<u32, u32>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
/// Those of destructables, those of doodads, the one always on.
static HOOKS: Mutex<[Vec<hook::Switch>; 3]> = Mutex::new([const { Vec::new() }; 3]);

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

/// The guest's words for the time of `f`.
fn with<R>(words: &[u32], f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(words.len() as u32 * 4);
    words.iter().zip(0..).for_each(|(w, i)| wr(at + i * 4, *w));
    let r = f(at);
    heap::free(at);
    r
}

// Destructables.

/// The destructable of a handle, not one removed.
fn destructable(cpu: &mut dyn Cpu, handle: u32) -> Option<u32> {
    let d = hook::call_fast(cpu, DESTRUCTABLE_OF, handle, 0, &[]);
    if d == 0 { None } else { agent(cpu, id_of(d)) }
}

/// How it's drawn.
fn look_at(d: u32) -> Option<Look> {
    kept(|k| k.at.get(&d).copied().filter(|id| id_of(d) == *id).and_then(|id| k.last.get(&id).or_else(|| k.looks.get(&id)).cloned()))
}

/// Whether it's seen by whom the screen looks for, not in the fog.
fn in_sight(cpu: &mut dyn Cpu, d: u32) -> bool {
    let world = match rd(GAME_UI) {
        0 => 0,
        ui => rd(ui + WORLD_FRAME),
    };
    let fog = rd(rd(GAME) + FOG);
    if world == 0 || fog == 0 {
        return true;
    }
    let two = |at: u32| unsafe { mem::read_u16(at) } as u32;
    let of = two(world + LOOKS_FOR);
    let by = (0..12).filter(|p| of >> p & 1 != 0).fold(0, |by, p| by | two(world + SEES_BY + p * 2));
    let [x, y] = with(&[0; 3], |at| {
        hook::call_fast(cpu, PLACE, d + POSITION, 0, &[at]);
        [rd(at), rd(at + 4)]
    });
    by == 0 || hook::call_fast(cpu, IS_VISIBLE, fog, 0, &[x, y, 0, by]) != 0
}

/// Those made at the time that is now: changed in the fog at once, no one
/// has seen them otherwise.
static NEW: Mutex<(u32, Vec<Id>)> = Mutex::new((0, Vec::new()));

fn time_now() -> u32 {
    let clocks = rd(CLOCKS);
    if clocks == 0 { 0 } else { rd(clocks + TIME_NOW) }
}

fn on_made(c: &mut Call, original: u32) -> u32 {
    let (of, edx) = (c.ecx, c.edx);
    let args = [0, 1, 2, 3, 4, 5].map(|n| c.arg(n));
    let d = hook::call_fast(c.cpu, original, of, edx, &args);
    if d != 0 {
        let now = time_now();
        let mut new = NEW.lock().unwrap();
        if new.0 != now {
            *new = (now, Vec::new());
        }
        new.1.push(id_of(d));
    }
    d
}

/// One changed: whether that's drawn now, or it stays as it was seen.
fn redress(cpu: &mut dyn Cpu, d: u32, f: impl FnOnce(&mut Look)) -> Option<Look> {
    let id = id_of(d);
    let new = {
        let new = NEW.lock().unwrap();
        new.0 == time_now() && new.1.contains(&id)
    };
    if new || in_sight(cpu, d) {
        kept(|k| k.last.remove(&id));
        return Some(change(cpu, d, f));
    }
    let was = look_at(d).unwrap_or_default();
    change(cpu, d, f);
    kept(|k| k.last.insert(id, was));
    None
}

/// The type whose looks a skin gives: none is none to be seen.
fn seen(cpu: &mut dyn Cpu, skin: u32) -> u32 {
    if record(cpu, TYPES, skin) != 0 { skin } else { NOTHING }
}

/// `f` with the destructable of its skin's type.
fn as_skin<R>(cpu: &mut dyn Cpu, d: u32, look: &Look, f: impl FnOnce(&mut dyn Cpu) -> R) -> R {
    if look.skin == 0 {
        return f(cpu);
    }
    let own = rd(d + TYPE);
    let skin = seen(cpu, look.skin);
    wr(d + TYPE, skin);
    let r = f(cpu);
    wr(d + TYPE, own);
    r
}

/// What's kept of one changed; those of ones gone let go now and then.
fn change(cpu: &mut dyn Cpu, d: u32, f: impl FnOnce(&mut Look)) -> Look {
    let id = id_of(d);
    let many: Vec<Id> = kept(|k| if !k.looks.contains_key(&id) && k.looks.len() % 256 == 255 { k.looks.keys().copied().collect() } else { Vec::new() });
    for old in many {
        if agent(cpu, old).is_none() {
            kept(|k| {
                k.looks.remove(&old);
                k.last.remove(&old);
                k.at.retain(|_, i| *i != old);
            });
        }
    }
    switch(0, true);
    kept(|k| {
        k.at.insert(d, id);
        let look = k.looks.entry(id).or_default();
        f(look);
        look.clone()
    })
}

/// How it stands on the ground: by its skin's type, as the game with its
/// model put.
fn on_ground(cpu: &mut dyn Cpu, d: u32, look: &Look) -> [f32; 9] {
    let of = if look.skin != 0 { seen(cpu, look.skin) } else { rd(d + TYPE) };
    let r = record(cpu, TYPES, of);
    if r == 0 {
        return [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    }
    with(&[0; 13], |at| {
        let (place, facing) = (at + 36, at + 48);
        hook::call_fast(cpu, PLACE, d + POSITION, 0, &[place]);
        method(cpu, d + POSITION, M_FACING, &[facing]);
        let regs = hook::Regs32 { ecx: at, edx: 0, ebx: 0, esi: 0, edi: 0 };
        hook::call_regs_eax(cpu, ON_GROUND, facing, regs, &[place, place + 4, rd(r + RADIUS), rd(r + MAX_PITCH), rd(r + MAX_ROLL)]);
        std::array::from_fn(|i| real(at + i as u32 * 4))
    })
}

fn lean(cpu: &mut dyn Cpu, d: u32, look: &Look) {
    let s = rd(d + SPRITE);
    if s == 0 || look.lean == [0.0; 2] {
        return;
    }
    let axes = look.axes(on_ground(cpu, d, look)).map(f32::to_bits);
    with(&axes, |at| method(cpu, s, M_AXES, &[at]));
}

fn tint(cpu: &mut dyn Cpu, d: u32) {
    if rd(d + SPRITE) != 0 {
        hook::call_fast(cpu, LIT, d, 0, &[]);
    }
}

fn color(cpu: &mut dyn Cpu, d: u32, look: &Look) {
    if let Some(c) = look.color.filter(|_| rd(d + SPRITE) != 0) {
        hook::call_fast(cpu, WIDGET_COLOR, d, 0, &[u32::MAX, c]);
    }
}

/// What a model put anew hasn't.
fn again(cpu: &mut dyn Cpu, d: u32) {
    let Some(look) = look_at(d) else { return };
    tint(cpu, d);
    color(cpu, d, &look);
    lean(cpu, d, &look);
}

/// Its shadow of its own type taken off, its skin's shown.
fn shadow(cpu: &mut dyn Cpu, d: u32) {
    if rd(d + SHADOW_STATE) == SHADOW_SHOWN {
        let skin = kept(|k| k.at.remove(&d));
        hook::call_fast(cpu, SHADOW, d, 0, &[0]);
        skin.map(|id| kept(|k| k.at.insert(d, id)));
        hook::call_fast(cpu, SHADOW, d, 0, &[1]);
    }
}

/// The skin put on one just made, as the game makes one of that type.
fn dress(cpu: &mut dyn Cpu, d: u32, look: &Look, variation: u32) {
    if look.skin == 0 || rd(d + SPRITE) == 0 {
        return;
    }
    let skin = seen(cpu, look.skin);
    let r = record(cpu, TYPES, skin);
    let dead = method(cpu, d, M_DEAD, &[]) != 0;
    let variation = variation.min(rd(r + VARIATIONS).max(1) - 1);
    unsafe { mem::write(d + VARIATION, &[variation as u8]) };
    let path = heap::alloc(0x104);
    wr(path, 0);
    hook::call_fast(cpu, MODEL, path, 0x104, &[skin, variation, 0, dead as u32]);
    method(cpu, d, M_MODEL, &[path, 1]);
    heap::free(path);
    hook::call_fast(cpu, TEXTURE, d, 0, &[0]);
    shadow(cpu, d);
    if !dead || rd(r + LIGHT) != 0 {
        animate(cpu, d, STAND, 0, 0);
        return;
    }
    let s = rd(d + SPRITE);
    animate(cpu, d, DEATH, 0, 0);
    hook::call_fast(cpu, TIME, s, 0, &[rd(DEATH_TIME)]);
    hook::call_fast(cpu, HELD, s, 1, &[]);
    hook::call_fast(cpu, STEP, s, 0, &[rd(DEATH_STEP), 0]);
    hook::call_fast(cpu, HELD, s, 0, &[]);
}

/// The whole family: after the type, the x, the y (the z), the facing come
/// the roll and the pitch, the scale, the variation, the skin, the colour.
fn create<const DEAD: bool, const Z: bool, const LEAN: bool, const SKIN: bool, const COLOR: bool>(c: &mut Call) -> u64 {
    let mut n = 0;
    let mut next = |c: &Call| {
        n += 1;
        c.arg(n - 1)
    };
    let mut args = vec![next(c), next(c), next(c)];
    if Z {
        args.push(next(c));
    }
    args.push(next(c));
    let (roll, pitch) = if LEAN { (real(next(c)), real(next(c))) } else { (0.0, 0.0) };
    args.extend([next(c), next(c)]);
    let variation = args[args.len() - 1];
    let skin = if SKIN { next(c) } else { 0 };
    let color = if COLOR { Some(next(c)).filter(|v| *v < 16) } else { None };
    let handle = c.cpu.call([N_CREATE, N_CREATE_Z, N_CREATE_DEAD, N_CREATE_DEAD_Z][DEAD as usize * 2 + Z as usize], &args);
    let Some(d) = destructable(c.cpu, handle) else { return handle as u64 };
    let radians = |v: f32| if v.is_finite() { v.to_radians() } else { 0.0 };
    let look = Look { skin: if SKIN && skin != rd(d + TYPE) { skin.max(1) } else { 0 }, tint: None, color, lean: [radians(pitch), radians(roll)] };
    if look != Look::default() {
        let look = change(c.cpu, d, |l| *l = look);
        dress(c.cpu, d, &look, variation);
        again(c.cpu, d);
    }
    handle as u64
}

fn set_color(c: &mut Call) -> u64 {
    let (handle, to) = (c.arg(0), c.arg(1));
    if let Some(d) = destructable(c.cpu, handle).filter(|_| to < 16) {
        if let Some(look) = redress(c.cpu, d, |l| l.color = Some(to)) {
            color(c.cpu, d, &look);
        }
    }
    0
}

/// A colour's part as `SetUnitVertexColor` takes it.
fn part(v: u32) -> u32 {
    (v as i32).clamp(0, 255) as u32
}

fn set_tint(c: &mut Call) -> u64 {
    let handle = c.arg(0);
    let [r, g, b, a] = [1, 2, 3, 4].map(|n| part(c.arg(n)));
    paint_as(c.cpu, handle, a << 24 | r << 16 | g << 8 | b);
    0
}

pub(super) fn tint_of(d: u32) -> Option<u32> {
    look_at(d).and_then(|l| l.tint)
}

/// ARGB.
pub(super) fn paint_as(cpu: &mut dyn Cpu, handle: u32, argb: u32) {
    if let Some(d) = destructable(cpu, handle) {
        if redress(cpu, d, |l| l.tint = Some(argb)).is_some() {
            tint(cpu, d);
        }
    }
}

// Around the game's own.

/// A model put: its skin's, then what the model before it had.
fn on_model(c: &mut Call, original: u32, args: &[u32]) -> u32 {
    let (d, edx) = (c.ecx, c.edx);
    let Some(look) = look_at(d) else { return hook::call_fast(c.cpu, original, d, edx, args) };
    let r = as_skin(c.cpu, d, &look, |cpu| hook::call_fast(cpu, original, d, edx, args));
    if r != 0 {
        again(c.cpu, d);
    }
    r
}

fn on_moves(c: &mut Call, original: u32) -> u32 {
    let args = [c.arg(0), c.arg(1)];
    on_model(c, original, &args)
}

fn on_still(c: &mut Call, original: u32) -> u32 {
    on_model(c, original, &[])
}

/// The game brings each up when ours is read already.
fn on_loaded(c: &mut Call, original: u32) -> u32 {
    let (d, edx) = (c.ecx, c.edx);
    let look = look_at(d).unwrap_or_default();
    let r = as_skin(c.cpu, d, &look, |cpu| hook::call_fast(cpu, original, d, edx, &[]));
    again(c.cpu, d);
    r
}

/// Its texture, its shadow: its skin's.
fn on_part(c: &mut Call, original: u32) -> u32 {
    let (d, edx, arg) = (c.ecx, c.edx, c.arg(0));
    let look = look_at(d).unwrap_or_default();
    as_skin(c.cpu, d, &look, |cpu| hook::call_fast(cpu, original, d, edx, &[arg]))
}

/// Its tint in place of its type's (the game sets a tint's alpha too). The
/// light changes as the fog goes: one changed there is seen as it is now.
fn on_lit(c: &mut Call, original: u32) -> u32 {
    let (d, edx) = (c.ecx, c.edx);
    let id = id_of(d);
    if kept(|k| k.last.contains_key(&id)) && in_sight(c.cpu, d) {
        kept(|k| k.last.remove(&id));
        if let Some(look) = look_at(d) {
            color(c.cpu, d, &look);
        }
    }
    let look = look_at(d).unwrap_or_default();
    as_skin(c.cpu, d, &look, |cpu| {
        let r = if look.tint.is_some() { record(cpu, TYPES, rd(d + TYPE)) } else { 0 };
        if r == 0 {
            return hook::call_fast(cpu, original, d, edx, &[]);
        }
        let own = rd(r + TINT);
        wr(r + TINT, look.tint.unwrap_or(own));
        let v = hook::call_fast(cpu, original, d, edx, &[]);
        wr(r + TINT, own);
        v
    })
}

/// The image left in the fog: the game gives it a model and axes, not a
/// colour or a tint.
fn on_image(c: &mut Call, original: u32) -> u32 {
    let (image, edx) = (c.ecx, c.edx);
    let args = [0, 1, 2, 3, 4].map(|n| c.arg(n));
    let Some(look) = look_at(args[0]) else { return hook::call_fast(c.cpu, original, image, edx, &args) };
    let r = as_skin(c.cpu, args[0], &look, |cpu| hook::call_fast(cpu, original, image, edx, &args));
    let many: Vec<Id> = kept(|k| if k.images.len() % 256 == 255 { k.images.keys().copied().collect() } else { Vec::new() });
    for old in many {
        if agent(c.cpu, old).is_none() {
            kept(|k| k.images.remove(&old));
        }
    }
    kept(|k| k.images.insert(id_of(image), look.clone()));
    color_image(c.cpu, image, &look);
    r
}

fn image_look(image: u32) -> Option<Look> {
    let id = id_of(image);
    kept(|k| k.images.get(&id).cloned())
}

fn color_image(cpu: &mut dyn Cpu, image: u32, look: &Look) {
    let s = rd(image + IMAGE_SPRITE);
    if let Some(c) = look.color.filter(|_| s != 0) {
        hook::call_fast(cpu, SPRITE_COLOR, s, u32::MAX, &[c]);
    }
}

fn on_image_loaded(c: &mut Call, original: u32) -> u32 {
    let (image, edx) = (c.ecx, c.edx);
    let r = hook::call_fast(c.cpu, original, image, edx, &[]);
    if let Some(look) = image_look(image) {
        color_image(c.cpu, image, &look);
    }
    r
}

/// The game has put the light alone.
fn on_image_lit(c: &mut Call, original: u32) -> u32 {
    let (image, edx, shown) = (c.ecx, c.edx, c.arg(0));
    let r = hook::call_fast(c.cpu, original, image, edx, &[shown]);
    let s = rd(image + IMAGE_SPRITE);
    if let Some(t) = image_look(image).and_then(|l| l.tint).filter(|_| s != 0) {
        let light = with(&[0], |at| {
            hook::call_fast(c.cpu, COLOR_OF, s, at, &[]);
            rd(at)
        });
        let of = |shift: u32| (light >> shift & 0xFF) * (t >> shift & 0xFF) / 0xFF;
        hook::call_fast(c.cpu, COLOR, s, 0, &[t & 0xFF00_0000 | of(16) << 16 | of(8) << 8 | of(0)]);
        hook::call_fast(c.cpu, ALPHA, s, t >> 24, &[0]);
    }
    r
}

/// The name in the hint over one the mouse is on is its skin's (Reforged's
/// post: "skin and hover name, but not portrait"). Elsewhere it stays its
/// own type's: a skin may be one player's, what a script reads may not.
fn on_name(c: &mut Call, original: u32) -> u32 {
    let (of, edx) = (c.ecx, c.edx);
    let skin = if rd(c.esp) == HINT { look_at(c.eax).map_or(0, |l| l.skin) } else { 0 };
    let of = if skin != 0 && record(c.cpu, TYPES, skin) != 0 { skin } else { of };
    hook::call_fast(c.cpu, original, of, edx, &[])
}

// Doodads.

/// The map's doodad by its number, 0 for none.
fn doodad(c: &Call) -> u32 {
    let (world, i) = (rd(WORLD), c.arg(0));
    if world == 0 || i as i32 >= 0 && i >= rd(world + COUNT) || (i as i32) < 0 { 0 } else { rd(world + LIST) + i * DOODAD }
}

fn field(c: &Call, at: u32) -> u64 {
    let d = doodad(c);
    if d == 0 { 0 } else { rd(d + at) as u64 }
}

fn doodads(_: &mut Call) -> u64 {
    let world = rd(WORLD);
    if world == 0 { 0 } else { rd(world + COUNT) as u64 }
}

fn doodad_id(c: &mut Call) -> u64 {
    (field(c, D_TYPE) as u32).swap_bytes() as u64
}

fn doodad_variation(c: &mut Call) -> u64 {
    field(c, D_VARIATION)
}

fn doodad_place<const AXIS: u32>(c: &mut Call) -> u64 {
    field(c, D_PLACE + AXIS * 4)
}

fn doodad_scale<const AXIS: u32>(c: &mut Call) -> u64 {
    field(c, D_SCALE + AXIS * 4)
}

/// In degrees, 0 to 360: the file's and the game's is in radians.
fn doodad_yaw(c: &mut Call) -> u64 {
    let angle = f32::from_bits(field(c, D_ANGLE) as u32);
    angle.to_degrees().rem_euclid(360.0).to_bits() as u64
}

/// 1.26a's war3map.doo has an angle alone: no pitch, no roll, not by the
/// model's axes.
fn none(_: &mut Call) -> u64 {
    0
}

fn animate_doodad(c: &mut Call) -> u64 {
    let (d, name, by_chance) = (doodad(c), c.arg(1), c.arg(2));
    let name = super::frames::text(c.cpu, name);
    if d != 0 && !name.is_empty() {
        let at = super::frames::guest_cstr(&name);
        hook::call_fast(c.cpu, ANIMATE, rd(WORLD), 0, &[rd(d + D_INDEX), at, by_chance, 0]);
        heap::free(at);
    }
    0
}

fn paint(cpu: &mut dyn Cpu, d: u32, color: u32) {
    if rd(d + D_INSTANCE) != 0 {
        hook::call_fast(cpu, SPRITE_COLOR, d + D_INSTANCE - SPRITE_INSTANCE, u32::MAX, &[color]);
    }
}

/// Kept for the model made anew when it's in view again.
fn color_doodad(cpu: &mut dyn Cpu, i: u32, color: u32) {
    if color < 16 {
        switch(1, true);
        kept(|k| k.doodads.insert(i, color));
        paint(cpu, rd(rd(WORLD) + LIST) + i * DOODAD, color);
    }
}

fn set_doodad_color(c: &mut Call) -> u64 {
    if doodad(c) != 0 {
        let (i, color) = (c.arg(0), c.arg(1));
        color_doodad(c.cpu, i, color);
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

fn set_doodads_color(c: &mut Call) -> u64 {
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
    all.into_iter().take(many).for_each(|i| color_doodad(c.cpu, i, color));
    0
}

fn set_doodads_color_rect(c: &mut Call) -> u64 {
    let (rect, of, color) = (c.arg(0), c.arg(1), c.arg(2));
    let (r, world) = (hook::call_fast(c.cpu, RECT_OF, rect, 0, &[]), rd(WORLD));
    if r == 0 || world == 0 {
        return 0;
    }
    let all = found(c.cpu, |cpu, list| {
        hook::call_fast(cpu, IN_RECT, world, 0, &[r + RECT, list, of]);
    });
    all.into_iter().for_each(|i| color_doodad(c.cpu, i, color));
    0
}

fn on_instance(c: &mut Call, original: u32) -> u32 {
    let (world, edx, d) = (c.ecx, c.edx, c.arg(0));
    let r = hook::call_fast(c.cpu, original, world, edx, &[d]);
    let i = rd(d + D_INDEX);
    if let Some(color) = kept(|k| k.doodads.get(&i).copied()) {
        paint(c.cpu, d, color);
    }
    r
}

// The hooks, the save.

type Around = fn(&mut Call, u32) -> u32;

/// Off till something is kept: a destructable's, a doodad's (1). Always on:
/// one made (2).
const AROUND: &[(u32, u16, Around, usize)] = &[
    (MOVES, 8, on_moves, 0),
    (STILL, 0, on_still, 0),
    (TEXTURE, 4, on_part, 0),
    (SHADOW, 4, on_part, 0),
    (LIT, 0, on_lit, 0),
    (LOADED, 0, on_loaded, 0),
    (IMAGE, 20, on_image, 0),
    (IMAGE_LIT, 4, on_image_lit, 0),
    (IMAGE_LOADED, 0, on_image_loaded, 0),
    (NAME, 0, on_name, 0),
    (INSTANCE_MADE, 4, on_instance, 1),
    (MADE, 24, on_made, 2),
];

pub fn install(cpu: &mut dyn Cpu) {
    for &(at, pop, f, which) in AROUND {
        let original = std::sync::Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, which == 2) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                HOOKS.lock().unwrap()[which].push(sw);
            }
            Err(e) => log::error!("objects: the hook at {at:#x}: {e}"),
        }
    }
}

fn switch(which: usize, on: bool) {
    HOOKS.lock().unwrap()[which].iter().for_each(|s| hook::set_switch(s, on));
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    if KEPT.lock().unwrap().take().is_some() {
        switch(0, false);
        switch(1, false);
    }
}

pub fn save(w: &mut Vec<u8>) {
    kept(|k| {
        for looks in [&k.looks, &k.last, &k.images] {
            saved::u32(w, looks.len() as u32);
            for (id, l) in looks {
                let of = |v: Option<u32>| [v.is_some() as u32, v.unwrap_or(0)];
                let ([t, tint], [c, color]) = (of(l.tint), of(l.color));
                [id.0, id.1, l.skin, t, tint, c, color, l.lean[0].to_bits(), l.lean[1].to_bits()].into_iter().for_each(|v| saved::u32(w, v));
            }
        }
        saved::u32(w, k.doodads.len() as u32);
        for (&i, &color) in &k.doodads {
            saved::u32(w, i);
            saved::u32(w, color);
        }
    });
}

fn read_looks(r: &mut saved::Reader) -> Result<BTreeMap<Id, Look>, String> {
    let mut looks = BTreeMap::new();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let skin = r.u32()?;
        let mut of = || Ok::<_, String>((r.u32()? != 0, r.u32()?)).map(|(is, v)| is.then_some(v));
        let (tint, color) = (of()?, of()?);
        looks.insert(id, Look { skin, tint, color, lean: [f32::from_bits(r.u32()?), f32::from_bits(r.u32()?)] });
    }
    Ok(looks)
}

pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let (looks, last, images) = (read_looks(r)?, read_looks(r)?, read_looks(r)?);
    let mut doodads = Vec::new();
    for _ in 0..r.u32()? {
        doodads.push((r.u32()?, r.u32()?));
    }
    // The model and its animation are the save's, the rest is brought up
    // after this (`on_loaded`, `on_image_loaded`).
    for (id, look) in looks {
        if let Some(d) = agent(cpu, id) {
            change(cpu, d, |l| *l = look);
        }
    }
    if !images.is_empty() {
        switch(0, true);
    }
    kept(|k| (k.last, k.images) = (last, images));
    let many = if rd(WORLD) == 0 { 0 } else { rd(rd(WORLD) + COUNT) };
    doodads.into_iter().filter(|d| d.0 < many).for_each(|(i, color)| color_doodad(cpu, i, color));
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzCreateDestructablePitchRoll", signature: "(IRRRRRRI)Hdestructable;", handler: create::<false, false, true, false, false> },
    Native { name: "BlzCreateDestructablePitchRollWithColor", signature: "(IRRRRRRIHplayercolor;)Hdestructable;", handler: create::<false, false, true, false, true> },
    Native { name: "BlzCreateDestructableWithColor", signature: "(IRRRRIHplayercolor;)Hdestructable;", handler: create::<false, false, false, false, true> },
    Native { name: "BlzCreateDestructableWithSkin", signature: "(IRRRRII)Hdestructable;", handler: create::<false, false, false, true, false> },
    Native { name: "BlzCreateDestructableWithSkinColor", signature: "(IRRRRIIHplayercolor;)Hdestructable;", handler: create::<false, false, false, true, true> },
    Native { name: "BlzCreateDestructableWithSkinPitchRoll", signature: "(IRRRRRRII)Hdestructable;", handler: create::<false, false, true, true, false> },
    Native { name: "BlzCreateDestructableWithSkinPitchRollColor", signature: "(IRRRRRRIIHplayercolor;)Hdestructable;", handler: create::<false, false, true, true, true> },
    Native { name: "BlzCreateDestructableZPitchRoll", signature: "(IRRRRRRRI)Hdestructable;", handler: create::<false, true, true, false, false> },
    Native { name: "BlzCreateDestructableZPitchRollWithColor", signature: "(IRRRRRRRIHplayercolor;)Hdestructable;", handler: create::<false, true, true, false, true> },
    Native { name: "BlzCreateDestructableZWithColor", signature: "(IRRRRRIHplayercolor;)Hdestructable;", handler: create::<false, true, false, false, true> },
    Native { name: "BlzCreateDestructableZWithSkin", signature: "(IRRRRRII)Hdestructable;", handler: create::<false, true, false, true, false> },
    Native { name: "BlzCreateDestructableZWithSkinColor", signature: "(IRRRRRIIHplayercolor;)Hdestructable;", handler: create::<false, true, false, true, true> },
    Native { name: "BlzCreateDestructableZWithSkinPitchRoll", signature: "(IRRRRRRRII)Hdestructable;", handler: create::<false, true, true, true, false> },
    Native { name: "BlzCreateDestructableZWithSkinPitchRollColor", signature: "(IRRRRRRRIIHplayercolor;)Hdestructable;", handler: create::<false, true, true, true, true> },
    Native { name: "BlzCreateDeadDestructablePitchRoll", signature: "(IRRRRRRI)Hdestructable;", handler: create::<true, false, true, false, false> },
    Native { name: "BlzCreateDeadDestructablePitchRollWithColor", signature: "(IRRRRRRIHplayercolor;)Hdestructable;", handler: create::<true, false, true, false, true> },
    Native { name: "BlzCreateDeadDestructableWithColor", signature: "(IRRRRIHplayercolor;)Hdestructable;", handler: create::<true, false, false, false, true> },
    Native { name: "BlzCreateDeadDestructableWithSkin", signature: "(IRRRRII)Hdestructable;", handler: create::<true, false, false, true, false> },
    Native { name: "BlzCreateDeadDestructableWithSkinColor", signature: "(IRRRRIIHplayercolor;)Hdestructable;", handler: create::<true, false, false, true, true> },
    Native { name: "BlzCreateDeadDestructableWithSkinPitchRoll", signature: "(IRRRRRRII)Hdestructable;", handler: create::<true, false, true, true, false> },
    Native { name: "BlzCreateDeadDestructableWithSkinPitchRollColor", signature: "(IRRRRRRIIHplayercolor;)Hdestructable;", handler: create::<true, false, true, true, true> },
    Native { name: "BlzCreateDeadDestructableZPitchRoll", signature: "(IRRRRRRRI)Hdestructable;", handler: create::<true, true, true, false, false> },
    Native { name: "BlzCreateDeadDestructableZPitchRollWithColor", signature: "(IRRRRRRRIHplayercolor;)Hdestructable;", handler: create::<true, true, true, false, true> },
    Native { name: "BlzCreateDeadDestructableZWithColor", signature: "(IRRRRRIHplayercolor;)Hdestructable;", handler: create::<true, true, false, false, true> },
    Native { name: "BlzCreateDeadDestructableZWithSkin", signature: "(IRRRRRII)Hdestructable;", handler: create::<true, true, false, true, false> },
    Native { name: "BlzCreateDeadDestructableZWithSkinColor", signature: "(IRRRRRIIHplayercolor;)Hdestructable;", handler: create::<true, true, false, true, true> },
    Native { name: "BlzCreateDeadDestructableZWithSkinPitchRoll", signature: "(IRRRRRRRII)Hdestructable;", handler: create::<true, true, true, true, false> },
    Native { name: "BlzCreateDeadDestructableZWithSkinPitchRollColor", signature: "(IRRRRRRRIIHplayercolor;)Hdestructable;", handler: create::<true, true, true, true, true> },
    Native { name: "SetDestructableColor", signature: "(Hdestructable;Hplayercolor;)V", handler: set_color },
    Native { name: "SetDestructableVertexColor", signature: "(Hdestructable;IIII)V", handler: set_tint },
    Native { name: "BlzGetNumDoodads", signature: "()I", handler: doodads },
    Native { name: "BlzGetDoodadId", signature: "(I)I", handler: doodad_id },
    Native { name: "BlzGetDoodadVariation", signature: "(I)I", handler: doodad_variation },
    Native { name: "BlzGetDoodadX", signature: "(I)R", handler: doodad_place::<0> },
    Native { name: "BlzGetDoodadY", signature: "(I)R", handler: doodad_place::<1> },
    Native { name: "BlzGetDoodadZ", signature: "(I)R", handler: doodad_place::<2> },
    Native { name: "BlzGetDoodadScaleX", signature: "(I)R", handler: doodad_scale::<0> },
    Native { name: "BlzGetDoodadScaleY", signature: "(I)R", handler: doodad_scale::<1> },
    Native { name: "BlzGetDoodadScaleZ", signature: "(I)R", handler: doodad_scale::<2> },
    Native { name: "BlzGetDoodadYaw", signature: "(I)R", handler: doodad_yaw },
    Native { name: "BlzGetDoodadPitch", signature: "(I)R", handler: none },
    Native { name: "BlzGetDoodadRoll", signature: "(I)R", handler: none },
    Native { name: "BlzGetDoodadIsUsingModelAxes", signature: "(I)B", handler: none },
    Native { name: "BlzSetSingleDoodadAnimation", signature: "(ISB)V", handler: animate_doodad },
    Native { name: "BlzSetSingleDoodadColor", signature: "(IHplayercolor;)V", handler: set_doodad_color },
    Native { name: "SetDoodadColor", signature: "(RRRIBHplayercolor;)V", handler: set_doodads_color },
    Native { name: "SetDoodadColorRect", signature: "(Hrect;IHplayercolor;)V", handler: set_doodads_color_rect },
];
