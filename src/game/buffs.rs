//! UjAPI's natives of a unit's buffs (docs/reforged-api.md): one put on a
//! unit by its id, found, how long it has left, its fields.
//!
//! The game makes a buff in the ability that puts it on: one of the buff's
//! class is made, told its type and its level, begun by a method of its
//! class with the ability's numbers (how long, how much slower ...), and
//! given to the unit. The same is done here ([`STARTS`]: the class's own
//! method, the numbers it's given), the numbers those of the ability the
//! buff is named after (`Bslo` of `Aslo`), the first level's. A map's own
//! buff is of the class it was made of, with its numbers.
//!
//! A buff is an agent in the list of its unit's abilities, saved by the
//! game with its timer; what's kept here is what was set of its numbers, of
//! its type's, its own texts, and that the script paused it or keeps it from
//! being dispelled. Its events are `buff_events`'.

use super::reforged_abilities::{self as abilities, A_BUFF, AN_ABILITY, FLAGS, LEVEL, SHOW_COMMANDS, TAKE, TYPE, UNIT, UNIT_OF, agent, first, handle, id_of, is, method, of_handle, of_unit, owner, rd, real, unit_of, with_word, wr};
use super::reforged_fields::{self as fields, Kind};
use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use jass_vm::vm::saved;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// A class by its id: its number of the classes' table (fastcall: where the
/// id is), its entry (thiscall: the table; the number, where the id is),
/// how its entry makes one; what's made filled in (fastcall: where, the id;
/// the maker), an agent of it (fastcall: that, 1; 1).
const CLASS_NUMBER: u32 = 0x6F4C_8520;
const CLASS_ENTRY: u32 = 0x6F00_1EC0;
const CLASSES: u32 = 0x6FAB_7368;
const ENTRY_MAKER: u32 = 0x70;
const MAKING: u32 = 0x6F47_2C20;
const MADE_AGENT: u32 = 0x6F48_AB80;
const MAKING_SIZE: u32 = 0x2C;
const AGENT_OBJECT: u32 = 0x54;

/// A buff given to a unit (thiscall: the unit; the buff), whether a unit is
/// a hero (fastcall), a unit's buffs shown anew (fastcall: the buff).
const GIVE: u32 = 0x6F07_9CA0;
const IS_HERO: u32 = 0x6F1D_2660;
const SHOW_BUFFS: u32 = 0x6F0D_1B90;

/// A buff's: the flags that it has a timer, that it isn't shown; its timer
/// (what's left: a method), what's left of a paused one (its object, its
/// value).
const TIMED: u32 = 0x80;
const NOT_SHOWN: u32 = 0x100_0000;
const TIMER: u32 = 0x84;
const T_LEFT: u32 = 0x18;
const REST: u32 = 0xA8;
const REST_NOW: u32 = 0xAC;
/// Its methods: paused, going on; told its type and numbers (where they
/// are), begun by no class of its own (the unit, where the time is,
/// whether shown), its timer begun (where the time is, 0).
const M_PAUSE: u32 = 0xE8;
const M_GO_ON: u32 = 0xEC;
const M_TOLD: u32 = 0x324;
const M_BEGUN: u32 = 0x320;
const M_TIMER: u32 = 0x34C;
/// Its kinds, each a method that says whether: helps, harms, an aura's, a
/// timed life, physical, magical; dispelled by itself (0).
const KINDS: [u32; 8] = [0x1E4, 0x1E0, 0x1E8, 0, 0x32C, 0x1DC, 0x1D8, 0x330];
const A_BUFFS_KIND: usize = 3;
const AUTODISPEL: usize = 7;

/// A unit's owner by its number (a method).
pub(super) const M_OWNER: u32 = 0xEC;

/// Of a row of an ability's data.
const DUR: u32 = 8;
const HERO_DUR: u32 = 0xC;
const DATA: u32 = 0x20;

/// Slower or faster (class `BSPD`): how its walk and its attack change
/// (objects of their own), what's done of it undone, done.
const SLOWER: u32 = u32::from_be_bytes(*b"BSPD");
const WALK: u32 = 0xCC;
const ATTACK: u32 = 0xD4;
const UNDO: [u32; 2] = [0x6F0D_5AA0, 0x6F0D_5A40];
const REDO: [u32; 2] = [0x6F0D_59F0, 0x6F0D_59A0];

/// A buff taken off a unit for good (thiscall): what it does undone, itself
/// gone; the undoing alone, a method. Of an ability its next in the list; the
/// flags that it's being taken off, that it's on a unit.
const DONE_WITH: u32 = 0x6F02_1250;
const M_UNDO: u32 = 0xA4;
const NEXT: u32 = 0x24;
const TAKEN: u32 = 8;
const ON_UNIT: u32 = 0x40;

/// A unit's buffs of some kinds taken off, counted (thiscall, nine words);
/// whether one harms, helps (methods): one that does neither is none of them.
const DISPEL: u32 = 0x6F07_9FE0;
const COUNT: u32 = 0x6F07_6E60;
const M_HARMS: u32 = 0x1E0;
const M_HELPS: u32 = 0x1E4;
/// More than any buff's class has methods, in bytes.
const METHODS: u32 = 0x500;

/// A buff shown on the panel (thiscall: the bar; the buff): in the place
/// that shows one of its type, else in the first free. The bar's places
/// (the list of them), whether one's shown, the type it shows.
const SHOW: u32 = 0x6F37_2AD0;
const PLACES: u32 = 0x154;
const HOW_MANY: u32 = 8;
const PLACE_SHOWN: u32 = 0x978;
const PLACE_TYPE: u32 = 0x134;
/// What the panel shows of a type, its own copy (fastcall: the type, its
/// icon; its name, its text), and the fields of these.
const LOOK: u32 = 0x6F37_7750;
const LOOKS: [u32; 3] = [u32::from_be_bytes(*b"fart"), u32::from_be_bytes(*b"ftip"), u32::from_be_bytes(*b"fube")];

/// What a class's method of beginning is given after the unit.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Arg {
    /// Where the time is, the unit it's of (the unit itself), its owner's
    /// number, a word.
    Time,
    From,
    Owner,
    Word(u32),
    /// Where a number of the data is (A is 0), the same less than nothing;
    /// the number itself, whole.
    Data(u32),
    Less(u32),
    Whole(u32),
    /// Where a nothing is.
    Nothing,
}
use Arg::*;

/// How a class's buff is begun: the classes, the method, what it's given; an
/// aura's then told its numbers by another.
struct Start {
    of: &'static [&'static [u8; 4]],
    method: u32,
    given: &'static [Arg],
    told: Option<(u32, &'static [Arg])>,
}

const fn start(of: &'static [&'static [u8; 4]], method: u32, given: &'static [Arg]) -> Start {
    Start { of, method, given, told: None }
}

const fn aura(of: &'static [&'static [u8; 4]], method: u32, given: &'static [Arg]) -> Start {
    Start { of, method: 0x354, given: &[From], told: Some((method, given)) }
}

/// The classes known. Of another nothing is made: one half begun would undo
/// at its end what it never did.
const STARTS: &[Start] = &[
    start(&[b"Bslo"], 0x354, &[Time, From, Less(0), Less(1)]),
    start(&[b"Bspe"], 0x354, &[Time, From, Data(0), Data(1)]),
    start(&[b"BOeq"], 0x354, &[Time, From, Less(2), Less(2)]),
    start(&[b"BHtc", b"BCtc"], 0x354, &[Time, From, Less(2), Less(3)]),
    start(&[b"BNsi", b"BNdh"], 0x35C, &[Time, From, Less(2), Less(3), Whole(0), Data(1)]),
    start(&[b"Bblo", b"Bfzy"], 0x35C, &[Time, From, Data(1), Data(0), Data(2)]),
    start(&[b"Bbsk", b"Bcri"], 0x35C, &[Time, From, Data(0), Data(1), Data(2)]),
    start(&[b"BNso"], 0x35C, &[Time, From, Data(3), Data(4), Nothing]),
    start(&[b"Bfro"], 0x35C, &[Time, From, Word(0)]),
    start(&[b"Bpoi"], 0x378, &[From, Time, Data(0), Data(2), Data(1), Word(1)]),
    start(&[b"Bspo"], 0x378, &[From, Time, Data(0), Data(1), Data(2), Word(1)]),
    start(&[b"BEer"], 0x354, &[From, Time, Data(0)]),
    start(&[b"BSTN"], 0x35C, &[From, Time, Word(0), Word(0), Word(0), Word(1)]),
    start(&[b"Bfrz"], 0x364, &[From, Time]),
    start(&[b"Bfre"], 0x364, &[Time, From]),
    start(&[b"BPSE"], 0x358, &[Time, From]),
    start(&[b"Binf"], 0x354, &[Time, Data(0), Data(1), Data(3), Nothing]),
    start(&[b"Broa"], 0x354, &[Time, Data(0), Data(1), Data(2), Data(3)]),
    start(&[b"BNht"], 0x354, &[Time, Less(0), Less(1), Data(2), Data(3)]),
    start(&[b"Bena", b"Beng", b"Bweb"], 0x35C, &[Word(0), Owner, Time, Data(0), Data(1), Data(2)]),
    start(&[b"Binv"], 0x354, &[Time, Data(0)]),
    start(&[b"BUsl", b"Bhea"], 0x354, &[Time, From]),
    start(&[b"Bams"], 0x354, &[Time, Data(0)]),
    start(&[b"BIcb"], 0x354, &[Time, Data(1)]),
    start(&[b"BIpv"], 0x354, &[Time, Data(1), Data(0)]),
    aura(&[b"BHab", b"BHad", b"BOac", b"BEar", b"Bakb", b"BUav", b"Babr", b"Barm", b"Boar"], 0x360, &[Data(0)]),
    aura(&[b"BOae", b"Basl"], 0x36C, &[Data(0), Data(1)]),
    aura(&[b"BUau"], 0x370, &[Data(0), Data(1)]),
    start(&[b"BTLF", b"Bvul", b"BOvd", b"BHwe", b"BEfn"], 0x31C, &[Time]),
    start(&[b"BHds", b"BIsv", b"BNss", b"Bdcb", b"Bdcl", b"Bdcm", b"Bdtb", b"Bdtl", b"Bdtm", b"Bpoc"], M_BEGUN, &[Time, Word(1)]),
];

fn start_of(class: u32) -> Option<&'static Start> {
    STARTS.iter().find(|s| s.of.iter().any(|c| u32::from_be_bytes(**c) == class))
}

/// What was set of one buff: its numbers by their places in a row.
#[derive(Default, Clone)]
struct Own {
    set: BTreeMap<u32, u32>,
    paused: bool,
    /// Not to be dispelled.
    kept: bool,
    /// The ability the script said it's of.
    ability: Option<(u32, u32)>,
    /// Its own texts by their fields.
    texts: BTreeMap<u32, Vec<u8>>,
}

impl Own {
    fn is_empty(&self) -> bool {
        self.set.is_empty() && !self.paused && !self.kept && self.ability.is_none() && self.texts.is_empty()
    }
}

#[derive(Default)]
struct State {
    own: BTreeMap<(u32, u32), Own>,
    /// Of the types.
    types: BTreeMap<(u32, u32), u32>,
    /// The map opened, what its own buffs were made of once asked.
    map: Option<PathBuf>,
    bases: Option<HashMap<u32, u32>>,
    /// Some type's look was set; each buff in a place of its own on the
    /// panel; whose each place is.
    looks: bool,
    apart: bool,
    places: [(u32, u32); HOW_MANY as usize],
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// On while there's a need: a dispel, a count of what it'd take, the
/// panel's; a buff taken off to be put on another unit.
#[derive(Default)]
struct Hooks {
    dispels: Vec<hook::Switch>,
    show: Option<hook::Switch>,
    done_with: Option<hook::Switch>,
}
static HOOKS: Mutex<Option<Hooks>> = Mutex::new(None);
static MOVED: AtomicU32 = AtomicU32::new(0);

fn switch() {
    let (kept, own) = state(|s| (s.own.values().any(|o| o.kept), s.apart || s.looks || s.own.values().any(|o| !o.texts.is_empty())));
    if let Some(h) = &*HOOKS.lock().unwrap() {
        h.dispels.iter().for_each(|s| hook::set_switch(s, kept));
        h.show.iter().for_each(|s| hook::set_switch(s, own));
    }
}

fn state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(STATE.lock().unwrap().get_or_insert_default())
}

// The types.

fn bases(map: &Path) -> HashMap<u32, u32> {
    let Some(o) = storm_rs::MpqArchive::open(map).ok().and_then(|m| m.read_file("war3map.w3h").ok()) else { return HashMap::new() };
    match w3abdhqtu_rs::parse(&o, w3abdhqtu_rs::Kind::Buff) {
        Ok(o) => o.customs.iter().map(|c| (u32::from_be_bytes(c.id.0), u32::from_be_bytes(c.base.0))).collect(),
        Err(e) => {
            log::error!("buffs: {}'s war3map.w3h: {e}", map.display());
            HashMap::new()
        }
    }
}

/// What a map's own buff was made of; the game's its own.
fn base(id: u32) -> u32 {
    state(|s| {
        let map = &s.map;
        *s.bases.get_or_insert_with(|| map.as_deref().map_or_else(HashMap::new, bases)).get(&id).unwrap_or(&id)
    })
}

/// The ability whose numbers a buff has: the one it's named after.
fn ability_of(base: u32) -> u32 {
    match &base.to_be_bytes() {
        b"Bena" | b"Beng" => u32::from_be_bytes(*b"Aens"),
        b"BOac" => u32::from_be_bytes(*b"ACac"),
        b => u32::from_be_bytes([b'A', b[1], b[2], b[3]]),
    }
}

/// A number of a type, by its place in a row, as its bits.
fn of_type(cpu: &mut dyn Cpu, id: u32, at: u32) -> u32 {
    if let Some(v) = state(|s| s.types.get(&(id, at)).copied()) {
        return v;
    }
    let a = ability_of(base(id));
    fields::first_row(cpu, a).map_or(0, |r| rd(r + at))
}

/// A number of a buff.
fn of_buff(cpu: &mut dyn Cpu, b: u32, at: u32) -> u32 {
    state(|s| s.own.get(&id_of(b)).and_then(|o| o.set.get(&at).copied())).unwrap_or_else(|| of_type(cpu, rd(b + TYPE), at))
}

/// Which of the two times is a unit's.
fn time_at(cpu: &mut dyn Cpu, unit: u32) -> u32 {
    if hook::call_fast(cpu, IS_HERO, unit, 0, &[]) != 0 { HERO_DUR } else { DUR }
}

// One made.

/// One of a class made by its id, belonging to no one.
pub(super) fn made(cpu: &mut dyn Cpu, class: u32) -> Option<u32> {
    let entry = with_word(class, |at| {
        let n = hook::call_fast(cpu, CLASS_NUMBER, at, 0, &[]);
        hook::call_fast(cpu, CLASS_ENTRY, rd(CLASSES) + 0xC, 0, &[n, at])
    });
    let maker = if entry == 0 { 0 } else { rd(entry + ENTRY_MAKER) };
    if maker == 0 {
        return None;
    }
    let room = heap::alloc(MAKING_SIZE);
    hook::call_fast(cpu, MAKING, room, class, &[maker]);
    let a = hook::call_fast(cpu, MADE_AGENT, room, 1, &[1]);
    heap::free(room);
    Some(a).filter(|a| *a != 0).map(|a| rd(a + AGENT_OBJECT)).filter(|o| *o != 0)
}

/// Told its type, of no ability: the type, the targets, its level, the
/// ability, whether it has levels, whether a hero's; the two times.
pub(super) fn told(cpu: &mut dyn Cpu, b: u32, id: u32, times: [u32; 2]) {
    let at = heap::alloc(32);
    for (i, v) in [id, 0, 0, 0, 0, 0, times[0], times[1]].into_iter().enumerate() {
        wr(at + 4 * i as u32, v);
    }
    method(cpu, b, M_TOLD, &[at]);
    heap::free(at);
}

fn begin(cpu: &mut dyn Cpu, b: u32, unit: u32, m: u32, given: &[Arg], first: &[u32]) {
    let room = heap::alloc(4 * given.len() as u32 + 4);
    let mut args = first.to_vec();
    for (i, g) in given.iter().enumerate() {
        let at = room + 4 * i as u32;
        let number = |cpu: &mut dyn Cpu, n: u32| f32::from_bits(of_buff(cpu, b, DATA + 4 * n));
        let put = |v: f32| {
            wr(at, v.to_bits());
            at
        };
        args.push(match *g {
            Time => {
                let t = time_at(cpu, unit);
                put(f32::from_bits(of_buff(cpu, b, t)))
            }
            From => unit,
            Owner => method(cpu, unit, M_OWNER, &[]),
            Word(v) => v,
            Data(n) => put(number(cpu, n)),
            Less(n) => put(-number(cpu, n)),
            Whole(n) => number(cpu, n) as i32 as u32,
            Nothing => put(0.0),
        });
    }
    method(cpu, b, m, &args);
    heap::free(room);
}

/// One and the same put on another unit, with the time it had left: what it
/// did of the first undone. Of a class that isn't known nothing's done.
fn move_to(cpu: &mut dyn Cpu, b: u32, unit: u32) {
    let was = unit_of(cpu, b);
    if was == unit || start_of(base(rd(b + TYPE))).is_none() {
        return;
    }
    let (id, rest, timed, stood) = (id_of(b), left(cpu, b), rd(b + FLAGS) & TIMED != 0, is_paused(b));
    let hidden = rd(b + FLAGS) & NOT_SHOWN;
    if was != 0 {
        if stood {
            method(cpu, b, M_GO_ON, &[]);
            own(b, |o| o.paused = false);
        }
        moved(b, || hook::call_fast(cpu, TAKE, was, 0, &[b]));
        hook::call_fast(cpu, SHOW_COMMANDS, was, 0, &[]);
        // (Its event's trigger may have ended it.)
        if agent(cpu, id) != Some(b) {
            return;
        }
        wr(b + FLAGS, rd(b + FLAGS) & !(TAKEN | ON_UNIT));
        wr(b + NEXT, u32::MAX);
        wr(b + NEXT + 4, u32::MAX);
    }
    if put_on(cpu, unit, b, Some(rest).filter(|r| timed && *r > 0.0 && was != 0)).is_none() {
        return;
    }
    wr(b + FLAGS, rd(b + FLAGS) | hidden);
    if stood {
        method(cpu, b, M_PAUSE, &[]);
        own(b, |o| o.paused = true);
    }
    hook::call_fast(cpu, SHOW_BUFFS, b, 0, &[]);
}

/// What `f` takes off a unit isn't ended: what it does is undone, it's there
/// still.
pub(super) fn moved<R>(a: u32, f: impl FnOnce() -> R) -> R {
    let on = |on| {
        MOVED.store(if on { a } else { 0 }, Ordering::Relaxed);
        HOOKS.lock().unwrap().iter().flat_map(|h| &h.done_with).for_each(|s| hook::set_switch(s, on));
    };
    on(true);
    let r = f();
    on(false);
    r
}

/// One of a type, on no one yet.
fn fresh(cpu: &mut dyn Cpu, id: u32) -> Option<u32> {
    let class = base(id);
    start_of(class)?;
    let b = made(cpu, class)?;
    let times = [of_type(cpu, id, DUR), of_type(cpu, id, HERO_DUR)];
    told(cpu, b, id, times);
    Some(b)
}

/// Begun on a unit and given to it, its time what's `left` or the type's.
fn put_on(cpu: &mut dyn Cpu, unit: u32, b: u32, left: Option<f32>) -> Option<u32> {
    let id = rd(b + TYPE);
    let s = start_of(base(id))?;
    begin(cpu, b, unit, s.method, s.given, &[unit]);
    if let Some((m, given)) = s.told {
        begin(cpu, b, unit, m, given, &[]);
    }
    if let Some(left) = left {
        set_left(cpu, b, left);
    }
    hook::call_fast(cpu, GIVE, unit, 0, &[b]);
    // (One the unit can't have is gone already.)
    agent(cpu, id_of(b)).filter(|o| *o == b)
}

fn add(cpu: &mut dyn Cpu, unit: u32, id: u32) -> Option<u32> {
    let b = fresh(cpu, id)?;
    put_on(cpu, unit, b, None)
}

fn end(cpu: &mut dyn Cpu, b: u32) {
    let (id, u) = (id_of(b), unit_of(cpu, b));
    if u != 0 {
        hook::call_fast(cpu, TAKE, u, 0, &[b]);
        hook::call_fast(cpu, SHOW_COMMANDS, u, 0, &[]);
    }
    state(|s| s.own.remove(&id));
    switch();
}

// The natives: a unit's.

/// The buff of a native's first argument.
fn buff(c: &mut Call) -> Option<u32> {
    let b = of_handle(c)?;
    is(c.cpu, b, A_BUFF).then_some(b)
}

/// A unit's buffs of the id that's the second argument, the last put on first.
fn of_id(c: &mut Call) -> Vec<u32> {
    let id = c.arg(1);
    of_unit(c, true).into_iter().filter(|b| rd(b + TYPE) == id).collect()
}

fn give_nth(c: &mut Call, all: Vec<u32>, n: u32) -> u64 {
    all.get(n as usize).map_or(0, |b| handle(c.cpu, *b))
}

fn unit_buff(c: &mut Call) -> u64 {
    let all = of_id(c);
    give_nth(c, all, 0)
}

fn unit_buff_of(c: &mut Call) -> u64 {
    let (all, n) = (of_id(c), c.arg(2));
    give_nth(c, all, n)
}

fn unit_buff_at(c: &mut Call) -> u64 {
    let (all, n) = (of_unit(c, true), c.arg(1));
    give_nth(c, all, n)
}

fn count(c: &mut Call) -> u64 {
    of_unit(c, true).len() as u64
}

fn count_of_id(c: &mut Call) -> u64 {
    of_id(c).len() as u64
}

fn unit_buff_level(c: &mut Call) -> u64 {
    of_id(c).first().map_or(0, |b| rd(b + LEVEL) + 1) as u64
}

/// EX: whether there may be no other such is the third argument.
fn unit_add<const EX: bool>(c: &mut Call) -> u64 {
    let Some(u) = first(c, UNIT_OF) else { return 0 };
    let (id, once) = (c.arg(1), !EX || c.arg(2) != 0);
    if id == 0 || once && !of_id(c).is_empty() {
        return 0;
    }
    add(c.cpu, u, id).map_or(0, |b| handle(c.cpu, b))
}

fn create(c: &mut Call) -> u64 {
    let id = c.arg(0);
    let b = if id == 0 { None } else { fresh(c.cpu, id) };
    b.map_or(0, |b| handle(c.cpu, b))
}

/// One made put on a unit; one that's on another already: another such.
fn unit_put<const EX: bool>(c: &mut Call) -> u64 {
    let (h, once) = (c.arg(1), !EX || c.arg(2) != 0);
    let b = super::handlelists::object(c.cpu, h).filter(|b| is(c.cpu, *b, A_BUFF));
    let (Some(u), Some(b)) = (first(c, UNIT_OF), b) else { return 0 };
    let id = rd(b + TYPE);
    if once && of_unit(c, true).into_iter().any(|o| rd(o + TYPE) == id) {
        return 0;
    }
    let on = if unit_of(c.cpu, b) == 0 { put_on(c.cpu, u, b, None) } else { add(c.cpu, u, id) };
    on.is_some() as u64
}

// One's.

fn remove(c: &mut Call) -> u64 {
    if let Some(b) = buff(c) {
        end(c.cpu, b);
    }
    0
}

fn type_id(c: &mut Call) -> u64 {
    buff(c).map_or(0, |b| rd(b + TYPE)) as u64
}

fn base_type_id(c: &mut Call) -> u64 {
    buff(c).map_or(0, |b| base(rd(b + TYPE))) as u64
}

fn buff_owner(c: &mut Call) -> u64 {
    if buff(c).is_some() { owner(c) } else { 0 }
}

/// Another such, on no one: its level, what was set of it.
fn copy(c: &mut Call) -> u64 {
    let Some(b) = buff(c) else { return 0 };
    let Some(n) = fresh(c.cpu, rd(b + TYPE)) else { return 0 };
    wr(n + LEVEL, rd(b + LEVEL));
    wr(n + FLAGS, rd(n + FLAGS) | rd(b + FLAGS) & NOT_SHOWN);
    let of = state(|s| s.own.get(&id_of(b)).cloned()).unwrap_or_default();
    own(n, |o| *o = Own { paused: false, ..of });
    handle(c.cpu, n)
}

/// The level and the numbers of the second argument's given to the first's:
/// the numbers of one of the same class alone, another's mean other things.
fn copy_stats(c: &mut Call) -> u64 {
    let from = c.arg(1);
    let from = super::handlelists::object(c.cpu, from).filter(|b| is(c.cpu, *b, A_BUFF));
    let (Some(to), Some(from)) = (buff(c), from) else { return 0 };
    wr(to + LEVEL, rd(from + LEVEL));
    if base(rd(to + TYPE)) == base(rd(from + TYPE)) {
        let set = state(|s| s.own.get(&id_of(from)).map(|o| o.set.clone())).unwrap_or_default();
        own(to, |o| o.set = set);
        again(c.cpu, to, 0);
    }
    0
}

/// Its owner is the unit it's on: it's put on another.
fn set_owner(c: &mut Call) -> u64 {
    let unit = c.arg(1);
    let unit = super::handlelists::object(c.cpu, unit).filter(|u| super::handlelists::is_a(c.cpu, *u, super::handlelists::UNIT));
    if let (Some(b), Some(u)) = (buff(c), unit) {
        move_to(c.cpu, b, u);
    }
    0
}

/// The ability it's of is what the script says: the game doesn't keep one.
fn owning_ability(c: &mut Call) -> u64 {
    let id = buff(c).and_then(|b| state(|s| s.own.get(&id_of(b)).and_then(|o| o.ability)));
    id.and_then(|id| agent(c.cpu, id)).map_or(0, |a| handle(c.cpu, a))
}

fn set_owning_ability(c: &mut Call) -> u64 {
    let a = c.arg(1);
    let a = super::handlelists::object(c.cpu, a).filter(|a| is(c.cpu, *a, AN_ABILITY)).map(id_of);
    if let Some(b) = buff(c) {
        own(b, |o| o.ability = a);
    }
    0
}

fn dispellable(c: &mut Call) -> u64 {
    !buff(c).is_some_and(|b| state(|s| s.own.get(&id_of(b)).is_some_and(|o| o.kept))) as u64
}

fn set_dispellable(c: &mut Call) -> u64 {
    if let Some(b) = buff(c) {
        let kept = c.arg(1) == 0;
        own(b, |o| o.kept = kept);
    }
    0
}

fn is_kind(c: &mut Call) -> u64 {
    let (Some(b), kind) = (buff(c), c.arg(1) as usize) else { return 0 };
    if kind == A_BUFFS_KIND {
        return 1;
    }
    let args: &[u32] = if kind == AUTODISPEL { &[0] } else { &[] };
    KINDS.get(kind).is_some_and(|m| method(c.cpu, b, *m, args) != 0) as u64
}

fn level(c: &mut Call) -> u64 {
    buff(c).map_or(0, |b| rd(b + LEVEL) + 1) as u64
}

/// The number alone: a buff's effects are of the ability's level it was put
/// on with.
fn set_level(c: &mut Call) -> u64 {
    if let Some(b) = buff(c) {
        wr(b + LEVEL, (c.arg(1) as i32).max(1) as u32 - 1);
    }
    0
}

fn drawn(c: &mut Call) -> u64 {
    buff(c).is_some_and(|b| rd(b + FLAGS) & NOT_SHOWN == 0) as u64
}

fn set_drawn(c: &mut Call) -> u64 {
    if let Some(b) = buff(c) {
        let f = rd(b + FLAGS);
        wr(b + FLAGS, if c.arg(1) != 0 { f & !NOT_SHOWN } else { f | NOT_SHOWN });
        hook::call_fast(c.cpu, SHOW_BUFFS, b, 0, &[]);
    }
    0
}

// Its time.

fn is_paused(b: u32) -> bool {
    state(|s| s.own.get(&id_of(b)).is_some_and(|o| o.paused))
}

pub(super) fn left(cpu: &mut dyn Cpu, b: u32) -> f32 {
    if is_paused(b) {
        return real(b + REST_NOW);
    }
    if rd(b + FLAGS) & TIMED == 0 {
        return 0.0;
    }
    with_word(0, |at| {
        method(cpu, b + TIMER, T_LEFT, &[at]);
        real(at)
    })
    .max(0.0)
}

/// `to` seconds left; none: it ends.
pub(super) fn set_left(cpu: &mut dyn Cpu, b: u32, to: f32) {
    if to.is_nan() || to <= 0.0 {
        return end(cpu, b);
    }
    wr(b + FLAGS, rd(b + FLAGS) | TIMED);
    with_word(to.to_bits(), |at| {
        if is_paused(b) {
            method(cpu, b + REST, 0, &[at, 1]);
        } else {
            method(cpu, b, M_TIMER, &[at, 0]);
        }
    });
}

fn remaining(c: &mut Call) -> u64 {
    buff(c).map_or(0, |b| left(c.cpu, b).to_bits()) as u64
}

fn set_remaining(c: &mut Call) -> u64 {
    if let Some(b) = buff(c) {
        let to = real(c.arg(1));
        set_left(c.cpu, b, to);
    }
    0
}

/// The whole of its time again; one without an end stays so.
fn refresh(c: &mut Call) -> u64 {
    if let Some(b) = buff(c) {
        let u = unit_of(c.cpu, b);
        let at = time_at(c.cpu, u);
        let to = f32::from_bits(of_buff(c.cpu, b, at));
        if to > 0.0 {
            set_left(c.cpu, b, to);
        }
    }
    0
}

fn paused(c: &mut Call) -> u64 {
    buff(c).is_some_and(is_paused) as u64
}

fn pause(c: &mut Call) -> u64 {
    let Some(b) = buff(c) else { return 0 };
    let on = c.arg(1) != 0;
    if on != is_paused(b) {
        method(c.cpu, b, if on { M_PAUSE } else { M_GO_ON }, &[]);
        own(b, |o| o.paused = on);
    }
    0
}

fn own(b: u32, f: impl FnOnce(&mut Own)) {
    state(|s| {
        let o = s.own.entry(id_of(b)).or_default();
        f(o);
        if o.is_empty() {
            s.own.remove(&id_of(b));
        }
    });
    switch();
}

// The fields: of a type by its id (T), of a buff.

fn whose<const T: bool>(c: &mut Call) -> Option<u32> {
    if T { Some(c.arg(0)).filter(|id| *id != 0) } else { buff(c) }
}

/// The number a getter asks for, and the kind of its field.
fn number<const T: bool>(c: &mut Call) -> Option<(f32, Kind)> {
    let (w, code) = (whose::<T>(c)?, c.arg(1));
    let (at, kind) = fields::data_field(c.cpu, code)?;
    Some((f32::from_bits(if T { of_type(c.cpu, w, at) } else { of_buff(c.cpu, w, at) }), kind))
}

fn get_real<const T: bool>(c: &mut Call) -> u64 {
    number::<T>(c).filter(|n| n.1 == Kind::Decimal).map_or(0, |n| n.0.to_bits()) as u64
}

fn get_whole<const T: bool>(c: &mut Call) -> u64 {
    number::<T>(c).filter(|n| n.1 != Kind::Decimal).map_or(0, |n| n.0 as i32 as u32) as u64
}

fn get_truth<const T: bool>(c: &mut Call) -> u64 {
    number::<T>(c).is_some_and(|n| n.1 == Kind::Flag && n.0 != 0.0) as u64
}

fn put<const T: bool>(c: &mut Call, decimal: bool, v: f32) -> u64 {
    let Some(w) = whose::<T>(c) else { return 0 };
    let code = c.arg(1);
    let Some((at, _)) = fields::data_field(c.cpu, code).filter(|f| (f.1 == Kind::Decimal) == decimal) else { return 0 };
    if v.is_nan() {
        return 0;
    }
    if T {
        // (A type there is none of.)
        if start_of(base(w)).is_none() && fields::first_row(c.cpu, ability_of(base(w))).is_none() {
            return 0;
        }
        state(|s| s.types.insert((w, at), v.to_bits()));
    } else {
        own(w, |o| {
            o.set.insert(at, v.to_bits());
        });
        again(c.cpu, w, at);
    }
    1
}

fn set_real<const T: bool>(c: &mut Call) -> u64 {
    let v = real(c.arg(2));
    put::<T>(c, true, v)
}

fn set_whole<const T: bool>(c: &mut Call) -> u64 {
    let v = c.arg(2) as i32 as f32;
    put::<T>(c, false, v)
}

fn set_truth<const T: bool>(c: &mut Call) -> u64 {
    let v = (c.arg(2) != 0) as u32 as f32;
    put::<T>(c, false, v)
}

/// A number of a buff changed (or all of them, at 0) does at once what it
/// does of a slower or a faster one's.
fn again(cpu: &mut dyn Cpu, b: u32, at: u32) {
    if !is(cpu, b, SLOWER) {
        return;
    }
    let class = base(rd(b + TYPE));
    let Some(s) = start_of(class) else { return };
    // The walk's and the attack's, after the time and whose it is. (Two
    // classes take how much slower, and turn it themselves.)
    let sign = if matches!(&class.to_be_bytes(), b"Bcri" | b"BNso") { -1.0 } else { 1.0 };
    let changes: Vec<(u32, u32, f32)> = [WALK, ATTACK]
        .into_iter()
        .zip(s.given.iter().skip(2))
        .filter_map(|(to, g)| match *g {
            Data(n) => Some((to, DATA + 4 * n, sign)),
            Less(n) => Some((to, DATA + 4 * n, -1.0)),
            _ => None,
        })
        .collect();
    if at != 0 && !changes.iter().any(|c| c.1 == at) {
        return;
    }
    for f in UNDO {
        hook::call_fast(cpu, f, b, 0, &[]);
    }
    for (to, from, sign) in changes {
        let v = f32::from_bits(of_buff(cpu, b, from)) * sign;
        with_word(v.to_bits(), |p| method(cpu, b + to, 0, &[p, 1]));
    }
    for f in REDO {
        hook::call_fast(cpu, f, b, 0, &[]);
    }
}

fn reset(c: &mut Call) -> u64 {
    let Some(b) = buff(c) else { return 0 };
    let had = state(|s| s.own.get(&id_of(b)).is_some_and(|o| !o.set.is_empty()));
    if had {
        own(b, |o| o.set.clear());
        again(c.cpu, b, 0);
    }
    had as u64
}

/// A field that isn't a list is a list of the one value: nothing's added to
/// it, nothing's taken from it.
fn at_first(c: &mut Call, get: fn(&mut Call) -> u64) -> u64 {
    if c.arg(2) == 0 { get(c) } else { 0 }
}

fn set_first<const T: bool>(c: &mut Call, decimal: bool, v: fn(&Call) -> f32) -> u64 {
    if c.arg(2) != 0 {
        return 0;
    }
    let v = v(c);
    put::<T>(c, decimal, v)
}

fn set_first_text<const T: bool>(c: &mut Call) -> u64 {
    if c.arg(2) == 0 { set_text::<T>(c, 3) } else { 0 }
}

fn no_list(_: &mut Call) -> u64 {
    0
}

/// The look: a buff's own where it's set, else its type's.
fn get_text<const T: bool>(c: &mut Call) -> u64 {
    let Some(w) = whose::<T>(c) else { return super::frames::give_string(c.cpu, "") };
    if T {
        return fields::give_look(c, w);
    }
    let code = c.arg(1);
    match state(|s| s.own.get(&id_of(w)).and_then(|o| o.texts.get(&code).cloned())) {
        Some(t) => super::frames::give_string(c.cpu, t),
        None => fields::give_look(c, rd(w + TYPE)),
    }
}

/// By the text that's the argument `n`.
fn set_text<const T: bool>(c: &mut Call, n: u32) -> u64 {
    let Some(w) = whose::<T>(c) else { return 0 };
    if T {
        let done = fields::set_look(c, w, n);
        if done {
            state(|s| s.looks = true);
            switch();
        }
        return done as u64;
    }
    let code = c.arg(1);
    if !fields::is_look(c.cpu, code) {
        return 0;
    }
    let t = fields::argument(c, n);
    own(w, |o| {
        o.texts.insert(code, t);
    });
    hook::call_fast(c.cpu, SHOW_BUFFS, w, 0, &[]);
    1
}

// The panel, the dispels.

fn is_apart(_: &mut Call) -> u64 {
    state(|s| s.apart) as u64
}

/// The bar made anew when a buff changes: each player's own.
fn set_apart(c: &mut Call) -> u64 {
    let apart = c.arg(0) != 0;
    state(|s| s.apart = apart);
    switch();
    0
}

/// The panel's copy of a type's look made anew, some texts in place of its.
fn tell_look(cpu: &mut dyn Cpu, id: u32, own: &BTreeMap<u32, Vec<u8>>) {
    let [icon, name, text] = LOOKS.map(|code| {
        let t = own.get(&code).cloned().or_else(|| fields::look_of(cpu, id, code)).unwrap_or_default();
        super::frames::guest_cstr(t)
    });
    hook::call_fast(cpu, LOOK, id, icon, &[name, text]);
    [icon, name, text].into_iter().for_each(|t| _ = heap::free(t));
}

/// One shown by its own texts, in a place of its own.
fn on_show(c: &mut Call, original: u32) -> u64 {
    let (bar, b) = (c.ecx, c.arg(0));
    let (apart, places, texts) = state(|s| (s.apart, s.places, s.own.get(&id_of(b)).map(|o| o.texts.clone()).unwrap_or_default()));
    let id = rd(b + TYPE);
    tell_look(c.cpu, id, &texts);
    // The places before its own aren't its type's meanwhile.
    let (mut hidden, mut own) = (Vec::new(), None);
    if apart {
        let all = rd(rd(bar + PLACES) + 8);
        for i in 0..HOW_MANY {
            let at = rd(all + 4 * i);
            if rd(at + PLACE_SHOWN) == 0 || places[i as usize] == id_of(b) {
                own = Some(i as usize);
                break;
            }
            hidden.push((at + PLACE_TYPE, rd(at + PLACE_TYPE)));
            wr(at + PLACE_TYPE, 0);
        }
        // (One's place has its type: it's found there.)
        if let Some(i) = own {
            wr(rd(all + 4 * i as u32) + PLACE_TYPE, id);
        }
    }
    let r = if apart && own.is_none() { 0 } else { hook::call_fast(c.cpu, original, bar, 0, &[b]) };
    hidden.into_iter().for_each(|(at, v)| wr(at, v));
    if !texts.is_empty() {
        tell_look(c.cpu, id, &BTreeMap::new());
    }
    if let Some(i) = own {
        state(|s| s.places[i] = id_of(b));
    }
    r as u64
}

/// A dispel, or how much it'd take: those that aren't to be dispelled
/// neither harm nor help meanwhile.
fn on_dispel(c: &mut Call, original: u32, nothing: u32) -> u64 {
    let (unit, args) = (c.ecx, (0..9).map(|i| c.arg(i)).collect::<Vec<_>>());
    let kept: Vec<_> = state(|s| s.own.iter().filter(|(_, o)| o.kept).map(|(id, _)| *id).collect());
    let mut were = Vec::new();
    for id in kept {
        let Some(b) = agent(c.cpu, id).filter(|b| rd(b + UNIT) == unit) else { continue };
        let methods = rd(b);
        let own = heap::alloc(METHODS);
        unsafe { mem::write(own, &mem::slice(methods, METHODS).to_vec()) };
        wr(own + M_HARMS, nothing);
        wr(own + M_HELPS, nothing);
        wr(b, own);
        were.push((id, methods, own));
    }
    let r = hook::call_fast(c.cpu, original, unit, 0, &args);
    for (id, methods, own) in were {
        // (One gone meanwhile keeps the copy till its memory goes.)
        if let Some(b) = agent(c.cpu, id) {
            wr(b, methods);
            heap::free(own);
        }
    }
    r as u64
}

/// One taken off a unit isn't gone as it's put on another.
fn on_done_with(c: &mut Call, original: u32) -> u64 {
    let b = c.ecx;
    if MOVED.load(Ordering::Relaxed) == b {
        return method(c.cpu, b, M_UNDO, &[]) as u64;
    }
    hook::call_fast(c.cpu, original, b, 0, &[]) as u64
}

/// A function of the game's with ours before it, off.
pub(super) fn before(cpu: &mut dyn Cpu, at: u32, pop: u16, f: impl Fn(&mut Call, u32) -> u64 + Send + Sync + 'static) -> std::io::Result<hook::Switch> {
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let s = hook::switchable(cpu, at, pop, Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed))), false)?;
    original.store(s.original, Ordering::Relaxed);
    Ok(s)
}

pub fn install(cpu: &mut dyn Cpu) {
    let hooks = (|| {
        let nothing = cpu.thunk(0, Arc::new(|_: &mut Call| 0))?;
        let mut dispels = Vec::new();
        for at in [DISPEL, COUNT] {
            dispels.push(before(cpu, at, 36, move |c, o| on_dispel(c, o, nothing))?);
        }
        std::io::Result::Ok(Hooks { dispels, show: Some(before(cpu, SHOW, 4, on_show)?), done_with: Some(before(cpu, DONE_WITH, 0, on_done_with)?) })
    })();
    match hooks {
        Ok(h) => *HOOKS.lock().unwrap() = Some(h),
        Err(e) => log::error!("buffs: {e}"),
    }
}

// In a table: the game's of an ability.

fn table_save(c: &mut Call) -> u64 {
    const SAVE_ABILITY: u32 = 0x6F3C_E8C0;
    let args = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    c.cpu.call(SAVE_ABILITY, &args) as u64
}

fn table_load(c: &mut Call) -> u64 {
    const LOAD_ABILITY: u32 = 0x6F3C_EA60;
    let args = [c.arg(0), c.arg(1), c.arg(2)];
    c.cpu.call(LOAD_ABILITY, &args) as u64
}

// The save.

/// A map's file opened: its own buffs asked of it once there's a need.
pub fn map_opened(path: &Path) {
    *STATE.lock().unwrap() = Some(State { map: Some(path.into()), ..Default::default() });
    switch();
}

/// Nothing set.
pub fn forget() {
    state(|s| {
        s.own.clear();
        s.types.clear();
        (s.apart, s.looks) = (false, false);
    });
    switch();
}

pub fn save(w: &mut Vec<u8>) {
    state(|s| {
        saved::u32(w, s.types.len() as u32);
        for ((id, at), v) in &s.types {
            [*id, *at, *v].into_iter().for_each(|v| saved::u32(w, v));
        }
        saved::u32(w, s.own.len() as u32);
        for (id, o) in &s.own {
            [id.0, id.1, o.paused as u32, o.set.len() as u32].into_iter().for_each(|v| saved::u32(w, v));
            o.set.iter().for_each(|(at, v)| [*at, *v].into_iter().for_each(|v| saved::u32(w, v)));
            let ability = o.ability.unwrap_or((u32::MAX, u32::MAX));
            [o.kept as u32, ability.0, ability.1, o.texts.len() as u32].into_iter().for_each(|v| saved::u32(w, v));
            for (code, t) in &o.texts {
                saved::u32(w, *code);
                saved::bytes(w, t);
            }
        }
        saved::u32(w, s.apart as u32 | (s.looks as u32) << 1);
    })
}

/// `whole`: with what's been kept since a save's version 22.
pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader, whole: bool) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let (id, at, v) = (r.u32()?, r.u32()?, r.u32()?);
        state(|s| s.types.insert((id, at), v));
    }
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let mut o = Own { paused: r.u32()? != 0, ..Default::default() };
        for _ in 0..r.u32()? {
            o.set.insert(r.u32()?, r.u32()?);
        }
        if whole {
            o.kept = r.u32()? != 0;
            o.ability = Some((r.u32()?, r.u32()?)).filter(|a| a.0 & a.1 != u32::MAX);
            for _ in 0..r.u32()? {
                let code = r.u32()?;
                o.texts.insert(code, r.bytes()?.to_vec());
            }
        }
        // (One ended before the save.)
        if agent(cpu, id).is_some() {
            state(|s| s.own.insert(id, o));
        }
    }
    if whole {
        let on = r.u32()?;
        state(|s| (s.apart, s.looks) = (on & 1 != 0, on & 2 != 0));
    }
    switch();
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "ConvertAbilityType", signature: "(I)Habilitytype;", handler: |c| c.arg(0) as u64 },
    Native { name: "CreateBuff", signature: "(I)Hbuff;", handler: create },
    Native { name: "UnitAddBuff", signature: "(Hunit;Hbuff;)B", handler: unit_put::<false> },
    Native { name: "UnitAddBuffEx", signature: "(Hunit;Hbuff;B)B", handler: unit_put::<true> },
    Native { name: "HandleToBuff", signature: "(Hhandle;)Hbuff;", handler: abilities::to::<A_BUFF> },
    Native { name: "SaveBuffHandle", signature: "(Hhashtable;IIHbuff;)B", handler: table_save },
    Native { name: "LoadBuffHandle", signature: "(Hhashtable;II)Hbuff;", handler: table_load },
    Native { name: "UnitAddBuffById", signature: "(Hunit;I)Hbuff;", handler: unit_add::<false> },
    Native { name: "UnitAddBuffByIdEx", signature: "(Hunit;IB)Hbuff;", handler: unit_add::<true> },
    Native { name: "GetUnitBuff", signature: "(Hunit;I)Hbuff;", handler: unit_buff },
    Native { name: "GetUnitBuffEx", signature: "(Hunit;II)Hbuff;", handler: unit_buff_of },
    Native { name: "GetUnitBuffByIndex", signature: "(Hunit;I)Hbuff;", handler: unit_buff_at },
    Native { name: "GetUnitBuffLevel", signature: "(Hunit;I)I", handler: unit_buff_level },
    Native { name: "CountUnitBuffs", signature: "(Hunit;)I", handler: count },
    Native { name: "CountUnitBuffsWithTypeId", signature: "(Hunit;I)I", handler: count_of_id },
    Native { name: "RemoveBuff", signature: "(Hbuff;)V", handler: remove },
    Native { name: "GetBuffTypeId", signature: "(Hbuff;)I", handler: type_id },
    Native { name: "GetBuffBaseTypeId", signature: "(Hbuff;)I", handler: base_type_id },
    Native { name: "GetBuffOwner", signature: "(Hbuff;)Hunit;", handler: buff_owner },
    Native { name: "IsBuffType", signature: "(Hbuff;Habilitytype;)B", handler: is_kind },
    Native { name: "GetBuffLevel", signature: "(Hbuff;)I", handler: level },
    Native { name: "SetBuffLevel", signature: "(Hbuff;I)V", handler: set_level },
    Native { name: "IsBuffDrawEnabled", signature: "(Hbuff;)B", handler: drawn },
    Native { name: "SetBuffDrawEnabled", signature: "(Hbuff;B)V", handler: set_drawn },
    Native { name: "GetBuffRemainingDuration", signature: "(Hbuff;)R", handler: remaining },
    Native { name: "SetBuffRemainingDuration", signature: "(Hbuff;R)V", handler: set_remaining },
    Native { name: "RefreshBuff", signature: "(Hbuff;)V", handler: refresh },
    Native { name: "IsBuffPaused", signature: "(Hbuff;)B", handler: paused },
    Native { name: "PauseBuff", signature: "(Hbuff;B)V", handler: pause },
    Native { name: "GetBuffRealField", signature: "(Hbuff;Habilityrealfield;)R", handler: get_real::<false> },
    Native { name: "SetBuffRealField", signature: "(Hbuff;Habilityrealfield;R)B", handler: set_real::<false> },
    Native { name: "GetBuffIntegerField", signature: "(Hbuff;Habilityintegerfield;)I", handler: get_whole::<false> },
    Native { name: "SetBuffIntegerField", signature: "(Hbuff;Habilityintegerfield;I)B", handler: set_whole::<false> },
    Native { name: "GetBuffBooleanField", signature: "(Hbuff;Habilitybooleanfield;)B", handler: get_truth::<false> },
    Native { name: "SetBuffBooleanField", signature: "(Hbuff;Habilitybooleanfield;B)B", handler: set_truth::<false> },
    Native { name: "GetBuffStringField", signature: "(Hbuff;Habilitystringfield;)S", handler: get_text::<false> },
    Native { name: "ResetBuffFieldData", signature: "(Hbuff;)B", handler: reset },
    Native { name: "GetBuffBaseRealFieldById", signature: "(IHabilityrealfield;)R", handler: get_real::<true> },
    Native { name: "SetBuffBaseRealFieldById", signature: "(IHabilityrealfield;R)B", handler: set_real::<true> },
    Native { name: "GetBuffBaseIntegerFieldById", signature: "(IHabilityintegerfield;)I", handler: get_whole::<true> },
    Native { name: "SetBuffBaseIntegerFieldById", signature: "(IHabilityintegerfield;I)B", handler: set_whole::<true> },
    Native { name: "GetBuffBaseBooleanFieldById", signature: "(IHabilitybooleanfield;)B", handler: get_truth::<true> },
    Native { name: "SetBuffBaseBooleanFieldById", signature: "(IHabilitybooleanfield;B)B", handler: set_truth::<true> },
    Native { name: "GetBuffBaseStringFieldById", signature: "(IHabilitystringfield;)S", handler: get_text::<true> },
    Native { name: "SetBuffBaseStringFieldById", signature: "(IHabilitystringfield;S)B", handler: |c| set_text::<true>(c, 2) },
    Native { name: "SetBuffStringField", signature: "(Hbuff;Habilitystringfield;S)B", handler: |c| set_text::<false>(c, 2) },
    Native { name: "CopyBuff", signature: "(Hbuff;)Hbuff;", handler: copy },
    Native { name: "CopyBuffStats", signature: "(Hbuff;Hbuff;)V", handler: copy_stats },
    Native { name: "SetBuffOwner", signature: "(Hbuff;Hunit;)V", handler: set_owner },
    Native { name: "GetBuffOwningAbility", signature: "(Hbuff;)Hability;", handler: owning_ability },
    Native { name: "SetBuffOwningAbility", signature: "(Hbuff;Hability;)V", handler: set_owning_ability },
    Native { name: "IsBuffDispellable", signature: "(Hbuff;)B", handler: dispellable },
    Native { name: "SetBuffDispellable", signature: "(Hbuff;B)V", handler: set_dispellable },
    Native { name: "IsBuffBarRenderDuplicates", signature: "()B", handler: is_apart },
    Native { name: "SetBuffBarRenderDuplicates", signature: "(B)V", handler: set_apart },
    Native { name: "GetBuffBaseIntegerArrayFieldById", signature: "(IHabilityintegerfield;I)I", handler: |c| at_first(c, get_whole::<true>) },
    Native { name: "SetBuffBaseIntegerArrayFieldById", signature: "(IHabilityintegerfield;II)B", handler: |c| set_first::<true>(c, false, |c| c.arg(3) as i32 as f32) },
    Native { name: "AddBuffBaseIntegerArrayFieldById", signature: "(IHabilityintegerfield;I)B", handler: no_list },
    Native { name: "RemoveBuffBaseIntegerArrayFieldById", signature: "(IHabilityintegerfield;I)B", handler: no_list },
    Native { name: "GetBuffBaseBooleanArrayFieldById", signature: "(IHabilitybooleanfield;I)B", handler: |c| at_first(c, get_truth::<true>) },
    Native { name: "SetBuffBaseBooleanArrayFieldById", signature: "(IHabilitybooleanfield;IB)B", handler: |c| set_first::<true>(c, false, |c| (c.arg(3) != 0) as u32 as f32) },
    Native { name: "AddBuffBaseBooleanArrayFieldById", signature: "(IHabilitybooleanfield;B)B", handler: no_list },
    Native { name: "RemoveBuffBaseBooleanArrayFieldById", signature: "(IHabilitybooleanfield;B)B", handler: no_list },
    Native { name: "GetBuffBaseRealArrayFieldById", signature: "(IHabilityrealfield;I)R", handler: |c| at_first(c, get_real::<true>) },
    Native { name: "SetBuffBaseRealArrayFieldById", signature: "(IHabilityrealfield;IR)B", handler: |c| set_first::<true>(c, true, |c| real(c.arg(3))) },
    Native { name: "AddBuffBaseRealArrayFieldById", signature: "(IHabilityrealfield;R)B", handler: no_list },
    Native { name: "RemoveBuffBaseRealArrayFieldById", signature: "(IHabilityrealfield;R)B", handler: no_list },
    Native { name: "GetBuffBaseStringArrayFieldById", signature: "(IHabilitystringfield;I)S", handler: |c| at_first(c, get_text::<true>) },
    Native { name: "SetBuffBaseStringArrayFieldById", signature: "(IHabilitystringfield;IS)B", handler: |c| set_first_text::<true>(c) },
    Native { name: "AddBuffBaseStringArrayFieldById", signature: "(IHabilitystringfield;S)B", handler: no_list },
    Native { name: "RemoveBuffBaseStringArrayFieldById", signature: "(IHabilitystringfield;S)B", handler: no_list },
    Native { name: "GetBuffIntegerArrayField", signature: "(Hbuff;Habilityintegerfield;I)I", handler: |c| at_first(c, get_whole::<false>) },
    Native { name: "SetBuffIntegerArrayField", signature: "(Hbuff;Habilityintegerfield;II)B", handler: |c| set_first::<false>(c, false, |c| c.arg(3) as i32 as f32) },
    Native { name: "AddBuffIntegerArrayField", signature: "(Hbuff;Habilityintegerfield;I)B", handler: no_list },
    Native { name: "RemoveBuffIntegerArrayField", signature: "(Hbuff;Habilityintegerfield;I)B", handler: no_list },
    Native { name: "GetBuffBooleanArrayField", signature: "(Hbuff;Habilitybooleanfield;I)B", handler: |c| at_first(c, get_truth::<false>) },
    Native { name: "SetBuffBooleanArrayField", signature: "(Hbuff;Habilitybooleanfield;IB)B", handler: |c| set_first::<false>(c, false, |c| (c.arg(3) != 0) as u32 as f32) },
    Native { name: "AddBuffBooleanArrayField", signature: "(Hbuff;Habilitybooleanfield;B)B", handler: no_list },
    Native { name: "RemoveBuffBooleanArrayField", signature: "(Hbuff;Habilitybooleanfield;B)B", handler: no_list },
    Native { name: "GetBuffRealArrayField", signature: "(Hbuff;Habilityrealfield;I)R", handler: |c| at_first(c, get_real::<false>) },
    Native { name: "SetBuffRealArrayField", signature: "(Hbuff;Habilityrealfield;IR)B", handler: |c| set_first::<false>(c, true, |c| real(c.arg(3))) },
    Native { name: "AddBuffRealArrayField", signature: "(Hbuff;Habilityrealfield;R)B", handler: no_list },
    Native { name: "RemoveBuffRealArrayField", signature: "(Hbuff;Habilityrealfield;R)B", handler: no_list },
    Native { name: "GetBuffStringArrayField", signature: "(Hbuff;Habilitystringfield;I)S", handler: |c| at_first(c, get_text::<false>) },
    Native { name: "SetBuffStringArrayField", signature: "(Hbuff;Habilitystringfield;IS)B", handler: |c| set_first_text::<false>(c) },
    Native { name: "AddBuffStringArrayField", signature: "(Hbuff;Habilitystringfield;S)B", handler: no_list },
    Native { name: "RemoveBuffStringArrayField", signature: "(Hbuff;Habilitystringfield;S)B", handler: no_list },
];

#[cfg(test)]
#[path = "buffs.test.rs"]
mod tests;
