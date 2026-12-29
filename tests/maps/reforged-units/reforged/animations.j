// The animations' lengths: Reforged's only, UjAPI hasn't them.
library ReforgedAnimations requires ReforgedLines

    private function SayR takes string what, real value returns nothing
        call Say(what, R2S(value))
    endfunction

    public function Run takes unit foot, unit hero returns nothing
        local integer i = 0
        loop
            exitwhen i > 12
            call SayR("a footman's " + I2S(i), BlzGetUnitAnimationDurationByIndex(foot, i))
            set i = i + 1
        endloop
        call SayR("-1", BlzGetUnitAnimationDurationByIndex(foot, -1))
        call SayR("1000", BlzGetUnitAnimationDurationByIndex(foot, 1000))
        call SayR("stand", BlzGetUnitAnimationDuration(foot, "stand"))
        call SayR("attack", BlzGetUnitAnimationDuration(foot, "attack"))
        call SayR("stand ready", BlzGetUnitAnimationDuration(foot, "stand ready"))
        call SayR("death", BlzGetUnitAnimationDuration(foot, "death"))
        call SayR("Death", BlzGetUnitAnimationDuration(foot, "Death"))
        call SayR("a hero's spell", BlzGetUnitAnimationDuration(hero, "spell"))
        call SayR("none such", BlzGetUnitAnimationDuration(foot, "xyz"))
        call SayR("empty", BlzGetUnitAnimationDuration(foot, ""))
        call SayR("nobody's", BlzGetUnitAnimationDuration(null, "stand"))
    endfunction

endlibrary
