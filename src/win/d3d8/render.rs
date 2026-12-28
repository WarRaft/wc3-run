//! The render thread: what the game's thread recorded (`gpu`: a batch's
//! draws, their vertices and uniforms) encoded into the frame's passes,
//! submitted and shown here, while the game works on its next frame. (wgpu's
//! encoding, its validation and the driver's work were a seventh of a busy
//! frame of the game's one thread.)
//!
//! - One frame waits at most: a present whose frame before isn't done
//!   waits for it, so what's seen is never further behind the game.
//! - In order: a batch's copies (textures, static buffers), its vertices
//!   and uniforms, its passes. Nothing else writes by the queue but after
//!   `settle` (the layers view, joining's words).
//! - The game's memory isn't read here: what a draw needs is copied when
//!   it's recorded.
//! - `WC3RUN_RENDER_THREAD=0`: done at once in the game's thread, as before.

use super::*;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};

/// A batch.
pub struct Job {
    pub cmds: Vec<Cmd>,
    /// The same with no copies in one draw (`WC3RUN_INSTANCES=check`).
    pub apart: Vec<Cmd>,
    /// The cursor's draws and where it is; the screen's orders
    /// (`transition`).
    pub top: Vec<Cmd>,
    pub cursor: (f32, f32),
    pub orders: Vec<transition::Order>,
    pub world: World,
    pub lights: Option<lights::Around>,
    pub stream: Vec<u8>,
    pub uni: Vec<u8>,
    pub up: Option<Upload>,
    /// What of its uniforms moves till the game's next step, and when it
    /// was put on its way (`between`).
    pub moves: Vec<between::Move>,
    pub taken: Option<crate::game::smooth::Taken>,
    pub end: Option<End>,
}

/// A frame's end: the picture shown in the window.
pub struct End {
    /// Where in the surface, how much larger (`host::view`).
    pub view: (f64, f64, f64),
    /// The game's picture hidden: black, or these words on it.
    pub hidden: Option<Option<(w::Texture, w::BindGroup)>>,
    /// Its file, read back.
    pub shot: Option<std::path::PathBuf>,
}

/// Copies to do before a batch, their bytes in a staging belt.
pub struct Upload {
    pub enc: w::CommandEncoder,
    pub belt: w::util::StagingBelt,
}

impl Upload {
    pub fn write(&mut self, buf: &w::Buffer, data: &[u8]) {
        self.write_at(buf, 0, data);
    }

    pub fn write_at(&mut self, buf: &w::Buffer, at: u64, data: &[u8]) {
        if let Some(size) = w::BufferSize::new(data.len() as u64) {
            self.belt.write_buffer(&mut self.enc, buf, at, size).copy_from_slice(data);
        }
    }
}

/// A batch done: what it was in, to be used again.
struct Done {
    stream: Vec<u8>,
    uni: Vec<u8>,
    belt: Option<w::util::StagingBelt>,
}

/// Which of a draw's pipelines.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum By {
    Own,
    First,
    Veil,
    Plain,
}

/// None: the frame kept (`between`) is to be dropped, said when it is.
enum Way {
    Thread(Sender<Option<Job>>, Receiver<Option<Done>>),
    Here(Box<Out>),
}

/// The game's thread's side.
pub struct Handle {
    way: Way,
    /// Batches handed over and not done.
    waiting: usize,
    outdated: std::sync::Arc<AtomicBool>,
    buffers: Vec<(Vec<u8>, Vec<u8>)>,
    belts: Vec<w::util::StagingBelt>,
}

/// Whether it's a thread of its own.
pub fn apart() -> bool {
    !std::env::var("WC3RUN_RENDER_THREAD").is_ok_and(|v| v == "0")
}

pub fn start(mut out: Out) -> Handle {
    let outdated = out.outdated.clone();
    let way = if !apart() {
        Way::Here(Box::new(out))
    } else {
        let (jobs, theirs) = channel::<Option<Job>>();
        let (done, ours) = channel();
        let made = std::thread::Builder::new().name("render".into()).spawn(move || {
            fn pooled<T>(f: impl FnOnce() -> T) -> T {
                #[cfg(target_os = "macos")]
                return objc2::rc::autoreleasepool(|_| f());
                #[cfg(not(target_os = "macos"))]
                f()
            }
            loop {
                let job = match out.between.due() {
                    None => theirs.recv().ok(),
                    Some(at) => match theirs.recv_timeout(at.saturating_duration_since(std::time::Instant::now())) {
                        Err(RecvTimeoutError::Timeout) => {
                            pooled(|| out.again());
                            continue;
                        }
                        job => job.ok(),
                    },
                };
                let Some(job) = job else { break };
                let d = match job {
                    Some(job) => Some(pooled(|| out.batch(job))),
                    None => {
                        out.between.kept = None;
                        None
                    }
                };
                if done.send(d).is_err() {
                    break;
                }
            }
        });
        made.expect("the render thread");
        Way::Thread(jobs, ours)
    };
    Handle { way, waiting: 0, outdated, buffers: Vec::new(), belts: Vec::new() }
}

impl Handle {
    fn done(&mut self, mut d: Done) {
        d.stream.clear();
        d.uni.clear();
        self.buffers.push((d.stream, d.uni));
        self.belts.extend(d.belt);
    }

    pub fn send(&mut self, job: Job) {
        if job.end.is_some() {
            self.wait();
        }
        match &mut self.way {
            Way::Here(out) => {
                let d = out.batch(job);
                self.done(d);
            }
            Way::Thread(jobs, _) => {
                jobs.send(Some(job)).ok().expect("the render thread is there");
                self.waiting += 1;
            }
        }
    }

    /// Waits till every batch handed over is submitted.
    fn wait(&mut self) {
        while self.waiting > 0 {
            let Way::Thread(_, done) = &self.way else { return };
            let d = done.recv().expect("the render thread is there");
            self.waiting -= 1;
            if let Some(d) = d {
                self.done(d);
            }
        }
    }

    /// The same, and nothing is drawn there till the next one: the queue
    /// and the surface are this thread's.
    pub fn settle(&mut self) {
        self.wait();
        if between() && let Way::Thread(jobs, _) = &self.way {
            jobs.send(None).ok().expect("the render thread is there");
            self.waiting += 1;
            self.wait();
        }
    }

    /// Empty buffers for the next batch's stream and uniforms.
    pub fn buffers(&mut self) -> (Vec<u8>, Vec<u8>) {
        self.buffers.pop().unwrap_or_else(|| (Vec::with_capacity(STREAM as usize), Vec::with_capacity(UNIFORMS as usize)))
    }

    pub fn upload(&mut self, device: &w::Device) -> Upload {
        let belt = self.belts.pop().unwrap_or_else(|| w::util::StagingBelt::new(device.clone(), 1 << 20));
        Upload { enc: device.create_command_encoder(&w::CommandEncoderDescriptor { label: Some("copies") }), belt }
    }

    /// The window's surface is to be configured again (asked once).
    pub fn outdated(&self) -> bool {
        self.outdated.swap(false, Ordering::Relaxed)
    }
}

/// What the passes are drawn with.
pub struct Out {
    pub times: Option<gpu_time::Times>,
    pub outdated: std::sync::Arc<AtomicBool>,
    pub device: w::Device,
    pub queue: w::Queue,
    pub surface: std::sync::Arc<w::Surface<'static>>,
    pub color: w::Texture,
    pub size: (u32, u32),
    pub blit: w::RenderPipeline,
    pub stream_buf: w::Buffer,
    /// What carries the stream and the uniforms to the GPU each batch: its
    /// staging buffers kept and used again (`queue.write_buffer` made a
    /// Metal buffer a call and freed it: a sixth of a busy frame went to
    /// that and to copying into its fresh pages).
    pub belt: w::util::StagingBelt,
    /// The multisampled picture (resolved into `color` at each pass's end).
    pub ms_view: Option<w::TextureView>,
    pub depth_view: w::TextureView,
    pub group0: w::BindGroup,
    pub clear_group: w::BindGroup,
    pub unveil: w::RenderPipeline,
    pub shadow_view: w::TextureView,
    /// The sun's map in short (`RANGE_WGSL`): each pass's view, what it
    /// reads, its pipeline. None: not on this GPU.
    pub ranges: Option<[(w::TextureView, w::BindGroup, w::RenderPipeline); 2]>,
    /// The lamps' faces: their matrices, a group each.
    pub lamp_buf: w::Buffer,
    pub lamp_groups: Vec<w::BindGroup>,
    /// The last batch's picture with water (what its reflections find).
    pub scene: w::Texture,
    pub shadow_group: w::BindGroup,
    /// `shadow_group` with the last picture's depth (the water's draws).
    pub water_group: w::BindGroup,
    pub depth_half: w::TextureView,
    /// The ambient occlusion (a quarter of the picture's size), then
    /// blurred to half (`depth_half`'s; what the world's draws read).
    pub ao_view: w::TextureView,
    pub ao_blur_view: w::TextureView,
    pub ao_buf: w::Buffer,
    /// The occlusion's pass (reads the blurred: unused there) and the
    /// blur's (reads the occlusion).
    pub ao_groups: [w::BindGroup; 2],
    pub ao_pipes: [w::RenderPipeline; 2],
    pub cam_buf: w::Buffer,
    pub cam_pass_group: w::BindGroup,
    pub shadow_pass_group: w::BindGroup,
    pub s_buf: w::Buffer,
    /// The world's point lights (`lights`): the grid's cells, the lights.
    pub light_cells: w::Texture,
    pub light_buf: w::Buffer,
    pub uni_buf: w::Buffer,
    pub blit_group: w::BindGroup,
    pub color_view: w::TextureView,
    pub screen: transition::Screen,
    pub between: between::Between,
    /// A batch of this frame is done already.
    pub begun: bool,
}

/// The window's picture and a shot's bytes.
type Shown = (Option<w::SurfaceTexture>, Option<w::Buffer>);

impl Out {
    /// The batch's commands encoded (the sun's shadow map first, from its
    /// casters, then the picture), its data written, its commands
    /// submitted, the picture shown at a frame's end.
    fn batch(&mut self, job: Job) -> Done {
        let _spent = Spent(1, std::time::Instant::now());
        let mut enc = self.device.create_command_encoder(&w::CommandEncoderDescriptor { label: Some("batch") });
        let Job { mut cmds, apart, mut top, cursor, orders, world, lights, stream, uni, up, moves, taken, end } = job;
        // (What's there is another's now.)
        self.between.kept = None;
        let whole = matches!(cmds.first(), Some(Cmd::Clear { far: true, .. })) && spare() != Spare::Check && instances() != Instances::Check;
        let plain = between() && whole && !self.begun && orders.is_empty() && end.as_ref().is_some_and(|e| e.hidden.is_none() && e.shot.is_none());
        self.begun = end.is_none();
        if let Some(t) = &taken {
            between::check(&moves, t, &uni, &stream);
        }
        // Drawn at the next beat, or here.
        let kept = taken.filter(|_| plain);
        self.screen_orders(&mut enc, orders, end.is_some());
        if end.is_none() {
            // A batch full in the middle of the cursor's draws.
            cmds.append(&mut top);
        }
        let mut lamps = Vec::new();
        if let Some((cells, list, l)) = lights.map(|l| l.texels()) {
            lamps = l;
            let size = self.light_cells.size();
            self.queue.write_texture(self.light_cells.as_image_copy(), &cells, w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(16 * size.width), rows_per_image: None }, size);
            self.queue.write_buffer(&self.light_buf, 0, &list);
        }
        let view = end.as_ref().map(|e| e.view);
        let checked = if kept.is_some() { None } else { self.both(&mut enc, &cmds, &apart, &world, &lamps, end.is_some()) };
        if !cmds.is_empty() && kept.is_none() {
            self.picture(&mut enc, &cmds, &world, &lamps, true, false);
        }
        let checked = checked.map(|before| (before, self.read(&mut enc)));
        let mut shown = None;
        if let Some(end) = end.as_ref().filter(|_| kept.is_none()) {
            self.screen_end(&mut enc, &top, cursor);
            shown = self.end(&mut enc, end);
        }
        // The data copied in before the batch's commands (encoders of
        // their own, submitted first).
        let mut data = self.device.create_command_encoder(&w::CommandEncoderDescriptor { label: Some("upload") });
        for (bytes, buf) in [(&stream, &self.stream_buf), (&uni, &self.uni_buf)] {
            if let Some(size) = w::BufferSize::new(bytes.len() as u64) {
                self.belt.write_buffer(&mut data, buf, 0, size).copy_from_slice(bytes);
            }
        }
        self.belt.finish();
        let (up, mut belt) = up.map(|u| (u.enc.finish(), u.belt)).unzip();
        if let Some(b) = &mut belt {
            b.finish();
        }
        let times = self.times.as_ref().and_then(|t| t.resolve(&mut enc));
        let bufs = up.into_iter().chain([data.finish(), enc.finish()]);
        self.queue.submit(bufs);
        if let Some((a, b)) = checked {
            self.compare(&a, &b, if apart.is_empty() { cmds.len() } else { apart.len() }, cmds.len());
        }
        if let Some(t) = &self.times {
            t.sent(times, end.is_some() && kept.is_none());
        }
        self.belt.recall();
        if let Some(b) = &mut belt {
            b.recall();
        }
        if let Some((frame, readback)) = shown {
            if let Some(f) = frame {
                self.queue.present(f);
            }
            if let (Some(path), Some(b)) = (end.as_ref().and_then(|e| e.shot.clone()), readback) {
                self.write_shot(&path, &b);
            }
        }
        match (view, kept) {
            (Some(view), Some(taken)) => {
                let by = between::Drawn::of(&cmds, &top, &uni);
                self.between.keep(between::Kept { cmds, top, cursor, world, lamps, moves, by, went: false, still: false, at: cursor, taken, view, fresh: true });
            }
            (Some(_), None) => self.between.came(&self.queue, end.and_then(|e| e.shot)),
            _ => {}
        }
        // Its buffers mapped again as the GPU is done with them.
        let _ = self.device.poll(w::PollType::Poll);
        Done { stream, uni, belt }
    }

    /// The passes of a batch's commands: the shadow maps, the occlusion,
    /// the picture. `last`: what the next frame's water reflects is kept;
    /// `plain`: by the shaders that spare nothing.
    pub(super) fn picture(&mut self, enc: &mut w::CommandEncoder, cmds: &[Cmd], world: &World, lamps: &[lights::Lamp], last: bool, plain: bool) {
        let lamps = if shadows() { lamps } else { &[] };
        let light = if lamps.is_empty() && shadows() && cmds.iter().any(|c| matches!(c, Cmd::Draw(d) if d.caster.is_some())) { light_space(world) } else { None };
        // The occlusion made this batch (its world's camera known).
        let ao_inv = world.camera.filter(|_| (ssao_on() || contact_on()) && cmds.iter().any(|c| matches!(c, Cmd::Draw(d) if d.ao))).and_then(|c| invert(&c).map(|i| (c, i)));
        let mut sb = Vec::with_capacity(S_SIZE as usize);
        match &light {
            Some((m, depth)) => {
                floats(&mut sb, m);
                floats(&mut sb, &[1.0 / SHADOW as f32, 4.0 / depth, shadow_strength(), 0.0]);
                words(&mut sb, &[1, ao_inv.is_some() as u32 * (ssao_on() as u32 | (contact_on() as u32) << 1), 0, self.ranges.is_some() as u32]);
            }
            None => {
                floats(&mut sb, &[0.0; 16]);
                // Stronger than the sun's: other lamps light a shadow.
                floats(&mut sb, &[1.0 / SHADOW as f32, 0.0, (1.7 * shadow_strength()).min(1.0), 0.0]);
                words(&mut sb, &[0, ao_inv.is_some() as u32 * ssao_on() as u32, lamps.len() as u32, 0]);
            }
        }
        self.queue.write_buffer(&self.s_buf, 0, &sb);
        // The water's reflections: the casters' depth from the camera.
        if let (true, Some(camera)) = (ao_inv.is_some() || cmds.iter().any(|c| matches!(c, Cmd::Draw(d) if d.water)), world.camera) {
            let mut cb = Vec::with_capacity(S_SIZE as usize);
            floats(&mut cb, &camera);
            floats(&mut cb, &[0.0; 4]);
            words(&mut cb, &[0; 4]);
            self.queue.write_buffer(&self.cam_buf, 0, &cb);
            let mut p = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("the camera's depth"),
                color_attachments: &[],
                depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment { view: &self.depth_half, depth_ops: Some(w::Operations { load: w::LoadOp::Clear(1.0), store: w::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: self.times.as_ref().and_then(|t| t.pass("the camera's depth")),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut bound = Bound::default();
            for c in cmds {
                if let Cmd::Draw(d @ DrawCmd { caster: Some(pipe), .. }) = c {
                    bound.pipeline(&mut p, pipe);
                    bound.groups(&mut p, &self.group0, d, &self.cam_pass_group);
                    bound.draw(&mut p, d, 0..d.copies);
                }
            }
        }
        if let Some((camera, inv)) = ao_inv {
            let (radius, strength) = ssao_params();
            let mut ab = Vec::with_capacity(AO_SIZE as usize);
            floats(&mut ab, &inv);
            floats(&mut ab, &camera);
            floats(&mut ab, &[radius, if ssao_on() { strength } else { 0.0 }, 0.0, 0.0]);
            // Towards the sun (the light's way turned), how far.
            let to_sun = world.sun.map(|d| d.map(|x| -x)).filter(|d| d.iter().map(|x| x * x).sum::<f32>() > 1e-12).filter(|_| contact_on() && light.is_some());
            let n = to_sun.map(|d| d.iter().map(|x| x * x).sum::<f32>().sqrt()).unwrap_or(1.0);
            let d = to_sun.unwrap_or([0.0; 3]);
            floats(&mut ab, &[d[0] / n, d[1] / n, d[2] / n, if to_sun.is_some() { contact_length() } else { 0.0 }]);
            floats(&mut ab, &[0.0; 4]);
            self.queue.write_buffer(&self.ao_buf, 0, &ab);
            for (k, view) in [&self.ao_view, &self.ao_blur_view].into_iter().enumerate() {
                let mut p = enc.begin_render_pass(&w::RenderPassDescriptor {
                    label: Some(["occlusion", "occlusion's blur"][k]),
                    color_attachments: &[Some(w::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: w::Operations { load: w::LoadOp::Clear(w::Color::WHITE), store: w::StoreOp::Store } })],
                    depth_stencil_attachment: None,
                    timestamp_writes: self.times.as_ref().and_then(|t| t.pass(["occlusion", "occlusion's blur"][k])),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                p.set_pipeline(&self.ao_pipes[k]);
                p.set_bind_group(0, &self.ao_groups[k], &[]);
                p.draw(0..3, 0..1);
            }
        }
        if light.is_some() {
            let mut p = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("the sun's shadows"),
                color_attachments: &[],
                depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment { view: &self.shadow_view, depth_ops: Some(w::Operations { load: w::LoadOp::Clear(1.0), store: w::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: self.times.as_ref().and_then(|t| t.pass("the sun's shadows")),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut bound = Bound::default();
            for c in cmds {
                if let Cmd::Draw(d @ DrawCmd { caster: Some(pipe), .. }) = c {
                    bound.pipeline(&mut p, pipe);
                    bound.groups(&mut p, &self.group0, d, &self.shadow_pass_group);
                    bound.draw(&mut p, d, 0..d.copies);
                }
            }
        }
        if light.is_some() && spare() != Spare::Off {
            for (view, from, pipe) in self.ranges.iter().flatten() {
                let mut p = enc.begin_render_pass(&w::RenderPassDescriptor {
                    label: Some("the sun's map in short"),
                    color_attachments: &[Some(w::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: w::Operations { load: w::LoadOp::Clear(w::Color::BLACK), store: w::StoreOp::Store } })],
                    depth_stencil_attachment: None,
                    timestamp_writes: self.times.as_ref().and_then(|t| t.pass("the sun's map in short")),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                p.set_pipeline(pipe);
                p.set_bind_group(0, from, &[]);
                p.draw(0..3, 0..1);
            }
        }
        if !lamps.is_empty() {
            self.lamp_shadows(enc, cmds, lamps);
        }
        // After a clear, before the draws up to the next one: the depth of
        // what covers all behind it, then (`First::Veil`) none where
        // something seen through is before it (`Spare`).
        let mut steps: Vec<(&Cmd, By)> = Vec::with_capacity(2 * cmds.len());
        let mut clear = None;
        for run in cmds.chunk_by(|a, b| matches!(a, Cmd::Clear { .. }) == matches!(b, Cmd::Clear { .. })) {
            if let (false, Some(clear)) = (plain, clear) {
                // (Up to the first `odd`: the portrait's, after the world.)
                let even = run.iter().take_while(|c| !matches!(c, Cmd::Draw(d) if d.odd));
                let from = steps.len();
                steps.extend(even.clone().filter(|c| matches!(c, Cmd::Draw(d) if d.ahead.is_some())).map(|c| (c, By::First)));
                if steps.len() > from {
                    let n = steps.len();
                    steps.extend(even.filter(|c| matches!(c, Cmd::Draw(d) if d.veil.is_some())).map(|c| (c, By::Veil)));
                    if steps.len() > n {
                        steps.push((clear, By::Veil));
                    }
                }
            }
            clear = run.last().filter(|c| matches!(c, Cmd::Clear { far: true, .. }));
            steps.extend(run.iter().map(|c| (c, if plain { By::Plain } else { By::Own })));
        }
        // One pass; its stages apart when the GPU's time is asked by them.
        let stage = |c: &(&Cmd, By)| match c {
            (_, By::First | By::Veil) => "the depth first",
            (Cmd::Draw(d), _) => gpu_time::stage(d.stage as u32),
            _ => gpu_time::stage(255),
        };
        let mut rest = &steps[..];
        while !rest.is_empty() {
            let (part, name) = if gpu_time::level() > 1 {
                let name = stage(&rest[0]);
                (&rest[..rest.iter().position(|c| stage(c) != name).unwrap_or(rest.len())], name)
            } else {
                (rest, "the picture")
            };
            let mut p = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: Some(name),
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: self.ms_view.as_ref().unwrap_or(&self.color_view),
                    depth_slice: None,
                    resolve_target: self.ms_view.as_ref().filter(|_| part.len() == rest.len()).map(|_| &self.color_view),
                    ops: w::Operations { load: w::LoadOp::Load, store: w::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(w::Operations { load: w::LoadOp::Load, store: w::StoreOp::Store }),
                    stencil_ops: Some(w::Operations { load: w::LoadOp::Load, store: w::StoreOp::Store }),
                }),
                timestamp_writes: self.times.as_ref().and_then(|t| t.pass(name)),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.draws(&mut p, part.iter().copied());
            rest = &rest[part.len()..];
        }
        if last && cmds.iter().any(|c| matches!(c, Cmd::Draw(d) if d.water)) {
            let (sw, sh) = self.size;
            // The picture the water's reflections take their colours
            // from, the next frame.
            enc.copy_texture_to_texture(self.color.as_image_copy(), self.scene.as_image_copy(), w::Extent3d { width: sw, height: sh, depth_or_array_layers: 1 });
        }
    }

    /// `WC3RUN_INSTANCES=check`: a frame in a hundred drawn first with every
    /// copy a draw of its own, or (`WC3RUN_SPARE=check`) by the shaders that
    /// spare nothing; its picture, to be compared with. (One batch
    /// that begins by clearing all: nothing of this is left in the other.)
    fn both(&mut self, enc: &mut w::CommandEncoder, cmds: &[Cmd], apart: &[Cmd], world: &World, lamps: &[lights::Lamp], end: bool) -> Option<w::Buffer> {
        static FRAMES: AtomicU32 = AtomicU32::new(0);
        let plain = spare() == Spare::Check;
        let apart = if plain { cmds } else { apart };
        if !end || !plain && apart.len() == cmds.len() || !matches!(apart.first(), Some(Cmd::Clear { .. })) || !FRAMES.fetch_add(1, Ordering::Relaxed).is_multiple_of(100) {
            return None;
        }
        self.picture(enc, apart, world, lamps, false, plain);
        Some(self.read(enc))
    }

    /// The picture as it is now, copied to a buffer.
    fn read(&self, enc: &mut w::CommandEncoder) -> w::Buffer {
        let ((pw, ph), row) = (self.size, self.shot_row());
        let b = self.device.create_buffer(&w::BufferDescriptor { label: Some("compared"), size: (row * ph) as u64, usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ, mapped_at_creation: false });
        enc.copy_texture_to_buffer(
            self.color.as_image_copy(),
            w::TexelCopyBufferInfo { buffer: &b, layout: w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(ph) } },
            w::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
        );
        b
    }

    fn compare(&self, a: &w::Buffer, b: &w::Buffer, apart: usize, cmds: usize) {
        for x in [a, b] {
            x.slice(..).map_async(w::MapMode::Read, |_| {});
        }
        let _ = self.device.poll(w::PollType::wait_indefinitely());
        let (Ok(a), Ok(b)) = (a.slice(..).get_mapped_range(), b.slice(..).get_mapped_range()) else { return };
        let (mut other, mut most) = (0, 0);
        for (p, q) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
            let by = p.iter().zip(q).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
            other += (by > 0) as u32;
            most = most.max(by);
        }
        let line = format!("{}: a frame of {apart} draws by {cmds}: {other} pixels of {} differ, by {most} at most", if spare() == Spare::Check { "spared" } else { "instances" }, a.len() / 4);
        if other == 0 { log::info!("{line}") } else { log::warn!("{line}") }
    }

    /// A pass's draws, one after another.
    pub(super) fn draws<'a>(&self, p: &mut w::RenderPass<'_>, cmds: impl Iterator<Item = (&'a Cmd, By)>) {
        let (sw, sh) = self.size;
        let mut bound = Bound::default();
        p.set_stencil_reference(1);
        for (c, by) in cmds {
            match c {
                Cmd::Draw(d) => {
                    let pipe = match by {
                        By::Own => &d.pipe,
                        By::First => d.ahead.as_ref().map_or(&d.pipe, |(p, _)| p),
                        By::Veil => d.veil.as_ref().unwrap_or(&d.pipe),
                        By::Plain => d.plain.as_ref().unwrap_or(&d.pipe),
                    };
                    bound.viewport(p, d.viewport, (sw, sh));
                    bound.pipeline(p, pipe);
                    bound.groups(p, &self.group0, d, if d.water { &self.water_group } else { &self.shadow_group });
                    bound.draw(p, d, 0..d.copies);
                }
                Cmd::Clear { pipe, at, rects, .. } => {
                    p.set_pipeline(if by == By::Veil { &self.unveil } else { pipe });
                    p.set_bind_group(0, &self.clear_group, &[*at]);
                    for &(x, y, wd, ht) in rects {
                        p.set_viewport(x, y, wd, ht, 0.0, 1.0);
                        p.set_scissor_rect(x as u32, y as u32, wd as u32, ht as u32);
                        p.draw(0..3, 0..1);
                    }
                    bound.forget();
                }
            }
        }
    }

    /// A frame's end: the back buffer copied to the window, and read back
    /// for a shot.
    pub(super) fn end(&mut self, enc: &mut w::CommandEncoder, end: &End) -> Option<Shown> {
        let from = std::time::Instant::now();
        let frame = self.surface.get_current_texture();
        self.between.waited(from);
        let frame = match frame {
            w::CurrentSurfaceTexture::Success(t) | w::CurrentSurfaceTexture::Suboptimal(t) => Some(t),
            w::CurrentSurfaceTexture::Outdated | w::CurrentSurfaceTexture::Lost => {
                self.outdated.store(true, Ordering::Relaxed);
                None
            }
            _ => None,
        };
        if let Some(f) = &frame {
            let view = f.texture.create_view(&Default::default());
            let mut p = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("present"),
                color_attachments: &[Some(w::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: w::Operations { load: w::LoadOp::Clear(w::Color::BLACK), store: w::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: self.times.as_ref().and_then(|t| t.pass("to the window")),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // The back buffer in the surface's middle, its proportions kept.
            let (ox, oy, zoom) = end.view;
            p.set_viewport(ox as f32, oy as f32, self.size.0 as f32 * zoom as f32, self.size.1 as f32 * zoom as f32, 0.0, 1.0);
            let group = match &end.hidden {
                None => Some(&self.blit_group),
                Some(words) => words.as_ref().map(|(_, group)| group),
            };
            if let Some(group) = group {
                p.set_pipeline(&self.blit);
                p.set_bind_group(0, group, &[]);
                p.draw(0..3, 0..1);
            }
        }
        let readback = end.shot.as_ref().map(|_| {
            let ((pw, ph), row) = (self.size, self.shot_row());
            let b = self.device.create_buffer(&w::BufferDescriptor { label: Some("shot"), size: (row * ph) as u64, usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ, mapped_at_creation: false });
            // What's shown: joining's words while the game's hidden.
            let texture = match &end.hidden {
                Some(Some((t, _))) => t,
                _ => &self.color,
            };
            enc.copy_texture_to_buffer(
                w::TexelCopyTextureInfo { texture, mip_level: 0, origin: w::Origin3d::ZERO, aspect: w::TextureAspect::All },
                w::TexelCopyBufferInfo { buffer: &b, layout: w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(ph) } },
                w::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
            );
            b
        });
        Some((frame, readback))
    }

    /// A shot's row of bytes in its buffer.
    fn shot_row(&self) -> u32 {
        (self.size.0 * 4).div_ceil(256) * 256
    }

    pub(super) fn write_shot(&self, path: &std::path::Path, b: &w::Buffer) {
        let ((pw, ph), row) = (self.size, self.shot_row());
        let done = std::sync::Arc::new(AtomicBool::new(false));
        let d2 = done.clone();
        b.slice(..).map_async(w::MapMode::Read, move |_| d2.store(true, Ordering::SeqCst));
        let _ = self.device.poll(w::PollType::wait_indefinitely());
        if let (true, Ok(data)) = (done.load(Ordering::SeqCst), b.slice(..).get_mapped_range()) {
            let mut px = Vec::with_capacity((pw * ph * 4) as usize);
            for y in 0..ph {
                px.extend_from_slice(&data[(y * row) as usize..][..(pw * 4) as usize]);
            }
            drop(data);
            host::write_bmp(path, pw, ph, &px, true);
        }
    }

    /// The lamps' shadow maps: 6 faces of a cube each, tiles of the sun's
    /// map (there's none), by the casters near each.
    fn lamp_shadows(&mut self, enc: &mut w::CommandEncoder, cmds: &[Cmd], lamps: &[lights::Lamp]) {
        let mut faces = vec![0u8; LAMP_FACES * S_SIZE as usize];
        for (i, l) in lamps.iter().enumerate() {
            for f in 0..6 {
                let mut b = Vec::with_capacity(64);
                floats(&mut b, &lamp_space(l, f));
                faces[(6 * i + f) * S_SIZE as usize..][..64].copy_from_slice(&b);
            }
        }
        self.queue.write_buffer(&self.lamp_buf, 0, &faces);
        // Each copy by itself: a lamp has its own.
        struct Caster<'a> {
            d: &'a DrawCmd,
            pipe: &'a w::RenderPipeline,
            copy: u32,
            at: [f32; 3],
            r: f32,
            /// Only these of its indices (`DrawCmd::parts`).
            some: Option<(u32, u32)>,
        }
        let mut casters: Vec<Caster> = Vec::new();
        for c in cmds {
            let Cmd::Draw(d @ DrawCmd { caster: Some(pipe), .. }) = c else { continue };
            let balls = d.balls.as_ref().map_or(d.ball.as_slice(), |b| &b[..]);
            casters.extend(balls.iter().zip(0..).map(|(&(at, r), copy)| Caster { d, pipe, copy, at, r, some: None }));
            casters.extend(d.parts.iter().flat_map(|p| p.iter()).map(|&((at, r), first, count)| Caster { d, pipe, copy: 0, at, r, some: Some((first, count)) }));
        }
        let mut p = enc.begin_render_pass(&w::RenderPassDescriptor {
            label: Some("the lamps' shadows"),
            color_attachments: &[],
            depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment { view: &self.shadow_view, depth_ops: Some(w::Operations { load: w::LoadOp::Clear(1.0), store: w::StoreOp::Store }), stencil_ops: None }),
            timestamp_writes: self.times.as_ref().and_then(|t| t.pass("the lamps' shadows")),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if log::log_enabled!(log::Level::Trace) {
            let draws = cmds.iter().filter(|c| matches!(c, Cmd::Draw(d) if d.caster.is_some())).count();
            log::trace!("lamps' shadows: {} casters of {draws}", casters.len());
            for l in lamps {
                log::trace!("  a lamp {:?}, reach {}: {:?}", l.at, l.reach, casters.iter().filter(|c| lamp_blocked(l, c.at, c.r)).map(|c| (c.at.map(|x| x as i32), c.r as i32)).collect::<Vec<_>>());
            }
        }
        for (i, l) in lamps.iter().enumerate() {
            let near: Vec<_> = casters.iter().filter(|c| lamp_blocked(l, c.at, c.r)).collect();
            for f in 0..6 {
                let tile = (6 * i + f) as u32;
                p.set_viewport((tile % LAMP_ROW * LAMP_TILE) as f32, (tile / LAMP_ROW * LAMP_TILE) as f32, LAMP_TILE as f32, LAMP_TILE as f32, 0.0, 1.0);
                let mut bound = Bound::default();
                let mut near = near.iter().filter(|c| on_face(l, f, c.at, c.r)).peekable();
                while let Some(c) = near.next() {
                    // Those next to one another in one draw.
                    let mut end = c.copy + 1;
                    let mut some = c.some.unwrap_or((c.d.first, c.d.count));
                    while near.next_if(|n| c.some.is_some() && std::ptr::eq(n.d, c.d) && n.some.is_some_and(|s| s.0 == some.0 + some.1)).is_some_and(|n| {
                        some.1 += n.some.map_or(0, |s| s.1);
                        true
                    }) {}
                    while near.next_if(|n| std::ptr::eq(n.d, c.d) && n.copy == end).is_some() {
                        end += 1;
                    }
                    bound.pipeline(&mut p, c.pipe);
                    bound.groups(&mut p, &self.group0, c.d, &self.lamp_groups[tile as usize]);
                    bound.draw_some(&mut p, c.d, some.0..some.0 + some.1, c.copy..end);
                }
            }
        }
    }
}
