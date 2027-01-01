//! UjAPI's natives of a lightning (docs/ujapi.md): its ends, its colour,
//! what its type has in `Splats\LightningData.slk` (how long its parts are,
//! how wide, how it shakes, its texture), each lightning's own.
//!
//! A lightning is a number of the engine's list of them and no agent: no one
//! saves it, and a game loaded has none, though the script keeps its number
//! (the game's own natives then read past the list). So the script's are
//! kept here, and made again at their numbers.

use super::{features::Native, frames, inspector, unit_ways, war3images};
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use jass_vm::vm::saved;

/// The engine's list (0 till the first): how many, where; those gone, the
/// last first to be had again: how many, where.
const ALL: u32 = 0x6FAA_E7BC;
const COUNT: u32 = 4;
const LIST: u32 = 8;
const GONE: u32 = 0x8000_0000;
const FREE: u32 = 0x14;
const FREE_LIST: u32 = 0x18;

/// One added (fastcall: where its source is, where its target is; its type's
/// name): its number; ended (fastcall); given a texture, whose
/// reference it takes (thiscall).
const ADD: u32 = 0x6F01_D8A0;
const END: u32 = 0x6F00_E120;
const DRESS: u32 = 0x6F4D_9D20;

/// A lightning's: its ends, a part's length, half its width and the rest of
/// its type's; that its parts are to be made anew; what moves it (a spell's).
const SOURCE: u32 = 0;
const TARGET: u32 = 0xC;
const LENGTH: u32 = 0x18;
const WIDTH: u32 = 0x1C;
const COLOUR: u32 = 0x38;
const NOISE: u32 = 0x3C;
const COORDINATES: u32 = 0x40;
const DURATION: u32 = 0x44;
const CHANGED: u32 = 0x48;
const TEXTURE: u32 = 0x80;
const MOVED_BY: u32 = 0x84;
/// A part is no shorter: of none there's no end to them.
const SHORTEST: f32 = 1.0;
/// More isn't made of a save.
const MOST: u32 = 0x1_0000;

fn rd(at: u32) -> u32 {
    unsafe { mem::read_u32(at) }
}

fn wr(at: u32, v: u32) {
    unsafe { mem::write_u32(at, v) }
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

/// The lightning of a number of the script's (0 none).
fn of(number: u32) -> Option<u32> {
    let all = rd(ALL);
    let i = number.checked_sub(1)?;
    (all != 0 && i < rd(all + COUNT)).then(|| rd(rd(all + LIST) + 4 * i)).filter(|l| *l != 0 && l & GONE == 0)
}

fn its(c: &mut Call) -> Option<u32> {
    of(c.arg(0))
}

fn place(l: u32, end: u32) -> [f32; 3] {
    [0, 4, 8].map(|i| real(l + end + i))
}

// The natives.

fn get<const AT: u32>(c: &mut Call) -> u64 {
    its(c).map_or(0, |l| rd(l + AT)) as u64
}

fn set<const AT: u32>(c: &mut Call) -> u64 {
    if let (Some(l), Some(v)) = (its(c), war3images::number(c, 1)) {
        wr(l + AT, if AT == LENGTH { v.max(SHORTEST) } else { v }.to_bits());
        wr(l + CHANGED, 1);
    }
    0
}

fn place_of<const END: u32>(c: &mut Call) -> u64 {
    its(c).map_or(0, |l| super::sprites::location(c.cpu, place(l, END)))
}

/// Its height stays.
fn set_place<const END: u32>(c: &mut Call) -> u64 {
    if let (Some(l), Some(at)) = (its(c), war3images::location(c, 1)) {
        at.iter().zip([0, 4]).for_each(|(v, i)| wr(l + END + i, v.to_bits()));
        wr(l + CHANGED, 1);
    }
    0
}

/// Where its middle is on this player's screen. (UjAPI means it and takes
/// half of the way between its ends for a place.)
fn on_screen<const SIDE: u32>(c: &mut Call) -> u64 {
    its(c).map_or(0, |l| {
        let (a, b) = (place(l, SOURCE), place(l, TARGET));
        unit_ways::point_on_screen(c.cpu, std::array::from_fn(|i| (a[i] + b[i]) / 2.0), SIDE)
    })
}

/// White for none.
fn colour(c: &mut Call) -> u64 {
    its(c).map_or(u32::MAX, |l| rd(l + COLOUR)) as u64
}

fn part<const SHIFT: u32>(c: &mut Call) -> u64 {
    colour(c) >> SHIFT & 0xFF
}

/// (Of a part over 255 its last byte, as UjAPI.)
fn set_colour(c: &mut Call) -> u64 {
    let [r, g, b, a] = [1, 2, 3, 4].map(|n| c.arg(n) & 0xFF);
    its(c).is_some_and(|l| {
        wr(l + COLOUR, a << 24 | r << 16 | g << 8 | b);
        true
    }) as u64
}

fn texture_of(l: u32) -> String {
    Some(rd(l + TEXTURE)).filter(|t| *t != 0).and_then(inspector::texture).unwrap_or_default()
}

fn texture(c: &mut Call) -> u64 {
    let file = its(c).map_or(String::new(), texture_of);
    frames::give_string(c.cpu, file)
}

fn dress(cpu: &mut dyn Cpu, l: u32, file: &str) {
    match inspector::load_texture(cpu, file) {
        Ok(t) => drop(hook::call_fast(cpu, DRESS, l, 0, &[t])),
        Err(e) => log::warn!("lightnings: {e}"),
    }
}

fn set_texture(c: &mut Call) -> u64 {
    let file = c.arg(1);
    let file = frames::text(c.cpu, file);
    if let Some(l) = its(c).filter(|_| !file.is_empty()) {
        dress(c.cpu, l, &file);
    }
    0
}

// The save.

/// A lightning's words that are kept.
const KEPT: [u32; 12] = [0, 4, 8, 0xC, 0x10, 0x14, LENGTH, WIDTH, COLOUR, NOISE, COORDINATES, DURATION];

/// The script's: a spell's are moved by it, and made again by it or never.
pub fn save(w: &mut Vec<u8>) {
    let all = rd(ALL);
    let count = if all == 0 { 0 } else { rd(all + COUNT) };
    let its: Vec<(u32, u32)> = (1..=count).filter_map(|n| of(n).filter(|l| rd(l + MOVED_BY) == 0).map(|l| (n, l))).collect();
    // The numbers to be had again, in their order; a spell's last.
    let free: Vec<u32> = (0..if all == 0 { 0 } else { rd(all + FREE) }).map(|i| rd(rd(all + FREE_LIST) + 4 * i) + 1).collect();
    let spells: Vec<u32> = (1..=count).filter(|n| !free.contains(n) && !its.iter().any(|(i, _)| i == n)).collect();
    saved::u32(w, count);
    saved::u32(w, its.len() as u32);
    for (n, l) in its {
        saved::u32(w, n);
        KEPT.iter().for_each(|at| saved::u32(w, rd(l + at)));
        saved::bytes(w, texture_of(l).as_bytes());
    }
    saved::u32(w, (free.len() + spells.len()) as u32);
    free.into_iter().chain(spells).for_each(|n| saved::u32(w, n));
}

/// A name of any type: what's of it is written over.
const TYPE: &str = "CLPB";

fn add(cpu: &mut dyn Cpu) -> Option<u32> {
    let (name, ends) = (frames::guest_cstr(TYPE), crate::win::heap::alloc(24));
    (0..6).for_each(|i| wr(ends + 4 * i, 0));
    let i = hook::call_fast(cpu, ADD, ends, ends + 12, &[name]);
    crate::win::heap::free(ends);
    crate::win::heap::free(name);
    (i != u32::MAX).then(|| i + 1)
}

/// The script's made again at the numbers they had, once the game's own
/// state is there.
pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    let count = r.u32()?;
    let mut its = Vec::new();
    for _ in 0..r.u32()? {
        let n = r.u32()?;
        let mut words = [0; KEPT.len()];
        for w in &mut words {
            *w = r.u32()?;
        }
        its.push((n, words, String::from_utf8_lossy(r.bytes()?).into_owned()));
    }
    let free = (0..r.u32()?).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
    if count > MOST {
        return Err(format!("{count} lightnings"));
    }
    let mut made = Vec::new();
    for _ in 0..count {
        match add(cpu) {
            Some(n) => made.push(n),
            None => break,
        }
        if made.last() == Some(&count) {
            break;
        }
    }
    for (n, words, file) in &its {
        let Some(l) = of(*n).filter(|_| made.contains(n)) else {
            log::warn!("lightnings: the save's {n} is a spell's now");
            continue;
        };
        KEPT.iter().zip(words).for_each(|(at, v)| wr(l + at, *v));
        wr(l + CHANGED, 1);
        if !file.is_empty() && texture_of(l) != *file {
            dress(cpu, l, file);
        }
    }
    let kept = |n: &u32| its.iter().any(|i| i.0 == *n);
    let rest: Vec<u32> = made.iter().copied().filter(|n| !free.contains(n) && !kept(n)).collect();
    for n in rest.into_iter().chain(free.into_iter().filter(|n| made.contains(n))) {
        hook::call_fast(cpu, END, n - 1, 0, &[]);
    }
    Ok(())
}

macro_rules! natives {
    ($($name:literal $signature:literal $f:expr;)+) => { &[$(Native { name: $name, signature: $signature, handler: $f }),+] };
}

pub const NATIVES: &[Native] = natives! {
    "GetLightningSourceX" "(Hlightning;)R" get::<SOURCE>;
    "SetLightningSourceX" "(Hlightning;R)V" set::<SOURCE>;
    "GetLightningSourceY" "(Hlightning;)R" get::<{ SOURCE + 4 }>;
    "SetLightningSourceY" "(Hlightning;R)V" set::<{ SOURCE + 4 }>;
    "GetLightningSourceZ" "(Hlightning;)R" get::<{ SOURCE + 8 }>;
    "SetLightningSourceZ" "(Hlightning;R)V" set::<{ SOURCE + 8 }>;
    "GetLightningSourcePositionLoc" "(Hlightning;)Hlocation;" place_of::<SOURCE>;
    "SetLightningSourcePositionLoc" "(Hlightning;Hlocation;)V" set_place::<SOURCE>;
    "GetLightningTargetX" "(Hlightning;)R" get::<TARGET>;
    "SetLightningTargetX" "(Hlightning;R)V" set::<TARGET>;
    "GetLightningTargetY" "(Hlightning;)R" get::<{ TARGET + 4 }>;
    "SetLightningTargetY" "(Hlightning;R)V" set::<{ TARGET + 4 }>;
    "GetLightningTargetZ" "(Hlightning;)R" get::<{ TARGET + 8 }>;
    "SetLightningTargetZ" "(Hlightning;R)V" set::<{ TARGET + 8 }>;
    "GetLightningTargetPositionLoc" "(Hlightning;)Hlocation;" place_of::<TARGET>;
    "SetLightningTargetPositionLoc" "(Hlightning;Hlocation;)V" set_place::<TARGET>;
    "GetLightningScreenX" "(Hlightning;)R" on_screen::<0>;
    "GetLightningScreenY" "(Hlightning;)R" on_screen::<1>;
    "GetLightningColour" "(Hlightning;)I" colour;
    "GetLightningColourA" "(Hlightning;)I" part::<24>;
    "GetLightningColourR" "(Hlightning;)I" part::<16>;
    "GetLightningColourG" "(Hlightning;)I" part::<8>;
    "GetLightningColourB" "(Hlightning;)I" part::<0>;
    "SetLightningColour" "(Hlightning;IIII)B" set_colour;
    "GetLightningLength" "(Hlightning;)R" get::<LENGTH>;
    "SetLightningLength" "(Hlightning;R)V" set::<LENGTH>;
    "GetLightningWidth" "(Hlightning;)R" get::<WIDTH>;
    "SetLightningWidth" "(Hlightning;R)V" set::<WIDTH>;
    "GetLightningNoiseScaling" "(Hlightning;)R" get::<NOISE>;
    "SetLightningNoiseScaling" "(Hlightning;R)V" set::<NOISE>;
    "GetLightningTextureCoordinates" "(Hlightning;)R" get::<COORDINATES>;
    "SetLightningTextureCoordinates" "(Hlightning;R)V" set::<COORDINATES>;
    "GetLightningDuration" "(Hlightning;)R" get::<DURATION>;
    "SetLightningDuration" "(Hlightning;R)V" set::<DURATION>;
    "GetLightningTexture" "(Hlightning;)S" texture;
    "SetLightningTexture" "(Hlightning;S)V" set_texture;
};
