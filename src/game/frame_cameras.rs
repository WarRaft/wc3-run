//! UjAPI's cameras (docs/ujapi.md): what a frame's models are seen by, the
//! engine's own (`HCAMERA`), not the game's. A camera's handle's an agent of
//! the game's (a location, its only use of it), as a list's (`handlelists`);
//! its numbers are ours, written to the engine's as they're set, and go with
//! a save. A frame's is among what the script set of it (`frame_more`).
//!
//! An engine's camera: where it is, what it looks at; its distance, how far
//! and how near it sees; four angles, each with its cosine and sine after it:
//! the picture's made by those, so an angle's set with them.
//!
//! Where ours isn't UjAPI's: a third number set alone is the third (its is the
//! first); a camera destroyed is off its frames, and gives 0 for all.

use super::features::Native;
use super::frames;
use super::handlelists::{live, object};
use super::reforged_abilities::{Id, id_of, rd, wr};
use crate::cpu::{Call, Cpu, Handler};
use crate::hook::{self, Switch};
use jass_vm::vm::saved;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// One made, held (to EAX); let go (fastcall).
const MADE: u32 = 0x6F4E_7C40;
const LET_GO: u32 = 0x6F4C_40A0;
/// A frame's taken in the place of what it has (thiscall: 0 none); where.
const OF_FRAME: u32 = 0x6F60_6850;
const ITS: u32 = 0x140;

const N_LOCATION: u32 = 0x6F3D_03B0;
const N_REMOVE_LOCATION: u32 = 0x6F3C_0DD0;

/// A CSpriteFrame's models drawn (fastcall), its view told by then.
const DRAWN: u32 = 0x6F60_EA80;

/// Where its numbers are: three of each of the first six.
const AT: [u32; NUMBERS] = [
    0x3C, 0x40, 0x44, 0x64, 0x68, 0x6C, 0x114, 0x118, 0x11C, 0x13C, 0x140, 0x144, 0x164, 0x168, 0x16C, 0xEC, 0xF0, 0xF4, 0xAC, 0xCC, 0x8C,
];
const NUMBERS: usize = 21;
const PLACE: usize = 0;
const LOOKS_AT: usize = 3;
const FIELD: usize = 6;
const ROLL: usize = 9;
const ROTATION: usize = 12;
const ATTACK: usize = 15;
const FAR: usize = 18;
const NEAR: usize = 19;
const DISTANCE: usize = 20;

/// Its numbers' bits, the engine's.
struct Camera {
    numbers: [u32; NUMBERS],
    engine: u32,
}

static CAMERAS: Mutex<BTreeMap<Id, Camera>> = Mutex::new(BTreeMap::new());

fn engine(cpu: &mut dyn Cpu) -> u32 {
    hook::call_fast(cpu, MADE, 0, 0, &[])
}

/// A native's argument, a camera of ours there is still.
fn camera(c: &mut Call, n: u32) -> Option<Id> {
    let h = c.arg(n);
    let id = id_of(object(c.cpu, h)?);
    CAMERAS.lock().unwrap().contains_key(&id).then_some(id)
}

/// Whether an object's a camera of ours.
pub(super) fn is_camera(o: u32) -> bool {
    CAMERAS.lock().unwrap().contains_key(&id_of(o))
}

fn create(c: &mut Call) -> u64 {
    let zero = crate::win::heap::alloc(4);
    wr(zero, 0);
    let h = c.cpu.call(N_LOCATION, &[zero, zero]);
    crate::win::heap::free(zero);
    let (Some(o), engine) = (object(c.cpu, h), engine(c.cpu)) else { return 0 };
    if engine != 0 {
        CAMERAS.lock().unwrap().insert(id_of(o), Camera { numbers: AT.map(|at| rd(engine + at)), engine });
    }
    h as u64
}

fn destroy(c: &mut Call) -> u64 {
    if let Some(id) = camera(c, 0) {
        frames::camera_gone(c.cpu, id);
        let gone = CAMERAS.lock().unwrap().remove(&id);
        if let Some(gone) = gone {
            hook::call_fast(c.cpu, LET_GO, gone.engine, 0, &[]);
        }
        let h = c.arg(0);
        c.cpu.call(N_REMOVE_LOCATION, &[h]);
    }
    0
}

fn get<const WHICH: usize>(c: &mut Call) -> u64 {
    camera(c, 0).map_or(0, |id| CAMERAS.lock().unwrap()[&id].numbers[WHICH]) as u64
}

fn set_to<const N: usize>(c: &mut Call, which: usize) -> u64 {
    let Some(id) = camera(c, 0) else { return 0 };
    let to: [u32; N] = std::array::from_fn(|i| rd(c.arg(1 + i as u32)));
    if let Some(k) = CAMERAS.lock().unwrap().get_mut(&id) {
        for (i, v) in to.into_iter().enumerate() {
            k.numbers[which + i] = v;
            wr(k.engine + AT[which + i], v);
        }
    }
    0
}

fn set<const WHICH: usize>(c: &mut Call) -> u64 {
    set_to::<1>(c, WHICH)
}

fn set_all<const WHICH: usize>(c: &mut Call) -> u64 {
    set_to::<3>(c, WHICH)
}

// A frame's.

/// The models of a frame with a camera of ours are over the world, as the
/// interface is: the world's depth isn't theirs (UjAPI clears it too). Off
/// till a frame's given one.
static DRAWING: Mutex<Option<Switch>> = Mutex::new(None);

fn draw_over(cpu: &mut dyn Cpu) {
    if DRAWING.lock().unwrap().is_some() {
        return;
    }
    let original = Arc::new(AtomicU32::new(0));
    let o = original.clone();
    let handler: Handler = Arc::new(move |c: &mut Call| {
        let f = c.ecx;
        if of(f).is_some() {
            crate::win::d3d8::device::clear_depth();
        }
        hook::call_fast(c.cpu, o.load(Ordering::Relaxed), f, 0, &[]) as u64
    });
    match hook::switchable(cpu, DRAWN, 0, handler, false) {
        Ok(s) => {
            original.store(s.original, Ordering::Relaxed);
            *DRAWING.lock().unwrap() = Some(s);
        }
        Err(e) => log::error!("frames' cameras: the hook at {DRAWN:#x}: {e}"),
    }
}

fn switch(on: bool) {
    if let Some(s) = &*DRAWING.lock().unwrap() {
        hook::set_switch(s, on);
    }
}

/// A frame (the game's) given a camera: none of ours, its own away.
pub(super) fn put(cpu: &mut dyn Cpu, f: u32, id: Id) {
    let engine = CAMERAS.lock().unwrap().get(&id).map_or(0, |k| k.engine);
    hook::call_fast(cpu, OF_FRAME, f, 0, &[engine]);
    if engine != 0 {
        draw_over(cpu);
        switch(true);
    }
}

/// The camera of ours a frame has now: not one of its model's.
pub(super) fn of(f: u32) -> Option<Id> {
    let engine = Some(rd(f + ITS)).filter(|&e| e != 0)?;
    CAMERAS.lock().unwrap().iter().find(|(_, k)| k.engine == engine).map(|(id, _)| *id)
}

fn of_frame(c: &mut Call) -> u64 {
    let h = c.arg(0);
    frames::settle(c.cpu);
    let Some((f, true)) = frames::frame(c.cpu, h) else { return 0 };
    let o = of(f).and_then(live);
    super::handlelists::handle(c.cpu, o)
}

/// (None: its own away too.)
fn set_of_frame(c: &mut Call) -> u64 {
    let (f, id) = (c.arg(0), camera(c, 1).unwrap_or_default());
    frames::set_camera(c.cpu, f, id);
    0
}

/// Another game: nothing kept.
pub fn forget() {
    CAMERAS.lock().unwrap().clear();
    switch(false);
}

pub fn save(w: &mut Vec<u8>) {
    let all = CAMERAS.lock().unwrap();
    saved::u32(w, all.len() as u32);
    for (id, k) in all.iter() {
        for v in [id.0, id.1].into_iter().chain(k.numbers) {
            saved::u32(w, v);
        }
    }
}

pub fn load(cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    for _ in 0..r.u32()? {
        let id = (r.u32()?, r.u32()?);
        let mut numbers = [0; NUMBERS];
        for v in &mut numbers {
            *v = r.u32()?;
        }
        let engine = engine(cpu);
        if engine != 0 {
            AT.iter().zip(numbers).for_each(|(at, v)| wr(engine + at, v));
            CAMERAS.lock().unwrap().insert(id, Camera { numbers, engine });
        }
    }
    Ok(())
}

macro_rules! natives {
    ($($three:literal $at:expr;)+ | $($one:literal $which:expr;)+) => {
        &[
            &[
                Native { name: "CameraCreate", signature: "()Hcamerahandle;", handler: create },
                Native { name: "CameraDestroy", signature: "(Hcamerahandle;)V", handler: destroy },
                Native { name: "GetFrameCamera", signature: "(Hframehandle;)Hcamerahandle;", handler: of_frame },
                Native { name: "SetFrameCamera", signature: "(Hframehandle;Hcamerahandle;)V", handler: set_of_frame },
            ],
            $(&[
                Native { name: concat!("CameraSet", $three), signature: "(Hcamerahandle;RRR)V", handler: set_all::<{ $at }> },
                Native { name: concat!("CameraGet", $three, "X"), signature: "(Hcamerahandle;)R", handler: get::<{ $at }> },
                Native { name: concat!("CameraSet", $three, "X"), signature: "(Hcamerahandle;R)V", handler: set::<{ $at }> },
                Native { name: concat!("CameraGet", $three, "Y"), signature: "(Hcamerahandle;)R", handler: get::<{ $at + 1 }> },
                Native { name: concat!("CameraSet", $three, "Y"), signature: "(Hcamerahandle;R)V", handler: set::<{ $at + 1 }> },
                Native { name: concat!("CameraGet", $three, "Z"), signature: "(Hcamerahandle;)R", handler: get::<{ $at + 2 }> },
                Native { name: concat!("CameraSet", $three, "Z"), signature: "(Hcamerahandle;R)V", handler: set::<{ $at + 2 }> },
            ],)+
            $(&[
                Native { name: concat!("CameraGet", $one), signature: "(Hcamerahandle;)R", handler: get::<{ $which }> },
                Native { name: concat!("CameraSet", $one), signature: "(Hcamerahandle;R)V", handler: set::<{ $which }> },
            ],)+
        ]
    };
}

pub const NATIVES: &[&[Native]] = natives! {
    "Position" PLACE;
    "TargetPosition" LOOKS_AT;
    "FieldOfView" FIELD;
    "Roll" ROLL;
    "Rotation" ROTATION;
    "AngleOfAttack" ATTACK;
    |
    "FarZ" FAR;
    "NearZ" NEAR;
    "Distance" DISTANCE;
};

#[cfg(test)]
#[path = "frame_cameras.test.rs"]
mod tests;
