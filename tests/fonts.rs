//! The system's fonts: a Cyrillic, a CJK character and an emoji found
//! and drawn (the emoji in colour); `WC3RUN_FONTS_TGA=<file>`: them in a
//! row, to look at.

use wc3_run::fonts;

#[test]
fn system_fonts() {
    let chars = ['Ж', '中', '한', '😀', '🐉', '★'];
    let glyphs: Vec<_> = chars.iter().map(|&c| (c, fonts::glyph(c, 32))).collect();
    for (c, g) in &glyphs {
        let g = g.as_ref().unwrap_or_else(|| panic!("no glyph for {c}"));
        assert!(g.width > 4 && g.rows > 4 && g.advance > 4, "{c}: {}x{}, advance {}", g.width, g.rows, g.advance);
        assert_eq!(g.rgba.len(), (g.width * g.rows * 4) as usize);
    }
    for c in ['😀', '🐉'] {
        assert!(glyphs.iter().find(|g| g.0 == c).unwrap().1.as_ref().unwrap().color, "{c} not in colour");
    }
    assert!(!glyphs[0].1.as_ref().unwrap().color);
    assert!(fonts::glyph('\u{10FFFD}', 32).is_none(), "a private character drawn");

    if let Some(path) = std::env::var_os("WC3RUN_FONTS_TGA") {
        // On a dark ground, each on the baseline at 48.
        let (w, h) = (64 * glyphs.len(), 64usize);
        let mut px = vec![[40u8, 40, 40, 255]; w * h];
        for (i, (_, g)) in glyphs.iter().enumerate() {
            let g = g.as_ref().unwrap();
            for y in 0..g.rows as i32 {
                for x in 0..g.width as i32 {
                    let (dx, dy) = (i as i32 * 64 + 8 + g.left + x, 48 - g.top + y);
                    if !(0..w as i32).contains(&dx) || !(0..h as i32).contains(&dy) {
                        continue;
                    }
                    let s = &g.rgba[((y * g.width as i32 + x) * 4) as usize..][..4];
                    let d = &mut px[dy as usize * w + dx as usize];
                    let a = s[3] as u32;
                    for k in 0..3 {
                        d[k] = ((s[k] as u32 * a + d[k] as u32 * (255 - a)) / 255) as u8;
                    }
                }
            }
        }
        // TGA: uncompressed true colour, the top row first, BGRA.
        let mut out = vec![0u8, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        out.extend((w as u16).to_le_bytes());
        out.extend((h as u16).to_le_bytes());
        out.extend([32, 0x28]);
        for p in &px {
            out.extend([p[2], p[1], p[0], p[3]]);
        }
        std::fs::write(path, out).unwrap();
    }
}
