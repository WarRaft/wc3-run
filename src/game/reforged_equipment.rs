//! Reforged's bags and equipment: what a unit has in them, its natives
//! (docs/reforged-api.md, docs/extensions.md "Bags and equipment").
//!
//! An item in a bag or worn is the unit's as one in its inventory is: hidden,
//! its holder the unit. Which place it's in is kept here by the agents'
//! numbers (a save keeps both). A worn one's abilities are made and taken as
//! the game does an inventory's (`Item_AddAbilities`), in a slot past any of
//! its own, so their orders are nobody else's; a bagged one's aren't made,
//! but the spell of one used from there.
//!
//! The game asks its inventory for everything (has it the item, take it out,
//! is it full, a place for one more): the few functions it does it by are
//! hooked, on only for a map that names a bag, the slots or an item's type of
//! equipment (`equipment_data`). So a unit with a bag has an inventory: one
//! with no slots of its own is given (`COMPANION`).

use super::equipment_data::{self as data, Ability};
use super::reforged_abilities::{ABILITY, FLAGS, LEVEL, MADE, MAKE, MAKING, T_DATA, T_LEVEL, TAKE, TYPE, abilities, agent, first, id_of, is, method, referred, type_record, with_word};
use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// Game.dll's: a unit, an item by its handle (fastcall).
const UNIT_OF: u32 = 0x6F3B_DCB0;
const ITEM_OF: u32 = 0x6F3B_EB50;
/// The script's state (fastcall: the game), an agent's handle (thiscall).
const SCRIPT_STATE: u32 = 0x6F3A_8060;
const GAME: u32 = 0x6FAB_65F4;
const HANDLE_OF: u32 = 0x6F43_0C80;

/// A unit's inventory; its flags: dead, an illusion.
const INVENTORY: u32 = 0x1F8;
const UNIT_FLAGS: u32 = 0x5C;
const DEAD: u32 = 0x100;
const ILLUSION: u32 = 0x4000_0000;
/// An inventory's: its unit, whose items' cooldowns it keeps (how many, the
/// groups, their timers of 20 bytes), what `ADD_ABILITIES` is given.
const I_UNIT: u32 = 0x30;
const I_COOLDOWNS: u32 = 0xBC;
const I_GROUPS: u32 = 0xC0;
const I_TIMERS: u32 = 0xDC;
const I_GIVEN: u32 = 0xB8;
/// It's going with its unit.
const GOING: u32 = 0x100;
/// An item's: its type, flags, holder (a reference), its abilities'
/// references (how many, 12 bytes each), its own cooldown's timer.
const I_TYPE: u32 = 0x30;
const HOLDER: u32 = 0x8C;
const I_SLOTS: u32 = 0x98;
const I_SLOT: u32 = 0x9C;
const HID: u32 = 1;
const DROPS: u32 = 0x80;
const COUNTED: u32 = 0x100;
const USABLE: u32 = 0x200;
const PERISHES: u32 = 0x1000;
/// Its methods: hidden, whether it's destroyed.
const M_HIDE: u32 = 0x84;
const M_GONE: u32 = 0x13C;
/// A widget's place (a method), its point (thiscall; where: x, y, z), an item
/// put on the ground (thiscall; where x is, where y, -1).
const M_PLACE: u32 = 0xB8;
const POINT_OF: u32 = 0x6F47_43A0;
const TO_GROUND: u32 = 0x6F2B_6AE0;
const NONE: u32 = 0xFFFF_FFFF;

/// The inventory's functions (thiscall: the inventory): has it the item, the
/// item taken out, one put in a slot (item, slot, sound), in the first free
/// one (item, sound), is it full, its size, the item in a slot, the unit's
/// death, a cooldown begun (item, left, whole), an order to put an item in a
/// slot done (the event).
const HAS: u32 = 0x6F0F_8E80;
const REMOVE: u32 = 0x6F0F_0F80;
const PUT: u32 = 0x6F0F_8C10;
const PUT_FREE: u32 = 0x6F0F_D040;
const FULL: u32 = 0x6F0F_0E80;
const SIZE: u32 = 0x6F0E_4050;
const IN_SLOT: u32 = 0x6F0F_0F00;
const DIED: u32 = 0x6F0F_0CE0;
const COOL: u32 = 0x6F0E_3F30;
const TO_SLOT_DONE: u32 = 0x6F0F_1810;
/// An inventory's data B of a level: does it drop all at death (thiscall:
/// the ability; where, the level).
const DATA_B: u32 = 0x6F02_EA50;
/// Whether a unit has an ability of a class at work (fastcall: the unit, the
/// class), the class of a reincarnation about to be (`OrXe`).
const HAS_WORKING: u32 = 0x6F1D_B690;
const REINCARNATES: u32 = 0x584F_7265;

/// An item's functions (thiscall: the item): its abilities given to a unit
/// (unit, used at once, slot, 1, the inventory's `I_GIVEN`), taken (fastcall),
/// its slot (fastcall), its cooldown begun
/// (left, whole), its own's left and whole (where), kept (left, whole), its
/// end (fastcall).
const ADD_ABILITIES: u32 = 0x6F2B_9600;
const REMOVE_ABILITIES: u32 = 0x6F2B_7E60;
const SLOT_OF: u32 = 0x6F2B_64D0;
const ITEM_COOL: u32 = 0x6F2B_7040;
const OWN_LEFT: u32 = 0x6F2B_7EF0;
const OWN_WHOLE: u32 = 0x6F2B_7F40;
const KEEP_COOLDOWN: u32 = 0x6F2B_5CC0;
const DESTROY: u32 = 0x6F2B_8270;
/// An item type's cooldown group, its abilities' text (fastcall: the type).
const GROUP: u32 = 0x6F2B_8D70;
const ABILITY_LIST: u32 = 0x6F2B_9020;
const CHARS: u32 = 0x6F4C_4660;
/// The unit's: an item put at its feet (thiscall: the unit; the item), one
/// taken from it told, one come to it told (thiscall: the unit; the item).
const TO_FEET: u32 = 0x6F28_2E40;
const TELL_DROP: u32 = 0x6F29_94D0;
const TELL_PICK: u32 = 0x6F29_9610;
/// The game's natives' numbers of those two events, and their player's.
const PICK_EVENT: u32 = 0x8_0256;
const PLAYER_PICK_EVENT: u32 = 0x8_0231;
const PLAYER_TELL_PICK: u32 = 0x6F41_D410;
/// All of a unit's abilities taken off as it goes (fastcall).
const STRIP: u32 = 0x6F07_9F40;
/// A player written to a save, read from one (thiscall: the stream): each of
/// its events' triggers by a method (thiscall: the stream, the event, 1024),
/// up to the game's own last. The player's of an item taken off is past it.
const SAVE_PLAYER: u32 = 0x6F41_5BF0;
const LOAD_PLAYER: u32 = 0x6F41_9720;
const M_SAVE_EVENT: u32 = 0x50;
const M_LOAD_EVENT: u32 = 0x54;
const PLAYER_UNEQUIP: u32 = 0x8_0200 + super::reforged_damage::UNEQUIP.1;
/// A unit's type changed (thiscall, 40 bytes); its inventory and commands
/// shown anew (fastcall).
const CHANGE_TYPE: u32 = 0x6F2A_1F20;
/// An item's type changed where it is (thiscall: the item; the type): what
/// the ability `AIri` does.
const CHANGE_ITEM: u32 = 0x6F2B_91D0;
const SHOW_ITEMS: u32 = 0x6F33_29B0;
const SHOW_COMMANDS: u32 = 0x6F33_2830;
/// The natives that change a unit's ability's level.
const LEVELS: [u32; 3] = [0x6F3C_71B0, 0x6F3C_70B0, 0x6F3C_7130];
/// The natives that add a unit an ability, take one off, tell its level.
const ADD_ABILITY: u32 = 0x6F3C_82A0;
const REMOVE_ABILITY: u32 = 0x6F3C_8310;
const ABILITY_LEVEL: u32 = 0x6F3C_7290;
/// The item an order is of (fastcall: the order); the game's natives of a
/// unit's items.
const ORDER_ITEM: u32 = 0x6F28_6390;
const DROP_POINT: u32 = 0x6F3C_8F30;
const DROP_TARGET: u32 = 0x6F3C_8FA0;
const USE_ITEM: u32 = 0x6F3C_9090;
const USE_POINT: u32 = 0x6F3C_9100;
const USE_TARGET: u32 = 0x6F3C_9170;
/// The data of the event an action or a condition runs for; the
/// item of a unit's, of a player's (fastcall: the data).
const EVENT_DATA: u32 = 0x6F3C_1D60;
const UNIT_EVENT_ITEM: u32 = 0x6F26_FC70;
const PLAYER_EVENT_ITEM: u32 = 0x6F40_B720;
/// A random item type (fastcall: the class, the level; the one that isn't it,
/// those no item may turn into too, those not picked at random too), whether
/// an item may turn into one of a type (fastcall: the type).
const CHOOSE: u32 = 0x6F2B_9E10;
const MORPHS: u32 = 0x6F2B_8CE0;

/// The slots a worn item's abilities are in (0x800 and its own), a bagged
/// one's that was used.
const WORN: u32 = 0x800;
const LENT: u32 = 0x809;
const SPELL: u32 = u32::from_be_bytes(*b"AAsp");

/// How many slots of equipment there are, how large a bag may be.
pub const SLOTS: u32 = 9;
pub const BAG_MOST: u32 = 30;
/// Reforged's equipment types: a ring's has two slots.
const RING: u8 = 5;
const ANY_TYPE: u32 = 9;
const ANY_TAG: u32 = 8;
/// The game's any class of items; jvm's own of equipment.
const CLASS_ANY: u32 = 8;
const CLASS_EQUIPMENT: u32 = 9;

type Id = (u32, u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    /// The inventory's own.
    Slot(u32),
    Bag(u32),
    Worn(u32),
}

#[derive(Default)]
struct Kept {
    /// Each item's unit and place, never one of the inventory's own.
    items: BTreeMap<Id, (Id, Place)>,
    /// A unit's bagged item whose spell is made.
    lent: BTreeMap<Id, Id>,
}

static KEPT: Mutex<Kept> = Mutex::new(Kept { items: BTreeMap::new(), lent: BTreeMap::new() });
/// What the map has of ours; whether it has.
static DATA: Mutex<Option<Arc<data::Data>>> = Mutex::new(None);
static ON: AtomicBool = AtomicBool::new(false);
static HOOKS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());
/// Items change places: they don't come and go, nothing's told.
static MOVING: AtomicU32 = AtomicU32::new(0);
/// A step isn't done yet (`whole`); the units to be looked at after.
static CHANGING: AtomicU32 = AtomicU32::new(0);
static UNSETTLED: Mutex<BTreeSet<Id>> = Mutex::new(BTreeSet::new());
/// The game's functions that tell of the equipment (`tells`).
static TELLS: Mutex<[u32; 2]> = Mutex::new([0; 2]);

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

fn fast(cpu: &mut dyn Cpu, f: u32, ecx: u32, args: &[u32]) -> u32 {
    hook::call_fast(cpu, f, ecx, 0, args)
}

/// Whether the map has any bag, slots or equipment.
pub(super) fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Whatever `f` does isn't told to the triggers.
fn quietly<R>(f: impl FnOnce() -> R) -> R {
    MOVING.fetch_add(1, Ordering::Relaxed);
    let r = f();
    MOVING.fetch_sub(1, Ordering::Relaxed);
    r
}

// What a unit and an item are.

fn inventory(unit: u32) -> u32 {
    rd(unit + INVENTORY)
}

fn of_type(id: u32) -> Option<Ability> {
    DATA.lock().unwrap().as_ref()?.abilities.get(&id).copied()
}

/// A step of the game's or of ours: what a unit no longer has a place for is
/// looked at when it's done, not amid it.
fn whole<R>(cpu: &mut dyn Cpu, f: impl FnOnce(&mut dyn Cpu) -> R) -> R {
    CHANGING.fetch_add(1, Ordering::Relaxed);
    let r = f(cpu);
    if CHANGING.fetch_sub(1, Ordering::Relaxed) == 1 {
        while let Some(u) = pop() {
            if let Some(u) = agent(cpu, u) {
                settle(cpu, u);
            }
        }
    }
    r
}

fn pop() -> Option<Id> {
    UNSETTLED.lock().unwrap().pop_first()
}

/// The unit's ability of a kind of ours, the last added.
fn ours(cpu: &mut dyn Cpu, unit: u32, kind: Ability) -> Option<u32> {
    // (8: it's being taken off.)
    abilities(cpu, unit).into_iter().find(|a| rd(a + FLAGS) & 8 == 0 && of_type(rd(a + TYPE)) == Some(kind))
}

/// The largest of the unit's bags (an ability of its own, an item's): its
/// ability, how many places it has. One `but` gives isn't counted.
fn bag(cpu: &mut dyn Cpu, unit: u32, but: u32) -> Option<(u32, u32)> {
    if !on() || rd(unit + UNIT_FLAGS) & ILLUSION != 0 {
        return None;
    }
    let of_it: Vec<u32> = if but == 0 { Vec::new() } else { (0..rd(but + I_SLOTS).min(4)).filter_map(|i| referred(cpu, but + I_SLOT + i * 12)).collect() };
    let mut best = None;
    for a in abilities(cpu, unit) {
        // (8: it's being taken off.)
        if rd(a + FLAGS) & 8 != 0 || of_type(rd(a + TYPE)) != Some(Ability::Bag) || of_it.contains(&a) {
            continue;
        }
        let Some(r) = type_record(cpu, rd(a + TYPE)) else { continue };
        let level = rd(r + T_DATA) + rd(a + LEVEL) * T_LEVEL;
        // Its own field (data F), else the table's (data A).
        let (own, table) = (real(level + 0x34), real(level + 0x20));
        let size = (if own >= 1.0 { own } else { table }).clamp(1.0, BAG_MOST as f32) as u32;
        if best.is_none_or(|(_, n)| size > n) {
            best = Some((a, size));
        }
    }
    best
}

/// How many places the unit's bag has, 0 for no bag.
pub fn bag_size(cpu: &mut dyn Cpu, unit: u32) -> u32 {
    bag(cpu, unit, 0).map_or(0, |b| b.1)
}

/// The ability (its type) that gives the unit its bag, 0 for none.
pub fn bag_ability(cpu: &mut dyn Cpu, unit: u32) -> u32 {
    bag(cpu, unit, 0).map_or(0, |b| rd(b.0 + TYPE))
}

/// Whether the unit can wear equipment: it has the slots, and a bag.
pub fn can_wear(cpu: &mut dyn Cpu, unit: u32) -> bool {
    bag_size(cpu, unit) != 0 && ours(cpu, unit, Ability::Slots).is_some()
}

fn traits(item: u32) -> (u8, u8) {
    traits_of(rd(item + I_TYPE))
}

fn traits_of(id: u32) -> (u8, u8) {
    DATA.lock().unwrap().as_ref().and_then(|d| d.items.get(&id).copied()).unwrap_or_default()
}

/// An item's equipment type, Reforged's number of it (0: none).
pub fn kind(_cpu: &mut dyn Cpu, item: u32) -> u8 {
    traits(item).0
}

/// The slots an equipment type goes to.
fn slots_of(kind: u8) -> &'static [u32] {
    match kind {
        1 => &[0],
        2 => &[1],
        3 => &[2],
        4 => &[3],
        RING => &[4, 5],
        6 => &[6],
        7 => &[7],
        8 => &[8],
        _ => &[],
    }
}

// Where the items are.

fn kept_at(unit: u32, place: Place) -> Option<Id> {
    let unit = id_of(unit);
    KEPT.lock().unwrap().items.iter().find(|(_, v)| **v == (unit, place)).map(|(i, _)| *i)
}

fn at(cpu: &mut dyn Cpu, unit: u32, place: Place) -> u32 {
    if let Place::Slot(s) = place {
        let i = inventory(unit);
        return if i == 0 || s >= fast(cpu, SIZE, i, &[]) { 0 } else { fast(cpu, IN_SLOT, i, &[s]) };
    }
    if !on() {
        return 0;
    }
    kept_at(unit, place).and_then(|i| agent(cpu, i)).unwrap_or(0)
}

/// The item in a place of the unit's bag, 0 for none.
pub fn bagged(cpu: &mut dyn Cpu, unit: u32, slot: u32) -> u32 {
    at(cpu, unit, Place::Bag(slot))
}

/// The item in a slot of the unit's equipment, 0 for none.
pub fn worn(cpu: &mut dyn Cpu, unit: u32, slot: u32) -> u32 {
    at(cpu, unit, Place::Worn(slot))
}

/// Whether an item is in a bag: it has no abilities there.
pub(super) fn is_bagged(item: u32) -> bool {
    on() && matches!(kept(item), Some((_, Place::Bag(_))))
}

/// The place of ours an item is in, and its unit's numbers.
fn kept(item: u32) -> Option<(Id, Place)> {
    KEPT.lock().unwrap().items.get(&id_of(item)).copied()
}

/// The place of ours an item is in, of this unit.
fn kept_by(unit: u32, item: u32) -> Option<Place> {
    kept(item).filter(|(u, _)| *u == id_of(unit)).map(|(_, p)| p)
}

fn place(cpu: &mut dyn Cpu, unit: u32, item: u32) -> Option<Place> {
    if let Some(p) = kept_by(unit, item) {
        return Some(p);
    }
    let i = inventory(unit);
    let n = if i == 0 { 0 } else { fast(cpu, SIZE, i, &[]) };
    (0..n).find(|s| fast(cpu, IN_SLOT, i, &[*s]) == item).map(Place::Slot)
}

fn free_slot(cpu: &mut dyn Cpu, unit: u32) -> Option<Place> {
    let i = inventory(unit);
    let n = if i == 0 { 0 } else { fast(cpu, SIZE, i, &[]) };
    (0..n).find(|s| fast(cpu, IN_SLOT, i, &[*s]) == 0).map(Place::Slot)
}

/// A free place of the bag for an item: none for the one that gives the bag.
fn free_bag(cpu: &mut dyn Cpu, unit: u32, item: u32) -> Option<Place> {
    let n = bag(cpu, unit, item).map_or(0, |b| b.1);
    (0..n).map(Place::Bag).find(|p| kept_at(unit, *p).is_none())
}

/// Whether an item may be in a place.
fn fits(cpu: &mut dyn Cpu, unit: u32, item: u32, to: Place) -> bool {
    match to {
        Place::Slot(s) => inventory(unit) != 0 && s < fast(cpu, SIZE, inventory(unit), &[]),
        Place::Bag(s) => s < bag(cpu, unit, item).map_or(0, |b| b.1),
        Place::Worn(s) => can_wear(cpu, unit) && slots_of(kind(cpu, item)).contains(&s),
    }
}

// The cooldowns: an inventory keeps them by the items' group.

/// What's left of an item's cooldown and the whole of it, in seconds: by the
/// inventory of the unit that has it, or its own.
pub fn cooldown(cpu: &mut dyn Cpu, unit: u32, item: u32) -> (f32, f32) {
    let mut r = own_cooldown(cpu, item);
    let i = inventory(unit);
    if i == 0 {
        return r;
    }
    let group = fast(cpu, GROUP, rd(item + I_TYPE), &[]);
    if let Some(n) = (0..rd(i + I_COOLDOWNS)).rev().find(|n| rd(i + I_GROUPS + n * 4) == group) {
        let timer = i + I_TIMERS + n * 20;
        let ask = |cpu: &mut dyn Cpu, m: u32| {
            with_word(0, |out| {
                method(cpu, timer, m, &[out]);
                real(out)
            })
        };
        let of = (ask(cpu, 0x18), ask(cpu, 0x10));
        if of.0 > r.0 {
            r = of;
        }
    }
    r
}

fn own_cooldown(cpu: &mut dyn Cpu, item: u32) -> (f32, f32) {
    let ask = |cpu: &mut dyn Cpu, f: u32| {
        with_word(0, |out| {
            fast(cpu, f, item, &[out]);
            real(out)
        })
    };
    (ask(cpu, OWN_LEFT), ask(cpu, OWN_WHOLE))
}

/// The cooldown of an item's abilities just made: what the inventory, or the
/// item, still has of it.
fn cool_on(cpu: &mut dyn Cpu, unit: u32, item: u32) {
    let (left, whole) = cooldown(cpu, unit, item);
    if left > 0.0 && whole > 0.0 {
        with_word(left.to_bits(), |l| with_word(whole.to_bits(), |w| fast(cpu, ITEM_COOL, item, &[l, w])));
    }
}

// Items put in places and taken out of them.

/// A bagged item's spell made, the one's lent before no more.
fn lend(cpu: &mut dyn Cpu, unit: u32, item: u32) {
    let was = KEPT.lock().unwrap().lent.remove(&id_of(unit));
    if let Some(i) = was.and_then(|i| agent(cpu, i))
        && matches!(kept_by(unit, i), Some(Place::Bag(_)))
    {
        take_abilities(cpu, unit, i);
    }
    let list = fast(cpu, ABILITY_LIST, rd(item + I_TYPE), &[]);
    let list = if list == 0 { 0 } else { fast(cpu, CHARS, list, &[]) };
    let ids: Vec<u32> = hook::text_at(list).unwrap_or_default().split([',', ' ', '-', '_', '\t']).filter_map(|s| <[u8; 4]>::try_from(s.as_bytes()).ok()).map(u32::from_be_bytes).collect();
    for id in ids {
        if type_record(cpu, id).is_none() {
            continue;
        }
        fast(cpu, MAKING, unit, &[]);
        let a = hook::call_fast(cpu, MAKE, unit, id, &[item, 0, LENT]);
        fast(cpu, MADE, unit, &[]);
        if a == 0 {
            continue;
        }
        if !is(cpu, a, SPELL) {
            fast(cpu, TAKE, unit, &[a]);
            continue;
        }
        let n = id_of(a);
        wr(item + I_SLOT, n.0);
        wr(item + I_SLOT + 4, n.1);
        KEPT.lock().unwrap().lent.insert(id_of(unit), id_of(item));
        cool_on(cpu, unit, item);
        return;
    }
}

/// A bagged item's spell made, if it isn't: before the item is used.
fn ready(cpu: &mut dyn Cpu, unit: u32, item: u32) {
    let lent = KEPT.lock().unwrap().lent.get(&id_of(unit)).copied();
    if matches!(kept_by(unit, item), Some(Place::Bag(_))) && lent != Some(id_of(item)) {
        lend(cpu, unit, item);
    }
}

/// An item's abilities off its unit, the item still the unit's.
fn take_abilities(cpu: &mut dyn Cpu, unit: u32, item: u32) {
    for i in 0..rd(item + I_SLOTS).min(4) {
        let at = item + I_SLOT + i * 12;
        if let Some(a) = referred(cpu, at) {
            fast(cpu, TAKE, unit, &[a]);
            wr(at, NONE);
            wr(at + 4, NONE);
        }
    }
}

/// An item out of its place, the unit's no more, in none till it's put.
fn lift(cpu: &mut dyn Cpu, unit: u32, item: u32, from: Place) {
    if let Place::Slot(_) = from {
        fast(cpu, REMOVE, inventory(unit), &[item]);
        return;
    }
    forget_item(unit, item);
    // As the game does with one of an inventory: the cooldown is the item's
    // where it goes.
    let (left, whole) = cooldown(cpu, unit, item);
    fast(cpu, REMOVE_ABILITIES, item, &[]);
    let flags = rd(item + FLAGS);
    if left > 0.0 && whole > 0.0 && flags & USABLE != 0 && flags & PERISHES != 0 {
        with_word(left.to_bits(), |l| with_word(whole.to_bits(), |w| fast(cpu, KEEP_COOLDOWN, item, &[l, w])));
    }
}

fn forget_item(unit: u32, item: u32) {
    let mut k = KEPT.lock().unwrap();
    k.items.remove(&id_of(item));
    if k.lent.get(&id_of(unit)) == Some(&id_of(item)) {
        k.lent.remove(&id_of(unit));
    }
}

/// An item that's in no place put in a free one it fits.
fn put(cpu: &mut dyn Cpu, unit: u32, item: u32, to: Place) {
    let i = inventory(unit);
    if let Place::Slot(s) = to {
        fast(cpu, PUT, i, &[item, s, 0]);
        return;
    }
    KEPT.lock().unwrap().items.insert(id_of(item), (id_of(unit), to));
    match to {
        Place::Worn(s) => {
            fast(cpu, ADD_ABILITIES, item, &[unit, 0, WORN + s, 1, rd(i + I_GIVEN)]);
            cool_on(cpu, unit, item);
        }
        _ => {
            // What `ADD_ABILITIES` does but the abilities.
            let n = id_of(unit);
            wr(item + HOLDER, n.0);
            wr(item + HOLDER + 4, n.1);
            if rd(item + FLAGS) & HID == 0 {
                method(cpu, item, M_HIDE, &[]);
            }
            if rd(item + FLAGS) & COUNTED == 0 {
                let player = fast(cpu, 0x6F28_34E0, unit, &[]);
                if player != 0 {
                    wr(player + 0x254, rd(player + 0x254) + 1);
                }
                wr(item + FLAGS, rd(item + FLAGS) | COUNTED);
            }
        }
    }
}

/// Which of ours an event is.
#[derive(Clone, Copy)]
enum Tell {
    Pick,
    Equip,
    Unequip,
}

fn tell(cpu: &mut dyn Cpu, unit: Id, item: Id, what: Tell) {
    // (A trigger of the one before may have removed either.)
    let (Some(u), Some(i)) = (agent(cpu, unit), agent(cpu, item)) else { return };
    let f = match what {
        Tell::Pick => TELL_PICK,
        Tell::Equip => TELLS.lock().unwrap()[0],
        Tell::Unequip => TELLS.lock().unwrap()[1],
    };
    if f != 0 {
        fast(cpu, f, u, &[i]);
    }
}

fn shown(cpu: &mut dyn Cpu, unit: u32) {
    fast(cpu, SHOW_ITEMS, unit, &[]);
    fast(cpu, SHOW_COMMANDS, unit, &[]);
}

/// Items put in new places, each from its own (none: from the ground), all
/// at once, then what happened told.
fn moved(cpu: &mut dyn Cpu, unit: u32, moves: &[(u32, Option<Place>, Place)]) {
    let u = id_of(unit);
    let ids: Vec<Id> = moves.iter().map(|m| id_of(m.0)).collect();
    whole(cpu, |cpu| quietly(|| {
        for (item, from, _) in moves {
            if let Some(p) = from {
                lift(cpu, unit, *item, *p);
            }
        }
        for (item, _, to) in moves {
            put(cpu, unit, *item, *to);
        }
    }));
    shown(cpu, unit);
    for (m, i) in moves.iter().zip(&ids) {
        if m.1.is_none() {
            tell(cpu, u, *i, Tell::Pick);
        }
    }
    let worn = |p: Option<Place>| matches!(p, Some(Place::Worn(_)));
    for (m, i) in moves.iter().zip(&ids) {
        if worn(m.1) && !worn(Some(m.2)) {
            tell(cpu, u, *i, Tell::Unequip);
        }
    }
    for (m, i) in moves.iter().zip(&ids) {
        if !worn(m.1) && worn(Some(m.2)) {
            tell(cpu, u, *i, Tell::Equip);
        }
    }
}

// What the player's panel and the natives do.

/// What a unit does with an item: in the game's synchronized step.
#[derive(Clone, Copy, Debug)]
pub enum Move {
    /// Worn, from any place of the unit's or from the ground.
    Equip(u32),
    /// The slot's item to the bag, or a free slot of the inventory, or the
    /// ground.
    Unequip(u32),
    /// To a place of the bag (item, place), of the inventory: the one there
    /// changes places with it.
    ToBag(u32, u32),
    ToSlot(u32, u32),
    /// Dropped at a point by the game's order (the unit goes there).
    Drop(u32, f32, f32),
    /// Given to a hero, pawned at a shop (item, whom), by the game's order.
    Give(u32, u32),
    /// Used by the game's order: with no target, at a unit, an item or a
    /// destructable, at a point. False: it can't be so. A bagged one's spell
    /// is made by then in every game, whatever this gives: the interface may
    /// go on with the item's own order.
    Use(u32),
    UseTarget(u32, u32),
    UsePoint(u32, f32, f32),
}

/// An item there is, of this unit or nobody's: where it is.
fn mine(cpu: &mut dyn Cpu, unit: u32, item: u32) -> Option<Option<Place>> {
    if item == 0 || method(cpu, item, M_GONE, &[]) != 0 {
        return None;
    }
    match referred(cpu, item + HOLDER) {
        None => Some(None),
        Some(u) if u == unit => place(cpu, unit, item).map(Some),
        _ => None,
    }
}

/// `act`: whether it was done. Called in the synchronized step.
pub fn act(cpu: &mut dyn Cpu, unit: u32, what: Move) -> bool {
    if !on() || unit == 0 || rd(unit + UNIT_FLAGS) & (DEAD | ILLUSION) != 0 || inventory(unit) == 0 {
        return false;
    }
    match what {
        Move::Equip(item) => equip(cpu, unit, item),
        Move::Unequip(slot) => {
            let item = worn(cpu, unit, slot);
            item != 0 && {
                unequip(cpu, unit, item, Place::Worn(slot));
                true
            }
        }
        Move::ToBag(item, slot) => change(cpu, unit, item, Place::Bag(slot)),
        Move::ToSlot(item, slot) => change(cpu, unit, item, Place::Slot(slot)),
        Move::Drop(item, x, y) => ordered(cpu, unit, item, DROP_POINT, Target::Point(x, y)),
        Move::Give(item, to) => ordered(cpu, unit, item, DROP_TARGET, Target::Widget(to)),
        Move::Use(item) => ordered(cpu, unit, item, USE_ITEM, Target::None),
        Move::UseTarget(item, to) => ordered(cpu, unit, item, USE_TARGET, Target::Widget(to)),
        Move::UsePoint(item, x, y) => ordered(cpu, unit, item, USE_POINT, Target::Point(x, y)),
    }
}

enum Target {
    None,
    Widget(u32),
    Point(f32, f32),
}

fn handle(cpu: &mut dyn Cpu, agent: u32) -> u32 {
    if agent == 0 {
        return 0;
    }
    let state = fast(cpu, SCRIPT_STATE, rd(GAME), &[]);
    fast(cpu, HANDLE_OF, state, &[agent, 0])
}

/// One of the game's natives of a unit and its item.
fn ordered(cpu: &mut dyn Cpu, unit: u32, item: u32, native: u32, at: Target) -> bool {
    if !matches!(mine(cpu, unit, item), Some(Some(_))) {
        return false;
    }
    if native != DROP_POINT && native != DROP_TARGET {
        ready(cpu, unit, item);
    }
    let (u, i) = (handle(cpu, unit), handle(cpu, item));
    match at {
        Target::None => cpu.call(native, &[u, i]) != 0,
        Target::Widget(w) => {
            let w = handle(cpu, w);
            cpu.call(native, &[u, i, w]) != 0
        }
        Target::Point(x, y) => with_word(x.to_bits(), |x| with_word(y.to_bits(), |y| cpu.call(native, &[u, i, x, y]) != 0)),
    }
}

fn equip(cpu: &mut dyn Cpu, unit: u32, item: u32) -> bool {
    if !can_wear(cpu, unit) || rd(unit + UNIT_FLAGS) & DEAD != 0 {
        return false;
    }
    let Some(from) = mine(cpu, unit, item) else { return false };
    if matches!(from, Some(Place::Worn(_))) {
        return true;
    }
    let slots = slots_of(kind(cpu, item));
    let Some(&first) = slots.first() else { return false };
    let to = slots.iter().copied().find(|s| worn(cpu, unit, *s) == 0).unwrap_or(first);
    let old = worn(cpu, unit, to);
    let mut moves = vec![(item, from, Place::Worn(to))];
    if old != 0 {
        let room = match from {
            Some(p @ Place::Bag(_)) => Some(p),
            _ => free_bag(cpu, unit, old).or_else(|| free_slot(cpu, unit)).or(from),
        };
        let Some(room) = room else { return false };
        moves.push((old, Some(Place::Worn(to)), room));
    }
    moved(cpu, unit, &moves);
    true
}

/// A worn item to the bag, else the inventory, else the ground.
fn unequip(cpu: &mut dyn Cpu, unit: u32, item: u32, from: Place) {
    match free_bag(cpu, unit, item).or_else(|| free_slot(cpu, unit)) {
        Some(to) => moved(cpu, unit, &[(item, Some(from), to)]),
        None => {
            fast(cpu, TO_FEET, unit, &[item]);
        }
    }
}

/// An item to a place of the bag or the inventory, the one there to its, or
/// where there's room.
fn change(cpu: &mut dyn Cpu, unit: u32, item: u32, to: Place) -> bool {
    let Some(from) = mine(cpu, unit, item) else { return false };
    if from == Some(to) {
        return true;
    }
    if !fits(cpu, unit, item, to) {
        return false;
    }
    let other = at(cpu, unit, to);
    let mut moves = vec![(item, from, to)];
    if other != 0 {
        let room = match from {
            Some(p) if fits(cpu, unit, other, p) => Some(p),
            Some(_) => free_bag(cpu, unit, other).or_else(|| free_slot(cpu, unit)),
            None => None,
        };
        let Some(room) = room else { return false };
        moves.push((other, Some(to), room));
    }
    moved(cpu, unit, &moves);
    true
}

/// What a unit's abilities no longer hold finds a place, or falls: after one
/// of them went, or changed.
fn settle(cpu: &mut dyn Cpu, unit: u32) {
    let u = id_of(unit);
    if CHANGING.load(Ordering::Relaxed) != 0 {
        UNSETTLED.lock().unwrap().insert(u);
        return;
    }
    companion(cpu, unit);
    let mut all: Vec<(Id, Place)> = KEPT.lock().unwrap().items.iter().filter(|(_, v)| v.0 == u).map(|(i, v)| (*i, v.1)).collect();
    // (What's worn first to where there's room.)
    all.sort_by_key(|(_, p)| match p { Place::Bag(s) => 100 + s, Place::Worn(s) | Place::Slot(s) => *s });
    if all.is_empty() {
        return;
    }
    let (size, wears) = (bag_size(cpu, unit), can_wear(cpu, unit));
    for (id, p) in all {
        let holds = match p {
            Place::Bag(s) => s < size,
            _ => wears,
        };
        let Some(item) = agent(cpu, id).filter(|i| !holds && kept(*i) == Some((u, p))) else { continue };
        match free_bag(cpu, unit, item).or_else(|| free_slot(cpu, unit)) {
            Some(to) => moved(cpu, unit, &[(item, Some(p), to)]),
            None => {
                fall(cpu, unit, item);
            }
        }
    }
}

/// An item to the ground at the unit's feet.
fn fall(cpu: &mut dyn Cpu, unit: u32, item: u32) {
    if inventory(unit) != 0 {
        fast(cpu, TO_FEET, unit, &[item]);
    } else if let Some(p) = kept_by(unit, item) {
        // (No inventory to take it out of: its place asked of the unit.)
        let (id, u) = (id_of(item), id_of(unit));
        lift(cpu, unit, item, p);
        let out = heap::alloc(16);
        let at = method(cpu, unit, M_PLACE, &[]);
        fast(cpu, POINT_OF, at, &[out]);
        fast(cpu, TO_GROUND, item, &[out, out + 4, NONE]);
        heap::free(out);
        if matches!(p, Place::Worn(_)) {
            tell(cpu, u, id, Tell::Unequip);
        }
    }
}

/// A unit with a bag and no inventory is given one with no slots; it goes
/// when the unit has another, or no bag.
fn companion(cpu: &mut dyn Cpu, unit: u32) {
    let bag = ours(cpu, unit, Ability::Bag).is_some();
    let own = abilities(cpu, unit).into_iter().find(|a| rd(a + FLAGS) & 8 == 0 && rd(a + TYPE) == data::COMPANION);
    let i = inventory(unit);
    match own {
        None if bag && i == 0 => {
            fast(cpu, MAKING, unit, &[]);
            hook::call_fast(cpu, MAKE, unit, data::COMPANION, &[0, 0, 0]);
            fast(cpu, MADE, unit, &[]);
        }
        Some(a) if a != i || !bag => {
            CHANGING.fetch_add(1, Ordering::Relaxed);
            fast(cpu, TAKE, unit, &[a]);
            CHANGING.fetch_sub(1, Ordering::Relaxed);
            if a != i {
                wr(unit + INVENTORY, i);
            }
        }
        _ => {}
    }
}

// The hooks.

type Around = fn(&mut Call, u32) -> u32;

fn unit_of(inventory: u32) -> u32 {
    rd(inventory + I_UNIT)
}

/// A function of the game's as it was, with its arguments.
fn as_was(c: &mut Call, original: u32, n: u32) -> u32 {
    let args: Vec<u32> = (0..n).map(|i| c.arg(i)).collect();
    let (ecx, edx) = (c.ecx, c.edx);
    hook::call_fast(c.cpu, original, ecx, edx, &args)
}

fn as_a_whole(c: &mut Call, original: u32, n: u32) -> u32 {
    let args: Vec<u32> = (0..n).map(|i| c.arg(i)).collect();
    let (ecx, edx) = (c.ecx, c.edx);
    whole(c.cpu, |cpu| hook::call_fast(cpu, original, ecx, edx, &args))
}

fn on_has(c: &mut Call, original: u32) -> u32 {
    let (unit, item) = (unit_of(c.ecx), c.arg(0));
    if item != 0 && unit != 0 && kept_by(unit, item).is_some() { 1 } else { as_was(c, original, 1) }
}

fn on_remove(c: &mut Call, original: u32) -> u32 {
    let (unit, item) = (unit_of(c.ecx), c.arg(0));
    let Some(p) = (if item == 0 || unit == 0 { None } else { kept_by(unit, item) }) else { return as_a_whole(c, original, 1) };
    let (u, i) = (id_of(unit), id_of(item));
    // Its going is told by the game's own (`REMOVE_ABILITIES`), after.
    if matches!(p, Place::Worn(_)) && MOVING.load(Ordering::Relaxed) == 0 {
        tell(c.cpu, u, i, Tell::Unequip);
        if kept_by(unit, item) != Some(p) {
            return 0;
        }
    }
    whole(c.cpu, |cpu| lift(cpu, unit, item, p));
    shown(c.cpu, unit);
    1
}

/// Whatever way an item leaves its unit.
fn on_remove_abilities(c: &mut Call, original: u32) -> u32 {
    let item = c.ecx;
    if let Some((unit, _)) = kept(item) {
        let mut k = KEPT.lock().unwrap();
        k.items.remove(&id_of(item));
        k.lent.retain(|u, i| *u != unit || *i != id_of(item));
    }
    as_a_whole(c, original, 0)
}

fn on_full(c: &mut Call, original: u32) -> u32 {
    let unit = unit_of(c.ecx);
    (as_was(c, original, 0) != 0 && (unit == 0 || free_bag(c.cpu, unit, 0).is_none())) as u32
}

fn on_put_free(c: &mut Call, original: u32) -> u32 {
    let (unit, item) = (unit_of(c.ecx), c.arg(0));
    let r = as_was(c, original, 2);
    if r != 0 || unit == 0 || item == 0 {
        return r;
    }
    let Some(to) = free_bag(c.cpu, unit, item) else { return r };
    let (u, i) = (id_of(unit), id_of(item));
    put(c.cpu, unit, item, to);
    shown(c.cpu, unit);
    tell(c.cpu, u, i, Tell::Pick);
    1
}

fn on_tell(c: &mut Call, original: u32) -> u32 {
    if MOVING.load(Ordering::Relaxed) == 0 { as_was(c, original, 1) } else { 0 }
}

fn on_take(c: &mut Call, original: u32) -> u32 {
    let (unit, ability) = (c.ecx, c.arg(0));
    let looks = ability != 0 && (of_type(rd(ability + TYPE)).is_some() || inventory(unit) == ability && rd(ability + TYPE) != data::COMPANION);
    let args = [ability];
    let edx = c.edx;
    whole(c.cpu, |cpu| {
        let r = hook::call_fast(cpu, original, unit, edx, &args);
        if looks {
            settle(cpu, unit);
        }
        r
    })
}

fn on_make(c: &mut Call, original: u32) -> u32 {
    let (unit, id) = (c.ecx, c.edx);
    let was = inventory(unit);
    let r = as_was(c, original, 3);
    if r != 0 && id != data::COMPANION && (of_type(id) == Some(Ability::Bag) || inventory(unit) != was) {
        settle(c.cpu, unit);
    }
    r
}

fn on_level(c: &mut Call, original: u32) -> u32 {
    let args: Vec<u32> = c.args().iter().take(3).copied().collect();
    let u = first(c, UNIT_OF).filter(|_| of_type(args[1]).is_some());
    whole(c.cpu, |cpu| {
        let r = cpu.call(original, &args);
        if let Some(u) = u {
            settle(cpu, u);
        }
        r
    })
}

fn on_save_player(c: &mut Call, original: u32) -> u32 {
    let (player, stream) = (c.ecx, c.arg(0));
    let r = as_was(c, original, 1);
    method(c.cpu, player, M_SAVE_EVENT, &[stream, PLAYER_UNEQUIP, 0x400]);
    r
}

fn on_load_player(c: &mut Call, original: u32) -> u32 {
    let (player, stream) = (c.ecx, c.arg(0));
    let r = as_was(c, original, 1);
    method(c.cpu, player, M_LOAD_EVENT, &[stream, PLAYER_UNEQUIP, 0x400]);
    r
}

/// Whether what a native's second argument finds is the inventory of ours
/// that a bag alone has: the script never sees it.
fn hidden_one(c: &mut Call) -> Option<u32> {
    let id = c.arg(1);
    let u = first(c, UNIT_OF).filter(|_| id != data::COMPANION)?;
    let a = hook::call_fast(c.cpu, ABILITY, u, 0, &[id, 0, 1, 1, 1]);
    (a != 0 && rd(a + TYPE) == data::COMPANION).then_some(u)
}

fn on_add_ability(c: &mut Call, original: u32) -> u32 {
    let args = [c.arg(0), c.arg(1)];
    let Some(u) = hidden_one(c) else { return c.cpu.call(original, &args) };
    // (Out of the way of the real one; there again if none comes.)
    let i = inventory(u);
    whole(c.cpu, |cpu| {
        fast(cpu, TAKE, u, &[i]);
        let r = cpu.call(original, &args);
        settle(cpu, u);
        r
    })
}

fn on_remove_ability(c: &mut Call, original: u32) -> u32 {
    let args = [c.arg(0), c.arg(1)];
    if hidden_one(c).is_some() { 0 } else { c.cpu.call(original, &args) }
}

/// A hero keeps its bag and slots with its inventory when its new type has
/// none; another unit has what its type has.
fn on_change_type(c: &mut Call, original: u32) -> u32 {
    let unit = c.ecx;
    let hero = |unit: u32| (rd(unit + 0x30) >> 24).wrapping_sub(0x41) < 26;
    let had: Vec<(Ability, u32, u32)> = if hero(unit) {
        let all = abilities(c.cpu, unit);
        all.into_iter().filter(|a| rd(a + FLAGS) & 8 == 0).filter_map(|a| of_type(rd(a + TYPE)).map(|k| (k, rd(a + TYPE), rd(a + LEVEL)))).collect()
    } else {
        Vec::new()
    };
    let args: Vec<u32> = (0..10).map(|i| c.arg(i)).collect();
    let edx = c.edx;
    whole(c.cpu, |cpu| {
        let r = hook::call_fast(cpu, original, unit, edx, &args);
        for (kind, id, level) in had {
            if hero(unit) && ours(cpu, unit, kind).is_none() {
                fast(cpu, MAKING, unit, &[]);
                let a = hook::call_fast(cpu, MAKE, unit, id, &[0, 0, 0]);
                fast(cpu, MADE, unit, &[]);
                if a != 0 {
                    wr(a + LEVEL, level);
                }
            }
        }
        settle(cpu, unit);
        r
    })
}

/// An item becomes another type where it is: a bagged one gives as little as
/// before, a worn one what its new type does; one of no such slot is taken
/// off.
fn on_change_item(c: &mut Call, original: u32) -> u32 {
    let (item, edx, to) = (c.ecx, c.edx, c.arg(0));
    let held = kept(item).and_then(|(u, p)| agent(c.cpu, u).map(|u| (u, p)));
    let Some((unit, p)) = held.filter(|_| rd(item + I_TYPE) != to) else { return as_was(c, original, 1) };
    let i = id_of(item);
    whole(c.cpu, |cpu| {
        if let Place::Worn(_) = p {
            return hook::call_fast(cpu, original, item, edx, &[to]);
        }
        // Nobody's for that while: the game makes the abilities of an item
        // some unit holds.
        take_abilities(cpu, unit, item);
        {
            let mut k = KEPT.lock().unwrap();
            if k.lent.get(&id_of(unit)) == Some(&i) {
                k.lent.remove(&id_of(unit));
            }
        }
        let holder = (rd(item + HOLDER), rd(item + HOLDER + 4));
        wr(item + HOLDER, NONE);
        wr(item + HOLDER + 4, NONE);
        let r = hook::call_fast(cpu, original, item, edx, &[to]);
        wr(item + HOLDER, holder.0);
        wr(item + HOLDER + 4, holder.1);
        r
    });
    if let Place::Worn(s) = p
        && kept_by(unit, item) == Some(p)
        && !slots_of(kind(c.cpu, item)).contains(&s)
    {
        unequip(c.cpu, unit, item, p);
    }
    shown(c.cpu, unit);
    0
}

/// The items of a unit's that are ours.
fn all_of(cpu: &mut dyn Cpu, unit: u32) -> Vec<u32> {
    let u = id_of(unit);
    let mut all: Vec<(u32, Id)> = KEPT.lock().unwrap().items.iter().filter(|(_, v)| v.0 == u).map(|(i, v)| (match v.1 { Place::Bag(s) => s, Place::Worn(s) | Place::Slot(s) => 100 + s }, *i)).collect();
    all.sort();
    all.into_iter().filter_map(|(_, i)| agent(cpu, i)).collect()
}

/// A unit's death: what falls of an inventory falls of ours.
fn on_died(c: &mut Call, original: u32) -> u32 {
    let (i, edx) = (c.ecx, c.edx);
    whole(c.cpu, |cpu| {
        let unit = unit_of(i);
        if unit != 0 && rd(unit + UNIT_FLAGS) & ILLUSION == 0 && hook::call_fast(cpu, HAS_WORKING, unit, REINCARNATES, &[]) == 0 {
            let drops = with_word(0, |at| {
                fast(cpu, DATA_B, i, &[at, rd(i + LEVEL)]);
                real(at) != 0.0
            });
            for item in all_of(cpu, unit) {
                if drops || rd(item + FLAGS) & DROPS != 0 {
                    if rd(i + FLAGS) & GOING != 0 { fast(cpu, DESTROY, item, &[]) } else { fast(cpu, TO_FEET, unit, &[item]) };
                }
            }
        }
        hook::call_fast(cpu, original, i, edx, &[])
    })
}

/// All of a unit's abilities taken off: it goes, its items with it, as those
/// of an inventory do.
fn on_strip(c: &mut Call, original: u32) -> u32 {
    let unit = c.ecx;
    CHANGING.fetch_add(1, Ordering::Relaxed);
    let u = id_of(unit);
    // (What's looked at later isn't: the unit is no more.)
    for item in all_of(c.cpu, unit) {
        let i = id_of(item);
        if matches!(kept_by(unit, item), Some(Place::Worn(_))) {
            tell(c.cpu, u, i, Tell::Unequip);
        }
        if kept_by(unit, item).is_some() {
            // (No more of ours, so not put on the ground first.)
            forget_item(unit, item);
            fast(c.cpu, DESTROY, item, &[]);
        }
    }
    let r = as_was(c, original, 0);
    UNSETTLED.lock().unwrap().remove(&u);
    CHANGING.fetch_sub(1, Ordering::Relaxed);
    r
}

/// A cooldown is of all the unit's items of the group.
fn on_cool(c: &mut Call, original: u32) -> u32 {
    let (unit, item, left, whole) = (unit_of(c.ecx), c.arg(0), c.arg(1), c.arg(2));
    let r = as_was(c, original, 3);
    if unit != 0 && item != 0 {
        let group = fast(c.cpu, GROUP, rd(item + I_TYPE), &[]);
        for i in all_of(c.cpu, unit) {
            if fast(c.cpu, GROUP, rd(i + I_TYPE), &[]) == group {
                fast(c.cpu, ITEM_COOL, i, &[left, whole]);
            }
        }
    }
    r
}

fn on_slot_of(c: &mut Call, original: u32) -> u32 {
    match kept(c.ecx) {
        Some((_, Place::Worn(s))) => WORN + s,
        Some(_) => LENT,
        None => as_was(c, original, 0),
    }
}

/// The script's `UnitUseItem` and the like of a bagged item: its spell is made
/// first (not when its order is asked for: the interface asks it too, of one
/// player's game alone).
fn on_use(c: &mut Call, original: u32) -> u32 {
    if let (Some(u), Some(i)) = (first(c, UNIT_OF), item_arg(c, 1)) {
        ready(c.cpu, u, i);
    }
    let args: Vec<u32> = c.args().iter().take(4).copied().collect();
    c.cpu.call(original, &args)
}

/// The order to put an item in a slot of the inventory (0xD0022 and the
/// slot), one of ours.
fn on_to_slot(c: &mut Call, original: u32) -> u32 {
    let (unit, event) = (unit_of(c.ecx), c.arg(0));
    let order = if event == 0 { 0 } else { rd(event + 0xC) };
    if unit != 0 && order != 0 {
        let item = fast(c.cpu, ORDER_ITEM, order, &[]);
        if item != 0 && kept_by(unit, item).is_some() {
            change(c.cpu, unit, item, Place::Slot(rd(order + 0x24).wrapping_sub(0xD_0022)));
            return 0;
        }
    }
    // (Out of one slot, then in another: a bag it gives isn't gone.)
    as_a_whole(c, original, 1)
}

const AROUND: &[(u32, u16, Around)] = &[
    (HAS, 4, on_has),
    (REMOVE, 4, on_remove),
    (REMOVE_ABILITIES, 0, on_remove_abilities),
    (FULL, 0, on_full),
    (PUT_FREE, 8, on_put_free),
    (TELL_DROP, 4, on_tell),
    (TELL_PICK, 4, on_tell),
    (TAKE, 4, on_take),
    (MAKE, 12, on_make),
    (LEVELS[0], 0, on_level),
    (LEVELS[1], 0, on_level),
    (LEVELS[2], 0, on_level),
    (ADD_ABILITY, 0, on_add_ability),
    (REMOVE_ABILITY, 0, on_remove_ability),
    (ABILITY_LEVEL, 0, on_remove_ability),
    (CHANGE_TYPE, 40, on_change_type),
    (CHANGE_ITEM, 4, on_change_item),
    (DIED, 0, on_died),
    (STRIP, 0, on_strip),
    (COOL, 12, on_cool),
    (SLOT_OF, 0, on_slot_of),
    (USE_ITEM, 0, on_use),
    (USE_POINT, 0, on_use),
    (USE_TARGET, 0, on_use),
    (TO_SLOT_DONE, 4, on_to_slot),
    (MORPHS, 0, on_morphs),
    (SAVE_PLAYER, 4, on_save_player),
    (LOAD_PLAYER, 4, on_load_player),
];

pub fn install(cpu: &mut dyn Cpu) {
    // (Before its hook: the copies are of the game's own code.)
    match (tells(super::reforged_damage::EQUIP), tells(super::reforged_damage::UNEQUIP)) {
        (Some(equip), Some(unequip)) => *TELLS.lock().unwrap() = [equip, unequip],
        _ => log::error!("equipment: its events: the game's code isn't as known"),
    }
    for &(at, pop, f) in AROUND {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, false) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                HOOKS.lock().unwrap().push(sw);
            }
            Err(e) => log::error!("equipment: the hook at {at:#x}: {e}"),
        }
    }
}

/// The game's functions that tell of an item picked up (the unit's, its
/// player's in it), telling of `events` (the unit's, the player's).
fn tells(events: (u32, u32)) -> Option<u32> {
    let copy = |f: u32, was: u32, event: u32, calls: Option<(u32, u32)>| -> Option<u32> {
        let at = hook::moved_whole_calling(f, None)?;
        let code = unsafe { mem::slice(at, 0x200) }.to_vec();
        let mut left = if calls.is_some() { 3 } else { 2 };
        for i in 0..code.len() - 5 {
            let word = u32::from_le_bytes(code[i + 1..i + 5].try_into().unwrap());
            let next = at + i as u32 + 5;
            if code[i] == 0x68 && word == was {
                wr(next - 4, 0x8_0200 + event);
                left -= 1;
            } else if let Some((of, by)) = calls
                && code[i] == 0xE8
                && next.wrapping_add(word) == of
            {
                wr(next - 4, by.wrapping_sub(next));
                left -= 1;
            }
            if left == 0 {
                return Some(at);
            }
        }
        None
    };
    let player = copy(PLAYER_TELL_PICK, PLAYER_PICK_EVENT, events.1, None)?;
    copy(TELL_PICK, PICK_EVENT, events.0, Some((PLAYER_TELL_PICK, player)))
}

/// A map's file opened: whether it has anything of ours.
pub fn map_opened(path: &Path) {
    forget();
    let d = data::of(path);
    let on = d.is_some();
    *DATA.lock().unwrap() = d;
    if on != ON.swap(on, Ordering::Relaxed) {
        HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
    }
}

/// Another game: nothing kept.
pub fn forget() {
    let mut k = KEPT.lock().unwrap();
    k.items.clear();
    k.lent.clear();
    MOVING.store(0, Ordering::Relaxed);
    CHANGING.store(0, Ordering::Relaxed);
    UNSETTLED.lock().unwrap().clear();
}

pub fn save(w: &mut Vec<u8>) {
    let k = KEPT.lock().unwrap();
    let ids = |w: &mut Vec<u8>, a: &Id, b: &Id| [a.0, a.1, b.0, b.1].into_iter().for_each(|v| saved::u32(w, v));
    saved::u32(w, k.items.len() as u32);
    for (item, (unit, place)) in &k.items {
        ids(w, item, unit);
        saved::u32(w, match place { Place::Bag(s) => *s, Place::Worn(s) | Place::Slot(s) => WORN + s });
    }
    saved::u32(w, k.lent.len() as u32);
    for (unit, item) in &k.lent {
        ids(w, unit, item);
    }
}

pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let mut all = Kept::default();
    for _ in 0..r.u32()? {
        let (item, unit, place) = ((r.u32()?, r.u32()?), (r.u32()?, r.u32()?), r.u32()?);
        if agent(cpu, item).is_some() && agent(cpu, unit).is_some() {
            all.items.insert(item, (unit, if place >= WORN { Place::Worn(place - WORN) } else { Place::Bag(place) }));
        }
    }
    for _ in 0..r.u32()? {
        let (unit, item) = ((r.u32()?, r.u32()?), (r.u32()?, r.u32()?));
        if all.items.contains_key(&item) {
            all.lent.insert(unit, item);
        }
    }
    *KEPT.lock().unwrap() = all;
    Ok(())
}

// The natives.

fn item_arg(c: &mut Call, n: u32) -> Option<u32> {
    let h = c.arg(n);
    let o = Some(fast(c.cpu, ITEM_OF, h, &[])).filter(|o| *o != 0)?;
    agent(c.cpu, id_of(o))
}

fn n_item_kind(c: &mut Call) -> u64 {
    item_arg(c, 0).map_or(0, |i| traits(i).0) as u64
}

fn n_item_tag(c: &mut Call) -> u64 {
    item_arg(c, 0).map_or(0, |i| traits(i).1) as u64
}

fn n_is_worn(c: &mut Call) -> u64 {
    item_arg(c, 0).is_some_and(|i| matches!(kept(i), Some((_, Place::Worn(_))))) as u64
}

fn n_is_bagged(c: &mut Call) -> u64 {
    item_arg(c, 0).is_some_and(|i| matches!(kept(i), Some((_, Place::Bag(_))))) as u64
}

fn n_can_equip(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let k = c.arg(1);
    ((1..=ANY_TYPE).contains(&k) && can_wear(c.cpu, u)) as u64
}

fn n_equip(c: &mut Call) -> u64 {
    match (first(c, UNIT_OF), item_arg(c, 1)) {
        (Some(u), Some(i)) => act(c.cpu, u, Move::Equip(i)) as u64,
        _ => 0,
    }
}

fn n_bag_size(c: &mut Call) -> u64 {
    first(c, UNIT_OF).map_or(0, |u| bag_size(c.cpu, u)) as u64
}

fn n_any_worn(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    (0..SLOTS).any(|s| worn(c.cpu, u, s) != 0) as u64
}

fn n_has_bagged(c: &mut Call) -> u64 {
    match (first(c, UNIT_OF), item_arg(c, 1)) {
        (Some(u), Some(i)) => matches!(kept_by(u, i), Some(Place::Bag(_))) as u64,
        _ => 0,
    }
}

fn n_has_worn(c: &mut Call) -> u64 {
    match (first(c, UNIT_OF), item_arg(c, 1)) {
        (Some(u), Some(i)) => matches!(kept_by(u, i), Some(Place::Worn(_))) as u64,
        _ => 0,
    }
}

/// Whether the unit wears an item of a type.
fn n_has_type(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let k = c.arg(1);
    (0..SLOTS).any(|s| {
        let i = worn(c.cpu, u, s);
        i != 0 && (k == ANY_TYPE || traits(i).0 as u32 == k)
    }) as u64
}

/// False with no slots at all: there's nothing to be empty.
fn n_slot_empty(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let s = c.arg(1);
    (s < SLOTS && can_wear(c.cpu, u) && worn(c.cpu, u, s) == 0) as u64
}

fn n_bagged_at(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let s = c.arg(1);
    let i = bagged(c.cpu, u, s);
    handle(c.cpu, i) as u64
}

fn n_worn_at(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let s = c.arg(1);
    let i = worn(c.cpu, u, s);
    handle(c.cpu, i) as u64
}

fn n_unequip(c: &mut Call) -> u64 {
    if let (Some(u), Some(i)) = (first(c, UNIT_OF), item_arg(c, 1))
        && let Some(p @ Place::Worn(_)) = kept_by(u, i)
    {
        unequip(c.cpu, u, i, p);
    }
    0
}

/// The item taken off, null for none.
fn n_unequip_slot(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let s = c.arg(1);
    let i = worn(c.cpu, u, s);
    if i == 0 {
        return 0;
    }
    let h = handle(c.cpu, i);
    unequip(c.cpu, u, i, Place::Worn(s));
    h as u64
}

/// The item of the event running, one of `events`.
fn event_item(c: &mut Call, events: (u32, u32)) -> u64 {
    let id = c.cpu.call(super::reforged_damage::event_id(), &[]);
    if id != events.0 && id != events.1 {
        return 0;
    }
    let data = c.cpu.call(EVENT_DATA, &[]);
    if data == 0 {
        return 0;
    }
    let i = fast(c.cpu, if id == events.0 { UNIT_EVENT_ITEM } else { PLAYER_EVENT_ITEM }, data, &[]);
    handle(c.cpu, i) as u64
}

fn n_equipped(c: &mut Call) -> u64 {
    event_item(c, super::reforged_damage::EQUIP)
}

fn n_unequipped(c: &mut Call) -> u64 {
    event_item(c, super::reforged_damage::UNEQUIP)
}

/// The types and tags asked for while an item is chosen: the game counts
/// only those its `MORPHS` says yes to.
static ASKED: Mutex<Option<(u32, u32, bool, bool)>> = Mutex::new(None);

fn on_morphs(c: &mut Call, original: u32) -> u32 {
    let id = c.ecx;
    let asked = *ASKED.lock().unwrap();
    let was = as_was(c, original, 0);
    let Some((kind, tag, all, equipment)) = asked else { return was };
    let (k, t) = traits_of(id);
    ((was != 0 || all) && (!equipment || k != 0) && (kind == ANY_TYPE || kind == k as u32) && (tag == ANY_TAG || tag == t as u32)) as u32
}

fn choose(c: &mut Call, morphs: bool, unpicked: bool) -> u64 {
    let [class, level, kind, tag, ..] = c.args();
    // `ITEM_TYPE_EQUIPMENT`: any class (the game has no such one), the item
    // of some equipment type.
    let equipment = class == CLASS_EQUIPMENT;
    let class = if equipment { CLASS_ANY } else { class };
    if on() {
        *ASKED.lock().unwrap() = Some((kind, tag, morphs, equipment));
        let r = hook::call_fast(c.cpu, CHOOSE, class, level, &[0, 0, unpicked as u32]);
        *ASKED.lock().unwrap() = None;
        return r as u64;
    }
    // (A map with neither field: every item's type is none, its tag none.)
    if equipment || (kind != ANY_TYPE && kind != 0) || (tag != ANY_TAG && tag != 0) {
        return 0;
    }
    hook::call_fast(c.cpu, CHOOSE, class, level, &[0, morphs as u32, unpicked as u32]) as u64
}

fn n_choose(c: &mut Call) -> u64 {
    choose(c, true, false)
}

fn n_choose_with(c: &mut Call) -> u64 {
    let (morphs, unpicked) = (c.arg(4) != 0, c.arg(5) != 0);
    choose(c, morphs, unpicked)
}

macro_rules! natives {
    ($(($($name:literal),+; $signature:literal, $handler:expr))+) => {
        &[$($(Native { name: $name, signature: $signature, handler: $handler },)+)+]
    };
}

pub const NATIVES: &[Native] = natives![
    ("BlzGetEquippedItem", "GetEquippedItem"; "()Hitem;", n_equipped)
    ("BlzGetUnequippedItem", "GetUnequippedItem"; "()Hitem;", n_unequipped)
    ("BlzGetItemEquipmentType", "GetItemEquipmentType"; "(Hitem;)HequipmentType;", n_item_kind)
    ("BlzGetItemTag", "GetItemTag"; "(Hitem;)HitemTag;", n_item_tag)
    ("BlzIsItemEquipped", "IsItemEquipped"; "(Hitem;)B", n_is_worn)
    ("BlzIsItemInBag", "IsItemInBag"; "(Hitem;)B", n_is_bagged)
    ("BlzUnitCanEquipItemOfEquipmentType", "UnitCanEquipItemOfEquipmentType"; "(Hunit;HequipmentType;)B", n_can_equip)
    ("BlzUnitEquipItem", "UnitEquipItem"; "(Hunit;Hitem;)B", n_equip)
    ("BlzUnitExtendedInventorySize", "UnitExtendedInventorySize"; "(Hunit;)I", n_bag_size)
    ("BlzUnitHasAnyItemEquipped", "UnitHasAnyItemEquiped"; "(Hunit;)B", n_any_worn)
    ("BlzUnitHasItemBagged", "UnitHasItemBagged"; "(Hunit;Hitem;)B", n_has_bagged)
    ("BlzUnitHasItemEquipmentOfType", "UnitHasItemEquipmentOfType"; "(Hunit;HequipmentType;)B", n_has_type)
    ("BlzUnitHasItemEquipped", "UnitHasItemEquipped"; "(Hunit;Hitem;)B", n_has_worn)
    ("BlzUnitHasLoadoutSlotEmpty", "UnitHasLoadoutSlotEmpty"; "(Hunit;Hloadoutslot;)B", n_slot_empty)
    ("BlzUnitItemInBagSlot", "UnitItemInBagSlot"; "(Hunit;I)Hitem;", n_bagged_at)
    ("BlzUnitItemInEquipmentSlot", "UnitItemInEquipmentSlot"; "(Hunit;Hloadoutslot;)Hitem;", n_worn_at)
    ("BlzUnitUnequipItem", "UnitUnequipItem"; "(Hunit;Hitem;)V", n_unequip)
    ("BlzUnitUnequipItemFromSlot", "UnitUnequipItemFromSlot"; "(Hunit;Hloadoutslot;)Hitem;", n_unequip_slot)
    ("ChooseRandomItemExWithFilter"; "(Hitemtype;IHequipmentType;HitemTag;)I", n_choose)
    ("ChooseRandomItemExWithFilterAndIncludes"; "(Hitemtype;IHequipmentType;HitemTag;BB)I", n_choose_with)
];
