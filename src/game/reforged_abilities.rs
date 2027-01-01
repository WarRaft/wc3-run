//! Reforged's natives of abilities: a unit's by its handle, its cooldown, its cost, hidden
//! and disabled (docs/reforged-api.md).
//!
//! The game keeps an ability's cost and cooldown by its type alone and asks
//! both of one function each: a unit's own are kept here by the ability's
//! numbers (a save keeps them), a removed one's go. How many times an
//! ability is disabled and hidden is the game's own count, with others' in
//! it (a polymorph, a spell book): what of it is the script's is kept here,
//! so the script never takes off another's.
//!
//! UjAPI's natives of the same beside them: by an ability's handle too, and
//! of a unit's (an item's) several abilities of one type, which only its
//! natives make.

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// Game.dll's: a unit, an item by its handle, 0 for none (fastcall).
pub(super) const UNIT_OF: u32 = 0x6F3B_DCB0;
const ITEM_OF: u32 = 0x6F3B_EB50;
/// The script's state (fastcall: the game), an agent's handle, made if it
/// has none (thiscall: the state; the agent, 0), a handle's agent (thiscall:
/// the state; the handle).
const SCRIPT_STATE: u32 = 0x6F3A_8060;
const GAME: u32 = 0x6FAB_65F4;
const HANDLE_OF: u32 = 0x6F43_0C80;
const OF_HANDLE: u32 = 0x6F42_8050;
/// An agent's record by its two numbers (fastcall), what's in it; the agent
/// a reference is to (thiscall: where its two numbers are, -1 both: none).
const AGENT: u32 = 0x6F03_FA30;
const AGENT_KIND: u32 = 0xC;
const AGENT_GONE: u32 = 0x20;
const AGENT_OBJECT: u32 = 0x54;
const AN_AGENT: u32 = u32::from_be_bytes(*b"+agl");
const REFERRED: u32 = 0x6F47_86B0;
const NONE: u32 = 0xFFFF_FFFF;

/// A unit's first ability (a reference), its flags (4: its abilities work).
const ABILITIES: u32 = 0x1DC;
const UNIT_FLAGS: u32 = 0x5C;
/// An ability's: its numbers as an agent, its flags (2: it works, 0x200: it
/// cools down), the next one's reference, its unit, its type, how many
/// times it's disabled and hidden, its level (0 the first).
const NUMBERS: u32 = 0xC;
pub(super) const FLAGS: u32 = 0x20;
const NEXT: u32 = 0x24;
pub(super) const UNIT: u32 = 0x30;
pub(super) const TYPE: u32 = 0x34;
pub(super) const DISABLED: u32 = 0x3C;
const HIDDEN: u32 = 0x40;
pub(super) const LEVEL: u32 = 0x50;
pub(super) const WORKS: u32 = 2;
const COOLING: u32 = 0x200;
/// A spell's: how long the whole of its cooldown is, the cooldown's timer.
const WHOLE: u32 = 0xB4;
const TIMER: u32 = 0xD0;
/// An ability's methods: its class; stopped, not working; begun, working;
/// its cooldown by the level (where, the level), what's left of one now
/// (where). A spell's: a cooldown begun (where the time is), ended.
const M_CLASS: u32 = 0x1C;
pub(super) const M_STOP: u32 = 0xE0;
pub(super) const M_BEGIN: u32 = 0xE4;
pub(super) const M_WORKS_NOT: u32 = 0xC4;
pub(super) const M_WORKS: u32 = 0xC8;
const M_COOLDOWN: u32 = 0x2EC;
const M_LEFT: u32 = 0x2DC;
const M_COOL: u32 = 0x3A4;
const M_COOLED: u32 = 0x3A8;
/// Its level one up, one down; how many its type has (fastcall).
const M_LEVEL_UP: u32 = 0x2E4;
const M_LEVEL_DOWN: u32 = 0x2E8;
const LEVELS_OF: u32 = 0x6F02_E570;
/// An ability's unit where it isn't kept in it yet (fastcall).
pub(super) const UNIT_FOUND: u32 = 0x6F47_2890;
/// Whether a class is another's (fastcall), the classes.
const IS_CLASS: u32 = 0x6F47_1910;
pub(super) const AN_ABILITY: u32 = u32::from_be_bytes(*b"abil");
pub(super) const A_BUFF: u32 = u32::from_be_bytes(*b"buff");
pub(super) const A_SPELL: u32 = u32::from_be_bytes(*b"AAsp");
const AN_AURA: u32 = u32::from_be_bytes(*b"aura");
/// A timer begun (thiscall: the timer; where the time is, the event, whom
/// it's told, 0, 0), the event of a cooldown's end.
const BEGIN: u32 = 0x6F47_78F0;
const COOLED: u32 = 0xD01BE;

/// A unit's ability by its id (thiscall: the unit, the id, of its kind
/// too, by its base, 1, 1), one taken off (thiscall: the unit; the
/// ability), one made for a unit (fastcall: the unit, the id; the item or
/// 0, 0, the item's slot): these before and after it (fastcall: the unit).
pub(super) const ABILITY: u32 = 0x6F07_87D0;
pub(super) const TAKE: u32 = 0x6F07_9CC0;
pub(super) const MAKE: u32 = 0x6F24_CDF0;
pub(super) const MAKING: u32 = 0x6F2B_34D0;
pub(super) const MADE: u32 = 0x6F2B_34A0;
/// The commands of a unit shown anew (fastcall: the unit), an ability's
/// button (fastcall: the ability).
pub(super) const SHOW_COMMANDS: u32 = 0x6F33_2830;
pub(super) const SHOW_BUTTON: u32 = 0x6F02_1270;
/// A spell that waits for its mana, or for what it would lack, set to do so
/// again (fastcall).
const WATCH_MANA: u32 = 0x6F05_C7D0;

/// A type's record (fastcall: the id, 0): whether there is such a type, how
/// many levels, each one's cost and cooldown.
pub(super) const TYPE_RECORD: u32 = 0x6F26_5ED0;
pub(super) const T_IS: u32 = 0x2C;
pub(super) const T_LEVELS: u32 = 0x50;
pub(super) const T_DATA: u32 = 0x54;
pub(super) const T_LEVEL: u32 = 0x68;
pub(super) const T_COST: u32 = 0x10;
pub(super) const T_COOLDOWN: u32 = 0x14;
pub(super) const T_BASE: u32 = 0x30;
/// An ability's cost (thiscall: the ability; the level), its cooldown
/// (thiscall; where, the level): all of the game asks these.
pub(super) const COST_OF: u32 = 0x6F02_E840;
const COOLDOWN_OF: u32 = 0x6F02_E890;

/// An item's: the unit that carries it (a reference), how many abilities it
/// may have, their references (12 bytes each); its slot (fastcall).
const CARRIER: u32 = 0x8C;
const SLOTS: u32 = 0x98;
const SLOT: u32 = 0x9C;
const SLOT_SIZE: u32 = 12;
const ITEM_SLOT: u32 = 0x6F2B_64D0;

/// An ability by what a save keeps of it.
pub(super) type Id = (u32, u32);

/// What the script made of one ability.
#[derive(Default, Clone)]
struct Own {
    /// By the level, 0 the first.
    cost: BTreeMap<u32, u32>,
    cooldown: BTreeMap<u32, u32>,
    disabled: u32,
    hidden: u32,
    /// An aura shut by `BlzUnitEnableAuras`, its button hidden with it.
    shut: bool,
    veiled: bool,
}

impl Own {
    fn is_empty(&self) -> bool {
        self.cost.is_empty() && self.cooldown.is_empty() && self.disabled == 0 && self.hidden == 0 && !self.shut && !self.veiled
    }
}

static KEPT: Mutex<BTreeMap<Id, Own>> = Mutex::new(BTreeMap::new());
static HOOKS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());

pub(super) fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

pub(super) fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

pub(super) fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

/// A word of the guest's for `f`, freed after.
pub(super) fn with_word<R>(v: u32, f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(4);
    wr(at, v);
    let r = f(at);
    heap::free(at);
    r
}

pub(super) fn method(cpu: &mut dyn Cpu, object: u32, m: u32, args: &[u32]) -> u32 {
    let f = rd(rd(object) + m);
    hook::call_fast(cpu, f, object, 0, args)
}

pub(super) fn id_of(object: u32) -> Id {
    (rd(object + NUMBERS), rd(object + NUMBERS + 4))
}

/// The object of an agent's numbers, if it's there still.
pub(super) fn agent(cpu: &mut dyn Cpu, id: Id) -> Option<u32> {
    let a = hook::call_fast(cpu, AGENT, id.0, id.1, &[]);
    (a != 0 && rd(a + AGENT_KIND) == AN_AGENT && rd(a + AGENT_GONE) == 0).then(|| rd(a + AGENT_OBJECT)).filter(|o| *o != 0)
}

/// The agent the reference at `at` is to.
pub(super) fn referred(cpu: &mut dyn Cpu, at: u32) -> Option<u32> {
    if rd(at) & rd(at + 4) == NONE {
        return None;
    }
    Some(hook::call_fast(cpu, REFERRED, at, 0, &[])).filter(|a| *a != 0)
}

/// The native's first argument, not one removed.
pub(super) fn first(c: &mut Call, of: u32) -> Option<u32> {
    let handle = c.arg(0);
    let o = Some(hook::call_fast(c.cpu, of, handle, 0, &[])).filter(|o| *o != 0)?;
    agent(c.cpu, id_of(o))
}

pub(super) fn is(cpu: &mut dyn Cpu, ability: u32, class: u32) -> bool {
    let own = method(cpu, ability, M_CLASS, &[]);
    hook::call_fast(cpu, IS_CLASS, own, class, &[]) != 0
}

pub(super) fn handle(cpu: &mut dyn Cpu, ability: u32) -> u64 {
    let state = hook::call_fast(cpu, SCRIPT_STATE, rd(GAME), 0, &[]);
    hook::call_fast(cpu, HANDLE_OF, state, 0, &[ability, 0]) as u64
}

/// The ability of a native's first two arguments: a unit's by its id.
fn ability(c: &mut Call) -> Option<u32> {
    let (u, id) = (first(c, UNIT_OF)?, c.arg(1));
    Some(hook::call_fast(c.cpu, ABILITY, u, 0, &[id, 0, 1, 1, 1])).filter(|a| id != 0 && *a != 0)
}

fn spell(c: &mut Call) -> Option<u32> {
    let a = ability(c)?;
    is(c.cpu, a, A_SPELL).then_some(a)
}

/// A unit's abilities, the last added first.
pub(super) fn abilities(cpu: &mut dyn Cpu, unit: u32) -> Vec<u32> {
    let mut all = Vec::new();
    let mut at = unit + ABILITIES;
    while let Some(a) = referred(cpu, at) {
        all.push(a);
        at = a + NEXT;
    }
    all
}

// By the handle.

fn unit_ability(c: &mut Call) -> u64 {
    ability(c).map_or(0, |a| handle(c.cpu, a))
}

fn unit_ability_at(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let index = c.arg(1) as usize;
    abilities(c.cpu, u).get(index).copied().map_or(0, |a| handle(c.cpu, a))
}

/// The ability of a native's first argument, a handle of one there is still.
pub(super) fn of_handle(c: &mut Call) -> Option<u32> {
    let h = c.arg(0);
    let state = hook::call_fast(c.cpu, SCRIPT_STATE, rd(GAME), 0, &[]);
    let a = hook::call_fast(c.cpu, OF_HANDLE, state, 0, &[h]);
    (a != 0 && agent(c.cpu, id_of(a)) == Some(a) && is(c.cpu, a, AN_ABILITY)).then_some(a)
}

fn ability_id(c: &mut Call) -> u64 {
    of_handle(c).map_or(0, |a| rd(a + TYPE)) as u64
}

// An item's.

/// Where the references to an item's abilities are, and those that are.
/// (One in a bag has none, though its spell is made to be used.)
pub(super) fn slots(cpu: &mut dyn Cpu, item: u32) -> Vec<(u32, Option<u32>)> {
    if super::reforged_equipment::is_bagged(item) {
        return Vec::new();
    }
    (0..rd(item + SLOTS).min(4)).map(|i| item + SLOT + i * SLOT_SIZE).map(|at| (at, referred(cpu, at))).collect()
}

fn item_ability(c: &mut Call) -> u64 {
    let Some(item) = first(c, ITEM_OF) else { return 0 };
    let id = c.arg(1);
    let a = slots(c.cpu, item).into_iter().filter_map(|s| s.1).find(|a| rd(a + TYPE) == id);
    a.map_or(0, |a| handle(c.cpu, a))
}

fn item_ability_at(c: &mut Call) -> u64 {
    let Some(item) = first(c, ITEM_OF) else { return 0 };
    let index = c.arg(1) as usize;
    let a = slots(c.cpu, item).into_iter().filter_map(|s| s.1).nth(index);
    a.map_or(0, |a| handle(c.cpu, a))
}

/// As the game gives a unit the abilities of an item it takes: they're the
/// unit's, there is none on the ground.
fn item_give(c: &mut Call, once: bool) -> Option<u32> {
    let (item, id) = (first(c, ITEM_OF)?, c.arg(1));
    let u = referred(c.cpu, item + CARRIER)?;
    let all = slots(c.cpu, item);
    type_record(c.cpu, id)?;
    if once && all.iter().any(|s| s.1.is_some_and(|a| rd(a + TYPE) == id)) {
        return None;
    }
    let at = all.iter().find(|s| s.1.is_none())?.0;
    let slot = hook::call_fast(c.cpu, ITEM_SLOT, item, 0, &[]);
    let a = give(c.cpu, u, id, item, slot)?;
    let n = id_of(a);
    wr(at, n.0);
    wr(at + 4, n.1);
    Some(a)
}

/// An ability made for a unit, an item's or its own.
fn give(cpu: &mut dyn Cpu, unit: u32, id: u32, item: u32, slot: u32) -> Option<u32> {
    hook::call_fast(cpu, MAKING, unit, 0, &[]);
    let a = hook::call_fast(cpu, MAKE, unit, id, &[item, 0, slot]);
    hook::call_fast(cpu, MADE, unit, 0, &[]);
    if a == 0 {
        return None;
    }
    hook::call_fast(cpu, SHOW_COMMANDS, unit, 0, &[]);
    Some(a)
}

fn item_add(c: &mut Call) -> u64 {
    item_give(c, false).is_some() as u64
}

fn item_take(c: &mut Call, all: bool) -> u64 {
    let Some(item) = first(c, ITEM_OF) else { return 0 };
    let id = c.arg(1);
    let Some(u) = referred(c.cpu, item + CARRIER) else { return 0 };
    let mut taken = 0;
    for (at, a) in slots(c.cpu, item) {
        let Some(a) = a.filter(|a| rd(a + TYPE) == id && (all || taken == 0)) else { continue };
        hook::call_fast(c.cpu, TAKE, u, 0, &[a]);
        wr(at, NONE);
        wr(at + 4, NONE);
        taken = 1;
    }
    if taken != 0 {
        hook::call_fast(c.cpu, SHOW_COMMANDS, u, 0, &[]);
    }
    taken
}

fn item_remove(c: &mut Call) -> u64 {
    item_take(c, false)
}

// The cost, the cooldown.

pub(super) fn type_record(cpu: &mut dyn Cpu, id: u32) -> Option<u32> {
    // (The game makes a record of any id asked for, an empty one of a
    // wrong one.)
    Some(hook::call_fast(cpu, TYPE_RECORD, id, 0, &[])).filter(|r| id != 0 && *r != 0 && rd(r + T_IS) != 0)
}

/// Where a type has a value of a level, 0 the first.
fn type_value(cpu: &mut dyn Cpu, id: u32, level: u32, field: u32) -> Option<u32> {
    let r = type_record(cpu, id)?;
    (level < rd(r + T_LEVELS)).then(|| rd(r + T_DATA) + level * T_LEVEL + field)
}

fn type_cost(c: &mut Call) -> u64 {
    let (id, level) = (c.arg(0), c.arg(1));
    type_value(c.cpu, id, level, T_COST).map_or(0, rd) as u64
}

fn type_cooldown(c: &mut Call) -> u64 {
    let (id, level) = (c.arg(0), c.arg(1));
    type_value(c.cpu, id, level, T_COOLDOWN).map_or(0, rd) as u64
}

fn unit_cost(c: &mut Call) -> u64 {
    let Some(a) = ability(c) else { return 0 };
    let level = c.arg(2);
    hook::call_fast(c.cpu, COST_OF, a, 0, &[level]) as u64
}

pub(super) fn cooldown_at(cpu: &mut dyn Cpu, ability: u32, level: u32) -> u32 {
    with_word(0, |at| {
        method(cpu, ability, M_COOLDOWN, &[at, level]);
        rd(at)
    })
}

fn unit_cooldown(c: &mut Call) -> u64 {
    let Some(a) = ability(c) else { return 0 };
    let level = c.arg(2);
    cooldown_at(c.cpu, a, level) as u64
}

/// A change of what's kept of an ability.
fn own(ability: u32, f: impl FnOnce(&mut Own)) {
    let (id, mut k) = (id_of(ability), KEPT.lock().unwrap());
    let o = k.entry(id).or_default();
    f(o);
    if o.is_empty() {
        k.remove(&id);
    }
}

fn kept(ability: u32) -> Own {
    KEPT.lock().unwrap().get(&id_of(ability)).cloned().unwrap_or_default()
}

/// The ability of the arguments with its type's level, the third.
fn at_level(c: &mut Call) -> Option<(u32, u32)> {
    let (a, level) = (ability(c)?, c.arg(2));
    type_value(c.cpu, rd(a + TYPE), level, 0).map(|_| (a, level))
}

fn set_unit_cost(c: &mut Call) -> u64 {
    if let Some((a, level)) = at_level(c) {
        let to = c.arg(3);
        set_cost(c.cpu, a, level, to);
    }
    0
}

pub(super) fn set_cost(cpu: &mut dyn Cpu, ability: u32, level: u32, to: u32) {
    own(ability, |o| {
        o.cost.insert(level, to);
    });
    switch(true);
    // It may be cast now, or not any more: its button's colour.
    if is(cpu, ability, A_SPELL) && rd(ability + DISABLED) as i32 <= 0 {
        hook::call_fast(cpu, WATCH_MANA, ability, 0, &[]);
    }
    hook::call_fast(cpu, SHOW_BUTTON, ability, 0, &[]);
}

fn set_unit_cooldown(c: &mut Call) -> u64 {
    if let Some((a, level)) = at_level(c) {
        set_cooldown(a, level, real(c.arg(3)));
    }
    0
}

pub(super) fn set_cooldown(ability: u32, level: u32, to: f32) {
    // (No NaN and nothing under 0, as the game reads a type's.)
    own(ability, |o| {
        o.cooldown.insert(level, to.max(0.0).to_bits());
    });
    switch(true);
}

fn on_cost(c: &mut Call, original: u32) -> u32 {
    let (a, edx, level) = (c.ecx, c.edx, c.arg(0));
    let set = KEPT.lock().unwrap().get(&id_of(a)).and_then(|o| o.cost.get(&level).copied());
    set.unwrap_or_else(|| hook::call_fast(c.cpu, original, a, edx, &[level]))
}

fn on_cooldown(c: &mut Call, original: u32) -> u32 {
    let (a, edx, out, level) = (c.ecx, c.edx, c.arg(0), c.arg(1));
    let set = KEPT.lock().unwrap().get(&id_of(a)).and_then(|o| o.cooldown.get(&level).copied());
    match set {
        Some(v) => {
            wr(out, v);
            out
        }
        None => hook::call_fast(c.cpu, original, a, edx, &[out, level]),
    }
}

// The cooldown now.

pub(super) fn left(cpu: &mut dyn Cpu, ability: u32) -> f32 {
    with_word(0, |at| {
        method(cpu, ability, M_LEFT, &[at]);
        real(at)
    })
}

/// The whole of the cooldown that goes on, or of the one there would be.
pub(super) fn whole(cpu: &mut dyn Cpu, spell: u32) -> f32 {
    if rd(spell + FLAGS) & COOLING != 0 { real(spell + WHOLE) } else { f32::from_bits(cooldown_at(cpu, spell, rd(spell + LEVEL))) }
}

/// `left` seconds left of a cooldown of `whole` (no less than what's left).
pub(super) fn cool(cpu: &mut dyn Cpu, spell: u32, left: f32, whole: f32) {
    let cooling = rd(spell + FLAGS) & COOLING != 0;
    if left.is_nan() || left <= 0.0 {
        if cooling {
            method(cpu, spell, M_COOLED, &[]);
        }
        return;
    }
    with_word(left.max(whole).to_bits(), |at| {
        method(cpu, spell, M_COOL, &[at]);
        if left < whole {
            wr(at, left.to_bits());
            hook::call_fast(cpu, BEGIN, spell + TIMER, 0, &[at, COOLED, spell, 0, 0]);
            hook::call_fast(cpu, SHOW_BUTTON, spell, 0, &[]);
        }
    });
}

fn unit_left(c: &mut Call) -> u64 {
    spell(c).map_or(0, |a| left(c.cpu, a).to_bits()) as u64
}

fn set_unit_left(c: &mut Call) -> u64 {
    let Some(a) = spell(c) else { return 0 };
    let to = real(c.arg(2));
    let w = whole(c.cpu, a);
    cool(c.cpu, a, to, w);
    0
}

fn add_unit_left(c: &mut Call) -> u64 {
    let Some(a) = spell(c) else { return 0 };
    let to = left(c.cpu, a) + real(c.arg(2));
    let w = whole(c.cpu, a);
    cool(c.cpu, a, to, w);
    0
}

/// What's left as a share of the whole, 0 to 1.
fn share(cpu: &mut dyn Cpu, spell: u32) -> f32 {
    let (l, w) = (left(cpu, spell), whole(cpu, spell));
    if l > 0.0 && w > 0.0 { l / w } else { 0.0 }
}

fn unit_share(c: &mut Call) -> u64 {
    spell(c).map_or(0, |a| share(c.cpu, a).to_bits()) as u64
}

fn set_share(cpu: &mut dyn Cpu, spell: u32, to: f32) {
    let w = whole(cpu, spell);
    cool(cpu, spell, to * w, w);
}

fn set_unit_share(c: &mut Call) -> u64 {
    let Some(a) = spell(c) else { return 0 };
    let to = real(c.arg(2));
    set_share(c.cpu, a, to);
    0
}

fn add_unit_share(c: &mut Call) -> u64 {
    let Some(a) = spell(c) else { return 0 };
    let to = share(c.cpu, a) + real(c.arg(2));
    set_share(c.cpu, a, to);
    0
}

fn start_cooldown(c: &mut Call) -> u64 {
    let Some(a) = spell(c) else { return 0 };
    let to = real(c.arg(2));
    cool(c.cpu, a, to, to);
    0
}

fn end_cooldown(c: &mut Call) -> u64 {
    if let Some(a) = spell(c) {
        cool(c.cpu, a, 0.0, 0.0);
    }
    0
}

// Disabled, hidden.

/// Disabled once more, or once less: as the game does it, but to those too
/// that it never disables (an aura).
fn disable(cpu: &mut dyn Cpu, ability: u32, yes: bool) {
    let was = rd(ability + DISABLED) as i32;
    let now = if yes { was + 1 } else { was - 1 };
    wr(ability + DISABLED, now as u32);
    // (On no one it isn't begun: counted for when it's given.)
    if unit_of(cpu, ability) == 0 {
        return;
    }
    if was <= 0 && now > 0 {
        method(cpu, ability, M_STOP, &[]);
        wr(ability + FLAGS, rd(ability + FLAGS) & !WORKS);
        method(cpu, ability, M_WORKS_NOT, &[]);
    } else if was > 0 && now <= 0 {
        method(cpu, ability, M_BEGIN, &[]);
        let unit = match rd(ability + UNIT) {
            0 => hook::call_fast(cpu, UNIT_FOUND, ability, 0, &[]),
            u => u,
        };
        if unit != 0 && rd(unit + UNIT_FLAGS) & 4 != 0 {
            wr(ability + FLAGS, rd(ability + FLAGS) | WORKS);
            method(cpu, ability, M_WORKS, &[]);
        }
    }
    hook::call_fast(cpu, SHOW_BUTTON, ability, 0, &[]);
}

fn hide(cpu: &mut dyn Cpu, ability: u32, yes: bool) {
    let was = rd(ability + HIDDEN);
    wr(ability + HIDDEN, if yes { was.wrapping_add(1) } else { was.wrapping_sub(1) });
    if unit_of(cpu, ability) == 0 {
        return;
    }
    hook::call_fast(cpu, SHOW_BUTTON, ability, 0, &[]);
}

/// On no unit it's disabled and hidden as often as the script did it: what its
/// unit's had it by is left with that unit.
pub(super) fn own_counts(ability: u32) {
    let k = kept(ability);
    wr(ability + DISABLED, k.disabled + k.shut as u32);
    wr(ability + HIDDEN, k.hidden + k.veiled as u32);
}

/// Put on a unit by `f`, which begins it as one enabled and adds the unit's
/// own; then disabled by what's the script's.
pub(super) fn begun(cpu: &mut dyn Cpu, ability: u32, f: impl FnOnce(&mut dyn Cpu)) {
    let (disabled, hidden) = (rd(ability + DISABLED), rd(ability + HIDDEN));
    wr(ability + DISABLED, 0);
    wr(ability + HIDDEN, 0);
    f(cpu);
    (0..disabled).for_each(|_| disable(cpu, ability, true));
    (0..hidden).for_each(|_| hide(cpu, ability, true));
}

/// But counted so: it works as it did.
pub(super) fn tell_disabled(ability: u32, yes: bool) {
    let was = rd(ability + DISABLED);
    wr(ability + DISABLED, if yes { was.wrapping_add(1) } else { was.wrapping_sub(1) });
}

/// One that always works adds nothing and works no more, or again, and isn't
/// counted so.
pub(super) fn idle(cpu: &mut dyn Cpu, ability: u32, yes: bool) {
    if super::reforged_fields::bonus_off(cpu, ability, yes) {
        return;
    }
    let works = rd(ability + FLAGS) & WORKS != 0;
    if yes && works {
        wr(ability + FLAGS, rd(ability + FLAGS) & !WORKS);
        method(cpu, ability, M_WORKS_NOT, &[]);
    } else if !yes && !works {
        let unit = unit_of(cpu, ability);
        if unit != 0 && rd(unit + UNIT_FLAGS) & 4 != 0 {
            wr(ability + FLAGS, rd(ability + FLAGS) | WORKS);
            method(cpu, ability, M_WORKS, &[]);
        }
    }
}

pub(super) fn base_of(cpu: &mut dyn Cpu, ability: u32) -> u32 {
    let id = rd(ability + TYPE);
    type_record(cpu, id).map_or(id, |r| rd(r + T_BASE))
}

/// Counted, never under none.
pub(super) fn count_disabled(cpu: &mut dyn Cpu, ability: u32, yes: bool) {
    if yes || kept(ability).disabled > 0 {
        own(ability, |o| o.disabled = if yes { o.disabled + 1 } else { o.disabled - 1 });
        disable(cpu, ability, yes);
    }
}

pub(super) fn count_hidden(cpu: &mut dyn Cpu, ability: u32, yes: bool) {
    if yes || kept(ability).hidden > 0 {
        own(ability, |o| o.hidden = if yes { o.hidden + 1 } else { o.hidden - 1 });
        hide(cpu, ability, yes);
    }
}

fn unit_disable(c: &mut Call) -> u64 {
    let Some(a) = ability(c) else { return 0 };
    let (off, hidden) = (c.arg(2) != 0, c.arg(3) != 0);
    count_hidden(c.cpu, a, hidden);
    count_disabled(c.cpu, a, off);
    0
}

fn unit_hide(c: &mut Call) -> u64 {
    let Some(a) = ability(c) else { return 0 };
    let hidden = c.arg(2) != 0;
    count_hidden(c.cpu, a, hidden);
    0
}

fn enable_auras(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let (on, shown) = (c.arg(1) != 0, c.arg(2) != 0);
    for a in abilities(c.cpu, u) {
        if !is(c.cpu, a, AN_AURA) {
            continue;
        }
        let k = kept(a);
        if k.shut == on {
            own(a, |o| o.shut = !on);
            disable(c.cpu, a, !on);
        }
        if shown && k.veiled == on {
            own(a, |o| o.veiled = !on);
            hide(c.cpu, a, !on);
        }
    }
    0
}

// UjAPI's: by the handle.

fn ability_level(c: &mut Call) -> u64 {
    of_handle(c).map_or(0, |a| rd(a + LEVEL) + 1) as u64
}

/// As `SetUnitAbilityLevel`: a level at a time, within the type's; the
/// level after it.
fn set_ability_level(c: &mut Call) -> u64 {
    let Some(a) = of_handle(c) else { return 0 };
    let to = c.arg(1) as i32;
    to_level(c.cpu, a, to)
}

pub(super) fn to_level(cpu: &mut dyn Cpu, a: u32, to: i32) -> u64 {
    let most = hook::call_fast(cpu, LEVELS_OF, a, 0, &[]) as i32;
    let to = to.max(1).min(most.max(1));
    // On no one nothing's begun by its level yet.
    if unit_of(cpu, a) == 0 {
        wr(a + LEVEL, to as u32 - 1);
        return to as u64;
    }
    for _ in 0..100 {
        let now = rd(a + LEVEL) as i32 + 1;
        let m = match to.cmp(&now) {
            std::cmp::Ordering::Greater => M_LEVEL_UP,
            std::cmp::Ordering::Less => M_LEVEL_DOWN,
            _ => break,
        };
        method(cpu, a, m, &[]);
    }
    (rd(a + LEVEL) + 1) as u64
}

fn base_id(c: &mut Call) -> u64 {
    let Some(a) = of_handle(c) else { return 0 };
    base_of(c.cpu, a) as u64
}

pub(super) fn unit_of(cpu: &mut dyn Cpu, ability: u32) -> u32 {
    match rd(ability + UNIT) {
        0 => hook::call_fast(cpu, UNIT_FOUND, ability, 0, &[]),
        u => u,
    }
}

pub(super) fn owner(c: &mut Call) -> u64 {
    let Some(a) = of_handle(c) else { return 0 };
    let u = unit_of(c.cpu, a);
    if u == 0 { 0 } else { handle(c.cpu, u) }
}

fn spell_of_handle(c: &mut Call) -> Option<u32> {
    let a = of_handle(c)?;
    is(c.cpu, a, A_SPELL).then_some(a)
}

fn cooldown(c: &mut Call) -> u64 {
    of_handle(c).map_or(0, |a| cooldown_at(c.cpu, a, rd(a + LEVEL))) as u64
}

fn set_own_cooldown(c: &mut Call) -> u64 {
    if let Some(a) = of_handle(c) {
        set_cooldown(a, rd(a + LEVEL), real(c.arg(1)));
    }
    0
}

fn remaining(c: &mut Call) -> u64 {
    spell_of_handle(c).map_or(0, |a| left(c.cpu, a).to_bits()) as u64
}

fn set_remaining(c: &mut Call) -> u64 {
    if let Some(a) = spell_of_handle(c) {
        let (to, w) = (real(c.arg(1)), whole(c.cpu, a));
        cool(c.cpu, a, to, w);
    }
    0
}

fn start(c: &mut Call) -> u64 {
    if let Some(a) = spell_of_handle(c) {
        let to = real(c.arg(1));
        cool(c.cpu, a, to, to);
    }
    0
}

fn on_its_cooldown(c: &mut Call) -> u64 {
    spell_of_handle(c).is_some_and(|a| rd(a + FLAGS) & COOLING != 0) as u64
}

fn enabled(c: &mut Call) -> u64 {
    of_handle(c).is_some_and(|a| rd(a + DISABLED) as i32 <= 0) as u64
}

/// On or off, not counted: all the script disabled it by is undone.
fn set_enabled(c: &mut Call) -> u64 {
    let Some(a) = of_handle(c) else { return 0 };
    if c.arg(1) != 0 {
        (0..kept(a).disabled).for_each(|_| count_disabled(c.cpu, a, false));
    } else if kept(a).disabled == 0 {
        count_disabled(c.cpu, a, true);
    }
    0
}

fn is_shown(ability: u32) -> bool {
    rd(ability + HIDDEN) as i32 <= 0
}

fn shown(c: &mut Call) -> u64 {
    of_handle(c).is_some_and(is_shown) as u64
}

fn show(c: &mut Call) -> u64 {
    if let Some(a) = of_handle(c) {
        let on = c.arg(1) != 0;
        count_hidden(c.cpu, a, !on);
    }
    0
}

/// `DisableAbility` (hide, disable) or `EnableAbility` (show, enable) of
/// one: each counted by itself.
fn turn(cpu: &mut dyn Cpu, a: u32, button: bool, works: bool, off: bool) {
    if button {
        count_hidden(cpu, a, off);
    }
    if works {
        count_disabled(cpu, a, off);
    }
}

fn turn_one<const OFF: bool>(c: &mut Call) -> u64 {
    if let Some(a) = of_handle(c) {
        let (button, works) = (c.arg(1) != 0, c.arg(2) != 0);
        turn(c.cpu, a, button, works, OFF);
    }
    0
}

fn remove(c: &mut Call) -> u64 {
    if let Some(a) = of_handle(c) {
        let u = unit_of(c.cpu, a);
        if u != 0 {
            hook::call_fast(c.cpu, TAKE, u, 0, &[a]);
            hook::call_fast(c.cpu, SHOW_COMMANDS, u, 0, &[]);
        } else {
            super::ability_ways::end(c.cpu, a);
        }
    }
    0
}

/// A handle that's an ability's of the class, else null.
pub(super) fn to<const CLASS: u32>(c: &mut Call) -> u64 {
    let h = c.arg(0);
    if of_handle(c).is_some_and(|a| is(c.cpu, a, CLASS)) { h as u64 } else { 0 }
}

fn spell_ability(c: &mut Call) -> u64 {
    const GET_SPELL_ABILITY: u32 = 0x6F3C_3380;
    super::unit_events::ability(c.cpu).unwrap_or_else(|| c.cpu.call(GET_SPELL_ABILITY, &[]) as u64)
}

// Of a unit's, several of one type among them.

/// A unit's abilities or its buffs, the last added first.
pub(super) fn of_unit(c: &mut Call, buffs: bool) -> Vec<u32> {
    let Some(u) = first(c, UNIT_OF) else { return Vec::new() };
    abilities(c.cpu, u).into_iter().filter(|a| is(c.cpu, *a, A_BUFF) == buffs).collect()
}

/// Those of the id that's the second argument.
fn of_id(c: &mut Call) -> Vec<u32> {
    let id = c.arg(1);
    of_unit(c, false).into_iter().filter(|a| rd(a + TYPE) == id).collect()
}

/// All of them, or the last added alone.
fn some_of_id(c: &mut Call, all: bool) -> Vec<u32> {
    let mut found = of_id(c);
    found.truncate(if all { found.len() } else { 1 });
    found
}

fn unit_ability_of(c: &mut Call) -> u64 {
    let i = c.arg(2) as usize;
    of_id(c).get(i).map_or(0, |a| handle(c.cpu, *a))
}

/// Those a script goes through: not what every unit has of the game's (the
/// attack, the move, the hero, the building).
pub(super) fn listed(c: &mut Call) -> Vec<u32> {
    of_unit(c, false).into_iter().filter(|a| !matches!(&rd(a + TYPE).to_be_bytes(), b"Aatk" | b"Amov" | b"AHer" | [b'A', _, b'b', b'u'])).collect()
}

fn unit_ability_listed(c: &mut Call) -> u64 {
    let i = c.arg(1) as usize;
    listed(c).get(i).map_or(0, |a| handle(c.cpu, *a))
}

fn count(c: &mut Call) -> u64 {
    let more = if c.arg(1) != 0 { of_unit(c, true).len() } else { 0 };
    (listed(c).len() + more) as u64
}

fn count_of_id(c: &mut Call) -> u64 {
    let id = c.arg(2);
    let mut all = of_unit(c, false);
    if c.arg(1) != 0 {
        all.extend(of_unit(c, true));
    }
    all.into_iter().filter(|a| rd(a + TYPE) == id).count() as u64
}

fn unit_add(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let (id, once) = (c.arg(1), c.arg(2) != 0);
    if type_record(c.cpu, id).is_none() || once && hook::call_fast(c.cpu, ABILITY, u, 0, &[id, 0, 1, 1, 1]) != 0 {
        return 0;
    }
    give(c.cpu, u, id, 0, 0).map_or(0, |a| handle(c.cpu, a))
}

fn unit_remove(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let all = c.arg(2) != 0;
    let mut taken = 0;
    for a in some_of_id(c, all) {
        // (One may go with another: a spell book's.)
        if agent(c.cpu, id_of(a)) == Some(a) {
            hook::call_fast(c.cpu, TAKE, u, 0, &[a]);
            taken = 1;
        }
    }
    if taken != 0 {
        hook::call_fast(c.cpu, SHOW_COMMANDS, u, 0, &[]);
    }
    taken
}

fn unit_shown(c: &mut Call) -> u64 {
    ability(c).is_some_and(is_shown) as u64
}

/// EX: whether all of the type is the last argument, else the last added.
fn unit_show<const EX: bool>(c: &mut Call) -> u64 {
    let (on, all) = (c.arg(2) != 0, EX && c.arg(3) != 0);
    some_of_id(c, all).into_iter().for_each(|a| count_hidden(c.cpu, a, !on));
    0
}

fn unit_turn<const OFF: bool, const EX: bool>(c: &mut Call) -> u64 {
    let (button, works, all) = (c.arg(2) != 0, c.arg(3) != 0, EX && c.arg(4) != 0);
    some_of_id(c, all).into_iter().for_each(|a| turn(c.cpu, a, button, works, OFF));
    0
}

// Of an item's.

fn item_ability_of(c: &mut Call) -> u64 {
    let Some(item) = first(c, ITEM_OF) else { return 0 };
    let (id, i) = (c.arg(1), c.arg(2) as usize);
    let a = slots(c.cpu, item).into_iter().filter_map(|s| s.1).filter(|a| rd(a + TYPE) == id).nth(i);
    a.map_or(0, |a| handle(c.cpu, a))
}

fn item_add_ability<const EX: bool>(c: &mut Call) -> u64 {
    let once = EX && c.arg(2) != 0;
    item_give(c, once).map_or(0, |a| handle(c.cpu, a))
}

fn item_remove_ability<const EX: bool>(c: &mut Call) -> u64 {
    let all = !EX || c.arg(2) != 0;
    item_take(c, all)
}

/// The costs and the cooldowns set of one given to another.
pub(super) fn copy_own(from: u32, to: u32) {
    let of = kept(from);
    let on = !of.cost.is_empty() || !of.cooldown.is_empty();
    own(to, |o| (o.cost, o.cooldown) = (of.cost, of.cooldown));
    if on {
        switch(true);
    }
}

/// The cost, the cooldown set of one again its type's; whether any was.
pub(super) fn reset(ability: u32) -> bool {
    let was = kept(ability);
    own(ability, |o| {
        o.cost.clear();
        o.cooldown.clear();
    });
    !was.cost.is_empty() || !was.cooldown.is_empty()
}

// The hooks, the save.

type Around = fn(&mut Call, u32) -> u32;

/// Off till a cost or a cooldown is set.
const AROUND: &[(u32, u16, Around)] = &[(COST_OF, 4, on_cost), (COOLDOWN_OF, 8, on_cooldown)];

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
            Err(e) => log::error!("abilities: the hook at {at:#x}: {e}"),
        }
    }
}

fn switch(on: bool) {
    HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
}

/// Another game: nothing kept.
pub fn forget() {
    let mut k = KEPT.lock().unwrap();
    if !k.is_empty() {
        k.clear();
        drop(k);
        switch(false);
    }
}

pub fn save(w: &mut Vec<u8>) {
    let k = KEPT.lock().unwrap();
    saved::u32(w, k.len() as u32);
    for (id, o) in k.iter() {
        saved::u32(w, id.0);
        saved::u32(w, id.1);
        for by_level in [&o.cost, &o.cooldown] {
            saved::u32(w, by_level.len() as u32);
            for (level, v) in by_level {
                saved::u32(w, *level);
                saved::u32(w, *v);
            }
        }
        for v in [o.disabled, o.hidden, o.shut as u32, o.veiled as u32] {
            saved::u32(w, v);
        }
    }
}

/// How often one is disabled and hidden is in the game's own save too.
pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let mut all = BTreeMap::new();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let mut o = Own::default();
        for by_level in [&mut o.cost, &mut o.cooldown] {
            for _ in 0..r.u32()? {
                by_level.insert(r.u32()?, r.u32()?);
            }
        }
        (o.disabled, o.hidden, o.shut, o.veiled) = (r.u32()?, r.u32()?, r.u32()? != 0, r.u32()? != 0);
        // (One removed before the save.)
        if agent(cpu, id).is_some() {
            all.insert(id, o);
        }
    }
    let on = all.values().any(|o| !o.cost.is_empty() || !o.cooldown.is_empty());
    *KEPT.lock().unwrap() = all;
    switch(on);
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzGetUnitAbility", signature: "(Hunit;I)Hability;", handler: unit_ability },
    Native { name: "BlzGetUnitAbilityByIndex", signature: "(Hunit;I)Hability;", handler: unit_ability_at },
    Native { name: "BlzGetAbilityId", signature: "(Hability;)I", handler: ability_id },
    Native { name: "BlzGetItemAbility", signature: "(Hitem;I)Hability;", handler: item_ability },
    Native { name: "BlzGetItemAbilityByIndex", signature: "(Hitem;I)Hability;", handler: item_ability_at },
    Native { name: "BlzItemAddAbility", signature: "(Hitem;I)B", handler: item_add },
    Native { name: "BlzItemRemoveAbility", signature: "(Hitem;I)B", handler: item_remove },
    Native { name: "BlzGetAbilityCooldown", signature: "(II)R", handler: type_cooldown },
    Native { name: "BlzGetAbilityManaCost", signature: "(II)I", handler: type_cost },
    Native { name: "BlzGetUnitAbilityCooldown", signature: "(Hunit;II)R", handler: unit_cooldown },
    Native { name: "BlzSetUnitAbilityCooldown", signature: "(Hunit;IIR)V", handler: set_unit_cooldown },
    Native { name: "BlzGetUnitAbilityCooldownRemaining", signature: "(Hunit;I)R", handler: unit_left },
    Native { name: "BlzSetUnitAbilityCooldownRemaining", signature: "(Hunit;IR)V", handler: set_unit_left },
    Native { name: "BlzAdjustUnitAbilityCooldownRemaining", signature: "(Hunit;IR)V", handler: add_unit_left },
    Native { name: "BlzGetUnitAbilityCooldownPercent", signature: "(Hunit;I)R", handler: unit_share },
    Native { name: "BlzSetUnitAbilityCooldownPercent", signature: "(Hunit;IR)V", handler: set_unit_share },
    Native { name: "BlzAdjustUnitAbilityCooldownPercent", signature: "(Hunit;IR)V", handler: add_unit_share },
    Native { name: "BlzStartUnitAbilityCooldown", signature: "(Hunit;IR)V", handler: start_cooldown },
    Native { name: "BlzEndUnitAbilityCooldown", signature: "(Hunit;I)V", handler: end_cooldown },
    Native { name: "BlzGetUnitAbilityManaCost", signature: "(Hunit;II)I", handler: unit_cost },
    Native { name: "BlzSetUnitAbilityManaCost", signature: "(Hunit;III)V", handler: set_unit_cost },
    Native { name: "BlzUnitDisableAbility", signature: "(Hunit;IBB)V", handler: unit_disable },
    Native { name: "BlzUnitHideAbility", signature: "(Hunit;IB)V", handler: unit_hide },
    Native { name: "BlzUnitEnableAuras", signature: "(Hunit;BB)V", handler: enable_auras },
    // UjAPI's.
    Native { name: "GetUnitAbility", signature: "(Hunit;I)Hability;", handler: unit_ability },
    Native { name: "GetUnitAbilityEx", signature: "(Hunit;II)Hability;", handler: unit_ability_of },
    Native { name: "GetUnitAbilityByIndex", signature: "(Hunit;I)Hability;", handler: unit_ability_listed },
    Native { name: "CountUnitAbilities", signature: "(Hunit;B)I", handler: count },
    Native { name: "CountUnitAbilitiesWithTypeId", signature: "(Hunit;BI)I", handler: count_of_id },
    Native { name: "UnitAddAbilityEx", signature: "(Hunit;IB)Hability;", handler: unit_add },
    Native { name: "UnitRemoveAbilityEx", signature: "(Hunit;IB)B", handler: unit_remove },
    Native { name: "IsUnitAbilityVisible", signature: "(Hunit;I)B", handler: unit_shown },
    Native { name: "ShowUnitAbility", signature: "(Hunit;IB)V", handler: unit_show::<false> },
    Native { name: "ShowUnitAbilityEx", signature: "(Hunit;IBB)V", handler: unit_show::<true> },
    Native { name: "DisableUnitAbility", signature: "(Hunit;IBB)V", handler: unit_turn::<true, false> },
    Native { name: "DisableUnitAbilityEx", signature: "(Hunit;IBBB)V", handler: unit_turn::<true, true> },
    Native { name: "EnableUnitAbility", signature: "(Hunit;IBB)V", handler: unit_turn::<false, false> },
    Native { name: "EnableUnitAbilityEx", signature: "(Hunit;IBBB)V", handler: unit_turn::<false, true> },
    Native { name: "HandleToAbility", signature: "(Hhandle;)Hability;", handler: to::<AN_ABILITY> },
    Native { name: "GetTriggerAbility", signature: "()Hability;", handler: spell_ability },
    Native { name: "GetAbilityTypeId", signature: "(Hability;)I", handler: ability_id },
    Native { name: "GetAbilityBaseTypeId", signature: "(Hability;)I", handler: base_id },
    Native { name: "GetAbilityOwner", signature: "(Hability;)Hunit;", handler: owner },
    Native { name: "GetAbilityLevel", signature: "(Hability;)I", handler: ability_level },
    Native { name: "SetAbilityLevel", signature: "(Hability;I)I", handler: set_ability_level },
    Native { name: "GetAbilityCooldown", signature: "(Hability;)R", handler: cooldown },
    Native { name: "SetAbilityCooldown", signature: "(Hability;R)V", handler: set_own_cooldown },
    Native { name: "GetAbilityRemainingCooldown", signature: "(Hability;)R", handler: remaining },
    Native { name: "SetAbilityRemainingCooldown", signature: "(Hability;R)V", handler: set_remaining },
    Native { name: "StartAbilityCooldown", signature: "(Hability;R)V", handler: start },
    Native { name: "IsAbilityOnCooldown", signature: "(Hability;)B", handler: on_its_cooldown },
    Native { name: "IsAbilityEnabled", signature: "(Hability;)B", handler: enabled },
    Native { name: "SetAbilityEnabled", signature: "(Hability;B)V", handler: set_enabled },
    Native { name: "IsAbilityVisible", signature: "(Hability;)B", handler: shown },
    Native { name: "ShowAbility", signature: "(Hability;B)V", handler: show },
    Native { name: "DisableAbility", signature: "(Hability;BB)V", handler: turn_one::<true> },
    Native { name: "EnableAbility", signature: "(Hability;BB)V", handler: turn_one::<false> },
    Native { name: "RemoveAbility", signature: "(Hability;)V", handler: remove },
    Native { name: "GetItemAbilityById", signature: "(Hitem;I)Hability;", handler: item_ability },
    Native { name: "GetItemAbilityByIdEx", signature: "(Hitem;II)Hability;", handler: item_ability_of },
    Native { name: "GetItemAbilityByIndex", signature: "(Hitem;I)Hability;", handler: item_ability_at },
    Native { name: "ItemAddAbilityById", signature: "(Hitem;I)Hability;", handler: item_add_ability::<false> },
    Native { name: "ItemAddAbilityByIdEx", signature: "(Hitem;IB)Hability;", handler: item_add_ability::<true> },
    Native { name: "ItemRemoveAbilityById", signature: "(Hitem;I)B", handler: item_remove_ability::<false> },
    Native { name: "ItemRemoveAbilityByIdEx", signature: "(Hitem;IB)B", handler: item_remove_ability::<true> },
];
