//! The game in a view of the host's (macOS): a program that runs the game
//! in its own process (the launcher) gives an `NSView` of its window
//! ([`super::embed`]) and the game draws in it, the view's own pixels; no
//! window of winit's. Its events are taken from AppKit's queue at each
//! pump (on the main thread, the game's), those over the view given to
//! the game, the others passed on (the host's window and its other views
//! work on). Views the host puts above the game's (an overlay: a chat) are
//! the host's: drawn by AppKit over the game, their events theirs. Keys
//! are the game's while its view is the window's first responder: a field
//! of the host's (the chat beside the game) clicked takes them, the game
//! clicked takes them back.

use super::{Pair, Rect, display, focused, input_activates, key, mouse_button, mouse_moved, mouse_wheel};
use objc2::rc::autoreleasepool;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

static VIEW: AtomicUsize = AtomicUsize::new(0);

pub fn set(view: *mut std::ffi::c_void) {
    VIEW.store(view as usize, Ordering::Relaxed);
}

pub fn view() -> Option<*mut AnyObject> {
    Some(VIEW.load(Ordering::Relaxed) as *mut AnyObject).filter(|v| !v.is_null())
}

/// The view's size: in points, in pixels.
pub fn size(v: *mut AnyObject) -> ((f64, f64), (u32, u32)) {
    unsafe {
        let b: Rect = msg_send![v, bounds];
        let px: Rect = msg_send![v, convertRectToBacking: b];
        ((b.1.0, b.1.1), (px.1.0.round().max(1.0) as u32, px.1.1.round().max(1.0) as u32))
    }
}

thread_local! {
    /// The view's window was the key one at the last pump; the system's
    /// cursor hidden (over the view: the game draws its own).
    static KEY: Cell<Option<bool>> = const { Cell::new(None) };
    static HIDDEN: Cell<bool> = const { Cell::new(false) };
}

fn cursor_hidden(hide: bool) {
    if HIDDEN.replace(hide) != hide {
        unsafe {
            if hide {
                let _: () = msg_send![class!(NSCursor), hide];
            } else {
                let _: () = msg_send![class!(NSCursor), unhide];
            }
        }
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWarpMouseCursorPosition(to: Pair) -> i32;
    fn CGAssociateMouseAndMouseCursorPosition(on: i32) -> i32;
}

/// The system's cursor put at a point of the view.
unsafe fn warp(v: *mut AnyObject, x: f64, y: f64) {
    unsafe {
        let win: *mut AnyObject = msg_send![v, window];
        let screens: *mut AnyObject = msg_send![class!(NSScreen), screens];
        let first: *mut AnyObject = msg_send![screens, firstObject];
        if win.is_null() || first.is_null() {
            return;
        }
        let nil: *mut AnyObject = std::ptr::null_mut();
        let p: Pair = msg_send![v, convertPoint: Pair(x, y), toView: nil];
        let p: Pair = msg_send![win, convertPointToScreen: p];
        // CoreGraphics' y is down from the first screen's top.
        let f: Rect = msg_send![first, frame];
        CGWarpMouseCursorPosition(Pair(p.0, f.1.1 - p.1));
        // (Else the mouse stands still a quarter of a second after.)
        CGAssociateMouseAndMouseCursorPosition(1);
    }
}

/// The game's window made: shown in the view, the keys its.
pub fn created(v: *mut AnyObject) {
    unsafe {
        let win: *mut AnyObject = msg_send![v, window];
        if !win.is_null() {
            let _: () = msg_send![win, setAcceptsMouseMovedEvents: true];
            let _: bool = msg_send![win, makeFirstResponder: v];
        }
    }
}

/// How often the screen the view is on is renewed, in 1000 s (the most, of
/// one whose rate changes).
pub fn rate(v: *mut AnyObject) -> Option<u32> {
    autoreleasepool(|_| unsafe {
        let win: *mut AnyObject = msg_send![v, window];
        let screen: *mut AnyObject = if win.is_null() { std::ptr::null_mut() } else { msg_send![win, screen] };
        // (macOS 12's.)
        if screen.is_null() || !msg_send![screen, respondsToSelector: objc2::sel!(minimumRefreshInterval)] {
            return None;
        }
        let secs: f64 = msg_send![screen, minimumRefreshInterval];
        (secs > 0.0).then(|| (1000.0 / secs).round() as u32)
    })
}

/// Each of AppKit's events there are, none waited for.
pub(super) unsafe fn each_event(app: *mut AnyObject, mut f: impl FnMut(*mut AnyObject)) {
    unsafe {
        let past: *mut AnyObject = msg_send![class!(NSDate), distantPast];
        let mode: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: c"kCFRunLoopDefaultMode".as_ptr()];
        loop {
            let ev: *mut AnyObject = msg_send![app, nextEventMatchingMask: usize::MAX, untilDate: past, inMode: mode, dequeue: true];
            if ev.is_null() {
                break;
            }
            f(ev);
        }
    }
}

/// AppKit's events taken (all there are, none waited for).
pub fn pump(hwnd: u32) {
    let Some(v) = view() else { return };
    autoreleasepool(|_| unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        each_event(app, |ev| {
            if hwnd == 0 || !take(hwnd, v, ev) {
                let _: () = msg_send![app, sendEvent: ev];
            }
        });
        if hwnd != 0 {
            // The view made larger or smaller (its window's whole screen).
            super::surface_is(size(v).1);
            let win: *mut AnyObject = msg_send![v, window];
            let key: bool = !win.is_null() && msg_send![win, isKeyWindow];
            if KEY.replace(Some(key)) != Some(key) {
                focused(hwnd, key);
                if !key {
                    cursor_hidden(false);
                }
            }
        }
    });
}

const SHIFT: usize = 1 << 17;
const CONTROL: usize = 1 << 18;
const OPTION: usize = 1 << 19;
const COMMAND: usize = 1 << 20;

/// An event of the view's window given to the game: whether it's taken
/// (not AppKit's then: a key the window would beep at).
unsafe fn take(hwnd: u32, v: *mut AnyObject, ev: *mut AnyObject) -> bool {
    unsafe {
        let ty: usize = msg_send![ev, type];
        let ew: *mut AnyObject = msg_send![ev, window];
        let vw: *mut AnyObject = msg_send![v, window];
        if ew.is_null() || ew != vw {
            return false;
        }
        match ty {
            // Mouse: down 1 3 25, up 2 4 26, moved/dragged 5 6 7 27, wheel 22.
            1 | 2 | 3 | 4 | 5 | 6 | 7 | 22 | 25 | 26 | 27 => {
                let p: Pair = msg_send![ev, locationInWindow];
                let nil: *mut AnyObject = std::ptr::null_mut();
                let q: Pair = msg_send![v, convertPoint: p, fromView: nil];
                let ((bw, bh), (pw, _)) = size(v);
                let back = pw as f64 / bw.max(1.0);
                let inside = q.0 >= 0.0 && q.1 >= 0.0 && q.0 < bw && q.1 < bh;
                let g = display().game;
                // The view's y is up from its bottom; the game's down from its top.
                let (x, y) = super::to_game(q.0 * back, (bh - q.1) * back);
                let (x, y) = (x.clamp(0, g.0 as i32 - 1), y.clamp(0, g.1 as i32 - 1));
                let key: bool = msg_send![vw, isKeyWindow];
                cursor_hidden(inside && key);
                let button = match ty {
                    1 | 2 | 6 => 0,
                    3 | 4 | 7 => 1,
                    _ => 2,
                };
                match ty {
                    5 | 6 | 7 | 27 if inside || super::is_caged() || super::BUTTONS.load(Ordering::Relaxed) != 0 => {
                        mouse_moved(hwnd, x, y);
                        if key && let Some((x, y)) = super::out_of_cage(x, y, !inside) {
                            let (x, y) = super::from_game(x, y);
                            warp(v, x / back, bh - y / back);
                        }
                    }
                    1 | 3 | 25 if inside => {
                        // The keys the game's again.
                        let _: bool = msg_send![vw, makeFirstResponder: v];
                        input_activates(hwnd);
                        super::set_cursor(x, y);
                        mouse_button(hwnd, button, true);
                    }
                    2 | 4 | 26 => mouse_button(hwnd, button, false),
                    22 if inside => {
                        let dy: f64 = msg_send![ev, scrollingDeltaY];
                        let precise: bool = msg_send![ev, hasPreciseScrollingDeltas];
                        mouse_wheel(hwnd, if precise { (dy * 4.0) as i32 } else { (dy * 120.0) as i32 });
                    }
                    _ => {}
                }
                // AppKit's too: the window comes to the front, its title
                // bar is dragged.
                false
            }
            // Keys: down 10, up 11 (a key up the game's always: one
            // pressed in it and let go in a field isn't kept down).
            10 if !first(vw, v) => false,
            12 if !first(vw, v) => false,
            10 | 11 => {
                let flags: usize = msg_send![ev, modifierFlags];
                let code: u16 = msg_send![ev, keyCode];
                // The app's own: Cmd+Q, Cmd+H, Cmd+M.
                if flags & COMMAND != 0 && matches!(code, 0x0C | 0x04 | 0x2E) {
                    return false;
                }
                // Ctrl+Cmd+F: the whole screen, as in every program.
                if flags & COMMAND != 0 && flags & CONTROL != 0 && code == 0x03 {
                    if ty == 10 {
                        super::toggle_fullscreen();
                    }
                    return true;
                }
                let Some(k) = vk(code) else { return true };
                input_activates(hwnd);
                let text = (ty == 10 && flags & COMMAND == 0).then(|| characters(ev)).flatten();
                key(hwnd, k, ty == 10, text.as_deref());
                true
            }
            // Modifiers: which one by its key, pressed by its flag.
            12 => {
                let flags: usize = msg_send![ev, modifierFlags];
                let code: u16 = msg_send![ev, keyCode];
                let (k, bit) = match code {
                    0x38 => (0xA0, SHIFT),
                    0x3C => (0xA1, SHIFT),
                    0x3B => (0xA2, CONTROL),
                    0x3E => (0xA3, CONTROL),
                    0x37 => (0xA2, COMMAND),
                    0x36 => (0xA3, COMMAND),
                    0x3A => (0xA4, OPTION),
                    0x3D => (0xA5, OPTION),
                    _ => return false,
                };
                key(hwnd, k, flags & bit != 0, None);
                true
            }
            _ => false,
        }
    }
}

/// Whether the game's view is its window's first responder.
unsafe fn first(win: *mut AnyObject, v: *mut AnyObject) -> bool {
    unsafe {
        let fr: *mut AnyObject = msg_send![win, firstResponder];
        fr == v
    }
}

/// The text a key typed: Windows' characters (Backspace 8, not DEL), none
/// for the function keys (AppKit's private-use ones).
unsafe fn characters(ev: *mut AnyObject) -> Option<String> {
    unsafe {
        let s: *mut AnyObject = msg_send![ev, characters];
        if s.is_null() {
            return None;
        }
        let c: *const std::ffi::c_char = msg_send![s, UTF8String];
        if c.is_null() {
            return None;
        }
        let t: String = std::ffi::CStr::from_ptr(c)
            .to_string_lossy()
            .chars()
            .filter(|c| !('\u{F700}'..='\u{F8FF}').contains(c))
            .map(|c| if c == '\u{7F}' { '\u{8}' } else { c })
            .collect();
        Some(t).filter(|t| !t.is_empty())
    }
}

/// A Mac key's code (kVK_*) as Windows' virtual key.
fn vk(code: u16) -> Option<u32> {
    Some(match code {
        0x00 => 0x41, 0x0B => 0x42, 0x08 => 0x43, 0x02 => 0x44, 0x0E => 0x45, 0x03 => 0x46, 0x05 => 0x47, 0x04 => 0x48,
        0x22 => 0x49, 0x26 => 0x4A, 0x28 => 0x4B, 0x25 => 0x4C, 0x2E => 0x4D, 0x2D => 0x4E, 0x1F => 0x4F, 0x23 => 0x50,
        0x0C => 0x51, 0x0F => 0x52, 0x01 => 0x53, 0x11 => 0x54, 0x20 => 0x55, 0x09 => 0x56, 0x0D => 0x57, 0x07 => 0x58,
        0x10 => 0x59, 0x06 => 0x5A,
        0x1D => 0x30, 0x12 => 0x31, 0x13 => 0x32, 0x14 => 0x33, 0x15 => 0x34, 0x17 => 0x35, 0x16 => 0x36, 0x1A => 0x37,
        0x1C => 0x38, 0x19 => 0x39,
        0x7A => 0x70, 0x78 => 0x71, 0x63 => 0x72, 0x76 => 0x73, 0x60 => 0x74, 0x61 => 0x75, 0x62 => 0x76, 0x64 => 0x77,
        0x65 => 0x78, 0x6D => 0x79, 0x67 => 0x7A, 0x6F => 0x7B,
        0x35 => 0x1B, 0x24 | 0x4C => 0x0D, 0x31 => 0x20, 0x30 => 0x09, 0x33 => 0x08,
        0x7B => 0x25, 0x7E => 0x26, 0x7C => 0x27, 0x7D => 0x28,
        0x72 => 0x2D, 0x75 => 0x2E, 0x73 => 0x24, 0x77 => 0x23, 0x74 => 0x21, 0x79 => 0x22,
        0x52 => 0x60, 0x53 => 0x61, 0x54 => 0x62, 0x55 => 0x63, 0x56 => 0x64, 0x57 => 0x65, 0x58 => 0x66, 0x59 => 0x67,
        0x5B => 0x68, 0x5C => 0x69,
        0x43 => 0x6A, 0x45 => 0x6B, 0x4E => 0x6D, 0x41 => 0x6E, 0x4B => 0x6F,
        0x1B => 0xBD, 0x18 => 0xBB, 0x21 => 0xDB, 0x1E => 0xDD, 0x2A => 0xDC, 0x29 => 0xBA, 0x27 => 0xDE, 0x2B => 0xBC,
        0x2F => 0xBE, 0x2C => 0xBF, 0x32 => 0xC0,
        _ => return None,
    })
}
