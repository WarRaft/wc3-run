//! The bag's and equipment's panel on the screen (docs/extensions.md).
//!
//! - Drawn by the game's own simple frames in the console: the slots are its
//!   command buttons (its icon, charges, cooldown, tooltip), filled as its
//!   inventory's are; the race's art. Made when a unit with a bag is first
//!   chosen, brought up to date as a frame's presented.
//! - The player's own: nothing of it in the script's sight (`is_ours`), in a
//!   save or in the turns.
//! - What's done in it comes to every player's game as a command
//!   (`frame_events::send_as`), whose player may do it is looked at there, and
//!   is done by `reforged_equipment::act`.
//! - An item picked up is the game's own dropping (its cursor, its order for
//!   the ground, a unit, a shop); a click on a slot of the inventory or the
//!   panel is told here.

use crate::cpu::{Call, Cpu, Handler};
use crate::game::features::Native;
use crate::game::{frame_events, frame_hud, frames, inspector, reforged_input, reforged_interface, reforged_items, reforged_units};
use crate::win::{heap, host, window::Msg};
use crate::{hook, mem};
use super::reforged_equipment::{Move, act, bag_ability, bag_size, bagged, can_wear, cooldown, kind, worn};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// The command's cache (no map's).
pub const OURS: &str = "wc3run\\bag";

/// The game, its local player's number; the player by it (thiscall), its
/// selection, the unit shown of it (thiscall); whether a replay plays.
const GAME: u32 = 0x6FAB_65F4;
const LOCAL_PLAYER: u32 = 0x28;
const PLAYER_BY_NUMBER: u32 = 0x6F3A_1650;
const SELECTION: u32 = 0x34;
const SELECTION_SHOWN: u32 = 0x6F41_FA00;
const IN_REPLAY: u32 = 0x6F53_F160;

/// The interface: its world's frame, info bar (its inventory's bar), the
/// commands' card, the console; the mode of the mouse now, the one that asks for a target, the
/// one that chooses.
const GAME_UI: u32 = 0x6FAB_4F80;
const WORLD_FRAME: u32 = 0x3BC;
const INFO_BAR: u32 = 0x3C4;
const INVENTORY: u32 = 0x148;
const CARD: u32 = 0x3C8;
const CONSOLE: u32 = 0x428;
const MODE: u32 = 0x1B4;
const TARGET_MODE: u32 = 0x210;
const SELECT_MODE: u32 = 0x214;
/// The target's mode: its order, its second target (thiscall); ended
/// (thiscall: the interface).
const MODE_ORDER: u32 = 0x10;
const MODE_ITEM: u32 = 0x6F35_AA40;
const MODE_END: u32 = 0x6F2F_B920;
/// A click on the inventory's slot in it (thiscall: the event; the button
/// at its +0xC); a button's slot (thiscall: the bar; -1 for none).
const MODE_SLOT_CLICKED: u32 = 0x6F37_7080;
/// A click on a widget in it (thiscall: the widget, the mouse's button, the
/// event).
const WIDGET_CLICKED: u32 = 0x6F37_3FE0;
/// A click on the card in the one that chooses (thiscall: the event).
const CARD_CLICKED: u32 = 0x6F38_0CA0;
const BAR_SLOT: u32 = 0x6F34_70A0;
/// How many slots a unit's inventory has (thiscall: the unit), the item in one
/// (thiscall: the slot); the inventory.
const SLOTS: u32 = 0x6F26_EC60;
const IN_SLOT: u32 = 0x6F26_EC20;
const UNIT_INVENTORY: u32 = 0x1F8;
/// The item the bar's drag took, its unit's.
const BAR_CARRIED: u32 = 0x138;
/// A command's done (thiscall: the mode that chooses; an ability's id, the
/// order, how, the target, the other one, more): asks for a target.
const DO: u32 = 0x6F37_C420;
const ORDER_DROP: u32 = 0xD_0021;
const DROP_HOW: u32 = 0x10_2100;
/// The cursor (thiscall: the world's frame; which: 9 an item's, its icon, 1).
const CURSOR: u32 = 0x6F39_5EB0;
/// A unit's ability by its base's id, its inventory's (thiscall); the
/// ability's object a command names it by (its method).
const ABILITY: u32 = 0x6F07_87D0;
const INVENTORY_ID: u32 = u32::from_be_bytes(*b"AInv");
const M_ABILITY_AS: u32 = 0xA0;
/// Where a widget is (thiscall: where to, 0, -1, 0): x, y, z.
const M_PLACE: u32 = 0xE0;

/// A unit: its flags (0x100 dead), whether a player may command it
/// (thiscall: the player's number), the local one (thiscall), its level.
const FLAGS: u32 = 0x5C;
const DEAD: u32 = 0x100;
const COMMANDED_BY: u32 = 0x6F28_5D10;
const COMMANDED: u32 = 0x6F28_5DC0;
const LEVEL: u32 = 0x6F2A_0210;
/// An item: its type, flags (0x200 it can be used), charges, its order of use
/// (thiscall: 1), how it's used (thiscall: a command's `how`; 1: with no
/// target).
const TYPE: u32 = 0x30;
const ITEM_FLAGS: u32 = 0x20;
const USABLE: u32 = 0x200;
const CHARGES: u32 = 0x84;
const USE_ORDER: u32 = 0x6F2B_6CC0;
const USE_HOW: u32 = 0x6F2B_6E20;
const AT_ONCE: u32 = 1;
const NO_ORDER: u32 = 0xD_0142;

/// A type's icon (fastcall: the type, 0).
const ART: u32 = 0x6F32_DCB0;

/// Storm's memory, which the game gives back with the frame.
const ALLOC: u32 = 0x6F6E_B5B2;
/// Made (thiscall): a simple button (its parent), a command's (the parent, 1
/// with its data), a text (the parent, its layer, 1), a picture (the same).
const BUTTON: u32 = 0x6F60_30E0;
const COMMAND_BUTTON: u32 = 0x6F35_E4E0;
const COMMAND_BUTTON_KIND: u32 = 0x6F93_EBC4;
const COMMAND_BUTTON_SIZE: u32 = 0x1B8;
const STRING: u32 = 0x6F60_D580;
const STRING_SIZE: u32 = 0xC4;
const TEXTURE: u32 = 0x6F60_D900;
const TEXTURE_SIZE: u32 = 0xE8;
/// A button's (thiscall): the mouse's buttons it takes (0x10 left, 0x40
/// right), turned on or off, its click told (a number, whom).
const BUTTON_TAKES: u32 = 0x6F60_3030;
const TAKES: u32 = 0x140;
const BUTTON_ON: u32 = 0x6F60_2FE0;
const BUTTON_TOLD: u32 = 0x6F60_3040;
/// A command's button: its pictures (one pressed), its data; its icon
/// (fastcall: the file), charges (thiscall: how many; whether shown), its
/// tooltip (thiscall: title, text, gold, lumber, 0), the clock's scale, the
/// clock taken off.
const PICTURES: [u32; 2] = [0x158, 0x15C];
const DATA: u32 = 0x190;
const ICON: u32 = 0x6F32_28E0;
const SET_CHARGES: u32 = 0x6F34_21E0;
const SHOW_CHARGES: u32 = 0x6F34_2230;
const TOOLTIP: u32 = 0x6F34_F5F0;
const CLOCK_SCALE: u32 = 0x6F33_7380;
const NO_CLOCK: u32 = 0x6F35_E610;
/// The clock's frame of a button (its simple frame after it), made
/// (thiscall); a frame's sprite (thiscall), what it asks how far it is each
/// time it's drawn (fastcall: it, 0; what to call, with what, a real).
const CLOCK_FRAME: u32 = 0x19C;
const MAKE_CLOCK: u32 = 0x6F33_7660;
const SPRITE_OF: u32 = 0x6F60_EDE0;
const SPRITE_ASKS: u32 = 0x6F4E_8720;
/// The data (thiscall): made nothing, its target (an object, which); its
/// ability's id, its hotkey.
const DATA_NONE: u32 = 0x6F34_22F0;
const DATA_TARGET: u32 = 0x6F33_7990;
const DATA_ID: u32 = 4;
const DATA_HOTKEY: u32 = 0x5AC;
/// The inventory's slots: their size, their clock's scale (reals there).
const SLOT_SIZE: u32 = 0x6F93_9F28;
const SLOT_CLOCK: u32 = 0x6F93_9F74;

/// Places (thiscall): a frame's point to another's, its width, its height.
const SET_POINT: u32 = 0x6F60_6770;
const SET_WIDTH: u32 = 0x6F60_5D90;
const SET_HEIGHT: u32 = 0x6F60_5DB0;
const CLEAR_POINTS: u32 = frames::CLEAR_ALL_POINTS;
/// Whether a frame's to be seen, its methods that show and hide it.
const SHOWN: u32 = 0x90;
const M_SHOW: u32 = 0x68;
const M_HIDE: u32 = 0x64;
/// A text's font (thiscall: the file, its height, 0), how it stands across
/// (1 left, 2 middle, 4 right); a picture's file (thiscall: it, 0), its
/// colour (thiscall: where it is).
const FONT: u32 = 0x6F60_DA20;
const ACROSS: u32 = 0x6F60_DAF0;
const TEXTURE_FILE: u32 = 0x6F60_E090;
const COLOR: u32 = 0x6F60_E740;
/// A simple frame's backdrop: made, its strings set (thiscall), put on a
/// frame (thiscall: it).
const BACKDROP: u32 = 0x6F61_D5A0;
const BACKDROP_SIZE: u32 = 0x50;
const SET_STRING: u32 = 0x6F4C_5CF0;
const PUT_BACKDROP: u32 = 0x6F60_8550;
/// A name of war3skins.txt as the player's race has it (fastcall: the name,
/// 0); a text of the interface's by its name (fastcall: to; the size).
const SKIN: u32 = 0x6F31_F530;
const INTERFACE_TEXT: u32 = 0x6F5C_9650;

const TOP_LEFT: u32 = 0;
const TOP: u32 = 1;
const TOP_RIGHT: u32 = 2;
const CENTER: u32 = 4;
const BOTTOM_RIGHT: u32 = 8;

/// The equipment's slots; the bag's most.
const WORN: usize = 9;
const MOST: usize = 30;
/// Slots across; a slot with its edge; the panel's edge about them.
const ACROSS_SLOTS: usize = 6;
const STEP: f32 = 0.036;
const EDGE: f32 = 0.014;
/// The panel's bottom right corner, the bag's button's, from the info bar's
/// top right one; the button's size: left of the inventory's title, smaller by
/// a longer word (its left edge stays), above one too long for the least size.
const PANEL_AT: (f32, f32) = (0.055, 0.045);
const BAG_AT: (f32, f32) = (0.0308, 0.003);
const BAG_ABOVE: f32 = 0.0175;
const BAG_SIZE: f32 = 0.015;
const BAG_LEAST: f32 = 0.0115;
/// The title (a text of the info bar's), its middle from the bar's top right
/// corner, the least between it and the button; how wide a text is (thiscall,
/// a real on the FPU: kept there till another text or font, 0 till asked).
const TITLE: u32 = 0x150;
const TITLE_MIDDLE: f32 = 0.0541;
const TITLE_GAP: f32 = 0.0005;
const TEXT_WIDTH: u32 = 0x6F60_CFB0;
const TEXT_WIDE: u32 = 0xA4;
/// Where each slot of the equipment stands: its column, its row.
const WORN_AT: [(usize, usize); WORN] = [(0, 0), (0, 1), (0, 2), (0, 3), (5, 0), (5, 1), (2, 3), (3, 3), (5, 2)];
/// Which kind goes in each (`EQUIPMENT_TYPE_...`), its picture while empty.
const WORN_KIND: [usize; WORN] = [1, 2, 3, 4, 5, 5, 6, 7, 8];
const KIND_ICONS: [&str; 9] = ["", "HelmutPurple", "MoonArmor", "Glove", "Boots", "GoldRing", "SteelMelee", "HumanArmorUpOne", "Talisman"];
const BAG_ICON: &str = "ReplaceableTextures\\CommandButtons\\BTNDust.blp";
/// Their names: English, Russian.
const KINDS: [[&str; 9]; 2] = [
    ["", "Head", "Chest", "Gloves", "Boots", "Ring", "Primary hand", "Off hand", "Trinket"],
    ["", "Голова", "Грудь", "Перчатки", "Обувь", "Кольцо", "Основная рука", "Вторая рука", "Амулет"],
];
const BAG_NAME: [&str; 2] = ["Bag", "Сумка"];
const EQUIPMENT_NAME: [&str; 2] = ["Equipment", "Экипировка"];
/// A tooltip's title, its text: the most bytes of each.
const LONGEST_TITLE: usize = 0x5F;
const LONGEST_TEXT: usize = 0x3FF;

/// How an empty slot's picture is seen (alpha, colours); no picture.
const DIM: u32 = 0x50FF_FFFF;
const PLAIN: u32 = 0xFFFF_FFFF;
const NONE: u32 = 0x00FF_FFFF;

/// Our buttons' numbers, told with a click: the equipment's slots, the
/// bag's, its button's.
const FIRST: u32 = 0x7763_1000;
const BAG_FIRST: u32 = 0x7763_1100;
const BAG_BUTTON: u32 = 0x7763_1200;

type Id = (u32, u32);

/// A slot's button, the picture of its edge, what it shows now.
#[derive(Clone, Default)]
struct Slot {
    button: u32,
    edge: u32,
    has: Option<Shown>,
}

/// What a slot shows, but its texts and the time.
#[derive(Clone, PartialEq)]
struct Shown {
    item: Id,
    of: u32,
    charges: u32,
    own: bool,
}

/// The frames, made on the interface `ui`; whether the panel's open, for
/// which unit; the slots as they stand (the bag's, whether it wears).
#[derive(Default)]
struct Panel {
    ui: u32,
    root: u32,
    bag: u32,
    texts: [u32; 3],
    worn: Vec<Slot>,
    slots: Vec<Slot>,
    unit: Id,
    /// Whose icon the bag's button has.
    ability: u32,
    /// How wide the inventory's title was when the button was put by it.
    title: f32,
    open: bool,
    laid: (usize, bool),
    said: [String; 3],
    /// When the texts and clocks were last brought up to date.
    at: u64,
}

static PANEL: Mutex<Option<Panel>> = Mutex::new(None);
/// Ours in the console: the panel, the bag's button.
static MINE: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
/// On from the first unit with a bag the player chooses.
static HOOKS: Mutex<Vec<hook::Switch>> = Mutex::new(Vec::new());
/// The item of the bag or the equipment picked up.
static CARRIED: Mutex<Option<Id>> = Mutex::new(None);
/// How far each slot's clock is, by its button.
static CLOCKS: Mutex<BTreeMap<u32, f32>> = Mutex::new(BTreeMap::new());

fn rd(at: u32) -> u32 {
    if at < 0x1_0000 { 0 } else { unsafe { mem::read_u32(at) } }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn fast(cpu: &mut dyn Cpu, f: u32, this: u32, args: &[u32]) -> u32 {
    hook::call_fast(cpu, f, this, 0, args)
}

fn id_of(object: u32) -> Id {
    if object == 0 { (0, 0) } else { super::reforged_abilities::id_of(object) }
}

/// An object by its numbers, if it's there and of that class.
fn object(cpu: &mut dyn Cpu, id: Id, class: &str) -> Option<u32> {
    if id == (0, 0) {
        return None;
    }
    super::reforged_abilities::agent(cpu, id).filter(|o| inspector::class(*o) == class)
}

/// Whether a frame of the console is ours.
pub fn is_ours(f: u32) -> bool {
    MINE.iter().any(|m| m.load(Ordering::Relaxed) == f)
}

// The frames.

fn made(cpu: &mut dyn Cpu, size: u32, how: u32, args: &[u32]) -> u32 {
    static WHERE: AtomicU32 = AtomicU32::new(0);
    if WHERE.load(Ordering::Relaxed) == 0 {
        WHERE.store(frames::guest_cstr("equipment_panel.rs"), Ordering::Relaxed);
    }
    let at = fast(cpu, ALLOC, size, &[size, WHERE.load(Ordering::Relaxed), 0, 0]);
    unsafe { mem::write(at, &vec![0; size as usize]) };
    fast(cpu, how, at, args);
    at
}

fn put(cpu: &mut dyn Cpu, f: u32, point: u32, to: u32, to_point: u32, (x, y): (f32, f32)) {
    fast(cpu, SET_POINT, f, &[point, to, to_point, x.to_bits(), y.to_bits(), 1]);
}

fn size(cpu: &mut dyn Cpu, f: u32, (w, h): (f32, f32)) {
    fast(cpu, SET_WIDTH, f, &[w.to_bits()]);
    fast(cpu, SET_HEIGHT, f, &[h.to_bits()]);
}

fn show(cpu: &mut dyn Cpu, f: u32, on: bool) {
    if (rd(f + SHOWN) != 0) != on {
        wr(f + SHOWN, on as u32);
        super::reforged_abilities::method(cpu, f, if on { M_SHOW } else { M_HIDE }, &[]);
    }
}

fn with_text<R>(cpu: &mut dyn Cpu, s: &str, f: impl FnOnce(&mut dyn Cpu, u32) -> R) -> R {
    let at = frames::guest_cstr(s);
    let r = f(cpu, at);
    heap::free(at);
    r
}

fn skin(cpu: &mut dyn Cpu, name: &str) -> String {
    let at = with_text(cpu, name, |cpu, at| fast(cpu, SKIN, at, &[]));
    if at == 0 { String::new() } else { unsafe { mem::read_text(at) } }
}

fn paint(cpu: &mut dyn Cpu, picture: u32, color: u32) {
    if picture != 0 {
        super::reforged_abilities::with_word(color, |at| fast(cpu, COLOR, picture, &[at]));
    }
}

/// A command's button without its command: its clicks told us.
fn slot_button(cpu: &mut dyn Cpu, parent: u32, number: u32, side: f32) -> u32 {
    let b = made(cpu, COMMAND_BUTTON_SIZE, COMMAND_BUTTON, &[parent, 1]);
    size(cpu, b, (side, side));
    fast(cpu, CLOCK_SCALE, b, &[(f32::from_bits(rd(SLOT_CLOCK)) * side / f32::from_bits(rd(SLOT_SIZE))).to_bits()]);
    fast(cpu, BUTTON_TAKES, b, &[0x50]);
    if let Some(l) = listener(cpu) {
        fast(cpu, BUTTON_TOLD, b, &[number, l]);
    }
    b
}

fn slot(cpu: &mut dyn Cpu, root: u32, number: u32, edge: &str) -> Slot {
    let picture = made(cpu, TEXTURE_SIZE, TEXTURE, &[root, 1, 1]);
    with_text(cpu, edge, |cpu, at| fast(cpu, TEXTURE_FILE, picture, &[at, 0]));
    size(cpu, picture, (STEP, STEP));
    let side = f32::from_bits(rd(SLOT_SIZE));
    let button = slot_button(cpu, root, number, side);
    put(cpu, button, CENTER, picture, CENTER, (0.0, 0.0));
    Slot { button, edge: picture, has: None }
}

/// The bag's button by a title so wide: its place, its size.
fn bag_at(title: f32) -> ((f32, f32), f32) {
    let right = (TITLE_MIDDLE - title / 2.0 - TITLE_GAP).min(BAG_AT.0);
    let side = BAG_SIZE - (BAG_AT.0 - right);
    if side < BAG_LEAST {
        return ((BAG_AT.0, BAG_ABOVE), BAG_SIZE);
    }
    ((right, BAG_AT.1 + (BAG_SIZE - side) / 2.0), side)
}

/// The inventory's title's width as it's drawn: its word is the language's,
/// or a map's, its font too.
fn title_width(cpu: &mut dyn Cpu, bar: u32) -> f32 {
    /// Its real dropped: the text keeps it.
    static STUB: AtomicU32 = AtomicU32::new(0);
    let title = rd(bar + TITLE);
    if title == 0 {
        return 0.0;
    }
    if f32::from_bits(rd(title + TEXT_WIDE)) == 0.0 {
        if STUB.load(Ordering::Relaxed) == 0 {
            // mov eax, TEXT_WIDTH; call eax; fstp st(0); ret
            let mut c = vec![0xB8];
            c.extend(TEXT_WIDTH.to_le_bytes());
            c.extend([0xFF, 0xD0, 0xDD, 0xD8, 0xC3]);
            let Ok(at) = mem::map(0, 0x1000, true) else { return 0.0 };
            unsafe { mem::write(at, &c) };
            STUB.store(at, Ordering::Relaxed);
        }
        fast(cpu, STUB.load(Ordering::Relaxed), title, &[]);
    }
    f32::from_bits(rd(title + TEXT_WIDE))
}

/// The panel and the bag's button, hidden, on the interface there is.
fn make(cpu: &mut dyn Cpu, ui: u32) -> Panel {
    let (console, bar) = (rd(ui + CONSOLE), rd(ui + INFO_BAR));
    // (A button: the mouse over it isn't over the world.)
    let root = made(cpu, COMMAND_BUTTON_SIZE, BUTTON, &[console]);
    fast(cpu, BUTTON_TAKES, root, &[0x50]);
    let back = made(cpu, BACKDROP_SIZE, BACKDROP, &[]);
    for (at, name) in [(0x14, "EscMenuBackground"), (0x20, "EscMenuBorder")] {
        let file = skin(cpu, name);
        with_text(cpu, &file, |cpu, s| fast(cpu, SET_STRING, back + at, &[s]));
    }
    wr(back + 0x2C, 0xFF);
    wr(back + 0x30, 1);
    wr(back + 0x38, 0.02f32.to_bits());
    (0x40..0x50).step_by(4).for_each(|o| wr(back + o, 0.005f32.to_bits()));
    fast(cpu, PUT_BACKDROP, root, &[back]);
    put(cpu, root, BOTTOM_RIGHT, bar, TOP_RIGHT, PANEL_AT);
    let edge = skin(cpu, "CargoBackdrop");
    let font = skin(cpu, "MasterFont");
    let worn = (0..WORN as u32).map(|i| slot(cpu, root, FIRST + i, &edge)).collect();
    let texts = [0.0125f32, 0.0105, 0.0105].map(|height| {
        let t = made(cpu, STRING_SIZE, STRING, &[root, 2, 1]);
        with_text(cpu, &font, |cpu, at| fast(cpu, FONT, t, &[at, height.to_bits(), 0]));
        fast(cpu, ACROSS, t, &[2]);
        t
    });
    let bag = slot_button(cpu, console, BAG_BUTTON, BAG_SIZE);
    put(cpu, bag, BOTTOM_RIGHT, bar, TOP_RIGHT, BAG_AT);
    let l = language(cpu);
    tooltip(cpu, bag, BAG_NAME[l], "");
    fast(cpu, BUTTON_ON, bag, &[1]);
    show(cpu, root, false);
    show(cpu, bag, false);
    MINE[0].store(root, Ordering::Relaxed);
    MINE[1].store(bag, Ordering::Relaxed);
    Panel { ui, root, bag, texts, worn, laid: (usize::MAX, false), ..Default::default() }
}

/// 0 English, 1 Russian.
fn language(cpu: &mut dyn Cpu) -> usize {
    (reforged_interface::locale_now(cpu) == "ruRU") as usize
}

/// The slots' places for a bag of `size`, with or without equipment.
fn lay(cpu: &mut dyn Cpu, p: &mut Panel, size_: usize, wears: bool) {
    if p.laid == (size_, wears) {
        return;
    }
    p.laid = (size_, wears);
    let edge = skin(cpu, "CargoBackdrop");
    while p.slots.len() < size_ {
        let s = slot(cpu, p.root, BAG_FIRST + p.slots.len() as u32, &edge);
        p.slots.push(s);
    }
    // (With no equipment only the name is over the bag.)
    let above = if wears { 4.0 * STEP + 0.006 } else { 0.018 };
    let rows = size_.div_ceil(ACROSS_SLOTS) as f32;
    let below = if size_ == 0 { above - 0.006 } else { above + rows * STEP };
    let wide = ACROSS_SLOTS as f32 * STEP;
    size(cpu, p.root, (wide + 2.0 * EDGE, below + 2.0 * EDGE));
    let root = p.root;
    let mut at = |s: &Slot, on: bool, x: f32, y: f32| {
        show(cpu, s.button, on);
        // (A picture has no being hidden: put to nothing.)
        size(cpu, s.edge, if on { (STEP, STEP) } else { (0.0001, 0.0001) });
        fast(cpu, CLEAR_POINTS, s.edge, &[0]);
        put(cpu, s.edge, TOP_LEFT, root, TOP_LEFT, (EDGE + x, -EDGE - y));
    };
    for (s, (column, row)) in p.worn.iter().zip(WORN_AT) {
        at(s, wears, column as f32 * STEP, row as f32 * STEP);
    }
    for (i, s) in p.slots.iter().enumerate() {
        at(s, i < size_, (i % ACROSS_SLOTS) as f32 * STEP, above + (i / ACROSS_SLOTS) as f32 * STEP);
    }
    let lines = if wears { [0.012, 0.034, 0.052] } else { [0.0, 0.0, 0.0] };
    for (t, y) in p.texts.into_iter().zip(lines) {
        fast(cpu, CLEAR_POINTS, t, &[0]);
        size(cpu, t, ((if wears { 4.0 } else { 6.0 }) * STEP, 0.014));
        put(cpu, t, TOP, root, TOP, (0.0, -EDGE - y));
    }
}

// What the slots show.

fn cut(s: &str, most: usize) -> &str {
    let mut end = s.len().min(most);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn tooltip(cpu: &mut dyn Cpu, button: u32, title: &str, text: &str) {
    let [a, b] = [frames::guest_cstr(cut(title, LONGEST_TITLE)), frames::guest_cstr(cut(text, LONGEST_TEXT))];
    fast(cpu, TOOLTIP, button, &[a, b, 0, 0, 0]);
    heap::free(a);
    heap::free(b);
}

/// A slot filled with an item, or empty: its kind's picture, if it has one.
/// `now`: its texts and clock too, changed or not.
fn fill(cpu: &mut dyn Cpu, s: &mut Slot, item: u32, empty: usize, own: bool, now: bool) {
    let has = Shown { item: id_of(item), of: if item == 0 { 0 } else { rd(item + TYPE) }, charges: if item == 0 { 0 } else { rd(item + CHARGES) }, own };
    let another = s.has.as_ref() != Some(&has);
    if !another && (item == 0 || !now) {
        return;
    }
    s.has = Some(has);
    let (b, data) = (s.button, rd(s.button + DATA));
    let l = language(cpu);
    if item == 0 {
        fast(cpu, DATA_NONE, data, &[]);
        fast(cpu, SHOW_CHARGES, b, &[0]);
        let file = if empty == 0 { BAG_ICON.to_string() } else { format!("ReplaceableTextures\\CommandButtons\\BTN{}.blp", KIND_ICONS[empty]) };
        with_text(cpu, &file, |cpu, at| hook::call_fast(cpu, ICON, b, at, &[]));
        PICTURES.iter().for_each(|o| paint(cpu, rd(b + o), if empty == 0 { NONE } else { DIM }));
        if empty != 0 {
            tooltip(cpu, b, KINDS[l][empty], "");
        }
        fast(cpu, BUTTON_ON, b, &[1]);
        return;
    }
    let [title, text, icon] = reforged_items::shown_as(cpu, item);
    if another {
        fast(cpu, DATA_NONE, data, &[]);
        fast(cpu, DATA_TARGET, data, &[item, 0]);
        fast(cpu, DATA_TARGET, data, &[item, 1]);
        let charges = rd(item + CHARGES);
        if charges != 0 {
            fast(cpu, SET_CHARGES, b, &[charges]);
        }
        fast(cpu, SHOW_CHARGES, b, &[(charges != 0) as u32]);
        wr(data + DATA_HOTKEY, u32::MAX);
        fast(cpu, BUTTON_ON, b, &[1]);
    }
    if !icon.is_empty() {
        with_text(cpu, &icon, |cpu, at| hook::call_fast(cpu, ICON, b, at, &[]));
    }
    PICTURES.iter().for_each(|o| paint(cpu, rd(b + o), PLAIN));
    let of = kind(cpu, item) as usize;
    let text = match KINDS[l].get(of) {
        Some(name) if of != 0 => format!("|cffffcc00{}: {name}|r{}{text}", EQUIPMENT_NAME[l], if text.is_empty() { "" } else { "|n" }),
        _ => text,
    };
    tooltip(cpu, b, &title, &text);
}

/// The clock over a slot whose item cools, as it goes.
fn clock(cpu: &mut dyn Cpu, s: &Slot, unit: u32, item: u32) {
    let (left, whole) = if item == 0 { (0.0, 0.0) } else { cooldown(cpu, unit, item) };
    let b = s.button;
    let part = (left > 0.0 && whole > 0.0).then(|| (1.0 - left / whole).clamp(0.001, 1.0));
    let was = {
        let mut all = CLOCKS.lock().unwrap();
        match part {
            Some(p) => all.insert(b, p),
            None => all.remove(&b),
        }
    };
    if part.is_none() && was.is_some() {
        fast(cpu, NO_CLOCK, b, &[]);
    }
    if part.is_some() && was.is_none() {
        let Some(asked) = clock_asked(cpu) else { return };
        if rd(b + CLOCK_FRAME) == 0 {
            fast(cpu, MAKE_CLOCK, b, &[]);
        }
        let sprite = fast(cpu, SPRITE_OF, rd(b + CLOCK_FRAME), &[]);
        if sprite != 0 {
            fast(cpu, SPRITE_ASKS, sprite, &[asked, b, 0]);
            show(cpu, rd(b + CLOCK_FRAME + 4), true);
        }
    }
}

/// What a clock's sprite asks how far it is (fastcall: the button, where to;
/// a real).
fn clock_asked(cpu: &mut dyn Cpu) -> Option<u32> {
    static AT: AtomicU32 = AtomicU32::new(0);
    if AT.load(Ordering::Relaxed) == 0 {
        let asked: Handler = Arc::new(|c: &mut Call| {
            let part = CLOCKS.lock().unwrap().get(&c.ecx).copied().unwrap_or(0.0);
            wr(c.edx, part.to_bits());
            0
        });
        match cpu.thunk(4, asked) {
            Ok(t) => AT.store(t, Ordering::Relaxed),
            Err(e) => log::error!("the bag: the slots' clock: {e}"),
        }
    }
    Some(AT.load(Ordering::Relaxed)).filter(|t| *t != 0)
}

fn say(cpu: &mut dyn Cpu, p: &mut Panel, unit: u32, wears: bool) {
    let [name, own] = reforged_units::names(cpu, unit);
    let level = fast(cpu, LEVEL, unit, &[]);
    let level = if own.is_empty() { String::new() } else { interface_text(cpu, "INFOPANEL_LEVEL").replace("%u", &level.to_string()).replace("%d", &level.to_string()) };
    let said = match (wears, own.is_empty()) {
        (true, true) => [format!("|cffffcc00{name}|r"), String::new(), String::new()],
        (true, false) => [format!("|cffffcc00{own}|r"), name, level],
        (false, true) => [format!("|cffffcc00{name}|r"), String::new(), String::new()],
        (false, false) => [format!("|cffffcc00{own}|r"), String::new(), String::new()],
    };
    for (t, (to, was)) in p.texts.into_iter().zip(said.iter().zip(&p.said)) {
        if to != was {
            inspector::set_text(cpu, t, to).ok();
        }
    }
    p.said = said;
}

fn interface_text(cpu: &mut dyn Cpu, name: &str) -> String {
    let to = heap::alloc(0x80);
    wr(to, 0);
    with_text(cpu, name, |cpu, at| hook::call_fast(cpu, INTERFACE_TEXT, at, to, &[0x80]));
    let s = unsafe { mem::read_text(to) };
    heap::free(to);
    s
}

/// The unit the panel at the screen's bottom shows, 0 for none.
fn chosen(cpu: &mut dyn Cpu) -> u32 {
    let game = rd(GAME);
    if game == 0 {
        return 0;
    }
    let player = fast(cpu, PLAYER_BY_NUMBER, game, &[rd(game + LOCAL_PLAYER) & 0xFFFF]);
    let selection = rd(player + SELECTION);
    if selection == 0 { 0 } else { fast(cpu, SELECTION_SHOWN, selection, &[]) }
}

/// The item picked up isn't the chosen unit's any more: no longer on the
/// mouse, as one of the inventory.
fn lost(cpu: &mut dyn Cpu, unit: u32) {
    if CARRIED.lock().unwrap().is_none() {
        return;
    }
    let item = carried(cpu);
    if CARRIED.lock().unwrap().is_some() && (unit == 0 || item == 0 || !has(cpu, unit, item)) {
        *CARRIED.lock().unwrap() = None;
        fast(cpu, MODE_END, rd(GAME_UI), &[]);
    }
}

/// Each frame presented: the button by a unit with a bag, the panel as it is.
pub fn frame(cpu: &mut dyn Cpu) {
    // (No bags in this map: nothing to do.)
    if !super::reforged_equipment::on() {
        return;
    }
    let ui = rd(GAME_UI);
    if ui == 0 || host::is_loading() {
        return;
    }
    let mut unit = chosen(cpu);
    lost(cpu, unit);
    let (mut size_, mut wears) = (0, false);
    if unit != 0 && rd(unit + FLAGS) & DEAD == 0 && !frame_hud::hidden() {
        size_ = (bag_size(cpu, unit) as usize).min(MOST);
        wears = can_wear(cpu, unit);
    }
    if size_ == 0 && !wears {
        unit = 0;
    }
    let mut kept = PANEL.lock().unwrap();
    if kept.as_ref().is_some_and(|p| p.ui != ui) {
        // (Gone with the interface.)
        CLOCKS.lock().unwrap().clear();
        *kept = None;
    }
    if unit == 0 {
        if let Some(p) = kept.as_mut() {
            p.open = false;
            p.unit = (0, 0);
            show(cpu, p.root, false);
            show(cpu, p.bag, false);
        }
        return;
    }
    let p = kept.get_or_insert_with(|| {
        switch(true);
        make(cpu, ui)
    });
    let id = id_of(unit);
    if p.unit != id {
        p.unit = id;
        p.open = false;
    }
    let ability = bag_ability(cpu, unit);
    if p.ability != ability {
        p.ability = ability;
        let art = if ability == 0 { 0 } else { fast(cpu, ART, ability, &[]) };
        let art = if art == 0 { String::new() } else { unsafe { mem::read_text(art) } };
        with_text(cpu, if art.is_empty() { BAG_ICON } else { &art }, |cpu, at| hook::call_fast(cpu, ICON, p.bag, at, &[]));
    }
    let title = title_width(cpu, rd(ui + INFO_BAR));
    if p.title != title {
        p.title = title;
        let (at, side) = bag_at(title);
        log::debug!("the bag: the inventory's title {title} wide, the button {side} at {at:?}");
        size(cpu, p.bag, (side, side));
        put(cpu, p.bag, BOTTOM_RIGHT, rd(ui + INFO_BAR), TOP_RIGHT, at);
    }
    show(cpu, p.bag, true);
    // (The game hides the slots of a bag's alone inventory, of none: they stay,
    // covered.)
    if rd(unit + UNIT_INVENTORY) != 0 && fast(cpu, SLOTS, unit, &[]) == 0 {
        show(cpu, rd(rd(ui + INFO_BAR) + INVENTORY), true);
    }
    if ability != 0 {
        card_takes(cpu, ui, ability);
    }
    if !p.open {
        show(cpu, p.root, false);
        return;
    }
    lay(cpu, p, size_, wears);
    let now = host::ticks().wrapping_sub(p.at) >= 200;
    if now {
        p.at = host::ticks();
        say(cpu, p, unit, wears);
    }
    let own = fast(cpu, COMMANDED, unit, &[]) != 0;
    if wears {
        for (i, s) in p.worn.iter_mut().enumerate() {
            let item = worn(cpu, unit, i as u32);
            fill(cpu, s, item, WORN_KIND[i], own, now);
            clock(cpu, s, unit, item);
        }
    }
    for (i, s) in p.slots.iter_mut().take(size_).enumerate() {
        let item = bagged(cpu, unit, i as u32);
        fill(cpu, s, item, 0, own, now);
        clock(cpu, s, unit, item);
    }
    show(cpu, p.root, true);
}

// What's done.

fn listener(cpu: &mut dyn Cpu) -> Option<u32> {
    static AT: AtomicU32 = AtomicU32::new(0);
    frame_events::listener_of(cpu, &AT, told)
}

/// A click on a button of ours: the event's number, its mouse's button (1
/// left, 4 right).
fn told(c: &mut Call) -> u64 {
    let ev = c.arg(0);
    let (number, right) = (rd(ev + 8), rd(ev + 0x10) == 4);
    if number == BAG_BUTTON {
        toggle();
        return 1;
    }
    let Some((unit, open)) = PANEL.lock().unwrap().as_ref().map(|p| (p.unit, p.open)) else { return 0 };
    let place = match number {
        FIRST..BAG_FIRST => Place::Worn(number - FIRST),
        BAG_FIRST..BAG_BUTTON => Place::Bag(number - BAG_FIRST),
        _ => return 0,
    };
    let Some(unit) = object(c.cpu, unit, "CUnit").filter(|_| open) else { return 0 };
    clicked(c.cpu, unit, place, right);
    1
}

#[derive(Clone, Copy)]
enum Place {
    Worn(u32),
    Bag(u32),
}

/// The game's interface asks where an item's to be dropped: the item, 0 for
/// none.
fn carried(cpu: &mut dyn Cpu) -> u32 {
    let ui = rd(GAME_UI);
    let mode = rd(ui + TARGET_MODE);
    if mode == 0 || rd(ui + MODE) != mode || rd(mode + MODE_ORDER) != ORDER_DROP {
        *CARRIED.lock().unwrap() = None;
        return 0;
    }
    // (The mode's own item: ours too.)
    let item = fast(cpu, MODE_ITEM, mode, &[]);
    let mut ours = CARRIED.lock().unwrap();
    if item != 0 && *ours != Some(id_of(item)) {
        *ours = None;
    }
    item
}

/// The local player may do something with the unit.
fn may(cpu: &mut dyn Cpu, unit: u32) -> bool {
    fast(cpu, IN_REPLAY, 0, &[]) == 0 && rd(unit + FLAGS) & DEAD == 0 && fast(cpu, COMMANDED, unit, &[]) != 0
}

fn clicked(cpu: &mut dyn Cpu, unit: u32, place: Place, right: bool) {
    if !may(cpu, unit) {
        return;
    }
    let item = match place {
        Place::Worn(i) => worn(cpu, unit, i),
        Place::Bag(i) => bagged(cpu, unit, i),
    };
    let carried = carried(cpu);
    if carried != 0 {
        if !right && carried != item {
            let m = match place {
                Place::Worn(_) => Move::Equip(carried),
                Place::Bag(i) => Move::ToBag(carried, i),
            };
            send(cpu, unit, &m);
        }
        fast(cpu, MODE_END, rd(GAME_UI), &[]);
        return;
    }
    if item == 0 {
        return;
    }
    if right {
        carry(cpu, unit, item);
        return;
    }
    let m = match place {
        Place::Bag(_) if kind(cpu, item) != 0 => Move::Equip(item),
        Place::Worn(i) if rd(item + ITEM_FLAGS) & USABLE == 0 => Move::Unequip(i),
        _ => Move::Use(item),
    };
    send(cpu, unit, &m);
}

/// The item picked up: the game asks where to, as for one of the inventory.
fn carry(cpu: &mut dyn Cpu, unit: u32, item: u32) {
    let ui = rd(GAME_UI);
    let ability = fast(cpu, ABILITY, unit, &[INVENTORY_ID, 0, 0, 1, 1]);
    if ability == 0 {
        return;
    }
    let of = super::reforged_abilities::method(cpu, ability, M_ABILITY_AS, &[]);
    if fast(cpu, DO, rd(ui + SELECT_MODE), &[0, ORDER_DROP, DROP_HOW, of, item, 1]) == 0 {
        return;
    }
    *CARRIED.lock().unwrap() = Some(id_of(item));
    // (The bar ends the drag of an item it doesn't find: not its own.)
    let bar = rd(rd(ui + INFO_BAR) + INVENTORY);
    wr(bar + BAR_CARRIED, 0);
    wr(bar + BAR_CARRIED + 4, 0);
    let [_, _, icon] = reforged_items::shown_as(cpu, item);
    let world = rd(ui + WORLD_FRAME);
    with_text(cpu, &icon, |cpu, at| fast(cpu, CURSOR, world, &[9, at, 1]));
}

/// A slot of the inventory clicked while a target's asked for: with an item
/// of the bag or the equipment picked up, it goes there.
fn on_slot_clicked(c: &mut Call, original: u32) -> u32 {
    let (mode, edx, ev) = (c.ecx, c.edx, c.arg(0));
    let item = carried(c.cpu);
    if CARRIED.lock().unwrap().is_some() {
        let unit = chosen(c.cpu);
        if item != 0 && unit != 0 {
            let ui = rd(GAME_UI);
            let bar = rd(rd(ui + INFO_BAR) + INVENTORY);
            let slot = fast(c.cpu, BAR_SLOT, bar, &[rd(ev + 0xC)]) as i32;
            if slot >= 0 && rd(ev + 0x10) != 4 && may(c.cpu, unit) {
                send(c.cpu, unit, &Move::ToSlot(item, slot as u32));
            }
            fast(c.cpu, MODE_END, ui, &[]);
            return 1;
        }
    }
    hook::call_fast(c.cpu, original, mode, edx, &[ev])
}

/// A unit clicked with an item of the bag or the equipment picked up: given
/// to it, pawned. (The game's own order takes the inventory's only.)
fn on_widget_clicked(c: &mut Call, original: u32) -> u32 {
    let (mode, edx, args) = (c.ecx, c.edx, [c.arg(0), c.arg(1), c.arg(2)]);
    let [widget, button, _] = args;
    if button == 1 && widget != 0 && inspector::class(widget) == "CUnit" {
        let item = carried(c.cpu);
        if item != 0 && CARRIED.lock().unwrap().is_some() {
            let unit = chosen(c.cpu);
            if unit != 0 && may(c.cpu, unit) {
                send(c.cpu, unit, &Move::Give(item, widget));
            }
            fast(c.cpu, MODE_END, rd(GAME_UI), &[]);
            return 1;
        }
    }
    hook::call_fast(c.cpu, original, mode, edx, &args)
}

/// A button of the card clicked: the bag's opens the panel.
fn on_card_clicked(c: &mut Call, original: u32) -> u32 {
    let (mode, edx, ev) = (c.ecx, c.edx, c.arg(0));
    let button = rd(ev + 0xC);
    let of = if button == 0 { 0 } else { rd(rd(button + DATA) + DATA_ID) };
    if of != 0 && rd(ev + 0x10) != 4 {
        let unit = chosen(c.cpu);
        if unit != 0 && bag_ability(c.cpu, unit) == of {
            toggle();
            return 1;
        }
    }
    hook::call_fast(c.cpu, original, mode, edx, &[ev])
}

/// The bag's button on the card takes a click: a passive ability's doesn't.
fn card_takes(cpu: &mut dyn Cpu, ui: u32, ability: u32) {
    for b in frames::children_of(rd(ui + CARD), false) {
        if rd(b) == COMMAND_BUTTON_KIND && rd(rd(b + DATA) + DATA_ID) == ability && rd(b + TAKES) & 0x10 == 0 {
            fast(cpu, BUTTON_TAKES, b, &[0x10]);
        }
    }
}

fn toggle() {
    if let Some(p) = PANEL.lock().unwrap().as_mut() {
        p.open = !p.open;
        p.at = 0;
    }
}

/// The command: the unit, what, the item, a slot.
fn send(cpu: &mut dyn Cpu, unit: u32, m: &Move) {
    let (what, item, slot) = match *m {
        Move::Give(i, to) => (5, i, to),
        Move::Equip(i) => (0, i, 0),
        Move::Unequip(s) => (1, 0, s),
        Move::ToBag(i, s) => (2, i, s),
        Move::ToSlot(i, s) => (3, i, s),
        Move::Use(i) => (4, i, 0),
        Move::Drop(..) | Move::UseTarget(..) | Move::UsePoint(..) => return,
    };
    let (u, i) = (id_of(unit), id_of(item));
    let (a, b) = if what == 5 { id_of(slot) } else { (slot, 0) };
    let numbers = format!("{:x} {:x} {what:x} {:x} {:x} {a:x} {b:x}", u.0, u.1, i.0, i.1);
    frame_events::send_as(cpu, OURS, numbers.as_bytes(), b"");
}

fn read(numbers: &str) -> Option<[u32; 7]> {
    let n: Vec<u32> = numbers.split(' ').map(|x| u32::from_str_radix(x, 16)).collect::<Result<_, _>>().ok()?;
    n.try_into().ok()
}

/// Whether the item's the unit's, wherever it has it.
fn has(cpu: &mut dyn Cpu, unit: u32, item: u32) -> bool {
    (0..WORN as u32).any(|i| worn(cpu, unit, i) == item)
        || (0..bag_size(cpu, unit)).any(|i| bagged(cpu, unit, i) == item)
        || (0..fast(cpu, SLOTS, unit, &[])).any(|i| fast(cpu, IN_SLOT, unit, &[i]) == item)
}

/// The command comes to every player's game, in the same turn.
pub fn came(cpu: &mut dyn Cpu, player: u32, numbers: &str) {
    let Some([u, v, what, i, j, slot, more]) = read(numbers) else { return };
    let Some(unit) = object(cpu, (u, v), "CUnit") else { return };
    if rd(unit + FLAGS) & DEAD != 0 || fast(cpu, COMMANDED_BY, unit, &[player]) == 0 {
        return;
    }
    // (Its own items alone: none from the ground afar.)
    let item = object(cpu, (i, j), "CItem").filter(|i| has(cpu, unit, *i));
    let m = match (what, item) {
        (0, Some(i)) => Move::Equip(i),
        (1, _) => Move::Unequip(slot),
        (2, Some(i)) => Move::ToBag(i, slot),
        (3, Some(i)) => Move::ToSlot(i, slot),
        (4, Some(i)) => Move::Use(i),
        (5, Some(i)) => match object(cpu, (slot, more), "CUnit") {
            Some(to) => Move::Give(i, to),
            None => return,
        },
        _ => return,
    };
    let mut done = act(cpu, unit, m);
    // (One that takes none: on the ground there, as the game does.)
    if let Move::Give(i, to) = m
        && !done
    {
        let at = heap::alloc(12);
        super::reforged_abilities::method(cpu, to, M_PLACE, &[at, 0, u32::MAX, 0]);
        let (x, y) = (f32::from_bits(rd(at)), f32::from_bits(rd(at + 4)));
        heap::free(at);
        done = act(cpu, unit, Move::Drop(i, x, y));
    }
    log::debug!("the bag: player {player}: {m:?}: {done}");
    // Its spell is made now in every game: one that wants a target has its
    // command asked by the player's own, one not used is told why not.
    if let Move::Use(_) = m
        && player == rd(rd(GAME) + LOCAL_PLAYER) & 0xFFFF
        && chosen(cpu) == unit
        && may(cpu, unit)
        && let Some(i) = object(cpu, (i, j), "CItem")
    {
        let how = fast(cpu, USE_HOW, i, &[]);
        if how & AT_ONCE == 0 || !done {
            let order = fast(cpu, USE_ORDER, i, &[1]);
            if order != NO_ORDER {
                fast(cpu, DO, rd(rd(GAME_UI) + SELECT_MODE), &[0, order, how, i, 0, 1]);
            }
        }
    }
    if let Some(p) = PANEL.lock().unwrap().as_mut() {
        p.at = 0;
    }
}

/// A message about to be handled by the game's window: whether it's the
/// panel's alone (Esc closes it, unless an item's picked up or text typed).
pub fn message(cpu: &mut dyn Cpu, m: &Msg) -> bool {
    if m.msg != 0x100 || m.wparam != 0x1B || m.hwnd != host::shown_window() || MINE[0].load(Ordering::Relaxed) == 0 {
        return false;
    }
    let ui = rd(GAME_UI);
    if !PANEL.lock().unwrap().as_ref().is_some_and(|p| p.open && p.ui == ui) || rd(ui + MODE) != rd(ui + SELECT_MODE) || reforged_input::typing() {
        return false;
    }
    if let Some(p) = PANEL.lock().unwrap().as_mut() {
        p.open = false;
    }
    frame(cpu);
    true
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    // (The frames go with the interface.)
    switch(false);
    *PANEL.lock().unwrap() = None;
    *CARRIED.lock().unwrap() = None;
    CLOCKS.lock().unwrap().clear();
    MINE.iter().for_each(|m| m.store(0, Ordering::Relaxed));
}

type Around = fn(&mut Call, u32) -> u32;
const AROUND: &[(u32, u16, Around)] = &[(MODE_SLOT_CLICKED, 4, on_slot_clicked), (CARD_CLICKED, 4, on_card_clicked), (WIDGET_CLICKED, 12, on_widget_clicked)];

pub fn install(cpu: &mut dyn Cpu) {
    for &(at, pop, f) in AROUND {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: Handler = Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, false) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                HOOKS.lock().unwrap().push(sw);
            }
            Err(e) => log::error!("the bag: the hook at {at:#x}: {e}"),
        }
    }
}

fn switch(on: bool) {
    HOOKS.lock().unwrap().iter().for_each(|s| hook::set_switch(s, on));
}

pub fn save(_w: &mut Vec<u8>) {}

pub fn load(_cpu: &mut dyn Cpu, _r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    forget();
    Ok(())
}

pub const NATIVES: &[Native] = &[];

#[cfg(test)]
#[path = "equipment_panel.test.rs"]
mod tests;
