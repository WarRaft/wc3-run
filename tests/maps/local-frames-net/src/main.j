// What's made for one player alone in a game of two
// (MAP=local-frames-net tests/maps/frame-events-net.sh): localframes, usual
// frames of the same name, their events. The numbers of all's frames and the
// game's handles after it are the same in both games; what the player's own
// event does is sent (BlzSendSyncData), and done by all.
type framehandle extends handle
type localframe extends framehandle
type originframetype extends handle
type framepointtype extends handle
type frameeventtype extends handle
native ConvertOriginFrameType takes integer i returns originframetype
native ConvertFramePointType takes integer i returns framepointtype
native ConvertFrameEventType takes integer i returns frameeventtype
native BlzCreateFrameByType takes string typeName, string name, framehandle owner, string inherits, integer createContext returns framehandle
native BlzFrameClick takes framehandle frame returns nothing
native BlzFrameSetAbsPoint takes framehandle frame, framepointtype point, real x, real y returns nothing
native BlzGetOriginFrame takes originframetype frameType, integer index returns framehandle
native BlzGetTriggerFrame takes nothing returns framehandle
native BlzGetTriggerSyncData takes nothing returns string
native BlzSendSyncData takes string prefix, string data returns boolean
native BlzTriggerRegisterFrameEvent takes trigger whichTrigger, framehandle frame, frameeventtype eventId returns event
native BlzTriggerRegisterPlayerSyncEvent takes trigger whichTrigger, player whichPlayer, string prefix, boolean fromServer returns event
native CreateLocalFrame takes string name, framehandle owner, integer priority, integer createContext returns localframe
native CreateLocalFrameByType takes string typeName, string name, framehandle owner, string inherits, integer createContext returns localframe
native TriggerRegisterFrameEvent takes trigger whichTrigger, framehandle whichFrame, frameeventtype eventId returns event
globals
    constant originframetype ORIGIN_FRAME_GAME_UI = ConvertOriginFrameType(0)
    constant framepointtype FRAMEPOINT_TOPLEFT = ConvertFramePointType(0)
    constant frameeventtype FRAMEEVENT_CONTROL_CLICK = ConvertFrameEventType(1)
endglobals

library LocalFramesNet initializer Init

    globals
        private string array lines
        private integer count = 0
        private trigger own
        private trigger all
        private framehandle ui
        private framehandle one
        private framehandle two
        private localframe mine
        private framehandle usual
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
    endfunction

    private function B takes boolean b returns string
        if b then
            return "yes"
        endif
        return "no"
    endfunction

    private function Button takes real y returns framehandle
        local framehandle f = BlzCreateFrameByType("GLUETEXTBUTTON", "Same", ui, "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, y)
        return f
    endfunction

    // The player's own: no state changed, no handle made.
    private function Own takes nothing returns nothing
        if BlzGetTriggerFrame() == mine then
            call BlzSendSyncData("cast", "64.5")
        else
            call BlzSendSyncData("cast", "-64.5")
        endif
    endfunction

    private function Cast takes nothing returns nothing
        local unit u = CreateUnit(GetTriggerPlayer(), 'hfoo', S2R(BlzGetTriggerSyncData()), 0, 0)
        call Say("cast by " + I2S(GetPlayerId(GetTriggerPlayer())) + " at " + BlzGetTriggerSyncData() + ", handle " + I2S(GetHandleId(u)))
        set u = null
    endfunction

    private function Heard takes nothing returns nothing
        call BlzSendSyncData("number", I2S(GetHandleId(BlzGetTriggerFrame())))
    endfunction

    // A frame's number sent is the same frame in every game.
    private function Number takes nothing returns nothing
        local integer n = S2I(BlzGetTriggerSyncData())
        call Say("all's " + B(n == GetHandleId(one)) + " " + B(n == GetHandleId(two)) + " by " + I2S(GetPlayerId(GetTriggerPlayer())))
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        set ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        set own = CreateTrigger()
        call TriggerAddAction(own, function Own)
        set all = CreateTrigger()
        call TriggerAddAction(all, function Heard)
        set one = Button(0.5)
        if GetLocalPlayer() == Player(0) then
            loop
                exitwhen i == 5
                set mine = CreateLocalFrameByType("GLUETEXTBUTTON", "Same", ui, "ScriptDialogButton", 0)
                call BlzFrameSetAbsPoint(mine, FRAMEPOINT_TOPLEFT, 0.5, 0.5 - 0.04 * i)
                set i = i + 1
            endloop
            set usual = BlzCreateFrameByType("GLUETEXTBUTTON", "Same", ui, "ScriptDialogButton", 0)
            call BlzFrameSetAbsPoint(usual, FRAMEPOINT_TOPLEFT, 0.3, 0.3)
            call BlzTriggerRegisterFrameEvent(own, mine, FRAMEEVENT_CONTROL_CLICK)
            call TriggerRegisterFrameEvent(own, usual, FRAMEEVENT_CONTROL_CLICK)
            set mine = CreateLocalFrame("ScriptDialogButton", ui, 0, 0)
            call BlzFrameSetAbsPoint(mine, FRAMEPOINT_TOPLEFT, 0.3, 0.4)
            call TriggerRegisterFrameEvent(own, mine, FRAMEEVENT_CONTROL_CLICK)
        endif
        set two = Button(0.44)
        call BlzTriggerRegisterFrameEvent(all, one, FRAMEEVENT_CONTROL_CLICK)
        call BlzTriggerRegisterFrameEvent(all, two, FRAMEEVENT_CONTROL_CLICK)
        call Say("numbers " + I2S(GetHandleId(one)) + " " + I2S(GetHandleId(two)))
        call Say("the next handle " + I2S(GetHandleId(CreateUnit(Player(0), 'hpea', 200, 200, 0))))
    endfunction

    private function Click takes nothing returns nothing
        if GetLocalPlayer() == Player(0) then
            call BlzFrameClick(mine)
            call BlzFrameClick(usual)
            call BlzFrameClick(two)
        else
            call BlzFrameClick(one)
        endif
    endfunction

    private function After takes nothing returns nothing
        call Say("handles after " + I2S(GetHandleId(CreateUnit(Player(1), 'hpea', -200, 200, 0))))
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
        call PreloadGenEnd("Logs\\wc3run-local-frames-net-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    private function Init takes nothing returns nothing
        local trigger t = CreateTrigger()
        call BlzTriggerRegisterPlayerSyncEvent(t, Player(0), "cast", false)
        call BlzTriggerRegisterPlayerSyncEvent(t, Player(1), "cast", false)
        call TriggerAddAction(t, function Cast)
        set t = CreateTrigger()
        call BlzTriggerRegisterPlayerSyncEvent(t, Player(0), "number", false)
        call BlzTriggerRegisterPlayerSyncEvent(t, Player(1), "number", false)
        call TriggerAddAction(t, function Number)
        call TimerStart(CreateTimer(), 0.0, false, function Make)
        call TimerStart(CreateTimer(), 2.0, false, function Click)
        call TimerStart(CreateTimer(), 5.0, false, function After)
        call TimerStart(CreateTimer(), 9.0, false, function Write)
        set t = null
    endfunction

endlibrary
