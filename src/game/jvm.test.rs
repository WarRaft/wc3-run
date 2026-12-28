use super::*;

/// A JASS declaration's signature as `register_native` takes it: `(I)V`,
/// a handle type `Htype;`.
fn signature(takes: &str, returns: &str) -> String {
    let one = |t: &str| match t {
        "integer" => "I".to_string(),
        "real" => "R".to_string(),
        "boolean" => "B".to_string(),
        "string" => "S".to_string(),
        "code" => "C".to_string(),
        "nothing" => "V".to_string(),
        t => format!("H{t};"),
    };
    let args: String = if takes == "nothing" { String::new() } else { takes.split(',').map(|p| one(p.split_whitespace().next().unwrap())).collect() };
    format!("({args}){}", one(returns))
}

#[test]
fn jvm_j_is_what_wc3_run_gives() {
    let mut declared = std::collections::BTreeMap::new();
    let mut kinds = Vec::new();
    for line in JVM_J.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("constant native ").or_else(|| line.strip_prefix("native ")) {
            let (name, rest) = rest.split_once(" takes ").unwrap();
            let (takes, returns) = rest.split_once(" returns ").unwrap();
            declared.insert(name.to_string(), signature(takes, returns));
        } else if line.starts_with("constant originframetype ") {
            kinds.push(line.rsplit_once('(').unwrap().1.trim_end_matches(')').parse::<u32>().unwrap());
        }
    }
    let registered: std::collections::BTreeMap<String, String> = crate::game::features::FEATURES
        .iter()
        .flat_map(|f| f.natives)
        .chain(crate::game::frames::NATIVES)
        .chain(crate::game::screen::NATIVES)
        .chain(crate::game::loading::NATIVES)
        .map(|n| (n.name.to_string(), n.signature.to_string()))
        .collect();
    assert_eq!(declared, registered, "jvm.j's natives (left) and wc3-run's (right)");
    kinds.sort();
    assert_eq!(kinds, crate::game::frames::ORIGIN_KINDS, "jvm.j's origin frames' kinds and those frames.rs finds");
    // FrameHold's what: holds.rs's.
    for (name, v) in [("FRAME_HOLD_TEXT", crate::game::holds::TEXT), ("FRAME_HOLD_TEXTURE", crate::game::holds::TEXTURE), ("FRAME_HOLD_MODEL", crate::game::holds::MODEL), ("FRAME_HOLD_POINTS", crate::game::holds::POINTS), ("FRAME_HOLD_VISIBLE", crate::game::holds::VISIBLE)] {
        assert!(JVM_J.contains(&format!("constant integer {name} = {v}\n")), "jvm.j's {name} isn't {v}");
    }
    // Its types: each handle type a signature names declared in it (or the game's).
    for sig in registered.values() {
        for t in sig.split('H').skip(1).map(|s| s.split(';').next().unwrap()) {
            assert!(["trigger", "event"].contains(&t) || JVM_J.contains(&format!("type {t} extends")), "{t} isn't declared in jvm.j");
        }
    }
}

#[test]
fn origin_kinds_by_their_constants() {
    for &k in crate::game::frames::ORIGIN_KINDS {
        assert!(crate::game::frames::origin_name(k).is_some_and(|n| n.starts_with("ORIGIN_FRAME_")), "{k}");
    }
    assert_eq!(crate::game::frames::origin_name(1), Some("ORIGIN_FRAME_COMMAND_BUTTON"));
}
