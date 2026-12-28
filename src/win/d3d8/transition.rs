//! The screen frozen and brought back by a transition (`game::screen`'s
//! natives), on the render thread, at a frame's end:
//!
//! - the picture frozen is the last one shown, without the cursor: the
//!   cursor's draws are recorded apart (`Job::top`) and drawn last, over
//!   everything, what's under it kept before (a square of the picture,
//!   put back when the picture's frozen);
//! - the game goes on being drawn as ever; over it is put the frozen
//!   picture, or a transition of it (`from`) to the game's (`to`): a
//!   shader of the gl-transitions crate, its uniforms at the time;
//! - then the cursor.
//!
//! A map that uses none of it (`track`) has its cursor among the others'
//! draws: nothing more is done for it.

use super::render::Out;
use super::*;
use gl_transitions::{ParamValues, Transition};
use std::sync::Arc;
use std::time::Instant;

/// A frozen picture nobody took away goes by itself.
const LONGEST: f32 = 30.0;

/// The most a transition goes on in one frame, seconds: a long one (the
/// game's first after a load) doesn't take it over its whole length.
const STEP: f32 = 0.1;

/// What the script asked of the screen.
pub enum Order {
    /// The last picture shown stays, unless one already does.
    Freeze,
    /// From the frozen picture (the last shown if there's none) to the game.
    Start(Box<Start>),
    /// The last picture shown may be wanted at this frame's end: kept till
    /// then if the frame's draws come in several batches.
    Hold,
    /// The game's picture as it is (another game).
    Clear,
}

pub struct Start {
    pub params: ParamValues,
    pub seconds: f32,
    /// The transition's own textures, in its order.
    pub textures: Vec<Image>,
}

/// A picture, RGBA.
#[derive(Clone)]
pub struct Image {
    pub size: (u32, u32),
    pub rgba: Vec<u8>,
}

impl Image {
    /// Where a transition's texture isn't given: lighter to the right (a
    /// wipe across, by its red), and down (its green).
    pub fn ramp() -> Image {
        let n = 256u32;
        Image { size: (n, n), rgba: (0..n * n).flat_map(|i| [(i % n) as u8, (i / n) as u8, 128, 255]).collect() }
    }
}

/// The cursor's draws recorded apart (a map with the natives in it).
static TRACKED: AtomicBool = AtomicBool::new(false);
/// The cursor is being drawn.
static CURSOR: AtomicBool = AtomicBool::new(false);

pub fn track(on: bool) {
    TRACKED.store(on, Ordering::Relaxed);
}

pub fn tracked() -> bool {
    TRACKED.load(Ordering::Relaxed)
}

/// The game is about to draw its cursor, has drawn it.
pub fn cursor(on: bool) {
    CURSOR.store(on && (tracked() || super::between()), Ordering::Relaxed);
}

pub(super) fn is_cursor() -> bool {
    CURSOR.load(Ordering::Relaxed)
}

/// Said to the render thread with the next batch.
pub fn order(o: Order) {
    with(|g| {
        if let Order::Start(s) = &o {
            prepare(&g.device, s.params.transition());
        }
        g.orders.push(o);
    });
}

/// A transition's pipeline, being made (its shader compiled) from now on,
/// so it's there by its start.
pub fn soon(t: &'static Transition) {
    with(|g| prepare(&g.device, t));
}

type Pipe = Arc<OnceLock<w::RenderPipeline>>;
static PIPES: Mutex<Vec<(&'static str, Pipe)>> = Mutex::new(Vec::new());

fn slot(name: &'static str) -> (Pipe, bool) {
    let mut p = PIPES.lock().unwrap();
    if let Some((_, p)) = p.iter().find(|(n, _)| *n == name) {
        return (p.clone(), false);
    }
    let made = Pipe::default();
    p.push((name, made.clone()));
    (made, true)
}

fn prepare(device: &w::Device, t: &'static Transition) {
    let (pipe, new) = slot(t.name());
    if new {
        let device = device.clone();
        let _ = std::thread::Builder::new().name("transition".into()).spawn(move || {
            pipe.get_or_init(|| pipeline(&device, t));
        });
    }
}

const COVER_WGSL: &str = "
@group(0) @binding(0) var t: texture_2d<f32>;
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
// The game's picture: its alpha is anything.
@fragment
fn game(@builtin(position) p: vec4f) -> @location(0) vec4f {
    return vec4f(textureLoad(t, vec2i(p.xy), 0).rgb, 1.0);
}
// A transition's: what it leaves clear is black.
@fragment
fn made(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let c = textureLoad(t, vec2i(p.xy), 0);
    return vec4f(c.rgb * clamp(c.a, 0.0, 1.0), 1.0);
}
";

/// The corners' coordinates, from the bottom left (OpenGL's).
const VERTEX_WGSL: &str = "
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex
fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0);
    return V(vec4f(p, 0.0, 1.0), (p + 1.0) / 2.0);
}
";

fn picture(device: &w::Device, label: &str, (width, height): (u32, u32), usage: w::TextureUsages) -> w::Texture {
    device.create_texture(&w::TextureDescriptor {
        label: Some(label),
        size: w::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: COLOR,
        usage,
        view_formats: &[],
    })
}

const DRAWN: w::TextureUsages = w::TextureUsages::RENDER_ATTACHMENT.union(w::TextureUsages::TEXTURE_BINDING).union(w::TextureUsages::COPY_SRC);

fn texture_entry(binding: u32, filterable: bool) -> w::BindGroupLayoutEntry {
    w::BindGroupLayoutEntry { binding, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Texture { sample_type: w::TextureSampleType::Float { filterable }, view_dimension: w::TextureViewDimension::D2, multisampled: false }, count: None }
}

/// The crate's bindings: the uniforms, a sampler, from, to, its textures.
fn layout(device: &w::Device, textures: usize) -> w::BindGroupLayout {
    let mut entries = vec![
        w::BindGroupLayoutEntry { binding: 0, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Buffer { ty: w::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
        w::BindGroupLayoutEntry { binding: 1, visibility: w::ShaderStages::FRAGMENT, ty: w::BindingType::Sampler(w::SamplerBindingType::Filtering), count: None },
    ];
    entries.extend((0..2 + textures as u32).map(|i| texture_entry(2 + i, true)));
    device.create_bind_group_layout(&w::BindGroupLayoutDescriptor { label: Some("transition"), entries: &entries })
}

fn pipeline(device: &w::Device, t: &'static Transition) -> w::RenderPipeline {
    let at = Instant::now();
    let module = |label: &str, text: &str| device.create_shader_module(w::ShaderModuleDescriptor { label: Some(label), source: w::ShaderSource::Wgsl(text.to_string().into()) });
    let (vs, fs) = (module("transition", VERTEX_WGSL), module(t.name(), t.wgsl().unwrap_or_default()));
    let bgl = layout(device, t.textures().len());
    let layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor { label: Some("transition"), bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
    let p = device.create_render_pipeline(&w::RenderPipelineDescriptor {
        label: Some(t.name()),
        layout: Some(&layout),
        vertex: w::VertexState { module: &vs, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(w::FragmentState { module: &fs, entry_point: Some("main"), compilation_options: Default::default(), targets: &[Some(COLOR.into())] }),
        multiview_mask: None,
        cache: None,
    });
    log::debug!("transition {}: its shader made in {:?}", t.name(), at.elapsed());
    p
}

/// A picture to draw into and to read.
struct Pic {
    tex: w::Texture,
    view: w::TextureView,
    group: w::BindGroup,
}

/// A transition going on.
struct Run {
    params: ParamValues,
    seconds: f32,
    /// How long it has gone on, and its last frame's time (none: no frame
    /// shown yet).
    gone: f32,
    last: Option<Instant>,
    pipe: Pipe,
    uniforms: w::Buffer,
    group: w::BindGroup,
    live: Pic,
    mixed: Pic,
}

struct Frozen {
    pic: Pic,
    since: Instant,
    run: Option<Run>,
}

/// The render thread's.
pub struct Screen {
    bgl: w::BindGroupLayout,
    /// A picture into another; over the frame, before the cursor.
    copy: w::RenderPipeline,
    cover: [w::RenderPipeline; 2],
    /// What the last frame's cursor hides, where.
    under: Option<(w::Texture, (u32, u32), w::Extent3d)>,
    frozen: Option<Frozen>,
    /// `frozen` is there by [`Order::Hold`] alone.
    hold: bool,
}

impl Screen {
    pub fn new(device: &w::Device, samples: u32) -> Screen {
        let bgl = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor { label: Some("cover"), entries: &[texture_entry(0, false)] });
        let layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor { label: Some("cover"), bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let module = device.create_shader_module(w::ShaderModuleDescriptor { label: Some("cover"), source: w::ShaderSource::Wgsl(COVER_WGSL.into()) });
        let pipe = |fs: &str, over: bool| {
            device.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some("cover"),
                layout: Some(&layout),
                vertex: w::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: over.then(|| w::DepthStencilState { format: DEPTH, depth_write_enabled: Some(false), depth_compare: Some(w::CompareFunction::Always), stencil: Default::default(), bias: Default::default() }),
                multisample: w::MultisampleState { count: if over { samples } else { 1 }, ..Default::default() },
                fragment: Some(w::FragmentState { module: &module, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(COLOR.into())] }),
                multiview_mask: None,
                cache: None,
            })
        };
        Screen { copy: pipe("game", false), cover: [pipe("game", true), pipe("made", true)], bgl, under: None, frozen: None, hold: false }
    }

    fn pic(&self, device: &w::Device, label: &str, size: (u32, u32)) -> Pic {
        let tex = picture(device, label, size, DRAWN);
        let view = tex.create_view(&Default::default());
        let group = self.group(device, &view);
        Pic { tex, view, group }
    }

    fn group(&self, device: &w::Device, view: &w::TextureView) -> w::BindGroup {
        device.create_bind_group(&w::BindGroupDescriptor { label: Some("cover"), layout: &self.bgl, entries: &[w::BindGroupEntry { binding: 0, resource: w::BindingResource::TextureView(view) }] })
    }
}

/// A pass of one draw over the whole of `to`.
fn whole(enc: &mut w::CommandEncoder, to: &w::TextureView, pipe: &w::RenderPipeline, group: &w::BindGroup) {
    let mut p = enc.begin_render_pass(&w::RenderPassDescriptor {
        label: Some("transition"),
        color_attachments: &[Some(w::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: w::Operations { load: w::LoadOp::Clear(w::Color::BLACK), store: w::StoreOp::Store } })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    p.set_pipeline(pipe);
    p.set_bind_group(0, group, &[]);
    p.draw(0..3, 0..1);
}

/// A transition's bind group and its uniforms' buffer.
fn bind(device: &w::Device, queue: &w::Queue, s: &Start, from: &w::TextureView, to: &w::TextureView) -> (w::Buffer, w::BindGroup) {
    let size = s.params.uniform_buffer(0.0, 1.0).map_or(16, |b| b.len()) as u64;
    let uniforms = device.create_buffer(&w::BufferDescriptor { label: Some("transition"), size: size.next_multiple_of(16), usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST, mapped_at_creation: false });
    let sampler = device.create_sampler(&w::SamplerDescriptor { mag_filter: w::FilterMode::Linear, min_filter: w::FilterMode::Linear, ..Default::default() });
    let own: Vec<w::TextureView> = (0..s.params.transition().textures().len())
        .map(|i| {
            let ramp = Image::ramp();
            let im = s.textures.get(i).unwrap_or(&ramp);
            let size = w::Extent3d { width: im.size.0, height: im.size.1, depth_or_array_layers: 1 };
            let tex = device.create_texture(&w::TextureDescriptor { label: Some("transition's"), size, mip_level_count: 1, sample_count: 1, dimension: w::TextureDimension::D2, format: w::TextureFormat::Rgba8Unorm, usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST, view_formats: &[] });
            queue.write_texture(tex.as_image_copy(), &im.rgba, w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * im.size.0), rows_per_image: None }, size);
            tex.create_view(&Default::default())
        })
        .collect();
    let mut entries = vec![w::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }, w::BindGroupEntry { binding: 1, resource: w::BindingResource::Sampler(&sampler) }];
    entries.extend([from, to].into_iter().chain(&own).enumerate().map(|(i, v)| w::BindGroupEntry { binding: 2 + i as u32, resource: w::BindingResource::TextureView(v) }));
    let group = device.create_bind_group(&w::BindGroupDescriptor { label: Some("transition"), layout: &layout(device, own.len()), entries: &entries });
    (uniforms, group)
}

/// How far a transition is after `gone` of its `seconds`.
fn progress(gone: f32, seconds: f32) -> f32 {
    if seconds > 0.0 { (gone / seconds).clamp(0.0, 1.0) } else { 1.0 }
}

impl Out {
    /// The script's orders, before the batch's draws (what's in `color` is
    /// the last frame shown, unless the frame began in a batch before).
    /// `ends`: the frame ends with this batch.
    pub(super) fn screen_orders(&mut self, enc: &mut w::CommandEncoder, orders: Vec<Order>, ends: bool) {
        for o in orders {
            if !matches!(o, Order::Hold) {
                self.screen.hold = false;
            }
            match o {
                Order::Hold if !ends && self.screen.frozen.is_none() => {
                    self.freeze(enc);
                    self.screen.hold = true;
                }
                Order::Hold => {}
                Order::Clear => self.screen.frozen = None,
                Order::Freeze => self.freeze(enc),
                Order::Start(s) => {
                    self.freeze(enc);
                    self.start(&s);
                }
            }
        }
        if ends && std::mem::take(&mut self.screen.hold) {
            self.screen.frozen = None;
        }
    }

    /// What's shown now frozen (a transition going on: as far as it got).
    fn freeze(&mut self, enc: &mut w::CommandEncoder) {
        if self.screen.frozen.as_ref().is_some_and(|f| f.run.is_none()) {
            return;
        }
        if let Some((tex, (x, y), size)) = &self.screen.under {
            enc.copy_texture_to_texture(tex.as_image_copy(), w::TexelCopyTextureInfo { texture: &self.color, mip_level: 0, origin: w::Origin3d { x: *x, y: *y, z: 0 }, aspect: w::TextureAspect::All }, *size);
        }
        let s = &self.screen;
        let pic = s.pic(&self.device, "frozen", self.size);
        whole(enc, &pic.view, &s.copy, &s.group(&self.device, &self.color_view));
        self.screen.frozen = Some(Frozen { pic, since: Instant::now(), run: None });
    }

    fn start(&mut self, s: &Start) {
        let Some(f) = &self.screen.frozen else { return };
        let (live, mixed) = (self.screen.pic(&self.device, "live", self.size), self.screen.pic(&self.device, "mixed", self.size));
        let (uniforms, group) = bind(&self.device, &self.queue, s, &f.pic.view, &live.view);
        let pipe = slot(s.params.transition().name()).0;
        self.screen.frozen.as_mut().unwrap().run = Some(Run { params: s.params.clone(), seconds: s.seconds, gone: 0.0, last: None, pipe, uniforms, group, live, mixed });
    }

    /// A frame's end: what's over the game's picture, then the cursor
    /// (`top`, about `at`, the picture's pixels).
    pub(super) fn screen_end(&mut self, enc: &mut w::CommandEncoder, top: &[Cmd], at: (f32, f32)) {
        // Nobody took it away: a script that died, or forgot.
        if self.screen.frozen.as_ref().is_some_and(|f| f.run.is_none() && f.since.elapsed().as_secs_f32() > LONGEST) {
            log::warn!("ScreenFreeze: {LONGEST} s with no ScreenTransitionStart: taken away");
            let t = gl_transitions::get(super::super::FADE).expect("in the collection");
            prepare(&self.device, t);
            self.start(&Start { params: t.default_params(), seconds: 0.5, textures: Vec::new() });
        }
        // Its shader still being made (a few tenths of a second, the first
        // time): the frozen picture till then.
        let ready = |r: &&mut Run| r.pipe.get().is_some();
        if let Some(r) = self.screen.frozen.as_mut().and_then(|f| f.run.as_mut()).filter(ready) {
            let now = Instant::now();
            r.gone += r.last.replace(now).map_or(0.0, |l| (now - l).as_secs_f32().min(STEP));
            let p = progress(r.gone, r.seconds);
            if p >= 1.0 {
                self.screen.frozen = None;
            } else if let Some(b) = r.params.uniform_buffer(p, self.size.0 as f32 / self.size.1 as f32) {
                self.queue.write_buffer(&r.uniforms, 0, &b);
            }
        }
        let s = &self.screen;
        let run = s.frozen.as_ref().and_then(|f| f.run.as_ref()).and_then(|r| Some((r, r.pipe.get()?)));
        if let Some((r, pipe)) = run {
            whole(enc, &r.live.view, &s.copy, &s.group(&self.device, &self.color_view));
            whole(enc, &r.mixed.view, pipe, &r.group);
        }
        // What's put over the game's picture, and by which of the covers.
        let over = s.frozen.as_ref().map(|f| run.map_or((&f.pic, 0), |(r, _)| (&r.mixed, 1)));
        let mut under = None;
        if !top.is_empty() {
            // A square about it, an eighth of the picture's height each way.
            let side = (self.size.1 / 4).max(256).min(self.size.0).min(self.size.1);
            let corner = |v: f32, most: u32| (v as i32 - side as i32 / 2).clamp(0, (most - side) as i32) as u32;
            let (x, y) = (corner(at.0, self.size.0), corner(at.1, self.size.1));
            let size = w::Extent3d { width: side, height: side, depth_or_array_layers: 1 };
            let tex = match &s.under {
                Some((t, _, had)) if *had == size => t.clone(),
                _ => picture(&self.device, "under the cursor", (side, side), w::TextureUsages::COPY_SRC | w::TextureUsages::COPY_DST),
            };
            let from = over.map_or(&self.color, |(p, _)| &p.tex);
            enc.copy_texture_to_texture(w::TexelCopyTextureInfo { texture: from, mip_level: 0, origin: w::Origin3d { x, y, z: 0 }, aspect: w::TextureAspect::All }, tex.as_image_copy(), size);
            under = Some((tex, (x, y), size));
        }
        if over.is_some() || !top.is_empty() {
            let mut p = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("over the game"),
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: self.ms_view.as_ref().unwrap_or(&self.color_view),
                    depth_slice: None,
                    resolve_target: self.ms_view.as_ref().map(|_| &self.color_view),
                    ops: w::Operations { load: if over.is_some() { w::LoadOp::Clear(w::Color::BLACK) } else { w::LoadOp::Load }, store: w::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(w::Operations { load: w::LoadOp::Clear(1.0), store: w::StoreOp::Store }),
                    stencil_ops: Some(w::Operations { load: w::LoadOp::Clear(0), store: w::StoreOp::Store }),
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some((pic, k)) = over {
                p.set_pipeline(&s.cover[k]);
                p.set_bind_group(0, &pic.group, &[]);
                p.draw(0..3, 0..1);
            }
            self.draws(&mut p, top.iter().map(|c| (c, super::render::By::Own)));
        }
        self.screen.under = under;
    }
}

#[cfg(test)]
#[path = "transition.test.rs"]
mod tests;
