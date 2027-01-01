use super::*;

/// A code of a kind is there once: a value's asked and kept by them.
#[test]
fn a_field_is_there_once() {
    for (i, f) in FIELDS.iter().enumerate() {
        assert_eq!(field(f.1, f.2, id(f.0)).map(|f| f.0), Some(i), "{}", String::from_utf8_lossy(f.0));
        assert!(FIELDS.iter().filter(|g| g.0 == f.0 && g.2 == f.2 && (g.1 == Item) == (f.1 == Item)).count() == 1);
    }
}

/// Every field's place in the lists of its own kind.
#[test]
fn a_list_is_of_its_fields_kind() {
    for f in FIELDS {
        if let List(_, of) = f.3 {
            assert_eq!(of, match f.2 { Text => 0, Real => 1, _ => 2 }, "{}", String::from_utf8_lossy(f.0));
        }
    }
}
