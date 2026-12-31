//! UjAPI's small natives of handles, groups, units, items, timers, sounds
//! (docs/ujapi.md), on the game's own. A null one gives 0, does nothing.
//!
//! Where ours isn't UjAPI's: `GroupForEachUnit` keeps where it is by the
//! group (its own keeps one for all: another group's walk left off half way
//! gives a null first). `GetUnitSelected` is what this computer's player
//! sees, as its: another for each player until the selection's synced.

use super::handlelists::{self as lists, ITEM, LIST, UNIT, class_of, handle, is_a, object};
use super::reforged::{group_of, units};
use super::reforged_abilities::id_of;
use super::{frames, reforged_units};
use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::win::heap;
use crate::{hook, mem};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Mutex;

type Id = (u32, u32);

/// A widget's flags (0x800: its fly height is its own though it walks: what
/// Amrf leaves), a unit's (0x100 dead).
const WIDGET: u32 = 0x20;
const ITS_HEIGHT: u32 = 0x800;
const FLAGS: u32 = 0x5C;
const DEAD: u32 = 0x100;
/// An item's life, the most of it; methods: what's the most (thiscall: where to).
const ITEM_LIFE: u32 = 0x58;
const ITEM_MOST: u32 = 0x60;
/// A timer's: the clock's part of it (its entry there: +0x12, 1: stopped; the
/// flags: 2 again and again), what it's set for, what was left of it when it
/// stopped (each its own put: the place, 1).
const CLOCK: u32 = 0x24;
const ENTRY: u32 = 0x30;
const ENTRY_FLAGS: u32 = 0x12;
const TIMER_FLAGS: u32 = 0x34;
const PERIODIC: u32 = 2;
const TIMEOUT: u32 = 0x44;
const LEFT: u32 = 0x4C;
/// A timer by its handle (fastcall).
const TIMER_OF: u32 = 0x6F3B_D710;
const STOP: u32 = 0x6F47_7D30;
const RESUME: u32 = 0x6F3E_8F30;

/// A player by the handle (fastcall), what this computer has selected for it,
/// the one of them shown (thiscall).
const PLAYER_OF: u32 = 0x6F3B_D4D0;
const SELECTION: u32 = 0x34;
const SHOWN: u32 = 0x6F41_FA00;

/// The game's natives.
const N_LIFE: u32 = 0x6F3C_4660;
const N_SET_LIFE: u32 = 0x6F3C_4690;
const N_STATE: u32 = 0x6F3C_5400;
const N_SET_STATE: u32 = 0x6F3C_5EA0;
const A_MANA: u32 = 2;
const N_IS_TYPE: u32 = 0x6F3C_7E90;
const A_HERO: u32 = 0;
const N_STOP_SOUND: u32 = 0x6F3C_CEB0;
const N_MANIPULATED: u32 = 0x6F3C_2B00;
const N_SOLD: u32 = 0x6F3C_25F0;
const N_WIDGET: u32 = 0x6F3B_B260;

/// Where each group's walk is.
static WALKS: Mutex<BTreeMap<Id, u32>> = Mutex::new(BTreeMap::new());

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn with<R>(v: u32, f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(4);
    wr(at, v);
    let r = f(at);
    heap::free(at);
    r
}

fn first(c: &mut Call, class: u32) -> Option<u32> {
    let h = c.arg(0);
    object(c.cpu, h).filter(|&o| is_a(c.cpu, o, class))
}

fn number(c: &mut Call, n: u32) -> Option<f32> {
    Some(f32::from_bits(rd(c.arg(n)))).filter(|v| v.is_finite())
}

// Handles.

fn destroyed(c: &mut Call) -> u64 {
    let h = c.arg(0);
    // (Under the first agent's: a value of the game's, nothing to destroy.)
    (h == 0 || h >= 0x10_0000 && object(c.cpu, h).is_none()) as u64
}

fn base_type(c: &mut Call) -> u64 {
    let h = c.arg(0);
    match object(c.cpu, h) {
        Some(o) if lists::is_list(o) => LIST as u64,
        Some(o) => class_of(c.cpu, o) as u64,
        None => 0,
    }
}

/// A class's name, by what its compiler left before the table of methods:
/// `.?AVCUnit@@`.
fn class_name(o: u32) -> Option<String> {
    let in_dll = |at: u32| (0x6F00_0000..0x6FC0_0000).contains(&at);
    let about = Some(rd(rd(o) - 4)).filter(|&a| in_dll(a))?;
    let name = Some(rd(about + 0xC)).filter(|&t| in_dll(t))? + 8;
    let text = unsafe { mem::read_cstr(name) };
    Some(text.strip_prefix(".?AV")?.trim_end_matches('@').to_string())
}

fn base_type_name(c: &mut Call) -> u64 {
    let h = c.arg(0);
    let name = match object(c.cpu, h) {
        Some(o) if lists::is_list(o) => "CHandleList".into(),
        Some(o) => class_name(o).unwrap_or_default(),
        None => String::new(),
    };
    frames::give_string(c.cpu, name.as_bytes()) as u64
}

// Groups.

fn group(c: &mut Call) -> Option<u32> {
    let g = c.arg(0);
    group_of(c.cpu, g)
}

fn for_each_unit(c: &mut Call) -> u64 {
    let Some(g) = group(c) else { return 0 };
    let (id, all) = (id_of(g), units(g));
    let mut walks = WALKS.lock().unwrap();
    let i = walks.get(&id).copied().unwrap_or(0);
    let unit = all.get(i as usize).copied().filter(|u| *u != 0);
    match unit {
        Some(_) => drop(walks.insert(id, i + 1)),
        None => drop(walks.remove(&id)),
    }
    drop(walks);
    handle(c.cpu, unit)
}

fn has_unit(c: &mut Call) -> u64 {
    let u = c.arg(1);
    let (Some(g), Some(u)) = (group(c), object(c.cpu, u)) else { return 0 };
    units(g).contains(&u) as u64
}

// Units.

fn alive(c: &mut Call) -> u64 {
    first(c, UNIT).is_some_and(|u| rd(u + FLAGS) & DEAD == 0) as u64
}

fn dead(c: &mut Call) -> u64 {
    (alive(c) == 0) as u64
}

fn hero(c: &mut Call) -> u64 {
    let h = c.arg(0);
    (first(c, UNIT).is_some() && c.cpu.call(N_IS_TYPE, &[h, A_HERO]) != 0) as u64
}

fn life<const CLASS: u32>(c: &mut Call) -> u64 {
    let h = c.arg(0);
    if first(c, CLASS).is_some() { c.cpu.call(N_LIFE, &[h]) as u64 } else { 0 }
}

fn set_life<const CLASS: u32>(c: &mut Call) -> u64 {
    let h = c.arg(0);
    if let (Some(_), Some(v)) = (first(c, CLASS), number(c, 1)) {
        with(v.to_bits(), |at| c.cpu.call(N_SET_LIFE, &[h, at]));
    }
    0
}

fn mana(c: &mut Call) -> u64 {
    let h = c.arg(0);
    if first(c, UNIT).is_some() { c.cpu.call(N_STATE, &[h, A_MANA]) as u64 } else { 0 }
}

fn set_mana(c: &mut Call) -> u64 {
    let h = c.arg(0);
    if let (Some(_), Some(v)) = (first(c, UNIT), number(c, 1)) {
        with(v.to_bits(), |at| c.cpu.call(N_SET_STATE, &[h, A_MANA, at]));
    }
    0
}

fn most<const OF: u32>(c: &mut Call) -> u64 {
    first(c, UNIT).map_or(0, |u| reforged_units::most(c.cpu, u, OF).to_bits()) as u64
}

fn set_most<const OF: u32>(c: &mut Call) -> u64 {
    if let (Some(u), Some(v)) = (first(c, UNIT), number(c, 1)) {
        reforged_units::set_most(c.cpu, u, OF, v);
    }
    0
}

fn fly_height_on(c: &mut Call) -> u64 {
    first(c, UNIT).is_some_and(|u| rd(u + WIDGET) & ITS_HEIGHT != 0) as u64
}

fn set_fly_height_on(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(u) = first(c, UNIT) {
        let flags = rd(u + WIDGET);
        wr(u + WIDGET, if on { flags | ITS_HEIGHT } else { flags & !ITS_HEIGHT });
    }
    0
}

/// (The one whose commands are on the screen.)
fn selected(c: &mut Call) -> u64 {
    let player = c.arg(0);
    let p = if player == 0 { 0 } else { hook::call_fast(c.cpu, PLAYER_OF, player, 0, &[]) };
    let selection = if p == 0 { 0 } else { rd(p + SELECTION) };
    if selection == 0 {
        return 0;
    }
    let unit = Some(hook::call_fast(c.cpu, SHOWN, selection, 0, &[])).filter(|u| *u != 0);
    handle(c.cpu, unit)
}

// Items.

fn item_most(c: &mut Call) -> u64 {
    first(c, ITEM).map_or(0, |i| rd(i + ITEM_MOST)) as u64
}

/// (Its life is the most from now, as UjAPI's.)
fn set_item_most(c: &mut Call) -> u64 {
    if let (Some(i), Some(v)) = (first(c, ITEM), number(c, 1).filter(|v| *v > 0.0)) {
        wr(i + ITEM_MOST, v.to_bits());
        wr(i + ITEM_LIFE, v.to_bits());
    }
    0
}

/// Any event's of an item: the one picked up, used, dropped; sold; dead.
fn trigger_item(c: &mut Call) -> u64 {
    for native in [N_MANIPULATED, N_SOLD, N_WIDGET] {
        let h = c.cpu.call(native, &[]);
        if object(c.cpu, h).is_some_and(|o| is_a(c.cpu, o, ITEM)) {
            return h as u64;
        }
    }
    0
}

// Timers.

fn timer(c: &mut Call) -> Option<u32> {
    let h = c.arg(0);
    Some(hook::call_fast(c.cpu, TIMER_OF, h, 0, &[])).filter(|t| *t != 0)
}

fn runs(t: u32) -> bool {
    let entry = rd(t + ENTRY);
    entry != 0 && rd(entry + ENTRY_FLAGS) & 1 == 0
}

/// One of a timer's times put.
fn put(cpu: &mut dyn Cpu, t: u32, which: u32, v: f32) {
    with(v.max(0.0).to_bits(), |at| hook::call_fast(cpu, rd(rd(t + which)), t + which, 0, &[at, 1]));
}

fn starts(cpu: &mut dyn Cpu, t: u32, left: f32) {
    hook::call_fast(cpu, STOP, t + CLOCK, 0, &[]);
    put(cpu, t, LEFT, left);
    hook::call_fast(cpu, RESUME, t, 0, &[]);
}

fn paused(c: &mut Call) -> u64 {
    timer(c).is_some_and(|t| !runs(t)) as u64
}

fn periodic(c: &mut Call) -> u64 {
    timer(c).is_some_and(|t| rd(t + TIMER_FLAGS) & PERIODIC != 0) as u64
}

fn set_periodic(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(t) = timer(c) {
        let flags = rd(t + TIMER_FLAGS);
        wr(t + TIMER_FLAGS, if on { flags | PERIODIC } else { flags & !PERIODIC });
    }
    0
}

fn set_timeout(c: &mut Call) -> u64 {
    if let (Some(t), Some(v)) = (timer(c), number(c, 1)) {
        put(c.cpu, t, TIMEOUT, v);
    }
    0
}

fn set_remaining(c: &mut Call) -> u64 {
    if let (Some(t), Some(v)) = (timer(c), number(c, 1)) {
        if runs(t) {
            starts(c.cpu, t, v);
        } else {
            put(c.cpu, t, LEFT, v);
        }
    }
    0
}

fn restart(c: &mut Call) -> u64 {
    if let Some(t) = timer(c) {
        let whole = f32::from_bits(rd(t + TIMEOUT + 4));
        starts(c.cpu, t, whole);
    }
    0
}

// Sounds.

fn remove_sound(c: &mut Call) -> u64 {
    let h = c.arg(0);
    if h != 0 {
        c.cpu.call(N_STOP_SOUND, &[h, 1, 0]);
    }
    0
}

// The save.

pub fn forget() {
    WALKS.lock().unwrap().clear();
}

pub fn save(w: &mut Vec<u8>) {
    let walks = WALKS.lock().unwrap();
    saved::u32(w, walks.len() as u32);
    for (id, i) in walks.iter() {
        for v in [id.0, id.1, *i] {
            saved::u32(w, v);
        }
    }
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        WALKS.lock().unwrap().insert(id, r.u32()?);
    }
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "IsHandleDestroyed", signature: "(Hhandle;)B", handler: destroyed },
    Native { name: "GetHandleBaseTypeId", signature: "(Hhandle;)I", handler: base_type },
    Native { name: "GetHandleBaseTypeName", signature: "(Hhandle;)S", handler: base_type_name },
    Native { name: "GroupGetCount", signature: "(Hgroup;)I", handler: super::reforged::group_size },
    Native { name: "GroupGetUnitByIndex", signature: "(Hgroup;I)Hunit;", handler: super::reforged::group_unit_at },
    Native { name: "GroupAddGroupEx", signature: "(Hgroup;Hgroup;)I", handler: super::reforged::add_group },
    Native { name: "GroupRemoveGroupEx", signature: "(Hgroup;Hgroup;)I", handler: super::reforged::remove_group },
    Native { name: "GroupContainsUnit", signature: "(Hgroup;Hunit;)B", handler: has_unit },
    Native { name: "GroupForEachUnit", signature: "(Hgroup;)Hunit;", handler: for_each_unit },
    Native { name: "IsUnitAlive", signature: "(Hunit;)B", handler: alive },
    Native { name: "IsUnitDead", signature: "(Hunit;)B", handler: dead },
    Native { name: "IsUnitHero", signature: "(Hunit;)B", handler: hero },
    Native { name: "GetUnitCurrentLife", signature: "(Hunit;)R", handler: life::<UNIT> },
    Native { name: "SetUnitCurrentLife", signature: "(Hunit;R)V", handler: set_life::<UNIT> },
    Native { name: "GetUnitMaxLife", signature: "(Hunit;)R", handler: most::<{ reforged_units::LIFE }> },
    Native { name: "SetUnitMaxLife", signature: "(Hunit;R)V", handler: set_most::<{ reforged_units::LIFE }> },
    Native { name: "GetUnitCurrentMana", signature: "(Hunit;)R", handler: mana },
    Native { name: "SetUnitCurrentMana", signature: "(Hunit;R)V", handler: set_mana },
    Native { name: "GetUnitMaxMana", signature: "(Hunit;)R", handler: most::<{ reforged_units::MANA }> },
    Native { name: "SetUnitMaxMana", signature: "(Hunit;R)V", handler: set_most::<{ reforged_units::MANA }> },
    Native { name: "IsUnitFlyHeightEnabled", signature: "(Hunit;)B", handler: fly_height_on },
    Native { name: "SetUnitFlyHeightEnabled", signature: "(Hunit;B)V", handler: set_fly_height_on },
    Native { name: "SetUnitFacingInstant", signature: "(Hunit;R)V", handler: reforged_units::face_now },
    Native { name: "GetUnitSelected", signature: "(Hplayer;)Hunit;", handler: selected },
    Native { name: "GetItemLife", signature: "(Hitem;)R", handler: life::<ITEM> },
    Native { name: "SetItemLife", signature: "(Hitem;R)V", handler: set_life::<ITEM> },
    Native { name: "GetItemMaxLife", signature: "(Hitem;)R", handler: item_most },
    Native { name: "SetItemMaxLife", signature: "(Hitem;R)V", handler: set_item_most },
    Native { name: "GetTriggerItem", signature: "()Hitem;", handler: trigger_item },
    Native { name: "TimerIsPaused", signature: "(Htimer;)B", handler: paused },
    Native { name: "TimerIsPeriodic", signature: "(Htimer;)B", handler: periodic },
    Native { name: "TimerSetPeriodic", signature: "(Htimer;B)V", handler: set_periodic },
    Native { name: "TimerSetTimeout", signature: "(Htimer;R)V", handler: set_timeout },
    Native { name: "TimerSetRemaining", signature: "(Htimer;R)V", handler: set_remaining },
    Native { name: "TimerRestart", signature: "(Htimer;)V", handler: restart },
    Native { name: "RemoveSound", signature: "(Hsound;)V", handler: remove_sound },
];
