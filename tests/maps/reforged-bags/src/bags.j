// The bag's and equipment's panel as a player has it: what the clicks of
// `keys` did, a line each, to Logs\wc3run-reforged-bags.txt at 29.5 s (the
// events, what the hero has at some times). At 28 s it saves itself: loaded,
// it writes the same lines. At 33 s the game ends: its replay does it all once
// more, with no one clicking.
library ReforgedBags initializer Init

    globals
        private unit hero
        private playerunitevent onWorn = ConvertPlayerUnitEvent(321)
        private playerunitevent onOff = ConvertPlayerUnitEvent(323)
    endglobals

    private function Name takes item i returns string
        if i == null then
            return "-"
        elseif GetItemCharges(i) > 0 then
            return GetItemName(i) + "*" + I2S(GetItemCharges(i))
        endif
        return GetItemName(i)
    endfunction

    private function Has takes string what returns nothing
        local integer i = 0
        local string s = "slots"
        loop
            exitwhen i >= 6
            set s = s + ", " + Name(UnitItemInSlot(hero, i))
            set i = i + 1
        endloop
        set s = s + " | bag"
        set i = 0
        loop
            exitwhen i >= 7
            set s = s + ", " + Name(BlzUnitItemInBagSlot(hero, i))
            set i = i + 1
        endloop
        set s = s + " | worn"
        set i = 0
        loop
            exitwhen i >= 9
            if BlzUnitItemInEquipmentSlot(hero, ConvertLoadoutSlot(i)) != null then
                set s = s + ", " + I2S(i) + " " + Name(BlzUnitItemInEquipmentSlot(hero, ConvertLoadoutSlot(i)))
            endif
            set i = i + 1
        endloop
        call Say(what, s)
    endfunction

    private function Event takes nothing returns nothing
        local eventid e = GetTriggerEventId()
        if e == onWorn then
            call Say("worn", GetItemName(BlzGetEquippedItem()))
        elseif e == onOff then
            call Say("taken off", GetItemName(BlzGetUnequippedItem()))
        elseif e == EVENT_PLAYER_UNIT_DROP_ITEM then
            call Say("dropped", GetItemName(GetManipulatedItem()))
        elseif e == EVENT_PLAYER_UNIT_USE_ITEM then
            call Say("used", GetItemName(GetManipulatedItem()))
        elseif e == EVENT_PLAYER_UNIT_PICKUP_ITEM then
            call Say("picked up", GetItemName(GetManipulatedItem()))
        endif
        set e = null
    endfunction

    private function Give takes integer id returns nothing
        call UnitAddItem(hero, CreateItem(id, 0.0, 0.0))
    endfunction

    private function Start takes nothing returns nothing
        set hero = CreateUnit(Player(0), 'H000', 0.0, 0.0, 270.0)
        call SetHeroLevel(hero, 5, false)
        call Give('rag1')
        call Give('phea')
        call Give('I000')
        call Give('I004')
        call Give('rst1')
        call Give('rin1')
        // In the bag.
        call Give('I001')
        call Give('I002')
        call Give('I003')
        call Give('phea')
        call Give('wneg')
        call Give('ciri')
        call SetUnitState(hero, UNIT_STATE_LIFE, 200.0)
        call ClearSelection()
        call SelectUnit(hero, true)
        call Has("at first")
    endfunction

    private function One takes nothing returns nothing
        call Has("dressed")
        call Say("life", I2S(R2I(GetUnitState(hero, UNIT_STATE_LIFE) / 100.0)) + " hundreds")
    endfunction

    private function Two takes nothing returns nothing
        call Has("moved and dropped")
    endfunction

    private function Save takes nothing returns nothing
        call Has("at the end")
        call SaveGame("reforged-bags.w3z")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Has("after the save")
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-bags.txt")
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
        local trigger t = CreateTrigger()
        call FogMaskEnable(false)
        call FogEnable(false)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), onWorn, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), onOff, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_DROP_ITEM, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_USE_ITEM, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_PICKUP_ITEM, null)
        call TriggerAddAction(t, function Event)
        call At(0.1, function Start)
        call At(12.0, function One)
        call At(20.0, function Two)
        call At(28.0, function Save)
        call At(29.5, function Write)
        call At(33.0, function End)
        set t = null
    endfunction

endlibrary
