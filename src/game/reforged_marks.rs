//! Reforged's natives of icons on the minimap, effects on command buttons (docs/reforged-api.md).

use crate::cpu::Cpu;
use crate::game::features::Native;

/// Nothing of the last game's carried into the next.
pub fn forget() {}

pub fn install(_cpu: &mut dyn Cpu) {}

pub fn save(_w: &mut Vec<u8>) {}

pub fn load(_cpu: &mut dyn Cpu, _r: &mut jass_vm::vm::saved::Reader) -> Result<(), String> {
    forget();
    Ok(())
}

pub const NATIVES: &[Native] = &[];
