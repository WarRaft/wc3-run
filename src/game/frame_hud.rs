//! The game's own interface as a whole (`BlzHideOriginFrames`,
//! `BlzEnableUIAutoPosition`, `BlzSetHUDScale`): on the frames' own parts
//! (`frames`, `holds`, `frame_looks`).
//!
//! - Hidden: the frames of [`HIDDEN`] and the console's art, held so against
//!   the game (it shows them itself as what's chosen changes). One the script
//!   shows itself meanwhile is shown; shown again, each is as the game (or the
//!   script) wanted it last.
//! - Places kept: a frame the script has placed is held where it is against
//!   the game's own placing.
//! - Scale: the console (its root is as wide as the screen, what's in it stands
//!   by its sides, top and bottom) made narrower about the middle, everything
//!   in it as many times smaller, those by the screen's sides moved with it;
//!   the world then has the whole window.

use crate::cpu::{Call, Cpu};
use crate::game::{frame_looks, frame_values, frames, holds, inspector};
use crate::{hook, mem};
use jass_vm::vm::saved;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// The interface; the console's root.
const GAME_UI: u32 = 0x6FAB_4F80;
const CONSOLE: u32 = 0x428;

/// The origin frames hidden together: a kind, how many: the hero bar, the
/// minimap, its buttons, the portrait, the clock, the info bar, the resource
/// bar, the upper buttons, the idle workers.
const HIDDEN: &[(u32, u32)] = &[(2, 1), (8, 1), (9, 5), (16, 1), (23, 1), (26, 1), (28, 1), (31, 1), (33, 1)];

/// What was hidden, and as it was.
#[derive(Default)]
struct Was {
    ui: u32,
    frames: Vec<(u32, bool, bool)>,
    art: Vec<(u32, u8)>,
    texts: Vec<(u32, String)>,
}

static WAS: Mutex<Option<Was>> = Mutex::new(None);
static HIDE: AtomicBool = AtomicBool::new(false);
static KEEP: AtomicBool = AtomicBool::new(false);
/// The scale, hundredths.
static SCALE: AtomicU32 = AtomicU32::new(100);
/// The minimap's placed by the script, its picture not yet.
static MOVED: AtomicBool = AtomicBool::new(false);

fn rd(at: u32) -> u32 {
    if at < 0x1_0000 || !mem::readable(at, 4) { 0 } else { unsafe { mem::read_u32(at) } }
}

/// Whether the script's placed frames are kept where they are.
pub fn keeps_places() -> bool {
    KEEP.load(Ordering::Relaxed)
}

/// Whether the script has hidden the game's interface.
pub fn hidden() -> bool {
    HIDE.load(Ordering::Relaxed)
}

/// All of it put on the interface there is: as it's made.
pub fn settle(cpu: &mut dyn Cpu) {
    if let Some((map, complex)) = frames::origin(MINIMAP, 0)
        && frames::placed_by_script(cpu, map, complex)
    {
        MOVED.store(true, Ordering::Relaxed);
    }
    if SCALE.load(Ordering::Relaxed) != 100 {
        put_scale(cpu);
    }
    if HIDE.load(Ordering::Relaxed) {
        hide(cpu);
    }
    if keeps_places() {
        frames::hold_places(cpu, true);
    }
}

/// The console's own pictures and texts (not those of the frames in it).
fn art(ui: u32) -> Vec<u32> {
    frame_values::regions_of(rd(ui + CONSOLE))
}

fn hide(cpu: &mut dyn Cpu) {
    let ui = rd(GAME_UI);
    let mut was = WAS.lock().unwrap();
    if ui == 0 || was.as_ref().is_some_and(|w| w.ui == ui) {
        return;
    }
    let mut w = Was { ui, ..Default::default() };
    for &(kind, n) in HIDDEN {
        for i in 0..n {
            if let Some((p, complex)) = frames::origin(kind, i) {
                w.frames.push((p, complex, frames::is_shown(p, complex)));
                holds::hold(cpu, p, complex, holds::VISIBLE);
                holds::ours(|| frames::show_or_hide(cpu, p, complex, false));
            }
        }
    }
    for r in art(ui) {
        if inspector::class(r) == "CSimpleTexture" {
            w.art.push((r, unsafe { mem::slice(r + 0x68, 1)[0] }));
            frame_values::set_alpha(cpu, r, false, 0);
        } else {
            w.texts.push((r, inspector::text_of(r).unwrap_or_default()));
            holds::hold(cpu, r, false, holds::TEXT);
            holds::ours(|| inspector::set_text(cpu, r, "").ok());
        }
    }
    *was = Some(w);
}

fn show(cpu: &mut dyn Cpu) {
    let Some(w) = WAS.lock().unwrap().take() else { return };
    if w.ui != rd(GAME_UI) {
        return;
    }
    for (p, complex, shown) in w.frames {
        // (One the script holds itself stays as it has it.)
        let (asked, held) = frames::visible_asked(cpu, p, complex);
        let wanted = if held { None } else { holds::release(p, complex, holds::VISIBLE).visible };
        let on = asked.or(wanted).unwrap_or(shown);
        holds::ours(|| frames::show_or_hide(cpu, p, complex, on));
    }
    for (r, alpha) in w.art {
        frame_values::set_alpha(cpu, r, false, alpha as u32);
    }
    for (r, text) in w.texts {
        let text = holds::release(r, false, holds::TEXT).text.unwrap_or(text);
        inspector::set_text(cpu, r, &text).ok();
    }
}

pub fn hide_origin_frames(c: &mut Call) -> u64 {
    let on = c.arg(0) != 0;
    frames::settle(c.cpu);
    HIDE.store(on, Ordering::Relaxed);
    if on { hide(c.cpu) } else { show(c.cpu) }
    keep_places(c.cpu, on);
    0
}

fn keep_places(cpu: &mut dyn Cpu, on: bool) {
    if KEEP.swap(on, Ordering::Relaxed) != on {
        frames::hold_places(cpu, on);
    }
}

pub fn enable_auto_position(c: &mut Call) -> u64 {
    let on = c.arg(0) != 0;
    frames::settle(c.cpu);
    keep_places(c.cpu, !on);
    0
}

/// The least and most of the scale, hundredths: over 100 the console is wider
/// than the window.
const LEAST: i32 = 50;
const MOST: i32 = 100;

/// A frame's points: of it, of the interface or the console, the way between.
type Points = &'static [(u32, u32, f32, f32)];

const TOP_LEFT: u32 = 0;
const TOP_RIGHT: u32 = 2;
const BOTTOM_LEFT: u32 = 6;
const BOTTOM_RIGHT: u32 = 8;

/// The frames that stand by the screen's sides, not the console's, and where
/// the game has them (`BOTTOM_LEFT`'s: from the left bottom of the screen): the
/// minimap, the portrait, the clock (its model goes from the screen's corner),
/// the resource bar, the upper buttons.
const STAND: &[(u32, Points)] = &[
    (MINIMAP, &[(BOTTOM_LEFT, BOTTOM_LEFT, 0.009_38, 0.006_87), (TOP_RIGHT, BOTTOM_LEFT, 0.148_75, 0.145)]),
    (PORTRAIT, &[(BOTTOM_LEFT, BOTTOM_LEFT, 0.2075, 0.030_63), (TOP_RIGHT, BOTTOM_LEFT, 0.2975, 0.116_25)]),
    (23, &[(BOTTOM_LEFT, BOTTOM_LEFT, 0.0, 0.0)]),
    (28, &[(TOP_RIGHT, TOP_RIGHT, 0.0, 0.0)]),
    (31, &[(TOP_LEFT, TOP_LEFT, 0.0, 0.0)]),
];
/// The lights of the hero bar's buttons (by the buttons).
const HERO_LIGHT: u32 = 6;
const HERO_LIGHTS: u32 = 7;
/// The portrait: its model isn't drawn with a scale, so it's only made smaller.
const PORTRAIT: u32 = 16;
/// The minimap and its method (thiscall) that makes its picture by its place.
const MINIMAP: u32 = 8;
const MINIMAP_MAKE: u32 = 57;
/// The info bar; the right side of the cover of an inventory there isn't.
const INFO_BAR: u32 = 26;
const COVER_RIGHT: f32 = 0.6;
/// The clock, that stands by the screen's top.
const CLOCK: u32 = 23;
/// The world's frame, its bottom and top as the game has it.
const WORLD: u32 = 17;
const WORLD_BOTTOM: f32 = 0.13;
const WORLD_TOP: f32 = 0.58;
/// A frame's rectangle: its bottom, left, top, right.
const RECTANGLE: u32 = 0x12C;
/// The panel of a cinematic, the world's frame then the game's.
const CINEMATIC: u32 = 0x400;

/// A frame placed by these points alone, each at a place of the screen.
fn place(cpu: &mut dyn Cpu, p: u32, complex: bool, points: &[(u32, f32, f32)]) {
    let l = if complex { p + 0xB4 } else { p };
    hook::call_fast(cpu, frames::CLEAR_ALL_POINTS, l, 0, &[0]);
    for (i, &(point, x, y)) in points.iter().enumerate() {
        let last = (i + 1 == points.len()) as u32;
        hook::call_fast(cpu, frames::SET_ABS_POINT, l, 0, &[point, x.to_bits(), y.to_bits(), last]);
    }
}

fn put_scale(cpu: &mut dyn Cpu) {
    let ui = rd(GAME_UI);
    if ui == 0 {
        return;
    }
    let s = SCALE.load(Ordering::Relaxed) as f32 / 100.0;
    let console = rd(ui + CONSOLE);
    let across = |x: f32| 0.4 + (x - 0.4) * s;
    holds::ours(|| {
        let scaled = |cpu: &mut dyn Cpu, p: u32, complex: bool| {
            if let Err(e) = frame_looks::set_scale(cpu, p, complex, s) {
                log::warn!("BlzSetHUDScale: {e}");
            }
        };
        scaled(cpu, console, false);
        place(cpu, console, false, &[(BOTTOM_LEFT, across(0.0), 0.0), (TOP_RIGHT, across(0.8), 0.6)]);
        for i in 0..HERO_LIGHTS {
            if let Some((p, complex)) = frames::origin(HERO_LIGHT, i) {
                scaled(cpu, p, complex);
            }
        }
        for &(kind, points) in STAND {
            let Some((p, complex)) = frames::origin(kind, 0) else { continue };
            if complex && kind != PORTRAIT {
                scaled(cpu, p, true);
            }
            // (One the script has placed stays there.)
            if frames::placed_by_script(cpu, p, complex) {
                continue;
            }
            let of = |&(point, by, x, y): &(u32, u32, f32, f32)| match by {
                TOP_RIGHT => (point, across(0.8 + x), 0.6 + y * s),
                TOP_LEFT => (point, across(x), 0.6 + y * s),
                _ if kind == CLOCK => (point, across(x), 0.6 - (0.6 - y) * s),
                _ => (point, across(x), y * s),
            };
            place(cpu, p, complex, &points.iter().map(of).collect::<Vec<_>>());
        }
        for bar in frames::origin(INFO_BAR, 0).into_iter().map(|b| b.0) {
            // The inventory's cover, by the screen in it.
            for c in frames::children_of(bar, false) {
                if inspector::class(c) == "CSimpleFrame" {
                    place(cpu, c, false, &[(BOTTOM_RIGHT, across(COVER_RIGHT), 0.0)]);
                }
            }
        }
        put_world(cpu);
        backing(cpu, ui, s < 1.0);
    });
    make_minimap(cpu);
}

/// A layout to be worked out again (thiscall: 1).
const LAY_OUT: u32 = 0x6F60_5CC0;

/// The minimap's picture made where it is now.
fn make_minimap(cpu: &mut dyn Cpu) {
    MOVED.store(false, Ordering::Relaxed);
    let Some((map, _)) = frames::origin(MINIMAP, 0) else { return };
    // Its place worked out (thiscall: where it goes); none, or empty: as it was.
    let l = map + 0xB4;
    let to = crate::win::heap::alloc(16);
    unsafe { mem::write(to, &[0; 16]) };
    hook::call_fast(cpu, LAY_OUT, l, 0, &[1]);
    let there = hook::call_fast(cpu, rd(rd(l) + 0x10), l, 0, &[to]) != 0;
    let [bottom, left, top, right] = [0, 4, 8, 12].map(|o| f32::from_bits(rd(to + o)));
    crate::win::heap::free(to);
    if there && top - bottom > 0.005 && right - left > 0.005 {
        hook::call_fast(cpu, rd(rd(map) + 4 * MINIMAP_MAKE), map, 0, &[]);
        super::reforged_interface::ground_again(cpu);
    }
}

/// The script has placed a frame: the minimap's picture is made again before
/// the next frame's drawn, if it was that.
pub fn placed(p: u32) {
    if frames::origin(MINIMAP, 0).is_some_and(|m| m.0 == p) {
        MOVED.store(true, Ordering::Relaxed);
    }
}

/// What's black behind the console's holes (the commands) while the world has
/// the whole window, by the console's left bottom; the last the portrait's,
/// drawn before the console: only while there's none.
const BACKING: [[f32; 4]; 6] = [[0.0, 0.0, 0.155, 0.145], [0.155, 0.0, 0.2, 0.112], [0.2, 0.0, 0.305, 0.029], [0.305, 0.0, 0.79, 0.112], [0.61, 0.112, 0.79, 0.133], [0.2, 0.029, 0.305, 0.112]];
const BLACK: &str = "Textures\\Black32.blp";
/// The game's memory (stdcall: how much, a file, a line, 0) for a picture; one
/// made (thiscall: a simple frame, its layer, shown).
const ALLOC: u32 = 0x6F6E_B5B2;
const PICTURE_SIZE: u32 = 0xE8;
const PICTURE_NEW: u32 = 0x6F60_D900;
/// The lowest layer, BACKGROUND.
const BEHIND: u32 = 0;

/// The portrait's unit, 0 with nobody chosen; whether it's not drawn.
const PORTRAIT_OF: u32 = 0x238;
const PORTRAIT_OFF: u32 = 0x260;
/// Whether the portrait was so when the pictures were last put.
static EMPTY: AtomicBool = AtomicBool::new(false);

fn no_portrait() -> bool {
    frames::origin(PORTRAIT, 0).is_none_or(|(p, _)| rd(p + PORTRAIT_OF) == 0 || rd(p + PORTRAIT_OFF) != 0)
}

/// The interface they are of, the pictures.
static BACKINGS: Mutex<(u32, Vec<u32>)> = Mutex::new((0, Vec::new()));

fn backing(cpu: &mut dyn Cpu, ui: u32, on: bool) {
    let mut b = BACKINGS.lock().unwrap();
    if b.0 != ui {
        *b = (ui, Vec::new());
    }
    let console = rd(ui + CONSOLE);
    if on && b.1.is_empty() {
        for [left, bottom, right, top] in BACKING {
            let at = cpu.call(ALLOC, &[PICTURE_SIZE, 0, 0, 0]) as u32;
            if at == 0 {
                return;
            }
            let p = hook::call_fast(cpu, PICTURE_NEW, at, 0, &[console, BEHIND, 1]);
            if let Err(e) = inspector::set_textures(cpu, p, &[("File", BLACK)], None) {
                log::warn!("BlzSetHUDScale: {e}");
            }
            hook::call_fast(cpu, frames::SET_POINT, p, 0, &[BOTTOM_LEFT, console, BOTTOM_LEFT, left.to_bits(), bottom.to_bits(), 1]);
            hook::call_fast(cpu, frames::SET_POINT, p, 0, &[TOP_RIGHT, console, BOTTOM_LEFT, right.to_bits(), top.to_bits(), 1]);
            b.1.push(p);
        }
    }
    // (With the console hidden, hidden till it's shown.)
    let mut was = WAS.lock().unwrap();
    let empty = no_portrait();
    EMPTY.store(empty, Ordering::Relaxed);
    for (i, &p) in b.1.iter().enumerate() {
        let alpha = if on && (empty || i + 1 < BACKING.len()) { 255 } else { 0 };
        match was.as_mut().filter(|w| w.ui == ui) {
            Some(w) => {
                w.art.retain(|a| a.0 != p);
                w.art.push((p, alpha));
                frame_values::set_alpha(cpu, p, false, 0);
            }
            None => frame_values::set_alpha(cpu, p, false, alpha as u32),
        }
    }
}

/// The world's frame the whole window with the console narrower, else as the
/// game has it.
fn put_world(cpu: &mut dyn Cpu) {
    let Some((world, _)) = frames::origin(WORLD, 0) else { return };
    if frames::placed_by_script(cpu, world, true) {
        return;
    }
    let (bottom, top) = if SCALE.load(Ordering::Relaxed) == 100 { (WORLD_BOTTOM, WORLD_TOP) } else { (0.0, 0.6) };
    place(cpu, world, true, &[(BOTTOM_LEFT, 0.0, bottom), (TOP_RIGHT, 0.8, top)]);
}

/// Each frame presented: a minimap moved is drawn there; the scale's: after a
/// cinematic the game puts the world's frame back as it has it, the portrait
/// comes and goes.
pub fn frame(cpu: &mut dyn Cpu) {
    if MOVED.load(Ordering::Relaxed) {
        make_minimap(cpu);
    }
    if SCALE.load(Ordering::Relaxed) == 100 {
        return;
    }
    let ui = rd(GAME_UI);
    if ui != 0 && no_portrait() != EMPTY.load(Ordering::Relaxed) {
        backing(cpu, ui, true);
    }
    let Some((world, _)) = frames::origin(WORLD, 0) else { return };
    let cinematic = rd(ui + CINEMATIC);
    let theirs = (f32::from_bits(rd(world + RECTANGLE)) - WORLD_BOTTOM).abs() < 0.001;
    if theirs && (cinematic == 0 || !frames::is_shown(cinematic, true)) {
        holds::ours(|| put_world(cpu));
    }
}

pub fn set_scale(c: &mut Call) -> u64 {
    let v = (c.arg(0) as i32).clamp(LEAST, MOST) as u32;
    let had = SCALE.swap(v, Ordering::Relaxed);
    frames::settle(c.cpu);
    if had != v {
        put_scale(c.cpu);
    }
    0
}

pub fn get_scale(_: &mut Call) -> u64 {
    (SCALE.load(Ordering::Relaxed) as f32 / 100.0).to_bits() as u64
}

/// The player's own setting of the scale locked or let be: 1.26a's options
/// have none, so there's nothing to lock.
pub fn lock_scale(_: &mut Call) -> u64 {
    0
}

pub fn forget() {
    *WAS.lock().unwrap() = None;
    *BACKINGS.lock().unwrap() = (0, Vec::new());
    HIDE.store(false, Ordering::Relaxed);
    KEEP.store(false, Ordering::Relaxed);
    SCALE.store(100, Ordering::Relaxed);
    MOVED.store(false, Ordering::Relaxed);
}

pub fn save(w: &mut Vec<u8>) {
    saved::u32(w, HIDE.load(Ordering::Relaxed) as u32);
    saved::u32(w, KEEP.load(Ordering::Relaxed) as u32);
    saved::u32(w, SCALE.load(Ordering::Relaxed));
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    HIDE.store(r.u32()? != 0, Ordering::Relaxed);
    KEEP.store(r.u32()? != 0, Ordering::Relaxed);
    SCALE.store(r.u32()?.clamp(LEAST as u32, MOST as u32), Ordering::Relaxed);
    Ok(())
}
