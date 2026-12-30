// The 28 natives that make a destructable, each once: what the game knows of
// it is its first type's.
library ReforgedFamily requires ReforgedLines

    globals
        private integer made = 0
    endglobals

    private function One takes destructable d returns nothing
        set made = made + 1
        call Say("made " + I2S(made), GetDestructableName(d) + " " + I2S(GetDestructableTypeId(d)) + " " + R2S(GetDestructableX(d)) + " " + R2S(GetDestructableY(d)) + ", life " + R2S(GetDestructableLife(d)) + " of " + R2S(GetDestructableMaxLife(d)))
        call RemoveDestructable(d)
    endfunction

    public function Run takes nothing returns nothing
        local playercolor c = PLAYER_COLOR_CYAN
        local real x = -1110.0
        local real y = 410.0
        call One(BlzCreateDestructablePitchRoll('LTbr', x, y, 90.0, 30.0, 20.0, 1.2, 0))
        call One(BlzCreateDestructablePitchRollWithColor('LTbr', x, y, 90.0, 30.0, 20.0, 1.2, 0, c))
        call One(BlzCreateDestructableWithColor('LTbr', x, y, 90.0, 1.2, 0, c))
        call One(BlzCreateDestructableWithSkin('LTbr', x, y, 90.0, 1.2, 0, 'LTlt'))
        call One(BlzCreateDestructableWithSkinColor('LTbr', x, y, 90.0, 1.2, 0, 'LTlt', c))
        call One(BlzCreateDestructableWithSkinPitchRoll('LTbr', x, y, 90.0, 30.0, 20.0, 1.2, 0, 'LTlt'))
        call One(BlzCreateDestructableWithSkinPitchRollColor('LTbr', x, y, 90.0, 30.0, 20.0, 1.2, 0, 'LTlt', c))
        call One(BlzCreateDestructableZPitchRoll('LTbr', x, y, 50.0, 90.0, 30.0, 20.0, 1.2, 0))
        call One(BlzCreateDestructableZPitchRollWithColor('LTbr', x, y, 50.0, 90.0, 30.0, 20.0, 1.2, 0, c))
        call One(BlzCreateDestructableZWithColor('LTbr', x, y, 50.0, 90.0, 1.2, 0, c))
        call One(BlzCreateDestructableZWithSkin('LTbr', x, y, 50.0, 90.0, 1.2, 0, 'LTlt'))
        call One(BlzCreateDestructableZWithSkinColor('LTbr', x, y, 50.0, 90.0, 1.2, 0, 'LTlt', c))
        call One(BlzCreateDestructableZWithSkinPitchRoll('LTbr', x, y, 50.0, 90.0, 30.0, 20.0, 1.2, 0, 'LTlt'))
        call One(BlzCreateDestructableZWithSkinPitchRollColor('LTbr', x, y, 50.0, 90.0, 30.0, 20.0, 1.2, 0, 'LTlt', c))
        call One(BlzCreateDeadDestructablePitchRoll('LTbr', x, y, 90.0, 30.0, 20.0, 1.2, 0))
        call One(BlzCreateDeadDestructablePitchRollWithColor('LTbr', x, y, 90.0, 30.0, 20.0, 1.2, 0, c))
        call One(BlzCreateDeadDestructableWithColor('LTbr', x, y, 90.0, 1.2, 0, c))
        call One(BlzCreateDeadDestructableWithSkin('LTbr', x, y, 90.0, 1.2, 0, 'LTlt'))
        call One(BlzCreateDeadDestructableWithSkinColor('LTbr', x, y, 90.0, 1.2, 0, 'LTlt', c))
        call One(BlzCreateDeadDestructableWithSkinPitchRoll('LTbr', x, y, 90.0, 30.0, 20.0, 1.2, 0, 'LTlt'))
        call One(BlzCreateDeadDestructableWithSkinPitchRollColor('LTbr', x, y, 90.0, 30.0, 20.0, 1.2, 0, 'LTlt', c))
        call One(BlzCreateDeadDestructableZPitchRoll('LTbr', x, y, 50.0, 90.0, 30.0, 20.0, 1.2, 0))
        call One(BlzCreateDeadDestructableZPitchRollWithColor('LTbr', x, y, 50.0, 90.0, 30.0, 20.0, 1.2, 0, c))
        call One(BlzCreateDeadDestructableZWithColor('LTbr', x, y, 50.0, 90.0, 1.2, 0, c))
        call One(BlzCreateDeadDestructableZWithSkin('LTbr', x, y, 50.0, 90.0, 1.2, 0, 'LTlt'))
        call One(BlzCreateDeadDestructableZWithSkinColor('LTbr', x, y, 50.0, 90.0, 1.2, 0, 'LTlt', c))
        call One(BlzCreateDeadDestructableZWithSkinPitchRoll('LTbr', x, y, 50.0, 90.0, 30.0, 20.0, 1.2, 0, 'LTlt'))
        call One(BlzCreateDeadDestructableZWithSkinPitchRollColor('LTbr', x, y, 50.0, 90.0, 30.0, 20.0, 1.2, 0, 'LTlt', c))
        call One(BlzCreateDestructableWithSkin('LTbr', x, y, 90.0, 1.2, 99, 'XXXX'))
        call One(BlzCreateDestructableWithSkin('LTbr', x, y, 90.0, 1.2, -1, 0))
        call One(BlzCreateDestructableWithSkin('LTbr', x, y, 90.0, 1.2, 7, 'LTbr'))
        call One(BlzCreateDestructableWithSkin('XXXX', x, y, 90.0, 1.2, 0, 'LTbr'))
    endfunction

endlibrary
