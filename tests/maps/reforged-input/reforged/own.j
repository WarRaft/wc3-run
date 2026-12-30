// The player's own: what's held now, where the mouse is, what's under it.
// In no replay, so in a file of its own.
library ReforgedOwn

    globals
        private string array lines
        private integer count = 0
        private real x = 0.0
    endglobals

    private function Say takes string what, string value returns nothing
        set lines[count] = what + " [" + value + "]"
        set count = count + 1
    endfunction

    private function B takes boolean b returns string
        if b then
            return "yes"
        endif
        return "no"
    endfunction

    public function Key takes oskeytype key returns nothing
        call Say("key " + I2S(GetHandleId(key)), "held " + B(BlzIsKeyPressed(key)) + ", W " + B(BlzIsKeyPressed(OSKEY_W)) + ", meta " + B(BlzIsMetaKeyPressed(0)) + B(BlzIsMetaKeyPressed(1)) + B(BlzIsMetaKeyPressed(2)) + B(BlzIsMetaKeyPressed(3)))
    endfunction

    public function Mouse takes mousebuttontype which returns nothing
        call Say("button " + I2S(GetHandleId(which)), "held " + B(BlzIsMouseButtonPressed(which)) + ", at " + I2S(BlzGetMouseScreenPosX()) + " " + I2S(BlzGetMouseScreenPosY()) + ", over " + GetUnitName(BlzGetMouseFocusUnit()))
    endfunction

    public function Moves takes integer n returns nothing
        call Say("moves", I2S(n))
        call BlzSetMousePos(200, 100)
        call Say("put at 200 100", I2S(BlzGetMouseScreenPosX()) + " " + I2S(BlzGetMouseScreenPosY()))
        call BlzSetMousePos(-5, 100000)
        call Say("put out of the window", I2S(BlzGetMouseScreenPosX()) + " " + I2S(BlzGetMouseScreenPosY()))
        // (Away from the edge, that would scroll the camera.)
        call BlzSetMousePos(BlzGetLocalClientWidth() / 2, BlzGetLocalClientHeight() / 2)
        call Say("null", B(BlzIsKeyPressed(null)) + B(BlzIsKeyPressed(ConvertOsKeyType(999))) + B(BlzIsMouseButtonPressed(null)))
    endfunction

    public function Write takes nothing returns nothing
        local integer i = 0
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i == count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-input-own.txt")
    endfunction

endlibrary
