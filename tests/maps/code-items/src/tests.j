// Items taken, dropped, used: what's told, when, what's left of them and
// what they do, for wc3-rs's Console (editor/src/console.test.rs:
// CODE_ITEMS_TREES). Taken by tests/maps/steps.sh <game> <out> code-items.
// A line a case: what's told in a native is before its answer.

library CodeItems initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer lines = 0
        private real y = 0.55
        private timer clock = CreateTimer()
        private timer steps = CreateTimer()
        private integer at = 0
        private real lasts = 0.5
        private trigger told = CreateTrigger()
        private unit h = null
        private unit m = null
        private unit f = null
        private unit hall = null
        private item i = null
        private item j = null
        private integer does = 0
        private integer does_at = 0
        private integer row = 0
        private code next = null
    endglobals

    private function Line takes string s returns nothing
        set lines = lines + 1
        set logs[lines] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[lines], FRAMEPOINT_TOPLEFT, 0.06, y)
        call BlzFrameSetScale(logs[lines], 0.5)
        call BlzFrameSetEnable(logs[lines], false)
        set said[lines] = s + ":"
        call BlzFrameSetText(logs[lines], said[lines])
        call TimerStart(clock, 1000, false, null)
        set y = y - 0.007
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

    private function Id takes integer id returns string
        local string s = ""
        local integer c
        if id == 0 then
            return "0"
        endif
        loop
            exitwhen id == 0
            set c = ModuloInteger(id, 256)
            if c >= 97 then
                set s = SubString("abcdefghijklmnopqrstuvwxyz", c - 97, c - 96) + s
            elseif c >= 65 then
                set s = SubString("ABCDEFGHIJKLMNOPQRSTUVWXYZ", c - 65, c - 64) + s
            else
                set s = I2S(c - 48) + s
            endif
            set id = id / 256
        endloop
        return s
    endfunction

    private function U takes unit u returns string
        if u == null then
            return "-"
        elseif u == h then
            return "h"
        elseif u == m then
            return "m"
        elseif u == f then
            return "f"
        elseif u == hall then
            return "hall"
        endif
        return "?"
    endfunction

    private function Slot takes unit u, item k returns string
        local integer n = 0
        loop
            exitwhen n == 6
            if k != null and UnitItemInSlot(u, n) == k then
                return I2S(n)
            endif
            set n = n + 1
        endloop
        return "-"
    endfunction

    // An item: its type, its charges, is it one's, in whose slot.
    private function I takes item k returns string
        if k == null then
            return "null"
        endif
        return Id(GetItemTypeId(k)) + "c" + I2S(GetItemCharges(k)) + "own" + Is(IsItemOwned(k)) + "h" + Slot(h, k) + "m" + Slot(m, k)
    endfunction

    private function Where takes item k returns string
        return R2SW(GetItemX(k), 0, 0) + "," + R2SW(GetItemY(k), 0, 0)
    endfunction

    private function Hero takes nothing returns string
        return "[l" + I2S(R2I(GetWidgetLife(h))) + "/" + I2S(R2I(GetUnitState(h, UNIT_STATE_MAX_LIFE))) + " m" + I2S(R2I(GetUnitState(h, UNIT_STATE_MANA))) + " s" + I2S(GetHeroStr(h, false)) + "." + I2S(GetHeroAgi(h, false)) + "." + I2S(GetHeroInt(h, false)) + " x" + I2S(GetHeroXP(h)) + " g" + I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD)) + " w" + I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_LUMBER)) + "]"
    endfunction

    private function Told takes nothing returns nothing
        local integer e = GetHandleId(GetTriggerEventId())
        local unit u = GetTriggerUnit()
        local string t = " t" + R2SW(TimerGetElapsed(clock), 0, 2)
        if e < 41 then
            call Log("<" + I2S(e) + " " + U(u) + " o" + I2S(GetIssuedOrderId()) + " >" + U(GetOrderTargetUnit()) + " " + I(GetOrderTargetItem()) + " " + R2SW(GetOrderPointX(), 0, 0) + t + ">")
        elseif e < 60 then
            call Log("(" + I2S(e) + " " + U(u) + U(GetManipulatingUnit()) + " " + I(GetManipulatedItem()) + " o" + I2S(GetUnitCurrentOrder(u)) + " p" + I2S(GetPlayerId(GetTriggerPlayer())) + t + ")")
        else
            call Log("{" + I2S(e) + " " + U(u) + " " + Id(GetSpellAbilityId()) + " >" + U(GetSpellTargetUnit()) + " " + I(GetSpellTargetItem()) + " " + R2SW(GetSpellTargetX(), 0, 0) + " m" + I(GetManipulatedItem()) + " o" + I2S(GetUnitCurrentOrder(u)) + t + "}")
        endif
        if does_at == e then
            set does_at = 0
            call Log("[")
            if does == 1 then
                call UnitRemoveItem(u, GetManipulatedItem())
            elseif does == 2 then
                call RemoveItem(GetManipulatedItem())
            elseif does == 3 then
                call IssueImmediateOrder(u, "stop")
            endif
            call Log("]")
        endif
    endfunction

    private function Give takes integer id returns item
        local item k
        call DisableTrigger(told)
        set k = UnitAddItemById(h, id)
        call EnableTrigger(told)
        return k
    endfunction

    private function Empty takes unit u returns nothing
        local integer n = 0
        call DisableTrigger(told)
        loop
            exitwhen n == 6
            call RemoveItem(UnitItemInSlot(u, n))
            set n = n + 1
        endloop
        call EnableTrigger(told)
    endfunction

    // As each case finds them: the hero's a new one (what its items'
    // cooldowns were stays with it).
    private function Again takes nothing returns nothing
        call Empty(h)
        call Empty(m)
        call DisableTrigger(told)
        call RemoveUnit(h)
        set h = CreateUnit(Player(0), 'Hpal', 900, 1300, 0)
        call SelectUnit(h, true)
        call SetUnitPosition(m, 1400, 1300)
        call SetUnitPosition(f, 900, 900)
        call SetUnitState(h, UNIT_STATE_LIFE, 100)
        call SetUnitState(h, UNIT_STATE_MANA, 10)
        call EnableTrigger(told)
    endfunction

    private function Count takes nothing returns nothing
        set row = row * 10 + GetItemUserData(GetEnumItem())
    endfunction

    private function Place takes nothing returns nothing
        call Log(I2S(GetItemUserData(GetEnumItem())) + "@" + Where(GetEnumItem()))
    endfunction

    private function NotTwo takes nothing returns boolean
        return GetItemUserData(GetFilterItem()) != 2
    endfunction

    private function First takes nothing returns boolean
        if at == 1 then
            call Line("added")
            set i = CreateItem('phea', 700, 1300)
            call Log(I(i) + Where(i))
            call Log(Is(UnitAddItem(h, i)) + I(i) + Where(i))
            call Log("again " + Is(UnitAddItem(h, i)) + I(i))
            call Log("null " + Is(UnitAddItem(h, null)) + Is(UnitAddItem(null, i)))
        elseif at == 2 then
            call Line("by id")
            set i = UnitAddItemById(h, 'ratf')
            call Log(I(i))
            call Log(Is(UnitAddItemToSlotById(h, 'ratf', 3)) + I(UnitItemInSlot(h, 3)))
            call Log(Is(UnitAddItemToSlotById(h, 'ratf', 3)))
        elseif at == 3 then
            call Line("full")
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            set i = CreateItem('phea', 700, 1300)
            call Log(Is(UnitAddItem(h, i)) + I(i) + Where(i))
            set j = UnitAddItemById(h, 'pman')
            call Log(I(j) + Where(j))
            call RemoveItem(i)
            call RemoveItem(j)
        elseif at == 4 then
            call Line("another's")
            set i = Give('phea')
            call Log(Is(UnitAddItem(m, i)) + I(i))
        elseif at == 5 then
            call Line("removed")
            set i = Give('phea')
            call UnitRemoveItem(h, i)
            call Log(I(i) + Where(i))
            call RemoveItem(i)
            set i = Give('ratf')
            call Log(I(UnitRemoveItemFromSlot(h, 0)) + I(i))
            call Log(I(UnitRemoveItemFromSlot(h, 0)))
            call RemoveItem(i)
            set i = Give('phea')
            call RemoveItem(i)
            call Log("| " + I(i) + I(UnitItemInSlot(h, 0)))
        elseif at == 6 then
            call Line("put")
            set i = Give('phea')
            call SetItemPosition(i, 800, 1250)
            call Log(I(i) + Where(i))
            call RemoveItem(i)
        elseif at == 7 then
            call Line("dropped at a point, near")
            set i = Give('phea')
            call Log(Is(UnitDropItemPoint(h, i, 950, 1300)) + I(i) + Where(i))
        elseif at == 8 then
            call Log(I(i) + Where(i))
            call RemoveItem(i)
            call Line("dropped at a point, far")
            set i = Give('phea')
            set lasts = 2
            call Log(Is(UnitDropItemPoint(h, i, 1300, 1300)) + I(i))
        elseif at == 9 then
            call Log(I(i) + Where(i) + " at " + R2SW(GetUnitX(h), 0, 0))
            call RemoveItem(i)
            call Line("dropped in a slot")
            set i = Give('phea')
            set j = Give('ratf')
            call Log(Is(UnitDropItemSlot(h, i, 1)) + I(i) + I(j))
            call Log(Is(UnitDropItemSlot(h, i, 4)) + I(i) + I(j))
            call Log(Is(UnitDropItemSlot(h, i, 4)) + Is(UnitDropItemSlot(h, i, 7)) + I(i))
        elseif at == 10 then
            call Log(I(i) + I(j))
            call Line("given to one")
            set i = Give('phea')
            set lasts = 3
            call Log(Is(UnitDropItemTarget(h, i, m)) + I(i))
        elseif at == 11 then
            call Log(I(i))
            call Line("given to one with no place")
            set i = Give('phea')
            set lasts = 3
            call Log(Is(UnitDropItemTarget(h, i, f)) + I(i))
        elseif at == 12 then
            call Log(I(i) + Where(i))
            call Line("walked to")
            set i = CreateItem('phea', 1300, 1300)
            set lasts = 2
            call Log(Is(IssueTargetOrder(h, "smart", i)) + I(i))
        elseif at == 13 then
            call Log(I(i) + " at " + R2SW(GetUnitX(h), 0, 0) + " o" + I2S(GetUnitCurrentOrder(h)))
            call Line("walked to, gone")
            set i = CreateItem('phea', 1300, 1300)
            set lasts = 2
            call Log(Is(IssueTargetOrder(h, "smart", i)))
            call RemoveItem(i)
        elseif at == 14 then
            call Log("o" + I2S(GetUnitCurrentOrder(h)) + " at " + R2SW(GetUnitX(h), 0, 0))
            call Line("walked to, full")
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            set i = CreateItem('phea', 1000, 1300)
            call Log(Is(IssueTargetOrder(h, "smart", i)) + " o" + I2S(GetUnitCurrentOrder(h)))
        elseif at == 15 then
            call Log(I(i))
            call RemoveItem(i)
            call Line("walked to by a footman")
            set i = CreateItem('phea', 900, 1000)
            call Log(Is(IssueTargetOrder(f, "smart", i)) + Is(UnitAddItem(f, i)) + I(UnitAddItemById(f, 'phea')))
            call RemoveItem(i)
        elseif at == 16 then
            call Line("a potion")
            set i = Give('phea')
            call Log(Hero())
            call Log(Is(UnitUseItem(h, i)) + I(i) + Hero())
        elseif at == 17 then
            call Log(I(i) + Hero())
            call Line("three of them")
            set i = Give('phea')
            call SetItemCharges(i, 3)
            call Log(Is(UnitUseItem(h, i)) + I(i) + Hero())
            call Log("cools " + Is(UnitUseItem(h, i)) + I(i))
            set j = Give('pman')
            call Log("another " + Is(UnitUseItem(h, j)) + Hero())
        elseif at == 18 then
            call UnitResetCooldown(h)
        elseif at == 19 then
            call Log("ready " + Is(UnitUseItem(h, i)) + I(i))
        elseif at == 20 then
            // (A new one, after another's reset; of its group.)
            call UnitResetCooldown(h)
            set j = Give('phea')
            call Log("new " + Is(UnitUseItem(h, j)))
            set j = Give('pghe')
            call Log("group " + Is(UnitUseItem(h, j)))
        elseif at == 21 then
            call Line("a potion, whole")
            call SetUnitState(h, UNIT_STATE_LIFE, 10000)
            set i = Give('phea')
            call Log(Is(UnitUseItem(h, i)) + I(i))
        elseif at == 22 then
            call Line("a mana potion")
            set i = Give('pman')
            call Log(Is(UnitUseItem(h, i)) + I(i) + Hero())
        elseif at == 23 then
            call Line("moving")
            set i = Give('phea')
            set lasts = 1
            call IssuePointOrder(h, "move", 1300, 1300)
            call Log(Is(UnitUseItem(h, i)) + " o" + I2S(GetUnitCurrentOrder(h)))
        elseif at == 24 then
            call Log("o" + I2S(GetUnitCurrentOrder(h)) + " at " + R2SW(GetUnitX(h), 0, 0))
            call Line("by its order")
            call Give('ratf')
            set i = Give('phea')
            call Log(Is(IssueImmediateOrderById(h, 852009)) + I(i))
            call Log("empty " + Is(IssueImmediateOrderById(h, 852011)))
        elseif at == 25 then
            call Line("no use")
            set i = Give('ratf')
            call Log(Is(UnitUseItem(h, i)))
            set i = CreateItem('phea', 900, 1250)
            call Log("ground " + Is(UnitUseItem(h, i)) + I(i))
            call Log("null " + Is(UnitUseItem(h, null)) + Is(UnitUseItem(null, i)))
            call RemoveItem(i)
        elseif at == 26 then
            call Line("wards")
            set i = Give('whwd')
            set lasts = 2
            call Log(Is(UnitUseItem(h, i)) + I(i))
            call Log(Is(UnitUseItemPoint(h, i, 1100, 1300)) + I(i))
        elseif at == 27 then
            call Log(I(i))
            call Line("wards, far")
            set i = Give('whwd')
            set lasts = 5
            call Log(Is(UnitUseItemPoint(h, i, 1700, 1300)) + I(i))
        elseif at == 28 then
            call Log(I(i) + " at " + R2SW(GetUnitX(h), 0, 0))
            call Line("a shield")
            set i = Give('wlsd')
            set lasts = 3
            call Log(Is(UnitUseItemTarget(h, i, m)) + I(i))
        elseif at == 29 then
            call Log(I(i))
            call Line("a shield on none")
            set i = Give('wlsd')
            call Log(Is(UnitUseItem(h, i)) + Is(UnitUseItemTarget(h, i, null)) + Is(UnitUseItemPoint(h, i, 900, 900)) + I(i))
        else
            return false
        endif
        return true
    endfunction

    // One dropped after another, by a hero there.
    private function Fall takes real x, real y, real facing returns nothing
        local integer n = 0
        local item array k
        call DisableTrigger(told)
        call RemoveUnit(h)
        set h = CreateUnit(Player(0), 'Hpal', x, y, facing)
        call Log("|")
        loop
            exitwhen n == 5
            set k[n] = UnitAddItemById(h, 'ratf')
            call UnitRemoveItem(h, k[n])
            call Log(Where(k[n]))
            set n = n + 1
        endloop
        loop
            exitwhen n == 0
            set n = n - 1
            call RemoveItem(k[n])
        endloop
        call EnableTrigger(told)
    endfunction

    // Found in a rect so far from it each way?
    private function Near takes real a, real b, real c, real d returns nothing
        set row = 0
        call EnumItemsInRect(Rect(450 - a, 1500 - b, 450 + c, 1500 + d), null, function Count)
        call Log(I2S(row))
    endfunction

    private function Second takes nothing returns boolean
        if at == 30 then
            call Line("armour for all")
            set i = Give('spro')
            set lasts = 1
            call Log(Is(UnitUseItem(h, i)) + I(i))
        elseif at == 31 then
            call Line("stopped as it begins")
            set i = Give('whwd')
            set does = 3
            set does_at = 272
            set lasts = 2
            call Log(Is(UnitUseItemPoint(h, i, 1100, 1300)) + I(i))
        elseif at == 32 then
            call Log(I(i))
            call Line("a tome")
            call Log(Hero())
            set i = UnitAddItemById(h, 'tstr')
            call Log(I(i) + Hero())
        elseif at == 33 then
            call Log(I(i))
            call Line("a tome added")
            set i = CreateItem('tin2', 700, 1300)
            call Log(Is(UnitAddItem(h, i)) + I(i) + Hero())
        elseif at == 34 then
            call Log(I(i))
            call Line("tomes")
            call Log(I(UnitAddItemById(h, 'tkno')) + Hero())
            call Log(I(UnitAddItemById(h, 'texp')) + Hero())
            call Log(I(UnitAddItemById(h, 'manh')) + Hero())
            call Log(I(UnitAddItemById(h, 'tpow')) + Hero())
        elseif at == 35 then
            call Line("gold")
            call Log(I(UnitAddItemById(h, 'gold')) + Hero())
            call Log(I(UnitAddItemById(h, 'lmbr')) + Hero())
        elseif at == 36 then
            call Line("runes")
            call Log(I(UnitAddItemById(h, 'rhe2')) + Hero())
            call Log(I(UnitAddItemById(h, 'rman')) + Hero())
            call Log(I(UnitAddItemById(h, 'rres')) + Hero())
        elseif at == 37 then
            call Line("a tome walked to")
            set i = CreateItem('tdex', 1200, 1300)
            set lasts = 2
            call Log(Is(IssueTargetOrder(h, "smart", i)) + I(i))
        elseif at == 38 then
            call Log(I(i) + Hero())
            call Line("a tome, full")
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            call Give('ratf')
            call Log(I(UnitAddItemById(h, 'tstr')) + Hero())
        elseif at == 39 then
            call Line("a footman's rune")
            call Log(I(UnitAddItemById(f, 'rhe2')))
            set i = CreateItem('gold', 900, 1000)
            set lasts = 1
            call Log(Is(IssueTargetOrder(f, "smart", i)))
        elseif at == 40 then
            call Log(I(i) + Hero())
            call RemoveItem(i)
            call Line("removed as it's taken")
            set does = 1
            set does_at = 49
            set i = UnitAddItemById(h, 'phea')
            call Log(I(i))
            call RemoveItem(i)
            set does = 2
            set does_at = 49
            set i = UnitAddItemById(h, 'phea')
            call Log(I(i))
        elseif at == 41 then
            call Line("removed as it's used")
            set i = Give('phea')
            call SetItemCharges(i, 2)
            set does = 2
            set does_at = 50
            call Log(Is(UnitUseItem(h, i)) + I(i) + Hero())
        elseif at == 42 then
            call Line("not to be dropped")
            set i = Give('phea')
            call SetItemDroppable(i, false)
            call Log(Is(UnitDropItemPoint(h, i, 900, 1300)) + Is(UnitDropItemTarget(h, i, m)) + Is(UnitDropItemSlot(h, i, 2)) + I(i))
            call UnitRemoveItem(h, i)
            call Log(I(i))
            call RemoveItem(i)
        elseif at == 43 then
            call Line("what they are")
            set i = CreateItem('phea', 700, 1300)
            set j = CreateItem('tstr', 750, 1300)
            call Log(Is(IsItemOwned(i)) + Is(IsItemPowerup(i)) + Is(IsItemSellable(i)) + Is(IsItemPawnable(i)) + Is(IsItemVisible(i)) + Is(IsItemInvulnerable(i)) + I2S(GetItemLevel(i)) + I2S(GetHandleId(GetItemType(i))) + I2S(GetPlayerId(GetItemPlayer(i))) + " " + I2S(GetItemUserData(i)) + " " + R2S(GetWidgetLife(i)))
            call Log(Is(IsItemPowerup(j)) + Is(IsItemSellable(j)) + Is(IsItemPawnable(j)) + I2S(GetItemLevel(j)) + I2S(GetHandleId(GetItemType(j))) + " " + Is(IsItemIdPowerup('tstr')) + Is(IsItemIdPowerup('phea')) + Is(IsItemIdSellable('phea')) + Is(IsItemIdPawnable('phea')) + Is(IsItemIdPowerup('hfoo')))
            call SetItemPlayer(i, Player(3), false)
            call SetItemUserData(i, 77)
            call SetItemVisible(i, false)
            call SetItemInvulnerable(i, true)
            call SetItemPawnable(i, false)
            call Log(I2S(GetPlayerId(GetItemPlayer(i))) + " " + I2S(GetItemUserData(i)) + Is(IsItemVisible(i)) + Is(IsItemInvulnerable(i)) + Is(IsItemPawnable(i)))
            call Log("added " + Is(UnitAddItem(h, i)) + I2S(GetPlayerId(GetItemPlayer(i))) + Is(IsItemVisible(i)) + Where(i))
            call SetItemCharges(i, -3)
            call Log(I2S(GetItemCharges(i)))
            call SetItemCharges(i, 0)
            call SetUnitState(h, UNIT_STATE_LIFE, 100)
            call Log(I(i) + Is(UnitUseItem(h, i)) + I(i))
            call Log("null " + I(null) + Id(GetItemTypeId(null)) + I2S(GetItemLevel(null)) + Is(IsItemOwned(null)) + Is(GetItemPlayer(null) == null) + Is(IsItemVisible(null)) + I2S(GetHandleId(GetItemType(null))) + I2S(GetItemUserData(null)))
            call RemoveItem(i)
            call Log("gone " + I(i) + I2S(GetItemLevel(i)) + Is(IsItemVisible(i)) + I2S(GetItemUserData(i)) + Where(i))
            call RemoveItem(j)
        elseif at == 44 then
            call Line("in a rect")
            call DisableTrigger(told)
            set j = CreateItem('phea', 500, 1700)
            call SetItemUserData(j, 1)
            set j = CreateItem('phea', 400, 1600)
            call SetItemUserData(j, 2)
            set j = CreateItem('phea', 600, 1650)
            call SetItemUserData(j, 3)
            set j = CreateItem('phea', 450, 1500)
            call SetItemUserData(j, 4)
            set j = CreateItem('phea', 450, 1550)
            call SetItemUserData(j, 5)
            call SetItemVisible(j, false)
            set j = Give('phea')
            call SetItemUserData(j, 6)
            call EnumItemsInRect(Rect(300, 1400, 700, 1800), null, function Place)
            call SetUnitPosition(h, 500, 1600)
            set row = 0
            call EnumItemsInRect(Rect(300, 1400, 700, 1800), null, function Count)
            call Log(I2S(row))
            set row = 0
            call EnumItemsInRect(Rect(300, 1400, 700, 1800), Filter(function NotTwo), function Count)
            call Log(I2S(row))
            set row = 0
            call EnumItemsInRect(Rect(450, 1500, 500, 1700), null, function Count)
            call Log(I2S(row))
            set row = 0
            call EnumItemsInRect(Rect(440, 1490, 510, 1710), null, function Count)
            call Log(I2S(row))
            // (Alone, where it is: how near a side it may be.)
            call SetItemPosition(j, 450, 1500)
            call Log(Where(j))
            call Near(1, 1, 99, 99)
            call Near(0, 0, 99, 99)
            call Near(99, 99, 0, 0)
            call Near(99, 99, 1, 1)
            call Near(16, 16, 99, 99)
            call Near(32, 32, 99, 99)
            call Near(99, 99, 16, 16)
            call Near(99, 99, 31, 31)
            call Near(99, 99, 32, 32)
            call Near(99, 99, 33, 33)
            call Near(64, 64, 64, 64)
            call EnableTrigger(told)
        elseif at == 45 then
            call Line("with the dead")
            set i = Give('phea')
            set j = Give('ratf')
            call KillUnit(h)
            call Log(I(i) + I(j) + Is(UnitUseItem(h, i)) + Is(UnitAddItem(h, CreateItem('phea', 700, 1300))) + I(UnitAddItemById(h, 'ratf')))
            call UnitRemoveItem(h, j)
            call Log(I(j) + Where(j))
            call ReviveHero(h, 900, 1300, false)
            call Log(I(i))
        elseif at == 46 then
            call Line("to the town")
            set i = Give('stwp')
            set lasts = 7
            call Log(Is(UnitUseItem(h, i)) + I(i))
            call Log(Is(UnitUseItemTarget(h, i, hall)) + I(i))
        elseif at == 47 then
            call Log(I(i) + " at " + R2SW(GetUnitX(h), 0, 0) + "," + R2SW(GetUnitY(h), 0, 0))
            call Line("where they fall")
            call Fall(900, 1300, 0)
            call Fall(905, 1290, 90)
            call Fall(640, 1408, 0)
        elseif at == 48 then
            call Line("paused")
            set i = Give('phea')
            set j = Give('whwd')
            call DisableTrigger(told)
            call PauseUnit(h, true)
            call EnableTrigger(told)
            call Log(Is(UnitUseItem(h, i)) + Is(UnitUseItemPoint(h, j, 1000, 1300)) + Is(UnitDropItemPoint(h, i, 950, 1300)) + Is(UnitDropItemSlot(h, i, 3)) + I(i))
            call Log(I(UnitAddItemById(h, 'ratf')))
            call PauseUnit(h, false)
        elseif at == 49 then
            call Line("walks, uses one, walks")
            set i = Give('phea')
            set j = Give('whwd')
            call IssuePointOrder(h, "move", 1300, 1300)
            call Log(Is(UnitUseItem(h, i)) + " o" + I2S(GetUnitCurrentOrder(h)))
            call Log(Is(UnitUseItemPoint(h, j, 1000, 1300)) + " o" + I2S(GetUnitCurrentOrder(h)))
            set lasts = 2
        elseif at == 50 then
            call Log("o" + I2S(GetUnitCurrentOrder(h)) + " at " + R2SW(GetUnitX(h), 0, 0))
            call Line("the player's")
            call SetCameraPosition(1100, 1300)
            call Give('phea')
            call Give('whwd')
            call Give('wlsd')
            call Give('ratf')
            set lasts = 20
        elseif at == 51 then
            call Log("o" + I2S(GetUnitCurrentOrder(h)) + " at " + R2SW(GetUnitX(h), 0, 0) + " " + I(UnitItemInSlot(h, 0)) + I(UnitItemInSlot(h, 1)) + I(UnitItemInSlot(h, 2)) + I(UnitItemInSlot(h, 3)) + I(UnitItemInSlot(h, 4)) + I(UnitItemInSlot(h, 5)))
            call BlzFrameSetText(step, "end")
            return false
        endif
        return true
    endfunction

    private function Case takes nothing returns nothing
        // (It's healed as it waited.)
        if GetWidgetLife(h) > 0 then
            call SetUnitState(h, UNIT_STATE_LIFE, 100)
            call SetUnitState(h, UNIT_STATE_MANA, 10)
        endif
        if at < 30 then
            call First()
        elseif not Second() then
            return
        endif
        call TimerStart(steps, lasts, false, next)
    endfunction

    private function Next takes nothing returns nothing
        set at = at + 1
        set lasts = 0.5
        if not (at == 18 or at == 19 or at == 20 or at == 8 or at == 9 or (at > 9 and at < 16) or at == 17 or at == 24 or at == 27 or at == 28 or at == 29 or at == 32 or at == 33 or at == 34 or at == 38 or at == 40 or at == 47 or at == 51) then
            call Again()
        endif
        call TimerStart(steps, 0.5, false, function Case)
    endfunction

    private function Make takes nothing returns nothing
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetText(step, "items-1")
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        call TriggerAddAction(told, function Told)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_ORDER)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_POINT_ORDER)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_TARGET_ORDER)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_DROP_ITEM)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_PICKUP_ITEM)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_USE_ITEM)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_CHANNEL)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_CAST)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_EFFECT)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_FINISH)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_ENDCAST)
        set h = CreateUnit(Player(0), 'Hpal', 900, 1300, 0)
        set m = CreateUnit(Player(0), 'Hamg', 1400, 1300, 180)
        set f = CreateUnit(Player(0), 'hfoo', 900, 900, 0)
        set hall = CreateUnit(Player(0), 'htow', 1536, -1024, 270)
        call SelectUnit(h, true)
        set next = function Next
        call TimerStart(steps, 1, false, function Next)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
