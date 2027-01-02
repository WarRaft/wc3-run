use super::*;

#[test]
fn the_minimap_there_and_back() {
    let m = Minimap { edges: [0.01, 0.006, 0.146, 0.14], to: [[5e-5, 0.0, 0.08], [0.0, 5.4e-5, 0.09]] };
    let at = m.of([300.0, -200.0]);
    assert!((at[0] - 0.095).abs() < 1e-6 && (at[1] - 0.0792).abs() < 1e-6 && m.has(at), "{at:?}");
    let back = m.back(at).unwrap();
    assert!((back[0] - 300.0).abs() < 0.01 && (back[1] + 200.0).abs() < 0.01, "{back:?}");
    assert!(!m.has([0.4, 0.3]));
}
