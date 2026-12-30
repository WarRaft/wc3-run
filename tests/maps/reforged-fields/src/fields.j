// Reforged's natives of an ability's fields, against UjAPI's.
library ReforgedFields initializer Init requires ReforgedLines, ReforgedTry, ReforgedTable, ReforgedDeeds, ReforgedKept, ReforgedOdd

    private function Write takes nothing returns nothing
        local integer i = 0
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-fields.txt")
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
        call FogMaskEnable(false)
        call FogEnable(false)
        call TimerStart(CreateTimer(), 0.05, true, function ReforgedTable_Next)
        call At(2.5, function ReforgedDeeds_Begin)
        call At(4.5, function ReforgedDeeds_Cast)
        call At(5.1, function ReforgedDeeds_Soon)
        call At(8.0, function ReforgedDeeds_Later)
        call At(9.5, function ReforgedDeeds_Last)
        call At(10.0, function ReforgedKept_Before)
        call At(13.5, function ReforgedKept_Asked)
        call At(15.5, function ReforgedKept_After)
        call At(19.5, function ReforgedKept_Done)
        call At(20.0, function ReforgedOdd_All)
        call At(20.3, function Write)
        call At(21.5, function End)
    endfunction

endlibrary
