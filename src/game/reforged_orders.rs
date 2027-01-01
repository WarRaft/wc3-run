//! Reforged's natives of queued orders, command events, triggers.
//!
//! - A queued order: given by the game's own `Issue...` native, its checks
//!   and all, but where it hands the unit the order in place of all others
//!   (`GIVE`) the order goes to the end of the unit's list, as a player's
//!   order given with Shift does.
//! - A command event: a player's press of a button of the command card
//!   (by its mouse or its key: `PRESSED`), sent to every player's game as
//!   the frames' events are (`frame_events`), its triggers run as the
//!   command comes. `GetTriggerUnit` the unit shown, `GetTriggerPlayer`
//!   the player. What's registered is saved with the game's.
//! - A trigger's executions: the game's agents (CTriggerExecution), each
//!   told of by its trigger's listening to its end; so nothing of ours to
//!   save.

use crate::cpu::{Call, Cpu, Handler};
use crate::game::features::Native;
use crate::game::frame_events;
use crate::{hook, mem};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// A unit by its handle (fastcall; 0 none, removed ones too).
const UNIT_OF: u32 = 0x6F3B_DCB0;
/// A unit's flags (0x100 dead), its orders' count (the current one too;
/// from 0 after a load, whatever it has, so below it too: the list is
/// counted here).
const UNIT_FLAGS: u32 = 0x5C;
const ORDERS: u32 = 0x1B4;
const MOST_ORDERS: i32 = 500;
/// Its attack; swinging, a bit of an attack's flags (+0x20).
const ATTACK: u32 = 0x1E8;
const SWINGS: u32 = 4;
/// Its current order: 0xFFFFFFFF twice for none.
const CURRENT: u32 = 0x19C;
/// An order's flags (4 given with Shift), its number, the next.
const ORDER_FLAGS: u32 = 0x20;
const QUEUED: u32 = 4;
const ORDER: u32 = 0x24;
const NEXT: u32 = 0x2C;
/// The order the game gives a unit paused or stunned, as long as it is.
const STUNNED: u32 = 851973;

/// A unit given an order (thiscall: the order, 1 in place of its others,
/// 1 to tell; pops 12); one put at its list's end (thiscall: the order).
const GIVE: u32 = 0x6F2A_4AB0;
const APPEND: u32 = 0x6F2A_0510;
/// (thiscall, the unit) All its orders but the current dropped; all of
/// them; what it does now ended; the next thing it has to do done, or its
/// next order.
const DROP_QUEUED: u32 = 0x6F28_31A0;
const DROP_ALL: u32 = 0x6F2A_4A10;
const END_TASKS: u32 = 0x6F29_64E0;
const GO_ON: u32 = 0x6F29_ED60;
/// An order begun (thiscall the unit: the order, 1 to go on with it).
const BEGIN: u32 = 0x6F29_DFF0;
/// What a reference in an agent stands for (thiscall: the reference).
const REFERRED: u32 = 0x6F47_86B0;

/// The game's natives that give the orders.
const ISSUE_IMMEDIATE: u32 = 0x6F3C_8900;
const ISSUE_POINT: u32 = 0x6F3C_8940;
const ISSUE_TARGET: u32 = 0x6F3C_89D0;
const ISSUE_INSTANT_POINT: u32 = 0x6F3C_8A20;
const ISSUE_INSTANT_TARGET: u32 = 0x6F3C_8AB0;
const ISSUE_BUILD: u32 = 0x6F3C_8BE0;
const ISSUE_NEUTRAL_IMMEDIATE: u32 = 0x6F3C_8CA0;
const ISSUE_NEUTRAL_POINT: u32 = 0x6F3C_8CE0;
const ISSUE_NEUTRAL_TARGET: u32 = 0x6F3C_8D30;

/// A command of the card carried out (thiscall: its ability or object, its
/// order, its kind, a target, another, flags; pops 24; 1 done): from a
/// button's press, or from the two modes that wait for a target or a place
/// to build (those calls return here).
const PRESSED: u32 = 0x6F37_C420;
pub const TARGET_CHOSEN: u32 = 0x6F36_5995;
pub const PLACE_CHOSEN: u32 = 0x6F39_CBD3;
/// The game (its +0x28 the player of this machine), a player (thiscall:
/// its number), what it has selected (+0x34), the unit shown (thiscall).
const GAME: u32 = 0x6FAB_65F4;
const PLAYER: u32 = 0x6F3A_1650;
const SHOWN: u32 = 0x6F41_FA00;
const IN_REPLAY: u32 = 0x6F53_F160;
/// Our commands' cache name (no map's).
pub const OURS: &str = "wc3run\\command";

/// The game's natives (cdecl) and functions a trigger is run by
/// (`frame_events`).
const ORDER_ID: u32 = 0x6F3B_B590;
const UNIT_ID: u32 = 0x6F3B_B650;
const TRIGGER_OF: u32 = 0x6F3B_DEF0;
const TRIGGER_UNIT: u32 = 0;

/// The agents' table (`Agent_ByHandle`): two lists, a row 8 bytes, -2 one
/// in use then the object: '+agl' at +0xC, 0 at +0x20 alive, the agent at
/// +0x54.
const AGENTS: u32 = 0x6FAB_7788;
const AGENT_BY_ID: u32 = 0x6F03_FA30;
const AGENT_TAG: u32 = 0x2B61_676C;
/// CTriggerExecution's vtable; how many of a trigger's run or wait.
const EXECUTION: u32 = 0x6F95_0C14;
const RUNNING: u32 = 0x60;
/// The game's responses it has (15 numbers and handles).
const ANSWERS: u32 = 0x2C;
/// Its thread's number, its actions, 1 to run none of them, those it waits
/// for (a list); its end told as this event.
const THREAD: u32 = 0x50;
const ACTIONS: u32 = 0x60;
const STOPPED: u32 = 0x78;
const WAITS_FOR: u32 = 0x7C;
const ENDED: u32 = 0x8_0274;
/// It run, or gone on with (thiscall); a list's length set (thiscall).
const RUN: u32 = 0x6F44_7340;
const SET_LENGTH: u32 = 0x6F3A_6FC0;
/// A script's thread destroyed (fastcall: its number).
const THREAD_DESTROY: u32 = 0x6F45_3C50;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn unit(c: &mut Call, i: u32) -> Option<u32> {
    let h = c.arg(i);
    if h == 0 { None } else { Some(hook::call_fast(c.cpu, UNIT_OF, h, 0, &[])).filter(|u| *u != 0) }
}

/// The hook on `GIVE`, on while a native of ours gives an order; its unit.
static GIVEN: OnceLock<hook::Switch> = OnceLock::new();
static TO: AtomicU32 = AtomicU32::new(0);

/// The order a reference at `at` is to (0: none).
fn referred(cpu: &mut dyn Cpu, at: u32) -> u32 {
    if rd(at) & rd(at + 4) == u32::MAX { 0 } else { hook::call_fast(cpu, REFERRED, at, 0, &[]) }
}

fn current(cpu: &mut dyn Cpu, unit: u32) -> u32 {
    referred(cpu, unit + CURRENT)
}

/// The game's native `issue` with this one's arguments, its order put at
/// the end of the `i`th argument's list.
fn queued(c: &mut Call, issue: u32, i: u32, n: usize) -> u64 {
    let Some(u) = unit(c, i) else { return 0 };
    let Some(sw) = GIVEN.get() else { return 0 };
    let args = c.args();
    TO.store(u, Ordering::Relaxed);
    PUT.store(NOT_GIVEN, Ordering::Relaxed);
    hook::set_switch(sw, true);
    let done = c.cpu.call(issue, &args[..n]);
    hook::set_switch(sw, false);
    // (The game's answers false to some points it gave the unit.)
    match PUT.load(Ordering::Relaxed) {
        NOT_GIVEN => (done != 0) as u64,
        put => put as u64,
    }
}

/// Whether the order given was put in the list (1, 0).
static PUT: AtomicU32 = AtomicU32::new(NOT_GIVEN);
const NOT_GIVEN: u32 = 2;

/// The unit given an order: put at its list's end, if it's ours (once: an
/// order a trigger gives meanwhile is as any).
fn given(c: &mut Call) -> u64 {
    let (u, [order, replace, tell, ..]) = (c.ecx, c.args());
    let sw = GIVEN.get().expect("hooked");
    if u != TO.load(Ordering::Relaxed) || order == 0 {
        return hook::call_fast(c.cpu, sw.original, u, 0, &[order, replace, tell]) as u64;
    }
    hook::set_switch(sw, false);
    let takes = rd(u + UNIT_FLAGS) & 0x100 == 0 && (rd(u + ORDERS) as i32) <= MOST_ORDERS;
    wr(order + ORDER_FLAGS, rd(order + ORDER_FLAGS) | QUEUED);
    hook::call_fast(c.cpu, APPEND, u, 0, &[order]);
    PUT.store(takes as u32, Ordering::Relaxed);
    1
}

fn queue_immediate(c: &mut Call) -> u64 {
    queued(c, ISSUE_IMMEDIATE, 0, 2)
}

fn queue_point(c: &mut Call) -> u64 {
    queued(c, ISSUE_POINT, 0, 4)
}

fn queue_target(c: &mut Call) -> u64 {
    if c.arg(2) == 0 { 0 } else { queued(c, ISSUE_TARGET, 0, 3) }
}

fn queue_instant_point(c: &mut Call) -> u64 {
    if c.arg(4) == 0 { 0 } else { queued(c, ISSUE_INSTANT_POINT, 0, 5) }
}

fn queue_instant_target(c: &mut Call) -> u64 {
    if c.arg(2) == 0 || c.arg(3) == 0 { 0 } else { queued(c, ISSUE_INSTANT_TARGET, 0, 4) }
}

fn queue_build(c: &mut Call) -> u64 {
    queued(c, ISSUE_BUILD, 0, 4)
}

fn queue_neutral_immediate(c: &mut Call) -> u64 {
    if c.arg(0) == 0 { 0 } else { queued(c, ISSUE_NEUTRAL_IMMEDIATE, 1, 3) }
}

fn queue_neutral_point(c: &mut Call) -> u64 {
    if c.arg(0) == 0 { 0 } else { queued(c, ISSUE_NEUTRAL_POINT, 1, 5) }
}

fn queue_neutral_target(c: &mut Call) -> u64 {
    if c.arg(0) == 0 || c.arg(3) == 0 { 0 } else { queued(c, ISSUE_NEUTRAL_TARGET, 1, 4) }
}

fn order_count(c: &mut Call) -> u64 {
    let Some(u) = unit(c, 0) else { return 0 };
    let (mut n, mut order) = (0, current(c.cpu, u));
    while order != 0 {
        n += 1;
        order = referred(c.cpu, order + NEXT);
    }
    n
}

/// The number of the order it carries out, 0 for none.
pub(super) fn current_id(cpu: &mut dyn Cpu, unit: u32) -> u32 {
    match current(cpu, unit) {
        0 => 0,
        o => rd(o + ORDER),
    }
}

/// Whether the unit has an order that's a player's or a script's to end
/// (not what holds one paused).
fn ends(cpu: &mut dyn Cpu, unit: u32) -> bool {
    let order = current(cpu, unit);
    order != 0 && rd(order + ORDER) != STUNNED
}

fn clear_orders(c: &mut Call) -> u64 {
    let Some(u) = unit(c, 0) else { return 0 };
    if c.arg(1) == 0 && ends(c.cpu, u) {
        hook::call_fast(c.cpu, DROP_ALL, u, 0, &[]);
        hook::call_fast(c.cpu, GO_ON, u, 0, &[]);
    } else {
        hook::call_fast(c.cpu, DROP_QUEUED, u, 0, &[]);
    }
    0
}

/// The current order ended, as an ability ends its unit's; the next begun.
fn stop_order(c: &mut Call) -> u64 {
    let Some(u) = unit(c, 0) else { return 0 };
    if c.arg(1) != 0 {
        hook::call_fast(c.cpu, DROP_QUEUED, u, 0, &[]);
    }
    if ends(c.cpu, u) {
        hook::call_fast(c.cpu, END_TASKS, u, 0, &[]);
        hook::call_fast(c.cpu, GO_ON, u, 0, &[]);
    }
    0
}

/// A swing cut before it strikes: what the unit does ended, its order (if
/// it has one) begun again.
fn interrupt_attack(c: &mut Call) -> u64 {
    let Some(u) = unit(c, 0) else { return 0 };
    let attack = rd(u + ATTACK);
    if rd(u + UNIT_FLAGS) & 0x100 != 0 || attack == 0 || rd(attack + 0x20) & SWINGS == 0 {
        return 0;
    }
    let order = current(c.cpu, u);
    hook::call_fast(c.cpu, END_TASKS, u, 0, &[]);
    if order != 0 {
        hook::call_fast(c.cpu, BEGIN, u, 0, &[order, 1]);
    } else {
        hook::call_fast(c.cpu, GO_ON, u, 0, &[]);
    }
    0
}

/// A button of the command card: what a command event is registered for, an
/// effect is shown on (`reforged_marks`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Command {
    /// An ability's button (0: any's) giving an order.
    Order { ability: u32, order: u32 },
    Upgrade(u32),
}

impl Command {
    pub(super) fn is(&self, ability: u32, order: u32) -> bool {
        match *self {
            Command::Order { ability: a, order: o } => o == order && (a == 0 || a == ability),
            Command::Upgrade(code) => code == order,
        }
    }
}

/// A trigger registered: its handle, its agent's id (another trigger may
/// get the handle), the command.
#[derive(Clone, Debug, PartialEq)]
struct Registered {
    trigger: u32,
    agent: (u32, u32),
    command: Command,
    /// What the script was given (`frame_events::never`).
    its: u32,
}

static REGISTERED: Mutex<Vec<Registered>> = Mutex::new(Vec::new());

fn trigger(cpu: &mut dyn Cpu, handle: u32) -> Option<u32> {
    if handle == 0 { None } else { Some(hook::call_fast(cpu, TRIGGER_OF, handle, 0, &[])).filter(|t| *t != 0) }
}

fn agent(cpu: &mut dyn Cpu, handle: u32) -> Option<(u32, u32)> {
    trigger(cpu, handle).map(|t| (rd(t + 0xC), rd(t + 0x10)))
}

fn register(c: &mut Call, command: Command) -> u64 {
    let handle = c.arg(0);
    let Some(agent) = agent(c.cpu, handle) else { return 0 };
    let e = frame_events::never(c.cpu, handle);
    if e != 0 {
        REGISTERED.lock().unwrap().push(Registered { trigger: handle, agent, command, its: e });
    }
    e as u64
}

/// An order by its name (a script's string), or a unit's code by its own
/// (`UnitId2String`: what's built, trained).
pub(super) fn order_of(cpu: &mut dyn Cpu, name: u32) -> Option<u32> {
    [ORDER_ID, UNIT_ID].into_iter().map(|f| if name == 0 { 0 } else { cpu.call(f, &[name]) }).find(|id| *id != 0)
}

fn register_command(c: &mut Call) -> u64 {
    let [_, ability, order, ..] = c.args();
    let order = order_of(c.cpu, order).unwrap_or_else(|| {
        log::warn!("orders: TriggerRegisterCommandEvent: no such order: its event never comes");
        u32::MAX
    });
    register(c, Command::Order { ability, order })
}

fn register_upgrade(c: &mut Call) -> u64 {
    let code = c.arg(1);
    register(c, Command::Upgrade(code))
}

/// A button pressed: sent, if a trigger waits for it, then carried out.
fn pressed(c: &mut Call, original: u32) -> u64 {
    let [ability, order, kind, ..] = c.args();
    let from = rd(c.esp);
    if from != TARGET_CHOSEN && from != PLACE_CHOSEN {
        log::debug!("orders: a button pressed: ability {ability:#x}, order {order:#x}, kind {kind:#x}");
        if REGISTERED.lock().unwrap().iter().any(|r| r.command.is(ability, order)) && hook::call_fast(c.cpu, IN_REPLAY, 0, 0, &[]) == 0 {
            let game = rd(GAME);
            let player = hook::call_fast(c.cpu, PLAYER, game, 0, &[rd(game + 0x28) & 0xFFFF]);
            let selected = if player == 0 { 0 } else { rd(player + 0x34) };
            let unit = if selected == 0 { 0 } else { hook::call_fast(c.cpu, SHOWN, selected, 0, &[]) };
            let id = if unit == 0 { (u32::MAX, u32::MAX) } else { (rd(unit + 0xC), rd(unit + 0x10)) };
            frame_events::send_as(c.cpu, OURS, format!("{ability:x} {order:x} {:x} {:x}", id.0, id.1).as_bytes(), &[]);
        }
    }
    let args = c.args();
    hook::call_fast(c.cpu, original, c.ecx, c.edx, &args[..6]) as u64
}

/// An agent by its id, if it's there still.
fn by_id(cpu: &mut dyn Cpu, id: (u32, u32)) -> Option<u32> {
    let a = hook::call_fast(cpu, AGENT_BY_ID, id.0, id.1, &[]);
    (a != 0 && rd(a + 0xC) == AGENT_TAG && rd(a + 0x20) == 0).then(|| rd(a + 0x54)).filter(|a| *a != 0)
}

/// The command comes to every player's game: its triggers run.
pub fn came(cpu: &mut dyn Cpu, player: u32, numbers: &str) {
    let n: Vec<u32> = numbers.split(' ').filter_map(|x| u32::from_str_radix(x, 16).ok()).collect();
    let [ability, order, lo, hi] = n[..] else {
        log::warn!("orders: a command of player {player} not read: {numbers}");
        return;
    };
    let all: Vec<Registered> = REGISTERED.lock().unwrap().iter().filter(|r| r.command.is(ability, order)).cloned().collect();
    let unit = by_id(cpu, (lo, hi)).unwrap_or(0);
    for r in all {
        // One before may have destroyed it.
        if agent(cpu, r.trigger) != Some(r.agent) {
            REGISTERED.lock().unwrap().retain(|x| (x.trigger, x.agent) != (r.trigger, r.agent));
            continue;
        }
        // (Or taken this event from it.)
        if !REGISTERED.lock().unwrap().iter().any(|x| x.its == r.its) {
            continue;
        }
        super::triggers::during(r.its, || frame_events::run(cpu, player, r.trigger, &[(TRIGGER_UNIT, unit)], &[(frame_events::TRIGGER_EVENT_ID, 0)]));
    }
}

/// The hooks (once Game.dll is loaded).
pub fn install(cpu: &mut dyn Cpu) {
    match hook::switchable(cpu, GIVE, 12, Arc::new(given), false) {
        Ok(sw) => drop(GIVEN.set(sw)),
        Err(e) => log::error!("orders: a unit given an order at {GIVE:#x}: {e}"),
    }
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler: Handler = Arc::new(move |c: &mut Call| pressed(c, o.load(Ordering::Relaxed)));
    match hook::switchable(cpu, PRESSED, 24, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::error!("orders: a command's button at {PRESSED:#x}: {e}"),
    }
}

/// Of those of its events (their handles, `never`'s) nothing's told any more.
pub(super) fn gone(events: &[u32]) {
    REGISTERED.lock().unwrap().retain(|r| !events.contains(&r.its));
}

pub fn forget() {
    REGISTERED.lock().unwrap().clear();
}

pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    let all = REGISTERED.lock().unwrap();
    saved::u32(w, all.len() as u32);
    for r in all.iter() {
        let (kind, a, b) = match r.command {
            Command::Order { ability, order } => (0, ability, order),
            Command::Upgrade(code) => (1, code, 0),
        };
        for x in [r.trigger, r.agent.0, r.agent.1, kind, a, b, r.its] {
            saved::u32(w, x);
        }
    }
}

/// `whole`: with the events' handles (since a save's version 24).
pub fn load(r: &mut jass_vm::vm::saved::Reader, whole: bool) -> Result<(), String> {
    let mut all = Vec::new();
    for _ in 0..r.u32()? {
        let (trigger, agent) = (r.u32()?, (r.u32()?, r.u32()?));
        let command = match (r.u32()?, r.u32()?, r.u32()?) {
            (0, ability, order) => Command::Order { ability, order },
            (1, code, _) => Command::Upgrade(code),
            (k, ..) => return Err(format!("a command event of kind {k}")),
        };
        let its = if whole { r.u32()? } else { 0 };
        all.push(Registered { trigger, agent, command, its });
    }
    *REGISTERED.lock().unwrap() = all;
    Ok(())
}

/// Whether `listener` is told of the agent's `event` (its observer's rows:
/// the event's low bits choose a ring, its last one kept).
fn listens(agent: u32, event: u32, listener: u32) -> bool {
    let o = rd(agent + 8);
    if o == 0 {
        return false;
    }
    let size = unsafe { mem::slice(o + 1, 1)[0] } as u32;
    let last = rd(rd(o + 4) + (size.wrapping_sub(1) & event) * 4);
    let mut at = last;
    while at != 0 {
        at = rd(at);
        if at != 0 && rd(at + 4) == event && rd(at + 8) == listener {
            return true;
        }
        if at == last {
            break;
        }
    }
    false
}

/// Every trigger's executions that run or wait now.
fn all_executions() -> Vec<u32> {
    let agents = rd(AGENTS);
    let mut out = Vec::new();
    for (rows, count) in [(0xC, 0x1C), (0x2C, 0x3C)] {
        let (rows, count) = (rd(agents + rows), rd(agents + count));
        for i in 0..count {
            if rd(rows + i * 8) != 0xFFFF_FFFE {
                continue;
            }
            let a = rd(rows + i * 8 + 4);
            if a == 0 || rd(a + 0xC) != AGENT_TAG || rd(a + 0x20) != 0 {
                continue;
            }
            let x = rd(a + 0x54);
            if x != 0 && rd(x) == EXECUTION {
                out.push(x);
            }
        }
    }
    out
}

/// What each of them has as one of the game's responses (its number of
/// 15: `JassSleep_PushEvents`).
pub fn responses(which: u32) -> Vec<u32> {
    all_executions().into_iter().map(|x| rd(x + ANSWERS)).filter(|a| *a != 0).map(|a| rd(a + which * 4)).collect()
}

/// A trigger's executions that run or wait now, the oldest first: their
/// ids.
fn executions(trigger: u32) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = all_executions().into_iter().filter(|&x| listens(x, ENDED, trigger)).map(|x| (rd(x + 0xC), rd(x + 0x10))).collect();
    out.sort_by_key(|&(lo, hi)| (hi, lo));
    out
}

fn is_running(c: &mut Call) -> u64 {
    let handle = c.arg(0);
    trigger(c.cpu, handle).is_some_and(|t| rd(t + RUNNING) != 0) as u64
}

/// Each execution ended: one that waits at once (its thread destroyed, its
/// end told: a trigger waiting for it goes on), one whose thread runs now
/// as that thread is next gone on with, its other actions not run.
fn interrupt(c: &mut Call) -> u64 {
    let handle = c.arg(0);
    let Some(t) = trigger(c.cpu, handle).filter(|t| rd(t + RUNNING) != 0) else { return 0 };
    for id in executions(t) {
        let Some(x) = by_id(c.cpu, id) else { continue };
        wr(x + STOPPED, 1);
        let thread = rd(x + THREAD);
        if thread != 0 && crate::jass::game::interrupt(c.cpu, thread) {
            let mut node = rd(x + ACTIONS);
            while (node as i32) > 0 {
                let action = rd(node + 8);
                // (The last reference left as it is: the action may be
                // the one that runs.)
                if action != 0 && rd(action + 4) > 1 {
                    wr(action + 4, rd(action + 4) - 1);
                }
                wr(node + 8, 0);
                node = rd(node + 4);
            }
            continue;
        }
        if thread != 0 {
            hook::call_fast(c.cpu, THREAD_DESTROY, thread, 0, &[]);
            wr(x + THREAD, 0);
        }
        hook::call_fast(c.cpu, SET_LENGTH, x + WAITS_FOR, 0, &[0]);
        hook::call_fast(c.cpu, RUN, x, 0, &[]);
    }
    0
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzGetUnitOrderCount", signature: "(Hunit;)I", handler: order_count },
    Native { name: "BlzUnitClearOrders", signature: "(Hunit;B)V", handler: clear_orders },
    Native { name: "BlzUnitForceStopOrder", signature: "(Hunit;B)V", handler: stop_order },
    Native { name: "BlzUnitInterruptAttack", signature: "(Hunit;)V", handler: interrupt_attack },
    Native { name: "BlzQueueImmediateOrderById", signature: "(Hunit;I)B", handler: queue_immediate },
    Native { name: "BlzQueuePointOrderById", signature: "(Hunit;IRR)B", handler: queue_point },
    Native { name: "BlzQueueTargetOrderById", signature: "(Hunit;IHwidget;)B", handler: queue_target },
    Native { name: "BlzQueueInstantPointOrderById", signature: "(Hunit;IRRHwidget;)B", handler: queue_instant_point },
    Native { name: "BlzQueueInstantTargetOrderById", signature: "(Hunit;IHwidget;Hwidget;)B", handler: queue_instant_target },
    Native { name: "BlzQueueBuildOrderById", signature: "(Hunit;IRR)B", handler: queue_build },
    Native { name: "BlzQueueNeutralImmediateOrderById", signature: "(Hplayer;Hunit;I)B", handler: queue_neutral_immediate },
    Native { name: "BlzQueueNeutralPointOrderById", signature: "(Hplayer;Hunit;IRR)B", handler: queue_neutral_point },
    Native { name: "BlzQueueNeutralTargetOrderById", signature: "(Hplayer;Hunit;IHwidget;)B", handler: queue_neutral_target },
    Native { name: "TriggerRegisterCommandEvent", signature: "(Htrigger;IS)Hevent;", handler: register_command },
    Native { name: "TriggerRegisterUpgradeCommandEvent", signature: "(Htrigger;I)Hevent;", handler: register_upgrade },
    Native { name: "BlzTriggerInterrupt", signature: "(Htrigger;)V", handler: interrupt },
    Native { name: "BlzTriggerIsRunning", signature: "(Htrigger;)B", handler: is_running },
];

#[cfg(test)]
#[path = "reforged_orders.test.rs"]
mod tests;
