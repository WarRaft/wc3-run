// What a map's triggers are told of by the player: keys, chat, Esc, a
// dialog, a variable. Checked by wc3-rs's Console, which runs them with no
// game (editor/src/made.test.rs: CODE_PLAYER_TREE). The texts named
// CodeTold* say what came of it. Taken by
// tests/maps/fdf-models.sh <game> <out> code-player, which presses them.

globals
    real udg_Told = 0
    real udg_Other = 0
endglobals

library CodePlayer initializer Start

    globals
        private framehandle array logs
        private string array said
        private integer count = 0
        private real y = 0.55
        private framehandle window = null
        private dialog menu = null
        private button yes = null
        private button no = null
    endglobals

    private function Told takes string name returns nothing
        set logs[count] = BlzCreateFrameByType("TEXT", "CodeTold" + name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[count], FRAMEPOINT_TOPLEFT, 0.05, y)
        set said[count] = ""
        set y = y - 0.02
        set count = count + 1
    endfunction

    private function Log takes integer i, string s returns nothing
        set said[i] = said[i] + " " + s
        call BlzFrameSetText(logs[i], said[i])
    endfunction

    private function Is takes boolean b returns string
        if b then
            return "1"
        endif
        return "0"
    endfunction

    // 0: a variable: when it's set, or when it comes to it?
    private function Equal takes nothing returns nothing
        call Log(0, "e")
    endfunction

    private function More takes nothing returns nothing
        call Log(0, "m" + I2S(R2I(udg_Told)))
        if udg_Told < 6 then
            set udg_Told = udg_Told + 1
            call Log(0, "in")
        endif
    endfunction

    private function NotEqual takes nothing returns nothing
        call Log(0, "n")
    endfunction

    private function Other takes nothing returns nothing
        call Log(0, "o")
        call TriggerSleepAction(0.1)
        call Log(0, "o2")
    endfunction

    private function Variables takes nothing returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterVariableEvent(t, "udg_Told", EQUAL, 1.0)
        call TriggerAddAction(t, function Equal)
        set t = CreateTrigger()
        call TriggerRegisterVariableEvent(t, "udg_Told", GREATER_THAN, 3.0)
        call TriggerAddAction(t, function More)
        set t = CreateTrigger()
        call TriggerRegisterVariableEvent(t, "udg_Told", NOT_EQUAL, 0.0)
        call TriggerAddAction(t, function NotEqual)
        set t = CreateTrigger()
        call TriggerRegisterVariableEvent(t, "udg_Other", EQUAL, 0.0)
        call TriggerRegisterVariableEvent(t, "udg_Other", LESS_THAN_OR_EQUAL, 0.0)
        call TriggerAddAction(t, function Other)
        call Log(0, "1")
        set udg_Told = 1
        call Log(0, "again")
        set udg_Told = 1
        call Log(0, "0")
        set udg_Told = 0
        call Log(0, "4")
        set udg_Told = 4
        call Log(0, "7")
        set udg_Told = 7
        call Log(0, "8")
        set udg_Told = 8
        call Log(0, "same")
        set udg_Told = 8
        call Log(0, "other")
        set udg_Other = 0
        call Log(0, "5")
        set udg_Other = 5
        call Log(0, "-1")
        set udg_Other = -1
        call Log(0, "end")
    endfunction

    // 1, 2: chat.
    private function Exact takes nothing returns nothing
        call Log(1, "x" + Is(GetTriggerPlayer() == Player(0)) + "[" + GetEventPlayerChatString() + "|" + GetEventPlayerChatStringMatched() + "]")
    endfunction

    private function Part takes nothing returns nothing
        call Log(2, "[" + GetEventPlayerChatString() + "|" + GetEventPlayerChatStringMatched() + "]")
        call TriggerSleepAction(0.1)
        call Log(2, "w[" + GetEventPlayerChatString() + "|" + GetEventPlayerChatStringMatched() + "]")
    endfunction

    private function Any takes nothing returns nothing
        call Log(3, "[" + GetEventPlayerChatString() + "|" + GetEventPlayerChatStringMatched() + "]")
    endfunction

    // 4: keys.
    private function Key takes nothing returns nothing
        local string s = "?"
        if GetTriggerEventId() == EVENT_PLAYER_ARROW_LEFT_DOWN then
            set s = "left"
        elseif GetTriggerEventId() == EVENT_PLAYER_ARROW_LEFT_UP then
            set s = "left^"
        elseif GetTriggerEventId() == EVENT_PLAYER_ARROW_UP_DOWN then
            set s = "up"
        elseif GetTriggerEventId() == EVENT_PLAYER_END_CINEMATIC then
            set s = "esc"
            call BlzFrameSetVisible(window, not BlzFrameIsVisible(window))
        endif
        call Log(4, s + Is(GetTriggerPlayer() == Player(0)))
        call TriggerSleepAction(0.1)
        call Log(4, "w" + Is(GetTriggerPlayer() == Player(0)) + Is(GetTriggerEventId() == EVENT_PLAYER_END_CINEMATIC))
    endfunction

    // 5: a dialog.
    private function Clicked takes nothing returns nothing
        call Log(5, "d" + Is(GetClickedButton() == yes) + Is(GetClickedButton() == no) + Is(GetClickedDialog() == menu) + Is(GetTriggerPlayer() == Player(0)))
        call TriggerSleepAction(0.1)
        call Log(5, "w" + Is(GetClickedButton() == yes) + Is(GetClickedDialog() == menu) + Is(GetClickedButton() == null))
    endfunction

    private function Yes takes nothing returns nothing
        call Log(5, "y" + Is(GetClickedButton() == yes) + Is(GetClickedDialog() == menu))
    endfunction

    private function Chat takes string s, boolean exact, code f returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterPlayerChatEvent(t, Player(0), s, exact)
        call TriggerAddAction(t, f)
    endfunction

    private function Show takes nothing returns nothing
        call DialogDisplay(Player(0), menu, true)
    endfunction

    private function Make takes nothing returns nothing
        local trigger t = CreateTrigger()
        local integer i = 0
        call Told("Variable")
        call Told("Exact")
        call Told("Part")
        call Told("Any")
        call Told("Keys")
        call Told("Dialog")
        set window = BlzCreateFrameByType("BACKDROP", "CodeWindow", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetTexture(window, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, true)
        call BlzFrameSetAbsPoint(window, FRAMEPOINT_TOPLEFT, 0.05, 0.4)
        call BlzFrameSetSize(window, 0.04, 0.04)
        call Variables()
        call Chat("-menu", true, function Exact)
        call Chat("-m", false, function Part)
        call Chat("", false, function Any)
        call TriggerRegisterPlayerEvent(t, Player(0), EVENT_PLAYER_ARROW_LEFT_DOWN)
        call TriggerRegisterPlayerEvent(t, Player(0), EVENT_PLAYER_ARROW_LEFT_UP)
        call TriggerRegisterPlayerEvent(t, Player(0), EVENT_PLAYER_ARROW_UP_DOWN)
        loop
            exitwhen i == bj_MAX_PLAYERS
            call TriggerRegisterPlayerEvent(t, Player(i), EVENT_PLAYER_END_CINEMATIC)
            set i = i + 1
        endloop
        call TriggerAddAction(t, function Key)
        set menu = DialogCreate()
        call DialogSetMessage(menu, "Ask")
        set yes = DialogAddButton(menu, "Yes", 'Y')
        set no = DialogAddButton(menu, "No", 'N')
        set t = CreateTrigger()
        call TriggerRegisterDialogEvent(t, menu)
        call TriggerAddAction(t, function Clicked)
        set t = CreateTrigger()
        call TriggerRegisterDialogButtonEvent(t, yes)
        call TriggerAddAction(t, function Yes)
        set t = CreateTrigger()
        call TriggerRegisterTimerEventSingle(t, 9.0)
        call TriggerAddAction(t, function Show)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
