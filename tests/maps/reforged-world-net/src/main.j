// The fog of the first player alone; pathing, tags and what does nothing
// asked by both: the lines must be the same, the turns' checksums too. In a
// game of two no checkpoint is written, as SaveGame writes none.
library ReforgedWorldNet initializer Init

    globals
        private string array lines
        private integer count = 0
        private unit array footmen
        private unit farm
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
    endfunction

    private function B takes boolean b returns string
        if b then
            return "yes"
        endif
        return "no"
    endfunction

    private function First takes nothing returns boolean
        return GetLocalPlayer() == Player(0)
    endfunction

    private function Paths takes string what returns nothing
        call Say(what + ": " + B(BlzIsTerrainPathableEx(GetUnitX(farm), GetUnitY(farm), PATHING_TYPE_WALKABILITY)) + " " + B(BlzIsTerrainPathableEx(GetUnitX(footmen[0]), GetUnitY(footmen[0]), PATHING_TYPE_WALKABILITY)) + " " + B(BlzIsTerrainPathableEx(0.0, 700.0, PATHING_TYPE_WALKABILITY)))
    endfunction

    // By their numbers: where each player starts, 1.26a's priorities kept.
    private function Starts takes nothing returns nothing
        local integer p = 0
        loop
            exitwhen p == 2
            call Say("start of " + I2S(p) + ": " + I2S(GetPlayerStartLocation(Player(p))) + " at " + R2S(GetStartLocationX(GetPlayerStartLocation(Player(p)))) + " " + R2S(GetStartLocationY(GetPlayerStartLocation(Player(p)))) + ", prio " + I2S(GetStartLocPrioSlot(p, 0)) + " " + I2S(GetHandleId(GetStartLocPrio(p, 0))))
            set p = p + 1
        endloop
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
        call PreloadGenEnd("Logs\\wc3run-reforged-world-net-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    private function Go takes nothing returns nothing
        call TriggerSleepAction(1.0)
        if First() then
            call SetTerrainFogExV(3, 0.0, 0.0, 0.002, 100.0, 400.0, 1000.0, 3000.0, 0.8, 0.6, 0.3)
            call BlzSetTerrainFogMaxLinearDensity(0.5)
            call BlzSetTerrainFogDrawOverSky(true)
            call BlzSetMinShadowCastingPointLightCount(4)
        endif
        call Starts()
        call Paths("paths")
        call Say(ParseTags("<AHhb,DataA1>"))
        call IssuePointOrder(footmen[0], "move", 300.0, 300.0)
        call IssuePointOrder(footmen[1], "move", -300.0, 300.0)
        call TriggerSleepAction(4.0)
        call Paths("paths after a walk")
        call SetMaxCheckpointSaves(1)
        call SaveGameCheckpoint("reforged-world-net.w3z", true)
        call BlzResetUnitTalents(footmen[0])
        call SetEnemyStartLocPrio(0, 0, 1, MAP_LOC_PRIO_HIGH)
        call TriggerSleepAction(2.0)
        if First() then
            call BlzSetTerrainFogStyle(FOG_STYLE_NEW_EXP)
            call BlzSetTerrainFogZStart(500.0)
            call BlzSetTerrainFogZEnd(3000.0)
            call BlzSetTerrainFogDensity(0.001)
            call BlzSetTerrainFogColor(0.2, 0.4, 0.9)
            call BlzSetTerrainFogHeightStart(0.0)
            call BlzSetTerrainFogHeightEnd(500.0)
            call BlzSetTerrainFogLinearStart(500.0)
            call BlzSetTerrainFogLinearEnd(900.0)
        endif
        call TriggerSleepAction(3.0)
        if First() then
            call ResetTerrainFog()
        endif
        call TriggerSleepAction(2.0)
        call Paths("at the end")
        call Write()
    endfunction

    private function Init takes nothing returns nothing
        local trigger go = CreateTrigger()
        local integer p = 0
        call FogEnable(false)
        call FogMaskEnable(false)
        loop
            exitwhen p == 2
            set footmen[p] = CreateUnit(Player(p), 'hfoo', -100.0 + 200.0 * p, -100.0, 270.0)
            set p = p + 1
        endloop
        set farm = CreateUnit(Player(0), 'hhou', 512.0, 512.0, 270.0)
        call TriggerAddAction(go, function Go)
        call TriggerExecute(go)
        set go = null
    endfunction

endlibrary
