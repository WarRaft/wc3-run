//! How a frame looks (Reforged's natives on 1.26a): its scale, its text's
//! colour, font and alignment, its colour, its level among its parent's
//! children; and the frame shown while the mouse is over it (its tooltip).
//! What the script set is kept and put again by `frames` (its `State`);
//! here what's done on the game's frame.
//!
//! CLayoutFrame: +0x60 its scale. CTextFrame: +0x1F4 its text's colour,
//! +0x21C and +0x220 its alignment, +0x23C to draw anew. CFrame: +0x30 its
//! font, +0x34 its font's height (0: the font's picture's), +0xA8 its priority.
//! CSimpleRegion: +0x68 its alpha, +0x69 its colour. CSimpleFrame: +0x84
//! its level, +0x90 wanted shown, +0x94 shown. CSpriteFrame: +0x174 how
//! many sprites, +0x178 where.

use super::frame_values::regions_of;
use super::frames;
use super::inspector::{button_text, class, game_has, is_a};
use crate::cpu::{Call, Cpu, Handler};
use crate::{hook, mem};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// CTextFrame's (thiscall): its text's colour (a pointer to it), its
/// alignment down and across (0, 1, 2).
const TEXT_COLOR: u32 = 0x6F61_1590;
const TEXT_DOWN: u32 = 0x6F61_1390;
const TEXT_ACROSS: u32 = 0x6F61_1370;
/// A CFrame's font (thiscall: its file, its height, its flags).
const SET_FONT: u32 = 0x6F5F_B960;
/// A CSimpleFontString's font's height with no scale; a font's file (ECX the
/// font).
const STRING_HEIGHT: u32 = 0x90;
const FONT_FILE: u32 = 0x6F4C_C3F0;
/// CSimpleFontString's: its font (the same), its alignment across (1, 2,
/// 4) and down (8, 0x10, 0x20).
const STRING_FONT: u32 = 0x6F60_DA20;
const STRING_ACROSS: u32 = 0x6F60_DAF0;
const STRING_DOWN: u32 = 0x6F60_DB50;
/// CSimpleRegion's colour (thiscall: a pointer to it).
const REGION_COLOR: u32 = 0x6F60_E740;
/// CSpriteUber's animation by its name's word (fastcall: the sprite, the
/// word's number (0 birth, 1 death, 2 stand ... 25: the table made at
/// 0x6F30B050), how many words, its flags, Reforged's the same: 1 and 2
/// after those there are, 8 the first, 16 and 32 the least and most rare
/// ...; returns a float, what it lasts).
const ANIMATE: u32 = 0x6F4D_7E50;
/// A CSpriteUber (one drawn with animations) by its vtable's +0xC.
const SPRITE_UBER: u32 = 0x6F4D_4340;
const ANIMATIONS: u32 = 26;
/// CTextArea's (thiscall): a line added (its text copied), its lines
/// emptied (their most given: +0x1F8).
const AREA_ADD: u32 = 0x6F61_D640;
const AREA_EMPTY: u32 = 0x6F61_E070;
/// CSprite's colour (fastcall: whether to bring it up to it now; its
/// argument the colour).
const SPRITE_COLOR: u32 = 0x6F4D_3220;
/// A CFrame put under a parent (thiscall: the parent, 0, whether it's
/// taken out of the last one's children).
const SET_PARENT: u32 = 0x6F5F_F6D0;
/// The frame the mouse is over; CSimpleTop, its simple frame the mouse is
/// over at +0x16C.
const OVER: u32 = 0x6FAC_E670;
const SIMPLE_TOP: u32 = 0x6FAC_E758;
/// The mouse over a frame and away (thiscall): CFrame's (every CControl's
/// calls it), CSimpleButton's.
const MOUSE: [(u32, bool); 4] = [(0x6F5F_BA20, true), (0x6F60_0270, false), (0x6F60_36B0, true), (SIMPLE_AWAY, false)];
const SIMPLE_AWAY: u32 = 0x6F60_3720;
/// A simple frame's most level (CSimpleTop has 10 lists of them).
const SIMPLE_LEVELS: u32 = 9;

fn rd(at: u32) -> u32 {
    if at < 0x1_0000 || !mem::readable(at, 4) { 0 } else { unsafe { mem::read_u32(at) } }
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

/// A word of the guest's given by a pointer.
fn with_word<R>(cpu: &mut dyn Cpu, v: u32, f: impl FnOnce(&mut dyn Cpu, u32) -> R) -> R {
    let at = crate::win::heap::alloc(4);
    unsafe { mem::write_u32(at, v) };
    let r = f(cpu, at);
    crate::win::heap::free(at);
    r
}

/// The frames a frame's text is: its own, a text button's, an edit box's,
/// a simple button's (one for each state).
fn texts(f: u32) -> Result<Vec<u32>, String> {
    let b = button_text(f);
    let all: Vec<u32> = match () {
        _ if is_a(f, "CEditBox") => vec![rd(f + 0x254)],
        _ if is_a(b, "CTextFrame") || is_a(b, "CSimpleFontString") => vec![b],
        _ if is_a(f, "CSimpleButton") => regions_of(f).into_iter().filter(|&r| is_a(r, "CSimpleFontString")).collect(),
        _ => Vec::new(),
    };
    let all: Vec<u32> = all.into_iter().filter(|&t| t != 0).collect();
    if all.is_empty() { Err(format!("a {} has no text of its own", class(f))) } else { Ok(all) }
}

/// The scale of a frame and its children (each child's its own from now).
/// A text's height (+0x34) isn't scaled by the game: done here.
pub fn set_scale(cpu: &mut dyn Cpu, f: u32, complex: bool, scale: f32) -> Result<(), String> {
    if !(scale.is_finite() && scale > 0.0) {
        return Err(format!("scale {scale}"));
    }
    // Its own already: the game leaves its children as they are.
    if self::scale(f, complex) == scale {
        for c in frames::children_of(f, complex) {
            set_scale(cpu, c, complex, scale)?;
        }
        if !complex && !is_a(f, "CSimpleRegion") {
            for c in regions_of(f) {
                set_scale(cpu, c, false, scale)?;
            }
        }
        return Ok(());
    }
    // A text whose font's height is said: the game scales its font, not
    // that height.
    let mut said = Vec::new();
    let mut all = if complex { vec![f] } else { Vec::new() };
    while let Some(x) = all.pop() {
        if is_a(x, "CTextFrame") && real(x + 0x34) > 0.0 {
            said.push((x, real(x + 0x34) / self::scale(x, true)));
        }
        all.extend(frames::children_of(x, true));
    }
    let l = if complex { f + 0xB4 } else { f };
    hook::call_fast(cpu, rd(rd(l) + 0x14), l, 0, &[scale.to_bits()]);
    for (x, height) in said {
        unsafe { mem::write_u32(x + 0x34, (height * scale).to_bits()) };
    }
    Ok(())
}

/// A CSimpleFontString's scale (thiscall), its own or that of the frame it's
/// made in.
const STRING_SCALE: u32 = 0x6F60_DCD0;

/// A simple frame's text keeps its font's height with no scale (+0x90): the
/// game makes it 0.6 of itself with each scale (it takes a part of the screen
/// for what it isn't).
fn keep_heights(cpu: &mut dyn Cpu) {
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler: Handler = Arc::new(move |c: &mut Call| {
        let (t, scale) = (c.ecx, c.arg(0));
        let height = rd(t + STRING_HEIGHT);
        let r = hook::call_fast(c.cpu, o.load(Ordering::Relaxed), t, c.edx, &[scale]);
        let font = rd(t + 0x8C);
        if font != 0 && rd(t + STRING_HEIGHT) != height {
            // Copied: the font let go as another's set.
            let file = hook::call_fast(c.cpu, FONT_FILE, font, 0, &[]);
            let at = frames::guest_cstr(super::frame_events::cstr(file));
            hook::call_fast(c.cpu, STRING_FONT, t, 0, &[at, height, 0]);
            crate::win::heap::free(at);
        }
        r as u64
    });
    match hook::switchable(cpu, STRING_SCALE, 4, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::error!("frames: a text's scale at {STRING_SCALE:#x}: {e}"),
    }
}

/// A frame's scale now.
pub fn scale(f: u32, complex: bool) -> f32 {
    real(if complex { f + 0xB4 } else { f } + 0x60)
}

pub fn set_text_color(cpu: &mut dyn Cpu, f: u32, color: u32) -> Result<(), String> {
    for t in texts(f)? {
        let set = if is_a(t, "CTextFrame") { TEXT_COLOR } else { REGION_COLOR };
        with_word(cpu, color, |cpu, at| hook::call_fast(cpu, set, t, 0, &[at]));
    }
    Ok(())
}

/// A FIXEDSIZE text is drawn by its font's picture, 32 pixels high at most:
/// the style is taken off, for the height to hold at any resolution.
pub fn set_font(cpu: &mut dyn Cpu, f: u32, file: &str, height: f32, flags: u32) -> Result<(), String> {
    if !(height.is_finite() && height > 0.0) {
        return Err(format!("height {height}"));
    }
    let mut all = texts(f)?;
    if !game_has(cpu, file)? {
        return Err(format!("{file}: no such font in the game's files"));
    }
    // An edit box's own too (its cursor's by it).
    if is_a(f, "CEditBox") {
        all.push(f);
    }
    let at = frames::guest_cstr(file);
    for t in all {
        if is_a(t, "CFrame") {
            // Scaled as the frame is now (`set_scale` for another). Its
            // height said too: a font's own is its picture's, 32 pixels at
            // most.
            let height = height * scale(t, true);
            unsafe {
                mem::write_u32(t + 0x34, height.to_bits());
                // Of the height given, not its font's picture's ("FIXEDSIZE").
                let style = rd(t + 0x1F0);
                if style != 0 && is_a(t, "CTextFrame") {
                    mem::write_u32(style, rd(style) & !8);
                    mem::write_u32(t + 0x224, 1);
                }
            }
            hook::call_fast(cpu, SET_FONT, t, 0, &[at, height.to_bits(), flags]);
        } else {
            unsafe { mem::write_u32(t + 0xC0, rd(t + 0xC0) & !0x200) };
            hook::call_fast(cpu, STRING_FONT, t, 0, &[at, height.to_bits(), flags]);
        }
    }
    crate::win::heap::free(at);
    Ok(())
}

/// The text's place in its frame: down (0 top, 1 middle, 2 bottom) and
/// across (0 left, 1 centre, 2 right).
pub fn set_align(cpu: &mut dyn Cpu, f: u32, down: u32, across: u32) -> Result<(), String> {
    for t in texts(f)? {
        if is_a(t, "CTextFrame") {
            hook::call_fast(cpu, TEXT_DOWN, t, 0, &[down]);
            hook::call_fast(cpu, TEXT_ACROSS, t, 0, &[across]);
            unsafe { mem::write_u32(t + 0x23C, 1) };
        } else {
            hook::call_fast(cpu, STRING_ACROSS, t, 0, &[1 << across]);
            hook::call_fast(cpu, STRING_DOWN, t, 0, &[8 << down]);
        }
    }
    Ok(())
}

/// One of [`set_align`]'s two, the other left.
pub fn set_align_one(cpu: &mut dyn Cpu, f: u32, down: bool, v: u32) -> Result<(), String> {
    for t in texts(f)? {
        if is_a(t, "CTextFrame") {
            hook::call_fast(cpu, if down { TEXT_DOWN } else { TEXT_ACROSS }, t, 0, &[v]);
            unsafe { mem::write_u32(t + 0x23C, 1) };
        } else if down {
            hook::call_fast(cpu, STRING_DOWN, t, 0, &[8 << v]);
        } else {
            hook::call_fast(cpu, STRING_ACROSS, t, 0, &[1 << v]);
        }
    }
    Ok(())
}

/// A model's colour, a simple frame's Strings' and Textures'.
pub fn set_color(cpu: &mut dyn Cpu, f: u32, complex: bool, color: u32) -> Result<(), String> {
    if complex {
        if !is_a(f, "CSpriteFrame") || rd(f + 0x174) == 0 {
            return Err(format!("a {} isn't coloured (a model is, a simple frame's String and Texture)", class(f)));
        }
        for i in 0..rd(f + 0x174) {
            let s = rd(rd(f + 0x178) + 4 * i);
            if s != 0 {
                hook::call_fast(cpu, SPRITE_COLOR, s, 1, &[color]);
            }
        }
        return Ok(());
    }
    let all = if is_a(f, "CSimpleRegion") { vec![f] } else { regions_of(f) };
    if all.is_empty() {
        return Err(format!("a {} with no String and no Texture isn't coloured", class(f)));
    }
    for r in all {
        with_word(cpu, color, |cpu, at| hook::call_fast(cpu, REGION_COLOR, r, 0, &[at]));
    }
    Ok(())
}

/// A model's animation by its name's word, played now or after those it
/// has to play ([`ANIMATE`]); a model with none of that name goes on.
pub fn animate(cpu: &mut dyn Cpu, f: u32, word: u32, flags: u32) -> Result<(), String> {
    if !is_a(f, "CSpriteFrame") {
        return Err(format!("a {} has no model of its own", class(f)));
    }
    if word >= ANIMATIONS {
        return Err(format!("{}: no such animation (0 to {})", word as i32, ANIMATIONS - 1));
    }
    let s = if rd(f + 0x174) == 0 { 0 } else { rd(rd(f + 0x178)) };
    if s == 0 || rd(rd(s) + 0xC) != SPRITE_UBER {
        return Err("the frame has no model yet".into());
    }
    animate_sprite(cpu, s, word, flags)
}

/// A sprite's animation by its name's word ([`ANIMATE`]).
pub(super) fn animate_sprite(cpu: &mut dyn Cpu, s: u32, word: u32, flags: u32) -> Result<(), String> {
    /// `(sprite, word's pointer, flags)`: the float it returns dropped.
    static STUB: AtomicU32 = AtomicU32::new(0);
    if STUB.load(Ordering::Relaxed) == 0 {
        // mov ecx, [esp+4]; mov edx, [esp+8]; push [esp+12]; push 1
        // mov eax, ANIMATE; call eax; fstp st(0); ret 12
        let mut c = vec![0x8B, 0x4C, 0x24, 0x04, 0x8B, 0x54, 0x24, 0x08, 0xFF, 0x74, 0x24, 0x0C, 0x6A, 0x01, 0xB8];
        c.extend(ANIMATE.to_le_bytes());
        c.extend([0xFF, 0xD0, 0xDD, 0xD8, 0xC2, 0x0C, 0x00]);
        let at = mem::map(0, 0x1000, true).map_err(|e| e.to_string())?;
        unsafe { mem::write(at, &c) };
        STUB.store(at, Ordering::Relaxed);
    }
    with_word(cpu, word, |cpu, at| hook::call_fast(cpu, STUB.load(Ordering::Relaxed), 0, 0, &[s, at, flags]));
    Ok(())
}

/// A line added to a text area.
pub fn add_text(cpu: &mut dyn Cpu, f: u32, text: &str) -> Result<(), String> {
    if !is_a(f, "CTextArea") {
        return Err(format!("a {} isn't a text area", class(f)));
    }
    let at = frames::guest_cstr(text);
    hook::call_fast(cpu, AREA_ADD, f, 0, &[at]);
    crate::win::heap::free(at);
    Ok(())
}

/// A text area's text: its lines before gone.
pub fn set_area_text(cpu: &mut dyn Cpu, f: u32, text: &str) -> Result<(), String> {
    hook::call_fast(cpu, AREA_EMPTY, f, 0, &[rd(f + 0x1F8)]);
    if text.is_empty() { Ok(()) } else { add_text(cpu, f, text) }
}

/// A frame over its parent's other children of a lesser level, of the
/// same one over those there before. A simple frame over every simple
/// frame of a lesser level, its children with it.
pub fn set_level(cpu: &mut dyn Cpu, f: u32, complex: bool, level: i32) -> Result<(), String> {
    if !complex {
        if !is_a(f, "CSimpleFrame") {
            return Err(format!("a {} has no level of its own (its frame has)", class(f)));
        }
        let by = level.clamp(0, SIMPLE_LEVELS as i32) - rd(f + 0x84) as i32;
        if by != 0 {
            // Out of the lists of its level and into the other's, as the
            // game does it moved to another parent.
            let shown = rd(f + 0x94) != 0;
            if shown {
                hook::call_fast(cpu, rd(rd(f) + 0x64), f, 0, &[]);
            }
            let mut all = vec![f];
            while let Some(x) = all.pop() {
                let to = (rd(x + 0x84) as i32 + by).clamp(0, SIMPLE_LEVELS as i32);
                unsafe { mem::write_u32(x + 0x84, to as u32) };
                all.extend(frames::children_of(x, false));
            }
            if shown {
                hook::call_fast(cpu, rd(rd(f) + 0x68), f, 0, &[]);
            }
        }
        return Ok(());
    }
    let parent = rd(f + 0x20);
    if parent == 0 {
        return Err(format!("a {} with no parent has no level", class(f)));
    }
    frames::places(parent, true);
    unsafe {
        mem::write_u32(f + 0xA8, level as u32);
        // Put under its parent again: the game puts it by its level. Its
        // alpha its own (it would take its parent's), one reference more
        // while it's in no list.
        let alpha = mem::read_u32(parent + 0xAC);
        mem::write(parent + 0xAC, &[rd(f + 0xAC) as u8]);
        mem::write_u32(f + 4, rd(f + 4) + 1);
        hook::call_fast(cpu, SET_PARENT, f, 0, &[parent, 0, 1]);
        mem::write_u32(f + 4, rd(f + 4) - 1);
        mem::write(parent + 0xAC, &[alpha as u8]);
    }
    Ok(())
}

/// Tooltips shown now: the frame the mouse is over, the tooltip (both the
/// game's).
static SHOWN: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

/// Whether the mouse is over the frame.
fn is_over(f: u32, complex: bool) -> bool {
    f != 0 && (if complex { rd(OVER) } else { rd(rd(SIMPLE_TOP) + 0x16C) }) == f
}

/// A frame's tooltip put on it: hidden till the mouse is over the frame,
/// never under the mouse itself. Not CFrame's own tooltip (+0x38,
/// +0x5ff800): it moves the tooltip under another parent in the game of the
/// player whose mouse it is alone, and destroys it when another is set.
pub fn set_tooltip(cpu: &mut dyn Cpu, (f, complex): (u32, bool), (tip, tip_complex): (u32, bool)) -> Result<(), String> {
    if !complex && !is_a(f, "CSimpleButton") {
        return Err(format!("the mouse isn't over a {} (a frame's, a simple button's tooltip)", class(f)));
    }
    if !(tip_complex && is_a(tip, "CFrame") || is_a(tip, "CSimpleFrame")) {
        return Err(format!("a {} isn't a tooltip (a frame is)", class(tip)));
    }
    if tip == f {
        return Err("a frame isn't its own tooltip".into());
    }
    if tip_complex {
        // The mouse goes through it and its children, as the game has its
        // own tooltips: over them, it would be away from the frame.
        let mut all = vec![tip];
        while let Some(x) = all.pop() {
            unsafe { mem::write_u32(x + 0xC, rd(x + 0xC) | rd(x + 0x10) | 2) };
            all.extend(frames::children_of(x, true));
        }
    }
    show(cpu, f, tip, tip_complex, is_over(f, complex));
    Ok(())
}

fn show(cpu: &mut dyn Cpu, f: u32, tip: u32, complex: bool, on: bool) {
    {
        let mut all = SHOWN.lock().unwrap();
        all.retain(|&s| s != (f, tip));
        if on {
            all.push((f, tip));
        }
    }
    crate::game::holds::ours(|| frames::show_or_hide(cpu, tip, complex, on));
}

/// The tooltips of frames gone or hidden hidden (the game tells the mouse
/// away of them as it next moves).
pub fn hide_orphans(cpu: &mut dyn Cpu) {
    let all = SHOWN.lock().unwrap().clone();
    for (f, tip) in all {
        let there = !class(f).is_empty() && (!is_a(f, "CFrame") || rd(f + 0xB0) & 3 == 0);
        if !there {
            away(cpu, f, tip);
        }
    }
}

fn away(cpu: &mut dyn Cpu, f: u32, tip: u32) {
    if class(tip).is_empty() {
        SHOWN.lock().unwrap().retain(|&s| s != (f, tip));
    } else {
        show(cpu, f, tip, is_a(tip, "CFrame"), false);
    }
}

/// A frame's tooltips shown.
fn over(cpu: &mut dyn Cpu, f: u32) {
    if f != 0 {
        for (tip, complex) in frames::tooltips_of(cpu, f) {
            show(cpu, f, tip, complex, true);
        }
    }
}

pub fn forget() {
    SHOWN.lock().unwrap().clear();
}

/// Hooks the mouse over the frames (once Game.dll is loaded).
pub fn install(cpu: &mut dyn Cpu) {
    keep_heights(cpu);
    for (at, on) in MOUSE {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let handler: Handler = Arc::new(move |c: &mut Call| {
            let f = c.ecx;
            let r = hook::call_fast(c.cpu, o.load(Ordering::Relaxed), f, c.edx, &[]);
            if on {
                // The mouse on a simple frame is still over the frame under
                // it for the game: one frame's tooltips at once.
                let all = SHOWN.lock().unwrap().clone();
                for (other, tip) in all.into_iter().filter(|s| s.0 != f) {
                    away(c.cpu, other, tip);
                }
                over(c.cpu, f);
            } else {
                let all: Vec<(u32, u32)> = SHOWN.lock().unwrap().iter().filter(|s| s.0 == f).copied().collect();
                for (f, tip) in all {
                    away(c.cpu, f, tip);
                }
                // Away from a simple frame: on that one again.
                if at == SIMPLE_AWAY {
                    over(c.cpu, rd(OVER));
                }
            }
            r as u64
        });
        match hook::switchable(cpu, at, 0, handler, true) {
            Ok(sw) => original.store(sw.original, Ordering::Relaxed),
            Err(e) => log::error!("frames: the mouse over them at {at:#x}: {e}"),
        }
    }
}
