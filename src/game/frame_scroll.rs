//! Text areas scrolled (`BlzFrameSetValue` of one, or of its bar): how
//! many lines are under those seen, 0 at the last ones, as the bar has it.
//!
//! The game counts an area's lines as it's drawn (CTextArea's +0x220,
//! +0x224, +0x228: to do), then shows its bar and puts it at the last
//! lines whatever it was at. So a value waits here till the area has been
//! drawn. Lines added later leave a scrolled area where it was, its value
//! more by as many: what it is now is kept as the script's (saved).
//!
//! `BlzTextAreaFrameSetAutoScroll`: on, every line added shows the last ones,
//! wherever the area was scrolled to; off, none added moves it, at its last
//! lines too. Never asked: the game's own (at the last lines it stays there,
//! scrolled it stays where it is).
//!
//! CTextArea: +0x20C its bar.

use super::inspector::is_a;
use super::{frame_values as values, frames};
use crate::cpu::Cpu;
use crate::mem;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The framehandles scrolled, and the values that wait.
static SCROLLED: Mutex<BTreeMap<u32, Option<f32>>> = Mutex::new(BTreeMap::new());

/// The areas whose way was asked, and for those that aren't to be moved the
/// value and the most of the bar as they last were.
static AUTO: Mutex<BTreeMap<u32, (bool, Option<(f32, f32)>)>> = Mutex::new(BTreeMap::new());

/// The most of a bar.
const MOST: u32 = 0x1F0;

fn rd(at: u32) -> u32 {
    if at < 0x1_0000 || !mem::readable(at, 4) { 0 } else { unsafe { mem::read_u32(at) } }
}

/// A text area and its bar, `f` being either.
pub fn area(f: u32) -> Option<(u32, u32)> {
    if is_a(f, "CTextArea") {
        return Some((f, rd(f + 0x20C))).filter(|a| a.1 != 0);
    }
    if !is_a(f, "CScrollBar") {
        return None;
    }
    let parent = rd(f + 0x20);
    (is_a(parent, "CTextArea") && rd(parent + 0x20C) == f).then_some((parent, f))
}

/// Framehandle `h`, a text area or its bar, to be scrolled to `v`.
pub fn want(h: u32, v: f32) -> Result<(), String> {
    if v.is_nan() {
        return Err("not a number".into());
    }
    SCROLLED.lock().unwrap().insert(h, Some(v));
    Ok(())
}

/// The value that waits.
pub fn wanted(h: u32) -> Option<f32> {
    SCROLLED.lock().unwrap().get(&h).copied().flatten()
}

/// Whether an area is to follow the lines added.
pub fn follow(h: u32, on: bool) {
    AUTO.lock().unwrap().insert(h, (on, None));
}

/// Lines added to an area.
pub fn added(h: u32) {
    if AUTO.lock().unwrap().get(&h).is_some_and(|a| a.0) {
        SCROLLED.lock().unwrap().insert(h, Some(0.0));
    }
}

pub fn save(w: &mut Vec<u8>) {
    use jass_vm::vm::saved;
    let all = AUTO.lock().unwrap();
    saved::u32(w, all.len() as u32);
    for (h, a) in all.iter() {
        saved::u32(w, *h);
        saved::u32(w, a.0 as u32);
    }
}

pub fn load(r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    let mut all = BTreeMap::new();
    for _ in 0..r.u32()? {
        all.insert(r.u32()?, (r.u32()? != 0, None));
    }
    *AUTO.lock().unwrap() = all;
    Ok(())
}

pub fn forget() {
    clear();
    AUTO.lock().unwrap().clear();
}

/// The areas not to be moved: at the last lines, the game would go on with
/// those added.
fn stay(cpu: &mut dyn Cpu) {
    let all: Vec<(u32, Option<(f32, f32)>)> = AUTO.lock().unwrap().iter().filter(|(_, a)| !a.0).map(|(h, a)| (*h, a.1)).collect();
    for (h, had) in all {
        let Some((area, bar)) = frames::frame(cpu, h).and_then(|f| area(f.0)) else { continue };
        if [0x220, 0x224, 0x228].iter().any(|at| rd(area + at) != 0) || wanted(h).is_some() {
            continue;
        }
        let (now, most) = (values::value(cpu, bar), f32::from_bits(rd(bar + MOST)));
        if let Some((value, before)) = had
            && value == 0.0
            && now == 0.0
            && most > before
        {
            SCROLLED.lock().unwrap().insert(h, Some(most - before));
        }
        if let Some(a) = AUTO.lock().unwrap().get_mut(&h) {
            a.1 = Some((now, most));
        }
    }
}

pub fn clear() {
    SCROLLED.lock().unwrap().clear();
}

/// Each frame presented.
pub fn frame(cpu: &mut dyn Cpu) {
    if !AUTO.lock().unwrap().is_empty() && frames::has_ui() {
        stay(cpu);
    }
    let all: Vec<(u32, Option<f32>)> = SCROLLED.lock().unwrap().iter().map(|(h, v)| (*h, *v)).collect();
    if all.is_empty() || !frames::has_ui() {
        return;
    }
    for (h, wanted) in all {
        let Some((area, bar)) = frames::frame(cpu, h).and_then(|f| area(f.0)) else { continue };
        if [0x220, 0x224, 0x228].iter().any(|at| rd(area + at) != 0) {
            continue;
        }
        if let Some(v) = wanted {
            // (Put by this, not the player: told of to no one.)
            super::frame_events::quietly(|| {
                if let Err(e) = values::set_value(cpu, bar, v) {
                    log::warn!("frames: BlzFrameSetValue: {e}");
                }
            });
            SCROLLED.lock().unwrap().insert(h, None);
        }
        frames::scrolled(h, values::value(cpu, bar));
    }
}
