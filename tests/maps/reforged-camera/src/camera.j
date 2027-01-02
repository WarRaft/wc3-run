// Reforged's natives of the camera, what UjAPI has too. The camera goes by a
// clock of its own, that a replay runs by its frames: what's on its way isn't
// said, only where it ends. What's drawn is looked at by shots.
library ReforgedCamera initializer Init requires ReforgedLines, ReforgedOwn

    globals
        camerafield array fields
        private string array names
        private camerasetup setup
        private camerasetup far
        private camerasetup removed
    endglobals

    private function R takes real r returns string
        return R2SW(r, 1, 3)
    endfunction

    private function SayB takes string what, boolean b returns nothing
        if b then
            call Say(what, "true")
        else
            call Say(what, "false")
        endif
    endfunction

    private function SayFields takes string what returns nothing
        local integer i = 7
        local string s = ""
        loop
            exitwhen i > 13
            set s = s + " " + R(GetCameraField(fields[i]))
            set i = i + 1
        endloop
        call Say(what, s)
    endfunction

    private function Between takes string what, real v, real low, real high returns nothing
        if v > low and v < high then
            call Say(what, "between " + R(low) + " and " + R(high))
        else
            call Say(what, "NOT between: " + R(v))
        endif
    endfunction

    private function Fields takes nothing returns nothing
        local integer i = 7
        loop
            exitwhen i > 13
            call SetCameraField(fields[i], 20.0 + i, 0.0)
            call Say(names[i] + " set", R(GetCameraField(fields[i])))
            call AdjustCameraField(fields[i], -10.0, 0.0)
            call Say(names[i] + " adjusted", R(GetCameraField(fields[i])))
            set i = i + 1
        endloop
        call SetCameraField(ConvertCameraField(14), 5.0, 0.0)
        call Say("no such field", R(GetCameraField(ConvertCameraField(14))))
        call SetCameraField(ConvertCameraField(-1), 5.0, 0.0)
        call Say("field -1", R(GetCameraField(ConvertCameraField(-1))))
        call CameraSetFocalDistance(300.0)
        call CameraSetDepthOfFieldScale(25.0)
        call Say("the depth of field", R(GetCameraField(fields[11])) + " " + R(GetCameraField(fields[12])))
        call CameraSetFocalDistance(-300.0)
        call Say("a focal distance under 0", R(GetCameraField(fields[11])))
        call ResetToGameCamera(0.0)
        call SayFields("the game's camera")
        call SetCameraField(fields[8], 350.0, 0.0)
        call Say("350 degrees", R(GetCameraField(fields[8])))
        call ResetToGameCamera(0.0)
    endfunction

    private function Setups takes nothing returns nothing
        local integer i = 7
        set setup = CreateCameraSetup()
        call Say("a label not set", BlzCameraSetupGetLabel(setup))
        call BlzCameraSetupSetLabel(setup, "the first")
        call Say("a label", BlzCameraSetupGetLabel(setup))
        call BlzCameraSetupSetLabel(setup, null)
        call Say("a label of null", BlzCameraSetupGetLabel(setup))
        call BlzCameraSetupSetLabel(setup, "kept over the save")
        call BlzCameraSetupSetLabel(null, "none")
        call Say("a label of no setup", BlzCameraSetupGetLabel(null))
        loop
            exitwhen i > 13
            call Say(names[i] + " of a new setup", R(CameraSetupGetField(setup, fields[i])))
            call CameraSetupSetField(setup, fields[i], 30.0 + i, 0.0)
            call Say(names[i] + " of the setup", R(CameraSetupGetField(setup, fields[i])))
            set i = i + 1
        endloop
        // (Its target's height is the map's again.)
        call CameraSetupSetField(setup, fields[13], 0.0, 0.0)
        call CameraSetupSetField(null, fields[8], 1.0, 0.0)
        call Say("a field of no setup", R(CameraSetupGetField(null, fields[8])))
        call CameraSetupApply(setup, false, false)
        call SayFields("the setup applied")
        set far = CreateCameraSetup()
        call CameraSetupSetField(far, CAMERA_FIELD_TARGET_DISTANCE, 2000.0, 0.0)
        call CameraSetupSetField(far, CAMERA_FIELD_ROTATION, 80.0, 0.0)
        call CameraSetupSetDestPosition(far, 400.0, 100.0, 0.0)
        call CameraSetupApplyForceDuration(far, false, 0.0)
        call SayFields("another without them")
    endfunction

    // What the smooth way gives at its ends, and at once.
    private function Smooth takes nothing returns nothing
        call ResetToGameCamera(0.0)
        call SetCameraPosition(0.0, 0.0)
        call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 1000.0, 0.0)
        call BlzCameraSetupApplyForceDurationSmooth(null, true, 1.0, 0.5, 0.5, 0.0)
        call Say("no setup applied", R(GetCameraField(CAMERA_FIELD_TARGET_DISTANCE)))
        call BlzCameraSetupApplyForceDurationSmooth(far, false, 0.0, 0.5, 0.5, 0.0)
        call Say("smooth in no time", R(GetCameraField(CAMERA_FIELD_TARGET_DISTANCE)))
        call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 1000.0, 0.0)
        call SetCameraField(CAMERA_FIELD_ROTATION, 90.0, 0.0)
        call BlzCameraSetupApplyForceDurationSmooth(far, true, 2.0, 1.0, 1.0, 0.0)
        call Say("smooth begun", R(GetCameraField(CAMERA_FIELD_TARGET_DISTANCE)))
    endfunction

    private function SmoothEnd takes nothing returns nothing
        call Say("smooth done", R(GetCameraField(CAMERA_FIELD_TARGET_DISTANCE)) + " " + R(GetCameraField(CAMERA_FIELD_ROTATION)) + " " + R(GetCameraTargetPositionX()) + " " + R(GetCameraTargetPositionY()))
        // A field set, and all stopped, on its way.
        call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 1000.0, 0.0)
        call SetCameraField(CAMERA_FIELD_ROTATION, 90.0, 0.0)
        call BlzCameraSetupApplyForceDurationSmooth(far, false, 1.0, 0.3, 0.3, 0.0)
        call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 1234.0, 0.0)
        call SetCameraField(fields[10], 90.0, 1.0)
    endfunction

    private function SmoothSet takes nothing returns nothing
        call Say("smooth but for one set", R(GetCameraField(CAMERA_FIELD_TARGET_DISTANCE)) + " " + R(GetCameraField(CAMERA_FIELD_ROTATION)))
        call Say("local roll, in time", R(GetCameraField(fields[10])))
        call ResetToGameCamera(0.0)
        call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 1000.0, 0.0)
        call BlzCameraSetupApplyForceDurationSmooth(far, true, 60.0, 0.0, 0.0, 0.0)
        call SetCameraField(fields[8], 60.0, 60.0)
        call StopCamera()
    endfunction

    private function Stopped takes nothing returns nothing
        call Between("smooth, stopped", GetCameraField(CAMERA_FIELD_TARGET_DISTANCE), 999.0, 1020.0)
        call Between("local pitch, stopped", GetCameraField(fields[8]), -0.001, 0.02)
        call ResetToGameCamera(0.0)
        call SayFields("reset")
        // Over the save: a setup's own, a smooth way, one of the camera's.
        call SetCameraField(fields[8], 12.0, 0.0)
        call BlzCameraSetupApplyForceDurationSmooth(far, true, 4.0, 1.0, 1.0, 0.5)
        call SetCameraField(fields[9], 5.0, 0.0)
        call SetCameraField(fields[10], 20.0, 4.0)
        call SetCameraField(fields[12], 3.0, 0.0)
        call BlzShowSkyBox(false)
        call BlzHideCinematicPanels(true)
        call Own_Before()
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("reforged-camera.w3z")
    endfunction

    // A load doesn't end it, whatever clock it goes by.
    private function OnItsWay takes nothing returns nothing
        call Between("over the save, on its way still", GetCameraField(CAMERA_FIELD_TARGET_DISTANCE), 0.0, CameraSetupGetField(far, CAMERA_FIELD_TARGET_DISTANCE) - 10.0)
    endfunction

    private function After takes nothing returns nothing
        call Say("over the save, a label", BlzCameraSetupGetLabel(setup))
        call Say("local yaw of the setup", R(CameraSetupGetField(setup, fields[9])))
        call Say("smooth", R(GetCameraField(CAMERA_FIELD_TARGET_DISTANCE)) + " " + R(GetCameraField(CAMERA_FIELD_ROTATION)) + " " + R(GetCameraTargetPositionX()))
        call SayFields("the fields")
        call CameraSetupApply(setup, false, false)
        call SayFields("the setup applied")
        call Own_After()
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Own_End()
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-camera.txt")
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
        local integer i = 7
        loop
            exitwhen i > 13
            set fields[i] = ConvertCameraField(i)
            set i = i + 1
        endloop
        set names[7] = "the near side"
        set names[8] = "local pitch"
        set names[9] = "local yaw"
        set names[10] = "local roll"
        set names[11] = "the focal distance"
        set names[12] = "the depth of field's scale"
        set names[13] = "the height"
        call At(0.5, function Fields)
        call At(1.0, function Setups)
        call At(2.0, function Smooth)
        call At(5.0, function SmoothEnd)
        call At(6.5, function SmoothSet)
        call At(7.0, function Stopped)
        call At(8.5, function Save)
        call At(9.5, function OnItsWay)
        call At(13.0, function After)
        call At(21.5, function Write)
        call At(24.5, function End)
    endfunction

endlibrary
