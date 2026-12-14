// What abilities do: whom they hurt, how soon, the buffs they give, whom
// they summon. For wc3-rs's Console (editor/src/console.test.rs:
// CODE_POWERS_TREES). Taken by tests/maps/steps.sh <game> <out> code-powers.
// A line an ability: looked at each 0.05 s, what's changed told: the
// caster's `c`, those round it `a` (cast at), `b`, `d`: life, mana, speed,
// place, buffs, type, owner, order, whom player 2 doesn't see. The second
// lot, after code-casts'.

library CodePowers initializer Start

    globals
        private constant integer WAVE = 16
        private framehandle step = null
        private framehandle array logs
        private string array said
        private timer clock = CreateTimer()
        private integer wave = -1
        private integer all = 0
        // What's cast.
        private string array ability
        private string array orders
        private string array at
        private string array buff
        private string array others
        private integer array level
        // Who's there: caster, a, b, d of each.
        private unit array u
        private real array life
        private real array mana
        private real array px
        private real array py
        private real array speed
        private boolean array has
        private boolean array has2
        private boolean array there
        private integer array made
        private integer array kind
        private integer array whose
        private integer array does
        private boolean array unseen
        private unit array helper
        private group left = CreateGroup()
    endglobals

    private function Id takes string s returns integer
        local string chars = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"
        local integer i = 0
        local integer n = 0
        local integer k
        loop
            exitwhen i == 4
            set k = 0
            loop
                exitwhen SubString(chars, k, k + 1) == SubString(s, i, i + 1)
                set k = k + 1
            endloop
            if k < 10 then
                set k = k + 48
            elseif k < 36 then
                set k = k + 55
            else
                set k = k + 61
            endif
            set n = n * 256 + k
            set i = i + 1
        endloop
        return n
    endfunction

    private function Log takes integer s, string what returns nothing
        local integer i = ModuloInteger(s, 100)
        set said[i] = said[i] + " (" + R2SW(TimerGetElapsed(clock), 0, 2) + " " + what + ")"
        call BlzFrameSetText(logs[i], said[i])
    endfunction

    private function Who takes integer k returns string
        return SubString("cabd", k, k + 1)
    endfunction

    // The middle of a scene.
    private function X takes integer s returns real
        return -1425.0 + 950.0 * ModuloInteger(ModuloInteger(s, WAVE), 4)
    endfunction

    private function Y takes integer s returns real
        return -1425.0 + 950.0 * (ModuloInteger(s, WAVE) / 4)
    endfunction

    // Small: after 2 s, `a` slowed by then (`e`, `p`, `f`), or slowed only
    // after it (`g`); `c`: those round it dead, after 8 s.
    // `who`: the types of a, b, d (four letters each, `-` none); `at`: E
    // an enemy's, F a friend's, I, P the place of a.
    private function Cast takes string id, string order, string way, string who, string buffs returns nothing
        set ability[all] = id
        set orders[all] = order
        set at[all] = way
        set others[all] = who
        set buff[all] = buffs
        set all = all + 1
    endfunction

    private function Keeps takes integer i returns nothing
        set life[i] = GetWidgetLife(u[i])
        set mana[i] = GetUnitState(u[i], UNIT_STATE_MANA)
        set px[i] = GetUnitX(u[i])
        set py[i] = GetUnitY(u[i])
        set speed[i] = GetUnitMoveSpeed(u[i])
        set kind[i] = GetUnitTypeId(u[i])
        set whose[i] = GetPlayerId(GetOwningPlayer(u[i]))
        set does[i] = GetUnitCurrentOrder(u[i])
        set unseen[i] = IsUnitInvisible(u[i], Player(2))
    endfunction

    // (Another shape's an ability of the one that has it: any else crashes
    // the game as it ends.)
    private function Caster takes string id returns integer
        if id == "Abur" then
            return 'ucry'
        elseif id == "Astn" then
            return 'ugar'
        elseif id == "Acpf" then
            return 'ospm'
        elseif id == "ANef" then
            return 'Npbm'
        elseif id == "Absk" then
            return 'otbk'
        elseif id == "Auco" then
            return 'otbr'
        elseif id == "Acan" or id == "Auns" then
            return 'ugho'
        elseif id == "Afzy" then
            return 'nqb2'
        elseif id == "AUls" then
            return 'Ucrl'
        elseif id == "Apos" or id == "Aps2" then
            return 'uban'
        elseif id == "Amls" then
            return 'hdhw'
        elseif id == "Apsh" or id == "Amfl" then
            return 'efdr'
        elseif id == "AOww" then
            return 'Obla'
        endif
        return 'Hpal'
    endfunction

    private function Friend takes integer s returns boolean
        return at[s] == "F" or at[s] == "f" or at[s] == "g" or at[s] == "c"
    endfunction

    private function Small takes integer s returns boolean
        return at[s] == "e" or at[s] == "p" or at[s] == "f" or at[s] == "g"
    endfunction

    private function Place takes integer s returns nothing
        local integer i = s * 4
        local integer k = 1
        local player p
        local string id
        local real x = X(s) + 100
        if (at[s] == "I" or at[s] == "c") then
            set x = X(s) - 60
        endif
        if ability[s] == "" then
            return
        endif
        set u[i] = CreateUnit(Player(1), Caster(ability[s]), X(s) - 200, Y(s), 0)
        call SetHeroLevel(u[i], 10, false)
        call SetHeroInt(u[i], 100, true)
        call SetUnitState(u[i], UNIT_STATE_MANA, 1000)
        // (One that becomes another, its own attack put out, crashes it.)
        if not IsUnitType(u[i], UNIT_TYPE_HERO) then
            call IssueImmediateOrder(u[i], "holdposition")
        endif
        if ability[s] != "ANef" and ability[s] != "ANba" and ability[s] != "ANia" and ability[s] != "AHfa" and ability[s] != "Auco" then
            call UnitAddAbility(u[i], 'Abun')
        endif
        call UnitAddAbility(u[i], Id(ability[s]))
        if ability[s] == "Auns" then
            call SetPlayerState(Player(1), PLAYER_STATE_RESOURCE_GOLD, 0)
        endif
        if Friend(s) then
            call SetWidgetLife(u[i], 200)
        endif
        loop
            exitwhen k == 4
            set id = SubString(others[s], k * 5 - 5, k * 5 - 1)
            if StringLength(id) == 4 then
                if Friend(s) then
                    set p = Player(1)
                else
                    set p = Player(2)
                endif
                set u[i + k] = CreateUnit(p, Id(id), x, Y(s) + 130 * (k - 1) - 130 * (k / 3) * 3, 180)
                // (One with a hold isn't taken.)
                if ability[s] != "ANch" and ability[s] != "Aps2" and ability[s] != "Apos" and ability[s] != "Acmg" and ability[s] != "ANsl" then
                    call UnitAddAbility(u[i + k], 'Abun')
                endif
                call IssueImmediateOrder(u[i + k], "holdposition")
                if Friend(s) then
                    call SetWidgetLife(u[i + k], 100)
                endif
            endif
            set k = k + 1
        endloop
        if Small(s) then
            set p = Player(1)
            if Friend(s) then
                set p = Player(2)
            endif
            set helper[s] = CreateUnit(p, 'Hpal', X(s), Y(s) + 300, 270)
            call SetHeroLevel(helper[s], 10, false)
            call UnitAddAbility(helper[s], 'Abun')
            call UnitAddAbility(helper[s], 'Aslo')
        endif
        if at[s] == "c" then
            call KillUnit(u[i + 1])
            call KillUnit(u[i + 2])
            call KillUnit(u[i + 3])
        endif
        set k = 0
        loop
            exitwhen k == 4
            if u[i + k] != null and GetWidgetLife(u[i + k]) > 0.405 then
                call Keeps(i + k)
                set there[i + k] = true
            endif
            set k = k + 1
        endloop
    endfunction

    private function Order takes integer s returns nothing
        local integer i = s * 4
        local boolean done
        if ability[s] == "" then
            return
        endif
        if at[s] == "I" or at[s] == "c" or ability[s] == "AOvd" then
            set done = IssueImmediateOrder(u[i], orders[s])
        elseif (at[s] == "P" or at[s] == "p") then
            set done = IssuePointOrder(u[i], orders[s], X(s) + 100, Y(s))
        else
            set done = IssueTargetOrder(u[i], orders[s], u[i + 1])
        endif
        if not done then
            call Log(s, "no")
        endif
    endfunction

    private function Sees takes integer i, integer s, string who returns nothing
        local real l = GetWidgetLife(u[i])
        local real m = GetUnitState(u[i], UNIT_STATE_MANA)
        local real v = GetUnitMoveSpeed(u[i])
        local boolean b
        if l < 0.405 then
            set there[i] = false
            call Log(s, who + " dead")
            return
        endif
        if l < life[i] - 1.5 or l > life[i] + 3 then
            call Log(s, who + " life " + R2SW(l - life[i], 0, 1))
        endif
        if m < mana[i] - 1.5 or m > mana[i] + 3 then
            call Log(s, who + " mana " + R2SW(m - mana[i], 0, 1))
        endif
        if GetUnitTypeId(u[i]) != kind[i] then
            call Log(s, who + " is " + GetUnitName(u[i]))
        endif
        if GetPlayerId(GetOwningPlayer(u[i])) != whose[i] then
            call Log(s, who + " of " + I2S(GetPlayerId(GetOwningPlayer(u[i]))))
        endif
        if GetUnitCurrentOrder(u[i]) != does[i] then
            call Log(s, who + " order " + I2S(GetUnitCurrentOrder(u[i])))
        endif
        if IsUnitInvisible(u[i], Player(2)) != unseen[i] then
            if unseen[i] then
                call Log(s, who + " seen")
            else
                call Log(s, who + " unseen")
            endif
        endif
        if v != speed[i] then
            call Log(s, who + " speed " + R2SW(v, 0, 1))
        endif
        if RAbsBJ(GetUnitX(u[i]) - px[i]) + RAbsBJ(GetUnitY(u[i]) - py[i]) > 60 then
            call Log(s, who + " at " + I2S(R2I(GetUnitX(u[i]) - X(s))) + "," + I2S(R2I(GetUnitY(u[i]) - Y(s))))
        endif
        if StringLength(buff[s]) >= 4 then
            set b = GetUnitAbilityLevel(u[i], Id(SubString(buff[s], 0, 4))) > 0
            if b != has[i] then
                if b then
                    call Log(s, who + " +" + SubString(buff[s], 0, 4))
                else
                    call Log(s, who + " -" + SubString(buff[s], 0, 4))
                endif
                set has[i] = b
            endif
        endif
        if StringLength(buff[s]) >= 8 then
            set b = GetUnitAbilityLevel(u[i], Id(SubString(buff[s], 5, 9))) > 0
            if b != has2[i] then
                if b then
                    call Log(s, who + " +" + SubString(buff[s], 5, 9))
                else
                    call Log(s, who + " -" + SubString(buff[s], 5, 9))
                endif
                set has2[i] = b
            endif
        endif
        call Keeps(i)
    endfunction

    private function Look takes nothing returns nothing
        local integer s = wave * WAVE
        local integer k
        loop
            exitwhen s == wave * WAVE + WAVE or s >= all
            set k = 0
            loop
                exitwhen k == 4
                if not there[s * 4 + k] and at[s] == "c" and u[s * 4 + k] != null and GetWidgetLife(u[s * 4 + k]) > 0.405 then
                    set there[s * 4 + k] = true
                    call Log(s, Who(k) + " back " + R2SW(GetWidgetLife(u[s * 4 + k]), 0, 1))
                    call Keeps(s * 4 + k)
                endif
                if there[s * 4 + k] then
                    call Sees(s * 4 + k, s, Who(k))
                endif
                set k = k + 1
            endloop
            set s = s + 1
        endloop
    endfunction

    private function SceneOf takes unit w returns integer
        local integer s = wave * WAVE
        loop
            exitwhen s == wave * WAVE + WAVE or s >= all
            if RAbsBJ(GetUnitX(w) - X(s)) < 475 and RAbsBJ(GetUnitY(w) - Y(s)) < 475 then
                return s
            endif
            set s = s + 1
        endloop
        return -1
    endfunction

    private function Summoned takes nothing returns nothing
        local unit w = GetSummonedUnit()
        local integer s = SceneOf(GetSummoningUnit())
        if s >= 0 then
            call Log(s, "summon " + GetUnitName(w) + " " + I2S(R2I(GetUnitX(w) - X(s))) + "," + I2S(R2I(GetUnitY(w) - Y(s))) + " " + I2S(R2I(GetWidgetLife(w))))
            if not IsUnitIllusion(w) then
                call UnitAddAbility(w, 'Abun')
            endif
        endif
    endfunction

    private function Died takes nothing returns nothing
        local integer s = SceneOf(GetTriggerUnit())
        if s >= 0 then
            call Log(s, "died " + GetUnitName(GetTriggerUnit()) + " by " + GetUnitName(GetKillingUnit()))
        endif
    endfunction

    private function Spell takes nothing returns nothing
        local integer s = SceneOf(GetTriggerUnit())
        local integer id = GetHandleId(GetTriggerEventId())
        if s >= 0 and id == 274 then
            call Log(s, "effect")
        elseif s >= 0 then
            call Log(s, "endcast")
        endif
    endfunction

    private function Gone takes nothing returns nothing
        call RemoveUnit(GetEnumUnit())
    endfunction

    private function Late takes nothing returns nothing
        local integer s = wave * WAVE
        loop
            exitwhen s == wave * WAVE + WAVE or s >= all
            if at[s] == "g" then
                call IssueTargetOrder(helper[s], "slow", u[s * 4 + 1])
            elseif Small(s) then
                call Order(s)
            endif
            set s = s + 1
        endloop
        call DestroyTimer(GetExpiredTimer())
    endfunction

    private function Later takes nothing returns nothing
        local integer s = wave * WAVE
        loop
            exitwhen s == wave * WAVE + WAVE or s >= all
            if at[s] == "c" then
                call Order(s)
            endif
            set s = s + 1
        endloop
        call DestroyTimer(GetExpiredTimer())
    endfunction

    private function NextWave takes nothing returns nothing
        local integer s
        set wave = wave + 1
        call GroupEnumUnitsInRect(left, GetWorldBounds(), null)
        call ForGroup(left, function Gone)
        if wave * WAVE >= all then
            call BlzFrameSetText(step, "end")
            return
        endif
        call BlzFrameSetText(step, "powers-" + I2S(wave + 1))
        call TimerStart(clock, 1000, false, null)
        set s = wave * WAVE
        loop
            exitwhen s == wave * WAVE + WAVE or s >= all
            call Place(s)
            set s = s + 1
        endloop
        set s = wave * WAVE
        loop
            exitwhen s == wave * WAVE + WAVE or s >= all
            if (not Small(s) and at[s] != "c") or at[s] == "g" then
                call Order(s)
            elseif Small(s) then
                call IssueTargetOrder(helper[s], "slow", u[s * 4 + 1])
            endif
            set s = s + 1
        endloop
        call TimerStart(CreateTimer(), 2, false, function Late)
        call TimerStart(CreateTimer(), 8, false, function Later)
        call TimerStart(GetExpiredTimer(), 40, false, function NextWave)
    endfunction

    private function All takes nothing returns nothing
        local string k = "hkni"
        local string n = "hkni-hkni-hkni"
        // 1.
        call Cast("ANch", "charm", "E", n, "")
        call Cast("ANdc", "darkconversion", "E", "nvil-nvil", "BNdc")
        call Cast("ANrf", "rainoffire", "P", n, "BNrd-BNrf")
        call Cast("Apsh", "phaseshift", "I", "hkni", "Bpsh")
        call Cast("Afzy", "frenzy", "I", "hkni", "Bfzy")
        call Cast("Aprg", "purge", "E", "Hpal", "Bprg")
        call Cast("AOvd", "voodoo", "f", n, "BOvd-BOvc")
        call Cast("AOww", "whirlwind", "I", n, "BOww")
        call Cast("AUdd", "deathanddecay", "P", n, "BUdd")
        call Cast("AUfu", "frostarmor", "F", n, "BUfa")
        call Cast("ANpa", "parasite", "E", "hfoo-hkni", "BNpa")
        call Cast("Aams", "antimagicshell", "g", n, "Bams-Bslo")
        call Cast("Absk", "berserk", "I", n, "Bbsk")
        call Cast("Aclf", "cloudoffog", "P", "hgtw-hgtw", "Bclf")
        call Cast("Acmg", "controlmagic", "E", "hwat-hkni", "Bcmg")
        call Cast("Acyc", "cyclone", "E", n, "Bcyc-Bcy2")
        // 2.
        call Cast("Adis", "dispel", "p", "hkni-hwat-hkni", "Bslo")
        call Cast("Aadm", "autodispel", "e", "hkni-hwat-hkni", "Bslo")
        call Cast("Aprg", "purge", "e", "hkni-hwat-hkni", "Bprg-Bslo")
        call Cast("Aprg", "purge", "E", "hwat-hkni", "Bprg")
        call Cast("Adtn", "detonate", "p", "hsor-hwat-hkni", "Bslo")
        call Cast("Afzy", "frenzy", "I", k, "Bfzy")
        call Cast("Aivs", "invisibility", "F", n, "Binv")
        call Cast("Ambt", "recharge", "F", "hsor-hsor", "")
        call Cast("Amfl", "manaflareon", "I", "hsor-hsor", "Bmfl")
        call Cast("Amls", "magicleash", "E", "hgry-hgry", "Bmlc-Bmlt")
        call Cast("Aps2", "possession", "E", n, "Bpos-Bpoc")
        call Cast("Apsh", "phaseshift", "I", k, "Bpsh")
        call Cast("Aspl", "spiritlink", "F", n, "Bspl")
        call Cast("Asps", "spellsteal", "f", n, "Bslo")
        call Cast("Atau", "taunt", "I", n, "")
        call Cast("Auco", "unstableconcoction", "E", "hgry-hgry-hgry", "")
        // 3.
        call Cast("ANtm", "transmute", "E", n, "BNtm")
        call Cast("AEsv", "spiritofvengeance", "I", k, "")
        call Cast("ANef", "elementalfury", "I", k, "BNef")
        call Cast("ANsy", "summonfactory", "P", k, "")
        call Cast("ANwm", "wateryminion", "I", k, "")
        call Cast("ANba", "blackarrow", "E", n, "BNba")
        call Cast("ANia", "incineratearrow", "E", n, "BNic")
        call Cast("ANpa", "parasite", "E", n, "BNpa")
        call Cast("ANin", "inferno", "P", n, "BNin")
        call Cast("AHfa", "flamingarrows", "E", n, "")
        call Cast("AHre", "resurrection", "c", n, "")
        call Cast("AUan", "animatedead", "c", n, "")
        call Cast("Arai", "raisedead", "c", "hfoo-hfoo-hfoo", "")
        call Cast("Acan", "cannibalize", "c", "hfoo-hfoo-hfoo", "")
        call Cast("Abur", "burrow", "I", k, "")
        call Cast("Astn", "stoneform", "I", k, "")
        // 4.
        call Cast("Acpf", "corporealform", "I", k, "")
        call Cast("ANsl", "soulpreservation", "E", n, "BNsl")
        call Cast("Apos", "possession", "E", n, "")
        call Cast("AHbn", "banish", "E", "uaco-hkni", "BHbn")
        call Cast("ANba", "blackarrowon", "I", n, "BNba")
        call Cast("AHfa", "flamingarrows", "I", n, "")
        call Cast("Auns", "unsummon", "E", "uzig", "")
        call Cast("Acyc", "cyclone", "E", "Hpal", "Bcyc-Bcy2")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        // 5: far round.
        call Cast("ANto", "tornado", "P", n, "BNto")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("AUls", "Locustswarm", "I", n, "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("ANst", "stampede", "P", n, "BNst")
        call Cast("", "", "", "", "")
        call Cast("", "", "", "", "")
        call Cast("ANvc", "volcano", "P", n, "BNvc-BNva")
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        local trigger t = CreateTrigger()
        local trigger d = CreateTrigger()
        local trigger e = CreateTrigger()
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        call All()
        call SetPlayerState(Player(1), PLAYER_STATE_FOOD_CAP_CEILING, 300)
        call SetPlayerState(Player(1), PLAYER_STATE_RESOURCE_FOOD_CAP, 300)
        call SetPlayerTechResearched(Player(1), 'Rhpt', 2)
        call SetPlayerTechResearched(Player(1), 'Rhst', 2)
        call SetPlayerTechResearched(Player(1), 'Rost', 2)
        call SetPlayerTechResearched(Player(1), 'Rowd', 2)
        call SetPlayerTechResearched(Player(1), 'Redt', 2)
        call SetPlayerTechResearched(Player(1), 'Redc', 2)
        call SetPlayerTechResearched(Player(1), 'Rune', 2)
        call SetPlayerTechResearched(Player(1), 'Ruba', 2)
        call SetPlayerTechResearched(Player(1), 'Roen', 1)
        call SetPlayerTechResearched(Player(1), 'Recb', 3)
        call SetPlayerTechResearched(Player(1), 'Resi', 3)
        call SetPlayerTechResearched(Player(1), 'Rhcd', 3)
        call SetPlayerTechResearched(Player(1), 'Rhss', 3)
        call SetPlayerTechResearched(Player(1), 'Ruac', 3)
        call SetPlayerTechResearched(Player(1), 'Rubu', 3)
        call SetPlayerTechResearched(Player(1), 'Rufb', 3)
        call SetPlayerTechResearched(Player(1), 'Rusf', 3)
        loop
            exitwhen i == all
            set logs[i] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(i + 1), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(logs[i], FRAMEPOINT_TOPLEFT, 0.06, 0.55 - 0.005 * i)
            call BlzFrameSetScale(logs[i], 0.5)
            call BlzFrameSetEnable(logs[i], false)
            set said[i] = ability[i] + ":"
            call BlzFrameSetText(logs[i], said[i])
            set i = i + 1
        endloop
        call TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_UNIT_SUMMON, null)
        call TriggerAddAction(t, function Summoned)
        call TriggerRegisterPlayerUnitEvent(d, Player(1), EVENT_PLAYER_UNIT_DEATH, null)
        call TriggerRegisterPlayerUnitEvent(d, Player(2), EVENT_PLAYER_UNIT_DEATH, null)
        call TriggerAddAction(d, function Died)
        call TriggerRegisterPlayerUnitEvent(e, Player(1), EVENT_PLAYER_UNIT_SPELL_EFFECT, null)
        call TriggerRegisterPlayerUnitEvent(e, Player(1), EVENT_PLAYER_UNIT_SPELL_ENDCAST, null)
        call TriggerAddAction(e, function Spell)
        call TimerStart(CreateTimer(), 0.05, true, function Look)
        call NextWave()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
