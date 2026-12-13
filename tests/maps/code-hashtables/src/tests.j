// What a map's hashtables keep, and give back of what they don't: checked
// by wc3-rs's Console, which runs them with no game
// (editor/src/made.test.rs: CODE_HASHTABLES_TREE). The texts named
// CodeTold* say what came of it. Taken by
// tests/maps/fdf-models.sh <game> <out> code-hashtables.
library CodeHashtables initializer Start

    globals
        private hashtable table = InitHashtable()
        private string said = ""
        private real y = 0.55
        private framehandle clicked = null
        private key FIRST
        private key SECOND
    endglobals

    private struct Bar
        framehandle frame
        real width = 0.02
    endstruct

    private function Say takes string s returns nothing
        set said = said + " " + s
    endfunction

    private function Is takes string name, boolean b returns nothing
        if b then
            call Say(name + "1")
        else
            call Say(name + "0")
        endif
    endfunction

    private function Told takes string name returns framehandle
        local framehandle f = BlzCreateFrameByType("TEXT", "CodeTold" + name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05, y)
        call BlzFrameSetText(f, said)
        set y = y - 0.02
        set said = ""
        return f
    endfunction

    private function Has takes integer p, integer c returns nothing
        call Is("i", HaveSavedInteger(table, p, c))
        call Is("r", HaveSavedReal(table, p, c))
        call Is("b", HaveSavedBoolean(table, p, c))
        call Is("s", HaveSavedString(table, p, c))
        call Is("h", HaveSavedHandle(table, p, c))
    endfunction

    // One place keeps one of each type.
    private function Types takes nothing returns nothing
        call SaveInteger(table, 1, 1, 5)
        call Has(1, 1)
        call Say(R2S(LoadReal(table, 1, 1)))
        call Is("b", LoadBoolean(table, 1, 1))
        call Is("null", LoadStr(table, 1, 1) == null)
        call Is("empty", LoadStr(table, 1, 1) == "")
        call SaveReal(table, 1, 1, 2.5)
        call SaveBoolean(table, 1, 1, true)
        call SaveStr(table, 1, 1, "text")
        call SaveTimerHandle(table, 1, 1, CreateTimer())
        call Has(1, 1)
        call Say(I2S(LoadInteger(table, 1, 1)) + R2S(LoadReal(table, 1, 1)) + LoadStr(table, 1, 1))
        call RemoveSavedReal(table, 1, 1)
        call Has(1, 1)
        call SaveReal(table, 1, 2, 3)
        call Say(R2S(LoadReal(table, 1, 2)) + I2S(LoadInteger(table, 1, 2)))
        call Told("Types")
    endfunction

    // What's nothing: kept?
    private function Nothing takes nothing returns nothing
        local timer t = CreateTimer()
        call Is("str", SaveStr(table, 2, 1, null))
        call Is("empty", SaveStr(table, 2, 2, ""))
        call Is("", HaveSavedString(table, 2, 1))
        call Is("", HaveSavedString(table, 2, 2))
        call Is("null", LoadStr(table, 2, 2) == null)
        call Is("null", LoadStr(table, 2, 1) == null)
        call Is("timer", SaveTimerHandle(table, 2, 1, t))
        call Is("", HaveSavedHandle(table, 2, 1))
        call Is("null", SaveTimerHandle(table, 2, 1, null))
        call Is("", HaveSavedHandle(table, 2, 1))
        call Is("is", LoadTimerHandle(table, 2, 1) == t)
        call Is("none", LoadTimerHandle(table, 2, 1) == null)
        call Is("new", SaveTimerHandle(table, 2, 3, null))
        call Is("", HaveSavedHandle(table, 2, 3))
        call Told("Nothing")
    endfunction

    // Asked as another type's.
    private function Others takes nothing returns nothing
        local timer t = CreateTimer()
        local trigger g = CreateTrigger()
        call SaveTimerHandle(table, 3, 1, t)
        call SaveTriggerHandle(table, 3, 2, g)
        call SaveAgentHandle(table, 3, 3, t)
        call SavePlayerHandle(table, 3, 4, Player(1))
        call SaveHashtableHandle(table, 3, 5, table)
        call Is("timer", LoadTimerHandle(table, 3, 1) == t)
        call Is("trigger", LoadTriggerHandle(table, 3, 2) == g)
        call Is("agent", LoadTimerHandle(table, 3, 3) == t)
        call Is("player", LoadPlayerHandle(table, 3, 4) == Player(1))
        call Is("table", LoadHashtableHandle(table, 3, 5) == table)
        call Is("other", LoadTriggerHandle(table, 3, 1) == null)
        call Is("other", LoadTimerHandle(table, 3, 2) == null)
        call Is("same", GetHandleId(LoadTriggerHandle(table, 3, 1)) == GetHandleId(t))
        call DestroyTimer(t)
        call Is("gone", LoadTimerHandle(table, 3, 1) == null)
        call Is("", HaveSavedHandle(table, 3, 1))
        call DestroyTrigger(g)
        call Is("gone", LoadTriggerHandle(table, 3, 2) == null)
        call Told("Others")
    endfunction

    private function Flushed takes nothing returns nothing
        local hashtable other = InitHashtable()
        call SaveInteger(other, 1, 1, 1)
        call SaveInteger(other, 1, 2, 2)
        call SaveStr(other, 1, 1, "a")
        call SaveInteger(other, 2, 1, 3)
        call RemoveSavedInteger(other, 1, 2)
        call Say(I2S(LoadInteger(other, 1, 1)) + I2S(LoadInteger(other, 1, 2)) + I2S(LoadInteger(other, 2, 1)))
        call FlushChildHashtable(other, 1)
        call Say(I2S(LoadInteger(other, 1, 1)) + I2S(LoadInteger(other, 2, 1)))
        call Is("s", HaveSavedString(other, 1, 1))
        call SaveInteger(other, 1, 1, 4)
        call Say(I2S(LoadInteger(other, 1, 1)))
        call FlushParentHashtable(other)
        call Say(I2S(LoadInteger(other, 2, 1)))
        call SaveInteger(other, 2, 1, 7)
        call Say(I2S(LoadInteger(other, 2, 1)))
        set other = null
        call SaveInteger(other, 2, 1, 7)
        call Say(I2S(LoadInteger(other, 2, 1)))
        call Is("", HaveSavedInteger(other, 2, 1))
        call Is("str", SaveStr(other, 2, 1, "a"))
        call Told("Flushed")
    endfunction

    private function Hashes takes nothing returns nothing
        call Say(I2S(StringHash("abc")) + " " + I2S(StringHash("ABC")) + " " + I2S(StringHash("a/b")) + " " + I2S(StringHash("a\\b")))
        call Say(I2S(StringHash("")) + " " + I2S(StringHash(null)) + " " + I2S(StringHash("a longer one, of words")))
        call SaveInteger(table, StringHash("Bar"), StringHash("width"), 12)
        call Say(I2S(LoadInteger(table, StringHash("bar"), StringHash("WIDTH"))))
        call Told("Hashes")
    endfunction

    private function Ids takes nothing returns nothing
        local framehandle f = Told("Ids")
        local trigger g = CreateTrigger()
        call Say(I2S(GetHandleId(null)))
        call Is("frame", GetHandleId(f) == GetHandleId(BlzGetFrameByName("CodeToldIds", 0)))
        call Is("two", GetHandleId(f) == GetHandleId(clicked))
        call Is("trigger", GetHandleId(g) == GetHandleId(g))
        call Is("other", GetHandleId(g) == GetHandleId(f))
        call Is("zero", GetHandleId(f) == 0)
        call Say(I2S(GetHandleId(FRAMEPOINT_CENTER)) + "," + I2S(GetHandleId(FRAMEEVENT_CONTROL_CLICK)) + "," + I2S(GetHandleId(TEXT_JUSTIFY_CENTER)) + "," + I2S(GetHandleId(ORIGIN_FRAME_PORTRAIT)))
        call Is("keys", FIRST == SECOND)
        call SaveInteger(table, FIRST, 0, 1)
        call SaveInteger(table, SECOND, 0, 2)
        call Say(I2S(LoadInteger(table, FIRST, 0)))
        call BlzFrameSetText(f, said)
        set said = ""
    endfunction

    // The usual: what a button is, by its handle.
    private function Clicked takes nothing returns nothing
        local framehandle f = BlzGetTriggerFrame()
        local Bar b = LoadInteger(table, GetHandleId(f), StringHash("bar"))
        local integer n = LoadInteger(table, GetHandleId(f), 0) + 1
        call SaveInteger(table, GetHandleId(f), 0, n)
        set b.width = b.width + 0.03
        call BlzFrameSetSize(b.frame, b.width, 0.02)
        call Say(LoadStr(table, GetHandleId(f), 1) + I2S(n))
        call BlzFrameSetText(clicked, said)
        set f = null
    endfunction

    private function Grow takes nothing returns nothing
        local timer t = GetExpiredTimer()
        local Bar b = LoadInteger(table, GetHandleId(t), 0)
        local integer left = LoadInteger(table, GetHandleId(t), 1) - 1
        call SaveInteger(table, GetHandleId(t), 1, left)
        set b.width = b.width + 0.01
        call BlzFrameSetSize(b.frame, b.width, 0.02)
        if left == 0 then
            call FlushChildHashtable(table, GetHandleId(t))
            call DestroyTimer(t)
        endif
        set t = null
    endfunction

    private function Button takes string name, integer i, trigger g returns nothing
        local framehandle f = BlzCreateFrameByType("GLUETEXTBUTTON", "CodeButton" + name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "ScriptDialogButton", 0)
        local Bar b = Bar.create()
        local timer t = CreateTimer()
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.05 + 0.15 * i, 0.3)
        call BlzFrameSetSize(f, 0.14, 0.035)
        call BlzFrameSetText(f, name)
        set b.frame = BlzCreateFrameByType("BACKDROP", "CodeBar" + name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetTexture(b.frame, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, true)
        call BlzFrameSetPoint(b.frame, FRAMEPOINT_TOPLEFT, f, FRAMEPOINT_BOTTOMLEFT, 0, -0.005)
        call BlzFrameSetSize(b.frame, b.width, 0.02)
        call SaveInteger(table, GetHandleId(f), StringHash("bar"), b)
        call SaveStr(table, GetHandleId(f), 1, name)
        call BlzTriggerRegisterFrameEvent(g, f, FRAMEEVENT_CONTROL_CLICK)
        call SaveInteger(table, GetHandleId(t), 0, b)
        call SaveInteger(table, GetHandleId(t), 1, i + 1)
        call TimerStart(t, 0.2, true, function Grow)
        call SaveTriggerHandle(table, i, 100, g)
        set f = null
        set t = null
    endfunction

    private function Press takes nothing returns nothing
        call BlzFrameClick(BlzGetFrameByName("CodeButtonOne", 0))
        call BlzFrameClick(BlzGetFrameByName("CodeButtonTwo", 0))
        call BlzFrameClick(BlzGetFrameByName("CodeButtonTwo", 0))
    endfunction

    private function Many takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i == 300 or InitHashtable() == null
            set i = i + 1
        endloop
        call Say(I2S(i))
        call Told("Many")
    endfunction

    private function Make takes nothing returns nothing
        local trigger g = CreateTrigger()
        set clicked = Told("Clicked")
        call Types()
        call Nothing()
        call Others()
        call Flushed()
        call Hashes()
        call Ids()
        call TriggerAddAction(g, function Clicked)
        call Button("One", 0, g)
        call Button("Two", 1, g)
        call TimerStart(CreateTimer(), 0.5, false, function Press)
        call Many()
        set g = null
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
