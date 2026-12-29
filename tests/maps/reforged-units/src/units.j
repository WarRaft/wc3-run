// What Reforged's natives of units and players give, a line each, to
// Logs\wc3run-reforged-units.txt at 12 s: run on ours and on UjAPI, the
// lines compared. At 9 s it saves itself: loaded, it writes the same
// lines, what's asked again after the save among them. At 15 s the game
// ends: its replay does it all once more (tests/maps/reforged.sh).
library ReforgedUnits initializer Init requires ReforgedAnimations, ReforgedAttack

    globals
        private unit foot
        private unit hero
        private unit stopped
        private unit timed
        private unit kept
        private unit altar
        private unit dead
        private real died = 0.0
        public real since = 0.0
    endglobals

    private function SayI takes string what, integer value returns nothing
        call Say(what, I2S(value))
    endfunction

    private function SayR takes string what, real value returns nothing
        call Say(what, R2S(value))
    endfunction

    private function SayB takes string what, boolean value returns nothing
        if value then
            call Say(what, "true")
        else
            call Say(what, "false")
        endif
    endfunction

    private function Life takes string what, unit u returns nothing
        call Say(what, R2S(GetUnitState(u, UNIT_STATE_LIFE)) + " of " + R2S(GetUnitState(u, UNIT_STATE_MAX_LIFE)) + " " + I2S(BlzGetUnitMaxHP(u)))
    endfunction

    private function Mana takes string what, unit u returns nothing
        call Say(what, R2S(GetUnitState(u, UNIT_STATE_MANA)) + " of " + R2S(GetUnitState(u, UNIT_STATE_MAX_MANA)) + " " + I2S(BlzGetUnitMaxMana(u)))
    endfunction

    private function Weapon takes string what, unit u, integer i returns nothing
        call Say(what, I2S(BlzGetUnitBaseDamage(u, i)) + " + " + I2S(BlzGetUnitDiceNumber(u, i)) + " d " + I2S(BlzGetUnitDiceSides(u, i)) + ", " + R2S(BlzGetUnitAttackCooldown(u, i)))
    endfunction

    private function Stats takes nothing returns nothing
        local unit none = null
        local unit mortar = CreateUnit(Player(0), 'hmtm', 600.0, 0.0, 0.0)
        local unit peasant = CreateUnit(Player(0), 'hpea', 700.0, 0.0, 0.0)
        local unit giant = CreateUnit(Player(0), 'emtg', 900.0, 0.0, 0.0)
        local unit camp = CreateUnit(Player(15), 'ncb0', -900.0, -900.0, 0.0)
        call Life("a footman's life", foot)
        call BlzSetUnitMaxHP(foot, 1000)
        call Life("1000 at most", foot)
        call SetWidgetLife(foot, 900.0)
        call BlzSetUnitMaxHP(foot, 500)
        call Life("500 at most", foot)
        call Life("a hero's", hero)
        call BlzSetUnitMaxHP(hero, 1000)
        call SetHeroStr(hero, GetHeroStr(hero, false) + 10, true)
        call Life("1000 at most, 10 of strength more", hero)
        call Mana("a hero's mana", hero)
        call BlzSetUnitMaxMana(hero, 700)
        call Mana("700 at most", hero)
        call Mana("a footman's", foot)
        call BlzSetUnitMaxMana(foot, 50)
        call SetUnitState(foot, UNIT_STATE_MANA, 40.0)
        call Mana("50 at most", foot)
        call SayI("nobody's life", BlzGetUnitMaxHP(none))
        call SayR("a footman's armour", BlzGetUnitArmor(foot))
        call SayR("a hero's", BlzGetUnitArmor(hero))
        call BlzSetUnitArmor(foot, 12.5)
        call SayR("set 12.5", BlzGetUnitArmor(foot))
        call BlzSetUnitArmor(foot, -3.0)
        call SayR("set -3", BlzGetUnitArmor(foot))
        call SetHeroAgi(hero, GetHeroAgi(hero, false) + 10, true)
        call SayR("a hero's, 10 of agility more", BlzGetUnitArmor(hero))
        call BlzSetUnitArmor(hero, 1.0)
        call SetHeroAgi(hero, GetHeroAgi(hero, false) + 10, true)
        call SayR("set 1, 10 more", BlzGetUnitArmor(hero))
        call SayR("nobody's", BlzGetUnitArmor(none))
        call Weapon("a footman's weapon", foot, 0)
        call Weapon("his second", foot, 1)
        call Weapon("a mortar's", mortar, 0)
        call Weapon("its second", mortar, 1)
        call Weapon("a hero's", hero, 0)
        call BlzSetUnitBaseDamage(foot, 100, 0)
        call BlzSetUnitDiceNumber(foot, 3, 0)
        call BlzSetUnitDiceSides(foot, 7, 0)
        call BlzSetUnitAttackCooldown(foot, 0.5, 0)
        call Weapon("a footman's set", foot, 0)
        call Weapon("nobody's", none, 0)
        call SayR("a peasant's size", BlzGetUnitCollisionSize(peasant))
        call SayR("a footman's", BlzGetUnitCollisionSize(foot))
        call SayR("a mountain giant's", BlzGetUnitCollisionSize(giant))
        call SayR("a building's", BlzGetUnitCollisionSize(camp))
        call SayR("nobody's", BlzGetUnitCollisionSize(none))
        call SayR("a building's height, 200 its occluder's", BlzGetUnitZ(camp))
        call RemoveUnit(camp)
        set camp = null
        call RemoveUnit(mortar)
        call RemoveUnit(peasant)
        call RemoveUnit(giant)
        set mortar = null
        set peasant = null
        set giant = null
    endfunction

    private function Is takes nothing returns nothing
        local unit none = null
        local unit u = CreateUnit(Player(0), 'hfoo', 600.0, 300.0, 0.0)
        local unit shop = CreateUnit(Player(15), 'ngme', -900.0, 900.0, 0.0)
        local unit locust = CreateUnit(Player(0), 'hfoo', 700.0, 300.0, 0.0)
        call SayB("invulnerable", BlzIsUnitInvulnerable(u))
        call SetUnitInvulnerable(u, true)
        call SayB("made so", BlzIsUnitInvulnerable(u))
        call SetUnitInvulnerable(u, false)
        call SayB("made not", BlzIsUnitInvulnerable(u))
        call SayB("a shop", BlzIsUnitInvulnerable(shop))
        call SayB("nobody", BlzIsUnitInvulnerable(none))
        call SayB("selectable", BlzIsUnitSelectable(u))
        call SayB("a shop", BlzIsUnitSelectable(shop))
        call UnitAddAbility(locust, 'Aloc')
        call SayB("a locust", BlzIsUnitSelectable(locust))
        call ShowUnit(u, false)
        call SayB("hidden", BlzIsUnitSelectable(u))
        call ShowUnit(u, true)
        call SayB("shown", BlzIsUnitSelectable(u))
        call SayR("height", BlzGetUnitZ(u))
        call UnitAddAbility(u, 'Amrf')
        call SetUnitFlyHeight(u, 150.0, 0.0)
        call SayR("150 up", BlzGetUnitZ(u))
        call SayB("alive", GetWidgetLife(u) > 0.405)
        call SayR("the same", BlzGetLocalUnitZ(u))
        call SayR("nobody's", BlzGetUnitZ(none))
        call SetUnitFacing(u, 0.0)
        call BlzSetUnitFacingEx(u, 135.0)
        call SayR("turned", GetUnitFacing(u))
        call BlzSetUnitFacingEx(u, -45.0)
        call SayR("to -45", GetUnitFacing(u))
        call BlzSetUnitFacingEx(none, 1.0)
        call KillUnit(u)
        call SayB("dead: invulnerable", BlzIsUnitInvulnerable(u))
        call SayB("dead: selectable", BlzIsUnitSelectable(u))
        call Life("dead", u)
        call RemoveUnit(u)
        call SayI("removed", BlzGetUnitMaxHP(u))
        call SayR("removed: height", BlzGetUnitZ(u))
        call RemoveUnit(locust)
        call RemoveUnit(shop)
        set u = null
        set shop = null
        set locust = null
    endfunction

    private function Names takes nothing returns nothing
        local unit other = CreateUnit(Player(0), 'hfoo', 800.0, 300.0, 0.0)
        call Say("a footman", GetUnitName(foot))
        call BlzSetUnitName(foot, "Uther's guard")
        call Say("named", GetUnitName(foot))
        call Say("another", GetUnitName(other))
        call Say("the type", GetObjectName('hfoo'))
        call BlzSetHeroProperName(foot, "Nobody")
        call Say("no hero's own", GetHeroProperName(foot))
        call BlzSetHeroProperName(hero, "Arthas")
        call Say("a hero's own", GetHeroProperName(hero))
        call Say("his class", GetUnitName(hero))
        call BlzSetUnitName(hero, "Prince")
        call Say("his class named", GetUnitName(hero))
        call BlzSetUnitName(null, "x")
        call BlzShowUnitTeamGlow(hero, false)
        call BlzShowUnitTeamGlow(null, false)
        call SetUnitColor(hero, PLAYER_COLOR_RED)
        call RemoveUnit(other)
        set other = null
    endfunction

    private function Players takes nothing returns nothing
        local force f = CreateForce()
        local player p = Player(0)
        local integer blades = 'Rhme'
        local unit u
        local unit hall
        call ForceAddPlayer(f, p)
        call SayB("in the force", BlzForceHasPlayer(f, p))
        call SayB("not in it", BlzForceHasPlayer(f, Player(1)))
        call SayB("no player", BlzForceHasPlayer(f, null))
        call SayB("no force", BlzForceHasPlayer(null, p))
        call DestroyForce(f)
        call SetPlayerTechResearched(p, blades, 3)
        set u = CreateUnit(p, 'hfoo', 900.0, 300.0, 0.0)
        call SayI("blades", GetPlayerTechCount(p, blades, true))
        call Weapon("a footman's with them", u, 0)
        call BlzDecPlayerTechResearched(p, blades, -1)
        call SayI("-1 less", GetPlayerTechCount(p, blades, true))
        call BlzDecPlayerTechResearched(p, blades, 1)
        call SayI("1 less", GetPlayerTechCount(p, blades, true))
        call Weapon("his", u, 0)
        call RemoveUnit(u)
        set u = CreateUnit(p, 'hfoo', 900.0, 300.0, 0.0)
        call Weapon("a new one's", u, 0)
        call BlzDecPlayerTechResearched(p, blades, 5)
        call SayI("5 less", GetPlayerTechCount(p, blades, true))
        call Weapon("his", u, 0)
        call SetPlayerTechResearched(p, blades, 2)
        call SayI("set 2 again", GetPlayerTechCount(p, blades, true))
        call Weapon("his", u, 0)
        call BlzDecPlayerTechResearched(p, blades, 2)
        call RemoveUnit(u)
        call SayI("halls", BlzGetPlayerTownHallCount(p))
        set hall = CreateUnit(p, 'htow', -1500.0, 1500.0, 0.0)
        call SayI("a town hall", BlzGetPlayerTownHallCount(p))
        set u = CreateUnit(p, 'hcas', -1500.0, 700.0, 0.0)
        call SayI("and a castle", BlzGetPlayerTownHallCount(p))
        call SayI("nobody's", BlzGetPlayerTownHallCount(null))
        call RemoveUnit(u)
        call RemoveUnit(hall)
        call SayI("none", BlzGetPlayerTownHallCount(p))
        call SayR("revival", GetPlayerHandicapReviveTime(p))
        call SetPlayerHandicapReviveTime(p, 0.1)
        call SayR("a tenth", GetPlayerHandicapReviveTime(p))
        call SayR("nobody's", GetPlayerHandicapReviveTime(null))
        set f = null
        set p = null
        set u = null
        set hall = null
    endfunction

    private function Clock takes nothing returns nothing
        set died = died + 0.1
    endfunction

    private function OnRevived takes nothing returns nothing
        call Say("revived after, s", I2S(R2I(died + 0.5)))
    endfunction

    // Begun at 1 s, seen later.
    private function Slow takes nothing returns nothing
        local trigger t = CreateTrigger()
        set stopped = CreateUnit(Player(0), 'hfoo', 0.0, -600.0, 0.0)
        call BlzPauseUnitEx(stopped, true)
        call IssuePointOrder(stopped, "move", 900.0, -600.0)
        call SayB("stopped: paused", IsUnitPaused(stopped))
        call BlzPauseUnitEx(null, true)
        set timed = CreateUnit(Player(0), 'hwat', 0.0, -900.0, 0.0)
        call UnitApplyTimedLife(timed, 'BHwe', 2.0)
        call BlzUnitCancelTimedLife(timed)
        call SayR("timed", GetUnitState(timed, UNIT_STATE_LIFE))
        call BlzUnitCancelTimedLife(foot)
        call BlzUnitCancelTimedLife(null)
        call SetPlayerState(Player(1), PLAYER_STATE_RESOURCE_GOLD, 5000)
        call SetPlayerState(Player(1), PLAYER_STATE_RESOURCE_LUMBER, 5000)
        call SetPlayerState(Player(1), PLAYER_STATE_FOOD_CAP_CEILING, 100)
        call SetPlayerState(Player(1), PLAYER_STATE_RESOURCE_FOOD_CAP, 100)
        call SayI("food", GetPlayerState(Player(1), PLAYER_STATE_RESOURCE_FOOD_CAP))
        set altar = CreateUnit(Player(1), 'halt', -1500.0, -1500.0, 0.0)
        set dead = CreateUnit(Player(1), 'Hamg', -1000.0, -1500.0, 0.0)
        call TriggerRegisterPlayerUnitEvent(t, Player(1), EVENT_PLAYER_HERO_REVIVE_FINISH, null)
        call TriggerAddAction(t, function OnRevived)
        call SetPlayerHandicapReviveTime(Player(1), 0.1)
        call KillUnit(dead)
        set t = null
    endfunction

    private function Revive takes nothing returns nothing
        set ReforgedUnits_since = ReforgedUnits_since + 0.5
        if IssueTargetOrder(altar, "revive", dead) then
            call DisableTrigger(GetTriggeringTrigger())
            call Say("revive", "ordered at " + R2S(ReforgedUnits_since))
            call TimerStart(CreateTimer(), 0.1, true, function Clock)
        endif
    endfunction

    private function Moved takes nothing returns nothing
        call ReforgedAttack_Reset()
        call SayI("stopped: went", R2I(GetUnitX(stopped) + 0.5))
        call BlzPauseUnitEx(stopped, false)
        call IssuePointOrder(stopped, "move", 900.0, -600.0)
        call SayB("its time is out", IsUnitType(timed, UNIT_TYPE_DEAD))
    endfunction

    private function Gone takes nothing returns nothing
        call ReforgedAttack_End()
        call SayB("let go: went", GetUnitX(stopped) > 200.0)
        call SayB("its time was out", IsUnitType(timed, UNIT_TYPE_DEAD))
    endfunction

    // Asked before the save's game is written and after it's loaded.
    private function Again takes string when returns nothing
        call Say(when, GetUnitName(kept) + ", " + GetHeroProperName(kept) + ", " + I2S(BlzGetUnitMaxHP(kept)) + ", " + R2S(BlzGetUnitArmor(kept)))
        call Weapon(when, kept, 0)
        call SayR(when, GetPlayerHandicapReviveTime(Player(0)))
    endfunction

    private function Run takes nothing returns nothing
        set foot = CreateUnit(Player(0), 'hfoo', 0.0, 0.0, 0.0)
        set hero = CreateUnit(Player(0), 'Hpal', 200.0, 0.0, 0.0)
        call Stats()
        call Is()
        call Names()
        call ReforgedAnimations_Run(foot, hero)
        call Players()
        call Slow()
        call ReforgedAttack_Begin()
    endfunction

    private function Save takes nothing returns nothing
        set kept = CreateUnit(Player(0), 'Hpal', 300.0, 900.0, 0.0)
        call BlzSetUnitName(kept, "Warden")
        call BlzSetHeroProperName(kept, "Kept")
        call BlzSetUnitMaxHP(kept, 1234)
        call BlzSetUnitArmor(kept, 7.5)
        call BlzSetUnitBaseDamage(kept, 55, 0)
        call BlzSetUnitDiceNumber(kept, 4, 0)
        call BlzSetUnitDiceSides(kept, 9, 0)
        call BlzSetUnitAttackCooldown(kept, 0.75, 0)
        call BlzShowUnitTeamGlow(kept, false)
        call Again("before the save")
        call SaveGame("reforged-units.w3z")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Again("after the save")
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-units.txt")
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

    private function Every takes real time, code f returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterTimerEvent(t, time, true)
        call TriggerAddAction(t, f)
        set t = null
    endfunction

    private function Init takes nothing returns nothing
        call At(0.0, function Run)
        call Every(0.5, function Revive)
        call At(4.0, function Moved)
        call At(6.0, function Gone)
        call At(9.0, function Save)
        call At(12.0, function Write)
        call At(15.0, function End)
    endfunction

endlibrary
