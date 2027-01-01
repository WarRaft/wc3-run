//! UjAPI's natives of the fields of a unit's type and an item's by its rawcode
//! (`...BaseFieldById`, `...BaseItem...FieldById`, docs/ujapi.md): read and set where the game keeps the
//! type, its record of the tables or its look. What the game asks of the type
//! each time (a name, a level, a price) is another at once for the units
//! there are; what a unit took of it when it was made (its life, its damage)
//! only for those made after. What's set is kept here too, and a save's load
//! sets it again: the game reads its tables anew. An unknown type or field:
//! 0, false, "".
//!
//! Where ours isn't UjAPI's: a text there's none of is "" (its: "Default
//! String"), angles are degrees as the constants say, the priority is a real
//! (its: the real's bits as a number), what it doesn't read (a moving type,
//! the damage's least and most ...) is read, a set says whether it was.

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Mutex;

use super::frames;
use super::reforged_unit_fields::{Kind, Kind::*, Of, Of::*, allowed};

const fn id(c: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*c)
}

/// A type's record of the tables (`UnitTypes_Fill`, `ItemTypes_Fill`), its look
/// (`UnitUIDef_Fill`).
const HASH: u32 = 0x6F4C_8520;
const UNITS: (u32, u32) = (0x6FAB_445C, 0x6F29_A8C0);
const ITEMS: (u32, u32) = (0x6FAB_4BCC, 0x6F2B_88A0);
const LOOK: u32 = 0x6F32_C880;
/// A string object's text, it given another (thiscall: the object; the text).
const CHARS: u32 = 0x6F4C_4660;
const SET_STRING: u32 = 0x6F4C_5CF0;
/// A list's room made for so many (thiscall: the list; how many): of texts,
/// of reals, of numbers. The list: +4 how many, +8 where.
const ROOM: [u32; 3] = [0x6F31_0E90, 0x6F31_1030, 0x6F00_A740];

/// Where a type's field is.
#[derive(Clone, Copy, PartialEq)]
enum At {
    /// A word of the record, of the look; by weapons, one after another.
    Data(u32),
    ByWeapon(u32),
    Seen(u32),
    /// A real of the record told as a number.
    Rounded(u32),
    /// Radians in the game, degrees here.
    Angle(u32),
    /// The bits of a word: which of them (by weapons, the next).
    Bits(u32, u32),
    WeaponBit(u32),
    /// A byte of the look's tint, by how far it's shifted.
    Tint(u32),
    /// The look's lists by weapons (the first one's where there are none): of
    /// texts (0), of reals (1), of numbers (2).
    List(u32, usize),
    /// How many texts a list has (read only), all of them with spaces between
    /// (set: the one there is).
    Count(u32),
    All(u32),
    /// A string object of the record: read only, one that may be set.
    Own(u32),
    Held(u32),
    /// A byte of an item's tint, which is the record's.
    Dyed(u32),
    /// Both: of a building.
    Building,
}
use At::*;

/// An item's charges when it's made.
const USES: u32 = 0x6C;
const POINTS: &[u8; 4] = b"upoi";
/// The heroes' names.
const NAMES: At = List(0xF0, 0);
const LOOK_BUILDING: u32 = 0xB4;
const BUILDING: u32 = 0x28C;
const TINT: u32 = 0xAC;
const ITEM_TINT: u32 = 0x94;

type Row = (&'static [u8; 4], Of, Kind, At);

const FIELDS: &[Row] = &[
    (b"uhpm", Unit, Int, Rounded(0x80)),
    (b"umpm", Unit, Int, Rounded(0x84)),
    (b"udty", Unit, Int, Data(0x98)),
    (b"uarm", Unit, Int, Seen(0xA8)),
    (b"ulfi", Unit, Int, Seen(0x138)),
    (b"ulfo", Unit, Int, Seen(0x13C)),
    (b"ustr", Unit, Int, Data(0x170)),
    (b"uagi", Unit, Int, Data(0x174)),
    (b"uint", Unit, Int, Data(0x178)),
    (b"ufoo", Unit, Int, Data(0x5C)),
    (b"ufma", Unit, Int, Data(0x60)),
    (b"ugol", Unit, Int, Data(0x20)),
    (b"ulum", Unit, Int, Data(0x24)),
    (b"ubdi", Unit, Int, Data(0x30)),
    (b"ubsi", Unit, Int, Data(0x34)),
    (b"ubba", Unit, Int, Data(0x38)),
    (b"ulbd", Unit, Int, Data(0x3C)),
    (b"ulbs", Unit, Int, Data(0x40)),
    (b"ulba", Unit, Int, Data(0x44)),
    (b"ulev", Unit, Int, Data(0x68)),
    (b"ufor", Unit, Int, Data(0x1EC)),
    (b"uori", Unit, Int, Data(0x1E8)),
    (b"uept", Unit, Int, Seen(0xA0)),
    (b"upru", Unit, Int, Count(0xF0)),
    (b"uhot", Unit, Int, List(0x270, 2)),
    (b"uclt", Unit, Int, Seen(TINT)),
    (b"uclr", Unit, Int, Tint(16)),
    (b"uclg", Unit, Int, Tint(8)),
    (b"uclb", Unit, Int, Tint(0)),
    (b"ucal", Unit, Int, Tint(24)),
    (b"umvt", Unit, Int, Data(0x1A8)),
    (b"utar", Unit, Int, Data(0x1B4)),
    (b"utyp", Unit, Int, Data(0x1C8)),
    (b"uhrt", Unit, Int, Data(0x78)),
    (b"upar", Unit, Int, Seen(0xD4)),
    (b"upra", Unit, Int, Data(0x17C)),
    (b"urpg", Unit, Int, Data(0x22C)),
    (b"urpp", Unit, Int, Data(0x228)),
    (b"urpr", Unit, Int, Data(0x230)),
    // (`points`: what the game's own natives give; no field's constant.)
    (POINTS, Unit, Int, Data(0x1D0)),
    (b"ustp", Unit, Real, Data(0x180)),
    (b"uagp", Unit, Real, Data(0x184)),
    (b"uinp", Unit, Real, Data(0x188)),
    (b"uhpr", Unit, Real, Data(0x7C)),
    (b"umpr", Unit, Real, Data(0x8C)),
    (b"udtm", Unit, Real, Data(0x74)),
    (b"ufyh", Unit, Real, Data(0x1F8)),
    (b"ufmh", Unit, Real, Data(0x1FC)),
    (b"umvh", Unit, Real, Data(0x1F8)),
    (b"umvf", Unit, Real, Data(0x1FC)),
    (b"umvr", Unit, Real, Data(0x1E0)),
    (b"uerd", Unit, Real, Seen(0xA4)),
    (b"ufrd", Unit, Real, Data(0x1A0)),
    (b"umxp", Unit, Real, Angle(0x98)),
    (b"umxr", Unit, Real, Angle(0x9C)),
    (b"usca", Unit, Real, Seen(0xB0)),
    (b"uwal", Unit, Real, Data(0x21C)),
    (b"urun", Unit, Real, Data(0x220)),
    (b"ussc", Unit, Real, Seen(0x54)),
    (b"uslz", Unit, Real, Seen(0x58)),
    (b"ushx", Unit, Real, Seen(0x80)),
    (b"ushy", Unit, Real, Seen(0x84)),
    (b"ushw", Unit, Real, Seen(0x88)),
    (b"ushh", Unit, Real, Seen(0x8C)),
    (b"udfc", Unit, Real, Data(0x90)),
    (b"udfb", Unit, Real, Data(0x90)),
    (b"usir", Unit, Real, Data(0x18C)),
    (b"usid", Unit, Real, Data(0x18C)),
    (b"usin", Unit, Real, Data(0x190)),
    (b"upri", Unit, Real, Data(0x1CC)),
    (b"umvc", Unit, Real, Data(0x1D4)),
    (b"umvs", Unit, Real, Data(0x1D4)),
    (b"umis", Unit, Real, Data(0x1D8)),
    (b"umas", Unit, Real, Data(0x1DC)),
    (b"uocc", Unit, Real, Data(0x1F0)),
    (b"uhpc", Unit, Real, Data(0x80)),
    (b"umpc", Unit, Real, Data(0x84)),
    (b"uacq", Unit, Real, Data(0x194)),
    (b"uamn", Unit, Real, Data(0x198)),
    (b"ucpt", Unit, Real, Data(0x6C)),
    (b"ucbs", Unit, Real, Data(0x70)),
    (b"ucol", Unit, Real, Data(0x19C)),
    (b"urai", Unit, Bool, Bits(0x1C4, 1)),
    (b"udec", Unit, Bool, Bits(0x1C4, 2)),
    (b"ubdg", Unit, Bool, Building),
    (b"ulos", Unit, Bool, Data(0x1F4)),
    (b"unbm", Unit, Bool, Seen(0xB8)),
    (b"uhhb", Unit, Bool, Seen(0xBC)),
    (b"uhhm", Unit, Bool, Seen(0xC0)),
    (b"uhom", Unit, Bool, Seen(0xC4)),
    (b"uhhd", Unit, Bool, Seen(0xC8)),
    (b"uscb", Unit, Bool, Data(0x1A4)),
    (b"ushr", Unit, Bool, Seen(0x90)),
    (b"usew", Unit, Bool, Seen(0x94)),
    (b"urpo", Unit, Bool, Data(0x224)),
    (b"uabi", Unit, Text, Own(0x274)),
    (b"uhab", Unit, Text, Own(0x280)),
    (b"unam", Unit, Text, List(0x24, 0)),
    (b"upro", Unit, Text, All(0xF0)),
    (b"uubs", Unit, Text, Seen(0x48)),
    (b"ushu", Unit, Text, Seen(0x4C)),
    (b"umdl", Unit, Text, Seen(0x34)),
    (b"upor", Unit, Text, Seen(0x38)),
    (b"uico", Unit, Text, List(0x244, 0)),
    (b"uspa", Unit, Text, List(0x238, 0)),
    (b"uawt", Unit, Text, List(0xD8, 0)),
    (b"utpr", Unit, Text, List(0xE4, 0)),
    (b"utip", Unit, Text, List(0x258, 0)),
    (b"utub", Unit, Text, List(0x264, 0)),
    (b"uaen", Weapon, Int, WeaponBit(0x9C)),
    (b"ua1g", Weapon, Int, ByWeapon(0xA0)),
    (b"ua1d", Weapon, Int, ByWeapon(0xB0)),
    (b"ua1s", Weapon, Int, ByWeapon(0xB8)),
    (b"ua1b", Weapon, Int, ByWeapon(0xC0)),
    (b"utc1", Weapon, Int, ByWeapon(0xC8)),
    (b"ua1t", Weapon, Int, ByWeapon(0xE8)),
    (b"ua1w", Weapon, Int, ByWeapon(0xF8)),
    (b"ucs1", Weapon, Int, ByWeapon(0xF0)),
    (b"ua1p", Weapon, Int, ByWeapon(0x128)),
    (b"udm1", Weapon, Int, Rounded(0x158)),
    (b"udh1", Weapon, Int, Rounded(0x160)),
    (b"udl1", Weapon, Real, ByWeapon(0xD0)),
    (b"usd1", Weapon, Real, ByWeapon(0xD8)),
    (b"usr1", Weapon, Real, ByWeapon(0xE0)),
    (b"ua1r", Weapon, Real, ByWeapon(0x100)),
    (b"urb1", Weapon, Real, ByWeapon(0x108)),
    (b"ua1c", Weapon, Real, ByWeapon(0x110)),
    (b"udp1", Weapon, Real, ByWeapon(0x118)),
    (b"ubs1", Weapon, Real, ByWeapon(0x120)),
    (b"ua1f", Weapon, Real, ByWeapon(0x130)),
    (b"ua1h", Weapon, Real, ByWeapon(0x138)),
    (b"ua1q", Weapon, Real, ByWeapon(0x140)),
    (b"uhd1", Weapon, Real, ByWeapon(0x148)),
    (b"uqd1", Weapon, Real, ByWeapon(0x150)),
    (b"ua1z", Weapon, Real, List(0x5C, 1)),
    (b"uma1", Weapon, Real, List(0x68, 1)),
    (b"uwu1", Weapon, Bool, ByWeapon(0x168)),
    (b"uaen", Weapon, Bool, WeaponBit(0x9C)),
    (b"umh1", Weapon, Bool, List(0x74, 2)),
    (b"ua1m", Weapon, Text, List(0x3C, 0)),
    (b"iclt", Item, Int, Data(ITEM_TINT)),
    (b"iclr", Item, Int, Dyed(16)),
    (b"iclg", Item, Int, Dyed(8)),
    (b"iclb", Item, Int, Dyed(0)),
    (b"ical", Item, Int, Dyed(24)),
    (b"iarm", Item, Int, Data(0x1C)),
    (b"icid", Item, Int, Data(0x70)),
    (b"igol", Item, Int, Data(0x20)),
    (b"ihpc", Item, Int, Rounded(0xA4)),
    (b"ihtp", Item, Int, Rounded(0xA4)),
    (b"ilvo", Item, Int, Data(0x40)),
    (b"ilev", Item, Int, Data(0x38)),
    (b"ilum", Item, Int, Data(0x24)),
    (b"iuse", Item, Int, Data(USES)),
    (b"ipri", Item, Int, Data(0x34)),
    (b"isto", Item, Int, Data(0x28)),
    (b"istr", Item, Int, Rounded(0x2C)),
    (b"isst", Item, Int, Rounded(0x30)),
    (b"ihot", Item, Int, List(0x270, 2)),
    (b"isca", Item, Real, Data(0x90)),
    (b"issc", Item, Real, Seen(0x54)),
    (b"iusa", Item, Bool, Data(0x58)),
    (b"idro", Item, Bool, Data(0x60)),
    (b"ipaw", Item, Bool, Data(0x54)),
    (b"idrp", Item, Bool, Data(0x64)),
    (b"iicd", Item, Bool, Data(0x74)),
    (b"iprn", Item, Bool, Data(0x48)),
    (b"iper", Item, Bool, Data(0x5C)),
    (b"ipow", Item, Bool, Data(0x4C)),
    (b"imor", Item, Bool, Data(0x44)),
    (b"iabi", Item, Text, Held(0x98)),
    (b"ifil", Item, Text, Held(0x84)),
    (b"iico", Item, Text, List(0x244, 0)),
    (b"ides", Item, Text, Seen(0x30)),
    (b"unam", Item, Text, List(0x24, 0)),
    (b"utip", Item, Text, List(0x258, 0)),
    (b"utub", Item, Text, List(0x264, 0)),
];

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Word(u32),
    Text(Vec<u8>),
}

/// What the script set: of a type's field (its kind goes with it: a code may
/// be of two), of a weapon.
type Of4 = (u32, u32, u32, u32);

#[derive(Default)]
struct Kept {
    set: BTreeMap<Of4, Value>,
    /// (See `given`.) The texts given to the game, each once, for as long as it runs: a
    /// type's looks may be shown by any of them.
    texts: BTreeMap<Vec<u8>, u32>,
}

static KEPT: Mutex<Kept> = Mutex::new(Kept { set: BTreeMap::new(), texts: BTreeMap::new() });

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

/// The type's record and look, `None` for none of its kind.
fn type_of(cpu: &mut dyn Cpu, of: Of, ty: u32) -> Option<(u32, u32)> {
    let (types, find) = if of == Item { ITEMS } else { UNITS };
    let record = super::reforged_abilities::with_word(ty, |at| {
        let hash = hook::call_fast(cpu, HASH, at, 0, &[]);
        hook::call_fast(cpu, find, types, 0, &[hash, at])
    });
    let look = if record == 0 { 0 } else { hook::call_fast(cpu, LOOK, ty, 0, &[]) };
    (look != 0).then_some((record, look))
}

/// The word a field's in, `None` where the list has none for the weapon.
fn word((record, look): (u32, u32), at: At, weapon: u32) -> Option<u32> {
    Some(match at {
        Data(o) | Bits(o, _) | WeaponBit(o) | Own(o) | Held(o) => record + o,
        Dyed(_) => record + ITEM_TINT,
        ByWeapon(o) | Rounded(o) => record + o + weapon * 4,
        Seen(o) | Angle(o) => look + o,
        Count(o) => look + o + 4,
        Tint(_) => look + TINT,
        Building => record + BUILDING,
        List(o, _) | All(o) => return (weapon < rd(look + o + 4)).then(|| rd(look + o + 8) + weapon * 4),
    })
}

fn read(cpu: &mut dyn Cpu, on: (u32, u32), kind: Kind, at: At, weapon: u32) -> Value {
    let v = word(on, at, weapon).map(rd);
    let chars = |p: u32| Value::Text(if p == 0 { Vec::new() } else { unsafe { mem::read_bytes(p) } });
    match (at, v) {
        (All(o), _) => {
            let (n, texts) = (rd(on.1 + o + 4), rd(on.1 + o + 8));
            let all: Vec<Vec<u8>> = (0..n).map(|i| rd(texts + i * 4)).filter(|p| *p != 0).map(|p| unsafe { mem::read_bytes(p) }).collect();
            Value::Text(all.join(&b' '))
        }
        (Own(o) | Held(o), _) => chars(hook::call_fast(cpu, CHARS, on.0 + o, 0, &[])),
        (_, v) if kind == Text => chars(v.unwrap_or(0)),
        (_, None) => Value::Word(0),
        (_, Some(v)) => Value::Word(match at {
            Bits(_, bits) => v & bits,
            WeaponBit(_) => v >> weapon & 1,
            Tint(shift) | Dyed(shift) => v >> shift & 0xFF,
            Angle(_) => f32::from_bits(v).to_degrees().to_bits(),
            Rounded(_) => f32::from_bits(v).round() as i32 as u32,
            _ => v,
        }),
    }
}

/// A text for the game to keep.
pub(super) fn given(text: &[u8]) -> u32 {
    let mut k = KEPT.lock().unwrap();
    if let Some(p) = k.texts.get(text) {
        return *p;
    }
    let p = frames::guest_cstr(text);
    k.texts.insert(text.to_vec(), p);
    p
}

fn write(cpu: &mut dyn Cpu, on: (u32, u32), at: At, weapon: u32, to: &Value) -> bool {
    let at = if let All(o) = at { List(o, 0) } else { at };
    if let (List(o, of), None) = (at, word(on, at, weapon)) {
        let (list, had) = (on.1 + o, rd(on.1 + o + 4));
        hook::call_fast(cpu, ROOM[of], list, 0, &[weapon + 1]);
        let none = if of == 0 { given(b"") } else { 0 };
        (had..=weapon).for_each(|i| wr(rd(list + 8) + i * 4, none));
        wr(list + 4, weapon + 1);
    }
    let Some(place) = word(on, at, weapon) else { return false };
    if let (Held(_), Value::Text(t)) = (at, to) {
        hook::call_fast(cpu, SET_STRING, place, 0, &[given(t)]);
        return true;
    }
    let v = match to {
        Value::Text(t) => given(t),
        Value::Word(v) => *v,
    };
    let bits = |bits: u32, v: u32| rd(place) & !bits | v;
    let v = match at {
        Own(_) | Held(_) | Count(_) => return false,
        Bits(_, b) => bits(b, if v != 0 { b } else { 0 }),
        WeaponBit(_) => bits(1 << weapon, ((v != 0) as u32) << weapon),
        Tint(shift) | Dyed(shift) => bits(0xFF << shift, (v & 0xFF) << shift),
        Angle(_) => f32::from_bits(v).to_radians().to_bits(),
        Rounded(_) => (v as i32 as f32).to_bits(),
        Building => {
            wr(on.1 + LOOK_BUILDING, v);
            v
        }
        _ => v,
    };
    wr(place, v);
    if at == NAMES {
        wr(on.1 + 0xF0 + 4, 1);
    }
    true
}

fn field(of: Of, kind: Kind, code: u32) -> Option<(usize, At)> {
    FIELDS.iter().position(|f| f.1 == of && f.2 == kind && id(f.0) == code).map(|i| (i, FIELDS[i].3))
}

/// How many charges an item of the type is made with.
pub(super) fn charges(cpu: &mut dyn Cpu, ty: u32) -> u32 {
    type_of(cpu, Item, ty).map_or(0, |on| rd(on.0 + USES))
}

/// The value of a unit's or an item's type's field, for one a unit has none of its own.
pub(super) fn of_type(cpu: &mut dyn Cpu, ty: u32, of: Of, kind: Kind, code: u32, weapon: u32) -> Option<u32> {
    let (_, at) = field(of, kind, code)?;
    let on = type_of(cpu, of, ty)?;
    match read(cpu, on, kind, at, weapon) {
        Value::Word(v) => Some(v),
        Value::Text(_) => None,
    }
}

pub(super) fn text_of_type(cpu: &mut dyn Cpu, ty: u32, of: Of, code: u32, weapon: u32) -> Option<Vec<u8>> {
    let (_, at) = field(of, Text, code)?;
    let on = type_of(cpu, of, ty)?;
    match read(cpu, on, Text, at, weapon) {
        Value::Text(t) => Some(t),
        Value::Word(_) => None,
    }
}

fn asked(c: &mut Call, of: Of, kind: Kind) -> Option<((u32, u32), usize, At, u32)> {
    let weapon = if of == Weapon { c.arg(2) } else { 0 };
    let (i, at) = field(of, kind, c.arg(1)).filter(|_| weapon < 2)?;
    let ty = c.arg(0);
    Some((type_of(c.cpu, of, ty)?, i, at, weapon))
}

fn get(c: &mut Call, of: Of, kind: Kind) -> u64 {
    let v = asked(c, of, kind).map(|(on, _, at, weapon)| read(c.cpu, on, kind, at, weapon));
    match v {
        Some(Value::Word(v)) if kind == Bool => (v != 0) as u64,
        Some(Value::Word(v)) => v as u64,
        Some(Value::Text(t)) => frames::give_string(c.cpu, t),
        None if kind == Text => frames::give_string(c.cpu, ""),
        None => 0,
    }
}

/// How much one of the type is worth to the game's score.
fn set_points(c: &mut Call) -> u64 {
    let (ty, to) = (c.arg(0), Value::Word(c.arg(1)));
    let Some((i, at)) = field(Unit, Int, id(POINTS)) else { return 0 };
    if let Some(on) = type_of(c.cpu, Unit, ty) {
        write(c.cpu, on, at, 0, &to);
        KEPT.lock().unwrap().set.insert((ty, id(POINTS), i as u32, 0), to);
    }
    0
}

fn set(c: &mut Call, of: Of, kind: Kind) -> u64 {
    let Some((on, i, at, weapon)) = asked(c, of, kind) else { return 0 };
    let (ty, code, to) = (c.arg(0), c.arg(1), c.arg(if of == Weapon { 3 } else { 2 }));
    let to = match kind {
        Text => Value::Text(frames::bytes(c.cpu, to)),
        Real => Value::Word(rd(to)),
        _ => Value::Word(to),
    };
    if let Value::Word(v) = to
        && !allowed(of, kind, code, v)
    {
        return 0;
    }
    let done = write(c.cpu, on, at, weapon, &to);
    if done {
        KEPT.lock().unwrap().set.insert((ty, code, i as u32, weapon), to);
    }
    done as u64
}

/// Nothing of the last game's carried into the next (the game's tables are
/// read anew).
pub fn forget() {
    KEPT.lock().unwrap().set.clear();
}

pub fn save(w: &mut Vec<u8>) {
    let k = KEPT.lock().unwrap();
    saved::u32(w, k.set.len() as u32);
    for ((ty, code, i, weapon), v) in &k.set {
        // (By the field's kind, not its place here.)
        [*ty, *code, FIELDS[*i as usize].2 as u32, *weapon].into_iter().for_each(|v| saved::u32(w, v));
        match v {
            Value::Word(v) => saved::u32(w, *v),
            Value::Text(t) => saved::bytes(w, t),
        }
    }
}

pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let (ty, code, kind, weapon) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?);
        let to = if kind == Text as u32 { Value::Text(r.bytes()?.to_vec()) } else { Value::Word(r.u32()?) };
        // (A name is a unit's field and an item's: whose type it is.)
        let its = FIELDS.iter().enumerate().filter(|(_, f)| id(f.0) == code && f.2 as u32 == kind);
        let Some((i, on)) = its.into_iter().find_map(|(i, f)| Some((i, type_of(cpu, f.1, ty)?))) else { continue };
        if write(cpu, on, FIELDS[i].3, weapon, &to) {
            KEPT.lock().unwrap().set.insert((ty, code, i as u32, weapon), to);
        }
    }
    Ok(())
}

macro_rules! natives {
    ($($of:ident $kind:ident $letter:literal $handle:literal $index:literal $name:literal;)* => $($item:ident $item_letter:literal $item_handle:literal $item_name:literal;)*) => {
        pub const NATIVES: &[Native] = &[
            $(
                Native { name: concat!("GetUnitBase", $name, "FieldById"), signature: concat!("(IHunit", $handle, "field;", $index, ")", $letter), handler: |c| get(c, $of, $kind) },
                Native { name: concat!("SetUnitBase", $name, "FieldById"), signature: concat!("(IHunit", $handle, "field;", $index, $letter, ")B"), handler: |c| set(c, $of, $kind) },
            )*
            $(
                Native { name: concat!("GetBaseItem", $item_name, "FieldById"), signature: concat!("(IHitem", $item_handle, "field;)", $item_letter), handler: |c| get(c, Item, $item) },
                Native { name: concat!("SetBaseItem", $item_name, "FieldById"), signature: concat!("(IHitem", $item_handle, "field;", $item_letter, ")B"), handler: |c| set(c, Item, $item) },
            )*
            Native { name: "SetUnitPointValueByType", signature: "(II)V", handler: set_points },
        ];
    };
}

natives! {
    Unit Int "I" "integer" "" "Integer";
    Unit Real "R" "real" "" "Real";
    Unit Bool "B" "boolean" "" "Boolean";
    Unit Text "S" "string" "" "String";
    Weapon Int "I" "weaponinteger" "I" "WeaponInteger";
    Weapon Real "R" "weaponreal" "I" "WeaponReal";
    Weapon Bool "B" "weaponboolean" "I" "WeaponBoolean";
    Weapon Text "S" "weaponstring" "I" "WeaponString";
    =>
    Int "I" "integer" "Integer";
    Real "R" "real" "Real";
    Bool "B" "boolean" "Boolean";
    Text "S" "string" "String";
}

#[cfg(test)]
#[path = "type_fields.test.rs"]
mod tests;
