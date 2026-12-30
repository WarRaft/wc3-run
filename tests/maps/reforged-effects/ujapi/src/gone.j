// In place of ../../reforged/gone.j: UjAPI hasn't these natives; two it has
// by other names.
library ReforgedGone requires ReforgedLines

    public function Run takes nothing returns nothing
    endfunction

    public function Again takes string when returns nothing
    endfunction

endlibrary

library ReforgedNames

    function BlzSetSpecialEffectAnimation takes effect e, string animation returns nothing
        call SetSpecialEffectAnimation(e, animation)
    endfunction

    function BlzQueueSpecialEffectAnimation takes effect e, string animation returns nothing
        call QueueSpecialEffectAnimation(e, animation)
    endfunction

endlibrary
