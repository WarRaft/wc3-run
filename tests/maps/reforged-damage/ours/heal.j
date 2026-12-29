// BlzUnitHeal, which UjAPI hasn't.
library HealTests
    private function Heal takes unit u, unit by, real life returns string
        return R2S(BlzUnitHeal(u, by, life, false, false)) + ":" + R2S(GetWidgetLife(u)) + " "
    endfunction

    public function Lines takes nothing returns string
        local unit u = CreateUnit(Player(0), 'hfoo', 0.0, 0.0, 270.0)
        local string s
        call SetWidgetLife(u, 100.0)
        set s = Heal(u, u, 50.0) + Heal(u, null, 50.0) + Heal(u, u, 0.0) + Heal(u, u, -50.0) + Heal(u, u, 5000.0) + Heal(u, u, 10.0) + Heal(null, u, 10.0)
        call KillUnit(u)
        set s = s + Heal(u, u, 10.0)
        call RemoveUnit(u)
        set u = null
        return s
    endfunction
endlibrary
