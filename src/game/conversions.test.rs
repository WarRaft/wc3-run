use super::*;

#[test]
fn base64_there_and_back() {
    for (s, b) in [("", ""), ("a", "YQ=="), ("ab", "YWI="), ("abc", "YWJj"), ("Hello, World!", "SGVsbG8sIFdvcmxkIQ==")] {
        assert_eq!(encode(s.as_bytes()), b.as_bytes(), "{s}");
        assert_eq!(decode(b.as_bytes()).as_deref(), Some(s.as_bytes()), "{b}");
    }
    let all: Vec<u8> = (0..=255).collect();
    assert_eq!(decode(&encode(&all)), Some(all));
}

#[test]
fn base64_without_its_end_or_with_blanks() {
    assert_eq!(decode(b"YQ").unwrap(), b"a");
    assert_eq!(decode(b"YW\nJj").unwrap(), b"abc");
}

#[test]
fn what_is_not_base64_is_none() {
    for s in ["Y", "!!!!", "YW-_", "====", "YQ==YQ=="] {
        assert_eq!(decode(s.as_bytes()), None, "{s}");
    }
}
