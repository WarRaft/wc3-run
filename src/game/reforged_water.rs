//! Reforged's natives of its HD water, on 1.26a's (docs/reforged-api.md).
//! What they set is kept here, saved, and drawn by `d3d8::water_look`.
//! World Editor writes `SetHDWaterParamsEx` in every map's `main`: with its
//! first values the picture is the game's, to the pixel. Drawing alone: a
//! player's own.

use crate::cpu::{Call, Cpu};
use crate::game::features::Native;
use crate::win::d3d8::water_look::{self, Look};
use jass_vm::vm::saved;
use std::sync::Mutex;

static KEPT: Mutex<Look> = Mutex::new(Look::NEW);

fn change(f: impl FnOnce(&mut Look)) -> u64 {
    let look = {
        let mut k = KEPT.lock().unwrap();
        f(&mut k);
        *k
    };
    water_look::set(look);
    0
}

fn int(c: &Call, n: u32, most: i32) -> u8 {
    (c.arg(n) as i32).clamp(0, most) as u8
}

fn percent(c: &Call, n: u32) -> u8 {
    int(c, n, 100)
}

fn colour(c: &Call) -> [u8; 3] {
    std::array::from_fn(|n| int(c, n as u32, 255))
}

fn set_colour(c: &mut Call) -> u64 {
    change(|l| l.colour = colour(c))
}

fn set_override(c: &mut Call) -> u64 {
    change(|l| l.coloured = c.arg(0) != 0)
}

fn set_displacement(c: &mut Call) -> u64 {
    change(|l| l.displacement = percent(c, 0))
}

fn set_least(c: &mut Call) -> u64 {
    change(|l| l.least = percent(c, 0))
}

fn set_most(c: &mut Call) -> u64 {
    change(|l| l.most = percent(c, 0))
}

fn set_reflectivity(c: &mut Call) -> u64 {
    change(|l| l.reflectivity = percent(c, 0))
}

fn set_emissivity(c: &mut Call) -> u64 {
    change(|l| l.emissivity = percent(c, 0))
}

fn set_softness(c: &mut Call) -> u64 {
    change(|l| l.softness = percent(c, 0))
}

fn set_waves(c: &mut Call) -> u64 {
    change(|l| l.waves = percent(c, 0))
}

fn set_environment(c: &mut Call) -> u64 {
    change(|l| l.environment = percent(c, 0))
}

/// All but the environment's.
fn params(c: &Call, l: &mut Look) {
    *l = Look {
        colour: colour(c),
        coloured: c.arg(3) != 0,
        displacement: percent(c, 4),
        least: percent(c, 5),
        most: percent(c, 6),
        reflectivity: percent(c, 7),
        emissivity: percent(c, 8),
        softness: percent(c, 9),
        waves: percent(c, 10),
        environment: l.environment,
    };
}

fn set_params(c: &mut Call) -> u64 {
    change(|l| params(c, l))
}

fn set_params_ex(c: &mut Call) -> u64 {
    change(|l| {
        params(c, l);
        l.environment = percent(c, 11);
    })
}

/// Nothing of the last game's carried into the next.
pub fn forget() {
    change(|l| *l = Look::NEW);
}

pub fn install(_cpu: &mut dyn Cpu) {}

pub fn save(w: &mut Vec<u8>) {
    for v in KEPT.lock().unwrap().numbers() {
        saved::u32(w, v as u32);
    }
}

pub fn load(_cpu: &mut dyn Cpu, r: &mut saved::Reader) -> Result<(), String> {
    forget();
    let mut v = Look::NEW.numbers();
    for v in &mut v {
        *v = r.u32()?.min(255) as u8;
    }
    change(|l| *l = Look::of(v));
    Ok(())
}

pub const NATIVES: &[Native] = &[
    Native { name: "BlzSetHDWaterColor", signature: "(III)V", handler: set_colour },
    Native { name: "BlzSetHDWaterColorOverride", signature: "(B)V", handler: set_override },
    Native { name: "BlzSetHDWaterEdgeSoftness", signature: "(I)V", handler: set_softness },
    Native { name: "BlzSetHDWaterEmissivity", signature: "(I)V", handler: set_emissivity },
    Native { name: "BlzSetHDWaterEnvMapStrength", signature: "(I)V", handler: set_environment },
    Native { name: "BlzSetHDWaterMaxOpacity", signature: "(I)V", handler: set_most },
    Native { name: "BlzSetHDWaterMinOpacity", signature: "(I)V", handler: set_least },
    Native { name: "BlzSetHDWaterReflectivity", signature: "(I)V", handler: set_reflectivity },
    Native { name: "BlzSetHDWaterVertexDisplacement", signature: "(I)V", handler: set_displacement },
    Native { name: "BlzSetHDWaterWaveStrength", signature: "(I)V", handler: set_waves },
    Native { name: "SetHDWaterParams", signature: "(IIIBIIIIIII)V", handler: set_params },
    Native { name: "SetHDWaterParamsEx", signature: "(IIIBIIIIIIII)V", handler: set_params_ex },
];
