// What Reforged's natives of destructables and doodads give, a line each, to
// Logs\wc3run-reforged-objects.txt at 12 s: run on ours and on UjAPI, the
// lines compared. At 9 s it saves itself: loaded, it writes the same lines.
// At 15 s the game ends: its replay does it all once more
// (tests/maps/reforged.sh). What's seen is laid out in rows before the camera
// (rows.j, doodads.j): looked at by pictures, in the loaded game too.
library ReforgedObjects initializer Init requires ReforgedFamily, ReforgedRows, ReforgedDoodads

    private function Again takes string when returns nothing
        call ReforgedRows_Again(when)
        call ReforgedDoodads_Again(when)
    endfunction

    private function Run takes nothing returns nothing
        call ReforgedFamily_Run()
        call ReforgedDoodads_Run()
        call ReforgedRows_Make()
        call ReforgedDoodads_Look()
    endfunction

    private function Camera takes nothing returns nothing
        call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 2700.0, 0.0)
        call SetCameraPosition(100.0, -50.0)
    endfunction

    private function Save takes nothing returns nothing
        call Again("before the save")
        call SaveGame("reforged-objects.w3z")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Again("after the save")
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-objects.txt")
    endfunction

    private function End takes nothing returns nothing
        call EndGame(false)
    endfunction

    private function At takes real time, boolean again, code f returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterTimerEvent(t, time, again)
        call TriggerAddAction(t, f)
        set t = null
    endfunction

    private function Init takes nothing returns nothing
        call FogEnable(false)
        call FogMaskEnable(false)
        call SetTimeOfDay(12.0)
        call SetTimeOfDayScale(0.0)
        call At(0.0, false, function Run)
        call At(0.25, true, function Camera)
        call At(2.0, false, function ReforgedRows_Die)
        call At(4.0, false, function ReforgedRows_Rise)
        call At(9.0, false, function Save)
        call At(12.0, false, function Write)
        call At(15.0, false, function End)
    endfunction

endlibrary
