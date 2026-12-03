//! The system's fonts: a character's glyph drawn by a font of the
//! system's that has it (a color emoji font first for an emoji), for what
//! none of the game's fonts has. One way on every system: the system's
//! font folders read (each file mapped, nothing loaded till used), the
//! font for a character found by the fonts' cmaps in an order of the
//! system's own fonts, the glyph drawn by swash (outlines; color: COLR,
//! CBDT, sbix).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use swash::scale::image::Content;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::Format;
use swash::{FontDataRef, FontRef};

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

/// A face of a font file (a collection has several).
struct Face {
    file: usize,
    index: usize,
    /// It draws in colour (a COLR, CBDT or sbix table).
    color: bool,
}

struct Fonts {
    files: Vec<memmap2::Mmap>,
    /// In the order they're tried.
    faces: Vec<Face>,
}

impl Fonts {
    fn font(&self, f: &Face) -> Option<FontRef<'_>> {
        FontRef::from_index(&self.files[f.file], f.index)
    }
}

/// The system's font folders.
fn folders() -> Vec<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let mut v = Vec::new();
    if cfg!(target_os = "macos") {
        v.extend(["/System/Library/Fonts", "/Library/Fonts"].map(PathBuf::from));
        v.extend(home.map(|h| h.join("Library/Fonts")));
        // Fonts the system downloads (PingFang and others).
        if let Ok(d) = std::fs::read_dir("/System/Library/AssetsV2") {
            v.extend(d.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("com_apple_MobileAsset_Font")).map(|e| e.path()));
        }
    } else if cfg!(windows) {
        v.extend(std::env::var_os("WINDIR").map(|w| PathBuf::from(w).join("Fonts")));
        v.extend(std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Microsoft\\Windows\\Fonts")));
    } else {
        v.extend(["/usr/share/fonts", "/usr/local/share/fonts"].map(PathBuf::from));
        match std::env::var_os("XDG_DATA_HOME") {
            Some(d) => v.push(PathBuf::from(d).join("fonts")),
            None => v.extend(home.as_ref().map(|h| h.join(".local/share/fonts"))),
        }
        v.extend(home.map(|h| h.join(".fonts")));
    }
    v
}

/// The system's own fonts for text and its fallback, before the rest (file
/// names, lowercase): what the system would show a character in.
const FIRST: &[&str] = if cfg!(target_os = "macos") {
    &["sfns.ttf", "helvetica.ttc", "applesdgothicneo.ttc", "pingfang.ttc", "hiragino sans gb.ttc", "geezapro.ttc", "kohinoor.ttc", "applesymbols.ttf", "apple color emoji.ttc"]
} else if cfg!(windows) {
    &["segoeui.ttf", "arial.ttf", "seguisym.ttf", "msyh.ttc", "yugothr.ttc", "meiryo.ttc", "malgun.ttf", "nirmala.ttf", "ebrima.ttf", "seguiemj.ttf"]
} else {
    &["notosans-regular.ttf", "dejavusans.ttf", "liberationsans-regular.ttf", "notosanscjk-regular.ttc", "notosanscjksc-regular.otf", "notocoloremoji.ttf", "symbola.ttf"]
};

/// Not a font to draw with: macOS's last resort (a box for anything).
const NEVER: &[&str] = &["lastresort.otf"];

fn font_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(d) = std::fs::read_dir(dir) else { return };
    for e in d.flatten() {
        let p = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            font_files(&p, out);
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "otc")) {
            out.push(p);
        }
    }
}

/// Where a file goes in the order: the system's own first, then regular
/// faces before bold, italic and the like.
fn rank(p: &Path) -> (usize, bool) {
    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let first = FIRST.iter().position(|f| *f == name).unwrap_or(FIRST.len());
    let styled = ["bold", "italic", "oblique", "black", "light", "thin", "medium", "heavy", "condensed"].iter().any(|s| name.contains(s));
    (first, styled)
}

fn fonts() -> &'static Fonts {
    static F: OnceLock<Fonts> = OnceLock::new();
    F.get_or_init(|| {
        let mut paths = Vec::new();
        for d in folders() {
            font_files(&d, &mut paths);
        }
        paths.retain(|p| !NEVER.iter().any(|n| p.file_name().is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(n))));
        paths.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.cmp(b)));
        paths.dedup();
        let mut fonts = Fonts { files: Vec::new(), faces: Vec::new() };
        for p in &paths {
            let Ok(file) = std::fs::File::open(p) else { continue };
            // Mapped: read only where a font is looked at. The system's
            // font files don't change under a running game.
            let Ok(map) = (unsafe { memmap2::Mmap::map(&file) }) else { continue };
            let Some(data) = FontDataRef::new(&map) else { continue };
            let file = fonts.files.len();
            for (index, font) in data.fonts().enumerate() {
                let color = [b"COLR", b"CBDT", b"sbix"].iter().any(|t| font.table(swash::tag_from_bytes(t)).is_some());
                fonts.faces.push(Face { file, index, color });
            }
            fonts.files.push(map);
        }
        log::info!("the system's fonts: {} faces in {} files", fonts.faces.len(), fonts.files.len());
        fonts
    })
}

/// Shown as an emoji (a picture) unasked: Unicode's Emoji_Presentation,
/// near enough.
fn emoji(c: char) -> bool {
    matches!(
        c as u32,
        0x1F000..=0x1FAFF
            | 0x231A
            | 0x231B
            | 0x23E9..=0x23EC
            | 0x23F0
            | 0x23F3
            | 0x25FD
            | 0x25FE
            | 0x2614
            | 0x2615
            | 0x2648..=0x2653
            | 0x267F
            | 0x2693
            | 0x26A1
            | 0x26AA
            | 0x26AB
            | 0x26BD
            | 0x26BE
            | 0x26C4
            | 0x26C5
            | 0x26CE
            | 0x26D4
            | 0x26EA
            | 0x26F2
            | 0x26F3
            | 0x26F5
            | 0x26FA
            | 0x26FD
            | 0x2705
            | 0x270A
            | 0x270B
            | 0x2728
            | 0x274C
            | 0x274E
            | 0x2753..=0x2755
            | 0x2757
            | 0x2795..=0x2797
            | 0x27B0
            | 0x27BF
            | 0x2B1B
            | 0x2B1C
            | 0x2B50
            | 0x2B55
    )
}

/// `c` drawn `ppem` pixels to the em by the system's font for it; none if
/// the system has no font with it or it draws nothing.
pub fn glyph(c: char, ppem: u32) -> Option<Glyph> {
    let fonts = fonts();
    // An emoji: the color fonts first, then the rest in order.
    let colored = emoji(c);
    let order = fonts.faces.iter().filter(|f| colored && f.color).chain(fonts.faces.iter().filter(|f| !(colored && f.color)));
    for face in order {
        let Some(font) = fonts.font(face) else { continue };
        let id = font.charmap().map(c);
        if id == 0 {
            continue;
        }
        if let Some(g) = draw(font, id, ppem) {
            return Some(g);
        }
    }
    None
}

fn draw(font: FontRef<'_>, id: u16, ppem: u32) -> Option<Glyph> {
    static CX: Mutex<Option<ScaleContext>> = Mutex::new(None);
    let mut cx = CX.lock().unwrap();
    let cx = cx.get_or_insert_with(ScaleContext::new);
    let mut scaler = cx.builder(font).size(ppem as f32).hint(false).build();
    let image = Render::new(&[Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline]).format(Format::Alpha).render(&mut scaler, id)?;
    let p = image.placement;
    let (width, rows) = (p.width, p.height);
    if width == 0 || rows == 0 || width > 1024 || rows > 1024 {
        return None;
    }
    let n = (width * rows) as usize;
    let (color, rgba) = match image.content {
        Content::Color if image.data.len() >= n * 4 => (true, image.data[..n * 4].to_vec()),
        Content::Mask if image.data.len() >= n => (false, image.data[..n].iter().flat_map(|&a| [255, 255, 255, a]).collect()),
        _ => return None,
    };
    if rgba.chunks_exact(4).all(|p| p[3] == 0) {
        return None;
    }
    let advance = font.glyph_metrics(&[]).scale(ppem as f32).advance_width(id).round() as i32;
    Some(Glyph { width, rows, left: p.left, top: p.top, advance, color, rgba })
}
