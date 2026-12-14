// What abilities do: whom they hurt, how soon, the buffs they give, whom
// they summon. For wc3-rs's Console (editor/src/console.test.rs:
// CODE_CASTS_TREES). Taken by tests/maps/steps.sh <game> <out> code-casts.
// A line an ability: looked at each 0.05 s, what's changed told: the
// caster's `c`, those round it `a` (cast at), `b`, `d`.

library CodeCasts initializer Start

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
    endfunction

    // (Another shape's an ability of the one that has it: any else crashes
    // the game as it ends.)
    private function Caster takes string id returns integer
        if id == "ANcr" then
            return 'Nalc'
        elseif id == "ANrg" then
            return 'Ntin'
        elseif id == "AEme" then
            return 'Edem'
        endif
        return 'Hpal'
    endfunction

    private function Place takes integer s returns nothing
        local integer i = s * 4
        local integer k = 1
        local player p
        local string id
        local real x = X(s) + 100
        if at[s] == "I" then
            set x = X(s) - 60
        endif
        set u[i] = CreateUnit(Player(1), Caster(ability[s]), X(s) - 200, Y(s), 0)
        call SetHeroLevel(u[i], 10, false)
        call SetHeroInt(u[i], 100, true)
        call SetUnitState(u[i], UNIT_STATE_MANA, 1000)
        // (One that becomes another, its own attack put out, crashes it.)
        if ability[s] != "AEme" and ability[s] != "ANcr" and ability[s] != "AOmi" then
            call UnitAddAbility(u[i], 'Abun')
        endif
        call UnitAddAbility(u[i], Id(ability[s]))
        if at[s] == "F" then
            call SetWidgetLife(u[i], 200)
        endif
        loop
            exitwhen k == 4
            set id = SubString(others[s], k * 5 - 5, k * 5 - 1)
            if StringLength(id) == 4 then
                if at[s] == "F" then
                    set p = Player(1)
                else
                    set p = Player(2)
                endif
                set u[i + k] = CreateUnit(p, Id(id), x, Y(s) + 130 * (k - 1) - 130 * (k / 3) * 3, 180)
                call UnitAddAbility(u[i + k], 'Abun')
                call IssueImmediateOrder(u[i + k], "holdposition")
                if at[s] == "F" then
                    call SetWidgetLife(u[i + k], 100)
                endif
            endif
            set k = k + 1
        endloop
        set k = 0
        loop
            exitwhen k == 4
            if u[i + k] != null then
                call Keeps(i + k)
                set there[i + k] = true
            endif
            set k = k + 1
        endloop
    endfunction

    private function Order takes integer s returns nothing
        local integer i = s * 4
        local boolean done
        if at[s] == "I" then
            set done = IssueImmediateOrder(u[i], orders[s])
        elseif at[s] == "P" then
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

    private function NextWave takes nothing returns nothing
        local integer s
        set wave = wave + 1
        call GroupEnumUnitsInRect(left, GetWorldBounds(), null)
        call ForGroup(left, function Gone)
        if wave * WAVE >= all then
            call BlzFrameSetText(step, "end")
            return
        endif
        call BlzFrameSetText(step, "casts-" + I2S(wave + 1))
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
            call Order(s)
            set s = s + 1
        endloop
        call TimerStart(GetExpiredTimer(), 40, false, function NextWave)
    endfunction

    private function All takes nothing returns nothing
        local string k = "hkni"
        local string n = "hkni-hkni-hkni"
        call Cast("AHtb", "thunderbolt", "E", n, "BPSE")
        call Cast("AUdc", "deathcoil", "E", n, "")
        call Cast("AUdc", "deathcoil", "F", "uabo-uabo", "")
        call Cast("AHhb", "holybolt", "F", n, "")
        call Cast("AOcl", "chainlightning", "E", n, "")
        call Cast("AEmb", "manaburn", "E", "hsor-hsor", "")
        call Cast("AEsh", "shadowstrike", "E", n, "BEsh")
        call Cast("AHtc", "thunderclap", "I", n, "BHtc")
        call Cast("AOws", "stomp", "I", n, "BPSE-BOws")
        call Cast("AEfk", "fanofknives", "I", n, "BEfk")
        call Cast("AUfn", "frostnova", "E", n, "BUfn-Bfro")
        call Cast("AOsh", "shockwave", "P", n, "BOsh")
        call Cast("AUcs", "carrionswarm", "P", n, "BUcs")
        call Cast("ANbf", "breathoffire", "P", n, "BNbf")
        call Cast("AUim", "impale", "P", n, "BUim-BPSE")
        call Cast("AEer", "entanglingroots", "E", n, "BEer")
        // 2.
        call Cast("AOhx", "hex", "E", n, "BOhx")
        call Cast("ANso", "soulburn", "E", n, "BNso")
        call Cast("ANsi", "silence", "P", n, "BNsi")
        call Cast("ANdh", "drunkenhaze", "E", n, "BNdh")
        call Cast("ANdo", "doom", "E", n, "BNdo")
        call Cast("AHbn", "banish", "E", n, "BHbn")
        call Cast("AHfs", "flamestrike", "P", n, "BHfs")
        call Cast("AHbz", "blizzard", "P", n, "BHbd")
        call Cast("AOeq", "earthquake", "P", "hhou-hkni", "BOea")
        call Cast("AHds", "divineshield", "I", n, "BHds")
        call Cast("AOwk", "windwalk", "I", n, "BOwk")
        call Cast("AOhw", "healingwave", "F", n, "")
        call Cast("AUdr", "darkritual", "F", "ugho-ugho", "")
        call Cast("AUsl", "sleep", "E", n, "BUsl-BUsp")
        call Cast("ANht", "howlofterror", "I", n, "BNht")
        call Cast("AEbl", "blink", "P", k, "")
        // 3.
        call Cast("Aslo", "slow", "E", n, "Bslo")
        call Cast("Ainf", "innerfire", "F", n, "Binf")
        call Cast("Ablo", "bloodlust", "F", n, "Bblo")
        call Cast("Arej", "rejuvination", "F", n, "Brej")
        call Cast("Afae", "faeriefire", "E", n, "Bfae")
        call Cast("Acri", "cripple", "E", n, "Bcri")
        call Cast("Acrs", "curse", "E", n, "Bcrs")
        call Cast("Ahea", "heal", "F", n, "")
        call Cast("Aens", "ensnare", "E", n, "Bens-Beng")
        call Cast("Alsh", "lightningshield", "E", n, "Blsh")
        call Cast("Auhf", "unholyfrenzy", "E", n, "Buhf")
        call Cast("Aply", "polymorph", "E", n, "Bply")
        call Cast("Aroa", "roar", "I", n, "Broa")
        call Cast("ANab", "acidbomb", "E", n, "BNab")
        call Cast("ANcs", "clusterrockets", "P", n, "BPSE")
        call Cast("ANhs", "healingspray", "P", n, "BNhs")
        // 4.
        call Cast("AHwe", "waterelemental", "I", k, "")
        call Cast("AOsf", "spiritwolf", "I", k, "")
        call Cast("AUin", "dreadlordinferno", "P", n, "BPSE-BUin")
        call Cast("ANsg", "summongrizzly", "I", k, "")
        call Cast("ANsq", "summonquillbeast", "I", k, "")
        call Cast("ANsw", "summonwareagle", "I", k, "")
        call Cast("AOwd", "ward", "P", k, "")
        call Cast("AHpx", "summonphoenix", "I", k, "")
        call Cast("ANlm", "lavamonster", "I", k, "")
        call Cast("AHre", "resurrection", "I", k, "")
        call Cast("ANdr", "drain", "E", n, "BNdr-Bdcl")
        call Cast("ANfl", "forkedlightning", "E", n, "BNfl")
        call Cast("ANcr", "chemicalrage", "I", k, "BNcr")
        call Cast("AEme", "metamorphosis", "I", k, "BEme")
        call Cast("AUdp", "deathpact", "F", "ugho-ugho", "")
        call Cast("AHmt", "massteleport", "F", k, "")
        // 5: far round.
        call Cast("AEsf", "starfall", "I", n, "")
        call Cast("AHav", "avatar", "I", k, "BHav")
        call Cast("ANrg", "robogoblin", "I", k, "BNrg")
        call Cast("ANmo", "monsoon", "P", n, "")
        call Cast("AOmi", "mirrorimage", "I", "", "")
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
        call SetPlayerTechResearched(Player(1), 'Rhpt', 2)
        call SetPlayerTechResearched(Player(1), 'Rhst', 2)
        call SetPlayerTechResearched(Player(1), 'Rost', 2)
        call SetPlayerTechResearched(Player(1), 'Rowd', 2)
        call SetPlayerTechResearched(Player(1), 'Redt', 2)
        call SetPlayerTechResearched(Player(1), 'Redc', 2)
        call SetPlayerTechResearched(Player(1), 'Rune', 2)
        call SetPlayerTechResearched(Player(1), 'Ruba', 2)
        call SetPlayerTechResearched(Player(1), 'Roen', 1)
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
