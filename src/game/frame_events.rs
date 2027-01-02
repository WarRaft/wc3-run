//! The frames' events for a map's script (Reforged's
//! `BlzTriggerRegisterFrameEvent`, `BlzGetTriggerFrame` ...): a player's
//! click on a frame, its trigger run.
//!
//! - Heard: the game's frames tell theirs to whom asked (CObserver: a
//!   frame's vtable +0x08, the event, the number it's told by, a listener;
//!   the listener's vtable +0x0C given the event, the frame at its +0x0C).
//!   The listener is ours, an object of the guest's with a vtable of
//!   thunks. A CSimpleButton has one listener for its click (+0x124) and
//!   one for the mouse over it (+0x12C): ours put there, the game's own
//!   told after.
//! - **The player's own**: nothing sent, the triggers run at the end of the
//!   picture (`frame`) in this game alone. The interface is the player's
//!   side; what follows of it for the game goes to all by the script, its one
//!   way there (`BlzSendSyncData`): the deed, not every move to it. Reforged
//!   sends them all. A replay has its viewer's.
//! - Run: each trigger registered for the frame (by its number, `frames`) and
//!   the event, if it's on and its conditions hold; `GetTriggerPlayer` the
//!   player.
//!
//! What's registered is the map's, kept by `frames` (its save, its UI made
//! again). The event the native returns is a number of ours, no handle of the
//! game's (`triggers::own_number`): registered for one player alone, it shifts
//! none of all's.
//!
//! The commands our natives send (`send_as`) are as the game's
//! SyncStoredInteger of a value there isn't (CNetCommandSyncClearInteger,
//! 0x70: three strings), so in the turns of every player's game, replays and
//! all; the original game, with no cache of the name, does nothing at it.

use crate::cpu::{Call, Cpu, Handler};
use crate::game::{equipment_panel, frames, reforged_input, reforged_orders};
use crate::{hook, mem};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// Reforged's numbers (jvm.j's `FRAMEEVENT_*`).
const CLICK: u32 = 1;
const ENTER: u32 = 2;
const LEAVE: u32 = 3;
const UP: u32 = 4;
const DOWN: u32 = 5;
const WHEEL: u32 = 6;
const CHECKED: u32 = 7;
const UNCHECKED: u32 = 8;
const TEXT_CHANGED: u32 = 9;
const ITEM_CHANGED: u32 = 10;
const VALUE_CHANGED: u32 = 13;
const CANCEL: u32 = 14;
const ACCEPT: u32 = 15;
const TEXT_ENTER: u32 = 16;
/// UjAPI's: a check box checked or not, a control let go, dragged.
const CHECK_CHANGED: u32 = 17;
const RELEASE: u32 = 18;
const DRAG: u32 = 19;

/// The game's event for one of ours (None: it has none). Its 0x4009006A
/// comes with a single click too: the game tells no double click. A release
/// is told only with the control's style 4.
fn game_event(event: u32) -> Option<u32> {
    Some(match event {
        CLICK => 0x4009_0064,
        UP | RELEASE => 0x4009_0065,
        DRAG => 0x4009_0067,
        // Over it (+0x10: 1) and away (0).
        ENTER | LEAVE => 0x4009_0066,
        WHEEL => 0x4009_006B,
        TEXT_ENTER => 0x400B_0064,
        TEXT_CHANGED => 0x400B_0065,
        CHECKED | UNCHECKED | CHECK_CHANGED => 0x400C_0064,
        VALUE_CHANGED => 0x4010_0064,
        CANCEL => 0x4012_0064,
        ACCEPT => 0x4012_0065,
        ITEM_CHANGED => 0x4013_0064,
        _ => return None,
    })
}

/// A simple button's, told to our listener by these (its id at the event's
/// +0x08; ours alone use them).
const SIMPLE_CLICK: u32 = 0x7763_0001;
const SIMPLE_ENTER: u32 = 0x7763_0002;
const SIMPLE_LEAVE: u32 = 0x7763_0003;

/// CSimpleButton's listeners: its click's and its number; the mouse's and
/// its two (over, away).
const SIMPLE_CLICK_TO: u32 = 0x124;
const SIMPLE_MOUSE_TO: u32 = 0x12C;

/// CFrame's mouse press (its vtable's +0x38), a CControl's another.
const FRAME_PRESS: u32 = 0x6F5F_AE00;
/// CControl's and CSimpleButton's press (thiscall: the mouse's event, its
/// button at +0x14; whether taken): no event of the game's own.
const PRESSES: [(u32, bool); 2] = [(0x6F60_23B0, true), (0x6F60_3300, false)];
/// CControl's style (thiscall, its bits added): 4 tells a release.
const CONTROL_STYLE: u32 = 0x6F60_1D60;
/// CControl's state (thiscall, a bit: 0x20 checked).
const CONTROL_STATE: u32 = 0x6F60_1E40;
/// CControl's click told (thiscall, the mouse's button).
const CONTROL_CLICKED: u32 = 0x6F60_1F20;
/// CEditBox's text; CPopupMenu's menu; CMenu's items (a count, theirs).
const EDIT_TEXT: u32 = 0x1E4;
const POPUP_MENU: u32 = 0x1EC;
const MENU_ITEMS: u32 = 0x1F0;

/// The sync command sent (fastcall: a cache's name, a mission's; a key's),
/// done (fastcall: EDX the command; pops 12).
const SEND: u32 = 0x6F43_FEF0;
const DONE: u32 = 0x6F53_C510;
/// The command's player (a byte) and strings.
const COMMAND_PLAYER: u32 = 0x15;
const COMMAND_NAMES: [u32; 3] = [0x18, 0x118, 0x218];

/// The game's natives (cdecl).
const TRIGGER_REGISTER_GAME_EVENT: u32 = 0x6F3D_1960;
const IS_TRIGGER_ENABLED: u32 = 0x6F3C_1C80;
const TRIGGER_EVALUATE: u32 = 0x6F3C_3F80;
const TRIGGER_EXECUTE: u32 = 0x6F3C_3F40;
const PLAYER: u32 = 0x6F3B_BB30;
/// A game event nothing fires (EVENT_GAME_TIMER_EXPIRED: a timer's own is
/// the timer's, not the game's).
const NEVER: u32 = 4;
/// The trigger of a handle, the player (fastcall; 0 none).
const TRIGGER_OF: u32 = 0x6F3B_DEF0;
const PLAYER_OF: u32 = 0x6F3B_D4D0;
/// The script's state (fastcall on the game's, 0x6FAB65F4's), an event
/// response pushed (thiscall: which, its agent, 0) and popped (which, 1).
const GAME: u32 = 0x6FAB_65F4;
/// The number of this machine's player, in the game's.
const LOCAL_PLAYER: u32 = 0x28;
const SCRIPT_OF: u32 = 0x6F3A_8060;
const PUSH_RESPONSE: u32 = 0x6F43_0DB0;
const POP_RESPONSE: u32 = 0x6F42_DEE0;
pub const TRIGGER_PLAYER: u32 = 3;
/// `GetTriggeringTrigger`'s.
const TRIGGERING: u32 = 2;
/// How many times a trigger has run (two counts); an action's function run
/// (thiscall: where its thread is kept, 0 none; 0; its execution, 0 none):
/// 3 it waits; a thread's end (fastcall).
const RUNS: u32 = 0x58;
const ACTION_RUN: u32 = 0x6F44_5800;
const SLEPT: u32 = 3;
const THREAD_DESTROY: u32 = 0x6F45_3C50;
/// `GetTriggerEventId`'s number (not an agent) and its pushing (thiscall:
/// which, the number).
pub const TRIGGER_EVENT_ID: u32 = 6;
const PUSH_NUMBER: u32 = 0x6F42_A610;

/// A trigger registered: its handle and its agent's id (another trigger
/// got the handle after this one's destroyed: not it), the frame's number,
/// the event.
#[derive(Clone, Debug, PartialEq)]
struct Registered {
    trigger: u32,
    agent: (u32, u32),
    frame: u32,
    event: u32,
    /// What the script was given.
    its: u32,
}

/// The events since the last picture.
static OWN: Mutex<Vec<Event>> = Mutex::new(Vec::new());

static REGISTERED: Mutex<Vec<Registered>> = Mutex::new(Vec::new());

/// An event's data while its triggers run.
#[derive(Clone, Debug, Default, PartialEq)]
struct Event {
    frame: u32,
    event: u32,
    value: f32,
    /// The mouse's button (the game's bit; 0: none told).
    button: u32,
    /// What the mouse was over as a control was dragged, let go (its number,
    /// 0 none).
    target: u32,
    text: String,
}

/// The events whose triggers run now (one in another's: the last).
static NOW: Mutex<Vec<Event>> = Mutex::new(Vec::new());

/// The game's listeners of simple buttons ours stand for: the button and
/// its slot's (its click's, its mouse's) object and numbers.
static STOOD_FOR: Mutex<std::collections::BTreeMap<(u32, u32), (u32, u32, u32)>> = Mutex::new(std::collections::BTreeMap::new());

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

pub(super) fn cstr(at: u32) -> String {
    if at == 0 { String::new() } else { unsafe { mem::read_text(at) } }
}

/// The agent's id of a trigger (its handle); none: not one.
pub fn agent(cpu: &mut dyn Cpu, trigger: u32) -> Option<(u32, u32)> {
    if trigger == 0 {
        return None;
    }
    let t = hook::call_fast(cpu, TRIGGER_OF, trigger, 0, &[]);
    (t != 0).then(|| (rd(t + 0xC), rd(t + 0x10)))
}

/// Our listener (made once): any event told it looked up by its frame.
fn listener(cpu: &mut dyn Cpu) -> Option<u32> {
    static AT: AtomicU32 = AtomicU32::new(0);
    listener_of(cpu, &AT, told)
}

/// The game's listener's object (made once, kept at `at`) that tells `told`
/// of any event (ECX it, the stack the event).
pub(super) fn listener_of(cpu: &mut dyn Cpu, at: &AtomicU32, told: fn(&mut Call) -> u64) -> Option<u32> {
    let made = at.load(Ordering::Relaxed);
    if made != 0 {
        return Some(made);
    }
    let vtable = crate::win::heap::alloc(16 * 4);
    for slot in 0..16u32 {
        let (pop, h): (u16, Handler) = if slot == 3 {
            (4, Arc::new(move |c: &mut Call| told(c)))
        } else {
            (0, Arc::new(|_: &mut Call| 0))
        };
        match cpu.thunk(pop, h) {
            Ok(t) => unsafe { mem::write_u32(vtable + slot * 4, t) },
            Err(e) => {
                log::error!("frames: their events' listener: {e}");
                return None;
            }
        }
    }
    let l = crate::win::heap::alloc(64);
    unsafe {
        mem::write(l, &[0; 64]);
        mem::write_u32(l, vtable);
        // Counted references: never the last.
        mem::write_u32(l + 4, 0x4000_0000);
    }
    at.store(l, Ordering::Relaxed);
    Some(l)
}

/// Whether the frame tells the event; then it's told to our listener.
fn listen(cpu: &mut dyn Cpu, f: u32, complex: bool, event: u32) -> bool {
    let Some(l) = listener(cpu) else { return false };
    // (Told by our hook of the press.)
    if event == DOWN {
        return crate::game::inspector::is_a(f, if complex { "CControl" } else { "CSimpleButton" });
    }
    if !complex {
        if !crate::game::inspector::class(f).contains("Button") || !matches!(event, CLICK | ENTER | LEAVE) {
            return false;
        }
        let slot = if event == CLICK { SIMPLE_CLICK_TO } else { SIMPLE_MOUSE_TO };
        if rd(f + slot) != l {
            let old = (rd(f + slot), rd(f + slot + 4), rd(f + slot + 8));
            STOOD_FOR.lock().unwrap().insert((f, slot), old);
            unsafe {
                mem::write_u32(f + slot, l);
                if event == CLICK {
                    mem::write_u32(f + slot + 4, SIMPLE_CLICK);
                } else {
                    mem::write_u32(f + slot + 4, SIMPLE_ENTER);
                    mem::write_u32(f + slot + 8, SIMPLE_LEAVE);
                }
            }
        }
        return true;
    }
    let Some(id) = game_event(event) else { return false };
    let vt = rd(f);
    let control = rd(vt + 0x38) != FRAME_PRESS;
    let dialog = crate::game::inspector::class(f).contains("Dialog");
    if !(if matches!(event, CANCEL | ACCEPT) { dialog } else { control }) {
        return false;
    }
    match event {
        UP | RELEASE => _ = hook::call_fast(cpu, CONTROL_STYLE, f, 0, &[4]),
        DRAG => _ = hook::call_fast(cpu, CONTROL_STYLE, f, 0, &[8]),
        _ => {}
    }
    hook::call_fast(cpu, rd(vt + 8), f, 0, &[id, id, l]);
    true
}

/// Frames changed with no event sent (what the script set put again on
/// the UI made again).
static QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn quietly(f: impl FnOnce()) {
    QUIET.store(true, std::sync::atomic::Ordering::Relaxed);
    f();
    QUIET.store(false, std::sync::atomic::Ordering::Relaxed);
}

/// Our listener told (ECX it, the stack the event): what the script has
/// registered for the frame is told at the picture's end.
fn told(c: &mut Call) -> u64 {
    if QUIET.load(std::sync::atomic::Ordering::Relaxed) {
        return 0;
    }
    let ev = c.arg(0);
    let id = rd(ev + 8);
    let f = rd(ev + 0xC);
    let complex = !matches!(id, SIMPLE_CLICK | SIMPLE_ENTER | SIMPLE_LEAVE);
    let state = |cpu: &mut dyn Cpu, f: u32, bit: u32| hook::call_fast(cpu, CONTROL_STATE, f, 0, &[bit]) != 0;
    let (event, value, text) = match id {
        SIMPLE_CLICK => (CLICK, 0.0, String::new()),
        SIMPLE_ENTER => (ENTER, 0.0, String::new()),
        SIMPLE_LEAVE => (LEAVE, 0.0, String::new()),
        0x4009_0064 => (CLICK, 0.0, String::new()),
        0x4009_0065 => (UP, 0.0, String::new()),
        // (The last as the button's let go: told of no other event then.)
        0x4009_0067 => (DRAG, 0.0, String::new()),
        0x4009_0066 => (if rd(ev + 0x10) != 0 { ENTER } else { LEAVE }, 0.0, String::new()),
        0x4009_006B => (WHEEL, rd(ev + 0x2C) as i32 as f32, String::new()),
        0x400B_0064 => (TEXT_ENTER, 0.0, cstr(rd(f + EDIT_TEXT))),
        0x400B_0065 => (TEXT_CHANGED, 0.0, cstr(rd(f + EDIT_TEXT))),
        0x400C_0064 => (if rd(ev + 0x10) != 0 { CHECKED } else { UNCHECKED }, 0.0, String::new()),
        0x4010_0064 => (VALUE_CHANGED, f32::from_bits(rd(ev + 0x10)), String::new()),
        0x4012_0064 => (CANCEL, 0.0, String::new()),
        0x4012_0065 => (ACCEPT, 0.0, String::new()),
        0x4013_0064 => {
            // Its menu's item chosen (checked), from 0.
            let m = if crate::game::inspector::class(f).contains("Popup") { rd(f + POPUP_MENU) } else { f };
            let items = if m == 0 { 0 } else { rd(m + MENU_ITEMS).min(1000) };
            let at = (0..items).find(|i| state(c.cpu, rd(rd(m + MENU_ITEMS + 4) + i * 4), 0x20));
            (ITEM_CHANGED, at.map_or(-1.0, |i| i as f32), String::new())
        }
        _ => return 0,
    };
    // (A click's: a control's own event says it, a simple button's ours.)
    let button = match id {
        SIMPLE_CLICK | 0x4009_0064 | 0x4009_0065 => rd(ev + 0x10),
        0x4009_0067 => rd(ev + 0x14),
        _ => 0,
    };
    let target = match event {
        UP | DRAG => super::frame_more::over_now(c.cpu).and_then(|(f, complex)| frames::nearest(c.cpu, f, complex)).unwrap_or(0),
        _ => 0,
    };
    tell(c.cpu, (f, complex), &Event { frame: 0, event, value, button, target, text });
    match event {
        CHECKED | UNCHECKED => tell(c.cpu, (f, complex), &Event { event: CHECK_CHANGED, value: (event == CHECKED) as u32 as f32, ..Event::default() }),
        UP => tell(c.cpu, (f, complex), &Event { event: RELEASE, button, target, ..Event::default() }),
        _ => {}
    }
    if complex {
        return 0;
    }
    // A simple button's own listener after.
    let slot = if id == SIMPLE_CLICK { SIMPLE_CLICK_TO } else { SIMPLE_MOUSE_TO };
    let old = STOOD_FOR.lock().unwrap().get(&(f, slot)).copied();
    match old {
        Some((to, a, b)) if to != 0 => {
            unsafe { mem::write_u32(ev + 8, if id == SIMPLE_LEAVE { b } else { a }) };
            hook::call_fast(c.cpu, rd(rd(to) + 0xC), to, 0, &[ev]) as u64
        }
        _ => 0,
    }
}

/// An event of a frame's kept for each number of it registered for that.
fn tell(cpu: &mut dyn Cpu, f: (u32, bool), e: &Event) {
    let mut wanted: Vec<u32> = REGISTERED.lock().unwrap().iter().filter(|r| r.event == e.event).map(|r| r.frame).collect();
    wanted.sort();
    wanted.dedup();
    wanted.retain(|&h| frames::frame(cpu, h) == Some(f));
    let mut own = OWN.lock().unwrap();
    for h in wanted {
        let e = Event { frame: h, ..e.clone() };
        // (Of a picture's drags the last; where it's let go is another.)
        match own.last_mut().filter(|l| e.event == DRAG && (l.frame, l.event, l.button) == (h, DRAG, e.button)) {
            Some(last) => *last = e,
            None => own.push(e),
        }
    }
}

/// A press hooked: the game's own first, then told if it was taken.
fn hook_presses(cpu: &mut dyn Cpu) {
    for (at, complex) in PRESSES {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: Handler = Arc::new(move |c: &mut Call| {
            let (f, ev) = (c.ecx, c.arg(0));
            let button = rd(ev + 0x14);
            let taken = hook::call_fast(c.cpu, o.load(Ordering::Relaxed), f, 0, &[ev]);
            if taken != 0 {
                tell(c.cpu, (f, complex), &Event { event: DOWN, button, ..Event::default() });
            }
            taken as u64
        });
        match hook::switchable(cpu, at, 4, handler, true) {
            Ok(sw) => original.store(sw.original, Ordering::Relaxed),
            Err(e) => log::error!("frames: a press at {at:#x}: {e}"),
        }
    }
}

/// The command sent to every player's game: a cache's name (whose it is),
/// its two strings (255 bytes at most).
pub fn send_as(cpu: &mut dyn Cpu, ours: &str, numbers: &[u8], text: &[u8]) {
    let s = [ours.as_bytes(), numbers, text].map(frames::guest_cstr);
    hook::call_fast(cpu, SEND, s[0], s[1], &[s[2]]);
    for a in s {
        crate::win::heap::free(a);
    }
}

/// Each picture's end, the script at rest: the events told.
pub fn frame(cpu: &mut dyn Cpu) {
    let all = std::mem::take(&mut *OWN.lock().unwrap());
    if all.is_empty() || rd(GAME) == 0 || frames::no_ui() || crate::win::host::is_loading() {
        return;
    }
    let me = rd(rd(GAME) + LOCAL_PLAYER) & 0xFFFF;
    for e in all {
        fire(cpu, me, e);
    }
}

/// An event's triggers run.
fn fire(cpu: &mut dyn Cpu, player: u32, e: Event) {
    let all: Vec<Registered> = REGISTERED.lock().unwrap().iter().filter(|r| r.frame == e.frame && r.event == e.event).cloned().collect();
    for r in all {
        // One before may have destroyed it, or turned it off.
        if agent(cpu, r.trigger) != Some(r.agent) {
            REGISTERED.lock().unwrap().retain(|x| (x.trigger, x.agent) != (r.trigger, r.agent));
            continue;
        }
        // (Or taken this event from it.)
        if !REGISTERED.lock().unwrap().iter().any(|x| x.its == r.its) {
            continue;
        }
        NOW.lock().unwrap().push(e.clone());
        super::triggers::during(r.its, || run_own(cpu, player, r.trigger, &[(TRIGGER_EVENT_ID, 0)]));
        NOW.lock().unwrap().pop();
    }
}

/// A trigger (its handle) run, if it's on and its conditions hold, for an
/// event of a player's: `GetTriggerPlayer` it, and more responses (which,
/// its agent; 0 left out), those that are numbers, not agents.
/// `GetTriggerEventId` is always one of them, 0 for an event with no number:
/// not what an event before left, another one in a game loaded.
pub fn run(cpu: &mut dyn Cpu, player: u32, trigger: u32, responses: &[(u32, u32)], numbers: &[(u32, u32)]) {
    let who = cpu.call(PLAYER, &[player]);
    let who = hook::call_fast(cpu, PLAYER_OF, who, 0, &[]);
    if who != 0 {
        let mut all = vec![(TRIGGER_PLAYER, who)];
        all.extend(responses);
        run_of(cpu, trigger, &all, numbers);
    }
}

/// `run`, of an event that may be no player's.
pub fn run_of(cpu: &mut dyn Cpu, trigger: u32, responses: &[(u32, u32)], numbers: &[(u32, u32)]) {
    told_with(cpu, trigger, responses, numbers, |cpu, _| _ = cpu.call(TRIGGER_EXECUTE, &[trigger]));
}

/// `run`, of an event the player's own: its actions run as a condition is,
/// with no execution of the game's made (an agent: its number is in the
/// turn's checksum, and the other games have none). So no wait in them:
/// one goes on by a command to all.
pub fn run_own(cpu: &mut dyn Cpu, player: u32, trigger: u32, numbers: &[(u32, u32)]) {
    let who = cpu.call(PLAYER, &[player]);
    let who = hook::call_fast(cpu, PLAYER_OF, who, 0, &[]);
    let t = hook::call_fast(cpu, TRIGGER_OF, trigger, 0, &[]);
    if who != 0 && t != 0 {
        told_with(cpu, trigger, &[(TRIGGER_PLAYER, who), (TRIGGERING, t)], numbers, |cpu, _| act(cpu, t));
    }
}

/// A trigger's actions, each by a thread of its own.
fn act(cpu: &mut dyn Cpu, t: u32) {
    for at in [RUNS, RUNS + 4] {
        unsafe { mem::write_u32(t + at, rd(t + at) + 1) };
    }
    let all = super::triggers::actions(t);
    let cells = crate::win::heap::alloc(4);
    for (action, id) in all {
        // (One before may have taken it out.)
        if super::reforged_abilities::agent(cpu, id).is_none() {
            continue;
        }
        unsafe { mem::write_u32(cells, 0) };
        let ended = hook::call_fast(cpu, ACTION_RUN, action, 0, &[cells, 0, 0]);
        let thread = rd(cells);
        if thread != 0 {
            if ended == SLEPT {
                log::warn!("frames: a wait in what a frame's, a key's or the mouse's event runs: it ends there (that's the player's own, a wait is all's)");
            }
            hook::call_fast(cpu, THREAD_DESTROY, thread, 0, &[]);
        }
    }
    crate::win::heap::free(cells);
}

fn told_with(cpu: &mut dyn Cpu, trigger: u32, responses: &[(u32, u32)], numbers: &[(u32, u32)], f: impl FnOnce(&mut dyn Cpu, u32)) {
    let script = hook::call_fast(cpu, SCRIPT_OF, rd(GAME), 0, &[]);
    if script == 0 || cpu.call(IS_TRIGGER_ENABLED, &[trigger]) == 0 {
        return;
    }
    let all: Vec<(u32, u32)> = responses.iter().filter(|r| r.1 != 0).copied().collect();
    for &(which, agent) in &all {
        hook::call_fast(cpu, PUSH_RESPONSE, script, 0, &[which, agent, 0]);
    }
    for &(which, n) in numbers {
        hook::call_fast(cpu, PUSH_NUMBER, script, 0, &[which, n]);
    }
    if cpu.call(TRIGGER_EVALUATE, &[trigger]) != 0 {
        f(cpu, trigger);
    }
    for &(which, _) in numbers {
        hook::call_fast(cpu, POP_RESPONSE, script, 0, &[which, 0]);
    }
    for &(which, _) in &all {
        hook::call_fast(cpu, POP_RESPONSE, script, 0, &[which, 1]);
    }
}

/// The event a native returns for a trigger of ours: one of the game's that
/// nothing fires, the trigger's as any.
pub fn never(cpu: &mut dyn Cpu, trigger: u32) -> u32 {
    cpu.call(TRIGGER_REGISTER_GAME_EVENT, &[trigger, NEVER])
}

/// Hooks the command's coming (once Game.dll is loaded).
pub fn install(cpu: &mut dyn Cpu) {
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler: Handler = Arc::new(move |c: &mut Call| {
        let (ecx, command) = (c.ecx, c.edx);
        let [a, b, d, ..] = c.args();
        let [name, numbers, text] = COMMAND_NAMES.map(|at| command + at);
        let whose = cstr(name);
        if whose == reforged_orders::OURS {
            let player = rd(command + COMMAND_PLAYER) & 0xFF;
            if player < 16 {
                reforged_orders::came(c.cpu, player, &cstr(numbers));
            }
            return 0;
        }
        if whose == reforged_input::SYNC {
            let player = rd(command + COMMAND_PLAYER) & 0xFF;
            if player < 16 {
                let (a, b) = unsafe { (mem::read_bytes(numbers), mem::read_bytes(text)) };
                reforged_input::came(c.cpu, player, a, b);
            }
            return 0;
        }
        if whose == equipment_panel::OURS {
            let player = rd(command + COMMAND_PLAYER) & 0xFF;
            if player < 16 {
                equipment_panel::came(c.cpu, player, &cstr(numbers));
            }
            return 0;
        }
        hook::call_fast(c.cpu, o.load(Ordering::Relaxed), ecx, command, &[a, b, d]) as u64
    });
    hook_presses(cpu);
    match hook::switchable(cpu, DONE, 12, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::error!("frames: their events' command at {DONE:#x}: {e}"),
    }
}

/// Every frame registered for listened to (the UI made, or made again).
pub fn listen_all(cpu: &mut dyn Cpu) {
    STOOD_FOR.lock().unwrap().retain(|(f, _), _| !crate::game::inspector::class(*f).is_empty());
    let mut all: Vec<(u32, u32)> = REGISTERED.lock().unwrap().iter().map(|r| (r.frame, r.event)).collect();
    all.sort();
    all.dedup();
    for (h, event) in all {
        if let Some((f, complex)) = frames::frame(cpu, h) {
            listen(cpu, f, complex, event);
        }
    }
}

/// The frames registered for that are there now; asked before a frame's
/// destroyed, then [`prune`]d: theirs gone with it (its children's too).
pub fn there(cpu: &mut dyn Cpu) -> Vec<u32> {
    let mut all: Vec<u32> = REGISTERED.lock().unwrap().iter().map(|r| r.frame).collect();
    all.sort();
    all.dedup();
    all.retain(|&h| frames::frame(cpu, h).is_some());
    all
}

pub fn prune(cpu: &mut dyn Cpu, there: Vec<u32>) {
    let gone: Vec<u32> = there.into_iter().filter(|&h| frames::frame(cpu, h).is_none()).collect();
    REGISTERED.lock().unwrap().retain(|r| !gone.contains(&r.frame));
    STOOD_FOR.lock().unwrap().retain(|(f, _), _| !crate::game::inspector::class(*f).is_empty());
}

/// Of those of its events (their handles, `never`'s) nothing's told any more.
pub(super) fn gone(events: &[u32]) {
    REGISTERED.lock().unwrap().retain(|r| !events.contains(&r.its));
}

pub fn forget() {
    OWN.lock().unwrap().clear();
    REGISTERED.lock().unwrap().clear();
    NOW.lock().unwrap().clear();
    STOOD_FOR.lock().unwrap().clear();
}

pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    let all = REGISTERED.lock().unwrap();
    saved::u32(w, all.len() as u32);
    for r in all.iter() {
        for x in [r.trigger, r.agent.0, r.agent.1, r.frame, r.event, r.its] {
            saved::u32(w, x);
        }
    }
}

/// `whole`: with the events' handles (since a save's version 24).
pub fn load(r: &mut jass_vm::vm::saved::Reader, whole: bool) -> Result<(), String> {
    let mut all = Vec::new();
    for _ in 0..r.u32()? {
        all.push(Registered { trigger: r.u32()?, agent: (r.u32()?, r.u32()?), frame: r.u32()?, event: r.u32()?, its: if whole { r.u32()? } else { 0 } });
    }
    *REGISTERED.lock().unwrap() = all;
    OWN.lock().unwrap().clear();
    NOW.lock().unwrap().clear();
    STOOD_FOR.lock().unwrap().clear();
    Ok(())
}

/// `BlzTriggerRegisterFrameEvent`: the event, null for no trigger, or an
/// event the frame doesn't tell. A frame not there yet (the map's
/// initialization: no UI) is listened to as it's made.
pub fn register(c: &mut Call) -> u64 {
    let [trigger, frame, event, ..] = c.args();
    frames::settle(c.cpu);
    let Some(agent) = agent(c.cpu, trigger) else { return 0 };
    if frame == 0 {
        return 0;
    }
    if event != DOWN && game_event(event).is_none() {
        log::warn!("frames: BlzTriggerRegisterFrameEvent: the game's frames have no event {event}");
        return 0;
    }
    match frames::frame(c.cpu, frame) {
        Some((f, complex)) => {
            if !listen(c.cpu, f, complex, event) {
                log::warn!("frames: BlzTriggerRegisterFrameEvent: a {} tells no event {event}", crate::game::inspector::class(f));
                return 0;
            }
        }
        None if frames::no_ui() => {}
        None => return 0,
    }
    let e = super::triggers::own_number();
    if e != 0 {
        REGISTERED.lock().unwrap().push(Registered { trigger, agent, frame, event, its: e });
    }
    e as u64
}

/// The events registered, by their triggers' agents.
pub(super) fn owned() -> Vec<((u32, u32), u32)> {
    REGISTERED.lock().unwrap().iter().map(|r| (r.agent, r.its)).collect()
}

fn now() -> Option<Event> {
    NOW.lock().unwrap().last().cloned()
}

pub fn trigger_frame(_: &mut Call) -> u64 {
    now().map_or(0, |e| e.frame as u64)
}

/// `GetTriggerFrameTargetFrame`: of a drag, a release what the mouse is over
/// (the frame the script made or a named one of the game's, that it's in).
pub fn trigger_target(_: &mut Call) -> u64 {
    now().map_or(0, |e| e.target as u64)
}

pub fn trigger_event(_: &mut Call) -> u64 {
    now().map_or(0, |e| e.event as u64)
}

pub fn trigger_value(_: &mut Call) -> u64 {
    now().map_or(0.0f32, |e| e.value).to_bits() as u64
}

pub fn trigger_text(c: &mut Call) -> u64 {
    frames::give_string(c.cpu, &now().map(|e| e.text).unwrap_or_default())
}

/// `GetTriggerFrameMouseButton`: a click's.
pub fn trigger_button(_: &mut Call) -> u64 {
    now().map_or(0, |e| super::frame_more::button_of(e.button)) as u64
}

/// What an event has told, as a number, a yes or no, its kind
/// (`VARIABLE_TYPE_*`).
pub fn trigger_integer(_: &mut Call) -> u64 {
    now().map_or(0, |e| e.value as i32) as u32 as u64
}

pub fn trigger_boolean(_: &mut Call) -> u64 {
    now().is_some_and(|e| e.event == CHECKED || e.value != 0.0) as u64
}

pub fn trigger_kind(_: &mut Call) -> u64 {
    match now().map_or(0, |e| e.event) {
        VALUE_CHANGED | WHEEL => 5,
        TEXT_CHANGED | TEXT_ENTER => 6,
        CHECKED | UNCHECKED | CHECK_CHANGED => 8,
        ITEM_CHANGED => 4,
        _ => 0,
    }
}

/// `BlzFrameClick`: clicked as by the game's own shortcut to it (a check
/// box checked, a button's event told), shown or not, not if disabled.
pub fn click(c: &mut Call) -> u64 {
    clicked(c, 1)
}

/// `ClickFrameEx`: by a button of the mouse's.
pub fn click_by(c: &mut Call) -> u64 {
    match c.arg(1) {
        b @ 1..=3 => clicked(c, 1 << (b - 1)),
        _ => 0,
    }
}

fn clicked(c: &mut Call, button: u32) -> u64 {
    let h = c.arg(0);
    frames::settle(c.cpu);
    let Some((f, complex)) = frames::frame(c.cpu, h) else { return 0 };
    let class = crate::game::inspector::class(f);
    let vt = rd(f);
    // Disabled: not clicked, as by the mouse.
    if !crate::game::frame_values::enabled(f) {
        return 0;
    }
    if !complex {
        if class.contains("Button") {
            hook::call_fast(c.cpu, rd(vt + 0x6C), f, 0, &[button]);
        }
    } else if button == 1 && (class.contains("Button") || class.contains("CheckBox")) {
        // Its shortcut's event, handled as it comes.
        let ev = crate::win::heap::alloc(0x40);
        unsafe {
            mem::write(ev, &[0; 0x40]);
            mem::write_u32(ev + 8, 0x4009_0069);
            mem::write_u32(ev + 0xC, f);
        }
        hook::call_fast(c.cpu, rd(vt + 0xC), f, 0, &[ev]);
        crate::win::heap::free(ev);
    } else if rd(vt + 0x38) != FRAME_PRESS {
        hook::call_fast(c.cpu, CONTROL_CLICKED, f, 0, &[button]);
    }
    0
}
