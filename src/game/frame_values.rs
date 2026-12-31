//! A frame's value and state (Reforged's natives on 1.26a): a slider's, a
//! status bar's, a popup menu's value, whether a control is enabled, the
//! keyboard given to it, how opaque a frame is, how long an edit box's
//! text may be. What the script set is kept and put again by `frames`
//! (its `State`); here what's done on the game's frame.
//!
//! CSlider: +0x1EC least, +0x1F0 most, +0x1F4 value, +0x1F8 step, +0x1E8
//! its thumb. CStatusBar (a model): +0x1B4, +0x1B8, +0x1BC.
//! CSimpleStatusBar: +0x128, +0x12C, +0x130 (+0x124: to draw anew).
//! CPopupMenu: +0x1EC its CMenu, +0x1F0 the item shown. CControl: +0x1CC
//! its style, +0x1D4 its state (1 enabled, 2 the keyboard's). CSimpleButton:
//! +0x138 its state (0 disabled, 1 up, 2 pushed). CFrame: +0xAC its alpha.
//! CSimpleRegion: +0x68 its alpha. CEditBox: +0x1E4 its text, +0x1E8 its
//! length, +0x1F0 the most.

use super::inspector::{class, is_a, regions};
use crate::cpu::Cpu;
use crate::{hook, mem};

/// thiscall: the value, whether to tell of it (its event).
const SLIDER_SET: u32 = 0x6F61_EE70;
/// thiscall: the least, the most (the value kept between).
const STATUS_RANGE: u32 = 0x6F62_77C0;
/// CMenu's item chosen (thiscall: its number; none if out of it).
const MENU_CHOOSE: u32 = 0x6F61_09C0;
/// CMenu's item chosen now (-1 none).
const MENU_CHOSEN: u32 = 0x6F61_0860;
/// CPopupMenu's item taken from its menu: its title, its event (if it's
/// another); the menu closed.
const POPUP_TAKE: u32 = 0x6F61_3340;
/// CControl's bits (thiscall): its style's on, off; its state's on, off.
const STYLE_ON: u32 = 0x6F60_1D60;
const STYLE_OFF: u32 = 0x6F60_1D90;
const STATE_ON: u32 = 0x6F60_1DE0;
const STATE_OFF: u32 = 0x6F60_1E10;
/// The slider's style: dragged to any value, not to its steps.
const SLIDER_ANY: u32 = 0x200;
/// The keyboard given to a control or taken (thiscall: which, 0, 0), and
/// who has it.
const SET_FOCUS: u32 = 0x6F5F_AF10;
const FOCUSED: u32 = 0x6FAC_E67C;
/// A CFrame's alpha and its children's (thiscall: the alpha, 1: even if
/// it's the same).
const SET_ALPHA: u32 = 0x6F5F_DEC0;
/// CEditBox's most bytes (thiscall; a longer text cut), without one
/// 0xFFFFFF00 (its constructor's).
const SET_LIMIT: u32 = 0x6F61_6250;
const NO_LIMIT: u32 = 0xFFFF_FF00;
/// CEditBox's text (thiscall: the text, whether to tell of it).
const SET_EDIT_TEXT: u32 = 0x6F61_5B50;

fn rd(at: u32) -> u32 {
    if at < 0x1_0000 || !mem::readable(at, 4) { 0 } else { unsafe { mem::read_u32(at) } }
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

fn none(f: u32, what: &str) -> Result<(), String> {
    Err(format!("a {} has no {what}", class(f)))
}

pub fn has_value(f: u32) -> bool {
    ["CTextArea", "CSlider", "CStatusBar", "CSimpleStatusBar", "CPopupMenu", "CMenu"].iter().any(|c| is_a(f, c))
}

pub fn value(cpu: &mut dyn Cpu, f: u32) -> f32 {
    match () {
        _ if is_a(f, "CSlider") => real(f + 0x1F4),
        // (Its bar's: `frame_scroll`.)
        // (One of no lines, +0x1F8, or not laid out yet, its layout's +0x54,
        // has 1 till it's drawn, which isn't at the same time for each player.)
        _ if is_a(f, "CTextArea") && (rd(f + 0x1F8) == 0 || rd(f + 0xB4 + 0x54) == 0) => 0.0,
        _ if is_a(f, "CTextArea") => real(rd(f + 0x20C) + 0x1F4),
        _ if is_a(f, "CStatusBar") => real(f + 0x1BC),
        _ if is_a(f, "CSimpleStatusBar") => real(f + 0x130),
        _ if is_a(f, "CPopupMenu") => rd(f + 0x1F0) as i32 as f32,
        _ if is_a(f, "CMenu") => hook::call_fast(cpu, MENU_CHOSEN, f, 0, &[]) as i32 as f32,
        _ => 0.0,
    }
}

/// The value set, between its least and most; a slider and a popup menu
/// tell of it as of the player's, if it's another than it was.
pub fn set_value(cpu: &mut dyn Cpu, f: u32, v: f32) -> Result<(), String> {
    if v.is_nan() {
        return Err("not a number".into());
    }
    if is_a(f, "CSlider") {
        let (least, most) = (real(f + 0x1EC), real(f + 0x1F0));
        let v = v.min(most).max(least);
        hook::call_fast(cpu, SLIDER_SET, f, 0, &[v.to_bits(), (v != real(f + 0x1F4)) as u32]);
    } else if is_a(f, "CStatusBar") {
        let (least, most) = (real(f + 0x1B4), real(f + 0x1B8));
        unsafe { mem::write_u32(f + 0x1BC, v.min(most).max(least).to_bits()) };
        // Its text ("3/10"), if it has one.
        hook::call_fast(cpu, rd(rd(f) + 0xEC), f, 0, &[]);
    } else if is_a(f, "CSimpleStatusBar") {
        hook::call_fast(cpu, rd(rd(f) + 0x6C), f, 0, &[v.to_bits()]);
    } else if is_a(f, "CPopupMenu") {
        let (menu, i) = (rd(f + 0x1EC), v as i32);
        if i < 0 || i as u32 >= rd(menu + 0x1F0) {
            return Err(format!("no item {i} in the menu of {}", rd(menu + 0x1F0)));
        }
        hook::call_fast(cpu, MENU_CHOOSE, menu, 0, &[i as u32]);
        hook::call_fast(cpu, POPUP_TAKE, f, 0, &[]);
    } else if is_a(f, "CMenu") {
        hook::call_fast(cpu, MENU_CHOOSE, f, 0, &[v as i32 as u32]);
    } else {
        return none(f, "value");
    }
    Ok(())
}

pub fn set_range(cpu: &mut dyn Cpu, f: u32, least: f32, most: f32) -> Result<(), String> {
    let put = |at: u32| unsafe {
        mem::write_u32(at, least.to_bits());
        mem::write_u32(at + 4, most.to_bits());
    };
    if is_a(f, "CSlider") {
        put(f + 0x1EC);
        // Its value kept in it, its thumb moved.
        set_value(cpu, f, real(f + 0x1F4))
    } else if is_a(f, "CStatusBar") {
        hook::call_fast(cpu, STATUS_RANGE, f, 0, &[least.to_bits(), most.to_bits()]);
        Ok(())
    } else if is_a(f, "CSimpleStatusBar") {
        put(f + 0x128);
        set_value(cpu, f, real(f + 0x130))
    } else {
        none(f, "least and most value")
    }
}

/// A slider's step: dragged to its multiples (0: to any value).
pub fn set_step(cpu: &mut dyn Cpu, f: u32, step: f32) -> Result<(), String> {
    if !is_a(f, "CSlider") {
        return none(f, "step");
    }
    if step > 0.0 {
        unsafe { mem::write_u32(f + 0x1F8, step.to_bits()) };
    }
    hook::call_fast(cpu, if step > 0.0 { STYLE_OFF } else { STYLE_ON }, f, 0, &[SLIDER_ANY]);
    Ok(())
}

pub fn enabled(f: u32) -> bool {
    if is_a(f, "CControl") {
        rd(f + 0x1D4) & 1 != 0
    } else if is_a(f, "CSimpleButton") {
        rd(f + 0x138) != 0
    } else {
        true
    }
}

pub fn set_enabled(cpu: &mut dyn Cpu, f: u32, on: bool) -> Result<(), String> {
    if is_a(f, "CControl") {
        // Disabled with the keyboard, it's taken first.
        if !on {
            set_focus(cpu, f, false)?;
        }
        let set = if on { STATE_ON } else { STATE_OFF };
        hook::call_fast(cpu, set, f, 0, &[1]);
        // A slider's thumb, a button of its own.
        let thumb = rd(f + 0x1E8);
        if is_a(f, "CSlider") && thumb != 0 {
            hook::call_fast(cpu, set, thumb, 0, &[1]);
        }
    } else if is_a(f, "CSimpleButton") {
        if enabled(f) != on {
            hook::call_fast(cpu, rd(rd(f) + 0x70), f, 0, &[on as u32, 0]);
        }
    } else {
        return Err(format!("a {} isn't enabled or disabled", class(f)));
    }
    Ok(())
}

pub fn set_focus(cpu: &mut dyn Cpu, f: u32, on: bool) -> Result<(), String> {
    if !is_a(f, "CControl") {
        return Err(format!("a {} doesn't take the keyboard", class(f)));
    }
    if (rd(FOCUSED) == f) != on {
        hook::call_fast(cpu, SET_FOCUS, f, 0, &[on as u32, 0, 0]);
    }
    Ok(())
}

/// A simple frame's Strings and Textures: those drawn, and a button's
/// for its other states.
pub(super) fn regions_of(f: u32) -> Vec<u32> {
    let mut all: Vec<u32> = regions(f).into_iter().map(|r| r.0).collect();
    if is_a(f, "CSimpleButton") {
        for at in [0x144, 0x148, 0x14C, 0x158, 0x15C, 0x160] {
            let r = rd(f + at);
            if is_a(r, "CSimpleRegion") && !all.contains(&r) {
                all.push(r);
            }
        }
    }
    all
}

pub fn alpha(f: u32, complex: bool) -> u32 {
    if complex {
        rd(f + 0xAC) & 0xFF
    } else if is_a(f, "CSimpleRegion") {
        rd(f + 0x68) & 0xFF
    } else {
        regions_of(f).first().map_or(255, |&r| rd(r + 0x68) & 0xFF)
    }
}

/// Whether a simple frame has anything an alpha is of.
pub fn has_alpha(f: u32) -> bool {
    is_a(f, "CSimpleRegion") || !regions_of(f).is_empty() || !super::frames::children_of(f, false).is_empty()
}

/// How opaque a frame is, its children too.
pub fn set_alpha(cpu: &mut dyn Cpu, f: u32, complex: bool, a: u32) {
    if complex {
        hook::call_fast(cpu, SET_ALPHA, f, 0, &[a, 1]);
    } else if is_a(f, "CSimpleRegion") {
        unsafe { mem::write(f + 0x68, &[a as u8]) };
        // Its colour changed (as its own setter, +0x60e740, says).
        hook::call_fast(cpu, rd(rd(f) + 0x24), f, 0, &[]);
    } else {
        for r in regions_of(f) {
            set_alpha(cpu, r, false, a);
        }
        for c in super::frames::children_of(f, false) {
            set_alpha(cpu, c, false, a);
        }
    }
}

/// An edit box's most bytes, 0 as many as it's given.
pub fn limit(f: u32) -> u32 {
    match rd(f + 0x1F0) {
        NO_LIMIT => 0,
        n if is_a(f, "CEditBox") => n,
        _ => 0,
    }
}

pub fn set_limit(cpu: &mut dyn Cpu, f: u32, n: u32) -> Result<(), String> {
    if !is_a(f, "CEditBox") {
        return none(f, "longest text");
    }
    hook::call_fast(cpu, SET_LIMIT, f, 0, &[if n as i32 <= 0 { NO_LIMIT } else { n }]);
    Ok(())
}

/// An edit box's text set, as long as it may be (no character cut), told
/// of as typed if it's another.
pub fn set_edit_text(cpu: &mut dyn Cpu, f: u32, text: &str) {
    let text = &text[..text.floor_char_boundary(match limit(f) { 0 => usize::MAX, n => n as usize })];
    let tell = super::inspector::text_of(f).as_deref() != Some(text);
    let at = super::frames::guest_cstr(text);
    hook::call_fast(cpu, SET_EDIT_TEXT, f, 0, &[at, tell as u32]);
    crate::win::heap::free(at);
}
