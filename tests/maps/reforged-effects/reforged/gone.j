// Reforged's alone: an effect gone at once, the time between two animations,
// a hero's glow. Left of the rows: an effect removed, one destroyed (dies on
// the ground); at their right two heroes, the second without a glow.
library ReforgedGone requires ReforgedLines, ReforgedRows

    globals
        private unit lit
        private unit unlit
        private effect removed
    endglobals

    private function SayB takes string what, boolean value returns nothing
        if value then
            call Say(what, "true")
        else
            call Say(what, "false")
        endif
    endfunction

    public function Run takes nothing returns nothing
        local effect e = AddSpecialEffect(ReforgedRows_FOOTMAN, -900.0, 700.0)
        local unit none = null
        call DestroyEffect(e)
        set removed = AddSpecialEffect(ReforgedRows_FOOTMAN, -900.0, 500.0)
        call BlzSetSpecialEffectYaw(removed, 1.0)
        call BlzRemoveEffect(removed)
        call BlzRemoveEffect(removed)
        call Say("removed", R2S(BlzGetLocalSpecialEffectX(removed)) + ", " + R2S(BlzGetSpecialEffectScale(removed)))
        call BlzSetSpecialEffectX(removed, 5.0)
        call BlzSetSpecialEffectYaw(removed, 5.0)
        call BlzSetSpecialEffectAnimation(removed, "walk")
        set e = AddSpecialEffectTarget(ReforgedRows_FOOTMAN, CreateUnit(Player(0), 'hfoo', -900.0, 200.0, 0.0), "overhead")
        call BlzSetSpecialEffectScale(e, 2.0)
        call BlzRemoveEffect(e)
        call BlzRemoveEffect(null)
        call BlzSetSpecialEffectAnimationBlendTime(null, 1.0)
        set e = AddSpecialEffect(ReforgedRows_FOOTMAN, -900.0, 0.0)
        call BlzSetSpecialEffectAnimationBlendTime(e, 1.0)
        call BlzSetSpecialEffectAnimation(e, "walk")
        set lit = CreateUnit(Player(0), 'Hpal', 950.0, 500.0, 270.0)
        set unlit = CreateUnit(Player(0), 'Hpal', 950.0, 200.0, 270.0)
        call SayB("a glow", HeroGlowIsAllowedOnUnit(lit))
        call DisallowHeroGlowOnUnit(unlit)
        call SayB("not allowed", HeroGlowIsAllowedOnUnit(unlit))
        call SetUnitColor(unlit, PLAYER_COLOR_BLUE)
        call DisallowHeroGlowOnUnit(lit)
        call BlzShowUnitTeamGlow(lit, false)
        call AllowHeroGlowOnUnit(lit)
        call SayB("allowed again", HeroGlowIsAllowedOnUnit(lit))
        call BlzShowUnitTeamGlow(lit, true)
        call DisallowHeroGlowOnUnit(none)
        call AllowHeroGlowOnUnit(none)
        call SayB("nobody's", HeroGlowIsAllowedOnUnit(none))
        set e = null
    endfunction

    public function Again takes string when returns nothing
        call SayB(when, HeroGlowIsAllowedOnUnit(unlit))
        call SayB(when, HeroGlowIsAllowedOnUnit(lit))
        call Say(when, R2S(BlzGetSpecialEffectScale(removed)))
    endfunction

endlibrary
