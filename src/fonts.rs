//! The system's fonts: a character's glyph drawn by the font the system
//! would show it in (its own fallback, a color emoji font for an emoji),
//! for what none of the game's fonts has. On macOS by Core Text; elsewhere
//! none yet (DirectWrite on Windows, fontconfig on Linux).

/// A glyph drawn: `rgba` its pixels (straight alpha, the top row first),
/// `left` and `top` where they are from the pen on the baseline (y up),
/// `advance` how far the pen goes (pixels).
pub struct Glyph {
    pub width: u32,
    pub rows: u32,
    pub left: i32,
    pub top: i32,
    pub advance: i32,
    /// Its own colours (an emoji): else white, only its alpha meaning.
    pub color: bool,
    pub rgba: Vec<u8>,
}

/// `c` drawn `ppem` pixels to the em by the system's font for it; none if
/// the system has no font with it or it draws nothing.
pub fn glyph(c: char, ppem: u32) -> Option<Glyph> {
    #[cfg(target_os = "macos")]
    return coretext::glyph(c, ppem);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (c, ppem);
        None
    }
}

#[cfg(target_os = "macos")]
mod coretext {
    use super::Glyph;
    use std::ffi::c_void;

    type Ref = *const c_void;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Point {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        origin: Point,
        size: Point,
    }

    #[repr(C)]
    struct Range {
        location: isize,
        length: isize,
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithCharacters(alloc: Ref, chars: *const u16, len: isize) -> Ref;
        fn CFStringGetLength(s: Ref) -> isize;
        fn CFStringGetCharacters(s: Ref, range: Range, buf: *mut u16);
        fn CFRelease(r: Ref);
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGColorSpaceCreateDeviceRGB() -> Ref;
        fn CGColorSpaceRelease(s: Ref);
        fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bits: usize, row: usize, space: Ref, info: u32) -> Ref;
        fn CGContextRelease(c: Ref);
        fn CGContextSetRGBFillColor(c: Ref, r: f64, g: f64, b: f64, a: f64);
    }

    #[link(name = "CoreText", kind = "framework")]
    unsafe extern "C" {
        fn CTFontCreateUIFontForLanguage(kind: u32, size: f64, language: Ref) -> Ref;
        fn CTFontCreateForString(font: Ref, s: Ref, range: Range) -> Ref;
        fn CTFontCopyPostScriptName(font: Ref) -> Ref;
        fn CTFontGetGlyphsForCharacters(font: Ref, chars: *const u16, glyphs: *mut u16, count: isize) -> bool;
        fn CTFontGetBoundingRectsForGlyphs(font: Ref, orientation: u32, glyphs: *const u16, rects: *mut Rect, count: isize) -> Rect;
        fn CTFontGetAdvancesForGlyphs(font: Ref, orientation: u32, glyphs: *const u16, advances: *mut Point, count: isize) -> f64;
        fn CTFontGetSymbolicTraits(font: Ref) -> u32;
        fn CTFontDrawGlyphs(font: Ref, glyphs: *const u16, positions: *const Point, count: usize, c: Ref);
    }

    /// `kCTFontUIFontSystem`.
    const UI_FONT_SYSTEM: u32 = 2;
    /// `kCTFontTraitColorGlyphs`.
    const COLOR_GLYPHS: u32 = 1 << 13;
    /// `kCGImageAlphaPremultipliedLast`: RGBA, premultiplied.
    const RGBA: u32 = 1;

    struct Owned(Ref);

    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) };
            }
        }
    }

    /// `c` drawn `ppem` pixels to the em by the system's font for it; none if
    /// the system has no font with it (Core Text's last resort, a box, isn't
    /// one) or it draws nothing.
    pub fn glyph(c: char, ppem: u32) -> Option<Glyph> {
        let mut units = [0u16; 2];
        let units = c.encode_utf16(&mut units);
        let n = units.len() as isize;
        unsafe {
            let s = Owned(CFStringCreateWithCharacters(std::ptr::null(), units.as_ptr(), n));
            let base = Owned(CTFontCreateUIFontForLanguage(UI_FONT_SYSTEM, ppem as f64, std::ptr::null()));
            if s.0.is_null() || base.0.is_null() {
                return None;
            }
            let font = Owned(CTFontCreateForString(base.0, s.0, Range { location: 0, length: n }));
            if font.0.is_null() || postscript_name(font.0).as_deref() == Some("LastResort") {
                return None;
            }
            let mut glyphs = [0u16; 2];
            if !CTFontGetGlyphsForCharacters(font.0, units.as_ptr(), glyphs.as_mut_ptr(), n) || glyphs[0] == 0 {
                return None;
            }
            let mut r = Rect::default();
            CTFontGetBoundingRectsForGlyphs(font.0, 0, glyphs.as_ptr(), &mut r, 1);
            let mut adv = Point::default();
            CTFontGetAdvancesForGlyphs(font.0, 0, glyphs.as_ptr(), &mut adv, 1);
            let (left, bottom) = (r.origin.x.floor() as i32, r.origin.y.floor() as i32);
            let (right, top) = ((r.origin.x + r.size.x).ceil() as i32, (r.origin.y + r.size.y).ceil() as i32);
            let (width, rows) = ((right - left).max(0) as u32, (top - bottom).max(0) as u32);
            if width == 0 || rows == 0 || width > 1024 || rows > 1024 {
                return None;
            }
            let color = CTFontGetSymbolicTraits(font.0) & COLOR_GLYPHS != 0;
            let mut rgba = vec![0u8; (width * rows * 4) as usize];
            let space = CGColorSpaceCreateDeviceRGB();
            let cx = CGBitmapContextCreate(rgba.as_mut_ptr().cast(), width as usize, rows as usize, 8, width as usize * 4, space, RGBA);
            CGColorSpaceRelease(space);
            if cx.is_null() {
                return None;
            }
            CGContextSetRGBFillColor(cx, 1.0, 1.0, 1.0, 1.0);
            let at = Point { x: -left as f64, y: -bottom as f64 };
            CTFontDrawGlyphs(font.0, glyphs.as_ptr(), &at, 1, cx);
            CGContextRelease(cx);
            for p in rgba.chunks_exact_mut(4) {
                let a = p[3] as u32;
                if a != 0 && a != 255 {
                    for v in &mut p[..3] {
                        *v = ((*v as u32 * 255 + a / 2) / a).min(255) as u8;
                    }
                }
            }
            if rgba.chunks_exact(4).all(|p| p[3] == 0) {
                return None;
            }
            Some(Glyph { width, rows, left, top, advance: adv.x.round() as i32, color, rgba })
        }
    }

    unsafe fn postscript_name(font: Ref) -> Option<String> {
        let s = Owned(unsafe { CTFontCopyPostScriptName(font) });
        if s.0.is_null() {
            return None;
        }
        let n = unsafe { CFStringGetLength(s.0) };
        let mut buf = vec![0u16; n as usize];
        unsafe { CFStringGetCharacters(s.0, Range { location: 0, length: n }, buf.as_mut_ptr()) };
        Some(String::from_utf16_lossy(&buf))
    }
}
