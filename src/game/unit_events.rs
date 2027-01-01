//! UjAPI's events of units and their abilities (docs/ujapi.md), on 1.26a's
//! own triggers as the buffs' are (`buff_events`): a swing ended, a corpse
//! gone, a unit back from the dead or by its reincarnation, an ability given,
//! taken, switched on and off, of another level, its cooldown over; a target
//! acquired or in range told to the player's triggers too.
//!
//! Each is told by the game's one place where it happens, its hook on only
//! while a trigger of the map's asks for such.

use super::features::Native;
use super::reforged_abilities::{A_BUFF, AN_ABILITY, FLAGS, Id, LEVEL, MAKE, TAKE, abilities, agent, handle, id_of, is, method, rd, unit_of, wr};
use super::reforged_damage::{self as damage, LOADED, LOADED_EVENT, PLAYER_TELL, TOLD, UNIT_TELL};
use super::{buffs, handlelists, item_ways};
use crate::cpu::{Call, Cpu};
use crate::{hook, win::heap};
use jass_vm::vm::saved;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum What {
    Swung,
    Decayed,
    Dies,
    Returned,
    Revived,
    Added,
    Removed,
    On,
    Off,
    Level,
    Cooled,
    Acquired,
    InRange,
    Blocked,
}
use What::*;
const COUNT: usize = 14;

/// The numbers of each: UjAPI's of a unit's and of a player's (0: the game's
/// own), ours in the game.
const NUMBERS: [(u32, u32); COUNT] =
    [(316, 317), (331, 332), (326, 325), (328, 327), (330, 329), (513, 503), (514, 504), (515, 505), (516, 506), (517, 507), (519, 509), (0, 278), (0, 279), (523, 521)];
const OURS: u32 = 354;
pub(super) const LAST: u32 = OURS + 2 * COUNT as u32 - 1;

/// Ours of UjAPI's number, and back.
pub(super) fn ours(theirs: u32) -> Option<u32> {
    NUMBERS.iter().zip(0..).find_map(|(&(unit, player), i)| match theirs {
        0 => None,
        n if n == unit => Some(OURS + 2 * i),
        n if n == player => Some(OURS + 2 * i + 1),
        _ => None,
    })
}

pub(super) fn theirs(ours: u32) -> Option<u32> {
    let i = ours.checked_sub(OURS).filter(|i| *i < 2 * COUNT as u32)?;
    let (unit, player) = NUMBERS[i as usize / 2];
    Some(if i % 2 == 0 { unit } else { player })
}

/// Those a unit's own trigger is told, the players'.
pub(super) fn of_units() -> impl Iterator<Item = u32> {
    (0..COUNT as u32).map(|i| OURS + 2 * i)
}

pub(super) fn of_players() -> impl Iterator<Item = u32> {
    of_units().map(|n| n + 1)
}

/// The game's: a swing's end (fastcall: the attack; its unit at +0x30), its
/// target's id.
const SWUNG: u32 = 0x6F0C_D7B0;
const TARGET: u32 = 0x6C;
/// What a unit's told of its timers and the like (thiscall: the message, its
/// number at +8); its timer's end; its bones lie.
const MESSAGE: u32 = 0x6F2A_7E60;
const TIMER_OVER: u32 = 0xD_019D;
const STATE: u32 = 0x5C;
const DEAD: u32 = 0x100;
const BONES: u32 = 0x400;
/// A reincarnation begun: by a hero's ability (thiscall: the unit), by an
/// item's (fastcall: the ability); what works on such a unit till it's back
/// (fastcall: the unit, whose: whether there's one). Back
/// to life, of any dead one (thiscall, pops 20).
const DIES: u32 = 0x6F1F_1C10;
const DIES_BY_ITEM: u32 = 0x6F1F_1D50;
const HAS_WORKING: u32 = 0x6F1D_B690;
const REINCARNATES: u32 = u32::from_be_bytes(*b"XOre");
const LIVES: u32 = 0x6F2A_64A0;
/// A unit made (thiscall, pops 16): its type's abilities given it meanwhile.
const MAKE_UNIT: u32 = 0x6F2A_0E30;
/// All of a unit's abilities taken as it goes (fastcall: it).
const TAKE_ALL: u32 = 0x6F07_9F40;
/// The base of each ability's level up, down; a spell's cooldown's end.
const UP: u32 = 0x6F04_1700;
const DOWN: u32 = 0x6F04_1720;
const COOLED: u32 = 0x6F05_0BC0;
const COOLING: u32 = 0x200;
/// A spell switched on, off (each class's methods +0x338, +0x33C). Its
/// methods: the order that switches it on, the one it casts by; it's on now.
const SWITCH: [u32; 2] = [0x6F05_4880, 0x6F05_4950];
const M_ON: u32 = 0x308;
const M_CAST: u32 = 0x348;
const IS_ON: u32 = 0x80;
/// A unit's target acquired, in range told (thiscall: the target).
const ACQUIRED: u32 = 0x6F29_7C80;
const IN_RANGE: u32 = 0x6F29_7DA0;
/// Whether a unit has what blocks a spell (thiscall: the unit; the caster's
/// number, the order, the spell), which is used up; the methods of those: in
/// which turn one's asked, asked.
const BLOCKS: u32 = 0x6F07_7110;
const M_TURN: u32 = 0x17C;
const TURNS: std::ops::RangeInclusive<u32> = 0x2B..=0x32;
const M_BLOCKS: u32 = 0x180;
const N_TARGET: u32 = 0x6F3C_3D00;
const EVENT_DATA: u32 = 0x6F3C_1D60;

const NONE: Id = (u32::MAX, u32::MAX);

#[derive(Clone, Copy, Debug)]
struct Event {
    data: Id,
    ability: Id,
    target: Id,
    was: u32,
}

#[derive(Default)]
struct Kept {
    telling: Vec<Event>,
    now: Vec<Event>,
    after: Vec<Event>,
    /// Dead ones that come back by themselves.
    returning: Vec<Id>,
    /// How many units are being made, one in another.
    making: u32,
    /// The units that go, all they had being taken.
    going: Vec<u32>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
/// Which are asked for: a bit of each.
static HEARD: AtomicU32 = AtomicU32::new(0);
static HOOKS: Mutex<Vec<(u32, hook::Switch)>> = Mutex::new(Vec::new());
/// What tells of each: a unit's, its player's.
static TELLS: Mutex<[(u32, u32); COUNT]> = Mutex::new([(0, 0); COUNT]);

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(KEPT.lock().unwrap().get_or_insert_default())
}

/// A trigger of the map's asks for one (ours).
pub(super) fn hear(ours: u32) {
    HEARD.fetch_or(1 << ((ours - OURS) / 2), Ordering::Relaxed);
    switch();
}

fn hears(what: What) -> bool {
    HEARD.load(Ordering::Relaxed) & 1 << what as u32 != 0
}

fn switch() {
    let heard = HEARD.load(Ordering::Relaxed);
    HOOKS.lock().unwrap().iter().for_each(|(of, s)| hook::set_switch(s, heard & of != 0));
}

/// Told to a unit's player's triggers and to its own, in this order.
fn tell(cpu: &mut dyn Cpu, what: What, unit: u32, ability: u32, target: u32, was: u32) {
    let (own, player) = TELLS.lock().unwrap()[what as usize];
    if !hears(what) || unit == 0 || player == 0 {
        return;
    }
    let all = [unit, ability, target];
    all.iter().for_each(|&o| damage::keep(o));
    let id = |o: u32| if o == 0 { NONE } else { id_of(o) };
    kept(|k| k.telling.push(Event { data: NONE, ability: id(ability), target: id(target), was }));
    let owner = hook::call_fast(cpu, damage::OWNER_OF, unit, 0, &[]);
    if owner != 0 {
        hook::call_fast(cpu, player, owner, 0, &[unit, unit]);
    }
    if own != 0 {
        let none = heap::alloc(4);
        wr(none, 0);
        hook::call_fast(cpu, own, unit, 0, &[none, unit]);
        heap::free(none);
    }
    kept(|k| k.telling.pop());
    all.iter().for_each(|&o| damage::let_go(cpu, o));
}

/// A copy's call that tells the triggers by `original`: the event's the
/// natives' meanwhile, and after, for an action that waits.
fn told(c: &mut Call, original: u32) -> u64 {
    let (who, event, data) = (c.ecx, c.arg(0), c.arg(1));
    let Some(mut of) = kept(|k| k.telling.last().copied()) else { return hook::call_fast(c.cpu, original, who, 0, &[event, data]) as u64 };
    of.data = id_of(data);
    let references = rd(data + 4);
    kept(|k| k.now.push(of));
    let r = hook::call_fast(c.cpu, original, who, 0, &[event, data]);
    kept(|k| k.now.pop());
    if rd(data + 4) > references {
        let mut after = kept(|k| std::mem::take(&mut k.after));
        after.retain(|e| e.data != of.data && agent(c.cpu, e.data).is_some());
        after.push(of);
        kept(|k| k.after = after);
    }
    r as u64
}

/// The event whose action or condition runs, if it's one of ours.
fn event(cpu: &mut dyn Cpu) -> Option<Event> {
    let id = cpu.call(damage::event_id(), &[]);
    theirs(id)?;
    let data = Some(cpu.call(EVENT_DATA, &[])).filter(|d| *d != 0).map(id_of)?;
    kept(|k| k.now.iter().rev().chain(&k.after).find(|e| e.data == data).copied())
}

// Where they happen.

fn on_swung(c: &mut Call, original: u32) -> u64 {
    let attack = c.ecx;
    let unit = unit_of(c.cpu, attack);
    let target = agent(c.cpu, (rd(attack + TARGET), rd(attack + TARGET + 4))).unwrap_or(0);
    damage::keep(unit);
    damage::keep(target);
    let r = hook::call_fast(c.cpu, original, attack, 0, &[]);
    tell(c.cpu, Swung, unit, 0, target, 0);
    damage::let_go(c.cpu, target);
    damage::let_go(c.cpu, unit);
    r as u64
}

/// A corpse's bones gone: told while the unit's still there.
fn on_message(c: &mut Call, original: u32) -> u64 {
    let (unit, edx, message) = (c.ecx, c.edx, c.arg(0));
    if rd(message + 8) == TIMER_OVER && rd(unit + STATE) & (DEAD | BONES) == DEAD | BONES {
        tell(c.cpu, Decayed, unit, 0, 0, 0);
    }
    hook::call_fast(c.cpu, original, unit, edx, &[message]) as u64
}

/// Whether a unit lies dead to come back by itself.
fn reincarnates(cpu: &mut dyn Cpu, unit: u32) -> bool {
    hook::call_fast(cpu, HAS_WORKING, unit, REINCARNATES, &[]) != 0
}

/// A reincarnation begun by an ability (its unit given, or its own).
fn on_dies(c: &mut Call, original: u32, given: bool) -> u64 {
    let ability = c.ecx;
    let args: Vec<u32> = if given { vec![c.arg(0)] } else { Vec::new() };
    let unit = if given { args[0] } else { unit_of(c.cpu, ability) };
    let was = reincarnates(c.cpu, unit);
    damage::keep(unit);
    let r = hook::call_fast(c.cpu, original, ability, 0, &args);
    if !was && reincarnates(c.cpu, unit) {
        kept(|k| k.returning.push(id_of(unit)));
        tell(c.cpu, Dies, unit, 0, 0, 0);
    }
    damage::let_go(c.cpu, unit);
    r as u64
}

/// A hero back by an altar or a tavern has the game's own events.
fn on_lives(c: &mut Call, original: u32) -> u64 {
    let (unit, edx) = (c.ecx, c.edx);
    let args: [u32; 5] = std::array::from_fn(|i| c.arg(i as u32));
    damage::keep(unit);
    let id = id_of(unit);
    let was = rd(unit + STATE) & DEAD != 0;
    let r = hook::call_fast(c.cpu, original, unit, edx, &args);
    let returns = kept(|k| {
        let n = k.returning.len();
        k.returning.retain(|u| *u != id);
        k.returning.len() < n
    });
    if was && rd(unit + STATE) & DEAD == 0 {
        if returns {
            tell(c.cpu, Returned, unit, 0, 0, 0);
        } else if super::reforged_unit_fields::hero(unit).is_none() {
            tell(c.cpu, Revived, unit, 0, 0, 0);
        }
    }
    damage::let_go(c.cpu, unit);
    r as u64
}

fn on_make_unit(c: &mut Call, original: u32) -> u64 {
    let (unit, edx) = (c.ecx, c.edx);
    let args: [u32; 4] = std::array::from_fn(|i| c.arg(i as u32));
    kept(|k| k.making += 1);
    let r = hook::call_fast(c.cpu, original, unit, edx, &args);
    kept(|k| k.making = k.making.saturating_sub(1));
    r as u64
}

/// No buff, none of an item's (they come and go with it).
fn its_own(cpu: &mut dyn Cpu, unit: u32, ability: u32) -> bool {
    !is(cpu, ability, A_BUFF) && item_ways::item_of(cpu, ability).is_none() && unit_of(cpu, ability) == unit
}

fn on_make(c: &mut Call, original: u32) -> u64 {
    let (unit, edx) = (c.ecx, c.edx);
    let args: [u32; 3] = std::array::from_fn(|i| c.arg(i as u32));
    let ability = hook::call_fast(c.cpu, original, unit, edx, &args);
    if ability != 0 && kept(|k| k.making == 0) && handlelists::is_a(c.cpu, unit, handlelists::UNIT) && its_own(c.cpu, unit, ability) {
        tell(c.cpu, Added, unit, ability, 0, 0);
    }
    ability as u64
}

/// One given to a unit by the script, not made for it.
pub(super) fn added(cpu: &mut dyn Cpu, unit: u32, ability: u32) {
    if its_own(cpu, unit, ability) {
        tell(cpu, Added, unit, ability, 0, 0);
    }
}

/// A unit that goes loses all it had: that's its end, no event.
fn on_take_all(c: &mut Call, original: u32) -> u64 {
    let unit = c.ecx;
    kept(|k| k.going.push(unit));
    let r = hook::call_fast(c.cpu, original, unit, c.edx, &[]);
    kept(|k| k.going.pop());
    r as u64
}

fn on_take(c: &mut Call, original: u32) -> u64 {
    const TAKEN: u32 = 8;
    let (unit, ability) = (c.ecx, c.arg(0));
    if ability != 0 && kept(|k| !k.going.contains(&unit)) && rd(ability + FLAGS) & TAKEN == 0 && handlelists::is_a(c.cpu, unit, handlelists::UNIT) && its_own(c.cpu, unit, ability) {
        tell(c.cpu, Removed, unit, ability, 0, 0);
    }
    hook::call_fast(c.cpu, original, unit, 0, &[ability]) as u64
}

fn on_level(c: &mut Call, original: u32) -> u64 {
    let ability = c.ecx;
    let was = rd(ability + LEVEL) + 1;
    let r = hook::call_fast(c.cpu, original, ability, 0, &[]);
    let unit = unit_of(c.cpu, ability);
    if unit != 0 && kept(|k| k.making == 0) && handlelists::is_a(c.cpu, unit, handlelists::UNIT) && !is(c.cpu, ability, A_BUFF) {
        tell(c.cpu, Level, unit, ability, 0, was);
    }
    r as u64
}

fn on_cooled(c: &mut Call, original: u32) -> u64 {
    let ability = c.ecx;
    let was = rd(ability + FLAGS) & COOLING != 0;
    damage::keep(ability);
    let r = hook::call_fast(c.cpu, original, ability, 0, &[]);
    if was && rd(ability + FLAGS) & COOLING == 0 {
        let unit = unit_of(c.cpu, ability);
        if unit != 0 && handlelists::is_a(c.cpu, unit, handlelists::UNIT) {
            tell(c.cpu, Cooled, unit, ability, 0, 0);
        }
    }
    damage::let_go(c.cpu, ability);
    r as u64
}

/// Whether a spell can cast by itself (Slow, Heal, arrows): it has an order
/// of its own besides those that switch it. A toggle's (Immolation) is the
/// one that switches it on; Defend has none.
pub(super) fn casts_by_itself(cpu: &mut dyn Cpu, spell: u32) -> bool {
    let cast = method(cpu, spell, M_CAST, &[]);
    cast != 0 && cast != method(cpu, spell, M_ON, &[])
}

/// A spell that casts by itself switched on or off. (A toggle as Defend is
/// switched by the same methods: none of it's told.)
fn on_switch(c: &mut Call, original: u32) -> u64 {
    let spell = c.ecx;
    let was = rd(spell + FLAGS) & IS_ON;
    damage::keep(spell);
    let r = hook::call_fast(c.cpu, original, spell, 0, &[]);
    let on = rd(spell + FLAGS) & IS_ON;
    if on != was && casts_by_itself(c.cpu, spell) && kept(|k| k.making == 0) {
        let unit = unit_of(c.cpu, spell);
        tell(c.cpu, if on != 0 { On } else { Off }, unit, spell, 0, 0);
    }
    damage::let_go(c.cpu, spell);
    r as u64
}

/// The game's own, but that it's known which blocks it: told as the unit's
/// that blocked, the one that did, and the spell.
fn on_blocks(c: &mut Call, _: u32) -> u64 {
    let unit = c.ecx;
    let args = [c.arg(0), c.arg(1), c.arg(2)];
    for turn in TURNS {
        for a in abilities(c.cpu, unit) {
            if method(c.cpu, a, M_TURN, &[]) != turn {
                continue;
            }
            damage::keep(a);
            let blocks = method(c.cpu, a, M_BLOCKS, &args) != 0;
            if blocks {
                tell(c.cpu, Blocked, unit, a, args[2], 0);
            }
            damage::let_go(c.cpu, a);
            if blocks {
                return 1;
            }
        }
    }
    0
}

fn on_target(c: &mut Call, original: u32, what: What) -> u64 {
    let (unit, edx, target) = (c.ecx, c.edx, c.arg(0));
    damage::keep(unit);
    damage::keep(target);
    tell(c.cpu, what, unit, 0, target, 0);
    let r = hook::call_fast(c.cpu, original, unit, edx, &[target]);
    damage::let_go(c.cpu, target);
    damage::let_go(c.cpu, unit);
    r as u64
}

// The natives.

/// `GetTriggerAbility` of one of ours.
pub(super) fn ability(cpu: &mut dyn Cpu) -> Option<u64> {
    let e = event(cpu)?;
    Some(agent(cpu, e.ability).map_or(0, |a| handle(cpu, a)))
}

/// `GetSpellTargetAbility` of one blocked.
pub(super) fn blocked(cpu: &mut dyn Cpu) -> Option<u64> {
    let e = event(cpu)?;
    Some(agent(cpu, e.target).filter(|t| handlelists::is_a(cpu, *t, AN_ABILITY)).map_or(0, |a| handle(cpu, a)))
}

/// `GetEventTargetUnit` of one of ours; the game's own else.
fn target(c: &mut Call, original: u32) -> u64 {
    match event(c.cpu) {
        Some(e) => {
            let t = agent(c.cpu, e.target).filter(|t| handlelists::is_a(c.cpu, *t, handlelists::UNIT));
            handlelists::handle(c.cpu, t)
        }
        None => c.cpu.call(original, &[]) as u64,
    }
}

pub const NATIVES: &[Native] = &[Native { name: "GetTriggerAbilityPreviousLevel", signature: "()I", handler: |c| event(c.cpu).map_or(0, |e| e.was) as u64 }];

// The hooks, the save.

pub fn install(cpu: &mut dyn Cpu) {
    if let Err(e) = hooks(cpu) {
        log::error!("units' events: {e}");
    }
}

fn hooks(cpu: &mut dyn Cpu) -> std::io::Result<()> {
    let of_unit = cpu.thunk(8, Arc::new(|c: &mut Call| told(c, UNIT_TELL)))?;
    let of_player = cpu.thunk(8, Arc::new(|c: &mut Call| told(c, PLAYER_TELL)))?;
    let none = || std::io::Error::other("the game's code isn't as known");
    for (i, to) in TELLS.lock().unwrap().iter_mut().enumerate() {
        let ours = OURS + 2 * i as u32;
        let own = if NUMBERS[i].0 == 0 { 0 } else { damage::copy(TOLD, damage::DAMAGED, ours, UNIT_TELL, of_unit).ok_or_else(none)? };
        *to = (own, damage::copy(LOADED, LOADED_EVENT, ours + 1, PLAYER_TELL, of_player).ok_or_else(none)?);
    }
    let of = |all: &[What]| all.iter().fold(0, |b, w| b | 1 << *w as u32);
    let mut all = Vec::new();
    all.push((of(&[Swung]), buffs::before(cpu, SWUNG, 0, on_swung)?));
    all.push((of(&[Decayed]), buffs::before(cpu, MESSAGE, 4, on_message)?));
    all.push((of(&[Dies, Returned, Revived]), buffs::before(cpu, DIES, 4, |c, o| on_dies(c, o, true))?));
    all.push((of(&[Dies, Returned, Revived]), buffs::before(cpu, DIES_BY_ITEM, 0, |c, o| on_dies(c, o, false))?));
    all.push((of(&[Returned, Revived]), buffs::before(cpu, LIVES, 20, on_lives)?));
    all.push((of(&[Added, Level]), buffs::before(cpu, MAKE_UNIT, 16, on_make_unit)?));
    all.push((of(&[Added]), buffs::before(cpu, MAKE, 12, on_make)?));
    all.push((of(&[Removed]), buffs::before(cpu, TAKE, 4, on_take)?));
    all.push((of(&[Removed]), buffs::before(cpu, TAKE_ALL, 0, on_take_all)?));
    for at in [UP, DOWN] {
        all.push((of(&[Level]), buffs::before(cpu, at, 0, on_level)?));
    }
    all.push((of(&[Cooled]), buffs::before(cpu, COOLED, 0, on_cooled)?));
    for at in SWITCH {
        all.push((of(&[On, Off]), buffs::before(cpu, at, 0, on_switch)?));
    }
    all.push((of(&[Acquired]), buffs::before(cpu, ACQUIRED, 4, |c, o| on_target(c, o, Acquired))?));
    all.push((of(&[InRange]), buffs::before(cpu, IN_RANGE, 4, |c, o| on_target(c, o, InRange))?));
    all.push((of(&[Blocked]), buffs::before(cpu, BLOCKS, 12, on_blocks)?));
    all.push((of(&[Swung, Acquired, InRange]), buffs::before(cpu, N_TARGET, 0, target)?));
    *HOOKS.lock().unwrap() = all;
    Ok(())
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    KEPT.lock().unwrap().take();
    HEARD.store(0, Ordering::Relaxed);
    switch();
}

pub fn save(w: &mut Vec<u8>) {
    saved::u32(w, HEARD.load(Ordering::Relaxed));
    let (after, returning) = kept(|k| (k.after.clone(), k.returning.clone()));
    saved::u32(w, returning.len() as u32);
    returning.into_iter().for_each(|id| [id.0, id.1].into_iter().for_each(|v| saved::u32(w, v)));
    saved::u32(w, after.len() as u32);
    for e in after {
        [e.data, e.ability, e.target].into_iter().for_each(|id| [id.0, id.1].into_iter().for_each(|v| saved::u32(w, v)));
        saved::u32(w, e.was);
    }
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    forget();
    HEARD.store(r.u32()?, Ordering::Relaxed);
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        kept(|k| k.returning.push(id));
    }
    for _ in 0..r.u32()? {
        let mut id = || Ok::<_, String>((r.u32()?, r.u32()?));
        let (data, ability, target) = (id()?, id()?, id()?);
        let e = Event { data, ability, target, was: r.u32()? };
        kept(|k| k.after.push(e));
    }
    switch();
    Ok(())
}
