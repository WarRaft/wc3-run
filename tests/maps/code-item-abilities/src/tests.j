// What each item that's used is used with (nothing, a point, a unit of
// one's own, an enemy, a building), what's told of it: what no table of the
// game's says; for wc3-rs's Console (editor/src/item-orders.txt). The items
// are put in by tests/maps/items.py, which reads what it tells too.

library CodeItemAbilities initializer Start

    globals
        private constant integer PLACES = 6
        private constant integer WAYS = 6
        private framehandle step = null
        private framehandle array logs
        private string array said
        private integer array items
        private integer n = 0
        private integer from = 0
        private integer way = 0
        private unit array by
        private unit array on
        private item array thing
        private trigger told = CreateTrigger()
        private timer clock = CreateTimer()
    endglobals

    private function Add takes integer id returns nothing
        set items[n] = id
        set n = n + 1
    endfunction

    private function Items takes nothing returns nothing
        // <items>
        call Add('tkno') // AIlm
        call Add('desc') // AEbl
        call Add('fgdg') // AIfs
        call Add('infs') // AUin
        call Add('sand') // AIan
        call Add('srrc') // AIrs
        call Add('ssil') // ANsi
        call Add('sres') // AIra
        call Add('pdiv') // AHds
        call Add('pres') // AIre
        call Add('crys') // AIta
        call Add('whwd') // Ahwd
        call Add('wcyc') // Acyc
        call Add('hlst') // AIhe Arel
        call Add('mnst') // AIma AIrm
        call Add('pghe') // AIhe
        call Add('pgma') // AIma
        call Add('pnvu') // AIvu
        call Add('sror') // Aroa
        call Add('woms') // Aste
        call Add('rej3') // AIrg
        call Add('will') // AIil
        call Add('wlsd') // Alsh
        call Add('wswd') // Aeye
        call Add('tdx2') // AIam
        call Add('texp') // AIem
        call Add('tin2') // AIim
        call Add('tpow') // AIxm
        call Add('tst2') // AIsm
        call Add('manh') // AImi
        call Add('pomn') // AIrv
        call Add('wshs') // Ashs
        call Add('dsum') // AUds
        call Add('tret') // Aret
        call Add('tgrh') // AIbl
        call Add('stel') // AHmt
        call Add('wneg') // AIdi
        call Add('wneu') // AIdc
        call Add('shea') // AIha
        call Add('sman') // AImr
        call Add('pspd') // AIsp
        call Add('dust') // AItb
        call Add('pinv') // AIvi
        call Add('spro') // AIda
        call Add('moon') // AIct
        call Add('shas') // AIsa
        call Add('skul') // Ablp
        call Add('mcri') // Amec
        call Add('rnec') // AIrd
        call Add('fgun') // AIfa
        call Add('lure') // AImo
        call Add('amrc') // AIrt
        call Add('ccmd') // AIco
        call Add('gobm') // AIpm
        call Add('gsou') // AIso
        call Add('pams') // Aami
        call Add('sbok') // Aspb
        call Add('spre') // ANpr
        call Add('sfog') // Aclf
        call Add('shtm') // Aprg
        call Add('stre') // ACad
        call Add('hbth') // Absk AIab AIab
        call Add('gvsm') // Acmg AIab
        call Add('crdt') // ANfd AIml AImm
        call Add('tmsc') // AUdp AImm
        call Add('thdm') // AOcl
        call Add('cosl') // AHre
        call Add('rots') // ANwm AIab
        call Add('axas') // AIsh AOae
        call Add('schl') // AHhb Aoar
        call Add('gold') // AIgo
        call Add('lmbr') // AIlu
        call Add('gfor') // AIgl
        call Add('rspl') // Aspl
        call Add('rsps') // ANse
        call Add('rreb') // AIrb
        call Add('silk') // AIwb
        call Add('vamp') // AIpv
        call Add('ssan') // ANsa
        // </items>
    endfunction

    private function Log takes integer i, string s returns nothing
        set said[i] = said[i] + s
        call BlzFrameSetText(logs[i], said[i])
    endfunction

    private function Told takes nothing returns nothing
        local integer e = GetHandleId(GetTriggerEventId())
        local integer p = 0
        local string s
        loop
            exitwhen p == PLACES
            if by[p] == GetTriggerUnit() and from + p < n then
                set s = " " + I2S(e) + "@" + R2SW(TimerGetElapsed(clock), 0, 2)
                if e > 271 then
                    if GetSpellTargetUnit() == by[p] then
                        set s = s + "S"
                    elseif GetSpellTargetUnit() != null then
                        set s = s + "U"
                    elseif GetSpellTargetX() != 0 then
                        set s = s + "P"
                    endif
                    if e == 272 then
                        set s = s + "a" + I2S(GetSpellAbilityId())
                    endif
                endif
                call Log(from + p, s)
                return
            endif
            set p = p + 1
        endloop
    endfunction

    private function Try takes nothing returns nothing
        local integer p = 0
        local real x
        local real y
        local boolean took
        local string s
        loop
            exitwhen p == PLACES or from + p == n
            set x = -1500 + 1400 * ModuloInteger(p, 3)
            set y = -1200 + 2000 * (p / 3)
            call RemoveUnit(by[p])
            call RemoveUnit(on[p])
            call RemoveItem(thing[p])
            set by[p] = CreateUnit(Player(0), 'Hpal', x, y, 0)
            call SetHeroLevel(by[p], 5, false)
            call SetUnitState(by[p], UNIT_STATE_LIFE, 300)
            call SetUnitState(by[p], UNIT_STATE_MANA, 150)
            set on[p] = null
            if way == 2 then
                set on[p] = CreateUnit(Player(0), 'hfoo', x + 200, y, 0)
            elseif way == 3 then
                set on[p] = CreateUnit(Player(1), 'hfoo', x + 200, y, 0)
                call PauseUnit(on[p], true)
            elseif way == 4 then
                set on[p] = CreateUnit(Player(0), 'hhou', x + 300, y, 0)
            elseif way == 5 then
                set on[p] = CreateUnit(Player(1), 'Hamg', x + 200, y, 0)
                call PauseUnit(on[p], true)
                call SetUnitState(on[p], UNIT_STATE_LIFE, 30)
            endif
            if on[p] != null then
                call SetWidgetLife(on[p], GetWidgetLife(on[p]) / 2)
            endif
            set thing[p] = UnitAddItemById(by[p], items[from + p])
            set p = p + 1
        endloop
        call TimerStart(clock, 1000, false, null)
        set p = 0
        loop
            exitwhen p == PLACES or from + p == n
            call Log(from + p, " " + SubString("IPTEBH", way, way + 1) + "[")
            if way == 0 then
                set took = UnitUseItem(by[p], thing[p])
            elseif way == 1 then
                set took = UnitUseItemPoint(by[p], thing[p], GetUnitX(by[p]) + 200, GetUnitY(by[p]))
            else
                set took = UnitUseItemTarget(by[p], thing[p], on[p])
            endif
            if took then
                call Log(from + p, "|1")
            else
                call Log(from + p, "|0")
            endif
            set p = p + 1
        endloop
    endfunction

    private function Next takes nothing returns nothing
        local integer p = 0
        loop
            exitwhen p == PLACES or from + p == n
            call Log(from + p, "]c" + I2S(GetItemCharges(thing[p])))
            set p = p + 1
        endloop
        set way = way + 1
        if way == WAYS then
            set way = 0
            set from = from + PLACES
            call BlzFrameSetText(step, "items " + I2S(from))
        endif
        if from >= n then
            call BlzFrameSetText(step, "end")
            call PauseTimer(GetExpiredTimer())
            return
        endif
        call Try()
    endfunction

    private function Make takes nothing returns nothing
        local integer i = 0
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetText(step, "items 0")
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call Items()
        loop
            exitwhen i == n
            set logs[i] = BlzCreateFrameByType("TEXT", "CodeTold" + I2S(i), BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(logs[i], FRAMEPOINT_TOPLEFT, 0.06, 0.55 - 0.006 * i)
            call BlzFrameSetScale(logs[i], 0.4)
            call BlzFrameSetEnable(logs[i], false)
            set said[i] = I2S(items[i])
            set i = i + 1
        endloop
        call SetPlayerAlliance(Player(0), Player(1), ALLIANCE_PASSIVE, false)
        call SetPlayerAlliance(Player(1), Player(0), ALLIANCE_PASSIVE, false)
        call FogEnable(false)
        call FogMaskEnable(false)
        call TriggerAddAction(told, function Told)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_USE_ITEM)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_CHANNEL)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_CAST)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_EFFECT)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_FINISH)
        call TriggerRegisterAnyUnitEventBJ(told, EVENT_PLAYER_UNIT_SPELL_ENDCAST)
        call Try()
        call TimerStart(CreateTimer(), 2, true, function Next)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
