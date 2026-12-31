//! UjAPI's `EVENT_GAME_WIDGET_DEATH` (docs/ujapi.md): any widget's death, a
//! unit's, an item's, a destructable's, told to the triggers
//! `TriggerRegisterGameEvent` has registered for it. `GetTriggerWidget` it;
//! of a unit `GetTriggerUnit`, `GetDyingUnit`, `GetKillingUnit` and
//! `GetTriggerPlayer`, its owner, too. A unit's is told with the game's own
//! events of its death, the others' where the game tells
//! `TriggerRegisterDeathEvent`'s.

use super::frame_events;
use super::handlelists::{self as lists, UNIT};
use crate::cpu::{Call, Cpu};
use crate::hook;
use jass_vm::vm::saved;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const WIDGET_DEATH: u32 = 807;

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

/// The triggers registered: the handle, its agent's id.
static REGISTERED: Mutex<Vec<(u32, (u32, u32))>> = Mutex::new(Vec::new());
/// On while there's one: the deaths, the natives that answer of them.
static HOOKS: OnceLock<Vec<hook::Switch>> = OnceLock::new();

fn switch(on: bool) {
    for s in HOOKS.get().into_iter().flatten() {
        hook::set_switch(s, on);
    }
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
    if event != WIDGET_DEATH {
        return c.cpu.call(original, &[trigger, event]) as u64;
    }
    let Some(agent) = frame_events::agent(c.cpu, trigger) else { return 0 };
    let e = frame_events::never(c.cpu, trigger);
    if e != 0 {
        REGISTERED.lock().unwrap().push((trigger, agent));
        switch(true);
    }
    e as u64
}

/// The triggers run (`unit`: the widget, if it's one).
fn tell(cpu: &mut dyn Cpu, widget: u32, unit: u32, killer: u32) {
    let all = REGISTERED.lock().unwrap().clone();
    if all.is_empty() {
        return;
    }
    for &o in &[widget, killer] {
        super::reforged_damage::keep(o);
    }
    for r in all {
        // One before may have destroyed it.
        if frame_events::agent(cpu, r.0) != Some(r.1) {
            REGISTERED.lock().unwrap().retain(|x| *x != r);
            continue;
        }
        let owner = if unit == 0 { 0 } else { hook::call_fast(cpu, OWNER, unit, 0, &[]) };
        let of = [(frame_events::TRIGGER_PLAYER, owner), (R_UNIT, unit), (R_WIDGET, widget), (R_KILLER, killer)];
        // (No killer is said: else it's an event's around this one.)
        let numbers = [(frame_events::TRIGGER_EVENT_ID, WIDGET_DEATH), (R_KILLER, 0)];
        frame_events::run_of(cpu, r.0, &of, if killer == 0 { &numbers } else { &numbers[..1] });
    }
    for o in [widget, killer] {
        super::reforged_damage::let_go(cpu, o);
    }
}

pub fn forget() {
    REGISTERED.lock().unwrap().clear();
    switch(false);
}

pub fn save(w: &mut Vec<u8>) {
    let all = REGISTERED.lock().unwrap();
    saved::u32(w, all.len() as u32);
    for (trigger, agent) in all.iter() {
        [*trigger, agent.0, agent.1].iter().for_each(|x| saved::u32(w, *x));
    }
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let one = (r.u32()?, (r.u32()?, r.u32()?));
        REGISTERED.lock().unwrap().push(one);
    }
    switch(!REGISTERED.lock().unwrap().is_empty());
    Ok(())
}
