//! UjAPI's orders of abilities (docs/ujapi.md): a spell answers to another
//! order than its class's, or to none.
//!
//! A spell's class says its order by a method (+0x308: most a function of
//! `mov eax, the order; ret`, one for all of an order's), asked for at each
//! turn: to take an order, to carry it out, for the card's button. It's
//! hooked once an ability of it is given another order or taken its own away,
//! so the game pays nothing till then. One taken away is said no order only
//! as a unit's asked whether it can be given one (seven functions, by what the
//! order's to): what's being cast goes on.
//!
//! Where ours isn't UjAPI's: `GetAbilityOrderId` gives the order that was set
//! (its the class's still); an ability that's no spell has no order (its
//! falls of an aura, an inventory, the attack).

use super::features::Native;
use super::reforged_abilities::{self as abilities, A_SPELL, Id, agent, id_of, is, of_handle, rd};
use crate::cpu::{Call, Cpu, Handler};
use crate::hook::{self, Switch};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const M_ORDER: u32 = 0x308;
/// Whether a unit's abilities take an order (thiscall: the order, ...; 0 it
/// can be given): to a place, a target, a target or a place with an item,
/// (two of an inventory's alone), at once. How many bytes they pop.
const TAKES: [(u32, u16); 7] = [(0x6F28_44D0, 12), (0x6F27_9560, 20), (0x6F27_9630, 16), (0x6F27_9720, 24), (0x6F27_9800, 20), (0x6F27_98D0, 16), (0x6F27_99C0, 20)];

/// Its order in place of its class's; how often it's been taken away.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Own {
    order: Option<u32>,
    off: u32,
}

static KEPT: Mutex<BTreeMap<Id, Own>> = Mutex::new(BTreeMap::new());
/// The classes' methods hooked, those of units.
static SAY: Mutex<BTreeMap<u32, Switch>> = Mutex::new(BTreeMap::new());
static ASK: Mutex<Vec<Switch>> = Mutex::new(Vec::new());
/// How many of those of units are asking now.
static ASKING: AtomicU32 = AtomicU32::new(0);

fn hooked(cpu: &mut dyn Cpu, at: u32, pop: u16, f: fn(&mut Call, u32) -> u64) -> Option<Switch> {
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler: Handler = Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)));
    let sw = hook::switchable(cpu, at, pop, handler, false).inspect_err(|e| log::error!("abilities' orders: the hook at {at:#x}: {e}")).ok()?;
    original.store(sw.original, Ordering::Relaxed);
    Some(sw)
}

fn on_say(c: &mut Call, original: u32) -> u64 {
    let this = c.ecx;
    let own = KEPT.lock().unwrap().get(&id_of(this)).copied().unwrap_or_default();
    if own.off > 0 && ASKING.load(Ordering::Relaxed) > 0 {
        return 0;
    }
    own.order.unwrap_or_else(|| hook::call_fast(c.cpu, original, this, 0, &[])) as u64
}

fn on_ask<const N: usize>(c: &mut Call, original: u32) -> u64 {
    let (this, args) = (c.ecx, c.args()[..N].to_vec());
    ASKING.fetch_add(1, Ordering::Relaxed);
    let r = hook::call_fast(c.cpu, original, this, 0, &args);
    ASKING.fetch_sub(1, Ordering::Relaxed);
    r as u64
}

/// An ability's method hooked, and a unit's, those not yet.
fn listen(cpu: &mut dyn Cpu, a: u32) {
    let at = rd(rd(a) + M_ORDER);
    if !SAY.lock().unwrap().contains_key(&at) {
        if let Some(s) = hooked(cpu, at, 0, on_say) {
            SAY.lock().unwrap().insert(at, s);
        }
    }
    if ASK.lock().unwrap().is_empty() {
        let all = TAKES.iter().filter_map(|&(at, pop)| {
            hooked(cpu, at, pop, match pop {
                12 => on_ask::<3>,
                16 => on_ask::<4>,
                20 => on_ask::<5>,
                _ => on_ask::<6>,
            })
        });
        *ASK.lock().unwrap() = all.collect();
    }
}

fn switch(say: bool, ask: bool) {
    SAY.lock().unwrap().values().for_each(|s| hook::set_switch(s, say));
    ASK.lock().unwrap().iter().for_each(|s| hook::set_switch(s, ask));
}

/// On while there's something to say.
fn settle() {
    let k = KEPT.lock().unwrap();
    let (say, ask) = (!k.is_empty(), k.values().any(|o| o.off > 0));
    drop(k);
    switch(say, ask);
}

fn change(cpu: &mut dyn Cpu, a: u32, f: impl FnOnce(&mut Own)) {
    listen(cpu, a);
    {
        let mut k = KEPT.lock().unwrap();
        // (Those gone since.)
        k.retain(|id, _| super::handlelists::live(*id).is_some());
        let own = k.entry(id_of(a)).or_default();
        f(own);
        if *own == Own::default() {
            k.remove(&id_of(a));
        }
    }
    settle();
}

fn spell(c: &mut Call) -> Option<u32> {
    of_handle(c).filter(|&a| is(c.cpu, a, A_SPELL))
}

fn get(c: &mut Call) -> u64 {
    spell(c).map_or(0, |a| abilities::method(c.cpu, a, M_ORDER, &[])) as u64
}

/// (0: its class's.)
fn set(c: &mut Call) -> u64 {
    let order = Some(c.arg(1)).filter(|&o| o != 0);
    if let Some(a) = spell(c) {
        change(c.cpu, a, |o| o.order = order);
    }
    0
}

fn reset(c: &mut Call) -> u64 {
    if let Some(a) = spell(c) {
        change(c.cpu, a, |o| o.order = None);
    }
    0
}

fn is_on(c: &mut Call) -> u64 {
    spell(c).is_some_and(|a| KEPT.lock().unwrap().get(&id_of(a)).is_none_or(|o| o.off == 0)) as u64
}

/// As often on as it was off.
fn set_on(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(a) = spell(c) {
        count_off(c.cpu, a, !on);
    }
    0
}

/// A spell's order taken away once more, or once less.
pub(super) fn count_off(cpu: &mut dyn Cpu, a: u32, off: bool) {
    change(cpu, a, |o| o.off = if off { o.off + 1 } else { o.off.saturating_sub(1) });
}

/// Another game: nothing kept.
pub fn forget() {
    KEPT.lock().unwrap().clear();
    ASKING.store(0, Ordering::Relaxed);
    switch(false, false);
}

pub fn save(w: &mut Vec<u8>) {
    let k = KEPT.lock().unwrap();
    saved::u32(w, k.len() as u32);
    for (id, o) in k.iter() {
        for v in [id.0, id.1, o.order.unwrap_or(0), o.off] {
            saved::u32(w, v);
        }
    }
}

pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let own = Own { order: Some(r.u32()?).filter(|&o| o != 0), off: r.u32()? };
        // (One removed before the save.)
        if let Some(a) = agent(cpu, id) {
            listen(cpu, a);
            KEPT.lock().unwrap().insert(id, own);
        }
    }
    settle();
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "GetAbilityOrderId", signature: "(Hability;)I", handler: get },
    Native { name: "SetAbilityOrderId", signature: "(Hability;I)V", handler: set },
    Native { name: "ResetAbilityOrder", signature: "(Hability;)V", handler: reset },
    Native { name: "IsAbilityOrderEnabled", signature: "(Hability;)B", handler: is_on },
    Native { name: "SetAbilityOrderEnabled", signature: "(Hability;B)V", handler: set_on },
];
