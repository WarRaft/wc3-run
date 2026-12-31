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
    [super::frames::NATIVES, super::screen::NATIVES, super::loading::NATIVES, super::reforged::NATIVES, super::reforged_damage::NATIVES, super::reforged_orders::NATIVES, super::reforged_units::NATIVES, super::reforged_abilities::NATIVES, super::reforged_texts::NATIVES, super::reforged_items::NATIVES, super::reforged_fields::NATIVES, super::reforged_unit_fields::NATIVES, super::reforged_effects::NATIVES, super::reforged_marks::NATIVES, super::reforged_input::NATIVES, super::reforged_sounds::NATIVES, super::reforged_camera::NATIVES, super::reforged_interface::NATIVES, super::reforged_objects::NATIVES, super::reforged_world::NATIVES, super::reforged_equipment::NATIVES, super::reforged_water::NATIVES, super::maths::NATIVES, super::handles::NATIVES].into_iter().chain(super::war3images::NATIVES.iter().copied()).chain(super::handlelists::NATIVES.iter().copied()).flatten()
}

/// UjAPI's names of natives that are Reforged's but for the `Blz` before
/// them: the same natives, by both.
const SAME: &[&str] = &[
    "AddAbilityBooleanLevelArrayField", "AddAbilityIntegerLevelArrayField", "AddAbilityRealLevelArrayField", "AddAbilityStringLevelArrayField",
    "CreateFrame", "CreateFrameByType", "CreateSimpleFrame", "DecPlayerTechResearched", "DestroyFrame", "DisplayChatMessage", "EnableTargetIndicator",
    "ForceHasPlayer", "GetAbilityBooleanField", "GetAbilityBooleanLevelArrayField", "GetAbilityBooleanLevelField", "GetAbilityIntegerField",
    "GetAbilityIntegerLevelArrayField", "GetAbilityIntegerLevelField", "GetAbilityRealField", "GetAbilityRealLevelArrayField",
    "GetAbilityRealLevelField", "GetAbilityStringField", "GetAbilityStringLevelArrayField", "GetAbilityStringLevelField", "GetAbsorbingItem",
    "GetEventAttackType", "GetEventDamageTarget", "GetEventDamageType", "GetEventIsAttack", "GetEventWeaponType", "GetFrameByName",
    "GetItemAbilityByIndex", "GetItemBooleanField", "GetItemIntegerField", "GetItemRealField", "GetItemStringField", "GetLocale", "GetOriginFrame",
    "GetStackingItemSource", "GetStackingItemTarget", "GetStackingItemTargetPreviousCharges", "GetTriggerFrame", "GetTriggerFrameEvent",
    "GetTriggerPlayerIsKeyDown", "GetTriggerPlayerKey", "GetTriggerPlayerMetaKey", "GetTriggerPlayerMouseButton", "GetTriggerSyncData",
    "GetTriggerSyncPrefix", "GetUnitAbility", "GetUnitAbilityByIndex", "GetUnitBooleanField", "GetUnitIntegerField", "GetUnitOrderCount",
    "GetUnitRealField", "GetUnitStringField", "GetUnitWeaponBooleanField", "GetUnitWeaponIntegerField", "GetUnitWeaponRealField",
    "GetUnitWeaponStringField", "HideOriginFrames", "IsKeyPressed", "IsSelectionCircleEnabled", "IsSelectionEnabled", "IsTargetIndicatorEnabled",
    "IsUnitSelectable", "LoadTOCFile", "PauseUnitEx", "QueueBuildOrderById", "QueueImmediateOrderById", "QueueInstantPointOrderById",
    "QueueInstantTargetOrderById", "QueueNeutralImmediateOrderById", "QueueNeutralPointOrderById", "QueueNeutralTargetOrderById",
    "QueuePointOrderById", "QueueTargetOrderById", "RemoveAbilityBooleanLevelArrayField", "RemoveAbilityIntegerLevelArrayField",
    "RemoveAbilityRealLevelArrayField", "RemoveAbilityStringLevelArrayField", "SendSyncData", "SetAbilityBooleanField",
    "SetAbilityBooleanLevelArrayField", "SetAbilityBooleanLevelField", "SetAbilityIntegerField", "SetAbilityIntegerLevelArrayField",
    "SetAbilityIntegerLevelField", "SetAbilityRealField", "SetAbilityRealLevelArrayField", "SetAbilityRealLevelField", "SetAbilityStringField",
    "SetAbilityStringLevelArrayField", "SetAbilityStringLevelField", "SetEventAttackType", "SetEventDamage", "SetEventDamageType",
    "SetEventWeaponType", "SetItemBooleanField", "SetItemIntegerField", "SetItemRealField", "SetItemStringField", "SetUnitBooleanField",
    "SetUnitIntegerField", "SetUnitRealField", "SetUnitStringField", "SetUnitWeaponBooleanField", "SetUnitWeaponIntegerField",
    "SetUnitWeaponRealField", "SetUnitWeaponStringField", "TriggerRegisterFrameEvent", "TriggerRegisterPlayerKeyEvent",
    "TriggerRegisterPlayerSyncEvent", "UnitCancelTimedLife", "UnitClearOrders", "UnitForceStopOrder",
];

fn same() -> &'static [super::features::Native] {
    static ALL: std::sync::OnceLock<Vec<super::features::Native>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let of = |name: &&'static str| {
            let its = natives_named().find(|n| n.name.strip_prefix("Blz") == Some(name)).unwrap_or_else(|| panic!("no Blz{name}"));
            super::features::Native { name, signature: its.signature, handler: its.handler }
        };
        SAME.iter().map(of).collect()
    })
}

#[cfg(test)]
#[path = "jvm.test.rs"]
mod tests;
