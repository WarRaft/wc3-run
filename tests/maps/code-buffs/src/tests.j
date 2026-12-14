// Units under spells: what one stunned, asleep, silenced, held still does,
// what's given back its place after; a timed life, a phoenix's egg, a
// militia, what's cast by itself. For wc3-rs's Console
// (editor/src/console.test.rs: CODE_BUFFS_TREES). Taken by
// tests/maps/steps.sh <game> <out> code-buffs. A line a scene: what's told
// of its units, and each 0.05 s what's changed: `o` its order, `t` its
// type, `l` its life, `goes`/`stands`. Last ("icons") some are selected,
// with buffs on them.

library CodeBuffs initializer Start

    globals
        private constant integer SCENES = 34
        private framehandle step = null
        private framehandle array logs
        private string array said
        private string array title
        private timer clock = CreateTimer()
        private integer tick = 0
        private unit array u
        private real array life
        private real array px
        private real array py
        private integer array order
        private integer array kind
        private boolean array goes
        private integer units = 0
        private integer array of
        private string array who
        private integer scene = 0
        private group all = CreateGroup()
        private boolean shows = false
        private unit array cast
    endglobals

    private function Log takes integer s, string what returns nothing
        set said[s] = said[s] + " (" + R2SW(TimerGetElapsed(clock), 0, 2) + " " + what + ")"
        call BlzFrameSetText(logs[s], said[s])
    endfunction

    private function X takes integer s returns real
        return -2250.0 + 900.0 * ModuloInteger(s, 6)
    endfunction

    private function Y takes integer s returns real
        return -1700.0 + 800.0 * (s / 6)
    endfunction

    private function Watch takes unit w, string name returns integer
        set u[units] = w
        set who[units] = name
        set of[units] = scene
        set life[units] = GetWidgetLife(w)
        set px[units] = GetUnitX(w)
        set py[units] = GetUnitY(w)
        set kind[units] = GetUnitTypeId(w)
        set order[units] = 0
        set goes[units] = false
        set units = units + 1
        return units - 1
    endfunction

    private function Make takes integer p, integer id, real x, real y, string name returns unit
        local unit w = CreateUnit(Player(p), id, X(scene) + x, Y(scene) + y, 0)
        call Watch(w, name)
        return w
    endfunction

    // A hero that casts, with all the mana it needs.
    private function Mage takes integer p, real x, real y, integer gives returns unit
        local unit w = Make(p, 'Hpal', x, y, "m")
        call SetHeroLevel(w, 10, false)
        call SetHeroInt(w, 100, true)
        call SetUnitState(w, UNIT_STATE_MANA, 1000)
        call UnitAddAbility(w, 'Abun')
        call UnitAddAbility(w, gives)
        return w
    endfunction

    private function Peaceful takes integer p, integer id, real x, real y, string name returns unit
        local unit w = Make(p, id, x, y, name)
        call UnitAddAbility(w, 'Abun')
        return w
    endfunction

    private function Caster takes integer id, real mana returns unit
        local unit w = Peaceful(1, id, -300, 0, "m")
        call SetUnitState(w, UNIT_STATE_MANA, mana)
        return w
    endfunction

    private function Life takes unit w, real less returns nothing
        call SetWidgetLife(w, GetWidgetLife(w) - less)
    endfunction

    // The nth watched of a scene.
    private function N takes integer s, integer n returns unit
        local integer i = 0
        loop
            exitwhen i == units
            if of[i] == s then
                if n == 0 then
                    return u[i]
                endif
                set n = n - 1
            endif
            set i = i + 1
        endloop
        return null
    endfunction

    private function At takes real t returns boolean
        return tick == R2I(t * 20 + 0.5)
    endfunction

    private function B takes integer s, boolean b returns nothing
        if b then
            call Log(s, "yes")
        else
            call Log(s, "no")
        endif
    endfunction

    private function Acts takes nothing returns nothing
        local integer s = 0
        // 0: one walking is stunned.
        if At(0.5) then
            call IssueTargetOrder(N(0, 0), "thunderbolt", N(0, 1))
            call IssueTargetOrder(N(1, 0), "thunderbolt", N(1, 1))
            call IssueTargetOrder(N(2, 0), "thunderbolt", N(2, 1))
            call IssueTargetOrder(N(3, 0), "thunderbolt", N(3, 1))
            call IssueTargetOrder(N(4, 0), "sleep", N(4, 1))
            call IssueTargetOrder(N(5, 0), "soulburn", N(5, 1))
            call IssueTargetOrder(N(6, 0), "entanglingroots", N(6, 1))
            call IssueTargetOrder(N(7, 0), "polymorph", N(7, 1))
            call IssueTargetOrder(N(8, 0), "slow", N(8, 1))
            call IssueTargetOrder(N(9, 0), "thunderbolt", N(9, 1))
            call IssueImmediateOrder(N(10, 0), "windwalk")
            call IssueTargetOrder(N(17, 0), "soulburn", N(17, 1))
            call IssueTargetOrder(N(18, 0), "banish", N(18, 1))
            call IssueTargetOrder(N(19, 0), "sleep", N(19, 1))
            call IssueTargetOrder(N(20, 0), "thunderbolt", N(20, 1))
            call IssueTargetOrder(N(21, 0), "thunderbolt", N(21, 1))
            call IssueTargetOrder(N(33, 0), "thunderbolt", N(33, 1))
        endif
        if At(0.2) then
            // 2: one casting for long; 3: at its casting point.
            call IssuePointOrder(N(2, 1), "blizzard", X(2) + 200, Y(2) + 200)
        endif
        if At(1.15) then
            call IssueTargetOrder(N(3, 1), "thunderbolt", N(3, 0))
            call IssueTargetOrder(N(21, 1), "thunderbolt", N(21, 0))
        endif
        if At(2.0) then
            // 1: ordered as it's stunned.
            call B(1, IssuePointOrder(N(1, 1), "move", X(1) + 200, Y(1) + 250))
            // 5: silenced: told to cast.
            call B(5, IssueImmediateOrder(N(5, 1), "divineshield"))
            call B(5, IssueTargetOrder(N(5, 1), "thunderbolt", N(5, 0)))
            // 6: held: told to go, to attack.
            call B(6, IssuePointOrder(N(6, 1), "move", X(6) + 200, Y(6) + 250))
            // 7: an animal: told to attack, to cast.
            call B(7, IssueTargetOrder(N(7, 1), "attack", N(7, 0)))
            call B(7, IssueImmediateOrder(N(7, 1), "divineshield"))
            call B(7, IssuePointOrder(N(7, 1), "move", X(7) + 200, Y(7) + 250))
            // 8: lifted.
            call Log(8, I2S(GetUnitAbilityLevel(N(8, 1), 'Bslo')) + " " + R2SW(GetUnitMoveSpeed(N(8, 1)), 0, 0))
            call UnitRemoveBuffs(N(8, 1), true, false)
            call Log(8, I2S(GetUnitAbilityLevel(N(8, 1), 'Bslo')) + " " + R2SW(GetUnitMoveSpeed(N(8, 1)), 0, 0))
            call UnitRemoveBuffs(N(8, 1), false, true)
            call Log(8, I2S(GetUnitAbilityLevel(N(8, 1), 'Bslo')) + " " + R2SW(GetUnitMoveSpeed(N(8, 1)), 0, 0))
            // 9: its stun taken as an ability.
            call Log(9, I2S(GetUnitAbilityLevel(N(9, 1), 'BPSE')))
            call B(9, UnitRemoveAbility(N(9, 1), 'BPSE'))
            call Log(9, I2S(GetUnitAbilityLevel(N(9, 1), 'BPSE')))
            // 20: a casting one ordered, stunned; a target for it.
            call B(20, IssueTargetOrder(N(20, 1), "thunderbolt", N(20, 0)))
            // 10: unseen, it attacks.
            call B(10, IssueTargetOrder(N(10, 0), "attack", N(10, 1)))
            call B(10, IsUnitInvisible(N(10, 0), Player(2)))
        endif
        if At(2.5) then
            call B(1, IssueImmediateOrder(N(1, 1), "stop"))
        endif
        if At(2.6) then
            call B(1, IssuePointOrder(N(1, 1), "attack", X(1) + 200, Y(1) + 250))
        endif
        if At(4.0) then
            // 4, 19: hurt asleep.
            call UnitDamageTarget(N(4, 0), N(4, 1), 10, true, false, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL, WEAPON_TYPE_WHOKNOWS)
        endif
        if At(1.0) then
            // 12: a phoenix killed; 13: a militia called.
            call UnitDamageTarget(N(12, 0), N(12, 1), 10000, true, false, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL, WEAPON_TYPE_WHOKNOWS)
            call UnitDamageTarget(N(32, 0), N(32, 1), 10000, true, false, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL, WEAPON_TYPE_WHOKNOWS)
            call B(13, IssueImmediateOrder(N(13, 1), "militia"))
            call B(13, IssueImmediateOrder(N(13, 2), "militia"))
            call B(22, IssueImmediateOrder(N(22, 0), "townbellon"))
            call B(15, IssueImmediateOrder(N(15, 0), "slowon"))
        endif
        if At(1.7) then
            call B(33, IssueImmediateOrder(N(33, 1), "stop"))
        endif
        if At(4.0) then
            call UnitDamageTarget(N(32, 0), N(32, 1), 10000, true, false, ATTACK_TYPE_CHAOS, DAMAGE_TYPE_UNIVERSAL, WEAPON_TYPE_WHOKNOWS)
        endif
        if At(5.3) or At(8.5) or At(12.2) then
            call Life(N(31, 1), 30)
        endif
        if At(20.0) then
            call B(13, IssueImmediateOrder(N(13, 2), "militiaoff"))
            call B(22, IssueImmediateOrder(N(22, 0), "townbelloff"))
        endif
    endfunction

    private function Scene takes string name returns nothing
        set title[scene] = name
        set said[scene] = name + ":"
    endfunction

    private function Build takes nothing returns nothing
        local unit w
        call Scene("stunned as it goes")
        call Mage(1, -200, 0, 'AHtb')
        call IssuePointOrder(Peaceful(2, 'hkni', 0, -250, "a"), "move", X(0), Y(0) + 300)
        set scene = 1
        call Scene("ordered as it's stunned")
        call Mage(1, -200, 0, 'AHtb')
        call Make(2, 'hkni', 0, 0, "a")
        set scene = 2
        call Scene("stunned as it holds a spell")
        call Mage(1, -200, 0, 'AHtb')
        call Mage(2, 100, 0, 'AHbz')
        set scene = 3
        call Scene("stunned as it's to cast")
        call Mage(1, -200, 0, 'AHtb')
        call Mage(2, 200, 0, 'AHtb')
        set scene = 4
        call Scene("asleep, hurt")
        call Mage(1, -200, 0, 'AUsl')
        call IssuePointOrder(Peaceful(2, 'hkni', 0, -250, "a"), "move", X(4), Y(4) + 300)
        set scene = 5
        call Scene("silenced")
        call Mage(1, -200, 0, 'ANso')
        call UnitAddAbility(Mage(2, 100, 0, 'AHtb'), 'AHds')
        set scene = 6
        call Scene("held")
        call Mage(1, -200, 0, 'AEer')
        call IssuePointOrder(Peaceful(2, 'hkni', 0, -200, "a"), "move", X(6), Y(6) + 300)
        set scene = 7
        call Scene("an animal")
        call Mage(1, -200, 0, 'Aply')
        set w = Make(2, 'hsor', 0, 0, "a")
        call UnitAddAbility(w, 'AHds')
        set scene = 8
        call Scene("lifted")
        call Mage(1, -200, 0, 'Aslo')
        call Peaceful(2, 'hkni', 0, 0, "a")
        set scene = 9
        call Scene("its stun taken")
        call Mage(1, -200, 0, 'AHtb')
        call IssuePointOrder(Peaceful(2, 'hkni', 0, -250, "a"), "move", X(9), Y(9) + 300)
        set scene = 10
        call Scene("unseen, it attacks")
        set w = Make(1, 'Obla', -200, 0, "m")
        call UnitAddAbility(w, 'AOwk')
        call SetUnitState(w, UNIT_STATE_MANA, 200)
        set w = Make(2, 'hkni', 0, 0, "a")
        call UnitAddAbility(w, 'Abun')
        set scene = 11
        call Scene("a timed life")
        set w = Make(1, 'hfoo', 0, 0, "a")
        call UnitApplyTimedLife(w, 'BTLF', 3)
        call Log(11, I2S(GetUnitAbilityLevel(w, 'BTLF')))
        set w = Make(1, 'hfoo', 150, 0, "b")
        call UnitApplyTimedLife(w, 'BTLF', 3)
        call UnitApplyTimedLife(w, 'BTLF', 6)
        set scene = 12
        call Scene("a phoenix killed")
        call Make(1, 'hfoo', -200, 0, "m")
        call Peaceful(1, 'hphx', 0, 0, "a")
        set scene = 13
        call Scene("a militia")
        call Make(1, 'htow', 0, 100, "m")
        call Make(1, 'hpea', 100, -250, "a")
        call Make(1, 'hpea', -100, -250, "b")
        set scene = 14
        call Scene("a priest by one hurt")
        call SetUnitState(Make(1, 'hmpr', -200, 0, "m"), UNIT_STATE_MANA, 100)
        call SetWidgetLife(Make(1, 'hkni', 0, 0, "a"), 700)
        set scene = 15
        call Scene("a sorceress by an enemy")
        call Caster('hsor', 200)
        call Peaceful(2, 'hkni', 100, 0, "a")
        set scene = 16
        call Scene("a shaman by one who fights")
        call IssueImmediateOrder(Caster('oshm', 200), "bloodluston")
        call Make(1, 'hkni', -50, 0, "a")
        call Make(2, 'hbar', 200, 0, "b")
        set scene = 17
        call Scene("silenced as it holds a spell")
        call Mage(1, -200, 0, 'ANso')
        call IssuePointOrder(Mage(2, 100, 0, 'AHbz'), "blizzard", X(17) + 100, Y(17) + 250)
        set scene = 18
        call Scene("ethereal, attacked")
        call Mage(1, -250, 0, 'AHbn')
        call Make(2, 'hfoo', 0, 0, "a")
        call Make(1, 'hfoo', 90, 0, "b")
        set scene = 19
        call Scene("asleep, attacked")
        call Mage(1, -250, 0, 'AUsl')
        call Make(2, 'hfoo', 0, 0, "a")
        call Make(1, 'hfoo', 90, 0, "b")
        set scene = 20
        call Scene("told to cast as it's stunned")
        call Mage(1, -200, 0, 'AHtb')
        call Mage(2, 200, 0, 'AHtb')
        set scene = 21
        call Scene("stunned as it fights")
        call Mage(1, -300, 0, 'AHtb')
        call Make(2, 'hfoo', 0, 0, "a")
        call Make(1, 'hhou', 150, 0, "b")
        set scene = 22
        call Scene("the bell")
        call Make(1, 'hkee', 0, 100, "m")
        call Make(1, 'hpea', 150, -250, "a")
        call Make(1, 'hpea', -150, -250, "b")
        set scene = 23
        call Scene("a sorceress by a fight")
        call Caster('hsor', 200)
        call Make(2, 'hkni', 100, 0, "a")
        call Make(1, 'hbar', 350, 0, "b")
        set scene = 24
        call Scene("a banshee by a fight")
        call Caster('uban', 200)
        call Make(2, 'hkni', 100, 0, "a")
        call Make(1, 'hbar', 350, 0, "b")
        set scene = 25
        call Scene("a druid by a fight")
        call Caster('edot', 200)
        call Make(2, 'hkni', 100, 0, "a")
        call Make(1, 'hbar', 350, 0, "b")
        set scene = 26
        call Scene("a priest with a fire by a fight")
        call IssueImmediateOrder(Caster('hmpr', 200), "innerfireon")
        call Make(1, 'hkni', -50, 0, "a")
        call Make(2, 'hbar', 200, 0, "b")
        set scene = 27
        call Scene("a priest by many hurt")
        call Caster('hmpr', 200)
        call Life(Peaceful(1, 'hkni', -200, 100, "a"), 10)
        call Life(Peaceful(1, 'hkni', -100, -100, "b"), 30)
        call Life(Peaceful(1, 'hkni', 100, 100, "c"), 60)
        call Life(Peaceful(1, 'hfoo', 200, -100, "d"), 200)
        set scene = 28
        call Scene("a priest by one far")
        call Caster('hmpr', 200)
        call Life(Peaceful(1, 'hkni', 150, 0, "a"), 30)
        set scene = 29
        call Scene("a priest that goes")
        call IssuePointOrder(Caster('hmpr', 200), "move", X(29), Y(29) + 100)
        call Life(Peaceful(1, 'hkni', -100, 0, "a"), 30)
        set scene = 30
        call Scene("a sorceress by others' fight")
        call Caster('hsor', 200)
        call Make(2, 'hkni', 320, 0, "a")
        call SetUnitInvulnerable(Make(1, 'hbar', 100, 0, "c"), true)
        call Peaceful(1, 'hkni', 200, 0, "b")
        set scene = 31
        call Scene("one hurt later")
        call Caster('hmpr', 400)
        call Peaceful(1, 'hkni', -150, 0, "a")
        set scene = 32
        call Scene("a phoenix killed, its egg too")
        call Make(1, 'hfoo', -200, 0, "m")
        call Peaceful(1, 'hphx', 0, 0, "a")
        set scene = 33
        call Scene("stopped as it's stunned")
        call Mage(1, -200, 0, 'AHtb')
        call IssuePointOrder(Peaceful(2, 'hkni', 0, -250, "a"), "move", X(33), Y(33) + 400)
    endfunction

    private function Look takes nothing returns nothing
        local integer i = 0
        local integer o
        local real l
        local boolean g
        loop
            exitwhen i == units
            if u[i] != null and GetUnitTypeId(u[i]) != 0 then
                set o = GetUnitCurrentOrder(u[i])
                if o != order[i] then
                    set order[i] = o
                    call Log(of[i], who[i] + " o" + I2S(o))
                endif
                if GetUnitTypeId(u[i]) != kind[i] then
                    set kind[i] = GetUnitTypeId(u[i])
                    call Log(of[i], who[i] + " t" + GetUnitName(u[i]) + " " + I2S(R2I(GetWidgetLife(u[i]))) + " " + R2SW(GetUnitMoveSpeed(u[i]), 0, 0))
                endif
                set l = GetWidgetLife(u[i])
                if l < life[i] - 1.5 or l > life[i] + 3 then
                    call Log(of[i], who[i] + " l" + R2SW(l - life[i], 0, 1))
                endif
                set life[i] = l
                set g = RAbsBJ(GetUnitX(u[i]) - px[i]) + RAbsBJ(GetUnitY(u[i]) - py[i]) > 2
                set px[i] = GetUnitX(u[i])
                set py[i] = GetUnitY(u[i])
                if g != goes[i] then
                    set goes[i] = g
                    if g then
                        call Log(of[i], who[i] + " goes")
                    else
                        call Log(of[i], who[i] + " stands")
                    endif
                endif
            endif
            set i = i + 1
        endloop
    endfunction

    private function Index takes unit w returns integer
        local integer i = 0
        loop
            exitwhen i == units
            if u[i] == w then
                return i
            endif
            set i = i + 1
        endloop
        return -1
    endfunction

    private function Told takes nothing returns nothing
        local integer i = Index(GetTriggerUnit())
        local integer id = GetHandleId(GetTriggerEventId())
        local integer o = GetIssuedOrderId()
        if i < 0 then
            return
        endif
        if id == 20 then
            if GetKillingUnit() == null then
                call Log(of[i], who[i] + " died")
            else
                call Log(of[i], who[i] + " died by " + GetUnitName(GetKillingUnit()))
            endif
        elseif id >= 272 then
            call Log(of[i], who[i] + " s" + I2S(id) + " " + GetObjectName(GetSpellAbilityId()))
        else
            call Log(of[i], who[i] + " ordered " + I2S(o))
        endif
    endfunction

    private function Summoned takes nothing returns nothing
        local integer i = Index(GetSummoningUnit())
        if i >= 0 then
            call Log(of[i], "summon " + GetUnitName(GetSummonedUnit()))
        endif
    endfunction

    // Those new in a scene (an egg).
    private function Found takes nothing returns nothing
        local unit w = GetEnumUnit()
        local integer s = 0
        if Index(w) < 0 and GetWidgetLife(w) > 0 then
            loop
                exitwhen s == SCENES
                if RAbsBJ(GetUnitX(w) - X(s)) < 440 and RAbsBJ(GetUnitY(w) - Y(s)) < 350 then
                    set scene = s
                    call Log(s, "new " + GetUnitName(w) + " " + I2S(R2I(GetWidgetLife(w))))
                    call Watch(w, "n")
                    return
                endif
                set s = s + 1
            endloop
        endif
    endfunction

    private function Gone takes nothing returns nothing
        call RemoveUnit(GetEnumUnit())
    endfunction

    private function Over takes nothing returns nothing
        call BlzFrameSetText(step, "end")
    endfunction

    private function Hurt takes nothing returns nothing
        call BlzFrameSetText(step, "icons")
    endfunction

    private function Casts takes nothing returns nothing
        set tick = tick + 1
        if tick == 1 then
            call IssueTargetOrder(cast[1], "bloodlust", cast[0])
        elseif tick == 2 then
            call IssueTargetOrder(cast[2], "slow", cast[0])
        elseif tick == 3 then
            call IssueTargetOrder(cast[3], "innerfire", cast[0])
        elseif tick == 4 then
            call IssueTargetOrder(cast[4], "curse", cast[0])
        endif
    endfunction

    // Some with buffs, the console showing them.
    private function Icons takes nothing returns nothing
        local unit w
        call GroupEnumUnitsInRect(all, GetWorldBounds(), null)
        call ForGroup(all, function Gone)
        set units = 0
        set tick = 0
        set shows = true
        set scene = 12
        set w = CreateUnit(Player(0), 'hkni', 0, 0, 270)
        call SelectUnit(w, true)
        set cast[0] = w
        set cast[1] = Mage(0, -200, 0, 'Ablo')
        set cast[2] = Mage(1, 200, 0, 'Aslo')
        set cast[3] = Mage(0, -200, 200, 'Ainf')
        set cast[4] = Mage(1, 200, 200, 'Acrs')
        call TimerStart(CreateTimer(), 0.8, true, function Casts)
        call TimerStart(CreateTimer(), 6, false, function Hurt)
        call TimerStart(CreateTimer(), 10, false, function Over)
    endfunction

    private function Tick takes nothing returns nothing
        if shows then
            return
        endif
        call Acts()
        call Look()
        call GroupEnumUnitsInRect(all, GetWorldBounds(), null)
        call ForGroup(all, function Found)
        set tick = tick + 1
        if tick == 1200 then
            call Icons()
        endif
    endfunction

    private function On takes trigger t, playerunitevent e returns nothing
        call TriggerRegisterPlayerUnitEvent(t, Player(1), e, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(2), e, null)
    endfunction

    private function Begin takes nothing returns nothing
        local integer i = 0
        local trigger t = CreateTrigger()
        local trigger d = CreateTrigger()
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        call SetPlayerTechResearched(Player(0), 'Rhpt', 2)
        call SetPlayerTechResearched(Player(0), 'Rost', 2)
        call SetPlayerTechResearched(Player(1), 'Rhpt', 2)
        call SetPlayerTechResearched(Player(1), 'Rhst', 2)
        call SetPlayerTechResearched(Player(1), 'Ruba', 2)
        call SetPlayerTechResearched(Player(1), 'Redt', 2)
        call SetPlayerTechResearched(Player(1), 'Rost', 2)
        loop
            exitwhen i == SCENES
            set logs[i] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(i + 1), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(logs[i], FRAMEPOINT_TOPLEFT, 0.06, 0.55 - 0.01 * i)
            call BlzFrameSetScale(logs[i], 0.5)
            call BlzFrameSetEnable(logs[i], false)
            set i = i + 1
        endloop
        call On(t, EVENT_PLAYER_UNIT_ISSUED_ORDER)
        call On(t, EVENT_PLAYER_UNIT_ISSUED_POINT_ORDER)
        call On(t, EVENT_PLAYER_UNIT_ISSUED_TARGET_ORDER)
        call On(t, EVENT_PLAYER_UNIT_SPELL_CHANNEL)
        call On(t, EVENT_PLAYER_UNIT_SPELL_EFFECT)
        call On(t, EVENT_PLAYER_UNIT_SPELL_ENDCAST)
        call On(t, EVENT_PLAYER_UNIT_DEATH)
        call TriggerAddAction(t, function Told)
        call On(d, EVENT_PLAYER_UNIT_SUMMON)
        call TriggerAddAction(d, function Summoned)
        call TimerStart(clock, 1000, false, null)
        call TimerStart(CreateTimer(), 0.05, true, function Tick)
        call BlzFrameSetText(step, "buffs-1")
        call Build()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Begin)
    endfunction

endlibrary
