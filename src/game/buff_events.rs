//! UjAPI's events of buffs (docs/ujapi.md): one a unit receives, one
//! refreshed, at its time's end, removed before it, stolen; on 1.26a's own
//! triggers, as a projectile's (`projectiles`).
//!
//! The game puts a buff on a unit in one place and takes it off in one
//! ([`GIVE`], [`TAKE`]); begins one again by a method of its class, each of
//! them by [`AGAIN`]. Received and refreshed are told after, all their
//! numbers there; its end before, the buff still there to be read.

use super::features::Native;
use super::reforged_abilities::{A_BUFF, FLAGS, Id, TAKE, agent, handle, id_of, is, method, rd, referred, unit_of};
use super::reforged_damage::{self as damage, BUFFS, LOADED, LOADED_EVENT, PLAYER_TELL, TOLD, UNIT_TELL};
use super::{buffs, handlelists};
use crate::cpu::{Call, Cpu};
use crate::{hook, win::heap};
use jass_vm::vm::saved;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const GIVE: u32 = 0x6F07_9CA0;
/// Spell Steal's missile come to the unit that gets the buff (thiscall: the
/// missile; the unit), the buff it carries.
const STEAL: u32 = 0x6F1E_9300;
const CARRIED: u32 = 0xE8;
/// Begun again: the method all classes come to, the classes' own over it,
/// with the bytes of the words each takes. (An aura's isn't among them: it
/// begins all its buffs again every beat.)
const AGAIN: [(u32, u16); 37] = [
    (0x6F0D_4EF0, 8),
    (0x6F08_B1F0, 12),
    (0x6F08_BE30, 16),
    (0x6F09_BF30, 20),
    (0x6F09_C570, 44),
    (0x6F09_CDC0, 32),
    (0x6F0A_0170, 12),
    (0x6F0A_06A0, 40),
    (0x6F0A_12E0, 20),
    (0x6F0D_53C0, 20),
    (0x6F0D_57E0, 12),
    (0x6F0D_5DE0, 12),
    (0x6F0D_5E10, 16),
    (0x6F0D_60A0, 8),
    (0x6F0D_6500, 16),
    (0x6F0F_0650, 24),
    (0x6F0F_3A90, 12),
    (0x6F0F_B5C0, 16),
    (0x6F0F_FE80, 28),
    (0x6F0F_FF20, 20),
    (0x6F0F_FFD0, 20),
    (0x6F11_07A0, 12),
    (0x6F11_0830, 12),
    (0x6F11_1730, 16),
    (0x6F11_7900, 20),
    (0x6F12_48D0, 36),
    (0x6F12_C690, 40),
    (0x6F12_CAF0, 24),
    (0x6F19_6FF0, 20),
    (0x6F19_9F40, 16),
    (0x6F1A_C270, 28),
    (0x6F1A_DE90, 32),
    (0x6F1B_8040, 24),
    (0x6F1D_7620, 12),
    (0x6F1D_DB50, 24),
    (0x6F1E_7F50, 12),
    (0x6F1E_81F0, 16),
];
/// It's an aura's (a method).
const M_AURA: u32 = 0x1E8;
/// A buff with a time; being taken off already.
const TIMED: u32 = 0x80;
const TAKEN: u32 = 8;
const EVENT_DATA: u32 = 0x6F3C_1D60;

#[derive(Clone, Copy)]
enum What {
    Received,
    Refreshed,
    Ended,
    Removed,
    Stolen,
}
use What::*;

const NONE: Id = (u32::MAX, u32::MAX);

/// An event told, or kept for an action that waits: whose data it is, the
/// buff, the one it was before it was stolen.
#[derive(Clone, Copy, Debug)]
struct Event {
    data: Id,
    buff: Id,
    stolen: Id,
}

#[derive(Default)]
struct Kept {
    /// What the copies being called tell of; the events told now (the last
    /// the one in all others), those after.
    telling: Vec<Event>,
    now: Vec<Event>,
    after: Vec<Event>,
    /// A buff being stolen and its unit, till that's told.
    stealing: Vec<(Id, Id)>,
    /// Those being taken off.
    taking: Vec<Id>,
    /// How many methods that begin one again run, one in another.
    again: u32,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
static HEARD: AtomicBool = AtomicBool::new(false);
static HOOKS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());
/// The copies of the game's functions that tell: five of a unit's, five of a
/// player's.
static TELLS: Mutex<[u32; 10]> = Mutex::new([0; 10]);

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(KEPT.lock().unwrap().get_or_insert_default())
}

/// The map has a trigger of them.
pub(super) fn hear() {
    if !HEARD.swap(true, Ordering::Relaxed) {
        switch();
    }
}

fn switch() {
    let on = HEARD.load(Ordering::Relaxed);
    HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
}

/// Told to a unit's player's triggers and to its own, in this order.
fn tell(cpu: &mut dyn Cpu, what: What, unit: u32, buff: u32, stolen: Option<u32>) {
    let tells = *TELLS.lock().unwrap();
    if tells[0] == 0 {
        return;
    }
    let all = [unit, buff, stolen.unwrap_or(0)];
    all.iter().for_each(|&o| damage::keep(o));
    kept(|k| k.telling.push(Event { data: NONE, buff: id_of(buff), stolen: stolen.map_or(NONE, id_of) }));
    let owner = hook::call_fast(cpu, damage::OWNER_OF, unit, 0, &[]);
    if owner != 0 {
        hook::call_fast(cpu, tells[5 + what as usize], owner, 0, &[unit, unit]);
    }
    let none = heap::alloc(4);
    super::reforged_abilities::wr(none, 0);
    hook::call_fast(cpu, tells[what as usize], unit, 0, &[none, unit]);
    heap::free(none);
    kept(|k| k.telling.pop());
    all.iter().for_each(|&o| damage::let_go(cpu, o));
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

/// The event whose action or condition runs, if it's a buff's.
fn event(cpu: &mut dyn Cpu) -> Option<Event> {
    let id = cpu.call(damage::event_id(), &[]);
    if !BUFFS.contains(&id) {
        return None;
    }
    let data = Some(cpu.call(EVENT_DATA, &[])).filter(|d| *d != 0).map(id_of)?;
    kept(|k| k.now.iter().rev().chain(&k.after).find(|e| e.data == data).copied())
}

/// One new on a unit, or begun again there: what's stolen is told stolen of
/// the unit that had it, first.
fn new(cpu: &mut dyn Cpu, what: What, id: Id, buff: u32) {
    if agent(cpu, id) != Some(buff) || !is(cpu, buff, A_BUFF) {
        return;
    }
    if let Some((old, from)) = kept(|k| k.stealing.last_mut().map(|s| std::mem::replace(s, (NONE, NONE))))
        && let (Some(old), Some(from)) = (agent(cpu, old), agent(cpu, from))
    {
        kept(|k| k.taking.push(id_of(old)));
        tell(cpu, Stolen, from, buff, Some(old));
    }
    if agent(cpu, id) != Some(buff) {
        return;
    }
    let unit = unit_of(cpu, buff);
    if unit != 0 && rd(buff + FLAGS) & TAKEN == 0 {
        tell(cpu, what, unit, buff, None);
    }
}

fn on_give(c: &mut Call, original: u32) -> u64 {
    let (unit, buff) = (c.ecx, c.arg(0));
    let id = id_of(buff);
    let r = hook::call_fast(c.cpu, original, unit, 0, &[buff]);
    new(c.cpu, Received, id, buff);
    r as u64
}

fn on_again(c: &mut Call, original: u32, words: u32) -> u64 {
    let (buff, args) = (c.ecx, (0..words).map(|i| c.arg(i)).collect::<Vec<_>>());
    let id = id_of(buff);
    kept(|k| k.again += 1);
    let r = hook::call_fast(c.cpu, original, buff, 0, &args);
    let last = kept(|k| {
        k.again = k.again.saturating_sub(1);
        k.again == 0
    });
    if last && agent(c.cpu, id) == Some(buff) && method(c.cpu, buff, M_AURA, &[]) == 0 {
        new(c.cpu, Refreshed, id, buff);
    }
    r as u64
}

fn on_take(c: &mut Call, original: u32) -> u64 {
    let (unit, buff) = (c.ecx, c.arg(0));
    if buff == 0 || rd(buff + FLAGS) & TAKEN != 0 || !is(c.cpu, buff, A_BUFF) || unit_of(c.cpu, buff) != unit {
        return hook::call_fast(c.cpu, original, unit, 0, &[buff]) as u64;
    }
    let id = id_of(buff);
    let told = kept(|k| k.taking.contains(&id));
    damage::keep(unit);
    damage::keep(buff);
    if !told {
        kept(|k| k.taking.push(id));
        let ended = rd(buff + FLAGS) & TIMED != 0 && buffs::left(c.cpu, buff) <= 0.0;
        tell(c.cpu, if ended { Ended } else { Removed }, unit, buff, None);
    }
    let r = hook::call_fast(c.cpu, original, unit, 0, &[buff]);
    if !told {
        kept(|k| k.taking.retain(|t| *t != id));
    }
    damage::let_go(c.cpu, buff);
    damage::let_go(c.cpu, unit);
    r as u64
}

fn on_steal(c: &mut Call, original: u32) -> u64 {
    let (missile, unit) = (c.ecx, c.arg(0));
    let carried = referred(c.cpu, missile + CARRIED);
    let of = carried.map(|b| (id_of(b), unit_of(c.cpu, b))).filter(|o| o.1 != 0);
    let Some((id, from)) = of else { return hook::call_fast(c.cpu, original, missile, 0, &[unit]) as u64 };
    kept(|k| k.stealing.push((id, id_of(from))));
    let r = hook::call_fast(c.cpu, original, missile, 0, &[unit]);
    kept(|k| {
        k.stealing.pop();
        k.taking.retain(|t| *t != id);
    });
    r as u64
}

// The natives.

fn give(c: &mut Call, which: fn(&Event) -> Id) -> u64 {
    let o = event(c.cpu).and_then(|e| agent(c.cpu, which(&e)));
    o.map_or(0, |o| handle(c.cpu, o))
}

fn target(c: &mut Call) -> u64 {
    let b = event(c.cpu).and_then(|e| agent(c.cpu, e.buff));
    let u = b.map(|b| unit_of(c.cpu, b)).filter(|u| *u != 0);
    handlelists::handle(c.cpu, u)
}

pub const NATIVES: &[Native] = &[
    Native { name: "GetTriggerBuff", signature: "()Hbuff;", handler: |c| give(c, |e| e.buff) },
    Native { name: "GetTriggerBuffTarget", signature: "()Hunit;", handler: target },
    Native { name: "GetSpellTargetBuff", signature: "()Hbuff;", handler: |c| give(c, |e| e.stolen) },
    Native { name: "GetSpellTargetAbility", signature: "()Hability;", handler: |c| super::unit_events::blocked(c.cpu).unwrap_or_else(|| give(c, |e| e.stolen)) },
];

// The hooks, the save.

/// Before `reforged_damage`'s: the copies are of the game's own code.
pub fn install(cpu: &mut dyn Cpu) {
    if let Err(e) = hooks(cpu) {
        log::error!("buffs' events: {e}");
    }
}

fn hooks(cpu: &mut dyn Cpu) -> std::io::Result<()> {
    let of_unit = cpu.thunk(8, Arc::new(|c: &mut Call| told(c, UNIT_TELL)))?;
    let of_player = cpu.thunk(8, Arc::new(|c: &mut Call| told(c, PLAYER_TELL)))?;
    let mut tells = [0; 10];
    for (i, (to, e)) in tells.iter_mut().zip(BUFFS).enumerate() {
        let copy = if i < 5 { damage::copy(TOLD, damage::DAMAGED, e, UNIT_TELL, of_unit) } else { damage::copy(LOADED, LOADED_EVENT, e, PLAYER_TELL, of_player) };
        *to = copy.ok_or_else(|| std::io::Error::other("the game's code isn't as known"))?;
    }
    let mut all = vec![buffs::before(cpu, GIVE, 4, on_give)?, buffs::before(cpu, TAKE, 4, on_take)?, buffs::before(cpu, STEAL, 4, on_steal)?];
    for (at, pop) in AGAIN {
        all.push(buffs::before(cpu, at, pop, move |c, o| on_again(c, o, pop as u32 / 4))?);
    }
    *TELLS.lock().unwrap() = tells;
    *HOOKS.lock().unwrap() = all;
    Ok(())
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    KEPT.lock().unwrap().take();
    HEARD.store(false, Ordering::Relaxed);
    switch();
}

pub fn save(w: &mut Vec<u8>) {
    saved::u32(w, HEARD.load(Ordering::Relaxed) as u32);
    let after = kept(|k| k.after.clone());
    saved::u32(w, after.len() as u32);
    for e in after {
        [e.data, e.buff, e.stolen].into_iter().for_each(|id| [id.0, id.1].into_iter().for_each(|v| saved::u32(w, v)));
    }
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    forget();
    HEARD.store(r.u32()? != 0, Ordering::Relaxed);
    for _ in 0..r.u32()? {
        let mut id = || Ok::<_, String>((r.u32()?, r.u32()?));
        let e = Event { data: id()?, buff: id()?, stolen: id()? };
        kept(|k| k.after.push(e));
    }
    switch();
    Ok(())
}
