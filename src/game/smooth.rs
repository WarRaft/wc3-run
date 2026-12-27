//! The world's models drawn between the game's steps. The game moves
//! everything in steps of 25 ms (its clock, `Clock_Of`'s, goes so; every
//! model's matrices change with it and not between), so at 60 frames a
//! second a unit stands still in a third of them and jumps in the rest,
//! while the camera, which goes by the real time, doesn't. Here each piece
//! drawn is put between where it was at the last two steps.
//!
//! - **When**: `Pace`. The steps come when the game has gathered 25 ms, so
//!   the time shown goes with the real one, a step late, held between the
//!   last step and the one before: never a guess of what's to come. At
//!   another speed (a replay's) it goes as fast as the steps do.
//! - **What**: a piece's matrix or its bones' (`Scene_Matrix`'s table),
//!   known by its model's instance and its geoset. A thing just seen, or
//!   gone farther than a thing goes in a step (a blink), is where it is;
//!   one moved between the steps goes by the real time (the ghost of a
//!   building under the cursor): left alone.
//! - **What goes with a unit**: a picture on the ground (a selection circle,
//!   a shadow, a map's image: `covers`), put between its own two places
//!   before the game makes its triangles; a health bar (`bar`), the place
//!   it's put over.
//! - **The game's state isn't touched**: the table is read by the game too
//!   (what's under the cursor, the heights on platforms), so what's put in
//!   it for a flush of the scene is taken out right after; a picture's place
//!   the same.
//! - Particles (`particles`) and ribbons go by the same time.
//! - A step late: 25 ms, all of these alike.
//!
//! `WC3RUN_SMOOTH=0`: as the game draws. `=log`: how even the motion is.

use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

/// The clocks (`Clock_Of`): the game's time, how often it wrapped, by what.
const CLOCKS: u32 = 0x6FAB_73D8;
const TIME: u32 = 0x54;
const MATRICES: u32 = 0x6FAC_BC68;
/// The scene's lists: the entries' count and address, an entry's size,
/// where its piece is.
const LISTS: [(u32, u32, u32, u32); 2] = [(0x6FAC_BBE0, 0x6FAC_BBE4, 0x14, 0), (0x6FAC_BBF0, 0x6FAC_BBF4, 0x18, 0xC)];
const MOST: u32 = 10_000;

/// The game's step, seconds.
const STEP: f64 = 0.025;
/// A model faster than this (a second) isn't moving, it's put elsewhere.
const JUMP: f64 = 6000.0;

fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

pub fn game_time() -> Option<f64> {
    let c = rd(CLOCKS);
    if c == 0 {
        return None;
    }
    let real = |at: u32| f32::from_bits(rd(c + at)) as f64;
    Some(real(TIME) + rd(c + TIME + 4) as f64 * real(TIME + 8))
}

/// The time shown, by the real one and the game's steps.
#[derive(Default)]
struct Pace {
    /// The game's time, had it no steps.
    at: f64,
    real: f64,
    step: f64,
    /// When the last steps came (the real time, the game's).
    came: std::collections::VecDeque<(f64, f64)>,
}

impl Pace {
    /// At `real` seconds the game's at `step`: the time to show.
    fn show(&mut self, real: f64, step: f64) -> f64 {
        if step < self.step || step - self.step > 1.0 {
            // Another game, or a long wait.
            *self = Pace { at: step, real, step, came: Default::default() };
        }
        if step > self.step {
            self.came.push_back((real, step));
            while self.came.len() > 2 && real - self.came[0].0 > 1.0 {
                self.came.pop_front();
            }
        }
        self.at = (self.at + (real - self.real) * self.speed()).clamp(step, step + STEP);
        (self.real, self.step) = (real, step);
        self.at - STEP
    }

    fn speed(&self) -> f64 {
        let (Some(a), Some(b)) = (self.came.front(), self.came.back()) else { return 1.0 };
        if b.0 - a.0 < 0.3 {
            return 1.0;
        }
        let v = (b.1 - a.1) / (b.0 - a.0);
        // One of a replay's (a half, 1, 2, 4, 8), if near: what's measured
        // is off by a step or a slow frame.
        let near = v.max(0.1).log2().round().exp2();
        if (v / near - 1.0).abs() < 0.2 { near } else { v.clamp(0.1, 20.0) }
    }
}

pub type Matrix = [f32; 12];

/// A piece put on its way for this flush: what the render thread puts
/// farther on it (`d3d8::between`), told by the draws that use it.
pub struct Going {
    pub was: Vec<Matrix>,
    pub is: Vec<Matrix>,
    was_at: f64,
    is_at: f64,
}

impl Going {
    /// Its matrix `i` when `shown` is.
    pub fn at(&self, i: usize, shown: f64) -> Matrix {
        let (a, b) = (&self.was[i], &self.is[i]);
        let t = ((shown - self.was_at) / (self.is_at - self.was_at)).clamp(0.0, 1.0) as f32;
        if a == b || t >= 1.0 { *b } else { between(a, b, t) }
    }
}

/// When a flush's pieces were put on their way.
#[derive(Clone, Copy)]
pub struct Taken {
    /// The real moment.
    pub at: Instant,
    /// The time shown, the last step's (it goes no farther).
    pub shown: f64,
    pub step: f64,
    /// The game's seconds in a real one.
    pub speed: f64,
}

/// The pieces of this flush by where their matrices are in the table, and
/// by the matrix of those that have one.
#[derive(Default)]
struct Ways {
    by_place: HashMap<u32, Arc<Going>>,
    by_matrix: HashMap<[u32; 12], Arc<Going>>,
    taken: Option<Taken>,
}

thread_local! {
    static WAYS: RefCell<Ways> = RefCell::default();
}

/// The piece whose bones' matrices are at `at` in the table.
pub fn bones_going(at: u32) -> Option<Arc<Going>> {
    WAYS.with_borrow(|w| w.by_place.get(&at).cloned())
}

/// The piece drawn with this world matrix (4 rows of 4).
pub fn going(world: &[f32; 16]) -> Option<Arc<Going>> {
    WAYS.with_borrow(|w| {
        if w.by_matrix.is_empty() {
            return None;
        }
        w.by_matrix.get(&std::array::from_fn(|i| world[i / 3 * 4 + i % 3].to_bits())).cloned()
    })
}

/// The last flush's time, once.
pub fn taken() -> Option<Taken> {
    WAYS.with_borrow_mut(|w| w.taken.take())
}

/// A piece at the last two steps.
struct Past {
    was: Vec<Matrix>,
    is: Vec<Matrix>,
    was_at: f64,
    is_at: f64,
    /// The frame it was last in.
    frame: u64,
    /// The same at both.
    still: bool,
    /// Till then (the real time) it's one that goes by the real time.
    own: f64,
}

/// `a` to `b`, `t` of the way: the axes turned (their lengths kept, not
/// shortened as a straight line between them would be), the place moved.
fn between(a: &Matrix, b: &Matrix, t: f32) -> Matrix {
    let mut m: Matrix = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    let len = |m: &Matrix, r: usize| (m[r] * m[r] + m[r + 1] * m[r + 1] + m[r + 2] * m[r + 2]).sqrt();
    for r in [0, 3, 6] {
        let (la, lb, now) = (len(a, r), len(b, r), len(&m, r));
        let want = la + (lb - la) * t;
        if now < want * 0.3 {
            // Turned over: no way between.
            return *b;
        }
        if now > 0.0 {
            let k = want / now;
            (m[r], m[r + 1], m[r + 2]) = (m[r] * k, m[r + 1] * k, m[r + 2] * k);
        }
    }
    m
}

#[derive(Default)]
struct Smooth {
    pace: Pace,
    past: HashMap<(u32, u32), Past>,
    /// The present this was worked out for, the time shown then.
    frame: u64,
    shown: f64,
    /// What's put in the table and what was there.
    put: Vec<(u32, Vec<Matrix>)>,
    /// The ground's pictures by their number, the health bars by their unit.
    covers: HashMap<(u32, u32), Past>,
    bars: HashMap<(u32, u32), Past>,
    /// The emitters' and the ribbons' matrices.
    flows: HashMap<(u32, u32), Past>,
    /// Where each picture's triangles were last made for.
    made: HashMap<u32, [u32; 3]>,
    log: Log,
}

/// `=log`: of the pieces that move, how many frames they stood in, and how
/// uneven their way is: what the game has, what's drawn.
#[derive(Default)]
struct Log {
    /// The models', the ground's pictures', the health bars', the
    /// particles', the ribbons'.
    of: [Kind; 5],
    /// How many times the game moved a picture or a bar and not the models
    /// by it, or them and not it (they'd be shown a step apart); of how many.
    apart: [(u64, u64); 2],
}

#[derive(Default)]
struct Kind {
    moving: [u64; 2],
    stood: [u64; 2],
    last: HashMap<(u32, u32), [[f32; 3]; 2]>,
    /// Two flushes a frame: this frame's, kept apart.
    now: HashMap<(u32, u32), [[f32; 3]; 2]>,
}

thread_local! {
    static SMOOTH: RefCell<Smooth> = RefCell::default();
}

fn how() -> u8 {
    static HOW: OnceLock<u8> = OnceLock::new();
    *HOW.get_or_init(|| match std::env::var("WC3RUN_SMOOTH").as_deref() {
        Ok("0") => 0,
        Ok("log") => 2,
        _ => 1,
    })
}

fn real() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

unsafe fn matrices<'a>(at: u32, n: u32) -> &'a mut [Matrix] {
    unsafe { std::slice::from_raw_parts_mut(at as usize as *mut Matrix, n as usize) }
}

/// Before the scene's flush: the world's pieces put between their steps.
pub fn before(frame: u64) {
    if how() == 0 {
        return;
    }
    let Some(step) = game_time() else { return };
    SMOOTH.with_borrow_mut(|s| {
        let now = real();
        s.turn(frame, now, step);
        let table = rd(MATRICES);
        for (count, list, size, piece) in LISTS {
            for i in 0..rd(count).min(MOST) {
                let entry = rd(list) + size * i;
                if piece != 0 && rd(entry) != 0 {
                    // Not a model's.
                    continue;
                }
                let at = rd(entry + piece);
                let (slot, geoset, instance) = (rd(at + 8), rd(at + 0xC), rd(at + 0x14));
                if slot == u32::MAX {
                    continue;
                }
                let n = if rd(geoset + 0x104) != 0 { rd(geoset + 0xF0) } else { 1 };
                if n == 0 || n > 1024 {
                    continue;
                }
                // Safety: the game's own table, a piece's matrices one after
                // another there; its thread is this one.
                let there = unsafe { matrices(table + 0x30 * slot, n) };
                s.piece((instance, geoset), table + 0x30 * slot, there, frame, now, step);
            }
        }
        if crate::win::d3d8::between() {
            WAYS.with_borrow_mut(|w| w.taken = Some(Taken { at: Instant::now(), shown: s.shown, step, speed: s.pace.speed() }));
        }
    });
}

/// After it: the table as the game had it.
pub fn after() {
    SMOOTH.with_borrow_mut(|s| {
        for (at, was) in s.put.drain(..) {
            unsafe { matrices(at, was.len() as u32) }.copy_from_slice(&was);
        }
    });
    WAYS.with_borrow_mut(|w| {
        w.by_place.clear();
        w.by_matrix.clear();
    });
}

/// A thing now at `there`: `None` it's there, else how far it is on its way
/// from `was` to `is` at the time shown.
fn way(past: &mut HashMap<(u32, u32), Past>, key: (u32, u32), there: &[Matrix], frame: u64, now: f64, step: f64, shown: f64) -> Option<f32> {
    let p = match past.entry(key) {
        std::collections::hash_map::Entry::Vacant(e) => {
            e.insert(Past { was: there.to_vec(), is: there.to_vec(), was_at: step, is_at: step, frame, still: true, own: 0.0 });
            return None;
        }
        std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
    };
    // Out of sight for a while: as if just seen.
    let fresh = p.is.len() != there.len() || p.frame + 30 < frame || step < p.is_at;
    p.frame = frame;
    if fresh {
        p.was.clear();
        p.was.extend_from_slice(there);
        p.is.clone_from(&p.was);
        (p.was_at, p.is_at, p.still) = (step, step, true);
        return None;
    }
    let same = p.is.as_slice() == there;
    if step > p.is_at {
        if same {
            if !p.still {
                p.was.copy_from_slice(there);
            }
            p.still = true;
        } else {
            std::mem::swap(&mut p.was, &mut p.is);
            p.is.copy_from_slice(there);
            p.still = false;
        }
        (p.was_at, p.is_at) = (p.is_at, step);
        let far = (0..3).map(|k| (p.is[0][9 + k] - p.was[0][9 + k]).powi(2)).sum::<f32>().sqrt() as f64;
        if far > JUMP * (p.is_at - p.was_at) {
            p.was.copy_from_slice(there);
            p.still = true;
        }
    } else if !same {
        // Between the steps: turned to the camera (its bones), or one
        // that goes by the real time.
        if p.is[0][9..] != there[0][9..] {
            p.own = now + 1.0;
        }
        p.is.copy_from_slice(there);
        p.still = false;
    }
    if p.still || now <= p.own || p.is_at <= p.was_at {
        return None;
    }
    let t = ((shown - p.was_at) / (p.is_at - p.was_at)).clamp(0.0, 1.0) as f32;
    (t < 1.0).then_some(t)
}

/// A thing that is a place alone.
fn place(at: [f32; 3]) -> Matrix {
    [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, at[0], at[1], at[2]]
}

impl Smooth {
    /// The time shown at this frame, worked out by the first to ask, and
    /// again if the game made a step since.
    fn turn(&mut self, frame: u64, now: f64, step: f64) {
        if self.frame == frame && self.pace.step == step {
            return;
        }
        self.shown = self.pace.show(now, step);
        if self.frame == frame {
            return;
        }
        self.frame = frame;
        if frame.is_multiple_of(256) {
            for past in [&mut self.past, &mut self.covers, &mut self.bars, &mut self.flows] {
                past.retain(|_, p| p.frame + 256 > frame);
            }
        }
        if how() == 2 {
            self.log.frame();
        }
    }

    /// Where a thing that is a place alone is shown.
    fn shown_at(&mut self, bar: bool, key: u32, at: [f32; 3], frame: u64, now: f64, step: f64) -> [f32; 3] {
        let past = if bar { &mut self.bars } else { &mut self.covers };
        let key = (key, bar as u32);
        let mut out = at;
        if let Some(t) = way(past, key, &[place(at)], frame, now, step, self.shown) {
            let p = &past[&key];
            out = std::array::from_fn(|k| p.was[0][9 + k] + (p.is[0][9 + k] - p.was[0][9 + k]) * t);
        }
        if how() == 2 {
            self.log.of[1 + bar as usize].now.insert(key, [at, out]);
        }
        out
    }

    fn piece(&mut self, key: (u32, u32), at: u32, there: &mut [Matrix], frame: u64, now: f64, step: f64) {
        if self.past.get(&key).is_some_and(|p| p.frame == frame) {
            // Another entry of the same piece (its layers): done.
            return;
        }
        let raw = [there[0][9], there[0][10], there[0][11]];
        if let Some(t) = way(&mut self.past, key, there, frame, now, step, self.shown) {
            let p = &self.past[&key];
            self.put.push((at, there.to_vec()));
            for ((m, a), b) in there.iter_mut().zip(&p.was).zip(&p.is) {
                *m = if a == b { *b } else { between(a, b, t) };
            }
            if crate::win::d3d8::between() {
                let g = Arc::new(Going { was: p.was.clone(), is: p.is.clone(), was_at: p.was_at, is_at: p.is_at });
                WAYS.with_borrow_mut(|w| {
                    if there.len() == 1 {
                        w.by_matrix.insert(there[0].map(f32::to_bits), g.clone());
                    }
                    w.by_place.insert(at, g);
                });
            }
        }
        if how() == 2 {
            self.log.of[0].now.insert(key, [raw, [there[0][9], there[0][10], there[0][11]]]);
        }
    }
}

/// The time this frame shows.
pub struct Moment {
    pub frame: u64,
    /// The real time, seconds.
    pub now: f64,
    /// The game's last step, and what's shown: no later, a step before it at
    /// the most.
    pub step: f64,
    pub shown: f64,
}

pub fn on() -> bool {
    how() != 0
}

pub fn logged() -> bool {
    how() == 2
}

/// `None`: nothing's drawn between the steps.
pub fn moment() -> Option<Moment> {
    if how() == 0 {
        return None;
    }
    let step = game_time()?;
    let (frame, now) = (crate::win::d3d8::skin::frame(), real());
    let shown = SMOOTH.with_borrow_mut(|s| {
        s.turn(frame, now, step);
        s.shown
    });
    Some(Moment { frame, now, step, shown })
}

/// An emitter's matrix (`ribbon`: a ribbon's) as it's shown.
pub fn matrix(m: &Moment, ribbon: bool, key: u32, at: [f32; 12]) -> [f32; 12] {
    SMOOTH.with_borrow_mut(|s| {
        let key = (key, ribbon as u32);
        let shown = way(&mut s.flows, key, &[at], m.frame, m.now, m.step, m.shown).map_or(at, |t| {
            let p = &s.flows[&key];
            between(&p.was[0], &p.is[0], t)
        });
        if ribbon && how() == 2 {
            s.log.of[4].now.insert(key, [[at[9], at[10], at[11]], [shown[9], shown[10], shown[11]]]);
        }
        shown
    })
}

/// A particle for the log: where the game has it, where it's shown.
pub fn note_particle(key: (u32, u32), raw: [f32; 3], shown: [f32; 3]) {
    if how() == 2 {
        SMOOTH.with_borrow_mut(|s| s.log.of[3].now.insert(key, [raw, shown]));
    }
}

/// Before the ground's pictures are made ready for a frame
/// (`Terrain_ReadyCovers`): their count and address, one's size, its flags
/// (there, shown, its triangles to be made), its place.
const READY: (u32, [u8; 10]) = (0x6F75_ABD0, [0x51, 0x53, 0x8B, 0xD9, 0x8B, 0x83, 0xC8, 0x02, 0x00, 0x00]);
const COVERS: (u32, u32, u32) = (0x2C8, 0x2CC, 0xA0);
const FLAGS: u32 = 4;
const PLACE: u32 = 0xC;
const MAKE: u32 = 8;

/// A unit's place for what's put over it on the screen
/// (`Widget_BarPlace`), asked by `Widget_OnScreen` alone here.
const OVER: (u32, [u8; 10]) = (0x6F33_3FB0, [0x6A, 0xFF, 0x68, 0xE8, 0xCF, 0x81, 0x6F, 0x64, 0xA1, 0x00]);
const ASKED_FROM: u32 = 0x6F33_424D;

static ORIGINALS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

fn read_place(at: u32) -> [f32; 3] {
    std::array::from_fn(|k| f32::from_bits(rd(at + 4 * k as u32)))
}

fn write_place(at: u32, p: [f32; 3]) {
    for (k, v) in p.into_iter().enumerate() {
        unsafe { mem::write_u32(at + 4 * k as u32, v.to_bits()) };
    }
}

/// The ground's pictures made ready where they're shown, their places the
/// game's again after.
fn covers(c: &mut Call) -> u64 {
    let (terrain, seen) = (c.ecx, c.arg(0));
    let frame = crate::win::d3d8::skin::frame();
    let mut put: Vec<(u32, [f32; 3])> = Vec::new();
    if let Some(step) = game_time() {
        SMOOTH.with_borrow_mut(|s| {
            let now = real();
            s.turn(frame, now, step);
            let (n, list) = (rd(terrain + COVERS.0), rd(terrain + COVERS.1));
            for i in 0..n.min(MOST) {
                let cover = list + COVERS.2 * i;
                let flags = rd(cover + FLAGS);
                if flags & 3 != 3 {
                    continue;
                }
                let at = read_place(cover + PLACE);
                let shown = s.shown_at(false, i, at, frame, now, step);
                let bits = shown.map(f32::to_bits);
                if shown != at {
                    write_place(cover + PLACE, shown);
                    put.push((cover + PLACE, at));
                }
                if s.made.insert(i, bits).is_some_and(|was| was != bits) {
                    unsafe { mem::write_u32(cover + FLAGS, flags | MAKE) };
                }
            }
        });
    }
    let r = hook::call_fast(c.cpu, ORIGINALS[0].load(Ordering::Relaxed), terrain, c.edx, &[seen]);
    for (at, was) in put {
        write_place(at, was);
    }
    r as u64
}

/// A unit's place, as it's shown when it's for its health bar.
fn bar(c: &mut Call) -> u64 {
    let (out, unit) = (c.ecx, c.edx);
    let from = rd(c.esp);
    let r = hook::call_fast(c.cpu, ORIGINALS[1].load(Ordering::Relaxed), out, unit, &[]);
    if from != ASKED_FROM || unit == 0 {
        return r as u64;
    }
    if let Some(step) = game_time() {
        SMOOTH.with_borrow_mut(|s| {
            let (now, frame) = (real(), crate::win::d3d8::skin::frame());
            s.turn(frame, now, step);
            write_place(out, s.shown_at(true, unit, read_place(out), frame, now, step));
        });
    }
    r as u64
}

pub fn install(cpu: &mut dyn Cpu) {
    if how() == 0 {
        return;
    }
    type Ours = fn(&mut Call) -> u64;
    let hooks: [((u32, [u8; 10]), u16, Ours); 2] = [(READY, 4, covers), (OVER, 0, bar)];
    for (((at, starts), pop, ours), original) in hooks.into_iter().zip(&ORIGINALS) {
        let now = unsafe { mem::slice(at, starts.len() as u32) };
        // A chain of calls may already be ours there (`call_chains`).
        if now != starts && now[0] != 0xE9 {
            log::error!("smooth: Game.dll's {at:#x} isn't what's expected");
            continue;
        }
        match hook::switchable(cpu, at, pop, Arc::new(ours), true) {
            Ok(s) => original.store(s.original, Ordering::Relaxed),
            Err(e) => log::error!("smooth: {at:#x}: {e}"),
        }
    }
}

impl Log {
    fn frame(&mut self) {
        self.apart();
        for (kind, name, most) in self.of.iter_mut().zip(["models", "ground's pictures", "health bars", "particles", "ribbons"]).zip([20_000, 2000, 2000, 5000, 1000]).map(|((k, n), m)| (k, n, m)) {
            kind.frame(name, most);
        }
    }
}

impl Log {
    fn apart(&mut self) {
        let models: Vec<_> = self.of[0].now.iter().filter_map(|(k, is)| Some((is[0], self.of[0].last.get(k)?[0]))).collect();
        for (which, name) in [(1, "ground's pictures"), (2, "health bars")] {
            let (apart, count) = &mut self.apart[which - 1];
            for (key, is) in &self.of[which].now {
                let Some(was) = self.of[which].last.get(key).filter(|was| was[1] != is[1]) else { continue };
                let mut by = models.iter().filter(|(m, _)| (m[0] - is[0][0]).hypot(m[1] - is[0][1]) < 50.0).map(|(m, w)| m != w).peekable();
                if by.peek().is_some() {
                    *apart += (by.any(|stepped| stepped) != (is[0] != was[0])) as u64;
                    *count += 1;
                }
            }
            if *count > 5000 {
                log::info!("smooth: the {name} moved by the game in another frame than their models: {:.2}%", 100.0 * *apart as f64 / *count as f64);
                (*apart, *count) = (0, 0);
            }
        }
    }
}

impl Kind {
    fn frame(&mut self, name: &str, most: u64) {
        let now = std::mem::take(&mut self.now);
        for (k, is) in &now {
            let Some(was) = self.last.get(k) else { continue };
            let gone = |i: usize| (0..3).map(|k| (is[i][k] - was[i][k]).powi(2)).sum::<f32>().sqrt();
            let (raw, ours) = (gone(0), gone(1));
            // Moving: by either.
            if raw > 0.01 || ours > 0.01 {
                for (i, d) in [raw, ours].into_iter().enumerate() {
                    self.moving[i] += 1;
                    self.stood[i] += (d <= 0.01) as u64;
                }
            }
        }
        self.last = now;
        if self.moving[0] > most {
            let share = |i: usize| 100.0 * self.stood[i] as f64 / self.moving[i] as f64;
            log::info!("smooth: of the {name} that move, stood still between two frames: the game's {:.1}%, ours {:.1}%", share(0), share(1));
            (self.moving, self.stood) = ([0; 2], [0; 2]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames of `dt` seconds, the game at `speed`: the times shown.
    fn run(dt: impl Fn(usize) -> f64, speed: f64, frames: usize) -> Vec<(f64, f64, f64)> {
        let mut p = Pace::default();
        let mut real = 0.0;
        (0..frames)
            .map(|i| {
                real += dt(i);
                let step = (real * speed / STEP).floor() * STEP;
                (real, step, p.show(real, step))
            })
            .collect()
    }

    #[test]
    fn the_time_shown_is_even() {
        for (dt, speed) in [(1.0 / 60.0, 1.0), (1.0 / 144.0, 1.0), (1.0 / 31.0, 1.0), (1.0 / 60.0, 2.0)] {
            let t = run(|_| dt, speed, 600);
            for w in t[300..].windows(2) {
                let gone = w[1].2 - w[0].2;
                assert!((gone - dt * speed).abs() < 0.2 * dt * speed, "{dt} at {speed}: {gone}");
                // Between the last step and the one before.
                assert!(w[1].2 <= w[1].1 + 1e-9 && w[1].2 >= w[1].1 - STEP - 1e-9);
            }
        }
    }

    #[test]
    fn it_never_goes_back() {
        let t = run(|i| [0.008, 0.021, 0.013, 0.045, 0.009][i % 5], 1.0, 2000);
        assert!(t.windows(2).all(|w| w[1].2 >= w[0].2 - 1e-9));
    }

    #[test]
    fn a_turn_keeps_its_size() {
        let a: Matrix = [2.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0];
        let b: Matrix = [0.0, 2.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 10.0, 0.0, 0.0];
        let m = between(&a, &b, 0.5);
        assert!((m[0] - 2f32.sqrt()).abs() < 1e-5 && (m[1] - 2f32.sqrt()).abs() < 1e-5 && m[9] == 5.0);
    }
}
