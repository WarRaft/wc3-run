// What's told of spells (SPELL_CHANNEL, CAST, EFFECT, FINISH, ENDCAST), by
// what's cast and how it ends, for wc3-rs's Console (editor/src/
// console.test.rs: CODE_SPELLS_TREES). Taken by tests/maps/steps.sh <game>
// <out> code-spells.

library CodeSpells initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer lines = 0
        private integer at = 0
        private real y = 0.55
        private unit array u
        private integer on = 0
        private integer lasts = 4
        private integer stopIn = 0
        private integer againIn = 0
        private integer does = 0
        private trigger told = CreateTrigger()
        private trigger own = CreateTrigger()
        private timer clock = CreateTimer()
        private timer later = CreateTimer()
    endglobals

    private function Line takes string s returns nothing
        set lines = lines + 1
        set logs[lines] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[lines], FRAMEPOINT_TOPLEFT, 0.06, y)
        call BlzFrameSetScale(logs[lines], 0.6)
        call BlzFrameSetEnable(logs[lines], false)
        set said[lines] = s
        call BlzFrameSetText(logs[lines], s)
        set y = y - 0.01
    endfunction

    private function Log takes string s returns nothing
        set said[lines] = said[lines] + " " + s
        call BlzFrameSetText(logs[lines], said[lines])
    endfunction

    private function Short takes unit w returns string
        local integer i = 0
        if w == null then
            return "-"
        endif
        loop
            exitwhen i == 12
            if u[i] == w then
                return I2S(i)
            endif
            set i = i + 1
        endloop
        return "?"
    endfunction

    private function Is takes boolean b returns string
        if b then
            return "yes"
        endif
        return "no"
    endfunction

    private function Told takes nothing returns nothing
        local integer e = GetHandleId(GetTriggerEventId())
        local unit by = GetTriggerUnit()
        if e < 272 then
            call Log("{" + I2S(e) + " " + Short(by) + " a" + I2S(GetSpellAbilityId()) + " o" + I2S(GetIssuedOrderId()) + "}")
            set by = null
            return
        endif
        call Log("(" + I2S(e) + " t" + R2SW(TimerGetElapsed(clock), 0, 2) + " " + Short(by) + Short(GetSpellAbilityUnit()) + " a" + I2S(GetSpellAbilityId()) + " >" + Short(GetSpellTargetUnit()) + " " + I2S(R2I(GetSpellTargetX())) + ";" + I2S(R2I(GetSpellTargetY())) + " o" + I2S(GetUnitCurrentOrder(by)) + " m" + I2S(R2I(GetUnitState(by, UNIT_STATE_MANA))) + ")")
        if e == stopIn then
            set stopIn = 0
            call Log("[stop " + Is(IssueImmediateOrder(by, "stop")) + " o" + I2S(GetUnitCurrentOrder(by)) + "]")
        endif
        if e == againIn then
            set againIn = 0
            call UnitResetCooldown(by)
            call Log("[again " + Is(IssueTargetOrder(by, "holybolt", u[2])) + "]")
        endif
        set by = null
    endfunction

    private function Own takes nothing returns nothing
        call Log("u" + I2S(GetHandleId(GetTriggerEventId())))
    endfunction

    private function Later takes nothing returns nothing
        call Log("[" + I2S(does) + " t" + R2SW(TimerGetElapsed(clock), 0, 2))
        if does == 1 then
            call IssueImmediateOrder(u[on], "stop")
        elseif does == 2 then
            call IssuePointOrder(u[on], "move", 0, 600)
        elseif does == 3 then
            call KillUnit(u[7])
        elseif does == 4 then
            call KillUnit(u[on])
        elseif does == 5 then
            call UnitRemoveAbility(u[on], 'AEtq')
        elseif does == 6 then
            call PauseUnit(u[on], true)
            call PauseUnit(u[on], false)
        elseif does == 7 then
            call RemoveUnit(u[on])
        elseif does == 11 then
            call PauseUnit(u[2], false)
        elseif does == 12 then
            call SetUnitPosition(u[0], 0, 300)
        elseif does == 13 then
            call IssueImmediateOrder(u[0], "divineshield")
        elseif does == 14 then
            call PauseUnit(u[9], true)
            call Log(Is(IssueImmediateOrder(u[9], "stop")) + " o" + I2S(GetUnitCurrentOrder(u[9])))
            call PauseUnit(u[9], false)
            call Log("o" + I2S(GetUnitCurrentOrder(u[9])))
        elseif does == 8 then
            call RemoveUnit(u[2])
            set u[2] = CreateUnit(Player(0), 'hfoo', 300, 300, 180)
        elseif does == 9 then
            call KillUnit(u[2])
        elseif does == 10 then
            call Log(Is(IssueTargetOrder(u[0], "holybolt", u[2])))
        endif
        call Log("]")
    endfunction

    private function Do takes real after, integer what returns nothing
        set does = what
        call TimerStart(later, after, false, function Later)
    endfunction

    private function After takes boolean did returns nothing
        call Log(Is(did) + " o" + I2S(GetUnitCurrentOrder(u[on])))
    endfunction

    private function Shown takes integer i returns nothing
        set on = i
        call ClearSelection()
        call SelectUnit(u[i], true)
        call SetUnitState(u[i], UNIT_STATE_MANA, 1000)
        call TimerStart(clock, 1000, false, null)
    endfunction

    private function Moving takes nothing returns boolean
        call IssuePointOrder(u[0], "move", 0, 900)
        return IssueImmediateOrder(u[0], "divineshield")
    endfunction

    private function Ahead takes nothing returns nothing
        call ExecuteFunc("CodeSpellsNext")
    endfunction

    private function Pick takes nothing returns nothing
        set at = at + 1
        if at == 1 then
            call Line("1: holybolt near")
            call Shown(0)
            set lasts = 4
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 2 then
            call Line("2: holybolt far")
            call Shown(0)
            set lasts = 6
            call After(IssueTargetOrder(u[0], "holybolt", u[3]))
        elseif at == 3 then
            call Line("3: divineshield")
            call Shown(0)
            set lasts = 3
            call After(IssueImmediateOrder(u[0], "divineshield"))
        elseif at == 4 then
            call Line("4: resurrection")
            call Shown(0)
            call KillUnit(u[5])
            set lasts = 4
            call After(IssueImmediateOrder(u[0], "resurrection"))
        elseif at == 5 then
            call Line("5: waterelemental")
            call Shown(1)
            set lasts = 4
            call After(IssueImmediateOrder(u[1], "waterelemental"))
        elseif at == 6 then
            call Line("6: blizzard point")
            call Shown(1)
            set lasts = 10
            call After(IssuePointOrder(u[1], "blizzard", 300, 900))
        elseif at == 7 then
            call Line("7: blizzard on a unit")
            call Shown(1)
            set lasts = 10
            call After(IssueTargetOrder(u[1], "blizzard", u[4]))
        elseif at == 8 then
            call Line("8: blizzard stopped")
            call Shown(1)
            call Do(1.5, 1)
            set lasts = 4
            call After(IssuePointOrder(u[1], "blizzard", 300, 900))
        elseif at == 9 then
            call Line("9: blizzard, moved")
            call Shown(1)
            call Do(1.5, 2)
            set lasts = 4
            call After(IssuePointOrder(u[1], "blizzard", 300, 900))
        elseif at == 10 then
            call Line("10: holybolt stopped early")
            call Shown(0)
            call Do(0.1, 1)
            set lasts = 4
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 11 then
            call Line("11: holybolt stopped late")
            call Shown(0)
            call Do(0.9, 1)
            set lasts = 4
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 12 then
            call Line("12: stop in channel")
            call Shown(0)
            set stopIn = 272
            set lasts = 4
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 13 then
            call Line("13: stop in cast")
            call Shown(0)
            set stopIn = 273
            set lasts = 4
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 14 then
            call Line("14: stop in effect")
            call Shown(0)
            set stopIn = 274
            set lasts = 4
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 15 then
            call Line("15: stop in finish")
            call Shown(0)
            set stopIn = 275
            set lasts = 4
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 16 then
            call Line("16: stop in endcast")
            call Shown(0)
            set stopIn = 276
            set lasts = 4
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 17 then
            call Line("17: again in endcast")
            call Shown(0)
            set againIn = 276
            set lasts = 5
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 18 then
            call Line("18: divineshield stop in channel")
            call Shown(0)
            set stopIn = 272
            set lasts = 3
            call After(IssueImmediateOrder(u[0], "divineshield"))
        elseif at == 19 then
            call Line("19: moving, divineshield")
            call Shown(0)
            set lasts = 3
            call After(Moving())
        elseif at == 20 then
            call Line("20: target dies before")
            call Shown(0)
            call Do(0.1, 3)
            set lasts = 4
            call After(IssueTargetOrder(u[0], "holybolt", u[7]))
        elseif at == 21 then
            call Line("21: dies casting")
            call Shown(4)
            call Do(0.1, 4)
            set lasts = 4
            call After(IssueTargetOrder(u[4], "holybolt", u[2]))
        elseif at == 22 then
            call Line("22: dies in blizzard")
            call Shown(1)
            call Do(1.5, 4)
            set lasts = 4
            call After(IssuePointOrder(u[1], "blizzard", 300, 900))
        elseif at == 23 then
            call Line("23: useitem")
            call Shown(0)
            call UnitAddItemById(u[0], 'phea')
            call SetWidgetLife(u[0], 100)
            set lasts = 3
            call After(UnitUseItem(u[0], UnitItemInSlot(u[0], 0)))
        elseif at == 24 then
            call Line("24: slow")
            call RemoveUnit(u[8])
            set u[8] = CreateUnit(Player(1), 'hfoo', 500, 500, 180)
            call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, false)
            call PauseUnit(u[8], true)
            call Shown(6)
            set lasts = 4
            call After(IssueTargetOrder(u[6], "slow", u[8]))
        elseif at == 25 then
            call Line("25: slowon")
            call Shown(6)
            set lasts = 2
            call After(IssueImmediateOrder(u[6], "slowon"))
        elseif at == 26 then
            call Line("26: slowoff")
            call Shown(6)
            set lasts = 2
            call After(IssueImmediateOrder(u[6], "slowoff"))
        elseif at == 27 then
            call Line("27: defend")
            call Shown(2)
            call SetPlayerTechResearched(Player(0), 'Rhde', 1)
            set lasts = 2
            call After(IssueImmediateOrder(u[2], "defend"))
        elseif at == 28 then
            call Line("28: undefend")
            call Shown(2)
            set lasts = 2
            call After(IssueImmediateOrder(u[2], "undefend"))
        elseif at == 29 then
            call Line("29: channel base")
            call Shown(10)
            call UnitAddAbility(u[10], 'ANcl')
            set lasts = 5
            call After(IssueImmediateOrder(u[10], "channel"))
        elseif at == 30 then
            call Line("30: stomp")
            call Shown(0)
            call UnitAddAbility(u[0], 'AOws')
            set lasts = 4
            call After(IssueImmediateOrder(u[0], "stomp"))
        elseif at == 31 then
            call Line("31: thunderbolt")
            call RemoveUnit(u[8])
            set u[8] = CreateUnit(Player(1), 'hfoo', 500, 500, 180)
            call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, false)
            call PauseUnit(u[8], true)
            call Shown(0)
            call UnitAddAbility(u[0], 'AHtb')
            set lasts = 4
            call After(IssueTargetOrder(u[0], "thunderbolt", u[8]))
        elseif at == 32 then
            call Line("32: windwalk")
            call Shown(0)
            call UnitAddAbility(u[0], 'AOwk')
            set lasts = 3
            call After(IssueImmediateOrder(u[0], "windwalk"))
        elseif at == 33 then
            call Line("33: shockwave")
            call Shown(0)
            call UnitAddAbility(u[0], 'AOsh')
            set lasts = 4
            call After(IssuePointOrder(u[0], "shockwave", 500, 300))
        elseif at == 34 then
            call Line("34: holybolt and nothing")
            call Shown(0)
            set lasts = 3
            call After(IssueImmediateOrder(u[0], "holybolt"))
        elseif at == 35 then
            call Line("35: tranquility, removed")
            call Shown(0)
            call UnitAddAbility(u[0], 'AEtq')
            call Do(1.5, 5)
            set lasts = 4
            call After(IssueImmediateOrder(u[0], "tranquility"))
        elseif at == 36 then
            call Line("36: harvest")
            call Shown(9)
            set lasts = 3
            call After(IssueTargetOrder(u[9], "harvest", gg_unit_ngol_0009))
        elseif at == 37 then
            call Line("37: militia")
            call Shown(9)
            set lasts = 3
            call After(IssueImmediateOrder(u[9], "militia"))
        elseif at == 38 then
            call Line("38: paused")
            call Shown(0)
            call Do(0.1, 6)
            set lasts = 4
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 39 then
            call Line("39: reset and cast at once")
            call Shown(0)
            set lasts = 4
            call Log(Is(IssueImmediateOrder(u[0], "divineshield")))
            call UnitResetCooldown(u[0])
            call UnitRemoveBuffs(u[0], true, true)
            call After(IssueImmediateOrder(u[0], "divineshield"))
        elseif at == 40 then
            call Line("40: channel, stopped")
            call Shown(10)
            set lasts = 2
            call After(IssueImmediateOrder(u[10], "stop"))
        elseif at == 42 then
            call Line("42: holybolt, itself dead after")
            call Shown(0)
            set lasts = 4
            call Do(0.9, 8)
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 43 then
            call Line("43: target dies just before its effect")
            call Shown(0)
            set lasts = 4
            call Do(0.3, 9)
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 44 then
            call Line("44: same again ordered while cast")
            call Shown(0)
            set u[2] = CreateUnit(Player(0), 'hfoo', 300, 300, 180)
            call SetWidgetLife(u[2], 100)
            set lasts = 6
            call Do(0.3, 10)
            call After(IssueTargetOrder(u[0], "holybolt", u[2]))
        elseif at == 45 then
            call Line("45: orders while paused")
            call Shown(2)
            set lasts = 3
            call PauseUnit(u[2], true)
            call Log(Is(IssueImmediateOrder(u[2], "holdposition")))
            call Log(Is(IssuePointOrder(u[2], "move", 600, 600)))
            call Do(0.5, 11)
            call After(IssuePointOrder(u[2], "move", 500, 900))
        elseif at == 46 then
            call Line("46: move, paused")
            call Shown(2)
            set lasts = 3
            call Do(0.5, 6)
            call After(IssuePointOrder(u[2], "move", 300, 300))
        elseif at == 47 then
            call Line("47: stomp, put elsewhere")
            call Shown(0)
            set lasts = 3
            call Do(0.8, 12)
            call After(IssueImmediateOrder(u[0], "stomp"))
        elseif at == 48 then
            call Line("48: a spell ordered while one's cast")
            call Shown(0)
            set lasts = 3
            call Do(0.8, 13)
            call After(IssueImmediateOrder(u[0], "stomp"))
        elseif at == 49 then
            call Line("49: its own: on a unit")
            call Shown(0)
            set lasts = 4
            call UnitAddAbility(u[0], 'A001')
            call After(IssueTargetOrder(u[0], "acidbomb", u[2]))
        elseif at == 50 then
            call Line("50: its own: held 2 s")
            call Shown(0)
            set lasts = 4
            call UnitAddAbility(u[0], 'A002')
            call After(IssueImmediateOrder(u[0], "roar"))
        elseif at == 51 then
            call Line("51: its own: at a place")
            call Shown(0)
            set lasts = 4
            call UnitAddAbility(u[0], 'A003')
            call After(IssuePointOrder(u[0], "flamestrike", 300, 500))
        elseif at == 52 then
            call Line("52: its own: at once")
            call Shown(0)
            set lasts = 4
            call UnitAddAbility(u[0], 'A004')
            call After(IssueImmediateOrder(u[0], "berserk"))
        elseif at == 53 then
            call Line("53: a far move, paused, stop then")
            call Shown(9)
            set lasts = 3
            call Do(0.5, 14)
            call After(IssuePointOrder(u[9], "move", 1500, 1500))
        elseif at == 54 then
            call Line("54: immolation on")
            call Shown(0)
            set lasts = 2
            call UnitAddAbility(u[0], 'AEim')
            call After(IssueImmediateOrder(u[0], "immolation"))
        elseif at == 55 then
            call Line("55: immolation off")
            call Shown(0)
            set lasts = 2
            call After(IssueImmediateOrder(u[0], "unimmolation"))
        elseif at == 56 then
            call Line("56: a far move, paused")
            call Shown(9)
            set lasts = 3
            call Do(0.5, 6)
            call After(IssuePointOrder(u[9], "move", 1500, 1500))
        elseif at == 57 then
            call Line("57: immolation on and off")
            call Shown(0)
            set lasts = 2
            call Log(Is(IssueImmediateOrder(u[0], "immolation")))
            call After(IssueImmediateOrder(u[0], "unimmolation"))
        elseif at == 58 then
            call Line("58: shockwave on a unit")
            call Shown(0)
            set lasts = 4
            call After(IssueTargetOrder(u[0], "shockwave", u[2]))
        elseif at == 59 then
            call Line("59: move while it's locked")
            call Shown(10)
            set lasts = 2
            call Log(Is(IssueImmediateOrder(u[10], "holdposition")))
            call After(IssuePointOrder(u[10], "move", 0, 1200))
        elseif at == 41 then
            call ReviveHero(u[1], 0, 600, false)
            call Line("41: removed while cast")
            call Shown(1)
            set lasts = 3
            call Do(1.5, 7)
            call After(IssuePointOrder(u[1], "blizzard", 300, 900))
        else
            call BlzFrameSetText(step, "end")
            return
        endif
        call BlzFrameSetText(step, "spells-" + I2S(at))
        call TimerStart(CreateTimer(), lasts, false, function Ahead)
    endfunction

    // What's left of the last one put right a little before the next.
    function CodeSpellsNext takes nothing returns nothing
        local integer i = 0
        call Log("end o" + I2S(GetUnitCurrentOrder(u[on])) + " m" + I2S(R2I(GetUnitState(u[on], UNIT_STATE_MANA))) + ")")
        call UnitRemoveBuffs(u[0], true, true)
        loop
            exitwhen i == 12
            call UnitResetCooldown(u[i])
            set i = i + 1
        endloop
        call SetWidgetLife(u[2], 100)
        call SetWidgetLife(u[3], 100)
        call SetWidgetLife(u[7], 100)
        call TimerStart(CreateTimer(), 0.5, false, function Pick)
    endfunction

    private function Hero takes integer id, real x, real y, integer a, integer b, integer c returns unit
        local unit h = CreateUnit(Player(0), id, x, y, 0)
        call SetHeroLevel(h, 10, false)
        call SelectHeroSkill(h, a)
        call SelectHeroSkill(h, b)
        call SelectHeroSkill(h, c)
        return h
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, true)
        call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, true)
        call FogEnable(false)
        call FogMaskEnable(false)
        set u[0] = Hero('Hpal', 0, 300, 'AHhb', 'AHds', 'AHre')
        set u[1] = Hero('Hamg', 0, 600, 'AHbz', 'AHwe', 'AHab')
        set u[2] = CreateUnit(Player(0), 'hfoo', 300, 300, 180)
        set u[3] = CreateUnit(Player(0), 'hfoo', 1400, 300, 180)
        set u[4] = Hero('Hpal', 300, 0, 'AHhb', 'AHds', 'AHre')
        set u[5] = CreateUnit(Player(0), 'hfoo', 200, 400, 180)
        set u[6] = gg_unit_hsor_0003
        set u[7] = CreateUnit(Player(0), 'hfoo', 300, 420, 180)
        set u[8] = CreateUnit(Player(12), 'nftb', 700, 300, 180)
        set u[9] = gg_unit_hpea_0008
        set u[10] = CreateUnit(Player(0), 'hfoo', -300, 600, 0)
        set u[11] = CreateUnit(Player(0), 'hfoo', -300, 900, 0)
        call PauseUnit(u[8], true)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_CHANNEL)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_CAST)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_EFFECT)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_FINISH)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_ENDCAST)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_ORDER)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_POINT_ORDER)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_TARGET_ORDER)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_USE_ITEM)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_DEATH)
        call TriggerAddAction(told, function Told)
        // (The unit's own, registered after: told in which order.)
        call TriggerRegisterUnitEvent(own, u[0], EVENT_UNIT_SPELL_CHANNEL)
        call TriggerRegisterUnitEvent(own, u[0], EVENT_UNIT_SPELL_CAST)
        call TriggerRegisterUnitEvent(own, u[0], EVENT_UNIT_SPELL_EFFECT)
        call TriggerRegisterUnitEvent(own, u[0], EVENT_UNIT_SPELL_FINISH)
        call TriggerRegisterUnitEvent(own, u[0], EVENT_UNIT_SPELL_ENDCAST)
        call TriggerAddAction(own, function Own)
        call Line("outside: " + I2S(GetSpellAbilityId()) + " " + Short(GetSpellAbilityUnit()) + " " + Short(GetSpellTargetUnit()))
        call CodeSpellsNext()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
