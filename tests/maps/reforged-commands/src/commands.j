// Reforged's command events: what the triggers registered for the command
// card's buttons are given as a player presses them (../keys), a line each,
// to Logs\wc3run-reforged-commands.txt. At 1 s it saves itself: loaded, the
// same keys give the same lines.
library CommandTests initializer Init

    globals
        private string array lines
        private integer count = 0
        private unit array who
        private string array names
        private integer registered = 0
    endglobals

    private function Say takes string what, string value returns nothing
        set lines[count] = what + " [" + value + "]"
        set count = count + 1
    endfunction

    // Which trigger: its number, by the handles compared.
    private struct Row
        static trigger array of
    endstruct

    private function Name takes trigger t returns string
        local integer i = 0
        loop
            exitwhen i == registered
            if Row.of[i] == t then
                return names[i]
            endif
            set i = i + 1
        endloop
        return "?"
    endfunction

    private function Pressed takes nothing returns nothing
        call Say(Name(GetTriggeringTrigger()), "event " + I2S(GetHandleId(GetTriggerEventId())) + ", player " + I2S(GetPlayerId(GetTriggerPlayer())) + ", " + GetUnitName(GetTriggerUnit()) + ", order " + I2S(GetIssuedOrderId()) + ", " + GetUnitName(GetOrderedUnit()) + ", gold " + I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD) / 1000))
    endfunction

    private function New takes string name returns trigger
        set Row.of[registered] = CreateTrigger()
        set names[registered] = name
        call TriggerAddAction(Row.of[registered], function Pressed)
        set registered = registered + 1
        return Row.of[registered - 1]
    endfunction

    private function On takes string name, integer id, string order returns nothing
        local event e = TriggerRegisterCommandEvent(New(name), id, order)
        if e == null then
            call Say(name, "no event")
        endif
        set e = null
    endfunction

    private function Register takes nothing returns nothing
        call On("any stop", 0, "stop")
        call On("any move", 0, "move")
        call On("any hold", 0, "holdposition")
        call On("any smart", 0, "smart")
        call On("Amov move", 'Amov', "move")
        call On("Aatk stop", 'Aatk', "stop")
        call On("build a farm", 'AHbu', UnitId2String('hhou'))
        call On("build a barracks", 'AHbu', UnitId2String('hbar'))
        call On("any farm", 0, UnitId2String('hhou'))
        call On("orc's build a farm", 'AObu', UnitId2String('hhou'))
        call On("train a footman", 'Aque', UnitId2String('hfoo'))
        call On("train a knight", 'Aque', UnitId2String('hkni'))
        call On("thunder clap", 'AHtc', "thunderclap")
        call On("storm bolt", 'AHtb', "thunderbolt")
        call On("clap by another ability", 'AHtb', "thunderclap")
        call On("no such order", 0, "nosuchorder")
        call On("null order", 0, null)
        if TriggerRegisterUpgradeCommandEvent(New("melee upgrade"), 'Rhme') == null then
            call Say("melee upgrade", "no event")
        endif
        call TriggerRegisterUpgradeCommandEvent(New("another upgrade"), 'Rhar')
        // Turned off, a condition that fails: not run.
        call On("off", 0, "stop")
        call DisableTrigger(Row.of[registered - 1])
    endfunction

    private function Show takes unit u, string name returns nothing
        call Say("shown", name)
        call ClearSelection()
        call SelectUnit(u, true)
    endfunction

    private function Step takes nothing returns nothing
        local integer i = GetTriggerExecCount(GetTriggeringTrigger())
        if i == 1 then
            call Show(who[0], "peasant")
        elseif i == 2 then
            call Show(who[1], "footmen")
            call SelectUnit(who[2], true)
        elseif i == 3 then
            call Show(who[3], "barracks")
        elseif i == 4 then
            call Show(who[4], "blacksmith")
        elseif i == 5 then
            call Show(who[5], "hero")
        elseif i == 6 then
            call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD, 0)
            call Show(who[3], "barracks, no gold")
        endif
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("reforged-commands.w3z")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-commands.txt")
        call TriggerSleepAction(2.0)
        call EndGame(false)
    endfunction

    private function By takes playerevent key, code f returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterPlayerEvent(t, Player(0), key)
        call TriggerAddAction(t, f)
        set t = null
    endfunction

    private function Init takes nothing returns nothing
        local trigger t = CreateTrigger()
        call FogEnable(false)
        call FogMaskEnable(false)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD, 5000)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_LUMBER, 5000)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_FOOD_CAP, 50)
        set who[0] = CreateUnit(Player(0), 'hpea', -200.0, 0.0, 0.0)
        set who[1] = CreateUnit(Player(0), 'hfoo', -100.0, 0.0, 0.0)
        set who[2] = CreateUnit(Player(0), 'hfoo', 0.0, 0.0, 0.0)
        set who[3] = CreateUnit(Player(0), 'hbar', -512.0, -384.0, 270.0)
        set who[4] = CreateUnit(Player(0), 'hbla', 512.0, -384.0, 270.0)
        set who[5] = CreateUnit(Player(0), 'Hmkg', 200.0, 0.0, 0.0)
        call SetHeroLevel(who[5], 3, false)
        call SelectHeroSkill(who[5], 'AHtc')
        call SelectHeroSkill(who[5], 'AHtb')
        call SetUnitState(who[5], UNIT_STATE_MANA, 300.0)
        call SetCameraPosition(0.0, 0.0)
        call Register()
        call TriggerRegisterTimerEvent(t, 1.0, false)
        call TriggerAddAction(t, function Save)
        call By(EVENT_PLAYER_ARROW_RIGHT_DOWN, function Step)
        call By(EVENT_PLAYER_ARROW_UP_DOWN, function Write)
        set t = null
    endfunction

endlibrary
