//! The lights near a thing: Game.dll 1.26a +0x7b5f20 (`Lights_Near`),
//! asked for each piece of the ground and each model drawn. The strongest
//! at the middle of its cell (1024 a side; at the height of the first thing
//! there), found once a frame a cell and kept with it; the device told
//! when the cell is another than the last. With a dungeon's hundreds of
//! lamps finding them is 3% of a frame, in x87 code; ours is the same
//! choice in the same order. The cells' table and lists stay the game's.
//!
//! A light: whether it's on (+0), a point's (+4; 0 the sun's: always
//! before them), its place (+8), its ambient and own strength (+0x1c,
//! +0x20), how strong it is where asked (+0x28).
//!
//! `WC3RUN_NEAR=0`: the game's; `=check`: both, compared.

use super::bones::{d, f, get, rd};
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering};

/// ECX the most wanted; the place; pops 12.
const NEAR: u32 = 0x6F7B_5F20;
const NEAR_STARTS: [u8; 10] = [0x83, 0xEC, 0x24, 0x83, 0x3D, 0x58, 0xBF, 0xAD, 0x6F, 0x00];
/// The lights: how many, their pointers.
const COUNT: u32 = 0x6FAD_BF58;
const LIST: u32 = 0x6FAD_BF5C;
/// The most a thing has (the option "Lights"); half a cell.
const MOST: u32 = 0x6FAA_C960;
const HALF: u32 = 0x6FAA_C968;
/// The frame, the cell set last, 1: its lights were found anew.
const FRAME: u32 = 0x6FAD_BF4C;
const SET: u32 = 0x6FAD_BF50;
const ANEW: u32 = 0x6FAA_C95C;
/// The cells by their number's hash; a new one (`thiscall`; the hash, 0,
/// 0).
const CELLS: u32 = 0x6FAD_BF94;
const NEW_CELL: u32 = 0x6F7B_5E50;
/// The lights' falloff (ECX, EDX where its two go).
const FADE: u32 = 0x6F52_60B0;
/// A cell's list: its room's step (`thiscall`; how many), made that long.
const STEP: u32 = 0x6F7B_4500;
const GROW: u32 = 0x6F50_2EE0;
/// The device's light set, put out (`fastcall`: which, the light).
const LIGHT: u32 = 0x6F52_6030;
const NO_LIGHT: u32 = 0x6F52_6060;

#[inline]
fn wr(a: u32, v: u32) {
    unsafe { mem::write_u32(a, v) }
}

/// A light's rank: a point's or not, how strong, where it is.
#[derive(Clone, Copy)]
struct Rank {
    point: u32,
    strong: f32,
    light: u32,
}

/// Whether `b` may be before `a` (the game's comparison: the sun's before
/// the points', then the stronger).
fn after(a: &Rank, b: &Rank) -> bool {
    if a.point == b.point { a.strong <= b.strong } else { b.point == 0 }
}

/// A place's cell: its middle, and its number.
fn cell(x: f32, y: f32) -> ([f32; 2], u32) {
    let at = [x, y].map(|v| f((d(f32::from_bits(rd(HALF))) + d(v)) / 1024.0).floor() as i64 as i32);
    (at.map(|v| f(v as f64 * 1024.0)), (at[1] as u32) << 16 | at[0] as u32 & 0xFFFF)
}

/// The cell's in the game's table (+0x7b55b0).
fn known(number: u32) -> Option<u32> {
    let hash = number % 0x1FFF;
    let mask = rd(CELLS + 0x24);
    if mask == u32::MAX {
        return None;
    }
    let row = rd(CELLS + 0x1C) + 12 * (mask & hash);
    let mut at = rd(row + 8);
    while at as i32 > 0 {
        if rd(at) == hash && rd(at + 0x14) == number {
            return Some(at);
        }
        at = rd(at + rd(row) + 4);
    }
    None
}

/// The falloff's two (by the distance, by its square).
fn fade(cpu: &mut dyn Cpu) -> [f32; 2] {
    thread_local! {
        static AT: Cell<u32> = const { Cell::new(0) };
    }
    if AT.get() == 0 {
        AT.set(mem::map(0, 0x1000, false).expect("a page"));
    }
    hook::call_fast(cpu, FADE, AT.get(), AT.get() + 4, &[]);
    get(AT.get())
}

/// How strong each light is there, and a heap of them, the first at 1 (the
/// game's own, +0x7b4d30: those as strong as one another in its order).
fn heap(at: [f32; 3], fade: [f32; 2], h: &mut Vec<Rank>) {
    h.clear();
    h.push(Rank { point: 0, strong: 0.0, light: 0 });
    let list = rd(LIST);
    for i in 0..rd(COUNT) {
        let light = rd(list + 4 * i);
        let [on, point] = get::<2>(light).map(f32::to_bits);
        if on == 0 {
            continue;
        }
        let [ambient, own] = get::<2>(light + 0x1C);
        let strong = if point == 0 {
            f(d(own) + d(ambient))
        } else {
            let place: [f32; 3] = get(light + 8);
            // Never put anywhere.
            if place == [0.0, 0.0, 1.0] {
                continue;
            }
            let [x, y, z] = std::array::from_fn(|k| d(at[k] - place[k]));
            let far = d(f(x * x + y * y + z * z).sqrt());
            let less = f(far * d(fade[0]) + 1.0 + far * far * d(fade[1]));
            f(d(own) / d(less) + d(ambient))
        };
        let new = Rank { point, strong, light };
        let mut k = h.len();
        h.push(new);
        while k > 1 && after(&h[k >> 1], &new) {
            h[k] = h[k >> 1];
            k >>= 1;
        }
        h[k] = new;
    }
}

/// The heap's first, taken out (+0x7b4db0).
fn first(h: &mut Vec<Rank>) -> u32 {
    let first = h[1].light;
    let last = h.pop().unwrap();
    let n = h.len() - 1;
    if n > 0 {
        let mut i = 1;
        while i <= n >> 1 {
            let mut c = 2 * i;
            if c < n && after(&h[c], &h[c + 1]) {
                c += 1;
            }
            if after(&h[c], &last) {
                break;
            }
            h[i] = h[c];
            i = c;
        }
        h[i] = last;
    }
    first
}

thread_local! {
    static HEAP: RefCell<Vec<Rank>> = const { RefCell::new(Vec::new()) };
}

fn near(c: &mut Call, _: u32) -> u64 {
    if rd(COUNT) == 0 {
        return 0;
    }
    let ([x, y], number) = cell(f32::from_bits(c.arg(0)), f32::from_bits(c.arg(1)));
    let hash = number % 0x1FFF;
    let at = known(number).unwrap_or_else(|| {
        let at = hook::call_fast(c.cpu, NEW_CELL, CELLS, 0, &[hash, 0, 0]);
        wr(at, hash);
        wr(at + 0x14, number);
        at
    });
    let mut anew = unsafe { mem::slice(ANEW, 1) }[0] != 0;
    if rd(at + 0x28) != rd(FRAME) {
        wr(at + 0x28, rd(FRAME));
        let fade = fade(c.cpu);
        let mut h = HEAP.take();
        heap([x, y, f32::from_bits(c.arg(2))], fade, &mut h);
        for r in &h[1..] {
            wr(r.light + 0x28, r.strong.to_bits());
        }
        let n = c.ecx.min(rd(MOST)).min(h.len() as u32 - 1);
        // The cell's list: +0 its room, +4 how many, +8 them, +0xc the
        // room's step.
        let list = at + 0x18;
        if n > rd(list + 4) && n > rd(list) {
            let step = match rd(list + 12) {
                0 => hook::call_fast(c.cpu, STEP, list, 0, &[n]),
                s => s,
            };
            hook::call_fast(c.cpu, GROW, list, 0, &[n.next_multiple_of(step)]);
        }
        wr(list + 4, n);
        let to = rd(list + 8);
        for i in 0..n {
            wr(to + 4 * i, first(&mut h));
        }
        HEAP.set(h);
        anew = true;
    }
    if anew || rd(SET) != hash {
        let n = rd(at + 0x1C);
        for i in 0..n {
            hook::call_fast(c.cpu, LIGHT, i, rd(rd(at + 0x20) + 4 * i), &[]);
        }
        for i in n..8 {
            hook::call_fast(c.cpu, NO_LIGHT, i, 0, &[]);
        }
        unsafe { mem::write(ANEW, &[0]) };
        wr(SET, hash);
    }
    0
}

fn checked(c: &mut Call, original: u32) -> u64 {
    static SEEN: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    let args = [c.arg(0), c.arg(1), c.arg(2)];
    if rd(COUNT) == 0 {
        return hook::call_fast(c.cpu, original, c.ecx, c.edx, &args) as u64;
    }
    let ([x, y], number) = cell(f32::from_bits(args[0]), f32::from_bits(args[1]));
    let fresh = known(number).is_none_or(|at| rd(at + 0x28) != rd(FRAME));
    let mut h = HEAP.take();
    let mut ranks = Vec::new();
    let mut ours = Vec::new();
    if fresh {
        let fade = fade(c.cpu);
        heap([x, y, f32::from_bits(args[2])], fade, &mut h);
        ranks = h[1..].to_vec();
        for _ in 0..c.ecx.min(rd(MOST)).min(h.len() as u32 - 1) {
            ours.push(first(&mut h));
        }
    }
    HEAP.set(h);
    let got = hook::call_fast(c.cpu, original, c.ecx, c.edx, &args) as u64;
    if fresh {
        let theirs: Option<Vec<u32>> = known(number).map(|at| (0..rd(at + 0x1C)).map(|i| rd(rd(at + 0x20) + 4 * i)).collect());
        let strong = ranks.iter().filter(|r| rd(r.light + 0x28) != r.strong.to_bits()).count();
        if theirs.as_ref() != Some(&ours) || strong != 0 {
            let k = SEEN[1].fetch_add(1, Ordering::Relaxed);
            if k < 20 {
                log::warn!("near: cell {number:#x}, {} lights, {strong} of another strength: ours {ours:x?}, the game's {theirs:x?}", ranks.len());
            }
        }
        SEEN[2].fetch_add(ranks.len() as u64, Ordering::Relaxed);
        let n = SEEN[0].fetch_add(1, Ordering::Relaxed) + 1;
        if n % 10_000 == 0 {
            log::info!("near: {n} cells checked, {} lights each, {} differ", SEEN[2].load(Ordering::Relaxed) / n, SEEN[1].load(Ordering::Relaxed));
        }
    }
    got
}

/// `WC3RUN_NEAR=0`: the game's own; `=check`: both, what differs logged.
pub fn install(cpu: &mut dyn Cpu) {
    match std::env::var("WC3RUN_NEAR").unwrap_or_default().as_str() {
        "0" => {}
        "check" => super::put_in(cpu, NEAR, &NEAR_STARTS, 12, checked),
        _ => super::put_in(cpu, NEAR, &NEAR_STARTS, 12, near),
    }
}
