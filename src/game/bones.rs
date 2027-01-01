//! A model's bones: Game.dll 1.26a +0x524440 (`Model_AnimateBones`), its
//! tree of nodes gone down with a stack of matrices, some 8% of a busy
//! frame in x87 code.
//!
//! A node (`+0xa8` its number, `+0xac` its number among its kind, `+0xb0`
//! its kind, `+0xb1` its flags, `+0xb8` how many children, `+0xbc` them):
//! three tracks, of its place (+4), turn (+0x20) and size (+0x3c). A track:
//! keys (+0; +4 how many, +8 how long each: the time, the value, the
//! tangents), +0xc each sequence's first key and how many, +0x14 the global
//! sequence (-1 none), +0x18 between keys (0 none, 1 a line, 2 Hermite, 3
//! Bezier). The instance (EBX): its animation (+0; +8 each sequence's time,
//! 0x10 each, +0x18 each node's state, +0x50 the time passed, +0x54 flags,
//! +0x58 the sequence, +0x5c the global sequences' times, +0x6c what each
//! node is blended from, 0x50 each, +0x70 how long yet, +0xe4 of what),
//! the model (+4; +0x18 the sequences, 0x8c each, +0x1c how many, +0x20 the
//! global ones' lengths), how the whole stands (+8, +0x14, +0x20 the axes,
//! +0x2c the size, +0x38 the place), +0x4c where the camera looks, what's
//! made (+0x48: the bones' matrices first).
//!
//! To the bit: the heights over platforms and what's attached read the
//! matrices, so they're the game's state. The game keeps the FPU at 53 bits
//! (`D3DCREATE_FPU_PRESERVE`): its operations are `f64`'s, in its order,
//! rounded to `f32` only where it stores one (`f` here); in another
//! precision the game's own code goes. The rare parts
//! (billboards, turns given by a script, the kinds of nodes that aren't
//! bones) are the game's code, called where it calls them, on the same
//! stack of matrices.
//!
//! `WC3RUN_BONES=0`: the game's; `=check`: the game's walk, each node done
//! by both and compared (the log says how many every million).

use crate::cpu::{Call, Cpu};
use crate::hook::{self, Regs32};
use crate::{mem, win::x87};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// EBX the instance, EAX the root's parent's pivot, the root; pops 4.
const ANIMATE: u32 = 0x6F52_4440;
const ANIMATE_STARTS: [u8; 8] = [0x81, 0xEC, 0x44, 0x06, 0x00, 0x00, 0x8B, 0x08];
/// A node's matrix: ECX the instance, EAX its parent's pivot; the node, its
/// pivot; pops 8.
const NODE: u32 = 0x6F52_2EA0;
const NODE_STARTS: [u8; 7] = [0x51, 0x53, 0x55, 0x8B, 0xD9, 0x8B, 0x2B];
/// What a node does with its matrix: ECX the instance, EAX its pivot; the
/// node; pops 4.
const DONE: u32 = 0x6F52_41F0;
const DONE_STARTS: [u8; 9] = [0x83, 0xEC, 0x48, 0x53, 0x55, 0x8B, 0x6C, 0x24, 0x54];
/// A turn a script gave the node, if any (EAX the node, ECX the instance).
const GIVEN_TURN: u32 = 0x6F52_2CD0;
/// The billboards: any way (EAX where the camera looks), about the
/// matrix's X (ESI it), Y (ESI), Z (EAX).
const FACING: u32 = 0x6F52_26B0;
const FACING_X: u32 = 0x6F52_2910;
const FACING_Y: u32 = 0x6F52_2800;
const FACING_Z: u32 = 0x6F52_2730;
/// The stack's top.
const TOP: u32 = 0x6FAC_BCCC;
/// The polynomials of a curve between keys.
const HERMITE: [[f32; 4]; 4] = [[2., -3., 0., 1.], [1., -2., 1., 0.], [1., -1., 0., 0.], [-2., 3., 0., 0.]];
const BEZIER: [[f32; 4]; 4] = [[-1., 3., -3., 1.], [3., -6., 3., 0.], [-3., 3., 0., 0.], [1., 0., 0., 0.]];

type V3 = [f32; 3];
type Q = [f32; 4];
/// Three axes and a place.
type M = [f32; 12];

#[inline]
pub(super) fn rd(a: u32) -> u32 {
    unsafe { mem::read_u32(a) }
}

#[inline]
pub(super) fn byte(a: u32) -> u8 {
    unsafe { *(a as usize as *const u8) }
}

#[inline]
fn wr(a: u32, v: u32) {
    unsafe { mem::write_u32(a, v) }
}

#[inline]
pub(super) fn get<const N: usize>(a: u32) -> [f32; N] {
    std::array::from_fn(|i| f32::from_bits(rd(a + 4 * i as u32)))
}

/// All at once (the journal asked once, not for each).
#[inline]
fn put<const N: usize>(a: u32, v: &[f32; N]) {
    let bytes = unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, 4 * N) };
    unsafe { mem::write(a, bytes) }
}

/// A float as the FPU has it, and stored.
#[inline]
pub(super) fn d(x: f32) -> f64 {
    x as f64
}

#[inline]
pub(super) fn f(x: f64) -> f32 {
    x as f32
}

/// a * b, a's place moved by b too (+0x4b6b30).
fn product(a: &M, b: &M) -> M {
    let mut m = [0.0; 12];
    for r in 0..4 {
        for c in 0..3 {
            let v = d(a[3 * r]) * d(b[c]) + d(a[3 * r + 1]) * d(b[3 + c]) + d(a[3 * r + 2]) * d(b[6 + c]);
            m[3 * r + c] = f(if r == 3 { v + d(b[9 + c]) } else { v });
        }
    }
    m
}

/// The place moved by `v`, along the matrix's axes (+0x508ea0).
fn moved(m: &mut M, v: V3) {
    for c in 0..3 {
        m[9 + c] = f((d(m[c]) * d(v[0]) + d(m[3 + c]) * d(v[1]) + d(m[6 + c]) * d(v[2])) + d(m[9 + c]));
    }
}

/// The axes made `v` times as long (+0x4b70d0).
fn sized(m: &mut M, v: V3) {
    for (i, x) in m[..9].iter_mut().enumerate() {
        *x *= v[i / 3];
    }
}

/// A sum of squares in the order given, its root (each stored).
fn length<const N: usize>(v: [f32; N]) -> f32 {
    f(v.iter().fold(0.0, |s, &x| s + d(x) * d(x))).sqrt()
}

/// Made 1 long (+0x011550).
pub(super) fn unit<const N: usize>(v: [f32; N]) -> [f32; N] {
    let r = 1.0 / length(v);
    v.map(|x| x * r)
}

/// Turned by the axes `a` (+0x5138b0).
fn turned(m: &mut M, a: [V3; 3]) {
    let mut t = [0.0; 12];
    for i in 0..9 {
        t[i] = a[i / 3][i % 3];
    }
    *m = product(&t, m);
}

/// Turned by the quaternion (+0x4b7150, +0x4b15e0).
fn turned_by(m: &mut M, q: Q) {
    let [x, y, z, w] = q;
    let (x2, y2, z2) = (x * 2.0, y * 2.0, z * 2.0);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let one = |a: f32, b: f32| f(1.0 - (d(a) + d(b)));
    let t = [one(yy, zz), xy + wz, xz - wy, xy - wz, one(xx, zz), yz + wx, xz + wy, yz - wx, one(xx, yy), 0.0, 0.0, 0.0];
    *m = product(&t, m);
}

/// What of its parents a node doesn't take (+0x7e71a0): `what` 1 the
/// place, 2 the size, 4 the turn.
fn freed(m: &mut M, what: u8) {
    let axis = |m: &M, i: usize| [m[3 * i], m[3 * i + 1], m[3 * i + 2]];
    match what & 6 {
        2 => {
            for i in 0..3 {
                let a = unit(axis(m, i));
                m[3 * i..3 * i + 3].copy_from_slice(&a);
            }
        }
        4 => {
            let l: V3 = std::array::from_fn(|i| length(axis(m, i)));
            m[..9].copy_from_slice(&[l[0], 0.0, 0.0, 0.0, l[1], 0.0, 0.0, 0.0, l[2]]);
        }
        6 => m[..9].copy_from_slice(&[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        _ => {}
    }
    if what & 1 != 0 {
        m[9..].fill(0.0);
    }
}

/// The whole's axes (+0x5117d0), its size too (+0x5117f0), its size alone
/// (+0x511790): in the place of the parents'.
fn whole_turn(m: &mut M, instance: u32) {
    freed(m, 4);
    turned(m, [get(instance + 8), get(instance + 0x14), get(instance + 0x20)]);
}

fn whole_both(m: &mut M, instance: u32) {
    freed(m, 6);
    sized(m, get(instance + 0x2C));
    turned(m, [get(instance + 8), get(instance + 0x14), get(instance + 0x20)]);
}

fn whole_size(m: &mut M, instance: u32) {
    freed(m, 2);
    sized(m, get(instance + 0x2C));
}

/// Between two vectors, a blend's (+0x525400).
fn line(a: V3, b: V3, t: f32) -> V3 {
    let s = 1.0 - t;
    std::array::from_fn(|i| a[i] * s + b[i] * t)
}

/// Between two keys on a line (in +0x512a20: nothing stored between).
fn straight(a: V3, b: V3, t: f32) -> V3 {
    let s = 1.0 - d(t);
    std::array::from_fn(|i| f(d(b[i]) * d(t) + d(a[i]) * s))
}

/// Between two keys on a curve (+0x525180, +0x5252c0).
fn curve(p: &[[f32; 4]; 4], v: [V3; 4], t: f32) -> V3 {
    let step = |r: f32, c: f32| f(d(r) * d(t) + d(c));
    let w = p.map(|c| step(step(step(c[0], c[1]), c[2]), c[3]));
    std::array::from_fn(|i| v[0][i] * w[0] + v[1][i] * w[1] + v[2][i] * w[2] + v[3][i] * w[3])
}

/// Between two quaternions (+0x7e4220): a line made 1 long when they're
/// near, else the arc (the C runtime's `atan2` and `sin`: `x87::emu_op`).
fn arc(a: Q, t: f32, b: Q) -> Q {
    let mut dot = f(d(a[0]) * d(b[0]) + d(a[1]) * d(b[1]) + d(a[2]) * d(b[2]) + d(a[3]) * d(b[3]));
    // The game's 0.9 is a float's, kept as a double.
    if dot >= 0.9f32 {
        let s = 1.0 - t;
        return unit(std::array::from_fn(|i| a[i] * s + b[i] * t));
    }
    let mut sign = 1.0;
    if dot < 0.0 {
        sign = -1.0;
        dot = -dot;
    }
    let sine = f(1.0 - d(dot) * d(dot)).abs().sqrt();
    if sine.abs() < f32::from_bits(0x3500_0000) {
        return a;
    }
    let angle = f(d(sine).atan2(d(dot)));
    let r = 1.0 / sine;
    let sin = |x: f32| f(d(x).sin());
    let k = sin(f((1.0 - d(t)) * d(angle))) * r;
    let l = sin(angle * t) * r * sign;
    std::array::from_fn(|i| a[i] * k + b[i] * l)
}

/// How far a blend is: 1 at its end (+0x525b60's start; its integers are
/// unsigned).
fn blended(left: u32, of: u32) -> f32 {
    f(of.wrapping_sub(left) as f64 / of as f64)
}

/// The instance and its animation, read once a node.
#[derive(Clone, Copy)]
struct Of {
    instance: u32,
    animation: u32,
}

/// Where a track is.
enum At {
    /// No keys: the value it has without.
    None,
    One(u32),
    /// Two keys, how far between, by what (`+0x18`).
    Two(u32, u32, f32, u32),
}

/// The last key not after `time`, from `from` on (+0x511820, +0x511880):
/// of all the keys, or (+0x5259c0) of the sequence's.
fn key_at(keys: u32, size: u32, first: u32, last: u32, from: u32, time: i32) -> u32 {
    let at = |k: u32| rd(keys.wrapping_add(k.wrapping_mul(size))) as i32;
    let mut k = if time < at(from) { first } else { from.min(last) };
    while k < last && time >= at(k + 1) {
        k += 1;
    }
    k
}

/// The keys the track is between now, noted in the node's `state` (the
/// key, the next, how long past the first), as the game does.
fn between(track: u32, of: Of, state: u32) -> At {
    let keys = rd(track);
    let mut n = rd(track + 4);
    if n == 0 {
        return At::None;
    }
    let size = rd(track + 8);
    let key = |k: u32| keys.wrapping_add(k.wrapping_mul(size));
    let model = rd(of.instance + 4);
    let global = rd(track + 0x14);
    let sequence = byte(of.animation + 0x58) as u32;
    if global != u32::MAX {
        let time = rd(rd(of.animation + 0x5C) + 4 * global) as i32;
        let search = |from: u32, time: i32| if n <= 1 { 0 } else { key_at(keys, size, 0, n - 1, from, time) };
        let mut k = search(rd(state), time);
        let at = key(k);
        if n == 1 {
            wr(state, k);
            wr(state + 8, time.wrapping_sub(rd(at) as i32) as u32);
            wr(state + 4, k);
        } else {
            if k == 0 && rd(at) as i32 > time {
                k = search(0, rd(rd(model + 0x20) + 4 * global) as i32);
            }
            wr(state, k);
            wr(state + 8, time.wrapping_sub(rd(at) as i32) as u32);
            wr(state + 4, if k == n - 1 { 0 } else { k + 1 });
        }
    } else {
        let range = rd(track + 0xC) + 8 * sequence;
        let first = rd(range);
        n = rd(range + 4);
        if n == 0 {
            return At::None;
        }
        if rd(model + 0x1C) != 0 {
            let last = first.wrapping_add(n).wrapping_sub(1);
            let next = |k: u32| if k == last { first } else { k.wrapping_add(1) };
            let search = |from: u32, time: i32| if n == 1 { first } else { key_at(keys, size, first, last, from, time) };
            let time = rd(rd(of.animation + 8) + 16 * sequence) as i32;
            if rd(of.animation + 0x54) & 1 == 0 {
                wr(state, first);
                wr(state + 4, next(first));
            }
            let mut k = search(rd(state), time);
            let at = key(k);
            if n == 1 {
                wr(state, k);
                wr(state + 8, time.wrapping_sub(rd(at) as i32) as u32);
                wr(state + 4, k);
            } else {
                if k == first && rd(at) as i32 > time {
                    k = search(k, rd(rd(model + 0x18) + 0x8C * sequence + 4) as i32);
                }
                wr(state, k);
                wr(state + 8, time.wrapping_sub(rd(at) as i32) as u32);
                wr(state + 4, next(k));
            }
        }
    }
    let a = key(rd(state));
    if n == 1 {
        return At::One(a + 4);
    }
    let b = key(rd(state + 4));
    let mut long = (rd(b) as i32).wrapping_sub(rd(a) as i32);
    if long < 0 {
        let s = rd(model + 0x18) + 0x8C * sequence;
        long = long.wrapping_add((rd(s + 4) as i32).wrapping_sub(rd(s) as i32));
    }
    if long == 0 {
        return At::Two(a + 4, b + 4, 0.0, 0);
    }
    At::Two(a + 4, b + 4, (rd(state + 8) as i32 as f64 / long as f64) as f32, rd(track + 0x18))
}

/// A track of three (+0x512a20); none: no keys.
fn vector(track: u32, of: Of, state: u32, without: f32) -> (V3, bool) {
    let v = match between(track, of, state) {
        At::None => return ([without; 3], false),
        At::One(a) | At::Two(a, _, _, 0) => get(a),
        At::Two(a, b, t, 1) => straight(get(a), get(b), t),
        At::Two(a, b, t, how @ (2 | 3)) => curve(if how == 2 { &HERMITE } else { &BEZIER }, [get(a), get(a + 0x18), get(b + 0xC), get(b)], t),
        At::Two(..) => [without; 3],
    };
    (v, true)
}

/// A track of a turn (+0x512ef0).
fn turn(track: u32, of: Of, state: u32) -> (Q, bool) {
    const NONE: Q = [0.0, 0.0, 0.0, 1.0];
    let q = match between(track, of, state) {
        At::None => return (NONE, false),
        At::One(a) | At::Two(a, _, _, 0) => get(a),
        At::Two(a, b, t, 1) => arc(get(a), t, get(b)),
        // The squad (+0x7e44f0).
        At::Two(a, b, t, 2) => {
            let (p, q) = (arc(get(a + 0x20), t, get(b + 0x10)), arc(get(a), t, get(b)));
            arc(q, f((1.0 - d(t)) * (d(t) + d(t))), p)
        }
        At::Two(..) => NONE,
    };
    (q, true)
}

fn top() -> M {
    get(rd(TOP))
}

/// The node's matrix, from its parent's on the stack's top (+0x522ea0).
fn node(cpu: &mut dyn Cpu, instance: u32, node: u32, pivot: u32, parent: u32) {
    let animation = rd(instance);
    let of = Of { instance, animation };
    let flags = rd(animation + 0x54);
    let (number, how) = (rd(node + 0xA8), byte(node + 0xB1));
    let state = rd(rd(animation + 0x18) + 4 * number);
    // What it's blended from, if it is.
    let mut from = 0;
    let mut left = 0;
    if flags & 0x10 != 0 {
        from = rd(animation + 0x6C) + 0x50 * number;
        if flags & 1 == 0 || flags & 0x100 != 0 && byte(state + 0x24) & 4 != 0 {
            put(from + 0x28, &get::<10>(from));
        }
        let at = rd(animation + 0x70) + 4 * number;
        let passed = (rd(animation + 0x50) as i32).wrapping_abs();
        left = (rd(at) as i32).wrapping_sub(passed).max(0);
        wr(at, left as u32);
    }
    let of_what = rd(animation + 0xE4);
    let mut m = top();
    if how & 0x80 != 0 {
        // Towards the camera (+0x522b80).
        let camera: V3 = get(rd(rd(instance + 0x48) + 0x30));
        let (p, own): (V3, V3) = (get(parent), get(pivot));
        let to: V3 = unit(std::array::from_fn(|i| camera[i] - p[i]));
        let far = length::<3>(std::array::from_fn(|i| p[i] - own[i]));
        let there: V3 = std::array::from_fn(|i| p[i] + to[i] * far);
        whole_both(&mut m, instance);
        moved(&mut m, std::array::from_fn(|i| there[i] - own[i]));
    }

    // Its place (+0x512d40).
    let (mut v, _) = if rd(node + 8) != 0 { vector(node + 4, of, state, 0.0) } else { ([0.0; 3], false) };
    if from != 0 {
        if left > 0 {
            v = line(get(from + 0x28), v, blended(left as u32, of_what));
        }
        put(from, &v);
    }
    let (own, p): (V3, V3) = (get(pivot), get(parent));
    if how & 1 != 0 {
        freed(&mut m, 1);
        moved(&mut m, get(instance + 0x38));
        match how & 6 {
            6 => whole_both(&mut m, instance),
            4 => whole_turn(&mut m, instance),
            2 => whole_size(&mut m, instance),
            _ => {}
        }
        for i in 0..3 {
            v[i] += p[i];
        }
    }
    moved(&mut m, std::array::from_fn(|i| (own[i] - p[i]) + v[i]));

    // The game's code for the rare, on the stack's top.
    let mut game = |m: &mut M, func: u32, eax: u32, r: Regs32| {
        put(rd(TOP), m);
        let got = hook::call_regs_eax(cpu, func, eax, r, &[]);
        *m = top();
        got
    };
    let given = flags & 0x100 != 0 && game(&mut m, GIVEN_TURN, node, Regs32 { ecx: instance, edx: pivot, ebx: instance, esi: pivot, edi: node }) != 0;
    if !given {
        let looks = instance + 0x4C;
        if how & 0x38 == 0x38 {
            game(&mut m, FACING, looks, Regs32::default());
        }
        // Its turn (+0x513260).
        if how & 7 == 4 {
            whole_turn(&mut m, instance);
        }
        let (mut q, any) = if rd(node + 0x24) != 0 { turn(node + 0x20, of, state + 0xC) } else { ([0.0, 0.0, 0.0, 1.0], false) };
        if from != 0 {
            if left > 0 {
                q = arc(get(from + 0x34), blended(left as u32, of_what), q);
            }
            put(from + 0xC, &q);
        }
        if any || left > 0 {
            turned_by(&mut m, q);
        }
        match how & 0x38 {
            8 => _ = game(&mut m, FACING_X, 0, Regs32 { esi: looks, ..Default::default() }),
            0x10 => _ = game(&mut m, FACING_Y, 0, Regs32 { esi: looks, ..Default::default() }),
            0x20 => _ = game(&mut m, FACING_Z, looks, Regs32::default()),
            _ => {}
        }
    }

    // Its size (+0x513330).
    if how & 3 == 2 {
        if how & 4 != 0 { whole_both(&mut m, instance) } else { whole_size(&mut m, instance) }
    }
    let (mut s, any) = if rd(node + 0x40) != 0 { vector(node + 0x3C, of, state + 0x18, 1.0) } else { ([1.0; 3], false) };
    if from != 0 {
        if left > 0 {
            s = line(get(from + 0x44), s, blended(left as u32, of_what));
        }
        put(from + 0x1C, &s);
    }
    if any || left > 0 {
        sized(&mut m, s);
    }
    put(rd(TOP), &m);
}

/// Whether what the node does with its matrix is ours: a bone, or nothing.
fn plain(kind: u8) -> bool {
    matches!(kind, 0 | 3 | 8..)
}

/// A bone's matrix put with the instance's (+0x5241f0).
fn done(instance: u32, node: u32, pivot: u32) {
    if byte(node + 0xB0) == 0 {
        return;
    }
    let mut m = top();
    moved(&mut m, get::<3>(pivot).map(|x| -x));
    if byte(node + 0xB1) & 0x40 != 0 {
        // +0x521bb0.
        whole_turn(&mut m, instance);
        let looks: V3 = get(instance + 0x4C);
        m[9] = f(d(m[9]) - d(looks[0]) * 10.0);
        m[10] = f(d(m[10]) - d(looks[1]) * 10.0);
        m[11] = f(d(f32::from_bits(rd(instance + 0x40))) - d(looks[2]) * 10.0);
    }
    put(rd(TOP), &m);
    put(rd(rd(instance + 0x48)) + 0x30 * rd(node + 0xAC), &m);
}

/// Whether the node is seen now (+0x512280): its bones and theirs aren't
/// made when not.
fn seen(node: u32, animation: u32) -> bool {
    let n = byte(node + 0xC4) as u32;
    n == 0xFF || byte(rd(animation + 0x34) + 28 * n + 0x18) & 1 != 0
}

/// The instance whose nodes' places are asked for (0 none), those found.
static WATCHED: AtomicU32 = AtomicU32::new(0);
static SEEN: Mutex<Vec<(u32, V3)>> = Mutex::new(Vec::new());

/// Where an instance's nodes are in the world, by their numbers, as `placing`
/// places it: none that aren't seen now.
pub(super) fn places(cpu: &mut dyn Cpu, instance: u32, placing: impl FnOnce(&mut dyn Cpu)) -> Vec<(u32, V3)> {
    WATCHED.store(instance, Ordering::Relaxed);
    placing(cpu);
    WATCHED.store(0, Ordering::Relaxed);
    std::mem::take(&mut SEEN.lock().unwrap())
}

fn below(cpu: &mut dyn Cpu, instance: u32, at: u32, pivot: u32, parent: u32) {
    let kind = byte(at + 0xB0);
    if kind == 3 && !seen(at, rd(instance)) {
        return;
    }
    let up = rd(TOP);
    put(up + 0x30, &get::<12>(up));
    wr(TOP, up + 0x30);
    node(cpu, instance, at, pivot, parent);
    if WATCHED.load(Ordering::Relaxed) == instance {
        let [.., x, y, z]: M = get(rd(TOP));
        SEEN.lock().unwrap().push((rd(at + 0xA8), [x, y, z]));
    }
    let children = unsafe { mem::read_u16(at + 0xB8) } as i16;
    for i in 0..children.max(0) as u32 {
        let child = rd(rd(at + 0xBC) + 4 * i);
        below(cpu, instance, child, pivot_of(instance, child), pivot);
    }
    if plain(kind) {
        done(instance, at, pivot);
    } else {
        hook::call_regs_eax(cpu, DONE, pivot, Regs32 { ecx: instance, ebx: instance, ..Default::default() }, &[at]);
    }
    wr(TOP, rd(TOP) - 0x30);
}

/// Where the node's pivot is.
fn pivot_of(instance: u32, node: u32) -> u32 {
    rd(rd(instance + 0x44) + 8) + 12 * rd(node + 0xA8)
}

/// Whether the FPU is as the game has it: 53 bits, to nearest.
fn double() -> bool {
    x87::cw() & 0xF00 == 0x200
}

fn animate(c: &mut Call, original: u32) -> u64 {
    let root = c.arg(0);
    if !double() {
        let r = Regs32 { ecx: c.ecx, edx: c.edx, ebx: c.ebx, esi: c.esi, edi: c.edi };
        return hook::call_regs_eax(c.cpu, original, c.eax, r, &[root]) as u64;
    }
    below(c.cpu, c.ebx, root, pivot_of(c.ebx, root), c.eax);
    0
}

static CHECKED: AtomicU64 = AtomicU64::new(0);
static DIFFER: AtomicU64 = AtomicU64::new(0);

/// The words at these places as they are.
fn kept(places: &[(u32, u32)]) -> Vec<Vec<u32>> {
    places.iter().map(|&(a, n)| (0..n).map(|i| rd(a + 4 * i)).collect()).collect()
}

fn put_back(places: &[(u32, u32)], was: &[Vec<u32>]) {
    for (&(a, _), w) in places.iter().zip(was) {
        for (i, &v) in w.iter().enumerate() {
            wr(a + 4 * i as u32, v);
        }
    }
}

/// `ours`, what it left kept and put back, then the original; compared.
fn checked(c: &mut Call, original: u32, what: &str, places: &[(u32, u32)], how: u32, ours: impl FnOnce(&mut dyn Cpu)) -> u64 {
    let r = Regs32 { ecx: c.ecx, edx: c.edx, ebx: c.ebx, esi: c.esi, edi: c.edi };
    let args = [c.arg(0), c.arg(1)];
    let args = if what == "node" { &args[..] } else { &args[..1] };
    if !double() {
        return hook::call_regs_eax(c.cpu, original, c.eax, r, args) as u64;
    }
    let was = kept(places);
    ours(c.cpu);
    let mine = kept(places);
    put_back(places, &was);
    let got = hook::call_regs_eax(c.cpu, original, c.eax, r, args) as u64;
    let theirs = kept(places);
    let n = CHECKED.fetch_add(1, Ordering::Relaxed) + 1;
    let nan = |v: u32| f32::from_bits(v).is_nan();
    let other = mine.iter().zip(&theirs).enumerate().find_map(|(p, (a, b))| (0..a.len()).find(|&i| a[i] != b[i] && !(nan(a[i]) && nan(b[i]))).map(|i| (p, i)));
    if let Some((p, i)) = other
        && DIFFER.fetch_add(1, Ordering::Relaxed) < 40
    {
        let (a, b) = (mine[p][i], theirs[p][i]);
        log::warn!("bones: {what} {how:#x}: place {p} word {i}: ours {a:#x} {}, the game's {b:#x} {}", f32::from_bits(a), f32::from_bits(b));
    }
    if n % 1_000_000 == 0 {
        log::info!("bones: {n} checked, {} differ", DIFFER.load(Ordering::Relaxed));
    }
    got
}

fn node_checked(c: &mut Call, original: u32) -> u64 {
    let (instance, at, pivot, parent) = (c.ecx, c.arg(0), c.arg(1), c.eax);
    let animation = rd(instance);
    let number = rd(at + 0xA8);
    let mut places = vec![(rd(TOP), 12), (rd(rd(animation + 0x18) + 4 * number), 10)];
    if rd(animation + 0x54) & 0x10 != 0 {
        places.extend([(rd(animation + 0x6C) + 0x50 * number, 20), (rd(animation + 0x70) + 4 * number, 1)]);
    }
    let how = byte(at + 0xB1) as u32 | rd(animation + 0x54) << 8;
    checked(c, original, "node", &places, how, |cpu| node(cpu, instance, at, pivot, parent))
}

fn done_checked(c: &mut Call, original: u32) -> u64 {
    let (instance, at, pivot) = (c.ecx, c.arg(0), c.eax);
    let kind = byte(at + 0xB0);
    if !plain(kind) || kind == 0 {
        let r = Regs32 { ecx: c.ecx, edx: c.edx, ebx: c.ebx, esi: c.esi, edi: c.edi };
        return hook::call_regs_eax(c.cpu, original, c.eax, r, &[at]) as u64;
    }
    let places = [(rd(TOP), 12), (rd(rd(instance + 0x48)) + 0x30 * rd(at + 0xAC), 12)];
    checked(c, original, "done", &places, byte(at + 0xB1) as u32, |_| done(instance, at, pivot))
}

/// `WC3RUN_BONES=0`: the game's own; `=check`: both, what differs logged.
pub fn install(cpu: &mut dyn Cpu) {
    match std::env::var("WC3RUN_BONES").unwrap_or_default().as_str() {
        "0" => {}
        "check" => {
            super::put_in(cpu, NODE, &NODE_STARTS, 8, node_checked);
            super::put_in(cpu, DONE, &DONE_STARTS, 4, done_checked);
        }
        _ => super::put_in(cpu, ANIMATE, &ANIMATE_STARTS, 4, animate),
    }
}
