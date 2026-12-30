// What UjAPI hasn't: the fog, pathing with who's there, lamps' shadows,
// talents, a cinematic's switch.
library ReforgedWorldMore requires ReforgedLines

    globals
        private destructable tree
        private unit farm
        private unit walker
        private unit flyer
    endglobals

    // Both natives' answers for each type of pathing: 1 off, 0 on.
    private function Pathing takes string what, real x, real y returns nothing
        local integer i = 0
        local string ground = ""
        local string all = ""
        loop
            exitwhen i > 8
            if IsTerrainPathable(x, y, ConvertPathingType(i)) then
                set ground = ground + "1"
            else
                set ground = ground + "0"
            endif
            if BlzIsTerrainPathableEx(x, y, ConvertPathingType(i)) then
                set all = all + "1"
            else
                set all = all + "0"
            endif
            set i = i + 1
        endloop
        call Say("pathing, " + what, ground + " " + all)
    endfunction

    function MoreRun takes nothing returns nothing
        call BlzSetTerrainFogHeightEnd(100.0)
        call ResetTerrainFog()
        set tree = CreateDestructable('LTlt', 512.0, 512.0, 0.0, 1.0, 0)
        set farm = CreateUnit(Player(0), 'hhou', -512.0, 512.0, 270.0)
        set walker = CreateUnit(Player(0), 'hfoo', 512.0, -512.0, 270.0)
        set flyer = CreateUnit(Player(0), 'hgry', -512.0, -512.0, 270.0)
        call SetUnitPathing(CreateUnit(Player(0), 'hfoo', 0.0, -900.0, 270.0), false)
    endfunction

    function MoreLines takes nothing returns nothing
        local unit u
        local integer points
        call Pathing("nobody", 0.0, 900.0)
        call Pathing("a tree", GetDestructableX(tree), GetDestructableY(tree))
        call Pathing("a farm", GetUnitX(farm), GetUnitY(farm))
        call Pathing("a footman", GetUnitX(walker), GetUnitY(walker))
        call Pathing("a gryphon", GetUnitX(flyer), GetUnitY(flyer))
        call Pathing("one without collision", 0.0, -900.0)
        call Pathing("past the map", 99999.0, 99999.0)
        call SetTerrainPathable(900.0, 0.0, PATHING_TYPE_WALKABILITY, false)
        call Pathing("made unwalkable", 900.0, 0.0)
        call KillDestructable(tree)
        call RemoveUnit(walker)
        call Say("lamps at first", I2S(BlzGetMinShadowCastingPointLightCount()))
        call BlzSetMinShadowCastingPointLightCount(-3)
        call Say("lamps, less than none", I2S(BlzGetMinShadowCastingPointLightCount()))
        call BlzSetMinShadowCastingPointLightCount(4)
        call BlzSetCinematicEnabledDE(true)
        call BlzSetCinematicEnabledDE(false)
        set u = CreateUnit(Player(0), 'Hpal', 0.0, 300.0, 270.0)
        call SelectHeroSkill(u, 'AHhb')
        set points = GetHeroSkillPoints(u)
        call BlzResetUnitTalents(u)
        call BlzResetUnitTalents(null)
        call Say("skills stay", I2S(points) + " " + I2S(GetHeroSkillPoints(u)) + " " + I2S(GetUnitAbilityLevel(u, 'AHhb')))
        call RemoveUnit(u)
        set u = null
    endfunction

    // Kept through the save. A layer, the second fog, the sky; set by all
    // the natives, wrong values first.
    function MoreSet takes nothing returns nothing
        call Pathing("a tree cut", GetDestructableX(tree), GetDestructableY(tree))
        call Pathing("a footman gone", 512.0, -512.0)
        call SetSkyModel("Environment\\Sky\\LordaeronSummerSky\\LordaeronSummerSky.mdl")
        call SetCameraField(CAMERA_FIELD_ANGLE_OF_ATTACK, 352.0, 0.0)
        call SetCameraField(CAMERA_FIELD_FARZ, 10000.0, 0.0)
        call SetCameraField(CAMERA_FIELD_ZOFFSET, 150.0, 0.0)
        call BlzSetTerrainFogStyle(null)
        call BlzSetTerrainFogStyle(ConvertFogStyle(77))
        call BlzSetTerrainFogStyle(ConvertFogStyle(-1))
        call BlzSetTerrainFogColor(-5.0, 9.0, 0.5)
        call BlzSetTerrainFogDensity(-1.0)
        call BlzSetTerrainFogMaxLinearDensity(7.0)
        call SetTerrainFogExV(3, 300.0, 5000.0, 0.004, 100.0, 400.0, 1500.0, 4000.0, 0.8, 0.6, 0.3)
        call BlzSetTerrainFogMaxLinearDensity(0.5)
        call BlzSetTerrainFogDrawOverSky(true)
    endfunction

    function MoreAfter takes nothing returns nothing
        call Say("lamps after", I2S(BlzGetMinShadowCastingPointLightCount()))
        call Pathing("made unwalkable, after", 900.0, 0.0)
        call Pathing("a farm, after", GetUnitX(farm), GetUnitY(farm))
    endfunction

endlibrary
