use super::*;

/// UjAPI's answers for 10, 20, 30 (ujapi's own, asked: docs/ujapi.md).
#[test]
fn an_order_is_ujapis() {
    let of = [(0, [358.884, 22.242, 28.452]), (1, [10.628, 19.683, 26.384]), (2, [359.686, 17.229, 31.567]), (3, [10.0, 20.0, 30.0]), (4, [9.531, 24.734, 26.363]), (5, [358.162, 22.197, 32.128])];
    for (order, want) in of {
        let got = in_order([10.0, 20.0, 30.0], order).unwrap();
        for (g, w) in got.iter().zip(want) {
            assert!((degrees(g.to_radians()) - w).abs() < 0.01, "{order}: {got:?}");
        }
    }
    assert_eq!(in_order([1.0; 3], 6), None);
}

/// Everything kept is read back.
#[test]
fn whats_kept_is_read_back() {
    let mut k = Kept { count: 3, ..Kept::default() };
    k.numbers.insert(0x4000_0001, Key::Of((5, 9)));
    k.numbers.insert(0x4000_0003, Key::Frame(77));
    let state = State {
        of: "a.mdx".into(),
        textures: vec![(Which::Texture(1), "a.blp".into()), (Which::Layer(2, 1), "b.blp".into()), (Which::Replaced(31), "c.blp".into())],
        model: "b.mdx".into(),
        player: Some(3),
        place: Some([1.0, 2.0, 3.0]),
        turn: Some(([0.1, 0.2, 0.3], [1.0, 2.0, 1.0])),
        scale: Some(2.0),
        speed: None,
        tint: Some(0x8000_FF00),
        animation: Some(4),
        stopped: true,
        on: 1,
        off: 2,
    };
    k.states.insert(Key::Made(2), state);
    k.states.insert(Key::Of((5, 9)), State { player: Some(1), ..State::default() });
    k.made.insert(2, Made { uber: true, on: Some((Key::Of((5, 9)), "overhead".into())), sprite: 0 });
    let mut w = Vec::new();
    k.save(&mut w);
    let back = Kept::load(&mut saved::Reader(&w)).unwrap();
    assert_eq!((back.numbers, back.states, back.made, back.count), (k.numbers, k.states, k.made, k.count));
}
