// What's in the way of sight: trees, gates, creeps' buildings, cliffs; the
// map's edge; the natives of destructables. For wc3-rs's Console
// (editor/src/console.test.rs: CODE_TREES_TREES). Taken by
// tests/maps/steps.sh <game> <out> code-trees. A line a scene, each a second:
// its cells seen, by rows from the south, a bit a cell from the west.

library CodeTrees initializer Start

    globals
        private constant integer SCENES = 60
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer tick = 0
        private unit u = null
        private unit other = null
        private player mine = null
        private destructable array d
        private integer trees = 0
        private integer seed = 7
        private integer found = 0
        private fogmodifier fog = null
        private string out = ""
    endglobals

    private function Log takes integer s, string what returns nothing
        set said[s] = said[s] + " (" + what + ")"
        call BlzFrameSetText(logs[s], said[s])
    endfunction

    private function Shape takes integer s, string what, player p returns nothing
        local integer j = -16
        local integer i
        local integer bit
        local integer row
        local string text = what
        loop
            exitwhen j > 15
            set i = -16
            set bit = 1
            set row = 0
            loop
                exitwhen i > 15
                if IsVisibleToPlayer(i * 128 + 64, j * 128 + 64, p) then
                    set row = row + bit
                endif
                set bit = bit * 2
                set i = i + 1
            endloop
            set text = text + " " + I2S(row)
            set j = j + 1
        endloop
        call Log(s, text)
    endfunction

    private function T takes real x, real y returns nothing
        set d[trees] = CreateDestructable('LTlt', x, y, 270, 1, 0)
        set trees = trees + 1
    endfunction

    private function Wall takes real x, real y returns nothing
        local integer i = -2
        loop
            exitwhen i > 2
            call T(x, y + 128 * i)
            set i = i + 1
        endloop
    endfunction

    private function Wood takes real x, real y, integer n returns nothing
        local integer i = 0
        loop
            exitwhen i == n
            set seed = ModuloInteger(seed * 1103 + 12345, 65536)
            call T(x + ModuloInteger(seed / 16, 20) * 64, y + ModuloInteger(seed / 512, 20) * 64)
            set i = i + 1
        endloop
    endfunction

    private function Each takes integer what returns nothing
        local integer i = 0
        loop
            exitwhen i == trees
            if what == 0 then
                call RemoveDestructable(d[i])
                set d[i] = null
            elseif what == 1 then
                call KillDestructable(d[i])
            elseif what == 2 then
                call SetDestructableOccluderHeight(d[i], 0)
            elseif what == 3 then
                call ShowDestructable(d[i], false)
            elseif what == 4 then
                call DestructableRestoreLife(d[i], 50, false)
            elseif what == 5 then
                call SetDestructableOccluderHeight(d[i], 1)
            endif
            set i = i + 1
        endloop
    endfunction

    private function See takes integer id, real x, real y returns nothing
        set u = CreateUnit(mine, id, x, y, 0)
        call UnitAddAbility(u, 'Avul')
    endfunction

    private function Clear takes nothing returns nothing
        call RemoveUnit(u)
        if other != null then
            call RemoveUnit(other)
            set other = null
        endif
        call Each(0)
        set trees = 0
        set mine = Player(0)
    endfunction

    private function Told takes destructable t returns string
        return R2SW(GetDestructableLife(t), 0, 1) + "/" + R2SW(GetDestructableMaxLife(t), 0, 1) + " at " + R2SW(GetDestructableX(t), 0, 1) + "," + R2SW(GetDestructableY(t), 0, 1) + " occ " + R2SW(GetDestructableOccluderHeight(t), 0, 1) + " id " + I2S(GetDestructableTypeId(t)) + " " + GetDestructableName(t)
    endfunction

    private function Found takes nothing returns nothing
        set out = out + " " + I2S(R2I(GetDestructableX(GetEnumDestructable()))) + ":" + I2S(R2I(GetDestructableY(GetEnumDestructable()))) + ":" + I2S(R2I(GetDestructableLife(GetEnumDestructable())))
    endfunction

    private function Alive takes nothing returns boolean
        return GetDestructableLife(GetFilterDestructable()) > 0
    endfunction

    private function Died takes nothing returns nothing
        call Log(33, "died " + R2SW(GetDestructableLife(GetTriggerDestructable()), 0, 1) + " " + I2S(GetHandleId(GetTriggerEventId())))
    endfunction

    private function Levels takes integer s returns nothing
        local integer i
        local integer j = 24
        local string row
        loop
            exitwhen j > 46
            set i = 20
            set row = I2S(j) + ":"
            loop
                exitwhen i > 50
                set row = row + I2S(GetTerrainCliffLevel(i * 32 + 16, j * 32 + 16))
                set i = i + 1
            endloop
            call Log(s, row)
            set j = j + 1
        endloop
    endfunction

    private function Natives takes nothing returns nothing
        local trigger t = CreateTrigger()
        call T(330, 70)
        call Log(33, Told(d[0]))
        call TriggerRegisterDeathEvent(t, d[0])
        call TriggerAddAction(t, function Died)
        call SetDestructableLife(d[0], 20)
        call Log(33, Told(d[0]))
        call SetDestructableMaxLife(d[0], 200)
        call Log(33, Told(d[0]))
        call SetDestructableLife(d[0], 500)
        call Log(33, Told(d[0]))
        call SetDestructableOccluderHeight(d[0], 77)
        call Log(33, Told(d[0]))
        call KillDestructable(d[0])
        call Log(33, Told(d[0]))
        call SetDestructableLife(d[0], 30)
        call Log(33, Told(d[0]))
        call DestructableRestoreLife(d[0], 40, false)
        call Log(33, Told(d[0]))
        call SetDestructableLife(d[0], 0)
        call Log(33, Told(d[0]))
        call RemoveDestructable(d[0])
        call Log(33, Told(d[0]))
        set d[0] = CreateDeadDestructable('LTlt', 340, 80, 270, 1, 0)
        call Log(33, Told(d[0]))
        call DestructableRestoreLife(d[0], 500, false)
        call Log(33, Told(d[0]))
        set d[1] = CreateDestructable('LTg1', 600, 80, 270, 1, 0)
        call Log(33, Told(d[1]))
        set trees = 2
    endfunction

    // Where one's put: at x, its type, turned.
    private function Snap takes integer id, real angle returns nothing
        local integer i = 0
        local string text = I2S(id) + " " + R2SW(angle, 0, 0)
        loop
            exitwhen i == 18
            set d[0] = CreateDestructable(id, -144 + 16 * i, 515 + 16 * i, angle, 1, 0)
            set text = text + " " + I2S(R2I(GetDestructableX(d[0]))) + ":" + I2S(R2I(GetDestructableY(d[0])))
            call RemoveDestructable(d[0])
            set i = i + 1
        endloop
        call Log(48, text)
    endfunction

    // One to walk on; trees round it by how high they are.
    private function Bridge takes integer id, real x, real y, boolean wood returns nothing
        set d[0] = CreateDestructable(id, x, y, 0, 1, 0)
        set trees = 1
        if wood then
            call T(x + 450, y)
            call SetDestructableOccluderHeight(d[1], 129)
            call T(x, y + 450)
            call SetDestructableOccluderHeight(d[2], 257)
            call T(x - 450, y)
            call SetDestructableOccluderHeight(d[3], 385)
            call T(x, y - 450)
            call SetDestructableOccluderHeight(d[4], 128)
        endif
    endfunction

    private function Scene takes integer s returns nothing
        call Clear()
        if s == 0 then
            call See('hfoo', 64, 64)
        elseif s == 1 then
            call T(320, 64)
            call See('hfoo', 64, 64)
        elseif s == 2 then
            call T(256, 128)
            call See('hfoo', 64, 64)
        elseif s == 3 then
            call T(192, 64)
            call See('hfoo', 64, 64)
        elseif s == 4 then
            call T(320, 192)
            call See('hfoo', 64, 64)
        elseif s == 5 then
            call T(448, 320)
            call See('hfoo', 64, 64)
        elseif s == 6 then
            call T(320, 320)
            call See('hfoo', 64, 64)
        elseif s == 7 then
            call Wall(448, 64)
            call See('hfoo', 64, 64)
        elseif s == 8 then
            call Wall(448, 64)
            call See('hgry', 64, 64)
        elseif s == 9 then
            call Wall(448, 64)
            call See('hhou', 64, 64)
        elseif s == 10 then
            call Wall(448, 64)
            call Each(1)
            call See('hfoo', 64, 64)
        elseif s == 11 then
            call Wall(448, 64)
            call Each(0)
            call See('hfoo', 64, 64)
        elseif s == 12 then
            call Wall(448, 64)
            call Each(2)
            call See('hfoo', 64, 64)
        elseif s == 13 then
            call Wall(448, 64)
            call Each(5)
            call See('hfoo', 64, 64)
        elseif s == 14 then
            call Wall(448, 64)
            call Each(3)
            call See('hfoo', 64, 64)
        elseif s == 15 then
            set d[0] = CreateDeadDestructable('LTlt', 320, 64, 270, 1, 0)
            set trees = 1
            call See('hfoo', 64, 64)
        elseif s == 16 then
            call Wall(448, 64)
            call Each(1)
            call Each(4)
            call See('hfoo', 64, 64)
        elseif s == 17 then
            call T(290, 64)
            call T(350, 64)
            call RemoveDestructable(d[0])
            call See('hfoo', 64, 64)
        elseif s == 18 then
            call T(64, 64)
            call See('hfoo', 64, 64)
        elseif s == 19 then
            call Wall(704, 1088)
            call See('hfoo', 1088, 1100)
        elseif s == 20 then
            call Wall(1088, 1088)
            call See('hfoo', 500, 1100)
        elseif s == 21 then
            set d[0] = CreateDestructable('LTg1', 320, 64, 270, 1, 0)
            set trees = 1
            call See('hfoo', 64, 64)
        elseif s == 22 then
            set other = CreateUnit(Player(15), 'nten', 320, 64, 270)
            call See('hfoo', 64, 64)
        elseif s == 23 then
            set other = CreateUnit(Player(15), 'nten', 320, 64, 270)
            call KillUnit(other)
            call See('hfoo', 64, 64)
        elseif s == 24 then
            call See('hfoo', -2000, -2000)
        elseif s == 25 then
            call See('hfoo', 1980, 0)
        elseif s == 26 then
            call See('hfoo', 0, 1980)
        elseif s == 27 then
            call T(-1600, 64)
            call See('hfoo', -1856, 64)
        elseif s == 28 then
            set mine = Player(15)
            call See('hfoo', 64, 64)
        elseif s == 29 then
            call See('hfoo', -1216, 1088)
        elseif s == 30 then
            call See('hpea', 64, 64)
        elseif s == 31 then
            call See('hwtw', 64, 64)
        elseif s == 32 then
            call T(320, 64)
            call See('hfoo', 64, 64)
        elseif s == 33 then
            call Natives()
            call See('hfoo', 64, 64)
        elseif s == 34 then
            call T(512, 64)
            call T(320, 64)
            call T(320, -300)
            call T(640, 64)
            call KillDestructable(d[0])
            set out = "all"
            call EnumDestructablesInRect(GetWorldBounds(), null, function Found)
            set out = out + " rect"
            call EnumDestructablesInRect(Rect(300, 0, 520, 100), null, function Found)
            set out = out + " alive"
            call EnumDestructablesInRect(GetWorldBounds(), Condition(function Alive), function Found)
            call Log(34, out)
            call See('hfoo', 64, 64)
        elseif s >= 35 and s <= 39 then
            if s == 35 then
                set fog = CreateFogModifierRadius(Player(0), FOG_OF_WAR_VISIBLE, 64, 64, 500, false, false)
            elseif s == 36 then
                set fog = CreateFogModifierRadius(Player(0), FOG_OF_WAR_VISIBLE, 100, 30, 700, false, false)
            elseif s == 37 then
                set fog = CreateFogModifierRadius(Player(0), FOG_OF_WAR_VISIBLE, -100, -30, 260, false, false)
            elseif s == 38 then
                set fog = CreateFogModifierRadius(Player(0), FOG_OF_WAR_VISIBLE, -10, 10, 200, false, false)
            else
                set fog = CreateFogModifierRadius(Player(0), FOG_OF_WAR_VISIBLE, 0, 0, 1000, false, false)
            endif
            call FogModifierStart(fog)
        elseif s == 40 then
            call Levels(40)
            call See('hfoo', 1088, 900)
        elseif s >= 41 and s <= 45 then
            call Wood(-600, -600, 30)
            call See('hfoo', -64 + 128 * (s - 43), 64)
        elseif s == 46 then
            call Wood(400, 500, 25)
            call See('hfoo', 1088, 1100)
        elseif s == 47 then
            call Wood(400, 500, 25)
            call See('hfoo', 800, 700)
        elseif s == 48 then
            call Snap('LTlt', 270)
            call Snap('YTlb', 270)
            call Snap('LTg1', 270)
            call Snap('LTg1', 0)
            call Snap('LTg2', 270)
            call Snap('OTds', 270)
            call Snap('ATtc', 270)
            call Snap('ITcr', 270)
            set trees = 0
            call See('hfoo', 64, 64)
        elseif s == 49 then
            call T(320, 64)
            call T(320, 64)
            call KillDestructable(d[0])
            call SetDestructableOccluderHeight(d[1], 300)
            call See('hfoo', 64, 64)
        elseif s == 50 then
            call Bridge('YT00', -500, -500, false)
            call See('hfoo', -960, -500)
        elseif s == 51 then
            call Bridge('YT00', -500, -500, false)
            call See('hfoo', -448, -448)
        elseif s == 52 then
            call Bridge('YT00', -500, -500, true)
            call See('hfoo', -448, -448)
        elseif s == 53 then
            // (Removed: what's left of it.)
            call See('hfoo', -960, -500)
        elseif s == 54 then
            call Bridge('ZTr0', -500, 600, true)
            call See('hfoo', -448, 576)
        elseif s == 55 then
            call See('hfoo', -960, 576)
        elseif s == 56 then
            call Bridge('LT04', 500, -1000, true)
            call See('hfoo', 512, -1000)
        elseif s == 57 then
            call Bridge('ITib', 500, -1000, true)
            call See('hfoo', 512, -1000)
        elseif s == 58 then
            call Bridge('ZTr1', 500, -1000, true)
            call See('hfoo', 512, -1000)
        elseif s == 59 then
            call Bridge('LTt0', -1200, -1200, true)
            call See('hfoo', -1216, -1216)
        endif
    endfunction

    private function Seen takes integer s returns nothing
        call Shape(s, "seen", mine)
        call Log(s, "at " + I2S(R2I(GetUnitX(u))) + " " + I2S(R2I(GetUnitY(u))))
        if s >= 35 and s <= 39 then
            call DestroyFogModifier(fog)
        endif
    endfunction

    private function Look takes nothing returns nothing
        local integer s = tick / 10
        set tick = tick + 1
        if tick == 1 then
            call BlzFrameSetText(step, "trees-1")
        elseif tick == SCENES * 10 + 5 then
            call BlzFrameSetText(step, "end")
        endif
        if s < SCENES then
            if ModuloInteger(tick, 10) == 1 then
                call Scene(s)
            elseif ModuloInteger(tick, 10) == 9 then
                call Seen(s)
            elseif s == 32 and ModuloInteger(tick, 10) == 5 then
                call KillDestructable(d[0])
            endif
        endif
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        set mine = Player(0)
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        loop
            exitwhen i == SCENES
            set logs[i] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(i + 1), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(logs[i], FRAMEPOINT_TOPLEFT, 0.06, 0.55 - 0.011 * i)
            call BlzFrameSetScale(logs[i], 0.5)
            call BlzFrameSetEnable(logs[i], false)
            set said[i] = I2S(i) + ":"
            call BlzFrameSetText(logs[i], said[i])
            set i = i + 1
        endloop
        call FogEnable(true)
        call FogMaskEnable(true)
        call SetFloatGameState(GAME_STATE_TIME_OF_DAY, 12)
        call SuspendTimeOfDay(true)
        call TimerStart(CreateTimer(), 0.1, true, function Look)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
