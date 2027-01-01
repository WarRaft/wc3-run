//! Reforged's natives of an ability's fields (docs/reforged-api.md): what the
//! World Editor's fields of one ability of one unit are, read and set.
//!
//! What a field is (its table, column, type, whose) is read from the game's
//! own `Units\AbilityMetaData.slk`. An ability reaches its type's data (a
//! record: the header, a row a level) by a pointer of its own, and nearly
//! all of the game asks its data through it: one with a field set is given a
//! copy of its type's record, and so is its record of the interface's (icons,
//! texts, models). What the game took of the data before (a bonus added to
//! the unit, a range's trigger) is put right as the field is set
//! ([`Taken`]). What was set is kept here by the ability's numbers, saved,
//! and gone with the ability.
//!
//! UjAPI's natives of the same beside them, and its own of a type's fields
//! (`...BaseFieldById`): set in the type's own record, which every ability
//! of it without copies has, the ones made later too.

use super::reforged_abilities as abilities;
use super::reforged_texts as texts;
use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::win::msvcr80::bytes;
use crate::{hook, mem, win::heap};
use abilities::{DISABLED, FLAGS, LEVEL, TYPE, UNIT, WORKS, agent, id_of, method, is, type_record, with_word};
use jass_vm::vm::saved;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

/// An ability's: the targets of its level, its type's record.
const TARGETS: u32 = 0x4C;
const RECORD: u32 = 0x54;

/// A type's record: its size, where its data's place is told (what
/// `COLUMN_TEXT` takes), the interface's record, its base's id, how many
/// levels, how many rows, where they are (one's size).
const R_SIZE: u32 = 0x1FC;
const R_ID: u32 = 0x14;
const R_DATA_AT: u32 = 0x18;
const R_UI: u32 = 0x28;
const R_BASE: u32 = 0x30;
const R_LEVELS: u32 = 0x3C;
const R_LEARNED_AT: u32 = 0x40;
const R_SKIP: u32 = 0x44;
/// A row's: the cost, the cooldown, the first of the numbers A to I, the
/// unit's id, the buffs', the effects' ids (room, how many, where).
const L_CAST: u32 = 4;
const L_COST: u32 = 0x10;
const L_COOLDOWN: u32 = 0x14;
const L_DATA: u32 = 0x20;
const L_CODE: u32 = 0x44;
const L_BUFFS: u32 = 0x48;
const L_EFFECTS: u32 = 0x58;
/// The interface's record: as much of it as abilities have.
const UI_SIZE: u32 = 0x240;

/// A column of a type's data as text (thiscall: where the data is; the
/// column's name with the level, the first 1).
const COLUMN_TEXT: u32 = 0x6F26_28E0;
const COLUMN_NUMBER: u32 = 0x6F26_25F0;
/// A row's list of ids given room (thiscall: the list; how many).
const CODES_ROOM: u32 = 0x6F25_A760;

/// An ability's methods: as it's added, a level up, stopped, begun, works
/// not, works; an item's lasting bonus put on, taken off.
const M_ADDED: u32 = 0x80;
const M_LEVEL_UP: u32 = 0x2E4;
const M_BONUS: u32 = 0x324;
const M_NO_BONUS: u32 = 0x328;

/// Where the game gives an ability its type's record anew (thiscall).
const ADDED: u32 = 0x6F05_2B10;
const FOUND: u32 = 0x6F02_E4B0;
const TYPE_CHANGED: u32 = 0x6F03_FF40;

/// The interface's: a button asked for (thiscall: it; the id, the order, 3
/// words, x, y, the icon, 0); the card's button by its id and order.
const BUTTON: u32 = 0x6F2F_4330;
const CARD: u32 = 0x3C8;
const BUTTON_OF: u32 = 0x6F37_2C60;
const BUTTON_X: u32 = 0x59C;
const BUTTON_Y: u32 = 0x5A0;
const BUTTON_ICON: u32 = 0x5C8;

/// The level a hero must have for a skill's next one (thiscall: the hero's
/// skills; which, the level it has): of the skills' table, their ids at
/// +0xF4, their levels at +0x10C, their first level's at +0x124.
const NEXT_AT: u32 = 0x6F20_7B60;
const HERO: u32 = 0x1F0;
const SKILLS: u32 = 0xF4;
const SKILL_LEVELS: u32 = 0x10C;
const SKILL_AT: u32 = 0x124;

/// The interface's lists of models and lightnings: the whole of one is a
/// field; those the game shows the first of at any level (the name, the
/// icon, the texts of learning).
const MODELS: std::ops::RangeInclusive<u32> = 0xB8..=0x100;
const ICON: Place = UiList(0xAC);
const OF_ANY_LEVEL: [u32; 4] = [0xA0, 0xAC, 0x124, 0x148];

/// Where a thing is in an ability's data.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Place {
    /// How many levels: first, the rows are made by it.
    Levels,
    /// A word of the record.
    Word(u32),
    /// Of a level's row: a real, a whole number, the unit's id, a list of ids.
    Real(u32),
    Whole(u32),
    Code,
    Codes(u32),
    /// A column the row has no text of: A is 1.
    Text(u32),
    /// Of the interface's record: a whole number, a real, a text, a list of
    /// them, how many places a model is put to.
    UiWhole(u32),
    UiReal(u32),
    UiText(u32),
    UiList(u32),
    UiCount(u32),
    /// A column the game never reads.
    Unread(&'static str),
    /// A spell's own, by no level: where its object is (UjAPI's: no column).
    Time(u32),
}
use Place::*;

impl Place {
    /// Where in the interface's record it is.
    fn of_ui(self) -> Option<u32> {
        match self {
            UiWhole(at) | UiReal(at) | UiText(at) | UiList(at) | UiCount(at) => Some(at),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
    Number,
    Decimal,
    Flag,
    Words,
}

/// A field, as the metadata has it.
#[derive(Clone, PartialEq, Debug)]
struct Field {
    place: Place,
    kind: Kind,
    /// By the level.
    level: bool,
    /// Rawcodes, a list of rawcodes or of texts.
    codes: bool,
    list: bool,
    /// Of these abilities alone (their bases).
    of: Vec<u32>,
}

#[derive(Clone, PartialEq, Debug)]
enum Value {
    Word(u32),
    Text(Vec<u8>),
    Codes(Vec<u32>),
}

/// What was set of one ability, and its copies.
struct Own {
    /// The type it had: of another one nothing is set.
    id: u32,
    set: BTreeMap<(Place, u32), Value>,
    record: u32,
    ui: u32,
    /// The lists of the copies that are ours (by where they're told), how
    /// many they've room for.
    lists: HashMap<u32, (u32, u32)>,
}

#[derive(Default)]
struct State {
    own: BTreeMap<(u32, u32), Own>,
    by_record: HashMap<u32, (u32, u32)>,
    /// What was set of the types.
    types: BTreeMap<(u32, Place, u32), Value>,
    /// The guest's memory of the copies; the last game's, freed a game later:
    /// something may read it still.
    made: Vec<u32>,
    last: Vec<u32>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static FIELDS: OnceLock<HashMap<u32, Field>> = OnceLock::new();
static HOOKS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());
/// The ability whose method runs that asks the interface's record by its
/// type: the type, its own record.
static ASKING: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];

/// Whose data is meant: an ability's, a type's.
#[derive(Clone, Copy)]
enum Whose {
    One(u32),
    Type(u32),
}

fn state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(STATE.lock().unwrap().get_or_insert_default())
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn copied(from: u32, n: u32, to: u32) {
    let b = unsafe { mem::slice(from, n) }.to_vec();
    unsafe { mem::write(to, &b) };
}

/// The guest's memory till the game after this one.
fn memory(n: u32) -> u32 {
    let at = heap::alloc(n.max(4));
    state(|s| s.made.push(at));
    at
}

// The metadata.

/// The interface's record: where a key of the profile is in it.
fn profile_place(key: &str, index: u32) -> Option<Place> {
    Some(match key {
        "buttonpos" => UiWhole(0x50 + 4 * index),
        "unbuttonpos" => UiWhole(0x58 + 4 * index),
        "researchbuttonpos" => UiWhole(0x60 + 4 * index),
        "missilespeed" => UiReal(0x68),
        "missilearc" => UiReal(0x6C),
        "missilehoming" => UiWhole(0x70),
        "spelldetail" => UiWhole(0x74),
        "buffart" => UiText(0x28),
        "bufftip" => UiList(0x10C),
        "buffubertip" => UiList(0x118),
        "effectsound" => UiText(0x30),
        "effectsoundlooped" => UiText(0x34),
        "unart" => UiText(0x38),
        "researchart" => UiText(0x3C),
        "name" => UiList(0xA0),
        "art" => UiList(0xAC),
        "targetart" => UiList(0xB8),
        "casterart" => UiList(0xC4),
        "effectart" => UiList(0xD0),
        "areaeffectart" => UiList(0xDC),
        "missileart" => UiList(0xE8),
        "specialart" => UiList(0xF4),
        "lightningeffect" => UiList(0x100),
        "researchtip" => UiList(0x124),
        "tip" => UiList(0x130),
        "untip" => UiList(0x13C),
        "researchubertip" => UiList(0x148),
        "ubertip" => UiList(0x154),
        "unubertip" => UiList(0x160),
        "casterattachcount" => UiCount(0x178),
        "targetattachcount" => UiCount(0x1A8),
        _ => return None,
    })
}

fn data_place(column: &str, data: u32, kind: Kind) -> Option<Place> {
    Some(match column {
        "hero" => Unread("hero"),
        "checkdep" => Word(0x38),
        "levels" => Levels,
        "reqlevel" => Word(R_LEARNED_AT),
        "levelskip" => Word(R_SKIP),
        "priority" => Word(0x48),
        "targs" => Whole(0),
        "cast" => Real(4),
        "dur" => Real(8),
        "herodur" => Real(0xC),
        "cost" => Whole(L_COST),
        "cool" => Real(L_COOLDOWN),
        "area" => Real(0x18),
        "rng" => Real(0x1C),
        "data" if (1..=9).contains(&data) && kind == Kind::Words => Text(data),
        "data" if (1..=9).contains(&data) => Real(L_DATA + 4 * (data - 1)),
        "unitid" => Code,
        "buffid" => Codes(L_BUFFS),
        "efctid" => Codes(L_EFFECTS),
        "item" => Unread("item"),
        _ => return None,
    })
}

fn code_of(text: &[u8]) -> Option<u32> {
    text.first_chunk::<4>().filter(|_| text.len() == 4).map(|c| u32::from_be_bytes(*c))
}

/// A list's words, as the game parts them.
fn words(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split(|c| b" ,\t".contains(c)).filter(|w| !w.is_empty())
}

fn fields_of(slk: &str) -> HashMap<u32, Field> {
    let table = slk_rs::Table::new(&slk_rs::parse(slk));
    let column = |name: &str| (1..=table.cols()).find(|c| table.text(1, *c).eq_ignore_ascii_case(name)).unwrap_or(0);
    let [id, field, place, index, repeat, data, kind, of] = ["ID", "field", "slk", "index", "repeat", "data", "type", "useSpecific"].map(column);
    let mut all = HashMap::new();
    for row in 2..=table.rows() {
        let text = |c: u32| table.text(row, c);
        let Some(code) = code_of(text(id).as_bytes()) else { continue };
        let number = |c: u32| text(c).parse::<i32>().unwrap_or(0).max(0) as u32;
        let what = text(kind);
        let codes = matches!(what.as_str(), "unitCode" | "unitList" | "abilCode" | "abilityList" | "heroAbilityList" | "buffCode" | "buffList" | "effectCode" | "effectList" | "upgradeCode" | "itemCode" | "itemList");
        let list = codes && what.ends_with("List") || matches!(what.as_str(), "modelList" | "lightningList");
        let kind = match what.as_str() {
            "real" | "unreal" => Kind::Decimal,
            "bool" => Kind::Flag,
            "string" | "stringList" | "char" | "icon" | "model" | "modelList" | "lightningList" | "soundLabel" | "orderString" | "unitRace" | "attachmentList" => Kind::Words,
            _ if codes => Kind::Words,
            _ => Kind::Number,
        };
        let name = text(field).to_ascii_lowercase();
        let place = match text(place).as_str() {
            "AbilityData" => data_place(&name, number(data), kind),
            "Profile" => profile_place(&name, number(index)),
            _ => None,
        };
        let Some(place) = place else { continue };
        let of = text(of).split(',').filter_map(|c| code_of(c.trim().as_bytes())).collect();
        all.insert(code, Field { place, kind, level: number(repeat) > 0, codes, list, of });
    }
    all
}

/// A field by its code: an ability's, a buff's, UjAPI's of the numbers A to
/// I whatever they mean (`adfA` ...).
fn field(cpu: &mut dyn Cpu, code: u32) -> Option<&'static Field> {
    if FIELDS.get().is_none() {
        let mut all = HashMap::new();
        for name in [&b"Units\\AbilityMetaData.slk"[..], b"Units\\AbilityBuffMetaData.slk"] {
            let file = crate::win::mss32::read_file(cpu, texts::lasting(name)).unwrap_or_default();
            all.extend(fields_of(&String::from_utf8_lossy(&file)));
        }
        if all.is_empty() {
            log::error!("fields: no Units\\AbilityMetaData.slk");
        }
        for i in 0..9 {
            let place = Real(L_DATA + 4 * i);
            all.insert(DATA_FIELD + i, Field { place, kind: Kind::Decimal, level: true, codes: false, list: false, of: Vec::new() });
        }
        for (code, at) in [(b"acpt", CAST_POINT), (b"acbs", BACKSWING)] {
            all.insert(u32::from_be_bytes(*code), Field { place: Time(at), kind: Kind::Decimal, level: true, codes: false, list: false, of: Vec::new() });
        }
        let _ = FIELDS.set(all);
    }
    FIELDS.get()?.get(&code)
}

/// A spell's objects of its cast point and its backswing: the value at 4.
pub(super) const CAST_POINT: u32 = 0x88;
pub(super) const BACKSWING: u32 = 0x90;
const DATA_FIELD: u32 = u32::from_be_bytes(*b"adfA");

// An ability's data.

/// The record an ability has its data by.
fn record(cpu: &mut dyn Cpu, ability: u32) -> Option<u32> {
    if rd(ability + RECORD) == 0 {
        wr(ability + RECORD, type_record(cpu, rd(ability + TYPE))?);
    }
    Some(rd(ability + RECORD)).filter(|r| rd(r + abilities::T_IS) != 0)
}

fn row(record: u32, level: u32) -> Option<u32> {
    (level < rd(record + abilities::T_LEVELS)).then(|| rd(record + abilities::T_DATA) + level * abilities::T_LEVEL)
}

fn ui(cpu: &mut dyn Cpu, record: u32) -> u32 {
    match rd(record + R_UI) {
        0 => hook::call_fast(cpu, texts::ABILITY_UI, rd(record + R_ID), 0, &[]),
        ui => ui,
    }
}

/// The interface's record of an ability with a field set, and its levels.
pub(super) fn record_of(ability: u32) -> Option<texts::Record> {
    state(|s| {
        let o = s.own.get(&id_of(ability)).filter(|o| o.id == rd(ability + TYPE))?;
        Some(texts::Ability { at: o.ui, levels: rd(o.record + R_LEVELS).max(1) })
    })
}

/// The field of a native's first two arguments, its ability (of `T` its
/// type) with it.
fn asked<const T: bool>(c: &mut Call) -> Option<(Whose, u32, &'static Field)> {
    let (whose, id, r) = if T {
        let id = c.arg(0);
        (Whose::Type(id), id, type_record(c.cpu, id)?)
    } else {
        let a = abilities::of_handle(c)?;
        (Whose::One(a), rd(a + TYPE), record(c.cpu, a)?)
    };
    let code = c.arg(1);
    let f = field(c.cpu, code)?;
    (f.of.is_empty() || f.of.contains(&id) || f.of.contains(&rd(r + R_BASE))).then_some((whose, r, f))
}

/// The same of a field that's one for all levels, or with the level, the
/// third argument, of one by levels.
fn asked_at<const T: bool, const LEVELS: bool>(c: &mut Call) -> Option<(Whose, u32, &'static Field, u32)> {
    let (whose, r, f) = asked::<T>(c)?;
    if !LEVELS {
        // (UjAPI has the icon among these.)
        return (!f.level_field() || f.place == ICON).then_some((whose, r, f, 0));
    }
    let level = c.arg(2);
    (f.level_field() && row(r, level).is_some()).then_some((whose, r, f, level))
}

impl Field {
    /// Reforged counts the models, the icon and the texts of learning among
    /// those by the level.
    fn level_field(&self) -> bool {
        self.level || matches!(self.place, UiList(at) if at != 0xA0)
    }
}

fn column_text(cpu: &mut dyn Cpu, record: u32, column: u32, level: u32) -> Vec<u8> {
    let name = [b"Data", &[b'A' + column as u8 - 1][..], (level + 1).to_string().as_bytes(), &[0]].concat();
    let at = heap::alloc(name.len() as u32);
    unsafe { mem::write(at, &name) };
    let text = hook::call_fast(cpu, COLUMN_TEXT, record + R_DATA_AT, 0, &[at]);
    let text = if text == 0 { Vec::new() } else { bytes(text).to_vec() };
    heap::free(at);
    // (An empty cell of the tables.)
    if matches!(&text[..], b"-" | b" - " | b"_") { Vec::new() } else { text }
}

fn codes_text(codes: &[u32]) -> Vec<u8> {
    codes.iter().filter(|c| **c != 0).map(|c| c.to_be_bytes().to_vec()).collect::<Vec<_>>().join(&b","[..])
}

/// A list of the interface's record.
fn ui_list(at: u32) -> Vec<Vec<u8>> {
    let (n, list) = (rd(at + 4), rd(at + 8));
    (0..if list == 0 { 0 } else { n }).map(|i| rd(list + 4 * i)).map(|t| if t == 0 { Vec::new() } else { bytes(t).to_vec() }).collect()
}

/// A level's of a list: of fewer the last, as the game shows.
fn at_level<T: Clone>(list: &[T], level: u32) -> Option<T> {
    list.get((level as usize).min(list.len().wrapping_sub(1))).cloned()
}

fn get(cpu: &mut dyn Cpu, whose: Whose, r: u32, f: &Field, level: u32) -> Option<Value> {
    let row = row(r, level);
    let one = if let Whose::One(a) = whose { a } else { 0 };
    Some(match f.place {
        Levels => Value::Word(rd(r + R_LEVELS)),
        Word(at) => Value::Word(rd(r + at)),
        Real(L_COOLDOWN) if one != 0 => Value::Word(abilities::cooldown_at(cpu, one, level)),
        Real(at) => Value::Word(rd(row? + at)),
        Whole(L_COST) if one != 0 => Value::Word(hook::call_fast(cpu, abilities::COST_OF, one, 0, &[level])),
        Whole(at) => Value::Word(rd(row? + at)),
        Code => Value::Codes(vec![rd(row? + L_CODE)]),
        Codes(at) => {
            let (n, list) = (rd(row? + at + 4), rd(row? + at + 8));
            Value::Codes((0..if list == 0 { 0 } else { n }).map(|i| rd(list + 4 * i)).collect())
        }
        Text(column) => Value::Text(column_text(cpu, r, column, level)),
        UiWhole(at) | UiReal(at) => Value::Word(rd(ui(cpu, r) + at)),
        UiText(at) => {
            let t = Some(rd(ui(cpu, r) + at)).filter(|t| *t != 0 && *t != texts::NO_ICON);
            Value::Text(t.map_or(Vec::new(), |t| bytes(t).to_vec()))
        }
        UiList(at) => {
            let all = ui_list(ui(cpu, r) + at);
            if f.list { Value::Text(all.join(&b","[..])) } else { Value::Text(at_level(&all, level).unwrap_or_default()) }
        }
        UiCount(at) => Value::Word(rd(ui(cpu, r) + at + 4)),
        Time(at) => Value::Word(if one != 0 && is(cpu, one, abilities::A_SPELL) { rd(one + at + 4) } else { 0 }),
        Unread(column) => {
            let name = texts::lasting(column.as_bytes());
            Value::Word(hook::call_fast(cpu, COLUMN_NUMBER, r + R_DATA_AT, 0, &[name]))
        }
    })
}

/// A list's parts: rawcodes, texts.
fn parts(f: &Field, v: Value) -> Vec<Vec<u8>> {
    match v {
        Value::Codes(c) => c.into_iter().filter(|c| *c != 0).map(|c| c.to_be_bytes().to_vec()).collect(),
        Value::Text(t) if f.list && f.codes => words(&t).map(|w| w.to_vec()).collect(),
        Value::Text(t) if f.list && !t.is_empty() => t.split(|c| *c == b',').map(|w| w.to_vec()).collect(),
        Value::Text(t) if !t.is_empty() => vec![t],
        _ => Vec::new(),
    }
}

// A value set.

/// An ability's own copies, made if there are none.
fn copies(cpu: &mut dyn Cpu, a: u32) -> Option<()> {
    let (id, kind) = (id_of(a), rd(a + TYPE));
    if state(|s| s.own.get(&id).is_some_and(|o| o.id == kind)) {
        return Some(());
    }
    let own = made(cpu, kind, BTreeMap::new())?;
    keep(a, own);
    Some(())
}

fn keep(a: u32, own: Own) {
    let id = id_of(a);
    wr(a + RECORD, own.record);
    state(|s| {
        s.by_record.insert(own.record, id);
        if let Some(was) = s.own.insert(id, own) {
            s.by_record.remove(&was.record);
        }
    });
    switch(true);
    // Its places on the card, its hint of turning off.
    texts::switch(true);
}

/// Copies of a type's records with what's set.
fn made(cpu: &mut dyn Cpu, id: u32, set: BTreeMap<(Place, u32), Value>) -> Option<Own> {
    let of = type_record(cpu, id)?;
    let of_ui = ui(cpu, of);
    let record = memory(R_SIZE);
    copied(of, R_SIZE, record);
    let mut o = Own { id, set, record, ui: memory(UI_SIZE), lists: HashMap::new() };
    wr(record + R_UI, o.ui);
    copied(of_ui, UI_SIZE, o.ui);
    let levels = match o.set.get(&(Levels, 0)) {
        Some(Value::Word(n)) => *n,
        _ => rd(of + R_LEVELS),
    };
    rows(&mut o, of, levels);
    for ((place, level), v) in o.set.clone() {
        put(cpu, &mut o, place, level, &v);
    }
    Some(o)
}

/// The rows of a copy: the ones over the type's as its last.
fn rows(o: &mut Own, from: u32, levels: u32) {
    let (had, at) = (rd(from + abilities::T_LEVELS), rd(from + abilities::T_DATA));
    let n = had.max(levels);
    let to = memory(n * abilities::T_LEVEL);
    for i in 0..if had == 0 { 0 } else { n } {
        copied(at + i.min(had - 1) * abilities::T_LEVEL, abilities::T_LEVEL, to + i * abilities::T_LEVEL);
    }
    wr(o.record + abilities::T_DATA, to);
    wr(o.record + abilities::T_LEVELS, if had == 0 { 0 } else { n });
    wr(o.record + R_LEVELS, levels);
    o.lists.clear();
}

/// A list of a copy with room for `n` words, ours, what was in it kept (of
/// fewer the last one's).
fn list(o: &mut Own, at: u32, n: u32, size: u32) -> u32 {
    let (had, was) = (rd(at + 4), rd(at + 8));
    let had = if was == 0 { 0 } else { had };
    let now = match o.lists.get(&at) {
        Some((ours, room)) if *room >= n => *ours,
        _ => {
            let new = memory(n * size);
            unsafe { mem::write(new, &vec![0u8; (n * size) as usize]) };
            for i in 0..if had == 0 { 0 } else { n } {
                copied(was + i.min(had - 1) * size, size, new + i * size);
            }
            o.lists.insert(at, (new, n));
            new
        }
    };
    wr(at, n);
    wr(at + 4, n);
    wr(at + 8, now);
    now
}

/// A value written to the copies.
fn put(cpu: &mut dyn Cpu, o: &mut Own, place: Place, level: u32, v: &Value) {
    let row = row(o.record, level);
    match (place, v) {
        (Word(at), Value::Word(v)) => wr(o.record + at, *v),
        (Real(at) | Whole(at), Value::Word(v)) => {
            if let Some(row) = row {
                wr(row + at, *v);
            }
        }
        (Code, Value::Codes(c)) => {
            if let Some(row) = row {
                wr(row + L_CODE, c.first().copied().unwrap_or(0));
            }
        }
        (Codes(at), Value::Codes(c)) => {
            if let Some(row) = row {
                let to = list(o, row + at, c.len() as u32, 4);
                c.iter().enumerate().for_each(|(i, c)| wr(to + 4 * i as u32, *c));
            }
        }
        (UiWhole(at) | UiReal(at), Value::Word(v)) => wr(o.ui + at, *v),
        (UiText(at), Value::Text(t)) => wr(o.ui + at, texts::lasting(t)),
        (UiList(at), Value::Text(t)) => {
            let (had, levels) = (rd(o.ui + at + 4), rd(o.record + R_LEVELS));
            if MODELS.contains(&at) {
                let all: Vec<&[u8]> = if t.is_empty() { Vec::new() } else { t.split(|c| *c == b',').collect() };
                let to = list(o, o.ui + at, all.len() as u32, 4);
                all.iter().enumerate().for_each(|(i, t)| wr(to + 4 * i as u32, texts::lasting(t)));
                return;
            }
            // The marks of a longer text are worked out as it's read.
            let t = if (0x148..=0x160).contains(&at) { texts::worked_out(cpu, t) } else { t.clone() };
            let n = had.max(levels).max(1);
            let to = list(o, o.ui + at, n, 4);
            for i in if OF_ANY_LEVEL.contains(&at) { 0..n } else { level..level + 1 } {
                wr(to + 4 * i, texts::lasting(&t));
            }
        }
        (UiCount(at), Value::Word(n)) => {
            list(o, o.ui + at, *n, 12);
        }
        _ => {}
    }
}

/// What a class keeps of its data, taken once: what has to be done as a
/// field of its level changes. The classes are told by their methods.
#[derive(Default)]
struct Taken {
    /// Nothing can: the field is read before the script has the ability.
    never: bool,
    stopped: bool,
    works: bool,
    bonus: bool,
    defends: bool,
    /// An item's bonus as it was.
    was: [u32; 4],
}

/// The level up of Defend (its speeds changed by the level's), of the Engineering
/// Upgrade (the hero's abilities changed for others).
const UP_DEFEND: u32 = 0x6F09_8980;
const UP_ENGINEER: u32 = 0x6F18_2910;
const UP_BOOK: u32 = 0x6F1E_FDD0;
const UP_BONUS: u32 = 0x6F0E_5780;
const UP: u32 = 0x6F04_1700;
/// Defend's off and on (thiscall), the flag that it's on.
const DEFEND_OFF: u32 = 0x6F08_91E0;
const DEFEND_ON: u32 = 0x6F08_9100;
const ON: u32 = 0x80;
/// As it's added, of: a bonus of every item (life, mana, sight, attributes), one that lasts
/// (regeneration), another shape, an orb, a ward that lives for a time.
const ADD_ATTRIBUTES: u32 = 0x6F0E_57E0;
const ADD_SIGHT: u32 = 0x6F0D_DEF0;
const ADD_LIFE: u32 = 0x6F0D_DF70;
const ADD_MANA: u32 = 0x6F0D_DFF0;
const ADD_LASTING: u32 = 0x6F0D_E0A0;
const ADD_SHAPE: u32 = 0x6F10_C5D0;
const ADD_ORB: u32 = 0x6F0F_D580;
const ADD_WARD: u32 = 0x6F17_7140;
const ADD_REPAIR: u32 = 0x6F06_2D50;
const ADD_DEVOTED: u32 = 0x6F06_0B80;
const ADD_EAT: u32 = 0x6F08_B080;
const ADD_FAERIE: u32 = 0x6F08_DE70;
const ADD_FLARE: u32 = 0x6F09_DED0;
const ADD_OWL: u32 = 0x6F1E_7360;
/// Channel's: its order, found by its text (thiscall: what's at ORDERS) as it's added.
const ADD_CHANNEL: u32 = 0x6F1A_C760;
const ORDER: u32 = 0x124;
const ORDER_OF: u32 = 0x6F3A_8DF0;
const ORDERS: u32 = 0x6FAB_65F4;
const NO_ORDER: u32 = 0xD0278;
/// An armour's, and it put on, taken off (thiscall: a flag tells whether
/// it is).
const ADD_ARMOUR: u32 = 0x6F0F_ACA0;
const ARMOUR_ON: u32 = 0x6F0F_4340;
const ARMOUR_OFF: u32 = 0x6F0F_4390;
/// A bonus's value (its own object: set by its first method), the rest of
/// the attributes'.
const BONUS: u32 = 0x88;
const ATTRIBUTES: u32 = 0x8C;
/// A unit's (thiscall): life, mana added (a real, 1), sight (a real); a
/// hero's agility, intelligence, strength (a number, 0), as A, B, C are.
const ADD_MOST_LIFE: u32 = 0x6F2A_C450;
const ADD_MOST_MANA: u32 = 0x6F27_8F50;
const ADD_SEEN: u32 = 0x6F27_A4E0;
const ADD_HERO: [u32; 3] = [0x6F20_A1E0, 0x6F20_A260, 0x6F20_A160];
/// Another shape's types told (thiscall: where the two are written), kept
/// (the two).
const SHAPES: u32 = 0x6F0E_4300;
const KEEP_SHAPES: u32 = 0x6F0F_1B10;

/// Begun with its range, its time in hand: detection, neutral buildings,
/// permanent invisibility and ghosts, a moon well's.
const BEGUN: [u32; 6] = [0x6F05_5050, 0x6F03_3510, 0x6F08_BEE0, 0x6F12_4070, 0x6F12_4120, 0x6F12_5960];
/// Working with its range in hand: those cast by themselves.
const WORKING: [u32; 11] = [0x6F14_6B10, 0x6F14_6BF0, 0x6F14_72F0, 0x6F14_73C0, 0x6F14_7520, 0x6F14_7610, 0x6F14_7710, 0x6F14_77E0, 0x6F14_78D0, 0x6F14_8A10, 0x6F14_8AE0];

fn unit_of(cpu: &mut dyn Cpu, a: u32) -> u32 {
    match rd(a + UNIT) {
        0 => hook::call_fast(cpu, abilities::UNIT_FOUND, a, 0, &[]),
        u => u,
    }
}

/// Before a field of the ability's level is changed.
fn before(cpu: &mut dyn Cpu, a: u32, place: Place) -> Taken {
    let vt = rd(a);
    let [added, begun, working, up] = [M_ADDED, abilities::M_BEGIN, abilities::M_WORKS, M_LEVEL_UP].map(|m| rd(vt + m));
    let mut t = Taken { never: (added, place) == (ADD_ORB, Real(L_DATA + 16)) || (added, place) == (ADD_WARD, Real(8)), ..Default::default() };
    if t.never {
        return t;
    }
    if WORKING.contains(&working) && rd(a + FLAGS) & WORKS != 0 {
        t.works = true;
        method(cpu, a, abilities::M_WORKS_NOT, &[]);
    }
    if BEGUN.contains(&begun) && rd(a + DISABLED) as i32 <= 0 {
        t.stopped = true;
        method(cpu, a, abilities::M_STOP, &[]);
    }
    if added == ADD_LASTING {
        t.bonus = true;
        method(cpu, a, M_NO_BONUS, &[]);
    }
    if up == UP_DEFEND && rd(a + FLAGS) & ON != 0 {
        t.defends = true;
        hook::call_fast(cpu, DEFEND_OFF, a, 0, &[]);
    }
    if up == UP_BONUS {
        t.was = [0, 1, 2, 3].map(|i| rd(a + BONUS + 4 * i));
    }
    t
}

/// The number a real of the row is.
fn whole(at: u32) -> u32 {
    f32::from_bits(rd(at)) as i32 as u32
}

fn flag(a: u32, flag: u32, on: bool) {
    let was = rd(a + FLAGS);
    wr(a + FLAGS, if on { was | flag } else { was & !flag });
}

/// A synced value of an ability's own object at `at` set.
fn put_real(cpu: &mut dyn Cpu, at: u32, from: u32) {
    let v = rd(from);
    with_word(v, |p| hook::call_fast(cpu, rd(rd(at)), at, 0, &[p, 1]));
}

/// After it: what was taken of the old value taken anew.
fn after(cpu: &mut dyn Cpu, a: u32, place: Place, t: &Taken) {
    let (added, up) = (rd(rd(a) + M_ADDED), rd(rd(a) + M_LEVEL_UP));
    let level = rd(a + LEVEL);
    let Some(row) = record(cpu, a).and_then(|r| row(r, level)) else { return };
    let data = |i: u32| row + L_DATA + 4 * i;
    wr(a + LEVEL, level.wrapping_sub(1));
    if up == UP_DEFEND || up == UP_ENGINEER || up == UP_BOOK && !matches!(place, Real(_) | Text(_)) {
        hook::call_fast(cpu, UP, a, 0, &[]);
    } else {
        method(cpu, a, M_LEVEL_UP, &[]);
    }
    wr(a + LEVEL, level);
    if up == UP_BONUS {
        bonus(cpu, a, added, t, row);
    }
    if t.defends {
        hook::call_fast(cpu, DEFEND_ON, a, 0, &[]);
    }
    match added {
        ADD_REPAIR => flag(a, 0x40_0000, f32::from_bits(rd(data(2))) != 0.0),
        ADD_DEVOTED if place == Real(L_DATA + 4) => put_real(cpu, a + 0x90, data(1)),
        ADD_EAT if place == Real(L_DATA) => put_real(cpu, a + BONUS, data(0)),
        ADD_FAERIE | ADD_FLARE if place == Real(L_DATA + 4) => put_real(cpu, a + BONUS, data(1)),
        ADD_FLARE if place == Real(L_DATA + 8) => charges(a, whole(data(2))),
        ADD_OWL if place == Real(L_DATA + 12) => charges(a, whole(data(3))),
        ADD_CHANNEL if place == Text(6) => {
            let Some(r) = record(cpu, a) else { return };
            let text = texts::lasting(&column_text(cpu, r, 6, level));
            let order = hook::call_fast(cpu, ORDER_OF, rd(ORDERS), 0, &[text]);
            wr(a + ORDER, if order == u32::MAX { NO_ORDER } else { order });
        }
        ADD_SHAPE => {
            let flags = whole(data(1));
            for (of, f) in [(1, 0x20_0000), (2, 0x40_0000), (4, 0x80_0000), (8, 0x200_0000), (16, 0x400_0000)] {
                flag(a, f, flags & of != 0);
            }
            if matches!(place, Code | Text(_)) {
                let at = heap::alloc(8);
                hook::call_fast(cpu, SHAPES, a, 0, &[at, at + 4]);
                let (one, other) = (rd(at), rd(at + 4));
                hook::call_fast(cpu, KEEP_SHAPES, a, 0, &[one, other]);
                heap::free(at);
            }
        }
        _ => {}
    }
    if t.bonus {
        method(cpu, a, M_BONUS, &[]);
    }
    if t.stopped {
        method(cpu, a, abilities::M_BEGIN, &[]);
    }
    if t.works {
        method(cpu, a, abilities::M_WORKS, &[]);
    }
}

/// How many times it may be cast still, 0 without end.
fn charges(a: u32, n: u32) {
    wr(a + 0x124, n);
    flag(a, 0x8_0000, n == 0);
}

/// An item's bonus: its class's level up only writes the number down.
fn bonus(cpu: &mut dyn Cpu, a: u32, added: u32, t: &Taken, row: u32) {
    let unit = unit_of(cpu, a);
    if unit == 0 {
        return;
    }
    if added == ADD_ATTRIBUTES {
        let hero = rd(unit + HERO);
        for (i, add) in ADD_HERO.into_iter().enumerate() {
            let at = ATTRIBUTES + 4 * i as u32;
            let now = whole(row + L_DATA + 4 * i as u32);
            let more = now.wrapping_sub(rd(a + at));
            wr(a + at, now);
            if hero != 0 && more != 0 {
                hook::call_fast(cpu, add, hero, 0, &[more, 0]);
            }
        }
        return;
    }
    let more = f32::from_bits(rd(a + BONUS)) - f32::from_bits(t.was[0]);
    let (add, args) = match added {
        ADD_LIFE => (ADD_MOST_LIFE, &[1][..]),
        ADD_MANA => (ADD_MOST_MANA, &[1][..]),
        ADD_SIGHT => (ADD_SEEN, &[][..]),
        _ => return,
    };
    if more != 0.0 {
        with_word(more.to_bits(), |p| hook::call_fast(cpu, add, unit, 0, &[&[p], args].concat()));
    }
}

/// What an ability adds to its unit taken off it, or put on again; whether
/// it's one of those (of the others: it works no more). Its number is none
/// meanwhile: what the game takes off as it's gone.
pub(super) fn bonus_off(cpu: &mut dyn Cpu, a: u32, yes: bool) -> bool {
    let added = rd(rd(a) + M_ADDED);
    match added {
        ADD_ARMOUR => drop(hook::call_fast(cpu, if yes { ARMOUR_OFF } else { ARMOUR_ON }, a, 0, &[])),
        ADD_LASTING => drop(method(cpu, a, if yes { M_NO_BONUS } else { M_BONUS }, &[])),
        ADD_ATTRIBUTES | ADD_LIFE | ADD_MANA | ADD_SIGHT => {
            let (unit, level) = (unit_of(cpu, a), rd(a + LEVEL));
            let Some(row) = record(cpu, a).and_then(|r| row(r, level)) else { return true };
            if unit == 0 {
                return true;
            }
            if added == ADD_ATTRIBUTES {
                let hero = rd(unit + HERO);
                for (i, add) in ADD_HERO.into_iter().enumerate() {
                    let (at, i) = (a + ATTRIBUTES + 4 * i as u32, i as u32);
                    let now = if yes { 0 } else { whole(row + L_DATA + 4 * i) };
                    let more = now.wrapping_sub(rd(at));
                    wr(at, now);
                    if hero != 0 && more != 0 {
                        hook::call_fast(cpu, add, hero, 0, &[more, 0]);
                    }
                }
                return true;
            }
            let was = [rd(a + BONUS), 0, 0, 0];
            with_word(if yes { 0 } else { rd(row + L_DATA) }, |p| put_real(cpu, a + BONUS, p));
            bonus(cpu, a, added, &Taken { was, ..Default::default() }, row);
        }
        _ => return false,
    }
    true
}

/// A field set: whether it could be.
fn change(cpu: &mut dyn Cpu, a: u32, f: &Field, level: u32, v: Value) -> bool {
    let level = match f.place {
        UiList(at) if MODELS.contains(&at) || OF_ANY_LEVEL.contains(&at) => 0,
        _ if f.level_field() => level,
        _ => 0,
    };
    match (f.place, &v) {
        (Unread(_), _) => return false,
        (Time(at), Value::Word(v)) => {
            let spell = is(cpu, a, abilities::A_SPELL);
            if spell {
                super::ability_ways::set_time_of(cpu, a, at, f32::from_bits(*v));
            }
            return spell;
        }
        (Whole(L_COST), Value::Word(v)) => {
            abilities::set_cost(cpu, a, level, *v);
            return true;
        }
        (Real(L_COOLDOWN), Value::Word(v)) => {
            abilities::set_cooldown(a, level, f32::from_bits(*v));
            return true;
        }
        (Levels, Value::Word(n)) if !(rd(a + LEVEL) + 1..=100).contains(n) => return false,
        (UiCount(_), Value::Word(n)) if *n > 6 => return false,
        _ => {}
    }
    let look = matches!(f.place, UiWhole(_) | UiReal(_) | UiText(_) | UiList(_) | UiCount(_));
    let now = !look && f.level && level == rd(a + LEVEL);
    if copies(cpu, a).is_none() {
        return false;
    }
    let taken = if now { before(cpu, a, f.place) } else { Taken::default() };
    if taken.never {
        return false;
    }
    let id = id_of(a);
    let Some(mut o) = state(|s| s.own.remove(&id)) else { return false };
    if let (Levels, Value::Word(n)) = (f.place, &v) {
        let from = o.record;
        o.set.insert((Levels, 0), v.clone());
        rows(&mut o, from, *n);
        // (The lists of the rows and of the interface are ours still.)
        for ((place, level), v) in o.set.clone() {
            put(cpu, &mut o, place, level, &v);
        }
        skill_levels(cpu, a, *n);
    } else {
        put(cpu, &mut o, f.place, level, &v);
        o.set.insert((f.place, level), v);
    }
    state(|s| s.own.insert(id, o));
    if now {
        after(cpu, a, f.place, &taken);
    }
    hook::call_fast(cpu, abilities::SHOW_BUTTON, a, 0, &[]);
    if look {
        texts::show_again(cpu, texts::Tip);
    }
    true
}

/// A field of a type set, in its own record: whether it could be. (How many
/// levels it has, how many places a model is put to can't.)
fn change_type(cpu: &mut dyn Cpu, id: u32, f: &Field, level: u32, v: Value) -> bool {
    let any = matches!(f.place, UiList(at) if MODELS.contains(&at) || OF_ANY_LEVEL.contains(&at));
    let level = if any || !f.level_field() { 0 } else { level };
    if !put_type(cpu, id, f.place, level, &v) {
        return false;
    }
    // (Its texts, icons, places are kept with the natives of them.)
    if texts::what_of(f.place.of_ui()).is_none() {
        state(|s| s.types.insert((id, f.place, level), v));
    }
    true
}

fn put_type(cpu: &mut dyn Cpu, id: u32, place: Place, level: u32, v: &Value) -> bool {
    if let Time(_) = place {
        return false;
    }
    if let Some(what) = texts::what_of(place.of_ui()) {
        return texts::set_type(cpu, id, what, level, if let Value::Text(t) = v { texts::Value::Text(t.clone()) } else { texts::Value::Number(if let Value::Word(n) = v { *n } else { 0 }) });
    }
    let look = place.of_ui().is_some();
    let r = type_record(cpu, id);
    let row = r.and_then(|r| row(r, level));
    // A buff has no data, a look alone.
    let at = if look { hook::call_fast(cpu, texts::ABILITY_UI, id, 0, &[]) } else { r.unwrap_or(0) };
    if at == 0 {
        return false;
    }
    match (place, v) {
        (Word(to), Value::Word(v)) => wr(at + to, *v),
        (Real(to) | Whole(to), Value::Word(v)) => {
            let Some(row) = row else { return false };
            let v = if to == L_COOLDOWN { f32::from_bits(*v).max(0.0).to_bits() } else { *v };
            wr(row + to, v);
        }
        (Code, Value::Codes(c)) => {
            let Some(row) = row else { return false };
            wr(row + L_CODE, c.first().copied().unwrap_or(0));
        }
        (Codes(to), Value::Codes(c)) => {
            let Some(row) = row else { return false };
            let (list, n) = (row + to, c.len() as u32);
            if n > rd(list) {
                hook::call_fast(cpu, CODES_ROOM, list, 0, &[n]);
            }
            wr(list + 4, n);
            c.iter().enumerate().for_each(|(i, c)| wr(rd(list + 8) + 4 * i as u32, *c));
        }
        // (Asked of the table each time: `on_column_text`.)
        (Text(_), Value::Text(_)) if row.is_some() => switch(true),
        (UiWhole(to) | UiReal(to), Value::Word(v)) => wr(at + to, *v),
        (UiText(to), Value::Text(t)) => wr(at + to, texts::lasting(t)),
        (UiList(to), Value::Text(t)) => {
            let all: Vec<&[u8]> = if !MODELS.contains(&to) { vec![t] } else if t.is_empty() { Vec::new() } else { t.split(|c| *c == b',').collect() };
            texts::put_list(cpu, at + to, &all);
        }
        _ => return false,
    }
    if look {
        texts::show_again(cpu, texts::Tip);
        type_changed(cpu, id);
    }
    true
}

/// The levels a hero may learn of a skill: the hero's own number of them.
fn skill_levels(cpu: &mut dyn Cpu, a: u32, n: u32) {
    let unit = unit_of(cpu, a);
    let hero = if unit == 0 { 0 } else { rd(unit + HERO) };
    for i in 0..if hero == 0 { 0 } else { 5 } {
        if rd(hero + SKILLS + 4 * i) == rd(a + TYPE) {
            wr(hero + SKILL_LEVELS + 4 * i, n);
        }
    }
}

// The natives.

fn number(f: &Field, v: Value, at: usize) -> Option<u32> {
    match (f.kind, f.place, v) {
        (Kind::Decimal, ..) => None,
        (_, Real(_) | UiReal(_), Value::Word(v)) if at == 0 => Some(f32::from_bits(v) as i32 as u32),
        (_, _, Value::Word(v)) if at == 0 => Some(v),
        (_, _, v @ (Value::Codes(_) | Value::Text(_))) if f.codes => parts(f, v).get(at).and_then(|w| code_of(w)),
        _ => None,
    }
}

fn decimal(f: &Field, v: Value) -> Option<u32> {
    match v {
        Value::Word(v) if f.kind == Kind::Decimal => Some(v),
        _ => None,
    }
}

fn truth(f: &Field, v: Value) -> Option<bool> {
    match v {
        Value::Word(v) if f.kind == Kind::Flag => Some(if matches!(f.place, Real(_)) { f32::from_bits(v) != 0.0 } else { v != 0 }),
        _ => None,
    }
}

fn text(f: &Field, v: Value) -> Option<Vec<u8>> {
    match v {
        Value::Text(t) => Some(t),
        Value::Codes(c) if f.kind == Kind::Words => Some(codes_text(&c)),
        _ => None,
    }
}

/// A whole number, a truth as the field keeps it.
fn from_number(f: &Field, v: u32) -> Option<Value> {
    Some(match f.place {
        _ if f.kind == Kind::Decimal => return None,
        Real(_) | UiReal(_) => Value::Word((v as i32 as f32).to_bits()),
        Code | Codes(_) => Value::Codes(if v == 0 { Vec::new() } else { vec![v] }),
        Text(_) if f.codes => Value::Text(codes_text(&[v])),
        Text(_) | UiText(_) | UiList(_) => return None,
        _ => Value::Word(v),
    })
}

fn from_decimal(f: &Field, v: u32) -> Option<Value> {
    (f.kind == Kind::Decimal && !f32::from_bits(v).is_nan()).then_some(Value::Word(v))
}

fn from_text(f: &Field, t: Vec<u8>) -> Option<Value> {
    match f.place {
        Code | Codes(_) => Some(Value::Codes(words(&t).filter_map(code_of).collect())),
        Text(_) | UiText(_) | UiList(_) => Some(Value::Text(t)),
        _ => None,
    }
}

pub(super) fn argument(c: &mut Call, n: u32) -> Vec<u8> {
    const STRING_TEXT: u32 = 0x6F3B_AA40;
    let id = c.arg(n);
    let at = c.cpu.call(STRING_TEXT, &[id]);
    if at == 0 { Vec::new() } else { bytes(at).to_vec() }
}

pub(super) fn give(c: &mut Call, text: Option<Vec<u8>>) -> u64 {
    const STRING_OF: u32 = 0x6F3B_AA20;
    let text = [&text.unwrap_or_default()[..], &[0]].concat();
    let at = heap::alloc(text.len() as u32);
    unsafe { mem::write(at, &text) };
    let id = hook::call_fast(c.cpu, STRING_OF, at, 0, &[]);
    heap::free(at);
    id as u64
}

/// The value a getter asks for.
fn value<const T: bool, const L: bool>(c: &mut Call) -> Option<(&'static Field, Value)> {
    let (whose, r, f, level) = asked_at::<T, L>(c)?;
    Some((f, get(c.cpu, whose, r, f, level)?))
}

fn put_to(cpu: &mut dyn Cpu, whose: Whose, f: &Field, level: u32, v: Value) -> u64 {
    match whose {
        Whose::One(a) => change(cpu, a, f, level, v) as u64,
        Whose::Type(id) => change_type(cpu, id, f, level, v) as u64,
    }
}

fn set<const T: bool, const L: bool>(c: &mut Call, v: impl FnOnce(&Field, &mut Call) -> Option<Value>) -> u64 {
    let Some((whose, _, f, level)) = asked_at::<T, L>(c) else { return 0 };
    let Some(v) = v(f, c) else { return 0 };
    put_to(c.cpu, whose, f, level, v)
}

fn get_number<const T: bool, const L: bool>(c: &mut Call) -> u64 {
    value::<T, L>(c).and_then(|(f, v)| number(f, v, 0)).unwrap_or(0) as u64
}

fn get_decimal<const T: bool, const L: bool>(c: &mut Call) -> u64 {
    value::<T, L>(c).and_then(|(f, v)| decimal(f, v)).unwrap_or(0) as u64
}

fn get_truth<const T: bool, const L: bool>(c: &mut Call) -> u64 {
    value::<T, L>(c).and_then(|(f, v)| truth(f, v)).unwrap_or(false) as u64
}

fn get_text<const T: bool, const L: bool>(c: &mut Call) -> u64 {
    let t = value::<T, L>(c).and_then(|(f, v)| text(f, v));
    give(c, t)
}

fn set_number<const T: bool, const L: bool>(c: &mut Call) -> u64 {
    set::<T, L>(c, |f, c| from_number(f, c.arg(2 + L as u32)))
}

fn set_decimal<const T: bool, const L: bool>(c: &mut Call) -> u64 {
    set::<T, L>(c, |f, c| from_decimal(f, rd(c.arg(2 + L as u32))))
}

fn set_truth<const T: bool, const L: bool>(c: &mut Call) -> u64 {
    set::<T, L>(c, |f, c| if f.kind == Kind::Flag { from_number(f, (c.arg(2 + L as u32) != 0) as u32) } else { None })
}

fn set_text<const T: bool, const L: bool>(c: &mut Call) -> u64 {
    set::<T, L>(c, |f, c| from_text(f, argument(c, 2 + L as u32)))
}

// The lists: a field that isn't one is a list of the one value.

fn array_number<const T: bool>(c: &mut Call) -> u64 {
    let at = c.arg(3) as usize;
    value::<T, true>(c).and_then(|(f, v)| number(f, v, at)).unwrap_or(0) as u64
}

fn array_decimal<const T: bool>(c: &mut Call) -> u64 {
    if c.arg(3) == 0 { get_decimal::<T, true>(c) } else { 0 }
}

fn array_truth<const T: bool>(c: &mut Call) -> u64 {
    if c.arg(3) == 0 { get_truth::<T, true>(c) } else { 0 }
}

fn array_text<const T: bool>(c: &mut Call) -> u64 {
    let at = c.arg(3) as usize;
    let t = value::<T, true>(c).and_then(|(f, v)| if f.kind == Kind::Words { parts(f, v).into_iter().nth(at) } else { None });
    give(c, t)
}

enum Edit {
    At(usize),
    Add,
    Remove,
}

/// A list changed: one of it set, one more, the first such less.
fn edit<const T: bool>(c: &mut Call, how: Edit, one: impl FnOnce(&Field, &mut Call) -> Option<Vec<u8>>) -> u64 {
    let Some((whose, r, f, level)) = asked_at::<T, true>(c) else { return 0 };
    if f.kind != Kind::Words {
        return 0;
    }
    let Some(one) = one(f, c) else { return 0 };
    let Some(v) = get(c.cpu, whose, r, f, level) else { return 0 };
    let mut all = parts(f, v);
    match how {
        Edit::At(i) if i < all.len() || i == 0 && !f.list => {
            all.resize(all.len().max(1), Vec::new());
            all[i] = one;
        }
        Edit::Add if f.list && !one.is_empty() => all.push(one),
        Edit::Remove if f.list => match all.iter().position(|w| *w == one) {
            Some(i) => drop(all.remove(i)),
            None => return 0,
        },
        _ => return 0,
    }
    let Some(v) = from_text(f, all.join(&b","[..])) else { return 0 };
    put_to(c.cpu, whose, f, level, v)
}

fn code_argument(f: &Field, c: &mut Call, n: u32) -> Option<Vec<u8>> {
    (f.codes && c.arg(n) != 0).then(|| c.arg(n).to_be_bytes().to_vec())
}

fn set_array_number<const T: bool>(c: &mut Call) -> u64 {
    let at = c.arg(3) as usize;
    if at == 0
        && let Some((.., f, _)) = asked_at::<T, true>(c)
        && !f.codes
    {
        return set::<T, true>(c, |f, c| from_number(f, c.arg(4)));
    }
    edit::<T>(c, Edit::At(at), |f, c| code_argument(f, c, 4))
}

fn set_array_decimal<const T: bool>(c: &mut Call) -> u64 {
    if c.arg(3) == 0 { set::<T, true>(c, |f, c| from_decimal(f, rd(c.arg(4)))) } else { 0 }
}

fn set_array_truth<const T: bool>(c: &mut Call) -> u64 {
    if c.arg(3) == 0 { set::<T, true>(c, |f, c| if f.kind == Kind::Flag { from_number(f, (c.arg(4) != 0) as u32) } else { None }) } else { 0 }
}

fn set_array_text<const T: bool>(c: &mut Call) -> u64 {
    let at = c.arg(3) as usize;
    edit::<T>(c, Edit::At(at), |_, c| Some(argument(c, 4)))
}

fn add_number<const T: bool>(c: &mut Call) -> u64 {
    edit::<T>(c, Edit::Add, |f, c| code_argument(f, c, 3))
}

fn add_text<const T: bool>(c: &mut Call) -> u64 {
    edit::<T>(c, Edit::Add, |_, c| Some(argument(c, 3)))
}

fn remove_number<const T: bool>(c: &mut Call) -> u64 {
    edit::<T>(c, Edit::Remove, |f, c| code_argument(f, c, 3))
}

fn remove_text<const T: bool>(c: &mut Call) -> u64 {
    edit::<T>(c, Edit::Remove, |_, c| Some(argument(c, 3)))
}

/// No list of reals, of truths is there.
fn no_list(_: &mut Call) -> u64 {
    0
}

/// The cast time of its level.
fn cast_time(c: &mut Call) -> u64 {
    let Some(a) = abilities::of_handle(c) else { return 0 };
    record(c.cpu, a).and_then(|r| row(r, rd(a + LEVEL))).map_or(0, |r| rd(r + L_CAST)) as u64
}

fn set_cast_time(c: &mut Call) -> u64 {
    let v = rd(c.arg(1));
    if let Some(a) = abilities::of_handle(c)
        && let Some(f) = field(c.cpu, u32::from_be_bytes(*b"acas"))
        && let Some(v) = from_decimal(f, v)
    {
        change(c.cpu, a, f, rd(a + LEVEL), v);
    }
    0
}

/// All that was set of one ability undone; whether there was any.
fn reset_one(c: &mut Call) -> u64 {
    let Some(a) = abilities::of_handle(c) else { return 0 };
    let mut any = abilities::reset(a);
    let (id, kind) = (id_of(a), rd(a + TYPE));
    let set = state(|s| s.own.get(&id).filter(|o| o.id == kind).map(|o| o.set.clone()));
    if let (Some(set), Some(r)) = (set, type_record(c.cpu, kind)) {
        any = true;
        // What its class took of its level's data, taken of the type's.
        let now = rd(a + LEVEL);
        for (place, level) in set.into_keys() {
            if level == now && matches!(place, Real(_) | Whole(_) | Code | Codes(_) | Text(_)) {
                let f = Field { place, kind: Kind::Decimal, level: true, codes: false, list: false, of: Vec::new() };
                if let Some(v) = get(c.cpu, Whose::Type(kind), r, &f, level) {
                    change(c.cpu, a, &f, level, v);
                }
            } else if place == Levels {
                skill_levels(c.cpu, a, rd(r + R_LEVELS));
            }
        }
        state(|s| {
            if let Some(o) = s.own.remove(&id) {
                s.by_record.remove(&o.record);
            }
        });
        wr(a + RECORD, r);
        if let Some(row) = row(r, now) {
            wr(a + TARGETS, rd(row));
        }
        texts::show_again(c.cpu, texts::Tip);
    }
    if any {
        hook::call_fast(c.cpu, abilities::SHOW_BUTTON, a, 0, &[]);
    }
    any as u64
}

// The hooks.

/// A type's texts, icons set (`BlzSetAbilityIcon`): what isn't an ability's
/// own is its type's.
pub(super) fn type_changed(cpu: &mut dyn Cpu, id: u32) {
    let ids: Vec<_> = state(|s| s.own.iter().filter(|(_, o)| o.id == id).map(|(k, _)| *k).collect());
    for k in ids {
        let (Some(of), Some(mut o)) = (type_record(cpu, id), state(|s| s.own.remove(&k))) else { continue };
        let of = ui(cpu, of);
        copied(of, UI_SIZE, o.ui);
        o.lists.retain(|at, _| !(o.ui..o.ui + UI_SIZE).contains(at));
        for ((place, level), v) in o.set.clone() {
            if matches!(place, UiWhole(_) | UiReal(_) | UiText(_) | UiList(_) | UiCount(_)) {
                put(cpu, &mut o, place, level, &v);
            }
        }
        state(|s| s.own.insert(k, o));
    }
}

/// An ability's own record again where the game gave it its type's.
fn again(a: u32) {
    let own = state(|s| s.own.get(&id_of(a)).filter(|o| o.id == rd(a + TYPE)).map(|o| o.record));
    if let Some(r) = own {
        wr(a + RECORD, r);
        if let Some(row) = row(r, rd(a + LEVEL)) {
            wr(a + TARGETS, rd(row));
        }
    }
}

fn arguments(c: &Call, n: u16) -> Vec<u32> {
    (0..n as u32 / 4).map(|i| c.arg(i)).collect()
}

fn on_added(c: &mut Call, h: Hook) -> u32 {
    let (a, edx, args) = (c.ecx, c.edx, arguments(c, h.pop));
    let r = hook::call_fast(c.cpu, h.original, a, edx, &args);
    again(a);
    r
}

fn on_type_changed(c: &mut Call, h: Hook) -> u32 {
    let a = c.ecx;
    let r = on_added(c, h);
    if record_of(a).is_some() {
        hook::call_fast(c.cpu, abilities::SHOW_BUTTON, a, 0, &[]);
    }
    r
}

/// A column's text of a copy: what's set, of a level over the type's the
/// last one's.
fn on_column_text(c: &mut Call, h: Hook) -> u32 {
    let (at, edx, name) = (c.ecx, c.edx, c.arg(0));
    let text = bytes(name);
    let digits = text.iter().rev().take_while(|b| b.is_ascii_digit()).count();
    let (column, level) = text.split_at(text.len() - digits);
    let level: Option<u32> = std::str::from_utf8(level).ok().and_then(|l| l.parse().ok()).filter(|l| *l > 0);
    let place = match column.to_ascii_lowercase().as_slice() {
        [b'd', b'a', b't', b'a', c @ b'a'..=b'i'] => Some(Text((c - b'a') as u32 + 1)),
        b"unitid" => Some(Code),
        b"buffid" => Some(Codes(L_BUFFS)),
        b"efctid" => Some(Codes(L_EFFECTS)),
        _ => None,
    };
    let (Some(place), Some(level)) = (place, level.map(|l| l - 1)) else { return hook::call_fast(c.cpu, h.original, at, edx, &[name]) };
    let own = state(|s| {
        let o = s.own.get(s.by_record.get(&at.wrapping_sub(R_DATA_AT))?)?;
        Some((o.set.get(&(place, level)).cloned(), o.id))
    });
    // What's set of its type: asked of the type's record, or of a copy's.
    let id = own.as_ref().map_or_else(|| rd(at - R_DATA_AT + R_ID), |o| o.1);
    let of_type = state(|s| s.types.get(&(id, place, level)).cloned());
    let of_type = of_type.filter(|_| own.is_some() || type_record(c.cpu, id) == Some(at.wrapping_sub(R_DATA_AT)));
    let last = match (own, of_type) {
        (Some((Some(Value::Text(t)), _)), _) | (_, Some(Value::Text(t))) => return texts::lasting(&t),
        (Some((Some(Value::Codes(codes)), _)), _) | (_, Some(Value::Codes(codes))) => return texts::lasting(&codes_text(&codes)),
        (Some((_, id)), _) => type_record(c.cpu, id).map(|r| rd(r + abilities::T_LEVELS)).filter(|n| *n > 0 && level >= *n),
        _ => None,
    };
    let name = last.map_or(name, |n| texts::lasting(&[column, n.to_string().as_bytes()].concat()));
    hook::call_fast(c.cpu, h.original, at, edx, &[name])
}

/// A button made already is given the icon and the place it's asked with.
fn on_button(c: &mut Call, h: Hook) -> u32 {
    let (ui, edx, args) = (c.ecx, c.edx, arguments(c, h.pop));
    let card = rd(ui + CARD);
    let button = if card == 0 { 0 } else { hook::call_fast(c.cpu, BUTTON_OF, card, 0, &args[..2]) };
    if button != 0 && args[7] != 0 {
        wr(button + BUTTON_X, args[5]);
        wr(button + BUTTON_Y, args[6]);
        let icon = bytes(args[7]);
        let icon = [&icon[..icon.len().min(0x103)], &[0]].concat();
        unsafe { mem::write(button + BUTTON_ICON, &icon) };
    }
    hook::call_fast(c.cpu, h.original, ui, edx, &args)
}

/// The hero's level for a skill's next one by the skill's own fields.
fn on_next_at(c: &mut Call, h: Hook) -> u32 {
    let (hero, edx, i, level) = (c.ecx, c.edx, c.arg(0), c.arg(1));
    let of_type = hook::call_fast(c.cpu, h.original, hero, edx, &[i, level]);
    let unit = unit_of(c.cpu, hero);
    if unit == 0 || i >= 5 {
        return of_type;
    }
    let skill = rd(hero + SKILLS + 4 * i);
    let a = hook::call_fast(c.cpu, abilities::ABILITY, unit, 0, &[skill, 0, 1, 1, 0]);
    let own = if a == 0 { None } else { state(|s| s.own.get(&id_of(a)).map(|o| (o.set.contains_key(&(Word(R_SKIP), 0)), o.set.contains_key(&(Word(R_LEARNED_AT), 0)), o.record))) };
    let Some((skip, first, r)) = own else { return of_type };
    let first_of_type = rd(hero + SKILL_AT + 4 * i);
    let at = if first { rd(r + R_LEARNED_AT) } else { first_of_type };
    let by = if skip && rd(r + R_SKIP) != 0 { rd(r + R_SKIP).wrapping_mul(level) } else { of_type.wrapping_sub(first_of_type) };
    at.wrapping_add(by)
}

/// A method that asks the interface's record by the type: it's given the
/// ability's own.
fn on_asking(c: &mut Call, h: Hook) -> u32 {
    let (a, edx, args) = (c.ecx, c.edx, arguments(c, h.pop));
    let was = [0, 1].map(|i| ASKING[i].load(Ordering::Relaxed));
    let own = if a == 0 { None } else { record_of(a) };
    if let Some(texts::Ability { at, .. }) = own {
        ASKING[0].store(rd(a + TYPE), Ordering::Relaxed);
        ASKING[1].store(at, Ordering::Relaxed);
    }
    let r = hook::call_fast(c.cpu, h.original, a, edx, &args);
    [0, 1].into_iter().for_each(|i| ASKING[i].store(was[i], Ordering::Relaxed));
    r
}

fn on_ui(c: &mut Call, h: Hook) -> u32 {
    let (id, edx) = (c.ecx, c.edx);
    if id != 0 && ASKING[0].load(Ordering::Relaxed) == id {
        return ASKING[1].load(Ordering::Relaxed);
    }
    hook::call_fast(c.cpu, h.original, id, edx, &[])
}

/// A value of the type's row an ability asks by the type it keeps (Cluster
/// Rockets, Healing Spray): its own.
fn on_row(c: &mut Call, h: Hook) -> u32 {
    let (a, edx, args) = (c.ecx, c.edx, arguments(c, h.pop));
    let r = hook::call_fast(c.cpu, h.original, a, edx, &args);
    if let Some(own) = state(|s| s.own.get(&id_of(a)).filter(|o| o.id == args[1]).map(|o| o.record))
        && let Some(row) = row(own, args[2])
    {
        wr(args[0], rd(row + h.offset));
    }
    r
}

/// The functions of `on_row` (thiscall: the ability; where, the type, the
/// level) and what of the row each gives.
const ROWS: &[(u32, u32)] = &[(0x6F16_0FE0, 0x18), (0x6F16_1040, 0x20), (0x6F16_10A0, 0x24), (0x6F16_1100, 0x28), (0x6F16_1160, 0x2C), (0x6F16_11C0, 0x30), (0x6F16_1220, 0x34), (0x6F19_E680, 0x34)];

#[derive(Clone, Copy)]
struct Hook {
    original: u32,
    pop: u16,
    /// What of the row (`on_row`).
    offset: u32,
}

type Around = fn(&mut Call, Hook) -> u32;

/// Off till a field is set.
const AROUND: &[(u32, u16, Around)] = &[
    (ADDED, 8, on_added),
    (FOUND, 0, on_added),
    (TYPE_CHANGED, 4, on_type_changed),
    (COLUMN_TEXT, 4, on_column_text),
    (BUTTON, 0x24, on_button),
    (NEXT_AT, 8, on_next_at),
    (texts::ABILITY_UI, 0, on_ui),
    // Methods that ask by the type: detection, neutral buildings, spirit
    // link, flares and faerie fire, earthquake, moon wells, wards, the
    // flame strike's kind, drain, a lightning attack, locusts, a missile
    // storm, chains, a split, fans of knives, a graveyard, the button of
    // turning off.
    (0x6F03_1B90, 0, on_asking),
    (0x6F03_3390, 8, on_asking),
    (0x6F1F_2CE0, 0, on_asking),
    (0x6F06_9210, 0x20, on_asking),
    (0x6F0C_4230, 0x30, on_asking),
    (0x6F12_57C0, 8, on_asking),
    (0x6F17_1E40, 4, on_asking),
    (0x6F0A_C900, 4, on_asking),
    (0x6F0B_6900, 4, on_asking),
    (0x6F13_4C50, 4, on_asking),
    (0x6F13_50C0, 4, on_asking),
    (0x6F13_CA60, 4, on_asking),
    (0x6F1C_2F50, 0xC, on_asking),
    (0x6F1F_CA60, 0xC, on_asking),
    (0x6F2C_4A40, 4, on_asking),
    (0x6F18_C130, 0, on_asking),
    (0x6F03_2210, 0, on_asking),
];

pub fn install(cpu: &mut dyn Cpu) {
    let all = AROUND.iter().map(|&(at, pop, f)| (at, pop, f, 0));
    let rows = ROWS.iter().map(|&(at, offset)| (at, 12, on_row as Around, offset));
    for (at, pop, f, offset) in all.chain(rows) {
        let original = std::sync::Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| f(c, Hook { original: o.load(Ordering::Relaxed), pop, offset }) as u64);
        match hook::switchable(cpu, at, pop, handler, false) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                HOOKS.lock().unwrap().push(sw);
            }
            Err(e) => log::error!("fields: the hook at {at:#x}: {e}"),
        }
    }
}

fn switch(on: bool) {
    HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    let mut s = STATE.lock().unwrap();
    let Some(s) = s.as_mut() else { return };
    let on = !s.own.is_empty() || !s.types.is_empty();
    s.own.clear();
    s.types.clear();
    s.by_record.clear();
    let now = std::mem::take(&mut s.made);
    for at in std::mem::replace(&mut s.last, now) {
        heap::free(at);
    }
    ASKING.iter().for_each(|a| a.store(0, Ordering::Relaxed));
    if on {
        switch(false);
    }
}

// The save.

fn number_of(p: Place) -> (u32, u32) {
    match p {
        Levels => (0, 0),
        Word(at) => (1, at),
        Real(at) => (2, at),
        Whole(at) => (3, at),
        Code => (4, 0),
        Codes(at) => (5, at),
        Text(n) => (6, n),
        UiWhole(at) => (7, at),
        UiReal(at) => (8, at),
        UiText(at) => (9, at),
        UiList(at) => (10, at),
        UiCount(at) => (11, at),
        Unread(_) | Time(_) => (12, 0),
    }
}

fn place_of(kind: u32, at: u32) -> Option<Place> {
    let within = |size: u32| at < size && at.is_multiple_of(4);
    Some(match kind {
        0 => Levels,
        1 if within(R_SIZE) => Word(at),
        2 if within(abilities::T_LEVEL) => Real(at),
        3 if within(abilities::T_LEVEL) => Whole(at),
        4 => Code,
        5 if at == L_BUFFS || at == L_EFFECTS => Codes(at),
        6 if (1..=9).contains(&at) => Text(at),
        7 if within(UI_SIZE) => UiWhole(at),
        8 if within(UI_SIZE) => UiReal(at),
        9 if within(UI_SIZE) => UiText(at),
        10 if within(UI_SIZE - 8) => UiList(at),
        11 if within(UI_SIZE - 8) => UiCount(at),
        _ => return None,
    })
}

fn save_value(w: &mut Vec<u8>, place: Place, level: u32, v: &Value) {
    let (kind, at) = number_of(place);
    [kind, at, level].into_iter().for_each(|v| saved::u32(w, v));
    let (kind, b) = match v {
        Value::Word(v) => (0, v.to_le_bytes().to_vec()),
        Value::Text(t) => (1, t.clone()),
        Value::Codes(c) => (2, c.iter().flat_map(|c| c.to_le_bytes()).collect()),
    };
    saved::u32(w, kind);
    saved::bytes(w, &b);
}

fn load_value(r: &mut saved::Reader) -> Result<(Place, u32, Value), String> {
    let place = place_of(r.u32()?, r.u32()?).ok_or("an ability's field of an unknown place")?;
    let level = r.u32()?;
    let (what, b) = (r.u32()?, r.bytes()?);
    let words = || b.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let v = match what {
        0 => Value::Word(words().next().ok_or("an ability's field cut")?),
        1 => Value::Text(b.to_vec()),
        _ => Value::Codes(words().collect()),
    };
    Ok((place, level, v))
}

pub fn save(w: &mut Vec<u8>) {
    state(|s| {
        saved::u32(w, s.own.len() as u32);
        for (id, o) in &s.own {
            [id.0, id.1, o.id, o.set.len() as u32].into_iter().for_each(|v| saved::u32(w, v));
            o.set.iter().for_each(|((place, level), v)| save_value(w, *place, *level, v));
        }
    })
}

/// What the game took of the fields is in its own save.
pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    for _ in 0..r.u32()? {
        let (id, kind) = ((r.u32()?, r.u32()?), r.u32()?);
        let mut set = BTreeMap::new();
        for _ in 0..r.u32()? {
            let (place, level, v) = load_value(r)?;
            if level < 10_000 && !matches!((place, &v), (Levels, Value::Word(n)) if *n > 100) {
                set.insert((place, level), v);
            }
        }
        // (One removed before the save.)
        let Some(a) = agent(cpu, id) else { continue };
        let Some(own) = made(cpu, kind, set) else { continue };
        let is = rd(a + TYPE) == kind;
        let was = rd(a + RECORD);
        keep(a, own);
        if !is {
            wr(a + RECORD, was);
        }
    }
    Ok(())
}

/// The types' fields, read before the abilities' own: a copy is of its type
/// as it's set.
pub fn save_types(w: &mut Vec<u8>) {
    state(|s| {
        saved::u32(w, s.types.len() as u32);
        for ((id, place, level), v) in &s.types {
            saved::u32(w, *id);
            save_value(w, *place, *level, v);
        }
    })
}

pub fn load_types(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    for _ in 0..r.u32()? {
        let id = r.u32()?;
        let (place, level, v) = load_value(r)?;
        if level < 10_000 && put_type(cpu, id, place, level, &v) {
            state(|s| s.types.insert((id, place, level), v));
        }
    }
    Ok(())
}

// A buff's (`buffs`).

/// Where in a row of an ability's data a field is that a buff has too, and
/// its kind.
pub(super) fn data_field(cpu: &mut dyn Cpu, code: u32) -> Option<(u32, Kind)> {
    let f = field(cpu, code)?;
    if let Real(at) = f.place { Some((at, f.kind)) } else { None }
}

/// An ability's text of a field at a level.
pub(super) fn text_at(cpu: &mut dyn Cpu, a: u32, code: u32, level: u32) -> Option<Vec<u8>> {
    let r = record(cpu, a)?;
    let f = field(cpu, code)?;
    let v = get(cpu, Whose::One(a), r, f, if f.level_field() { level } else { 0 })?;
    text(f, v)
}

/// What was set of one's fields given to another of its type.
pub(super) fn copy_own(cpu: &mut dyn Cpu, from: u32, to: u32) {
    let kind = rd(from + TYPE);
    let Some(set) = state(|s| s.own.get(&id_of(from)).filter(|o| o.id == kind).map(|o| o.set.clone())) else { return };
    if let Some(own) = made(cpu, kind, set) {
        keep(to, own);
        again(to);
    }
}

/// The first level's row of a type.
pub(super) fn first_row(cpu: &mut dyn Cpu, id: u32) -> Option<u32> {
    type_record(cpu, id).and_then(|r| row(r, 0))
}

/// Where the interface's record of a type has a text of its look: where a
/// pointer to it is.
fn look_at(cpu: &mut dyn Cpu, id: u32, code: u32) -> Option<u32> {
    let ui = Some(hook::call_fast(cpu, texts::ABILITY_UI, id, 0, &[])).filter(|ui| *ui != 0)?;
    match field(cpu, code)?.place {
        UiText(at) => Some(ui + at),
        UiList(at) if rd(ui + at + 4) != 0 => Some(rd(ui + at + 8)),
        _ => None,
    }
}

/// Whether a field is a text of the look.
pub(super) fn is_look(cpu: &mut dyn Cpu, code: u32) -> bool {
    field(cpu, code).is_some_and(|f| matches!(f.place, UiText(_) | UiList(_)))
}

pub(super) fn give_look(c: &mut Call, id: u32) -> u64 {
    let code = c.arg(1);
    let t = look_of(c.cpu, id, code);
    give(c, t)
}

/// A text of a type's look, where it has one.
pub(super) fn look_of(cpu: &mut dyn Cpu, id: u32, code: u32) -> Option<Vec<u8>> {
    look_at(cpu, id, code).map(rd).filter(|t| *t != 0 && *t != texts::NO_ICON).map(|t| bytes(t).to_vec())
}

/// A type's look set by a text, the native's argument `n`.
pub(super) fn set_look(c: &mut Call, id: u32, n: u32) -> bool {
    let (code, t) = (c.arg(1), argument(c, n));
    match field(c.cpu, code) {
        Some(f) if matches!(f.place, UiText(_) | UiList(_)) => change_type(c.cpu, id, f, 0, Value::Text(t)),
        _ => false,
    }
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzGetAbilityBooleanField", signature: "(Hability;Habilitybooleanfield;)B", handler: get_truth::<false, false> },
    Native { name: "BlzGetAbilityIntegerField", signature: "(Hability;Habilityintegerfield;)I", handler: get_number::<false, false> },
    Native { name: "BlzGetAbilityRealField", signature: "(Hability;Habilityrealfield;)R", handler: get_decimal::<false, false> },
    Native { name: "BlzGetAbilityStringField", signature: "(Hability;Habilitystringfield;)S", handler: get_text::<false, false> },
    Native { name: "BlzGetAbilityBooleanLevelField", signature: "(Hability;Habilitybooleanlevelfield;I)B", handler: get_truth::<false, true> },
    Native { name: "BlzGetAbilityIntegerLevelField", signature: "(Hability;Habilityintegerlevelfield;I)I", handler: get_number::<false, true> },
    Native { name: "BlzGetAbilityRealLevelField", signature: "(Hability;Habilityreallevelfield;I)R", handler: get_decimal::<false, true> },
    Native { name: "BlzGetAbilityStringLevelField", signature: "(Hability;Habilitystringlevelfield;I)S", handler: get_text::<false, true> },
    Native { name: "BlzGetAbilityBooleanLevelArrayField", signature: "(Hability;Habilitybooleanlevelarrayfield;II)B", handler: array_truth::<false> },
    Native { name: "BlzGetAbilityIntegerLevelArrayField", signature: "(Hability;Habilityintegerlevelarrayfield;II)I", handler: array_number::<false> },
    Native { name: "BlzGetAbilityRealLevelArrayField", signature: "(Hability;Habilityreallevelarrayfield;II)R", handler: array_decimal::<false> },
    Native { name: "BlzGetAbilityStringLevelArrayField", signature: "(Hability;Habilitystringlevelarrayfield;II)S", handler: array_text::<false> },
    Native { name: "BlzSetAbilityBooleanField", signature: "(Hability;Habilitybooleanfield;B)B", handler: set_truth::<false, false> },
    Native { name: "BlzSetAbilityIntegerField", signature: "(Hability;Habilityintegerfield;I)B", handler: set_number::<false, false> },
    Native { name: "BlzSetAbilityRealField", signature: "(Hability;Habilityrealfield;R)B", handler: set_decimal::<false, false> },
    Native { name: "BlzSetAbilityStringField", signature: "(Hability;Habilitystringfield;S)B", handler: set_text::<false, false> },
    Native { name: "BlzSetAbilityBooleanLevelField", signature: "(Hability;Habilitybooleanlevelfield;IB)B", handler: set_truth::<false, true> },
    Native { name: "BlzSetAbilityIntegerLevelField", signature: "(Hability;Habilityintegerlevelfield;II)B", handler: set_number::<false, true> },
    Native { name: "BlzSetAbilityRealLevelField", signature: "(Hability;Habilityreallevelfield;IR)B", handler: set_decimal::<false, true> },
    Native { name: "BlzSetAbilityStringLevelField", signature: "(Hability;Habilitystringlevelfield;IS)B", handler: set_text::<false, true> },
    Native { name: "BlzSetAbilityBooleanLevelArrayField", signature: "(Hability;Habilitybooleanlevelarrayfield;IIB)B", handler: set_array_truth::<false> },
    Native { name: "BlzSetAbilityIntegerLevelArrayField", signature: "(Hability;Habilityintegerlevelarrayfield;III)B", handler: set_array_number::<false> },
    Native { name: "BlzSetAbilityRealLevelArrayField", signature: "(Hability;Habilityreallevelarrayfield;IIR)B", handler: set_array_decimal::<false> },
    Native { name: "BlzSetAbilityStringLevelArrayField", signature: "(Hability;Habilitystringlevelarrayfield;IIS)B", handler: set_array_text::<false> },
    Native { name: "BlzAddAbilityBooleanLevelArrayField", signature: "(Hability;Habilitybooleanlevelarrayfield;IB)B", handler: no_list },
    Native { name: "BlzAddAbilityIntegerLevelArrayField", signature: "(Hability;Habilityintegerlevelarrayfield;II)B", handler: add_number::<false> },
    Native { name: "BlzAddAbilityRealLevelArrayField", signature: "(Hability;Habilityreallevelarrayfield;IR)B", handler: no_list },
    Native { name: "BlzAddAbilityStringLevelArrayField", signature: "(Hability;Habilitystringlevelarrayfield;IS)B", handler: add_text::<false> },
    Native { name: "BlzRemoveAbilityBooleanLevelArrayField", signature: "(Hability;Habilitybooleanlevelarrayfield;IB)B", handler: no_list },
    Native { name: "BlzRemoveAbilityIntegerLevelArrayField", signature: "(Hability;Habilityintegerlevelarrayfield;II)B", handler: remove_number::<false> },
    Native { name: "BlzRemoveAbilityRealLevelArrayField", signature: "(Hability;Habilityreallevelarrayfield;IR)B", handler: no_list },
    Native { name: "BlzRemoveAbilityStringLevelArrayField", signature: "(Hability;Habilitystringlevelarrayfield;IS)B", handler: remove_text::<false> },
    // UjAPI's.
    Native { name: "GetAbilityBooleanField", signature: "(Hability;Habilitybooleanfield;)B", handler: get_truth::<false, false> },
    Native { name: "GetAbilityIntegerField", signature: "(Hability;Habilityintegerfield;)I", handler: get_number::<false, false> },
    Native { name: "GetAbilityRealField", signature: "(Hability;Habilityrealfield;)R", handler: get_decimal::<false, false> },
    Native { name: "GetAbilityStringField", signature: "(Hability;Habilitystringfield;)S", handler: get_text::<false, false> },
    Native { name: "GetAbilityBooleanLevelField", signature: "(Hability;Habilitybooleanlevelfield;I)B", handler: get_truth::<false, true> },
    Native { name: "GetAbilityIntegerLevelField", signature: "(Hability;Habilityintegerlevelfield;I)I", handler: get_number::<false, true> },
    Native { name: "GetAbilityRealLevelField", signature: "(Hability;Habilityreallevelfield;I)R", handler: get_decimal::<false, true> },
    Native { name: "GetAbilityStringLevelField", signature: "(Hability;Habilitystringlevelfield;I)S", handler: get_text::<false, true> },
    Native { name: "GetAbilityBooleanLevelArrayField", signature: "(Hability;Habilitybooleanlevelarrayfield;II)B", handler: array_truth::<false> },
    Native { name: "GetAbilityIntegerLevelArrayField", signature: "(Hability;Habilityintegerlevelarrayfield;II)I", handler: array_number::<false> },
    Native { name: "GetAbilityRealLevelArrayField", signature: "(Hability;Habilityreallevelarrayfield;II)R", handler: array_decimal::<false> },
    Native { name: "GetAbilityStringLevelArrayField", signature: "(Hability;Habilitystringlevelarrayfield;II)S", handler: array_text::<false> },
    Native { name: "SetAbilityBooleanField", signature: "(Hability;Habilitybooleanfield;B)B", handler: set_truth::<false, false> },
    Native { name: "SetAbilityIntegerField", signature: "(Hability;Habilityintegerfield;I)B", handler: set_number::<false, false> },
    Native { name: "SetAbilityRealField", signature: "(Hability;Habilityrealfield;R)B", handler: set_decimal::<false, false> },
    Native { name: "SetAbilityStringField", signature: "(Hability;Habilitystringfield;S)B", handler: set_text::<false, false> },
    Native { name: "SetAbilityBooleanLevelField", signature: "(Hability;Habilitybooleanlevelfield;IB)B", handler: set_truth::<false, true> },
    Native { name: "SetAbilityIntegerLevelField", signature: "(Hability;Habilityintegerlevelfield;II)B", handler: set_number::<false, true> },
    Native { name: "SetAbilityRealLevelField", signature: "(Hability;Habilityreallevelfield;IR)B", handler: set_decimal::<false, true> },
    Native { name: "SetAbilityStringLevelField", signature: "(Hability;Habilitystringlevelfield;IS)B", handler: set_text::<false, true> },
    Native { name: "SetAbilityBooleanLevelArrayField", signature: "(Hability;Habilitybooleanlevelarrayfield;IIB)B", handler: set_array_truth::<false> },
    Native { name: "SetAbilityIntegerLevelArrayField", signature: "(Hability;Habilityintegerlevelarrayfield;III)B", handler: set_array_number::<false> },
    Native { name: "SetAbilityRealLevelArrayField", signature: "(Hability;Habilityreallevelarrayfield;IIR)B", handler: set_array_decimal::<false> },
    Native { name: "SetAbilityStringLevelArrayField", signature: "(Hability;Habilitystringlevelarrayfield;IIS)B", handler: set_array_text::<false> },
    Native { name: "AddAbilityBooleanLevelArrayField", signature: "(Hability;Habilitybooleanlevelarrayfield;IB)B", handler: no_list },
    Native { name: "AddAbilityIntegerLevelArrayField", signature: "(Hability;Habilityintegerlevelarrayfield;II)B", handler: add_number::<false> },
    Native { name: "AddAbilityRealLevelArrayField", signature: "(Hability;Habilityreallevelarrayfield;IR)B", handler: no_list },
    Native { name: "AddAbilityStringLevelArrayField", signature: "(Hability;Habilitystringlevelarrayfield;IS)B", handler: add_text::<false> },
    Native { name: "RemoveAbilityBooleanLevelArrayField", signature: "(Hability;Habilitybooleanlevelarrayfield;IB)B", handler: no_list },
    Native { name: "RemoveAbilityIntegerLevelArrayField", signature: "(Hability;Habilityintegerlevelarrayfield;II)B", handler: remove_number::<false> },
    Native { name: "RemoveAbilityRealLevelArrayField", signature: "(Hability;Habilityreallevelarrayfield;IR)B", handler: no_list },
    Native { name: "RemoveAbilityStringLevelArrayField", signature: "(Hability;Habilitystringlevelarrayfield;IS)B", handler: remove_text::<false> },
    Native { name: "GetAbilityBaseBooleanFieldById", signature: "(IHabilitybooleanfield;)B", handler: get_truth::<true, false> },
    Native { name: "GetAbilityBaseIntegerFieldById", signature: "(IHabilityintegerfield;)I", handler: get_number::<true, false> },
    Native { name: "GetAbilityBaseRealFieldById", signature: "(IHabilityrealfield;)R", handler: get_decimal::<true, false> },
    Native { name: "GetAbilityBaseStringFieldById", signature: "(IHabilitystringfield;)S", handler: get_text::<true, false> },
    Native { name: "GetAbilityBaseBooleanLevelFieldById", signature: "(IHabilitybooleanlevelfield;I)B", handler: get_truth::<true, true> },
    Native { name: "GetAbilityBaseIntegerLevelFieldById", signature: "(IHabilityintegerlevelfield;I)I", handler: get_number::<true, true> },
    Native { name: "GetAbilityBaseRealLevelFieldById", signature: "(IHabilityreallevelfield;I)R", handler: get_decimal::<true, true> },
    Native { name: "GetAbilityBaseStringLevelFieldById", signature: "(IHabilitystringlevelfield;I)S", handler: get_text::<true, true> },
    Native { name: "GetAbilityBaseBooleanLevelArrayFieldById", signature: "(IHabilitybooleanlevelarrayfield;II)B", handler: array_truth::<true> },
    Native { name: "GetAbilityBaseIntegerLevelArrayFieldById", signature: "(IHabilityintegerlevelarrayfield;II)I", handler: array_number::<true> },
    Native { name: "GetAbilityBaseRealLevelArrayFieldById", signature: "(IHabilityreallevelarrayfield;II)R", handler: array_decimal::<true> },
    Native { name: "GetAbilityBaseStringLevelArrayFieldById", signature: "(IHabilitystringlevelarrayfield;II)S", handler: array_text::<true> },
    Native { name: "SetAbilityBaseBooleanFieldById", signature: "(IHabilitybooleanfield;B)B", handler: set_truth::<true, false> },
    Native { name: "SetAbilityBaseIntegerFieldById", signature: "(IHabilityintegerfield;I)B", handler: set_number::<true, false> },
    Native { name: "SetAbilityBaseRealFieldById", signature: "(IHabilityrealfield;R)B", handler: set_decimal::<true, false> },
    Native { name: "SetAbilityBaseStringFieldById", signature: "(IHabilitystringfield;S)B", handler: set_text::<true, false> },
    Native { name: "SetAbilityBaseBooleanLevelFieldById", signature: "(IHabilitybooleanlevelfield;IB)B", handler: set_truth::<true, true> },
    Native { name: "SetAbilityBaseIntegerLevelFieldById", signature: "(IHabilityintegerlevelfield;II)B", handler: set_number::<true, true> },
    Native { name: "SetAbilityBaseRealLevelFieldById", signature: "(IHabilityreallevelfield;IR)B", handler: set_decimal::<true, true> },
    Native { name: "SetAbilityBaseStringLevelFieldById", signature: "(IHabilitystringlevelfield;IS)B", handler: set_text::<true, true> },
    Native { name: "SetAbilityBaseBooleanLevelArrayFieldById", signature: "(IHabilitybooleanlevelarrayfield;IIB)B", handler: set_array_truth::<true> },
    Native { name: "SetAbilityBaseIntegerLevelArrayFieldById", signature: "(IHabilityintegerlevelarrayfield;III)B", handler: set_array_number::<true> },
    Native { name: "SetAbilityBaseRealLevelArrayFieldById", signature: "(IHabilityreallevelarrayfield;IIR)B", handler: set_array_decimal::<true> },
    Native { name: "SetAbilityBaseStringLevelArrayFieldById", signature: "(IHabilitystringlevelarrayfield;IIS)B", handler: set_array_text::<true> },
    Native { name: "AddAbilityBaseBooleanLevelArrayFieldById", signature: "(IHabilitybooleanlevelarrayfield;IB)B", handler: no_list },
    Native { name: "AddAbilityBaseIntegerLevelArrayFieldById", signature: "(IHabilityintegerlevelarrayfield;II)B", handler: add_number::<true> },
    Native { name: "AddAbilityBaseRealLevelArrayFieldById", signature: "(IHabilityreallevelarrayfield;IR)B", handler: no_list },
    Native { name: "AddAbilityBaseStringLevelArrayFieldById", signature: "(IHabilitystringlevelarrayfield;IS)B", handler: add_text::<true> },
    Native { name: "RemoveAbilityBaseBooleanLevelArrayFieldById", signature: "(IHabilitybooleanlevelarrayfield;IB)B", handler: no_list },
    Native { name: "RemoveAbilityBaseIntegerLevelArrayFieldById", signature: "(IHabilityintegerlevelarrayfield;II)B", handler: remove_number::<true> },
    Native { name: "RemoveAbilityBaseRealLevelArrayFieldById", signature: "(IHabilityreallevelarrayfield;IR)B", handler: no_list },
    Native { name: "RemoveAbilityBaseStringLevelArrayFieldById", signature: "(IHabilitystringlevelarrayfield;IS)B", handler: remove_text::<true> },
    Native { name: "ResetAbilityFieldData", signature: "(Hability;)B", handler: reset_one },
    Native { name: "GetAbilityCastTime", signature: "(Hability;)R", handler: cast_time },
    Native { name: "SetAbilityCastTime", signature: "(Hability;R)V", handler: set_cast_time },
];

#[cfg(test)]
#[path = "reforged_fields.test.rs"]
mod tests;
