//! UjAPI's natives of players (docs/ujapi.md): players and forces as bits,
//! whose game it is, how much a player does, how far their units look for a
//! way, whose chat isn't shown, and gold and lumber given by one to another
//! with its event, EVENT_PLAYER_TRADE_RESOURCE.
//!
//! What's given by the allies' menu comes to every player's game as a
//! command; its event is told there, and the natives do the same by the
//! same functions of the game's, so its taxes, upkeep and score are its own.

use super::features::Native;
use super::frame_events::TRIGGER_EVENT_ID;
use super::reforged_abilities::{rd, wr};
use super::{buffs, reforged_input, reforged_orders, widget_events};
use crate::cpu::{Call, Cpu};
use crate::hook;
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// The game: its players (thiscall: the number), its settings (+0x38 the
/// map's flags), this machine's player's number.
const GAME: u32 = 0x6FAB_65F4;
const PLAYER_AT: u32 = 0x6F3A_1650;
const SETTINGS: u32 = 0x30;
const MAP_FLAGS: u32 = 0x38;
const LOCAL: u32 = 0x28;
/// A player, a force by its handle (fastcall); a player's number; a force's
/// players, a state's object.
const PLAYER_OF: u32 = 0x6F3B_D4D0;
const FORCE_OF: u32 = 0x6F3B_D5F0;
const NUMBER: u32 = 0x30;
const FORCE_PLAYERS: u32 = 0x24;
/// A state's value, put (thiscall: the state; the value). A player's states:
/// 16 bytes each from +0x40, by JASS's numbers; gold, lumber and what's
/// gathered or lost in tenths.
const STATE: u32 = 0x6F47_3170;
const SET_STATE: u32 = 0x6F47_3140;
const STATES: u32 = 0x40;
const GOLD: u32 = 1;
const UPKEEP_RATE: u32 = 13;
const LOST_TO_UPKEEP: u32 = 17;
/// The score's: received from others, given to them (gold; lumber after).
const RECEIVED: u32 = 21;
const GIVEN: u32 = 23;
/// What others take of a player's gold, 12 percents; of the lumber.
const TAXES: u32 = 0x1E4;
const TAXES_SIZE: u32 = 0x34;
/// Gold, lumber added (thiscall: the player; how much, whether the upkeep,
/// the taxes are taken of it, whether it's counted as gathered).
const ADD: [u32; 2] = [0x6F41_6A00, 0x6F41_6A40];
/// The command of one that gives (fastcall: it: the player +0x15, to whom
/// +0x18, gold, lumber).
const TRADE: u32 = 0x6F43_EB60;
const C_PLAYER: u32 = 0x15;
const C_TO: u32 = 0x18;
const C_GOLD: u32 = 0x1C;
const C_LUMBER: u32 = 0x20;
/// The map's flags of trading: locked, allies only; a player's alliances
/// (thiscall), whether another is their ally (thiscall: them; the number).
const LOCKED: u32 = 0x100;
const ALLIES_ONLY: u32 = 0x200;
const ALLIANCE: u32 = 0x6F41_B420;
const IS_ALLY: u32 = 0x6F27_6170;
/// The interface; its line of what's given (thiscall: gold, lumber, whose).
const GAME_UI: u32 = 0x6FAB_4F80;
const TELL_GIVEN: u32 = 0x6F2F_B360;
/// Whether the interface shows nothing of a player's chat and pings
/// (thiscall: the interface; the number).
const IGNORED: u32 = 0x6F2F_40A0;
/// The players' queues for a way, four each, and each one's most looks.
const QUEUES: u32 = 0x6FA8_4FF8;
const QUEUES_SIZE: u32 = 0x70;
const QUEUE_SIZE: u32 = 0x1C;
const MOST_LOOKS: u32 = 4;
const LOOKS: [u32; 4] = [800, 300, 900, 1100];
/// Which player one of the net's numbers (from 1, the host's the first) is
/// (fastcall: the number, 0; 0xFF none): the same in every player's game.
const NET_PLAYER: u32 = 0x6F54_F3F0;
const N_PLAYER: u32 = 0x6F3B_BB30;
const N_EVENT_ID: u32 = 0x6F3B_B2C0;
const PLAYERS: u32 = 16;

/// The commands that are a player's own doing: the orders' six, selecting, a
/// group made, taken, an item picked, a hero's revival called off, a unit out
/// of the queue, Esc, the menus of a hero's skills and of buildings.
const DONE: [u32; 15] = [
    0x6F2C_CE10, 0x6F2C_D020, 0x6F2C_D4E0, 0x6F2C_DA40, 0x6F2C_DFF0, 0x6F2C_EC70, 0x6F2C_EFD0, 0x6F2C_F200, 0x6F2C_CC10, 0x6F2C_EAB0, 0x6F2C_B8E0, 0x6F43_ED50, 0x6F43_ED90,
    0x6F43_EDC0, 0x6F2C_E550,
];
const SELECTS: u32 = 0x6F2C_EC70;
/// Selecting: 1 these, 2 no more these (sent before the next are).
const S_HOW: u32 = 0x18;

const EVENT: u32 = 350;
/// Its number for the game, whose 350 is another (an item moved).
const EVENT_TOLD: u32 = 1350;
/// The response its number is kept as (the game's own: the event).
const R_TRADE: u32 = 4;

const CANCELLED: u32 = 1;
const UNLOCKED: u32 = 2;
const TO_ANY: u32 = 4;
const NO_SOURCE_UPKEEP: u32 = 8;
const NO_SOURCE_TAX: u32 = 0x10;
const NO_SOURCE_LOSS: u32 = 0x20;
const NO_TARGET_UPKEEP: u32 = 0x40;
const NO_TARGET_TAX: u32 = 0x80;
const NO_TARGET_LOSS: u32 = 0x100;
const SILENT: u32 = 0x200;
const AT_FIRST: u32 = NO_SOURCE_UPKEEP | NO_SOURCE_TAX | NO_SOURCE_LOSS | NO_TARGET_TAX | NO_TARGET_LOSS;
const ALL: u32 = 0x3FF;

/// One gives another: their numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Trade {
    from: Option<u32>,
    to: Option<u32>,
    of: [u32; 2],
    state: u32,
}

struct Kept {
    /// Those told whose triggers may still ask, by their numbers.
    trades: BTreeMap<u32, Trade>,
    next: u32,
    /// Whose chat isn't shown to anyone; to whom each one's isn't.
    muted: u32,
    muted_for: [u32; PLAYERS as usize],
    done: [u32; PLAYERS as usize],
    /// The players by the net's numbers as the game began, the host first.
    joined: Vec<u32>,
    looks: bool,
}

static KEPT: Mutex<Kept> =
    Mutex::new(Kept { trades: BTreeMap::new(), next: 1, muted: 0, muted_for: [0; PLAYERS as usize], done: [0; PLAYERS as usize], joined: Vec::new(), looks: false });
static ON_TRADE: AtomicU32 = AtomicU32::new(0);

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(&mut KEPT.lock().unwrap())
}

/// The number of a player of a handle.
fn number(c: &mut Call, arg: u32) -> Option<u32> {
    let h = c.arg(arg);
    let p = if h == 0 { 0 } else { hook::call_fast(c.cpu, PLAYER_OF, h, 0, &[]) };
    (p != 0).then(|| rd(p + NUMBER) & 0xFF).filter(|n| *n < PLAYERS)
}

fn give(cpu: &mut dyn Cpu, number: Option<u32>) -> u64 {
    number.map_or(0, |n| cpu.call(N_PLAYER, &[n])) as u64
}

fn player(cpu: &mut dyn Cpu, number: u32) -> u32 {
    let game = rd(GAME);
    if game == 0 { 0 } else { hook::call_fast(cpu, PLAYER_AT, game, 0, &[number]) }
}

fn state(cpu: &mut dyn Cpu, p: u32, n: u32) -> u32 {
    hook::call_fast(cpu, STATE, p + STATES + n * 16, 0, &[])
}

fn add_state(cpu: &mut dyn Cpu, p: u32, n: u32, more: u32) {
    let v = state(cpu, p, n).wrapping_add(more);
    hook::call_fast(cpu, SET_STATE, p + STATES + n * 16, 0, &[v]);
}

// One gives another.

/// Told to the one's triggers, then done as they left it.
fn trade(cpu: &mut dyn Cpu, from: u32, to: u32, of: [u32; 2]) {
    if of == [0, 0] {
        return;
    }
    let mut t = Trade { from: Some(from), to: Some(to), of, state: AT_FIRST };
    let ally = allied(cpu, from, to);
    if widget_events::heard(EVENT, from) {
        let waits = if kept(|k| k.trades.len() >= 64) { reforged_orders::responses(R_TRADE) } else { Vec::new() };
        let n = kept(|k| {
            if k.trades.len() >= 64 {
                k.trades.retain(|n, _| waits.contains(n));
            }
            while k.trades.contains_key(&k.next) {
                k.next = k.next % 0xF_FFFF + 1;
            }
            k.trades.insert(k.next, t);
            k.next
        });
        widget_events::tell_player(cpu, EVENT, from, &[(TRIGGER_EVENT_ID, EVENT_TOLD), (R_TRADE, n)]);
        t = kept(|k| k.trades.get(&n).copied()).unwrap_or(t);
    }
    carry_out(cpu, &t, ally);
}

fn allied(cpu: &mut dyn Cpu, from: u32, to: u32) -> bool {
    let a = player(cpu, from);
    if a == 0 {
        return false;
    }
    let alliances = hook::call_fast(cpu, ALLIANCE, a, 0, &[]);
    hook::call_fast(cpu, IS_ALLY, alliances, 0, &[to]) != 0
}

/// `ally`: whether it was to one before its triggers had their say (who they
/// say it's to isn't asked, as with UjAPI).
fn carry_out(cpu: &mut dyn Cpu, t: &Trade, ally: bool) {
    let (Some(from), Some(to)) = (t.from, t.to) else { return };
    let (a, b) = (player(cpu, from), player(cpu, to));
    if t.state & CANCELLED != 0 || a == 0 || b == 0 {
        return;
    }
    let flags = rd(rd(rd(GAME) + SETTINGS) + MAP_FLAGS);
    if flags & LOCKED != 0 && t.state & UNLOCKED == 0 {
        return;
    }
    if flags & ALLIES_ONLY != 0 && t.state & TO_ANY == 0 && !ally {
        return;
    }
    let mut given = [0; 2];
    for i in 0..2 {
        given[i] = t.of[i].min(state(cpu, a, GOLD + i as u32) / 10);
        if given[i] != 0 {
            carry(cpu, t.state, i as u32, (a, from), b, given[i]);
        }
    }
    let ui = rd(GAME_UI);
    if t.state & SILENT == 0 && given != [0, 0] && ui != 0 && rd(rd(GAME) + LOCAL) & 0xFFFF == to {
        hook::call_fast(cpu, TELL_GIVEN, ui, 0, &[given[0], given[1], from]);
    }
}

/// Gold (0) or lumber (1): off the one's, what the one's upkeep and taxes
/// leave of it on to the other.
fn carry(cpu: &mut dyn Cpu, how: u32, i: u32, (a, from): (u32, u32), b: u32, much: u32) {
    let add = ADD[i as usize];
    hook::call_fast(cpu, add, a, 0, &[much.wrapping_neg(), 0, 0, 0]);
    add_state(cpu, a, GIVEN + i, much);
    let mut left = much;
    if how & NO_SOURCE_UPKEEP == 0 {
        let lost = part(much, state(cpu, a, UPKEEP_RATE + i));
        left -= lost;
        if how & NO_SOURCE_LOSS == 0 {
            add_state(cpu, a, LOST_TO_UPKEEP + i, lost * 10);
        }
    }
    if how & NO_SOURCE_TAX == 0 {
        for p in (0..12).filter(|p| *p != from) {
            let share = part(much, rd(a + TAXES + i * TAXES_SIZE + p * 4)).min(left);
            let other = if share == 0 { 0 } else { player(cpu, p) };
            if other != 0 {
                hook::call_fast(cpu, add, other, 0, &[share, 1, 0, 0]);
                left -= share;
            }
        }
    }
    let takes = |bit: u32| (how & bit == 0) as u32;
    hook::call_fast(cpu, add, b, 0, &[left, takes(NO_TARGET_UPKEEP), takes(NO_TARGET_TAX), takes(NO_TARGET_LOSS)]);
    add_state(cpu, b, RECEIVED + i, left);
}

fn part(of: u32, percent: u32) -> u32 {
    (of as u64 * percent.min(100) as u64 / 100) as u32
}

/// The command of the allies' menu.
fn on_trade(c: &mut Call) -> u64 {
    let command = c.ecx;
    let (from, to) = (rd(command + C_PLAYER) & 0xFF, rd(command + C_TO) & 0xFF);
    if from >= PLAYERS || to >= PLAYERS || !widget_events::heard(EVENT, from) {
        return hook::call_fast(c.cpu, ON_TRADE.load(Ordering::Relaxed), command, c.edx, &[]) as u64;
    }
    trade(c.cpu, from, to, [rd(command + C_GOLD), rd(command + C_LUMBER)]);
    1
}

/// `TriggerRegisterPlayerEvent` of this event; of another none.
pub(super) fn register(c: &mut Call) -> Option<u64> {
    if c.arg(2) != EVENT {
        return None;
    }
    let (trigger, of) = (c.arg(0), number(c, 1));
    Some(of.map_or(0, |p| widget_events::add_player(c.cpu, trigger, EVENT, p)))
}

fn give_resources(c: &mut Call) -> u64 {
    if let (Some(from), Some(to)) = (number(c, 0), number(c, 1)) {
        let of = [2, 3].map(|i| (c.arg(i) as i32).max(0) as u32);
        trade(c.cpu, from, to, of);
    }
    0
}

/// The script's number of an event of ours.
pub(super) fn number_for_script(event: u32) -> Option<u32> {
    (event == EVENT_TOLD).then_some(EVENT)
}

/// The one the trigger that runs is told of, by its number.
fn now(c: &mut Call) -> Option<u32> {
    if c.cpu.call(N_EVENT_ID, &[]) != EVENT {
        return None;
    }
    reforged_input::response(c.cpu, R_TRADE).filter(|n| kept(|k| k.trades.contains_key(n)))
}

fn told<R>(c: &mut Call, f: impl FnOnce(&mut Trade) -> R) -> Option<R> {
    let n = now(c)?;
    kept(|k| k.trades.get_mut(&n).map(f))
}

fn source(c: &mut Call) -> u64 {
    let p = told(c, |t| t.from).flatten();
    give(c.cpu, p)
}

fn target(c: &mut Call) -> u64 {
    let p = told(c, |t| t.to).flatten();
    give(c.cpu, p)
}

fn set_source(c: &mut Call) -> u64 {
    let p = number(c, 0);
    told(c, |t| t.from = p);
    0
}

fn set_target(c: &mut Call) -> u64 {
    let p = number(c, 0);
    told(c, |t| t.to = p);
    0
}

fn much<const I: usize>(c: &mut Call) -> u64 {
    told(c, |t| t.of[I]).unwrap_or(0) as u64
}

fn set_much<const I: usize>(c: &mut Call) -> u64 {
    let v = (c.arg(0) as i32).max(0) as u32;
    told(c, |t| t.of[I] = v);
    0
}

fn is_state(c: &mut Call) -> u64 {
    let s = c.arg(0);
    told(c, |t| t.state & s != 0).unwrap_or(false) as u64
}

fn set_state(c: &mut Call) -> u64 {
    let (s, on) = (c.arg(0) & ALL, c.arg(1) != 0);
    told(c, |t| t.state = if on { t.state | s } else { t.state & !s });
    0
}

// Players as bits, a force's.

fn mask(c: &mut Call) -> u64 {
    number(c, 0).map_or(0, |n| 1 << n)
}

fn force(c: &mut Call) -> u32 {
    let h = c.arg(0);
    let f = if h == 0 { 0 } else { hook::call_fast(c.cpu, FORCE_OF, h, 0, &[]) };
    if f == 0 { 0 } else { hook::call_fast(c.cpu, STATE, f + FORCE_PLAYERS, 0, &[]) & 0xFFFF }
}

// Whose game it is.

/// The game begins, every player in it: they're known by the net's numbers,
/// the one who made the game the first. One who leaves is the host no more.
pub fn started(cpu: &mut dyn Cpu) {
    let all: Vec<u32> = (1..=PLAYERS).map(|n| hook::call_fast(cpu, NET_PLAYER, n, 0, &[]) & 0xFF).filter(|p| *p < 12).collect();
    log::debug!("players by the net's numbers: {all:?}");
    kept(|k| k.joined = all);
}

const N_SLOT_STATE: u32 = 0x6F3C_12D0;
const PLAYING: u32 = 1;

fn host(c: &mut Call) -> u64 {
    let all = kept(|k| k.joined.clone());
    let p = all.into_iter().find(|p| {
        let h = c.cpu.call(N_PLAYER, &[*p]);
        c.cpu.call(N_SLOT_STATE, &[h]) == PLAYING
    });
    give(c.cpu, p)
}

// What a player does.

fn on_done(c: &mut Call, original: u32, at: u32) -> u64 {
    let (command, edx) = (c.ecx, c.edx);
    let p = rd(command + C_PLAYER) & 0xFF;
    if p < PLAYERS && (at != SELECTS || rd(command + S_HOW) & 0xFF != 2) {
        kept(|k| k.done[p as usize] += 1);
    }
    hook::call_fast(c.cpu, original, command, edx, &[]) as u64
}

fn apm(c: &mut Call) -> u64 {
    let minutes = super::smooth::game_time().unwrap_or(0.0) / 60.0;
    let done = number(c, 0).map_or(0, |p| kept(|k| k.done[p as usize]));
    if minutes > 0.0 { (done as f64 / minutes) as f32 } else { 0.0 }.to_bits() as u64
}

// How far a player's units look for a way.

fn limit_at(p: u32, queue: u32) -> u32 {
    QUEUES + p * QUEUES_SIZE + queue * QUEUE_SIZE + MOST_LOOKS
}

fn limit(c: &mut Call) -> u64 {
    let q = c.arg(1);
    number(c, 0).filter(|_| q < 4).map_or(0, |p| rd(limit_at(p, q))) as u64
}

fn limit_of(c: &mut Call, queues: std::ops::Range<u32>, to: u32) -> u64 {
    if let Some(p) = number(c, 0) {
        queues.for_each(|q| wr(limit_at(p, q), to));
        kept(|k| k.looks = true);
    }
    0
}

fn set_limit(c: &mut Call) -> u64 {
    let to = c.arg(1);
    limit_of(c, 0..4, to)
}

/// -1: of all four.
fn set_limit_ex(c: &mut Call) -> u64 {
    let (q, to) = (c.arg(1), c.arg(2));
    match q {
        0..4 => limit_of(c, q..q + 1, to),
        u32::MAX => limit_of(c, 0..4, to),
        _ => 0,
    }
}

/// The game's own numbers again.
fn first_limits() {
    for p in 0..PLAYERS {
        (0..4).for_each(|q| wr(limit_at(p, q), LOOKS[q as usize]));
    }
}

// Whose chat and pings aren't shown.

fn on_ignored(c: &mut Call, original: u32) -> u64 {
    let (ui, p) = (c.ecx, c.arg(0));
    let me = rd(rd(GAME) + LOCAL) & 0xFFFF;
    if p < PLAYERS && p != me && kept(|k| k.muted >> p & 1 != 0 || k.muted_for[p as usize] >> (me & 31) & 1 != 0) {
        return 1;
    }
    hook::call_fast(c.cpu, original, ui, c.edx, &[p]) as u64
}

fn put(bits: &mut u32, n: u32, on: bool) {
    *bits = *bits & !(1 << n) | (on as u32) << n;
}

fn is_muted(c: &mut Call) -> u64 {
    number(c, 0).is_some_and(|p| kept(|k| k.muted >> p & 1 != 0)) as u64
}

fn set_muted(c: &mut Call) -> u64 {
    let on = c.arg(1) != 0;
    if let Some(p) = number(c, 0) {
        kept(|k| put(&mut k.muted, p, on));
    }
    0
}

fn is_muted_for(c: &mut Call) -> u64 {
    let (Some(p), Some(to)) = (number(c, 0), number(c, 1)) else { return 0 };
    kept(|k| k.muted_for[p as usize] >> to & 1) as u64
}

fn set_muted_for(c: &mut Call) -> u64 {
    let on = c.arg(2) != 0;
    if let (Some(p), Some(to)) = (number(c, 0), number(c, 1)) {
        kept(|k| put(&mut k.muted_for[p as usize], to, on));
    }
    0
}

// The hooks, the save.

pub fn install(cpu: &mut dyn Cpu) {
    if let Err(e) = hooks(cpu) {
        log::error!("players: {e}");
    }
}

fn hooks(cpu: &mut dyn Cpu) -> std::io::Result<()> {
    let s = buffs::before(cpu, TRADE, 0, |c, _| on_trade(c))?;
    ON_TRADE.store(s.original, Ordering::Relaxed);
    hook::set_switch(&s, true);
    for at in DONE {
        let s = buffs::before(cpu, at, 0, move |c, original| on_done(c, original, at))?;
        hook::set_switch(&s, true);
    }
    let s = buffs::before(cpu, IGNORED, 4, on_ignored)?;
    hook::set_switch(&s, true);
    Ok(())
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    let looks = kept(|k| {
        (k.trades, k.next, k.muted, k.muted_for, k.done) = (BTreeMap::new(), 1, 0, [0; 16], [0; 16]);
        k.joined.clear();
        std::mem::take(&mut k.looks)
    });
    if looks {
        first_limits();
    }
}

pub fn save(w: &mut Vec<u8>) {
    kept(|k| {
        saved::u32(w, k.next);
        saved::u32(w, k.trades.len() as u32);
        let of = |p: Option<u32>| p.unwrap_or(u32::MAX);
        for (n, t) in &k.trades {
            [*n, of(t.from), of(t.to), t.of[0], t.of[1], t.state].into_iter().for_each(|v| saved::u32(w, v));
        }
        saved::u32(w, k.muted);
        k.muted_for.into_iter().chain(k.done).for_each(|v| saved::u32(w, v));
        saved::u32(w, k.joined.len() as u32);
        k.joined.iter().for_each(|v| saved::u32(w, *v));
        saved::u32(w, k.looks as u32);
        if k.looks {
            (0..PLAYERS * 4).for_each(|i| saved::u32(w, rd(limit_at(i / 4, i % 4))));
        }
    });
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let next = r.u32()?;
    let mut trades = BTreeMap::new();
    for _ in 0..r.u32()? {
        let n = r.u32()?;
        let mut who = || Ok::<_, String>(Some(r.u32()?).filter(|p| *p < PLAYERS));
        let (from, to) = (who()?, who()?);
        trades.insert(n, Trade { from, to, of: [r.u32()?, r.u32()?], state: r.u32()? });
    }
    let muted = r.u32()?;
    let mut each = || (0..PLAYERS).map(|_| r.u32()).collect::<Result<Vec<_>, _>>().map(|v| std::array::from_fn(|i| v[i]));
    let (muted_for, done) = (each()?, each()?);
    let joined = (0..r.u32()?).map(|_| r.u32()).collect::<Result<_, _>>()?;
    let looks = r.u32()? != 0;
    for i in 0..if looks { PLAYERS * 4 } else { 0 } {
        wr(limit_at(i / 4, i % 4), r.u32()?);
    }
    kept(|k| (k.trades, k.next, k.muted, k.muted_for, k.done, k.joined, k.looks) = (trades, next, muted, muted_for, done, joined, looks));
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "GetPlayerMask", signature: "(Hplayer;)I", handler: mask },
    Native { name: "ForceGetPlayerMask", signature: "(Hforce;)I", handler: |c| force(c) as u64 },
    Native { name: "ForceCountPlayers", signature: "(Hforce;)I", handler: |c| force(c).count_ones() as u64 },
    Native { name: "GetHostPlayer", signature: "()Hplayer;", handler: host },
    Native { name: "GetPlayerAPM", signature: "(Hplayer;)R", handler: apm },
    Native { name: "GetPlayerPathingLimit", signature: "(Hplayer;I)I", handler: limit },
    Native { name: "SetPlayerPathingLimit", signature: "(Hplayer;I)V", handler: set_limit },
    Native { name: "SetPlayerPathingLimitEx", signature: "(Hplayer;II)V", handler: set_limit_ex },
    Native { name: "IsPlayerMuted", signature: "(Hplayer;)B", handler: is_muted },
    Native { name: "SetPlayerMuted", signature: "(Hplayer;B)V", handler: set_muted },
    Native { name: "IsPlayerMutedForPlayer", signature: "(Hplayer;Hplayer;)B", handler: is_muted_for },
    Native { name: "SetPlayerMutedForPlayer", signature: "(Hplayer;Hplayer;B)V", handler: set_muted_for },
    Native { name: "TradePlayerResources", signature: "(Hplayer;Hplayer;II)V", handler: give_resources },
    Native { name: "GetTradeSource", signature: "()Hplayer;", handler: source },
    Native { name: "SetTradeSource", signature: "(Hplayer;)V", handler: set_source },
    Native { name: "GetTradeTarget", signature: "()Hplayer;", handler: target },
    Native { name: "SetTradeTarget", signature: "(Hplayer;)V", handler: set_target },
    Native { name: "GetTradeGold", signature: "()I", handler: much::<0> },
    Native { name: "SetTradeGold", signature: "(I)V", handler: set_much::<0> },
    Native { name: "GetTradeLumber", signature: "()I", handler: much::<1> },
    Native { name: "SetTradeLumber", signature: "(I)V", handler: set_much::<1> },
    Native { name: "IsTradeState", signature: "(Htradestate;)B", handler: is_state },
    Native { name: "SetTradeState", signature: "(Htradestate;B)V", handler: set_state },
];
