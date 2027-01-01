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
//! its type's, and that the script paused it.

use super::reforged_abilities::{self as abilities, A_BUFF, FLAGS, LEVEL, SHOW_COMMANDS, TAKE, TYPE, UNIT_OF, agent, first, handle, id_of, is, method, of_handle, of_unit, owner, rd, real, unit_of, with_word, wr};
use super::reforged_fields::{self as fields, Kind};
use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, win::heap};
use jass_vm::vm::saved;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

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
}

#[derive(Default)]
struct State {
    own: BTreeMap<(u32, u32), Own>,
    /// Of the types.
    types: BTreeMap<(u32, u32), u32>,
    /// The map opened, what its own buffs were made of once asked.
    map: Option<PathBuf>,
    bases: Option<HashMap<u32, u32>>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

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

fn begin(cpu: &mut dyn Cpu, b: u32, id: u32, unit: u32, m: u32, given: &[Arg], first: &[u32]) {
    let room = heap::alloc(4 * given.len() as u32 + 4);
    let mut args = first.to_vec();
    for (i, g) in given.iter().enumerate() {
        let at = room + 4 * i as u32;
        let number = |cpu: &mut dyn Cpu, n: u32| f32::from_bits(of_type(cpu, id, DATA + 4 * n));
        let put = |v: f32| {
            wr(at, v.to_bits());
            at
        };
        args.push(match *g {
            Time => {
                let t = time_at(cpu, unit);
                put(f32::from_bits(of_type(cpu, id, t)))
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

/// One of a type, on no one yet.
fn fresh(cpu: &mut dyn Cpu, id: u32) -> Option<u32> {
    let class = base(id);
    start_of(class)?;
    let b = made(cpu, class)?;
    let times = [of_type(cpu, id, DUR), of_type(cpu, id, HERO_DUR)];
    told(cpu, b, id, times);
    Some(b)
}

fn put_on(cpu: &mut dyn Cpu, unit: u32, b: u32) -> Option<u32> {
    let id = rd(b + TYPE);
    let s = start_of(base(id))?;
    begin(cpu, b, id, unit, s.method, s.given, &[unit]);
    if let Some((m, given)) = s.told {
        begin(cpu, b, id, unit, m, given, &[]);
    }
    hook::call_fast(cpu, GIVE, unit, 0, &[b]);
    // (One the unit can't have is gone already.)
    agent(cpu, id_of(b)).filter(|o| *o == b)
}

fn add(cpu: &mut dyn Cpu, unit: u32, id: u32) -> Option<u32> {
    let b = fresh(cpu, id)?;
    put_on(cpu, unit, b)
}

fn end(cpu: &mut dyn Cpu, b: u32) {
    state(|s| s.own.remove(&id_of(b)));
    let u = unit_of(cpu, b);
    if u != 0 {
        hook::call_fast(cpu, TAKE, u, 0, &[b]);
        hook::call_fast(cpu, SHOW_COMMANDS, u, 0, &[]);
    }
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
    let on = if unit_of(c.cpu, b) == 0 { put_on(c.cpu, u, b) } else { add(c.cpu, u, id) };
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
        if o.set.is_empty() && !o.paused {
            s.own.remove(&id_of(b));
        }
    });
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

/// The look is of the type: a buff has none of its own.
fn get_text<const T: bool>(c: &mut Call) -> u64 {
    let id = whose::<T>(c).map_or(0, |w| if T { w } else { rd(w + TYPE) });
    fields::give_look(c, id)
}

fn set_text(c: &mut Call) -> u64 {
    let id = c.arg(0);
    (id != 0 && fields::set_look(c, id)) as u64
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
}

/// Nothing set.
pub fn forget() {
    state(|s| {
        s.own.clear();
        s.types.clear();
    });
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
        }
    })
}

pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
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
        // (One ended before the save.)
        if agent(cpu, id).is_some() {
            state(|s| s.own.insert(id, o));
        }
    }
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
    Native { name: "SetBuffBaseStringFieldById", signature: "(IHabilitystringfield;S)B", handler: set_text },
];

#[cfg(test)]
#[path = "buffs.test.rs"]
mod tests;
