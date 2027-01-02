//! UjAPI's natives of frames that Reforged hasn't (docs/ujapi.md, "Frames"):
//! points read, names, a control's styles, a backdrop's border and insets,
//! highlights, lists' items, grids. Those that are Reforged's under another
//! name are `jvm`'s `SAME_AS`.
//!
//! What the script sets is kept by `frames` ([`Set`]s in the order they were
//! set, its items and names among what it made) and put again on a UI made
//! again (a load); here what's done on the game's frame.
//!
//! CControl: +0x1B0 the highlight of the keyboard, +0x1B4 the mouse's, +0x1B8
//! the backdrop drawn now, +0x1BC enabled's, pushed's, disabled's, disabled
//! and pushed's; +0x1CC its styles, +0x1D4 its states, +0x1E0 the mouse's
//! buttons it takes. CCheckBox: +0x1E4 its check, +0x1E8 disabled.
//! CBackdropFrame: +0x178 its background, +0x194 its blending, +0x1B0 its
//! border's pieces, +0x1B8 its size, +0x1BC the background's tile, +0x1C8 the
//! insets (top, bottom, left, right), +0x1D8 to lay it out anew.
//! CHighlightFrame: +0x168 to make it anew, +0x170 what it's (3 a file), +0x188
//! the file, +0x294 its blending. CListBox: +0x1E8 how many items, +0x1EC
//! they, +0x1F4 what they're in, +0x1F8 its slider, +0x1FC an item's height,
//! +0x200 its border. CMenu: +0x1E4 to lay it out anew, +0x1F0 how many items,
//! +0x1F4 they, +0x1FC and +0x200 as a list's; CPopupMenu: +0x1EC its menu. CListBoxItem: +0x24C the frame in it. CRadioGroup: +0x1F0 its
//! boxes (a list). CTextFrame: +0x1F4 its colours (its own, disabled,
//! highlighted, shadow), +0x208 its text's shift, +0x210 its shadow's, +0x218
//! the last line's. CSimpleFontString: +0xAC its shadow's colour, +0xB0 its
//! shift, +0xB8 the text's. CSimpleButton: +0x138 its state, +0x140 the
//! mouse's buttons (pressed, << 4 let go), +0x158 its textures. CSimpleGrid:
//! +0x124 rows, +0x128 columns, +0x154 its rows (0x10 each, +8 the frames).

use super::features::Native;
use super::frame_values as values;
use super::frames::{self, frame, text};
use super::inspector::{self, class, is_a};
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

/// CControl's (thiscall): a style on, off; its backdrop (made?, which);
/// laid out by its vtable's +0x108, its highlight by +0x104.
const STYLE_ON: u32 = 0x6F60_1D60;
const STYLE_OFF: u32 = 0x6F60_1D90;
const STATE_ON: u32 = 0x6F60_1DE0;
const STATE_OFF: u32 = 0x6F60_1E10;
const CONTROL_BACKDROP: u32 = 0x6F60_2910;
/// CCheckBox's check (thiscall: whether enabled's).
const CHECK_HIGHLIGHT: u32 = 0x6F60_FE50;
/// CSimpleFrame's background made (thiscall: a file).
const SIMPLE_BACKDROP: u32 = 0x6F60_87F0;
/// CSimpleTexture's blending (thiscall).
const SIMPLE_TEXTURE_BLEND: u32 = 0x6F60_C8D0;
/// CListBox's (thiscall): an item added (its text, the frame in it, after
/// which: -2 the last), one taken out, all placed, its slider's range.
const LIST_ADD: u32 = 0x6F62_7020;
const LIST_REMOVE: u32 = 0x6F62_71F0;
const LIST_PLACE: u32 = 0x6F62_6790;
const LIST_SLIDER: u32 = 0x6F62_6970;
/// CMenu's item added (thiscall: its text, after which); CRadioGroup's box.
const MENU_ADD: u32 = 0x6F61_0EC0;
const RADIO_ADD: u32 = 0x6F62_5E40;
/// CSimpleGrid's rows and columns (thiscall), its frames forgotten.
const GRID_SIZE: u32 = 0x6F61_2E50;
/// A CLayoutFrame's point by another's (thiscall).
const SET_POINT: u32 = 0x6F60_6770;
const LAYOUT: u32 = 0xB4;
const FOCUSED: u32 = 0x6FAC_E67C;
/// The frame the mouse is over; CSimpleTop, its at +0x16C.
const OVER: u32 = 0x6FAC_E670;
const SIMPLE_TOP: u32 = 0x6FAC_E758;

/// A control's style: its backdrops drawn.
const DRAWN: u32 = 0x20;

/// Something set of a frame: what, which of them, its numbers and texts.
#[derive(Clone, Default, PartialEq)]
pub struct Set {
    pub what: u32,
    pub which: u32,
    pub numbers: Vec<u32>,
    pub texts: Vec<String>,
}

const CONTROL_FLAG: u32 = 0;
const LAYER_FLAG: u32 = 1;
const LAYOUT_FLAG: u32 = 2;
const GRID_FLAG: u32 = 3;
pub const STATE: u32 = 4;
const CHECK: u32 = 5;
pub const BACKDROP: u32 = 6;
const BORDER_FLAGS: u32 = 7;
const BORDER_SIZE: u32 = 8;
const TILE_SIZE: u32 = 9;
const INSET: u32 = 10;
const BLEND: u32 = 11;
const HIGHLIGHT: u32 = 12;
const TEXT_COLOR: u32 = 13;
const TEXT_PLACE: u32 = 14;
const ITEMS_HEIGHT: u32 = 15;
const ITEMS_BORDER: u32 = 16;
const GRID: u32 = 17;
const GRID_FRAME: u32 = 18;
const MOUSE_BUTTON: u32 = 19;
const OWNER: u32 = 20;
pub const ALIGN: u32 = 21;
const ITEM_AT: u32 = 22;
/// The camera its models are seen by (`frame_cameras`): its numbers.
pub const CAMERA: u32 = 23;

fn rd(at: u32) -> u32 {
    if at < 0x1_0000 || !mem::readable(at, 4) { 0 } else { unsafe { mem::read_u32(at) } }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn none(f: u32, what: &str) -> Result<(), String> {
    Err(format!("a {} has no {what}", class(f)))
}

fn with_str<R>(cpu: &mut dyn Cpu, s: &str, f: impl FnOnce(&mut dyn Cpu, u32) -> R) -> R {
    let at = frames::guest_cstr(s);
    let r = f(cpu, at);
    crate::win::heap::free(at);
    r
}

fn is_region(f: u32) -> bool {
    matches!(class(f).as_str(), "CSimpleFontString" | "CSimpleTexture")
}

/// A control's own backdrop by UjAPI's number (0 the one drawn now; 1
/// enabled's, 2 pushed's, 3 disabled's, 4 disabled and pushed's; a check
/// box's 5 its check, 6 disabled), a backdrop itself.
fn backdrop(f: u32, id: u32) -> u32 {
    match id {
        _ if is_a(f, "CBackdropFrame") => f,
        0..=4 if is_a(f, "CControl") => rd(f + 0x1B8 + 4 * id),
        5 | 6 if is_a(f, "CCheckBox") => rd(f + 0x1E4 + 4 * (id - 5)),
        _ => 0,
    }
}

/// The same, made if it isn't there (0: the enabled's).
fn backdrop_made(cpu: &mut dyn Cpu, f: u32, id: u32) -> u32 {
    if is_a(f, "CBackdropFrame") {
        return f;
    }
    match id {
        0..=4 if is_a(f, "CControl") => hook::call_fast(cpu, CONTROL_BACKDROP, f, 0, &[1, id.max(1) - 1]),
        5 | 6 if is_a(f, "CCheckBox") => hook::call_fast(cpu, CHECK_HIGHLIGHT, f, 0, &[(id == 5) as u32]),
        _ => 0,
    }
}

fn laid_out(cpu: &mut dyn Cpu, f: u32) {
    if is_a(f, "CControl") {
        hook::call_fast(cpu, rd(rd(f) + 0x108), f, 0, &[]);
    }
}

fn highlight_file(cpu: &mut dyn Cpu, h: u32, file: &str, blend: u32) -> Result<(), String> {
    if !file.is_empty() && !inspector::game_has(cpu, file)? {
        return Err(format!("{file}: no such texture in the game's files"));
    }
    let b = file.as_bytes();
    if b.len() >= 260 {
        return Err(format!("{file}: longer than 259 bytes"));
    }
    unsafe {
        mem::write(h + 0x188, b);
        mem::write(h + 0x188 + b.len() as u32, &[0]);
    }
    wr(h + 0x170, 3);
    wr(h + 0x294, blend);
    wr(h + 0x168, 1);
    Ok(())
}

/// A frame's picture: its background, its border (its pieces' flags),
/// whether tiled, blended.
fn set_backdrop(cpu: &mut dyn Cpu, f: u32, id: u32, s: &Set) -> Result<(), String> {
    let (flags, tiled, blend) = (s.numbers[0], s.numbers[1] != 0, s.numbers[2] != 0);
    let (file, edge) = (s.texts[0].as_str(), s.texts[1].as_str());
    match class(f).as_str() {
        "CSimpleTexture" => return inspector::set_textures(cpu, f, &[("File", file)], Some(blend)),
        "CSimpleStatusBar" => return inspector::set_textures(cpu, f, &[("BarTexture", file)], Some(blend)),
        _ if is_a(f, "CSimpleButton") => return inspector::set_state_texture(cpu, f, id, file),
        _ if is_a(f, "CSimpleFrame") => {
            // One picture of ours under the rest (its layer 0).
            let old = inspector::regions(f).into_iter().find(|&(r, layer)| layer == 0 && class(r) == "CSimpleTexture");
            if let Some((r, _)) = old {
                return inspector::set_textures(cpu, r, &[("File", file)], Some(blend));
            }
            if !inspector::game_has(cpu, file)? {
                return Err(format!("{file}: no such texture in the game's files"));
            }
            with_str(cpu, file, |cpu, at| hook::call_fast(cpu, SIMPLE_BACKDROP, f, 0, &[at]));
            return Ok(());
        }
        "CHighlightFrame" => return highlight_file(cpu, f, file, 2),
        _ => {}
    }
    if !is_a(f, "CBackdropFrame") && !is_a(f, "CControl") {
        return none(f, "backdrop");
    }
    let b = backdrop_made(cpu, f, id);
    if b == 0 {
        return none(f, &format!("backdrop {id}"));
    }
    let r = if class(b) == "CHighlightFrame" { highlight_file(cpu, b, file, 2) } else { inspector::set_backdrop(cpu, b, file, edge, flags, tiled, blend) };
    if b != f {
        hook::call_fast(cpu, STYLE_ON, f, 0, &[DRAWN]);
        laid_out(cpu, f);
    }
    r
}

/// Where a frame's flags of a kind are.
fn flags_at(f: u32, complex: bool, what: u32) -> Option<u32> {
    match what {
        CONTROL_FLAG if is_a(f, "CControl") => Some(f + 0x1CC),
        LAYER_FLAG if complex => Some(f + 0xC),
        LAYOUT_FLAG if complex => Some(f + LAYOUT + 0x64),
        LAYOUT_FLAG => Some(f + 0x64),
        // (1.26a's grids have none.)
        _ => None,
    }
}

/// A list's items: a box's, a menu's (a popup menu's its own), a group's.
fn items(f: u32) -> Vec<u32> {
    let (n, at) = match list_of(f) {
        Some((l, true)) => (rd(l + 0x1E8), rd(l + 0x1EC)),
        Some((m, false)) => (rd(m + 0x1F0), rd(m + 0x1F4)),
        None if is_a(f, "CRadioGroup") => {
            let mut out = Vec::new();
            let mut node = rd(f + 0x1F0);
            while (node as i32) > 0 && out.len() < 10_000 {
                out.push(rd(node + 8));
                node = rd(node + 4);
            }
            return out;
        }
        None => return Vec::new(),
    };
    (0..n.min(100_000)).map(|i| rd(at + 4 * i)).collect()
}

/// The list box (true) or the menu whose items a frame's are.
fn list_of(f: u32) -> Option<(u32, bool)> {
    match () {
        _ if is_a(f, "CListBox") => Some((f, true)),
        _ if is_a(f, "CMenu") => Some((f, false)),
        _ if is_a(f, "CPopupMenu") => Some((rd(f + 0x1EC), false)).filter(|m| m.0 != 0),
        _ => None,
    }
}

fn placed(cpu: &mut dyn Cpu, l: u32, boxed: bool) {
    if boxed {
        hook::call_fast(cpu, LIST_PLACE, l, 0, &[]);
        hook::call_fast(cpu, LIST_SLIDER, l, 0, &[]);
    } else {
        wr(l + 0x1E4, 1);
    }
}

/// The frame in an item: a reference of the item's to it, its top the
/// item's.
fn own(cpu: &mut dyn Cpu, item: u32, own: u32) {
    let old = rd(item + 0x24C);
    if old == own {
        return;
    }
    OWNED.lock().unwrap().retain(|_, i| *i != item);
    if own != 0 {
        wr(own + 4, rd(own + 4) + 1);
        OWNED.lock().unwrap().insert(own, item);
    }
    wr(item + 0x24C, own);
    if old != 0 {
        wr(old + 4, rd(old + 4) - 1);
        if rd(old + 4) == 0 {
            hook::call_fast(cpu, rd(rd(old)), old, 0, &[]);
        }
    }
}

/// An item added to a list (`AddFrameListItem`): it, 0 none.
pub(super) fn add_item(cpu: &mut dyn Cpu, f: u32, words: &str, inside: u32) -> u32 {
    if is_a(f, "CRadioGroup") {
        // A box of its own, if it's given none.
        let b = if is_a(inside, "CCheckBox") {
            inside
        } else {
            let Some(def) = super::fdf::by_type(cpu, "CHECKBOX", "") else { return 0 };
            frames::created(cpu, &def, f)
        };
        if b != 0 {
            hook::call_fast(cpu, RADIO_ADD, f, 0, &[b]);
        }
        return b;
    }
    let Some((l, boxed)) = list_of(f) else { return 0 };
    let last = -2i32 as u32;
    let item = with_str(cpu, words, |cpu, at| if boxed { hook::call_fast(cpu, LIST_ADD, l, 0, &[at, 0, last]); 0 } else { hook::call_fast(cpu, MENU_ADD, l, 0, &[at, last]) });
    let item = if boxed { items(l).last().copied().unwrap_or(0) } else { item };
    if item != 0 && inside != 0 {
        own(cpu, item, inside);
        for p in [0, 2] {
            hook::call_fast(cpu, SET_POINT, inside + LAYOUT, 0, &[p, item + LAYOUT, p, 0, 0, 1]);
        }
    }
    item
}

/// An item taken out of its list, gone.
pub(super) fn remove_item(cpu: &mut dyn Cpu, f: u32, item: u32) -> bool {
    let Some(at) = items(f).iter().position(|&i| i == item) else { return false };
    if is_a(f, "CRadioGroup") {
        let mut node = rd(f + 0x1F0);
        while (node as i32) > 0 && rd(node + 8) != item {
            node = rd(node + 4);
        }
        // Out of the group's list (Storm's: a node's last, its next), its
        // reference with it.
        let (last, next) = (rd(node), rd(node + 4));
        let link = if (next as i32) < 1 { !next } else { next.wrapping_add(node.wrapping_sub(rd(last + 4))) };
        wr(link, last);
        wr(last + 4, next);
        wr(node, 0);
        wr(node + 4, 0);
        wr(node + 8, 0);
        wr(item + 4, rd(item + 4) - 1);
        hook::call_fast(cpu, rd(rd(item) + 0xD8), item, 0, &[1]);
        return true;
    }
    let Some((l, boxed)) = list_of(f) else { return false };
    if boxed {
        hook::call_fast(cpu, LIST_REMOVE, l, 0, &[at as u32]);
    } else {
        let (n, all) = (rd(l + 0x1F0), rd(l + 0x1F4));
        hook::call_fast(cpu, rd(rd(item) + 0xD8), item, 0, &[1]);
        for i in at as u32 + 1..n {
            wr(all + 4 * (i - 1), rd(all + 4 * i));
        }
        wr(l + 0x1F0, n - 1);
        wr(l + 0x1E4, 1);
        // The one chosen of a popup menu is by its number.
        if l != f {
            let chosen = rd(f + 0x1F0) as i32;
            if chosen >= at as i32 {
                wr(f + 0x1F0, if chosen == at as i32 { -1 } else { chosen - 1 } as u32);
            }
        }
    }
    true
}

/// The colour's place of a text's state (0 its own, 1 highlighted, 2
/// disabled, 3 its shadow; a simple frame's String: 0, 1 its shadow).
fn text_color_at(f: u32, id: u32) -> Option<u32> {
    if is_a(f, "CTextFrame") {
        [0x1F4, 0x1FC, 0x1F8, 0x200].get(id as usize).map(|o| f + o)
    } else {
        None
    }
}

/// The shifts of a text (`GetFrameTextAlignmentValue`'s numbers).
fn text_place_at(f: u32, id: u32) -> Option<u32> {
    if is_a(f, "CTextFrame") {
        [0x208, 0x20C, 0x210, 0x214, 0x218].get(id as usize).map(|o| f + o)
    } else if class(f) == "CSimpleFontString" {
        [0xB8, 0xBC, 0xB0, 0xB4].get(id as usize).map(|o| f + o)
    } else {
        None
    }
}

/// The String or Texture a colour by a number is of.
fn colored(f: u32, id: u32) -> u32 {
    if is_region(f) {
        f
    } else if is_a(f, "CSimpleButton") && id < 4 {
        rd(f + 0x158 + 4 * id)
    } else {
        inspector::regions(f).into_iter().filter(|_| is_a(f, "CSimpleFrame")).map(|r| r.0).filter(|&r| class(r) == "CSimpleTexture").nth(id as usize).unwrap_or(0)
    }
}

fn region_color(r: u32) -> u32 {
    if r == 0 { 0 } else { rd(r + 0x68) & 0xFF00_00FF | (rd(r + 0x68) & 0xFFFF_FFFF) }.rotate_right(8)
}

/// A mouse's button's bit in the game's (left 1, middle 2, right 4).
fn button_bit(b: u32) -> Option<u32> {
    (1..=3).contains(&b).then(|| 1 << (b - 1))
}

/// Which button a bit of the game's is (`mousebuttontype`), 0 none.
pub(super) fn button_of(bit: u32) -> u32 {
    match bit {
        1 => 1,
        2 => 2,
        4 => 3,
        _ => 0,
    }
}

/// One thing set put on the game's frame.
/// (false: the frame there took it not.)
pub(super) fn put(cpu: &mut dyn Cpu, h: u32, s: &Set) -> bool {
    let Some((f, complex)) = frame(cpu, h) else { return true };
    put_on(cpu, f, complex, s).inspect_err(|e| log::warn!("frames: {e}")).is_ok()
}

fn put_on(cpu: &mut dyn Cpu, f: u32, complex: bool, s: &Set) -> Result<(), String> {
    let v = s.numbers.first().copied().unwrap_or(0);
    let on = v != 0;
    // A backdrop's own: which it is.
    let b = backdrop(f, if is_a(f, "CBackdropFrame") { 0 } else { s.which & 0xFF });
    let b = if b != 0 && class(b) == "CBackdropFrame" { b } else { 0 };
    match s.what {
        CONTROL_FLAG | LAYER_FLAG | LAYOUT_FLAG | GRID_FLAG => {
            let Some(at) = flags_at(f, complex, s.what) else { return none(f, "style of that kind") };
            if s.what == CONTROL_FLAG {
                hook::call_fast(cpu, if on { STYLE_ON } else { STYLE_OFF }, f, 0, &[s.which]);
            }
            wr(at, if on { rd(at) | s.which } else { rd(at) & !s.which });
        }
        STATE => {
            // (A control's: 0 as it is, 1 enabled, 2 pushed, 3 disabled; a
            // simple button's: 0 disabled, 1 enabled, 2 pushed, 3 as it is.)
            let v = match (complex, v) {
                (true, 0) => 1,
                (true, 3 | 4) => 0,
                (_, 0..=2) => v,
                _ => return Ok(()),
            };
            values::set_enabled(cpu, f, v != 0)?;
            if v == 2 && complex {
                hook::call_fast(cpu, STATE_ON, f, 0, &[4]);
            } else if v == 2 {
                hook::call_fast(cpu, rd(rd(f) + 0x70), f, 0, &[2, 0]);
            } else if complex {
                hook::call_fast(cpu, STATE_OFF, f, 0, &[4]);
            }
        }
        CHECK => {
            if !is_a(f, "CCheckBox") && !is_a(f, "CListBoxItem") {
                return none(f, "check");
            }
            hook::call_fast(cpu, if on { STATE_ON } else { STATE_OFF }, f, 0, &[0x20]);
        }
        CAMERA if !complex => return none(f, "camera"),
        CAMERA => super::frame_cameras::put(cpu, f, (v, s.numbers.get(1).copied().unwrap_or(0))),
        BACKDROP => return set_backdrop(cpu, f, s.which, s),
        BORDER_FLAGS | BORDER_SIZE | TILE_SIZE | INSET => {
            if b == 0 {
                return none(f, &format!("backdrop {}", s.which & 0xFF));
            }
            let at = match s.what {
                BORDER_FLAGS => 0x1B0,
                BORDER_SIZE => 0x1B8,
                TILE_SIZE => 0x1BC,
                // Left, bottom, right, top.
                _ => [0x1D0, 0x1CC, 0x1D4, 0x1C8][(s.which >> 8) as usize & 3],
            };
            wr(b + at, v);
            wr(b + 0x1D8, 1);
        }
        BLEND => match () {
            _ if b != 0 => {
                wr(b + 0x194, v);
                wr(b + 0x198, v);
                wr(b + 0x1D8, 1);
            }
            _ if is_a(f, "CHighlightFrame") => {
                wr(f + 0x294, v);
                wr(f + 0x168, 1);
            }
            _ if !complex => match colored(f, s.which) {
                r if class(r) == "CSimpleTexture" => {
                    hook::call_fast(cpu, SIMPLE_TEXTURE_BLEND, r, 0, &[v]);
                }
                _ => return none(f, "picture to blend"),
            },
            _ => return none(f, "picture to blend"),
        },
        HIGHLIGHT => {
            if class(f) == "CHighlightFrame" {
                return highlight_file(cpu, f, &s.texts[0], v);
            }
            if !is_a(f, "CControl") || s.which > 1 {
                return none(f, &format!("highlight {}", s.which));
            }
            let h = hook::call_fast(cpu, rd(rd(f) + 0x104), f, 0, &[s.which]);
            let r = highlight_file(cpu, h, &s.texts[0], v);
            hook::call_fast(cpu, STYLE_ON, f, 0, &[[0x10, 0x40][s.which as usize]]);
            laid_out(cpu, f);
            return r;
        }
        TEXT_COLOR => {
            let t = inspector::button_text(f);
            if class(t) == "CSimpleFontString" && s.which == 1 {
                wr(t + 0xAC, v);
                wr(t + 0xC0, rd(t + 0xC0) | 0x100);
                hook::call_fast(cpu, rd(rd(t) + 0x24), t, 0, &[]);
            } else if s.which == 0 {
                return super::frame_looks::set_text_color(cpu, f, v);
            } else {
                let Some(at) = text_color_at(t, s.which) else { return none(f, &format!("text's colour {}", s.which)) };
                wr(at, v);
                if s.which == 2 {
                    hook::call_fast(cpu, STYLE_ON, t, 0, &[1]);
                }
                wr(t + 0x23C, 1);
            }
        }
        TEXT_PLACE => {
            let t = inspector::button_text(f);
            let Some(at) = text_place_at(t, s.which) else { return none(f, &format!("text's shift {}", s.which)) };
            wr(at, v);
            if complex {
                wr(t + 0x22C, 1);
                wr(t + 0x230, 1);
                wr(t + 0x23C, 1);
            } else {
                hook::call_fast(cpu, rd(rd(t) + 0x24), t, 0, &[]);
            }
        }
        ITEMS_HEIGHT | ITEMS_BORDER => {
            let Some((l, boxed)) = list_of(f) else { return none(f, "items") };
            wr(l + if s.what == ITEMS_HEIGHT { 0x1FC } else { 0x200 }, v);
            placed(cpu, l, boxed);
        }
        GRID => {
            if !is_a(f, "CSimpleGrid") {
                return none(f, "rows and columns");
            }
            // Those that still have a place there.
            let (rows, columns) = (v, s.numbers[1]);
            let old: Vec<(u32, u32, u32)> = (0..rd(f + 0x124)).flat_map(|r| (0..rd(f + 0x128)).map(move |c| (r, c, grid_at(f, r, c)))).collect();
            hook::call_fast(cpu, GRID_SIZE, f, 0, &[rows, columns]);
            for (r, c, x) in old {
                if r < rows && c < columns {
                    wr(rd(rd(f + 0x154) + 0x10 * r + 8) + 4 * c, x);
                }
            }
        }
        GRID_FRAME => {
            let (r, c) = (s.which >> 16, s.which & 0xFFFF);
            if !is_a(f, "CSimpleGrid") || r >= rd(f + 0x124) || c >= rd(f + 0x128) {
                return none(f, &format!("place {r}, {c}"));
            }
            match frame(cpu, v) {
                Some((x, false)) if is_a(x, "CSimpleFrame") => wr(rd(rd(f + 0x154) + 0x10 * r + 8) + 4 * c, x),
                _ if v == 0 => wr(rd(rd(f + 0x154) + 0x10 * r + 8) + 4 * c, 0),
                _ => return Err("a grid's frames are simple frames".into()),
            }
        }
        MOUSE_BUTTON => {
            let Some(bit) = button_bit(s.which) else { return Err(format!("no mouse's button {}", s.which)) };
            let (at, bits) = match () {
                _ if is_a(f, "CControl") => (f + 0x1E0, bit),
                _ if is_a(f, "CSimpleButton") => (f + 0x140, bit << 4),
                _ => return none(f, "mouse's buttons"),
            };
            wr(at, if on { rd(at) | bits } else { rd(at) & !bits });
        }
        OWNER => {
            if class(f) != "CListBoxItem" {
                return none(f, "owner");
            }
            let to = if v == 0 { 0 } else { frame(cpu, v).filter(|x| x.1).map_or(0, |x| x.0) };
            own(cpu, f, to);
        }
        ALIGN => return super::frame_looks::set_align_one(cpu, f, s.which == 0, v),
        ITEM_AT => {
            let Some((l, boxed)) = list_of(f) else { return none(f, "items") };
            let all = items(f);
            let item = frame(cpu, v).map_or(0, |x| x.0);
            let (Some(from), true) = (all.iter().position(|&i| i == item), (s.which as usize) < all.len()) else { return Err("not an item of the list".into()) };
            let at = rd(l + if boxed { 0x1EC } else { 0x1F4 });
            wr(at + 4 * from as u32, all[s.which as usize]);
            wr(at + 4 * s.which, item);
            placed(cpu, l, boxed);
        }
        k => return Err(format!("a thing set of kind {k}")),
    }
    Ok(())
}

/// One picture's colour of a simple frame's (or how opaque it is).
pub(super) fn put_look(cpu: &mut dyn Cpu, h: u32, alpha: bool, which: u32, v: u32) -> bool {
    let Some((f, complex)) = frame(cpu, h) else { return true };
    let r = if complex { 0 } else { colored(f, which) };
    let done = match r {
        0 => none(f, &format!("picture {which} to colour")),
        _ if alpha => Ok(values::set_alpha(cpu, r, false, v)),
        _ => super::frame_looks::set_color(cpu, r, false, v),
    };
    done.inspect_err(|e| log::warn!("frames: {e}")).is_ok()
}

/// The frames in items, by them.
static OWNED: std::sync::Mutex<std::collections::BTreeMap<u32, u32>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Frames about to go: out of the items they're in.
pub(super) fn leaving(cpu: &mut dyn Cpu, all: &[(u32, bool)]) {
    for &(f, _) in all {
        let item = OWNED.lock().unwrap().get(&f).copied();
        if let Some(item) = item {
            own(cpu, item, 0);
        }
        OWNED.lock().unwrap().retain(|_, i| *i != f);
    }
}

/// CBackdropFrame's laying out of its pictures (thiscall).
const BACKDROP_LAY_OUT: u32 = 0x6F61_F720;

/// The game falls laying out a backdrop of no picture (a frame by its type,
/// with no FDF of its own, has such; a border with no edge is one too).
pub(super) fn install(cpu: &mut dyn Cpu) {
    use std::sync::atomic::{AtomicU32, Ordering};
    let original = std::sync::Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler: crate::cpu::Handler = std::sync::Arc::new(move |c: &mut Call| {
        let f = c.ecx;
        if rd(f + 0x178) == 0 {
            log::debug!("frames: a backdrop of no picture: {:?} in {:?}", frames::name_of(f, true), class(rd(f + 0x20)));
            wr(f + 0x1D8, 0);
            return 0;
        }
        // (With no edge, each piece is by a picture of its own.)
        if rd(f + 0x1B0) != 0 && rd(f + 0x17C) == 0 && (0x180..0x194).step_by(4).any(|at| rd(f + at) == 0) {
            wr(f + 0x1B0, 0);
        }
        hook::call_fast(c.cpu, o.load(Ordering::Relaxed), f, 0, &[]) as u64
    });
    match hook::switchable(cpu, BACKDROP_LAY_OUT, 0, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::error!("frames: backdrops at {BACKDROP_LAY_OUT:#x}: {e}"),
    }
}

pub(super) fn forget() {
    OWNED.lock().unwrap().clear();
}

pub(super) fn save(w: &mut Vec<u8>, all: &[Set]) {
    use jass_vm::vm::saved;
    saved::u32(w, all.len() as u32);
    for s in all {
        saved::u32(w, s.what);
        saved::u32(w, s.which);
        saved::u32(w, s.numbers.len() as u32);
        for v in &s.numbers {
            saved::u32(w, *v);
        }
        saved::u32(w, s.texts.len() as u32);
        for t in &s.texts {
            saved::bytes(w, t.as_bytes());
        }
    }
}

pub(super) fn load(r: &mut jass_vm::vm::saved::Reader) -> Result<Vec<Set>, String> {
    let mut all = Vec::new();
    for _ in 0..r.u32()? {
        let mut s = Set { what: r.u32()?, which: r.u32()?, ..Set::default() };
        for _ in 0..r.u32()? {
            s.numbers.push(r.u32()?);
        }
        for _ in 0..r.u32()? {
            s.texts.push(String::from_utf8_lossy(r.bytes()?).into_owned());
        }
        // (As many as its kind is put by.)
        let few = match s.what {
            BACKDROP => s.numbers.len() < 3 || s.texts.len() < 2,
            HIGHLIGHT => s.texts.is_empty(),
            GRID => s.numbers.len() < 2,
            _ => false,
        };
        if few {
            return Err(format!("frames: a thing set of kind {}, not whole", s.what));
        }
        all.push(s);
    }
    Ok(all)
}

fn grid_at(f: u32, r: u32, c: u32) -> u32 {
    if !is_a(f, "CSimpleGrid") || r >= rd(f + 0x124) || c >= rd(f + 0x128) { 0 } else { rd(rd(rd(f + 0x154) + 0x10 * r + 8) + 4 * c) }
}

// The natives.

/// The frame a native is asked of: the game's, whether a CFrame.
fn of(c: &mut Call) -> Option<(u32, bool)> {
    let h = c.arg(0);
    frames::settle(c.cpu);
    frame(c.cpu, h)
}

fn f(c: &mut Call) -> u32 {
    of(c).map_or(0, |x| x.0)
}

/// Kept, and put on the frame.
fn set(c: &mut Call, what: u32, which: u32, numbers: Vec<u32>, texts: Vec<String>) -> u64 {
    let h = c.arg(0);
    frames::set_more(c.cpu, h, Set { what, which, numbers, texts });
    0
}

fn handle(c: &mut Call, p: u32, complex: bool) -> u64 {
    if p == 0 || class(p).is_empty() { 0 } else { frames::handle_of(c.cpu, p, complex) }
}

fn is_region_native(c: &mut Call) -> u64 {
    let f = f(c);
    (f != 0 && is_region(f)) as u64
}

fn is_simple(c: &mut Call) -> u64 {
    of(c).is_some_and(|(f, complex)| !complex && !is_region(f)) as u64
}

fn is_complex(c: &mut Call) -> u64 {
    of(c).is_some_and(|f| f.1) as u64
}

fn type_name(c: &mut Call) -> u64 {
    let f = f(c);
    let name = if f == 0 { String::new() } else { class(f) };
    frames::give_string(c.cpu, name)
}

fn context(c: &mut Call) -> u64 {
    of(c).map_or(0, |(f, complex)| frames::name_of(f, complex).1) as u64
}

fn priority(c: &mut Call) -> u64 {
    match of(c) {
        Some((f, true)) => rd(f + 0xA8) as u64,
        Some((f, false)) if !is_region(f) => rd(f + 0x84) as u64,
        _ => 0,
    }
}

fn parent(c: &mut Call) -> u64 {
    let Some((f, complex)) = of(c) else { return 0 };
    if is_region(f) {
        // The frame it's drawn by.
        let p = rd(f + 0x74);
        return if is_a(p, "CSimpleFrame") { handle(c, p, false) } else { 0 };
    }
    let p = rd(f + if complex { 0x20 } else { 0x6C });
    handle(c, p, complex)
}

fn set_name(c: &mut Call) -> u64 {
    let [h, name, ..] = c.args();
    let name = text(c.cpu, name);
    let ctx = context(c) as u32;
    frames::rename(c.cpu, h, name, ctx);
    0
}

fn set_context(c: &mut Call) -> u64 {
    let [h, ctx, ..] = c.args();
    if let Some((f, complex)) = of(c) {
        frames::rename(c.cpu, h, frames::name_of(f, complex).0, ctx);
    }
    0
}

fn set_context_name(c: &mut Call) -> u64 {
    let [h, name, ctx, ..] = c.args();
    let name = text(c.cpu, name);
    frames::rename(c.cpu, h, name, ctx);
    0
}

fn named(c: &mut Call, is: fn(u32, bool) -> bool) -> u64 {
    let h = frames::get_frame_by_name(c);
    let found = frame(c.cpu, h as u32);
    if found.is_some_and(|(f, complex)| is(f, complex)) { h } else { 0 }
}

fn cframe_by_name(c: &mut Call) -> u64 {
    named(c, |_, complex| complex)
}

fn simple_by_name(c: &mut Call) -> u64 {
    named(c, |f, complex| !complex && !is_region(f))
}

fn string_by_name(c: &mut Call) -> u64 {
    named(c, |f, _| class(f) == "CSimpleFontString")
}

fn texture_by_name(c: &mut Call) -> u64 {
    named(c, |f, _| class(f) == "CSimpleTexture")
}

fn under_cursor(c: &mut Call) -> u64 {
    frames::settle(c.cpu);
    over().map_or(0, |(f, complex)| handle(c, f, complex))
}

/// What the mouse is over now: the game looks once a picture (`over`), and a
/// fast drag is let go before it has. (Its search itself: thiscall, the top
/// frame; the mouse's last event.)
const FRAME_AT: u32 = 0x6F5F_DA20;
const TOP: u32 = 0x6FAC_E66C;
const MOUSE_EVENT: u32 = 0x6FA9_A434;

pub(super) fn over_now(cpu: &mut dyn Cpu) -> Option<(u32, bool)> {
    let top = rd(TOP);
    let f = if top == 0 { 0 } else { hook::call_fast(cpu, FRAME_AT, top, 0, &[MOUSE_EVENT]) };
    if f != 0 { Some((f, true)) } else { over().filter(|o| !o.1) }
}

/// The frame the mouse is over.
pub(super) fn over() -> Option<(u32, bool)> {
    match (rd(OVER), rd(rd(SIMPLE_TOP) + 0x16C)) {
        (0, 0) => None,
        (0, s) => Some((s, false)),
        (f, _) => Some((f, true)),
    }
}

/// A simple frame's lists: 0 every String and Texture, 1 to 5 those of a
/// draw layer, from 6 on its frames; a CFrame's one.
fn listed(f: u32, complex: bool, list: u32) -> Vec<(u32, bool)> {
    match list {
        _ if is_region(f) => Vec::new(),
        0 if complex => frames::children_of(f, true).into_iter().map(|x| (x, true)).collect(),
        _ if complex => Vec::new(),
        0..=5 => inspector::regions(f).into_iter().filter(|r| list == 0 || r.1 == list - 1).map(|r| (r.0, false)).collect(),
        _ => frames::children_of(f, false).into_iter().map(|x| (x, false)).collect(),
    }
}

fn children_count_ex(c: &mut Call) -> u64 {
    let list = c.arg(1);
    of(c).map_or(0, |(f, complex)| listed(f, complex, list).len()) as u64
}

fn child_ex(c: &mut Call) -> u64 {
    let [_, list, i, ..] = c.args();
    let Some((f, complex)) = of(c) else { return 0 };
    match listed(f, complex, list).get(i as usize) {
        Some(&(x, complex)) => handle(c, x, complex),
        None => 0,
    }
}

/// A frame's point: the game's (CFramePointRelative, CFramePointAbsolute).
fn point(c: &mut Call) -> Option<(u32, bool)> {
    let i = c.arg(1);
    let (f, complex) = of(c)?;
    let p = rd(if complex { f + LAYOUT } else { f } + 8 + 4 * (i < 9).then_some(i)?);
    (p != 0).then(|| (p, class(p) == "CFramePointRelative"))
}

fn point_parent(c: &mut Call) -> u64 {
    match point(c) {
        Some((p, true)) => {
            // Its layout: a CFrame's is in it.
            let l = rd(p + 4);
            let complex = is_a(l - LAYOUT, "CFrame") && class(l - LAYOUT) == class(l);
            handle(c, if complex { l - LAYOUT } else { l }, complex)
        }
        _ => 0,
    }
}

fn point_type(c: &mut Call) -> u64 {
    point(c).filter(|p| p.1).map_or(0, |p| rd(p.0 + 8)) as u64
}

fn point_x(c: &mut Call) -> u64 {
    point(c).map_or(0, |(p, by)| rd(p + if by { 0xC } else { 4 })) as u64
}

fn point_y(c: &mut Call) -> u64 {
    point(c).map_or(0, |(p, by)| rd(p + if by { 0x10 } else { 8 })) as u64
}

/// A layout's rectangle by its points (left, bottom, right, top), as the game
/// lays it out: counted, for what the game keeps (+0x44) is of the last time it
/// was drawn, another in each player's game.
fn rect(l: u32, deep: u32) -> Option<[f32; 4]> {
    if deep > 64 {
        return None;
    }
    let real = |at: u32| f32::from_bits(rd(at));
    let scale = real(l + 0x60);
    let (mut across, mut down) = ([None; 3], [None; 3]);
    for i in 0..9u32 {
        let p = rd(l + 8 + 4 * i);
        let (x, y) = match p {
            0 => continue,
            _ if class(p) == "CFramePointRelative" => {
                let [left, bottom, right, top] = rect(rd(p + 4), deep + 1)?;
                let to = rd(p + 8).min(8);
                let x = [left, (left + right) / 2.0, right][to as usize % 3];
                let y = [top, (top + bottom) / 2.0, bottom][to as usize / 3];
                (x + real(p + 0xC) * scale, y + real(p + 0x10) * scale)
            }
            _ => (real(p + 4), real(p + 8)),
        };
        across[i as usize % 3].get_or_insert(x);
        down[i as usize / 3].get_or_insert(y);
    }
    // Its two sides: both by points, or one and its size.
    let sides = |low: Option<f32>, middle: Option<f32>, high: Option<f32>, size: f32| match (low, middle, high) {
        (Some(a), _, Some(b)) => Some((a, b)),
        (Some(a), Some(m), None) => Some((a, 2.0 * m - a)),
        (None, Some(m), Some(b)) => Some((2.0 * m - b, b)),
        (Some(a), None, None) => Some((a, a + size)),
        (None, None, Some(b)) => Some((b - size, b)),
        (None, Some(m), None) => Some((m - size / 2.0, m + size / 2.0)),
        _ => None,
    };
    let (left, right) = sides(across[0], across[1], across[2], real(l + 0x58) * scale)?;
    let (bottom, top) = sides(down[2], down[1], down[0], real(l + 0x5C) * scale)?;
    Some([left, bottom, right, top])
}

/// Its left and bottom on the screen (0.8 by 0.6), 0 with no place.
fn screen(c: &mut Call, side: usize) -> u64 {
    let Some((f, complex)) = of(c) else { return 0 };
    rect(if complex { f + LAYOUT } else { f }, 0).map_or(0, |r| r[side].to_bits()) as u64
}

fn screen_x(c: &mut Call) -> u64 {
    screen(c, 0)
}

fn screen_y(c: &mut Call) -> u64 {
    screen(c, 1)
}

fn set_all_points(c: &mut Call) -> u64 {
    let there = f(c) != 0;
    let to = c.arg(1);
    let by = frame(c.cpu, to).is_some();
    frames::set_all_points(c);
    (there && by) as u64
}

fn sized(c: &mut Call, wide: bool) -> u64 {
    let (h, v) = (c.arg(0), rd(c.arg(1)));
    if let Some((f, complex)) = of(c) {
        let l = if complex { f + LAYOUT } else { f };
        let (w, t) = (rd(l + 0x58), rd(l + 0x5C));
        frames::set_size_of(c.cpu, h, if wide { (v, t) } else { (w, v) });
    }
    0
}

fn set_width(c: &mut Call) -> u64 {
    sized(c, true)
}

fn set_height(c: &mut Call) -> u64 {
    sized(c, false)
}

fn enabled(c: &mut Call) -> u64 {
    let f = f(c);
    (f != 0 && (is_a(f, "CControl") || is_a(f, "CSimpleButton")) && values::enabled(f)) as u64
}

fn focused(c: &mut Call) -> u64 {
    let f = f(c);
    (f != 0 && rd(FOCUSED) == f) as u64
}

fn set_focus(c: &mut Call) -> u64 {
    let f = f(c);
    if f == 0 || !is_a(f, "CControl") {
        return 0;
    }
    frames::set_focus(c);
    1
}

fn state(c: &mut Call) -> u64 {
    let f = f(c);
    if f == 0 {
        0
    } else if is_a(f, "CSimpleButton") {
        rd(f + 0x138) as u64
    } else if is_a(f, "CControl") {
        match rd(f + 0x1D4) {
            s if s & 1 == 0 => 0,
            s if s & 4 != 0 => 2,
            _ => 1,
        }
    } else {
        0
    }
}

fn set_state(c: &mut Call) -> u64 {
    let v = c.arg(1);
    // (Those that leave it as it is.)
    match of(c) {
        Some((_, false)) if v > 2 => 0,
        Some((_, true)) if v > 4 => 0,
        _ => set(c, STATE, 0, vec![v], vec![]),
    }
}

fn checked(c: &mut Call) -> u64 {
    let f = f(c);
    (f != 0 && is_a(f, "CControl") && rd(f + 0x1D4) & 0x20 != 0) as u64
}

fn set_checked(c: &mut Call) -> u64 {
    let on = c.arg(1);
    set(c, CHECK, 0, vec![on], vec![])
}

fn is_flag(c: &mut Call, what: u32) -> u64 {
    let flag = c.arg(1);
    of(c).and_then(|(f, complex)| flags_at(f, complex, what)).is_some_and(|at| flag != 0 && rd(at) & flag == flag) as u64
}

fn set_flag(c: &mut Call, what: u32) -> u64 {
    let [_, flag, on, ..] = c.args();
    set(c, what, flag, vec![on], vec![])
}

fn is_control_flag(c: &mut Call) -> u64 {
    is_flag(c, CONTROL_FLAG)
}
fn set_control_flag(c: &mut Call) -> u64 {
    set_flag(c, CONTROL_FLAG)
}
fn is_layer_flag(c: &mut Call) -> u64 {
    is_flag(c, LAYER_FLAG)
}
fn set_layer_flag(c: &mut Call) -> u64 {
    set_flag(c, LAYER_FLAG)
}
fn is_layout_flag(c: &mut Call) -> u64 {
    is_flag(c, LAYOUT_FLAG)
}
fn set_layout_flag(c: &mut Call) -> u64 {
    set_flag(c, LAYOUT_FLAG)
}
fn is_grid_flag(c: &mut Call) -> u64 {
    is_flag(c, GRID_FLAG)
}
fn set_grid_flag(c: &mut Call) -> u64 {
    set_flag(c, GRID_FLAG)
}

fn texture(c: &mut Call) -> u64 {
    let id = c.arg(1);
    let file = of(c).and_then(|(f, complex)| {
        if complex {
            let b = backdrop(f, id);
            return if class(b) == "CHighlightFrame" { highlight_of(b) } else { inspector::texture(rd(b + 0x178)) };
        }
        if class(f) == "CSimpleStatusBar" {
            return inspector::regions(f).first().and_then(|r| inspector::texture(rd(r.0 + 0x8C)));
        }
        inspector::texture(rd(colored(f, id) + 0x8C))
    });
    // (A frame of no picture has one the game made.)
    frames::give_string(c.cpu, file.filter(|f| f != "CTexTexture").unwrap_or_default())
}

fn highlight_of(h: u32) -> Option<String> {
    (rd(h + 0x170) == 3).then(|| unsafe { mem::read_text(h + 0x188) })
}

fn set_texture(c: &mut Call) -> u64 {
    let [_, file, id, blend, ..] = c.args();
    let file = text(c.cpu, file);
    set(c, BACKDROP, id, vec![0, 0, blend], vec![file, String::new()])
}

fn set_texture_ex(c: &mut Call) -> u64 {
    let [_, id, file, blend, edge, flags, ..] = c.args();
    let (file, edge) = (text(c.cpu, file), text(c.cpu, edge));
    set(c, BACKDROP, id, vec![flags, 0, blend], vec![file, edge])
}

/// (Its last, whether a control's own: told by the frame.)
fn set_backdrop_texture(c: &mut Call) -> u64 {
    let [_, id, file, tiled, blend, edge, flags, ..] = c.args();
    let (file, edge) = (text(c.cpu, file), text(c.cpu, edge));
    set(c, BACKDROP, id, vec![flags, tiled, blend], vec![file, edge])
}

fn blend(c: &mut Call) -> u64 {
    let id = c.arg(1);
    let Some((f, complex)) = of(c) else { return 0 };
    if class(f) == "CHighlightFrame" {
        return rd(f + 0x294) as u64;
    }
    if complex {
        return rd(backdrop(f, id).wrapping_add(0x194)) as u64;
    }
    rd(colored(f, id).wrapping_add(0x90)) as u64
}

fn set_blend(c: &mut Call) -> u64 {
    let [_, id, mode, ..] = c.args();
    set(c, BLEND, id, vec![mode], vec![])
}

fn get_backdrop(c: &mut Call) -> u64 {
    let id = c.arg(1);
    let b = backdrop(f(c), id);
    handle(c, b, true)
}

/// A backdrop's own field, 0 with none.
fn of_backdrop(c: &mut Call, at: u32) -> u32 {
    let id = c.arg(1);
    let b = backdrop(f(c), id);
    if b == 0 || class(b) != "CBackdropFrame" { 0 } else { rd(b + at) }
}

fn border_enabled(c: &mut Call) -> u64 {
    (of_backdrop(c, 0x1B0) != 0) as u64
}

fn set_border_enabled(c: &mut Call) -> u64 {
    let [_, id, on, ..] = c.args();
    set(c, BORDER_FLAGS, id, vec![if on != 0 { 0xFF } else { 0 }], vec![])
}

fn border_flags(c: &mut Call) -> u64 {
    of_backdrop(c, 0x1B0) as u64
}

fn set_border_flags(c: &mut Call) -> u64 {
    let [_, id, flags, ..] = c.args();
    set(c, BORDER_FLAGS, id, vec![flags], vec![])
}

fn border_size(c: &mut Call) -> u64 {
    of_backdrop(c, 0x1B8) as u64
}

fn set_border_size(c: &mut Call) -> u64 {
    let [_, id, v, ..] = c.args();
    set(c, BORDER_SIZE, id, vec![rd(v)], vec![])
}

fn background_size(c: &mut Call) -> u64 {
    of_backdrop(c, 0x1BC) as u64
}

fn set_background_size(c: &mut Call) -> u64 {
    let [_, id, v, ..] = c.args();
    set(c, TILE_SIZE, id, vec![rd(v)], vec![])
}

fn inset(c: &mut Call) -> u64 {
    match c.arg(2) {
        i @ 0..=3 => of_backdrop(c, [0x1D0, 0x1CC, 0x1D4, 0x1C8][i as usize]) as u64,
        _ => 0,
    }
}

fn set_inset(c: &mut Call) -> u64 {
    let [_, id, i, v, ..] = c.args();
    if i > 3 { 0 } else { set(c, INSET, i << 8 | id & 0xFF, vec![rd(v)], vec![]) }
}

fn set_insets(c: &mut Call) -> u64 {
    let [_, id, a, b, d, e, ..] = c.args();
    for (i, v) in [a, b, d, e].into_iter().enumerate() {
        set(c, INSET, (i as u32) << 8 | id & 0xFF, vec![rd(v)], vec![]);
    }
    0
}

fn highlight(f: u32, id: u32) -> u32 {
    match id {
        _ if class(f) == "CHighlightFrame" => f,
        0 | 1 if is_a(f, "CControl") => rd(f + 0x1B0 + 4 * id),
        _ => 0,
    }
}

fn get_highlight(c: &mut Call) -> u64 {
    let id = c.arg(1);
    let h = highlight(f(c), id);
    handle(c, h, true)
}

fn highlight_texture(c: &mut Call) -> u64 {
    let id = c.arg(1);
    let h = highlight(f(c), id);
    let file = if h == 0 { None } else { highlight_of(h) };
    frames::give_string(c.cpu, file.unwrap_or_default())
}

fn set_highlight_texture(c: &mut Call) -> u64 {
    let [_, id, file, mode, ..] = c.args();
    let file = text(c.cpu, file);
    set(c, HIGHLIGHT, id, vec![mode], vec![file])
}

fn model(c: &mut Call) -> u64 {
    let h = c.arg(0);
    let f = f(c);
    let file = frames::model_of(h).or_else(|| if f == 0 { None } else { inspector::model(f) });
    frames::give_string(c.cpu, file.unwrap_or_default())
}

fn text_color_of(c: &mut Call, id: u32) -> u64 {
    let f = f(c);
    if f == 0 {
        return 0;
    }
    let t = inspector::button_text(f);
    if class(t) == "CSimpleFontString" {
        return match id {
            0 => region_color(t) as u64,
            1 => rd(t + 0xAC) as u64,
            _ => 0,
        };
    }
    text_color_at(t, id).map_or(0, rd) as u64
}

fn text_color(c: &mut Call) -> u64 {
    text_color_of(c, 0)
}

fn text_color_ex(c: &mut Call) -> u64 {
    let id = c.arg(1);
    text_color_of(c, id)
}

fn set_text_color_ex(c: &mut Call) -> u64 {
    let [h, id, color, ..] = c.args();
    if id == 0 {
        frames::look(c.cpu, h, frames::TEXT_COLOR, color);
        return 0;
    }
    set(c, TEXT_COLOR, id, vec![color], vec![])
}

fn color_ex(c: &mut Call) -> u64 {
    let id = c.arg(1);
    match of(c) {
        Some((f, false)) => region_color(colored(f, id)) as u64,
        _ => 0,
    }
}

fn color(c: &mut Call) -> u64 {
    match of(c) {
        Some((f, false)) => region_color(colored(f, is_a(f, "CSimpleButton") as u32)) as u64,
        _ => 0,
    }
}

fn set_color_ex(c: &mut Call) -> u64 {
    let [h, id, color, ..] = c.args();
    picture_look(c, h, frames::COLOR, id, color)
}

/// A look of one picture (`frames`' looks: in the order they were set).
fn picture_look(c: &mut Call, h: u32, what: u32, id: u32, v: u32) -> u64 {
    if id < 0x100 {
        frames::look(c.cpu, h, what | (id + 1) << 8, v);
    }
    0
}

fn of_parts(a: u32, r: u32, g: u32, b: u32) -> u32 {
    let at = |v: u32| (v as i32).clamp(0, 255) as u32;
    at(a) << 24 | at(r) << 16 | at(g) << 8 | at(b)
}

fn set_vertex_color(c: &mut Call) -> u64 {
    let [h, a, r, g, b, ..] = c.args();
    frames::look(c.cpu, h, frames::COLOR, of_parts(a, r, g, b));
    0
}

fn set_vertex_color_ex(c: &mut Call) -> u64 {
    let [_, id, a, r, g, b, ..] = c.args();
    let h = c.arg(0);
    picture_look(c, h, frames::COLOR, id, of_parts(a, r, g, b))
}

fn alpha_ex(c: &mut Call) -> u64 {
    color_ex(c) >> 24
}

fn set_alpha_ex(c: &mut Call) -> u64 {
    let [_, id, a, ..] = c.args();
    let h = c.arg(0);
    picture_look(c, h, frames::ALPHA, id, (a as i32).clamp(0, 255) as u32)
}

/// `AddFrameText`: a text area's line more, any other's text longer.
fn add_text(c: &mut Call) -> u64 {
    let [h, more, ..] = c.args();
    let f = f(c);
    if f == 0 || is_a(f, "CTextArea") {
        return frames::add_text(c);
    }
    if let Some(was) = inspector::text_of(f) {
        let more = text(c.cpu, more);
        frames::set_text_of(c.cpu, h, was + &more);
    }
    0
}

/// (`SetFrameValueEx`: with no event of it.)
fn set_value_ex(c: &mut Call) -> u64 {
    let tell = c.arg(2) != 0;
    if tell {
        frames::set_value(c);
    } else {
        super::frame_events::quietly(|| {
            frames::set_value(c);
        });
    }
    0
}

fn min_max(c: &mut Call) -> u64 {
    let i = (c.arg(1) != 0) as u32 * 4;
    let f = f(c);
    let at = match () {
        _ if f == 0 => return 0,
        _ if is_a(f, "CSlider") => 0x1EC,
        _ if is_a(f, "CStatusBar") => 0x1B4,
        _ if is_a(f, "CSimpleStatusBar") => 0x128,
        _ => return 0,
    };
    rd(f + at + i) as u64
}

fn step(c: &mut Call) -> u64 {
    let f = f(c);
    if f != 0 && is_a(f, "CSlider") { rd(f + 0x1F8) as u64 } else { 0 }
}

fn text_place(c: &mut Call) -> u64 {
    let id = c.arg(1);
    let f = f(c);
    if f == 0 { 0 } else { text_place_at(inspector::button_text(f), id).map_or(0, rd) as u64 }
}

fn set_text_place(c: &mut Call) -> u64 {
    let [_, id, v, ..] = c.args();
    set(c, TEXT_PLACE, id, vec![rd(v)], vec![])
}

fn set_align_down(c: &mut Call) -> u64 {
    let v = c.arg(1);
    if v > 2 { 0 } else { set(c, ALIGN, 0, vec![v], vec![]) }
}

fn set_align_across(c: &mut Call) -> u64 {
    let v = c.arg(1);
    if !(3..=5).contains(&v) { 0 } else { set(c, ALIGN, 1, vec![v - 3], vec![]) }
}

fn slider(c: &mut Call) -> u64 {
    let f = f(c);
    let s = match () {
        _ if f == 0 => 0,
        _ if is_a(f, "CSlider") => f,
        _ if is_a(f, "CListBox") => rd(f + 0x1F8),
        _ if is_a(f, "CTextArea") => rd(f + 0x20C),
        _ => 0,
    };
    handle(c, s, true)
}

fn menu(c: &mut Call) -> u64 {
    let f = f(c);
    let m = if f != 0 && is_a(f, "CPopupMenu") { rd(f + 0x1EC) } else { 0 };
    handle(c, m, true)
}

fn items_height(c: &mut Call) -> u64 {
    list_of(f(c)).map_or(0, |(l, _)| rd(l + 0x1FC)) as u64
}

fn items_border(c: &mut Call) -> u64 {
    list_of(f(c)).map_or(0, |(l, _)| rd(l + 0x200)) as u64
}

fn set_items_height(c: &mut Call) -> u64 {
    let v = c.arg(1);
    set(c, ITEMS_HEIGHT, 0, vec![rd(v)], vec![])
}

fn set_items_border(c: &mut Call) -> u64 {
    let v = c.arg(1);
    set(c, ITEMS_BORDER, 0, vec![rd(v)], vec![])
}

fn add_list_item(c: &mut Call) -> u64 {
    let [h, words, inside, ..] = c.args();
    let words = text(c.cpu, words);
    frames::item_made(c.cpu, h, words, inside)
}

fn items_count(c: &mut Call) -> u64 {
    items(f(c)).len() as u64
}

fn item_by_id(c: &mut Call) -> u64 {
    let i = c.arg(1);
    let item = items(f(c)).get(i as usize).copied().unwrap_or(0);
    handle(c, item, true)
}

/// The item a frame is in (a group's box itself).
fn item_with(c: &mut Call) -> Option<(usize, u32)> {
    let inside = c.arg(1);
    let f = f(c);
    let (x, _) = frame(c.cpu, inside)?;
    items(f).into_iter().enumerate().find(|&(_, i)| if is_a(f, "CRadioGroup") { i == x } else { rd(i + 0x24C) == x })
}

fn item_by_frame(c: &mut Call) -> u64 {
    let item = item_with(c).map_or(0, |i| i.1);
    handle(c, item, true)
}

fn set_item_by_id(c: &mut Call) -> u64 {
    let [_, i, item, ..] = c.args();
    set(c, ITEM_AT, i, vec![item], vec![])
}

fn set_item_by_frame(c: &mut Call) -> u64 {
    let item = c.arg(2);
    match item_with(c) {
        Some((i, _)) => set(c, ITEM_AT, i as u32, vec![item], vec![]),
        None => 0,
    }
}

fn remove(c: &mut Call, item: u32) -> u64 {
    let h = c.arg(0);
    let item = handle(c, item, true) as u32;
    if item != 0 {
        frames::item_gone(c.cpu, h, item);
    }
    0
}

fn remove_item_native(c: &mut Call) -> u64 {
    let item = c.arg(1);
    let f = f(c);
    match frame(c.cpu, item) {
        Some((i, true)) if items(f).contains(&i) => remove(c, i),
        _ => 0,
    }
}

fn remove_item_by_id(c: &mut Call) -> u64 {
    let i = c.arg(1);
    let item = items(f(c)).get(i as usize).copied().unwrap_or(0);
    remove(c, item)
}

fn remove_item_by_frame(c: &mut Call) -> u64 {
    let item = item_with(c).map_or(0, |i| i.1);
    remove(c, item)
}

fn item_owner(c: &mut Call) -> u64 {
    let f = f(c);
    let o = if class(f) == "CListBoxItem" { rd(f + 0x24C) } else { 0 };
    handle(c, o, true)
}

fn set_item_owner(c: &mut Call) -> u64 {
    let to = c.arg(1);
    set(c, OWNER, 0, vec![to], vec![])
}

fn grid(c: &mut Call) -> u32 {
    Some(f(c)).filter(|&f| is_a(f, "CSimpleGrid")).unwrap_or(0)
}

fn grid_rows(c: &mut Call) -> u64 {
    let g = grid(c);
    if g == 0 { 0 } else { rd(g + 0x124) as u64 }
}

fn grid_columns(c: &mut Call) -> u64 {
    let g = grid(c);
    if g == 0 { 0 } else { rd(g + 0x128) as u64 }
}

fn set_grid_size(c: &mut Call) -> u64 {
    let [_, rows, columns, ..] = c.args();
    if rows > 0xFFFF || columns > 0xFFFF { 0 } else { set(c, GRID, 0, vec![rows, columns], vec![]) }
}

fn grid_frame(c: &mut Call) -> u64 {
    let [_, row, column, ..] = c.args();
    let x = grid_at(grid(c), row, column);
    handle(c, x, false)
}

fn grid_frame_by_id(c: &mut Call) -> u64 {
    let id = c.arg(1);
    let g = grid(c);
    let columns = if g == 0 { 0 } else { rd(g + 0x128) };
    if columns == 0 {
        return 0;
    }
    handle(c, grid_at(g, id / columns, id % columns), false)
}

fn set_grid_frame(c: &mut Call) -> u64 {
    let [_, row, column, x, ..] = c.args();
    if row > 0xFFFF || column > 0xFFFF { 0 } else { set(c, GRID_FRAME, row << 16 | column, vec![x], vec![]) }
}

/// Where in a grid a frame is; -1 nowhere.
fn grid_place(c: &mut Call) -> Option<(u32, u32)> {
    let x = c.arg(1);
    let g = grid(c);
    let (x, _) = frame(c.cpu, x)?;
    (0..rd(g + 0x124)).flat_map(|r| (0..rd(g + 0x128)).map(move |k| (r, k))).find(|&(r, k)| grid_at(g, r, k) == x)
}

fn grid_frame_row(c: &mut Call) -> u64 {
    grid_place(c).map_or(u32::MAX, |p| p.0) as u64
}

fn grid_frame_column(c: &mut Call) -> u64 {
    grid_place(c).map_or(u32::MAX, |p| p.1) as u64
}

fn mouse_button(c: &mut Call) -> u64 {
    let [_, b, on, ..] = c.args();
    set(c, MOUSE_BUTTON, b, vec![on], vec![])
}

pub const NATIVES: &[Native] = &[
    Native { name: "ConvertLayoutStyleFlag", signature: "(I)Hlayoutstyleflag;", handler: convert },
    Native { name: "ConvertGridStyleFlag", signature: "(I)Hgridstyleflag;", handler: convert },
    Native { name: "ConvertLayerStyleFlag", signature: "(I)Hlayerstyleflag;", handler: convert },
    Native { name: "ConvertControlStyleFlag", signature: "(I)Hcontrolstyleflag;", handler: convert },
    Native { name: "ConvertFrameState", signature: "(I)Hframestate;", handler: convert },
    Native { name: "IsFrameRegion", signature: "(Hframehandle;)B", handler: is_region_native },
    Native { name: "IsFrameSimple", signature: "(Hframehandle;)B", handler: is_simple },
    Native { name: "IsFrameComplex", signature: "(Hframehandle;)B", handler: is_complex },
    Native { name: "GetFrameTypeName", signature: "(Hframehandle;)S", handler: type_name },
    Native { name: "GetFrameContext", signature: "(Hframehandle;)I", handler: context },
    Native { name: "SetFrameName", signature: "(Hframehandle;S)V", handler: set_name },
    Native { name: "SetFrameContext", signature: "(Hframehandle;I)V", handler: set_context },
    Native { name: "SetFrameContextName", signature: "(Hframehandle;SI)V", handler: set_context_name },
    Native { name: "GetCFrameByName", signature: "(SI)Hframehandle;", handler: cframe_by_name },
    Native { name: "GetCSimpleFrameByName", signature: "(SI)Hframehandle;", handler: simple_by_name },
    Native { name: "GetCSimpleFontStringByName", signature: "(SI)Hframehandle;", handler: string_by_name },
    Native { name: "GetCSimpleTextureByName", signature: "(SI)Hframehandle;", handler: texture_by_name },
    Native { name: "GetFrameUnderCursor", signature: "()Hframehandle;", handler: under_cursor },
    Native { name: "GetFrameParent", signature: "(Hframehandle;)Hframehandle;", handler: parent },
    Native { name: "GetFrameChildrenCountEx", signature: "(Hframehandle;I)I", handler: children_count_ex },
    Native { name: "GetFrameChildEx", signature: "(Hframehandle;II)Hframehandle;", handler: child_ex },
    Native { name: "GetFramePriority", signature: "(Hframehandle;)I", handler: priority },
    Native { name: "GetFrameScreenX", signature: "(Hframehandle;)R", handler: screen_x },
    Native { name: "GetFrameScreenY", signature: "(Hframehandle;)R", handler: screen_y },
    Native { name: "GetFrameRelativePointParent", signature: "(Hframehandle;Hframepointtype;)Hframehandle;", handler: point_parent },
    Native { name: "GetFrameRelativePointType", signature: "(Hframehandle;Hframepointtype;)Hframepointtype;", handler: point_type },
    Native { name: "GetFrameRelativePointX", signature: "(Hframehandle;Hframepointtype;)R", handler: point_x },
    Native { name: "GetFrameRelativePointY", signature: "(Hframehandle;Hframepointtype;)R", handler: point_y },
    Native { name: "GetFrameAbsolutePointX", signature: "(Hframehandle;Hframepointtype;)R", handler: point_x },
    Native { name: "GetFrameAbsolutePointY", signature: "(Hframehandle;Hframepointtype;)R", handler: point_y },
    Native { name: "SetFrameAllPoints", signature: "(Hframehandle;Hframehandle;)B", handler: set_all_points },
    Native { name: "SetFrameWidth", signature: "(Hframehandle;R)V", handler: set_width },
    Native { name: "SetFrameHeight", signature: "(Hframehandle;R)V", handler: set_height },
    Native { name: "IsFrameEnabled", signature: "(Hframehandle;)B", handler: enabled },
    Native { name: "IsFrameFocused", signature: "(Hframehandle;)B", handler: focused },
    Native { name: "SetFrameFocus", signature: "(Hframehandle;B)B", handler: set_focus },
    Native { name: "GetFrameState", signature: "(Hframehandle;)Hframestate;", handler: state },
    Native { name: "SetFrameState", signature: "(Hframehandle;Hframestate;)V", handler: set_state },
    Native { name: "GetFrameCheckState", signature: "(Hframehandle;)B", handler: checked },
    Native { name: "SetFrameCheckState", signature: "(Hframehandle;B)V", handler: set_checked },
    Native { name: "IsFrameControlFlag", signature: "(Hframehandle;Hcontrolstyleflag;)B", handler: is_control_flag },
    Native { name: "SetFrameControlFlag", signature: "(Hframehandle;Hcontrolstyleflag;B)V", handler: set_control_flag },
    Native { name: "IsFrameLayerFlag", signature: "(Hframehandle;Hlayerstyleflag;)B", handler: is_layer_flag },
    Native { name: "SetFrameLayerFlag", signature: "(Hframehandle;Hlayerstyleflag;B)V", handler: set_layer_flag },
    Native { name: "IsFrameLayoutFlag", signature: "(Hframehandle;Hlayoutstyleflag;)B", handler: is_layout_flag },
    Native { name: "SetFrameLayoutFlag", signature: "(Hframehandle;Hlayoutstyleflag;B)V", handler: set_layout_flag },
    Native { name: "IsFrameGridFlag", signature: "(Hframehandle;Hgridstyleflag;)B", handler: is_grid_flag },
    Native { name: "SetFrameGridFlag", signature: "(Hframehandle;Hgridstyleflag;B)V", handler: set_grid_flag },
    Native { name: "GetFrameTexture", signature: "(Hframehandle;I)S", handler: texture },
    Native { name: "SetFrameTexture", signature: "(Hframehandle;SIB)V", handler: set_texture },
    Native { name: "SetFrameTextureEx", signature: "(Hframehandle;ISBSI)V", handler: set_texture_ex },
    Native { name: "SetFrameBackdropTexture", signature: "(Hframehandle;ISBBSIB)V", handler: set_backdrop_texture },
    Native { name: "GetFrameBlendMode", signature: "(Hframehandle;I)Hblendmode;", handler: blend },
    Native { name: "SetFrameBlendMode", signature: "(Hframehandle;IHblendmode;)V", handler: set_blend },
    Native { name: "GetFrameBackdrop", signature: "(Hframehandle;I)Hframehandle;", handler: get_backdrop },
    Native { name: "IsFrameBorderEnabled", signature: "(Hframehandle;I)B", handler: border_enabled },
    Native { name: "SetFrameBorderEnabled", signature: "(Hframehandle;IB)V", handler: set_border_enabled },
    Native { name: "GetFrameBorderFlags", signature: "(Hframehandle;I)I", handler: border_flags },
    Native { name: "SetFrameBorderFlags", signature: "(Hframehandle;II)V", handler: set_border_flags },
    Native { name: "GetFrameBorderSize", signature: "(Hframehandle;I)R", handler: border_size },
    Native { name: "SetFrameBorderSize", signature: "(Hframehandle;IR)V", handler: set_border_size },
    Native { name: "GetFrameBackgroundSize", signature: "(Hframehandle;I)R", handler: background_size },
    Native { name: "SetFrameBackgroundSize", signature: "(Hframehandle;IR)V", handler: set_background_size },
    Native { name: "GetFrameBackgroundInsetById", signature: "(Hframehandle;II)R", handler: inset },
    Native { name: "SetFrameBackgroundInsetById", signature: "(Hframehandle;IIR)V", handler: set_inset },
    Native { name: "SetFrameBackgroundInsets", signature: "(Hframehandle;IRRRR)V", handler: set_insets },
    Native { name: "GetFrameHighlight", signature: "(Hframehandle;I)Hframehandle;", handler: get_highlight },
    Native { name: "GetFrameHighlightTexture", signature: "(Hframehandle;I)S", handler: highlight_texture },
    Native { name: "SetFrameHighlightTexture", signature: "(Hframehandle;ISHblendmode;)V", handler: set_highlight_texture },
    Native { name: "AddFrameText", signature: "(Hframehandle;S)V", handler: add_text },
    Native { name: "GetFrameModel", signature: "(Hframehandle;)S", handler: model },
    Native { name: "GetFrameTextColour", signature: "(Hframehandle;)I", handler: text_color },
    Native { name: "GetFrameTextColourEx", signature: "(Hframehandle;I)I", handler: text_color_ex },
    Native { name: "SetFrameTextColourEx", signature: "(Hframehandle;II)V", handler: set_text_color_ex },
    Native { name: "GetFrameColour", signature: "(Hframehandle;)I", handler: color },
    Native { name: "GetFrameColourEx", signature: "(Hframehandle;I)I", handler: color_ex },
    Native { name: "SetFrameColourEx", signature: "(Hframehandle;II)V", handler: set_color_ex },
    Native { name: "SetFrameVertexColour", signature: "(Hframehandle;IIII)V", handler: set_vertex_color },
    Native { name: "SetFrameVertexColourEx", signature: "(Hframehandle;IIIII)V", handler: set_vertex_color_ex },
    Native { name: "GetFrameAlphaEx", signature: "(Hframehandle;I)I", handler: alpha_ex },
    Native { name: "SetFrameAlphaEx", signature: "(Hframehandle;II)V", handler: set_alpha_ex },
    Native { name: "SetFrameValueEx", signature: "(Hframehandle;RB)V", handler: set_value_ex },
    Native { name: "GetFrameMinMaxValues", signature: "(Hframehandle;I)R", handler: min_max },
    Native { name: "GetFrameStepSize", signature: "(Hframehandle;)R", handler: step },
    Native { name: "GetFrameTextAlignmentValue", signature: "(Hframehandle;I)R", handler: text_place },
    Native { name: "SetFrameTextAlignmentValue", signature: "(Hframehandle;IR)V", handler: set_text_place },
    Native { name: "SetFrameTextVerticalAlignment", signature: "(Hframehandle;Htextaligntype;)V", handler: set_align_down },
    Native { name: "SetFrameTextHorizontalAlignment", signature: "(Hframehandle;Htextaligntype;)V", handler: set_align_across },
    Native { name: "GetFrameSlider", signature: "(Hframehandle;)Hframehandle;", handler: slider },
    Native { name: "AddFrameSlider", signature: "(Hframehandle;)Hframehandle;", handler: slider },
    Native { name: "GetFrameMenu", signature: "(Hframehandle;)Hframehandle;", handler: menu },
    Native { name: "GetFrameItemsBorder", signature: "(Hframehandle;)R", handler: items_border },
    Native { name: "SetFrameItemsBorder", signature: "(Hframehandle;R)V", handler: set_items_border },
    Native { name: "GetFrameItemsHeight", signature: "(Hframehandle;)R", handler: items_height },
    Native { name: "SetFrameItemsHeight", signature: "(Hframehandle;R)V", handler: set_items_height },
    Native { name: "AddFrameListItem", signature: "(Hframehandle;SHframehandle;)Hframehandle;", handler: add_list_item },
    Native { name: "GetFrameListItemCount", signature: "(Hframehandle;)I", handler: items_count },
    Native { name: "GetFrameListItemById", signature: "(Hframehandle;I)Hframehandle;", handler: item_by_id },
    Native { name: "SetFrameListItemById", signature: "(Hframehandle;IHframehandle;)V", handler: set_item_by_id },
    Native { name: "GetFrameListItemByFrame", signature: "(Hframehandle;Hframehandle;)Hframehandle;", handler: item_by_frame },
    Native { name: "SetFrameListItemByFrame", signature: "(Hframehandle;Hframehandle;Hframehandle;)V", handler: set_item_by_frame },
    Native { name: "RemoveFrameListItem", signature: "(Hframehandle;Hframehandle;)V", handler: remove_item_native },
    Native { name: "RemoveFrameListItemById", signature: "(Hframehandle;I)V", handler: remove_item_by_id },
    Native { name: "RemoveFrameListItemByFrame", signature: "(Hframehandle;Hframehandle;)V", handler: remove_item_by_frame },
    Native { name: "GetFrameItemOwner", signature: "(Hframehandle;)Hframehandle;", handler: item_owner },
    Native { name: "SetFrameItemOwner", signature: "(Hframehandle;Hframehandle;)V", handler: set_item_owner },
    Native { name: "GetFrameGridRows", signature: "(Hframehandle;)I", handler: grid_rows },
    Native { name: "GetFrameGridColumns", signature: "(Hframehandle;)I", handler: grid_columns },
    Native { name: "SetFrameGridSize", signature: "(Hframehandle;II)V", handler: set_grid_size },
    Native { name: "GetFrameGridFrame", signature: "(Hframehandle;II)Hframehandle;", handler: grid_frame },
    Native { name: "GetFrameGridFrameById", signature: "(Hframehandle;I)Hframehandle;", handler: grid_frame_by_id },
    Native { name: "SetFrameGridFrame", signature: "(Hframehandle;IIHframehandle;)V", handler: set_grid_frame },
    Native { name: "GetFrameGridFrameRow", signature: "(Hframehandle;Hframehandle;)I", handler: grid_frame_row },
    Native { name: "GetFrameGridFrameColumn", signature: "(Hframehandle;Hframehandle;)I", handler: grid_frame_column },
    Native { name: "RegisterFrameMouseButton", signature: "(Hframehandle;Hmousebuttontype;B)V", handler: mouse_button },
    Native { name: "ClickFrameEx", signature: "(Hframehandle;Hmousebuttontype;)V", handler: super::frame_events::click_by },
    Native { name: "GetTriggerFrameMouseButton", signature: "()Hmousebuttontype;", handler: super::frame_events::trigger_button },
    Native { name: "GetTriggerFrameTargetFrame", signature: "()Hframehandle;", handler: super::frame_events::trigger_target },
    Native { name: "GetTriggerFrameInteger", signature: "()I", handler: super::frame_events::trigger_integer },
    Native { name: "GetTriggerFrameBoolean", signature: "()B", handler: super::frame_events::trigger_boolean },
    Native { name: "GetTriggerFrameVariableType", signature: "()Hvariabletype;", handler: super::frame_events::trigger_kind },
];

fn convert(c: &mut Call) -> u64 {
    c.arg(0) as u64
}
