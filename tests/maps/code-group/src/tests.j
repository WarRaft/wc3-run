// Several units selected by the code, as the game shows them and tells
// them, for wc3-rs's Console (editor/src/console.test.rs:
// CODE_GROUP_TREES). Taken by tests/maps/steps.sh <game> <out> code-group.

library CodeGroup initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer lines = 0
        private integer at = 0
        private real y = 0.55
        private unit array u
        private group all = CreateGroup()
        private trigger picked = CreateTrigger()
    endglobals

    private function Line takes string s returns nothing
        set lines = lines + 1
        set logs[lines] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[lines], FRAMEPOINT_TOPLEFT, 0.06, y)
        call BlzFrameSetScale(logs[lines], 0.7)
        set said[lines] = s
        call BlzFrameSetText(logs[lines], s)
        set y = y - 0.011
    endfunction

    private function Log takes string s returns nothing
        set said[lines] = said[lines] + " " + s
        call BlzFrameSetText(logs[lines], said[lines])
    endfunction

    private function Short takes unit w returns string
        local integer i = 0
        loop
            exitwhen i == 45
            if u[i] == w then
                return I2S(i)
            endif
            set i = i + 1
        endloop
        return "?"
    endfunction

    private function Told takes nothing returns nothing
        if GetTriggerEventId() == EVENT_PLAYER_UNIT_SELECTED then
            call Log("+" + Short(GetTriggerUnit()))
        else
            call Log("-" + Short(GetTriggerUnit()))
        endif
    endfunction

    private function Selected takes nothing returns nothing
        local integer i = 0
        local string s = "[is"
        loop
            exitwhen i == 45
            if u[i] != null and IsUnitSelected(u[i], Player(0)) then
                set s = s + " " + I2S(i)
            endif
            set i = i + 1
        endloop
        set s = s + " in order"
        call GroupEnumUnitsSelected(all, Player(0), null)
        loop
            exitwhen FirstOfGroup(all) == null
            set s = s + " " + Short(FirstOfGroup(all))
            call GroupRemoveUnit(all, FirstOfGroup(all))
        endloop
        call Log(s + "]")
    endfunction

    private function Lives takes integer from returns nothing
        local integer i = 0
        loop
            exitwhen i == 12
            call SetWidgetLife(u[26 + i], 7 * (from + i + 1))
            set i = i + 1
        endloop
    endfunction

    private function Pick takes nothing returns nothing
        local integer i = 0
        if at > 0 then
            call Selected()
        endif
        set at = at + 1
        call Line(I2S(at) + ":")
        if at == 1 then
            call SelectUnit(u[0], true)
            call SelectUnit(u[1], true)
            call Selected()
        elseif at == 2 then
            call SelectUnit(u[2], true)
            call SelectUnit(u[3], true)
            call Selected()
        elseif at == 3 then
            call SelectUnit(u[1], false)
            call Selected()
        elseif at == 4 then
            call ClearSelection()
            loop
                exitwhen i == 15
                call SelectUnit(u[10 + i], true)
                set i = i + 1
            endloop
            call Selected()
        elseif at == 5 then
            call SelectUnit(u[18], false)
            call SelectUnit(u[3], true)
            call Selected()
        elseif at == 6 then
            call ClearSelection()
            call SelectUnit(u[4], true)
            call SelectUnit(u[0], true)
            call Selected()
        elseif at == 7 then
            call ClearSelection()
            call SelectUnit(u[5], true)
            call SelectUnit(u[6], true)
            call SelectUnit(u[0], true)
            call Selected()
        elseif at == 8 then
            call ClearSelection()
            call SelectUnit(u[4], true)
            call SelectUnit(u[7], true)
            call Selected()
        elseif at == 9 then
            call ClearSelection()
            call SelectUnit(u[10], true)
            call SelectUnit(u[11], true)
            call SelectUnit(u[12], true)
            call SetWidgetLife(u[11], 50)
            call SetWidgetLife(u[12], 200)
            call Selected()
        elseif at == 10 then
            call KillUnit(u[10])
            call Selected()
        elseif at == 11 then
            call ClearSelection()
            call SelectUnit(u[5], true)
            call SelectUnit(u[6], true)
            call Selected()
        elseif at == 12 then
            call SelectUnitAddForPlayer(u[2], Player(0))
            call SelectUnitForPlayerSingle(u[1], Player(0))
            call SelectUnitAddForPlayer(u[0], Player(0))
            call SelectUnitAddForPlayer(u[0], Player(0))
            call Selected()
        elseif at == 13 then
            call GroupAddUnit(all, u[8])
            call GroupAddUnit(all, u[9])
            call GroupAddUnit(all, u[13])
            call SelectGroupBJ(all)
            call Selected()
        elseif at == 14 then
            call ClearSelection()
            call SelectUnit(u[0], true)
            call SelectUnit(u[25], true)
            call SelectUnit(u[11], true)
            call SelectUnit(u[1], true)
            call Selected()
        elseif at == 15 then
            call ClearSelection()
            call SelectUnit(u[25], true)
            call SelectUnit(u[0], true)
            call SelectUnit(u[1], true)
            call Selected()
        elseif at == 16 then
            // Life from nine tenths to one.
            call ClearSelection()
            loop
                exitwhen i == 9
                call One(26 + i, 'hfoo', Player(0), -600 + i * 100, -850)
                call SetWidgetLife(u[26 + i], 42 * (9 - i))
                call SelectUnit(u[26 + i], true)
                set i = i + 1
            endloop
            call Selected()
        elseif at < 21 then
            call ClearSelection()
            call SelectUnit(u[26 + (at - 17) * 2], true)
        elseif at == 21 then
            // The player's: the sorceress' button clicked (pressed by
            // steps.sh, a second and a half on), then again.
            call ClearSelection()
            call SelectUnit(u[0], true)
            call SelectUnit(u[1], true)
            call SelectUnit(u[2], true)
            call SelectUnit(u[11], true)
        elseif at == 23 then
            // Tab, twice.
            call ClearSelection()
            call SelectUnit(u[0], true)
            call SelectUnit(u[1], true)
            call SelectUnit(u[2], true)
            call SelectUnit(u[11], true)
        elseif at == 25 then
            // Of those whose turn it is the second clicked.
        elseif at == 26 then
            call SelectUnit(u[3], true)
        elseif at == 27 then
            // Their bars' colours: life of each sixtieth, twelve a step.
            call ClearSelection()
            call KillUnit(u[13])
            call KillUnit(u[18])
            call KillUnit(u[10])
            loop
                exitwhen i == 12
                if i > 8 then
                    call One(26 + i, 'hfoo', Player(0), -600 + i * 100, -850)
                endif
                call SelectUnit(u[26 + i], true)
                set i = i + 1
            endloop
            call Lives(0)
        elseif at < 32 then
            call Lives((at - 27) * 12)
        elseif at == 32 then
            // Enemies: one; with one's own, before it, after it; two.
            call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, false)
            call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, false)
            call ClearSelection()
            call SelectUnit(u[7], true)
        elseif at == 33 then
            call SelectUnit(u[0], true)
        elseif at == 34 then
            call SelectUnit(u[7], true)
        elseif at == 35 then
            call ClearSelection()
            call SelectUnit(u[7], true)
            call SelectUnit(u[4], true)
        elseif at == 36 then
            call ClearSelection()
            call SelectUnit(u[4], true)
        elseif at > 36 then
            call BlzFrameSetText(step, "end")
            return
        endif
        call BlzFrameSetText(step, "group-" + I2S(at))
        if at > 20 and at < 27 then
            call TimerStart(CreateTimer(), 4, false, function Pick)
        else
            call TimerStart(CreateTimer(), 3, false, function Pick)
        endif
    endfunction

    private function One takes integer i, integer id, player p, real x, real yy returns nothing
        set u[i] = CreateUnit(p, id, x, yy, 270)
    endfunction

    private function Make takes nothing returns nothing
        local player p = Player(0)
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call SetPlayerAlliance(p, Player(1), ALLIANCE_PASSIVE, true)
        call SetPlayerAlliance(Player(1), p, ALLIANCE_PASSIVE, true)
        call FogEnable(false)
        call FogMaskEnable(false)
        set u[0] = gg_unit_hfoo_0002
        set u[1] = gg_unit_Hpal_0001
        set u[2] = gg_unit_hsor_0003
        set u[3] = gg_unit_hpea_0008
        set u[4] = gg_unit_ogru_0006
        set u[5] = gg_unit_htow_0004
        call One(6, 'hbar', p, 900, 700)
        call One(7, 'ogru', Player(1), 500, -300)
        call One(8, 'hpea', p, 600, 100)
        call One(9, 'hkni', p, 700, 100)
        call One(10, 'hfoo', p, -600, -700)
        call One(11, 'hfoo', p, -500, -700)
        call One(12, 'hfoo', p, -400, -700)
        call One(13, 'hmpr', p, -300, -700)
        call One(14, 'hkni', p, -200, -700)
        call One(15, 'hrif', p, -100, -700)
        call One(16, 'Hamg', p, 0, -700)
        call One(17, 'hsor', p, 100, -700)
        call One(18, 'hmpr', p, 200, -700)
        call One(19, 'hgyr', p, 300, -700)
        call One(20, 'hkni', p, 400, -700)
        call One(21, 'Hmkg', p, 500, -700)
        call One(22, 'hmtm', p, 600, -700)
        call One(23, 'hfoo', p, 700, -700)
        call One(24, 'hrif', p, 800, -700)
        call One(25, 'Hpal', p, 900, -700)
        call SetHeroLevel(u[21], 8, false)
        call TriggerRegisterPlayerUnitEvent(picked, p, EVENT_PLAYER_UNIT_SELECTED, null)
        call TriggerRegisterPlayerUnitEvent(picked, p, EVENT_PLAYER_UNIT_DESELECTED, null)
        call TriggerAddAction(picked, function Told)
        call Pick()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
