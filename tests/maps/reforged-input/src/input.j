// Reforged's keys, mouse, synced data: what the triggers are given as a
// player presses, clicks, moves (../keys), a line each, the same in the
// replay. At 2.5 s the map saves itself: loaded, the same keys give the same
// lines, by the triggers registered before it. What's asked of the player's
// own (a key held now ...) isn't in a replay: own.j's, a file of its own.
library ReforgedInput initializer Init requires ReforgedLines, ReforgedOwn

    globals
        private trigger array of
        private string array names
        private integer registered = 0
        private integer moves = 0
        private real x = 0.0
        private real y = 0.0
        private string halves = ""
        private string array last
        private integer lasts = 0
        private integer chunks = 0
        private integer ordered = 0
        private dialog menu = null
    endglobals

    private function B takes boolean b returns string
        if b then
            return "yes"
        endif
        return "no"
    endfunction

    // What comes after a wait: written last, a wait's end being a turn sooner
    // or later among the others.
    private function SayLast takes string what, string value returns nothing
        set last[lasts] = what + " [" + value + "]"
        set lasts = lasts + 1
    endfunction

    private function Name takes trigger t returns string
        local integer i = 0
        loop
            exitwhen i == registered
            if of[i] == t then
                return names[i]
            endif
            set i = i + 1
        endloop
        return "?"
    endfunction

    // To the nearest 8: a camera loaded is a little off.
    private function Near takes real r returns string
        if r < 0.0 then
            return "-" + I2S(R2I((-r + 4.0) / 8.0) * 8)
        endif
        return I2S(R2I((r + 4.0) / 8.0) * 8)
    endfunction

    private function Who takes nothing returns string
        return "event " + I2S(GetHandleId(GetTriggerEventId())) + ", player " + I2S(GetPlayerId(GetTriggerPlayer()))
    endfunction

    private function Keyed takes nothing returns string
        return Who() + ", key " + I2S(GetHandleId(BlzGetTriggerPlayerKey())) + ", meta " + I2S(BlzGetTriggerPlayerMetaKey()) + ", down " + B(BlzGetTriggerPlayerIsKeyDown())
    endfunction

    private function Key takes nothing returns nothing
        call Say(Name(GetTriggeringTrigger()), Keyed())
        call ReforgedOwn_Key(BlzGetTriggerPlayerKey())
    endfunction

    private function KeyAndWait takes nothing returns nothing
        call TriggerSleepAction(0.3)
        call SayLast(Name(GetTriggeringTrigger()) + ", after a wait", Keyed())
    endfunction

    private function Moused takes nothing returns string
        local location l = BlzGetTriggerPlayerMousePosition()
        local string s = Who() + ", button " + I2S(GetHandleId(BlzGetTriggerPlayerMouseButton())) + ", at " + Near(BlzGetTriggerPlayerMouseX()) + " " + Near(BlzGetTriggerPlayerMouseY())
        if l == null then
            set s = s + ", no place"
        elseif GetLocationX(l) != BlzGetTriggerPlayerMouseX() or GetLocationY(l) != BlzGetTriggerPlayerMouseY() then
            set s = s + ", another place " + Near(GetLocationX(l)) + " " + Near(GetLocationY(l))
        endif
        call RemoveLocation(l)
        set l = null
        return s
    endfunction

    private function Mouse takes nothing returns nothing
        call Say(Name(GetTriggeringTrigger()), Moused())
        call ReforgedOwn_Mouse(BlzGetTriggerPlayerMouseButton())
    endfunction

    private function MouseAndWait takes nothing returns nothing
        call TriggerSleepAction(0.3)
        call SayLast(Name(GetTriggeringTrigger()) + ", after a wait", Moused())
    endfunction

    private function Move takes nothing returns nothing
        set moves = moves + 1
        set x = BlzGetTriggerPlayerMouseX()
        set y = BlzGetTriggerPlayerMouseY()
        if moves == 1 then
            call Say("the first move", Who())
        endif
    endfunction

    private function Moves takes nothing returns nothing
        call Say("moves", B(moves > 0) + ", the last at " + Near(x) + " " + Near(y))
        call ReforgedOwn_Moves(moves)
    endfunction

    private function Synced takes nothing returns string
        return Who() + ", prefix " + BlzGetTriggerSyncPrefix() + ", data " + BlzGetTriggerSyncData()
    endfunction

    // (Of any prefix: the chunks' and the long ones have triggers of theirs.)
    private function SyncAny takes nothing returns nothing
        if BlzGetTriggerSyncPrefix() != "chunk" and BlzGetTriggerSyncPrefix() != "long" and BlzGetTriggerSyncPrefix() != "half" then
            call Say(Name(GetTriggeringTrigger()), Synced())
        endif
    endfunction

    private function Sync takes nothing returns nothing
        call Say(Name(GetTriggeringTrigger()), Synced())
    endfunction

    private function SyncAndWait takes nothing returns nothing
        call TriggerSleepAction(3.0)
        call SayLast(Name(GetTriggeringTrigger()) + ", after a wait over the save", Synced())
    endfunction

    private function Chunk takes nothing returns nothing
        if S2I(BlzGetTriggerSyncData()) == chunks then
            set ordered = ordered + 1
        endif
        set chunks = chunks + 1
    endfunction

    private function Long takes nothing returns nothing
        call Say("long", "prefix " + I2S(StringLength(BlzGetTriggerSyncPrefix())) + ", data " + I2S(StringLength(BlzGetTriggerSyncData())) + ", its end " + SubString(BlzGetTriggerSyncData(), StringLength(BlzGetTriggerSyncData()) - 6, StringLength(BlzGetTriggerSyncData())))
    endfunction

    private function Half takes nothing returns nothing
        set halves = halves + BlzGetTriggerSyncData()
        if StringLength(halves) == 3 then
            call Say("halves", halves)
        endif
    endfunction

    private function New takes string name, code f returns trigger
        set of[registered] = CreateTrigger()
        set names[registered] = name
        call TriggerAddAction(of[registered], f)
        set registered = registered + 1
        return of[registered - 1]
    endfunction

    private function Registered takes string name, event e returns nothing
        if e == null then
            call Say(name, "no event")
        endif
    endfunction

    private function OnKey takes string name, integer key, integer meta, boolean down returns nothing
        call Registered(name, BlzTriggerRegisterPlayerKeyEvent(New(name, function Key), Player(0), ConvertOsKeyType(key), meta, down))
    endfunction

    private function On takes string name, playerevent id, code f returns nothing
        call Registered(name, TriggerRegisterPlayerEvent(New(name, f), Player(0), id))
    endfunction

    private function OnSync takes string name, string prefix, code f returns nothing
        call Registered(name, BlzTriggerRegisterPlayerSyncEvent(New(name, f), Player(0), prefix, false))
    endfunction

    private function Never takes nothing returns boolean
        return false
    endfunction

    private function Times takes string s, integer n returns string
        local string r = ""
        loop
            exitwhen n == 0
            set r = r + s
            set n = n - 1
        endloop
        return r
    endfunction

    private function Send takes nothing returns nothing
        local integer i = 0
        call Say("sent", B(BlzSendSyncData("one", "first")))
        call Say("sent, null", B(BlzSendSyncData(null, null)))
        call Say("sent, no prefix", B(BlzSendSyncData("", "without")))
        call Say("sent, no data", B(BlzSendSyncData("one", "")))
        call Say("sent, another", B(BlzSendSyncData("two", "Привіт, світе! \"quoted\" \\ | 日本")))
        call Say("sent, by a longer prefix", B(BlzSendSyncData("one more", "not one's")))
        call Say("sent, long", B(BlzSendSyncData("long", Times("0123456789", 24) + "abcdef")))
        call Say("sent, 255", B(BlzSendSyncData("long", Times("0123456789", 24) + "abcdefghijklmno")))
        call Say("sent, too long", B(BlzSendSyncData("long", Times("0123456789", 40))))
        // A character cut in two: whole again when joined.
        call BlzSendSyncData("half", SubString("aя", 0, 2))
        call BlzSendSyncData("half", SubString("aя", 2, 3))
        loop
            exitwhen i == 40
            call BlzSendSyncData("chunk", I2S(i) + " " + Times("0123456789", 20))
            set i = i + 1
        endloop
    endfunction

    private function Sent takes nothing returns nothing
        call Say("chunks", I2S(chunks) + ", in their order " + I2S(ordered))
    endfunction

    private function Outside takes nothing returns nothing
        call Say("no event: key", I2S(GetHandleId(BlzGetTriggerPlayerKey())) + ", meta " + I2S(BlzGetTriggerPlayerMetaKey()) + ", down " + B(BlzGetTriggerPlayerIsKeyDown()))
        call Say("no event: mouse", I2S(GetHandleId(BlzGetTriggerPlayerMouseButton())) + ", at " + R2S(BlzGetTriggerPlayerMouseX()) + " " + R2S(BlzGetTriggerPlayerMouseY()))
        call Say("no event: a place", B(BlzGetTriggerPlayerMousePosition() != null))
        call Say("no event: synced", BlzGetTriggerSyncPrefix() + "|" + BlzGetTriggerSyncData())
    endfunction

    private function Wrong takes nothing returns nothing
        local trigger t = CreateTrigger()
        call Say("no trigger", B(BlzTriggerRegisterPlayerKeyEvent(null, Player(0), OSKEY_A, 0, true) != null))
        call Say("no player", B(BlzTriggerRegisterPlayerKeyEvent(t, null, OSKEY_A, 0, true) != null))
        call Say("no key", B(BlzTriggerRegisterPlayerKeyEvent(t, Player(0), null, 0, true) != null))
        call Say("a key past them", B(BlzTriggerRegisterPlayerKeyEvent(t, Player(0), ConvertOsKeyType(999), 0, true) != null))
        call Say("no trigger to sync", B(BlzTriggerRegisterPlayerSyncEvent(null, Player(0), "one", false) != null))
        call Say("no player to sync", B(BlzTriggerRegisterPlayerSyncEvent(t, null, "one", false) != null))
        call Say("no player's event", B(TriggerRegisterPlayerEvent(t, null, EVENT_PLAYER_MOUSE_UP) != null))
        call DestroyTrigger(t)
        set t = null
    endfunction

    private function Register takes nothing returns nothing
        local trigger t
        call OnKey("W down", $57, 0, true)
        call OnKey("W up", $57, 0, false)
        call OnKey("Shift W down", $57, 1, true)
        call OnKey("Ctrl W down", $57, 2, true)
        call OnKey("Ctrl W up", $57, 2, false)
        call OnKey("Ctrl Shift W down", $57, 3, true)
        call OnKey("Alt W down", $57, 4, true)
        call OnKey("Shift down", $10, 0, true)
        call OnKey("Shift down, itself held", $10, 1, true)
        call OnKey("Shift up", $10, 0, false)
        call OnKey("Shift up, itself held", $10, 1, false)
        call OnKey("left Shift down", $A0, 0, true)
        call OnKey("left Shift down, itself held", $A0, 1, true)
        call OnKey("right Shift down, itself held", $A1, 1, true)
        call OnKey("E up", $45, 0, false)
        call OnKey("Escape down", $1B, 0, true)
        call OnKey("Enter down", $0D, 0, true)
        call OnKey("Space down", $20, 0, true)
        call OnKey("Right down", $27, 0, true)
        call OnKey("F2 down", $71, 0, true)
        call OnKey("num 5 down", $65, 0, true)
        call OnKey("turned off", $57, 0, true)
        call DisableTrigger(of[registered - 1])
        call OnKey("a condition that fails", $57, 0, true)
        call TriggerAddCondition(of[registered - 1], Condition(function Never))
        call OnKey("destroyed", $57, 0, true)
        call DestroyTrigger(of[registered - 1])
        set t = New("another player's", function Key)
        call BlzTriggerRegisterPlayerKeyEvent(t, Player(1), OSKEY_W, 0, true)
        set t = New("Q and wait", function KeyAndWait)
        call BlzTriggerRegisterPlayerKeyEvent(t, Player(0), OSKEY_Q, 0, true)
        call BlzTriggerRegisterPlayerKeyEvent(t, Player(0), OSKEY_Q, 0, false)
        call On("any key", EVENT_PLAYER_KEY, function Key)
        call On("any key down", EVENT_PLAYER_KEY_DOWN, function Key)
        call On("any key up", EVENT_PLAYER_KEY_UP, function Key)
        call On("mouse down", EVENT_PLAYER_MOUSE_DOWN, function Mouse)
        call On("mouse up", EVENT_PLAYER_MOUSE_UP, function Mouse)
        call On("mouse up and wait", EVENT_PLAYER_MOUSE_UP, function MouseAndWait)
        call On("mouse move", EVENT_PLAYER_MOUSE_MOVE, function Move)
        call OnSync("sync one", "one", function Sync)
        call OnSync("sync two", "two", function Sync)
        call OnSync("sync no prefix", "", function Sync)
        call OnSync("sync null", null, function Sync)
        call OnSync("sync late", "late", function SyncAndWait)
        call OnSync("chunk", "chunk", function Chunk)
        call OnSync("long", "long", function Long)
        call OnSync("half", "half", function Half)
        set t = New("sync of another player", function Sync)
        call BlzTriggerRegisterPlayerSyncEvent(t, Player(1), "one", false)
        call On("sync any", EVENT_PLAYER_SYNC_DATA, function SyncAny)
        set t = null
    endfunction

    private function Late takes nothing returns nothing
        call BlzSendSyncData("late", "kept over the save")
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("reforged-input.w3z")
    endfunction

    private function After takes nothing returns nothing
        call BlzSendSyncData("one", "after the save")
    endfunction

    // (Alone the game stops, till its button is clicked.)
    private function Menu takes nothing returns nothing
        call Say("a dialog", "shown")
        set menu = DialogCreate()
        call DialogSetMessage(menu, "A dialog")
        call DialogAddButton(menu, "Go on", $4F)
        call DialogDisplay(Player(0), menu, true)
    endfunction

    private function Off takes nothing returns nothing
        call Say("the user's control", "off")
        call EnableUserControl(false)
    endfunction

    private function On2 takes nothing returns nothing
        call Say("the user's control", "on")
        call EnableUserControl(true)
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call ReforgedOwn_Write()
        loop
            exitwhen i == lasts
            set ReforgedLines_lines[ReforgedLines_count] = last[i]
            set ReforgedLines_count = ReforgedLines_count + 1
            set i = i + 1
        endloop
        set i = 0
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-input.txt")
    endfunction

    private function End takes nothing returns nothing
        call EndGame(false)
    endfunction

    private function At takes real time, code f returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterTimerEvent(t, time, false)
        call TriggerAddAction(t, f)
        set t = null
    endfunction

    private function Init takes nothing returns nothing
        call FogEnable(false)
        call FogMaskEnable(false)
        call CreateUnit(Player(0), 'hfoo', 0.0, 0.0, 270.0)
        call SetCameraPosition(0.0, 0.0)
        call Wrong()
        call Outside()
        call Register()
        call At(0.1, function Send)
        call At(1.9, function Sent)
        call At(2.0, function Late)
        call At(2.5, function Save)
        call At(3.0, function After)
        call At(10.6, function Moves)
        call At(19.2, function Menu)
        call At(21.2, function Off)
        call At(22.8, function On2)
        call At(24.6, function Write)
        call At(26.6, function End)
    endfunction

endlibrary
