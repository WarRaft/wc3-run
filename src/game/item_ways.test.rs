use super::*;

fn off(disabled: bool, flags: u32) -> Off {
    Off { off: true, hidden: false, disabled, flags, done: Vec::new() }
}

/// Plain DisableItem marks the item alone; each flag is of its own kind of
/// abilities.
#[test]
fn a_flag_is_of_its_kind() {
    assert_eq!(to_do(&off(true, COUNT), true, false), 0);
    assert_eq!(to_do(&off(true, COUNT | BASIC), true, false), DISABLED);
    assert_eq!(to_do(&off(true, COUNT | BASIC), false, false), COUNTED);
    assert_eq!(to_do(&off(true, COUNT | ORDERS), true, false), DISABLED);
    assert_eq!(to_do(&off(true, COUNT | ORDERS), false, false), 0);
    assert_eq!(to_do(&off(false, DIRECT_BONUSES), false, false), IDLE);
    assert_eq!(to_do(&off(false, DIRECT_BONUSES), true, false), 0);
    assert_eq!(to_do(&off(true, COUNT | SPELLBOOK), true, true), DISABLED);
    assert_eq!(to_do(&off(true, COUNT | SPELLBOOK), true, false), 0);
}

/// A button goes only with what it's of.
#[test]
fn hidden_with_disabled() {
    assert_eq!(to_do(&Off { hidden: true, ..off(false, AFFECT_UI | BASIC) }, true, false), 0);
    assert_eq!(to_do(&Off { hidden: true, ..off(true, AFFECT_UI | COUNT | BASIC) }, true, false), DISABLED | HIDDEN);
    assert_eq!(to_do(&off(true, AFFECT_UI | COUNT | BASIC), true, false), DISABLED);
}

/// Turned on again, nothing's done whatever the flags.
#[test]
fn on_again_is_nothing() {
    let on = Off { off: false, ..off(false, 127) };
    assert_eq!(to_do(&on, true, true) | to_do(&on, false, false), 0);
}
