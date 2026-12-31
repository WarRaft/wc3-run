//! `FrameHold` (jvm's own, `src/game/frames.rs`): what the script set of
//! a frame (its text, visibility, textures, model, points and size) held
//! against the game's own changes. The game changes them by the frames'
//! setters:
//! - text: CTextFrame's and CSimpleFontString's SetText;
//! - visibility: a frame's Show and Hide (its vtable's: a CFrame's +0xD4
//!   and +0xD0, a CSimpleFrame's +0x68 and +0x64);
//! - textures: CSimpleTexture's SetTexture, CBackdropFrame's setter (its
//!   textures, loaded), CSimpleButton's texture of a state (a command
//!   button's icons: the game's by each state's last);
//! - model: CSpriteFrame's (a virtual many classes share);
//! - points and size: CLayoutFrame's SetPoint, SetAbsPoint,
//!   ClearAllPoints, SetAllPoints, SetWidth, SetHeight (on a CFrame's
//!   layout, +0xB4; a CSimpleFrame is one).
//!
//! Each is hooked once a frame is held by it: for a held frame a call of
//! the game's is not made, what it wanted kept (given back when the hold
//! ends: the last text, visibility, textures, model; its points as its
//! calls left them, from its last ClearAllPoints); ours (the script's,
//! Edit UI's: [`ours`]) go through. A simple frame's Show and Hide of its
//! children (its own shown or hidden) go through too: a hidden parent
//! hides what's held in it; but one held hidden stays hidden as its
//! parent's shown.

use crate::cpu::{Call, Cpu, Handler};
use crate::{hook, mem};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// What's held (`FrameHold`'s `what`, jvm.j's `FRAME_HOLD_*`).
pub const TEXT: u32 = 1;
pub const TEXTURE: u32 = 2;
pub const MODEL: u32 = 4;
pub const POINTS: u32 = 8;
pub const VISIBLE: u32 = 16;
/// Of POINTS the points alone, its size the game's (`frames::hold_places`): not
/// a script's to ask for.
pub const PLACE: u32 = 32;
/// What's held of its layout (a CFrame's at +0xB4), not of itself.
const LAYOUT: u32 = POINTS | PLACE;
pub const ALL: u32 = TEXT | TEXTURE | MODEL | POINTS | VISIBLE;

/// CTextFrame's SetText and CSimpleFontString's (thiscall, the text).
const TEXT_FRAME_SET_TEXT: u32 = 0x6F61_1D40;
const FONT_STRING_SET_TEXT: u32 = 0x6F60_CA10;
/// CSimpleTexture's SetTexture (a file, flags), CBackdropFrame's setter
/// (background, corner flags, corner size, edge, blend: textures, a
/// reference taken), CSpriteFrame's model (a file, a camera, 0).
const SIMPLE_TEXTURE_SET: u32 = 0x6F60_E090;
const BACKDROP_SET: u32 = 0x6F61_F630;
const SPRITE_SET_MODEL: u32 = 0x6F60_F360;
/// CSimpleButton's texture of a state (the state, a file).
const BUTTON_SET_STATE_TEXTURE: u32 = 0x6F60_3220;
/// A texture's reference taken and let go (ECX).
const TEXTURE_REF: u32 = 0x6F4C_40E0;
const TEXTURE_UNREF: u32 = 0x6F4C_40A0;
/// A simple frame's Show and Hide calling its children's (the returns
/// from those calls): not the game's will about the child.
pub const SIMPLE_SHOW_CHILD: u32 = 0x6F60_9BEA;
pub const SIMPLE_HIDE_CHILD: u32 = 0x6F60_9B40;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Text,
    Show,
    Hide,
    Texture,
    Backdrop,
    Button,
    Model,
    Point,
    AbsPoint,
    ClearPoints,
    AllPoints,
    Width,
    Height,
}

impl Kind {
    fn what(self) -> u32 {
        match self {
            Kind::Text => TEXT,
            Kind::Show | Kind::Hide => VISIBLE,
            Kind::Texture | Kind::Backdrop | Kind::Button => TEXTURE,
            Kind::Model => MODEL,
            _ => POINTS,
        }
    }

    /// What holds it: `what`, or a part of it.
    fn held_by(self) -> u32 {
        self.what() | if matches!(self, Kind::Point | Kind::AbsPoint | Kind::ClearPoints | Kind::AllPoints) { PLACE } else { 0 }
    }

    /// Its stack arguments (thiscall: `this` in ECX).
    fn args(self) -> usize {
        match self {
            Kind::Show | Kind::Hide => 0,
            Kind::Text | Kind::ClearPoints | Kind::Width | Kind::Height => 1,
            Kind::Texture | Kind::Button | Kind::AllPoints => 2,
            Kind::Model => 3,
            Kind::AbsPoint => 4,
            Kind::Backdrop => 5,
            Kind::Point => 6,
        }
    }

    /// Its argument that's a file's name (copied: the game's is gone).
    fn file(self) -> Option<usize> {
        match self {
            Kind::Texture | Kind::Model => Some(0),
            Kind::Button => Some(1),
            _ => None,
        }
    }

    fn at(self) -> u32 {
        match self {
            Kind::Text | Kind::Show | Kind::Hide => 0,
            Kind::Texture => SIMPLE_TEXTURE_SET,
            Kind::Backdrop => BACKDROP_SET,
            Kind::Button => BUTTON_SET_STATE_TEXTURE,
            Kind::Model => SPRITE_SET_MODEL,
            Kind::Point => crate::game::frames::SET_POINT,
            Kind::AbsPoint => crate::game::frames::SET_ABS_POINT,
            Kind::ClearPoints => crate::game::frames::CLEAR_ALL_POINTS,
            Kind::AllPoints => crate::game::frames::SET_ALL_POINTS,
            Kind::Width => crate::game::frames::SET_WIDTH,
            Kind::Height => crate::game::frames::SET_HEIGHT,
        }
    }
}

/// A call of the game's not made: made when the hold ends.
#[derive(Clone, Debug, PartialEq)]
struct Made {
    kind: Kind,
    this: u32,
    args: Vec<u32>,
    file: Option<String>,
}

/// What the game wanted of a held frame.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Wanted {
    pub text: Option<String>,
    pub visible: Option<bool>,
    /// Its textures, model, points and size: the calls (the last of
    /// each; points from the last ClearAllPoints).
    calls: Vec<Made>,
}

/// The held frames (the game's objects: a frame, its layout) and what of
/// each.
static HELD: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);
static WANTED: Mutex<Option<HashMap<u32, Wanted>>> = Mutex::new(None);
/// The frames ours hid (and not shown since): a held one stays hidden
/// as its parent's shown.
static HIDDEN: Mutex<Option<HashSet<u32>>> = Mutex::new(None);
/// Our calls going on (nested).
static OURS: AtomicU32 = AtomicU32::new(0);
/// The functions hooked.
static HOOKED: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

/// `f` run as ours: a held frame's setters go through.
pub fn ours<R>(f: impl FnOnce() -> R) -> R {
    OURS.fetch_add(1, Ordering::Relaxed);
    let r = f();
    OURS.fetch_sub(1, Ordering::Relaxed);
    r
}

fn held(f: u32, what: u32) -> bool {
    HELD.lock().unwrap().as_ref().and_then(|h| h.get(&f)).is_some_and(|w| w & what != 0)
}

/// A backdrop's textures in a call (background, edge).
fn textures(m: &Made) -> [u32; 2] {
    if m.kind == Kind::Backdrop { [m.args[0], m.args[3]] } else { [0, 0] }
}

fn let_go(cpu: &mut dyn Cpu, m: &Made) {
    for t in textures(m) {
        if t != 0 {
            hook::call_fast(cpu, TEXTURE_UNREF, t, 0, &[]);
        }
    }
}

/// A call of the game's on a held frame kept (what it replaces let go).
fn keep(cpu: &mut dyn Cpu, w: &mut Wanted, m: Made) {
    for t in textures(&m) {
        if t != 0 {
            hook::call_fast(cpu, TEXTURE_REF, t, 0, &[]);
        }
    }
    let points = |k: Kind| matches!(k, Kind::Point | Kind::AbsPoint | Kind::ClearPoints | Kind::AllPoints);
    let gone: Vec<Made> = match m.kind {
        // Its points again from here.
        Kind::ClearPoints | Kind::AllPoints => w.calls.extract_if(.., |c| points(c.kind)).collect(),
        // A button's state: the last for it.
        Kind::Button => w.calls.extract_if(.., |c| c.kind == Kind::Button && c.args[0] == m.args[0]).collect(),
        // One point: the last call for it.
        Kind::Point | Kind::AbsPoint => w.calls.extract_if(.., |c| matches!(c.kind, Kind::Point | Kind::AbsPoint) && c.args[0] == m.args[0]).collect(),
        // A texture, a model, a size: the last.
        k => w.calls.extract_if(.., |c| c.kind == k).collect(),
    };
    for g in &gone {
        let_go(cpu, g);
    }
    w.calls.push(m);
}

/// The function at `at` hooked (once): a held frame's call of the game's
/// kept as wanted, not made.
fn install(cpu: &mut dyn Cpu, at: u32, kind: Kind) {
    if at == 0 || !HOOKED.lock().unwrap().get_or_insert_default().insert(at) {
        return;
    }
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler: Handler = Arc::new(move |c: &mut Call| {
        let (this, back) = (c.ecx, unsafe { mem::read_u32(c.esp) });
        let args: Vec<u32> = c.args()[..kind.args()].to_vec();
        if TRACE.load(Ordering::Relaxed) > 0 && OURS.load(Ordering::Relaxed) == 0 {
            trace(kind, this, back, &args);
        }
        // A parent's showing its children: not the game's will about
        // this one, but one held hidden stays so.
        let child = back == SIMPLE_SHOW_CHILD || back == SIMPLE_HIDE_CHILD;
        let kept_hidden = back == SIMPLE_SHOW_CHILD && HIDDEN.lock().unwrap().as_ref().is_some_and(|h| h.contains(&this));
        if OURS.load(Ordering::Relaxed) == 0 && (!child || kept_hidden) && held(this, kind.held_by()) {
            log::debug!("FrameHold: {this:#x}'s {kind:?} from {back:#x} not made");
            let mut all = WANTED.lock().unwrap();
            let w = all.get_or_insert_default().entry(this).or_default();
            match kind {
                Kind::Text => w.text = Some(cstr(args[0])),
                Kind::Show => w.visible = Some(true),
                Kind::Hide => w.visible = Some(false),
                k => {
                    let file = k.file().map(|i| cstr(args[i]));
                    keep(c.cpu, w, Made { kind: k, this, args, file });
                }
            }
            return 1;
        }
        hook::call_fast(c.cpu, o.load(Ordering::Relaxed), this, c.edx, &args) as u64
    });
    match hook::switchable(cpu, at, 4 * kind.args() as u16, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::warn!("FrameHold: {at:#x} not hooked: {e}"),
    }
}

fn cstr(p: u32) -> String {
    if p == 0 { String::new() } else { unsafe { mem::read_cstr(p) } }
}

/// `WC3RUN_HOLD_TRACE=n`: the game's first n calls of the setters (all
/// hooked from the start) in the log: which it changes a frame by.
static TRACE: AtomicU32 = AtomicU32::new(0);

fn trace(kind: Kind, this: u32, back: u32, args: &[u32]) {
    if TRACE.fetch_sub(1, Ordering::Relaxed) <= 1 {
        TRACE.store(0, Ordering::Relaxed);
    }
    let file = kind.file().map(|i| cstr(args[i]));
    log::info!("hold trace: {kind:?} {this:#x} ({}) from {back:#x} {args:x?} {file:?}", crate::game::inspector::class(this));
}

/// Every setter hooked now, for `WC3RUN_HOLD_TRACE`.
pub fn install_traced(cpu: &mut dyn Cpu) {
    let Some(n) = std::env::var("WC3RUN_HOLD_TRACE").ok().and_then(|v| v.parse().ok()) else { return };
    TRACE.store(n, Ordering::Relaxed);
    for k in [Kind::Texture, Kind::Backdrop, Kind::Button, Kind::Model, Kind::Point, Kind::AbsPoint, Kind::ClearPoints, Kind::AllPoints, Kind::Width, Kind::Height] {
        install(cpu, k.at(), k);
    }
    install(cpu, TEXT_FRAME_SET_TEXT, Kind::Text);
    install(cpu, FONT_STRING_SET_TEXT, Kind::Text);
}

/// Frame `f` (the game's; `complex`: a CFrame, its layout at +0xB4) held
/// by `what` (more of it: what was held stays).
pub fn hold(cpu: &mut dyn Cpu, f: u32, complex: bool, what: u32) {
    if what & TEXT != 0 {
        install(cpu, TEXT_FRAME_SET_TEXT, Kind::Text);
        install(cpu, FONT_STRING_SET_TEXT, Kind::Text);
    }
    if what & VISIBLE != 0 {
        let vt = unsafe { mem::read_u32(f) };
        let (show, hide) = if complex { (0xD4, 0xD0) } else { (0x68, 0x64) };
        install(cpu, unsafe { mem::read_u32(vt + show) }, Kind::Show);
        install(cpu, unsafe { mem::read_u32(vt + hide) }, Kind::Hide);
    }
    for k in [Kind::Texture, Kind::Backdrop, Kind::Button, Kind::Model, Kind::Point, Kind::AbsPoint, Kind::ClearPoints, Kind::AllPoints, Kind::Width, Kind::Height] {
        if what & k.held_by() != 0 {
            install(cpu, k.at(), k);
        }
    }
    log::debug!("FrameHold: {f:#x} ({}) held: {what}", crate::game::inspector::class(f));
    let mut h = HELD.lock().unwrap();
    let h = h.get_or_insert_default();
    *h.entry(f).or_default() |= what & !LAYOUT;
    if what & LAYOUT != 0 {
        *h.entry(layout(f, complex)).or_default() |= what & LAYOUT;
    }
}

fn layout(f: u32, complex: bool) -> u32 {
    if complex { f + 0xB4 } else { f }
}

/// `what` of frame `f` held no more: what the game wanted of it meanwhile.
pub fn release(f: u32, complex: bool, what: u32) -> Wanted {
    let mut out = Wanted::default();
    let mut h = HELD.lock().unwrap();
    let h = h.get_or_insert_default();
    let mut w = WANTED.lock().unwrap();
    let w = w.get_or_insert_default();
    let parts = if what & LAYOUT != 0 && complex { vec![(f, what & !LAYOUT), (layout(f, true), what & LAYOUT)] } else { vec![(f, what)] };
    for (o, what) in parts {
        let left = h.get(&o).copied().unwrap_or(0) & !what;
        if left == 0 {
            h.remove(&o);
        } else {
            h.insert(o, left);
        }
        let Some(had) = w.get_mut(&o) else { continue };
        if what & TEXT != 0 {
            out.text = had.text.take().or(out.text);
        }
        if what & VISIBLE != 0 {
            out.visible = had.visible.take().or(out.visible);
        }
        out.calls.extend(had.calls.extract_if(.., |c| what & c.kind.held_by() != 0));
        if *had == Wanted::default() {
            w.remove(&o);
        }
    }
    out
}

impl Wanted {
    /// Whether it has the game's textures, model, or points.
    pub fn has(&self, what: u32) -> bool {
        self.calls.iter().any(|c| c.kind.what() & what != 0)
    }
}

/// The calls of the game's kept for a frame made (as ours), in order.
pub fn make(cpu: &mut dyn Cpu, wanted: &Wanted) {
    ours(|| {
        for m in &wanted.calls {
            let mut args = m.args.clone();
            let mut at = 0;
            if let (Some(i), Some(file)) = (m.kind.file(), &m.file) {
                at = crate::game::inspector::guest_str(file).unwrap_or(0);
                args[i] = at;
            }
            hook::call_fast(cpu, m.kind.at(), m.this, 0, &args);
            if at != 0 {
                crate::win::heap::free(at);
            }
            let_go(cpu, m);
        }
    });
}

/// Frame `f` shown or hidden by ours.
pub fn shown(f: u32, show: bool) {
    let mut h = HIDDEN.lock().unwrap();
    let h = h.get_or_insert_default();
    if show {
        h.remove(&f);
    } else {
        h.insert(f);
    }
}

/// No frame held (the UI made again: its frames are others; or a new
/// game). The hooks stay: with nothing held they only call the original.
/// (A backdrop's textures kept for it aren't let go: they went with it.)
pub fn clear() {
    *HELD.lock().unwrap() = None;
    *WANTED.lock().unwrap() = None;
    *HIDDEN.lock().unwrap() = None;
}
