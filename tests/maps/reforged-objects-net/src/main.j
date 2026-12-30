// The looks of the first player alone changed, under GetLocalPlayer(): the
// destructables, the units and the random numbers both games then have are the
// same, and they stay in step. At last those two sorts are made whose skin,
// lean and colour are each player's own.
native BlzCreateDestructableWithSkinPitchRollColor takes integer objectid, real x, real y, real face, real roll, real pitch, real scale, integer variation, integer skinId, playercolor color returns destructable
native SetDestructableColor takes destructable d, playercolor color returns nothing
native SetDestructableVertexColor takes destructable d, integer red, integer green, integer blue, integer alpha returns nothing
native BlzGetNumDoodads takes nothing returns integer
native BlzGetDoodadX takes integer index returns real
native BlzSetSingleDoodadAnimation takes integer index, string animName, boolean animRandom returns nothing
native BlzSetSingleDoodadColor takes integer index, playercolor whichColor returns nothing
native SetDoodadColor takes real x, real y, real radius, integer doodadID, boolean nearestOnly, playercolor whichColor returns nothing
native SetDoodadColorRect takes rect r, integer doodadID, playercolor whichColor returns nothing

library ReforgedObjectsNet initializer Init

    globals
        private string array lines
        private integer count = 0
        private integer step = 0
        private destructable array of
        private unit array units
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
    endfunction

    private function State takes string what returns nothing
        local integer i = 0
        local string s = ""
        loop
            exitwhen i == 6
            set s = s + " " + I2S(GetDestructableTypeId(of[i])) + " " + R2S(GetDestructableX(of[i])) + " " + R2S(GetDestructableLife(of[i]))
            set i = i + 1
        endloop
        call Say(what + ":" + s)
        call Say(what + ": at " + R2S(GetUnitX(units[0])) + " " + R2S(GetUnitX(units[1])) + ", doodads " + I2S(BlzGetNumDoodads()) + " " + R2S(BlzGetDoodadX(4)) + ", random " + I2S(GetRandomInt(0, 1000000)))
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
        call PreloadGenEnd("Logs\\wc3run-reforged-objects-net-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    private function Step takes nothing returns nothing
        local boolean first = GetLocalPlayer() == Player(0)
        local integer skin = 'LTlt'
        local playercolor color = PLAYER_COLOR_BLUE
        local real lean = 0
        local rect r
        set step = step + 1
        call IssuePointOrder(units[0], "move", GetRandomReal(-500, 500), GetRandomReal(-500, 500))
        call IssuePointOrder(units[1], "move", GetRandomReal(-500, 500), GetRandomReal(-500, 500))
        if step == 2 then
            call State("at first")
            if first then
                call SetDestructableColor(of[0], PLAYER_COLOR_GREEN)
                call SetDestructableVertexColor(of[1], 255, 0, 0, 100)
                call SetDestructableVertexColor(of[2], 0, 0, 255, 255)
            endif
        elseif step == 3 then
            call State("destructables")
            // Made by both: a rect of one player's alone is itself a desync.
            set r = Rect(800, -800, 1000, -600)
            if first then
                call BlzSetSingleDoodadColor(0, PLAYER_COLOR_GREEN)
                call SetDoodadColor(0, -700, 400, 'D000', false, PLAYER_COLOR_BLUE)
                call SetDoodadColorRect(r, 'D000', PLAYER_COLOR_PURPLE)
            endif
            call RemoveRect(r)
            set r = null
        elseif step == 4 then
            call State("doodads")
            if first then
                call BlzSetSingleDoodadAnimation(1, "walk", true)
                call BlzSetSingleDoodadAnimation(2, "attack", true)
                call BlzSetSingleDoodadAnimation(4, "death", false)
            endif
        elseif step == 5 then
            call State("animations")
            call KillDestructable(of[1])
            call KillDestructable(of[2])
        elseif step == 6 then
            call State("killed")
            call DestructableRestoreLife(of[1], 50, true)
            call DestructableRestoreLife(of[2], 50, false)
        elseif step == 7 then
            call State("raised")
            if first then
                set skin = 'B000'
                set color = PLAYER_COLOR_PURPLE
                set lean = 30
            endif
            set of[3] = BlzCreateDestructableWithSkinPitchRollColor('LTbr', 300, 300, 270, lean, lean, 1, 0, skin, color)
            set of[4] = BlzCreateDestructableWithSkinPitchRollColor('LTlt', -300, 300, 270, lean, lean, 1, 3, skin, color)
        elseif step == 8 then
            call State("skins")
            call KillDestructable(of[3])
            call KillDestructable(of[4])
        elseif step == 9 then
            call State("skins killed")
            call DestructableRestoreLife(of[3], 20, true)
            call DestructableRestoreLife(of[4], 50, true)
        elseif step == 13 then
            call State("after")
            call Write()
        endif
    endfunction

    private function Init takes nothing returns nothing
        call FogEnable(false)
        call FogMaskEnable(false)
        set of[0] = CreateDestructable('B000', 0, 200, 270, 1, 0)
        set of[1] = CreateDestructable('LTlt', 100, 200, 270, 1, 0)
        set of[2] = CreateDestructable('LTlt', -100, 200, 270, 1, 0)
        set units[0] = CreateUnit(Player(0), 'Hamg', -200, 0, 270)
        set units[1] = CreateUnit(Player(1), 'Hpal', 200, 0, 270)
        call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, true)
        call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, true)
        call TimerStart(CreateTimer(), 1.0, true, function Step)
    endfunction

endlibrary
