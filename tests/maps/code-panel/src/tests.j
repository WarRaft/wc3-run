// Units changed by the code, as the console shows them and as it tells
// them, for wc3-rs's Console (editor/src/made.test.rs: CODE_PANEL_TREES).
// Taken by tests/maps/steps.sh <game> <out> code-panel: a step for each
// unit selected.

library CodePanel initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer lines = 0
        private integer at = 0
        private unit array units
        private string array names
        private integer all = 0
        private real y = 0.55
        private trigger deselected = CreateTrigger()
    endglobals

    private function Line takes nothing returns nothing
        set logs[lines] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[lines], FRAMEPOINT_TOPLEFT, 0.06, y)
        call BlzFrameSetScale(logs[lines], 0.7)
        set said[lines] = ""
        set y = y - 0.011
        set lines = lines + 1
    endfunction

    private function Log takes string s returns nothing
        set said[lines - 1] = said[lines - 1] + " " + s
        call BlzFrameSetText(logs[lines - 1], said[lines - 1])
    endfunction

    private function Is takes boolean b returns string
        if b then
            return "1"
        endif
        return "0"
    endfunction

    private function R takes real r returns string
        return I2S(R2I(r * 10 + 0.5))
    endfunction

    private function About takes string what, unit u returns nothing
        local integer i = 0
        local string s = ""
        call Line()
        call Log(what + ": life " + R(GetWidgetLife(u)) + "/" + R(GetUnitState(u, UNIT_STATE_MAX_LIFE)) + " mana " + R(GetUnitState(u, UNIT_STATE_MANA)) + "/" + R(GetUnitState(u, UNIT_STATE_MAX_MANA)) + " lv" + I2S(GetUnitLevel(u)) + " xp" + I2S(GetHeroXP(u)) + " sp" + I2S(GetHeroSkillPoints(u)) + " st" + I2S(GetHeroStr(u, false)) + "," + I2S(GetHeroAgi(u, false)) + "," + I2S(GetHeroInt(u, false)) + "+" + I2S(GetHeroStr(u, true)) + "," + I2S(GetHeroAgi(u, true)) + "," + I2S(GetHeroInt(u, true)))
        loop
            exitwhen i == 6
            set s = s + "," + GetItemName(UnitItemInSlot(u, i))
            set i = i + 1
        endloop
        call Log("i" + s + " a" + I2S(GetUnitAbilityLevel(u, 'AHhb')) + I2S(GetUnitAbilityLevel(u, 'AHds')) + I2S(GetUnitAbilityLevel(u, 'Adef')) + " p" + I2S(GetPlayerId(GetOwningPlayer(u))) + " sp" + R(GetUnitMoveSpeed(u)) + " d" + Is(IsUnitType(u, UNIT_TYPE_DEAD)))
    endfunction

    private function Paladin takes unit u returns nothing
        local item i
        call SetWidgetLife(u, 500)
        call SetUnitState(u, UNIT_STATE_MANA, 100)
        call About("life 500", u)
        call SetHeroLevel(u, 7, false)
        call About("level 7", u)
        call SetHeroStr(u, 50, true)
        call About("str 50", u)
        call SetHeroInt(u, 30, false)
        call About("int 30", u)
        call SetHeroAgi(u, 10, true)
        call About("agi 10", u)
        call SetHeroInt(u, 40, true)
        call About("int 40", u)
        call SetHeroStr(u, 40, false)
        call About("str 40", u)
        call SetHeroStr(u, 50, false)
        call About("str 50 again", u)
        set i = UnitAddItemById(u, 'rst1')
        call About("an item " + GetItemName(i), u)
        set i = UnitRemoveItemFromSlot(u, 0)
        call About("its first let go " + GetItemName(i), u)
        call Log(Is(UnitAddItem(u, i)) + Is(UnitHasItem(u, i)))
        call About("given back", u)
        set i = CreateItem('ratc', 0, 0)
        call Log(Is(UnitAddItem(u, i)) + I2S(GetItemCharges(i)))
        call About("claws", u)
        call RemoveItem(i)
        set i = UnitAddItemById(u, 'bspd')
        call Log(Is(UnitAddItemToSlotById(u, 'rin1', 5)) + Is(UnitAddItemToSlotById(u, 'rin1', 5)) + Is(UnitItemInSlot(u, 3) == i))
        call About("boots", u)
        call AddHeroXP(u, 1000, false)
        call About("xp 1000", u)
        call SelectHeroSkill(u, 'AHhb')
        call SelectHeroSkill(u, 'AHhb')
        call SelectHeroSkill(u, 'AHds')
        call SelectHeroSkill(u, 'AHbz')
        call About("skills", u)
        call SetUnitAbilityLevel(u, 'AHhb', 3)
        call About("holy light 3", u)
        call Log(Is(UnitModifySkillPoints(u, 2)))
        call About("points", u)
        call Log(Is(UnitStripHeroLevel(u, 2)))
        call About("two levels less", u)
        call SetHeroLevel(u, 3, false)
        call About("level 3", u)
        call Log(Is(UnitAddAbility(u, 'Adef')) + Is(UnitAddAbility(u, 'Adef')))
        call About("defend", u)
        call Log(Is(UnitRemoveAbility(u, 'Adef')) + Is(UnitRemoveAbility(u, 'Adef')))
        call About("none", u)
    endfunction

    private function Deselected takes nothing returns nothing
        call Log("deselected " + GetUnitName(GetTriggerUnit()) + Is(IsUnitSelected(GetTriggerUnit(), Player(0))))
    endfunction

    private function Pick takes nothing returns nothing
        if at == all then
            call BlzFrameSetText(step, "end")
            return
        endif
        call ClearSelection()
        call SelectUnit(units[at], true)
        call BlzFrameSetText(step, names[at])
        if names[at] == "dead" then
            call KillUnit(units[at])
            call Line()
            call Log("killed: selected " + Is(IsUnitSelected(units[at], Player(0))))
        endif
        set at = at + 1
        call TimerStart(CreateTimer(), 3, false, function Pick)
    endfunction

    private function One takes unit u, string name returns nothing
        set units[all] = u
        set names[all] = name
        set all = all + 1
    endfunction

    private function Make takes nothing returns nothing
        local unit u = gg_unit_hfoo_0002
        local integer i
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, true)
        call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, true)
        call Paladin(gg_unit_Hpal_0001)
        call One(gg_unit_Hpal_0001, "paladin")
        call SetWidgetLife(u, 111)
        call Log(Is(UnitAddAbility(u, 'AHtb')) + Is(UnitAddItemById(u, 'rst1') == null))
        call SetUnitMoveSpeed(u, 400)
        call About("footman", u)
        call One(u, "footman")
        set u = gg_unit_hsor_0003
        call SetUnitOwner(u, Player(1), true)
        call About("theirs", u)
        call One(u, "theirs")
        set u = CreateUnit(Player(0), 'Hmkg', -256, -768, 90)
        call SetHeroLevel(u, 6, false)
        call UnitAddItemById(u, 'bspd')
        call SetUnitState(u, UNIT_STATE_MANA, 33)
        call SelectHeroSkill(u, 'AHtb')
        call About("made", u)
        call One(u, "made")
        set u = gg_unit_hpea_0008
        call KillUnit(u)
        call About("killed", u)
        set u = CreateUnit(Player(0), 'Hpal', -256, -900, 90)
        call SelectHeroSkill(u, 'AHhb')
        call SelectHeroSkill(u, 'AHhb')
        call About("a new one", u)
        call SetHeroLevel(u, 2, false)
        call SelectHeroSkill(u, 'AHhb')
        call About("level 2", u)
        call AddHeroXP(u, 299, false)
        call About("299 more", u)
        call SetHeroXP(u, 100, false)
        call About("xp 100", u)
        call SetWidgetLife(u, 10)
        call SetUnitState(u, UNIT_STATE_MANA, 10)
        call SetHeroStr(u, 10, true)
        call SetHeroInt(u, 10, true)
        call About("less", u)
        set i = 0
        loop
            exitwhen i == 7
            call Log(Is(UnitAddItemById(u, 'rst1') == null))
            set i = i + 1
        endloop
        call Log(Is(UnitStripHeroLevel(u, 9)))
        call About("stripped", u)
        call Log(Is(UnitRemoveAbility(u, 'AHhb')) + Is(UnitRemoveAbility(u, 'AHad')) + I2S(SetUnitAbilityLevel(u, 'AHds', 2)) + I2S(IncUnitAbilityLevel(u, 'AHds')))
        call About("removed", u)
        call SelectHeroSkill(u, 'AHds')
        call Log(I2S(SetUnitAbilityLevel(u, 'AHds', 9)) + I2S(DecUnitAbilityLevel(u, 'AHds')))
        call About("divine", u)
        call ReviveHero(u, 0, 0, false)
        call One(u, "late")
        call TriggerRegisterPlayerUnitEvent(deselected, Player(0), EVENT_PLAYER_UNIT_DESELECTED, null)
        call TriggerAddAction(deselected, function Deselected)
        call RemoveUnit(gg_unit_Obla_0007)
        call One(gg_unit_htow_0004, "townhall")
        call One(gg_unit_Ulic_0010, "dead")
        call One(gg_unit_hfoo_0002, "last")
        call TimerStart(CreateTimer(), 0.5, false, function Pick)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
