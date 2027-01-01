//! UjAPI's natives of what a unit is in numbers: its weapons by index, its
//! armour, speed, growth, items and hero's part, a corpse raised; of
//! widgets, of a place for a building, of time and of the game's own beats
//! (docs/ujapi.md). All of it is the game's: read and set where 1.26a keeps
//! it, so a save has it. A null unit or one removed: 0, nothing.

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use super::reforged_unit_fields as fields;
use super::reforged_units::unit;

const FLAGS: u32 = 0x20;
const TYPE: u32 = 0x30;
const STATE: u32 = 0x5C;
const DEAD: u32 = 0x100;
const ILLUSION: u32 = 0x4000_0000;
const LIFE_GROWS: u32 = 0x40;
const MANA_STAYS: u32 = 0x100;
/// Values of a unit's (a real is a method's table, then the value).
/// The life, the mana are values that grow: how fast now is their agent's
/// (`RATE`), of it the unit's own part a real beside (0 while it's off), the
/// rest the attributes' and what else adds.
const LIFE: u32 = 0x98;
const MANA: u32 = 0xB8;
const LIFE_GROWTH: u32 = 0xAC;
const MANA_GROWTH: u32 = 0xD0;
const RATE: u32 = 0x7C;
const ARMOUR: u32 = 0xDC;
const ARMOUR_TYPE: u32 = 0xE4;
const ARMOUR_TYPES: u32 = 8;
const SIGHT: u32 = 0xFC;
const MOVES: u32 = 0x1EC;
const INVENTORY: u32 = 0x1F8;
/// The ability that moves it: its speed's base, its percent (reals), no
/// speed at all.
const SPEED: u32 = 0x6C;
const PERCENT: u32 = 0x74;
/// What the unit's abilities add (thiscall: the unit; where), the whole of
/// it as it moves (thiscall: where), done anew.
const SPEED_ADDED: u32 = 0x6F07_7590;
const SPEED_NOW: u32 = 0x6F20_1C60;
const SPEED_ANEW: u32 = 0x6F20_1D50;
/// An attack's, by weapons.
const A_DICE: u32 = 0x88;
const A_SIDES: u32 = 0x94;
const A_BASE: u32 = 0xA0;
const A_BONUS: u32 = 0xAC;
const A_WEAPON: u32 = 0xDC;
const A_SOUND: u32 = 0xE8;
const A_TYPE: u32 = 0xF4;
/// (Reals: the first weapon's, the step to the second's.)
const A_COOLDOWN: (u32, u32) = (0x154, 8);
const A_POINT: (u32, u32) = (0x168, 0x10);
const A_BACKSWING: (u32, u32) = (0x18C, 0x10);
const A_RANGE: (u32, u32) = (0x254, 8);
const A_SPEED: u32 = 0x1AC;
const A_ENABLED: u32 = 0x8_0000;
/// Its timers, as UjAPI counts them: until it reacts, it may strike again,
/// the blow lands, the arm's back, it guards, it looks for a
/// target, it's out of a fight.
const A_TIMERS: [u32; 7] = [0x1C4, 0x1D8, 0x1EC, 0x200, 0x280, 0x294, 0x3D8];
/// A timer's methods (thiscall: where): how long it is, again, what's left,
/// how long it's been.
const TIMER_TIMES: [u32; 4] = [0x10, 0x14, 0x18, 0x1C];
/// An inventory's slots, and how many there are at most.
const SLOTS: u32 = 0x6C;
const MOST_SLOTS: u32 = 6;

/// An agent by its numbers (fastcall).
const AGENT: u32 = 0x6F03_FA30;

/// How much an armour takes off (fastcall: where, the armour's place).
const REDUCTION: u32 = 0x6F26_D270;
/// The experience a hero needs for the next level (thiscall: the unit; the
/// level).
const NEEDS: u32 = 0x6F26_EB50;
const EXPERIENCE: u32 = 0x8C;
const PRIMARY: u32 = 0xCC;

/// A corpse raised, as the game's spells do it: a unit's place set (its
/// method), its owner's again (thiscall: the player; the unit), its type's
/// life (fastcall: where, the type), the life given (its method) and told
/// (thiscall: the owner's number, how much), its look (fastcall: the unit,
/// 0; 0, 1, 0), its panel (thiscall: 0), what it does (fastcall), the end
/// told (fastcall).
const M_PLACE: u32 = 0x180;
const M_LIFE: u32 = 0x130;
const M_OWNER: u32 = 0xEC;
const OWNER_OF: u32 = 0x6F28_34E0;
const OWNED: u32 = 0x6F40_FAD0;
const LIFE_BY_TYPE: u32 = 0x6F29_BE60;
const HEALED: u32 = 0x6F2A_64A0;
/// What's counted of the owner's again: the type, its upkeep.
const RAISED_AS: u32 = 0x502;
const LOOK: u32 = 0x6F33_3A60;
const PANEL: u32 = 0x6F26_FE50;
const ACTS: u32 = 0x6F28_58B0;
const RAISED: u32 = 0x6F29_7400;
const N_REVIVE_HERO: u32 = 0x6F3C_6AF0;
const N_POSITION: u32 = 0x6F3C_5A50;

const N_SLOT: u32 = 0x6F3C_7730;
const N_ITEM_TYPE: u32 = 0x6F3C_4C60;
/// A widget by its handle (fastcall), and the natives of names by what it
/// is: a unit's, an item's, a destructable's.
const WIDGET_OF: u32 = 0x6F3B_E5B0;
const UNIT_OF: u32 = 0x6F3B_DCB0;
const ITEM_OF: u32 = 0x6F3B_EB50;
const N_UNIT_NAME: u32 = 0x6F3C_5950;
const N_ITEM_NAME: u32 = 0x6F3C_4E90;
const N_TREE_NAME: u32 = 0x6F3C_4C10;

/// Whether a building (a unit) may stand somewhere (fastcall: its type, x's
/// place; y's, all there or what the player sees, the fog, who builds, the
/// player's number, and UjAPI's own arguments as they are): 0, or why not.
const PLACE: u32 = 0x6F2A_50C0;
const PLAYER_OF: u32 = 0x6F3B_D4D0;
const PLAYER_NUMBER: u32 = 0x30;

/// The game's state's world, its two beats: a timer, its event.
const GAME: u32 = 0x6FAB_65F4;
const WORLD: u32 = 0x1C;
const FOG: (u32, u32) = (0x280, 0x8_0269);
const PATHING: (u32, u32) = (0x294, 0x8_026A);
const TIMER_BEGIN: u32 = 0x6F47_78F0;
const TIMER_STOP: u32 = 0x6F47_7D30;

/// When the game began, by the player's clock (seconds of the day).
static BEGAN: Mutex<u32> = Mutex::new(0);

/// A new game.
pub fn forget() {
    *BEGAN.lock().unwrap() = clock(true).0;
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn real(bits: u32) -> f32 {
    f32::from_bits(bits)
}

/// Words of the guest's for `f`, freed after.
fn with<R>(words: &[u32], f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(words.len() as u32 * 4);
    words.iter().enumerate().for_each(|(i, w)| wr(at + i as u32 * 4, *w));
    let r = f(at);
    heap::free(at);
    r
}

fn method(cpu: &mut dyn Cpu, object: u32, m: u32, args: &[u32]) -> u32 {
    hook::call_fast(cpu, rd(rd(object) + m), object, 0, args)
}

/// What a thiscall writes where it's told.
fn told(cpu: &mut dyn Cpu, f: u32, this: u32) -> u32 {
    with(&[0], |at| {
        hook::call_fast(cpu, f, this, 0, &[at]);
        rd(at)
    })
}

/// A finite real of the script's.
fn given(c: &Call, n: u32) -> Option<u32> {
    Some(rd(c.arg(n))).filter(|v| real(*v).is_finite())
}

// Weapons: 0, 1.

fn weapon(c: &mut Call) -> Option<(u32, u32, u32)> {
    let k = c.arg(1);
    let u = unit(c)?;
    (k < 2).then_some(())?;
    Some((u, fields::attack(u)?, k))
}

fn word(c: &mut Call, at: u32) -> u64 {
    weapon(c).map_or(0, |(_, a, k)| rd(a + at + 4 * k)) as u64
}

fn set_word(c: &mut Call, at: u32, most: Option<u32>) -> u64 {
    let to = c.arg(2);
    if let Some((u, a, k)) = weapon(c)
        && most.is_none_or(|m| to < m)
    {
        wr(a + at + 4 * k, to);
        fields::show(c.cpu, u);
    }
    0
}

fn number(c: &mut Call, (at, step): (u32, u32)) -> u64 {
    weapon(c).map_or(0, |(_, a, k)| rd(a + at + step * k + 4)) as u64
}

fn set_number(c: &mut Call, (at, step): (u32, u32)) -> u64 {
    let to = given(c, 2);
    if let (Some((u, a, k)), Some(to)) = (weapon(c), to) {
        fields::set_real(c.cpu, a + at + step * k, to);
        fields::show(c.cpu, u);
    }
    0
}

fn least(c: &mut Call) -> u64 {
    weapon(c).map_or(0, |(_, a, k)| rd(a + A_BASE + 4 * k).wrapping_add(rd(a + A_DICE + 4 * k))) as u64
}

fn most(c: &mut Call) -> u64 {
    weapon(c).map_or(0, |(_, a, k)| rd(a + A_BASE + 4 * k).wrapping_add(rd(a + A_DICE + 4 * k).wrapping_mul(rd(a + A_SIDES + 4 * k)))) as u64
}

fn attack(c: &mut Call) -> Option<u32> {
    unit(c).and_then(fields::attack)
}

fn attack_speed(c: &mut Call) -> u64 {
    attack(c).map_or(0, |a| rd(a + A_SPEED + 4)) as u64
}

fn set_attack_speed(c: &mut Call) -> u64 {
    if let (Some(a), Some(to)) = (attack(c), given(c, 1)) {
        fields::set_real(c.cpu, a + A_SPEED, to);
    }
    0
}

/// Bits: 1 the first weapon, 2 the second.
fn attacks_enabled(c: &mut Call) -> u64 {
    attack(c).map_or(0, |a| rd(a + FLAGS) / A_ENABLED & 3) as u64
}

fn timer(c: &mut Call, which: u32, time: u32) -> u64 {
    let (Some(&at), Some(&m)) = (A_TIMERS.get(which as usize), TIMER_TIMES.get(time as usize)) else { return 0 };
    let Some(a) = attack(c) else { return 0 };
    let f = rd(rd(a + at) + m);
    told(c.cpu, f, a + at) as u64
}

fn timer_time(c: &mut Call) -> u64 {
    let (which, time) = (c.arg(1), c.arg(2));
    timer(c, which, time)
}

// Armour.

fn armour_type(c: &mut Call) -> u64 {
    unit(c).map_or(0, |u| rd(u + ARMOUR_TYPE)) as u64
}

fn set_armour_type(c: &mut Call) -> u64 {
    let to = c.arg(1);
    if let Some(u) = unit(c)
        && to < ARMOUR_TYPES
    {
        wr(u + ARMOUR_TYPE, to);
        fields::show(c.cpu, u);
    }
    0
}

fn armour(c: &mut Call) -> u64 {
    unit(c).map_or(0, |u| rd(u + ARMOUR + 4)) as u64
}

fn set_armour(c: &mut Call) -> u64 {
    if let (Some(u), Some(to)) = (unit(c), given(c, 1)) {
        fields::set_real(c.cpu, u + ARMOUR, to);
        fields::show(c.cpu, u);
    }
    0
}

/// Percents, as the panel says them.
fn reduction(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let part = with(&[0, rd(u + ARMOUR + 4)], |at| {
        hook::call_fast(c.cpu, REDUCTION, at, at + 4, &[]);
        rd(at)
    });
    (real(part) * 100.0).to_bits() as u64
}

// Speed.

fn moves(c: &mut Call) -> Option<(u32, u32)> {
    let u = unit(c)?;
    Some((u, rd(u + MOVES))).filter(|m| m.1 != 0)
}

fn speed_word(c: &mut Call, at: u32) -> u64 {
    moves(c).map_or(0, |(_, m)| rd(m + at + 4)) as u64
}

fn set_speed_word(c: &mut Call, at: u32) -> u64 {
    if let (Some((u, m)), Some(to)) = (moves(c), given(c, 1)) {
        fields::set_real(c.cpu, m + at, to);
        hook::call_fast(c.cpu, SPEED_ANEW, m, 0, &[]);
        fields::show(c.cpu, u);
    }
    0
}

fn speed_added(c: &mut Call) -> u64 {
    moves(c).map_or(0, |(u, _)| told(c.cpu, SPEED_ADDED, u)) as u64
}

fn speed_now(c: &mut Call) -> u64 {
    moves(c).map_or(0, |(_, m)| told(c.cpu, SPEED_NOW, m)) as u64
}

fn turn_rate(c: &mut Call) -> u64 {
    let handle = c.arg(0);
    if unit(c).is_none() { 0 } else { c.cpu.call(fields::N_TURN, &[handle]) as u64 }
}

fn set_turn_rate(c: &mut Call) -> u64 {
    let (handle, to) = (c.arg(0), c.arg(1));
    if unit(c).is_some() && given(c, 1).is_some() {
        c.cpu.call(fields::N_SET_TURN, &[handle, to]);
    }
    0
}

fn sight(c: &mut Call) -> u64 {
    unit(c).map_or(0, |u| told(c.cpu, fields::NOW, u + SIGHT)) as u64
}

fn set_sight(c: &mut Call) -> u64 {
    if let (Some(u), Some(to)) = (unit(c), given(c, 1)) {
        with(&[to], |at| hook::call_fast(c.cpu, fields::SET_NOW, u + SIGHT, 0, &[at]));
        hook::call_fast(c.cpu, fields::SEES, u, 0, &[]);
    }
    0
}

// Growth: how much, and whether it grows at all.

/// The life's, the mana's: how fast it grows, its own part's real.
fn growing(cpu: &mut dyn Cpu, u: u32, mana: bool) -> (f32, u32) {
    let (value, own) = if mana { (MANA, MANA_GROWTH) } else { (LIFE, LIFE_GROWTH) };
    let agent = hook::call_fast(cpu, AGENT, rd(u + value + 8), rd(u + value + 12), &[]);
    (if agent == 0 { 0.0 } else { real(rd(agent + RATE)) }, own)
}

fn growth(c: &mut Call, mana: bool) -> u64 {
    unit(c).map_or(0, |u| growing(c.cpu, u, mana).0.to_bits()) as u64
}

fn grow_anew(cpu: &mut dyn Cpu, u: u32, mana: bool) {
    if mana { fields::mana_grows(cpu, u) } else { fields::life_grows(cpu, u) }
}

fn on(u: u32, mana: bool) -> bool {
    if mana { rd(u + FLAGS) & MANA_STAYS == 0 } else { rd(u + FLAGS) & LIFE_GROWS != 0 }
}

/// The whole of it as told: its own part is what the rest leaves.
fn set_growth(c: &mut Call, mana: bool) -> u64 {
    if let (Some(u), Some(to)) = (unit(c), given(c, 1))
        && on(u, mana)
    {
        // (Twice: a hero's mana may not have its own part yet.)
        for _ in 0..2 {
            let (now, own) = growing(c.cpu, u, mana);
            let part = real(rd(u + own + 4)) + real(to) - now;
            fields::set_real(c.cpu, u + own, part.to_bits());
            grow_anew(c.cpu, u, mana);
        }
    }
    0
}

fn grows(c: &mut Call, mana: bool) -> u64 {
    unit(c).is_some_and(|u| on(u, mana)) as u64
}

fn set_grows(c: &mut Call, mana: bool) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(u) = unit(c) {
        let (bit, set) = if mana { (MANA_STAYS, !on) } else { (LIFE_GROWS, on) };
        wr(u + FLAGS, if set { rd(u + FLAGS) | bit } else { rd(u + FLAGS) & !bit });
        grow_anew(c.cpu, u, mana);
    }
    0
}

// Items.

fn inventory(c: &mut Call) -> Option<u32> {
    unit(c).map(|u| rd(u + INVENTORY)).filter(|i| *i != 0)
}

fn slots(c: &mut Call) -> u64 {
    inventory(c).map_or(0, |i| rd(i + SLOTS)) as u64
}

/// (The game has places for six; what's in a slot taken away is there again
/// with the slot.)
fn set_slots(c: &mut Call) -> u64 {
    let to = c.arg(1) as i32;
    if let Some(i) = inventory(c)
        && to >= 0
    {
        wr(i + SLOTS, (to as u32).min(MOST_SLOTS));
        if let Some(u) = unit(c) {
            fields::show(c.cpu, u);
        }
    }
    0
}

/// The item in a slot of the native's unit.
pub(super) fn in_slot(c: &mut Call, slot: u32) -> u32 {
    let handle = c.arg(0);
    c.cpu.call(N_SLOT, &[handle, slot])
}

/// The item of a type a unit carries, the `n`th of them.
fn carried(c: &mut Call, n: u32) -> u64 {
    let (handle, kind) = (c.arg(0), c.arg(1));
    if unit(c).is_none() || kind == 0 {
        return 0;
    }
    let mut left = n;
    for slot in 0..MOST_SLOTS {
        let item = c.cpu.call(N_SLOT, &[handle, slot]);
        if item != 0 && c.cpu.call(N_ITEM_TYPE, &[item]) == kind {
            if left == 0 {
                return item as u64;
            }
            left -= 1;
        }
    }
    0
}

// A hero's part.

fn hero(c: &mut Call, at: u32) -> u64 {
    unit(c).and_then(fields::hero).map_or(0, |h| rd(h + at)) as u64
}

fn set_primary(c: &mut Call) -> u64 {
    let to = c.arg(1);
    if let Some(u) = unit(c)
        && let Some(h) = fields::hero(u)
        && (1..=3).contains(&to)
    {
        wr(h + PRIMARY, to);
        fields::attributes(c.cpu, u);
    }
    0
}

fn needs(c: &mut Call) -> u64 {
    let level = (c.arg(1) as i32).clamp(1, 9) as u32;
    unit(c).filter(|u| fields::hero(*u).is_some()).map_or(0, |u| hook::call_fast(c.cpu, NEEDS, u, 0, &[level])) as u64
}

// A corpse raised, a hero revived, one that lives moved there.

fn revive(c: &mut Call) -> u64 {
    let (x, y) = (given(c, 1), given(c, 2));
    raise(c, x, y)
}

pub(super) fn raise(c: &mut Call, x: Option<u32>, y: Option<u32>) -> u64 {
    let handle = c.arg(0);
    let (Some(u), Some(x), Some(y)) = (unit(c), x, y) else { return 0 };
    if rd(u + STATE) & DEAD == 0 {
        with(&[x, y], |at| c.cpu.call(N_POSITION, &[handle, at, at + 4]));
        return 1;
    }
    if rd(u + STATE) & ILLUSION != 0 {
        return 0;
    }
    if fields::hero(u).is_some() {
        return with(&[x, y], |at| c.cpu.call(N_REVIVE_HERO, &[handle, at, at + 4, 0])) as u64;
    }
    let cpu = &mut *c.cpu;
    with(&[x, y, 0, 0], |at| {
        let (life, got) = (at + 8, at + 12);
        method(cpu, u, M_PLACE, &[at, at + 4, 1, 1, u32::MAX, 0, 0, 0, u32::MAX, 0]);
        let owner = hook::call_fast(cpu, OWNER_OF, u, 0, &[]);
        hook::call_fast(cpu, OWNED, owner, 0, &[u]);
        hook::call_fast(cpu, LIFE_BY_TYPE, life, rd(u + TYPE), &[]);
        let gained = method(cpu, u, M_LIFE, &[got]);
        let number = method(cpu, u, M_OWNER, &[]);
        hook::call_fast(cpu, HEALED, u, 0, &[number, gained, life, RAISED_AS, 1]);
        hook::call_fast(cpu, LOOK, u, 0, &[0, 1, 0]);
        hook::call_fast(cpu, PANEL, u, 0, &[0]);
        hook::call_fast(cpu, ACTS, u, 0, &[]);
        hook::call_fast(cpu, RAISED, u, 0, &[]);
    });
    (rd(u + STATE) & DEAD == 0) as u64
}

// Widgets.

fn widget(c: &mut Call) -> Option<u32> {
    let handle = c.arg(0);
    Some(hook::call_fast(c.cpu, WIDGET_OF, handle, 0, &[])).filter(|w| *w != 0)
}

fn widget_type(c: &mut Call) -> u64 {
    widget(c).map_or(0, |w| rd(w + TYPE)) as u64
}

fn widget_name(c: &mut Call) -> u64 {
    if widget(c).is_none() {
        return super::frames::give_string(c.cpu, "");
    }
    let handle = c.arg(0);
    let native = if hook::call_fast(c.cpu, UNIT_OF, handle, 0, &[]) != 0 {
        N_UNIT_NAME
    } else if hook::call_fast(c.cpu, ITEM_OF, handle, 0, &[]) != 0 {
        N_ITEM_NAME
    } else {
        N_TREE_NAME
    };
    c.cpu.call(native, &[handle]) as u64
}

fn placeable(c: &mut Call) -> u64 {
    let (kind, player) = (c.arg(0), c.arg(1));
    let (Some(x), Some(y)) = (given(c, 2), given(c, 3)) else { return 0 };
    let player = hook::call_fast(c.cpu, PLAYER_OF, player, 0, &[]);
    if player == 0 {
        return 0;
    }
    let number = rd(player + PLAYER_NUMBER) & 0xFF;
    let masks: [u32; 4] = std::array::from_fn(|i| c.arg(4 + i as u32));
    let [synced, fog, unseen, own, away, footprint] = std::array::from_fn(|i| (c.arg(8 + i as u32) != 0) as u32);
    let why = with(&[x, y], |at| {
        hook::call_fast(c.cpu, PLACE, kind, at, &[at + 4, synced, fog, 0, number, unseen, own, away, masks[0], masks[1], masks[2], masks[3], 0, footprint])
    });
    (why == 0) as u64
}

// Time.

/// The clock's seconds of the day and thousandths: the player's own, or
/// UTC's.
fn clock(local: bool) -> (u32, u32) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let ahead = if local { crate::win::host::utc_offset(now.as_secs() as i64) } else { 0 };
    ((now.as_secs() as i64 + ahead).rem_euclid(86400) as u32, now.subsec_millis())
}

fn stamp(seconds: u32) -> String {
    format!("{:02}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

fn time_stamp(c: &mut Call) -> u64 {
    let (seconds, thousandths) = clock(c.arg(0) != 0);
    let mut s = stamp(seconds);
    if c.arg(1) != 0 {
        s += &format!(":{thousandths:04}");
    }
    super::frames::give_string(c.cpu, &s)
}

fn game_time_stamp(c: &mut Call) -> u64 {
    let seconds = if c.arg(0) != 0 { *BEGAN.lock().unwrap() } else { super::smooth::game_time().unwrap_or(0.0) as u32 };
    super::frames::give_string(c.cpu, stamp(seconds))
}

fn beat(cpu: &mut dyn Cpu, at: u32) -> u64 {
    let world = rd(rd(GAME) + WORLD);
    if world == 0 {
        return 0;
    }
    let timer = world + at;
    let f = rd(rd(timer) + TIMER_TIMES[1]);
    told(cpu, f, timer) as u64
}

fn set_beat(c: &mut Call, (at, event): (u32, u32)) -> u64 {
    let on = c.arg(0) != 0;
    let world = rd(rd(GAME) + WORLD);
    let Some(time) = given(c, 1) else { return 0 };
    if world != 0 {
        hook::call_fast(c.cpu, TIMER_STOP, world + at, 0, &[]);
        if on && real(time) > 0.0 {
            with(&[time], |t| hook::call_fast(c.cpu, TIMER_BEGIN, world + at, 0, &[t, event, world, 1, 0]));
        }
    }
    0
}

pub const NATIVES: &[Native] = &[
    Native { name: "GetUnitAttackTypeByIndex", signature: "(Hunit;I)Hattacktype;", handler: |c| word(c, A_TYPE) },
    Native { name: "SetUnitAttackTypeByIndex", signature: "(Hunit;IHattacktype;)V", handler: |c| set_word(c, A_TYPE, Some(super::reforged_damage::ATTACKS)) },
    Native { name: "GetUnitWeaponTypeByIndex", signature: "(Hunit;I)Hweapontype;", handler: |c| word(c, A_WEAPON) },
    Native { name: "SetUnitWeaponTypeByIndex", signature: "(Hunit;IHweapontype;)V", handler: |c| set_word(c, A_WEAPON, Some(9)) },
    Native { name: "GetUnitWeaponSoundByIndex", signature: "(Hunit;I)I", handler: |c| word(c, A_SOUND) },
    Native { name: "SetUnitWeaponSoundByIndex", signature: "(Hunit;II)V", handler: |c| set_word(c, A_SOUND, Some(super::reforged_damage::WEAPONS)) },
    Native { name: "GetUnitBaseDamageByIndex", signature: "(Hunit;I)I", handler: |c| word(c, A_BASE) },
    Native { name: "SetUnitBaseDamageByIndex", signature: "(Hunit;II)V", handler: |c| set_word(c, A_BASE, None) },
    Native { name: "GetUnitBonusDamageByIndex", signature: "(Hunit;I)I", handler: |c| word(c, A_BONUS) },
    Native { name: "SetUnitBonusDamageByIndex", signature: "(Hunit;II)V", handler: |c| set_word(c, A_BONUS, None) },
    Native { name: "GetUnitDamageDicesSideByIndex", signature: "(Hunit;I)I", handler: |c| word(c, A_SIDES) },
    Native { name: "SetUnitDamageDicesSideByIndex", signature: "(Hunit;II)V", handler: |c| set_word(c, A_SIDES, None) },
    Native { name: "GetUnitDamageDicesByIndex", signature: "(Hunit;I)I", handler: |c| word(c, A_DICE) },
    Native { name: "SetUnitDamageDicesByIndex", signature: "(Hunit;II)V", handler: |c| set_word(c, A_DICE, None) },
    Native { name: "GetUnitMinimumDamageByIndex", signature: "(Hunit;I)I", handler: least },
    Native { name: "GetUnitMaximumDamageByIndex", signature: "(Hunit;I)I", handler: most },
    Native { name: "GetUnitAttackRangeByIndex", signature: "(Hunit;I)R", handler: |c| number(c, A_RANGE) },
    Native { name: "SetUnitAttackRangeByIndex", signature: "(Hunit;IR)V", handler: |c| set_number(c, A_RANGE) },
    Native { name: "GetUnitAttackCooldownByIndex", signature: "(Hunit;I)R", handler: |c| number(c, A_COOLDOWN) },
    Native { name: "SetUnitAttackCooldownByIndex", signature: "(Hunit;IR)V", handler: |c| set_number(c, A_COOLDOWN) },
    Native { name: "GetUnitBackswingPointByIndex", signature: "(Hunit;I)R", handler: |c| number(c, A_BACKSWING) },
    Native { name: "SetUnitBackswingPointByIndex", signature: "(Hunit;IR)V", handler: |c| set_number(c, A_BACKSWING) },
    Native { name: "GetUnitDamagePointByIndex", signature: "(Hunit;I)R", handler: |c| number(c, A_POINT) },
    Native { name: "SetUnitDamagePointByIndex", signature: "(Hunit;IR)V", handler: |c| set_number(c, A_POINT) },
    Native { name: "GetUnitAttackSpeed", signature: "(Hunit;)R", handler: attack_speed },
    Native { name: "SetUnitAttackSpeed", signature: "(Hunit;R)V", handler: set_attack_speed },
    Native { name: "GetUnitAttacksEnabledIndex", signature: "(Hunit;)I", handler: attacks_enabled },
    Native { name: "GetUnitAttackTimerTimeByIndex", signature: "(Hunit;II)R", handler: timer_time },
    Native { name: "GetUnitAttackRemainingCooldown", signature: "(Hunit;)R", handler: |c| timer(c, 1, 2) },
    Native { name: "GetUnitAttackRemainingDamagePoint", signature: "(Hunit;)R", handler: |c| timer(c, 2, 2) },
    Native { name: "GetUnitAttackRemainingBackswing", signature: "(Hunit;)R", handler: |c| timer(c, 3, 2) },
    Native { name: "GetUnitArmourType", signature: "(Hunit;)Hdefensetype;", handler: armour_type },
    Native { name: "SetUnitArmourType", signature: "(Hunit;Hdefensetype;)V", handler: set_armour_type },
    Native { name: "GetUnitArmour", signature: "(Hunit;)R", handler: armour },
    Native { name: "SetUnitArmour", signature: "(Hunit;R)V", handler: set_armour },
    Native { name: "GetUnitTotalDamageReduction", signature: "(Hunit;)R", handler: reduction },
    Native { name: "GetUnitBaseMoveSpeed", signature: "(Hunit;)R", handler: |c| speed_word(c, SPEED) },
    Native { name: "SetUnitBaseMoveSpeed", signature: "(Hunit;R)V", handler: |c| set_speed_word(c, SPEED) },
    Native { name: "GetUnitBonusMoveSpeedPercent", signature: "(Hunit;)R", handler: |c| speed_word(c, PERCENT) },
    Native { name: "SetUnitBonusMoveSpeedPercent", signature: "(Hunit;R)V", handler: |c| set_speed_word(c, PERCENT) },
    Native { name: "GetUnitBonusMoveSpeed", signature: "(Hunit;)R", handler: speed_added },
    Native { name: "GetUnitTotalMoveSpeed", signature: "(Hunit;)R", handler: speed_now },
    Native { name: "GetUnitTurnRate", signature: "(Hunit;)R", handler: turn_rate },
    Native { name: "SetUnitTurnRate", signature: "(Hunit;R)V", handler: set_turn_rate },
    Native { name: "GetUnitCurrentSight", signature: "(Hunit;)R", handler: sight },
    Native { name: "SetUnitCurrentSight", signature: "(Hunit;R)V", handler: set_sight },
    Native { name: "GetUnitLifeRegen", signature: "(Hunit;)R", handler: |c| growth(c, false) },
    Native { name: "SetUnitLifeRegen", signature: "(Hunit;R)V", handler: |c| set_growth(c, false) },
    Native { name: "IsUnitLifeRegenEnabled", signature: "(Hunit;)B", handler: |c| grows(c, false) },
    Native { name: "SetUnitLifeRegenEnabled", signature: "(Hunit;B)V", handler: |c| set_grows(c, false) },
    Native { name: "GetUnitManaRegen", signature: "(Hunit;)R", handler: |c| growth(c, true) },
    Native { name: "SetUnitManaRegen", signature: "(Hunit;R)V", handler: |c| set_growth(c, true) },
    Native { name: "IsUnitManaRegenEnabled", signature: "(Hunit;)B", handler: |c| grows(c, true) },
    Native { name: "SetUnitManaRegenEnabled", signature: "(Hunit;B)V", handler: |c| set_grows(c, true) },
    Native { name: "GetUnitItemSlots", signature: "(Hunit;)I", handler: slots },
    Native { name: "SetUnitItemSlots", signature: "(Hunit;I)V", handler: set_slots },
    Native { name: "UnitInventorySetSize", signature: "(Hunit;I)V", handler: set_slots },
    Native { name: "GetUnitItem", signature: "(Hunit;I)Hitem;", handler: |c| carried(c, 0) },
    Native {
        name: "GetUnitItemEx",
        signature: "(Hunit;II)Hitem;",
        handler: |c| {
            let n = c.arg(2);
            carried(c, n)
        },
    },
    Native { name: "GetHeroPrimaryAttribute", signature: "(Hunit;)Hheroattribute;", handler: |c| hero(c, PRIMARY) },
    Native { name: "SetHeroPrimaryAttribute", signature: "(Hunit;Hheroattribute;)V", handler: set_primary },
    Native { name: "GetHeroExperienceCurrent", signature: "(Hunit;)I", handler: |c| hero(c, EXPERIENCE) },
    Native { name: "GetHeroExperienceRequiredAt", signature: "(Hunit;I)I", handler: needs },
    Native { name: "ReviveUnit", signature: "(Hunit;RR)B", handler: revive },
    Native { name: "GetWidgetTypeId", signature: "(Hwidget;)I", handler: widget_type },
    Native { name: "GetWidgetName", signature: "(Hwidget;)S", handler: widget_name },
    Native { name: "IsUnitPlaceableAtById", signature: "(IHplayer;RRIIIIBBBBBB)B", handler: placeable },
    Native { name: "GetTimeStamp", signature: "(BI)S", handler: time_stamp },
    Native { name: "GetGameTimeStamp", signature: "(BI)S", handler: game_time_stamp },
    Native { name: "GetFogHeartbeat", signature: "()R", handler: |c| beat(c.cpu, FOG.0) },
    Native { name: "StartFogHeartbeat", signature: "(BR)V", handler: |c| set_beat(c, FOG) },
    Native { name: "GetPathingHeartbeat", signature: "()R", handler: |c| beat(c.cpu, PATHING.0) },
    Native { name: "StartPathingHeartbeat", signature: "(BR)V", handler: |c| set_beat(c, PATHING) },
];
