// Life and mana coming back as the time goes on: how fast, by what, in
// what steps; what's told as they come to a limit. For wc3-rs's Console
// (editor/src/console.test.rs: CODE_HEALING_TREES). Taken by
// tests/maps/steps.sh <game> <out> code-healing. A line a unit (its life
// and mana set, after 1, 2, 10 s), a line a case of the rest.

library CodeHealing initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer lines = 0
        private real y = 0.55
        private timer clock = CreateTimer()
        private timer tick = CreateTimer()
        private integer at = 0
        private integer n = 0
        private unit array u
        private integer array row
        private real array was
        private integer ticks = 0
        private trigger array told
        private unit h = null
    endglobals

    private function Line takes string s returns integer
        set lines = lines + 1
        set logs[lines] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[lines], FRAMEPOINT_TOPLEFT, 0.06, y)
        call BlzFrameSetScale(logs[lines], 0.5)
        call BlzFrameSetEnable(logs[lines], false)
        set said[lines] = s + ":"
        call BlzFrameSetText(logs[lines], said[lines])
        set y = y - 0.007
        return lines
    endfunction

    private function Log takes integer i, string s returns nothing
        set said[i] = said[i] + " " + s
        call BlzFrameSetText(logs[i], said[i])
    endfunction

    private function Has takes unit w returns string
        return R2SW(GetUnitState(w, UNIT_STATE_LIFE), 0, 3) + "," + R2SW(GetUnitState(w, UNIT_STATE_MANA), 0, 3)
    endfunction

    private function Now takes nothing returns string
        return R2SW(TimerGetElapsed(clock), 0, 2)
    endfunction

    private function Clear takes nothing returns nothing
        loop
            exitwhen n == 0
            set n = n - 1
            call RemoveUnit(u[n])
        endloop
    endfunction

    // One of them, apart from the others.
    private function Add takes string s, integer id returns unit
        set u[n] = CreateUnit(Player(0), id, -1800 + 400 * ModuloInteger(n, 10), -1800 + 500 * (n / 10), 270)
        call SetUnitState(u[n], UNIT_STATE_LIFE, 100)
        call SetUnitState(u[n], UNIT_STATE_MANA, 10)
        set row[n] = Line(s)
        set n = n + 1
        return u[n - 1]
    endfunction

    private function Give takes string s, integer a, integer b returns nothing
        local unit w = Add(s, 'Hpal')
        call UnitAddItemById(w, a)
        if b != 0 then
            call UnitAddItemById(w, b)
        endif
        call SetUnitState(w, UNIT_STATE_LIFE, 100)
        call SetUnitState(w, UNIT_STATE_MANA, 10)
    endfunction

    private function All takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i == n
            call Log(row[i], Has(u[i]))
            set i = i + 1
        endloop
    endfunction

    // Its steps, as they're seen each 0.01 s.
    private function Look takes nothing returns nothing
        local integer i = 0
        local real v
        set ticks = ticks + 1
        loop
            exitwhen i == n
            set v = GetUnitState(u[i], UNIT_STATE_LIFE) + 1000 * GetUnitState(u[i], UNIT_STATE_MANA)
            if v != was[i] then
                set was[i] = v
                call Log(row[i], Now() + "=" + Has(u[i]))
            endif
            set i = i + 1
        endloop
        if ticks == 60 then
            call PauseTimer(tick)
        endif
    endfunction

    private function Told takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen told[i] == GetTriggeringTrigger()
            set i = i + 1
        endloop
        call Log(row[0], "(" + I2S(i) + " e" + I2S(GetHandleId(GetTriggerEventId())) + " s" + I2S(GetHandleId(GetEventUnitState())) + " " + Has(GetTriggerUnit()) + " p" + I2S(GetPlayerId(GetTriggerPlayer())) + " t" + Now() + ")")
    endfunction

    private function On takes integer i, unitstate s, limitop op, real limit returns nothing
        set told[i] = CreateTrigger()
        call TriggerRegisterUnitStateEvent(told[i], h, s, op, limit)
        call TriggerAddAction(told[i], function Told)
    endfunction

    private function Off takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i == 12
            if told[i] != null then
                call DestroyTrigger(told[i])
                set told[i] = null
            endif
            set i = i + 1
        endloop
    endfunction

    private function Next takes nothing returns nothing
        local real wait = 1
        local unit w
        local integer i = 0
        set at = at + 1
        call TimerStart(clock, 1000, false, null)
        if at == 1 then
            set row[0] = Line("at first")
            call Log(row[0], R2S(GetFloatGameState(GAME_STATE_TIME_OF_DAY)))
            call SetFloatGameState(GAME_STATE_TIME_OF_DAY, 12)
            call SuspendTimeOfDay(true)
            call Add("footman", 'hfoo')
            call Add("sorceress", 'hsor')
            call Add("paladin", 'Hpal')
            call Add("archmage", 'Hamg')
            call Add("town hall", 'htow')
            call Add("ghoul", 'ugho')
            call Add("archer", 'earc')
            call Add("phoenix", 'hphx')
            call Add("lich", 'Ulic')
            call Add("chicken", 'nchr')
            call Add("farm", 'hhou')
            call Add("tree of life", 'etol')
            set w = Add("paused", 'Hpal')
            call PauseUnit(w, true)
            set w = Add("level 3", 'Hpal')
            call SetHeroLevel(w, 3, false)
            call SetUnitState(w, UNIT_STATE_LIFE, 100)
            call SetUnitState(w, UNIT_STATE_MANA, 10)
            set w = Add("dead", 'Hpal')
            call KillUnit(w)
            set w = Add("near whole", 'Hpal')
            call SetUnitState(w, UNIT_STATE_LIFE, 649)
            call SetUnitState(w, UNIT_STATE_MANA, 254.5)
            set w = Add("near none", 'Hpal')
            call SetWidgetLife(w, 0.3)
            call SetUnitState(w, UNIT_STATE_MANA, 0)
            set w = Add("neutral", 'hfoo')
            call SetUnitOwner(w, Player(15), false)
            set w = Add("walks", 'hfoo')
            call IssuePointOrder(w, "move", GetUnitX(w), GetUnitY(w) + 1800)
            call All()
        elseif at == 2 then
            call All()
        elseif at == 3 then
            call All()
            set wait = 8
        elseif at == 4 then
            call All()
            call Clear()
            call Give("ring", 'rlif', 0)
            call Give("ring and lesser", 'rlif', 'rde1')
            call Give("two rings", 'rlif', 'rlif')
            call Give("sobi", 'rwiz', 0)
            call Give("two sobi", 'rwiz', 'rwiz')
            call Give("cloak of int", 'ciri', 0)
            call Give("gauntlets", 'rst1', 0)
            call Give("helm", 'penr', 0)
            set w = Add("a ring's ability", 'hfoo')
            call UnitAddAbility(w, 'Arel')
            call All()
        elseif at == 5 then
            call All()
        elseif at == 6 then
            call All()
            set wait = 8
        elseif at == 7 then
            call All()
            call Clear()
            call SetBlight(Player(0), 200, -1800, 400, true)
            call Add("ghoul, night", 'ugho')
            call Add("archer, night", 'earc')
            call Add("tree, night", 'etol')
            call SetFloatGameState(GAME_STATE_TIME_OF_DAY, 1)
            set n = n + 1
            set row[n - 1] = Line("none")
            set u[n - 1] = null
            set n = n + 1
            set row[n - 1] = Line("none")
            set u[n - 1] = null
            call Add("ghoul, blight", 'ugho')
            call Add("lich, blight", 'Ulic')
            call Add("footman, night", 'hfoo')
            call All()
            set wait = 1.5
        elseif at == 8 then
            call All()
        elseif at == 9 then
            call All()
            set wait = 8
        elseif at == 10 then
            call All()
            call Clear()
            call SetFloatGameState(GAME_STATE_TIME_OF_DAY, 12)
            // An aura: its own, and one near, one far.
            set w = Add("brilliance", 'Hamg')
            call SelectHeroSkill(w, 'AHab')
            call Add("near it", 'hsor')
            call Add("near it, hero", 'Hpal')
            set n = n + 5
            set i = n - 5
            loop
                exitwhen i == n
                set row[i] = Line("none")
                set u[i] = null
                set i = i + 1
            endloop
            set w = Add("unholy", 'Udea')
            call SelectHeroSkill(w, 'AUau')
            call Add("near that", 'hfoo')
            call All()
        elseif at == 11 then
            call All()
        elseif at == 12 then
            call All()
            set wait = 8
        elseif at == 13 then
            call All()
            call Clear()
            // Its steps.
            call Add("steps, footman", 'hfoo')
            call Add("steps, paladin", 'Hpal')
            set ticks = 0
            set was[0] = -1
            set was[1] = -1
            call TimerStart(tick, 0.01, true, function Look)
        elseif at == 14 then
            call Clear()
            // A potion's, in its steps.
            set h = Add("rejuvenation", 'Hpal')
            call UnitAddItemById(h, 'rej1')
            call UnitUseItem(h, UnitItemInSlot(h, 0))
            set ticks = 0
            set was[0] = -1
            call TimerStart(tick, 0.01, true, function Look)
        elseif at == 15 then
            call Log(row[0], "| " + Now())
            call All()
            set wait = 1
        elseif at == 16 then
            call All()
            set wait = 8
        elseif at == 17 then
            call All()
            set wait = 25
        elseif at == 18 then
            call All()
            call Clear()
            // Told as it comes to a limit.
            set h = Add("comes to", 'Hpal')
            call On(0, UNIT_STATE_LIFE, GREATER_THAN, 102)
            call On(1, UNIT_STATE_LIFE, GREATER_THAN_OR_EQUAL, 102)
            call On(2, UNIT_STATE_LIFE, LESS_THAN, 102)
            call On(3, UNIT_STATE_LIFE, LESS_THAN_OR_EQUAL, 102)
            call On(4, UNIT_STATE_LIFE, EQUAL, 102)
            call On(6, UNIT_STATE_MANA, GREATER_THAN, 11)
            set wait = 3
        elseif at == 19 then
            call Off()
            call Clear()
            set h = Add("not equal", 'Hpal')
            call On(5, UNIT_STATE_LIFE, NOT_EQUAL, 100)
            set wait = 0.4
        elseif at == 20 then
            call Off()
            call Clear()
            set h = Add("set", 'htow')
            call On(0, UNIT_STATE_LIFE, GREATER_THAN, 200)
            call On(1, UNIT_STATE_LIFE, LESS_THAN, 50)
            call On(2, UNIT_STATE_LIFE, NOT_EQUAL, 100)
            call On(3, UNIT_STATE_LIFE, EQUAL, 300)
            call On(4, UNIT_STATE_MAX_LIFE, GREATER_THAN, 100)
            call Log(row[0], "[")
            call SetUnitState(h, UNIT_STATE_LIFE, 300)
            call Log(row[0], "] [")
            call SetUnitState(h, UNIT_STATE_LIFE, 400)
            call Log(row[0], "] [")
            call SetUnitState(h, UNIT_STATE_LIFE, 400)
            call Log(row[0], "] [")
            call SetWidgetLife(h, 40)
            call Log(row[0], "] [")
            call SetWidgetLife(h, 30)
            call Log(row[0], "] [")
            call SetWidgetLife(h, 250)
            call Log(row[0], "]")
        elseif at == 21 then
            call Log(row[0], "kill [")
            call KillUnit(h)
            call Log(row[0], "]")
        elseif at == 22 then
            call Off()
            call Clear()
            set h = Add("a hero", 'Hpal')
            call On(0, UNIT_STATE_LIFE, GREATER_THAN, 0)
            call On(1, UNIT_STATE_MAX_LIFE, GREATER_THAN, 0)
            call On(2, UNIT_STATE_MAX_MANA, GREATER_THAN, 0)
            call On(3, UNIT_STATE_MANA, LESS_THAN, 100)
            call PauseUnit(h, true)
            call Log(row[0], "str [")
            call SetHeroStr(h, 30, true)
            call Log(row[0], "] int [")
            call SetHeroInt(h, 30, true)
            call Log(row[0], "] mana [")
            call SetUnitState(h, UNIT_STATE_MANA, 50)
            call Log(row[0], "] potion [")
            call UnitAddItemById(h, 'phea')
            call PauseUnit(h, false)
            call UnitUseItem(h, UnitItemInSlot(h, 0))
            call Log(row[0], "]")
            call PauseUnit(h, true)
            set wait = 0.2
        elseif at == 23 then
            call Off()
            call Clear()
            // Damage, then life again.
            set h = Add("hit", 'Hpal')
            call On(0, UNIT_STATE_LIFE, LESS_THAN, 60)
            call Log(row[0], "[")
            call UnitDamageTarget(h, h, 50, true, false, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL, WEAPON_TYPE_WHOKNOWS)
            call Log(row[0], "]")
        elseif at == 24 then
            call Log(row[0], Has(h))
            call Clear()
            // Paused ones; a pulse's; auras left.
            set w = Add("paused, ring and sobi", 'Hpal')
            call UnitAddItemById(w, 'rlif')
            call UnitAddItemById(w, 'rwiz')
            call PauseUnit(w, true)
            set w = Add("paused sorceress", 'hsor')
            call PauseUnit(w, true)
            set w = Add("paused, rejuvenation", 'Hpal')
            call UnitAddItemById(w, 'rej1')
            call UnitUseItem(w, UnitItemInSlot(w, 0))
            call PauseUnit(w, true)
            set w = Add("two potions", 'Hpal')
            call UnitAddItemById(w, 'rej1')
            call UnitUseItem(w, UnitItemInSlot(w, 0))
            call UnitAddItemById(w, 'rej3')
            call Log(row[n - 1], I2S(GetPlayerId(GetItemPlayer(UnitItemInSlot(w, 0)))))
            if UnitUseItem(w, UnitItemInSlot(w, 0)) then
                call Log(row[n - 1], "both")
            endif
            call Add("cenarius", 'Ecen')
            set w = Add("cenarius, paused, sobi", 'Ecen')
            call UnitAddItemById(w, 'rwiz')
            call PauseUnit(w, true)
            set w = Add("potion, sobi", 'Hpal')
            call UnitAddItemById(w, 'rwiz')
            call UnitAddItemById(w, 'rej1')
            call UnitUseItem(w, UnitItemInSlot(w, 1))
            call All()
        elseif at == 25 then
            call All()
            set wait = 8.5
        elseif at == 26 then
            call All()
            call Clear()
            set h = Add("edge", 'Hpal')
            set told[0] = CreateTrigger()
            call TriggerRegisterUnitEvent(told[0], h, EVENT_UNIT_DEATH)
            call TriggerAddAction(told[0], function Told)
            call On(1, UNIT_STATE_LIFE, LESS_THAN, 50)
            call SetWidgetLife(h, 0.5)
            call Log(row[0], Has(h))
            call SetWidgetLife(h, 0.41)
            call Log(row[0], Has(h))
            call SetWidgetLife(h, 0.405)
            call Log(row[0], Has(h))
            // Both at once: which is told first.
            set told[2] = CreateTrigger()
            call ReviveHero(h, -1800, -1800, false)
            call Log(row[0], "revived " + Has(h))
            call KillUnit(h)
        elseif at == 27 then
            call Off()
            call Clear()
            // By the code's own way, its time.
            set h = Add("phoenix", 'hphx')
            call SetUnitState(h, UNIT_STATE_LIFE, 25)
            set told[0] = CreateTrigger()
            call TriggerRegisterUnitEvent(told[0], h, EVENT_UNIT_DEATH)
            call TriggerAddAction(told[0], function Told)
            call On(1, UNIT_STATE_LIFE, LESS_THAN, 10)
            call On(2, UNIT_STATE_LIFE, LESS_THAN_OR_EQUAL, 0)
            set wait = 2
        elseif at == 28 then
            if GetTriggerPlayer() == null then
                call Log(row[0], "null")
            endif
            call Off()
            call Clear()
            set h = Add("player", 'Hpal')
            call SetUnitOwner(h, Player(3), false)
            call On(0, UNIT_STATE_LIFE, GREATER_THAN, 110)
            call SetUnitState(h, UNIT_STATE_LIFE, 120)
            call SetUnitState(h, UNIT_STATE_LIFE, 100)
            call SetUnitOwner(h, Player(0), false)
            call Log(row[0], "time " + R2S(GetFloatGameState(GAME_STATE_TIME_OF_DAY)))
            call SetFloatGameState(GAME_STATE_TIME_OF_DAY, 17.95)
            call SuspendTimeOfDay(false)
            call Add("archer at dusk", 'earc')
            call All()
        elseif at == 29 then
            call Log(row[0], "time " + R2S(GetFloatGameState(GAME_STATE_TIME_OF_DAY)))
            call All()
            set wait = 4
        elseif at == 30 then
            call Log(row[0], "time " + R2S(GetFloatGameState(GAME_STATE_TIME_OF_DAY)))
            call All()
            call SetTimeOfDayScale(2)
            set wait = 4
        elseif at == 31 then
            call Log(row[0], "time " + R2S(GetFloatGameState(GAME_STATE_TIME_OF_DAY)))
            call All()
            call SetTimeOfDayScale(1)
            call Clear()
            // Fountains, theirs who stand by; one gone from an aura.
            set w = Add("fountain", 'nfoh')
            call SetUnitOwner(w, Player(15), false)
            call Add("by it", 'hfoo')
            call Add("by it, hero", 'Hpal')
            set n = n + 2
            set i = n - 2
            loop
                exitwhen i == n
                set row[i] = Line("none")
                set u[i] = null
                set i = i + 1
            endloop
            set w = Add("mana fountain", 'nmoo')
            call SetUnitOwner(w, Player(15), false)
            call Add("by that", 'hsor')
            set w = Add("by that, hero", 'Hpal')
            call All()
        elseif at == 32 then
            call All()
            set wait = 2
        elseif at == 33 then
            call All()
            set wait = 2
        elseif at == 34 then
            call All()
            call SetUnitX(u[1], 1800)
            call SetUnitX(u[7], 1800)
            call SetUnitY(u[7], 900)
            call Log(row[1], "away")
            call Log(row[7], "away")
            set wait = 2
        elseif at == 35 then
            call All()
            set wait = 2
        elseif at == 36 then
            call All()
            call Clear()
            set w = Add("trace, fountain", 'nfoh')
            call SetUnitOwner(w, Player(15), false)
            call Add("trace, by it", 'hfoo')
            set n = n + 3
            set i = n - 3
            loop
                exitwhen i == n
                set row[i] = Line("none")
                set u[i] = null
                set i = i + 1
            endloop
            set w = Add("trace, brilliance", 'Hamg')
            call SelectHeroSkill(w, 'AHab')
            call Add("trace, near it", 'hsor')
            call All()
            set wait = 0.25
        elseif at < 80 then
            call All()
            if at == 56 then
                call SetUnitY(u[1], 900)
                call SetUnitY(u[6], 1200)
                call Log(row[1], "away")
                call Log(row[6], "away")
            endif
            set wait = 0.25
        else
            call BlzFrameSetText(step, "end")
            return
        endif
        call TimerStart(GetExpiredTimer(), wait, false, function Next)
    endfunction

    private function Make takes nothing returns nothing
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetText(step, "healing-1")
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        call Next()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
