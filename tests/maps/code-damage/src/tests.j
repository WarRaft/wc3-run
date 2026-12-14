// Damage done by the code: how much of it by the attack's and the armor's
// type, what's told and when, deaths of it, their experience and bounty.
// For wc3-rs's Console (editor/src/console.test.rs: CODE_DAMAGE_TREES).
// Taken by tests/maps/steps.sh <game> <out> code-damage. A line a case.

library CodeDamage initializer Start

    globals
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer lines = 0
        private real y = 0.55
        private integer at = 0
        private unit a = null
        private unit b = null
        private unit array u
        private boolean quiet = false
        private integer again = 0
        private attacktype array attacks
        private damagetype array damages
        private integer array types
        private integer n = 0
    endglobals

    private function Line takes string s returns nothing
        set lines = lines + 1
        set logs[lines] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(logs[lines], FRAMEPOINT_TOPLEFT, 0.06, y)
        call BlzFrameSetScale(logs[lines], 0.5)
        call BlzFrameSetEnable(logs[lines], false)
        set said[lines] = s + ":"
        call BlzFrameSetText(logs[lines], said[lines])
        set y = y - 0.007
    endfunction

    private function Log takes string s returns nothing
        set said[lines] = said[lines] + " " + s
        call BlzFrameSetText(logs[lines], said[lines])
    endfunction

    private function Yes takes boolean is returns string
        if is then
            return "yes"
        endif
        return "no"
    endfunction

    private function R takes real r returns string
        return R2SW(r, 0, 3)
    endfunction

    private function Name takes unit w returns string
        local integer i = 0
        if w == null then
            return "null"
        elseif w == a then
            return "a"
        elseif w == b then
            return "b"
        endif
        loop
            exitwhen i == 12
            if u[i] == w then
                return "u" + I2S(i)
            endif
            set i = i + 1
        endloop
        return "?"
    endfunction

    private function Hit takes unit by, unit to, real amount, attacktype t, damagetype d returns boolean
        return UnitDamageTarget(by, to, amount, true, false, t, d, WEAPON_TYPE_WHOKNOWS)
    endfunction

    private function Told takes nothing returns nothing
        local integer id = GetHandleId(GetTriggerEventId())
        if quiet then
            return
        endif
        call Log("(e" + I2S(id) + " " + Name(GetTriggerUnit()) + " " + R(GetWidgetLife(GetTriggerUnit())) + " by " + Name(GetEventDamageSource()) + " " + R(GetEventDamage()) + " killer " + Name(GetKillingUnit()) + " dying " + Name(GetDyingUnit()) + " attacker " + Name(GetAttacker()) + " p" + I2S(GetPlayerId(GetTriggerPlayer())) + ")")
        if again == 1 and id == 52 then
            set again = 0
            call Log("[")
            call Hit(b, a, 7, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)
            call Log("]")
        elseif again == 2 and id == 52 then
            set again = 0
            call SetWidgetLife(GetTriggerUnit(), 400)
        elseif again == 3 and id == 52 then
            set again = 0
            call Log("[")
            call KillUnit(GetTriggerUnit())
            call Log("]")
        elseif again == 4 and id == 52 then
            set again = 0
            call RemoveUnit(GetTriggerUnit())
        elseif again == 5 and id == 52 then
            set again = 0
            call TriggerSleepAction(0)
            call Log("after " + R(GetEventDamage()) + " by " + Name(GetEventDamageSource()) + " " + R(GetWidgetLife(GetTriggerUnit())))
        endif
    endfunction

    private function Hear takes unit w returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterUnitEvent(t, w, EVENT_UNIT_DAMAGED)
        call TriggerRegisterUnitEvent(t, w, EVENT_UNIT_DEATH)
        call TriggerRegisterUnitEvent(t, w, EVENT_UNIT_ATTACKED)
        call TriggerAddAction(t, function Told)
    endfunction

    private function Leveled takes nothing returns nothing
        call Log("(e" + I2S(GetHandleId(GetTriggerEventId())) + " " + Name(GetTriggerUnit()) + " level " + I2S(GetHeroLevel(GetTriggerUnit())) + " xp " + I2S(GetHeroXP(GetTriggerUnit())) + " points " + I2S(GetHeroSkillPoints(GetTriggerUnit())) + " leveling " + Name(GetLevelingUnit()) + " learning " + Name(GetLearningUnit()) + " skill " + I2S(GetLearnedSkill()) + "," + I2S(GetLearnedSkillLevel()) + " p" + I2S(GetPlayerId(GetTriggerPlayer())) + ")")
    endfunction

    private function Level takes unit w returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterUnitEvent(t, w, EVENT_UNIT_HERO_LEVEL)
        call TriggerRegisterUnitEvent(t, w, EVENT_UNIT_HERO_SKILL)
        call TriggerAddAction(t, function Leveled)
    endfunction

    private function Add takes player p, integer id, real x, real yy returns unit
        local unit w = CreateUnit(p, id, x, yy, 270)
        call PauseUnit(w, true)
        return w
    endfunction

    private function Pair takes string s, integer id returns nothing
        call Line(s)
        call RemoveUnit(a)
        call RemoveUnit(b)
        set a = Add(Player(0), 'hfoo', -900, 0)
        set b = Add(Player(1), id, 0, 0)
        call Hear(a)
        call Hear(b)
    endfunction

    // 100 of it: how much is done.
    private function Takes takes unit w, real amount, attacktype t, damagetype d returns string
        local real was
        call SetWidgetLife(w, 100000)
        set was = GetWidgetLife(w)
        call Hit(a, w, amount, t, d)
        return R(was - GetWidgetLife(w))
    endfunction

    private function Table takes nothing returns nothing
        local integer i = 0
        local integer k
        set quiet = true
        loop
            exitwhen i == n
            call Pair(GetObjectName(types[i]), types[i])
            set k = 0
            loop
                exitwhen k == 7
                call Log(Takes(b, 10, attacks[k], DAMAGE_TYPE_NORMAL) + "/" + Takes(b, 10, attacks[k], DAMAGE_TYPE_MAGIC) + "/" + Takes(b, 10, attacks[k], DAMAGE_TYPE_UNIVERSAL) + "/" + Takes(b, 10, attacks[k], DAMAGE_TYPE_ENHANCED))
                set k = k + 1
            endloop
            set i = i + 1
        endloop
        set quiet = false
    endfunction

    private function Heroes takes string s returns nothing
        local integer i = 0
        call Log(s)
        loop
            exitwhen i == 12
            if u[i] != null then
                call Log("u" + I2S(i) + "=" + I2S(GetHeroXP(u[i])))
            endif
            set i = i + 1
        endloop
    endfunction

    private function Clear takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i == 12
            call RemoveUnit(u[i])
            set u[i] = null
            set i = i + 1
        endloop
        call RemoveUnit(a)
        call RemoveUnit(b)
        set a = null
        set b = null
    endfunction

    private function Gold takes nothing returns string
        local string s = ""
        local integer p = 0
        loop
            exitwhen p == 3
            set s = s + " " + I2S(GetPlayerState(Player(p), PLAYER_STATE_RESOURCE_GOLD)) + "," + I2S(GetPlayerState(Player(p), PLAYER_STATE_RESOURCE_LUMBER)) + "," + I2S(GetPlayerState(Player(p), PLAYER_STATE_GOLD_GATHERED))
            set p = p + 1
        endloop
        return s
    endfunction

    // One killed by another: whose experience.
    private function Kill takes string s, player p, integer id, integer by, real x returns nothing
        call RemoveUnit(b)
        set b = Add(p, id, x, 0)
        call Hit(u[by], b, 100000, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)
        call Heroes(s)
    endfunction

    private function Next takes nothing returns nothing
        local integer i
        local real wait = 0.5
        set at = at + 1
        if at == 1 then
            set attacks[0] = ATTACK_TYPE_NORMAL
            set attacks[1] = ATTACK_TYPE_MELEE
            set attacks[2] = ATTACK_TYPE_PIERCE
            set attacks[3] = ATTACK_TYPE_SIEGE
            set attacks[4] = ATTACK_TYPE_MAGIC
            set attacks[5] = ATTACK_TYPE_CHAOS
            set attacks[6] = ATTACK_TYPE_HERO
            set types[0] = 'hgry'
            set types[1] = 'hrif'
            set types[2] = 'hfoo'
            set types[3] = 'hhou'
            set types[4] = 'hsor'
            set types[5] = 'Hpal'
            set types[6] = 'Ntin'
            set types[7] = 'uabo'
            set types[8] = 'Edem'
            set types[9] = 'hspt'
            set types[10] = 'nzom'
            set types[11] = 'ndmu'
            set n = 12
            call Table()
        elseif at == 2 then
            // Every kind of damage, of two ways to attack.
            call Pair("kinds", 'hfoo')
            set quiet = true
            set i = 0
            loop
                exitwhen i == 27
                call Log(I2S(i) + "=" + Takes(b, 10, ATTACK_TYPE_PIERCE, ConvertDamageType(i)) + "," + Takes(b, 10, ATTACK_TYPE_NORMAL, ConvertDamageType(i)))
                set i = i + 1
            endloop
            call Pair("kinds, immune", 'hspt')
            set i = 0
            loop
                exitwhen i == 27
                call Log(I2S(i) + "=" + Takes(b, 10, ATTACK_TYPE_PIERCE, ConvertDamageType(i)) + "," + Takes(b, 10, ATTACK_TYPE_NORMAL, ConvertDamageType(i)))
                set i = i + 1
            endloop
            set quiet = false
        elseif at == 3 then
            call Pair("told", 'hfoo')
            call Log("[")
            call Log("] " + Yes(Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)) + " " + R(GetWidgetLife(b)))
            call Pair("told, armor", 'hfoo')
            call Log("] " + Yes(Hit(a, b, 50, ATTACK_TYPE_PIERCE, DAMAGE_TYPE_NORMAL)) + " " + R(GetWidgetLife(b)))
            call Pair("none", 'hfoo')
            call Log(Yes(Hit(a, b, 0, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)) + " " + R(GetWidgetLife(b)))
            call Pair("less", 'hfoo')
            call SetWidgetLife(b, 200)
            call Log(Yes(Hit(a, b, -50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)) + " " + R(GetWidgetLife(b)))
            call Pair("dies", 'hfoo')
            call Log(Yes(Hit(a, b, 500, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)) + " " + R(GetWidgetLife(b)))
            call Log("dead: " + Yes(Hit(a, b, 500, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)))
            call Pair("itself", 'hfoo')
            call Log(Yes(Hit(b, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)) + " " + R(GetWidgetLife(b)))
            call Pair("its own", 'hfoo')
            call SetUnitOwner(b, Player(0), false)
            call Log(Yes(Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)) + " " + R(GetWidgetLife(b)))
            call Pair("no one's", 'hfoo')
            call Log(Yes(Hit(null, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)) + " " + R(GetWidgetLife(b)))
            call Pair("to none", 'hfoo')
            call Log(Yes(Hit(a, null, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)))
            call Pair("invulnerable", 'hfoo')
            call SetUnitInvulnerable(b, true)
            call Log(Yes(Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)) + " " + R(GetWidgetLife(b)))
            call SetUnitInvulnerable(b, false)
            call Log(Yes(Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)) + " " + R(GetWidgetLife(b)))
            call Pair("by a dead one", 'hfoo')
            call KillUnit(a)
            call Log(Yes(Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)) + " " + R(GetWidgetLife(b)))
            call Pair("not an attack", 'hfoo')
            call Log(Yes(UnitDamageTarget(a, b, 50, false, false, ATTACK_TYPE_MELEE, DAMAGE_TYPE_NORMAL, null)) + " " + R(GetWidgetLife(b)))
            call Pair("null types", 'hfoo')
            call Log(Yes(UnitDamageTarget(a, b, 50, false, false, null, null, null)) + " " + R(GetWidgetLife(b)))
        elseif at == 4 then
            call Pair("again within", 'hfoo')
            set again = 1
            call Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)
            call Log(R(GetWidgetLife(a)) + " " + R(GetWidgetLife(b)))
            call Pair("life set within", 'hfoo')
            set again = 2
            call SetWidgetLife(b, 30)
            call Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)
            call Log(R(GetWidgetLife(b)))
            call Pair("killed within", 'hfoo')
            set again = 3
            call Log(Yes(Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)))
            call Pair("removed within", 'hfoo')
            set again = 4
            call Log(Yes(Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)))
            call Pair("after a wait", 'hfoo')
            set again = 5
            call Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)
            call Log(R(GetWidgetLife(b)))
        elseif at == 5 then
            // Near death.
            call Pair("left 0.5", 'hfoo')
            call SetWidgetLife(b, 50.5)
            call Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)
            call Log(R(GetWidgetLife(b)))
            call Pair("left 0.4", 'hfoo')
            call SetWidgetLife(b, 50.4)
            call Hit(a, b, 50, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)
            call Log(R(GetWidgetLife(b)))
            // All in a circle.
            call Pair("a circle", 'hfoo')
            set u[0] = Add(Player(0), 'hfoo', -100, 0)
            set u[1] = Add(Player(1), 'hfoo', 100, 0)
            set u[2] = Add(Player(2), 'Hpal', 180, 0)
            set u[3] = Add(Player(1), 'hfoo', 260, 0)
            set i = 0
            loop
                exitwhen i == 4
                call Hear(u[i])
                set i = i + 1
            endloop
            call Log(Yes(UnitDamagePoint(a, 0, 200, 0, 0, 40, true, false, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL, WEAPON_TYPE_WHOKNOWS)) + " at once")
        elseif at == 6 then
            call Log("then")
            call Pair("a circle, later", 'hfoo')
            call Log(Yes(UnitDamagePoint(a, 0.3, 200, 0, 0, 40, true, false, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL, WEAPON_TYPE_WHOKNOWS)) + " at once")
            set wait = 1
        elseif at == 7 then
            call Log("then")
            call Clear()
            // Armor, more and less of it.
            call Line("heroes' armor")
            set quiet = true
            set a = Add(Player(0), 'hfoo', -900, 0)
            set i = 1
            loop
                exitwhen i > 100
                set b = Add(Player(1), 'Hpal', 0, 0)
                call SetHeroAgi(b, i, true)
                call Log(I2S(i) + "=" + Takes(b, 10, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_NORMAL))
                call RemoveUnit(b)
                if i < 10 then
                    set i = i + 1
                else
                    set i = i + 30
                endif
            endloop
            call Line("items' armor")
            set b = Add(Player(1), 'Hpal', 0, 0)
            call UnitAddItemById(b, 'rde1')
            call Log(Takes(b, 10, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_NORMAL))
            call UnitAddItemById(b, 'rde2')
            call Log(Takes(b, 10, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_NORMAL))
            call UnitAddItemById(b, 'rag1')
            call Log(Takes(b, 10, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_NORMAL))
            call Line("upgraded armor")
            set i = 0
            loop
                exitwhen i == 4
                call SetPlayerTechResearched(Player(1), 'Rhar', i)
                call RemoveUnit(b)
                set b = Add(Player(1), 'hfoo', 0, 0)
                call Log(Takes(b, 10, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_NORMAL))
                set i = i + 1
            endloop
            set quiet = false
        elseif at == 8 then
            call Clear()
            // Experience.
            set quiet = true
            call SetPlayerAlliance(Player(0), Player(2), ALLIANCE_PASSIVE, true)
            call SetPlayerAlliance(Player(2), Player(0), ALLIANCE_PASSIVE, true)
            call Line("experience")
            set u[0] = Add(Player(0), 'Hpal', 0, 300)
            call Kill("level 2:", Player(1), 'hfoo', 0, 0)
            call Kill("level 1:", Player(1), 'hpea', 0, 0)
            call Kill("level 4:", Player(1), 'hkni', 0, 0)
            call Kill("far:", Player(1), 'hfoo', 0, 1300)
            call Kill("hero:", Player(1), 'Hamg', 0, 0)
            call Kill("building:", Player(1), 'hhou', 0, 0)
            call Kill("tower:", Player(1), 'hgtw', 0, 0)
            call Kill("creep:", Player(12), 'ngnw', 0, 0)
            call Kill("creep 2:", Player(12), 'nogr', 0, 0)
            call Kill("critter:", Player(15), 'nshe', 0, 0)
            call Kill("its own:", Player(0), 'hfoo', 0, 0)
            call Kill("ally's:", Player(2), 'hfoo', 0, 0)
            call Line("shared")
            set u[1] = Add(Player(0), 'Hamg', 200, 300)
            call Kill("two:", Player(1), 'hfoo', 0, 0)
            set u[2] = Add(Player(0), 'Hmkg', 5000, 300)
            call Kill("one far:", Player(1), 'hfoo', 0, 0)
            set u[3] = Add(Player(2), 'Hmkg', 400, 300)
            call Kill("ally's near:", Player(1), 'hfoo', 0, 0)
            set u[4] = Add(Player(0), 'hfoo', 0, 600)
            call Kill("by a footman:", Player(1), 'hfoo', 4, 0)
            call SetUnitX(u[0], 4000)
            call SetUnitX(u[1], 4000)
            call SetUnitX(u[2], 4000)
            call SetUnitX(u[3], 8000)
            call Kill("none near:", Player(1), 'hfoo', 4, 0)
            call Clear()
        elseif at == 9 then
            call Line("killed by the code")
            set u[0] = Add(Player(0), 'Hpal', 0, 300)
            set b = Add(Player(1), 'hfoo', 0, 0)
            call KillUnit(b)
            call Heroes("")
            call Line("dead or paused")
            set u[1] = Add(Player(0), 'Hamg', 0, 300)
            call KillUnit(u[1])
            call Kill("one dead:", Player(1), 'hfoo', 0, 0)
            call RemoveUnit(u[1])
            set u[1] = null
            call Line("rate")
            call SetPlayerHandicapXP(Player(0), 0.5)
            call Kill("half:", Player(1), 'hfoo', 0, 0)
            call SetPlayerHandicapXP(Player(0), 1)
            call SuspendHeroXP(u[0], true)
            call Kill("suspended:", Player(1), 'hfoo', 0, 0)
            set u[1] = Add(Player(0), 'Hamg', 0, 300)
            call Kill("with one suspended:", Player(1), 'hfoo', 0, 0)
            call SuspendHeroXP(u[0], false)
            call Line("told of")
            set quiet = false
            call Hear(u[0])
            call AddHeroXP(u[0], 190 - GetHeroXP(u[0]), false)
            call Log(I2S(GetHeroLevel(u[0])))
            call Kill("", Player(1), 'hkni', 0, 0)
            call Log(I2S(GetHeroLevel(u[0])) + " " + I2S(GetHeroSkillPoints(u[0])))
            set quiet = true
            call Line("set to a level")
            set b = Add(Player(1), 'Hamg', 0, 0)
            set i = 0
            loop
                exitwhen i == 8
                call SetHeroLevel(b, 3 - IMinBJ(i, 4), false)
                call Log(I2S(GetHeroLevel(b)) + "," + I2S(GetHeroXP(b)) + "," + I2S(GetHeroSkillPoints(b)))
                set i = i + 1
            endloop
            call SetHeroLevel(b, 10, false)
            call SetHeroLevel(b, 10, false)
            call Log(I2S(GetHeroLevel(b)) + "," + I2S(GetHeroXP(b)))
        elseif at < 20 then
            // One of each level, what it has of a creep and a hero; a
            // hero of that level killed.
            call Clear()
            call Line("level " + I2S(at - 9))
            set quiet = true
            set u[0] = Add(Player(0), 'Hpal', 0, 300)
            if at > 10 then
                call SetHeroLevel(u[0], at - 9, false)
            endif
            call Heroes("at first")
            call Kill("creep", Player(12), 'ngnw', 0, 0)
            call Kill("footman", Player(1), 'hfoo', 0, 0)
            call Kill("hero", Player(1), 'Hamg', 0, 0)
            set b = Add(Player(1), 'Hamg', 0, 0)
            if at > 10 then
                call SetHeroLevel(b, at - 9, false)
            endif
            call Hit(u[0], b, 100000, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)
            call Heroes("its like")
            set wait = 0.1
        elseif at == 20 then
            call Clear()
            call Line("with one of 10")
            set u[0] = Add(Player(0), 'Hpal', 0, 300)
            set u[1] = Add(Player(0), 'Hamg', 0, 300)
            call SetHeroLevel(u[1], 10, false)
            call Kill("", Player(1), 'hfoo', 0, 0)
            call Kill("", Player(12), 'ngnw', 0, 0)
            call Line("ally's")
            call SetPlayerAlliance(Player(0), Player(2), ALLIANCE_SHARED_XP, true)
            set u[2] = Add(Player(2), 'Hmkg', 0, 300)
            call Kill("shared to", Player(1), 'hfoo', 0, 0)
            call SetPlayerAlliance(Player(0), Player(2), ALLIANCE_SHARED_XP, false)
            call SetPlayerAlliance(Player(2), Player(0), ALLIANCE_SHARED_XP, true)
            call Kill("shared by", Player(1), 'hfoo', 0, 0)
            call SetPlayerAlliance(Player(0), Player(2), ALLIANCE_SHARED_XP, true)
            call Kill("both", Player(1), 'hfoo', 0, 0)
            call SetPlayerAlliance(Player(0), Player(2), ALLIANCE_SHARED_XP, false)
            call SetPlayerAlliance(Player(2), Player(0), ALLIANCE_SHARED_XP, false)
            call Line("summoned")
            call Kill("", Player(1), 'hwat', 0, 0)
            set b = Add(Player(1), 'hfoo', 0, 0)
            call UnitAddType(b, UNIT_TYPE_SUMMONED)
            call Hit(u[0], b, 100000, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)
            call Heroes("made so")
            call Line("edge of the range")
            set i = 1190
            loop
                exitwhen i > 1290
                call SetUnitX(u[0], 0)
                call SetUnitY(u[0], i)
                call Kill(I2S(i), Player(1), 'hpea', 3, 0)
                set i = i + 10
            endloop
            set wait = 0.1
        elseif at == 21 then
            call Clear()
            call Line("edge, one near")
            set u[0] = Add(Player(0), 'Hpal', 0, 300)
            set u[1] = Add(Player(0), 'Hamg', 0, 300)
            set u[2] = Add(Player(0), 'hfoo', 0, 300)
            set i = 1190
            loop
                exitwhen i > 1250
                call SetUnitX(u[0], 0)
                call SetUnitY(u[0], i)
                call Kill(I2S(i), Player(1), 'hpea', 2, 0)
                set i = i + 10
            endloop
        elseif at == 22 then
            call Clear()
            call Line("bounty")
            set i = 0
            loop
                exitwhen i == 3
                call SetPlayerState(Player(i), PLAYER_STATE_RESOURCE_GOLD, 100)
                call SetPlayerState(Player(i), PLAYER_STATE_RESOURCE_LUMBER, 100)
                set i = i + 1
            endloop
            set quiet = true
            set u[0] = Add(Player(0), 'hfoo', 0, 300)
            call Kill("creep" + Gold(), Player(12), 'ngnw', 0, 0)
            call Log(Gold())
            call Kill("player's", Player(1), 'hfoo', 0, 0)
            call Log(Gold())
            call Log(I2S(GetPlayerState(Player(1), PLAYER_STATE_GIVES_BOUNTY)) + " " + I2S(GetPlayerState(Player(12), PLAYER_STATE_GIVES_BOUNTY)))
            call SetPlayerState(Player(1), PLAYER_STATE_GIVES_BOUNTY, 1)
            call Kill("gives it", Player(1), 'hfoo', 0, 0)
            call Log(Gold())
            set b = Add(Player(12), 'ngnw', 0, 0)
            call KillUnit(b)
            call Log("killed by the code" + Gold())
            call Kill("critter", Player(15), 'nshe', 0, 0)
            call Log(Gold())
            set quiet = false
        elseif at == 23 then
            call Clear()
            call Line("a level told")
            set u[0] = Add(Player(0), 'Hpal', 0, 300)
            set u[1] = Add(Player(0), 'Hamg', 0, 300)
            call Level(u[0])
            call Level(u[1])
            call Log("[")
            call AddHeroXP(u[0], 600, true)
            call Log("] set [")
            call SetHeroLevel(u[1], 3, true)
            call Log("] the same [")
            call SetHeroLevel(u[1], 3, true)
            call Log("] learns [")
            call SelectHeroSkill(u[0], 'AHhb')
            call Log("] points [")
            call UnitModifySkillPoints(u[0], 1)
            call Log("] stripped [")
            call UnitStripHeroLevel(u[1], 1)
            call Log("]")
            call Line("set to 1")
            set u[2] = Add(Player(0), 'Hmkg', 0, 300)
            call SetHeroLevel(u[2], 1, false)
            call Log(I2S(GetHeroLevel(u[2])) + "," + I2S(GetHeroXP(u[2])))
            call SetHeroLevel(u[2], 0, false)
            call Log(I2S(GetHeroLevel(u[2])) + "," + I2S(GetHeroXP(u[2])))
            call SetHeroLevel(u[2], 1, false)
            call Log(I2S(GetHeroLevel(u[2])) + "," + I2S(GetHeroXP(u[2])))
            call Line("by a kill")
            set u[3] = Add(Player(0), 'Hpal', 0, 300)
            call Level(u[3])
            set b = Add(Player(1), 'hkni', 0, 0)
            call Hear(b)
            call AddHeroXP(u[3], 199, false)
            call Hit(u[3], b, 100000, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL)
            call Log("] " + I2S(GetHeroXP(u[3])))
        else
            call BlzFrameSetText(step, "end")
            return
        endif
        call TimerStart(GetExpiredTimer(), wait, false, function Next)
    endfunction

    private function Make takes nothing returns nothing
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetText(step, "damage-1")
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        call Next()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
