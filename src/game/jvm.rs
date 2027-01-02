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
    natives_named().chain(same())
}

fn natives_named() -> impl Iterator<Item = &'static super::features::Native> {
    [super::frames::NATIVES, super::screen::NATIVES, super::loading::NATIVES, super::reforged::NATIVES, super::reforged_damage::NATIVES, super::reforged_orders::NATIVES, super::reforged_units::NATIVES, super::reforged_abilities::NATIVES, super::reforged_texts::NATIVES, super::reforged_items::NATIVES, super::reforged_fields::NATIVES, super::reforged_unit_fields::NATIVES, super::reforged_effects::NATIVES, super::reforged_marks::NATIVES, super::reforged_input::NATIVES, super::reforged_sounds::NATIVES, super::reforged_camera::NATIVES, super::reforged_interface::NATIVES, super::reforged_objects::NATIVES, super::doodads::NATIVES, super::reforged_world::NATIVES, super::reforged_equipment::NATIVES, super::reforged_water::NATIVES, super::projectiles::NATIVES, super::buffs::NATIVES, super::buff_events::NATIVES, super::lightnings::NATIVES, super::text_tags::NATIVES, super::item_stacks::NATIVES, super::item_ways::NATIVES, super::triggers::NATIVES, super::widget_events::NATIVES, super::unit_events::NATIVES, super::illusions::NATIVES, super::maths::NATIVES, super::handles::NATIVES, super::frame_more::NATIVES, super::unit_stats::NATIVES, super::unit_work::NATIVES, super::unit_ways::NATIVES, super::unit_looks::NATIVES, super::type_fields::NATIVES, super::order_handles::NATIVES, super::ability_orders::NATIVES, super::ability_ways::NATIVES, super::player_ways::NATIVES, super::destructable_ways::NATIVES, super::fog_modifiers::NATIVES, super::screen_places::NATIVES, super::texts::NATIVES, super::table_values::NATIVES, super::ground_images::NATIVES, super::ground_places::NATIVES, super::game_rules::NATIVES].into_iter().chain(super::war3images::NATIVES.iter().copied()).chain(super::sprites::NATIVES.iter().copied()).chain(super::frame_cameras::NATIVES.iter().copied()).chain(super::conversions::NATIVES.iter().copied()).chain(super::handlelists::NATIVES.iter().copied()).flatten()
}

/// UjAPI's names of natives that are Reforged's but for the `Blz` before
/// them: the same natives, by both.
const SAME: &[&str] = &[
    "CreateFrame", "CreateFrameByType", "CreateSimpleFrame", "DecPlayerTechResearched", "DestroyFrame", "DisplayChatMessage", "EnableTargetIndicator",
    "ForceHasPlayer", "GetAbsorbingItem", "GetEventAttackType", "GetEventDamageTarget", "GetEventDamageType", "GetEventIsAttack",
    "GetEventWeaponType", "GetFrameByName", "GetItemBooleanField", "GetItemIntegerField", "GetItemRealField", "GetItemStringField", "GetLocale",
    "GetOriginFrame", "GetStackingItemSource", "GetStackingItemTarget", "GetStackingItemTargetPreviousCharges", "GetTriggerFrame",
    "GetTriggerFrameEvent", "GetTriggerPlayerIsKeyDown", "GetTriggerPlayerKey", "GetTriggerPlayerMetaKey", "GetTriggerPlayerMouseButton",
    "GetTriggerSyncData", "GetTriggerSyncPrefix", "GetUnitBooleanField", "GetUnitIntegerField", "GetUnitOrderCount", "GetUnitRealField",
    "GetUnitStringField", "GetUnitWeaponBooleanField", "GetUnitWeaponIntegerField", "GetUnitWeaponRealField", "GetUnitWeaponStringField",
    "HideOriginFrames", "IsKeyPressed", "IsSelectionCircleEnabled", "IsSelectionEnabled", "IsTargetIndicatorEnabled", "IsUnitSelectable",
    "LoadTOCFile", "PauseUnitEx", "QueueBuildOrderById", "QueueImmediateOrderById", "QueueInstantPointOrderById", "QueueInstantTargetOrderById",
    "QueueNeutralImmediateOrderById", "QueueNeutralPointOrderById", "QueueNeutralTargetOrderById", "QueuePointOrderById", "QueueTargetOrderById",
    "SendSyncData", "SetEventAttackType", "SetEventDamage", "SetEventDamageType", "SetEventWeaponType",
    "SetItemBooleanField", "SetItemIntegerField", "SetItemRealField", "SetItemStringField", "SetUnitBooleanField", "SetUnitIntegerField",
    "SetUnitRealField", "SetUnitStringField", "SetUnitWeaponBooleanField", "SetUnitWeaponIntegerField", "SetUnitWeaponRealField",
    "SetUnitWeaponStringField", "TriggerRegisterFrameEvent", "TriggerRegisterPlayerKeyEvent", "TriggerRegisterPlayerSyncEvent", "UnitCancelTimedLife",
    "UnitClearOrders", "UnitForceStopOrder",
];

/// UjAPI's names of frames' natives, and Reforged's they are.
const SAME_AS: &[(&str, &str)] = &[
    ("ClearFrameAllPoints", "BlzFrameClearAllPoints"),
    ("SetFrameRelativePoint", "BlzFrameSetPoint"),
    ("SetFrameAbsolutePoint", "BlzFrameSetAbsPoint"),
    ("ShowFrame", "BlzFrameSetVisible"),
    ("IsFrameVisible", "BlzFrameIsVisible"),
    ("GetFrameChildrenCount", "BlzFrameGetChildrenCount"),
    ("GetFrameChild", "BlzFrameGetChild"),
    ("GetFrameName", "BlzFrameGetName"),
    ("ClickFrame", "BlzFrameClick"),
    ("SetFrameText", "BlzFrameSetText"),
    ("GetFrameText", "BlzFrameGetText"),
    ("SetFrameTextSizeLimit", "BlzFrameSetTextSizeLimit"),
    ("GetFrameTextSizeLimit", "BlzFrameGetTextSizeLimit"),
    ("SetFrameTextColour", "BlzFrameSetTextColor"),
    ("SetFrameModel", "BlzFrameSetModel"),
    ("SetFrameEnabled", "BlzFrameSetEnable"),
    ("SetFrameColour", "BlzFrameSetVertexColor"),
    ("SetFrameAlpha", "BlzFrameSetAlpha"),
    ("GetFrameAlpha", "BlzFrameGetAlpha"),
    ("SetFrameTooltip", "BlzFrameSetTooltip"),
    ("SetFrameMouseCaged", "BlzFrameCageMouse"),
    ("SetFrameValue", "BlzFrameSetValue"),
    ("GetFrameValue", "BlzFrameGetValue"),
    ("SetFrameMinMaxValues", "BlzFrameSetMinMaxValue"),
    ("SetFrameStepSize", "BlzFrameSetStepSize"),
    ("SetFrameSize", "BlzFrameSetSize"),
    ("GetFrameWidth", "BlzFrameGetWidth"),
    ("GetFrameHeight", "BlzFrameGetHeight"),
    ("SetFrameScale", "BlzFrameSetScale"),
    ("SetFramePriority", "BlzFrameSetLevel"),
    ("SetFrameParent", "BlzFrameSetParent"),
    ("SetFrameFont", "BlzFrameSetFont"),
    ("SetFrameTextAlignment", "BlzFrameSetTextAlignment"),
    ("GetTriggerFrameReal", "BlzGetTriggerFrameValue"),
    ("GetTriggerFrameString", "BlzGetTriggerFrameText"),
];

fn same() -> &'static [super::features::Native] {
    static ALL: std::sync::OnceLock<Vec<super::features::Native>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let of = |name: &&'static str| {
            let its = natives_named().find(|n| n.name.strip_prefix("Blz") == Some(name)).unwrap_or_else(|| panic!("no Blz{name}"));
            super::features::Native { name, signature: its.signature, handler: its.handler }
        };
        let as_that = |&(name, blz): &(&'static str, &str)| {
            let its = natives_named().find(|n| n.name == blz).unwrap_or_else(|| panic!("no {blz}"));
            super::features::Native { name, signature: its.signature, handler: its.handler }
        };
        SAME.iter().map(of).chain(SAME_AS.iter().map(as_that)).collect()
    })
}

#[cfg(test)]
#[path = "jvm.test.rs"]
mod tests;
