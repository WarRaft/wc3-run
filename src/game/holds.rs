//! `FrameHold` (jvm's own, `src/game/frames.rs`): a frame's text or
//! visibility the script set, held against the game's own changes. The
//! game changes them by the frames' setters: CTextFrame's and
//! CSimpleFontString's SetText (called directly), a frame's Show and Hide
//! (its vtable's: a CFrame's +0xD4 and +0xD0, a CSimpleFrame's +0x68 and
//! +0x64). Each is hooked once a frame is held by it: for a held frame a
//! call of the game's is not made, what it wanted kept (given back when
//! the hold ends); ours (the script's, Edit UI's: [`ours`]) go through.
//! A simple frame's Show and Hide of its children (its own shown or
//! hidden) go through too: a hidden parent hides what's held in it; but
//! one held hidden stays hidden as its parent's shown.

use crate::cpu::{Call, Cpu, Handler};
use crate::{hook, mem};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// What's held (`FrameHold`'s `what`, jvm.j's `FRAME_HOLD_*`).
pub const TEXT: u32 = 1;
pub const VISIBLE: u32 = 16;
pub const ALL: u32 = TEXT | VISIBLE;

/// CTextFrame's SetText and CSimpleFontString's (thiscall, the text).
const TEXT_FRAME_SET_TEXT: u32 = 0x6F61_1D40;
const FONT_STRING_SET_TEXT: u32 = 0x6F60_CA10;
/// A CSimpleFrame's Show and Hide calling its children's (the returns
/// from those calls): not the game's will about the child.
const SIMPLE_SHOW_CHILD: u32 = 0x6F60_9BEA;
const SIMPLE_HIDE_CHILD: u32 = 0x6F60_9B40;

/// What the game wanted of a held frame (its last call).
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Wanted {
    pub text: Option<String>,
    pub visible: Option<bool>,
}

/// The held frames (the game's objects) and what of each.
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

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Show,
    Hide,
}

fn held(f: u32, what: u32) -> bool {
    HELD.lock().unwrap().as_ref().and_then(|h| h.get(&f)).is_some_and(|w| w & what != 0)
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
        let what = if matches!(kind, Kind::Text) { TEXT } else { VISIBLE };
        // A parent's showing its children: not the game's will about
        // this one, but one held hidden stays so.
        let child = back == SIMPLE_SHOW_CHILD || back == SIMPLE_HIDE_CHILD;
        let kept_hidden = back == SIMPLE_SHOW_CHILD && HIDDEN.lock().unwrap().as_ref().is_some_and(|h| h.contains(&this));
        if OURS.load(Ordering::Relaxed) == 0 && (!child || kept_hidden) && held(this, what) {
            log::debug!("FrameHold: {this:#x}'s {} from {back:#x} not made", ["SetText", "Show", "Hide"][kind as usize]);
            let mut w = WANTED.lock().unwrap();
            let w = w.get_or_insert_default().entry(this).or_default();
            match kind {
                Kind::Text => {
                    let p = c.arg(0);
                    w.text = Some(if p == 0 { String::new() } else { unsafe { mem::read_cstr(p) } });
                }
                Kind::Show => w.visible = Some(true),
                Kind::Hide => w.visible = Some(false),
            }
            return 1;
        }
        let args = c.args();
        let args: &[u32] = if matches!(kind, Kind::Text) { &args[..1] } else { &[] };
        hook::call_fast(c.cpu, o.load(Ordering::Relaxed), this, c.edx, args) as u64
    });
    let pop = if matches!(kind, Kind::Text) { 4 } else { 0 };
    match hook::switchable(cpu, at, pop, handler, true) {
        Ok(sw) => original.store(sw.original, Ordering::Relaxed),
        Err(e) => log::warn!("FrameHold: {at:#x} not hooked: {e}"),
    }
}

/// Frame `f` (the game's; `complex`: a CFrame) held by `what` (more of
/// it: what was held stays).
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
    log::debug!("FrameHold: {f:#x} ({}) held: {what}", crate::game::inspector::class(f));
    *HELD.lock().unwrap().get_or_insert_default().entry(f).or_default() |= what;
}

/// `what` of frame `f` held no more: what the game wanted of it meanwhile.
pub fn release(f: u32, what: u32) -> Wanted {
    let mut h = HELD.lock().unwrap();
    let h = h.get_or_insert_default();
    let left = h.get(&f).copied().unwrap_or(0) & !what;
    if left == 0 {
        h.remove(&f);
    } else {
        h.insert(f, left);
    }
    let mut w = WANTED.lock().unwrap();
    let w = w.get_or_insert_default();
    let mut out = Wanted::default();
    if let Some(had) = w.get_mut(&f) {
        if what & TEXT != 0 {
            out.text = had.text.take();
        }
        if what & VISIBLE != 0 {
            out.visible = had.visible.take();
        }
        if *had == Wanted::default() {
            w.remove(&f);
        }
    }
    out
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
pub fn clear() {
    *HELD.lock().unwrap() = None;
    *WANTED.lock().unwrap() = None;
    *HIDDEN.lock().unwrap() = None;
}
