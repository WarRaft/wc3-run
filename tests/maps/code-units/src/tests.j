// The map's units as its code asks of them, and what it's told as the
// player selects them. Checked by wc3-rs's Console, which runs it with no
// game (editor/src/made.test.rs: CODE_UNITS_TREE). The texts named
// CodeTold* say what came of it. Taken by
// tests/maps/fdf-models.sh <game> <out> code-units, which clicks them.

library CodeUnits initializer Start

    globals
        private framehandle array logs
        private string array said
        private integer count = 0
        private real y = 0.56
        private unit array units
        private integer all = 0
        private unit before = null
    endglobals

    private function Told takes string name returns nothing
        set logs[count] = BlzCreateFrameByType("TEXT", "CodeTold" + name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[count], FRAMEPOINT_TOPLEFT, 0.02, y)
        call BlzFrameSetScale(logs[count], 0.7)
        set said[count] = ""
        set y = y - 0.011
        set count = count + 1
    endfunction

    private function Log takes integer i, string s returns nothing
        set said[i] = said[i] + " " + s
        call BlzFrameSetText(logs[i], said[i])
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

    // Which of them: its place.
    private function Which takes unit u returns string
        local integer i = 0
        if u == null then
            return "null"
        endif
        loop
            exitwhen i == all
            if units[i] == u then
                return I2S(i)
            endif
            set i = i + 1
        endloop
        return "?"
    endfunction

    // Each its own line: what it is.
    private function About takes integer line, unit u returns nothing
        local integer i = 0
        local string s = ""
        call Log(line, GetUnitName(u) + " " + GetHeroProperName(u) + " " + I2S(GetUnitTypeId(u)) + " p" + I2S(GetPlayerId(GetOwningPlayer(u))))
        call Log(line, "life " + R(GetUnitState(u, UNIT_STATE_LIFE)) + "/" + R(GetUnitState(u, UNIT_STATE_MAX_LIFE)) + " " + R(GetWidgetLife(u)) + " mana " + R(GetUnitState(u, UNIT_STATE_MANA)) + "/" + R(GetUnitState(u, UNIT_STATE_MAX_MANA)))
        call Log(line, "lv" + I2S(GetHeroLevel(u)) + "," + I2S(GetUnitLevel(u)) + " xp" + I2S(GetHeroXP(u)) + " sp" + I2S(GetHeroSkillPoints(u)))
        call Log(line, "st" + I2S(GetHeroStr(u, false)) + "," + I2S(GetHeroAgi(u, false)) + "," + I2S(GetHeroInt(u, false)) + "+" + I2S(GetHeroStr(u, true)) + "," + I2S(GetHeroAgi(u, true)) + "," + I2S(GetHeroInt(u, true)))
        call Log(line, "sp" + R(GetUnitMoveSpeed(u)) + "," + R(GetUnitDefaultMoveSpeed(u)) + " f" + I2S(GetUnitFoodUsed(u)) + "," + I2S(GetUnitFoodMade(u)) + " pv" + I2S(GetUnitPointValue(u)) + " r" + I2S(GetHandleId(GetUnitRace(u))))
        loop
            exitwhen i == 27
            set s = s + Is(IsUnitType(u, ConvertUnitType(i)))
            set i = i + 1
        endloop
        call Log(line, s)
        call Log(line, I2S(UnitInventorySize(u)) + GetItemName(UnitItemInSlot(u, 0)) + "," + I2S(GetItemCharges(UnitItemInSlot(u, 2))) + "," + I2S(GetItemTypeId(UnitItemInSlot(u, 1))) + " a" + I2S(GetUnitAbilityLevel(u, 'AHhb')) + I2S(GetUnitAbilityLevel(u, 'Adef')) + I2S(GetUnitAbilityLevel(u, 'AInv')))
        call Log(line, "o" + Is(IsUnitAlly(u, Player(0))) + Is(IsUnitEnemy(u, Player(0))) + Is(IsUnitOwnedByPlayer(u, Player(0))) + Is(IsUnitHidden(u)) + " d" + I2S(GetUnitUserData(u)))
    endfunction

    // Where: the game may put one where it fits.
    private function Where takes integer line, unit u returns nothing
        call Log(line, R(GetUnitX(u)) + "," + R(GetUnitY(u)) + "," + R(GetUnitFacing(u)))
    endfunction

    private function Mine takes nothing returns boolean
        return GetOwningPlayer(GetFilterUnit()) == Player(0) and not IsUnitType(GetFilterUnit(), UNIT_TYPE_STRUCTURE)
    endfunction

    private function Each takes nothing returns nothing
        call Log(count - 1, Which(GetEnumUnit()))
    endfunction

    private function Group takes string name, group g returns nothing
        call Told(name)
        call ForGroup(g, function Each)
        call Log(count - 1, "first " + Which(FirstOfGroup(g)) + " of " + I2S(CountUnitsInGroup(g)))
    endfunction

    private function Add takes group g, integer a, integer b, integer c, integer d returns nothing
        call GroupClear(g)
        call GroupAddUnit(g, units[a])
        call GroupAddUnit(g, units[b])
        call GroupAddUnit(g, units[c])
        call GroupAddUnit(g, units[d])
    endfunction

    // Told: what's selected.
    private function Picked takes nothing returns nothing
        local string s = "s"
        if GetTriggerEventId() == EVENT_PLAYER_UNIT_DESELECTED then
            set s = "d"
        endif
        call Log(0, s + Which(GetTriggerUnit()) + "p" + I2S(GetPlayerId(GetTriggerPlayer())) + Is(IsUnitSelected(GetTriggerUnit(), Player(0))))
        call TriggerSleepAction(0.1)
        call Log(0, "w" + Which(GetTriggerUnit()))
    endfunction

    private function Others takes nothing returns nothing
        call Log(0, "o" + Which(GetTriggerUnit()))
    endfunction

    private function One takes nothing returns nothing
        call Log(1, "e" + Which(GetTriggerUnit()) + Is(GetTriggerEventId() == EVENT_UNIT_SELECTED) + Is(GetTriggerPlayer() == null) + Is(GetTriggerPlayer() == Player(0)))
    endfunction

    private function Now takes nothing returns nothing
        local group g = CreateGroup()
        local unit u
        call GroupEnumUnitsSelected(g, Player(0), null)
        set u = FirstOfGroup(g)
        if u != before then
            call Log(2, Which(u) + GetUnitName(u))
        endif
        set before = u
        call DestroyGroup(g)
    endfunction

    private function Select takes nothing returns nothing
        call Log(0, "c")
        call SelectUnit(units[1], true)
        call Log(0, "c2")
        call ClearSelection()
        call SelectUnit(units[0], true)
        call Log(0, "c3")
        call SelectUnitForPlayerSingle(units[5], Player(0))
        call Log(0, "c4")
        call SetCameraPosition(0, 300)
    endfunction

    private function Make takes nothing returns nothing
        local trigger t = CreateTrigger()
        local group g = CreateGroup()
        local integer i = 0
        set units[0] = gg_unit_Hpal_0001
        set units[1] = gg_unit_hfoo_0002
        set units[2] = gg_unit_hsor_0003
        set units[3] = gg_unit_htow_0004
        set units[4] = gg_unit_hgry_0005
        set units[5] = gg_unit_ogru_0006
        set units[6] = gg_unit_Obla_0007
        set units[7] = gg_unit_hpea_0008
        set units[8] = gg_unit_ngol_0009
        set units[9] = gg_unit_Ulic_0010
        set units[10] = CreateUnit(Player(0), 'Hmkg', -256, -768, 90)
        set units[11] = CreateUnit(Player(0), 'nope', 0, 0, 0)
        set all = 11
        call Told("Picked")
        call Told("One")
        call Told("Now")
        call Told("Data")
        loop
            exitwhen i == all
            call Told("Unit" + I2S(i))
            call About(count - 1, units[i])
            call Told("Where" + I2S(i))
            call Where(count - 1, units[i])
            set i = i + 1
        endloop
        call Log(3, Which(units[11]) + " " + GetUnitName(null) + I2S(GetUnitTypeId(null)) + " " + GetObjectName('hfoo') + GetObjectName('AHhb') + " " + Is(IsHeroUnitId('Hpal')) + Is(IsHeroUnitId('hfoo')))
        call SetUnitUserData(units[1], 7)
        call SetUnitState(units[1], UNIT_STATE_LIFE, 100)
        call Log(3, I2S(GetUnitUserData(units[1])) + " " + R(GetWidgetLife(units[1])))
        call SetWidgetLife(units[1], 9999)
        call Log(3, R(GetWidgetLife(units[1])) + " " + R(GetUnitLifePercent(units[1])))
        call SetUnitState(units[2], UNIT_STATE_MANA, 9999)
        call Log(3, R(GetUnitState(units[2], UNIT_STATE_MANA)))
        call GroupEnumUnitsOfPlayer(g, Player(0), null)
        call Group("OfPlayer", g)
        call GroupEnumUnitsOfPlayer(g, Player(0), Condition(function Mine))
        call Group("Filter", g)
        call GroupEnumUnitsInRange(g, 0, 0, 300, null)
        call Group("InRange", g)
        call GroupEnumUnitsInRange(g, 0, -300, 900, null)
        call Group("InRange2", g)
        call GroupClear(g)
        call GroupAddUnit(g, units[4])
        call GroupAddUnit(g, units[1])
        call GroupAddUnit(g, units[4])
        call GroupAddUnit(g, units[0])
        call GroupRemoveUnit(g, units[1])
        call Log(3, Is(IsUnitInGroup(units[1], g)) + Is(IsUnitInGroup(units[0], g)))
        call Group("Added", g)
        call Add(g, 4, 1, 7, 2)
        call Group("Added2", g)
        call Add(g, 1, 0, 4, 9)
        call Group("Added3", g)
        call Add(g, 2, 3, 8, 5)
        call Group("Added4", g)
        call Add(g, 10, 9, 6, 0)
        call Group("Added5", g)
        call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, true)
        call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, true)
        set i = 0
        call TriggerRegisterPlayerSelectionEventBJ(t, Player(0), true)
        call TriggerRegisterPlayerSelectionEventBJ(t, Player(0), false)
        call TriggerAddAction(t, function Picked)
        set t = CreateTrigger()
        loop
            set i = i + 1
            exitwhen i == bj_MAX_PLAYER_SLOTS
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_SELECTED, null)
        endloop
        call TriggerAddAction(t, function Others)
        set t = CreateTrigger()
        call TriggerRegisterUnitEvent(t, units[0], EVENT_UNIT_SELECTED)
        call TriggerAddAction(t, function One)
        call TimerStart(CreateTimer(), 1, false, function Select)
        call TimerStart(CreateTimer(), 0.5, true, function Now)
        call FogEnable(false)
        call FogMaskEnable(false)
        call SetCameraPosition(0, 300)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
