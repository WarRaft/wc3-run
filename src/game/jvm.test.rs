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
        .chain(natives())
        .map(|n| (n.name.to_string(), n.signature.to_string()))
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    let twice: Vec<_> = natives().map(|n| n.name).filter(|n| !seen.insert(*n)).collect();
    assert!(twice.is_empty(), "registered twice: {twice:?}");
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
            assert!(GAMES_TYPES.contains(&t) || JVM_J.contains(&format!("type {t} extends")), "{t} isn't declared in jvm.j");
        }
    }
}

/// The types of the game's common.j.
const GAMES_TYPES: &[&str] = &[
    "agent", "event", "player", "widget", "unit", "destructable", "item", "ability", "buff", "force", "group", "trigger",
    "triggercondition", "triggeraction", "timer", "location", "region", "rect", "boolexpr", "sound", "conditionfunc",
    "filterfunc", "unitpool", "itempool", "race", "alliancetype", "racepreference", "gamestate", "igamestate", "fgamestate",
    "playerstate", "playerscore", "playergameresult", "unitstate", "aidifficulty", "eventid", "gameevent", "playerevent",
    "playerunitevent", "unitevent", "limitop", "widgetevent", "dialogevent", "unittype", "gamespeed", "gamedifficulty",
    "gametype", "mapflag", "mapvisibility", "mapsetting", "mapdensity", "mapcontrol", "playerslotstate", "volumegroup",
    "camerafield", "camerasetup", "playercolor", "placement", "startlocprio", "raritycontrol", "blendmode", "texmapflags",
    "effect", "effecttype", "weathereffect", "terraindeformation", "fogstate", "fogmodifier", "dialog", "button", "quest",
    "questitem", "defeatcondition", "timerdialog", "leaderboard", "multiboard", "multiboarditem", "trackable", "gamecache",
    "version", "itemtype", "texttag", "attacktype", "damagetype", "weapontype", "soundtype", "lightning", "pathingtype", "image",
    "ubersplat", "hashtable", "handle",
];

/// Reforged's constants of 1.26a's own types that jvm.j leaves out: the
/// game's natives take them and don't know them (docs/reforged-api.md); the
/// frames' ones frames.rs has nothing for.
const LEFT_OUT: &[&str] = &["playercolor", "playerunitevent", "unitevent", "gameevent", "racepreference", "frameeventtype"];

/// Where jvm.j's isn't Reforged's: said in docs/reforged-api.md.
const OTHERWISE: &[&str] = &["ITEM_TYPE_EQUIPMENT"];

/// The same of types: UjAPI's, whose natives of buffs take a field by levels.
const TYPES_OTHERWISE: &[&str] = &["abilityintegerlevelfield", "abilityreallevelfield", "abilitybooleanlevelfield", "abilitystringlevelfield"];

/// jvm.j against the comparison's tables (tools/api.py): a type, a native,
/// a constant of Reforged's is declared as Reforged declares it, and what
/// it leaves out of the types and constants is what's said.
#[test]
fn jvm_j_is_reforgeds() {
    // A value as the tables write it: no spaces, numbers in decimal.
    let value = |v: &str| {
        let v: String = v.split_whitespace().collect();
        match v.split_once('$').or_else(|| v.split_once("0x")) {
            Some((before, hex)) => format!("{before}{})", u32::from_str_radix(hex.trim_end_matches(')'), 16).unwrap()),
            None => v,
        }
    };
    let (mut types, mut globals) = (std::collections::HashMap::new(), std::collections::HashMap::new());
    for line in JVM_J.lines().map(str::trim) {
        if let Some((name, of)) = line.strip_prefix("type ").and_then(|r| r.split_once(" extends ")) {
            assert!(types.insert(name, of.to_string()).is_none(), "{name} twice");
        } else if let Some((left, v)) = line.strip_prefix("constant ").and_then(|r| r.split_once(" = ")) {
            let (ty, name) = left.split_once(' ').unwrap();
            assert!(globals.insert(name, format!("{ty} {}", value(v))).is_none(), "{name} twice");
        }
    }
    for row in include_str!("../../inventory/api/types.tsv").lines().skip(1) {
        let c: Vec<&str> = row.split('\t').collect();
        if TYPES_OTHERWISE.contains(&c[0]) {
            continue;
        }
        assert_eq!(types.get(c[0]).map(String::as_str), Some(c[1]), "type {}", c[0]);
    }
    for row in include_str!("../../inventory/api/globals.tsv").lines().skip(1) {
        let c: Vec<&str> = row.split('\t').collect();
        // Blizzard.j's come with its functions; 1.26a's own stay.
        if c[1].is_empty() || !c[2].is_empty() || c[0].starts_with("bj_") || c[0].starts_with("gg_") || OTHERWISE.contains(&c[0]) {
            continue;
        }
        match globals.get(c[0]) {
            Some(v) => assert_eq!(v, c[1], "{}", c[0]),
            None => assert!(LEFT_OUT.contains(&c[1].split(' ').next().unwrap()), "{} isn't in jvm.j", c[0]),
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
