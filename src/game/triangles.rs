//! A segment and a model's triangles: Game.dll 1.26a +0x50b790
//! (`Model_TrianglesMeet`), asked for heights over platforms (`platforms`)
//! and for what's under the cursor. A piece's vertices are moved by their
//! bones, then each triangle tried (+0x7b86c0, +0x7b75a0: Moller and
//! Trumbore's way). The heights are the game's state: every number is
//! rounded where the game stores it (53 bits between), in its order.
//!
//! `WC3RUN_TRIANGLES=0`: the game's; `=check`: both, compared.

use super::bones::{byte, d, f, get, rd, unit};
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use std::cell::RefCell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// ECX the instance, EDX the first end; the second, where how far goes,
/// with what's attached, unselectable pieces too; pops 16. 1: met.
const MEET: u32 = 0x6F50_B790;
const MEET_STARTS: [u8; 7] = [0x83, 0xEC, 0x34, 0x8B, 0x44, 0x24, 0x38];
/// The scene's matrices (0x30 bytes each).
const MATRICES: u32 = 0x6FAC_BC68;

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| f(d(a[i]) - d(b[i])))
}

/// The cross product's three, rounded.
fn cross(a: V3, b: V3) -> V3 {
    let m = |i: usize, j: usize| d(a[i]) * d(b[j]);
    [f(m(1, 2) - m(2, 1)), f(m(2, 0) - m(0, 2)), f(m(0, 1) - m(1, 0))]
}

fn dot(a: V3, b: V3) -> f32 {
    f(d(a[0]) * d(b[0]) + d(a[1]) * d(b[1]) + d(a[2]) * d(b[2]))
}

/// How far along the ray `o`, `way` a triangle is met, behind too
/// (+0x7b75a0).
fn triangle(o: V3, way: V3, p: [V3; 3]) -> Option<f32> {
    let (e1, e2) = (sub(p[1], p[0]), sub(p[2], p[0]));
    let h = cross(way, e2);
    let det = dot(h, e1);
    if det.abs() < f32::EPSILON * 2.0 {
        return None;
    }
    let over = f(1.0 / d(det));
    let s = sub(o, p[0]);
    let q = cross(s, e1);
    let u = f(d(dot(s, h)) * d(over));
    let v = f(d(dot(way, q)) * d(over));
    let within = u >= 0.0 && u <= 1.0 && v >= 0.0 && v <= 1.0 && d(u) + d(v) <= 1.0;
    within.then(|| f(d(over) * d(dot(q, e2))))
}

/// A place moved by a matrix (+0x4b6d50).
fn moved(m: &[f32; 12], v: V3) -> V3 {
    std::array::from_fn(|c| f(d(m[c]) * d(v[0]) + d(m[3 + c]) * d(v[1]) + d(m[6 + c]) * d(v[2]) + d(m[9 + c])))
}

/// How far the nearest of a model's triangles is (none within the range of
/// a float: that, as the game).
fn nearest(instance: u32, from: V3, way: V3, attached: bool, all: bool, places: &mut Vec<V3>) -> Option<f32> {
    let (mut best, mut found) = (f32::MAX, false);
    for i in 0..rd(instance + 0xC) {
        let piece = rd(rd(instance + 0x10) + 4 * i);
        let set = rd(piece + 0xC);
        // Hidden; of alpha 0; not to be picked.
        if rd(piece + 0x10) != 0 || byte(rd(instance + 0x20) + 16 * rd(set + 0x11C) + 3) == 0 || !all && byte(set + 0x124) & 4 != 0 {
            continue;
        }
        let (runs, mut indices) = (rd(set + 0xCC), rd(set + 0xE0));
        places.clear();
        for k in 0..rd(set + 0xC8) {
            let [kind, n] = [rd(runs + 8 * k), rd(runs + 8 * k + 4)];
            if (3..=5).contains(&(kind as i32)) {
                if places.is_empty() {
                    move_all(piece, set, places);
                }
                let number = |i: u32| u16::from_le_bytes([byte(indices + 2 * i), byte(indices + 2 * i + 1)]) as usize;
                let mut met: Option<f32> = None;
                let mut meet = |t: [u32; 3]| {
                    if let Some(t) = triangle(from, way, t.map(|i| places[number(i)]))
                        && t < met.unwrap_or(f32::INFINITY)
                    {
                        met = Some(t);
                    }
                };
                match kind {
                    3 => (0..n.div_ceil(3)).for_each(|i| meet([3 * i, 3 * i + 1, 3 * i + 2])),
                    4 => (2..n).for_each(|i| meet([i - 2, i - 1, i])),
                    _ => (2..n).for_each(|i| meet([0, i - 1, i])),
                }
                if let Some(t) = met {
                    found = true;
                    if t < best {
                        best = t;
                    }
                }
            }
            indices += 2 * n;
        }
    }
    if attached && byte(instance + 0x94) & 0x10 != 0 {
        for i in 0..rd(instance + 0xC4) {
            let mut node = rd(rd(instance + 0xC8) + 12 * i + 8);
            while node as i32 > 0 {
                if let Some(t) = nearest(rd(node + 8), from, way, true, all, places) {
                    found = true;
                    if t < best {
                        best = t;
                    }
                }
                node = rd(node + 4);
            }
        }
    }
    found.then_some(best)
}

/// A piece's vertices where its bones have them.
fn move_all(piece: u32, set: u32, places: &mut Vec<V3>) {
    let first = rd(piece + 8);
    // None (-1): where they are.
    let at = |k: u32| if first == u32::MAX { [1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.] } else { get::<12>(rd(MATRICES) + 0x30 * (first + k)) };
    let (n, vertices, bones, step) = (rd(set + 0xC), rd(set + 0x10), rd(set + 0x4C), (rd(set + 0x104) == 1) as u32);
    // The last bone's kept: most vertices share it with the one before.
    let (mut last, mut m) = (0, at(0));
    for i in 0..n {
        let k = if bones == 0 { 0 } else { byte(bones + step * i) as u32 };
        if k != last {
            (last, m) = (k, at(k));
        }
        places.push(moved(&m, get(vertices + 12 * i)));
    }
}

thread_local! {
    static PLACES: RefCell<Vec<V3>> = const { RefCell::new(Vec::new()) };
}

fn ours(instance: u32, from: u32, to: u32, attached: bool, all: bool) -> Option<f32> {
    let (a, b): (V3, V3) = (get(from), get(to));
    PLACES.with_borrow_mut(|p| nearest(instance, a, unit(sub(b, a)), attached, all, p))
}

#[derive(PartialEq, Clone, Copy)]
enum How {
    Theirs,
    Check,
    Ours,
}

fn how() -> How {
    static HOW: OnceLock<How> = OnceLock::new();
    *HOW.get_or_init(|| match std::env::var("WC3RUN_TRIANGLES").unwrap_or_default().as_str() {
        "0" => How::Theirs,
        "check" => How::Check,
        _ => How::Ours,
    })
}

/// A model's own triangles, those to be picked (`platforms`); `part`:
/// where the game's code has a word to write.
pub fn met(cpu: &mut dyn Cpu, instance: u32, from: u32, to: u32, part: u32) -> Option<f32> {
    if how() == How::Ours {
        return ours(instance, from, to, false, false);
    }
    (hook::call_fast(cpu, MEET, instance, from, &[to, part, 0, 0]) != 0).then(|| f32::from_bits(rd(part)))
}

fn replaced(c: &mut Call, _: u32) -> u64 {
    let t = ours(c.ecx, c.edx, c.arg(0), c.arg(2) != 0, c.arg(3) != 0);
    unsafe { mem::write_u32(c.arg(1), t.unwrap_or(f32::INFINITY).to_bits()) };
    t.is_some() as u64
}

fn checked(c: &mut Call, original: u32) -> u64 {
    static SEEN: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    let args = [c.arg(0), c.arg(1), c.arg(2), c.arg(3)];
    // As the cursor asks too (what's attached, all the pieces), then as
    // asked: its answer stays.
    let mut got = 0;
    for [attached, all] in [[1, 1], [args[2], args[3]]] {
        let t = ours(c.ecx, c.edx, args[0], attached != 0, all != 0);
        got = hook::call_fast(c.cpu, original, c.ecx, c.edx, &[args[0], args[1], attached, all]) as u64;
        let theirs = (got != 0).then(|| rd(args[1]));
        if theirs != t.map(f32::to_bits) {
            let k = SEEN[1].fetch_add(1, Ordering::Relaxed);
            if k < 20 {
                log::warn!("triangles: ours {t:?}, the game's {:?}", theirs.map(f32::from_bits));
            }
        }
        SEEN[2].fetch_add((got != 0) as u64, Ordering::Relaxed);
        let n = SEEN[0].fetch_add(1, Ordering::Relaxed) + 1;
        if n % 10_000 == 0 {
            log::info!("triangles: {n} models checked, {} met, {} differ", SEEN[2].load(Ordering::Relaxed), SEEN[1].load(Ordering::Relaxed));
        }
    }
    got
}

/// `WC3RUN_TRIANGLES=0`: the game's own; `=check`: both, what differs
/// logged.
pub fn install(cpu: &mut dyn Cpu) {
    match how() {
        How::Theirs => {}
        How::Check => super::put_in(cpu, MEET, &MEET_STARTS, 16, checked),
        How::Ours => super::put_in(cpu, MEET, &MEET_STARTS, 16, replaced),
    }
}
