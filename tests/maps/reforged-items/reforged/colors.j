// Items' colours, a player's interface: Reforged's only, UjAPI hasn't them.
library ReforgedColors requires ReforgedLines

    public function Item takes item it, playercolor color returns nothing
        call SetItemColor(it, color)
        call BlzSetItemColor(null, color)
    endfunction

endlibrary

// With the map's own: an orc's interface for a player of the humans.
function config takes nothing returns nothing
    call SetPlayerRaceSkin(null, RACE_PREF_ORC)
    call SetPlayerRaceSkin(Player(0), RACE_PREF_ORC)
endfunction
