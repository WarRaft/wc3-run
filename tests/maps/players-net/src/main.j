// Two players' natives (../keys1, ../keys2): both games are told the same.
// The second's chat is shown to the first till 9 s, then no more (seen by the
// first's pictures); what the first gives by the allies' menu is doubled.
type tradestate extends handle
native GetHostPlayer takes nothing returns player
native GetPlayerAPM takes player whichPlayer returns real
native SetPlayerMutedForPlayer takes player whichPlayer, player toPlayer, boolean isMute returns nothing
native IsPlayerMutedForPlayer takes player whichPlayer, player toPlayer returns boolean
native TradePlayerResources takes player fromPlayer, player toPlayer, integer gold, integer lumber returns nothing
native GetTradeSource takes nothing returns player
native GetTradeTarget takes nothing returns player
native GetTradeGold takes nothing returns integer
native SetTradeGold takes integer amount returns nothing
native GetTradeLumber takes nothing returns integer

library PlayersNet initializer Init

    globals
        private string array lines
        private integer count = 0
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
    endfunction

    private function Yes takes boolean b returns string
        if b then
            return "1"
        endif
        return "0"
    endfunction

    private function Has takes nothing returns string
        return I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD)) + "/" + I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_LUMBER)) + " " + I2S(GetPlayerState(Player(1), PLAYER_STATE_RESOURCE_GOLD)) + "/" + I2S(GetPlayerState(Player(1), PLAYER_STATE_RESOURCE_LUMBER))
    endfunction

    private function Chat takes nothing returns nothing
        call Say("chat of " + I2S(GetPlayerId(GetTriggerPlayer())) + ": " + GetEventPlayerChatString())
    endfunction

    private function Trade takes nothing returns nothing
        call Say("trade of " + I2S(GetPlayerId(GetTradeSource())) + " to " + I2S(GetPlayerId(GetTradeTarget())) + ": " + I2S(GetTradeGold()) + "/" + I2S(GetTradeLumber()) + ", has " + Has())
        call SetTradeGold(GetTradeGold() * 2)
    endfunction

    private function Mute takes nothing returns nothing
        call SetPlayerMutedForPlayer(Player(1), Player(0), true)
        call Say("muted " + Yes(IsPlayerMutedForPlayer(Player(1), Player(0))) + Yes(IsPlayerMutedForPlayer(Player(0), Player(1))))
    endfunction

    private function Give takes nothing returns nothing
        call TradePlayerResources(Player(1), Player(0), 30, 40)
        call Say("given " + Has())
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Say("has " + Has())
        call Say("apm " + R2S(GetPlayerAPM(Player(0))) + " " + R2S(GetPlayerAPM(Player(1))))
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i == count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-players-net-" + I2S(GetPlayerId(GetLocalPlayer())) + ".txt")
    endfunction

    private function Init takes nothing returns nothing
        local trigger t = CreateTrigger()
        local trigger u = CreateTrigger()
        local integer p = 0
        call FogEnable(false)
        call FogMaskEnable(false)
        loop
            exitwhen p == 2
            call TriggerRegisterPlayerChatEvent(t, Player(p), "", false)
            call TriggerRegisterPlayerEvent(u, Player(p), ConvertPlayerEvent(350))
            call SetPlayerState(Player(p), PLAYER_STATE_RESOURCE_GOLD, 1000)
            call SetPlayerState(Player(p), PLAYER_STATE_RESOURCE_LUMBER, 1000)
            call SetPlayerAlliance(Player(p), Player(1 - p), ALLIANCE_PASSIVE, true)
            set p = p + 1
        endloop
        call TriggerAddAction(t, function Chat)
        call TriggerAddAction(u, function Trade)
        call Say("host " + I2S(GetPlayerId(GetHostPlayer())))
        call TimerStart(CreateTimer(), 9.0, false, function Mute)
        call TimerStart(CreateTimer(), 20.0, false, function Give)
        call TimerStart(CreateTimer(), 24.0, false, function Write)
    endfunction

endlibrary
