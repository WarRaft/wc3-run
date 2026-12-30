// The first player's hero, both have it chosen, the second clicks in its panel
// (keys2): an ally with full control, done; with its sight alone, nothing; an
// observer, nothing. The first's clicks (keys1) at the end are done.
type loadoutslot extends handle
constant native ConvertLoadoutSlot takes integer i returns loadoutslot
native BlzUnitItemInBagSlot takes unit whichUnit, integer itemSlot returns item
native BlzUnitItemInEquipmentSlot takes unit whichUnit, loadoutslot itemSlot returns item

library ReforgedBagsControl initializer Init

    globals
        private string array lines
        private integer count = 0
        // One by keys1, Two by keys2, whichever came first.
        private player one
        private player two
        private unit array units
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

    private function State takes string what returns nothing
        call Has(what, 0)
        call Has(what, 1)
        call Say(what + ": at " + R2S(GetUnitX(units[0])) + " " + R2S(GetUnitX(units[1])) + ", life " + R2S(GetWidgetLife(units[0])) + " " + R2S(GetWidgetLife(units[1])) + ", random " + I2S(GetRandomInt(0, 1000000)))
    endfunction

    private function Give takes integer p, integer id returns nothing
        call UnitAddItem(units[p], CreateItem(id, GetUnitX(units[p]), GetUnitY(units[p])))
    endfunction

    private function Choose takes nothing returns nothing
        call ClearSelection()
        call SelectUnit(units[0], true)
    endfunction

    private function Controls takes boolean on returns nothing
        call SetPlayerAlliance(one, two, ALLIANCE_SHARED_CONTROL, on)
        call SetPlayerAlliance(one, two, ALLIANCE_SHARED_ADVANCED_CONTROL, on)
    endfunction

    private function Start takes nothing returns nothing
        set one = Player(0)
        set two = Player(1)
        if GetPlayerName(two) == "One" then
            set one = Player(1)
            set two = Player(0)
        endif
        set units[0] = CreateUnit(one, 'H000', -300.0, 0.0, 270.0)
        set units[1] = CreateUnit(two, 'H000', 900.0, 0.0, 270.0)
        call Give(0, 'rag1')
        call Give(0, 'phea')
        call Give(0, 'I000')
        call Give(0, 'I004')
        call Give(0, 'rst1')
        call Give(0, 'rin1')
        call Give(0, 'I001')
        call Give(0, 'I002')
        call Give(0, 'I003')
        call Give(0, 'phea')
        call Give(0, 'wneg')
        call SetWidgetLife(units[0], 200.0)
        call SetPlayerAlliance(one, two, ALLIANCE_PASSIVE, true)
        call SetPlayerAlliance(two, one, ALLIANCE_PASSIVE, true)
        call SetPlayerAlliance(one, two, ALLIANCE_SHARED_VISION, true)
        call Controls(true)
        call Choose()
        call State("at first")
    endfunction

    private function Sight takes nothing returns nothing
        call State("full control")
        call Controls(false)
    endfunction

    private function Observer takes nothing returns nothing
        call State("sight alone")
        call SetPlayerState(two, PLAYER_STATE_OBSERVER, 1)
        call Choose()
    endfunction

    private function Owner takes nothing returns nothing
        call State("an observer")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call State("the owner")
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i == count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-bags-control-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    private function Init takes nothing returns nothing
        call TimerStart(CreateTimer(), 0.1, false, function Start)
        call TimerStart(CreateTimer(), 10.0, false, function Sight)
        call TimerStart(CreateTimer(), 14.0, false, function Observer)
        call TimerStart(CreateTimer(), 18.0, false, function Owner)
        call TimerStart(CreateTimer(), 22.0, false, function Write)
    endfunction

endlibrary
