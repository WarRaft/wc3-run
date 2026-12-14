// Units' ways: round trees, buildings, standing units, through gaps by their
// size, to where there's no way; where one's put when something stands there.
// For wc3-rs's Console (editor/src/console.test.rs: CODE_WAYS_TREES). Taken
// by tests/maps/steps.sh <game> <out> code-ways. A line a scene: first where
// units are put (a scene a tenth of a second), then walks, their places each
// tenth of a second.

library CodeWays initializer Start

    globals
        private constant integer PUTS = 14
        private constant integer WALKS = 40
        private constant integer LONG = 60
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer tick = 0
        private unit u = null
        private unit other = null
        private player mine = null
        private destructable array d
        private integer trees = 0
        private unit array stand
        private integer stands = 0
        private integer seed = 7
        private integer array kinds
        private integer stopped = 0
    endglobals

    private function Log takes integer s, string what returns nothing
        set said[s] = said[s] + " " + what
        call BlzFrameSetText(logs[s], said[s])
    endfunction

    private function T takes real x, real y returns nothing
        set d[trees] = CreateDestructable('LTlt', x, y, 270, 1, 0)
        set trees = trees + 1
    endfunction

    private function S takes integer id, real x, real y returns nothing
        set stand[stands] = CreateUnit(Player(0), id, x, y, 270)
        call PauseUnit(stand[stands], true)
        set stands = stands + 1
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

    private function Wood takes real x, real y, integer w, integer n returns nothing
        local integer i = 0
        loop
            exitwhen i == n
            set seed = ModuloInteger(seed * 1103 + 12345, 65536)
            call T(x + ModuloInteger(seed / 16, w) * 64, y + ModuloInteger(seed / 512, w) * 64)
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
            exitwhen i == stands
            call RemoveUnit(stand[i])
            set i = i + 1
        endloop
        set stands = 0
        if u != null then
            call RemoveUnit(u)
            set u = null
        endif
        if other != null then
            call RemoveUnit(other)
            set other = null
        endif
    endfunction

    private function At takes unit who returns string
        return I2S(R2I(GetUnitX(who))) + "," + I2S(R2I(GetUnitY(who)))
    endfunction

    // Each kind made over a grid of places about (x, y).
    private function Grid takes integer s, real x, real y, real far returns nothing
        local integer k = 0
        local integer i
        local integer j
        local unit who
        loop
            exitwhen k == 5
            set j = -2
            loop
                exitwhen j > 2
                set i = -2
                loop
                    exitwhen i > 2
                    set who = CreateUnit(Player(0), kinds[k], x + i * far, y + j * far, 0)
                    call Log(s, At(who))
                    call RemoveUnit(who)
                    set i = i + 1
                endloop
                set j = j + 1
            endloop
            set k = k + 1
        endloop
        set who = null
    endfunction

    private function Crowd takes integer s, integer id, integer n, real x, real y returns nothing
        loop
            exitwhen n == 0
            call S(id, x, y)
            call Log(s, At(stand[stands - 1]))
            set n = n - 1
        endloop
    endfunction

    // One moved over a grid by SetUnitPosition, then by SetUnitX and Y.
    private function Moves takes integer s, real x, real y, boolean set_x returns nothing
        local integer i = -3
        local integer j
        loop
            exitwhen i > 3
            set j = -3
            loop
                exitwhen j > 3
                if set_x then
                    call SetUnitX(u, x + i * 37)
                    call SetUnitY(u, y + j * 37)
                else
                    call SetUnitPosition(u, x + i * 37, y + j * 37)
                endif
                call Log(s, At(u))
                set j = j + 1
            endloop
            set i = i + 1
        endloop
    endfunction

    private function Put takes integer s returns nothing
        call Clear()
        if s == 0 then
            call T(0, 0)
            call Grid(s, 0, 0, 33)
        elseif s == 1 then
            call S('hhou', 0, 0)
            call Grid(s, 0, 0, 40)
        elseif s == 2 then
            call S('htow', 0, 0)
            call Grid(s, 0, 0, 70)
        elseif s == 3 then
            call S('hfoo', 0, 0)
            call Grid(s, 0, 0, 20)
        elseif s == 4 then
            call S('hkni', 5, 5)
            call Grid(s, 0, 0, 25)
        elseif s == 5 then
            call Crowd(s, 'hfoo', 30, 0, 0)
        elseif s == 6 then
            call Crowd(s, 'hpea', 40, 7, 7)
        elseif s == 7 then
            call Crowd(s, 'hmtt', 12, 0, 0)
            call Crowd(s, 'hpea', 12, 0, 0)
        elseif s == 8 then
            call Wall(-128, -128, 3, true)
            call Wall(0, -128, 3, true)
            call Wall(128, -128, 3, true)
            call Grid(s, 0, 0, 60)
        elseif s == 9 then
            call T(0, 0)
            set u = CreateUnit(Player(0), 'hfoo', 500, 0, 0)
            call Moves(s, 0, 0, false)
        elseif s == 10 then
            call T(0, 0)
            set u = CreateUnit(Player(0), 'hfoo', 500, 0, 0)
            call Moves(s, 0, 0, true)
        elseif s == 11 then
            // (By the cliffs.)
            call Grid(s, 1024, 1060, 60)
        elseif s == 12 then
            call S('hgyr', 0, 0)
            call S('hgyr', 0, 0)
            call Log(s, At(stand[0]) + " " + At(stand[1]))
            call Grid(s, 0, 0, 20)
        elseif s == 13 then
            // (What's put on units, trees: they stay.)
            set u = CreateUnit(Player(0), 'hfoo', 0, 0, 0)
            call T(0, 0)
            call Log(s, At(u))
            call S('hhou', 320, 0)
            set other = CreateUnit(Player(0), 'hfoo', 320, 160, 0)
            call S('hhou', 320, 160)
            call Log(s, At(other) + " " + At(stand[1]))
        endif
    endfunction

    private function Goes takes integer id, real x, real y, real to_x, real to_y returns nothing
        set u = CreateUnit(Player(0), id, x, y, bj_RADTODEG * Atan2(to_y - y, to_x - x))
        call IssuePointOrder(u, "move", to_x, to_y)
    endfunction

    private function Walk takes integer s returns nothing
        call Clear()
        set stopped = 0
        if s == 0 then
            call Goes('hfoo', -600, -300, 300, 200)
        elseif s == 1 then
            call T(0, 0)
            call Goes('hfoo', -500, 0, 500, 0)
        elseif s == 2 then
            call T(0, 0)
            call Goes('hpea', -500, 10, 500, 10)
        elseif s == 3 then
            call T(0, 0)
            call Goes('hkni', -500, -10, 500, -10)
        elseif s == 4 then
            call T(0, 0)
            call Goes('hmtt', -500, 20, 400, 20)
        elseif s == 5 then
            call Wall(0, -256, 5, true)
            call Goes('hfoo', -500, 0, 500, 0)
        elseif s == 6 then
            call Wall(0, -256, 5, true)
            call Goes('hfoo', -400, 300, 400, -300)
        elseif s >= 7 and s <= 10 then
            // (A gap of 64.)
            call Wall(0, -608, 5, true)
            call Wall(0, 96, 5, true)
            call Goes(kinds[s - 7], -400, 0, 400, 0)
        elseif s >= 11 and s <= 13 then
            // (A gap of 128.)
            call Wall(0, -640, 5, true)
            call Wall(0, 128, 5, true)
            call Goes(kinds[s - 10], -400, 200, 400, -200)
        elseif s == 14 then
            // (A pocket.)
            call Wall(0, -256, 5, true)
            call Wall(-384, 256, 3, false)
            call Wall(-384, -256, 3, false)
            call Goes('hfoo', -200, 0, 500, 0)
        elseif s == 15 then
            call S('htow', 0, 0)
            call Goes('hfoo', -600, 0, 600, 0)
        elseif s == 16 then
            call S('hhou', 0, 0)
            call Goes('hfoo', -400, 20, 400, 20)
        elseif s == 17 then
            // (No way in.)
            call Wall(-256, -256, 5, true)
            call Wall(256, -256, 5, true)
            call Wall(-128, -256, 3, false)
            call Wall(-128, 256, 3, false)
            call Goes('hfoo', -700, 0, 0, 0)
        elseif s == 18 then
            call T(0, 0)
            call Goes('hfoo', -500, 0, 0, 0)
        elseif s == 19 then
            call S('htow', 0, 0)
            call Goes('hfoo', -600, 100, 0, 0)
        elseif s == 20 then
            call S('htow', 0, 0)
            call Goes('hfoo', -600, 100, -600, 101)
            call IssueTargetOrder(u, "move", stand[0])
        elseif s == 21 then
            call S('hfoo', 0, -60)
            call S('hfoo', 0, 0)
            call S('hfoo', 0, 60)
            call Goes('hfoo', -400, 0, 400, 0)
        elseif s == 22 then
            call S('hfoo', 0, 0)
            call Goes('hfoo', -400, 0, 400, 0)
        elseif s == 23 then
            call S('hfoo', 0, 0)
            call Goes('hfoo', -400, 0, 0, 0)
        elseif s == 24 then
            call Wall(0, -256, 5, true)
            set other = CreateUnit(Player(1), 'hhou', 256, 0, 0)
            call Goes('hfoo', -300, 0, -300, 1)
            call IssueTargetOrder(u, "attack", other)
        elseif s == 25 then
            call Wood(-512, -512, 16, 26)
            call Goes('hfoo', -700, -700, 700, 700)
        elseif s == 26 then
            set seed = 7
            call Wood(-512, -512, 16, 26)
            call Goes('hkni', -700, 600, 700, -500)
        elseif s == 27 then
            set seed = 11
            call Wood(-512, -512, 16, 34)
            call Goes('hfoo', -700, 0, 700, 0)
        elseif s == 28 then
            set seed = 11
            call Wood(-512, -512, 16, 34)
            call Goes('hmtt', -700, 100, 600, 0)
        elseif s == 29 then
            // (The cliffs.)
            call Goes('hfoo', 900, 600, 1200, 1100)
        elseif s == 30 then
            call Goes('hfoo', 500, 1000, 1500, 700)
        elseif s == 31 then
            // (One made in its way as it goes.)
            call Goes('hfoo', -500, 0, 500, 0)
        elseif s == 32 then
            call T(0, 0)
            call Goes('hgyr', -500, 0, 500, 0)
        elseif s == 33 then
            // (Another, going.)
            call Wall(0, -256, 5, true)
            set other = CreateUnit(Player(0), 'hfoo', 200, 0, 0)
            call IssuePointOrder(other, "move", 700, 300)
            call Goes('hfoo', -300, 0, -300, 1)
            call IssueTargetOrder(u, "move", other)
        elseif s == 34 then
            // (Towards each other.)
            call Goes('hfoo', -400, 0, 400, 0)
            set other = u
            call Goes('hfoo', 400, 0, -400, 0)
        elseif s == 35 then
            // (Where it stands taken by a tree: out of it.)
            set u = CreateUnit(Player(0), 'hfoo', 0, 0, 0)
            call T(0, 0)
            call IssuePointOrder(u, "move", 400, 0)
        elseif s == 36 then
            call T(0, 0)
            call Goes('hfoo', -500, 0, 64, 0)
        elseif s == 37 then
            call T(0, 0)
            call Goes('hfoo', -500, 0, 160, 0)
        elseif s == 38 then
            call Goes('hfoo', -500, 0, -240, 0)
        elseif s == 39 then
            call Goes('hmpr', -500, 0, 300, 7)
        endif
    endfunction

    private function Walked takes integer s, integer t returns nothing
        if s == 31 and t == 8 then
            call T(0, 0)
        endif
        if u != null and stopped < 3 then
            call Log(PUTS + s, R2SW(GetUnitX(u), 0, 1) + "," + R2SW(GetUnitY(u), 0, 1))
            if GetUnitCurrentOrder(u) == 0 then
                set stopped = stopped + 1
            endif
        endif
    endfunction

    private function Look takes nothing returns nothing
        local integer s
        set tick = tick + 1
        if tick == 1 then
            call BlzFrameSetText(step, "ways-1")
        endif
        if tick <= PUTS then
            call Put(tick - 1)
            return
        endif
        set s = tick - PUTS - 1
        if s == WALKS * LONG + 5 then
            call BlzFrameSetText(step, "end")
        endif
        if s < WALKS * LONG then
            if ModuloInteger(s, LONG) == 0 then
                call Walk(s / LONG)
            endif
            call Walked(s / LONG, ModuloInteger(s, LONG))
        endif
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        set kinds[0] = 'hpea'
        set kinds[1] = 'hfoo'
        set kinds[2] = 'hkni'
        set kinds[3] = 'hmtt'
        set kinds[4] = 'hgyr'
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        loop
            exitwhen i == PUTS + WALKS
            set logs[i] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(i + 1), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(logs[i], FRAMEPOINT_TOPLEFT, 0.06, 0.55 - 0.011 * i)
            call BlzFrameSetScale(logs[i], 0.5)
            call BlzFrameSetEnable(logs[i], false)
            set said[i] = I2S(i) + ":"
            call BlzFrameSetText(logs[i], said[i])
            set i = i + 1
        endloop
        call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, false)
        call TimerStart(CreateTimer(), 0.1, true, function Look)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
