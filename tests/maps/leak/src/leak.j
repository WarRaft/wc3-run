// A map whose locals hold handles, run by wc3-run's JASS VM: a local left
// set at a return keeps its handle's id from being given again on the
// game's VM (its leak), not on ours (tests/maps/leak.sh).

library Leak initializer Init

    globals
        private integer a
        private integer c
    endglobals

    // A location made in a local and removed: the local left set (the
    // game's leak keeps its id from being given again), or nulled.
    private function Make takes nothing returns integer
        local location l = Location(0, 0)
        local integer id = GetHandleId(l)
        call RemoveLocation(l)
        return id
    endfunction

    private function MakeNulled takes nothing returns integer
        local location l = Location(0, 0)
        local integer id = GetHandleId(l)
        call RemoveLocation(l)
        set l = null
        return id
    endfunction

    private function B2I takes boolean x returns integer
        if x then
            return 1
        endif
        return 0
    endfunction

    private function Later takes nothing returns nothing
        local integer b = MakeNulled()
        local integer d = MakeNulled()
        local integer e = MakeNulled()
        call PreloadGenClear()
        call Preload("left set reused " + I2S(B2I(b == a or d == a or e == a)))
        call Preload("nulled reused " + I2S(B2I(b == c or d == c or e == c)))
        call PreloadGenEnd("Logs\\wc3run-leak.txt")
    endfunction

    private function Init takes nothing returns nothing
        set a = Make()
        set c = MakeNulled()
        call TimerStart(CreateTimer(), 0.5, false, function Later)
    endfunction

endlibrary
