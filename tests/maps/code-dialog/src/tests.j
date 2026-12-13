// Dialogs as the game draws them, for wc3-rs's Console (editor/src/
// made.test.rs: CODE_DIALOG_TREES). Taken by tests/maps/steps.sh <game>
// <out> code-dialog: each step's frames; Y lets the dialog go.

library CodeDialog initializer Start

    globals
        private framehandle step = null
        private integer at = 0
        private dialog shown = null
        private dialog early = null
        private dialog late = null
        private framehandle count = null
        private integer counted = 0
        private timer after = CreateTimer()
    endglobals

    private function Clicked takes nothing returns nothing
        call TimerStart(after, 0.1, false, null)
    endfunction

    private function Buttons takes integer n returns nothing
        local integer i = 0
        loop
            exitwhen i == n
            call DialogAddButton(shown, "Button " + I2S(i), 'Y' + i)
            set i = i + 1
        endloop
    endfunction

    private function Next takes nothing returns nothing
        local trigger t = CreateTrigger()
        set at = at + 1
        set shown = DialogCreate()
        if at == 1 then
            call DialogSetMessage(shown, "Ask")
            call DialogAddButton(shown, "Yes", 'Y')
            call DialogAddButton(shown, "No", 'N')
        elseif at == 2 then
            call DialogAddButton(shown, "|cffff0000Y|res, with no message", 'Y')
        elseif at == 3 then
            call DialogSetMessage(shown, "A long message: which of these do you choose, and why not any other of them, if there are others?")
            call DialogAddButton(shown, "One of them, its text longer than the button it's on is wide", 'Y')
            call DialogAddButton(shown, "Two", 0)
            call DialogAddButton(shown, "Three", '3')
            call DialogAddButton(shown, "Four", 512)
            call DialogAddQuitButton(shown, false, "Quit", 'Q')
        elseif at < 16 then
            call DialogSetMessage(shown, "Many")
            call Buttons(at - 3)
        elseif at < 22 then
            call Buttons(at - 15)
        elseif at == 22 then
            call DialogSetMessage(shown, "One|nTwo|nThree|nFour")
            call Buttons(3)
        elseif at == 23 then
            call DialogSetMessage(shown, "One|nTwo")
            call Buttons(2)
        elseif at == 24 then
            // Two made, the second shown first, then the first, then the
            // second again, changed.
            set early = shown
            call DialogSetMessage(early, "Early")
            call Buttons(1)
            set late = DialogCreate()
            set shown = late
            call DialogSetMessage(late, "Late")
            call Buttons(2)
        elseif at == 25 then
            set shown = early
        elseif at == 26 then
            set shown = late
            call DialogSetMessage(late, "Late again")
            call Buttons(1)
        elseif at == 27 then
            // Two at once.
            call DialogSetMessage(shown, "Below")
            call Buttons(1)
            call DialogDisplay(Player(0), shown, true)
            set shown = DialogCreate()
            call DialogSetMessage(shown, "Above")
            call Buttons(1)
        elseif at == 28 then
            call DialogSetMessage(shown, "Line one|nLine two")
        else
            call BlzFrameSetText(step, "end")
            return
        endif
        call TriggerRegisterDialogEvent(t, shown)
        call TriggerAddAction(t, function Clicked)
        call BlzFrameSetText(step, "dialog-" + I2S(at))
        call DialogDisplay(Player(0), shown, true)
    endfunction

    private function Count takes nothing returns nothing
        set counted = counted + 1
        call BlzFrameSetText(count, I2S(counted))
    endfunction

    private function Make takes nothing returns nothing
        local trigger t = CreateTrigger()
        set count = BlzCreateFrameByType("TEXT", "CodeCount", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(count, FRAMEPOINT_TOPLEFT, 0.02, 0.54)
        call TimerStart(CreateTimer(), 0.1, true, function Count)
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.02, 0.56)
        call SelectUnit(gg_unit_hfoo_0002, true)
        call TriggerRegisterTimerExpireEvent(t, after)
        call TriggerAddAction(t, function Next)
        call Next()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
