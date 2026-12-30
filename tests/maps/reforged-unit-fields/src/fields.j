// What Reforged's natives of fields of units, their weapons and items
// give, a line each, to Logs\wc3run-reforged-unit-fields.txt at 12 s: every
// constant asked, set, asked again (every.j), what a set does in the game
// (works.j). At 9 s it saves itself with every one set (holds.j): loaded,
// it writes the same lines, what holds and works after the save among
// them. At 15 s the game ends: its replay does it all once more
// (tests/maps/reforged.sh).
library ReforgedFields initializer Init requires ReforgedEvery, ReforgedOurs, ReforgedWorks, ReforgedHolds

    globals
        private unit rich
        private unit high
        private item found
    endglobals

    private function Run takes nothing returns nothing
        call ReforgedEvery_Run()
        call ReforgedOurs_Run()
        call ReforgedWorks_Run()
    endfunction

    private function Save takes nothing returns nothing
        set rich = ReforgedWorks_Rich(-1200.0, 900.0)
        set high = CreateUnit(Player(1), 'hfoo', -1000.0, 900.0, 0.0)
        call BlzSetUnitIntegerField(high, UNIT_IF_LEVEL, 8)
        set found = CreateItem('phea', -800.0, 900.0)
        call BlzSetItemIntegerField(found, ITEM_IF_LEVEL, 7)
        call ReforgedHolds_Set()
        call ReforgedHolds_Get("before the save")
        call SaveGame("reforged-unit-fields.w3z")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call ReforgedHolds_Get("after the save")
        call Say("level after the save", I2S(GetUnitLevel(high)) + ", " + I2S(GetItemLevel(found)))
        call ReforgedWorks_Killed("the bounty after the save", rich)
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-unit-fields.txt")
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
        call At(0.0, function Run)
        call At(9.0, function Save)
        call At(12.0, function Write)
        call At(15.0, function End)
    endfunction

endlibrary
