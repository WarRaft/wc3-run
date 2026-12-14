// Units that go and meet others that go: head on, across, from behind, in
// a gap, to one place. For wc3-rs's Console (editor/src/console.test.rs:
// CODE_CROWDS_TREES). Taken by tests/maps/steps.sh <game> <out> code-crowds.
// A line a unit a scene: where it is each tenth of a second ("!" once its
// order's over).

library CodeCrowds initializer Start

    globals
        private constant integer SCENES = 24
        private constant integer LONG = 50
        private constant integer MOST = 8
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer tick = 0
        private unit array u
        private integer n = 0
        private destructable array d
        private integer trees = 0
        private integer array over
        private real array to_x
        private real array to_y
    endglobals

    private function T takes real x, real y returns nothing
        set d[trees] = CreateDestructable('LTlt', x, y, 270, 1, 0)
        set trees = trees + 1
    endfunction

    private function Wall takes real x, real y, integer n, boolean up returns nothing
        local integer i = 0
        loop
            exitwhen i == n
            if up then
                call T(x, y + 128 * i)
            else
                call T(x + 128 * i, y)
            endif
            set i = i + 1
        endloop
    endfunction

    private function Clear takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i == trees
            call RemoveDestructable(d[i])
            set i = i + 1
        endloop
        set trees = 0
        set i = 0
        loop
            exitwhen i == n
            call RemoveUnit(u[i])
            set u[i] = null
            set i = i + 1
        endloop
        set n = 0
    endfunction

    // One made facing where it goes; told to go once all are made. (Aside of
    // the cells' edges: there how the game rounds tells which it's in.)
    private function G takes integer p, integer id, real x, real y, real tx, real ty returns nothing
        set x = x + 7
        set y = y + 7
        set tx = tx + 7
        set ty = ty + 7
        set u[n] = CreateUnit(Player(p), id, x, y, bj_RADTODEG * Atan2(ty - y, tx - x))
        set to_x[n] = tx
        set to_y[n] = ty
        set over[n] = 0
        set n = n + 1
    endfunction

    private function Scene takes integer s returns nothing
        local integer i = 0
        call Clear()
        if s == 0 then
            // (Head on.)
            call G(0, 'hfoo', -400, 0, 400, 0)
            call G(0, 'hfoo', 400, 0, -400, 0)
        elseif s == 1 then
            call G(0, 'hfoo', -400, 0, 400, 0)
            call G(1, 'hfoo', 400, 0, -400, 0)
        elseif s == 2 then
            // (A quicker one.)
            call G(0, 'hfoo', -400, 0, 400, 0)
            call G(0, 'hkni', 400, 0, -400, 0)
        elseif s == 3 then
            call G(0, 'hkni', -400, 0, 400, 0)
            call G(0, 'hfoo', 400, 0, -400, 0)
        elseif s == 4 then
            call G(0, 'hfoo', -400, 0, 400, 0)
            call G(1, 'hkni', 400, 0, -400, 0)
        elseif s == 5 then
            // (A little aside.)
            call G(0, 'hfoo', -400, 20, 400, 20)
            call G(0, 'hfoo', 400, -20, -400, -20)
        elseif s == 6 then
            // (Across.)
            call G(0, 'hfoo', -400, 0, 400, 0)
            call G(0, 'hfoo', 0, -400, 0, 400)
        elseif s == 7 then
            call G(0, 'hfoo', 0, -400, 0, 400)
            call G(1, 'hfoo', -400, 0, 400, 0)
        elseif s == 8 then
            call G(0, 'hfoo', -400, 0, 400, 0)
            call G(0, 'hkni', 0, -500, 0, 400)
        elseif s == 9 then
            // (From behind.)
            call G(0, 'hfoo', -300, 0, 600, 0)
            call G(0, 'hkni', -500, 0, 600, 0)
        elseif s == 10 then
            call G(0, 'hfoo', -300, 0, 600, 0)
            call G(1, 'hkni', -500, 0, 600, 0)
        elseif s == 11 then
            call G(0, 'hmtt', -300, 0, 600, 0)
            call G(0, 'hkni', -500, 10, 600, 10)
        elseif s == 12 then
            // (A gap of 64.)
            call Wall(0, -608, 5, true)
            call Wall(0, 96, 5, true)
            call G(0, 'hfoo', -400, 0, 400, 0)
            call G(0, 'hfoo', 400, 0, -400, 0)
        elseif s == 13 then
            // (A long one, of 128.)
            call Wall(-256, -128, 5, false)
            call Wall(-256, 128, 5, false)
            call G(0, 'hfoo', -500, 0, 500, 0)
            call G(0, 'hfoo', 500, 0, -500, 0)
        elseif s == 14 then
            // (To one place.)
            call G(0, 'hfoo', -400, 0, 0, 0)
            call G(0, 'hfoo', 400, 0, 0, 0)
        elseif s == 15 then
            call G(0, 'hfoo', -400, 0, 0, 0)
            call G(0, 'hfoo', -300, 300, 0, 0)
            call G(0, 'hfoo', 300, 310, 0, 0)
            call G(0, 'hfoo', 500, 0, 0, 0)
            call G(0, 'hfoo', 0, -450, 0, 0)
        elseif s == 16 then
            // (Side by side, against one.)
            call G(0, 'hfoo', -400, 70, 400, 70)
            call G(0, 'hfoo', -400, 0, 400, 0)
            call G(0, 'hfoo', -400, -70, 400, -70)
            call G(0, 'hfoo', 400, 0, -400, 0)
        elseif s == 17 then
            // (One after another, against one.)
            call G(0, 'hfoo', -300, 0, 500, 0)
            call G(0, 'hfoo', -370, 0, 500, 0)
            call G(0, 'hfoo', -440, 0, 500, 0)
            call G(0, 'hfoo', 400, 0, -500, 0)
        elseif s == 18 then
            // (Three against three.)
            call G(0, 'hfoo', -400, 70, 400, 70)
            call G(0, 'hfoo', -400, 0, 400, 0)
            call G(0, 'hfoo', -400, -70, 400, -70)
            call G(1, 'hfoo', 400, 70, -400, 70)
            call G(1, 'hfoo', 400, 0, -400, 0)
            call G(1, 'hfoo', 400, -70, -400, -70)
        elseif s == 19 then
            // (Big ones.)
            call G(0, 'hmtt', -400, 0, 400, 0)
            call G(0, 'hmtt', 400, 0, -400, 0)
        elseif s == 20 then
            // (One who flies.)
            call G(0, 'hgyr', -400, 0, 400, 0)
            call G(0, 'hfoo', 400, 0, -400, 0)
        elseif s == 21 then
            call G(0, 'hfoo', -400, 0, 400, 0)
            call G(0, 'hfoo', 300, 260, -300, -300)
        elseif s == 22 then
            call G(0, 'hpea', -400, 0, 400, 0)
            call G(0, 'hpea', 400, 10, -400, 10)
        elseif s == 23 then
            // (It stops in another's way.)
            call G(0, 'hfoo', -150, 0, 100, 0)
            call G(0, 'hfoo', -400, 0, 500, 0)
        endif
        loop
            exitwhen i == n
            call IssuePointOrder(u[i], "move", to_x[i], to_y[i])
            set i = i + 1
        endloop
    endfunction

    private function Seen takes integer s returns nothing
        local integer i = 0
        local integer k
        loop
            exitwhen i == n
            set k = s * MOST + i
            if over[i] < 3 then
                set said[k] = said[k] + " " + R2SW(GetUnitX(u[i]), 0, 1) + "," + R2SW(GetUnitY(u[i]), 0, 1)
                if GetUnitCurrentOrder(u[i]) == 0 then
                    set over[i] = over[i] + 1
                    set said[k] = said[k] + "!"
                endif
                call BlzFrameSetText(logs[k], said[k])
            endif
            set i = i + 1
        endloop
    endfunction

    private function Look takes nothing returns nothing
        local integer s = tick
        set tick = tick + 1
        if tick == 1 then
            call BlzFrameSetText(step, "crowds-1")
        endif
        if s == SCENES * LONG + 5 then
            call BlzFrameSetText(step, "end")
        endif
        if s < SCENES * LONG then
            if ModuloInteger(s, LONG) == 0 then
                call Scene(s / LONG)
            endif
            call Seen(s / LONG)
        endif
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        loop
            exitwhen i == SCENES * MOST
            set logs[i] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(i + 1), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(logs[i], FRAMEPOINT_TOPLEFT, 0.06, 0.55 - 0.0025 * i)
            call BlzFrameSetScale(logs[i], 0.5)
            call BlzFrameSetEnable(logs[i], false)
            set said[i] = I2S(i) + ":"
            call BlzFrameSetText(logs[i], said[i])
            set i = i + 1
        endloop
        call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, true)
        call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, true)
        call TimerStart(CreateTimer(), 0.1, true, function Look)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
