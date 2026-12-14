// A group told to go: its formation, its ranks, its pace, the groups it
// falls into, who of it isn't told. For wc3-rs's Console
// (editor/src/console.test.rs: CODE_FORMATION_TREES). Taken by
// tests/maps/steps.sh <game> <out> code-formation. A line a unit a scene:
// where it is each tenth of a second ("!" once its order's over).

library CodeFormation initializer Start

    globals
        private constant integer SCENES = 22
        private constant integer LONG = 80
        private constant integer MOST = 14
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer tick = 0
        private unit array u
        private integer n = 0
        private integer gone = 0
        private real array px
        private real array py
        private unit array order
        private unit array at
        private integer many = 0
        private destructable array d
        private integer trees = 0
        private integer array over
        private group all = CreateGroup()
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
            // (Not removed: their numbers would go to later ones.)
            call IssueImmediateOrder(u[i], "stop")
            call SetUnitPosition(u[i], -1500 + 100 * ModuloInteger(gone, 30), -1500 + 100 * (gone / 30))
            set gone = gone + 1
            set u[i] = null
            set i = i + 1
        endloop
        set n = 0
        call GroupClear(all)
    endfunction

    // One made. (Aside of the cells' edges: there how the game rounds tells
    // which it's in.)
    private function G takes integer p, integer id, real x, real y returns nothing
        set u[n] = CreateUnit(Player(p), id, -1500 + 100 * n, 1500, 0)
        set px[n] = x + 7
        set py[n] = y + 7
        set over[n] = 0
        call GroupAddUnit(all, u[n])
        set n = n + 1
    endfunction

    private function Next takes nothing returns nothing
        set order[many] = GetEnumUnit()
        set many = many + 1
    endfunction

    // Put in their places, those of a type in the order the group has them
    // (by the game's numbers, which aren't always as they were made).
    private function Settle takes nothing returns nothing
        local integer i = 0
        local integer k
        set many = 0
        call ForGroup(all, function Next)
        loop
            exitwhen i == n
            set k = 0
            loop
                exitwhen order[k] != null and GetUnitTypeId(order[k]) == GetUnitTypeId(u[i])
                set k = k + 1
            endloop
            set at[i] = order[k]
            set order[k] = null
            set i = i + 1
        endloop
        set i = 0
        loop
            exitwhen i == n
            set u[i] = at[i]
            call SetUnitPosition(u[i], px[i], py[i])
            set i = i + 1
        endloop
    endfunction

    // So many, in rows of three.
    private function Many takes integer id, integer k, real x, real y returns nothing
        local integer i = 0
        loop
            exitwhen i == k
            call G(0, id, x - 90 * (i / 3), y + 80 * ModuloInteger(i, 3))
            set i = i + 1
        endloop
    endfunction

    private function Scene takes integer s returns nothing
        local integer i = 0
        call Clear()
        if s == 0 then
            call Many('hfoo', 4, -400, 0)
            call Settle()
            call GroupPointOrder(all, "move", 407, 7)
        elseif s == 1 then
            // (Aslant.)
            call Many('hfoo', 6, -400, -300)
            call Settle()
            call GroupPointOrder(all, "move", 307, 307)
        elseif s == 2 then
            // (Two ranks; those behind are told to be ahead.)
            call Many('hrif', 3, -300, 0)
            call Many('hfoo', 3, -450, 0)
            call Settle()
            call GroupPointOrder(all, "move", 407, 87)
        elseif s == 3 then
            // (A quicker one.)
            call Many('hfoo', 2, -400, 0)
            call Many('hkni', 2, -500, 0)
            call Settle()
            call GroupPointOrder(all, "move", 407, 7)
        elseif s == 4 then
            call Many('hfoo', 12, -300, 0)
            call Settle()
            call GroupPointOrder(all, "move", 407, 87)
        elseif s == 5 then
            // (Two too many.)
            call Many('hfoo', 14, -300, 0)
            call Settle()
            call GroupPointOrder(all, "move", 407, 87)
        elseif s == 6 then
            // (Far from each other: two of them; a near one between.)
            call Many('hfoo', 2, -1200, 0)
            call Many('hfoo', 2, 300, 0)
            call Settle()
            call GroupPointOrder(all, "move", 7, 507)
        elseif s == 7 then
            // (Just near enough? A chain.)
            call G(0, 'hfoo', -800, 0)
            call G(0, 'hfoo', 350, 0)
            call G(0, 'hfoo', 350, 1200)
            call Settle()
            call GroupPointOrder(all, "move", 7, 507)
        elseif s == 8 then
            // (One who flies.)
            call Many('hfoo', 3, -400, 0)
            call G(0, 'hgyr', -500, 80)
            call Settle()
            call GroupPointOrder(all, "move", 407, 87)
        elseif s == 9 then
            // (Big ones.)
            call Many('hfoo', 2, -400, 0)
            call Many('hmtt', 2, -600, 0)
            call Settle()
            call GroupPointOrder(all, "move", 407, 87)
        elseif s == 20 then
            // (Round a wall.)
            call Wall(0, -500, 8, true)
            call Many('hfoo', 4, -400, 0)
            call Settle()
            call GroupPointOrder(all, "move", 407, 7)
        elseif s == 21 then
            // (A gap of 128.)
            call Wall(0, -640, 5, true)
            call Wall(0, 128, 5, true)
            call Many('hfoo', 6, -500, -80)
            call Settle()
            call GroupPointOrder(all, "move", 407, 7)
        elseif s == 12 then
            // (Each told by itself.)
            call Many('hfoo', 4, -400, 0)
            call Settle()
            set i = 0
            loop
                exitwhen i == n
                call IssuePointOrder(u[i], "move", 407, 7)
                set i = i + 1
            endloop
        elseif s == 13 then
            call Many('hfoo', 4, -400, 0)
            call Settle()
            call GroupPointOrder(all, "attack", 407, 7)
        elseif s == 14 then
            // (Three ranks.)
            call G(0, 'Hamg', -300, 0)
            call Many('hmpr', 2, -400, 0)
            call Many('hrif', 2, -500, 0)
            call Many('hfoo', 2, -600, 0)
            call Settle()
            call GroupPointOrder(all, "attack", 407, 87)
        elseif s == 15 then
            // (Near.)
            call Many('hfoo', 4, -60, 0)
            call Settle()
            call GroupPointOrder(all, "move", 47, 47)
        elseif s == 16 then
            call Many('hfoo', 4, -400, 0)
            call Settle()
            call GroupPointOrder(all, "patrol", 107, 7)
        elseif s == 17 then
            // (To one.)
            call Many('hfoo', 4, -400, 0)
            call Settle()
            call GroupRemoveUnit(all, u[3])
            call SetUnitPosition(u[3], 307, 7)
            call GroupTargetOrder(all, "move", u[3])
        elseif s == 18 then
            // (Another order on the way: Look.)
            call Many('hfoo', 4, -400, 0)
            call Settle()
            call GroupPointOrder(all, "move", 407, 7)
        elseif s == 19 then
            // (One of them told aside on the way: Look.)
            call Many('hfoo', 4, -400, 0)
            call Settle()
            call GroupPointOrder(all, "move", 407, 7)
        elseif s == 10 then
            // (Far: past the first of its way's points.)
            call Many('hfoo', 3, -900, 0)
            call Many('hrif', 3, -1100, 0)
            call Settle()
            call GroupPointOrder(all, "move", 1007, 7)
        elseif s == 11 then
            call Many('hfoo', 5, -400, 0)
            call Settle()
            call GroupPointOrder(all, "smart", 407, 7)
        endif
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
            call BlzFrameSetText(step, "formation-1")
        endif
        if s == SCENES * LONG + 5 then
            call BlzFrameSetText(step, "end")
        endif
        if s < SCENES * LONG then
            if ModuloInteger(s, LONG) == 0 then
                call Scene(s / LONG)
            endif
            if s == 18 * LONG + 15 then
                call GroupPointOrder(all, "move", 7, 407)
            elseif s == 19 * LONG + 10 then
                call IssuePointOrder(u[1], "move", -393, 507)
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
