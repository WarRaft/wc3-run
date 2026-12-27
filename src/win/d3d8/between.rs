//! The pictures drawn at the screen's rate, not the game's: a game's frame
//! only hands over what it's of (its data sent to the GPU, its commands
//! kept), and the render thread draws the last one there at each beat of
//! its own, what moves put where it is by then (`game::smooth`: the game's
//! last step is known a step before it's shown, so it's no guess). The
//! game's thread never waits for a picture.
//!
//! - **What's kept**: a frame of one batch that begins by clearing all.
//!   Its vertices and uniforms stay on the GPU (nothing else writes there
//!   till the next batch): only the matrices of what moves are written
//!   again. Another frame is drawn at once, as it comes.
//! - **When**: a beat after the last picture, if the GPU is done with it;
//!   none when nothing has come and all that moves is where the last step
//!   has it.
//! - **How far**: by the real time, less a lag: how late the frames come
//!   after their time was taken (else what moves would stand at the step
//!   till the next frame is there).
//! - Never in a frame with a shot, joining's words, a transition's order.
//!   `Handle::settle` drops the kept frame: the queue and the surface are
//!   the game's thread's after it.
//!
//! `WC3RUN_BETWEEN=1` (60 a second) or a rate; `=check`: each frame's moves
//! at its own time compared with its uniforms. Off till all that moves goes
//! along: the camera, the ground's pictures, health bars and particles are
//! as in the game's last frame.

use super::render::{End, Out};
use super::*;
use crate::game::smooth::{Going, Taken};
use std::time::{Duration, Instant};

/// Pictures a second (0: none between), whether checked.
fn how() -> (f64, bool) {
    static HOW: OnceLock<(f64, bool)> = OnceLock::new();
    *HOW.get_or_init(|| match std::env::var("WC3RUN_BETWEEN").as_deref() {
        Ok("check") => (60.0, true),
        Ok("1") => (60.0, false),
        Ok(v) => (v.parse::<f64>().ok().filter(|r| r.is_finite()).unwrap_or(0.0).clamp(0.0, 1000.0), false),
        Err(_) => (0.0, false),
    })
}

pub fn between() -> bool {
    how().0 > 0.0
}

/// What of a batch's uniforms moves.
pub enum Move {
    /// A draw's matrices, or its copy's: world by view by projection and
    /// world by view at `at`, the world's `world_at` after it.
    World { at: u32, world_at: u32, view: [f32; 16], proj: [f32; 16], going: Arc<Going> },
    /// The first `count` of its bones'.
    Bones { at: u32, count: usize, going: Arc<Going> },
}

impl Move {
    /// Its bytes when `shown` is, and where they go.
    fn bytes(&self, shown: f64) -> Vec<(u32, Vec<u8>)> {
        match self {
            Move::World { at, world_at, view, proj, going } => {
                let m = going.at(0, shown);
                let world: [f32; 16] = std::array::from_fn(|i| if i % 4 < 3 { m[i / 4 * 3 + i % 4] } else { (i == 15) as u32 as f32 });
                let wv = device::mul(&world, view);
                let (mut two, mut own) = (Vec::with_capacity(128), Vec::with_capacity(64));
                floats(&mut two, &device::mul(&wv, proj));
                floats(&mut two, &wv);
                floats(&mut own, &world);
                vec![(*at, two), (at + world_at, own)]
            }
            Move::Bones { at, count, going } => {
                let mut b = Vec::with_capacity(48 * count);
                floats(&mut b, &skin::rows((0..*count).map(|i| going.at(i, shown))));
                vec![(*at, b)]
            }
        }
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
}

/// The render thread's.
pub struct Between {
    pub kept: Option<Kept>,
    /// When the next picture is due.
    beat: Instant,
    /// When a picture was last shown; whether the GPU is done with it.
    last: Instant,
    done: Arc<AtomicBool>,
    /// How late the frames come after their time was taken, seconds.
    lag: f64,
    tally: Tally,
}

impl Default for Between {
    fn default() -> Self {
        Between { kept: None, beat: Instant::now(), last: Instant::now(), done: Arc::new(AtomicBool::new(true)), lag: 0.0, tally: Tally::default() }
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
}

impl Default for Tally {
    fn default() -> Self {
        Tally { since: Instant::now(), game: 0, first: 0, again: 0, lone: 0, empty: 0.0, moves: 0 }
    }
}

impl Between {
    /// When the next picture is due; None: nothing to draw.
    pub fn due(&self) -> Option<Instant> {
        self.kept.as_ref()?;
        Some(if self.done.load(Ordering::Acquire) { self.beat } else { self.beat.max(Instant::now() + Duration::from_millis(1)) })
    }

    /// A picture begun: the next beat is one after this one's, not after
    /// the picture's end (unless this one came late by a whole one).
    fn begun(&mut self) {
        let one = Duration::from_secs_f64(1.0 / how().0);
        let now = Instant::now();
        self.beat = if now > self.beat + one { now + one } else { self.beat + one };
    }

    /// A picture shown.
    fn shown(&mut self, queue: &w::Queue) {
        let now = Instant::now();
        if between() {
            let done = Arc::new(AtomicBool::new(false));
            self.done = done.clone();
            queue.on_submitted_work_done(move || done.store(true, Ordering::Release));
        }
        static ON: OnceLock<bool> = OnceLock::new();
        if *ON.get_or_init(|| std::env::var_os("WC3RUN_FPS").is_some()) {
            let t = &mut self.tally;
            t.empty += ((now - self.last).as_secs_f64() * 60.0 - 1.0).max(0.0);
            let secs = (now - t.since).as_secs_f64();
            if secs >= 5.0 {
                log::info!("shown: {} of the game's {} frames, {} of them again, {} as they came; {} moves in the last, {:.1} ms late; {:.0}% of a 60 Hz screen's pictures had no new one", t.first, t.game, t.again, t.lone, t.moves, self.lag * 1e3, 100.0 * t.empty / (secs * 60.0));
                *t = Tally { since: now, ..Tally::default() };
            }
        }
        self.last = now;
    }

    /// A game's frame drawn as it came.
    pub fn came(&mut self, queue: &w::Queue) {
        self.tally.lone += 1;
        self.shown(queue);
    }

    /// A game's frame to be drawn at the next beat.
    pub fn keep(&mut self, kept: Kept) {
        let late = kept.taken.at.elapsed().as_secs_f64().min(0.1);
        // (Up at once, down slowly: too little of it is a stop.)
        self.lag = if late > self.lag { self.lag + (late - self.lag) * 0.3 } else { self.lag + (late - self.lag) * 0.02 };
        self.tally.game += 1;
        self.tally.moves = kept.moves.len();
        self.kept = Some(kept);
    }
}

/// `=check`: the moves at the frame's own time are what the game's thread
/// put in its uniforms.
pub fn check(moves: &[Move], taken: &Taken, uni: &[u8]) {
    if !how().1 {
        return;
    }
    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    let mut other = 0;
    for m in moves {
        let same = m.bytes(taken.shown).iter().all(|(at, b)| uni.get(*at as usize..*at as usize + b.len()) == Some(b));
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
        if !self.between.done.load(Ordering::Acquire) {
            return;
        }
        let Some(mut k) = self.between.kept.take() else { return };
        self.between.begun();
        let shown = (k.taken.shown + (k.taken.at.elapsed().as_secs_f64() - self.between.lag) * k.taken.speed).min(k.taken.step);
        let mut data = self.device.create_command_encoder(&w::CommandEncoderDescriptor { label: Some("moves") });
        for (at, b) in k.moves.iter().flat_map(|m| m.bytes(shown)) {
            if let Some(size) = w::BufferSize::new(b.len() as u64) {
                self.belt.write_buffer(&mut data, &self.uni_buf, at as u64, size).copy_from_slice(&b);
            }
        }
        self.belt.finish();
        let mut enc = self.device.create_command_encoder(&w::CommandEncoderDescriptor { label: Some("between") });
        self.picture(&mut enc, &k.cmds, &k.world, &k.lamps, true, false);
        self.screen_end(&mut enc, &k.top, k.cursor);
        let end = End { view: k.view, hidden: None, shot: None };
        let frame = self.end(&mut enc, &end).and_then(|(f, _)| f);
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
        // All that moves is where the game's last step has it: no more.
        if shown < k.taken.step && !k.moves.is_empty() {
            self.between.kept = Some(k);
        }
    }
}
