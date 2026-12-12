//! The mouse kept in a frame (`BlzFrameCageMouse`): its rectangle looked
//! at each frame presented (it may move), the cursor held in it by the
//! host (`win::host::cage`). The player's own: nothing of it is sent.
//!
//! A CLayoutFrame's rectangle: +0x44 its bottom, +0x48 left, +0x4C top,
//! +0x50 right (0.8 × 0.6, up from the window's bottom left).

use super::frames;
use crate::cpu::Cpu;
use crate::mem;
use crate::win::host;
use std::sync::atomic::{AtomicU32, Ordering};

/// The framehandle of the frame the mouse is kept in, 0 none. Saved.
pub static CAGE: AtomicU32 = AtomicU32::new(0);

/// The mouse kept in `h` (another's cage no more), or let out of it (kept
/// on in another: that's another's cage).
pub fn set(h: u32, on: bool) {
    if on {
        CAGE.store(h, Ordering::Relaxed);
    } else {
        let _ = CAGE.compare_exchange(h, 0, Ordering::Relaxed, Ordering::Relaxed);
    }
}

/// Each frame presented: the cage where the frame is now; none while it's
/// hidden, or there's no such frame.
pub fn frame(cpu: &mut dyn Cpu) {
    let h = CAGE.load(Ordering::Relaxed);
    if h == 0 && !host::is_caged() {
        return;
    }
    host::cage(if h == 0 { None } else { rect(cpu, h) });
}

/// A frame's rectangle in the window's pixels (left, top, right, bottom,
/// the last two in it).
fn rect(cpu: &mut dyn Cpu, h: u32) -> Option<[i32; 4]> {
    if !frames::has_ui() || !frames::shown(cpu, h) {
        return None;
    }
    let l = frames::layout(cpu, h)?;
    if !mem::readable(l + 0x44, 16) {
        return None;
    }
    let real = |at: u32| f32::from_bits(unsafe { mem::read_u32(l + at) });
    let (w, t) = frames::window();
    let [left, right] = [0x48, 0x50].map(|at| real(at) / 0.8 * w);
    let [top, bottom] = [0x4C, 0x44].map(|at| (0.6 - real(at)) / 0.6 * t);
    let r = [left.max(0.0).ceil() as i32, top.max(0.0).ceil() as i32, right.min(w) as i32 - 1, bottom.min(t) as i32 - 1];
    (r[0] <= r[2] && r[1] <= r[3]).then_some(r)
}
