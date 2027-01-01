//! UjAPI's items put one over another and moved between an inventory's slots
//! (docs/ujapi.md), with Reforged's natives of them: how many charges an item
//! may have, the events, whether it may be.
//!
//! 1.26a has no such thing, so only an item the script gave a most of charges
//! takes others of its type: one that comes to its inventory, or is moved on
//! it. The inventory's own functions are hooked by `reforged_equipment`, which
//! asks here.

use super::features::Native;
use super::reforged_abilities::{Id, agent, first, handle, id_of, rd, referred};
use super::reforged_damage::{self as damage, MOVE, PLAYER_TELL, STACK, UNIT_TELL};
use super::{buffs, reforged_equipment, type_fields};
use crate::cpu::{Call, Cpu};
use crate::hook;
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Game.dll's: an item by its handle; a unit's inventory, its slots'
/// references (thiscall: how many), an item's type, its carrier, charges.
const ITEM_OF: u32 = 0x6F3B_EB50;
const INVENTORY: u32 = 0x1F8;
const I_SLOTS: u32 = 0x70;
const SIZE: u32 = 0x6F0E_4050;
const TYPE: u32 = 0x30;
const CARRIER: u32 = 0x8C;
const CHARGES: u32 = 0x84;
const SLOT_OF: u32 = 0x6F2B_64D0;
/// `SetItemCharges`, `RemoveItem`, `GetManipulatedItem`, `UnitAddItem`,
/// `UnitAddItemById`, `UnitAddItemToSlotById`.
const N_SET_CHARGES: u32 = 0x6F3C_5070;
const N_REMOVE: u32 = 0x6F3C_4C30;
const N_MANIPULATED: u32 = 0x6F3C_2B00;
const N_ADD: u32 = 0x6F3C_73F0;
const N_ADD_ID: u32 = 0x6F3C_74F0;
const N_ADD_SLOT: u32 = 0x6F3C_75B0;
/// An inventory's (thiscall: the item): whether it may take one from the
/// ground, it takes one.
const MAY_TAKE: u32 = 0x6F0F_8EC0;
const PICK_UP: u32 = 0x6F0F_D1B0;
/// An interface's sound (fastcall: its name), that of an item taken; a
/// unit's player's number (a method), the game's own.
const SOUND: u32 = 0x6F32_F980;
const TAKEN_SOUND: u32 = 0x6F8B_5BB4;
const M_OWNER: u32 = 0x64;
const GAME: u32 = 0x6FAB_65F4;
const LOCAL_PLAYER: u32 = 0x28;
const EVENT_DATA: u32 = 0x6F3C_1D60;
/// The game's own events of one picked up: the unit's, the player's.
const PICKED: (u32, u32) = (86, 49);

const NONE: Id = (u32::MAX, u32::MAX);
const NO_SLOT: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum What {
    Move,
    Stack,
    /// One absorbed whole is picked up.
    Pick,
}
use What::*;

/// An event told, or kept for an action that waits.
#[derive(Clone, Copy, Debug)]
struct Event {
    what: What,
    data: Id,
    item: Id,
    target: Id,
    from: u32,
    to: u32,
    had: u32,
    target_had: u32,
    added: u32,
    stays: bool,
    no_stack: bool,
}

/// An item that comes: of what type, which. `None`: one made by a native,
/// that's put over none, for the script is given it.
#[derive(Clone, Copy)]
struct Hand {
    ty: u32,
    item: Id,
}

#[derive(Default)]
struct Kept {
    most: BTreeMap<Id, u32>,
    telling: Vec<Event>,
    now: Vec<Event>,
    after: Vec<Event>,
    hand: Vec<Option<Hand>>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
static ON: AtomicBool = AtomicBool::new(false);
static HOOKS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());
/// What tells of each (`What`): a unit's function, its player's in it.
static TELLS: Mutex<[u32; 3]> = Mutex::new([0; 3]);

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(KEPT.lock().unwrap().get_or_insert_default())
}

/// Whether the map has any of it.
pub(super) fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

fn switch(on: bool) {
    if ON.swap(on, Ordering::Relaxed) != on {
        HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
        reforged_equipment::switch();
    }
}

/// The map has a trigger of them.
pub(super) fn hear() {
    switch(true);
}

/// The most charges of an item: what the script said, or its type's.
fn most(cpu: &mut dyn Cpu, item: u32) -> u32 {
    kept(|k| k.most.get(&id_of(item)).copied()).unwrap_or_else(|| type_fields::charges(cpu, rd(item + TYPE)))
}

pub(super) fn slots(cpu: &mut dyn Cpu, unit: u32) -> Vec<(u32, u32)> {
    let i = rd(unit + INVENTORY);
    let n = if i == 0 { 0 } else { hook::call_fast(cpu, SIZE, i, 0, &[]).min(6) };
    (0..n).filter_map(|s| referred(cpu, i + I_SLOTS + s * 12).map(|t| (s, t))).collect()
}

/// How many of `had` charges of an item that comes one carried takes: none of
/// one as large as it may be.
fn taken(target: u32, ty: u32, had: u32) -> u32 {
    let most = kept(|k| k.most.get(&id_of(target)).copied()).filter(|m| (*m as i32) > 0 && rd(target + TYPE) == ty && had < *m);
    most.map_or(0, |m| m.saturating_sub(rd(target + CHARGES)).min(had))
}

/// Whether what comes to a unit has where to go though there's no slot.
pub(super) fn fits(cpu: &mut dyn Cpu, unit: u32) -> bool {
    let Some(h) = kept(|k| k.hand.last().copied()).flatten() else { return false };
    let had = agent(cpu, h.item).map_or(0, |i| rd(i + CHARGES));
    slots(cpu, unit).into_iter().any(|(_, t)| h.item != id_of(t) && taken(t, h.ty, had) > 0)
}

/// Whether what comes is made by a native.
fn alone() -> bool {
    kept(|k| k.hand.last().is_some_and(|h| h.is_none()))
}

fn in_hand<R>(h: Option<Hand>, f: impl FnOnce() -> R) -> R {
    kept(|k| k.hand.push(h));
    let r = f();
    kept(|k| k.hand.pop());
    r
}

fn set_charges(cpu: &mut dyn Cpu, item: u32, to: u32) {
    let h = handle(cpu, item) as u32;
    cpu.call(N_SET_CHARGES, &[h, to]);
}

#[derive(PartialEq, Eq)]
enum Went {
    Nothing,
    Some,
    All,
}

/// An item's charges put on one in a slot of its unit's.
fn over(cpu: &mut dyn Cpu, unit: Id, item: Id, target: Id, from: u32, to: u32, sound: bool) -> Went {
    // What's there now: a trigger may have changed anything.
    let now = |cpu: &mut dyn Cpu| {
        let (u, i, t) = (agent(cpu, unit)?, agent(cpu, item)?, agent(cpu, target)?);
        let there = slots(cpu, u).contains(&(to, t)) && referred(cpu, i + CARRIER) == if from == NO_SLOT { None } else { Some(u) };
        let (had, target_had) = (rd(i + CHARGES), rd(t + CHARGES));
        Some((u, i, t, had, target_had, taken(t, rd(i + TYPE), had))).filter(|n| there && n.5 > 0)
    };
    let Some((u, _, _, had, target_had, added)) = now(cpu) else { return Went::Nothing };
    let mut e = Event { what: Stack, data: NONE, item, target, from, to, had, target_had, added, stays: false, no_stack: false };
    if tell(cpu, u, e).no_stack {
        return Went::Nothing;
    }
    let Some((u, i, t, had, target_had, added)) = now(cpu) else { return Went::Nothing };
    set_charges(cpu, t, target_had + added);
    set_charges(cpu, i, had - added);
    if added < had {
        return Went::Some;
    }
    if from == NO_SLOT {
        if sound && hook::call_fast(cpu, rd(rd(u) + M_OWNER), u, 0, &[]) & 0xFFFF == rd(rd(GAME) + LOCAL_PLAYER) & 0xFFFF {
            hook::call_fast(cpu, SOUND, TAKEN_SOUND, 0, &[]);
        }
        (e.what, e.had, e.target_had, e.added) = (Pick, had, target_had, added);
        tell(cpu, u, e);
    }
    if let Some(i) = agent(cpu, item) {
        let h = handle(cpu, i) as u32;
        cpu.call(N_REMOVE, &[h]);
    }
    Went::All
}

/// An item that comes to a unit's inventory put over those it has; whether
/// it's gone whole.
pub(super) fn comes(cpu: &mut dyn Cpu, unit: u32, item: u32, sound: bool) -> bool {
    if alone() {
        return false;
    }
    let (u, i) = (id_of(unit), id_of(item));
    let all: Vec<(u32, Id)> = slots(cpu, unit).into_iter().filter(|s| s.1 != item).map(|(s, t)| (s, id_of(t))).collect();
    all.into_iter().any(|(s, t)| over(cpu, u, i, t, NO_SLOT, s, sound) == Went::All)
}

/// An item ordered to another slot: whether the game is to move it.
pub(super) fn moves(cpu: &mut dyn Cpu, unit: u32, item: u32, to: u32) -> bool {
    let from = hook::call_fast(cpu, SLOT_OF, item, 0, &[]);
    let (u, i) = (id_of(unit), id_of(item));
    let size = match rd(unit + INVENTORY) {
        0 => 0,
        inventory => hook::call_fast(cpu, SIZE, inventory, 0, &[]),
    };
    if from >= size || to >= size || from == to {
        return true;
    }
    let target = slots(cpu, unit).into_iter().find(|s| s.0 == to).map_or(NONE, |s| id_of(s.1));
    let e = Event { what: Move, data: NONE, item: i, target, from, to, had: rd(item + CHARGES), target_had: 0, added: 0, stays: false, no_stack: false };
    let e = tell(cpu, unit, e);
    if e.stays || agent(cpu, u).is_none() || agent(cpu, i).is_none_or(|i| referred(cpu, i + CARRIER) != agent(cpu, u)) {
        return false;
    }
    e.no_stack || target == NONE || over(cpu, u, i, target, from, to, false) == Went::Nothing
}

// The events.

/// Told to a unit's player's triggers and to its own; what they said of it.
fn tell(cpu: &mut dyn Cpu, unit: u32, e: Event) -> Event {
    let f = TELLS.lock().unwrap()[e.what as usize];
    let Some(item) = agent(cpu, e.item).filter(|_| f != 0) else { return e };
    damage::keep(unit);
    damage::keep(item);
    kept(|k| k.telling.push(e));
    hook::call_fast(cpu, f, unit, 0, &[item]);
    let e = kept(|k| k.telling.pop()).unwrap_or(e);
    damage::let_go(cpu, item);
    damage::let_go(cpu, unit);
    e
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
    if !on() {
        return None;
    }
    let data = Some(cpu.call(EVENT_DATA, &[])).filter(|d| *d != 0).map(id_of)?;
    kept(|k| k.now.iter().rev().chain(&k.after).find(|e| e.data == data).copied())
}

// The natives.

fn item(c: &mut Call, which: fn(&Event) -> Option<Id>) -> u64 {
    let o = event(c.cpu).and_then(|e| which(&e)).and_then(|i| agent(c.cpu, i));
    o.map_or(0, |o| handle(c.cpu, o))
}

fn number(c: &mut Call, which: fn(&Event) -> Option<u32>, none: u32) -> u64 {
    event(c.cpu).and_then(|e| which(&e)).unwrap_or(none) as u64
}

fn put_over(e: &Event) -> bool {
    e.what != Move
}

fn target(c: &mut Call) -> u64 {
    item(c, |e| Some(e.target))
}

fn source(c: &mut Call) -> u64 {
    item(c, |e| put_over(e).then_some(e.item))
}

fn taker(c: &mut Call) -> u64 {
    item(c, |e| put_over(e).then_some(e.target))
}

/// The one put over another is no more after it.
fn absorbed(c: &mut Call) -> u64 {
    event(c.cpu).is_some_and(|e| put_over(&e) && e.added == e.had) as u64
}

fn on_manipulated(c: &mut Call, original: u32) -> u64 {
    match event(c.cpu) {
        Some(e) if e.what != Pick => agent(c.cpu, e.item).map_or(0, |i| handle(c.cpu, i)),
        _ => c.cpu.call(original, &[]) as u64,
    }
}

/// For the event told now.
fn allow(c: &mut Call, f: fn(&mut Event)) -> u64 {
    if c.arg(0) == 0 {
        kept(|k| k.telling.last_mut().map(f));
    }
    0
}

fn max_charges(c: &mut Call) -> u64 {
    first(c, ITEM_OF).map_or(0, |i| most(c.cpu, i)) as u64
}

fn set_max_charges(c: &mut Call) -> u64 {
    let to = c.arg(1);
    if let Some(i) = first(c, ITEM_OF) {
        kept(|k| k.most.insert(id_of(i), to));
        switch(true);
    }
    0
}

pub const NATIVES: &[Native] = &[
    Native { name: "GetItemMaxCharges", signature: "(Hitem;)I", handler: max_charges },
    Native { name: "SetItemMaxCharges", signature: "(Hitem;I)V", handler: set_max_charges },
    Native { name: "GetTriggerItemTargetItem", signature: "()Hitem;", handler: target },
    Native { name: "GetTriggerItemSourceSlot", signature: "()I", handler: |c| number(c, |e| Some(e.from), NO_SLOT) },
    Native { name: "GetTriggerItemTargetSlot", signature: "()I", handler: |c| number(c, |e| Some(e.to), NO_SLOT) },
    Native { name: "GetAbsorbedItem", signature: "()Hitem;", handler: source },
    Native { name: "GetAbsorbedItemWasAbsorbed", signature: "()B", handler: absorbed },
    Native { name: "GetStackingItemSourcePreviousCharges", signature: "()I", handler: |c| number(c, |e| put_over(e).then_some(e.had), 0) },
    Native { name: "GetStackingItemTargetAddedCharges", signature: "()I", handler: |c| number(c, |e| put_over(e).then_some(e.added), 0) },
    Native { name: "SetTriggerItemAllowMoveSlot", signature: "(B)V", handler: |c| allow(c, |e| e.stays = true) },
    Native { name: "SetTriggerItemAllowStack", signature: "(B)V", handler: |c| allow(c, |e| e.no_stack = true) },
    // Reforged's.
    Native { name: "BlzGetAbsorbingItem", signature: "()Hitem;", handler: taker },
    Native { name: "BlzGetManipulatedItemWasAbsorbed", signature: "()B", handler: absorbed },
    Native { name: "BlzGetStackingItemSource", signature: "()Hitem;", handler: source },
    Native { name: "BlzGetStackingItemTarget", signature: "()Hitem;", handler: taker },
    Native { name: "BlzGetStackingItemTargetPreviousCharges", signature: "()I", handler: |c| number(c, |e| put_over(e).then_some(e.target_had), 0) },
];

// The hooks, the save.

/// Before `reforged_equipment`'s: the copies are of the game's own code.
pub fn install(cpu: &mut dyn Cpu) {
    if let Err(e) = hooks(cpu) {
        log::error!("items over items: {e}");
    }
}

fn hooks(cpu: &mut dyn Cpu) -> std::io::Result<()> {
    use std::sync::Arc;
    let of_unit = cpu.thunk(8, Arc::new(|c: &mut Call| told(c, UNIT_TELL)))?;
    let of_player = cpu.thunk(8, Arc::new(|c: &mut Call| told(c, PLAYER_TELL)))?;
    let mut tells = [0; 3];
    for (to, events) in tells.iter_mut().zip([MOVE, STACK, PICKED]) {
        *to = reforged_equipment::tells(events, Some((of_unit, of_player))).ok_or_else(|| std::io::Error::other("the game's code isn't as known"))?;
    }
    let comes = |c: &mut Call, original: u32| {
        let (inventory, edx, item) = (c.ecx, c.edx, c.arg(0));
        let h = (item != 0).then(|| Hand { ty: rd(item + TYPE), item: id_of(item) });
        // (Made by a native: still that.)
        let h = h.filter(|_| !alone());
        in_hand(h, || hook::call_fast(c.cpu, original, inventory, edx, &[item])) as u64
    };
    let added = |c: &mut Call, original: u32| {
        let [unit, item, ..] = c.args();
        let i = hook::call_fast(c.cpu, ITEM_OF, item, 0, &[]);
        if i == 0 {
            return c.cpu.call(original, &[unit, item]) as u64;
        }
        // (One put over others whole isn't in the inventory: false, as UjAPI.)
        in_hand(Some(Hand { ty: rd(i + TYPE), item: id_of(i) }), || c.cpu.call(original, &[unit, item])) as u64
    };
    let added_by_id = |c: &mut Call, original: u32| {
        let [unit, ty, slot, ..] = c.args();
        in_hand(None, || c.cpu.call(original, &[unit, ty, slot])) as u64
    };
    let all = vec![
        buffs::before(cpu, MAY_TAKE, 4, comes)?,
        buffs::before(cpu, PICK_UP, 4, comes)?,
        buffs::before(cpu, N_ADD, 0, added)?,
        buffs::before(cpu, N_ADD_ID, 0, added_by_id)?,
        buffs::before(cpu, N_ADD_SLOT, 0, added_by_id)?,
        buffs::before(cpu, N_MANIPULATED, 0, on_manipulated)?,
    ];
    *TELLS.lock().unwrap() = tells;
    *HOOKS.lock().unwrap() = all;
    Ok(())
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    KEPT.lock().unwrap().take();
    switch(false);
}

pub fn save(cpu: &mut dyn Cpu, w: &mut Vec<u8>) {
    saved::u32(w, on() as u32);
    let (mut most, after) = kept(|k| (k.most.clone(), k.after.clone()));
    most.retain(|i, _| agent(cpu, *i).is_some());
    saved::u32(w, most.len() as u32);
    most.iter().for_each(|(i, m)| [i.0, i.1, *m].into_iter().for_each(|v| saved::u32(w, v)));
    saved::u32(w, after.len() as u32);
    for e in after {
        [e.what as u32, e.data.0, e.data.1, e.item.0, e.item.1, e.target.0, e.target.1, e.from, e.to, e.had, e.target_had, e.added].into_iter().for_each(|v| saved::u32(w, v));
    }
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let on = r.u32()? != 0;
    for _ in 0..r.u32()? {
        let (i, m) = ((r.u32()?, r.u32()?), r.u32()?);
        kept(|k| k.most.insert(i, m));
    }
    for _ in 0..r.u32()? {
        let mut v = [0; 12];
        for v in &mut v {
            *v = r.u32()?;
        }
        let what = match v[0] {
            0 => Move,
            1 => Stack,
            2 => Pick,
            w => return Err(format!("an item's event {w}")),
        };
        let e = Event { what, data: (v[1], v[2]), item: (v[3], v[4]), target: (v[5], v[6]), from: v[7], to: v[8], had: v[9], target_had: v[10], added: v[11], stays: false, no_stack: false };
        kept(|k| k.after.push(e));
    }
    switch(on);
    Ok(())
}
