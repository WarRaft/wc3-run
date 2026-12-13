// Regions' events, and a unit's range: when each is told, of whom, what it
// says, for wc3-rs's Console (editor/src/console.test.rs:
// CODE_REGIONS_TREES). Taken by tests/maps/steps.sh <game> <out>
// code-regions. A line a case: what's told in a native is before its "|".

library CodeRegions initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer lines = 0
        private real y = 0.55
        private timer clock = CreateTimer()
        private integer at = 0
        private region a = null
        private region b = null
        private region wide = null
        private region c = null
        private trigger array told
        private unit foot = null
        private unit other = null
        private unit hero = null
        private unit made = null
        private trigger watch = null
        private unit array ring
        private boolean jumps = false
        private boolean asks = false
        private boolean kills = false
    endglobals

    private function Line takes string s returns nothing
        set lines = lines + 1
        set logs[lines] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[lines], FRAMEPOINT_TOPLEFT, 0.06, y)
        call BlzFrameSetScale(logs[lines], 0.6)
        call BlzFrameSetEnable(logs[lines], false)
        set said[lines] = s
        call BlzFrameSetText(logs[lines], s)
        call TimerStart(clock, 1000, false, null)
        set y = y - 0.011
    endfunction

    private function Log takes string s returns nothing
        set said[lines] = said[lines] + " " + s
        call BlzFrameSetText(logs[lines], said[lines])
    endfunction

    private function Is takes boolean b returns string
        if b then
            return "1"
        endif
        return "0"
    endfunction

    private function U takes unit u returns string
        if u == null then
            return "-"
        elseif u == foot then
            return "foot"
        elseif u == other then
            return "other"
        elseif u == hero then
            return "hero"
        elseif u == made then
            return "made"
        endif
        return "?"
    endfunction

    private function G takes region r returns string
        if r == null then
            return "-"
        elseif r == a then
            return "A"
        elseif r == b then
            return "B"
        elseif r == wide then
            return "W"
        elseif r == c then
            return "C"
        endif
        return "?"
    endfunction

    private function Told takes nothing returns nothing
        local integer i = 0
        local integer e = GetHandleId(GetTriggerEventId())
        local string s
        loop
            exitwhen i == 8 or told[i] == GetTriggeringTrigger()
            set i = i + 1
        endloop
        set s = "(" + I2S(i) + " e" + I2S(e) + " " + U(GetTriggerUnit()) + " in" + U(GetEnteringUnit()) + " out" + U(GetLeavingUnit()) + " " + G(GetTriggeringRegion())
        if GetTriggerPlayer() == null then
            set s = s + " p-"
        else
            set s = s + " p" + I2S(GetPlayerId(GetTriggerPlayer()))
        endif
        set s = s + " " + Is(IsUnitInRegion(a, GetTriggerUnit())) + Is(IsUnitInRegion(b, GetTriggerUnit())) + Is(IsUnitInRegion(wide, GetTriggerUnit())) + Is(IsUnitInRegion(GetTriggeringRegion(), GetTriggerUnit()))
        set s = s + " " + R2SW(GetUnitX(GetTriggerUnit()), 0, 1) + "," + R2SW(GetUnitY(GetTriggerUnit()), 0, 1) + " t" + R2SW(TimerGetElapsed(clock), 0, 2) + ")"
        call Log(s)
        if jumps and GetTriggeringRegion() == a and e == 5 then
            set jumps = false
            call Log("[")
            call SetUnitPosition(GetTriggerUnit(), 1470, 1100)
            call Log("]")
        endif
        if kills and e == 5 then
            set kills = false
            call Log("[")
            call RemoveUnit(GetTriggerUnit())
            call Log("]")
        endif
    endfunction

    private function Asked takes nothing returns boolean
        if asks then
            call Log("{" + U(GetFilterUnit()) + " " + U(GetTriggerUnit()) + " " + U(GetEnteringUnit()) + " " + G(GetTriggeringRegion()) + "}")
        endif
        return GetUnitTypeId(GetFilterUnit()) != 'Hpal'
    endfunction

    private function Ordered takes nothing returns nothing
        if asks then
            call Log("<" + U(GetTriggerUnit()) + " " + I2S(GetIssuedOrderId()) + ">")
        endif
    endfunction

    private function Put takes unit u, real x, real yy returns nothing
        call SetUnitPosition(u, x, yy)
        call Log("|")
    endfunction

    private function Came takes nothing returns nothing
        local unit u = GetTriggerUnit()
        local real x = GetUnitX(u) - GetUnitX(other)
        local real yy = GetUnitY(u) - GetUnitY(other)
        call Log("(" + I2S(GetUnitUserData(u)) + " " + R2SW(SquareRoot(x * x + yy * yy), 0, 1) + " t" + R2SW(TimerGetElapsed(clock), 0, 2) + ")")
    endfunction

    private function Near takes nothing returns boolean
        if asks then
            call Log("{" + I2S(GetUnitUserData(GetFilterUnit())) + " " + U(GetTriggerUnit()) + " t" + R2SW(TimerGetElapsed(clock), 0, 2) + "}")
        endif
        return true
    endfunction

    private function Watch takes real range returns nothing
        if watch != null then
            call DestroyTrigger(watch)
        endif
        set watch = CreateTrigger()
        call TriggerAddAction(watch, function Came)
        call TriggerRegisterUnitInRange(watch, other, range, Condition(function Near))
    endfunction

    // Nine of a type round it, 185 to 265 away by tens.
    private function Ring takes integer id returns nothing
        local integer i = 0
        local real d
        loop
            exitwhen i == 9
            set d = 185 + i * 10
            set ring[i] = CreateUnit(Player(0), id, 1400, 1300, 0)
            call SetUnitX(ring[i], 1400 + d * Cos(i * 0.69))
            call SetUnitY(ring[i], 1600 + d * Sin(i * 0.69))
            call SetUnitUserData(ring[i], 185 + i * 10)
            set i = i + 1
        endloop
    endfunction

    private function Away takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i == 9
            call RemoveUnit(ring[i])
            set i = i + 1
        endloop
    endfunction

    private function Next takes nothing returns nothing
        set at = at + 1
        if at == 1 then
            call Line("setx")
            call SetUnitX(foot, 1100)
            call Log("x|")
            call SetUnitY(foot, 1100)
            call Log("y|")
            call SetUnitX(foot, 1120)
            call Log("within|")
            call SetUnitX(foot, 900)
            call Log("out|")
        elseif at == 2 then
            call Line("setposition")
            set asks = true
            call Put(foot, 1100, 1100)
            set asks = false
            call Put(foot, 1470, 1100)
            call Put(foot, 900, 900)
        elseif at == 3 then
            call Line("still")
            call Put(foot, 1100, 1100)
        elseif at == 4 then
            call Line("created")
            set made = CreateUnit(Player(0), 'hpea', 1470, 1100, 0)
            call Log("| " + U(made))
        elseif at == 5 then
            call Line("killed")
            call KillUnit(made)
            call Log("|")
        elseif at == 6 then
            call Line("the dead removed")
            call RemoveUnit(made)
            call Log("|")
        elseif at == 7 then
            call Line("removed")
            set made = CreateUnit(Player(0), 'hpea', 1470, 1100, 0)
            call Log("|")
            call RemoveUnit(made)
            call Log("|")
        elseif at == 8 then
            call Line("a hero")
            call Put(hero, 1470, 1100)
            call KillUnit(hero)
            call Log("killed|")
        elseif at == 9 then
            call Line("revived")
            call ReviveHero(hero, 1470, 1100, false)
            call Log("|")
            call Put(hero, 900, 1300)
        elseif at == 10 then
            call Line("cells")
            call RegionClearRect(a, Rect(1024, 1024, 1152, 1152))
            call Log("cleared|")
            call RegionAddRect(a, Rect(1024, 1024, 1152, 1152))
            call Log("added|")
            call SetUnitX(foot, 1110)
            call Log("moved|")
            call RegionClearRect(a, Rect(1024, 1024, 1152, 1152))
            call SetUnitX(foot, 1112)
            call Log("cleared, moved|")
            call RegionAddRect(a, Rect(1024, 1024, 1152, 1152))
            call SetUnitX(foot, 1150)
            call Log("added, moved|")
        elseif at == 11 then
            call Line("walks")
            call SetUnitX(foot, 900)
            call SetUnitY(foot, 1100)
            call Log("|")
            call SetUnitFacing(foot, 0)
            call IssuePointOrder(foot, "move", 1700, 1100)
        elseif at == 14 then
            call Line("range")
            call SetUnitPosition(foot, 1800, 1500)
            call TriggerRegisterUnitInRange(told[6], other, 200, null)
            call Log("registered|")
            call SetUnitX(foot, 1590)
            call SetUnitY(foot, 1600)
            call Log("near|")
            call SetUnitX(foot, 1580)
            call Log("nearer|")
            call SetUnitX(foot, 1900)
            call SetUnitX(foot, 1520)
            call Log("again|")
        elseif at == 15 then
            call Line("range, two")
            call TriggerRegisterUnitInRange(told[7], other, 200, null)
            call Log("registered within|")
            call SetUnitX(foot, 1500)
            call Log("within|")
        elseif at == 16 then
            call Line("range, it goes")
            call SetUnitX(foot, 2000)
            call SetUnitX(other, 1000)
            call Log("away|")
        elseif at == 17 then
            call SetUnitX(other, 1800)
            call Log("back|")
        elseif at == 18 then
            call Line("range, walks")
            call SetUnitPosition(other, 1400, 1600)
            call SetUnitPosition(foot, 1900, 1600)
            call SetUnitFacing(foot, 180)
            call Log("|")
            call IssuePointOrder(foot, "move", 1500, 1600)
        elseif at == 20 then
            call Line("jumps")
            set jumps = true
            call Put(foot, 1100, 1100)
        elseif at == 21 then
            call Line("removed as it enters")
            set kills = true
            set made = CreateUnit(Player(0), 'hpea', 1100, 1100, 0)
            call Log("| " + U(made) + I2S(GetUnitTypeId(made)))
        elseif at == 22 then
            call Line("off")
            call DisableTrigger(told[0])
            call Put(foot, 1100, 1100)
            call EnableTrigger(told[0])
            call Log("on|")
            call SetUnitX(foot, 1120)
            call Log("within|")
        elseif at == 23 then
            call Line("the region removed")
            call RemoveRegion(a)
            call Log("|")
            call Put(foot, 900, 900)
            call Put(foot, 1100, 1100)
        elseif at == 24 then
            call Line("registered")
            call Put(foot, 600, 1700)
            call RegionAddRect(c, Rect(550, 1650, 650, 1750))
            call TriggerRegisterEnterRegion(told[4], c, null)
            call TriggerRegisterLeaveRegion(told[5], c, null)
            call Log("within|")
            call SetUnitX(foot, 620)
            call Log("moved|")
            call Log(Is(TriggerRegisterEnterRegion(told[4], null, null) == null) + Is(TriggerRegisterEnterRectSimple(told[4], Rect(0, 0, 1, 1)) == null) + Is(TriggerRegisterUnitInRange(told[6], null, 5, null) == null))
            call SetUnitX(foot, 800)
            call Log("out|")
            call TriggerRegisterEnterRegion(told[6], c, null)
            call TriggerRegisterEnterRegion(told[4], c, null)
            call TriggerRegisterEnterRegion(told[7], c, null)
            call SetUnitX(foot, 600)
            call Log("several|")
        elseif at == 25 then
            call RemoveUnit(hero)
            call SetUnitPosition(foot, 1990, 1600)
            call SetUnitPosition(other, 1400, 1600)
            call DestroyTrigger(told[6])
            call DestroyTrigger(told[7])
        elseif at == 26 then
            call Line("a ring of 31")
            call Ring('hfoo')
            call Watch(200)
        elseif at == 27 then
            call Away()
            call Line("a ring of 16")
            call Ring('hsor')
            call Watch(200)
        elseif at == 28 then
            call Away()
            call Line("a ring of 48")
            call Ring('hkni')
            call Watch(200)
        elseif at == 29 then
            call Away()
            call Watch(200)
            call Line("comes")
            call SetUnitUserData(foot, 1)
            set asks = true
        elseif at == 30 then
            call SetUnitX(foot, 1500)
            call Log("near|")
        elseif at == 31 then
            call SetUnitX(foot, 1990)
            call SetUnitX(foot, 1500)
            call Log("away and back|")
        elseif at == 32 then
            call SetUnitX(foot, 1990)
            call Log("away|")
        elseif at == 33 then
            call SetUnitX(foot, 1500)
            call KillUnit(foot)
            call Log("killed there|")
        elseif at == 34 then
            call Line("made there")
            set made = CreateUnit(Player(0), 'hpea', 1400, 1500, 0)
            call SetUnitUserData(made, 2)
            call Log("|")
        elseif at == 35 then
            call RemoveUnit(made)
            set foot = CreateUnit(Player(0), 'hfoo', 1990, 1600, 180)
            call SetUnitUserData(foot, 3)
            set asks = false
            call Line("walks to it")
            call IssuePointOrder(foot, "move", 1500, 1600)
        elseif at == 38 then
            call SetUnitPosition(foot, 1990, 1600)
            call Watch(150)
            call Line("walks to 150")
            call IssuePointOrder(foot, "move", 1480, 1600)
        elseif at == 41 then
            call SetUnitPosition(foot, 1990, 1600)
            call Watch(150)
            call SetUnitFacing(other, 0)
            call Line("it walks")
            call IssuePointOrder(other, "move", 1900, 1600)
        elseif at == 44 then
            call SetUnitPosition(other, 1400, 1600)
            call SetUnitPosition(foot, 1990, 1600)
            call Line("its death")
            call KillUnit(other)
            call SetUnitX(foot, 1500)
        elseif at == 46 then
            call BlzFrameSetText(step, "end")
            call PauseTimer(GetExpiredTimer())
        endif
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        // (Made in globals, RegionAddRect of one crashes 1.26a.)
        set a = CreateRegion()
        set b = CreateRegion()
        set wide = CreateRegion()
        set c = CreateRegion()
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetText(step, "regions-1")
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        loop
            exitwhen i == 8
            set told[i] = CreateTrigger()
            call TriggerAddAction(told[i], function Told)
            set i = i + 1
        endloop
        call RegionAddRect(a, Rect(1024, 1024, 1152, 1152))
        call RegionAddRect(b, Rect(1408, 1024, 1536, 1152))
        call RegionAddRect(wide, Rect(1000, 1000, 1600, 1200))
        call TriggerRegisterLeaveRegion(told[1], b, null)
        call TriggerRegisterEnterRegion(told[0], a, Condition(function Asked))
        call TriggerRegisterLeaveRegion(told[1], a, null)
        call TriggerRegisterEnterRegion(told[2], wide, null)
        call TriggerRegisterEnterRegion(told[0], b, null)
        call TriggerRegisterLeaveRegion(told[3], wide, null)
        set told[8] = CreateTrigger()
        call TriggerAddAction(told[8], function Ordered)
        call TriggerRegisterAnyUnitEventBJ(told[8], EVENT_PLAYER_UNIT_ISSUED_ORDER)
        set foot = CreateUnit(Player(0), 'hfoo', 900, 900, 0)
        set other = CreateUnit(Player(0), 'hfoo', 1400, 1600, 0)
        set hero = CreateUnit(Player(0), 'Hamg', 900, 1300, 0)
        call TimerStart(CreateTimer(), 1.5, true, function Next)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
