//! The layers view (`WC3RUN_LAYERS=1`): a window of its own where a frame's
//! interface is taken apart, as a browser's 3D view of a page was. From the
//! interface's first draw (pretransformed vertices, or an orthographic
//! projection: the game's frames, their text, the cursor) each draw is a
//! layer, in the order drawn (its vertices in the game's pixels: the
//! interface's models by their projection), over the world as it was
//! before the first of them; the layers turned, pulled apart, looked at
//! from any side. The game's window is drawn as before.
//!
//! The draws are taken as the game makes them (its vertices read from its
//! memory, its textures the renderer's own on the GPU): what's shown is
//! what the frame drew, nothing made again. A frame is shown till the next
//! is whole; frozen (F), one stays while the game goes on.
//!
//! Its window: drag to turn, the wheel to come nearer, `[` `]` the layers
//! closer or further apart, R as it was, F frozen or not. A click picks
//! what's under it, the nearest layer: its frame (`game::drawers`: the
//! game's frame that drew it, its name from the game's tables) with all
//! its draws lit, said in the window's title and the log; a click on
//! nothing picks nothing.

use std::sync::{Mutex, OnceLock};
use wgpu as w;

pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("WC3RUN_LAYERS").is_ok_and(|v| v != "0"))
}

/// A vertex as the view draws it: the game's pixel, its layer (the draw's
/// number), its texture coordinate, its colour (D3D's ARGB).
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct V {
    pub p: [f32; 3],
    pub uv: [f32; 2],
    pub c: u32,
}

/// A layer: its triangles in the frame's vertices, its texture (none: its
/// colours alone), its blending (D3D's render states).
pub(super) struct Draw {
    pub first: u32,
    pub count: u32,
    pub tex: Option<w::TextureView>,
    pub blend: [u8; 4],
    /// The game's frame that drew it (0: not known).
    pub frame: u32,
}

#[derive(Default)]
struct Frame {
    verts: Vec<V>,
    draws: Vec<Draw>,
    /// The world's picture taken before the first layer.
    base: bool,
    /// The game's size in its pixels (the vertices').
    size: (f32, f32),
}

/// How it's looked at.
struct Cam {
    yaw: f32,
    pitch: f32,
    dist: f32,
    spacing: f32,
    frozen: bool,
    drag: Option<(f64, f64)>,
    at: (f64, f64),
    /// Where the left button went down (a click if it comes up there).
    down: Option<(f64, f64)>,
    /// A click to pick at, at the next present.
    pick: Option<(f64, f64)>,
    /// The left button gone down there: a frame under it dragged, else
    /// the view turned (seen at the next present).
    press: Option<(f64, f64)>,
    /// A frame dragged: it, where the drag began, its layer's depth, the
    /// corner held (resized) or none (moved).
    moving: Option<(u32, (f64, f64), f32, Option<u32>)>,
    /// The dragged frame let go (its last place made at the next present).
    release: bool,
}

impl Cam {
    const fn new() -> Cam {
        Cam { yaw: -0.7, pitch: -0.3, dist: 4.2, spacing: 0.012, frozen: false, drag: None, at: (0.0, 0.0), down: None, pick: None, press: None, moving: None, release: false }
    }
}

static CAM: Mutex<Cam> = Mutex::new(Cam::new());

/// What's picked: a frame's draws (clicked), a frame's and its
/// children's (selected in the editor), or a draw no frame is known of
/// (its number).
#[derive(Clone, Copy, PartialEq)]
enum Picked {
    None,
    Frame(u32),
    Tree(u32),
    Draw(usize),
}
static SIZE: Mutex<Option<(u32, u32)>> = Mutex::new(None);

/// The window's events (the host's).
pub fn mouse_moved(x: f64, y: f64) {
    let mut c = CAM.lock().unwrap();
    if let Some((x0, y0)) = c.drag {
        c.yaw += ((x - x0) * 0.008) as f32;
        c.pitch = (c.pitch + ((y - y0) * 0.008) as f32).clamp(-1.5, 1.5);
        c.drag = Some((x, y));
    }
    c.at = (x, y);
}

pub fn mouse_button(left: bool, down: bool) {
    let mut c = CAM.lock().unwrap();
    if left {
        c.drag = None;
        if down {
            c.down = Some(c.at);
            c.press = Some(c.at);
        } else {
            c.press = None;
            let click = c.down.take().is_some_and(|(x, y)| (x - c.at.0).abs() + (y - c.at.1).abs() < 5.0);
            if click {
                // A click: picked, a drag of no move given up.
                c.pick = Some(c.at);
                if c.moving.take().is_some() {
                    crate::game::inspector::drag_cancel();
                }
            } else if c.moving.is_some() {
                c.release = true;
            }
        }
    }
}

pub fn wheel(lines: f32) {
    let mut c = CAM.lock().unwrap();
    c.dist = (c.dist * 0.9f32.powf(lines)).clamp(0.3, 20.0);
}

/// A key's character, pressed.
pub fn key(ch: char) {
    let mut c = CAM.lock().unwrap();
    match ch.to_ascii_lowercase() {
        '[' => c.spacing = (c.spacing / 1.25).max(0.0002),
        ']' => c.spacing = (c.spacing * 1.25).min(0.2),
        'r' => {
            let frozen = c.frozen;
            *c = Cam::new();
            c.frozen = frozen;
        }
        'f' => {
            c.frozen = !c.frozen;
            log::info!("layers: {}", if c.frozen { "frozen" } else { "following the game" });
        }
        _ => {}
    }
}

pub fn resized(w: u32, h: u32) {
    *SIZE.lock().unwrap() = Some((w.max(1), h.max(1)));
}

const WGSL: &str = r#"
struct U { vp: mat4x4f, screen: vec4f }
@group(0) @binding(0) var<uniform> u: U;
@group(1) @binding(0) var t: texture_2d<f32>;
@group(1) @binding(1) var s: sampler;
struct Out { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) c: vec4f }
@vertex
fn vs(@location(0) p: vec3f, @location(1) uv: vec2f, @location(2) c: vec4f) -> Out {
    // The game's pixels to a plane 2 high, its middle at 0, the layers
    // towards the viewer.
    let x = (p.x / u.screen.x - 0.5) * 2.0 * u.screen.x / u.screen.y;
    let y = (0.5 - p.y / u.screen.y) * 2.0;
    var o: Out;
    o.pos = u.vp * vec4f(x, y, p.z * u.screen.z, 1.0);
    o.uv = uv;
    o.c = c.zyxw;
    return o;
}
@fragment
fn fs_lit(i: Out) -> @location(0) vec4f {
    let a = (textureSample(t, s, i.uv) * i.c).a;
    if a <= 0.02 { discard; }
    return vec4f(0.15, 0.55, 0.75, 1.0) * 0.6;
}
@fragment
fn fs(i: Out) -> @location(0) vec4f {
    let c = textureSample(t, s, i.uv) * i.c;
    if c.a <= 0.0 { discard; }
    return c;
}
"#;

/// The view's GPU side (the renderer's device: its textures used as
/// they are).
pub(super) struct View {
    device: w::Device,
    queue: w::Queue,
    surface: w::Surface<'static>,
    config: w::SurfaceConfiguration,
    module: w::ShaderModule,
    layout: w::PipelineLayout,
    bgl_tex: w::BindGroupLayout,
    pipes: std::collections::HashMap<[u8; 4], w::RenderPipeline>,
    /// What's picked lit (added over it).
    lit: w::RenderPipeline,
    picked: Picked,
    ubuf: w::Buffer,
    ugroup: w::BindGroup,
    sampler: w::Sampler,
    white: w::TextureView,
    vbuf: Option<(w::Buffer, u64)>,
    /// The world's picture (the back buffer before the first layer).
    base: w::Texture,
    base_view: w::TextureView,
    /// The frame being drawn and the last whole one.
    cur: Frame,
    shown: Frame,
}

impl View {
    pub fn new(instance: &w::Instance, adapter: &w::Adapter, device: &w::Device, queue: &w::Queue, handles: (raw_window_handle::RawWindowHandle, raw_window_handle::RawDisplayHandle, (u32, u32)), back: (u32, u32), white: w::TextureView) -> Result<View, String> {
        let (handle, display, (pw, ph)) = handles;
        let surface = unsafe { instance.create_surface_unsafe(w::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(display), raw_window_handle: handle }) }.map_err(|e| e.to_string())?;
        let caps = surface.get_capabilities(adapter);
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).ok_or("no surface format")?;
        let config = w::SurfaceConfiguration {
            usage: w::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: pw,
            height: ph,
            present_mode: w::PresentMode::AutoNoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            ..surface.get_default_config(adapter, pw, ph).ok_or("no surface configuration")?
        };
        surface.configure(device, &config);
        let module = device.create_shader_module(w::ShaderModuleDescriptor { label: Some("layers"), source: w::ShaderSource::Wgsl(WGSL.into()) });
        let bgl_u = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("layers' camera"),
            entries: &[w::BindGroupLayoutEntry { binding: 0, visibility: w::ShaderStages::VERTEX, ty: w::BindingType::Buffer { ty: w::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }],
        });
        let bgl_tex = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("layers' texture"),
            entries: &[
                w::BindGroupLayoutEntry { binding: 0, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable: true }, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None },
                w::BindGroupLayoutEntry { binding: 1, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Sampler(w::SamplerBindingType::Filtering), count: None },
            ],
        });
        let layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor { label: Some("layers"), bind_group_layouts: &[Some(&bgl_u), Some(&bgl_tex)], immediate_size: 0 });
        let ubuf = device.create_buffer(&w::BufferDescriptor { label: Some("layers' camera"), size: 80, usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST, mapped_at_creation: false });
        let ugroup = device.create_bind_group(&w::BindGroupDescriptor { label: Some("layers' camera"), layout: &bgl_u, entries: &[w::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() }] });
        let sampler = device.create_sampler(&w::SamplerDescriptor { label: Some("layers"), mag_filter: w::FilterMode::Linear, min_filter: w::FilterMode::Linear, ..Default::default() });
        let base = device.create_texture(&w::TextureDescriptor {
            label: Some("layers' world"),
            size: w::Extent3d { width: back.0, height: back.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format: super::gpu::COLOR,
            usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let base_view = base.create_view(&Default::default());
        log::info!("layers: a window of {pw}x{ph} pixels");
        let lit = pipeline(device, &layout, &module, "fs_lit", format, Some(w::BlendState { color: w::BlendComponent { src_factor: w::BlendFactor::One, dst_factor: w::BlendFactor::One, operation: w::BlendOperation::Add }, alpha: w::BlendComponent::OVER }));
        Ok(View { device: device.clone(), queue: queue.clone(), surface, config, module, layout, bgl_tex, pipes: Default::default(), lit, picked: Picked::None, ubuf, ugroup, sampler, white, vbuf: None, base, base_view, cur: Frame::default(), shown: Frame::default() })
    }

    /// Whether this frame's interface has begun (its world's picture
    /// taken: every draw from there a layer).
    pub fn started(&self) -> bool {
        self.cur.base || !self.cur.draws.is_empty()
    }

    /// The world's picture taken from the back buffer.
    pub fn take_base(&mut self, enc: &mut w::CommandEncoder, color: &w::Texture) {
        let s = color.size();
        if s == self.base.size() {
            enc.copy_texture_to_texture(color.as_image_copy(), self.base.as_image_copy(), w::Extent3d { width: s.width, height: s.height, depth_or_array_layers: 1 });
            self.cur.base = true;
        }
    }

    /// A draw of pretransformed vertices: its triangles (the game's
    /// pixels), its texture, its blending.
    pub fn add(&mut self, tris: &[V], tex: Option<w::TextureView>, blend: [u8; 4], frame: u32, size: (f32, f32)) {
        if tris.is_empty() {
            return;
        }
        let layer = (self.cur.draws.len() + 1) as f32;
        let first = self.cur.verts.len() as u32;
        self.cur.verts.extend(tris.iter().map(|v| V { p: [v.p[0], v.p[1], layer], ..*v }));
        self.cur.draws.push(Draw { first, count: tris.len() as u32, tex, blend, frame });
        self.cur.size = size;
    }

    fn pipeline(&mut self, blend: [u8; 4]) -> w::RenderPipeline {
        if let Some(p) = self.pipes.get(&blend) {
            return p.clone();
        }
        let p = pipeline(&self.device, &self.layout, &self.module, "fs", self.config.format, super::gpu::blend_state(blend));
        self.pipes.insert(blend, p.clone());
        p
    }

    /// The game's present: the frame drawn is whole (shown unless frozen),
    /// then drawn in the window (and into `shot`, a BMP, when asked).
    pub fn present(&mut self, shot: Option<&std::path::Path>) {
        let (frozen, yaw, pitch, dist, spacing) = {
            let c = CAM.lock().unwrap();
            (c.frozen, c.yaw, c.pitch, c.dist, c.spacing)
        };
        let done = std::mem::take(&mut self.cur);
        if !frozen && (!done.draws.is_empty() || done.base) {
            self.shown = done;
        }
        if let Some((w, h)) = SIZE.lock().unwrap().take()
            && (w, h) != (self.config.width, self.config.height)
        {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.device, &self.config);
        }
        let frame = match self.surface.get_current_texture() {
            w::CurrentSurfaceTexture::Success(t) | w::CurrentSurfaceTexture::Suboptimal(t) => t,
            w::CurrentSurfaceTexture::Outdated | w::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            _ => return,
        };
        let (gw, gh) = if self.shown.size.0 > 0.0 { self.shown.size } else { (800.0, 600.0) };
        // The world's picture as the first layer (0): two triangles over
        // the screen.
        let mut verts = Vec::with_capacity(self.shown.verts.len() + 6);
        // (first, count, texture, blending, frame, the draw's number; the
        // world's none).
        let mut draws: Vec<(u32, u32, Option<w::TextureView>, [u8; 4], u32, usize)> = Vec::new();
        if self.shown.base {
            let q = |x: f32, y: f32| V { p: [x * gw, y * gh, 0.0], uv: [x, y], c: 0xFFFF_FFFF };
            verts.extend([q(0.0, 0.0), q(1.0, 0.0), q(0.0, 1.0), q(1.0, 0.0), q(1.0, 1.0), q(0.0, 1.0)]);
            draws.push((0, 6, Some(self.base_view.clone()), [0, 2, 1, 1], 0, usize::MAX));
        }
        let off = verts.len() as u32;
        verts.extend_from_slice(&self.shown.verts);
        for (i, d) in self.shown.draws.iter().enumerate() {
            draws.push((d.first + off, d.count, d.tex.clone(), d.blend, d.frame, i));
        }
        // The camera: turned around the base screen's middle (the world's
        // picture, z 0: fixed however many layers there are over it, so a
        // layer added doesn't move the picture), a perspective of 45
        // degrees.
        let (w_, h_) = (self.config.width as f32, self.config.height as f32);
        let eye = [dist * pitch.cos() * yaw.sin(), -dist * pitch.sin(), dist * pitch.cos() * yaw.cos()];
        let vp = mul(&look_at(eye, [0.0, 0.0, 0.0]), &perspective(0.785, w_ / h_, 0.05, 100.0));
        // A click: what's under it picked (with a shot,
        // `WC3RUN_LAYERS_PICK=x,y` in the window's pixels: tests).
        let scripted = shot.and_then(|_| std::env::var("WC3RUN_LAYERS_PICK").ok()).and_then(|v| v.split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?))));
        let click = scripted.or_else(|| CAM.lock().unwrap().pick.take());
        // The left button down: on a frame with points, a drag of it (in
        // its layer's plane), else the view turned.
        // (Tests: `WC3RUN_LAYERS_DRAG=x0,y0,x1,y1`, the window's pixels,
        // a drag from one to the other at `WC3RUN_SHOT`'s frame.)
        let mut scripted_drag = shot.and_then(|_| std::env::var("WC3RUN_LAYERS_DRAG").ok()).and_then(|v| {
            let n: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (n.len() == 4).then(|| ((n[0], n[1]), (n[2], n[3])))
        });
        // The selected frame's corners: handles to resize it by.
        let handles = self.handles(gw, gh);
        // (Tests: `WC3RUN_LAYERS_RESIZE=Name,dx,dy[,POINT];...`: once
        // the frame of that name is selected, its handle (BOTTOMRIGHT by
        // default; a side's middle: TOP, LEFT, RIGHT, BOTTOM) dragged by
        // dx, dy of the window's pixels; each once, not at `WC3RUN_SHOT`'s
        // frame: its pick and drag there.)
        static RESIZED: Mutex<Vec<usize>> = Mutex::new(Vec::new());
        if let Ok(v) = std::env::var("WC3RUN_LAYERS_RESIZE")
            && scripted_drag.is_none()
            && shot.is_none()
            && let Some((f, layer, at)) = &handles
            && let Some(name) = crate::game::inspector::name_of(*f)
        {
            for (i, spec) in v.split(';').enumerate() {
                let parts: Vec<&str> = spec.split(',').map(str::trim).collect();
                let point = parts.get(3).map_or(Some(8), |p| crate::game::inspector::POINTS.iter().position(|x| x == p).map(|p| p as u32));
                if parts.len() < 3 || parts[0] != name || RESIZED.lock().unwrap().contains(&i) {
                    continue;
                }
                let (Ok(dx), Ok(dy), Some(point)) = (parts[1].parse::<f64>(), parts[2].parse::<f64>(), point) else { continue };
                let Some(&(_, px, py)) = at.iter().find(|h| h.0 == point) else { continue };
                let Some((x, y)) = project([px, py, *layer], &vp, [gw, gh, spacing], (w_, h_)) else { continue };
                RESIZED.lock().unwrap().push(i);
                log::info!("layers: {name}'s {} handle at {x:.0},{y:.0} dragged by {dx},{dy}", crate::game::inspector::POINTS[point as usize]);
                scripted_drag = Some(((x as f64, y as f64), (x as f64 + dx, y as f64 + dy)));
                break;
            }
        }
        if let Some((from, to)) = scripted_drag {
            let mut c = CAM.lock().unwrap();
            c.down = Some(from);
            c.press = Some(from);
            c.at = to;
            c.release = true;
        }
        let press = CAM.lock().unwrap().press.take();
        if let Some((x, y)) = press {
            // A handle under the pointer first (within 10 pixels).
            // A handle under the pointer (within 10 pixels: a corner's
            // before a side's middle), else a side's edge (within 6).
            let held = handles.as_ref().and_then(|(f, layer, at)| {
                let win = |px: f32, py: f32| project([px, py, *layer], &vp, [gw, gh, spacing], (w_, h_));
                let (x, y) = (x as f32, y as f32);
                at.iter()
                    .find_map(|&(point, px, py)| {
                        let (wx, wy) = win(px, py)?;
                        ((wx - x).abs() < 10.0 && (wy - y).abs() < 10.0).then_some(point)
                    })
                    .or_else(|| {
                        // Each side: its two corners (TOP: TOPLEFT to TOPRIGHT ...).
                        [(1, 0, 1), (3, 0, 2), (5, 1, 3), (7, 2, 3)].into_iter().find_map(|(side, a, b)| {
                            let ((ax, ay), (bx, by)) = (win(at[a].1, at[a].2)?, win(at[b].1, at[b].2)?);
                            let (dx, dy) = (bx - ax, by - ay);
                            let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                            ((x - ax - t * dx).hypot(y - ay - t * dy) < 6.0).then_some(side)
                        })
                    })
                    .map(|point| (*f, *layer, point))
            });
            let hit = pick(&verts, &draws, &vp, [gw, gh, spacing], (w_, h_), (x as f32, y as f32));
            let frame = hit.map(|i| (self.shown.draws[i].frame, self.shown.verts[self.shown.draws[i].first as usize].p[2]));
            let mut c = CAM.lock().unwrap();
            if let Some((f, layer, corner)) = held
                && c.down.is_some()
                && crate::game::inspector::drag_start(f, Some(corner))
            {
                c.moving = Some((f, (x, y), layer * spacing, Some(corner)));
            } else {
                match frame {
                    Some((f, z)) if f != 0 && c.down.is_some() && crate::game::inspector::drag_start(f, None) => {
                        c.moving = Some((f, (x, y), z * spacing, None));
                        drop(c);
                        self.picked = Picked::Frame(f);
                        crate::game::inspector::picked(f);
                        self.say();
                    }
                    _ => {
                        if c.down.is_some() && scripted_drag.is_none() {
                            c.drag = Some(c.at);
                        }
                        c.release = false;
                    }
                }
            }
        }
        // A frame dragged: the pointer's move in its plane, in the game's
        // 0.8 × 0.6 (the plane: 2 high, its width the game's aspect).
        let (moving, at, release) = {
            let c = CAM.lock().unwrap();
            (c.moving, c.at, c.release)
        };
        if let Some((_, start, z, _)) = moving
            && let Some(inv) = invert(&vp)
        {
            let on_plane = |(px, py): (f64, f64)| -> Option<[f32; 2]> {
                let (nx, ny) = (px as f32 / w_ * 2.0 - 1.0, 1.0 - py as f32 / h_ * 2.0);
                let p = |d: f32| -> [f32; 3] {
                    let v = [nx, ny, d, 1.0];
                    let c: [f32; 4] = std::array::from_fn(|j| (0..4).map(|k| v[k] * inv[4 * k + j]).sum());
                    [c[0] / c[3], c[1] / c[3], c[2] / c[3]]
                };
                let (a, b) = (p(0.0), p(1.0));
                let t = (z - a[2]) / (b[2] - a[2]);
                t.is_finite().then(|| [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])])
            };
            if let (Some(s), Some(e)) = (on_plane(start), on_plane(at)) {
                crate::game::inspector::drag_to((e[0] - s[0]) * gh * 0.4 / gw, (e[1] - s[1]) * 0.3, release);
            }
            if release {
                let mut c = CAM.lock().unwrap();
                c.moving = None;
                c.release = false;
                c.down = None;
            }
        }
        if shot.is_some() {
            let known = self.shown.draws.iter().filter(|d| d.frame != 0).count();
            let mut frames: Vec<u32> = self.shown.draws.iter().map(|d| d.frame).filter(|&f| f != 0).collect();
            frames.dedup();
            let names = crate::game::drawers::names();
            let list: Vec<String> = frames.iter().map(|f| names.get(f).map_or(format!("{f:#x}"), |n| n.name.clone())).collect();
            log::info!("layers: {} draws, {known} of them a frame's: {}", self.shown.draws.len(), list.join(", "));
        }
        if let Some((x, y)) = click {
            self.picked = match pick(&verts, &draws, &vp, [gw, gh, spacing], (w_, h_), (x as f32, y as f32)) {
                Some(i) if self.shown.draws[i].frame != 0 => Picked::Frame(self.shown.draws[i].frame),
                Some(i) => Picked::Draw(i),
                None => Picked::None,
            };
            crate::game::inspector::picked(match self.picked {
                Picked::Frame(f) => f,
                _ => 0,
            });
            self.say();
        }
        // Selected in the editor.
        if let Some(f) = crate::game::inspector::selected() {
            self.picked = if f == 0 { Picked::None } else { Picked::Tree(f) };
            self.say();
        }
        let under = match self.picked {
            Picked::Tree(f) => crate::game::inspector::subtree(f),
            _ => Default::default(),
        };
        // Seen from behind: the last layer first.
        if eye[2] < 0.0 {
            draws.reverse();
        }
        // A drag's snapping: the line it snapped to, across the screen on
        // the dragged frame's layer.
        if let Some((_, _, z, _)) = CAM.lock().unwrap().moving {
            let (sx, sy) = crate::game::inspector::snapped();
            let layer = z / spacing.max(1e-9) + 0.5;
            let w = gh * 0.0015;
            let q = |x: f32, y: f32| V { p: [x, y, layer], uv: [0.0, 0.0], c: 0xFFFF_CC33 };
            let first = verts.len() as u32;
            if let Some(x) = sx {
                let x = x / 0.8 * gw;
                verts.extend([q(x - w, 0.0), q(x + w, 0.0), q(x - w, gh), q(x + w, 0.0), q(x + w, gh), q(x - w, gh)]);
            }
            if let Some(y) = sy {
                let y = (0.6 - y) / 0.6 * gh;
                verts.extend([q(0.0, y - w), q(gw, y - w), q(0.0, y + w), q(gw, y - w), q(gw, y + w), q(0.0, y + w)]);
            }
            if verts.len() as u32 > first {
                draws.push((first, verts.len() as u32 - first, None, [0, 2, 1, 1], 0, usize::MAX - 1));
            }
        }
        // The selected frame's outline and its corners' handles over
        // everything, just above the frame's layer.
        if let Some((_, layer, corners)) = &handles {
            let first = verts.len() as u32;
            let half = gh * 0.008;
            // The outline: a band along each edge, inside the rectangle.
            let (l, t, r, b) = (corners[0].1, corners[0].2, corners[3].1, corners[3].2);
            let w = (gh * 0.0025).min((r - l) / 4.0).min((b - t) / 4.0);
            let band = |x0: f32, y0: f32, x1: f32, y1: f32| {
                let q = |x: f32, y: f32| V { p: [x, y, layer + 0.5], uv: [0.0, 0.0], c: 0xFF33_CCFF };
                [q(x0, y0), q(x1, y0), q(x0, y1), q(x1, y0), q(x1, y1), q(x0, y1)]
            };
            verts.extend(band(l, t, r, t + w));
            verts.extend(band(l, b - w, r, b));
            verts.extend(band(l, t + w, l + w, b - w));
            verts.extend(band(r - w, t + w, r, b - w));
            for (i, &(_, px, py)) in corners.iter().enumerate() {
                // A side's middle smaller than a corner.
                let half = if i < 4 { half } else { half * 0.6 };
                let q = |dx: f32, dy: f32| V { p: [px + dx * half, py + dy * half, layer + 0.5], uv: [0.0, 0.0], c: 0xFF33_CCFF };
                verts.extend([q(-1.0, -1.0), q(1.0, -1.0), q(-1.0, 1.0), q(1.0, -1.0), q(1.0, 1.0), q(-1.0, 1.0)]);
            }
            draws.push((first, verts.len() as u32 - first, None, [0, 2, 1, 1], 0, usize::MAX - 1));
        }
        let lit: Vec<bool> = draws
            .iter()
            .map(|d| match self.picked {
                Picked::Frame(f) => d.4 == f,
                Picked::Tree(_) => under.contains(&d.4),
                Picked::Draw(i) => d.5 == i,
                Picked::None => false,
            })
            .collect();
        let mut ub = Vec::with_capacity(80);
        for x in vp.iter().chain(&[gw, gh, spacing, 0.0]) {
            ub.extend_from_slice(&x.to_le_bytes());
        }
        self.queue.write_buffer(&self.ubuf, 0, &ub);
        let bytes: &[u8] = unsafe { std::slice::from_raw_parts(verts.as_ptr() as *const u8, verts.len() * 24) };
        let need = (bytes.len() as u64).max(24).next_multiple_of(4);
        if self.vbuf.as_ref().is_none_or(|(_, n)| *n < need) {
            let size = need.next_power_of_two();
            self.vbuf = Some((self.device.create_buffer(&w::BufferDescriptor { label: Some("layers"), size, usage: w::BufferUsages::VERTEX | w::BufferUsages::COPY_DST, mapped_at_creation: false }), size));
        }
        let vbuf = self.vbuf.as_ref().unwrap().0.clone();
        if !bytes.is_empty() {
            self.queue.write_buffer(&vbuf, 0, bytes);
        }
        let pipes: Vec<w::RenderPipeline> = draws.iter().map(|d| self.pipeline(d.3)).collect();
        let groups: Vec<w::BindGroup> = draws
            .iter()
            .map(|d| {
                let v = d.2.as_ref().unwrap_or(&self.white);
                self.device.create_bind_group(&w::BindGroupDescriptor {
                    label: None,
                    layout: &self.bgl_tex,
                    entries: &[w::BindGroupEntry { binding: 0, resource: w::BindingResource::TextureView(v) }, w::BindGroupEntry { binding: 1, resource: w::BindingResource::Sampler(&self.sampler) }],
                })
            })
            .collect();
        let view = frame.texture.create_view(&Default::default());
        let (pw, ph) = (self.config.width, self.config.height);
        let shot_tex = shot.map(|_| {
            self.device.create_texture(&w::TextureDescriptor {
                label: Some("layers' shot"),
                size: w::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: w::TextureDimension::D2,
                format: self.config.format,
                usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        });
        let row = (pw * 4).div_ceil(256) * 256;
        let readback = shot.map(|_| self.device.create_buffer(&w::BufferDescriptor { label: Some("layers' shot"), size: (row * ph) as u64, usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ, mapped_at_creation: false }));
        let mut enc = self.device.create_command_encoder(&w::CommandEncoderDescriptor { label: Some("layers") });
        let shot_view = shot_tex.as_ref().map(|t| t.create_view(&Default::default()));
        for target in std::iter::once(&view).chain(shot_view.as_ref()) {
            let mut p = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("layers"),
                color_attachments: &[Some(w::RenderPassColorAttachment { view: target, depth_slice: None, resolve_target: None, ops: w::Operations { load: w::LoadOp::Clear(w::Color { r: 0.11, g: 0.11, b: 0.13, a: 1.0 }), store: w::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_bind_group(0, &self.ugroup, &[]);
            p.set_vertex_buffer(0, vbuf.slice(..));
            for ((d, pipe), group) in draws.iter().zip(&pipes).zip(&groups) {
                p.set_pipeline(pipe);
                p.set_bind_group(1, group, &[]);
                p.draw(d.0..d.0 + d.1, 0..1);
            }
            // What's picked, lit over all.
            p.set_pipeline(&self.lit);
            for ((d, group), &on) in draws.iter().zip(&groups).zip(&lit) {
                if on {
                    p.set_bind_group(1, group, &[]);
                    p.draw(d.0..d.0 + d.1, 0..1);
                }
            }
        }
        if let (Some(t), Some(b)) = (&shot_tex, &readback) {
            enc.copy_texture_to_buffer(
                w::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: w::Origin3d::ZERO, aspect: w::TextureAspect::All },
                w::TexelCopyBufferInfo { buffer: b, layout: w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(ph) } },
                w::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
            );
        }
        self.queue.submit([enc.finish()]);
        if let (Some(path), Some(b)) = (shot, readback) {
            b.slice(..).map_async(w::MapMode::Read, |_| {});
            let _ = self.device.poll(w::PollType::wait_indefinitely());
            if let Ok(data) = b.slice(..).get_mapped_range() {
                let mut px = Vec::with_capacity((pw * ph * 4) as usize);
                for y in 0..ph {
                    px.extend_from_slice(&data[(y * row) as usize..][..(pw * 4) as usize]);
                }
                drop(data);
                crate::win::host::write_bmp(path, pw, ph, &px, true);
                log::info!("layers: {} ({} layers)", path.display(), self.shown.draws.len());
            }
        }
        self.queue.present(frame);
    }
}

fn pipeline(device: &w::Device, layout: &w::PipelineLayout, module: &w::ShaderModule, fs: &str, format: w::TextureFormat, blend: Option<w::BlendState>) -> w::RenderPipeline {
    let attrs = [
        w::VertexAttribute { format: w::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
        w::VertexAttribute { format: w::VertexFormat::Float32x2, offset: 12, shader_location: 1 },
        w::VertexAttribute { format: w::VertexFormat::Unorm8x4, offset: 20, shader_location: 2 },
    ];
    device.create_render_pipeline(&w::RenderPipelineDescriptor {
        label: Some("layers"),
        layout: Some(layout),
        vertex: w::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(w::VertexBufferLayout { array_stride: 24, step_mode: w::VertexStepMode::Vertex, attributes: &attrs })] },
        primitive: w::PrimitiveState { topology: w::PrimitiveTopology::TriangleList, ..Default::default() },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(w::FragmentState { module, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(w::ColorTargetState { format, blend, write_mask: w::ColorWrites::ALL })] }),
        multiview_mask: None,
        cache: None,
    })
}

/// The nearest of the draws' triangles under a pixel of the window (`vp`
/// the camera, the vertices as the shader places them): its draw.
fn pick(verts: &[V], draws: &[(u32, u32, Option<w::TextureView>, [u8; 4], u32, usize)], vp: &[f32; 16], screen: [f32; 3], window: (f32, f32), at: (f32, f32)) -> Option<usize> {
    let place = |v: &V| -> Option<[f32; 3]> {
        let p = [(v.p[0] / screen[0] - 0.5) * 2.0 * screen[0] / screen[1], (0.5 - v.p[1] / screen[1]) * 2.0, v.p[2] * screen[2], 1.0];
        let c: [f32; 4] = std::array::from_fn(|j| (0..4).map(|k| p[k] * vp[4 * k + j]).sum());
        (c[3] > 1e-6).then(|| [(c[0] / c[3] + 1.0) / 2.0 * window.0, (1.0 - c[1] / c[3]) / 2.0 * window.1, c[2] / c[3]])
    };
    let mut best: Option<(f32, usize)> = None;
    for d in draws.iter().skip_while(|d| d.5 == usize::MAX) {
        for t in verts[d.0 as usize..(d.0 + d.1) as usize].chunks_exact(3) {
            let (Some(a), Some(b), Some(c)) = (place(&t[0]), place(&t[1]), place(&t[2])) else { continue };
            let cross = |p: [f32; 3], q: [f32; 3]| (q[0] - p[0]) * (at.1 - p[1]) - (q[1] - p[1]) * (at.0 - p[0]);
            let (s0, s1, s2) = (cross(a, b), cross(b, c), cross(c, a));
            if (s0 >= 0.0 && s1 >= 0.0 && s2 >= 0.0) || (s0 <= 0.0 && s1 <= 0.0 && s2 <= 0.0) {
                let z = (a[2] + b[2] + c[2]) / 3.0;
                if best.is_none_or(|(bz, _)| z < bz) {
                    best = Some((z, d.5));
                }
            }
        }
    }
    best.map(|(_, i)| i)
}

/// A point in the game's pixels on a layer to the window's pixels.
fn project(p: [f32; 3], vp: &[f32; 16], screen: [f32; 3], window: (f32, f32)) -> Option<(f32, f32)> {
    let v = [(p[0] / screen[0] - 0.5) * 2.0 * screen[0] / screen[1], (0.5 - p[1] / screen[1]) * 2.0, p[2] * screen[2], 1.0];
    let c: [f32; 4] = std::array::from_fn(|j| (0..4).map(|k| v[k] * vp[4 * k + j]).sum());
    (c[3] > 1e-6).then(|| ((c[0] / c[3] + 1.0) / 2.0 * window.0, (1.0 - c[1] / c[3]) / 2.0 * window.1))
}

impl View {
    /// The selected frame's corners (TOPLEFT, TOPRIGHT, BOTTOMLEFT,
    /// BOTTOMRIGHT) and its sides' middles (TOP, LEFT, RIGHT, BOTTOM):
    /// their points' numbers, in the game's pixels, on its topmost
    /// layer (its own draws', else its children's, else the world's), if
    /// it's one with points.
    fn handles(&self, gw: f32, gh: f32) -> Option<(u32, f32, [(u32, f32, f32); 8])> {
        let f = match self.picked {
            Picked::Frame(f) | Picked::Tree(f) => f,
            _ => return None,
        };
        let [l, b, r, t] = crate::game::inspector::rect_of(f)?;
        // Not laid out yet (loading): nothing to hold.
        if r - l < 1e-4 || t - b < 1e-4 {
            return None;
        }
        let under = crate::game::inspector::subtree(f);
        let top = |set: &dyn Fn(u32) -> bool| self.shown.draws.iter().filter(|d| set(d.frame)).map(|d| self.shown.verts[d.first as usize].p[2]).fold(None, |m: Option<f32>, z| Some(m.map_or(z, |m| m.max(z))));
        let layer = top(&|d| d == f).or_else(|| top(&|d| under.contains(&d))).unwrap_or(0.0);
        let (x, y) = (|v: f32| v / 0.8 * gw, |v: f32| (0.6 - v) / 0.6 * gh);
        let (cx, cy) = (x((l + r) / 2.0), y((t + b) / 2.0));
        Some((f, layer, [(0, x(l), y(t)), (2, x(r), y(t)), (6, x(l), y(b)), (8, x(r), y(b)), (1, cx, y(t)), (3, x(l), cy), (5, x(r), cy), (7, cx, y(b))]))
    }

    /// What's picked, said in the window's title and the log.
    fn say(&self) {
        let draws = |f: &dyn Fn(&Draw) -> bool| self.shown.draws.iter().filter(|d| f(d)).count();
        let text = match self.picked {
            Picked::None => "Layers".to_string(),
            Picked::Frame(f) => {
                let n = draws(&|d| d.frame == f);
                format!("{}: {n} draws", crate::game::inspector::describe(f))
            }
            Picked::Tree(f) => {
                let under = crate::game::inspector::subtree(f);
                let n = draws(&|d| under.contains(&d.frame));
                format!("{}: {n} draws, its children's with its", crate::game::inspector::describe(f))
            }
            Picked::Draw(i) => format!("draw {i}: its frame not known"),
        };
        log::info!("layers: picked {text}");
        crate::win::host::set_layers_title(&text);
    }
}

/// Row vectors (D3D's), as the renderer's matrices.
fn mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut r = [0.0; 16];
    for i in 0..4 {
        for j in 0..4 {
            r[4 * i + j] = (0..4).map(|k| a[4 * i + k] * b[4 * k + j]).sum();
        }
    }
    r
}

/// The view matrix (right handed: the camera looks down its -z), as a
/// column-major `mat4x4f` reads row vectors' matrices transposed: the
/// shader's `vp * v` is `v * M` here.
fn look_at(eye: [f32; 3], at: [f32; 3]) -> [f32; 16] {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let norm = |a: [f32; 3]| {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
        [a[0] / l, a[1] / l, a[2] / l]
    };
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let z = norm(sub(eye, at));
    let x = norm(cross([0.0, 1.0, 0.0], z));
    let y = cross(z, x);
    [x[0], y[0], z[0], 0.0, x[1], y[1], z[1], 0.0, x[2], y[2], z[2], 0.0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1.0]
}

/// A 4 × 4 matrix's inverse (Gauss-Jordan), if it has one.
fn invert(m: &[f32; 16]) -> Option<[f32; 16]> {
    let mut a: [[f64; 8]; 4] = std::array::from_fn(|i| std::array::from_fn(|j| if j < 4 { m[4 * i + j] as f64 } else if j - 4 == i { 1.0 } else { 0.0 }));
    for col in 0..4 {
        let p = (col..4).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))?;
        if a[p][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, p);
        let d = a[col][col];
        a[col].iter_mut().for_each(|v| *v /= d);
        for i in 0..4 {
            if i != col {
                let f = a[i][col];
                for j in 0..8 {
                    a[i][j] -= f * a[col][j];
                }
            }
        }
    }
    Some(std::array::from_fn(|k| a[k / 4][4 + k % 4] as f32))
}

/// A perspective (right handed, depth 0 to 1), row vectors.
fn perspective(fovy: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let f = 1.0 / (fovy / 2.0).tan();
    let r = far / (near - far);
    [f / aspect, 0.0, 0.0, 0.0, 0.0, f, 0.0, 0.0, 0.0, 0.0, r, -1.0, 0.0, 0.0, near * r, 0.0]
}
