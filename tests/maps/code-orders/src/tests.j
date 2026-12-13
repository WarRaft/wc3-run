// Orders the code gives units, as the game takes them, tells them and
// lights them on the command card, for wc3-rs's Console (editor/src/
// console.test.rs: CODE_ORDERS_TREES). Taken by tests/maps/steps.sh <game>
// <out> code-orders.

library CodeOrders initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer lines = 0
        private integer at = 0
        private real y = 0.55
        private unit array u
        private integer on = 0
        private integer shown = -1
        private trigger told = CreateTrigger()
        private timer later = CreateTimer()
        private boolean nest = false
    endglobals

    private function Line takes string s returns nothing
        set lines = lines + 1
        if ModuloInteger(lines, 46) == 1 and lines > 1 then
            set y = 0.55
        endif
        set logs[lines] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[lines], FRAMEPOINT_TOPLEFT, 0.06 + 0.35 * I2R((lines - 1) / 46), y)
        call BlzFrameSetScale(logs[lines], 0.7)
        // (The mouse goes through it, to the ground.)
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
            return "yes"
        endif
        return "no"
    endfunction

    private function Short takes unit w returns string
        local integer i = 0
        loop
            exitwhen i == 12
            if u[i] == w then
                return I2S(i)
            endif
            set i = i + 1
        endloop
        if w == null then
            return "null"
        endif
        return "?"
    endfunction

    private function Order takes integer o returns string
        if o > 900000 then
            return "unit" + I2S(o)
        endif
        return I2S(o) + OrderId2String(o)
    endfunction

    private function Told takes nothing returns nothing
        local string s = "(" + I2S(GetHandleId(GetTriggerEventId())) + " " + Short(GetOrderedUnit()) + Short(GetTriggerUnit()) + " " + Order(GetIssuedOrderId())
        if GetTriggerEventId() == EVENT_PLAYER_UNIT_ISSUED_POINT_ORDER then
            set s = s + " " + I2S(R2I(GetOrderPointX())) + "," + I2S(R2I(GetOrderPointY()))
        elseif GetTriggerEventId() == EVENT_PLAYER_UNIT_ISSUED_TARGET_ORDER then
            set s = s + " >" + Short(GetOrderTargetUnit())
        endif
        call Log(s + " now " + Order(GetUnitCurrentOrder(GetTriggerUnit())) + ")")
        if nest then
            set nest = false
            call Log("[" + Is(IssueImmediateOrder(GetTriggerUnit(), "holdposition")) + Order(GetUnitCurrentOrder(GetTriggerUnit())) + "]")
        endif
    endfunction

    private function Later takes nothing returns nothing
        call Log("later " + Order(GetUnitCurrentOrder(u[on])) + " at " + I2S(R2I(GetUnitX(u[on]))) + "," + I2S(R2I(GetUnitY(u[on]))) + " mana " + I2S(R2I(GetUnitState(u[on], UNIT_STATE_MANA))))
    endfunction

    private function After takes boolean did returns nothing
        call Log(Is(did) + " " + Order(GetUnitCurrentOrder(u[on])))
        call TimerStart(later, 1, false, function Later)
    endfunction

    private function Shown takes integer i returns nothing
        if shown != i then
            call ClearSelection()
            call SelectUnit(u[i], true)
            set shown = i
        endif
    endfunction

    private function GroupPoint takes nothing returns boolean
        local group g = CreateGroup()
        call GroupAddUnit(g, u[0])
        call GroupAddUnit(g, u[1])
        call GroupAddUnit(g, u[8])
        return GroupPointOrder(g, "move", 0, -900)
    endfunction

    // One order, then another (or the unit put elsewhere).
    private function Both takes string first, string second, integer how returns boolean
        call SetUnitState(u[on], UNIT_STATE_MANA, 500)
        if first == "move" then
            call IssuePointOrder(u[on], first, 100, -700)
        else
            call IssueImmediateOrder(u[on], first)
        endif
        if how == 1 then
            call SetUnitPosition(u[on], -250, -500)
            return true
        elseif how == 2 then
            call SetUnitX(u[on], -250)
            return true
        endif
        return IssueImmediateOrder(u[on], second)
    endfunction

    private function Trio takes nothing returns group
        local group g = CreateGroup()
        call GroupAddUnit(g, u[0])
        call GroupAddUnit(g, u[2])
        call GroupAddUnit(g, u[5])
        return g
    endfunction

    private function GroupHold takes nothing returns boolean
        return GroupImmediateOrder(Trio(), "holdposition")
    endfunction

    private function GroupNone takes nothing returns boolean
        return GroupImmediateOrder(Trio(), "divineshield")
    endfunction

    private function KillAndOrder takes nothing returns boolean
        call KillUnit(u[8])
        return IssueImmediateOrder(u[8], "stop")
    endfunction

    private function Pick takes nothing returns nothing
        set at = at + 1
        if at == 1 then
            call Line("1: 0 stop")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "stop"))
        elseif at == 2 then
            call Line("2: 0 holdposition")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "holdposition"))
        elseif at == 3 then
            call Line("3: 0 stop")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "stop"))
        elseif at == 4 then
            call Line("4: 0 move @")
            call Shown(0)
            set on = 0
            call After(IssuePointOrder(u[0], "move", -200, -500))
        elseif at == 5 then
            call Line("5: 0 attack @")
            call Shown(0)
            set on = 0
            call After(IssuePointOrder(u[0], "attack", 0, -500))
        elseif at == 6 then
            call Line("6: 0 patrol @")
            call Shown(0)
            set on = 0
            call After(IssuePointOrder(u[0], "patrol", 300, -500))
        elseif at == 7 then
            call Line("7: 0 smart @")
            call Shown(0)
            set on = 0
            call After(IssuePointOrder(u[0], "smart", 0, -600))
        elseif at == 8 then
            call Line("8: 0 smart>3")
            call Shown(0)
            set on = 0
            call After(IssueTargetOrder(u[0], "smart", u[3]))
        elseif at == 9 then
            call Line("9: 0 move>3")
            call Shown(0)
            set on = 0
            call After(IssueTargetOrder(u[0], "move", u[3]))
        elseif at == 10 then
            call Line("10: 0 attack>3")
            call Shown(0)
            set on = 0
            call After(IssueTargetOrder(u[0], "attack", u[3]))
        elseif at == 11 then
            call Line("11: 0 attack>0")
            call Shown(0)
            set on = 0
            call After(IssueTargetOrder(u[0], "attack", u[0]))
        elseif at == 12 then
            call Line("12: 0 attack>4")
            call Shown(0)
            set on = 0
            call After(IssueTargetOrder(u[0], "attack", u[4]))
        elseif at == 13 then
            call Line("13: 0 holdposition")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "holdposition"))
        elseif at == 14 then
            call Line("14: 0 smart>4")
            call Shown(0)
            set on = 0
            call After(IssueTargetOrder(u[0], "smart", u[4]))
        elseif at == 15 then
            call Line("15: 0 move")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "move"))
        elseif at == 16 then
            call Line("16: 0 bogus")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "bogus"))
        elseif at == 17 then
            call Line("17: 0 ")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], ""))
        elseif at == 18 then
            call Line("18: 0 holylight")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "holylight"))
        elseif at == 19 then
            call Line("19: 0 defend")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "defend"))
        elseif at == 20 then
            call Line("20: 0 stop @")
            call Shown(0)
            set on = 0
            call After(IssuePointOrder(u[0], "stop", 0, 0))
        elseif at == 21 then
            call Line("21: 0 holdposition @")
            call Shown(0)
            set on = 0
            call After(IssuePointOrder(u[0], "holdposition", 0, 0))
        elseif at == 22 then
            call Line("22: 0 id hold")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrderById(u[0], 851993))
        elseif at == 23 then
            call Line("23: 0 id move")
            call Shown(0)
            set on = 0
            call After(IssuePointOrderById(u[0], 851986, -300, -600))
        elseif at == 24 then
            call Line("24: 1 divineshield")
            call Shown(1)
            set on = 1
            call After(IssueImmediateOrder(u[1], "divineshield"))
        elseif at == 25 then
            call Line("25: 1 holylight>0")
            call Shown(1)
            set on = 1
            call After(IssueTargetOrder(u[1], "holylight", u[0]))
        elseif at == 26 then
            call Line("26: 1 holylight>3")
            call Shown(1)
            set on = 1
            call After(IssueTargetOrder(u[1], "holylight", u[3]))
        elseif at == 27 then
            call Line("27: 1 resurrection")
            call Shown(1)
            set on = 1
            call After(IssueImmediateOrder(u[1], "resurrection"))
        elseif at == 28 then
            call Line("28: 2 slowon")
            call Shown(2)
            set on = 2
            call After(IssueImmediateOrder(u[2], "slowon"))
        elseif at == 29 then
            call Line("29: 2 slowoff")
            call Shown(2)
            set on = 2
            call After(IssueImmediateOrder(u[2], "slowoff"))
        elseif at == 30 then
            call Line("30: 2 slow>4")
            call Shown(2)
            set on = 2
            call After(IssueTargetOrder(u[2], "slow", u[4]))
        elseif at == 31 then
            call Line("31: 2 polymorph>4")
            call Shown(2)
            set on = 2
            call After(IssueTargetOrder(u[2], "polymorph", u[4]))
        elseif at == 32 then
            call Line("32: 2 slow>3")
            call Shown(2)
            set on = 2
            call After(IssueTargetOrder(u[2], "slow", u[3]))
        elseif at == 33 then
            call Line("33: 3 repairon")
            call Shown(3)
            set on = 3
            call After(IssueImmediateOrder(u[3], "repairon"))
        elseif at == 34 then
            call Line("34: 3 build hhou")
            call Shown(3)
            set on = 3
            call After(IssueBuildOrder(u[3], "hhou", -700, -300))
        elseif at == 35 then
            call Line("35: 3 build gold")
            call Shown(3)
            set on = 3
            call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD, 5000)
            call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_LUMBER, 5000)
            call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_FOOD_CAP, 100)
            call After(IssueBuildOrderById(u[3], 'hhou', -700, -300))
        elseif at == 36 then
            call Line("36: 3 harvest>6")
            call Shown(3)
            set on = 3
            call After(IssueTargetOrder(u[3], "harvest", gg_unit_ngol_0009))
        elseif at == 37 then
            call Line("37: 3 repair>5")
            call Shown(3)
            set on = 3
            call After(IssueTargetOrder(u[3], "repair", u[5]))
        elseif at == 38 then
            call Line("38: 3 stop")
            call Shown(3)
            set on = 3
            call After(IssueImmediateOrder(u[3], "stop"))
        elseif at == 39 then
            call Line("39: 5 stop")
            call Shown(5)
            set on = 5
            call After(IssueImmediateOrder(u[5], "stop"))
        elseif at == 40 then
            call Line("40: 5 train poor")
            call Shown(5)
            set on = 5
            call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD, 0)
            call After(IssueImmediateOrderById(u[5], 'hpea'))
        elseif at == 41 then
            call Line("41: 5 train")
            call Shown(5)
            set on = 5
            call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD, 5000)
            call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_LUMBER, 5000)
            call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_FOOD_CAP, 100)
            call After(IssueImmediateOrderById(u[5], 'hpea'))
        elseif at == 42 then
            call Line("42: 5 peasant")
            call Shown(5)
            set on = 5
            call After(IssueImmediateOrder(u[5], "peasant"))
        elseif at == 43 then
            call Line("43: 5 hfoo")
            call Shown(5)
            set on = 5
            call After(IssueImmediateOrderById(u[5], 'hfoo'))
        elseif at == 44 then
            call Line("44: 5 setrally @")
            call Shown(5)
            set on = 5
            call After(IssuePointOrder(u[5], "setrally", -300, -800))
        elseif at == 45 then
            call Line("45: 5 setrally>3")
            call Shown(5)
            set on = 5
            call After(IssueTargetOrder(u[5], "setrally", u[3]))
        elseif at == 46 then
            call Line("46: 5 cancel")
            call Shown(5)
            set on = 5
            call After(IssueImmediateOrder(u[5], "cancel"))
        elseif at == 47 then
            call Line("47: 4 holdposition")
            call Shown(4)
            set on = 4
            call After(IssueImmediateOrder(u[4], "holdposition"))
        elseif at == 48 then
            call Line("48: 4 move @")
            call Shown(4)
            set on = 4
            call After(IssuePointOrder(u[4], "move", 600, -300))
        elseif at == 49 then
            call Line("49: group move")
            call Shown(0)
            set on = 0
            call After(GroupPoint())
        elseif at == 50 then
            call Line("50: dead stop")
            call Shown(0)
            set on = 0
            call After(KillAndOrder())
        elseif at == 51 then
            call Line("51: 0 defend researched")
            call Shown(0)
            set on = 0
            call SetPlayerTechResearched(Player(0), 'Rhde', 1)
            call After(IssueImmediateOrder(u[0], "defend"))
        elseif at == 52 then
            call Line("52: 0 defend again")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "defend"))
        elseif at == 53 then
            call Line("53: 0 move defending")
            call Shown(0)
            set on = 0
            call After(IssuePointOrder(u[0], "move", -100, -600))
        elseif at == 54 then
            call Line("54: 0 undefend")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "undefend"))
        elseif at == 55 then
            call Line("55: 0 undefend again")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "undefend"))
        elseif at == 56 then
            call Line("56: 1 holybolt>0 full")
            call Shown(1)
            set on = 1
            call SetHeroLevel(u[1], 10, false)
            call SelectHeroSkill(u[1], 'AHhb')
            call SelectHeroSkill(u[1], 'AHds')
            call SelectHeroSkill(u[1], 'AHre')
            call SetUnitState(u[1], UNIT_STATE_MANA, 500)
            call After(IssueTargetOrder(u[1], "holybolt", u[0]))
        elseif at == 57 then
            call Line("57: 1 holybolt>0 hurt")
            call Shown(1)
            set on = 1
            call SetWidgetLife(u[0], 100)
            call After(IssueTargetOrder(u[1], "holybolt", u[0]))
        elseif at == 58 then
            call Line("58: 1 holybolt>0 cooling")
            call Shown(1)
            set on = 1
            call SetWidgetLife(u[0], 100)
            call After(IssueTargetOrder(u[1], "holybolt", u[0]))
        elseif at == 59 then
            call Line("59: 1 divineshield")
            call Shown(1)
            set on = 1
            call After(IssueImmediateOrder(u[1], "divineshield"))
        elseif at == 60 then
            call Line("60: 1 divineshield again")
            call Shown(1)
            set on = 1
            call After(IssueImmediateOrder(u[1], "divineshield"))
        elseif at == 61 then
            call Line("61: 1 divineshield no mana")
            call Shown(1)
            set on = 1
            call UnitResetCooldown(u[1])
            call SetUnitState(u[1], UNIT_STATE_MANA, 0)
            call After(IssueImmediateOrder(u[1], "divineshield"))
        elseif at == 62 then
            call Line("62: 1 resurrection")
            call Shown(1)
            set on = 1
            call SetUnitState(u[1], UNIT_STATE_MANA, 500)
            call After(IssueImmediateOrder(u[1], "resurrection"))
        elseif at == 63 then
            call Line("63: 2 slowoff")
            call Shown(2)
            set on = 2
            call After(IssueImmediateOrder(u[2], "slowoff"))
        elseif at == 64 then
            call Line("64: 2 slowon")
            call Shown(2)
            set on = 2
            call After(IssueImmediateOrder(u[2], "slowon"))
        elseif at == 65 then
            call Line("65: 2 slowon again")
            call Shown(2)
            set on = 2
            call After(IssueImmediateOrder(u[2], "slowon"))
        elseif at == 66 then
            call Line("66: 2 slowoff too")
            call Shown(2)
            set on = 2
            call After(IssueImmediateOrder(u[2], "slowoff"))
        elseif at == 67 then
            call Line("67: 2 invisibility>0")
            call Shown(2)
            set on = 2
            call After(IssueTargetOrder(u[2], "invisibility", u[0]))
        elseif at == 68 then
            call Line("68: 2 invisibility>0 researched")
            call Shown(2)
            set on = 2
            call SetPlayerTechResearched(Player(0), 'Rhst', 2)
            call After(IssueTargetOrder(u[2], "invisibility", u[0]))
        elseif at == 69 then
            call Line("69: 2 slow>4 enemy")
            call Shown(2)
            set on = 2
            call PauseUnit(u[4], true)
            call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, false)
            call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, false)
            call After(IssueTargetOrder(u[2], "slow", u[4]))
        elseif at == 70 then
            call Line("70: 2 polymorph>4")
            call Shown(2)
            set on = 2
            call After(IssueTargetOrder(u[2], "polymorph", u[4]))
        elseif at == 71 then
            call Line("71: 4 paused")
            call Shown(4)
            set on = 4
            call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, true)
            call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, true)
            call After(IssueImmediateOrder(u[4], "stop"))
        elseif at == 72 then
            call Line("72: 2 stop")
            call Shown(2)
            set on = 2
            call After(IssueImmediateOrder(u[2], "stop"))
        elseif at == 73 then
            call Line("73: 0 smart pt")
            call Shown(0)
            set on = 0
            call After(IssuePointOrder(u[0], "smart", -200, -700))
        elseif at == 74 then
            call Line("74: 0 smart here")
            call Shown(0)
            set on = 0
            call After(IssuePointOrder(u[0], "smart", GetUnitX(u[0]), GetUnitY(u[0])))
        elseif at == 75 then
            call Line("75: 0 move here")
            call Shown(0)
            set on = 0
            call After(IssuePointOrder(u[0], "move", GetUnitX(u[0]), GetUnitY(u[0])))
        elseif at == 76 then
            call Line("76: 0 id 0")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrderById(u[0], 0))
        elseif at == 77 then
            call Line("77: 0 move>0")
            call Shown(0)
            set on = 0
            call After(IssueTargetOrder(u[0], "move", u[0]))
        elseif at == 78 then
            call Line("78: 0 patrol>3")
            call Shown(0)
            set on = 0
            call After(IssueTargetOrder(u[0], "patrol", u[3]))
        elseif at == 79 then
            call Line("79: 0 patrol")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "patrol"))
        elseif at == 80 then
            call Line("80: 0 attack")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "attack"))
        elseif at == 81 then
            call Line("81: 0 smart")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(u[0], "smart"))
        elseif at == 82 then
            call Line("82: 1 smart>item")
            call Shown(1)
            set on = 1
            call After(IssueTargetOrder(u[1], "smart", CreateItem('rst1', GetUnitX(u[1]) + 60, GetUnitY(u[1]))))
        elseif at == 83 then
            call Line("83: 1 useslot")
            call Shown(1)
            set on = 1
            call After(UnitUseItem(u[1], UnitItemInSlot(u[1], 0)))
        elseif at == 84 then
            call Line("84: 1 dropitem")
            call Shown(1)
            set on = 1
            call After(UnitDropItemPoint(u[1], UnitItemInSlot(u[1], 0), 0, 0))
        elseif at == 85 then
            call Line("85: 5 move")
            call Shown(5)
            set on = 5
            call After(IssuePointOrder(u[5], "move", 0, 0))
        elseif at == 86 then
            call Line("86: 5 smart")
            call Shown(5)
            set on = 5
            call After(IssuePointOrder(u[5], "smart", -200, -800))
        elseif at == 87 then
            call Line("87: 5 attack")
            call Shown(5)
            set on = 5
            call After(IssueTargetOrder(u[5], "attack", u[4]))
        elseif at == 88 then
            call Line("88: 5 hold")
            call Shown(5)
            set on = 5
            call After(IssueImmediateOrder(u[5], "holdposition"))
        elseif at == 89 then
            call Line("89: 5 research")
            call Shown(5)
            set on = 5
            call After(IssueImmediateOrderById(u[5], 'Rhpm'))
        elseif at == 90 then
            call Line("90: 5 keep")
            call Shown(5)
            set on = 5
            call After(IssueImmediateOrderById(u[5], 'hkee'))
        elseif at == 91 then
            call Line("91: 5 cancel")
            call Shown(5)
            set on = 5
            call After(IssueImmediateOrderById(u[5], 851976))
        elseif at == 92 then
            call Line("92: 3 smart mine")
            call Shown(3)
            set on = 3
            call After(IssueTargetOrder(u[3], "smart", gg_unit_ngol_0009))
        elseif at == 93 then
            call Line("93: 3 smart hall")
            call Shown(3)
            set on = 3
            call After(IssueTargetOrder(u[3], "smart", u[5]))
        elseif at == 94 then
            call Line("94: 3 militia")
            call Shown(3)
            set on = 3
            call After(IssueImmediateOrder(u[3], "militia"))
        elseif at == 95 then
            call Line("95: 3 militia too")
            call Shown(3)
            set on = 3
            call After(IssueImmediateOrder(u[3], "militia"))
        elseif at == 96 then
            call Line("96: 3 hold")
            call Shown(3)
            set on = 3
            call After(IssueImmediateOrder(u[3], "holdposition"))
        elseif at == 97 then
            call Line("97: nested")
            call Shown(0)
            set on = 0
            set nest = true
            call After(IssuePointOrder(u[0], "move", -300, -300))
        elseif at == 98 then
            call Line("98: null")
            call Shown(0)
            set on = 0
            call After(IssueImmediateOrder(null, "stop"))
        elseif at == 99 then
            call Line("99: group hold")
            call Shown(0)
            set on = 0
            call After(GroupHold())
        elseif at == 100 then
            call Line("100: group slow none")
            call Shown(0)
            set on = 0
            call After(GroupNone())
        elseif at == 101 then
            call Line("101: hold, defend")
            call Shown(0)
            set on = 0
            call After(Both("holdposition", "defend", 0))
        elseif at == 102 then
            call Line("102: move, undefend")
            call Shown(0)
            set on = 0
            call After(Both("move", "undefend", 0))
        elseif at == 103 then
            call Line("103: move, set position")
            call Shown(0)
            set on = 0
            call After(Both("move", "", 1))
        elseif at == 104 then
            call Line("104: move, set x")
            call Shown(0)
            set on = 0
            call After(Both("move", "", 2))
        elseif at == 105 then
            call Line("105: move, divineshield")
            call Shown(1)
            set on = 1
            call After(Both("move", "divineshield", 0))
        elseif at == 106 then
            call Line("106: move, slowon")
            call Shown(2)
            set on = 2
            call After(Both("move", "slowon", 0))
        elseif at == 107 then
            call Line("107: stop, set position")
            call Shown(0)
            set on = 0
            call After(Both("stop", "", 1))
        elseif at == 122 then
            // (Last: the card's in the build menu from it on, other units' too.)
            call Line("122: 3 humanbuild")
            call Shown(3)
            set on = 3
            call After(IssueImmediateOrder(u[3], "humanbuild"))
        elseif at > 122 then
            call BlzFrameSetText(step, "end")
            return
        else
            // The player's (pressed by steps.sh).
            call Line(I2S(at) + ": by hand")
            if at == 107 + 10 then
                call Shown(2)
                set on = 2
            elseif at == 107 + 12 then
                call Shown(5)
                set on = 5
            else
                call Shown(on)
            endif
            call After(true)
        endif
        call BlzFrameSetText(step, "orders-" + I2S(at))
        if at > 107 then
            call TimerStart(CreateTimer(), 4, false, function Pick)
        else
            call TimerStart(CreateTimer(), 2, false, function Pick)
        endif
    endfunction

    private function Make takes nothing returns nothing
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, true)
        call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, true)
        call FogEnable(false)
        call FogMaskEnable(false)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_ORDER)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_POINT_ORDER)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_ISSUED_TARGET_ORDER)
        call TriggerAddAction(told, function Told)
        set u[0] = gg_unit_hfoo_0002
        set u[1] = gg_unit_Hpal_0001
        set u[2] = gg_unit_hsor_0003
        set u[3] = gg_unit_hpea_0008
        set u[4] = gg_unit_ogru_0006
        set u[5] = gg_unit_htow_0004
        set u[8] = CreateUnit(Player(0), 'hfoo', -500, -900, 270)
        call SetUnitState(u[2], UNIT_STATE_MANA, 200)
        call Line("ids: " + I2S(OrderId("move")) + " " + I2S(OrderId("Move")) + " " + I2S(OrderId("bogus")) + " " + I2S(OrderId("")) + " " + I2S(OrderId("hfoo")) + " " + I2S(OrderId("footman")) + " " + I2S(OrderId("peasant")) + " [" + OrderId2String(0) + "] [" + OrderId2String(851986) + "] [" + OrderId2String('hfoo') + "] [" + OrderId2String('hpea') + "]")
        call Log("at first " + Order(GetUnitCurrentOrder(u[0])) + " " + Order(GetUnitCurrentOrder(u[3])) + " " + Order(GetUnitCurrentOrder(u[5])) + " " + Order(GetUnitCurrentOrder(null)))
        call Pick()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
