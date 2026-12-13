// Which orders each ability takes (with none, a point, a unit), and what
// the unit's doing right after: what no table of the game's says. One
// ability of each code it works by, given to a hero; for wc3-rs's Console
// (editor/src/ability-orders.txt, made of it by tests/maps/abilities.py).
// Then each is cast, nine at a time: which spell events are told, when,
// what they're told to be for.

library CodeAbilities initializer Start

    globals
        private framehandle step = null
        private framehandle line = null
        private string said = ""
        private integer lines = 0
        private integer n = 0
        private integer at = 0
        private integer array codes
        private integer array ids
        private string array orders
        private unit by = null
        private unit array to
        private item thing = null
        private destructable tree = null
        // The casts: nine places, a caster and what it casts on at each.
        private constant integer PLACES = 9
        // Where the casts begin (the game may fall at one: again from the
        // next); -1: the orders first.
        private constant integer FROM = -1
        private unit array casters
        private unit array on
        private item array things
        private destructable array trees
        private integer array which
        private string array tells
        private framehandle array casts
        private timer array since
        private real placeX = 0
        private real placeY = 0
        private trigger told = CreateTrigger()
        private integer waited = 0
        // An order to a unit told as one to a place: "p".
        private string as = ""
        private trigger ordered = null
    endglobals

    private function Add takes integer works, integer id, string order returns nothing
        set codes[n] = works
        set ids[n] = id
        set orders[n] = order
        set n = n + 1
    endfunction

    private function Say takes string s returns nothing
        if ModuloInteger(at, 6) == 0 then
            set lines = lines + 1
            set line = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(lines), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(line, FRAMEPOINT_TOPLEFT, 0.06, 0.55 - 0.006 * lines)
            call BlzFrameSetScale(line, 0.5)
            set said = ""
        endif
        set said = said + s + "; "
        // (And the next one's, should the game fall at it.)
        call BlzFrameSetText(line, said + "> " + I2S(codes[at + 1]))
    endfunction

    private function New takes integer p, integer id, real x, real y returns unit
        local unit u = CreateUnit(Player(p), id, x, y, 270)
        call SetUnitState(u, UNIT_STATE_LIFE, GetUnitState(u, UNIT_STATE_MAX_LIFE) / 2)
        return u
    endfunction

    private function Fresh takes nothing returns nothing
        local integer i = 0
        call RemoveUnit(by)
        set by = New(0, 'Hamg', 0, 0)
        call SetHeroLevel(by, 10, false)
        call SetUnitState(by, UNIT_STATE_LIFE, 200)
        call SetUnitState(by, UNIT_STATE_MANA, 5000)
        call UnitAddAbility(by, ids[at])
        loop
            exitwhen i == 12
            if to[i] != null then
                call RemoveUnit(to[i])
            endif
            set i = i + 1
        endloop
        set to[0] = New(0, 'hfoo', 128, 0)
        set to[1] = New(1, 'ogru', -128, 0)
        set to[2] = New(1, 'Obla', 0, 160)
        set to[3] = New(0, 'hmtm', 128, 128)
        set to[4] = New(0, 'hpea', -128, 128)
        set to[5] = New(1, 'hsor', -128, -128)
        set to[6] = New(0, 'hfoo', 128, -128)
        set to[7] = New(15, 'ngol', 600, 600)
        set to[8] = New(0, 'Hpal', 0, -200)
        set to[9] = New(1, 'ohun', 200, 200)
        set to[10] = New(0, 'hgry', 250, 0)
        set to[11] = New(0, 'hbar', -600, 600)
        set i = 0
        loop
            exitwhen i == 12
            call PauseUnit(to[i], true)
            set i = i + 1
        endloop
        call KillUnit(to[6])
    endfunction

    private function Now takes nothing returns string
        return OrderId2String(GetUnitCurrentOrder(by))
    endfunction

    private function ToPlace takes nothing returns nothing
        set as = "p"
    endfunction

    private function ToUnit takes nothing returns nothing
        set as = ""
    endfunction

    private function Try takes nothing returns nothing
        local string s = ""
        local string o = orders[at]
        local integer i = 0
        call Fresh()
        if GetUnitAbilityLevel(by, ids[at]) == 0 then
            set s = s + " none"
        endif
        if IssueImmediateOrder(by, o) then
            set s = s + " I[" + Now() + "]"
            call Fresh()
        endif
        if IssuePointOrder(by, o, 60, -60) then
            set s = s + " P[" + Now() + "]"
            call Fresh()
        endif
        loop
            exitwhen i == 12
            if IssueTargetOrder(by, o, to[i]) then
                set s = s + " T" + I2S(i) + "[" + Now() + "]" + as
                exitwhen true
            endif
            set i = i + 1
        endloop
        if i == 12 then
            if IssueTargetOrder(by, o, by) then
                set s = s + " S[" + Now() + "]"
            elseif IssueTargetOrder(by, o, tree) then
                set s = s + " D[" + Now() + "]"
            elseif IssueTargetOrder(by, o, thing) then
                set s = s + " M[" + Now() + "]"
            endif
        endif
        call Say(I2S(codes[at]) + " " + I2S(ids[at]) + " " + o + s)
    endfunction

    private function Told takes nothing returns nothing
        local integer i = GetUnitUserData(GetTriggerUnit()) - 1
        local integer e = GetHandleId(GetTriggerEventId()) - 272
        local string s
        local unit w = GetSpellTargetUnit()
        if i < 0 or i >= PLACES or casters[i] != GetTriggerUnit() then
            return
        endif
        set s = I2S(e) + "@" + R2SW(TimerGetElapsed(since[i]), 0, 2)
        if GetSpellAbilityId() != ids[which[i]] then
            set s = s + "?" + I2S(GetSpellAbilityId())
        endif
        if w == casters[i] then
            set s = s + "S"
        elseif w != null then
            set s = s + "T"
        endif
        if GetSpellTargetItem() != null then
            set s = s + "M"
        endif
        if GetSpellTargetDestructable() != null then
            set s = s + "D"
        endif
        if GetSpellTargetX() != 0 or GetSpellTargetY() != 0 then
            set s = s + "P"
        endif
        set tells[i] = tells[i] + " " + s
        call BlzFrameSetText(casts[which[i]], tells[i])
        set w = null
    endfunction

    private function There takes integer i, integer k, integer p, integer id, real x, real y returns nothing
        local unit w = New(p, id, placeX + x, placeY + y)
        call PauseUnit(w, true)
        set on[i * 12 + k] = w
        set w = null
    endfunction

    private function CastAt takes integer i, integer a returns nothing
        local integer k = 0
        local string o = orders[a]
        local string how = "no"
        set placeX = (ModuloInteger(i, 3) - 1) * 1500
        set placeY = (i / 3 - 1) * 1500
        loop
            exitwhen k == 12
            if on[i * 12 + k] != null then
                call RemoveUnit(on[i * 12 + k])
            endif
            set k = k + 1
        endloop
        if casters[i] != null then
            call RemoveUnit(casters[i])
        endif
        set which[i] = a
        set casters[i] = New(0, 'Hamg', placeX, placeY)
        call SetUnitUserData(casters[i], i + 1)
        call SetHeroLevel(casters[i], 10, false)
        call SetUnitState(casters[i], UNIT_STATE_LIFE, 200)
        call SetUnitState(casters[i], UNIT_STATE_MANA, 5000)
        call UnitAddAbility(casters[i], ids[a])
        call There(i, 0, 0, 'hfoo', 128, 0)
        call There(i, 1, 1, 'ogru', -128, 0)
        call There(i, 2, 1, 'Obla', 0, 160)
        call There(i, 3, 0, 'hmtm', 128, 128)
        call There(i, 4, 0, 'hpea', -128, 128)
        call There(i, 5, 1, 'hsor', -128, -128)
        call There(i, 6, 0, 'hfoo', 128, -128)
        call There(i, 8, 0, 'Hpal', 0, -200)
        call There(i, 9, 1, 'ohun', 200, 200)
        call There(i, 10, 0, 'hgry', 250, 0)
        call KillUnit(on[i * 12 + 6])
        set things[i] = CreateItem('ratf', placeX + 60, placeY + 60)
        set trees[i] = CreateDestructable('LTlt', placeX + 256, placeY - 256, 270, 1, 0)
        set casts[a] = BlzCreateFrameByType("TEXT", "CodeCast" + I2S(a), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(casts[a], FRAMEPOINT_TOPLEFT, 0.4, 0.55 - 0.02 * i)
        call BlzFrameSetScale(casts[a], 0.5)
        set tells[i] = I2S(codes[a]) + " " + o + " "
        call TimerStart(since[i], 1000, false, null)
        if IssuePointOrder(casters[i], o, placeX + 60, placeY - 60) then
            set how = "P"
        else
            set k = 0
            loop
                exitwhen k == 12
                if on[i * 12 + k] != null and IssueTargetOrder(casters[i], o, on[i * 12 + k]) then
                    set how = "T"
                    exitwhen true
                endif
                set k = k + 1
            endloop
            if how == "no" and IssueTargetOrder(casters[i], o, casters[i]) then
                set how = "S"
            elseif how == "no" and IssueTargetOrder(casters[i], o, trees[i]) then
                set how = "D"
            elseif how == "no" and IssueTargetOrder(casters[i], o, things[i]) then
                set how = "M"
            elseif how == "no" and IssueImmediateOrder(casters[i], o) then
                set how = "I"
            endif
        endif
        set tells[i] = tells[i] + " |" + how
        call BlzFrameSetText(casts[a], tells[i])
    endfunction

    private function Casts takes nothing returns nothing
        local integer i = 0
        local boolean busy = false
        // (What's left of the last: till all are done, or long enough.)
        loop
            exitwhen i == PLACES
            if casters[i] != null and GetUnitCurrentOrder(casters[i]) != 0 then
                set busy = true
            endif
            set i = i + 1
        endloop
        set waited = waited + 1
        if casters[0] != null and (waited < 4 or busy and waited < 16) then
            return
        endif
        set waited = 0
        set i = 0
        loop
            exitwhen i == PLACES
            if casters[i] != null then
                call BlzFrameSetVisible(casts[which[i]], false)
                set tells[i] = tells[i] + " end"
                call BlzFrameSetText(casts[which[i]], tells[i])
            endif
            // (The game falls as chemical rage ends.)
            if at < n and codes[at] == 'ANcr' then
                set at = at + 1
            endif
            if at < n then
                call CastAt(i, at)
                set at = at + 1
            elseif at == n and i == 0 then
                call BlzFrameSetText(step, "end")
                call PauseTimer(GetExpiredTimer())
                return
            endif
            set i = i + 1
        endloop
        call BlzFrameSetText(step, "casts-" + I2S(at))
    endfunction

    private function Second takes nothing returns nothing
        local integer i = 0
        call RemoveUnit(by)
        loop
            exitwhen i == 12
            call RemoveUnit(to[i])
            set since[i] = CreateTimer()
            set i = i + 1
        endloop
        set i = 272
        loop
            exitwhen i == 277
            call TriggerRegisterPlayerUnitEvent(told, Player(0), ConvertPlayerUnitEvent(i), null)
            set i = i + 1
        endloop
        call TriggerAddAction(told, function Told)
        set at = IMaxBJ(FROM, 0)
        call TimerStart(CreateTimer(), 1, true, function Casts)
    endfunction

    private function Next takes nothing returns nothing
        if at >= n or FROM >= 0 then
            call Second()
            return
        endif
        call Try()
        set at = at + 1
        if ModuloInteger(at, 50) == 0 then
            call BlzFrameSetText(step, "abilities-" + I2S(at))
        endif
        call TimerStart(CreateTimer(), 0.6, false, function Next)
    endfunction

    private function Make takes nothing returns nothing
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call FogEnable(false)
        call FogMaskEnable(false)
        set thing = CreateItem('ratf', 60, 60)
        set ordered = CreateTrigger()
        call TriggerRegisterPlayerUnitEvent(ordered, Player(0), EVENT_PLAYER_UNIT_ISSUED_POINT_ORDER, null)
        call TriggerAddAction(ordered, function ToPlace)
        set ordered = CreateTrigger()
        call TriggerRegisterPlayerUnitEvent(ordered, Player(0), EVENT_PLAYER_UNIT_ISSUED_TARGET_ORDER, null)
        call TriggerAddAction(ordered, function ToUnit)
        set tree = CreateDestructable('LTlt', 256, -256, 270, 1, 0)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD, 100000)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_LUMBER, 100000)
        call SetPlayerTechResearched(Player(0), 'Recb', 3)
        call SetPlayerTechResearched(Player(0), 'Redc', 3)
        call SetPlayerTechResearched(Player(0), 'Redt', 3)
        call SetPlayerTechResearched(Player(0), 'Reeb', 3)
        call SetPlayerTechResearched(Player(0), 'Reec', 3)
        call SetPlayerTechResearched(Player(0), 'Rehs', 3)
        call SetPlayerTechResearched(Player(0), 'Reht', 3)
        call SetPlayerTechResearched(Player(0), 'Reib', 3)
        call SetPlayerTechResearched(Player(0), 'Rema', 3)
        call SetPlayerTechResearched(Player(0), 'Remg', 3)
        call SetPlayerTechResearched(Player(0), 'Remk', 3)
        call SetPlayerTechResearched(Player(0), 'Renb', 3)
        call SetPlayerTechResearched(Player(0), 'Repb', 3)
        call SetPlayerTechResearched(Player(0), 'Repm', 3)
        call SetPlayerTechResearched(Player(0), 'Rerh', 3)
        call SetPlayerTechResearched(Player(0), 'Rers', 3)
        call SetPlayerTechResearched(Player(0), 'Resc', 3)
        call SetPlayerTechResearched(Player(0), 'Resi', 3)
        call SetPlayerTechResearched(Player(0), 'Resm', 3)
        call SetPlayerTechResearched(Player(0), 'Resw', 3)
        call SetPlayerTechResearched(Player(0), 'Reuv', 3)
        call SetPlayerTechResearched(Player(0), 'Rews', 3)
        call SetPlayerTechResearched(Player(0), 'Rgfo', 3)
        call SetPlayerTechResearched(Player(0), 'Rguv', 3)
        call SetPlayerTechResearched(Player(0), 'Rhac', 3)
        call SetPlayerTechResearched(Player(0), 'Rhan', 3)
        call SetPlayerTechResearched(Player(0), 'Rhar', 3)
        call SetPlayerTechResearched(Player(0), 'Rhcd', 3)
        call SetPlayerTechResearched(Player(0), 'Rhde', 3)
        call SetPlayerTechResearched(Player(0), 'Rhfc', 3)
        call SetPlayerTechResearched(Player(0), 'Rhfl', 3)
        call SetPlayerTechResearched(Player(0), 'Rhfs', 3)
        call SetPlayerTechResearched(Player(0), 'Rhgb', 3)
        call SetPlayerTechResearched(Player(0), 'Rhhb', 3)
        call SetPlayerTechResearched(Player(0), 'Rhla', 3)
        call SetPlayerTechResearched(Player(0), 'Rhlh', 3)
        call SetPlayerTechResearched(Player(0), 'Rhme', 3)
        call SetPlayerTechResearched(Player(0), 'Rhpm', 3)
        call SetPlayerTechResearched(Player(0), 'Rhpt', 3)
        call SetPlayerTechResearched(Player(0), 'Rhra', 3)
        call SetPlayerTechResearched(Player(0), 'Rhri', 3)
        call SetPlayerTechResearched(Player(0), 'Rhrt', 3)
        call SetPlayerTechResearched(Player(0), 'Rhse', 3)
        call SetPlayerTechResearched(Player(0), 'Rhss', 3)
        call SetPlayerTechResearched(Player(0), 'Rhst', 3)
        call SetPlayerTechResearched(Player(0), 'Rnam', 3)
        call SetPlayerTechResearched(Player(0), 'Rnat', 3)
        call SetPlayerTechResearched(Player(0), 'Rnen', 3)
        call SetPlayerTechResearched(Player(0), 'Rnsb', 3)
        call SetPlayerTechResearched(Player(0), 'Rnsi', 3)
        call SetPlayerTechResearched(Player(0), 'Rnsw', 3)
        call SetPlayerTechResearched(Player(0), 'Roar', 3)
        call SetPlayerTechResearched(Player(0), 'Robf', 3)
        call SetPlayerTechResearched(Player(0), 'Robk', 3)
        call SetPlayerTechResearched(Player(0), 'Robs', 3)
        call SetPlayerTechResearched(Player(0), 'Roch', 3)
        call SetPlayerTechResearched(Player(0), 'Roen', 3)
        call SetPlayerTechResearched(Player(0), 'Rolf', 3)
        call SetPlayerTechResearched(Player(0), 'Rome', 3)
        call SetPlayerTechResearched(Player(0), 'Ropg', 3)
        call SetPlayerTechResearched(Player(0), 'Ropm', 3)
        call SetPlayerTechResearched(Player(0), 'Rora', 3)
        call SetPlayerTechResearched(Player(0), 'Rorb', 3)
        call SetPlayerTechResearched(Player(0), 'Rosp', 3)
        call SetPlayerTechResearched(Player(0), 'Rost', 3)
        call SetPlayerTechResearched(Player(0), 'Rotr', 3)
        call SetPlayerTechResearched(Player(0), 'Rovs', 3)
        call SetPlayerTechResearched(Player(0), 'Rowd', 3)
        call SetPlayerTechResearched(Player(0), 'Rows', 3)
        call SetPlayerTechResearched(Player(0), 'Rowt', 3)
        call SetPlayerTechResearched(Player(0), 'Ruac', 3)
        call SetPlayerTechResearched(Player(0), 'Ruar', 3)
        call SetPlayerTechResearched(Player(0), 'Ruba', 3)
        call SetPlayerTechResearched(Player(0), 'Rubu', 3)
        call SetPlayerTechResearched(Player(0), 'Rucr', 3)
        call SetPlayerTechResearched(Player(0), 'Ruex', 3)
        call SetPlayerTechResearched(Player(0), 'Rufb', 3)
        call SetPlayerTechResearched(Player(0), 'Rugf', 3)
        call SetPlayerTechResearched(Player(0), 'Rume', 3)
        call SetPlayerTechResearched(Player(0), 'Rune', 3)
        call SetPlayerTechResearched(Player(0), 'Rupc', 3)
        call SetPlayerTechResearched(Player(0), 'Rupm', 3)
        call SetPlayerTechResearched(Player(0), 'Rura', 3)
        call SetPlayerTechResearched(Player(0), 'Rusf', 3)
        call SetPlayerTechResearched(Player(0), 'Rusl', 3)
        call SetPlayerTechResearched(Player(0), 'Rusm', 3)
        call SetPlayerTechResearched(Player(0), 'Rusp', 3)
        call SetPlayerTechResearched(Player(0), 'Ruwb', 3)
        call SetPlayerTechResearched(Player(0), 'Rwdm', 3)
        call Add('ACad', 'ACad', "animatedead")
        call Add('ACbf', 'ACbf', "breathoffire")
        call Add('ACdv', 'ACdv', "creepdevour")
        call Add('ACsp', 'ACsp', "creepsleep")
        call Add('ACtb', 'ACtb', "creepthunderbolt")
        call Add('ACtc', 'ACtc', "creepthunderclap")
        call Add('AEbl', 'AEbl', "blink")
        call Add('AEbu', 'AEbu', "nightelfbuild")
        call Add('AEer', 'AEer', "entanglingroots")
        call Add('AEfk', 'AEfk', "fanofknives")
        call Add('AEfn', 'AEfn', "forceofnature")
        call Add('AEim', 'AEim', "immolation")
        call Add('AEmb', 'AEmb', "manaburn")
        call Add('AEme', 'AEme', "metamorphosis")
        call Add('AEpa', 'AEpa', "poisonarrowstarg")
        call Add('AEsf', 'AEsf', "starfall")
        call Add('AEsh', 'AEsh', "shadowstrike")
        call Add('AEst', 'AEst', "scout")
        call Add('AEsv', 'AEsv', "spiritofvengeance")
        call Add('AEtq', 'AEtq', "tranquility")
        call Add('AGbu', 'AGbu', "nagabuild")
        call Add('AHav', 'AHav', "avatar")
        call Add('AHbh', 'AHbh', "bash")
        call Add('AHbn', 'AHbn', "banish")
        call Add('AHbu', 'AHbu', "humanbuild")
        call Add('AHbz', 'AHbz', "blizzard")
        call Add('AHds', 'AHds', "divineshield")
        call Add('AHfa', 'AHfa', "flamingarrows")
        call Add('AHfs', 'AHfs', "flamestrike")
        call Add('AHhb', 'AHhb', "holybolt")
        call Add('AHmt', 'AHmt', "massteleport")
        call Add('AHpx', 'AHpx', "summonphoenix")
        call Add('AHre', 'AHre', "resurrection")
        call Add('AHtb', 'AHtb', "thunderbolt")
        call Add('AHtc', 'AHtc', "thunderclap")
        call Add('AHwe', 'AHwe', "waterelemental")
        call Add('AIan', 'AIan', "animatedead")
        call Add('AIdd', 'AIdd', "defend")
        call Add('AIrs', 'AIrs', "resurrection")
        call Add('AIsh', 'AIsh', "spiritwolf")
        call Add('ANab', 'ANab', "acidbomb")
        call Add('ANba', 'ANba', "blackarrow")
        call Add('ANbf', 'ANbf', "breathoffire")
        call Add('ANbr', 'ANbr', "battleroar")
        call Add('ANbs', 'ANbs', "blackarrow")
        call Add('ANbu', 'ANbu', "build")
        call Add('ANch', 'ANch', "charm")
        call Add('ANcl', 'ANcl', "channel")
        call Add('ANcr', 'ANcr', "chemicalrage")
        call Add('ANcs', 'ANcs', "clusterrockets")
        call Add('ANdc', 'ANdc', "darkconversion")
        call Add('ANde', 'ANde', "demolish")
        call Add('ANdh', 'ANdh', "drunkenhaze")
        call Add('ANdo', 'ANdo', "doom")
        call Add('ANef', 'ANef', "elementalfury")
        call Add('ANeg', 'ANeg', "engineeringupgrade")
        call Add('ANfl', 'ANfl', "forkedlightning")
        call Add('ANhs', 'ANhs', "healingspray")
        call Add('ANht', 'ANht', "howlofterror")
        call Add('ANia', 'ANia', "incineratearrow")
        call Add('ANic', 'ANic', "incinerate")
        call Add('ANin', 'ANin', "inferno")
        call Add('ANlm', 'ANlm', "slimemonster")
        call Add('ANmo', 'ANmo', "monsoon")
        call Add('ANmr', 'ANmr', "mindrot")
        call Add('ANms', 'ACmf', "manashield")
        call Add('ANpa', 'ANpa', "parasite")
        call Add('ANrf', 'ANrf', "rainoffire")
        call Add('ANrg', 'ANrg', "robogoblin")
        call Add('ANsg', 'ANsg', "summongrizzly")
        call Add('ANsi', 'ANsi', "silence")
        call Add('ANsl', 'ANsl', "soulpreservation")
        call Add('ANso', 'ANso', "soulburn")
        call Add('ANsq', 'ANsq', "summonquillbeast")
        call Add('ANst', 'ANst', "stampede")
        call Add('ANsu', 'Asb1', "submerge")
        call Add('ANsw', 'ANsw', "summonwareagle")
        call Add('ANsy', 'ANsy', "summonfactory")
        call Add('ANtm', 'ANtm', "transmute")
        call Add('ANto', 'ANto', "tornado")
        call Add('ANvc', 'ANvc', "volcano")
        call Add('ANwm', 'ANwm', "wateryminion")
        call Add('AObu', 'AObu', "orcbuild")
        call Add('AOcl', 'AOcl', "chainlightning")
        call Add('AOeq', 'AOeq', "earthquake")
        call Add('AOfs', 'AOfs', "farsight")
        call Add('AOhw', 'AOhw', "healingwave")
        call Add('AOhx', 'AOhx', "hex")
        call Add('AOmi', 'AOmi', "mirrorimage")
        call Add('AOsf', 'AOsf', "spiritwolf")
        call Add('AOsh', 'AOsh', "shockwave")
        call Add('AOvd', 'AOvd', "voodoo")
        call Add('AOwd', 'AOsw', "ward")
        call Add('AOwk', 'AOwk', "windwalk")
        call Add('AOws', 'AOws', "stomp")
        call Add('AOww', 'AOww', "whirlwind")
        call Add('AUan', 'AUan', "animatedead")
        call Add('AUbu', 'AUbu', "undeadbuild")
        call Add('AUcb', 'AUcb', "Carrionscarabs")
        call Add('AUcs', 'AUcs', "carrionswarm")
        call Add('AUdc', 'AUdc', "deathcoil")
        call Add('AUdd', 'AUdd', "deathanddecay")
        call Add('AUdp', 'AUdp', "deathpact")
        call Add('AUdr', 'AUdr', "darkritual")
        call Add('AUds', 'AUds', "darksummoning")
        call Add('AUfa', 'AUfa', "frostarmor")
        call Add('AUfn', 'AUfn', "frostnova")
        call Add('AUfu', 'AUfu', "frostarmor")
        call Add('AUim', 'AUim', "impale")
        call Add('AUin', 'AUin', "inferno")
        call Add('AUls', 'AUls', "Locustswarm")
        call Add('AUsl', 'AUsl', "sleep")
        call Add('AUts', 'ANth', "Thornyshield")
        call Add('Aabs', 'Aabs', "absorbmana")
        call Add('Aadm', 'Aadm', "autodispel")
        call Add('Aaha', 'Aaha', "harvest")
        call Add('Aami', 'AIxs', "antimagicshell")
        call Add('Aamk', 'Aamk', "attributemodskill")
        call Add('Aams', 'Aams', "antimagicshell")
        call Add('Aave', 'Aave', "sphinxform")
        call Add('Aawa', 'Aawa', "awaken")
        call Add('Ablo', 'Ablo', "bloodlust")
        call Add('Abrf', 'Abrf', "bearform")
        call Add('Absk', 'Absk', "berserk")
        call Add('Abtl', 'Abtl', "battlestations")
        call Add('Abur', 'Abur', "burrow")
        call Add('Acan', 'Acan', "cannibalize")
        call Add('Aclf', 'Aclf', "cloudoffog")
        call Add('Acmg', 'Acmg', "controlmagic")
        call Add('Acor', 'Acor', "corrosivebreath")
        call Add('Acpf', 'Acpf', "corporealform")
        call Add('Acri', 'Acri', "cripple")
        call Add('Acrs', 'Acrs', "curse")
        call Add('Acyc', 'Acyc', "cyclone")
        call Add('Adec', 'Adec', "decouple")
        call Add('Adef', 'Adef', "defend")
        call Add('Adev', 'Adev', "devour")
        call Add('Adis', 'Adis', "dispel")
        call Add('Adri', 'Adri', "unload")
        call Add('Adro', 'Adro', "unload")
        call Add('Adtn', 'Adtn', "detonate")
        call Add('Aeat', 'Aeat', "eattree")
        call Add('Aens', 'Aens', "ensnare")
        call Add('Aent', 'Aent', "entangle")
        call Add('Aesn', 'Aesn', "sentinel")
        call Add('Aetf', 'Aetf', "etherealform")
        call Add('Aeye', 'Aeye', "evileye")
        call Add('Afae', 'Afae', "faeriefire")
        call Add('Afla', 'Afla', "flare")
        call Add('Afrz', 'Afrz', "freezingbreath")
        call Add('Afzy', 'Afzy', "frenzy")
        call Add('Agra', 'Agra', "grabtree")
        call Add('Ahar', 'Ahar', "harvest")
        call Add('Ahea', 'Ahea', "heal")
        call Add('Ahid', 'Ahid', "ambush")
        call Add('Ahrl', 'Ahrl', "harvest")
        call Add('Ahwd', 'Ahwd', "healingward")
        call Add('Ainf', 'Ainf', "innerfire")
        call Add('Aivs', 'Aivs', "invisibility")
        call Add('Alam', 'Alam', "sacrifice")
        call Add('Aloa', 'Aloa', "load")
        call Add('Alsh', 'Alsh', "lightningshield")
        call Add('Ambt', 'Ambt', "recharge")
        call Add('Amdf', 'Amdf', "magicdefense")
        call Add('Amed', 'Amed', "unloadcorpse")
        call Add('Amel', 'Amel', "loadcorpse")
        call Add('Amfl', 'Amfl', "manaflareon")
        call Add('Amic', 'Amic', "townbellon")
        call Add('Amls', 'Amls', "magicleash")
        call Add('Anhe', 'Anhe', "heal")
        call Add('Aply', 'Aply', "polymorph")
        call Add('Apos', 'Apos', "possession")
        call Add('Aprg', 'Aprg', "purge")
        call Add('Aps2', 'Aps2', "possession")
        call Add('Apsh', 'Apsh', "phaseshift")
        call Add('Arai', 'Arai', "raisedead")
        call Add('Arej', 'Arej', "rejuvination")
        call Add('Aren', 'Aren', "renew")
        call Add('Arep', 'Arep', "repair")
        call Add('Arev', 'Arev', "revive")
        call Add('Aroa', 'Aroa', "roar")
        call Add('Aroo', 'Aro1', "root")
        call Add('Arpb', 'Arpb', "replenish")
        call Add('Arpl', 'Arpl', "replenishlife")
        call Add('Arpm', 'Arpm', "replenishmana")
        call Add('Arst', 'Arst', "restoration")
        call Add('Asac', 'Asac', "sacrifice")
        call Add('Asds', 'Asds', "selfdestruct")
        call Add('Ashm', 'Ashm', "ambush")
        call Add('Aslo', 'Aslo', "slow")
        call Add('Aspl', 'Aspl', "spiritlink")
        call Add('Asps', 'Asps', "spellsteal")
        call Add('Asta', 'Asta', "stasistrap")
        call Add('Astd', 'Astd', "standdown")
        call Add('Astn', 'Astn', "stoneform")
        call Add('Atau', 'Atau', "taunt")
        call Add('Auco', 'Auco', "unstableconcoction")
        call Add('Auhf', 'Auhf', "unholyfrenzy")
        call Add('Auns', 'Auns', "unsummon")
        call Add('Avng', 'Avng', "Vengeance")
        call Add('Aweb', 'Aweb', "web")
        call Add('Awha', 'Awha', "harvest")
        call Next()
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
