//! Characters drawn whatever font has them: the text's font first, then
//! the game's other fonts, then the system's (`fonts.rs`: Core Text, its
//! own fallback, color emoji).
//!
//! The game draws text with FreeType, inside Game.dll: a glyph not yet in
//! a font's cache (+0x7c5aa0) is rendered (+0x7c7cc0: `FT_Get_Char_Index`,
//! `FT_Load_Glyph`, `FT_Render_Glyph`, an 8-bit gray bitmap copied out with
//! its metrics) and put on a page of the font's (+0x7c1c90: 256 by 256,
//! A8R8G8B8, each byte `alpha << 24 | 0xFFFFFF`). A character its face has
//! no glyph for came out as nothing, not even a gap.
//!
//! So that render is wrapped. Its face failing, the game's other fonts
//! (`Fonts\*.ttf` in its archives, smallest first: the Latin ones before
//! the CJK ones) are tried in turn, loaded as the game loads a font
//! (+0x7c9210) and rendered by the game's FreeType at the same size. Them
//! failing too, the system draws it: the game's render is run for a
//! character the face has, and right after FreeType's render (+0x7c7d1d)
//! the slot's bitmap and metrics are made the system's, so the game lays
//! it on the baseline as its own (then they're put back). A glyph with
//! colors of its own (an emoji) has them written onto its page, a row as
//! the game copies it (+0x7c1e06); the text's color tints it as it does
//! any glyph (white, none).

use crate::cpu::Cpu;
use crate::win::heap;
use crate::{fonts, hook, mem};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

/// Renders a glyph: `fastcall(face, max rows; char, baseline, out, flags)`,
/// 0 when the face has none.
const RENDER: u32 = 0x6F7C_7CC0;
const RENDER_BYTES: [u8; 5] = [0x83, 0xEC, 0x0C, 0x53, 0x55];
/// In it, just after `FT_Render_Glyph`: `mov eax, [esi+0x54]` (ESI the
/// face, +0x54 its glyph slot), `cmp ebx, [eax+0x4c]`.
const RENDERED: u32 = 0x6F7C_7D1D;
const RENDERED_BYTES: [u8; 6] = [0x8B, 0x46, 0x54, 0x3B, 0x58, 0x4C];
/// A page's filling, a glyph's row copied: `add ebp, [esp+0x24]` (EBP the
/// row in the glyph's bitmap), `add esi, 0x400` (ESI the page's row); EDI
/// the glyph (+0x1c its bitmap, +0x28 width, +0x3c pitch).
const ROW: u32 = 0x6F7C_1E06;
const ROW_BYTES: [u8; 10] = [0x03, 0x6C, 0x24, 0x24, 0x81, 0xC6, 0x00, 0x04, 0x00, 0x00];
/// Loads a font file as the game does: `fastcall(name, library)`.
const LOAD: u32 = 0x6F7C_9210;
const LOAD_BYTES: [u8; 6] = [0x83, 0xEC, 0x0C, 0x55, 0x8B, 0xEA];
/// The fonts loaded, by name (`thiscall(table; name)`: +0x24 the face).
const LOADED: u32 = 0x6FAE_71F4;
const LOOKUP: u32 = 0x6F7C_8430;
/// `FT_Get_Char_Index`: `fastcall(face, char)`.
const CHAR_INDEX: u32 = 0x6F7C_9E50;
/// `FT_Set_Pixel_Sizes`: `fastcall(face, width; height)`.
const PIXEL_SIZES: u32 = 0x6F7C_BBF0;

/// FreeType 2.0's glyph slot: the metrics (26.6), the advance, the bitmap
/// (rows, width, pitch, buffer), where it is from the pen.
const METRICS: u32 = 0x18;
const ADVANCE: u32 = 0x40;
const BITMAP: u32 = 0x4C;
const BITMAP_LEFT: u32 = 0x64;
/// The slot's bytes the system's glyph is put in (put back after).
const SLOT_SPAN: (u32, u32) = (METRICS, BITMAP_LEFT + 8);

/// What the render wrapped calls: the original's start, moved.
static ORIGINAL: OnceLock<u32> = OnceLock::new();
/// The game's other fonts' faces, loaded when first wanted.
static FACES: Mutex<Option<Vec<u32>>> = Mutex::new(None);
/// Characters (and sizes) no font has: not asked again.
static NONE: Mutex<Option<HashSet<(u32, u32)>>> = Mutex::new(None);
/// The system's glyph being rendered in place of the stand-in: the face,
/// its slot's bytes to write, then the bytes it had.
static SWAP: Mutex<Option<Swap>> = Mutex::new(None);
/// Glyphs with colors, by the bitmap the game keeps of them.
static COLORS: Mutex<Option<HashMap<u32, Colored>>> = Mutex::new(None);

struct Swap {
    face: u32,
    ours: Vec<u8>,
    theirs: Option<Vec<u8>>,
}

struct Colored {
    pitch: u32,
    width: u32,
    /// The bitmap as the game was given it (a later glyph in the same
    /// memory isn't this one).
    alpha: Vec<u8>,
    rgba: Vec<u8>,
}

pub fn install(cpu: &mut dyn Cpu) {
    let known = |at: u32, bytes: &[u8]| unsafe { mem::slice(at, bytes.len() as u32) } == bytes;
    if !(known(RENDER, &RENDER_BYTES) && known(RENDERED, &RENDERED_BYTES) && known(ROW, &ROW_BYTES) && known(LOAD, &LOAD_BYTES)) {
        log::error!("glyphs: Game.dll's text isn't what's expected");
        return;
    }
    let r = (|| {
        let (original, _) = hook::trampoline(RENDER)?;
        ORIGINAL.set(original).ok();
        hook::replace(cpu, RENDER, 0x10, std::sync::Arc::new(render))?;
        hook::probe(cpu, RENDERED, 6, rendered)?;
        hook::probe(cpu, ROW, 10, row)
    })();
    if let Err(e) = r {
        log::error!("glyphs: {e}");
    }
}

fn read(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn render(c: &mut crate::cpu::Call) -> u64 {
    let (face, max_rows) = (c.ecx, c.edx);
    let [code, baseline, out, flags, ..] = c.args();
    let original = *ORIGINAL.get().expect("installed");
    let by = |cpu: &mut dyn Cpu, face: u32, code: u32| hook::call_fast(cpu, original, face, max_rows, &[code, baseline, out, flags]);
    let r = by(c.cpu, face, code);
    if r != 0 || code < 0x20 {
        return r as u64;
    }
    let size = read(face + 0x58) + 0xC;
    let (x_ppem, y_ppem) = (unsafe { mem::read_u16(size) } as u32, unsafe { mem::read_u16(size + 2) } as u32);
    let key = (code, y_ppem);
    if NONE.lock().unwrap().get_or_insert_default().contains(&key) {
        return 0;
    }
    for f in faces(c.cpu, face) {
        if f == face || hook::call_fast(c.cpu, CHAR_INDEX, f, code, &[]) == 0 {
            continue;
        }
        hook::call_fast(c.cpu, PIXEL_SIZES, f, x_ppem, &[y_ppem]);
        let r = by(c.cpu, f, code);
        if r != 0 {
            return r as u64;
        }
    }
    let glyph = char::from_u32(code).and_then(|ch| fonts::glyph(ch, y_ppem));
    let stand_in = ['H', '0', 'x', '.'].into_iter().map(|c| c as u32).find(|&s| hook::call_fast(c.cpu, CHAR_INDEX, face, s, &[]) != 0);
    let (Some(g), Some(stand_in)) = (glyph, stand_in) else {
        NONE.lock().unwrap().get_or_insert_default().insert(key);
        return 0;
    };
    let alpha: Vec<u8> = g.rgba.chunks_exact(4).map(|p| p[3]).collect();
    let buffer = heap::alloc(alpha.len() as u32);
    unsafe { mem::write(buffer, &alpha) };
    *SWAP.lock().unwrap() = Some(Swap { face, ours: slot_bytes(&g, buffer), theirs: None });
    let r = by(c.cpu, face, stand_in);
    if let Some(Swap { theirs: Some(theirs), .. }) = SWAP.lock().unwrap().take() {
        unsafe { mem::write(read(face + 0x54) + SLOT_SPAN.0, &theirs) };
    }
    heap::free(buffer);
    if r != 0 && g.color {
        let (kept, width, rows, pitch) = (read(out), read(out + 8), read(out + 0xC), read(out + 0x10));
        if kept != 0 && width == g.width && pitch == g.width {
            let alpha = unsafe { mem::slice(kept, pitch * rows) }.to_vec();
            COLORS.lock().unwrap().get_or_insert_default().insert(kept, Colored { pitch, width, alpha, rgba: g.rgba });
        }
    }
    r as u64
}

/// The slot's bytes from its metrics to `bitmap_top` for a glyph drawn by
/// the system (its bitmap at `buffer`).
fn slot_bytes(g: &fonts::Glyph, buffer: u32) -> Vec<u8> {
    let mut b = vec![0u8; (SLOT_SPAN.1 - SLOT_SPAN.0) as usize];
    let mut put = |at: u32, v: i32| {
        let i = (at - SLOT_SPAN.0) as usize;
        b[i..i + 4].copy_from_slice(&v.to_le_bytes());
    };
    let (w, h) = (g.width as i32, g.rows as i32);
    // width, height, horiBearingX, horiBearingY, horiAdvance (26.6)
    for (i, v) in [w, h, g.left, g.top, g.advance].into_iter().enumerate() {
        put(METRICS + 4 * i as u32, v * 64);
    }
    put(ADVANCE, g.advance * 64);
    for (i, v) in [h, w, w, buffer as i32].into_iter().enumerate() {
        put(BITMAP + 4 * i as u32, v);
    }
    put(BITMAP + 0x10, 256 | 2 << 16); // num_grays, pixel_mode: grays
    put(BITMAP_LEFT, g.left);
    put(BITMAP_LEFT + 4, g.top);
    b
}

/// After FreeType's render: the stand-in's slot made the system's glyph.
fn rendered(r: &hook::Regs) {
    let mut swap = SWAP.lock().unwrap();
    let Some(s) = swap.as_mut().filter(|s| s.face == r.esi && s.theirs.is_none()) else { return };
    let at = read(r.esi + 0x54) + SLOT_SPAN.0;
    s.theirs = Some(unsafe { mem::slice(at, SLOT_SPAN.1 - SLOT_SPAN.0) }.to_vec());
    unsafe { mem::write(at, &s.ours) };
}

/// A glyph's row on its page: a colored glyph's colors over it.
fn row(r: &hook::Regs) {
    let glyph = r.edi;
    let kept = read(glyph + 0x1C);
    let colors = COLORS.lock().unwrap();
    let Some(c) = colors.as_ref().and_then(|m| m.get(&kept)) else { return };
    let y = (r.ebp.wrapping_sub(kept) / c.pitch) as usize;
    let (pitch, width) = (c.pitch as usize, c.width as usize);
    if y * pitch + width > c.alpha.len() || read(glyph + 0x28) != c.width {
        return;
    }
    let alpha = &c.alpha[y * pitch..y * pitch + width];
    if unsafe { mem::slice(r.ebp, width as u32) } != alpha {
        return;
    }
    for (x, p) in c.rgba[y * width * 4..(y + 1) * width * 4].chunks_exact(4).enumerate() {
        if p[3] != 0 {
            let argb = u32::from_le_bytes([p[2], p[1], p[0], p[3]]);
            unsafe { mem::write_u32(r.esi + 4 * x as u32, argb) };
        }
    }
}

/// The faces of the game's fonts, `face`'s library's; the names from the
/// game's archives (`Fonts\*.ttf`, `.otf`, `.ttc`), the smallest first.
fn faces(cpu: &mut dyn Cpu, face: u32) -> Vec<u32> {
    if let Some(f) = FACES.lock().unwrap().as_ref() {
        return f.clone();
    }
    let library = read(read(face + 0x60) + 4);
    let mut names: Vec<(u32, String)> = Vec::new();
    let mut archives: Vec<_> = std::fs::read_dir(crate::win::fs::game()).into_iter().flatten().flatten().map(|e| e.path()).collect();
    archives.sort();
    for path in archives.iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mpq"))) {
        let Ok(a) = storm_rs::MpqArchive::open(path) else { continue };
        for f in a.find_files(&["Fonts\\*.ttf", "Fonts\\*.otf", "Fonts\\*.ttc"]) {
            if !names.iter().any(|(_, n)| n.eq_ignore_ascii_case(&f.name)) {
                names.push((f.file_size, f.name));
            }
        }
    }
    names.sort();
    let mut faces = Vec::new();
    for (_, name) in &names {
        let s = heap::alloc(name.len() as u32 + 1);
        unsafe {
            mem::write(s, name.as_bytes());
            mem::write(s + name.len() as u32, &[0]);
        }
        hook::call_fast(cpu, LOAD, s, library, &[]);
        let loaded = hook::call_fast(cpu, LOOKUP, LOADED, 0, &[s]);
        heap::free(s);
        if loaded != 0 && read(loaded + 0x24) != 0 {
            faces.push(read(loaded + 0x24));
        }
    }
    log::info!("glyphs: the game's fonts {:?}", names.iter().map(|(_, n)| n).collect::<Vec<_>>());
    *FACES.lock().unwrap() = Some(faces.clone());
    faces
}
