//! Reforged's natives and events of damage, on 1.26a's (docs/reforged-api.md).
//!
//! A unit takes damage in one function of the game's (`TAKE`): a record of
//! it (who, how much, its types, `Record` below), then the immunities, the
//! armour and the types' tables, then EVENT_UNIT_DAMAGED told (`TOLD`) and
//! the life taken. So:
//!
//! - DAMAGING is told at `TAKE`'s start, the record the event's to change:
//!   all that follows goes by what's left there.
//!   What's set to 0 or less there is told no more, a negative one heals.
//! - DAMAGED's amount is `TOLD`'s argument, a place the life taken is read
//!   from after it.
//!
//! The events themselves are the game's, of numbers it keeps lists of (and
//! saves them, their triggers with them) and tells nothing by: a unit's 281,
//! a player's 279, 280. The natives that register a trigger and
//! GetTriggerEventId take and give Reforged's numbers for them; what tells
//! them is a copy of the game's own that tells EVENT_UNIT_DAMAGED and
//! EVENT_PLAYER_UNIT_LOADED, its number another.
//!
//! What costs: `TAKE`, `TOLD` are hooked while a map has a trigger of the
//! new events (or a player's handicap); else only an EVENT_UNIT_DAMAGED
//! that's told to a trigger comes by here.

use super::{unit_events, widget_events};
use crate::cpu::{Call, Cpu, Handler};
use crate::game::features::Native;
use crate::{hook, mem};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// CUnit's damage taken (thiscall: how much of it was (a real's place), the
/// record, two more; pops 16).
const TAKE: u32 = 0x6F2A_40D0;
/// EVENT_UNIT_DAMAGED told, if a trigger is there for it (thiscall: the
/// amount's place, the source; pops 8; the caller's EDI the record).
pub(super) const TOLD: u32 = 0x6F29_6D10;
/// Its call that tells the unit's triggers (`UNIT_TELL`).
const TOLD_CALL: u32 = 0x6F29_6DF2;
/// EVENT_PLAYER_UNIT_LOADED told (thiscall: the player; the unit, another).
pub(super) const LOADED: u32 = 0x6F41_D1D0;
/// A unit's, a player's event told (thiscall: the number, its data; pops 8).
pub(super) const UNIT_TELL: u32 = 0x6F28_5E10;
pub(super) const PLAYER_TELL: u32 = 0x6F41_6BA0;
/// The numbers these events have in the game (its own from 0x80200): the
/// game's own events, and the free ones ours take.
const EVENTS: u32 = 0x8_0200;
pub(super) const LOADED_EVENT: u32 = 51;
pub(super) const DAMAGED: u32 = 52;
const PLAYER_DAMAGED: u32 = 279;
const PLAYER_DAMAGING: u32 = 280;
const DAMAGING: u32 = 281;
/// Reforged's numbers and the game's for them.
const NUMBERS: [(u32, u32); 25] = [
    (308, PLAYER_DAMAGED),
    (315, PLAYER_DAMAGING),
    (314, DAMAGING),
    (320, EQUIP.0),
    (321, EQUIP.1),
    (322, UNEQUIP.0),
    (323, UNEQUIP.1),
    (297, MOVE.0),
    (280, MOVE.1),
    (318, STACK.0),
    (319, STACK.1),
    // UjAPI's.
    (610, PROJECTILES[0]),
    (611, PROJECTILES[1]),
    (600, PROJECTILES[2]),
    (601, PROJECTILES[3]),
    (510, BUFFS[0]),
    (511, BUFFS[1]),
    (512, BUFFS[2]),
    (518, BUFFS[3]),
    (522, BUFFS[4]),
    (500, BUFFS[5]),
    (501, BUFFS[6]),
    (502, BUFFS[7]),
    (508, BUFFS[8]),
    (520, BUFFS[9]),
];
/// An item worn, no more worn (`reforged_equipment.rs`): the unit's, the
/// player's.
pub(super) const EQUIP: (u32, u32) = (282, 278);
pub(super) const UNEQUIP: (u32, u32) = (283, 285);
/// A projectile launched, its hit (`projectiles.rs`): its source's, the
/// source's player's.
pub(super) const PROJECTILES: [u32; 4] = [296, 297, 298, 299];
/// A buff received, refreshed, at its time's end, removed, stolen
/// (`buff_events.rs`): its unit's, the unit's player's. (Apart from Reforged's
/// own numbers over 300.)
pub(super) const BUFFS: [u32; 10] = [340, 341, 342, 343, 344, 345, 346, 347, 348, 349];
/// An item moved to another slot, put over another (`item_stacks.rs`): the
/// unit's, the player's.
pub(super) const MOVE: (u32, u32) = (350, 351);
pub(super) const STACK: (u32, u32) = (352, 353);
const LAST_OF_PLAYER: u32 = unit_events::LAST;
const LAST_OF_UNIT: u32 = unit_events::LAST - 1;
/// The players' events saved with them (thiscall: the stream), as far as the
/// game knows of any: ours over that go after its own, on our VM.
const SAVE_PLAYER: u32 = 0x6F41_5BF0;
const LOAD_PLAYER: u32 = 0x6F41_9720;
const M_SAVE_EVENT: u32 = 0x50;
const M_LOAD_EVENT: u32 = 0x54;
const PLAYERS_OWN: [u32; 10] = [UNEQUIP.1, PROJECTILES[2], PROJECTILES[3], BUFFS[5], BUFFS[6], BUFFS[7], BUFFS[8], BUFFS[9], MOVE.1, STACK.1];
/// The units' the same: the game knows of those to 297.
const SAVE_UNIT: u32 = 0x6F27_8660;
const LOAD_UNIT: u32 = 0x6F29_0850;
const UNITS_OWN: [u32; 7] = [BUFFS[0], BUFFS[1], BUFFS[2], BUFFS[3], BUFFS[4], MOVE.0, STACK.0];
/// Where a player's event is asked to be under 0x119 (`cmp ecx, 0xB`): ours
/// are over it. And as one's told, whether it's of a unit (`mov edx, 0xB`).
const PLAYER_EVENTS: u32 = 0x6F3D_1E34;
const PLAYER_EVENTS_TOLD: u32 = 0x6F43_7125;
/// The same of a unit's, those from 0x11E (`mov edx, 0xB`), and the last the
/// game itself takes.
const UNIT_EVENTS: u32 = 0x6F3B_120E;
const UNIT_EVENTS_END: u32 = 0x129;

/// The game's natives (cdecl).
const REGISTER_UNIT_EVENT: u32 = 0x6F3D_23B0;
const REGISTER_PLAYER_UNIT_EVENT: u32 = 0x6F3D_1DD0;
const GET_TRIGGER_EVENT_ID: u32 = 0x6F3B_B2C0;
const GET_TRIGGER_UNIT: u32 = 0x6F3B_B240;
const GET_EVENT_DAMAGE: u32 = 0x6F3C_3C40;
const GET_EVENT_DAMAGE_SOURCE: u32 = 0x6F3C_3C60;
/// The event's data as an object (0 none).
const EVENT_DATA: u32 = 0x6F3C_1D60;
/// A unit, a player by its handle (fastcall; 0 none); a unit's owner.
const UNIT_OF: u32 = 0x6F3B_DCB0;
const PLAYER_OF: u32 = 0x6F3B_D4D0;
pub(super) const OWNER_OF: u32 = 0x6F28_34E0;
/// The script's state (fastcall: the game, `[GAME]`), a script's handle of
/// an agent by it (thiscall: the agent, 0).
const SCRIPT_STATE: u32 = 0x6F3A_8060;
const GAME: u32 = 0x6FAB_65F4;
const HANDLE_OF: u32 = 0x6F43_0C80;
/// An agent's id written (thiscall: where, the agent), the agent by one
/// (thiscall: where; 0 gone).
const ID_OF: u32 = 0x6F04_19C0;
const AGENT_OF: u32 = 0x6F47_86B0;
/// The game's zero (what `TOLD` is given where nothing is done).
const ZERO: u32 = 0x6FAA_E470;

/// A damage's record: the source, the weapon's type, the flags, the amount,
/// 1 << the damage's type, the part of the amount an ability has added
/// (`Damage_AddExtra`: a critical strike's, an orb's) and 1 << its type, the
/// attack's type.
mod record {
    pub const SOURCE: u32 = 0;
    pub const WEAPON: u32 = 4;
    pub const FLAGS: u32 = 0xC;
    pub const AMOUNT: u32 = 0x10;
    pub const DAMAGE: u32 = 0x14;
    pub const EXTRA: u32 = 0x18;
    pub const EXTRA_TYPE: u32 = 0x1C;
    pub const ATTACK: u32 = 0x20;
}
/// Its flag of an attack; ours of UnitDamageTarget's, whose damage is no
/// attack for BlzGetEventIsAttack though the game counts it as one (its
/// instruction that sets the flag has both: a bit the game has no use of).
pub(super) const IS_ATTACK: u32 = 0x100;
const IS_RANGED: u32 = 1;
/// The type of the part added by a critical strike and by a blow out of
/// Wind Walk, the two whose numbers the game shows red: no other has it.
const CRITICAL: u32 = 1 << 17;
const BY_SCRIPT: u32 = 0x4000_0000;
const SCRIPT_ATTACK: u32 = 0x6F3C_889F;
/// How many attack's, damage's, weapon's types there are. (UnitDamageTarget
/// takes an eighth attack's, for which the game reads past its table.)
pub(super) const ATTACKS: u32 = 7;
pub(super) const DAMAGES: u32 = 32;
pub(super) const WEAPONS: u32 = 25;

/// CUnit's flags: 0x100 dead or gone. Life added to it (its vtable's,
/// thiscall: how much it got (a real's place), how much).
const UNIT_FLAGS: u32 = 0x5C;
const DEAD: u32 = 0x100;
const ADD_LIFE: u32 = 0x128;
/// CPlayer's number (a byte).
const PLAYER_NUMBER: u32 = 0x30;
/// The amount in EVENT_UNIT_DAMAGED's data; the other unit's id in
/// EVENT_PLAYER_UNIT_LOADED's.
const DATA_AMOUNT: u32 = 0x30;
const PLAYER_DATA_SOURCE: u32 = 0x38;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

/// What the natives say of a damage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Damage {
    /// The amount's bits.
    amount: u32,
    attack: u32,
    damage: u32,
    weapon: u32,
    is_attack: bool,
    /// The record's: 1 << each type, its flags; the amount before the
    /// armour and the types.
    types: u32,
    flags: u32,
    before: u32,
    /// The part an ability added, its type's bit, the part before the armour.
    extra: u32,
    extra_type: u32,
    extra_before: u32,
}

/// An event being told: its data, its damage's record and the place of its
/// amount, which are the game's to read after it.
#[derive(Clone, Copy, Debug)]
struct Now {
    data: u32,
    record: u32,
    amount: u32,
}

impl Now {
    fn read(&self) -> Damage {
        let r = self.record;
        // (As the armour's told of it, nothing has been taken off.)
        let (before, extra_before) =
            BEFORE.lock().unwrap().iter().rev().find(|b| b.record == r).map_or((rd(self.amount), rd(r + record::EXTRA)), |b| (b.amount, b.extra));
        Damage {
            amount: rd(self.amount),
            attack: rd(r + record::ATTACK),
            damage: rd(r + record::DAMAGE).trailing_zeros() % 32,
            weapon: rd(r + record::WEAPON),
            is_attack: rd(r + record::FLAGS) & (IS_ATTACK | BY_SCRIPT) == IS_ATTACK,
            types: rd(r + record::DAMAGE),
            flags: rd(r + record::FLAGS),
            before,
            extra: rd(r + record::EXTRA),
            extra_type: rd(r + record::EXTRA_TYPE),
            extra_before,
        }
    }
}

/// One in another's action: the last.
static NOW: Mutex<Vec<Now>> = Mutex::new(Vec::new());
/// Those told whose data someone still has (an action that waits): by its
/// agent's id, for what the natives say after the wait.
static AFTER: Mutex<Vec<((u32, u32), Damage)>> = Mutex::new(Vec::new());

/// The records of damages a DAMAGING's action set to 0 or less: DAMAGED isn't
/// told of them.
static SILENT: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// A damage past `TAKE`'s start: its record, the amount it was given and the
/// part of it an ability added.
struct Before {
    record: u32,
    amount: u32,
    extra: u32,
}
static BEFORE: Mutex<Vec<Before>> = Mutex::new(Vec::new());

/// One of `BEFORE`, till the damage is done (or an exception caught past it).
struct Given;

impl Given {
    fn new(record: u32) -> Given {
        BEFORE.lock().unwrap().push(Before { record, amount: rd(record + record::AMOUNT), extra: rd(record + record::EXTRA) });
        Given
    }
}

impl Drop for Given {
    fn drop(&mut self) {
        BEFORE.lock().unwrap().pop();
    }
}

/// The players' handicaps of damage, their bits.
const ONE: u32 = 0x3F80_0000;
static HANDICAPS: Mutex<[u32; 16]> = Mutex::new([ONE; 16]);
/// What the map has triggers of: these bits.
const HEARD_DAMAGING: u32 = 1;
const HEARD_PLAYER_DAMAGED: u32 = 2;
/// EVENT_UNIT_DAMAGED on our VM: for the amount before the armour.
const HEARD_DAMAGED: u32 = 4;
/// Widgets' damages (`widget_events`).
const HEARD_WIDGETS: u32 = 8;
static HEARD: AtomicU32 = AtomicU32::new(0);

struct Hooks {
    take: hook::Switch,
    told: hook::Switch,
    /// GetEventDamage and its source of a player's event.
    natives: Vec<hook::Switch>,
    /// The copies that tell ours.
    damaging: u32,
    player_damaging: u32,
    player_damaged: u32,
    /// 16 bytes of the guest's for a call's results.
    scratch: u32,
}
static HOOKS: OnceLock<Hooks> = OnceLock::new();

/// The hooks on for what the map has.
fn switch() {
    let Some(h) = HOOKS.get() else { return };
    let heard = HEARD.load(Ordering::Relaxed);
    let handicapped = HANDICAPS.lock().unwrap().iter().any(|x| *x != ONE);
    hook::set_switch(&h.take, heard & (HEARD_DAMAGING | HEARD_DAMAGED | HEARD_WIDGETS) != 0 || handicapped);
    let heard = heard & (HEARD_DAMAGING | HEARD_PLAYER_DAMAGED | HEARD_WIDGETS) != 0;
    hook::set_switch(&h.told, heard);
    for s in &h.natives {
        hook::set_switch(s, heard);
    }
}

fn hear(bits: u32) {
    if HEARD.fetch_or(bits, Ordering::Relaxed) & bits != bits {
        switch();
    }
}

/// Whether the map has triggers of widgets' damages.
pub(super) fn hear_widgets(on: bool) {
    let was = if on { HEARD.fetch_or(HEARD_WIDGETS, Ordering::Relaxed) } else { HEARD.fetch_and(!HEARD_WIDGETS, Ordering::Relaxed) };
    if (was & HEARD_WIDGETS != 0) != on {
        switch();
    }
}

/// A widget's damage told to `widget_events`' triggers. (No data of the
/// game's: 0, the natives' answer while it's told only.)
fn tell_widget(cpu: &mut dyn Cpu, before: bool, widget: u32, record: u32, amount: u32) {
    if HEARD.load(Ordering::Relaxed) & HEARD_WIDGETS != 0 {
        NOW.lock().unwrap().push(Now { data: 0, record, amount });
        let told = Told;
        widget_events::damage(cpu, before, widget, rd(record + record::SOURCE));
        drop(told);
    }
}

/// An item's, a destructable's damage: before it's taken, and as it is if
/// something's left of it.
pub(super) fn widget_taken(cpu: &mut dyn Cpu, widget: u32, record: u32) {
    let amount = record + record::AMOUNT;
    let source = rd(record + record::SOURCE);
    keep(source);
    let _given = Given::new(record);
    tell_widget(cpu, true, widget, record, amount);
    if f32::from_bits(rd(amount)) > 0.0 {
        tell_widget(cpu, false, widget, record, amount);
    }
    let_go(cpu, source);
}

/// A new game: nothing of the last's.
pub fn forget() {
    NOW.lock().unwrap().clear();
    AFTER.lock().unwrap().clear();
    SILENT.lock().unwrap().clear();
    BEFORE.lock().unwrap().clear();
    *HANDICAPS.lock().unwrap() = [ONE; 16];
    HEARD.store(0, Ordering::Relaxed);
    switch();
}

pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    saved::u32(w, HEARD.load(Ordering::Relaxed));
    HANDICAPS.lock().unwrap().iter().for_each(|h| saved::u32(w, *h));
    let after = AFTER.lock().unwrap();
    saved::u32(w, after.len() as u32);
    for ((a, b), d) in after.iter() {
        for x in [*a, *b, d.amount, d.attack, d.damage, d.weapon, d.is_attack as u32, d.types, d.flags, d.before, d.extra, d.extra_type, d.extra_before] {
            saved::u32(w, x);
        }
    }
}

/// `whole`: with the record's own (since a save's version 16), `extra`: with
/// the part added (since 27).
pub fn load(r: &mut jass_vm::vm::saved::Reader, whole: bool, extra: bool) -> Result<(), String> {
    forget();
    HEARD.store(r.u32()?, Ordering::Relaxed);
    for i in 0..16 {
        let v = r.u32()?;
        HANDICAPS.lock().unwrap()[i] = v;
    }
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let mut d = Damage { amount: r.u32()?, attack: r.u32()?, damage: r.u32()?, weapon: r.u32()?, is_attack: r.u32()? != 0, ..Default::default() };
        (d.types, d.before) = (1 << (d.damage % 32), d.amount);
        if whole {
            (d.types, d.flags, d.before) = (r.u32()?, r.u32()?, r.u32()?);
        }
        if extra {
            (d.extra, d.extra_type, d.extra_before) = (r.u32()?, r.u32()?, r.u32()?);
        }
        AFTER.lock().unwrap().push((id, d));
    }
    switch();
    Ok(())
}

fn id_of(cpu: &mut dyn Cpu, scratch: u32, agent: u32) -> (u32, u32) {
    hook::call_fast(cpu, ID_OF, scratch, 0, &[agent]);
    (rd(scratch), rd(scratch + 4))
}

fn agent_of(cpu: &mut dyn Cpu, scratch: u32, id: (u32, u32)) -> u32 {
    if id.0 & id.1 == u32::MAX {
        return 0;
    }
    wr(scratch, id.0);
    wr(scratch + 4, id.1);
    hook::call_fast(cpu, AGENT_OF, scratch, 0, &[])
}

/// Taken off when it's told, or left (an exception caught past it).
struct Told;

impl Drop for Told {
    fn drop(&mut self) {
        NOW.lock().unwrap().pop();
    }
}

/// An event told to its triggers (`tell`: the game's), its damage's the
/// natives' meanwhile.
fn tell(cpu: &mut dyn Cpu, tell: u32, who: u32, event: u32, now: Now) -> u32 {
    let references = rd(now.data + 4);
    NOW.lock().unwrap().push(now);
    let told = Told;
    let r = hook::call_fast(cpu, tell, who, 0, &[event, now.data]);
    let left = now.read();
    drop(told);
    // An action that waits keeps the event's data.
    if rd(now.data + 4) > references
        && let Some(h) = HOOKS.get()
    {
        let mut gone: Vec<(u32, u32)> = AFTER.lock().unwrap().iter().map(|(id, _)| *id).collect();
        gone.retain(|id| agent_of(cpu, h.scratch, *id) == 0);
        let id = id_of(cpu, h.scratch, now.data);
        let mut after = AFTER.lock().unwrap();
        after.retain(|(x, _)| !gone.contains(x) && *x != id);
        after.push((id, left));
    }
    r
}

/// An object kept while its event is told: a trigger may remove it.
pub(super) fn keep(object: u32) {
    if object != 0 {
        wr(object + 4, rd(object + 4) + 1);
    }
}

pub(super) fn let_go(cpu: &mut dyn Cpu, object: u32) {
    if object != 0 {
        let n = rd(object + 4) - 1;
        wr(object + 4, n);
        if n == 0 {
            hook::call_fast(cpu, rd(rd(object)), object, 0, &[]);
        }
    }
}

/// What the copies being called tell of: the record, the amount's place.
static COPIED: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

/// A copy of the game's called to tell an event of a damage: the record and
/// the amount's place for its `told_by_copy`.
fn call_copy(cpu: &mut dyn Cpu, copy: u32, who: u32, args: &[u32], of: (u32, u32)) {
    COPIED.lock().unwrap().push(of);
    hook::call_fast(cpu, copy, who, 0, args);
    COPIED.lock().unwrap().pop();
}

fn taken(c: &mut Call, h: &Hooks) -> u64 {
    let unit = c.ecx;
    let [out, record, a, b, ..] = c.args();
    let original = h.take.original;
    if rd(unit + UNIT_FLAGS) & DEAD != 0 {
        return hook::call_fast(c.cpu, original, unit, 0, &[out, record, a, b]) as u64;
    }
    let amount = record + record::AMOUNT;
    let source = rd(record + record::SOURCE);
    if source != 0 {
        let owner = hook::call_fast(c.cpu, OWNER_OF, source, 0, &[]);
        if owner != 0 {
            let handicap = HANDICAPS.lock().unwrap()[(rd(owner + PLAYER_NUMBER) & 0xF) as usize];
            if handicap != ONE {
                for at in [amount, record + record::EXTRA] {
                    wr(at, (f32::from_bits(rd(at)) * f32::from_bits(handicap)).to_bits());
                }
            }
        }
    }
    if HEARD.load(Ordering::Relaxed) & (HEARD_DAMAGING | HEARD_WIDGETS) != 0 {
        let before = f32::from_bits(rd(amount));
        keep(unit);
        keep(source);
        let owner = hook::call_fast(c.cpu, OWNER_OF, unit, 0, &[]);
        if owner != 0 {
            call_copy(c.cpu, h.player_damaging, owner, &[unit, source], (record, amount));
        }
        call_copy(c.cpu, h.damaging, unit, &[amount, source], (record, amount));
        tell_widget(c.cpu, true, unit, record, amount);
        let left = f32::from_bits(rd(amount));
        let silent = left <= 0.0 && left != before;
        if silent {
            wr(amount, 0);
            SILENT.lock().unwrap().push(record);
        }
        let given = Given::new(record);
        let r = hook::call_fast(c.cpu, original, unit, 0, &[out, record, a, b]);
        drop(given);
        if silent {
            SILENT.lock().unwrap().pop();
            if left < 0.0 && rd(unit + UNIT_FLAGS) & DEAD == 0 {
                add_life(c.cpu, h.scratch, unit, -left);
            }
        }
        let_go(c.cpu, source);
        let_go(c.cpu, unit);
        return r as u64;
    }
    let _given = Given::new(record);
    hook::call_fast(c.cpu, original, unit, 0, &[out, record, a, b]) as u64
}

/// `TOLD` where a map has a trigger of ours: the player's DAMAGED first (as
/// UjAPI has them); nothing of what DAMAGING blocked.
fn told(c: &mut Call, h: &Hooks) -> u64 {
    let (unit, record) = (c.ecx, c.edi);
    let [mut amount, source, ..] = c.args();
    if SILENT.lock().unwrap().contains(&record) {
        return 0;
    }
    // Nothing's done, said by the game's zero itself: what's written there
    // is nobody's.
    let mut own = 0;
    if amount == ZERO {
        own = crate::win::heap::alloc(4);
        wr(own, 0);
        amount = own;
    }
    let owner = if HEARD.load(Ordering::Relaxed) & HEARD_PLAYER_DAMAGED != 0 { hook::call_fast(c.cpu, OWNER_OF, unit, 0, &[]) } else { 0 };
    if owner != 0 {
        call_copy(c.cpu, h.player_damaged, owner, &[unit, source], (record, amount));
    }
    let regs = hook::Regs32 { ecx: unit, edx: c.edx, ebx: amount, esi: c.esi, edi: record };
    let r = hook::call_regs(c.cpu, h.told.original, regs, &[amount, source]);
    tell_widget(c.cpu, false, unit, record, amount);
    if own != 0 {
        crate::win::heap::free(own);
    }
    r as u64
}

/// The game's EVENT_UNIT_DAMAGED told to the unit's triggers (`TOLD_CALL`):
/// the record is `TOLD`'s caller's EDI, the amount's place its EBX, kept by
/// it on the stack above the call's arguments and a cookie.
fn told_by_game(c: &mut Call) -> u64 {
    let [event, data, _, record, _, amount, ..] = c.args();
    let mut now = Now { data, record, amount };
    // (What's written there is nobody's, as in `told`.)
    let mut own = 0;
    if amount == ZERO {
        own = crate::win::heap::alloc(4);
        wr(own, 0);
        now.amount = own;
    }
    let r = tell(c.cpu, UNIT_TELL, c.ecx, event, now);
    if own != 0 {
        crate::win::heap::free(own);
    }
    r as u64
}

/// A copy's call that tells: who's told by `original`.
fn told_by_copy(c: &mut Call, original: u32) -> u64 {
    let [event, data, ..] = c.args();
    // (Let go before the triggers: a damage of theirs comes here too.)
    let of = COPIED.lock().unwrap().last().copied();
    match of {
        Some((record, amount)) => tell(c.cpu, original, c.ecx, event, Now { data, record, amount }) as u64,
        None => hook::call_fast(c.cpu, original, c.ecx, 0, &[event, data]) as u64,
    }
}

/// The event whose action or condition runs, if it's a damage's: its
/// number of the game's, its data.
fn event(cpu: &mut dyn Cpu) -> Option<(u32, u32)> {
    let id = cpu.call(HOOKS_EVENT_ID.load(Ordering::Relaxed), &[]);
    if widget_events::of_damage(id) {
        return now(0).map(|_| (id, 0));
    }
    if ![DAMAGED, DAMAGING, PLAYER_DAMAGED, PLAYER_DAMAGING].contains(&id) {
        return None;
    }
    Some((id, cpu.call(EVENT_DATA, &[]))).filter(|(_, data)| *data != 0)
}
/// GetTriggerEventId's own number of the event running.
pub(super) fn event_id() -> u32 {
    HOOKS_EVENT_ID.load(Ordering::Relaxed)
}
static HOOKS_EVENT_ID: AtomicU32 = AtomicU32::new(GET_TRIGGER_EVENT_ID);

fn now(data: u32) -> Option<Now> {
    NOW.lock().unwrap().iter().rev().find(|n| n.data == data).copied()
}

/// What's said of the event's damage: as it's now, or as it was left.
fn damage(cpu: &mut dyn Cpu) -> Option<Damage> {
    let (_, data) = event(cpu)?;
    if let Some(n) = now(data) {
        return Some(n.read());
    }
    if data == 0 {
        return None;
    }
    let scratch = HOOKS.get()?.scratch;
    let id = id_of(cpu, scratch, data);
    AFTER.lock().unwrap().iter().find(|(x, _)| *x == id).map(|(_, d)| *d)
}

/// The event being told, to be changed.
fn changed(cpu: &mut dyn Cpu) -> Option<(u32, Now)> {
    let (id, data) = event(cpu)?;
    Some((id, now(data)?))
}

fn get_handicap(c: &mut Call) -> u64 {
    let player = c.arg(0);
    let p = hook::call_fast(c.cpu, PLAYER_OF, player, 0, &[]);
    if p == 0 { 0 } else { HANDICAPS.lock().unwrap()[(rd(p + PLAYER_NUMBER) & 0xF) as usize] as u64 }
}

fn set_handicap(c: &mut Call) -> u64 {
    let (player, to) = (c.arg(0), rd(c.arg(1)));
    let p = hook::call_fast(c.cpu, PLAYER_OF, player, 0, &[]);
    if p != 0 && f32::from_bits(to).is_finite() {
        HANDICAPS.lock().unwrap()[(rd(p + PLAYER_NUMBER) & 0xF) as usize] = to;
        switch();
    }
    0
}

fn target(c: &mut Call) -> u64 {
    if event(c.cpu).is_none() { 0 } else { c.cpu.call(GET_TRIGGER_UNIT, &[]) as u64 }
}

fn attack_type(c: &mut Call) -> u64 {
    damage(c.cpu).map_or(0, |d| d.attack) as u64
}

fn damage_type(c: &mut Call) -> u64 {
    damage(c.cpu).map_or(0, |d| d.damage) as u64
}

fn weapon_type(c: &mut Call) -> u64 {
    damage(c.cpu).map_or(0, |d| d.weapon) as u64
}

fn is_attack(c: &mut Call) -> u64 {
    damage(c.cpu).is_some_and(|d| d.is_attack) as u64
}

fn set_damage(c: &mut Call) -> u64 {
    let to = rd(c.arg(0));
    if f32::from_bits(to).is_finite()
        && let Some((id, n)) = changed(c.cpu)
    {
        set_amount(id, n, to);
    }
    0
}

fn set_amount(id: u32, n: Now, to: u32) {
    wr(n.amount, to);
    // What GetEventDamage reads.
    if matches!(id, DAMAGED | DAMAGING) {
        wr(n.data + DATA_AMOUNT, to);
    }
}

/// A type of `count` set in the record at `at`: whether it was.
fn set_type(c: &mut Call, count: u32, at: u32, value: fn(u32) -> u32) -> u64 {
    let to = c.arg(0);
    if to >= count {
        return 0;
    }
    changed(c.cpu).is_some_and(|(_, n)| {
        wr(n.record + at, value(to));
        true
    }) as u64
}

fn set_attack_type(c: &mut Call) -> u64 {
    set_type(c, ATTACKS, record::ATTACK, |t| t)
}

fn set_damage_type(c: &mut Call) -> u64 {
    set_type(c, DAMAGES, record::DAMAGE, |t| 1 << t)
}

fn set_weapon_type(c: &mut Call) -> u64 {
    set_type(c, WEAPONS, record::WEAPON, |t| t)
}

// The record's own, as UjAPI names it. Its flags are the game's, and an
// attack that is one (not UnitDamageTarget's) has UjAPI's
// DAMAGE_FLAG_ACTUAL_ATTACK: the bit that's the other way round here.

fn flags(c: &mut Call) -> u64 {
    damage(c.cpu).map_or(0, |d| shown_flags(d.flags)) as u64
}

pub(super) fn shown_flags(kept: u32) -> u32 {
    let attack = kept & (IS_ATTACK | BY_SCRIPT) == IS_ATTACK;
    kept & !BY_SCRIPT | if attack { BY_SCRIPT } else { 0 }
}

fn is_flag(c: &mut Call) -> u64 {
    let flag = c.arg(0);
    (flag != 0 && damage(c.cpu).is_some_and(|d| shown_flags(d.flags) & flag == flag)) as u64
}

fn set_flag(c: &mut Call) -> u64 {
    let (flag, on) = (c.arg(0), c.arg(1) != 0);
    let Some((_, n)) = changed(c.cpu) else { return 0 };
    let at = n.record + record::FLAGS;
    let mut to = if on { rd(at) | flag & !BY_SCRIPT } else { rd(at) & !(flag & !BY_SCRIPT) };
    if flag & BY_SCRIPT != 0 {
        to = if on { to & !BY_SCRIPT } else { to | BY_SCRIPT };
    }
    wr(at, to);
    1
}

fn type_flags(c: &mut Call) -> u64 {
    damage(c.cpu).map_or(0, |d| d.types) as u64
}

fn set_type_flags(c: &mut Call) -> u64 {
    let to = c.arg(0);
    if to == 0 {
        return 0;
    }
    changed(c.cpu).is_some_and(|(_, n)| {
        wr(n.record + record::DAMAGE, to);
        true
    }) as u64
}

/// With `false`: what UnitDamageTarget was told counts too.
fn is_attack_ex(c: &mut Call) -> u64 {
    let actual = c.arg(0) != 0;
    damage(c.cpu).is_some_and(|d| if actual { d.is_attack } else { d.flags & IS_ATTACK != 0 }) as u64
}

fn is_ranged(c: &mut Call) -> u64 {
    damage(c.cpu).is_some_and(|d| d.flags & IS_RANGED != 0) as u64
}

fn before(c: &mut Call) -> u64 {
    damage(c.cpu).map_or(0, |d| d.before) as u64
}

/// Before the armour it's the damage; after it, only what's said of it.
fn set_before(c: &mut Call) -> u64 {
    let to = rd(c.arg(0));
    if !f32::from_bits(to).is_finite() {
        return 0;
    }
    match changed(c.cpu) {
        Some((id, _)) if is_before(id) => return set_damage(c),
        Some((_, n)) => {
            if let Some(b) = BEFORE.lock().unwrap().iter_mut().rev().find(|b| b.record == n.record) {
                b.amount = to;
            }
        }
        None => {}
    }
    0
}

/// Whether the event is told before the armour.
fn is_before(id: u32) -> bool {
    matches!(id, DAMAGING | PLAYER_DAMAGING) || widget_events::before_damage(id)
}

// The part of the damage an ability has added: in its amount already, one
// of it at most (the game drops a second), of a type of its own. What bash
// does is a damage apart, with no such part.

fn extra(c: &mut Call) -> u64 {
    damage(c.cpu).map_or(0, |d| d.extra) as u64
}

fn extra_before(c: &mut Call) -> u64 {
    damage(c.cpu).map_or(0, |d| d.extra_before) as u64
}

/// The part another: the damage is so much more or less, as where the game
/// itself puts it in.
fn set_extra(c: &mut Call) -> u64 {
    let to = f32::from_bits(rd(c.arg(0)));
    if to.is_finite()
        && let Some((id, n)) = changed(c.cpu)
    {
        let at = n.record + record::EXTRA;
        let amount = f32::from_bits(rd(n.amount)) - f32::from_bits(rd(at)) + to;
        if amount.is_finite() {
            wr(at, to.to_bits());
            set_amount(id, n, amount.to_bits());
        }
    }
    0
}

/// As `set_before`: the part itself before the armour, after it what's said.
fn set_extra_before(c: &mut Call) -> u64 {
    let to = rd(c.arg(0));
    if !f32::from_bits(to).is_finite() {
        return 0;
    }
    match changed(c.cpu) {
        Some((id, _)) if is_before(id) => return set_extra(c),
        Some((_, n)) => {
            if let Some(b) = BEFORE.lock().unwrap().iter_mut().rev().find(|b| b.record == n.record) {
                b.extra = to;
            }
        }
        None => {}
    }
    0
}

/// DAMAGE_TYPE_UNKNOWN where nothing's added.
fn extra_type(c: &mut Call) -> u64 {
    damage(c.cpu).map_or(0, |d| d.extra_type.trailing_zeros() % 32) as u64
}

fn set_extra_type(c: &mut Call) -> u64 {
    set_type(c, DAMAGES, record::EXTRA_TYPE, |t| 1 << t)
}

fn is_critical(c: &mut Call) -> u64 {
    damage(c.cpu).is_some_and(|d| d.extra_type == CRITICAL && f32::from_bits(d.extra) > 0.0) as u64
}

/// The life added, at most to the unit's whole; how much it was. (Reforged
/// 3.0.1's, no word of it anywhere but its name: the source, `isItem` and
/// `applyStatBonuses` are for bonuses of healing, which 1.26a hasn't, so they
/// change nothing.)
fn heal(c: &mut Call) -> u64 {
    let (unit, life) = (c.arg(0), rd(c.arg(2)));
    let unit = hook::call_fast(c.cpu, UNIT_OF, unit, 0, &[]);
    let Some(h) = HOOKS.get() else { return 0 };
    if unit == 0 || rd(unit + UNIT_FLAGS) & DEAD != 0 || !f32::from_bits(life).is_finite() || f32::from_bits(life) <= 0.0 {
        return 0;
    }
    add_life(c.cpu, h.scratch, unit, f32::from_bits(life)) as u64
}

/// How much life the unit got, its bits.
fn add_life(cpu: &mut dyn Cpu, scratch: u32, unit: u32, life: f32) -> u32 {
    wr(scratch, life.to_bits());
    wr(scratch + 8, 0);
    hook::call_fast(cpu, rd(rd(unit) + ADD_LIFE), unit, 0, &[scratch + 8, scratch]);
    rd(scratch + 8)
}

/// GetEventDamage: a player's event has it not in its data.
fn event_damage(c: &mut Call, original: u32) -> u64 {
    match damage(c.cpu) {
        Some(d) => d.amount as u64,
        None => c.cpu.call(original, &[]) as u64,
    }
}

fn event_source(c: &mut Call, original: u32) -> u64 {
    let Some(h) = HOOKS.get() else { return 0 };
    let unit = match event(c.cpu) {
        Some((PLAYER_DAMAGED | PLAYER_DAMAGING, data)) => agent_of(c.cpu, h.scratch, (rd(data + PLAYER_DATA_SOURCE), rd(data + PLAYER_DATA_SOURCE + 4))),
        Some((id, 0)) if widget_events::of_damage(id) => now(0).map_or(0, |n| rd(n.record + record::SOURCE)),
        _ => return c.cpu.call(original, &[]) as u64,
    };
    if unit == 0 {
        return 0;
    }
    let state = hook::call_fast(c.cpu, SCRIPT_STATE, rd(GAME), 0, &[]);
    hook::call_fast(c.cpu, HANDLE_OF, state, 0, &[unit, 0]) as u64
}

/// The script's number of an event the game keeps by `event`.
pub(super) fn number_for_script(event: u32) -> u32 {
    unit_events::theirs(event).or_else(|| super::player_ways::number_for_script(event)).unwrap_or_else(|| NUMBERS.into_iter().find(|(_, ours)| *ours == event).map_or(event, |(theirs, _)| theirs))
}

/// Whether a new event is one of ours.
fn known(event: u32) -> bool {
    unit_events::ours(event).is_some() || NUMBERS.iter().any(|n| n.0 == event)
}

/// The game's number of a new event, its hooks on.
fn number(event: u32) -> u32 {
    if event == DAMAGED && super::features::vm() {
        hear(HEARD_DAMAGED);
    }
    if let Some(ours) = unit_events::ours(event) {
        unit_events::hear(ours);
        return ours;
    }
    let Some((_, ours)) = NUMBERS.into_iter().find(|(theirs, _)| *theirs == event) else { return event };
    match ours {
        PLAYER_DAMAGED => hear(HEARD_PLAYER_DAMAGED),
        PLAYER_DAMAGING | DAMAGING => hear(HEARD_DAMAGING),
        p if PROJECTILES.contains(&p) => super::projectiles::hear(),
        b if BUFFS.contains(&b) => super::buff_events::hear(),
        i if [MOVE.0, MOVE.1, STACK.0, STACK.1].contains(&i) => super::item_stacks::hear(),
        _ => {}
    }
    ours
}

/// A copy of the game's `f`, that tells event `was`, telling `event`: its
/// call of `tell` to `by`.
pub(super) fn copy(f: u32, was: u32, event: u32, tell: u32, by: u32) -> Option<u32> {
    let at = hook::moved_whole_calling(f, None)?;
    let code = hook::of_copy(at);
    let mut left = 3;
    for i in 0..code.len() - 5 {
        let word = u32::from_le_bytes(code[i + 1..i + 5].try_into().unwrap());
        // push was; call tell
        if code[i] == 0x68 && word == EVENTS + was {
            wr(at + i as u32 + 1, EVENTS + event);
            left -= 1;
        } else if code[i] == 0xE8 && (at + i as u32 + 5).wrapping_add(word) == tell {
            wr(at + i as u32 + 1, by.wrapping_sub(at + i as u32 + 5));
            left -= 1;
        }
        if left == 0 {
            return Some(at);
        }
    }
    None
}

/// Hooks the damage and its natives (once Game.dll is loaded).
pub fn install(cpu: &mut dyn Cpu) {
    if let Err(e) = hooks(cpu) {
        log::error!("damage: its events: {e}");
    }
}

fn hooks(cpu: &mut dyn Cpu) -> std::io::Result<()> {
    let with = |f: fn(&mut Call, &Hooks) -> u64| -> Handler { Arc::new(move |c: &mut Call| HOOKS.get().map_or(0, |h| f(c, h))) };
    // A native of the game's, its original for the handler.
    fn native(cpu: &mut dyn Cpu, at: u32, on: bool, f: fn(&mut Call, u32) -> u64) -> std::io::Result<hook::Switch> {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let s = hook::switchable(cpu, at, 0, Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed))), on)?;
        original.store(s.original, Ordering::Relaxed);
        Ok(s)
    }
    let unit_told = cpu.thunk(8, Arc::new(|c: &mut Call| told_by_copy(c, UNIT_TELL)))?;
    let player_told = cpu.thunk(8, Arc::new(|c: &mut Call| told_by_copy(c, PLAYER_TELL)))?;
    let none = || std::io::Error::other("the game's code isn't as known");
    let damaging = copy(TOLD, DAMAGED, DAMAGING, UNIT_TELL, unit_told).ok_or_else(none)?;
    let player_damaging = copy(LOADED, LOADED_EVENT, PLAYER_DAMAGING, PLAYER_TELL, player_told).ok_or_else(none)?;
    let player_damaged = copy(LOADED, LOADED_EVENT, PLAYER_DAMAGED, PLAYER_TELL, player_told).ok_or_else(none)?;
    let game_told = cpu.thunk(8, Arc::new(told_by_game))?;
    let mut call = [0xE8, 0, 0, 0, 0];
    call[1..].copy_from_slice(&game_told.wrapping_sub(TOLD_CALL + 5).to_le_bytes());
    unsafe { mem::write(TOLD_CALL, &call) };
    // mov eax, 0x100
    if unsafe { mem::slice(SCRIPT_ATTACK, 5) } != [0xB8, 0, 1, 0, 0] {
        return Err(none());
    }
    unsafe { mem::write(SCRIPT_ATTACK + 1, &(IS_ATTACK | BY_SCRIPT).to_le_bytes()) };
    // cmp ecx, 0xB; mov edx, 0xB
    if unsafe { mem::slice(PLAYER_EVENTS, 3) } != [0x83, 0xF9, 0x0B] || unsafe { mem::slice(PLAYER_EVENTS_TOLD, 5) } != [0xBA, 0x0B, 0, 0, 0] || unsafe { mem::slice(UNIT_EVENTS, 5) } != [0xBA, 0x0B, 0, 0, 0] {
        return Err(none());
    }
    unsafe { mem::write(UNIT_EVENTS + 1, &[(LAST_OF_UNIT - 0x11E) as u8]) };
    unsafe { mem::write(PLAYER_EVENTS + 2, &[(LAST_OF_PLAYER - 0x10D) as u8]) };
    unsafe { mem::write(PLAYER_EVENTS_TOLD + 1, &[(LAST_OF_PLAYER - 0x10D) as u8]) };
    let id = native(cpu, GET_TRIGGER_EVENT_ID, true, |c, original| {
        let id = c.cpu.call(original, &[]);
        number_for_script(id) as u64
    })?;
    HOOKS_EVENT_ID.store(id.original, Ordering::Relaxed);
    native(cpu, REGISTER_UNIT_EVENT, true, |c, original| {
        let [trigger, unit, event, ..] = c.args();
        // (One the game itself takes for none.)
        if (UNIT_EVENTS_END + 1..=LAST_OF_UNIT).contains(&event) && !known(event) {
            return 0;
        }
        c.cpu.call(original, &[trigger, unit, number(event)]) as u64
    })?;
    native(cpu, REGISTER_PLAYER_UNIT_EVENT, true, |c, original| {
        let [trigger, player, event, filter, ..] = c.args();
        // (One the game itself takes for none.)
        if (0x119..=LAST_OF_PLAYER).contains(&event) && !known(event) {
            return 0;
        }
        c.cpu.call(original, &[trigger, player, number(event), filter]) as u64
    })?;
    let players: Vec<u32> = PLAYERS_OWN.into_iter().chain(unit_events::of_players()).collect();
    let units: Vec<u32> = UNITS_OWN.into_iter().chain(unit_events::of_units()).collect();
    for (at, m, events) in [(SAVE_PLAYER, M_SAVE_EVENT, players.clone()), (LOAD_PLAYER, M_LOAD_EVENT, players), (SAVE_UNIT, M_SAVE_EVENT, units.clone()), (LOAD_UNIT, M_LOAD_EVENT, units)] {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: Handler = Arc::new(move |c: &mut Call| {
            let (who, edx, stream) = (c.ecx, c.edx, c.arg(0));
            let r = hook::call_fast(c.cpu, o.load(Ordering::Relaxed), who, edx, &[stream]);
            if super::features::vm() {
                for event in &events {
                    hook::call_fast(c.cpu, rd(rd(who) + m), who, 0, &[stream, EVENTS + event, 0x400]);
                }
            }
            r as u64
        });
        original.store(hook::switchable(cpu, at, 4, handler, true)?.original, Ordering::Relaxed);
    }
    let h = Hooks {
        take: hook::switchable(cpu, TAKE, 16, with(taken), false)?,
        told: hook::switchable(cpu, TOLD, 8, with(told), false)?,
        natives: vec![native(cpu, GET_EVENT_DAMAGE, false, event_damage)?, native(cpu, GET_EVENT_DAMAGE_SOURCE, false, event_source)?],
        damaging,
        player_damaging,
        player_damaged,
        scratch: crate::win::heap::alloc(16),
    };
    let _ = HOOKS.set(h);
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "GetPlayerHandicapDamage", signature: "(Hplayer;)R", handler: get_handicap },
    Native { name: "SetPlayerHandicapDamage", signature: "(Hplayer;R)V", handler: set_handicap },
    Native { name: "BlzGetEventDamageTarget", signature: "()Hunit;", handler: target },
    Native { name: "BlzGetEventDamageType", signature: "()Hdamagetype;", handler: damage_type },
    Native { name: "BlzSetEventDamage", signature: "(R)V", handler: set_damage },
    Native { name: "BlzSetEventDamageType", signature: "(Hdamagetype;)B", handler: set_damage_type },
    Native { name: "BlzGetEventAttackType", signature: "()Hattacktype;", handler: attack_type },
    Native { name: "BlzSetEventAttackType", signature: "(Hattacktype;)B", handler: set_attack_type },
    Native { name: "BlzGetEventWeaponType", signature: "()Hweapontype;", handler: weapon_type },
    Native { name: "BlzSetEventWeaponType", signature: "(Hweapontype;)B", handler: set_weapon_type },
    Native { name: "BlzGetEventIsAttack", signature: "()B", handler: is_attack },
    Native { name: "GetEventDamageFlags", signature: "()I", handler: flags },
    Native { name: "GetEventDamageIsFlag", signature: "(I)B", handler: is_flag },
    Native { name: "SetEventDamageFlag", signature: "(IB)B", handler: set_flag },
    Native { name: "GetEventDamageTypeFlags", signature: "()I", handler: type_flags },
    Native { name: "SetEventDamageTypeFlags", signature: "(I)B", handler: set_type_flags },
    Native { name: "GetEventIsAttackEx", signature: "(B)B", handler: is_attack_ex },
    Native { name: "GetEventIsRanged", signature: "()B", handler: is_ranged },
    Native { name: "GetEventPreDamage", signature: "()R", handler: before },
    Native { name: "SetEventPreDamage", signature: "(R)V", handler: set_before },
    Native { name: "GetEventDamageExtra", signature: "()R", handler: extra },
    Native { name: "SetEventDamageExtra", signature: "(R)V", handler: set_extra },
    Native { name: "GetEventPreDamageExtra", signature: "()R", handler: extra_before },
    Native { name: "SetEventPreDamageExtra", signature: "(R)V", handler: set_extra_before },
    Native { name: "GetEventDamageTypeExtra", signature: "()Hdamagetype;", handler: extra_type },
    Native { name: "SetEventDamageTypeExtra", signature: "(Hdamagetype;)B", handler: set_extra_type },
    Native { name: "GetEventIsCritical", signature: "()B", handler: is_critical },
    Native { name: "BlzUnitHeal", signature: "(Hunit;Hunit;RBB)R", handler: heal },
];
