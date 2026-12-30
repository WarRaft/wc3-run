// Reforged's natives of abilities, against UjAPI's.
library ReforgedAbilities initializer Init requires ReforgedLines, ReforgedShare

    globals
        private unit pal
        private unit clap
        private unit demon
        private unit priest
        private unit hurt
        private unit show
        private unit free
        private unit enemy
        private unit kept
        private ability burn
        private real mana
    endglobals

    private function SayI takes string what, integer value returns nothing
        call Say(what, I2S(value))
    endfunction

    private function SayR takes string what, real value returns nothing
        call Say(what, R2SW(value, 1, 1))
    endfunction

    private function SayB takes string what, boolean value returns nothing
        if value then
            call Say(what, "yes")
        else
            call Say(what, "no")
        endif
    endfunction

    // A rawcode as it's written.
    private function Id takes integer id returns string
        local string all = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~"
        local string s = ""
        local integer c
        if id == 0 then
            return "none"
        endif
        loop
            exitwhen id <= 0
            set c = id - id / 256 * 256 - 32
            set s = SubString(all, c, c + 1) + s
            set id = id / 256
        endloop
        return s
    endfunction

    private function Hero takes integer id, real x, real y returns unit
        local unit u = CreateUnit(Player(0), id, x, y, 0.0)
        call SetHeroLevel(u, 10, false)
        call SetUnitState(u, UNIT_STATE_MANA, GetUnitState(u, UNIT_STATE_MAX_MANA))
        return u
    endfunction

    private function Costs takes string what, unit u, integer id returns nothing
        call Say(what, I2S(BlzGetUnitAbilityManaCost(u, id, 0)) + " " + I2S(BlzGetUnitAbilityManaCost(u, id, 1)) + " " + I2S(BlzGetUnitAbilityManaCost(u, id, 2)) + ", " + R2SW(BlzGetUnitAbilityCooldown(u, id, 0), 1, 1) + " " + R2SW(BlzGetUnitAbilityCooldown(u, id, 1), 1, 1) + " " + R2SW(BlzGetUnitAbilityCooldown(u, id, 2), 1, 1))
    endfunction

    private function Left takes string what, unit u, integer id returns nothing
        call SayR(what, BlzGetUnitAbilityCooldownRemaining(u, id))
    endfunction

    // Cast, what it took.
    private function Cast takes string what, unit u, integer id, string order returns nothing
        local real was = GetUnitState(u, UNIT_STATE_MANA)
        call SayB(what + ": ordered", IssueImmediateOrder(u, order))
        call SayI(what + ": took", R2I(was - GetUnitState(u, UNIT_STATE_MANA) + 0.5))
        call Left(what + ": left", u, id)
    endfunction

    private function Types takes nothing returns nothing
        local integer i = -1
        loop
            exitwhen i > 4
            call Say("divine shield's " + I2S(i), I2S(BlzGetAbilityManaCost('AHds', i)) + ", " + R2SW(BlzGetAbilityCooldown('AHds', i), 1, 1))
            set i = i + 1
        endloop
        call SayI("no such: cost", BlzGetAbilityManaCost('zzzz', 0))
        call SayR("no such: cooldown", BlzGetAbilityCooldown('zzzz', 0))
        call SayI("0: cost", BlzGetAbilityManaCost(0, 0))
        call SayI("a unit's id: cost", BlzGetAbilityManaCost('hfoo', 0))
    endfunction

    private function Handles takes nothing returns nothing
        local unit u = Hero('Hpal', 600.0, 600.0)
        local ability a
        local integer i = 0
        call SelectHeroSkill(u, 'AHds')
        call SelectHeroSkill(u, 'AHad')
        loop
            exitwhen i > 9
            call Say("a paladin's " + I2S(i), Id(BlzGetAbilityId(BlzGetUnitAbilityByIndex(u, i))))
            set i = i + 1
        endloop
        call SayB("-1", BlzGetUnitAbilityByIndex(u, -1) == null)
        call SayB("1000", BlzGetUnitAbilityByIndex(u, 1000) == null)
        call UnitAddAbility(u, 'Aroa')
        call Say("the last added", Id(BlzGetAbilityId(BlzGetUnitAbilityByIndex(u, 0))))
        set a = BlzGetUnitAbility(u, 'Aroa')
        call Say("by its id", Id(BlzGetAbilityId(a)))
        call SayB("the same handle", a == BlzGetUnitAbility(u, 'Aroa') and a == BlzGetUnitAbilityByIndex(u, 0))
        call UnitRemoveAbility(u, 'Aroa')
        call Say("removed", Id(BlzGetAbilityId(a)))
        call SayB("removed: none", BlzGetUnitAbility(u, 'Aroa') == null)
        call SayB("no such", BlzGetUnitAbility(u, 'zzzz') == null)
        call SayB("0", BlzGetUnitAbility(u, 0) == null)
        call SayB("nobody's", BlzGetUnitAbility(null, 'AHds') == null and BlzGetUnitAbilityByIndex(null, 0) == null)
        call Say("null", Id(BlzGetAbilityId(null)))
        set a = BlzGetUnitAbility(u, 'AHds')
        call RemoveUnit(u)
        call Say("the unit removed", Id(BlzGetAbilityId(a)))
        set a = null
        set u = null
    endfunction

    private function ItemHas takes string what, item it returns nothing
        call Say(what, Id(BlzGetAbilityId(BlzGetItemAbilityByIndex(it, 0))) + " " + Id(BlzGetAbilityId(BlzGetItemAbilityByIndex(it, 1))) + " " + Id(BlzGetAbilityId(BlzGetItemAbilityByIndex(it, 2))) + " " + Id(BlzGetAbilityId(BlzGetItemAbilityByIndex(it, 3))))
    endfunction

    private function Items takes nothing returns nothing
        local unit u = Hero('Hpal', 600.0, 900.0)
        local item it = CreateItem('bgst', 600.0, 900.0)
        local integer strength = GetHeroStr(u, true)
        call ItemHas("on the ground", it)
        call SayB("on the ground: added", BlzItemAddAbility(it, 'AId5'))
        call ItemHas("on the ground: has", it)
        call SayB("on the ground: removed", BlzItemRemoveAbility(it, 'AId5'))
        call UnitAddItem(u, it)
        call SayI("carried: strength", GetHeroStr(u, true) - strength)
        call ItemHas("carried", it)
        call Say("carried: by its id", Id(BlzGetAbilityId(BlzGetItemAbility(it, 'AIs6'))))
        call SayB("carried: added", BlzItemAddAbility(it, 'AId5'))
        call SayB("carried: added again", BlzItemAddAbility(it, 'AId5'))
        call ItemHas("carried: has", it)
        call SayI("the unit's", GetUnitAbilityLevel(u, 'AId5'))
        call BlzItemAddAbility(it, 'AIa6')
        call BlzItemAddAbility(it, 'AIi6')
        call SayB("carried: a fifth added", BlzItemAddAbility(it, 'AIl1'))
        call ItemHas("carried: full", it)
        call SayB("carried: no such added", BlzItemAddAbility(it, 'zzzz'))
        call SayB("carried: removed", BlzItemRemoveAbility(it, 'AIs6'))
        call SayB("carried: removed again", BlzItemRemoveAbility(it, 'AIs6'))
        call ItemHas("carried: left", it)
        call SayI("carried: strength without", GetHeroStr(u, true) - strength)
        call UnitRemoveItem(u, it)
        call ItemHas("dropped", it)
        call SayI("the unit's, dropped", GetUnitAbilityLevel(u, 'AId5'))
        call UnitAddItem(u, it)
        call ItemHas("taken again", it)
        call SayI("taken again: strength", GetHeroStr(u, true) - strength)
        call SayB("no item", BlzItemAddAbility(null, 'AId5') or BlzItemRemoveAbility(null, 'AId5') or BlzGetItemAbility(null, 'AId5') != null)
        call RemoveUnit(u)
        set u = null
        set it = null
    endfunction

    private function Sets takes nothing returns nothing
        set pal = Hero('Hpal', 0.0, 0.0)
        call SelectHeroSkill(pal, 'AHds')
        call Costs("divine shield", pal, 'AHds')
        call SayI("a level under", BlzGetUnitAbilityManaCost(pal, 'AHds', -1))
        call SayI("a level over", BlzGetUnitAbilityManaCost(pal, 'AHds', 50))
        call SayR("a level over: cooldown", BlzGetUnitAbilityCooldown(pal, 'AHds', 50))
        call BlzSetUnitAbilityManaCost(pal, 'AHds', 0, 100)
        call BlzSetUnitAbilityCooldown(pal, 'AHds', 0, 8.0)
        call BlzSetUnitAbilityManaCost(pal, 'AHds', 1, 7)
        call BlzSetUnitAbilityManaCost(pal, 'AHds', 50, 7)
        call BlzSetUnitAbilityCooldown(pal, 'AHds', -1, 7.0)
        call BlzSetUnitAbilityManaCost(null, 'AHds', 0, 7)
        call BlzSetUnitAbilityManaCost(pal, 'zzzz', 0, 7)
        call BlzSetUnitAbilityCooldown(null, 'AHds', 0, 7.0)
        call Costs("divine shield, set", pal, 'AHds')
        call SayI("its type's", BlzGetAbilityManaCost('AHds', 0))
        call SayI("none such of the unit", BlzGetUnitAbilityManaCost(pal, 'AHtc', 0))
        set free = Hero('Hpal', 300.0, 0.0)
        call SelectHeroSkill(free, 'AHds')
        call BlzSetUnitAbilityManaCost(free, 'AHds', 0, 100)
        // Each level its own.
        set clap = Hero('Hmkg', 900.0, 0.0)
        call SelectHeroSkill(clap, 'AHtc')
        call BlzSetUnitAbilityManaCost(clap, 'AHtc', 1, 33)
        call BlzSetUnitAbilityCooldown(clap, 'AHtc', 1, 3.0)
        call IncUnitAbilityLevel(clap, 'AHtc')
        // Another shape.
        set demon = Hero('Edem', 0.0, 900.0)
        call SelectHeroSkill(demon, 'AEmb')
        call SelectHeroSkill(demon, 'AEme')
        call BlzSetUnitAbilityManaCost(demon, 'AEmb', 0, 11)
        call BlzSetUnitAbilityManaCost(demon, 'AEme', 0, 12)
        call BlzUnitHideAbility(demon, 'AEmb', true)
        set burn = BlzGetUnitAbility(demon, 'AEmb')
        // Cast by itself, too dear.
        set priest = CreateUnit(Player(0), 'hmpr', -900.0, 0.0, 0.0)
        call SetUnitState(priest, UNIT_STATE_MANA, 100.0)
        set hurt = CreateUnit(Player(0), 'hrif', -900.0, 150.0, 0.0)
        call SetUnitState(hurt, UNIT_STATE_LIFE, 100.0)
        call UnitAddAbility(priest, 'Ahea')
        call IssueImmediateOrder(priest, "healon")
        call BlzSetUnitAbilityManaCost(priest, 'Ahea', 0, 1000)
    endfunction

    // The commands of one that's selected: a shot.
    private function Shown takes nothing returns nothing
        set show = Hero('Hpal', 0.0, -600.0)
        call SelectHeroSkill(show, 'AHhb')
        call SelectHeroSkill(show, 'AHds')
        call SelectHeroSkill(show, 'AHad')
        call SelectHeroSkill(show, 'AHre')
        call UnitAddAbility(show, 'Aroa')
        call UnitAddAbility(show, 'Aprg')
        call BlzStartUnitAbilityCooldown(show, 'AHds', 20.0)
        call BlzUnitDisableAbility(show, 'AHhb', true, false)
        call BlzUnitHideAbility(show, 'AHad', true)
        call BlzUnitDisableAbility(show, 'Aroa', true, true)
        call BlzSetUnitAbilityManaCost(show, 'Aprg', 0, 9999)
        call SelectUnit(show, true)
    endfunction

    private function Orders takes string what, unit u returns nothing
        call SayB(what, IssueImmediateOrder(u, "thunderclap"))
        call IssueImmediateOrder(u, "stop")
        call BlzEndUnitAbilityCooldown(u, 'AHtc')
        call SetUnitState(u, UNIT_STATE_MANA, 500.0)
    endfunction

    private function Off takes nothing returns nothing
        local unit u = Hero('Hmkg', 900.0, 600.0)
        call SelectHeroSkill(u, 'AHtc')
        call SelectHeroSkill(u, 'AHbh')
        call Orders("thunder clap", u)
        call BlzUnitHideAbility(u, 'AHtc', true)
        call Orders("hidden", u)
        call BlzUnitHideAbility(u, 'AHtc', false)
        call BlzUnitDisableAbility(u, 'AHtc', true, false)
        call Orders("disabled", u)
        call SayI("disabled: its level", GetUnitAbilityLevel(u, 'AHtc'))
        call SayB("disabled: found", BlzGetUnitAbility(u, 'AHtc') != null)
        call BlzUnitDisableAbility(u, 'AHtc', false, false)
        call Orders("enabled", u)
        call BlzUnitDisableAbility(u, 'AHtc', true, false)
        call BlzUnitDisableAbility(u, 'AHtc', true, false)
        call BlzUnitDisableAbility(u, 'AHtc', false, false)
        call Orders("disabled twice, enabled once", u)
        call BlzUnitDisableAbility(u, 'AHtc', false, false)
        call Orders("and twice", u)
        call BlzUnitDisableAbility(u, 'AHtc', false, false)
        call BlzUnitDisableAbility(u, 'AHtc', false, false)
        call BlzUnitDisableAbility(u, 'AHtc', true, false)
        call Orders("enabled twice over, disabled once", u)
        call BlzUnitDisableAbility(u, 'AHtc', false, false)
        call BlzUnitDisableAbility(u, 'AHtc', false, true)
        call Orders("only hidden", u)
        call BlzUnitDisableAbility(u, 'AHtc', false, false)
        call BlzStartUnitAbilityCooldown(u, 'AHtc', 20.0)
        call BlzUnitDisableAbility(u, 'AHtc', true, false)
        call Left("disabled: its cooldown", u, 'AHtc')
        call BlzUnitDisableAbility(u, 'AHtc', false, false)
        call Left("enabled: its cooldown", u, 'AHtc')
        call BlzEndUnitAbilityCooldown(u, 'AHtc')
        call Left("ended", u, 'AHtc')
        call BlzUnitDisableAbility(null, 'AHtc', true, true)
        call RemoveUnit(u)
        set u = Hero('Hmkg', 900.0, 600.0)
        call SelectHeroSkill(u, 'AHtc')
        call BlzUnitDisableAbility(u, 'AHtc', true, true)
        call BlzUnitDisableAbility(u, 'AHtc', false, false)
        call Orders("disabled and hidden, then neither", u)
        call SelectHeroSkill(u, 'AHbh')
        call BlzUnitDisableAbility(u, 'zzzz', true, true)
        call BlzUnitHideAbility(null, 'AHtc', true)
        call BlzStartUnitAbilityCooldown(null, 'AHtc', 1.0)
        call BlzEndUnitAbilityCooldown(null, 'AHtc')
        call BlzStartUnitAbilityCooldown(u, 'AHbh', 5.0)
        call Left("a passive's", u, 'AHbh')
        call RemoveUnit(u)
        set u = null
    endfunction

    private function Run takes nothing returns nothing
        call Types()
        call Handles()
        call Items()
        call Sets()
        call Shown()
        call Off()
        call ReforgedShare_Begin()
    endfunction

    private function Casts takes nothing returns nothing
        call Cast("divine shield, 100 and 8 s", pal, 'AHds', "divineshield")
        call Cast("thunder clap's second, 33 and 3 s", clap, 'AHtc', "thunderclap")
        set mana = GetUnitState(demon, UNIT_STATE_MANA)
        call SayB("metamorphosis: ordered", IssueImmediateOrder(demon, "metamorphosis"))
    endfunction

    private function Casted takes nothing returns nothing
        call Left("divine shield, 3 s later", pal, 'AHds')
        call SayB("again: ordered", IssueImmediateOrder(pal, "divineshield"))
        call BlzEndUnitAbilityCooldown(pal, 'AHds')
        call Left("divine shield, ended", pal, 'AHds')
        call SetUnitState(free, UNIT_STATE_MANA, 99.0)
        call SayB("99 of mana: ordered", IssueImmediateOrder(free, "divineshield"))
        call BlzSetUnitAbilityManaCost(free, 'AHds', 0, 0)
        call BlzSetUnitAbilityCooldown(free, 'AHds', 0, -5.0)
        call SetUnitState(free, UNIT_STATE_MANA, 0.0)
        call Cast("for nothing", free, 'AHds', "divineshield")
        call Left("thunder clap, 3 s later", clap, 'AHtc')
        call Say("another shape", GetUnitName(demon) + ", " + Id(GetUnitTypeId(demon)))
        call SayI("another shape: took", R2I((mana - GetUnitState(demon, UNIT_STATE_MANA)) / 10.0 + 0.5) * 10)
        call Costs("another shape: mana burn", demon, 'AEmb')
        call SayB("another shape: the same ability", burn == BlzGetUnitAbility(demon, 'AEmb'))
        call SayB("too dear: healed", GetUnitState(hurt, UNIT_STATE_LIFE) > 115.0)
        call BlzSetUnitAbilityManaCost(priest, 'Ahea', 0, 1)
        call ReforgedShare_Later()
        call ReforgedShare_Seen()
        call ReforgedShare_Auras(false)
    endfunction

    private function Late takes nothing returns nothing
        local unit u = Hero('Hpal', 600.0, 0.0)
        call SelectHeroSkill(u, 'AHds')
        call SetUnitState(u, UNIT_STATE_MANA, 100.0)
        call BlzSetUnitAbilityManaCost(u, 'AHds', 0, -20)
        call Cast("a cost under 0", u, 'AHds', "divineshield")
        call SayI("a cost under 0: the mana", R2I(GetUnitState(u, UNIT_STATE_MANA) + 0.5))
        set u = null
        call SayB("cheap: healed", GetUnitState(hurt, UNIT_STATE_LIFE) > 115.0)
        call ReforgedShare_Seen()
    endfunction

    // Asked before the save's game is written and after it's loaded.
    private function Again takes string when returns nothing
        call Costs(when, kept, 'AHtc')
        call Left(when, kept, 'AHtc')
        call Left(when + ": avatar", kept, 'AHav')
        call SayB(when + ": the stunning blow", IssueTargetOrder(kept, "thunderbolt", enemy))
        call IssueImmediateOrder(kept, "stop")
    endfunction

    private function Save takes nothing returns nothing
        set kept = Hero('Hmkg', 1200.0, -900.0)
        call SelectHeroSkill(kept, 'AHtc')
        call SelectHeroSkill(kept, 'AHtb')
        call SelectHeroSkill(kept, 'AHav')
        call BlzStartUnitAbilityCooldown(kept, 'AHav', 20.0)
        set enemy = CreateUnit(Player(PLAYER_NEUTRAL_AGGRESSIVE), 'hfoo', 1500.0, -900.0, 0.0)
        call PauseUnit(enemy, true)
        call BlzSetUnitAbilityManaCost(kept, 'AHtc', 0, 44)
        call BlzSetUnitAbilityCooldown(kept, 'AHtc', 0, 40.0)
        call BlzUnitDisableAbility(kept, 'AHtb', true, false)
        call BlzUnitDisableAbility(kept, 'AHtb', true, false)
        call Again("before the save")
        call SaveGame("reforged-abilities.w3z")
    endfunction

    private function After takes nothing returns nothing
        call Again("after the save")
        call BlzUnitDisableAbility(kept, 'AHtb', false, false)
        call Again("enabled once")
        call BlzUnitDisableAbility(kept, 'AHtb', false, false)
        call Again("enabled twice")
        set mana = GetUnitState(kept, UNIT_STATE_MANA)
        call SayB("after the save: ordered", IssueImmediateOrder(kept, "thunderclap"))
        call ReforgedShare_Seen()
        call ReforgedShare_Auras(true)
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call SayB("after the save: took about 44", mana - GetUnitState(kept, UNIT_STATE_MANA) > 30.0 and mana - GetUnitState(kept, UNIT_STATE_MANA) <= 45.0)
        call SayB("after the save: about 37 s left", BlzGetUnitAbilityCooldownRemaining(kept, 'AHtc') > 36.0 and BlzGetUnitAbilityCooldownRemaining(kept, 'AHtc') < 39.0)
        call ReforgedShare_Seen()
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-abilities.txt")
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
        call At(1.0, function Casts)
        call At(4.0, function Casted)
        call At(8.0, function Late)
        call At(9.0, function Save)
        call At(12.0, function After)
        call At(15.0, function Write)
        call At(18.0, function End)
    endfunction

endlibrary
