// The constants UjAPI hasn't.
library ReforgedOurs requires ReforgedField

    private function Part1 takes nothing returns nothing
        call ReforgedField_UnitBool("UNIT_BF_FORCE_DISPLAY_HP", UNIT_BF_FORCE_DISPLAY_HP)
        call ReforgedField_UnitBool("UNIT_BF_SHOW_AIR_TO_GROUND", UNIT_BF_SHOW_AIR_TO_GROUND)
        call ReforgedField_UnitReal("UNIT_RF_FLY_MAX_HEIGHT", UNIT_RF_FLY_MAX_HEIGHT, 500.0)
    endfunction

    public function Run takes nothing returns nothing
        call Part1.execute()
    endfunction

endlibrary
