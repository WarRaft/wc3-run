//! Direct3D 8 on wgpu (Metal on macOS): the fixed-function pipeline as
//! shaders, the game's buffers and textures kept on the GPU.
//!
//! - **Shaders**: one per vertex format (its inputs: pretransformed or
//!   not, normal, colours, texture coordinate sets), the states (texture
//!   stages, lights, material, fog, alpha test) uniforms they branch on.
//!   D3D's lighting (in view space, its attenuation, spots, material
//!   sources), its texture stage operations, its fog.
//! - **Pipelines**: what wgpu fixes in one (blending, depth, culling, the
//!   colour mask, the depth bias, the topology, the vertex layout), made
//!   the first time a draw needs it, kept.
//! - **Buffers**: a static one (not `D3DUSAGE_DYNAMIC`) copied to the GPU
//!   at its first draw after a Lock, then drawn from there; a dynamic one's
//!   vertices and indices a draw uses copied into a per-batch stream (as
//!   the UP draws' and a fan's indices, made a list: wgpu has no fans).
//! - **Textures**: uploaded at the first draw after an unlock (DXT as BC
//!   when the GPU has it, the rest as BGRA8).
//! - **A batch**: draws recorded, encoded and submitted at Present (or
//!   before a resource the batch used is written again: a write is done
//!   before the batch's commands run): the sun's shadow map from its
//!   casters first, then the picture in one render pass.
//! - **Shadows** (`WC3RUN_SHADOWS=0`: the game's): the sun is the first
//!   directional light of what the world's camera draws; its shadow map
//!   covers what the camera sees of the ground. A lit draw of the world
//!   receives (the sun's part of its vertex lighting kept apart, taken
//!   away where the map says so); one writing depth casts (its alpha
//!   test's holes kept). The game's own: the units' round ones off (its
//!   option, `unitshadows`), the rest (buildings', trees', the map's
//!   `.shd`) taken out of its fog of war's textures, which hold both.
//! - **The picture**: drawn into a texture of the window's pixels (the
//!   back buffer), copied to the window at Present (and read back for
//!   `WC3RUN_SHOT`).
//!
//! D3D's pixel centres are on integers, wgpu's on halves: pretransformed
//! vertices are put half a pixel right and down, transformed ones too (by
//! their clip position, as Wine's `posFixup`).

use super::device::{self, Dev};
use super::res::{self, Obj};
use super::*;
use raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle, RawDisplayHandle};
use std::sync::atomic::{AtomicBool, AtomicU64};
use wgpu as w;

#[path = "gpu_time.rs"]
mod gpu_time;
#[path = "render.rs"]
mod render;
#[path = "between.rs"]
mod between;
pub use between::between;
#[path = "skin.rs"]
pub mod skin;
#[path = "transition.rs"]
pub mod transition;

/// A raw display handle for wgpu's instance (the GL backend needs it,
/// especially on Wayland); the window outlives the device.
#[derive(Debug, Clone)]
struct RawDisplay(RawDisplayHandle);
unsafe impl Send for RawDisplay {}
unsafe impl Sync for RawDisplay {}
impl HasDisplayHandle for RawDisplay {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(unsafe { DisplayHandle::borrow_raw(self.0) })
    }
}

/// The renderer: wgpu unless `WC3RUN_RENDERER=gl` (the OpenGL one, kept
/// as the reference).
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("WC3RUN_RENDERER").map(|v| v != "gl").unwrap_or(true))
}

use std::sync::OnceLock;

const U_SIZE: u64 = 1024;
/// Where in them the fog is: its colour, then its numbers.
const FOG_AT: usize = 480;
/// Where the water's look is (`U.look`).
const LOOK_AT: usize = 880;
const L_SIZE: u64 = 1024;
/// Where the flags are in it (`U.flags`).
const FLAGS: usize = 128 + 256 + 9 * 16 + 8 * 16;
const STREAM: u64 = 32 << 20;
const UNIFORMS: u64 = 8 << 20;
pub(super) const COLOR: w::TextureFormat = w::TextureFormat::Bgra8Unorm;
const DEPTH: w::TextureFormat = w::TextureFormat::Depth24PlusStencil8;

/// The sun's shadow map: its side, its format.
const SHADOW: u32 = 4096;
const SHADOW_FORMAT: w::TextureFormat = w::TextureFormat::Depth32Float;
const S_SIZE: u64 = 256;
/// The lamps' tiles in the shadow map: the side, how many a row, and in
/// all (6 a lamp). COMMON_WGSL's `lamplit` has these numbers too.
const LAMP_TILE: u32 = 512;
const LAMP_ROW: u32 = SHADOW / LAMP_TILE;
const LAMP_FACES: usize = 6 * lights::LAMPS;
/// Nearer than this to a lamp nothing casts its shadow; a face sees a bit
/// more than its quarter (its edges filtered).
const LAMP_NEAR: f32 = 16.0;
const LAMP_SCALE: f32 = 0.98;
/// The ambient occlusion's uniforms: the camera's inverse, the camera,
/// the reach and strength; towards the sun and the contact shadows'
/// length (0: none).
const AO_SIZE: u64 = 176;

/// Shadows of our own possible at all (`WC3RUN_SHADOWS=0`: the game's):
/// the shadow map made at the start.
pub fn shadows_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| on() && std::env::var("WC3RUN_SHADOWS").map(|v| v != "0").unwrap_or(true))
}

/// The map's say in the drawing, over the player's: its natives' (later:
/// shadows off with the camera in a building ...), reset as a map opens
/// (`crate::game::features`); `None`: not said (the player's).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct MapGraphics {
    pub shadows: Option<bool>,
    /// 0.2 to 0.8.
    pub shadow_strength: Option<f32>,
    pub reflections: Option<bool>,
    pub ssao: Option<bool>,
    pub contact_shadows: Option<bool>,
    /// World units, 8 to 64.
    pub contact_shadow_length: Option<f32>,
}

/// The map's: each on (1, the default) or off; numbers as `f32` bits (0:
/// wc3-run's own).
static MAP_SHADOWS: AtomicU32 = AtomicU32::new(1);
static MAP_STRENGTH: AtomicU32 = AtomicU32::new(0);
static MAP_REFLECTIONS: AtomicU32 = AtomicU32::new(1);
static MAP_SSAO: AtomicU32 = AtomicU32::new(1);
static MAP_CONTACT: AtomicU32 = AtomicU32::new(1);
static MAP_CONTACT_LENGTH: AtomicU32 = AtomicU32::new(0);

/// The contact shadows' length: its limits, wc3-run's own.
pub const CONTACT_LENGTH: (f32, f32, f32) = (8.0, 64.0, 32.0);

/// What the map being played allows.
pub fn set_map_graphics(g: &MapGraphics) {
    let flag = |a: &AtomicU32, v: Option<bool>| a.store(u32::from(v.unwrap_or(true)), Ordering::Relaxed);
    flag(&MAP_SHADOWS, g.shadows);
    flag(&MAP_REFLECTIONS, g.reflections);
    flag(&MAP_SSAO, g.ssao);
    flag(&MAP_CONTACT, g.contact_shadows);
    MAP_STRENGTH.store(g.shadow_strength.map_or(0, |v| v.clamp(0.2, 0.8).to_bits()), Ordering::Relaxed);
    MAP_CONTACT_LENGTH.store(g.contact_shadow_length.map_or(0, |v| v.clamp(CONTACT_LENGTH.0, CONTACT_LENGTH.1).to_bits()), Ordering::Relaxed);
}

/// A stage of the world's (`game::stages`) by its name.
pub fn stage_name(n: u32) -> &'static str {
    gpu_time::stage(n)
}

fn env_on(key: &str) -> bool {
    std::env::var(key).map(|v| v != "0").unwrap_or(true)
}

/// Reflections on the game's water, now (`WC3RUN_REFLECTIONS=0` or the
/// map's say: none): the draws of the game's water
/// stage (`game::stages`) mirror what's around.
pub fn water_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    on() && *ON.get_or_init(|| env_on("WC3RUN_REFLECTIONS")) && MAP_REFLECTIONS.load(Ordering::Relaxed) != 0
}

/// Ambient occlusion, now (`WC3RUN_SSAO=0` or the map's say:
/// none): the light from the sky taken from where the world's
/// things close it in (corners, under trees, around feet).
pub fn ssao_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    on() && *ON.get_or_init(|| env_on("WC3RUN_SSAO")) && MAP_SSAO.load(Ordering::Relaxed) != 0
}

/// The ambient occlusion's reach (world units) and strength.
fn ssao_params() -> (f32, f32) {
    static P: OnceLock<(f32, f32)> = OnceLock::new();
    *P.get_or_init(|| {
        let f = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        (f("WC3RUN_SSAO_RADIUS", 96.0), f("WC3RUN_SSAO_STRENGTH", 3.0))
    })
}

/// Contact shadows, now (with our shadows; `WC3RUN_CONTACT=0` or the
/// map's say: none): the sun's light taken
/// where a short way towards it is closed (feet, grass, the stones'
/// bases: what the shadow map is too coarse for).
pub fn contact_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    shadows() && *ON.get_or_init(|| env_on("WC3RUN_CONTACT")) && MAP_CONTACT.load(Ordering::Relaxed) != 0
}

/// How far towards the sun the contact shadows look (world units):
/// `WC3RUN_CONTACT_LENGTH`, else the map's, else wc3-run's; within the
/// limits.
fn contact_length() -> f32 {
    static ENV: OnceLock<Option<f32>> = OnceLock::new();
    let (lo, hi, own) = CONTACT_LENGTH;
    if let Some(v) = *ENV.get_or_init(|| std::env::var("WC3RUN_CONTACT_LENGTH").ok().and_then(|v| v.parse::<f32>().ok())) {
        return v.clamp(lo, hi);
    }
    match MAP_CONTACT_LENGTH.load(Ordering::Relaxed) {
        0 => own,
        bits => f32::from_bits(bits),
    }
}

/// Shadows of our own, now: possible, and the map's on.
pub fn shadows() -> bool {
    shadows_on() && MAP_SHADOWS.load(Ordering::Relaxed) != 0
}

/// The sun's way (its light's, world space) the last frame drew by.
static LAST_SUN: std::sync::Mutex<Option<[f32; 3]>> = std::sync::Mutex::new(None);

/// Which way our shadows fall, if we draw them: the last frame's sun (the
/// game culls its models before this frame's light is set).
pub fn shadows_fall() -> Option<[f32; 3]> {
    if shadows() { *LAST_SUN.lock().unwrap() } else { None }
}

/// How much of the sun a shadow takes (0 to 1): `WC3RUN_SHADOW_STRENGTH`,
/// else the map's say, else 0.5 (the ground in
/// a shadow about 60% as bright as in the sun, as the game's own shadows
/// make it; all of it, 1, makes them near black, the game's ambient light
/// being weak).
fn shadow_strength() -> f32 {
    static ENV: OnceLock<Option<f32>> = OnceLock::new();
    if let Some(v) = *ENV.get_or_init(|| std::env::var("WC3RUN_SHADOW_STRENGTH").ok().and_then(|v| v.parse::<f32>().ok()).map(|v| v.clamp(0.0, 1.0))) {
        return v;
    }
    match MAP_STRENGTH.load(Ordering::Relaxed) {
        0 => 0.5,
        bits => f32::from_bits(bits),
    }
}

/// The lamps' shadows where there's no sun (`WC3RUN_LAMP_SHADOWS=0`: none).
fn lamp_shadows_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| env_on("WC3RUN_LAMP_SHADOWS"))
}

/// The point and spot lights lit by the pixel on the world's lit things
/// (`WC3RUN_PIXEL_LIGHTS=0`: by the vertex, as the game does).
fn pixel_lights_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| env_on("WC3RUN_PIXEL_LIGHTS"))
}

/// All the world's point lights by the pixel (`lights`), not the 8 the
/// game set for the draw (`WC3RUN_ALL_LIGHTS=0`).
fn all_lights_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| env_on("WC3RUN_ALL_LIGHTS"))
}

/// Alpha to coverage on the alpha-tested (`WC3RUN_A2C=0`: cut as the game
/// does), with more than one sample.
fn a2c_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("WC3RUN_A2C").map(|v| v != "0").unwrap_or(true)) && msaa_wanted() > 1
}

/// Samples a pixel (`WC3RUN_MSAA`: 1, 2, 4, 8; 4 by default, fewer when
/// the GPU hasn't them). Read once: asked a draw (`a2c_on`).
fn msaa_wanted() -> u32 {
    static N: OnceLock<u32> = OnceLock::new();
    *N.get_or_init(|| std::env::var("WC3RUN_MSAA").ok().and_then(|v| v.parse().ok()).unwrap_or(4))
}

/// The anisotropy of a texture filtered linearly (`WC3RUN_ANISO`: 1 to
/// 16; 16 by default, 1 as the game asks).
fn aniso() -> u16 {
    static A: OnceLock<u16> = OnceLock::new();
    *A.get_or_init(|| std::env::var("WC3RUN_ANISO").ok().and_then(|v| v.parse().ok()).unwrap_or(16u16).clamp(1, 16))
}

struct GTex {
    view: w::TextureView,
    /// Its creation's number (bind groups by it).
    id: u64,
    size: (u32, u32, u32, u32),
    batch: u64,
}

struct GBuf {
    buf: w::Buffer,
    size: u64,
    batch: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PipeKey {
    fvf: u32,
    stride: u32,
    flat: bool,
    topology: u8,
    strip: u8,
    blend: [u8; 4],
    zfunc: u8,
    zwrite: bool,
    bias: i8,
    cull: u8,
    mask: u8,
    wire: bool,
    /// The water's fragment shader (`fs_water`: its reflections).
    water: bool,
    /// The water with a look a map gave it (`water_look`: `fs_look`).
    look: bool,
    /// Alpha to coverage: the alpha test's edge spread over the pixel's
    /// samples (`ffp`, `u.ex.x & 16`).
    a2c: bool,
    /// Its bones by the GPU (`skin`).
    skinned: bool,
    /// Several copies in one draw (`draw_run`).
    copies: bool,
    /// What isn't seen isn't computed (`spare`): its shader's `SPARE`.
    spare: bool,
    /// Its one texture's stage, when it has one: known to the shader.
    one: Option<One>,
    /// Its depth alone, before the picture (`spare`).
    first: First,
}

/// The first stage of a draw of one texture: its colour's operation and two
/// arguments, its alpha's (D3DTSS).
type One = [u8; 6];

/// What a shader's text is made by.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct ShaderKey {
    fvf: u32,
    flat: bool,
    by: Moved,
    spare: bool,
    one: Option<One>,
}

/// A draw before the picture's own: only its depth, where it covers all
/// that's behind it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum First {
    /// The picture's own.
    No,
    /// All of its pixels do (`fs_solid`).
    Solid,
    /// Those its texture leaves whole (`fs_first`).
    Whole,
    /// Not its depth: a mark (the stencil's) where it's seen through and
    /// nothing whole is before it (`fs_veil`).
    Veil,
}

/// Whose matrices a draw's vertices are moved by: the draw's own, its
/// bones' (`skin`), each copy's (`draw_run`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Moved {
    Whole,
    Bones,
    Copies,
}

impl Moved {
    fn of(skinned: bool, copies: bool) -> Moved {
        if skinned {
            Moved::Bones
        } else if copies {
            Moved::Copies
        } else {
            Moved::Whole
        }
    }
}

/// What a caster's pipeline in the shadow pass fixes.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct ShadowKey {
    fvf: u32,
    stride: u32,
    topology: u8,
    strip: u8,
    skinned: bool,
    copies: bool,
}

/// A draw recorded (the batch's commands are encoded at its submit: the
/// shadow pass needs the batch's casters before its first draw).
#[derive(Clone)]
struct DrawCmd {
    pipe: w::RenderPipeline,
    /// A caster: its shadow pipeline.
    caster: Option<w::RenderPipeline>,
    /// Where it is, how far it goes (known where lamps cast shadows; none:
    /// it casts none of theirs).
    ball: Option<([f32; 3], f32)>,
    uo: u32,
    lo: u32,
    /// Its bones' matrices (`skin`) or its copies' (0: none).
    po: u32,
    /// How many copies it is, and each one's ball (more than one:
    /// `draw_run`'s; `ball` is none then).
    copies: u32,
    /// Its depth before the picture (`First`), and by which.
    ahead: Option<(w::RenderPipeline, First)>,
    /// It's seen through and writes its depth: where it's before all that's
    /// whole, nothing is spared (`First::Veil`). What it's blended over was
    /// drawn before it, and what's between them, drawn after, isn't seen:
    /// ahead that would take away what is.
    veil: Option<w::RenderPipeline>,
    /// It writes a depth not nearer than what's there, or is seen through in
    /// another way: none from it on goes before the picture.
    odd: bool,
    /// By the shader that spares nothing (`WC3RUN_SPARE=check`).
    plain: Option<w::RenderPipeline>,
    balls: Option<Arc<Vec<([f32; 3], f32)>>>,
    /// Its parts that cast the lamps' shadows by themselves (`draw_parts`):
    /// each one's ball, its first index and how many.
    parts: Option<Arc<Vec<(([f32; 3], f32), u32, u32)>>>,
    group: w::BindGroup,
    vbuf: (w::Buffer, u64),
    ibuf: Option<(w::Buffer, u64, w::IndexFormat)>,
    first: u32,
    count: u32,
    base: i32,
    viewport: [f32; 6],
    /// The game's water (its reflections: a batch with it copies its
    /// picture and depth at its end, for the next).
    water: bool,
    /// Its sky light occluded (the world's opaque things).
    ao: bool,
    /// By the world's camera.
    world: bool,
    /// The world's stage it's of (`game::stages`).
    stage: u8,
}

#[derive(Clone)]
enum Cmd {
    Draw(DrawCmd),
    /// `far`: the depth too, to the farthest.
    Clear { pipe: w::RenderPipeline, at: u32, rects: Vec<(f32, f32, f32, f32)>, far: bool },
}

/// What a batch tells of the world it draws: the camera (view by
/// projection), the sun's direction, the ground's bounds.
#[derive(Default, Clone)]
struct World {
    camera: Option<[f32; 16]>,
    /// The camera's viewport (its width and height, the game's pixels).
    seen: [f32; 2],
    sun: Option<[f32; 3]>,
    lo: Option<[f32; 3]>,
    hi: Option<[f32; 3]>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct SamplerKey {
    mag: u8,
    min: u8,
    mip: u8,
    u: u8,
    v: u8,
    aniso: u8,
}

struct Gpu {
    /// Kept for the layers view's window (its own surface).
    instance: w::Instance,
    adapter: w::Adapter,
    /// The layers view (`WC3RUN_LAYERS`): made at the first present its
    /// window is there.
    layers: Option<super::layers::View>,
    layers_failed: bool,
    device: w::Device,
    queue: w::Queue,
    surface: std::sync::Arc<w::Surface<'static>>,
    /// What of this batch's uniforms moves till the game's next step.
    moves: Vec<between::Move>,
    /// The render thread: what's recorded is encoded and submitted there.
    out: render::Handle,
    config: w::SurfaceConfiguration,
    color: w::Texture,
    samples: u32,
    size: (u32, u32),
    bc: bool,
    wire: bool,
    layout: w::PipelineLayout,
    bgl1: w::BindGroupLayout,
    clear_layout: w::PipelineLayout,
    clear_shader: w::ShaderModule,
    clears: HashMap<(bool, bool), w::RenderPipeline>,
    shadow_layout: w::PipelineLayout,
    shadow_pipes: FastMap<ShadowKey, w::RenderPipeline>,
    world: World,
    /// The fog's textures (the game's fog of war and its shadows in one:
    /// the shadows taken out).
    fog: std::collections::HashSet<u32>,
    blit: w::RenderPipeline,
    shaders: HashMap<ShaderKey, w::ShaderModule>,
    meshes: skin::Meshes,
    pipes: FastMap<PipeKey, w::RenderPipeline>,
    samplers: FastMap<SamplerKey, w::Sampler>,
    groups: FastMap<([u64; 4], [SamplerKey; 4]), w::BindGroup>,
    texs: FastMap<u32, GTex>,
    bufs: FastMap<u32, GBuf>,
    white: GTex,
    stream: Vec<u8>,
    stream_buf: w::Buffer,
    uni: Vec<u8>,
    /// The copies into textures and static buffers since the last batch,
    /// submitted before it.
    up: Option<render::Upload>,
    /// The last uniform block of each kind put this batch: its offset in
    /// `uni` and length (compared there: no copy kept).
    last_u: Option<(u32, usize)>,
    last_l: Option<(u32, usize)>,
    last_p: Option<(u32, std::sync::Arc<Vec<f32>>)>,
    cmds: Vec<Cmd>,
    /// The same with every copy a draw of its own (`WC3RUN_INSTANCES=check`).
    apart: Vec<Cmd>,
    /// The cursor's draws, over everything (`transition`), and where it is.
    top: Vec<Cmd>,
    cursor: (f32, f32),
    /// What the script asked of the screen.
    orders: Vec<transition::Order>,
    batch: u64,
    batches: u32,
    /// Bytes written to the GPU this frame: streamed vertices and indices,
    /// uniforms, static buffers (`WC3RUN_FPS`).
    sent: [u64; 3],
    draws: u32,
    shot: Option<std::path::PathBuf>,
    /// Joining's words on the black (`join::waiting`): what they say, the
    /// texture they're on (the picture's size), its bind group as `blit`'s.
    waiting: Option<(String, w::Texture, w::BindGroup)>,
}

static GPU: Mutex<Option<Gpu>> = Mutex::new(None);
/// Nanoseconds this frame in `draw` (recording) and `submit` (encoding,
/// submitting), `WC3RUN_FPS`'s.
static SPENT: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// Adds the time from its making to its drop to `SPENT[k]`.
struct Spent(usize, std::time::Instant);

impl Drop for Spent {
    fn drop(&mut self) {
        SPENT[self.0].fetch_add(self.1.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }
}

static NEXT_TEX: AtomicU64 = AtomicU64::new(1);
static DUMP: AtomicBool = AtomicBool::new(false);
/// How many draws the last frame had (the game's own, not the cursor's).
pub static LAST_DRAWS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The next frame's draws dumped (`WC3RUN_SCRIPT`'s `dump`).
static DUMP_NEXT: AtomicBool = AtomicBool::new(false);

/// The next frame's draws written to the log, as `WC3RUN_DRAWDUMP`'s.
pub fn dump_next() {
    DUMP_NEXT.store(true, Ordering::Relaxed);
}

/// What was handed to the render thread done (before the process exits).
pub fn settle() {
    if let Ok(mut g) = GPU.try_lock()
        && let Some(g) = g.as_mut()
    {
        g.out.settle();
    }
}

fn with<R>(f: impl FnOnce(&mut Gpu) -> R) -> Option<R> {
    GPU.lock().unwrap().as_mut().map(f)
}

/// A device on a window: its surface, the back buffer's textures.
pub fn create(hwnd: u32) -> Result<(), String> {
    if GPU.lock().unwrap().is_some() {
        return Ok(());
    }
    let (handle, display, (pw, ph)) = host::window_handle(hwnd)?;
    // `WGPU_BACKEND` (gl, vulkan, metal, dx12) picks one: GL is tested so.
    // (`Backends::from_env` reads nothing: wgpu-types is built without std.)
    let backends = std::env::var("WGPU_BACKEND").ok().map(|v| w::Backends::from_comma_list(&v)).unwrap_or(w::Backends::METAL | w::Backends::VULKAN | w::Backends::DX12 | w::Backends::GL);
    log::info!("wgpu: backends {backends:?}");
    let instance = w::Instance::new(w::InstanceDescriptor {
        backends,
        display: Some(Box::new(RawDisplay(display))),
        ..w::InstanceDescriptor::new_without_display_handle()
    });
    let surface = unsafe { instance.create_surface_unsafe(w::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(display), raw_window_handle: handle }) }.map_err(|e| e.to_string())?;
    let adapter = pollster::block_on(instance.request_adapter(&w::RequestAdapterOptions { power_preference: w::PowerPreference::HighPerformance, compatible_surface: Some(&surface), force_fallback_adapter: false, apply_limit_buckets: false })).map_err(|e| e.to_string())?;
    let want = w::Features::TEXTURE_COMPRESSION_BC | w::Features::POLYGON_MODE_LINE;
    let want = if gpu_time::level() > 0 { want | w::Features::TIMESTAMP_QUERY } else { want };
    let features = adapter.features() & want;
    let (device, queue) = pollster::block_on(adapter.request_device(&w::DeviceDescriptor { label: Some("d3d8"), required_features: features, required_limits: adapter.limits(), ..Default::default() })).map_err(|e| e.to_string())?;
    device.on_uncaptured_error(std::sync::Arc::new(|e| log::error!("wgpu: {e}")));
    let caps = surface.get_capabilities(&adapter);
    let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
    let present_mode = if caps.present_modes.contains(&w::PresentMode::Immediate) { w::PresentMode::Immediate } else { w::PresentMode::AutoNoVsync };
    let config = w::SurfaceConfiguration {
        usage: w::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: pw,
        height: ph,
        present_mode,
        desired_maximum_frame_latency: 2,
        alpha_mode: caps.alpha_modes[0],
        view_formats: vec![],
        ..surface.get_default_config(&adapter, pw, ph).ok_or("no surface configuration")?
    };
    surface.configure(&device, &config);
    let can = |f: w::TextureFormat, n: u32| adapter.get_texture_format_features(f).flags.sample_count_supported(n);
    let samples = [8, 4, 2, 1].into_iter().find(|&n| n <= msaa_wanted().max(1) && can(COLOR, n) && can(DEPTH, n)).unwrap_or(1);
    log::info!("wgpu: {} ({:?}), surface {pw}x{ph} {format:?} {present_mode:?}, BC {}, MSAA {samples}, anisotropy {}", adapter.get_info().name, adapter.get_info().backend, features.contains(w::Features::TEXTURE_COMPRESSION_BC), aniso());

    let color = device.create_texture(&w::TextureDescriptor {
        label: Some("back buffer"),
        size: w::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: COLOR,
        usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_SRC | w::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let ms_view = (samples > 1).then(|| {
        device
            .create_texture(&w::TextureDescriptor {
                label: Some("back buffer, multisampled"),
                size: w::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: samples,
                dimension: w::TextureDimension::D2,
                format: COLOR,
                usage: w::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    });
    let depth = device.create_texture(&w::TextureDescriptor {
        label: Some("depth"),
        size: w::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: w::TextureDimension::D2,
        format: DEPTH,
        usage: w::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let color_view = color.create_view(&Default::default());
    let depth_view = depth.create_view(&Default::default());
    // What the water's reflections read: the depth from the camera, half
    // size, drawn by the frame's casters (the shadows' pipelines) as a
    // batch with water comes (reading the multisampled depth cost a
    // third of the frame: Metal unpacking it); every other draw a 1x1
    // stand-in.
    let half_depth = |label: &str, w: u32, h: u32| {
        device
            .create_texture(&w::TextureDescriptor {
                label: Some(label),
                size: w::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: w::TextureDimension::D2,
                format: SHADOW_FORMAT,
                usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
    };
    let depth_half = half_depth("depth for the reflections", (pw / 2).max(1), (ph / 2).max(1));
    let no_depth = half_depth("no depth", 1, 1);

    let uniform = |binding: u32, size: u64| w::BindGroupLayoutEntry {
        binding,
        visibility: w::ShaderStages::VERTEX_FRAGMENT,
        ty: w::BindingType::Buffer { ty: w::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: std::num::NonZeroU64::new(size) },
        count: None,
    };
    let bgl0 = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor { label: Some("uniforms"), entries: &[uniform(0, U_SIZE), uniform(1, L_SIZE), uniform(2, skin::P_SIZE)] });
    let mut e1 = Vec::new();
    for i in 0..4 {
        e1.push(w::BindGroupLayoutEntry {
            binding: i,
            visibility: w::ShaderStages::FRAGMENT,
            ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable: true }, view_dimension: w::TextureViewDimension::D2, multisampled: false },
            count: None,
        });
        e1.push(w::BindGroupLayoutEntry { binding: 4 + i, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Sampler(w::SamplerBindingType::Filtering), count: None });
    }
    let bgl1 = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor { label: Some("textures"), entries: &e1 });
    let bgl2 = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
        label: Some("shadow"),
        entries: &[
            w::BindGroupLayoutEntry {
                binding: 0,
                visibility: w::ShaderStages::VERTEX_FRAGMENT,
                ty: w::BindingType::Buffer { ty: w::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: std::num::NonZeroU64::new(S_SIZE) },
                count: None,
            },
            w::BindGroupLayoutEntry { binding: 1, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Depth, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None },
            w::BindGroupLayoutEntry { binding: 2, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Sampler(w::SamplerBindingType::Comparison), count: None },
            w::BindGroupLayoutEntry { binding: 3, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable: true }, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None },
            w::BindGroupLayoutEntry { binding: 4, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Sampler(w::SamplerBindingType::Filtering), count: None },
            w::BindGroupLayoutEntry { binding: 5, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable: false }, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None },
            w::BindGroupLayoutEntry { binding: 6, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable: true }, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None },
            w::BindGroupLayoutEntry { binding: 7, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Sampler(w::SamplerBindingType::Filtering), count: None },
            w::BindGroupLayoutEntry { binding: 8, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable: true }, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None },
            w::BindGroupLayoutEntry { binding: 9, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Sampler(w::SamplerBindingType::Filtering), count: None },
            w::BindGroupLayoutEntry { binding: 10, visibility: w::ShaderStages::VERTEX_FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Uint, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None },
            w::BindGroupLayoutEntry { binding: 11, visibility: w::ShaderStages::VERTEX_FRAGMENT, ty: w::BindingType::Buffer { ty: w::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: std::num::NonZeroU64::new(lights::SIZE) }, count: None },
            w::BindGroupLayoutEntry { binding: 12, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable: false }, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None },
        ],
    });
    let layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor { label: Some("d3d8"), bind_group_layouts: &[Some(&bgl0), Some(&bgl1), Some(&bgl2)], immediate_size: 0 });
    let bgl_s = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
        label: Some("shadow pass"),
        entries: &[w::BindGroupLayoutEntry {
            binding: 0,
            visibility: w::ShaderStages::VERTEX_FRAGMENT,
            ty: w::BindingType::Buffer { ty: w::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: std::num::NonZeroU64::new(S_SIZE) },
            count: None,
        }],
    });
    let shadow_layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor { label: Some("shadow"), bind_group_layouts: &[Some(&bgl0), Some(&bgl1), Some(&bgl_s)], immediate_size: 0 });
    let side = if shadows_on() { SHADOW } else { 1 };
    let shadow_view = device
        .create_texture(&w::TextureDescriptor {
            label: Some("shadow map"),
            size: w::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format: SHADOW_FORMAT,
            usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default());
    let s_buf = device.create_buffer(&w::BufferDescriptor { label: Some("shadow"), size: S_SIZE, usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST, mapped_at_creation: false });
    let compare_sampler = device.create_sampler(&w::SamplerDescriptor { label: Some("shadow"), mag_filter: w::FilterMode::Linear, min_filter: w::FilterMode::Linear, compare: Some(w::CompareFunction::LessEqual), ..Default::default() });
    let shadow_pass_group = device.create_bind_group(&w::BindGroupDescriptor { label: Some("shadow pass"), layout: &bgl_s, entries: &[w::BindGroupEntry { binding: 0, resource: s_buf.as_entire_binding() }] });
    let lamp_buf = device.create_buffer(&w::BufferDescriptor { label: Some("lamps"), size: LAMP_FACES as u64 * S_SIZE, usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST, mapped_at_creation: false });
    let lamp_groups = (0..LAMP_FACES as u64)
        .map(|i| {
            let resource = w::BindingResource::Buffer(w::BufferBinding { buffer: &lamp_buf, offset: i * S_SIZE, size: std::num::NonZeroU64::new(S_SIZE) });
            device.create_bind_group(&w::BindGroupDescriptor { label: Some("a lamp's face"), layout: &bgl_s, entries: &[w::BindGroupEntry { binding: 0, resource }] })
        })
        .collect();
    // The casters drawn from the camera (the reflections' depth).
    let cam_buf = device.create_buffer(&w::BufferDescriptor { label: Some("camera depth"), size: S_SIZE, usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST, mapped_at_creation: false });
    let cam_pass_group = device.create_bind_group(&w::BindGroupDescriptor { label: Some("camera depth"), layout: &bgl_s, entries: &[w::BindGroupEntry { binding: 0, resource: cam_buf.as_entire_binding() }] });
    let scene = device.create_texture(&w::TextureDescriptor {
        label: Some("the last picture with water"),
        size: w::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: COLOR,
        usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let scene_view = scene.create_view(&Default::default());
    let scene_sampler = device.create_sampler(&w::SamplerDescriptor { label: Some("scene"), mag_filter: w::FilterMode::Linear, min_filter: w::FilterMode::Linear, ..Default::default() });
    let waves = waves_texture(&device, &queue);
    let waves_sampler = device.create_sampler(&w::SamplerDescriptor {
        label: Some("waves"),
        address_mode_u: w::AddressMode::Repeat,
        address_mode_v: w::AddressMode::Repeat,
        mag_filter: w::FilterMode::Linear,
        min_filter: w::FilterMode::Linear,
        mipmap_filter: w::MipmapFilterMode::Linear,
        anisotropy_clamp: 8,
        ..Default::default()
    });
    // The ambient occlusion: from the camera's depth (`depth_half`), at
    // half its size; blurred into one of its size, which the world's
    // draws read.
    let ao_tex = |label: &str, k: u32, format: w::TextureFormat| {
        device
            .create_texture(&w::TextureDescriptor {
                label: Some(label),
                size: w::Extent3d { width: (pw / k).max(1), height: (ph / k).max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: w::TextureDimension::D2,
                format,
                usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
    };
    let ao_view = ao_tex("ambient occlusion", 4, w::TextureFormat::R8Unorm);
    // Its red the occlusion, its green the contact shadows.
    let ao_blur_view = ao_tex("ambient occlusion blurred", 2, w::TextureFormat::Rg8Unorm);
    let ao_buf = device.create_buffer(&w::BufferDescriptor { label: Some("ambient occlusion"), size: AO_SIZE, usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST, mapped_at_creation: false });
    let bgl_ao = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
        label: Some("ambient occlusion"),
        entries: &[
            w::BindGroupLayoutEntry { binding: 0, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Buffer { ty: w::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: std::num::NonZeroU64::new(AO_SIZE) }, count: None },
            w::BindGroupLayoutEntry { binding: 1, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable: false }, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None },
            w::BindGroupLayoutEntry { binding: 2, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable: false }, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None },
        ],
    });
    let ao_group = |label: &str, src: &w::TextureView| {
        device.create_bind_group(&w::BindGroupDescriptor {
            label: Some(label),
            layout: &bgl_ao,
            entries: &[
                w::BindGroupEntry { binding: 0, resource: ao_buf.as_entire_binding() },
                w::BindGroupEntry { binding: 1, resource: w::BindingResource::TextureView(&depth_half) },
                w::BindGroupEntry { binding: 2, resource: w::BindingResource::TextureView(src) },
            ],
        })
    };
    let ao_groups = [ao_group("ambient occlusion", &ao_blur_view), ao_group("ambient occlusion's blur", &ao_view)];
    let ao_layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor { label: Some("ambient occlusion"), bind_group_layouts: &[Some(&bgl_ao)], immediate_size: 0 });
    let ao_module = device.create_shader_module(w::ShaderModuleDescriptor { label: Some("ambient occlusion"), source: w::ShaderSource::Wgsl(AO_WGSL.into()) });
    let ao_pipes = [("fs_ao", w::TextureFormat::R8Unorm), ("fs_blur", w::TextureFormat::Rg8Unorm)].map(|(entry, format)| {
        device.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(&ao_layout),
            vertex: w::VertexState { module: &ao_module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(w::FragmentState { module: &ao_module, entry_point: Some(entry), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            multiview_mask: None,
            cache: None,
        })
    });
    let light_cells = device.create_texture(&w::TextureDescriptor {
        label: Some("lights' cells"),
        size: w::Extent3d { width: lights::WIDTH, height: lights::HEIGHT, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: w::TextureFormat::Rgba32Uint,
        usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let light_view = light_cells.create_view(&Default::default());
    let light_buf = device.create_buffer(&w::BufferDescriptor { label: Some("lights"), size: lights::SIZE, usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST, mapped_at_creation: false });
    // (None where its format can't be drawn to: GL.)
    let ranges = adapter.get_texture_format_features(w::TextureFormat::Rg32Float).allowed_usages.contains(w::TextureUsages::RENDER_ATTACHMENT).then(|| {
        let module = device.create_shader_module(w::ShaderModuleDescriptor { label: Some("the sun's map in short"), source: w::ShaderSource::Wgsl(RANGE_WGSL.into()) });
        let bgl = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("the sun's map in short"),
            entries: &[w::BindGroupLayoutEntry { binding: 0, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable: false }, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None }, w::BindGroupLayoutEntry { binding: 1, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Sampler(w::SamplerBindingType::NonFiltering), count: None }],
        });
        let each = device.create_sampler(&w::SamplerDescriptor { label: Some("each texel"), ..Default::default() });
        let layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor { label: Some("the sun's map in short"), bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let made = |entry: &str, less: u32, from: &w::TextureView| {
            let side = (side / less).max(1);
            let format = w::TextureFormat::Rg32Float;
            let view = device
                .create_texture(&w::TextureDescriptor {
                    label: Some("the sun's map in short"),
                    size: w::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: w::TextureDimension::D2,
                    format,
                    usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default());
            let group = device.create_bind_group(&w::BindGroupDescriptor { label: Some("the sun's map in short"), layout: &bgl, entries: &[w::BindGroupEntry { binding: 0, resource: w::BindingResource::TextureView(from) }, w::BindGroupEntry { binding: 1, resource: w::BindingResource::Sampler(&each) }] });
            let pipe = device.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: w::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(w::FragmentState { module: &module, entry_point: Some(entry), compilation_options: Default::default(), targets: &[Some(format.into())] }),
                multiview_mask: None,
                cache: None,
            });
            (view, group, pipe)
        };
        let four = made("fs_four", 4, &shadow_view);
        let around = made("fs_around", 8, &four.0);
        [four, around]
    });
    let group2 = |label: &str, depth: &w::TextureView| {
        device.create_bind_group(&w::BindGroupDescriptor {
            label: Some(label),
            layout: &bgl2,
            entries: &[
                w::BindGroupEntry { binding: 0, resource: s_buf.as_entire_binding() },
                w::BindGroupEntry { binding: 1, resource: w::BindingResource::TextureView(&shadow_view) },
                w::BindGroupEntry { binding: 2, resource: w::BindingResource::Sampler(&compare_sampler) },
                w::BindGroupEntry { binding: 3, resource: w::BindingResource::TextureView(&scene_view) },
                w::BindGroupEntry { binding: 4, resource: w::BindingResource::Sampler(&scene_sampler) },
                w::BindGroupEntry { binding: 5, resource: w::BindingResource::TextureView(depth) },
                w::BindGroupEntry { binding: 6, resource: w::BindingResource::TextureView(&waves) },
                w::BindGroupEntry { binding: 7, resource: w::BindingResource::Sampler(&waves_sampler) },
                w::BindGroupEntry { binding: 8, resource: w::BindingResource::TextureView(&ao_blur_view) },
                w::BindGroupEntry { binding: 9, resource: w::BindingResource::Sampler(&scene_sampler) },
                w::BindGroupEntry { binding: 10, resource: w::BindingResource::TextureView(&light_view) },
                w::BindGroupEntry { binding: 11, resource: light_buf.as_entire_binding() },
                w::BindGroupEntry { binding: 12, resource: w::BindingResource::TextureView(ranges.as_ref().map_or(&no_depth, |r| &r[1].0)) },
            ],
        })
    };
    let shadow_group = group2("shadow", &no_depth);
    let water_group = group2("water", &depth_half);
    let uni_buf = device.create_buffer(&w::BufferDescriptor { label: Some("uniforms"), size: UNIFORMS, usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST, mapped_at_creation: false });
    let stream_buf = device.create_buffer(&w::BufferDescriptor { label: Some("stream"), size: STREAM, usage: w::BufferUsages::VERTEX | w::BufferUsages::INDEX | w::BufferUsages::COPY_DST, mapped_at_creation: false });
    let binding = |b: u32, size: u64| w::BindGroupEntry { binding: b, resource: w::BindingResource::Buffer(w::BufferBinding { buffer: &uni_buf, offset: 0, size: std::num::NonZeroU64::new(size) }) };
    let group0 = device.create_bind_group(&w::BindGroupDescriptor { label: Some("uniforms"), layout: &bgl0, entries: &[binding(0, U_SIZE), binding(1, L_SIZE), binding(2, skin::P_SIZE)] });

    let clear_bgl = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor { label: Some("clear"), entries: &[uniform(0, 32)] });
    let clear_layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor { label: Some("clear"), bind_group_layouts: &[Some(&clear_bgl)], immediate_size: 0 });
    let clear_group = device.create_bind_group(&w::BindGroupDescriptor { label: Some("clear"), layout: &clear_bgl, entries: &[binding(0, 32)] });
    let clear_shader = device.create_shader_module(w::ShaderModuleDescriptor { label: Some("clear"), source: w::ShaderSource::Wgsl(CLEAR_WGSL.into()) });
    // The depth cleared again where it's marked, the mark taken off.
    let unveil = device.create_render_pipeline(&w::RenderPipelineDescriptor {
        label: Some("unveil"),
        layout: Some(&clear_layout),
        vertex: w::VertexState { module: &clear_shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: Some(w::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(w::CompareFunction::Always),
            stencil: marked(w::CompareFunction::Equal, w::StencilOperation::Zero),
            bias: Default::default(),
        }),
        multisample: w::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(w::FragmentState {
            module: &clear_shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(w::ColorTargetState { format: COLOR, blend: None, write_mask: w::ColorWrites::empty() })],
        }),
        multiview_mask: None,
        cache: None,
    });

    let blit_bgl = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
        label: Some("blit"),
        entries: &[w::BindGroupLayoutEntry {
            binding: 0,
            visibility: w::ShaderStages::FRAGMENT,
            ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable: false }, view_dimension: w::TextureViewDimension::D2, multisampled: false },
            count: None,
        }],
    });
    let blit_layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor { label: Some("blit"), bind_group_layouts: &[Some(&blit_bgl)], immediate_size: 0 });
    let blit_shader = device.create_shader_module(w::ShaderModuleDescriptor { label: Some("blit"), source: w::ShaderSource::Wgsl(blit_wgsl(sharpen()).into()) });
    let blit = device.create_render_pipeline(&w::RenderPipelineDescriptor {
        label: Some("blit"),
        layout: Some(&blit_layout),
        vertex: w::VertexState { module: &blit_shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(w::FragmentState { module: &blit_shader, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
        multiview_mask: None,
        cache: None,
    });
    let blit_group = device.create_bind_group(&w::BindGroupDescriptor { label: Some("blit"), layout: &blit_bgl, entries: &[w::BindGroupEntry { binding: 0, resource: w::BindingResource::TextureView(&color_view) }] });

    let white_tex = device.create_texture(&w::TextureDescriptor {
        label: Some("white"),
        size: w::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: w::TextureFormat::Bgra8Unorm,
        usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(w::TexelCopyTextureInfo { texture: &white_tex, mip_level: 0, origin: w::Origin3d::ZERO, aspect: w::TextureAspect::All }, &[255; 4], w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: None }, w::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
    let white = GTex { view: white_tex.create_view(&Default::default()), id: 0, size: (1, 1, 1, 0), batch: 0 };

    let belt = w::util::StagingBelt::new(device.clone(), 8 << 20);
    let surface = std::sync::Arc::new(surface);
    let out = render::start(render::Out {
        between: Default::default(),
        begun: false,
        times: gpu_time::Times::new(&device, &queue),
        outdated: Default::default(),
        device: device.clone(),
        queue: queue.clone(),
        surface: surface.clone(),
        color: color.clone(),
        size: (pw, ph),
        blit: blit.clone(),
        stream_buf: stream_buf.clone(),
        belt,
        ms_view,
        depth_view,
        group0,
        clear_group,
        shadow_view,
        ranges,
        unveil,
        lamp_buf,
        lamp_groups,
        scene,
        shadow_group,
        water_group,
        depth_half,
        ao_view,
        ao_blur_view,
        ao_buf,
        ao_groups,
        ao_pipes,
        cam_buf,
        cam_pass_group,
        shadow_pass_group,
        s_buf,
        light_cells,
        light_buf,
        uni_buf,
        blit_group,
        color_view,
        screen: transition::Screen::new(&device, samples),
    });
    *GPU.lock().unwrap() = Some(Gpu {
        instance,
        adapter,
        layers: None,
        layers_failed: false,
        bc: features.contains(w::Features::TEXTURE_COMPRESSION_BC),
        wire: features.contains(w::Features::POLYGON_MODE_LINE),
        device,
        queue,
        surface,
        out,
        config,
        color,
        samples,
        size: (pw, ph),
        layout,
        bgl1,
        clear_layout,
        clear_shader,
        clears: HashMap::new(),
        shadow_layout,
        shadow_pipes: FastMap::default(),
        world: World::default(),
        moves: Vec::new(),
        fog: Default::default(),
        blit,
        shaders: HashMap::new(),
        meshes: Default::default(),
        pipes: FastMap::default(),
        samplers: FastMap::default(),
        groups: FastMap::default(),
        texs: FastMap::default(),
        bufs: FastMap::default(),
        white,
        stream: Vec::with_capacity(STREAM as usize),
        stream_buf,
        uni: Vec::with_capacity(UNIFORMS as usize),
        up: None,
        last_u: None,
        last_l: None,
        last_p: None,
        cmds: Vec::new(),
        apart: Vec::new(),
        top: Vec::new(),
        cursor: (0.0, 0.0),
        orders: Vec::new(),
        batch: 1,
        batches: 0,
        sent: [0; 3],
        draws: 0,
        shot: None,
        waiting: None,
    });
    host::set_shot_hook(|path| {
        with(|g| g.shot = Some(path.to_path_buf()));
    });
    Ok(())
}

/// A texture's or a buffer's GPU copy dropped (the object released: its
/// address may be another's next).
pub fn forget(at: u32) {
    with(|g| {
        g.texs.remove(&at);
        g.bufs.remove(&at);
        g.fog.remove(&at);
    });
}

impl Gpu {
    /// The batch handed to the render thread (`render`), with what comes
    /// after it.
    fn submit(&mut self, end: Option<render::End>) {
        pad4(&mut self.stream);
        pad4(&mut self.uni);
        self.sent[0] += self.stream.len() as u64;
        self.sent[1] += self.uni.len() as u64;
        let (stream, uni) = self.out.buffers();
        let job = render::Job {
            cmds: std::mem::take(&mut self.cmds),
            apart: std::mem::take(&mut self.apart),
            top: std::mem::take(&mut self.top),
            cursor: self.cursor,
            orders: std::mem::take(&mut self.orders),
            world: std::mem::take(&mut self.world),
            lights: lights::take(),
            stream: std::mem::replace(&mut self.stream, stream),
            uni: std::mem::replace(&mut self.uni, uni),
            up: self.up.take(),
            moves: std::mem::take(&mut self.moves),
            taken: end.as_ref().and_then(|_| crate::game::smooth::taken()),
            end,
        };
        self.out.send(job);
        self.last_u = None;
        self.last_l = None;
        self.last_p = None;
        self.batch += 1;
        self.batches += 1;
    }

    /// The copies before the next batch: their encoder and staging belt.
    fn uploads(&mut self) -> &mut render::Upload {
        let (out, device) = (&mut self.out, &self.device);
        self.up.get_or_insert_with(|| out.upload(device))
    }

    fn flush(&mut self) {
        if !self.cmds.is_empty() || !self.top.is_empty() {
            self.submit(None);
        }
    }

    /// A draw recorded: the cursor's apart (`transition`).
    fn record(&mut self, c: Cmd) {
        if transition::is_cursor() {
            let (at, s) = (host::cursor(), host::scale() as f32);
            self.cursor = (at.0 as f32 * s, at.1 as f32 * s);
            self.top.push(c);
        } else {
            if instances() == Instances::Check {
                self.apart.push(c.clone());
            }
            self.cmds.push(c);
        }
    }

    /// Bytes put in the stream (4-aligned): their offset.
    fn put(&mut self, bytes: &[u8]) -> u64 {
        if self.stream.len() + bytes.len() + 4 > STREAM as usize {
            self.flush();
        }
        pad4(&mut self.stream);
        let at = self.stream.len() as u64;
        self.stream.extend_from_slice(bytes);
        at
    }

    /// Vertices put in the stream at a multiple of their stride: the first's
    /// number there. The stream is bound once at 0 (a draw says where its
    /// vertices are by its first or base vertex, not by the binding's
    /// offset: one binding for every draw of the batch).
    fn put_vertices(&mut self, bytes: &[u8], stride: u32) -> u32 {
        let stride = stride.max(4) as usize;
        if self.stream.len() + bytes.len() + stride + 4 > STREAM as usize {
            self.flush();
        }
        let pad = (stride - self.stream.len() % stride) % stride;
        self.stream.resize(self.stream.len() + pad, 0);
        let at = self.stream.len();
        self.stream.extend_from_slice(bytes);
        (at / stride) as u32
    }

    /// A uniform block put (the previous one again if the same): its
    /// offset.
    fn uniform(&mut self, b: &[u8], lights: bool) -> u32 {
        let last = if lights { self.last_l } else { self.last_u };
        if let Some((at, len)) = last
            && len == b.len() && &self.uni[at as usize..at as usize + len] == b {
                return at;
            }
        let at = self.uni.len() as u32;
        self.uni.extend_from_slice(b);
        let size = if lights { L_SIZE } else { U_SIZE };
        self.uni.resize(at as usize + size as usize, 0);
        *(if lights { &mut self.last_l } else { &mut self.last_u }) = Some((at, b.len()));
        at
    }

    fn room_stream(&mut self, bytes: u64) {
        if self.stream.len() as u64 + bytes + 8 > STREAM {
            self.flush();
        }
    }

    fn room(&mut self, uniforms: u64) {
        if self.uni.len() as u64 + uniforms > UNIFORMS {
            self.flush();
        }
    }

    /// A texture of the game's fog of war (`upload`: its shadows left out):
    /// anew if it wasn't known as one.
    fn fog_texture(&mut self, at: u32) {
        if self.fog.insert(at) {
            res::with(at, |o| {
                if let Obj::Texture(t) = o {
                    t.dirty = true;
                }
            });
        }
    }

    /// The textures' group; `views` those of `ids`.
    fn group(&mut self, ids: [u64; 4], samplers: [SamplerKey; 4], views: &[w::TextureView]) -> w::BindGroup {
        let k = (ids, samplers);
        if let Some(b) = self.groups.get(&k) {
            return b.clone();
        }
        if self.groups.len() > 4096 {
            self.groups.clear();
        }
        let smp: Vec<w::Sampler> = samplers.iter().map(|&k| self.sampler(k)).collect();
        let mut e = Vec::new();
        for (i, v) in views.iter().enumerate().take(4) {
            e.push(w::BindGroupEntry { binding: i as u32, resource: w::BindingResource::TextureView(v) });
        }
        for (i, s) in smp.iter().enumerate().take(4) {
            e.push(w::BindGroupEntry { binding: 4 + i as u32, resource: w::BindingResource::Sampler(s) });
        }
        let b = self.device.create_bind_group(&w::BindGroupDescriptor { label: None, layout: &self.bgl1, entries: &e });
        // Groups of the white texture only (id 0) aren't kept by an id
        // another texture could take: ids are never reused.
        self.groups.insert(k, b.clone());
        b
    }

    /// A texture's view, uploaded first if it changed.
    fn texture(&mut self, at: u32) -> Option<(u64, w::TextureView)> {
        let used = self.texs.get(&at).map(|t| t.batch == self.batch).unwrap_or(false);
        let dirty = res::with(at, |o| if let Obj::Texture(t) = o { Some(t.dirty) } else { None }).flatten()?;
        if dirty && used {
            self.flush();
        }
        if dirty {
            let bc = self.bc;
            let fog = self.fog.contains(&at);
            self.uploads();
            let device = &self.device;
            let up = self.up.as_mut().expect("made");
            let texs = &self.texs;
            let made = res::with(at, |o| {
                let Obj::Texture(t) = o else { return None };
                t.dirty = false;
                let l0 = &t.levels[0];
                let native = bc && is_dxt(t.fmt) && l0.w % 4 == 0 && l0.h % 4 == 0;
                let size = (l0.w, l0.h, t.levels.len() as u32, t.fmt);
                Some((size, upload(device, &mut up.belt, &mut up.enc, t, native && !fog, fog, texs.get(&at).filter(|g| g.size == size))))
            })
            .flatten();
            if let Some((size, Some(view))) = made {
                let id = NEXT_TEX.fetch_add(1, Ordering::Relaxed);
                self.texs.insert(at, GTex { view, id, size, batch: 0 });
            } else if let Some((_, None)) = made {
                // Uploaded into the one there.
            }
        }
        let b = self.batch;
        let t = self.texs.get_mut(&at)?;
        t.batch = b;
        Some((t.id, t.view.clone()))
    }

    fn sampler(&mut self, k: SamplerKey) -> w::Sampler {
        if let Some(s) = self.samplers.get(&k) {
            return s.clone();
        }
        let f = |x: u8| {
            if x >= 2 {
                w::FilterMode::Linear
            } else {
                w::FilterMode::Nearest
            }
        };
        let a = |x: u8| match x {
            2 => w::AddressMode::MirrorRepeat,
            3 | 4 => w::AddressMode::ClampToEdge,
            _ => w::AddressMode::Repeat,
        };
        // Linear both ways: anisotropic (as much as asked, at least
        // WC3RUN_ANISO), its mipmaps linear too (wgpu's condition).
        let linear = k.mag >= 2 && k.min >= 2;
        let an = if linear { (k.aniso as u16).clamp(1, 16).max(aniso()) } else { 1 };
        let s = self.device.create_sampler(&w::SamplerDescriptor {
            label: None,
            address_mode_u: a(k.u),
            address_mode_v: a(k.v),
            address_mode_w: w::AddressMode::Repeat,
            mag_filter: f(k.mag),
            min_filter: f(k.min),
            mipmap_filter: if k.mip >= 2 || an > 1 { w::MipmapFilterMode::Linear } else { w::MipmapFilterMode::Nearest },
            lod_min_clamp: 0.0,
            lod_max_clamp: if k.mip == 0 { 0.0 } else { 32.0 },
            compare: None,
            anisotropy_clamp: an,
            border_color: None,
        });
        self.samplers.insert(k, s.clone());
        s
    }

    fn shader(&mut self, k: ShaderKey) -> w::ShaderModule {
        if let Some(s) = self.shaders.get(&k) {
            return s.clone();
        }
        let src = shader_source(k);
        if std::env::var_os("WC3RUN_WGSL").is_some() {
            log::info!("shader for fvf {:#x}:\n{src}", k.fvf);
        }
        let module = w::ShaderModuleDescriptor { label: Some("ffp"), source: w::ShaderSource::Wgsl(src.into()) };
        let s = if k.spare {
            // SAFETY: its loops all end by a count, its indices are in
            // their arrays: stages under 4, lights under 8 and 255 (255 in
            // a cell is none), a cell in its grid, copies under `COPIES`,
            // bones a byte. (The checks, a counter in every loop and a
            // clamp at every index, cost 2 ms of a busy frame's 16.)
            unsafe { self.device.create_shader_module_trusted(module, w::ShaderRuntimeChecks::unchecked()) }
        } else {
            self.device.create_shader_module(module)
        };
        self.shaders.insert(k, s.clone());
        s
    }

    fn pipeline(&mut self, k: PipeKey) -> w::RenderPipeline {
        if let Some(p) = self.pipes.get(&k) {
            return p.clone();
        }
        let module = self.shader(ShaderKey { fvf: k.fvf, flat: k.flat, by: Moved::of(k.skinned, k.copies), spare: k.spare, one: k.one });
        let attrs = Layout::of(k.fvf).attributes(k.skinned);
        let blend = blend_state(k.blend);
        let topology = match k.topology {
            1 => w::PrimitiveTopology::PointList,
            2 => w::PrimitiveTopology::LineList,
            3 => w::PrimitiveTopology::LineStrip,
            5 => w::PrimitiveTopology::TriangleStrip,
            _ => w::PrimitiveTopology::TriangleList,
        };
        let strip = topology.is_strip().then_some(()).and(match k.strip {
            1 => Some(w::IndexFormat::Uint16),
            2 => Some(w::IndexFormat::Uint32),
            _ => None,
        });
        let target = [Some(w::ColorTargetState { format: COLOR, blend: if k.first == First::No { blend } else { None }, write_mask: if k.first == First::No { w::ColorWrites::from_bits_truncate(mask_bits(k.mask)) } else { w::ColorWrites::empty() } })];
        let p = self.device.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("ffp"),
            layout: Some(&self.layout),
            vertex: w::VertexState {
                module: &module,
                entry_point: Some(if k.first == First::No { "vs" } else { "vs_first" }),
                compilation_options: Default::default(),
                buffers: &[Some(w::VertexBufferLayout { array_stride: k.stride as u64, step_mode: w::VertexStepMode::Vertex, attributes: &attrs })],
            },
            primitive: w::PrimitiveState {
                topology,
                strip_index_format: strip,
                front_face: w::FrontFace::Cw,
                cull_mode: match k.cull {
                    2 => Some(w::Face::Front),
                    3 => Some(w::Face::Back),
                    _ => None,
                },
                unclipped_depth: false,
                polygon_mode: if k.wire && self.wire { w::PolygonMode::Line } else { w::PolygonMode::Fill },
                conservative: false,
            },
            depth_stencil: Some(w::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(k.zwrite && k.first != First::Veil),
                depth_compare: Some(compare(k.zfunc)),
                stencil: if k.first == First::Veil { marked(w::CompareFunction::Always, w::StencilOperation::Replace) } else { Default::default() },
                bias: w::DepthBiasState { constant: -(k.bias as i32), slope_scale: 0.0, clamp: 0.0 },
            }),
            multisample: w::MultisampleState { count: self.samples, alpha_to_coverage_enabled: k.a2c && self.samples > 1 && k.first == First::No, ..Default::default() },
            fragment: Some(w::FragmentState {
                module: &module,
                entry_point: Some(match k {
                    PipeKey { first: First::Solid, .. } => "fs_solid",
                    PipeKey { first: First::Whole, .. } => "fs_first",
                    PipeKey { first: First::Veil, .. } => "fs_veil",
                    PipeKey { look: true, .. } => "fs_look",
                    PipeKey { water: true, .. } => "fs_water",
                    _ => "fs",
                }),
                compilation_options: Default::default(),
                targets: &target,
            }),
            multiview_mask: None,
            cache: None,
        });
        self.pipes.insert(k, p.clone());
        p
    }

    fn clear_pipeline(&mut self, color: bool, depth: bool) -> w::RenderPipeline {
        if let Some(p) = self.clears.get(&(color, depth)) {
            return p.clone();
        }
        let p = self.device.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("clear"),
            layout: Some(&self.clear_layout),
            vertex: w::VertexState { module: &self.clear_shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: Some(w::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(depth),
                depth_compare: Some(w::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: w::MultisampleState { count: self.samples, ..Default::default() },
            fragment: Some(w::FragmentState {
                module: &self.clear_shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(w::ColorTargetState { format: COLOR, blend: None, write_mask: if color { w::ColorWrites::ALL } else { w::ColorWrites::empty() } })],
            }),
            multiview_mask: None,
            cache: None,
        });
        self.clears.insert((color, depth), p.clone());
        p
    }

    /// A caster's pipeline in the shadow pass: its vertices as the
    /// picture's, depth only (biased by its slope), both faces, the alpha
    /// test's holes kept (leaves).
    fn shadow_pipeline(&mut self, k: ShadowKey) -> w::RenderPipeline {
        if let Some(p) = self.shadow_pipes.get(&k) {
            return p.clone();
        }
        let module = self.shader(ShaderKey { fvf: k.fvf, flat: false, by: Moved::of(k.skinned, k.copies), spare: spare() != Spare::Off, one: None });
        let attrs = Layout::of(k.fvf).attributes(k.skinned);
        let topology = match k.topology {
            5 => w::PrimitiveTopology::TriangleStrip,
            _ => w::PrimitiveTopology::TriangleList,
        };
        let strip = (topology == w::PrimitiveTopology::TriangleStrip).then_some(()).and(match k.strip {
            1 => Some(w::IndexFormat::Uint16),
            2 => Some(w::IndexFormat::Uint32),
            _ => None,
        });
        let p = self.device.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&self.shadow_layout),
            vertex: w::VertexState {
                module: &module,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &[Some(w::VertexBufferLayout { array_stride: k.stride as u64, step_mode: w::VertexStepMode::Vertex, attributes: &attrs })],
            },
            primitive: w::PrimitiveState { topology, strip_index_format: strip, front_face: w::FrontFace::Cw, cull_mode: None, unclipped_depth: false, polygon_mode: w::PolygonMode::Fill, conservative: false },
            depth_stencil: Some(w::DepthStencilState {
                format: SHADOW_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(w::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: w::DepthBiasState { constant: 0, slope_scale: 1.5, clamp: 0.0 },
            }),
            multisample: Default::default(),
            fragment: Some(w::FragmentState { module: &module, entry_point: Some("fs_shadow"), compilation_options: Default::default(), targets: &[] }),
            multiview_mask: None,
            cache: None,
        });
        self.shadow_pipes.insert(k, p.clone());
        p
    }

    /// A rectangle of the back buffer's pixels in the target's, inside it.
    fn rect(&self, x: f32, y: f32, wd: f32, ht: f32) -> (f32, f32, f32, f32) {
        let s = host::scale() as f32;
        let (tw, th) = (self.size.0 as f32, self.size.1 as f32);
        let x0 = (x * s).clamp(0.0, tw);
        let y0 = (y * s).clamp(0.0, th);
        let x1 = ((x + wd) * s).clamp(x0, tw);
        let y1 = ((y + ht) * s).clamp(y0, th);
        (x0, y0, x1 - x0, y1 - y0)
    }
}

/// What a render pass has set: each set again only when it changes (a
/// busy frame's ~1500 draws mostly share their pipeline, textures,
/// buffers and viewport with the one before).
#[derive(Default)]
struct Bound {
    pipe: Option<w::RenderPipeline>,
    g0: Option<(u32, u32, u32)>,
    g1: Option<w::BindGroup>,
    g2: Option<w::BindGroup>,
    vb: Option<(w::Buffer, u64)>,
    ib: Option<(w::Buffer, u64, w::IndexFormat)>,
    viewport: Option<[f32; 6]>,
}

impl Bound {
    fn pipeline(&mut self, p: &mut w::RenderPass<'_>, pipe: &w::RenderPipeline) {
        if self.pipe.as_ref() != Some(pipe) {
            p.set_pipeline(pipe);
            self.pipe = Some(pipe.clone());
        }
    }

    /// The draw's bind groups: its uniforms' offsets in `group0`, its
    /// textures, the pass's own third.
    fn groups(&mut self, p: &mut w::RenderPass<'_>, group0: &w::BindGroup, d: &DrawCmd, third: &w::BindGroup) {
        if self.g0 != Some((d.uo, d.lo, d.po)) {
            p.set_bind_group(0, group0, &[d.uo, d.lo, d.po]);
            self.g0 = Some((d.uo, d.lo, d.po));
        }
        if self.g1.as_ref() != Some(&d.group) {
            p.set_bind_group(1, &d.group, &[]);
            self.g1 = Some(d.group.clone());
        }
        if self.g2.as_ref() != Some(third) {
            p.set_bind_group(2, third, &[]);
            self.g2 = Some(third.clone());
        }
    }

    fn viewport(&mut self, p: &mut w::RenderPass<'_>, v: [f32; 6], (sw, sh): (u32, u32)) {
        if self.viewport != Some(v) {
            let [x, y, wd, ht, zn, zf] = v;
            p.set_viewport(x, y, wd, ht, zn, zf);
            p.set_scissor_rect(0, 0, sw, sh);
            self.viewport = Some(v);
        }
    }

    /// Something else set them (a clear's draws): set again next.
    fn forget(&mut self) {
        *self = Bound::default();
    }

    /// The draw's copies `which` (one: 0..1).
    fn draw(&mut self, p: &mut w::RenderPass<'_>, d: &DrawCmd, which: std::ops::Range<u32>) {
        self.draw_some(p, d, d.first..d.first + d.count, which);
    }

    /// Some of its vertices (or indices).
    fn draw_some(&mut self, p: &mut w::RenderPass<'_>, d: &DrawCmd, some: std::ops::Range<u32>, which: std::ops::Range<u32>) {
        if self.vb.as_ref() != Some(&d.vbuf) {
            p.set_vertex_buffer(0, d.vbuf.0.slice(d.vbuf.1..));
            self.vb = Some(d.vbuf.clone());
        }
        match &d.ibuf {
            Some(ib) => {
                if self.ib.as_ref() != Some(ib) {
                    p.set_index_buffer(ib.0.slice(ib.1..), ib.2);
                    self.ib = Some(ib.clone());
                }
                p.draw_indexed(some, d.base, which);
            }
            None => p.draw(some, which),
        }
    }
}

/// D3D's blending (`[enabled, src, dst, op]`, the render states) as wgpu's.
pub(super) fn blend_state(blend: [u8; 4]) -> Option<w::BlendState> {
    let factor = |b: u8| match b {
        1 => w::BlendFactor::Zero,
        2 => w::BlendFactor::One,
        3 => w::BlendFactor::Src,
        4 => w::BlendFactor::OneMinusSrc,
        5 | 12 => w::BlendFactor::SrcAlpha,
        6 | 13 => w::BlendFactor::OneMinusSrcAlpha,
        7 => w::BlendFactor::DstAlpha,
        8 => w::BlendFactor::OneMinusDstAlpha,
        9 => w::BlendFactor::Dst,
        10 => w::BlendFactor::OneMinusDst,
        11 => w::BlendFactor::SrcAlphaSaturated,
        _ => w::BlendFactor::One,
    };
    (blend[0] != 0).then(|| {
        let (mut src, mut dst) = (factor(blend[1]), factor(blend[2]));
        if blend[1] == 12 {
            (src, dst) = (w::BlendFactor::SrcAlpha, w::BlendFactor::OneMinusSrcAlpha);
        } else if blend[1] == 13 {
            (src, dst) = (w::BlendFactor::OneMinusSrcAlpha, w::BlendFactor::SrcAlpha);
        }
        let operation = match blend[3] {
            2 => w::BlendOperation::Subtract,
            3 => w::BlendOperation::ReverseSubtract,
            4 => w::BlendOperation::Min,
            5 => w::BlendOperation::Max,
            _ => w::BlendOperation::Add,
        };
        if matches!(operation, w::BlendOperation::Min | w::BlendOperation::Max) {
            (src, dst) = (w::BlendFactor::One, w::BlendFactor::One);
        }
        let c = w::BlendComponent { src_factor: src, dst_factor: dst, operation };
        w::BlendState { color: c, alpha: c }
    })
}

/// A 4x4 matrix (D3D's: row vectors, rows stored first) inverted.
fn invert(m: &[f32; 16]) -> Option<[f32; 16]> {
    let m: [f64; 16] = m.map(|x| x as f64);
    let mut inv = [0f64; 16];
    inv[0] = m[5] * m[10] * m[15] - m[5] * m[11] * m[14] - m[9] * m[6] * m[15] + m[9] * m[7] * m[14] + m[13] * m[6] * m[11] - m[13] * m[7] * m[10];
    inv[4] = -m[4] * m[10] * m[15] + m[4] * m[11] * m[14] + m[8] * m[6] * m[15] - m[8] * m[7] * m[14] - m[12] * m[6] * m[11] + m[12] * m[7] * m[10];
    inv[8] = m[4] * m[9] * m[15] - m[4] * m[11] * m[13] - m[8] * m[5] * m[15] + m[8] * m[7] * m[13] + m[12] * m[5] * m[11] - m[12] * m[7] * m[9];
    inv[12] = -m[4] * m[9] * m[14] + m[4] * m[10] * m[13] + m[8] * m[5] * m[14] - m[8] * m[6] * m[13] - m[12] * m[5] * m[10] + m[12] * m[6] * m[9];
    inv[1] = -m[1] * m[10] * m[15] + m[1] * m[11] * m[14] + m[9] * m[2] * m[15] - m[9] * m[3] * m[14] - m[13] * m[2] * m[11] + m[13] * m[3] * m[10];
    inv[5] = m[0] * m[10] * m[15] - m[0] * m[11] * m[14] - m[8] * m[2] * m[15] + m[8] * m[3] * m[14] + m[12] * m[2] * m[11] - m[12] * m[3] * m[10];
    inv[9] = -m[0] * m[9] * m[15] + m[0] * m[11] * m[13] + m[8] * m[1] * m[15] - m[8] * m[3] * m[13] - m[12] * m[1] * m[11] + m[12] * m[3] * m[9];
    inv[13] = m[0] * m[9] * m[14] - m[0] * m[10] * m[13] - m[8] * m[1] * m[14] + m[8] * m[2] * m[13] + m[12] * m[1] * m[10] - m[12] * m[2] * m[9];
    inv[2] = m[1] * m[6] * m[15] - m[1] * m[7] * m[14] - m[5] * m[2] * m[15] + m[5] * m[3] * m[14] + m[13] * m[2] * m[7] - m[13] * m[3] * m[6];
    inv[6] = -m[0] * m[6] * m[15] + m[0] * m[7] * m[14] + m[4] * m[2] * m[15] - m[4] * m[3] * m[14] - m[12] * m[2] * m[7] + m[12] * m[3] * m[6];
    inv[10] = m[0] * m[5] * m[15] - m[0] * m[7] * m[13] - m[4] * m[1] * m[15] + m[4] * m[3] * m[13] + m[12] * m[1] * m[7] - m[12] * m[3] * m[5];
    inv[14] = -m[0] * m[5] * m[14] + m[0] * m[6] * m[13] + m[4] * m[1] * m[14] - m[4] * m[2] * m[13] - m[12] * m[1] * m[6] + m[12] * m[2] * m[5];
    inv[3] = -m[1] * m[6] * m[11] + m[1] * m[7] * m[10] + m[5] * m[2] * m[11] - m[5] * m[3] * m[10] - m[9] * m[2] * m[7] + m[9] * m[3] * m[6];
    inv[7] = m[0] * m[6] * m[11] - m[0] * m[7] * m[10] - m[4] * m[2] * m[11] + m[4] * m[3] * m[10] + m[8] * m[2] * m[7] - m[8] * m[3] * m[6];
    inv[11] = -m[0] * m[5] * m[11] + m[0] * m[7] * m[9] + m[4] * m[1] * m[11] - m[4] * m[3] * m[9] - m[8] * m[1] * m[7] + m[8] * m[3] * m[5];
    inv[15] = m[0] * m[5] * m[10] - m[0] * m[6] * m[9] - m[4] * m[1] * m[10] + m[4] * m[2] * m[9] + m[8] * m[1] * m[6] - m[8] * m[2] * m[5];
    let det = m[0] * inv[0] + m[1] * inv[4] + m[2] * inv[8] + m[3] * inv[12];
    if det.abs() < 1e-30 {
        return None;
    }
    Some(inv.map(|x| (x / det) as f32))
}

/// Above the ground's highest point, how far a caster may stand and still
/// shadow it (a tree's top, a building's).
const CASTERS_ABOVE: f32 = 3000.0;

/// The sun's view of what the camera sees of the ground: an orthographic
/// projection along the sun (D3D's matrix: x, y to -1..1, depth to 0..1),
/// and its depth's length. What the camera sees: its frustum's corner
/// rays cut at the ground's lowest and highest heights, inside the
/// ground's bounds; the depth from the casters above it. Its pixels on a
/// grid of their own size (still while the camera moves).
fn light_space(w: &World) -> Option<([f32; 16], f32)> {
    let (cam, sun, lo, hi) = (w.camera?, w.sun?, w.lo?, w.hi?);
    let inv = invert(&cam)?;
    let at = |x: f32, y: f32, z: f32| -> [f32; 3] {
        let v = [x, y, z, 1.0];
        let r: [f32; 4] = std::array::from_fn(|j| (0..4).map(|i| v[i] * inv[i * 4 + j]).sum());
        [r[0] / r[3], r[1] / r[3], r[2] / r[3]]
    };
    let mut pts = Vec::with_capacity(8);
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (n, f) = (at(x, y, 0.0), at(x, y, 1.0));
        for z in [lo[2], hi[2]] {
            let dz = f[2] - n[2];
            let t = if dz.abs() > 1e-6 { ((z - n[2]) / dz).clamp(0.0, 1.0) } else { 1.0 };
            let p: [f32; 3] = std::array::from_fn(|i| n[i] + t * (f[i] - n[i]));
            pts.push([p[0].clamp(lo[0], hi[0]), p[1].clamp(lo[1], hi[1]), p[2]]);
        }
    }
    let len = (sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]).sqrt();
    if len < 1e-6 {
        return None;
    }
    let f = sun.map(|x| x / len);
    let up = if f[2].abs() > 0.99 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let norm = |a: [f32; 3]| {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        a.map(|x| x / l)
    };
    let r = norm(cross(up, f));
    let u = cross(f, r);
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (mut x0, mut x1, mut y0, mut y1, mut z0, mut z1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for p in &pts {
        let (x, y, z) = (dot(*p, r), dot(*p, u), dot(*p, f));
        (x0, x1, y0, y1, z0, z1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y), z0.min(z), z1.max(z));
    }
    // Casters above the ground stand toward the sun (a smaller depth).
    z0 -= CASTERS_ABOVE;
    z1 += 64.0;
    let side = ((x1 - x0).max(y1 - y0) / 256.0).ceil().max(1.0) * 256.0;
    let texel = side / SHADOW as f32;
    let snap = |c: f32| ((c - side / 2.0) / texel).floor() * texel;
    let (ox, oy) = (snap((x0 + x1) / 2.0), snap((y0 + y1) / 2.0));
    let depth = z1 - z0;
    let (sx, sz) = (2.0 / side, 1.0 / depth);
    // p * M: X = (p.r - ox) * sx - 1, Y = (p.u - oy) * sx - 1, Z = (p.f - z0) * sz.
    let m = [
        r[0] * sx,
        u[0] * sx,
        f[0] * sz,
        0.0, //
        r[1] * sx,
        u[1] * sx,
        f[1] * sz,
        0.0, //
        r[2] * sx,
        u[2] * sx,
        f[2] * sz,
        0.0, //
        -ox * sx - 1.0,
        -oy * sx - 1.0,
        -z0 * sz,
        1.0,
    ];
    Some((m, depth))
}

/// A cube's face: ahead, right, up (x, -x, y, -y, z, -z; `lamplit`'s too).
fn lamp_face(f: usize) -> [[f32; 3]; 3] {
    const X: [f32; 3] = [1.0, 0.0, 0.0];
    const Y: [f32; 3] = [0.0, 1.0, 0.0];
    const Z: [f32; 3] = [0.0, 0.0, 1.0];
    let (a, r, u) = [(X, Y, Z), (Y, X, Z), (Z, X, Y)][f / 2];
    [if f % 2 == 0 { a } else { a.map(|x| -x) }, r, u]
}

/// A lamp's view by a face (a matrix as `light_space`'s, w the distance
/// ahead): the depth 0 at LAMP_NEAR, 1 at its reach.
fn lamp_space(l: &lights::Lamp, f: usize) -> [f32; 16] {
    let [a, r, u] = lamp_face(f);
    let dot = |v: [f32; 3]| (0..3).map(|k| v[k] * l.at[k]).sum::<f32>();
    let q = l.reach / (l.reach - LAMP_NEAR);
    let s = LAMP_SCALE;
    let mut m = [0.0; 16];
    for k in 0..3 {
        m[4 * k..4 * k + 4].copy_from_slice(&[s * r[k], s * u[k], q * a[k], a[k]]);
    }
    m[12..].copy_from_slice(&[-s * dot(r), -s * dot(u), -q * (dot(a) + LAMP_NEAR), -dot(a)]);
    m
}

/// Whether a caster is lit by a lamp and in its way: not the lamp's own
/// model, which is around it.
fn lamp_blocked(l: &lights::Lamp, at: [f32; 3], r: f32) -> bool {
    let d = (0..3).map(|k| (at[k] - l.at[k]).powi(2)).sum::<f32>().sqrt();
    l.reach > 2.0 * LAMP_NEAR && d < l.reach + r && !(d < r && r < 250.0)
}

/// Whether a ball is in a face's quarter.
fn on_face(l: &lights::Lamp, f: usize, at: [f32; 3], r: f32) -> bool {
    let [a, x, y] = lamp_face(f);
    let dot = |v: [f32; 3]| (0..3).map(|k| v[k] * (at[k] - l.at[k])).sum::<f32>();
    // Its sides' planes, 45 degrees (and the filter's edge: a little more).
    dot(a) + r * 1.5 > dot(x).abs().max(dot(y).abs()) * LAMP_SCALE
}

/// A draw's ball in the world: its vertices' box, by its world matrix.
fn ball(bytes: &[u8], stride: u32, world: &[f32; 16]) -> Option<([f32; 3], f32)> {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in bytes.chunks_exact(stride.max(12) as usize) {
        for k in 0..3 {
            let x = f32::from_le_bytes(v[4 * k..4 * k + 4].try_into().unwrap());
            (lo[k], hi[k]) = (lo[k].min(x), hi[k].max(x));
        }
    }
    if !(0..3).all(|k| lo[k] <= hi[k] && lo[k].is_finite() && hi[k].is_finite()) {
        return None;
    }
    let c: [f32; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0);
    let half = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f32>().sqrt() / 2.0;
    Some(ball_in((c, half), world))
}

/// A mesh's ball where `world` puts it.
fn ball_in((c, half): ([f32; 3], f32), world: &[f32; 16]) -> ([f32; 3], f32) {
    let scale = (0..3).map(|i| (0..3).map(|j| world[4 * i + j].powi(2)).sum::<f32>()).fold(0.0, f32::max).sqrt();
    (std::array::from_fn(|j| (0..3).map(|i| c[i] * world[4 * i + j]).sum::<f32>() + world[12 + j]), half * scale)
}

fn pad4(v: &mut Vec<u8>) {
    while !v.len().is_multiple_of(4) {
        v.push(0);
    }
}

fn mask_bits(m: u8) -> u32 {
    // D3D: 1 red, 2 green, 4 blue, 8 alpha; wgpu the same order.
    m as u32 & 0xF
}

/// The stencil's of `First::Veil`.
fn marked(compare: w::CompareFunction, pass_op: w::StencilOperation) -> w::StencilState {
    let face = w::StencilFaceState { compare, fail_op: w::StencilOperation::Keep, depth_fail_op: w::StencilOperation::Keep, pass_op };
    w::StencilState { front: face, back: face, read_mask: 0xFF, write_mask: 0xFF }
}

fn compare(f: u8) -> w::CompareFunction {
    match f {
        1 => w::CompareFunction::Never,
        2 => w::CompareFunction::Less,
        3 => w::CompareFunction::Equal,
        4 => w::CompareFunction::LessEqual,
        5 => w::CompareFunction::Greater,
        6 => w::CompareFunction::NotEqual,
        7 => w::CompareFunction::GreaterEqual,
        _ => w::CompareFunction::Always,
    }
}

fn is_dxt(fmt: u32) -> bool {
    matches!(fmt, 0x3154_5844 | 0x3354_5844 | 0x3554_5844)
}

/// A texture's levels uploaded: into `into` when it has the same size
/// and format (None returned), else into a new one (its view).
/// A texture's levels copied in (a new texture, or `into`'s), through the
/// staging belt and `up` (submitted before the next batch, as
/// `queue.write_texture` would, without its staging buffer a call).
fn upload(device: &w::Device, belt: &mut w::util::StagingBelt, up: &mut w::CommandEncoder, t: &res::Texture, native: bool, fog: bool, into: Option<&GTex>) -> Option<w::TextureView> {
    let l0 = &t.levels[0];
    if into.is_none() && std::env::var_os("WC3RUN_TEXLOG").is_some() {
        log::info!("upload: format {:#x} {}x{} {} levels", t.fmt, l0.w, l0.h, t.levels.len());
    }
    let format = match (native, t.fmt) {
        (true, 0x3154_5844) => w::TextureFormat::Bc1RgbaUnorm,
        (true, 0x3354_5844) => w::TextureFormat::Bc2RgbaUnorm,
        (true, _) => w::TextureFormat::Bc3RgbaUnorm,
        _ => w::TextureFormat::Bgra8Unorm,
    };
    let fresh = into.is_none().then(|| {
        device.create_texture(&w::TextureDescriptor {
            label: None,
            size: w::Extent3d { width: l0.w, height: l0.h, depth_or_array_layers: 1 },
            mip_level_count: t.levels.len() as u32,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format,
            usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    });
    let tex = match (&fresh, into) {
        (Some(t), _) => t.clone(),
        (None, Some(g)) => g.view.texture().clone(),
        _ => return None,
    };
    for (i, l) in t.levels.iter().enumerate() {
        let data = unsafe { mem::slice(l.mem(), l.size) };
        let (bytes, row, extent) = if native {
            let (bw, bh) = (l.w.div_ceil(4), l.h.div_ceil(4));
            (std::borrow::Cow::Borrowed(data), l.pitch, (bw * 4, bh * 4))
        } else {
            let mut px = to_bgra(t.fmt, l.w, l.h, l.pitch, data);
            if fog {
                fog_only(&mut px);
            }
            (std::borrow::Cow::Owned(px), l.w * 4, (l.w, l.h))
        };
        let rows = if native { l.h.div_ceil(4) } else { l.h };
        // A copy's rows 256-aligned (`COPY_BYTES_PER_ROW_ALIGNMENT`).
        let used = if native { l.w.div_ceil(4) * if t.fmt == 0x3154_5844 { 8 } else { 16 } } else { l.w * 4 };
        let pitch = used.div_ceil(w::COPY_BYTES_PER_ROW_ALIGNMENT) * w::COPY_BYTES_PER_ROW_ALIGNMENT;
        let Some(size) = w::BufferSize::new(pitch as u64 * rows as u64) else { continue };
        let slice = belt.allocate(size, w::BufferSize::new(w::COPY_BYTES_PER_ROW_ALIGNMENT as u64).unwrap());
        {
            let mut view = slice.get_mapped_range_mut().expect("the staging belt's slice mapped");
            for y in 0..rows as usize {
                let from = &bytes[y * row as usize..][..used as usize];
                view.slice(y * pitch as usize..y * pitch as usize + used as usize).copy_from_slice(from);
            }
        }
        up.copy_buffer_to_texture(
            w::TexelCopyBufferInfo { buffer: slice.buffer(), layout: w::TexelCopyBufferLayout { offset: slice.offset(), bytes_per_row: Some(pitch), rows_per_image: Some(rows) } },
            w::TexelCopyTextureInfo { texture: &tex, mip_level: i as u32, origin: w::Origin3d::ZERO, aspect: w::TextureAspect::All },
            w::Extent3d { width: extent.0, height: extent.1, depth_or_array_layers: 1 },
        );
    }
    fresh.map(|t| t.create_view(&Default::default()))
}

/// The game's fog texture without its shadows. A texel is the fog's
/// black (alpha to 0xE6) and the shadows' blue-black (0x0C0C18, alpha
/// 0x82 where whole) added: a shadow's alpha goes with its blue (130 to
/// 24), the rest is the fog's.
fn fog_only(px: &mut [u8]) {
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as f32 - p[0] as f32 * (130.0 / 24.0);
        p.copy_from_slice(&[0, 0, 0, a.round().clamp(0.0, 255.0) as u8]);
    }
}

/// A level's pixels as BGRA8 (D3D's channels: A8 black with its alpha,
/// L8 grey, X8 and X1 opaque).
fn to_bgra(fmt: u32, wd: u32, ht: u32, pitch: u32, d: &[u8]) -> Vec<u8> {
    let (wd, ht) = (wd as usize, ht as usize);
    if is_dxt(fmt) {
        return decode_dxt(fmt, wd, ht, d);
    }
    let mut out = vec![0u8; wd * ht * 4];
    let e5 = |x: u16| ((x << 3) | (x >> 2)) as u8;
    let e6 = |x: u16| ((x << 2) | (x >> 4)) as u8;
    for y in 0..ht {
        let row = &d[y * pitch as usize..];
        for x in 0..wd {
            let o = &mut out[(y * wd + x) * 4..][..4];
            let p16 = || u16::from_le_bytes([row[2 * x], row[2 * x + 1]]);
            let px: [u8; 4] = match fmt {
                21 => [row[4 * x], row[4 * x + 1], row[4 * x + 2], row[4 * x + 3]],
                22 => [row[4 * x], row[4 * x + 1], row[4 * x + 2], 255],
                23 => {
                    let v = p16();
                    [e5(v & 31), e6(v >> 5 & 63), e5(v >> 11 & 31), 255]
                }
                24 | 25 => {
                    let v = p16();
                    let a = if fmt == 24 || v & 0x8000 != 0 { 255 } else { 0 };
                    [e5(v & 31), e5(v >> 5 & 31), e5(v >> 10 & 31), a]
                }
                26 => {
                    let v = p16();
                    let n = |s: u16| ((v >> s) & 15) as u8 * 17;
                    [n(0), n(4), n(8), n(12)]
                }
                28 => [0, 0, 0, row[x]],
                50 => [row[x], row[x], row[x], 255],
                51 => [row[2 * x], row[2 * x], row[2 * x], row[2 * x + 1]],
                _ => [255, 0, 255, 255],
            };
            o.copy_from_slice(&px);
        }
    }
    out
}

/// DXT1/3/5 decoded to BGRA8 (a GPU without BC, a size not of whole
/// blocks).
fn decode_dxt(fmt: u32, wd: usize, ht: usize, d: &[u8]) -> Vec<u8> {
    let block = if fmt == 0x3154_5844 { 8 } else { 16 };
    let (bw, bh) = (wd.div_ceil(4), ht.div_ceil(4));
    let mut out = vec![0u8; wd * ht * 4];
    let rgb = |c: u16| -> [i32; 3] {
        let (r, g, b) = ((c >> 11 & 31) as i32, (c >> 5 & 63) as i32, (c & 31) as i32);
        [(b << 3) | (b >> 2), (g << 2) | (g >> 4), (r << 3) | (r >> 2)]
    };
    for by in 0..bh {
        for bx in 0..bw {
            let b = &d[(by * bw + bx) * block..][..block];
            let c = &b[block - 8..];
            let (c0, c1) = (u16::from_le_bytes([c[0], c[1]]), u16::from_le_bytes([c[2], c[3]]));
            let (p0, p1) = (rgb(c0), rgb(c1));
            let mix = |a: i32, b: i32, n: i32, m: i32| (a * n + b * m) / (n + m);
            let four = fmt != 0x3154_5844 || c0 > c1;
            let pal: [[i32; 4]; 4] = [
                [p0[0], p0[1], p0[2], 255],
                [p1[0], p1[1], p1[2], 255],
                if four { [mix(p0[0], p1[0], 2, 1), mix(p0[1], p1[1], 2, 1), mix(p0[2], p1[2], 2, 1), 255] } else { [mix(p0[0], p1[0], 1, 1), mix(p0[1], p1[1], 1, 1), mix(p0[2], p1[2], 1, 1), 255] },
                if four { [mix(p0[0], p1[0], 1, 2), mix(p0[1], p1[1], 1, 2), mix(p0[2], p1[2], 1, 2), 255] } else { [0, 0, 0, 0] },
            ];
            let idx = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
            let alpha = |i: usize| -> Option<u8> {
                match fmt {
                    0x3354_5844 => Some(((b[i / 2] >> (4 * (i % 2))) & 15) * 17),
                    0x3554_5844 => {
                        let (a0, a1) = (b[0] as i32, b[1] as i32);
                        let bits = u64::from_le_bytes([b[2], b[3], b[4], b[5], b[6], b[7], 0, 0]);
                        let k = (bits >> (3 * i) & 7) as i32;
                        Some(match k {
                            0 => a0,
                            1 => a1,
                            _ if a0 > a1 => ((8 - k) * a0 + (k - 1) * a1) / 7,
                            6 => 0,
                            7 => 255,
                            _ => ((6 - k) * a0 + (k - 1) * a1) / 5,
                        } as u8)
                    }
                    _ => None,
                }
            };
            for i in 0..16 {
                let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
                if x >= wd || y >= ht {
                    continue;
                }
                let p = pal[(idx >> (2 * i) & 3) as usize];
                let o = &mut out[(y * wd + x) * 4..][..4];
                o[0] = p[0] as u8;
                o[1] = p[1] as u8;
                o[2] = p[2] as u8;
                o[3] = alpha(i).unwrap_or(p[3] as u8);
            }
        }
    }
    out
}

/// A vertex format's layout (its offsets; texture sets' sizes).
struct Layout {
    rhw: bool,
    normal: Option<u32>,
    diffuse: Option<u32>,
    specular: Option<u32>,
    /// The texture sets' offsets and sizes: the first `sets` (at most 8;
    /// no allocation: a draw reads its layout).
    tex_at: [(u32, u32); 8],
    sets: usize,
    stride: u32,
}

impl Layout {
    fn of(fvf: u32) -> Layout {
        let mut o = match fvf & 0xE {
            4 | 6 => 16,
            8 => 20,
            0xA => 24,
            0xC => 28,
            0xE => 32,
            _ => 12,
        };
        let rhw = fvf & 0xE == 4;
        let mut take = |n: u32, b: bool| {
            b.then(|| {
                let at = o;
                o += n;
                at
            })
        };
        let normal = take(12, fvf & 0x10 != 0);
        take(4, fvf & 0x20 != 0);
        let diffuse = take(4, fvf & 0x40 != 0);
        let specular = take(4, fvf & 0x80 != 0);
        let mut tex_at = [(0, 0); 8];
        let sets = (fvf >> 8 & 0xF).min(8) as usize;
        for (i, t) in tex_at.iter_mut().enumerate().take(sets) {
            let n = match fvf >> (16 + 2 * i) & 3 {
                0 => 2,
                1 => 3,
                2 => 4,
                _ => 1,
            };
            *t = (o, n);
            o += 4 * n;
        }
        Layout { rhw, normal, diffuse, specular, tex_at, sets, stride: o }
    }

    fn tex(&self) -> &[(u32, u32)] {
        &self.tex_at[..self.sets]
    }

    fn attributes(&self, skinned: bool) -> Vec<w::VertexAttribute> {
        let mut a = vec![w::VertexAttribute { format: if self.rhw { w::VertexFormat::Float32x4 } else { w::VertexFormat::Float32x3 }, offset: 0, shader_location: 0 }];
        if let (Some(o), false) = (self.normal, self.rhw) {
            a.push(w::VertexAttribute { format: w::VertexFormat::Float32x3, offset: o as u64, shader_location: 1 });
        }
        if let Some(o) = self.diffuse {
            a.push(w::VertexAttribute { format: w::VertexFormat::Unorm8x4, offset: o as u64, shader_location: 2 });
        }
        if let Some(o) = self.specular {
            a.push(w::VertexAttribute { format: w::VertexFormat::Unorm8x4, offset: o as u64, shader_location: 3 });
        }
        for (i, &(o, n)) in self.tex().iter().enumerate() {
            let format = match n {
                1 => w::VertexFormat::Float32,
                2 => w::VertexFormat::Float32x2,
                3 => w::VertexFormat::Float32x3,
                _ => w::VertexFormat::Float32x4,
            };
            a.push(w::VertexAttribute { format, offset: o as u64, shader_location: 4 + i as u32 });
        }
        if skinned {
            a.push(w::VertexAttribute { format: w::VertexFormat::Uint32, offset: self.stride as u64, shader_location: 12 });
        }
        a
    }
}

/// The ambient occlusion: from the camera's depth (the world's positions
/// again by the camera's inverse), each texel's normal from its nearer
/// neighbours, 12 samples on a disc of the reach's size around it (turned
/// by a noise each texel): how much of the half space over it they close
/// (each that's above its surface and near, by its angle), at half the
/// depth's size; then blurred 3x3 up to its size, weighted by the distance
/// from the camera (edges kept).
const AO_WGSL: &str = r#"
struct A { inv: mat4x4f, cam: mat4x4f, p: vec4f, sun: vec4f, pad: vec4f }
@group(0) @binding(0) var<uniform> a: A;
// The depth buffer read as a float texture (unfilterable): GLSL has no
// texelFetch of a depth texture (naga makes it a sampler2DShadow), so
// one binding read the same on every backend.
@group(0) @binding(1) var dep: texture_2d<f32>;
@group(0) @binding(2) var src: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn size() -> vec2i {
    return vec2i(textureDimensions(dep));
}

// The world's position at a texel; .w 0: nothing there (the sky).
fn world_at(t: vec2i) -> vec4f {
    let s = size();
    let q = clamp(t, vec2i(0), s - 1);
    let z = textureLoad(dep, q, 0).r;
    if (z >= 1.0) { return vec4f(0.0); }
    let uv = (vec2f(q) + 0.5) / vec2f(s);
    let h = a.inv * vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, z, 1.0);
    return vec4f(h.xyz / h.w, 1.0);
}

// The camera's place: what the projection takes to (0, 0, _43, 0).
fn eye() -> vec3f {
    let h = a.inv * vec4f(0.0, 0.0, 1.0, 0.0);
    return h.xyz / h.w;
}

fn ndc(p: vec3f) -> vec2f {
    let c = a.cam * vec4f(p, 1.0);
    return c.xy / c.w;
}

// How far from the camera (in proportion) the depth at a texel is: the
// inverse's w row (1 / the clip's w); 0: nothing there.
fn far_at(t: vec2i) -> f32 {
    let s = size();
    let q = clamp(t, vec2i(0), s - 1);
    let z = textureLoad(dep, q, 0).r;
    if (z >= 1.0) { return 0.0; }
    let uv = (vec2f(q) + 0.5) / vec2f(s);
    let row = vec4f(a.inv[0].w, a.inv[1].w, a.inv[2].w, a.inv[3].w);
    return 1.0 / dot(row, vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, z, 1.0));
}

@fragment
fn fs_ao(@builtin(position) fp: vec4f) -> @location(0) vec4f {
    if (a.p.y == 0.0) { return vec4f(1.0); }
    let t = vec2i(fp.xy) * 2;
    let p = world_at(t);
    if (p.w == 0.0) { return vec4f(1.0); }
    let l = world_at(t - vec2i(1, 0));
    let r = world_at(t + vec2i(1, 0));
    let d = world_at(t - vec2i(0, 1));
    let up = world_at(t + vec2i(0, 1));
    let use_l = l.w != 0.0 && (r.w == 0.0 || distance(l.xyz, p.xyz) < distance(r.xyz, p.xyz));
    let use_d = d.w != 0.0 && (up.w == 0.0 || distance(d.xyz, p.xyz) < distance(up.xyz, p.xyz));
    let dx = select(r.xyz - p.xyz, p.xyz - l.xyz, use_l);
    let dy = select(up.xyz - p.xyz, p.xyz - d.xyz, use_d);
    var n = normalize(cross(dx, dy));
    if (dot(n, eye() - p.xyz) < 0.0) { n = -n; }
    let radius = a.p.x;
    // The reach on the picture, in texels.
    let c = ndc(p.xyz);
    let half = vec2f(size()) * 0.5;
    let rx = length((ndc(p.xyz + vec3f(radius, 0.0, 0.0)) - c) * half);
    let ry = length((ndc(p.xyz + vec3f(0.0, radius, 0.0)) - c) * half);
    let rpx = clamp(max(rx, ry), 2.0, 64.0);
    let noise = fract(52.9829189 * fract(dot(fp.xy, vec2f(0.06711056, 0.00583715))));
    var occ = 0.0;
    for (var k = 0; k < 12; k++) {
        let f = (f32(k) + noise) / 12.0;
        let ang = f32(k) * 2.39996 + noise * 6.2832;
        let o = vec2f(cos(ang), sin(ang)) * rpx * sqrt(f);
        let q = world_at(t + vec2i(round(o)));
        if (q.w == 0.0) { continue; }
        let v = q.xyz - p.xyz;
        let len = length(v);
        occ += max(dot(v / max(len, 1e-3), n) - 0.15, 0.0) * (1.0 - smoothstep(radius * 0.5, radius, len));
    }
    return vec4f(clamp(1.0 - a.p.y * occ / 12.0 * 1.7, 0.0, 1.0), 0.0, 0.0, 1.0);
}

// A place's normal from its nearer neighbours (towards the camera).
fn normal_at(t: vec2i, p: vec3f) -> vec3f {
    let l = world_at(t - vec2i(1, 0));
    let r = world_at(t + vec2i(1, 0));
    let d = world_at(t - vec2i(0, 1));
    let up = world_at(t + vec2i(0, 1));
    let use_l = l.w != 0.0 && (r.w == 0.0 || distance(l.xyz, p) < distance(r.xyz, p));
    let use_d = d.w != 0.0 && (up.w == 0.0 || distance(d.xyz, p) < distance(up.xyz, p));
    let dx = select(r.xyz - p, p - l.xyz, use_l);
    let dy = select(up.xyz - p, p - d.xyz, use_d);
    var n = normalize(cross(dx, dy));
    if (dot(n, eye() - p) < 0.0) { n = -n; }
    return n;
}

// How much of the sun gets to a place past what's near it: from it
// (lifted off its surface) towards the sun, 8 steps begun at a noise, the
// first point behind what's drawn there (closer to the camera by more than
// two of the depth's texels, by less than a thing's thickness) shades it,
// less the further. Faces turned from the sun are the sun's own business.
fn contact(t: vec2i, fp: vec2f) -> f32 {
    let len = a.sun.w;
    if (len == 0.0) { return 1.0; }
    let p = world_at(t);
    if (p.w == 0.0) { return 1.0; }
    let n = normal_at(t, p.xyz);
    if (dot(n, a.sun.xyz) <= 0.05) { return 1.0; }
    let noise = fract(52.9829189 * fract(dot(fp, vec2f(0.06711056, 0.00583715))));
    let s = vec2f(size());
    let start = p.xyz + n * 3.0;
    // The clip's coordinates are linear along the ray: its ends projected.
    let c0 = a.cam * vec4f(start, 1.0);
    let c1 = a.cam * vec4f(start + a.sun.xyz * len, 1.0);
    for (var k = 0; k < 8; k++) {
        let f = (f32(k) + noise) / 8.0;
        let c = mix(c0, c1, f);
        let nd = c.xy / c.w;
        let uv = vec2f(nd.x * 0.5 + 0.5, 0.5 - nd.y * 0.5);
        if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { break; }
        let d = far_at(vec2i(uv * s));
        if (d == 0.0) { continue; }
        let behind = c.w - d;
        let bias = c.w * 2.5 / s.y;
        if (behind > bias && behind < 32.0) { return mix(0.0, 1.0, f * f); }
    }
    return 1.0;
}

@fragment
fn fs_blur(@builtin(position) fp: vec4f) -> @location(0) vec4f {
    let t = vec2i(fp.xy);
    let d0 = far_at(t);
    if (d0 == 0.0) { return vec4f(1.0); }
    let cs = contact(t, fp.xy);
    let s = vec2i(textureDimensions(src));
    let c = t / 2;
    var sum = 0.0;
    var wsum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let q = clamp(c + vec2i(x, y), vec2i(0), s - 1);
            let d = far_at(q * 2);
            if (d == 0.0) { continue; }
            let wt = 1.0 / (1.0 + abs(d - d0) / (abs(d0) * 0.02));
            sum += textureLoad(src, q, 0).r * wt;
            wsum += wt;
        }
    }
    if (wsum == 0.0) { return vec4f(1.0, cs, 0.0, 1.0); }
    return vec4f(sum / wsum, cs, 0.0, 1.0);
}
"#;

const COMMON_WGSL: &str = r#"
struct U {
    wvp: mat4x4f,
    wv: mat4x4f,
    tex: array<mat4x4f, 4>,
    viewport: vec4f,
    mat_d: vec4f,
    mat_a: vec4f,
    mat_s: vec4f,
    mat_e: vec4f,
    ambient: vec4f,
    fog_color: vec4f,
    fog: vec4f,
    tfactor: vec4f,
    sa: array<vec4u, 4>,
    sb: array<vec4u, 4>,
    flags: vec4u,
    src: vec4u,
    sc: array<vec4u, 4>,
    world: mat4x4f,
    ex: vec4u,
    more: array<vec4f, 3>, // `terrain_fog`'s
    look: array<vec4f, 4>, // `water_look`'s
}
struct S { light: mat4x4f, params: vec4f, on: vec4u }
struct Light { d: vec4f, s: vec4f, a: vec4f, p: vec4f, dir: vec4f, att: vec4f, spot: vec4f }
struct L { l: array<Light, 8>, view: mat4x4f }
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<uniform> lt: L;
@group(1) @binding(0) var t0: texture_2d<f32>;
@group(1) @binding(1) var t1: texture_2d<f32>;
@group(1) @binding(2) var t2: texture_2d<f32>;
@group(1) @binding(3) var t3: texture_2d<f32>;
@group(1) @binding(4) var s0: sampler;
@group(1) @binding(5) var s1: sampler;
@group(1) @binding(6) var s2: sampler;
@group(1) @binding(7) var s3: sampler;
@group(2) @binding(0) var<uniform> sh: S;
@group(2) @binding(1) var smap: texture_depth_2d;
@group(2) @binding(2) var scmp: sampler_comparison;
@group(2) @binding(3) var scene: texture_2d<f32>;
@group(2) @binding(4) var scene_s: sampler;
@group(2) @binding(5) var sdepth: texture_2d<f32>; // depth, as AO_WGSL's dep
@group(2) @binding(6) var wtex: texture_2d<f32>;
@group(2) @binding(7) var wsamp: sampler;
@group(2) @binding(8) var aot: texture_2d<f32>;
@group(2) @binding(9) var aos: sampler;
// `lights`: a grid of them; the grid's corner and their falloff, their
// places and reaches, diffuse (.w: they've ambient) and ambient colours.
struct Lights { grid: vec4f, at: array<vec4f, 255>, d: array<vec4f, 255>, a: array<vec4f, 255> }
@group(2) @binding(10) var cells: texture_2d<u32>;
@group(2) @binding(11) var<uniform> ls: Lights;
@group(2) @binding(12) var srange: texture_2d<f32>; // `RANGE_WGSL`'s

// How much of the sun reaches a point (1 all): the shadow map compared
// at 9 places around it, each filtered (a soft edge).
// (Its nine written out: a loop isn't unrolled, 1 ms.)
fn nine(at: vec2f, d: f32) -> f32 {
    let o = sh.params.x * 1.5;
    return textureSampleCompareLevel(smap, scmp, at + vec2f(-o, -o), d)
        + textureSampleCompareLevel(smap, scmp, at + vec2f(0.0, -o), d)
        + textureSampleCompareLevel(smap, scmp, at + vec2f(o, -o), d)
        + textureSampleCompareLevel(smap, scmp, at + vec2f(-o, 0.0), d)
        + textureSampleCompareLevel(smap, scmp, at, d)
        + textureSampleCompareLevel(smap, scmp, at + vec2f(o, 0.0), d)
        + textureSampleCompareLevel(smap, scmp, at + vec2f(-o, o), d)
        + textureSampleCompareLevel(smap, scmp, at + vec2f(0.0, o), d)
        + textureSampleCompareLevel(smap, scmp, at + vec2f(o, o), d);
}

fn sunlit(wp: vec3f) -> f32 {
    let lp = sh.light * vec4f(wp, 1.0);
    let uv = vec2f(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
    if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) || lp.z > 1.0) { return 1.0; }
    let d = lp.z - sh.params.y;
    if (SPARE) {
        // Nothing around is nearer to the sun, or all is.
        if (sh.on.w != 0u) {
            let r = textureLoad(srange, min(vec2i(uv * 512.0), vec2i(511)), 0).rg;
            if (d <= r.x) { return 1.0; }
            if (d > r.y) { return 1.0 - sh.params.z; }
        }
        return 1.0 - sh.params.z * (1.0 - nine(uv, d) / 9.0);
    }
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            sum += textureSampleCompareLevel(smap, scmp, uv + vec2f(f32(x), f32(y)) * sh.params.x * 1.5, d);
        }
    }
    return 1.0 - sh.params.z * (1.0 - sum / 9.0);
}

// How much of a lamp's light reaches a point (1 all), `v` from the lamp:
// its tile of the shadow map (6 a lamp, 8 a row, 512 of 4096), as `sunlit`.
fn lamplit(lamp: u32, v: vec3f, n: vec3f, far: f32) -> f32 {
    // A little off the surface: it isn't in its own shadow.
    let p = v + n * (2.0 + 0.008 * length(v));
    let a = abs(p);
    var face = 4u;
    var m = p.z;
    var xy = p.xy;
    if (a.x >= a.y && a.x >= a.z) {
        face = 0u;
        m = p.x;
        xy = p.yz;
    } else if (a.y >= a.z) {
        face = 2u;
        m = p.y;
        xy = p.xz;
    }
    if (m < 0.0) { face += 1u; }
    m = abs(m);
    if (m <= 16.0) { return 1.0; }
    let tile = 6u * lamp + face;
    let c = 0.98 * xy / m;
    let edge = 2.5 / 512.0;
    let uv = clamp(vec2f(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5), vec2f(edge), vec2f(1.0 - edge));
    let corner = vec2f(f32(tile % 8u), f32(tile / 8u));
    let d = far / (far - 16.0) * (1.0 - 16.0 / (m * 0.995 - 1.0));
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            sum += textureSampleCompareLevel(smap, scmp, (corner + uv) / 8.0 + vec2f(f32(x), f32(y)) * sh.params.x * 1.5, d);
        }
    }
    return sum / 9.0;
}

fn expand(v: vec4f, n: u32) -> vec4f {
    switch n {
        case 1u: { return vec4f(v.x, 1.0, 0.0, 0.0); }
        case 2u: { return vec4f(v.xy, 1.0, 0.0); }
        case 3u: { return vec4f(v.xyz, 1.0); }
        default: { return v; }
    }
}

fn msrc(s: u32, m: vec4f, d: vec4f, sp: vec4f) -> vec4f {
    switch s {
        case 1u: { return d; }
        case 2u: { return sp; }
        default: { return m; }
    }
}

fn arg(a: u32, cur: vec4f, t: vec4f, d: vec4f, s: vec4f, tmp: vec4f) -> vec4f {
    var v: vec4f;
    switch a & 15u {
        case 0u: { v = d; }
        case 2u: { v = t; }
        case 3u: { v = u.tfactor; }
        case 4u: { v = s; }
        case 5u: { v = tmp; }
        default: { v = cur; }
    }
    if ((a & 0x20u) != 0u) { v = vec4f(v.a); }
    if ((a & 0x10u) != 0u) { v = 1.0 - v; }
    return v;
}

fn op(o: u32, a1: vec4f, a2: vec4f, a0: vec4f, cur: vec4f, t: vec4f, d: vec4f) -> vec4f {
    switch o {
        case 2u: { return a1; }
        case 3u: { return a2; }
        case 4u: { return a1 * a2; }
        case 5u: { return a1 * a2 * 2.0; }
        case 6u: { return a1 * a2 * 4.0; }
        case 7u: { return a1 + a2; }
        case 8u: { return a1 + a2 - 0.5; }
        case 9u: { return (a1 + a2 - 0.5) * 2.0; }
        case 10u: { return a1 - a2; }
        case 11u: { return a1 + a2 - a1 * a2; }
        case 12u: { return mix(a2, a1, d.a); }
        case 13u: { return mix(a2, a1, t.a); }
        case 14u: { return mix(a2, a1, u.tfactor.a); }
        case 15u: { return a1 + a2 * (1.0 - t.a); }
        case 16u: { return mix(a2, a1, cur.a); }
        case 18u: { return vec4f(a1.rgb + a1.a * a2.rgb, a1.a); }
        case 19u: { return vec4f(a1.rgb * a2.rgb + a1.a, a1.a); }
        case 20u: { return vec4f((1.0 - a1.a) * a2.rgb + a1.rgb, a1.a); }
        case 21u: { return vec4f((1.0 - a1.rgb) * a2.rgb + a1.a, a1.a); }
        case 24u: { return vec4f(clamp(4.0 * dot(a1.rgb - 0.5, a2.rgb - 0.5), 0.0, 1.0)); }
        case 25u: { return a0 + a1 * a2; }
        case 26u: { return mix(a2, a1, a0); }
        default: { return a1; }
    }
}

fn fog_factor(z: f32) -> f32 {
    let d = abs(z);
    switch u.flags.z & 255u {
        case 1u: { return exp(-u.fog.z * d); }
        case 2u: { let x = u.fog.z * d; return exp(-x * x); }
        case 3u: {
            if (u.fog.y == u.fog.x) { return select(1.0, 0.0, d >= u.fog.y); }
            return (u.fog.y - d) / (u.fog.y - u.fog.x);
        }
        default: { return 1.0; }
    }
}

// Reflections on the game's water (u.ex.x & 4): the game draws it as it
// does (`ffp`), and over it what it mirrors, found on the last frame's
// picture (`scene`, copied as a batch with water ends) where the depth
// from the camera (`sdepth`, half size, this frame's casters) says: from the water along the reflected ray, steps growing, the
// first place behind what was drawn there. Ripples (the waves' tile, two
// layers moving apart) bend the ray; Fresnel decides how much.

// The depth buffer's value as a distance from the eye (D3D's projection:
// z = _33 + _43 / distance).
fn wdist(z: f32) -> f32 {
    let a = bitcast<f32>(u.ex.z);
    let b = bitcast<f32>(u.ex.w);
    return b / min(z - a, -1e-7);
}
fn wdepth_at(uv: vec2f) -> f32 {
    let size = vec2i(textureDimensions(sdepth));
    return textureLoad(sdepth, clamp(vec2i(uv * vec2f(size)), vec2i(0), size - 1), 0).r;
}
// A point of the world on the picture: its place (0 to 1) and depth.
fn wproject(wp: vec3f) -> vec3f {
    let c = u.wvp * vec4f(wp, 1.0);
    let n = c.xyz / c.w;
    return vec3f(n.x * 0.5 + 0.5, 0.5 - n.y * 0.5, n.z);
}
// What's mirrored from `p` along `r` (the world's); `.a`: how sure (0:
// nothing found).
fn wreflect(p: vec3f, r: vec3f) -> vec4f {
    var step = 8.0;
    var prev = 0.0;
    var t = 6.0;
    for (var k = 0; k < 24; k++) {
        let q = wproject(p + r * t);
        if (any(q.xy < vec2f(0.0)) || any(q.xy > vec2f(1.0)) || q.z <= 0.0 || q.z >= 1.0) { break; }
        let z = wdepth_at(q.xy);
        if (z < 1.0 && q.z > z) {
            // Behind it, little enough to be what's seen there (no more
            // than a thing's thickness: further, the ray passed behind
            // it, and goes on).
            if (wdist(q.z) - wdist(z) < min(step, 48.0) + 24.0) {
                var lo = prev;
                var hi = t;
                for (var j = 0; j < 4; j++) {
                    let mid = (lo + hi) * 0.5;
                    let m = wproject(p + r * mid);
                    if (m.z > wdepth_at(m.xy)) { hi = mid; } else { lo = mid; }
                }
                let h = wproject(p + r * hi);
                // Faded at the world's edges.
                let edge = smoothstep(0.0, 0.06, min(min(h.x, 1.0 - h.x), min(h.y, 1.0 - h.y)));
                let far = 1.0 - smoothstep(0.6, 1.0, f32(k) / 24.0);
                // The picture's place: the world's is the draw's viewport
                // (above the interface's bar), the depth's all its texture.
                let at = (u.viewport.xy + h.xy * u.viewport.zw) / vec2f(textureDimensions(scene));
                return vec4f(textureSampleLevel(scene, scene_s, at, 0.0).rgb, edge * far);
            }
        }
        prev = t;
        t += step;
        step *= 1.22;
    }
    return vec4f(0.0);
}
// `base`: the water itself; `waves`: how much its ripples bend; `slopes`: its
// own waves'; `amount`: of what's by the angle, and whatever it is.
fn mirrored(i: Out, base: vec4f, waves: f32, slopes: vec2f, amount: vec2f) -> vec4f {
    let t = f32(u.ex.y) / 1000.0;
    let p = i.wpos.xy;
    let l1 = textureSampleLevel(wtex, wsamp, p / 512.0 + vec2f(t * 0.016, t * 0.009), 0.0);
    let l2 = textureSampleLevel(wtex, wsamp, mat2x2f(0.8, 0.6, -0.6, 0.8) * p / 290.0 - vec2f(t * 0.011, -t * 0.021), 0.0);
    let g = ((l1.xy - 0.5) + (l2.xy - 0.5) * 0.6) * 0.5;
    let n = normalize((u.wv * vec4f(normalize(vec3f(-g * waves - slopes, 1.0)), 0.0)).xyz);
    let pe = (u.wv * vec4f(i.wpos, 1.0)).xyz;
    let v = normalize(-pe);
    let inv = transpose(mat3x3f(u.wv[0].xyz, u.wv[1].xyz, u.wv[2].xyz));
    let rw = normalize(inv * reflect(-v, n));
    if (rw.z <= 0.0) { return base; }
    let hit = wreflect(i.wpos + vec3f(0.0, 0.0, 1.0), rw);
    let fres = 0.25 + 0.75 * pow(1.0 - max(dot(n, v), 0.0), 5.0);
    var k = clamp((fres * amount.x + amount.y) * hit.a, 0.0, 1.0);
    // Under a map's own fog as much as the water itself is.
    if ((u.flags.x & 64u) != 0u) { k *= fog_more(i.fog, i.wpos); }
    if (k <= 0.001) { return base; }
    // Blended as the game's (its alpha over what's there) with the
    // mirrored over it: the same picture as the game's, k of it the
    // reflection.
    let a = 1.0 - (1.0 - k) * (1.0 - base.a);
    return vec4f(((1.0 - k) * base.rgb * base.a + k * hit.rgb) / max(a, 1e-4), a);
}

@fragment
fn fs_water(i: Out) -> @location(0) vec4f {
    return mirrored(i, ffp(i), 1.0, vec2f(0.0), vec2f(1.0, 0.0));
}

@fragment
fn fs(i: Out) -> @location(0) vec4f {
    return ffp(i);
}

// The world's point lights at a point (its normal the world's): the near
// part of the ones within 300 of it (the pixel's), or the rest of all that
// reach it (the vertex's: it changes slowly): their sum is the whole, each
// fading to nothing at its reach.
fn world_lights(at: vec3f, n: vec3f, md: vec3f, ma: vec3f, near: bool) -> vec3f {
    var ad = vec3f(0.0);
    var aa = vec3f(0.0);
    // Cells of 256 with 4 texels each, or of 128 with 2, below them.
    let cell = vec2i(floor((at.xy - ls.grid.xy) / select(256.0, 128.0, near)));
    if (any(cell < vec2i(0)) || any(cell >= vec2i(select(64, 128, near)))) { return ad; }
    let texels = select(4, 2, near);
    for (var t = 0; t < texels; t++) {
        let four = textureLoad(cells, vec2i(texels * cell.x + t, cell.y + select(0, 64, near)), 0);
        for (var k = 0u; k < 16u; k++) {
            let l = (four[k / 4u] >> (8u * (k % 4u))) & 255u;
            if (l == 255u) { return ma * aa + md * ad; }
            let p = ls.at[l];
            let v = p.xyz - at;
            let d2 = dot(v, v);
            if (SPARE && near && d2 >= 300.0 * 300.0) { continue; }
            let d = ls.d[l];
            let c = dot(n, v);
            if (d2 >= p.w * p.w || (c <= 0.0 && d.w == 0.0)) { continue; }
            // The lamps with shadows: the pixel's whole (`lamp_lights`).
            if (l < sh.on.z) { continue; }
            let q = d2 / (300.0 * 300.0);
            let share = select(0.0, (1.0 - q * q) * (1.0 - q * q), q < 1.0);
            let e = d2 / (p.w * p.w);
            let edge = 1.0 - e * e;
            let dist = sqrt(d2);
            let att = select(1.0 - share, share, near) * edge * edge / (1.0 + ls.grid.z * dist + ls.grid.w * d2);
            ad += att * max(c, 0.0) / max(dist, 1e-20) * d.rgb;
            if (d.w != 0.0) { aa += att * ls.a[l].rgb; }
        }
    }
    return ma * aa + md * ad;
}

// The lamps with shadows (the first of the lights) at a pixel: all of
// their light, as `world_lights`' two parts together.
fn lamp_lights(at: vec3f, n: vec3f, md: vec3f, ma: vec3f) -> vec3f {
    var ad = vec3f(0.0);
    var aa = vec3f(0.0);
    for (var l = 0u; l < sh.on.z; l++) {
        let p = ls.at[l];
        let v = p.xyz - at;
        let d2 = dot(v, v);
        if (d2 >= p.w * p.w) { continue; }
        let c = dot(n, v);
        let e = d2 / (p.w * p.w);
        let dist = sqrt(d2);
        let att = (1.0 - e * e) * (1.0 - e * e) / (1.0 + ls.grid.z * dist + ls.grid.w * d2);
        let a = ls.a[l];
        aa += att * a.rgb;
        if (c > 0.0) {
            let open = 1.0 - sh.params.z * a.w * (1.0 - lamplit(l, -v, n, p.w));
            ad += att * open * c / max(dist, 1e-20) * ls.d[l].rgb;
        }
    }
    return ma * aa + md * ad;
}

// The diffuse and ambient light of the point and spot lights at a pixel
// (D3D8's per-vertex terms, by the pixel's place and normal).
fn pixel_lights(i: Out) -> vec3f {
    var n = i.pn;
    if (dot(n, n) > 0.0) { n = normalize(n); }
    var ad = vec3f(0.0);
    var aa = vec3f(0.0);
    if ((u.ex.x & 64u) != 0u) {
        // All the world's that reach this cell of the grid, each fading to
        // nothing at its reach (no edge where a cell hasn't it).
        let wn = n * mat3x3f(lt.view[0].xyz, lt.view[1].xyz, lt.view[2].xyz);
        return i.pe + world_lights(i.wpos, wn, i.md, i.ma, true) + lamp_lights(i.wpos, wn, i.md, i.ma);
    }
    for (var k = 0u; k < u.flags.w; k++) {
        let l = lt.l[k];
        if (l.p.w == 3.0) { continue; }
        let v = l.p.xyz - i.pe;
        let dist = length(v);
        if (dist > l.dir.w) { continue; }
        let ld = v / max(dist, 1e-20);
        var att = 1.0 / max(l.att.x + l.att.y * dist + l.att.z * dist * dist, 1e-20);
        if (l.p.w == 2.0) {
            let rho = dot(-ld, l.dir.xyz);
            if (rho <= l.spot.y) { continue; }
            if (rho < l.spot.x) { att *= pow((rho - l.spot.y) / max(l.spot.x - l.spot.y, 1e-20), l.att.w); }
        }
        aa += att * l.a.rgb;
        ad += att * max(dot(n, ld), 0.0) * l.d.rgb;
    }
    return i.ma * aa + i.md * ad;
}

// Alpha to coverage: the alpha around the reference spread over a pixel's
// width (the edge where the test would cut it, the samples covered by how
// far in).
fn coverage(a: f32) -> f32 {
    let r = f32((u.flags.y >> 8u) & 255u) / 255.0;
    return (a - r) / max(fwidth(a), 1e-4) + 0.5;
}

// The alpha test.
fn passes(a: f32) -> bool {
    let av = u32(round(clamp(a, 0.0, 1.0) * 255.0));
    let r = (u.flags.y >> 8u) & 255u;
    switch u.flags.y & 255u {
        case 1u: { return false; }
        case 2u: { return av < r; }
        case 3u: { return av == r; }
        case 4u: { return av <= r; }
        case 5u: { return av > r; }
        case 6u: { return av != r; }
        case 7u: { return av >= r; }
        default: { return true; }
    }
}

// The alpha of a draw of one texture, by it and the vertex's (`ffp`'s
// first stage).
fn one_alpha(t: vec4f, d: f32, sp: f32) -> f32 {
    if (A0.w == 1u) { return clamp(d, 0.0, 1.0); }
    let dd = vec4f(0.0, 0.0, 0.0, d);
    let ss = vec4f(0.0, 0.0, 0.0, sp);
    let no = vec4f(0.0);
    return clamp(op(A0.w, arg(B0.x, dd, t, dd, ss, no), arg(B0.y, dd, t, dd, ss, no), no, dd, t, dd).a, 0.0, 1.0);
}

// The texture stages, whatever they are.
fn stages(i: Out, dd: vec4f, ss: vec4f) -> vec4f {
    var tx = array<vec4f, 4>(
        textureSample(t0, s0, i.c0.xy),
        textureSample(t1, s1, i.c1.xy),
        textureSample(t2, s2, i.c2.xy),
        textureSample(t3, s3, i.c3.xy),
    );
    var cur = dd;
    var tmp = vec4f(0.0);
    for (var s = 0u; s < 4u; s++) {
        let a = u.sa[s];
        let b = u.sb[s];
        let c = u.sc[s];
        if (a.x == 1u) { break; }
        if ((b.w & 1u) == 0u) { continue; }
        let t = tx[s];
        let rgb = op(a.x, arg(a.y, cur, t, dd, ss, tmp), arg(a.z, cur, t, dd, ss, tmp), arg(c.x, cur, t, dd, ss, tmp), cur, t, dd).rgb;
        var al = cur.a;
        if (a.w != 1u) {
            al = op(a.w, arg(b.x, cur, t, dd, ss, tmp), arg(b.y, cur, t, dd, ss, tmp), arg(c.y, cur, t, dd, ss, tmp), cur, t, dd).a;
        }
        cur = clamp(vec4f(rgb, al), vec4f(0.0), vec4f(1.0));
    }
    return cur;
}

// The game's fixed-function pipeline's colour.
fn ffp(i: Out) -> vec4f {
    // One texture (nearly every draw; its stage known, `One`): its alpha is
    // before the light, and whether its colour is black whatever the light.
    let tested = (u.flags.x & 32u) != 0u;
    let edged = tested && (u.ex.x & 16u) != 0u;
    var t = vec4f(1.0);
    var al = 1.0;
    var cover = 1.0;
    var dark = false;
    if (ONE) {
        t = textureSample(t0, s0, i.c0.xy);
        al = one_alpha(t, i.d.a, i.s.a);
        if (edged) {
            cover = coverage(al);
            if (cover <= 0.0) { return vec4f(0.0); }
        } else if (tested && !passes(al)) {
            discard;
            return vec4f(0.0);
        }
        dark = (u.flags.x & 4u) == 0u && A0.x >= 4u && A0.x <= 6u && (A0.y == 2u || A0.z == 2u) && all(t.rgb == vec3f(0.0));
    }
    // The point and spot lights lit by the pixel (as the vertex would,
    // where the pixel is): added to the colours with and without the sun.
    var id = i.d;
    var idn = i.dn;
    if ((u.ex.x & 32u) != 0u && !dark) {
        let pl = pixel_lights(i);
        id = vec4f(min(i.d.rgb + pl, vec3f(1.0)), i.d.a);
        idn = vec4f(min(idn.rgb + pl, vec3f(1.0)), i.dn.a);
    }
    var dd = id;
    var ss = i.s;
    // (No shadow is asked where the sun gives nothing.)
    if ((u.ex.x & 1u) != 0u && sh.on.x != 0u && !dark && (!SPARE || any(id.rgb != idn.rgb) || any(i.s.rgb != i.sn.rgb))) {
        let f = sunlit(i.wpos);
        dd = mix(idn, id, f);
        ss = vec4f(mix(i.sn.rgb, i.s.rgb, f), i.s.a);
    }
    if ((u.ex.x & 8u) != 0u && sh.on.y != 0u && !dark) {
        // The occlusion's place the world's (the draw's viewport); read
        // between its texels (softer).
        let o = textureSampleLevel(aot, aos, (i.pos.xy - u.viewport.xy) / u.viewport.zw, 0.0);
        if ((sh.on.y & 2u) != 0u && (u.ex.x & 1u) != 0u) {
            // The sun's light (what the shadow map left) as much as a
            // short way towards it is open, by the shadows' strength.
            let c = 1.0 - (1.0 - o.g) * sh.params.z;
            dd = vec4f(idn.rgb + (dd.rgb - idn.rgb) * c, dd.a);
            ss = vec4f(i.sn.rgb + (ss.rgb - i.sn.rgb) * c, ss.a);
        }
        if ((sh.on.y & 1u) != 0u) {
            // The sky's light (all but the sun's) as much as gets here.
            dd = vec4f(max(dd.rgb - idn.rgb * (1.0 - o.r), vec3f(0.0)), dd.a);
        }
    }
    var cur = dd;
    if (ONE) {
        let no = vec4f(0.0);
        cur = vec4f(clamp(op(A0.x, arg(A0.y, dd, t, dd, ss, no), arg(A0.z, dd, t, dd, ss, no), no, dd, t, dd).rgb, vec3f(0.0), vec3f(1.0)), al);
    } else {
        cur = stages(i, dd, ss);
    }
    if ((u.flags.x & 4u) != 0u) {
        cur = vec4f(min(cur.rgb + ss.rgb, vec3f(1.0)), cur.a);
    }
    if ((u.flags.x & 2u) != 0u) {
        var f = i.s.a;
        if ((u.flags.z & 255u) != 0u) { f = fog_factor(i.fog); }
        if ((u.flags.x & 64u) != 0u) { f = fog_more(i.fog, i.wpos); }
        f = clamp(f, 0.0, 1.0);
        cur = vec4f(mix(u.fog_color.rgb, cur.rgb, f), cur.a);
        // Fog before it hides what's behind too.
        if ((u.flags.x & 256u) != 0u) { cur.a = 1.0 - (1.0 - cur.a) * f; }
    }
    if (edged) {
        if (!ONE) { cover = coverage(cur.a); }
        return vec4f(cur.rgb, clamp(cover, 0.0, 1.0));
    }
    if (!ONE && tested && !passes(cur.a)) { discard; }
    return cur;
}
"#;

/// The shader of a vertex format: its inputs, the vertex stage for them
/// (generated), the fragment stage (common).
fn shader_source(ShaderKey { fvf, flat, by, spare, one }: ShaderKey) -> String {
    use std::fmt::Write;
    let skinned = by == Moved::Bones;
    let l = Layout::of(fvf);
    let fl = if flat { "@interpolate(flat) " } else { "" };
    let mut s = String::new();
    s.push_str("struct In {\n");
    s.push_str(if l.rhw { "    @location(0) p: vec4f,\n" } else { "    @location(0) p: vec3f,\n" });
    if l.normal.is_some() && !l.rhw {
        s.push_str("    @location(1) n: vec3f,\n");
    }
    if l.diffuse.is_some() {
        s.push_str("    @location(2) d: vec4f,\n");
    }
    if l.specular.is_some() {
        s.push_str("    @location(3) s: vec4f,\n");
    }
    let ty = |n: u32| match n {
        1 => "f32",
        2 => "vec2f",
        3 => "vec3f",
        _ => "vec4f",
    };
    for (i, &(_, n)) in l.tex().iter().enumerate() {
        let _ = writeln!(s, "    @location({}) t{i}: {},", 4 + i, ty(n));
    }
    if skinned {
        s.push_str("    @location(12) b: u32,\n");
    }
    s.push_str("}\n");
    // (A draw over the same mesh at the same depth, by another shader, is
    // to be at the same: a skinned one, a layer drawn as copies and one
    // alone.)
    let inv = if l.rhw { "" } else { "@invariant " };
    let _ = write!(
        s,
        "struct Out {{\n    {inv}@builtin(position) pos: vec4f,\n    @location(0) {fl}d: vec4f,\n    @location(1) {fl}s: vec4f,\n    @location(2) c0: vec4f,\n    @location(3) c1: vec4f,\n    @location(4) c2: vec4f,\n    @location(5) c3: vec4f,\n    @location(6) fog: f32,\n    @location(7) wpos: vec3f,\n    @location(8) {fl}dn: vec4f,\n    @location(9) {fl}sn: vec4f,\n    @location(10) pe: vec3f,\n    @location(11) pn: vec3f,\n    @location(12) md: vec3f,\n    @location(13) ma: vec3f,\n}}\n"
    );
    let o = one.unwrap_or_default();
    let _ = writeln!(s, "const SPARE: bool = {spare};\nconst ONE: bool = {};\nconst A0 = vec4u({}u, {}u, {}u, {}u);\nconst B0 = vec2u({}u, {}u);", one.is_some(), o[0], o[1], o[2], o[3], o[4], o[5]);
    s.push_str(COMMON_WGSL);
    s.push_str(super::terrain_fog::WGSL);
    s.push_str(&super::water_look::wgsl());
    // The vertex moved by its bone (`skin`).
    let (arg, moved) = if skinned {
        s.push_str("struct Bones { m: array<vec4f, 768> }\n@group(0) @binding(2) var<uniform> bones: Bones;\n");
        s.push_str("fn boned(b: u32, v: vec4f) -> vec3f { return vec3f(dot(v, bones.m[3u * b]), dot(v, bones.m[3u * b + 1u]), dot(v, bones.m[3u * b + 2u])); }\n");
        ("g", format!("    var i = g;\n    i.p = boned(g.b, vec4f(g.p, 1.0));\n{}", if l.normal.is_some() { "    i.n = boned(g.b, vec4f(g.n, 0.0));\n" } else { "" }))
    } else {
        ("i", String::new())
    };
    // Its matrices: the draw's, or its copy's.
    let (arg, moved) = if by == Moved::Copies {
        let _ = writeln!(s, "struct Copy {{ wvp: mat4x4f, wv: mat4x4f, world: mat4x4f }}\nstruct Copies {{ m: array<Copy, {COPIES}> }}\n@group(0) @binding(2) var<uniform> copies: Copies;");
        ("@builtin(instance_index) which: u32, i".to_string(), "    let wvp = copies.m[which].wvp;\n    let wv = copies.m[which].wv;\n    let world = copies.m[which].world;\n".to_string())
    } else {
        (arg.to_string(), format!("{moved}    let wvp = u.wvp;\n    let wv = u.wv;\n    let world = u.world;\n"))
    };
    // A texture set by its number, as 4 components.
    s.push_str("fn tset(i: In, k: u32) -> vec4f {\n    switch k {\n");
    for (k, &(_, n)) in l.tex().iter().enumerate() {
        let v = match n {
            1 => format!("vec4f(i.t{k}, 0.0, 0.0, 0.0)"),
            2 => format!("vec4f(i.t{k}, 0.0, 0.0)"),
            3 => format!("vec4f(i.t{k}, 0.0)"),
            _ => format!("i.t{k}"),
        };
        let _ = writeln!(s, "        case {k}u: {{ return expand({v}, {n}u); }}");
    }
    s.push_str("        default: { return vec4f(0.0, 0.0, 1.0, 0.0); }\n    }\n}\n");
    s.push_str("fn coords(i: In, st: u32, pe: vec3f, n: vec3f) -> vec4f {\n    let b = u.sb[st];\n    var c: vec4f;\n    switch b.z >> 16u {\n");
    s.push_str("        case 1u: { c = vec4f(n, 1.0); }\n        case 2u: { c = vec4f(pe, 1.0); }\n");
    s.push_str("        case 3u: { let e = normalize(pe); c = vec4f(e - 2.0 * dot(n, e) * n, 1.0); }\n");
    s.push_str("        default: { c = tset(i, b.z & 0xffffu); }\n    }\n");
    s.push_str("    let cnt = (b.w >> 8u) & 255u;\n    if (cnt != 0u) {\n        c = u.tex[st] * c;\n        if ((b.w & 0x10000u) != 0u) {\n            let q = c[cnt - 1u];\n            if (q != 0.0) { c = vec4f(c.xy / q, c.zw); }\n        }\n    }\n    return c;\n}\n");
    let _ = write!(s, "@vertex\nfn vs({arg}: In) -> Out {{\n{moved}    var o: Out;\n");
    let _ = writeln!(s, "    var dif = {};", if l.diffuse.is_some() { "i.d.zyxw" } else { "vec4f(1.0)" });
    let _ = writeln!(s, "    var spe = {};", if l.specular.is_some() { "i.s.zyxw" } else { "vec4f(0.0)" });
    // The material's diffuse and ambient colours, for the lights lit by the
    // pixel (`ffp`'s `pixel_lights`).
    s.push_str("    var pmd = vec3f(0.0);\n    var pma = vec3f(0.0);\n");
    if l.rhw {
        s.push_str(
            "    let wq = select(1.0 / i.p.w, 1.0, i.p.w == 0.0);
    let x = (i.p.x + 0.5 - u.viewport.x) / u.viewport.z * 2.0 - 1.0;
    let y = 1.0 - (i.p.y + 0.5 - u.viewport.y) / u.viewport.w * 2.0;
    o.pos = vec4f(x * wq, y * wq, i.p.z * wq, wq);
    let pe = vec3f(0.0, 0.0, i.p.z);
    let n = vec3f(0.0);
    o.wpos = vec3f(0.0);
",
        );
    } else {
        s.push_str(
            "    let p4 = vec4f(i.p, 1.0);
    var c = wvp * p4;
    c.x += c.w / u.viewport.z;
    c.y -= c.w / u.viewport.w;
    o.pos = c;
    let pe = (wv * p4).xyz;
    o.wpos = (world * p4).xyz;
",
        );
        if l.normal.is_some() {
            s.push_str("    var n = (wv * vec4f(i.n, 0.0)).xyz;\n    if ((u.flags.x & 8u) != 0u && dot(n, n) > 0.0) { n = normalize(n); }\n");
        } else {
            s.push_str("    let n = vec3f(0.0);\n");
        }
        s.push_str(
            "    var dn = dif;
    var sn = spe;
    if ((u.flags.x & 1u) != 0u) {
        let md = msrc(u.src.x, u.mat_d, dif, spe);
        let ms = msrc(u.src.y, u.mat_s, dif, spe);
        let ma = msrc(u.src.z, u.mat_a, dif, spe);
        let me = msrc(u.src.w, u.mat_e, dif, spe);
        pmd = md.rgb;
        pma = ma.rgb;
        var ad = vec3f(0.0);
        var aa = vec3f(0.0);
        var asp = vec3f(0.0);
        // The sun (the first directional light): its part apart, for the
        // shadow.
        var sunk = 99u;
        var ads = vec3f(0.0);
        var asps = vec3f(0.0);
        for (var k = 0u; k < u.flags.w; k++) {
            let l = lt.l[k];
            var ld: vec3f;
            var att = 1.0;
            if (l.p.w == 3.0) {
                ld = -l.dir.xyz;
                if (sunk == 99u) { sunk = k; }
            } else {
                let v = l.p.xyz - pe;
                let dist = length(v);
                ld = v / max(dist, 1e-20);
                if (dist > l.dir.w) {
                    att = 0.0;
                } else {
                    att = 1.0 / max(l.att.x + l.att.y * dist + l.att.z * dist * dist, 1e-20);
                }
                if (l.p.w == 2.0) {
                    let rho = dot(-ld, l.dir.xyz);
                    if (rho <= l.spot.y) {
                        att = 0.0;
                    } else if (rho < l.spot.x) {
                        att *= pow((rho - l.spot.y) / max(l.spot.x - l.spot.y, 1e-20), l.att.w);
                    }
                }
            }
            // Lit by the pixel (the point and spot lights of the world's
            // lit things): only their specular here.
            let px = (u.ex.x & 32u) != 0u && l.p.w != 3.0;
            if (!px) { aa += att * l.a.rgb; }
            let ndl = dot(n, ld);
            if (ndl > 0.0) {
                if (!px) { ad += att * ndl * l.d.rgb; }
                if (k == sunk) { ads = att * ndl * l.d.rgb; }
                if ((u.flags.x & 4u) != 0u) {
                    var eye = vec3f(0.0, 0.0, -1.0);
                    if ((u.flags.x & 16u) != 0u) { eye = -normalize(pe); }
                    let h = normalize(ld + eye);
                    let ndh = max(dot(n, h), 0.0);
                    if (ndh > 0.0) {
                        asp += att * pow(ndh, u.fog.w) * l.s.rgb;
                        if (k == sunk) { asps = att * pow(ndh, u.fog.w) * l.s.rgb; }
                    }
                }
            }
        }
        dn = clamp(vec4f(me.rgb + ma.rgb * (u.ambient.rgb + aa) + md.rgb * (ad - ads), md.a), vec4f(0.0), vec4f(1.0));
        sn = clamp(vec4f(ms.rgb * (asp - asps), spe.a), vec4f(0.0), vec4f(1.0));
        dif = clamp(vec4f(me.rgb + ma.rgb * (u.ambient.rgb + aa) + md.rgb * ad, md.a), vec4f(0.0), vec4f(1.0));
        spe = clamp(vec4f(ms.rgb * asp, spe.a), vec4f(0.0), vec4f(1.0));
    }
",
        );
    }
    s.push_str(
        "    o.d = dif;
    o.s = spe;
    o.c0 = coords(i, 0u, pe, n);
    o.c1 = coords(i, 1u, pe, n);
    o.c2 = coords(i, 2u, pe, n);
    o.c3 = coords(i, 3u, pe, n);
    o.fog = select(pe.z, length(pe), (u.flags.z & 256u) != 0u);
    return o;
}
",
    );
    // dn, sn: the colours without the sun (lit: computed; else the same).
    let at = s.rfind("    o.d = dif;").unwrap();
    s.insert_str(at, if l.rhw { "    o.dn = dif;\n    o.sn = spe;\n" } else { "    o.dn = dn;\n    o.sn = sn;\n" });
    let at = s.rfind("    o.d = dif;").unwrap();
    s.insert_str(at, "    o.pe = pe;\n    if ((u.ex.x & 64u) != 0u) {\n        // Its place in the view isn't asked for then.\n        let wn = select(vec3f(0.0), normalize(n), dot(n, n) > 0.0) * mat3x3f(lt.view[0].xyz, lt.view[1].xyz, lt.view[2].xyz);\n        o.pe = world_lights(o.wpos, wn, pmd, pma, false);\n    }\n    o.pn = n;\n    o.md = pmd;\n    o.ma = pma;\n");
    if !l.rhw {
        // The depth before the picture: the same place as `vs`'s, to the
        // bit; its pixels where nothing behind is seen through.
        let _ = write!(s, "struct FOut {{\n    @invariant @builtin(position) pos: vec4f,\n    @location(0) c0: vec4f,\n    @location(1) {fl}a: vec2f,\n}}\n@vertex\nfn vs_first({arg}: In) -> FOut {{\n{moved}");
        let _ = writeln!(s, "    let dif = {};", if l.diffuse.is_some() { "i.d.zyxw" } else { "vec4f(1.0)" });
        let _ = writeln!(s, "    let spe = {};", if l.specular.is_some() { "i.s.zyxw" } else { "vec4f(0.0)" });
        let _ = writeln!(s, "    let n = {};", if l.normal.is_some() { "(wv * vec4f(i.n, 0.0)).xyz" } else { "vec3f(0.0)" });
        s.push_str(
            "    var o: FOut;
    let p4 = vec4f(i.p, 1.0);
    var c = wvp * p4;
    c.x += c.w / u.viewport.z;
    c.y -= c.w / u.viewport.w;
    o.pos = c;
    var k = n;
    if ((u.flags.x & 8u) != 0u && dot(n, n) > 0.0) { k = normalize(n); }
    o.c0 = coords(i, 0u, (wv * p4).xyz, k);
    o.a = vec2f(dif.a, spe.a);
    if ((u.flags.x & 1u) != 0u) { o.a = clamp(vec2f(msrc(u.src.x, u.mat_d, dif, spe).a, spe.a), vec2f(0.0), vec2f(1.0)); }
    return o;
}
@fragment
fn fs_solid() -> @location(0) vec4f { return vec4f(0.0); }
// (With something to spare: its texture's place may be a bit off `vs`'s,
// and a pixel taken for whole here must be whole there.)
@fragment
fn fs_first(i: FOut) -> @location(0) vec4f {
    let a = one_alpha(textureSample(t0, s0, i.c0.xy), i.a.x, i.a.y);
    let tested = (u.flags.x & 32u) != 0u;
    if ((u.ex.x & 16u) != 0u && tested) {
        if (coverage(a) < 1.5) { discard; }
    } else {
        if (tested && !(passes(a - 0.01) && passes(a + 0.01))) { discard; }
        if ((u.ex.x & 2u) != 0u && a < 0.99999) { discard; }
    }
    return vec4f(0.0);
}
@fragment
fn fs_veil(i: FOut) -> @location(0) vec4f {
    let a = one_alpha(textureSample(t0, s0, i.c0.xy), i.a.x, i.a.y);
    if (a >= 0.99999 || ((u.flags.x & 32u) != 0u && !passes(a - 0.01) && !passes(a) && !passes(a + 0.01))) { discard; }
    return vec4f(0.0);
}
",
        );
        // The shadow pass: the vertex where the sun sees it, the first
        // stage's coordinates for its alpha.
        s.push_str(
            "struct SOut {
    @builtin(position) pos: vec4f,
    @location(0) c0: vec4f,
}
",
        );
        let _ = write!(s, "@vertex\nfn vs_shadow({arg}: In) -> SOut {{\n{moved}");
        s.push_str(
            "    var o: SOut;
    let p4 = vec4f(i.p, 1.0);
    o.pos = sh.light * (world * p4);
    o.c0 = coords(i, 0u, (wv * p4).xyz, vec3f(0.0, 0.0, 1.0));
    return o;
}
@fragment
fn fs_shadow(i: SOut) {
    let a = textureSample(t0, s0, i.c0.xy).a;
    if ((u.sb[0].w & 1u) != 0u) {
        if ((u.flags.x & 32u) != 0u) {
            if (a * 255.0 < f32((u.flags.y >> 8u) & 255u)) { discard; }
        } else if ((u.ex.x & 2u) != 0u && a < 0.5) {
            discard;
        }
    }
}
",
        );
    }
    s
}

/// The sun's map in short: of each 8x8 texels of it and 4 around, the
/// nearest and the farthest depth (the 9 samples of a pixel reach 2 texels
/// away): a pixel nearer than all or farther than all needs no samples.
/// Two passes: by 4x4, then those by 2x2 and 1 around.
const RANGE_WGSL: &str = r#"
@group(0) @binding(0) var map: texture_2d<f32>;
@group(0) @binding(1) var each: sampler;
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment
fn fs_four(@builtin(position) p: vec4f) -> @location(0) vec4f {
    // (Four at a time.)
    let at = 4.0 * floor(p.xy) + 1.0;
    let one = 1.0 / vec2f(textureDimensions(map));
    let a = textureGather(0, map, each, at * one);
    let b = textureGather(0, map, each, (at + vec2f(2.0, 0.0)) * one);
    let c = textureGather(0, map, each, (at + vec2f(0.0, 2.0)) * one);
    let d = textureGather(0, map, each, (at + 2.0) * one);
    let lo = min(min(a, b), min(c, d));
    let hi = max(max(a, b), max(c, d));
    let r = vec2f(min(min(lo.x, lo.y), min(lo.z, lo.w)), max(max(hi.x, hi.y), max(hi.z, hi.w)));
    return vec4f(r, 0.0, 1.0);
}
@fragment
fn fs_around(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let at = 2 * vec2i(p.xy) - 1;
    let end = vec2i(textureDimensions(map)) - 1;
    var r = vec2f(1.0, 0.0);
    for (var k = 0; k < 16; k++) {
        let d = textureLoad(map, clamp(at + vec2i(k & 3, k >> 2u), vec2i(0), end), 0).rg;
        r = vec2f(min(r.x, d.x), max(r.y, d.y));
    }
    return vec4f(r, 0.0, 1.0);
}
"#;

const CLEAR_WGSL: &str = r#"
struct C { color: vec4f, z: vec4f }
@group(0) @binding(0) var<uniform> c: C;
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0);
    return vec4f(p, c.z.x, 1.0);
}
@fragment
fn fs() -> @location(0) vec4f { return c.color; }
"#;

/// The ripples on the water (bending its reflections): one tile of `WAVES_TILE`
/// world units, `WAVES` texels a side, seamless (each wave a whole number
/// of times across it), made once. A texel: its slopes (x, y; 0.5 is flat,
/// a slope of 1 at 0 and 1) and its height (0 to 1, the crests near 1).
/// Sharp waves (`exp(sin - 1)`: narrow crests, wide troughs), each pushing
/// the next (still seamless: the push is the waves'). The shader takes two
/// layers of it, scaled and moving apart: two samples, not the waves'
/// sum at every pixel.
const WAVES: usize = 256;
const WAVES_TILE: f32 = 512.0;

fn waves_texture(device: &w::Device, queue: &w::Queue) -> w::TextureView {
    use std::f32::consts::TAU;
    let n = WAVES;
    // Whole numbers of waves across the tile (512 / |k| units long: 85 to
    // 12), turned every way.
    let ks: [(f32, f32); 14] = [(6.0, 1.0), (-2.0, 5.0), (4.0, -5.0), (-7.0, -3.0), (3.0, 8.0), (9.0, -2.0), (-5.0, 9.0), (11.0, 5.0), (-12.0, 4.0), (7.0, -13.0), (15.0, 9.0), (-4.0, -18.0), (21.0, -6.0), (-17.0, 19.0)];
    let height = |x: f32, y: f32| -> f32 {
        let (mut px, mut py) = (x, y);
        let (mut h, mut total, mut weight) = (0.0, 0.0, 1.0);
        for (i, &(kx, ky)) in ks.iter().enumerate() {
            let phase = i as f32 * 1.7;
            let a = TAU * (kx * px + ky * py) + phase;
            let wv = (a.sin() - 1.0).exp();
            let dx = wv * a.cos();
            h += wv * weight;
            total += weight;
            // The push, in the tile's units (seamless: the waves repeat).
            let len = (kx * kx + ky * ky).sqrt();
            px -= kx / len * dx * weight * 0.012;
            py -= ky / len * dx * weight * 0.012;
            weight *= 0.82;
        }
        h / total
    };
    let mut hs = vec![0f32; n * n];
    for y in 0..n {
        for x in 0..n {
            hs[y * n + x] = height(x as f32 / n as f32, y as f32 / n as f32);
        }
    }
    // Slopes of a surface whose waves rise 6 units, per world unit.
    let rise = 6.0;
    let unit = WAVES_TILE / n as f32;
    let mut base = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let at = |dx: isize, dy: isize| hs[((y as isize + dy).rem_euclid(n as isize) as usize) * n + (x as isize + dx).rem_euclid(n as isize) as usize];
            let sx = (at(1, 0) - at(-1, 0)) * rise / (2.0 * unit);
            let sy = (at(0, 1) - at(0, -1)) * rise / (2.0 * unit);
            let o = (y * n + x) * 4;
            base[o] = ((sx * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            base[o + 1] = ((sy * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            base[o + 2] = (hs[y * n + x].clamp(0.0, 1.0) * 255.0).round() as u8;
            base[o + 3] = 255;
        }
    }
    let levels = n.trailing_zeros() + 1;
    let tex = device.create_texture(&w::TextureDescriptor {
        label: Some("waves"),
        size: w::Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: w::TextureFormat::Rgba8Unorm,
        usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let (mut data, mut side) = (base, n);
    for level in 0..levels {
        queue.write_texture(
            w::TexelCopyTextureInfo { texture: &tex, mip_level: level, origin: w::Origin3d::ZERO, aspect: w::TextureAspect::All },
            &data,
            w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side as u32 * 4), rows_per_image: None },
            w::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 },
        );
        if side == 1 {
            break;
        }
        // The next level: each texel four's average.
        let half = side / 2;
        let mut next = vec![0u8; half * half * 4];
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let p = |dx: usize, dy: usize| data[((2 * y + dy) * side + 2 * x + dx) * 4 + c] as u32;
                    next[(y * half + x) * 4 + c] = ((p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1) + 2) / 4) as u8;
                }
            }
        }
        (data, side) = (next, half);
    }
    tex.create_view(&Default::default())
}

/// The frame copied to the window, sharpened by AMD's contrast adaptive
/// sharpening (FidelityFX CAS, its one-pass form): the game's textures are
/// small (a ground tile 128 pixels) and drawn at the window's pixels
/// (Retina's), each texel over several pixels, filtered smooth: CAS takes
/// back the edges' contrast where it's low and leaves it where it's high
/// (no rings). `sharpness` 0 to 1 (`WC3RUN_SHARPEN`; 0: copied as it is).
fn blit_wgsl(sharpness: f32) -> String {
    format!(r#"
@group(0) @binding(0) var t: texture_2d<f32>;
struct V {{ @builtin(position) pos: vec4f, @location(0) uv: vec2f }}
@vertex
fn vs(@builtin(vertex_index) i: u32) -> V {{
    let p = vec2f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0);
    return V(vec4f(p, 0.0, 1.0), vec2f(p.x + 1.0, 1.0 - p.y) / 2.0);
}}
fn px(p: vec2i, dx: i32, dy: i32) -> vec3f {{
    let size = vec2i(textureDimensions(t));
    return textureLoad(t, clamp(p + vec2i(dx, dy), vec2i(0), size - 1), 0).rgb;
}}
@fragment
fn fs(v: V) -> @location(0) vec4f {{
    // The picture's pixel here: one each, or (a window made larger or
    // smaller) between four, each sharpened first.
    let at = v.uv * vec2f(textureDimensions(t));
    if (abs(fwidth(at.x) - 1.0) < 1e-3) {{
        return sharp(vec2i(at));
    }}
    let c = floor(at - 0.5);
    let k = at - 0.5 - c;
    let q = vec2i(c);
    return mix(mix(sharp(q), sharp(q + vec2i(1, 0)), k.x), mix(sharp(q + vec2i(0, 1)), sharp(q + vec2i(1, 1)), k.x), k.y);
}}
fn sharp(p: vec2i) -> vec4f {{
    let e = px(p, 0, 0);
    let sharpness = {sharpness:?};
    if (sharpness <= 0.0) {{
        return vec4f(e, 1.0);
    }}
    let a = px(p, -1, -1); let b = px(p, 0, -1); let c = px(p, 1, -1);
    let d = px(p, -1, 0);                        let f = px(p, 1, 0);
    let g = px(p, -1, 1);  let h = px(p, 0, 1);  let i = px(p, 1, 1);
    // The neighbourhood's soft minimum and maximum (cross plus corners).
    var mn = min(min(min(d, e), min(f, b)), h);
    mn = mn + min(mn, min(min(a, c), min(g, i)));
    var mx = max(max(max(d, e), max(f, b)), h);
    mx = mx + max(mx, max(max(a, c), max(g, i)));
    // How much to sharpen: less where the contrast is high already.
    let amp = sqrt(clamp(min(mn, 2.0 - mx) / max(mx, vec3f(1e-4)), vec3f(0.0), vec3f(1.0)));
    let w = amp * (-1.0 / mix(8.0, 5.0, sharpness));
    let o = (b * w + d * w + f * w + h * w + e) / (1.0 + 4.0 * w);
    return vec4f(clamp(o, vec3f(0.0), vec3f(1.0)), 1.0);
}}
"#)
}

/// How sharp the frame is made (`WC3RUN_SHARPEN`, 0 to 1; 0.5 by default).
fn sharpen() -> f32 {
    static S: OnceLock<f32> = OnceLock::new();
    *S.get_or_init(|| std::env::var("WC3RUN_SHARPEN").ok().and_then(|v| v.parse().ok()).unwrap_or(0.5f32).clamp(0.0, 1.0))
}


/// Where a draw's vertices (and indices) come from.
pub enum Src {
    /// The stream source from `start`.
    Stream { start: u32 },
    /// The stream source and the indices set, `num` vertices from `min`
    /// (above the base), the indices from `start`.
    Indexed { min: u32, num: u32, start: u32 },
    /// The caller's vertices.
    Up { data: u32, stride: u32 },
    /// The caller's vertices and indices.
    IndexedUp { min: u32, num: u32, indices: u32, wide: bool, data: u32, stride: u32 },
}

// Numbers' bytes as they are in memory (little-endian everywhere we are).
fn words(v: &mut Vec<u8>, w: &[u32]) {
    v.extend_from_slice(unsafe { std::slice::from_raw_parts(w.as_ptr().cast(), 4 * w.len()) });
}

fn floats(v: &mut Vec<u8>, f: &[f32]) {
    v.extend_from_slice(unsafe { std::slice::from_raw_parts(f.as_ptr().cast(), 4 * f.len()) });
}

/// What lights a draw: the same for the next ones till a light, the view or
/// the batch is another (`Dev::lit_by`).
#[derive(Clone, PartialEq, Debug)]
struct Lit {
    /// The lights' uniforms.
    l: Arc<Vec<u8>>,
    count: u32,
    /// The first directional one's way (in the world).
    sun: Option<[f32; 3]>,
    /// Its point lights by the pixel; all the world's.
    px: bool,
    all: bool,
}

/// What `Lit` is by: the device's lights, the batch, the world's, the
/// shadows on.
type LitBy = (u64, u64, bool, bool);

/// `WC3RUN_SNAP=check`: what's kept compared with it made again.
fn lit(d: &Dev, on: bool, world: bool) -> Lit {
    static NONE: OnceLock<Lit> = OnceLock::new();
    if !on {
        // Between the lit ones: they keep theirs.
        return NONE.get_or_init(|| Lit { l: Arc::new(Vec::new()), count: 0, sun: None, px: false, all: false }).clone();
    }
    static KEPT: Mutex<Option<(LitBy, Lit)>> = Mutex::new(None);
    static CHECK: OnceLock<bool> = OnceLock::new();
    static SEEN: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    let mut kept = KEPT.lock().unwrap();
    let by = |batch| (d.lit_by, batch, world, shadows());
    if let Some((k, l)) = kept.as_ref()
        && *k == by(lights::batch())
    {
        if *CHECK.get_or_init(|| std::env::var("WC3RUN_SNAP").is_ok_and(|v| v == "check")) {
            let again = lit_anew(d, world);
            if again != *l && SEEN[1].fetch_add(1, Ordering::Relaxed) < 20 {
                log::warn!("snap: other lights kept than there are: {l:?}, now {again:?}");
            }
            let n = SEEN[0].fetch_add(1, Ordering::Relaxed) + 1;
            if n % 100_000 == 0 {
                log::info!("snap: {n} draws' lights kept, {} made, {} differ", SEEN[2].load(Ordering::Relaxed), SEEN[1].load(Ordering::Relaxed));
            }
        }
        return l.clone();
    }
    SEEN[2].fetch_add(1, Ordering::Relaxed);
    let l = lit_anew(d, world);
    *kept = Some((by(lights::batch()), l.clone()));
    l
}

fn lit_anew(d: &Dev, world: bool) -> Lit {
    let mut lights: Vec<_> = {
        d.lights.values().filter(|l| l.on).take(8).map(|l| l.raw).collect()
    };
    // Lit by its point lights by the pixel; by all the world's instead of
    // the ones set, when those are the world's (the sun put back if they
    // left it out).
    let px = world && pixel_lights_on() && lights.iter().any(|raw| raw[0] != 3);
    let all = px && all_lights_on() && {
        let v = &d.view;
        let eye = [0, 1, 2].map(|i| -(0..3).map(|j| v[12 + j] * v[4 * i + j]).sum::<f32>());
        let f = |raw: &[u32; 26], i: usize| f32::from_bits(raw[i]);
        let falloff = lights.iter().find(|raw| raw[0] != 3).map_or([0.0; 2], |raw| [f(raw, 22), f(raw, 23)]);
        lights::worlds(lights.iter().filter(|raw| raw[0] != 3).map(|raw| [f(raw, 13), f(raw, 14), f(raw, 15)]), eye, [v[2], v[6], v[10]], falloff, shadows() && lamp_shadows_on())
    };
    if all && lights.len() < 8 && lights.iter().all(|raw| raw[0] != 3) {
        lights.extend(lights::sun());
    }
    let sun = lights.iter().find(|raw| raw[0] == 3).map(|raw| [f32::from_bits(raw[16]), f32::from_bits(raw[17]), f32::from_bits(raw[18])]);
    let mut lb = Vec::with_capacity(if all { L_SIZE as usize } else { lights.len() * 112 });
    for raw in &lights {
        let r = |i: usize| f32::from_bits(raw[i]);
        let view = &d.view;
        let pos = [r(13), r(14), r(15)];
        let p = [0, 1, 2].map(|j| pos[0] * view[j] + pos[1] * view[4 + j] + pos[2] * view[8 + j] + view[12 + j]);
        let dir = [r(16), r(17), r(18)];
        let mut dv = [0, 1, 2].map(|j| dir[0] * view[j] + dir[1] * view[4 + j] + dir[2] * view[8 + j]);
        let len = (dv[0] * dv[0] + dv[1] * dv[1] + dv[2] * dv[2]).sqrt();
        if len > 0.0 {
            dv = dv.map(|x| x / len);
        }
        floats(&mut lb, &[r(1), r(2), r(3), r(4), r(5), r(6), r(7), r(8), r(9), r(10), r(11), r(12)]);
        floats(&mut lb, &[p[0], p[1], p[2], raw[0] as f32]);
        floats(&mut lb, &[dv[0], dv[1], dv[2], r(19)]);
        floats(&mut lb, &[r(21), r(22), r(23), r(20)]);
        floats(&mut lb, &[(r(24) / 2.0).cos(), (r(25) / 2.0).cos(), 0.0, 0.0]);
    }
    if all {
        lb.resize(8 * 112, 0);
        floats(&mut lb, &d.view);
    }
    Lit { l: Arc::new(lb), count: lights.len() as u32, sun, px, all }
}

/// What a draw takes from the device's state.
struct Snap {
    key: PipeKey,
    u: Vec<u8>,
    l: Arc<Vec<u8>>,
    textures: [u32; 4],
    samplers: [SamplerKey; 4],
    viewport: [u32; 6],
    stream: (u32, u32),
    indices: (u32, u32),
    /// Drawn by the world's camera (a perspective one over most of the
    /// back buffer: not the interface, not a portrait).
    world: bool,
    lit: bool,
    zwrite: bool,
    /// Its world matrix the identity (the ground; what's skinned on the
    /// CPU).
    identity: bool,
    world_matrix: [f32; 16],
    camera: [f32; 16],
    /// The first directional light's direction (in the world).
    sun: Option<[f32; 3]>,
    /// The game's water (reflections over it).
    water: bool,
    /// Its sky light occluded.
    ao: bool,
    /// Pretransformed, or by an orthographic projection (the interface's).
    rhw: bool,
    ortho: bool,
    /// Its first texture stage's colour off (the vertices' colours alone).
    stage0_off: bool,
    /// The camera's matrices, and where in `u` the world's is.
    view: [f32; 16],
    proj: [f32; 16],
    world_at: usize,
    /// Whether its depth may go before the picture (`First`); whether it's
    /// seen through there (`DrawCmd::veil`).
    first: First,
    veil: bool,
}

fn snap(d: &Dev, topology: u8, strip: u8) -> Snap {
    let rs = |s: u32| device::rs(d, s);
    let l = Layout::of(d.fvf);
    let stride = if d.stream.1 != 0 { d.stream.1 } else { l.stride };
    let key = PipeKey {
        fvf: d.fvf,
        stride,
        flat: rs(9) == 1,
        topology,
        strip,
        blend: [(rs(27) != 0) as u8, rs(19) as u8, rs(20) as u8, rs(171).max(1) as u8],
        zfunc: if rs(7) != 0 { rs(23) as u8 } else { 8 },
        zwrite: rs(7) != 0 && rs(14) != 0,
        bias: rs(47).min(16) as i8,
        cull: rs(22) as u8,
        mask: rs(168) as u8,
        wire: rs(8) == 2,
        water: false,
        look: false,
        a2c: false,
        skinned: false,
        copies: false,
        spare: spare() != Spare::Off,
        one: None,
        first: First::No,
    };
    let wv = device::mul(&d.world, &d.view);
    let wvp = device::mul(&wv, &d.proj);
    let mut u = Vec::with_capacity(U_SIZE as usize);
    floats(&mut u, &wvp);
    floats(&mut u, &wv);
    for s in 0..4 {
        floats(&mut u, &d.tex_m[s]);
    }
    let [vx, vy, vw, vh, ..] = d.viewport;
    floats(&mut u, &[vx as f32, vy as f32, vw.max(1) as f32, vh.max(1) as f32]);
    let m = |i: usize| f32::from_bits(d.material[i]);
    for i in 0..4 {
        floats(&mut u, &[m(4 * i), m(4 * i + 1), m(4 * i + 2), m(4 * i + 3)]);
    }
    let c = |v: u32| device::color(v);
    // D3DMATERIAL8 is diffuse, ambient, specular, emissive: U has them in
    // that order.
    floats(&mut u, &c(rs(139)));
    debug_assert_eq!(u.len(), FOG_AT);
    floats(&mut u, &c(rs(34)));
    floats(&mut u, &[f32::from_bits(rs(36)), f32::from_bits(rs(37)), f32::from_bits(rs(38)), m(16)]);
    floats(&mut u, &c(rs(60)));
    let mut textures = [0u32; 4];
    let mut samplers = [SamplerKey { mag: 1, min: 1, mip: 0, u: 1, v: 1, aniso: 1 }; 4];
    let mut sa = [[1u32, 2, 1, 1]; 4];
    let mut sb = [[2u32, 1, 0, 0]; 4];
    let mut sc = [[0u32; 4]; 4];
    for s in 0..4 {
        let t = &d.tss[s];
        sa[s] = [t[1], t[2], t[3], t[4]];
        let bound = d.textures[s] != 0;
        textures[s] = d.textures[s];
        sb[s] = [t[5], t[6], t[11], bound as u32 | (t[24] & 0xFF) << 8 | (t[24] & 0x100) << 8];
        sc[s] = [t[26], t[27], 0, 0];
        samplers[s] = SamplerKey { mag: t[16] as u8, min: t[17] as u8, mip: t[18] as u8, u: t[13] as u8, v: t[14] as u8, aniso: t[21] as u8 };
        if t[1] == 1 {
            break;
        }
    }
    for x in sa.iter().chain(&sb) {
        words(&mut u, x);
    }
    let lit = rs(137) != 0 && !l.rhw;
    let fog_on = rs(28) != 0;
    let mode = if rs(35) != 0 {
        rs(35)
    } else if l.rhw {
        0
    } else {
        rs(140)
    };
    let fog_mode = match mode {
        1 => 1,
        2 => 2,
        3 => 3,
        _ => 0,
    };
    // Drawn by the world's camera.
    let world = !l.rhw && d.proj[11] != 0.0 && (d.height == 0 || 2 * d.viewport[3] >= d.height);
    // The terrain's fog with what a map added to it; the sky under it, whose
    // draws have none of the game's.
    let stage = crate::game::stages::current();
    let sky = stage == crate::game::stages::Stage::Sky as u32;
    let more = super::terrain_fog::now().filter(|m| world && stage != crate::game::stages::NONE && if sky { m.sky } else { fog_on });
    // The game's water over what isn't fogged as it is: the sky.
    let seen_through = more.is_some() && stage == crate::game::stages::Stage::Water as u32 && [rs(27), rs(19), rs(20)] == [1, 5, 6];
    let (mut fog_on, mut fog_mode) = (fog_on, fog_mode);
    if let Some(game) = more.filter(|_| sky).and_then(|_| crate::game::reforged_world::game_fog()) {
        fog_on = true;
        fog_mode = [3, 1, 2][game.style.min(2) as usize];
        // (Added to what's there: nothing of its own.)
        let color = if rs(27) != 0 && rs(20) == 2 { 0 } else { game.color };
        let mut v = Vec::new();
        floats(&mut v, &c(color));
        floats(&mut v, &[game.start, game.end, game.density]);
        u[FOG_AT..FOG_AT + v.len()].copy_from_slice(&v);
    }
    let Lit { l: lb, count, sun, px, all } = self::lit(d, lit, world);
    let flags = lit as u32 | (fog_on as u32) << 1 | ((rs(29) != 0) as u32) << 2 | ((rs(143) != 0) as u32) << 3 | ((rs(142) != 0) as u32) << 4 | ((rs(15) != 0) as u32) << 5 | (more.is_some() as u32) << 6 | ((more.is_some() && sky) as u32) << 7 | (seen_through as u32) << 8;
    words(&mut u, &[flags, rs(25) & 0xFF | (rs(24) & 0xFF) << 8, fog_mode | ((rs(48) != 0) as u32) << 8, count]);
    let source = |s: u32| -> u32 {
        let has = match s {
            1 => l.diffuse.is_some(),
            2 => l.specular.is_some(),
            _ => false,
        };
        if rs(141) != 0 && has { s } else { 0 }
    };
    words(&mut u, &[source(rs(145)), source(rs(146)), source(rs(147)), source(rs(148))]);
    for x in &sc {
        words(&mut u, x);
    }
    if world {
        host::loading(false);
    }
    // Reflections over it: blended as the game's water is (its alpha over
    // what's there), no depth written.
    let surface = world && crate::game::stages::is(crate::game::stages::Stage::Water) && !key.zwrite && key.blend[..3] == [1, 5, 6];
    let look = super::water_look::now().filter(|_| surface);
    let water = surface && water_on() && look.is_none_or(|l| l.mirrors());
    // Leaves, grass, fences: the world's alpha-tested (passing what's at
    // least as opaque as a high reference: the models' "transparent"
    // layers, 192), not blended or blended over what's there by their
    // alpha with depth written (those layers too), on a multisampled
    // picture: their edges by coverage, not cut, unblended (the alpha
    // once, as coverage). The ground's layers (a reference of 4, blended)
    // aren't.
    let a2c = world && a2c_on() && rs(15) != 0 && matches!(rs(25), 5 | 7) && rs(24) >= 128 && (rs(27) == 0 || (key.zwrite && rs(19) == 5 && rs(20) == 6)) && !water;
    let blend = if a2c { [0, key.blend[1], key.blend[2], key.blend[3]] } else { key.blend };
    // (An operation of a third argument, or a dot product as the alpha:
    // the whole shader's.)
    let stage = [sa[0][0], sa[0][1], sa[0][2], sa[0][3], sb[0][0], sb[0][1]];
    let one = (spare() != Spare::Off && sb[0][3] & 1 != 0 && sa[0][0] != 1 && sa[1][0] == 1 && sa[0][0] < 25 && sa[0][3] < 24 && stage.iter().all(|&x| x < 256)).then(|| stage.map(|x| x as u8));
    let key = PipeKey { water, look: look.is_some(), a2c, blend, one, ..key };
    // Ambient occlusion on the world's opaque things: the ground, doodads,
    // units, destructibles, buildings.
    let ao = world && lit && key.zwrite && (ssao_on() || contact_on()) && matches!(crate::game::stages::current(), 1 | 10 | 11 | 13 | 18);
    let world_at = u.len();
    floats(&mut u, &d.world);
    // ex: receives the sun's shadow (1), blended (2), the water's
    // reflections (4), ambient occlusion (8), alpha to coverage (16), the
    // point and spot lights by the pixel (32), all the world's (64); the time in ms (its ripples).
    // The water: the projection's _33 and _43 (the depth buffer's values to
    // distances).
    let (a, b) = if water { (d.proj[10].to_bits(), d.proj[14].to_bits()) } else { (0, 0) };
    words(&mut u, &[(world && lit) as u32 | ((rs(27) != 0) as u32) << 1 | (water as u32) << 2 | (ao as u32) << 3 | (a2c as u32) << 4 | (px as u32) << 5 | (all as u32) << 6, if water { super::water_look::time() } else { 0 }, a, b]);
    if let Some(m) = &more {
        floats(&mut u, &m.words(&d.view));
    }
    if let Some(l) = &look {
        u.resize(LOOK_AT, 0);
        floats(&mut u, &l.words());
    }
    let tested = rs(15) != 0;
    // Drawn whole where its alpha is 1: not blended, or by that alpha. Its
    // alpha known by its one texture.
    let whole = blend[0] == 0 || blend == [1, 5, 6, 1];
    let ahead = world && spare() != Spare::Off && matches!(topology, 4 | 5) && key.zwrite && key.zfunc == 4 && key.mask & 7 == 7 && !key.wire && whole;
    let veil = ahead && blend[0] != 0 && key.one.is_some();
    let first = if !ahead || crate::game::stages::current() == 2 {
        First::No
    } else if blend[0] == 0 && !tested {
        First::Solid
    } else if key.one.is_some() {
        First::Whole
    } else {
        First::No
    };
    Snap { first, veil, key, u, l: lb, textures, samplers, viewport: d.viewport, stream: d.stream, indices: d.indices, world, lit, zwrite: key.zwrite, identity: d.world == IDENTITY, world_matrix: d.world, camera: device::mul(&d.view, &d.proj), sun, water, ao, rhw: l.rhw, ortho: !l.rhw && d.proj[11] == 0.0, stage0_off: d.tss[0][1] == 1, view: d.view, proj: d.proj, world_at }
}

/// D3D's primitive type and count: the topology and the vertices (or
/// indices) drawn.
fn prim(kind: u32, count: u32) -> (u8, u32) {
    match kind {
        1 => (1, count),
        2 => (2, 2 * count),
        3 => (3, count + 1),
        5 => (5, count + 2),
        6 => (6, count + 2),
        _ => (4, 3 * count),
    }
}

fn read_index(at: u32, wide: bool, i: u32) -> u32 {
    unsafe {
        if wide {
            mem::read_u32(at + 4 * i)
        } else {
            let b = mem::slice(at + 2 * i, 2);
            u16::from_le_bytes([b[0], b[1]]) as u32
        }
    }
}

/// Where the game drew from (its return addresses on the stack, the
/// nearest first), for `WC3RUN_DRAWDUMP`.
static SITE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Whether a frame's draws are dumped (`WC3RUN_DRAWDUMP`).
pub fn dumping() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("WC3RUN_DRAWDUMP").is_some() || std::env::var("WC3RUN_SCRIPT").is_ok_and(|s| s.split(';').any(|x| x.split_once(':').is_some_and(|(_, a)| a.trim() == "dump"))))
}

/// The draw's place in the game (`dumping` only).
pub fn note_site(site: String) {
    *SITE.lock().unwrap() = site;
}

pub fn draw(kind: u32, count: u32, src: Src) {
    let _spent = Spent(0, std::time::Instant::now());
    let (topology, n) = prim(kind, count);
    if n == 0 {
        return;
    }
    let indexed = matches!(src, Src::Indexed { .. } | Src::IndexedUp { .. });
    let wide_ib = match &src {
        Src::Indexed { .. } => {
            let ib = device::with_dev(|d| d.indices.0);
            res::with(ib, |o| if let Obj::Indices(b) = o { b.fvf_or_format == 102 } else { false }).unwrap_or(false)
        }
        Src::IndexedUp { wide, .. } => *wide,
        _ => false,
    };
    // Fans become lists (of 32-bit indices); strips keep their indices' size.
    let (topo, strip) = if topology == 6 {
        (4, 0)
    } else if topology == 5 || topology == 3 {
        (topology, if indexed { if wide_ib { 2 } else { 1 } } else { 0 })
    } else {
        (topology, 0)
    };
    let Some(s) = device::try_with_dev(|d| snap(d, topo, strip)) else {
        return;
    };
    if DUMP.load(Ordering::Relaxed) {
        device::with_dev(|d| {
            let rs = |x: u32| device::rs(d, x);
            let lights: Vec<String> = d
                .lights
                .iter()
                .filter(|(_, l)| l.on)
                .map(|(k, l)| {
                    format!(
                        "{k}:t{} dir({:.2},{:.2},{:.2}) d({:.2},{:.2},{:.2}) a({:.2},{:.2},{:.2})",
                        l.raw[0],
                        f32::from_bits(l.raw[16]),
                        f32::from_bits(l.raw[17]),
                        f32::from_bits(l.raw[18]),
                        f32::from_bits(l.raw[1]),
                        f32::from_bits(l.raw[2]),
                        f32::from_bits(l.raw[3]),
                        f32::from_bits(l.raw[9]),
                        f32::from_bits(l.raw[10]),
                        f32::from_bits(l.raw[11])
                    )
                })
                .collect();
            let tex: Vec<String> = (0..2)
                .map(|i| {
                    let t = d.textures[i];
                    let sz = res::with(t, |o| if let Obj::Texture(t) = o { Some((t.levels[0].w, t.levels[0].h, t.fmt)) } else { None }).flatten();
                    format!("{t:x}{sz:?}")
                })
                .collect();
            let wid = d.world == [1.0, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
            log::info!(
                "DRAW k{kind} n{count} fvf {:#x} st{} lit{} L[{}] tex{:?} blend{} {}/{} z{}/{} aref{}:{} fog{} {:#x} cull{} vp{:?} p34 {:.2} w{} wpos({:.0},{:.0},{:.0}) op{:?} amb{:#x} mat{:?} view{:?} proj{:?} world{:?} from {}",
                d.fvf,
                s.key.stride,
                rs(137),
                lights.join(" "),
                tex,
                rs(27),
                rs(19),
                rs(20),
                rs(7),
                rs(14),
                rs(15),
                rs(24),
                rs(28),
                rs(34),
                rs(22),
                &d.viewport[..4],
                d.proj[11],
                wid,
                d.world[12],
                d.world[13],
                d.world[14],
                &d.tss[0][1..5],
                rs(139),
                // Diffuse, ambient, specular, emissive, the power.
                d.material.iter().map(|v| f32::from_bits(*v)).collect::<Vec<_>>(),
                d.view,
                d.proj,
                d.world,
                SITE.lock().unwrap()
            );
        });
    }
    let mut g = GPU.lock().unwrap();
    let Some(g) = g.as_mut() else { return };
    // The layers view: the world's picture before the interface's first
    // draw (pretransformed or by an orthographic projection), then each
    // draw a layer, as it comes (the interface's models too).
    let layer = match g.layers.as_ref() {
        Some(v) if v.started() || s.rhw || s.ortho => layer_triangles(&src, topology, n, &s),
        _ => None,
    };
    if layer.is_some() && g.layers.as_ref().is_some_and(|v| !v.started()) {
        g.submit(None);
        g.out.settle();
        let mut enc = g.device.create_command_encoder(&Default::default());
        let color = g.color.clone();
        if let Some(v) = g.layers.as_mut() {
            v.take_base(&mut enc, &color);
        }
        g.queue.submit([enc.finish()]);
    }
    g.draws += 1;
    let stride = s.key.stride;
    // The game's fog of war (16x16 textures over the ground, its shadows
    // in them too): uploaded without the shadows when we make our own.
    let fog = shadows() && s.world && s.identity && s.key.fvf == 0x112 && s.textures[0] != 0 && res::with(s.textures[0], |o| matches!(o, Obj::Texture(t) if t.fmt == 21 && t.levels[0].w == 16 && t.levels[0].h == 16)).unwrap_or(false);
    if fog {
        g.fog_texture(s.textures[0]);
    }
    if s.world {
        if g.world.camera.is_none() {
            g.world.camera = Some(s.camera);
            g.world.seen = [s.viewport[2] as f32, s.viewport[3] as f32];
        }
        if s.lit && g.world.sun.is_none() {
            g.world.sun = s.sun;
            *LAST_SUN.lock().unwrap() = s.sun;
        }
    }
    let ground = shadows() && s.world && s.lit && s.identity && !fog;

    // What may end the batch first (an upload of what it used, no room
    // left), then what's put in it.
    let mut ids = [0u64; 4];
    let mut views: Vec<w::TextureView> = Vec::with_capacity(4);
    for (id_of, &t) in ids.iter_mut().zip(&s.textures) {
        let v = if t != 0 { g.texture(t) } else { None };
        match v {
            Some((id, v)) => {
                *id_of = id;
                views.push(v);
            }
            None => views.push(g.white.view.clone()),
        }
    }
    let vertex_mem = |vb: u32| res::with(vb, |o| if let Obj::Vertices(b) = o { Some((b.mem, b.size, b.usage)) } else { None }).flatten();
    let index_mem = |ib: u32| res::with(ib, |o| if let Obj::Indices(b) = o { Some((b.mem, b.size, b.usage, b.fvf_or_format == 102)) } else { None }).flatten();
    let fan = topology == 6;
    let (vstatic, istatic) = match src {
        Src::Stream { .. } => {
            let Some((m, size, usage)) = vertex_mem(s.stream.0) else {
                return;
            };
            (g.static_buffer(s.stream.0, m, size, usage), None)
        }
        Src::Indexed { .. } => {
            let Some((m, size, usage)) = vertex_mem(s.stream.0) else {
                return;
            };
            let Some((im, isize, iusage, _)) = index_mem(s.indices.0) else {
                return;
            };
            let v = g.static_buffer(s.stream.0, m, size, usage);
            (v, if fan { None } else { g.static_buffer(s.indices.0, im, isize, iusage) })
        }
        _ => (None, None),
    };
    // Vertices the GPU is to move by their bones.
    let skinned = match src {
        Src::Indexed { min, num, .. } if vstatic.is_none() => vertex_mem(s.stream.0).and_then(|(m, _, _)| skin::standing(m + (s.indices.1 + min) * stride, num, stride)),
        _ => None,
    };
    let need = match src {
        _ if skinned.is_some() => 0,
        Src::Stream { .. } | Src::Up { .. } => n as u64 * stride.max(64) as u64,
        Src::Indexed { num, .. } | Src::IndexedUp { num, .. } => num as u64 * stride.max(64) as u64,
    } + 12 * n as u64 + 64 + stride as u64;
    g.room(U_SIZE + L_SIZE + if skinned.is_some() { 2 * skin::P_SIZE } else { 0 });
    g.room_stream(need);
    let batch = g.batch;
    for at in s.textures {
        if let Some(t) = g.texs.get_mut(&at) {
            t.batch = batch;
        }
    }
    for at in [vstatic, istatic].into_iter().flatten() {
        if let Some(b) = g.bufs.get_mut(&at) {
            b.batch = batch;
        }
    }

    // The vertices and indices: (buffer, offset) each, the base vertex.
    enum At {
        Stream(u64),
        Own(u32),
        Mesh,
    }
    // Vertices written again as they go (`between`): what goes, and where
    // in the stream they are.
    let mut flow = None;
    let (vat, iat, first, count_n, base, wide): (At, Option<At>, u32, u32, i32, bool);
    let goes = |at: u32| if between() { crate::game::smooth::vertices_going(at) } else { None };
    let fan_list = |n: u32| -> Vec<u32> { (1..n - 1).flat_map(|i| [0, i, i + 1]).collect() };
    match src {
        Src::Stream { start } => {
            let Some((mem, _, _)) = vertex_mem(s.stream.0) else {
                return;
            };
            let from = if let Some(b) = vstatic {
                vat = At::Own(b);
                start
            } else {
                let bytes = unsafe { mem::slice(mem + start * stride, n * stride) };
                if ground {
                    grow(&mut g.world, bytes, stride);
                }
                vat = At::Stream(0);
                let at = g.put_vertices(bytes, stride);
                flow = goes(mem + start * stride).map(|f| (f, at * stride, bytes.len()));
                at
            };
            if fan {
                let idx: Vec<u32> = fan_list(n).into_iter().map(|k| from + k).collect();
                iat = Some(At::Stream(g.put(&u32s(&idx))));
                (first, count_n, base, wide) = (0, idx.len() as u32, 0, true);
            } else {
                iat = None;
                (first, count_n, base, wide) = (from, n, 0, false);
            }
        }
        Src::Indexed { min, num, start } => {
            let Some((vmem, vsize, _)) = vertex_mem(s.stream.0) else {
                return;
            };
            let Some((imem, _, _, iwide)) = index_mem(s.indices.0) else {
                return;
            };
            let basev = s.indices.1;
            if let Some(b) = vstatic {
                vat = At::Own(b);
                base = basev as i32;
            } else if let Some((k, first)) = &skinned {
                vat = At::Mesh;
                base = (k.mesh.first + first) as i32 - min as i32;
                if ground {
                    let (lo, hi) = k.bounds();
                    let corners: Vec<u8> = lo.iter().chain(&hi).flat_map(|x| x.to_le_bytes()).collect();
                    grow(&mut g.world, &corners, 12);
                }
            } else {
                let from = (basev + min) * stride;
                let bytes = unsafe { mem::slice(vmem + from, (num * stride).min(vsize.saturating_sub(from))) };
                if ground {
                    grow(&mut g.world, bytes, stride);
                }
                vat = At::Stream(0);
                let at = g.put_vertices(bytes, stride);
                flow = goes(vmem + from).map(|f| (f, at * stride, bytes.len()));
                base = at as i32 - min as i32;
            }
            if fan {
                let idx: Vec<u32> = fan_list(n).into_iter().map(|k| read_index(imem, iwide, start + k)).collect();
                iat = Some(At::Stream(g.put(&u32s(&idx))));
                (first, count_n, wide) = (0, idx.len() as u32, true);
            } else if let Some(b) = istatic {
                iat = Some(At::Own(b));
                (first, count_n, wide) = (start, n, iwide);
            } else {
                let sz = if iwide { 4 } else { 2 };
                let mut v = unsafe { mem::slice(imem + start * sz, n * sz) }.to_vec();
                pad4(&mut v);
                iat = Some(At::Stream(g.put(&v)));
                (first, count_n, wide) = (0, n, iwide);
            }
        }
        Src::Up { data, stride: st } => {
            let bytes = unsafe { mem::slice(data, n * st) };
            if ground {
                grow(&mut g.world, bytes, st);
            }
            vat = At::Stream(0);
            let at = g.put_vertices(bytes, st);
            if fan {
                let idx = fan_list(n);
                iat = Some(At::Stream(g.put(&u32s(&idx))));
                (first, count_n, base, wide) = (0, idx.len() as u32, at as i32, true);
            } else {
                iat = None;
                (first, count_n, base, wide) = (at, n, 0, false);
            }
        }
        Src::IndexedUp { min, num, indices, wide: iw, data, stride: st } => {
            let bytes = unsafe { mem::slice(data + min * st, num * st) };
            if ground {
                grow(&mut g.world, bytes, st);
            }
            vat = At::Stream(0);
            base = g.put_vertices(bytes, st) as i32 - min as i32;
            if fan {
                let idx: Vec<u32> = fan_list(n).into_iter().map(|k| read_index(indices, iw, k)).collect();
                iat = Some(At::Stream(g.put(&u32s(&idx))));
                (first, count_n, wide) = (0, idx.len() as u32, true);
            } else {
                let sz = if iw { 4 } else { 2 };
                let mut v = unsafe { mem::slice(indices, n * sz) }.to_vec();
                pad4(&mut v);
                iat = Some(At::Stream(g.put(&v)));
                (first, count_n, wide) = (0, n, iw);
            }
        }
    }
    let mut key = s.key;
    if topology == 6 {
        key.strip = 0;
    }
    if let Src::Up { stride: st, .. } | Src::IndexedUp { stride: st, .. } = src {
        key.stride = st;
    }
    if skinned.is_some() {
        key.skinned = true;
        key.stride += 4;
    }
    let pipe = g.pipeline(key);
    let ahead = (s.first != First::No).then(|| (g.pipeline(PipeKey { first: s.first, ..key }), s.first));
    let plain = (spare() == Spare::Check).then(|| g.pipeline(PipeKey { spare: false, one: None, ..key }));
    let veil = s.veil.then(|| g.pipeline(PipeKey { first: First::Veil, ..key }));
    let odd = key.zwrite && (!matches!(key.zfunc, 2..=4) || key.blend[0] != 0 && !s.veil);
    let uo = g.uniform(&s.u, false);
    if between() && s.world && skinned.is_none() {
        g.going(uo, s.world_at, &s.world_matrix, &s.view, &s.proj);
    }
    if let Some((flow, at, len)) = flow {
        g.flows(flow, at, len, stride, &s);
    }
    let lo = g.uniform(&s.l, true);
    let po = skinned.as_ref().map_or(0, |(k, _)| g.palette(k));
    let group = g.group(ids, s.samplers, &views);
    let [vx, vy, vw, vh, zn, zf] = s.viewport;
    let (x, y, wd, ht) = g.rect(vx as f32, vy as f32, vw as f32, vh as f32);
    if wd <= 0.0 || ht <= 0.0 {
        return;
    }
    let (zn, zf) = (f32::from_bits(zn).clamp(0.0, 1.0), f32::from_bits(zf).clamp(0.0, 1.0));
    let (sw, sh) = g.size;
    let stream_buf = g.stream_buf.clone();
    let own = |g: &Gpu, a: u32| g.bufs.get(&a).map(|b| b.buf.clone());
    let vbuf = match vat {
        At::Stream(o) => (stream_buf.clone(), o),
        At::Own(a) => match own(g, a) {
            Some(b) => (b, 0),
            None => return,
        },
        At::Mesh => match &skinned {
            Some((k, _)) => (k.mesh.buf.clone(), 0),
            None => return,
        },
    };
    // Streamed indices bound at 0 too: their offset the first index.
    let mut first = first;
    let ibuf = match iat {
        Some(At::Stream(o)) => {
            first += (o / if wide { 4 } else { 2 }) as u32;
            Some((stream_buf.clone(), 0))
        }
        Some(At::Own(a)) => match own(g, a) {
            Some(b) => Some((b, 0)),
            None => return,
        },
        Some(At::Mesh) => return,
        None => None,
    };
    // Casters: the shadows' and the reflections' depth.
    let caster = (s.world && s.lit && s.zwrite && !fog && matches!(key.topology, 4 | 5)).then(|| g.shadow_pipeline(ShadowKey { fvf: key.fvf, stride: key.stride, topology: key.topology, strip: key.strip, skinned: key.skinned, copies: false }));
    let ball_by = |world: &[f32; 16]| {
        let set = |first: u32, n: u32| {
            let (m, size, _) = vertex_mem(s.stream.0)?;
            let from = first * stride;
            ball(unsafe { mem::slice(m + from, (n * stride).min(size.saturating_sub(from))) }, stride, world)
        };
        if let Some((k, _)) = &skinned {
            return k.ball().map(|b| ball_in(b, world));
        }
        match src {
            Src::Stream { start } => set(start, n),
            Src::Indexed { min, num, .. } => set(s.indices.1 + min, num),
            Src::Up { data, stride: st } => ball(unsafe { mem::slice(data, n * st) }, st, world),
            Src::IndexedUp { min, num, data, stride: st, .. } => ball(unsafe { mem::slice(data + min * st, num * st) }, st, world),
        }
    };
    let lamps = caster.is_some() && lights::lamps_on();
    let ball = if lamps {
        // The ground doesn't: lamps stand on it, some in it.
        ball_by(&s.world_matrix).filter(|(_, r)| !(s.identity && *r > GROUND))
    } else {
        None
    };
    let ibuf = ibuf.map(|(b, o)| (b, o, if wide { w::IndexFormat::Uint32 } else { w::IndexFormat::Uint16 }));
    let _ = (sw, sh);
    let cmd = DrawCmd { pipe, caster, ball, uo, lo, po, copies: 1, ahead, veil, odd, plain, balls: None, parts: None, group, vbuf, ibuf, first, count: count_n, base, viewport: [x, y, wd, ht, zn.min(zf), zf.max(zn)], water: s.water, ao: s.ao, world: s.world, stage: crate::game::stages::current() as u8 };
    if let Some(kept) = KEPT.lock().unwrap().as_mut() {
        let local = cmd.ball.and_then(|_| ball_by(&IDENTITY));
        let skin = skinned.map(|(k, _)| k);
        kept.push(Drawn { cmd: cmd.clone(), nth: g.cmds.len(), key, u: s.u.clone(), l: s.l.clone(), view: s.view, proj: s.proj, world_at: s.world_at, local, one_by_one: s.u[s.world_at + 64] & 96 == 32, stride: key.stride as usize, batch: g.batch, skin, samplers: s.samplers, alone: s.textures[1..] == [0; 3], fog, ground, lamps, world: s.world_matrix });
    }
    g.record(Cmd::Draw(cmd));
    if let (Some((tris, size)), Some(v)) = (layer, g.layers.as_mut()) {
        let tex = (s.textures[0] != 0 && !s.stage0_off).then(|| views[0].clone());
        v.add(&tris, tex, s.key.blend, crate::game::drawers::current(), size);
    }
}

/// A pretransformed draw's triangles for the layers view (its vertices
/// read from the game's memory, as the draw takes them): None for points
/// and lines.
fn layer_triangles(src: &Src, topology: u8, n: u32, s: &Snap) -> Option<(Vec<super::layers::V>, (f32, f32))> {
    if !matches!(topology, 4 | 5 | 6) {
        return None;
    }
    let l = Layout::of(s.key.fvf);
    let vmem = |vb: u32| res::with(vb, |o| if let Obj::Vertices(b) = o { Some(b.mem) } else { None }).flatten();
    let imem = |ib: u32| res::with(ib, |o| if let Obj::Indices(b) = o { Some((b.mem, b.fvf_or_format == 102)) } else { None }).flatten();
    // Each vertex's address, in the order drawn.
    let at: Vec<u32> = match *src {
        Src::Stream { start } => {
            let m = vmem(s.stream.0)?;
            (0..n).map(|k| m + (start + k) * s.key.stride).collect()
        }
        Src::Indexed { start, .. } => {
            let m = vmem(s.stream.0)?;
            let (im, wide) = imem(s.indices.0)?;
            (0..n).map(|k| m + (s.indices.1 + read_index(im, wide, start + k)) * s.key.stride).collect()
        }
        Src::Up { data, stride } => (0..n).map(|k| data + k * stride).collect(),
        Src::IndexedUp { indices, wide, data, stride, .. } => (0..n).map(|k| data + read_index(indices, wide, k) * stride).collect(),
    };
    let f = |a: u32| f32::from_bits(unsafe { mem::read_u32(a) });
    // Transformed vertices to the game's pixels (by the draw's world, view
    // and projection, then its viewport); None behind the eye.
    let wvp: [f32; 16] = std::array::from_fn(|i| f32::from_le_bytes(s.u[4 * i..4 * i + 4].try_into().unwrap()));
    let [vx, vy, vw, vh, ..] = s.viewport.map(|x| x as f32);
    let pixel = |a: u32| -> Option<[f32; 2]> {
        if l.rhw {
            return Some([f(a), f(a + 4)]);
        }
        let p = [f(a), f(a + 4), f(a + 8), 1.0];
        let c: [f32; 4] = std::array::from_fn(|j| (0..4).map(|k| p[k] * wvp[4 * k + j]).sum());
        (c[3] > 1e-6).then(|| [vx + (c[0] / c[3] + 1.0) / 2.0 * vw, vy + (1.0 - c[1] / c[3]) / 2.0 * vh])
    };
    let vert = |a: u32| super::layers::V {
        p: [0.0; 3],
        uv: l.tex().first().map_or([0.0; 2], |&(o, _)| [f(a + o), f(a + o + 4)]),
        c: l.diffuse.map_or(0xFFFF_FFFF, |o| unsafe { mem::read_u32(a + o) }),
    };
    let idx: Vec<usize> = match topology {
        5 => (0..at.len().saturating_sub(2)).flat_map(|j| [j, j + 1, j + 2]).collect(),
        6 => (1..at.len().saturating_sub(1)).flat_map(|j| [0, j, j + 1]).collect(),
        _ => (0..at.len() / 3 * 3).collect(),
    };
    let size = host::display().game;
    let mut tris = Vec::with_capacity(idx.len());
    for t in idx.chunks_exact(3) {
        let ps: Vec<[f32; 2]> = t.iter().filter_map(|&i| pixel(at[i])).collect();
        if ps.len() == 3 {
            for (&i, q) in t.iter().zip(ps) {
                let mut v = vert(at[i]);
                v.p = [q[0], q[1], 0.0];
                tris.push(v);
            }
        }
    }
    Some((tris, (size.0 as f32, size.1 as f32)))
}

/// The ground's bounds grown by vertices (their positions first).
fn grow(w: &mut World, bytes: &[u8], stride: u32) {
    if stride < 12 {
        return;
    }
    let (mut lo, mut hi) = (w.lo.unwrap_or([f32::MAX; 3]), w.hi.unwrap_or([f32::MIN; 3]));
    for v in bytes.chunks_exact(stride as usize) {
        for k in 0..3 {
            let c = f32::from_le_bytes(v[4 * k..4 * k + 4].try_into().unwrap());
            if c.is_finite() {
                lo[k] = lo[k].min(c);
                hi[k] = hi[k].max(c);
            }
        }
    }
    if lo[0] <= hi[0] {
        (w.lo, w.hi) = (Some(lo), Some(hi));
    }
}

fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

impl Gpu {
    /// A static buffer's GPU copy (uploaded if it changed): None for a
    /// dynamic one (its data streamed).
    fn static_buffer(&mut self, at: u32, mem: u32, size: u32, usage: u32) -> Option<u32> {
        if usage & 0x200 != 0 {
            return None;
        }
        let dirty = res::with(at, |o| match o {
            Obj::Vertices(b) | Obj::Indices(b) => std::mem::replace(&mut b.dirty, false),
            _ => false,
        })
        .unwrap_or(false);
        let have = self.bufs.get(&at).is_some_and(|b| b.size >= size as u64);
        if dirty || !have {
            if self.bufs.get(&at).is_some_and(|b| b.batch == self.batch) {
                self.flush();
            }
            let size4 = (size as u64 + 3) & !3;
            if !have {
                let buf = self.device.create_buffer(&w::BufferDescriptor { label: None, size: size4.max(4), usage: w::BufferUsages::VERTEX | w::BufferUsages::INDEX | w::BufferUsages::COPY_DST, mapped_at_creation: false });
                self.bufs.insert(at, GBuf { buf, size: size4, batch: 0 });
            }
            let mut data = unsafe { mem::slice(mem, size) }.to_vec();
            pad4(&mut data);
            let buf = self.bufs[&at].buf.clone();
            // (Not `queue.write_buffer`: a batch before may not be submitted yet.)
            self.uploads().write(&buf, &data);
            self.sent[2] += data.len() as u64;
        }
        let batch = self.batch;
        self.bufs.get_mut(&at).unwrap().batch = batch;
        Some(at)
    }
}

/// Clear: each rectangle (the viewport's if none) drawn over with the
/// colour and the depth.
pub fn clear(rects: &[(i32, i32, i32, i32)], flags: u32, argb: u32, z: f32) {
    let (color, depth) = (flags & 1 != 0, flags & 2 != 0);
    if !color && !depth {
        return;
    }
    let mut g = GPU.lock().unwrap();
    let Some(g) = g.as_mut() else { return };
    g.room(256 * rects.len() as u64 + 256);
    let c = device::color(argb);
    let pipe = g.clear_pipeline(color, depth);
    let mut b = Vec::new();
    floats(&mut b, &c);
    floats(&mut b, &[z.clamp(0.0, 1.0), 0.0, 0.0, 0.0]);
    let at = g.uni.len() as u32;
    g.uni.extend_from_slice(&b);
    g.uni.resize(at as usize + 256, 0);
    let rects: Vec<_> = rects.iter().map(|&(x0, y0, x1, y1)| g.rect(x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32)).filter(|r| r.2 >= 1.0 && r.3 >= 1.0).collect();
    g.record(Cmd::Clear { pipe, at, rects, far: depth && z >= 1.0 });
}

/// Present: the batch submitted with the back buffer copied to the
/// window (and read back for a shot).
pub fn present() {
    skin::next_frame();
    host::frame_tick();
    {
        static F: AtomicU64 = AtomicU64::new(0);
        let f = F.fetch_add(1, Ordering::Relaxed);
        let at: u64 = std::env::var("WC3RUN_DRAWDUMP").ok().and_then(|v| v.parse().ok()).unwrap_or(u64::MAX);
        let on = f == at || DUMP_NEXT.swap(false, Ordering::Relaxed);
        DUMP.store(on, Ordering::Relaxed);
        if on {
            log::info!("DRAW frame {f} begins");
        }
    }
    let mut guard = GPU.lock().unwrap();
    let Some(g) = guard.as_mut() else { return };
    // The window made larger or smaller: the surface its size (else it
    // stays outdated and nothing more is shown).
    let want = host::surface_size().unwrap_or(g.size);
    if (g.config.width, g.config.height) != want || g.out.outdated() {
        (g.config.width, g.config.height) = want;
        g.out.settle();
        g.surface.configure(&g.device, &g.config);
    }
    let shot = g.shot.take();
    waiting_words(g);
    // Joining: black till the loading screen (`join::hiding`), what it
    // waits for said on it.
    let hidden = crate::game::join::hiding().then(|| g.waiting.as_ref().map(|(_, t, group)| (t.clone(), group.clone())));
    g.submit(Some(render::End { view: host::view(), hidden, shot: shot.clone() }));
    // A shot's file is there once it's presented; the layers view uses
    // the queue and the picture itself.
    if shot.is_some() || super::layers::on() {
        g.out.settle();
    }
    if super::layers::on() && g.layers.is_none() && !g.layers_failed
        && let Some(h) = host::layers_handle()
    {
        let (size, white) = ((g.color.size().width, g.color.size().height), g.white.view.clone());
        match super::layers::View::new(&g.instance, &g.adapter, &g.device, &g.queue, h, size, white) {
            Ok(v) => g.layers = Some(v),
            Err(e) => {
                log::error!("layers: {e}");
                g.layers_failed = true;
            }
        }
    }
    crate::game::inspector::presented();
    if let Some(v) = g.layers.as_mut() {
        // A shot of the game's: the layers' beside it (`-layers.bmp`).
        let layers_shot = shot.as_ref().map(|p| p.with_extension("").with_added_extension("layers.bmp"));
        v.present(layers_shot.as_deref());
    }
    if std::env::var_os("WC3RUN_FPS").is_some() {
        // Over 300 presents: the most draws in one, the bytes on average.
        static N: AtomicU64 = AtomicU64::new(0);
        static SUM: std::sync::Mutex<(u64, u64, [u64; 3], u64, [u64; 2])> = std::sync::Mutex::new((0, 0, [0; 3], 0, [0; 2]));
        let mut a = SUM.lock().unwrap();
        a.0 = a.0.max(g.draws as u64);
        a.1 += g.batches as u64;
        for (k, s) in SPENT.iter().enumerate() {
            a.4[k] += s.swap(0, Ordering::Relaxed);
        }
        for k in 0..3 {
            a.2[k] += g.sent[k];
            a.3 = a.3.max(g.sent[0] + g.sent[1] + g.sent[2]);
        }
        if N.fetch_add(1, Ordering::Relaxed) % 300 == 299 {
            log::info!("wgpu over 300 presents: {:.2} ms a present recording draws, {:.2} ms encoding and submitting; at most {} draws, {} batches; {} pipelines, {} textures, {} static buffers; sent a present {} KB streamed, {} KB uniforms, {} KB static (at most {} KB)", a.4[0] as f64 / 300e6, a.4[1] as f64 / 300e6, a.0, a.1 / 300, g.pipes.len(), g.texs.len(), g.bufs.len(), a.2[0] / 300 / 1024, a.2[1] / 300 / 1024, a.2[2] / 300 / 1024, a.3 / 1024);
            *a = (0, 0, [0; 3], 0, [0; 2]);
        }
    }
    LAST_DRAWS.store(g.draws, Ordering::Relaxed);
    g.draws = 0;
    g.batches = 0;
    g.sent = [0; 3];
    drop(guard);
    host::pump_frame();
}

/// Joining's words (`join::waiting`) put on their texture: made again when
/// they change (the seconds), the rows they're on written alone.
fn waiting_words(g: &mut Gpu) {
    let Some((text, secs)) = crate::game::join::waiting() else {
        g.waiting = None;
        return;
    };
    let text = format!("{text}\n{}:{:02}", secs / 60, secs % 60);
    if g.waiting.as_ref().is_some_and(|(t, _, _)| *t == text) {
        return;
    }
    // (Written by the queue at once: nothing before it left to submit.)
    g.out.settle();
    let (w, h) = (g.color.size().width, g.color.size().height);
    if g.waiting.as_ref().is_none_or(|(_, t, _)| t.size().width != w || t.size().height != h) {
        let tex = g.device.create_texture(&w::TextureDescriptor {
            label: Some("waiting"),
            size: w::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            // As the picture's: a shot reads it alike.
            format: w::TextureFormat::Bgra8Unorm,
            usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST | w::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let group = g.device.create_bind_group(&w::BindGroupDescriptor { label: Some("waiting"), layout: &g.blit.get_bind_group_layout(0), entries: &[w::BindGroupEntry { binding: 0, resource: w::BindingResource::TextureView(&view) }] });
        // Black, alpha 1: a new texture's zeros are that but for alpha.
        let black: Vec<u8> = [0, 0, 0, 255].repeat((w * h) as usize);
        g.queue.write_texture(w::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: w::Origin3d::ZERO, aspect: w::TextureAspect::All }, &black, w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) }, w::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        g.waiting = Some((String::new(), tex, group));
    }
    let (rows, top, px) = waiting_picture(&text, w, h);
    let Some((said, tex, _)) = &mut g.waiting else { return };
    g.queue.write_texture(w::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: w::Origin3d { x: 0, y: top, z: 0 }, aspect: w::TextureAspect::All }, &px, w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(rows) }, w::Extent3d { width: w, height: rows, depth_or_array_layers: 1 });
    *said = text;
}

/// `text`'s lines drawn centred on a picture `w` by `h` (the system's
/// fonts, the game's gold): the rows they take, the first of them, and
/// those rows' pixels (BGRA, black under the words).
fn waiting_picture(text: &str, w: u32, h: u32) -> (u32, u32, Vec<u8>) {
    let ppem = (h / 32).max(12);
    let line = ppem * 3 / 2;
    let lines: Vec<&str> = text.lines().collect();
    let rows = (line * lines.len() as u32 + ppem).min(h);
    let top = (h - rows) / 2;
    let mut px = [0, 0, 0, 255].repeat((w * rows) as usize);
    // BGRA.
    let gold = [18.0, 210.0, 252.0];
    for (n, l) in lines.iter().enumerate() {
        let size = if n == 0 { ppem } else { ppem * 3 / 4 };
        let glyphs: Vec<(Option<crate::fonts::Glyph>, i32)> = l.chars().map(|c| {
            let gl = crate::fonts::glyph(c, size);
            let adv = gl.as_ref().map(|g| g.advance).unwrap_or(size as i32 / 3);
            (gl, adv)
        }).collect();
        let width: i32 = glyphs.iter().map(|(_, a)| a).sum();
        let mut x = (w as i32 - width) / 2;
        let base = (line * n as u32 + ppem) as i32;
        for (gl, adv) in glyphs {
            if let Some(gl) = gl {
                for gy in 0..gl.rows as i32 {
                    for gx in 0..gl.width as i32 {
                        let (tx, ty) = (x + gl.left + gx, base - gl.top + gy);
                        if tx < 0 || ty < 0 || tx >= w as i32 || ty >= rows as i32 {
                            continue;
                        }
                        let s = ((gy as u32 * gl.width + gx as u32) * 4) as usize;
                        let a = gl.rgba[s + 3] as f32 / 255.0;
                        let o = ((ty as u32 * w + tx as u32) * 4) as usize;
                        for k in 0..3 {
                            let c = if gl.color { gl.rgba[s + k] as f32 } else { gold[k] * if n == 0 { 1.0 } else { 0.7 } };
                            px[o + k] = (px[o + k] as f32 * (1.0 - a) + c * a) as u8;
                        }
                    }
                }
            }
            x += adv;
        }
    }
    (rows, top, px)
}

/// A thing in the world's own place larger than this is the ground.
const GROUND: f32 = 350.0;
const IDENTITY: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// A draw of the game's kept, to be drawn again at another place
/// (`game::scene`): its command and its uniforms.
pub struct Drawn {
    cmd: DrawCmd,
    /// Its place in the batch's commands, its pipelines' keys.
    nth: usize,
    key: PipeKey,
    u: Vec<u8>,
    l: Arc<Vec<u8>>,
    view: [f32; 16],
    proj: [f32; 16],
    world_at: usize,
    /// Its ball before the world's matrix, if it has one.
    local: Option<([f32; 3], f32)>,
    /// Lit by the lights the game chose for its place, not by all the
    /// world's: another place has others.
    one_by_one: bool,
    /// A vertex's bytes.
    stride: usize,
    /// The batch its vertices and lights are in.
    batch: u64,
    /// Its bones by the GPU: another's are other matrices.
    skin: Option<skin::Skin>,
    /// Its first texture stages' samplers; the game's fog of war's; part of
    /// the world's bounds.
    samplers: [SamplerKey; 4],
    alone: bool,
    fog: bool,
    ground: bool,
    /// It casts the lamps' shadows (it has a ball); its world matrix.
    lamps: bool,
    world: [f32; 16],
}

/// Where a copy of a draw is: its matrix, or its bones' (where the game has
/// them).
#[derive(Clone, Copy)]
pub enum Place {
    World([f32; 16]),
    Bones(u32),
}

/// The draws being kept (`keep`).
static KEPT: Mutex<Option<Vec<Drawn>>> = Mutex::new(None);

/// Whether draws may be made again by `draw_copies` (our renderer, no
/// layers view: that takes each draw's own).
pub fn copies() -> bool {
    on() && !super::layers::on()
}

/// The draws from here to `kept` kept.
pub fn keep() {
    *KEPT.lock().unwrap() = Some(Vec::new());
}

pub fn kept() -> Vec<Drawn> {
    KEPT.lock().unwrap().take().unwrap_or_default()
}

impl Drawn {
    /// The matrices of its uniforms' beginning at another place.
    fn matrices(&self, world: &[f32; 16]) -> [[f32; 16]; 2] {
        let wv = device::mul(world, &self.view);
        [device::mul(&wv, &self.proj), wv]
    }

    /// Its uniforms at another place.
    fn uniforms(&self, world: &[f32; 16]) -> Vec<u8> {
        let mut u = Vec::with_capacity(U_SIZE as usize);
        for m in self.matrices(world) {
            floats(&mut u, &m);
        }
        u.extend_from_slice(&self.u[128..self.world_at]);
        floats(&mut u, world);
        u.extend_from_slice(&self.u[self.world_at + 64..]);
        u
    }
}

/// `drawn` once more, at `place`. None: it can't be (its batch is over or
/// full, its lights are its place's): the game's to draw.
fn moved(g: &Gpu, drawn: &[Drawn], place: Place) -> Option<Vec<Drawn>> {
    let bones = matches!(place, Place::Bones(_));
    let room = g.uni.len() as u64 + drawn.len() as u64 * U_SIZE + 2 * skin::P_SIZE <= UNIFORMS;
    if !room || drawn.iter().any(|d| d.batch != g.batch || d.one_by_one || d.skin.is_some() != bones) {
        return None;
    }
    // One palette for all the draws of one mesh (its layers).
    let mut last: Option<skin::Skin> = None;
    Some(
        drawn
            .iter()
            .map(|d| {
                let cmd = d.cmd.clone();
                match (place, &d.skin) {
                    (Place::Bones(at), Some(k)) => {
                        let skin = match last.take() {
                            Some(l) if std::sync::Arc::ptr_eq(&l.mesh, &k.mesh) => l,
                            _ => skin::Skin::new(k.mesh.clone(), at),
                        };
                        last = Some(skin.clone());
                        let ball = if d.lamps { skin.ball().map(|b| ball_in(b, &d.world)).filter(|(_, r)| !(d.world == IDENTITY && *r > GROUND)) } else { None };
                        Drawn { cmd: DrawCmd { ball, ..cmd }, u: d.u.clone(), l: d.l.clone(), skin: Some(skin), ..*d }
                    }
                    (Place::World(world), _) => Drawn { cmd: DrawCmd { ball: d.local.map(|b| ball_in(b, &world)), ..cmd }, u: d.uniforms(&world), l: d.l.clone(), skin: None, ..*d },
                    (Place::Bones(_), None) => unreachable!(),
                }
            })
            .collect(),
    )
}

/// `drawn` once more, at `place`. False: not drawn (`moved`).
pub fn draw_copies(drawn: &[Drawn], place: Place) -> bool {
    let _spent = Spent(0, std::time::Instant::now());
    let mut g = GPU.lock().unwrap();
    let Some(g) = g.as_mut() else { return false };
    let Some(all) = moved(g, drawn, place) else { return false };
    for d in all {
        let uo = g.uniform(&d.u, false);
        if between() && let Place::World(world) = place {
            g.going(uo, d.world_at, &world, &d.view, &d.proj);
        }
        let po = d.skin.as_ref().map_or(0, |k| g.palette(k));
        g.draws += 1;
        g.record(Cmd::Draw(DrawCmd { uo, po, ..d.cmd }));
    }
    true
}

/// How many copies one draw is of at most: their matrices are where a
/// skinned draw's bones are.
const COPIES: usize = (skin::P_SIZE / COPY_SIZE) as usize;
const COPY_SIZE: u64 = 3 * 64;

/// `WC3RUN_INSTANCES`: copies in one draw; `=0` each a draw of its own;
/// `=check` a frame in a hundred drawn both ways, the pictures compared.
#[derive(Clone, Copy, PartialEq)]
enum Instances {
    Off,
    On,
    Check,
}

fn instances() -> Instances {
    static HOW: OnceLock<Instances> = OnceLock::new();
    *HOW.get_or_init(|| match std::env::var("WC3RUN_INSTANCES").as_deref() {
        Ok("0") => Instances::Off,
        Ok("check") => Instances::Check,
        _ => Instances::On,
    })
}

/// `WC3RUN_SPARE`: a pixel's light computed only where it's seen: the alpha
/// test before it, black by its texture without it, what's behind the
/// opaque not at all (their depth drawn first: `First`); `=0` each pixel of
/// each draw's; `=check` a frame in a hundred both ways, the pictures
/// compared.
#[derive(Clone, Copy, PartialEq)]
enum Spare {
    Off,
    On,
    Check,
}

fn spare() -> Spare {
    static HOW: OnceLock<Spare> = OnceLock::new();
    *HOW.get_or_init(|| match std::env::var("WC3RUN_SPARE").as_deref() {
        Ok("0") => Spare::Off,
        Ok("check") => Spare::Check,
        _ => Spare::On,
    })
}

/// Whether each draw of a piece may be done for all the copies before the
/// next draw: the first writes the depth of every pixel of the mesh, the
/// others are over that very depth.
fn by_layers(drawn: &[Drawn]) -> bool {
    let Some((d, over)) = drawn.split_first() else { return false };
    let whole = d.key.zwrite && d.key.zfunc == 4 && d.key.blend[0] == 0 && !d.key.a2c && d.u[FLAGS] & 32 == 0;
    let mesh = |x: &Drawn| (x.cmd.count, x.key.topology, x.key.cull, x.key.bias, x.cmd.viewport.map(f32::to_bits), x.view.map(f32::to_bits), x.proj.map(f32::to_bits));
    over.is_empty() || whole && over.iter().all(|x| matches!(x.key.zfunc, 3 | 4) && mesh(x) == mesh(d))
}

/// `drawn` at each of `places`, in as few draws as there can be: the copies
/// of a model that come one after another, their matrices beside the
/// uniforms of the first (drawn by the game right before: it goes in too).
/// False: not drawn (as `draw_copies`).
pub fn draw_run(drawn: &[Drawn], places: &[[f32; 16]]) -> bool {
    let _spent = Spent(0, std::time::Instant::now());
    let mut g = GPU.lock().unwrap();
    let Some(g) = g.as_mut() else { return false };
    if instances() == Instances::Off || super::transition::is_cursor() || !by_layers(drawn) {
        return false;
    }
    let fits = |d: &Drawn| d.batch == g.batch && !d.one_by_one && d.skin.is_none() && !d.cmd.water;
    let apart = if instances() == Instances::Check { (places.len() * drawn.len()) as u64 * U_SIZE } else { 0 };
    if g.uni.len() as u64 + apart + (places.len() as u64 + 1) * COPY_SIZE + 2 * skin::P_SIZE > UNIFORMS || !drawn.iter().all(fits) {
        return false;
    }
    // The first's own draws, if they're the last there: taken back.
    let from = drawn[0].nth;
    let last = from + drawn.len() == g.cmds.len() && drawn.iter().enumerate().all(|(i, d)| d.nth == from + i && matches!(&g.cmds[d.nth], Cmd::Draw(c) if c.uo == d.cmd.uo && c.copies == 1 && c.pipe == d.cmd.pipe));
    if places.len() + (last as usize) < 2 {
        return false;
    }
    if instances() == Instances::Check {
        for place in places {
            for d in drawn {
                let uo = g.uniform(&d.uniforms(place), false);
                g.apart.push(Cmd::Draw(DrawCmd { uo, ball: d.local.map(|b| ball_in(b, place)), ..d.cmd.clone() }));
            }
        }
    }
    if last {
        g.cmds.truncate(from);
        g.draws -= drawn.len() as u32;
    }
    let all: Vec<&[f32; 16]> = last.then_some(&drawn[0].world).into_iter().chain(places).collect();
    let pipes: Vec<_> = drawn
        .iter()
        .map(|d| {
            let k = PipeKey { copies: true, ..d.key };
            let caster = d.cmd.caster.is_some().then(|| g.shadow_pipeline(ShadowKey { fvf: k.fvf, stride: k.stride, topology: k.topology, strip: k.strip, skinned: false, copies: true }));
            let ahead = d.cmd.ahead.as_ref().map(|&(_, first)| (g.pipeline(PipeKey { first, ..k }), first));
            let plain = d.cmd.plain.is_some().then(|| g.pipeline(PipeKey { spare: false, one: None, ..k }));
            let veil = d.cmd.veil.is_some().then(|| g.pipeline(PipeKey { first: First::Veil, ..k }));
            (g.pipeline(k), caster, ahead, veil, plain)
        })
        .collect();
    for some in all.chunks(COPIES) {
        let po = g.uni.len() as u32;
        for world in some {
            if between() {
                let at = g.uni.len() as u32;
                g.going(at, 128, world, &drawn[0].view, &drawn[0].proj);
            }
            for m in drawn[0].matrices(world) {
                floats(&mut g.uni, &m);
            }
            floats(&mut g.uni, &world[..]);
        }
        g.uni.resize(g.uni.len().next_multiple_of(256), 0);
        for (d, (pipe, caster, ahead, veil, plain)) in drawn.iter().zip(&pipes) {
            let balls = d.local.map(|b| Arc::new(some.iter().map(|w| ball_in(b, w)).collect::<Vec<_>>()));
            g.draws += 1;
            g.cmds.push(Cmd::Draw(DrawCmd { pipe: pipe.clone(), caster: caster.clone(), ahead: ahead.clone(), veil: veil.clone(), plain: plain.clone(), ball: None, balls, po, copies: some.len() as u32, ..d.cmd.clone() }));
        }
    }
    true
}

/// Triangles of the ground's (`game::ground`), where the game has them: in
/// the world's own place, no colours.
#[derive(Clone, Copy)]
pub struct Part {
    pub vertices: u32,
    pub positions: u32,
    pub normals: u32,
    pub uv: u32,
    /// A strip's indices, not a list's.
    pub strip: bool,
    pub count: u32,
    pub indices: u32,
}

/// A vertex of a `Part`'s: position, normal, coordinates.
const PART_FVF: u32 = 0x112;
const PART_SIZE: usize = 32;

impl Part {
    fn write(&self, to: &mut Vec<u8>) {
        let n = self.vertices;
        let (p, q, t) = unsafe { (mem::slice(self.positions, 12 * n), mem::slice(self.normals, 12 * n), mem::slice(self.uv, 8 * n)) };
        for ((p, q), t) in p.chunks_exact(12).zip(q.chunks_exact(12)).zip(t.chunks_exact(8)) {
            to.extend_from_slice(p);
            to.extend_from_slice(q);
            to.extend_from_slice(t);
        }
    }

    /// Its triangles as a list, its first vertex the number `from`.
    fn list(&self, from: u32, to: &mut Vec<u32>) {
        let i: Vec<u32> = unsafe { mem::slice(self.indices, 2 * self.count) }.chunks_exact(2).map(|b| from + u16::from_le_bytes([b[0], b[1]]) as u32).collect();
        if self.strip {
            // Every other one the other way round.
            to.extend(i.windows(3).enumerate().flat_map(|(k, t)| if k % 2 == 0 { [t[0], t[1], t[2]] } else { [t[1], t[0], t[2]] }));
        } else {
            to.extend_from_slice(&i[..i.len() / 3 * 3]);
        }
    }
}

/// What a draw depends on of a texture but its picture: its size, levels,
/// format. None: D3D has none there.
pub type TextureKind = (u32, u32, usize, u32);

pub fn texture_kind(at: u32) -> Option<TextureKind> {
    res::with(at, |o| if let Obj::Texture(t) = o { Some((t.levels[0].w, t.levels[0].h, t.levels.len(), t.fmt)) } else { None }).flatten()
}

/// `parts` in one draw, with all else `d`'s but the texture. None: it can't
/// be (`moved`). `alike`: the lights set for each are the same; else they
/// must be all the world's.
fn joined(g: &mut Gpu, d: &Drawn, texture: u32, parts: &[Part], alike: bool) -> Option<Drawn> {
    if !(alike || d.u[d.world_at + 64] & 64 != 0) || !d.alone || d.skin.is_some() || d.cmd.water || d.world != IDENTITY || (d.key.fvf, d.stride) != (PART_FVF, PART_SIZE) || !matches!(d.key.topology, 4 | 5) || super::transition::is_cursor() {
        return None;
    }
    if d.fog {
        g.fog_texture(texture);
    }
    let (id, view) = g.texture(texture)?;
    // (An upload may end the batch, as no room may.)
    let vertices: usize = parts.iter().map(|p| p.vertices as usize * PART_SIZE).sum();
    let indices: usize = parts.iter().map(|p| 12 * p.count as usize).sum();
    if d.batch != g.batch || (g.stream.len() + vertices + indices + 256) as u64 > STREAM || g.uni.len() as u64 + U_SIZE + L_SIZE > UNIFORMS {
        return None;
    }
    let batch = g.batch;
    if let Some(t) = g.texs.get_mut(&texture) {
        t.batch = batch;
    }
    let white = g.white.view.clone();
    let group = g.group([id, 0, 0, 0], d.samplers, &[view, white.clone(), white.clone(), white]);
    g.stream.resize(g.stream.len().next_multiple_of(PART_SIZE), 0);
    let mut list = Vec::with_capacity(indices / 4);
    let mut balls = Vec::new();
    let mut before: Option<(&Part, u32)> = None;
    for p in parts {
        // (Parts of one cliff have the same vertices.)
        let from = match before {
            Some((b, from)) if (b.vertices, b.positions, b.normals, b.uv) == (p.vertices, p.positions, p.normals, p.uv) => from,
            _ => {
                let at = g.stream.len();
                p.write(&mut g.stream);
                if d.ground {
                    grow(&mut g.world, &g.stream[at..], PART_SIZE as u32);
                }
                (at / PART_SIZE) as u32
            }
        };
        before = Some((p, from));
        let first = list.len() as u32;
        p.list(from, &mut list);
        if d.lamps {
            let at = from as usize * PART_SIZE;
            let b = ball(&g.stream[at..at + p.vertices as usize * PART_SIZE], PART_SIZE as u32, &IDENTITY).filter(|(_, r)| *r <= GROUND);
            balls.extend(b.map(|b| (b, first, list.len() as u32 - first)));
        }
    }
    let first = (g.put(&u32s(&list)) / 4) as u32;
    balls.iter_mut().for_each(|b| b.1 += first);
    let k = PipeKey { topology: 4, strip: 0, ..d.key };
    let c = &d.cmd;
    let cmd = DrawCmd {
        pipe: g.pipeline(k),
        caster: c.caster.is_some().then(|| g.shadow_pipeline(ShadowKey { fvf: k.fvf, stride: k.stride, topology: 4, strip: 0, skinned: false, copies: false })),
        ahead: c.ahead.as_ref().map(|&(_, first)| (g.pipeline(PipeKey { first, ..k }), first)),
        veil: c.veil.is_some().then(|| g.pipeline(PipeKey { first: First::Veil, ..k })),
        plain: c.plain.is_some().then(|| g.pipeline(PipeKey { spare: false, one: None, ..k })),
        uo: g.uniform(&d.u, false),
        lo: g.uniform(&d.l, true),
        ball: None,
        parts: (!balls.is_empty()).then(|| Arc::new(balls)),
        group,
        vbuf: (g.stream_buf.clone(), 0),
        ibuf: Some((g.stream_buf.clone(), 0, w::IndexFormat::Uint32)),
        first,
        count: list.len() as u32,
        base: 0,
        ..c.clone()
    };
    Some(Drawn { cmd, key: k, u: d.u.clone(), l: d.l.clone(), skin: None, local: None, ..*d })
}

/// `parts` drawn in one, with all else `d`'s but the texture (D3D's
/// object). `fresh`: the game has just drawn the first of them (`d`), it
/// goes in too. `alike`: as `joined`. False: nothing drawn.
pub fn draw_parts(d: &Drawn, texture: u32, parts: &[Part], alike: bool, fresh: bool) -> bool {
    let _spent = Spent(0, std::time::Instant::now());
    let mut g = GPU.lock().unwrap();
    let Some(g) = g.as_mut() else { return false };
    // Taken back if it's the last there (the check of the copies keeps a
    // list of its own: not there).
    let last = fresh && instances() != Instances::Check && d.nth + 1 == g.cmds.len() && matches!(&g.cmds[d.nth], Cmd::Draw(c) if c.uo == d.cmd.uo && c.first == d.cmd.first && c.vbuf == d.cmd.vbuf);
    let Some(all) = joined(g, d, texture, &parts[(fresh && !last) as usize..], alike) else { return false };
    if last {
        g.cmds.pop();
        g.draws -= 1;
    }
    g.draws += 1;
    g.record(Cmd::Draw(all.cmd));
    true
}

/// What `draw_parts` would draw (the check's).
pub fn parted(d: &Drawn, texture: u32, parts: &[Part], alike: bool) -> Option<Drawn> {
    with(|g| joined(g, d, texture, parts, alike)).flatten()
}

/// Whether the triangles, their vertices and all they're drawn by are the
/// same, ours a list, the game's a list or a strip. False: another batch.
pub fn same_triangles(ours: &Drawn, theirs: &Drawn) -> Result<bool, String> {
    let g = GPU.lock().unwrap();
    let Some(g) = g.as_ref() else { return Ok(false) };
    if ours.batch != g.batch || theirs.batch != g.batch {
        return Ok(false);
    }
    let (x, y) = (&ours.cmd, &theirs.cmd);
    if (PipeKey { topology: 4, strip: 0, ..theirs.key }) != ours.key {
        return Err("another pipeline".into());
    }
    if x.group != y.group {
        return Err("another texture".into());
    }
    if x.viewport != y.viewport || x.ao != y.ao || x.odd != y.odd || x.stage != y.stage || x.caster.is_some() != y.caster.is_some() || x.ahead.as_ref().map(|a| a.1) != y.ahead.as_ref().map(|a| a.1) || x.veil.is_some() != y.veil.is_some() {
        return Err("drawn otherwise".into());
    }
    if x.parts.as_ref().map(|p| p[0].0) != y.ball {
        return Err(format!("another ball: {:?}, the game's {:?}", x.parts, y.ball));
    }
    // (How many lights the game set, where all the world's light it.)
    let count = ours.world_at - 96 + 12;
    let all = ours.u[ours.world_at + 64] & 64 != 0;
    if let Some(i) = (0..ours.u.len().max(theirs.u.len())).step_by(4).find(|&i| !(all && i == count) && ours.u.get(i..i + 4) != theirs.u.get(i..i + 4)) {
        return Err(format!("the uniform at {i} of {}", ours.u.len()));
    }
    if !all && ours.l != theirs.l {
        return Err("other lights".into());
    }
    let (Some(i), Some(j)) = (&x.ibuf, &y.ibuf) else { return Err("no indices".into()) };
    if [&i.0, &j.0, &x.vbuf.0, &y.vbuf.0].iter().any(|b| **b != g.stream_buf) || theirs.stride != PART_SIZE {
        return Err("not the stream's".into());
    }
    let vertex = |d: &DrawCmd, wide: bool, k: u32| {
        let w = if wide { 4 } else { 2 };
        let at = (d.first + k) as usize * w;
        let n = g.stream[at..at + w].iter().rev().fold(0i64, |v, b| v << 8 | *b as i64) + d.base as i64;
        &g.stream[n as usize * PART_SIZE..][..PART_SIZE]
    };
    let b: Vec<&[u8]> = (0..y.count).map(|k| vertex(y, j.2 == w::IndexFormat::Uint32, k)).collect();
    let b: Vec<&[u8]> = if theirs.key.topology == 5 { b.windows(3).enumerate().flat_map(|(k, t)| if k % 2 == 0 { [t[0], t[1], t[2]] } else { [t[1], t[0], t[2]] }).collect() } else { b };
    if b.len() != x.count as usize || (0..x.count).zip(&b).any(|(k, v)| vertex(x, true, k) != *v) {
        return Err(format!("other triangles: {} vertices, the game's {}", x.count, b.len()));
    }
    Ok(true)
}

/// What `draw_copies` would draw (the check's); none: it wouldn't.
pub fn copied(drawn: &[Drawn], place: Place) -> Option<Vec<Drawn>> {
    with(|g| moved(g, drawn, place)).flatten()
}

/// Whether two runs of draws are the same: the commands, the vertices and
/// indices, the uniforms (the lights chosen for the place aside where all
/// the world's light it). False: in another batch, not compared.
pub fn same(ours: &[Drawn], theirs: &[Drawn]) -> Result<bool, String> {
    if ours.len() != theirs.len() {
        return Err(format!("{} draws, the game's {}", ours.len(), theirs.len()));
    }
    let g = GPU.lock().unwrap();
    let Some(g) = g.as_ref() else { return Ok(false) };
    for (a, b) in ours.iter().zip(theirs) {
        if b.batch != g.batch || a.batch != b.batch {
            return Ok(false);
        }
        let (x, y) = (&a.cmd, &b.cmd);
        if x.pipe != y.pipe || x.caster != y.caster || x.group != y.group {
            return Err("another pipeline or textures".into());
        }
        if x.count != y.count || x.viewport != y.viewport || x.water != y.water || x.ao != y.ao || x.ibuf.is_some() != y.ibuf.is_some() {
            return Err(format!("another draw: {} of {}", x.count, y.count));
        }
        let near = |a: f32, b: f32| (a - b).abs() <= 1e-3 * a.abs().max(b.abs()).max(1.0);
        if !match (x.ball, y.ball) {
            (Some((p, r)), Some((q, s))) => near(r, s) && (0..3).all(|k| near(p[k], q[k])),
            (p, q) => p.is_none() && q.is_none(),
        } {
            return Err(format!("another ball: {:?}, the game's {:?}", x.ball, y.ball));
        }
        let all = a.u[a.world_at + 64] & 64 != 0;
        let lights = a.world_at - 96;
        for i in (0..a.u.len().max(b.u.len())).step_by(4) {
            let (p, q) = (a.u.get(i..i + 4), b.u.get(i..i + 4));
            // How many lights the game set.
            if p != q && !(all && i == lights + 12) {
                return Err(format!("the uniform at {i} (of {}, the world's matrix at {}): {p:?}, the game's {q:?}", a.u.len(), a.world_at));
            }
        }
        if !all && a.l != b.l {
            return Err("other lights".into());
        }
        // The bones, then the vertices each index names.
        if let (Some(p), Some(q)) = (&a.skin, &b.skin) {
            if !std::sync::Arc::ptr_eq(&p.mesh, &q.mesh) || p.palette.iter().zip(q.palette.iter()).any(|(a, b)| a.to_bits() != b.to_bits()) {
                return Err("other bones".into());
            }
        } else if a.skin.is_some() || b.skin.is_some() {
            return Err("only one has bones".into());
        }
        let meshes = a.skin.is_some() && x.vbuf == y.vbuf;
        if let (Some(i), Some(j)) = (&x.ibuf, &y.ibuf)
            && i.0 == g.stream_buf && j.0 == g.stream_buf && (meshes || x.vbuf.0 == g.stream_buf && y.vbuf.0 == g.stream_buf) && i.2 == j.2
        {
            let w = if i.2 == w::IndexFormat::Uint32 { 4 } else { 2 };
            let number = |d: &Drawn, k: u32| {
                let at = (d.cmd.first + k) as usize * w;
                let v = g.stream[at..at + w].iter().rev().fold(0u32, |v, b| v << 8 | *b as u32);
                (v as i64 + d.cmd.base as i64) as usize
            };
            let vertex = |d: &Drawn, k: u32| {
                let at = number(d, k) * d.stride;
                &g.stream[at..at + d.stride]
            };
            if a.stride != b.stride || (0..x.count).any(|k| if meshes { number(a, k) != number(b, k) } else { vertex(a, k) != vertex(b, k) }) {
                return Err("other vertices".into());
            }
        } else {
            return Err("its vertices aren't the stream's".into());
        }
    }
    Ok(true)
}

#[cfg(test)]
mod shaders {
    use super::*;

    /// Every shader's text read and checked with no GPU (a wrong one draws
    /// nothing, and nothing is the same as nothing: `WC3RUN_SPARE=check`).
    #[test]
    fn are_right() {
        use w::naga::{front::wgsl, valid};
        let right = |what: &str, text: &str| {
            let module = wgsl::parse_str(text).unwrap_or_else(|e| panic!("{what}: {}", e.emit_to_string(text)));
            valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all()).validate(&module).unwrap_or_else(|e| panic!("{what}: {}", e.emit_to_string(text)));
        };
        for (what, text) in [("occlusion", AO_WGSL), ("the sun's map in short", RANGE_WGSL), ("clear", CLEAR_WGSL)] {
            right(what, text);
        }
        right("blit", &blit_wgsl(0.5));
        // (A place; its normal, colour, texture; one the screen's; two sets.)
        for fvf in [0x2, 0x112, 0x152, 0x142, 0x144, 0x212] {
            for by in [Moved::Whole, Moved::Bones, Moved::Copies] {
                for (spare, one) in [(false, None), (true, None), (true, Some([4, 2, 1, 4, 2, 1])), (true, Some([2, 2, 0, 1, 2, 1]))] {
                    if fvf & 0xE == 4 && by != Moved::Whole {
                        continue;
                    }
                    let k = ShaderKey { fvf, flat: fvf == 0x152, by, spare, one };
                    right(&format!("fvf {fvf:#x}, spare {spare}, {one:?}"), &shader_source(k));
                }
            }
        }
    }
}
