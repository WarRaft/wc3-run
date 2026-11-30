//! JASS natives (common.j's), in Rust. A native is cdecl: integers and
//! handles as words, reals as pointers to floats, a real returned as a
//! float's bits in EAX.

use super::{random, Replacement};
use crate::cpu::{Call, Cpu};
use crate::mem;

/// g_Random: the generator GetRandomInt draws from.
const G_RANDOM: u32 = 0x6FAB_73D8;

/// GetRandomInt(lo, hi): lo when they're the same; else lo plus the high
/// word of a random number times the range (|hi - lo| + 1). With lo > hi
/// the result runs from lo up (the game's own way, kept).
pub fn get_random_int(lo: i32, hi: i32, generator: u32) -> i32 {
    if lo == hi {
        return lo;
    }
    let range = if lo <= hi { hi.wrapping_sub(lo).wrapping_add(1) } else { lo.wrapping_sub(hi).wrapping_add(1) } as u32;
    let (v, o) = unsafe { random::step(mem::read_u32(generator), mem::read_u32(generator + 4)) };
    unsafe {
        mem::write_u32(generator, v);
        mem::write_u32(generator + 4, o);
    }
    lo.wrapping_add(((v as u64 * range as u64) >> 32) as i32)
}

fn get_random_int_native(c: &mut Call) -> u64 {
    let g = unsafe { mem::read_u32(G_RANDOM) };
    get_random_int(c.arg(0) as i32, c.arg(1) as i32, g) as u32 as u64
}

/// The original and ours from the same generator state on the same
/// arguments (small and large ranges, either order, equal).
fn check(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let generator = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    // A generator of ours put in for the check (g_Random may not be made
    // yet), the global given back after.
    let old = unsafe { mem::read_u32(G_RANDOM) };
    unsafe {
        mem::write_u32(generator, 0x1234_5678);
        mem::write_u32(generator + 4, 0x2C_50_40_10);
        mem::write_u32(G_RANDOM, generator);
    }
    let mut seed = 0x9E37_79B9u64;
    let mut rand = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as u32
    };
    let n = 20_000;
    let mut r = Ok(n);
    for i in 0..n {
        let (lo, hi) = match i % 4 {
            0 => ((rand() % 100) as i32, (rand() % 100) as i32),
            1 => (rand() as i32, rand() as i32),
            2 => (-((rand() % 1000) as i32), (rand() % 1000) as i32),
            _ => {
                let v = rand() as i32;
                (v, v)
            }
        };
        let s = unsafe { (mem::read_u32(generator), mem::read_u32(generator + 4)) };
        let theirs = cpu.call(GET_RANDOM_INT.at, &[lo as u32, hi as u32]) as i32;
        let after = unsafe { (mem::read_u32(generator), mem::read_u32(generator + 4)) };
        unsafe {
            mem::write_u32(generator, s.0);
            mem::write_u32(generator + 4, s.1);
        }
        let ours = get_random_int(lo, hi, generator);
        let ours_after = unsafe { (mem::read_u32(generator), mem::read_u32(generator + 4)) };
        if theirs != ours || after != ours_after {
            r = Err(format!("GetRandomInt({lo}, {hi}) from {s:x?}: the original {theirs} then {after:x?}, ours {ours} then {ours_after:x?}"));
            break;
        }
    }
    unsafe { mem::write_u32(G_RANDOM, old) };
    mem::unmap(generator);
    r
}

pub const GET_RANDOM_INT: Replacement = Replacement {
    name: "GetRandomInt",
    at: 0x6F3B_3560,
    // mov eax, [esp+8]; push edi; mov edi, [esp+8]; cmp edi, eax
    starts: &[0x8B, 0x44, 0x24, 0x08, 0x57, 0x8B, 0x7C, 0x24, 0x08, 0x3B, 0xF8],
    pop: 0,
    handler: get_random_int_native,
    check: Some(check),
};
