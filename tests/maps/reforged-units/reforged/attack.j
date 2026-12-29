// BlzResetUnitAttack: Reforged's only. Two footmen whose next attack is 30 s
// away: the one reset at 4 s attacks again.
library ReforgedAttack requires ReforgedLines

    globals
        private unit waits
        private unit reset
        private integer waited = 0
        private integer again = 0
    endglobals

    private function OnAttacked takes nothing returns nothing
        if GetAttacker() == waits then
            set waited = waited + 1
        elseif GetAttacker() == reset then
            set again = again + 1
        endif
    endfunction

    private function One takes real y returns unit
        local unit u = CreateUnit(Player(0), 'hfoo', 1500.0, y, 0.0)
        local unit it = CreateUnit(Player(1), 'hbar', 1800.0, y, 0.0)
        call BlzSetUnitAttackCooldown(u, 30.0, 0)
        call IssueTargetOrder(u, "attack", it)
        set it = null
        return u
    endfunction

    public function Begin takes nothing returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_UNIT_ATTACKED, null)
        call TriggerAddAction(t, function OnAttacked)
        call BlzResetUnitAttack(null, 0)
        set waits = One(1500.0)
        set reset = One(2200.0)
        call BlzResetUnitAttack(reset, 0)
        call BlzResetUnitAttack(reset, 5)
        set t = null
    endfunction

    public function Reset takes nothing returns nothing
        call Say("attacks", I2S(waited) + ", " + I2S(again))
        call BlzResetUnitAttack(reset, 0)
    endfunction

    public function End takes nothing returns nothing
        call Say("attacks, one of them reset", I2S(waited) + ", " + I2S(again))
    endfunction

endlibrary
