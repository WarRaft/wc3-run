// The game's own frames, as the script finds them (tests/maps/game-frames.sh):
// every one under the GameUI and under ConsoleUI's parent, each by its
// place ("0.3.1": the second child of the fourth of the first), its number,
// name, context, how many are in it, sides, shown, enabled, alpha, value,
// text. In the map's initialization, at its start, then with nothing picked, a footman, a hero, a
// building.
library GameFramesTests initializer Init
    globals
        private framehandle array Found
        private string array Place
        private integer Count = 0
        private integer Next = 0
        private unit array Units
        private integer Turn = 0
        private string array Turns
    endglobals

    private function B2S takes boolean b returns string
        if b then
            return "1"
        endif
        return "0"
    endfunction

    private function Context takes framehandle f, string name returns string
        local integer i = 0
        if name == "" then
            return "-"
        endif
        loop
            exitwhen i == 16
            if BlzGetFrameByName(name, i) == f then
                return I2S(i)
            endif
            set i = i + 1
        endloop
        return "?"
    endfunction

    private function Add takes framehandle f, string place returns nothing
        set Found[Count] = f
        set Place[Count] = place
        set Count = Count + 1
    endfunction

    // A hundred at a time: a thread's operations are limited.
    private function Some takes nothing returns nothing
        local integer last = Next + 100
        local framehandle f
        local string name
        local string text
        local integer i
        loop
            exitwhen Next == Count or Next == last
            set f = Found[Next]
            set name = BlzFrameGetName(f)
            set text = BlzFrameGetText(f)
            if StringLength(text) > 40 then
                set text = SubString(text, 0, 40)
            endif
            call Preload(Place[Next] + ";" + I2S(GetHandleId(f)) + ";" + name + ";" + Context(f, name) + ";" + I2S(BlzFrameGetChildrenCount(f)) + ";" + R2SW(BlzFrameGetWidth(f), 1, 6) + ";" + R2SW(BlzFrameGetHeight(f), 1, 6) + ";" + B2S(BlzFrameIsVisible(f)) + ";" + B2S(BlzFrameGetEnable(f)) + ";" + I2S(BlzFrameGetAlpha(f)) + ";" + R2S(BlzFrameGetValue(f)) + ";" + text)
            set i = 0
            loop
                exitwhen i == BlzFrameGetChildrenCount(f)
                call Add(BlzFrameGetChild(f, i), Place[Next] + "." + I2S(i))
                set i = i + 1
            endloop
            set Next = Next + 1
        endloop
        set f = null
    endfunction

    private function Dump takes nothing returns nothing
        local framehandle top = BlzGetFrameByName("ConsoleUI", 0)
        set Count = 0
        set Next = 0
        call PreloadGenClear()
        call PreloadGenStart()
        call Preload("parents;" + I2S(GetHandleId(BlzFrameGetParent(BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)))) + ";" + I2S(GetHandleId(BlzFrameGetParent(top))))
        call Add(BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "0")
        call Add(top, "1")
        loop
            exitwhen Next == Count
            call ExecuteFunc(SCOPE_PRIVATE + "Some")
        endloop
        call PreloadGenEnd("Logs\\wc3run-game-frames-" + Turns[Turn] + ".txt")
        set top = null
    endfunction

    private function Pick takes nothing returns nothing
        set Turn = Turn + 1
        if Turn == 5 then
            call PauseTimer(GetExpiredTimer())
            return
        endif
        call ClearSelection()
        if Units[Turn] != null then
            call SelectUnit(Units[Turn], true)
        endif
        call TimerStart(CreateTimer(), 1.5, false, function Dump)
    endfunction

    private function Init takes nothing returns nothing
        set Turns[0] = "start"
        set Turns[1] = "none"
        set Turns[2] = "unit"
        set Turns[3] = "hero"
        set Turns[4] = "building"
        set Units[2] = CreateUnit(Player(0), 'hfoo', 0.0, 0.0, 270.0)
        set Units[3] = CreateUnit(Player(0), 'Hpal', 200.0, 0.0, 270.0)
        set Units[4] = CreateUnit(Player(0), 'htow', -500.0, 500.0, 270.0)
        set Turns[10] = "init"
        set Turn = 10
        call Dump()
        set Turn = 0
        call TimerStart(CreateTimer(), 0.0, false, function Dump)
        call TimerStart(CreateTimer(), 2.0, true, function Pick)
    endfunction
endlibrary
