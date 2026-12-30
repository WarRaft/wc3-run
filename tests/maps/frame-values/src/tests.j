// The frames' values and state (src/game/frame_values.rs): Reforged's
// natives on 1.26a (tests/maps/frame-values.sh).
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
native BlzFrameGetText takes framehandle frame returns string
native BlzFrameClearAllPoints takes framehandle frame returns nothing
native BlzFrameSetTextSizeLimit takes framehandle frame, integer size returns nothing
native BlzFrameGetTextSizeLimit takes framehandle frame returns integer
native BlzFrameSetFocus takes framehandle frame, boolean flag returns nothing
native BlzFrameSetEnable takes framehandle frame, boolean enabled returns nothing
native BlzFrameGetEnable takes framehandle frame returns boolean
native BlzFrameSetAlpha takes framehandle frame, integer alpha returns nothing
native BlzFrameGetAlpha takes framehandle frame returns integer
native BlzFrameSetValue takes framehandle frame, real value returns nothing
native BlzFrameGetValue takes framehandle frame returns real
native BlzFrameSetMinMaxValue takes framehandle frame, real minValue, real maxValue returns nothing
native BlzFrameSetStepSize takes framehandle frame, real stepSize returns nothing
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

library FrameValueTests initializer Init

    globals
        private string array lines
        private integer count = 0
        private boolean loaded = false
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
        call DisplayTimedTextToPlayer(GetLocalPlayer(), 0, 0, 5, s)
    endfunction

    private function Heard takes nothing returns nothing
        call Say("told " + BlzFrameGetName(BlzGetTriggerFrame()) + " [" + I2S(GetHandleId(BlzGetTriggerFrameEvent())) + ": " + R2SW(BlzGetTriggerFrameValue(), 1, 3) + " " + BlzGetTriggerFrameText() + "]")
        // The keyboard given back: Enter doesn't click it again.
        if BlzFrameGetName(BlzGetTriggerFrame()) == "ValueButton" and GetLocalPlayer() == GetTriggerPlayer() then
            call BlzFrameSetFocus(BlzGetTriggerFrame(), false)
        endif
    endfunction

    private function Listen takes framehandle f, integer e returns nothing
        local trigger t = CreateTrigger()
        call TriggerAddAction(t, function Heard)
        call BlzTriggerRegisterFrameEvent(t, f, ConvertFrameEventType(e))
        set t = null
    endfunction

    private function B2S takes boolean b returns string
        if b then
            return "on"
        endif
        return "off"
    endfunction

    private function Named takes string name returns framehandle
        return BlzGetFrameByName(name, 0)
    endfunction

    private function Make takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f = BlzCreateFrameByType("GLUETEXTBUTTON", "ValueButton", ui, "ScriptDialogButton", 0)
        call BlzFrameSetText(f, "Stays")
        call BlzFrameClearAllPoints(f)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.5)
        call Listen(f, 1)
        set f = BlzCreateFrameByType("GLUETEXTBUTTON", "ValueOff", ui, "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.5, 0.5)
        call BlzFrameSetText(f, "Disabled")
        call Listen(f, 1)
        call BlzFrameSetEnable(f, false)
        // Half seen: a button, a simple button's icon.
        set f = BlzCreateFrameByType("GLUETEXTBUTTON", "ValueHalf", ui, "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.5, 0.44)
        call BlzFrameSetText(f, "Half")
        call BlzFrameSetAlpha(f, 100)
        set f = BlzCreateSimpleFrame("EventSimple", ui, 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.3)
        call Listen(f, 1)
        call BlzFrameSetAlpha(f, 100)
        set f = BlzCreateSimpleFrame("EventSimple", ui, 1)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.1, 0.3)
        call BlzFrameSetEnable(f, false)
        // A slider by tens, from 0 to 100.
        set f = BlzCreateFrameByType("SLIDER", "ValueSlider", ui, "EscMenuSliderTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.4)
        call Listen(f, 13)
        call BlzFrameSetMinMaxValue(f, 0, 100)
        call BlzFrameSetStepSize(f, 10)
        call BlzFrameSetValue(f, 70)
        call BlzFrameSetValue(f, 70)
        set f = BlzCreateFrameByType("SLIDER", "ValueSliderOff", ui, "EscMenuSliderTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.3, 0.4)
        call Listen(f, 13)
        call BlzFrameSetValue(f, 5)
        call BlzFrameSetEnable(f, false)
        set f = BlzCreateFrameByType("EDITBOX", "ValueEdit", ui, "EscMenuEditBoxTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.36)
        call BlzFrameSetSize(f, 0.2, 0.03)
        call Listen(f, 9)
        call BlzFrameSetTextSizeLimit(f, 9)
        call BlzFrameSetText(f, "Правка")
        set f = BlzCreateFrame("EventPopup", ui, 0, 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.5, 0.35)
        call Listen(f, 10)
        call BlzFrameSetValue(f, 2)
        // Out of it: nothing (said in the log).
        call BlzFrameSetValue(f, 9)
        set f = BlzCreateSimpleFrame("ValueSimpleBar", ui, 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.5, 0.39)
        call BlzFrameSetMinMaxValue(f, 0, 10)
        call BlzFrameSetValue(f, 3)
        // Of no value: nothing.
        call BlzFrameSetValue(Named("ValueButton"), 3)
    endfunction

    private function Dump takes nothing returns nothing
        call Say("button [" + BlzFrameGetText(Named("ValueButton")) + " " + B2S(BlzFrameGetEnable(Named("ValueButton"))) + " " + I2S(BlzFrameGetAlpha(Named("ValueButton"))) + " " + R2SW(BlzFrameGetValue(Named("ValueButton")), 1, 3) + "]")
        call Say("off [" + B2S(BlzFrameGetEnable(Named("ValueOff"))) + " " + B2S(BlzFrameGetEnable(Named("ValueSliderOff"))) + " " + B2S(BlzFrameGetEnable(BlzGetFrameByName("EventSimple", 1))) + " " + B2S(BlzFrameGetEnable(Named("EventSimple"))) + "]")
        call Say("half [" + I2S(BlzFrameGetAlpha(Named("ValueHalf"))) + " " + I2S(BlzFrameGetAlpha(Named("EventSimple"))) + " " + I2S(BlzFrameGetAlpha(BlzGetFrameByName("EventSimple", 1))) + "]")
        call Say("sliders [" + R2SW(BlzFrameGetValue(Named("ValueSlider")), 1, 3) + " " + R2SW(BlzFrameGetValue(Named("ValueSliderOff")), 1, 3) + "]")
        call Say("edit [" + BlzFrameGetText(Named("ValueEdit")) + " " + I2S(BlzFrameGetTextSizeLimit(Named("ValueEdit"))) + "]")
        call Say("popup [" + R2SW(BlzFrameGetValue(Named("EventPopup")), 1, 3) + "]")
        call Say("bar [" + R2SW(BlzFrameGetValue(Named("ValueSimpleBar")), 1, 3) + "]")
        call BlzFrameClick(Named("ValueOff"))
        call BlzFrameClick(Named("EventSimple"))
        call BlzFrameSetFocus(Named("ValueEdit"), true)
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
            call PreloadGenEnd("Logs\\wc3run-frame-values-loaded.txt")
        else
            call PreloadGenEnd("Logs\\wc3run-frame-values-saved.txt")
        endif
    endfunction

    private function WriteSaved takes nothing returns nothing
        if not loaded then
            call Write()
        endif
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("wc3run-frame-values.w3z")
    endfunction

    // Loaded: the same read again, nothing told of what's put again.
    private function OnLoad takes nothing returns boolean
        set loaded = true
        set count = 0
        call TimerStart(CreateTimer(), 0.5, false, function Dump)
        call TimerStart(CreateTimer(), 1.5, false, function Write)
        return false
    endfunction

    private function Init takes nothing returns nothing
        local trigger t = CreateTrigger()
        call BlzLoadTOCFile("UI\\Templates.toc")
        call BlzLoadTOCFile("UI\\Events.toc")
        call BlzLoadTOCFile("UI\\Values.toc")
        call TriggerRegisterGameEvent(t, EVENT_GAME_LOADED)
        call TriggerAddCondition(t, Condition(function OnLoad))
        call TimerStart(CreateTimer(), 0.0, false, function Make)
        // Later than what's told comes (by the net's turns).
        call TimerStart(CreateTimer(), 1.2, false, function Dump)
        call TimerStart(CreateTimer(), 1.5, false, function Save)
        call TimerStart(CreateTimer(), 3.0, false, function WriteSaved)
    endfunction

endlibrary
