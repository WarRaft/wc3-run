// What Reforged's natives of queued orders and triggers give, a line each,
// to Logs\wc3run-reforged-orders.txt at 14 s: run on ours and on UjAPI, the
// lines compared. At 2 s it saves itself, its units with orders queued and
// its triggers waiting: loaded, it writes the same lines. At 20 s the game
// ends: its replay does it all once more (tests/maps/reforged.sh).
library OrderTests initializer Init requires Running

    globals
        private string array lines
        private integer count = 0
        private unit array who
        private string array names
        private integer units = 0
        private unit target
        private unit hero
    private unit array shops
    private unit summoner
    private unit given
    private item thing
        private integer issued = 0
        private trigger waits
        private trigger two
        private trigger self
        private trigger parent
        private trigger child
        private string slept = ""
        private unit fighter
        private unit control
        private unit fought
        private unit foughtToo
        private string swings = ""
        private string swingsToo = ""
        private integer ticks = 0
    private real array life
    endglobals

    private function Say takes string what, string value returns nothing
        set lines[count] = what + " [" + value + "]"
        set count = count + 1
    endfunction

    private function B takes boolean b returns string
        if b then
            return "true"
        endif
        return "false"
    endfunction

    // A unit's orders: how many, the current one.
    private function O takes unit u returns string
        return I2S(BlzGetUnitOrderCount(u)) + " " + I2S(GetUnitCurrentOrder(u))
    endfunction

    // Where a unit is, to 32 of the map's (it stops a step sooner or later).
    private function P takes unit u returns string
        return I2S(R2I(GetUnitX(u) / 32.0 + 100.5) - 100) + " " + I2S(R2I(GetUnitY(u) / 32.0 + 100.5) - 100)
    endfunction

    private function Make takes string name, integer id, real x, real y returns unit
        set who[units] = CreateUnit(Player(0), id, x, y, 0.0)
        set names[units] = name
        set units = units + 1
        return who[units - 1]
    endfunction

    private function Moves takes unit u, real x, real y returns nothing
        call Say(" move", B(BlzQueuePointOrderById(u, 851986, x + 200.0, y)) + " " + O(u))
        call Say(" and down", B(BlzQueuePointOrderById(u, 851986, x + 200.0, y - 100.0)) + " " + O(u))
        call Say(" and back", B(BlzQueuePointOrderById(u, 851986, x, y - 100.0)) + " " + O(u))
    endfunction

    private function Issued takes nothing returns nothing
        set issued = issued + 1
    endfunction

    private function Queues takes nothing returns nothing
        local unit u
        local trigger t = CreateTrigger()

        set u = Make("moves", 'hfoo', -1500.0, 1500.0)
        call TriggerRegisterUnitEvent(t, u, EVENT_UNIT_ISSUED_POINT_ORDER)
        call TriggerAddAction(t, function Issued)
        call Say("none", O(u))
        call Moves(u, -1500.0, 1500.0)
        call Say("order events at once", I2S(issued))

        set u = Make("queued after issued", 'hfoo', -1100.0, 1500.0)
        call Say("issued", B(IssuePointOrderById(u, 851986, -900.0, 1500.0)) + " " + O(u))
        call Say("queued", B(BlzQueuePointOrderById(u, 851986, -900.0, 1300.0)) + " " + O(u))

        set u = Make("issued after queued", 'hfoo', -700.0, 1500.0)
        call Moves(u, -700.0, 1500.0)
        call Say("issued", B(IssuePointOrderById(u, 851986, -700.0, 1300.0)) + " " + O(u))

        set u = Make("only the queued cleared", 'hfoo', -300.0, 1500.0)
        call Moves(u, -300.0, 1500.0)
        call BlzUnitClearOrders(u, true)
        call Say("only queued cleared", O(u))

        set u = Make("all cleared", 'hfoo', 100.0, 1500.0)
        call Moves(u, 100.0, 1500.0)
        call BlzUnitClearOrders(u, false)
        call Say("all cleared", O(u))

        set u = Make("stopped, the queue kept", 'hfoo', 500.0, 1500.0)
        call Moves(u, 500.0, 1500.0)
        call BlzUnitForceStopOrder(u, false)
        call Say("stopped", O(u))

        set u = Make("stopped, the queue cleared", 'hfoo', 900.0, 1500.0)
        call Moves(u, 900.0, 1500.0)
        call BlzUnitForceStopOrder(u, true)
        call Say("stopped and cleared", O(u))

        set u = Make("queued after a clear", 'hfoo', -1500.0, 1100.0)
        call Moves(u, -1500.0, 1100.0)
        call BlzUnitClearOrders(u, false)
        call Say("queued after a clear", B(BlzQueuePointOrderById(u, 851986, -1300.0, 1000.0)) + " " + O(u))

        set u = Make("held", 'hfoo', -1100.0, 1100.0)
        call Say("held after a move", B(BlzQueuePointOrderById(u, 851986, -900.0, 1100.0)) + " " + B(BlzQueueImmediateOrderById(u, 851993)) + " " + B(BlzQueuePointOrderById(u, 851986, -900.0, 900.0)) + " " + O(u))

        set u = Make("paused", 'hfoo', -700.0, 1100.0)
        call PauseUnit(u, true)
        call Say("paused", B(BlzQueuePointOrderById(u, 851986, -500.0, 1100.0)) + " " + O(u))
        call BlzUnitForceStopOrder(u, false)
        call Say("paused, stopped", O(u))
        call Say("paused, again", B(BlzQueuePointOrderById(u, 851986, -500.0, 1000.0)) + " " + O(u))
        call PauseUnit(u, false)
        call Say("not paused", O(u))

        set u = Make("dead", 'hfoo', -300.0, 1100.0)
        call KillUnit(u)
        call Say("dead", B(BlzQueuePointOrderById(u, 851986, -100.0, 1100.0)) + " " + O(u))
        call BlzUnitClearOrders(u, false)
        call BlzUnitForceStopOrder(u, true)
        call BlzUnitInterruptAttack(u)

        set u = Make("follows", 'hfoo', 100.0, 1100.0)
        set target = Make("its target", 'hfoo', 400.0, 900.0)
        call Say("move, then follow", B(BlzQueuePointOrderById(u, 851986, 100.0, 1000.0)) + " " + B(BlzQueueTargetOrderById(u, 851971, target)) + " " + O(u))
        call Say("wrong order", B(BlzQueueTargetOrderById(u, 852119, target)) + " " + B(BlzQueueImmediateOrderById(u, 852127)) + " " + B(BlzQueuePointOrderById(u, 852125, 0.0, 0.0)) + " " + B(BlzQueueImmediateOrderById(u, 0)) + " " + O(u))

        set hero = Make("a spell after a move", 'Hmkg', 700.0, 1100.0)
        call SetHeroLevel(hero, 6, false)
        call SelectHeroSkill(hero, 'AHtc')
        call SelectHeroSkill(hero, 'AHtb')
        call SetUnitState(hero, UNIT_STATE_MANA, 200.0)
        call Say("move, clap, move", B(BlzQueuePointOrderById(hero, 851986, 800.0, 1100.0)) + " " + B(BlzQueueImmediateOrderById(hero, 852096)) + " " + B(BlzQueuePointOrderById(hero, 851986, 800.0, 1000.0)) + " " + O(hero))
        set t = null
    endfunction

    private function Items takes unit u returns string
        local string s = ""
        local integer i = 0
        loop
            exitwhen i == 6
            set s = s + I2S(GetItemTypeId(UnitItemInSlot(u, i))) + " "
            set i = i + 1
        endloop
        return s
    endfunction

    private function Instants takes nothing returns nothing
        local unit u = Make("instant orders", 'hfoo', 1300.0, 1100.0)
        call Say("instant point, as issued", B(IssueInstantPointOrderById(u, 851986, 1400.0, 1100.0, target)) + " " + O(u))
        call Say("instant point", B(BlzQueueInstantPointOrderById(u, 851986, 1400.0, 1000.0, target)) + " " + O(u))
        call Say("instant target, as issued", B(IssueInstantTargetOrderById(u, 851971, target, target)) + " " + O(u))
        call Say("instant target", B(BlzQueueInstantTargetOrderById(u, 851971, target, target)) + " " + O(u))
        call Say("instant target, null", B(BlzQueueInstantTargetOrderById(u, 851971, null, target)) + " " + B(BlzQueueInstantTargetOrderById(u, 851971, target, null)) + " " + B(BlzQueueInstantPointOrderById(u, 851986, 0.0, 0.0, null)))
        call BlzUnitClearOrders(u, false)
        // An item put down and one given: the game's instant orders.
        set u = Make("gives", 'Hpal', 1300.0, 800.0)
        set given = Make("is given", 'Hpal', 1300.0, 500.0)
        set thing = CreateItem('cnob', 1300.0, 800.0)
        call UnitAddItem(u, thing)
        call UnitAddItem(u, CreateItem('gcel', 1300.0, 800.0))
        call Say("move, put down, give", B(BlzQueuePointOrderById(u, 851986, 1400.0, 800.0)) + " " + B(BlzQueueInstantPointOrderById(u, 852001, 1450.0, 650.0, thing)) + " " + B(BlzQueueInstantTargetOrderById(u, 852001, given, UnitItemInSlot(u, 1))) + " " + B(BlzQueuePointOrderById(u, 851986, 1200.0, 800.0)) + " " + O(u))
    endfunction

    private function Building takes nothing returns nothing
        local unit u = Make("builds", 'hpea', -1500.0, 500.0)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD, 5000)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_LUMBER, 5000)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_FOOD_CAP, 100)
        call Say("move, a tower, a move", B(BlzQueuePointOrderById(u, 851986, -1400.0, 500.0)) + " " + B(BlzQueueBuildOrderById(u, 'hwtw', -1216.0, 512.0)) + " " + B(BlzQueuePointOrderById(u, 851986, -1216.0, 256.0)) + " " + O(u))
        call SetBlight(Player(0), -1088.0, 0.0, 512.0, true)
        set summoner = Make("summons", 'uaco', -1400.0, 0.0)
        call Say("move, a ziggurat, a move", B(BlzQueuePointOrderById(summoner, 851986, -1300.0, 0.0)) + " " + B(BlzQueueBuildOrderById(summoner, 'uzig', -1088.0, 0.0)) + " " + B(BlzQueuePointOrderById(summoner, 851986, -1300.0, -300.0)) + " " + O(summoner))
        call Say("on the target", B(BlzQueueBuildOrderById(u, 'hwtw', 1000000.0, 0.0)) + " " + B(IssueBuildOrderById(Make("not a builder", 'hfoo', -1500.0, 200.0), 'hwtw', -1000.0, 0.0)) + " " + B(BlzQueueBuildOrderById(target, 'hwtw', -1000.0, 0.0)) + " " + O(u))
        set u = Make("trains", 'hbar', 0.0, 256.0)
        call Say("trains", B(BlzQueueImmediateOrderById(u, 'hfoo')) + " " + O(u) + " " + B(BlzQueueImmediateOrderById(u, 'hfoo')) + " " + O(u) + " " + B(BlzQueueImmediateOrderById(u, 'hpea')) + " " + O(u))
        call Say("gold", I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD)))
    endfunction

    // A shop of its own for each: one sells no more for a while after.
    private function Seller takes real x returns unit
        local unit shop = CreateUnit(Player(15), 'ngme', x, -900.0, 270.0)
        call Make("buys", 'Hpal', x, -1150.0)
        call AddItemToStock(shop, 'cnob', 5, 5)
        return shop
    endfunction

    private function Shops takes nothing returns nothing
        set shops[0] = Seller(-1400.0)
        set shops[1] = Seller(-700.0)
        set shops[2] = Seller(0.0)
    endfunction

    private function Buys takes nothing returns nothing
        local unit u = shops[1]
        call Say("shop, as issued", B(IssueNeutralImmediateOrderById(Player(0), shops[0], 'cnob')) + " " + Items(who[units - 3]))
        call Say("shop, not sold", B(BlzQueueNeutralImmediateOrderById(Player(0), u, 'ratf')))
        call Say("shop, nulls", B(BlzQueueNeutralImmediateOrderById(null, u, 'cnob')) + " " + B(BlzQueueNeutralImmediateOrderById(Player(0), null, 'cnob')))
        call Say("shop", B(BlzQueueNeutralImmediateOrderById(Player(0), u, 'cnob')) + " " + O(u) + " " + Items(who[units - 2]))
        set u = shops[2]
        call Say("to a buyer, nulls", B(BlzQueueNeutralTargetOrderById(null, u, 'cnob', who[units - 1])) + " " + B(BlzQueueNeutralTargetOrderById(Player(0), null, 'cnob', who[units - 1])) + " " + B(BlzQueueNeutralTargetOrderById(Player(0), u, 'cnob', null)))
        call Say("to a buyer", B(BlzQueueNeutralTargetOrderById(Player(0), u, 'cnob', who[units - 1])) + " " + O(u) + " " + Items(who[units - 1]))
        call Say("a buyer chosen", B(BlzQueueNeutralTargetOrderById(Player(0), u, 852566, who[units - 1])) + " " + O(u))
        call Say("shop, a point", B(IssueNeutralPointOrderById(Player(0), u, 851980, 0.0, 0.0)) + " " + B(BlzQueueNeutralPointOrderById(Player(0), u, 851980, 0.0, 0.0)) + " " + O(u))
        call Say("a point, nulls", B(BlzQueueNeutralPointOrderById(null, u, 851980, 0.0, 0.0)) + " " + B(BlzQueueNeutralPointOrderById(Player(0), null, 851980, 0.0, 0.0)))
        // A neutral unit that walks.
        set u = CreateUnit(Player(15), 'hfoo', 1300.0, -1200.0, 0.0)
        call Say("a neutral's move", B(BlzQueueNeutralPointOrderById(Player(0), u, 851986, 1400.0, -1200.0)) + " " + B(BlzQueueNeutralPointOrderById(Player(0), u, 851986, 1400.0, -1300.0)) + " " + O(u))
        set who[units] = u
        set names[units] = "a neutral's"
        set units = units + 1
    endfunction

    private function Nulls takes nothing returns nothing
        local unit u = null
        call Say("null count", I2S(BlzGetUnitOrderCount(null)))
        call BlzUnitClearOrders(null, true)
        call BlzUnitClearOrders(null, false)
        call BlzUnitForceStopOrder(null, true)
        call BlzUnitForceStopOrder(null, false)
        call BlzUnitInterruptAttack(null)
        call Say("null queued", B(BlzQueueImmediateOrderById(null, 851972)) + " " + B(BlzQueuePointOrderById(null, 851986, 0.0, 0.0)) + " " + B(BlzQueueTargetOrderById(null, 851971, target)) + " " + B(BlzQueueInstantPointOrderById(null, 851986, 0.0, 0.0, target)) + " " + B(BlzQueueInstantTargetOrderById(null, 851971, target, target)) + " " + B(BlzQueueBuildOrderById(null, 'hwtw', 0.0, 0.0)))
        call Say("null target", B(BlzQueueTargetOrderById(target, 851971, null)) + " " + O(target))
        set u = CreateUnit(Player(0), 'hfoo', 0.0, -1600.0, 0.0)
        call RemoveUnit(u)
        call Say("removed", O(u) + " " + B(BlzQueuePointOrderById(u, 851986, 0.0, 0.0)))
        call Say("null trigger's command", B(TriggerRegisterCommandEvent(null, 'Amov', "move") == null) + " " + B(TriggerRegisterUpgradeCommandEvent(null, 'Rhme') == null))
        call Interrupt(null)
        call Say("null trigger", IsRunning(null))
    endfunction

    private function Many takes nothing returns nothing
        local unit u = Make("too many", 'hfoo', -1000.0, -1500.0)
        local integer i = 0
        local boolean last
        loop
            exitwhen i == 505
            set last = BlzQueuePointOrderById(u, 851986, -1000.0 + ModuloInteger(i, 2) * 100.0, -1500.0)
            set i = i + 1
        endloop
        call Say("505 queued", B(last) + " " + O(u))
        call BlzUnitClearOrders(u, true)
        call Say("cleared", O(u))
    endfunction

    // Two footmen strike a farm each; one's swing is cut short twice: when
    // the farms lose life, in tenths of a second.
    private function Swing takes nothing returns nothing
        set ticks = ticks + 1
        if ticks == 17 or ticks == 40 then
            call BlzUnitInterruptAttack(fighter)
            set swings = swings + "!" + O(fighter) + " "
        endif
        if GetWidgetLife(fought) < life[0] then
            set swings = swings + I2S(ticks) + " "
        endif
        if GetWidgetLife(foughtToo) < life[1] then
            set swingsToo = swingsToo + I2S(ticks) + " "
        endif
        set life[0] = GetWidgetLife(fought)
        set life[1] = GetWidgetLife(foughtToo)
    endfunction

    private function Fights takes nothing returns nothing
        set fighter = CreateUnit(Player(0), 'hfoo', -500.0, -500.0, 0.0)
        set control = CreateUnit(Player(0), 'hfoo', 300.0, -500.0, 0.0)
        set fought = CreateUnit(Player(12), 'hhou', -384.0, -512.0, 270.0)
        set foughtToo = CreateUnit(Player(12), 'hhou', 416.0, -512.0, 270.0)
        call Say("move and strike", B(BlzQueueTargetOrderById(fighter, 851983, fought)) + " " + B(BlzQueueTargetOrderById(control, 851983, foughtToo)))
        call TimerStart(CreateTimer(), 0.1, true, function Swing)
    endfunction

    private function First takes nothing returns nothing
        set slept = slept + "1a "
        call TriggerSleepAction(1.0)
        set slept = slept + "1b "
    endfunction

    private function Second takes nothing returns nothing
        set slept = slept + "2a "
    endfunction

    private function Itself takes nothing returns nothing
        set slept = slept + "self-a " + IsRunning(self) + " "
        call Interrupt(self)
        set slept = slept + "self-b "
        call TriggerSleepAction(0.0)
        set slept = slept + "self-c "
    endfunction

    private function Parent takes nothing returns nothing
        set slept = slept + "parent-a "
        call TriggerExecuteWait(child)
        set slept = slept + "parent-b "
    endfunction

    private function Child takes nothing returns nothing
        set slept = slept + "child-a "
        call TriggerSleepAction(6.0)
        set slept = slept + "child-b "
    endfunction

    private function Long takes nothing returns nothing
        set slept = slept + "long-a "
        call TriggerSleepAction(5.0)
        set slept = slept + "long-b "
    endfunction

    private function Triggers takes nothing returns nothing
        set waits = CreateTrigger()
        call Say("not run", IsRunning(waits))
        call TriggerAddAction(waits, function Long)
        call TriggerExecute(waits)
        call Say("waits", IsRunning(waits))
        call Interrupt(waits)
        call Say("interrupted", IsRunning(waits))
        call Interrupt(waits)
        call TriggerExecute(waits)
        call TriggerExecute(waits)
        call Say("twice", IsRunning(waits))

        set two = CreateTrigger()
        call TriggerAddAction(two, function First)
        call TriggerAddAction(two, function Second)
        call TriggerExecute(two)
        call Interrupt(two)
        call Say("two actions", IsRunning(two))

        set self = CreateTrigger()
        call TriggerAddAction(self, function Itself)
        call TriggerAddAction(self, function Second)
        call TriggerExecute(self)
        call Say("itself", IsRunning(self))

        set child = CreateTrigger()
        call TriggerAddAction(child, function Child)
        call TriggerWaitOnSleeps(child, true)
        set parent = CreateTrigger()
        call TriggerWaitOnSleeps(parent, true)
        call TriggerAddAction(parent, function Parent)
        call TriggerExecute(parent)
        call Say("parent and child", IsRunning(parent) + " " + IsRunning(child))
        call Interrupt(parent)
        call Say("the parent interrupted", IsRunning(parent) + " " + IsRunning(child))
        call Interrupt(child)
        call TriggerExecute(parent)
        call Say("again", IsRunning(parent) + " " + IsRunning(child))
        call Interrupt(child)
        call Say("the child interrupted", IsRunning(parent) + " " + IsRunning(child))
        call TriggerExecute(child)
        call Say("so far", slept)
    endfunction

    private function Run takes nothing returns nothing
        call Queues()
        call Instants()
        call Building()
        call Many()
        call Nulls()
        call Triggers()
        call Fights()
        call Shops()
        call TriggerSleepAction(6.0)
        call Buys()
    endfunction

    private function Save takes nothing returns nothing
        call Say("before the save", IsRunning(waits) + " " + O(who[0]) + " " + O(who[1]))
        call SaveGame("reforged-orders.w3z")
    endfunction

    private function After takes nothing returns nothing
        call Say("after the save", IsRunning(waits) + " " + I2S(BlzGetUnitOrderCount(who[0])))
        call Interrupt(waits)
        call Say("interrupted after the save", IsRunning(waits))
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i == units
            call Say(names[i], P(who[i]) + ", " + O(who[i]))
            set i = i + 1
        endloop
        call Say("put down at", I2S(R2I(GetItemX(thing) / 32.0 + 0.5)) + " " + I2S(R2I(GetItemY(thing) / 32.0 + 0.5)))
        call Say("given", Items(given))
        call Say("order events", I2S(issued))
        call Say("mana", I2S(R2I(GetUnitState(hero, UNIT_STATE_MANA) / 10.0)))
        call Say("slept", slept)
        call Say("fought", swings)
        call Say("not interrupted", swingsToo)
        call Say("gold", I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD)))
        call Say("towers", I2S(GetPlayerStructureCount(Player(0), true)))
        call PreloadGenClear()
        call PreloadGenStart()
        set i = 0
        loop
            exitwhen i >= count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-orders.txt")
    endfunction

    private function End takes nothing returns nothing
        call EndGame(false)
    endfunction

    private function At takes real time, code f returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterTimerEvent(t, time, false)
        call TriggerAddAction(t, f)
        set t = null
    endfunction

    private function Init takes nothing returns nothing
        call FogEnable(false)
        call FogMaskEnable(false)
        call At(0.0, function Run)
        call At(2.0, function Save)
        call At(3.0, function After)
        call At(14.0, function Write)
        call At(20.0, function End)
    endfunction

endlibrary
