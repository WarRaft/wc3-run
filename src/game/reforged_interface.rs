//! Reforged's natives of the interface (docs/reforged-api.md).
//!
//! Each is of the player it's called for alone, nothing of the game's state:
//! what a map asks is kept here, put on the interface as it's made (again
//! after a load) and saved. The origin frames hidden, the game kept from
//! placing frames, the HUD's scale are `frame_hud`'s; a frame in a hashtable
//! is a number the game's own natives keep.

use crate::cpu::{Call, Cpu, Handler};
use crate::game::features::Native;
use crate::game::{frame_hud, frame_light, frame_scroll, frames, inspector};
use crate::win::{heap, host};
use crate::{hook, mem};
use jass_vm::vm::saved;
use std::sync::{Arc, Mutex};

/// The interface; units chosen by the player, their circles shown (its words,
/// thiscall: the two; off, what's chosen is let go).
pub(super) const GAME_UI: u32 = 0x6FAB_4F80;
const ENABLE_SELECT: u32 = 0x6F2F_9290;
const SELECTS: u32 = 0x2A0;
const CIRCLES: u32 = 0x2A4;
/// The world's frame, the minimap, the portrait.
pub(super) const WORLD: u32 = 0x3BC;
const MINIMAP: u32 = 0x3C0;
pub(super) const PORTRAIT: u32 = 0x3F4;

/// A line of the chat (thiscall: the player's number, the text, to whom: 0
/// all, 1 allies, 2 observers, 3 one; the seconds), the seconds the chat's
/// own stay; its frames, needed. (The game cuts the line at 159 bytes.)
const CHAT_LINE: u32 = 0x6F2F_B480;
const CHAT_SECONDS: u32 = 0x6F93_4218;
const CHAT_NEEDS: [u32; 2] = [0x1AC, 0x3EC];
/// A player by its handle (fastcall), its number.
const PLAYER_OF: u32 = 0x6F3B_D4D0;
const PLAYER_NUMBER: u32 = 0x30;

/// The arrows where units are sent (thiscall: the world's frame; the place,
/// the colour).
const ARROWS: u32 = 0x6F39_0EE0;

/// A picture of the game's files by a path without its extension, .tga then
/// .blp (ECX the path, EDX where its width goes; its height): the pixels'
/// address first; let go (ECX).
const PICTURE: u32 = 0x6F72_7C00;
const PICTURE_FREE: u32 = 0x6F4D_E1B0;
/// The minimap's picture of the ground (`war3mapMap`), 256 by 256 of 4 bytes;
/// 1 with the minimap to be drawn anew.
const GROUND: u32 = 0x17C;
const REDRAW: u32 = 0x61C;
const SIDE: usize = 256;

/// The game's natives of a hashtable's text tags: a number that isn't an
/// agent's handle, as a frame's is.
const SAVE_NUMBER: u32 = 0x6F3C_A5A0;
const LOAD_NUMBER: u32 = 0x6F3C_AE50;

/// What the map asked, none the game's own.
#[derive(Clone, Default, Debug, PartialEq)]
struct Asked {
    select: Option<(bool, bool)>,
    no_arrows: bool,
    ground: String,
    portrait: String,
}

static ASKED: Mutex<Option<Asked>> = Mutex::new(None);
/// The arrows' hook: on while they're off.
static NO_ARROWS: Mutex<Option<hook::Switch>> = Mutex::new(None);

fn asked<R>(f: impl FnOnce(&mut Asked) -> R) -> R {
    f(ASKED.lock().unwrap().get_or_insert_default())
}

fn rd(at: u32) -> u32 {
    if at < 0x1_0000 || !mem::readable(at, 4) { 0 } else { unsafe { mem::read_u32(at) } }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

/// Everything asked put on the interface there is: as it's made.
pub fn settle(cpu: &mut dyn Cpu) {
    let a = asked(|a| a.clone());
    if let Some(s) = a.select {
        put_select(cpu, s);
    }
    if !a.ground.is_empty() {
        put_ground(cpu, &a.ground);
    }
    if !a.portrait.is_empty() {
        put_portrait(cpu, &a.portrait);
    }
}

// Units chosen.

fn put_select(cpu: &mut dyn Cpu, (on, circles): (bool, bool)) {
    let ui = rd(GAME_UI);
    if ui != 0 {
        hook::call_fast(cpu, ENABLE_SELECT, ui, 0, &[on as u32, circles as u32]);
    }
}

fn enable_selections(c: &mut Call) -> u64 {
    let s = (c.arg(0) != 0, c.arg(1) != 0);
    asked(|a| a.select = Some(s));
    put_select(c.cpu, s);
    0
}

/// As it is now (`EnableSelect` changes it too), or as asked before there's
/// an interface.
fn select_now() -> (bool, bool) {
    match rd(GAME_UI) {
        0 => asked(|a| a.select).unwrap_or((true, true)),
        ui => (rd(ui + SELECTS) != 0, rd(ui + CIRCLES) != 0),
    }
}

fn selects(_: &mut Call) -> u64 {
    select_now().0 as u64
}

fn circles(_: &mut Call) -> u64 {
    select_now().1 as u64
}

// The arrows.

fn switch_arrows() {
    let off = asked(|a| a.no_arrows);
    if let Some(s) = NO_ARROWS.lock().unwrap().as_ref() {
        hook::set_switch(s, off);
    }
}

fn enable_arrows(c: &mut Call) -> u64 {
    let on = c.arg(0) != 0;
    asked(|a| a.no_arrows = !on);
    switch_arrows();
    0
}

fn arrows(_: &mut Call) -> u64 {
    !asked(|a| a.no_arrows) as u64
}

// The minimap's ground.

/// A picture of the game's, as big as the minimap's.
fn picture(cpu: &mut dyn Cpu, path: &str) -> Option<Vec<u8>> {
    let at = frames::guest_cstr(path);
    let size = heap::alloc(8);
    let p = hook::call_fast(cpu, PICTURE, at, size, &[size + 4]);
    let (w, h) = (rd(size) as usize, rd(size + 4) as usize);
    heap::free(at);
    heap::free(size);
    let pixels = rd(p);
    let out = (pixels != 0 && w > 0 && h > 0 && w <= 8192 && h <= 8192).then(|| {
        let from = unsafe { mem::slice(pixels, (w * h * 4) as u32) };
        fit(from, w, h)
    });
    if p != 0 {
        hook::call_fast(cpu, PICTURE_FREE, p, 0, &[]);
    }
    out
}

/// A picture made as big as the minimap's: a bigger one's pixel the mean of
/// those it takes the place of, a smaller one's between its nearest.
fn fit(from: &[u8], w: usize, h: usize) -> Vec<u8> {
    // Along a side of `n`: the pixels taken, how much of each.
    let along = |i: usize, n: usize| -> Vec<(usize, f32)> {
        if n >= SIDE {
            let of = i * n / SIDE..((i + 1) * n).div_ceil(SIDE);
            let k = 1.0 / of.len() as f32;
            return of.map(|p| (p, k)).collect();
        }
        let at = ((i as f32 + 0.5) * n as f32 / SIDE as f32 - 0.5).max(0.0);
        let first = at as usize;
        vec![(first, 1.0 - at.fract()), ((first + 1).min(n - 1), at.fract())]
    };
    let across: Vec<_> = (0..SIDE).map(|x| along(x, w)).collect();
    let mut out = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        let down = along(y, h);
        for across in &across {
            for b in 0..4 {
                let sum: f32 = down.iter().flat_map(|&(y, q)| across.iter().map(move |&(x, p)| (y * w + x, p * q))).map(|(i, k)| from[i * 4 + b] as f32 * k).sum();
                out.push(sum.round() as u8);
            }
        }
    }
    out
}

fn put_ground(cpu: &mut dyn Cpu, path: &str) -> bool {
    let ui = rd(GAME_UI);
    let map = if ui == 0 { 0 } else { rd(ui + MINIMAP) };
    let ground = rd(rd(map + GROUND));
    if map == 0 || ground == 0 {
        return false;
    }
    let Some(p) = picture(cpu, path) else { return false };
    unsafe { mem::write(ground, &p) };
    wr(map + REDRAW, 1);
    true
}

/// The script's picture put on a minimap made anew.
pub(super) fn ground_again(cpu: &mut dyn Cpu) {
    let path = asked(|a| a.ground.clone());
    if !path.is_empty() {
        put_ground(cpu, &path);
    }
}

fn change_ground(c: &mut Call) -> u64 {
    let id = c.arg(0);
    let path = frames::text(c.cpu, id);
    let done = !path.is_empty() && if frames::no_ui() { picture(c.cpu, &path).is_some() } else { put_ground(c.cpu, &path) };
    if done {
        asked(|a| a.ground = path);
    } else {
        log::warn!("BlzChangeMinimapTerrainTex: {path:?}: no such texture in the game's files");
    }
    done as u64
}

// The portrait's light.

fn put_portrait(cpu: &mut dyn Cpu, file: &str) {
    let ui = rd(GAME_UI);
    if ui != 0 && rd(ui + PORTRAIT) != 0 {
        frame_light::set_model(cpu, rd(ui + PORTRAIT), file, rd(ui + WORLD));
    }
}

fn portrait_light(c: &mut Call) -> u64 {
    let id = c.arg(0);
    let file = frames::text(c.cpu, id);
    if !file.is_empty() && !matches!(inspector::has_model(c.cpu, &file), Ok(true)) {
        log::warn!("SetPortraitLight: {file:?}: no such model in the game's files");
        return 0;
    }
    put_portrait(c.cpu, &file);
    asked(|a| a.portrait = file);
    0
}

// The chat.

fn chat(c: &mut Call) -> u64 {
    let [who, to, id, ..] = c.args();
    let p = if who == 0 { 0 } else { hook::call_fast(c.cpu, PLAYER_OF, who, 0, &[]) };
    let ui = rd(GAME_UI);
    if p == 0 || id == 0 || ui == 0 || CHAT_NEEDS.iter().any(|at| rd(ui + at) == 0) {
        return 0;
    }
    let said = frames::bytes(c.cpu, id);
    let at = frames::guest_cstr(&said);
    hook::call_fast(c.cpu, CHAT_LINE, ui, 0, &[rd(p + PLAYER_NUMBER), at, to, rd(CHAT_SECONDS)]);
    heap::free(at);
    0
}

// The window: pixels are the mouse's (`BlzGetMouseScreenPosX`), from the top
// left; a frame's places from the bottom left, 0.8 by 0.6 the whole of it.

fn pixel(v: f32, size: f32) -> u64 {
    if v.is_finite() && size > 0.0 { (v * size).round() as i32 as u32 as u64 } else { 0 }
}

fn to_pixel_x(c: &mut Call) -> u64 {
    pixel(f32::from_bits(rd(c.arg(0))) / 0.8, frames::client().0)
}

fn to_pixel_y(c: &mut Call) -> u64 {
    pixel(1.0 - f32::from_bits(rd(c.arg(0))) / 0.6, frames::client().1)
}

fn from_pixel_x(c: &mut Call) -> u64 {
    let w = frames::client().0;
    (if w > 0.0 { c.arg(0) as i32 as f32 / w * 0.8 } else { 0.0 }).to_bits() as u64
}

fn from_pixel_y(c: &mut Call) -> u64 {
    let h = frames::client().1;
    (if h > 0.0 { (1.0 - c.arg(0) as i32 as f32 / h) * 0.6 } else { 0.0 }).to_bits() as u64
}

fn client_active(_: &mut Call) -> u64 {
    host::active() as u64
}

// Text areas, hashtables.

fn auto_scroll(c: &mut Call) -> u64 {
    let [f, on, ..] = c.args();
    if frames::frame(c.cpu, f).is_some_and(|(p, _)| inspector::is_a(p, "CTextArea")) {
        frame_scroll::follow(f, on != 0);
    }
    0
}

pub(super) fn save_frame(c: &mut Call) -> u64 {
    let [table, parent, child, frame, ..] = c.args();
    if frame == 0 { 0 } else { c.cpu.call(SAVE_NUMBER, &[table, parent, child, frame]) as u64 }
}

pub(super) fn load_frame(c: &mut Call) -> u64 {
    let [table, parent, child, ..] = c.args();
    c.cpu.call(LOAD_NUMBER, &[table, parent, child]) as u64
}

// Words.

/// The animations by `animtype`, Reforged's `ANIM_TYPE_...`.
const ANIMATIONS: &[&str] = &["birth", "death", "decay", "dissipate", "stand", "walk", "attack", "morph", "sleep", "spell", "portrait"];

fn animation(c: &mut Call) -> u64 {
    let name = ANIMATIONS.get(c.arg(0) as usize).copied().unwrap_or("");
    frames::give_string(c.cpu, name)
}

/// A language's locale by its text: its letters, then the commonest of its
/// little words.
pub(super) fn locale_of(text: &str) -> &'static str {
    let count = |from: u32, to: u32| text.chars().filter(|c| (from..=to).contains(&(*c as u32))).count();
    let letters = text.chars().filter(|c| c.is_alphabetic()).count().max(1);
    let many = |n: usize| n * 5 > letters;
    if many(count(0x400, 0x4FF)) {
        return "ruRU";
    }
    if many(count(0xAC00, 0xD7A3)) {
        return "koKR";
    }
    let han = count(0x4E00, 0x9FFF);
    if many(count(0x3040, 0x30FF)) || han > 0 && count(0x3040, 0x30FF) * 5 > han {
        return "jaJP";
    }
    if many(han) {
        let of = |all: &str| text.chars().filter(|c| all.contains(*c)).count();
        return if of("們這說單個時對會來戰魔獸") > of("们这说单个时对会来战魔兽") { "zhTW" } else { "zhCN" };
    }
    const WORDS: &[(&str, &[&str])] = &[
        ("enUS", &["the", "and", "you", "your", "is", "of", "to"]),
        ("deDE", &["der", "die", "das", "und", "sie", "ist", "nicht"]),
        ("frFR", &["les", "des", "vous", "est", "une", "et", "votre"]),
        ("esES", &["los", "las", "el", "una", "es", "puedes", "tus"]),
        ("itIT", &["il", "gli", "della", "che", "sono", "è", "tuoi"]),
        ("plPL", &["się", "nie", "jest", "na", "są", "aby", "twoje"]),
        ("csCZ", &["se", "je", "že", "vaše", "jsou", "nebo", "pro"]),
    ];
    let lower = text.to_lowercase();
    let mut counts = [0usize; 7];
    for word in lower.split(|c: char| !c.is_alphabetic()) {
        for (i, (_, words)) in WORDS.iter().enumerate() {
            counts[i] += words.contains(&word) as usize;
        }
    }
    let most = (0..counts.len()).rev().max_by_key(|&i| counts[i]).unwrap_or(0);
    WORDS[most].0
}

/// The locale of the game's files: its hints' language.
fn locale(c: &mut Call) -> u64 {
    let l = locale_now(c.cpu);
    frames::give_string(c.cpu, l)
}

/// The language of the game's files.
pub(super) fn locale_now(cpu: &mut dyn Cpu) -> &'static str {
    static FOUND: Mutex<Option<&'static str>> = Mutex::new(None);
    let had = *FOUND.lock().unwrap();
    had.unwrap_or_else(|| {
        let l = file(cpu, "UI\\TipStrings.txt").map_or("enUS", |t| locale_of(&String::from_utf8_lossy(&t)));
        *FOUND.lock().unwrap() = Some(l);
        log::info!("the game's files are {l}");
        l
    })
}

/// A file of the game's, whole (Storm's SFileLoadFile, SFileUnloadFile).
pub(super) fn file(cpu: &mut dyn Cpu, name: &str) -> Option<Vec<u8>> {
    let storm = crate::loader::find("storm.dll")?;
    let (load, unload) = (crate::loader::export(storm, "#279")?, crate::loader::export(storm, "#280")?);
    let at = frames::guest_cstr(name);
    let out = heap::alloc(8);
    unsafe { mem::write(out, &[0; 8]) };
    let ok = cpu.call(load, &[at, out, out + 4, 0, 0]);
    let (buffer, size) = (rd(out), rd(out + 4));
    heap::free(at);
    heap::free(out);
    if ok == 0 || buffer == 0 {
        return None;
    }
    let bytes = unsafe { mem::slice(buffer, size) }.to_vec();
    cpu.call(unload, &[buffer]);
    Some(bytes)
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    *ASKED.lock().unwrap() = None;
    switch_arrows();
    frame_hud::forget();
    frame_scroll::forget();
}

pub fn install(cpu: &mut dyn Cpu) {
    let handler: Handler = Arc::new(|_: &mut Call| 0);
    match hook::switchable(cpu, ARROWS, 8, handler, false) {
        Ok(s) => *NO_ARROWS.lock().unwrap() = Some(s),
        Err(e) => log::error!("the arrows at {ARROWS:#x}: {e}"),
    }
}

pub fn save(w: &mut Vec<u8>) {
    let mut a = asked(|a| a.clone());
    if a.select.is_some() {
        a.select = Some(select_now());
    }
    let (on, circles) = a.select.unwrap_or_default();
    for b in [a.select.is_some(), on, circles, a.no_arrows] {
        saved::u32(w, b as u32);
    }
    saved::bytes(w, a.ground.as_bytes());
    saved::bytes(w, a.portrait.as_bytes());
    frame_hud::save(w);
    frame_scroll::save(w);
}

pub fn load(_cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let mut b = || r.u32().map(|v| v != 0);
    let (some, on, circles, no_arrows) = (b()?, b()?, b()?, b()?);
    let mut text = || r.bytes().map(|b| String::from_utf8_lossy(b).into_owned());
    let (ground, portrait) = (text()?, text()?);
    *ASKED.lock().unwrap() = Some(Asked { select: some.then_some((on, circles)), no_arrows, ground, portrait });
    switch_arrows();
    frame_hud::load(r)?;
    frame_scroll::load(r)
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzChangeMinimapTerrainTex", signature: "(S)B", handler: change_ground },
    Native { name: "BlzDisplayChatMessage", signature: "(Hplayer;IS)V", handler: chat },
    Native { name: "BlzEnableSelections", signature: "(BB)V", handler: enable_selections },
    Native { name: "BlzIsSelectionEnabled", signature: "()B", handler: selects },
    Native { name: "BlzIsSelectionCircleEnabled", signature: "()B", handler: circles },
    Native { name: "BlzEnableTargetIndicator", signature: "(B)V", handler: enable_arrows },
    Native { name: "BlzIsTargetIndicatorEnabled", signature: "()B", handler: arrows },
    Native { name: "BlzFrameToPixelX", signature: "(R)I", handler: to_pixel_x },
    Native { name: "BlzFrameToPixelY", signature: "(R)I", handler: to_pixel_y },
    Native { name: "BlzPixelToFrameX", signature: "(I)R", handler: from_pixel_x },
    Native { name: "BlzPixelToFrameY", signature: "(I)R", handler: from_pixel_y },
    Native { name: "BlzGetAnimName", signature: "(Hanimtype;)S", handler: animation },
    Native { name: "BlzGetLocale", signature: "()S", handler: locale },
    Native { name: "BlzIsLocalClientActive", signature: "()B", handler: client_active },
    Native { name: "BlzTextAreaFrameSetAutoScroll", signature: "(Hframehandle;B)V", handler: auto_scroll },
    Native { name: "SaveFrameHandle", signature: "(Hhashtable;IIHframehandle;)B", handler: save_frame },
    Native { name: "LoadFrameHandle", signature: "(Hhashtable;II)Hframehandle;", handler: load_frame },
    Native { name: "SetPortraitLight", signature: "(S)V", handler: portrait_light },
    Native { name: "BlzHideOriginFrames", signature: "(B)V", handler: frame_hud::hide_origin_frames },
    Native { name: "BlzEnableUIAutoPosition", signature: "(B)V", handler: frame_hud::enable_auto_position },
    Native { name: "BlzSetHUDScale", signature: "(I)V", handler: frame_hud::set_scale },
    Native { name: "BlzGetHUDScale", signature: "()R", handler: frame_hud::get_scale },
    Native { name: "BlzLockHUDScale", signature: "()V", handler: frame_hud::lock_scale },
    Native { name: "BlzUnlockHUDScale", signature: "()V", handler: frame_hud::lock_scale },
];

#[cfg(test)]
#[path = "reforged_interface.test.rs"]
mod tests;
