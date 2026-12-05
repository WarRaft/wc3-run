//! The Rust replacements against Game.dll's functions matched byte for
//! byte (matching/src: the original's own code, written again and compiled
//! by its compiler to the same bytes), here built for the host: the same on
//! many inputs is the Rust the same as the original, hidden paths and all.

unsafe extern "C" {
    fn matched_random_next(state: *mut u32, table: *const u8) -> u32;
    fn matched_reciprocal(a: u32, table: *const u32) -> u32;
    fn matched_from_int(v: i32) -> u32;
    fn matched_trunc(a: u32) -> u32;
    fn matched_int_pow(b: i32, e: u32) -> i32;
    fn matched_clz(x: u32) -> i32;
    fn matched_to_int_saturated(a: u32) -> i32;
    fn matched_to_int(a: u32) -> i32;
    fn matched_isqrt(v: u32) -> u32;
    fn matched_mul(a: u32, b: u32) -> u32;
    fn matched_div(a: u32, b: u32, table: *const u32) -> u32;
    fn matched_add(a: u32, b: u32) -> u32;
    fn matched_sub(a: u32, b: u32) -> u32;
    fn matched_frac(a: u32) -> u32;
}

/// Game.dll's reciprocal table (1025 entries at +0x9774c8), when the game
/// is here (`WC3_GAME`, else the usual folder); random entries else (the
/// arithmetic checked all the same).
fn reciprocal_table(seed: &mut u64) -> Vec<u32> {
    let game = std::env::var("WC3_GAME").unwrap_or_else(|_| "/Volumes/TrascendSSD/Warcraft III (Vanilla)/Warcraft III 1.26a Full (EN)".into());
    if let Ok(dll) = std::fs::read(std::path::Path::new(&game).join("game.dll")) {
        let pe = u32::from_le_bytes(dll[0x3c..0x40].try_into().unwrap()) as usize;
        let sections = u16::from_le_bytes(dll[pe + 6..pe + 8].try_into().unwrap()) as usize;
        let opt = u16::from_le_bytes(dll[pe + 20..pe + 22].try_into().unwrap()) as usize;
        let rva = 0x9774c8u32;
        for k in 0..sections {
            let h = pe + 24 + opt + 40 * k;
            let r = |o: usize| u32::from_le_bytes(dll[h + o..h + o + 4].try_into().unwrap());
            let (va, size, raw) = (r(12), r(16), r(20));
            if (va..va + size).contains(&rva) {
                let at = (raw + rva - va) as usize;
                return (0..1025).map(|i| u32::from_le_bytes(dll[at + 4 * i..at + 4 * i + 4].try_into().unwrap())).collect();
            }
        }
    }
    (0..1025).map(|_| xorshift(seed) as u32).collect()
}

#[test]
fn software_floats_are_the_matched_ones() {
    use wc3_run::game::{softfloat, softmath, strings};
    let mut seed = 0x0F1E_2D3C_4B5A_6978u64;
    let table = reciprocal_table(&mut seed);
    // Edges too: zero, signs, the exponent's ends, the mantissa's.
    let edges = [0u32, 1, 0x4EFF_FFFF, 0x4F00_0000, 0xCF00_0000, 0xCF00_0001, 0x3F7F_FFFF, 0x7F_FFFF, 0x80_0000, 0x3F80_0000, 0x7F7F_FFFF, 0x7F80_0000, 0x8000_0000, 0xFFFF_FFFF, 0x4B00_0000, 0x4AFF_FFFF];
    for i in 0..4_000_000u32 {
        let a = if (i as usize) < edges.len() { edges[i as usize] } else { xorshift(&mut seed) as u32 };
        let theirs = unsafe { matched_reciprocal(a, table.as_ptr()) };
        assert_eq!(softfloat::reciprocal_with(a, |k| table[k as usize]), theirs, "reciprocal {a:#x}");
        assert_eq!(softfloat::from_int(a), unsafe { matched_from_int(a as i32) }, "from_int {a:#x}");
        assert_eq!(softmath::trunc(a), unsafe { matched_trunc(a) }, "trunc {a:#x}");
        let e = a >> 27;
        assert_eq!(strings::ipow(a, e) as i32, unsafe { matched_int_pow(a as i32, e) }, "ipow {a:#x} {e}");
        assert_eq!(a.leading_zeros() as i32, unsafe { matched_clz(a) }, "clz {a:#x}");
        assert_eq!(softfloat::to_int(a) as i32, unsafe { matched_to_int(a) }, "to_int {a:#x}");
        assert_eq!(softfloat::isqrt(a), unsafe { matched_isqrt(a) }, "isqrt {a:#x}");
        let b = if i % 7 == 0 { a } else { xorshift(&mut seed) as u32 };
        assert_eq!(softfloat::mul(a, b), unsafe { matched_mul(a, b) }, "mul {a:#x} {b:#x}");
        let r = |x: u32| softfloat::reciprocal_with(x, |k| table[k as usize]);
        let ours_div = if a == b { 0x3F80_0000 } else { softfloat::mul(a, r(b)) };
        assert_eq!(ours_div, unsafe { matched_div(a, b, table.as_ptr()) }, "div {a:#x} {b:#x}");
        assert_eq!(softfloat::to_int_saturated(a) as i32, unsafe { matched_to_int_saturated(a) }, "to_int_saturated {a:#x}");
        // b's exponent near a's too, so the mantissas meet.
        let c = if i % 3 == 0 { b } else { (a & 0x7F80_0000) ^ (b & 0x807F_FFFF) ^ (b & 0x0180_0000) };
        assert_eq!(softfloat::add(a, c), unsafe { matched_add(a, c) }, "add {a:#x} {c:#x}");
        assert_eq!(softfloat::sub(a, c), unsafe { matched_sub(a, c) }, "sub {a:#x} {c:#x}");
        assert_eq!(strings::frac(a), unsafe { matched_frac(a) }, "frac {a:#x}");
    }
}

fn xorshift(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}

#[test]
fn random_next_is_the_matched_one() {
    let mut seed = 0x1234_5678_9ABC_DEF0u64;
    let mut table = vec![0u8; 0x400];
    for b in table.iter_mut() {
        *b = xorshift(&mut seed) as u8;
    }
    for i in 0..2_000_000u32 {
        let r = xorshift(&mut seed);
        let v = r as u32;
        // Offsets the game keeps (each a multiple of 4 below its part's
        // length) and any (the arithmetic of the corrections either way).
        let o = if i % 2 == 0 {
            (((r >> 32) as u32 >> 24) % 47 * 4) << 24 | (((r >> 40) as u32 & 0xFF) % 53 * 4) << 16 | (((r >> 48) as u32 & 0xFF) % 59 * 4) << 8 | (((r >> 56) as u32) % 61 * 4)
        } else {
            (r >> 32) as u32 & 0xFCFC_FCFC & 0xBCD4_ECF4
        };
        let mut state = [v, o];
        let theirs = unsafe { matched_random_next(state.as_mut_ptr(), table.as_ptr()) };
        let ours = wc3_run::game::random::step_with(v, o, |off| u32::from_le_bytes(table[off as usize..off as usize + 4].try_into().unwrap()));
        assert_eq!((theirs, state[0], state[1]), (ours.0, ours.0, ours.1), "state {v:#x} {o:#010x}");
    }
}
