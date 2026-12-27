//! An emitter's particles made its quads: Game.dll 1.26a +0x4f44d0
//! (`Particles_Fill`: `Particle_Quad`, `Particle_LookAt` for each), 6% of a
//! busy dungeon's frame in x87 code. Its matrix and states, and the draw,
//! stay the game's (`Particles_Draw`); the vertices (0x24 bytes: the place,
//! a normal up, the colour, the cell's coordinates) and indices are written
//! where it locked them.
//!
//! An emitter: its cells (+0xc how many columns, as a shift, +0x188 as a
//! number, +0x10 a cell's width, +0x14 its height, +0x18 its corners), its
//! particles (+0x70, 0x20 bytes each: the place, +0xc which of the three
//! segments of its life, +0x10 where it goes, +0x1c its age), those alive
//! (+0x80 their numbers, +0x88 how many), where the vertices and indices go
//! (+0xa0, +0xa4), +0xa0 the tail's length (+0xb0), the segments (+0xb4,
//! 0x54 bytes each), how it turns (+0x168), flags (+0x194: 4 a head, 8 a
//! tail, 0x10 the farthest first, 0x400 lying along where it goes).
//!
//! Only drawn, but each number is the game's (its operations `f64`'s,
//! rounded where it stores a float), so the check can be exact.
//! `WC3RUN_PARTICLES=0`: the game's; `=check`: both, compared.
//!
//! **Between the game's steps** (`smooth`): the game ages and moves an
//! emitter's particles once a step (+0x4f4020, `Particles_Update`), those
//! just born where the unit is by then, while the unit is still shown on its
//! way there. So the particles as they were before the step are kept
//! (`stepped`) and drawn as far on from it as the time shown is, moved as
//! the game moves them (`on`): those born in the step aren't there yet, those
//! that die in it still are. An emitter whose particles go with it (flag
//! 0x200) has its matrix put between the steps too; a ribbon's edges, which
//! it makes by the real time, are given the matrix its unit is shown by.
//! Not with `WC3RUN_PARTICLES` 0 or check, nor `WC3RUN_SMOOTH=0`.

use super::bones::{byte, d, f, get, rd, unit};
use super::smooth;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// ECX the emitter; its matrix, how many vertices and indices a particle
/// has; pops 12.
const FILL: u32 = 0x6F4F_44D0;
const FILL_STARTS: [u8; 7] = [0x55, 0x8B, 0xEC, 0x6A, 0xFE, 0x68, 0x20];
const VERTEX: usize = 9;
const CORNERS: [[f32; 2]; 4] = [[-1.0, 1.0], [-1.0, -1.0], [1.0, 1.0], [1.0, -1.0]];
/// Two lengths squared nearer than this are the same (+0x92e790).
const NEAR: f32 = f32::from_bits(0x3480_0000);

/// A segment of the particles' life: what's at its start and how much it
/// changes in it, the numbers as 1/16384 of one (+0x4f59c0).
struct Segment {
    changes: [i32; 4],
    colour: [u8; 4],
    cells: [i32; 4],
    grows: f32,
    rate: f32,
    begins: f32,
    size: f32,
    times: f32,
}

impl Segment {
    fn of(at: u32) -> Segment {
        let int = |o: u32| rd(at + o) as i32;
        let float = |o: u32| f32::from_bits(rd(at + o));
        Segment {
            changes: [int(12), int(8), int(4), int(0)],
            colour: rd(at + 0x30).to_le_bytes(),
            cells: [int(0x10), int(0x14), int(0x18), int(0x1C)],
            grows: float(0x20),
            rate: float(0x24),
            begins: float(0x28),
            size: float(0x48),
            times: float(0x50),
        }
    }

    /// At an age: the colour, the size, the head's cell and the tail's.
    fn at(&self, age: f32) -> (u32, f32, u32, u32) {
        // A float's bits past 512 are the integer, as the game takes them.
        let whole = |v: f32| (v + 512.0).to_bits() >> 14;
        let part = |by: i32, t: f32, from: i32| f(by as f64 * d(t) + from as f64);
        let t = f((d(age) - d(self.begins)) * d(self.rate));
        // The two constants are floats, kept as doubles.
        let t = f(d(t) * d(0.99) + d(0.005));
        let colour = u32::from_le_bytes(std::array::from_fn(|i| whole(part(self.changes[i], t, self.colour[i] as i32)) as u8));
        let size = f(d(self.grows) * d(t) + d(self.size));
        let c = if self.times == 1.0 { t } else { f(d(f(d(self.times) * d(t))) % 1.0) };
        let [head, heads, tail, tails] = self.cells;
        (colour, size, whole(part(heads, c, head)) & 0xFF, whole(part(tails, c, tail)) & 0xFF)
    }
}

/// `v` by the matrix, its fourth 0 (+0x4b6e10); with its place, a point's
/// (+0x4b6d50).
fn by(m: &[f32; 12], v: [f32; 3], point: bool) -> [f32; 3] {
    std::array::from_fn(|c| {
        let s = d(m[c]) * d(v[0]) + d(m[3 + c]) * d(v[1]) + d(m[6 + c]) * d(v[2]);
        f(if point { s + d(m[9 + c]) } else { s })
    })
}

/// The farthest first (+0x4f38d0, +0x4f3930): the game's own heap, so
/// those as far as one another come in its order.
fn farthest_first(from: &[(f32, u32)]) -> Vec<(f32, u32)> {
    // From 1 on.
    let mut h = vec![(0.0, 0)];
    for &new in from {
        let mut i = h.len();
        h.push(new);
        while i > 1 && h[i >> 1].0 <= new.0 {
            h[i] = h[i >> 1];
            i >>= 1;
        }
        h[i] = new;
    }
    let mut out = Vec::with_capacity(from.len());
    while h.len() > 1 {
        out.push(h[1]);
        let last = h.pop().unwrap();
        let n = h.len() - 1;
        if n == 0 {
            break;
        }
        let mut i = 1;
        while i <= n >> 1 {
            let mut c = 2 * i;
            // (`n` itself is a child too: the game compares below it.)
            if c < n && h[c].0 <= h[c + 1].0 {
                c += 1;
            }
            if h[c].0 <= last.0 {
                break;
            }
            h[i] = h[c];
            i = c;
        }
        h[i] = last;
    }
    out
}

/// A particle as the game keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Particle {
    place: [f32; 3],
    segment: u32,
    goes: [f32; 3],
    age: f32,
}

impl Particle {
    fn at(p: u32) -> Particle {
        Particle { place: get(p), segment: rd(p + 0xC), goes: get(p + 0x10), age: f32::from_bits(rd(p + 0x1C)) }
    }

    /// `t` seconds on (+0x4f1e40); `None` dead by then. `ends`: when each
    /// segment but the last is over; `life`, `falls` the emitter's.
    fn on(mut self, t: f32, ends: [f32; 2], life: f32, falls: f32) -> Option<Particle> {
        self.age += t;
        while self.segment < 2 && ends[self.segment as usize] < self.age {
            self.segment += 1;
        }
        if self.age >= life || self.segment > 1 {
            return None;
        }
        for k in 0..3 {
            self.place[k] += self.goes[k] * t;
        }
        self.place[2] -= falls * t * t * 0.5;
        self.goes[2] -= falls * t;
        Some(self)
    }
}

/// Those alive now, each with its number.
fn alive(emitter: u32) -> impl Iterator<Item = (u32, Particle)> {
    let (numbers, n, all) = (rd(emitter + 0x80), rd(emitter + 0x88), rd(emitter + 0x70));
    (0..n).map(move |i| rd(numbers + 4 * i)).map(move |k| (k, Particle::at(all + 0x20 * k)))
}

/// What of an emitter its quads are made by, but its particles and matrix.
struct Look {
    emitter: u32,
    flags: u32,
    columns: u32,
    shift: u32,
    cell: [f32; 2],
    corners: [f32; 8],
    turns: f32,
    long: f32,
    segments: [Segment; 3],
}

impl Look {
    fn of(emitter: u32) -> Look {
        let float = |o: u32| f32::from_bits(rd(emitter + o));
        Look {
            emitter,
            flags: rd(emitter + 0x194),
            columns: rd(emitter + 0x188).wrapping_sub(1),
            shift: byte(emitter + 0xC) as u32 & 31,
            cell: [float(0x10), float(0x14)],
            corners: get(emitter + 0x18),
            turns: float(0x168),
            long: float(0xB0),
            segments: std::array::from_fn(|i| Segment::of(emitter + 0xB4 + 0x54 * i as u32)),
        }
    }
}

/// The emitter's vertices and indices, as the game writes them.
fn quads(look: &Look, particles: &[Particle], m: [f32; 12], vertices: &mut Vec<f32>, indices: &mut Vec<u16>) {
    let &Look { emitter, flags, columns, shift, cell: [wide, high], corners, turns, long, ref segments } = look;
    let order: Vec<u32> = if flags & 0x10 != 0 {
        let far: Vec<_> = particles.iter().zip(0..).map(|(p, i)| (by(&m, p.place, true)[2], i)).collect();
        farthest_first(&far).into_iter().map(|(_, i)| i).collect()
    } else {
        (0..particles.len() as u32).collect()
    };
    let cell = |c: u32| ((c & columns) as f32 * wide, ((c as i32) >> shift) as f32 * high);
    for i in order {
        let Particle { place, segment, goes, age } = particles[i as usize];
        let (place, segment) = (by(&m, place, true), segment as usize);
        let looks;
        let (colour, size, head, tail) = match segments.get(segment) {
            Some(s) => s.at(age),
            None => {
                looks = Segment::of(emitter + 0xB4 + 0x54 * segment as u32);
                looks.at(age)
            }
        };
        let colour = f32::from_bits(colour);
        let mut quad = |at: [[f32; 3]; 4], c: u32| {
            let first = (vertices.len() / VERTEX) as u16;
            let (u, v) = cell(c);
            for (i, [x, y, z]) in at.into_iter().enumerate() {
                vertices.extend([x, y, z, 0.0, 0.0, 1.0, colour, corners[2 * i] + u, corners[2 * i + 1] + v]);
            }
            indices.extend([0, 1, 2, 3, 2, 1].map(|i| first.wrapping_add(i)));
        };
        if flags & 4 != 0 {
            let at: [[f32; 3]; 4] = if turns != 0.0 {
                let angle = d(f(d(turns) * d(age)));
                let (sin, cos) = (d(f(angle.sin())), d(f(angle.cos())));
                CORNERS.map(|[x, y]| {
                    let (x, y) = (d(x * size), d(y * size));
                    [f(x * cos - y * sin + d(place[0])), f(y * cos + x * sin + d(place[1])), place[2]]
                })
            } else if flags & 0x400 != 0 {
                let mut along = by(&m, [goes[0], goes[1], 0.0], false);
                let mut across = by(&m, [goes[1], -goes[0], 0.0], false);
                let long = f(along.iter().fold(0.0, |s, &x| s + d(x) * d(x)));
                if long >= NEAR {
                    along = unit(along);
                    across = unit(across);
                }
                CORNERS.map(|[x, y]| std::array::from_fn(|i| y * along[i] * size + place[i] + x * across[i] * size))
            } else {
                CORNERS.map(|[x, y]| [f(d(x) * d(size) + d(place[0])), f(d(y) * d(size) + d(place[1])), place[2]])
            };
            quad(at, head);
        }
        if flags & 8 != 0 {
            let back = by(&m, goes.map(|x| -x), false).map(|x| x * long);
            let end: [f32; 3] = std::array::from_fn(|i| back[i] + place[i]);
            // At least 1 long (+0x4f1de0).
            let far = f(d(back[0]) * d(back[0]) + d(back[1]) * d(back[1])).max(1.0);
            let k = size / far.sqrt();
            let (x, y) = (k * back[0], k * back[1]);
            let side = |p: [f32; 3]| [[p[0] - y, p[1] + x, p[2]], [p[0] + y, p[1] - x, p[2]]];
            let ([a, b], [c, e]) = (side(place), side(end));
            quad([a, b, c, e], tail);
        }
    }
}

type Made = (Vec<f32>, Vec<u16>);

/// An emitter on its way, for the render thread (`d3d8::between`): what its
/// quads are made by, nothing of the game's memory.
pub struct Going {
    look: Look,
    was: Vec<Particle>,
    passed: f32,
    was_at: f64,
    is_at: f64,
    lasts: ([f32; 2], f32, f32),
    /// Its matrix with the camera's in it, when this was shown.
    m: [f32; 12],
    /// Its own that it goes with, then.
    with_it: Option<([f32; 12], std::sync::Arc<smooth::Going>)>,
}

impl Going {
    /// Its vertices when `shown` is: those that die by then are left out,
    /// none is born in a step.
    pub fn vertices(&self, shown: f64) -> Vec<f32> {
        let t = ((shown - self.was_at) / (self.is_at - self.was_at)).clamp(0.0, 1.0) as f32;
        let (ends, life, falls) = self.lasts;
        let on: Vec<_> = self.was.iter().filter_map(|p| p.on(self.passed * t, ends, life, falls)).collect();
        let m = match &self.with_it {
            Some((then, going)) => {
                let now = going.at(0, shown);
                if now == *then { self.m } else { inverse(then).map_or(self.m, |back| after(&now, &after(&back, &self.m))) }
            }
            None => self.m,
        };
        let (mut v, mut i) = (Vec::new(), Vec::new());
        quads(&self.look, &on, m, &mut v, &mut i);
        v
    }
}

/// `a`, then `b`.
pub fn after(a: &[f32; 12], b: &[f32; 12]) -> [f32; 12] {
    std::array::from_fn(|i| {
        let (r, c) = (i / 3 * 3, i % 3);
        a[r] * b[c] + a[r + 1] * b[3 + c] + a[r + 2] * b[6 + c] + if r == 9 { b[9 + c] } else { 0.0 }
    })
}

pub fn inverse(m: &[f32; 12]) -> Option<[f32; 12]> {
    let e = |r: usize, c: usize| m[3 * (r % 3) + c % 3];
    // (By the next two rows and columns round: the signs with it.)
    let minor = |r: usize, c: usize| e(r + 1, c + 1) * e(r + 2, c + 2) - e(r + 1, c + 2) * e(r + 2, c + 1);
    let whole = (0..3).map(|c| e(0, c) * minor(0, c)).sum::<f32>();
    if whole.abs() < 1e-12 {
        return None;
    }
    let mut out: [f32; 12] = std::array::from_fn(|i| if i < 9 { minor(i % 3, i / 3) / whole } else { 0.0 });
    for c in 0..3 {
        out[9 + c] = -(0..3).map(|r| m[9 + r] * out[3 * r + c]).sum::<f32>();
    }
    Some(out)
}

thread_local! {
    /// The emitter being drawn, for `Going`: what's there before its matrix
    /// is known.
    static GOES: RefCell<Option<Going>> = const { RefCell::new(None) };
    static MADE: RefCell<Made> = RefCell::default();
    /// The particles of the emitter being drawn, when they aren't those the
    /// game has.
    static AHEAD: RefCell<Option<std::rc::Rc<[Particle]>>> = const { RefCell::new(None) };
    /// Each emitter's last step.
    static STEPS: RefCell<HashMap<u32, Step>> = RefCell::default();
}

fn made(emitter: u32, matrix: u32, then: impl FnOnce(&Made)) {
    let mut m = MADE.take();
    m.0.clear();
    m.1.clear();
    match AHEAD.with_borrow(|a| a.clone()) {
        Some(ahead) => quads(&Look::of(emitter), &ahead, get(matrix), &mut m.0, &mut m.1),
        None => quads(&Look::of(emitter), &alive(emitter).map(|(_, p)| p).collect::<Vec<_>>(), get(matrix), &mut m.0, &mut m.1),
    }
    then(&m);
    MADE.set(m);
}

fn bytes<T: Copy>(v: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, size_of_val(v)) }
}

fn fill(c: &mut Call, _: u32) -> u64 {
    let emitter = c.ecx;
    made(emitter, c.arg(0), |(v, i)| unsafe {
        mem::write(rd(emitter + 0xA0), bytes(v));
        mem::write(rd(emitter + 0xA4), bytes(i));
    });
    if let Some(g) = GOES.take() {
        let m = get(c.arg(0));
        smooth::goes(rd(emitter + 0xA0), smooth::Flow::Quads(emitter, Arc::new(Going { m, ..g })));
    }
    0
}

/// An emitter's last step: its particles before it, how much time passed
/// for them, the game's time before and after.
struct Step {
    was: Vec<(u32, Particle)>,
    passed: f32,
    was_at: f64,
    is_at: f64,
    /// The frame it was in.
    frame: u64,
    /// Till then (the real time) it's one that goes by the real time.
    own: f64,
}

/// (the time passed): `Particles_Update`; the most it takes at once.
const UPDATE: (u32, [u8; 10]) = (0x6F4F_4020, [0xD9, 0xEE, 0x83, 0xEC, 0x0C, 0xD9, 0x44, 0x24, 0x10, 0x53]);
const MOST_PASSED: u32 = 0x6F95_52E0;
/// `Particles_Draw`.
const DRAW: (u32, [u8; 10]) = (0x6F4F_4630, [0x81, 0xEC, 0xC4, 0x00, 0x00, 0x00, 0x53, 0x8B, 0xD9, 0x83]);
/// (the time passed): a ribbon's edges put and aged (`Ribbon_Update`).
const EDGES: (u32, [u8; 10]) = (0x6F7E_60F0, [0x83, 0xEC, 0x20, 0x56, 0x8B, 0xF1, 0xE8, 0x05, 0xED, 0xED]);

/// (its matrix now): a ribbon's edge put there (`Ribbon_SetPlace`).
const RIBBON: (u32, [u8; 10]) = (0x6F7E_5960, [0x8B, 0x81, 0x50, 0x01, 0x00, 0x00, 0x83, 0xEC, 0x0C, 0xA8]);
const COUNT: u32 = 0x88;
const PLACED: u32 = 0x198;

fn stepped(c: &mut Call, original: u32) -> u64 {
    let (emitter, passed) = (c.ecx, f32::from_bits(c.arg(0)));
    if passed > 0.0
        && let Some(m) = smooth::moment()
    {
        STEPS.with_borrow_mut(|steps| {
            if steps.len() > 4096 {
                steps.retain(|_, s| m.step - s.is_at < 1.0 && s.is_at <= m.step);
            }
            let s = steps.entry(emitter).or_insert_with(|| Step { was: Vec::new(), passed, was_at: 0.0, is_at: 0.0, frame: 0, own: 0.0 });
            if s.is_at == m.step && s.frame != m.frame {
                // Again in a step: by the real time (the interface's).
                s.own = m.now + 1.0;
            } else if s.is_at == m.step {
                // Again in a frame: just made, run in. As it is till the next.
                s.was_at = s.is_at;
            } else {
                // (Not stepped for a while: out of sight.)
                s.was_at = if s.is_at < m.step && m.step - s.is_at < 0.1 { s.is_at } else { m.step - passed as f64 };
            }
            s.was.clear();
            s.was.extend(alive(emitter));
            s.passed = passed.min(f32::from_bits(rd(MOST_PASSED)));
            (s.is_at, s.frame) = (m.step, m.frame);
        });
    }
    let r = hook::call_fast(c.cpu, original, emitter, c.edx, &[passed.to_bits()]) as u64;
    if passed > 0.0 && smooth::logged() {
        compare(emitter);
    }
    r
}

/// Of an emitter (`WC3RUN_SMOOTH=log`): the particles a whole step on by
/// ours against those the game has now.
fn compare(emitter: u32) {
    static SEEN: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    STEPS.with_borrow(|steps| {
        let Some(s) = steps.get(&emitter) else { return };
        let (ends, life, falls) = lasts(emitter);
        let now: HashMap<u32, Particle> = alive(emitter).collect();
        for (k, was) in &s.was {
            let n = match (was.on(s.passed, ends, life, falls), now.get(k)) {
                (Some(ours), Some(game)) if ours.segment == game.segment && (ours.age - game.age).abs() < 1e-5 && (0..3).all(|k| (ours.place[k] - game.place[k]).abs() < 0.01) => 0,
                // (Its number may be a new one's already.)
                (None, game) if game.is_none_or(|g| g.age < was.age) => 1,
                _ => 2,
            };
            SEEN[n].fetch_add(1, Ordering::Relaxed);
        }
        let [on, dead, differ] = SEEN.each_ref().map(|n| n.load(Ordering::Relaxed));
        if on + dead + differ > 50_000 {
            log::info!("smooth: particles a step on: {on} as the game's, {dead} dead as in it, {differ} not the same");
            SEEN.iter().for_each(|n| n.store(0, Ordering::Relaxed));
        }
    });
}

/// When its particles' segments are over, when they die, how they fall.
fn lasts(emitter: u32) -> ([f32; 2], f32, f32) {
    let float = |o: u32| f32::from_bits(rd(emitter + o));
    ([float(0xE0), float(0x134)], float(0xAC), float(0x160))
}

/// The particles of an emitter as far on from before its last step as is
/// shown; `None`: as the game has them.
fn ahead(emitter: u32, m: &smooth::Moment) -> Option<Vec<Particle>> {
    STEPS.with_borrow(|steps| {
        let s = steps.get(&emitter).filter(|s| s.is_at == m.step && m.now > s.own && s.was_at < s.is_at)?;
        let t = ((m.shown - s.was_at) / (s.is_at - s.was_at)).clamp(0.0, 1.0) as f32;
        if t >= 1.0 {
            return None;
        }
        let (ends, life, falls) = lasts(emitter);
        let on = |p: &Particle| p.on(s.passed * t, ends, life, falls);
        // (All dead: the game's room for them may be gone.)
        let all = rd(emitter + 0x70);
        if smooth::logged()
            && all != 0
            && rd(emitter + 0x194) & 0x200 == 0
            && let Some((k, Some(p))) = s.was.first().map(|(k, p)| (k, on(p)))
        {
            smooth::note_particle((emitter, *k), get(all + 0x20 * k), p.place);
        }
        Some(s.was.iter().filter_map(|(_, p)| on(p)).collect())
    })
}

fn draw(c: &mut Call, original: u32) -> u64 {
    let emitter = c.ecx;
    let Some(m) = smooth::moment() else { return hook::call_fast(c.cpu, original, emitter, c.edx, &[]) as u64 };
    let count = rd(emitter + COUNT);
    let with_it = (rd(emitter + 0x194) & 0x200 != 0).then(|| get::<12>(emitter + PLACED));
    let put = |a: &[f32; 12]| unsafe { mem::write(emitter + PLACED, bytes(a)) };
    if let Some(at) = &with_it {
        put(&smooth::matrix(&m, false, emitter, *at));
    }
    let shown = ahead(emitter, &m);
    let none = shown.as_ref().is_some_and(|s| s.is_empty());
    if let Some(shown) = &shown {
        unsafe { mem::write_u32(emitter + COUNT, shown.len() as u32) };
    }
    AHEAD.set(shown.map(Into::into));
    if !none {
        if AHEAD.with_borrow(|a| a.is_some()) && crate::win::d3d8::between() {
            GOES.set(goes(emitter, with_it.is_some(), m.now));
        }
        hook::call_fast(c.cpu, original, emitter, c.edx, &[]);
    }
    AHEAD.set(None);
    GOES.set(None);
    unsafe { mem::write_u32(emitter + COUNT, count) };
    if let Some(at) = &with_it {
        put(at);
    }
    0
}

/// The emitter on its way, but its whole matrix (`fill` knows it).
fn goes(emitter: u32, with_it: bool, now: f64) -> Option<Going> {
    let look = Look::of(emitter);
    STEPS.with_borrow(|steps| {
        let s = steps.get(&emitter)?;
        let with_it = if with_it { smooth::flow_going(emitter, now).map(|g| (get(emitter + PLACED), g)) } else { None };
        let was = s.was.iter().map(|(_, p)| *p).collect();
        Some(Going { look, was, passed: s.passed, was_at: s.was_at, is_at: s.is_at, lasts: lasts(emitter), m: [0.0; 12], with_it })
    })
}

/// The matrix is the caller's own copy: changed where it is.
fn ribbon(c: &mut Call, original: u32) -> u64 {
    let (ribbon, at) = (c.ecx, c.arg(0));
    if let Some(m) = smooth::moment() {
        let shown = smooth::matrix(&m, true, ribbon, get(at));
        unsafe { mem::write(at, bytes(&shown)) };
        smooth::ribbon_goes(ribbon, &m, shown);
    }
    hook::call_fast(c.cpu, original, ribbon, c.edx, &[at]) as u64
}

fn ribbon_put(c: &mut Call, original: u32) -> u64 {
    let (ribbon, passed) = (c.ecx, c.arg(0));
    let ends = smooth::ribbon_ends(ribbon);
    let r = hook::call_fast(c.cpu, original, ribbon, c.edx, &[passed]) as u64;
    if smooth::ribbon_ends(ribbon) != ends {
        smooth::ribbon_put(ribbon);
    }
    r
}

/// Emitters made up, for the ways a replay hasn't (turning, segments gone
/// over many times; not sorted ones: the heap's room is the game's to give):
/// both on each; how many differ.
fn made_up(cpu: &mut dyn Cpu, original: u32) -> Option<u32> {
    const N: u32 = 8;
    let page = mem::map(0, 0x3000, false).ok()?;
    let (emitter, matrix, alive, all, out) = (page, page + 0x400, page + 0x500, page + 0x600, page + 0x1000);
    let mut seed = 0x9E37_79B9u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let wr = |a: u32, v: u32| unsafe { mem::write_u32(a, v) };
    let mut differ = 0;
    for i in 0..5000u32 {
        let mut real = |most: f32| ((next() as f64 / u32::MAX as f64 * 2.0 - 1.0) as f32 * most).to_bits();
        for k in 0..12 {
            wr(matrix + 4 * k, real(if k < 9 { 1.5 } else { 2000.0 }));
        }
        for k in 4..14 {
            wr(emitter + 4 * k, real(1.0));
        }
        wr(emitter + 0xB0, real(3.0));
        wr(emitter + 0x168, if i & 1 != 0 { real(8.0) } else { 0 });
        for g in 0..3 {
            let at = emitter + 0xB4 + 0x54 * g;
            for o in [0x20, 0x24, 0x28, 0x48] {
                wr(at + o, real(2.0));
            }
            wr(at + 0x50, if i & 2 != 0 { real(9.0) } else { 1f32.to_bits() });
        }
        for k in 0..N {
            for (o, most) in [(0, 500.0), (4, 500.0), (8, 500.0), (0x10, 300.0), (0x14, 300.0), (0x18, 300.0), (0x1C, 4.0)] {
                wr(all + 0x20 * k + o, real(most));
            }
        }
        for g in 0..3 {
            let at = emitter + 0xB4 + 0x54 * g;
            for o in [0, 4, 8, 12] {
                wr(at + o, (next() as i32 % 256) as u32);
            }
            wr(at + 0x30, next());
            for o in [0x10, 0x14, 0x18, 0x1C] {
                wr(at + o, next() % 32);
            }
        }
        for k in 0..N {
            wr(all + 0x20 * k + 0xC, next() % 3);
            wr(alive + 4 * k, N - 1 - k);
        }
        let columns = next() % 4;
        let flags = [4, 8, 12, 0x404, 0x40C][(i >> 2) as usize % 5];
        for (o, v) in [(0xC, columns), (0x188, 1 << columns), (0x70, all), (0x80, alive), (0x88, N), (0xA0, out), (0xA4, out + 0x1000), (0x194, flags)] {
            wr(emitter + o, v);
        }
        let quads = (flags >> 2 & 1) + (flags >> 3 & 1);
        hook::call_fast(cpu, original, emitter, 0, &[matrix, 4 * quads, 6 * quads]);
        made(emitter, matrix, |(v, i)| {
            let same = |b: &[u8], at: u32| unsafe { mem::slice(at, b.len() as u32) == b };
            if !same(bytes(v), out) || !same(bytes(i), out + 0x1000) {
                differ += 1;
            }
        });
    }
    mem::unmap(page);
    Some(differ)
}

fn checked(c: &mut Call, original: u32) -> u64 {
    static MADE_UP: std::sync::Once = std::sync::Once::new();
    MADE_UP.call_once(|| log::info!("particles: 5000 emitters made up, differ: {:?}", made_up(c.cpu, original)));
    static SEEN: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    /// How many particles of each way.
    static WAYS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
    let (emitter, args) = (c.ecx, [c.arg(0), c.arg(1), c.arg(2)]);
    let got = hook::call_fast(c.cpu, original, emitter, c.edx, &args) as u64;
    let (flags, n) = (rd(emitter + 0x194), rd(emitter + 0x88) as u64);
    let turns = f32::from_bits(rd(emitter + 0x168)) != 0.0;
    for (way, is) in [flags & 4 != 0, flags & 8 != 0, flags & 0x10 != 0, flags & 0x400 != 0, turns].into_iter().enumerate() {
        WAYS[way].fetch_add(if is { n } else { 0 }, Ordering::Relaxed);
    }
    made(emitter, args[0], |(v, i)| {
        let (tv, ti) = unsafe { (mem::slice(rd(emitter + 0xA0), 4 * v.len() as u32), mem::slice(rd(emitter + 0xA4), 2 * i.len() as u32)) };
        let word = |b: &[u8], k: usize| u32::from_le_bytes(b[4 * k..4 * k + 4].try_into().unwrap());
        let other = (0..v.len()).find(|&k| v[k].to_bits() != word(tv, k));
        if (other.is_some() || bytes(i) != ti) && SEEN[1].fetch_add(1, Ordering::Relaxed) < 30 {
            let k = other.unwrap_or(0);
            log::warn!("particles: flags {flags:#x}, turns {turns}, {n} of them: vertex {} word {}: ours {}, the game's {}; indices the same: {}", k / VERTEX, k % VERTEX, v[k], f32::from_bits(word(tv, k)), bytes(i) == ti);
        }
    });
    let all = SEEN[2].fetch_add(n, Ordering::Relaxed) + n;
    if SEEN[0].fetch_add(1, Ordering::Relaxed) % 20_000 == 19_999 {
        log::info!("particles: {all} checked (heads, tails, sorted, along, turning: {:?}), {} fills differ", WAYS.each_ref().map(|w| w.load(Ordering::Relaxed)), SEEN[1].load(Ordering::Relaxed));
    }
    got
}

/// `WC3RUN_PARTICLES=0`: the game's own; `=check`: both, what differs
/// logged.
pub fn install(cpu: &mut dyn Cpu) {
    match std::env::var("WC3RUN_PARTICLES").unwrap_or_default().as_str() {
        "0" => {}
        "check" => super::put_in(cpu, FILL, &FILL_STARTS, 12, checked),
        _ => {
            super::put_in(cpu, FILL, &FILL_STARTS, 12, fill);
            if smooth::on() {
                super::put_in(cpu, UPDATE.0, &UPDATE.1, 4, stepped);
                super::put_in(cpu, DRAW.0, &DRAW.1, 0, draw);
                super::put_in(cpu, RIBBON.0, &RIBBON.1, 4, ribbon);
                if crate::win::d3d8::between() {
                    super::put_in(cpu, EDGES.0, &EDGES.1, 4, ribbon_put);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_step_on_is_the_games() {
        let p = Particle { place: [1.0, 2.0, 3.0], segment: 0, goes: [10.0, 0.0, 40.0], age: 0.1 };
        let on = |t| p.on(t, [0.12, 0.5], 1.0, 100.0);
        let whole = on(0.025).unwrap();
        assert_eq!((whole.segment, whole.goes[2]), (1, 37.5));
        assert!((whole.place[2] - (3.0 + 1.0 - 0.03125)).abs() < 1e-6);
        // Half and half: the same place.
        let half = on(0.0125).unwrap().on(0.0125, [0.12, 0.5], 1.0, 100.0).unwrap();
        assert!((half.place[2] - whole.place[2]).abs() < 1e-5 && (half.place[0] - whole.place[0]).abs() < 1e-5);
        assert_eq!(on(0.95), None);
        assert_eq!(on(0.45), None);
    }
}
