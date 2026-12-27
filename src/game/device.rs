//! The game's graphics device, where a busy frame's time goes (Game.dll
//! 1.26a, its D3D8 one): what each draw sets, and its vertices.
//!
//! - Before each draw +0x52ef90 goes over every state the draw needs, each
//!   looked up by the game in a table of what's set (+0x52e030 the render
//!   states', +0x52e170 the stages'), the device called only for one that
//!   changed: some thirty lookups a draw that mostly find nothing to do.
//!   Ours looks them up the same way in the same tables (other code of the
//!   game's uses them too) and calls the same functions of the device's.
//! - +0x530e00 writes a draw's vertices in the device's buffer, one at a
//!   time, each bone's multiplied by its matrix (by the GPU where it can:
//!   `d3d8::skin`, nothing written then). The game has its own
//!   quicker ways with SSE and MMX, left alone by what `cpuid` says. Ours
//!   is the plain one; a position may differ from it in a float's last
//!   bit (it's only drawn).

use crate::cpu::{Call, Cpu};
use crate::win::d3d8;
use crate::{hook, mem};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// `thiscall`, no arguments: what's set made what the draw needs.
const SETTLE: u32 = 0x6F52_EF90;
const SETTLE_STARTS: [u8; 3] = [0x56, 0x8B, 0xF1];
/// Its parts: the lights, the fog, the flags (`thiscall`, no arguments),
/// the constants changed.
const LIGHTS: u32 = 0x6F52_E830;
const FOG: u32 = 0x6F52_E2C0;
const FLAGS: u32 = 0x6F52_E360;
const CONSTANTS: u32 = 0x6F52_9470;
/// `thiscall`: the buffer; pops 4.
const FILL: u32 = 0x6F53_0E00;
const FILL_STARTS: [u8; 9] = [0x83, 0xEC, 0x2C, 0x8B, 0x91, 0x90, 0x00, 0x00, 0x00];

/// 1 till the lights' structure is cleared the first time.
const LIGHT_UNMADE: u32 = 0x6FA8_8F8C;
/// The fog's: whether it's a pixel's (asked of the registry once, +0x6facc710).
const FOG_ASKED: u32 = 0x6FAC_C710;
const FOG_PIXEL: u32 = 0x6FA8_8F88;

/// The vertices given (+0x531220): how many, then each part's address and
/// step: positions, normals, colours, the bones' indices, two textures'
/// coordinates.
const COUNT: u32 = 0x6FAC_C7B4;
const POSITIONS: [u32; 2] = [0x6FAC_C7B0, 0x6FAC_C7AC];
const NORMALS: [u32; 2] = [0x6FAC_C7A8, 0x6FAC_C7A4];
const COLOURS: [u32; 2] = [0x6FAC_C7A0, 0x6FAC_C79C];
const BONES: [u32; 2] = [0x6FAC_C798, 0x6FAC_C794];
const UV0: [u32; 2] = [0x6FAC_C78C, 0x6FAC_C784];
const UV1: [u32; 2] = [0x6FAC_C790, 0x6FAC_C788];

static SETTLE_ORIGINAL: AtomicU32 = AtomicU32::new(0);
static FILL_ORIGINAL: AtomicU32 = AtomicU32::new(0);

#[inline]
fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

fn wr(a: u32, v: u32) {
    unsafe { mem::write_u32(a, v) }
}

/// A call of the device's function at `at` in its table.
fn device(cpu: &mut dyn Cpu, this: u32, at: u32, args: &[u32]) {
    let d = rd(this + 0x584);
    let f = rd(rd(d) + at);
    let mut all = [d, 0, 0, 0];
    all[1..=args.len()].copy_from_slice(args);
    hook::call_fast(cpu, f, 0, 0, &all[..=args.len()]);
}

/// A render state (+0x52e030; its table: 256 of the state and its value).
fn state(cpu: &mut dyn Cpu, this: u32, what: u32, v: u32) {
    let mut i = what;
    let mut at = 0;
    let mut there = 0;
    for _ in 0..0x100 {
        i = (i + 7) & 0xFF;
        at = this + 0x6E8 + 8 * i;
        there = rd(at);
        if there == u32::MAX || there == what {
            break;
        }
    }
    if there == u32::MAX || rd(at + 4) != v {
        device(cpu, this, 0xC8, &[what, v]);
        wr(at, what);
        wr(at + 4, v);
    }
}

/// A stage's state (+0x52e170; its table: 128 of the stage, the state and
/// its value).
fn stage(cpu: &mut dyn Cpu, this: u32, stage: u32, what: u32, v: u32) {
    let mut i = stage + what;
    let mut at = 0;
    for _ in 0..0x80 {
        i = (i + 7) & 0x7F;
        at = this + 0xEF8 + 12 * i;
        let there = rd(at);
        if there == u32::MAX || there == stage && rd(at + 4) == what {
            break;
        }
    }
    if rd(at) == u32::MAX || rd(at + 8) != v {
        device(cpu, this, 0xFC, &[stage, what, v]);
        wr(at, stage);
        wr(at + 4, what);
        wr(at + 8, v);
    }
}

/// A stage's texture (+0x52e0e0).
fn texture(cpu: &mut dyn Cpu, this: u32, stage: u32, v: u32) {
    let at = this + 0xEE8 + 8 * stage;
    if rd(at) == u32::MAX || rd(at + 4) != v {
        device(cpu, this, 0xF4, &[stage, v]);
        wr(at + 4, v);
    }
    if rd(at) != stage {
        wr(at, stage);
    }
}

/// The textures and the blending (+0x52e4f0).
fn textures(cpu: &mut dyn Cpu, this: u32) {
    let format = rd(this + 0x228);
    if format <= 5 {
        // Whether the vertices have colours: the materials' sources.
        state(cpu, this, 0x91, format & 1);
        state(cpu, this, 0x93, format & 1);
    }
    for k in 0..rd(this + 0xAC).min(2) {
        let op = rd(this + 0x390 + 4 * k);
        stage(cpu, this, k, 1, rd(0x6FA8_8F54 + 4 * op));
        stage(cpu, this, k, 4, rd(0x6FA8_8F68 + 4 * op));
        if rd(this + 0x390 + 4 * k) == 0 {
            texture(cpu, this, k, 0);
            stage(cpu, this, k, 0xB, k);
            stage(cpu, this, k, 0x18, 0);
            continue;
        }
        let t = rd(this + 0x398 + 4 * k);
        let bias = rd(0x6F95_762C);
        // The texture made ready.
        let table = rd(this);
        hook::call_fast(cpu, rd(table), this, table, &[t]);
        texture(cpu, this, k, rd(t + 0x30));
        stage(cpu, this, k, 2, 2);
        stage(cpu, this, k, 3, 1);
        stage(cpu, this, k, 5, 2);
        stage(cpu, this, k, 6, 1);
        stage(cpu, this, k, 0x13, bias);
        let filter = 0x6FA8_8F1C + 12 * (rd(t + 0x20) & 3);
        for (n, what) in [0x10, 0x11, 0x12].into_iter().enumerate() {
            stage(cpu, this, k, what, rd(filter + 4 * n as u32));
        }
        let wraps = rd(t + 0x20);
        stage(cpu, this, k, 0xD, rd(0x6FA8_8F4C + 4 * (wraps >> 2 & 1)));
        stage(cpu, this, k, 0xE, rd(0x6FA8_8F4C + 4 * (wraps >> 3 & 1)));
        stage(cpu, this, k, 0xB, k);
        stage(cpu, this, k, 0x18, 2);
    }
    let blend = rd(this + 0x3A0);
    if blend == 0 {
        state(cpu, this, 0x1B, 0);
        state(cpu, this, 0xF, 0);
        return;
    }
    state(cpu, this, 0x1B, 1);
    state(cpu, this, 0x13, rd(0x6FA8_8EEC + 4 * blend));
    state(cpu, this, 0x14, rd(0x6FA8_8F04 + 4 * blend));
    state(cpu, this, 0xF, 1);
    state(cpu, this, 0x19, 7);
    state(cpu, this, 0x18, rd(0x6FA8_8790 + 4 * blend));
}

fn settle(c: &mut Call) -> u64 {
    let this = c.ecx;
    let real = |a: u32| f32::from_bits(rd(a));
    // The lights: the game's code only when one changed, or the fog's ends.
    let lit = (0..8).any(|i| rd(this + 0x4C8 + 4 * i) != 0);
    if lit || rd(LIGHT_UNMADE) != 0 || real(this + 0x36C) != real(this + 0x4E8) || real(this + 0x370) != real(this + 0x4EC) {
        hook::call_fast(c.cpu, LIGHTS, this, 0, &[]);
    }
    if rd(FOG_ASKED) == 0 {
        hook::call_fast(c.cpu, FOG, this, 0, &[]);
    } else {
        let caps = rd(this + 0x5AC);
        let pixel = rd(FOG_PIXEL) != 0 && caps & 0x100 != 0 && caps & 0x10_0000 != 0;
        state(c.cpu, this, if pixel { 0x23 } else { 0x8C }, rd(0x6FA8_8F7C + 4 * rd(this + 0x374)));
        for (what, at) in [(0x24, 0x378), (0x25, 0x37C), (0x26, 0x380), (0x22, 0x384)] {
            state(c.cpu, this, what, rd(this + at));
        }
    }
    if rd(this + 0x388) != rd(this + 0x504) || rd(this + 0x38C) != rd(this + 0x508) {
        hook::call_fast(c.cpu, FLAGS, this, 0, &[]);
    }
    textures(c.cpu, this);
    if rd(this + 0x28) != 0 {
        hook::call_fast(c.cpu, CONSTANTS, this, 0, &[]);
    }
    0
}

/// `N` words of the guest's at `a`.
#[inline]
unsafe fn words<const N: usize>(a: u32) -> [u32; N] {
    unsafe { (a as usize as *const [u32; N]).read_unaligned() }
}

#[inline]
unsafe fn put<const N: usize>(a: u32, v: [u32; N]) {
    unsafe { (a as usize as *mut [u32; N]).write_unaligned(v) }
}

#[inline]
unsafe fn reals<const N: usize>(a: u32) -> [f32; N] {
    unsafe { (a as usize as *const [f32; N]).read_unaligned() }
}

fn fill(c: &mut Call) -> u64 {
    let (this, to) = (c.ecx, c.arg(0));
    let (format, skinned) = (rd(this + 0x228), rd(this + 0x224));
    if format > 5 || skinned > 1 || to == 0 {
        return hook::call_fast(c.cpu, FILL_ORIGINAL.load(Ordering::Relaxed), this, c.edx, &[to]) as u64;
    }
    let n = rd(COUNT);
    let size = 24 + 4 * format;
    // Where in a vertex its colour and textures' coordinates are.
    let (colour, uv0, uv1) = [(0, 0, 0), (24, 0, 0), (0, 24, 0), (24, 28, 0), (0, 24, 32), (24, 28, 36)][format as usize];
    let part = |p: [u32; 2]| (rd(p[0]), rd(p[1]));
    let (p, n3, col, t0, t1, bones) = (part(POSITIONS), part(NORMALS), part(COLOURS), part(UV0), part(UV1), part(BONES));
    let matrices = rd(this + 0x19C);
    if n == 0 {
        return 0;
    }
    let given = d3d8::skin::Given { count: n, format, positions: p, normals: n3, colours: col, bones, uv0: t0, uv1: t1 };
    if skinned != 0 && d3d8::skin::give(to, given, matrices) {
        return 0;
    }
    crate::cpu::emu::written(to, n.wrapping_mul(size));
    if d3d8::between() {
        super::smooth::written(to, t0.0);
    }
    let at = |p: (u32, u32), i: u32| p.0.wrapping_add(p.1.wrapping_mul(i));
    for i in 0..n {
        let v = to + size * i;
        // Safety: the game's own buffers, as its code reads and writes them.
        unsafe {
            if skinned == 0 {
                put(v, words::<3>(at(p, i)));
                put(v + 12, words::<3>(at(n3, i)));
            } else {
                let bone = *(at(bones, i) as usize as *const u8) as u32;
                let m: [f32; 12] = reals(matrices + 0x30 * bone);
                let (a, b): ([f32; 3], [f32; 3]) = (reals(at(p, i)), reals(at(n3, i)));
                let turn = |q: [f32; 3], k: usize| q[0] * m[k] + q[1] * m[3 + k] + q[2] * m[6 + k];
                put(v, [0, 1, 2].map(|k| (turn(a, k) + m[9 + k]).to_bits()));
                put(v + 12, [0, 1, 2].map(|k| turn(b, k).to_bits()));
            }
            if colour != 0 {
                put(v + colour, words::<1>(at(col, i)));
            }
            if uv0 != 0 {
                put(v + uv0, words::<2>(at(t0, i)));
            }
            if uv1 != 0 {
                put(v + uv1, words::<2>(at(t1, i)));
            }
        }
    }
    if skinned != 0 {
        d3d8::skin::check(to, &given);
    }
    0
}

/// `WC3RUN_DEVICE=0`: the game's code.
pub fn install(cpu: &mut dyn Cpu) {
    if std::env::var("WC3RUN_DEVICE").is_ok_and(|v| v == "0") {
        return;
    }
    type Ours = fn(&mut Call) -> u64;
    let hooks: [(u32, &[u8], u16, Ours, &AtomicU32); 2] = [(SETTLE, &SETTLE_STARTS, 0, settle, &SETTLE_ORIGINAL), (FILL, &FILL_STARTS, 4, fill, &FILL_ORIGINAL)];
    for (at, starts, pop, ours, original) in hooks {
        let now = unsafe { mem::slice(at, starts.len() as u32) };
        // A chain of calls may already be ours there (`call_chains`).
        if now != starts && now[0] != 0xE9 {
            log::error!("device: Game.dll's {at:#x} isn't what's expected");
            continue;
        }
        match hook::switchable(cpu, at, pop, Arc::new(ours), true) {
            Ok(s) => original.store(s.original, Ordering::Relaxed),
            Err(e) => log::error!("device: {at:#x}: {e}"),
        }
    }
}
