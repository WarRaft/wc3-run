//! The simulation's small vector work, the most called in a game: a point
//! along a ray, a position's cell in a grid, a 4-vector's product, a 2D
//! vector's length (and making it at most 1 long). Some take their
//! operands in registers of the game's own choosing (ESI, EBX). Each step
//! is the original's, memory read and written in its order (a result
//! written over an operand is read back as it does).

use super::softfloat::{self as sf, add, mul, rd, reciprocal, sar, sqrt, sub, to_int, Floats};
use super::softmath::{fcom, parity_even};
use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::hook::{self, Regs32};
use crate::mem;

const ONE: u32 = 0x6FAA_E4F4;

fn wr(p: u32, v: u32) {
    unsafe { mem::write_u32(p, v) };
}

/// (this, out, &s): out = this's origin (+0x78) + this's direction (+0x80) * s.
pub fn ray_point(this: u32, out: u32, s: u32) {
    let s = rd(s);
    let m1 = mul(rd(this + 0x84), s);
    let m0 = mul(rd(this + 0x80), s);
    let y = add(rd(this + 0x7C), m1);
    let x = add(rd(this + 0x78), m0);
    wr(out, x);
    wr(out + 4, y);
}

fn ray_point_h(c: &mut Call) -> u64 {
    let out = c.arg(0);
    ray_point(c.ecx, out, c.arg(1));
    out as u64
}

fn clamp(v: u32, max: u32) -> u32 {
    if v > max { !sar(v, 31) & max } else { v }
}

/// (this, &a, &b, out a, out b): a's and b's cells, (v - this's origin) *
/// this's scale as integers, clamped to the grid (a negative one 0, past
/// the last the last).
/// What it leaves in EAX: b's cell, clamped (the last it wrote).
pub fn grid_cell(this: u32, pa: u32, pb: u32, oa: u32, ob: u32) -> u32 {
    wr(oa, to_int(mul(sub(rd(pa), rd(this + 0x48)), rd(this + 0x70))));
    wr(ob, to_int(mul(sub(rd(pb), rd(this + 0x44)), rd(this + 0x74))));
    wr(oa, clamp(rd(oa), rd(this + 0x60).wrapping_sub(1)));
    let b = clamp(rd(ob), rd(this + 0x6C).wrapping_sub(1));
    wr(ob, b);
    b
}

fn grid_cell_h(c: &mut Call) -> u64 {
    let a = c.args();
    grid_cell(c.ecx, a[0], a[1], a[2], a[3]) as u64
}

/// (out, a, b): out = a * b, each of four (all read before any written).
pub fn vec4_mul(out: u32, a: u32, b: u32) {
    let m: Vec<u32> = (0..4).rev().map(|i| mul(rd(a + 4 * i), rd(b + 4 * i))).collect();
    for (k, i) in (0..4).rev().enumerate() {
        wr(out + 4 * i, m[k]);
    }
}

fn vec4_mul_h(c: &mut Call) -> u64 {
    vec4_mul(c.ecx, c.edx, c.arg(0));
    c.ecx as u64
}

/// (ESI the vector, EBX its length's out): the length; past 1 the vector
/// divided by it (times its reciprocal).
pub fn length_clamped(v: u32, len: u32) {
    let yy = mul(rd(v + 4), rd(v + 4));
    let xx = mul(rd(v), rd(v));
    wr(len, sqrt(add(xx, yy)));
    if !parity_even(fcom(rd(ONE), rd(len)) & 5) {
        let r = reciprocal(rd(len));
        wr(v, mul(rd(v), r));
        wr(v + 4, mul(rd(v + 4), r));
    }
}

fn length_clamped_h(c: &mut Call) -> u64 {
    length_clamped(c.esi, c.ebx);
    c.ebx as u64
}

// Checks: the original and ours on the same memory, compared after.

fn real(fl: &mut Floats, i: usize) -> u32 {
    match i % 4 {
        0 => fl.bits(),
        1 => fl.near(0x7F),
        2 => fl.near(0x88),
        _ => sf::from_int((fl.bits() as i32 >> (fl.bits() % 31)) as u32),
    }
}

const WORDS: u32 = 64;

/// Fills a page's first WORDS words, runs `theirs` and `ours` on copies of
/// it, compares the words.
fn check_memory(
    cpu: &mut dyn Cpu,
    seed: u64,
    fill: impl Fn(&mut Floats, usize, u32) -> u32,
    mut theirs: impl FnMut(&mut dyn Cpu, u32),
    ours: impl Fn(u32),
) -> Result<usize, String> {
    sf::with_sine_scale(|| {
        let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
        let (a, b) = (page, page + 0x400);
        let mut fl = Floats(seed);
        let n = 100_000;
        let mut r = Ok(n);
        for i in 0..n {
            for w in 0..WORDS {
                let v = fill(&mut fl, i, w);
                wr(a + 4 * w, v);
                wr(b + 4 * w, v);
            }
            theirs(cpu, a);
            ours(b);
            let t: Vec<u32> = (0..WORDS).map(|w| rd(a + 4 * w)).collect();
            let o: Vec<u32> = (0..WORDS).map(|w| rd(b + 4 * w)).collect();
            if t != o {
                let w = (0..WORDS as usize).find(|&w| t[w] != o[w]).unwrap();
                r = Err(format!("input {i}: word {w} the original {:#010x}, ours {:#010x}", t[w], o[w]));
                break;
            }
        }
        mem::unmap(page);
        r
    })
}

fn check_ray_point(cpu: &mut dyn Cpu) -> Result<usize, String> {
    // this at 0 (+0x78 .. +0x87), s at 0xc8, out at 0xd0; sometimes out
    // over the origin.
    check_memory(
        cpu,
        0x0123_4567_89AB_CDEF,
        |fl, i, _| real(fl, i),
        |cpu, p| {
            let out = if rd(p + 0xFC) & 7 == 0 { p + 0x78 } else { p + 0xD0 };
            hook::call_fast(cpu, RAY_POINT.at, p, 0, &[out, p + 0xC8]);
        },
        |p| {
            let out = if rd(p + 0xFC) & 7 == 0 { p + 0x78 } else { p + 0xD0 };
            ray_point(p, out, p + 0xC8);
        },
    )
}

fn check_grid_cell(cpu: &mut dyn Cpu) -> Result<usize, String> {
    // this at 0: origin +0x44, +0x48; sizes +0x60, +0x6c (small integers);
    // scales +0x70, +0x74. The points at 0x80, 0x84; outs at 0x90, 0x94,
    // sometimes the same word, sometimes over a point.
    let fill = |fl: &mut Floats, i: usize, w: u32| match w {
        0x18 | 0x1B => fl.bits() % 300,
        0x1C | 0x1D => sf::from_int(fl.bits() % 7) ^ (fl.bits() & 0x8000_0000) | 0x3E00_0000,
        _ => real(fl, i),
    };
    let outs = |p: u32| match rd(p + 0xFC) % 5 {
        0 => (p + 0x90, p + 0x90),
        1 => (p + 0x84, p + 0x90),
        _ => (p + 0x90, p + 0x94),
    };
    check_memory(
        cpu,
        0x1357_9BDF_0246_8ACE,
        fill,
        |cpu, p| {
            let (oa, ob) = outs(p);
            hook::call_fast(cpu, GRID_CELL.at, p, 0, &[p + 0x80, p + 0x84, oa, ob]);
        },
        |p| {
            let (oa, ob) = outs(p);
            grid_cell(p, p + 0x80, p + 0x84, oa, ob);
        },
    )
}

fn check_vec4_mul(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let out = |p: u32| if rd(p + 0xFC) & 3 == 0 { p } else { p + 0x40 };
    check_memory(
        cpu,
        0x2468_ACE0_1357_9BDF,
        |fl, i, _| real(fl, i),
        |cpu, p| {
            hook::call_fast(cpu, VEC4_MUL.at, out(p), p, &[p + 0x20]);
        },
        |p| vec4_mul(out(p), p, p + 0x20),
    )
}

fn check_length_clamped(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let len = |p: u32| if rd(p + 0xFC) & 7 == 0 { p + 4 } else { p + 0x10 };
    check_memory(
        cpu,
        0x0F0F_F0F0_1234_5678,
        |fl, i, _| real(fl, i),
        |cpu, p| {
            hook::call_regs(cpu, LENGTH_CLAMPED.at, Regs32 { esi: p, ebx: len(p), ..Default::default() }, &[]);
        },
        |p| length_clamped(p, len(p)),
    )
}

pub const RAY_POINT: Replacement = Replacement { eax: false,
    name: "Ray_PointAt",
    at: 0x6F38_B0B0,
    // sub esp, 0x1c; mov eax, [esp+0x24]; mov eax, [eax]
    starts: &[0x83, 0xEC, 0x1C, 0x8B, 0x44, 0x24, 0x24, 0x8B, 0x00],
    pop: 8,
    handler: ray_point_h,
    check: Some(check_ray_point),
};

pub const GRID_CELL: Replacement = Replacement { eax: false,
    name: "Grid_CellOf",
    at: 0x6F19_2620,
    // sub esp, 8; mov edx, [esp+0xc]; push esi; mov esi, ecx
    starts: &[0x83, 0xEC, 0x08, 0x8B, 0x54, 0x24, 0x0C, 0x56, 0x8B, 0xF1],
    pop: 0x10,
    handler: grid_cell_h,
    check: Some(check_grid_cell),
};

pub const VEC4_MUL: Replacement = Replacement { eax: false,
    name: "Vec4_Mul",
    at: 0x6F47_D5D0,
    // sub esp, 0x14; push ebx; mov ebx, [esp+0x1c]; push ebp
    starts: &[0x83, 0xEC, 0x14, 0x53, 0x8B, 0x5C, 0x24, 0x1C, 0x55],
    pop: 4,
    handler: vec4_mul_h,
    check: Some(check_vec4_mul),
};

pub const LENGTH_CLAMPED: Replacement = Replacement { eax: false,
    name: "Vec2_LengthClamped",
    at: 0x6F49_B050,
    // sub esp, 0xc; push edi; lea edi, [esi+4]
    starts: &[0x83, 0xEC, 0x0C, 0x57, 0x8D, 0x7E, 0x04],
    pop: 0,
    handler: length_clamped_h,
    check: Some(check_length_clamped),
};
