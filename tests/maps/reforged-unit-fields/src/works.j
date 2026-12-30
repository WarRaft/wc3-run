// What a field set does in the game: numbers it changes, one thing a line.
library ReforgedWorks requires ReforgedLines

    globals
        private unit array who
        private real array was
        private real now = 0.0
        private integer hits = 0
        private string blows = ""
        private timer clock
        private real cast = 0.0
        private string casts = ""
        private item kept
        private unit owner
        private unit target
    endglobals

    private function B takes boolean b returns string
        if b then
            return "true"
        endif
        return "false"
    endfunction

    private function Tenths takes real r returns string
        return I2S(R2I(r * 10.0 + 0.5))
    endfunction

    private function One takes integer p, integer kind, real x, real y returns unit
        return CreateUnit(Player(p), kind, x, y, 0.0)
    endfunction

    // Of those it isn't: a null, one removed, a code of no field, of
    // another kind, a weapon there isn't.
    private function None takes nothing returns nothing
        local unit no = null
        local item missing = null
        local unit u = One(1, 'hfoo', -1500.0, 1500.0)
        local unit farm = One(1, 'hhou', -2500.0, 2500.0)
        call Say("nobody's", I2S(BlzGetUnitIntegerField(no, UNIT_IF_LEVEL)) + " " + B(BlzSetUnitIntegerField(no, UNIT_IF_LEVEL, 3)) + " " + B(BlzSetUnitRealField(no, UNIT_RF_HP, 3.0)) + " " + B(BlzGetUnitBooleanField(no, UNIT_BF_RAISABLE)) + " [" + BlzGetUnitStringField(no, UNIT_SF_NAME) + "]")
        call Say("nobody's weapon", I2S(BlzGetUnitWeaponIntegerField(no, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0)) + " " + B(BlzSetUnitWeaponRealField(no, UNIT_WEAPON_RF_ATTACK_RANGE, 0, 3.0)))
        call Say("no item's", I2S(BlzGetItemIntegerField(missing, ITEM_IF_LEVEL)) + " " + B(BlzSetItemRealField(missing, ITEM_RF_SCALING_VALUE, 3.0)) + " " + B(BlzSetItemStringField(missing, ITEM_SF_MODEL_USED, "x.mdl")))
        call Say("no such field", I2S(BlzGetUnitIntegerField(u, ConvertUnitIntegerField('zzzz'))) + " " + B(BlzSetUnitIntegerField(u, ConvertUnitIntegerField('zzzz'), 3)) + " " + B(BlzSetUnitIntegerField(u, ConvertUnitIntegerField(0), 3)))
        call Say("a weapon there isn't", I2S(BlzGetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 2)) + " " + B(BlzSetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 2, 3)) + " " + B(BlzSetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, -1, 3)))
        call Say("a real by an integer's", I2S(BlzGetUnitIntegerField(u, ConvertUnitIntegerField('umvc'))) + " " + B(BlzSetUnitIntegerField(u, ConvertUnitIntegerField('umvc'), 100)) + " " + R2S(GetUnitMoveSpeed(u)))
        call Say("an integer by a real's", R2S(BlzGetUnitRealField(u, ConvertUnitRealField('ulev'))) + " " + B(BlzSetUnitRealField(u, ConvertUnitRealField('ulev'), 7.0)) + " " + I2S(GetUnitLevel(u)))
        call Say("no hero's strength", I2S(BlzGetUnitIntegerField(u, UNIT_IF_STRENGTH)) + " " + B(BlzSetUnitIntegerField(u, UNIT_IF_STRENGTH, 20)) + " " + R2S(BlzGetUnitRealField(u, UNIT_RF_AGILITY_PER_LEVEL)) + " " + B(BlzSetUnitRealField(u, UNIT_RF_AGILITY_PER_LEVEL, 2.0)) + " [" + BlzGetUnitStringField(u, UNIT_SF_PROPER_NAMES) + "]")
        call Say("a farm's place", I2S(BlzGetUnitIntegerField(farm, UNIT_IF_PLACEMENT_PREVENTED_BY)) + " " + B(BlzSetUnitIntegerField(farm, UNIT_IF_PLACEMENT_PREVENTED_BY, 2)))
        call Say("a farm's weapon", I2S(BlzGetUnitWeaponIntegerField(farm, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0)) + " " + B(BlzSetUnitWeaponIntegerField(farm, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0, 3)) + " " + B(BlzSetUnitWeaponRealField(farm, UNIT_WEAPON_RF_ATTACK_RANGE, 0, 3.0)) + " " + B(BlzSetUnitWeaponBooleanField(farm, UNIT_WEAPON_BF_ATTACKS_ENABLED, 0, true)) + " " + B(BlzSetUnitWeaponStringField(farm, UNIT_WEAPON_SF_ATTACK_PROJECTILE_ART, 0, "x.mdl")))
        call Say("a sword's sound", I2S(BlzGetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_WEAPON_SOUND, 0)))
        call RemoveUnit(farm)
        set farm = null
        call Say("no such armour", B(BlzSetUnitIntegerField(u, UNIT_IF_DEFENSE_TYPE, 99)) + " " + I2S(BlzGetUnitIntegerField(u, UNIT_IF_DEFENSE_TYPE)))
        call RemoveUnit(u)
        call Say("one removed", I2S(BlzGetUnitIntegerField(u, UNIT_IF_LEVEL)) + " " + B(BlzSetUnitIntegerField(u, UNIT_IF_LEVEL, 3)))
        set u = null
    endfunction

    private function Lost takes unit from, unit u, attacktype a returns string
        local real life = GetWidgetLife(u)
        call UnitDamageTarget(from, u, 100.0, true, false, a, DAMAGE_TYPE_NORMAL, null)
        set life = life - GetWidgetLife(u)
        return R2S(life)
    endfunction

    private function Kinds takes nothing returns nothing
        local unit from = One(0, 'hpea', -1500.0, 1500.0)
        local unit u = One(1, 'hfoo', -1200.0, 1500.0)
        local unit h = One(1, 'Hamg', -900.0, 1500.0)
        local real life
        call BlzSetUnitRealField(u, UNIT_RF_DEFENSE, 0.0)
        call Say("magic on large armour, on a hero's", Lost(from, u, ATTACK_TYPE_MAGIC))
        call BlzSetUnitIntegerField(u, UNIT_IF_DEFENSE_TYPE, 5)
        call Say("on it", Lost(from, u, ATTACK_TYPE_MAGIC))
        call Say("undead", B(IsUnitType(u, UNIT_TYPE_UNDEAD)))
        call BlzSetUnitIntegerField(u, UNIT_IF_UNIT_CLASSIFICATION, 2)
        call Say("classified so", B(IsUnitType(u, UNIT_TYPE_UNDEAD)))
        call BlzSetUnitIntegerField(u, UNIT_IF_LEVEL, 7)
        call Say("level", I2S(GetUnitLevel(u)))
        call BlzSetUnitIntegerField(u, UNIT_IF_MOVE_TYPE, 2)
        call Say("moves by air", B(IsUnitType(u, UNIT_TYPE_FLYING)))
        call SetHeroLevel(h, 5, false)
        set life = GetUnitState(h, UNIT_STATE_MAX_LIFE)
        call BlzSetUnitRealField(h, UNIT_RF_STRENGTH_PER_LEVEL, 11.8)
        call Say("10 of strength a level more at level 5", I2S(GetHeroStr(h, false)) + " " + R2S(GetUnitState(h, UNIT_STATE_MAX_LIFE) - life))
        call UnitAddItemById(h, 'bgst')
        call Say("a belt on: strength, with it", I2S(BlzGetUnitIntegerField(h, UNIT_IF_STRENGTH)) + " " + I2S(BlzGetUnitIntegerField(h, UNIT_IF_STRENGTH_WITH_BONUS)))
        call BlzSetUnitIntegerField(h, UNIT_IF_STRENGTH_WITH_BONUS, 100)
        call Say("100 with it", I2S(GetHeroStr(h, false)) + " " + I2S(GetHeroStr(h, true)))
        call BlzSetUnitStringField(h, UNIT_SF_NAME, "Mage")
        call BlzSetUnitStringField(h, UNIT_SF_PROPER_NAMES, "Antonidas")
        call Say("named", GetUnitName(h) + ", " + GetHeroProperName(h))
        call RemoveUnit(from)
        call RemoveUnit(u)
        call RemoveUnit(h)
        set from = null
        set u = null
        set h = null
    endfunction

    private function Demon takes unit u returns nothing
        call SetHeroLevel(u, 6, false)
        call SelectHeroSkill(u, 'AEme')
        call SetUnitState(u, UNIT_STATE_MANA, 300.0)
        call IssueImmediateOrder(u, "metamorphosis")
    endfunction

    // A demon hunter becomes a demon: what's of the new type then.
    private function Morph takes nothing returns nothing
        local unit u = One(1, 'Edem', -3500.0, 3500.0)
        call BlzSetUnitIntegerField(u, UNIT_IF_LEVEL, 9)
        call BlzSetUnitIntegerField(u, UNIT_IF_GOLD_BOUNTY_AWARDED_BASE, 90)
        call BlzSetUnitIntegerField(u, UNIT_IF_DEFENSE_TYPE, 6)
        call BlzSetUnitRealField(u, UNIT_RF_SELECTION_SCALE, 4.0)
        call BlzSetUnitRealField(u, UNIT_RF_CAST_POINT, 4.0)
        call BlzSetUnitRealField(u, UNIT_RF_SIGHT_RADIUS, 700.0)
        call BlzSetUnitIntegerField(u, UNIT_IF_UNIT_CLASSIFICATION, 8)
        call BlzSetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0, 500)
        call BlzSetUnitStringField(u, UNIT_SF_NAME, "Illidan")
        call BlzSetUnitIntegerField(u, UNIT_IF_TINTING_COLOR_RED, 7)
        call BlzSetUnitRealField(u, UNIT_RF_SCALING_VALUE, 0.5)
        call BlzSetUnitRealField(u, UNIT_RF_SPEED, 123.0)
        call BlzSetUnitRealField(u, UNIT_RF_HP, 77.0)
        call BlzSetUnitRealField(u, UNIT_RF_DEFENSE, 55.0)
        call BlzSetUnitRealField(u, UNIT_RF_ACQUISITION_RANGE, 222.0)
        call BlzSetUnitRealField(u, UNIT_RF_STRENGTH_PER_LEVEL, 9.0)
        call BlzSetUnitRealField(u, UNIT_RF_HIT_POINTS_REGENERATION_RATE, 3.0)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_RANGE, 0, 432.0)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_BASE_COOLDOWN, 0, 4.5)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_PROJECTILE_SPEED, 0, 432.0)
        set who[12] = u
        set who[15] = One(1, 'Edem', -3200.0, 3500.0)
        call Demon(who[15])
        call Demon(u)
        set u = null
    endfunction

    private function Now takes unit u returns string
        return I2S(BlzGetUnitIntegerField(u, UNIT_IF_TINTING_COLOR_RED)) + " " + R2S(BlzGetUnitRealField(u, UNIT_RF_SCALING_VALUE)) + " " + R2S(BlzGetUnitRealField(u, UNIT_RF_SPEED)) + " " + R2S(BlzGetUnitRealField(u, UNIT_RF_DEFENSE)) + " " + R2S(BlzGetUnitRealField(u, UNIT_RF_ACQUISITION_RANGE)) + " " + R2S(BlzGetUnitRealField(u, UNIT_RF_STRENGTH_PER_LEVEL)) + " " + R2S(BlzGetUnitRealField(u, UNIT_RF_HIT_POINTS_REGENERATION_RATE)) + "; " + R2S(BlzGetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_RANGE, 0)) + " " + R2S(BlzGetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_BASE_COOLDOWN, 0)) + " " + R2S(BlzGetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_PROJECTILE_SPEED, 0))
    endfunction

    private function Morphed takes nothing returns nothing
        local unit u = who[12]
        local unit new
        set new = One(1, GetUnitTypeId(u), -1300.0, 1200.0)
        call SetHeroLevel(new, 6, false)
        call Say("one with nothing set became another", B(GetUnitTypeId(who[15]) != 'Edem'))
        call RemoveUnit(who[15])
        call Say("became another", B(GetUnitTypeId(u) != 'Edem') + " " + GetUnitName(u))
        call Say("as a new one: level, bounty, armour", B(BlzGetUnitIntegerField(u, UNIT_IF_LEVEL) == BlzGetUnitIntegerField(new, UNIT_IF_LEVEL)) + " " + B(BlzGetUnitIntegerField(u, UNIT_IF_GOLD_BOUNTY_AWARDED_BASE) == BlzGetUnitIntegerField(new, UNIT_IF_GOLD_BOUNTY_AWARDED_BASE)) + " " + B(BlzGetUnitIntegerField(u, UNIT_IF_DEFENSE_TYPE) == BlzGetUnitIntegerField(new, UNIT_IF_DEFENSE_TYPE)))
        call Say("circle, cast point, sight", B(BlzGetUnitRealField(u, UNIT_RF_SELECTION_SCALE) == BlzGetUnitRealField(new, UNIT_RF_SELECTION_SCALE)) + " " + B(BlzGetUnitRealField(u, UNIT_RF_CAST_POINT) == BlzGetUnitRealField(new, UNIT_RF_CAST_POINT)) + " " + B(BlzGetUnitRealField(u, UNIT_RF_SIGHT_RADIUS) == BlzGetUnitRealField(new, UNIT_RF_SIGHT_RADIUS)))
        call Say("tint, scale, speed, armour, acquisition, growth; range, cooldown, missile", Now(u))
        call Say("a new one's", Now(new))
        call Say("classification", B(BlzGetUnitIntegerField(u, UNIT_IF_UNIT_CLASSIFICATION) == BlzGetUnitIntegerField(new, UNIT_IF_UNIT_CLASSIFICATION)))
        call Say("damage, of a new one", I2S(BlzGetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0)) + ", " + I2S(BlzGetUnitWeaponIntegerField(new, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0)))
        call RemoveUnit(u)
        call RemoveUnit(new)
        set u = null
        set new = null
    endfunction

    private function Gold takes nothing returns string
        return I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD)) + " " + I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_LUMBER))
    endfunction

    private function Bounty takes unit u returns string
        local unit from = One(0, 'hpea', -1500.0, 900.0)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD, 0)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_LUMBER, 0)
        call SetPlayerState(GetOwningPlayer(u), PLAYER_STATE_GIVES_BOUNTY, 1)
        call UnitDamageTarget(from, u, 100000.0, true, false, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL, null)
        call SetPlayerState(GetOwningPlayer(u), PLAYER_STATE_GIVES_BOUNTY, 0)
        call RemoveUnit(from)
        set from = null
        return Gold()
    endfunction

    public function Rich takes real x, real y returns unit
        local unit u = One(1, 'hfoo', x, y)
        call BlzSetUnitIntegerField(u, UNIT_IF_GOLD_BOUNTY_AWARDED_BASE, 99)
        call BlzSetUnitIntegerField(u, UNIT_IF_GOLD_BOUNTY_AWARDED_NUMBER_OF_DICE, 1)
        call BlzSetUnitIntegerField(u, UNIT_IF_GOLD_BOUNTY_AWARDED_SIDES_PER_DIE, 1)
        call BlzSetUnitIntegerField(u, UNIT_IF_LUMBER_BOUNTY_AWARDED_BASE, 49)
        call BlzSetUnitIntegerField(u, UNIT_IF_LUMBER_BOUNTY_AWARDED_NUMBER_OF_DICE, 1)
        call BlzSetUnitIntegerField(u, UNIT_IF_LUMBER_BOUNTY_AWARDED_SIDES_PER_DIE, 1)
        return u
    endfunction

    public function Killed takes string what, unit u returns nothing
        call Say(what, Bounty(u))
    endfunction

    // Items.

    private function Items takes nothing returns nothing
        local unit h = One(0, 'Hamg', -1500.0, 300.0)
        local item i = CreateItem('phea', -1500.0, 250.0)
        local item second
        local item other
        call BlzSetItemIntegerField(i, ITEM_IF_LEVEL, 6)
        call Say("an item's level", I2S(GetItemLevel(i)))
        call BlzSetItemBooleanField(i, ITEM_BF_CAN_BE_SOLD_TO_MERCHANTS, false)
        call Say("may be sold", B(IsItemPawnable(i)))
        call BlzSetItemIntegerField(i, ITEM_IF_MAX_HIT_POINTS, 500)
        call BlzSetItemIntegerField(i, ITEM_IF_HIT_POINTS, 400)
        call Say("its life", R2S(GetWidgetLife(i)))
        call BlzSetItemIntegerField(i, ITEM_IF_NUMBER_OF_CHARGES, 3)
        call Say("charges", I2S(GetItemCharges(i)))
        call UnitAddItem(h, i)
        call BlzSetItemBooleanField(i, ITEM_BF_CAN_BE_DROPPED, false)
        call Say("may be dropped", B(UnitDropItemPoint(h, i, -1500.0, 100.0)) + " " + B(UnitHasItem(h, i)))
        set second = CreateItem('phea', -1500.0, 250.0)
        call UnitAddItem(h, second)
        set other = CreateItem('phea', -1500.0, 250.0)
        call UnitAddItem(h, other)
        call BlzSetItemIntegerField(other, ITEM_IF_COOLDOWN_GROUP, 'AIzz')
        call SetWidgetLife(h, 10.0)
        call Say("used", B(UnitUseItem(h, i)))
        call SetWidgetLife(h, 10.0)
        call Say("another at once", B(UnitUseItem(h, second)))
        call Say("one of its own cooldown", B(UnitUseItem(h, other)))
        call RemoveUnit(h)
        call RemoveItem(i)
        call RemoveItem(second)
        call RemoveItem(other)
        // Used as it's taken.
        set h = One(0, 'Hamg', -1500.0, 0.0)
        set i = CreateItem('phea', -1500.0, 50.0)
        call BlzSetItemBooleanField(i, ITEM_BF_USE_AUTOMATICALLY_WHEN_ACQUIRED, true)
        call Say("a powerup", B(IsItemPowerup(i)))
        call SetWidgetLife(h, 10.0)
        call UnitAddItem(h, i)
        call Say("taken: life, has it", R2S(GetWidgetLife(h)) + " " + B(UnitHasItem(h, i)))
        call RemoveUnit(h)
        // Not perishing by its last use.
        set h = One(0, 'Hamg', -1500.0, 0.0)
        set i = UnitAddItemById(h, 'phea')
        call BlzSetItemBooleanField(i, ITEM_BF_PERISHABLE, false)
        call BlzSetItemBooleanField(i, ITEM_BF_DROPPED_WHEN_CARRIER_DIES, true)
        call SetWidgetLife(h, 10.0)
        call UnitUseItem(h, i)
        set owner = h
        set kept = i
        set i = UnitAddItemById(h, 'phea')
        call BlzSetItemBooleanField(i, ITEM_BF_ACTIVELY_USED, false)
        call Say("not for use", B(UnitUseItem(h, i)))
        call RemoveItem(i)
        set h = null
        set i = null
        set second = null
        set other = null
    endfunction

    private function ItemsAfter takes nothing returns nothing
        call Say("its last charge used", B(UnitHasItem(owner, kept)) + " " + I2S(GetItemCharges(kept)))
        call KillUnit(owner)
        call Say("dropped as he died", B(not IsItemOwned(kept)))
        call RemoveItem(kept)
        call RemoveUnit(owner)
    endfunction

    // What takes time: pairs of units, one with the field set.

    private function Tick takes nothing returns nothing
        set now = now + 0.05
    endfunction

    private function OnBlow takes nothing returns nothing
        if GetEventDamage() > 0.0 then
            set hits = hits + 1
            if hits < 40 then
                call Say("hit", GetUnitName(GetEventDamageSource()) + " " + GetUnitName(GetTriggerUnit()) + " " + R2S(GetEventDamage()) + " at " + Tenths(now))
            endif
        endif
    endfunction

    private function Watched takes trigger t, string name, integer kind, real x, real y returns unit
        local unit u = One(1, kind, x, y)
        call BlzSetUnitName(u, name)
        call BlzSetUnitArmor(u, 0.0)
        call SetUnitInvulnerable(u, false)
        call PauseUnit(u, true)
        call TriggerRegisterUnitEvent(t, u, EVENT_UNIT_DAMAGED)
        return u
    endfunction

    // One blow, then no more.
    private function Fighter takes string name, integer kind, real x, real y returns unit
        local unit u = One(0, kind, x, y)
        call BlzSetUnitName(u, name)
        call BlzSetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_DAMAGE_NUMBER_OF_DICE, 0, 1)
        call BlzSetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_DAMAGE_SIDES_PER_DIE, 0, 1)
        call BlzSetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0, 19)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_BASE_COOLDOWN, 0, 100.0)
        call BlzSetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_ATTACK_TYPE, 0, 5)
        return u
    endfunction

    private function Fights takes nothing returns nothing
        local trigger t = CreateTrigger()
        local unit u
        local unit h
        call TriggerAddAction(t, function OnBlow)
        // (Out of the others' way: each row 600 apart.)
        set u = Fighter("an archer", 'earc', -600.0, 1500.0)
        call IssueTargetOrder(u, "attack", Watched(t, "A", 'hpea', -200.0, 1500.0))
        set u = Fighter("one of slow arrows", 'earc', 600.0, 1500.0)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_PROJECTILE_SPEED, 0, 200.0)
        call IssueTargetOrder(u, "attack", Watched(t, "B", 'hpea', 1000.0, 1500.0))
        set u = Fighter("one of a late blow", 'earc', -600.0, 1000.0)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_DAMAGE_POINT, 0, 2.0)
        call IssueTargetOrder(u, "attack", Watched(t, "C", 'hpea', -200.0, 1000.0))
        set u = Fighter("one of a long shot", 'earc', 600.0, 1000.0)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_RANGE, 0, 900.0)
        call IssueTargetOrder(u, "attack", Watched(t, "D", 'hpea', 1500.0, 1000.0))
        set target = u
        // Who may be hit: by what one's weapon is for, what the other is.
        set u = Fighter("a footman", 'hfoo', -900.0, 2500.0)
        call IssueTargetOrder(u, "attack", Watched(t, "I", 'hpea', -800.0, 2500.0))
        set u = Fighter("a footman and one in the air", 'hfoo', -300.0, 2500.0)
        set h = Watched(t, "J", 'hpea', -200.0, 2500.0)
        call BlzSetUnitIntegerField(h, UNIT_IF_TARGETED_AS, 4)
        call IssueTargetOrder(u, "attack", h)
        set u = Fighter("one for those in the air", 'hfoo', 300.0, 2500.0)
        call BlzSetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_TARGETS_ALLOWED, 0, 4)
        set h = Watched(t, "K", 'hpea', 400.0, 2500.0)
        call BlzSetUnitIntegerField(h, UNIT_IF_TARGETED_AS, 4)
        call IssueTargetOrder(u, "attack", h)
        set u = Fighter("one unarmed", 'hfoo', 900.0, 2500.0)
        call BlzSetUnitWeaponBooleanField(u, UNIT_WEAPON_BF_ATTACKS_ENABLED, 0, false)
        call IssueTargetOrder(u, "attack", Watched(t, "L", 'hpea', 1000.0, 2500.0))
        // A mortar: all of its blow within 300, the rest by halves.
        set u = Fighter("a mortar", 'hmtm', -900.0, 300.0)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_FULL_DAMAGE, 0, 100.0)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_MEDIUM_DAMAGE, 0, 300.0)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_SMALL_DAMAGE, 0, 500.0)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_DAMAGE_FACTOR_MEDIUM, 0, 0.5)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_DAMAGE_FACTOR_SMALL, 0, 0.25)
        call Watched(t, "200 away", 'hfoo', -200.0, 500.0)
        call Watched(t, "400 away", 'hfoo', -200.0, 700.0)
        call IssueTargetOrder(u, "attack", Watched(t, "E", 'hfoo', -200.0, 300.0))
        // A huntress: four in turn, each half of the last.
        set u = Fighter("a huntress", 'esen', 600.0, 300.0)
        call BlzSetUnitWeaponIntegerField(u, UNIT_WEAPON_IF_ATTACK_MAXIMUM_NUMBER_OF_TARGETS, 0, 4)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_DAMAGE_LOSS_FACTOR, 0, 0.5)
        call BlzSetUnitWeaponRealField(u, UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_FULL_DAMAGE, 0, 500.0)
        call Watched(t, "2nd", 'hfoo', 900.0, 300.0)
        call Watched(t, "3rd", 'hfoo', 1000.0, 400.0)
        call Watched(t, "4th", 'hfoo', 1100.0, 300.0)
        call Watched(t, "5th", 'hfoo', 1200.0, 400.0)
        call IssueTargetOrder(u, "attack", Watched(t, "F", 'hfoo', 800.0, 300.0))
        // A hero's damage by another attribute.
        set h = Fighter("by intelligence", 'Hamg', -600.0, -300.0)
        call SetHeroStr(h, 100, true)
        call IssueTargetOrder(h, "attack", Watched(t, "G", 'hfoo', -300.0, -300.0))
        set h = Fighter("by strength", 'Hamg', 600.0, -300.0)
        call SetHeroStr(h, 100, true)
        call BlzSetUnitIntegerField(h, UNIT_IF_PRIMARY_ATTRIBUTE, 1)
        call IssueTargetOrder(h, "attack", Watched(t, "H", 'hfoo', 900.0, -300.0))
        set t = null
        set u = null
        set h = null
    endfunction

    private function OnCast takes nothing returns nothing
        if GetTriggerEventId() == EVENT_PLAYER_UNIT_SPELL_CHANNEL then
            set was[20] = now
        endif
        if GetTriggerEventId() == EVENT_PLAYER_UNIT_SPELL_EFFECT then
            set was[21] = now
            call Say("cast by " + GetUnitName(GetTriggerUnit()) + " after", Tenths(now - was[20]))
        endif
        if GetTriggerEventId() == EVENT_PLAYER_UNIT_SPELL_FINISH then
            call Say("done after", Tenths(now - was[21]))
        endif
    endfunction

    private function Caster takes string name, real point, real after returns nothing
        local unit u = One(0, 'Hmkg', -600.0, -900.0)
        local unit other = One(1, 'hfoo', -400.0, -900.0)
        call BlzSetUnitName(u, name)
        call PauseUnit(other, true)
        call BlzSetUnitRealField(u, UNIT_RF_CAST_POINT, point)
        call BlzSetUnitRealField(u, UNIT_RF_CAST_BACK_SWING, after)
        call SelectHeroSkill(u, 'AHtb')
        call IssueTargetOrder(u, "thunderbolt", other)
        set who[0] = u
        set who[1] = other
        set u = null
        set other = null
    endfunction

    private function Quick takes nothing returns nothing
        call RemoveUnit(who[0])
        call RemoveUnit(who[1])
        call Caster("one quick", 0.1, 0.3)
    endfunction

    private function Slow takes nothing returns nothing
        call RemoveUnit(who[0])
        call RemoveUnit(who[1])
        call Caster("one slow", 1.5, 1.0)
    endfunction

    private function Grow takes integer i, integer kind returns unit
        set who[i] = One(0, kind, 1500.0, -300.0 - 150.0 * (i - 2))
        call PauseUnit(who[i], true)
        call SetWidgetLife(who[i], 100.0)
        return who[i]
    endfunction

    // Life, mana, moves, sight, death by the time.
    private function Begin takes nothing returns nothing
        local unit u
        set u = Grow(2, 'hfoo')
        call BlzSetUnitRealField(u, UNIT_RF_HIT_POINTS_REGENERATION_RATE, 50.0)
        set u = Grow(3, 'hfoo')
        call BlzSetUnitRealField(u, UNIT_RF_HIT_POINTS_REGENERATION_RATE, 50.0)
        call BlzSetUnitIntegerField(u, UNIT_IF_HIT_POINTS_REGENERATION_TYPE, 0)
        set u = Grow(4, 'hfoo')
        call BlzSetUnitRealField(u, UNIT_RF_HIT_POINTS_REGENERATION_RATE, 50.0)
        call BlzSetUnitIntegerField(u, UNIT_IF_HIT_POINTS_REGENERATION_TYPE, 4)
        set u = Grow(5, 'Hamg')
        call BlzSetUnitRealField(u, UNIT_RF_MANA_REGENERATION, 40.0)
        call BlzSetUnitRealField(u, UNIT_RF_MANA, 10.0)
        // Two walk.
        set who[6] = One(0, 'hfoo', -1500.0, -1200.0)
        call IssuePointOrder(who[6], "move", 1500.0, -1200.0)
        set who[7] = One(0, 'hfoo', -1500.0, -1500.0)
        call BlzSetUnitRealField(who[7], UNIT_RF_SPEED, 100.0)
        call IssuePointOrder(who[7], "move", 1500.0, -1500.0)
        // Two die: one leaves no corpse, at once.
        set who[8] = One(1, 'hfoo', 1500.0, -1100.0)
        call KillUnit(who[8])
        set who[9] = One(1, 'hfoo', 1500.0, -1200.0)
        call BlzSetUnitBooleanField(who[9], UNIT_BF_DECAYABLE, false)
        call BlzSetUnitRealField(who[9], UNIT_RF_DEATH_TIME, 0.5)
        call KillUnit(who[9])
        set u = null
    endfunction

    private function Seen takes nothing returns nothing
        call Say("life after 2 s", R2S(GetWidgetLife(who[2])))
        call Say("with no growth", R2S(GetWidgetLife(who[3])))
        call Say("by night only", R2S(GetWidgetLife(who[4])))
        call Say("mana", R2S(GetUnitState(who[5], UNIT_STATE_MANA)))
        call Say("walked", I2S(R2I(GetUnitX(who[6]) + 1500.0)) + ", slowly " + I2S(R2I(GetUnitX(who[7]) + 1500.0)))
        call Say("a corpse is left", B(GetUnitTypeId(who[8]) != 0) + ", " + B(GetUnitTypeId(who[9]) != 0))
        call Say("shot from", I2S(R2I(GetUnitX(target))))
    endfunction

    // A paladin raises the dead near him, those who may be.
    private function Raiser takes real x, real y, boolean may returns unit
        local unit u = One(0, 'Hpal', x, y)
        local unit dead = One(0, 'hfoo', x + 100.0, y)
        call SetHeroLevel(u, 6, false)
        call SelectHeroSkill(u, 'AHre')
        call SetUnitState(u, UNIT_STATE_MANA, 300.0)
        if not may then
            call BlzSetUnitBooleanField(dead, UNIT_BF_RAISABLE, false)
        endif
        call KillUnit(dead)
        set dead = null
        return u
    endfunction

    private function Raise takes nothing returns nothing
        call Say("raises one dead", B(IssueImmediateOrder(who[13], "resurrection")) + ", one not to be " + B(IssueImmediateOrder(who[14], "resurrection")))
    endfunction

    // How far one sees: by what's seen of the ground to the right of him.
    private function Farthest takes unit u returns string
        local real r = 100.0
        loop
            exitwhen r > 3000.0 or not IsVisibleToPlayer(GetUnitX(u) + r, GetUnitY(u), Player(0))
            set r = r + 100.0
        endloop
        return I2S(R2I(r))
    endfunction

    private function Far takes nothing returns nothing
        set who[13] = Raiser(-3000.0, 0.0, true)
        set who[14] = Raiser(3000.0, 0.0, false)
        set who[10] = One(0, 'hfoo', -3500.0, -3500.0)
        call PauseUnit(who[10], true)
        call BlzSetUnitRealField(who[10], UNIT_RF_SIGHT_RADIUS, 500.0)
    endfunction

    private function Farther takes nothing returns nothing
        call Say("500 to be seen, not from", Farthest(who[10]))
        call BlzSetUnitRealField(who[10], UNIT_RF_SIGHT_RADIUS, 1600.0)
    endfunction

    private function SeenFar takes nothing returns nothing
        call Say("1600 to be seen, not from", Farthest(who[10]))
        call RemoveUnit(who[10])
    endfunction

    private function At takes real time, code f returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterTimerEvent(t, time, false)
        call TriggerAddAction(t, f)
        set t = null
    endfunction

    public function Run takes nothing returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_SPELL_CHANNEL, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_SPELL_EFFECT, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_SPELL_FINISH, null)
        call TriggerAddAction(t, function OnCast)
        call TimerStart(CreateTimer(), 0.05, true, function Tick)
        call SetFloatGameState(GAME_STATE_TIME_OF_DAY, 12.0)
        call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_SHARED_VISION, true)
        call None.execute()
        call Kinds.execute()
        call Morph.execute()
        call ReforgedWorks_Killed("the bounty of one set", ReforgedWorks_Rich(-1200.0, 900.0))
        call Items.execute()
        call Begin.execute()
        call Far.execute()
        call Slow.execute()
        call At(0.3, function Fights)
        call At(1.0, function ItemsAfter)
        call At(6.5, function Raise)
        call At(3.5, function Morphed)
        call At(2.0, function Seen)
        call At(2.5, function Farther)
        call At(4.0, function Quick)
        call At(5.0, function SeenFar)
        set t = null
    endfunction

endlibrary
