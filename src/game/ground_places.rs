//! The ground's height and its water at a place (docs/extensions.md, "The
//! ground and its water"). What a map's logic asks is the same for all
//! players: of the ground as the map has it, no crater or wave counted. Those
//! go by each player's frames, a permanent crater is put into the ground by
//! them too. `GetSurfaceHeightAt` alone is what's seen now.

use super::buffs;
use super::features::Native;
use super::handlelists::reals;
use super::reforged_abilities::rd;
use super::war3images::asked;
use crate::cpu::{Call, Cpu};
use crate::hook;
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The ground: its cells across and up, where its first point is (y, x), the
/// points (from the lower left), whether there's water, its records, how deep
/// is deep.
const GROUND: u32 = 0x6FAA_E790;
const ACROSS: u32 = 0xB4;
const UP: u32 = 0xB8;
const BOTTOM: u32 = 0xC4;
const LEFT: u32 = 0xC8;
const POINTS: u32 = 0xE4;
const HAS_WATER: u32 = 0x30C;
const WATERS: u32 = 0x310;
const DEEP: u32 = 0x31C;
const POINT: u32 = 0x1C;
const CELL: f32 = 128.0;

/// A point's: its height (14 bits, quarters), its water's (the upper 14), its
/// flags.
const HEIGHT: u32 = 0x3FFF;
const WATER: u32 = 4;
const FLAGS: u32 = 0xC;
const WET: u32 = 0x10;
/// A water's: how high it is over what the points say.
const OVER: u32 = 0x108;

/// (thiscall: a point, what of) its height: 3 the ground's with its layers and
/// ramps.
const HEIGHT_OF_POINT: u32 = 0x6F75_2470;
const ITS_OWN: u32 = 3;
/// (fastcall: -1, 0; x, y, whether with platforms) `GetLocationZ`'s.
const HEIGHT_SEEN: u32 = 0x6F24_F3E0;
/// (thiscall: a deformation) it's put into the points for good: the ground at
/// the first's +0x18, its cells at the second's +0x10 (y, x, to y, to x).
const PUT_IN: u32 = 0x6F75_6B30;

/// The heights of points as they were before a deformation was put in them.
static WAS: Mutex<BTreeMap<u32, u32>> = Mutex::new(BTreeMap::new());

fn on_put_in(c: &mut Call, original: u32) -> u64 {
    let (all, one) = (c.ecx, c.arg(0));
    let ground = rd(all + 0x18);
    let [y, x, to_y, to_x] = [0x10, 0x14, 0x18, 0x1C].map(|at| rd(one + at) as i32);
    if rd(one + 8) != 0 {
        let (across, up) = (rd(ground + ACROSS), rd(ground + UP));
        let mut was = WAS.lock().unwrap();
        for j in y.max(0)..=to_y.min(up as i32) {
            for i in x.max(0)..=to_x.min(across as i32) {
                let n = (across + 1) * j as u32 + i as u32;
                was.entry(n).or_insert_with(|| rd(rd(ground + POINTS) + n * POINT) & HEIGHT);
            }
        }
    }
    hook::call_fast(c.cpu, original, all, 0, &[one]) as u64
}

pub fn install(cpu: &mut dyn Cpu) {
    match buffs::before(cpu, PUT_IN, 4, on_put_in) {
        Ok(s) => hook::set_switch(&s, true),
        Err(e) => log::error!("the ground: {e}"),
    }
}

pub fn forget() {
    WAS.lock().unwrap().clear();
}

pub fn save(w: &mut Vec<u8>) {
    let was = WAS.lock().unwrap();
    saved::u32(w, was.len() as u32);
    was.iter().for_each(|(n, h)| [*n, *h].into_iter().for_each(|v| saved::u32(w, v)));
}

pub fn load(r: &mut saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let n = r.u32()?;
        WAS.lock().unwrap().insert(n, r.u32()?);
    }
    Ok(())
}

fn real(at: u32) -> f32 {
    f32::from_bits(rd(at))
}

/// A cell, where in it a place is (0 to 1 both ways).
struct Cell {
    ground: u32,
    /// The numbers of its points: the lower two, the upper two.
    points: [u32; 4],
    part: [f32; 2],
}

/// The place's (the first two arguments), none off the map.
fn cell(c: &mut Call) -> Option<Cell> {
    let ground = rd(GROUND);
    let [x, y] = reals(c, 0);
    if ground == 0 || rd(ground + POINTS) == 0 || !x.is_finite() || !y.is_finite() {
        return None;
    }
    let along = |v: f32, first: u32, cells: u32| {
        let (v, n) = ((v - real(ground + first)) / CELL, rd(ground + cells));
        (n > 0 && v >= 0.0 && v <= n as f32).then(|| (v as u32).min(n - 1)).map(|i| (i, v - i as f32))
    };
    let ((i, across), (j, up)) = (along(x, LEFT, ACROSS)?, along(y, BOTTOM, UP)?);
    let row = rd(ground + ACROSS) + 1;
    let n = row * j + i;
    Some(Cell { ground, points: [n, n + 1, n + row, n + row + 1], part: [across, up] })
}

impl Cell {
    fn point(&self, k: usize) -> u32 {
        rd(self.ground + POINTS) + self.points[k] * POINT
    }

    /// As the map has it, between its points as the game does it.
    fn height(&self, cpu: &mut dyn Cpu) -> f32 {
        let [a, b, c, d] = std::array::from_fn(|k| {
            let (at, n) = (self.point(k), self.points[k]);
            let now = rd(at) & HEIGHT;
            let was = WAS.lock().unwrap().get(&n).copied().unwrap_or(now);
            asked(cpu, HEIGHT_OF_POINT, self.ground, [at, ITS_OWN, 0, 0]) + (was as f32 - now as f32) / 4.0
        });
        let [x, y] = self.part;
        (a * (1.0 - x) + b * x) * (1.0 - y) + (c * (1.0 - x) + d * x) * y
    }

    /// The water's height by the nearest of its points that have some.
    fn water(&self) -> Option<f32> {
        if rd(self.ground + HAS_WATER) == 0 {
            return None;
        }
        let far = |k: usize| {
            let [x, y] = self.part;
            (x - (k & 1) as f32).powi(2) + (y - (k >> 1) as f32).powi(2)
        };
        let k = (0..4).filter(|k| rd(self.point(*k) + FLAGS) & WET != 0).min_by(|a, b| far(*a).total_cmp(&far(*b)))?;
        let quarters = (rd(self.point(k) + WATER) >> 18) as f32;
        Some((quarters - 8192.0) / 4.0 + real(rd(self.ground + WATERS) + OVER))
    }
}

/// The water over a place: its height, how deep it is there.
fn water(c: &mut Call) -> Option<(f32, f32)> {
    let at = cell(c)?;
    let top = at.water()?;
    let deep = top - at.height(c.cpu);
    (deep > 0.0).then_some((top, deep))
}

fn terrain(c: &mut Call) -> u64 {
    cell(c).map_or(0.0, |at| at.height(c.cpu)).to_bits() as u64
}

/// The ground now, a platform or the water over it: `GetLocationZ` with no
/// location.
fn surface(c: &mut Call) -> u64 {
    if cell(c).is_none() {
        return 0;
    }
    let [x, y]: [f32; 2] = reals(c, 0);
    asked(c.cpu, HEIGHT_SEEN, u32::MAX, [x.to_bits(), y.to_bits(), 1, 0]).to_bits() as u64
}

fn water_height(c: &mut Call) -> u64 {
    water(c).map_or(0.0, |(top, _)| top).to_bits() as u64
}

fn water_depth(c: &mut Call) -> u64 {
    water(c).map_or(0.0, |(_, deep)| deep).to_bits() as u64
}

fn is_water(c: &mut Call) -> u64 {
    water(c).is_some() as u64
}

fn is_deep(c: &mut Call) -> u64 {
    water(c).is_some_and(|(_, deep)| deep >= real(rd(GROUND) + DEEP)) as u64
}

/// Dry, its cell with water at a corner.
fn is_shore(c: &mut Call) -> u64 {
    (water(c).is_none() && cell(c).is_some_and(|at| at.water().is_some())) as u64
}

pub const NATIVES: &[Native] = &[
    Native { name: "GetTerrainHeightAt", signature: "(RR)R", handler: terrain },
    Native { name: "GetSurfaceHeightAt", signature: "(RR)R", handler: surface },
    Native { name: "GetWaterHeightAt", signature: "(RR)R", handler: water_height },
    Native { name: "GetWaterDepthAt", signature: "(RR)R", handler: water_depth },
    Native { name: "IsWaterAt", signature: "(RR)B", handler: is_water },
    Native { name: "IsWaterDeepAt", signature: "(RR)B", handler: is_deep },
    Native { name: "IsShoreAt", signature: "(RR)B", handler: is_shore },
];
