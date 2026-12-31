//! jvm: what wc3-run gives a map besides the game's `common.j`, said in
//! one place, `jvm.j` (this repository's): wc3-rs's editor and its build
//! for jvm read it; this test holds wc3-run to it (each native of it
//! registered with its signature, each registered one in it; its origin
//! frames' kinds those `frames` finds).

/// jvm.j's text.
pub const JVM_J: &str = include_str!("../../jvm.j");

/// The natives it declares (but the features': `features::FEATURES`),
/// registered for every map.
pub fn natives() -> impl Iterator<Item = &'static super::features::Native> {
    [super::frames::NATIVES, super::screen::NATIVES, super::loading::NATIVES, super::reforged::NATIVES, super::reforged_damage::NATIVES, super::reforged_orders::NATIVES, super::reforged_units::NATIVES, super::reforged_abilities::NATIVES, super::reforged_texts::NATIVES, super::reforged_items::NATIVES, super::reforged_fields::NATIVES, super::reforged_unit_fields::NATIVES, super::reforged_effects::NATIVES, super::reforged_marks::NATIVES, super::reforged_input::NATIVES, super::reforged_sounds::NATIVES, super::reforged_camera::NATIVES, super::reforged_interface::NATIVES, super::reforged_objects::NATIVES, super::reforged_world::NATIVES, super::reforged_equipment::NATIVES, super::reforged_water::NATIVES, super::maths::NATIVES].into_iter().chain(super::war3images::NATIVES.iter().copied()).flatten()
}

#[cfg(test)]
#[path = "jvm.test.rs"]
mod tests;
