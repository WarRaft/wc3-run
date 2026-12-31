//! Reforged's natives of units and players that 1.26a hasn't, on the
//! game's own functions and fields (docs/reforged-api.md). What the game
//! has no place for (a unit's own name, its team's glow hidden, a player's
//! handicap of revival) is kept here, by the unit's number that a save
//! keeps, and goes in the save with ours. A null unit or player, or one
//! removed, does nothing (0, false).

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// Game.dll's: a unit, a force, a player by its handle, 0 for none
/// (fastcall).
const UNIT_OF: u32 = 0x6F3B_DCB0;
const FORCE_OF: u32 = 0x6F3B_D5F0;
const PLAYER_OF: u32 = 0x6F3B_D4D0;
/// An agent's record by its two numbers (fastcall); a record's kind
/// (`+agl`: an agent), whether it's gone, its object.
const AGENT: u32 = 0x6F03_FA30;
const AGENT_KIND: u32 = 0xC;
const AGENT_GONE: u32 = 0x20;
const AGENT_OBJECT: u32 = 0x54;
const AN_AGENT: u32 = u32::from_be_bytes(*b"+agl");
/// The softfloat product (fastcall: where, a; b), a degree in radians.
const MUL: u32 = 0x6F6E_EE20;
const DEG_TO_RAD: u32 = 0x6FAA_E5E8;

/// A unit's: its numbers as an agent, its flags as a widget (2: it can be
/// selected, 8: invulnerable), its type, its player's colour, its sprite, how many times
/// it's stopped (stuns, pauses), its flags (0x100 dead, 0x100000 a
/// building at work, 0x40000000 no hero's), its life and mana (a value with
/// its limits), its armour (a value, set by its first method) and that
/// value, its attack.
const NUMBERS: u32 = 0xC;
const WIDGET: u32 = 0x20;
const COLOR: u32 = 0x24;
const SPRITE: u32 = 0x28;
const TYPE: u32 = 0x30;
const STOPPED: u32 = 0x54;
const FLAGS: u32 = 0x5C;
pub(super) const LIFE: u32 = 0x98;
pub(super) const MANA: u32 = 0xB8;
const ARMOR: u32 = 0xDC;
const ARMOR_NOW: u32 = 0xE0;
const ATTACK: u32 = 0x1E8;
/// Its methods: its player's number, what moves it, whether it's
/// invulnerable by its kind.
const M_OWNER: u32 = 0x64;
const M_MOVER: u32 = 0xB8;
const M_INVULNERABLE: u32 = 0x11C;
/// An attack's by its weapon, 0 or 1: how many dice, a die's sides, the
/// base damage, the cooldown (8 bytes each).
const DICE: u32 = 0x88;
const SIDES: u32 = 0x94;
const DAMAGE: u32 = 0xA0;
const COOLDOWN: u32 = 0x158;
/// The wait for the next attack: a timer (its method 0x18: what's left,
/// where), begun (thiscall: the timer; the time's pointer, the event, whom
/// it's told, 0, 0) with the event of an attack that may be made again.
const WAIT: u32 = 0x1D8;
const M_LEFT: u32 = 0x18;
const BEGIN: u32 = 0x6F47_78F0;
const MAY_ATTACK: u32 = 0xD01B0;

/// The most a value may be (thiscall: the value, where it goes); set
/// (thiscall: the value, where it's read).
const LIMIT: u32 = 0x6F47_73E0;
const SET_LIMIT: u32 = 0x6F47_7400;
/// What's shown of a unit made anew (fastcall: the unit).
const SHOW_AGAIN: u32 = 0x6F26_FE20;
/// A unit turned (thiscall: what moves it, the angle; at once).
const TURN: u32 = 0x6F47_4830;
/// Where a unit is (thiscall: what moves it, 3 floats).
const PLACE: u32 = 0x6F47_43A0;
/// A unit's ability by its id (thiscall: the unit, the id, of its kind
/// too, by its base, 1, 1), and one taken off (thiscall).
const ABILITY: u32 = 0x6F07_87D0;
const TAKE_ABILITY: u32 = 0x6F07_9CC0;
pub(super) const TIMED_LIFE: u32 = u32::from_be_bytes(*b"BTLF");
/// A unit stopped and let go on (thiscall: the unit, 0; fastcall), a
/// building at work with it.
const STOP: u32 = 0x6F2A_6440;
const GO_ON: u32 = 0x6F28_2B30;
const STOP_WORK: u32 = 0x6F26_E710;
const GO_ON_WORK: u32 = 0x6F26_E730;
/// A type's record of `UnitData.slk` and the like: the table's, the hash
/// (fastcall: where the type is), the record (thiscall: the table, the
/// hash, where the type is), its collision's size, its occluder's height
/// (`occH`).
const TYPES: u32 = 0x6FAB_445C;
const HASH: u32 = 0x6F4C_8520;
const TYPE_RECORD: u32 = 0x6F29_A8C0;
const COLLISION: u32 = 0x19C;
const OCCLUDER: u32 = 0x1F0;

/// A player's technologies: how many of one there are (thiscall: the
/// player, the id, 0x10), one less (thiscall: the player, the id), its
/// record (thiscall: `[player + TECHS]`, the id, made if none) with how
/// many were done, which `SetPlayerTechResearched` counts from.
const TECH_COUNT: u32 = 0x6F40_B340;
const TECH_LESS: u32 = 0x6F40_FDF0;
const TECHS: u32 = 0x2D0;
const TECH_RECORD: u32 = 0x6F40_36B0;
const TECH_DONE: u32 = 0x1C;
/// An upgrade of a player's (fastcall: the id, the player's number; 0:
/// none), its level, its effects on the player's units taken from one
/// level to another (thiscall: the upgrade, from, to).
const UPGRADE_OF: u32 = 0x6F2B_1D50;
const UPGRADE_LEVEL: u32 = 0x2C;
const UPGRADE_CHANGE: u32 = 0x6F2B_3350;
/// `GetPlayerTechCount`, `IsPlayerInForce`: the game's natives.
const N_TECH_COUNT: u32 = 0x6F3C_97A0;
const IN_FORCE: u32 = 0x6F3D_FFC0;
const PLAYER_NUMBER: u32 = 0x30;

/// A type's name (fastcall: the type, which); `GetUnitName`; a hero's own
/// name written (thiscall: the hero's ability, where, how long; the
/// ability's unit).
const TYPE_NAME: u32 = 0x6F32_DBE0;
const N_UNIT_NAME: u32 = 0x6F3C_5950;
const HERO_NAME: u32 = 0x6F20_7BB0;
/// A unit's hero's ability (0 without one); a name's most bytes.
const HERO: u32 = 0x1F0;
const LONGEST_NAME: u32 = 0x100;
const ABILITY_UNIT: u32 = 0x30;
/// Where a unit's name is shown: the panel of one chosen (fastcall: the
/// unit), of its icon among many (thiscall; the unit in it), the hint over
/// the unit (thiscall: it, the unit).
const PANEL: u32 = 0x6F34_6A20;
const ICON: u32 = 0x6F34_AEA0;
const ICON_UNIT: u32 = 0x6A0;
const HINT: u32 = 0x6F35_B970;

/// How long a hero is revived (fastcall: where, the hero).
const REVIVE_TIME: u32 = 0x6F03_0CF0;

/// A sprite's colour of a player (fastcall: the sprite, the player; the
/// colour): its replaceable textures 1, 2 (its glow), as this sets one
/// (fastcall: the sprite, the texture; which). A file's texture (fastcall).
const PLAYER_COLOR: u32 = 0x6F31_4C80;
const REPLACEABLE: u32 = 0x6F4D_32E0;
const WIDGET_COLOR: u32 = 0x6F26_B890;
const TEXTURE: u32 = 0x6F73_2360;

/// A sprite's animations: its model's data and its instance, those of
/// the words (thiscall: the data's, how many, the words, 0, a list), one's
/// interval (fastcall: the instance, which; 32 bytes: its length in ms at
/// +8), how many there are (fastcall).
const SPRITE_MODEL: u32 = 0x30;
const SPRITE_INSTANCE: u32 = 0x20;
const CHOOSE: u32 = 0x6F4D_61F0;
const INTERVAL: u32 = 0x6F50_C370;
const INTERVALS: u32 = 0x6F50_C350;
/// A string's words of animations (ECX the string: at +8 its record, the
/// text's pointer at +0x1C there; EDI a list);
/// a type's own words: how many (fastcall: the type), one (the type,
/// which).
const WORDS: u32 = 0x6F3C_0CE0;
const TYPE_WORDS: u32 = 0x6F32_D3E0;
const TYPE_WORD: u32 = 0x6F32_D460;

/// A unit by what a save keeps of it.
type Id = (u32, u32);

#[derive(Default)]
struct Kept {
    /// Units' names, heroes' own: the guest's text.
    names: HashMap<Id, u32>,
    proper: HashMap<Id, u32>,
    /// The units whose glow is hidden; those not allowed theirs
    /// (`DisallowHeroGlowOnUnit`, saved by `reforged_effects`).
    dim: HashSet<Id>,
    unlit: HashSet<Id>,
    /// The handicap of revival by the player's number, where not 1.
    revive: HashMap<u32, f32>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
/// The unit whose name is being shown: its type, its name (0: none).
static NAMED: (AtomicU32, AtomicU32) = (AtomicU32::new(0), AtomicU32::new(0));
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

/// Room of the guest's for `f`, freed after.
fn with_room<R>(words: u32, f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(words * 4);
    (0..words).for_each(|i| wr(at + i * 4, 0));
    let r = f(at);
    heap::free(at);
    r
}

fn object(cpu: &mut dyn Cpu, of: u32, handle: u32) -> Option<u32> {
    Some(hook::call_fast(cpu, of, handle, 0, &[])).filter(|o| *o != 0)
}

/// The object of an agent's numbers, if it's there still.
fn agent(cpu: &mut dyn Cpu, id: Id) -> Option<u32> {
    let a = hook::call_fast(cpu, AGENT, id.0, id.1, &[]);
    (a != 0 && rd(a + AGENT_KIND) == AN_AGENT && rd(a + AGENT_GONE) == 0).then(|| rd(a + AGENT_OBJECT))
}

fn id_of(unit: u32) -> Id {
    (rd(unit + NUMBERS), rd(unit + NUMBERS + 4))
}

/// The unit of a native's first argument, not one removed.
pub(super) fn unit(c: &mut Call) -> Option<u32> {
    let handle = c.arg(0);
    let u = object(c.cpu, UNIT_OF, handle)?;
    agent(c.cpu, id_of(u)).map(|_| u)
}

fn method(cpu: &mut dyn Cpu, object: u32, m: u32, args: &[u32]) -> u32 {
    let f = rd(rd(object) + m);
    hook::call_fast(cpu, f, object, 0, args)
}

/// A letter A to Z begins a hero's type.
fn is_hero(unit: u32) -> bool {
    ((rd(unit + TYPE) >> 24) as u8).is_ascii_uppercase() && rd(unit + FLAGS) & 0x4000_0000 == 0
}

fn show_again(cpu: &mut dyn Cpu, unit: u32) {
    hook::call_fast(cpu, SHOW_AGAIN, unit, 0, &[]);
}

// Life and mana.

fn limit(c: &mut Call, of: u32) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    most(c.cpu, u, of) as i32 as u32 as u64
}

/// The most of a unit's life or mana.
pub(super) fn most(cpu: &mut dyn Cpu, u: u32, of: u32) -> f32 {
    with_room(1, |at| {
        hook::call_fast(cpu, LIMIT, u + of, 0, &[at]);
        real(at)
    })
}

pub(super) fn set_most(cpu: &mut dyn Cpu, u: u32, of: u32, to: f32) {
    with_room(1, |at| {
        wr(at, to.to_bits());
        hook::call_fast(cpu, SET_LIMIT, u + of, 0, &[at]);
    });
    show_again(cpu, u);
}

fn set_limit(c: &mut Call, of: u32) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let to = c.arg(1) as i32 as f32;
    set_most(c.cpu, u, of, to);
    0
}

fn max_hp(c: &mut Call) -> u64 {
    limit(c, LIFE)
}

fn set_max_hp(c: &mut Call) -> u64 {
    set_limit(c, LIFE)
}

fn max_mana(c: &mut Call) -> u64 {
    limit(c, MANA)
}

fn set_max_mana(c: &mut Call) -> u64 {
    set_limit(c, MANA)
}

// Armour and attack.

fn armor(c: &mut Call) -> u64 {
    unit(c).map_or(0, |u| rd(u + ARMOR_NOW)) as u64
}

fn set_armor(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let to = rd(c.arg(1));
    with_room(1, |at| {
        wr(at, to);
        method(c.cpu, u + ARMOR, 0, &[at, 1]);
    });
    show_again(c.cpu, u);
    0
}

/// The unit and the place of its weapon's value; the weapon is the last
/// argument.
fn weapon(c: &mut Call, of: u32, step: u32, arg: u32) -> Option<(u32, u32)> {
    let u = unit(c)?;
    let (attack, index) = (rd(u + ATTACK), c.arg(arg));
    (attack != 0 && index < 2).then(|| (u, attack + of + index * step))
}

fn weapon_value(c: &mut Call, of: u32, step: u32) -> u64 {
    weapon(c, of, step, 1).map_or(0, |(_, at)| rd(at)) as u64
}

fn set_weapon(c: &mut Call, of: u32) -> u64 {
    let to = c.arg(1);
    if let Some((u, at)) = weapon(c, of, 4, 2) {
        wr(at, to);
        show_again(c.cpu, u);
    }
    0
}

fn dice(c: &mut Call) -> u64 {
    weapon_value(c, DICE, 4)
}

fn set_dice(c: &mut Call) -> u64 {
    set_weapon(c, DICE)
}

fn sides(c: &mut Call) -> u64 {
    weapon_value(c, SIDES, 4)
}

fn set_sides(c: &mut Call) -> u64 {
    set_weapon(c, SIDES)
}

fn base_damage(c: &mut Call) -> u64 {
    weapon_value(c, DAMAGE, 4)
}

fn set_base_damage(c: &mut Call) -> u64 {
    set_weapon(c, DAMAGE)
}

fn cooldown(c: &mut Call) -> u64 {
    weapon_value(c, COOLDOWN, 8)
}

fn set_cooldown(c: &mut Call) -> u64 {
    let to = rd(c.arg(1));
    if let Some((u, at)) = weapon(c, COOLDOWN, 8, 2) {
        wr(at, to);
        show_again(c.cpu, u);
    }
    0
}

/// The wait after an attack ends now, as if by itself.
fn reset_attack(c: &mut Call) -> u64 {
    if let Some((u, _)) = weapon(c, COOLDOWN, 8, 1) {
        let attack = rd(u + ATTACK);
        with_room(1, |at| {
            method(c.cpu, attack + WAIT, M_LEFT, &[at]);
            if real(at) > 0.0 {
                wr(at, 0);
                hook::call_fast(c.cpu, BEGIN, attack + WAIT, 0, &[at, MAY_ATTACK, attack, 0, 0]);
            }
        });
    }
    0
}

// What a unit is.

fn alive(c: &mut Call) -> u64 {
    unit(c).is_some_and(|u| rd(u + FLAGS) & 0x100 == 0) as u64
}

pub(super) fn invulnerable(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    (rd(u + WIDGET) & 8 != 0 || method(c.cpu, u, M_INVULNERABLE, &[]) != 0) as u64
}

fn selectable(c: &mut Call) -> u64 {
    unit(c).is_some_and(|u| rd(u + WIDGET) & 2 != 0) as u64
}

/// What the unit's type has at `field`, 0 without a record of it.
fn of_type(cpu: &mut dyn Cpu, unit: u32, field: u32) -> u32 {
    let at = unit + TYPE;
    let hash = hook::call_fast(cpu, HASH, at, 0, &[]);
    let r = hook::call_fast(cpu, TYPE_RECORD, TYPES, 0, &[hash, at]);
    if r == 0 { 0 } else { rd(r + field) }
}

fn collision(c: &mut Call) -> u64 {
    unit(c).map_or(0, |u| of_type(c.cpu, u, COLLISION)) as u64
}

// Its place.

/// The height of the ground (water, what's walked on) under the unit with
/// its type's occluder's, as Reforged's; how high it flies isn't in it.
fn z(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let mover = method(c.cpu, u, M_MOVER, &[]);
    let ground = with_room(3, |at| {
        hook::call_fast(c.cpu, PLACE, mover, 0, &[at]);
        ground(c.cpu, at)
    });
    (ground + f32::from_bits(of_type(c.cpu, u, OCCLUDER))).to_bits() as u64
}

/// The ground's height at the point whose x, y are at `at`: a function's
/// result is in the FPU, so `fstp dword [out]` after it.
pub(super) fn ground(cpu: &mut dyn Cpu, at: u32) -> f32 {
    const HEIGHT: u32 = 0x6F24_F3E0;
    static STUB: AtomicU32 = AtomicU32::new(0);
    let mut stub = STUB.load(Ordering::Relaxed);
    if stub == 0 {
        // (x, y, out): push 1, y, x; edx 0, ecx -1; call; fstp [out]. ESP
        // is put back from EBP, whoever pops the arguments.
        let Ok(page) = mem::map(0, 0x1000, true) else { return 0.0 };
        let mut code = vec![0x55, 0x89, 0xE5, 0x6A, 0x01, 0xFF, 0x75, 0x0C, 0xFF, 0x75, 0x08, 0x31, 0xD2, 0x83, 0xC9, 0xFF, 0xE8];
        code.extend(HEIGHT.wrapping_sub(page + code.len() as u32 + 4).to_le_bytes());
        code.extend([0x8B, 0x45, 0x10, 0xD9, 0x18, 0x89, 0xEC, 0x5D, 0xC3]);
        unsafe { mem::write(page, &code) };
        STUB.store(page, Ordering::Relaxed);
        stub = page;
    }
    cpu.call(stub, &[rd(at), rd(at + 4), at + 8]);
    real(at + 8)
}

pub(super) fn face_now(c: &mut Call) -> u64 {
    if let Some(u) = unit(c) {
        let degrees = c.arg(1);
        face(c.cpu, u, degrees);
    }
    0
}

/// Turned at once (`degrees`: where the real is).
pub(super) fn face(cpu: &mut dyn Cpu, u: u32, degrees: u32) {
    let mover = method(cpu, u, M_MOVER, &[]);
    with_room(1, |at| {
        hook::call_fast(cpu, MUL, at, degrees, &[DEG_TO_RAD]);
        hook::call_fast(cpu, TURN, mover, 0, &[at, 1]);
    });
}

/// Stopped or let go on, `IsUnitPaused` not told: a count, as a stun's.
fn pause(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let work = rd(u + FLAGS) & 0x10_0000 != 0;
    if c.arg(1) != 0 {
        if work {
            hook::call_fast(c.cpu, STOP_WORK, u, 0, &[]);
        }
        hook::call_fast(c.cpu, STOP, u, 0, &[0]);
    } else if rd(u + STOPPED) as i32 > 0 {
        if work {
            hook::call_fast(c.cpu, GO_ON_WORK, u, 0, &[]);
        }
        hook::call_fast(c.cpu, GO_ON, u, 0, &[]);
    }
    show_again(c.cpu, u);
    0
}

fn cancel_timed_life(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let a = hook::call_fast(c.cpu, ABILITY, u, 0, &[TIMED_LIFE, 1, 0, 1, 1]);
    if a != 0 {
        hook::call_fast(c.cpu, TAKE_ABILITY, u, 0, &[a]);
        show_again(c.cpu, u);
    }
    0
}

// Names.

fn name(c: &mut Call, proper: bool) -> u64 {
    if let Some(u) = unit(c) {
        let s = c.arg(1);
        let to = super::frames::text(c.cpu, s);
        name_it(c.cpu, u, &to, proper);
    }
    0
}

/// A unit's name, or a hero's own; false for no hero.
pub fn name_it(cpu: &mut dyn Cpu, u: u32, to: &str, proper: bool) -> bool {
    if proper && !is_hero(u) {
        return false;
    }
    let id = id_of(u);
    let old = kept(|k| {
        let names = if proper { &mut k.proper } else { &mut k.names };
        names.insert(id, super::frames::guest_cstr(to))
    });
    // (A text shown keeps no pointer to it.)
    old.map(heap::free);
    switch(true);
    show_again(cpu, u);
    true
}

/// A unit's name, a hero's own ("" for another).
pub(super) fn names(cpu: &mut dyn Cpu, u: u32) -> [String; 2] {
    let chars = |at: u32| if at == 0 { String::new() } else { unsafe { mem::read_text(at) } };
    let name = match kept(|k| k.names.get(&id_of(u)).copied()) {
        Some(t) => t,
        None => hook::call_fast(cpu, TYPE_NAME, rd(u + TYPE), 0, &[]),
    };
    let hero = rd(u + HERO);
    let mut proper = String::new();
    if is_hero(u) && hero != 0 {
        let to = heap::alloc(LONGEST_NAME);
        unsafe { mem::write_u32(to, 0) };
        hook::call_fast(cpu, HERO_NAME, hero, 0, &[to, LONGEST_NAME]);
        proper = chars(to);
        heap::free(to);
    }
    [chars(name), proper]
}

fn set_name(c: &mut Call) -> u64 {
    name(c, false)
}

fn set_proper_name(c: &mut Call) -> u64 {
    name(c, true)
}

/// `original` with the unit's name given for its type's.
fn naming(cpu: &mut dyn Cpu, unit: u32, original: impl FnOnce(&mut dyn Cpu) -> u32) -> u32 {
    let text = if unit == 0 { None } else { kept(|k| k.names.get(&id_of(unit)).copied()) };
    let Some(text) = text else { return original(cpu) };
    let was = (NAMED.0.swap(rd(unit + TYPE), Ordering::Relaxed), NAMED.1.swap(text, Ordering::Relaxed));
    let r = original(cpu);
    NAMED.0.store(was.0, Ordering::Relaxed);
    NAMED.1.store(was.1, Ordering::Relaxed);
    r
}

fn on_unit_name(c: &mut Call, original: u32) -> u32 {
    let handle = c.arg(0);
    let u = object(c.cpu, UNIT_OF, handle).unwrap_or(0);
    naming(c.cpu, u, |cpu| cpu.call(original, &[handle]))
}

fn on_panel(c: &mut Call, original: u32) -> u32 {
    let (u, edx) = (c.ecx, c.edx);
    naming(c.cpu, u, |cpu| hook::call_fast(cpu, original, u, edx, &[]))
}

fn on_icon(c: &mut Call, original: u32) -> u32 {
    let (icon, edx, args) = (c.ecx, c.edx, [c.arg(0), c.arg(1), c.arg(2)]);
    naming(c.cpu, rd(icon + ICON_UNIT), |cpu| hook::call_fast(cpu, original, icon, edx, &args))
}

fn on_hint(c: &mut Call, original: u32) -> u32 {
    let (hint, edx, of) = (c.ecx, c.edx, c.arg(0));
    // What's under the mouse may be an item or a tree: no name of ours.
    naming(c.cpu, of, |cpu| hook::call_fast(cpu, original, hint, edx, &[of]))
}

fn on_type_name(c: &mut Call, original: u32) -> u32 {
    let (ecx, edx) = (c.ecx, c.edx);
    let named = NAMED.1.load(Ordering::Relaxed);
    if named != 0 && NAMED.0.load(Ordering::Relaxed) == ecx { named } else { hook::call_fast(c.cpu, original, ecx, edx, &[]) }
}

fn on_hero_name(c: &mut Call, original: u32) -> u32 {
    let (ability, edx, args) = (c.ecx, c.edx, [c.arg(0), c.arg(1)]);
    let u = rd(ability + ABILITY_UNIT);
    let text = if u == 0 { None } else { kept(|k| k.proper.get(&id_of(u)).copied()) };
    let Some(text) = text else { return hook::call_fast(c.cpu, original, ability, edx, &args) };
    let mut t = unsafe { mem::read_text(text) }.into_bytes();
    t.truncate((args[1] as usize).saturating_sub(1));
    t.push(0);
    unsafe { mem::write(args[0], &t) };
    0
}

// The team's glow.

/// Nothing of a glow: it's added to the picture, so black.
fn no_glow(cpu: &mut dyn Cpu, sprite: u32) {
    let path = super::frames::guest_cstr("Textures\\Black32.blp");
    let texture = hook::call_fast(cpu, TEXTURE, path, 0, &[0, 1]);
    heap::free(path);
    hook::call_fast(cpu, REPLACEABLE, sprite, texture, &[2]);
}

fn team_glow(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let show = c.arg(1) != 0;
    light(c.cpu, u, show, |k| &mut k.dim);
    0
}

/// A unit's glow shown or hidden for one of the two reasons, hidden while
/// there's either.
fn light(cpu: &mut dyn Cpu, u: u32, show: bool, why: impl FnOnce(&mut Kept) -> &mut HashSet<Id>) {
    let (id, sprite) = (id_of(u), rd(u + SPRITE));
    let shown = kept(|k| {
        let set = why(k);
        let changed = if show { set.remove(&id) } else { set.insert(id) };
        changed && !k.dim.contains(&id) && !k.unlit.contains(&id)
    });
    if show {
        if shown && sprite != 0 {
            let owner = method(cpu, u, M_OWNER, &[]);
            hook::call_fast(cpu, WIDGET_COLOR, u, 0, &[owner, rd(u + COLOR) & 0xFF]);
        }
    } else {
        switch(true);
        if sprite != 0 {
            no_glow(cpu, sprite);
        }
    }
}

pub(super) fn allow_glow(cpu: &mut dyn Cpu, u: u32, allow: bool) {
    light(cpu, u, allow, |k| &mut k.unlit);
}

pub(super) fn glow_allowed(u: u32) -> bool {
    !kept(|k| k.unlit.contains(&id_of(u)))
}

pub(super) fn save_glow(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    kept(|k| {
        saved::u32(w, k.unlit.len() as u32);
        for id in &k.unlit {
            saved::u32(w, id.0);
            saved::u32(w, id.1);
        }
    })
}

/// (After this file's own `load`.)
pub(super) fn load_glow(cpu: &mut dyn Cpu, r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        if let Some(u) = agent(cpu, id).filter(|u| *u != 0) {
            allow_glow(cpu, u, false);
        }
    }
    Ok(())
}

/// A sprite given a player's colour: a hidden glow hidden again.
fn on_player_color(c: &mut Call, original: u32) -> u32 {
    let (sprite, edx, color) = (c.ecx, c.edx, c.arg(0));
    let r = hook::call_fast(c.cpu, original, sprite, edx, &[color]);
    let dim: Vec<Id> = kept(|k| k.dim.union(&k.unlit).copied().collect());
    for id in dim {
        if agent(c.cpu, id).is_some_and(|u| u != 0 && rd(u + SPRITE) == sprite) {
            no_glow(c.cpu, sprite);
        }
    }
    r
}

// Animations.

fn length(cpu: &mut dyn Cpu, sprite: u32, index: u32) -> f32 {
    let instance = rd(sprite + SPRITE_INSTANCE);
    if instance == 0 || index >= hook::call_fast(cpu, INTERVALS, instance, 0, &[]) {
        return 0.0;
    }
    with_room(8, |at| {
        if hook::call_fast(cpu, INTERVAL, instance, index, &[at]) == 0 {
            return 0.0;
        }
        rd(at + 8) as f32 / 1000.0
    })
}

fn animation_by_index(c: &mut Call) -> u64 {
    let Some(sprite) = unit(c).map(|u| rd(u + SPRITE)).filter(|s| *s != 0) else { return 0 };
    let index = c.arg(1);
    length(c.cpu, sprite, index).to_bits() as u64
}

/// The first of the model's that `SetUnitAnimation` may play for the words.
fn animation(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let sprite = rd(u + SPRITE);
    let model = if sprite == 0 { 0 } else { rd(sprite + SPRITE_MODEL) };
    if model == 0 {
        return 0;
    }
    let s = c.arg(1);
    let s = super::frames::text(c.cpu, s);
    let mut words = words(c.cpu, &s);
    if words.is_empty() {
        return 0;
    }
    let own = hook::call_fast(c.cpu, TYPE_WORDS, rd(u + TYPE), 0, &[]);
    for i in 0..own.min(ROOM - words.len() as u32) {
        words.push(hook::call_fast(c.cpu, TYPE_WORD, rd(u + TYPE), i, &[]));
    }
    let first = with_room(4 + 2 * ROOM, |found| {
        let list = found + (4 + ROOM) * 4;
        wr(found, ROOM);
        wr(found + 8, found + 16);
        words.iter().zip(0..).for_each(|(&w, i)| wr(list + i * 4, w));
        hook::call_fast(c.cpu, CHOOSE, model + 0x18, 0, &[words.len() as u32, list, 0, found]);
        (rd(found + 4) != 0).then(|| rd(rd(found + 8)))
    });
    first.map_or(0, |i| length(c.cpu, sprite, i).to_bits()) as u64
}

/// The most words of a text looked at.
const ROOM: u32 = 64;

/// The numbers of a text's words of animations, those the game knows.
pub(super) fn words(cpu: &mut dyn Cpu, text: &str) -> Vec<u32> {
    let text = super::frames::guest_cstr(text);
    let found = with_room(4 + ROOM + 3 + 8, |list| {
        let string = list + (4 + ROOM) * 4;
        wr(string + 8, string + 12);
        wr(string + 12 + 0x1C, text);
        wr(list, ROOM);
        wr(list + 8, list + 16);
        hook::call_regs(cpu, WORDS, hook::Regs32 { ecx: string, edx: 0, ebx: 0, esi: 0, edi: list }, &[]);
        (0..rd(list + 4)).take_while(|&i| i < ROOM).map(|i| rd(list + 16 + i * 4)).collect()
    });
    heap::free(text);
    found
}

// Players.

fn force_has(c: &mut Call) -> u64 {
    let (force, player) = (c.arg(0), c.arg(1));
    let (Some(f), Some(p)) = (object(c.cpu, FORCE_OF, force), object(c.cpu, PLAYER_OF, player)) else { return 0 };
    (hook::call_fast(c.cpu, IN_FORCE, f, 0, &[p]) != 0) as u64
}

fn less_tech(c: &mut Call) -> u64 {
    let (player, tech, levels) = (c.arg(0), c.arg(1), c.arg(2) as i32);
    let Some(p) = object(c.cpu, PLAYER_OF, player) else { return 0 };
    for _ in 0..levels.max(0) {
        if hook::call_fast(c.cpu, TECH_COUNT, p, 0, &[tech, 0x10]) as i32 <= 0 {
            break;
        }
        hook::call_fast(c.cpu, TECH_LESS, p, 0, &[tech]);
        let upgrade = hook::call_fast(c.cpu, UPGRADE_OF, tech, rd(p + PLAYER_NUMBER) & 0xFF, &[]);
        let level = if upgrade == 0 { 0 } else { rd(upgrade + UPGRADE_LEVEL) };
        if level as i32 > 0 {
            hook::call_fast(c.cpu, UPGRADE_CHANGE, upgrade, 0, &[level, level - 1]);
            wr(upgrade + UPGRADE_LEVEL, level - 1);
        }
        let r = hook::call_fast(c.cpu, TECH_RECORD, rd(p + TECHS), 0, &[tech, 1]);
        wr(r + TECH_DONE, (rd(r + TECH_DONE) as i32 - 1).max(0) as u32);
    }
    0
}

/// By the technologies a town hall of each tier stands for, `TWN1` to
/// `TWN9`: one of the second tier stands for the first too, counts twice.
fn town_halls(c: &mut Call) -> u64 {
    let player = c.arg(0);
    if object(c.cpu, PLAYER_OF, player).is_none() {
        return 0;
    }
    (1..=9u32).map(|i| c.cpu.call(N_TECH_COUNT, &[player, u32::from_be_bytes(*b"TWN0") + i, 0])).sum::<u32>() as u64
}

fn player_number(c: &mut Call) -> Option<u32> {
    let player = c.arg(0);
    object(c.cpu, PLAYER_OF, player).map(|p| rd(p + PLAYER_NUMBER) & 0xFF)
}

fn revive(c: &mut Call) -> u64 {
    let Some(p) = player_number(c) else { return 0 };
    kept(|k| k.revive.get(&p).copied()).unwrap_or(1.0).to_bits() as u64
}

fn set_revive(c: &mut Call) -> u64 {
    let to = real(c.arg(1));
    if let Some(p) = player_number(c) {
        kept(|k| k.revive.insert(p, to));
        switch(true);
    }
    0
}

fn on_revive_time(c: &mut Call, original: u32) -> u32 {
    let (out, hero) = (c.ecx, c.edx);
    let r = hook::call_fast(c.cpu, original, out, hero, &[]);
    let owner = method(c.cpu, hero, M_OWNER, &[]) & 0xFF;
    if let Some(by) = kept(|k| k.revive.get(&owner).copied()) {
        with_room(1, |at| {
            wr(at, by.to_bits());
            hook::call_fast(c.cpu, MUL, out, out, &[at]);
        });
    }
    r
}

// The hooks, the save.

type Around = fn(&mut Call, u32) -> u32;

/// Where what's kept here is asked of the game (off till something is).
const AROUND: &[(u32, u16, Around)] = &[
    (TYPE_NAME, 0, on_type_name),
    (N_UNIT_NAME, 0, on_unit_name),
    (HERO_NAME, 8, on_hero_name),
    (PANEL, 0, on_panel),
    (ICON, 12, on_icon),
    (HINT, 4, on_hint),
    (PLAYER_COLOR, 4, on_player_color),
    (REVIVE_TIME, 0, on_revive_time),
];

pub fn install(cpu: &mut dyn Cpu) {
    for &(at, pop, f) in AROUND {
        let original = std::sync::Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, false) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                HOOKS.lock().unwrap().push(sw);
            }
            Err(e) => log::error!("units: the hook at {at:#x}: {e}"),
        }
    }
}

fn switch(on: bool) {
    HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
}

/// Another game: nothing kept.
pub fn forget() {
    let k = KEPT.lock().unwrap().take();
    if let Some(k) = k {
        k.names.into_values().chain(k.proper.into_values()).for_each(|t| {
            heap::free(t);
        });
        switch(false);
    }
}

pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    kept(|k| {
        for names in [&k.names, &k.proper] {
            saved::u32(w, names.len() as u32);
            for (id, text) in names {
                saved::u32(w, id.0);
                saved::u32(w, id.1);
                saved::bytes(w, unsafe { mem::read_text(*text) }.as_bytes());
            }
        }
        saved::u32(w, k.dim.len() as u32);
        for id in &k.dim {
            saved::u32(w, id.0);
            saved::u32(w, id.1);
        }
        saved::u32(w, k.revive.len() as u32);
        for (p, v) in &k.revive {
            saved::u32(w, *p);
            saved::u32(w, v.to_bits());
        }
    })
}

pub fn load(cpu: &mut dyn Cpu, r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    forget();
    let mut k = Kept::default();
    for names in [&mut k.names, &mut k.proper] {
        for _ in 0..r.u32()? {
            let id = (r.u32()?, r.u32()?);
            names.insert(id, super::frames::guest_cstr(r.bytes()?));
        }
    }
    for _ in 0..r.u32()? {
        k.dim.insert((r.u32()?, r.u32()?));
    }
    for _ in 0..r.u32()? {
        k.revive.insert(r.u32()?, f32::from_bits(r.u32()?));
    }
    if k.names.is_empty() && k.proper.is_empty() && k.dim.is_empty() && k.revive.is_empty() {
        return Ok(());
    }
    let dim: Vec<Id> = k.dim.iter().copied().collect();
    *KEPT.lock().unwrap() = Some(k);
    switch(true);
    for id in dim {
        if let Some(sprite) = agent(cpu, id).filter(|u| *u != 0).map(|u| rd(u + SPRITE)).filter(|s| *s != 0) {
            no_glow(cpu, sprite);
        }
    }
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzGetLocalUnitZ", signature: "(Hunit;)R", handler: z },
    Native { name: "BlzGetUnitZ", signature: "(Hunit;)R", handler: z },
    Native { name: "BlzGetUnitArmor", signature: "(Hunit;)R", handler: armor },
    Native { name: "BlzSetUnitArmor", signature: "(Hunit;R)V", handler: set_armor },
    Native { name: "BlzGetUnitCollisionSize", signature: "(Hunit;)R", handler: collision },
    Native { name: "BlzGetUnitDiceNumber", signature: "(Hunit;I)I", handler: dice },
    Native { name: "BlzSetUnitDiceNumber", signature: "(Hunit;II)V", handler: set_dice },
    Native { name: "BlzGetUnitDiceSides", signature: "(Hunit;I)I", handler: sides },
    Native { name: "BlzSetUnitDiceSides", signature: "(Hunit;II)V", handler: set_sides },
    Native { name: "BlzGetUnitBaseDamage", signature: "(Hunit;I)I", handler: base_damage },
    Native { name: "BlzSetUnitBaseDamage", signature: "(Hunit;II)V", handler: set_base_damage },
    Native { name: "BlzGetUnitAttackCooldown", signature: "(Hunit;I)R", handler: cooldown },
    Native { name: "BlzSetUnitAttackCooldown", signature: "(Hunit;RI)V", handler: set_cooldown },
    Native { name: "BlzResetUnitAttack", signature: "(Hunit;I)V", handler: reset_attack },
    Native { name: "BlzGetUnitMaxHP", signature: "(Hunit;)I", handler: max_hp },
    Native { name: "BlzSetUnitMaxHP", signature: "(Hunit;I)V", handler: set_max_hp },
    Native { name: "BlzGetUnitMaxMana", signature: "(Hunit;)I", handler: max_mana },
    Native { name: "BlzSetUnitMaxMana", signature: "(Hunit;I)V", handler: set_max_mana },
    Native { name: "BlzIsUnitInvulnerable", signature: "(Hunit;)B", handler: invulnerable },
    Native { name: "BlzIsUnitSelectable", signature: "(Hunit;)B", handler: selectable },
    Native { name: "BlzUnitIsAlive", signature: "(Hunit;)B", handler: alive },
    Native { name: "BlzPauseUnitEx", signature: "(Hunit;B)V", handler: pause },
    Native { name: "BlzSetUnitFacingEx", signature: "(Hunit;R)V", handler: face_now },
    Native { name: "BlzSetUnitName", signature: "(Hunit;S)V", handler: set_name },
    Native { name: "BlzSetHeroProperName", signature: "(Hunit;S)V", handler: set_proper_name },
    Native { name: "BlzShowUnitTeamGlow", signature: "(Hunit;B)V", handler: team_glow },
    Native { name: "BlzUnitCancelTimedLife", signature: "(Hunit;)V", handler: cancel_timed_life },
    Native { name: "BlzGetUnitAnimationDuration", signature: "(Hunit;S)R", handler: animation },
    Native { name: "BlzGetUnitAnimationDurationByIndex", signature: "(Hunit;I)R", handler: animation_by_index },
    Native { name: "BlzForceHasPlayer", signature: "(Hforce;Hplayer;)B", handler: force_has },
    Native { name: "BlzDecPlayerTechResearched", signature: "(Hplayer;II)V", handler: less_tech },
    Native { name: "BlzGetPlayerTownHallCount", signature: "(Hplayer;)I", handler: town_halls },
    Native { name: "GetPlayerHandicapReviveTime", signature: "(Hplayer;)R", handler: revive },
    Native { name: "SetPlayerHandicapReviveTime", signature: "(Hplayer;R)V", handler: set_revive },
];
