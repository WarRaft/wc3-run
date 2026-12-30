use super::*;

#[test]
fn a_models_first_texture_is_changed() {
    let mut mdx = b"MDLXVERS\x04\0\0\0\x20\x03\0\0TEXS".to_vec();
    mdx.extend(268u32.to_le_bytes());
    mdx.extend(0u32.to_le_bytes());
    let path = mdx.len();
    mdx.extend(b"ui\\MiniMap\\minimap-item.blp");
    mdx.resize(path + 260 + 4, 0);
    let made = textured(&mdx, "a.blp").unwrap();
    assert_eq!(made.len(), mdx.len());
    assert_eq!(made[..path], mdx[..path]);
    assert_eq!(made[path..path + 8], *b"a.blp\0\0\0");
    assert!(made[path + 5..].iter().all(|b| *b == 0));
    assert_eq!(textured(&mdx, &"a".repeat(260)), None);
    assert_eq!(textured(&mdx[..path], "a.blp"), None);
    assert_eq!(textured(b"MDLX", "a.blp"), None);
}

#[test]
fn a_number_given_up_is_not_given_again_at_once() {
    let mut k = Kept::default();
    let icon = || Icon { at: (0.0, 0.0), unit: None, colour: 0, path: String::new(), fog: 1, visible: true, orphan: false };
    let a = k.number().unwrap();
    k.icons.insert(a, icon());
    let b = k.number().unwrap();
    assert_eq!((a, b), (FIRST, FIRST + 1));
    k.drop_icon(a);
    assert_eq!(k.number(), Some(FIRST + 2));
    // Round, over those there still.
    k.last = LAST;
    k.icons.insert(FIRST, icon());
    assert_eq!(k.number(), Some(FIRST + 1));
}
