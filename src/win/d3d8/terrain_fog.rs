//! What Reforged's natives add to the game's terrain fog (its style, start,
//! end, density, colour: Direct3D's own): fog in a layer by the height, a
//! second linear fog of its own opacity, three styles more, the sky under it
//! (`game::reforged_world`, docs/extensions.md). Drawn by our shaders alone
//! (`fog_more`), only once a map asked for something of it: a draw of the
//! world the game fogs has it after its uniforms (`words`), a flag of them
//! says so. The OpenGL renderer draws the game's five values.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The styles past the game's three (0 linear, 1 and 2 exponential): the
/// fog of a layer looked through, and the exponential ones from the start's
/// distance on. The game has `STYLE_FOR_GAME` for them.
pub const LAYER: u32 = 3;
pub const LAST: u32 = 5;
pub const STYLE_FOR_GAME: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct More {
    /// 3 to 5; 0: the game's own.
    pub style: u32,
    /// Whole up to the first height, none from the second on; not above it:
    /// no layer.
    pub height: [f32; 2],
    /// The second fog's distances, how much of it there's at most.
    pub linear: [f32; 2],
    pub most: f32,
    pub sky: bool,
}

/// The game's own values (a sky's draw has none set).
#[derive(Clone, Copy, Debug, Default)]
pub struct Game {
    pub style: u32,
    pub start: f32,
    pub end: f32,
    pub density: f32,
    pub color: u32,
}

static ON: AtomicBool = AtomicBool::new(false);
static NOW: Mutex<More> = Mutex::new(More { style: 0, height: [0.0; 2], linear: [0.0; 2], most: 0.0, sky: false });

impl More {
    /// Whether it changes the picture.
    fn any(&self) -> bool {
        self.style != 0 || self.height[1] > self.height[0] || self.most > 0.0 || self.sky
    }

    /// As the shader has it: the layer and the second fog, how much of it
    /// and the style, the eye.
    pub fn words(&self, view: &[f32; 16]) -> [f32; 12] {
        let e = eye(view);
        [self.height[0], self.height[1], self.linear[0], self.linear[1], self.most, self.style as f32, 0.0, 0.0, e[0], e[1], e[2], 0.0]
    }
}

/// Where a view (rows, a rotation and a move) looks from.
fn eye(v: &[f32; 16]) -> [f32; 3] {
    std::array::from_fn(|i| -(0..3).map(|k| v[4 * i + k] * v[12 + k]).sum::<f32>())
}

pub fn set(more: More) {
    *NOW.lock().unwrap() = more;
    ON.store(more.any(), Ordering::Relaxed);
}

/// What's added, if anything is.
#[inline]
pub fn now() -> Option<More> {
    ON.load(Ordering::Relaxed).then(|| *NOW.lock().unwrap())
}

/// `u.more`: `More::words`. How much is seen through (1 all).
pub const WGSL: &str = r#"
// How thick the layer is at a height (1 whole).
fn fog_at(z: f32) -> f32 {
    let h = u.more[0].xy;
    if (h.y <= h.x) { return 1.0; }
    return clamp((h.y - z) / (h.y - h.x), 0.0, 1.0);
}
// The mean of it between two heights: `up_to`'s difference by theirs.
fn fog_up_to(z: f32) -> f32 {
    let h = u.more[0].xy;
    let s = fog_at(z);
    return min(z, h.x) + 0.5 * (h.y - h.x) * (1.0 - s * s);
}
fn fog_between(a: f32, b: f32) -> f32 {
    let h = u.more[0].xy;
    if (h.y <= h.x) { return 1.0; }
    if (abs(b - a) < 1.0) { return fog_at(0.5 * (a + b)); }
    return clamp((fog_up_to(b) - fog_up_to(a)) / (b - a), 0.0, 1.0);
}
fn fog_more(depth: f32, wpos: vec3f) -> f32 {
    var d = abs(depth);
    var z = wpos.z;
    let eye = u.more[2].xyz;
    if ((u.flags.x & 128u) != 0u) {
        // The sky: far off, where it's looked at.
        d = 200000.0;
        z = eye.z + d * normalize(wpos - eye).z;
    }
    let past = max(d - u.fog.x, 0.0) * u.fog.z;
    var f = 1.0;
    switch u32(u.more[1].y) {
        case 3u: { f = exp(-past * fog_between(eye.z, z)); }
        case 4u: { f = 1.0 - (1.0 - exp(-past)) * fog_at(z); }
        case 5u: { f = 1.0 - (1.0 - exp(-past * past)) * fog_at(z); }
        default: { f = 1.0 - (1.0 - clamp(fog_factor(d), 0.0, 1.0)) * fog_at(z); }
    }
    let l = u.more[0].zw;
    let far = select(clamp((d - l.x) / max(l.y - l.x, 1e-3), 0.0, 1.0), step(l.x, d), l.y <= l.x);
    return f * (1.0 - u.more[1].x * far);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_asked_is_off() {
        assert!(!More::default().any());
        assert!(!More { linear: [100.0, 200.0], height: [50.0, 50.0], ..More::default() }.any());
        assert!(More { height: [0.0, 1.0], ..More::default() }.any());
    }

    #[test]
    fn the_eye_of_a_view() {
        // Turned a quarter about z, from (1, 2, 3): x' = y - 2, y' = 1 - x.
        let v = [0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -2.0, 1.0, -3.0, 1.0];
        assert_eq!(eye(&v), [1.0, 2.0, 3.0]);
    }
}
