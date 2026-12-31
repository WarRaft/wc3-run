//! Reforged's natives of an ability type's texts, icons and places on the
//! command card (docs/reforged-api.md); of a unit's, item's, upgrade's type
//! too, which has a tooltip, an extended one, an icon and a place.
//!
//! The game reads a type's texts from its profile (the map's object data
//! over it) once, into a record all of the interface reads: an ability's
//! (`AbilityUIDef`), another type's (`UnitUIDef`). What's set is written
//! there. The records are the player's own: a set in a `GetLocalPlayer`
//! block changes nothing of the game's state. The game empties their tables
//! as a game begins; what was set is kept here for the save.

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::win::msvcr80::bytes;
use crate::{hook, mem, win::heap};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// A type's record, made of its profile when there's none (fastcall: the
/// id).
pub(super) const ABILITY_UI: u32 = 0x6F32_C8E0;
const OBJECT_UI: u32 = 0x6F32_C880;
/// Where an ability's data is (thiscall: 4 words filled; the id): one of
/// the game's by the 2nd and 3rd, of the map's by the 4th, else none.
const DATA_AT: u32 = 0x6F25_F5C0;
/// An ability's data (fastcall: the id), how many levels.
const ABILITY_DATA: u32 = 0x6F26_5ED0;
const LEVELS: u32 = 0x3C;

/// An ability's record: its places, its activated icon, its lists (room,
/// how many, where) of icons and texts by the level.
const PLACE: u32 = 0x50;
const ACTIVATED_PLACE: u32 = 0x58;
const ACTIVATED_ICON: u32 = 0x38;
const ICONS: u32 = 0xAC;
/// Another type's.
const OBJECT_NAMES: u32 = 0x24;
const OBJECT_ICONS: u32 = 0x244;
const OBJECT_PLACE: u32 = 0x250;
const OBJECT_TIPS: u32 = 0x258;
/// The icon the game gives an ability that has none.
pub(super) const NO_ICON: u32 = 0x6F93_7630;

/// A list given room (thiscall: the list; how many): of the profile's
/// texts, of texts the record owns (Storm's, freed with it).
const ROOM: u32 = 0x6F31_0E90;
const ROOM_OWNED: u32 = 0x6F31_0F90;
/// Storm's SMemAlloc (#401), SMemFree (#403) through Game.dll's imports.
const ALLOC: u32 = 0x6F6E_B5B2;
const FREE: u32 = 0x6F6E_B558;
const SOURCE: u32 = 0x6F93_8270;
/// A text's marks worked out (fastcall: the text, how long the result may
/// be; where to).
const MARKS: u32 = 0x6F30_B340;

/// The hint of a button that turns an ability off (thiscall: the ability;
/// the order): the first level's texts always. Its texts told (fastcall:
/// the id, the order; the tip, 0, the extended one, 0, 0, 0).
const ACTIVATED_HINT: u32 = 0x6F03_2290;
const TELL_HINT: u32 = 0x6F33_2B50;
const ANOTHER_HINT: u32 = 0xD0032;
const ABILITY_ID: u32 = 0x34;
const ABILITY_LEVEL: u32 = 0x50;

/// The panel of the one chosen made anew at the next frame (no
/// arguments; nothing without an interface).
const SHOW_AGAIN: u32 = 0x6F33_27F0;
pub(super) const GAME_UI: u32 = 0x6FAB_4F80;
/// The items' panel shown (fastcall): it keeps the type each place shows
/// (how many places, where: 8 bytes each), its icon changed with that only.
const ITEMS_SHOWN: u32 = 0x6F36_9930;
const ITEM_PLACES: u32 = 0x12C;
/// The heroes' icons at the left (the interface's; thiscall: it, 1), the
/// types they show kept too: the list of 7 (16 bytes each, a pointer to the
/// button's pointer at +8), a button's type.
const HEROES: u32 = 0x3DC;
const HEROES_SHOWN: u32 = 0x6F37_0A90;
const HERO_BUTTONS: u32 = 0x154;
const HERO_TYPE: u32 = 0x1C8;

/// A button given its place on the command card or the next free one
/// (thiscall: the card; the button): one outside the card is read as a
/// pointer of whatever is there.
const FREE_PLACE: u32 = 0x6F36_D3E0;
const BUTTON_X: u32 = 0x59C;
const BUTTON_Y: u32 = 0x5A0;

/// The interface's: the command card, filled anew at the next frame if so.
const CARD: u32 = 0x3C8;
const CARD_CHANGED: u32 = 0x27C;
/// The card's buttons, each made once of its type's record as it's first met
/// (`CommandCard_ButtonOf`): the first, where the next is told in one; what
/// of one is a button; its id (an ability's type), its order (a type's
/// rawcode for the buttons of types: what's trained, researched, learned),
/// its icon's path.
const CARD_FIRST: u32 = 0x16C;
const CARD_NEXT: u32 = 0x164;
const CARD_BUTTON: u32 = 0x1C;
const BUTTON_ID: u32 = 4;
const BUTTON_ORDER: u32 = 8;
const BUTTON_ICON: u32 = 0x5C8;
const LONGEST_PATH: usize = 0x104;

/// STRING_TEXT, STRING_OF: a script's string and its text.
const STRING_TEXT: u32 = 0x6F3B_AA40;
const STRING_OF: u32 = 0x6F3B_AA20;

/// What a type has.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u32)]
pub(super) enum What {
    Icon,
    ActivatedIcon,
    X,
    Y,
    ActivatedX,
    ActivatedY,
    Tip,
    Extended,
    ActivatedTip,
    ActivatedExtended,
    ResearchTip,
    ResearchExtended,
}
pub(super) use What::*;

const WHATS: [What; 12] = [Icon, ActivatedIcon, X, Y, ActivatedX, ActivatedY, Tip, Extended, ActivatedTip, ActivatedExtended, ResearchTip, ResearchExtended];

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Value {
    Text(Vec<u8>),
    Number(u32),
}

#[derive(Default)]
struct Kept {
    /// What was set: of a type, what, at which level.
    set: BTreeMap<(u32, What, u32), Value>,
    /// The guest's texts the records point to, one for each different text
    /// (as the script's own strings are kept); the last game's, freed a game
    /// later: its records may be there still.
    texts: HashMap<Vec<u8>, u32>,
    last: Vec<u32>,
    /// The card's buttons met by a set, by type, id and order: whether it's
    /// the one of turning off, none for one of neither's icon and place.
    turned: HashMap<(u32, u32, u32), Option<bool>>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
/// The hooks: an activated hint's, the items' panel's, a button's place's.
static HOOKS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());
/// A type's icon changed since the items' panel was last shown.
static ICON_CHANGED: AtomicBool = AtomicBool::new(false);

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(KEPT.lock().unwrap().get_or_insert_default())
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn guest(text: &[u8]) -> u32 {
    let at = heap::alloc(text.len() as u32 + 1);
    unsafe {
        mem::write(at, text);
        mem::write(at + text.len() as u32, &[0]);
    }
    at
}

/// The guest's one copy of a text.
pub(super) fn lasting(text: &[u8]) -> u32 {
    kept(|k| *k.texts.entry(text.to_vec()).or_insert_with(|| guest(text)))
}

/// A type's record.
#[derive(Clone, Copy)]
pub(super) enum Record {
    Ability { at: u32, levels: u32 },
    Object(u32),
}
pub(super) use Record::*;

fn record(cpu: &mut dyn Cpu, id: u32) -> Option<Record> {
    if id == 0 {
        return None;
    }
    let room = heap::alloc(16);
    (0..4).for_each(|i| wr(room + 4 * i, 0));
    hook::call_fast(cpu, DATA_AT, room, 0, &[id]);
    let ability = rd(room + 4) != 0 && rd(room + 8) != 0 || rd(room + 12) != 0;
    heap::free(room);
    if ability {
        let data = hook::call_fast(cpu, ABILITY_DATA, id, 0, &[]);
        let levels = if data == 0 { 0 } else { rd(data + LEVELS) };
        let at = hook::call_fast(cpu, ABILITY_UI, id, 0, &[]);
        return (at != 0).then_some(Ability { at, levels: levels.clamp(1, 10_000) });
    }
    let at = hook::call_fast(cpu, OBJECT_UI, id, 0, &[]);
    // No such type: a record of nothing.
    (at != 0 && [OBJECT_NAMES, OBJECT_ICONS, OBJECT_TIPS].iter().any(|l| rd(at + l + 4) != 0)).then_some(Object(at))
}

/// A record's list of texts, and whether they're its own (marks worked
/// out).
fn list(r: Record, what: What) -> Option<(u32, bool)> {
    Some(match (r, what) {
        (Ability { at, .. }, Icon) => (at + ICONS, false),
        (Ability { at, .. }, ResearchTip) => (at + 0x124, false),
        (Ability { at, .. }, Tip) => (at + 0x130, false),
        (Ability { at, .. }, ActivatedTip) => (at + 0x13C, false),
        (Ability { at, .. }, ResearchExtended) => (at + 0x148, true),
        (Ability { at, .. }, Extended) => (at + 0x154, true),
        (Ability { at, .. }, ActivatedExtended) => (at + 0x160, true),
        (Object(at), Icon) => (at + OBJECT_ICONS, false),
        (Object(at), Tip) => (at + OBJECT_TIPS, false),
        (Object(at), Extended) => (at + 0x264, true),
        _ => return None,
    })
}

/// One for a type, whatever the level: an icon; a text of learning, which
/// the game shows the first of at any level.
fn of_any_level(what: What) -> bool {
    matches!(what, Icon | ActivatedIcon | ResearchTip | ResearchExtended)
}

fn number_at(r: Record, what: What) -> Option<u32> {
    Some(match (r, what) {
        (Ability { at, .. }, X) => at + PLACE,
        (Ability { at, .. }, Y) => at + PLACE + 4,
        (Ability { at, .. }, ActivatedX) => at + ACTIVATED_PLACE,
        (Ability { at, .. }, ActivatedY) => at + ACTIVATED_PLACE + 4,
        (Object(at), X) => at + OBJECT_PLACE,
        (Object(at), Y) => at + OBJECT_PLACE + 4,
        _ => return None,
    })
}

/// The text of a type, by the guest's pointer, 0 for none.
pub(super) fn text_of(r: Record, what: What, level: u32) -> u32 {
    if what == ActivatedIcon {
        let Ability { at, .. } = r else { return 0 };
        return Some(rd(at + ACTIVATED_ICON)).filter(|p| *p != NO_ICON).unwrap_or(0);
    }
    let Some((l, _)) = list(r, what) else { return 0 };
    let n = rd(l + 4);
    let level = if of_any_level(what) { 0 } else { level };
    let most = if let Ability { levels, .. } = r { n.max(levels) } else { n };
    // (Fewer texts than levels: the last one's, as the game shows.)
    if n == 0 || level >= most { 0 } else { rd(rd(l + 8) + level.min(n - 1) * 4) }
}

/// The parts of a text: marks of the game's (`<AHhb,DataA1>`, a third part
/// `%`, `.` or `+`) and what's between; anything else in `<` stays as it
/// is (the game's own function overruns its buffers on it).
fn parts(text: &[u8]) -> Vec<(bool, &[u8])> {
    let is_mark = |t: &[u8]| {
        let p: Vec<&[u8]> = t.split(|c| *c == b',').collect();
        (p.len() == 2 || p.len() == 3 && matches!(p[2], b"%" | b"." | b"+")) && p[..2].iter().all(|p| (1..60).contains(&p.len()) && !p.contains(&b'<'))
    };
    let (mut out, mut from, mut i) = (Vec::new(), 0, 0);
    while i < text.len() {
        if text[i] == b'<'
            && let Some(n) = text[i..].iter().position(|c| *c == b'>')
            && is_mark(&text[i + 1..i + n])
        {
            if from < i {
                out.push((false, &text[from..i]));
            }
            out.push((true, &text[i..=i + n]));
            i += n + 1;
            from = i;
        } else {
            i += 1;
        }
    }
    if from < text.len() {
        out.push((false, &text[from..]));
    }
    out
}

/// A text with its marks worked out, as the game does making a record.
pub(super) fn worked_out(cpu: &mut dyn Cpu, text: &[u8]) -> Vec<u8> {
    const LONGEST: u32 = 64;
    let mut out = Vec::new();
    for (mark, part) in parts(text) {
        if mark {
            let (from, to) = (guest(part), heap::alloc(LONGEST + 1));
            hook::call_fast(cpu, MARKS, from, LONGEST, &[to]);
            out.extend_from_slice(bytes(to));
            heap::free(from);
            heap::free(to);
        } else {
            out.extend_from_slice(part);
        }
    }
    out
}

/// A text the record frees with itself.
fn storms(cpu: &mut dyn Cpu, text: &[u8]) -> u32 {
    let at = hook::call_fast(cpu, ALLOC, 0, 0, &[text.len() as u32 + 1, SOURCE, 0x372, 0]);
    if at != 0 {
        unsafe {
            mem::write(at, text);
            mem::write(at + text.len() as u32, &[0]);
        }
    }
    at
}

fn put_text(cpu: &mut dyn Cpu, r: Record, what: What, level: u32, text: &[u8]) -> bool {
    if what == ActivatedIcon {
        let Ability { at, .. } = r else { return false };
        wr(at + ACTIVATED_ICON, lasting(text));
        return true;
    }
    let Some((l, owned)) = list(r, what) else { return false };
    let had = rd(l + 4);
    // An ability's texts one a level from the first set, another type's as
    // many as it has.
    let n = match r {
        Ability { levels, .. } if !of_any_level(what) => had.max(levels),
        _ => had.max(1),
    };
    if !of_any_level(what) && level >= n {
        return false;
    }
    let text = if owned { worked_out(cpu, text) } else { text.to_vec() };
    if n > had {
        // The levels without one: the last one's, as the game shows; the
        // new one where there was none.
        let last = if had == 0 { 0 } else { rd(rd(l + 8) + (had - 1) * 4) };
        hook::call_fast(cpu, if owned { ROOM_OWNED } else { ROOM }, l, 0, &[n]);
        if rd(l + 8) == 0 {
            return false;
        }
        for i in had..n {
            let t = match (owned, last) {
                (false, 0) => lasting(&text),
                (false, _) => last,
                (true, 0) if had == 0 => storms(cpu, &text),
                (true, 0) => 0,
                (true, _) => storms(cpu, bytes(last)),
            };
            wr(rd(l + 8) + i * 4, t);
        }
        wr(l + 4, n);
    }
    let all = if of_any_level(what) { 0..n } else { level..level + 1 };
    for i in all {
        let at = rd(l + 8) + i * 4;
        if owned {
            let (old, new) = (rd(at), storms(cpu, &text));
            wr(at, new);
            if old != 0 {
                hook::call_fast(cpu, FREE, 0, 0, &[old, SOURCE, 0x372, 0]);
            }
        } else {
            wr(at, lasting(&text));
        }
    }
    true
}

/// An icon and a place as a type's record has them: its button's, or that of
/// turning it off.
fn face(r: Record, turned: bool) -> (Vec<u8>, [u32; 2]) {
    let icon = match text_of(r, if turned { ActivatedIcon } else { Icon }, 0) {
        0 if turned => Vec::new(),
        0 => bytes(NO_ICON).to_vec(),
        at => bytes(at).to_vec(),
    };
    let place = if turned { [ActivatedX, ActivatedY] } else { [X, Y] };
    (icon, place.map(|w| number_at(r, w).map_or(0, rd)))
}

/// The card's buttons of a type made already, and whether each is the one of
/// turning off (told by its icon and place, before they're changed).
fn buttons(id: u32, r: Record) -> Vec<(u32, bool)> {
    let ui = rd(GAME_UI);
    let card = if ui == 0 { 0 } else { rd(ui + CARD) };
    let mut out = Vec::new();
    if card == 0 {
        return out;
    }
    let mut at = rd(card + CARD_FIRST);
    while at as i32 > 0 {
        let button = at + CARD_BUTTON;
        let key = (rd(button + BUTTON_ID), rd(button + BUTTON_ORDER));
        // (An ability's by its order is the learn menu's, with its own icon.)
        if key.0 == id || key.1 == id && matches!(r, Object(_)) {
            let now = (bytes(button + BUTTON_ICON).to_vec(), [rd(button + BUTTON_X), rd(button + BUTTON_Y)]);
            let of = || [false, true].into_iter().find(|t| now == face(r, *t));
            if let Some(turned) = kept(|k| *k.turned.entry((id, key.0, key.1)).or_insert_with(of)) {
                out.push((button, turned));
            }
            log::debug!("texts: a button of {id:#x}: {key:x?}, {now:x?}");
        }
        at = rd(rd(card + CARD_NEXT).wrapping_add(at) + 4);
    }
    out
}

/// A button made already given its type's icon or place.
fn put_button(r: Record, what: What, button: u32, turned: bool) {
    if turned != matches!(what, ActivatedIcon | ActivatedX | ActivatedY) {
        return;
    }
    let (icon, [x, y]) = face(r, turned);
    match what {
        Icon | ActivatedIcon => {
            let icon = &icon[..icon.len().min(LONGEST_PATH - 1)];
            unsafe {
                mem::write(button + BUTTON_ICON, icon);
                mem::write(button + BUTTON_ICON + icon.len() as u32, &[0]);
            }
        }
        X | ActivatedX => wr(button + BUTTON_X, x),
        _ => wr(button + BUTTON_Y, y),
    }
}

/// What's set of a type; whether there's such a thing.
fn put(cpu: &mut dyn Cpu, id: u32, what: What, level: u32, value: &Value) -> bool {
    let Some(r) = record(cpu, id) else { return false };
    let made = if matches!(what, Icon | ActivatedIcon | X | Y | ActivatedX | ActivatedY) { buttons(id, r) } else { Vec::new() };
    let done = match value {
        Value::Text(t) => put_text(cpu, r, what, level, t),
        Value::Number(n) => number_at(r, what).map(|at| wr(at, *n)).is_some(),
    };
    if done {
        made.iter().for_each(|&(button, turned)| put_button(r, what, button, turned));
        if what == Icon && matches!(r, Object(_)) {
            ICON_CHANGED.store(true, Ordering::Relaxed);
        }
        switch(true);
        super::reforged_fields::type_changed(cpu, id);
    }
    done
}

/// What's on the screen now shown again: the command card, the items, the
/// heroes' icons.
pub(super) fn show_again(cpu: &mut dyn Cpu, what: What) {
    hook::call_fast(cpu, SHOW_AGAIN, 0, 0, &[]);
    let ui = rd(GAME_UI);
    if ui != 0 {
        wr(ui + CARD_CHANGED, 1);
    }
    let heroes = if ui == 0 { 0 } else { rd(ui + HEROES) };
    if what != Icon || heroes == 0 || !ICON_CHANGED.load(Ordering::Relaxed) {
        return;
    }
    let list = rd(heroes + HERO_BUTTONS);
    for i in 0..if list == 0 { 0 } else { 7 } {
        let button = rd(list + 8 + i * 16);
        if button != 0 && rd(button) != 0 {
            wr(rd(button) + HERO_TYPE, 0);
        }
    }
    hook::call_fast(cpu, HEROES_SHOWN, heroes, 0, &[1]);
}

/// A native's set: the type its first argument.
fn set(c: &mut Call, what: What, level: u32, value: Value) -> u64 {
    let id = c.arg(0);
    set_type(c.cpu, id, what, level, value);
    0
}

pub(super) fn set_type(cpu: &mut dyn Cpu, id: u32, what: What, level: u32, value: Value) -> bool {
    let done = put(cpu, id, what, level, &value);
    if done {
        let level = if of_any_level(what) { 0 } else { level };
        kept(|k| k.set.insert((id, what, level), value));
        show_again(cpu, what);
    }
    done
}

/// What of an ability's these natives have, by its place in the record.
pub(super) fn what_of(at: Option<u32>) -> Option<What> {
    let r = Ability { at: 0, levels: 1 };
    let at = at?;
    WHATS.into_iter().find(|w| list(r, *w).map(|l| l.0).or(number_at(r, *w)).or((*w == ActivatedIcon).then_some(ACTIVATED_ICON)) == Some(at))
}

/// The whole of a record's list of the profile's texts (not one it owns).
pub(super) fn put_list(cpu: &mut dyn Cpu, list: u32, all: &[&[u8]]) {
    let n = all.len() as u32;
    if n > rd(list) || rd(list + 8) == 0 {
        hook::call_fast(cpu, ROOM, list, 0, &[n.max(1)]);
    }
    if rd(list + 8) != 0 {
        wr(list + 4, n);
        all.iter().enumerate().for_each(|(i, t)| wr(rd(list + 8) + 4 * i as u32, lasting(t)));
    }
}

fn argument(c: &mut Call, n: u32) -> Value {
    let id = c.arg(n);
    let at = c.cpu.call(STRING_TEXT, &[id]);
    Value::Text(bytes(at).to_vec())
}

fn get_text<const W: usize>(c: &mut Call) -> u64 {
    let (id, level) = (c.arg(0), if matches!(WHATS[W], Icon | ActivatedIcon) { 0 } else { c.arg(1) });
    let at = record(c.cpu, id).map_or(0, |r| text_of(r, WHATS[W], level));
    if at != 0 {
        return hook::call_fast(c.cpu, STRING_OF, at, 0, &[]) as u64;
    }
    crate::game::frames::give_string(c.cpu, "")
}

fn set_text<const W: usize>(c: &mut Call) -> u64 {
    let (value, level) = (argument(c, 1), c.arg(2));
    set(c, WHATS[W], level, value)
}

fn set_icon<const W: usize>(c: &mut Call) -> u64 {
    let value = argument(c, 1);
    set(c, WHATS[W], 0, value)
}

fn get_number<const W: usize>(c: &mut Call) -> u64 {
    let id = c.arg(0);
    record(c.cpu, id).and_then(|r| number_at(r, WHATS[W])).map_or(0, rd) as u64
}

fn set_number<const W: usize>(c: &mut Call) -> u64 {
    let value = Value::Number(c.arg(1));
    set(c, WHATS[W], 0, value)
}

// The hooks, the save.

/// The hint of turning off, the texts those of the ability's level.
fn on_activated_hint(c: &mut Call, original: u32) -> u32 {
    let (ability, edx, order) = (c.ecx, c.edx, c.arg(0));
    let r = hook::call_fast(c.cpu, original, ability, edx, &[order]);
    let (id, level) = (rd(ability + ABILITY_ID), rd(ability + ABILITY_LEVEL));
    let own = super::reforged_fields::record_of(ability).is_some();
    if order != ANOTHER_HINT
        && (level != 0 || own)
        && let Some(record @ Ability { .. }) = super::reforged_fields::record_of(ability).or_else(|| record(c.cpu, id))
    {
        let (tip, extended) = (text_of(record, ActivatedTip, level), text_of(record, ActivatedExtended, level));
        if tip != 0 {
            hook::call_fast(c.cpu, TELL_HINT, id, order, &[tip, 0, extended, 0, 0, 0]);
        }
    }
    r
}

fn on_items_shown(c: &mut Call, original: u32) -> u32 {
    let (panel, edx) = (c.ecx, c.edx);
    if ICON_CHANGED.swap(false, Ordering::Relaxed) {
        let (n, at) = (rd(panel + ITEM_PLACES), rd(panel + ITEM_PLACES + 4));
        (0..if at == 0 { 0 } else { n.min(6) }).for_each(|i| wr(at + i * 8, 0));
    }
    hook::call_fast(c.cpu, original, panel, edx, &[])
}

/// A place outside the card (0, -11: maps hide a button so): no button.
fn on_free_place(c: &mut Call, original: u32) -> u32 {
    let (card, edx, button) = (c.ecx, c.edx, c.arg(0));
    if rd(button + BUTTON_X) > 3 || rd(button + BUTTON_Y) > 2 {
        return 0;
    }
    hook::call_fast(c.cpu, original, card, edx, &[button])
}

type Around = fn(&mut Call, u32) -> u32;

/// Off till something is set.
const AROUND: &[(u32, u16, Around)] = &[(ACTIVATED_HINT, 4, on_activated_hint), (ITEMS_SHOWN, 0, on_items_shown), (FREE_PLACE, 4, on_free_place)];

pub fn install(cpu: &mut dyn Cpu) {
    for &(at, pop, f) in AROUND {
        let original = std::sync::Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, false) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                HOOKS.lock().unwrap().push(sw);
            }
            Err(e) => log::error!("texts: the hook at {at:#x}: {e}"),
        }
    }
}

pub(super) fn switch(on: bool) {
    HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    if let Some(k) = KEPT.lock().unwrap().as_mut() {
        k.set.clear();
        k.turned.clear();
        let now = k.texts.drain().map(|(_, t)| t).collect();
        for t in std::mem::replace(&mut k.last, now) {
            heap::free(t);
        }
        switch(false);
    }
    ICON_CHANGED.store(false, Ordering::Relaxed);
}

pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    kept(|k| {
        saved::u32(w, k.set.len() as u32);
        for ((id, what, level), value) in &k.set {
            saved::u32(w, *id);
            saved::u32(w, *what as u32);
            saved::u32(w, *level);
            match value {
                Value::Text(t) => saved::bytes(w, t),
                Value::Number(n) => saved::bytes(w, &n.to_le_bytes()),
            }
        }
    })
}

pub fn load(cpu: &mut dyn Cpu, r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let (id, what, level) = (r.u32()?, r.u32()?, r.u32()?);
        let what = *WHATS.get(what as usize).ok_or("a type's text of an unknown kind")?;
        let b = r.bytes()?;
        let value = match what {
            X | Y | ActivatedX | ActivatedY => Value::Number(u32::from_le_bytes(b.try_into().map_err(|_| "a type's place cut")?)),
            _ => Value::Text(b.to_vec()),
        };
        if put(cpu, id, what, level, &value) {
            kept(|k| k.set.insert((id, what, level), value));
        }
    }
    Ok(())
}

macro_rules! by {
    ($f:ident, $w:ident) => {
        $f::<{ $w as usize }>
    };
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzGetAbilityIcon", signature: "(I)S", handler: by!(get_text, Icon) },
    Native { name: "BlzSetAbilityIcon", signature: "(IS)V", handler: by!(set_icon, Icon) },
    Native { name: "BlzGetAbilityActivatedIcon", signature: "(I)S", handler: by!(get_text, ActivatedIcon) },
    Native { name: "BlzSetAbilityActivatedIcon", signature: "(IS)V", handler: by!(set_icon, ActivatedIcon) },
    Native { name: "BlzGetAbilityPosX", signature: "(I)I", handler: by!(get_number, X) },
    Native { name: "BlzSetAbilityPosX", signature: "(II)V", handler: by!(set_number, X) },
    Native { name: "BlzGetAbilityPosY", signature: "(I)I", handler: by!(get_number, Y) },
    Native { name: "BlzSetAbilityPosY", signature: "(II)V", handler: by!(set_number, Y) },
    Native { name: "BlzGetAbilityActivatedPosX", signature: "(I)I", handler: by!(get_number, ActivatedX) },
    Native { name: "BlzSetAbilityActivatedPosX", signature: "(II)V", handler: by!(set_number, ActivatedX) },
    Native { name: "BlzGetAbilityActivatedPosY", signature: "(I)I", handler: by!(get_number, ActivatedY) },
    Native { name: "BlzSetAbilityActivatedPosY", signature: "(II)V", handler: by!(set_number, ActivatedY) },
    Native { name: "BlzGetAbilityTooltip", signature: "(II)S", handler: by!(get_text, Tip) },
    Native { name: "BlzSetAbilityTooltip", signature: "(ISI)V", handler: by!(set_text, Tip) },
    Native { name: "BlzGetAbilityExtendedTooltip", signature: "(II)S", handler: by!(get_text, Extended) },
    Native { name: "BlzSetAbilityExtendedTooltip", signature: "(ISI)V", handler: by!(set_text, Extended) },
    Native { name: "BlzGetAbilityActivatedTooltip", signature: "(II)S", handler: by!(get_text, ActivatedTip) },
    Native { name: "BlzSetAbilityActivatedTooltip", signature: "(ISI)V", handler: by!(set_text, ActivatedTip) },
    Native { name: "BlzGetAbilityActivatedExtendedTooltip", signature: "(II)S", handler: by!(get_text, ActivatedExtended) },
    Native { name: "BlzSetAbilityActivatedExtendedTooltip", signature: "(ISI)V", handler: by!(set_text, ActivatedExtended) },
    Native { name: "BlzGetAbilityResearchTooltip", signature: "(II)S", handler: by!(get_text, ResearchTip) },
    Native { name: "BlzSetAbilityResearchTooltip", signature: "(ISI)V", handler: by!(set_text, ResearchTip) },
    Native { name: "BlzGetAbilityResearchExtendedTooltip", signature: "(II)S", handler: by!(get_text, ResearchExtended) },
    Native { name: "BlzSetAbilityResearchExtendedTooltip", signature: "(ISI)V", handler: by!(set_text, ResearchExtended) },
];

#[cfg(test)]
#[path = "reforged_texts.test.rs"]
mod tests;
