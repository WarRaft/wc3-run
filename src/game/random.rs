//! The game's random numbers (what GetRandomInt, GetRandomReal and the
//! simulation draw from): game.dll 1.26a +0x11390, a method of the
//! generator (the one at [0x6fab73d8] and others).
//!
//! The state: the value, then four byte offsets into a table of words in
//! Game.dll's data (0x6f953650). A step moves each offset back (by 4, 12,
//! 24, 28 bytes; past 0 it wraps by the length of its part: 0xbc, 0xd4,
//! 0xec, 0xf4), takes the four words there, rotates three of them (by 1,
//! 2, 3), and adds their xor to the value: the value returned.

use super::Replacement;
use crate::cpu::{Call, Cpu};
use crate::{hook, mem};

const TABLE: u32 = 0x6F95_3650;

/// One step on a generator's state (value, offsets); the new state.
pub fn step(value: u32, offsets: u32) -> (u32, u32) {
    step_with(value, offsets, |o| unsafe { mem::read_u32(TABLE + o) })
}

/// The step with the table's words from `t` (a byte offset into it): the
/// guest's, or a test's (tests/matching.rs: against the byte-matched
/// original, matching/src/random.cpp).
pub fn step_with(value: u32, offsets: u32, t: impl Fn(u32) -> u32) -> (u32, u32) {
    let back = |o: u32, by: i32, wrap: i32| {
        let v = o as i32 - by;
        (if v < 0 { v + wrap } else { v }) as u32
    };
    let d = back(offsets >> 24, 4, 0xBC);
    let c = back(offsets >> 16 & 0xFF, 0xC, 0xD4);
    let p = back(offsets >> 8 & 0xFF, 0x18, 0xEC);
    let q = back(offsets & 0xFF, 0x1C, 0xF4);
    let mix = t(p).rotate_left(3) ^ t(c).rotate_left(2) ^ t(q) ^ t(d).rotate_left(1);
    (value.wrapping_add(mix), d << 24 | c << 16 | p << 8 | q)
}

fn next(c: &mut Call) -> u64 {
    let this = c.ecx;
    let (v, o) = unsafe { step(mem::read_u32(this), mem::read_u32(this + 4)) };
    unsafe {
        mem::write_u32(this, v);
        mem::write_u32(this + 4, o);
    }
    v as u64
}

/// The original and ours from the same states (the offsets as the game
/// keeps them: multiples of 4 below each part's length, and any).
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let state = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut seed = 0x1234_5678u64;
    let mut rand = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as u32
    };
    let n = 100_000;
    for i in 0..n {
        let (v, o) = (rand(), rand());
        // Offsets the game can have: multiples of 4 within each part.
        let o = ((o >> 24) % 47 * 4) << 24 | ((o >> 16 & 0xFF) % 53 * 4) << 16 | ((o >> 8 & 0xFF) % 59 * 4) << 8 | ((o & 0xFF) % 61 * 4);
        unsafe {
            mem::write_u32(state, v);
            mem::write_u32(state + 4, o);
        }
        let r = hook::call_this(cpu, NEXT.at, state);
        let theirs = unsafe { (mem::read_u32(state), mem::read_u32(state + 4)) };
        let ours = step(v, o);
        if theirs != ours || r != ours.0 {
            return Err(format!("state {v:#x} {o:#010x} (input {i}): the original {theirs:x?} returning {r:#x}, ours {ours:x?}"));
        }
    }
    mem::unmap(state);
    Ok(n)
}

pub const NEXT: Replacement = Replacement { eax: false,
    name: "random number",
    at: 0x6F01_1390,
    // sub esp, 8; mov eax, [ecx]; push ebx; mov ebx, [ecx+4]
    starts: &[0x83, 0xEC, 0x08, 0x8B, 0x01, 0x53, 0x8B, 0x59, 0x04],
    pop: 0,
    handler: next,
    check: Some(check),
};
