// A way of the water each second: shallow to the left, deep to the right,
// first from low over the ground, then from the game's camera, then by night;
// then near over the deep and over the shallow, no shore in sight: nothing
// moves there (WC3RUN_WATER_STILL=1), and the ways that change nothing are the
// same to the byte. `shots.sh` has the ways' names, in this order. At 5.5 s it
// saves itself, a look set: loaded, the picture has it.
library ReforgedWater initializer Init

    globals
        private integer step = 0
        private constant integer WAYS = 24
    endglobals

    // As World Editor writes it with nothing changed.
    private function Defaults takes nothing returns nothing
        call SetHDWaterParamsEx(255, 255, 255, true, 20, 0, 100, 10, 0, 50, 100, 100)
    endfunction

    private function Way takes integer way returns nothing
        call Defaults()
        if way == 2 then
            call BlzSetHDWaterColor(255, 110, 60)
        elseif way == 3 then
            call BlzSetHDWaterColor(255, 110, 60)
            call BlzSetHDWaterColorOverride(false)
        elseif way == 4 then
            call BlzSetHDWaterMinOpacity(70)
        elseif way == 5 then
            call BlzSetHDWaterMinOpacity(100)
        elseif way == 6 then
            call BlzSetHDWaterMaxOpacity(40)
        elseif way == 7 then
            call BlzSetHDWaterMaxOpacity(-5)
        elseif way == 8 then
            call BlzSetHDWaterReflectivity(0)
        elseif way == 9 then
            call BlzSetHDWaterReflectivity(40)
        elseif way == 10 then
            call BlzSetHDWaterReflectivity(500)
        elseif way == 11 then
            call BlzSetHDWaterEnvMapStrength(0)
        elseif way == 12 then
            call BlzSetHDWaterEmissivity(50)
        elseif way == 13 then
            call BlzSetHDWaterEmissivity(100)
        elseif way == 14 then
            call BlzSetHDWaterEdgeSoftness(0)
        elseif way == 15 then
            call BlzSetHDWaterEdgeSoftness(100)
        elseif way == 16 then
            call BlzSetHDWaterReflectivity(100)
            call BlzSetHDWaterWaveStrength(0)
        elseif way == 17 then
            call BlzSetHDWaterWaveStrength(0)
        elseif way == 18 then
            call BlzSetHDWaterVertexDisplacement(0)
        elseif way == 19 then
            call BlzSetHDWaterVertexDisplacement(60)
        elseif way == 20 then
            call BlzSetHDWaterVertexDisplacement(100)
        elseif way == 21 then
            call SetHDWaterParams(120, 255, 190, true, 100, 60, 100, 60, 60, 20, 50)
        elseif way == 22 then
            // With the game's own colour, half seen through.
            call SetWaterBaseColor(255, 160, 160, 128)
            call BlzSetHDWaterMinOpacity(70)
        elseif way == 23 then
            // A layer of fog over it.
            call SetWaterBaseColor(255, 255, 255, 255)
            call BlzSetHDWaterVertexDisplacement(100)
            call BlzSetHDWaterMinOpacity(70)
            call SetTerrainFogExV(3, 0.0, 0.0, 0.002, 100.0, 400.0, 0.0, 0.0, 0.8, 0.6, 0.3)
        endif
    endfunction

    private function Look takes real angle, real distance, real height, real x, real y returns nothing
        call SetCameraField(CAMERA_FIELD_ANGLE_OF_ATTACK, angle, 0.0)
        call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, distance, 0.0)
        call SetCameraField(CAMERA_FIELD_ZOFFSET, height, 0.0)
        call SetCameraField(CAMERA_FIELD_FARZ, 10000.0, 0.0)
        call SetCameraPosition(x, y)
    endfunction

    private function Step takes nothing returns nothing
        local integer view = step / WAYS
        local integer way = ModuloInteger(step, WAYS)
        if view > 2 then
            set way = step - 3 * WAYS
            set view = 3 + way / 4
            set way = ModuloInteger(way, 4)
            if way == 2 then
                set way = 3
            elseif way == 3 then
                set way = 18
            endif
        endif
        if way == 0 then
            call ResetTerrainFog()
            call SetWaterBaseColor(255, 255, 255, 255)
            if view == 0 then
                call Look(340.0, 1650.0, 0.0, 0.0, -700.0)
            elseif view == 1 then
                call Look(304.0, 1650.0, 0.0, 200.0, -500.0)
            elseif view == 2 then
                call SetTimeOfDay(0.0)
                call Look(340.0, 1650.0, 0.0, 0.0, -700.0)
            elseif view == 3 then
                call SetTimeOfDay(12.0)
                call Look(304.0, 700.0, 0.0, 960.0, 0.0)
            elseif view == 4 then
                call Look(304.0, 700.0, 0.0, -768.0, 0.0)
            else
                call EndGame(false)
                return
            endif
        endif
        if step > 0 then
            call Way(way)
        endif
        set step = step + 1
    endfunction

    private function Start takes nothing returns nothing
        call Step()
        call TimerStart(GetExpiredTimer(), 1.0, true, function Step)
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("reforged-water.w3z")
    endfunction

    private function Init takes nothing returns nothing
        local integer i = 0
        call SetTimeOfDay(12.0)
        call SuspendTimeOfDay(true)
        call FogEnable(false)
        call FogMaskEnable(false)
        call ShowInterface(false, 0.0)
        loop
            exitwhen i == 9
            call CreateDestructable('LTlt', -100.0, -1000.0 + 400.0 * i, 0.0, 1.3, ModuloInteger(i, 4))
            call CreateDestructable('LTlt', 230.0, -1200.0 + 400.0 * i, 90.0, 1.3, ModuloInteger(i, 4))
            call CreateDestructable('LTlt', 1230.0, -1000.0 + 400.0 * i, 0.0, 1.3, ModuloInteger(i, 4))
            call CreateDestructable('LTrc', 960.0, -1000.0 + 400.0 * i, 0.0, 1.0, 0)
            call CreateDestructable('LTrc', -700.0, -1100.0 + 400.0 * i, 90.0, 1.0, 0)
            call CreateDestructable('LTrc', -960.0, -1000.0 + 400.0 * i, 0.0, 1.5, 0)
            set i = i + 1
        endloop
        call TimerStart(CreateTimer(), 3.0, false, function Start)
        call TimerStart(CreateTimer(), 5.5, false, function Save)
    endfunction

endlibrary
