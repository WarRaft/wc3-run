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

use super::bones::{byte, d, f, get, rd, unit};
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use std::cell::RefCell;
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

/// The emitter's vertices and indices, as the game writes them.
fn quads(emitter: u32, matrix: u32, vertices: &mut Vec<f32>, indices: &mut Vec<u16>) {
    let m: [f32; 12] = get(matrix);
    let float = |o: u32| f32::from_bits(rd(emitter + o));
    let (alive, n, all) = (rd(emitter + 0x80), rd(emitter + 0x88), rd(emitter + 0x70));
    let flags = rd(emitter + 0x194);
    let (columns, shift) = (rd(emitter + 0x188).wrapping_sub(1), byte(emitter + 0xC) & 31);
    let (wide, high) = (float(0x10), float(0x14));
    let corners: [f32; 8] = get(emitter + 0x18);
    let (turns, long) = (float(0x168), float(0xB0));
    let segments: [Segment; 3] = std::array::from_fn(|i| Segment::of(emitter + 0xB4 + 0x54 * i as u32));
    let particles = (0..n).map(|i| all + 0x20 * rd(alive + 4 * i));
    let order: Vec<u32> = if flags & 0x10 != 0 {
        let far: Vec<_> = particles.map(|p| (by(&m, get(p), true)[2], p)).collect();
        farthest_first(&far).into_iter().map(|(_, p)| p).collect()
    } else {
        particles.collect()
    };
    let cell = |c: u32| ((c & columns) as f32 * wide, ((c as i32) >> shift) as f32 * high);
    for p in order {
        let (place, goes, age) = (by(&m, get(p), true), get::<3>(p + 0x10), f32::from_bits(rd(p + 0x1C)));
        let segment = rd(p + 0xC) as usize;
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

thread_local! {
    static MADE: RefCell<Made> = RefCell::default();
}

fn made(emitter: u32, matrix: u32, then: impl FnOnce(&Made)) {
    let mut m = MADE.take();
    m.0.clear();
    m.1.clear();
    quads(emitter, matrix, &mut m.0, &mut m.1);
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
    0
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
        _ => super::put_in(cpu, FILL, &FILL_STARTS, 12, fill),
    }
}
