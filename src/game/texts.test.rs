use super::*;

fn ask(f: fn(&[Letter], &[Letter]) -> i32, s: &str, what: &str, by: By, case: bool) -> i32 {
    f(&letters(s.as_bytes(), by, case), &letters(what.as_bytes(), by, case))
}

#[test]
fn a_string_is_searched_by_bytes_or_by_characters() {
    assert_eq!([ask(find, "Привет, мир", "мир", Bytes, true), ask(find, "Привет, мир", "мир", Characters, true)], [14, 8]);
    // The case of bytes is the Latin letters' alone.
    assert_eq!([ask(find, "Мир", "мир", Bytes, false), ask(find, "Мир", "мир", Characters, false), ask(find, "Hello, hello", "HELLO", Bytes, false)], [-1, 0, 0]);
    for by in [Bytes, Characters] {
        assert_eq!([ask(find, "", "a", by, true), ask(find, "ab", "abc", by, true), ask(find, "ab", "", by, true)], [-1, -1, 0]);
        assert_eq!([ask(count, "aaaaa", "aa", by, true), ask(count, "aA", "a", by, false), ask(count, "ab", "", by, true)], [2, 2, 3]);
        assert_eq!([ask(one_of::<true, true>, "abca", "a", by, true), ask(one_of::<false, false>, "aa", "a", by, true), ask(one_of::<false, false>, "", "", by, true)], [3, -1, -1]);
    }
    // и and м share their first byte.
    assert_eq!([ask(one_of::<true, false>, "мир", "и", Bytes, true), ask(one_of::<true, false>, "мир", "и", Characters, true)], [0, 1]);
}

#[test]
fn a_string_is_changed_and_keeps_its_case() {
    let r = |s: &str, a: &str, b: &str, by, case| String::from_utf8(replace(s.as_bytes(), a.as_bytes(), b.as_bytes(), by, case)).unwrap();
    for by in [Bytes, Characters] {
        assert_eq!(r("One Two one", "one", "1", by, false), "1 Two 1");
        assert_eq!([r("Keep", "x", "y", by, false), r("Keep", "", "-", by, true), r("aaaaa", "aa", "b", by, true)], ["Keep", "-K-e-e-p-", "bba"]);
        assert_eq!([2, 3, -1].map(|at| insert(b"ab", b"X", at, by)), [b"abX".to_vec(), b"ab".to_vec(), b"ab".to_vec()]);
        assert_eq!([trim(b" \t a b \n", true, true, by), trim(b" a ", true, false, by), trim(b" a ", false, true, by), trim(b"  ", true, true, by)], [b"a b".to_vec(), b"a ".to_vec(), b" a".to_vec(), b"".to_vec()]);
    }
    assert_eq!([r("МиР", "р", "", Bytes, false), r("МиР", "р", "", Characters, false)], ["МиР", "Ми"]);
    assert_eq!(reverse("Мир!".as_bytes(), Characters), "!риМ".as_bytes());
    assert_eq!(insert("мир".as_bytes(), b"-", 1, Characters), "м-ир".as_bytes());
    assert_eq!(trim("\u{a0}а\u{2003}".as_bytes(), true, true, Characters), "а".as_bytes());
    assert_eq!([cased("мир ß".as_bytes(), true), cased("МИР".as_bytes(), false)], ["МИР SS".as_bytes(), "мир".as_bytes()]);
}

#[test]
fn a_character_has_its_place_and_number() {
    let s = "aя€😀".as_bytes();
    assert_eq!([0, 1, 2, 3, 4, 5, -1].map(|i| byte_of(s, i)), [0, 1, 3, 6, 10, -1, -1]);
    assert_eq!([0, 1, 2, 3, 9, 10, 11, -1].map(|i| character_of(s, i)), [0, 1, 1, 2, 3, 4, -1, -1]);
    assert_eq!([0, 1, 3, 4, -1].map(|i| code_at(s, i)), [97, 0x44F, 0x1F600, -1, -1]);
    assert_eq!([part(s, 1, 3), part(s, -5, 1), part(s, 3, 99), part(s, 3, 1), part(s, 9, 10)], ["я€", "a", "😀", "", ""].map(|s| s.as_bytes().to_vec()));
    // A byte of no character is one by itself, and stays.
    let cut = [b'a', 0xD1, b'b'];
    assert_eq!((letters(&cut, Characters, true).len(), code_at(&cut, 1), reverse(&cut, Characters)), (3, -1, vec![b'b', 0xD1, b'a']));
}
