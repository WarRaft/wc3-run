//! The water's vertices made for a draw: Game.dll 1.26a +0x75b0d0
//! (`Terrain_FillWater`) and +0x752ab0 (`Terrain_FillWaterColors`), for each
//! piece of water the camera sees, each frame (`Terrain_DrawWater`,
//! +0x75b240: one draw each, sorted among the see-through).
//!
//! `thiscall`: the ground's view, the piece, which water (its kinds from
//! the view's +0x310, 0x17C each; its look at +0x110 there: +0x34 its
//! pictures, +0x4C how far its coordinates have moved, +0x54 its height,
//! +0x68 the picture now). A piece's water (+0x6C how many, +0x70, 0x50
//! each): how many vertices (+4), positions (+8), coordinates (+0x18),
//! colours (+0x24 how many, +0x28). What's made goes in the view's own
//! arrays, one for all the water: positions +0x740, coordinates +0x750,
//! colours +0x760 (each: its room, how many, where).
//!
//! A vertex's colour: its own by the base (SetWaterBaseColor's, the view's
//! +0x324) by the fog of war's there (the view's table at +0x9DC, its
//! second half where water is walled off by a cliff's edge). The ground's
//! point it's at is found as the game does (+0x747450).
//!
//! Only the picture. By the switch of `ground`: `WC3RUN_GROUND=0`: the
//! game's; `=check`: both, compared to the bit. What a map's look of the
//! water changes (`water_look`) goes over either.

use crate::cpu::{Call, Cpu};
use crate::win::d3d8::water_look::{self, Look};
use crate::{hook, mem};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Pops 12 (the last: where to put the picture) and 8.
const FILL: (u32, [u8; 8]) = (0x6F75_B0D0, [0x8B, 0x54, 0x24, 0x08, 0x8B, 0x44, 0x24, 0x04]);
const COLOURS: (u32, [u8; 8]) = (0x6F75_2AB0, [0x8B, 0x44, 0x24, 0x08, 0x83, 0xEC, 0x0C, 0x53]);
/// An array made as long (`thiscall`: it; how many).
const GROW_12: u32 = 0x6F35_C6D0;
const GROW_8: u32 = 0x6F72_D750;
const GROW_4: u32 = 0x6F37_CA80;
/// Half a cell.
const HALF: u32 = 0x6FAA_1744;

static ORIGINALS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// The check's: compared, not the same.
static SEEN: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Whose vertices (`WC3RUN_GROUND`).
#[derive(Clone, Copy, PartialEq)]
enum How {
    Ours,
    Games,
    Check,
}

#[inline]
fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

#[inline]
fn real(a: u32) -> f32 {
    f32::from_bits(rd(a))
}

/// A piece's water of a kind.
fn water(piece: u32, n: u32) -> Option<u32> {
    (n < rd(piece + 0x6C)).then(|| rd(piece + 0x70) + 0x50 * n)
}

fn array(cpu: &mut dyn Cpu, at: u32, n: u32, grow: u32) -> u32 {
    if rd(at + 4) != n {
        hook::call_fast(cpu, grow, at, 0, &[n]);
    }
    rd(at + 8)
}

fn put(to: u32, v: &[u32]) {
    crate::cpu::emu::written(to, 4 * v.len() as u32);
    for (at, v) in (to..).step_by(4).zip(v) {
        unsafe { mem::write_u32(at, *v) };
    }
}

fn fill(c: &mut Call, how: How) -> u64 {
    let check = how == How::Check;
    let (view, piece, n, picture) = (c.ecx, c.arg(0), c.arg(1), c.arg(2));
    // (+0x73C: the ground itself moves; the game's then.)
    let Some(w) = water(piece, n).filter(|_| rd(view + 0x73C) == 0 && how != How::Games) else {
        let r = hook::call_fast(c.cpu, ORIGINALS[0].load(Ordering::Relaxed), view, c.edx, &[piece, n, picture]) as u64;
        if let Some(w) = water(piece, n) {
            raise(view, w);
        }
        return r;
    };
    let look = rd(view + 0x310) + 0x17C * n + 0x110;
    let count = rd(w + 4);
    let (from, uv) = (rd(w + 8), rd(w + 0x18));
    let still = water_look::still() && !check;
    let (up, u, v) = (real(look + 0x54), real(look + 0x4C), real(look + 0x50));
    let (u, v) = if still { (0.0, 0.0) } else { (u, v) };
    let mut positions = Vec::with_capacity(3 * count as usize);
    let mut coordinates = Vec::with_capacity(2 * count as usize);
    for i in 0..count {
        let p = from + 12 * i;
        positions.extend([rd(p), rd(p + 4), (up + real(p + 8)).to_bits()]);
        let t = uv + 8 * i;
        coordinates.extend([(real(t) + u).to_bits(), (real(t + 4) + v).to_bits()]);
    }
    if check {
        hook::call_fast(c.cpu, ORIGINALS[0].load(Ordering::Relaxed), view, c.edx, &[piece, n, picture]);
        same("positions", rd(view + 0x748), &positions);
        same("coordinates", rd(view + 0x758), &coordinates);
        raise(view, w);
        return 0;
    }
    let to = array(c.cpu, view + 0x740, count, GROW_12);
    put(to, &positions);
    let to = array(c.cpu, view + 0x750, count, GROW_8);
    put(to, &coordinates);
    raise(view, w);
    unsafe { mem::write_u32(picture, rd(rd(look + 0x34) + if still { 0 } else { 4 * rd(look + 0x68) })) };
    0
}

/// The waves a map asked for (`water_look`) put in the places made. (What
/// else asks for the water's height has the game's.)
fn raise(view: u32, w: u32) {
    let Some(look) = water_look::now().filter(Look::waving) else { return };
    let (count, own) = (rd(w + 4).min(rd(w + 0x24)).min(rd(view + 0x744)), rd(w + 0x28));
    let places = rd(view + 0x748);
    crate::cpu::emu::written(places, 12 * count);
    for i in 0..count {
        let p = places + 12 * i;
        let z = real(p + 8) + look.rise(real(p), real(p + 4), rd(own + 4 * i));
        unsafe { mem::write_u32(p + 8, z.to_bits()) };
    }
}

/// Two colours by one another.
fn by(a: u32, b: u32) -> u32 {
    let (a, b) = (a.to_le_bytes(), b.to_le_bytes());
    u32::from_le_bytes(std::array::from_fn(|i| (a[i] as u32 * b[i] as u32 / 255) as u8))
}

/// Where in the view's table the fog of war's colour at a point is
/// (+0x74cab0, +0x74cbb0).
struct Fog {
    wide: u32,
    high: u32,
    /// The world's corner, half a cell taken.
    corner: [f32; 2],
    half: f32,
    points: u32,
    /// The points' flags looked at; fog at all.
    flags: bool,
    fog: bool,
    seen: u32,
}

impl Fog {
    fn new(view: u32) -> Self {
        Self {
            wide: rd(view + 0xB4),
            high: rd(view + 0xB8),
            corner: [real(view + 0xC8), real(view + 0xC4)],
            half: real(HALF),
            points: rd(view + 0xE4),
            flags: rd(view + 0x21E0) != 0,
            fog: rd(view + 0x970) & 0x200 != 0,
            seen: rd(view + 0x9C4),
        }
    }

    /// The game's rounding: by a float's bits.
    fn cell(&self, v: f32, k: usize) -> i16 {
        let v = v - self.half;
        let f = ((v - self.corner[k]) as f64 * 0.0078125 + 0.5) as f32;
        let sign = (f.to_bits() >> 31).wrapping_neg() as i32;
        let whole = ((f.abs() as f64 + 65536.0) as f32).to_bits() as i32 >> 7 & 0x7FFF;
        (whole ^ sign).wrapping_sub(sign) as i16
    }

    fn at(&self, p: u32) -> u32 {
        const NONE: u32 = 2 * 256 + 255;
        let x = self.cell(real(p), 0) as i32 as u32;
        let y = self.cell(real(p + 4), 1) as i32 as u32;
        if x > self.wide || y > self.high {
            return NONE;
        }
        let i = rd(self.points + 0x1C * ((self.wide + 1) * y + x) + 4) & 0x3FFFF;
        let (x, y) = (i % (self.wide + 1), i / (self.wide + 1));
        if x >= self.wide || y >= self.high {
            return NONE;
        }
        let edge = self.flags && rd(self.points + 0x1C * i + 0xC) & 0xC0 != 0;
        let fog = if self.fog || edge { (unsafe { mem::slice(self.seen + self.wide * y + x, 1) })[0] } else { 0 };
        (2 + edge as u32) * 256 + fog as u32
    }
}

fn colours(c: &mut Call, how: How) -> u64 {
    let check = how == How::Check;
    let (view, piece, n) = (c.ecx, c.arg(0), c.arg(1));
    let game = |c: &mut Call| hook::call_fast(c.cpu, ORIGINALS[1].load(Ordering::Relaxed), view, c.edx, &[piece, n]) as u64;
    // (+0x21E4: 16-bit fog, never in 1.26a.)
    let Some(w) = water(piece, n).filter(|_| rd(view + 0x21E4) == 0) else { return game(c) };
    let look = water_look::now();
    if look.is_some() {
        water_look::based(rd(view + 0x324));
    }
    // (By our shaders the vertices have the game's.)
    let look = look.filter(|_| !water_look::by_shaders());
    if how == How::Games && look.is_none() {
        return game(c);
    }
    let count = rd(w + 0x24);
    let (from, own, base, table) = (rd(w + 8), rd(w + 0x28), rd(view + 0x324), view + 0x9DC);
    let fog = Fog::new(view);
    let mut out: Vec<u32> = (0..count).map(|i| by(by(rd(own + 4 * i), base), rd(table + 4 * fog.at(from + 12 * i)) | 0xFF00_0000)).collect();
    if check {
        game(c);
        same("colours", rd(view + 0x768), &out);
        if look.is_none() {
            return 0;
        }
    }
    if let Some(look) = look {
        for (i, v) in out.iter_mut().enumerate() {
            *v = look.vertex(rd(own + 4 * i as u32), base, *v);
        }
    }
    let to = array(c.cpu, view + 0x760, count, GROW_4);
    put(to, &out);
    0
}

fn same(what: &str, at: u32, ours: &[u32]) {
    let n = SEEN[0].fetch_add(1, Ordering::Relaxed) + 1;
    if let Some(i) = (0..ours.len()).find(|&i| rd(at + 4 * i as u32) != ours[i])
        && SEEN[1].fetch_add(1, Ordering::Relaxed) < 20
    {
        log::error!("water: other {what} at {i} of {}: {:#x}, the game's {:#x}", ours.len(), ours[i], rd(at + 4 * i as u32));
    }
    if n.is_multiple_of(20_000) {
        log::info!("water: {n} arrays compared, {} not the same", SEEN[1].load(Ordering::Relaxed));
    }
}

pub fn install(cpu: &mut dyn Cpu) {
    let how = std::env::var("WC3RUN_GROUND").unwrap_or_default();
    let how = match how.as_str() {
        "0" => How::Games,
        "check" => How::Check,
        _ => How::Ours,
    };
    type Ours = fn(&mut Call, How) -> u64;
    let hooks: [((u32, [u8; 8]), u16, Ours); 2] = [(FILL, 12, fill), (COLOURS, 8, colours)];
    for (((at, starts), pop, ours), original) in hooks.into_iter().zip(&ORIGINALS) {
        let now = unsafe { mem::slice(at, starts.len() as u32) };
        // A chain of calls may already be ours there (`call_chains`).
        if now != starts && now[0] != 0xE9 {
            log::error!("water: Game.dll's {at:#x} isn't what's expected");
            continue;
        }
        match hook::switchable(cpu, at, pop, Arc::new(move |c: &mut Call| ours(c, how)), true) {
            Ok(s) => original.store(s.original, Ordering::Relaxed),
            Err(e) => log::error!("water: {at:#x}: {e}"),
        }
    }
}
