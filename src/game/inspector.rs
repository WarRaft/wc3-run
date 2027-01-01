//! The UI's frames as a tree, for the editor (`WC3RUN_INSPECT=<port>`:
//! the editor's, listening on 127.0.0.1 at that port; one JSON object a
//! line each way, as `src/jass/debug.rs`) and the layers view.
//!
//! To the editor: `{"event": "tree", "frames": [{"id", "parent", "name",
//! "context", "class", "simple", "visible", "rect": [left, bottom,
//! right, top], "layer" (a region's draw layer, else null), "level",
//! "points":
//! [{"point": "TOPLEFT", "to" (another's id; none: absolute),
//! "toPoint", "x", "y"}], "textures": [{"field": "BackdropBackground",
//! "file"}], "text", "model"}]}` (every frame known, a simple frame's regions as its
//! children, a parent before its children, in
//! their order; sent again when it changed, looked at twice a second),
//! `{"event": "picked", "id"}` (a click in the layers view; 0: nothing).
//! `{"event": "dragged", "id", "change": {points, size?}, "was"}`: a frame
//! dragged in the layers view (moved, or resized by a corner) and let go;
//! `was` as it was before.
//! From it: `{"cmd": "select", "id"}` (lit in the layers view, its
//! children's draws with it; 0: nothing), `{"cmd": "set", "seq", "id",
//! "points"?: [as the tree's], "size"?: [width, height], "visible"?,
//! "text"?, "textures"?}` (made by the game's own functions at the next present,
//! answered `{"event": "applied", "seq", "error"}`, the tree sent again
//! then and after the next frame, laid out). `{"cmd": "mouse", "seq",
//! "do": "move" | "click" | "rclick" | "dclick", "at": [x, y]}`: the mouse
//! in the game's window (0.8 × 0.6), `{"cmd": "key", "seq", "key": "0x1B"}`
//! a key (a virtual key's number), both answered `applied` once given;
//! `{"cmd": "shot", "path"}`: the frame's picture written there (a BMP).
//! To it also `{"event": "state", "state"}` when it changes: `menu`,
//! `loading` (a map's loading screen), `game` (the map's interface is
//! made).
//!
//! From Game.dll 1.26a's memory:
//!
//! - **The frames**: the named ones (the tables `BlzGetFrameByName`
//!   looks in, `drawers::names`); a CFrame's parent at its +0x20 (from
//!   there to the top), its children at its +0x1C (a node's +0xC the
//!   child, +8 the next: from each top down); a simple frame's parent at
//!   its +0x6C, its CSimpleTop at +0x68 and the top's lists of the frames
//!   it draws (+0x194 + stratum * 0xC, 10 strata: a node's +8 the frame,
//!   +4 the next).
//! - **A frame's class** by its RTTI (`.?AVCBackdropFrame@@`).
//! - **Where it is**: its CLayoutFrame (a CFrame's at its +0xB4, a simple
//!   frame is one) +0x44 the bottom, +0x48 the left, +0x4C the top, +0x50
//!   the right, in the screen's units (0.8 by 0.6).
//! - **Shown**: a CFrame's +0xB0 bit 0 clear (CLayer's Show clears it), a
//!   simple frame's +0x94 not 0.
//! - **Points** (`SetPoint`, +0x606770): a CLayoutFrame's +8 + point * 4,
//!   a CFramePointRelative (+4 the other's CLayoutFrame, +8 its point,
//!   +0xC, +0x10 the offset) or CFramePointAbsolute (+4, +8).
//! - **Regions**: a simple frame's lists by draw layer (+0xDC + layer *
//!   0xC, the first node at +8; a node's +4 the next, +8 the region); a
//!   region a CLayoutFrame itself (its points and rectangle as a frame's),
//!   its parent at +0x74; a CSimpleTexture's texture at +0x8C.
//! - **Textures**: a CBlpTexture's file at its +0x20; a CBackdropFrame's
//!   background at +0x178, its edge at +0x17C.
//! - **Text**: a CTextFrame's at +0x1E8, a CSimpleFontString's at +0x9C
//!   (its FDF name at +0x84: a region's name, though no table has it),
//!   UTF-8.
//! - **Models**: a CSpriteFrame's handle entry at +0x178, the CSpriteUber
//!   there, its model at +0x30, the file at the model's +0x14.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};

use crate::cpu::Cpu;
use crate::{hook, mem};

fn rd(at: u32) -> u32 {
    if at < 0x1_0000 || !mem::readable(at, 4) {
        return 0;
    }
    unsafe { mem::read_u32(at) }
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

/// One frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: u32,
    /// 0: a top.
    pub parent: u32,
    pub name: Option<String>,
    pub context: u32,
    /// How `BlzGetOriginFrame` finds it, if it does: the kind, the index.
    pub origin: Option<(u32, u32)>,
    /// The number `BlzFrameGetChild` finds it by under its parent (a
    /// region: none).
    pub child: Option<u32>,
    pub class: String,
    pub simple: bool,
    pub visible: bool,
    /// Left, bottom, right, top.
    pub rect: [f32; 4],
    /// Its size as set (its CLayoutFrame's +0x58, +0x5C; 0: by its
    /// points).
    pub size: [f32; 2],
    /// A simple frame's region (a CSimpleTexture, a CSimpleFontString):
    /// its draw layer (0 BACKGROUND .. 4 HIGHLIGHT).
    pub layer: Option<u32>,
    /// Its level: a simple frame's +0x84 (its region's its own), a
    /// CFrame's priority.
    pub level: i32,
    pub points: Vec<Point>,
    /// What it draws: (the field, as FDF says it; the file).
    pub textures: Vec<(&'static str, String)>,
    /// Its text (a CTextFrame's, a CSimpleFontString's), as the game
    /// shows it (`|c` colours and all).
    pub text: Option<String>,
    /// Its model (a CSpriteFrame's).
    pub model: Option<String>,
}

/// A string the game keeps (UTF-8, up to its 0), at most 4 KiB.
fn utf8(at: u32) -> Option<String> {
    if at < 0x1_0000 || !mem::readable(at, 1) {
        return None;
    }
    let mut bytes = Vec::new();
    while bytes.len() < 4096 && mem::readable(at + bytes.len() as u32, 1) {
        let b = unsafe { mem::slice(at + bytes.len() as u32, 1) }[0];
        if b == 0 {
            break;
        }
        bytes.push(b);
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// A sprite's model: its handle's entry at +0x178, the CSpriteUber
/// there, its model at +0x30, the model's file at +0x14.
pub(crate) fn model(f: u32) -> Option<String> {
    let file = utf8(rd(rd(rd(rd(f + 0x178)) + 0x30) + 0x14))?;
    let low = file.to_ascii_lowercase();
    (low.ends_with(".mdl") || low.ends_with(".mdx")).then_some(file)
}

/// A point it's set by: its own point (0 TOPLEFT .. 8 BOTTOMRIGHT), and
/// another's point and the offset, or a place on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub point: u32,
    /// The other frame (or region) and its point; None: absolute.
    pub to: Option<(u32, u32)>,
    pub x: f32,
    pub y: f32,
}

/// The frame points' names, by number (`FRAMEPOINT_*`, FDF's).
pub const POINTS: [&str; 9] = ["TOPLEFT", "TOP", "TOPRIGHT", "LEFT", "CENTER", "RIGHT", "BOTTOMLEFT", "BOTTOM", "BOTTOMRIGHT"];

/// A CLayoutFrame's points (at its +8, one for each point, 0: not set):
/// a CFramePointRelative (+4 the other's CLayoutFrame, +8 its point,
/// +0xC x, +0x10 y) or a CFramePointAbsolute (+4 x, +8 y).
fn points(layout: u32, ids: &HashMap<u32, u32>) -> Vec<Point> {
    let mut out = Vec::new();
    for i in 0..9 {
        let p = rd(layout + 8 + i * 4);
        if p == 0 {
            continue;
        }
        match class(p).as_str() {
            "CFramePointRelative" => {
                let other = rd(p + 4);
                out.push(Point { point: i, to: Some((ids.get(&other).copied().unwrap_or(other), rd(p + 8))), x: real(p + 0xC), y: real(p + 0x10) });
            }
            "CFramePointAbsolute" => out.push(Point { point: i, to: None, x: real(p + 4), y: real(p + 8) }),
            _ => {}
        }
    }
    out
}

/// A texture's file (a CBlpTexture's name at its +0x20), or what it is
/// (`CTexTexture`: made by the game).
pub(crate) fn texture(t: u32) -> Option<String> {
    if t == 0 {
        return None;
    }
    let c = class(t);
    let name = rd(t + 0x20);
    if c == "CBlpTexture" && name != 0 && mem::readable(name, 1) {
        return Some(unsafe { mem::read_text(name) });
    }
    (!c.is_empty()).then_some(c)
}

/// A simple frame's regions: its lists by draw layer (+0xDC + layer *
/// 0xC: the first node at +8; a node's +4 the next, +8 the region).
pub(crate) fn regions(f: u32) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for layer in 0..5 {
        let mut node = rd(f + 0xDC + layer * 0xC + 8);
        while (node as i32) > 0 && out.len() < 1000 {
            let r = rd(node + 8);
            if r != 0 {
                out.push((r, layer));
            }
            node = rd(node + 4);
        }
    }
    out
}

/// An object's class, by its RTTI (the vtable's -4: the complete object
/// locator, its +0xC the type descriptor, the name at its +8:
/// `.?AVCFrame@@`).
pub fn class(obj: u32) -> String {
    let vt = rd(obj);
    let td = rd(rd(vt.wrapping_sub(4)) + 0xC);
    if vt < 0x1_0000 || td < 0x1_0000 || !mem::readable(td + 8, 4) {
        return String::new();
    }
    let s = unsafe { mem::read_text(td + 8) };
    s.strip_prefix(".?AV").and_then(|s| s.strip_suffix("@@")).map(str::to_string).unwrap_or_default()
}

/// Whether an object is of a class or one made of it (the RTTI's
/// hierarchy: the locator's +0x10, its +8 how many, +0xC the bases'
/// descriptors, each's +0 its type's).
pub(crate) fn is_a(obj: u32, want: &str) -> bool {
    if class(obj).is_empty() {
        return false;
    }
    let h = rd(rd(rd(obj) - 4) + 0x10);
    (0..rd(h + 8).min(32)).any(|i| {
        let td = rd(rd(rd(h + 0xC) + i * 4));
        td >= 0x1_0000 && mem::readable(td + 8, 4) && unsafe { mem::read_text(td + 8) }.strip_prefix(".?AV").and_then(|s| s.strip_suffix("@@")) == Some(want)
    })
}

/// A CFrame's children, in their order.
fn children(frame: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut node = rd(frame + 0x1C);
    while (node as i32) > 0 && out.len() < 10_000 {
        let c = rd(node + 0xC);
        if c != 0 {
            out.push(c);
        }
        node = rd(node + 8);
    }
    out
}

/// A CSimpleTop's frames (its strata's lists).
fn drawn_by(top: u32) -> Vec<u32> {
    let mut out = Vec::new();
    for s in 0..10 {
        let list = top + 0x194 + s * 0xC;
        let mut node = rd(list + 8);
        while (node as i32) > 0 && out.len() < 100_000 {
            let f = rd(node + 8);
            if f != 0 {
                out.push(f);
            }
            node = rd(node + 4);
        }
    }
    out
}

fn parent(f: u32, simple: bool) -> u32 {
    rd(f + if simple { 0x6C } else { 0x20 })
}

/// Every frame known now, a parent before its children.
pub fn tree() -> Vec<Node> {
    let names = super::drawers::names();
    // Each frame and whether it's simple.
    let mut simple: HashMap<u32, bool> = names.iter().map(|(&f, n)| (f, n.simple)).collect();
    let tops: HashSet<u32> = names.iter().filter(|(_, n)| n.simple).map(|(&f, _)| rd(f + 0x68)).filter(|&t| t != 0).collect();
    for t in tops {
        for f in drawn_by(t) {
            simple.entry(f).or_insert(true);
        }
    }
    // The origin frames: many have no name and aren't drawn now (the
    // command card's buttons, the items').
    let origins = super::frames::origins();
    for (&f, &(_, _, complex)) in &origins {
        simple.entry(f).or_insert(!complex);
    }
    // Not a frame (gone, or not made yet): no class.
    simple.retain(|&f, _| !class(f).is_empty());
    // Up to the tops.
    let mut todo: Vec<u32> = simple.keys().copied().collect();
    while let Some(f) = todo.pop() {
        let s = simple[&f];
        let p = parent(f, s);
        if p != 0 && !simple.contains_key(&p) && !class(p).is_empty() {
            simple.insert(p, s);
            todo.push(p);
        }
    }
    // A CFrame's children down from each.
    let mut todo: Vec<u32> = simple.iter().filter(|(_, s)| !**s).map(|(&f, _)| f).collect();
    let mut kids: HashMap<u32, Vec<u32>> = HashMap::new();
    while let Some(f) = todo.pop() {
        let c = children(f);
        for &k in &c {
            if !simple.contains_key(&k) {
                simple.insert(k, false);
                todo.push(k);
            }
        }
        kids.insert(f, c);
    }
    // A simple frame's down from each (shown or not).
    let mut todo: Vec<u32> = simple.iter().filter(|(_, s)| **s).map(|(&f, _)| f).collect();
    while let Some(f) = todo.pop() {
        for k in super::frames::children_of(f, false) {
            if !simple.contains_key(&k) && !class(k).is_empty() {
                simple.insert(k, true);
                todo.push(k);
            }
        }
    }
    // A simple frame's children: those whose parent it is.
    let mut all: Vec<u32> = simple.keys().copied().collect();
    all.sort();
    for &f in &all {
        if simple[&f] {
            let p = parent(f, true);
            if simple.get(&p) == Some(&true) {
                kids.entry(p).or_default().push(f);
            }
        }
    }
    let node = |f: u32| {
        let s = simple[&f];
        let l = if s { f } else { f + 0xB4 };
        let p = parent(f, s);
        let n = names.get(&f);
        Node {
            id: f,
            parent: if simple.get(&p) == Some(&s) { p } else { 0 },
            name: n.map(|n| n.name.clone()),
            context: n.map_or(0, |n| n.context),
            origin: origins.get(&f).map(|&(k, i, _)| (k, i)),
            child: None,
            class: class(f),
            simple: s,
            visible: if s { rd(f + 0x94) != 0 } else { rd(f + 0xB0) & 1 == 0 },
            rect: [real(l + 0x48), real(l + 0x44), real(l + 0x50), real(l + 0x4C)],
            size: [real(l + 0x58), real(l + 0x5C)],
            layer: None,
            level: rd(f + if s { 0x84 } else { 0xA8 }) as i32,
            points: Vec::new(),
            textures: Vec::new(),
            text: None,
            model: None,
        }
    };
    // From the tops down, children in their order (a CFrame's as its
    // list; the others' by address).
    let mut out = Vec::with_capacity(all.len());
    let mut seen = HashSet::new();
    let mut stack: Vec<u32> = all.iter().rev().copied().filter(|&f| node(f).parent == 0).collect();
    while let Some(f) = stack.pop() {
        if !seen.insert(f) {
            continue;
        }
        let n = node(f);
        let (s, context) = (n.simple, n.context);
        out.push(n);
        // A simple frame's regions first, as FDF has them (their context
        // the frame's: `BlzGetFrameByName` finds them so).
        if s {
            for (r, layer) in regions(f) {
                if !seen.insert(r) {
                    continue;
                }
                let class = class(r);
                let mut textures = Vec::new();
                if class == "CSimpleTexture"
                    && let Some(t) = texture(rd(r + 0x8C))
                {
                    textures.push(("File", t));
                }
                out.push(Node { id: r, parent: f, name: None, context, origin: None, child: None, class, simple: true, visible: true, rect: [real(r + 0x48), real(r + 0x44), real(r + 0x50), real(r + 0x4C)], size: [real(r + 0x58), real(r + 0x5C)], layer: Some(layer), level: rd(f + 0x84) as i32, points: Vec::new(), textures, text: None, model: None });
            }
        }
        if let Some(c) = kids.get(&f) {
            stack.extend(c.iter().rev().copied().filter(|k| simple.get(k) == Some(&simple[&f])));
        }
    }
    // Their points (another frame's by its id: its CLayoutFrame's
    // address, a CFrame's +0xB4) and textures (a CBackdropFrame's +0x178
    // the background, +0x17C the edge).
    let ids: HashMap<u32, u32> = out.iter().map(|n| (if n.simple { n.id } else { n.id + 0xB4 }, n.id)).collect();
    // Each child's number among its parent's.
    let mut placed: HashMap<u32, Vec<u32>> = HashMap::new();
    for n in out.iter_mut().filter(|n| n.parent != 0 && n.layer.is_none()) {
        let all = placed.entry(n.parent).or_insert_with(|| super::frames::places_now(n.parent, !n.simple));
        n.child = all.iter().position(|&c| c == n.id).map(|i| i as u32);
    }
    for n in &mut out {
        n.points = points(if n.simple { n.id } else { n.id + 0xB4 }, &ids);
        // A CTextFrame's text at +0x1E8, a CSimpleFontString's at +0x9C
        // (its FDF name at +0x84, a CSimpleTexture's too).
        match n.class.as_str() {
            "CTextFrame" => n.text = utf8(rd(n.id + 0x1E8)),
            "CSimpleFontString" => {
                n.text = utf8(rd(n.id + 0x9C));
                n.name = utf8(rd(n.id + 0x84)).filter(|s| !s.is_empty());
            }
            "CSpriteFrame" => n.model = model(n.id),
            "CSimpleTexture" => n.name = utf8(rd(n.id + 0x84)).filter(|s| !s.is_empty()),
            _ => {}
        }
        // A simple button's icon: its normal state's texture (+0x15C).
        let normal = if button(&n.class) { rd(n.id + 0x15C) } else { 0 };
        if normal != 0
            && let Some(t) = texture(rd(normal + 0x8C))
        {
            n.textures.push(("NormalTexture", t));
        }
        if n.class == "CBackdropFrame" {
            for (field, at) in [("BackdropBackground", 0x178), ("BackdropEdgeFile", 0x17C)] {
                if let Some(t) = texture(rd(n.id + at)) {
                    n.textures.push((field, t));
                }
            }
        }
    }
    out
}

/// The tree to be looked at again at the next presents (a change made:
/// at once, and after the next frame's drawn, which lays it out).
static AGAIN: Mutex<u32> = Mutex::new(0);

/// A thiscall of the game's.
fn call(cpu: &mut dyn Cpu, f: u32, this: u32, args: &[u32]) {
    hook::call_fast(cpu, f, this, 0, args);
}

/// CTextFrame's SetText (thiscall, the text: copied) and
/// CSimpleFontString's (the same).
const TEXT_FRAME_SET_TEXT: u32 = 0x6F61_1D40;
const FONT_STRING_SET_TEXT: u32 = 0x6F60_CA10;

/// CSimpleTexture's SetTexture (thiscall: a file, its flags; `.blp`
/// added to a name without an extension, green when there's none).
const SIMPLE_TEXTURE_SET: u32 = 0x6F60_E090;
/// CSimpleStatusBar's texture by its file (made, if it has none), in a
/// layer (2 ARTWORK, as its FDF's BarTexture).
const BAR_SET_TEXTURE: u32 = 0x6F60_E610;
/// A texture loaded (ECX the file, EDX a CStatus for its errors; flags,
/// 0, 1 as SetTexture passes them): its object, one reference ours, or 0.
const TEXTURE_LOAD: u32 = 0x6F4E_3BE0;
/// CStatus: its vtable, its destructor (thiscall; its messages freed).
const STATUS_VTABLE: u32 = 0x6F87_5F28;
const STATUS_DROP: u32 = 0x6F4C_3E90;
/// A texture's reference taken (ECX), given back (ECX).
const TEXTURE_REF: u32 = 0x6F4C_40E0;
const TEXTURE_UNREF: u32 = 0x6F4C_40A0;
/// CBackdropFrame's textures set (thiscall: the background, its corner
/// flags (+0x1B0), corner size (+0x1B4), the edge, blended): each taken
/// a reference of, the old ones let go (its +0xF0), laid out again.
const BACKDROP_SET: u32 = 0x6F61_F630;

/// CSpriteFrame's model set (thiscall: the file, -1, 0, as the game's
/// own calls pass them): loaded, the old one let go.
const SPRITE_SET_MODEL: u32 = 0x6F60_F360;

/// Whether the game's files have `name` (Storm's SFileOpenFileEx #268
/// over all its archives, the map's too; closed again, #253).
pub(crate) fn game_has(cpu: &mut dyn Cpu, name: &str) -> Result<bool, String> {
    let storm = crate::loader::find("storm.dll").ok_or("no Storm.dll")?;
    let f = |o: &str| crate::loader::export(storm, o).ok_or(format!("Storm.dll {o}"));
    let (open, close) = (f("#268")?, f("#253")?);
    let at = guest_str(name)?;
    let out = crate::win::heap::alloc(4);
    let ok = cpu.call(open, &[0, at, 0, out]);
    let h = unsafe { mem::read_u32(out) };
    crate::win::heap::free(at);
    crate::win::heap::free(out);
    if ok != 0 && h != 0 {
        cpu.call(close, &[h]);
        return Ok(true);
    }
    Ok(false)
}

/// A file given to the game: in a buffer of ours, `free`d by the caller.
pub(crate) fn guest_str(text: &str) -> Result<u32, String> {
    let at = crate::win::heap::alloc(text.len() as u32 + 1);
    if at == 0 {
        return Err("no memory for the text".into());
    }
    unsafe { mem::write(at, text.as_bytes()) };
    Ok(at)
}

/// A texture of the game's files (`.blp` added to a name without an
/// extension, as SetTexture does), one reference ours.
pub(super) fn load_texture(cpu: &mut dyn Cpu, file: &str) -> Result<u32, String> {
    let file = if file.rsplit(['\\', '/']).next().unwrap_or("").contains('.') { file.to_string() } else { format!("{file}.blp") };
    let at = guest_str(&file)?;
    // A CStatus as SetTexture has on its stack: an empty list (its head
    // its own, the link's complement after it).
    let status = crate::win::heap::alloc(16);
    if status == 0 {
        crate::win::heap::free(at);
        return Err("no memory for a status".into());
    }
    let words: Vec<u8> = [STATUS_VTABLE, 0, status + 8, !(status + 8)].iter().flat_map(|w| w.to_le_bytes()).collect();
    unsafe { mem::write(status, &words) };
    let t = hook::call_fast(cpu, TEXTURE_LOAD, at, status, &[0x11, 0, 1]);
    call(cpu, STATUS_DROP, status, &[]);
    crate::win::heap::free(status);
    crate::win::heap::free(at);
    if t == 0 {
        return Err(format!("{file}: no such texture in the game's files"));
    }
    Ok(t)
}

/// Whether the game can load one.
pub(super) fn is_texture(cpu: &mut dyn Cpu, file: &str) -> bool {
    let t = load_texture(cpu, file);
    if let Ok(t) = t {
        hook::call_fast(cpu, TEXTURE_UNREF, t, 0, &[]);
    }
    t.is_ok()
}

/// One change (`{"cmd": "set", "id", "points"?, "size"?, "visible"?,
/// "text"?, "textures"?}`) made by the game's own functions: the points
/// cleared and set again (`SetPoint`, `SetAbsPoint`), the size
/// (`SetWidth`, `SetHeight`), shown or hidden (a CFrame's CLayer, a
/// CSimpleFrame's), the text (a CTextFrame's, a CSimpleFontString's
/// SetText), the textures (`[{field, file}]`: a CSimpleTexture's File by
/// its SetTexture, a CBackdropFrame's BackdropBackground and
/// BackdropEdgeFile loaded and set by its own setter).
fn apply(cpu: &mut dyn Cpu, v: &serde_json::Value) -> Result<(), String> {
    use super::frames::*;
    let id = v["id"].as_u64().ok_or("no id")? as u32;
    let nodes = LAST.lock().unwrap().clone();
    let by: HashMap<u32, &Node> = nodes.iter().map(|n| (n.id, n)).collect();
    let n = by.get(&id).ok_or_else(|| format!("no frame {id:#x} (gone?)"))?;
    let layout = |n: &Node| if n.simple { n.id } else { n.id + 0xB4 };
    let f = |x: &serde_json::Value| (x.as_f64().unwrap_or(0.0) as f32).to_bits();
    if let Some(points) = v["points"].as_array() {
        let point = |p: &serde_json::Value, key: &str| -> Result<u32, String> {
            let name = p[key].as_str().ok_or_else(|| format!("no {key}"))?;
            POINTS.iter().position(|x| *x == name).map(|i| i as u32).ok_or_else(|| format!("{name}: not a point ({})", POINTS.join(", ")))
        };
        // Checked before any's made.
        let mut made = Vec::new();
        for p in points {
            let at = point(p, "point")?;
            match p["to"].as_u64() {
                Some(to) => {
                    let o = by.get(&(to as u32)).ok_or_else(|| format!("no frame {to:#x} to set a point to"))?;
                    made.push((at, Some((layout(o), point(p, "toPoint")?)), f(&p["x"]), f(&p["y"])));
                }
                None => made.push((at, None, f(&p["x"]), f(&p["y"]))),
            }
        }
        call(cpu, CLEAR_ALL_POINTS, layout(n), &[1]);
        for (at, to, x, y) in made {
            match to {
                Some((o, op)) => call(cpu, SET_POINT, layout(n), &[at, o, op, x, y, 1]),
                None => call(cpu, SET_ABS_POINT, layout(n), &[at, x, y, 1]),
            }
        }
    }
    if let Some(size) = v["size"].as_array() {
        if let Some(w) = size.first() {
            call(cpu, SET_WIDTH, layout(n), &[f(w)]);
        }
        if let Some(h) = size.get(1) {
            call(cpu, SET_HEIGHT, layout(n), &[f(h)]);
        }
    }
    if let Some(show) = v["visible"].as_bool() {
        if n.layer.is_some() {
            return Err("a region is shown with its frame".into());
        }
        let func = match (n.simple, show) {
            (true, true) => SIMPLE_SHOW,
            (true, false) => SIMPLE_HIDE,
            (false, true) => LAYER_SHOW,
            (false, false) => LAYER_HIDE,
        };
        call(cpu, func, id, &[]);
    }
    if let Some(text) = v["text"].as_str() {
        set_text(cpu, id, text)?;
    }
    if let Some(textures) = v["textures"].as_array() {
        let mut want = Vec::new();
        for t in textures {
            let field = t["field"].as_str().ok_or("a texture with no field")?;
            want.push((field, t["file"].as_str().unwrap_or("")));
        }
        set_textures(cpu, id, &want, None)?;
    }
    if let Some(file) = v["model"].as_str() {
        set_model(cpu, id, file, u32::MAX)?;
    }
    Ok(())
}

/// A frame's text (a CTextFrame's, a CSimpleFontString's) by its SetText
/// (the text copied): Edit UI's and `BlzFrameSetText`'s.
pub(crate) fn set_text(cpu: &mut dyn Cpu, f: u32, text: &str) -> Result<(), String> {
    let f = button_text(f);
    if is_a(f, "CEditBox") {
        super::frame_values::set_edit_text(cpu, f, text);
        return Ok(());
    }
    if is_a(f, "CTextArea") {
        return super::frame_looks::set_area_text(cpu, f, text);
    }
    let func = match class(f).as_str() {
        "CTextFrame" | "CListBoxItem" => TEXT_FRAME_SET_TEXT,
        "CSimpleFontString" => FONT_STRING_SET_TEXT,
        c => return Err(format!("a {c} has no text of its own")),
    };
    let at = guest_str(text)?;
    call(cpu, func, f, &[at]);
    crate::win::heap::free(at);
    Ok(())
}

/// A text button's (TEXTBUTTON, GLUETEXTBUTTON: CTextButtonFrame and
/// its kinds) text: its ButtonText's CTextFrame, at its +0x1E4; any
/// other frame itself.
pub(crate) fn button_text(f: u32) -> u32 {
    let t = rd(f + 0x1E4);
    if class(f).contains("TextButton") && t != 0 && class(t) == "CTextFrame" { t } else { f }
}

/// A frame's text as the game has it (a CTextFrame's +0x1E8, a
/// CSimpleFontString's +0x9C), or none.
pub(crate) fn text_of(f: u32) -> Option<String> {
    let f = button_text(f);
    match class(f).as_str() {
        "CTextFrame" | "CListBoxItem" => utf8(rd(f + 0x1E8)),
        _ if is_a(f, "CEditBox") => Some(utf8(rd(f + 0x1E4)).unwrap_or_default()),
        "CSimpleFontString" => utf8(rd(f + 0x9C)),
        _ => None,
    }
}

/// CSimpleButton's texture of a state (thiscall: the state, a file; its
/// +0x158 + state × 4: 0 disabled, 1 normal, 3 pushed, the normal's
/// own; a CCommandButton's icons).
const BUTTON_SET_STATE_TEXTURE: u32 = 0x6F60_3220;

/// A simple button's class (its icons by state).
pub(crate) fn button(class: &str) -> bool {
    matches!(class, "CSimpleButton" | "CCommandButton")
}

/// A frame's textures (`[(field, file)]`; a file "": none): a
/// CSimpleTexture's File by its SetTexture, a CBackdropFrame's
/// BackdropBackground and BackdropEdgeFile loaded and set by its own
/// setter, a simple button's (a command button's) NormalTexture (its
/// icon, state 1; the disabled one's the game's)
/// setter (`blend`: its background blended, none: as it was). A missing
/// file refused, nothing changed. Edit UI's and `BlzFrameSetTexture`'s.
pub(crate) fn set_textures(cpu: &mut dyn Cpu, id: u32, want: &[(&str, &str)], blend: Option<bool>) -> Result<(), String> {
    let get = |field: &str| want.iter().rev().find(|(f, _)| *f == field).map(|(_, file)| *file);
    match class(id).as_str() {
        "CSimpleTexture" => {
            for (field, _) in want {
                if *field != "File" {
                    return Err(format!("a CSimpleTexture has a File, not {field}"));
                }
            }
            if let Some(file) = get("File") {
                // Checked first: a missing file would be green.
                let at = if file.is_empty() {
                    0
                } else {
                    let t = load_texture(cpu, file)?;
                    call(cpu, TEXTURE_UNREF, t, &[]);
                    guest_str(file)?
                };
                call(cpu, SIMPLE_TEXTURE_SET, id, &[at, 0]);
                if at != 0 {
                    crate::win::heap::free(at);
                }
            }
        }
        "CSimpleStatusBar" => {
            for (field, _) in want {
                if *field != "BarTexture" {
                    return Err(format!("a CSimpleStatusBar has a BarTexture, not {field}"));
                }
            }
            if let Some(file) = get("BarTexture") {
                let t = load_texture(cpu, file)?;
                call(cpu, TEXTURE_UNREF, t, &[]);
                let at = guest_str(file)?;
                call(cpu, BAR_SET_TEXTURE, id, &[at, 2]);
                crate::win::heap::free(at);
            }
        }
        "CBackdropFrame" => {
            let mut set = [rd(id + 0x178), rd(id + 0x17C)];
            for (field, _) in want {
                if !matches!(*field, "BackdropBackground" | "BackdropEdgeFile") {
                    return Err(format!("a CBackdropFrame has BackdropBackground and BackdropEdgeFile, not {field}"));
                }
            }
            // Ours loaded (a reference each), the kept ones a
            // reference taken: the setter lets the old ones go first.
            let mut loaded = Vec::new();
            for (i, field) in ["BackdropBackground", "BackdropEdgeFile"].into_iter().enumerate() {
                match get(field) {
                    Some("") => set[i] = 0,
                    Some(file) => match load_texture(cpu, file) {
                        Ok(t) => set[i] = t,
                        Err(e) => {
                            for t in loaded {
                                call(cpu, TEXTURE_UNREF, t, &[]);
                            }
                            return Err(e);
                        }
                    },
                    None if set[i] != 0 => call(cpu, TEXTURE_REF, set[i], &[]),
                    None => continue,
                }
                if set[i] != 0 {
                    loaded.push(set[i]);
                }
            }
            // An edge drawn by its corner flags: none, no edge.
            let corners = if set[1] == 0 { 0 } else { rd(id + 0x1B0) };
            let corners = if corners == 0 && set[1] != 0 { 0xFF } else { corners };
            let blended = blend.unwrap_or(rd(id + 0x194) != 0);
            call(cpu, BACKDROP_SET, id, &[set[0], corners, rd(id + 0x1B4), set[1], blended as u32]);
            for t in loaded {
                call(cpu, TEXTURE_UNREF, t, &[]);
            }
        }
        c if button(c) => {
            for (field, _) in want {
                if *field != "NormalTexture" {
                    return Err(format!("a {c} has a NormalTexture (its icon), not {field}"));
                }
            }
            if let Some(file) = get("NormalTexture") {
                if !file.is_empty() {
                    let t = load_texture(cpu, file)?;
                    call(cpu, TEXTURE_UNREF, t, &[]);
                }
                let at = guest_str(file)?;
                call(cpu, BUTTON_SET_STATE_TEXTURE, id, &[1, at]);
                crate::win::heap::free(at);
            }
        }
        c => return Err(format!("a {c}'s textures aren't changed here (a CSimpleTexture's File, a CBackdropFrame's background and edge, a button's NormalTexture, a CSimpleStatusBar's BarTexture)")),
    }
    Ok(())
}

/// A simple button's picture of a state (0 to 3); a missing file refused.
pub(crate) fn set_state_texture(cpu: &mut dyn Cpu, f: u32, state: u32, file: &str) -> Result<(), String> {
    if state > 3 {
        return Err(format!("a {} has no picture {state}", class(f)));
    }
    if !file.is_empty() {
        let t = load_texture(cpu, file)?;
        call(cpu, TEXTURE_UNREF, t, &[]);
    }
    let at = guest_str(file)?;
    call(cpu, BUTTON_SET_STATE_TEXTURE, f, &[state, at]);
    crate::win::heap::free(at);
    Ok(())
}

/// A CBackdropFrame's background and edge, its border's pieces, whether
/// tiled, blended; a missing file refused, nothing changed.
pub(crate) fn set_backdrop(cpu: &mut dyn Cpu, b: u32, file: &str, edge: &str, flags: u32, tiled: bool, blend: bool) -> Result<(), String> {
    let mut set = [0; 2];
    for (i, file) in [file, edge].into_iter().enumerate() {
        if file.is_empty() {
            continue;
        }
        match load_texture(cpu, file) {
            Ok(t) => set[i] = t,
            Err(e) => {
                if set[0] != 0 {
                    call(cpu, TEXTURE_UNREF, set[0], &[]);
                }
                return Err(e);
            }
        }
    }
    call(cpu, BACKDROP_SET, b, &[set[0], if set[1] == 0 { 0 } else { flags }, tiled as u32, set[1], blend as u32]);
    for t in set.into_iter().filter(|&t| t != 0) {
        call(cpu, TEXTURE_UNREF, t, &[]);
    }
    Ok(())
}

/// Whether the game's files have a model: it reads the .mdx whichever it's
/// named, so one of them there (a missing one leaves its sprite empty).
pub(crate) fn has_model(cpu: &mut dyn Cpu, file: &str) -> Result<bool, String> {
    let lower = file.to_ascii_lowercase();
    let other = if let Some(b) = lower.strip_suffix(".mdl") { format!("{}.mdx", &file[..b.len()]) } else if let Some(b) = lower.strip_suffix(".mdx") { format!("{}.mdl", &file[..b.len()]) } else { String::new() };
    Ok(game_has(cpu, file)? || !other.is_empty() && game_has(cpu, &other)?)
}

/// A CSpriteFrame's model (its .mdl or .mdx there, else refused; "":
/// none) by its setter, `camera` the model's camera it's seen by
/// (u32::MAX: none, as the game's own calls). Edit UI's and
/// `BlzFrameSetModel`'s.
pub(crate) fn set_model(cpu: &mut dyn Cpu, id: u32, file: &str, camera: u32) -> Result<(), String> {
    let c = class(id);
    if c != "CSpriteFrame" {
        return Err(format!("a {c} has no model of its own (a SPRITE's BackgroundArt)"));
    }
    if !file.is_empty() && !has_model(cpu, file)? {
        return Err(format!("{file}: no such model in the game's files"));
    }
    let at = guest_str(file)?;
    call(cpu, SPRITE_SET_MODEL, id, &[at, camera, 0]);
    crate::win::heap::free(at);
    no_team_glow(cpu, id);
    Ok(())
}

/// A texture of the game's files, kept by what asks (ECX its path, EDX 0;
/// 0, 1); a sprite's replaceable texture (ECX the sprite, EDX the
/// texture; its number).
const TEXTURE: u32 = 0x6F73_2360;
const SPRITE_REPLACEABLE: u32 = 0x6F4D_32E0;
const TEAM_GLOW: u32 = 2;

/// A CSpriteFrame's model is no team's: its team glow (a portrait's
/// background, a hero's glow) has no texture, so is a white rectangle,
/// of the colour of what lights it. Black: it adds nothing.
pub(crate) fn no_team_glow(cpu: &mut dyn Cpu, f: u32) {
    if class(f) != "CSpriteFrame" || rd(f + 0x174) == 0 {
        return;
    }
    let sprite = rd(rd(f + 0x178));
    if sprite == 0 {
        return;
    }
    let Ok(at) = guest_str("Textures\\Black32.blp") else { return };
    let black = hook::call_fast(cpu, TEXTURE, at, 0, &[0, 1]);
    crate::win::heap::free(at);
    if black != 0 {
        hook::call_fast(cpu, SPRITE_REPLACEABLE, sprite, black, &[TEAM_GLOW]);
        hook::call_fast(cpu, TEXTURE_UNREF, black, 0, &[]);
    }
}

/// Each frame presented, on the game's thread with its CPU: the changes
/// asked for made, each answered (`{"event": "applied", "seq", "error"}`),
/// the tree looked at again.
pub fn frame(cpu: &mut dyn Cpu) {
    let Some(e) = on().then(editor).flatten() else { return };
    let edits = std::mem::take(&mut *e.edits.lock().unwrap());
    if edits.is_empty() {
        return;
    }
    for v in edits {
        let r = crate::game::holds::ours(|| apply(cpu, &v));
        if let Err(err) = &r {
            log::warn!("inspect: {err}");
        }
        // A drag in the layers view: said once, when it's let go.
        match v.get("drag").and_then(serde_json::Value::as_bool) {
            Some(false) => {}
            Some(true) if r.is_ok() => {
                let _ = e.out.send(serde_json::json!({"event": "dragged", "id": v["id"], "change": v["change"], "was": v["was"]}).to_string());
            }
            _ => {
                let _ = e.out.send(serde_json::json!({"event": "applied", "seq": v["seq"], "error": r.err()}).to_string());
            }
        }
    }
    *AGAIN.lock().unwrap() = 2;
}

/// A frame being dragged in the layers view (moved, or by a corner
/// resized): as it was.
struct Drag {
    id: u32,
    points: Vec<Point>,
    size: [f32; 2],
    rect: [f32; 4],
    /// The corner or side held (a frame point's number: TOPLEFT 0 ...
    /// BOTTOMRIGHT 8, a side its middle: TOP 1, LEFT 3, RIGHT 5, BOTTOM
    /// 7), or none: moved.
    corner: Option<u32>,
    /// What its edges snap to: the other shown frames' edges and middles
    /// (not its own or its children's, which move with it) and the
    /// screen's, across (x) and up (y).
    xs: Vec<f32>,
    ys: Vec<f32>,
}
static DRAG: Mutex<Option<Drag>> = Mutex::new(None);

/// How near an edge snaps (of the screen's 0.6 high: ~4 of its pixels in
/// 1440).
const SNAP: f32 = 0.005;

/// Where the dragged frame's edges snapped last (across, up), for the
/// layers view's guides.
static SNAPPED: Mutex<(Option<f32>, Option<f32>)> = Mutex::new((None, None));

/// The lines a drag snapped to now (x across, y up, in 0.8 × 0.6).
pub fn snapped() -> (Option<f32>, Option<f32>) {
    if DRAG.lock().unwrap().is_none() {
        return (None, None);
    }
    *SNAPPED.lock().unwrap()
}

/// The nearest of `lines` to any of `at` (within SNAP): how far to go
/// to it, and the line.
fn snap(at: &[f32], lines: &[f32]) -> Option<(f32, f32)> {
    at.iter()
        .flat_map(|&a| lines.iter().map(move |&l| (l - a, l)))
        .filter(|(d, _)| d.abs() < SNAP)
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}

/// A simple frame's String or Texture by its FDF name (its own, not in
/// the game's tables of names) and its frame's context (as Reforged
/// finds it: `InfoPanelIconValue` 2 is the armor's): those in the tree
/// now, each with its frame and that one's context.
pub fn regions_named(name: &str) -> Vec<(u32, u32, u32)> {
    let tree = tree();
    let context = |id: u32| tree.iter().find(|n| n.id == id).map(|n| n.context);
    tree.iter().filter(|n| n.layer.is_some() && n.name.as_deref() == Some(name)).filter_map(|n| Some((n.id, n.parent, context(n.parent)?))).collect()
}

/// A frame's name, as the tree last had it.
pub fn name_of(id: u32) -> Option<String> {
    LAST.lock().unwrap().iter().find(|n| n.id == id).and_then(|n| n.name.clone())
}

/// A frame's rectangle (left, bottom, right, top in 0.8 × 0.6), if it's
/// one with points (one the layers view can move or resize).
pub fn rect_of(id: u32) -> Option<[f32; 4]> {
    LAST.lock().unwrap().iter().find(|n| n.id == id && !n.points.is_empty()).map(|n| n.rect)
}

/// A drag of `id` begun in the layers view (with the editor there, the
/// frame known and with points): moved, or resized by `corner` (a
/// point's number: a corner 0, 2, 6, 8, a side 1, 3, 5, 7). Whether it
/// can be.
pub fn drag_start(id: u32, corner: Option<u32>) -> bool {
    if !on() || editor().is_none() {
        return false;
    }
    let last = LAST.lock().unwrap();
    let Some(n) = last.iter().find(|n| n.id == id && !n.points.is_empty()) else { return false };
    // Its own and its children's (a parent's before its children).
    let mut own = HashSet::from([id]);
    for m in last.iter() {
        if own.contains(&m.parent) {
            own.insert(m.id);
        }
    }
    let (mut xs, mut ys) = (vec![0.0, 0.4, 0.8], vec![0.0, 0.3, 0.6]);
    for m in last.iter().filter(|m| m.visible && !own.contains(&m.id)) {
        let [l, b, r, t] = m.rect;
        if r - l > 1e-4 && t - b > 1e-4 {
            xs.extend([l, r, (l + r) / 2.0]);
            ys.extend([b, t, (b + t) / 2.0]);
        }
    }
    *DRAG.lock().unwrap() = Some(Drag { id, points: n.points.clone(), size: n.size, rect: n.rect, corner, xs, ys });
    *SNAPPED.lock().unwrap() = (None, None);
    true
}

/// A frame point's place on a rectangle (left, bottom, right, top).
fn place(point: u32, r: [f32; 4]) -> (f32, f32) {
    let x = [r[0], (r[0] + r[2]) / 2.0, r[2]][(point % 3) as usize];
    let y = [r[3], (r[1] + r[3]) / 2.0, r[1]][(point / 3) as usize];
    (x, y)
}

/// The pointer moved by (dx, dy) in the screen's 0.8 × 0.6 from where the
/// drag began. Moved: each of the frame's points moved as much. Resized:
/// the corner held moved, the one across kept (a side: that edge alone);
/// each point moved as much as its place on the frame did, its size
/// (where it has one of its own) the new one's. Each edge moved snaps to
/// the other shown frames' edges and middles and the screen's (within
/// SNAP). What each point's set to kept; made at the next present; `done`: let go, the editor told (`{"event": "dragged",
/// "id", "change": {points, size?}, "was": {points, size?}}`).
pub fn drag_to(dx: f32, dy: f32, done: bool) {
    let Some(e) = editor() else { return };
    let mut drag = DRAG.lock().unwrap();
    let Some(d) = drag.as_ref() else { return };
    let r5 = |v: f32| (v as f64 * 100000.0).round() / 100000.0;
    // The rectangle it's to have.
    let mut r = d.rect;
    match d.corner {
        None => r = [r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy],
        Some(c) => {
            const MIN: f32 = 0.002;
            // A corner moves both its edges, a side's middle its own.
            match c % 3 {
                0 => r[0] = (r[0] + dx).min(r[2] - MIN),
                2 => r[2] = (r[2] + dx).max(r[0] + MIN),
                _ => {}
            }
            match c / 3 {
                0 => r[3] = (r[3] + dy).max(r[1] + MIN),
                2 => r[1] = (r[1] + dy).min(r[3] - MIN),
                _ => {}
            }
        }
    }
    let (r, sx, sy) = snap_rect(r, d.corner, &d.xs, &d.ys);
    *SNAPPED.lock().unwrap() = (sx, sy);
    let points = |r: [f32; 4]| -> Vec<serde_json::Value> {
        d.points
            .iter()
            .map(|p| {
                let ((x0, y0), (x1, y1)) = (place(p.point, d.rect), place(p.point, r));
                let (x, y) = (r5(p.x + x1 - x0), r5(p.y + y1 - y0));
                match p.to {
                    Some((to, at)) => serde_json::json!({"point": POINTS[p.point as usize], "to": to, "toPoint": POINTS.get(at as usize).copied().unwrap_or("CENTER"), "x": x, "y": y}),
                    None => serde_json::json!({"point": POINTS[p.point as usize], "x": x, "y": y}),
                }
            })
            .collect()
    };
    let mut change = serde_json::json!({"points": points(r)});
    let mut was = serde_json::json!({"points": points(d.rect)});
    // A size of its own (not 0: by its points) follows the rectangle.
    if d.corner.is_some() && (d.size[0] > 0.0 || d.size[1] > 0.0) {
        let keep = |old: f32, new: f32| if old > 0.0 { r5(new) } else { 0.0 };
        change["size"] = serde_json::json!([keep(d.size[0], r[2] - r[0]), keep(d.size[1], r[3] - r[1])]);
        was["size"] = serde_json::json!([r5(d.size[0]), r5(d.size[1])]);
    }
    let mut edits = e.edits.lock().unwrap();
    // Only the last place of a drag not made yet.
    edits.retain(|v| v.get("drag") != Some(&serde_json::Value::Bool(false)));
    let mut edit = change.clone();
    edit["id"] = serde_json::json!(d.id);
    edit["drag"] = serde_json::json!(done);
    edit["change"] = change;
    edit["was"] = was;
    edits.push(edit);
    if done {
        *drag = None;
    }
}

/// A drag's rectangle snapped to the nearest lines (within SNAP): moved,
/// any of its edges or its middle; resized by `corner`, the edge(s) held.
/// The rectangle, and the lines snapped to (across, up).
fn snap_rect(mut r: [f32; 4], corner: Option<u32>, xs: &[f32], ys: &[f32]) -> ([f32; 4], Option<f32>, Option<f32>) {
    let (mut sx, mut sy) = (None, None);
    let (ex, ey): (&[usize], &[usize]) = match corner {
        None => (&[0, 2], &[1, 3]),
        Some(c) => (
            match c % 3 {
                0 => &[0],
                2 => &[2],
                _ => &[],
            },
            match c / 3 {
                0 => &[3],
                2 => &[1],
                _ => &[],
            },
        ),
    };
    let moved = corner.is_none();
    for (edges, lines, mid, out) in [(ex, xs, (r[0] + r[2]) / 2.0, &mut sx), (ey, ys, (r[1] + r[3]) / 2.0, &mut sy)] {
        let mut at: Vec<f32> = edges.iter().map(|&e| r[e]).collect();
        if moved {
            at.push(mid);
        }
        if let Some((by, line)) = snap(&at, lines) {
            for &e in edges {
                r[e] += by;
            }
            *out = Some(line);
        }
    }
    (r, sx, sy)
}

/// A drag given up (no move): nothing changed.
pub fn drag_cancel() {
    *DRAG.lock().unwrap() = None;
}

/// The frame tree last sent (or made), for the layers view.
static LAST: Mutex<Vec<Node>> = Mutex::new(Vec::new());

/// A frame and what's under it.
pub fn subtree(f: u32) -> HashSet<u32> {
    let last = LAST.lock().unwrap();
    let mut out = HashSet::from([f]);
    // A parent's before its children.
    for n in last.iter() {
        if out.contains(&n.parent) {
            out.insert(n.id);
        }
    }
    out
}

/// What a frame is called: its name and class, or its nearest named
/// ancestor's name and the way down from there (each child's place among
/// its parent's, from 0) and its class.
pub fn describe(frame: u32) -> String {
    let nodes = tree();
    let by: HashMap<u32, &Node> = nodes.iter().map(|n| (n.id, n)).collect();
    let Some(n) = by.get(&frame) else { return format!("{} ({frame:#x})", class(frame)) };
    let kind = if n.simple { "simple" } else { "frame" };
    if let Some(name) = &n.name {
        return format!("{name} ({}, context {}, {kind}, {frame:#x})", n.class, n.context);
    }
    let mut way = Vec::new();
    let mut at = n;
    while let Some(p) = by.get(&at.parent) {
        let i = nodes.iter().filter(|x| x.parent == p.id).position(|x| x.id == at.id).unwrap_or(0);
        way.push(format!("#{i}"));
        at = p;
        if let Some(name) = &p.name {
            way.reverse();
            return format!("{name} > {} ({}, {kind}, {frame:#x})", way.join(" > "), n.class);
        }
    }
    format!("a {} with no name ({kind}, {frame:#x})", n.class)
}

/// The mouse in the layers view, as the editor asks for it (its tests:
/// `{"cmd":"gesture","id":…}`, with `by`:`[dx,dy]` a drag, with `handle`:
/// `"RIGHT"` a resize by that corner or side): the frame named, its place
/// in the window found there.
#[derive(Debug, PartialEq)]
pub struct Gesture {
    pub frame: u32,
    /// The selected frame's handle (a point of `POINTS`), not the frame.
    pub handle: Option<u32>,
    /// Dragged by so many pixels of the window; none: a click.
    pub by: Option<(f64, f64)>,
}

impl Gesture {
    fn of(v: &serde_json::Value) -> Option<Gesture> {
        let handle = match v["handle"].as_str() {
            Some(name) => Some(POINTS.iter().position(|p| *p == name)? as u32),
            None => None,
        };
        let by = v["by"].as_array().and_then(|b| Some((b.first()?.as_f64()?, b.get(1)?.as_f64()?)));
        Some(Gesture { frame: v["id"].as_u64()? as u32, handle, by })
    }
}

/// The mouse or a key asked for (`mouse`, `key`), given at the next frame.
fn input(v: &serde_json::Value) -> Result<(), String> {
    let step = if v["cmd"] == "key" {
        let k = v["key"].as_str().and_then(|k| u32::from_str_radix(k.trim_start_matches("0x"), 16).ok()).filter(|k| (1..256).contains(k)).ok_or("key: a virtual key's number (0x1B)")?;
        vec!["key".into(), format!("{k:x}")]
    } else {
        let what = v["do"].as_str().filter(|d| matches!(*d, "move" | "click" | "rclick" | "dclick")).ok_or("do: move, click, rclick or dclick")?;
        let at = |i: usize, most: f64| v["at"][i].as_f64().filter(|a| (0.0..=most).contains(a)).map(|a| a / most).ok_or("at: [x, y] within 0.8 × 0.6");
        // (Parts of the window, y from its top; never its very edge.)
        let (x, y) = (at(0, 0.8)?.min(0.9999), (1.0 - at(1, 0.6)?).min(0.9999));
        vec![what.into(), format!("{x:.5}"), format!("{y:.5}")]
    };
    crate::win::host::act_words(step);
    Ok(())
}

/// Where the game is: `menu`, `loading`, `game`.
fn state() -> &'static str {
    if crate::win::host::is_loading() {
        "loading"
    } else if super::frames::has_ui() {
        "game"
    } else {
        "menu"
    }
}

/// The next gesture asked for, once `place` finds where it's made (its
/// frame drawn, its handle there); else it waits.
pub fn gesture<T>(place: impl FnOnce(&Gesture) -> Option<T>) -> Option<T> {
    let mut all = on().then(editor).flatten()?.gestures.lock().unwrap();
    let found = place(all.first()?)?;
    all.remove(0);
    Some(found)
}

/// The editor: lines to it, and what it asked for.
struct Editor {
    out: Sender<String>,
    selected: Mutex<Option<u32>>,
    /// What to do in the layers view (`gesture`), one after another.
    gestures: Mutex<Vec<Gesture>>,
    /// Changes asked for (`set`), made at the next present.
    edits: Mutex<Vec<serde_json::Value>>,
}

static EDITOR: OnceLock<Option<Editor>> = OnceLock::new();

fn editor() -> Option<&'static Editor> {
    EDITOR
        .get_or_init(|| {
            let port: u16 = std::env::var("WC3RUN_INSPECT").ok()?.parse().ok()?;
            let stream = match TcpStream::connect(("127.0.0.1", port)) {
                Ok(s) => s,
                Err(e) => {
                    log::error!("inspect: 127.0.0.1:{port}: {e}");
                    return None;
                }
            };
            let read = stream.try_clone().ok()?;
            let (tx, rx) = channel::<String>();
            // Written by a thread of its own: the game never waits on it.
            std::thread::spawn(move || {
                let mut w = stream;
                for line in rx {
                    if w.write_all(line.as_bytes()).and_then(|_| w.write_all(b"\n")).is_err() {
                        return;
                    }
                }
            });
            std::thread::spawn(move || {
                for line in BufReader::new(read).lines() {
                    let Ok(line) = line else { return };
                    let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                    let Some(e) = EDITOR.get().and_then(|e| e.as_ref()) else { continue };
                    if v["cmd"] == "select" {
                        *e.selected.lock().unwrap() = Some(v["id"].as_u64().unwrap_or(0) as u32);
                    } else if v["cmd"] == "set" {
                        e.edits.lock().unwrap().push(v);
                    } else if v["cmd"] == "mouse" || v["cmd"] == "key" {
                        let r = input(&v);
                        let _ = e.out.send(serde_json::json!({"event": "applied", "seq": v["seq"], "error": r.err()}).to_string());
                    } else if v["cmd"] == "shot" {
                        if let Some(p) = v["path"].as_str() {
                            crate::win::host::act_words(vec!["shot".into(), p.into()]);
                        }
                    } else if v["cmd"] == "gesture" {
                        match Gesture::of(&v) {
                            Some(g) => e.gestures.lock().unwrap().push(g),
                            None => log::warn!("inspect: {line}?"),
                        }
                    }
                }
            });
            log::info!("inspect: the editor's at 127.0.0.1:{port}");
            Some(Editor { out: tx, selected: Mutex::new(None), gestures: Mutex::new(Vec::new()), edits: Mutex::new(Vec::new()) })
        })
        .as_ref()
}

pub fn on() -> bool {
    std::env::var_os("WC3RUN_INSPECT").is_some()
}

/// Each frame presented (the game's thread): the tree looked at twice a
/// second (by the frame's time: 30 frames), sent when it changed.
pub fn presented() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    if !on() && !super::super::win::d3d8::layers::on() {
        return;
    }
    let again = {
        let mut a = AGAIN.lock().unwrap();
        let now = *a > 0;
        *a = a.saturating_sub(1);
        now
    };
    if N.fetch_add(1, Ordering::Relaxed) % 30 != 0 && !again {
        return;
    }
    static STATE: Mutex<&str> = Mutex::new("");
    let state = state();
    if std::mem::replace(&mut *STATE.lock().unwrap(), state) != state
        && let Some(e) = on().then(editor).flatten()
    {
        let _ = e.out.send(serde_json::json!({"event": "state", "state": state}).to_string());
    }
    let nodes = tree();
    let mut last = LAST.lock().unwrap();
    if *last == nodes {
        return;
    }
    if let Some(e) = editor() {
        let frames: Vec<serde_json::Value> = nodes
            .iter()
            .map(|n| {
                let r = n.rect.map(|v| (v as f64 * 10000.0).round() / 10000.0);
                let points: Vec<serde_json::Value> = n
                    .points
                    .iter()
                    .map(|p| {
                        let (x, y) = ((p.x as f64 * 100000.0).round() / 100000.0, (p.y as f64 * 100000.0).round() / 100000.0);
                        match p.to {
                            Some((to, at)) => serde_json::json!({"point": POINTS[p.point as usize], "to": to, "toPoint": POINTS.get(at as usize).copied().unwrap_or("?"), "x": x, "y": y}),
                            None => serde_json::json!({"point": POINTS[p.point as usize], "x": x, "y": y}),
                        }
                    })
                    .collect();
                let textures: Vec<serde_json::Value> = n.textures.iter().map(|(f, t)| serde_json::json!({"field": f, "file": t})).collect();
                let size = n.size.map(|v| (v as f64 * 100000.0).round() / 100000.0);
                let origin = n.origin.map(|(k, i)| serde_json::json!({"kind": super::frames::origin_name(k), "index": i}));
                serde_json::json!({"id": n.id, "parent": n.parent, "name": n.name, "context": n.context, "origin": origin, "child": n.child, "class": n.class, "simple": n.simple, "visible": n.visible, "rect": r, "size": size, "layer": n.layer, "level": n.level, "points": points, "textures": textures, "text": n.text, "model": n.model})
            })
            .collect();
        let _ = e.out.send(serde_json::json!({"event": "tree", "frames": frames}).to_string());
    }
    *last = nodes;
}

/// A click in the layers view, told to the editor.
pub fn picked(id: u32) {
    if let Some(e) = on().then(editor).flatten() {
        let _ = e.out.send(serde_json::json!({"event": "picked", "id": id}).to_string());
    }
}

/// What the editor selected since asked last.
pub fn selected() -> Option<u32> {
    on().then(editor).flatten().and_then(|e| e.selected.lock().unwrap().take())
}

#[cfg(test)]
#[path = "inspector.test.rs"]
mod tests;
