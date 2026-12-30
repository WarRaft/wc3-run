// Reforged's natives and events of damage, a line each to
// Logs\wc3run-reforged-damage.txt at 14 s: run on ours and on UjAPI, the
// lines compared. At 2 s it saves itself: loaded, the triggers registered
// before hear the hits and the fight after, the same lines. At 18 s the game
// ends: its replay does it all once more (tests/maps/reforged.sh).
//
// A line of an event: its number, the unit hurt, its source, the damage, the
// attack's, the damage's and the weapon's type, whether it's an attack; then
// what the case does in it and what's read after that.
library DamageTests initializer Init requires HealTests

    globals
        private string array lines
        private integer count = 0
        private unit a = null
        private unit b = null
        private unit other = null
        // What's done, in which event, how many times.
        private integer inEvent = 0
        private integer what = 0
        private real value = 0.0
        private integer times = 0
        private integer inEvent2 = 0
        private real value2 = 0.0
        private integer fought = 0
        private trigger units = null
        // The pair whose event's action waits over the save (a wait goes by
        // the turns, not the game's time: its lines are said later).
        private unit waitingA = null
        private unit waitingB = null
        private string waited = ""
        private boolean skip = false

        private constant integer DAMAGE = 1
        private constant integer ATTACK = 2
        private constant integer KIND = 3
        private constant integer WEAPON = 4
        private constant integer NESTED = 5
        private constant integer SAME = 6
        private constant integer WAIT = 7
        private constant integer KILL = 8
        private constant integer KILL_OTHER = 9
        private constant integer NULLS = 10
        private constant integer REMOVE = 11
        private constant integer LIFE = 12
    endglobals

    private function Say takes string s, string v returns nothing
        set lines[count] = s + " [" + v + "]"
        set count = count + 1
    endfunction

    private function B takes boolean is returns string
        if is then
            return "yes"
        endif
        return "no"
    endfunction

    private function N takes unit u returns string
        if u == null then
            return "null"
        elseif u == a then
            return "a"
        elseif u == b then
            return "b"
        elseif u == other then
            return "other"
        endif
        return I2S(GetUnitTypeId(u))
    endfunction

    // What's read of the event.
    private function Read takes nothing returns string
        local string s = N(BlzGetEventDamageTarget()) + " by " + N(GetEventDamageSource()) + " " + R2S(GetEventDamage())
        return s + " a" + I2S(GetHandleId(BlzGetEventAttackType())) + " d" + I2S(GetHandleId(BlzGetEventDamageType())) + " w" + I2S(GetHandleId(BlzGetEventWeaponType())) + " attack " + B(BlzGetEventIsAttack())
    endfunction

    private function Id takes nothing returns integer
        return GetHandleId(GetTriggerEventId())
    endfunction

    private function Event takes nothing returns string
        return "e" + I2S(Id()) + " " + N(GetTriggerUnit()) + " p" + I2S(GetPlayerId(GetTriggerPlayer())) + " " + Read()
    endfunction

    private function Hit takes unit by, unit to, real amount, boolean attack, attacktype t, damagetype d returns boolean
        return UnitDamageTarget(by, to, amount, attack, false, t, d, WEAPON_TYPE_METAL_LIGHT_SLICE)
    endfunction

    private function Do takes nothing returns nothing
        if what == DAMAGE then
            call BlzSetEventDamage(value)
            call Say("  set", R2S(value) + ": " + Read())
        elseif what == ATTACK then
            call Say("  attack", B(BlzSetEventAttackType(ATTACK_TYPE_CHAOS)) + ": " + Read())
        elseif what == KIND then
            call Say("  type", B(BlzSetEventDamageType(DAMAGE_TYPE_UNIVERSAL)) + ": " + Read())
        elseif what == WEAPON then
            call Say("  weapon", B(BlzSetEventWeaponType(WEAPON_TYPE_WOOD_HEAVY_BASH)) + ": " + Read())
        elseif what == NESTED then
            call Say("  nested", B(Hit(b, a, 40.0, false, ATTACK_TYPE_SIEGE, DAMAGE_TYPE_FIRE)))
            call Say("  after it", Event())
        elseif what == SAME then
            call Say("  nested", B(Hit(a, b, 30.0, false, ATTACK_TYPE_PIERCE, DAMAGE_TYPE_COLD)))
            call Say("  after it", Event())
        elseif what == WAIT then
            call TriggerSleepAction(2.0)
            set waited = Event()
            call BlzSetEventDamage(5.0)
            set waited = waited + " set " + R2S(GetEventDamage())
            set skip = true
        elseif what == KILL then
            call KillUnit(b)
            call Say("  killed", Read())
        elseif what == KILL_OTHER then
            call KillUnit(other)
            call Say("  other killed", Read())
        elseif what == NULLS then
            call Say("  nulls", B(BlzSetEventAttackType(null)) + B(BlzSetEventDamageType(null)) + B(BlzSetEventWeaponType(null)) + ": " + Read())
            call Say("  out of range", B(BlzSetEventAttackType(ConvertAttackType(7))) + B(BlzSetEventDamageType(ConvertDamageType(33))) + B(BlzSetEventWeaponType(ConvertWeaponType(99))) + ": " + Read())
            call Say("  negative", B(BlzSetEventAttackType(ConvertAttackType(-1))) + B(BlzSetEventDamageType(ConvertDamageType(-1))) + B(BlzSetEventWeaponType(ConvertWeaponType(-1))) + ": " + Read())
        elseif what == REMOVE then
            call RemoveUnit(b)
            call Say("  removed", Read())
        elseif what == LIFE then
            call SetWidgetLife(b, value)
            call Say("  life set", R2S(GetWidgetLife(b)))
        endif
    endfunction

    private function Heard takes nothing returns nothing
        if fought > 0 then
            return
        endif
        call Say(" ", Event() + " life " + R2S(GetWidgetLife(GetTriggerUnit())))
        if Id() == inEvent and times > 0 then
            set times = times - 1
            call Do()
        elseif Id() == inEvent2 then
            call BlzSetEventDamage(value2)
            call Say("  set 2", R2S(value2) + ": " + Read())
        endif
    endfunction

    // A death within a damage's event: no damage's event itself.
    private function Died takes nothing returns nothing
        call Say("  died", "e" + I2S(Id()) + " " + N(GetTriggerUnit()) + " killer " + N(GetKillingUnit()) + " target " + N(BlzGetEventDamageTarget()) + " a" + I2S(GetHandleId(BlzGetEventAttackType())) + " attack " + B(BlzGetEventIsAttack()))
    endfunction

    private function Make takes integer p, integer id returns unit
        local unit u = CreateUnit(Player(p), id, 0.0, 0.0, 270.0)
        call PauseUnit(u, true)
        return u
    endfunction

    private function Hear takes unit u returns nothing
        call TriggerRegisterUnitEvent(units, u, EVENT_UNIT_DAMAGING)
        call TriggerRegisterUnitEvent(units, u, EVENT_UNIT_DAMAGED)
    endfunction

    private function Pair takes integer id returns nothing
        set a = Make(0, 'hfoo')
        set b = Make(1, id)
        call Hear(a)
        call Hear(b)
    endfunction

    private function Set takes integer e, integer w, real v returns nothing
        set inEvent = e
        set what = w
        set value = v
        set times = 1
    endfunction

    private function Clear takes nothing returns nothing
        call RemoveUnit(a)
        call RemoveUnit(b)
        set a = null
        set b = null
        set inEvent = 0
        set inEvent2 = 0
        set times = 0
    endfunction

    private function Case takes string name, real amount, boolean attack, attacktype t, damagetype d returns nothing
        local real was = GetWidgetLife(b)
        local boolean done
        call Say(name, R2S(amount))
        set done = Hit(a, b, amount, attack, t, d)
        call Say(" done", B(done) + " lost " + R2S(was - GetWidgetLife(b)))
        call Clear()
    endfunction

    private function Sword takes string name, real amount returns nothing
        call Case(name, amount, true, ATTACK_TYPE_MELEE, DAMAGE_TYPE_NORMAL)
    endfunction

    private function Plain takes nothing returns nothing
        call Pair('hfoo')
        call Sword("an attack's", 100.0)
        call Pair('hfoo')
        call Case("a spell's", 100.0, false, ATTACK_TYPE_NORMAL, DAMAGE_TYPE_MAGIC)
        call Pair('hfoo')
        call Case("universal", 100.0, false, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)
        call Pair('hfoo')
        call Case("unknown", 100.0, false, ATTACK_TYPE_HERO, DAMAGE_TYPE_UNKNOWN)
        call Pair('hfoo')
        call Sword("of nothing", 0.0)
        call Pair('hfoo')
        call Sword("negative", -20.0)
        call Pair('hfoo')
        call SetWidgetLife(b, 50.0)
        call Sword("negative, a spell's", -20.0)
        call Pair('hfoo')
        call Sword("tiny", 0.5)
        call Pair('hspt')
        call Case("magic immune", 100.0, false, ATTACK_TYPE_NORMAL, DAMAGE_TYPE_MAGIC)
        call Pair('hfoo')
        call SetUnitInvulnerable(b, true)
        call Sword("invulnerable", 100.0)
        call Pair('hfoo')
        call KillUnit(b)
        call Sword("dead", 100.0)
        call Pair('hfoo')
        call Sword("killing", 5000.0)
        call Pair('hfoo')
        call Say("by none", B(Hit(null, b, 10.0, true, ATTACK_TYPE_MELEE, DAMAGE_TYPE_NORMAL)) + B(Hit(a, null, 10.0, true, ATTACK_TYPE_MELEE, DAMAGE_TYPE_NORMAL)))
        call Clear()
        call Pair('hfoo')
        call Say("itself", B(Hit(b, b, 10.0, true, ATTACK_TYPE_MELEE, DAMAGE_TYPE_NORMAL)))
        call Clear()
    endfunction

    private function Changed takes nothing returns nothing
        call Pair('hfoo')
        call Set(314, DAMAGE, 50.0)
        call Sword("damaging: 50", 100.0)
        call Pair('hfoo')
        call Set(315, DAMAGE, 50.0)
        call Sword("damaging, the player's: 50", 100.0)
        call Pair('hfoo')
        call Set(52, DAMAGE, 10.0)
        call Sword("damaged: 10", 100.0)
        call Pair('hfoo')
        call Set(308, DAMAGE, 10.0)
        call Sword("damaged, the player's: 10", 100.0)
        call Pair('hfoo')
        call Set(314, DAMAGE, 50.0)
        set inEvent2 = 52
        set value2 = 5.0
        call Sword("both", 100.0)
        call Pair('hfoo')
        call Set(314, DAMAGE, 0.0)
        call Sword("damaging: 0", 100.0)
        call Pair('hfoo')
        call SetWidgetLife(b, 200.0)
        call Set(314, DAMAGE, -30.0)
        call Sword("damaging: -30", 100.0)
        call Pair('hfoo')
        call Set(52, DAMAGE, 0.0)
        call Sword("damaged: 0", 100.0)
        call Pair('hfoo')
        call SetWidgetLife(b, 200.0)
        call Set(52, DAMAGE, -30.0)
        call Sword("damaged: -30", 100.0)
        call Pair('hfoo')
        call Set(52, DAMAGE, 5000.0)
        call Sword("damaged: killing", 100.0)
        call Pair('hfoo')
        call Set(52, DAMAGE, 0.0)
        call Sword("damaged: 0 of a killing", 5000.0)
        call Pair('hfoo')
        call Set(314, DAMAGE, 50.0)
        call Sword("damaging: 50 of nothing", 0.0)
        call Pair('hfoo')
        call Set(52, DAMAGE, 50.0)
        call Sword("damaged: 50 of nothing", 0.0)
        call Pair('hfoo')
        call SetUnitInvulnerable(b, true)
        call Set(52, DAMAGE, 50.0)
        call Sword("damaged: 50, invulnerable", 100.0)
        call Pair('hfoo')
        call Set(314, ATTACK, 0.0)
        call Case("damaging: chaos", 100.0, true, ATTACK_TYPE_PIERCE, DAMAGE_TYPE_NORMAL)
        call Pair('hfoo')
        call Set(314, KIND, 0.0)
        call Case("damaging: universal", 100.0, true, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_NORMAL)
        call Pair('hspt')
        call Set(314, KIND, 0.0)
        call Case("damaging: universal, magic immune", 100.0, false, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_MAGIC)
        call Pair('hfoo')
        call Set(314, WEAPON, 0.0)
        call Sword("damaging: weapon", 100.0)
        call Pair('hfoo')
        call Set(52, ATTACK, 0.0)
        call Case("damaged: chaos", 100.0, true, ATTACK_TYPE_PIERCE, DAMAGE_TYPE_NORMAL)
        call Pair('hfoo')
        call Set(52, KIND, 0.0)
        call Sword("damaged: universal", 100.0)
        call Pair('hfoo')
        call Set(52, WEAPON, 0.0)
        call Sword("damaged: weapon", 100.0)
        call Pair('hfoo')
        call Set(314, NULLS, 0.0)
        call Sword("damaging: nulls", 100.0)
    endfunction

    private function Within takes nothing returns nothing
        call Pair('hfoo')
        call Set(314, NESTED, 0.0)
        call Sword("within damaging, the source hurt", 100.0)
        call Pair('hfoo')
        call Set(52, NESTED, 0.0)
        call Sword("within damaged, the source hurt", 100.0)
        call Pair('hfoo')
        call Set(314, SAME, 0.0)
        call Sword("within damaging, the same hurt", 100.0)
        call Pair('hfoo')
        call Set(308, SAME, 0.0)
        call Sword("within the player's damaged, the same hurt", 100.0)
        call Pair('hfoo')
        call Set(314, KILL, 0.0)
        call Sword("killed within damaging", 100.0)
        call Pair('hfoo')
        call Set(52, KILL, 0.0)
        call Sword("killed within damaged", 100.0)
        call Pair('hfoo')
        call Set(314, REMOVE, 0.0)
        call Sword("removed within damaging", 100.0)
        call Pair('hfoo')
        call Set(52, REMOVE, 0.0)
        call Sword("removed within damaged", 100.0)
        call Pair('hfoo')
        call Set(52, LIFE, 300.0)
        call Sword("life set within damaged", 100.0)
        call Pair('hfoo')
        set other = Make(1, 'hpea')
        call Set(314, KILL_OTHER, 0.0)
        call Sword("another killed within damaging", 100.0)
        call RemoveUnit(other)
        set other = null
    endfunction

    private function Handicaps takes nothing returns nothing
        local player none = null
        call Say("handicap", R2S(GetPlayerHandicapDamage(Player(0))) + " none's " + R2S(GetPlayerHandicapDamage(none)))
        call SetPlayerHandicapDamage(none, 2.0)
        call SetPlayerHandicapDamage(Player(0), 0.5)
        call Say("set", R2S(GetPlayerHandicapDamage(Player(0))) + " the other's " + R2S(GetPlayerHandicapDamage(Player(1))) + " of life " + R2S(GetPlayerHandicap(Player(0))) + " of experience " + R2S(GetPlayerHandicapXP(Player(0))))
        call Pair('hfoo')
        call Sword("half", 100.0)
        call Pair('hfoo')
        call Case("half, a spell's", 100.0, false, ATTACK_TYPE_NORMAL, DAMAGE_TYPE_MAGIC)
        call Pair('hfoo')
        call Set(314, DAMAGE, 60.0)
        call Sword("half, damaging: 60", 100.0)
        call SetPlayerHandicapDamage(Player(0), 1.0)
        call SetPlayerHandicapDamage(Player(1), 0.5)
        call Pair('hfoo')
        call Sword("half, the hurt one's", 100.0)
        call SetPlayerHandicapDamage(Player(1), 1.0)
        call SetPlayerHandicapDamage(Player(0), 0.0)
        call Pair('hfoo')
        call Sword("none", 100.0)
        call SetPlayerHandicapDamage(Player(0), -1.0)
        call Say("negative", R2S(GetPlayerHandicapDamage(Player(0))))
        call SetPlayerHandicapDamage(Player(0), 3.0)
        call Say("three", R2S(GetPlayerHandicapDamage(Player(0))))
        call Pair('hfoo')
        call Sword("three", 100.0)
        call SetPlayerHandicapDamage(Player(0), 1.0)
    endfunction

    private function Outside takes nothing returns nothing
        call Say("outside", I2S(GetHandleId(GetTriggerEventId())) + " " + Read())
        call BlzSetEventDamage(5.0)
        call Say("outside, set", B(BlzSetEventAttackType(ATTACK_TYPE_CHAOS)) + B(BlzSetEventDamageType(DAMAGE_TYPE_FIRE)) + B(BlzSetEventWeaponType(WEAPON_TYPE_WHOKNOWS)) + " " + Read())
    endfunction

    private function Registered takes nothing returns nothing
        local trigger none = null
        local trigger t = CreateTrigger()
        local unit nobody = null
        local player noone = null
        local unit u = Make(1, 'hfoo')
        call Say("registered", B(TriggerRegisterUnitEvent(t, u, EVENT_UNIT_DAMAGING) != null) + B(TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_UNIT_DAMAGING, null) != null) + B(TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_UNIT_DAMAGED, null) != null))
        call Say("of none", B(TriggerRegisterUnitEvent(none, u, EVENT_UNIT_DAMAGING) != null) + B(TriggerRegisterUnitEvent(t, nobody, EVENT_UNIT_DAMAGING) != null) + B(TriggerRegisterPlayerUnitEvent(t, noone, EVENT_PLAYER_UNIT_DAMAGING, null) != null))
        call RemoveUnit(u)
        call DestroyTrigger(t)
        set t = null
        set u = null
    endfunction

    // A filter of the player's events, a disabled and a destroyed trigger.
    private function OnlyPeasants takes nothing returns boolean
        return GetUnitTypeId(GetFilterUnit()) == 'hpea'
    endfunction

    private function FilteredHeard takes nothing returns nothing
        call Say("  filtered", Event())
    endfunction

    private function Filtered takes nothing returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_UNIT_DAMAGING, Condition(function OnlyPeasants))
        call TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_UNIT_DAMAGED, Condition(function OnlyPeasants))
        call TriggerAddAction(t, function FilteredHeard)
        call Pair('hfoo')
        call Sword("a filter: not it", 100.0)
        call Pair('hpea')
        call Sword("a filter: it", 100.0)
        call DisableTrigger(t)
        call Pair('hpea')
        call Sword("disabled", 100.0)
        call DestroyTrigger(t)
        call Pair('hpea')
        call Sword("destroyed", 100.0)
        set t = null
    endfunction

    private function Run takes nothing returns nothing
        call Outside()
        call Registered()
        call Plain()
        call Changed()
    endfunction

    private function Run2 takes nothing returns nothing
        call Within()
        call Handicaps()
        call Filtered()
        call Say("heal", HealTests_Lines())
    endfunction

    // Before the save: what's to be heard after it is registered, a thread
    // of an event waits over it.
    private function Before takes nothing returns nothing
        call SetPlayerHandicapDamage(Player(0), 0.75)
        call Pair('hfoo')
        call Set(52, WAIT, 0.0)
        call Say("waits", B(Hit(a, b, 100.0, true, ATTACK_TYPE_MELEE, DAMAGE_TYPE_NORMAL)))
        set waitingA = a
        set waitingB = b
    endfunction

    private function Save takes nothing returns nothing
        call Pair('hfoo')
        call Set(314, DAMAGE, 80.0)
        call SaveGame("reforged-damage.w3z")
    endfunction

    // The real fight's: attacks, a missile, a spell; the dice left out.
    private function Fought takes nothing returns nothing
        local string s
        if skip then
            set skip = false
            return
        endif
        if fought == 0 or fought > 40 then
            return
        endif
        set fought = fought + 1
        if Id() == 314 or Id() == 315 then
            set s = B(GetEventDamage() > 1.0)
            if Id() == 314 then
                call BlzSetEventDamage(7.0)
            endif
        else
            set s = R2S(GetEventDamage())
        endif
        call Say("fight", "e" + I2S(Id()) + " " + I2S(GetUnitTypeId(GetTriggerUnit())) + " by " + I2S(GetUnitTypeId(GetEventDamageSource())) + " " + s + " a" + I2S(GetHandleId(BlzGetEventAttackType())) + " d" + I2S(GetHandleId(BlzGetEventDamageType())) + " w" + I2S(GetHandleId(BlzGetEventWeaponType())) + " attack " + B(BlzGetEventIsAttack()))
    endfunction

    // One hits one: its first blows heard.
    private function Fight takes integer id, string order returns nothing
        local unit u = CreateUnit(Player(0), id, 0.0, 0.0, 0.0)
        set b = CreateUnit(Player(1), 'hpea', 120.0, 0.0, 180.0)
        if id == 'hmtm' then
            call SetUnitX(b, 500.0)
        endif
        call PauseUnit(b, true)
        call SetUnitState(b, UNIT_STATE_LIFE, 200.0)
        if order == "thunderbolt" then
            call SelectHeroSkill(u, 'AHtb')
        elseif order == "thunderclap" then
            call SelectHeroSkill(u, 'AHtc')
            call IssueImmediateOrder(u, order)
            set a = u
            return
        endif
        call IssueTargetOrder(u, order, b)
        set a = u
    endfunction

    private function FightOf takes integer id, string order returns nothing
        set fought = 0
        call RemoveUnit(a)
        call RemoveUnit(b)
        call Fight(id, order)
        call TriggerRegisterUnitEvent(units, b, EVENT_UNIT_DAMAGING)
        call TriggerRegisterUnitEvent(units, b, EVENT_UNIT_DAMAGED)
        call Say("fights", I2S(id) + " " + order)
        // Its first blow alone: what's heard after counts no more.
        set fought = 1
    endfunction

    private function Fight1 takes nothing returns nothing
        call Say("after the save", R2S(GetPlayerHandicapDamage(Player(0))))
        call Sword("the pair of before", 100.0)
        call SetPlayerHandicapDamage(Player(0), 1.0)
        call FightOf('hfoo', "attack")
    endfunction

    private function Fight2 takes nothing returns nothing
        call Say("waited", waited)
        call RemoveUnit(waitingA)
        call RemoveUnit(waitingB)
        call FightOf('hrif', "attack")
    endfunction

    private function Fight3 takes nothing returns nothing
        call FightOf('Hmkg', "thunderbolt")
    endfunction

    private function Fight4 takes nothing returns nothing
        call FightOf('Hmkg', "thunderclap")
    endfunction

    private function Fight5 takes nothing returns nothing
        call FightOf('hsor', "attack")
    endfunction

    private function Fight6 takes nothing returns nothing
        call FightOf('hmtm', "attack")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        set fought = 0
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= count
            call Preload(lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-damage.txt")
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
        local trigger t = CreateTrigger()
        set units = CreateTrigger()
        call TriggerAddAction(units, function Heard)
        call TriggerAddAction(units, function Fought)
        call TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_UNIT_DAMAGING, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_UNIT_DAMAGED, null)
        call TriggerAddAction(t, function Heard)
        call TriggerAddAction(t, function Fought)
        set t = CreateTrigger()
        call TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_UNIT_DEATH, null)
        call TriggerAddAction(t, function Died)
        set t = null
        call At(0.0, function Run)
        call At(0.5, function Run2)
        call At(1.8, function Before)
        call At(2.0, function Save)
        call At(2.6, function Fight1)
        call At(5.0, function Fight2)
        call At(6.5, function Fight3)
        call At(8.0, function Fight4)
        call At(9.5, function Fight5)
        call At(11.5, function Fight6)
        call At(14.0, function Write)
        call At(18.0, function End)
    endfunction

endlibrary
