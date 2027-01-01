//! Reforged's natives of fields of units, their weapons and items
//! (docs/reforged-api.md): one table, a field's code to its place in the
//! game. What a unit, its attack or its hero's part keep of their type is
//! changed there, and the game saves it. What the game asks of the type
//! each time (the bounty, the level, a missile, a shadow ...) is kept here,
//! by the unit's or item's number that a save keeps, and goes in the save
//! with ours: the game asking for the type's with the unit at hand (in a
//! register, where every such place has it) gets the unit's own. Another
//! type taken: the new type's. A field with no place in 1.26a, or of what
//! is done once with a type, isn't set (false). A null unit or item, one
//! removed, a code unknown or of another kind: nothing (0, false, "").

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// Game.dll's: a unit, an item by its handle, 0 for none (fastcall); an
/// agent's record by its two numbers, its kind, whether it's gone, its
/// object.
const UNIT_OF: u32 = 0x6F3B_DCB0;
const ITEM_OF: u32 = 0x6F3B_EB50;
const AGENT: u32 = 0x6F03_FA30;
const AN_AGENT: u32 = u32::from_be_bytes(*b"+agl");

/// A widget's: its numbers as an agent, its flags (1: hidden), its sprite,
/// its type.
const NUMBERS: u32 = 0xC;
const WIDGET: u32 = 0x20;
const SPRITE: u32 = 0x28;
const TYPE: u32 = 0x30;
/// A unit's: its flags (0x100 dead), what moves it (an agent's numbers at
/// +8), its sight (a value), its attack, its hero's part, how it moves,
/// what its type is for others' orders, its tint.
const FLAGS: u32 = 0x5C;
const MOVER: u32 = 0x164;
const SIGHT: u32 = 0xFC;
const ATTACK: u32 = 0x1E8;
const HERO: u32 = 0x1F0;
const MOVES: u32 = 0x1FC;
const TARGETED: u32 = 0x24C;
const TINT: u32 = 0x2D4;
/// Its methods: where it can't be, where it must (thiscall), both set.
const M_PATHING: u32 = 0x15C;
/// A widget's: its most life set (thiscall: where), its model (the file, 1).
const M_SET_MOST: u32 = 0x144;
const M_MODEL: u32 = 0x88;
/// The mover's word of ranks: how it leans on the ground, its place in a
/// formation.
const RANKS: u32 = 0xD8;
/// An item's: its most life, its charges, who carries it.
const ITEM_MOST: u32 = 0x60;

/// An attack's: its flags (0x80000 << weapon: enabled, 0x200000 << weapon:
/// not shown), its unit, the weapon in use, by weapons what the splash is.
const A_UNIT: u32 = 0x30;
const A_WEAPON: u32 = 0x2B8;
const A_SPLASH: u32 = 0x238;
const A_LEAST: u32 = 0x248;
const ENABLED: u32 = 0x8_0000;
const NOT_SHOWN: u32 = 0x20_0000;
const HAS_LEAST: u32 = 0x8000;
/// One of its weapons enabled, disabled (thiscall: which); an ability's
/// button shown anew (fastcall).
const ENABLE: u32 = 0x6F0D_0D70;
const DISABLE: u32 = 0x6F0D_0DA0;
const SHOW_BUTTON: u32 = 0x6F02_1270;

/// A type's look (fastcall: the type; 0 for one unknown); a type's record
/// of units' data, of items': the table's, the hash (fastcall: where the
/// type is), the record (thiscall: the table; the hash, where the type
/// is).
const LOOK: u32 = 0x6F32_C880;
const HASH: u32 = 0x6F4C_8520;
const UNITS: (u32, u32) = (0x6FAB_445C, 0x6F29_A8C0);
const ITEMS: (u32, u32) = (0x6FAB_4BCC, 0x6F2B_88A0);
const ITEM_MODEL: u32 = 0x84;
const CHARS: u32 = 0x6F4C_4660;

/// A sprite's scale (thiscall: a real), its place in the sprite, its tint
/// (fastcall: the sprite, 0; the colour), the layers it's drawn in
/// (fastcall: the sprite, which; whether over others).
const SET_SCALE: u32 = 0x6F4D_3190;
const SCALE: u32 = 0xE8;
const SET_TINT: u32 = 0x6F4D_3220;
const LAYER: u32 = 0x6F4D_3200;
/// What's shown of a unit made anew (fastcall): the panel; its shadow
/// (thiscall: whether, 0), its mark on the ground, its circles (thiscall:
/// -1), its bar of life, its walk's speed.
const SHOW_AGAIN: u32 = 0x6F26_FE20;
const SHADOW: u32 = 0x6F28_3830;
const UBERSPLAT: u32 = 0x6F28_E170;
const CIRCLES: u32 = 0x6F29_6C40;
const LIFE_BAR: u32 = 0x6F37_98B0;
const WALK: u32 = 0x6F26_DD30;
/// The interface (fastcall: 1, 0), its bar of heroes, filled anew
/// (fastcall: the interface).
const UI: u32 = 0x6F30_0710;
const HEROES: u32 = 0x3DC;
const HEROES_ANEW: u32 = 0x6F2F_8A10;
/// A unit's life, its mana grow by what they are now (fastcall); by its
/// type's kind of growth (fastcall).
const LIFE_GROWS: u32 = 0x6F28_2FC0;
const MANA_GROWS: u32 = 0x6F28_3F60;
const GROWTH: u32 = 0x6F29_DF40;
/// A hero's life, damage and the like by its attributes anew (fastcall:
/// its hero's part): the difference from what they gave before.
const BY_ATTRIBUTES: u32 = 0x6F20_A350;
/// What a unit is for others' orders set (thiscall).
const SET_TARGETED: u32 = 0x6F28_1600;
/// How a kind of move is for others in the way (fastcall), set for a mover
/// (thiscall); where it can't be (fastcall: the kind; 1, or 0 where it
/// must).
const IN_THE_WAY: u32 = 0x6F26_F230;
const SET_IN_THE_WAY: u32 = 0x6F47_6250;
const PATHING: u32 = 0x6F26_F190;
/// A value now (thiscall: where to), set (thiscall: where from).
pub(super) const NOW: u32 = 0x6F47_73A0;
pub(super) const SET_NOW: u32 = 0x6F47_7350;
/// How far a unit's seen to see, by its sight now (thiscall: the unit).
pub(super) const SEES: u32 = 0x6F29_F150;
/// The script's state (fastcall: the game), at 0x80 whether it's day
/// (fastcall).
const GAME: u32 = 0x6FAB_65F4;
const SCRIPT_STATE: u32 = 0x6F3A_8060;
const IS_DAY: u32 = 0x6F47_3170;

/// The game's natives.
const N_LIFE: u32 = 0x6F3C_4660;
const N_SET_LIFE: u32 = 0x6F3C_4690;
const N_STATE: u32 = 0x6F3C_5400;
const N_SET_STATE: u32 = 0x6F3C_5EA0;
const N_SPEED: u32 = 0x6F3C_5810;
const N_SET_SPEED: u32 = 0x6F3C_5C40;
const N_HEIGHT: u32 = 0x6F3C_5DA0;
const N_SET_HEIGHT: u32 = 0x6F3C_5C60;
pub(super) const N_TURN: u32 = 0x6F3C_5D40;
pub(super) const N_SET_TURN: u32 = 0x6F3C_5CB0;
const N_ACQUIRE: u32 = 0x6F3C_5D10;
const N_SET_ACQUIRE: u32 = 0x6F3C_5CF0;
const N_SET_SCALE: u32 = 0x6F3C_62D0;
const N_SET_TINT: u32 = 0x6F3C_6340;
const N_NAME: u32 = 0x6F3C_5950;
const N_PROPER_NAME: u32 = 0x6F3C_6FA0;
const N_CHARGES: u32 = 0x6F3C_5050;
const N_SET_CHARGES: u32 = 0x6F3C_5070;
/// `GetHeroStr` and its set, of the agility, of the intelligence.
const N_ATTRIBUTES: [(u32, u32); 3] = [(0x6F3C_67E0, 0x6F3C_6630), (0x6F3C_6850, 0x6F3C_66A0), (0x6F3C_68C0, 0x6F3C_6710)];
const MANA_STATE: u32 = 2;

/// A unit becomes another type (thiscall: the type, 9 more), an item
/// (thiscall: the type).
const UNIT_CHANGES: u32 = 0x6F2A_1F20;
const ITEM_CHANGES: u32 = 0x6F2B_91D0;

const fn id(c: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*c)
}

/// Whose a field is.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Of {
    Unit,
    Weapon,
    Item,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Int,
    Real,
    Bool,
    Text,
}
use Kind::*;
use Of::*;

/// Where a field is.
#[derive(Clone, Copy)]
enum At {
    /// A word of the object; the bits of a word (set: those of it that
    /// tell yes, or no with `false`).
    Word(u32),
    Bit(u32, u32, bool),
    /// A real of its object, set by the first method of it.
    RealAt(u32),
    /// The same of the hero's part, of the attack by the weapon (a
    /// weapon's step), of its splash.
    HeroWord(u32),
    HeroReal(u32),
    WeaponWord(u32),
    WeaponReal(u32, u32),
    Splash(u32),
    SplashReal(u32),
    /// The bits of the mover's word.
    Rank(u32),
    /// Asked of the type each time: its place in the type's data, in its
    /// look; by weapons a list (how many, where).
    Data(u32),
    Seen(u32),
    /// (Radians in the game, degrees here.)
    Angle(u32),
    SeenList(u32),
    /// By natives: get, set.
    ByNative(u32, u32),
    /// Of its own.
    Own(fn(&mut dyn Cpu, On) -> u32, fn(&mut dyn Cpu, On, u32) -> bool),
    /// One of a tint's bytes, by how far it's shifted.
    Tint(u32),
    /// An attribute: which, how (0: now, 1: for good, 2: with what's added).
    Attribute(usize, u32),
    /// Read, not set: done once with a type; nothing in 1.26a at all.
    Once(u32),
    OnceSeen(u32),
    Nothing,
}
use At::*;

/// What a field's read of or set: the object, its handle the script gave
/// (for the game's natives), the weapon.
#[derive(Clone, Copy)]
struct On {
    object: u32,
    handle: u32,
    weapon: u32,
}

/// What a value may be: any, none below 0, from one to another, one of
/// these bits or none.
#[derive(Clone, Copy)]
enum May {
    Any,
    Plus,
    Within(u32, u32),
    One(u32),
}
use May::*;

type After = fn(&mut dyn Cpu, u32);

struct Field {
    code: u32,
    of: Of,
    kind: Kind,
    at: At,
    may: May,
    /// What's shown or counted of it done anew.
    after: After,
}

const fn field(code: &[u8; 4], of: Of, kind: Kind, at: At, may: May, after: After) -> Field {
    Field { code: id(code), of, kind, at, may, after }
}

const FIELDS: &[Field] = &[
    // Units'.
    field(b"udty", Unit, Int, Word(0xE4), Within(0, 7), show),
    field(b"uarm", Unit, Int, Seen(0xA8), Within(0, 5), nothing),
    field(b"ulfi", Unit, Int, OnceSeen(0x138), Any, nothing),
    field(b"ulfo", Unit, Int, OnceSeen(0x13C), Any, nothing),
    field(b"ustc", Unit, Int, Attribute(0, 0), Any, nothing),
    field(b"uagc", Unit, Int, Attribute(1, 0), Any, nothing),
    field(b"uinc", Unit, Int, Attribute(2, 0), Any, nothing),
    field(b"ustm", Unit, Int, Attribute(0, 1), Any, nothing),
    field(b"uagm", Unit, Int, Attribute(1, 1), Any, nothing),
    field(b"uinm", Unit, Int, Attribute(2, 1), Any, nothing),
    field(b"ustb", Unit, Int, Attribute(0, 2), Any, nothing),
    field(b"uagb", Unit, Int, Attribute(1, 2), Any, nothing),
    field(b"uinb", Unit, Int, Attribute(2, 2), Any, nothing),
    field(b"ubdi", Unit, Int, Data(0x30), Plus, nothing),
    field(b"ubsi", Unit, Int, Data(0x34), Plus, nothing),
    field(b"ubba", Unit, Int, Data(0x38), Any, nothing),
    field(b"ulbd", Unit, Int, Data(0x3C), Plus, nothing),
    field(b"ulbs", Unit, Int, Data(0x40), Plus, nothing),
    field(b"ulba", Unit, Int, Data(0x44), Any, nothing),
    field(b"ulev", Unit, Int, Data(0x68), Plus, show),
    field(b"ufor", Unit, Int, Rank(12), Within(0, 15), nothing),
    field(b"uori", Unit, Int, Rank(8), Within(0, 15), nothing),
    field(b"uept", Unit, Int, Seen(0xA0), Within(0, 4), points),
    field(b"uclr", Unit, Int, Tint(16), Within(0, 255), nothing),
    field(b"uclg", Unit, Int, Tint(8), Within(0, 255), nothing),
    field(b"uclb", Unit, Int, Tint(0), Within(0, 255), nothing),
    field(b"ucal", Unit, Int, Tint(24), Within(0, 255), nothing),
    field(b"umvt", Unit, Int, Own(moves, set_moves), One(0x7F), nothing),
    field(b"utar", Unit, Int, Own(targeted, set_targeted), Any, nothing),
    field(b"utyp", Unit, Int, Word(0x248), Any, show),
    field(b"uhrt", Unit, Int, Data(0x78), Within(0, 4), grows),
    field(b"upar", Unit, Int, Own(prevented, refused), Any, nothing),
    field(b"upra", Unit, Int, HeroWord(0xCC), Within(1, 3), attributes),
    field(b"ustp", Unit, Real, HeroReal(0xD0), Any, attributes),
    field(b"uinp", Unit, Real, HeroReal(0xD8), Any, attributes),
    field(b"uagp", Unit, Real, HeroReal(0xE0), Any, attributes),
    field(b"uhpr", Unit, Real, RealAt(0xAC), Any, life_grows),
    field(b"umpr", Unit, Real, RealAt(0xD0), Any, mana_grows),
    field(b"udtm", Unit, Real, Data(0x74), Plus, nothing),
    field(b"ufyh", Unit, Real, Own(height, set_height), Plus, nothing),
    field(b"ufmh", Unit, Real, Nothing, Any, nothing),
    field(b"umvr", Unit, Real, ByNative(N_TURN, N_SET_TURN), Plus, nothing),
    field(b"uerd", Unit, Real, Seen(0xA4), Plus, nothing),
    field(b"ufrd", Unit, Real, Data(0x1A0), Plus, fog),
    field(b"umxp", Unit, Real, Angle(0x98), Plus, nothing),
    field(b"umxr", Unit, Real, Angle(0x9C), Plus, nothing),
    field(b"usca", Unit, Real, Own(scale, set_scale), Plus, nothing),
    field(b"uwal", Unit, Real, Word(0x2F8), Plus, walks),
    field(b"urun", Unit, Real, Word(0x2FC), Plus, walks),
    field(b"ussc", Unit, Real, Seen(0x54), Plus, circles),
    field(b"uslz", Unit, Real, Seen(0x58), Any, circles),
    field(b"ushx", Unit, Real, Seen(0x80), Any, shadow),
    field(b"ushy", Unit, Real, Seen(0x84), Any, shadow),
    field(b"ushw", Unit, Real, Seen(0x88), Plus, shadow),
    field(b"ushh", Unit, Real, Seen(0x8C), Plus, shadow),
    field(b"udfc", Unit, Real, RealAt(0xDC), Any, show),
    field(b"usir", Unit, Real, Own(sight, set_sight), Plus, nothing),
    field(b"upri", Unit, Real, Data(0x1CC), Any, nothing),
    field(b"umvc", Unit, Real, ByNative(N_SPEED, N_SET_SPEED), Plus, show),
    field(b"uocc", Unit, Real, Word(0x40), Any, nothing),
    field(b"uhpc", Unit, Real, ByNative(N_LIFE, N_SET_LIFE), Any, nothing),
    field(b"umpc", Unit, Real, Own(mana, set_mana), Any, nothing),
    field(b"uacq", Unit, Real, ByNative(N_ACQUIRE, N_SET_ACQUIRE), Plus, nothing),
    field(b"ucpt", Unit, Real, Data(0x6C), Plus, nothing),
    field(b"ucbs", Unit, Real, Data(0x70), Plus, nothing),
    field(b"uamn", Unit, Real, Own(least, set_least), Plus, nothing),
    field(b"urai", Unit, Bool, Bit(FLAGS, 0x1000, false), Any, nothing),
    field(b"udec", Unit, Bool, Bit(FLAGS, 0x200, true), Any, nothing),
    field(b"ubdg", Unit, Bool, OnceSeen(0xB4), Any, nothing),
    field(b"ulos", Unit, Bool, Bit(WIDGET, 0x10, true), Any, nothing),
    field(b"unbm", Unit, Bool, Seen(0xB8), Any, nothing),
    field(b"uhhb", Unit, Bool, Seen(0xBC), Any, heroes),
    field(b"uhhm", Unit, Bool, Seen(0xC0), Any, nothing),
    field(b"uhom", Unit, Bool, Seen(0xC4), Any, nothing),
    field(b"uhhd", Unit, Bool, Seen(0xC8), Any, nothing),
    field(b"uscb", Unit, Bool, Bit(0x280, 0x10, true), Any, nothing),
    field(b"ushr", Unit, Bool, Seen(0x90), Any, shadow),
    field(b"usew", Unit, Bool, Seen(0x94), Any, circles),
    field(b"uatg", Unit, Bool, Nothing, Any, nothing),
    field(b"ufhp", Unit, Bool, Nothing, Any, nothing),
    // (UjAPI's: the type's, not to be set.)
    field(b"uabi", Unit, Text, Nothing, Any, nothing),
    field(b"uhab", Unit, Text, Nothing, Any, nothing),
    field(b"unam", Unit, Text, Nothing, Any, nothing),
    field(b"upro", Unit, Text, Nothing, Any, nothing),
    field(b"uubs", Unit, Text, Seen(0x48), Any, ubersplat),
    field(b"ushu", Unit, Text, Seen(0x4C), Any, shadow),
    // Weapons'.
    field(b"ua1d", Weapon, Int, WeaponWord(0x88), Plus, show),
    field(b"ua1s", Weapon, Int, WeaponWord(0x94), Plus, show),
    field(b"ua1b", Weapon, Int, WeaponWord(0xA0), Any, show),
    field(b"utc1", Weapon, Int, WeaponWord(0x100), Plus, nothing),
    field(b"ua1t", Weapon, Int, WeaponWord(0xF4), Within(0, 6), show),
    field(b"ucs1", Weapon, Int, WeaponWord(0xE8), Within(0, 23), nothing),
    field(b"ua1p", Weapon, Int, Splash(0x20), Any, nothing),
    field(b"ua1g", Weapon, Int, WeaponWord(0x218), Any, nothing),
    field(b"ubs1", Weapon, Real, WeaponReal(0x18C, 0x10), Plus, nothing),
    field(b"udp1", Weapon, Real, WeaponReal(0x168, 0x10), Plus, nothing),
    field(b"ua1c", Weapon, Real, WeaponReal(0x154, 8), Plus, show),
    field(b"udl1", Weapon, Real, WeaponReal(0xB8, 0x10), Any, nothing),
    field(b"uhd1", Weapon, Real, SplashReal(0x3C), Any, nothing),
    field(b"uqd1", Weapon, Real, SplashReal(0x44), Any, nothing),
    field(b"usd1", Weapon, Real, WeaponReal(0x10C, 0x10), Plus, nothing),
    field(b"usr1", Weapon, Real, WeaponReal(0x130, 0x10), Plus, nothing),
    field(b"ua1z", Weapon, Real, SeenList(0x60), Plus, nothing),
    field(b"uma1", Weapon, Real, SeenList(0x6C), Any, nothing),
    field(b"ua1f", Weapon, Real, SplashReal(0x24), Plus, nothing),
    field(b"ua1h", Weapon, Real, SplashReal(0x2C), Plus, nothing),
    field(b"ua1q", Weapon, Real, SplashReal(0x34), Plus, nothing),
    field(b"ua1r", Weapon, Real, WeaponReal(0x254, 8), Plus, nothing),
    field(b"uwu1", Weapon, Bool, Own(shown, set_shown), Any, nothing),
    field(b"uaen", Weapon, Bool, Own(enabled, set_enabled), Any, show),
    field(b"umh1", Weapon, Bool, SeenList(0x78), Any, nothing),
    field(b"ua1m", Weapon, Text, SeenList(0x40), Any, nothing),
    // Items'.
    field(b"ilev", Item, Int, Data(0x38), Plus, nothing),
    field(b"iuse", Item, Int, ByNative(N_CHARGES, N_SET_CHARGES), Plus, nothing),
    field(b"icid", Item, Int, Data(0x70), Any, nothing),
    field(b"ihtp", Item, Int, Own(most, set_most), Plus, nothing),
    field(b"ihpc", Item, Int, Own(item_life, set_item_life), Any, nothing),
    field(b"ipri", Item, Int, Data(0x34), Any, nothing),
    field(b"iarm", Item, Int, Data(0x1C), Within(0, 5), nothing),
    field(b"iclr", Item, Int, Tint(16), Within(0, 255), dress),
    field(b"iclg", Item, Int, Tint(8), Within(0, 255), nothing),
    field(b"iclb", Item, Int, Tint(0), Within(0, 255), nothing),
    field(b"ical", Item, Int, Tint(24), Within(0, 255), nothing),
    field(b"isca", Item, Real, Data(0x90), Plus, dress),
    field(b"idrp", Item, Bool, Bit(WIDGET, 0x80, true), Any, nothing),
    field(b"idro", Item, Bool, Bit(WIDGET, 0x400, true), Any, nothing),
    field(b"iper", Item, Bool, Bit(WIDGET, 0x40, true), Any, nothing),
    field(b"iprn", Item, Bool, Once(0x48), Any, nothing),
    field(b"ipow", Item, Bool, Bit(WIDGET, 0x800, true), Any, nothing),
    field(b"ipaw", Item, Bool, Bit(WIDGET, 0x2000, true), Any, nothing),
    field(b"iusa", Item, Bool, Bit(WIDGET, 0x200, true), Any, nothing),
    field(b"ifil", Item, Text, Data(ITEM_MODEL), Any, model),
];

/// An item's tint, kept whole by the code of its red.
const ITEM_TINT: u32 = id(b"iclr");
const ITEM_TINT_AT: u32 = 0x94;
/// The day's sight, asked of the type.
const DAY_SIGHT: u32 = id(b"usir");
const DAY_SIGHT_AT: u32 = 0x18C;

/// A unit or an item by what a save keeps of it.
type Id = (u32, u32);

#[derive(Default)]
struct Kept {
    /// By the field's code and the weapon: the value, or the guest's text.
    values: HashMap<Id, HashMap<(u32, u32), u32>>,
    /// Those by where they are.
    at: HashMap<u32, Id>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
static HOOKS: Mutex<Vec<(&'static [&'static [u8; 4]], hook::Switch)>> = Mutex::new(Vec::new());
/// The unit whose bounty is being counted.
static IN: AtomicU32 = AtomicU32::new(0);

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(KEPT.lock().unwrap().get_or_insert_default())
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

fn chars(at: u32) -> String {
    if at == 0 { String::new() } else { unsafe { mem::read_text(at) } }
}

fn fast(cpu: &mut dyn Cpu, f: u32, ecx: u32, edx: u32) -> u32 {
    hook::call_fast(cpu, f, ecx, edx, &[])
}

/// A word of the guest's for `f`, freed after.
fn with_word<R>(v: u32, f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(4);
    wr(at, v);
    let r = f(at);
    heap::free(at);
    r
}

fn agent(cpu: &mut dyn Cpu, id: Id) -> Option<u32> {
    let a = fast(cpu, AGENT, id.0, id.1);
    (a != 0 && rd(a + 0xC) == AN_AGENT && rd(a + 0x20) == 0).then(|| rd(a + 0x54)).filter(|o| *o != 0)
}

fn id_of(widget: u32) -> Id {
    (rd(widget + NUMBERS), rd(widget + NUMBERS + 4))
}

fn method(cpu: &mut dyn Cpu, object: u32, m: u32, args: &[u32]) -> u32 {
    let f = rd(rd(object) + m);
    hook::call_fast(cpu, f, object, 0, args)
}

/// A real of an object's, by its first method.
pub(super) fn set_real(cpu: &mut dyn Cpu, at: u32, to: u32) {
    with_word(to, |w| method(cpu, at, 0, &[w, 1]));
}

fn is_unit(widget: u32) -> bool {
    rd(widget) == 0x6F93_1934
}

fn dead(unit: u32) -> bool {
    rd(unit + FLAGS) & 0x100 != 0
}

/// The unit's or the item's own, if one is kept.
fn own(widget: u32, code: u32, weapon: u32) -> Option<u32> {
    let id = id_of(widget);
    kept(|k| k.values.get(&id).and_then(|v| v.get(&(code, weapon)).copied()))
}

/// Whether a unit stands by the ground's slope under it, as its type does
/// (its pitch and roll at most): the same kept as its own, 0 of each; what
/// it had of its own is given back, and taken again by `had`.
pub(super) fn level(unit: u32, on: bool, had: [Option<u32>; 2]) -> [Option<u32>; 2] {
    [b"umxp", b"umxr"].map(id).into_iter().zip(had).map(|(code, had)| {
        let old = own(unit, code, 0);
        match if on { had } else { Some(0) } {
            Some(v) => _ = keep(unit, code, 0, v),
            None => {
                let id = id_of(unit);
                kept(|k| _ = k.values.get_mut(&id).and_then(|v| v.remove(&(code, 0))));
            }
        }
        old
    }).collect::<Vec<_>>().try_into().unwrap()
}

/// What a unit's aimed at as (`utar`).
pub(super) fn aimed_as(cpu: &mut dyn Cpu, unit: u32, to: Option<u32>) -> u32 {
    let on = On { object: unit, handle: 0, weapon: 0 };
    let old = targeted(cpu, on);
    if let Some(to) = to {
        set_targeted(cpu, on, to);
    }
    old
}

fn keep(widget: u32, code: u32, weapon: u32, to: u32) -> Option<u32> {
    let id = id_of(widget);
    let old = kept(|k| {
        k.at.insert(widget, id);
        k.values.entry(id).or_default().insert((code, weapon), to)
    });
    switch(code);
    old
}

/// A type's record in `table`, 0 without one.
fn record(cpu: &mut dyn Cpu, table: (u32, u32), of: u32) -> u32 {
    with_word(of, |at| {
        let hash = fast(cpu, HASH, at, 0);
        hook::call_fast(cpu, table.1, table.0, 0, &[hash, at])
    })
}

fn data(cpu: &mut dyn Cpu, widget: u32, at: u32) -> u32 {
    let r = record(cpu, if is_unit(widget) { UNITS } else { ITEMS }, rd(widget + TYPE));
    if r == 0 { 0 } else { rd(r + at) }
}

fn seen(cpu: &mut dyn Cpu, unit: u32, at: u32) -> u32 {
    let l = fast(cpu, LOOK, rd(unit + TYPE), 0);
    if l == 0 { 0 } else { rd(l + at) }
}

/// The type's by weapons: the last one's for those after.
fn seen_list(cpu: &mut dyn Cpu, unit: u32, at: u32, weapon: u32) -> u32 {
    let (many, list) = (seen(cpu, unit, at), seen(cpu, unit, at + 4));
    if many == 0 { 0 } else { rd(list + 4 * weapon.min(many - 1)) }
}

pub(super) fn hero(unit: u32) -> Option<u32> {
    Some(rd(unit + HERO)).filter(|h| *h != 0 && ((rd(unit + TYPE) >> 24) as u8).is_ascii_uppercase())
}

pub(super) fn attack(unit: u32) -> Option<u32> {
    Some(rd(unit + ATTACK)).filter(|a| *a != 0)
}

/// (The agent itself: it stands for no other.)
pub(super) fn mover(cpu: &mut dyn Cpu, unit: u32) -> Option<u32> {
    Some(fast(cpu, AGENT, rd(unit + MOVER + 8), rd(unit + MOVER + 12))).filter(|a| *a != 0)
}

// Done anew after a field's set.

fn nothing(_: &mut dyn Cpu, _: u32) {}

pub(super) fn show(cpu: &mut dyn Cpu, unit: u32) {
    fast(cpu, SHOW_AGAIN, unit, 0);
}

fn points(cpu: &mut dyn Cpu, unit: u32) {
    let many = own(unit, id(b"uept"), 0).unwrap_or_else(|| seen(cpu, unit, 0xA0));
    bit(unit + 0x280, 8, many > 1);
}

fn grows(cpu: &mut dyn Cpu, unit: u32) {
    fast(cpu, GROWTH, unit, 0);
}

pub(super) fn life_grows(cpu: &mut dyn Cpu, unit: u32) {
    fast(cpu, LIFE_GROWS, unit, 0);
}

pub(super) fn mana_grows(cpu: &mut dyn Cpu, unit: u32) {
    fast(cpu, MANA_GROWS, unit, 0);
}

pub(super) fn attributes(cpu: &mut dyn Cpu, unit: u32) {
    if let Some(h) = hero(unit) {
        fast(cpu, BY_ATTRIBUTES, h, 0);
        show(cpu, unit);
    }
}

/// Points around it look for the fog where there's a radius.
fn fog(cpu: &mut dyn Cpu, unit: u32) {
    let r = own(unit, id(b"ufrd"), 0).unwrap_or_else(|| data(cpu, unit, 0x1A0));
    bit(unit + WIDGET, 0x2000, f32::from_bits(r) > 0.0);
}

fn walks(cpu: &mut dyn Cpu, unit: u32) {
    fast(cpu, WALK, unit, 0);
}

fn circles(cpu: &mut dyn Cpu, unit: u32) {
    if !dead(unit) {
        hook::call_fast(cpu, CIRCLES, unit, 0, &[u32::MAX]);
        fast(cpu, LIFE_BAR, unit, 0);
    }
}

fn shadow(cpu: &mut dyn Cpu, unit: u32) {
    if !dead(unit) && rd(unit + WIDGET) & 1 == 0 {
        hook::call_fast(cpu, SHADOW, unit, 0, &[0, 0]);
        hook::call_fast(cpu, SHADOW, unit, 0, &[1, 0]);
    }
}

fn ubersplat(cpu: &mut dyn Cpu, unit: u32) {
    if !dead(unit) {
        fast(cpu, UBERSPLAT, unit, 0);
    }
}

fn heroes(cpu: &mut dyn Cpu, _: u32) {
    if super::frames::no_ui() {
        return;
    }
    let ui = fast(cpu, UI, 1, 0);
    if ui != 0 && rd(ui + HEROES) != 0 {
        fast(cpu, HEROES_ANEW, ui, 0);
    }
}

/// An item's scale and tint, those kept.
fn dress(cpu: &mut dyn Cpu, item: u32) {
    let sprite = rd(item + SPRITE);
    if sprite == 0 {
        return;
    }
    if let Some(s) = own(item, id(b"isca"), 0) {
        hook::call_fast(cpu, SET_SCALE, sprite, 0, &[s]);
    }
    if let Some(t) = own(item, ITEM_TINT, 0) {
        hook::call_fast(cpu, SET_TINT, sprite, 0, &[t]);
    }
}

fn model(cpu: &mut dyn Cpu, item: u32) {
    let file = own(item, id(b"ifil"), 0).unwrap_or_else(|| type_model(cpu, item));
    if rd(item + SPRITE) != 0 && file != 0 {
        // (An item's sprite is a smaller one: its scale isn't kept there.)
        let (scale, tint) = (own(item, id(b"isca"), 0).unwrap_or_else(|| data(cpu, item, 0x90)), tint_of(cpu, item));
        method(cpu, item, M_MODEL, &[file, 1]);
        let sprite = rd(item + SPRITE);
        hook::call_fast(cpu, SET_SCALE, sprite, 0, &[scale]);
        hook::call_fast(cpu, SET_TINT, sprite, 0, &[tint]);
    }
}

fn type_model(cpu: &mut dyn Cpu, item: u32) -> u32 {
    let r = record(cpu, ITEMS, rd(item + TYPE));
    if r == 0 { 0 } else { fast(cpu, CHARS, r + ITEM_MODEL, 0) }
}

// Fields of their own ways (the object, the weapon; the value).

fn bit(at: u32, bits: u32, on: bool) {
    wr(at, if on { rd(at) | bits } else { rd(at) & !bits });
}

fn moves(_: &mut dyn Cpu, on: On) -> u32 {
    rd(on.object + MOVES)
}

/// As a type taken does.
fn set_moves(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    wr(on.object + MOVES, to);
    let way = fast(cpu, IN_THE_WAY, to, 0);
    hook::call_fast(cpu, SET_IN_THE_WAY, on.object + MOVER, 0, &[way]);
    let flies = to == 2;
    bit(on.object + FLAGS, 0x2000_0000, flies);
    if rd(on.object + SPRITE) != 0 {
        hook::call_fast(cpu, LAYER, rd(on.object + SPRITE), if flies { 0x80 } else { 0xFFFF }, &[flies as u32]);
    }
    let (not, must) = (fast(cpu, PATHING, to, 1), fast(cpu, PATHING, to, 0));
    method(cpu, on.object, M_PATHING, &[not, must]);
    true
}

/// Of the type, as a place for a building is looked for before there's one.
fn prevented(cpu: &mut dyn Cpu, on: On) -> u32 {
    seen(cpu, on.object, 0xD4) & 0xFF
}

fn refused(_: &mut dyn Cpu, _: On, _: u32) -> bool {
    false
}

fn targeted(_: &mut dyn Cpu, on: On) -> u32 {
    rd(on.object + TARGETED)
}

/// Kept too: a unit that landed asks its type.
fn set_targeted(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    keep(on.object, id(b"utar"), 0, to);
    hook::call_fast(cpu, SET_TARGETED, on.object, 0, &[to]);
    true
}

fn height(cpu: &mut dyn Cpu, on: On) -> u32 {
    cpu.call(N_HEIGHT, &[on.handle])
}

/// One that isn't flown keeps it for when it is: nothing's set of it.
fn set_height(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    with_word(to, |t| with_word(0, |rate| cpu.call(N_SET_HEIGHT, &[on.handle, t, rate])));
    cpu.call(N_HEIGHT, &[on.handle]) == to
}

fn scale(_: &mut dyn Cpu, on: On) -> u32 {
    let sprite = rd(on.object + SPRITE);
    if sprite == 0 { 0 } else { rd(sprite + SCALE) }
}

fn set_scale(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    with_word(to, |t| cpu.call(N_SET_SCALE, &[on.handle, t, t, t]));
    rd(on.object + SPRITE) != 0
}

fn mana(cpu: &mut dyn Cpu, on: On) -> u32 {
    cpu.call(N_STATE, &[on.handle, MANA_STATE])
}

fn set_mana(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    with_word(to, |t| cpu.call(N_SET_STATE, &[on.handle, MANA_STATE, t]));
    true
}

fn is_day(cpu: &mut dyn Cpu) -> bool {
    let state = fast(cpu, SCRIPT_STATE, rd(GAME), 0);
    fast(cpu, IS_DAY, state + 0x80, 0) != 0
}

fn sight(cpu: &mut dyn Cpu, on: On) -> u32 {
    own(on.object, DAY_SIGHT, 0).unwrap_or_else(|| data(cpu, on.object, DAY_SIGHT_AT))
}

/// What it sees by day; now by the difference, what upgrades add staying.
fn set_sight(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    let was = f32::from_bits(sight(cpu, on));
    keep(on.object, DAY_SIGHT, 0, to);
    if is_day(cpu) {
        with_word(0, |at| {
            hook::call_fast(cpu, NOW, on.object + SIGHT, 0, &[at]);
            wr(at, (real(at) + f32::from_bits(to) - was).to_bits());
            hook::call_fast(cpu, SET_NOW, on.object + SIGHT, 0, &[at]);
        });
        fast(cpu, SEES, on.object, 0);
    }
    true
}

fn least(_: &mut dyn Cpu, on: On) -> u32 {
    attack(on.object).map_or(0, |a| rd(a + A_LEAST + 4))
}

fn set_least(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    let Some(a) = attack(on.object) else { return false };
    set_real(cpu, a + A_LEAST, to);
    bit(a + WIDGET, HAS_LEAST, f32::from_bits(to) > 0.0);
    true
}

fn shown(_: &mut dyn Cpu, on: On) -> u32 {
    attack(on.object).map_or(0, |a| (rd(a + WIDGET) & (NOT_SHOWN << on.weapon) == 0) as u32)
}

fn set_shown(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    let Some(a) = attack(on.object) else { return false };
    bit(a + WIDGET, NOT_SHOWN << on.weapon, to == 0);
    fast(cpu, SHOW_BUTTON, a, 0);
    show(cpu, on.object);
    true
}

fn enabled(_: &mut dyn Cpu, on: On) -> u32 {
    attack(on.object).map_or(0, |a| (rd(a + WIDGET) & (ENABLED << on.weapon) != 0) as u32)
}

fn set_enabled(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    let Some(a) = attack(on.object) else { return false };
    hook::call_fast(cpu, if to != 0 { ENABLE } else { DISABLE }, a, 0, &[on.weapon]);
    true
}

fn most(_: &mut dyn Cpu, on: On) -> u32 {
    real(on.object + ITEM_MOST) as i32 as u32
}

fn set_most(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    with_word((to as i32 as f32).to_bits(), |at| method(cpu, on.object, M_SET_MOST, &[at]));
    true
}

fn item_life(cpu: &mut dyn Cpu, on: On) -> u32 {
    f32::from_bits(cpu.call(N_LIFE, &[on.handle])) as i32 as u32
}

fn set_item_life(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    with_word((to as i32 as f32).to_bits(), |t| cpu.call(N_SET_LIFE, &[on.handle, t]));
    true
}

fn tint_of(cpu: &mut dyn Cpu, widget: u32) -> u32 {
    if is_unit(widget) {
        return rd(widget + TINT);
    }
    own(widget, ITEM_TINT, 0).unwrap_or_else(|| data(cpu, widget, ITEM_TINT_AT))
}

fn set_tint(cpu: &mut dyn Cpu, on: On, to: u32) -> bool {
    if is_unit(on.object) {
        cpu.call(N_SET_TINT, &[on.handle, to >> 16 & 0xFF, to >> 8 & 0xFF, to & 0xFF, to >> 24]);
    } else {
        keep(on.object, ITEM_TINT, 0, to);
        dress(cpu, on.object);
    }
    true
}

/// What's added isn't set: the hero's own is what's left without it.
fn set_attribute(cpu: &mut dyn Cpu, on: On, which: usize, how: u32, to: u32) -> bool {
    if hero(on.object).is_none() {
        return false;
    }
    let (get, set) = N_ATTRIBUTES[which];
    let bare = cpu.call(get, &[on.handle, 0]);
    let added = if how == 2 { cpu.call(get, &[on.handle, 1]).wrapping_sub(bare) } else { 0 };
    cpu.call(set, &[on.handle, to.wrapping_sub(added), (how != 0) as u32]);
    true
}

// Any field.

/// The word of the game's a field is, the object itself where it's `real`.
fn place(on: On, at: At) -> Option<u32> {
    let splash = |a: u32| rd(a + A_SPLASH + on.weapon * 4);
    match at {
        Word(o) | RealAt(o) => Some(on.object + o),
        HeroWord(o) | HeroReal(o) => hero(on.object).map(|h| h + o),
        WeaponWord(o) => attack(on.object).map(|a| a + o + on.weapon * 4),
        WeaponReal(o, step) => attack(on.object).map(|a| a + o + on.weapon * step),
        Splash(o) | SplashReal(o) => attack(on.object).map(splash).filter(|s| *s != 0).map(|s| s + o),
        _ => None,
    }
}

fn get(cpu: &mut dyn Cpu, f: &Field, on: On) -> u32 {
    let mine = |code| own(on.object, code, on.weapon);
    match f.at {
        Word(_) | HeroWord(_) | WeaponWord(_) | Splash(_) => place(on, f.at).map_or(0, rd),
        RealAt(_) | HeroReal(_) | WeaponReal(..) | SplashReal(_) => place(on, f.at).map_or(0, |at| rd(at + 4)),
        Bit(at, bits, yes) => ((rd(on.object + at) & bits != 0) == yes) as u32,
        Rank(shift) => mover(cpu, on.object).map_or(0, |m| rd(m + RANKS) >> shift & 15),
        Data(at) if f.kind == Text => mine(f.code).unwrap_or_else(|| if at == ITEM_MODEL { type_model(cpu, on.object) } else { 0 }),
        Data(at) => mine(f.code).unwrap_or_else(|| data(cpu, on.object, at)),
        Seen(at) => mine(f.code).unwrap_or_else(|| seen(cpu, on.object, at)),
        Angle(at) => f32::from_bits(mine(f.code).unwrap_or_else(|| seen(cpu, on.object, at))).to_degrees().to_bits(),
        SeenList(at) => mine(f.code).unwrap_or_else(|| seen_list(cpu, on.object, at, on.weapon)),
        ByNative(get, _) => cpu.call(get, &[on.handle]),
        Own(get, _) => get(cpu, on),
        Tint(shift) => tint_of(cpu, on.object) >> shift & 0xFF,
        Attribute(which, how) if hero(on.object).is_some() => cpu.call(N_ATTRIBUTES[which].0, &[on.handle, (how == 2) as u32]),
        Once(at) => data(cpu, on.object, at),
        OnceSeen(at) => seen(cpu, on.object, at),
        Attribute(..) | Nothing => 0,
    }
}

/// A weapon's field of a unit, by its code (a text's place).
pub(super) fn of_weapon(cpu: &mut dyn Cpu, unit: u32, handle: u32, weapon: u32, code: u32) -> u32 {
    FIELDS.iter().find(|f| f.of == Weapon && f.code == code).map_or(0, |f| get(cpu, f, On { object: unit, handle, weapon }))
}

fn set(cpu: &mut dyn Cpu, f: &Field, on: On, to: u32) -> bool {
    let done = match f.at {
        Word(_) | HeroWord(_) | WeaponWord(_) | Splash(_) => place(on, f.at).map(|at| wr(at, to)).is_some(),
        RealAt(_) | HeroReal(_) | WeaponReal(..) | SplashReal(_) => place(on, f.at).map(|at| set_real(cpu, at, to)).is_some(),
        Bit(at, bits, yes) => {
            bit(on.object + at, bits, (to != 0) == yes);
            true
        }
        Rank(shift) => mover(cpu, on.object).map(|m| wr(m + RANKS, rd(m + RANKS) & !(15 << shift) | to << shift)).is_some(),
        Data(_) | Seen(_) => {
            keep(on.object, f.code, 0, to);
            true
        }
        Angle(_) => {
            keep(on.object, f.code, 0, f32::from_bits(to).to_radians().to_bits());
            true
        }
        SeenList(_) => {
            let has = attack(on.object).is_some();
            if has {
                keep(on.object, f.code, on.weapon, to);
            }
            has
        }
        ByNative(_, set) if f.kind == Real => {
            with_word(to, |t| cpu.call(set, &[on.handle, t]));
            true
        }
        ByNative(_, set) => {
            cpu.call(set, &[on.handle, to]);
            true
        }
        Own(_, set) => set(cpu, on, to),
        Tint(shift) => {
            let now = tint_of(cpu, on.object);
            set_tint(cpu, on, now & !(0xFF << shift) | to << shift)
        }
        Attribute(which, how) => set_attribute(cpu, on, which, how, to),
        Once(_) | OnceSeen(_) | Nothing => false,
    };
    if done {
        (f.after)(cpu, on.object);
    }
    done
}

/// Whether a field may be this (one of the type's alone: any number).
pub(super) fn allowed(of: Of, kind: Kind, code: u32, to: u32) -> bool {
    let f = FIELDS.iter().find(|f| f.code == code && f.of == of && f.kind == kind);
    may(f.map_or(Any, |f| f.may), kind, to)
}

fn may(may: May, kind: Kind, to: u32) -> bool {
    let v = f32::from_bits(to);
    match may {
        Plus if kind == Real => v >= 0.0 && v.is_finite(),
        Any => kind != Real || v.is_finite(),
        Plus => to as i32 >= 0,
        Within(from, most) => (from..=most).contains(&to),
        One(bits) => to & !bits == 0 && to.count_ones() < 2,
    }
}

/// A unit's type and its weapon, for a field that's the type's alone.
fn its_type(c: &mut Call, of: Of) -> Option<(u32, u32)> {
    let h = c.arg(0);
    let object = fast(c.cpu, if of == Item { ITEM_OF } else { UNIT_OF }, h, 0);
    if object == 0 {
        return None;
    }
    agent(c.cpu, id_of(object))?;
    let weapon = if of == Weapon { c.arg(2) } else { 0 };
    (weapon < 2).then(|| (rd(object + TYPE), weapon))
}

/// The field and the object of a native's arguments, for a weapon's its
/// index the third.
fn asked(c: &mut Call, of: Of, kind: Kind) -> Option<(&'static Field, On)> {
    let (handle, code) = (c.arg(0), c.arg(1));
    let weapon = if of == Weapon { c.arg(2) } else { 0 };
    let object = fast(c.cpu, if of == Item { ITEM_OF } else { UNIT_OF }, handle, 0);
    if object == 0 || weapon > 1 {
        return None;
    }
    agent(c.cpu, id_of(object))?;
    let f = FIELDS.iter().find(|f| f.code == code && f.of == of && f.kind == kind)?;
    Some((f, On { object, handle, weapon }))
}

fn get_field(c: &mut Call, of: Of, kind: Kind) -> u64 {
    let v = match asked(c, of, kind) {
        Some((f, on)) => get(c.cpu, f, on),
        None => {
            let code = c.arg(1);
            its_type(c, of).and_then(|(ty, weapon)| super::type_fields::of_type(c.cpu, ty, of, kind, code, weapon)).unwrap_or(0)
        }
    };
    (if kind == Bool { (v != 0) as u32 } else { v }) as u64
}

fn set_field(c: &mut Call, of: Of, kind: Kind) -> u64 {
    let Some((f, on)) = asked(c, of, kind) else { return 0 };
    let to = c.arg(if of == Weapon { 3 } else { 2 });
    let to = if kind == Real { rd(to) } else { to };
    (may(f.may, kind, to) && set(c.cpu, f, on, to)) as u64
}

const NAME: u32 = id(b"unam");
const PROPER_NAME: u32 = id(b"upro");
/// The lists of a type's abilities, where its record has them.
const LISTS: [(u32, u32); 2] = [(id(b"uabi"), 0x274), (id(b"uhab"), 0x280)];

/// The type's list of abilities, `uabi` or a hero's, `uhab`: "AInv,Ahar".
fn list(cpu: &mut dyn Cpu, unit: u32, at: u32) -> String {
    let r = record(cpu, UNITS, rd(unit + TYPE));
    if r == 0 { String::new() } else { chars(fast(cpu, CHARS, r + at, 0)) }
}

fn get_text(c: &mut Call, of: Of) -> u64 {
    let s = match asked(c, of, Text) {
        None => {
            let code = c.arg(1);
            let s = its_type(c, of).and_then(|(ty, weapon)| super::type_fields::text_of_type(c.cpu, ty, of, code, weapon));
            return super::frames::give_string(c.cpu, s.unwrap_or_default());
        }
        Some((f, on)) if f.code == PROPER_NAME && hero(on.object).is_none() => String::new(),
        // (The game's natives give a script's string.)
        Some((f, on)) if f.code == NAME || f.code == PROPER_NAME => {
            return c.cpu.call(if f.code == NAME { N_NAME } else { N_PROPER_NAME }, &[on.handle]) as u64;
        }
        Some((f, on)) => match LISTS.iter().find(|l| l.0 == f.code) {
            Some(l) => list(c.cpu, on.object, l.1),
            None => chars(get(c.cpu, f, on)),
        },
    };
    super::frames::give_string(c.cpu, &s)
}

fn set_text(c: &mut Call, of: Of) -> u64 {
    let Some((f, on)) = asked(c, of, Text) else { return 0 };
    if LISTS.iter().any(|l| l.0 == f.code) {
        return 0;
    }
    let s = c.arg(if of == Weapon { 3 } else { 2 });
    let s = super::frames::text(c.cpu, s);
    if f.code == NAME || f.code == PROPER_NAME {
        return super::reforged_units::name_it(c.cpu, on.object, &s, f.code == PROPER_NAME) as u64;
    }
    // (No model: the item can't be without one, a missile isn't made.)
    if s.is_empty() && (f.of != Unit) || f.of == Weapon && attack(on.object).is_none() {
        return 0;
    }
    if let Some(old) = keep(on.object, f.code, on.weapon, super::frames::guest_cstr(&s)) {
        heap::free(old);
    }
    (f.after)(c.cpu, on.object);
    1
}

// The game's questions of a type.

/// How one is answered: the type in ECX (in the FPU: `Fpu`; by weapons, the
/// index in EDX: `List`), or in EDX and where to in ECX (`Out`, two of them
/// `Pair`), the unit or item at hand; or the widget itself in ECX (`Its`,
/// `ItsOut`: where to on the stack); an attack in ECX, its weapon in use
/// (`Missile`, `MissileOut`). `Within`: the unit in ECX is whose all
/// within is asked.
#[derive(Clone, Copy)]
enum How {
    Int,
    Fpu,
    List,
    Out,
    Pair,
    Its,
    ItsOut,
    Missile,
    MissileOut,
    Bounty,
}

/// Where what's kept is asked for (each off till a field of its is set).
const QUESTIONS: &[(u32, u16, How, &[&[u8; 4]])] = &[
    (0x6F29_DD30, 0, How::Bounty, &[b"ubdi", b"ubsi", b"ubba"]),
    (0x6F29_DDD0, 0, How::Bounty, &[b"ulbd", b"ulbs", b"ulba"]),
    (0x6F29_B8C0, 0, How::Int, &[b"ubdi"]),
    (0x6F29_B8F0, 0, How::Int, &[b"ubsi"]),
    (0x6F29_B920, 0, How::Int, &[b"ubba"]),
    (0x6F29_B950, 0, How::Int, &[b"ulbd"]),
    (0x6F29_B980, 0, How::Int, &[b"ulbs"]),
    (0x6F29_B9B0, 0, How::Int, &[b"ulba"]),
    (0x6F29_BB80, 0, How::Int, &[b"ulev"]),
    (0x6F03_FD80, 4, How::ItsOut, &[b"ucpt"]),
    (0x6F29_BD30, 0, How::Out, &[b"ucpt"]),
    (0x6F03_FDA0, 4, How::ItsOut, &[b"ucbs"]),
    (0x6F29_BD70, 0, How::Out, &[b"ucbs"]),
    (0x6F29_F360, 4, How::ItsOut, &[b"udtm"]),
    (0x6F29_BDB0, 0, How::Out, &[b"udtm"]),
    (0x6F29_BDF0, 0, How::Int, &[b"uhrt"]),
    (0x6F29_F000, 4, How::ItsOut, &[b"usir"]),
    (0x6F29_C150, 0, How::Fpu, &[b"ufrd"]),
    (0x6F29_C2D0, 0, How::Int, &[b"utar"]),
    (0x6F29_C370, 0, How::Out, &[b"upri"]),
    (0x6F27_69B0, 0, How::Its, &[b"uarm"]),
    (0x6F32_D330, 0, How::Int, &[b"uept"]),
    (0x6F32_D350, 0, How::Fpu, &[b"uerd"]),
    (0x6F32_D2F0, 0, How::Fpu, &[b"umxp"]),
    (0x6F32_D310, 0, How::Fpu, &[b"umxr"]),
    (0x6F32_D070, 0, How::Fpu, &[b"ussc"]),
    (0x6F32_D090, 0, How::Fpu, &[b"uslz"]),
    (0x6F32_D250, 0, How::Pair, &[b"ushx", b"ushy"]),
    (0x6F32_D2A0, 0, How::Pair, &[b"ushw", b"ushh"]),
    (0x6F32_CBE0, 0, How::Int, &[b"ushr"]),
    (0x6F32_CC20, 0, How::Int, &[b"usew"]),
    (0x6F32_CCC0, 0, How::Int, &[b"unbm"]),
    (0x6F32_CD00, 0, How::Int, &[b"uhhb"]),
    (0x6F32_CD40, 0, How::Int, &[b"uhhm"]),
    (0x6F32_CD80, 0, How::Int, &[b"uhhd"]),
    (0x6F32_CDC0, 0, How::Int, &[b"uhom"]),
    (0x6F32_D010, 0, How::Int, &[b"uubs"]),
    (0x6F32_D030, 0, How::Int, &[b"ushu"]),
    (0x6F32_D150, 0, How::List, &[b"ua1m"]),
    (0x6F0C_68C0, 4, How::MissileOut, &[b"ua1z"]),
    (0x6F0C_68F0, 4, How::MissileOut, &[b"uma1"]),
    (0x6F0C_6920, 0, How::Missile, &[b"umh1"]),
    (0x6F2B_8C50, 0, How::Int, &[b"ilev"]),
    (0x6F2B_8C20, 0, How::Int, &[b"ipri"]),
    (0x6F2B_8D70, 0, How::Int, &[b"icid"]),
    // (With the light it stands in, as it's drawn.)
    (0x6F2B_8FE0, 0, How::Out, &[b"iclr"]),
    (0x6F2B_A0A0, 0, How::Its, &[b"iarm"]),
];

/// What's kept of the unit or item of that type that's in a register, or
/// whose bounty is counted.
fn whose(c: &Call, of: u32, code: u32, weapon: u32) -> Option<u32> {
    let within = IN.load(Ordering::Relaxed);
    kept(|k| {
        [within, c.eax, c.esi, c.edi, c.ebx, c.ebp, c.edx, c.ecx].into_iter().find_map(|p| {
            let id = *k.at.get(&p)?;
            (id_of(p) == id && (p == within || rd(p + TYPE) == of)).then_some(id)
        }).and_then(|id| k.values.get(&id)?.get(&(code, weapon)).copied())
    })
}

/// A value left in the FPU, as the game's functions of reals do.
pub(super) fn in_fpu(cpu: &mut dyn Cpu, v: u32) {
    static STUB: AtomicU32 = AtomicU32::new(0);
    let mut stub = STUB.load(Ordering::Relaxed);
    if stub == 0 {
        // fld dword [esp + 4]; ret
        let Ok(page) = mem::map(0, 0x1000, true) else { return };
        unsafe { mem::write(page, &[0xD9, 0x44, 0x24, 0x04, 0xC3]) };
        STUB.store(page, Ordering::Relaxed);
        stub = page;
    }
    cpu.call(stub, &[v]);
}

/// The game's own, with the registers as they were: a skin's hook under
/// this one looks for the unit there too.
fn go_on(c: &mut Call, original: u32, args: &[u32]) -> u32 {
    let r = hook::Regs32 { ecx: c.ecx, edx: c.edx, ebx: c.ebx, esi: c.esi, edi: c.edi };
    hook::call_regs_eax(c.cpu, original, c.eax, r, args)
}

fn answer(c: &mut Call, original: u32, pop: u16, how: How, codes: &[&[u8; 4]]) -> u32 {
    let args: Vec<u32> = (0..pop as u32 / 4).map(|i| c.arg(i)).collect();
    let code = id(codes[0]);
    let (ecx, edx) = (c.ecx, c.edx);
    match how {
        How::Bounty => {
            let was = IN.swap(ecx, Ordering::Relaxed);
            let r = go_on(c, original, &args);
            IN.store(was, Ordering::Relaxed);
            return r;
        }
        How::Pair => {
            let r = go_on(c, original, &args);
            for (i, code) in codes.iter().enumerate() {
                if let Some(v) = whose(c, edx, id(code), 0) {
                    wr(ecx + i as u32 * 4, v);
                }
            }
            return r;
        }
        _ => {}
    }
    let mine = match how {
        How::Int | How::Fpu => whose(c, ecx, code, 0),
        How::List => whose(c, ecx, code, edx),
        How::Out => whose(c, edx, code, 0),
        How::Missile | How::MissileOut => Some(rd(ecx + A_UNIT)).filter(|u| *u != 0).and_then(|u| own(u, code, rd(ecx + A_WEAPON))),
        _ => own(ecx, code, 0),
    };
    let Some(v) = mine else { return go_on(c, original, &args) };
    match how {
        How::Fpu => {
            in_fpu(c.cpu, v);
            0
        }
        How::Out => {
            wr(ecx, v);
            ecx
        }
        How::ItsOut | How::MissileOut => {
            wr(args[0], v);
            args[0]
        }
        // (No mark on the ground.)
        How::Int if code == id(b"uubs") && unsafe { mem::slice(v, 1)[0] } == 0 => 0,
        _ => v,
    }
}

// Another type taken.

fn is_text(code: u32) -> bool {
    FIELDS.iter().any(|f| f.code == code && f.kind == Text)
}

/// Nothing kept of the object: what was is freed.
fn drop_kept(widget: u32) {
    let old = kept(|k| {
        k.at.remove(&widget);
        k.values.remove(&id_of(widget))
    });
    for ((code, _), v) in old.unwrap_or_default() {
        if is_text(code) {
            heap::free(v);
        }
    }
}

fn changes(c: &mut Call, original: u32, args: u32, table: (u32, u32)) -> u32 {
    let (object, edx) = (c.ecx, c.edx);
    let args: Vec<u32> = (0..args).map(|i| c.arg(i)).collect();
    let other = args[0] != rd(object + TYPE) && record(c.cpu, table, args[0]) != 0;
    if other && kept(|k| k.values.contains_key(&id_of(object))) {
        let on = On { object, handle: 0, weapon: 0 };
        // The game goes by the difference of the types'.
        if own(object, DAY_SIGHT, 0).is_some() {
            let of_type = data(c.cpu, object, DAY_SIGHT_AT);
            set_sight(c.cpu, on, of_type);
        }
        let modelled = own(object, id(b"ifil"), 0).is_some();
        drop_kept(object);
        // (It sets no model where the types' are the same.)
        if modelled {
            model(c.cpu, object);
        }
    }
    hook::call_fast(c.cpu, original, object, edx, &args)
}

/// An item got another look (`BlzSetItemSkin`): that one's.
pub fn item_dressed(item: u32) {
    let id = id_of(item);
    let old = kept(|k| {
        let v = k.values.get_mut(&id)?;
        v.remove(&(self::id(b"isca"), 0));
        v.remove(&(ITEM_TINT, 0));
        v.remove(&(self::id(b"ifil"), 0))
    });
    old.map(heap::free);
}

// The hooks, the save.

/// Always there with anything kept.
const CHANGES: &[&[u8; 4]] = &[];

pub fn install(cpu: &mut dyn Cpu) {
    let mut put = |at: u32, pop: u16, codes: &'static [&'static [u8; 4]], f: Box<dyn Fn(&mut Call, u32) -> u32 + Send + Sync>| {
        let original = std::sync::Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, false) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                HOOKS.lock().unwrap().push((codes, sw));
            }
            Err(e) => log::error!("unit fields: the hook at {at:#x}: {e}"),
        }
    };
    for &(at, pop, how, codes) in QUESTIONS {
        put(at, pop, codes, Box::new(move |c, original| answer(c, original, pop, how, codes)));
    }
    put(UNIT_CHANGES, 40, CHANGES, Box::new(|c, original| changes(c, original, 10, UNITS)));
    put(ITEM_CHANGES, 4, CHANGES, Box::new(|c, original| changes(c, original, 1, ITEMS)));
}

/// What's kept that's seen of a unit or item with no question of the
/// game's after: shown anew once loaded.
const SHOWN: &[&[u8; 4]] = &[b"ifil", b"isca", b"iclr", b"ussc", b"uslz", b"ushx", b"ushy", b"ushw", b"ushh", b"ushr", b"usew", b"ushu", b"uubs"];

/// The hooks a kept field needs on.
fn switch(code: u32) {
    for (codes, sw) in HOOKS.lock().unwrap().iter() {
        if codes.is_empty() || codes.iter().any(|c| id(c) == code) {
            hook::set_switch(sw, true);
        }
    }
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    let k = KEPT.lock().unwrap().take();
    if let Some(k) = k {
        for ((code, _), v) in k.values.into_values().flatten() {
            if is_text(code) {
                heap::free(v);
            }
        }
        HOOKS.lock().unwrap().iter().for_each(|(_, s)| hook::set_switch(s, false));
    }
}

pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    kept(|k| {
        saved::u32(w, k.values.len() as u32);
        for (id, values) in &k.values {
            saved::u32(w, id.0);
            saved::u32(w, id.1);
            saved::u32(w, values.len() as u32);
            for ((code, weapon), v) in values {
                saved::u32(w, *code);
                saved::u32(w, *weapon);
                if is_text(*code) {
                    saved::bytes(w, chars(*v).as_bytes());
                } else {
                    saved::u32(w, *v);
                }
            }
        }
    })
}

pub fn load(cpu: &mut dyn Cpu, r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    forget();
    let mut all = Vec::new();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let mut values = Vec::new();
        for _ in 0..r.u32()? {
            let at = (r.u32()?, r.u32()?);
            let v = if is_text(at.0) { super::frames::guest_cstr(r.bytes()?) } else { r.u32()? };
            values.push((at, v));
        }
        all.push((id, values));
    }
    for (id, values) in all {
        // (One removed: nothing to keep.)
        let Some(object) = agent(cpu, id) else { continue };
        for ((code, weapon), v) in &values {
            keep(object, *code, *weapon, *v);
        }
        // The game's own load showed them by their types (a model first: it
        // takes the scale and the tint off).
        for code in SHOWN {
            if values.iter().any(|((c, _), _)| *c == self::id(code)) {
                (FIELDS.iter().find(|f| f.code == self::id(code)).unwrap().after)(cpu, object);
            }
        }
    }
    Ok(())
}

macro_rules! natives {
    ($($get:ident $set:ident $of:ident $kind:ident $letter:literal $handle:literal $index:literal $name:literal;)*) => {
        $(
            fn $get(c: &mut Call) -> u64 {
                natives!(@get c $of $kind)
            }

            fn $set(c: &mut Call) -> u64 {
                natives!(@set c $of $kind)
            }
        )*
        pub const NATIVES: &[Native] = &[
            $(
                Native { name: concat!("BlzGet", $name), signature: concat!("(H", $handle, "field;", $index, ")", $letter), handler: $get },
                Native { name: concat!("BlzSet", $name), signature: concat!("(H", $handle, "field;", $index, $letter, ")B"), handler: $set },
            )*
        ];
    };
    (@get $c:ident $of:ident Text) => { get_text($c, $of) };
    (@get $c:ident $of:ident $kind:ident) => { get_field($c, $of, Kind::$kind) };
    (@set $c:ident $of:ident Text) => { set_text($c, $of) };
    (@set $c:ident $of:ident $kind:ident) => { set_field($c, $of, Kind::$kind) };
}

natives! {
    unit_int set_unit_int Unit Int "I" "unit;Hunitinteger" "" "UnitIntegerField";
    unit_real set_unit_real Unit Real "R" "unit;Hunitreal" "" "UnitRealField";
    unit_bool set_unit_bool Unit Bool "B" "unit;Hunitboolean" "" "UnitBooleanField";
    unit_text set_unit_text Unit Text "S" "unit;Hunitstring" "" "UnitStringField";
    weapon_int set_weapon_int Weapon Int "I" "unit;Hunitweaponinteger" "I" "UnitWeaponIntegerField";
    weapon_real set_weapon_real Weapon Real "R" "unit;Hunitweaponreal" "I" "UnitWeaponRealField";
    weapon_bool set_weapon_bool Weapon Bool "B" "unit;Hunitweaponboolean" "I" "UnitWeaponBooleanField";
    weapon_text set_weapon_text Weapon Text "S" "unit;Hunitweaponstring" "I" "UnitWeaponStringField";
    item_int set_item_int Item Int "I" "item;Hiteminteger" "" "ItemIntegerField";
    item_real set_item_real Item Real "R" "item;Hitemreal" "" "ItemRealField";
    item_bool set_item_bool Item Bool "B" "item;Hitemboolean" "" "ItemBooleanField";
    item_text set_item_text Item Text "S" "item;Hitemstring" "" "ItemStringField";
}
