// What Reforged's natives give, a line each, to Logs\wc3run-reforged.txt
// at 3 s: run on ours and on UjAPI, the lines compared. At 2 s it saves
// itself: loaded, it writes the same lines, what's asked again after the
// save among them. At 15 s the game ends: its replay does it all once more
// (tests/maps/reforged.sh).
library ReforgedTests initializer Init

    globals
        private string array lines
        private integer count = 0
        private group kept
        private boolean asleep = false
        private integer array long
    endglobals

    private function Say takes string what, string value returns nothing
        set lines[count] = what + " [" + value + "]"
        set count = count + 1
    endfunction

    private function SayI takes string what, integer value returns nothing
        call Say(what, I2S(value))
    endfunction

    private function Numbers takes nothing returns nothing
        call SayI("and", BlzBitAnd(13, 6))
        call SayI("and of negatives", BlzBitAnd(-2, -8))
        call SayI("or", BlzBitOr(8, 3))
        call SayI("or of a negative", BlzBitOr(-16, 5))
        call SayI("xor", BlzBitXor(15, -1))
        call SayI("round 0.5", MathRound(0.5))
        // (The literal is 0.5 to the game's lexer; the number itself, 0.)
        call SayI("round 0.49999997", MathRound(0.49999997))
        call SayI("round just under 0.5", MathRound(I2R(16777215) / 33554432.0))
        call SayI("0.49999997 * 2^25", R2I(0.49999997 * 33554432.0))
        call SayI("0.1 * 2^27", R2I(0.1 * 134217728.0))
        call SayI("3.14159 * 2^22", R2I(3.14159 * 4194304.0))
        call SayI("0.03 * 2^29", R2I(0.03 * 536870912.0))
        call SayI("522.35 * 2^14", R2I(522.35 * 16384.0))
        call SayI("round 1.5", MathRound(1.5))
        call SayI("round 2.5", MathRound(2.5))
        call SayI("round -0.5", MathRound(-0.5))
        call SayI("round -1.5", MathRound(-1.5))
        call SayI("round -2.4", MathRound(-2.4))
        call SayI("round 8388609", MathRound(8388609.0))
        call SayI("players", GetBJMaxPlayers())
        call SayI("slots", GetBJMaxPlayerSlots())
        call SayI("victim", GetBJPlayerNeutralVictim())
        call SayI("extra", GetBJPlayerNeutralExtra())
        call SayI("passive", GetPlayerNeutralPassive())
        call SayI("aggressive", GetPlayerNeutralAggressive())
    endfunction

    // (A type's number: the game's UnitId2String gives nothing after a load.)
    private function Types takes group g returns string
        local integer i = 0
        local string s = ""
        loop
            exitwhen i >= BlzGroupGetSize(g)
            set s = s + I2S(GetUnitTypeId(BlzGroupUnitAt(g, i))) + " "
            set i = i + 1
        endloop
        return s
    endfunction

    private function Constants takes nothing returns nothing
        call SayI("key A", GetHandleId(OSKEY_A))
        call SayI("a field", GetHandleId(ABILITY_RLF_COOLDOWN))
        call SayI("a unit's", GetHandleId(UNIT_IF_LEVEL))
        call SayI("the left button", GetHandleId(MOUSE_BUTTON_TYPE_LEFT))
        call SayI("a type of armour", GetHandleId(ConvertArmorType(3)))
        call Say("the same", I2S(IntegerTertiaryOp(ConvertArmorType(3) == ARMOR_TYPE_WOOD, 1, 0)))
        call SayI("arrays", JASS_MAX_ARRAY_SIZE)
        set long[8191] = 1
        set long[8192] = 2
        set long[32767] = 3
        set long[32768] = 4
    endfunction

    private function Make takes integer id returns unit
        return CreateUnit(Player(0), id, 0.0, 0.0, 270.0)
    endfunction

    private function Groups takes nothing returns nothing
        local group a = CreateGroup()
        local group b = CreateGroup()
        local group none = null
        local unit foot = Make('hfoo')
        local unit rifle = Make('hrif')
        local unit hero = Make('Hpal')
        local unit peasant = Make('hpea')
        call SayI("empty", BlzGroupGetSize(a))
        call SayI("null size", BlzGroupGetSize(none))
        call Say("null at", I2S(GetHandleId(BlzGroupUnitAt(none, 0))))
        call GroupAddUnit(a, foot)
        call GroupAddUnit(a, rifle)
        call GroupAddUnit(a, hero)
        call GroupAddUnit(b, foot)
        call GroupAddUnit(b, peasant)
        call SayI("a", BlzGroupGetSize(a))
        call Say("a's", Types(a))
        call SayI("at -1", GetHandleId(BlzGroupUnitAt(a, -1)))
        call SayI("at 3", GetHandleId(BlzGroupUnitAt(a, 3)))
        call Say("the same unit", I2S(IntegerTertiaryOp(BlzGroupUnitAt(a, 0) == FirstOfGroup(a), 1, 0)))
        call SayI("add a, b", BlzGroupAddGroupFast(a, b))
        call Say("a's", Types(a))
        call Say("b's", Types(b))
        call SayI("add again", BlzGroupAddGroupFast(a, b))
        call SayI("add itself", BlzGroupAddGroupFast(a, a))
        call SayI("add null", BlzGroupAddGroupFast(a, none))
        call SayI("add to null", BlzGroupAddGroupFast(none, a))
        call GroupClear(b)
        call GroupAddUnit(b, foot)
        call SayI("remove a, b", BlzGroupRemoveGroupFast(a, b))
        call Say("a's", Types(a))
        call Say("b's", Types(b))
        call SayI("remove again", BlzGroupRemoveGroupFast(a, b))
        call GroupClear(a)
        call GroupAddUnit(a, foot)
        call GroupAddUnit(a, rifle)
        call RemoveUnit(foot)
        call KillUnit(rifle)
        call Say("one removed, one dead", I2S(BlzGroupGetSize(a)) + " " + Types(a))
        set asleep = true
        call TriggerSleepAction(0.5)
        set asleep = false
        call Say("later", I2S(BlzGroupGetSize(a)) + " " + Types(a))
        call SayI("remove itself", BlzGroupRemoveGroupFast(a, a))
        call SayI("left", BlzGroupGetSize(a))
    endfunction

    // Asked before the save's game is written and after it's loaded.
    private function Again takes string when returns nothing
        call Say(when, I2S(BlzGroupGetSize(kept)) + " " + Types(kept) + I2S(GetUnitTypeId(FirstOfGroup(kept))))
    endfunction

    private function Run takes nothing returns nothing
        call Numbers()
        call Constants()
        call Groups()
    endfunction

    private function Save takes nothing returns nothing
        set kept = CreateGroup()
        call GroupAddUnit(kept, Make('hfoo'))
        call GroupAddUnit(kept, Make('Hpal'))
        call Again("before the save")
        call SaveGame("reforged.w3z")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Say("asleep still", I2S(IntegerTertiaryOp(asleep, 1, 0)))
        call Again("after the save")
        call Say("long", I2S(long[8191]) + " " + I2S(long[8192]) + " " + I2S(long[32767]) + " " + I2S(long[32768]))
        call SayI("add after the save", BlzGroupAddGroupFast(kept, CreateGroup()))
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged.txt")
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
        call At(0.0, function Run)
        call At(2.0, function Save)
        call At(3.0, function Write)
        call At(15.0, function End)
    endfunction

endlibrary
