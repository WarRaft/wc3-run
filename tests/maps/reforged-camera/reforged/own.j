// Reforged's natives of the camera UjAPI hasn't.
library ReforgedOwn requires ReforgedLines

    globals
        private camerasetup own
        private rect wall
        private rect off
        private rect gone
    endglobals

    private function B takes boolean b returns string
        if b then
            return "true"
        endif
        return "false"
    endfunction

    private function SayTarget takes string what returns nothing
        call Say(what, R2SW(GetCameraTargetPositionX(), 1, 1) + " " + R2SW(GetCameraTargetPositionY(), 1, 1))
    endfunction

    private function Inputs takes string what returns nothing
        local integer i = 0
        local string s = ""
        loop
            exitwhen i > 14
            set s = s + " " + B(GetCameraFieldControlledByInput(ConvertCameraField(i)))
            set i = i + 1
        endloop
        call Say(what, s)
    endfunction

    function Own_Before takes nothing returns nothing
        set own = CreateCameraSetup()
        call Say("the camera's type", I2S(BlzCameraGetCameraType()))
        call Say("a setup's", I2S(BlzCameraSetupGetCameraType(own)))
        call BlzCameraSetCameraType(2)
        call BlzCameraSetupSetCameraType(own, 3)
        call BlzCameraSetupSetCameraType(null, 4)
        call Say("no setup's", I2S(BlzCameraSetupGetCameraType(null)))
        call Say("a hotkey may move it", B(BlzGetCameraAllowsHotkeyTargetLock()))
        call BlzSetCameraAllowsHotkeyTargetLock(false)
        call Inputs("the input's fields")
        call SetCameraFieldControlledByInput(CAMERA_FIELD_ROTATION, false)
        call SetCameraFieldControlledByInput(CAMERA_FIELD_LOCAL_PITCH, true)
        call SetCameraFieldControlledByInput(ConvertCameraField(14), true)
        call SetCameraFieldControlledByInput(ConvertCameraField(-1), true)
        call AddCameraBlocker(null)
        call EnableCameraBlocker(null, true)
        set wall = Rect(-600.0, -400.0, -200.0, 400.0)
        set off = Rect(500.0, -400.0, 700.0, 0.0)
        set gone = Rect(-300.0, 500.0, 300.0, 700.0)
        call AddCameraBlocker(wall)
        call AddCameraBlocker(off)
        call EnableCameraBlocker(off, false)
        call EnableCameraBlocker(gone, true)
    endfunction

    private function InWall takes nothing returns nothing
        call SayTarget("a place in a blocker")
        call SetCameraPosition(600.0, -100.0)
    endfunction

    private function InOff takes nothing returns nothing
        call SayTarget("in one that's off")
        call RemoveRect(gone)
        call SetCameraPosition(0.0, 600.0)
    endfunction

    private function InGone takes nothing returns nothing
        call SayTarget("in one of a rect removed")
        call MoveRectTo(wall, -100.0, 0.0)
        call SetCameraPosition(-250.0, 0.0)
    endfunction

    function Own_After takes nothing returns nothing
        call Say("types", I2S(BlzCameraGetCameraType()) + " " + I2S(BlzCameraSetupGetCameraType(own)))
        call Say("a hotkey", B(BlzGetCameraAllowsHotkeyTargetLock()))
        call Inputs("the input's")
        call ResetToGameCamera(0.0)
        call SetCameraPosition(-250.0, 0.0)
        call TimerStart(CreateTimer(), 0.4, false, function InWall)
        call TimerStart(CreateTimer(), 0.8, false, function InOff)
        call TimerStart(CreateTimer(), 1.2, false, function InGone)
    endfunction

    function Own_End takes nothing returns nothing
        call SayTarget("in a blocker moved")
    endfunction

endlibrary
