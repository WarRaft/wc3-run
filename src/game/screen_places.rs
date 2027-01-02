//! UjAPI's natives of the world, the screen and the minimap (docs/ujapi.md):
//! a place of one on another. The screen is the interface's, 0.8 by 0.6 from
//! its lower left. They go by this player's camera and window: each has its
//! own.

use super::features::Native;
use super::handlelists::reals;
use super::reforged_abilities::rd;
use super::{doodads, reforged_input, unit_ways};
use crate::cpu::Call;

/// The interface (0: none yet), its minimap: its rectangle (the least y, x,
/// the most) from its own corner, where that is on the screen (x, y), the
/// world's to the screen (3 by 3, a row's point first).
const GAME_UI: u32 = 0x6FAB_4F80;
const MINIMAP: u32 = 0x3C0;
const EDGES: u32 = 0x644;
const CORNER: u32 = 0x66C;
const TO_IT: u32 = 0x774;

fn given(v: f32) -> u64 {
    if v.is_finite() { v.to_bits() as u64 } else { 0 }
}

/// Past its edges too: 0 behind the camera.
fn to_screen<const I: usize>(c: &mut Call) -> u64 {
    let place = reals(c, 0);
    unit_ways::seen_at(c.cpu, place).map_or(0, |(at, _)| given(at[I]))
}

/// The ground there, 0 where there's none.
fn from_screen<const I: usize>(c: &mut Call) -> u64 {
    let [x, y] = reals(c, 0);
    let on = (0.0..=0.8).contains(&x) && (0.0..=0.6).contains(&y);
    if on { reforged_input::ground_at(c.cpu, x, y)[I] as u64 } else { 0 }
}

struct Minimap {
    /// The least x, y, the most.
    edges: [f32; 4],
    /// x by x, by y, what's added; y so.
    to: [[f32; 3]; 2],
}

fn minimap() -> Option<Minimap> {
    let ui = rd(GAME_UI);
    let m = if ui == 0 { 0 } else { rd(ui + MINIMAP) };
    if m == 0 {
        return None;
    }
    let real = |at: u32| f32::from_bits(rd(m + at));
    let corner = [real(CORNER), real(CORNER + 4)];
    let edges = std::array::from_fn(|i| real(EDGES + [4, 0, 12, 8][i]) + corner[i % 2]);
    let to = [0, 1].map(|i| [0, 3, 6].map(|row| real(TO_IT + (row + i) * 4)));
    Some(Minimap { edges, to })
}

impl Minimap {
    fn of(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        self.to.map(|[a, b, add]| x * a + y * b + add)
    }

    fn back(&self, [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let [[a, b, e], [c, d, f]] = self.to;
        let (by, x, y) = (a * d - b * c, x - e, y - f);
        (by != 0.0).then(|| [(x * d - y * b) / by, (y * a - x * c) / by])
    }

    fn has(&self, [x, y]: [f32; 2]) -> bool {
        let [left, bottom, right, top] = self.edges;
        (left..=right).contains(&x) && (bottom..=top).contains(&y)
    }
}

/// Past its edges too.
fn to_minimap<const I: usize>(c: &mut Call) -> u64 {
    let [x, y] = reals(c, 0);
    minimap().map_or(0, |m| given(m.of([x, y])[I]))
}

/// 0 off it.
fn from_minimap<const I: usize>(c: &mut Call) -> u64 {
    let at = reals(c, 0);
    let Some(place) = minimap().filter(|m| m.has(at)).and_then(|m| m.back(at)) else { return 0 };
    given(if I < 2 { place[I] } else { doodads::ground(c.cpu, place) })
}

pub const NATIVES: &[Native] = &[
    Native { name: "WorldToScreenX", signature: "(RRR)R", handler: to_screen::<0> },
    Native { name: "WorldToScreenY", signature: "(RRR)R", handler: to_screen::<1> },
    Native { name: "ScreenToWorldX", signature: "(RR)R", handler: from_screen::<0> },
    Native { name: "ScreenToWorldY", signature: "(RR)R", handler: from_screen::<1> },
    Native { name: "ScreenToWorldZ", signature: "(RR)R", handler: from_screen::<2> },
    Native { name: "WorldToMinimapX", signature: "(RRR)R", handler: to_minimap::<0> },
    Native { name: "WorldToMinimapY", signature: "(RRR)R", handler: to_minimap::<1> },
    Native { name: "MinimapToWorldX", signature: "(RR)R", handler: from_minimap::<0> },
    Native { name: "MinimapToWorldY", signature: "(RR)R", handler: from_minimap::<1> },
    Native { name: "MinimapToWorldZ", signature: "(RR)R", handler: from_minimap::<2> },
];

#[cfg(test)]
#[path = "screen_places.test.rs"]
mod tests;
