// The map's doodads (war3map.doo) by their numbers; the nearest row, from the
// left: 0, 1 coloured alone, 2 walks, 3 nothing, 4 and 5 by a circle, 6 by the
// nearest, 8 by a rect.
library ReforgedDoodads requires ReforgedLines

    private function One takes integer i returns nothing
        local string s = I2S(BlzGetDoodadId(i)) + " " + I2S(BlzGetDoodadVariation(i))
        set s = s + ", " + R2S(BlzGetDoodadX(i)) + " " + R2S(BlzGetDoodadY(i)) + " " + R2S(BlzGetDoodadZ(i))
        set s = s + ", " + R2S(BlzGetDoodadScaleX(i)) + " " + R2S(BlzGetDoodadScaleY(i)) + " " + R2S(BlzGetDoodadScaleZ(i))
        set s = s + ", " + R2SW(BlzGetDoodadYaw(i), 1, 5) + " " + R2S(BlzGetDoodadPitch(i)) + " " + R2S(BlzGetDoodadRoll(i))
        if BlzGetDoodadIsUsingModelAxes(i) then
            set s = s + ", axes"
        endif
        call Say("doodad " + I2S(i), s)
    endfunction

    public function Again takes string when returns nothing
        call Say(when, I2S(BlzGetNumDoodads()))
        call One(4)
    endfunction

    public function Run takes nothing returns nothing
        local integer i = 0
        call Say("doodads", I2S(BlzGetNumDoodads()))
        loop
            exitwhen i == BlzGetNumDoodads()
            call One(i)
            set i = i + 1
        endloop
        call One(-1)
        call One(i)
        call One(1000000000)
    endfunction

    public function Look takes nothing returns nothing
        local rect r = Rect(850.0, -750.0, 950.0, -650.0)
        call BlzSetSingleDoodadColor(1, PLAYER_COLOR_BLUE)
        call BlzSetSingleDoodadAnimation(2, "walk", false)
        call SetDoodadColor(200.0, -700.0, 150.0, 'D000', false, PLAYER_COLOR_GREEN)
        call SetDoodadColor(500.0, -700.0, 500.0, 'D000', true, PLAYER_COLOR_PURPLE)
        call SetDoodadColorRect(r, 'D000', PLAYER_COLOR_YELLOW)
        call SetDoodadColorRect(r, 'BOct', PLAYER_COLOR_RED)
        call SetDoodadColorRect(null, 'D000', PLAYER_COLOR_RED)
        call SetDoodadColor(500.0, -700.0, 5000.0, 'XXXX', false, PLAYER_COLOR_RED)
        call SetDoodadColor(500.0, -700.0, 5000.0, 'D000', false, null)
        call BlzSetSingleDoodadColor(-1, PLAYER_COLOR_RED)
        call BlzSetSingleDoodadColor(100, PLAYER_COLOR_RED)
        call BlzSetSingleDoodadColor(0, null)
        call BlzSetSingleDoodadAnimation(-1, "death", false)
        call BlzSetSingleDoodadAnimation(100, "death", false)
        call BlzSetSingleDoodadAnimation(0, null, false)
        call BlzSetSingleDoodadAnimation(0, "", true)
        call RemoveRect(r)
        set r = null
    endfunction

endlibrary
