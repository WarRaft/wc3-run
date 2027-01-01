use super::*;

/// Each number has a place of its own in the engine's camera (0x170 bytes),
/// an angle's cosine and sine after it.
#[test]
fn numbers_places() {
    let mut all = AT.to_vec();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), NUMBERS);
    assert!(all.iter().all(|at| at % 4 == 0 && at + 4 <= 0x170));
    for three in [PLACE, LOOKS_AT, FIELD, ROLL, ROTATION, ATTACK] {
        assert_eq!([AT[three + 1], AT[three + 2]], [AT[three] + 4, AT[three] + 8], "{three}");
    }
}
