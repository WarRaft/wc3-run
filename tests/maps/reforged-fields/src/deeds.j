// What a field set does: the ability that has it beside one that hasn't.
library ReforgedDeeds requires ReforgedLines, ReforgedTry

    globals
        private unit array who
        private unit array whom
        private unit array other
        private real array was
        private unit bonus
        private unit bag
        private unit free
        private integer spells = 0
        private real array most
        private string channelled = "none"
        private hashtable first = InitHashtable()
        private unit plain
    endglobals

    private function R takes unit u, integer id, integer raw, integer level, real to returns nothing
        if not BlzSetAbilityRealLevelField(BlzGetUnitAbility(u, id), ConvertAbilityRealLevelField(raw), level, to) then
            call Say("NOT SET " + Id(raw), Id(id))
        endif
    endfunction

    private function I takes unit u, integer id, integer raw, integer level, integer to returns nothing
        if not BlzSetAbilityIntegerLevelField(BlzGetUnitAbility(u, id), ConvertAbilityIntegerLevelField(raw), level, to) then
            call Say("NOT SET " + Id(raw), Id(id))
        endif
    endfunction

    private function T takes unit u, integer id, integer raw, integer level, string to returns nothing
        if not BlzSetAbilityStringLevelField(BlzGetUnitAbility(u, id), ConvertAbilityStringLevelField(raw), level, to) then
            call Say("NOT SET " + Id(raw), Id(id))
        endif
    endfunction

    private function Hero takes integer id, integer skill, real x, real y returns unit
        local unit u = CreateUnit(Player(0), id, x, y, 0.0)
        call SetHeroLevel(u, 10, false)
        if skill != 0 then
            call SelectHeroSkill(u, skill)
        endif
        call SetUnitState(u, UNIT_STATE_MANA, 1000.0)
        return u
    endfunction

    // One to be hurt, that does nothing.
    private function Foe takes real x, real y returns unit
        local unit u = CreateUnit(Player(PLAYER_NEUTRAL_AGGRESSIVE), 'hfoo', x, y, 180.0)
        call PauseUnit(u, true)
        call UnitRemoveAbility(u, 'Adef')
        return u
    endfunction

    private function Lost takes unit u returns integer
        return R2I(GetUnitState(u, UNIT_STATE_MAX_LIFE) - GetUnitState(u, UNIT_STATE_LIFE) + 0.5)
    endfunction

    private function Near takes real x, real y, real radius, integer id returns integer
        local group g = CreateGroup()
        local integer n = 0
        local unit u
        call GroupEnumUnitsInRange(g, x, y, radius, null)
        loop
            set u = FirstOfGroup(g)
            exitwhen u == null
            call GroupRemoveUnit(g, u)
            if GetUnitTypeId(u) == id and GetWidgetLife(u) > 0.405 then
                set n = n + 1
            endif
        endloop
        call DestroyGroup(g)
        set g = null
        return n
    endfunction

    private function Hit takes nothing returns nothing
        local integer i = 0
        if GetTriggerUnit() == whom[31] then
            set i = 1
        endif
        if GetEventDamage() > most[i] then
            set most[i] = GetEventDamage()
        endif
    endfunction

    // The first hurt of a unit: of the spell, before any blow.
    private function Hurt takes nothing returns nothing
        if GetEventDamage() > 0.0 and not HaveSavedReal(first, 0, GetHandleId(GetTriggerUnit())) then
            call SaveReal(first, 0, GetHandleId(GetTriggerUnit()), GetEventDamage())
        endif
    endfunction

    private function First takes unit u returns integer
        return R2I(LoadReal(first, 0, GetHandleId(u)) + 0.5)
    endfunction

    private function Channelled takes nothing returns nothing
        if GetSpellAbilityId() == 'ANcl' then
            set channelled = OrderId2String(GetUnitCurrentOrder(GetTriggerUnit()))
        endif
    endfunction

    private function Bonuses takes string what returns nothing
        call Say(what, R2SW(GetUnitState(bonus, UNIT_STATE_MAX_LIFE), 1, 0) + " " + R2SW(GetUnitState(bonus, UNIT_STATE_MAX_MANA), 1, 0) + " " + I2S(GetHeroStr(bonus, true)) + "/" + I2S(GetHeroAgi(bonus, true)) + "/" + I2S(GetHeroInt(bonus, true)) + " " + R2SW(BlzGetUnitArmor(bonus), 1, 1) + " " + R2SW(GetUnitMoveSpeed(bonus), 1, 0))
    endfunction

    // Bonuses that lie on the unit: at once, and taken off with the ability.
    private function Items takes nothing returns nothing
        set bonus = Hero('Hpal', 0, -1800.0, 1800.0)
        call Bonuses("bonuses: none")
        call UnitAddAbility(bonus, 'AIlz')
        call UnitAddAbility(bonus, 'AImz')
        call UnitAddAbility(bonus, 'AIs6')
        call UnitAddAbility(bonus, 'AId5')
        call UnitAddAbility(bonus, 'AIms')
        call Bonuses("bonuses: as they are")
        call I(bonus, 'AIlz', 'Ilif', 0, 500)
        call I(bonus, 'AImz', 'Iman', 0, 30)
        call I(bonus, 'AIs6', 'Istr', 0, 20)
        call I(bonus, 'AIs6', 'Iagi', 0, 5)
        call I(bonus, 'AIs6', 'Iint', 0, 3)
        call I(bonus, 'AId5', 'Idef', 0, 12)
        call I(bonus, 'AIms', 'Imvb', 0, 10)
        call Bonuses("bonuses: set")
        call UnitRemoveAbility(bonus, 'AIlz')
        call UnitRemoveAbility(bonus, 'AImz')
        call UnitRemoveAbility(bonus, 'AIs6')
        call UnitRemoveAbility(bonus, 'AId5')
        call UnitRemoveAbility(bonus, 'AIms')
        call Bonuses("bonuses: taken off")
        call UnitAddAbility(bonus, 'AIlz')
        call Bonuses("bonuses: life added again")
        call UnitRemoveAbility(bonus, 'AIlz')
    endfunction

    private function Bag takes nothing returns nothing
        local integer i = 0
        local integer n = 0
        set bag = Hero('Hpal', 0, -1500.0, 1800.0)
        call I(bag, 'AInv', 'inv1', 0, 2)
        loop
            exitwhen i >= 4
            if UnitAddItemById(bag, 'ratc') != null and UnitItemInSlot(bag, i) != null then
                set n = n + 1
            endif
            set i = i + 1
        endloop
        call SayI("a bag of 2: held", n)
        call SayI("a bag of 2: size", UnitInventorySize(bag))
        call I(bag, 'AInv', 'inv1', 0, 5)
        call SayI("a bag of 5: size", UnitInventorySize(bag))
        call SayB("a bag of 5: one more", UnitAddItemById(bag, 'ratc') != null and UnitItemInSlot(bag, 2) != null)
    endfunction

    // The hero's levels for a skill.
    private function Learns takes nothing returns nothing
        local unit u = CreateUnit(Player(0), 'Hpal', -1200.0, 1800.0, 0.0)
        local ability a
        call SelectHeroSkill(u, 'AHhb')
        set a = BlzGetUnitAbility(u, 'AHhb')
        call SetHeroLevel(u, 2, false)
        call SelectHeroSkill(u, 'AHhb')
        call SayI("learned at 2", GetUnitAbilityLevel(u, 'AHhb'))
        call SayB("level skip", BlzSetAbilityIntegerField(a, ABILITY_IF_LEVEL_SKIP_REQUIREMENT, 1))
        call SelectHeroSkill(u, 'AHhb')
        call SayI("learned at 2, a level skipped", GetUnitAbilityLevel(u, 'AHhb'))
        call SetHeroLevel(u, 6, false)
        call SelectHeroSkill(u, 'AHhb')
        call SelectHeroSkill(u, 'AHhb')
        call SayI("learned at 6", GetUnitAbilityLevel(u, 'AHhb'))
        call SayB("a level more", BlzSetAbilityIntegerField(a, ABILITY_IF_LEVELS, 5))
        call SelectHeroSkill(u, 'AHhb')
        call SayI("learned at 6, a level more", GetUnitAbilityLevel(u, 'AHhb'))
        call SetUnitAbilityLevel(u, 'AHhb', 9)
        call SayI("the last", GetUnitAbilityLevel(u, 'AHhb'))
        call SayR("the last: heals", BlzGetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Hhb1'), 4))
        call SayB("fewer than it has", BlzSetAbilityIntegerField(a, ABILITY_IF_LEVELS, 1))
        call RemoveUnit(u)
        set u = null
        set a = null
    endfunction

    // A cost and a cooldown by both ways.
    private function Shared takes nothing returns nothing
        local unit u = Hero('Hpal', 'AHhb', -900.0, 1800.0)
        local ability a = BlzGetUnitAbility(u, 'AHhb')
        call I(u, 'AHhb', 'amcs', 1, 33)
        call R(u, 'AHhb', 'acdn', 1, 4.5)
        call Say("by the field", I2S(BlzGetUnitAbilityManaCost(u, 'AHhb', 1)) + ", " + R2SW(BlzGetUnitAbilityCooldown(u, 'AHhb', 1), 1, 1))
        call BlzSetUnitAbilityManaCost(u, 'AHhb', 1, 44)
        call BlzSetUnitAbilityCooldown(u, 'AHhb', 1, 5.5)
        call Say("by the unit", I2S(BlzGetAbilityIntegerLevelField(a, ABILITY_ILF_MANA_COST, 1)) + ", " + R2SW(BlzGetAbilityRealLevelField(a, ABILITY_RLF_COOLDOWN, 1), 1, 1))
        call RemoveUnit(u)
        set u = null
        set a = null
    endfunction

    // Two of a kind: 0 changed, 1 not. Each pair by itself.
    public function Begin takes nothing returns nothing
        local integer i = 0
        local trigger t = CreateTrigger()
        local trigger hurt = CreateTrigger()
        call TriggerAddAction(hurt, function Hurt)
        call SetPlayerTechResearched(Player(0), 'Rhst', 2)
        call SetPlayerTechResearched(Player(0), 'Rhpt', 2)
        call SetPlayerTechResearched(Player(0), 'Rhde', 1)
        call Items()
        call Bag()
        call Learns()
        call Shared()
        loop
            exitwhen i > 1
            // Healed.
            set who[i] = Hero('Hpal', 'AHhb', -1800.0, 1200.0 - i * 200.0)
            set whom[i] = CreateUnit(Player(0), 'hfoo', -1600.0, 1200.0 - i * 200.0, 0.0)
            call SetUnitState(whom[i], UNIT_STATE_LIFE, 50.0)
            // Clapped: one close, one over the area it has.
            set who[2 + i] = Hero('Hmkg', 'AHtc', -900.0 + i * 1200.0, 1200.0)
            set whom[2 + i] = Foe(-760.0 + i * 1200.0, 1200.0)
            set other[2 + i] = Foe(-900.0 + i * 1200.0, 800.0)
            // An aura.
            set who[4 + i] = Hero('Hpal', 'AHad', -1800.0 + i * 1400.0, 0.0)
            set whom[4 + i] = CreateUnit(Player(0), 'hpea', -1700.0 + i * 1400.0, 0.0, 0.0)
            set other[4 + i] = CreateUnit(Player(0), 'hpea', -1800.0 + i * 1400.0, -400.0, 0.0)
            // Summoned.
            set who[6 + i] = Hero('Hamg', 'AHwe', -1800.0 + i * 900.0, -900.0)
            // A bolt from afar.
            set who[8 + i] = Hero('Hmkg', 'AHtb', -300.0, -500.0 - i * 200.0)
            set whom[8 + i] = Foe(700.0, -500.0 - i * 200.0)
            // Slowed.
            set who[10 + i] = CreateUnit(Player(0), 'hsor', 1200.0, 400.0 - i * 200.0, 0.0)
            call UnitAddAbility(who[10 + i], 'Aslo')
            call SetUnitState(who[10 + i], UNIT_STATE_MANA, 200.0)
            set whom[10 + i] = Foe(1500.0, 400.0 - i * 200.0)
            // Another shape.
            set who[12 + i] = Hero('Edem', 'AEme', 600.0 + i * 300.0, -1700.0)
            call SelectHeroSkill(who[12 + i], 'AEmb')
            // A sheep, or what else.
            set who[14 + i] = CreateUnit(Player(0), 'hsor', 1200.0, -400.0 - i * 200.0, 0.0)
            call UnitAddAbility(who[14 + i], 'Aply')
            call BlzSetUnitMaxMana(who[14 + i], 300)
            call SetUnitState(who[14 + i], UNIT_STATE_MANA, 300.0)
            set whom[14 + i] = Foe(1500.0, -400.0 - i * 200.0)
            // Life coming back.
            set who[16 + i] = CreateUnit(Player(0), 'hfoo', 1700.0, 1700.0 - i * 200.0, 0.0)
            call UnitAddAbility(who[16 + i], 'Arel')
            call SetUnitState(who[16 + i], UNIT_STATE_LIFE, 50.0)
            // Rockets.
            set who[18 + i] = Hero('Ntin', 0, 600.0 + i * 700.0, -1100.0)
            call SelectHeroSkill(who[18 + i], 'ANcs')
            set whom[18 + i] = Foe(900.0 + i * 700.0, -1100.0)
            // A shield raised.
            set who[20 + i] = CreateUnit(Player(0), 'hfoo', -1800.0 + i * 200.0, 700.0, 0.0)
            call UnitAddAbility(who[20 + i], 'Adef')
            // Healing by itself.
            set who[22 + i] = CreateUnit(Player(0), 'hmpr', -300.0, 1700.0 - i * 300.0, 0.0)
            call UnitAddAbility(who[22 + i], 'Ahea')
            call SetUnitState(who[22 + i], UNIT_STATE_MANA, 200.0)
            call IssueImmediateOrder(who[22 + i], "healon")
            call TriggerRegisterUnitEvent(hurt, whom[2 + i], EVENT_UNIT_DAMAGED)
            call TriggerRegisterUnitEvent(hurt, other[2 + i], EVENT_UNIT_DAMAGED)
            call TriggerRegisterUnitEvent(hurt, whom[8 + i], EVENT_UNIT_DAMAGED)
            call TriggerRegisterUnitEvent(hurt, whom[18 + i], EVENT_UNIT_DAMAGED)
            set i = i + 1
        endloop
        // (No blows but the blademaster's.)
        set i = 0
        loop
            exitwhen i > 23
            call UnitRemoveAbility(who[i], 'Aatk')
            call UnitRemoveAbility(whom[i], 'Aatk')
            set i = i + 1
        endloop
        call UnitRemoveAbility(bonus, 'Aatk')
        call UnitRemoveAbility(bag, 'Aatk')
        call PauseUnit(whom[2], false)
        call PauseUnit(whom[3], false)
        call PauseUnit(whom[14], false)
        call PauseUnit(whom[15], false)
        call R(who[0], 'AHhb', 'Hhb1', 0, 300.0)
        call R(who[2], 'AHtc', 'Htc1', 0, 200.0)
        call R(who[2], 'AHtc', 'aare', 0, 500.0)
        call R(who[2], 'AHtc', 'adur', 0, 1.0)
        call R(who[4], 'AHad', 'Had1', 0, 10.0)
        call R(who[4], 'AHad', 'aare', 0, 200.0)
        call I(who[6], 'AHwe', 'Hwe1', 0, 'hpea')
        call I(who[6], 'AHwe', 'Hwe2', 0, 3)
        call R(who[6], 'AHwe', 'adur', 0, 3.0)
        call R(who[6], 'AHwe', 'ahdu', 0, 3.0)
        call R(who[8], 'AHtb', 'Htb1', 0, 250.0)
        call R(who[8], 'AHtb', 'aran', 0, 1500.0)
        call R(who[8], 'AHtb', 'acas', 0, 1.0)
        call R(who[10], 'Aslo', 'Slo1', 0, 0.2)
        call T(who[10], 'Aslo', 'abuf', 0, "Bfae")
        call I(who[12], 'AEme', 'Emeu', 0, 'Emoo')
        call R(who[12], 'AEmb', 'Emb1', 0, 77.0)
        call T(who[14], 'Aply', 'Ply2', 0, "nfro")
        call I(who[16], 'Arel', 'Ihpr', 0, 40)
        call R(who[18], 'ANcs', 'Ncs1', 0, 40.0)
        call R(who[22], 'Ahea', 'Hea1', 0, 200.0)
        // Always a blow, never one to it.
        set i = 0
        loop
            exitwhen i > 1
            set who[30 + i] = Hero('Obla', 'AOcr', 0.0, 0.0 - i * 200.0)
            set whom[30 + i] = Foe(120.0, 0.0 - i * 200.0)
            call TriggerRegisterUnitEvent(t, whom[30 + i], EVENT_UNIT_DAMAGED)
            call IssueTargetOrder(who[30 + i], "attack", whom[30 + i])
            set who[33 + i] = Hero('Edem', 'AEev', 0.0, 500.0 + i * 200.0)
            call UnitRemoveAbility(who[33 + i], 'Aatk')
            set whom[33 + i] = CreateUnit(Player(PLAYER_NEUTRAL_AGGRESSIVE), 'hfoo', 120.0, 500.0 + i * 200.0, 180.0)
            call IssueTargetOrder(whom[33 + i], "attack", who[33 + i])
            set i = i + 1
        endloop
        call TriggerAddAction(t, function Hit)
        call R(who[30], 'AOcr', 'Ocr1', 0, 100.0)
        call R(who[30], 'AOcr', 'Ocr2', 0, 10.0)
        call R(who[33], 'AEev', 'Eev1', 0, 1.0)
        // A channel of its own.
        set who[32] = Hero('Hpal', 0, 900.0, 1700.0)
        call UnitAddAbility(who[32], 'ANcl')
        call I(who[32], 'ANcl', 'Ncl2', 0, 0)
        call I(who[32], 'ANcl', 'Ncl3', 0, 1)
        call R(who[32], 'ANcl', 'Ncl4', 0, 0.0)
        call R(who[32], 'ANcl', 'Ncl1', 0, 0.0)
        call T(who[32], 'ANcl', 'Ncl6', 0, "thunderclap")
        set plain = Hero('Hpal', 0, 900.0, 1900.0)
        call UnitAddAbility(plain, 'ANcl')
        set t = CreateTrigger()
        call TriggerRegisterUnitEvent(t, who[32], EVENT_UNIT_SPELL_EFFECT)
        call TriggerAddAction(t, function Channelled)
        set t = null
    endfunction

    public function Cast takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i > 1
            call IssueTargetOrder(who[i], "holybolt", whom[i])
            call IssueImmediateOrder(who[2 + i], "thunderclap")
            call IssueImmediateOrder(who[6 + i], "waterelemental")
            set was[8 + i] = GetUnitX(who[8 + i])
            call IssueTargetOrder(who[8 + i], "thunderbolt", whom[8 + i])
            call IssueTargetOrder(who[10 + i], "slow", whom[10 + i])
            call IssueImmediateOrder(who[12 + i], "metamorphosis")
            call IssueTargetOrder(who[14 + i], "polymorph", whom[14 + i])
            set was[16 + i] = GetUnitState(who[16 + i], UNIT_STATE_LIFE)
            call IssuePointOrder(who[18 + i], "clusterrockets", GetUnitX(whom[18 + i]), GetUnitY(whom[18 + i]))
            call IssueImmediateOrder(who[20 + i], "defend")
            set whom[22 + i] = CreateUnit(Player(0), 'hfoo', -200.0, 1700.0 - i * 300.0, 0.0)
            call SetUnitState(whom[22 + i], UNIT_STATE_LIFE, 50.0)
            call UnitRemoveAbility(whom[22 + i], 'Aatk')
            set i = i + 1
        endloop
        call SayB("a channel by its order", IssueImmediateOrder(who[32], "thunderclap"))
        call SayB("a channel by the type's", IssueImmediateOrder(plain, "channel"))
    endfunction

    // A second later.
    public function Soon takes nothing returns nothing
        call Say("the aura: beside, afar", R2SW(BlzGetUnitArmor(whom[4]), 1, 1) + " " + R2SW(BlzGetUnitArmor(other[4]), 1, 1) + ", not changed " + R2SW(BlzGetUnitArmor(whom[5]), 1, 1) + " " + R2SW(BlzGetUnitArmor(other[5]), 1, 1))
        call Say("summoned", I2S(Near(-1800.0, -900.0, 400.0, 'hpea')) + " " + I2S(Near(-1800.0, -900.0, 400.0, 'hwat')) + ", not changed " + I2S(Near(-900.0, -900.0, 400.0, 'hpea')) + " " + I2S(Near(-900.0, -900.0, 400.0, 'hwat')))
        call Say("the bolt being cast", I2S(First(whom[8])))
        call Say("slowed", R2SW(GetUnitMoveSpeed(whom[10]) / GetUnitDefaultMoveSpeed(whom[10]), 1, 2) + ", not changed " + R2SW(GetUnitMoveSpeed(whom[11]) / GetUnitDefaultMoveSpeed(whom[11]), 1, 2))
        call Say("the slow's buff", I2S(GetUnitAbilityLevel(whom[10], 'Bfae')) + I2S(GetUnitAbilityLevel(whom[10], 'Bslo')) + ", not changed " + I2S(GetUnitAbilityLevel(whom[11], 'Bfae')) + I2S(GetUnitAbilityLevel(whom[11], 'Bslo')))
        call Say("the shield raised", R2SW(GetUnitMoveSpeed(who[20]), 1, 0) + " " + R2SW(GetUnitMoveSpeed(who[21]), 1, 0))
        call R(who[20], 'Adef', 'Def3', 0, 0.5)
        call Say("the shield raised, slower", R2SW(GetUnitMoveSpeed(who[20]), 1, 0) + " " + R2SW(GetUnitMoveSpeed(who[21]), 1, 0))
        call R(who[20], 'Adef', 'Def3', 0, 0.1)
        call IssueImmediateOrder(who[20], "undefend")
        call Say("the channel's order", channelled)
    endfunction

    public function Later takes nothing returns nothing
        call Say("the shield lowered", R2SW(GetUnitMoveSpeed(who[20]), 1, 0))
        call Say("healed", I2S(370 - Lost(whom[0])) + ", not changed " + I2S(370 - Lost(whom[1])))
        call Say("clapped", I2S(First(whom[2])) + " " + I2S(First(other[2])) + ", not changed " + I2S(First(whom[3])) + " " + I2S(First(other[3])))
        call Say("clapped: slow still", I2S(GetUnitAbilityLevel(whom[2], 'BHtc')) + ", not changed " + I2S(GetUnitAbilityLevel(whom[3], 'BHtc')))
        call Say("the bolt", I2S(First(whom[8])) + ", not changed " + I2S(First(whom[9])))
        call Say("the bolt: walked", YesNo(RAbsBJ(GetUnitX(who[8]) - was[8]) > 50.0) + ", not changed " + YesNo(RAbsBJ(GetUnitX(who[9]) - was[9]) > 50.0))
        call Say("polymorphed", Id(GetUnitTypeId(whom[14])) + ", not changed " + Id(GetUnitTypeId(whom[15])))
        call Say("shape", Id(GetUnitTypeId(who[12])) + ", not changed " + Id(GetUnitTypeId(who[13])))
        call Say("shape: mana burned", R2SW(BlzGetAbilityRealLevelField(BlzGetUnitAbility(who[12], 'AEmb'), ConvertAbilityRealLevelField('Emb1'), 0), 1, 0) + ", not changed " + R2SW(BlzGetAbilityRealLevelField(BlzGetUnitAbility(who[13], 'AEmb'), ConvertAbilityRealLevelField('Emb1'), 0), 1, 0))
        call Say("life back: over 100", YesNo(GetUnitState(who[16], UNIT_STATE_LIFE) - was[16] > 100.0) + ", not changed " + YesNo(GetUnitState(who[17], UNIT_STATE_LIFE) - was[17] > 100.0))
        call Say("a rocket", I2S(First(whom[18])) + ", not changed " + I2S(First(whom[19])))
        call Say("healed by itself: over 150", YesNo(GetUnitState(whom[22], UNIT_STATE_LIFE) >= 200.0) + ", not changed " + YesNo(GetUnitState(whom[23], UNIT_STATE_LIFE) >= 200.0))
        call Say("a blow over 250", YesNo(most[0] > 250.0) + ", not changed " + YesNo(most[1] > 250.0))
        call Say("hit", YesNo(Lost(who[33]) > 0) + ", not changed " + YesNo(Lost(who[34]) > 0))
    endfunction

    public function Last takes nothing returns nothing
        call SetCameraPosition(1500.0, -500.0)
        call Say("the summoned gone", I2S(Near(-1800.0, -900.0, 600.0, 'hpea')) + ", not changed " + I2S(Near(-900.0, -900.0, 600.0, 'hwat')))
    endfunction

endlibrary
