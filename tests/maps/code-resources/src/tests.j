// A player's gold, lumber and food as the code sets them, as the game
// shows them and tells them, for wc3-rs's Console (editor/src/
// console.test.rs: CODE_RESOURCES_TREES). Taken by tests/maps/steps.sh
// <game> <out> code-resources.

library CodeResources initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer lines = 0
        private integer at = 0
        private real y = 0.55
        private player me = null
        private integer array states
    endglobals

    private function Line takes string s returns nothing
        set lines = lines + 1
        set logs[lines] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[lines], FRAMEPOINT_TOPLEFT, 0.06, y)
        call BlzFrameSetScale(logs[lines], 0.7)
        set said[lines] = s
        call BlzFrameSetText(logs[lines], s)
        set y = y - 0.011
    endfunction

    private function Log takes string s returns nothing
        set said[lines] = said[lines] + " " + s
        call BlzFrameSetText(logs[lines], said[lines])
    endfunction

    private function All takes player p returns nothing
        local integer i = 0
        loop
            exitwhen i == 11
            call Log(I2S(GetPlayerState(p, ConvertPlayerState(states[i]))))
            set i = i + 1
        endloop
    endfunction

    private function Told takes nothing returns nothing
        call Log("(told " + I2S(GetPlayerId(GetTriggerPlayer())) + " " + I2S(GetHandleId(GetEventPlayerState())) + " " + I2S(GetPlayerState(GetTriggerPlayer(), GetEventPlayerState())) + ")")
    endfunction

    private function Set takes playerstate s, integer v returns nothing
        call Line("set " + I2S(GetHandleId(s)) + " to " + I2S(v) + ":")
        call SetPlayerState(me, s, v)
        call All(me)
    endfunction

    private function On takes playerstate s, limitop o, real v returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterPlayerStateEvent(t, me, s, o, v)
        call TriggerAddAction(t, function Told)
    endfunction

    private function Footmen takes integer n returns nothing
        loop
            exitwhen n == 0
            call CreateUnit(me, 'hfoo', -900 + GetRandomInt(0, 8) * 60, -900, 90)
            set n = n - 1
        endloop
    endfunction

    private function Pick takes nothing returns nothing
        set at = at + 1
        if at == 1 then
            call All(me)
        elseif at == 2 then
            call Set(PLAYER_STATE_RESOURCE_GOLD, 1234)
            call Set(PLAYER_STATE_RESOURCE_LUMBER, 567)
        elseif at == 3 then
            call Set(PLAYER_STATE_RESOURCE_GOLD, 1000)
            call Set(PLAYER_STATE_RESOURCE_GOLD, 1000)
            call Set(PLAYER_STATE_RESOURCE_GOLD, -50)
            call Set(PLAYER_STATE_RESOURCE_GOLD, 2000000)
            call Set(PLAYER_STATE_RESOURCE_LUMBER, 999999)
        elseif at == 4 then
            call Line("by BJ:")
            call AdjustPlayerStateBJ(-900000, me, PLAYER_STATE_RESOURCE_GOLD)
            call All(me)
            call AdjustPlayerStateBJ(250, me, PLAYER_STATE_RESOURCE_LUMBER)
            call All(me)
            call SetPlayerStateBJ(me, PLAYER_STATE_RESOURCE_LUMBER, 12)
            call All(me)
        elseif at == 5 then
            call Set(PLAYER_STATE_RESOURCE_FOOD_CAP, 50)
            call Set(PLAYER_STATE_FOOD_CAP_CEILING, 40)
        elseif at == 6 then
            call Set(PLAYER_STATE_FOOD_CAP_CEILING, 150)
            call Set(PLAYER_STATE_RESOURCE_FOOD_USED, 7)
        elseif at == 7 then
            call Line("footmen:")
            call Footmen(14)
            call All(me)
        elseif at == 8 then
            call Line("more:")
            call Footmen(20)
            call All(me)
        elseif at == 9 then
            call Line("a hall:")
            call CreateUnit(me, 'htow', -900, 700, 270)
            call All(me)
            call Line("a farm:")
            call CreateUnit(me, 'hhou', 900, 700, 270)
            call All(me)
            call Line("theirs:")
            call SetPlayerState(Player(1), PLAYER_STATE_RESOURCE_GOLD, 77)
            call All(Player(1))
        else
            call BlzFrameSetText(step, "end")
            return
        endif
        call BlzFrameSetText(step, "resources-" + I2S(at))
        call TimerStart(CreateTimer(), 3, false, function Pick)
    endfunction

    private function Make takes nothing returns nothing
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        set me = Player(0)
        // Gold, lumber, hero tokens, food's cap, used, the cap's ceiling,
        // bounty, allied victory, placed, observer, gathered.
        set states[0] = 1
        set states[1] = 2
        set states[2] = 3
        set states[3] = 4
        set states[4] = 5
        set states[5] = 6
        set states[6] = 7
        set states[7] = 8
        set states[8] = 15
        set states[9] = 16
        set states[10] = 11
        call Line("at first:")
        call On(PLAYER_STATE_RESOURCE_GOLD, GREATER_THAN_OR_EQUAL, 1000)
        call On(PLAYER_STATE_RESOURCE_LUMBER, LESS_THAN, 100)
        call On(PLAYER_STATE_RESOURCE_FOOD_USED, GREATER_THAN, 30)
        call SelectUnit(gg_unit_hfoo_0002, true)
        call Pick()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
