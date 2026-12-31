use super::*;

/// The button's beside the inventory's title while there's room for it,
/// above it by a longer word: never over it.
#[test]
fn the_button_clear_of_the_title() {
    for i in 0..100 {
        let title = i as f32 * 0.001;
        let ((right, bottom), side) = bag_at(title);
        assert!(right <= TITLE_MIDDLE - title / 2.0 || bottom >= BAG_ABOVE, "{title}");
        assert!((BAG_LEAST..=BAG_SIZE).contains(&side) && right - side > 0.0157, "{title}");
    }
    // "Inventory" in the English game, a word as wide as there's room for it.
    assert_eq!(bag_at(0.0407), (BAG_AT, BAG_SIZE));
    assert_eq!(bag_at(0.0769), ((BAG_AT.0, BAG_ABOVE), BAG_SIZE));
}
