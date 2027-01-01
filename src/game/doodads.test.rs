use super::*;

#[test]
fn the_rarest_is_of_the_name() {
    let all = [("Stand", 0.0), ("Stand - 2", 4.0), ("Stand Ready", 9.0), ("stand -3", 4.0), ("Death", 1.0)].map(|(n, r)| (n.to_string(), r));
    assert_eq!(rarest(&all, "stand"), Some(1));
    assert_eq!(rarest(&all, "Stand Ready"), Some(2));
    assert_eq!(rarest(&all, "walk"), None);
    assert_eq!(rarest(&all, ""), None);
}

#[test]
fn a_layer_draws_what_was_set_last() {
    let parts = Parts { textures: vec!["a.blp".into(), "b.blp".into()], materials: vec![vec![0], vec![1, 0]], ..Parts::default() };
    let set = |which: Which, file: &str| (which, file.to_string());
    assert_eq!(drawn(&parts, &[], (1, 0)), "b.blp");
    assert_eq!(drawn(&parts, &[], (2, 0)), "");
    assert_eq!(drawn(&parts, &[set(Which::Texture(0), "c")], (1, 1)), "c");
    assert_eq!(drawn(&parts, &[set(Which::Texture(0), "c"), set(Which::Layer(1, 1), "d")], (1, 1)), "d");
    assert_eq!(drawn(&parts, &[set(Which::Texture(0), "c"), set(Which::Layer(1, 1), "d")], (0, 0)), "c");
}

#[test]
fn what_is_kept_goes_through_a_save() {
    let whole = State {
        place: Some(([1.0, 2.0, 3.0], true)),
        yaw: Some(0.5),
        lean: [0.25, -0.25],
        size: Some([1.0, 2.0, 0.5]),
        scale: Some(2.0),
        speed: None,
        tint: Some(0x80FF_0000),
        player: Some(3),
        model: "units\\a.mdx".into(),
        textures: vec![(Which::Layer(1, 0), "t.blp".into())],
        play: Some(Play::Number(4)),
        next: vec![Play::Named("stand".into(), true), Play::Number(1)],
        offset: Some(0.5),
        frozen: true,
        hidden: true,
        removed: false,
    };
    let queued = State { next: vec![Play::Number(7)], ..State::default() };
    let made = Made { of: 1, variation: 2, place: [0.0, 1.0, 2.0], own_height: true, angle: 1.0 };
    let k = Kept { states: [(3, whole), (4, queued)].into(), own: Some(9), made: vec![made], ..Kept::default() };
    let mut w = Vec::new();
    k.save(&mut w);
    let now = Kept::load(&mut saved::Reader(&w)).unwrap();
    assert_eq!((now.states, now.own, now.made), (k.states, k.own, k.made));
}
