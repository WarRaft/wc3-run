use super::*;

#[test]
fn an_event_written_is_read() {
    let e = Event { frame: 72161, event: TEXT_CHANGED, value: -1.5, button: 4, text: "Привет, мир".into() };
    let (n, t) = written(&e);
    assert_eq!(read(&n, &t), Some(e));
    // 255 bytes at most, no character cut.
    let long = Event { text: "я".repeat(200), ..Default::default() };
    let (n, t) = written(&long);
    assert_eq!((t.len(), read(&n, &t).unwrap().text), (254, "я".repeat(127)));
    assert_eq!(read("1 2", ""), None);
    assert_eq!(read("1 2 3 4 5", ""), None);
    assert_eq!(read("x 2 3 0", ""), None);
}
