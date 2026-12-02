//! Which of its models the game draws. Two tests, both by the model's
//! position, and a model failing either isn't drawn, nor its shadow:
//!
//! - A widget's position in the rectangle of the ground the camera sees
//!   (the world's frame +0x38e920: the box of the camera's eight corners,
//!   the far ones brought down to the ground, +0x38b890). It's wide (the
//!   camera's place to beyond the top of the picture): not what makes
//!   models pop (widened by 2000, nothing more drawn).
//! - A model instance's sphere against the picture's six planes (+0x50bbd0
//!   and two like it: the sphere, +0x509260, put in the world, then
//!   +0x7b7510 with the planes at +0xacbc00). The sphere is its current
//!   sequence's (from the model's extents), else the model's.
//!
//! What pops at the edges: the shadows of models out of the picture (the
//! trees to its side, their shadows over the ground in it, not drawn), and
//! models whose current sequence has extents too small (Hive's answer:
//! recalculate the model's extents; ours: never change models). So ours:
//! the sphere every sequence's and the model's together, and a model is
//! tested with the way its shadow falls (a capsule from it along the sun
//! as far as a shadow of its height reaches the ground) when we draw
//! shadows. The camera is each player's own: nothing of the game's state.

use crate::cpu::{Call, Cpu};
use crate::{hook, mem};
use std::sync::Arc;

/// Game.dll's: a model's sphere for culling (EBX the instance, EDI the
/// model, ESI where it goes: the centre, the radius): its sequence's (the
/// model +0x38, 0x28 bytes each, the sphere at +0x18; +0x34 how many), else
/// the model's (+0x20).
const SPHERE: u32 = 0x6F50_9260;
const SPHERE_STARTS: [u8; 7] = [0x51, 0x83, 0x7F, 0x34, 0x00, 0x74, 0x48];
/// Game.dll's: a sphere in the picture (ECX the centre, EDX six planes:
/// the normal, out of the picture, and the distance; the stack the radius;
/// pops 4): 1 if it's in no plane's outside by more than its radius.
const IN_VIEW: u32 = 0x6F7B_7510;
const IN_VIEW_STARTS: [u8; 7] = [0x83, 0xEC, 0x10, 0xD9, 0x01, 0x56, 0xD9];

fn float(a: u32) -> f32 {
    f32::from_bits(unsafe { mem::read_u32(a) })
}

fn sphere_at(a: u32) -> [f32; 4] {
    [float(a), float(a + 4), float(a + 8), float(a + 12)]
}

/// Two spheres' enclosing one.
fn enclose(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len + b[3] <= a[3] {
        return a;
    }
    if len + a[3] <= b[3] {
        return b;
    }
    let r = (len + a[3] + b[3]) / 2.0;
    let t = (r - a[3]) / len;
    [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t, r]
}

/// The model's sphere: its own and every sequence's together.
fn sphere(c: &mut Call) -> u64 {
    let model = c.edi;
    let mut s = sphere_at(model + 0x20);
    let (n, seqs) = unsafe { (mem::read_u32(model + 0x34), mem::read_u32(model + 0x38)) };
    if seqs != 0 {
        for i in 0..n {
            let q = sphere_at(seqs + 0x28 * i + 0x18);
            if q[3] > 0.0 && q.iter().all(|v| v.is_finite()) {
                s = if s[3] > 0.0 { enclose(s, q) } else { q };
            }
        }
    }
    let bytes: Vec<u8> = s.iter().flat_map(|v| v.to_le_bytes()).collect();
    unsafe { mem::write(c.esi, &bytes) };
    0
}

/// The sphere at `c` (radius `r`), or its shadow, in the picture.
fn in_view(c: &mut Call) -> u64 {
    let (centre, planes, r) = (c.ecx, c.edx, f32::from_bits(c.arg(0)));
    let a = [float(centre), float(centre + 4), float(centre + 8)];
    // Where the shadow of something 2r high ends: from it along the sun
    // until it has come down 2r (a low sun: at most 8 times as far).
    let b = crate::win::d3d8::shadows_fall()
        .and_then(|l| {
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            let l = l.map(|x| x / n);
            (l[2] < -0.1).then(|| {
                let t = (2.0 * r / -l[2]).min(16.0 * r);
                [a[0] + l[0] * t, a[1] + l[1] * t, a[2] + l[2] * t]
            })
        })
        .unwrap_or(a);
    let outside = (0..6).any(|i| {
        let p = sphere_at(planes + 16 * i);
        let d = |q: [f32; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2] + p[3];
        d(a).min(d(b)) - r > 0.0
    });
    (!outside) as u64
}

pub fn install(cpu: &mut dyn Cpu) {
    let hooks: [(u32, &[u8], u16, fn(&mut Call) -> u64); 2] = [(SPHERE, &SPHERE_STARTS, 0, sphere), (IN_VIEW, &IN_VIEW_STARTS, 4, in_view)];
    for (at, starts, pop, f) in hooks {
        if unsafe { mem::slice(at, starts.len() as u32) } != starts {
            log::error!("view: Game.dll's {at:#x} isn't what's expected");
            continue;
        }
        if let Err(e) = hook::replace(cpu, at, pop, Arc::new(f)) {
            log::error!("view: {at:#x}: {e}");
        }
    }
}
