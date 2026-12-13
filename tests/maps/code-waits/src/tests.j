// What a map's waits (TriggerSleepAction, PolledWait) do: checked by
// wc3-rs's Console, which runs them with no game (editor/src/made.test.rs:
// CODE_WAITS_TREE). The texts named CodeTold* say what came of it. Taken by
// tests/maps/fdf-models.sh <game> <out> code-waits.
library CodeWaits initializer Start

    globals
        private framehandle array logs
        private string array said
        private integer count = 0
        private real y = 0.55
        private timer clock = null
        private trigger twice = null
        private trigger off = null
        private trigger gone = null
        private trigger pressed = null
        private integer presses = 0
        private framehandle bar = null
        private framehandle button = null
        private timer expires = null
    endglobals

    private struct Holder
        integer n = 0

        method grow takes string s returns nothing
            set this.n = this.n + 1
            call TriggerSleepAction(0.3)
            set this.n = this.n + 1
            set said[3] = said[3] + " " + s + I2S(this.n)
            call BlzFrameSetText(logs[3], said[3])
        endmethod
    endstruct

    private function Told takes string name returns nothing
        set logs[count] = BlzCreateFrameByType("TEXT", "CodeTold" + name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[count], FRAMEPOINT_TOPLEFT, 0.05, y)
        set said[count] = ""
        set y = y - 0.02
        set count = count + 1
    endfunction

    private function Log takes integer i, string s returns nothing
        set said[i] = said[i] + " " + s
        call BlzFrameSetText(logs[i], said[i])
    endfunction

    private function Now takes nothing returns string
        return I2S(R2I(TimerGetElapsed(clock) * 100 + 0.5))
    endfunction

    private function On takes code f returns trigger
        local trigger t = CreateTrigger()
        call TriggerAddAction(t, f)
        return t
    endfunction

    private function Is takes boolean b returns string
        if b then
            return "1"
        endif
        return "0"
    endfunction

    // 0: who goes on as one waits.
    private function A1 takes nothing returns nothing
        call Log(0, "a")
        call TriggerSleepAction(0.5)
        call Log(0, "a2")
    endfunction

    private function A2 takes nothing returns nothing
        call Log(0, "b")
        call TriggerSleepAction(0.1)
        call Log(0, "b2")
    endfunction

    private function Order takes nothing returns nothing
        local trigger t = On(function A1)
        call TriggerAddAction(t, function A2)
        call TriggerExecute(t)
        call Log(0, "c")
    endfunction

    // 1: how long.
    private function Long takes nothing returns nothing
        call TriggerSleepAction(0)
        call Log(1, Now())
        call TriggerSleepAction(0)
        call Log(1, Now())
        call TriggerSleepAction(0.1)
        call Log(1, Now())
        call TriggerSleepAction(0.5)
        call Log(1, Now())
        call TriggerSleepAction(-1)
        call Log(1, Now())
        call TriggerSleepAction(1)
        call Log(1, Now())
    endfunction

    // 2: the same, polled.
    private function Polled takes nothing returns nothing
        call PolledWait(0)
        call Log(2, Now())
        call PolledWait(0.1)
        call Log(2, Now())
        call PolledWait(0.5)
        call Log(2, Now())
        call PolledWait(2.5)
        call Log(2, Now())
    endfunction

    // 3: its variables kept, in functions it called, loops.
    private function Deep takes string s returns integer
        local integer i = 0
        loop
            exitwhen i == 3
            if i == 1 then
                call TriggerSleepAction(0.2)
                call Log(3, s + I2S(i))
            endif
            set i = i + 1
        endloop
        return i
    endfunction

    private function Kept takes nothing returns nothing
        local Holder h = Holder.create()
        local integer n = 7
        call Deep("in")
        call Log(3, I2S(n))
        set n = n + Deep("value")
        call Log(3, I2S(n))
        call h.grow("h")
        call Log(3, I2S(h.n))
        loop
            set n = n - 5
            exitwhen n < 0
            call TriggerSleepAction(0.1)
            call Log(3, "n" + I2S(n))
        endloop
        call Log(3, "end")
    endfunction

    // 4: what it's run by, after.
    private function Data takes nothing returns nothing
        local framehandle f = BlzGetTriggerFrame()
        local trigger t = GetTriggeringTrigger()
        local timer e = GetExpiredTimer()
        local string s = Is(f == null) + Is(t == null) + Is(e == null)
        call TriggerSleepAction(0.2)
        call Log(4, s + "," + Is(BlzGetTriggerFrame() == f) + Is(GetTriggeringTrigger() == t) + Is(GetExpiredTimer() == e))
    endfunction

    // 5: where it isn't an action's.
    private function Timed takes nothing returns nothing
        call Log(5, "t")
        call TriggerSleepAction(0.1)
        call Log(5, "t2")
    endfunction

    private function Asked takes nothing returns boolean
        call Log(5, "q")
        call TriggerSleepAction(0.1)
        call Log(5, "q2")
        return true
    endfunction

    private function Yes takes nothing returns nothing
        call Log(5, "yes")
    endfunction

    private function Elsewhere takes nothing returns nothing
        local trigger t = On(function Yes)
        call TimerStart(CreateTimer(), 0.1, false, function Timed)
        call TriggerAddCondition(t, Condition(function Asked))
        if TriggerEvaluate(t) then
            call TriggerExecute(t)
        else
            call Log(5, "no")
        endif
        call Log(5, "then")
    endfunction

    // 6: again, off, gone as it waits.
    private function Twice takes nothing returns nothing
        local integer n = presses
        set presses = presses + 1
        call Log(6, "p" + I2S(n))
        call TriggerSleepAction(0.4)
        call Log(6, "w" + I2S(n))
        call BlzFrameSetSize(bar, 0.03 + 0.02 * n, 0.02)
    endfunction

    private function Off takes nothing returns nothing
        call TriggerSleepAction(0.2)
        call Log(6, "off")
    endfunction

    private function Gone takes nothing returns nothing
        call TriggerSleepAction(0.2)
        call Log(6, "gone")
    endfunction

    private function Again takes nothing returns nothing
        call TriggerExecute(twice)
        call TriggerSleepAction(0.2)
        call TriggerExecute(twice)
        call TriggerExecute(off)
        call DisableTrigger(off)
        call TriggerExecute(gone)
        call DestroyTrigger(gone)
        call Log(6, "set")
    endfunction

    // 7: other threads.
    private function Thread takes nothing returns nothing
        call Log(7, "x")
        call TriggerSleepAction(0.1)
        call Log(7, "x2")
    endfunction

    private function Threads takes nothing returns nothing
        local trigger t = On(function Thread)
        call Thread.execute()
        call Log(7, "a")
        call ExecuteFunc(SCOPE_PRIVATE + "Thread")
        call Log(7, "b")
        call TriggerSleepAction(1)
        call TriggerExecuteWait(t)
        call Log(7, "c")
        call TriggerSleepAction(0.5)
        call ConditionalTriggerExecute(t)
        call Log(7, "d")
    endfunction

    // 8: against timers and each other.
    private function Z1 takes nothing returns nothing
        call Log(8, "t5")
    endfunction

    private function W1 takes nothing returns nothing
        call TriggerSleepAction(0.5)
        call Log(8, "w1")
    endfunction

    private function W2 takes nothing returns nothing
        call TriggerSleepAction(0.5)
        call Log(8, "w2")
    endfunction

    private function W3 takes nothing returns nothing
        call TriggerSleepAction(0.2)
        call Log(8, "w3")
        call TriggerSleepAction(0.3)
        call Log(8, "w4")
    endfunction

    private function Click takes nothing returns nothing
        call BlzFrameClick(button)
    endfunction

    private function Go takes nothing returns nothing
        call TimerStart(clock, 1000, false, null)
        set twice = On(function Twice)
        set off = On(function Off)
        set gone = On(function Gone)
        call TriggerExecute(On(function Order))
        call TriggerExecute(On(function Long))
        call TriggerExecute(On(function Polled))
        call TriggerExecute(On(function Kept))
        call TriggerRegisterTimerEvent(pressed, 0.1, false)
        set expires = CreateTimer()
        call TriggerRegisterTimerExpireEvent(pressed, expires)
        call TimerStart(expires, 0.4, false, null)
        call TimerStart(CreateTimer(), 0.8, false, function Click)
        call TriggerExecute(On(function Again))
        call TriggerExecute(On(function Threads))
        call TimerStart(CreateTimer(), 0.5, false, function Z1)
        call TriggerExecute(On(function W1))
        call TriggerExecute(On(function W3))
        call TriggerExecute(On(function W2))
        call TriggerExecute(On(function Elsewhere))
    endfunction

    private function Make takes nothing returns nothing
        call Told("Order")
        call Told("Long")
        call Told("Polled")
        call Told("Kept")
        call Told("Data")
        call Told("Elsewhere")
        call Told("Again")
        call Told("Threads")
        call Told("Ties")
        set bar = BlzCreateFrameByType("BACKDROP", "CodeBar", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetTexture(bar, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, true)
        call BlzFrameSetAbsPoint(bar, FRAMEPOINT_TOPLEFT, 0.05, 0.3)
        call BlzFrameSetSize(bar, 0.02, 0.02)
        set pressed = On(function Data)
        set button = BlzCreateFrameByType("GLUETEXTBUTTON", "CodeButton", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(button, FRAMEPOINT_TOPLEFT, 0.05, 0.25)
        call BlzFrameSetSize(button, 0.14, 0.035)
        call BlzTriggerRegisterFrameEvent(pressed, button, FRAMEEVENT_CONTROL_CLICK)
        call TimerStart(CreateTimer(), 2, false, function Go)
    endfunction

    private function Start takes nothing returns nothing
        set clock = CreateTimer()
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
