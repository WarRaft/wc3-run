//! Reforged's natives of items' texts, icons and colours, of skins and of
//! the interface's race (docs/reforged-api.md). An item's own texts, a
//! skin, a player's interface are kept here, by the item's or unit's
//! number that a save keeps, and go in the save with ours. The game asks
//! for a type's texts and looks by the type alone: asked with an item or a
//! unit of ours at hand (in a register, where every such place has it), it
//! gets the item's own, the skin's. A null item or unit, or one removed,
//! does nothing (0, "").

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem, win::heap};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// Game.dll's: a unit, an item, a player by its handle, 0 for none
/// (fastcall); an agent's record by its two numbers, its kind, whether
/// it's gone, its object; the game, its local player's number.
const UNIT_OF: u32 = 0x6F3B_DCB0;
const ITEM_OF: u32 = 0x6F3B_EB50;
const PLAYER_OF: u32 = 0x6F3B_D4D0;
const AGENT: u32 = 0x6F03_FA30;
const AN_AGENT: u32 = u32::from_be_bytes(*b"+agl");
const GAME: u32 = 0x6FAB_65F4;
const LOCAL_PLAYER: u32 = 0x28;
const PLAYER_NUMBER: u32 = 0x30;

/// A widget's: its numbers as an agent, its flags (1: hidden), its sprite,
/// its type. A unit's: its flags (0x100 dead), its tint (what
/// `SetUnitVertexColor` writes too), the animation it plays. An item's
/// owner, by its numbers.
const NUMBERS: u32 = 0xC;
const WIDGET: u32 = 0x20;
const SPRITE: u32 = 0x28;
const TYPE: u32 = 0x30;
const FLAGS: u32 = 0x5C;
const TINT: u32 = 0x2D4;
const ANIMATION: u32 = 0x2E0;
const HOLDER: u32 = 0x8C;
/// Methods: its player's number, its model set (the file, 1: what's
/// attached taken off), an animation played (its number, flags, 1; a
/// number in the FPU).
const M_OWNER: u32 = 0x64;
const M_MODEL: u32 = 0x88;
const M_ANIMATE: u32 = 0x8C;

/// A type's look, of units' and items' alike (fastcall: the type; 0 for
/// one unknown): its model, its tint, its scale.
const LOOK: u32 = 0x6F32_C880;
const LOOK_MODEL: u32 = 0x6F32_CFD0;
const LOOK_TINT: u32 = 0xAC;
const LOOK_SCALE: u32 = 0xB0;
/// A type's record of units' data, of items': the table's, the hash
/// (fastcall: where the type is), the record (thiscall: the table; the
/// hash, where the type is). An item's model (a string), scale, tint.
const HASH: u32 = 0x6F4C_8520;
const UNITS: (u32, u32) = (0x6FAB_445C, 0x6F29_A8C0);
const ITEMS: (u32, u32) = (0x6FAB_4BCC, 0x6F2B_88A0);
const BLEND: u32 = 0x218;
const ITEM_MODEL: u32 = 0x84;
const ITEM_SCALE: u32 = 0x90;
const ITEM_TINT: u32 = 0x94;
const CHARS: u32 = 0x6F4C_4660;

/// A sprite's scale (thiscall: a real), its place in the sprite; the
/// time between two animations (thiscall: a real); its tint (fastcall:
/// the sprite, 0; the colour).
const SET_SCALE: u32 = 0x6F4D_3190;
const SCALE: u32 = 0xE8;
const SET_BLEND: u32 = 0x6F4D_3070;
const SET_TINT: u32 = 0x6F4D_3220;
/// A widget given a player's colour (thiscall: the player, the colour).
const SET_COLOR: u32 = 0x6F26_B890;
/// A unit's shadow (thiscall: whether, 0), its type's words of animations
/// taken off and put (thiscall: the type), its mark on the ground, its
/// circles (thiscall: -1), its bar of life (fastcall).
const SHADOW: u32 = 0x6F28_3830;
const WORDS_OFF: u32 = 0x6F28_5950;
const WORDS_ON: u32 = 0x6F28_5910;
const UBERSPLAT: u32 = 0x6F28_E170;
const CIRCLES: u32 = 0x6F29_6C40;
const LIFE_BAR: u32 = 0x6F37_98B0;
/// A unit becomes another type (thiscall: the type, 9 more), an item
/// (thiscall: the type).
const UNIT_CHANGES: u32 = 0x6F2A_1F20;
const ITEM_CHANGES: u32 = 0x6F2B_91D0;

/// What's shown of a unit made anew (fastcall: the unit), of all chosen
/// (fastcall: 0). The interface (fastcall: 1, 0), its portrait, the type
/// the portrait shows.
const SHOW_AGAIN: u32 = 0x6F26_FE20;
const SHOW_ALL: u32 = 0x6F33_2700;
const UI: u32 = 0x6F30_0710;
const PORTRAIT: u32 = 0x3F4;
const PORTRAIT_TYPE: u32 = 0x23C;

/// A type's texts (fastcall: the type, which; the hint's one more).
const NAME: u32 = 0x6F32_DBE0;
const DESCRIPTION: u32 = 0x6F32_D0F0;
const TIP: u32 = 0x6F32_DCF0;
const UBERTIP: u32 = 0x6F32_DD30;
const ART: u32 = 0x6F32_DCB0;
/// A type's looks asked for by the type in ECX, in EDX (where to in ECX).
const LOOKS: &[u32] = &[
    0x6F32_CFD0, 0x6F32_CFF0, 0x6F32_D010, 0x6F32_D030, 0x6F32_D050, 0x6F32_D070, 0x6F32_D090, 0x6F32_CBE0, 0x6F32_CC20,
    0x6F32_D2F0, 0x6F32_D310, 0x6F32_D330, 0x6F32_D350, 0x6F32_D3C0, 0x6F32_D3E0, 0x6F32_D460, 0x6F32_D400, 0x6F32_D4A0,
    0x6F32_D420, 0x6F32_D4E0, 0x6F32_DC30,
];
const LOOKS_OUT: &[u32] = &[0x6F32_D250, 0x6F32_D2A0, 0x6F32_D390];
/// A type's sounds (its type in EAX).
const SOUNDS: u32 = 0x6F31_B800;
/// The inventory's bar shown (fastcall: it): its slots, how many, each
/// the type whose icon it shows and the button; the item is at 0x1C of
/// its stack. The hint over what's under the mouse (thiscall: it; what).
const INVENTORY: u32 = 0x6F36_9930;
const SLOTS: u32 = 0x12C;
const SLOT: u32 = 0x130;
const BAR_ITEM: u32 = 0x1C;
/// The icon of a unit chosen (thiscall: it; the type, 2 more; the unit in
/// it), one's place among many (thiscall: it; the unit, whether it's the
/// one whose commands are shown) and in a transport (the unit, 3 more; both
/// with the type they show: made anew only for another). The heroes' bar in the
/// interface: made anew (thiscall: it, whether when hidden too), its 7
/// places in 16 bytes each, a button's type.
const ICON: u32 = 0x6F34_AEA0;
const ICON_UNIT: u32 = 0x6A0;
const PLACE: u32 = 0x6F35_5540;
const CARGO_PLACE: u32 = 0x6F34_E680;
const PLACE_TYPE: u32 = 0x128;
const HEROES: u32 = 0x3DC;
const HEROES_AGAIN: u32 = 0x6F37_0A90;
const HEROES_PLACES: u32 = 0x154;
const HERO_TYPE: u32 = 0x1C8;
const HINT: u32 = 0x6F35_B970;
const HINTED: u32 = 0x124;
/// `GetItemName`, `CreateItem`, `CreateUnit`.
const N_ITEM_NAME: u32 = 0x6F3C_4E90;
const N_CREATE_ITEM: u32 = 0x6F3B_B9A0;
const N_CREATE_UNIT: u32 = 0x6F3C_5230;

/// The interface's race: the player's own taken (fastcall: the game), one
/// set by its name in war3skins.txt (fastcall), what it has for a key
/// (fastcall: the key, 0).
const OWN_RACE: u32 = 0x6F3A_2840;
/// A save's game loaded (thiscall: the game; the save: where its bytes at
/// hand are, from which one, how many there are, the one to be read), its
/// interface made before our part's read. Bytes got at hand (thiscall: the
/// save; from which, how many).
const LOAD: u32 = 0x6F3B_0B70;
const BYTES: u32 = 4;
const BYTES_FROM: u32 = 8;
const BYTES_END: u32 = 0x10;
const BYTES_NEXT: u32 = 0x14;
const READABLE: u32 = 0x6F4C_2B30;
/// Before the interfaces in a save, to be found by.
const MARK: &[u8] = b"wc3run:interface";
const SET_RACE: u32 = 0x6F31_F510;
const SKIN_PATH: u32 = 0x6F31_F530;
/// The races by `racepreference`, the game's own strings of their names
/// (it keeps the pointer).
const RACES: &[(u32, u32)] = &[(1, 0x6F93_7350), (2, 0x6F93_734C), (4, 0x6F93_7340), (8, 0x6F93_7338), (16, 0x6F93_7330)];

/// A unit or an item by what a save keeps of it.
type Id = (u32, u32);

/// An item's texts: its name, the hint's title and text, its description,
/// its icon.
const TEXTS: usize = 5;
const OWN_NAME: usize = 0;
const OWN_TITLE: usize = 1;
const OWN_TEXT: usize = 2;
const OWN_DESCRIPTION: usize = 3;
const OWN_ICON: usize = 4;

#[derive(Default)]
struct Kept {
    /// The guest's text, 0 where the type's.
    texts: HashMap<Id, [u32; TEXTS]>,
    /// The types whose looks units and items have.
    skins: HashMap<Id, u32>,
    /// Items' colours.
    colors: HashMap<Id, u32>,
    /// Those of the above by where they are.
    at: HashMap<u32, Id>,
}

/// Players' interfaces, `racepreference` by the player's number, and the
/// map that asked: its `config` does, before it's opened again to be
/// played.
static RACE: Mutex<Option<(PathBuf, HashMap<u32, u32>)>> = Mutex::new(None);

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
static HOOKS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());
/// The inventory's bar is being shown.
static IN_BAR: AtomicU32 = AtomicU32::new(0);
/// The unit whose icon is being shown.
static IN_ICON: AtomicU32 = AtomicU32::new(0);
/// The hint over an item is to be shown anew.
static HINT_AGAIN: AtomicU32 = AtomicU32::new(0);

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    f(KEPT.lock().unwrap().get_or_insert_default())
}

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn chars(at: u32) -> String {
    if at == 0 { String::new() } else { unsafe { mem::read_text(at) } }
}

fn agent(cpu: &mut dyn Cpu, id: Id) -> Option<u32> {
    let a = hook::call_fast(cpu, AGENT, id.0, id.1, &[]);
    (a != 0 && rd(a + 0xC) == AN_AGENT && rd(a + 0x20) == 0).then(|| rd(a + 0x54)).filter(|o| *o != 0)
}

fn id_of(widget: u32) -> Id {
    (rd(widget + NUMBERS), rd(widget + NUMBERS + 4))
}

/// The unit or the item of a handle, not one removed.
fn widget(cpu: &mut dyn Cpu, of: u32, handle: u32) -> Option<u32> {
    let w = hook::call_fast(cpu, of, handle, 0, &[]);
    if w == 0 { None } else { agent(cpu, id_of(w)).map(|_| w) }
}

fn method(cpu: &mut dyn Cpu, object: u32, m: u32, args: &[u32]) -> u32 {
    let f = rd(rd(object) + m);
    hook::call_fast(cpu, f, object, 0, args)
}

// Items' texts.

/// What the item has of its type's.
fn of_type(cpu: &mut dyn Cpu, item: u32, which: usize) -> String {
    let t = rd(item + TYPE);
    let at = match which {
        OWN_TITLE => hook::call_fast(cpu, TIP, t, 0, &[]),
        OWN_TEXT => hook::call_fast(cpu, UBERTIP, t, 0, &[1]),
        OWN_DESCRIPTION => hook::call_fast(cpu, DESCRIPTION, t, 0, &[]),
        OWN_ICON => hook::call_fast(cpu, ART, kept(|k| k.skins.get(&id_of(item)).copied()).unwrap_or(t), 0, &[]),
        _ => hook::call_fast(cpu, NAME, t, 0, &[]),
    };
    chars(at)
}

fn own(id: Id, which: usize) -> Option<u32> {
    kept(|k| k.texts.get(&id).map(|t| t[which])).filter(|t| *t != 0)
}

fn text(c: &mut Call, which: usize) -> u64 {
    let handle = c.arg(0);
    let Some(item) = widget(c.cpu, ITEM_OF, handle) else { return super::frames::give_string(c.cpu, "") };
    let id = id_of(item);
    let s = match own(id, which) {
        Some(t) => chars(t),
        None => of_type(c.cpu, item, which),
    };
    super::frames::give_string(c.cpu, &s)
}

/// Seen at once in the inventory, in the panel, over the item.
fn show(cpu: &mut dyn Cpu, item: u32) {
    HINT_AGAIN.store(1, Ordering::Relaxed);
    if let Some(unit) = agent(cpu, (rd(item + HOLDER), rd(item + HOLDER + 4))) {
        hook::call_fast(cpu, SHOW_AGAIN, unit, 0, &[]);
    }
    hook::call_fast(cpu, SHOW_ALL, 0, 0, &[]);
}

fn set_text(c: &mut Call, which: usize) -> u64 {
    let (handle, s) = (c.arg(0), c.arg(1));
    let Some(item) = widget(c.cpu, ITEM_OF, handle) else { return 0 };
    let to = super::frames::text(c.cpu, s);
    // (No icon: the type's.)
    let to = if which == OWN_ICON && to.is_empty() { 0 } else { super::frames::guest_cstr(&to) };
    let id = id_of(item);
    let old = kept(|k| {
        k.at.insert(item, id);
        std::mem::replace(&mut k.texts.entry(id).or_default()[which], to)
    });
    if old != 0 {
        heap::free(old);
    }
    switch(true);
    show(c.cpu, item);
    0
}

/// What a slot shows of an item: its title, its text, its icon's file; as
/// the inventory's.
pub(super) fn shown_as(cpu: &mut dyn Cpu, item: u32) -> [String; 3] {
    let id = id_of(item);
    let own = |which| own(id, which).map(chars);
    let title = own(OWN_TITLE).or_else(|| own(OWN_NAME));
    let (text, icon) = (own(OWN_TEXT), own(OWN_ICON));
    [
        title.unwrap_or_else(|| of_type(cpu, item, OWN_NAME)),
        text.unwrap_or_else(|| of_type(cpu, item, OWN_TEXT)),
        icon.unwrap_or_else(|| of_type(cpu, item, OWN_ICON)),
    ]
}

fn item_title(c: &mut Call) -> u64 {
    text(c, OWN_TITLE)
}

fn item_text(c: &mut Call) -> u64 {
    text(c, OWN_TEXT)
}

fn item_description(c: &mut Call) -> u64 {
    text(c, OWN_DESCRIPTION)
}

fn item_icon(c: &mut Call) -> u64 {
    text(c, OWN_ICON)
}

fn set_item_name(c: &mut Call) -> u64 {
    set_text(c, OWN_NAME)
}

fn set_item_title(c: &mut Call) -> u64 {
    set_text(c, OWN_TITLE)
}

fn set_item_text(c: &mut Call) -> u64 {
    set_text(c, OWN_TEXT)
}

fn set_item_description(c: &mut Call) -> u64 {
    set_text(c, OWN_DESCRIPTION)
}

fn set_item_icon(c: &mut Call) -> u64 {
    set_text(c, OWN_ICON)
}

/// 1.26a's items don't stack: no item, no charges, not absorbed.
fn no_stack(_: &mut Call) -> u64 {
    0
}

/// Whose texts and looks are asked for: the unit or item of ours of that
/// type that's in a register, in the bar's stack `up` words above.
fn whose(c: &Call, of: u32, up: u32) -> Option<Id> {
    let bar = if IN_BAR.load(Ordering::Relaxed) != 0 { rd(c.esp + 4 + up * 4 + BAR_ITEM) } else { 0 };
    kept(|k| {
        [bar, IN_ICON.load(Ordering::Relaxed), c.eax, c.esi, c.edi, c.ebx, c.ebp, c.edx, c.ecx].into_iter().find_map(|p| {
            let id = *k.at.get(&p)?;
            (rd(p + TYPE) == of && id_of(p) == id).then_some(id)
        })
    })
}

fn on_name(c: &mut Call, original: u32) -> u32 {
    let (of, which) = (c.ecx, c.edx);
    if let Some(id) = whose(c, of, 0) {
        let title = if IN_BAR.load(Ordering::Relaxed) != 0 { own(id, OWN_TITLE) } else { None };
        if let Some(t) = title.or_else(|| own(id, OWN_NAME)) {
            return t;
        }
    }
    hook::call_fast(c.cpu, original, of, which, &[])
}

fn on_ubertip(c: &mut Call, original: u32) -> u32 {
    let (of, which, more) = (c.ecx, c.edx, c.arg(0));
    match whose(c, of, 1).and_then(|id| own(id, OWN_TEXT)) {
        Some(t) => t,
        None => hook::call_fast(c.cpu, original, of, which, &[more]),
    }
}

fn on_description(c: &mut Call, original: u32) -> u32 {
    let (of, edx) = (c.ecx, c.edx);
    match whose(c, of, 0).and_then(|id| own(id, OWN_DESCRIPTION)) {
        Some(t) => t,
        None => hook::call_fast(c.cpu, original, of, edx, &[]),
    }
}

fn on_art(c: &mut Call, original: u32) -> u32 {
    let (of, which) = (c.ecx, c.edx);
    let mut look = of;
    if let Some(id) = whose(c, of, 0) {
        if let Some(t) = own(id, OWN_ICON) {
            return t;
        }
        look = kept(|k| k.skins.get(&id).copied()).unwrap_or(of);
    }
    hook::call_fast(c.cpu, original, look, which, &[])
}

/// The bar sets an icon only where the slot's type is another: always.
fn on_inventory(c: &mut Call, original: u32) -> u32 {
    let (bar, edx) = (c.ecx, c.edx);
    let slots = rd(bar + SLOT);
    if slots != 0 {
        (0..rd(bar + SLOTS).min(6)).for_each(|i| wr(slots + i * 8, 0));
    }
    IN_BAR.store(1, Ordering::Relaxed);
    let r = hook::call_fast(c.cpu, original, bar, edx, &[]);
    IN_BAR.store(0, Ordering::Relaxed);
    r
}

fn on_icon(c: &mut Call, original: u32) -> u32 {
    let (icon, edx, args) = (c.ecx, c.edx, [c.arg(0), c.arg(1), c.arg(2)]);
    IN_ICON.store(rd(icon + ICON_UNIT), Ordering::Relaxed);
    let r = hook::call_fast(c.cpu, original, icon, edx, &args);
    IN_ICON.store(0, Ordering::Relaxed);
    r
}

fn on_place(c: &mut Call, original: u32) -> u32 {
    let (place, edx, args) = (c.ecx, c.edx, [c.arg(0), c.arg(1)]);
    wr(place + PLACE_TYPE, 0);
    hook::call_fast(c.cpu, original, place, edx, &args)
}

fn on_cargo_place(c: &mut Call, original: u32) -> u32 {
    let (place, edx, args) = (c.ecx, c.edx, [c.arg(0), c.arg(1), c.arg(2), c.arg(3)]);
    wr(place + PLACE_TYPE, 0);
    hook::call_fast(c.cpu, original, place, edx, &args)
}

fn on_hint(c: &mut Call, original: u32) -> u32 {
    let (hint, edx, of) = (c.ecx, c.edx, c.arg(0));
    if HINT_AGAIN.swap(0, Ordering::Relaxed) != 0 {
        wr(hint + HINTED, 0);
    }
    hook::call_fast(c.cpu, original, hint, edx, &[of])
}

fn on_item_name(c: &mut Call, original: u32) -> u32 {
    let handle = c.arg(0);
    let item = hook::call_fast(c.cpu, ITEM_OF, handle, 0, &[]);
    match if item == 0 { None } else { own(id_of(item), OWN_NAME) } {
        Some(t) => super::frames::give_string(c.cpu, &chars(t)) as u32,
        None => c.cpu.call(original, &[handle]),
    }
}

// Items' colours.

fn paint(cpu: &mut dyn Cpu, item: u32, color: u32) {
    let owner = method(cpu, item, M_OWNER, &[]);
    hook::call_fast(cpu, SET_COLOR, item, 0, &[owner, color]);
}

fn set_item_color(c: &mut Call) -> u64 {
    let (handle, color) = (c.arg(0), c.arg(1));
    let Some(item) = widget(c.cpu, ITEM_OF, handle) else { return 0 };
    if color < 16 {
        kept(|k| k.colors.insert(id_of(item), color));
        paint(c.cpu, item, color);
    }
    0
}

// Skins.

/// A type's record in `table`, 0 without one.
pub(super) fn record(cpu: &mut dyn Cpu, table: (u32, u32), of: u32) -> u32 {
    let at = heap::alloc(4);
    wr(at, of);
    let hash = hook::call_fast(cpu, HASH, at, 0, &[]);
    let r = hook::call_fast(cpu, table.1, table.0, 0, &[hash, at]);
    heap::free(at);
    r
}

fn is_unit(widget: u32) -> bool {
    rd(widget) == 0x6F93_1934
}

/// How a type's units, items look: the file, the scale, the tint; none
/// for a type unknown or without a model.
fn look(cpu: &mut dyn Cpu, unit: bool, of: u32) -> Option<(u32, u32, u32)> {
    let r = record(cpu, if unit { UNITS } else { ITEMS }, of);
    if r == 0 {
        return None;
    }
    let l = if unit {
        let l = hook::call_fast(cpu, LOOK, of, 0, &[]);
        (l != 0).then(|| (hook::call_fast(cpu, LOOK_MODEL, of, 0, &[]), rd(l + LOOK_SCALE), rd(l + LOOK_TINT)))?
    } else {
        (hook::call_fast(cpu, CHARS, r + ITEM_MODEL, 0, &[]), rd(r + ITEM_SCALE), rd(r + ITEM_TINT))
    };
    (!chars(l.0).is_empty()).then_some(l)
}

/// A widget's animation played on (its number, flags, 1): its method gives a
/// number in the FPU, to be taken off it.
pub(super) fn animate(cpu: &mut dyn Cpu, unit: u32, animation: u32, flags: u32, last: u32) {
    static STUB: AtomicU32 = AtomicU32::new(0);
    let mut stub = STUB.load(Ordering::Relaxed);
    if stub == 0 {
        // (f, this, a, b, c): push c, b, a; ecx this; call f; fstp st0.
        let Ok(page) = mem::map(0, 0x1000, true) else { return };
        let code = [
            0x55, 0x89, 0xE5, 0xFF, 0x75, 0x18, 0xFF, 0x75, 0x14, 0xFF, 0x75, 0x10, 0x8B, 0x4D, 0x0C, 0xFF, 0x55, 0x08, 0xDD, 0xD8, 0x89, 0xEC,
            0x5D, 0xC3,
        ];
        unsafe { mem::write(page, &code) };
        STUB.store(page, Ordering::Relaxed);
        stub = page;
    }
    cpu.call(stub, &[rd(rd(unit) + M_ANIMATE), unit, animation, flags, last]);
}

fn skin_of(widget: u32) -> u32 {
    kept(|k| k.skins.get(&id_of(widget)).copied()).unwrap_or(rd(widget + TYPE))
}

/// Kept or, by its own type, not kept.
fn keep_skin(widget: u32, skin: u32) {
    let id = id_of(widget);
    if skin == rd(widget + TYPE) {
        kept(|k| k.skins.remove(&id));
    } else {
        kept(|k| {
            k.skins.insert(id, skin);
            k.at.insert(widget, id);
        });
        switch(true);
    }
}

/// The scale and the tint are the look's where they were the look's
/// before, not the script's.
fn dress(cpu: &mut dyn Cpu, widget: u32, skin: u32) {
    let (unit, from) = (is_unit(widget), skin_of(widget));
    if skin == from {
        return;
    }
    let (Some(was), Some(to)) = (look(cpu, unit, from), look(cpu, unit, skin)) else { return };
    let sprite = rd(widget + SPRITE);
    if sprite == 0 {
        keep_skin(widget, skin);
        return;
    }
    let (animation, dead) = if unit { (rd(widget + ANIMATION), rd(widget + FLAGS) & 0x100 != 0) } else { (0, false) };
    if unit {
        hook::call_fast(cpu, SHADOW, widget, 0, &[0, 0]);
        hook::call_fast(cpu, WORDS_OFF, widget, 0, &[from]);
    }
    keep_skin(widget, skin);
    method(cpu, widget, M_MODEL, &[to.0, 1]);
    // (An item's sprite is a smaller one, no native sets its scale.)
    if !unit || rd(sprite + SCALE) == was.1 {
        hook::call_fast(cpu, SET_SCALE, sprite, 0, &[to.1]);
    }
    if !unit {
        super::reforged_unit_fields::item_dressed(widget);
        hook::call_fast(cpu, SET_TINT, sprite, 0, &[to.2]);
        show(cpu, widget);
        return;
    }
    let data = record(cpu, UNITS, skin);
    hook::call_fast(cpu, SET_BLEND, sprite, 0, &[rd(data + BLEND)]);
    if rd(widget + TINT) == was.2 {
        wr(widget + TINT, to.2);
        hook::call_fast(cpu, SET_TINT, sprite, 0, &[to.2]);
    }
    hook::call_fast(cpu, WORDS_ON, widget, 0, &[skin]);
    if !dead {
        hook::call_fast(cpu, UBERSPLAT, widget, 0, &[]);
        if rd(widget + WIDGET) & 1 == 0 {
            hook::call_fast(cpu, SHADOW, widget, 0, &[1, 0]);
        }
    }
    animate(cpu, widget, animation, 0, 1);
    if !dead {
        hook::call_fast(cpu, CIRCLES, widget, 0, &[u32::MAX]);
        hook::call_fast(cpu, LIFE_BAR, widget, 0, &[]);
    }
    let ui = hook::call_fast(cpu, UI, 1, 0, &[]);
    if ui != 0 && rd(ui + PORTRAIT) != 0 {
        wr(rd(ui + PORTRAIT) + PORTRAIT_TYPE, 0);
    }
    let heroes = if ui == 0 { 0 } else { rd(ui + HEROES) };
    if heroes != 0 {
        let places = rd(heroes + HEROES_PLACES);
        (0..7).map(|i| rd(rd(places + 8 + i * 16))).for_each(|b| wr(b + HERO_TYPE, 0));
        hook::call_fast(cpu, HEROES_AGAIN, heroes, 0, &[0]);
    }
    hook::call_fast(cpu, SHOW_AGAIN, widget, 0, &[]);
}

fn skin(c: &mut Call, of: u32) -> u64 {
    let handle = c.arg(0);
    widget(c.cpu, of, handle).map_or(0, skin_of) as u64
}

fn unit_skin(c: &mut Call) -> u64 {
    skin(c, UNIT_OF)
}

fn item_skin(c: &mut Call) -> u64 {
    skin(c, ITEM_OF)
}

fn set_skin(c: &mut Call, of: u32) -> u64 {
    let (handle, skin) = (c.arg(0), c.arg(1));
    if let Some(w) = widget(c.cpu, of, handle) {
        dress(c.cpu, w, skin);
    }
    0
}

fn set_unit_skin(c: &mut Call) -> u64 {
    set_skin(c, UNIT_OF)
}

fn set_item_skin(c: &mut Call) -> u64 {
    set_skin(c, ITEM_OF)
}

fn create(c: &mut Call, native: u32, args: u32, of: u32) -> u64 {
    let a: Vec<u32> = (0..args).map(|i| c.arg(i)).collect();
    let skin = c.arg(args);
    let handle = c.cpu.call(native, &a);
    if let Some(w) = widget(c.cpu, of, handle) {
        dress(c.cpu, w, skin);
    }
    handle as u64
}

fn create_unit(c: &mut Call) -> u64 {
    create(c, N_CREATE_UNIT, 5, UNIT_OF)
}

fn create_item(c: &mut Call) -> u64 {
    create(c, N_CREATE_ITEM, 3, ITEM_OF)
}

/// The skin's type for a unit's or an item's own.
fn looks(c: &Call, of: u32) -> u32 {
    whose(c, of, 0).and_then(|id| kept(|k| k.skins.get(&id).copied())).unwrap_or(of)
}

fn on_look(c: &mut Call, original: u32) -> u32 {
    let (of, edx) = (looks(c, c.ecx), c.edx);
    hook::call_fast(c.cpu, original, of, edx, &[])
}

fn on_look_out(c: &mut Call, original: u32) -> u32 {
    let (out, of) = (c.ecx, looks(c, c.edx));
    hook::call_fast(c.cpu, original, out, of, &[])
}

fn on_sounds(c: &mut Call, original: u32) -> u32 {
    let of = looks(c, c.eax);
    let r = hook::Regs32 { ecx: c.ecx, edx: c.edx, ebx: c.ebx, esi: c.esi, edi: c.edi };
    hook::call_regs_eax(c.cpu, original, of, r, &[])
}

/// Another type: its look, not the skin.
fn undress(cpu: &mut dyn Cpu, widget: u32, to: u32) {
    let own = rd(widget + TYPE);
    if to != own && kept(|k| k.skins.contains_key(&id_of(widget))) && record(cpu, if is_unit(widget) { UNITS } else { ITEMS }, to) != 0 {
        dress(cpu, widget, own);
    }
}

fn on_unit_changes(c: &mut Call, original: u32) -> u32 {
    let (u, edx) = (c.ecx, c.edx);
    let args: Vec<u32> = (0..10).map(|i| c.arg(i)).collect();
    undress(c.cpu, u, args[0]);
    hook::call_fast(c.cpu, original, u, edx, &args)
}

fn on_item_changes(c: &mut Call, original: u32) -> u32 {
    let (item, edx, to) = (c.ecx, c.edx, c.arg(0));
    undress(c.cpu, item, to);
    hook::call_fast(c.cpu, original, item, edx, &[to])
}

// The interface's race.

/// The local player's interface by what's kept.
fn wear(cpu: &mut dyn Cpu) {
    let game = rd(GAME);
    if game == 0 {
        return;
    }
    let me = rd(game + LOCAL_PLAYER) & 0xFFFF;
    let race = RACE.lock().unwrap().as_ref().and_then(|r| r.1.get(&me).copied());
    if let Some((_, name)) = race.and_then(|r| RACES.iter().find(|x| x.0 == r)) {
        hook::call_fast(cpu, SET_RACE, *name, 0, &[]);
    }
}

fn on_own_race(c: &mut Call, original: u32) -> u32 {
    let (game, edx) = (c.ecx, c.edx);
    let r = hook::call_fast(c.cpu, original, game, edx, &[]);
    wear(c.cpu);
    r
}

/// The interfaces in a save's bytes, found before the rest is read.
fn on_load(c: &mut Call, original: u32) -> u32 {
    let (game, edx, stream) = (c.ecx, c.edx, c.arg(0));
    let (next, end) = (rd(stream + BYTES_NEXT), rd(stream + BYTES_END));
    let mut bytes = Vec::new();
    for from in (next..end).step_by(0x1000) {
        let n = (end - from).min(0x1000);
        if hook::call_fast(c.cpu, READABLE, stream, 0, &[from, n]) == 0 {
            break;
        }
        bytes.extend_from_slice(unsafe { mem::slice(rd(stream + BYTES) + from - rd(stream + BYTES_FROM), n) });
    }
    hook::call_fast(c.cpu, READABLE, stream, 0, &[next, 1]);
    wr(stream + BYTES_NEXT, next);
    if let Some(i) = bytes.windows(MARK.len()).position(|w| w == MARK) {
        let word = |n: usize| bytes.get(i + MARK.len() + n * 4..).and_then(|b| b.first_chunk()).map(|b| u32::from_le_bytes(*b));
        let race: HashMap<u32, u32> =
            (0..word(0).unwrap_or(0).min(16) as usize).filter_map(|n| Some((word(1 + n * 2)?, word(2 + n * 2)?))).collect();
        if !race.is_empty() {
            switch(true);
        }
        RACE.lock().unwrap().get_or_insert_default().1 = race;
    }
    hook::call_fast(c.cpu, original, game, edx, &[stream])
}

fn set_race(c: &mut Call) -> u64 {
    let (player, race) = (c.arg(0), c.arg(1));
    let p = hook::call_fast(c.cpu, PLAYER_OF, player, 0, &[]);
    // (The interface there is stays: `config` comes before it's made.)
    if p == 0 || !super::frames::no_ui() {
        return 0;
    }
    let n = rd(p + PLAYER_NUMBER) & 0xFF;
    RACE.lock().unwrap().get_or_insert_default().1.insert(n, race);
    switch(true);
    wear(c.cpu);
    0
}

fn skin_path(c: &mut Call) -> u64 {
    let s = c.arg(0);
    let key = super::frames::text(c.cpu, s);
    let at = super::frames::guest_cstr(&key);
    let p = hook::call_fast(c.cpu, SKIN_PATH, at, 0, &[]);
    let path = chars(p);
    heap::free(at);
    super::frames::give_string(c.cpu, &path)
}

// The hooks, the save.

type Around = fn(&mut Call, u32) -> u32;

/// Where what's kept here is asked of the game (off till something is).
const AROUND: &[(u32, u16, Around)] = &[
    (NAME, 0, on_name),
    (DESCRIPTION, 0, on_description),
    (UBERTIP, 4, on_ubertip),
    (ART, 0, on_art),
    (INVENTORY, 0, on_inventory),
    (ICON, 12, on_icon),
    (PLACE, 8, on_place),
    (CARGO_PLACE, 16, on_cargo_place),
    (HINT, 4, on_hint),
    (N_ITEM_NAME, 0, on_item_name),
    (SOUNDS, 0, on_sounds),
    (UNIT_CHANGES, 40, on_unit_changes),
    (ITEM_CHANGES, 4, on_item_changes),
    (OWN_RACE, 0, on_own_race),
    (LOAD, 4, on_load),
];

pub fn install(cpu: &mut dyn Cpu) {
    let looks = LOOKS.iter().map(|a| (*a, 0, on_look as Around)).chain(LOOKS_OUT.iter().map(|a| (*a, 0, on_look_out as Around)));
    for (at, pop, f) in AROUND.iter().copied().chain(looks) {
        let original = std::sync::Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, at == LOAD) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                if at == LOAD {
                    continue;
                }
                HOOKS.lock().unwrap().push(sw);
            }
            Err(e) => log::error!("items: the hook at {at:#x}: {e}"),
        }
    }
}

fn switch(on: bool) {
    HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
}

/// A map's file opened, to be listed, asked or played.
pub fn map_opened(path: &Path) {
    let mut race = RACE.lock().unwrap();
    if race.as_ref().is_none_or(|r| r.0 != path) {
        *race = Some((path.into(), HashMap::new()));
    }
    drop(race);
    forget();
}

/// Another game: nothing kept.
pub fn forget() {
    let k = KEPT.lock().unwrap().take();
    if let Some(k) = k {
        k.texts.into_values().flatten().filter(|t| *t != 0).for_each(|t| {
            heap::free(t);
        });
        switch(RACE.lock().unwrap().as_ref().is_some_and(|r| !r.1.is_empty()));
    }
}

pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    let id = |w: &mut Vec<u8>, id: &Id| {
        saved::u32(w, id.0);
        saved::u32(w, id.1);
    };
    kept(|k| {
        saved::u32(w, k.texts.len() as u32);
        for (i, texts) in &k.texts {
            id(w, i);
            for t in texts {
                saved::u32(w, (*t != 0) as u32);
                if *t != 0 {
                    saved::bytes(w, chars(*t).as_bytes());
                }
            }
        }
        for map in [&k.skins, &k.colors] {
            saved::u32(w, map.len() as u32);
            for (i, v) in map {
                id(w, i);
                saved::u32(w, *v);
            }
        }
    });
    let race = RACE.lock().unwrap().clone().unwrap_or_default().1;
    w.extend(MARK);
    saved::u32(w, race.len() as u32);
    for (p, r) in race {
        saved::u32(w, p);
        saved::u32(w, r);
    }
}

pub fn load(cpu: &mut dyn Cpu, r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    forget();
    let mut k = Kept::default();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let mut texts = [0; TEXTS];
        for t in &mut texts {
            if r.u32()? != 0 {
                *t = super::frames::guest_cstr(r.bytes()?);
            }
        }
        k.texts.insert(id, texts);
    }
    let mut maps = [HashMap::new(), HashMap::new()];
    for map in &mut maps {
        for _ in 0..r.u32()? {
            map.insert((r.u32()?, r.u32()?), r.u32()?);
        }
    }
    let [skins, colors] = maps;
    // (Read already, before the interface was made.)
    (0..MARK.len() / 4).try_for_each(|_| r.u32().map(|_| ()))?;
    let mut races = HashMap::new();
    for _ in 0..r.u32()? {
        races.insert(r.u32()?, r.u32()?);
    }
    let raced = !races.is_empty();
    RACE.lock().unwrap().get_or_insert_default().1 = races;
    if k.texts.is_empty() && skins.is_empty() && colors.is_empty() && !raced {
        return Ok(());
    }
    for id in k.texts.keys() {
        if let Some(item) = agent(cpu, *id) {
            k.at.insert(item, *id);
        }
    }
    k.colors = colors.clone();
    *KEPT.lock().unwrap() = Some(k);
    switch(true);
    // The game's own save has them by their types.
    for (id, skin) in skins {
        if let Some(w) = agent(cpu, id) {
            dress(cpu, w, skin);
        }
    }
    for (id, color) in colors {
        if let Some(item) = agent(cpu, id) {
            paint(cpu, item, color);
        }
    }
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzGetItemExtendedTooltip", signature: "(Hitem;)S", handler: item_text },
    Native { name: "BlzGetItemTooltip", signature: "(Hitem;)S", handler: item_title },
    Native { name: "BlzSetItemExtendedTooltip", signature: "(Hitem;S)V", handler: set_item_text },
    Native { name: "BlzSetItemTooltip", signature: "(Hitem;S)V", handler: set_item_title },
    Native { name: "BlzGetAbsorbingItem", signature: "()Hitem;", handler: no_stack },
    Native { name: "BlzGetItemDescription", signature: "(Hitem;)S", handler: item_description },
    Native { name: "BlzGetItemIconPath", signature: "(Hitem;)S", handler: item_icon },
    Native { name: "BlzGetManipulatedItemWasAbsorbed", signature: "()B", handler: no_stack },
    Native { name: "BlzGetStackingItemSource", signature: "()Hitem;", handler: no_stack },
    Native { name: "BlzGetStackingItemTarget", signature: "()Hitem;", handler: no_stack },
    Native { name: "BlzGetStackingItemTargetPreviousCharges", signature: "()I", handler: no_stack },
    Native { name: "BlzSetItemColor", signature: "(Hitem;Hplayercolor;)V", handler: set_item_color },
    Native { name: "BlzSetItemDescription", signature: "(Hitem;S)V", handler: set_item_description },
    Native { name: "BlzSetItemIconPath", signature: "(Hitem;S)V", handler: set_item_icon },
    Native { name: "BlzSetItemName", signature: "(Hitem;S)V", handler: set_item_name },
    Native { name: "SetItemColor", signature: "(Hitem;Hplayercolor;)V", handler: set_item_color },
    Native { name: "BlzCreateItemWithSkin", signature: "(IRRI)Hitem;", handler: create_item },
    Native { name: "BlzCreateUnitWithSkin", signature: "(Hplayer;IRRRI)Hunit;", handler: create_unit },
    Native { name: "BlzGetItemSkin", signature: "(Hitem;)I", handler: item_skin },
    Native { name: "BlzGetUnitSkin", signature: "(Hunit;)I", handler: unit_skin },
    Native { name: "BlzSetItemSkin", signature: "(Hitem;I)V", handler: set_item_skin },
    Native { name: "BlzSetUnitSkin", signature: "(Hunit;I)V", handler: set_unit_skin },
    Native { name: "SetPlayerRaceSkin", signature: "(Hplayer;Hracepreference;)V", handler: set_race },
    Native { name: "SkinManagerGetLocalPath", signature: "(S)S", handler: skin_path },
];
