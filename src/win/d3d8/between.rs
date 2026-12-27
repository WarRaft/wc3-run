//! The pictures drawn at the screen's rate, not the game's: a game's frame
//! only hands over what it's of (its data sent to the GPU, its commands
//! kept), and the render thread draws the last one there at each beat of
//! its own, what moves put where it is by then (`game::smooth`: the game's
//! last step is known a step before it's shown, so it's no guess). The
//! game's thread never waits for a picture.
//!
//! - **What's kept**: a frame of one batch that begins by clearing all.
//!   Its vertices and uniforms stay on the GPU (nothing else writes there
//!   till the next batch): only what moves is written again: models'
//!   matrices, the texture's coordinates of the ground's pictures, a health
//!   bar's quads, an emitter's, a ribbon's newest edge.
//! - **The camera** is shown between two places it was at, a frame behind
//!   (`Camera`): the matrices of all that's drawn by it times what takes
//!   the one place to the other. Light and fog are the frame's own.
//! - **The cursor** (its draws come last, `transition`) is where the
//!   system's is now, asked before each picture (Linux: as the game has it).
//!   Another frame is drawn at once, as it comes.
//! - **When**: a beat after the last picture, if the GPU is done with it,
//!   or so quick that the next can be made meanwhile (`Flying::room`);
//!   none when nothing has come and all that moves is where the last step
//!   has it, the camera and the cursor too.
//! - **A bar at the screen's edge** stays there, as the game holds it
//!   (`smooth::Over`).
//! - **How far**: by the real time, less a lag: how late the frames come
//!   after their time was taken (else what moves would stand at the step
//!   till the next frame is there).
//! - Never in a frame with a shot, joining's words, a transition's order.
//!   `Handle::settle` drops the kept frame: the queue and the surface are
//!   the game's thread's after it.
//!
//! As often as the screen the window is on is renewed
//! (`host::refresh_rate`); `WC3RUN_BETWEEN=<a rate>`; `=0`: each frame drawn
//! as it comes (so too with no render thread); `=check`: each frame's moves
//! at its own time compared with what's in it, and what it foretells with
//! the next frame's; beside a shot, the next picture between as
//! `<name>.between.bmp`.

use super::render::{End, Out};
use super::*;
use crate::game::particles::{after, inverse};
use crate::game::smooth::{Flow, Going, Taken};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Rate {
    /// None between.
    Off,
    /// As many as the screen shows.
    Screen,
    /// So many a second.
    Of(f64),
}

/// How many pictures, whether checked.
fn how() -> (Rate, bool) {
    static HOW: OnceLock<(Rate, bool)> = OnceLock::new();
    *HOW.get_or_init(|| match std::env::var("WC3RUN_BETWEEN").as_deref() {
        // (No thread to draw them.)
        _ if !super::render::apart() => (Rate::Off, false),
        Ok("check") => (Rate::Screen, true),
        Ok("1") | Err(_) => (Rate::Screen, false),
        Ok(v) => (v.parse::<f64>().ok().filter(|r| r.is_finite() && *r > 0.0).map_or(Rate::Off, |r| Rate::Of(r.min(1000.0))), false),
    })
}

pub fn between() -> bool {
    how().0 != Rate::Off
}

/// Pictures a second, now: the window may be on another screen by then.
fn rate() -> f64 {
    match how().0 {
        Rate::Of(r) => r,
        _ => host::refresh_rate(),
    }
}

fn beat() -> Duration {
    Duration::from_secs_f64(1.0 / rate())
}

/// What of a batch's uniforms moves.
pub enum Move {
    /// A draw's matrices, or its copy's: world by view by projection and
    /// world by view at `at`, the world's `world_at` after it.
    World { at: u32, world_at: u32, view: [f32; 16], proj: [f32; 16], going: Arc<Going> },
    /// The first `count` of its bones'.
    Bones { at: u32, count: usize, going: Arc<Going> },
    /// Vertices in the stream, `bytes` when they were put there.
    Vertices { at: u32, stride: usize, bytes: Vec<u8>, flow: Flow, by: By },
}

/// What a health bar's way on the screen is told by: the world's camera, how
/// far its vertices go for one of the world's picture, when it was put.
#[derive(Clone, Copy)]
pub struct By {
    camera: [f32; 16],
    scale: [f32; 2],
    then: f64,
}

/// Whether a move's bytes are in the stream, not the uniforms.
pub struct Bytes {
    pub stream: bool,
    pub at: u32,
    pub bytes: Vec<u8>,
}

fn float(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// Added to the pair of floats at `at` of each vertex.
fn shift(b: &mut [u8], stride: usize, at: usize, by: [f32; 2]) {
    for v in b.chunks_exact_mut(stride) {
        for (k, by) in by.into_iter().enumerate() {
            let to = at + 4 * k;
            let new = float(v, to) + by;
            v[to..to + 4].copy_from_slice(&new.to_le_bytes());
        }
    }
}

impl Move {
    /// Its bytes when `shown` is, and where they go.
    fn bytes(&self, shown: f64, camera: Option<&[f32; 16]>) -> Vec<Bytes> {
        let uniform = |at: u32, bytes: Vec<u8>| Bytes { stream: false, at, bytes };
        match self {
            Move::World { at, world_at, view, proj, going } => {
                let m = going.at(0, shown);
                let world: [f32; 16] = std::array::from_fn(|i| if i % 4 < 3 { m[i / 4 * 3 + i % 4] } else { (i == 15) as u32 as f32 });
                let wv = device::mul(&world, view);
                let (mut two, mut own) = (Vec::with_capacity(128), Vec::with_capacity(64));
                floats(&mut two, &device::mul(&wv, proj));
                floats(&mut two, &wv);
                floats(&mut own, &world);
                vec![uniform(*at, two), uniform(at + world_at, own)]
            }
            Move::Bones { at, count, going } => {
                let mut b = Vec::with_capacity(48 * count);
                floats(&mut b, &skin::rows((0..*count).map(|i| going.at(i, shown))));
                vec![uniform(*at, b)]
            }
            Move::Vertices { at, stride, bytes, flow, by } => {
                let mut b = bytes.clone();
                match flow {
                    Flow::Cover(_, line, size) => {
                        // (Its texture's top is the farther side.)
                        let (then, now) = (line.at(by.then), line.at(shown));
                        shift(&mut b, *stride, uv(*stride), [(then[0] - now[0]) / size[0], (now[1] - then[1]) / size[1]]);
                    }
                    Flow::Bar(_, line, over) => {
                        let on = |p: [f32; 3], m: &[f32; 16]| {
                            let c = |k: usize| p[0] * m[k] + p[1] * m[4 + k] + p[2] * m[8 + k] + m[12 + k];
                            [c(0) / c(3), c(1) / c(3)]
                        };
                        let (then, now) = (on(line.at(by.then), &by.camera), on(line.at(shown), camera.unwrap_or(&by.camera)));
                        shift(&mut b, *stride, 0, [0, 1].map(|k| over.goes(k, (now[k] - then[k]) * by.scale[k])));
                    }
                    Flow::Ribbon(trail, edge) => {
                        shift(&mut b, *stride, uv(*stride), [(shown - by.then) as f32 * trail.by_second, 0.0]);
                        let (then, now) = (trail.tip, trail.going.at(0, shown));
                        let two = 2 * *edge as usize * stride..2 * (*edge as usize + 1) * stride;
                        // The newest: its place goes, it has no age.
                        if let (Some(v), Some(back)) = (b.get_mut(two.clone()), inverse(&then).filter(|_| then != now)) {
                            let m = after(&back, &now);
                            for v in v.chunks_exact_mut(*stride) {
                                let p = [0, 4, 8].map(|o| float(v, o));
                                for k in 0..3 {
                                    let new = p[0] * m[k] + p[1] * m[3 + k] + p[2] * m[6 + k] + m[9 + k];
                                    v[4 * k..4 * k + 4].copy_from_slice(&new.to_le_bytes());
                                }
                            }
                        }
                        let to = uv(*stride);
                        for v in two.step_by(*stride) {
                            if let (Some(to), Some(from)) = (b.get_mut(v + to..v + to + 4), bytes.get(v + to..v + to + 4)) {
                                to.copy_from_slice(from);
                            }
                        }
                    }
                    Flow::Quads(_, going) => {
                        let mut v = Vec::with_capacity(b.len());
                        floats(&mut v, &going.vertices(shown));
                        // (The dead's: nothing.)
                        v.resize(b.len(), 0);
                        b = v;
                    }
                }
                vec![Bytes { stream: true, at: *at, bytes: b }]
            }
        }
    }
}

/// Where the texture's coordinates are in a vertex: after the place, the
/// normal, a colour if it has one (the game's formats 2 and 3).
fn uv(stride: usize) -> usize {
    stride - 8
}

/// The vertices of last time by what they're of (`=check`), the camera, the
/// step.
type Last = (Move, [f32; 16], f64);

thread_local! {
    static LAST: std::cell::RefCell<HashMap<(u8, u32), Last>> = std::cell::RefCell::default();
}

/// `=check`: in a frame of the same step and camera, what the last one's
/// move makes of now against what the game has: of the ground's pictures,
/// the bars, the particles.
fn foretold(m: &Move) {
    /// A ribbon's newest edge is where it's thought to have been put: across
    /// the matrix's second axis.
    fn edge_held(t: &crate::game::smooth::Trail, edge: u32, bytes: &[u8], stride: usize) {
        static COUNT: Mutex<(u64, u64, f32)> = Mutex::new((0, 0, 0.0));
        let Some(back) = inverse(&t.tip) else { return };
        let far = (0..2).filter_map(|v| bytes.get((2 * edge as usize + v) * stride..)?.get(..12)).fold(0f32, |most, v| {
            let p = [0, 4, 8].map(|o| float(v, o));
            let on = |k: usize| p[0] * back[k] + p[1] * back[3 + k] + p[2] * back[6 + k] + back[9 + k];
            most.max(on(0).abs()).max(on(2).abs())
        });
        let mut c = COUNT.lock().unwrap();
        *c = (c.0 + 1, c.1 + (far > 0.05) as u64, c.2.max(far));
        if c.0 % 200 == 0 {
            log::info!("between: ribbons' newest edges, where they were put: {}, {} not the same, the most off {}", c.0, c.1, c.2);
        }
    }
    let Move::Vertices { bytes, stride, flow, by, .. } = m else { return };
    let Some(taken) = crate::game::smooth::now() else { return };
    let (kind, key, off) = match flow {
        Flow::Cover(k, ..) => (0, *k, uv(*stride)),
        Flow::Bar(k, ..) => (1, *k, 0),
        Flow::Quads(k, _) => (2, *k, 0),
        Flow::Ribbon(t, edge) => return edge_held(t, *edge, bytes, *stride),
    };
    static COUNTS: Mutex<[(u64, u64, f32); 3]> = Mutex::new([(0, 0, 0.0); 3]);
    let kept = Move::Vertices { at: 0, stride: *stride, bytes: bytes.clone(), flow: flow.clone(), by: *by };
    let Some((was, camera, step)) = LAST.with_borrow_mut(|l| l.insert((kind, key), (kept, by.camera, taken.step))) else { return };
    // (A picture's triangles anew by another cell: nothing to compare.)
    let same_place = |a: &[u8], b: &[u8]| kind != 0 || a[..8] == b[..8];
    let Move::Vertices { bytes: before, .. } = &was else { return };
    // (A bar's green shorter: its unit's hurt, nothing went.)
    let wide = |b: &[u8]| (b.chunks_exact(4 * stride).next()).map(|q| ((float(q, 2 * stride) - float(q, 0)) * 1e5).round());
    if kind == 1 && wide(before) != wide(bytes) {
        return;
    }
    if camera != by.camera || step != taken.step || kind == 0 && before.len() != bytes.len() || !same_place(before, bytes) {
        return;
    }
    let told = &was.bytes(taken.shown, None)[0].bytes;
    let n = told.len().min(bytes.len());
    let far = (0..n / stride).flat_map(|v| [v * stride + off, v * stride + off + 4]).map(|at| (float(told, at) - float(bytes, at)).abs()).fold(0.0, f32::max);
    // A tenth of a pixel or so: coordinates, the screen's 0.8 by 0.6, units.
    // (A bar's put on a whole pixel.)
    let near = [0.002, 0.0004, 0.05][kind as usize];
    let mut c = COUNTS.lock().unwrap();
    let (all, bad, most) = &mut c[kind as usize];
    *all += 1;
    if far > near || n == 0 {
        *bad += 1;
    }
    *most = most.max(far);
    if *all % 500 == 0 {
        log::info!("between: {}, as the frame before foretold: {all}, {bad} not the same, the most off {most}", ["the ground's pictures", "health bars", "emitters"][kind as usize]);
    }
}

impl Gpu {
    /// The uniforms at `at` are of a piece on its way, if it is.
    pub(super) fn going(&mut self, at: u32, world_at: usize, world: &[f32; 16], view: &[f32; 16], proj: &[f32; 16]) {
        // (The same uniforms once more: the last draw's.)
        if matches!(self.moves.last(), Some(Move::World { at: last, .. }) if *last == at) {
            return;
        }
        if let Some(going) = crate::game::smooth::going(world) {
            self.moves.push(Move::World { at, world_at: world_at as u32, view: *view, proj: *proj, going });
        }
    }

    /// The draw's `len` bytes of vertices at `at` in the stream are `flow`'s.
    pub(super) fn flows(&mut self, flow: Flow, at: u32, len: usize, stride: u32, s: &Snap) {
        let Some(taken) = crate::game::smooth::now() else { return };
        let stride = stride as usize;
        let scale = match &flow {
            Flow::Bar(..) if s.ortho => {
                // From the world's picture to the interface's space.
                let whole = device::mul(&s.world_matrix, &s.camera);
                [0, 1].map(|k| self.world.seen[k] / s.viewport[2 + k] as f32 / whole[5 * k])
            }
            Flow::Bar(..) => return,
            _ => [0.0; 2],
        };
        let camera = self.world.camera;
        let known = match &flow {
            Flow::Cover(..) | Flow::Ribbon(..) => matches!(stride, 32 | 36),
            Flow::Bar(..) => camera.is_some() && scale.iter().all(|s| s.is_finite()),
            Flow::Quads(..) => stride == 36,
        };
        if !known {
            return;
        }
        let bytes = self.stream[at as usize..at as usize + len].to_vec();
        let m = Move::Vertices { at, stride, bytes, flow, by: By { camera: camera.unwrap_or(IDENTITY), scale, then: taken.shown } };
        if how().1 {
            foretold(&m);
        }
        self.moves.push(m);
    }
}

/// The frame shown last.
pub struct Kept {
    pub cmds: Vec<Cmd>,
    pub top: Vec<Cmd>,
    pub cursor: (f32, f32),
    pub world: World,
    pub lamps: Vec<lights::Lamp>,
    pub moves: Vec<Move>,
    pub taken: Taken,
    pub view: (f64, f64, f64),
    /// Not drawn yet.
    pub fresh: bool,
    pub by: Drawn,
    /// The uniforms are by another camera than its own now.
    pub went: bool,
    /// Nothing goes on till the next frame but the cursor.
    pub still: bool,
    /// Where the cursor was drawn.
    pub at: (f32, f32),
}

/// Whose matrices (the first of their uniforms) the camera's way changes,
/// and the cursor's: where they are, what they were.
pub struct Drawn {
    world: Vec<(u32, [f32; 16])>,
    cursor: Vec<(u32, [f32; 16], [f32; 2])>,
}

impl Drawn {
    pub fn of(cmds: &[Cmd], top: &[Cmd], uni: &[u8]) -> Drawn {
        let read = |at: u32| -> [f32; 16] { std::array::from_fn(|i| float(uni, at as usize + 4 * i)) };
        let mut at = Vec::with_capacity(cmds.len());
        for c in cmds {
            if let Cmd::Draw(d) = c
                && d.world
            {
                at.push(d.uo);
                if d.copies > 1 {
                    at.extend((0..d.copies).map(|i| d.po + i * COPY_SIZE as u32));
                }
            }
        }
        at.sort_unstable();
        at.dedup();
        let mut cursor: Vec<_> = top.iter().filter_map(|c| if let Cmd::Draw(d) = c { Some((d.uo, read(d.uo), [d.viewport[2], d.viewport[3]])) } else { None }).collect();
        cursor.sort_by_key(|c| c.0);
        cursor.dedup_by_key(|c| c.0);
        Drawn { world: at.into_iter().map(|a| (a, read(a))).collect(), cursor }
    }
}

/// Farther than this a second, or turned by this much in a frame, the camera
/// is put elsewhere, not moved.
const CUT: f32 = 8000.0;
const TURNED: f32 = 0.15;

/// What takes a place on the screen by `a` to the one by `b`.
fn from_to(a: &[f32; 16], b: &[f32; 16]) -> Option<[f64; 16]> {
    let inv = wide_inverse(&a.map(|x| x as f64))?;
    Some(std::array::from_fn(|i| (0..4).map(|k| inv[i / 4 * 4 + k] * b[k * 4 + i % 4] as f64).sum()))
}

fn wide_inverse(m: &[f64; 16]) -> Option<[f64; 16]> {
    // Gauss and Jordan, the largest first.
    let mut a: [[f64; 8]; 4] = std::array::from_fn(|r| std::array::from_fn(|c| if c < 4 { m[4 * r + c] } else { (c - 4 == r) as u32 as f64 }));
    for c in 0..4 {
        let p = (c..4).max_by(|&x, &y| a[x][c].abs().total_cmp(&a[y][c].abs()))?;
        if a[p][c].abs() < 1e-30 {
            return None;
        }
        a.swap(c, p);
        let d = a[c][c];
        a[c] = a[c].map(|x| x / d);
        for r in 0..4 {
            if r != c {
                let k = a[r][c];
                let row = a[c];
                (0..8).for_each(|i| a[r][i] -= k * row[i]);
            }
        }
    }
    Some(std::array::from_fn(|i| a[i / 4][4 + i % 4]))
}

fn by(m: &[f32; 16], d: &[f64; 16]) -> [f32; 16] {
    std::array::from_fn(|i| (0..4).map(|k| m[i / 4 * 4 + k] as f64 * d[k * 4 + i % 4]).sum::<f64>() as f32)
}

/// The camera's last places, when each was: shown between two that are
/// known, never a guess where it goes (it would be put back when it stops).
#[derive(Default)]
struct Camera {
    was: std::collections::VecDeque<(Instant, [f32; 16])>,
    /// How far behind it's shown, seconds: a frame and how late it comes.
    lag: f64,
}

impl Camera {
    fn put(&mut self, at: Instant, m: Option<[f32; 16]>, late: f64) {
        let Some(m) = m else { return self.was.clear() };
        if let Some((t, last)) = self.was.back() {
            let gone = at.saturating_duration_since(*t).as_secs_f64();
            let need = late + gone.min(0.1);
            self.lag += (need - self.lag) * if need > self.lag { 0.3 } else { 0.02 };
            if cut(last, &m, gone as f32) {
                self.was.clear();
            }
        }
        self.was.push_back((at, m));
        while self.was.len() > 8 {
            self.was.pop_front();
        }
    }

    /// Where it's shown at `now`, whether it's where it was last.
    fn at(&self, now: Instant) -> Option<([f32; 16], bool)> {
        let last = self.was.back()?;
        let ago = |t: Instant| now.saturating_duration_since(t).as_secs_f64() - self.lag;
        if ago(last.0) >= 0.0 {
            return Some((last.1, true));
        }
        for i in (1..self.was.len()).rev() {
            let (a, b) = (&self.was[i - 1], &self.was[i]);
            let (from, to) = (ago(a.0), ago(b.0));
            if from >= 0.0 {
                let t = (from / (from - to)) as f32;
                // (By numbers: the camera moved but not turned goes so, turned
                // a little nearly.)
                return Some((std::array::from_fn(|k| if a.1[k] == b.1[k] { b.1[k] } else { a.1[k] + (b.1[k] - a.1[k]) * t }), a.1 == b.1 && i + 1 == self.was.len()));
            }
        }
        self.was.front().map(|f| (f.1, false))
    }
}

/// Whether the camera wasn't moved from `a` to `b` in `secs` but put there.
fn cut(a: &[f32; 16], b: &[f32; 16], secs: f32) -> bool {
    let most = a[..12].iter().fold(0f32, |m, x| m.max(x.abs()));
    if a[..12].iter().zip(&b[..12]).any(|(x, y)| (x - y).abs() > TURNED * most) {
        return true;
    }
    // Where its eye is: what goes to nothing on the screen by it.
    let eye = |m: &[f32; 16]| {
        let i = wide_inverse(&m.map(|x| x as f64))?;
        // (The point with x, y and w none: all depth.)
        Some([i[8] / i[11], i[9] / i[11], i[10] / i[11]])
    };
    match (eye(a), eye(b)) {
        (Some(a), Some(b)) => (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt() as f32 > CUT * secs + 50.0,
        _ => true,
    }
}

/// The pictures the GPU has.
struct Flying {
    count: AtomicU32,
    /// What one takes it, of late, microseconds; when it was last done.
    each: AtomicU64,
    done: Mutex<Instant>,
    /// All of them, since `WC3RUN_FPS`' last word.
    sum: AtomicU64,
}

impl Flying {
    /// One handed over (`Device::poll` tells when it's done).
    fn send(self: &Arc<Self>, queue: &w::Queue) {
        self.count.fetch_add(1, Ordering::AcqRel);
        let (own, from) = (self.clone(), Instant::now());
        queue.on_submitted_work_done(move || {
            let now = Instant::now();
            // (It began on this one when it was done with the one before.)
            let before = std::mem::replace(&mut *own.done.lock().unwrap(), now);
            let took = now.saturating_duration_since(from.max(before)).as_micros() as u64;
            own.sum.fetch_add(took, Ordering::Relaxed);
            let each = own.each.load(Ordering::Relaxed);
            own.each.store((each * 7 + took) / 8, Ordering::Relaxed);
            own.count.fetch_sub(1, Ordering::AcqRel);
        });
    }

    /// Whether it may be given one more: it has none, or one and is quick
    /// enough for a picture a beat (`one`). A slower one would have a line
    /// of them, what's seen further behind by each.
    fn room(&self, one: Duration) -> bool {
        match self.count.load(Ordering::Acquire) {
            0 => true,
            1 => Duration::from_micros(self.each.load(Ordering::Relaxed)) < one,
            _ => false,
        }
    }
}

/// The render thread's.
pub struct Between {
    pub kept: Option<Kept>,
    /// When the next picture is due.
    beat: Instant,
    /// When a picture was last shown.
    last: Instant,
    flying: Arc<Flying>,
    /// How late the frames come after their time was taken, seconds.
    lag: f64,
    camera: Camera,
    /// `=check`: the next picture's file, beside a shot of the game's.
    shot: Option<std::path::PathBuf>,
    tally: Tally,
}

impl Default for Between {
    fn default() -> Self {
        Between { kept: None, beat: Instant::now(), last: Instant::now(), flying: Arc::new(Flying { count: AtomicU32::new(0), each: AtomicU64::new(0), done: Mutex::new(Instant::now()), sum: AtomicU64::new(0) }), lag: 0.0, camera: Camera::default(), shot: None, tally: Tally::default() }
    }
}

/// `WC3RUN_FPS`: what the screen was given in 5 seconds.
struct Tally {
    since: Instant,
    /// The game's frames kept, those of them drawn; the pictures of one
    /// drawn already; the frames drawn as they came.
    game: u32,
    first: u32,
    again: u32,
    lone: u32,
    /// Refreshes of the screen with nothing new; the moves of the last.
    empty: f64,
    moves: usize,
    /// Seconds the render thread waited for the window's next picture.
    wait: f64,
}

impl Default for Tally {
    fn default() -> Self {
        Tally { since: Instant::now(), game: 0, first: 0, again: 0, lone: 0, empty: 0.0, moves: 0, wait: 0.0 }
    }
}

impl Between {
    /// When the next picture is due; None: nothing to draw.
    pub fn due(&self) -> Option<Instant> {
        self.kept.as_ref()?;
        Some(if self.flying.room(beat()) { self.beat } else { self.beat.max(Instant::now() + Duration::from_millis(1)) })
    }

    /// A picture begun: the next beat is one after this one's, not after
    /// the picture's end (unless this one came late by a whole one).
    fn begun(&mut self) {
        let one = beat();
        let now = Instant::now();
        self.beat = if now > self.beat + one { now + one } else { self.beat + one };
    }

    /// The window's next picture was waited for since `from`.
    pub fn waited(&mut self, from: Instant) {
        self.tally.wait += from.elapsed().as_secs_f64();
    }

    /// A picture shown.
    fn shown(&mut self, queue: &w::Queue) {
        let now = Instant::now();
        if between() {
            self.flying.send(queue);
        }
        static ON: OnceLock<bool> = OnceLock::new();
        if *ON.get_or_init(|| std::env::var_os("WC3RUN_FPS").is_some()) {
            let t = &mut self.tally;
            t.empty += ((now - self.last).as_secs_f64() * rate() - 1.0).max(0.0);
            let secs = (now - t.since).as_secs_f64();
            if secs >= 5.0 {
                let each = 1e3 / (t.first + t.again + t.lone).max(1) as f64;
                log::info!("a picture: {:.1} ms of the GPU, {:.1} ms waiting for the window", self.flying.sum.swap(0, Ordering::Relaxed) as f64 / 1e6 * each, t.wait * each);
                log::info!("shown: {} of the game's {} frames, {} of them again, {} as they came; {} moves in the last, {:.1} ms late; {:.0}% of a {:.0} Hz screen's pictures had no new one", t.first, t.game, t.again, t.lone, t.moves, self.lag * 1e3, 100.0 * t.empty / (secs * rate()), rate());
                *t = Tally { since: now, ..Tally::default() };
            }
        }
        self.last = now;
    }

    /// A game's frame drawn as it came.
    pub fn came(&mut self, queue: &w::Queue, shot: Option<std::path::PathBuf>) {
        self.tally.lone += 1;
        if let Some(p) = shot.filter(|_| how().1) {
            self.shot = Some(p.with_extension("").with_added_extension("between.bmp"));
        }
        self.shown(queue);
    }

    /// A game's frame to be drawn at the next beat.
    pub fn keep(&mut self, kept: Kept) {
        let late = kept.taken.at.elapsed().as_secs_f64().min(0.1);
        // (Up at once, down slowly: too little of it is a stop.)
        self.lag = if late > self.lag { self.lag + (late - self.lag) * 0.3 } else { self.lag + (late - self.lag) * 0.02 };
        self.camera.put(kept.taken.at, kept.world.camera, late);
        self.tally.game += 1;
        self.tally.moves = kept.moves.len();
        self.kept = Some(kept);
    }
}

/// `=check`: the moves at the frame's own time are what the game's thread
/// put in its uniforms.
pub fn check(moves: &[Move], taken: &Taken, uni: &[u8], stream: &[u8]) {
    if !how().1 {
        return;
    }
    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    let mut other = 0;
    // (A ribbon's edge is where its unit is, not where it was put.)
    for m in moves.iter().filter(|m| !matches!(m, Move::Vertices { flow: Flow::Ribbon(..), .. })) {
        let same = m.bytes(taken.shown, None).iter().all(|b| (if b.stream { stream } else { uni }).get(b.at as usize..b.at as usize + b.bytes.len()) == Some(&b.bytes[..]));
        other += !same as u64;
    }
    let all = COUNTS[0].fetch_add(moves.len() as u64, Ordering::Relaxed) + moves.len() as u64;
    let bad = COUNTS[1].fetch_add(other, Ordering::Relaxed) + other;
    static FRAMES: AtomicU64 = AtomicU64::new(0);
    if FRAMES.fetch_add(1, Ordering::Relaxed) % 500 == 499 {
        log::info!("between: {all} moves checked, {bad} not the same");
    }
}

impl Out {
    /// The kept frame's picture, what moves put where it is by now.
    pub fn again(&mut self) {
        let _ = self.device.poll(w::PollType::Poll);
        if !self.between.flying.room(beat()) {
            return;
        }
        let Some(mut k) = self.between.kept.take() else { return };
        self.between.begun();
        let now = Instant::now();
        let shown = (k.taken.shown + (now.saturating_duration_since(k.taken.at).as_secs_f64() - self.between.lag) * k.taken.speed).min(k.taken.step);
        let camera = self.between.camera.at(now).filter(|_| k.world.camera.is_some());
        let cursor = if k.top.is_empty() {
            k.cursor
        } else {
            let ((x, y), s) = (host::cursor_now(), host::scale() as f32);
            (x as f32 * s, y as f32 * s)
        };
        if k.still && cursor == k.at && !k.fresh {
            // Nothing's new.
            self.between.kept = Some(k);
            return;
        }
        let mut data = self.device.create_command_encoder(&w::CommandEncoderDescriptor { label: Some("moves") });
        // The camera on its way: all that's by it put by the other.
        let own = k.world.camera;
        let other = camera.map(|(c, _)| c).filter(|c| own.as_ref() != Some(c));
        let turn = other.as_ref().and_then(|c| from_to(own.as_ref()?, c));
        let mut put: std::collections::HashSet<u32> = Default::default();
        let mut write = |stream: bool, at: u32, bytes: &[u8]| {
            if let Some(size) = w::BufferSize::new(bytes.len() as u64) {
                let to = if stream { &self.stream_buf } else { &self.uni_buf };
                self.belt.write_buffer(&mut data, to, at as u64, size).copy_from_slice(bytes);
            }
        };
        let turned = |m: &[f32; 16]| {
            let mut b = Vec::with_capacity(64);
            floats(&mut b, &turn.as_ref().map_or(*m, |d| by(m, d)));
            b
        };
        for m in &k.moves {
            for mut b in m.bytes(shown, other.as_ref()) {
                if let Move::World { at, .. } = m
                    && *at == b.at
                {
                    let whole: [f32; 16] = std::array::from_fn(|i| float(&b.bytes, 4 * i));
                    b.bytes[..64].copy_from_slice(&turned(&whole));
                    put.insert(*at);
                }
                write(b.stream, b.at, &b.bytes);
            }
        }
        if turn.is_some() || k.went {
            for (at, m) in k.by.world.iter().filter(|(at, _)| !put.contains(at)) {
                write(false, *at, &turned(m));
            }
            k.went = turn.is_some();
        }
        if cursor != k.at {
            for (at, m, [w, h]) in &k.by.cursor {
                let (x, y) = (2.0 * (cursor.0 - k.cursor.0) / w, -2.0 * (cursor.1 - k.cursor.1) / h);
                let mut b = Vec::with_capacity(64);
                floats(&mut b, &std::array::from_fn::<f32, 16, _>(|i| m[i] + [x, y, 0.0, 0.0][i % 4] * m[i / 4 * 4 + 3]));
                write(false, *at, &b);
            }
            k.at = cursor;
        }
        // All that moves is where the game has it by its last step, the
        // camera too: the next picture is of the next frame, or the cursor's.
        k.still = (shown >= k.taken.step || k.moves.is_empty()) && camera.is_none_or(|(_, last)| last);
        let world = World { camera: other.or(own), ..k.world.clone() };
        let shot = self.between.shot.take();
        self.belt.finish();
        let mut enc = self.device.create_command_encoder(&w::CommandEncoderDescriptor { label: Some("between") });
        self.picture(&mut enc, &k.cmds, &world, &k.lamps, true, false);
        self.screen_end(&mut enc, &k.top, cursor);
        let end = End { view: k.view, hidden: None, shot };
        let (frame, readback) = self.end(&mut enc, &end).unwrap_or_default();
        let times = self.times.as_ref().and_then(|t| t.resolve(&mut enc));
        self.queue.submit([data.finish(), enc.finish()]);
        if let Some(t) = &self.times {
            t.sent(times, true);
        }
        self.belt.recall();
        if let Some(f) = frame {
            self.queue.present(f);
        }
        *(if k.fresh { &mut self.between.tally.first } else { &mut self.between.tally.again }) += 1;
        k.fresh = false;
        self.between.shown(&self.queue);
        if let (Some(path), Some(b)) = (&end.shot, &readback) {
            self.write_shot(path, b);
        }
        self.between.kept = Some(k);
    }
}
