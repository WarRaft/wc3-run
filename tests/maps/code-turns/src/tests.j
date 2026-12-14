// Units told to go, one by one in the open: how they turn, set off, stop, each
// 0.03 s (the game's tick). For wc3-rs's Console (editor/src/console.test.rs:
// CODE_TURNS_TREES). Taken by tests/maps/steps.sh <game> <out> code-turns.
// A line a unit: where it is (from where it was made), where it faces; "!"
// once its order's over.

library CodeTurns initializer Start

    globals
        private constant integer SCENES = 11
        private constant integer LONG = 110
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer tick = 0
        private unit array u
        private real array at_x
        private real array at_y
        private real array goal
        private integer array over
    endglobals

    // One faces f; told to go d far that way (a). Over 600: after 0.6 s, the
    // rest is how far aside it's told to go then.
    private function G takes integer i, integer id, real f, real a, real d returns nothing
        set at_x[i] = -500 + 1000 * ModuloInteger(i, 2) + 7
        set at_y[i] = -500 + 1000 * (i / 2) + 7
        set u[i] = CreateUnit(Player(0), id, at_x[i], at_y[i], f)
        set over[i] = 0
        set goal[i] = 0
        if d > 600 then
            set goal[i] = d - 600
            set d = 350
        endif
        call IssuePointOrder(u[i], "move", at_x[i] + d * Cos(a * bj_DEGTORAD), at_y[i] + d * Sin(a * bj_DEGTORAD))
    endfunction

    private function Scene takes integer s returns nothing
        local integer i = 0
        loop
            exitwhen i == 4
            call RemoveUnit(u[i])
            set i = i + 1
        endloop
        if s == 0 then
            call G(0, 'hfoo', 0, 0, 250)
            call G(1, 'hfoo', 0, 30, 250)
            call G(2, 'hfoo', 0, 59, 250)
            call G(3, 'hfoo', 0, 62, 250)
        elseif s == 1 then
            call G(0, 'hfoo', 0, 90, 250)
            call G(1, 'hfoo', 0, 135, 250)
            call G(2, 'hfoo', 0, 180, 250)
            call G(3, 'hfoo', 0, -90, 250)
        elseif s == 2 then
            call G(0, 'hfoo', 0, 0, 4)
            call G(1, 'hfoo', 0, 0, 9)
            call G(2, 'hfoo', 0, 0, 12)
            call G(3, 'hfoo', 0, 0, 20)
        elseif s == 3 then
            call G(0, 'hfoo', 0, 0, 40)
            call G(1, 'hfoo', 0, 90, 4)
            call G(2, 'hfoo', 0, 90, 12)
            call G(3, 'hfoo', 0, 90, 40)
        elseif s == 4 then
            call G(0, 'hpea', 0, 45, 250)
            call G(1, 'hpea', 0, 90, 250)
            call G(2, 'hpea', 0, 180, 250)
            call G(3, 'hkni', 0, 45, 250)
        elseif s == 5 then
            call G(0, 'hkni', 0, 90, 250)
            call G(1, 'hkni', 0, 180, 250)
            call G(2, 'hmtt', 0, 45, 250)
            call G(3, 'hmtt', 0, 90, 250)
        elseif s == 6 then
            call G(0, 'hmtt', 0, 180, 250)
            call G(1, 'hmtm', 0, 45, 250)
            call G(2, 'hmtm', 0, 90, 250)
            call G(3, 'hmtm', 0, 180, 250)
        elseif s == 7 then
            call G(0, 'hgyr', 0, 45, 250)
            call G(1, 'hgyr', 0, 90, 250)
            call G(2, 'hgyr', 0, 180, 250)
            call G(3, 'Hpal', 0, 45, 250)
        elseif s == 8 then
            call G(0, 'Hpal', 0, 90, 250)
            call G(1, 'Hpal', 0, 180, 250)
            call G(2, 'uabo', 0, 45, 250)
            call G(3, 'uabo', 0, 90, 250)
        elseif s == 9 then
            call G(0, 'uabo', 0, 180, 250)
            call G(1, 'oshd', 0, 45, 250)
            call G(2, 'oshd', 0, 90, 250)
            call G(3, 'oshd', 0, 180, 250)
        elseif s == 10 then
            call G(0, 'hfoo', 0, 0, 630)
            call G(1, 'hfoo', 0, 0, 690)
            call G(2, 'hfoo', 0, 0, 750)
            call G(3, 'hfoo', 0, 0, 780)
        endif
    endfunction

    private function Seen takes integer s, integer at returns nothing
        local integer i = 0
        local integer k
        loop
            exitwhen i == 4
            set k = s * 4 + i
            if over[i] < 8 then
                set said[k] = said[k] + " " + R2SW(GetUnitX(u[i]) - at_x[i], 0, 1) + "," + R2SW(GetUnitY(u[i]) - at_y[i], 0, 1) + "," + R2SW(GetUnitFacing(u[i]), 0, 1)
                if GetUnitCurrentOrder(u[i]) == 0 then
                    set over[i] = over[i] + 1
                    set said[k] = said[k] + "!"
                endif
                if at == LONG - 1 then
                    call BlzFrameSetText(logs[k], said[k])
                endif
            elseif at == LONG - 1 then
                call BlzFrameSetText(logs[k], said[k])
            endif
            if at == 20 and goal[i] > 0 then
                call IssuePointOrder(u[i], "move", GetUnitX(u[i]) + 150 * Cos(goal[i] * bj_DEGTORAD), GetUnitY(u[i]) + 150 * Sin(goal[i] * bj_DEGTORAD))
            endif
            set i = i + 1
        endloop
    endfunction

    private function Look takes nothing returns nothing
        local integer s = tick
        set tick = tick + 1
        if tick == 1 then
            call BlzFrameSetText(step, "turns-1")
        endif
        if s == SCENES * LONG + 20 then
            call BlzFrameSetText(step, "end")
        endif
        if s < SCENES * LONG then
            if ModuloInteger(s, LONG) == 0 then
                call Scene(s / LONG)
            endif
            call Seen(s / LONG, ModuloInteger(s, LONG))
        endif
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        loop
            exitwhen i == SCENES * 4
            set logs[i] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(i + 1), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(logs[i], FRAMEPOINT_TOPLEFT, 0.06, 0.55 - 0.0025 * i)
            call BlzFrameSetScale(logs[i], 0.5)
            call BlzFrameSetEnable(logs[i], false)
            set said[i] = I2S(i) + ":"
            call BlzFrameSetText(logs[i], said[i])
            set i = i + 1
        endloop
        call TimerStart(CreateTimer(), 0.03, true, function Look)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
