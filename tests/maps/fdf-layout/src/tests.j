// Every top-level frame of the game's FDF made (src/names.j, gen.py's),
// each in a context of its own (1000 + its index), its top left corner at
// 0.1, 0.5 (tests/maps/fdf-layout.sh reads the game's tree of them).
type framehandle extends handle
type originframetype extends handle
type framepointtype extends handle
native ConvertOriginFrameType takes integer i returns originframetype
native ConvertFramePointType takes integer i returns framepointtype
native BlzGetOriginFrame takes originframetype frameType, integer index returns framehandle
native BlzFrameClearAllPoints takes framehandle frame returns nothing
native BlzFrameSetAbsPoint takes framehandle frame, framepointtype point, real x, real y returns nothing
native BlzCreateFrame takes string name, framehandle owner, integer priority, integer createContext returns framehandle
native BlzCreateSimpleFrame takes string name, framehandle owner, integer createContext returns framehandle

library FdfLayoutTests initializer Init requires FdfNames

    globals
        private integer next = 0
    endglobals

    private function Make takes nothing returns nothing
        local framehandle f
        local framehandle ui = BlzGetOriginFrame(ConvertOriginFrameType(0), 0)
        local integer i = 0
        loop
            exitwhen i >= 5 or next >= DEFS
            call PreloadGenClear()
            call PreloadGenStart()
            call Preload("making " + I2S(next) + " " + DefName[next])
            call PreloadGenEnd("Logs\\wc3run-fdf-layout.txt")
            if DefSimple[next] then
                set f = BlzCreateSimpleFrame(DefName[next], ui, 1000 + next)
            else
                set f = BlzCreateFrame(DefName[next], ui, 0, 1000 + next)
            endif
            if f != null then
                call BlzFrameClearAllPoints(f)
                call BlzFrameSetAbsPoint(f, ConvertFramePointType(0), 0.1, 0.5)
            endif
            set next = next + 1
            set i = i + 1
        endloop
        if next >= DEFS then
            call PauseTimer(GetExpiredTimer())
            call PreloadGenClear()
            call PreloadGenStart()
            call Preload("made all")
            call PreloadGenEnd("Logs\\wc3run-fdf-layout.txt")
        endif
    endfunction

    private function Init takes nothing returns nothing
        call FdfNames()
        call TimerStart(CreateTimer(), 0.1, true, function Make)
    endfunction

endlibrary
