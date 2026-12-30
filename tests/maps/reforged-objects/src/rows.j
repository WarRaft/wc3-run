// What's looked at: rows of destructables before the camera, from the top:
// leant; of another's looks; coloured; those that die at 2 s, the left four
// raised at 4 s. The first of the first three is as the game makes it.
library ReforgedRows requires ReforgedLines

    globals
        private destructable array of
        private integer count = 0
        private destructable array dies
    endglobals

    private function X takes integer at returns real
        return -700.0 + 200.0 * at
    endfunction

    private function Leant takes nothing returns nothing
        call CreateDestructable('B000', X(0), 700.0, 270.0, 1.0, 0)
        call BlzCreateDestructablePitchRoll('B000', X(1), 700.0, 270.0, 0.0, 45.0, 1.0, 0)
        call BlzCreateDestructablePitchRoll('B000', X(2), 700.0, 270.0, 45.0, 0.0, 1.0, 0)
        call BlzCreateDestructablePitchRoll('B000', X(3), 700.0, 0.0, 0.0, 45.0, 1.0, 0)
        call BlzCreateDestructableZPitchRoll('B000', X(4), 700.0, 100.0, 270.0, 30.0, 30.0, 1.5, 0)
        call BlzCreateDestructablePitchRoll('LTlt', X(5), 700.0, 270.0, 30.0, 0.0, 1.0, 2)
        call BlzCreateDeadDestructablePitchRoll('B000', X(6), 700.0, 270.0, 45.0, 0.0, 1.0, 0)
        call BlzCreateDestructablePitchRollWithColor('B000', X(7), 700.0, 270.0, 0.0, 180.0, 1.0, 0, PLAYER_COLOR_GREEN)
    endfunction

    private function Skinned takes nothing returns nothing
        local destructable d = CreateDestructable('LTbr', X(0), 350.0, 270.0, 1.0, 0)
        set d = BlzCreateDestructableWithSkin('LTbr', X(1), 350.0, 270.0, 1.0, 0, 'B000')
        call Say("a skin's name", GetDestructableName(d))
        set d = BlzCreateDestructableWithSkin('LTlt', X(2), 350.0, 270.0, 1.0, 0, 'LTbr')
        call Say("a skin's name", GetDestructableName(d))
        call BlzCreateDestructableWithSkin('LTbr', X(3), 350.0, 270.0, 1.0, 4, 'ATtr')
        set d = BlzCreateDestructableWithSkin('LTbr', X(4), 350.0, 270.0, 1.0, 0, 'XXXX')
        call Say("no skin's name", GetDestructableName(d))
        call BlzCreateDeadDestructableWithSkin('LTbr', X(5), 350.0, 270.0, 1.0, 1, 'LTlt')
        call BlzCreateDeadDestructableWithSkin('LTlt', X(6), 350.0, 270.0, 1.0, 1, 'B000')
        call BlzCreateDestructableWithSkinPitchRollColor('LTbr', X(7), 350.0, 270.0, 30.0, 0.0, 1.0, 1, 'B000', PLAYER_COLOR_YELLOW)
        call BlzCreateDestructableWithSkin('LTg1', X(8) + 100.0, 350.0, 270.0, 1.0, 0, 'LTbr')
        set d = null
    endfunction

    private function Coloured takes nothing returns nothing
        local destructable none = null
        local destructable d = CreateDestructable('B000', X(0), 0.0, 270.0, 1.0, 0)
        set d = CreateDestructable('B000', X(1), 0.0, 270.0, 1.0, 0)
        call SetDestructableColor(d, PLAYER_COLOR_BLUE)
        call BlzCreateDestructableWithColor('B000', X(2), 0.0, 270.0, 1.0, 0, PLAYER_COLOR_PURPLE)
        set d = CreateDestructable('B000', X(3), 0.0, 270.0, 1.0, 0)
        call SetDestructableVertexColor(d, 255, 60, 60, 255)
        set d = CreateDestructable('B000', X(4), 0.0, 270.0, 1.0, 0)
        call SetDestructableVertexColor(d, 255, 255, 255, 100)
        set d = CreateDestructable('ATtr', X(5), 0.0, 270.0, 1.0, 0)
        call SetDestructableVertexColor(d, 60, 60, 255, 255)
        set d = CreateDestructable('B000', X(6), 0.0, 270.0, 1.0, 0)
        call SetDestructableVertexColor(d, 0, 0, 0, 0)
        call SetDestructableVertexColor(d, 300, 300, 300, 300)
        call SetDestructableColor(d, PLAYER_COLOR_BLUE)
        call SetDestructableColor(d, PLAYER_COLOR_RED)
        call SetDestructableColor(d, null)
        call SetDestructableColor(none, PLAYER_COLOR_BLUE)
        call SetDestructableVertexColor(none, 1, 2, 3, 4)
        set d = null
    endfunction

    // A tree, a barrel, as they are and with looks.
    private function Four takes integer from returns nothing
        set dies[from] = BlzCreateDestructablePitchRoll('LTlt', X(from), -350.0, 270.0, 30.0, 0.0, 1.0, 1)
        call SetDestructableVertexColor(dies[from], 255, 100, 100, 255)
        set dies[from + 1] = BlzCreateDestructableWithSkin('LTbr', X(from + 1), -350.0, 270.0, 1.0, 1, 'LTlt')
        set dies[from + 2] = BlzCreateDestructableWithSkinPitchRollColor('LTlt', X(from + 2), -350.0, 270.0, 0.0, 30.0, 1.0, 1, 'B000', PLAYER_COLOR_BLUE)
        set dies[from + 3] = BlzCreateDestructablePitchRollWithColor('B000', X(from + 3), -350.0, 270.0, 30.0, 0.0, 1.0, 0, PLAYER_COLOR_GREEN)
        call SetDestructableVertexColor(dies[from + 3], 255, 255, 255, 120)
    endfunction

    public function Make takes nothing returns nothing
        call Leant()
        call Skinned()
        call Coloured()
        call Four(0)
        call Four(4)
    endfunction

    public function Die takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i == 8
            call KillDestructable(dies[i])
            set i = i + 1
        endloop
    endfunction

    public function Rise takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i == 4
            call DestructableRestoreLife(dies[i], GetDestructableMaxLife(dies[i]), i == 1)
            set i = i + 1
        endloop
    endfunction

    public function Again takes string when returns nothing
        local integer i = 0
        loop
            exitwhen i == 8
            call Say(when, GetDestructableName(dies[i]) + " " + I2S(GetDestructableTypeId(dies[i])) + ", life " + R2S(GetDestructableLife(dies[i])))
            set i = i + 1
        endloop
    endfunction

endlibrary
