// A way of the fog each second, from one place low over the ground, shallow
// water to the left, deep to the right, up to the sky; its name on the screen.
library ReforgedFog initializer Init

    globals
        private integer step = 0
    endglobals

    private function Plain takes nothing returns nothing
        call ResetTerrainFog()
        call SetTerrainFogEx(0, 500.0, 4000.0, 0.0, 0.8, 0.6, 0.3)
    endfunction

    private function Step takes nothing returns nothing
        local string s = ""
        if step == 0 then
            set s = "the map's"
        elseif step == 1 then
            set s = "linear, the game's"
            call Plain()
        elseif step == 2 then
            set s = "linear by the natives, one each"
            call ResetTerrainFog()
            call BlzSetTerrainFogStyle(FOG_STYLE_LINEAR)
            call BlzSetTerrainFogZStart(500.0)
            call BlzSetTerrainFogZEnd(4000.0)
            call BlzSetTerrainFogDensity(0.0)
            call BlzSetTerrainFogColor(0.8, 0.6, 0.3)
        elseif step == 3 then
            set s = "linear, over the sky"
            call BlzSetTerrainFogDrawOverSky(true)
        elseif step == 4 then
            set s = "linear, a layer 0 to 300, over the sky"
            call BlzSetTerrainFogHeightEnd(300.0)
        elseif step == 5 then
            set s = "exponential"
            call Plain()
            call BlzSetTerrainFogStyle(FOG_STYLE_EXP)
            call BlzSetTerrainFogDensity(0.0006)
        elseif step == 6 then
            set s = "exponential 2"
            call BlzSetTerrainFogStyle(FOG_STYLE_EXP2)
        elseif step == 7 then
            set s = "new exponential, from 1500 on"
            call BlzSetTerrainFogStyle(FOG_STYLE_NEW_EXP)
            call BlzSetTerrainFogZStart(1500.0)
        elseif step == 8 then
            set s = "new exponential 2, from 1500 on"
            call BlzSetTerrainFogStyle(FOG_STYLE_NEW_EXP_2)
        elseif step == 9 then
            set s = "a layer looked through, 100 to 400"
            call SetTerrainFogExV(3, 0.0, 0.0, 0.002, 100.0, 400.0, 0.0, 0.0, 0.8, 0.6, 0.3)
        elseif step == 10 then
            set s = "the layer, over the sky"
            call BlzSetTerrainFogDrawOverSky(true)
        elseif step == 11 then
            set s = "the second fog alone, 1000 to 2500, half"
            call ResetTerrainFog()
            call SetTerrainFogEx(0, 90000.0, 99000.0, 0.0, 0.8, 0.6, 0.3)
            call BlzSetTerrainFogLinearStart(1000.0)
            call BlzSetTerrainFogLinearEnd(2500.0)
            call BlzSetTerrainFogMaxLinearDensity(0.5)
        elseif step == 12 then
            set s = "SetTerrainFogEx of style 4, from 1500 on"
            call ResetTerrainFog()
            call SetTerrainFogEx(4, 1500.0, 0.0, 0.0006, 0.8, 0.6, 0.3)
        elseif step == 13 then
            set s = "reset"
            call ResetTerrainFog()
        endif
        call ClearTextMessages()
        call DisplayTimedTextToPlayer(GetLocalPlayer(), 0.0, 0.0, 5.0, s)
        set step = step + 1
        if step > 14 then
            call EndGame(false)
        endif
    endfunction

    private function Init takes nothing returns nothing
        local integer i = 0
        call SetTimeOfDay(12.0)
        call SuspendTimeOfDay(true)
        call FogEnable(false)
        call FogMaskEnable(false)
        call SetSkyModel("Environment\\Sky\\LordaeronSummerSky\\LordaeronSummerSky.mdl")
        call SetCameraField(CAMERA_FIELD_ANGLE_OF_ATTACK, 350.0, 0.0)
        call SetCameraField(CAMERA_FIELD_FARZ, 10000.0, 0.0)
        call SetCameraField(CAMERA_FIELD_ZOFFSET, 150.0, 0.0)
        call SetCameraPosition(64.0, -900.0)
        // On the ground between the waters, a footman, a tree, a fire in a
        // row; on the deep water a ship, over it a gryphon.
        loop
            exitwhen i == 9
            call CreateUnit(Player(0), 'hfoo', -30.0, -1000.0 + 500.0 * i, 270.0)
            call CreateDestructable('LTlt', 210.0, -1000.0 + 500.0 * i, 0.0, 1.0, 0)
            call AddSpecialEffect("Environment\\SmallBuildingFire\\SmallBuildingFire0.mdl", -170.0, -1000.0 + 500.0 * i)
            call SetUnitFlyHeight(CreateUnit(Player(0), 'hgry', 650.0, -1000.0 + 500.0 * i, 270.0), 400.0, 0.0)
            call CreateUnit(Player(0), 'hbot', 1000.0, -800.0 + 700.0 * i, 270.0)
            set i = i + 1
        endloop
        call TimerStart(CreateTimer(), 1.0, true, function Step)
    endfunction

endlibrary
