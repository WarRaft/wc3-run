use super::*;

fn now(name: &str) -> Value {
    SET.lock().unwrap().params.as_ref().unwrap().get(name).unwrap()
}

#[test]
fn parameters_are_kept_in_their_ranges() {
    let put = |t: &str| SET.lock().unwrap().params = named(t).map(|t| t.default_params());
    put("CrossZoom");
    assert!(set("t", "strength", &[5.0]));
    assert_eq!(now("strength"), Value::Float(1.0));
    assert!(set("t", "strength", &[f32::NAN]));
    assert_eq!(now("strength"), Value::Float(0.0));
    assert!(!set("t", "strengh", &[0.5]));
    assert!(!set("t", "strength", &[0.5, 0.5]));
    // Every parameter of every transition: any value in its range, by the
    // native for its kind; saved and loaded the same.
    let mut left = Vec::new();
    for t in gl_transitions::all() {
        put(t.name());
        for p in t.params() {
            let n = match native_of(p) {
                Some("ScreenTransitionRealParam") => 1,
                Some("ScreenTransitionVectorParam") => 2,
                Some(_) => 4,
                None => {
                    left.push(format!("{}.{}", t.name(), p.name));
                    continue;
                }
            };
            for v in [f32::MAX, f32::MIN, f32::INFINITY, f32::NAN, 0.3] {
                assert!(set("t", p.name, &vec![v; n]), "{}.{}", t.name(), p.name);
                if let (Some(lo), Some(hi)) = (p.min, p.max) {
                    assert!(p.ty == ParamType::Bool || parts(&now(p.name)).iter().take(p.ty.components()).all(|x| (lo..=hi).contains(x)), "{}.{}", t.name(), p.name);
                }
            }
        }
        let mut w = Vec::new();
        save(&mut w);
        let before = SET.lock().unwrap().params.clone().unwrap();
        load(&mut jass_vm::vm::saved::Reader(&w)).unwrap();
        let after = SET.lock().unwrap().params.clone().unwrap();
        assert!(before.iter().zip(after.iter()).all(|(a, b)| a.1 == b.1), "{}", t.name());
    }
    assert_eq!(left, ["ColorPhase.fromStep", "ColorPhase.toStep"]);
}
