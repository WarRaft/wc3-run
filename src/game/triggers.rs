//! UjAPI's natives of triggers and timers (docs/ujapi.md): a trigger's
//! events, conditions, actions counted, its events removed, the event told
//! now, a timer's function.
//!
//! A trigger has its events in a list of its own: each an agent that hears
//! who it's of and tells the trigger. Ours that no agent of the game's tells
//! (`frame_events::never`) are in the same list, a game's event nothing fires:
//! whoever keeps them lets them go as they're removed (`gone`). The interface's
//! and the input's are in no list of the game's (`own_number`, `owned`).

use super::features::Native;
use super::frame_events;
use super::reforged_abilities::{agent, first, handle, id_of, rd, wr};
use super::{reforged_damage, reforged_input, reforged_orders, widget_events};
use crate::cpu::{Call, Cpu};
use crate::hook;
use std::sync::Mutex;

/// Game.dll's: a trigger by its handle; its lists' first nodes (a node: the
/// links, the next at +4, its agent at +8; the last's next is under 1).
const TRIGGER_OF: u32 = 0x6F3B_DEF0;
const EVENTS: u32 = 0x2C;
const CONDITIONS: u32 = 0x38;
const ACTIONS: u32 = 0x44;
const NEXT: u32 = 4;
const ITS: u32 = 8;
/// An agent's end (a method).
const M_END: u32 = 0x5C;
/// An event's node out of its list, its agent let go (thiscall), its memory
/// (stdcall: it, its type's name, -2, 0); all of them (thiscall: the trigger).
const NODE_OUT: u32 = 0x6F44_5D60;
const FREE: u32 = 0x6F6E_B558;
const NODE_NAME: u32 = 0x6FA7_F8F8;
const CLEAR_EVENTS: u32 = 0x6F44_7940;
const CLEAR_CONDITIONS: u32 = 0x6F44_7AD0;
const CLEAR_ACTIONS: u32 = 0x6F44_7D30;
/// An agent of a handle (thiscall: the script's state; the handle).
const SCRIPT_OF: u32 = 0x6F3A_8060;
const GAME: u32 = 0x6FAB_65F4;
const OF_HANDLE: u32 = 0x6F42_8050;
/// The numbers events are kept by are over this; the events' classes: the
/// game's, a player's (of a unit's too), a unit's have theirs, the rest is of one each (its table, the number).
const IDS: u32 = 0x8_0200;
const V_GAME: u32 = 0x6F94_FE04;
const V_PLAYER: u32 = 0x6F94_FE84;
const V_UNIT: u32 = 0x6F95_0384;
const V_CHAT: u32 = 0x6F95_0104;
const CHAT: u32 = 16;
const KINDS: &[(u32, u32)] = &[(0x6F94_FF84, 89), (0x6F95_0184, 11), (0x6F95_0204, 4), (0x6F95_0404, 59), (0x6F95_0714, 3)];
/// A region's: entered (5) or left (6), by what the trigger hears it tell.
const V_REGION: u32 = 0x6F95_081C;
const OBSERVER_HAS: u32 = 0x6F62_A580;
const ENTERED: u32 = IDS + 5;
/// What tells the trigger of each class (thiscall: the event; what's told).
const TELL: &[u32] = &[
    0x6F43_6C40, 0x6F43_70D0, 0x6F43_7570, 0x6F43_B670, 0x6F43_BA20, 0x6F43_BC30, 0x6F43_9C70, 0x6F43_BD40, 0x6F43_C030, 0x6F43_5AF0, 0x6F43_C200, 0x6F43_CC60, 0x6F43_5820,
    0x6F43_6760, 0x6F43_6A00, 0x6F43_B4F0,
];
/// `GetTriggeringTrigger`, `GetTriggerEventId` (cdecl).
const N_TRIGGER: u32 = 0x6F3B_B2A0;
const N_EVENT_ID: u32 = 0x6F3B_B2C0;
/// A timer by its handle; what runs its function, the function in it.
const TIMER_OF: u32 = 0x6F3B_D710;
const T_RUNS: u32 = 0x40;
const R_CODE: u32 = 0x24;

fn trigger(c: &mut Call) -> Option<u32> {
    first(c, TRIGGER_OF)
}

/// The nodes of a trigger's list.
fn nodes(t: u32, list: u32) -> Vec<u32> {
    std::iter::successors(Some(rd(t + list)), |n| Some(rd(n + NEXT))).take_while(|n| (*n as i32) > 0 && n & 1 == 0).collect()
}

/// A trigger's actions, with their agents' ids.
pub(super) fn actions(t: u32) -> Vec<(u32, (u32, u32))> {
    nodes(t, ACTIONS).into_iter().map(|n| rd(n + ITS)).filter(|a| *a != 0).map(|a| (a, id_of(a))).collect()
}

fn count(c: &mut Call, list: u32) -> u64 {
    trigger(c).map_or(0, |t| nodes(t, list).len()) as u64
}

/// A number for an event the player's own (of the interface, the input), no
/// handle of the game's: below any, so registered for one player alone it
/// shifts none of all's.
pub(super) fn own_number() -> u32 {
    let all: std::collections::HashSet<u32> = frame_events::owned().into_iter().chain(reforged_input::owned()).map(|e| e.1).collect();
    (1..0x10_0000).find(|n| !all.contains(n)).unwrap_or(0)
}

/// Those of a trigger (its agent's id).
fn owned(agent: (u32, u32)) -> Vec<u32> {
    frame_events::owned().into_iter().chain(reforged_input::owned()).filter(|e| e.0 == agent).map(|e| e.1).collect()
}

fn count_events(c: &mut Call) -> u64 {
    count(c, EVENTS) + trigger(c).map_or(0, |t| owned(id_of(t)).len()) as u64
}

fn clear_events(cpu: &mut dyn Cpu, t: u32) {
    gone(&owned(id_of(t)));
    let all: Vec<u32> = nodes(t, EVENTS).into_iter().map(|n| rd(n + ITS)).filter(|e| *e != 0).collect();
    let handles: Vec<u32> = all.into_iter().map(|e| handle(cpu, e) as u32).collect();
    gone(&handles);
    hook::call_fast(cpu, CLEAR_EVENTS, t, 0, &[]);
}

/// Ours of these events' handles are no more told.
fn gone(events: &[u32]) {
    frame_events::gone(events);
    reforged_input::gone(events);
    reforged_orders::gone(events);
    widget_events::gone(events);
}

/// The event of a handle, if it's one of the trigger's: its node too.
fn node_of(cpu: &mut dyn Cpu, t: u32, event: u32) -> Option<u32> {
    if event == 0 {
        return None;
    }
    let state = hook::call_fast(cpu, SCRIPT_OF, rd(GAME), 0, &[]);
    let e = hook::call_fast(cpu, OF_HANDLE, state, 0, &[event]);
    nodes(t, EVENTS).into_iter().find(|n| e != 0 && rd(n + ITS) == e)
}

/// An event out of its trigger's, no more told, as the game itself does with
/// all of them.
fn remove(cpu: &mut dyn Cpu, node: u32) {
    let e = rd(node + ITS);
    if e != 0 {
        let h = handle(cpu, e) as u32;
        gone(&[h]);
        if agent(cpu, id_of(e)).is_some() {
            hook::call_fast(cpu, rd(rd(e) + M_END), e, 0, &[]);
        }
    }
    hook::call_fast(cpu, NODE_OUT, node, 0, &[]);
    hook::call_regs(cpu, FREE, hook::Regs32::default(), &[node, NODE_NAME, -2i32 as u32, 0]);
}

fn remove_event(c: &mut Call) -> u64 {
    let event = c.arg(1);
    // (A player's own: no agent, in no list of the game's.)
    if let Some(t) = trigger(c)
        && owned(id_of(t)).contains(&event)
    {
        gone(&[event]);
        return 0;
    }
    if let Some(n) = trigger(c).and_then(|t| node_of(c.cpu, t, event)) {
        remove(c.cpu, n);
    }
    0
}

/// The event's number for the script, if it has one: what it's kept by, its
/// class's. Ours have their own.
fn id_of_event(cpu: &mut dyn Cpu, e: u32) -> Option<u32> {
    let h = handle(cpu, e) as u32;
    if let Some(n) = widget_events::number_of(h) {
        return Some(n);
    }
    if let Some(n) = reforged_input::number_of(h) {
        return Some(n);
    }
    let kept = |at: u32| Some(rd(e + at)).filter(|n| (IDS..IDS + 0x1000).contains(n)).map(|n| reforged_damage::number_for_script(n - IDS));
    match rd(e) {
        V_GAME => kept(0x30),
        // (Kept as 96, EVENT_PLAYER_CHAT for the script.)
        V_CHAT => Some(CHAT),
        V_PLAYER | V_UNIT => kept(0x34),
        V_REGION => Some(if hook::call_fast(cpu, OBSERVER_HAS, e, 0, &[ENTERED]) != 0 { 5 } else { 6 }),
        v => KINDS.iter().find(|k| k.0 == v).map(|k| k.1),
    }
}

fn remove_event_id(c: &mut Call) -> u64 {
    let [_, id, all, ..] = c.args();
    let Some(t) = trigger(c) else { return 0 };
    for e in owned(id_of(t)) {
        if reforged_input::number_of(e) == Some(id) {
            gone(&[e]);
            if all == 0 {
                return 0;
            }
        }
    }
    for n in nodes(t, EVENTS) {
        let e = rd(n + ITS);
        if e != 0 && id_of_event(c.cpu, e) == Some(id) {
            remove(c.cpu, n);
            if all == 0 {
                break;
            }
        }
    }
    0
}

/// The events told now, their handles (ours) or themselves: the last in the
/// one before's action.
static NOW: Mutex<Vec<Told>> = Mutex::new(Vec::new());

#[derive(Clone, Copy)]
enum Told {
    Its(u32),
    Ours(u32),
}

/// Ours told: `f` runs its trigger.
pub(super) fn during<R>(event: u32, f: impl FnOnce() -> R) -> R {
    within(Told::Ours(event), f)
}

fn within<R>(told: Told, f: impl FnOnce() -> R) -> R {
    NOW.lock().unwrap().push(told);
    let r = f();
    NOW.lock().unwrap().pop();
    r
}

/// The event the trigger that runs is told. What tells of a timer tells the
/// trigger itself, and after a wait nothing's told any more: then the only
/// one it has of that number.
fn event(c: &mut Call) -> u64 {
    let now = c.cpu.call(N_TRIGGER, &[]);
    let t = if now == 0 { 0 } else { hook::call_fast(c.cpu, TRIGGER_OF, now, 0, &[]) };
    if t == 0 {
        return 0;
    }
    let all: Vec<u32> = nodes(t, EVENTS).into_iter().map(|n| rd(n + ITS)).filter(|e| *e != 0).collect();
    let told = NOW.lock().unwrap().last().copied();
    match told {
        Some(Told::Its(e)) if all.contains(&e) => return handle(c.cpu, e),
        Some(Told::Ours(h)) if owned(id_of(t)).contains(&h) => return h as u64,
        Some(Told::Ours(h)) if all.iter().any(|e| handle(c.cpu, *e) as u32 == h) => return h as u64,
        _ => {}
    }
    let id = c.cpu.call(N_EVENT_ID, &[]);
    let mut of: Vec<u32> = all;
    of.retain(|e| id_of_event(c.cpu, *e) == Some(id));
    let mine: Vec<u32> = owned(id_of(t)).into_iter().filter(|e| reforged_input::number_of(*e) == Some(id)).collect();
    match (&of[..], &mine[..]) {
        ([e], []) => handle(c.cpu, *e),
        ([], [e]) => *e as u64,
        _ => 0,
    }
}

/// Before the natives': who tells a trigger of each.
pub fn install(cpu: &mut dyn Cpu) {
    for at in TELL {
        match super::buffs::before(cpu, *at, 4, |c, original| {
            let (e, edx, what) = (c.ecx, c.edx, c.arg(0));
            within(Told::Its(e), || hook::call_fast(c.cpu, original, e, edx, &[what])) as u64
        }) {
            Ok(s) => hook::set_switch(&s, true),
            Err(e) => log::error!("triggers: an event's {at:#x}: {e}"),
        }
    }
}

pub fn forget() {
    NOW.lock().unwrap().clear();
}

/// The function of a timer's, as the game gives a `code` to a native.
fn callback(c: &mut Call) -> u64 {
    first(c, TIMER_OF).map(|t| rd(t + T_RUNS)).filter(|r| *r != 0).map_or(0, |r| rd(r + R_CODE)) as u64
}

/// Of a timer never started nothing: there's none to change.
fn set_callback(c: &mut Call) -> u64 {
    let code = c.arg(1);
    if let Some(r) = first(c, TIMER_OF).map(|t| rd(t + T_RUNS)).filter(|r| *r != 0) {
        wr(r + R_CODE, code);
    }
    0
}

fn clear(c: &mut Call, all: bool) -> u64 {
    if let Some(t) = trigger(c) {
        clear_events(c.cpu, t);
        if all {
            hook::call_fast(c.cpu, CLEAR_ACTIONS, t, 0, &[]);
            hook::call_fast(c.cpu, CLEAR_CONDITIONS, t, 0, &[]);
        }
    }
    0
}

pub const NATIVES: &[Native] = &[
    Native { name: "TriggerCountEvents", signature: "(Htrigger;)I", handler: count_events },
    Native { name: "TriggerCountConditions", signature: "(Htrigger;)I", handler: |c| count(c, CONDITIONS) },
    Native { name: "TriggerCountActions", signature: "(Htrigger;)I", handler: |c| count(c, ACTIONS) },
    Native { name: "GetTriggerEvent", signature: "()Hevent;", handler: event },
    Native { name: "TriggerRemoveEventId", signature: "(Htrigger;Heventid;B)V", handler: remove_event_id },
    Native { name: "TriggerRemoveEvent", signature: "(Htrigger;Hevent;)V", handler: remove_event },
    Native { name: "TriggerClearEvents", signature: "(Htrigger;)V", handler: |c| clear(c, false) },
    Native { name: "TriggerClear", signature: "(Htrigger;)V", handler: |c| clear(c, true) },
    // (UjAPI's guard against hacks: there's none here, a map is in its sandbox.)
    Native { name: "GetTriggerHackId", signature: "()I", handler: |_| 0 },
    Native { name: "GetTriggerHackType", signature: "()I", handler: |_| 0 },
    Native { name: "GetTriggerHackLine", signature: "()I", handler: |_| 0 },
    Native { name: "TimerGetCallback", signature: "(Htimer;)C", handler: callback },
    Native { name: "TimerSetCallback", signature: "(Htimer;C)V", handler: set_callback },
];
