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
//! - **The game's state isn't touched**: the table is read by the game too
//!   (what's under the cursor, the heights on platforms), so what's put in
//!   it for a flush of the scene is taken out right after.
//! - A step late: 25 ms, for the models alone. Particles, health bars and
//!   the ground's pictures are where the game has them.
//!
//! `WC3RUN_SMOOTH=0`: as the game draws. `=log`: how even the motion is.

use crate::mem;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;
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

fn game_time() -> Option<f64> {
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

type Matrix = [f32; 12];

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
    log: Log,
}

/// `=log`: of the pieces that move, how many frames they stood in, and how
/// uneven their way is: what the game has, what's drawn.
#[derive(Default)]
struct Log {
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
        if s.frame != frame {
            s.frame = frame;
            s.shown = s.pace.show(now, step);
            if frame.is_multiple_of(256) {
                s.past.retain(|_, p| p.frame + 256 > frame);
            }
            if how() == 2 {
                s.log.frame();
            }
        }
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
    });
}

/// After it: the table as the game had it.
pub fn after() {
    SMOOTH.with_borrow_mut(|s| {
        for (at, was) in s.put.drain(..) {
            unsafe { matrices(at, was.len() as u32) }.copy_from_slice(&was);
        }
    });
}

impl Smooth {
    fn piece(&mut self, key: (u32, u32), at: u32, there: &mut [Matrix], frame: u64, now: f64, step: f64) {
        let shown = self.shown;
        let p = match self.past.entry(key) {
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(Past { was: there.to_vec(), is: there.to_vec(), was_at: step, is_at: step, frame, still: true, own: 0.0 });
                return;
            }
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
        };
        if p.frame == frame {
            // Another entry of the same piece (its layers): done.
            return;
        }
        // Out of sight for a while: as if just seen.
        let fresh = p.is.len() != there.len() || p.frame + 30 < frame || step < p.is_at;
        p.frame = frame;
        if fresh {
            p.was.clear();
            p.was.extend_from_slice(there);
            p.is.clone_from(&p.was);
            (p.was_at, p.is_at, p.still) = (step, step, true);
            return;
        }
        let same = p.is.as_slice() == &*there;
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
        let raw = [there[0][9], there[0][10], there[0][11]];
        if !p.still && now > p.own && p.is_at > p.was_at {
            let t = ((shown - p.was_at) / (p.is_at - p.was_at)).clamp(0.0, 1.0) as f32;
            if t < 1.0 {
                self.put.push((at, there.to_vec()));
                for ((m, a), b) in there.iter_mut().zip(&p.was).zip(&p.is) {
                    *m = if a == b { *b } else { between(a, b, t) };
                }
            }
        }
        if how() == 2 {
            self.log.now.insert(key, [raw, [there[0][9], there[0][10], there[0][11]]]);
        }
    }
}

impl Log {
    fn frame(&mut self) {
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
        if self.moving[0] > 20_000 {
            let share = |i: usize| 100.0 * self.stood[i] as f64 / self.moving[i] as f64;
            log::info!("smooth: of what moves, stood still between two frames: the game's {:.1}%, ours {:.1}%", share(0), share(1));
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
