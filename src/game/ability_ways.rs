//! UjAPI's natives of an ability by itself (docs/ujapi.md): one made that's
//! on no one, given to a unit, moved, copied; put in a spell book; cast at
//! once with no order; whom it can be cast at, whether it can be now; its
//! cast point and backswing; a text's marks worked out.
//!
//! An ability is an agent in the list of its unit's: on none it's only out of
//! the list. Moved, it's taken off as the game does but for its end
//! (`buffs::moved`), and begun on the other unit as a new one is.
//!
//! A cast at once is the game's own of a class whose spell starts by itself
//! (0x6F0634F0): the target is told to the spell, then its effect is called.

use super::features::Native;
use super::reforged_abilities::{self as abilities, A_BUFF, A_SPELL, AN_ABILITY, FLAGS, Id, LEVEL, SHOW_COMMANDS, TAKE, TYPE, UNIT, agent, handle, id_of, is, method, of_handle, rd, referred, type_record, unit_of, wr};
use super::{ability_orders, buffs, handlelists, reforged_fields as fields, reforged_texts as texts};
use crate::cpu::{Call, Cpu};
use crate::{hook, win::heap};
use jass_vm::vm::saved;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// An ability begun on a unit (a method: the unit, where its type's data
/// is), put in the unit's list (thiscall: the unit; the ability), whose an
/// agent is (thiscall: the agent; its owner or 0).
const M_ADDED: u32 = 0x80;
const PUT: u32 = 0x6F07_9990;
const OWNED: u32 = 0x6F47_28D0;
const R_DATA_AT: u32 = 0x18;
const NEXT: u32 = 0x24;
const TAKEN: u32 = 8;
const ON_UNIT: u32 = 0x40;
const OF_ITEM: u32 = 0x20;
/// An agent ended (a method).
const M_END: u32 = 0x5C;

/// A spell's: its cast point, its backswing, where it's cast to (objects
/// with a value at 4, the first method sets it), at what (an agent's
/// numbers); its flags: it has a target, that's a widget, it'll be cast again.
const X: u32 = 0xF4;
const Y: u32 = 0xFC;
const AT: u32 = 0xE4;
const HAS_TARGET: u32 = 0x8000;
const AT_WIDGET: u32 = 0x1_0000;
const AGAIN: u32 = 0x4_0000;
/// A spell's methods: what it's cast at (bits), why it can't be now (0 it
/// can), the order it's cast by (one that casts by itself has another that
/// turns it on).
const M_TARGETS: u32 = 0x34C;
const AT_NONE: u32 = 1;
const AT_POINT: u32 = 2 | 8;
const AT_A_WIDGET: u32 = 4;
const M_WHY_NOT: u32 = 0x3DC;
const M_CAST: u32 = 0x348;
const IS_ON: u32 = 0x80;
/// The classes that need another of their unit's: a hold for units, one for
/// corpses.
const NEEDS: [(&[u8; 4], &[u8; 4]); 9] = [(b"Abtl", b"Acar"), (b"Astd", b"Acar"), (b"Adev", b"Acar"), (b"Aloa", b"Acar"), (b"Adro", b"Acar"), (b"Adri", b"Acar"), (b"Aexh", b"Amtc"), (b"Amel", b"Amtc"), (b"Amed", b"Amtc")];
/// A spell's effect at once (fastcall), what has a widget's
/// place (a method), it (thiscall: that; where to).
const EFFECT: u32 = 0x6F05_C680;
const M_PLACE: u32 = 0xB8;
const PLACE_OF: u32 = 0x6F47_43A0;

/// Whom an ability can be cast at by its data (thiscall: the ability; the
/// target: 0 it can), the same by a type's (fastcall: the source; 0, the
/// target, the targets).
const TARGET_WRONG: u32 = 0x6F02_E000;
const TYPE_TARGET_WRONG: u32 = 0x6F26_D590;
/// What an ability can be cast at, of its level's data.
const TARGETS: u32 = 0x4C;
const RECORD: u32 = 0x54;

/// Its kinds, each a method that says whether: helps, harms, an aura's, a
/// buff, a timed life (no ability is), physical, magical.
const KINDS: [u32; 7] = [0x1E4, 0x1E0, 0x1E8, 0, 0, 0x1DC, 0x1D8];

/// A spell book: how many places, the types and the references in them; the
/// order that opens it (an item's another). Where in it each is.
const A_BOOK: u32 = u32::from_be_bytes(*b"Aspb");
const PLACES: u32 = 11;
const TYPES: u32 = 0xE8;
const REFERENCES: u32 = 0x118;
/// How many of each a save keeps.
const KEPT: [u32; 2] = [0xE4, 0x114];
/// A book refilled with its type's abilities, made anew (fastcall: the
/// book): as it's put on a unit, as its type changes, and of every book of a
/// save just read; any ability's part of it.
const REFILL: u32 = 0x6F1E_FE50;
const REFRESH: u32 = 0x6F03_7880;
const M_BY_ITEM: u32 = 0x314;
const M_ORDER: u32 = 0x308;
const M_ORDER_BY_ITEM: u32 = 0x368;
const PLACES_AT: u32 = 0x6FA6_EDC8;
/// A spell's book (a reference). An ability with a button, two classes more,
/// each with where its button is: the order of the book it's in, its place
/// twice; that of none.
const BOOK: u32 = 0xA0;
const BUTTONS: [(u32, u32); 3] = [(u32::from_be_bytes(*b"AAbt"), 0x6C), (u32::from_be_bytes(*b"aura"), 0xAC), (u32::from_be_bytes(*b"ASbs"), 0xAC)];
const NO_BOOK: u32 = 0x6F92_ED9C;
const NONE: u32 = u32::MAX;

/// A spell waits for its unit's mana by a timer: begun (fastcall: the spell),
/// as it's made, read from a save, paid for; there's enough, there's not
/// (fastcall); kept at; stopped (thiscall: where it's kept).
const WATCH_MANA: u32 = 0x6F05_C7D0;
const MANA_ENOUGH: u32 = 0x6F05_0850;
const MANA_SHORT: u32 = 0x6F05_0820;
const MANA_TIMER: u32 = 0xB8;
const STOP_TIMER: u32 = 0x6F03_ED80;

/// Big bad voodoo half a second after its effect (fastcall: the spell): the
/// timer of its time, kept at, marked.
const VOODOO_LASTS: u32 = 0x6F15_92E0;
const VOODOO_TIME: u32 = 0x138;

/// All the agents of a table read from a save (the table: how many at 0x1C,
/// pairs at 0xC, a live one's first word this): each one's method called; an
/// ability's own part of it (fastcall: its type's record found).
const ALL_LOADED: u32 = 0x6F48_5110;
const LIVE: u32 = -2i32 as u32;
const OF_AGENT: u32 = u32::from_be_bytes(*b"+agl");
const M_LOADED: u32 = 0x38;
const TYPE_FOUND: u32 = 0x6F02_E4B0;

/// What the script said of abilities: whether passive.
static PASSIVE: Mutex<BTreeMap<Id, bool>> = Mutex::new(BTreeMap::new());
/// The spell books it put an ability in or took one out of.
static BOOKS: Mutex<BTreeSet<Id>> = Mutex::new(BTreeSet::new());
/// A save's agents are being finished (`on_loaded`).
static LOADING: AtomicBool = AtomicBool::new(false);

/// The ability of a native's first argument, no buff.
fn its(c: &mut Call) -> Option<u32> {
    let a = of_handle(c)?;
    (!is(c.cpu, a, A_BUFF)).then_some(a)
}

fn spell(c: &mut Call) -> Option<u32> {
    its(c).filter(|a| is(c.cpu, *a, A_SPELL))
}

/// The object of an argument, if it's of the class.
fn argument(c: &mut Call, n: u32, class: u32) -> Option<u32> {
    let h = c.arg(n);
    handlelists::object(c.cpu, h).filter(|o| handlelists::is_a(c.cpu, *o, class))
}

fn set_real(cpu: &mut dyn Cpu, object: u32, v: f32) {
    let at = heap::alloc(4);
    wr(at, v.to_bits());
    hook::call_fast(cpu, rd(rd(object)), object, 0, &[at, 1]);
    heap::free(at);
}

// Made, moved.

/// One of a type, on no one.
fn made(cpu: &mut dyn Cpu, id: u32) -> Option<u32> {
    let r = type_record(cpu, id)?;
    let a = buffs::made(cpu, rd(r + abilities::T_BASE))?;
    if !is(cpu, a, AN_ABILITY) || is(cpu, a, A_BUFF) {
        return None;
    }
    wr(a + TYPE, id);
    wr(a + RECORD, r);
    if rd(r + abilities::T_LEVELS) != 0 {
        wr(a + TARGETS, rd(rd(r + abilities::T_DATA)));
    }
    Some(a)
}

fn create(c: &mut Call) -> u64 {
    let id = c.arg(0);
    made(c.cpu, id).map_or(0, |a| handle(c.cpu, a))
}

/// Another of its type, of its level and with what was set of it.
fn copy(c: &mut Call) -> u64 {
    let Some(a) = its(c) else { return 0 };
    let Some(n) = made(c.cpu, rd(a + TYPE)) else { return 0 };
    wr(n + LEVEL, rd(a + LEVEL));
    give_own(c.cpu, a, n);
    handle(c.cpu, n)
}

fn give_own(cpu: &mut dyn Cpu, from: u32, to: u32) {
    abilities::copy_own(from, to);
    fields::copy_own(cpu, from, to);
}

/// The level; what was set of the second's, of one of the same type alone:
/// another's numbers mean other things.
fn copy_stats(c: &mut Call) -> u64 {
    if let (Some(to), Some(from)) = (its(c), argument(c, 1, AN_ABILITY))
        && to != from
    {
        abilities::to_level(c.cpu, to, rd(from + LEVEL) as i32 + 1);
        if rd(to + TYPE) == rd(from + TYPE) {
            give_own(c.cpu, from, to);
            hook::call_fast(c.cpu, abilities::SHOW_BUTTON, to, 0, &[]);
        }
    }
    0
}

/// Taken off its unit, not ended. Whether it's there still (a trigger of its
/// event may have ended it).
fn off(cpu: &mut dyn Cpu, a: u32) -> bool {
    let (id, u) = (id_of(a), unit_of(cpu, a));
    if u == 0 {
        return true;
    }
    if let Some(i) = super::item_ways::item_of(cpu, a) {
        for (at, _) in abilities::slots(cpu, i).into_iter().filter(|s| s.1 == Some(a)) {
            wr(at, NONE);
            wr(at + 4, NONE);
        }
    }
    buffs::moved(a, || hook::call_fast(cpu, TAKE, u, 0, &[a]));
    hook::call_fast(cpu, SHOW_COMMANDS, u, 0, &[]);
    if agent(cpu, id) != Some(a) {
        return false;
    }
    wr(a + FLAGS, rd(a + FLAGS) & !(TAKEN | ON_UNIT | OF_ITEM));
    wr(a + NEXT, NONE);
    wr(a + NEXT + 4, NONE);
    wr(a + UNIT, 0);
    abilities::own_counts(a);
    hook::call_fast(cpu, OWNED, a, 0, &[0]);
    if is(cpu, a, A_SPELL) {
        hook::call_fast(cpu, STOP_TIMER, a + MANA_TIMER, 0, &[]);
    }
    true
}

/// What a save doesn't say of an agent is worked out once all are read (the
/// method, called through its `+agl`): an ability's of its unit, unless it's
/// disabled. One on no one has its type's record only; its rest comes as
/// it's given to a unit.
fn on_loaded(c: &mut Call, _: u32) -> u64 {
    let t = c.arg(0);
    LOADING.store(true, Ordering::Relaxed);
    for i in 0..rd(t + 0x1C) {
        let e = rd(t + 0xC) + i * 8;
        let o = rd(e + 4);
        if rd(e) != LIVE || o == 0 {
            continue;
        }
        match loose(c.cpu, o) {
            Some(a) => hook::call_fast(c.cpu, TYPE_FOUND, a, 0, &[]),
            None => method(c.cpu, o, M_LOADED, &[]),
        };
    }
    LOADING.store(false, Ordering::Relaxed);
    1
}

/// One the script changed is as it was when saved, with what it put in.
fn on_refill(c: &mut Call, original: u32) -> u64 {
    let changed = LOADING.load(Ordering::Relaxed) && BOOKS.lock().unwrap().contains(&id_of(c.ecx));
    hook::call_fast(c.cpu, if changed { REFRESH } else { original }, c.ecx, 0, &[]);
    0
}

/// The ability of a `+agl` that works but is on no one.
fn loose(cpu: &mut dyn Cpu, o: u32) -> Option<u32> {
    if rd(o + 0xC) != OF_AGENT || rd(o + 0x20) != 0 {
        return None;
    }
    let a = Some(rd(o + 0x54)).filter(|a| *a != 0)?;
    let on_none = handlelists::is_a(cpu, a, AN_ABILITY) && (rd(a + abilities::DISABLED) as i32) < 1 && unit_of(cpu, a) == 0;
    on_none.then_some(a)
}

/// One on no one has no mana to wait for: the game takes its unit's unasked;
/// nor has one ended (one of a book moved many times was told still).
fn on_mana(c: &mut Call, original: u32) -> u64 {
    let a = c.ecx;
    if agent(c.cpu, id_of(a)) == Some(a) && unit_of(c.cpu, a) != 0 {
        hook::call_fast(c.cpu, original, a, 0, &[]);
    }
    0
}

/// Taken off its unit in that half a second, its time is stopped and gone.
fn on_voodoo(c: &mut Call, original: u32) -> u64 {
    let timer = rd(c.ecx + VOODOO_TIME);
    if timer != 0 && handlelists::live((rd(timer + 8), rd(timer + 0xC))).is_some() {
        hook::call_fast(c.cpu, original, c.ecx, 0, &[]);
    }
    0
}

pub fn install(cpu: &mut dyn Cpu) {
    let hooks = (|| {
        let mut all = Vec::new();
        for at in [WATCH_MANA, MANA_ENOUGH, MANA_SHORT] {
            all.push(buffs::before(cpu, at, 0, on_mana)?);
        }
        all.push(buffs::before(cpu, VOODOO_LASTS, 0, on_voodoo)?);
        all.push(buffs::before(cpu, ALL_LOADED, 4, on_loaded)?);
        all.push(buffs::before(cpu, REFILL, 0, on_refill)?);
        std::io::Result::Ok(all)
    })();
    match hooks {
        Ok(all) => all.iter().for_each(|s| hook::set_switch(s, true)),
        Err(e) => log::error!("ability_ways: {e}"),
    }
}

/// Put on a unit as one the game makes for it.
pub(super) fn on(cpu: &mut dyn Cpu, a: u32, unit: u32) {
    let Some(r) = type_record(cpu, rd(a + TYPE)) else { return };
    let book = book_of(cpu, a);
    abilities::begun(cpu, a, |cpu| {
        hook::call_fast(cpu, abilities::MAKING, unit, 0, &[]);
        method(cpu, a, M_ADDED, &[unit, r + R_DATA_AT]);
        hook::call_fast(cpu, PUT, unit, 0, &[a]);
        hook::call_fast(cpu, abilities::MADE, unit, 0, &[]);
    });
    if let Some((book, i)) = book {
        in_place(cpu, a, book, i);
    }
    hook::call_fast(cpu, SHOW_COMMANDS, unit, 0, &[]);
    super::unit_events::added(cpu, unit, a);
}

/// Its unit is the one it's on: it's put on another, or on none.
fn set_owner(c: &mut Call) -> u64 {
    let Some(a) = its(c) else { return 0 };
    let unit = argument(c, 1, handlelists::UNIT);
    let was = unit_of(c.cpu, a);
    if was == unit.unwrap_or(0) {
        return 0;
    }
    if was != 0 {
        out(c.cpu, a);
        if !off(c.cpu, a) {
            return 0;
        }
    }
    if let Some(u) = unit {
        on(c.cpu, a, u);
    }
    0
}

/// One on no one, ended.
pub(super) fn end(cpu: &mut dyn Cpu, a: u32) {
    out(cpu, a);
    method(cpu, a, M_END, &[]);
}

// In a spell book.

fn is_book(cpu: &mut dyn Cpu, a: u32) -> bool {
    abilities::base_of(cpu, a) == A_BOOK
}

/// The book an ability is in, its place in it.
fn book_of(cpu: &mut dyn Cpu, a: u32) -> Option<(u32, u32)> {
    let books = match is(cpu, a, A_SPELL) {
        true => referred(cpu, a + BOOK).into_iter().collect(),
        false => match unit_of(cpu, a) {
            0 => Vec::new(),
            u => abilities::abilities(cpu, u),
        },
    };
    for b in books {
        if is_book(cpu, b) {
            let i = (0..PLACES).find(|i| referred(cpu, b + REFERENCES + 12 * i) == Some(a));
            if let Some(i) = i {
                return Some((b, i));
            }
        }
    }
    None
}

/// Where the button is: in a book, or on the card itself.
fn button(cpu: &mut dyn Cpu, a: u32, order: u32, x: u32, y: u32) {
    for (class, at) in BUTTONS {
        if is(cpu, a, class) {
            for (i, v) in [order, x, y, x, y].into_iter().enumerate() {
                wr(a + at + 4 * i as u32, v);
            }
            return;
        }
    }
}

fn in_place(cpu: &mut dyn Cpu, a: u32, book: u32, i: u32) {
    let id = id_of(a);
    wr(book + TYPES + 4 * i, rd(a + TYPE));
    wr(book + REFERENCES + 12 * i, id.0);
    wr(book + REFERENCES + 12 * i + 4, id.1);
    for n in KEPT {
        wr(book + n, rd(book + n).max(i + 1));
    }
    if is(cpu, a, A_SPELL) {
        let b = id_of(book);
        wr(a + BOOK, b.0);
        wr(a + BOOK + 4, b.1);
    }
    let m = if method(cpu, book, M_BY_ITEM, &[]) != 0 { M_ORDER_BY_ITEM } else { M_ORDER };
    let order = method(cpu, book, m, &[]);
    let at = PLACES_AT + 8 * i;
    button(cpu, a, order, rd(at), rd(at + 4));
}

fn show_of(cpu: &mut dyn Cpu, a: u32) {
    let u = unit_of(cpu, a);
    if u != 0 {
        hook::call_fast(cpu, SHOW_COMMANDS, u, 0, &[]);
    }
}

/// Taken out of the book it's in.
fn out(cpu: &mut dyn Cpu, a: u32) {
    let Some((book, i)) = book_of(cpu, a) else { return };
    BOOKS.lock().unwrap().insert(id_of(book));
    wr(book + TYPES + 4 * i, 0);
    wr(book + REFERENCES + 12 * i, NONE);
    wr(book + REFERENCES + 12 * i + 4, NONE);
    if is(cpu, a, A_SPELL) {
        wr(a + BOOK, NONE);
        wr(a + BOOK + 4, NONE);
    }
    button(cpu, a, rd(NO_BOOK), 0, 0);
    show_of(cpu, a);
}

fn owning(c: &mut Call) -> u64 {
    let Some(a) = its(c) else { return 0 };
    book_of(c.cpu, a).map_or(0, |(b, _)| handle(c.cpu, b))
}

fn set_owning(c: &mut Call) -> u64 {
    let Some(a) = its(c) else { return 0 };
    if c.arg(1) == 0 {
        out(c.cpu, a);
        return 0;
    }
    let Some(book) = argument(c, 1, AN_ABILITY).filter(|b| *b != a && is_book(c.cpu, *b)) else { return 0 };
    if is_book(c.cpu, a) || book_of(c.cpu, a).is_some_and(|(b, _)| b == book) {
        return 0;
    }
    let Some(i) = (0..PLACES).find(|i| referred(c.cpu, book + REFERENCES + 12 * i).is_none()) else { return 0 };
    out(c.cpu, a);
    in_place(c.cpu, a, book, i);
    BOOKS.lock().unwrap().insert(id_of(book));
    show_of(c.cpu, a);
    show_of(c.cpu, book);
    0
}

// What it is.

fn is_kind(c: &mut Call) -> u64 {
    let (Some(a), kind) = (its(c), c.arg(1) as usize) else { return 0 };
    KINDS.get(kind).is_some_and(|m| *m != 0 && method(c.cpu, a, *m, &[]) != 0) as u64
}

/// As the script said, else one with no order to be cast by.
fn is_passive(c: &mut Call) -> u64 {
    let Some(a) = its(c) else { return 0 };
    if let Some(p) = PASSIVE.lock().unwrap().get(&id_of(a)) {
        return *p as u64;
    }
    let active = is(c.cpu, a, A_SPELL) && (method(c.cpu, a, M_ORDER, &[]) != 0 || method(c.cpu, a, M_TARGETS, &[]) != 0);
    !active as u64
}

/// One passive takes no order, as one whose order is turned off.
fn set_passive(c: &mut Call) -> u64 {
    let Some(a) = its(c) else { return 0 };
    let yes = c.arg(1) != 0;
    let was = {
        let mut p = PASSIVE.lock().unwrap();
        p.retain(|id, _| handlelists::live(*id).is_some());
        p.insert(id_of(a), yes).unwrap_or(false)
    };
    if was != yes && is(c.cpu, a, A_SPELL) {
        ability_orders::count_off(c.cpu, a, yes);
    }
    0
}

fn is_usable(c: &mut Call) -> u64 {
    let Some(a) = spell(c).filter(|a| unit_of(c.cpu, *a) != 0) else { return 0 };
    let u = unit_of(c.cpu, a);
    (PASSIVE.lock().unwrap().get(&id_of(a)) != Some(&true) && !super::unit_work::is_stunned(u) && method(c.cpu, a, M_WHY_NOT, &[0, 0]) == 0) as u64
}

fn casts_itself(c: &mut Call) -> u64 {
    let Some(a) = spell(c) else { return 0 };
    (rd(a + FLAGS) & IS_ON != 0 && super::unit_events::casts_by_itself(c.cpu, a)) as u64
}

fn time<const AT: u32>(c: &mut Call) -> u64 {
    spell(c).map_or(0, |a| rd(a + AT + 4)) as u64
}

fn set_time<const AT: u32>(c: &mut Call) -> u64 {
    let v = f32::from_bits(rd(c.arg(1)));
    if let Some(a) = spell(c) {
        set_time_of(c.cpu, a, AT, v);
    }
    0
}

pub(super) fn set_time_of(cpu: &mut dyn Cpu, a: u32, at: u32, v: f32) {
    set_real(cpu, a + at, v);
}

// Whom it can be cast at.

fn allowed(c: &mut Call) -> u64 {
    let Some(a) = its(c).filter(|a| unit_of(c.cpu, *a) != 0) else { return 0 };
    let Some(t) = argument(c, 1, handlelists::WIDGET) else { return 0 };
    (hook::call_fast(c.cpu, TARGET_WRONG, a, 0, &[t]) == 0) as u64
}

/// The first level's.
fn type_allowed(c: &mut Call) -> u64 {
    let id = c.arg(0);
    let (source, target) = (argument(c, 1, handlelists::WIDGET), argument(c, 2, handlelists::WIDGET));
    let (Some(r), Some(t)) = (fields::first_row(c.cpu, id), target) else { return 0 };
    if c.arg(1) != 0 && source.is_none() {
        return 0;
    }
    // (Whose it is is a unit's alone.)
    let source = source.filter(|s| handlelists::is_a(c.cpu, *s, handlelists::UNIT)).unwrap_or(0);
    (hook::call_fast(c.cpu, TYPE_TARGET_WRONG, source, 0, &[t, rd(r)]) == 0) as u64
}

// Cast at once.

enum At {
    Nothing,
    Point(f32, f32),
    Widget(u32),
}

/// The target told to the spell.
fn tell_target(cpu: &mut dyn Cpu, a: u32, [x, y, row, serial]: [u32; 4], flags: u32) {
    set_real(cpu, a + X, f32::from_bits(x));
    set_real(cpu, a + Y, f32::from_bits(y));
    wr(a + AT, row);
    wr(a + AT + 4, serial);
    wr(a + FLAGS, rd(a + FLAGS) & !(HAS_TARGET | AT_WIDGET | AGAIN) | flags);
}

fn place_of(cpu: &mut dyn Cpu, widget: u32) -> (f32, f32) {
    let at = heap::alloc(12);
    let place = method(cpu, widget, M_PLACE, &[]);
    hook::call_fast(cpu, PLACE_OF, place, 0, &[at]);
    let p = (f32::from_bits(rd(at)), f32::from_bits(rd(at + 4)));
    heap::free(at);
    p
}

/// Whether its unit's order now is to cast it.
fn by_order(cpu: &mut dyn Cpu, a: u32, unit: u32) -> bool {
    let now = super::reforged_orders::current_id(cpu, unit);
    let by = if method(cpu, a, M_BY_ITEM, &[]) != 0 { [M_ORDER_BY_ITEM, M_ORDER_BY_ITEM] } else { [M_ORDER, M_CAST] };
    now != 0 && by.into_iter().any(|m| method(cpu, a, m, &[]) == now)
}

/// What loads, unloads, calls or devours falls on a unit with no hold.
fn lacks_hold(cpu: &mut dyn Cpu, a: u32, unit: u32) -> bool {
    let id = |b: &[u8; 4]| u32::from_be_bytes(*b);
    let Some((_, hold)) = NEEDS.into_iter().find(|(class, _)| is(cpu, a, id(class))) else { return false };
    !abilities::abilities(cpu, unit).into_iter().any(|h| is(cpu, h, id(hold)))
}

fn cast(c: &mut Call, at: At) -> u64 {
    let Some(a) = spell(c) else { return 0 };
    let u = unit_of(c.cpu, a);
    if u == 0 || lacks_hold(c.cpu, a, u) {
        return 0;
    }
    let cpu = &mut *c.cpu;
    let can = method(cpu, a, M_TARGETS, &[]);
    let (target, flags) = match at {
        At::Widget(w) if can & AT_A_WIDGET != 0 => {
            let ((x, y), id) = (place_of(cpu, w), id_of(w));
            ([x.to_bits(), y.to_bits(), id.0, id.1], HAS_TARGET | AT_WIDGET)
        }
        At::Widget(w) if can & AT_POINT != 0 => {
            let (x, y) = place_of(cpu, w);
            ([x.to_bits(), y.to_bits(), NONE, NONE], HAS_TARGET)
        }
        At::Point(x, y) if can & AT_POINT != 0 => ([x.to_bits(), y.to_bits(), NONE, NONE], HAS_TARGET),
        At::Nothing if can & AT_NONE != 0 => {
            // (One of no target may have no room for one.)
            hook::call_fast(cpu, EFFECT, a, 0, &[]);
            return 1;
        }
        _ => return 0,
    };
    let id = id_of(a);
    // What it's being cast at by an order, told it again after.
    let was = ([rd(a + X + 4), rd(a + Y + 4), rd(a + AT), rd(a + AT + 4)], rd(a + FLAGS) & (HAS_TARGET | AT_WIDGET | AGAIN));
    let ordered = by_order(cpu, a, u);
    super::reforged_damage::keep(a);
    tell_target(cpu, a, target, flags);
    hook::call_fast(cpu, EFFECT, a, 0, &[]);
    if ordered && agent(cpu, id) == Some(a) {
        tell_target(cpu, a, was.0, was.1);
    }
    super::reforged_damage::let_go(cpu, a);
    1
}

fn cast_now(c: &mut Call) -> u64 {
    cast(c, At::Nothing)
}

fn cast_ground(c: &mut Call) -> u64 {
    let (x, y) = (f32::from_bits(rd(c.arg(1))), f32::from_bits(rd(c.arg(2))));
    cast(c, At::Point(x, y))
}

fn cast_target(c: &mut Call) -> u64 {
    match argument(c, 1, handlelists::WIDGET) {
        Some(w) => cast(c, At::Widget(w)),
        None => 0,
    }
}

// The texts.

/// The marks of a text made the game's: with no type, or `this`, the
/// ability's; with no level, of this one (1 the first).
fn marks(text: &[u8], id: u32, level: u32, is_ability: &mut dyn FnMut(u32) -> bool) -> Vec<u8> {
    let (mut out, mut rest) = (Vec::new(), text);
    while let Some(from) = rest.iter().position(|c| *c == b'<') {
        out.extend_from_slice(&rest[..from]);
        rest = &rest[from..];
        let Some(to) = rest.iter().position(|c| *c == b'>') else { break };
        let (mark, after) = (&rest[1..to], &rest[to + 1..]);
        let mut parts: Vec<&[u8]> = mark.split(|c| *c == b',').collect();
        // (Only what looks like a column: a text may have a `<` of its own.)
        let column = |p: &[u8]| !p.is_empty() && p.iter().all(|c| c.is_ascii_alphanumeric());
        if parts.len() == 1 && parts[0].last().is_some_and(|c| c.is_ascii_digit() || c.is_ascii_uppercase()) && column(parts[0]) {
            parts.insert(0, b"");
        }
        if !(2..=3).contains(&parts.len()) || !column(parts[1]) {
            out.push(b'<');
            rest = &rest[1..];
            continue;
        }
        let own = id.to_be_bytes();
        if parts[0].is_empty() || parts[0].eq_ignore_ascii_case(b"this") {
            if id == 0 {
                out.push(b'<');
                rest = &rest[1..];
                continue;
            }
            parts[0] = &own;
        }
        let number = level.to_string();
        let of_ability = parts[0].first_chunk::<4>().filter(|_| parts[0].len() == 4).is_some_and(|i| is_ability(u32::from_be_bytes(*i)));
        let column = if of_ability && !parts[1].last().is_some_and(u8::is_ascii_digit) { [parts[1], number.as_bytes()].concat() } else { parts[1].to_vec() };
        parts[1] = &column;
        out.push(b'<');
        out.extend_from_slice(&parts.join(&b","[..]));
        out.push(b'>');
        rest = after;
    }
    out.extend_from_slice(rest);
    out
}

fn worked_out(cpu: &mut dyn Cpu, a: u32, text: &[u8], level: u32) -> Vec<u8> {
    let text = marks(text, rd(a + TYPE), level.max(1), &mut |id| type_record(cpu, id).is_some());
    texts::worked_out(cpu, &text)
}

fn parse(c: &mut Call) -> u64 {
    let (text, level) = (fields::argument(c, 1), c.arg(2));
    let text = match its(c) {
        Some(a) => worked_out(c.cpu, a, &text, level),
        None => {
            let text = marks(&text, 0, level.max(1), &mut |_| true);
            texts::worked_out(c.cpu, &text)
        }
    };
    fields::give(c, Some(text))
}

/// A field's text of a level, 0 the first; under none the ability's own now,
/// over the last the last.
fn parse_field(c: &mut Call) -> u64 {
    let Some(a) = its(c) else { return fields::give(c, None) };
    let (code, level) = (c.arg(1), c.arg(2) as i32);
    let most = rd(rd(a + RECORD) + abilities::T_LEVELS).max(1);
    let level = if level < 0 { rd(a + LEVEL) } else { (level as u32).min(most - 1) };
    let text = fields::text_at(c.cpu, a, code, level).unwrap_or_default();
    let text = worked_out(c.cpu, a, &text, level + 1);
    fields::give(c, Some(text))
}

/// Another game: nothing kept.
pub fn forget() {
    PASSIVE.lock().unwrap().clear();
    BOOKS.lock().unwrap().clear();
}

pub fn save(w: &mut Vec<u8>) {
    let p = PASSIVE.lock().unwrap();
    saved::u32(w, p.len() as u32);
    for (id, yes) in p.iter() {
        [id.0, id.1, *yes as u32].into_iter().for_each(|v| saved::u32(w, v));
    }
    let mut b = BOOKS.lock().unwrap();
    b.retain(|id| handlelists::live(*id).is_some());
    saved::u32(w, b.len() as u32);
    for id in b.iter() {
        [id.0, id.1].into_iter().for_each(|v| saved::u32(w, v));
    }
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        PASSIVE.lock().unwrap().insert(id, r.u32()? != 0);
    }
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        BOOKS.lock().unwrap().insert(id);
    }
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "CreateAbility", signature: "(I)Hability;", handler: create },
    Native { name: "CopyAbility", signature: "(Hability;)Hability;", handler: copy },
    Native { name: "CopyAbilityStats", signature: "(Hability;Hability;)V", handler: copy_stats },
    Native { name: "SetAbilityOwner", signature: "(Hability;Hunit;)V", handler: set_owner },
    Native { name: "GetAbilityOwningAbility", signature: "(Hability;)Hability;", handler: owning },
    Native { name: "SetAbilityOwningAbility", signature: "(Hability;Hability;)V", handler: set_owning },
    Native { name: "IsAbilityType", signature: "(Hability;Habilitytype;)B", handler: is_kind },
    Native { name: "IsAbilityPassive", signature: "(Hability;)B", handler: is_passive },
    Native { name: "SetAbilityPassive", signature: "(Hability;B)V", handler: set_passive },
    Native { name: "IsAbilityUsable", signature: "(Hability;)B", handler: is_usable },
    Native { name: "IsAbilityAutocastEnabled", signature: "(Hability;)B", handler: casts_itself },
    Native { name: "GetAbilityCastPoint", signature: "(Hability;)R", handler: time::<{ fields::CAST_POINT }> },
    Native { name: "SetAbilityCastPoint", signature: "(Hability;R)V", handler: set_time::<{ fields::CAST_POINT }> },
    Native { name: "GetAbilityBackswing", signature: "(Hability;)R", handler: time::<{ fields::BACKSWING }> },
    Native { name: "SetAbilityBackswing", signature: "(Hability;R)V", handler: set_time::<{ fields::BACKSWING }> },
    Native { name: "IsAbilityTargetAllowed", signature: "(Hability;Hwidget;)B", handler: allowed },
    Native { name: "IsAbilityBaseTargetAllowed", signature: "(IHwidget;Hwidget;)B", handler: type_allowed },
    Native { name: "CastAbility", signature: "(Hability;)B", handler: cast_now },
    Native { name: "CastAbilityGround", signature: "(Hability;RR)B", handler: cast_ground },
    Native { name: "CastAbilityTarget", signature: "(Hability;Hwidget;)B", handler: cast_target },
    Native { name: "ParseAbilityTooltip", signature: "(Hability;SI)S", handler: parse },
    Native { name: "ParseAbilityTooltipByField", signature: "(Hability;Habilitystringfield;I)S", handler: parse_field },
];

#[cfg(test)]
mod tests {
    use super::marks;

    #[test]
    fn marks_are_the_games() {
        let id = u32::from_be_bytes(*b"AHbz");
        let m = |t: &str| String::from_utf8(marks(t.as_bytes(), id, 2, &mut |i| i.to_be_bytes()[0] == b'A')).unwrap();
        assert_eq!(m("a <AHtb,Dur1> <AHtb,Dur> <DataB> <,DataB1,%> <this,Cost>"), "a <AHtb,Dur1> <AHtb,Dur2> <AHbz,DataB2> <AHbz,DataB1,%> <AHbz,Cost2>");
        assert_eq!(marks(b"<Cool1> <AHtb,Dur>", 0, 1, &mut |_| true), b"<Cool1> <AHtb,Dur1>");
        assert_eq!(m("<hfoo,mindmg1> <hfoo,goldcost> 1 < 2 <b> <AHbz,DataB1"), "<hfoo,mindmg1> <hfoo,goldcost> 1 < 2 <b> <AHbz,DataB1");
    }
}
