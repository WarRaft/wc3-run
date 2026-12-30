// What was set before a save: there and at work after it.
library ReforgedKept requires ReforgedLines, ReforgedTry

    globals
        private unit pal
        private unit hurt
        private unit aura
        private unit beside
        private unit strong
        private unit blade
        private unit foe
        private unit clap
        private unit sorc
        private unit sheep
        private unit channel
        private unit hammer
        private unit aim
        private real most = 0.0
    endglobals

    private function A takes unit u, integer id returns ability
        return BlzGetUnitAbility(u, id)
    endfunction

    private function Hit takes nothing returns nothing
        if GetEventDamage() > most then
            set most = GetEventDamage()
        endif
    endfunction

    private function Again takes string when returns nothing
        local ability a = A(pal, 'AHhb')
        call Say(when + ": heals", R2SW(BlzGetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Hhb1'), 0), 1, 0) + " " + R2SW(BlzGetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Hhb1'), 1), 1, 0) + " " + R2SW(BlzGetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Hhb1'), 2), 1, 0))
        call Say(when + ": its tip", BlzGetAbilityStringLevelField(a, ABILITY_SLF_TOOLTIP_NORMAL, 0) + ", " + BlzGetAbilityStringLevelField(a, ABILITY_SLF_TOOLTIP_NORMAL, 1))
        call Say(when + ": its icon", BlzGetAbilityStringLevelField(a, ABILITY_SLF_ICON_NORMAL, 0))
        call Say(when + ": its place", I2S(BlzGetAbilityIntegerField(a, ABILITY_IF_BUTTON_POSITION_NORMAL_X)))
        call Say(when + ": sheep", BlzGetAbilityStringLevelField(A(sorc, 'Aply'), ConvertAbilityStringLevelField('Ply2'), 0))
        call Say(when + ": armor", R2SW(BlzGetUnitArmor(beside), 1, 1))
        call Say(when + ": strength", I2S(GetHeroStr(strong, true) - GetHeroStr(strong, false)) + ", life " + R2SW(GetUnitState(strong, UNIT_STATE_MAX_LIFE), 1, 0))
        set a = null
    endfunction

    public function Before takes nothing returns nothing
        local trigger t = CreateTrigger()
        set pal = CreateUnit(Player(0), 'Hpal', 1000.0, 1000.0, 0.0)
        call SetHeroLevel(pal, 10, false)
        call SelectHeroSkill(pal, 'AHhb')
        call SelectHeroSkill(pal, 'AHhb')
        call SetUnitState(pal, UNIT_STATE_MANA, 200.0)
        call BlzSetAbilityRealLevelField(A(pal, 'AHhb'), ConvertAbilityRealLevelField('Hhb1'), 1, 111.0)
        call BlzSetAbilityRealLevelField(A(pal, 'AHhb'), ConvertAbilityRealLevelField('Hhb1'), 2, 222.0)
        call BlzSetAbilityStringLevelField(A(pal, 'AHhb'), ABILITY_SLF_TOOLTIP_NORMAL, 1, "Dimmer Light")
        call BlzSetAbilityStringLevelField(A(pal, 'AHhb'), ABILITY_SLF_ICON_NORMAL, 0, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp")
        call BlzSetAbilityIntegerField(A(pal, 'AHhb'), ABILITY_IF_BUTTON_POSITION_NORMAL_X, 3)
        set hurt = CreateUnit(Player(0), 'hfoo', 1200.0, 1000.0, 0.0)
        call SetUnitState(hurt, UNIT_STATE_LIFE, 20.0)
        set aura = CreateUnit(Player(0), 'Hpal', 100.0, 1700.0, 0.0)
        call SelectHeroSkill(aura, 'AHad')
        call BlzSetAbilityRealLevelField(A(aura, 'AHad'), ConvertAbilityRealLevelField('Had1'), 0, 7.0)
        call BlzSetAbilityRealLevelField(A(aura, 'AHad'), ConvertAbilityRealLevelField('Had1'), 1, 20.0)
        set beside = CreateUnit(Player(0), 'hpea', 200.0, 1700.0, 0.0)
        call SetCameraPosition(1100.0, 1000.0)
        // A slow ball of fire for a hammer: seen as the save is made.
        set hammer = CreateUnit(Player(0), 'Hmkg', 800.0, 750.0, 0.0)
        call SelectHeroSkill(hammer, 'AHtb')
        call BlzSetAbilityStringLevelField(A(hammer, 'AHtb'), ABILITY_SLF_MISSILE_ART, 0, "Abilities\\Weapons\\FireBallMissile\\FireBallMissile.mdl")
        call BlzSetAbilityIntegerField(A(hammer, 'AHtb'), ABILITY_IF_MISSILE_SPEED, 130)
        set aim = CreateUnit(Player(PLAYER_NEUTRAL_AGGRESSIVE), 'hfoo', 1380.0, 750.0, 180.0)
        call UnitRemoveAbility(aim, 'Aatk')
        call IssueTargetOrder(hammer, "thunderbolt", aim)
        set strong = CreateUnit(Player(0), 'Hpal', 400.0, 1700.0, 0.0)
        call UnitAddAbility(strong, 'AIs6')
        call BlzSetAbilityIntegerLevelField(A(strong, 'AIs6'), ConvertAbilityIntegerLevelField('Istr'), 0, 16)
        set blade = CreateUnit(Player(0), 'Obla', 300.0, 0.0, 0.0)
        call SelectHeroSkill(blade, 'AOcr')
        call BlzSetAbilityRealLevelField(A(blade, 'AOcr'), ConvertAbilityRealLevelField('Ocr1'), 0, 100.0)
        call BlzSetAbilityRealLevelField(A(blade, 'AOcr'), ConvertAbilityRealLevelField('Ocr2'), 0, 10.0)
        call PauseUnit(blade, true)
        set foe = CreateUnit(Player(PLAYER_NEUTRAL_AGGRESSIVE), 'hfoo', 420.0, 0.0, 180.0)
        call PauseUnit(foe, true)
        call TriggerRegisterUnitEvent(t, foe, EVENT_UNIT_DAMAGED)
        call TriggerAddAction(t, function Hit)
        set clap = CreateUnit(Player(0), 'Hamg', 1700.0, 0.0, 0.0)
        call SelectHeroSkill(clap, 'AHwe')
        call BlzSetAbilityIntegerLevelField(A(clap, 'AHwe'), ConvertAbilityIntegerLevelField('Hwe1'), 0, 'hrif')
        call SetUnitState(clap, UNIT_STATE_MANA, 200.0)
        set sorc = CreateUnit(Player(0), 'hsor', 1700.0, 1100.0, 0.0)
        call UnitAddAbility(sorc, 'Aply')
        call BlzSetUnitMaxMana(sorc, 300)
        call SetUnitState(sorc, UNIT_STATE_MANA, 300.0)
        call BlzSetAbilityStringLevelField(A(sorc, 'Aply'), ConvertAbilityStringLevelField('Ply2'), 0, "nfro")
        set sheep = CreateUnit(Player(PLAYER_NEUTRAL_AGGRESSIVE), 'hfoo', 1700.0, 1400.0, 0.0)
        call UnitRemoveAbility(sheep, 'Aatk')
        set channel = CreateUnit(Player(0), 'Hpal', 900.0, 1900.0, 0.0)
        call UnitAddAbility(channel, 'ANcl')
        call BlzSetAbilityStringLevelField(A(channel, 'ANcl'), ConvertAbilityStringLevelField('Ncl6'), 0, "stomp")
        set t = null
    endfunction

    public function Asked takes nothing returns nothing
        call Again("before the save")
        call SelectUnitForPlayerSingle(pal, Player(0))
        call SaveGame("reforged-fields.w3z")
    endfunction

    public function After takes nothing returns nothing
        call Again("after the save")
        call IssueTargetOrder(pal, "holybolt", hurt)
        call IssueImmediateOrder(clap, "waterelemental")
        call SayB("after the save: a channel by its order", IssueImmediateOrder(channel, "stomp"))
        call IssueTargetOrder(sorc, "polymorph", sheep)
        call SetHeroLevel(aura, 5, false)
        call SelectHeroSkill(aura, 'AHad')
        call UnitRemoveAbility(strong, 'AIs6')
        call PauseUnit(blade, false)
        call IssueTargetOrder(blade, "attack", foe)
    endfunction

    public function Done takes nothing returns nothing
        local group g = CreateGroup()
        local unit u
        local integer n = 0
        call Again("later")
        call Say("after the save: healed to", R2SW(GetUnitState(hurt, UNIT_STATE_LIFE), 1, 0))
        call Say("after the save: the sheep", Id(GetUnitTypeId(sheep)))
        call Say("after the save: a blow over 250", YesNo(most > 250.0))
        call GroupEnumUnitsInRange(g, 1700.0, 0.0, 400.0, null)
        loop
            set u = FirstOfGroup(g)
            exitwhen u == null
            call GroupRemoveUnit(g, u)
            if GetUnitTypeId(u) == 'hrif' then
                set n = n + 1
            endif
        endloop
        call Say("after the save: summoned riflemen", I2S(n))
        call DestroyGroup(g)
        set g = null
    endfunction

endlibrary
