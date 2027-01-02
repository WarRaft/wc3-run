//! The UI's frames for a map's script: Reforged's natives (`BlzGetOriginFrame`,
//! `BlzFrameSetPoint`, `BlzFrameSetText`, `BlzFrameSetTexture`,
//! `BlzFrameSetModel` ...: text, textures and models as Edit UI sets them,
//! `src/game/inspector.rs`; a map's own frames of its FDF: `BlzLoadTOCFile`,
//! `BlzCreateFrame`, `BlzCreateFrameByType` ...: `src/game/fdf.rs`), UjAPI's origin frames where Reforged has none
//! (their numbers from 23 on), on Game.dll 1.26a's own frame functions.
//!
//! A `framehandle` is ours, not the game's: a number below the game's
//! handles (0x100000), which the game neither counts references of nor
//! syncs. So a frame may be asked for, changed and made in one player's
//! game alone (in `GetLocalPlayer()`'s branch): its number is what the
//! frame is (an origin frame's kind and index; a named frame's name and
//! context, hashed), the same in every player's game whatever each asked
//! for first. It's found again at each use: what the game made again (the
//! UI after a load) is still found. `BlzEnableCursor` is here too: the
//! UI's cursor, kept as the frames are.

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::{hook, mem};

/// Game.dll's CGameUI (made with the game's UI; 0 before it).
const GAME_UI: u32 = 0x6FAB_4F80;
/// CScreenFrame's (the GameUI's) cursor, made when first asked (thiscall,
/// the GameUI and 1; at its +0x16C): what `EnableUserControl` shows (its
/// vtable's +0xD4) and hides (+0xD0).
const CURSOR_OF: u32 = 0x6F60_A6E0;
/// The game window's client size in pixels (floats).
const WINDOW_WIDTH: u32 = 0x6FAD_E91C;
const WINDOW_HEIGHT: u32 = 0x6FAD_E918;
/// CLayoutFrame's (thiscall).
pub(crate) const SET_POINT: u32 = 0x6F60_6770;
pub(crate) const SET_ABS_POINT: u32 = 0x6F60_61B0;
pub(crate) const CLEAR_ALL_POINTS: u32 = 0x6F60_6270;
pub(crate) const SET_ALL_POINTS: u32 = 0x6F60_67F0;
pub(crate) const SET_WIDTH: u32 = 0x6F60_5D90;
pub(crate) const SET_HEIGHT: u32 = 0x6F60_5DB0;
/// A CFrame's (fastcall: the name, the context) and a CSimpleFrame's.
const FRAME_BY_NAME: u32 = 0x6F5F_A970;
const SIMPLE_FRAME_BY_NAME: u32 = 0x6F61_C770;
/// A name taken out of their tables as its frame goes (fastcall: the same).
const FORGET_NAME: u32 = 0x6F5F_A790;
const SIMPLE_FORGET_NAME: u32 = 0x6F61_C1B0;
/// CLayer's (a CFrame's) and CSimpleFrame's (thiscall).
pub(crate) const LAYER_SHOW: u32 = 0x6F5F_E690;
pub(crate) const LAYER_HIDE: u32 = 0x6F5F_E6F0;
pub(crate) const SIMPLE_SHOW: u32 = 0x6F60_9B50;
pub(crate) const SIMPLE_HIDE: u32 = 0x6F60_9AD0;
/// A string's text by its id (stdcall), a text's string id (fastcall:
/// the text; as I2S makes its result).
const STRING_TEXT: u32 = 0x6F3B_AA40;
const STRING_OF: u32 = 0x6F3B_AA20;
/// A CFrame's CLayoutFrame (a CSimpleFrame is one itself).
const LAYOUT: u32 = 0xB4;
/// A frame made of its definition by name: a CFrame's (fastcall: the
/// name, the parent; unused, the priority, the context) and a
/// CSimpleFrame's (the name, the parent; the context). Each registers it
/// (and its children) by name and context, as the game's are found.
const CREATE_FRAME: u32 = 0x6F5C_9560;
const CREATE_SIMPLE_FRAME: u32 = 0x6F5C_9610;
/// A frame's name set (thiscall: the name, copied; the context): its
/// last unregistered, it registered by this one, as the game names a
/// frame made of its definition. A CFrame's, a CSimpleFrame's.
const RENAME: u32 = 0x6F60_68A0;
const SIMPLE_RENAME: u32 = 0x6F60_8570;
/// CGameUI's root of simple frames (the console's parent).
const SIMPLE_ROOT: u32 = 0x428;
/// The GameUI's two tooltips (their words), made when first asked for
/// (fastcall).
const TOOLTIP: u32 = 0x1C8 / 4;
const UBER_TOOLTIP: u32 = 0x1CC / 4;
const MAKE_TOOLTIP: u32 = 0x6F2F_4790;
const MAKE_UBER_TOOLTIP: u32 = 0x6F2F_4820;

/// How a frame is found.
#[derive(Clone, PartialEq)]
enum Ref {
    Origin(u32, u32),
    /// The game's own, by its name and context.
    Name(String, u32),
    /// One the script made: its name and context, the place in the script
    /// it's made at (its calls: `called_at`), how many of them were made
    /// there before (two of a name are two frames, as in Reforged).
    Made(String, u32, u32, u32),
    /// One the script made for its player alone (a `localframe`): which.
    Local(u32),
    /// One made with it by its definition: its number, the child's name.
    In(u32, String),
    /// A frame neither an origin frame nor found by its name: its
    /// parent's number, its place among the parent's children.
    Child(u32, u32),
    /// A nameless String or Texture: its simple frame's number, its place
    /// among those of it.
    Region(u32, u32),
}

/// Frames by number. A number is what the frame is, not when it was
/// asked for: an origin frame's from its kind and index, a named one's
/// from its name and context, one's the script made from where it's made and
/// how many of them were made there before too (the next free one on a clash, which two
/// names in one map hardly make): asked for in one player's game alone,
/// it shifts no other's number.
static FRAMES: std::sync::Mutex<std::collections::BTreeMap<u32, Ref>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Origin frames' numbers: 1 + kind * 256 + index (kinds under 64).
const NAMED: u32 = 0x1_0000;
/// From here to `NAMED` a player's own: a `localframe`'s, and those found
/// by it. Taken in turn, so no other's is shifted by them.
const LOCAL: u32 = 0x8000;

fn is_local(h: u32) -> bool {
    (LOCAL..NAMED).contains(&h)
}

/// Refs by a local frame are the player's own too.
fn is_own(r: &Ref) -> bool {
    match r {
        Ref::Local(_) => true,
        Ref::In(of, _) | Ref::Child(of, _) | Ref::Region(of, _) => is_local(*of),
        _ => false,
    }
}

fn number(r: Ref) -> u64 {
    let mut f = FRAMES.lock().unwrap();
    // (Room for one always: else no end to the search below.)
    if f.len() as u32 >= 0xF_0000 - 1 {
        log::error!("frames: no numbers left");
        return 0;
    }
    if is_own(&r) {
        if let Some((n, _)) = f.range(LOCAL..NAMED).find(|x| *x.1 == r) {
            return *n as u64;
        }
        let Some(n) = (LOCAL..NAMED).find(|n| !f.contains_key(n)) else {
            log::error!("frames: no numbers of local frames left");
            return 0;
        };
        f.insert(n, r);
        return n as u64;
    }
    let hash = |bytes: &mut dyn Iterator<Item = u8>| {
        let mut h: u32 = 0x811C_9DC5;
        for b in bytes {
            h = (h ^ b as u32).wrapping_mul(0x0100_0193);
        }
        NAMED + h % (0x10_0000 - NAMED)
    };
    let mut n = match &r {
        // Not kept: its number says which.
        Ref::Origin(k, i) if *k < 64 && *i < 256 => return (1 + k * 256 + i) as u64,
        Ref::Origin(..) | Ref::Local(_) => return 0,
        // FNV-1a of the name, then the context.
        Ref::Name(name, ctx) => hash(&mut name.bytes().chain(ctx.to_le_bytes())),
        // (No name has a 0 byte.)
        Ref::Made(name, ctx, place, k) => hash(&mut name.bytes().chain([0]).chain(ctx.to_le_bytes()).chain(place.to_le_bytes()).chain(k.to_le_bytes())),
        Ref::In(made, name) => hash(&mut [0, 0].into_iter().chain(made.to_le_bytes()).chain(name.bytes())),
        // Its parent's number and its place.
        Ref::Region(parent, i) => hash(&mut [0, 1].into_iter().chain(parent.to_le_bytes()).chain(i.to_le_bytes())),
        Ref::Child(parent, i) => hash(&mut [0].into_iter().chain(parent.to_le_bytes()).chain(i.to_le_bytes())),
    };
    loop {
        match f.get(&n) {
            Some(x) if *x == r => return n as u64,
            Some(_) => n = if n + 1 >= 0x10_0000 { NAMED } else { n + 1 },
            None => {
                f.insert(n, r);
                return n as u64;
            }
        }
    }
}

fn rd(at: u32) -> u32 {
    if at < 0x1_0000 || !mem::readable(at, 4) {
        return 0;
    }
    unsafe { mem::read_u32(at) }
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

/// The origin frames' kinds [`origin`] finds (jvm.j's `ORIGIN_FRAME_*`,
/// checked by `src/game/jvm.rs`'s test).
pub const ORIGIN_KINDS: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 26, 27, 28, 31, 32, 33];

/// The frame and whether it's a CFrame (its layout at +0xB4).
pub(super) fn origin(kind: u32, i: u32) -> Option<(u32, bool)> {
    let ui = rd(GAME_UI);
    if ui == 0 || !ORIGIN_KINDS.contains(&kind) {
        return None;
    }
    let w = |k: u32| rd(ui + 4 * k);
    // A button of a panel (the command card, the hero bar): its rows.
    let panel = |bar: u32, row: u32, col: u32| rd(rd(rd(bar + 0x154) + 16 * row + 8) + 4 * col);
    let hero = |i: u32| panel(w(247), i, 0);
    let buffs = || rd(rd(w(241) + 76 * 4) + 91 * 4);
    let system = |i: u32| [78, 76, 77, 88].get(i as usize).map(|k| rd(w(244) + 4 * k));
    let (p, complex) = match kind {
        0 => (ui, true),
        1 if i < 12 => (panel(w(242), i / 4, i % 4), false),
        2 => (w(247), false),
        3 => (hero(i), false),
        4 => (rd(hero(i) + 115 * 4), false),
        5 => (rd(hero(i) + 116 * 4), false),
        // Its light while there are skills to learn, in a CFrame of its own.
        6 => (rd(hero(i) + 118 * 4), true),
        7 if i < 6 => (rd(rd(rd(w(241) + 82 * 4) + 76 * 4) + 4 * (2 * i + 1)), false),
        8 => (w(240), true),
        9 if i < 5 => (w(258 + i), false),
        10 | 32 => (system(i)?, false),
        11 => (w(TOOLTIP), false),
        12 => (w(UBER_TOOLTIP), false),
        13 => (w(251), false),
        14 => (w(250), false),
        15 => (w(252), false),
        16 => (w(253), true),
        17 => (w(239), true),
        18 => (rd(ui + SIMPLE_ROOT), false),
        // The console's lines by the portrait, made as the first unit is in it.
        19 | 20 => (rd(w(253) + 0x240 + 4 * (kind - 19)), false),
        21 => (buffs(), false),
        22 => (rd(buffs() + 87 * 4), false),
        23 => (w(254), true),
        26 => (w(241), false),
        27 => (w(242), false),
        28 => (w(243), false),
        31 => (w(244), false),
        33 => (w(248), false),
        _ => return None,
    };
    (p != 0).then_some((p, complex))
}

/// A tooltip of the game's made, if it isn't yet.
fn made_by_now(cpu: &mut dyn Cpu, kind: u32) {
    let ui = rd(GAME_UI);
    let (at, make) = match kind {
        11 => (TOOLTIP, MAKE_TOOLTIP),
        12 => (UBER_TOOLTIP, MAKE_UBER_TOOLTIP),
        _ => return,
    };
    if ui != 0 && rd(ui + 4 * at) == 0 {
        hook::call_fast(cpu, make, ui, 0, &[]);
    }
}

/// Every origin frame there is now: its kind, index, whether it's a
/// CFrame (one found by more than one kind: the first, as [`canon`]).
pub(super) fn origins() -> std::collections::HashMap<u32, (u32, u32, bool)> {
    let mut out = std::collections::HashMap::new();
    for &k in ORIGIN_KINDS {
        for i in 0..16 {
            if let Some((f, complex)) = origin(k, i) {
                out.entry(f).or_insert((k, i, complex));
            }
        }
    }
    out
}

/// A kind's constant, as jvm.j has it: `ORIGIN_FRAME_COMMAND_BUTTON`.
pub(super) fn origin_name(kind: u32) -> Option<&'static str> {
    let made = format!("= ConvertOriginFrameType({kind})");
    super::jvm::JVM_J.lines().find(|l| l.trim_end().ends_with(&made))?.split_whitespace().nth(2)
}

/// A script's string.
pub(super) fn text(cpu: &mut dyn Cpu, id: u32) -> String {
    String::from_utf8_lossy(&bytes(cpu, id)).into_owned()
}

/// Its bytes: a script may cut a string inside a character.
pub(super) fn bytes(cpu: &mut dyn Cpu, id: u32) -> Vec<u8> {
    let p = cpu.call(STRING_TEXT, &[id]);
    unsafe { mem::read_bytes(p) }
}

pub fn guest_cstr(s: impl AsRef<[u8]>) -> u32 {
    let s = s.as_ref();
    let a = crate::win::heap::alloc(s.len() as u32 + 1);
    unsafe {
        mem::write(a, s);
        mem::write(a + s.len() as u32, &[0]);
    }
    a
}

/// A string returned to the script.
pub fn give_string(cpu: &mut dyn Cpu, s: impl AsRef<[u8]>) -> u64 {
    let s = guest_cstr(s);
    let id = hook::call_fast(cpu, STRING_OF, s, 0, &[]);
    crate::win::heap::free(s);
    id as u64
}

/// No UI yet (the map's initialization).
pub fn no_ui() -> bool {
    rd(GAME_UI) == 0
}

/// What the script made on the GameUI there is: each frame made, by its
/// number, with those its definition made in it (first itself; 0: gone),
/// in the order they were made; whose each is.
#[derive(Default)]
struct Born {
    count: u32,
    made: std::collections::HashMap<u32, (u32, Vec<(u32, bool)>)>,
    whose: std::collections::HashMap<u32, u32>,
    /// The game's own whose names the script's took.
    shadowed: std::collections::HashMap<(String, u32), (u32, bool)>,
    /// Strings and Textures found: by their frames made (0: the game's),
    /// their name, the context.
    regions: std::collections::HashMap<(u32, String, u32), u32>,
    /// Those the script renamed, by their numbers (found by them still).
    renamed: std::collections::HashMap<u32, (u32, bool)>,
}

static BORN: std::sync::LazyLock<std::sync::Mutex<Born>> = std::sync::LazyLock::new(Default::default);

/// A frame and all in it, itself first.
fn with_children(p: u32, complex: bool) -> Vec<(u32, bool)> {
    let mut all = vec![(p, complex)];
    let mut at = 0;
    while at < all.len() {
        all.extend(children_of(all[at].0, complex).into_iter().map(|c| (c, complex)));
        at += 1;
    }
    all
}

impl Born {
    fn add(&mut self, number: u32, p: u32, complex: bool) {
        let all = with_children(p, complex);
        self.whose.extend(all.iter().map(|f| (f.0, number)));
        self.count += 1;
        self.made.insert(number, (self.count, all));
        self.regions.clear();
    }

    /// A frame gone, those in it now with it.
    fn gone(&mut self, p: u32, complex: bool) {
        for (f, _) in with_children(p, complex) {
            if let Some(all) = self.whose.remove(&f).and_then(|n| self.made.get_mut(&n)) {
                all.1.iter_mut().filter(|x| x.0 == f).for_each(|x| x.0 = 0);
            }
            self.shadowed.retain(|_, s| s.0 != f);
            self.renamed.retain(|_, s| s.0 != f);
        }
        self.regions.clear();
    }
}

/// Where the script calls the native that makes a frame, before each.
static PLACE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn called_at(place: u32) {
    PLACE.store(place, std::sync::atomic::Ordering::Relaxed);
}

/// How many of a name and context the script has made at each place.
static TIMES: std::sync::Mutex<std::collections::BTreeMap<(String, u32, u32), u32>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The number of a frame the script is to make.
fn next(name: &str, ctx: u32, place: u32) -> u32 {
    let k = TIMES.lock().unwrap().get(&(name.to_string(), ctx, place)).copied().unwrap_or(0);
    number(Ref::Made(name.into(), ctx, place, k)) as u32
}

/// The frame the game's tables of names have now.
fn tabled(cpu: &mut dyn Cpu, name: &str, ctx: u32) -> Option<(u32, bool)> {
    let s = guest_cstr(name);
    let f = hook::call_fast(cpu, FRAME_BY_NAME, s, ctx, &[]);
    let r = if f != 0 {
        Some((f, true))
    } else {
        let f = hook::call_fast(cpu, SIMPLE_FRAME_BY_NAME, s, ctx, &[]);
        (f != 0).then_some((f, false))
    };
    crate::win::heap::free(s);
    r
}

/// The game's own frame of a name (not the script's that took it), or a
/// String or Texture of its own simple frames' (not a frame: its FDF name
/// its own, +0x84), as Reforged finds it: by the frame tree; its context
/// its frame's.
fn by_name(cpu: &mut dyn Cpu, name: &str, ctx: u32) -> Option<(u32, bool)> {
    if let Some(&f) = BORN.lock().unwrap().shadowed.get(&(name.to_string(), ctx)) {
        return Some(f);
    }
    if let Some(f) = tabled(cpu, name, ctx) {
        return (!BORN.lock().unwrap().whose.contains_key(&f.0)).then_some(f);
    }
    region_of(0, name, ctx).map(|f| (f, false))
}

/// A String or Texture by its name: of what a frame made has (its
/// number), of the game's own frames (0).
fn region_of(made: u32, name: &str, ctx: u32) -> Option<u32> {
    let key = (made, name.to_string(), ctx);
    if let Some(&f) = BORN.lock().unwrap().regions.get(&key) {
        return Some(f);
    }
    // (One made loses its context as another takes its name.)
    let all = crate::game::inspector::regions_named(name);
    let mut born = BORN.lock().unwrap();
    let f = all.into_iter().find(|&(_, of, c)| born.whose.get(&of).copied().unwrap_or(0) == made && (made != 0 || c == ctx))?.0;
    born.regions.insert(key, f);
    Some(f)
}

/// One made with a frame the script made, by its name.
fn within(made: u32, name: &str) -> Option<(u32, bool)> {
    {
        let born = BORN.lock().unwrap();
        let all = &born.made.get(&made)?.1;
        if let Some(&f) = all.iter().skip(1).rfind(|f| f.0 != 0 && name_of(f.0, f.1).0 == name) {
            return Some(f);
        }
        if all.iter().all(|f| f.0 == 0 || f.1) {
            return None;
        }
    }
    region_of(made, name, 0).map(|f| (f, false))
}

/// A framehandle's frame now.
pub fn frame(cpu: &mut dyn Cpu, h: u32) -> Option<(u32, bool)> {
    // An origin frame's number says which (a save's too, the table empty).
    let r = if (1..LOCAL).contains(&h) { Ref::Origin((h - 1) / 256, (h - 1) % 256) } else { FRAMES.lock().unwrap().get(&h)?.clone() };
    if let (Ref::Name(..) | Ref::In(..), Some(&f)) = (&r, BORN.lock().unwrap().renamed.get(&h)) {
        return Some(f);
    }
    match r {
        Ref::Origin(k, i) => {
            made_by_now(cpu, k);
            origin(k, i)
        }
        Ref::Name(n, ctx) => by_name(cpu, &n, ctx),
        Ref::Made(..) | Ref::Local(_) => BORN.lock().unwrap().made.get(&h).map(|m| m.1[0]).filter(|f| f.0 != 0),
        Ref::In(made, n) => within(made, &n),
        Ref::Region(parent, i) => {
            let (p, _) = frame(cpu, parent)?;
            crate::game::frame_values::regions_of(p).get(i as usize).map(|&r| (r, false))
        }
        Ref::Child(parent, i) => {
            let (p, complex) = frame(cpu, parent)?;
            places(p, complex).get(i as usize).filter(|&&c| c != 0).map(|&c| (c, complex))
        }
    }
}

/// A frame's parent (a CFrame's +0x20, a CSimpleFrame's +0x6C: a frame
/// of its kind; 0 none).
fn parent_of(p: u32, complex: bool) -> u32 {
    rd(p + if complex { 0x20 } else { 0x6C })
}

/// A frame's children in the order they were put there (Storm's lists:
/// the first node the terminator's next, a node's next its link's): a
/// CFrame's (+0x1C; the node's next at +8, the child at +0xC), a
/// CSimpleFrame's (+0x120; +4, +8). A simple frame's Strings and Textures
/// aren't among them, nor is what's ours, not the map's (the bag's panel:
/// made for one player, so it'd be in one player's numbers alone).
pub fn children_of(p: u32, complex: bool) -> Vec<u32> {
    let (head, next, child) = if complex { (0x1C, 8, 0xC) } else { (0x120, 4, 8) };
    let mut out = Vec::new();
    let mut node = rd(p + head);
    while (node as i32) > 0 && out.len() < 10_000 {
        let c = rd(node + child);
        if c != 0 && !crate::game::equipment_panel::is_ours(c) {
            out.push(c);
        }
        node = rd(node + next);
    }
    out
}

/// A frame's children by the places they were first seen at, of the
/// GameUI now (the key its children's parent): a child moved, destroyed or
/// made shifts no other's, so a nameless child's number stays its own.
static PLACES: std::sync::Mutex<(u32, std::collections::BTreeMap<u32, Vec<u32>>)> = std::sync::Mutex::new((0, std::collections::BTreeMap::new()));

/// The children's places in `v` brought up to now: the gone 0, the new
/// after the others.
fn placed(v: &mut Vec<u32>, p: u32, complex: bool) {
    let is = |f: u32| !crate::game::inspector::class(f).is_empty();
    let now = children_of(p, complex);
    for c in v.iter_mut().filter(|c| **c != 0 && !now.contains(c)) {
        // Moved to another parent, or gone.
        let there = is(*c) && {
            let q = parent_of(*c, complex);
            q != 0 && is(q) && children_of(q, complex).contains(c)
        };
        if !there {
            *c = 0;
        }
    }
    for c in now {
        // (A frame the script made has a number by itself, maybe in one
        // player's game alone: no place.)
        let born = {
            let b = BORN.lock().unwrap();
            b.whose.get(&c).and_then(|n| b.made.get(n)).is_some_and(|m| m.1[0].0 == c)
        };
        if !born && !v.contains(&c) {
            v.push(c);
        }
    }
}

/// What [`places`] would give, nothing kept (Edit UI looks, the map's own
/// first look stays the one that numbers them).
pub(super) fn places_now(p: u32, complex: bool) -> Vec<u32> {
    let mut v = {
        let all = PLACES.lock().unwrap();
        if all.0 == rd(GAME_UI) { all.1.get(&p).cloned().unwrap_or_default() } else { Vec::new() }
    };
    placed(&mut v, p, complex);
    v
}

/// A frame's children's places, brought up to now ([`placed`]). Asked
/// before its children are changed, too.
pub(super) fn places(p: u32, complex: bool) -> Vec<u32> {
    let mut all = PLACES.lock().unwrap();
    let ui = rd(GAME_UI);
    if all.0 != ui {
        *all = (ui, Default::default());
    }
    let v = all.1.entry(p).or_default();
    placed(v, p, complex);
    v.clone()
}

/// The parent a child was first seen under (still there), if another than
/// its parent now.
fn first_parent(p: u32) -> Option<u32> {
    let all = PLACES.lock().unwrap();
    if all.0 != rd(GAME_UI) {
        return None;
    }
    all.1.iter().find(|(q, v)| v.contains(&p) && !crate::game::inspector::class(**q).is_empty()).map(|(q, _)| *q)
}

/// A frame's own name and context (a CFrame's +0x160, +0x164; a
/// CSimpleFrame's +0x7C, +0x80; a String's or Texture's its FDF name,
/// +0x84, context 0), "" none.
pub(super) fn name_of(p: u32, complex: bool) -> (String, u32) {
    let (name, ctx) = given_name(p, complex);
    // One by its type, of no name: our definition's isn't its.
    (if name.starts_with("wc3run:") { String::new() } else { name }, ctx)
}

fn given_name(p: u32, complex: bool) -> (String, u32) {
    let (at, ctx) = if complex {
        (rd(p + 0x160), rd(p + 0x164))
    } else if region(p) {
        (rd(p + 0x84), 0)
    } else {
        (rd(p + 0x7C), rd(p + 0x80))
    };
    let name = if at == 0 || !mem::readable(at, 1) { String::new() } else { unsafe { mem::read_text(at) } };
    (name, ctx)
}

/// How a frame of the game's is found again: as an origin frame, by its
/// name (if that finds it), else by its place under the parent it was
/// first seen under (found so). One frame, one number, whichever way the script reached it.
fn canon(cpu: &mut dyn Cpu, p: u32, complex: bool) -> Option<Ref> {
    for &k in ORIGIN_KINDS {
        for i in 0..16 {
            if origin(k, i) == Some((p, complex)) {
                return Some(Ref::Origin(k, i));
            }
        }
    }
    let renamed = BORN.lock().unwrap().renamed.iter().find(|r| r.1.0 == p).map(|r| *r.0);
    if let Some(h) = renamed {
        return FRAMES.lock().unwrap().get(&h).cloned();
    }
    let (name, ctx) = name_of(p, complex);
    let whose = BORN.lock().unwrap().whose.get(&p).copied();
    if let Some(made) = whose {
        if BORN.lock().unwrap().made.get(&made).is_some_and(|m| m.1[0].0 == p) {
            return FRAMES.lock().unwrap().get(&made).cloned();
        }
        if !name.is_empty() && within(made, &name).map(|f| f.0) == Some(p) {
            return Some(Ref::In(made, name));
        }
    } else if !name.is_empty() && by_name(cpu, &name, ctx).map(|f| f.0) == Some(p) {
        return Some(Ref::Name(name, ctx));
    }
    if region(p) {
        // (+0x74 the simple frame it's drawn by.)
        let of = rd(p + 0x74);
        let i = crate::game::frame_values::regions_of(of).iter().position(|&r| r == p)?;
        let r = canon(cpu, of, false)?;
        return Some(Ref::Region(number(r) as u32, i as u32));
    }
    let parent = first_parent(p).unwrap_or_else(|| parent_of(p, complex));
    if parent == 0 {
        return None;
    }
    let i = places(parent, complex).iter().position(|&c| c == p)?;
    let r = canon(cpu, parent, complex)?;
    Some(Ref::Child(number(r) as u32, i as u32))
}

pub(super) fn layout(cpu: &mut dyn Cpu, h: u32) -> Option<u32> {
    frame(cpu, h).map(|(p, complex)| if complex { p + LAYOUT } else { p })
}

/// What the script made of a frame: ours, put on the game's frame as it's
/// set, and again whenever the game makes its UI again (a load).
#[derive(Clone, Default)]
struct State {
    /// Its points cleared (before those below).
    cleared: bool,
    /// Its points: the point, then the frame it's by (0: absolute), that
    /// frame's point, the offsets' bits.
    points: std::collections::BTreeMap<u32, (u32, u32, u32, u32)>,
    /// All its points by another's.
    all: Option<u32>,
    size: Option<(u32, u32)>,
    visible: Option<bool>,
    /// Its text (a TEXT's, a simple frame's String).
    text: Option<String>,
    /// Its texture (a BACKDROP's background, a simple frame's Texture's
    /// File) and whether it's blended.
    texture: Option<(String, bool)>,
    /// Its model (a SPRITE's) and the camera it's seen by.
    model: Option<(String, u32)>,
    /// Its value, its least and most, its step (`frame_values`; the
    /// reals' bits), an edit box's most bytes.
    value: Option<u32>,
    range: Option<(u32, u32)>,
    step: Option<u32>,
    limit: Option<u32>,
    enabled: Option<bool>,
    /// Its text's font (its file, its height, its flags) and place in its
    /// frame (down, across: `frame_looks`), its level.
    font: Option<(String, u32, u32)>,
    align: Option<(u32, u32)>,
    level: Option<u32>,
    /// The frame shown while the mouse is over it.
    tooltip: Option<u32>,
    /// What of it's its children's too, or its alpha's and its colour's
    /// both, so put again in the order it was set, every frame's: which
    /// ([`ALPHA`] ...), when, what.
    looks: std::collections::BTreeMap<u32, (u32, u32)>,
    /// A text area's lines added to its text (the last it can show).
    added: Vec<String>,
    /// Its model's animations since the one that took the others' place
    /// (a word's number, flags: `frame_looks::animate`), the last few.
    animations: Vec<(u32, u32)>,
    /// What of it's held against the game's changes (`FrameHold`,
    /// `holds`).
    hold: u32,
    /// The light on the models in it (`FrameSetLight`, `frame_light`).
    light: Option<crate::game::frame_light::Light>,
    /// The rest (`frame_more`), in the order it was set.
    more: Vec<crate::game::frame_more::Set>,
}

impl State {
    /// Whether its points or size are the script's.
    fn placed(&self) -> bool {
        self.cleared || self.all.is_some() || self.size.is_some() || !self.points.is_empty()
    }
}

pub(super) const ALPHA: u32 = 0;
const SCALE: u32 = 1;
pub(super) const TEXT_COLOR: u32 = 2;
pub(super) const COLOR: u32 = 3;
/// When a look was last set (a count).
static LOOKED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

static STATES: std::sync::Mutex<std::collections::BTreeMap<u32, State>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
/// The GameUI the states were last put on: another (the UI made again)
/// gets them all again.
static PUT_ON: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// What the script made of the UI, in order: TOCs loaded, frames made
/// and destroyed. Made again on the UI made again (a load), saved.
#[derive(Clone)]
enum Made {
    Toc(String),
    /// A frame by its definition's name: its owner (a framehandle), its
    /// priority, its context, whether a simple frame; or by a type, its
    /// name given, inheriting a definition ("" none):
    /// `BlzCreateFrameByType`'s; its number.
    Frame { number: u32, name: String, owner: u32, priority: u32, ctx: u32, simple: bool, by_type: Option<(String, String)> },
    Destroyed(u32),
    /// A frame put under another (`BlzFrameSetParent`): among the others
    /// in their order (a child taken out of a frame destroyed after).
    Parent(u32, u32),
    /// A frame's name and context set.
    Named(u32, String, u32),
    /// An item added to a list: its number (0: the frame given it is its
    /// item), the list, its text, the frame in it (0 none); taken out.
    Item { number: u32, list: u32, text: String, inside: u32 },
    ItemGone(u32, u32),
}

static MADE: std::sync::Mutex<Vec<Made>> = std::sync::Mutex::new(Vec::new());
/// The GameUI they were last made on.
static MADE_ON: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// TOCs read in this game's run (the tables of definitions are the
/// process's: read once, at the engine's start, for the game's own).
static TOCS: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

/// One thing made: whether it was.
fn make(cpu: &mut dyn Cpu, m: &Made) -> bool {
    match m {
        Made::Toc(file) => {
            if TOCS.lock().unwrap().contains(file) {
                return true;
            }
            let r = crate::game::fdf::read_toc(cpu, file);
            if r {
                TOCS.lock().unwrap().insert(file.clone());
            } else {
                log::warn!("frames: {file}: not read");
            }
            r
        }
        Made::Frame { number, name, owner, priority, ctx, simple, by_type } => {
            // By a type: its definition ours (the game's FDF reader's),
            // the frame renamed after.
            let (def, simple) = match by_type {
                None => (name.clone(), *simple),
                Some((kind, inherits)) => {
                    // What others are made of, its table's functions none:
                    // the game falls making one.
                    if kind.eq_ignore_ascii_case("CONTROL") {
                        log::warn!("frames: {name}: CONTROL is no frame itself");
                        return false;
                    }
                    let Some(def) = crate::game::fdf::by_type(cpu, kind, inherits) else {
                        log::warn!("frames: {name}: no frame of type {kind:?}{}", if inherits.is_empty() { String::new() } else { format!(" inheriting {inherits:?}") });
                        return false;
                    };
                    let flags = crate::game::fdf::definition(cpu, &def).unwrap_or(0);
                    (def, flags & 0x800_0000 != 0)
                }
            };
            let Some((p, complex)) = frame(cpu, *owner) else {
                log::warn!("frames: {name}: no owner");
                return false;
            };
            let parent = match (simple, complex) {
                (false, true) => p,
                (false, false) => {
                    log::warn!("frames: {name}: a frame's owner is a frame, not a simple frame");
                    return false;
                }
                (true, false) if !region(p) => p,
                // The GameUI: its simple frames' root.
                (true, true) if p == rd(GAME_UI) => rd(p + SIMPLE_ROOT),
                _ => {
                    log::warn!("frames: {name}: a simple frame's owner is a simple frame or the GameUI");
                    return false;
                }
            };
            places(parent, !simple);
            // (The game's own of that name: its number finds it still.)
            let own = by_name(cpu, name, *ctx).filter(|f| !region(f.0));
            let s = guest_cstr(&def);
            let f = if simple { hook::call_fast(cpu, CREATE_SIMPLE_FRAME, s, parent, &[*ctx]) } else { hook::call_fast(cpu, CREATE_FRAME, s, parent, &[0, *priority, *ctx]) };
            crate::win::heap::free(s);
            if f == 0 {
                log::warn!("frames: {name}: no {} of that name (a TOC's FDF not loaded?)", if simple { "simple frame" } else { "frame" });
                return false;
            }
            if by_type.is_some() {
                let n = guest_cstr(name);
                hook::call_fast(cpu, if simple { SIMPLE_RENAME } else { RENAME }, f, 0, &[n, *ctx]);
                crate::win::heap::free(n);
            }
            {
                let mut born = BORN.lock().unwrap();
                if let Some(f) = own {
                    born.shadowed.insert((name.clone(), *ctx), f);
                }
                born.add(*number, f, !simple);
            }
            // Its definition's models, its children's.
            let mut all = if simple { Vec::new() } else { vec![f] };
            while let Some(f) = all.pop() {
                crate::game::inspector::no_team_glow(cpu, f);
                all.extend(children_of(f, true));
            }
            true
        }
        Made::Destroyed(h) => {
            let Some((p, complex)) = frame(cpu, *h) else { return false };
            if region(p) {
                log::warn!("frames: a {} isn't destroyed itself (its frame is)", crate::game::inspector::class(p));
                return false;
            }
            let parent = parent_of(p, complex);
            if parent != 0 {
                places(parent, complex);
            }
            // Its deleting destructor (as a frame failed is deleted).
            let d = rd(rd(p) + if complex { 0xD8 } else { 0x08 });
            if d != 0 {
                let all = with_children(p, complex);
                crate::game::frame_more::leaving(cpu, &all);
                unname(cpu, &all);
                BORN.lock().unwrap().gone(p, complex);
                hook::call_fast(cpu, d, p, 0, &[1]);
            }
            d != 0
        }
        Made::Parent(h, parent) => set_parent_of(cpu, *h, *parent),
        Made::Named(h, name, ctx) => {
            let Some((p, complex)) = frame(cpu, *h) else { return false };
            if region(p) {
                log::warn!("frames: a {} isn't renamed", crate::game::inspector::class(p));
                return false;
            }
            unname(cpu, &[(p, complex)]);
            let s = guest_cstr(name);
            hook::call_fast(cpu, if complex { RENAME } else { SIMPLE_RENAME }, p, 0, &[s, *ctx]);
            crate::win::heap::free(s);
            BORN.lock().unwrap().renamed.insert(*h, (p, complex));
            true
        }
        Made::Item { number, list, text, inside } => {
            let Some((l, true)) = frame(cpu, *list) else { return false };
            let inside = frame(cpu, *inside).filter(|f| f.1).map_or(0, |f| f.0);
            let item = crate::game::frame_more::add_item(cpu, l, text, inside);
            if item == 0 {
                log::warn!("frames: a {} takes no items", crate::game::inspector::class(l));
            } else if *number != 0 {
                BORN.lock().unwrap().add(*number, item, true);
            }
            item != 0
        }
        Made::ItemGone(list, item) => {
            let (Some((l, true)), Some((i, true))) = (frame(cpu, *list), frame(cpu, *item)) else { return false };
            let all = with_children(i, true);
            crate::game::frame_more::leaving(cpu, &all);
            unname(cpu, &all);
            BORN.lock().unwrap().gone(i, true);
            crate::game::frame_more::remove_item(cpu, l, i)
        }
    }
}

/// A frame's state put on the game's frame (what's there of it).
fn put(cpu: &mut dyn Cpu, h: u32, s: &State) {
    crate::game::holds::ours(|| put_ours(cpu, h, s));
}

fn put_ours(cpu: &mut dyn Cpu, h: u32, s: &State) {
    let Some(f) = layout(cpu, h) else { return };
    if s.cleared {
        hook::call_fast(cpu, CLEAR_ALL_POINTS, f, 0, &[1]);
    }
    if let Some(rel) = s.all.and_then(|r| layout(cpu, r)) {
        hook::call_fast(cpu, SET_ALL_POINTS, f, 0, &[rel, 1]);
    }
    for (&point, &(rel, rel_point, x, y)) in &s.points {
        if rel == 0 {
            hook::call_fast(cpu, SET_ABS_POINT, f, 0, &[point, x, y, 1]);
        } else if let Some(rel) = layout(cpu, rel) {
            hook::call_fast(cpu, SET_POINT, f, 0, &[point, rel, rel_point, x, y, 1]);
        }
    }
    if let Some((w, h)) = s.size {
        hook::call_fast(cpu, SET_WIDTH, f, 0, &[w]);
        hook::call_fast(cpu, SET_HEIGHT, f, 0, &[h]);
    }
    // Text, texture, model: by the frame's class (inspector's, as Edit
    // UI sets them); one it hasn't said in the log, nothing done.
    if let Some((p, complex)) = frame(cpu, h) {
        let said = |r: Result<(), String>, what: &str| {
            if let Err(e) = r {
                log::warn!("frames: {what}: {e}");
            }
        };
        use crate::game::frame_values as values;
        // (The text in its limit, the value in its range.)
        if let Some(n) = s.limit {
            said(values::set_limit(cpu, p, n), "BlzFrameSetTextSizeLimit");
        }
        if let Some(t) = &s.text {
            said(crate::game::inspector::set_text(cpu, p, t), "BlzFrameSetText");
        }
        for t in &s.added {
            said(crate::game::frame_looks::add_text(cpu, p, t), "BlzFrameAddText");
        }
        if let Some((file, blend)) = &s.texture {
            let field = match crate::game::inspector::class(p).as_str() {
                "CBackdropFrame" => "BackdropBackground",
                "CSimpleStatusBar" => "BarTexture",
                c if crate::game::inspector::button(c) => "NormalTexture",
                _ => "File",
            };
            said(crate::game::inspector::set_textures(cpu, p, &[(field, file)], Some(*blend)), "BlzFrameSetTexture");
        }
        if let Some((file, camera)) = &s.model {
            said(crate::game::inspector::set_model(cpu, p, file, *camera), "BlzFrameSetModel");
        }
        for &(word, flags) in &s.animations {
            said(crate::game::frame_looks::animate(cpu, p, word, flags), "BlzFrameSetSpriteAnimate");
        }
        if let Some((least, most)) = s.range {
            said(values::set_range(cpu, p, f32::from_bits(least), f32::from_bits(most)), "BlzFrameSetMinMaxValue");
        }
        if let Some(v) = s.step {
            said(values::set_step(cpu, p, f32::from_bits(v)), "BlzFrameSetStepSize");
        }
        if let Some(v) = s.value {
            let v = f32::from_bits(v);
            let scrolled = crate::game::frame_scroll::area(p).is_some();
            said(if scrolled { crate::game::frame_scroll::want(h, v) } else { values::set_value(cpu, p, v) }, "BlzFrameSetValue");
        }
        if let Some(on) = s.enabled {
            said(values::set_enabled(cpu, p, on), "BlzFrameSetEnable");
        }
        use crate::game::frame_looks as looks;
        if let Some((file, height, flags)) = &s.font {
            said(looks::set_font(cpu, p, file, f32::from_bits(*height), *flags), "BlzFrameSetFont");
        }
        if let Some((down, across)) = s.align {
            said(looks::set_align(cpu, p, down, across), "BlzFrameSetTextAlignment");
        }
        if let Some(n) = s.level {
            said(looks::set_level(cpu, p, complex, n as i32), "BlzFrameSetLevel");
        }
        for one in &s.more {
            crate::game::frame_more::put(cpu, h, one);
        }
    }
    if let (Some(l), Some((p, true))) = (&s.light, frame(cpu, h)) {
        crate::game::frame_light::set(cpu, p, l);
    }
    let mut looks: Vec<_> = s.looks.iter().map(|(&what, &(when, v))| (when, what, v)).collect();
    looks.sort();
    for (_, what, v) in looks {
        put_look(cpu, h, what, v);
    }
    if let (Some(show), Some((p, complex))) = (s.visible, frame(cpu, h)) {
        show_or_hide(cpu, p, complex, show);
    }
}

/// One of a frame's [`State::looks`] put on it.
fn put_look(cpu: &mut dyn Cpu, h: u32, what: u32, v: u32) -> bool {
    use crate::game::frame_looks as looks;
    let Some((p, complex)) = frame(cpu, h) else { return true };
    // (One picture's of it: its number after.)
    if what > 0xFF {
        return crate::game::frame_more::put_look(cpu, h, what & 0xFF == ALPHA, (what >> 8) - 1, v);
    }
    let (r, native) = match what {
        // (A simple button of no picture has nothing to be seen through.)
        ALPHA if !complex && !crate::game::frame_values::has_alpha(p) => return false,
        ALPHA => (Ok(crate::game::frame_values::set_alpha(cpu, p, complex, v)), "BlzFrameSetAlpha"),
        SCALE => (looks::set_scale(cpu, p, complex, f32::from_bits(v)), "BlzFrameSetScale"),
        TEXT_COLOR => (looks::set_text_color(cpu, p, v), "BlzFrameSetTextColor"),
        _ => (looks::set_color(cpu, p, complex, v), "BlzFrameSetVertexColor"),
    };
    r.inspect_err(|e| log::warn!("frames: {native}: {e}")).is_ok()
}

/// A frame's tooltip put on it.
fn put_tooltip(cpu: &mut dyn Cpu, h: u32, tip: u32) {
    let (Some(f), Some(t)) = (frame(cpu, h), frame(cpu, tip)) else { return };
    if let Err(e) = crate::game::frame_looks::set_tooltip(cpu, f, t) {
        log::warn!("frames: BlzFrameSetTooltip: {e}");
    }
}

/// The tooltips of a frame of the game's.
pub(super) fn tooltips_of(cpu: &mut dyn Cpu, f: u32) -> Vec<(u32, bool)> {
    let all: Vec<(u32, u32)> = STATES.lock().unwrap().iter().filter_map(|(&h, s)| Some((h, s.tooltip?))).collect();
    let mut out = Vec::new();
    for (h, tip) in all {
        if frame(cpu, h).is_some_and(|x| x.0 == f) {
            out.extend(frame(cpu, tip));
        }
    }
    out
}

/// A frame shown or hidden (not a String's or Texture's: they have none
/// of their own).
pub(super) fn show_or_hide(cpu: &mut dyn Cpu, p: u32, complex: bool, show: bool) {
    if region(p) {
        log::warn!("frames: a {} isn't shown or hidden itself (its frame is)", crate::game::inspector::class(p));
        return;
    }
    {
        let f = match (complex, show) {
            (true, true) => LAYER_SHOW,
            (true, false) => LAYER_HIDE,
            (false, true) => SIMPLE_SHOW,
            (false, false) => SIMPLE_HIDE,
        };
        hook::call_fast(cpu, f, p, 0, &[]);
        crate::game::holds::shown(p, show);
    }
    if !show {
        crate::game::frame_looks::hide_orphans(cpu);
    }
}

/// A frame's hold on the UI's frame (one more: what's held stays).
fn hold_again(cpu: &mut dyn Cpu, h: u32, what: u32) {
    if what != 0
        && let Some((p, complex)) = frame(cpu, h)
    {
        crate::game::holds::hold(cpu, p, complex, what);
    }
}

/// What the script asked of a frame of the game's: shown or hidden, whether
/// that's held (`FrameHold`).
pub(super) fn visible_asked(cpu: &mut dyn Cpu, p: u32, complex: bool) -> (Option<bool>, bool) {
    let all: Vec<(u32, Option<bool>, u32)> = STATES.lock().unwrap().iter().filter(|(_, s)| s.visible.is_some() || s.hold != 0).map(|(&h, s)| (h, s.visible, s.hold)).collect();
    let (_, visible, hold) = all.into_iter().find(|&(h, ..)| frame(cpu, h) == Some((p, complex))).unwrap_or_default();
    (visible, hold & crate::game::holds::VISIBLE != 0)
}

/// Whether the script has placed a frame of the game's.
pub(super) fn placed_by_script(cpu: &mut dyn Cpu, p: u32, complex: bool) -> bool {
    let all: Vec<u32> = STATES.lock().unwrap().iter().filter(|(_, s)| s.placed()).map(|(&h, _)| h).collect();
    all.into_iter().any(|h| frame(cpu, h) == Some((p, complex)))
}

/// Every frame the script has placed held there, or no more (not one it
/// holds itself): the game's own placing meanwhile isn't made up for.
pub(super) fn hold_places(cpu: &mut dyn Cpu, on: bool) {
    use crate::game::holds::{self, PLACE, POINTS};
    let all: Vec<u32> = STATES.lock().unwrap().iter().filter(|(_, s)| s.placed() && s.hold & POINTS == 0).map(|(&h, _)| h).collect();
    for h in all {
        let Some((p, complex)) = frame(cpu, h) else { continue };
        if on {
            holds::hold(cpu, p, complex, PLACE);
        } else {
            holds::release(p, complex, PLACE);
        }
    }
}

/// A simple frame's String or Texture.
fn region(p: u32) -> bool {
    matches!(crate::game::inspector::class(p).as_str(), "CSimpleFontString" | "CSimpleTexture")
}

/// Every state put on the UI if it's another than they were put on (made
/// again: a load); called as the UI is made (`install`) and as the
/// script runs.
pub fn settle(cpu: &mut dyn Cpu) {
    let ui = rd(GAME_UI);
    if ui == 0 || PUT_ON.swap(ui, std::sync::atomic::Ordering::Relaxed) == ui {
        return;
    }
    let all: Vec<(u32, State)> = STATES.lock().unwrap().iter().map(|(h, s)| (*h, s.clone())).collect();
    if !all.is_empty() {
        log::info!("frames: {} put on the game's UI again", all.len());
    }
    // The held: the new UI's frames (what the game wanted of the last's
    // forgotten; on the same UI, put again, kept).
    static HELD_ON: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if HELD_ON.swap(ui, std::sync::atomic::Ordering::Relaxed) != ui {
        crate::game::holds::clear();
    }
    // What the script made, made again on another UI first.
    if MADE_ON.swap(ui, std::sync::atomic::Ordering::Relaxed) != ui {
        *BORN.lock().unwrap() = Born::default();
        crate::game::frame_more::forget();
        let made = MADE.lock().unwrap().clone();
        for m in &made {
            make(cpu, m);
        }
    }
    // (Put again: not the player's, told of to no one.)
    crate::game::frame_events::quietly(|| {
        let mut looks = Vec::new();
        for (h, s) in &all {
            looks.extend(s.looks.iter().map(|(&what, &(when, v))| (when, *h, what, v)));
            let mut one = State { looks: Default::default(), ..s.clone() };
            // Put twice (the UI's dialogs made after): from none each time.
            if !one.added.is_empty() {
                one.text.get_or_insert_default();
            }
            if let Some(a) = one.animations.first_mut() {
                a.1 &= !3;
            }
            put(cpu, *h, &one);
        }
        looks.sort();
        for (_, h, what, v) in looks {
            put_look(cpu, h, what, v);
        }
        // After what's shown: they're not.
        for (h, s) in &all {
            if let Some(tip) = s.tooltip {
                put_tooltip(cpu, *h, tip);
            }
        }
    });
    for (h, s) in &all {
        hold_again(cpu, *h, s.hold);
    }
    crate::game::frame_events::listen_all(cpu);
    crate::game::frame_hud::settle(cpu);
    crate::game::reforged_interface::settle(cpu);
    crate::game::sprites::frames_made(cpu);
    match CURSOR.load(std::sync::atomic::Ordering::Relaxed) {
        0 => {}
        c => put_cursor(cpu, c == 2),
    }
}

/// CGameUI's constructor (thiscall): its frames made; then its vtable's
/// +0x70 (thiscall), as it's first shown: its dialogs made (Alliances
/// ...: their texts by their FDF), so the UI whole when it returns.
const GAME_UI_NEW: u32 = 0x6F2F_E9F0;
const GAME_UI_DIALOGS: u32 = 0x6F2F_6530;

/// The table has one frame of a name, the last made, and forgets the name with
/// any of them: the game fell as the next one went, so as the UI did, at the
/// game's end, with two frames of a script's called the same. A name it hasn't
/// isn't taken out.
fn install_names(cpu: &mut dyn Cpu) {
    use std::sync::atomic::{AtomicU32, Ordering};
    for (at, find) in [(FORGET_NAME, FRAME_BY_NAME), (SIMPLE_FORGET_NAME, SIMPLE_FRAME_BY_NAME)] {
        let original = std::sync::Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| {
            let (name, ctx) = (c.ecx, c.edx);
            if name == 0 || hook::call_fast(c.cpu, find, name, ctx, &[]) == 0 {
                return 0;
            }
            hook::call_fast(c.cpu, o.load(Ordering::Relaxed), name, ctx, &[]) as u64
        });
        match hook::switchable(cpu, at, 0, handler, true) {
            Ok(sw) => original.store(sw.original, Ordering::Relaxed),
            Err(e) => log::error!("frames: the names at {at:#x}: {e}"),
        }
    }
}

/// Hooks the UI's making (once Game.dll is loaded): the script's frames
/// put on it as it's made (after its constructor; again, all of them,
/// after its dialogs are), before the game draws or changes it.
pub fn install(cpu: &mut dyn Cpu) {
    install_names(cpu);
    crate::game::frame_more::install(cpu);
    crate::game::holds::install_traced(cpu);
    crate::game::frame_events::install(cpu);
    crate::game::reforged_orders::install(cpu);
    crate::game::frame_looks::install(cpu);
    for (at, again) in [(GAME_UI_NEW, false), (GAME_UI_DIALOGS, true)] {
        let original = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let o = original.clone();
        let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| {
            let r = hook::call_regs(c.cpu, o.load(std::sync::atomic::Ordering::Relaxed), hook::Regs32 { ecx: c.ecx, edx: c.edx, ebx: c.ebx, esi: c.esi, edi: c.edi }, &[]);
            if again {
                PUT_ON.store(0, std::sync::atomic::Ordering::Relaxed);
            }
            settle(c.cpu);
            r as u64
        });
        match hook::switchable(cpu, at, 0, handler, true) {
            Ok(sw) => original.store(sw.original, std::sync::atomic::Ordering::Relaxed),
            Err(e) => log::error!("frames: the UI's making at {at:#x}: {e}"),
        }
    }
}

/// The cursor as `BlzEnableCursor` last left it: 0 never asked, 1 hidden,
/// 2 shown. Put again on the UI made again (a load); the game itself may
/// hide or show it after (`EnableUserControl`), as it does in Reforged.
static CURSOR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn put_cursor(cpu: &mut dyn Cpu, show: bool) {
    let ui = rd(GAME_UI);
    if ui == 0 {
        return;
    }
    let c = hook::call_fast(cpu, CURSOR_OF, ui, 0, &[1]);
    let f = rd(rd(c) + if show { 0xD4 } else { 0xD0 });
    if c != 0 && f != 0 {
        hook::call_fast(cpu, f, c, 0, &[]);
    }
}

/// A frame's state changed, then put on its frame.
fn change(cpu: &mut dyn Cpu, h: u32, f: impl FnOnce(&mut State)) {
    if h == 0 {
        return;
    }
    settle(cpu);
    let mut one = State::default();
    {
        let mut states = STATES.lock().unwrap();
        let s = states.entry(h).or_default();
        // What changes alone is put (a point set leaves the others).
        let before = s.clone();
        f(s);
        one.cleared = s.cleared && !before.cleared;
        one.all = s.all.filter(|_| s.all != before.all);
        one.points = s.points.iter().filter(|(k, v)| before.points.get(k) != Some(v)).map(|(k, v)| (*k, *v)).collect();
        one.size = s.size.filter(|_| s.size != before.size);
        one.visible = s.visible.filter(|_| s.visible != before.visible);
        one.text = s.text.clone().filter(|_| s.text != before.text);
        one.texture = s.texture.clone().filter(|_| s.texture != before.texture);
        one.model = s.model.clone().filter(|_| s.model != before.model);
        one.value = s.value.filter(|_| s.value != before.value);
        one.range = s.range.filter(|_| s.range != before.range);
        one.step = s.step.filter(|_| s.step != before.step);
        one.limit = s.limit.filter(|_| s.limit != before.limit);
        one.enabled = s.enabled.filter(|_| s.enabled != before.enabled);
        one.font = s.font.clone().filter(|_| s.font != before.font);
        one.align = s.align.filter(|_| s.align != before.align);
        one.level = s.level.filter(|_| s.level != before.level);
        one.light = s.light.filter(|_| s.light != before.light);
        one.added = s.added.iter().skip(before.added.len()).cloned().collect();
        one.animations = s.animations.iter().skip(before.animations.len()).copied().collect();
        one.looks = s.looks.iter().filter(|(k, v)| before.looks.get(k) != Some(v)).map(|(k, v)| (*k, *v)).collect();
    }
    put(cpu, h, &one);
    if one.placed() {
        if let Some((p, _)) = frame(cpu, h) {
            crate::game::frame_hud::placed(p);
        }
        if crate::game::frame_hud::keeps_places() {
            hold_again(cpu, h, crate::game::holds::PLACE);
        }
    }
}

/// The frames' numbers and states, for a save.
pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    let names: Vec<(u32, Ref)> = FRAMES.lock().unwrap().iter().map(|(n, r)| (*n, r.clone())).collect();
    saved::u32(w, names.len() as u32);
    for (n, r) in names {
        saved::u32(w, n);
        match r {
            Ref::Name(name, ctx) => {
                saved::u32(w, 0);
                saved::bytes(w, name.as_bytes());
                saved::u32(w, ctx);
            }
            Ref::Child(parent, i) => {
                saved::u32(w, 1);
                saved::u32(w, parent);
                saved::u32(w, i);
            }
            Ref::Made(name, ctx, place, k) => {
                saved::u32(w, 2);
                saved::bytes(w, name.as_bytes());
                saved::u32(w, ctx);
                saved::u32(w, place);
                saved::u32(w, k);
            }
            Ref::Local(n) => {
                saved::u32(w, 5);
                saved::u32(w, n);
            }
            Ref::In(made, name) => {
                saved::u32(w, 3);
                saved::u32(w, made);
                saved::bytes(w, name.as_bytes());
            }
            Ref::Region(parent, i) => {
                saved::u32(w, 4);
                saved::u32(w, parent);
                saved::u32(w, i);
            }
            Ref::Origin(..) => unreachable!("origin frames aren't in the table"),
        }
    }
    let states = STATES.lock().unwrap();
    saved::u32(w, states.len() as u32);
    for (h, s) in states.iter() {
        saved::u32(w, *h);
        saved::u32(w, (s.cleared as u32) | (s.visible.is_some() as u32) << 1 | ((s.visible == Some(true)) as u32) << 2);
        saved::u32(w, s.all.unwrap_or(0));
        let (sw, sh) = s.size.unwrap_or((u32::MAX, u32::MAX));
        saved::u32(w, sw);
        saved::u32(w, sh);
        saved::u32(w, s.points.len() as u32);
        for (p, (rel, rp, x, y)) in &s.points {
            for v in [*p, *rel, *rp, *x, *y] {
                saved::u32(w, v);
            }
        }
        // Text, texture, model: each there or not, then its own.
        saved::u32(w, s.text.is_some() as u32 | (s.texture.is_some() as u32) << 1 | (s.model.is_some() as u32) << 2
            | (s.value.is_some() as u32) << 3 | (s.range.is_some() as u32) << 4 | (s.step.is_some() as u32) << 5
            | (s.limit.is_some() as u32) << 6 | (s.enabled.is_some() as u32) << 7
            | (s.font.is_some() as u32) << 8 | (s.align.is_some() as u32) << 9 | (s.level.is_some() as u32) << 10
            | (s.tooltip.is_some() as u32) << 11 | (!s.added.is_empty() as u32) << 12 | (!s.animations.is_empty() as u32) << 13
            | (s.light.is_some() as u32) << 14);
        if let Some(t) = &s.text {
            saved::bytes(w, t.as_bytes());
        }
        if let Some((file, blend)) = &s.texture {
            saved::bytes(w, file.as_bytes());
            saved::u32(w, *blend as u32);
        }
        if let Some((file, camera)) = &s.model {
            saved::bytes(w, file.as_bytes());
            saved::u32(w, *camera);
        }
        for v in [s.value, s.range.map(|r| r.0), s.range.map(|r| r.1), s.step, s.limit, s.enabled.map(|on| on as u32)].into_iter().flatten() {
            saved::u32(w, v);
        }
        if let Some((file, height, flags)) = &s.font {
            saved::bytes(w, file.as_bytes());
            saved::u32(w, *height);
            saved::u32(w, *flags);
        }
        for v in [s.align.map(|a| a.0), s.align.map(|a| a.1), s.level, s.tooltip].into_iter().flatten() {
            saved::u32(w, v);
        }
        if !s.added.is_empty() {
            saved::u32(w, s.added.len() as u32);
            for t in &s.added {
                saved::bytes(w, t.as_bytes());
            }
        }
        if !s.animations.is_empty() {
            saved::u32(w, s.animations.len() as u32);
            for (word, flags) in &s.animations {
                saved::u32(w, *word);
                saved::u32(w, *flags);
            }
        }
        saved::u32(w, s.looks.len() as u32);
        for (what, (when, v)) in &s.looks {
            for v in [*what, *when, *v] {
                saved::u32(w, v);
            }
        }
        saved::u32(w, s.hold);
        if let Some(l) = &s.light {
            for v in [l.along[0], l.along[1], l.along[2], l.color, l.ambient] {
                saved::u32(w, v);
            }
        }
        crate::game::frame_more::save(w, &s.more);
    }
    saved::u32(w, CURSOR.load(std::sync::atomic::Ordering::Relaxed));
    saved::u32(w, crate::game::frame_cage::CAGE.load(std::sync::atomic::Ordering::Relaxed));
    // What it made: each its kind, then its own.
    let made = MADE.lock().unwrap();
    saved::u32(w, made.len() as u32);
    for m in made.iter() {
        match m {
            Made::Toc(file) => {
                saved::u32(w, 0);
                saved::bytes(w, file.as_bytes());
            }
            Made::Frame { number, name, owner, priority, ctx, simple, by_type } => {
                saved::u32(w, 1 + *simple as u32);
                saved::u32(w, *number);
                saved::bytes(w, name.as_bytes());
                for v in [*owner, *priority, *ctx] {
                    saved::u32(w, v);
                }
                saved::u32(w, by_type.is_some() as u32);
                if let Some((kind, inherits)) = by_type {
                    saved::bytes(w, kind.as_bytes());
                    saved::bytes(w, inherits.as_bytes());
                }
            }
            Made::Destroyed(h) => {
                saved::u32(w, 3);
                saved::u32(w, *h);
            }
            Made::Parent(h, parent) => {
                saved::u32(w, 4);
                saved::u32(w, *h);
                saved::u32(w, *parent);
            }
            Made::Named(h, name, ctx) => {
                saved::u32(w, 5);
                saved::u32(w, *h);
                saved::bytes(w, name.as_bytes());
                saved::u32(w, *ctx);
            }
            Made::Item { number, list, text, inside } => {
                saved::u32(w, 6);
                saved::u32(w, *number);
                saved::u32(w, *list);
                saved::bytes(w, text.as_bytes());
                saved::u32(w, *inside);
            }
            Made::ItemGone(list, item) => {
                saved::u32(w, 7);
                saved::u32(w, *list);
                saved::u32(w, *item);
            }
        }
    }
    crate::game::frame_events::save(w);
}

/// The frames of a save: put on the game's UI as the script next runs.
/// (`more`: with what `frame_more` sets, from the save's version 15 on.)
pub fn load(r: &mut jass_vm::vm::saved::Reader, more: bool, whole_events: bool, places: bool) -> Result<(), String> {
    let mut names = std::collections::BTreeMap::new();
    for _ in 0..r.u32()? {
        let n = r.u32()?;
        let f = match r.u32()? {
            0 => {
                let name = String::from_utf8_lossy(r.bytes()?).into_owned();
                Ref::Name(name, r.u32()?)
            }
            1 => Ref::Child(r.u32()?, r.u32()?),
            2 => Ref::Made(String::from_utf8_lossy(r.bytes()?).into_owned(), r.u32()?, if places { r.u32()? } else { 0 }, r.u32()?),
            3 => Ref::In(r.u32()?, String::from_utf8_lossy(r.bytes()?).into_owned()),
            4 => Ref::Region(r.u32()?, r.u32()?),
            5 => Ref::Local(r.u32()?),
            k => return Err(format!("frames: a frame found by a way of number {k}")),
        };
        names.insert(n, f);
    }
    let mut states = std::collections::BTreeMap::new();
    for _ in 0..r.u32()? {
        let h = r.u32()?;
        let flags = r.u32()?;
        let all = r.u32()?;
        let (sw, sh) = (r.u32()?, r.u32()?);
        let mut s = State { cleared: flags & 1 != 0, all: (all != 0).then_some(all), size: (sw != u32::MAX).then_some((sw, sh)), visible: (flags & 2 != 0).then_some(flags & 4 != 0), ..State::default() };
        for _ in 0..r.u32()? {
            let p = r.u32()?;
            s.points.insert(p, (r.u32()?, r.u32()?, r.u32()?, r.u32()?));
        }
        let has = r.u32()?;
        let string = |r: &mut jass_vm::vm::saved::Reader| -> Result<String, String> { Ok(String::from_utf8_lossy(r.bytes()?).into_owned()) };
        if has & 1 != 0 {
            s.text = Some(string(r)?);
        }
        if has & 2 != 0 {
            s.texture = Some((string(r)?, r.u32()? != 0));
        }
        if has & 4 != 0 {
            s.model = Some((string(r)?, r.u32()?));
        }
        s.value = if has & 8 != 0 { Some(r.u32()?) } else { None };
        s.range = if has & 0x10 != 0 { Some((r.u32()?, r.u32()?)) } else { None };
        s.step = if has & 0x20 != 0 { Some(r.u32()?) } else { None };
        s.limit = if has & 0x40 != 0 { Some(r.u32()?) } else { None };
        s.enabled = if has & 0x80 != 0 { Some(r.u32()? != 0) } else { None };
        s.font = if has & 0x100 != 0 { Some((string(r)?, r.u32()?, r.u32()?)) } else { None };
        s.align = if has & 0x200 != 0 { Some((r.u32()?, r.u32()?)) } else { None };
        s.level = if has & 0x400 != 0 { Some(r.u32()?) } else { None };
        s.tooltip = if has & 0x800 != 0 { Some(r.u32()?) } else { None };
        if has & 0x1000 != 0 {
            for _ in 0..r.u32()? {
                s.added.push(string(r)?);
            }
        }
        if has & 0x2000 != 0 {
            for _ in 0..r.u32()? {
                s.animations.push((r.u32()?, r.u32()?));
            }
        }
        for _ in 0..r.u32()? {
            let what = r.u32()?;
            s.looks.insert(what, (r.u32()?, r.u32()?));
        }
        s.hold = r.u32()?;
        if has & 0x4000 != 0 {
            s.light = Some(crate::game::frame_light::Light { along: [r.u32()?, r.u32()?, r.u32()?], color: r.u32()?, ambient: r.u32()? });
        }
        if more {
            s.more = crate::game::frame_more::load(r)?;
        }
        states.insert(h, s);
    }
    let cursor = r.u32()?;
    let cage = r.u32()?;
    let mut made = Vec::new();
    for _ in 0..r.u32()? {
        made.push(match r.u32()? {
            0 => Made::Toc(String::from_utf8_lossy(r.bytes()?).into_owned()),
            k @ (1 | 2) => {
                let number = r.u32()?;
                let name = String::from_utf8_lossy(r.bytes()?).into_owned();
                let (owner, priority, ctx) = (r.u32()?, r.u32()?, r.u32()?);
                let by_type = match r.u32()? {
                    0 => None,
                    _ => Some((String::from_utf8_lossy(r.bytes()?).into_owned(), String::from_utf8_lossy(r.bytes()?).into_owned())),
                };
                Made::Frame { number, name, owner, priority, ctx, simple: k == 2, by_type }
            }
            3 => Made::Destroyed(r.u32()?),
            4 => Made::Parent(r.u32()?, r.u32()?),
            5 => Made::Named(r.u32()?, String::from_utf8_lossy(r.bytes()?).into_owned(), r.u32()?),
            6 => Made::Item { number: r.u32()?, list: r.u32()?, text: String::from_utf8_lossy(r.bytes()?).into_owned(), inside: r.u32()? },
            7 => Made::ItemGone(r.u32()?, r.u32()?),
            k => return Err(format!("frames: a thing made of kind {k}")),
        });
    }
    crate::game::frame_events::load(r, whole_events)?;
    *MADE.lock().unwrap() = made;
    MADE_ON.store(0, std::sync::atomic::Ordering::Relaxed);
    let mut times = std::collections::BTreeMap::new();
    for r in names.values() {
        if let Ref::Made(name, ctx, place, k) = r {
            let n = times.entry((name.clone(), *ctx, *place)).or_insert(0);
            *n = (k + 1).max(*n);
        }
    }
    *TIMES.lock().unwrap() = times;
    *FRAMES.lock().unwrap() = names;
    LOOKED.store(states.values().flat_map(|s| s.looks.values()).map(|l| l.0).max().unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
    *STATES.lock().unwrap() = states;
    crate::game::frame_looks::forget();
    CURSOR.store(cursor, std::sync::atomic::Ordering::Relaxed);
    crate::game::frame_cage::CAGE.store(cage, std::sync::atomic::Ordering::Relaxed);
    crate::game::frame_scroll::clear();
    PUT_ON.store(0, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

/// A new game: no frames of the last.
pub fn forget() {
    FRAMES.lock().unwrap().clear();
    STATES.lock().unwrap().clear();
    TIMES.lock().unwrap().clear();
    *BORN.lock().unwrap() = Born::default();
    MADE.lock().unwrap().clear();
    MADE_ON.store(0, std::sync::atomic::Ordering::Relaxed);
    crate::game::holds::clear();
    crate::game::frame_more::forget();
    crate::game::frame_events::forget();
    crate::game::reforged_orders::forget();
    crate::game::frame_looks::forget();
    CURSOR.store(0, std::sync::atomic::Ordering::Relaxed);
    crate::game::frame_cage::CAGE.store(0, std::sync::atomic::Ordering::Relaxed);
    crate::game::frame_scroll::clear();
    PUT_ON.store(0, std::sync::atomic::Ordering::Relaxed);
}

fn convert(c: &mut Call) -> u64 {
    c.arg(0) as u64
}

fn get_origin_frame(c: &mut Call) -> u64 {
    let (kind, i) = (c.arg(0), c.arg(1));
    made_by_now(c.cpu, kind);
    if origin(kind, i).is_none() && rd(GAME_UI) != 0 {
        return 0;
    }
    number(Ref::Origin(kind, i))
}

pub(super) fn get_frame_by_name(c: &mut Call) -> u64 {
    let (id, ctx) = (c.arg(0), c.arg(1));
    let name = text(c.cpu, id);
    settle(c.cpu);
    if let Some((p, complex)) = tabled(c.cpu, &name, ctx) {
        // Its one number: one's the script made, an origin frame's.
        return canon(c.cpu, p, complex).map_or(0, number);
    }
    // The script's last one there of the name: the game's table forgets it
    // as another of the name is destroyed.
    let last = {
        let born = BORN.lock().unwrap();
        let named = |f: &(u32, bool)| f.0 != 0 && name_of(f.0, f.1) == (name.clone(), ctx);
        born.made.values().filter_map(|(at, all)| Some((*at, *all.iter().rfind(|f| named(f))?))).max_by_key(|m| m.0)
    };
    if let Some((_, (p, complex))) = last.filter(|_| !name.is_empty()) {
        return canon(c.cpu, p, complex).map_or(0, number);
    }
    // A String or Texture: the last made's.
    let found = {
        let all = crate::game::inspector::regions_named(&name);
        let of = |n: &u32| matches!(FRAMES.lock().unwrap().get(n), Some(Ref::Made(_, at, ..)) if *at == ctx);
        let born = BORN.lock().unwrap();
        all.iter().filter_map(|(_, f, _)| born.whose.get(f)).filter(|n| of(n)).max_by_key(|n| born.made.get(n).map(|m| m.0)).copied()
    };
    match found {
        Some(made) => number(Ref::In(made, name)),
        None if by_name(c.cpu, &name, ctx).is_some() => number(Ref::Name(name, ctx)),
        None => 0,
    }
}

fn set_point(c: &mut Call) -> u64 {
    let [f, point, rel, rel_point, x, y, ..] = c.args();
    let (x, y) = (rd(x), rd(y));
    if rel != 0 {
        // Put each time (the game may have moved it).
        STATES.lock().unwrap().entry(f).or_default().points.remove(&point);
        change(c.cpu, f, |s| {
            s.points.insert(point, (rel, rel_point, x, y));
        });
    }
    0
}

fn set_abs_point(c: &mut Call) -> u64 {
    let [f, point, x, y, ..] = c.args();
    let (x, y) = (rd(x), rd(y));
    STATES.lock().unwrap().entry(f).or_default().points.remove(&point);
    change(c.cpu, f, |s| {
        s.points.insert(point, (0, 0, x, y));
    });
    0
}

fn clear_all_points(c: &mut Call) -> u64 {
    let f = c.arg(0);
    // Cleared again: put again (its points gone).
    STATES.lock().unwrap().entry(f).or_default().cleared = false;
    change(c.cpu, f, |s| {
        *s = State { cleared: true, points: Default::default(), all: None, ..s.clone() };
    });
    0
}

pub(super) fn set_all_points(c: &mut Call) -> u64 {
    let [f, rel, ..] = c.args();
    if rel != 0 {
        change(c.cpu, f, |s| {
            s.points.clear();
            s.all = Some(rel);
        });
    }
    0
}

fn set_size(c: &mut Call) -> u64 {
    let [f, w, h, ..] = c.args();
    let size = (rd(w), rd(h));
    set_size_of(c.cpu, f, size);
    0
}

pub(super) fn set_size_of(cpu: &mut dyn Cpu, f: u32, size: (u32, u32)) {
    STATES.lock().unwrap().entry(f).or_default().size = None;
    change(cpu, f, |s| s.size = Some(size));
}

/// Something of `frame_more`'s set: the last of its kind and number, put
/// each time (the game may have changed it).
pub(super) fn set_more(cpu: &mut dyn Cpu, h: u32, one: crate::game::frame_more::Set) {
    if h == 0 {
        return;
    }
    settle(cpu);
    // What the frame didn't take isn't kept.
    let mut took = true;
    crate::game::holds::ours(|| took = crate::game::frame_more::put(cpu, h, &one));
    if took {
        let mut states = STATES.lock().unwrap();
        let more = &mut states.entry(h).or_default().more;
        more.retain(|s| (s.what, s.which) != (one.what, one.which));
        more.push(one);
    }
}

/// The camera a frame's models are seen by (`frame_cameras`): (0, 0) none.
pub(super) fn set_camera(cpu: &mut dyn Cpu, h: u32, id: (u32, u32)) {
    use crate::game::frame_more as more;
    set_more(cpu, h, more::Set { what: more::CAMERA, numbers: vec![id.0, id.1], ..Default::default() });
}

/// A camera's about to go: off the frames it's the script's of.
pub(super) fn camera_gone(cpu: &mut dyn Cpu, id: (u32, u32)) {
    use crate::game::frame_more::CAMERA;
    let its: Vec<u32> = STATES.lock().unwrap().iter().filter(|(_, s)| s.more.iter().any(|m| m.what == CAMERA && m.numbers == [id.0, id.1])).map(|(h, _)| *h).collect();
    for h in its {
        set_camera(cpu, h, (0, 0));
        unset(h, |m| m.what == CAMERA);
    }
}

/// One of `frame_more`'s forgotten: another native set it after.
fn unset(h: u32, is: impl Fn(&crate::game::frame_more::Set) -> bool) {
    if let Some(s) = STATES.lock().unwrap().get_mut(&h) {
        s.more.retain(|s| !is(s));
    }
}

/// A frame's own number (0: none).
pub(super) fn handle_of(cpu: &mut dyn Cpu, p: u32, complex: bool) -> u64 {
    canon(cpu, p, complex).map_or(0, number)
}

/// What a frame is for the script: the frame it made that it's in, an origin
/// frame, or the nearest named one of the game's (its number).
pub(super) fn nearest(cpu: &mut dyn Cpu, mut p: u32, complex: bool) -> Option<u32> {
    for _ in 0..64 {
        if p == 0 {
            break;
        }
        let made = BORN.lock().unwrap().whose.get(&p).copied();
        if made.is_some() {
            return made;
        }
        if let Some(r @ (Ref::Origin(..) | Ref::Name(..))) = canon(cpu, p, complex) {
            return Some(number(r) as u32);
        }
        p = parent_of(p, complex);
    }
    None
}

/// The model the script gave a frame.
pub(super) fn model_of(h: u32) -> Option<String> {
    STATES.lock().unwrap().get(&h)?.model.as_ref().map(|m| m.0.clone())
}

/// A frame's name and context set: found by them, no more by the old.
pub(super) fn rename(cpu: &mut dyn Cpu, h: u32, name: String, ctx: u32) {
    if h != 0 {
        made(cpu, Made::Named(h, name, ctx));
    }
}

/// An item added to a list: its number.
pub(super) fn item_made(cpu: &mut dyn Cpu, list: u32, text: String, inside: u32) -> u64 {
    settle(cpu);
    let is = |f: Option<(u32, bool)>, class: &str| f.is_some_and(|f| crate::game::inspector::is_a(f.0, class));
    // A group's box is its item itself.
    if is(frame(cpu, inside), "CCheckBox") && is(frame(cpu, list), "CRadioGroup") {
        return if made(cpu, Made::Item { number: 0, list, text, inside }) { inside as u64 } else { 0 };
    }
    let name = format!("wc3run:item:{list}");
    let place = PLACE.swap(0, std::sync::atomic::Ordering::Relaxed);
    let number = next(&name, 0, place);
    if list == 0 || number == 0 || !made(cpu, Made::Item { number, list, text, inside }) {
        return 0;
    }
    *TIMES.lock().unwrap().entry((name, 0, place)).or_insert(0) += 1;
    number as u64
}

/// An item taken out of its list and gone, its state and events with it.
pub(super) fn item_gone(cpu: &mut dyn Cpu, list: u32, item: u32) {
    let there = crate::game::frame_events::there(cpu);
    if made(cpu, Made::ItemGone(list, item)) {
        STATES.lock().unwrap().remove(&item);
        crate::game::frame_events::prune(cpu, there);
    }
}

/// A frame of a definition's, nobody's yet, of no name.
pub(super) fn created(cpu: &mut dyn Cpu, def: &str, parent: u32) -> u32 {
    let s = guest_cstr(def);
    let f = hook::call_fast(cpu, CREATE_FRAME, s, parent, &[0, 0, 0]);
    crate::win::heap::free(s);
    f
}

fn get_width(c: &mut Call) -> u64 {
    let f = c.arg(0);
    layout(c.cpu, f).map_or(0, |f| real(f + 0x58).to_bits() as u64)
}

fn get_height(c: &mut Call) -> u64 {
    let f = c.arg(0);
    layout(c.cpu, f).map_or(0, |f| real(f + 0x5C).to_bits() as u64)
}

fn set_visible(c: &mut Call) -> u64 {
    let [f, show, ..] = c.args();
    // Put each time (the game may show or hide it itself).
    STATES.lock().unwrap().entry(f).or_default().visible = None;
    change(c.cpu, f, |s| s.visible = Some(show != 0));
    0
}

fn set_text(c: &mut Call) -> u64 {
    let [f, id, ..] = c.args();
    let t = text(c.cpu, id);
    set_text_of(c.cpu, f, t);
    0
}

pub(super) fn set_text_of(cpu: &mut dyn Cpu, f: u32, t: String) {
    // Put each time (the game may change it itself: a count, a name).
    {
        let mut states = STATES.lock().unwrap();
        let s = states.entry(f).or_default();
        s.text = None;
        s.added.clear();
    }
    change(cpu, f, |s| s.text = Some(t));
    // Cut by the limit an edit box has now, not the next.
    if let Some((p, _)) = frame(cpu, f)
        && crate::game::inspector::is_a(p, "CEditBox")
        && let Some(s) = STATES.lock().unwrap().get_mut(&f)
    {
        s.text = crate::game::inspector::text_of(p);
    }
}

/// `BlzFrameAddText`: a line more in a text area, as many kept as it
/// shows (its FDF's TextAreaMaxLines).
pub(super) fn add_text(c: &mut Call) -> u64 {
    let [f, id, ..] = c.args();
    let t = text(c.cpu, id);
    settle(c.cpu);
    let Some((p, _)) = frame(c.cpu, f) else { return 0 };
    if !crate::game::inspector::is_a(p, "CTextArea") {
        log::warn!("frames: BlzFrameAddText: a {} isn't a text area", crate::game::inspector::class(p));
        return 0;
    }
    change(c.cpu, f, |s| s.added.push(t));
    crate::game::frame_scroll::added(f);
    let most = match rd(p + 0x1F8) {
        0 => 1024,
        n => n.min(1024) as usize,
    };
    if let Some(s) = STATES.lock().unwrap().get_mut(&f)
        && s.added.len() > most
    {
        // (Its first text's lines are gone by then too.)
        s.text = s.text.take().map(|_| String::new());
        s.added.remove(0);
    }
    0
}

fn get_text(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    let t = match frame(c.cpu, f) {
        // Its own are lines broken to its width: what was set.
        Some((p, _)) if crate::game::inspector::is_a(p, "CTextArea") => STATES.lock().unwrap().get(&f).map(|s| s.text.iter().filter(|t| !t.is_empty()).chain(&s.added).cloned().collect::<Vec<_>>().join("\n")),
        Some((p, _)) => crate::game::inspector::text_of(p),
        None => None,
    }
    .unwrap_or_default();
    let s = guest_cstr(&t);
    let id = hook::call_fast(c.cpu, STRING_OF, s, 0, &[]);
    crate::win::heap::free(s);
    id as u64
}

fn set_texture(c: &mut Call) -> u64 {
    // (Its flag, Reforged's tiling, not had here.)
    let [f, id, _flag, blend, ..] = c.args();
    let file = text(c.cpu, id);
    if frame(c.cpu, f).is_some_and(|x| !crate::game::inspector::is_a(x.0, "CControl")) {
        unset(f, |s| s.what == crate::game::frame_more::BACKDROP && s.which <= 1);
    }
    STATES.lock().unwrap().entry(f).or_default().texture = None;
    change(c.cpu, f, |s| s.texture = Some((file, blend != 0)));
    0
}

fn set_model(c: &mut Call) -> u64 {
    let [f, id, camera, ..] = c.args();
    let file = text(c.cpu, id);
    {
        let mut states = STATES.lock().unwrap();
        let s = states.entry(f).or_default();
        s.model = None;
        s.animations.clear();
    }
    change(c.cpu, f, |s| s.model = Some((file, camera)));
    // (Its model's camera in the place of the script's.)
    if let Some((p, true)) = frame(c.cpu, f)
        && crate::game::frame_cameras::of(p).is_none()
    {
        unset(f, |m| m.what == crate::game::frame_more::CAMERA);
    }
    0
}

/// `BlzFrameSetSpriteAnimate`: the model's animation, or one more after
/// those it has to play (flags 1, 2; 0x1000 in the place of the first).
fn animate(c: &mut Call) -> u64 {
    let [f, word, flags, ..] = c.args();
    if flags & 0x1003 == 0
        && let Some(s) = STATES.lock().unwrap().get_mut(&f)
    {
        s.animations.clear();
    }
    change(c.cpu, f, |s| s.animations.push((word, flags)));
    // (A queue kept filled for a whole game: the last of it.)
    if let Some(s) = STATES.lock().unwrap().get_mut(&f)
        && s.animations.len() > 64
    {
        s.animations.remove(0);
    }
    0
}

/// `BlzFrameCageMouse`.
fn cage_mouse(c: &mut Call) -> u64 {
    let [f, on, ..] = c.args();
    if f != 0 {
        crate::game::frame_cage::set(f, on != 0);
    }
    0
}

/// Whether the game has its UI made; its window's size in pixels.
pub(super) fn has_ui() -> bool {
    rd(GAME_UI) != 0
}

pub(super) fn window() -> (f32, f32) {
    (real(WINDOW_WIDTH), real(WINDOW_HEIGHT))
}

/// Whether a frame is seen: neither it nor one it's in hidden.
pub(super) fn shown(cpu: &mut dyn Cpu, h: u32) -> bool {
    match frame(cpu, h) {
        Some((p, true)) => rd(p + 0xB0) & 3 == 0,
        Some((p, false)) if region(p) => true,
        Some((p, false)) => rd(p + 0x94) != 0,
        None => false,
    }
}

fn is_visible(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    // A CFrame's own (its +0xB0's bit 0: hidden), a CSimpleFrame's
    // (+0x94: shown); a String or Texture: its frame's.
    frame(c.cpu, f).is_some_and(|(p, complex)| is_shown(p, complex)) as u64
}

pub(super) fn is_shown(p: u32, complex: bool) -> bool {
    if complex { rd(p + 0xB0) & 1 == 0 } else { region(p) || rd(p + 0x94) != 0 }
}

/// What a native sets, put each time (the player, the game change it
/// too): `State`'s field forgotten, then set.
pub(super) fn set_value(c: &mut Call) -> u64 {
    let [f, v, ..] = c.args();
    let v = rd(v);
    STATES.lock().unwrap().entry(f).or_default().value = None;
    change(c.cpu, f, |s| s.value = Some(v));
    // Kept as the frame took it (between its least and most, an item its
    // menu has; none for a frame of no value; a text area's when drawn).
    if crate::game::frame_scroll::wanted(f).is_none()
        && let Some((p, _)) = frame(c.cpu, f) {
        let took = crate::game::frame_values::has_value(p).then(|| crate::game::frame_values::value(c.cpu, p).to_bits());
        STATES.lock().unwrap().entry(f).or_default().value = took;
    }
    0
}

/// A text area's value as it is now (`frame_scroll`).
pub(super) fn scrolled(f: u32, v: f32) {
    if let Some(s) = STATES.lock().unwrap().get_mut(&f) {
        s.value = Some(v.to_bits());
    }
}

fn get_value(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    let v = match frame(c.cpu, f) {
        Some((p, _)) if crate::game::frame_scroll::area(p).is_some() => crate::game::frame_scroll::wanted(f).unwrap_or_else(|| crate::game::frame_values::value(c.cpu, p)),
        Some((p, _)) => crate::game::frame_values::value(c.cpu, p),
        None => 0.0,
    };
    v.to_bits() as u64
}

fn set_range(c: &mut Call) -> u64 {
    let [f, least, most, ..] = c.args();
    let range = (rd(least), rd(most));
    if f32::from_bits(range.0).partial_cmp(&f32::from_bits(range.1)).is_none_or(|o| o.is_gt()) {
        log::warn!("frames: BlzFrameSetMinMaxValue: from {} to {}", f32::from_bits(range.0), f32::from_bits(range.1));
        return 0;
    }
    STATES.lock().unwrap().entry(f).or_default().range = None;
    change(c.cpu, f, |s| s.range = Some(range));
    0
}

fn set_step(c: &mut Call) -> u64 {
    let [f, v, ..] = c.args();
    let v = rd(v);
    STATES.lock().unwrap().entry(f).or_default().step = None;
    change(c.cpu, f, |s| s.step = Some(v));
    0
}

fn set_limit(c: &mut Call) -> u64 {
    let [f, n, ..] = c.args();
    STATES.lock().unwrap().entry(f).or_default().limit = None;
    change(c.cpu, f, |s| s.limit = Some(n));
    0
}

fn get_limit(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    frame(c.cpu, f).map_or(0, |(p, _)| crate::game::frame_values::limit(p)) as u64
}

fn set_enable(c: &mut Call) -> u64 {
    let [f, on, ..] = c.args();
    unset(f, |s| s.what == crate::game::frame_more::STATE);
    STATES.lock().unwrap().entry(f).or_default().enabled = None;
    change(c.cpu, f, |s| s.enabled = Some(on != 0));
    0
}

fn get_enable(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    frame(c.cpu, f).is_some_and(|(p, _)| crate::game::frame_values::enabled(p)) as u64
}

/// (Not kept: the keyboard is the player's.)
pub(super) fn set_focus(c: &mut Call) -> u64 {
    let [f, on, ..] = c.args();
    settle(c.cpu);
    if let Some((p, _)) = frame(c.cpu, f)
        && let Err(e) = crate::game::frame_values::set_focus(c.cpu, p, on != 0)
    {
        log::warn!("frames: BlzFrameSetFocus: {e}");
    }
    0
}

fn set_alpha(c: &mut Call) -> u64 {
    let [f, a, ..] = c.args();
    let a = (a as i32).clamp(0, 255) as u32;
    look(c.cpu, f, ALPHA, a);
    0
}

/// One of [`State::looks`] set now.
pub(super) fn look(cpu: &mut dyn Cpu, h: u32, what: u32, v: u32) {
    let when = LOOKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    if h == 0 {
        return;
    }
    settle(cpu);
    // What the frame didn't take isn't kept.
    let mut took = true;
    crate::game::holds::ours(|| took = put_look(cpu, h, what, v));
    if took {
        STATES.lock().unwrap().entry(h).or_default().looks.insert(what, (when, v));
    }
}

fn set_scale(c: &mut Call) -> u64 {
    let [f, scale, ..] = c.args();
    let scale = rd(scale);
    look(c.cpu, f, SCALE, scale);
    0
}

fn set_text_color(c: &mut Call) -> u64 {
    let [f, color, ..] = c.args();
    look(c.cpu, f, TEXT_COLOR, color);
    0
}

/// `BlzConvertColor`: 0xAARRGGBB of each of them.
fn convert_color(c: &mut Call) -> u64 {
    let [a, r, g, b, ..] = c.args();
    ((a & 0xFF) << 24 | (r & 0xFF) << 16 | (g & 0xFF) << 8 | b & 0xFF) as u64
}

fn set_vertex_color(c: &mut Call) -> u64 {
    let [f, color, ..] = c.args();
    look(c.cpu, f, COLOR, color);
    0
}

fn set_font(c: &mut Call) -> u64 {
    let [f, id, height, flags, ..] = c.args();
    let (file, height) = (text(c.cpu, id), rd(height));
    STATES.lock().unwrap().entry(f).or_default().font = None;
    change(c.cpu, f, |s| s.font = Some((file, height, flags)));
    0
}

/// `BlzFrameSetTextAlignment`: down (`TEXT_JUSTIFY_TOP` 0, `_MIDDLE`,
/// `_BOTTOM`), across (`_LEFT` 3, `_CENTER`, `_RIGHT`).
fn set_align(c: &mut Call) -> u64 {
    let [f, down, across, ..] = c.args();
    if down > 2 || !(3..=5).contains(&across) {
        log::warn!("frames: BlzFrameSetTextAlignment: {down} down (0 to 2), {across} across (3 to 5)");
        return 0;
    }
    unset(f, |s| s.what == crate::game::frame_more::ALIGN);
    STATES.lock().unwrap().entry(f).or_default().align = None;
    change(c.cpu, f, |s| s.align = Some((down, across - 3)));
    0
}

fn set_level(c: &mut Call) -> u64 {
    let [f, level, ..] = c.args();
    STATES.lock().unwrap().entry(f).or_default().level = None;
    change(c.cpu, f, |s| s.level = Some(level));
    0
}

/// `BlzFrameSetTooltip`; null: none from now on (the last one hidden).
fn set_tooltip(c: &mut Call) -> u64 {
    let [f, tip, ..] = c.args();
    if f == 0 {
        return 0;
    }
    settle(c.cpu);
    STATES.lock().unwrap().entry(f).or_default().tooltip = (tip != 0).then_some(tip);
    if tip != 0 {
        put_tooltip(c.cpu, f, tip);
    }
    0
}

fn get_alpha(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    frame(c.cpu, f).map_or(0, |(p, complex)| crate::game::frame_values::alpha(p, complex)) as u64
}

/// `FrameHold` (jvm's own): what of a frame (`FRAME_HOLD_TEXT`,
/// `FRAME_HOLD_VISIBLE`) held against the game's changes, or held no
/// more: then what the game wanted meanwhile is put (the script's state
/// of it the game's again).
fn frame_hold(c: &mut Call) -> u64 {
    use crate::game::holds;
    let [f, what, on, ..] = c.args();
    if f == 0 {
        return 0;
    }
    if what & !holds::ALL != 0 {
        log::warn!("FrameHold: {:#x} isn't held (FRAME_HOLD_TEXT, _TEXTURE, _MODEL, _POINTS, _VISIBLE)", what & !holds::ALL);
    }
    let what = what & holds::ALL;
    settle(c.cpu);
    let p = frame(c.cpu, f);
    if on != 0 {
        if what & holds::VISIBLE != 0 && p.is_some_and(|(p, _)| region(p)) {
            log::warn!("FrameHold: a String or Texture isn't shown or hidden itself (its frame is)");
        }
        STATES.lock().unwrap().entry(f).or_default().hold |= what;
        if let Some((p, complex)) = p {
            holds::hold(c.cpu, p, complex, what);
        }
        return 0;
    }
    if let Some(s) = STATES.lock().unwrap().get_mut(&f) {
        s.hold &= !what;
    }
    let Some((p, complex)) = p else { return 0 };
    let wanted = holds::release(p, complex, what);
    let mut states = STATES.lock().unwrap();
    let s = states.entry(f).or_default();
    if wanted.text.is_some() {
        s.text = None;
    }
    if wanted.visible.is_some() {
        s.visible = None;
    }
    if wanted.has(holds::TEXTURE) {
        s.texture = None;
    }
    if wanted.has(holds::MODEL) {
        s.model = None;
    }
    if wanted.has(holds::POINTS) {
        (s.cleared, s.all, s.size) = (false, None, None);
        s.points.clear();
    }
    drop(states);
    holds::make(c.cpu, &wanted);
    holds::ours(|| {
        if let Some(t) = &wanted.text
            && let Err(e) = crate::game::inspector::set_text(c.cpu, p, t)
        {
            log::warn!("FrameHold: {e}");
        }
        if let Some(show) = wanted.visible {
            show_or_hide(c.cpu, p, complex, show);
        }
    });
    0
}

/// `FrameSetLight` (jvm's own): a light on the models in a frame: where
/// it goes, its colour, the one everywhere.
fn set_light(c: &mut Call) -> u64 {
    let [f, x, y, z, color, ambient, ..] = c.args();
    let along = [rd(x), rd(y), rd(z)];
    settle(c.cpu);
    if frame(c.cpu, f).is_some_and(|(_, complex)| !complex) {
        log::warn!("FrameSetLight: a simple frame has no models in it (a SPRITE's are in a frame)");
        return 0;
    }
    change(c.cpu, f, |s| s.light = Some(crate::game::frame_light::Light { along, color, ambient }));
    0
}

/// `FrameClearLight` (jvm's own): that light gone.
fn clear_light(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    if let Some(s) = STATES.lock().unwrap().get_mut(&f) {
        s.light = None;
    }
    if let Some((p, true)) = frame(c.cpu, f) {
        crate::game::frame_light::clear(c.cpu, p);
    }
    0
}

/// Frames about to go (or to be renamed) that the game's tables of names
/// haven't: their names taken off them. The table keeps the last of a name,
/// forgets it with any of them, and the game falls taking out one it hasn't.
fn unname(cpu: &mut dyn Cpu, all: &[(u32, bool)]) {
    let mut seen = std::collections::HashSet::new();
    for &(f, complex) in all {
        let (name, ctx) = given_name(f, complex);
        if name.is_empty() {
            continue;
        }
        let there = tabled(cpu, &name, ctx).is_some_and(|t| t.1 == complex);
        if !seen.insert((name, ctx, complex)) || !there {
            unsafe { mem::write(rd(f + if complex { 0x160 } else { 0x7C }), &[0]) };
        }
    }
}

/// Something made now, and kept to be made again (a load) if it was.
fn made(cpu: &mut dyn Cpu, m: Made) -> bool {
    settle(cpu);
    // No UI yet (the map's initialization): a frame made as it's made.
    if rd(GAME_UI) == 0 && !matches!(m, Made::Toc(_)) {
        MADE.lock().unwrap().push(m);
        return true;
    }
    let ok = make(cpu, &m);
    if ok {
        let mut all = MADE.lock().unwrap();
        // Put under one and another in turn: the last is enough.
        if let (Made::Parent(h, _), Some(Made::Parent(last, _))) = (&m, all.last()) {
            if h == last {
                all.pop();
            }
        }
        if let (Made::Named(h, ..), Some(Made::Named(last, ..))) = (&m, all.last())
            && h == last
        {
            all.pop();
        }
        all.push(m);
    }
    ok
}

fn load_toc(c: &mut Call) -> u64 {
    let id = c.arg(0);
    let file = text(c.cpu, id);
    made(c.cpu, Made::Toc(file)) as u64
}

/// A frame made: a number of its own (`BlzGetFrameByName` gives the last
/// made of a name, the same number).
fn born(c: &mut Call, name: String, ctx: u32, m: impl FnOnce(u32, String) -> Made) -> u64 {
    let place = PLACE.swap(0, std::sync::atomic::Ordering::Relaxed);
    let n = next(&name, ctx, place);
    if n == 0 || !made(c.cpu, m(n, name.clone())) {
        return 0;
    }
    *TIMES.lock().unwrap().entry((name, ctx, place)).or_insert(0) += 1;
    n as u64
}

/// The same, a `localframe`.
fn born_local(c: &mut Call, name: String, m: impl FnOnce(u32, String) -> Made) -> u64 {
    let last = FRAMES.lock().unwrap().values().filter_map(|r| if let Ref::Local(n) = r { Some(*n) } else { None }).max();
    let n = number(Ref::Local(last.map_or(0, |n| n + 1))) as u32;
    if n == 0 || !made(c.cpu, m(n, name)) {
        return 0;
    }
    n as u64
}

fn create(c: &mut Call, simple: bool, local: bool) -> u64 {
    let id = c.arg(0);
    let name = text(c.cpu, id);
    let (owner, priority, ctx) = if simple { (c.arg(1), 0, c.arg(2)) } else { (c.arg(1), c.arg(2), c.arg(3)) };
    let m = |number, name| Made::Frame { number, name, owner, priority, ctx, simple, by_type: None };
    if local {
        return born_local(c, name, m);
    }
    born(c, name, ctx, m)
}

fn create_frame(c: &mut Call) -> u64 {
    create(c, false, false)
}

fn create_simple_frame(c: &mut Call) -> u64 {
    create(c, true, false)
}

/// `BlzCreateFrameByType`: a frame of a type (a simple one too), named,
/// inheriting a definition's ("" none; its children not: as FDF's
/// INHERITS without WITHCHILDREN).
fn create_frame_by_type(c: &mut Call, local: bool) -> u64 {
    let [kind, name, owner, inherits, ctx, ..] = c.args();
    let (kind, name, inherits) = (text(c.cpu, kind), text(c.cpu, name), text(c.cpu, inherits));
    let m = |number, name| Made::Frame { number, name, owner, priority: 0, ctx, simple: false, by_type: Some((kind, inherits)) };
    if local { born_local(c, name, m) } else { born(c, name, ctx, m) }
}

fn destroy_frame(c: &mut Call) -> u64 {
    let f = c.arg(0);
    if f == 0 {
        return 0;
    }
    settle(c.cpu);
    if let Some((p, complex)) = frame(c.cpu, f) {
        crate::game::holds::release(p, complex, crate::game::holds::ALL);
    }
    // Its events and its children's gone with it (here, not as it's made
    // again: one made after under its name keeps its own).
    let there = crate::game::frame_events::there(c.cpu);
    if made(c.cpu, Made::Destroyed(f)) {
        STATES.lock().unwrap().remove(&f);
        crate::game::frame_events::prune(c.cpu, there);
        crate::game::frame_looks::hide_orphans(c.cpu);
    }
    0
}

/// A frame's parent set (thiscall): a CFrame's (the parent, 0, 1: as
/// the game's calls), a CSimpleFrame's (the parent).
const SET_PARENT: u32 = 0x6F5F_F6D0;
const SIMPLE_SET_PARENT: u32 = 0x6F60_9980;

/// A frame put under another of its kind (a simple frame under the
/// GameUI: its simple frames' root). Whether it was.
fn set_parent_of(cpu: &mut dyn Cpu, h: u32, parent: u32) -> bool {
    let (Some((p, complex)), Some((q, q_complex))) = (frame(cpu, h), frame(cpu, parent)) else {
        log::warn!("frames: BlzFrameSetParent: no such frame, or no such parent");
        return false;
    };
    let q = match (complex, q_complex) {
        (true, true) => q,
        (false, false) if !region(p) && !region(q) => q,
        (false, true) if !region(p) && q == rd(GAME_UI) => rd(q + SIMPLE_ROOT),
        _ => {
            let class = crate::game::inspector::class;
            log::warn!("frames: BlzFrameSetParent: a {} isn't put under a {} (a frame under a frame, a simple frame under a simple frame or the GameUI)", class(p), class(q));
            return false;
        }
    };
    // Not under itself (the game would go round for ever).
    let mut up = q;
    while up != 0 {
        if up == p {
            log::warn!("frames: BlzFrameSetParent: a frame isn't put under itself or a child of its");
            return false;
        }
        up = parent_of(up, complex);
    }
    let old = parent_of(p, complex);
    if old == q {
        return true;
    }
    if old != 0 {
        places(old, complex);
    }
    places(q, complex);
    if complex {
        // Its old parent's list holds it (a count at +4), often alone: the
        // game takes it out of there first, so one more while it's moved.
        unsafe { mem::write(p + 4, &(rd(p + 4) + 1).to_le_bytes()) };
        hook::call_fast(cpu, SET_PARENT, p, 0, &[q, 0, 1]);
        unsafe { mem::write(p + 4, &(rd(p + 4) - 1).to_le_bytes()) };
    } else {
        hook::call_fast(cpu, SIMPLE_SET_PARENT, p, 0, &[q]);
    }
    true
}

fn get_parent(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    let Some((p, complex)) = frame(c.cpu, f) else { return 0 };
    let parent = parent_of(p, complex);
    if parent == 0 || region(p) {
        return 0;
    }
    canon(c.cpu, parent, complex).map_or(0, number)
}

fn set_parent(c: &mut Call) -> u64 {
    let [f, parent, ..] = c.args();
    made(c.cpu, Made::Parent(f, parent));
    0
}

fn get_children_count(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    match frame(c.cpu, f) {
        Some((p, complex)) if !region(p) => children_of(p, complex).len() as u64,
        _ => 0,
    }
}

fn get_child(c: &mut Call) -> u64 {
    let [f, i, ..] = c.args();
    settle(c.cpu);
    let Some((p, complex)) = frame(c.cpu, f) else { return 0 };
    if region(p) {
        return 0;
    }
    let Some(&child) = children_of(p, complex).get(i as usize) else { return 0 };
    canon(c.cpu, child, complex).map_or(0, number)
}

fn get_name(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    let name = frame(c.cpu, f).map(|(p, complex)| name_of(p, complex).0).unwrap_or_default();
    give_string(c.cpu, &name)
}

fn enable_cursor(c: &mut Call) -> u64 {
    let show = c.arg(0) != 0;
    settle(c.cpu);
    CURSOR.store(if show { 2 } else { 1 }, std::sync::atomic::Ordering::Relaxed);
    put_cursor(c.cpu, show);
    0
}

/// How much of the system's own pixel (a point) one of the game's is.
fn point() -> f64 {
    // The window's pixels to a game's, over the display's to a point.
    crate::win::host::scale() / crate::win::host::display().scale.max(0.1)
}

/// The window's size as a map is told it: in the system's own pixels
/// (points), not the display's (a Retina window of 1440 points: 1440, not
/// 2880): what it lays out by it comes out as big as it's meant. The mouse's
/// natives and `BlzFrameToPixelX`'s are in the same.
pub fn client() -> (f32, f32) {
    let ((w, h), p) = (window(), point());
    ((w as f64 * p).round() as f32, (h as f64 * p).round() as f32)
}

/// A place in the game's pixels as a map is told it, and back.
pub fn told_pixels((x, y): (i32, i32)) -> (i32, i32) {
    let p = point();
    ((x as f64 * p).round() as i32, (y as f64 * p).round() as i32)
}

pub fn game_pixels((x, y): (i32, i32)) -> (i32, i32) {
    let p = point();
    ((x as f64 / p).round() as i32, (y as f64 / p).round() as i32)
}

fn client_width(_: &mut Call) -> u64 {
    client().0 as u32 as u64
}

fn client_height(_: &mut Call) -> u64 {
    client().1 as u32 as u64
}

pub const NATIVES: &[Native] = &[
    Native { name: "ConvertOriginFrameType", signature: "(I)Horiginframetype;", handler: convert },
    Native { name: "ConvertFramePointType", signature: "(I)Hframepointtype;", handler: convert },
    Native { name: "BlzGetOriginFrame", signature: "(Horiginframetype;I)Hframehandle;", handler: get_origin_frame },
    Native { name: "BlzGetFrameByName", signature: "(SI)Hframehandle;", handler: get_frame_by_name },
    Native { name: "BlzFrameSetPoint", signature: "(Hframehandle;Hframepointtype;Hframehandle;Hframepointtype;RR)V", handler: set_point },
    Native { name: "BlzFrameSetAbsPoint", signature: "(Hframehandle;Hframepointtype;RR)V", handler: set_abs_point },
    Native { name: "BlzFrameClearAllPoints", signature: "(Hframehandle;)V", handler: clear_all_points },
    Native { name: "BlzFrameSetAllPoints", signature: "(Hframehandle;Hframehandle;)V", handler: set_all_points },
    Native { name: "BlzFrameSetSize", signature: "(Hframehandle;RR)V", handler: set_size },
    Native { name: "BlzFrameGetWidth", signature: "(Hframehandle;)R", handler: get_width },
    Native { name: "BlzFrameGetHeight", signature: "(Hframehandle;)R", handler: get_height },
    Native { name: "BlzFrameSetVisible", signature: "(Hframehandle;B)V", handler: set_visible },
    Native { name: "BlzFrameSetText", signature: "(Hframehandle;S)V", handler: set_text },
    Native { name: "BlzFrameGetText", signature: "(Hframehandle;)S", handler: get_text },
    Native { name: "BlzFrameSetTexture", signature: "(Hframehandle;SIB)V", handler: set_texture },
    Native { name: "BlzFrameSetModel", signature: "(Hframehandle;SI)V", handler: set_model },
    Native { name: "BlzFrameSetValue", signature: "(Hframehandle;R)V", handler: set_value },
    Native { name: "BlzFrameGetValue", signature: "(Hframehandle;)R", handler: get_value },
    Native { name: "BlzFrameSetMinMaxValue", signature: "(Hframehandle;RR)V", handler: set_range },
    Native { name: "BlzFrameSetStepSize", signature: "(Hframehandle;R)V", handler: set_step },
    Native { name: "BlzFrameSetTextSizeLimit", signature: "(Hframehandle;I)V", handler: set_limit },
    Native { name: "BlzFrameGetTextSizeLimit", signature: "(Hframehandle;)I", handler: get_limit },
    Native { name: "BlzFrameSetEnable", signature: "(Hframehandle;B)V", handler: set_enable },
    Native { name: "BlzFrameGetEnable", signature: "(Hframehandle;)B", handler: get_enable },
    Native { name: "BlzFrameSetFocus", signature: "(Hframehandle;B)V", handler: set_focus },
    Native { name: "BlzFrameSetAlpha", signature: "(Hframehandle;I)V", handler: set_alpha },
    Native { name: "BlzFrameGetAlpha", signature: "(Hframehandle;)I", handler: get_alpha },
    Native { name: "BlzFrameSetScale", signature: "(Hframehandle;R)V", handler: set_scale },
    Native { name: "BlzConvertColor", signature: "(IIII)I", handler: convert_color },
    Native { name: "BlzFrameSetTextColor", signature: "(Hframehandle;I)V", handler: set_text_color },
    Native { name: "BlzFrameSetVertexColor", signature: "(Hframehandle;I)V", handler: set_vertex_color },
    Native { name: "BlzFrameSetFont", signature: "(Hframehandle;SRI)V", handler: set_font },
    Native { name: "ConvertTextAlignType", signature: "(I)Htextaligntype;", handler: convert },
    Native { name: "BlzFrameSetTextAlignment", signature: "(Hframehandle;Htextaligntype;Htextaligntype;)V", handler: set_align },
    Native { name: "BlzFrameSetLevel", signature: "(Hframehandle;I)V", handler: set_level },
    Native { name: "BlzFrameSetSpriteAnimate", signature: "(Hframehandle;II)V", handler: animate },
    Native { name: "BlzFrameAddText", signature: "(Hframehandle;S)V", handler: add_text },
    Native { name: "BlzFrameCageMouse", signature: "(Hframehandle;B)V", handler: cage_mouse },
    Native { name: "BlzFrameSetTooltip", signature: "(Hframehandle;Hframehandle;)V", handler: set_tooltip },
    Native { name: "BlzFrameIsVisible", signature: "(Hframehandle;)B", handler: is_visible },
    Native { name: "FrameSetLight", signature: "(Hframehandle;RRRII)V", handler: set_light },
    Native { name: "FrameClearLight", signature: "(Hframehandle;)V", handler: clear_light },
    Native { name: "FrameHold", signature: "(Hframehandle;IB)V", handler: frame_hold },
    Native { name: "BlzLoadTOCFile", signature: "(S)B", handler: load_toc },
    Native { name: "BlzCreateFrame", signature: "(SHframehandle;II)Hframehandle;", handler: create_frame },
    Native { name: "BlzCreateSimpleFrame", signature: "(SHframehandle;I)Hframehandle;", handler: create_simple_frame },
    Native { name: "BlzCreateFrameByType", signature: "(SSHframehandle;SI)Hframehandle;", handler: |c| create_frame_by_type(c, false) },
    Native { name: "CreateLocalFrame", signature: "(SHframehandle;II)Hlocalframe;", handler: |c| create(c, false, true) },
    Native { name: "CreateLocalSimpleFrame", signature: "(SHframehandle;I)Hlocalframe;", handler: |c| create(c, true, true) },
    Native { name: "CreateLocalFrameByType", signature: "(SSHframehandle;SI)Hlocalframe;", handler: |c| create_frame_by_type(c, true) },
    Native { name: "BlzDestroyFrame", signature: "(Hframehandle;)V", handler: destroy_frame },
    Native { name: "BlzFrameGetParent", signature: "(Hframehandle;)Hframehandle;", handler: get_parent },
    Native { name: "BlzFrameSetParent", signature: "(Hframehandle;Hframehandle;)V", handler: set_parent },
    Native { name: "BlzFrameGetChildrenCount", signature: "(Hframehandle;)I", handler: get_children_count },
    Native { name: "BlzFrameGetChild", signature: "(Hframehandle;I)Hframehandle;", handler: get_child },
    Native { name: "BlzFrameGetName", signature: "(Hframehandle;)S", handler: get_name },
    Native { name: "ConvertFrameEventType", signature: "(I)Hframeeventtype;", handler: convert },
    Native { name: "BlzTriggerRegisterFrameEvent", signature: "(Htrigger;Hframehandle;Hframeeventtype;)Hevent;", handler: crate::game::frame_events::register },
    Native { name: "BlzGetTriggerFrame", signature: "()Hframehandle;", handler: crate::game::frame_events::trigger_frame },
    Native { name: "BlzGetTriggerFrameEvent", signature: "()Hframeeventtype;", handler: crate::game::frame_events::trigger_event },
    Native { name: "BlzGetTriggerFrameValue", signature: "()R", handler: crate::game::frame_events::trigger_value },
    Native { name: "BlzGetTriggerFrameText", signature: "()S", handler: crate::game::frame_events::trigger_text },
    Native { name: "BlzFrameClick", signature: "(Hframehandle;)V", handler: crate::game::frame_events::click },
    Native { name: "BlzEnableCursor", signature: "(B)V", handler: enable_cursor },
    Native { name: "BlzGetLocalClientWidth", signature: "()I", handler: client_width },
    Native { name: "BlzGetLocalClientHeight", signature: "()I", handler: client_height },
];
