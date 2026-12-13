// What a map's frames do when they're clicked, turned, typed in: checked
// by wc3-rs's Console, which runs the same triggers with no game
// (editor/src/made.test.rs: CODE_EVENTS_TREE). `Make` makes them and their
// triggers, `Press` does what the player would; the texts named CodeTold*
// say what came of it. Taken by tests/maps/fdf-models.sh <game> <out>
// code-events.
library CodeEvents initializer Start

    globals
        private framehandle log = null
        private string said = ""
        private integer clicks = 0
        private framehandle panel = null
        private framehandle slider = null
        private framehandle second = null
        private framehandle window = null
        private framehandle array rows
        private integer opened = 0
        private real y = 0.58
        private integer pressed = 0
        private framehandle mouse = null
        private string moused = ""
    endglobals

    private function B2S takes boolean b returns string
        if b then
            return "true"
        endif
        return "false"
    endfunction

    private function Log takes string s returns nothing
        set said = said + " " + s
        call BlzFrameSetText(log, said)
    endfunction

    private function Told takes string name, string text returns framehandle
        local framehandle f = BlzCreateFrameByType("TEXT", "CodeTold" + name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.25, y)
        call BlzFrameSetText(f, text)
        set y = y - 0.011
        return f
    endfunction

    private function On takes framehandle f, frameeventtype e, code action returns trigger
        local trigger t = CreateTrigger()
        call TriggerAddAction(t, action)
        call BlzTriggerRegisterFrameEvent(t, f, e)
        return t
    endfunction

    private function Button takes string name, real x, real top returns framehandle
        local framehandle f = BlzCreateFrameByType("GLUETEXTBUTTON", name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, x, top)
        call BlzFrameSetSize(f, 0.1, 0.025)
        call BlzFrameSetText(f, name)
        return f
    endfunction

    // Counted; only the player's own game writes it.
    private function Count takes nothing returns nothing
        set clicks = clicks + 1
        if GetTriggerPlayer() == GetLocalPlayer() then
            call BlzFrameSetText(BlzGetTriggerFrame(), "Clicked " + I2S(clicks))
        endif
    endfunction

    private function Toggle takes nothing returns nothing
        call BlzFrameSetVisible(panel, not BlzFrameIsVisible(panel))
        call Log("shown:" + B2S(BlzFrameIsVisible(panel)))
    endfunction

    private function Once takes nothing returns nothing
        call BlzFrameSetEnable(BlzGetTriggerFrame(), false)
        call BlzFrameSetPoint(BlzGetTriggerFrame(), FRAMEPOINT_TOPLEFT, panel, FRAMEPOINT_BOTTOMLEFT, 0.01, -0.02)
        call Log("once")
    endfunction

    private function Event takes nothing returns nothing
        call Log(BlzFrameGetName(BlzGetTriggerFrame()) + ":" + I2S(GetHandleId(BlzGetTriggerFrameEvent())) + ":" + R2S(BlzGetTriggerFrameValue()) + ":" + BlzGetTriggerFrameText() + ":" + R2S(BlzFrameGetValue(slider)))
    endfunction

    private function Mouse takes nothing returns nothing
        set moused = moused + " " + BlzFrameGetName(BlzGetTriggerFrame()) + ":" + I2S(GetHandleId(BlzGetTriggerFrameEvent())) + ":" + I2S(R2I(BlzGetTriggerFrameValue()))
        call BlzFrameSetText(mouse, moused)
    endfunction

    // Every event of a control's, to see what the mouse tells (by hand:
    // ALSO='12000ms:move ...').
    private function Watch takes framehandle f, real x, real top returns nothing
        call BlzFrameClearAllPoints(f)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, x, top)
        call BlzFrameSetSize(f, 0.1, 0.02)
        call On(f, FRAMEEVENT_CONTROL_CLICK, function Mouse)
        call On(f, FRAMEEVENT_MOUSE_ENTER, function Mouse)
        call On(f, FRAMEEVENT_MOUSE_LEAVE, function Mouse)
        call On(f, FRAMEEVENT_MOUSE_UP, function Mouse)
        call On(f, FRAMEEVENT_MOUSE_WHEEL, function Mouse)
    endfunction

    private function Watched takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f
        set mouse = Told("Mouse", "")
        call BlzFrameSetAbsPoint(mouse, FRAMEPOINT_TOPLEFT, 0.22, 0.228)
        call Watch(Button("M1", 0, 0), 0.28, 0.21)
        // Under a backdrop, under a text.
        call Watch(Button("M2", 0, 0), 0.42, 0.21)
        set f = BlzCreateFrameByType("BACKDROP", "CodeCover", ui, "", 0)
        call BlzFrameSetTexture(f, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, true)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.45, 0.21)
        call BlzFrameSetSize(f, 0.02, 0.02)
        call Watch(Button("M3", 0, 0), 0.28, 0.18)
        set f = BlzCreateFrameByType("TEXT", "CodeCoverText", ui, "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.31, 0.18)
        call BlzFrameSetText(f, "over")
        set f = Button("M4", 0, 0)
        call Watch(f, 0.42, 0.18)
        call BlzFrameSetEnable(f, false)
        set f = BlzCreateFrameByType("TEXT", "M5", ui, "", 0)
        call BlzFrameSetText(f, "a text")
        call Watch(f, 0.42, 0.15)
        set f = BlzCreateFrameByType("GLUECHECKBOX", "M6", ui, "EscMenuCheckBoxTemplate", 0)
        call Watch(f, 0.28, 0.15)
        call On(f, FRAMEEVENT_CHECKBOX_CHECKED, function Mouse)
        call BlzFrameSetSize(f, 0.024, 0.024)
    endfunction

    private function First takes nothing returns nothing
        call Log("first")
        call DisableTrigger(GetTriggeringTrigger())
        call BlzFrameClick(second)
        call Log("after")
    endfunction

    private function Second takes nothing returns nothing
        call Log("second")
        call BlzFrameSetValue(slider, 30)
        call BlzFrameSetValue(slider, 30)
    endfunction

    private function Wrong takes nothing returns nothing
        call Log("WRONG")
    endfunction

    private function Never takes nothing returns boolean
        return false
    endfunction

    private function IsRow takes nothing returns boolean
        return BlzGetTriggerFrame() != rows[1]
    endfunction

    private function Row takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i > 2 or rows[i] == BlzGetTriggerFrame()
            set i = i + 1
        endloop
        call Log("row" + I2S(i))
        call BlzFrameSetSize(BlzGetTriggerFrame(), 0.05 + 0.01 * i, 0.02)
    endfunction

    private function Close takes nothing returns nothing
        call BlzDestroyFrame(window)
        set window = null
        call Log("closed")
    endfunction

    private function Open takes nothing returns nothing
        if window != null then
            call Log("open already")
            return
        endif
        set opened = opened + 1
        set window = BlzCreateFrameByType("BACKDROP", "CodeWindow", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "EscMenuBackdrop", 0)
        call BlzFrameSetAbsPoint(window, FRAMEPOINT_TOPLEFT, 0.55, 0.35)
        call BlzFrameSetSize(window, 0.1 + 0.02 * opened, 0.1)
        call On(Button("CodeClose", 0.57, 0.32), FRAMEEVENT_CONTROL_CLICK, function Close)
        call BlzFrameSetParent(BlzGetFrameByName("CodeClose", 0), window)
    endfunction

    private struct Item
        framehandle frame
        integer worth = 5
        static thistype shown = 0

        private static method onClick takes nothing returns nothing
            set shown.worth = shown.worth * 2
            call BlzFrameSetText(shown.frame, "Worth " + I2S(shown.worth))
        endmethod

        static method create takes nothing returns thistype
            local thistype this = allocate()
            local trigger t = CreateTrigger()
            set frame = Button("CodeItem", 0.05, 0.25)
            call TriggerAddAction(t, function thistype.onClick)
            call BlzTriggerRegisterFrameEvent(t, frame, FRAMEEVENT_CONTROL_CLICK)
            set shown = this
            set t = null
            return this
        endmethod
    endstruct

    // Which events a kind of frame tells.
    private function Tells takes string kind returns nothing
        local framehandle f = BlzCreateFrameByType(kind, "", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        local string s = ""
        local integer i = 1
        loop
            exitwhen i > 16
            if BlzTriggerRegisterFrameEvent(CreateTrigger(), f, ConvertFrameEventType(i)) != null then
                set s = s + " " + I2S(i)
            endif
            set i = i + 1
        endloop
        call BlzFrameSetVisible(f, false)
        call Told(kind, s)
    endfunction

    function Make takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f
        local trigger t
        local integer i = 0
        call BlzLoadTOCFile("UI\\Templates.toc")
        call BlzLoadTOCFile("UI\\Told.toc")
        set log = Told("Log", "")
        call On(Button("CodeCount", 0.05, 0.55), FRAMEEVENT_CONTROL_CLICK, function Count)
        set panel = BlzCreateFrameByType("BACKDROP", "CodePanel", ui, "EscMenuBackdrop", 0)
        call BlzFrameSetAbsPoint(panel, FRAMEPOINT_TOPLEFT, 0.55, 0.55)
        call BlzFrameSetSize(panel, 0.12, 0.08)
        call On(Button("CodeToggle", 0.05, 0.52), FRAMEEVENT_CONTROL_CLICK, function Toggle)
        call On(Button("CodeOnce", 0.05, 0.49), FRAMEEVENT_CONTROL_CLICK, function Once)
        // A check box: what it tells, in order.
        set f = BlzCreateFrameByType("GLUECHECKBOX", "CodeCheck", ui, "EscMenuCheckBoxTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.46)
        call On(f, FRAMEEVENT_CONTROL_CLICK, function Event)
        call On(f, FRAMEEVENT_CHECKBOX_CHECKED, function Event)
        call On(f, FRAMEEVENT_CHECKBOX_UNCHECKED, function Event)
        // A slider, its value set before it's asked and after.
        set slider = BlzCreateFrameByType("SLIDER", "CodeSlide", ui, "EscMenuSliderTemplate", 0)
        call BlzFrameSetAbsPoint(slider, FRAMEPOINT_TOPLEFT, 0.05, 0.43)
        call BlzFrameSetMinMaxValue(slider, 0, 100)
        call BlzFrameSetStepSize(slider, 1)
        call BlzFrameSetValue(slider, 5)
        call On(slider, FRAMEEVENT_SLIDER_VALUE_CHANGED, function Event)
        call BlzFrameSetValue(slider, 10)
        // An edit box.
        set f = BlzCreateFrameByType("EDITBOX", "CodeEdit", ui, "EscMenuEditBoxTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.4)
        call BlzFrameSetSize(f, 0.15, 0.03)
        call On(f, FRAMEEVENT_EDITBOX_TEXT_CHANGED, function Event)
        // A menu.
        set f = BlzCreateFrame("ToldPopup", ui, 0, 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.36)
        call On(f, FRAMEEVENT_POPUPMENU_ITEM_CHANGED, function Event)
        // One clicks another, turns itself off.
        call On(Button("CodeFirst", 0.05, 0.32), FRAMEEVENT_CONTROL_CLICK, function First)
        set second = Button("CodeSecond", 0.05, 0.29)
        call On(second, FRAMEEVENT_CONTROL_CLICK, function Second)
        call BlzFrameSetVisible(second, false)
        // A struct's.
        call Item.create()
        // Not run: off, destroyed, a condition of two false; run twice:
        // registered twice, with two actions.
        set f = Button("CodeNot", 0.05, 0.22)
        call DisableTrigger(On(f, FRAMEEVENT_CONTROL_CLICK, function Wrong))
        call DestroyTrigger(On(f, FRAMEEVENT_CONTROL_CLICK, function Wrong))
        set t = On(f, FRAMEEVENT_CONTROL_CLICK, function Wrong)
        call TriggerAddCondition(t, Condition(function IsRow))
        call TriggerAddCondition(t, Condition(function Never))
        call On(f, FRAMEEVENT_MOUSE_ENTER, function Wrong)
        set t = On(f, FRAMEEVENT_CONTROL_CLICK, function Event)
        call BlzTriggerRegisterFrameEvent(t, f, FRAMEEVENT_CONTROL_CLICK)
        call TriggerAddAction(t, function Toggle)
        // One trigger of three frames, but one.
        set t = CreateTrigger()
        call TriggerAddCondition(t, Condition(function IsRow))
        call TriggerAddAction(t, function Row)
        loop
            exitwhen i > 2
            set rows[i] = Button("CodeRow" + I2S(i), 0.69, 0.5 - 0.03 * i)
            call BlzTriggerRegisterFrameEvent(t, rows[i], FRAMEEVENT_CONTROL_CLICK)
            set i = i + 1
        endloop
        // Makes a window with a button of its own.
        call On(Button("CodeOpen", 0.69, 0.55), FRAMEEVENT_CONTROL_CLICK, function Open)
        // A simple button.
        set f = BlzCreateSimpleFrame("ToldSimple", ui, 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.69, 0.4)
        call On(f, FRAMEEVENT_CONTROL_CLICK, function Event)
        call Watched()
        call Tells("FRAME")
        call Tells("BUTTON")
        call Tells("SPRITE")
        call Tells("TEXT")
        call Tells("BACKDROP")
        call Tells("TEXTBUTTON")
        call Tells("GLUEBUTTON")
        call Tells("GLUETEXTBUTTON")
        call Tells("CHECKBOX")
        call Tells("GLUECHECKBOX")
        call Tells("EDITBOX")
        call Tells("GLUEEDITBOX")
        call Tells("SLASHCHATBOX")
        call Tells("SLIDER")
        call Tells("SCROLLBAR")
        call Tells("STATUSBAR")
        call Tells("HIGHLIGHT")
        call Tells("MODEL")
        call Tells("DIALOG")
        call Tells("MENU")
        call Tells("POPUPMENU")
        call Tells("GLUEPOPUPMENU")
        call Tells("TEXTAREA")
        call Tells("LISTBOX")
        call Tells("RADIOGROUP")
        call Tells("CHATDISPLAY")
        call Tells("TIMERTEXT")
        call Tells("SIMPLEFRAME")
        call Tells("SIMPLEBUTTON")
        call Tells("SIMPLECHECKBOX")
        call Tells("SIMPLESTATUSBAR")
    endfunction

    private function Click takes string name returns nothing
        call BlzFrameClick(BlzGetFrameByName(name, 0))
    endfunction

    // As the player would (each comes back in a turn).
    private function Press takes nothing returns nothing
        set pressed = pressed + 1
        if pressed <= 3 then
            call Click("CodeCount")
        elseif pressed == 4 then
            call Click("CodeToggle")
        elseif pressed <= 6 then
            call Click("CodeOnce")
        elseif pressed <= 9 then
            call Click("CodeCheck")
        elseif pressed == 10 then
            call BlzFrameSetValue(slider, 40)
        elseif pressed == 11 then
            call BlzFrameSetText(BlzGetFrameByName("CodeEdit", 0), "typed")
        elseif pressed == 12 then
            call BlzFrameSetValue(BlzGetFrameByName("ToldPopup", 0), 1)
        elseif pressed <= 14 then
            call Click("CodeFirst")
        elseif pressed <= 16 then
            call Click("CodeItem")
        elseif pressed == 17 then
            call Click("CodeNot")
        elseif pressed <= 20 then
            call Click("CodeRow" + I2S(pressed - 18))
        elseif pressed <= 22 then
            call Click("CodeOpen")
        elseif pressed == 23 then
            call Click("CodeClose")
        elseif pressed == 24 then
            call Click("CodeOpen")
        elseif pressed == 25 then
            call Click("ToldSimple")
        elseif pressed == 26 then
            call BlzFrameSetMinMaxValue(slider, 0, 20)
        elseif pressed == 27 then
            call Click("M5")
        else
            call PauseTimer(GetExpiredTimer())
        endif
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
        call TimerStart(CreateTimer(), 0.35, true, function Press)
    endfunction

endlibrary
