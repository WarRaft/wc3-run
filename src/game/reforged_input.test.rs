use super::*;

#[test]
fn an_event_written_is_read() {
    let key = Event::Key { key: 0x10, side: 0xA1, meta: SHIFT, down: true };
    let up = Event::Mouse { event: MOUSE_UP, button: 3, at: [1.5f32.to_bits(), (-8.0f32).to_bits(), 64f32.to_bits()], screen: [0.4f32.to_bits(), 0.3f32.to_bits()] };
    for e in [key, up] {
        assert_eq!(Event::read(&e.written().0, &e.written().1), Some(e));
    }
    for bad in ["", "k", "k 1 2 3", "m 1 2 3 4", "x 1 2 3 4", "k 1 2 3 4 5"] {
        assert_eq!(Event::read(bad.as_bytes(), b""), None, "{bad}");
    }
    // 255 bytes at most, no character cut.
    let long = Event::Sync { prefix: "p".into(), data: "я".repeat(200).into() };
    assert_eq!(long.written(), (b"p".to_vec(), "я".repeat(127).into_bytes()));
    // Cut in a character by the script: its bytes.
    let half = Event::Sync { prefix: "p".into(), data: vec![b'a', 0xD1] };
    assert_eq!(half.written().1, [b'a', 0xD1]);
}

#[test]
fn an_event_is_its_registrations() {
    let e = Event::Key { key: 0x10, side: 0xA1, meta: SHIFT, down: true };
    let key = |key, meta, down| What::Key { key, meta, down };
    for w in [key(0x10, SHIFT, true), key(0xA1, SHIFT, true), What::Any(KEY), What::Any(KEY_DOWN)] {
        assert!(e.is(&w), "{w:?}");
    }
    for w in [key(0xA0, SHIFT, true), key(0x10, 0, true), key(0x10, SHIFT, false), What::Any(KEY_UP), What::Prefix(vec![])] {
        assert!(!e.is(&w), "{w:?}");
    }
    let e = Event::Sync { prefix: "one".into(), data: vec![] };
    assert!(e.is(&What::Prefix("one".into())) && e.is(&What::Any(SYNC_DATA)));
    assert!(!e.is(&What::Prefix("one more".into())) && !e.is(&What::Prefix(vec![])));
}

#[test]
fn an_events_number_is_never_a_handle() {
    let mut told = Told { next: HANDLES - 1, all: BTreeMap::new(), most: FEW };
    let e = Event::Mouse { event: MOUSE_MOVE, button: 0, at: [0; 3], screen: [0; 2] };
    assert_eq!([told.keep(e.clone()), told.keep(e.clone()), told.keep(e)], [HANDLES - 1, 1, 2]);
}
