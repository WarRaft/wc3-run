// Each player a hero with a bag: what the clicks of keys1, keys2 did, the same
// in both games. At 13 s each has the other's hero chosen: a click in its
// panel does nothing.
type loadoutslot extends handle
constant native ConvertLoadoutSlot takes integer i returns loadoutslot
native BlzUnitItemInBagSlot takes unit whichUnit, integer itemSlot returns item
native BlzUnitItemInEquipmentSlot takes unit whichUnit, loadoutslot itemSlot returns item

library ReforgedBagsNet initializer Init

    globals
        private string array lines
        private integer count = 0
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

    // One's own hero, or the other's.
    private function Choose takes boolean own returns nothing
        call ClearSelection()
        if (GetLocalPlayer() == Player(0)) == own then
            call SelectUnit(units[0], true)
        else
            call SelectUnit(units[1], true)
        endif
    endfunction

    private function Start takes nothing returns nothing
        local integer p = 0
        loop
            exitwhen p == 2
            set units[p] = CreateUnit(Player(p), 'H000', 600.0 * p - 300.0, 0.0, 270.0)
            call Give(p, 'rag1')
            call Give(p, 'phea')
            call Give(p, 'I000')
            call Give(p, 'I004')
            call Give(p, 'rst1')
            call Give(p, 'rin1')
            call Give(p, 'I001')
            call Give(p, 'I002')
            call Give(p, 'I003')
            call Give(p, 'phea')
            call SetWidgetLife(units[p], 200.0)
            set p = p + 1
        endloop
        call UnitShareVision(units[0], Player(1), true)
        call UnitShareVision(units[1], Player(0), true)
        call Choose(true)
        call State("at first")
    endfunction

    private function Own takes nothing returns nothing
        call State("their own")
        call Choose(false)
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call State("the other's")
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i == count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-bags-net-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    private function Init takes nothing returns nothing
        call TimerStart(CreateTimer(), 0.1, false, function Start)
        call TimerStart(CreateTimer(), 13.0, false, function Own)
        call TimerStart(CreateTimer(), 18.0, false, function Write)
    endfunction

endlibrary
