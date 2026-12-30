// The screen's transitions in saves and in a replay
// (tests/maps/transitions-saves.sh). By the game's time:
//   2 s  CrossZoom set, then a red CircleIris of 4 s
//   3 s  the screen frozen, the camera away
//   4 s  saved while it's frozen ("frozen")
//   5 s  the transition; 7 s saved in its middle ("midway": in a window
//   640 wide, there instead: the game writes a map's first SaveGame alone)
//   A save loaded: at 2 s a transition by what the save kept (red again),
//   at 4 s saved again ("again"; not of that one's).
//   Not loaded: at 10 s what one player alone does (by the size of the
//   window: another in the replay), then fights and random numbers for the
//   turns' checksums, at 20 s the game ends (its replay written).
library TransitionsSaves initializer Begin
    native ScreenFreeze     takes nothing returns nothing
    native ScreenTransitionName takes string name returns boolean
    native ScreenTransitionTime takes real seconds returns nothing
    native ScreenTransitionRealParam takes string param, real value returns boolean
    native ScreenTransitionVectorParam takes string param, real x, real y returns boolean
    native ScreenTransitionColorParam takes string param, integer red, integer green, integer blue, integer alpha returns boolean
    native ScreenTransitionTextureParam takes string param, string path returns boolean
    native ScreenTransitionStart takes nothing returns nothing

    native BlzGetLocalClientWidth takes nothing returns integer

    globals
        private boolean Loaded = false
        private boolean Again = false
        private timer T = CreateTimer()
        private timer After = CreateTimer()
    endglobals

    // A company at one place, buildings at the other.
    private function Scene takes nothing returns nothing
        local integer i = 0
        call FogEnable(false)
        call FogMaskEnable(false)
        call SetFloatGameState(GAME_STATE_TIME_OF_DAY, 12)
        loop
            exitwhen i == 12
            call CreateUnit(Player(0), 'hfoo', -450 + 80 * i, 100, 270)
            call CreateUnit(Player(1), 'hkni', -450 + 80 * i, 300, 270)
            set i = i + 1
        endloop
        call CreateUnit(Player(0), 'hcas', 1500, 1600, 270)
        call CreateUnit(Player(1), 'hgtw', 1000, 1400, 270)
        call CreateUnit(Player(2), 'hbar', 2000, 1400, 270)
    endfunction

    private function End takes nothing returns nothing
        call EndGame(false)
    endfunction

    private function Random takes nothing returns nothing
        call CreateUnit(Player(0), 'hfoo', GetRandomReal(-400, 400), -300, GetRandomReal(0, 360))
        call CreateUnit(Player(1), 'hrif', GetRandomReal(-400, 400), 600, GetRandomReal(0, 360))
    endfunction

    // A picture of one player's alone, by every native; strings made in it.
    private function Alone takes nothing returns nothing
        local string s
        if BlzGetLocalClientWidth() == 1200 or BlzGetLocalClientWidth() == 2400 then
            call ScreenFreeze()
            set s = "Lu" + "maWipe"
            call ScreenTransitionName(s)
            call ScreenTransitionTextureParam("lu" + "ma", "UI\\Minimap\\minimap-gold.blp")
            call ScreenTransitionName("Circle" + "Iris")
            call ScreenTransitionVectorParam("cen" + "ter", 0.2, 0.2)
            call ScreenTransitionColorParam("back" + "Color", 0, 0, 255, 255)
            call ScreenTransitionName("No" + "Such")
            call ScreenTransitionName("Cross" + "Zoom")
            call ScreenTransitionRealParam("stren" + "gth", 0.9)
            call ScreenTransitionTime(3)
            call ScreenTransitionStart()
        endif
        set s = null
        call TimerStart(T, 0.5, true, function Random)
        call TimerStart(After, 10, false, function End)
    endfunction

    // The window 640 wide (its pixels, twice as many on a display of scale 2).
    private function Small takes nothing returns boolean
        return BlzGetLocalClientWidth() == 640 or BlzGetLocalClientWidth() == 1280
    endfunction

    private function Midway takes nothing returns nothing
        if Small() then
            call SaveGame("midway.w3z")
        endif
        if not Loaded then
            call TimerStart(After, 3, false, function Alone)
        endif
    endfunction

    private function Go takes nothing returns nothing
        call ScreenTransitionStart()
        call TimerStart(T, 2, false, function Midway)
    endfunction

    private function Frozen takes nothing returns nothing
        if not Small() then
            call SaveGame("frozen.w3z")
        endif
        call TimerStart(T, 1, false, function Go)
    endfunction

    private function Freeze takes nothing returns nothing
        call ScreenFreeze()
        call SetCameraPosition(1500, 1500)
        call TimerStart(T, 1, false, function Frozen)
    endfunction

    private function Set takes nothing returns nothing
        call ScreenTransitionName("CrossZoom")
        call ScreenTransitionRealParam("strength", 1)
        call ScreenTransitionName("CircleIris")
        call ScreenTransitionColorParam("backColor", 255, 0, 0, 255)
        call ScreenTransitionTime(4)
        call TimerStart(T, 1, false, function Freeze)
    endfunction

    private function SaveAgain takes nothing returns nothing
        set Again = true
        call SaveGame("again.w3z")
    endfunction

    private function GoLoaded takes nothing returns nothing
        call ScreenTransitionStart()
        call SetCameraPosition(0, 0)
        if not Again then
            call TimerStart(After, 2, false, function SaveAgain)
        endif
    endfunction

    private function OnLoad takes nothing returns boolean
        set Loaded = true
        call PauseTimer(After)
        call TimerStart(T, 2, false, function GoLoaded)
        return false
    endfunction

    private function Begin takes nothing returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterGameEvent(t, EVENT_GAME_LOADED)
        call TriggerAddCondition(t, Condition(function OnLoad))
        call TimerStart(CreateTimer(), 0, false, function Scene)
        call TimerStart(T, 2, false, function Set)
    endfunction
endlibrary
