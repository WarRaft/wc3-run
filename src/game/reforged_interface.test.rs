use super::{SIDE, fit, locale_of};

#[test]
fn locales_by_a_text() {
    for (text, want) in [
        ("You can queue your units' orders by holding the Shift key.", "enUS"),
        ("Вы можете отдать приказ нескольким воинам.", "ruRU"),
        ("Sie können die Einheiten und das Gebäude wählen.", "deDE"),
        ("Vous pouvez sélectionner les unités et des bâtiments.", "frFR"),
        ("Puedes seleccionar una unidad con el ratón, los edificios y las torres.", "esES"),
        ("Nie możesz się poddać, to jest wojna.", "plPL"),
        ("유닛을 선택하십시오", "koKR"),
        ("ユニットを選択してください", "jaJP"),
        ("你们可以选择这个单位来战斗", "zhCN"),
        ("你們可以選擇這個單位來戰鬥", "zhTW"),
        ("", "enUS"),
    ] {
        assert_eq!(locale_of(text), want, "{text}");
    }
}

#[test]
fn a_picture_as_big_as_the_minimaps() {
    // Twice as big: the mean of four; half as big: between its own.
    let big: Vec<u8> = (0..512 * 512).flat_map(|i| [if i % 2 == 0 { 0 } else { 200 }, 7, 8, 255]).collect();
    let out = fit(&big, 512, 512);
    assert_eq!((out.len(), &out[..4]), (SIDE * SIDE * 4, &[100, 7, 8, 255][..]));
    let small: Vec<u8> = (0..128 * 128).flat_map(|i| [(i % 128) as u8, 0, 0, 255]).collect();
    let out = fit(&small, 128, 128);
    assert_eq!([out[0], out[4 * 100], out[4 * 101], out[4 * 255]], [0, 50, 50, 127]);
}
