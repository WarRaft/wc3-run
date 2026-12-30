// What Reforged's natives of special effects give, a line each, to
// Logs\wc3run-reforged-effects.txt at 12 s: run on ours and on UjAPI, the
// lines compared. At 9 s it saves itself: loaded, it writes the same
// lines, what's asked again after the save among them. At 15 s the game
// ends: its replay does it all once more (tests/maps/reforged.sh). What's
// seen is laid out in rows before the camera (rows.j), an unchanged one at
// the left of each: looked at by pictures, in the loaded game too.
library ReforgedEffects initializer Init requires ReforgedRows, ReforgedGone

    globals
        private effect kept
        private effect worn
    endglobals

    private function At3 takes string what, effect e returns nothing
        call Say(what, R2S(BlzGetLocalSpecialEffectX(e)) + ", " + R2S(BlzGetLocalSpecialEffectY(e)) + ", " + R2S(BlzGetLocalSpecialEffectZ(e)))
    endfunction

    private function Places takes nothing returns nothing
        local effect e = AddSpecialEffect(ReforgedRows_FOOTMAN, -1100.0, 700.0)
        local effect none = null
        local location l = Location(-1050.0, 650.0)
        local unit u = CreateUnit(Player(0), 'hfoo', -1100.0, 500.0, 0.0)
        local effect on = AddSpecialEffectTarget(ReforgedRows_FOOTMAN, u, "overhead")
        call At3("made", e)
        call BlzSetSpecialEffectX(e, -1000.0)
        call At3("x", e)
        call BlzSetSpecialEffectY(e, 750.0)
        call At3("y", e)
        call BlzSetSpecialEffectZ(e, 333.0)
        call At3("z", e)
        call BlzSetSpecialEffectX(e, -1010.5)
        call At3("x again", e)
        call BlzSetSpecialEffectPositionLoc(e, l)
        call At3("at a location", e)
        call BlzSetSpecialEffectHeight(e, 50.0)
        call At3("height", e)
        call BlzSetSpecialEffectPosition(e, -1100.0, 700.0, -20.0)
        call At3("position", e)
        call BlzSetSpecialEffectPosition(e, 99999.0, -99999.0, 5000.0)
        call At3("out of the map", e)
        call BlzSetSpecialEffectPositionLoc(e, null)
        call Say("scale", R2S(BlzGetSpecialEffectScale(e)))
        call BlzSetSpecialEffectScale(e, 2.5)
        call Say("scale", R2S(BlzGetSpecialEffectScale(e)))
        call BlzSetSpecialEffectMatrixScale(e, 2.0, 3.0, 4.0)
        call Say("scale by the axes", R2S(BlzGetSpecialEffectScale(e)))
        call BlzSetSpecialEffectScale(e, -1.0)
        call Say("scale -1", R2S(BlzGetSpecialEffectScale(e)))
        call BlzSetSpecialEffectScale(e, 0.0)
        call Say("scale 0", R2S(BlzGetSpecialEffectScale(e)))
        call At3("attached", on)
        call BlzSetSpecialEffectScale(on, 1.5)
        call Say("attached, its scale", R2S(BlzGetSpecialEffectScale(on)))
        call DestroyEffect(e)
        call At3("none", none)
        call Say("none's scale", R2S(BlzGetSpecialEffectScale(none)))
        call RemoveLocation(l)
        set e = null
        set on = null
        set u = null
        set l = null
    endfunction

    // Every native with none, and with values out of range: nothing.
    private function Nobody takes effect e returns nothing
        call BlzSetSpecialEffectX(e, 1.0)
        call BlzSetSpecialEffectY(e, 1.0)
        call BlzSetSpecialEffectZ(e, 1.0)
        call BlzSetSpecialEffectHeight(e, 1.0)
        call BlzSetSpecialEffectPosition(e, 1.0, 1.0, 1.0)
        call BlzSetSpecialEffectPositionLoc(e, null)
        call BlzSetSpecialEffectYaw(e, 1.0)
        call BlzSetSpecialEffectPitch(e, 1.0)
        call BlzSetSpecialEffectRoll(e, 1.0)
        call BlzSetSpecialEffectOrientation(e, 1.0, 1.0, 1.0)
        call BlzSetSpecialEffectScale(e, 1.0)
        call BlzSetSpecialEffectMatrixScale(e, 1.0, 1.0, 1.0)
        call BlzResetSpecialEffectMatrix(e)
        call BlzSetSpecialEffectColor(e, 1, 1, 1)
        call BlzSetSpecialEffectAlpha(e, 1)
        call BlzSetSpecialEffectColorByPlayer(e, Player(1))
        call BlzSetSpecialEffectColorByPlayer(e, null)
        call BlzSetSpecialEffectTime(e, 1.0)
        call BlzSetSpecialEffectTimeScale(e, 1.0)
        call BlzPlaySpecialEffect(e, ANIM_TYPE_WALK)
        call BlzPlaySpecialEffectWithTimeScale(e, ANIM_TYPE_WALK, 1.0)
        call BlzSpecialEffectAddSubAnimation(e, SUBANIM_TYPE_SLAM)
        call BlzSpecialEffectRemoveSubAnimation(e, SUBANIM_TYPE_SLAM)
        call BlzSpecialEffectClearSubAnimations(e)
        call BlzSetSpecialEffectAnimation(e, "walk")
        call BlzQueueSpecialEffectAnimation(e, "walk")
    endfunction

    // Asked before the save's game is written and after it's loaded.
    private function Again takes string when returns nothing
        call At3(when, kept)
        call Say(when, R2S(BlzGetSpecialEffectScale(kept)) + ", " + R2S(BlzGetSpecialEffectScale(worn)))
        call ReforgedGone_Again(when)
    endfunction

    private function Run takes nothing returns nothing
        call Places()
        call Nobody(null)
        call Say("none", "nothing done")
        call ReforgedRows_Make()
        call ReforgedGone_Run()
    endfunction

    private function Save takes nothing returns nothing
        set kept = AddSpecialEffect(ReforgedRows_FOOTMAN, -1200.0, 0.0)
        call BlzSetSpecialEffectPosition(kept, -1100.0, 100.0, 120.0)
        call BlzSetSpecialEffectScale(kept, 1.25)
        set worn = AddSpecialEffectTarget(ReforgedRows_FOOTMAN, CreateUnit(Player(0), 'hfoo', -1100.0, -300.0, 0.0), "overhead")
        call BlzSetSpecialEffectScale(worn, 0.5)
        call Again("before the save")
        call SaveGame("reforged-effects.w3z")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Again("after the save")
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-effects.txt")
    endfunction

    private function End takes nothing returns nothing
        call EndGame(false)
    endfunction

    private function At takes real time, boolean again, code f returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterTimerEvent(t, time, again)
        call TriggerAddAction(t, f)
        set t = null
    endfunction

    private function Init takes nothing returns nothing
        call FogEnable(false)
        call FogMaskEnable(false)
        call At(0.0, false, function Run)
        call At(0.25, true, function ReforgedRows_Look)
        call At(3.0, false, function ReforgedRows_Later)
        call At(9.0, false, function Save)
        call At(12.0, false, function Write)
        call At(15.0, false, function End)
    endfunction

endlibrary
