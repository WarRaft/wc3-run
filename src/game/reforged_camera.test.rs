use super::*;

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-4, "{a}, not {b}");
}

#[test]
fn an_eased_way_gains_speed_and_loses_it() {
    // None: even.
    let e = Ease::new(2.0, 0.0, 0.0, 0.0);
    [0.0, 0.5, 1.0, 2.0, 3.0].iter().for_each(|t| near(e.at(*t), (t / 2.0).min(1.0)));
    // Half of the time each: a way of two parabolas.
    let e = Ease::new(2.0, 1.0, 1.0, 0.0);
    near(e.at(0.5), 0.125);
    near(e.at(1.0), 0.5);
    near(e.at(1.5), 0.875);
    // More than there is: as much of each as fits.
    assert_eq!(Ease::new(2.0, 4.0, 4.0, 0.0), e);
    // Never back, from 0 to 1, whatever the bend; with no jump.
    for bend in [-9.0, -1.0, 0.0, 1.0, 5.0] {
        let e = Ease::new(3.0, 0.7, 1.4, bend);
        let all: Vec<f32> = (0..=300).map(|i| e.at(i as f32 / 100.0)).collect();
        assert!(all.windows(2).all(|w| w[1] >= w[0] - 1e-6 && w[1] - w[0] < 0.02), "{bend}");
        near(all[0], 0.0);
        near(all[300], 1.0);
    }
    near(Ease::new(0.0, 0.0, 0.0, 0.0).at(0.0), 1.0);
}

#[test]
fn an_angle_goes_the_shortest_way() {
    near(turn_by(350f32.to_radians(), 10f32.to_radians()), 20f32.to_radians());
    near(turn_by(10f32.to_radians(), 350f32.to_radians()), -(20f32.to_radians()));
    near(turn_by(0.0, 1.0), 1.0);
}

#[test]
fn a_target_is_put_out_of_the_blockers() {
    let one = [[0.0, 0.0, 100.0, 200.0]];
    assert_eq!(out_of(&one, -5.0, 50.0, |_, _| true), (-5.0, 50.0));
    // The edge itself is free.
    assert_eq!(out_of(&one, 0.0, 50.0, |_, _| true), (0.0, 50.0));
    assert_eq!(out_of(&one, 10.0, 50.0, |_, _| true), (-1.0, 50.0));
    // The bounds don't let it there: the next nearest.
    assert_eq!(out_of(&one, 10.0, 50.0, |x, _| x >= 0.0), (10.0, -1.0));
    // Two side by side are one.
    let two = [[0.0, 0.0, 100.0, 200.0], [-100.0, 0.0, 0.0, 200.0]];
    assert_eq!(out_of(&two, 10.0, 50.0, |_, _| true), (10.0, -1.0));
    // Nowhere: where it was asked.
    assert_eq!(out_of(&one, 10.0, 50.0, |_, _| false), (10.0, 50.0));
}

#[test]
fn what_is_ahead_goes_down_and_right_as_the_camera_looks_up_and_left() {
    let up = turned([0.1, 0.0, 0.0])[2];
    assert!(up[1] < 0.0 && up[2] > 0.9, "{up:?}");
    let left = turned([0.0, 0.1, 0.0])[2];
    assert!(left[0] > 0.0 && left[2] > 0.9, "{left:?}");
    assert_eq!(turned([0.0, 0.0, 0.5])[2], [0.0, 0.0, 1.0]);
}
