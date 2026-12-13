// A map asking for wc3-run's JASS VM (wc3.bni's [jass] vm=1): its
// script, run by ours, writes what it computed to Logs\wc3run-jass.txt
// (tests/maps/jass.sh), each line as the game's VM gives it.

library JassTests initializer Init

    globals
        private string waits = ""
        private integer count = 0
        private real total = 0.0
        private string array names
        private group g = CreateGroup()
        private trigger t = CreateTrigger()
        private integer evaluated = 0
    endglobals

    private function Fib takes integer n returns integer
        if n < 2 then
            return n
        endif
        return Fib(n - 1) + Fib(n - 2)
    endfunction

    private function Each takes nothing returns nothing
        set count = count + 1
    endfunction

    private function Yes takes nothing returns boolean
        set evaluated = evaluated + 1
        return GetTriggerEvalCount(GetTriggeringTrigger()) >= 0
    endfunction

    public function Called takes nothing returns nothing
        set names[1] = "called"
    endfunction

    // What waits, and who for.
    private function W1 takes nothing returns nothing
        set waits = waits + " a"
        call TriggerSleepAction(0.3)
        set waits = waits + " a2"
    endfunction

    private function W2 takes nothing returns nothing
        set waits = waits + " b"
        call TriggerSleepAction(0.1)
        set waits = waits + " b2"
    endfunction

    private function WaitsTwice takes nothing returns integer
        call TriggerSleepAction(0.1)
        set waits = waits + " in"
        call TriggerSleepAction(0.1)
        return 3
    endfunction

    private function Asked takes nothing returns boolean
        set waits = waits + " q"
        call TriggerSleepAction(0.1)
        set waits = waits + " q2"
        return true
    endfunction

    private function Timed takes nothing returns nothing
        set waits = waits + " t"
        call TriggerSleepAction(0.1)
        set waits = waits + " t2"
    endfunction

    private function Waits takes nothing returns nothing
        local trigger w = CreateTrigger()
        local trigger q = CreateTrigger()
        local integer n = 4
        call TriggerAddAction(w, function W1)
        call TriggerAddAction(w, function W2)
        call TriggerExecute(w)
        set waits = waits + " c"
        call TriggerSleepAction(1.0)
        call TriggerExecuteWait(w)
        set waits = waits + " d"
        call TriggerSleepAction(1.0)
        set n = n + WaitsTwice()
        set waits = waits + " n" + I2S(n)
        call TriggerAddCondition(q, Condition(function Asked))
        if TriggerEvaluate(q) then
            set waits = waits + " yes"
        else
            set waits = waits + " no"
        endif
        call TimerStart(CreateTimer(), 0.1, false, function Timed)
        call ForForce(bj_FORCE_PLAYER[0], function Timed)
        set waits = waits + " e"
        call TriggerExecute(w)
        call DestroyTrigger(w)
        call TriggerSleepAction(1.5)
        call Preload("waits [" + waits + "]")
    endfunction

    private function Run takes nothing returns nothing
        local integer i = 0
        local real r = 0.5
        local unit u
        call PreloadGenClear()
        call PreloadGenStart()
        call Preload("fib [" + I2S(Fib(15)) + "]")
        loop
            exitwhen i >= 10
            set total = total + r * i
            set i = i + 1
        endloop
        call Preload("total [" + R2SW(total, 1, 3) + "]")
        set u = CreateUnit(Player(0), 'hfoo', 0.0, 0.0, 270.0)
        call GroupAddUnit(g, u)
        call GroupAddUnit(g, CreateUnit(Player(0), 'hfoo', 100.0, 0.0, 270.0))
        call ForGroup(g, function Each)
        call Preload("forgroup [" + I2S(count) + "]")
        call Preload("unit [" + GetUnitName(u) + "] [" + R2SW(GetUnitX(u), 1, 1) + "]")
        call TriggerAddCondition(t, Condition(function Yes))
        if TriggerEvaluate(t) then
            call Preload("evaluate [true] [" + I2S(evaluated) + "]")
        else
            call Preload("evaluate [false] [" + I2S(evaluated) + "]")
        endif
        call ExecuteFunc("JassTests_Called")
        call Preload("execute [" + names[1] + "]")
        call Preload("strings [" + SubString("warcraft", 0, 3) + I2S(StringLength("abc")) + "]")
        call TriggerSleepAction(0.5)
        call Preload("slept [" + I2S(Fib(10)) + "]")
        call Waits()
        call PreloadGenEnd("Logs\\wc3run-jass.txt")
    endfunction

    private function Init takes nothing returns nothing
        local trigger go = CreateTrigger()
        call TriggerRegisterTimerEvent(go, 0.0, false)
        call TriggerAddAction(go, function Run)
    endfunction

endlibrary
