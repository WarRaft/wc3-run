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

pub const GET_RANDOM_INT: Replacement = Replacement { eax: false,
    name: "GetRandomInt",
    at: 0x6F3B_3560,
    // mov eax, [esp+8]; push edi; mov edi, [esp+8]; cmp edi, eax
    starts: &[0x8B, 0x44, 0x24, 0x08, 0x57, 0x8B, 0x7C, 0x24, 0x08, 0x3B, 0xF8],
    pop: 0,
    handler: get_random_int_native,
    check: Some(check),
};

// Natives of reals: the software floats (`softfloat`), constants Game.dll
// computes as it starts read where it keeps them.

use super::softfloat as sf;

const DEG2RAD: u32 = 0x6FAA_E5E8;
const RAD2DEG: u32 = 0x6FAA_E60C;
/// 0.0, the natives' zero.
const ZERO: u32 = 0x6FAA_E470;
/// How near zero SquareRoot's argument is zero.
const SQRT_EPSILON: u32 = 0x6FAA_E47C;
/// How near GetRandomReal's bounds are the same.
const RANDOM_EPSILON: u32 = 0x6FAA_E614;
/// What [1, 2) is moved by to [0, 1) (-1.0).
const RANDOM_OFFSET: u32 = 0x6FAA_E464;

fn rd(p: u32) -> u32 {
    unsafe { mem::read_u32(p) }
}

/// x87's comparison of two floats (fcompp): a > b, false if unordered.
fn gt(a: u32, b: u32) -> bool {
    f32::from_bits(a) > f32::from_bits(b)
}

pub fn square_root(x: u32) -> u32 {
    let zero = rd(ZERO);
    if gt(rd(SQRT_EPSILON), sf::sub(x, zero) & 0x7FFF_FFFF) || gt(zero, x) {
        return zero;
    }
    sf::sqrt(x)
}

/// GetRandomReal(lo, hi): lo when they're within an epsilon; else lo
/// plus the range times a random fraction (the range |hi - lo|, so with lo
/// > hi the result runs from lo up: the game's own way).
pub fn get_random_real(lo: u32, hi: u32, generator: u32) -> u32 {
    if gt(rd(RANDOM_EPSILON), sf::sub(lo, hi) & 0x7FFF_FFFF) {
        return lo;
    }
    let range = if gt(lo, hi) { sf::sub(lo, hi) } else { sf::sub(hi, lo) };
    let (v, o) = super::random::step(rd(generator), rd(generator + 4));
    unsafe {
        mem::write_u32(generator, v);
        mem::write_u32(generator + 4, o);
    }
    let fraction = sf::add(v & 0x7F_FFFF | 0x3F80_0000, rd(RANDOM_OFFSET));
    sf::add(lo, sf::mul(range, fraction))
}

fn r(c: &Call, i: u32) -> u32 {
    rd(c.arg(i))
}

fn deg2rad_n(c: &mut Call) -> u64 {
    sf::mul(r(c, 0), rd(DEG2RAD)) as u64
}
fn rad2deg_n(c: &mut Call) -> u64 {
    sf::mul(r(c, 0), rd(RAD2DEG)) as u64
}
fn sin_n(c: &mut Call) -> u64 {
    sf::sin(r(c, 0)) as u64
}
fn cos_n(c: &mut Call) -> u64 {
    sf::cos(r(c, 0)) as u64
}
fn tan_n(c: &mut Call) -> u64 {
    sf::tan(r(c, 0)) as u64
}
fn square_root_n(c: &mut Call) -> u64 {
    square_root(r(c, 0)) as u64
}
fn i2r_n(c: &mut Call) -> u64 {
    sf::from_int(c.arg(0)) as u64
}
fn r2i_n(c: &mut Call) -> u64 {
    sf::to_int_saturated(r(c, 0)) as u64
}
fn get_random_real_n(c: &mut Call) -> u64 {
    get_random_real(r(c, 0), r(c, 1), rd(G_RANDOM)) as u64
}

/// Reals to try: any bits, and ones of a game's sizes.
fn next(seed: &mut u64) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed as u32
}
fn real(seed: &mut u64, i: usize) -> u32 {
    let b = next(seed);
    match i % 4 {
        0 => b,
        1 => sf::from_int((b as i32 >> (b % 24)) as u32),
        _ => (b & 0x8000_0000) | (0x60 + (b >> 8) % 0x40) << 23 | (next(seed) & 0x7F_FFFF),
    }
}

const NATIVE_N: usize = 200_000;

/// A native of (R)R or (I)R or (R)I: the original and ours on the same
/// argument (a real by a pointer).
fn check_one(cpu: &mut dyn Cpu, at: u32, int_arg: bool, ours: fn(u32) -> u32) -> Result<usize, String> {
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let mut seed = 0xC0FF_EE00_1234_5678 ^ at as u64;
    let mut res = Ok(NATIVE_N);
    for i in 0..NATIVE_N {
        let x = real(&mut seed, i);
        let arg = if int_arg { x } else { page };
        unsafe { mem::write_u32(page, x) };
        let theirs = cpu.call(at, &[arg]);
        if theirs != ours(x) {
            res = Err(format!("{x:#010x}: the original {theirs:#010x}, ours {:#010x}", ours(x)));
            break;
        }
    }
    mem::unmap(page);
    res
}

macro_rules! real_native {
    ($konst:ident, $name:literal, $at:literal, $starts:expr, $handler:ident, $check:ident, $int:literal, $ours:expr) => {
        fn $check(c: &mut dyn Cpu) -> Result<usize, String> {
            sf::with_sine_scale(|| check_one(c, $konst.at, $int, $ours))
        }
        pub const $konst: Replacement = Replacement { eax: false,
            name: $name,
            at: $at,
            starts: $starts,
            pop: 0,
            handler: $handler,
            check: Some($check),
        };
    };
}

// push ecx; mov edx, [esp+8]; push DEG2RAD
real_native!(DEG2RAD_N, "Deg2Rad", 0x6F3B_29D0, &[0x51, 0x8B, 0x54, 0x24, 0x08, 0x68, 0xE8, 0xE5, 0xAA, 0x6F], deg2rad_n, check_deg2rad, false, |x| sf::mul(x, rd(DEG2RAD)));
real_native!(RAD2DEG_N, "Rad2Deg", 0x6F3B_29F0, &[0x51, 0x8B, 0x54, 0x24, 0x08, 0x68, 0x0C, 0xE6, 0xAA, 0x6F], rad2deg_n, check_rad2deg, false, |x| sf::mul(x, rd(RAD2DEG)));
// push ecx; mov edx, [esp+8]; lea ecx, [esp]; call SoftFloat_Sin
real_native!(SIN_N, "Sin", 0x6F3B_2A10, &[0x51, 0x8B, 0x54, 0x24, 0x08, 0x8D, 0x0C, 0x24, 0xE8, 0x03, 0xCE, 0x33, 0x00], sin_n, check_sin, false, sf::sin);
real_native!(COS_N, "Cos", 0x6F3B_2A30, &[0x51, 0x8B, 0x54, 0x24, 0x08, 0x8D, 0x0C, 0x24, 0xE8, 0x93, 0xCE, 0x33, 0x00], cos_n, check_cos, false, sf::cos);
real_native!(TAN_N, "Tan", 0x6F3B_2A50, &[0x51, 0x8B, 0x54, 0x24, 0x08, 0x8D, 0x0C, 0x24, 0xE8, 0xE3, 0xD6, 0x33, 0x00], tan_n, check_tan, false, sf::tan);
// push ecx; push esi; mov esi, [esp+0xc]; push ZERO
real_native!(SQUARE_ROOT_N, "SquareRoot", 0x6F3B_2BA0, &[0x51, 0x56, 0x8B, 0x74, 0x24, 0x0C, 0x68, 0x70, 0xE4, 0xAA, 0x6F], square_root_n, check_square_root, false, square_root);
// push ecx; mov edx, [esp+8]; lea ecx, [esp]; call SoftFloat_FromInt
real_native!(I2R_N, "I2R", 0x6F3B_2CC0, &[0x51, 0x8B, 0x54, 0x24, 0x08, 0x8D, 0x0C, 0x24, 0xE8, 0x83, 0xC6, 0x33, 0x00], i2r_n, check_i2r, true, sf::from_int);
// mov ecx, [esp+4]; jmp SoftFloat_ToIntSaturated
real_native!(R2I_N, "R2I", 0x6F3B_2CE0, &[0x8B, 0x4C, 0x24, 0x04, 0xE9, 0x87, 0xBF, 0x33, 0x00], r2i_n, check_r2i, false, sf::to_int_saturated);

fn check_get_random_real(cpu: &mut dyn Cpu) -> Result<usize, String> {
    let f = |p| f32::from_bits(rd(p));
    log::info!(
        "constants: Deg2Rad {} Rad2Deg {} zero {} sqrt eps {} random eps {} offset {} sine scale {}",
        f(DEG2RAD), f(RAD2DEG), f(ZERO), f(SQRT_EPSILON), f(RANDOM_EPSILON), f(RANDOM_OFFSET), f(0x6FAD_A910)
    );
    let page = mem::map(0, 0x1000, false).map_err(|e| e.to_string())?;
    let (generator, pa, pb) = (page, page + 0x100, page + 0x104);
    let old = rd(G_RANDOM);
    unsafe {
        mem::write_u32(generator, 0x0BAD_F00D);
        mem::write_u32(generator + 4, 0x1C_30_50_20);
        mem::write_u32(G_RANDOM, generator);
    }
    let mut seed = 0xFEED_FACE_0000_0001u64;
    let mut res = Ok(NATIVE_N);
    for i in 0..NATIVE_N {
        let lo = real(&mut seed, i);
        let hi = if i % 5 == 0 { lo ^ (next(&mut seed) & 0xF) } else { real(&mut seed, i + 1) };
        unsafe {
            mem::write_u32(pa, lo);
            mem::write_u32(pb, hi);
        }
        let s = (rd(generator), rd(generator + 4));
        let theirs = cpu.call(GET_RANDOM_REAL_N.at, &[pa, pb]);
        let after = (rd(generator), rd(generator + 4));
        unsafe {
            mem::write_u32(generator, s.0);
            mem::write_u32(generator + 4, s.1);
        }
        let ours = get_random_real(lo, hi, generator);
        let ours_after = (rd(generator), rd(generator + 4));
        if theirs != ours || after != ours_after {
            res = Err(format!("GetRandomReal({lo:#010x}, {hi:#010x}): the original {theirs:#010x} then {after:x?}, ours {ours:#010x} then {ours_after:x?}"));
            break;
        }
    }
    unsafe { mem::write_u32(G_RANDOM, old) };
    mem::unmap(page);
    res
}

pub const GET_RANDOM_REAL_N: Replacement = Replacement { eax: false,
    name: "GetRandomReal",
    at: 0x6F3B_35A0,
    // sub esp, 0x14; push esi; mov esi, [esp+0x1c]; push edi
    starts: &[0x83, 0xEC, 0x14, 0x56, 0x8B, 0x74, 0x24, 0x1C, 0x57],
    pop: 0,
    handler: get_random_real_n,
    check: Some(check_get_random_real),
};
