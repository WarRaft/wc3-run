//! `FrameSetLight`, `FrameClearLight` (jvm's own, `src/game/frames.rs`):
//! a light of a frame's, on every model in it. Nothing lights a map's
//! frames: the models in them are black but for their unshaded layers.
//! The game lights its own (the portrait, the cinematics', the score
//! screen's) by lights put in a list the frame has (+0x150, CFrame's
//! AddLight +0x607e80), turned on before it's drawn (a CFrame's vtable's
//! +0x608100) and off after (+0x6081c0), if its LayerStyle hasn't
//! NOSHADING.
//!
//! Ours are the same lights, turned on at the same places: for a frame
//! with one, and for any in it, the nearest above's. A frame's own takes
//! the place of the game's (a portrait's); a frame the game lights keeps
//! its light in a lit one.

use crate::cpu::{Call, Cpu, Handler};
use crate::{hook, mem};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// A CFrame before and after it's drawn (thiscall: the time, two more;
/// none), its destructor (thiscall).
const BEFORE_DRAW: u32 = 0x6F60_8100;
const AFTER_DRAW: u32 = 0x6F60_81C0;
const DESTROYED: u32 = 0x6F60_8330;
/// A light made (its handle), let go (ECX), its time (ECX; the time),
/// turned on and off (ECX).
const LIGHT: u32 = 0x6F4E_AFE0;
const LET_GO: u32 = 0x6F4C_40A0;
const LIGHT_TIME: u32 = 0x6F4E_A050;
const LIGHT_ON: u32 = 0x6F4E_A030;
const LIGHT_OFF: u32 = 0x6F4E_A040;
/// A light's number (EDX: 2 its ambient's strength, 3 its own), colour
/// (EDX: 0 ambient, 1 its own; three floats: blue, green, red), direction (EDX 4; three
/// floats, 0).
const LIGHT_NUMBER: u32 = 0x6F4E_8380;
const LIGHT_COLOR: u32 = 0x6F4E_82C0;
const LIGHT_VECTOR: u32 = 0x6F4E_82D0;
/// A CFrame's parent, its LayerStyle's flags (NOSHADING 4), the game's
/// lights in it.
const PARENT: u32 = 0x20;
const STYLE: u32 = 0x124;
const NO_SHADING: u32 = 4;
const LIGHTS: u32 = 0x158;

/// A light as it's set: where it goes (the reals' bits), its colour and
/// the one everywhere (0xAARRGGBB, the alpha nothing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub along: [u32; 3],
    pub color: u32,
    pub ambient: u32,
}

/// The game's lights by the frames they're of.
static LIT: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);
/// The one on now (a frame being drawn), 0 none.
static ON: AtomicU32 = AtomicU32::new(0);

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

/// A colour as the game's lights have it: blue, green, red.
fn bgr(c: u32) -> [f32; 3] {
    [0, 8, 16].map(|s| (c >> s & 0xFF) as f32 / 255.0)
}

/// Frame `f`'s light, made or changed.
pub fn set(cpu: &mut dyn Cpu, f: u32, l: &Light) {
    install(cpu);
    let had = LIT.lock().unwrap().as_ref().and_then(|m| m.get(&f).copied());
    let light = had.unwrap_or_else(|| hook::call_fast(cpu, LIGHT, 0, 0, &[]));
    if light == 0 {
        return;
    }
    for which in [2, 3] {
        hook::call_fast(cpu, LIGHT_NUMBER, light, which, &[1f32.to_bits()]);
    }
    let at = crate::win::heap::alloc(12);
    let three = |cpu: &mut dyn Cpu, v: [u32; 3], func: u32, which: u32, args: &[u32]| {
        for (i, v) in v.into_iter().enumerate() {
            unsafe { mem::write_u32(at + 4 * i as u32, v) };
        }
        hook::call_fast(cpu, func, light, which, args);
    };
    three(cpu, bgr(l.ambient).map(f32::to_bits), LIGHT_COLOR, 0, &[at]);
    three(cpu, bgr(l.color).map(f32::to_bits), LIGHT_COLOR, 1, &[at]);
    three(cpu, l.along, LIGHT_VECTOR, 4, &[at, 0]);
    crate::win::heap::free(at);
    LIT.lock().unwrap().get_or_insert_default().insert(f, light);
}

/// Frame `f`'s light gone (the game's own, if it has one, again).
pub fn clear(cpu: &mut dyn Cpu, f: u32) {
    let light = LIT.lock().unwrap().as_mut().and_then(|m| m.remove(&f));
    if let Some(l) = light {
        if ON.load(Ordering::Relaxed) == l {
            off(cpu);
        }
        hook::call_fast(cpu, LET_GO, l, 0, &[]);
    }
}

/// The light a frame's models are drawn by, and whether its own.
fn light_of(f: u32) -> Option<(u32, bool)> {
    let lit = LIT.lock().unwrap();
    let lit = lit.as_ref().filter(|m| !m.is_empty())?;
    if let Some(&l) = lit.get(&f) {
        return Some((l, true));
    }
    if rd(f + LIGHTS) as i32 > 0 {
        return None;
    }
    let mut at = rd(f + PARENT);
    for _ in 0..256 {
        if at == 0 {
            return None;
        }
        if let Some(&l) = lit.get(&at) {
            return Some((l, false));
        }
        at = rd(at + PARENT);
    }
    None
}

fn off(cpu: &mut dyn Cpu) {
    let l = ON.swap(0, Ordering::Relaxed);
    if l != 0 {
        hook::call_fast(cpu, LIGHT_OFF, l, 0, &[]);
    }
}

/// `f` run with no light of the game's in the frame.
fn without<R>(cpu: &mut dyn Cpu, frame: u32, f: impl FnOnce(&mut dyn Cpu) -> R) -> R {
    let had = rd(frame + LIGHTS);
    unsafe { mem::write_u32(frame + LIGHTS, 0) };
    let r = f(cpu);
    unsafe { mem::write_u32(frame + LIGHTS, had) };
    r
}

/// The three functions hooked, once a light is set.
fn install(cpu: &mut dyn Cpu) {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if DONE.swap(true, Ordering::Relaxed) {
        return;
    }
    let mut hooked = |at: u32, pop: u16, handler: fn(&mut Call, u32) -> u64| {
        let original = Arc::new(AtomicU32::new(0));
        let o = original.clone();
        let h: Handler = Arc::new(move |c: &mut Call| handler(c, o.load(Ordering::Relaxed)));
        match hook::switchable(cpu, at, pop, h, true) {
            Ok(sw) => original.store(sw.original, Ordering::Relaxed),
            Err(e) => log::warn!("FrameSetLight: {at:#x} not hooked: {e}"),
        }
    };
    hooked(BEFORE_DRAW, 12, |c, original| {
        let (this, edx) = (c.ecx, c.edx);
        let args: Vec<u32> = c.args()[..3].to_vec();
        off(c.cpu);
        let Some((light, own)) = light_of(this) else {
            return hook::call_fast(c.cpu, original, this, edx, &args) as u64;
        };
        let drawn = if own { without(c.cpu, this, |cpu| hook::call_fast(cpu, original, this, edx, &args)) } else { hook::call_fast(c.cpu, original, this, edx, &args) };
        if drawn != 0 && rd(this + STYLE) & NO_SHADING == 0 {
            hook::call_fast(c.cpu, LIGHT_TIME, light, 0, &[args[0]]);
            hook::call_fast(c.cpu, LIGHT_ON, light, 0, &[]);
            ON.store(light, Ordering::Relaxed);
        }
        drawn as u64
    });
    hooked(AFTER_DRAW, 0, |c, original| {
        let (this, edx) = (c.ecx, c.edx);
        let own = matches!(light_of(this), Some((_, true)));
        off(c.cpu);
        (if own { without(c.cpu, this, |cpu| hook::call_fast(cpu, original, this, edx, &[])) } else { hook::call_fast(c.cpu, original, this, edx, &[]) }) as u64
    });
    hooked(DESTROYED, 0, |c, original| {
        let (this, edx) = (c.ecx, c.edx);
        clear(c.cpu, this);
        hook::call_fast(c.cpu, original, this, edx, &[]) as u64
    });
}
