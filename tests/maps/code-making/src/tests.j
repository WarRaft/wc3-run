// What's made as its time comes: units trained and where they go,
// buildings built by each race's workers and upgraded, research, heroes
// revived, what's let go and what's given back for it. For wc3-rs's Console
// (editor/src/console.test.rs: CODE_MAKING_TREES). Taken by
// tests/maps/steps.sh <game> <out> code-making. A line a player: what's
// told with its time, the player's gold, lumber, food then.

library CodeMaking initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer at = 0
        private unit array u
        private unit array made
        private timer clock = CreateTimer()
        private trigger told = CreateTrigger()
    endglobals

    private function Log takes integer p, string s returns nothing
        set said[p] = said[p] + " " + s
        call BlzFrameSetText(logs[p], said[p])
    endfunction

    private function Name takes unit w returns string
        local integer i = 0
        if w == null then
            return "null"
        endif
        loop
            exitwhen i == 60
            if u[i] == w then
                return "u" + I2S(i)
            endif
            set i = i + 1
        endloop
        return GetUnitName(w)
    endfunction

    private function Order takes integer o returns string
        if o > 900000 then
            return GetObjectName(o)
        endif
        return I2S(o)
    endfunction

    private function Has takes integer p returns string
        return I2S(GetPlayerState(Player(p), PLAYER_STATE_RESOURCE_GOLD)) + "," + I2S(GetPlayerState(Player(p), PLAYER_STATE_RESOURCE_LUMBER)) + "," + I2S(GetPlayerState(Player(p), PLAYER_STATE_RESOURCE_FOOD_USED)) + "/" + I2S(GetPlayerState(Player(p), PLAYER_STATE_RESOURCE_FOOD_CAP))
    endfunction

    private function How takes unit w returns string
        if w == null then
            return "null"
        elseif GetWidgetLife(w) < 0.405 then
            return Name(w) + " dead"
        endif
        return Name(w) + "/" + GetUnitName(w) + " " + I2S(R2I(GetUnitX(w))) + "," + I2S(R2I(GetUnitY(w))) + " " + I2S(R2I(GetWidgetLife(w) + 0.5)) + " " + Order(GetUnitCurrentOrder(w))
    endfunction

    private function Told takes nothing returns nothing
        local integer id = GetHandleId(GetTriggerEventId())
        local unit w = GetTriggerUnit()
        local integer p = GetPlayerId(GetOwningPlayer(w))
        local string s = "(" + R2SW(TimerGetElapsed(clock), 0, 2) + " "
        if id == 20 then
            set s = s + "dead " + Name(w)
        elseif id >= 26 and id <= 28 then
            set s = s + "e" + I2S(id) + " " + How(w) + " by " + Name(GetConstructingStructure()) + "," + Name(GetCancelledStructure()) + "," + Name(GetConstructedStructure())
            if id == 26 then
                set made[p] = w
            endif
        elseif id >= 29 and id <= 31 then
            set s = s + "e" + I2S(id) + " " + How(w)
        elseif id >= 32 and id <= 34 then
            set s = s + "e" + I2S(id) + " " + Name(w) + " " + GetObjectName(GetTrainedUnitType()) + " " + How(GetTrainedUnit())
            if id == 34 then
                set made[p] = GetTrainedUnit()
            endif
        elseif id >= 35 and id <= 37 then
            set s = s + "e" + I2S(id) + " " + Name(w) + " " + I2S(GetResearched()) + " " + I2S(GetPlayerTechCount(Player(p), GetResearched(), true))
        elseif id >= 43 and id <= 46 then
            set s = s + "e" + I2S(id) + " " + How(w) + " of " + Name(GetRevivableUnit()) + "," + Name(GetRevivingUnit())
        else
            set s = s + "ordered " + Name(w) + " " + Order(GetIssuedOrderId()) + " > " + Name(GetOrderTargetUnit())
        endif
        call Log(p, s + " " + Has(p) + ")")
    endfunction

    private function Add takes integer i, integer p, integer id, real x, real y returns nothing
        set u[i] = CreateUnit(Player(p), id, x, y, 270)
    endfunction

    private function Yes takes integer p, boolean b returns nothing
        if b then
            call Log(p, "yes")
        else
            call Log(p, "no")
        endif
    endfunction

    private function Looks takes integer p returns nothing
        local integer i = p * 5
        call Log(p, "[" + R2SW(TimerGetElapsed(clock), 0, 2))
        loop
            exitwhen i == p * 5 + 5
            if u[i] != null then
                call Log(p, How(u[i]))
            endif
            set i = i + 1
        endloop
        call Log(p, "made " + How(made[p]) + " " + Has(p) + "]")
    endfunction

    private function Next takes nothing returns nothing
        local integer p = 0
        set at = at + 1
        if at == 1 then
            // Two of three trained, where they go; one let go.
            call Add(0, 0, 'htow', -1500, 1500)
            call IssuePointOrder(u[0], "setrally", -900, 1500)
            call Yes(0, IssueImmediateOrderById(u[0], 'hpea'))
            call Yes(0, IssueImmediateOrderById(u[0], 'hpea'))
            call Yes(0, IssueImmediateOrderById(u[0], 'hpea'))
            call Log(0, Order(GetUnitCurrentOrder(u[0])))
            // No rally; food for one; the last dies with the building.
            call Add(5, 1, 'hbar', -500, 1500)
            call Add(6, 1, 'hbla', -500, 1000)
            call Yes(1, IssueImmediateOrderById(u[5], 'hfoo'))
            call Yes(1, IssueImmediateOrderById(u[6], 'Rhme'))
            call SetPlayerState(Player(1), PLAYER_STATE_RESOURCE_FOOD_CAP, 3)
            call Yes(1, IssueImmediateOrderById(u[5], 'hfoo'))
            call Yes(1, IssueImmediateOrderById(u[5], 'hfoo'))
            // Seven at most.
            call Add(10, 2, 'hbar', 500, 1500)
            call Add(11, 2, 'hfoo', 800, 1200)
            call IssueTargetOrder(u[10], "setrally", u[11])
            set p = 0
            loop
                exitwhen p == 8
                call Yes(2, IssueImmediateOrderById(u[10], 'hfoo'))
                set p = p + 1
            endloop
            // Research, let go; done.
            call Add(15, 3, 'hbla', 1200, 1500)
            call Add(16, 3, 'hlum', 1600, 1500)
            call Yes(3, IssueImmediateOrderById(u[15], 'Rhme'))
            call Yes(3, IssueImmediateOrderById(u[15], 'Rhar'))
            // A tower of another.
            call Add(20, 4, 'hwtw', -1500, 600)
            call Add(21, 4, 'hwtw', -1300, 600)
            call Add(22, 4, 'hlum', -1600, 200)
            call SetWidgetLife(u[20], 150)
            call Yes(4, IssueImmediateOrderById(u[20], 'hgtw'))
            call Yes(4, IssueImmediateOrderById(u[21], 'hgtw'))
            // (Two build one.)
            call Add(23, 4, 'hpea', -1800, 900)
            call Add(24, 4, 'hpea', -1800, 1000)
            call Yes(4, IssueBuildOrderById(u[23], 'hhou', -1600, 896))
            // Built, by each.
            call Add(25, 5, 'hpea', -800, 600)
            call Yes(5, IssueBuildOrderById(u[25], 'hhou', -576, 576))
            call Add(30, 6, 'opeo', 0, 600)
            call Yes(6, IssueBuildOrderById(u[30], 'otrb', 192, 576))
            call Add(35, 7, 'uaco', 600, 600)
            call Add(36, 7, 'unpl', 1000, 1000)
            call Yes(7, IssueBuildOrderById(u[35], 'uzig', 768, 704))
            // No blight; some made.
            call Add(37, 7, 'uaco', -1200, -900)
            call Yes(7, IssueBuildOrderById(u[37], 'uzig', -1000, -900))
            call SetBlight(Player(7), -400, -900, 500, true)
            call Add(38, 7, 'uaco', -600, -900)
            call Yes(7, IssueBuildOrderById(u[38], 'uzig', -400, -900))
            call Add(40, 8, 'ewsp', 1200, 600)
            call Yes(8, IssueBuildOrderById(u[40], 'emow', 1408, 576))
            // Let go as it's built; killed.
            // (An ancient takes its wisp.)
            call Add(41, 8, 'ewsp', 1500, -300)
            call Yes(8, IssueBuildOrderById(u[41], 'eden', 1700, -300))
            call Add(45, 9, 'hpea', -1200, -200)
            call Yes(9, IssueBuildOrderById(u[45], 'hhou', -960, -192))
            // (Hurt, then more of a building.)
            call Add(51, 10, 'htow', 1300, -900)
            call SetWidgetLife(u[51], 750)
            call Yes(10, IssueImmediateOrderById(u[51], 'hkee'))
            call Yes(10, IssueImmediateOrderById(u[51], 'hpea'))
            call Add(50, 10, 'hpea', -400, -200)
            call Yes(10, IssueBuildOrderById(u[50], 'hhou', -192, -192))
            // Heroes.
            call SetPlayerState(Player(11), PLAYER_STATE_RESOURCE_HERO_TOKENS, 1)
            call Add(55, 11, 'halt', 600, -200)
            call Add(56, 11, 'Hamg', 300, -500)
            call SetHeroLevel(u[56], 2, false)
            call SetUnitState(u[56], UNIT_STATE_MANA, 10)
            call Add(57, 11, 'Hamg', 300, -700)
            call SetHeroLevel(u[57], 4, false)
            call KillUnit(u[57])
            call KillUnit(u[56])
            call Yes(11, IssueImmediateOrderById(u[55], 'Hpal'))
            call Yes(11, IssueImmediateOrderById(u[55], 'Hmkg'))
            call Log(11, Order(GetUnitCurrentOrder(u[55])))
        elseif at == 2 then
            // (5 s.)
            call Yes(0, IssueImmediateOrderById(u[0], 851976))
            call Yes(3, IssueImmediateOrderById(u[15], 851976))
            call Yes(4, IssueImmediateOrderById(u[21], 851976))
            call Yes(9, IssueImmediateOrderById(made[9], 851976))
            call KillUnit(made[10])
        elseif at == 3 then
            // (10 s.)
            call IssueImmediateOrder(u[25], "stop")
            // (Food for it now.)
            call SetPlayerState(Player(1), PLAYER_STATE_RESOURCE_FOOD_CAP, 4)
            call Yes(3, IssueImmediateOrderById(u[15], 'Rhme'))
            call Yes(11, IssueTargetOrderById(u[55], 852039, u[56]))
            call Yes(11, IssueTargetOrderById(u[55], 852039, u[57]))
            call Yes(4, IssueTargetOrder(u[24], "repair", made[4]))
            // (And one of the cells they'd all like: blight's there.)
            call Yes(7, IssueBuildOrderById(u[35], 'uzig', 1472, 1088))
        elseif at == 4 then
            // (15 s.)
            call Yes(5, IssueTargetOrder(u[25], "repair", made[5]))
        elseif at == 8 then
            // (35 s.)
            call KillUnit(u[5])
            call SetWidgetLife(u[20], 100)
            call Yes(4, IssueTargetOrder(u[24], "repair", u[20]))
        elseif at == 10 then
            // (45 s.)
            call SetWidgetLife(made[5], 200)
            call Yes(5, IssueTargetOrder(u[25], "repair", made[5]))
            call Yes(11, IssueImmediateOrderById(u[55], 851976))
        elseif at == 17 then
            call Yes(11, IssueTargetOrderById(u[55], 852039, u[57]))
        elseif at == 18 then
            call KillUnit(u[55])
        elseif at == 20 then
            set p = 0
            loop
                exitwhen p == 12
                call Looks(p)
                set p = p + 1
            endloop
            call BlzFrameSetText(step, "end")
            return
        endif
        set p = 0
        loop
            exitwhen p == 12
            call Looks(p)
            set p = p + 1
        endloop
        call TimerStart(GetExpiredTimer(), 5, false, function Next)
    endfunction

    private function Make takes nothing returns nothing
        local integer p = 0
        local integer e
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetText(step, "making-1")
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        call TimerStart(clock, 1000, false, null)
        loop
            exitwhen p == 12
            set logs[p] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(p + 1), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(logs[p], FRAMEPOINT_TOPLEFT, 0.06, 0.55 - 0.02 * p)
            call BlzFrameSetScale(logs[p], 0.5)
            call BlzFrameSetEnable(logs[p], false)
            set said[p] = "player " + I2S(p) + ":"
            call SetPlayerState(Player(p), PLAYER_STATE_RESOURCE_GOLD, 2000)
            call SetPlayerState(Player(p), PLAYER_STATE_RESOURCE_LUMBER, 1000)
            call SetPlayerState(Player(p), PLAYER_STATE_RESOURCE_FOOD_CAP, 50)
            call TriggerRegisterPlayerUnitEvent(told, Player(p), EVENT_PLAYER_UNIT_DEATH, null)
            set e = 26
            loop
                exitwhen e > 46
                if e <= 40 or e >= 43 then
                    call TriggerRegisterPlayerUnitEvent(told, Player(p), ConvertPlayerUnitEvent(e), null)
                endif
                set e = e + 1
            endloop
            set e = 0
            loop
                exitwhen e == 12
                call SetPlayerAlliance(Player(p), Player(e), ALLIANCE_PASSIVE, true)
                set e = e + 1
            endloop
            set p = p + 1
        endloop
        call TriggerAddAction(told, function Told)
        call Next()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
