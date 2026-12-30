// Each 6.5 s a new hero with a bag, chosen, its panel opened and an item of the
// bag on the mouse (keys1); 3 s after, the hero is killed, removed, given to
// another player, turned into another type, loses its bag, its item ... Then
// what it has, and that both games are the same.
type loadoutslot extends handle
constant native ConvertLoadoutSlot takes integer i returns loadoutslot
native BlzUnitItemInBagSlot takes unit whichUnit, integer itemSlot returns item
native BlzUnitEquipItem takes unit whichUnit, item whichItem returns boolean
native BlzUnitItemInEquipmentSlot takes unit whichUnit, loadoutslot itemSlot returns item

library ReforgedBagsLife initializer Init

    globals
        private string array lines
        private integer count = 0
        // One by keys1, Two by keys2, whichever came first.
        private player one
        private player two
        private unit array units
        private unit shop
        private unit taker
        private unit foot
        private item array carried
        private integer phase = -1
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
    endfunction

    private function Name takes item i returns string
        if i == null then
            return "-"
        endif
        return GetItemName(i)
    endfunction

    private function B2S takes boolean b returns string
        if b then
            return "yes"
        endif
        return "no"
    endfunction

    private function Has takes string what, integer p returns nothing
        local integer i = 0
        local string s = what + ", " + I2S(p) + ": slots"
        loop
            exitwhen i >= 6
            set s = s + ", " + Name(UnitItemInSlot(units[p], i))
            set i = i + 1
        endloop
        set i = 0
        set s = s + " | bag"
        loop
            exitwhen i >= 5
            set s = s + ", " + Name(BlzUnitItemInBagSlot(units[p], i))
            set i = i + 1
        endloop
        set i = 0
        set s = s + " | worn"
        loop
            exitwhen i >= 9
            set s = s + ", " + Name(BlzUnitItemInEquipmentSlot(units[p], ConvertLoadoutSlot(i)))
            set i = i + 1
        endloop
        call Say(s)
    endfunction

    private function Give takes unit u, integer id returns item
        set bj_lastCreatedItem = CreateItem(id, GetUnitX(u), GetUnitY(u))
        call UnitAddItem(u, bj_lastCreatedItem)
        return bj_lastCreatedItem
    endfunction

    private function Choose takes unit u returns nothing
        if GetLocalPlayer() == one then
            call ClearSelection()
            call SelectUnit(u, true)
        endif
    endfunction

    private function Next takes nothing returns nothing
        local unit u
        local integer i = 0
        if phase >= 0 then
            call Has("phase " + I2S(phase), 0)
            call Say("its item: " + Name(carried[0]) + ", " + B2S(IsItemOwned(carried[0])) + ", the shop's gold " + I2S(GetPlayerState(one, PLAYER_STATE_RESOURCE_GOLD)) + ", the taker " + Name(UnitItemInSlot(taker, 0)) + " " + Name(UnitItemInSlot(taker, 1)) + ", random " + I2S(GetRandomInt(0, 1000000)))
            call RemoveItem(carried[0])
            call RemoveItem(carried[1])
            // (The game itself falls when one turned for a time is removed.)
            if phase == 3 then
                call KillUnit(units[0])
            else
                call RemoveUnit(units[0])
            endif
        endif
        set phase = phase + 1
        if phase > 11 then
            return
        endif
        if phase == 3 then
            set u = CreateUnit(one, 'H001', 0.0, 0.0, 270.0)
            call UnitAddAbility(u, 'A004')
            call SetUnitState(u, UNIT_STATE_MANA, 200.0)
        elseif phase == 7 then
            set u = CreateUnit(one, 'H003', 0.0, 0.0, 270.0)
            set carried[2] = Give(u, 'I009')
            set i = 1
        else
            set u = CreateUnit(one, 'H000', 0.0, 0.0, 270.0)
        endif
        set units[0] = u
        loop
            exitwhen i == 6
            call RemoveItem(carried[3 + i])
            set carried[3 + i] = Give(u, 'rst1')
            set i = i + 1
        endloop
        set carried[0] = Give(u, 'I004')
        set carried[1] = Give(u, 'I001')
        call BlzUnitEquipItem(u, carried[1])
        call Choose(u)
        set u = null
    endfunction

    private function Deed takes nothing returns nothing
        local unit u = units[0]
        if phase == 0 then
            call KillUnit(u)
        elseif phase == 1 then
            call RemoveUnit(u)
        elseif phase == 2 then
            call SetUnitOwner(u, two, true)
        elseif phase == 3 then
            call Say("turns " + B2S(IssueImmediateOrder(u, "metamorphosis")))
        elseif phase == 4 then
            call UnitRemoveAbility(u, 'A000')
        elseif phase == 5 then
            call RemoveItem(carried[0])
        elseif phase == 6 then
            call Choose(taker)
        elseif phase == 7 then
            call UnitDropItemPoint(u, carried[2], 0.0, 0.0)
        endif
        set u = null
    endfunction

    private function Start takes nothing returns nothing
        set one = Player(0)
        set two = Player(1)
        if GetPlayerName(two) == "One" then
            set one = Player(1)
            set two = Player(0)
        endif
        call SetCameraPosition(0.0, 0.0)
        call FogMaskEnable(false)
        call FogEnable(false)
        set shop = CreateUnit(Player(PLAYER_NEUTRAL_PASSIVE), 'ngme', -640.0, 0.0, 270.0)
        set taker = CreateUnit(one, 'H003', -640.0, 350.0, 270.0)
        set foot = CreateUnit(one, 'hfoo', -500.0, -350.0, 270.0)
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i == count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-bags-life-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    private function At takes nothing returns nothing
        call Next()
        if phase > 11 then
            call Write()
        else
            call TimerStart(GetExpiredTimer(), 6.5, false, function At)
        endif
    endfunction

    private function Turn takes nothing returns nothing
        call Deed()
        call TimerStart(GetExpiredTimer(), 6.5, false, function Turn)
    endfunction

    private function Init takes nothing returns nothing
        call TimerStart(CreateTimer(), 0.1, false, function Start)
        call TimerStart(CreateTimer(), 1.0, false, function At)
        call TimerStart(CreateTimer(), 4.2, false, function Turn)
    endfunction

endlibrary
