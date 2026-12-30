// The cooldown's share, what's left of it, a unit's auras: Reforged's only,
// UjAPI hasn't them.
library ReforgedShare requires ReforgedLines

    globals
        private unit clap
        private unit pal
        private unit beside
    endglobals

    private function SayR takes string what, real value returns nothing
        call Say(what, R2SW(value, 1, 2))
    endfunction

    private function Now takes string what returns nothing
        call Say(what, R2SW(BlzGetUnitAbilityCooldownRemaining(clap, 'AHtc'), 1, 2) + " s, " + R2SW(BlzGetUnitAbilityCooldownPercent(clap, 'AHtc'), 1, 2))
    endfunction

    public function Begin takes nothing returns nothing
        set clap = CreateUnit(Player(0), 'Hmkg', 1500.0, 1500.0, 0.0)
        call SelectHeroSkill(clap, 'AHtc')
        call Now("share: at first")
        call BlzSetUnitAbilityCooldownPercent(clap, 'AHtc', 0.5)
        call Now("share: a half")
        call BlzAdjustUnitAbilityCooldownPercent(clap, 'AHtc', 0.25)
        call Now("share: a quarter more")
        call BlzAdjustUnitAbilityCooldownPercent(clap, 'AHtc', -0.5)
        call Now("share: a half less")
        call BlzAdjustUnitAbilityCooldownRemaining(clap, 'AHtc', 3.0)
        call Now("left: 3 s more")
        call BlzAdjustUnitAbilityCooldownRemaining(clap, 'AHtc', 7.5)
        call Now("left: 7.5 s more, over the whole")
        call BlzSetUnitAbilityCooldownRemaining(clap, 'AHtc', 6.0)
        call Now("left: set to 6")
        call BlzAdjustUnitAbilityCooldownRemaining(clap, 'AHtc', -100.0)
        call Now("left: 100 s less")
        call BlzSetUnitAbilityCooldownRemaining(clap, 'AHtc', 4.0)
        call Now("left: set to 4 of none")
        call BlzSetUnitAbilityCooldownPercent(clap, 'AHtc', 0.0)
        call Now("share: none")
        call BlzStartUnitAbilityCooldown(clap, 'AHtc', 20.0)
        call BlzSetUnitAbilityCooldownPercent(clap, 'AHtc', 0.5)
        call Now("share: a half of 20 s")
        call BlzSetUnitAbilityCooldownPercent(null, 'AHtc', 0.5)
        call BlzAdjustUnitAbilityCooldownPercent(clap, 'zzzz', 0.5)
        call BlzAdjustUnitAbilityCooldownRemaining(null, 'AHtc', 1.0)
        call BlzSetUnitAbilityCooldownRemaining(null, 'AHtc', 1.0)
        call SayR("share: nobody's", BlzGetUnitAbilityCooldownPercent(null, 'AHtc'))
        call SayR("share: not a spell", BlzGetUnitAbilityCooldownPercent(clap, 'Amov'))
        set pal = CreateUnit(Player(0), 'Hpal', -1500.0, 1500.0, 0.0)
        call SelectHeroSkill(pal, 'AHad')
        set beside = CreateUnit(Player(0), 'hfoo', -1400.0, 1400.0, 0.0)
        call BlzUnitEnableAuras(null, false, true)
        call BlzUnitEnableAuras(beside, false, true)
    endfunction

    public function Later takes nothing returns nothing
        call Now("share: later")
    endfunction

    public function Auras takes boolean on returns nothing
        // Twice: it isn't counted.
        call BlzUnitEnableAuras(pal, on, true)
        call BlzUnitEnableAuras(pal, on, true)
        // A level more doesn't begin it.
        call IncUnitAbilityLevel(pal, 'AHad')
    endfunction

    public function Seen takes nothing returns nothing
        call Say("aura: the one beside, its own", I2S(GetUnitAbilityLevel(beside, 'BHad')) + ", " + I2S(GetUnitAbilityLevel(pal, 'BHad')) + ", armor " + R2SW(BlzGetUnitArmor(beside), 1, 2))
    endfunction

endlibrary
