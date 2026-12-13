// What a map's timers do, in order: checked by wc3-rs's Console, which
// runs them with no game (editor/src/made.test.rs: CODE_TIMERS_TREE). The
// texts named CodeTold* say what came of it. Taken by
// tests/maps/fdf-models.sh <game> <out> code-timers.
library CodeTimers initializer Start

    globals
        private framehandle array logs
        private string array said
        private integer count = 0
        private real y = 0.55
        private timer clock = null
        private timer held = null
        private timer again = null
        private timer periodic = null
        private timer gone = null
        private timer fast = null
        private timer once = null
        private timer half = null
        private timer runs = null
        private integer binary = 0
        private integer ticks = 0
        private integer held_ticks = 0
        private integer restarts = 0
        private integer zeros = 0
        private integer steps = 0
        private framehandle mover = null
    endglobals

    private function Told takes string name returns nothing
        set logs[count] = BlzCreateFrameByType("TEXT", "CodeTold" + name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[count], FRAMEPOINT_TOPLEFT, 0.05, y)
        set said[count] = ""
        set y = y - 0.025
        set count = count + 1
    endfunction

    private function Log takes integer i, string s returns nothing
        set said[i] = said[i] + " " + s
        call BlzFrameSetText(logs[i], said[i])
    endfunction

    // The time, to a tenth.
    private function Now takes nothing returns string
        return I2S(R2I(TimerGetElapsed(clock) * 10 + 0.5))
    endfunction

    private function A takes nothing returns nothing
        call Log(0, "a")
    endfunction

    private function B takes nothing returns nothing
        call Log(0, "b")
    endfunction

    private function P takes nothing returns nothing
        set ticks = ticks + 1
        call Log(0, "p" + I2S(ticks))
        if ticks == 4 then
            call PauseTimer(GetExpiredTimer())
        endif
    endfunction

    private function X takes nothing returns nothing
        call Log(0, "x")
    endfunction

    private function Clicked takes nothing returns nothing
        call Log(8, "click")
    endfunction

    private function Z takes nothing returns nothing
        call Log(0, "z")
        call TimerStart(CreateTimer(), 0, false, function X)
        call BlzFrameClick(BlzGetFrameByName("CodeButton", 0))
    endfunction

    private function W takes nothing returns nothing
        call Log(0, "w")
    endfunction

    // Started again by itself.
    private function Again takes nothing returns nothing
        set restarts = restarts + 1
        call Log(1, "r" + Now())
        if restarts < 3 then
            call TimerStart(GetExpiredTimer(), 0.2 * restarts, false, function Again)
        endif
    endfunction

    // Held at 0.5, let go at 1.2.
    private function Held takes nothing returns nothing
        set held_ticks = held_ticks + 1
        call Log(2, "h" + Now())
        if held_ticks == 5 then
            call PauseTimer(held)
        endif
    endfunction

    private function Hold takes nothing returns nothing
        call PauseTimer(held)
        call Log(2, "hold" + I2S(R2I(TimerGetRemaining(held) * 10 + 0.5)) + "," + I2S(R2I(TimerGetElapsed(held) * 10 + 0.5)) + "," + I2S(R2I(TimerGetTimeout(held) * 10 + 0.5)))
    endfunction

    private function Resume takes nothing returns nothing
        call ResumeTimer(held)
        call Log(2, "go")
    endfunction

    // One that's done, resumed.
    private function Once takes nothing returns nothing
        call Log(3, "o" + Now())
    endfunction

    private function OnceMore takes nothing returns nothing
        call Log(3, "left" + I2S(R2I(TimerGetRemaining(once) * 10 + 0.5)) + "," + I2S(R2I(TimerGetElapsed(once) * 10 + 0.5)))
        call ResumeTimer(once)
        call Log(3, "more" + Now())
    endfunction

    private function Wrong takes nothing returns nothing
        call Log(3, "WRONG")
    endfunction

    // Triggers of a time, of a timer's end (after its function?).
    private function Fired takes nothing returns nothing
        call Log(4, "t" + Now())
        if GetExpiredTimer() == again then
            call Log(4, "again")
        endif
    endfunction

    private function Periodic takes nothing returns nothing
        call Log(4, "e" + Now())
        if restarts > 2 then
            call DisableTrigger(GetTriggeringTrigger())
        endif
    endfunction

    private function Own takes nothing returns nothing
        call Log(4, "own")
    endfunction

    private function Fast takes nothing returns nothing
        set zeros = zeros + 1
        if zeros == 5 then
            call DestroyTimer(GetExpiredTimer())
            call Log(5, "five")
        endif
    endfunction

    private function Move takes nothing returns nothing
        set steps = steps + 1
        call BlzFrameClearAllPoints(mover)
        call BlzFrameSetAbsPoint(mover, FRAMEPOINT_TOPLEFT, 0.05 + 0.01 * steps, 0.35)
        if steps == 20 then
            call DestroyTimer(GetExpiredTimer())
        endif
    endfunction

    // Of one time, with nothing lost in the sums: by when they're started?
    private function T1 takes nothing returns nothing
        call Log(6, "1")
    endfunction

    private function T2 takes nothing returns nothing
        call Log(6, "2")
    endfunction

    private function T3 takes nothing returns nothing
        call Log(6, "3")
    endfunction

    private function TP takes nothing returns nothing
        set binary = binary + 1
        call Log(6, "p")
        if binary == 4 then
            call DestroyTimer(GetExpiredTimer())
        endif
    endfunction

    private function TL takes nothing returns nothing
        call Log(6, "l")
        call TimerStart(CreateTimer(), 0.25, false, function T3)
        call TimerStart(CreateTimer(), 0.5, false, function T3)
    endfunction

    // Held halfway, let go; let go as it runs; its time asked then.
    private function Half takes nothing returns nothing
        call Log(7, "f" + Now())
    endfunction

    private function Runs takes nothing returns nothing
        call Log(7, "g" + Now())
        if TimerGetElapsed(clock) > 3.1 then
            call PauseTimer(runs)
        endif
    endfunction

    private function HalfHold takes nothing returns nothing
        call PauseTimer(half)
        call ResumeTimer(runs)
    endfunction

    private function HalfGo takes nothing returns nothing
        call ResumeTimer(half)
        call ResumeTimer(half)
        call Log(7, "go" + I2S(R2I(TimerGetRemaining(half) * 10 + 0.5)) + "," + I2S(R2I(TimerGetElapsed(half) * 10 + 0.5)) + "," + I2S(R2I(TimerGetTimeout(half) * 10 + 0.5)))
    endfunction

    private function HalfTold takes nothing returns nothing
        call Log(7, "at" + Now() + ":" + I2S(R2I(TimerGetRemaining(half) * 10 + 0.5)) + "," + I2S(R2I(TimerGetElapsed(half) * 10 + 0.5)) + "," + I2S(R2I(TimerGetTimeout(half) * 10 + 0.5)))
    endfunction

    // As most maps do: the frames made once the game is on.
    private function Make takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local trigger t = CreateTrigger()
        local framehandle f = BlzCreateFrameByType("GLUETEXTBUTTON", "CodeButton", ui, "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.3)
        call TriggerAddAction(t, function Clicked)
        call BlzTriggerRegisterFrameEvent(t, f, FRAMEEVENT_CONTROL_CLICK)
        set mover = BlzCreateFrameByType("BACKDROP", "CodeMover", ui, "", 0)
        call BlzFrameSetTexture(mover, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, true)
        call BlzFrameSetAbsPoint(mover, FRAMEPOINT_TOPLEFT, 0.05, 0.35)
        call BlzFrameSetSize(mover, 0.03, 0.03)
        call Told("Order")
        call Told("Again")
        call Told("Held")
        call Told("Once")
        call Told("Triggers")
        call Told("Fast")
        call Told("Ties")
        call Told("Half")
        call Told("Click")
        call TimerStart(clock, 1000, false, null)
        // Of one time: in what order.
        call TimerStart(CreateTimer(), 0.3, false, function A)
        call TimerStart(CreateTimer(), 0.1, true, function P)
        call TimerStart(CreateTimer(), 0.3, false, function B)
        call TimerStart(CreateTimer(), 0, false, function Z)
        call TimerStart(CreateTimer(), 0, false, function W)
        set again = CreateTimer()
        call TimerStart(again, 0.2, false, function Again)
        set held = CreateTimer()
        call TimerStart(held, 0.3, true, function Held)
        call TimerStart(CreateTimer(), 0.5, false, function Hold)
        call TimerStart(CreateTimer(), 1.2, false, function Resume)
        set once = CreateTimer()
        call TimerStart(once, 0.4, false, function Once)
        call TimerStart(CreateTimer(), 0.8, false, function OnceMore)
        set gone = CreateTimer()
        call TimerStart(gone, 0.2, false, function Wrong)
        call DestroyTimer(gone)
        set gone = CreateTimer()
        call TimerStart(gone, 0.2, false, function Wrong)
        call PauseTimer(gone)
        set t = CreateTrigger()
        call TriggerAddAction(t, function Fired)
        call TriggerRegisterTimerEvent(t, 0.6, false)
        call TriggerRegisterTimerExpireEvent(t, again)
        set t = CreateTrigger()
        call TriggerAddAction(t, function Periodic)
        call TriggerRegisterTimerEvent(t, 0.5, true)
        set periodic = CreateTimer()
        call TimerStart(periodic, 0.7, false, function Own)
        set t = CreateTrigger()
        call TriggerAddAction(t, function Fired)
        call TriggerRegisterTimerExpireEvent(t, periodic)
        set fast = CreateTimer()
        call TimerStart(fast, 0, true, function Fast)
        call TimerStart(CreateTimer(), 0.03, true, function Move)
        call TimerStart(CreateTimer(), 0.5, false, function T1)
        call TimerStart(CreateTimer(), 0.25, false, function TL)
        call TimerStart(CreateTimer(), 0.25, true, function TP)
        call TimerStart(CreateTimer(), 0.5, false, function T2)
        call TimerStart(CreateTimer(), 0.75, false, function T2)
        call TimerStart(CreateTimer(), 1.0, false, function T2)
        set half = CreateTimer()
        call TimerStart(half, 0.6, false, function Half)
        set runs = CreateTimer()
        call TimerStart(runs, 0.4, true, function Runs)
        call TimerStart(CreateTimer(), 0.2, false, function HalfHold)
        call TimerStart(CreateTimer(), 1.0, false, function HalfGo)
        call TimerStart(CreateTimer(), 1.5, false, function HalfTold)
        call TimerStart(CreateTimer(), 3.0, false, function HalfTold)
    endfunction

    private function Start takes nothing returns nothing
        set clock = CreateTimer()
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
