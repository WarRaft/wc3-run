//! UjAPI's natives of the pictures on the ground, 1.26a's `image`
//! (docs/ujapi.md), on the game's own record of each. Its handle is its
//! number among the ground's pictures, the game's own (shadows, selection
//! circles) among them, -1 none: as the game's natives take it. One there's
//! none of gives 0, and nothing's done.

use super::features::Native;
use super::frames::{bytes, give_string, guest_cstr};
use super::handlelists::reals;
use super::reforged_abilities::{rd, wr};
use super::unit_ways;
use super::war3images::location;
use crate::cpu::{Call, Cpu};
use crate::win::heap;
use crate::{hook, mem};

/// The ground (0: none yet), its pictures: how many, the records.
const GROUND: u32 = 0x6FAA_E790;
const COUNT: u32 = 0x2C8;
const ALL: u32 = 0x2CC;
const RECORD: u32 = 0xA0;
/// The textures by their paths: a hash table, its chains (12 bytes each: +0
/// where an entry's links are, +8 the first), how many less one (-1 none);
/// an entry's path and texture.
const TEXTURES: u32 = 0x2D4;
const CHAINS: u32 = 0x1C;
const MASK: u32 = 0x24;
const PATH: u32 = 0x14;
const TEXTURE: u32 = 0x18;

/// A record's: its type, its flags, its height if it's its own, its place,
/// its origin (x, y), its size (x, y), its colour (ARGB), its texture.
const FLAGS: u32 = 4;
const HEIGHT: u32 = 8;
const PLACE: u32 = 0xC;
const ORIGIN: u32 = 0x18;
const SIZE: u32 = 0x20;
const COLOUR: u32 = 0x48;
const ITS_TEXTURE: u32 = 0x4C;
const USED: u32 = 1;
const SHOWN: u32 = 2;
const ALWAYS: u32 = 0x40;
const ABOVE_WATER: u32 = 0x200;

/// The ground's (thiscall: a picture's number; two reals; three; a path).
const SET_ORIGIN: u32 = 0x6F74_18E0;
const SET_SIZE: u32 = 0x6F75_18D0;
const SET_PLACE: u32 = 0x6F74_1970;
const SET_TEXTURE: u32 = 0x6F76_D870;
/// The game's natives.
const N_CREATE: u32 = 0x6F3B_4320;
const N_LOCATION: u32 = 0x6F3D_03B0;
/// The longest side: its points, one at each 128, are numbered by 16 bits.
const LONGEST: f32 = 30000.0;

/// The record of the first argument, its number.
fn first(c: &mut Call) -> Option<(u32, u32)> {
    let (n, ground) = (c.arg(0), rd(GROUND));
    if ground == 0 || n >= rd(ground + COUNT) {
        return None;
    }
    let at = rd(ground + ALL) + n * RECORD;
    (rd(at + FLAGS) & USED != 0).then_some((at, n))
}

fn with<R>(words: &[f32], f: impl FnOnce(u32) -> R) -> R {
    let at = heap::alloc(words.len() as u32 * 4);
    words.iter().enumerate().for_each(|(i, v)| wr(at + i as u32 * 4, v.to_bits()));
    let r = f(at);
    heap::free(at);
    r
}

fn word<const AT: u32>(c: &mut Call) -> u64 {
    first(c).map_or(0, |(i, _)| rd(i + AT)) as u64
}

fn flag<const BIT: u32>(c: &mut Call) -> u64 {
    first(c).is_some_and(|(i, _)| rd(i + FLAGS) & BIT != 0) as u64
}

fn of<const N: usize>(at: u32) -> [f32; N] {
    std::array::from_fn(|i| f32::from_bits(rd(at + i as u32 * 4)))
}

fn set(c: &mut Call, n: u32, f: u32, to: &[f32]) {
    if to.iter().all(|v| v.is_finite()) {
        with(to, |at| hook::call_fast(c.cpu, f, rd(GROUND), 0, &[n, at]));
    }
}

fn set_place<const I: usize>(c: &mut Call) -> u64 {
    if let Some((i, n)) = first(c) {
        let mut to: [f32; 3] = of(i + PLACE);
        [to[I]] = reals(c, 1);
        set(c, n, SET_PLACE, &to);
    }
    0
}

fn place(c: &mut Call) -> u64 {
    let Some((i, _)) = first(c) else { return 0 };
    c.cpu.call(N_LOCATION, &[i + PLACE, i + PLACE + 4]) as u64
}

/// (At the height 0, as its.)
fn set_place_by(c: &mut Call) -> u64 {
    if let (Some((_, n)), Some([x, y])) = (first(c), location(c, 1)) {
        set(c, n, SET_PLACE, &[x, y, 0.0]);
    }
    0
}

fn seen<const I: usize>(c: &mut Call) -> u64 {
    let Some((i, _)) = first(c) else { return 0 };
    unit_ways::seen_at(c.cpu, of(i + PLACE)).map_or(0, |(at, _)| at[I].to_bits() as u64)
}

/// Its origin at the middle of a side that's changed.
fn size(c: &mut Call, n: u32, was: [f32; 2], origin: [f32; 2], to: [f32; 2]) {
    if !to.iter().all(|v| *v > 0.0 && *v <= LONGEST) {
        return;
    }
    let middle: [f32; 2] = std::array::from_fn(|k| if to[k] == was[k] { origin[k] } else { to[k] / 2.0 });
    set(c, n, SET_ORIGIN, &middle);
    set(c, n, SET_SIZE, &to);
}

fn set_side<const I: usize>(c: &mut Call) -> u64 {
    if let Some((i, n)) = first(c) {
        let was: [f32; 2] = of(i + SIZE);
        let mut to = was;
        [to[I]] = reals(c, 1);
        size(c, n, was, of(i + ORIGIN), to);
    }
    0
}

/// Both sides, its origin at its middle.
fn set_size<const N: usize>(c: &mut Call) -> u64 {
    if let Some((_, n)) = first(c) {
        let to: [f32; N] = reals(c, 1);
        size(c, n, [0.0; 2], [0.0; 2], [to[0], to[N - 1]]);
    }
    0
}

fn set_origin_of<const I: usize>(c: &mut Call) -> u64 {
    if let Some((i, n)) = first(c) {
        let mut to: [f32; 2] = of(i + ORIGIN);
        [to[I]] = reals(c, 1);
        set(c, n, SET_ORIGIN, &to);
    }
    0
}

fn set_origin<const N: usize>(c: &mut Call) -> u64 {
    if let Some((_, n)) = first(c) {
        let to: [f32; N] = reals(c, 1);
        set(c, n, SET_ORIGIN, &[to[0], to[N - 1]]);
    }
    0
}

/// The path its texture was asked for by.
fn path_of(texture: u32) -> Option<Vec<u8>> {
    let all = rd(GROUND) + TEXTURES;
    let mask = rd(all + MASK);
    if mask == u32::MAX {
        return None;
    }
    (0..=mask).find_map(|k| {
        let chain = rd(all + CHAINS) + k * 12;
        let mut e = rd(chain + 8);
        while e as i32 > 0 {
            if rd(e + TEXTURE) == texture {
                return Some(unsafe { mem::read_bytes(rd(e + PATH)) });
            }
            e = rd(e + rd(chain) + 4);
        }
        None
    })
}

fn texture(c: &mut Call) -> u64 {
    let s = first(c).and_then(|(i, _)| path_of(rd(i + ITS_TEXTURE))).unwrap_or_default();
    give_string(c.cpu, s)
}

/// A path is at most the game's (260 characters, a folder before it too).
fn path(cpu: &mut dyn Cpu, id: u32) -> Option<Vec<u8>> {
    Some(bytes(cpu, id)).filter(|s| !s.is_empty() && s.len() < 200)
}

/// One there's no file of leaves the picture as it is.
fn set_texture(c: &mut Call) -> u64 {
    let s = c.arg(1);
    if let (Some((_, n)), Some(s)) = (first(c), path(c.cpu, s)) {
        let s = guest_cstr(s);
        hook::call_fast(c.cpu, SET_TEXTURE, rd(GROUND), 0, &[n, s]);
        heap::free(s);
    }
    0
}

/// The game's own, its origin in its middle.
fn create(c: &mut Call) -> u64 {
    let file = c.arg(0);
    let [w, h, x, y, z]: [f32; 5] = reals(c, 1);
    let kind = c.arg(6);
    let fits = [w, h].iter().all(|v| *v > 0.0 && *v <= LONGEST) && [x, y, z].iter().all(|v| v.is_finite());
    if !fits || path(c.cpu, file).is_none() {
        return u32::MAX as u64;
    }
    with(&[w, h, 0.0, x, y, z, w / 2.0, h / 2.0, 0.0], |at| {
        let mut args = [file, 0, 0, 0, 0, 0, 0, 0, 0, 0, kind];
        (0..9).for_each(|i| args[1 + i] = at + i as u32 * 4);
        c.cpu.call(N_CREATE, &args) as u64
    })
}

pub const NATIVES: &[Native] = &[
    Native { name: "CreateImageSimple", signature: "(SRRRRRI)Himage;", handler: create },
    Native { name: "GetImageType", signature: "(Himage;)I", handler: word::<0> },
    Native { name: "GetImageX", signature: "(Himage;)R", handler: word::<PLACE> },
    Native { name: "SetImageX", signature: "(Himage;R)V", handler: set_place::<0> },
    Native { name: "GetImageY", signature: "(Himage;)R", handler: word::<{ PLACE + 4 }> },
    Native { name: "SetImageY", signature: "(Himage;R)V", handler: set_place::<1> },
    Native { name: "GetImageZ", signature: "(Himage;)R", handler: word::<{ PLACE + 8 }> },
    Native { name: "SetImageZ", signature: "(Himage;R)V", handler: set_place::<2> },
    Native { name: "GetImagePositionLoc", signature: "(Himage;)Hlocation;", handler: place },
    Native { name: "SetImagePositionLoc", signature: "(Himage;Hlocation;)V", handler: set_place_by },
    Native { name: "GetImageScreenX", signature: "(Himage;)R", handler: seen::<0> },
    Native { name: "GetImageScreenY", signature: "(Himage;)R", handler: seen::<1> },
    Native { name: "GetImageOriginX", signature: "(Himage;)R", handler: word::<ORIGIN> },
    Native { name: "SetImageOriginX", signature: "(Himage;R)V", handler: set_origin_of::<0> },
    Native { name: "GetImageOriginY", signature: "(Himage;)R", handler: word::<{ ORIGIN + 4 }> },
    Native { name: "SetImageOriginY", signature: "(Himage;R)V", handler: set_origin_of::<1> },
    Native { name: "SetImageOrigin", signature: "(Himage;R)V", handler: set_origin::<1> },
    Native { name: "SetImageOriginEx", signature: "(Himage;RR)V", handler: set_origin::<2> },
    Native { name: "GetImageSizeX", signature: "(Himage;)R", handler: word::<SIZE> },
    Native { name: "SetImageSizeX", signature: "(Himage;R)V", handler: set_side::<0> },
    Native { name: "GetImageSizeY", signature: "(Himage;)R", handler: word::<{ SIZE + 4 }> },
    Native { name: "SetImageSizeY", signature: "(Himage;R)V", handler: set_side::<1> },
    Native { name: "SetImageSize", signature: "(Himage;R)V", handler: set_size::<1> },
    Native { name: "SetImageSizeEx", signature: "(Himage;RR)V", handler: set_size::<2> },
    Native { name: "GetImageColour", signature: "(Himage;)I", handler: word::<COLOUR> },
    Native { name: "IsImageRenderAlways", signature: "(Himage;)B", handler: flag::<ALWAYS> },
    Native { name: "IsImageRenderAboveWater", signature: "(Himage;)B", handler: flag::<ABOVE_WATER> },
    Native { name: "IsImageVisible", signature: "(Himage;)B", handler: flag::<SHOWN> },
    Native { name: "GetImageConstantHeight", signature: "(Himage;)R", handler: word::<HEIGHT> },
    Native { name: "GetImageTexture", signature: "(Himage;)S", handler: texture },
    Native { name: "SetImageTexture", signature: "(Himage;S)V", handler: set_texture },
];
