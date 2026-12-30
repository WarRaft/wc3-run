use super::*;

/// The table of these rows.
fn table(rows: &[[&str; 8]]) -> String {
    let mut slk = format!("ID;PWXL;N;E\r\nB;X8;Y{};D0\r\n", rows.len());
    for (y, row) in rows.iter().enumerate() {
        for (x, cell) in row.iter().enumerate() {
            slk += &format!("C;X{};Y{};K\"{cell}\"\r\n", x + 1, y + 1);
        }
    }
    slk + "E\r\n"
}

fn id(text: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*text)
}

#[test]
fn fields_are_read_from_the_metadata() {
    let all = fields_of(&table(&[
        ["ID", "field", "slk", "index", "repeat", "data", "type", "useSpecific"],
        ["Hhb1", "Data", "AbilityData", "-1", "4", "1", "unreal", "AHhb,ANhx"],
        ["abuf", "BuffID", "AbilityData", "-1", "4", "0", "buffList", ""],
        ["abpy", "Buttonpos", "Profile", "1", "0", "0", "int", ""],
        ["Ply2", "Data", "AbilityData", "-1", "4", "2", "unitList", "Aply"],
        ["Had2", "Data", "AbilityData", "-1", "4", "2", "bool", "AHad"],
        ["what", "No such", "AbilityData", "-1", "0", "0", "int", ""],
    ]));
    let heal = &all[&id(b"Hhb1")];
    assert_eq!((heal.place, heal.kind, heal.level), (Real(L_DATA), Kind::Decimal, true));
    assert_eq!(heal.of, [id(b"AHhb"), id(b"ANhx")]);
    let buffs = &all[&id(b"abuf")];
    assert_eq!((buffs.place, buffs.codes, buffs.list), (Codes(L_BUFFS), true, true));
    let y = &all[&id(b"abpy")];
    assert_eq!((y.place, y.kind, y.level), (UiWhole(0x54), Kind::Number, false));
    let sheep = &all[&id(b"Ply2")];
    assert_eq!((sheep.place, sheep.codes, sheep.list), (Text(2), true, true));
    let flag = &all[&id(b"Had2")];
    assert_eq!((flag.place, flag.kind), (Real(L_DATA + 4), Kind::Flag));
    assert!(!all.contains_key(&id(b"what")));
}

#[test]
fn a_list_is_parted_as_the_game_does() {
    assert_eq!(words(b"nshe, nfro,,\tnpig").collect::<Vec<_>>(), [b"nshe", b"nfro", b"npig"]);
    assert_eq!(words(b"").count(), 0);
    assert_eq!(code_of(b"nshe"), Some(id(b"nshe")));
    assert_eq!(code_of(b"-"), None);
}
