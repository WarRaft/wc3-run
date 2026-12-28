// The screen's transitions (src/game/screen.rs; tests/maps/transitions.sh):
// what the natives return, a picture frozen while the camera goes away
// beneath, taken away by a transition; the settings kept in a save; from
// the loading screen to the game by a blue iris.
library Transitions initializer StartTransitions
    native ScreenFreeze     takes nothing returns nothing
    native ScreenTransitionName takes string name returns boolean
    native ScreenTransitionTime takes real seconds returns nothing
    native ScreenTransitionRealParam takes string param, real value returns boolean
    native ScreenTransitionVectorParam takes string param, real x, real y returns boolean
    native ScreenTransitionColorParam takes string param, integer red, integer green, integer blue, integer alpha returns boolean
    native ScreenTransitionTextureParam takes string param, string path returns boolean
    native ScreenTransitionStart takes nothing returns nothing
    native EnableLoadingPressAKey takes boolean enable returns nothing

    globals
        timer T = CreateTimer()
        integer Failed = 0
        integer Done = 0
    endglobals

    function Is takes string what, boolean is, boolean want returns nothing
        set Done = Done + 1
        if is != want then
            set Failed = Failed + 1
            call Preload("FAILED: " + what)
        endif
    endfunction

    function Third takes nothing returns nothing
        // No name that's there: a plain fade, no screen left frozen.
        call SetCameraPosition(0, 0)
        call Is("no such transition", ScreenTransitionName("NoSuchThing"), false)
        call Is("a parameter of none", ScreenTransitionRealParam("strength", 1), false)
        call ScreenTransitionTime(2)
        call ScreenTransitionStart()
    endfunction

    function Second takes nothing returns nothing
        // As it was set before the save.
        call ScreenTransitionStart()
        call TimerStart(T, 6, false, function Third)
    endfunction

    function First takes nothing returns nothing
        call PreloadGenClear()
        call PreloadGenStart()
        call Is("CrossZoom", ScreenTransitionName("CrossZoom"), true)
        call Is("CrossZoom.strength", ScreenTransitionRealParam("strength", 5), true)
        call Is("CrossZoom.strengh", ScreenTransitionRealParam("strengh", 1), false)
        call Is("crosszoom", ScreenTransitionName("crosszoom"), false)
        call Is("LumaWipe", ScreenTransitionName("LumaWipe"), true)
        call Is("LumaWipe.luma", ScreenTransitionTextureParam("luma", "UI\\Minimap\\minimap-gold.blp"), true)
        call Is("LumaWipe.lum", ScreenTransitionTextureParam("lum", "UI\\Minimap\\minimap-gold.blp"), false)
        call Is("CircleIris", ScreenTransitionName("CircleIris"), true)
        call Is("CircleIris.center", ScreenTransitionVectorParam("center", 0.5, 0.75), true)
        call Is("CircleIris.center, a colour", ScreenTransitionColorParam("center", 1, 2, 3, 4), false)
        call Is("CircleIris.backColor", ScreenTransitionColorParam("backColor", 255, 0, 0, 255), true)
        call ScreenTransitionTime(4)
        call Preload(I2S(Done) + " checked, " + I2S(Failed) + " failed")
        call PreloadGenEnd("Logs\\wc3run-transitions.txt")
        call SaveGame("wc3run-transitions.w3z")
        call ScreenFreeze()
        call SetCameraPosition(1500, 1500)
        call TimerStart(T, 3, false, function Second)
    endfunction

    // A company at one place, buildings at the other.
    function Scene takes nothing returns nothing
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

    function OnLoad takes nothing returns boolean
        call TimerStart(T, 2, false, function Second)
        return false
    endfunction

    function StartTransitions takes nothing returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterGameEvent(t, EVENT_GAME_LOADED)
        call TriggerAddCondition(t, Condition(function OnLoad))
        call TimerStart(CreateTimer(), 0, false, function Scene)
        call TimerStart(T, 2, false, function First)
        // Its loading screen (its own) would wait for a key.
        call EnableLoadingPressAKey(false)
        // Asked while the map loads: from the loading screen to the game.
        call ScreenTransitionName("CircleIris")
        call ScreenTransitionColorParam("backColor", 0, 0, 255, 255)
        call ScreenTransitionTime(1.5)
        call ScreenTransitionStart()
    endfunction
endlibrary
