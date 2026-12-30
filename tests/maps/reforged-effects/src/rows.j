// What's looked at: rows of effects before the camera, from the top: turned;
// their sizes; their colours; their animations; those attached. The first of
// each is as it was made.
library ReforgedRows requires ReforgedLines, ReforgedTurn

    globals
        public constant string FOOTMAN = "units\\human\\Footman\\Footman.mdl"
        private effect array of
        private integer count = 0
        private effect queued
    endglobals

    // One more to the right in the row.
    private function One takes real row, integer at returns effect
        set count = count + 1
        set of[count] = AddSpecialEffect(FOOTMAN, -700.0 + 200.0 * at, row)
        return of[count]
    endfunction

    // One on a head (a wisp under it, small to be seen past).
    private function Worn takes integer at returns effect
        local unit u = CreateUnit(Player(0), 'hfoo', -700.0 + 200.0 * at, -700.0, 0.0)
        call PauseUnit(u, true)
        set count = count + 1
        set of[count] = AddSpecialEffectTarget(FOOTMAN, u, "overhead")
        set u = null
        return of[count]
    endfunction

    private function Turned takes nothing returns nothing
        local effect e = One(700.0, 0)
        call BlzSetSpecialEffectYaw(One(700.0, 1), ReforgedTurn_BY * 1.5708)
        call BlzSetSpecialEffectPitch(One(700.0, 2), ReforgedTurn_BY * 0.7854)
        call BlzSetSpecialEffectRoll(One(700.0, 3), ReforgedTurn_BY * 0.7854)
        call BlzSetSpecialEffectOrientation(One(700.0, 4), ReforgedTurn_BY * 1.5708, ReforgedTurn_BY * 0.7854, ReforgedTurn_BY * 0.0)
        call BlzSetSpecialEffectOrientation(One(700.0, 5), ReforgedTurn_BY * 0.7, ReforgedTurn_BY * 0.6, ReforgedTurn_BY * 0.9)
        set e = One(700.0, 6)
        call BlzSetSpecialEffectOrientation(e, ReforgedTurn_BY * 1.0, ReforgedTurn_BY * 1.0, ReforgedTurn_BY * 1.0)
        call BlzSetSpecialEffectOrientation(e, ReforgedTurn_BY * 0.0, ReforgedTurn_BY * 0.0, ReforgedTurn_BY * 0.0)
        set e = One(700.0, 7)
        call BlzSetSpecialEffectYaw(e, ReforgedTurn_BY * 1.5708)
        call BlzSetSpecialEffectMatrixScale(e, 2.0, 2.0, 2.0)
        call BlzResetSpecialEffectMatrix(e)
        set e = null
    endfunction

    private function Sized takes nothing returns nothing
        local effect e = One(350.0, 0)
        call BlzSetSpecialEffectScale(One(350.0, 1), 2.0)
        call BlzSetSpecialEffectMatrixScale(One(350.0, 2), 2.5, 1.0, 1.0)
        call BlzSetSpecialEffectMatrixScale(One(350.0, 3), 1.0, 2.5, 1.0)
        call BlzSetSpecialEffectMatrixScale(One(350.0, 4), 1.0, 1.0, 2.5)
        set e = One(350.0, 5)
        call BlzSetSpecialEffectScale(e, 1.5)
        call BlzSetSpecialEffectMatrixScale(e, 1.0, 2.0, 0.5)
        call BlzSetSpecialEffectYaw(e, ReforgedTurn_BY * 0.7854)
        set e = One(350.0, 6)
        call BlzSetSpecialEffectScale(e, -1.0)
        call BlzSetSpecialEffectZ(e, BlzGetLocalSpecialEffectZ(e) + 120.0)
        set e = One(350.0, 9)
        call BlzSetSpecialEffectX(e, 700.0)
        call BlzSetSpecialEffectHeight(e, BlzGetLocalSpecialEffectZ(e) + 100.0)
        set e = null
    endfunction

    private function Coloured takes nothing returns nothing
        local effect e = One(0.0, 0)
        call BlzSetSpecialEffectColor(One(0.0, 1), 255, 0, 0)
        call BlzSetSpecialEffectAlpha(One(0.0, 2), 100)
        call BlzSetSpecialEffectAlpha(One(0.0, 3), 0)
        call BlzSetSpecialEffectColorByPlayer(One(0.0, 4), Player(3))
        set e = One(0.0, 5)
        call BlzSetSpecialEffectColor(e, 0, 255, 0)
        call BlzSetSpecialEffectAlpha(e, 128)
        call BlzSetSpecialEffectColorByPlayer(e, Player(5))
        set e = One(0.0, 6)
        call BlzSetSpecialEffectColor(e, 0, 256, 0)
        call BlzSetSpecialEffectAlpha(e, -1)
        set e = One(0.0, 7)
        call BlzSetSpecialEffectAlpha(e, 100)
        call BlzSetSpecialEffectColor(e, 0, 0, 255)
        set e = null
    endfunction

    private function Moving takes nothing returns nothing
        local effect e = One(-350.0, 0)
        // A stand held at once, a walk held at 0.4 s.
        call BlzSetSpecialEffectTimeScale(One(-350.0, 1), 0.0)
        call BlzPlaySpecialEffectWithTimeScale(One(-350.0, 2), ANIM_TYPE_DEATH, 0.0)
        call BlzSetSpecialEffectTime(of[count], 1.2)
        // The shield up.
        set e = One(-350.0, 3)
        call BlzSpecialEffectAddSubAnimation(e, SUBANIM_TYPE_DEFEND)
        call BlzPlaySpecialEffect(e, ANIM_TYPE_STAND)
        call BlzSetSpecialEffectAnimation(One(-350.0, 4), "stand defend")
        set e = One(-350.0, 5)
        call BlzSpecialEffectAddSubAnimation(e, SUBANIM_TYPE_DEFEND)
        call BlzSpecialEffectRemoveSubAnimation(e, SUBANIM_TYPE_DEFEND)
        call BlzPlaySpecialEffect(e, ANIM_TYPE_WALK)
        // Dies, then stands.
        set queued = One(-350.0, 6)
        call BlzSetSpecialEffectAnimation(queued, "attack")
        call BlzQueueSpecialEffectAnimation(queued, "death")
        call BlzSetSpecialEffectTimeScale(One(-350.0, 7), -1.0)
        set e = null
    endfunction

    private function Attached takes nothing returns nothing
        local effect e = Worn(0)
        call BlzSetSpecialEffectScale(Worn(1), 2.0)
        call BlzSetSpecialEffectMatrixScale(Worn(2), 1.0, 1.0, 2.5)
        call BlzSetSpecialEffectColor(Worn(3), 255, 0, 0)
        call BlzSetSpecialEffectAlpha(Worn(4), 100)
        call BlzSetSpecialEffectColorByPlayer(Worn(5), Player(3))
        set e = Worn(6)
        call BlzSetSpecialEffectYaw(e, ReforgedTurn_BY * 1.5708)
        call BlzSetSpecialEffectOrientation(e, ReforgedTurn_BY * 1.5708, ReforgedTurn_BY * 0.0, ReforgedTurn_BY * 0.0)
        call BlzSetSpecialEffectX(e, 0.0)
        call BlzSetSpecialEffectHeight(e, 128.0)
        set e = Worn(7)
        call BlzPlaySpecialEffectWithTimeScale(e, ANIM_TYPE_DEATH, 0.0)
        call BlzSetSpecialEffectTime(e, 1.2)
        set e = null
    endfunction

    public function Make takes nothing returns nothing
        call Turned()
        call Sized()
        call Coloured()
        call Moving()
        call Attached()
    endfunction

    // Once more, long after they were made.
    public function Later takes nothing returns nothing
        call BlzSetSpecialEffectAnimation(queued, "attack")
        call BlzQueueSpecialEffectAnimation(queued, "death")
    endfunction

    public function Look takes nothing returns nothing
        call SetCameraField(CAMERA_FIELD_TARGET_DISTANCE, 2300.0, 0.0)
        call SetCameraField(CAMERA_FIELD_ANGLE_OF_ATTACK, 310.0, 0.0)
        call SetCameraField(CAMERA_FIELD_FARZ, 9000.0, 0.0)
        call SetCameraField(CAMERA_FIELD_ROTATION, 90.0, 0.0)
        call SetCameraPosition(0.0, -50.0)
    endfunction

endlibrary
