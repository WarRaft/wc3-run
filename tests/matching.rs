//! The Rust replacements against Game.dll's functions matched byte for
//! byte (matching/src: the original's own code, written again and compiled
//! by its compiler to the same bytes), here built for the host: the same on
//! many inputs is the Rust the same as the original, hidden paths and all.

unsafe extern "C" {
    fn matched_random_next(state: *mut u32, table: *const u8) -> u32;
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
            ((r >> 32) as u32 >> 24) % 47 * 4 << 24 | ((r >> 40) as u32 & 0xFF) % 53 * 4 << 16 | ((r >> 48) as u32 & 0xFF) % 59 * 4 << 8 | ((r >> 56) as u32) % 61 * 4
        } else {
            (r >> 32) as u32 & 0xFCFC_FCFC & 0xBCD4_ECF4
        };
        let mut state = [v, o];
        let theirs = unsafe { matched_random_next(state.as_mut_ptr(), table.as_ptr()) };
        let ours = wc3_run::game::random::step_with(v, o, |off| u32::from_le_bytes(table[off as usize..off as usize + 4].try_into().unwrap()));
        assert_eq!((theirs, state[0], state[1]), (ours.0, ours.0, ours.1), "state {v:#x} {o:#010x}");
    }
}
