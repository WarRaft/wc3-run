//! The look of the game's water beyond the game's own (Reforged's natives of
//! its HD water: `game::reforged_water`), and its time.

use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

/// The water stands (`WC3RUN_WATER_STILL=1`: its picture, its ripples, its
/// waves), for pictures compared to the byte.
pub fn still() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("WC3RUN_WATER_STILL").is_ok_and(|v| v == "1"))
}

/// The ripples' and waves' time: milliseconds, the same for a frame's every
/// draw.
pub fn time() -> u32 {
    static START: OnceLock<Instant> = OnceLock::new();
    /// The frame and its time, half a word each.
    static AT: AtomicU64 = AtomicU64::new(u64::MAX);
    if still() {
        return 0;
    }
    let frame = super::skin::frame() as u32;
    let at = AT.load(Ordering::Relaxed);
    if at >> 32 == frame as u64 {
        return at as u32;
    }
    let ms = START.get_or_init(Instant::now).elapsed().as_millis() as u32;
    AT.store((frame as u64) << 32 | ms as u64, Ordering::Relaxed);
    ms
}

/// What the natives set: 0 to 100 (the colour's parts to 255), as World
/// Editor has them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub colour: [u8; 3],
    /// Whether the colour is asked for.
    pub coloured: bool,
    /// How high the waves are; up to [`FLAT`] none, 1.26a's water being flat.
    pub displacement: u8,
    /// The opacity where it's shallowest and deepest.
    pub least: u8,
    pub most: u8,
    pub reflectivity: u8,
    pub emissivity: u8,
    pub softness: u8,
    /// How much the ripples bend what's mirrored.
    pub waves: u8,
    pub environment: u8,
}

const FLAT: u8 = 20;
/// The highest waves, up and down from the water's own height.
const HIGH: f32 = 28.0;
/// The least alpha of a vertex, at the shore (`TerrainArt\Water.slk`'s
/// Smin_A: 10 of every water).
const SHORE: f32 = 10.0 / 255.0;
/// The swell: its waves' numbers (a wave is 2π by their length long: 1140
/// to 510 units, the water's vertices being 128 apart), how fast they go (radians a
/// second), their share of the height.
const SWELL: [[f32; 4]; 4] = [[0.0050, 0.0023, 0.9, 0.4], [-0.0031, 0.0068, 1.2, 0.27], [0.0083, -0.0047, 1.5, 0.2], [0.0061, 0.0107, 1.8, 0.13]];

static ON: AtomicBool = AtomicBool::new(false);
static NOW: Mutex<Look> = Mutex::new(Look::NEW);
/// `SetWaterBaseColor`'s alpha, in the vertices' own.
static BASE: AtomicU32 = AtomicU32::new(255);

impl Look {
    pub const NEW: Self = Self { colour: [255; 3], coloured: true, displacement: FLAT, least: 0, most: 100, reflectivity: 10, emissivity: 0, softness: 50, waves: 100, environment: 100 };

    pub fn numbers(&self) -> [u8; 12] {
        let [r, g, b] = self.colour;
        [r, g, b, self.coloured as u8, self.displacement, self.least, self.most, self.reflectivity, self.emissivity, self.softness, self.waves, self.environment]
    }

    pub fn of(v: [u8; 12]) -> Self {
        let [r, g, b, coloured, displacement, least, most, reflectivity, emissivity, softness, waves, environment] = v;
        Self { colour: [r, g, b], coloured: coloured != 0, displacement, least, most, reflectivity, emissivity, softness, waves, environment }
    }

    fn tint(&self) -> [f32; 3] {
        if self.coloured { self.colour.map(|c| c as f32 / 255.0) } else { [1.0; 3] }
    }

    /// Whether it changes the picture.
    fn any(&self) -> bool {
        let seen = |l: &Self| (l.tint().map(f32::to_bits), l.displacement.max(FLAT), l.least, l.most, l.reflectivity, l.emissivity, l.softness, l.waves, l.environment);
        seen(self) != seen(&Self::NEW)
    }

    /// The waves' height, from the water's.
    fn height(&self) -> f32 {
        HIGH * self.displacement.saturating_sub(FLAT) as f32 / (100 - FLAT) as f32
    }

    /// The fade's power: below 1 the shore's is narrower.
    fn power(&self) -> f32 {
        4f32.powf((self.softness as f32 - 50.0) / 50.0)
    }

    /// The least and the greatest opacity (the greatest wins).
    fn opacity(&self) -> [f32; 2] {
        [self.least.min(self.most) as f32 / 100.0, self.most as f32 / 100.0]
    }

    /// A vertex's alpha of the water's, 0 to 1 (`look_alpha`).
    fn alpha(&self, a: f32) -> f32 {
        let a = SHORE + (1.0 - SHORE) * ((a - SHORE) / (1.0 - SHORE)).max(0.0).powf(self.power());
        let [least, most] = self.opacity();
        least + (most - least) * a
    }

    /// How much is mirrored: a share of what's by the angle (Fresnel), and
    /// as much whatever the angle (a mirror: all of it).
    fn mirror(&self) -> [f32; 2] {
        let r = self.reflectivity as f32;
        let e = self.environment as f32 / 100.0;
        let whole = ((r - 10.0) / 90.0).max(0.0);
        [(r / 10.0).min(1.0) * (1.0 - whole) * e, whole * e]
    }

    /// As the shader has it (`U.look`).
    pub fn words(&self) -> [f32; 16] {
        let ([r, g, b], [least, most], [by_angle, whole]) = (self.tint(), self.opacity(), self.mirror());
        let base = BASE.load(Ordering::Relaxed) as f32 / 255.0;
        [r, g, b, self.emissivity as f32 / 100.0, least, most, self.power(), base, by_angle, whole, self.waves as f32 / 100.0, self.height(), time() as f32 / 1000.0, 0.0, 0.0, 0.0]
    }

    /// A vertex's colour (ARGB) by its own alpha and the base's, for the
    /// OpenGL renderer: what of the look the vertices can have.
    pub fn vertex(&self, own: u32, base: u32, colour: u32) -> u32 {
        let [r, g, b] = self.tint();
        let part = |at: u32, by: f32| ((((colour >> at) & 255) as f32 * by) as u32) << at;
        let a = self.alpha((own >> 24) as f32 / 255.0) * (base >> 24) as f32;
        (a.round() as u32) << 24 | part(16, r) | part(8, g) | part(0, b)
    }

    /// How much higher a vertex is by the waves, its own alpha saying how
    /// deep it is there (`look_swell`).
    pub fn rise(&self, x: f32, y: f32, own: u32) -> f32 {
        let t = time() as f32 / 1000.0;
        let a = (own >> 24) as f32 / 255.0;
        self.height() * a * SWELL.iter().map(|[kx, ky, w, share]| share * (kx * x + ky * y + w * t).sin()).sum::<f32>()
    }

    pub fn waving(&self) -> bool {
        self.displacement > FLAT
    }

    /// Whether anything is mirrored.
    pub fn mirrors(&self) -> bool {
        self.mirror() != [0.0; 2]
    }
}

/// `U.look`: `Look::words`. The colours before the light, the fog, what's
/// mirrored (`gpu::COMMON_WGSL`'s `mirrored`).
pub fn wgsl() -> String {
    use std::fmt::Write;
    let mut s = format!("const SHORE = {SHORE:?};\n// The swell's slopes, of a height of 1 (`Look::rise`).\nfn look_slopes(p: vec2f) -> vec2f {{\n    let t = u.look[3].x;\n    var s = vec2f(0.0);\n");
    for [x, y, w, share] in SWELL {
        let _ = writeln!(s, "    s += vec2f({x:?}, {y:?}) * ({share:?} * cos(dot(p, vec2f({x:?}, {y:?})) + {w:?} * t));");
    }
    s.push_str("    return s;\n}\n");
    s.push_str(WGSL);
    s
}

const WGSL: &str = r#"
@fragment
fn fs_look(g: Out) -> @location(0) vec4f {
    var i = g;
    let l = u.look;
    // The vertex's own alpha says how deep it is there.
    let own = clamp(i.d.a / max(l[1].w, 1.0 / 255.0), 0.0, 1.0);
    let faded = SHORE + (1.0 - SHORE) * pow(max((own - SHORE) / (1.0 - SHORE), 0.0), l[1].z);
    let alpha = mix(l[1].x, l[1].y, faded) * l[1].w;
    var tint = l[0].rgb;
    var slopes = vec2f(0.0);
    if (l[2].w > 0.0) {
        // The game's water has no normals: its waves' sides told by a light
        // from the north-west.
        slopes = look_slopes(i.wpos.xy) * l[2].w * own;
        tint *= 1.0 + 1.8 * dot(slopes, vec2f(0.7, -0.7));
    }
    let glow = l[0].a * i.md;
    i.d = vec4f(min((i.d.rgb + glow) * tint, vec3f(1.0)), alpha);
    i.dn = vec4f(min((i.dn.rgb + glow) * tint, vec3f(1.0)), alpha);
    i.md *= tint;
    i.ma *= tint;
    // (The far lamps' part there.)
    if ((u.ex.x & 64u) != 0u) { i.pe *= tint; }
    let base = ffp(i);
    if ((u.ex.x & 4u) == 0u) { return base; }
    return mirrored(i, base, l[2].z, slopes, l[2].xy);
}
"#;

pub fn set(look: Look) {
    *NOW.lock().unwrap() = look;
    ON.store(look.any(), Ordering::Relaxed);
}

/// The look, if it's any other than the game's.
#[inline]
pub fn now() -> Option<Look> {
    ON.load(Ordering::Relaxed).then(|| *NOW.lock().unwrap())
}

/// Whether our shaders draw it (else what the vertices can have).
pub fn by_shaders() -> bool {
    super::gpu::on()
}

/// The base's colour (ARGB), as the vertices are made by it.
pub fn based(colour: u32) {
    BASE.store(colour >> 24, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_editors_own_change_nothing() {
        assert!(!Look::NEW.any());
        // The colour not asked for; waves lower than the game's flat water.
        assert!(!Look { coloured: false, colour: [1, 2, 3], displacement: 0, ..Look::NEW }.any());
        assert!(Look { colour: [255, 255, 254], ..Look::NEW }.any());
        assert!(Look { least: 1, ..Look::NEW }.any());
        assert!(Look { displacement: FLAT + 1, ..Look::NEW }.any());
        assert_eq!(Look::NEW.mirror(), [1.0, 0.0]);
        assert_eq!(Look::NEW.power(), 1.0);
        for a in [10, 100, 255] {
            assert_eq!(Look::NEW.vertex(a << 24, 0xFFFF_FFFF, a << 24 | 0x123456), a << 24 | 0x123456);
        }
    }

    #[test]
    fn opacity_and_the_shore() {
        let l = Look { least: 40, most: 60, ..Look::NEW };
        assert!((l.alpha(1.0) - 0.6).abs() < 1e-6 && (l.alpha(SHORE) - 0.4).abs() < 0.01);
        // The greatest wins over a least above it.
        assert_eq!(Look { least: 80, most: 30, ..Look::NEW }.opacity(), [0.3, 0.3]);
        let at = |softness| Look { softness, ..Look::NEW }.alpha(0.3);
        assert!(at(0) > at(50) && at(50) > at(100));
        assert!(!Look { environment: 0, ..Look::NEW }.mirrors() && !Look { reflectivity: 0, ..Look::NEW }.mirrors());
    }

    #[test]
    fn numbers_and_back() {
        let l = Look { colour: [1, 2, 3], coloured: false, displacement: 4, least: 5, most: 6, reflectivity: 7, emissivity: 8, softness: 9, waves: 10, environment: 11 };
        assert_eq!(Look::of(l.numbers()), l);
    }
}
