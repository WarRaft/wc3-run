// The frames' events in a game of two (tests/maps/frame-events-net.sh):
// each player clicks their own, both one button; what they send of it
// is the same in both games, and the game's state after it (gold).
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
native BlzGetTriggerSyncPrefix takes nothing returns string
native BlzGetTriggerSyncData takes nothing returns string
native BlzSendSyncData takes string prefix, string data returns boolean
native BlzFrameClick takes framehandle frame returns nothing
globals
    constant playerevent EVENT_PLAYER_SYNC_DATA = ConvertPlayerEvent(309)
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

library FrameEventNetTests initializer Init

    globals
        private string array lines
        private integer count = 0
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
        call DisplayTextToPlayer(GetLocalPlayer(), 0, 0, s)
    endfunction

    private function Heard takes nothing returns nothing
        // (The player's own: what it gave is sent, done by all.)
        call BlzSendSyncData(BlzFrameGetName(BlzGetTriggerFrame()), I2S(GetHandleId(BlzGetTriggerFrameEvent())) + " by " + I2S(GetPlayerId(GetTriggerPlayer())) + ": " + R2SW(BlzGetTriggerFrameValue(), 1, 3) + " " + BlzGetTriggerFrameText())
    endfunction

    private function Came takes nothing returns nothing
        local player p = GetTriggerPlayer()
        local string name = BlzGetTriggerSyncPrefix()
        call Say(name + " [" + BlzGetTriggerSyncData() + "]")
        call SetPlayerState(p, PLAYER_STATE_RESOURCE_GOLD, GetPlayerState(p, PLAYER_STATE_RESOURCE_GOLD) + 10)
        // A frame gone by a click: in both games.
        if name == "NetGone" then
            call BlzDestroyFrame(BlzGetFrameByName("NetGone", 0))
        endif
        set p = null
    endfunction

    private function Listen takes framehandle f, integer e returns nothing
        local trigger t = CreateTrigger()
        call TriggerAddAction(t, function Heard)
        call BlzTriggerRegisterFrameEvent(t, f, ConvertFrameEventType(e))
        set t = null
    endfunction

    private function Make takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f = BlzCreateFrameByType("GLUETEXTBUTTON", "NetBoth", ui, "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.5)
        call Listen(f, 1)
        set f = BlzCreateFrameByType("GLUETEXTBUTTON", "NetFirst", ui, "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.5, 0.5)
        call Listen(f, 1)
        set f = BlzCreateFrameByType("GLUETEXTBUTTON", "NetGone", ui, "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.5, 0.44)
        call Listen(f, 1)
        set f = BlzCreateFrameByType("GLUECHECKBOX", "NetCheck", ui, "EscMenuCheckBoxTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.44)
        call Listen(f, 7)
        call Listen(f, 8)
        set f = BlzCreateFrameByType("EDITBOX", "NetEdit", ui, "EscMenuEditBoxTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, 0.36)
        call BlzFrameSetSize(f, 0.2, 0.03)
        call Listen(f, 9)
        call Listen(f, 16)
    endfunction

    private function Click takes nothing returns nothing
        call BlzFrameClick(BlzGetFrameByName("NetBoth", 0))
        if GetLocalPlayer() == Player(0) then
            call BlzFrameClick(BlzGetFrameByName("NetFirst", 0))
        else
            call BlzFrameClick(BlzGetFrameByName("NetCheck", 0))
            call BlzFrameClick(BlzGetFrameByName("NetCheck", 0))
            call BlzFrameClick(BlzGetFrameByName("NetGone", 0))
        endif
    endfunction

    // What both are told, and each player's gold.
    private function Write takes nothing returns nothing
        local integer i = 0
        call Say("gold " + I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD)) + " " + I2S(GetPlayerState(Player(1), PLAYER_STATE_RESOURCE_GOLD)))
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i == count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-frame-events-net-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    private function Init takes nothing returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterPlayerEvent(t, Player(0), EVENT_PLAYER_SYNC_DATA)
        call TriggerRegisterPlayerEvent(t, Player(1), EVENT_PLAYER_SYNC_DATA)
        call TriggerAddAction(t, function Came)
        set t = null
        call BlzLoadTOCFile("UI\\Templates.toc")
        call TimerStart(CreateTimer(), 0.0, false, function Make)
        call TimerStart(CreateTimer(), 2.0, false, function Click)
        call TimerStart(CreateTimer(), 12.0, false, function Write)
    endfunction

endlibrary
