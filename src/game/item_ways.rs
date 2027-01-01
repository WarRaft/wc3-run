//! UjAPI's natives of items (docs/ujapi.md): whose one is, its abilities by
//! their handles, its cooldown, turned off and on; those round a place; a
//! quest's item taken away.
//!
//! An item has its abilities only while a unit carries it: they're made as
//! it's taken and go as it's left. What's the item's own (its cooldown, what's
//! turned off) is kept here and given to those made.

use super::features::Native;
use super::{handlelists, reforged_damage as damage};
use super::reforged_abilities::{self as abilities, A_SPELL, Id, LEVEL, SHOW_COMMANDS, TAKE, agent, first, handle, id_of, is, of_handle, rd, referred, unit_of, wr};
use crate::cpu::{Call, Cpu};
use crate::{hook, win::heap};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Game.dll's: an item by its handle; its flags, its carrier.
const ITEM_OF: u32 = 0x6F3B_EB50;
const WIDGET: u32 = 0x20;
const DROPPABLE: u32 = 0x400;
const CARRIER: u32 = 0x8C;
/// An item's abilities made for its unit (thiscall: the item; 5 words).
const ADD_ABILITIES: u32 = 0x6F2B_9600;
/// An item told to a filter and a code (fastcall: the item; what: 0, the
/// filter, the script's state, the code): none carried.
const ENUM_ITEM: u32 = 0x6F3B_B9D0;
const SCRIPT_STATE: u32 = 0x6F3A_8060;
const GAME: u32 = 0x6FAB_65F4;
const FILTER_OF: u32 = 0x6F3B_D950;
const CODE_OF: u32 = 0x6F43_09A0;
/// A quest's item by its handle; the quests by a reference in the script's
/// state: their list, a quest's list of its items (a node: the next at 4, whose
/// it is at 8), a node taken out, its memory let go; an agent ended (a
/// method).
const QUEST_ITEM_OF: u32 = 0x6F3C_0050;
const QUESTS: u32 = 0x2BC;
const QUESTS_FIRST: u32 = 0x2C;
const QUEST_ITEMS_FIRST: u32 = 0x30;
const NODE_OUT: u32 = 0x6F36_CB60;
const MEM_FREE: u32 = 0x6F6E_B558;
const NODE_NAME: u32 = 0x6FA7_8620;
const M_END: u32 = 0x5C;

/// UjAPI's flags of what's turned off.
const BASIC: u32 = 1;
const SPELLBOOK: u32 = 2;
const BONUSES: u32 = 4;
const ORDERS: u32 = 8;
const DIRECT_BONUSES: u32 = 16;
const AFFECT_UI: u32 = 32;
const COUNT: u32 = 64;
const A_SPELLBOOK: u32 = u32::from_be_bytes(*b"Aspb");

/// What's done to an ability of one turned off.
const COUNTED: u32 = 1;
const DISABLED: u32 = 2;
const HIDDEN: u32 = 4;
const IDLE: u32 = 8;

#[derive(Default, Clone, Debug)]
struct Off {
    /// The last call's: whether it turned off, its flags.
    off: bool,
    hidden: bool,
    disabled: bool,
    flags: u32,
    done: Vec<(Id, u32)>,
}

#[derive(Default)]
struct Kept {
    off: BTreeMap<Id, Off>,
    cooldown: BTreeMap<Id, u32>,
    /// The item the script said an ability is of.
    owning: BTreeMap<Id, Id>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
static MADE: Mutex<Option<hook::Switch>> = Mutex::new(None);

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(KEPT.lock().unwrap().get_or_insert_default())
}

fn switch(on: bool) {
    MADE.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
}

fn its(c: &mut Call) -> Option<u32> {
    first(c, ITEM_OF)
}

// Whose it is.

fn owner(c: &mut Call) -> u64 {
    let u = its(c).and_then(|i| referred(c.cpu, i + CARRIER));
    u.map_or(0, |u| handle(c.cpu, u))
}

fn droppable(c: &mut Call) -> u64 {
    its(c).is_some_and(|i| rd(i + WIDGET) & DROPPABLE != 0) as u64
}

// Its abilities by their handles.

fn all(cpu: &mut dyn Cpu, item: u32) -> Vec<u32> {
    abilities::slots(cpu, item).into_iter().filter_map(|s| s.1).collect()
}

fn carried(cpu: &mut dyn Cpu, unit: u32) -> Vec<u32> {
    if unit == 0 { Vec::new() } else { super::item_stacks::slots(cpu, unit).into_iter().map(|s| s.1).collect() }
}

fn owning(c: &mut Call) -> u64 {
    let Some(a) = of_handle(c) else { return 0 };
    item_of(c.cpu, a).map_or(0, |i| handle(c.cpu, i))
}

/// The item an ability is of: as the script said, else the one carried that
/// has it.
pub(super) fn item_of(cpu: &mut dyn Cpu, a: u32) -> Option<u32> {
    let said = kept(|k| k.owning.get(&id_of(a)).copied()).and_then(|i| agent(cpu, i));
    said.or_else(|| {
        let u = unit_of(cpu, a);
        carried(cpu, u).into_iter().find(|i| all(cpu, *i).contains(&a))
    })
}

fn set_owning(c: &mut Call) -> u64 {
    if let Some(a) = of_handle(c) {
        let item = c.arg(1);
        let item = hook::call_fast(c.cpu, ITEM_OF, item, 0, &[]);
        kept(|k| match item {
            0 => k.owning.remove(&id_of(a)),
            i => k.owning.insert(id_of(a), id_of(i)),
        });
    }
    0
}

/// The ability of a native's second argument.
fn second(c: &mut Call) -> Option<u32> {
    let h = c.arg(1);
    handlelists::object(c.cpu, h).filter(|a| handlelists::is_a(c.cpu, *a, abilities::AN_ABILITY))
}

/// One the item's carrier has of its own, or one on no one, is the item's from
/// now on, and goes with it.
fn add_ability(c: &mut Call) -> u64 {
    let (Some(i), Some(a)) = (its(c), second(c)) else { return 0 };
    let whose = unit_of(c.cpu, a);
    let Some(u) = referred(c.cpu, i + CARRIER).filter(|u| whose == 0 || whose == *u) else { return 0 };
    if carried(c.cpu, u).into_iter().any(|i| all(c.cpu, i).contains(&a)) {
        return 0;
    }
    let Some((at, _)) = abilities::slots(c.cpu, i).into_iter().find(|s| s.1.is_none()) else { return 0 };
    let n = id_of(a);
    wr(at, n.0);
    wr(at + 4, n.1);
    if whose == 0 {
        super::ability_ways::on(c.cpu, a, u);
    }
    hook::call_fast(c.cpu, SHOW_COMMANDS, u, 0, &[]);
    1
}

fn remove_ability(c: &mut Call) -> u64 {
    let (Some(i), Some(a)) = (its(c), second(c)) else { return 0 };
    let Some(u) = referred(c.cpu, i + CARRIER) else { return 0 };
    let Some((at, _)) = abilities::slots(c.cpu, i).into_iter().find(|s| s.1 == Some(a)) else { return 0 };
    hook::call_fast(c.cpu, TAKE, u, 0, &[a]);
    wr(at, u32::MAX);
    wr(at + 4, u32::MAX);
    hook::call_fast(c.cpu, SHOW_COMMANDS, u, 0, &[]);
    1
}

// Its cooldown: its first spell's.

fn spell(cpu: &mut dyn Cpu, item: u32) -> Option<u32> {
    all(cpu, item).into_iter().find(|a| is(cpu, *a, A_SPELL))
}

fn cooldown(c: &mut Call) -> u64 {
    let Some(i) = its(c) else { return 0 };
    let own = kept(|k| k.cooldown.get(&id_of(i)).copied());
    own.unwrap_or_else(|| spell(c.cpu, i).map_or(0, |a| abilities::cooldown_at(c.cpu, a, rd(a + LEVEL)))) as u64
}

fn set_cooldown(c: &mut Call) -> u64 {
    if let (Some(i), Some(to)) = (its(c), super::war3images::number(c, 1)) {
        kept(|k| k.cooldown.insert(id_of(i), to.max(0.0).to_bits()));
        switch(true);
        give_cooldown(c.cpu, i);
    }
    0
}

fn give_cooldown(cpu: &mut dyn Cpu, item: u32) {
    if let (Some(to), Some(a)) = (kept(|k| k.cooldown.get(&id_of(item)).copied()), spell(cpu, item)) {
        abilities::set_cooldown(a, rd(a + LEVEL), f32::from_bits(to));
    }
}

fn remaining(c: &mut Call) -> u64 {
    let a = its(c).and_then(|i| spell(c.cpu, i));
    a.map_or(0, |a| abilities::left(c.cpu, a).to_bits()) as u64
}

fn set_remaining(c: &mut Call) -> u64 {
    let a = its(c).and_then(|i| spell(c.cpu, i));
    if let (Some(a), Some(to)) = (a, super::war3images::number(c, 1)) {
        let whole = abilities::whole(c.cpu, a);
        abilities::cool(c.cpu, a, to, whole);
    }
    0
}

fn start(c: &mut Call) -> u64 {
    let a = its(c).and_then(|i| spell(c.cpu, i));
    if let (Some(a), Some(to)) = (a, super::war3images::number(c, 1)) {
        abilities::cool(c.cpu, a, to, to);
    }
    0
}

// Turned off.

/// What's to be done to an ability by the last call's flags. A spell is
/// disabled as the game disables one; what always works is but counted as
/// disabled, and doesn't work by the flags of its bonuses.
fn to_do(off: &Off, spell: bool, book: bool) -> u32 {
    let has = |f: u32| off.flags & f != 0;
    if !off.off {
        return 0;
    }
    let basic = off.disabled && (has(BASIC) || book && has(SPELLBOOK));
    let mut all = 0;
    if basic || off.disabled && spell && has(ORDERS) {
        all |= if spell { DISABLED } else { COUNTED };
    }
    if basic && off.hidden {
        all |= HIDDEN;
    }
    if !spell && has(BONUSES | DIRECT_BONUSES) {
        all |= IDLE;
    }
    all
}

fn do_to(cpu: &mut dyn Cpu, a: u32, what: u32, yes: bool) {
    if what & COUNTED != 0 {
        abilities::tell_disabled(a, yes);
    }
    if what & DISABLED != 0 {
        abilities::count_disabled(cpu, a, yes);
    }
    if what & HIDDEN != 0 {
        abilities::count_hidden(cpu, a, yes);
    }
    if what & IDLE != 0 {
        abilities::idle(cpu, a, yes);
    }
}

/// The item's abilities as its last call says: what was done undone, where
/// it's still there.
fn apply(cpu: &mut dyn Cpu, item: u32) {
    let id = id_of(item);
    let Some(off) = kept(|k| k.off.get(&id).cloned()) else { return };
    let now = all(cpu, item);
    for (a, what) in &off.done {
        if let Some(a) = now.iter().find(|n| id_of(**n) == *a) {
            do_to(cpu, *a, *what, false);
        }
    }
    let mut done = Vec::new();
    for a in now {
        let (spell, book) = (is(cpu, a, A_SPELL), abilities::base_of(cpu, a) == A_SPELLBOOK);
        let what = to_do(&off, spell, book);
        if what != 0 {
            do_to(cpu, a, what, true);
            done.push((id_of(a), what));
        }
    }
    kept(|k| k.off.entry(id).or_default().done = done);
}

/// `DisableItem` (hide, disable), `EnableItem` (show, enable).
fn turn<const OFF: bool>(c: &mut Call) -> u64 {
    let Some(i) = its(c) else { return 0 };
    let [_, button, works, flags, ..] = c.args();
    let flags = flags | if button != 0 { AFFECT_UI } else { 0 } | if works != 0 { COUNT } else { 0 };
    kept(|k| {
        let o = k.off.entry(id_of(i)).or_default();
        (o.off, o.hidden, o.disabled, o.flags) = (OFF, OFF && button != 0, OFF && works != 0, flags);
    });
    switch(true);
    apply(c.cpu, i);
    0
}

fn disabled(c: &mut Call) -> u64 {
    its(c).is_some_and(|i| kept(|k| k.off.get(&id_of(i)).is_some_and(|o| o.off && o.flags != 0))) as u64
}

fn flags(c: &mut Call) -> u64 {
    its(c).map_or(0, |i| kept(|k| k.off.get(&id_of(i)).map_or(0, |o| o.flags))) as u64
}

// Those round a place.

fn in_range(c: &mut Call) -> u64 {
    let at = [0, 1, 2].map(|n| f32::from_bits(rd(c.arg(n))));
    let (filter, code) = (c.arg(3), c.arg(4));
    let items: Vec<Id> = handlelists::round(c.cpu, handlelists::ITEM, at).into_iter().map(id_of).collect();
    let state = hook::call_fast(c.cpu, SCRIPT_STATE, rd(GAME), 0, &[]);
    let filter = if filter == 0 { 0 } else { hook::call_fast(c.cpu, FILTER_OF, filter, 0, &[]) };
    let code = if code == 0 { 0 } else { hook::call_fast(c.cpu, CODE_OF, state, 0, &[code]) };
    let what = heap::alloc(16);
    [0, filter, state, code].into_iter().zip([0, 4, 8, 12]).for_each(|(v, i)| wr(what + i, v));
    damage::keep(filter);
    damage::keep(code);
    for i in items {
        // (One before it may have been the end of it.)
        if let Some(i) = agent(c.cpu, i) {
            hook::call_fast(c.cpu, ENUM_ITEM, i, what, &[]);
        }
    }
    damage::let_go(c.cpu, code);
    damage::let_go(c.cpu, filter);
    heap::free(what);
    0
}

// A quest's item.

/// The nodes of a list from its first.
fn nodes(first: u32) -> Vec<u32> {
    let mut all = Vec::new();
    let mut at = rd(first);
    while (at as i32) > 0 {
        all.push(at);
        at = rd(at + 4);
    }
    all
}

fn destroy_quest_item(c: &mut Call) -> u64 {
    let h = c.arg(0);
    let item = hook::call_fast(c.cpu, QUEST_ITEM_OF, h, 0, &[]);
    if item == 0 {
        return 0;
    }
    let state = hook::call_fast(c.cpu, SCRIPT_STATE, rd(GAME), 0, &[]);
    let Some(quests) = referred(c.cpu, state + QUESTS) else { return 0 };
    let node = nodes(quests + QUESTS_FIRST).into_iter().map(|q| rd(q + 8)).filter(|q| *q != 0).flat_map(|q| nodes(q + QUEST_ITEMS_FIRST)).find(|n| rd(n + 8) == item);
    if let Some(n) = node {
        hook::call_fast(c.cpu, rd(rd(item) + M_END), item, 0, &[]);
        hook::call_fast(c.cpu, NODE_OUT, n, 0, &[]);
        hook::call_fast(c.cpu, MEM_FREE, 0, 0, &[n, NODE_NAME, -2i32 as u32, 0]);
    }
    0
}

pub const NATIVES: &[Native] = &[
    Native { name: "ConvertItemDisableFlag", signature: "(I)Hitemdisableflag;", handler: |c| c.arg(0) as u64 },
    Native { name: "DestroyQuestItem", signature: "(Hquestitem;)V", handler: destroy_quest_item },
    Native { name: "GetAbilityOwningItem", signature: "(Hability;)Hitem;", handler: owning },
    Native { name: "SetAbilityOwningItem", signature: "(Hability;Hitem;)V", handler: set_owning },
    Native { name: "GetItemOwner", signature: "(Hitem;)Hunit;", handler: owner },
    Native { name: "IsItemDroppable", signature: "(Hitem;)B", handler: droppable },
    Native { name: "ItemAddAbility", signature: "(Hitem;Hability;)B", handler: add_ability },
    Native { name: "ItemRemoveAbility", signature: "(Hitem;Hability;)B", handler: remove_ability },
    Native { name: "IsItemDisabled", signature: "(Hitem;)B", handler: disabled },
    Native { name: "GetItemDisableFlags", signature: "(Hitem;)I", handler: flags },
    Native { name: "DisableItem", signature: "(Hitem;BBI)V", handler: turn::<true> },
    Native { name: "EnableItem", signature: "(Hitem;BBI)V", handler: turn::<false> },
    Native { name: "GetItemCooldown", signature: "(Hitem;)R", handler: cooldown },
    Native { name: "SetItemCooldown", signature: "(Hitem;R)V", handler: set_cooldown },
    Native { name: "StartItemCooldown", signature: "(Hitem;R)V", handler: start },
    Native { name: "GetItemRemainingCooldown", signature: "(Hitem;)R", handler: remaining },
    Native { name: "SetItemRemainingCooldown", signature: "(Hitem;R)V", handler: set_remaining },
    Native { name: "EnumItemsInRange", signature: "(RRRHboolexpr;C)V", handler: in_range },
];

// The hook, the save.

pub fn install(cpu: &mut dyn Cpu) {
    let made = super::buffs::before(cpu, ADD_ABILITIES, 20, |c, original| {
        let (item, args) = (c.ecx, [0, 1, 2, 3, 4].map(|n| c.arg(n)));
        let id = id_of(item);
        let r = hook::call_fast(c.cpu, original, item, 0, &args);
        if agent(c.cpu, id) == Some(item) {
            give_cooldown(c.cpu, item);
            apply(c.cpu, item);
        }
        r as u64
    });
    match made {
        Ok(s) => *MADE.lock().unwrap() = Some(s),
        Err(e) => log::error!("items: their abilities' hook: {e}"),
    }
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    KEPT.lock().unwrap().take();
    switch(false);
}

pub fn save(cpu: &mut dyn Cpu, w: &mut Vec<u8>) {
    let id = |w: &mut Vec<u8>, i: &Id| [i.0, i.1].into_iter().for_each(|v| saved::u32(w, v));
    let (mut off, mut cooldown, mut owning) = kept(|k| (k.off.clone(), k.cooldown.clone(), k.owning.clone()));
    off.retain(|i, _| agent(cpu, *i).is_some());
    cooldown.retain(|i, _| agent(cpu, *i).is_some());
    owning.retain(|a, _| agent(cpu, *a).is_some());
    saved::u32(w, off.len() as u32);
    for (i, o) in &off {
        id(w, i);
        [o.off as u32, o.hidden as u32, o.disabled as u32, o.flags, o.done.len() as u32].into_iter().for_each(|v| saved::u32(w, v));
        for (a, what) in &o.done {
            id(w, a);
            saved::u32(w, *what);
        }
    }
    saved::u32(w, cooldown.len() as u32);
    for (i, v) in &cooldown {
        id(w, i);
        saved::u32(w, *v);
    }
    saved::u32(w, owning.len() as u32);
    for (a, i) in &owning {
        id(w, a);
        id(w, i);
    }
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let mut k = Kept::default();
    for _ in 0..r.u32()? {
        let i = (r.u32()?, r.u32()?);
        let (off, hidden, disabled, flags) = (r.u32()? != 0, r.u32()? != 0, r.u32()? != 0, r.u32()?);
        let done = (0..r.u32()?).map(|_| Ok(((r.u32()?, r.u32()?), r.u32()?))).collect::<Result<_, String>>()?;
        k.off.insert(i, Off { off, hidden, disabled, flags, done });
    }
    for _ in 0..r.u32()? {
        k.cooldown.insert((r.u32()?, r.u32()?), r.u32()?);
    }
    for _ in 0..r.u32()? {
        k.owning.insert((r.u32()?, r.u32()?), (r.u32()?, r.u32()?));
    }
    let on = !k.off.is_empty() || !k.cooldown.is_empty();
    *KEPT.lock().unwrap() = Some(k);
    switch(on);
    Ok(())
}

#[cfg(test)]
#[path = "item_ways.test.rs"]
mod tests;
