//! Reforged's natives of icons on the minimap, effects on command buttons
//! (docs/reforged-api.md).
//!
//! An icon is a model as the game's own pings are: a sprite of ours, given
//! each frame to the minimap's own frame of pings after the game's, so what's
//! under it takes the mouse as ever. An effect is the frame of light the game
//! has on a button whose autocast is on, asked for by the card as it's filled.
//!
//! Both are pictures only, nothing of the game's state: a handle is a number
//! of ours, what's there is kept by it and saved.

use crate::cpu::{Call, Cpu, Handler};
use crate::game::features::Native;
use crate::game::reforged_abilities::agent;
use crate::game::reforged_orders::{Command, order_of};
use crate::game::{frame_looks, inspector};
use crate::win::{heap, msvcr80::bytes};
use crate::{hook, mem};
use jass_vm::vm::saved;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// The interface; its command card's changed (filled anew at the next frame).
const GAME_UI: u32 = 0x6FAB_4F80;
const CARD_CHANGED: u32 = 0x27C;

/// The minimap drawn (thiscall: the seconds since the last, 2 more; pops
/// 12): its pings and the like put in the lists of its two frames of models.
const MINIMAP_DRAW: u32 = 0x6F36_A660;
/// The minimap's: the frame of the pings, what its models are lit and seen
/// by, 1 with the game's signs shown, 1 with a model in the pings' frame, its
/// edges (the least y, x, the most), the world's places to its own (3 by 3).
const PINGS: u32 = 0x5B4;
const SCENE: u32 = 0x140;
const SIGNS: u32 = 0x624;
const ANY_PING: u32 = 0x628;
const EDGES: u32 = 0x644;
const TO_MAP: u32 = 0x750;
/// A model put in a frame's list for this drawing (thiscall: the sprite, the
/// seconds, the scene, 0; pops 16): 1 with something of it seen.
const SHOW_SPRITE: u32 = 0x6F60_FC80;

/// A sprite made (fastcall: 1), its model (fastcall: the sprite, the file;
/// the words of animations, 0, 0, 0), those words, one reference given up;
/// its place (thiscall: 3 reals), its colour (fastcall: the sprite, 0; ARGB).
const SPRITE: u32 = 0x6F4D_9830;
const SPRITE_MODEL: u32 = 0x6F4D_8D60;
const WORDS: u32 = 0x6F30_FFE0;
const UNREF: u32 = 0x6F4C_40A0;
const SPRITE_PLACE: u32 = 0x6F4D_3180;
const SPRITE_COLOUR: u32 = 0x6F4D_3220;
const STAND: u32 = 0;

/// The game: its map's fog at +0x34, the number of this machine's player.
const GAME: u32 = 0x6FAB_65F4;
const FOG: u32 = 0x34;
const LOCAL: u32 = 0x28;
/// A player (thiscall: its number), its number again in one.
const PLAYER: u32 = 0x6F3A_1650;
const PLAYER_NUMBER: u32 = 0x30;
/// Whether a place is seen, is masked (thiscall: the fog; 3 reals, players'
/// bits; pops 16).
const IS_VISIBLE: u32 = 0x6F3B_A430;
const IS_MASKED: u32 = 0x6F27_6290;
const FOGGED: u32 = 2;
const VISIBLE: u32 = 4;

/// A unit by its handle (fastcall), its numbers, its flags (0x100 dead);
/// what moves it (its method), where that is (thiscall: 3 reals).
const UNIT_OF: u32 = 0x6F3B_DCB0;
const NUMBERS: u32 = 0xC;
const UNIT_FLAGS: u32 = 0x5C;
const DEAD: u32 = 0x100;
const M_MOVER: u32 = 0xB8;
const PLACE: u32 = 0x6F47_43A0;

/// The natives of a location's place (a real's bits), a string's text.
const LOCATION_X: u32 = 0x6F3C_0E10;
const LOCATION_Y: u32 = 0x6F3C_0E30;
const STRING_TEXT: u32 = 0x6F3B_AA40;

/// A button's light of autocast shown or not (thiscall: the button, 1 or 0;
/// pops 4), what the button is of; that's id and order.
const LIGHT: u32 = 0x6F33_78C0;
const BUTTON_DATA: u32 = 0x190;
const DATA_ID: u32 = 4;
const DATA_ORDER: u32 = 8;

/// The numbers of ours: under the game's handles (0x100000), over the origin
/// frames' and under the other frames' (`frames`).
const FIRST: u32 = 0x8000;
const LAST: u32 = 0xFFFF;

/// The game's mark of an item: a picture 0.012 by 0.012, the one all made of
/// a texture are as.
const FLAT: &str = "UI\\MiniMap\\MiniMap-Item.mdx";

const PING: &str = "UI\\MiniMap\\Minimap-Ping.mdx";

#[derive(Clone, Debug, PartialEq)]
struct Icon {
    /// Where it is, or its unit was last seen.
    at: (f32, f32),
    /// The unit it goes with, by its numbers.
    unit: Option<(u32, u32)>,
    colour: u32,
    path: String,
    /// The fog's state a place must have for the icon to be seen.
    fog: u32,
    visible: bool,
    /// Gone with its unit.
    orphan: bool,
}

#[derive(Default)]
struct Kept {
    /// The last number given: the next is given to the next.
    last: u32,
    icons: BTreeMap<u32, Icon>,
    effects: BTreeMap<u32, Command>,
    /// The icons' sprites, as they were first drawn (0: a picture there
    /// isn't); those of icons gone, to be let go of.
    sprites: HashMap<u32, u32>,
    gone: Vec<u32>,
}

impl Kept {
    /// A number for one made: never one just given up, so that a player who
    /// has given up one more than the others gets the same.
    fn number(&mut self) -> Option<u32> {
        let taken = |n: &u32| self.icons.contains_key(n) || self.effects.contains_key(n);
        let after = |n: u32| if (FIRST..LAST).contains(&n) { n + 1 } else { FIRST };
        let mut n = after(self.last);
        let first = n;
        while taken(&n) {
            n = after(n);
            if n == first {
                log::error!("marks: no numbers left");
                return None;
            }
        }
        self.last = n;
        Some(n)
    }

    fn drop_icon(&mut self, n: u32) {
        self.icons.remove(&n);
        self.gone.extend(self.sprites.remove(&n).filter(|s| *s != 0));
    }
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
/// The hooks: the minimap's while there's an icon, the button's while
/// there's an effect.
static DRAWN: Mutex<Option<hook::Switch>> = Mutex::new(None);
static LIT: Mutex<Option<hook::Switch>> = Mutex::new(None);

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

/// The hooks on or off by what there is.
fn switch() {
    let (icons, effects) = kept(|k| (!k.icons.is_empty() || !k.gone.is_empty(), !k.effects.is_empty()));
    for (hook, on) in [(&DRAWN, icons), (&LIT, effects)] {
        if let Some(s) = hook.lock().unwrap().as_ref() {
            hook::set_switch(s, on);
        }
    }
}

// Icons.

fn text(cpu: &mut dyn Cpu, id: u32) -> String {
    let at = if id == 0 { 0 } else { cpu.call(STRING_TEXT, &[id]) };
    if at == 0 { String::new() } else { String::from_utf8_lossy(bytes(at)).into_owned() }
}

/// An icon by a native's colour, path and fog, its arguments from the `i`th.
fn icon(c: &mut Call, i: usize, at: (f32, f32), unit: Option<(u32, u32)>) -> u64 {
    let a = c.args();
    // (A colour's lowest byte, as PingMinimapEx.)
    let colour = 0xFF00_0000 | (a[i] & 0xFF) << 16 | (a[i + 1] & 0xFF) << 8 | a[i + 2] & 0xFF;
    // (No path, as SkinManagerGetLocalPath gives of Reforged's marks 1.26a
    // hasn't: the game's ping.)
    let path = Some(text(c.cpu, a[i + 3])).filter(|p| !p.is_empty()).unwrap_or(PING.into());
    let it = Icon { at, unit, colour, path, fog: a[i + 4], visible: true, orphan: false };
    log::debug!("marks: {it:x?}");
    let n = kept(|k| {
        let n = k.number()?;
        k.icons.insert(n, it);
        Some(n)
    });
    switch();
    n.unwrap_or(0) as u64
}

fn create(c: &mut Call) -> u64 {
    let at = (real(c.arg(0)), real(c.arg(1)));
    icon(c, 2, at, None)
}

fn create_at(c: &mut Call) -> u64 {
    let l = c.arg(0);
    if l == 0 {
        return 0;
    }
    let at = (f32::from_bits(c.cpu.call(LOCATION_X, &[l])), f32::from_bits(c.cpu.call(LOCATION_Y, &[l])));
    icon(c, 1, at, None)
}

fn create_on(c: &mut Call) -> u64 {
    let h = c.arg(0);
    let u = if h == 0 { 0 } else { hook::call_fast(c.cpu, UNIT_OF, h, 0, &[]) };
    if u == 0 {
        return 0;
    }
    let id = (rd(u + NUMBERS), rd(u + NUMBERS + 4));
    let Some(u) = agent(c.cpu, id) else { return 0 };
    let at = place(c.cpu, u);
    icon(c, 1, at, Some(id))
}

/// A change of a native's icon, if it's there.
fn change(c: &mut Call, f: impl FnOnce(&mut Icon, bool)) -> u64 {
    let (n, on) = (c.arg(0), c.arg(1) != 0);
    kept(|k| k.icons.get_mut(&n).map(|i| f(i, on)));
    0
}

fn set_visible(c: &mut Call) -> u64 {
    change(c, |i, on| i.visible = on)
}

fn set_orphan(c: &mut Call) -> u64 {
    change(c, |i, on| i.orphan = on)
}

fn destroy(c: &mut Call) -> u64 {
    let n = c.arg(0);
    kept(|k| k.drop_icon(n));
    0
}

/// `n` words of the guest's for `f`, freed after.
fn words<const N: usize, R>(f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(4 * N as u32);
    (0..N as u32).for_each(|i| wr(at + 4 * i, 0));
    let r = f(at);
    heap::free(at);
    r
}

fn place(cpu: &mut dyn Cpu, unit: u32) -> (f32, f32) {
    let mover = hook::call_fast(cpu, rd(rd(unit) + M_MOVER), unit, 0, &[]);
    words::<3, _>(|at| {
        hook::call_fast(cpu, PLACE, mover, 0, &[at]);
        (real(at), real(at + 4))
    })
}

/// Whether the player of this machine sees what's shown over a fog of `least`.
fn seen(cpu: &mut dyn Cpu, at: (f32, f32), least: u32) -> bool {
    let game = rd(GAME);
    let (ask, want) = match least {
        VISIBLE => (IS_VISIBLE, true),
        FOGGED => (IS_MASKED, false),
        _ => return true,
    };
    let player = hook::call_fast(cpu, PLAYER, game, 0, &[rd(game + LOCAL) & 0xFFFF]);
    if player == 0 || rd(game + FOG) == 0 {
        return false;
    }
    let bit = 1 << (rd(player + PLAYER_NUMBER) & 0xF);
    (hook::call_fast(cpu, ask, rd(game + FOG), 0, &[at.0.to_bits(), at.1.to_bits(), 0, bit]) != 0) == want
}

/// The model's file of a picture: its own, or one made of a texture.
fn model(cpu: &mut dyn Cpu, path: &str) -> Result<String, String> {
    let bare = !path.rsplit(['\\', '/']).next().unwrap_or("").contains('.');
    let file = if bare { format!("{path}.mdx") } else { path.to_string() };
    if inspector::has_model(cpu, &file)? {
        let lower = file.to_ascii_lowercase();
        if lower.ends_with(".mdx") || lower.ends_with(".mdl") {
            return Ok(file);
        }
        return flat(cpu, &file);
    }
    if bare && inspector::game_has(cpu, &format!("{path}.blp"))? {
        return flat(cpu, &format!("{path}.blp"));
    }
    Err(format!("{path}: no such model or texture in the game's files"))
}

/// The game's flat mark with this texture in place of its own: a file of an
/// archive of ours, opened under the game's.
fn flat(cpu: &mut dyn Cpu, texture: &str) -> Result<String, String> {
    static MADE: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
    let key = texture.to_ascii_lowercase();
    if let Some(m) = MADE.lock().unwrap().get(&key) {
        return Ok(m.clone());
    }
    let (game, _) = storm_rs::archive::Layers::open(&[crate::win::fs::game()], &storm_rs::archive::WAR3_ARCHIVES);
    let (base, _) = game.read(FLAT).ok_or(format!("{FLAT}: not in the game's files"))?;
    let made = textured(&base, texture).ok_or(format!("{FLAT}, {texture}: no model made"))?;
    let name = format!("wc3run\\mark-{}.mdx", &wc3_build::assets::sha_hex(key.as_bytes())[..16]);
    let dir = std::env::temp_dir().join("wc3-assets");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let to = dir.join(format!("{}.mpq", name.rsplit('\\').next().unwrap_or("mark")));
    if !to.is_file() {
        let part = to.with_extension(format!("{}.part", std::process::id()));
        storm_rs::archive::MpqArchiveBuilder::new(&part)
            .options(storm_rs::archive::create::MpqCreateOptions::v1().max_files(64))
            .add_file_with_flags(name.clone(), made, storm_rs::MPQ_FILE_EXISTS)
            .build()
            .map_err(|e| e.to_string())?;
        std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
    }
    let path = inspector::guest_str(&crate::win::fs::guest(&to))?;
    let opened = words::<1, _>(|out| crate::game::sfile::open_archive(cpu, path, 0, 0, out));
    heap::free(path);
    if opened == 0 {
        return Err(format!("{}: Storm can't open it", to.display()));
    }
    MADE.lock().unwrap().insert(key, name.clone());
    Ok(name)
}

/// A model's (.mdx) first texture by another path.
fn textured(mdx: &[u8], texture: &str) -> Option<Vec<u8>> {
    const PATH: usize = 260;
    let mut at = 4;
    while mdx.get(at..at + 4)? != b"TEXS" {
        at += 8 + u32::from_le_bytes(mdx.get(at + 4..at + 8)?.try_into().ok()?) as usize;
    }
    // (Its replaceable texture's number, then its path.)
    let path = at + 12..at + 12 + PATH;
    let mut out = mdx.to_vec();
    let to = out.get_mut(path)?;
    if texture.len() >= PATH {
        return None;
    }
    to.fill(0);
    to[..texture.len()].copy_from_slice(texture.as_bytes());
    Some(out)
}

fn sprite(cpu: &mut dyn Cpu, i: &Icon) -> u32 {
    let file = match model(cpu, &i.path) {
        Ok(f) => f,
        Err(e) => {
            log::warn!("marks: an icon of the minimap isn't seen: {e}");
            return 0;
        }
    };
    let Ok(at) = inspector::guest_str(&file) else { return 0 };
    let s = hook::call_fast(cpu, SPRITE, 1, 0, &[]);
    if s != 0 {
        let animations = cpu.call(WORDS, &[]);
        hook::call_fast(cpu, SPRITE_MODEL, s, at, &[animations, 0, 0, 0]);
        if let Err(e) = frame_looks::animate_sprite(cpu, s, STAND, 0) {
            log::warn!("marks: {file}: {e}");
        }
        hook::call_fast(cpu, SPRITE_COLOUR, s, 0, &[i.colour]);
    }
    heap::free(at);
    s
}

/// The minimap drawn: the icons after the game's.
fn drawn(c: &mut Call, original: u32) -> u32 {
    let (map, edx, a) = (c.ecx, c.edx, c.args());
    let r = hook::call_fast(c.cpu, original, map, edx, &a[..3]);
    let (icons, gone): (Vec<(u32, Icon)>, _) = kept(|k| (k.icons.iter().map(|(n, i)| (*n, i.clone())).collect(), std::mem::take(&mut k.gone)));
    for s in &gone {
        hook::call_fast(c.cpu, UNREF, *s, 0, &[]);
    }
    if icons.is_empty() {
        switch();
        return r;
    }
    let frame = rd(map + PINGS);
    if r == 0 || frame == 0 || rd(map + 0xB0) & 3 != 0 {
        return r;
    }
    for (n, mut i) in icons {
        if let Some(id) = i.unit {
            let u = agent(c.cpu, id);
            if i.orphan && u.is_none_or(|u| rd(u + UNIT_FLAGS) & DEAD != 0) {
                kept(|k| k.drop_icon(n));
                continue;
            }
            if let Some(u) = u {
                i.at = place(c.cpu, u);
                kept(|k| k.icons.get_mut(&n).map(|k| k.at = i.at));
            }
        }
        if rd(map + SIGNS) == 0 || !i.visible || !seen(c.cpu, i.at, i.fog) {
            continue;
        }
        let s = match kept(|k| k.sprites.get(&n).copied()) {
            Some(s) => s,
            None => {
                let s = sprite(c.cpu, &i);
                kept(|k| k.sprites.insert(n, s));
                s
            }
        };
        if s == 0 {
            continue;
        }
        let m = |j: u32| real(map + TO_MAP + 4 * j);
        let e = |j: u32| real(map + EDGES + 4 * j);
        // (At the edge if it's off the map, as a ping.)
        let x = (i.at.0 * m(0) + i.at.1 * m(3) + m(6)).min(e(3)).max(e(1));
        let y = (i.at.0 * m(1) + i.at.1 * m(4) + m(7)).min(e(2)).max(e(0));
        hook::call_fast(c.cpu, SPRITE_PLACE, s, 0, &[x.to_bits(), y.to_bits(), 0]);
        if hook::call_fast(c.cpu, SHOW_SPRITE, frame, 0, &[s, a[0], rd(map + SCENE), 0]) != 0 {
            wr(map + ANY_PING, 1);
        }
    }
    r
}

// Effects.

fn effect(command: Command) -> u64 {
    let n = kept(|k| {
        let n = k.number()?;
        k.effects.insert(n, command);
        Some(n)
    });
    switch();
    fill_card();
    n.unwrap_or(0) as u64
}

fn fill_card() {
    let ui = rd(GAME_UI);
    if ui != 0 {
        wr(ui + CARD_CHANGED, 1);
    }
}

fn create_effect(c: &mut Call) -> u64 {
    let (id, order) = (c.arg(0), c.arg(1));
    let Some(order) = order_of(c.cpu, order) else {
        log::warn!("marks: CreateCommandButtonEffect: no such order");
        return 0;
    };
    effect(Command::Order { ability: id, order })
}

/// A skill's button in a hero's menu, an upgrade's in a building's card: a
/// button whose order is its code.
fn create_code_effect(c: &mut Call) -> u64 {
    let code = c.arg(0);
    if code == 0 { 0 } else { effect(Command::Upgrade(code)) }
}

fn destroy_effect(c: &mut Call) -> u64 {
    let n = c.arg(0);
    if kept(|k| k.effects.remove(&n)).is_some() {
        switch();
        fill_card();
    }
    0
}

/// A button's light asked for as the card is filled: on if an effect is on it.
fn lit(c: &mut Call, original: u32) -> u32 {
    let (button, edx, on) = (c.ecx, c.edx, c.arg(0));
    let data = rd(button + BUTTON_DATA);
    let ours = data != 0 && kept(|k| k.effects.values().any(|e| e.is(rd(data + DATA_ID), rd(data + DATA_ORDER))));
    hook::call_fast(c.cpu, original, button, edx, &[if ours { 1 } else { on }])
}

// The hooks, the save.

type Around = fn(&mut Call, u32) -> u32;

pub fn install(cpu: &mut dyn Cpu) {
    let all: [(u32, u16, Around, &Mutex<Option<hook::Switch>>); 2] = [(MINIMAP_DRAW, 12, drawn, &DRAWN), (LIGHT, 4, lit, &LIT)];
    for (at, pop, f, keep) in all {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: Handler = Arc::new(move |c: &mut Call| f(c, o.load(Ordering::Relaxed)) as u64);
        match hook::switchable(cpu, at, pop, handler, false) {
            Ok(sw) => {
                original.store(sw.original, Ordering::Relaxed);
                *keep.lock().unwrap() = Some(sw);
            }
            Err(e) => log::error!("marks: the hook at {at:#x}: {e}"),
        }
    }
}

/// Another game: nothing kept; the sprites let go of as its minimap is drawn.
pub fn forget() {
    if KEPT.lock().unwrap().is_none() {
        return;
    }
    kept(|k| {
        let mut gone = std::mem::take(&mut k.gone);
        gone.extend(k.sprites.values().filter(|s| **s != 0));
        *k = Kept { gone, ..Kept::default() };
    });
    switch();
}

pub fn save(w: &mut Vec<u8>) {
    kept(|k| {
        saved::u32(w, k.last);
        saved::u32(w, k.icons.len() as u32);
        for (n, i) in &k.icons {
            let unit = i.unit.unwrap_or((u32::MAX, u32::MAX));
            for v in [*n, i.at.0.to_bits(), i.at.1.to_bits(), unit.0, unit.1, i.colour, i.fog, i.visible as u32, i.orphan as u32] {
                saved::u32(w, v);
            }
            saved::bytes(w, i.path.as_bytes());
        }
        saved::u32(w, k.effects.len() as u32);
        for (n, e) in &k.effects {
            let (kind, a, b) = match *e {
                Command::Order { ability, order } => (0, ability, order),
                Command::Upgrade(code) => (1, code, 0),
            };
            for v in [*n, kind, a, b] {
                saved::u32(w, v);
            }
        }
    });
}

pub fn load(_cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let last = r.u32()?;
    let mut icons = BTreeMap::new();
    for _ in 0..r.u32()? {
        let n = r.u32()?;
        let at = (f32::from_bits(r.u32()?), f32::from_bits(r.u32()?));
        let unit = Some((r.u32()?, r.u32()?)).filter(|u| *u != (u32::MAX, u32::MAX));
        let (colour, fog, visible, orphan) = (r.u32()?, r.u32()?, r.u32()? != 0, r.u32()? != 0);
        let path = String::from_utf8_lossy(r.bytes()?).into_owned();
        icons.insert(n, Icon { at, unit, colour, path, fog, visible, orphan });
    }
    let mut effects = BTreeMap::new();
    for _ in 0..r.u32()? {
        let n = r.u32()?;
        let e = match (r.u32()?, r.u32()?, r.u32()?) {
            (0, ability, order) => Command::Order { ability, order },
            (1, code, _) => Command::Upgrade(code),
            (k, ..) => return Err(format!("an effect of a button of kind {k}")),
        };
        effects.insert(n, e);
    }
    kept(|k| (k.last, k.icons, k.effects) = (last, icons, effects));
    switch();
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "CreateMinimapIcon", signature: "(RRIIISHfogstate;)Hminimapicon;", handler: create },
    Native { name: "CreateMinimapIconAtLoc", signature: "(Hlocation;IIISHfogstate;)Hminimapicon;", handler: create_at },
    Native { name: "CreateMinimapIconOnUnit", signature: "(Hunit;IIISHfogstate;)Hminimapicon;", handler: create_on },
    Native { name: "DestroyMinimapIcon", signature: "(Hminimapicon;)V", handler: destroy },
    Native { name: "SetMinimapIconVisible", signature: "(Hminimapicon;B)V", handler: set_visible },
    Native { name: "SetMinimapIconOrphanDestroy", signature: "(Hminimapicon;B)V", handler: set_orphan },
    Native { name: "CreateCommandButtonEffect", signature: "(IS)Hcommandbuttoneffect;", handler: create_effect },
    Native { name: "CreateLearnCommandButtonEffect", signature: "(I)Hcommandbuttoneffect;", handler: create_code_effect },
    Native { name: "CreateUpgradeCommandButtonEffect", signature: "(I)Hcommandbuttoneffect;", handler: create_code_effect },
    Native { name: "DestroyCommandButtonEffect", signature: "(Hcommandbuttoneffect;)V", handler: destroy_effect },
];

#[cfg(test)]
#[path = "reforged_marks.test.rs"]
mod tests;
