use super::*;

#[test]
fn a_drag_snaps_to_the_nearest_line_within_reach() {
    let (xs, ys) = (vec![0.0, 0.4, 0.8, 0.33], vec![0.0, 0.3, 0.6, 0.245]);
    // Moved: its right edge 0.003 short of 0.4 snaps to it, both edges
    // with it; up, nothing in reach.
    let (r, sx, sy) = snap_rect([0.2, 0.1, 0.397, 0.2], None, &xs, &ys);
    assert_eq!((sx, sy), (Some(0.4), None));
    assert!((r[0] - 0.203).abs() < 1e-6 && (r[2] - 0.4).abs() < 1e-6 && r[1] == 0.1 && r[3] == 0.2);
    // Moved: its top 0.001 short of 0.3 nearer than its middle (0.249)
    // to 0.245.
    let (r, _, sy) = snap_rect([0.5, 0.199, 0.6, 0.299], None, &xs, &ys);
    assert_eq!(sy, Some(0.3));
    assert!((r[3] - 0.3).abs() < 1e-6);
    // Resized by BOTTOMRIGHT: the right and the bottom alone.
    let (r, sx, sy) = snap_rect([0.1, 0.248, 0.328, 0.4], Some(8), &xs, &ys);
    assert_eq!((sx, sy), (Some(0.33), Some(0.245)));
    assert_eq!(r[0], 0.1);
    assert_eq!(r[3], 0.4);
    // Resized by RIGHT: the left near 0.0 not moved, nor up and down.
    let (r, sx, sy) = snap_rect([0.002, 0.1, 0.5, 0.2], Some(5), &xs, &ys);
    assert_eq!((sx, sy), (None, None));
    assert_eq!(r, [0.002, 0.1, 0.5, 0.2]);
    // Out of reach: as it was.
    let (r, sx, sy) = snap_rect([0.11, 0.11, 0.21, 0.21], None, &xs, &ys);
    assert_eq!((r, sx, sy), ([0.11, 0.11, 0.21, 0.21], None, None));
}

#[test]
fn a_gesture_asked_for() {
    let of = |v| Gesture::of(&v);
    assert_eq!(of(serde_json::json!({"id": 7})), Some(Gesture { frame: 7, handle: None, by: None }));
    assert_eq!(of(serde_json::json!({"id": 7, "handle": "RIGHT", "by": [30, -2.5]})), Some(Gesture { frame: 7, handle: Some(5), by: Some((30.0, -2.5)) }));
    assert_eq!(of(serde_json::json!({"id": 7, "handle": "MIDDLE"})), None);
    assert_eq!(of(serde_json::json!({"by": [1, 1]})), None);
}
