use super::*;

/// Each class is begun one way.
#[test]
fn a_class_is_begun_once() {
    let mut all: Vec<_> = STARTS.iter().flat_map(|s| s.of).collect();
    let n = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), n);
}

#[test]
fn a_buff_has_the_numbers_of_the_ability_it_is_named_after() {
    let id = |t: &[u8; 4]| u32::from_be_bytes(*t);
    assert_eq!(ability_of(id(b"Bslo")), id(b"Aslo"));
    assert_eq!(ability_of(id(b"BUau")), id(b"AUau"));
    assert_eq!(ability_of(id(b"Beng")), id(b"Aens"));
}
