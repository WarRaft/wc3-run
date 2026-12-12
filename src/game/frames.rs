//! The UI's frames for a map's script: Reforged's natives (`BlzGetOriginFrame`,
//! `BlzFrameSetPoint`, `BlzFrameSetText`, `BlzFrameSetTexture`,
//! `BlzFrameSetModel` ...: text, textures and models as Edit UI sets them,
//! `src/game/inspector.rs`; a map's own frames of its FDF: `BlzLoadTOCFile`,
//! `BlzCreateFrame` ...), UjAPI's origin frames where Reforged has none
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
/// A TOC's FDF files read into the tables of frame definitions
/// (fastcall: the file, the table of strings; the table of frames, the
/// status), the tables kept: what the
/// engine's start calls (+0x5c8510) after clearing them.
const LOAD_TOC: u32 = 0x6F5D_8DE0;
const FDF_STRINGS: u32 = 0x6FAC_D214;
const FDF_FRAMES: u32 = 0x6FAC_D264;
/// A frame made of its definition by name: a CFrame's (fastcall: the
/// name, the parent; unused, the priority, the context) and a
/// CSimpleFrame's (the name, the parent; the context). Each registers it
/// (and its children) by name and context, as the game's are found.
const CREATE_FRAME: u32 = 0x6F5C_9560;
const CREATE_SIMPLE_FRAME: u32 = 0x6F5C_9610;
/// CGameUI's root of simple frames (the console's parent).
const SIMPLE_ROOT: u32 = 0x428;

/// How a frame is found.
#[derive(Clone, PartialEq)]
enum Ref {
    Origin(u32, u32),
    Name(String, u32),
}

/// Frames by number. A number is what the frame is, not when it was
/// asked for: an origin frame's from its kind and index, a named one's
/// from its name and context (the next free one on a clash, which two
/// names in one map hardly make): asked for in one player's game alone,
/// it shifts no other's number.
static FRAMES: std::sync::Mutex<std::collections::BTreeMap<u32, Ref>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Origin frames' numbers: 1 + kind * 256 + index (kinds under 64).
const NAMED: u32 = 0x1_0000;

fn number(r: Ref) -> u64 {
    let mut f = FRAMES.lock().unwrap();
    let mut n = match &r {
        // Not kept: its number says which.
        Ref::Origin(k, i) if *k < 64 && *i < 256 => return (1 + k * 256 + i) as u64,
        Ref::Origin(..) => return 0,
        Ref::Name(name, ctx) => {
            // FNV-1a of the name, then the context.
            let mut h: u32 = 0x811C_9DC5;
            for b in name.bytes().chain(ctx.to_le_bytes()) {
                h = (h ^ b as u32).wrapping_mul(0x0100_0193);
            }
            NAMED + h % (0x10_0000 - NAMED)
        }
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
pub const ORIGIN_KINDS: &[u32] = &[0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 16, 17, 23, 26, 27, 28, 31, 32, 33];

/// The frame and whether it's a CFrame (its layout at +0xB4).
fn origin(kind: u32, i: u32) -> Option<(u32, bool)> {
    let ui = rd(GAME_UI);
    if ui == 0 || !ORIGIN_KINDS.contains(&kind) {
        return None;
    }
    let w = |k: u32| rd(ui + 4 * k);
    // A button of a panel (the command card, the hero bar): its rows.
    let panel = |bar: u32, row: u32, col: u32| rd(rd(rd(bar + 0x154) + 16 * row + 8) + 4 * col);
    let hero = |i: u32| panel(w(247), i, 0);
    let system = |i: u32| [78, 76, 77, 88].get(i as usize).map(|k| rd(w(244) + 4 * k));
    let (p, complex) = match kind {
        0 => (ui, true),
        1 if i < 12 => (panel(w(242), i / 4, i % 4), false),
        2 => (w(247), false),
        3 => (hero(i), false),
        4 => (rd(hero(i) + 115 * 4), false),
        5 => (rd(hero(i) + 116 * 4), false),
        7 if i < 6 => (rd(rd(rd(w(241) + 82 * 4) + 76 * 4) + 4 * (2 * i + 1)), false),
        8 => (w(240), true),
        9 if i < 5 => (w(258 + i), false),
        10 | 32 => (system(i)?, false),
        16 => (w(253), true),
        17 => (w(239), true),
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

fn text(cpu: &mut dyn Cpu, id: u32) -> String {
    let p = cpu.call(STRING_TEXT, &[id]);
    if p == 0 { String::new() } else { unsafe { mem::read_cstr(p) } }
}

fn guest_cstr(s: &str) -> u32 {
    let a = crate::win::heap::alloc(s.len() as u32 + 1);
    unsafe {
        mem::write(a, s.as_bytes());
        mem::write(a + s.len() as u32, &[0]);
    }
    a
}

/// Simple frames' Strings and Textures found by name: the UI they were
/// found on, the region.
static REGIONS: std::sync::Mutex<std::collections::BTreeMap<String, (u32, u32)>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

fn by_name(cpu: &mut dyn Cpu, name: &str, ctx: u32) -> Option<(u32, bool)> {
    let s = guest_cstr(name);
    let f = hook::call_fast(cpu, FRAME_BY_NAME, s, ctx, &[]);
    let r = if f != 0 {
        Some((f, true))
    } else {
        let f = hook::call_fast(cpu, SIMPLE_FRAME_BY_NAME, s, ctx, &[]);
        (f != 0).then_some((f, false))
    };
    crate::win::heap::free(s);
    // A simple frame's String or Texture (not a frame: its FDF name its
    // own, +0x84), as Reforged finds it: by the frame tree, kept while
    // the UI is the same (context 0: theirs).
    r.or_else(|| {
        if ctx != 0 {
            return None;
        }
        let ui = rd(GAME_UI);
        let mut kept = REGIONS.lock().unwrap();
        if let Some(&(at, f)) = kept.get(name)
            && at == ui
        {
            return Some((f, false));
        }
        let f = crate::game::inspector::region_named(name)?;
        kept.insert(name.to_string(), (ui, f));
        Some((f, false))
    })
}

/// A framehandle's frame now.
fn frame(cpu: &mut dyn Cpu, h: u32) -> Option<(u32, bool)> {
    // An origin frame's number says which (a save's too, the table empty).
    let r = if (1..NAMED).contains(&h) { Ref::Origin((h - 1) / 256, (h - 1) % 256) } else { FRAMES.lock().unwrap().get(&h)?.clone() };
    match r {
        Ref::Origin(k, i) => origin(k, i),
        Ref::Name(n, ctx) => by_name(cpu, &n, ctx),
    }
}

fn layout(cpu: &mut dyn Cpu, h: u32) -> Option<u32> {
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
    /// What of it's held against the game's changes (`FrameHold`,
    /// `holds`).
    hold: u32,
}

static STATES: std::sync::Mutex<std::collections::BTreeMap<u32, State>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
/// The GameUI the states were last put on: another (the UI made again)
/// gets them all again.
static PUT_ON: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A status for the FDF reader (CFrameDefStatus's place): its vtable's
/// +0xC the log (this, level, format, ...: printf's %s and numbers),
/// each said to `say`; any other slot said in the log when called.
pub fn fdf_status(cpu: &mut dyn Cpu, say: std::sync::Arc<dyn Fn(u32, String) + Send + Sync>) -> Result<u32, String> {
    let vtable = crate::win::heap::alloc(16 * 4);
    for slot in 0..16u32 {
        let h: crate::cpu::Handler = if slot == 3 {
            let say = say.clone();
            std::sync::Arc::new(move |c: &mut Call| {
                let format = unsafe { mem::read_cstr(c.arg(2)) };
                let mut out = String::new();
                let (mut next, mut chars) = (3u32, format.chars().peekable());
                while let Some(ch) = chars.next() {
                    if ch != '%' {
                        out.push(ch);
                        continue;
                    }
                    let mut spec = String::new();
                    while let Some(&n) = chars.peek() {
                        chars.next();
                        if n.is_ascii_alphabetic() || n == '%' {
                            spec.push(n);
                            break;
                        }
                    }
                    match spec.as_str() {
                        "%" => out.push('%'),
                        "s" => {
                            let p = c.arg(next);
                            next += 1;
                            out += &if p == 0 { "(null)".to_string() } else { unsafe { mem::read_cstr(p) } };
                        }
                        _ => {
                            out += &(c.arg(next) as i32).to_string();
                            next += 1;
                        }
                    }
                }
                say(c.arg(1), out);
                0
            })
        } else {
            std::sync::Arc::new(move |_c: &mut Call| {
                log::info!("fdf: the status's slot {slot} called");
                0
            })
        };
        let t = cpu.thunk(0, h).map_err(|e| e.to_string())?;
        unsafe { mem::write_u32(vtable + slot * 4, t) };
    }
    let status = crate::win::heap::alloc(64);
    unsafe { mem::write_u32(status, vtable) };
    Ok(status)
}

/// The status a map's TOC is read with: what the game says in wc3-run's
/// log (the game writes its own nowhere a map's maker sees).
fn toc_status(cpu: &mut dyn Cpu) -> u32 {
    static STATUS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    match STATUS.load(std::sync::atomic::Ordering::Relaxed) {
        0 => {
            let s = fdf_status(cpu, std::sync::Arc::new(|_, out: String| log::warn!("FDF: {}", out.trim_end()))).unwrap_or_else(|e| {
                log::error!("frames: the FDF status: {e}");
                0
            });
            STATUS.store(s, std::sync::atomic::Ordering::Relaxed);
            s
        }
        s => s,
    }
}

/// What the script made of the UI, in order: TOCs loaded, frames made
/// and destroyed. Made again on the UI made again (a load), saved.
#[derive(Clone)]
enum Made {
    Toc(String),
    /// A frame by its definition's name: its owner (a framehandle), its
    /// priority, its context, whether a simple frame.
    Frame { name: String, owner: u32, priority: u32, ctx: u32, simple: bool },
    Destroyed(u32),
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
            let status = toc_status(cpu);
            let s = guest_cstr(file);
            let r = hook::call_fast(cpu, LOAD_TOC, s, FDF_STRINGS, &[FDF_FRAMES, status]);
            crate::win::heap::free(s);
            if r != 0 {
                TOCS.lock().unwrap().insert(file.clone());
            } else {
                log::warn!("frames: {file}: not read");
            }
            r != 0
        }
        Made::Frame { name, owner, priority, ctx, simple } => {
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
            let s = guest_cstr(name);
            let f = if *simple { hook::call_fast(cpu, CREATE_SIMPLE_FRAME, s, parent, &[*ctx]) } else { hook::call_fast(cpu, CREATE_FRAME, s, parent, &[0, *priority, *ctx]) };
            crate::win::heap::free(s);
            if f == 0 {
                log::warn!("frames: {name}: no {} of that name (a TOC's FDF not loaded?)", if *simple { "simple frame" } else { "frame" });
            }
            f != 0
        }
        Made::Destroyed(h) => {
            let Some((p, complex)) = frame(cpu, *h) else { return false };
            if region(p) {
                log::warn!("frames: a {} isn't destroyed itself (its frame is)", crate::game::inspector::class(p));
                return false;
            }
            // Its deleting destructor (as a frame failed is deleted).
            let d = rd(rd(p) + if complex { 0xD8 } else { 0x08 });
            if d != 0 {
                hook::call_fast(cpu, d, p, 0, &[1]);
            }
            d != 0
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
    if let Some((p, _)) = frame(cpu, h) {
        let said = |r: Result<(), String>, what: &str| {
            if let Err(e) = r {
                log::warn!("frames: {what}: {e}");
            }
        };
        if let Some(t) = &s.text {
            said(crate::game::inspector::set_text(cpu, p, t), "BlzFrameSetText");
        }
        if let Some((file, blend)) = &s.texture {
            let field = match crate::game::inspector::class(p).as_str() {
                "CBackdropFrame" => "BackdropBackground",
                c if crate::game::inspector::button(c) => "NormalTexture",
                _ => "File",
            };
            said(crate::game::inspector::set_textures(cpu, p, &[(field, file)], Some(*blend)), "BlzFrameSetTexture");
        }
        if let Some((file, camera)) = &s.model {
            said(crate::game::inspector::set_model(cpu, p, file, *camera), "BlzFrameSetModel");
        }
    }
    if let (Some(show), Some((p, complex))) = (s.visible, frame(cpu, h)) {
        show_or_hide(cpu, p, complex, show);
    }
}

/// A frame shown or hidden (not a String's or Texture's: they have none
/// of their own).
fn show_or_hide(cpu: &mut dyn Cpu, p: u32, complex: bool, show: bool) {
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
}

/// A frame's hold on the UI's frame (one more: what's held stays).
fn hold_again(cpu: &mut dyn Cpu, h: u32, what: u32) {
    if what != 0
        && let Some((p, complex)) = frame(cpu, h)
    {
        crate::game::holds::hold(cpu, p, complex, what);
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
        let made = MADE.lock().unwrap().clone();
        for m in &made {
            make(cpu, m);
        }
    }
    for (h, s) in &all {
        put(cpu, *h, s);
    }
    for (h, s) in &all {
        hold_again(cpu, *h, s.hold);
    }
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

/// Hooks the UI's making (once Game.dll is loaded): the script's frames
/// put on it as it's made (after its constructor; again, all of them,
/// after its dialogs are), before the game draws or changes it.
pub fn install(cpu: &mut dyn Cpu) {
    crate::game::holds::install_traced(cpu);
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
    }
    put(cpu, h, &one);
}

/// The frames' numbers and states, for a save.
pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    let names: Vec<(u32, Ref)> = FRAMES.lock().unwrap().iter().map(|(n, r)| (*n, r.clone())).collect();
    saved::u32(w, names.len() as u32);
    for (n, r) in names {
        saved::u32(w, n);
        let Ref::Name(name, ctx) = r else { unreachable!("origin frames aren't in the table") };
        saved::bytes(w, name.as_bytes());
        saved::u32(w, ctx);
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
        saved::u32(w, s.text.is_some() as u32 | (s.texture.is_some() as u32) << 1 | (s.model.is_some() as u32) << 2);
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
        saved::u32(w, s.hold);
    }
    saved::u32(w, CURSOR.load(std::sync::atomic::Ordering::Relaxed));
    // What it made: each its kind, then its own.
    let made = MADE.lock().unwrap();
    saved::u32(w, made.len() as u32);
    for m in made.iter() {
        match m {
            Made::Toc(file) => {
                saved::u32(w, 0);
                saved::bytes(w, file.as_bytes());
            }
            Made::Frame { name, owner, priority, ctx, simple } => {
                saved::u32(w, 1 + *simple as u32);
                saved::bytes(w, name.as_bytes());
                for v in [*owner, *priority, *ctx] {
                    saved::u32(w, v);
                }
            }
            Made::Destroyed(h) => {
                saved::u32(w, 3);
                saved::u32(w, *h);
            }
        }
    }
}

/// The frames of a save: put on the game's UI as the script next runs.
pub fn load(r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    let mut names = std::collections::BTreeMap::new();
    for _ in 0..r.u32()? {
        let n = r.u32()?;
        let name = String::from_utf8_lossy(r.bytes()?).into_owned();
        names.insert(n, Ref::Name(name, r.u32()?));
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
        s.hold = r.u32()?;
        states.insert(h, s);
    }
    let cursor = r.u32()?;
    let mut made = Vec::new();
    for _ in 0..r.u32()? {
        made.push(match r.u32()? {
            0 => Made::Toc(String::from_utf8_lossy(r.bytes()?).into_owned()),
            k @ (1 | 2) => {
                let name = String::from_utf8_lossy(r.bytes()?).into_owned();
                Made::Frame { name, owner: r.u32()?, priority: r.u32()?, ctx: r.u32()?, simple: k == 2 }
            }
            3 => Made::Destroyed(r.u32()?),
            k => return Err(format!("frames: a thing made of kind {k}")),
        });
    }
    *MADE.lock().unwrap() = made;
    MADE_ON.store(0, std::sync::atomic::Ordering::Relaxed);
    *FRAMES.lock().unwrap() = names;
    *STATES.lock().unwrap() = states;
    CURSOR.store(cursor, std::sync::atomic::Ordering::Relaxed);
    PUT_ON.store(0, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

/// A new game: no frames of the last.
pub fn forget() {
    FRAMES.lock().unwrap().clear();
    STATES.lock().unwrap().clear();
    REGIONS.lock().unwrap().clear();
    MADE.lock().unwrap().clear();
    MADE_ON.store(0, std::sync::atomic::Ordering::Relaxed);
    crate::game::holds::clear();
    CURSOR.store(0, std::sync::atomic::Ordering::Relaxed);
    PUT_ON.store(0, std::sync::atomic::Ordering::Relaxed);
}

fn convert(c: &mut Call) -> u64 {
    c.arg(0) as u64
}

fn get_origin_frame(c: &mut Call) -> u64 {
    let (kind, i) = (c.arg(0), c.arg(1));
    if origin(kind, i).is_none() && rd(GAME_UI) != 0 {
        return 0;
    }
    number(Ref::Origin(kind, i))
}

fn get_frame_by_name(c: &mut Call) -> u64 {
    let (id, ctx) = (c.arg(0), c.arg(1));
    let name = text(c.cpu, id);
    if by_name(c.cpu, &name, ctx).is_none() {
        return 0;
    }
    number(Ref::Name(name, ctx))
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
        *s = State { cleared: true, size: s.size, visible: s.visible, ..State::default() };
    });
    0
}

fn set_all_points(c: &mut Call) -> u64 {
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
    STATES.lock().unwrap().entry(f).or_default().size = None;
    change(c.cpu, f, |s| s.size = Some(size));
    0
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
    // Put each time (the game may change it itself: a count, a name).
    STATES.lock().unwrap().entry(f).or_default().text = None;
    change(c.cpu, f, |s| s.text = Some(t));
    0
}

fn get_text(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    let t = frame(c.cpu, f).and_then(|(p, _)| crate::game::inspector::text_of(p)).unwrap_or_default();
    let s = guest_cstr(&t);
    let id = hook::call_fast(c.cpu, STRING_OF, s, 0, &[]);
    crate::win::heap::free(s);
    id as u64
}

fn set_texture(c: &mut Call) -> u64 {
    // (Its flag, Reforged's tiling, not had here.)
    let [f, id, _flag, blend, ..] = c.args();
    let file = text(c.cpu, id);
    STATES.lock().unwrap().entry(f).or_default().texture = None;
    change(c.cpu, f, |s| s.texture = Some((file, blend != 0)));
    0
}

fn set_model(c: &mut Call) -> u64 {
    let [f, id, camera, ..] = c.args();
    let file = text(c.cpu, id);
    STATES.lock().unwrap().entry(f).or_default().model = None;
    change(c.cpu, f, |s| s.model = Some((file, camera)));
    0
}

fn is_visible(c: &mut Call) -> u64 {
    let f = c.arg(0);
    settle(c.cpu);
    // A CFrame's own (its +0xB0's bit 0: hidden), a CSimpleFrame's
    // (+0x94: shown); a String or Texture: its frame's.
    match frame(c.cpu, f) {
        Some((p, true)) => (rd(p + 0xB0) & 1 == 0) as u64,
        Some((p, false)) if region(p) => 1,
        Some((p, false)) => (rd(p + 0x94) != 0) as u64,
        None => 0,
    }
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
        MADE.lock().unwrap().push(m);
    }
    ok
}

fn load_toc(c: &mut Call) -> u64 {
    let id = c.arg(0);
    let file = text(c.cpu, id);
    made(c.cpu, Made::Toc(file)) as u64
}

/// A frame made: its number its name's and context's (as
/// `BlzGetFrameByName` finds it, a child of its definition's too).
fn create(c: &mut Call, simple: bool) -> u64 {
    let id = c.arg(0);
    let name = text(c.cpu, id);
    let (owner, priority, ctx) = if simple { (c.arg(1), 0, c.arg(2)) } else { (c.arg(1), c.arg(2), c.arg(3)) };
    if !made(c.cpu, Made::Frame { name: name.clone(), owner, priority, ctx, simple }) {
        return 0;
    }
    number(Ref::Name(name, ctx))
}

fn create_frame(c: &mut Call) -> u64 {
    create(c, false)
}

fn create_simple_frame(c: &mut Call) -> u64 {
    create(c, true)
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
    if made(c.cpu, Made::Destroyed(f)) {
        STATES.lock().unwrap().remove(&f);
    }
    0
}

fn enable_cursor(c: &mut Call) -> u64 {
    let show = c.arg(0) != 0;
    settle(c.cpu);
    CURSOR.store(if show { 2 } else { 1 }, std::sync::atomic::Ordering::Relaxed);
    put_cursor(c.cpu, show);
    0
}

fn client_width(_: &mut Call) -> u64 {
    real(WINDOW_WIDTH) as i32 as u32 as u64
}

fn client_height(_: &mut Call) -> u64 {
    real(WINDOW_HEIGHT) as i32 as u32 as u64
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
    Native { name: "BlzFrameIsVisible", signature: "(Hframehandle;)B", handler: is_visible },
    Native { name: "FrameHold", signature: "(Hframehandle;IB)V", handler: frame_hold },
    Native { name: "BlzLoadTOCFile", signature: "(S)B", handler: load_toc },
    Native { name: "BlzCreateFrame", signature: "(SHframehandle;II)Hframehandle;", handler: create_frame },
    Native { name: "BlzCreateSimpleFrame", signature: "(SHframehandle;I)Hframehandle;", handler: create_simple_frame },
    Native { name: "BlzDestroyFrame", signature: "(Hframehandle;)V", handler: destroy_frame },
    Native { name: "BlzEnableCursor", signature: "(B)V", handler: enable_cursor },
    Native { name: "BlzGetLocalClientWidth", signature: "()I", handler: client_width },
    Native { name: "BlzGetLocalClientHeight", signature: "()I", handler: client_height },
];
