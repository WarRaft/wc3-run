//! UjAPI's events of widgets (docs/ujapi.md): any's or one's damage, before
//! it's taken and as it is (`reforged_damage` tells it, a unit's; an item's
//! and a destructable's, which have no armour, here), for
//! `TriggerRegisterGameEvent` and `TriggerRegisterWidgetEvent`.
//!
//! `EVENT_GAME_WIDGET_DEATH`: any widget's death, a
//! unit's, an item's, a destructable's, told to the triggers
//! `TriggerRegisterGameEvent` has registered for it. `GetTriggerWidget` it;
//! of a unit `GetTriggerUnit`, `GetDyingUnit`, `GetKillingUnit` and
//! `GetTriggerPlayer`, its owner, too. A unit's is told with the game's own
//! events of its death, the others' where the game tells
//! `TriggerRegisterDeathEvent`'s.
//!
//! A player's event of ours is kept with them too (`player_ways` tells it).

use super::frame_events;
use super::features::Native;
use super::handlelists::{self as lists, UNIT};
use super::reforged_abilities::id_of;
use crate::cpu::{Call, Cpu};
use crate::hook;
use jass_vm::vm::saved;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const WIDGET_DEATH: u32 = 807;
/// A widget's, any's damaging, damaged.
const DAMAGING: [u32; 2] = [400, 805];
const DAMAGED: [u32; 2] = [401, 806];
/// EVENT_GAME_HACK_DETECTED: registered, never told (nothing looks for one).
const HACK: u32 = 850;
/// EVENT_WIDGET_DEATH, the game's own: its native.
const OWN_DEATH: u32 = 89;
const REGISTER_DEATH: u32 = 0x6F3D_22C0;
/// A widget by its handle (fastcall); its damage taken, a unit's excepted
/// (thiscall: how much of it was (a real's place), the record, two more).
const WIDGET_OF: u32 = 0x6F3B_E5B0;
const TAKE: u32 = 0x6F2A_E8D0;
/// Any widget.
const ANY: (u32, u32) = (u32::MAX, u32::MAX);

/// The game's: `TriggerRegisterGameEvent`, `GetDyingUnit`, `GetKillingUnit`,
/// `GetTriggerEventId` (cdecl).
const REGISTER: u32 = 0x6F3D_1960;
const DYING: u32 = 0x6F3B_B410;
const KILLING: u32 = 0x6F3C_23F0;
const EVENT_ID: u32 = 0x6F3B_B2C0;
/// A widget's death told (fastcall: it); a unit's, with its killer
/// (thiscall: it; the killer, 0 none).
const WIDGET_DIES: u32 = 0x6F2A_D4D0;
const UNIT_DIES: u32 = 0x6F29_7520;
const OWNER: u32 = 0x6F28_34E0;
/// What the innermost event answers, a handle (thiscall: the script's
/// state; which), the state (fastcall: the game, 0x6FAB65F4's).
const RESPONSE: u32 = 0x6F42_80B0;
const GAME: u32 = 0x6FAB_65F4;
const SCRIPT_OF: u32 = 0x6F3A_8060;
/// Which: the unit, the widget; the event's own data, the killer here.
const R_UNIT: u32 = 0;
const R_WIDGET: u32 = 1;
const R_KILLER: u32 = 5;

/// A trigger registered: the handle, its agent's id, the event's handle and
/// number, whose (the widget's id).
#[derive(Clone, Copy, PartialEq)]
struct One {
    trigger: u32,
    agent: (u32, u32),
    event: u32,
    number: u32,
    of: (u32, u32),
}

static REGISTERED: Mutex<Vec<One>> = Mutex::new(Vec::new());
/// On while there's one: the deaths, the natives that answer of them.
static HOOKS: OnceLock<Vec<hook::Switch>> = OnceLock::new();
/// On while there's one of a damage.
static TAKES: OnceLock<hook::Switch> = OnceLock::new();

/// The hooks on for what the map has.
fn switch() {
    let (deaths, damages) = {
        let all = REGISTERED.lock().unwrap();
        (all.iter().any(|r| r.number == WIDGET_DEATH), all.iter().any(|r| of_damage(r.number)))
    };
    for s in HOOKS.get().into_iter().flatten() {
        hook::set_switch(s, deaths);
    }
    if let Some(s) = TAKES.get() {
        hook::set_switch(s, damages);
    }
    super::reforged_damage::hear_widgets(damages);
}

pub fn install(cpu: &mut dyn Cpu) {
    if let Err(e) = hooks(cpu) {
        log::error!("deaths: their event: {e}");
    }
}

fn hooks(cpu: &mut dyn Cpu) -> std::io::Result<()> {
    fn at(cpu: &mut dyn Cpu, at: u32, pop: u16, on: bool, f: fn(&mut Call, u32) -> u64) -> std::io::Result<hook::Switch> {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let s = hook::switchable(cpu, at, pop, Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed))), on)?;
        original.store(s.original, Ordering::Relaxed);
        Ok(s)
    }
    at(cpu, REGISTER, 0, true, register)?;
    _ = TAKES.set(at(cpu, TAKE, 16, false, taken)?);
    let all = vec![
        at(cpu, WIDGET_DIES, 0, false, |c, original| {
            let widget = c.ecx;
            let r = hook::call_fast(c.cpu, original, widget, c.edx, &[]) as u64;
            if !lists::is_a(c.cpu, widget, UNIT) {
                tell(c.cpu, widget, 0, 0);
            }
            r
        })?,
        at(cpu, UNIT_DIES, 4, false, |c, original| {
            let (unit, killer) = (c.ecx, c.arg(0));
            let r = hook::call_fast(c.cpu, original, unit, c.edx, &[killer]) as u64;
            tell(c.cpu, unit, unit, killer);
            r
        })?,
        at(cpu, DYING, 0, false, |c, original| answer(c, original, R_UNIT))?,
        at(cpu, KILLING, 0, false, |c, original| answer(c, original, R_KILLER))?,
    ];
    _ = HOOKS.set(all);
    Ok(())
}

fn answer(c: &mut Call, original: u32, which: u32) -> u64 {
    if c.cpu.call(EVENT_ID, &[]) != WIDGET_DEATH {
        return c.cpu.call(original, &[]) as u64;
    }
    let state = hook::call_fast(c.cpu, SCRIPT_OF, unsafe { crate::mem::read_u32(GAME) }, 0, &[]);
    hook::call_fast(c.cpu, RESPONSE, state, 0, &[which]) as u64
}

fn register(c: &mut Call, original: u32) -> u64 {
    let [trigger, event, ..] = c.args();
    if ![WIDGET_DEATH, DAMAGING[1], DAMAGED[1], HACK].contains(&event) {
        return c.cpu.call(original, &[trigger, event]) as u64;
    }
    add(c.cpu, trigger, event, ANY)
}

fn add(cpu: &mut dyn Cpu, trigger: u32, number: u32, of: (u32, u32)) -> u64 {
    let Some(agent) = frame_events::agent(cpu, trigger) else { return 0 };
    let event = frame_events::never(cpu, trigger);
    if event != 0 {
        REGISTERED.lock().unwrap().push(One { trigger, agent, event, number, of });
        switch();
    }
    event as u64
}

/// `TriggerRegisterWidgetEvent`.
fn register_widget(c: &mut Call) -> u64 {
    let [trigger, widget, event, ..] = c.args();
    if event == OWN_DEATH {
        return c.cpu.call(REGISTER_DEATH, &[trigger, widget]) as u64;
    }
    if event != DAMAGING[0] && event != DAMAGED[0] {
        return 0;
    }
    match hook::call_fast(c.cpu, WIDGET_OF, widget, 0, &[]) {
        0 => 0,
        w => add(c.cpu, trigger, event, id_of(w)),
    }
}

/// A player's: whose, in place of a widget's id.
fn of_player(player: u32) -> (u32, u32) {
    (u32::MAX, player)
}

pub(super) fn add_player(cpu: &mut dyn Cpu, trigger: u32, number: u32, player: u32) -> u64 {
    add(cpu, trigger, number, of_player(player))
}

/// Whether there's a trigger for a player's event.
pub(super) fn heard(number: u32, player: u32) -> bool {
    REGISTERED.lock().unwrap().iter().any(|r| r.number == number && r.of == of_player(player))
}

/// A player's event told, with its number for the game and what it has as the
/// game's responses.
pub(super) fn tell_player(cpu: &mut dyn Cpu, number: u32, player: u32, responses: &[(u32, u32)]) {
    each(cpu, |r| r.number == number && r.of == of_player(player), |cpu, r| {
        frame_events::run(cpu, player, r.trigger, &[], responses);
    });
}

/// Each trigger registered that's asked for, if it's still there.
fn each(cpu: &mut dyn Cpu, hears: impl Fn(&One) -> bool, run: impl Fn(&mut dyn Cpu, &One)) {
    let all: Vec<One> = REGISTERED.lock().unwrap().iter().filter(|r| hears(r)).copied().collect();
    for r in all {
        // One before may have destroyed it.
        if frame_events::agent(cpu, r.trigger) != Some(r.agent) {
            REGISTERED.lock().unwrap().retain(|x| *x != r);
            continue;
        }
        // (Or taken this event from it.)
        if !REGISTERED.lock().unwrap().contains(&r) {
            continue;
        }
        super::triggers::during(r.event, || run(cpu, &r));
    }
}

/// The triggers run (`unit`: the widget, if it's one).
fn tell(cpu: &mut dyn Cpu, widget: u32, unit: u32, killer: u32) {
    tell_of(cpu, &[WIDGET_DEATH], widget, unit, killer);
}

/// Those of `numbers` run.
fn tell_of(cpu: &mut dyn Cpu, numbers: &[u32], widget: u32, unit: u32, killer: u32) {
    let id = id_of(widget);
    let hears = |r: &One| numbers.contains(&r.number) && (r.of == ANY || r.of == id);
    if !REGISTERED.lock().unwrap().iter().any(hears) {
        return;
    }
    for &o in &[widget, killer] {
        super::reforged_damage::keep(o);
    }
    each(cpu, hears, |cpu, r| {
        let owner = if unit == 0 { 0 } else { hook::call_fast(cpu, OWNER, unit, 0, &[]) };
        let of = [(frame_events::TRIGGER_PLAYER, owner), (R_UNIT, unit), (R_WIDGET, widget), (R_KILLER, killer)];
        // (No killer is said: else it's an event's around this one.)
        let numbers = [(frame_events::TRIGGER_EVENT_ID, r.number), (R_KILLER, 0)];
        frame_events::run_of(cpu, r.trigger, &of, if killer == 0 { &numbers } else { &numbers[..1] });
    });
    for o in [widget, killer] {
        super::reforged_damage::let_go(cpu, o);
    }
}

/// Whether a number is a damage's of these; one before it's taken.
pub(super) fn of_damage(number: u32) -> bool {
    DAMAGING.contains(&number) || DAMAGED.contains(&number)
}

pub(super) fn before_damage(number: u32) -> bool {
    DAMAGING.contains(&number)
}

/// A widget's damage told, before it's taken or as it is (what's said of it
/// is `reforged_damage`'s).
pub(super) fn damage(cpu: &mut dyn Cpu, before: bool, widget: u32, source: u32) {
    let unit = if lists::is_a(cpu, widget, UNIT) { widget } else { 0 };
    tell_of(cpu, if before { &DAMAGING } else { &DAMAGED }, widget, unit, source);
}

/// An item's, a destructable's: nothing's between the two.
fn taken(c: &mut Call, original: u32) -> u64 {
    let widget = c.ecx;
    let [out, record, a, b, ..] = c.args();
    super::reforged_damage::keep(widget);
    super::reforged_damage::widget_taken(c.cpu, widget, record);
    let r = hook::call_fast(c.cpu, original, widget, 0, &[out, record, a, b]);
    super::reforged_damage::let_go(c.cpu, widget);
    r as u64
}

pub const NATIVES: &[Native] = &[
    Native { name: "TriggerRegisterWidgetEvent", signature: "(Htrigger;Hwidget;Hwidgetevent;)Hevent;", handler: register_widget },
];

/// An event's number (its handle's), if it's one of these.
pub(super) fn number_of(event: u32) -> Option<u32> {
    REGISTERED.lock().unwrap().iter().find(|r| r.event == event).map(|r| r.number)
}

/// Of those of its events (their handles, `never`'s) nothing's told any more.
pub(super) fn gone(events: &[u32]) {
    REGISTERED.lock().unwrap().retain(|r| !events.contains(&r.event));
    switch();
}

pub fn forget() {
    REGISTERED.lock().unwrap().clear();
    switch();
}

pub fn save(w: &mut Vec<u8>) {
    let all = REGISTERED.lock().unwrap();
    saved::u32(w, all.len() as u32);
    for r in all.iter() {
        [r.trigger, r.agent.0, r.agent.1, r.event, r.number, r.of.0, r.of.1].iter().for_each(|x| saved::u32(w, *x));
    }
}

/// `whole`: with the events' handles, of damages too (since a save's version
/// 24).
pub fn load(r: &mut saved::Reader, whole: bool) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let (trigger, agent) = (r.u32()?, (r.u32()?, r.u32()?));
        let (event, number, of) = if whole { (r.u32()?, r.u32()?, (r.u32()?, r.u32()?)) } else { (0, WIDGET_DEATH, ANY) };
        REGISTERED.lock().unwrap().push(One { trigger, agent, event, number, of });
    }
    switch();
    Ok(())
}
