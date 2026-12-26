//! The height of what's walked on that isn't the ground: bridges and
//! platforms, models (Game.dll 1.26a). Each height the game asks for with
//! them (+0x0126f0: the ground's, then the models') goes down a vertical
//! segment through every one of the map's (+0x6faae79c: one list, no
//! grid): +0x0116e0 tries each model's sphere (+0x4d2d70, +0x50bfc0), then
//! its triangles (+0x50b790, `triangles`). A melee map has a few; a dungeon whose
//! floors are such models (Diablo III beta) hundreds, each tried for every
//! height: 40% of its frame.
//!
//! So the list's walk is ours: the sphere's test here, the triangles only
//! for a model the segment meets. The answer is the game's: the
//! sphere is the one the game itself takes (its sequence's, else the
//! model's), not `view`'s wider one, which the walk got before.
//!
//! The game takes each model's "placed" mark off once a frame (+0x0116a0),
//! so the first height of a frame placed them all anew (their animation's
//! step of 0 ms, their bones: 6 us each, 1 ms a frame there), those out of
//! sight too. Where the sphere will be is known without it (`will_be`):
//! one the segment is far from is left unplaced, as on a map where nothing
//! asks; what draws or asks of it places it, as ever.

use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// `thiscall`: the list (+4 how many, +8 the entries, 0x2c bytes each, an
/// object first); the segment's two ends, where the nearest's part of it
/// goes (0: not asked); pops 12. 1 when a model is met.
const WALK: u32 = 0x6F01_16E0;
const WALK_STARTS: [u8; 9] = [0x83, 0xEC, 0x08, 0xD9, 0x05, 0x9C, 0xFA, 0xA4, 0x6F];
/// The least before any is met.
const FARTHEST: u32 = 0x6FA4_FA9C;
/// The sprite's test as the game has it (`thiscall`, EDX the first end;
/// the second, 0, where the part goes; pops 12).
const SPRITE_MEETS: u32 = 0x6F4D_2D70;
/// A class of sprites: its table; where it has its scale (its virtual
/// +0x44 only reads it), its turn (3 by 3), its place.
struct Class {
    table: u32,
    scale: u32,
    turn: u32,
    place: u32,
}
const CLASSES: [Class; 2] =
    [Class { table: 0x6F95_4DD4, scale: 0x94, turn: 0x64, place: 0x88 }, Class { table: 0x6F95_4E6C, scale: 0xE8, turn: 0x108, place: 0xC0 }];
/// A sprite's marks (+0x28): placed; not to be animated.
const PLACED: u32 = 0x20_0000;
const STILL: u32 = 0x1_0000;

/// Walks, models tried, models whose triangles were (`WC3RUN_FPS`).
static WALKS: AtomicU64 = AtomicU64::new(0);
static TRIED: AtomicU64 = AtomicU64::new(0);
static MET: AtomicU64 = AtomicU64::new(0);

/// The counts since the last time asked.
pub fn counts() -> [u64; 3] {
    [&WALKS, &TRIED, &MET].map(|a| a.swap(0, Ordering::Relaxed))
}

fn word(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

fn float(a: u32) -> f64 {
    f32::from_bits(word(a)) as f64
}

fn vector(a: u32) -> [f64; 3] {
    [float(a), float(a + 4), float(a + 8)]
}

/// Where the sphere the game takes of a model instance is: its sequence's
/// (the instance +0x98 its animation, playing), else the model's
/// (+0x509260, +0x514840, +0x514820).
fn sphere_of(instance: u32) -> u32 {
    let model = word(instance + 0x9C);
    let animation = word(instance + 0x98);
    if word(model + 0x34) != 0 && animation != 0 {
        let state = word(animation + 0x44);
        let (flags, n) = (word(state + 0xB8), word(state + 0x1C));
        if flags & 0xA != 0 && n > 1 {
            let sequence = word(animation + 0x58) & 0xFF;
            return word(model + 0x38) + 0x28 * sequence + 0x18;
        }
    }
    model + 0x20
}

/// Whether the segment `a`..`b` comes to the sphere (`c`, `r`): false for
/// what isn't a number, as the game's comparison.
fn meets(a: [f64; 3], b: [f64; 3], c: [f64; 3], r: f64) -> bool {
    let d: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
    let v: [f64; 3] = std::array::from_fn(|i| c[i] - a[i]);
    // A height's is upright: what's beside it is as far as that.
    if d[0] == 0.0 && d[1] == 0.0 && v[0] * v[0] + v[1] * v[1] > r * r {
        return false;
    }
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let (along, length) = (dot(d, v), dot(d, d));
    let t = if along < 0.0 {
        0.0
    } else if along > length {
        1.0
    } else {
        along / length
    };
    let off: [f64; 3] = std::array::from_fn(|i| v[i] - t * d[i]);
    dot(off, off) <= r * r
}

/// Where a sprite's sphere will be once it's placed (its middle, how far),
/// from its own turn, place and scale (+0x4d4100, +0x4d4340). None: its
/// placing does more (an animation waiting to start, what follows it).
fn will_be(sprite: u32, instance: u32, class: &Class) -> Option<([f64; 3], f64)> {
    if word(sprite + 0x28) & STILL != 0 || word(sprite + 0x2C) as u16 == 0xFFFE || word(sprite + 0x1C) as i32 > 0 {
        return None;
    }
    let s = sphere_of(instance);
    let (p, scale, m) = (vector(s), float(sprite + class.scale), sprite + class.turn);
    let centre = std::array::from_fn(|k| {
        let k = 4 * k as u32;
        (float(m + k) * p[0] + float(m + 0xC + k) * p[1] + float(m + 0x18 + k) * p[2]) * scale + float(sprite + class.place + k)
    });
    Some((centre, float(s + 12) * scale))
}

fn walk(c: &mut Call) -> u64 {
    let (list, from, to, out) = (c.ecx, c.arg(0), c.arg(1), c.arg(2));
    let (a, b) = (vector(from), vector(to));
    // Where the game's code writes a model's part: below what's in use.
    let part = scratch();
    let mut least = f32::from_bits(word(FARTHEST));
    let mut found = false;
    let (mut i, mut met) = (0, 0);
    while i < word(list + 4) {
        let object = word(word(list + 8) + 0x2C * i);
        i += 1;
        // Hidden, or with no sprite, or its model not there yet.
        let sprite = if word(object + 0x20) & 1 == 0 { word(object + 0x28) } else { 0 };
        if sprite == 0 {
            continue;
        }
        let instance = word(sprite + 0x20);
        if instance == 0 {
            continue;
        }
        let table = word(sprite);
        let class = CLASSES.iter().find(|s| s.table == table);
        let placed = word(sprite + 0x28) & PLACED != 0;
        // Far from it, wherever rounding puts it: not placed for this.
        if !placed
            && let Some((centre, r)) = class.and_then(|k| will_be(sprite, instance, k))
            && r.is_finite()
            && centre.iter().all(|x| x.is_finite())
            && !meets(a, b, centre, r.abs() * 1.001 + 1.0)
        {
            continue;
        }
        let hit = match class {
            // Placed (its matrix is up to date), its scale known how.
            Some(k) if placed => {
                let s = sphere_of(instance);
                let (p, m) = (vector(s), instance + 0x64);
                let centre = std::array::from_fn(|i| {
                    let i = 4 * i as u32;
                    float(m + i) * p[0] + float(m + 0xC + i) * p[1] + float(m + 0x18 + i) * p[2] + float(m + 0x24 + i)
                });
                if !meets(a, b, centre, float(s + 12) * float(sprite + k.scale)) {
                    continue;
                }
                met += 1;
                super::triangles::met(c.cpu, instance, from, to, part)
            }
            _ => {
                met += 1;
                let met = hook::call_fast(c.cpu, SPRITE_MEETS, sprite, from, &[to, 0, part]) != 0;
                met.then(|| f32::from_bits(word(part)))
            }
        };
        if let Some(t) = hit {
            found = true;
            if !(t > least) {
                least = t;
            }
        }
    }
    WALKS.fetch_add(1, Ordering::Relaxed);
    TRIED.fetch_add(i as u64, Ordering::Relaxed);
    MET.fetch_add(met, Ordering::Relaxed);
    if found && out != 0 {
        unsafe { mem::write_u32(out, least.to_bits()) };
    }
    found as u64
}

/// A word of the guest's memory for the part of the segment (a thread's
/// own).
fn scratch() -> u32 {
    thread_local! {
        static AT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    AT.with(|a| {
        if a.get() == 0 {
            a.set(mem::map(0, 0x1000, false).expect("a page"));
        }
        a.get()
    })
}

/// `WC3RUN_PLATFORMS=0`: the game's own walk. `WC3RUN_PLATFORMS=check`:
/// both, what differs logged.
pub fn install(cpu: &mut dyn Cpu) {
    let how = std::env::var("WC3RUN_PLATFORMS").unwrap_or_default();
    if how == "0" {
        return;
    }
    // Its start is a switch's jump by now (a call chain's, `mod.rs`): ours
    // goes over it, what's "original" here is that one.
    let here = unsafe { mem::slice(WALK, WALK_STARTS.len() as u32) };
    if here != WALK_STARTS && !(here[0] == 0xE9 && here[5..] == WALK_STARTS[5..]) {
        log::error!("platforms: Game.dll's {WALK:#x} isn't what's expected");
        return;
    }
    let check = how == "check";
    let original = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let o = original.clone();
    let handler = Arc::new(move |c: &mut Call| if check { checked(c, o.load(Ordering::Relaxed)) } else { walk(c) });
    match hook::switchable(cpu, WALK, 12, handler, true) {
        Ok(s) => original.store(s.original, Ordering::Relaxed),
        Err(e) => log::error!("platforms: {WALK:#x}: {e}"),
    }
}

fn checked(c: &mut Call, original: u32) -> u64 {
    static SEEN: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    let out = c.arg(2);
    let args = [c.arg(0), c.arg(1), out];
    let ours = walk(c);
    let least = if out != 0 { word(out) } else { 0 };
    let game = hook::call_fast(c.cpu, original, c.ecx, c.edx, &args) as u64;
    let theirs = if out != 0 { word(out) } else { 0 };
    let n = SEEN[0].fetch_add(1, Ordering::Relaxed) + 1;
    if game != 0 {
        SEEN[2].fetch_add(1, Ordering::Relaxed);
    }
    if game != ours || game != 0 && least != theirs {
        let k = SEEN[1].fetch_add(1, Ordering::Relaxed);
        if k < 20 {
            log::warn!("platforms: at {:?}: ours {ours} {}, the game's {game} {}", vector(args[0]), f32::from_bits(least), f32::from_bits(theirs));
        }
    }
    if n % 20_000 == 0 {
        log::info!("platforms: {n} walks checked, {} met a model, {} differ", SEEN[2].load(Ordering::Relaxed), SEEN[1].load(Ordering::Relaxed));
    }
    game
}
