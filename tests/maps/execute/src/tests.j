// How the game runs ExecuteFunc: a thread of its own (does the caller go
// on when the function waits?), from main, a trigger's action and a
// timer's callback; what a wait does in each. Each step a line of
// Logs\wc3run-execute.txt (tests/maps/execute.sh).

library ExecuteTests initializer Init

    globals
        private trigger t = CreateTrigger()
    endglobals

    private function Line takes string s returns nothing
        call Preload(s)
    endfunction

    function Execute_Main takes nothing returns nothing
        call Line("main: executed, before its wait, trigger " + I2S(GetHandleId(GetTriggeringTrigger())))
        call TriggerSleepAction(0.5)
        call Line("main: executed, after its wait, trigger " + I2S(GetHandleId(GetTriggeringTrigger())))
    endfunction

    function Execute_Action takes nothing returns nothing
        call Line("action: executed, trigger " + I2S(GetHandleId(GetTriggeringTrigger())) + " event " + I2S(GetHandleId(GetTriggerEventId())))
        call TriggerSleepAction(0.5)
        call Line("action: executed, after its wait, trigger " + I2S(GetHandleId(GetTriggeringTrigger())) + " event " + I2S(GetHandleId(GetTriggerEventId())))
    endfunction

    function Execute_Timer takes nothing returns nothing
        call Line("timer: executed, expired timer " + I2S(GetHandleId(GetExpiredTimer())) + " trigger " + I2S(GetHandleId(GetTriggeringTrigger())))
        call TriggerSleepAction(0.5)
        call Line("timer: executed, after its wait, expired timer " + I2S(GetHandleId(GetExpiredTimer())))
    endfunction

    function Execute_Nested takes nothing returns nothing
        call Line("nested: inner, trigger " + I2S(GetHandleId(GetTriggeringTrigger())))
    endfunction

    function Execute_Outer takes nothing returns nothing
        call Line("nested: outer, before, trigger " + I2S(GetHandleId(GetTriggeringTrigger())))
        call ExecuteFunc("Execute_Nested")
        call Line("nested: outer, after")
    endfunction

    private function Action takes nothing returns nothing
        call Line("action: trigger " + I2S(GetHandleId(GetTriggeringTrigger())) + " event " + I2S(GetHandleId(GetTriggerEventId())))
        call ExecuteFunc("Execute_Action")
        call Line("action: after ExecuteFunc")
        call TriggerSleepAction(1.0)
        call Line("action: after its own wait, trigger " + I2S(GetHandleId(GetTriggeringTrigger())))
    endfunction

    private function OnTimer takes nothing returns nothing
        call Line("timer: expired timer " + I2S(GetHandleId(GetExpiredTimer())) + " trigger " + I2S(GetHandleId(GetTriggeringTrigger())))
        call ExecuteFunc("Execute_Timer")
        call Line("timer: after ExecuteFunc")
        call TriggerSleepAction(0.2)
        call Line("timer: after its own wait")
    endfunction

    private function Done takes nothing returns nothing
        call Line("done")
        call PreloadGenEnd("Logs\\wc3run-execute.txt")
    endfunction

    private function Init takes nothing returns nothing
        call PreloadGenClear()
        call PreloadGenStart()
        call Line("main: before ExecuteFunc")
        call ExecuteFunc("Execute_Main")
        call Line("main: after ExecuteFunc")
        call ExecuteFunc("Execute_Outer")
        // At 1 s, not main's wait's 0.5: the two at one time, the game
        // runs them in either order (as its frames fall).
        call TriggerRegisterTimerEvent(t, 1.0, false)
        call TriggerAddAction(t, function Action)
        call TimerStart(CreateTimer(), 3.0, false, function OnTimer)
        call TimerStart(CreateTimer(), 6.0, false, function Done)
    endfunction

endlibrary
