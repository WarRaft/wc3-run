// Saving and loading: the game's state carried over whole. At 1 second the
// map saves itself; at 3 it writes what it has (globals, a hashtable, a
// unit walking since the start, a timer, a thread asleep across the save,
// the random generator's next numbers, Player 1's AI counting into its
// gold: map/wc3run-saveload.ai; the thread's once it's over) to Logs\wc3run-saveload-saved.txt.
// The save loaded (wc3-run: -loadfile of it; Wine: from the menu, Single
// Player, Load Saved Game, Load Game; LoadGame from a map started by
// -loadfile, and -loadfile of a save, don't load in the game itself), the
// same second writes the same to
// Logs\wc3run-saveload-loaded.txt: wc3-run's tests/maps/saveload.sh.
library SaveLoadTests initializer Init

    globals
        private boolean loaded = false
        private integer counter = 0
        private real sum = 0.0
        private string text = ""
        private hashtable table
        private unit walker
        private timer clock
        private integer array numbers
        private integer asleep = 0
        private integer waited = 0
    endglobals

    private function Out takes string tag, string value returns nothing
        call Preload(tag + " [" + value + "]")
    endfunction

    // The thread asleep last, once it's over: TriggerSleepAction goes by the
    // real clock, and a game that loaded slowly catches up, its 3 seconds
    // over before the thread's 2 (60 of its seconds at most).
    private function Finish takes nothing returns nothing
        set waited = waited + 1
        if asleep == 0 and waited < 600 then
            return
        endif
        call PauseTimer(GetExpiredTimer())
        call Out("asleep", I2S(asleep))
        if loaded then
            call PreloadGenEnd("Logs\\wc3run-saveload-loaded.txt")
        else
            call PreloadGenEnd("Logs\\wc3run-saveload-saved.txt")
        endif
    endfunction

    private function Dump takes nothing returns nothing
        local integer i = 0
        call PreloadGenClear()
        call PreloadGenStart()
        call Out("counter", I2S(counter))
        call Out("sum", R2SW(sum, 1, 6))
        call Out("text", text)
        call Out("table int", I2S(LoadInteger(table, 1, 2)))
        call Out("table real", R2SW(LoadReal(table, 1, 3), 1, 6))
        call Out("table string", LoadStr(table, 4, 5))
        call Out("walker x", R2SW(GetUnitX(walker), 1, 4))
        call Out("walker y", R2SW(GetUnitY(walker), 1, 4))
        call Out("walker facing", R2SW(GetUnitFacing(walker), 1, 4))
        call Out("walker life", R2SW(GetWidgetLife(walker), 1, 4))
        call Out("clock", R2SW(TimerGetRemaining(clock), 1, 4))
        call Out("ai gold", I2S(GetPlayerState(Player(1), PLAYER_STATE_RESOURCE_GOLD)))
        call Out("array", I2S(numbers[0]) + " " + I2S(numbers[7]) + " " + I2S(numbers[8190]))
        loop
            exitwhen i >= 20
            call Out("random " + I2S(i), I2S(GetRandomInt(0, 1000000)) + " " + R2SW(GetRandomReal(-1.0, 1.0), 1, 6))
            set i = i + 1
        endloop
        call Out("loaded", I2S(0))
        call TimerStart(CreateTimer(), 0.1, true, function Finish)
    endfunction

    private function Tick takes nothing returns nothing
        set counter = counter + 1
        set sum = sum + I2R(counter) * 0.37
        set text = text + I2S(ModuloInteger(counter, 10))
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("wc3run-saveload.w3z")
    endfunction

    private function Sleeper takes nothing returns nothing
        local integer kept = 41
        call TriggerSleepAction(2.0)
        set asleep = kept + 1
    endfunction

    private function OnLoad takes nothing returns boolean
        set loaded = true
        return false
    endfunction

    private function Init takes nothing returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterGameEvent(t, EVENT_GAME_LOADED)
        call TriggerAddCondition(t, Condition(function OnLoad))
        call SetRandomSeed(42)
        set table = InitHashtable()
        call SaveInteger(table, 1, 2, 123456)
        call SaveReal(table, 1, 3, 3.25)
        call SaveStr(table, 4, 5, "kept")
        set numbers[0] = 5
        set numbers[7] = -7
        set numbers[8190] = 8190
        set walker = CreateUnit(Player(0), 'hfoo', -512.0, -512.0, 0.0)
        call IssuePointOrder(walker, "move", 600.0, 400.0)
        set clock = CreateTimer()
        call TimerStart(clock, 100.0, false, null)
        call TimerStart(CreateTimer(), 0.1, true, function Tick)
        call TimerStart(CreateTimer(), 1.0, false, function Save)
        call TimerStart(CreateTimer(), 3.0, false, function Dump)
        call ExecuteFunc("SaveLoadTests__Sleeper")
        call StartMeleeAI(Player(1), "wc3run-saveload.ai")
    endfunction

endlibrary
