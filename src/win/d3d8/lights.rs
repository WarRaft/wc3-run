//! All the world's point lights for the pixel, not D3D8's 8 a draw.
//!
//! The game keeps every light of its models in a list, and for each piece
//! of the ground and each model sets the 8 strongest at the middle of a
//! cell 1024 a side (`Lights_Near`, +0x7b5f20), the sun among them: where
//! more are near, some go dark, and the choice changes at the cells'
//! edges. Here the list is read once a batch and put in a grid of smaller
//! cells around the camera; the pixel adds the lights of its
//! cell. Only the picture: nothing of the game's is changed.

use super::*;
use std::sync::Mutex;
use std::sync::atomic::AtomicU64;

/// The game's list: how many, and the pointers.
const COUNT: u32 = 0x6FAD_BF58;
const LIST: u32 = 0x6FAD_BF5C;

/// A cell's side; cells a side of the grid; the most lights a cell has,
/// and all of them have.
const CELL: f32 = 256.0;
const SIDE: usize = 64;
const A_CELL: usize = 64;
/// The near lights' cells: a quarter of those, half the lights.
const NEAR_SIDE: usize = 2 * SIDE;
const A_NEAR: usize = A_CELL / 2;
const MOST: usize = 255;
/// The cells' texture (RGBA32Uint): a row of cells a row, 4 texels each, a
/// light's number a byte, 255 none: all that reach it; then the
/// near cells' rows, 2 texels each: those within `NEAR` of it.
pub const WIDTH: u32 = (4 * SIDE) as u32;
pub const HEIGHT: u32 = (SIDE + NEAR_SIDE) as u32;
/// The lights' uniforms: the grid's corner and the falloff; the places and
/// reaches; the diffuse colours (.w: 1 if it has an ambient one); the
/// ambient.
pub const SIZE: u64 = 16 * (1 + 3 * MOST as u64);

/// How far a light is the pixel's; the rest of it is the vertex's (the
/// shader's `world_lights`: 300).
const NEAR: f32 = 300.0;

/// A lamp farther than this from what the camera looks at has no shadows.
const LAMPS_WITHIN: f32 = 3000.0;

/// A light below this (of 1) isn't seen: how far it reaches.
const FAINT: f32 = 2.0 / 255.0;

/// The lamps that cast shadows where there's no sun: the nearest to what
/// the camera looks at, the farthest of them fading out (no jump as
/// another takes its place).
pub const LAMPS: usize = 8;

/// A lamp with shadows: its place, its reach. The first of the lights'
/// uniforms, their ambient's .w how much of the shadow (above 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: [f32; 3],
    pub reach: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Light {
    at: [f32; 3],
    diffuse: [f32; 3],
    ambient: [f32; 3],
}

impl Light {
    fn strength(&self) -> f32 {
        (0..3).map(|k| self.diffuse[k] + self.ambient[k]).fold(0.0, f32::max)
    }

    /// How far it's seen, its strength over 1 + a d + b d² (a `falloff`).
    fn reach(&self, [a, b]: [f32; 2]) -> f32 {
        let c = 1.0 - self.strength() / FAINT;
        if c >= 0.0 {
            0.0
        } else if b > 0.0 {
            ((a * a - 4.0 * b * c).sqrt() - a) / (2.0 * b)
        } else if a > 0.0 {
            -c / a
        } else {
            10000.0
        }
    }
}

struct State {
    /// To be read again: a new batch.
    stale: bool,
    lights: Vec<Light>,
    /// The batch's, not yet taken.
    around: Option<Around>,
}

/// What a batch's cells are made of, by the render thread (`texels`): 4% of
/// a busy frame, the game's thread's before.
pub struct Around {
    lights: Vec<Light>,
    eye: [f32; 2],
    falloff: [f32; 2],
    lamps: Option<[f32; 3]>,
}

impl Around {
    pub fn texels(&self) -> Texels {
        texels(&self.lights, self.eye, self.falloff, self.lamps)
    }
}

/// The cells, the lights, the lamps with shadows.
pub type Texels = (Vec<u8>, Vec<u8>, Vec<Lamp>);

static STATE: Mutex<State> = Mutex::new(State { stale: true, lights: Vec::new(), around: None });

/// The lights of the game's list that are on: the suns (`at` where they
/// shine) or the points.
fn listed(sun: bool) -> impl Iterator<Item = Light> {
    let word = |a: u32| unsafe { mem::read_u32(a) };
    let f = move |a: u32| f32::from_bits(word(a));
    let (n, list) = (word(COUNT), word(LIST));
    let n = if list == 0 || n > 0x10000 { 0 } else { n };
    // A light: on, kind (0 the sun's), place, ambient and own colours
    // (ARGB), their strengths.
    let color = |c: u32, k: f32| [16, 8, 0].map(|s| (c >> s & 255) as f32 * k / 255.0);
    (0..n)
        .map(move |i| word(list + 4 * i))
        .filter(move |&l| l != 0 && word(l) != 0 && (word(l + 4) == 0) == sun)
        .map(move |l| Light { at: [f(l + 8), f(l + 12), f(l + 16)], ambient: color(word(l + 0x14), f(l + 0x1C)), diffuse: color(word(l + 0x18), f(l + 0x20)) })
}

/// The sun, as a D3DLIGHT8, for a draw whose lights set left it out.
pub fn sun() -> Option<[u32; 26]> {
    let l = listed(true).next()?;
    let mut raw = [0; 26];
    raw[0] = 3;
    for k in 0..3 {
        raw[1 + k] = l.diffuse[k].to_bits();
        raw[9 + k] = l.ambient[k].to_bits();
        raw[16 + k] = l.at[k].to_bits();
    }
    Some(raw)
}

/// The game's point lights that are on.
fn read() -> Vec<Light> {
    listed(false)
        .filter(|l| l.at.iter().chain(&l.ambient).chain(&l.diffuse).all(|x| x.is_finite()) && l.strength() > FAINT)
        .collect()
}

/// A grid's cells, `most` bytes each: the numbers of the lights that reach
/// it, the strongest at its middle if they're more.
fn grid(lights: &[&Light], reaches: &[f32], at: &impl Fn(&Light, f32, f32) -> f32, corner: [f32; 2], size: f32, side: usize, most: usize) -> Vec<u8> {
    // The numbers first, as many as a cell has; the cells with more apart.
    let mut out = vec![255u8; side * side * most];
    let mut full = vec![0u8; side * side];
    let mut over: std::collections::HashMap<usize, Vec<u8>> = std::collections::HashMap::new();
    for (i, (l, &r)) in lights.iter().zip(reaches).enumerate() {
        let cell = |x: f32, k: usize| ((x - corner[k]) / size).floor().clamp(-1.0, side as f32) as i32;
        // How far the light is from a row or a column (squared).
        let away = |c: i32, k: usize| {
            let lo = corner[k] + c as f32 * size;
            let d = l.at[k] - l.at[k].clamp(lo, lo + size);
            d * d
        };
        for y in cell(l.at[1] - r, 1).max(0)..=cell(l.at[1] + r, 1).min(side as i32 - 1) {
            let dy = away(y, 1);
            for x in cell(l.at[0] - r, 0).max(0)..=cell(l.at[0] + r, 0).min(side as i32 - 1) {
                // The cell's nearest point to the light within its reach.
                if away(x, 0) + dy < r * r {
                    let c = y as usize * side + x as usize;
                    let n = full[c] as usize;
                    if n < most {
                        out[c * most + n] = i as u8;
                        full[c] += 1;
                    } else {
                        over.entry(c).or_insert_with(|| out[c * most..(c + 1) * most].to_vec()).push(i as u8);
                    }
                }
            }
        }
    }
    for (c, mut list) in over {
        let [x, y] = [c % side, c / side].map(|c| (c as f32 + 0.5) * size);
        let score = |i: u8| at(lights[i as usize], corner[0] + x, corner[1] + y);
        list.sort_by(|&a, &b| score(b).total_cmp(&score(a)));
        out[c * most..(c + 1) * most].copy_from_slice(&list[..most]);
    }
    out
}

/// The texture of the lights around `eye`, the ones that count most there
/// if they're too many.
/// (`lamps`: the point the nearest ones to have shadows, if they do.)
fn texels(lights: &[Light], eye: [f32; 2], falloff: [f32; 2], lamps: Option<[f32; 3]>) -> Texels {
    let at = |l: &Light, x: f32, y: f32| {
        let d2 = (l.at[0] - x).powi(2) + (l.at[1] - y).powi(2);
        l.strength() / (1.0 + falloff[0] * d2.sqrt() + falloff[1] * d2)
    };
    let mut near: Vec<&Light> = lights.iter().collect();
    if near.len() > MOST {
        near.sort_by(|a, b| at(b, eye[0], eye[1]).total_cmp(&at(a, eye[0], eye[1])));
        near.truncate(MOST);
    }
    let mut shares = Vec::new();
    if let Some(c) = lamps {
        let away = |l: &Light| (0..3).map(|k| (l.at[k] - c[k]).powi(2)).sum::<f32>().sqrt();
        near.sort_by(|a, b| away(a).total_cmp(&away(b)));
        // Gone where the first without them begins, whole a quarter nearer.
        let end = near.get(LAMPS).map_or(f32::MAX, |l| away(l)).min(LAMPS_WITHIN);
        shares = near.iter().take(LAMPS).map(|l| ((end - away(l)) / (0.25 * end)).clamp(0.0, 1.0)).take_while(|&s| s > 0.0).collect();
    }
    let corner = eye.map(|x| ((x / CELL).floor() - (SIDE / 2) as f32) * CELL);
    let mut list = vec![0u8; SIZE as usize];
    let mut put = |at: usize, v: [f32; 4]| {
        for (k, v) in v.iter().enumerate() {
            list[16 * at + 4 * k..16 * at + 4 * k + 4].copy_from_slice(&v.to_le_bytes());
        }
    };
    put(0, [corner[0], corner[1], falloff[0], falloff[1]]);
    let mut reaches = Vec::with_capacity(near.len());
    for (i, l) in near.iter().enumerate() {
        let r = l.reach(falloff);
        put(1 + i, [l.at[0], l.at[1], l.at[2], r]);
        put(1 + MOST + i, [l.diffuse[0], l.diffuse[1], l.diffuse[2], if l.ambient == [0.0; 3] { 0.0 } else { 1.0 }]);
        put(1 + 2 * MOST + i, [l.ambient[0], l.ambient[1], l.ambient[2], shares.get(i).copied().unwrap_or(0.0)]);
        reaches.push(r);
    }
    let mut out = grid(&near, &reaches, &at, corner, CELL, SIDE, A_CELL);
    let close: Vec<f32> = reaches.iter().map(|r| r.min(NEAR)).collect();
    out.extend(grid(&near, &close, &at, corner, CELL / 2.0, NEAR_SIDE, A_NEAR));
    let lamps = near.iter().zip(&reaches).take(shares.len()).map(|(l, &reach)| Lamp { at: l.at, reach }).collect();
    (out, list, lamps)
}

/// Whether lamps cast shadows, as last seen (a batch's first casters come
/// before its lights are read).
static LAMPS_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn lamps_on() -> bool {
    LAMPS_ON.load(Ordering::Relaxed)
}

/// Where the camera looks: its ray at the height of the lights around.
fn looked_at(lights: &[Light], eye: [f32; 3], ahead: [f32; 3]) -> [f32; 3] {
    let around = |l: &&Light| (l.at[0] - eye[0]).hypot(l.at[1] - eye[1]) < 4000.0;
    let (n, sum) = lights.iter().filter(around).fold((0.0, 0.0), |(n, z), l| (n + 1.0, z + l.at[2]));
    let z = if n > 0.0 { sum / n } else { 0.0 };
    let t = if ahead[2] < -0.05 { ((z - eye[2]) / ahead[2]).clamp(0.0, 4000.0) } else { 1000.0 };
    std::array::from_fn(|k| eye[k] + t * ahead[k])
}

/// Whether the point lights set for a draw (their places) are the world's
/// list's: then all of the list's light it. The first of a batch reads the
/// list and makes the texture. `ahead`: the camera's way; `shadows`: the
/// lamps have them where no sun shines.
pub fn worlds(set: impl Iterator<Item = [f32; 3]>, eye: [f32; 3], ahead: [f32; 3], falloff: [f32; 2], shadows: bool) -> bool {
    let mut s = STATE.lock().unwrap();
    if std::mem::replace(&mut s.stale, false) {
        s.lights = read();
        let lamps = (shadows && !listed(true).any(|l| l.strength() > FAINT)).then(|| looked_at(&s.lights, eye, ahead));
        for l in s.lights.iter().filter(|_| log::log_enabled!(log::Level::Trace)) {
            log::trace!("a light at {:?}: diffuse {:?}, ambient {:?}", l.at, l.diffuse, l.ambient);
        }
        let within = |c: [f32; 3]| s.lights.iter().any(|l| (0..3).map(|k| (l.at[k] - c[k]).powi(2)).sum::<f32>() < LAMPS_WITHIN * LAMPS_WITHIN);
        LAMPS_ON.store(lamps.is_some_and(within), Ordering::Relaxed);
        s.around = Some(Around { lights: s.lights.clone(), eye: [eye[0], eye[1]], falloff, lamps });
        static SAID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        if SAID.fetch_max(s.lights.len(), Ordering::Relaxed) < s.lights.len() {
            log::debug!("lights: {} in the world", s.lights.len());
        }
    }
    let mut set = set.peekable();
    set.peek().is_some() && set.all(|p| s.lights.iter().any(|l| l.at == p))
}

/// The batches handed over: another, the list read again.
static BATCH: AtomicU64 = AtomicU64::new(0);

pub fn batch() -> u64 {
    BATCH.load(Ordering::Relaxed)
}

/// The batch's lights, if it has them; the next batch reads the list anew.
pub fn take() -> Option<Around> {
    let mut s = STATE.lock().unwrap();
    s.stale = true;
    BATCH.fetch_add(1, Ordering::Relaxed);
    s.around.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(x: f32, y: f32, s: f32) -> Light {
        Light { at: [x, y, 100.0], diffuse: [s, 0.0, 0.0], ambient: [0.0; 3] }
    }

    fn cell(t: &[u8], x: usize, y: usize) -> Vec<u8> {
        let o = (y * SIDE + x) * A_CELL;
        t[o..o + A_CELL].iter().copied().take_while(|&i| i != 255).collect()
    }

    fn close(t: &[u8], x: usize, y: usize) -> Vec<u8> {
        let o = SIDE * SIDE * A_CELL + (y * NEAR_SIDE + x) * A_NEAR;
        t[o..o + A_NEAR].iter().copied().take_while(|&i| i != 255).collect()
    }

    #[test]
    fn reach_is_where_its_faint() {
        let r = light(0.0, 0.0, 1.0).reach([0.0, 0.0005]);
        assert!((1.0 / (1.0 + 0.0005 * r * r) - FAINT).abs() < 1e-5);
        assert_eq!(light(0.0, 0.0, 0.001).reach([0.0, 0.0005]), 0.0);
    }

    #[test]
    fn a_cell_has_the_lights_that_reach_it() {
        let (t, _, lamps) = texels(&[light(10.0, 10.0, 1.0), light(3000.0, 10.0, 1.0)], [0.0, 0.0], [0.0, 0.0005], None);
        assert!(lamps.is_empty());
        let c = SIDE / 2;
        assert_eq!(cell(&t, c, c), [0]);
        assert_eq!(cell(&t, c + 11, c), [1]);
        assert!(cell(&t, c + 5, c).is_empty());
        assert_eq!(close(&t, 2 * c, 2 * c), [0]);
        assert_eq!(cell(&t, c + 1, c), [0]);
        assert!(close(&t, 2 * c + 3, 2 * c).is_empty());
        assert_eq!(t.len(), (16 * WIDTH * HEIGHT) as usize);
    }

    #[test]
    fn too_many_the_strongest_there() {
        let mut all: Vec<Light> = (0..300).map(|_| light(100.0, 100.0, 0.5)).collect();
        all.push(light(120.0, 100.0, 5.0));
        let (t, _, _) = texels(&all, [0.0, 0.0], [0.0, 0.0005], None);
        let c = cell(&t, SIDE / 2, SIDE / 2);
        assert_eq!((c.len(), c[0]), (A_CELL, 0));
    }

    #[test]
    fn the_nearest_lamps_have_shadows() {
        let share = |t: &[u8], i: usize| f32::from_le_bytes(t[16 * (1 + 2 * MOST + i) + 12..][..4].try_into().unwrap());
        let all: Vec<Light> = (0..12).rev().map(|i| light(100.0 * i as f32, 0.0, 1.0)).collect();
        let (_, l, lamps) = texels(&all, [0.0, 0.0], [0.0, 0.0005], Some([0.0, 0.0, 100.0]));
        assert_eq!(lamps.iter().map(|l| l.at[0]).collect::<Vec<_>>(), [0.0, 100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0]);
        assert_eq!((share(&l, 0), share(&l, 6), share(&l, 7), share(&l, 8)), (1.0, 1.0, 0.5, 0.0));
        // Few: all of them, whole.
        assert_eq!(texels(&all[9..], [0.0, 0.0], [0.0, 0.0005], Some([0.0, 0.0, 100.0])).2.len(), 3);
    }

    #[test]
    fn the_camera_looks_at_the_lights_height() {
        let c = looked_at(&[light(0.0, 0.0, 1.0)], [0.0, -1000.0, 1100.0], [0.0, 0.7071, -0.7071]);
        assert!((c[1]).abs() < 1.0 && (c[2] - 100.0).abs() < 1.0, "{c:?}");
    }

    /// The cells as they're meant: each asked every light.
    #[test]
    fn every_cell_has_the_ones_within() {
        let mut seed = 7u32;
        let mut next = |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) % n
        };
        for most in [2, 8, 64] {
            let all: Vec<Light> = (0..60).map(|_| light(next(6000) as f32 - 3000.0, next(6000) as f32 - 3000.0, 1.0 + next(100) as f32)).collect();
            let refs: Vec<&Light> = all.iter().collect();
            let reaches: Vec<f32> = all.iter().map(|_| next(1500) as f32).collect();
            let at = |l: &Light, x: f32, y: f32| l.strength() / (1.0 + (l.at[0] - x).hypot(l.at[1] - y));
            let (corner, size, side) = ([-2048.0, -2048.0], 256.0, 16);
            let got = grid(&refs, &reaches, &at, corner, size, side, most);
            for c in 0..side * side {
                let lo = [corner[0] + (c % side) as f32 * size, corner[1] + (c / side) as f32 * size];
                let mut want: Vec<u8> = (0..all.len())
                    .filter(|&i| {
                        let d = [0, 1].map(|k| all[i].at[k] - all[i].at[k].clamp(lo[k], lo[k] + size));
                        d[0] * d[0] + d[1] * d[1] < reaches[i] * reaches[i]
                    })
                    .map(|i| i as u8)
                    .collect();
                if want.len() > most {
                    let score = |i: u8| at(&all[i as usize], lo[0] + size / 2.0, lo[1] + size / 2.0);
                    want.sort_by(|&a, &b| score(b).total_cmp(&score(a)));
                }
                want.resize(most, 255);
                assert_eq!(got[c * most..(c + 1) * most], want[..], "cell {c}");
            }
        }
    }
}
