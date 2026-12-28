//! The terrain's normals smoothed over its pieces' seams as a map loads.
//!
//! Game.dll's (`Normals_Compute`, +0x75c550, stdcall: a piece, one beside
//! it, a scratch list; pops 0xc): for each vertex of the piece (its lists
//! from +0x1c on: the next at +4, how many at +0x40, the places at +0x44,
//! the normals at +0x54) the vertices of both pieces within 2 of it, found
//! by comparing it with every one, all get their normals' sum made 1 long.
//! In the order of the vertices: a later sum has the earlier ones' results.
//!
//! Ours: the vertices sorted into cells first, each compared with those in
//! the cells about it, in the same order; the arithmetic the game's (x87's
//! at 53 bits, each result kept as a `f32`). The scratch list isn't used
//! (the caller only frees it).
//!
//! `WC3RUN_NORMALS=0`: the game's; `=check`: both, compared to the bit.

use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use std::collections::HashMap;

/// The square of how near is the same place.
const NEAR: f32 = 4.0;
/// A cell's side, and how far to look (more than `NEAR`'s root).
const CELL: f32 = 32.0;
const REACH: f32 = 2.5;

fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

fn vec3(a: u32) -> [f32; 3] {
    [0, 4, 8].map(|o| f32::from_bits(rd(a + o)))
}

/// A piece's vertices: where each one's normal is, and its place.
fn vertices(piece: u32, out: &mut Vec<(u32, [f32; 3])>) {
    let mut list = rd(piece + 0x1C) as i32;
    while list > 0 {
        let at = list as u32;
        let (places, normals) = (rd(at + 0x44), rd(at + 0x54));
        out.extend((0..rd(at + 0x40)).map(|i| (normals + 12 * i, vec3(places + 12 * i))));
        list = rd(at + 4) as i32;
    }
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    let [x, y, z] = [0, 1, 2].map(|i| (a[i] as f64 - b[i] as f64) as f32 as f64);
    (x * x + y * y + z * z) as f32 <= NEAR
}

/// False: a place that isn't a number, the original's.
fn compute(piece: u32, beside: u32) -> bool {
    let mut all = Vec::new();
    vertices(piece, &mut all);
    let own = all.len();
    vertices(beside, &mut all);
    if all.iter().any(|v| v.1.iter().any(|c| !c.is_finite() || c.abs() > 1e7)) {
        return false;
    }
    let cell = |c: f32| (c / CELL).floor() as i32;
    // By x and y (heights are few to a place).
    let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    for (i, (_, p)) in all.iter().enumerate() {
        cells.entry((cell(p[0]), cell(p[1]))).or_default().push(i as u32);
    }
    let mut same: Vec<u32> = Vec::new();
    for i in 0..own {
        let p = all[i].1;
        same.clear();
        for x in cell(p[0] - REACH)..=cell(p[0] + REACH) {
            for y in cell(p[1] - REACH)..=cell(p[1] + REACH) {
                let Some(c) = cells.get(&(x, y)) else { continue };
                same.extend(c.iter().filter(|&&j| j as usize != i && near(p, all[j as usize].1)));
            }
        }
        if same.is_empty() {
            continue;
        }
        same.sort_unstable();
        let mut sum = [0f32; 3];
        for &j in std::iter::once(&(i as u32)).chain(&same) {
            let n = vec3(all[j as usize].0);
            sum = [0, 1, 2].map(|k| (n[k] as f64 + sum[k] as f64) as f32);
        }
        let [x, y, z] = sum.map(|c| c as f64);
        let length = ((x * x + y * y + z * z) as f32 as f64).sqrt() as f32;
        let by = (1.0 / length as f64) as f32 as f64;
        let n = [x, y, z].map(|c| {
            let c = (by * c) as f32;
            if c.is_nan() { 0xFFC0_0000 } else { c.to_bits() }
        });
        for &j in std::iter::once(&(i as u32)).chain(&same) {
            for (k, v) in n.into_iter().enumerate() {
                unsafe { mem::write_u32(all[j as usize].0 + 4 * k as u32, v) };
            }
        }
    }
    true
}

fn compute_h(c: &mut Call) -> u64 {
    static HOW: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let how = HOW.get_or_init(|| std::env::var("WC3RUN_NORMALS").unwrap_or_default());
    let args = [c.arg(0), c.arg(1), c.arg(2)];
    let original = |c: &mut Call| hook::call_fast(c.cpu, super::original_of(COMPUTE.name).expect("the original's way"), c.ecx, c.edx, &args) as u64;
    if how == "0" {
        return original(c);
    }
    if how == "check" {
        return match compared(args[0], args[1], |()| original(c)) {
            Ok(_) => 0,
            Err(e) => {
                log::error!("normals: {e}");
                0
            }
        };
    }
    if compute(args[0], args[1]) { 0 } else { original(c) }
}

/// Ours, then the original on what was there: how many normals are the same.
fn compared(piece: u32, beside: u32, original: impl FnOnce(()) -> u64) -> Result<usize, String> {
    let mut all = Vec::new();
    vertices(piece, &mut all);
    vertices(beside, &mut all);
    let read = || all.iter().map(|v| [0, 4, 8].map(|o| rd(v.0 + o))).collect::<Vec<_>>();
    let before = read();
    let done = compute(piece, beside);
    let ours = read();
    for (v, n) in all.iter().zip(&before) {
        for (k, x) in n.iter().enumerate() {
            unsafe { mem::write_u32(v.0 + 4 * k as u32, *x) };
        }
    }
    original(());
    let theirs = read();
    let differ = ours.iter().zip(&theirs).filter(|(a, b)| a != b).count();
    if done && differ != 0 {
        let i = ours.iter().zip(&theirs).position(|(a, b)| a != b).unwrap();
        return Err(format!("{differ} of {} differ; the first, {i}: the original {:x?}, ours {:x?}", all.len(), theirs[i], ours[i]));
    }
    log::debug!("normals: {} the same, {} changed", all.len(), before.iter().zip(&ours).filter(|(a, b)| a != b).count());
    Ok(all.len())
}

/// Two pieces of two lists each: seams of vertices at one place, within 2,
/// at 2 exactly and just past it, across cells' sides, normals of every
/// length, 0 among them.
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let page = mem::map(0, 0x20000, false).map_err(|e| e.to_string())?;
    let w = |a: u32, v: u32| unsafe { mem::write_u32(a, v) };
    let original = super::original_of(COMPUTE.name).unwrap_or(COMPUTE.at);
    let mut seed = 7u32;
    let mut random = |n: u32| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 16) % n
    };
    let mut r = Ok(0);
    for round in 0..6u32 {
        let (pieces, lists, scratch) = (page, page + 0x100, page + 0x800);
        for p in 0..2u32 {
            w(pieces + 0x40 * p + 0x1C, lists + 0x100 * p);
            for l in 0..2u32 {
                let list = lists + 0x100 * p + 0x80 * l;
                let n = 60 + random(40);
                let (places, normals) = (page + 0x1000 + 0x4000 * (2 * p + l), page + 0x3000 + 0x4000 * (2 * p + l));
                w(list + 4, if l == 0 { list + 0x80 } else { !0 });
                w(list + 0x40, n);
                w(list + 0x44, places);
                w(list + 0x54, normals);
                for i in 0..n {
                    // Near a point of a grid that has cells' sides on it.
                    let off = [0.0, 0.0, 0.5, -1.0, 2.0, -2.0, 1.999, 2.001, -1.2];
                    for k in 0..3 {
                        let at = random(4) as f32 * [32.0, 32.0, 8.0][k as usize] - 64.0 * (round % 3) as f32;
                        w(places + 12 * i + 4 * k, (at + off[random(off.len() as u32) as usize]).to_bits());
                        let n = if i % 9 == 0 { 0.0 } else { random(2001) as f32 / 1000.0 - 1.0 };
                        w(normals + 12 * i + 4 * k, n.to_bits());
                    }
                }
            }
        }
        for (i, v) in [0, 0, 0, 0x40].into_iter().enumerate() {
            w(scratch + 4 * i as u32, v);
        }
        let args = [pieces, pieces + 0x40, scratch];
        r = r.and_then(|n| compared(args[0], args[1], |()| hook::call_fast(cpu, original, 0, 0, &args) as u64).map(|k| n + k));
    }
    mem::unmap(page);
    r
}

pub const COMPUTE: Replacement = Replacement {
    eax: false,
    name: "Normals_Compute",
    at: 0x6F75_C550,
    starts: &[0x83, 0xEC, 0x3C, 0x8B, 0x44, 0x24, 0x40, 0x8B, 0x40, 0x1C],
    pop: 12,
    handler: compute_h,
    check: Some(check),
};
