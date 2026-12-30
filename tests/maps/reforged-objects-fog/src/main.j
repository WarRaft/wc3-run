// Two rows. North, always seen, the ground rising to the east: as the game
// makes them and leant. South: seen till 3 s, in the fog till 11 s; at 5 s
// they're changed there: the images in the fog stay as they were seen. At 7 s
// it saves itself: loaded, they are the same. Pictures at 2.5, 4.5, 6.5, 12.5 s,
// of the north row at 15 s.
library ReforgedObjectsFog initializer Init

    globals
        private destructable array of
        private fogmodifier seen
        private real north = -400.0
        private real attack = 304.0
    endglobals

    private function X takes integer at returns real
        return -700.0 + 200.0 * at
    endfunction

    private function Slope takes nothing returns nothing
        call CreateDestructable('B000', X(0), 600.0, 270.0, 1.0, 0)
        call CreateDestructable('B001', X(1), 600.0, 270.0, 1.0, 0)
        call BlzCreateDestructablePitchRoll('B001', X(2), 600.0, 270.0, 0.0, 45.0, 1.0, 0)
        call BlzCreateDestructablePitchRoll('B001', X(3), 600.0, 270.0, 45.0, 0.0, 1.0, 0)
        call BlzCreateDestructablePitchRoll('B000', X(4), 600.0, 270.0, 45.0, 0.0, 1.0, 0)
        call BlzCreateDestructableWithSkin('B001', X(5), 600.0, 270.0, 1.0, 0, 'B000')
        call BlzCreateDestructableWithSkinPitchRoll('B000', X(6), 600.0, 270.0, 45.0, 0.0, 1.0, 0, 'B001')
        call BlzCreateDestructablePitchRoll('LTlt', X(7), 600.0, 270.0, 30.0, 0.0, 1.0, 0)
    endfunction

    private function Full takes integer at returns nothing
        set of[at] = BlzCreateDestructableWithSkinPitchRollColor('LTlt', X(at), -400.0, 270.0, 0.0, 40.0, 1.5, 0, 'B000', PLAYER_COLOR_BLUE)
        call SetDestructableVertexColor(of[at], 255, 255, 100, 200)
    endfunction

    private function Make takes nothing returns nothing
        set of[0] = CreateDestructable('B000', X(0), -400.0, 270.0, 1.5, 0)
        set of[1] = CreateDestructable('LTlt', X(1), -400.0, 270.0, 1.0, 0)
        call Full(2)
        call Full(3)
        call Full(4)
        call Full(5)
        set of[6] = CreateDestructable('B000', X(6), -400.0, 270.0, 1.5, 0)
        set of[7] = CreateDestructable('LTlt', X(7), -400.0, 270.0, 1.0, 0)
        call SetDestructableVertexColor(of[7], 255, 100, 100, 255)
        call Slope()
    endfunction

    private function Hide takes nothing returns nothing
        call DestroyFogModifier(seen)
    endfunction

    // The first, the third as they are; the second is the game's own one to go by.
    private function Change takes nothing returns nothing
        call KillDestructable(of[1])
        call KillDestructable(of[3])
        call SetDestructableColor(of[4], PLAYER_COLOR_GREEN)
        call SetDestructableVertexColor(of[4], 255, 60, 60, 255)
        call RemoveDestructable(of[5])
        call SetDestructableColor(of[6], PLAYER_COLOR_GREEN)
        call SetDestructableVertexColor(of[7], 60, 60, 255, 255)
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("reforged-objects-fog.w3z")
    endfunction

    private function Show takes nothing returns nothing
        set seen = CreateFogModifierRect(Player(0), FOG_OF_WAR_VISIBLE, GetWorldBounds(), false, false)
        call FogModifierStart(seen)
    endfunction

    private function North takes nothing returns nothing
        set north = 600.0
        set attack = 340.0
    endfunction

    private function Camera takes nothing returns nothing
        call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 1900.0, 0.0)
        call SetCameraField(CAMERA_FIELD_ANGLE_OF_ATTACK, attack, 0.0)
        call SetCameraPosition(0.0, north)
    endfunction

    private function At takes real time, boolean again, code f returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterTimerEvent(t, time, again)
        call TriggerAddAction(t, f)
        set t = null
    endfunction

    private function Init takes nothing returns nothing
        call FogMaskEnable(false)
        call SetTimeOfDay(12.0)
        call SetTimeOfDayScale(0.0)
        call FogModifierStart(CreateFogModifierRect(Player(0), FOG_OF_WAR_VISIBLE, Rect(-1500.0, 150.0, 1500.0, 1500.0), false, false))
        call Show()
        call Make()
        call At(0.25, true, function Camera)
        call At(3.0, false, function Hide)
        call At(5.0, false, function Change)
        call At(7.0, false, function Save)
        call At(11.0, false, function Show)
        call At(14.0, false, function North)
    endfunction

endlibrary
