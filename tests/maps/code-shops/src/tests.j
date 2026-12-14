// Shops: what's bought by the code, by whom, for how much, where it comes,
// the stock; what's sold back; a town portal's end; items for the dead. For
// wc3-rs's Console (editor/src/console.test.rs: CODE_SHOPS_TREES). Taken by
// tests/maps/steps.sh <game> <out> code-shops. A line a scene: what's told,
// the player's gold as it changes, who's elsewhere at once.

library CodeShops initializer Start

    globals
        private constant integer SCENES = 24
        private framehandle step = null
        private framehandle array logs
        private string array said
        private timer clock = CreateTimer()
        private unit array hero
        private unit array other
        private unit array shop
        private item array thing
        private integer array gold
        private real array px
        private real array py
        private integer array order
        private real array life
        private integer array many
        private boolean array took
        private group all = CreateGroup()
    endglobals

    private function Log takes integer s, string what returns nothing
        set said[s] = said[s] + " (" + R2SW(TimerGetElapsed(clock), 0, 2) + " " + what + ")"
        call BlzFrameSetText(logs[s], said[s])
    endfunction

    private function X takes integer s returns real
        return -2250.0 + 900.0 * ModuloInteger(s, 6)
    endfunction

    private function Y takes integer s returns real
        return -1600.0 + 1250.0 * (s / 6)
    endfunction

    private function P takes integer s returns player
        return Player(ModuloInteger(s, 12))
    endfunction

    private function SceneOf takes unit w returns integer
        local integer s = 0
        loop
            exitwhen s == SCENES
            if RAbsBJ(GetUnitX(w) - X(s)) < 450 and GetUnitY(w) - Y(s) < 800 and GetUnitY(w) - Y(s) > -450 then
                return s
            endif
            set s = s + 1
        endloop
        return 0
    endfunction

    private function Name takes widget w returns string
        local integer s = 0
        if w == null then
            return "null"
        endif
        loop
            exitwhen s == SCENES
            if w == hero[s] then
                return "hero"
            elseif w == other[s] then
                return "other"
            elseif w == shop[s] then
                return "shop"
            endif
            set s = s + 1
        endloop
        return "new"
    endfunction

    private function YN takes boolean b returns string
        if b then
            return "yes"
        endif
        return "no"
    endfunction

    private function Place takes integer s, real x, real y returns string
        return I2S(R2I(x - X(s))) + "," + I2S(R2I(y - Y(s)))
    endfunction

    private function Told takes nothing returns nothing
        local unit w = GetTriggerUnit()
        local integer s = SceneOf(w)
        local integer id = GetHandleId(GetTriggerEventId())
        if id == 271 then
            call Log(s, "SELL_ITEM " + Name(w) + " sells " + GetItemName(GetSoldItem()) + " " + Name(GetSellingUnit()) + " to " + Name(GetBuyingUnit()) + " is " + GetItemName(GetManipulatedItem()) + " p" + I2S(GetPlayerId(GetTriggerPlayer())) + " owned " + YN(IsItemOwned(GetSoldItem())))
        elseif id == 269 then
            call Log(s, "SELL " + Name(w) + " sells " + GetUnitName(GetSoldUnit()) + " " + Name(GetSellingUnit()) + " to " + Name(GetBuyingUnit()) + " p" + I2S(GetPlayerId(GetTriggerPlayer())) + " of " + I2S(GetPlayerId(GetOwningPlayer(GetSoldUnit()))) + " at " + Place(s, GetUnitX(GetSoldUnit()), GetUnitY(GetSoldUnit())))
        elseif id == 277 then
            call Log(s, "PAWN " + Name(w) + " " + GetItemName(GetSoldItem()) + " " + Name(GetSellingUnit()) + " to " + Name(GetBuyingUnit()) + " is " + GetItemName(GetManipulatedItem()) + " p" + I2S(GetPlayerId(GetTriggerPlayer())))
        elseif id == 270 then
            call Log(s, "OWNER " + Name(w) + " was " + I2S(GetPlayerId(GetChangingUnitPrevOwner())) + " unit " + Name(GetChangingUnit()) + " p" + I2S(GetPlayerId(GetTriggerPlayer())) + " is " + I2S(GetPlayerId(GetOwningPlayer(w))))
        elseif id == 48 then
            call Log(s, "DROP " + Name(w) + " " + GetItemName(GetManipulatedItem()))
        elseif id == 49 then
            call Log(s, "PICKUP " + Name(w) + " " + GetItemName(GetManipulatedItem()))
        elseif id == 50 then
            call Log(s, "USE " + Name(w) + " " + GetItemName(GetManipulatedItem()))
        elseif id == 47 then
            call Log(s, "SUMMON " + GetUnitName(GetSummonedUnit()) + " by " + Name(GetSummoningUnit()) + " at " + Place(s, GetUnitX(w), GetUnitY(w)) + " of " + I2S(GetPlayerId(GetOwningPlayer(w))) + " " + R2SW(GetWidgetLife(w), 0, 0))
            call UnitAddAbility(w, 'Abun')
        elseif id == 20 then
            call Log(s, "DEATH " + Name(w))
        elseif id == 38 or id == 39 or id == 40 then
            call Log(s, "ORDER " + Name(w) + " " + I2S(GetIssuedOrderId()) + " at " + Name(GetOrderTarget()))
        else
            call Log(s, "e" + I2S(id) + " " + Name(w))
        endif
    endfunction

    private function Hold takes unit w, string id, integer n returns nothing
        loop
            exitwhen n == 0
            call UnitAddItem(w, CreateItem('rag1', GetUnitX(w), GetUnitY(w)))
            set n = n - 1
        endloop
    endfunction

    private function Count takes unit w returns integer
        local integer i = 0
        local integer n = 0
        loop
            exitwhen i == 6
            if UnitItemInSlot(w, i) != null then
                set n = n + 1
            endif
            set i = i + 1
        endloop
        return n
    endfunction

    private function Buy takes integer s, integer id, string what returns nothing
        call Log(s, what + " " + YN(IssueNeutralImmediateOrderById(P(s), shop[s], id)))
    endfunction

    private function Use takes integer s returns nothing
        call Log(s, "use " + YN(UnitUseItem(hero[s], thing[s])))
    endfunction

    // Tried each second: said as it's taken, and the first time not after.
    private function Try takes integer s, integer id, string what returns nothing
        local boolean is = IssueNeutralImmediateOrderById(P(s), shop[s], id)
        if is or took[s] then
            call Log(s, what + " " + YN(is))
        endif
        set took[s] = is
    endfunction

    private function Corpses takes integer s returns nothing
        call KillUnit(CreateUnit(P(s), 'hfoo', X(s) + 100, Y(s), 180))
        call KillUnit(CreateUnit(P(s), 'hfoo', X(s) + 100, Y(s) + 130, 180))
        call KillUnit(CreateUnit(P(s + 1), 'hkni', X(s) + 100, Y(s) - 130, 180))
    endfunction

    // What's done when, in tenths of a second.
    private function Does takes integer t returns nothing
        if t == 1 then
            call BlzFrameSetText(step, "shops-1")
        elseif t == 1280 then
            call BlzFrameSetText(step, "end")
        endif
        if t >= 10 and t <= 130 then
            call Try(18, 'cnob', "cnob")
            call Try(19, 'gcel', "gcel")
            call Try(20, 'cnob', "cnob")
            call Try(16, 'cnob', "cnob")
            call Try(21, 'cnob', "cnob")
            call Try(22, 'cnob', "cnob")
            call Try(23, 'cnob', "cnob")
        endif
        // (Its stock begins at 20 s, 3 at most, one each 30: the map's.)
        if t >= 150 and ModuloInteger(t, 10) == 0 then
            call Try(22, 'shea', "shea")
        endif
        // (How soon one that's come is its buyer, one gone not.)
        if t <= 30 or t >= 80 and t <= 100 then
            call Try(2, 'plcl', "plcl")
        endif
        if t >= 150 and t <= 170 then
            call Try(2, 'cnob', "cnob")
        endif
        if t >= 1200 and t <= 1230 then
            call Try(7, 'prvt', "prvt")
        endif
        if ModuloInteger(t, 10) == 0 then
            call Try(0, 'cnob', "cnob")
            call Try(1, 'prvt', "prvt")
            call Try(4, 'nfsp', "nfsp")
            call Try(7, 'prvt', "prvt")
            if t <= 60 then
                call Try(5, 'rde1', "rde1")
            endif
            if t <= 400 then
                if IssueImmediateOrderById(shop[3], 'plcl') then
                    call Log(3, "plcl yes")
                endif
            endif
            if ModuloInteger(t, 80) == 0 and t / 80 <= 6 then
                call Corpses(9 + t / 80)
            elseif ModuloInteger(t, 80) == 40 and t > 80 and t / 80 <= 6 then
                call Log(9 + t / 80, "use " + YN(UnitUseItem(hero[9 + t / 80], thing[9 + t / 80])))
            endif
        endif
        if t == 60 then
            call AddItemToStock(shop[19], 'gcel', 1, 5)
            call RemoveItemFromStock(shop[20], 'cnob')
        elseif t == 61 then
            call SetUnitPosition(hero[18], X(18), Y(18) + 250)
            call AddItemToStock(shop[18], 'cnob', 2, 5)
        elseif t == 90 then
            call AddItemToStock(shop[20], 'cnob', 2, 5)
        endif
        if t == 40 then
            call SetUnitPosition(hero[2], X(2), Y(2) + 700)
        elseif t == 10 then
            call Log(6, "pawn " + YN(UnitDropItemTarget(hero[6], thing[6], shop[6])))
            call Log(9, "portal " + YN(UnitUseItemTarget(hero[9], thing[9], shop[9])))
            call SetUnitOwner(hero[17], Player(6), true)
            call SetUnitOwner(hero[17], Player(6), true)
        elseif t == 80 then
            call RemoveItemFromStock(shop[5], 'cnob')
            call AddItemToStock(shop[5], 'gcel', 1, 1)
            call Buy(5, 'gcel', "gcel")
            call Buy(5, 'cnob', "cnob")
            call AddItemToStock(shop[5], 'prvt', 2, 2)
            call SetPlayerState(P(5), PLAYER_STATE_RESOURCE_GOLD, 100)
            call Buy(5, 'prvt', "prvt")
            call SetPlayerState(P(5), PLAYER_STATE_RESOURCE_GOLD, 2000)
            call SetItemTypeSlots(shop[5], 1)
            call Buy(5, 'prvt', "prvt")
            call AddItemToStock(shop[2], 'cnob', 5, 5)
            call AddItemToStock(shop[2], 'plcl', 5, 5)
            call Buy(2, 'cnob', "far")
            call SetUnitPosition(hero[2], X(2) + 150, Y(2))
            call Buy(2, 'cnob', "near")
            call AddItemToStock(shop[4], 'cnob', 2, 2)
            call Buy(4, 'cnob', "cnob")
            call AddUnitToStock(shop[4], 'nogr', 1, 1)
            call Buy(4, 'nogr', "nogr")
            call AddUnitToStock(shop[4], 'nass', 1, 2)
            call Log(4, "rally " + YN(IssuePointOrder(shop[4], "setrally", X(4), Y(4) + 500)))
            call RemoveUnitFromStock(shop[4], 'nfsp')
        elseif t == 90 then
            call Buy(4, 'cnob', "cnob")
            call RemoveItemFromStock(shop[4], 'cnob')
            call Buy(4, 'cnob', "cnob")
            call Buy(4, 'nass', "nass")
            call AddItemToStock(shop[8], 'cnob', 5, 5)
            call Buy(8, 'cnob', "two")
            call Log(8, "at other " + YN(IssueNeutralTargetOrderById(P(8), shop[8], 'cnob', other[8])))
            call AddItemToAllStock('ciri', 1, 1)
            call Buy(1, 'ciri', "ciri")
            call RemoveItemFromAllStock('ciri')
            call Buy(8, 'ciri', "ciri")
        elseif t == 110 then
            call Buy(4, 'cnob', "cnob")
            call Buy(4, 'nass', "nass")
            call AddUnitToStock(shop[4], 'nfsp', 1, 1)
        elseif t == 150 then
            call SetUnitY(hero[2], Y(2) + 600)
        elseif t == 100 then
            call Log(8, "at hero " + YN(IssueNeutralTargetOrderById(P(8), shop[8], 'cnob', hero[8])))
            call Log(8, "at other " + YN(IssueNeutralTargetOrderById(P(8), shop[8], 'cnob', other[8])))
        endif
    endfunction

    private function Look takes nothing returns nothing
        local integer s = 0
        local integer n
        loop
            exitwhen s == SCENES
            if s < 12 then
                set n = GetPlayerState(P(s), PLAYER_STATE_RESOURCE_GOLD)
                if n != gold[s] then
                    call Log(s, "gold " + I2S(n))
                    set gold[s] = n
                endif
            endif
            if RAbsBJ(GetUnitX(hero[s]) - px[s]) + RAbsBJ(GetUnitY(hero[s]) - py[s]) > 60 then
                call Log(s, "hero at " + Place(s, GetUnitX(hero[s]), GetUnitY(hero[s])))
                if s == 9 then
                    call Log(s, "other at " + Place(s, GetUnitX(other[s]), GetUnitY(other[s])))
                endif
            endif
            set px[s] = GetUnitX(hero[s])
            set py[s] = GetUnitY(hero[s])
            set n = Count(hero[s])
            if n != many[s] then
                call Log(s, "has " + I2S(n))
                set many[s] = n
            endif
            if RAbsBJ(GetWidgetLife(hero[s]) - life[s]) > 3 then
                call Log(s, "life " + R2SW(GetWidgetLife(hero[s]), 0, 0))
            endif
            set life[s] = GetWidgetLife(hero[s])
            set s = s + 1
        endloop
        call Does(R2I(TimerGetElapsed(clock) * 10 + 0.5))
    endfunction

    private function Shop takes integer s, integer id returns nothing
        set shop[s] = CreateUnit(Player(PLAYER_NEUTRAL_PASSIVE), id, X(s), Y(s), 270)
    endfunction

    private function Hero takes integer s, real dx, real dy returns nothing
        set hero[s] = CreateUnit(P(s), 'Hpal', X(s) + dx, Y(s) + dy, 180)
        call UnitAddAbility(hero[s], 'Abun')
        call UnitAddAbility(hero[s], 'Avul')
    endfunction

    private function Dead takes integer s, integer id returns nothing
        call Hero(s, -200, 0)
        set thing[s] = CreateItem(id, X(s), Y(s))
        call UnitAddItem(hero[s], thing[s])
    endfunction

    // Two who could buy: which does.
    private function Two takes integer s, real x, real y, real x2, real y2 returns nothing
        call Shop(s, 'ngme')
        call Hero(s, x, y)
        set other[s] = CreateUnit(P(s), 'Hpal', X(s) + x2, Y(s) + y2, 0)
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        local trigger t = CreateTrigger()
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        loop
            exitwhen i == SCENES
            set logs[i] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(i + 1), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(logs[i], FRAMEPOINT_TOPLEFT, 0.06, 0.55 - 0.02 * i)
            call BlzFrameSetScale(logs[i], 0.5)
            call BlzFrameSetEnable(logs[i], false)
            set said[i] = I2S(i) + ":"
            call BlzFrameSetText(logs[i], said[i])
            if i < 12 then
                call SetPlayerState(Player(i), PLAYER_STATE_RESOURCE_GOLD, 2000)
                call SetPlayerState(Player(i), PLAYER_STATE_RESOURCE_LUMBER, 2000)
                call SetPlayerState(Player(i), PLAYER_STATE_RESOURCE_FOOD_CAP, 100)
                set gold[i] = 2000
            endif
            set i = i + 1
        endloop
        call Shop(0, 'ngme')
        call Hero(0, 250, 0)
        call Shop(1, 'ngme')
        call Hero(1, 250, 0)
        call Hold(hero[1], "rag1", 6)
        call Shop(2, 'ngme')
        call Hero(2, 0, 200)
        set other[2] = CreateUnit(P(2), 'hfoo', X(2) - 250, Y(2), 0)
        set shop[3] = CreateUnit(P(3), 'hvlt', X(3), Y(3), 270)
        call Hero(3, 250, 0)
        call AddItemToStock(shop[2], 'plcl', 3, 3)
        call Shop(4, 'nmer')
        call Hero(4, 250, 0)
        call AddUnitToStock(shop[4], 'nogr', 1, 1)
        call Shop(5, 'ngme')
        call Hero(5, 250, 0)
        call AddItemToStock(shop[5], 'rde1', 2, 3)
        call Shop(6, 'ngme')
        call Hero(6, 0, 600)
        set thing[6] = CreateItem('cnob', X(6), Y(6))
        call UnitAddItem(hero[6], thing[6])
        call Shop(7, 'ngme')
        call Hero(7, 200, 0)
        set other[7] = CreateUnit(P(7), 'Hpal', X(7), Y(7) + 350, 0)
        call Shop(8, 'ngme')
        call Hero(8, 0, 350)
        set other[8] = CreateUnit(P(8), 'Hpal', X(8) + 300, Y(8), 0)
        set shop[9] = CreateUnit(P(9), 'htow', X(9), Y(9) + 450, 270)
        call Hero(9, 0, -300)
        set other[9] = CreateUnit(P(9), 'hfoo', X(9) + 150, Y(9) - 300, 0)
        set thing[9] = CreateItem('stwp', X(9), Y(9))
        call UnitAddItem(hero[9], thing[9])
        call Dead(10, 'sand')
        call Dead(11, 'srrc')
        call Dead(12, 'rnec')
        call Dead(13, 'stre')
        call Dead(14, 'skul')
        call Dead(15, 'hlst')
        call Hero(17, 0, 0)
        call Shop(18, 'ngme')
        call Hero(18, 0, 700)
        call Shop(19, 'nmrk')
        call Hero(19, 0, 250)
        call Shop(20, 'ngme')
        call Hero(20, 0, 250)
        call Two(21, 200, 100, 100, -300)
        call Two(22, -150, 0, -300, 0)
        call Two(23, 0, 200, 0, -300)
        call Two(16, 150, 300, 300, 300)
        set i = 0
        loop
            exitwhen i == 144
            call SetPlayerAlliance(Player(i / 12), Player(ModuloInteger(i, 12)), ALLIANCE_PASSIVE, true)
            set i = i + 1
        endloop
        set i = 0
        loop
            exitwhen i == SCENES
            set px[i] = GetUnitX(hero[i])
            set py[i] = GetUnitY(hero[i])
            set life[i] = GetWidgetLife(hero[i])
            set many[i] = Count(hero[i])
            set i = i + 1
        endloop
        set i = 0
        loop
            exitwhen i == 16
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_SELL, null)
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_SELL_ITEM, null)
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_PAWN_ITEM, null)
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_CHANGE_OWNER, null)
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_DROP_ITEM, null)
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_PICKUP_ITEM, null)
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_USE_ITEM, null)
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_SUMMON, null)
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_DEATH, null)
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_ISSUED_ORDER, null)
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_ISSUED_TARGET_ORDER, null)
            call TriggerRegisterPlayerUnitEvent(t, Player(i), EVENT_PLAYER_UNIT_ISSUED_POINT_ORDER, null)
            set i = i + 1
        endloop
        call TriggerAddAction(t, function Told)
        call TimerStart(clock, 1000, false, null)
        call TimerStart(CreateTimer(), 0.1, true, function Look)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
