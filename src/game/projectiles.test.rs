use super::*;

// (How one in flight is turned is the game's arctangent, by constants of
// Game.dll: tests/maps/projectiles.)

#[test]
fn angles_are_from_0_to_360() {
    assert_eq!([round(-90.0), round(360.0), round(725.0), round(-1e-9)], [270.0, 0.0, 5.0, 0.0]);
}

#[test]
fn a_nose_up_is_a_pitch_over_0() {
    let o = Own { turn: [0.0, 90.0, 0.0], ..Own::default() };
    let [x, _, z, ..] = o.axes();
    assert!(x.abs() < 1e-6 && z > 0.99);
}

#[test]
fn what_is_kept_is_read_as_it_was_written() {
    let o = Own { made: true, stands: true, dead: false, turn: [1.0, 2.0, 3.0], size: [4.0, 5.0, 6.0], to: [7.0, 8.0, 9.0], ability: (1, 2), target: (3, 4) };
    let mut w = Vec::new();
    o.write(&mut w);
    assert_eq!(Own::read(&mut saved::Reader(&w)).unwrap(), o);
}
