// Units attacking: ordered to, by themselves; when they swing, hit, go on;
// whom they choose, how far they chase and come back; missiles, splash,
// immolation. For wc3-rs's Console (editor/src/console.test.rs:
// CODE_FIGHTS_TREES). Taken by tests/maps/steps.sh <game> <out>
// code-fights. A line a scene: what's told with its time since it began.

library CodeFights initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer lines = 0
        private real y = 0.55
        private integer at = 0
        private unit array u
        private timer clock = CreateTimer()
        private timer array looks
        private trigger told = CreateTrigger()
        private integer act = 0
        private integer hits = 0
        private integer stops = 0
        private boolean much = false
    endglobals

    private function Log takes string s returns nothing
        set said[lines] = said[lines] + " " + s
        call BlzFrameSetText(logs[lines], said[lines])
    endfunction

    private function T takes nothing returns string
        return R2SW(TimerGetElapsed(clock), 0, 2)
    endfunction

    private function Name takes unit w returns string
        local integer i = 0
        if w == null then
            return "null"
        endif
        loop
            exitwhen i == 12
            if u[i] == w then
                return "u" + I2S(i)
            endif
            set i = i + 1
        endloop
        return "?"
    endfunction

    private function Order takes integer o returns string
        return I2S(o) + OrderId2String(o)
    endfunction

    private function How takes unit w returns string
        if GetWidgetLife(w) < 0.405 then
            return Name(w) + " dead"
        endif
        return Name(w) + " " + I2S(R2I(GetUnitX(w))) + "," + I2S(R2I(GetUnitY(w))) + " " + Order(GetUnitCurrentOrder(w))
    endfunction

    private function Told takes nothing returns nothing
        local integer id = GetHandleId(GetTriggerEventId())
        local unit w = GetTriggerUnit()
        local string s = "(" + T() + " "
        if id == 52 then
            set hits = hits + 1
            if hits > 12 then
                return
            endif
            set s = s + "hit " + Name(w) + " by " + Name(GetEventDamageSource())
            if much then
                set s = s + " " + R2SW(GetEventDamage(), 0, 2)
            endif
        elseif id == 18 then
            if hits > 12 then
                return
            endif
            set s = s + "attacked " + Name(w) + " by " + Name(GetAttacker()) + " " + Order(GetUnitCurrentOrder(GetAttacker()))
            if act == 1 then
                call Log(s + ")")
                set stops = stops + 1
                if stops == 3 then
                    set act = 0
                endif
                call IssueImmediateOrder(GetAttacker(), "stop")
                return
            elseif act == 2 then
                set act = 0
                call SetUnitX(w, GetUnitX(w) + 600)
            elseif act == 3 then
                set act = 0
                call KillUnit(w)
            endif
        elseif id == 20 then
            set s = s + "dead " + Name(w) + " by " + Name(GetKillingUnit())
        elseif id == 60 then
            set s = s + "acquired " + Name(w) + " > " + Name(GetEventTargetUnit())
        else
            set s = s + "ordered " + Name(w) + " " + Order(GetIssuedOrderId()) + " > " + Name(GetOrderTargetUnit())
        endif
        call Log(s + " at " + I2S(R2I(GetUnitX(w))) + ")")
    endfunction

    private function Add takes integer i, integer p, integer id, real x, real yy, real facing returns nothing
        set u[i] = CreateUnit(Player(p), id, x, yy, facing)
        call TriggerRegisterUnitEvent(told, u[i], EVENT_UNIT_DAMAGED)
        call TriggerRegisterUnitEvent(told, u[i], EVENT_UNIT_ACQUIRED_TARGET)
    endfunction

    // One that does nothing.
    private function Dummy takes integer i, integer p, integer id, real x, real yy returns nothing
        call Add(i, p, id, x, yy, 180)
        call PauseUnit(u[i], true)
    endfunction

    private function Scene takes string s returns nothing
        local integer i = 0
        loop
            exitwhen i == 12
            call RemoveUnit(u[i])
            set u[i] = null
            set i = i + 1
        endloop
        set act = 0
        set hits = 0
        set much = false
        set lines = lines + 1
        set logs[lines] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[lines], FRAMEPOINT_TOPLEFT, 0.06, y)
        call BlzFrameSetScale(logs[lines], 0.5)
        call BlzFrameSetEnable(logs[lines], false)
        set said[lines] = s + ":"
        call BlzFrameSetText(logs[lines], said[lines])
        set y = y - 0.008
        call TimerStart(clock, 1000, false, null)
    endfunction

    private function Target takes integer i, string o, integer w returns nothing
        if not IssueTargetOrder(u[i], o, u[w]) then
            call Log("no")
        endif
    endfunction

    private function Point takes integer i, string o, real x, real yy returns nothing
        if not IssuePointOrder(u[i], o, x, yy) then
            call Log("no")
        endif
    endfunction

    private function All takes nothing returns nothing
        local integer i = 0
        call Log("[" + T())
        loop
            exitwhen i == 12
            if u[i] != null then
                call Log(How(u[i]))
            endif
            set i = i + 1
        endloop
        call Log("]")
    endfunction

    // What else is done in a scene, as its time comes.
    private function Then takes nothing returns nothing
        call All()
        if at == 7 then
            call IssueImmediateOrder(u[0], "stop")
            call Target(0, "attack", 1)
        elseif at == 8 then
            call IssueImmediateOrder(u[0], "stop")
        elseif at == 20 then
            call IssuePointOrder(u[1], "move", -500, 0)
        elseif at == 30 then
            call PauseUnit(u[1], false)
        elseif at == 31 then
            call Log("mana " + R2SW(GetUnitState(u[0], UNIT_STATE_MANA), 0, 2) + " life " + R2SW(GetWidgetLife(u[2]), 0, 2))
            if TimerGetElapsed(clock) < 7 then
                call TimerStart(looks[0], 0.5, false, function Then)
            endif
        endif
    endfunction

    private function Next takes nothing returns nothing
        local real wait = 5
        local real mid = 0
        local integer i = 0
        if at > 0 then
            call All()
        endif
        set at = at + 1
        if at == 1 then
            call Scene("a footman")
            call Add(0, 0, 'hfoo', -95, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Target(0, "attack", 1)
        elseif at == 2 then
            call Scene("from behind, farther")
            call Add(0, 0, 'hfoo', -500, 0, 180)
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Target(0, "attack", 1)
        elseif at == 3 then
            call Scene("a rifleman")
            call Add(0, 0, 'hrif', -300, 0, 90)
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Target(0, "attack", 1)
        elseif at == 4 then
            call Scene("an archer, from afar")
            call Add(0, 0, 'earc', -800, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Target(0, "attack", 1)
        elseif at == 5 then
            call Scene("a mortar team")
            set wait = 9
            call Add(0, 0, 'hmtm', -900, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Dummy(2, 1, 'hfoo', 60, 0)
            call Dummy(3, 1, 'hfoo', 160, 0)
            call Dummy(4, 1, 'hfoo', 330, 0)
            call Dummy(5, 0, 'hfoo', 0, 70)
            call Target(0, "attack", 1)
        elseif at == 6 then
            call Scene("a gryphon")
            call Add(0, 0, 'hgry', -300, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Dummy(2, 1, 'hfoo', 100, 0)
            call Target(0, "attack", 1)
        elseif at == 7 then
            call Scene("stopped, ordered again")
            call Add(0, 0, 'hfoo', -95, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Target(0, "attack", 1)
            set mid = 0.45
        elseif at == 8 then
            call Scene("stopped before it hits")
            call Add(0, 0, 'hfoo', -95, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Target(0, "attack", 1)
            set mid = 0.3
        elseif at == 9 then
            call Scene("stopped as it attacks")
            call Add(0, 0, 'hfoo', -95, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            set act = 1
            call Target(0, "attack", 1)
        elseif at == 10 then
            call Scene("gone as it's attacked")
            call Add(0, 0, 'hfoo', -95, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            set act = 2
            call Target(0, "attack", 1)
        elseif at == 11 then
            call Scene("dead as it's attacked")
            call Add(0, 0, 'hfoo', -95, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            set act = 3
            call Target(0, "attack", 1)
        elseif at == 12 then
            call Scene("killed")
            call Add(0, 0, 'hfoo', -300, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            call SetWidgetLife(u[1], 18)
            call Target(0, "attack", 1)
        elseif at == 13 then
            call Scene("its own")
            call Add(0, 0, 'hfoo', -300, 0, 0)
            call Dummy(1, 0, 'hfoo', 0, 0)
            call Target(0, "attack", 1)
            call SetUnitInvulnerable(u[1], true)
            call Target(0, "attack", 1)
        elseif at == 14 then
            call Scene("by itself, at 450")
            set wait = 6
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Add(0, 0, 'hfoo', -450, 0, 90)
            call SetWidgetLife(u[1], 18)
        elseif at == 15 then
            call Scene("by itself, at 540")
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Add(0, 0, 'hfoo', -540, 0, 0)
        elseif at == 16 then
            call Scene("by itself, at 600")
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Add(0, 0, 'hfoo', -600, 0, 0)
        elseif at == 17 then
            call Scene("a peasant by itself")
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Add(0, 0, 'hpea', -300, 0, 0)
        elseif at == 18 then
            call Scene("holding")
            call Add(0, 0, 'hfoo', -300, 0, 0)
            call IssueImmediateOrder(u[0], "holdposition")
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Dummy(2, 1, 'hfoo', -300, 95)
            call SetWidgetLife(u[2], 18)
        elseif at == 19 then
            call Scene("chooses")
            call Dummy(1, 1, 'hhou', 100, 0)
            call Dummy(2, 1, 'hpea', -150, 150)
            call Dummy(3, 1, 'hfoo', 0, 0)
            call Dummy(4, 1, 'hrif', -150, -150)
            call Dummy(5, 15, 'nshe', -200, 100)
            call Add(0, 0, 'hfoo', -300, 0, 0)
            call SetWidgetLife(u[1], 20)
            call SetWidgetLife(u[2], 20)
            call SetWidgetLife(u[3], 18)
            call SetWidgetLife(u[4], 20)
            set wait = 12
        elseif at == 20 then
            call Scene("chases and comes back")
            call Add(0, 0, 'hfoo', -450, 0, 0)
            call Add(1, 1, 'earc', 0, 0, 180)
            call IssuePointOrder(u[1], "move", 1500, 0)
            set mid = 8
            set wait = 15
        elseif at == 21 then
            call Scene("attacked from afar")
            call Add(0, 0, 'hfoo', -590, 0, 0)
            call Add(2, 0, 'hfoo', -900, 0, 0)
            call Add(3, 0, 'hfoo', -1300, 0, 0)
            call Add(4, 0, 'hpea', -700, 0, 0)
            call Add(1, 1, 'hmpr', 0, 0, 180)
            call Target(1, "attack", 0)
            set wait = 6
        elseif at == 22 then
            call Scene("attacks on its way")
            call Dummy(1, 1, 'hfoo', 0, 200)
            call SetWidgetLife(u[1], 18)
            call Add(0, 0, 'hfoo', -700, 0, 0)
            call Point(0, "attack", 500, 0)
            set wait = 10
        elseif at == 23 then
            call Scene("goes by")
            call Dummy(1, 1, 'hfoo', 0, 200)
            call Add(0, 0, 'hfoo', -700, 0, 0)
            call Point(0, "move", 100, 0)
        elseif at == 24 then
            call Scene("patrols")
            call Dummy(1, 1, 'hfoo', 0, 200)
            call SetWidgetLife(u[1], 18)
            call Add(0, 0, 'hfoo', -700, 0, 0)
            call Point(0, "patrol", 100, 0)
            set wait = 10
        elseif at == 25 then
            call Scene("a tower")
            call Add(0, 0, 'hgtw', -512, 0, 270)
            call Dummy(1, 1, 'hfoo', 0, 0)
        elseif at == 26 then
            call Scene("a creep")
            set wait = 25
            call Add(0, 12, 'nogr', -400, 0, 180)
            call Add(2, 12, 'nogr', -800, 0, 180)
            call Add(1, 0, 'earc', 0, 0, 0)
            call IssuePointOrder(u[1], "move", 1800, 0)
        elseif at == 27 then
            call Scene("immolation")
            set much = true
            set wait = 4
            call Add(0, 0, 'Edem', -95, 0, 0)
            call SelectHeroSkill(u[0], 'AEim')
            call IssueImmediateOrder(u[0], "holdposition")
            call Dummy(1, 1, 'nogr', 70, 0)
            call Dummy(2, 1, 'nogr', -95, 170)
            call Dummy(3, 1, 'hgry', -95, -60)
            call Dummy(4, 0, 'hfoo', -200, 0)
            if not IssueImmediateOrder(u[0], "immolation") then
                call Log("no")
            endif
        elseif at == 28 then
            call Scene("the ground")
            set wait = 8
            call Add(0, 0, 'hmtm', -700, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            call Dummy(2, 0, 'hfoo', 0, 100)
            call IssueImmediateOrder(u[0], "holdposition")
            call Point(0, "attackground", 0, 50)
        elseif at == 29 then
            call Scene("two of them")
            set wait = 8
            call Add(0, 0, 'hfoo', -500, 0, 0)
            call Add(1, 1, 'hfoo', 0, 0, 180)
            call SetWidgetLife(u[1], 18)
        elseif at == 30 then
            call Scene("let go")
            call Add(0, 0, 'hfoo', -300, 0, 0)
            call Dummy(1, 1, 'hfoo', 0, 0)
            set mid = 2.5
        elseif at == 31 then
            call Scene("immolation alone")
            set much = true
            set wait = 8
            set mid = 0.5
            call Dummy(0, 0, 'Edem', -95, 0)
            call PauseUnit(u[0], false)
            call SetUnitState(u[0], UNIT_STATE_MANA, 60)
            call SelectHeroSkill(u[0], 'AEim')
            call Dummy(1, 1, 'hgry', 20, 0)
            call Add(2, 1, 'hpea', -95, 150, 0)
            call Add(3, 1, 'hpea', -95, -220, 0)
            call IssueImmediateOrder(u[2], "holdposition")
            call IssueImmediateOrder(u[0], "holdposition")
            call IssueImmediateOrder(u[0], "immolation")
        elseif at == 32 then
            call Scene("runs away")
            set wait = 14
            call Add(0, 0, 'hfoo', -1900, 0, 0)
            call Add(1, 1, 'hkni', -1500, 0, 0)
            call IssuePointOrder(u[1], "move", 3000, 0)
        elseif at == 33 then
            call Scene("runs away from a creep")
            set wait = 25
            call Add(0, 12, 'nogr', -1900, 0, 0)
            call Add(1, 1, 'hkni', -1600, 0, 0)
            call IssuePointOrder(u[1], "move", 3000, 0)
        elseif at == 34 then
            call Scene("runs away from one on its way")
            set wait = 14
            call Add(0, 0, 'hfoo', -1700, 0, 0)
            call Add(1, 1, 'hkni', -1200, 0, 0)
            call IssuePointOrder(u[0], "attack", 700, -600)
            call IssuePointOrder(u[1], "move", 3000, 0)
        elseif at == 35 then
            call Scene("shot on its way")
            set wait = 8
            call Add(0, 0, 'hfoo', -900, 0, 0)
            call Add(1, 1, 'hrif', 0, 0, 180)
            call IssuePointOrder(u[0], "move", 900, 200)
            call IssueTargetOrder(u[1], "attack", u[0])
        elseif at == 36 then
            call Scene("splash")
            set much = true
            set wait = 3
            call Add(0, 0, 'hmtm', -900, 0, 0)
            set i = 1
            loop
                exitwhen i == 12
                call Dummy(i, 1, 'hfoo', 0, 5000)
                call SetUnitX(u[i], Cos(i * 2.4) * 28 * (i - 1))
                call SetUnitY(u[i], Sin(i * 2.4) * 28 * (i - 1))
                call Log(I2S(i) + "=" + R2SW(SquareRoot(GetUnitX(u[i]) * GetUnitX(u[i]) + GetUnitY(u[i]) * GetUnitY(u[i])), 0, 0))
                set i = i + 1
            endloop
            call Target(0, "attack", 1)
        elseif at == 37 then
            call Scene("a creep shot")
            set wait = 14
            call Add(0, 12, 'nogr', -800, 0, 0)
            call Add(2, 12, 'nogr', -1200, 0, 0)
            call Add(3, 12, 'nogr', -2000, 0, 0)
            call Add(1, 1, 'hmpr', -200, 0, 180)
            call Target(1, "attack", 0)
        else
            call BlzFrameSetText(step, "end")
            return
        endif
        call TimerStart(GetExpiredTimer(), wait, false, function Next)
        if mid > 0 then
            call TimerStart(looks[0], mid, false, function Then)
        endif
    endfunction

    private function Make takes nothing returns nothing
        local integer p = 0
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetText(step, "fights-1")
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        set looks[0] = CreateTimer()
        loop
            exitwhen p == 16
            call TriggerRegisterPlayerUnitEvent(told, Player(p), EVENT_PLAYER_UNIT_ATTACKED, null)
            call TriggerRegisterPlayerUnitEvent(told, Player(p), EVENT_PLAYER_UNIT_DEATH, null)
            call TriggerRegisterPlayerUnitEvent(told, Player(p), EVENT_PLAYER_UNIT_ISSUED_ORDER, null)
            call TriggerRegisterPlayerUnitEvent(told, Player(p), EVENT_PLAYER_UNIT_ISSUED_POINT_ORDER, null)
            call TriggerRegisterPlayerUnitEvent(told, Player(p), EVENT_PLAYER_UNIT_ISSUED_TARGET_ORDER, null)
            set p = p + 1
        endloop
        call TriggerAddAction(told, function Told)
        call Next()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
