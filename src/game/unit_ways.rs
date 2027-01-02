//! UjAPI's natives of how a unit fights, goes, gathers, carries, and of its
//! orders' list: an attack begun, landed, cut by hand; the path's search and
//! what's in its way; a type changed; its upgrades (docs/ujapi.md). It's
//! the game's own state, so a save has it; only an inventory's ranges are
//! ours (the game has them one for all) and saved with the script's. A null
//! unit or one removed: 0, nothing.
//!
//! Where ours isn't UjAPI's: resources are read and set (its: 0 always); the
//! part of a magic damage Elune's grace takes off is told as such (its: what
//! gets through); an attack on a point is an order to attack ground; an item
//! put in another slot leaves the one it was in; an order removed is removed
//! (its falls).

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::hook::Switch;
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

use super::handlelists::{ITEM, UNIT, is_a, object};
use super::projectiles::position_of;
use super::reforged_abilities::{agent, id_of, referred};
use super::reforged_unit_fields as fields;
use super::reforged_units::unit;
use super::unit_stats;

// A unit.
const TYPE: u32 = 0x30;
const STATE: u32 = 0x5C;
const DEAD: u32 = 0x100;
const ARMOUR_NOW: u32 = 0xE0;
const ATTACK: u32 = 0x1E8;
const MOVES: u32 = 0x1EC;
const INVENTORY: u32 = 0x1F8;
const OVERHEAD: u32 = 0x2CC;

// Its orders: the first, the last, how many; an order's flags, id, next.
const FIRST: u32 = 0x19C;
const LAST: u32 = 0x1A8;
const ORDERS: u32 = 0x1B4;
const O_FLAGS: u32 = 0x20;
pub(super) const O_ID: u32 = 0x24;
pub(super) const O_NEXT: u32 = 0x2C;
/// Waits its turn.
const O_QUEUED: u32 = 4;
/// What holds a paused one.
const STUNNED: u32 = 851973;
const M_GONE: u32 = 0x5C;
/// An agent's number put somewhere (thiscall: where; the agent, 0 none).
const NUMBER_OF: u32 = 0x6F04_19C0;
const END_TASKS: u32 = 0x6F29_64E0;
const GO_ON: u32 = 0x6F29_ED60;
const BEGIN: u32 = 0x6F29_DFF0;
const STOP: u32 = 0x6F2A_4B80;

/// How far a unit takes, drops, gives, pawns its items: the game's constants
/// (fastcall: where, their section; the name, 0).
const CONSTANT: u32 = 0x6F00_9EE0;
const SECTION: u32 = 0x6F87_5DE0;
const RANGES: [u32; 4] = [0x6F8B_4D34, 0x6F8B_4D14, 0x6F8B_4D24, 0x6F87_711C];
/// What asks for them (thiscall: the inventory; the event): the orders to
/// drop and give, to pick up, the item reached.
const ASK: [u32; 3] = [0x6F0F_9450, 0x6F0F_10E0, 0x6F0F_D1B0];
const SLOTS: u32 = 0x6C;
/// (thiscall: the inventory; the item): its slot, -1; out of it. (Thiscall:
/// the unit; the item, a slot, 1 its sound, 0.)
const SLOT_OF: u32 = 0x6F0F_0F40;
const TAKE_OUT: u32 = 0x6F0F_0F80;
const PUT_IN: u32 = 0x6F28_2D90;
const NO_SLOT: u32 = u32::MAX;

/// What's added to a unit's numbers and taken from them (thiscall: the unit;
/// two records), a record begun (thiscall); in it the damage, the armour.
const ADDED: u32 = 0x6F07_7FA0;
const RECORD: u32 = 0x6F07_7E80;
const RECORD_SIZE: u32 = 0x5C;
pub(super) const R_DAMAGE: u32 = 4;
pub(super) const R_ARMOUR: u32 = 0x24;
const REDUCTION: u32 = 0x6F26_D270;

/// (thiscall: it; the id, of its kind too, by its base's id, 1, 1.)
const ABILITY: u32 = 0x6F07_87D0;
const LEVEL: u32 = 0x50;
/// An ability's data at its level (thiscall: it; the real's place, the
/// level): the second, the fifth.
const DATA_B: u32 = 0x6F02_EA50;
const DATA_E: u32 = 0x6F02_EBA0;

// What gathers: by its kind, a peasant's (gold and lumber), a ghoul's, a
// wisp's: how much of gold it holds, of lumber, has now, takes at once.
const H_GOLD: u32 = 0x194;
const H_LUMBER: u32 = 0x198;
const H_HAS: u32 = 0x1C4;
const H_AT_ONCE: u32 = 0x1D8;
/// A wisp's: how long it takes (a value, its real at +4), how much a time.
const W_TIME: u32 = 0x194;
const W_AT_ONCE: u32 = 0x1A4;

// What strikes.
const A_FLAGS: u32 = 0x20;
const A_WEAPON: u32 = 0x2B8;
const A_TARGET: u32 = 0x6C;
const A_AT_GROUND: u32 = 0x200;
/// How far past its range the blow still lands (8 bytes a weapon).
const A_FARTHER: u32 = 0x26C;
/// Its timers and the events they give: it may strike again, the blow lands,
/// the arm's back.
const COOLDOWN: (u32, u32) = (0x1D8, 0xD_01B0);
const POINT: (u32, u32) = (0x1EC, 0xD_01B1);
const BACKSWING: (u32, u32) = (0x200, 0xD_01B2);
/// By UjAPI's numbers: until it reacts, .., it guards, looks for a target,
/// is out of a fight.
const TIMERS: [(u32, u32); 7] = [(0x1C4, 0xD_01AF), COOLDOWN, POINT, BACKSWING, (0x280, 0xD_01AE), (0x294, 0xD_01AD), (0x3D8, 0xD_01BD)];
/// Their methods (thiscall: where): how long it is, what's left.
const T_WHOLE: u32 = 0x10;
const T_LEFT: u32 = 0x18;
const TIMER_BEGIN: u32 = 0x6F47_78F0;
const TIMER_STOP: u32 = 0x6F47_7D30;
/// Its tasks: at a target; at a point, and what begins it (thiscall: the
/// ability; the event, whose task has the point at +0x38 and +0x40).
const AT_TARGET: u32 = 0xD_0168;
const AT_POINT: (u32, u32) = (0x6F0C_C620, 0xD_0169);
/// To be this near a target; to wait for the attack to begin.
const NEAR: u32 = 0xD_016F;
const WAIT: u32 = 0xD_0163;
/// A task put before a unit's (thiscall: the unit; which, a target, how far
/// from it, 0); one of nothing (which).
const ADD_TASK: u32 = 0x6F29_5EE0;
const ADD_PLAIN: u32 = 0x6F29_5AC0;
/// The weapon for a target (thiscall: the attack; it, where), how far one
/// reaches (where, which); the least it's taken for.
const WHICH: u32 = 0x6F0C_93E0;
const REACH: u32 = 0x6F0C_6B30;
const NEAREST: u32 = 0x6FAB_006C;
const ZERO: u32 = 0x6FAA_E470;
/// How long between its blows (thiscall: it; the place, the weapon); the
/// swing's timers begun (thiscall: it; the cooldown, 1 the blow's too), its
/// animation (thiscall: it; the unit); the blow (fastcall); all ended
/// (fastcall).
const BETWEEN: u32 = 0x6F0C_8D70;
const SWING: u32 = 0x6F0C_B9E0;
const ANIMATE: u32 = 0x6F0C_8930;
const BLOW: u32 = 0x6F0D_0D30;
const CUT: u32 = 0x6F0C_8B90;
/// Whether a weapon of its strikes the ground (thiscall: it; which, 1).
const AT_GROUND: u32 = 0x6F0C_7160;
const ATTACK_GROUND: u32 = 851984;
const N_POINT_ORDER: u32 = 0x6F3C_8940;

/// The one that moves: 1 if it turns and doesn't go.
const TURNS_ONLY: u32 = 0x7C;
/// The mover's agent: what it is to the others' ways, its own search.
const FOOTPRINT: u32 = 0x98;
const F_IS: u32 = 0x34;
const PATH: u32 = 0xA8;
/// A search's: how many cells at most, the wide one, the fine one (16 bits
/// each); its way of going (the two highest bits); what it looks at in the
/// cells, a bit of a type, for both.
const P_LIMITS: u32 = 0x84;
const LIMITS: [u32; 2] = [700, 400];
const P_WAY: u32 = 0x88;
const P_LOOKS: u32 = 0x9C;
/// The way of going set, the path begun anew (thiscall: the search; 0 to 3).
const SET_WAY: u32 = 0x6F49_DFF0;
/// A unit's methods: what it is to the others, it put somewhere.
const M_IN_THE_WAY: u32 = 0x15C;
const M_PUT: u32 = 0x180;
const M_WHERE: u32 = 0xB8;
/// Where a mover is, turned (thiscall: it; an angle, 0).
const TURN_NOW: u32 = 0x6F47_4830;
const N_FACING: u32 = 0x6F3C_5AF0;

const LOCATION_X: u32 = 0x6F3C_0E10;
const LOCATION_Y: u32 = 0x6F3C_0E30;

/// A type changed (thiscall: the unit; the type, how, life, mana by what's
/// there, the states to keep them by, the size, the abilities, an ability,
/// a building's animation anew).
const CHANGE_TYPE: u32 = 0x6F2A_1F20;
/// How: counted among the player's, its food too.
const COUNTED: u32 = 0x102;
/// Life and mana more or less by as much as the most is.
const DIFFERENCE: u32 = 2;
const IS_UNIT: u32 = 0x6F29_D2F0;

/// Dawn, dusk come for a unit (fastcall).
const DAWN: u32 = 0x6F2A_0330;
const DUSK: u32 = 0x6F2A_0420;
/// The owner's upgrades put on a unit, taken off (fastcall).
const UPGRADES_ON: u32 = 0x6F2B_34A0;
const UPGRADES_OFF: u32 = 0x6F2B_34D0;
/// Those near called (fastcall: who struck, the struck by their players'
/// numbers; x's place, y's, how far more).
const CALL: u32 = 0x6F2A_3EA0;
const M_OWNER: u32 = 0xEC;
/// Shown to players through the fog (thiscall: the unit; their bits, how
/// long at least).
const FLASH: u32 = 0x6F29_6A40;
const PANEL: u32 = 0x6F26_FE50;
/// The interface (fastcall: 0, 0), its world's frame: that one's rectangle
/// (the least y, x, the most). Its camera told the device (fastcall), what
/// was told last and by what it's told (fastcall: 16 reals, 12), the two in
/// one (fastcall: where to). The game's own of a place on the screen goes by
/// what the device was told last: right as the world is drawn, and then not.
const INTERFACE: u32 = 0x6F30_0710;
const WORLD: u32 = 0x3BC;
const RECTANGLE: u32 = 0x12C;
const TELL_CAMERA: u32 = 0x6F60_72C0;
const PROJECTION: [u32; 2] = [0x6F52_6700, 0x6F52_6630];
const VIEW: [u32; 2] = [0x6F52_6710, 0x6F52_6650];
const MATRIX: u32 = 0x6F52_6A40;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn real(bits: u32) -> f32 {
    f32::from_bits(bits)
}

/// Words of the guest's for `f`, freed after.
fn with<R>(words: &[u32], f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(words.len() as u32 * 4);
    words.iter().enumerate().for_each(|(i, w)| wr(at + i as u32 * 4, *w));
    let r = f(at);
    heap::free(at);
    r
}

fn method(cpu: &mut dyn Cpu, object: u32, m: u32, args: &[u32]) -> u32 {
    hook::call_fast(cpu, rd(rd(object) + m), object, 0, args)
}

fn given(c: &Call, n: u32) -> Option<u32> {
    Some(rd(c.arg(n))).filter(|v| real(*v).is_finite())
}

fn ability(cpu: &mut dyn Cpu, u: u32, id: &[u8; 4]) -> Option<u32> {
    let id = u32::from_be_bytes(*id);
    Some(hook::call_fast(cpu, ABILITY, u, 0, &[id, 0, 1, 1, 1])).filter(|a| *a != 0)
}

fn part(u: u32, at: u32) -> Option<u32> {
    Some(rd(u + at)).filter(|a| *a != 0)
}

// Inventory.

/// The ranges a script set, by the inventory's numbers (a real's bits).
static SET: Mutex<BTreeMap<(u32, u32), [Option<u32>; 4]>> = Mutex::new(BTreeMap::new());
/// The hooks: on while there are any; the constants' while one's asked.
static ASKED: OnceLock<Vec<Switch>> = OnceLock::new();
static NAMED: OnceLock<Switch> = OnceLock::new();
static NOW: Mutex<Option<[Option<u32>; 4]>> = Mutex::new(None);

/// Nothing of the last game's carried into the next.
pub fn forget() {
    SET.lock().unwrap().clear();
    watch();
}

pub fn save(w: &mut Vec<u8>) {
    let set = SET.lock().unwrap();
    saved::u32(w, set.len() as u32);
    for (id, ranges) in set.iter() {
        [id.0, id.1].into_iter().for_each(|v| saved::u32(w, v));
        ranges.iter().for_each(|r| [r.is_some() as u32, r.unwrap_or(0)].into_iter().for_each(|v| saved::u32(w, v)));
    }
}

pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let mut ranges = [None; 4];
        for range in &mut ranges {
            let (there, v) = (r.u32()? != 0, r.u32()?);
            *range = there.then_some(v);
        }
        // (One removed before the save.)
        if agent(cpu, id).is_some() {
            SET.lock().unwrap().insert(id, ranges);
        }
    }
    watch();
    Ok(())
}

fn watch() {
    let on = !SET.lock().unwrap().is_empty();
    ASKED.get().into_iter().flatten().for_each(|s| hook::set_switch(s, on));
}

pub fn install(cpu: &mut dyn Cpu) {
    let mut asked = Vec::new();
    for (i, at) in ASK.into_iter().enumerate() {
        match hook::switchable(cpu, at, 4, Arc::new(move |c| asks(c, i)), false) {
            Ok(s) => asked.push(s),
            Err(e) => return log::error!("unit ways: {at:#x}: {e}"),
        }
    }
    match hook::switchable(cpu, CONSTANT, 8, Arc::new(constant), false) {
        Ok(s) => _ = NAMED.set(s),
        Err(e) => return log::error!("unit ways: {CONSTANT:#x}: {e}"),
    }
    _ = ASKED.set(asked);
}

/// One of the three, the constants meanwhile the unit's own.
fn asks(c: &mut Call, i: usize) -> u64 {
    let (bag, event) = (c.ecx, c.arg(0));
    let set = SET.lock().unwrap().get(&id_of(bag)).copied();
    let (original, named) = (ASKED.get().expect("hooked")[i].original, NAMED.get().expect("hooked"));
    // (What it tells may have a script order another.)
    let before = std::mem::replace(&mut *NOW.lock().unwrap(), set);
    hook::set_switch(named, set.is_some());
    let r = hook::call_fast(c.cpu, original, bag, c.edx, &[event]);
    hook::set_switch(named, before.is_some());
    *NOW.lock().unwrap() = before;
    r as u64
}

fn constant(c: &mut Call) -> u64 {
    let (at, name) = (c.ecx, c.arg(0));
    let ours = NOW.lock().unwrap().and_then(|now| RANGES.iter().position(|r| *r == name).and_then(|i| now[i]));
    if let Some(v) = ours {
        wr(at, v);
        return at as u64;
    }
    let args = [name, c.arg(1)];
    hook::call_fast(c.cpu, NAMED.get().expect("hooked").original, at, c.edx, &args) as u64
}

fn range(c: &mut Call) -> Option<((u32, u32), usize)> {
    let which = c.arg(1) as usize;
    let u = unit(c)?;
    part(u, INVENTORY).filter(|_| which < RANGES.len()).map(|i| (id_of(i), which))
}

fn get_range(c: &mut Call) -> u64 {
    let Some((bag, which)) = range(c) else { return (-99999.0f32).to_bits() as u64 };
    if let Some(v) = SET.lock().unwrap().get(&bag).and_then(|r| r[which]) {
        return v as u64;
    }
    with(&[0], |at| {
        hook::call_fast(c.cpu, CONSTANT, at, SECTION, &[RANGES[which], 0]);
        rd(at)
    }) as u64
}

fn set_range(c: &mut Call) -> u64 {
    if let (Some((bag, which)), Some(to)) = (range(c), given(c, 2)) {
        SET.lock().unwrap().entry(bag).or_default()[which] = Some(to);
        watch();
    }
    0
}

fn item_to_slot(c: &mut Call) -> u64 {
    let (item, slot) = (c.arg(1), c.arg(2));
    let Some(u) = unit(c) else { return 0 };
    let Some(item) = object(c.cpu, item).filter(|i| is_a(c.cpu, *i, ITEM)) else { return 0 };
    let Some(bag) = part(u, INVENTORY).filter(|b| slot < rd(b + SLOTS)) else { return 0 };
    let was = hook::call_fast(c.cpu, SLOT_OF, bag, 0, &[item]);
    if was == slot {
        return 1;
    }
    let id = id_of(item);
    if was != NO_SLOT {
        // Into a free one alone.
        if unit_stats::in_slot(c, slot) != 0 {
            return 0;
        }
        hook::call_fast(c.cpu, TAKE_OUT, bag, 0, &[item]);
    }
    if agent(c.cpu, id) != Some(item) {
        return 0;
    }
    (hook::call_fast(c.cpu, PUT_IN, u, 0, &[item, slot, 1, 0]) != 0) as u64
}

// What's taken off a damage.

/// Percents, as the panel says them.
fn reduced(cpu: &mut dyn Cpu, armour: f32) -> f32 {
    with(&[0, armour.to_bits()], |at| {
        hook::call_fast(cpu, REDUCTION, at, at + 4, &[]);
        real(rd(at)) * 100.0
    })
}

/// What a unit's added by its attributes and items, by the record's place
/// of it; the damage a number, the others reals.
pub(super) fn added(cpu: &mut dyn Cpu, u: u32, at: u32) -> f32 {
    with(&[0; 2 * RECORD_SIZE as usize / 4], |more| {
        let less = more + RECORD_SIZE;
        hook::call_fast(cpu, RECORD, more, 0, &[]);
        hook::call_fast(cpu, RECORD, less, 0, &[]);
        hook::call_fast(cpu, ADDED, u, 0, &[more, less]);
        let v = |r: u32| if at == R_DAMAGE { rd(r + at) as i32 as f32 } else { real(rd(r + at)) };
        v(more) + v(less)
    })
}

/// A unit's armour without what's added, with it.
fn armours(cpu: &mut dyn Cpu, u: u32) -> (f32, f32) {
    let all = real(rd(u + ARMOUR_NOW));
    let added = added(cpu, u, R_ARMOUR);
    (all - added, all)
}

fn base_reduction(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let (base, _) = armours(c.cpu, u);
    reduced(c.cpu, base).to_bits() as u64
}

fn bonus_reduction(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let (base, all) = armours(c.cpu, u);
    (reduced(c.cpu, all) - reduced(c.cpu, base)).to_bits() as u64
}

fn data(cpu: &mut dyn Cpu, a: u32, which: u32) -> f32 {
    with(&[0], |at| {
        hook::call_fast(cpu, which, a, 0, &[at, rd(a + LEVEL)]);
        real(rd(at))
    })
}

/// The part of a spell's damage its abilities take off: Elune's grace (its
/// data is what gets through), runed bracers.
fn resists(cpu: &mut dyn Cpu, u: u32) -> [f32; 2] {
    let grace = ability(cpu, u, b"Aegr").map_or(1.0, |a| data(cpu, a, DATA_E));
    [1.0 - grace, ability(cpu, u, b"AIsr").map_or(0.0, |a| data(cpu, a, DATA_B))]
}

fn resist(c: &mut Call, of: impl Fn([f32; 2]) -> f32) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    of(resists(c.cpu, u)).to_bits() as u64
}

// Gathering.

enum Gathers {
    /// Gold and lumber, by swings.
    Hauls(u32),
    /// Lumber alone, there and then.
    Draws(u32),
}

fn gathers(c: &mut Call) -> Option<Gathers> {
    let u = unit(c)?;
    let hauls = ability(c.cpu, u, b"Ahar").or_else(|| ability(c.cpu, u, b"Ahrl"));
    hauls.map(Gathers::Hauls).or_else(|| ability(c.cpu, u, b"Awha").map(Gathers::Draws))
}

const GOLD: u32 = 0;
const LUMBER: u32 = 1;

fn holds(c: &mut Call) -> Option<u32> {
    match (gathers(c)?, c.arg(1)) {
        (Gathers::Hauls(a), GOLD) => Some(a + H_GOLD),
        (Gathers::Hauls(a), LUMBER) => Some(a + H_LUMBER),
        _ => None,
    }
}

/// Gold's all taken at once.
fn at_once(c: &mut Call) -> Option<u32> {
    match (gathers(c)?, c.arg(1)) {
        (Gathers::Hauls(a), GOLD) => Some(a + H_GOLD),
        (Gathers::Hauls(a), LUMBER) => Some(a + H_AT_ONCE),
        (Gathers::Draws(a), LUMBER) => Some(a + W_AT_ONCE),
        _ => None,
    }
}

fn carried(c: &mut Call) -> Option<u32> {
    match gathers(c)? {
        Gathers::Hauls(a) => Some(a + H_HAS),
        Gathers::Draws(_) => None,
    }
}

fn word(at: Option<u32>) -> u64 {
    at.map_or(0, rd) as u64
}

fn set_word(at: Option<u32>, to: u32) -> u64 {
    if let Some(at) = at {
        wr(at, (to as i32).max(0) as u32);
    }
    0
}

fn interval(c: &mut Call) -> Option<u32> {
    match gathers(c)? {
        Gathers::Draws(a) => Some(a + W_TIME),
        Gathers::Hauls(_) => None,
    }
}

fn set_interval(c: &mut Call) -> u64 {
    if let (Some(to), Some(at)) = (given(c, 1).filter(|t| real(*t) > 0.0), interval(c)) {
        fields::set_real(c.cpu, at, to);
    }
    0
}

// Attack.

fn attack(c: &mut Call) -> Option<(u32, u32)> {
    let u = unit(c)?;
    part(u, ATTACK).map(|a| (u, a))
}

fn begin(cpu: &mut dyn Cpu, a: u32, (at, event): (u32, u32), time: f32) {
    with(&[time.to_bits()], |t| hook::call_fast(cpu, TIMER_BEGIN, a + at, 0, &[t, event, a, 0, 0]));
}

fn stop(cpu: &mut dyn Cpu, a: u32, (at, _): (u32, u32)) {
    hook::call_fast(cpu, TIMER_STOP, a + at, 0, &[]);
}

fn told(cpu: &mut dyn Cpu, a: u32, (at, _): (u32, u32), what: u32) -> f32 {
    let f = rd(rd(a + at) + what);
    with(&[0], |t| {
        hook::call_fast(cpu, f, a + at, 0, &[t]);
        real(rd(t))
    })
}

/// One that was begun, begun anew with this.
fn set_timer(c: &mut Call, which: u32, time: Option<u32>) -> u64 {
    let (Some(&timer), Some(time)) = (TIMERS.get(which as usize), time) else { return 0 };
    let Some((_, a)) = attack(c) else { return 0 };
    if told(c.cpu, a, timer, T_WHOLE) > 0.0 {
        begin(c.cpu, a, timer, real(time).max(0.0));
    }
    0
}

fn set_timer_time(c: &mut Call) -> u64 {
    let (which, kind, time) = (c.arg(1), c.arg(2), given(c, 3));
    if kind < 3 { set_timer(c, which, time) } else { 0 }
}

/// The swing begun anew: the cooldown whole, the blow to land.
fn swing(cpu: &mut dyn Cpu, u: u32, a: u32) {
    let weapon = rd(a + A_WEAPON);
    if weapon > 1 {
        return;
    }
    [COOLDOWN, BACKSWING].into_iter().for_each(|t| stop(cpu, a, t));
    hook::call_fast(cpu, ANIMATE, a, 0, &[u]);
    with(&[0], |at| {
        hook::call_fast(cpu, BETWEEN, a, 0, &[at, weapon]);
        hook::call_fast(cpu, SWING, a, 0, &[at, 1]);
    });
}

/// The blow landed now, however far if `far`; the next at once.
fn land(cpu: &mut dyn Cpu, u: u32, a: u32, far: bool) {
    let weapon = rd(a + A_WEAPON);
    if weapon > 1 {
        return;
    }
    let farther = a + A_FARTHER + weapon * 8;
    let (was, unit, own) = (rd(farther), id_of(u), id_of(a));
    stop(cpu, a, POINT);
    if far {
        wr(farther, 1e6f32.to_bits());
    }
    hook::call_fast(cpu, BLOW, a, 0, &[]);
    // (It may have died of it, or changed.)
    if agent(cpu, own) != Some(a) {
        return;
    }
    if far {
        wr(farther, was);
    }
    if agent(cpu, unit) == Some(u) && rd(u + STATE) & DEAD == 0 {
        begin(cpu, a, COOLDOWN, 0.02);
        begin(cpu, a, BACKSWING, 0.01);
    }
}

/// The tasks of an attack given it with no order, begun: what the game ends
/// when the target's gone. Whether it struck out at it.
fn aim(cpu: &mut dyn Cpu, u: u32, a: u32, target: u32) -> bool {
    hook::call_fast(cpu, END_TASKS, u, 0, &[]);
    with(&[0; 2], |at| {
        hook::call_fast(cpu, WHICH, a, 0, &[target, at + 4]);
        hook::call_fast(cpu, REACH, a, 0, &[at, rd(at + 4)]);
        wr(at, real(rd(at)).max(real(rd(NEAREST))).to_bits());
        // Each before the last: the attack's done at once, the others are
        // what's current while it goes on.
        hook::call_fast(cpu, ADD_TASK, u, 0, &[NEAR, target, at, 0]);
        hook::call_fast(cpu, ADD_PLAIN, u, 0, &[WAIT]);
        hook::call_fast(cpu, ADD_TASK, u, 0, &[AT_TARGET, target, ZERO, 0]);
    });
    hook::call_fast(cpu, GO_ON, u, 0, &[]);
    at_target(a, target)
}

fn at_target(a: u32, target: u32) -> bool {
    (rd(a + A_TARGET), rd(a + A_TARGET + 4)) == id_of(target)
}

/// The swing at a point begun, as its order's task does.
fn aim_at(cpu: &mut dyn Cpu, a: u32, (x, y): (u32, u32)) {
    // The event, then the task it's of.
    let mut words = [0; 4 + 0x12];
    (words[1], words[2]) = (1000, AT_POINT.1);
    (words[4 + 0x38 / 4], words[4 + 0x40 / 4]) = (x, y);
    with(&words, |at| {
        wr(at + 0xC, at + 0x10);
        hook::call_fast(cpu, AT_POINT.0, a, 0, &[at]);
    });
}

fn attack_target(c: &mut Call) -> u64 {
    let (target, far, now) = (c.arg(1), c.arg(2) != 0, c.arg(3) != 0);
    let Some((u, a)) = attack(c).filter(|(u, _)| rd(u + STATE) & DEAD == 0) else { return 0 };
    let Some(t) = object(c.cpu, target).filter(|t| *t != u) else { return 0 };
    // Its blow's on the way.
    if !now && at_target(a, t) && told(c.cpu, a, POINT, T_LEFT) > 0.0 {
        return 0;
    }
    // (One that struck not long ago waits as after any blow.)
    let ready = told(c.cpu, a, COOLDOWN, T_LEFT) <= 0.0;
    if !aim(c.cpu, u, a, t) {
        return 0;
    }
    if now {
        land(c.cpu, u, a, far);
    } else if ready {
        swing(c.cpu, u, a);
    }
    0
}

/// An order to attack ground, of whoever can; landed at once if it's to.
fn attack_point(c: &mut Call, at: Option<(u32, u32)>, far: bool, now: bool) -> u64 {
    let handle = c.arg(0);
    let (Some((x, y)), Some((u, a))) = (at, attack(c)) else { return 0 };
    if hook::call_fast(c.cpu, AT_GROUND, a, 0, &[u32::MAX, 1]) == 0 {
        return 0;
    }
    let taken = with(&[x, y], |p| c.cpu.call(N_POINT_ORDER, &[handle, ATTACK_GROUND, p, p + 4]));
    if taken != 0 && now {
        aim_at(c.cpu, a, (x, y));
        if rd(a + A_FLAGS) & A_AT_GROUND != 0 {
            land(c.cpu, u, a, far);
        }
    }
    0
}

fn attack_at(c: &mut Call, flags: u32) -> u64 {
    let at = given(c, 1).zip(given(c, 2));
    let (far, now) = (c.arg(flags) != 0, c.arg(flags + 1) != 0);
    attack_point(c, at, far, now)
}

fn attack_location(c: &mut Call) -> u64 {
    let (l, far, now) = (c.arg(1), c.arg(2) != 0, c.arg(3) != 0);
    if l == 0 {
        return 0;
    }
    let at = (c.cpu.call(LOCATION_X, &[l]), c.cpu.call(LOCATION_Y, &[l]));
    attack_point(c, Some(at), far, now)
}

fn restart(c: &mut Call) -> u64 {
    let Some((u, a)) = attack(c) else { return 0 };
    swing(c.cpu, u, a);
    1
}

fn finish(c: &mut Call) -> u64 {
    let Some((u, a)) = attack(c) else { return 0 };
    land(c.cpu, u, a, false);
    1
}

fn cancel(c: &mut Call) -> u64 {
    let Some((_, a)) = attack(c) else { return 0 };
    hook::call_fast(c.cpu, CUT, a, 0, &[]);
    [COOLDOWN, POINT, BACKSWING].into_iter().for_each(|t| stop(c.cpu, a, t));
    1
}

// Going.

fn turns_only(c: &mut Call) -> u64 {
    unit(c).and_then(|u| part(u, MOVES)).is_some_and(|m| rd(m + TURNS_ONLY) != 0) as u64
}

fn set_turns_only(c: &mut Call, only: bool) -> u64 {
    if let Some(m) = unit(c).and_then(|u| part(u, MOVES)) {
        wr(m + TURNS_ONLY, only as u32);
    }
    0
}

/// A part of the unit's mover: 0 and none for one that has no such.
fn mover(c: &mut Call, of: u32) -> Option<u32> {
    let u = unit(c)?;
    fields::mover(c.cpu, u).and_then(|m| part(m, of)).filter(|p| mem::readable(*p, 0xA0))
}

fn limit(c: &mut Call) -> Option<u32> {
    let level = c.arg(1);
    mover(c, PATH).filter(|_| level < 2).map(|p| p + P_LIMITS + level * 2)
}

fn get_limit(c: &mut Call) -> u64 {
    limit(c).map_or(0, |at| rd(at) & 0xFFFF) as u64
}

/// (-1: the game's own again. Another below 0 is as good as none, read as
/// UjAPI reads it.)
fn set_limit(c: &mut Call) -> u64 {
    let (level, to) = (c.arg(1), c.arg(2));
    let to = if to == u32::MAX { LIMITS[level as usize & 1] } else { to };
    if let Some(at) = limit(c) {
        wr(at, rd(at) & 0xFFFF_0000 | to & 0xFFFF);
    }
    0
}

fn collision(c: &mut Call) -> u64 {
    mover(c, FOOTPRINT).map_or(0, |f| rd(f + F_IS) & 0xFF_FFFF) as u64
}

fn set_collision(c: &mut Call) -> u64 {
    let to = c.arg(1) & 0xFF_FFFF;
    if mover(c, FOOTPRINT).is_some()
        && let Some(u) = unit(c)
    {
        // (It says what it looks at too.)
        let path = mover(c, PATH);
        let looks = path.map(|p| rd(p + P_LOOKS));
        method(c.cpu, u, M_IN_THE_WAY, &[to]);
        if let (Some(p), Some(looks)) = (path, looks) {
            wr(p + P_LOOKS, looks);
        }
    }
    0
}

fn way(c: &mut Call) -> u64 {
    mover(c, PATH).map_or(0, |p| rd(p + P_WAY) >> 30 << 6) as u64
}

fn set_way(c: &mut Call) -> u64 {
    let to = c.arg(1) >> 6 & 3;
    if let Some(p) = mover(c, PATH) {
        hook::call_fast(c.cpu, SET_WAY, p, 0, &[to]);
    }
    0
}

/// By the bit it looks at.
fn looks(c: &mut Call) -> u64 {
    mover(c, PATH).map_or(0, |p| (rd(p + P_LOOKS) & 0xFFFF).checked_ilog2().unwrap_or(0)) as u64
}

fn set_looks(c: &mut Call) -> u64 {
    let to = c.arg(1);
    if let Some(p) = mover(c, PATH).filter(|_| to < 8) {
        let bit = if to == 0 { 0 } else { 1 << to };
        wr(p + P_LOOKS, bit | bit << 16);
        // (The way it has was found by the other.)
        hook::call_fast(c.cpu, SET_WAY, p, 0, &[rd(p + P_WAY) >> 30]);
    }
    0
}

fn overhead(c: &mut Call) -> u64 {
    unit(c).map_or(0, |u| rd(u + OVERHEAD)) as u64
}

fn set_overhead(c: &mut Call) -> u64 {
    if let (Some(u), Some(to)) = (unit(c), given(c, 1)) {
        wr(u + OVERHEAD, to);
    }
    0
}

fn face(c: &mut Call) -> u64 {
    let (handle, at, now) = (c.arg(0), c.arg(1), c.arg(2) != 0);
    let (Some(u), Some(to)) = (unit(c), given(c, 1)) else { return 0 };
    if now {
        let mover = method(c.cpu, u, M_WHERE, &[]);
        with(&[real(to).to_radians().to_bits()], |a| hook::call_fast(c.cpu, TURN_NOW, mover, 0, &[a, 1]));
    } else {
        c.cpu.call(N_FACING, &[handle, at]);
    }
    0
}

fn put(c: &mut Call) -> u64 {
    let (end, check) = (c.arg(1) != 0, (c.arg(2) != 0) as u32);
    let (Some(u), Some(x), Some(y)) = (unit(c), given(c, 3), given(c, 4)) else { return 0 };
    if end {
        hook::call_fast(c.cpu, STOP, u, 0, &[1]);
    }
    with(&[x, y], |at| method(c.cpu, u, M_PUT, &[at, at + 4, check, check, u32::MAX, 0, 0, 0, u32::MAX, 0]));
    0
}

fn revive(c: &mut Call) -> u64 {
    let l = c.arg(1);
    if l == 0 {
        return 0;
    }
    let (x, y) = (c.cpu.call(LOCATION_X, &[l]), c.cpu.call(LOCATION_Y, &[l]));
    unit_stats::raise(c, Some(x), Some(y))
}

/// Where it is on the interface's screen: this player's camera. 0 off it.
fn on_screen(c: &mut Call, side: u32) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let place = position_of(c.cpu, u);
    point_on_screen(c.cpu, place, side)
}

/// A place's on the interface's screen, by its world's camera as it's now;
/// 0 out of the world's rectangle, and behind the camera.
pub(super) fn point_on_screen(cpu: &mut dyn Cpu, place: [f32; 3], side: u32) -> u64 {
    seen_at(cpu, place).filter(|(_, in_it)| *in_it).map_or(0, |(at, _)| at[side as usize].to_bits() as u64)
}

/// The same past the world's rectangle too, and whether it's in it; none
/// behind the camera.
pub(super) fn seen_at(cpu: &mut dyn Cpu, place: [f32; 3]) -> Option<([f32; 2], bool)> {
    let ui = hook::call_fast(cpu, INTERFACE, 0, 0, &[]);
    let world = if ui == 0 { 0 } else { rd(ui + WORLD) };
    if world == 0 {
        return None;
    }
    let m = with(&[0; 44], |at| {
        let (view, matrix) = (at + 64, at + 112);
        hook::call_fast(cpu, PROJECTION[0], at, 0, &[]);
        hook::call_fast(cpu, VIEW[0], view, 0, &[]);
        hook::call_fast(cpu, TELL_CAMERA, world, 0, &[]);
        hook::call_fast(cpu, MATRIX, matrix, 0, &[]);
        hook::call_fast(cpu, PROJECTION[1], at, 0, &[]);
        hook::call_fast(cpu, VIEW[1], view, 0, &[]);
        std::array::from_fn(|i| real(rd(matrix + 4 * i as u32)))
    });
    let rectangle = std::array::from_fn(|i| real(rd(world + RECTANGLE + 4 * i as u32)));
    projected(&m, rectangle, place)
}

fn projected(m: &[f32; 16], [bottom, left, top, right]: [f32; 4], [x, y, z]: [f32; 3]) -> Option<([f32; 2], bool)> {
    let by = |c: usize| x * m[c] + y * m[c + 4] + z * m[c + 8] + m[c + 12];
    let w = by(3);
    let [a, b] = [0, 1].map(|c| by(c) / w);
    (w > 0.0).then(|| ([left + (right - left) * (a + 1.0) / 2.0, bottom + (top - bottom) * (b + 1.0) / 2.0], a.abs() < 1.0 && b.abs() < 1.0))
}

// Orders.

pub(super) fn orders(cpu: &mut dyn Cpu, u: u32) -> Vec<u32> {
    let mut all = Vec::new();
    let mut next = referred(cpu, u + FIRST);
    while let Some(o) = next.filter(|o| all.len() < 1000 && !all.contains(o)) {
        all.push(o);
        next = referred(cpu, o + O_NEXT);
    }
    all
}

fn order_at(c: &mut Call) -> u64 {
    let i = c.arg(1) as usize;
    let Some(u) = unit(c) else { return 0 };
    orders(c.cpu, u).get(i).map_or(0, |o| rd(o + O_ID)) as u64
}

fn number(cpu: &mut dyn Cpu, at: u32, of: u32) {
    hook::call_fast(cpu, NUMBER_OF, at, 0, &[of]);
}

/// The list made of these.
fn link(cpu: &mut dyn Cpu, u: u32, all: &[u32]) {
    for (i, o) in all.iter().enumerate() {
        number(cpu, o + O_NEXT, all.get(i + 1).copied().unwrap_or(0));
    }
    number(cpu, u + FIRST, all.first().copied().unwrap_or(0));
    number(cpu, u + LAST, all.last().copied().unwrap_or(0));
    wr(u + ORDERS, all.len() as u32);
}

/// The first one ends as any that's done, the next begun.
fn drop_order(cpu: &mut dyn Cpu, u: u32, i: usize) -> bool {
    let mut all = orders(cpu, u);
    let Some(&o) = all.get(i) else { return false };
    if rd(o + O_ID) == STUNNED {
        return false;
    }
    if i == 0 {
        hook::call_fast(cpu, END_TASKS, u, 0, &[]);
        hook::call_fast(cpu, GO_ON, u, 0, &[]);
        return true;
    }
    all.remove(i);
    link(cpu, u, &all);
    wr(o + O_FLAGS, rd(o + O_FLAGS) & !O_QUEUED);
    method(cpu, o, M_GONE, &[]);
    true
}

fn remove_at(c: &mut Call) -> u64 {
    let i = c.arg(1) as usize;
    unit(c).is_some_and(|u| drop_order(c.cpu, u, i)) as u64
}

fn remove_by_id(c: &mut Call) -> u64 {
    let (id, all) = (c.arg(1), c.arg(2) != 0);
    let Some(u) = unit(c) else { return 0 };
    let mut done = 0;
    // From the last: the first one's end begins the next.
    let mut which: Vec<usize> = orders(c.cpu, u).iter().enumerate().filter(|(_, o)| rd(**o + O_ID) == id).map(|(i, _)| i).collect();
    if !all {
        which.truncate(1);
    }
    for i in which.into_iter().rev() {
        done |= drop_order(c.cpu, u, i) as u64;
    }
    done
}

fn reverse(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let mut all = orders(c.cpu, u);
    if all.len() < 2 || rd(all[0] + O_ID) == STUNNED {
        return 0;
    }
    hook::call_fast(c.cpu, END_TASKS, u, 0, &[]);
    all.reverse();
    for (i, o) in all.iter().enumerate() {
        let flags = rd(o + O_FLAGS);
        wr(o + O_FLAGS, if i == 0 { flags & !O_QUEUED } else { flags | O_QUEUED });
    }
    link(c.cpu, u, &all);
    hook::call_fast(c.cpu, BEGIN, u, 0, &[all[0], 1]);
    0
}

// What it is.

fn is_hero(kind: u32) -> bool {
    (kind >> 24).wrapping_sub(0x41) < 26
}

/// A type a unit of this one may be made: a hero's a hero's.
fn may_be(cpu: &mut dyn Cpu, u: u32, to: u32) -> bool {
    let is = rd(u + TYPE);
    is != to && is_hero(is) == is_hero(to) && hook::call_fast(cpu, IS_UNIT, to, 0, &[]) != 0
}

fn morph(c: &mut Call) -> u64 {
    let to = c.arg(1);
    if let Some(u) = unit(c)
        && may_be(c.cpu, u, to)
    {
        hook::call_fast(c.cpu, CHANGE_TYPE, u, 0, &[to, COUNTED, 1, 1, DIFFERENCE, DIFFERENCE, 1, 0, 0, 1]);
    }
    0
}

fn morph_by(c: &mut Call) -> u64 {
    let args: Vec<u32> = (1..11).map(|i| c.arg(i)).collect();
    let by = object(c.cpu, args[8]).unwrap_or(0);
    if let Some(u) = unit(c)
        && may_be(c.cpu, u, args[0])
    {
        let flag = |i: usize| (args[i] != 0) as u32;
        hook::call_fast(c.cpu, CHANGE_TYPE, u, 0, &[args[0], args[1], flag(2), flag(3), args[4], args[5], flag(6), flag(7), by, flag(9)]);
    }
    0
}

/// The type's number alone (its name with it): nothing's done by it.
fn set_type(c: &mut Call) -> u64 {
    let to = c.arg(1);
    if let Some(u) = unit(c)
        && may_be(c.cpu, u, to)
    {
        wr(u + TYPE, to);
        fields::show(c.cpu, u);
    }
    0
}

fn does(c: &mut Call, f: u32) -> u64 {
    if let Some(u) = unit(c) {
        hook::call_fast(c.cpu, f, u, 0, &[]);
    }
    0
}

fn time_of_day(c: &mut Call) -> u64 {
    let f = if c.arg(1) != 0 { DAWN } else { DUSK };
    does(c, f)
}

fn call_for_help(c: &mut Call) -> u64 {
    let by = c.arg(1);
    let Some(u) = unit(c) else { return 0 };
    let Some(by) = object(c.cpu, by).filter(|b| is_a(c.cpu, *b, UNIT)) else { return 0 };
    let owner = method(c.cpu, u, M_OWNER, &[]);
    if owner > 15 {
        return 0;
    }
    let [x, y, _] = position_of(c.cpu, u);
    let mut words = [0; 19];
    words[owner as usize] = u;
    (words[16], words[17]) = (x.to_bits(), y.to_bits());
    with(&words, |at| hook::call_fast(c.cpu, CALL, by, at, &[at + 0x40, at + 0x44, at + 0x48]));
    0
}

fn flash(c: &mut Call) -> u64 {
    let players = c.arg(1) & 0xFFFF;
    if let (Some(u), Some(time)) = (unit(c), given(c, 2)) {
        with(&[time], |t| hook::call_fast(c.cpu, FLASH, u, 0, &[players, t]));
    }
    0
}

fn panel(c: &mut Call) -> u64 {
    if let Some(u) = unit(c) {
        hook::call_fast(c.cpu, PANEL, u, 0, &[0]);
    }
    0
}

fn convert(c: &mut Call) -> u64 {
    c.arg(0) as u64
}

pub const NATIVES: &[Native] = &[
    Native { name: "ConvertCollisionType", signature: "(I)Hcollisiontype;", handler: convert },
    Native { name: "ConvertPathingAIType", signature: "(I)Hpathingaitype;", handler: convert },
    Native { name: "UnitInventoryGetRange", signature: "(Hunit;I)R", handler: get_range },
    Native { name: "UnitInventorySetRange", signature: "(Hunit;IR)V", handler: set_range },
    Native { name: "UnitAddItemToSlot", signature: "(Hunit;Hitem;I)B", handler: item_to_slot },
    Native { name: "GetUnitBaseDamageReduction", signature: "(Hunit;)R", handler: base_reduction },
    Native { name: "GetUnitBonusDamageReduction", signature: "(Hunit;)R", handler: bonus_reduction },
    Native { name: "GetUnitEluneMagicResist", signature: "(Hunit;)R", handler: |c| resist(c, |[elune, _]| elune) },
    Native { name: "GetUnitRunicMagicResist", signature: "(Hunit;)R", handler: |c| resist(c, |[_, runic]| runic) },
    Native { name: "GetUnitTotalMagicResist", signature: "(Hunit;)R", handler: |c| resist(c, |[elune, runic]| 1.0 - (1.0 - elune) * (1.0 - runic)) },
    Native { name: "GetUnitResourceCurrent", signature: "(Hunit;)I", handler: |c| word(carried(c)) },
    Native {
        name: "SetUnitResourceCurrent",
        signature: "(Hunit;I)V",
        handler: |c| {
            let to = c.arg(1);
            set_word(carried(c), to)
        },
    },
    Native { name: "GetUnitResourceCapacity", signature: "(Hunit;I)I", handler: |c| word(holds(c)) },
    Native {
        name: "SetUnitResourceCapacity",
        signature: "(Hunit;II)V",
        handler: |c| {
            let to = c.arg(2);
            set_word(holds(c), to)
        },
    },
    Native { name: "GetUnitResourcePerGather", signature: "(Hunit;I)I", handler: |c| word(at_once(c)) },
    Native {
        name: "SetUnitResourcePerGather",
        signature: "(Hunit;II)V",
        handler: |c| {
            let to = c.arg(2);
            set_word(at_once(c), to)
        },
    },
    Native { name: "GetUnitResourceGatherInterval", signature: "(Hunit;)R", handler: |c| word(interval(c).map(|at| at + 4)) },
    Native { name: "SetUnitResourceGatherInterval", signature: "(Hunit;R)V", handler: set_interval },
    Native {
        name: "SetUnitAttackRemainingCooldown",
        signature: "(Hunit;R)V",
        handler: |c| {
            let time = given(c, 1);
            set_timer(c, 1, time)
        },
    },
    Native {
        name: "SetUnitAttackRemainingDamagePoint",
        signature: "(Hunit;R)V",
        handler: |c| {
            let time = given(c, 1);
            set_timer(c, 2, time)
        },
    },
    Native {
        name: "SetUnitAttackRemainingBackswing",
        signature: "(Hunit;R)V",
        handler: |c| {
            let time = given(c, 1);
            set_timer(c, 3, time)
        },
    },
    Native { name: "SetUnitAttackTimerTimeByIndex", signature: "(Hunit;IIR)V", handler: set_timer_time },
    Native { name: "UnitAttackTarget", signature: "(Hunit;Hwidget;BB)V", handler: attack_target },
    Native { name: "UnitAttackTargetPoint", signature: "(Hunit;RRBB)V", handler: |c| attack_at(c, 3) },
    Native { name: "UnitAttackTargetPointZ", signature: "(Hunit;RRRBB)V", handler: |c| attack_at(c, 4) },
    Native { name: "UnitAttackTargetPointLoc", signature: "(Hunit;Hlocation;BB)V", handler: attack_location },
    Native { name: "UnitAttackCancel", signature: "(Hunit;)B", handler: cancel },
    Native { name: "UnitAttackRestart", signature: "(Hunit;)B", handler: restart },
    Native { name: "UnitAttackFinish", signature: "(Hunit;)B", handler: finish },
    Native { name: "IsUnitTurningOnly", signature: "(Hunit;)B", handler: turns_only },
    Native { name: "UnitAllowMove", signature: "(Hunit;)V", handler: |c| set_turns_only(c, false) },
    Native { name: "UnitAllowTurningOnly", signature: "(Hunit;)V", handler: |c| set_turns_only(c, true) },
    Native { name: "GetUnitPathingLimit", signature: "(Hunit;I)I", handler: get_limit },
    Native { name: "SetUnitPathingLimit", signature: "(Hunit;II)V", handler: set_limit },
    Native { name: "GetUnitCollisionType", signature: "(Hunit;)Hcollisiontype;", handler: collision },
    Native { name: "SetUnitCollisionType", signature: "(Hunit;Hcollisiontype;)V", handler: set_collision },
    Native { name: "GetUnitPathingAIType", signature: "(Hunit;)Hpathingaitype;", handler: way },
    Native { name: "SetUnitPathingAIType", signature: "(Hunit;Hpathingaitype;)V", handler: set_way },
    Native { name: "GetUnitPathingType", signature: "(Hunit;)Hpathingtype;", handler: looks },
    Native { name: "SetUnitPathingType", signature: "(Hunit;Hpathingtype;)V", handler: set_looks },
    Native { name: "GetUnitOverheadOffset", signature: "(Hunit;)R", handler: overhead },
    Native { name: "SetUnitOverheadOffset", signature: "(Hunit;R)V", handler: set_overhead },
    Native { name: "SetUnitFacingEx", signature: "(Hunit;RB)V", handler: face },
    Native { name: "SetUnitPositionEx", signature: "(Hunit;BBRRR)V", handler: put },
    Native { name: "ReviveUnitLoc", signature: "(Hunit;Hlocation;)B", handler: revive },
    Native { name: "GetUnitScreenX", signature: "(Hunit;)R", handler: |c| on_screen(c, 0) },
    Native { name: "GetUnitScreenY", signature: "(Hunit;)R", handler: |c| on_screen(c, 1) },
    Native { name: "GetUnitOrderIdByIndex", signature: "(Hunit;I)I", handler: order_at },
    Native { name: "UnitRemoveOrderByIndex", signature: "(Hunit;I)B", handler: remove_at },
    Native { name: "UnitRemoveOrderByOrderId", signature: "(Hunit;IB)B", handler: remove_by_id },
    Native { name: "UnitReverseOrders", signature: "(Hunit;)V", handler: reverse },
    Native { name: "MorphUnitToTypeId", signature: "(Hunit;I)V", handler: morph },
    Native { name: "MorphUnitToTypeIdEx", signature: "(Hunit;IIBBIIBBHability;B)V", handler: morph_by },
    Native { name: "SetUnitTypeId", signature: "(Hunit;I)V", handler: set_type },
    Native { name: "UnitApplyUpgrades", signature: "(Hunit;)V", handler: |c| does(c, UPGRADES_ON) },
    Native { name: "UnitUnapplyUpgrades", signature: "(Hunit;)V", handler: |c| does(c, UPGRADES_OFF) },
    Native { name: "ChangeUnitTimeCycle", signature: "(Hunit;B)V", handler: time_of_day },
    Native { name: "UnitCallForHelp", signature: "(Hunit;Hunit;B)V", handler: call_for_help },
    Native { name: "UnitFlashFog", signature: "(Hunit;IR)V", handler: flash },
    Native { name: "UpdateUnitInfoBar", signature: "(Hunit;)V", handler: panel },
];

#[cfg(test)]
#[path = "unit_ways.test.rs"]
mod tests;
