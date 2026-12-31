use super::*;

const TABLE: &str = "ID;PWXL;N;E\r\nB;X5;Y4;D0\r\nC;X1;Y1;K\"alias\"\r\nC;X2;K\"code\"\r\nC;X3;K\"levels\"\r\nC;X4;K\"DataA1\"\r\nC;X5;K\"DataF1\"\r\nC;X1;Y2;K\"AInv\"\r\nC;X2;K\"AInv\"\r\nC;X3;K1\r\nC;X4;K6\r\nC;X1;Y3;K\"Agyb\"\r\nC;X2;K\"Agyb\"\r\nC;X3;K1\r\nC;X1;Y4;K\"A000\"\r\nC;X2;K\"AInx\"\r\nC;X3;K1\r\nC;X4;K30\r\nC;X5;K12\r\nE\r\n";

#[test]
fn the_tables_rows() {
    let mut ours = HashMap::new();
    let text = abilities(TABLE, &mut ours);
    // (Else each start of the game would make its archive anew.)
    assert!((0..8).all(|_| abilities(TABLE, &mut HashMap::new()) == text));
    let s = Sheet::new(&text);
    let of = |alias: &str, column: &str| s.get(s.row(alias).unwrap(), column);
    // A map's own keeps its values, its code the game's.
    assert_eq!((of("A000", "code"), of("A000", "DataF1")), ("Agyb".into(), "12".into()));
    assert_eq!((of("AInx", "code"), of("AInx", "DataA1")), ("Agyb".into(), "30".into()));
    assert_eq!((of("AEqu", "code"), of("AEqu", "levels")), ("Agyb".into(), "3".into()));
    assert_eq!((of("AInw", "code"), of("AInw", "DataA1")), ("AInv".into(), "0".into()));
    assert_eq!(ours[&u32::from_be_bytes(*b"A000")], Ability::Bag);
    assert_eq!(ours[&u32::from_be_bytes(*b"AEqu")], Ability::Slots);
    assert!(text.contains("B;X5;Y8;D0"));
}

#[test]
fn an_items_fields() {
    assert_eq!((named(&TYPES, "Offhand"), named(&TAGS, "Quest Reward"), named(&TYPES, "5"), named(&TYPES, "x")), (7, 2, 5, 0));
    let mut items = HashMap::new();
    item_rows("ID;PWXL\r\nB;X3;Y2\r\nC;X1;Y1;K\"itemID\"\r\nC;X2;K\"equipment\"\r\nC;X3;K\"tag\"\r\nC;X1;Y2;K\"rat6\"\r\nC;X2;K\"Ring\"\r\nC;X3;K\"Shop\"\r\nE\r\n", &mut items);
    assert_eq!(items[&u32::from_be_bytes(*b"rat6")], (5, 7));
}
