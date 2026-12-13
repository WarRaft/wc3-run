// Locations, rects and regions: what each native makes of them, of none,
// of one removed, for wc3-rs's Console (editor/src/console.test.rs:
// CODE_PLACES_TREES). Taken by tests/maps/steps.sh <game> <out> code-places.

library CodePlaces initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer lines = 0
        private real y = 0.55
        private trigger told = CreateTrigger()
        private hashtable kept = InitHashtable()
        private unit paladin = null
        private unit archmage = null
        private unit foot = null
        private integer at = 0
        private unit late = null
        private unit array mixed
    endglobals

    private function Line takes string s returns nothing
        set lines = lines + 1
        set logs[lines] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[lines], FRAMEPOINT_TOPLEFT, 0.06, y)
        call BlzFrameSetScale(logs[lines], 0.6)
        call BlzFrameSetEnable(logs[lines], false)
        set said[lines] = s
        call BlzFrameSetText(logs[lines], s)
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

    private function P takes location l returns string
        if l == null then
            return "null"
        endif
        return R2S(GetLocationX(l)) + "," + R2S(GetLocationY(l))
    endfunction

    private function B takes rect r returns string
        if r == null then
            return "null"
        endif
        return R2S(GetRectMinX(r)) + "," + R2S(GetRectMinY(r)) + "," + R2S(GetRectMaxX(r)) + "," + R2S(GetRectMaxY(r)) + "c" + R2S(GetRectCenterX(r)) + "," + R2S(GetRectCenterY(r))
    endfunction

    private function W takes unit u returns string
        if u == null then
            return "null"
        endif
        return R2S(GetUnitX(u)) + "," + R2S(GetUnitY(u)) + "f" + R2S(GetUnitFacing(u))
    endfunction

    private function Points takes nothing returns nothing
        local location l = Location(100.25, -50.5)
        local location m = Location(100.25, -50.5)
        local location n = null
        call Line("points")
        call Log(P(l) + " " + Is(l == m) + Is(l == l) + Is(l == null) + Is(n == null))
        call Log("n" + R2S(GetLocationX(n)) + "," + R2S(GetLocationY(n)) + "," + R2S(GetLocationZ(n)))
        call MoveLocation(l, 7.1, 99999)
        call MoveLocation(n, 7, 8)
        call Log(P(l) + " " + P(m))
        call RemoveLocation(l)
        call Log("gone " + P(l) + " " + Is(l == null))
        call RemoveLocation(l)
        call RemoveLocation(n)
        call MoveLocation(l, 1, 2)
        call Log("again " + P(l))
        call RemoveLocation(m)
        set m = null
        call Log("out " + P(GetOrderPointLoc()) + " " + P(GetSpellTargetLoc()))
    endfunction

    private function Heights takes nothing returns nothing
        local integer i = 0
        local location l = Location(0, 0)
        call Line("heights")
        loop
            exitwhen i == 18
            call MoveLocation(l, -1900 + i * 77, 720 + i * 61)
            call Log(R2S(GetLocationZ(l)))
            set i = i + 1
        endloop
        call MoveLocation(l, 99999, 99999)
        call Log("far " + R2S(GetLocationZ(l)))
        call MoveLocation(l, -1280, 1280)
        call Log("on a corner " + R2S(GetLocationZ(l)))
        call MoveLocation(l, -1216, 1344)
        call Log("in a middle " + R2S(GetLocationZ(l)))
        call MoveLocation(l, -1250, 1290)
        call Log(R2S(GetLocationZ(l)))
        call MoveLocation(l, -1160, 1400)
        call Log(R2S(GetLocationZ(l)))
        call RemoveLocation(l)
    endfunction

    private function Rects takes nothing returns nothing
        local rect r = Rect(10, 20, -30, -40)
        local rect n = null
        local location a = Location(50, 60)
        local location b = Location(-70, 80)
        call Line("rects")
        call Log(B(r))
        call SetRect(r, 1.5, 2.5, 11.5, 22.5)
        call Log(B(r))
        call MoveRectTo(r, 100, 200)
        call Log(B(r))
        call MoveRectToLoc(r, b)
        call Log(B(r))
        call SetRectFromLoc(r, a, b)
        call Log(B(r))
        call RemoveRect(r)
        call Log("gone " + B(r))
        set r = RectFromLoc(a, b)
        call Log("of " + B(r))
        set r = RectFromLoc(null, b)
        call Log("of null " + B(r))
        call Log("n" + R2S(GetRectMinX(n)) + "," + R2S(GetRectCenterY(n)))
        call Line("bounds")
        call Log(B(GetWorldBounds()) + " " + Is(GetWorldBounds() == GetWorldBounds()))
        call Log("play " + B(bj_mapInitialPlayableArea) + " cam " + B(bj_mapInitialCameraBounds))
        call Log("start " + P(GetStartLocationLoc(0)) + " " + P(GetStartLocationLoc(1)) + " " + P(GetStartLocationLoc(20)) + " " + P(GetPlayerStartLocationLoc(Player(0))))
        call Log("regions " + B(gg_rct_Place_000) + " " + B(gg_rct_Far_one))
        call Log("center " + P(GetRectCenter(gg_rct_Place_000)) + " " + P(GetRectCenter(null)))
    endfunction

    private function Maths takes nothing returns nothing
        local location a = Location(50, 60)
        local location b = Location(-70, 80)
        call Line("maths")
        call Log(P(PolarProjectionBJ(a, 256, 30)) + " " + P(PolarProjectionBJ(a, 100, -135)))
        call Log(R2S(AngleBetweenPoints(a, b)) + " " + R2S(AngleBetweenPoints(b, a)) + " " + R2S(DistanceBetweenPoints(a, b)) + " " + P(OffsetLocation(a, 1, -2)))
        call Log(Is(RectContainsCoords(gg_rct_Place_000, -512, 320)) + Is(RectContainsCoords(gg_rct_Place_000, -127, 0)) + Is(RectContainsLoc(gg_rct_Place_000, a)))
        call Log(R2S(Sin(1)) + " " + R2S(Cos(1)) + " " + R2S(Tan(1)) + " " + R2S(Asin(0.5)) + " " + R2S(Acos(0.5)) + " " + R2S(Atan(2)) + " " + R2S(Atan2(-1, -1)) + " " + R2S(Atan2(0, 0)))
        call Log(R2S(Asin(2)) + " " + R2S(Acos(-2)) + " " + R2S(SquareRoot(2)) + " " + R2S(SquareRoot(-2)) + " " + R2S(Pow(2, 0.5)) + " " + R2S(Pow(-2, 2)) + " " + R2S(Pow(-2, 0.5)) + " " + R2S(Pow(0, -1)) + " " + R2S(Pow(0, 0)))
        call Log(R2S(Deg2Rad(180)) + " " + R2S(Rad2Deg(1)) + " " + R2S(SinBJ(30)) + " " + R2S(Atan2BJ(1, 1)) + " " + R2S(ModuloReal(-7.5, 2)) + " " + R2S(RAbsBJ(-3)))
        call Log(I2S(S2I("12abc")) + " " + I2S(S2I("-7")) + " " + I2S(S2I("x")) + " " + I2S(S2I(" 5")) + " " + I2S(S2I("3.9")) + " " + R2S(S2R("2.5x")) + " " + R2S(S2R("-.5")) + " " + R2S(S2R("")) + " " + R2S(S2R("1e2")))
        call Log("[" + SubString("abcdef", 1, 3) + "][" + SubString("abc", 2, 9) + "][" + SubString("abc", 5, 6) + "][" + SubString("abc", 2, 1) + "][" + StringCase("aBc", true) + StringCase("aBc", false) + "]")
        call Log(I2S(GetRandomInt(3, 3)) + " " + R2S(GetRandomReal(5, 5)) + " " + P(GetRandomLocInRect(Rect(9, 9, 9, 9))))
    endfunction

    private function Gone takes nothing returns nothing
        call RemoveUnit(GetEnumUnit())
    endfunction

    private function Units takes nothing returns nothing
        local location a = Location(1000, 1500)
        local location b = Location(1300, -1200)
        local location n = null
        local unit u = CreateUnitAtLoc(Player(0), 'hfoo', a, 90)
        local unit v
        local unit hall = CreateUnit(Player(0), 'htow', 1536, 512, 270)
        local item i
        call Line("units")
        call Log(W(u) + " " + P(GetUnitLoc(u)) + " " + P(GetUnitLoc(null)) + " " + Is(GetUnitLoc(u) == GetUnitLoc(u)))
        set v = CreateUnitAtLoc(Player(0), 'hfoo', n, 0)
        call Log("at null " + W(v))
        call RemoveUnit(v)
        call Log("removed " + P(GetUnitLoc(v)))
        call SetUnitPositionLoc(u, b)
        call Log("put " + W(u))
        call SetUnitPositionLoc(u, n)
        call Log("put at null " + W(u))
        call SetUnitPositionLocFacingBJ(u, b, 45)
        call Log("turned " + W(u))
        call KillUnit(u)
        call Log("dead " + P(GetUnitLoc(u)))
        call Log("rally " + P(GetUnitRallyPoint(hall)) + " " + P(GetUnitRallyPoint(u)) + " " + P(GetUnitRallyPoint(null)))
        call Log(Is(IssuePointOrderLoc(hall, "setrally", a)) + P(GetUnitRallyPoint(hall)))
        call Log(Is(IssueTargetOrder(hall, "setrally", foot)) + P(GetUnitRallyPoint(hall)) + Is(GetUnitRallyUnit(hall) == foot))
        call Log(Is(IssueTargetOrder(hall, "setrally", hall)) + P(GetUnitRallyPoint(hall)) + Is(GetUnitRallyUnit(hall) == hall))
        call Line("made")
        set v = CreateUnitAtLocSaveLast(Player(0), 'hfoo', b, 12)
        call Log(W(v) + Is(v == GetLastCreatedUnit()))
        call RemoveUnit(v)
        call CreateNUnitsAtLoc(2, 'hfoo', Player(0), a, bj_UNIT_FACING)
        call Log(I2S(CountUnitsInGroup(GetLastCreatedGroup())) + " " + W(FirstOfGroup(GetLastCreatedGroup())))
        call ForGroupBJ(GetLastCreatedGroup(), function Gone)
        call KillUnit(archmage)
        call Log("hero " + Is(ReviveHeroLoc(archmage, n, false)) + W(archmage))
        call Log("hero " + Is(ReviveHeroLoc(archmage, b, false)) + W(archmage) + Is(ReviveHeroLoc(archmage, b, false)))
        set i = CreateItemLoc('ratf', a)
        call Log("item " + R2S(GetItemX(i)) + "," + R2S(GetItemY(i)) + " " + P(GetItemLoc(i)))
        call RemoveItem(i)
        call RemoveUnit(hall)
    endfunction

    private function Near takes unit u, real r returns string
        local location l = Location(0, 1000)
        local group g = CreateGroup()
        local string s = Is(IsUnitInRangeLoc(u, l, r)) + Is(IsUnitInRangeXY(u, 0, 1000, r))
        call GroupEnumUnitsInRangeOfLoc(g, l, r, null)
        set s = s + Is(IsUnitInGroup(u, g))
        call RemoveLocation(l)
        call DestroyGroup(g)
        return I2S(R2I(r)) + ":" + s
    endfunction

    private function InRect takes unit u, real x, real y returns string
        local rect r = Rect(x - 50, y - 50, x, y)
        local group g = CreateGroup()
        local string s
        call GroupEnumUnitsInRect(g, r, null)
        set s = Is(IsUnitInGroup(u, g)) + Is(RectContainsUnit(r, u))
        call RemoveRect(r)
        call DestroyGroup(g)
        return s
    endfunction

    private function Order takes group g returns string
        local string s = ""
        local unit u
        loop
            set u = FirstOfGroup(g)
            exitwhen u == null
            set s = s + I2S(GetUnitUserData(u))
            call GroupRemoveUnit(g, u)
        endloop
        return s
    endfunction

    private function Ranges takes nothing returns nothing
        local unit u = CreateUnit(Player(0), 'hfoo', 100, 1000, 0)
        local unit array v
        local group g = CreateGroup()
        local rect r = Rect(-200, 800, 300, 1300)
        local integer i = 0
        call Line("ranges")
        call SetUnitX(u, 100)
        call SetUnitY(u, 1000)
        call Log(Near(u, 60) + " " + Near(u, 68) + " " + Near(u, 70) + " " + Near(u, 99) + " " + Near(u, 100) + " " + Near(u, 101) + " " + Near(u, 0))
        call Log("null " + Is(IsUnitInRangeLoc(u, null, 500)) + Is(IsUnitInRangeLoc(null, null, 500)))
        call Log("rect " + InRect(u, 99, 1000) + " " + InRect(u, 100, 1000) + " " + InRect(u, 101, 1001) + " " + InRect(u, 150, 1050) + " " + InRect(u, 151, 1051) + " " + InRect(u, 149, 1049))
        call RemoveUnit(u)
        loop
            exitwhen i == 6
            set v[i] = CreateUnit(Player(0), 'hfoo', -100 + 130 * ModuloInteger(i * 2, 3), 1200 - 110 * ModuloInteger(i * 5, 4), 0)
            call SetUnitUserData(v[i], i)
            set i = i + 1
        endloop
        call GroupEnumUnitsInRect(g, r, null)
        call Log("in " + Order(g))
        call GroupEnumUnitsInRectCounted(g, r, null, 3)
        call Log("three " + Order(g))
        call GroupEnumUnitsInRangeOfLoc(g, Location(50, 1050), 400, null)
        call Log("near " + Order(g))
        call GroupEnumUnitsInRangeOfLocCounted(g, Location(50, 1050), 400, null, 2)
        call Log("two " + Order(g))
        call GroupEnumUnitsInRangeOfLoc(g, null, 400, null)
        call Log("of null [" + Order(g) + "]")
        call GroupEnumUnitsInRect(g, null, null)
        call Log("[" + Order(g) + "]")
        call Log("all " + I2S(CountUnitsInGroup(GetUnitsInRangeOfLocAll(400, Location(50, 1050)))) + I2S(CountUnitsInGroup(GetUnitsInRectAll(r))) + I2S(CountUnitsInGroup(GetUnitsInRectOfPlayer(r, Player(1)))))
        set i = 0
        loop
            exitwhen i == 6
            call RemoveUnit(v[i])
            set i = i + 1
        endloop
    endfunction

    private function In takes region g, real a returns string
        return Is(IsPointInRegion(g, a, 16)) + Is(IsPointInRegion(g, 16, a))
    endfunction

    private function Across takes region g returns string
        return In(g, -33) + " " + In(g, -32) + " " + In(g, -1) + " " + In(g, 0) + " " + In(g, 31) + " " + In(g, 32) + " " + In(g, 63) + " " + In(g, 64) + " " + In(g, 65) + " " + In(g, 95) + " " + In(g, 96) + " " + In(g, 97)
    endfunction

    private function Regions takes nothing returns nothing
        local region g = CreateRegion()
        local location l = Location(330, 340)
        call Line("cells")
        call Log(Across(g))
        call RegionAddRect(g, Rect(0, 0, 64, 64))
        call Log(Across(g))
        call RegionClearRect(g, Rect(0, 0, 64, 64))
        call Log("cleared " + Across(g))
        call RegionAddRect(g, Rect(10, 10, 70, 70))
        call Log("off " + Across(g))
        call RegionAddCellAtLoc(g, l)
        call Log("cell " + Is(IsLocationInRegion(g, l)) + Is(IsPointInRegion(g, 320, 320)) + Is(IsPointInRegion(g, 351, 351)) + Is(IsPointInRegion(g, 352, 340)) + Is(IsPointInRegion(g, 319, 340)))
        call RegionClearCellAtLoc(g, l)
        call Log(Is(IsLocationInRegion(g, l)) + Is(IsLocationInRegion(g, null)) + Is(IsLocationInRegion(null, l)))
        call RegionAddRect(g, gg_rct_Far_one)
        call Log("foot " + Is(IsUnitInRegion(g, foot)) + Is(IsUnitInRegion(g, null)))
        call RemoveRegion(g)
        call Log("gone " + Is(IsPointInRegion(g, 16, 16)))
    endfunction

    private function Saved takes nothing returns nothing
        local location l = Location(3, 4)
        local rect r = Rect(1, 2, 3, 4)
        call Line("saved")
        call Log(Is(SaveLocationHandle(kept, 1, 1, l)) + P(LoadLocationHandle(kept, 1, 1)) + Is(LoadLocationHandle(kept, 1, 1) == l) + P(LoadLocationHandle(kept, 1, 2)))
        call Log(Is(SaveRectHandle(kept, 1, 3, r)) + B(LoadRectHandle(kept, 1, 3)) + " " + P(LoadLocationHandle(kept, 1, 3)))
        call RemoveLocation(l)
        call Log("gone " + P(LoadLocationHandle(kept, 1, 1)) + Is(HaveSavedHandle(kept, 1, 1)))
    endfunction

    // The last edge of a wide rect that still has the unit, from it.
    private function Edge takes unit u, real x, real y, integer side returns string
        local real d = -80
        local real first = 999
        local real last = 999
        local rect r = Rect(0, 0, 0, 0)
        local group g = CreateGroup()
        loop
            exitwhen d > 80
            if side == 0 then
                call SetRect(r, x + d, y - 300, x + 300, y + 300)
            elseif side == 1 then
                call SetRect(r, x - 300, y + d, x + 300, y + 300)
            elseif side == 2 then
                call SetRect(r, x - 300, y - 300, x + d, y + 300)
            else
                call SetRect(r, x - 300, y - 300, x + 300, y + d)
            endif
            call GroupEnumUnitsInRect(g, r, null)
            if IsUnitInGroup(u, g) then
                if first == 999 then
                    set first = d
                endif
                set last = d
            endif
            set d = d + 1
        endloop
        call RemoveRect(r)
        call DestroyGroup(g)
        return I2S(R2I(first)) + ".." + I2S(R2I(last))
    endfunction

    private function Edges takes real x, real y, integer id returns nothing
        local unit u = CreateUnit(Player(0), id, x, y, 0)
        call SetUnitX(u, x)
        call SetUnitY(u, y)
        call Log(W(u) + ": " + Edge(u, x, y, 0) + " " + Edge(u, x, y, 1) + " " + Edge(u, x, y, 2) + " " + Edge(u, x, y, 3))
        call RemoveUnit(u)
    endfunction

    private function More takes nothing returns nothing
        local unit hall = CreateUnit(Player(0), 'htow', 1536, 512, 270)
        call Mix()
        call Line("order")
        call Cells(false, 0)
        call Cells(true, 0)
        call Line("more")
        call Log("rally " + Is(GetUnitRallyUnit(hall) == hall) + Is(GetUnitRallyUnit(hall) == null) + Is(GetUnitRallyUnit(foot) == null))
        call IssuePointOrder(hall, "setrally", 10, 20)
        call Log(P(GetUnitRallyPoint(hall)) + Is(GetUnitRallyUnit(hall) == null))
        call RemoveUnit(hall)
        call Log("pow " + R2S(Pow(-2, 3)) + " " + R2S(Pow(-2, 1.5)) + " " + R2S(Pow(0, 2)) + " " + R2S(Pow(-2, -1)) + " " + R2S(Pow(-2, -2.5)) + " " + R2S(Pow(2, -1)))
        call Log("[" + SubString("abcdef", 3, 1) + "][" + SubString("abcdef", 0, -1) + "][" + SubString("abcdef", 3, 3) + "][" + SubString("abcdef", 0, 0) + "]")
        call Log(I2S(StringLength("abc")) + R2SW(3.14159, 8, 2) + R2SW(-3.14159, 1, 0) + R2S(0.0005) + " " + R2S(123456.789) + " " + R2S(0.1 + 0.2) + " " + R2S(16777217))
        call Log("w[" + R2SW(-3.14159, 8, 2) + "][" + R2SW(12.5, 0, -1) + "][" + R2SW(7, 4, 0) + "][" + R2SW(2.999, 1, 2) + "][" + R2SW(1.5, 1, 12) + "] " + R2S(S2R(" 5")) + " " + R2S(S2R("+2")))
        call Log("types " + I2S(CountUnitsInGroup(GetUnitsOfTypeIdAll('Hpal'))) + I2S(CountUnitsInGroup(GetUnitsOfPlayerAndTypeId(Player(0), 'hsor'))))
        call Line("edges")
        call Edges(100, 1000, 'hfoo')
        call Edges(64, 992, 'hfoo')
        call Edges(75.5, 1007.25, 'hfoo')
        call Edges(100, 1000, 'Hpal')
        call Edges(100, 1000, 'ohun')
    endfunction

    // A line of them made from its far end: where the order turns (each the
    // first of the next cell).
    private function Cells takes boolean up, real side returns nothing
        local group g = CreateGroup()
        local group all = CreateGroup()
        local unit u
        local integer i = 60
        local integer k
        local integer was = 999
        loop
            exitwhen i < -60
            set u = CreateUnit(Player(0), 'hfoo', 0, 0, 0)
            if up then
                call SetUnitX(u, side)
                call SetUnitY(u, i * 25)
            else
                call SetUnitX(u, i * 25)
                call SetUnitY(u, side)
            endif
            call SetUnitUserData(u, i)
            call GroupAddUnit(all, u)
            set i = i - 1
        endloop
        call GroupEnumUnitsInRange(g, 0, 0, 3000, null)
        loop
            set u = FirstOfGroup(g)
            exitwhen u == null
            call GroupRemoveUnit(g, u)
            if IsUnitInGroup(u, all) then
                set k = GetUnitUserData(u)
                if k > was or was == 999 then
                    call Log(I2S(was * 25) + "|" + I2S(k * 25))
                endif
                set was = k
            endif
        endloop
        call Log("to " + I2S(was * 25) + ";")
        call ForGroup(all, function Gone)
    endfunction

    // The map's own (from 10) among those made since (from 20), in order.
    private function Mixed takes nothing returns string
        local group g = CreateGroup()
        local unit u
        local string s = "["
        call GroupEnumUnitsInRange(g, 0, 0, 3000, null)
        loop
            set u = FirstOfGroup(g)
            exitwhen u == null
            call GroupRemoveUnit(g, u)
            if GetUnitUserData(u) > 9 then
                set s = s + " " + I2S(GetUnitUserData(u))
            endif
        endloop
        call DestroyGroup(g)
        return s + "]"
    endfunction

    private function Mix takes nothing returns nothing
        local integer i = 0
        call SetUnitUserData(gg_unit_hfoo_0002, 10)
        call SetUnitUserData(gg_unit_hsor_0003, 11)
        call SetUnitUserData(gg_unit_htow_0004, 12)
        call SetUnitUserData(gg_unit_hgry_0005, 13)
        call SetUnitUserData(gg_unit_ogru_0006, 14)
        call SetUnitUserData(gg_unit_hpea_0008, 15)
        call SetUnitUserData(gg_unit_ngol_0009, 16)
        loop
            exitwhen i == 3
            set mixed[i] = CreateUnit(Player(0), 'hfoo', 300 - 300 * i, -300 + 200 * i, 0)
            call SetUnitUserData(mixed[i], 20 + i)
            set i = i + 1
        endloop
        call Line("mixed")
        call Log(Mixed())
        call SetUnitX(gg_unit_hfoo_0002, 20)
        call SetUnitY(gg_unit_hfoo_0002, -900)
        call Log(Mixed())
        call SetUnitPosition(gg_unit_hsor_0003, 500, 1000)
        call SetUnitX(mixed[2], -900)
        call SetUnitY(mixed[2], -900)
        call Log(Mixed())
    endfunction

    private function Told takes nothing returns nothing
        local integer e = GetHandleId(GetTriggerEventId())
        if GetTriggerUnit() != paladin and GetTriggerUnit() != archmage then
            return
        endif
        if e > 271 then
            call Log("(" + I2S(e) + " " + P(GetSpellTargetLoc()) + " " + Is(GetSpellTargetLoc() == GetSpellTargetLoc()) + ")")
        else
            call Log("{" + I2S(e) + " " + P(GetOrderPointLoc()) + " " + R2S(GetOrderPointX()) + "}")
        endif
    endfunction

    private function Next takes nothing returns nothing
        local location l
        local group g
        set at = at + 1
        if at == 1 then
            call Line("later")
            call Log(Mixed())
            call IssuePointOrder(gg_unit_ogru_0006, "move", -600, -500)
            set g = CreateGroup()
            call GroupEnumUnitsInRect(g, Rect(-900, 700, 900, 1400), null)
            call Log("rect " + Order(g))
            call GroupEnumUnitsInRange(g, 50, 1050, 400, null)
            call Log("range " + Order(g))
            call GroupEnumUnitsInRectCounted(g, Rect(-900, 700, 900, 1400), null, 3)
            call Log("three " + Order(g))
            call GroupEnumUnitsInRangeCounted(g, 50, 1050, 400, null, 2)
            call Log("two " + Order(g))
            call Line("to a point")
            set l = Location(600, 900)
            call Log(Is(IssuePointOrderLoc(archmage, "move", l)))
            call Log("null " + Is(IssuePointOrderLoc(archmage, "move", null)))
            call RemoveLocation(l)
            call Log("gone " + Is(IssuePointOrderLoc(archmage, "move", l)))
            call Log("by id " + Is(IssuePointOrderByIdLoc(archmage, 851986, Location(300, 900))))
            call Log(Is(IssueImmediateOrder(archmage, "stop")) + Is(IssueTargetOrder(archmage, "move", foot)))
        elseif at == 2 then
            call Line("moved")
            call Log(Mixed())
            call Line("blizzard")
            call SetUnitState(archmage, UNIT_STATE_MANA, 1000)
            call Log(Is(IssuePointOrderLoc(archmage, "blizzard", PolarProjectionBJ(GetUnitLoc(archmage), 300, 0))))
        elseif at == 4 then
            call Line("holybolt")
            call SetWidgetLife(foot, 100)
            call Log(Is(IssueTargetOrder(paladin, "holybolt", foot)))
        elseif at == 5 then
            call Line("divineshield")
            call Log(Is(IssueImmediateOrder(paladin, "divineshield")))
        elseif at == 6 then
            call Line("thunderclap")
            call UnitAddAbility(paladin, 'AHtc')
            call Log(Is(IssueImmediateOrder(paladin, "thunderclap")))
        elseif at == 7 then
            call BlzFrameSetText(step, "end")
            call PauseTimer(GetExpiredTimer())
        endif
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetText(step, "places-1")
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        set foot = CreateUnit(Player(0), 'hfoo', 700, -600, 180)
        set paladin = CreateUnit(Player(0), 'Hpal', 400, -600, 0)
        call SelectHeroSkill(paladin, 'AHhb')
        call SetHeroLevel(paladin, 5, false)
        call SelectHeroSkill(paladin, 'AHds')
        set archmage = CreateUnit(Player(0), 'Hamg', 0, -1000, 0)
        call SelectHeroSkill(archmage, 'AHbz')
        call Points()
        call Heights()
        call Rects()
        call Maths()
        call Units()
        call Ranges()
        call Regions()
        call Saved()
        call More()
        loop
            exitwhen i == 6
            set late = CreateUnit(Player(0), 'hfoo', -100 + 130 * ModuloInteger(i * 2, 3), 1200 - 110 * ModuloInteger(i * 5, 4), 0)
            call SetUnitUserData(late, i)
            set i = i + 1
        endloop
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_ORDER)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_POINT_ORDER)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_TARGET_ORDER)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_CHANNEL)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_EFFECT)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_FINISH)
        call TriggerAddAction(told, function Told)
        call TimerStart(CreateTimer(), 4, true, function Next)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
