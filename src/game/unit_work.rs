//! UjAPI's natives of what a unit is at: its states, what it's kept from
//! doing, its orders' target, its life's time, its rally point, the selection,
//! and what it builds, trains, researches (docs/ujapi.md). All of it is the
//! game's, so a save has it, but what a script turned off of a unit
//! (`UnitEnable..`), which is ours and goes with a save. A null unit or one
//! removed: 0, nothing.
//!
//! Where ours isn't UjAPI's: a stunned unit, a snared one, one that gathers
//! are told of (its natives say no always); turned off is turned off till
//! it's turned on, however many times (its counts go below none); a work's
//! percent set is its progress (its is 0 after); the place after a queue's
//! last holds nothing (its 7).

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Mutex;

use super::handlelists::{DESTRUCTABLE, ITEM, UNIT, handle, is_a};
use super::reforged_abilities::{agent, id_of};
use super::reforged_unit_fields as fields;
use super::reforged_units::unit;
use super::{buffs, reforged_units};

// A unit.
const FLAGS: u32 = 0x20;
const THERE: u32 = 2;
const MOVING: u32 = 0x2000_0000;
const TYPE: u32 = 0x30;
/// How many hold it (a stun, a pause), keep it from harm, make it sleep.
const HELD: u32 = 0x54;
const UNHARMED: u32 = 0xE8;
const ASLEEP: u32 = 0xEC;
const STATE: u32 = 0x5C;
const IDLE: u32 = 1;
const HIDDEN: u32 = 8;
const DEAD: u32 = 0x100;
const STRUCTURE: u32 = 0x1_0000;
const PAUSED: u32 = 0x20_0000;
const CONSTRUCTING: u32 = 0x200_0000;
const FLYING: u32 = 0x2000_0000;
const KIND: u32 = 0x248;
const PEON: u32 = 0x10;
/// Its orders' first, an agent; who struck it last, an agent's number.
const ORDER: u32 = 0x19C;
const KILLER: u32 = 0x250;
/// How many keep its abilities off: those of spells, all of them hidden.
const NO_SPELLS: u32 = 0x1BC;
const NO_ABILITIES: u32 = 0x1C4;
/// The abilities that strike, move, carry.
const ATTACK: u32 = 0x1E8;
const MOVES: u32 = 0x1EC;
const INVENTORY: u32 = 0x1F8;

// An ability: how many turned it off, of them hiding its button, a third
// count (its order refused), those by a pause.
const OFF: u32 = 0x3C;
const HID: u32 = 0x40;
const REFUSED: u32 = 0x44;
const BY_PAUSE: u32 = 0x48;
/// The one that moves: in its flags, that it holds its place.
const HOLDS: u32 = 0x200;
/// The one that strikes: whom, an agent's number.
const A_TARGET: u32 = 0x6C;
/// An order: gone, whom, an agent's number.
const O_GONE: u32 = 0x20;
const O_TARGET: u32 = 0x58;

/// (thiscall: the ability; hide, 1), its undoing; the third count, one more,
/// one less (fastcall).
const DISABLE: u32 = 0x6F05_2B60;
const ENABLE: u32 = 0x6F05_2BC0;
const REFUSE: u32 = 0x6F04_0000;
const ACCEPT: u32 = 0x6F04_0020;
/// All of a unit's (thiscall: it; hide, off, spells alone, 0).
const DISABLE_ALL: u32 = 0x6F07_67F0;
/// Held once more (thiscall: it; 0), once less (fastcall); kept from harm once
/// more, once less (thiscall: it; 1).
const HOLD: u32 = 0x6F2A_6440;
const RELEASE: u32 = 0x6F28_2B30;
const PROTECT: u32 = 0x6F07_96F0;
const EXPOSE: u32 = 0x6F07_9730;
/// (thiscall: it; the id, of its kind too, by its base's id, 1, 1.)
const ABILITY: u32 = 0x6F07_87D0;
const N_IS_TYPE: u32 = 0x6F3C_7E90;
const T_SNARED: u32 = 13;
/// A type's looks and texts (fastcall: the type), in it the lists of what it
/// sells, has made (units, items, items): how many, then where they are, 12
/// bytes each, its type at +4 (0 in an empty list's one).
const TYPE_UI: u32 = 0x6F32_C880;
const SELLS: [u32; 3] = [0x1D8, 0x1F0, 0x208];
/// What gathers: a peasant's or a ghoul's, a peon's, a wisp's, an acolyte's.
const GATHERS: [&[u8; 4]; 4] = [b"Ahar", b"Ahrl", b"Awha", b"Aaha"];

/// An agent's number put somewhere (thiscall: where; the agent). A unit dies
/// (its method: a real's place, 0).
const NUMBER_OF: u32 = 0x6F04_19C0;
const M_DIE: u32 = 0x124;
const ZERO: u32 = 0x6FAA_E470;

/// The world's bounds (fastcall: where; 0): the least y, x, the most.
const BOUNDS: u32 = 0x6F00_F560;
/// A pixel of the minimap's, in the world.
const PIXEL: f32 = 32.0;

/// Where units gather (thiscall: the ability; two reals' place): 0 none set.
const RALLY: u32 = 0x6F05_8EE0;

/// A player's selection: units by the order of their importance.
const PLAYER_OF: u32 = 0x6F3B_D4D0;
const SELECTION: u32 = 0x34;
const LIST_AT: u32 = 0x6F42_1A20;
const L_COUNT: u32 = 0x10;

// Work: a building's being built, made another, its queue.
const BUILT: u32 = u32::from_be_bytes(*b"ABnP");
const UPGRADED: u32 = u32::from_be_bytes(*b"AUnP");
const QUEUE: u32 = u32::from_be_bytes(*b"Aque");
/// The whole time (a value, then its real), what's left (one that grows).
const WHOLE: u32 = 0x74;
const LEFT: u32 = 0x7C;
const VALUE_NOW: u32 = 0x6F47_73A0;
/// Begun with a time (thiscall: the ability; the real's place); its progress
/// set (the method: 0 to 100).
const BEGIN: u32 = 0x6F02_3A30;
const M_PROGRESS: u32 = 0x2FC;
/// The queue's places: types, the heroes' agents, the upgrades' levels.
const PLACES: u32 = 7;
const Q_TYPE: u32 = 0xA4;
const Q_HERO: u32 = 0xC4;
const Q_LEVEL: u32 = 0x11C;
/// A place cancelled (thiscall: the ability; which, 1 told, 0): paid back,
/// the next begun.
const CANCEL: u32 = 0x6F06_2320;
/// Whether a type's an upgrade, a unit (fastcall); how long they take
/// (fastcall: the type; the level).
const IS_UPGRADE: u32 = 0x6F2B_0000;
const IS_UNIT: u32 = 0x6F29_D2F0;
const UNIT_TIME: u32 = 0x6F29_B7A0;
const UPGRADE_TIME: u32 = 0x6F2B_02A0;

/// A script's `UnitEnable..`: what of a unit's is off, 1, and its second
/// way too, 2.
#[derive(Default, Clone, Copy, PartialEq)]
struct Off([u32; 3]);

const OF: [u32; 3] = [MOVES, ATTACK, INVENTORY];
const MOVE: usize = 0;
const STRIKE: usize = 1;
const CARRY: usize = 2;

static TURNED: Mutex<BTreeMap<(u32, u32), Off>> = Mutex::new(BTreeMap::new());

/// Nothing of the last game's carried into the next.
pub fn forget() {
    TURNED.lock().unwrap().clear();
}

pub fn save(w: &mut Vec<u8>) {
    let t = TURNED.lock().unwrap();
    saved::u32(w, t.len() as u32);
    for (id, off) in t.iter() {
        [id.0, id.1].into_iter().chain(off.0).for_each(|v| saved::u32(w, v));
    }
}

pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let (id, off) = ((r.u32()?, r.u32()?), Off([r.u32()?, r.u32()?, r.u32()?]));
        // (One removed before the save.)
        if agent(cpu, id).is_some() {
            TURNED.lock().unwrap().insert(id, off);
        }
    }
    Ok(())
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn count(at: u32) -> i32 {
    rd(at) as i32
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

fn given(c: &Call, n: u32) -> Option<f32> {
    Some(f32::from_bits(rd(c.arg(n)))).filter(|v| v.is_finite())
}

fn ability(cpu: &mut dyn Cpu, u: u32, id: u32) -> Option<u32> {
    Some(hook::call_fast(cpu, ABILITY, u, 0, &[id, 0, 0, 1, 1])).filter(|a| *a != 0)
}

// States.

fn state(c: &mut Call, bit: u32) -> u64 {
    unit(c).is_some_and(|u| rd(u + STATE) & bit != 0) as u64
}

fn is_normal(u: u32) -> bool {
    rd(u + FLAGS) & THERE != 0 && rd(u + STATE) & HIDDEN == 0
}

fn normal(c: &mut Call) -> u64 {
    let any = c.arg(1) != 0;
    unit(c).is_some_and(|u| any || is_normal(u)) as u64
}

fn idle(c: &mut Call) -> u64 {
    unit(c).is_some_and(|u| rd(u + STATE) & IDLE != 0 && is_normal(u)) as u64
}

/// Held by more than a script's `PauseUnit`.
fn stunned(c: &mut Call) -> u64 {
    unit(c).is_some_and(is_stunned) as u64
}

pub(super) fn is_stunned(u: u32) -> bool {
    count(u + HELD) > by_pause(u)
}

fn by_pause(u: u32) -> i32 {
    (rd(u + STATE) & PAUSED != 0) as i32
}

fn stun(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    if c.arg(1) != 0 {
        hook::call_fast(c.cpu, HOLD, u, 0, &[0]);
    } else if count(u + HELD) > by_pause(u) {
        hook::call_fast(c.cpu, RELEASE, u, 0, &[]);
    }
    0
}

fn is_snared(c: &mut Call) -> bool {
    let h = c.arg(0);
    c.cpu.call(N_IS_TYPE, &[h, T_SNARED]) != 0
}

fn snared(c: &mut Call) -> u64 {
    (unit(c).is_some() && is_snared(c)) as u64
}

fn sells(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let ui = hook::call_fast(c.cpu, TYPE_UI, rd(u + TYPE), 0, &[]);
    (ui != 0 && SELLS.iter().any(|at| (0..rd(ui + at)).any(|k| rd(rd(ui + at + 4) + 12 * k + 4) != 0))) as u64
}

fn gathers(c: &mut Call) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    GATHERS.iter().any(|id| ability(c.cpu, u, u32::from_be_bytes(**id)).is_some()) as u64
}

fn targetable(c: &mut Call) -> u64 {
    unit(c).is_some_and(|u| rd(u + STATE) & DEAD == 0 && rd(u + 0x20) & 2 != 0) as u64
}

/// Counts of what holds it: 0 stuns and pauses, 1 its being invulnerable, 2 its
/// sleep.
const COUNTS: [u32; 3] = [HELD, UNHARMED, ASLEEP];

fn control(c: &mut Call) -> u64 {
    let k = c.arg(1) as usize;
    COUNTS.get(k).and_then(|at| unit(c).map(|u| rd(u + at))).unwrap_or(0) as u64
}

/// (Told to the unit as the game does, once: the first's or the last's.)
fn set_control(c: &mut Call) -> u64 {
    let (k, to) = (c.arg(1) as usize, (c.arg(2) as i32).max(0));
    let (Some(u), Some(at)) = (unit(c), COUNTS.get(k)) else { return 0 };
    let at = u + at;
    let is = count(at).max(0);
    let (more, less): ((u32, &[u32]), (u32, &[u32])) = match k {
        0 => ((HOLD, &[0]), (RELEASE, &[])),
        1 => ((PROTECT, &[1]), (EXPOSE, &[1])),
        _ => {
            wr(at, to as u32);
            return 0;
        }
    };
    if to > 0 && is == 0 {
        hook::call_fast(c.cpu, more.0, u, 0, more.1);
    } else if to == 0 && is > 0 {
        wr(at, 1);
        hook::call_fast(c.cpu, less.0, u, 0, less.1);
    }
    wr(at, to as u32);
    0
}

// Turned off.

fn works(u: u32, of: usize) -> bool {
    let a = rd(u + OF[of]);
    a != 0 && [OFF, HID, REFUSED, BY_PAUSE].iter().all(|at| count(a + at) <= 0)
}

fn enabled(c: &mut Call, of: usize) -> u64 {
    unit(c).is_some_and(|u| works(u, of)) as u64
}

/// Whether it may move at all: a pause and a stun don't count.
fn movable(c: &mut Call) -> u64 {
    let (hold, sleep) = (c.arg(1) != 0, c.arg(2) != 0);
    let Some(u) = unit(c) else { return 0 };
    let a = rd(u + MOVES);
    (a != 0
        && rd(u + STATE) & (STRUCTURE | DEAD) == 0
        && count(a + OFF) <= count(a + BY_PAUSE)
        && !(hold && rd(a + FLAGS) & HOLDS != 0)
        && !(sleep && count(u + ASLEEP) > 0)
        && !is_snared(c)) as u64
}

/// On or off, the second way with it; the same again changes nothing.
fn enable(c: &mut Call, of: usize) -> u64 {
    let to = if c.arg(1) != 0 { 0 } else { 1 | (c.arg(2) != 0) as u32 * 2 };
    let Some(u) = unit(c) else { return 0 };
    let a = rd(u + OF[of]);
    if a == 0 {
        return 0;
    }
    let id = id_of(u);
    let mut off = TURNED.lock().unwrap().get(&id).copied().unwrap_or_default();
    // (Its ability made anew since is on.)
    let is = if count(a + OFF) > 0 { off.0[of] } else { 0 };
    if to & 1 != is & 1 {
        hook::call_fast(c.cpu, if to & 1 != 0 { DISABLE } else { ENABLE }, a, 0, &[1, 1]);
    }
    if to & 2 != is & 2 {
        hook::call_fast(c.cpu, if to & 2 != 0 { REFUSE } else { ACCEPT }, a, 0, &[]);
    }
    off.0[of] = to;
    let mut t = TURNED.lock().unwrap();
    if off == Off::default() {
        t.remove(&id);
    } else {
        t.insert(id, off);
    }
    drop(t);
    fields::show(c.cpu, u);
    0
}

fn all_off(c: &mut Call, hide: bool) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(u) = unit(c)
        && (on || count(u + if hide { NO_ABILITIES } else { NO_SPELLS }) > 0)
    {
        hook::call_fast(c.cpu, DISABLE_ALL, u, 0, &[hide as u32, on as u32, !hide as u32, 0]);
        fields::show(c.cpu, u);
    }
    0
}

// Its target: its order's, else whom it strikes.

fn target(cpu: &mut dyn Cpu, u: u32) -> Option<u32> {
    let named = |cpu: &mut dyn Cpu, at: u32| agent(cpu, (rd(at), rd(at + 4)));
    if let Some(o) = named(cpu, u + ORDER)
        && rd(o + O_GONE) == 0
        && let Some(t) = named(cpu, o + O_TARGET)
    {
        return Some(t);
    }
    let a = rd(u + ATTACK);
    if a == 0 { None } else { named(cpu, a + A_TARGET) }
}

/// (`base` 0: whatever it is.)
fn target_of(c: &mut Call, base: u32) -> u64 {
    let t = unit(c).and_then(|u| target(c.cpu, u)).filter(|t| base == 0 || is_a(c.cpu, *t, base));
    handle(c.cpu, t)
}

// Its life's time.

/// The whole of it, as it was given.
const LIFE_WHOLE: u32 = 0xD0;

fn life(c: &mut Call) -> Option<u32> {
    let u = unit(c)?;
    ability(c.cpu, u, reforged_units::TIMED_LIFE)
}

fn life_left(c: &mut Call) -> u64 {
    life(c).map_or(0, |b| buffs::left(c.cpu, b).to_bits()) as u64
}

/// (None left is the end at once.)
fn set_life(c: &mut Call) -> u64 {
    if let (Some(b), Some(to)) = (life(c), given(c, 1)) {
        buffs::set_left(c.cpu, b, to.max(SOON));
    }
    0
}

fn life_again(c: &mut Call) -> u64 {
    if let Some(b) = life(c) {
        let whole = f32::from_bits(rd(b + LIFE_WHOLE));
        if whole > 0.0 {
            buffs::set_left(c.cpu, b, whole);
        }
    }
    0
}

/// The shortest time a timer takes.
const SOON: f32 = 0.01;

// Its death.

fn set_killer_of(c: &mut Call) -> Option<u32> {
    let u = unit(c)?;
    let h = c.arg(1);
    let by = super::handlelists::object(c.cpu, h).filter(|o| is_a(c.cpu, *o, UNIT));
    hook::call_fast(c.cpu, NUMBER_OF, u + KILLER, 0, &[by.unwrap_or(0)]);
    Some(u)
}

fn set_killer(c: &mut Call) -> u64 {
    set_killer_of(c);
    0
}

fn kill(c: &mut Call) -> u64 {
    if unit(c).is_some_and(|u| rd(u + STATE) & DEAD == 0)
        && let Some(u) = set_killer_of(c)
    {
        method(c.cpu, u, M_DIE, &[ZERO]);
    }
    0
}

// Places.

/// (None set: where it is.)
fn rally(c: &mut Call, axis: u32) -> u64 {
    let Some(u) = unit(c) else { return 0 };
    let Some(a) = ability(c.cpu, u, u32::from_be_bytes(*b"ARal")) else { return 0 };
    if let Some(v) = with(&[0, 0], |at| (hook::call_fast(c.cpu, RALLY, a, 0, &[at]) != 0).then(|| rd(at + 4 * axis))) {
        return v as u64;
    }
    let h = c.arg(0);
    c.cpu.call(N_PLACE[axis as usize], &[h]) as u64
}

/// The natives of where a unit is.
const N_PLACE: [u32; 2] = [0x6F3C_5510, 0x6F3C_5550];

/// In the minimap's pixels from its lower left, 32 of the world's each.
fn on_minimap(c: &mut Call, axis: u32) -> u64 {
    if unit(c).is_none() {
        return 0;
    }
    let least = with(&[0; 4], |at| {
        hook::call_fast(c.cpu, BOUNDS, at, 0, &[]);
        f32::from_bits(rd(at + 4 * (1 - axis)))
    });
    let h = c.arg(0);
    let is = f32::from_bits(c.cpu.call(N_PLACE[axis as usize], &[h]));
    ((is - least) / PIXEL).to_bits() as u64
}

// Selections.

fn selection(c: &mut Call) -> Option<u32> {
    let player = c.arg(0);
    if player == 0 {
        return None;
    }
    let p = Some(hook::call_fast(c.cpu, PLAYER_OF, player, 0, &[])).filter(|p| *p != 0)?;
    Some(rd(p + SELECTION)).filter(|s| *s != 0)
}

fn selected(c: &mut Call) -> u64 {
    selection(c).map_or(0, |s| rd(s + L_COUNT)) as u64
}

/// `n` of how many there are.
fn selected_at(c: &mut Call, n: impl FnOnce(u32) -> u32) -> u64 {
    let Some(s) = selection(c) else { return 0 };
    let n = n(rd(s + L_COUNT));
    if n >= rd(s + L_COUNT) {
        return 0;
    }
    let u = Some(hook::call_fast(c.cpu, LIST_AT, s, 0, &[n])).filter(|u| *u != 0);
    handle(c.cpu, u)
}

// Work.

/// The ability that does it, while it does.
fn work(c: &mut Call, id: u32) -> Option<u32> {
    let u = unit(c)?;
    ability(c.cpu, u, id).filter(|a| id != QUEUE || rd(a + Q_TYPE) != 0)
}

fn left(cpu: &mut dyn Cpu, a: u32) -> f32 {
    f32::from_bits(with(&[0], |at| {
        hook::call_fast(cpu, VALUE_NOW, a + LEFT, 0, &[at]);
        rd(at)
    }))
    .max(0.0)
}

fn work_left(c: &mut Call, id: u32) -> u64 {
    work(c, id).map_or(0.0, |a| left(c.cpu, a)).to_bits() as u64
}

/// A part, 0 to 1.
fn progress(c: &mut Call, id: u32) -> u64 {
    work(c, id)
        .map_or(0.0, |a| {
            let whole = f32::from_bits(rd(a + WHOLE + 4));
            if whole > 0.0 { (1.0 - left(c.cpu, a) / whole).clamp(0.0, 1.0) } else { 0.0 }
        })
        .to_bits() as u64
}

/// Begun anew with that time, as UjAPI's.
fn set_left(c: &mut Call, id: u32) -> u64 {
    if let (Some(a), Some(to)) = (work(c, id), given(c, 1)) {
        with(&[to.max(SOON).to_bits()], |at| hook::call_fast(c.cpu, BEGIN, a, 0, &[at]));
    }
    0
}

/// Of the time its type takes, a hero's revival of what it has.
fn set_progress(c: &mut Call) -> u64 {
    let to = (c.arg(1) as i32).clamp(0, 100) as u32;
    let Some(a) = work(c, QUEUE) else { return 0 };
    if rd(a + Q_HERO) & rd(a + Q_HERO + 4) == u32::MAX {
        let of = rd(a + Q_TYPE);
        let whole = if is(c.cpu, IS_UPGRADE, of) {
            hook::call_fast(c.cpu, UPGRADE_TIME, of, rd(a + Q_LEVEL), &[])
        } else {
            hook::call_fast(c.cpu, UNIT_TIME, of, 0, &[])
        } as i32;
        if whole > 0 {
            with(&[(whole as f32).to_bits()], |at| method(c.cpu, a + WHOLE, 0, &[at, 1]));
        }
    }
    method(c.cpu, a, M_PROGRESS, &[to]);
    0
}

fn is(cpu: &mut dyn Cpu, what: u32, of: u32) -> bool {
    hook::call_fast(cpu, what, of, 0, &[]) != 0
}

/// A queue's place that holds something: the ability, the place.
fn place(c: &mut Call) -> Option<(u32, u32)> {
    let k = c.arg(1);
    let a = work(c, QUEUE)?;
    (k < PLACES && rd(a + Q_TYPE + 4 * k) != 0).then_some((a, k))
}

/// (The queue's one for both: a research's native tells of upgrades alone.)
fn queued(c: &mut Call, upgrades: bool) -> u64 {
    let Some((a, k)) = place(c) else { return 0 };
    let of = rd(a + Q_TYPE + 4 * k);
    if upgrades && !is(c.cpu, IS_UPGRADE, of) { 0 } else { of as u64 }
}

/// The place's type alone, of the same kind as was: its time and price are as
/// they were.
fn set_queued(c: &mut Call) -> u64 {
    let to = c.arg(2);
    if let Some((a, k)) = place(c) {
        let at = a + Q_TYPE + 4 * k;
        let kind = if is(c.cpu, IS_UPGRADE, rd(at)) { IS_UPGRADE } else { IS_UNIT };
        if rd(a + Q_HERO + 12 * k) & rd(a + Q_HERO + 12 * k + 4) == u32::MAX && is(c.cpu, kind, to) {
            wr(at, to);
            if let Some(u) = unit(c) {
                fields::show(c.cpu, u);
            }
        }
    }
    0
}

fn cancel(c: &mut Call) -> u64 {
    if let Some((a, k)) = place(c) {
        hook::call_fast(c.cpu, CANCEL, a, 0, &[k, 1, 0]);
    }
    0
}

pub const NATIVES: &[Native] = &[
    Native { name: "IsUnitIdle", signature: "(Hunit;)B", handler: idle },
    Native { name: "IsUnitMoving", signature: "(Hunit;)B", handler: |c| unit(c).is_some_and(|u| rd(u + FLAGS) & MOVING != 0) as u64 },
    Native { name: "IsUnitStunned", signature: "(Hunit;)B", handler: stunned },
    Native { name: "SetUnitStunned", signature: "(Hunit;B)V", handler: stun },
    Native { name: "IsUnitSnared", signature: "(Hunit;)B", handler: snared },
    Native { name: "IsUnitTower", signature: "(Hunit;)B", handler: |c| state(c, STRUCTURE) },
    Native { name: "IsUnitShop", signature: "(Hunit;)B", handler: sells },
    Native { name: "IsUnitPeon", signature: "(Hunit;)B", handler: |c| unit(c).is_some_and(|u| rd(u + KIND) & PEON != 0) as u64 },
    Native { name: "IsUnitGatherer", signature: "(Hunit;)B", handler: gathers },
    Native { name: "IsUnitConstructing", signature: "(Hunit;)B", handler: |c| state(c, CONSTRUCTING) },
    Native { name: "IsUnitFlying", signature: "(Hunit;)B", handler: |c| state(c, FLYING) },
    Native { name: "IsUnitStateNormal", signature: "(Hunit;B)B", handler: normal },
    Native { name: "IsUnitTargetable", signature: "(Hunit;)B", handler: targetable },
    Native { name: "GetUnitControlCount", signature: "(Hunit;I)I", handler: control },
    Native { name: "SetUnitControlCount", signature: "(Hunit;II)V", handler: set_control },
    Native { name: "IsUnitMovable", signature: "(Hunit;BB)B", handler: movable },
    Native { name: "IsUnitMovementEnabled", signature: "(Hunit;)B", handler: |c| enabled(c, MOVE) },
    Native { name: "UnitEnableMovement", signature: "(Hunit;BB)V", handler: |c| enable(c, MOVE) },
    Native { name: "IsUnitAttackEnabled", signature: "(Hunit;)B", handler: |c| enabled(c, STRIKE) },
    Native { name: "UnitEnableAttack", signature: "(Hunit;BB)V", handler: |c| enable(c, STRIKE) },
    Native { name: "IsUnitInventoryEnabled", signature: "(Hunit;)B", handler: |c| enabled(c, CARRY) },
    Native { name: "UnitEnableInventory", signature: "(Hunit;BB)V", handler: |c| enable(c, CARRY) },
    Native { name: "UnitApplySilence", signature: "(Hunit;B)V", handler: |c| all_off(c, false) },
    Native { name: "UnitDisableAbilities", signature: "(Hunit;B)V", handler: |c| all_off(c, true) },
    Native { name: "GetUnitRemainingTimedLife", signature: "(Hunit;)R", handler: life_left },
    Native { name: "SetUnitRemainingTimedLife", signature: "(Hunit;R)V", handler: set_life },
    Native { name: "UnitRestartTimedLife", signature: "(Hunit;)V", handler: life_again },
    Native { name: "SetUnitKiller", signature: "(Hunit;Hunit;)V", handler: set_killer },
    Native { name: "KillUnitEx", signature: "(Hunit;Hunit;)V", handler: kill },
    Native { name: "GetUnitTarget", signature: "(Hunit;)Hwidget;", handler: |c| target_of(c, 0) },
    Native { name: "GetUnitTargetUnit", signature: "(Hunit;)Hunit;", handler: |c| target_of(c, UNIT) },
    Native { name: "GetUnitTargetItem", signature: "(Hunit;)Hitem;", handler: |c| target_of(c, ITEM) },
    Native { name: "GetUnitTargetDestructable", signature: "(Hunit;)Hdestructable;", handler: |c| target_of(c, DESTRUCTABLE) },
    Native { name: "GetUnitRallyPointX", signature: "(Hunit;)R", handler: |c| rally(c, 0) },
    Native { name: "GetUnitRallyPointY", signature: "(Hunit;)R", handler: |c| rally(c, 1) },
    Native { name: "GetUnitMinimapX", signature: "(Hunit;)R", handler: |c| on_minimap(c, 0) },
    Native { name: "GetUnitMinimapY", signature: "(Hunit;)R", handler: |c| on_minimap(c, 1) },
    Native { name: "GetUnitSelectedCountByPlayer", signature: "(Hplayer;)I", handler: selected },
    Native {
        name: "GetUnitInSelectionByIndex",
        signature: "(Hplayer;I)Hunit;",
        handler: |c| {
            let k = c.arg(1);
            selected_at(c, |_| k)
        },
    },
    Native { name: "GetFirstUnitInSelection", signature: "(Hplayer;)Hunit;", handler: |c| selected_at(c, |_| 0) },
    Native { name: "GetLastUnitInSelection", signature: "(Hplayer;)Hunit;", handler: |c| selected_at(c, |n| n.wrapping_sub(1)) },
    Native { name: "UnitGetConstructionProgress", signature: "(Hunit;)R", handler: |c| progress(c, BUILT) },
    Native { name: "UnitGetConstructionRemainingTime", signature: "(Hunit;)R", handler: |c| work_left(c, BUILT) },
    Native { name: "UnitSetConstructionRemainingTime", signature: "(Hunit;R)V", handler: |c| set_left(c, BUILT) },
    Native { name: "UnitGetUpgradeProgress", signature: "(Hunit;)R", handler: |c| progress(c, UPGRADED) },
    Native { name: "UnitGetUpgradeRemainingTime", signature: "(Hunit;)R", handler: |c| work_left(c, UPGRADED) },
    Native { name: "UnitSetUpgradeRemainingTime", signature: "(Hunit;R)V", handler: |c| set_left(c, UPGRADED) },
    Native { name: "UnitGetTrainingProgress", signature: "(Hunit;)R", handler: |c| progress(c, QUEUE) },
    Native { name: "UnitSetTrainingProgress", signature: "(Hunit;I)V", handler: set_progress },
    Native { name: "UnitGetTrainingRemainingTime", signature: "(Hunit;)R", handler: |c| work_left(c, QUEUE) },
    Native { name: "UnitSetTrainingRemainingTime", signature: "(Hunit;R)V", handler: |c| set_left(c, QUEUE) },
    Native { name: "UnitGetTrainingTypeIdAt", signature: "(Hunit;I)I", handler: |c| queued(c, false) },
    Native { name: "UnitCancelTrainingAt", signature: "(Hunit;I)V", handler: cancel },
    Native { name: "UnitSetTrainingTypeIdAt", signature: "(Hunit;II)V", handler: set_queued },
    Native { name: "UnitGetResearchProgress", signature: "(Hunit;)R", handler: |c| progress(c, QUEUE) },
    Native { name: "UnitSetResearchProgress", signature: "(Hunit;I)V", handler: set_progress },
    Native { name: "UnitGetResearchRemainingTime", signature: "(Hunit;)R", handler: |c| work_left(c, QUEUE) },
    Native { name: "UnitSetResearchRemainingTime", signature: "(Hunit;R)V", handler: |c| set_left(c, QUEUE) },
    Native { name: "UnitGetResearchTypeIdAt", signature: "(Hunit;I)I", handler: |c| queued(c, true) },
    Native { name: "UnitCancelResearchAt", signature: "(Hunit;I)V", handler: cancel },
    Native { name: "UnitSetResearchTypeIdAt", signature: "(Hunit;II)V", handler: set_queued },
];
