use super::*;

#[test]
fn where_an_include_is() {
    assert_eq!(places("AS\\x.as", "war3map.as"), ["AS\\x.as", "AS\\x.as"]);
    assert_eq!(places("../b.as", "Scripts\\a\\c.as"), ["Scripts\\b.as", "b.as"]);
    assert_eq!(places("d.as", "Scripts\\c.as"), ["Scripts\\d.as", "d.as"]);
}

#[test]
fn constants_put_in_place_have_their_values() {
    let common = "constant integer A = 1 // one\n    constant integer   B  =  0x10\nconstant integer C = 'hfoo'\nconstant integer D = A + 1\ninteger E = 5\n";
    let all = literals(&GameScripts { common: common.into(), ai: String::new() });
    let of = |n| all.get(n).cloned();
    assert_eq!((of("A"), of("B"), of("C")), (Some(V::Int(1)), Some(V::Int(16)), Some(V::Int(0x68666F6F))));
    assert_eq!((of("D"), of("E"), of("F")), (None, None, None));
}

/// A `common.j` with what `jvm.j` needs of it: its types.
fn common() -> String {
    let ours = crate::game::jvm::JVM_J;
    let mut types: Vec<&str> = Vec::new();
    let made: Vec<&str> = ours.lines().filter_map(|l| l.trim().strip_prefix("type ")?.split(' ').next()).collect();
    for l in ours.lines().map(str::trim) {
        let words: Vec<&str> = l.split([' ', ',']).filter(|w| !w.is_empty()).collect();
        match words.as_slice() {
            ["type", _, "extends", t, ..] => types.push(t),
            ["constant", "native", rest @ ..] | ["native", rest @ ..] => {
                let takes = rest.iter().position(|w| *w == "takes").unwrap();
                let returns = rest.iter().position(|w| *w == "returns").unwrap();
                types.extend(rest[takes + 1..returns].iter().step_by(2));
                types.push(rest[returns + 1]);
            }
            ["constant", t, ..] => types.push(t),
            _ => {}
        }
    }
    types.retain(|t| !made.contains(t) && !["nothing", "integer", "real", "boolean", "string", "code", "handle"].contains(t));
    types.sort();
    types.dedup();
    types.iter().map(|t| format!("type {t} extends handle\n")).collect::<String>() + "globals\n    constant integer MAX = 7\nendglobals\n"
}

/// Texts, constants' values and state: a script goes on from a save.
#[test]
fn a_save_is_built_again() {
    let game = GameScripts { common: common(), ai: "native UnitAlive takes unit id returns boolean\n".into() };
    let files = Sources { root: "war3map.as".into(), files: BTreeMap::from([("war3map.as".into(), b"#include \"lib\\\\a.as\"\nint n = Jass::MAX; bool f(unit u) { return Jass::UnitAlive(u); }".to_vec()), ("LIB\\A.as".into(), b"string s = \"x\";".to_vec())]) };
    let mut one = of_save(&game, &files).unwrap();
    let none = one.set_constants(|n| literals(&game).get(n).cloned());
    assert!(!none.contains(&"MAX".to_string()), "{none:?}");
    let mut w = Vec::new();
    one.save(&[], &mut w).unwrap();
    let (two, threads) = Running::load(&mut Reader(&w)).unwrap();
    assert!(threads.is_empty() && two.constants.len() == one.constants.len());
    let mut again = Vec::new();
    two.save(&[], &mut again).unwrap();
    assert!(again == w);
}
