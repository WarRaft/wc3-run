// What Reforged's natives of abilities' texts, icons and places give, a line
// each, to Logs\wc3run-reforged-texts.txt at 10 s: run on ours and on UjAPI,
// the lines compared. At 7 s it saves itself: loaded, it writes the same
// lines, what's asked again after the save among them. At 13 s the game ends:
// its replay does it all once more (tests/maps/reforged.sh). What's seen of
// it: by shots (a script of WC3RUN_SCRIPT): the hero to 6 s, the footman to 9, a
// rifleman whose ability is of the second level after.
library ReforgedTexts initializer Init requires ReforgedLines

    globals
        private unit hero
        private unit foot
        private unit rifle
        private unit barracks
    endglobals

    // A line of a text, however long.
    private function Text takes string what, string value returns nothing
        if value == null then
            call Say(what, "null")
        elseif StringLength(value) > 90 then
            call Say(what, I2S(StringLength(value)) + ": " + SubString(value, 0, 90))
        else
            call Say(what, value)
        endif
    endfunction

    private function Icons takes string what, integer id returns nothing
        call Text(what + ", icon", BlzGetAbilityIcon(id))
        call Text(what + ", activated icon", BlzGetAbilityActivatedIcon(id))
        call Say(what + ", places", I2S(BlzGetAbilityPosX(id)) + " " + I2S(BlzGetAbilityPosY(id)) + ", activated " + I2S(BlzGetAbilityActivatedPosX(id)) + " " + I2S(BlzGetAbilityActivatedPosY(id)))
    endfunction

    private function Level takes string what, integer id, integer level returns nothing
        local string s = what + " at " + I2S(level)
        call Text(s + ", tip", BlzGetAbilityTooltip(id, level))
        call Text(s + ", ubertip", BlzGetAbilityExtendedTooltip(id, level))
        call Text(s + ", activated tip", BlzGetAbilityActivatedTooltip(id, level))
        call Text(s + ", activated ubertip", BlzGetAbilityActivatedExtendedTooltip(id, level))
        call Text(s + ", research tip", BlzGetAbilityResearchTooltip(id, level))
        call Text(s + ", research ubertip", BlzGetAbilityResearchExtendedTooltip(id, level))
    endfunction

    private function Asked takes string what, integer id returns nothing
        call Icons(what, id)
        call Level(what, id, 0)
        call Level(what, id, 1)
    endfunction

    private function Get takes nothing returns nothing
        call Asked("holy light", 'AHhb')
        call Level("holy light", 'AHhb', 2)
        call Level("holy light", 'AHhb', 3)
        call Level("holy light", 'AHhb', 100)
        call Level("holy light", 'AHhb', -1)
        call Asked("own", 'A000')
        call Level("own", 'A000', 2)
        call Asked("defend", 'Adef')
        call Asked("own of a text for three levels", 'A001')
        call Level("own of a text for three levels", 'A001', 2)
        call Asked("inner fire", 'Ainf')
        call Asked("a footman", 'hfoo')
        call Asked("a hero", 'Hpal')
        call Asked("an item", 'ratf')
        call Asked("an upgrade", 'Rhme')
        call Level("an upgrade", 'Rhme', 2)
        call Asked("a buff", 'BHds')
        call Asked("unknown", 'zzzz')
        call Asked("none", 0)
    endfunction

    // One id's set, and got back.
    private function Set takes string what, integer id, integer level returns nothing
        call BlzSetAbilityIcon(id, "ReplaceableTextures\\CommandButtons\\BTNAcorn.blp")
        call BlzSetAbilityActivatedIcon(id, "ReplaceableTextures\\CommandButtons\\BTNChainLightning.blp")
        call BlzSetAbilityPosX(id, 3)
        call BlzSetAbilityPosY(id, 1)
        call BlzSetAbilityActivatedPosX(id, 2)
        call BlzSetAbilityActivatedPosY(id, 0)
        call BlzSetAbilityTooltip(id, what + "'s tip", level)
        call BlzSetAbilityExtendedTooltip(id, what + "'s ubertip, <AHhb,DataA1> and <AHhb,Cool1>.", level)
        call BlzSetAbilityActivatedTooltip(id, what + "'s activated tip", level)
        call BlzSetAbilityActivatedExtendedTooltip(id, what + "'s activated ubertip", level)
        call BlzSetAbilityResearchTooltip(id, what + "'s research tip %d", level)
        call BlzSetAbilityResearchExtendedTooltip(id, what + "'s research ubertip", level)
        call Icons(what + " set at " + I2S(level), id)
        call Level(what + " set at " + I2S(level), id, 0)
        call Level(what + " set at " + I2S(level), id, 1)
        call Level(what + " set at " + I2S(level), id, 2)
    endfunction

    // Nothing of it may crash.
    private function Wrong takes nothing returns nothing
        call BlzSetAbilityIcon('AHds', null)
        call BlzSetAbilityActivatedIcon('AHds', "")
        call BlzSetAbilityPosX('AHds', 100)
        call BlzSetAbilityPosY('AHds', -7)
        call BlzSetAbilityTooltip('AHds', null, 0)
        call BlzSetAbilityExtendedTooltip('AHds', "", 0)
        call BlzSetAbilityExtendedTooltip('AHds', "<", 1)
        call BlzSetAbilityExtendedTooltip('AHds', "<nope,Cool1> <AHhb", 2)
        call Icons("set to nothing", 'AHds')
        call Level("set to nothing", 'AHds', 0)
        call Text("a mark not whole", BlzGetAbilityExtendedTooltip('AHds', 1))
        call Text("a mark of nothing", BlzGetAbilityExtendedTooltip('AHds', 2))
        call BlzSetAbilityTooltip('AHre', "far", 100)
        call BlzSetAbilityExtendedTooltip('AHre', "far", 100)
        call BlzSetAbilityTooltip('AHre', "before", -1)
        call BlzSetAbilityExtendedTooltip('AHre', "before", -1)
        call Level("set at 100 and -1", 'AHre', 0)
        call Level("set at 100 and -1", 'AHre', 100)
        call BlzSetAbilityIcon('zzzz', "x.blp")
        call BlzSetAbilityPosX('zzzz', 2)
        call BlzSetAbilityTooltip('zzzz', "x", 0)
        call BlzSetAbilityExtendedTooltip('zzzz', "x", 0)
        call Icons("unknown set", 'zzzz')
        call Level("unknown set", 'zzzz', 0)
        call BlzSetAbilityIcon(0, "x.blp")
        call BlzSetAbilityPosX(0, 2)
        call BlzSetAbilityTooltip(0, "x", 0)
        call Icons("none set", 0)
    endfunction

    // A player's own: nothing of the game's state changes.
    private function Local takes nothing returns nothing
        if GetLocalPlayer() == Player(0) then
            call BlzSetAbilityIcon('AHtc', "ReplaceableTextures\\CommandButtons\\BTNAcorn.blp")
            call BlzSetAbilityTooltip('AHtc', "of " + GetPlayerName(GetLocalPlayer()), 0)
            call BlzSetAbilityExtendedTooltip('AHtc', "mine", 0)
        endif
    endfunction

    // What's looked at by shots: a hero with its abilities, icons, an item;
    // a footman and a rifleman defending.
    private function See takes nothing returns nothing
        set hero = CreateUnit(Player(0), 'Hpal', 0.0, 0.0, 270.0)
        call SetHeroLevel(hero, 10, false)
        call SelectHeroSkill(hero, 'AHhb')
        call SelectHeroSkill(hero, 'AHhb')
        call SelectHeroSkill(hero, 'AHad')
        call BlzSetAbilityIcon('AHad', "none\\there.blp")
        call SelectHeroSkill(hero, 'AHds')
        call UnitAddItemById(hero, 'ratf')
        call UnitAddItemById(hero, 'rde1')
        call SetPlayerTechResearched(Player(0), 'Rhde', 1)
        set foot = CreateUnit(Player(0), 'hfoo', 300.0, 0.0, 270.0)
        set rifle = CreateUnit(Player(0), 'hrif', 300.0, -200.0, 270.0)
        call UnitAddAbility(rifle, 'A001')
        set barracks = CreateUnit(Player(0), 'hbar', -600.0, -400.0, 270.0)
        call SetUnitAbilityLevel(rifle, 'A001', 2)
        call SetCameraPosition(0.0, 0.0)
        call SelectUnit(hero, true)
    endfunction

    private function SeeChanged takes nothing returns nothing
        call BlzSetAbilityIcon('rde1', "ReplaceableTextures\\CommandButtons\\BTNAcorn.blp")
        call BlzSetAbilityExtendedTooltip('rde1', "The item's changed.", 0)
        call BlzSetAbilityPosX('AHad', 1)
        call BlzSetAbilityPosY('AHad', 1)
        call BlzSetAbilityIcon('AHad', "ReplaceableTextures\\CommandButtons\\BTNAcorn.blp")
        call BlzSetAbilityIcon('Hpal', "ReplaceableTextures\\CommandButtons\\BTNChainLightning.blp")
    endfunction

    private function SeeFootman takes nothing returns nothing
        call ClearSelection()
        call SelectUnit(foot, true)
        call IssueImmediateOrder(foot, "defend")
    endfunction

    // The button shown now, the one of turning off, and not the other.
    private function SeeTurned takes nothing returns nothing
        call BlzSetAbilityActivatedIcon('Adef', "ReplaceableTextures\\CommandButtons\\BTNFootman.blp")
        call BlzSetAbilityActivatedPosX('Adef', 3)
        call BlzSetAbilityActivatedPosY('Adef', 2)
    endfunction

    private function SeeRifleman takes nothing returns nothing
        call ClearSelection()
        call SelectUnit(rifle, true)
        call IssueImmediateOrder(rifle, "defend")
    endfunction

    private function SeeBarracks takes nothing returns nothing
        call ClearSelection()
        call SelectUnit(barracks, true)
    endfunction

    // What's trained and researched, its button shown now.
    private function SeeTrained takes nothing returns nothing
        call BlzSetAbilityIcon('hrif', "ReplaceableTextures\\CommandButtons\\BTNAcorn.blp")
        call BlzSetAbilityPosX('hrif', 2)
        call BlzSetAbilityPosY('hrif', 1)
        call BlzSetAbilityTooltip('hrif', "A rifleman's changed", 0)
        call BlzSetAbilityIcon('Rhri', "ReplaceableTextures\\CommandButtons\\BTNChainLightning.blp")
        call BlzSetAbilityPosX('Rhri', 3)
    endfunction

    private function Run takes nothing returns nothing
        call Get()
        call Set("an ability", 'Adef', 0)
        call Set("a hero's ability", 'AHhb', 1)
        call Set("own ability", 'A000', 0)
        call Set("one level's at 1", 'Ainf', 1)
        call Set("a text for three levels", 'A001', 0)
        call Set("a text for three levels again", 'A001', 1)
        call Set("a footman", 'hfoo', 0)
        call Set("an item", 'ratf', 0)
        call Set("an upgrade", 'Rhme', 1)
        call Wrong()
        call Local()
        call See()
    endfunction

    // Asked before the save's game is written and after it's loaded.
    private function Again takes string when returns nothing
        call Icons(when, 'A000')
        call Level(when, 'A000', 0)
        call Level(when, 'AHhb', 0)
        call Level(when, 'AHhb', 1)
        call Icons(when, 'hfoo')
        call Level(when, 'hfoo', 0)
        call Level(when, 'Rhme', 1)
        call Icons(when, 'rde1')
        call Level(when, 'A001', 2)
    endfunction

    private function Save takes nothing returns nothing
        call Again("before the save")
        call SaveGame("reforged-texts.w3z")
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
        call PreloadGenEnd("Logs\\wc3run-reforged-texts.txt")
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
        call At(4.0, function SeeChanged)
        call At(6.0, function SeeFootman)
        call At(7.0, function Save)
        call At(8.0, function SeeTurned)
        call At(9.0, function SeeRifleman)
        call At(10.0, function Write)
        call At(11.0, function SeeBarracks)
        call At(12.0, function SeeTrained)
        call At(14.0, function End)
    endfunction

endlibrary
