// Two players' keys, mouse and synced data (../keys1, ../keys2): each game is
// told the same, in the same order; what the triggers do keeps both in step.
type mousebuttontype extends handle
type oskeytype extends handle
constant native ConvertMouseButtonType takes integer i returns mousebuttontype
constant native ConvertOsKeyType takes integer i returns oskeytype
native BlzGetTriggerPlayerKey takes nothing returns oskeytype
native BlzGetTriggerPlayerMetaKey takes nothing returns integer
native BlzGetTriggerPlayerMouseButton takes nothing returns mousebuttontype
native BlzGetTriggerPlayerMouseX takes nothing returns real
native BlzGetTriggerPlayerMouseY takes nothing returns real
native BlzGetTriggerSyncPrefix takes nothing returns string
native BlzGetTriggerSyncData takes nothing returns string
native BlzSendSyncData takes string prefix, string data returns boolean
globals
    constant playerevent EVENT_PLAYER_MOUSE_DOWN = ConvertPlayerEvent(305)
    constant playerevent EVENT_PLAYER_MOUSE_UP = ConvertPlayerEvent(306)
    constant playerevent EVENT_PLAYER_MOUSE_MOVE = ConvertPlayerEvent(307)
    constant playerevent EVENT_PLAYER_SYNC_DATA = ConvertPlayerEvent(309)
    constant playerevent EVENT_PLAYER_KEY = ConvertPlayerEvent(311)
endglobals

library ReforgedInputNet initializer Init

    globals
        private string array lines
        private integer count = 0
        private integer array chunks
        private integer array ordered
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
    endfunction

    // Of the game's state too: the turns' checksums would tell.
    private function By takes nothing returns string
        local player p = GetTriggerPlayer()
        call SetPlayerState(p, PLAYER_STATE_RESOURCE_GOLD, GetPlayerState(p, PLAYER_STATE_RESOURCE_GOLD) + 10)
        set p = null
        return " by " + I2S(GetPlayerId(GetTriggerPlayer())) + ", event " + I2S(GetHandleId(GetTriggerEventId()))
    endfunction

    private function Key takes nothing returns nothing
        call BlzSendSyncData("key", I2S(GetHandleId(BlzGetTriggerPlayerKey())) + " " + I2S(BlzGetTriggerPlayerMetaKey()) + " " + I2S(GetHandleId(GetTriggerEventId())))
    endfunction

    // The player's own: the place is sent, the deed done by all.
    private function Mouse takes nothing returns nothing
        call BlzSendSyncData("item", I2S(GetHandleId(BlzGetTriggerPlayerMouseButton())) + " " + R2S(BlzGetTriggerPlayerMouseX()) + " " + R2S(BlzGetTriggerPlayerMouseY()))
    endfunction

    private function Placed takes string s returns nothing
        local integer i = 2
        loop
            exitwhen SubString(s, i, i + 1) == " "
            set i = i + 1
        endloop
        call CreateItem('ratc', S2R(SubString(s, 2, i)), S2R(SubString(s, i + 1, StringLength(s))))
    endfunction

    private function Synced takes nothing returns nothing
        local integer p = GetPlayerId(GetTriggerPlayer())
        if BlzGetTriggerSyncPrefix() == "chunk" then
            if S2I(BlzGetTriggerSyncData()) == chunks[p] and StringLength(BlzGetTriggerSyncData()) > 200 then
                set ordered[p] = ordered[p] + 1
            endif
            set chunks[p] = chunks[p] + 1
        else
            if BlzGetTriggerSyncPrefix() == "item" then
                call Placed(BlzGetTriggerSyncData())
            endif
            call Say("synced " + BlzGetTriggerSyncPrefix() + "|" + BlzGetTriggerSyncData() + By())
        endif
    endfunction

    private function Send takes nothing returns nothing
        local integer i = 0
        local string s = "0123456789"
        set s = s + s + s + s + s
        set s = s + s + s + s
        // Each player's own.
        if GetLocalPlayer() == Player(0) then
            call BlzSendSyncData("mine", "перший")
        else
            call BlzSendSyncData("mine", "другий")
        endif
        loop
            exitwhen i == 100
            call BlzSendSyncData("chunk", I2S(i) + " " + s)
            set i = i + 1
        endloop
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Say("chunks " + I2S(chunks[0]) + " " + I2S(chunks[1]) + ", in order " + I2S(ordered[0]) + " " + I2S(ordered[1]))
        call Say("gold " + I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD)) + " " + I2S(GetPlayerState(Player(1), PLAYER_STATE_RESOURCE_GOLD)))
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i == count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-input-net-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    private function On takes integer p, playerevent id, code f returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterPlayerEvent(t, Player(p), id)
        call TriggerAddAction(t, f)
        set t = null
    endfunction

    private function Init takes nothing returns nothing
        local integer p = 0
        call FogEnable(false)
        call FogMaskEnable(false)
        loop
            exitwhen p == 2
            call On(p, EVENT_PLAYER_KEY, function Key)
            call On(p, EVENT_PLAYER_MOUSE_DOWN, function Mouse)
            call On(p, EVENT_PLAYER_MOUSE_UP, function Mouse)
            call On(p, EVENT_PLAYER_MOUSE_MOVE, function Mouse)
            call On(p, EVENT_PLAYER_SYNC_DATA, function Synced)
            set p = p + 1
        endloop
        call TimerStart(CreateTimer(), 1.0, false, function Send)
        call TimerStart(CreateTimer(), 12.0, false, function Write)
    endfunction

endlibrary
