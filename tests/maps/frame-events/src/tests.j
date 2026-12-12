// The frames' events (src/game/frame_events.rs): Reforged's natives on
// 1.26a (tests/maps/frame-events.sh).
type framehandle extends handle
type originframetype extends handle
type framepointtype extends handle
type frameeventtype extends handle
native ConvertOriginFrameType takes integer i returns originframetype
native ConvertFramePointType takes integer i returns framepointtype
native BlzGetOriginFrame takes originframetype frameType, integer index returns framehandle
native BlzGetFrameByName takes string name, integer createContext returns framehandle
native BlzFrameSetPoint takes framehandle frame, framepointtype point, framehandle relative, framepointtype relativePoint, real x, real y returns nothing
native BlzFrameSetAbsPoint takes framehandle frame, framepointtype point, real x, real y returns nothing
native BlzFrameSetSize takes framehandle frame, real width, real height returns nothing
native BlzFrameSetText takes framehandle frame, string text returns nothing
native BlzLoadTOCFile takes string TOCFile returns boolean
native BlzCreateFrame takes string name, framehandle owner, integer priority, integer createContext returns framehandle
native BlzCreateSimpleFrame takes string name, framehandle owner, integer createContext returns framehandle
native BlzCreateFrameByType takes string typeName, string name, framehandle owner, string inherits, integer createContext returns framehandle
native BlzDestroyFrame takes framehandle frame returns nothing
native BlzFrameGetName takes framehandle frame returns string
native ConvertFrameEventType takes integer i returns frameeventtype
native BlzTriggerRegisterFrameEvent takes trigger whichTrigger, framehandle frame, frameeventtype eventId returns event
native BlzGetTriggerFrame takes nothing returns framehandle
native BlzGetTriggerFrameEvent takes nothing returns frameeventtype
native BlzGetTriggerFrameValue takes nothing returns real
native BlzGetTriggerFrameText takes nothing returns string
native BlzFrameClick takes framehandle frame returns nothing
globals
    constant originframetype ORIGIN_FRAME_GAME_UI = ConvertOriginFrameType(0)
    constant framepointtype FRAMEPOINT_TOPLEFT = ConvertFramePointType(0)
    constant frameeventtype FRAMEEVENT_CONTROL_CLICK = ConvertFrameEventType(1)
    constant frameeventtype FRAMEEVENT_MOUSE_ENTER = ConvertFrameEventType(2)
    constant frameeventtype FRAMEEVENT_MOUSE_LEAVE = ConvertFrameEventType(3)
    constant frameeventtype FRAMEEVENT_MOUSE_UP = ConvertFrameEventType(4)
    constant frameeventtype FRAMEEVENT_MOUSE_WHEEL = ConvertFrameEventType(6)
    constant frameeventtype FRAMEEVENT_CHECKBOX_CHECKED = ConvertFrameEventType(7)
    constant frameeventtype FRAMEEVENT_CHECKBOX_UNCHECKED = ConvertFrameEventType(8)
    constant frameeventtype FRAMEEVENT_EDITBOX_TEXT_CHANGED = ConvertFrameEventType(9)
    constant frameeventtype FRAMEEVENT_POPUPMENU_ITEM_CHANGED = ConvertFrameEventType(10)
    constant frameeventtype FRAMEEVENT_SLIDER_VALUE_CHANGED = ConvertFrameEventType(13)
    constant frameeventtype FRAMEEVENT_DIALOG_CANCEL = ConvertFrameEventType(14)
    constant frameeventtype FRAMEEVENT_DIALOG_ACCEPT = ConvertFrameEventType(15)
    constant frameeventtype FRAMEEVENT_EDITBOX_ENTER = ConvertFrameEventType(16)
endglobals

library FrameEventTests initializer Init

    globals
        private string array lines
        private integer count = 0
        private boolean loaded = false
        private trigger off = null
        private integer refused = 0
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
        call DisplayTextToPlayer(GetLocalPlayer(), 0, 0, s)
    endfunction

    // An event's data, as its trigger's action has it.
    private function Told takes nothing returns nothing
        call Say(BlzFrameGetName(BlzGetTriggerFrame()) + " [" + I2S(GetHandleId(BlzGetTriggerFrameEvent())) + " by " + I2S(GetPlayerId(GetTriggerPlayer())) + ": " + R2S(BlzGetTriggerFrameValue()) + " " + BlzGetTriggerFrameText() + "]")
    endfunction

    private function Wrong takes nothing returns nothing
        call Say("WRONG: " + BlzFrameGetName(BlzGetTriggerFrame()) + "'s trigger run")
    endfunction

    private function No takes nothing returns boolean
        return false
    endfunction

    private function Listen takes framehandle f, integer e returns nothing
        local trigger t = CreateTrigger()
        call TriggerAddAction(t, function Told)
        if BlzTriggerRegisterFrameEvent(t, f, ConvertFrameEventType(e)) == null then
            set refused = refused + 1
        endif
    endfunction

    private function Make takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f
        local trigger t
        // A button: every event of a control's.
        set f = BlzCreateFrameByType("GLUETEXTBUTTON", "EventButton", ui, "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.5)
        call BlzFrameSetText(f, "A button")
        call Listen(f, 1)
        call Listen(f, 2)
        call Listen(f, 3)
        call Listen(f, 4)
        call Listen(f, 6)
        // Not run: turned off, destroyed, its condition false.
        set off = CreateTrigger()
        call TriggerAddAction(off, function Wrong)
        call BlzTriggerRegisterFrameEvent(off, f, FRAMEEVENT_CONTROL_CLICK)
        call DisableTrigger(off)
        set t = CreateTrigger()
        call TriggerAddAction(t, function Wrong)
        call BlzTriggerRegisterFrameEvent(t, f, FRAMEEVENT_CONTROL_CLICK)
        call DestroyTrigger(t)
        set t = CreateTrigger()
        call TriggerAddAction(t, function Wrong)
        call TriggerAddCondition(t, Condition(function No))
        call BlzTriggerRegisterFrameEvent(t, f, FRAMEEVENT_CONTROL_CLICK)
        // A check box, a slider, an edit box.
        set f = BlzCreateFrameByType("GLUECHECKBOX", "EventCheck", ui, "EscMenuCheckBoxTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.44)
        call Listen(f, 7)
        call Listen(f, 8)
        set f = BlzCreateFrameByType("SLIDER", "EventSlider", ui, "EscMenuSliderTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.4)
        call Listen(f, 13)
        set f = BlzCreateFrameByType("EDITBOX", "EventEdit", ui, "EscMenuEditBoxTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.36)
        call BlzFrameSetSize(f, 0.2, 0.03)
        call Listen(f, 9)
        call Listen(f, 16)
        // A simple button of the map's FDF.
        set f = BlzCreateSimpleFrame("EventSimple", ui, 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.3)
        call Listen(f, 1)
        call Listen(f, 2)
        call Listen(f, 3)
        // A popup menu of it.
        set f = BlzCreateFrame("EventPopup", ui, 0, 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.5, 0.35)
        call Listen(f, 10)
        // A button destroyed and made again: its first events gone.
        set f = BlzCreateFrameByType("GLUETEXTBUTTON", "EventAgain", ui, "ScriptDialogButton", 0)
        set t = CreateTrigger()
        call TriggerAddAction(t, function Wrong)
        call BlzTriggerRegisterFrameEvent(t, f, FRAMEEVENT_CONTROL_CLICK)
        call BlzDestroyFrame(f)
        set f = BlzCreateFrameByType("GLUETEXTBUTTON", "EventAgain", ui, "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.5, 0.5)
        call Listen(f, 1)
        // Refused: a press (the game has none), a backdrop's click.
        set refused = 0
        call Listen(f, 5)
        call Listen(BlzCreateFrameByType("BACKDROP", "EventBackdrop", ui, "", 0), 1)
        call Say("refused [" + I2S(refused) + "]")
    endfunction

    private function Click takes nothing returns nothing
        call BlzFrameClick(BlzGetFrameByName("EventButton", 0))
        call BlzFrameClick(BlzGetFrameByName("EventCheck", 0))
        call BlzFrameClick(BlzGetFrameByName("EventCheck", 0))
        call BlzFrameClick(BlzGetFrameByName("EventSimple", 0))
        call BlzFrameClick(BlzGetFrameByName("EventAgain", 0))
        call BlzFrameClick(BlzGetFrameByName("EventInit", 0))
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i == count
            call Preload(lines[i])
            set i = i + 1
        endloop
        if loaded then
            call PreloadGenEnd("Logs\\wc3run-frame-events-loaded.txt")
        else
            call PreloadGenEnd("Logs\\wc3run-frame-events-saved.txt")
        endif
    endfunction

    // The saved game's (its timer is in the save: not the loaded's).
    private function WriteSaved takes nothing returns nothing
        if not loaded then
            call Write()
        endif
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("wc3run-frame-events.w3z")
    endfunction

    // Loaded: clicked again, all but the first line anew.
    private function OnLoad takes nothing returns boolean
        set loaded = true
        set count = 1
        call TimerStart(CreateTimer(), 0.5, false, function Click)
        call TimerStart(CreateTimer(), 1.5, false, function Write)
        return false
    endfunction

    private function Init takes nothing returns nothing
        local trigger t = CreateTrigger()
        call BlzLoadTOCFile("UI\\Templates.toc")
        call BlzLoadTOCFile("UI\\Events.toc")
        call TriggerRegisterGameEvent(t, EVENT_GAME_LOADED)
        call TriggerAddCondition(t, Condition(function OnLoad))
        call TimerStart(CreateTimer(), 0.0, false, function Make)
        call TimerStart(CreateTimer(), 0.5, false, function Click)
        call TimerStart(CreateTimer(), 1.5, false, function Save)
        call TimerStart(CreateTimer(), 3.0, false, function WriteSaved)
        // Registered before the UI is there.
        call BlzCreateFrameByType("GLUETEXTBUTTON", "EventInit", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(BlzGetFrameByName("EventInit", 0), FRAMEPOINT_TOPLEFT, 0.5, 0.44)
        call Listen(BlzGetFrameByName("EventInit", 0), 1)
    endfunction

endlibrary
