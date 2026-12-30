// Each player's camera is their own (../keys1, ../keys2): all of ours is set
// for the first player alone, a turn by 1.26a's own field for the second.
// What each sees is told to both by synced data, where their clicks sent
// their units by the orders; the turns' checksums tell the rest.
library ReforgedCameraNet initializer Init

    globals
        private string array lines
        private integer count = 0
        private unit array footmen
        private camerasetup setup
        private rect block
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
    endfunction

    private function R takes real r returns string
        return R2SW(r, 1, 2)
    endfunction

    // What this player's camera is, to both.
    private function Tell takes string what returns nothing
        call BlzSendSyncData("camera", what + ": at " + R(GetCameraTargetPositionX()) + " " + R(GetCameraTargetPositionY()) + " distance " + R(GetCameraField(CAMERA_FIELD_TARGET_DISTANCE)) + " rotation " + R(GetCameraField(CAMERA_FIELD_ROTATION)) + " local " + R(GetCameraField(CAMERA_FIELD_LOCAL_PITCH)) + " " + R(GetCameraField(CAMERA_FIELD_LOCAL_YAW)) + " " + R(GetCameraField(CAMERA_FIELD_LOCAL_ROLL)))
    endfunction

    private function Synced takes nothing returns nothing
        local player p = GetTriggerPlayer()
        call SetPlayerState(p, PLAYER_STATE_RESOURCE_GOLD, GetPlayerState(p, PLAYER_STATE_RESOURCE_GOLD) + 10)
        call Say(I2S(GetPlayerId(p)) + " " + BlzGetTriggerSyncData())
        set p = null
    endfunction

    private function Ordered takes nothing returns nothing
        call Say(I2S(GetPlayerId(GetTriggerPlayer())) + " ordered to " + R(GetOrderPointX()) + " " + R(GetOrderPointY()))
    endfunction

    private function First takes nothing returns boolean
        return GetLocalPlayer() == Player(0)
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
        call PreloadGenEnd("Logs\\wc3run-reforged-camera-net-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    private function Go takes nothing returns nothing
        call TriggerSleepAction(1.0)
        call SetCameraPosition(0.0, 0.0)
        call SelectUnit(footmen[GetPlayerId(GetLocalPlayer())], true)
        if First() then
            call SetCameraField(CAMERA_FIELD_LOCAL_PITCH, 8.0, 0.0)
            call SetCameraField(CAMERA_FIELD_LOCAL_YAW, 8.0, 0.0)
            call SetCameraField(CAMERA_FIELD_LOCAL_ROLL, 20.0, 0.0)
        else
            call SetCameraField(CAMERA_FIELD_ROTATION, 60.0, 0.0)
        endif
        call TriggerSleepAction(1.0)
        call Tell("turned")
        // The first clicks, at 4 s.
        call TriggerSleepAction(4.0)
        if First() then
            call BlzShowTerrain(false)
            call BlzShowSkyBox(false)
            call BlzCameraSetupApplyForceDurationSmooth(setup, true, 2.0, 0.5, 0.5, 0.0)
        endif
        call TriggerSleepAction(4.0)
        call Tell("eased")
        // The second, at 12 s: no ground is drawn for the first player.
        call TriggerSleepAction(4.0)
        if First() then
            call BlzShowTerrain(true)
            call BlzShowSkyBox(true)
            call ResetToGameCamera(0.0)
            call AddCameraBlocker(block)
        endif
        call SetCameraPosition(-300.0, 0.0)
        call TriggerSleepAction(1.0)
        call Tell("by a blocker")
        if First() then
            call BlzSetCameraAllowsHotkeyTargetLock(false)
            call SetCameraFieldControlledByInput(CAMERA_FIELD_TARGET_DISTANCE, false)
        endif
        call SetCameraPosition(100.0, 0.0)
        // The hero's key twice and the wheel, at 18 s.
        call TriggerSleepAction(5.0)
        call Tell("after a hero's key and the wheel")
        if First() then
            call BlzHideCinematicPanels(true)
        endif
        call ShowInterface(false, 0.0)
        call TriggerSleepAction(4.0)
        call ShowInterface(true, 0.0)
        call TriggerSleepAction(2.0)
        call Say("gold " + I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD)) + " " + I2S(GetPlayerState(Player(1), PLAYER_STATE_RESOURCE_GOLD)))
        call Write()
    endfunction

    private function Init takes nothing returns nothing
        local trigger synced = CreateTrigger()
        local trigger ordered = CreateTrigger()
        local trigger go = CreateTrigger()
        local integer p = 0
        call FogEnable(false)
        call FogMaskEnable(false)
        loop
            exitwhen p == 2
            set footmen[p] = CreateUnit(Player(p), 'hfoo', -100.0 + 200.0 * p, -100.0, 270.0)
            call CreateUnit(Player(p), 'Hpal', 500.0, 300.0 + 200.0 * p, 270.0)
            call TriggerRegisterPlayerEvent(synced, Player(p), EVENT_PLAYER_SYNC_DATA)
            call TriggerRegisterPlayerUnitEvent(ordered, Player(p), EVENT_PLAYER_UNIT_ISSUED_POINT_ORDER, null)
            set p = p + 1
        endloop
        call TriggerAddAction(synced, function Synced)
        call TriggerAddAction(ordered, function Ordered)
        set block = Rect(-600.0, -500.0, -200.0, 500.0)
        set setup = CreateCameraSetup()
        call CameraSetupSetDestPosition(setup, 150.0, 100.0, 0.0)
        call CameraSetupSetField(setup, CAMERA_FIELD_TARGET_DISTANCE, 2200.0, 0.0)
        call CameraSetupSetField(setup, CAMERA_FIELD_ANGLE_OF_ATTACK, 310.0, 0.0)
        call CameraSetupSetField(setup, CAMERA_FIELD_FIELD_OF_VIEW, 70.0, 0.0)
        call CameraSetupSetField(setup, CAMERA_FIELD_ROTATION, 90.0, 0.0)
        call CameraSetupSetField(setup, CAMERA_FIELD_FARZ, 5000.0, 0.0)
        call CameraSetupSetField(setup, CAMERA_FIELD_LOCAL_ROLL, -15.0, 0.0)
        call TriggerAddAction(go, function Go)
        call TriggerExecute(go)
        set synced = null
        set ordered = null
        set go = null
    endfunction

endlibrary
