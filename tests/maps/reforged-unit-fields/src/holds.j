// Every constant set on one hero, one mortar team, one item before the
// save, asked before it and after.
library ReforgedHolds requires ReforgedLines

    globals
        public unit hero
        public unit mortar
        public item thing
    endglobals

    private function B takes boolean b returns string
        if b then
            return "true"
        endif
        return "false"
    endfunction

    private function Set1 takes nothing returns nothing
        call BlzSetItemBooleanField(ReforgedHolds_thing, ITEM_BF_ACTIVELY_USED, not BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_ACTIVELY_USED))
        call BlzSetItemBooleanField(ReforgedHolds_thing, ITEM_BF_CAN_BE_DROPPED, not BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_CAN_BE_DROPPED))
        call BlzSetItemBooleanField(ReforgedHolds_thing, ITEM_BF_CAN_BE_SOLD_TO_MERCHANTS, not BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_CAN_BE_SOLD_TO_MERCHANTS))
        call BlzSetItemBooleanField(ReforgedHolds_thing, ITEM_BF_DROPPED_WHEN_CARRIER_DIES, not BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_DROPPED_WHEN_CARRIER_DIES))
        call BlzSetItemBooleanField(ReforgedHolds_thing, ITEM_BF_INCLUDE_AS_RANDOM_CHOICE, not BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_INCLUDE_AS_RANDOM_CHOICE))
        call BlzSetItemBooleanField(ReforgedHolds_thing, ITEM_BF_PERISHABLE, not BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_PERISHABLE))
        call BlzSetItemBooleanField(ReforgedHolds_thing, ITEM_BF_USE_AUTOMATICALLY_WHEN_ACQUIRED, not BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_USE_AUTOMATICALLY_WHEN_ACQUIRED))
        call BlzSetItemIntegerField(ReforgedHolds_thing, ITEM_IF_ARMOR_TYPE, 1)
        call BlzSetItemIntegerField(ReforgedHolds_thing, ITEM_IF_COOLDOWN_GROUP, 1096905827)
        call BlzSetItemIntegerField(ReforgedHolds_thing, ITEM_IF_HIT_POINTS, 33)
        call BlzSetItemIntegerField(ReforgedHolds_thing, ITEM_IF_LEVEL, 5)
        call BlzSetItemIntegerField(ReforgedHolds_thing, ITEM_IF_MAX_HIT_POINTS, 99)
        call BlzSetItemIntegerField(ReforgedHolds_thing, ITEM_IF_NUMBER_OF_CHARGES, 7)
        call BlzSetItemIntegerField(ReforgedHolds_thing, ITEM_IF_PRIORITY, 9)
        call BlzSetItemIntegerField(ReforgedHolds_thing, ITEM_IF_TINTING_COLOR_ALPHA, 128)
        call BlzSetItemIntegerField(ReforgedHolds_thing, ITEM_IF_TINTING_COLOR_BLUE, 64)
        call BlzSetItemIntegerField(ReforgedHolds_thing, ITEM_IF_TINTING_COLOR_GREEN, 32)
        call BlzSetItemIntegerField(ReforgedHolds_thing, ITEM_IF_TINTING_COLOR_RED, 16)
        call BlzSetItemRealField(ReforgedHolds_thing, ITEM_RF_SCALING_VALUE, 2.5)
        call BlzSetItemStringField(ReforgedHolds_thing, ITEM_SF_MODEL_USED, "units\\human\\Peasant\\Peasant.mdl")
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_DECAYABLE, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_DECAYABLE))
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HAS_WATER_SHADOW, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HAS_WATER_SHADOW))
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HERO_HIDE_HERO_DEATH_MESSAGE, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HERO_HIDE_HERO_DEATH_MESSAGE))
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HERO_HIDE_HERO_INTERFACE_ICON, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HERO_HIDE_HERO_INTERFACE_ICON))
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HERO_HIDE_HERO_MINIMAP_DISPLAY, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HERO_HIDE_HERO_MINIMAP_DISPLAY))
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HIDE_MINIMAP_DISPLAY, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HIDE_MINIMAP_DISPLAY))
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_IS_A_BUILDING, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_IS_A_BUILDING))
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_NEUTRAL_BUILDING_SHOWS_MINIMAP_ICON, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_NEUTRAL_BUILDING_SHOWS_MINIMAP_ICON))
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_RAISABLE, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_RAISABLE))
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_SCALE_PROJECTILES, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_SCALE_PROJECTILES))
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_SELECTION_CIRCLE_ON_WATER, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_SELECTION_CIRCLE_ON_WATER))
        call BlzSetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_USE_EXTENDED_LINE_OF_SIGHT, not BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_USE_EXTENDED_LINE_OF_SIGHT))
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_AGILITY, 33)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_AGILITY_PERMANENT, 34)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_AGILITY_WITH_BONUS, 35)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_ARMOR_TYPE, 5)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_DEFENSE_TYPE, 3)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_ELEVATION_SAMPLE_POINTS, 2)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_FORMATION_RANK, 3)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_GOLD_BOUNTY_AWARDED_BASE, 77)
    endfunction

    private function Set2 takes nothing returns nothing
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_GOLD_BOUNTY_AWARDED_NUMBER_OF_DICE, 3)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_GOLD_BOUNTY_AWARDED_SIDES_PER_DIE, 9)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_HIT_POINTS_REGENERATION_TYPE, 0)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_INTELLIGENCE, 36)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_INTELLIGENCE_PERMANENT, 37)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_INTELLIGENCE_WITH_BONUS, 38)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LEVEL, 9)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LOOPING_FADE_IN_RATE, 640)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LOOPING_FADE_OUT_RATE, 1280)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LUMBER_BOUNTY_AWARDED_BASE, 78)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LUMBER_BOUNTY_AWARDED_NUMBER_OF_DICE, 4)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LUMBER_BOUNTY_AWARDED_SIDES_PER_DIE, 8)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_MOVE_TYPE, 4)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_ORIENTATION_INTERPOLATION, 2)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_PLACEMENT_PREVENTED_BY, 2)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_PRIMARY_ATTRIBUTE, 1)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_STRENGTH, 30)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_STRENGTH_PERMANENT, 31)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_STRENGTH_WITH_BONUS, 32)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_TARGETED_AS, 8)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_TINTING_COLOR_ALPHA, 128)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_TINTING_COLOR_BLUE, 64)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_TINTING_COLOR_GREEN, 32)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_TINTING_COLOR_RED, 16)
        call BlzSetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_UNIT_CLASSIFICATION, 16)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_ACQUISITION_RANGE, 777.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_AGILITY_PER_LEVEL, 4.5)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_ANIMATION_RUN_SPEED, 111.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_ANIMATION_WALK_SPEED, 122.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_CAST_BACK_SWING, 0.75)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_CAST_POINT, 0.25)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_DEATH_TIME, 5.5)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_DEFENSE, 12.5)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_ELEVATION_SAMPLE_RADIUS, 33.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_FLY_HEIGHT, 150.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_FOG_OF_WAR_SAMPLE_RADIUS, 44.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_HIT_POINTS_REGENERATION_RATE, 3.5)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_HP, 99.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_INTELLIGENCE_PER_LEVEL, 5.5)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_MANA, 33.0)
    endfunction

    private function Set3 takes nothing returns nothing
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_MANA_REGENERATION, 2.5)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_MAXIMUM_PITCH_ANGLE_DEGREES, 20.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_MAXIMUM_ROLL_ANGLE_DEGREES, 25.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_MINIMUM_ATTACK_RANGE, 66.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_OCCLUDER_HEIGHT, 88.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_PRIORITY, 7.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_SCALING_VALUE, 1.5)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_SELECTION_CIRCLE_HEIGHT, 55.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_SELECTION_SCALE, 2.5)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_SHADOW_IMAGE_CENTER_X, 60.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_SHADOW_IMAGE_CENTER_Y, 61.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_SHADOW_IMAGE_HEIGHT, 162.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_SHADOW_IMAGE_WIDTH, 163.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_SIGHT_RADIUS, 900.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_SPEED, 250.0)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_STRENGTH_PER_LEVEL, 6.5)
        call BlzSetUnitRealField(ReforgedHolds_hero, UNIT_RF_TURN_RATE, 0.4)
        call BlzSetUnitStringField(ReforgedHolds_hero, UNIT_SF_GROUND_TEXTURE, "HMED")
        call BlzSetUnitStringField(ReforgedHolds_hero, UNIT_SF_NAME, "Named")
        call BlzSetUnitStringField(ReforgedHolds_hero, UNIT_SF_PROPER_NAMES, "Proper")
        call BlzSetUnitStringField(ReforgedHolds_hero, UNIT_SF_SHADOW_IMAGE_UNIT, "ShadowFlyer")
        call BlzSetUnitWeaponBooleanField(ReforgedHolds_mortar, UNIT_WEAPON_BF_ATTACKS_ENABLED, 0, not BlzGetUnitWeaponBooleanField(ReforgedHolds_mortar, UNIT_WEAPON_BF_ATTACKS_ENABLED, 0))
        call BlzSetUnitWeaponBooleanField(ReforgedHolds_mortar, UNIT_WEAPON_BF_ATTACK_PROJECTILE_HOMING_ENABLED, 0, not BlzGetUnitWeaponBooleanField(ReforgedHolds_mortar, UNIT_WEAPON_BF_ATTACK_PROJECTILE_HOMING_ENABLED, 0))
        call BlzSetUnitWeaponBooleanField(ReforgedHolds_mortar, UNIT_WEAPON_BF_ATTACK_SHOW_UI, 0, not BlzGetUnitWeaponBooleanField(ReforgedHolds_mortar, UNIT_WEAPON_BF_ATTACK_SHOW_UI, 0))
        call BlzSetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_AREA_OF_EFFECT_TARGETS, 0, 10)
        call BlzSetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_ATTACK_TYPE, 0, 4)
        call BlzSetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0, 44)
        call BlzSetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_DAMAGE_NUMBER_OF_DICE, 0, 5)
        call BlzSetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_DAMAGE_SIDES_PER_DIE, 0, 6)
        call BlzSetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_MAXIMUM_NUMBER_OF_TARGETS, 0, 4)
        call BlzSetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_TARGETS_ALLOWED, 0, 4)
        call BlzSetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_WEAPON_SOUND, 0, 2)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_FULL_DAMAGE, 0, 51.0)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_MEDIUM_DAMAGE, 0, 102.0)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_SMALL_DAMAGE, 0, 153.0)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_BACKSWING_POINT, 0, 0.66)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_BASE_COOLDOWN, 0, 2.25)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_FACTOR_MEDIUM, 0, 0.45)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_FACTOR_SMALL, 0, 0.35)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_LOSS_FACTOR, 0, 0.55)
    endfunction

    private function Set4 takes nothing returns nothing
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_POINT, 0, 0.44)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_SPILL_DISTANCE, 0, 250.0)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_SPILL_RADIUS, 0, 99.0)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_PROJECTILE_ARC, 0, 0.15)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_PROJECTILE_SPEED, 0, 1234.0)
        call BlzSetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_RANGE, 0, 345.0)
        call BlzSetUnitWeaponStringField(ReforgedHolds_mortar, UNIT_WEAPON_SF_ATTACK_PROJECTILE_ART, 0, "Abilities\\Weapons\\FireBallMissile\\FireBallMissile.mdl")
    endfunction

    private function Get1 takes nothing returns string
        return B(BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_ACTIVELY_USED)) + ", " + B(BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_CAN_BE_DROPPED)) + ", " + B(BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_CAN_BE_SOLD_TO_MERCHANTS)) + ", " + B(BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_DROPPED_WHEN_CARRIER_DIES)) + ", " + B(BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_INCLUDE_AS_RANDOM_CHOICE)) + ", " + B(BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_PERISHABLE)) + ", " + B(BlzGetItemBooleanField(ReforgedHolds_thing, ITEM_BF_USE_AUTOMATICALLY_WHEN_ACQUIRED)) + ", " + I2S(BlzGetItemIntegerField(ReforgedHolds_thing, ITEM_IF_ARMOR_TYPE))
    endfunction

    private function Get2 takes nothing returns string
        return I2S(BlzGetItemIntegerField(ReforgedHolds_thing, ITEM_IF_COOLDOWN_GROUP)) + ", " + I2S(BlzGetItemIntegerField(ReforgedHolds_thing, ITEM_IF_HIT_POINTS)) + ", " + I2S(BlzGetItemIntegerField(ReforgedHolds_thing, ITEM_IF_LEVEL)) + ", " + I2S(BlzGetItemIntegerField(ReforgedHolds_thing, ITEM_IF_MAX_HIT_POINTS)) + ", " + I2S(BlzGetItemIntegerField(ReforgedHolds_thing, ITEM_IF_NUMBER_OF_CHARGES)) + ", " + I2S(BlzGetItemIntegerField(ReforgedHolds_thing, ITEM_IF_PRIORITY)) + ", " + I2S(BlzGetItemIntegerField(ReforgedHolds_thing, ITEM_IF_TINTING_COLOR_ALPHA)) + ", " + I2S(BlzGetItemIntegerField(ReforgedHolds_thing, ITEM_IF_TINTING_COLOR_BLUE))
    endfunction

    private function Get3 takes nothing returns string
        return I2S(BlzGetItemIntegerField(ReforgedHolds_thing, ITEM_IF_TINTING_COLOR_GREEN)) + ", " + I2S(BlzGetItemIntegerField(ReforgedHolds_thing, ITEM_IF_TINTING_COLOR_RED)) + ", " + R2S(BlzGetItemRealField(ReforgedHolds_thing, ITEM_RF_SCALING_VALUE)) + ", " + BlzGetItemStringField(ReforgedHolds_thing, ITEM_SF_MODEL_USED) + ", " + B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_DECAYABLE)) + ", " + B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HAS_WATER_SHADOW)) + ", " + B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HERO_HIDE_HERO_DEATH_MESSAGE)) + ", " + B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HERO_HIDE_HERO_INTERFACE_ICON))
    endfunction

    private function Get4 takes nothing returns string
        return B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HERO_HIDE_HERO_MINIMAP_DISPLAY)) + ", " + B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_HIDE_MINIMAP_DISPLAY)) + ", " + B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_IS_A_BUILDING)) + ", " + B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_NEUTRAL_BUILDING_SHOWS_MINIMAP_ICON)) + ", " + B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_RAISABLE)) + ", " + B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_SCALE_PROJECTILES)) + ", " + B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_SELECTION_CIRCLE_ON_WATER)) + ", " + B(BlzGetUnitBooleanField(ReforgedHolds_hero, UNIT_BF_USE_EXTENDED_LINE_OF_SIGHT))
    endfunction

    private function Get5 takes nothing returns string
        return I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_AGILITY)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_AGILITY_PERMANENT)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_AGILITY_WITH_BONUS)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_ARMOR_TYPE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_DEFENSE_TYPE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_ELEVATION_SAMPLE_POINTS)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_FORMATION_RANK)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_GOLD_BOUNTY_AWARDED_BASE))
    endfunction

    private function Get6 takes nothing returns string
        return I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_GOLD_BOUNTY_AWARDED_NUMBER_OF_DICE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_GOLD_BOUNTY_AWARDED_SIDES_PER_DIE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_HIT_POINTS_REGENERATION_TYPE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_INTELLIGENCE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_INTELLIGENCE_PERMANENT)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_INTELLIGENCE_WITH_BONUS)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LEVEL)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LOOPING_FADE_IN_RATE))
    endfunction

    private function Get7 takes nothing returns string
        return I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LOOPING_FADE_OUT_RATE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LUMBER_BOUNTY_AWARDED_BASE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LUMBER_BOUNTY_AWARDED_NUMBER_OF_DICE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_LUMBER_BOUNTY_AWARDED_SIDES_PER_DIE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_MOVE_TYPE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_ORIENTATION_INTERPOLATION)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_PLACEMENT_PREVENTED_BY)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_PRIMARY_ATTRIBUTE))
    endfunction

    private function Get8 takes nothing returns string
        return I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_STRENGTH)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_STRENGTH_PERMANENT)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_STRENGTH_WITH_BONUS)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_TARGETED_AS)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_TINTING_COLOR_ALPHA)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_TINTING_COLOR_BLUE)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_TINTING_COLOR_GREEN)) + ", " + I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_TINTING_COLOR_RED))
    endfunction

    private function Get9 takes nothing returns string
        return I2S(BlzGetUnitIntegerField(ReforgedHolds_hero, UNIT_IF_UNIT_CLASSIFICATION)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_ACQUISITION_RANGE)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_AGILITY_PER_LEVEL)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_ANIMATION_RUN_SPEED)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_ANIMATION_WALK_SPEED)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_CAST_BACK_SWING)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_CAST_POINT)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_DEATH_TIME))
    endfunction

    private function Get10 takes nothing returns string
        return R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_DEFENSE)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_ELEVATION_SAMPLE_RADIUS)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_FLY_HEIGHT)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_FOG_OF_WAR_SAMPLE_RADIUS)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_HIT_POINTS_REGENERATION_RATE)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_HP)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_INTELLIGENCE_PER_LEVEL)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_MANA))
    endfunction

    private function Get11 takes nothing returns string
        return R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_MANA_REGENERATION)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_MAXIMUM_PITCH_ANGLE_DEGREES)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_MAXIMUM_ROLL_ANGLE_DEGREES)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_MINIMUM_ATTACK_RANGE)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_OCCLUDER_HEIGHT)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_PRIORITY)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_SCALING_VALUE)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_SELECTION_CIRCLE_HEIGHT))
    endfunction

    private function Get12 takes nothing returns string
        return R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_SELECTION_SCALE)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_SHADOW_IMAGE_CENTER_X)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_SHADOW_IMAGE_CENTER_Y)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_SHADOW_IMAGE_HEIGHT)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_SHADOW_IMAGE_WIDTH)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_SIGHT_RADIUS)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_SPEED)) + ", " + R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_STRENGTH_PER_LEVEL))
    endfunction

    private function Get13 takes nothing returns string
        return R2S(BlzGetUnitRealField(ReforgedHolds_hero, UNIT_RF_TURN_RATE)) + ", " + BlzGetUnitStringField(ReforgedHolds_hero, UNIT_SF_GROUND_TEXTURE) + ", " + BlzGetUnitStringField(ReforgedHolds_hero, UNIT_SF_NAME) + ", " + BlzGetUnitStringField(ReforgedHolds_hero, UNIT_SF_PROPER_NAMES) + ", " + BlzGetUnitStringField(ReforgedHolds_hero, UNIT_SF_SHADOW_IMAGE_UNIT) + ", " + B(BlzGetUnitWeaponBooleanField(ReforgedHolds_mortar, UNIT_WEAPON_BF_ATTACKS_ENABLED, 0)) + ", " + B(BlzGetUnitWeaponBooleanField(ReforgedHolds_mortar, UNIT_WEAPON_BF_ATTACK_PROJECTILE_HOMING_ENABLED, 0)) + ", " + B(BlzGetUnitWeaponBooleanField(ReforgedHolds_mortar, UNIT_WEAPON_BF_ATTACK_SHOW_UI, 0))
    endfunction

    private function Get14 takes nothing returns string
        return I2S(BlzGetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_AREA_OF_EFFECT_TARGETS, 0)) + ", " + I2S(BlzGetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_ATTACK_TYPE, 0)) + ", " + I2S(BlzGetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0)) + ", " + I2S(BlzGetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_DAMAGE_NUMBER_OF_DICE, 0)) + ", " + I2S(BlzGetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_DAMAGE_SIDES_PER_DIE, 0)) + ", " + I2S(BlzGetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_MAXIMUM_NUMBER_OF_TARGETS, 0)) + ", " + I2S(BlzGetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_TARGETS_ALLOWED, 0)) + ", " + I2S(BlzGetUnitWeaponIntegerField(ReforgedHolds_mortar, UNIT_WEAPON_IF_ATTACK_WEAPON_SOUND, 0))
    endfunction

    private function Get15 takes nothing returns string
        return R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_FULL_DAMAGE, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_MEDIUM_DAMAGE, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_SMALL_DAMAGE, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_BACKSWING_POINT, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_BASE_COOLDOWN, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_FACTOR_MEDIUM, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_FACTOR_SMALL, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_LOSS_FACTOR, 0))
    endfunction

    private function Get16 takes nothing returns string
        return R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_POINT, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_SPILL_DISTANCE, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_DAMAGE_SPILL_RADIUS, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_PROJECTILE_ARC, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_PROJECTILE_SPEED, 0)) + ", " + R2S(BlzGetUnitWeaponRealField(ReforgedHolds_mortar, UNIT_WEAPON_RF_ATTACK_RANGE, 0)) + ", " + BlzGetUnitWeaponStringField(ReforgedHolds_mortar, UNIT_WEAPON_SF_ATTACK_PROJECTILE_ART, 0)
    endfunction

    public function Set takes nothing returns nothing
        set hero = CreateUnit(Player(1), 'Hamg', -1500.0, 1500.0, 0.0)
        set mortar = CreateUnit(Player(1), 'hmtm', -1200.0, 1500.0, 0.0)
        set thing = CreateItem('phea', -900.0, 1500.0)
        call Set1.execute()
        call Set2.execute()
        call Set3.execute()
        call Set4.execute()
    endfunction

    public function Get takes string when returns nothing
        call Say(when + ": ITEM_BF_ACTIVELY_USED ..", Get1())
        call Say(when + ": ITEM_IF_COOLDOWN_GROUP ..", Get2())
        call Say(when + ": ITEM_IF_TINTING_COLOR_GREEN ..", Get3())
        call Say(when + ": UNIT_BF_HERO_HIDE_HERO_MINIMAP_DISPLAY ..", Get4())
        call Say(when + ": UNIT_IF_AGILITY ..", Get5())
        call Say(when + ": UNIT_IF_GOLD_BOUNTY_AWARDED_NUMBER_OF_DICE ..", Get6())
        call Say(when + ": UNIT_IF_LOOPING_FADE_OUT_RATE ..", Get7())
        call Say(when + ": UNIT_IF_STRENGTH ..", Get8())
        call Say(when + ": UNIT_IF_UNIT_CLASSIFICATION ..", Get9())
        call Say(when + ": UNIT_RF_DEFENSE ..", Get10())
        call Say(when + ": UNIT_RF_MANA_REGENERATION ..", Get11())
        call Say(when + ": UNIT_RF_SELECTION_SCALE ..", Get12())
        call Say(when + ": UNIT_RF_TURN_RATE ..", Get13())
        call Say(when + ": UNIT_WEAPON_IF_ATTACK_AREA_OF_EFFECT_TARGETS ..", Get14())
        call Say(when + ": UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_FULL_DAMAGE ..", Get15())
        call Say(when + ": UNIT_WEAPON_RF_ATTACK_DAMAGE_POINT ..", Get16())
    endfunction

endlibrary
