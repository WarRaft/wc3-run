use super::*;

const WORLD: [f32; 4] = [0.13, 0.0, 0.58, 0.8];

/// A camera at the origin that looks along z, as wide as high.
fn camera() -> [f32; 16] {
    let mut m = [0.0; 16];
    (m[0], m[5], m[10], m[11]) = (1.0, 1.0, 1.0, 1.0);
    m
}

#[test]
fn what_is_ahead_is_in_the_middle_of_the_world() {
    let (at, seen) = projected(&camera(), WORLD, [0.0, 0.0, 10.0]).unwrap();
    assert!(seen);
    assert!((at[0] - 0.4).abs() < 1e-6 && (at[1] - 0.355).abs() < 1e-6, "{at:?}");
    let (right, _) = projected(&camera(), WORLD, [5.0, 0.0, 10.0]).unwrap();
    assert!((right[0] - 0.6).abs() < 1e-6);
}

#[test]
fn what_is_behind_is_nowhere() {
    for place in [[0.0, 0.0, -10.0], [0.0, 0.0, 0.0]] {
        assert_eq!(projected(&camera(), WORLD, place), None, "{place:?}");
    }
}

#[test]
fn what_is_past_the_edge_is_not_seen() {
    for place in [[11.0, 0.0, 10.0], [0.0, -11.0, 10.0]] {
        assert!(projected(&camera(), WORLD, place).is_some_and(|(_, seen)| !seen), "{place:?}");
    }
}
