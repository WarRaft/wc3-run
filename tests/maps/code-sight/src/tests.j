// What players see: units' sight, fog modifiers, the fog's states, shared
// vision, cliffs, night; the camera: where it's put, panned, its fields, its
// setups. For wc3-rs's Console (editor/src/console.test.rs:
// CODE_SIGHT_TREES). Taken by tests/maps/steps.sh <game> <out> code-sight. A
// line a scene, what's changed and when; scene n is the player n's.

library CodeSight initializer Start

    globals
        private constant integer SCENES = 40
        private framehandle step = null
        private framehandle array logs
        private string array said
        private string array last
        private timer clock = CreateTimer()
        private unit array u
        private fogmodifier array fog
        private camerasetup setup = null
        private camerafield array field
        private integer tick = 0
    endglobals

    private function Log takes integer s, string what returns nothing
        set said[s] = said[s] + " (" + R2SW(TimerGetElapsed(clock), 0, 2) + " " + what + ")"
        call BlzFrameSetText(logs[s], said[s])
    endfunction

    private function YN takes boolean b returns string
        if b then
            return "1"
        endif
        return "0"
    endfunction

    private function StateAt takes player p, real x, real y returns string
        return YN(IsVisibleToPlayer(x, y, p)) + YN(IsFoggedToPlayer(x, y, p)) + YN(IsMaskedToPlayer(x, y, p))
    endfunction

    // Along a line: what each stretch of it is, from where.
    private function Ray takes player p, real x, real y, real dx, real dy, integer n returns string
        local integer i = 0
        local string was = ""
        local string now
        local string out = ""
        loop
            exitwhen i > n
            set now = StateAt(p, x + dx * i, y + dy * i)
            if now != was then
                set out = out + " " + now + "@" + I2S(i)
                set was = now
            endif
            set i = i + 1
        endloop
        return out
    endfunction

    // Said if it's other than it was.
    private function Rays takes integer s, player p, real x, real y, boolean all returns nothing
        local string now = "E" + Ray(p, x, y, 16, 0, 110)
        if all then
            set now = now + " N" + Ray(p, x, y, 0, 16, 110) + " W" + Ray(p, x, y, -16, 0, 110) + " S" + Ray(p, x, y, 0, -16, 110) + " NE" + Ray(p, x, y, 16, 16, 110)
        endif
        if now != last[s] then
            call Log(s, now)
            set last[s] = now
        endif
    endfunction

    // How far east it's seen, each 64 to the north.
    private function Outline takes integer s, player p, real x, real y returns nothing
        local integer j = -24
        local integer i
        local string out = "outline"
        loop
            exitwhen j > 24
            set i = 110
            loop
                exitwhen i < 0 or IsVisibleToPlayer(x + 16 * i, y + 64 * j, p)
                set i = i - 1
            endloop
            set out = out + " " + I2S(i)
            set j = j + 1
        endloop
        call Log(s, out)
    endfunction

    private function UnitTo takes unit w, player p returns string
        return YN(IsUnitVisible(w, p)) + YN(IsUnitFogged(w, p)) + YN(IsUnitMasked(w, p)) + YN(IsUnitInvisible(w, p)) + YN(IsUnitDetected(w, p))
    endfunction

    private function Units takes integer s returns nothing
        local integer i = 80
        local string now = ""
        loop
            exitwhen i > 86
            set now = now + " " + UnitTo(u[i], Player(8))
            set i = i + 1
        endloop
        if now != last[s] then
            call Log(s, now)
            set last[s] = now
        endif
    endfunction

    private function Cam takes nothing returns string
        local integer i = 0
        local string out = R2SW(GetCameraTargetPositionX(), 0, 1) + "," + R2SW(GetCameraTargetPositionY(), 0, 1) + "," + R2SW(GetCameraTargetPositionZ(), 0, 1) + " eye " + R2SW(GetCameraEyePositionX(), 0, 1) + "," + R2SW(GetCameraEyePositionY(), 0, 1) + "," + R2SW(GetCameraEyePositionZ(), 0, 1) + " f"
        loop
            exitwhen i > 6
            set out = out + " " + R2SW(GetCameraField(field[i]), 0, 3)
            set i = i + 1
        endloop
        return out
    endfunction

    private function Cams takes integer s returns nothing
        local string now = Cam()
        if now != last[s] then
            call Log(s, now)
            set last[s] = now
        endif
    endfunction

    private function Setup takes integer s returns nothing
        local integer i = 0
        local string out = "setup " + R2SW(CameraSetupGetDestPositionX(setup), 0, 1) + "," + R2SW(CameraSetupGetDestPositionY(setup), 0, 1)
        loop
            exitwhen i > 6
            set out = out + " " + R2SW(CameraSetupGetField(setup, field[i]), 0, 3)
            set i = i + 1
        endloop
        call Log(s, out)
    endfunction

    private function Make1 takes integer i, integer p, integer id, real x, real y returns nothing
        set u[i] = CreateUnit(Player(p), id, x, y, 0)
        call UnitAddAbility(u[i], 'Avul')
        call IssueImmediateOrder(u[i], "holdposition")
    endfunction

    // The fog's: 12 a second after 12.
    private function Fogs takes integer t returns nothing
        if t == 10 then
            set fog[3] = CreateFogModifierRadius(Player(3), FOG_OF_WAR_VISIBLE, 0, 0, 500, false, false)
            call SetFogStateRadius(Player(4), FOG_OF_WAR_VISIBLE, 0, 0, 500, false)
            call Rays(4, Player(4), 0, 0, true)
            set fog[5] = CreateFogModifierRadius(Player(5), FOG_OF_WAR_MASKED, GetUnitX(u[5]), GetUnitY(u[5]), 500, false, true)
            call FogModifierStart(fog[5])
            set fog[6] = CreateFogModifierRadius(Player(6), FOG_OF_WAR_MASKED, GetUnitX(u[6]), GetUnitY(u[6]), 500, false, false)
            call FogModifierStart(fog[6])
            set fog[7] = CreateFogModifierRect(Player(7), FOG_OF_WAR_FOGGED, Rect(-300, -300, 310, 330), false, false)
            call FogModifierStart(fog[7])
            call Rays(7, Player(7), 0, 0, true)
            call IssuePointOrder(u[1], "move", GetUnitX(u[1]) + 800, GetUnitY(u[1]))
        elseif t == 20 then
            call FogModifierStart(fog[3])
            call Rays(3, Player(3), 0, 0, true)
            set fog[8] = CreateFogModifierRadius(Player(7), FOG_OF_WAR_VISIBLE, 1000, 0, 300, false, false)
            call FogModifierStart(fog[8])
        elseif t == 30 then
            call RemoveUnit(u[2])
            call SetPlayerAlliance(Player(9), Player(10), ALLIANCE_SHARED_VISION, true)
            call Rays(10, Player(10), GetUnitX(u[9]), GetUnitY(u[9]), false)
        elseif t == 40 then
            call FogModifierStop(fog[3])
            call Rays(3, Player(3), 0, 0, true)
            call RemoveUnit(u[80])
            call SetUnitPosition(u[81], 1900, 0)
        elseif t == 50 then
            call FogModifierStart(fog[3])
            call SetFogStateRect(Player(4), FOG_OF_WAR_MASKED, Rect(-300, -300, 310, 330), false)
            call Rays(4, Player(4), 0, 0, true)
            call SetPlayerAlliance(Player(9), Player(10), ALLIANCE_SHARED_VISION, false)
            call DestroyFogModifier(fog[5])
            call FogModifierStop(fog[6])
        elseif t == 60 then
            call DestroyFogModifier(fog[3])
            call Rays(3, Player(3), 0, 0, true)
            call FogModifierStop(fog[7])
            call FogModifierStop(fog[8])
            set u[80] = null
            call Make1(87, 8, 'hfoo', 0, -700)
            call UnitAddAbility(u[87], 'Atru')
        elseif t == 70 then
            call SetFogStateRadius(Player(4), FOG_OF_WAR_FOGGED, 0, 0, 800, false)
            call Rays(4, Player(4), 0, 0, true)
            call UnitShareVision(u[9], Player(10), true)
        elseif t == 80 then
            call UnitShareVision(u[9], Player(10), false)
        elseif t == 120 then
            call SetFloatGameState(GAME_STATE_TIME_OF_DAY, 0)
        elseif t == 140 then
            call Outline(0, Player(0), GetUnitX(u[0]), GetUnitY(u[0]))
            call FogEnable(false)
            call Log(26, YN(IsFogEnabled()) + YN(IsFogMaskEnabled()))
        elseif t == 150 then
            call FogMaskEnable(false)
            call Log(26, YN(IsFogEnabled()) + YN(IsFogMaskEnabled()))
        elseif t == 160 then
            call FogEnable(true)
            call Log(26, YN(IsFogEnabled()) + YN(IsFogMaskEnabled()))
        elseif t == 170 then
            call FogMaskEnable(true)
            call SetFloatGameState(GAME_STATE_TIME_OF_DAY, 12)
            call Log(26, YN(IsFogEnabled()) + YN(IsFogMaskEnabled()))
        endif
        if t <= 30 or t >= 115 and t <= 180 then
            call Rays(0, Player(0), GetUnitX(u[0]), GetUnitY(u[0]), true)
        endif
        if t == 30 then
            call Outline(0, Player(0), GetUnitX(u[0]), GetUnitY(u[0]))
        endif
        if t <= 45 or t >= 135 and t <= 180 then
            call Rays(1, Player(1), 0, 0, false)
        endif
        if t <= 80 then
            call Rays(2, Player(2), 0, 0, false)
            call Rays(3, Player(3), 0, 0, false)
            call Rays(4, Player(4), 0, 0, false)
            call Rays(5, Player(5), GetUnitX(u[5]), GetUnitY(u[5]), false)
            call Rays(6, Player(6), GetUnitX(u[6]), GetUnitY(u[6]), false)
            call Rays(7, Player(7), 0, 0, false)
        endif
        if t <= 180 then
            call Units(8)
        endif
        if t <= 90 then
            call Rays(10, Player(10), GetUnitX(u[9]), GetUnitY(u[9]), false)
        endif
        // (The plateau: from below, from on it, flying.)
        if t == 20 then
            call Log(11, "low" + Ray(Player(11), 500, 1100, 16, 0, 90))
            call Log(11, "low NE" + Ray(Player(11), 500, 600, 16, 16, 85))
            call RemoveUnit(u[11])
            call Make1(11, 11, 'hfoo', 1088, 1100)
        elseif t == 50 then
            call Log(11, "high" + Ray(Player(11), 1088, 1100, -16, 0, 90))
            call RemoveUnit(u[11])
            call Make1(11, 11, 'hgry', 500, 1100)
        elseif t == 80 then
            call Log(11, "air" + Ray(Player(11), 500, 1100, 16, 0, 90))
            call RemoveUnit(u[11])
        endif
    endfunction

    // The camera's, a scene each two seconds.
    private function Cameras takes integer t returns nothing
        local integer s = 12 + t / 20
        if t == 20 then
            call SetCameraPosition(300, 200)
            call Cams(13)
        elseif t == 40 then
            call PanCameraToTimed(0, 0, 1)
            call Cams(14)
        elseif t == 60 then
            call PanCameraTo(500, 0)
            call Cams(15)
        elseif t == 80 then
            call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 1000, 1)
            call Cams(16)
        elseif t == 100 then
            call SetCameraField(CAMERA_FIELD_ANGLE_OF_ATTACK, 340, 0)
            call SetCameraField(CAMERA_FIELD_ROTATION, 45, 0)
            call SetCameraField(CAMERA_FIELD_FIELD_OF_VIEW, 60, 0)
            call SetCameraField(CAMERA_FIELD_ROLL, 10, 0)
            call SetCameraField(CAMERA_FIELD_FARZ, 4000, 0)
            call SetCameraField(CAMERA_FIELD_ZOFFSET, 100, 0)
            call Cams(17)
        elseif t == 120 then
            set setup = CreateCameraSetup()
            call Setup(18)
            call CameraSetupSetField(setup, CAMERA_FIELD_TARGET_DISTANCE, 1200, 1)
            call CameraSetupSetField(setup, CAMERA_FIELD_ANGLE_OF_ATTACK, 310, 0)
            call CameraSetupSetField(setup, CAMERA_FIELD_ROTATION, 100, 0)
            call CameraSetupSetDestPosition(setup, -300, 100, 1)
            call Setup(18)
            call CameraSetupApplyForceDuration(setup, true, 0)
            call Cams(18)
        elseif t == 130 then
            call SetCameraPosition(200, 0)
            call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 1500, 0)
        elseif t == 140 then
            call CameraSetupApply(setup, true, true)
            call Cams(19)
        elseif t == 160 then
            call ResetToGameCamera(1)
            call Cams(20)
        elseif t == 180 then
            call SetCameraBounds(-500, -400, -500, 300, 600, 300, 600, -400)
            call Log(21, "bounds " + R2SW(GetCameraBoundMinX(), 0, 1) + "," + R2SW(GetCameraBoundMinY(), 0, 1) + "," + R2SW(GetCameraBoundMaxX(), 0, 1) + "," + R2SW(GetCameraBoundMaxY(), 0, 1))
            call SetCameraPosition(1500, 1500)
            call Cams(21)
        elseif t == 190 then
            call PanCameraToTimed(-1500, 0, 0.5)
        elseif t == 200 then
            call AdjustCameraField(CAMERA_FIELD_TARGET_DISTANCE, 200, 0)
            call Cams(22)
        elseif t == 204 then
            call AdjustCameraField(CAMERA_FIELD_ROTATION, 30, 1)
        elseif t == 220 then
            call SetCameraTargetController(u[12], 0, 50, false)
            call IssuePointOrder(u[12], "move", 0, 200)
            call Cams(23)
        elseif t == 232 then
            call ResetToGameCamera(0)
            call Cams(23)
        elseif t == 240 then
            call SetCameraQuickPosition(100, 100)
            call PanCameraToTimed(0, 200, 2)
            call Cams(24)
        elseif t == 246 then
            call StopCamera()
            call Cams(24)
        elseif t == 252 then
            call SetCameraPosition(0, 0)
            call PanCameraToTimedWithZ(100, 0, 300, 0)
            call Cams(24)
        elseif t == 260 then
            call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 2000, 2)
            call Cams(25)
        elseif t == 265 then
            call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 1000, 1)
            call PanCameraToTimed(400, 100, 1)
            call Cams(25)
        elseif t == 270 then
            call PanCameraToTimed(0, 0, 1)
        endif
        if s <= 25 then
            call Cams(s)
        endif
    endfunction

    // The cells one sees, by rows from the south: the first, the last.
    private function Shape takes integer s, string what, player p returns nothing
        local integer j = -16
        local integer i
        local integer l
        local integer r
        local string out = what
        loop
            exitwhen j > 15
            set i = -16
            set l = 99
            loop
                exitwhen i > 15
                if IsVisibleToPlayer(i * 128 + 64, j * 128 + 64, p) then
                    if l == 99 then
                        set l = i
                    endif
                    set r = i
                endif
                set i = i + 1
            endloop
            if l != 99 then
                set out = out + " " + I2S(j) + ":" + I2S(l) + ":" + I2S(r)
            endif
            set j = j + 1
        endloop
        call Log(s, out)
    endfunction

    private function Gone takes nothing returns nothing
        call RemoveUnit(GetEnumUnit())
    endfunction

    private function Clear takes nothing returns nothing
        local group g = CreateGroup()
        call GroupEnumUnitsInRect(g, GetWorldBounds(), null)
        call ForGroup(g, function Gone)
    endfunction

    private function Seen1 takes integer s, player p, integer id, real x, real y returns nothing
        if u[100 + s] != null then
            call RemoveUnit(u[100 + s])
        endif
        set u[100 + s] = CreateUnit(p, id, x, y, 0)
    endfunction

    // By what's alone on the map: sight, each in its time.
    private function Shapes takes integer t returns nothing
        local integer i = 0
        if t == 25 then
            call Shape(38, "9 alone", Player(9))
        elseif t == 35 then
            call Shape(38, "9 shares", Player(9))
            call Shape(38, "10 shared", Player(10))
        elseif t == 75 then
            call Shape(38, "10 lent", Player(10))
        elseif t == 290 then
            call Clear()
        elseif t == 300 then
            loop
                exitwhen i == 12
                call Log(28, I2S(i) + " slot " + I2S(GetHandleId(GetPlayerSlotState(Player(i)))) + " by " + I2S(GetHandleId(GetPlayerController(Player(i)))))
                set i = i + 1
            endloop
            call Seen1(29, Player(0), 'hfoo', 0, 0)
            call Seen1(30, Player(1), 'hfoo', 0, 0)
            call Seen1(31, Player(2), 'hpea', 0, 0)
            call Shape(29, "0", Player(0))
            call Shape(30, "0", Player(1))
        elseif t == 310 then
            call Shape(29, "1", Player(0))
            call Shape(30, "1", Player(1))
            call Shape(31, "1", Player(2))
            call Seen1(32, Player(3), 'hfoo', 64, 64)
            call Seen1(33, Player(4), 'hfoo', 100, 30)
            call Seen1(34, Player(5), 'hgry', 0, 0)
            set fog[9] = CreateFogModifierRadius(Player(6), FOG_OF_WAR_VISIBLE, 64, 64, 500, false, false)
            call FogModifierStart(fog[9])
        elseif t == 330 then
            call Shape(30, "3", Player(1))
            call Shape(32, "2", Player(3))
            call Shape(33, "2", Player(4))
            call Shape(34, "2", Player(5))
            call Shape(35, "500", Player(6))
            call DestroyFogModifier(fog[9])
            set fog[9] = CreateFogModifierRadius(Player(6), FOG_OF_WAR_VISIBLE, 100, 30, 700, false, false)
            call FogModifierStart(fog[9])
            call Seen1(29, Player(0), 'hfoo', 64, 64)
            call SetFogStateRadius(Player(7), FOG_OF_WAR_VISIBLE, 64, 64, 300, false)
            call Shape(36, "300", Player(7))
        elseif t == 350 then
            call Shape(29, "64 64", Player(0))
            call Shape(35, "700", Player(6))
            call DestroyFogModifier(fog[9])
            set fog[9] = CreateFogModifierRadius(Player(6), FOG_OF_WAR_VISIBLE, 0, 0, 1000, false, false)
            call FogModifierStart(fog[9])
            call Seen1(29, Player(0), 'hfoo', 100, 30)
            call SetFogStateRadius(Player(7), FOG_OF_WAR_VISIBLE, 64, 64, 100, false)
            call Shape(36, "100", Player(7))
        elseif t == 370 then
            call Shape(29, "100 30", Player(0))
            call Shape(35, "1000", Player(6))
            call DestroyFogModifier(fog[9])
            set fog[9] = CreateFogModifierRect(Player(6), FOG_OF_WAR_VISIBLE, Rect(-320, -100, 300, 500), false, false)
            call FogModifierStart(fog[9])
            call Seen1(29, Player(0), 'hpea', 0, 0)
            call SetFogStateRect(Player(7), FOG_OF_WAR_VISIBLE, Rect(-256, -128, 256, 384), false)
            call Shape(36, "rect", Player(7))
        elseif t == 390 then
            call Shape(29, "hpea", Player(0))
            call Shape(35, "rect", Player(6))
            call Seen1(29, Player(0), 'hmtm', 0, 0)
            call SetFogStateRadius(Player(7), FOG_OF_WAR_VISIBLE, 0, 0, 128, false)
            call Shape(36, "128", Player(7))
        elseif t == 410 then
            call Shape(29, "hmtm", Player(0))
            call Seen1(29, Player(0), 'hhou', 0, 0)
            call SetFogStateRadius(Player(7), FOG_OF_WAR_VISIBLE, 0, 0, 600, false)
            call Shape(36, "600", Player(7))
        elseif t == 430 then
            call Shape(29, "hhou", Player(0))
            call Seen1(29, Player(0), 'hfoo', 700, 1100)
            call Seen1(37, Player(8), 'hfoo', 1088, 1100)
        elseif t == 450 then
            call Shape(29, "by the plateau", Player(0))
            call Shape(37, "on it", Player(8))
            call Seen1(29, Player(0), 'hfoo', 1088, 1100)
            call Seen1(37, Player(8), 'hgry', 700, 1100)
        elseif t == 470 then
            call Shape(29, "on it", Player(0))
            call Shape(37, "flying", Player(8))
            call Seen1(29, Player(0), 'hfoo', 0, 1000)
        elseif t == 490 then
            call Shape(29, "far west", Player(0))
            call Clear()
        elseif t == 495 then
            call Seen1(39, Player(1), 'hfoo', 64, 64)
            call SetPlayerAlliance(Player(1), Player(2), ALLIANCE_SHARED_VISION, true)
        elseif t == 503 then
            call Shape(39, "1", Player(1))
            call Shape(39, "2", Player(2))
            call SetPlayerAlliance(Player(1), Player(2), ALLIANCE_SHARED_VISION, false)
            call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_SHARED_VISION, true)
        elseif t == 513 then
            call Shape(39, "1", Player(1))
            call Shape(39, "0", Player(0))
        endif
    endfunction

    public function Shapes1 takes nothing returns nothing
        call Shapes(tick)
    endfunction

    private function Look takes nothing returns nothing
        set tick = tick + 1
        if tick == 1 then
            call BlzFrameSetText(step, "sight-1")
        elseif tick == 520 then
            call BlzFrameSetText(step, "end")
        endif
        call ExecuteFunc("CodeSight_Fogs1")
        call ExecuteFunc("CodeSight_Shapes1")
        call Cameras(tick)
    endfunction

    public function Fogs1 takes nothing returns nothing
        call Fogs(tick)
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        set field[0] = CAMERA_FIELD_TARGET_DISTANCE
        set field[1] = CAMERA_FIELD_FARZ
        set field[2] = CAMERA_FIELD_ANGLE_OF_ATTACK
        set field[3] = CAMERA_FIELD_FIELD_OF_VIEW
        set field[4] = CAMERA_FIELD_ROLL
        set field[5] = CAMERA_FIELD_ROTATION
        set field[6] = CAMERA_FIELD_ZOFFSET
        loop
            exitwhen i == SCENES
            set logs[i] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(i + 1), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(logs[i], FRAMEPOINT_TOPLEFT, 0.06, 0.55 - 0.013 * i)
            call BlzFrameSetScale(logs[i], 0.5)
            call BlzFrameSetEnable(logs[i], false)
            set said[i] = I2S(i) + ":"
            call BlzFrameSetText(logs[i], said[i])
            set i = i + 1
        endloop
        call TimerStart(clock, 1000, false, null)
        call FogEnable(true)
        call FogMaskEnable(true)
        call SetFloatGameState(GAME_STATE_TIME_OF_DAY, 12)
        call SuspendTimeOfDay(true)
        set i = 0
        loop
            exitwhen i == 144
            if i / 12 != ModuloInteger(i, 12) then
                call SetPlayerAlliance(Player(i / 12), Player(ModuloInteger(i, 12)), ALLIANCE_PASSIVE, true)
                call SetPlayerAlliance(Player(i / 12), Player(ModuloInteger(i, 12)), ALLIANCE_SHARED_VISION, false)
            endif
            set i = i + 1
        endloop
        call Make1(0, 0, 'hfoo', 0, 0)
        call Make1(1, 1, 'hfoo', -600, -200)
        call Make1(2, 2, 'hfoo', -200, 0)
        call Make1(5, 5, 'hfoo', -200, 200)
        call Make1(6, 6, 'hfoo', 200, -200)
        call Make1(9, 9, 'hfoo', -400, -400)
        call Make1(11, 11, 'hfoo', 500, 1100)
        call Make1(12, 0, 'hfoo', 0, -300)
        // The player 8's sees these of the player 9.
        call Make1(80, 8, 'hfoo', 0, -700)
        call Make1(81, 9, 'hfoo', 400, -700)
        call Make1(82, 9, 'hfoo', 1900, -1800)
        call Make1(83, 9, 'hfoo', -400, -900)
        call UnitAddAbility(u[83], 'Apiv')
        call Make1(84, 9, 'hhou', 800, -900)
        call Make1(85, 9, 'hhou', 1800, 1800)
        call Make1(86, 8, 'hhou', -1500, 1500)
        call Log(0, "at " + R2S(GetUnitX(u[0])) + "," + R2S(GetUnitY(u[0])))
        call Log(5, "at " + R2S(GetUnitX(u[5])) + "," + R2S(GetUnitY(u[5])))
        call Log(6, "at " + R2S(GetUnitX(u[6])) + "," + R2S(GetUnitY(u[6])))
        call Log(9, "at " + R2S(GetUnitX(u[9])) + "," + R2S(GetUnitY(u[9])))
        call Cams(12)
        call Rays(0, Player(0), 0, 0, true)
        call Units(8)
        call TimerStart(CreateTimer(), 0.1, true, function Look)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
