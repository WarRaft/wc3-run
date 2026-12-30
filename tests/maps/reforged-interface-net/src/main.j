// The interface of the first player alone changed, under GetLocalPlayer(): what
// both games then have of units, selections and random numbers is the same, and
// they stay in step. EnableSelect, 1.26a's own, too.
type framehandle extends handle
type originframetype extends handle
type framepointtype extends handle
constant native ConvertOriginFrameType takes integer i returns originframetype
constant native ConvertFramePointType takes integer i returns framepointtype
native BlzGetOriginFrame takes originframetype frameType, integer index returns framehandle
native BlzFrameClearAllPoints takes framehandle frame returns nothing
native BlzFrameSetAbsPoint takes framehandle frame, framepointtype point, real x, real y returns nothing
native BlzHideOriginFrames takes boolean enable returns nothing
native BlzEnableUIAutoPosition takes boolean enable returns nothing
native BlzSetHUDScale takes integer scale returns nothing
native BlzEnableSelections takes boolean enableSelection, boolean enableSelectionCircle returns nothing
native BlzEnableTargetIndicator takes boolean enable returns nothing
native BlzChangeMinimapTerrainTex takes string texFile returns boolean
native BlzDisplayChatMessage takes player whichPlayer, integer recipient, string message returns nothing
native SetPortraitLight takes string portraitDNC returns nothing

library ReforgedInterfaceNet initializer Init

    globals
        private string array lines
        private integer count = 0
        private integer step = 0
        private integer array picked
        private integer array dropped
        private unit array units
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
    endfunction

    private function Selected takes integer p returns string
        local group g = CreateGroup()
        local unit u
        local string s = ""
        call GroupEnumUnitsSelected(g, Player(p), null)
        loop
            set u = FirstOfGroup(g)
            exitwhen u == null
            set s = s + " " + GetUnitName(u)
            call GroupRemoveUnit(g, u)
        endloop
        call DestroyGroup(g)
        set g = null
        return s
    endfunction

    private function State takes string what returns nothing
        call SyncSelections()
        call Say(what + ": chosen by 0:" + Selected(0) + ", by 1:" + Selected(1) + "; told " + I2S(picked[0]) + " " + I2S(picked[1]) + " " + I2S(dropped[0]) + " " + I2S(dropped[1]))
        call Say(what + ": at " + R2S(GetUnitX(units[0])) + " " + R2S(GetUnitX(units[1])) + ", random " + I2S(GetRandomInt(0, 1000000)))
    endfunction

    private function Picked takes nothing returns nothing
        set picked[GetPlayerId(GetTriggerPlayer())] = picked[GetPlayerId(GetTriggerPlayer())] + 1
    endfunction

    private function Dropped takes nothing returns nothing
        set dropped[GetPlayerId(GetTriggerPlayer())] = dropped[GetPlayerId(GetTriggerPlayer())] + 1
    endfunction

    // Each player's own hero chosen again.
    private function Choose takes nothing returns nothing
        if GetLocalPlayer() == Player(0) then
            call SelectUnit(units[0], true)
        else
            call SelectUnit(units[1], true)
        endif
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i == count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-interface-net-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    private function Step takes nothing returns nothing
        local boolean first = GetLocalPlayer() == Player(0)
        set step = step + 1
        call IssuePointOrder(units[0], "move", GetRandomReal(-500, 500), GetRandomReal(-500, 500))
        call IssuePointOrder(units[1], "move", GetRandomReal(-500, 500), GetRandomReal(-500, 500))
        if step == 1 then
            call Choose()
        elseif step == 2 then
            call State("at first")
            if first then
                call BlzHideOriginFrames(true)
            endif
        elseif step == 3 then
            call State("hidden")
            if first then
                call BlzHideOriginFrames(false)
                call BlzSetHUDScale(75)
                call BlzEnableUIAutoPosition(false)
                call BlzFrameClearAllPoints(BlzGetOriginFrame(ConvertOriginFrameType(8), 0))
                call BlzFrameSetAbsPoint(BlzGetOriginFrame(ConvertOriginFrameType(8), 0), ConvertFramePointType(4), 0.4, 0.4)
            endif
        elseif step == 4 then
            call State("scaled")
            if first then
                call BlzChangeMinimapTerrainTex("ReplaceableTextures\\CommandButtons\\BTNFootman.blp")
                call SetPortraitLight("Environment\\DNC\\DNCUnderground\\DNCUndergroundUnit\\DNCUndergroundUnit.mdl")
                call BlzDisplayChatMessage(Player(1), 3, "to one")
                call BlzEnableTargetIndicator(false)
            endif
        elseif step == 5 then
            call State("the pictures")
            if first then
                call BlzEnableSelections(false, false)
            endif
        elseif step == 7 then
            call State("no selections")
            if first then
                call BlzEnableSelections(true, true)
            endif
            call Choose()
        elseif step == 9 then
            call State("selections again")
            if first then
                call EnableSelect(false, false)
            endif
        elseif step == 11 then
            call State("no EnableSelect")
            if first then
                call EnableSelect(true, true)
                call BlzSetHUDScale(100)
            endif
            call Choose()
        elseif step == 13 then
            call State("after")
            call Write()
        endif
    endfunction

    private function Init takes nothing returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_SELECTED, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_UNIT_SELECTED, null)
        call TriggerAddAction(t, function Picked)
        set t = CreateTrigger()
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_DESELECTED, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_UNIT_DESELECTED, null)
        call TriggerAddAction(t, function Dropped)
        call FogEnable(false)
        call FogMaskEnable(false)
        set units[0] = CreateUnit(Player(0), 'Hamg', -200, 0, 270)
        set units[1] = CreateUnit(Player(1), 'Hpal', 200, 0, 270)
        call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, true)
        call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, true)
        // (An action, not a timer's: SyncSelections waits.)
        set t = CreateTrigger()
        call TriggerRegisterTimerEvent(t, 1.0, true)
        call TriggerAddAction(t, function Step)
        set t = null
    endfunction

endlibrary
