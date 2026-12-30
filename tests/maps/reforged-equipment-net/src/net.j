// Two players' heroes with a bag each dress, undress, use, drop and pick up:
// both games see the same and stay in step, each asking what the interface
// asks (sizes, places, a click's answer) for its own hero alone.
native BlzUnitEquipItem takes unit whichUnit, item whichItem returns boolean
native BlzUnitUnequipItem takes unit whichUnit, item whichItem returns nothing
native BlzUnitExtendedInventorySize takes unit whichUnit returns integer
native BlzUnitItemInBagSlot takes unit whichUnit, integer itemSlot returns item
native BlzIsItemEquipped takes item whichItem returns boolean
native BlzIsItemInBag takes item whichItem returns boolean

library ReforgedEquipmentNet initializer Init

    globals
        private string array lines
        private integer count = 0
        private integer step = 0
        private unit array heroes
        private item array boots
        private item array rings
        private integer asked = 0
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
    endfunction

    private function State takes string what returns nothing
        local integer p = 0
        local integer i
        local string s = ""
        loop
            exitwhen p == 2
            set s = s + " " + I2S(GetHeroAgi(heroes[p], true)) + " " + R2S(GetUnitState(heroes[p], UNIT_STATE_LIFE)) + " bag"
            set i = 0
            loop
                exitwhen i == 4
                set s = s + " " + I2S(GetItemTypeId(BlzUnitItemInBagSlot(heroes[p], i)))
                set i = i + 1
            endloop
            if BlzIsItemEquipped(boots[p]) then
                set s = s + " boots"
            endif
            set p = p + 1
        endloop
        call Say(what + ":" + s + ", random " + I2S(GetRandomInt(0, 1000000)))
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
        call PreloadGenEnd("Logs\\wc3run-reforged-equipment-net-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    // One player's alone: asking changes nothing.
    private function Ask takes nothing returns nothing
        local integer p = GetPlayerId(GetLocalPlayer())
        if p == 0 then
            set asked = asked + BlzUnitExtendedInventorySize(heroes[0])
            if BlzIsItemInBag(boots[0]) or BlzIsItemEquipped(rings[0]) then
                set asked = asked + 1
            endif
        endif
    endfunction

    private function Each takes integer p returns nothing
        local unit u = heroes[p]
        local integer i = 0
        if step == 2 then
            set boots[p] = CreateItem('I000', GetUnitX(u), GetUnitY(u))
            call BlzUnitEquipItem(u, boots[p])
            loop
                exitwhen i == 8
                call UnitAddItem(u, CreateItem('I005', GetUnitX(u), GetUnitY(u)))
                set i = i + 1
            endloop
            set rings[p] = CreateItem('I002', GetUnitX(u) + 200, GetUnitY(u))
        elseif step == 3 then
            call SetUnitState(u, UNIT_STATE_LIFE, 50.0 + 10 * p)
            call UnitUseItem(u, BlzUnitItemInBagSlot(u, p))
            call IssueTargetOrder(u, "smart", rings[p])
        elseif step == 5 then
            call BlzUnitEquipItem(u, rings[p])
            call BlzUnitUnequipItem(u, boots[p])
        elseif step == 6 then
            call UnitDropItemSlot(u, boots[p], p + 1)
        elseif step == 7 then
            call UnitDropItemTarget(u, rings[p], heroes[1 - p])
        elseif step == 10 then
            call KillUnit(u)
        elseif step == 11 then
            call ReviveHero(u, 100 * p, 0, false)
        endif
        set u = null
    endfunction

    private function Step takes nothing returns nothing
        set step = step + 1
        call Ask()
        call Each(0)
        call Each(1)
        call State(I2S(step))
        if step == 13 then
            call Write()
        endif
    endfunction

    private function Init takes nothing returns nothing
        set heroes[0] = CreateUnit(Player(0), 'H000', -200, 0, 270)
        set heroes[1] = CreateUnit(Player(1), 'H000', 200, 0, 270)
        call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, true)
        call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, true)
        call TimerStart(CreateTimer(), 1.0, true, function Step)
    endfunction

endlibrary
