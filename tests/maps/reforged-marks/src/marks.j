// Reforged's icons on the minimap and effects on command buttons. Nothing
// reads them back, so a line is what's made (null or not), and the look is
// by pictures: all of it at 3 s, what's hidden, moved, destroyed at 6 s, the
// archmage's menu to learn at 8 s, the peasant's of buildings at 10 s, the
// barracks' at 12 s. At 9 s it saves itself: loaded, it must look the same.
library ReforgedMarks initializer Init requires ReforgedLines

    globals
        private minimapicon array icons
        private commandbuttoneffect array effects
        private unit hero
        private unit peasant
        private unit barracks
        private unit goes
        private unit dies
        private unit stays
        private unit gone
        private constant string ITEM = "UI\\Minimap\\MiniMap-Item.mdl"
    endglobals

    private function SayB takes string what, boolean value returns nothing
        if value then
            call Say(what, "true")
        else
            call Say(what, "false")
        endif
    endfunction

    private function Icon takes integer i, string what, real x, real y, integer r, integer g, integer b, string path, fogstate fog returns nothing
        set icons[i] = CreateMinimapIcon(x, y, r, g, b, path, fog)
        call SayB(what, icons[i] != null)
    endfunction

    private function Icons takes nothing returns nothing
        local location where = Location(0.0, 400.0)
        local integer i = 0
        // From the left to the right: white, red, green, blue, half.
        call Icon(1, "white", -600.0, 100.0, 255, 255, 255, ITEM, FOG_OF_WAR_MASKED)
        call Icon(2, "red", -300.0, 100.0, 255, 0, 0, ITEM, FOG_OF_WAR_MASKED)
        call Icon(3, "green", 0.0, 100.0, 0, 255, 0, ITEM, FOG_OF_WAR_MASKED)
        call Icon(4, "blue", 300.0, 100.0, 0, 0, 255, ITEM, FOG_OF_WAR_MASKED)
        call Icon(5, "out of 0 to 255", 600.0, 100.0, 300, -1, 511, ITEM, FOG_OF_WAR_MASKED)
        // The pictures.
        call Icon(6, "a ping", -600.0, -200.0, 255, 255, 0, "UI\\Minimap\\Minimap-Ping.mdl", FOG_OF_WAR_MASKED)
        call Icon(7, "a texture", -300.0, -200.0, 255, 255, 255, "UI\\Minimap\\MiniMap-Tower.blp", FOG_OF_WAR_MASKED)
        call Icon(8, "no path", 0.0, -200.0, 255, 255, 255, "", FOG_OF_WAR_MASKED)
        call Icon(9, "null", 300.0, -200.0, 255, 255, 255, null, FOG_OF_WAR_MASKED)
        call Icon(10, "a path there isn't", 600.0, -200.0, 255, 255, 255, "none.mdl", FOG_OF_WAR_MASKED)
        call Icon(11, "a coloured texture", -150.0, -200.0, 255, 0, 255, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", FOG_OF_WAR_MASKED)
        // The fog: the left column masked, the middle fogged, the right seen.
        call Icon(12, "over masked, any", -600.0, -500.0, 0, 255, 255, ITEM, FOG_OF_WAR_MASKED)
        call Icon(13, "over masked, explored", -600.0, -650.0, 0, 255, 255, ITEM, FOG_OF_WAR_FOGGED)
        call Icon(14, "over masked, seen", -600.0, -800.0, 0, 255, 255, ITEM, FOG_OF_WAR_VISIBLE)
        call Icon(15, "over fogged, any", 0.0, -500.0, 0, 255, 255, ITEM, FOG_OF_WAR_MASKED)
        call Icon(16, "over fogged, explored", 0.0, -650.0, 0, 255, 255, ITEM, FOG_OF_WAR_FOGGED)
        call Icon(17, "over fogged, seen", 0.0, -800.0, 0, 255, 255, ITEM, FOG_OF_WAR_VISIBLE)
        call Icon(18, "over seen, any", 600.0, -500.0, 0, 255, 255, ITEM, FOG_OF_WAR_MASKED)
        call Icon(19, "over seen, explored", 600.0, -650.0, 0, 255, 255, ITEM, FOG_OF_WAR_FOGGED)
        call Icon(20, "over seen, seen", 600.0, -800.0, 0, 255, 255, ITEM, FOG_OF_WAR_VISIBLE)
        call Icon(21, "a null state", 300.0, -650.0, 0, 255, 255, ITEM, null)
        // At a place, off the map.
        set icons[22] = CreateMinimapIconAtLoc(where, 255, 255, 0, ITEM, FOG_OF_WAR_MASKED)
        call SayB("at a location", icons[22] != null)
        set icons[23] = CreateMinimapIconAtLoc(null, 255, 255, 0, ITEM, FOG_OF_WAR_MASKED)
        call SayB("at no location", icons[23] != null)
        call Icon(24, "off the map", 90000.0, 90000.0, 255, 0, 0, ITEM, FOG_OF_WAR_MASKED)
        call RemoveLocation(where)
        set where = null
        // On units.
        set goes = CreateUnit(Player(1), 'hfoo', 300.0, 400.0, 0.0)
        set dies = CreateUnit(Player(1), 'hfoo', -300.0, 400.0, 0.0)
        set stays = CreateUnit(Player(1), 'hfoo', -600.0, 400.0, 0.0)
        set icons[25] = CreateMinimapIconOnUnit(goes, 255, 128, 0, ITEM, FOG_OF_WAR_MASKED)
        call SayB("on a unit", icons[25] != null)
        set icons[26] = CreateMinimapIconOnUnit(dies, 255, 128, 0, ITEM, FOG_OF_WAR_MASKED)
        call SetMinimapIconOrphanDestroy(icons[26], true)
        set icons[27] = CreateMinimapIconOnUnit(stays, 255, 128, 0, ITEM, FOG_OF_WAR_MASKED)
        set gone = CreateUnit(Player(1), 'hfoo', -450.0, 550.0, 0.0)
        set icons[29] = CreateMinimapIconOnUnit(gone, 255, 128, 0, ITEM, FOG_OF_WAR_MASKED)
        call SetMinimapIconOrphanDestroy(icons[29], true)
        set icons[28] = CreateMinimapIconOnUnit(null, 255, 128, 0, ITEM, FOG_OF_WAR_MASKED)
        call SayB("on no unit", icons[28] != null)
        call SayB("two are two", GetHandleId(icons[1]) != GetHandleId(icons[2]))
        // Nothing done.
        call DestroyMinimapIcon(null)
        call SetMinimapIconVisible(null, true)
        call SetMinimapIconOrphanDestroy(null, true)
    endfunction

    private function Effects takes nothing returns nothing
        call Say("effects", "")
        set effects[1] = CreateCommandButtonEffect('AHbz', "blizzard")
        call SayB("a spell", effects[1] != null)
        set effects[2] = CreateCommandButtonEffect(0, "holdposition")
        call SayB("a common order", effects[2] != null)
        set effects[3] = CreateLearnCommandButtonEffect('AHwe')
        call SayB("to learn", effects[3] != null)
        set effects[4] = CreateCommandButtonEffect('Aque', UnitId2String('hfoo'))
        call SayB("a unit trained", effects[4] != null)
        set effects[5] = CreateCommandButtonEffect('AHbu', UnitId2String('halt'))
        call SayB("a building", effects[5] != null)
        set effects[6] = CreateUpgradeCommandButtonEffect('Rhde')
        call SayB("an upgrade", effects[6] != null)
        set effects[7] = CreateCommandButtonEffect('AHbz', "no such order")
        call SayB("no such order", effects[7] != null)
        set effects[8] = CreateCommandButtonEffect('AHbz', null)
        call SayB("a null order", effects[8] != null)
        set effects[9] = CreateCommandButtonEffect('zzzz', "patrol")
        call SayB("another's order", effects[9] != null)
        set effects[10] = CreateLearnCommandButtonEffect('zzzz')
        call SayB("no such skill", effects[10] != null)
        set effects[11] = CreateUpgradeCommandButtonEffect('zzzz')
        call SayB("no such upgrade", effects[11] != null)
        set effects[12] = CreateCommandButtonEffect(0, "move")
        set effects[13] = CreateCommandButtonEffect(0, "move")
        call DestroyCommandButtonEffect(effects[13])
        call DestroyCommandButtonEffect(null)
    endfunction

    private function Run takes nothing returns nothing
        call FogEnable(true)
        call FogMaskEnable(true)
        call SetFogStateRect(Player(0), FOG_OF_WAR_MASKED, Rect(-9000.0, -9000.0, 9000.0, 9000.0), false)
        call SetFogStateRect(Player(0), FOG_OF_WAR_FOGGED, Rect(-300.0, -9000.0, 9000.0, -350.0), false)
        call FogModifierStart(CreateFogModifierRect(Player(0), FOG_OF_WAR_VISIBLE, Rect(450.0, -900.0, 750.0, -400.0), true, false))
        set hero = CreateUnit(Player(0), 'Hamg', 600.0, -600.0, 0.0)
        call SetHeroLevel(hero, 3, false)
        call SelectHeroSkill(hero, 'AHbz')
        set peasant = CreateUnit(Player(0), 'hpea', 700.0, -500.0, 0.0)
        set barracks = CreateUnit(Player(0), 'hbar', 700.0, -1100.0, 0.0)
        call SelectUnit(hero, true)
        // (By day, so that the fog is as set, they see little.)
        call SetTimeOfDay(12.0)
        call SuspendTimeOfDay(true)
        call BlzSetUnitRealField(hero, UNIT_RF_SIGHT_RADIUS, 100.0)
        call BlzSetUnitRealField(peasant, UNIT_RF_SIGHT_RADIUS, 100.0)
        call BlzSetUnitRealField(barracks, UNIT_RF_SIGHT_RADIUS, 100.0)
        call Icons()
        call Effects()
    endfunction

    private function Later takes nothing returns nothing
        call SetMinimapIconVisible(icons[1], false)
        call SetMinimapIconVisible(icons[2], false)
        call SetMinimapIconVisible(icons[2], true)
        call DestroyMinimapIcon(icons[3])
        call DestroyMinimapIcon(icons[3])
        call SetMinimapIconVisible(icons[3], true)
        call SetUnitPosition(goes, 600.0, 550.0)
        call KillUnit(dies)
        call RemoveUnit(gone)
        call RemoveUnit(stays)
        call DestroyCommandButtonEffect(effects[2])
        call DestroyCommandButtonEffect(effects[2])
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("reforged-marks.w3z")
    endfunction

    private function Barracks takes nothing returns nothing
        call ForceUICancel()
        call ClearSelection()
        call SelectUnit(barracks, true)
        // After the save, on what was made before it.
        call SetMinimapIconVisible(icons[1], true)
        call DestroyMinimapIcon(icons[4])
        call CreateMinimapIcon(0.0, 250.0, 255, 255, 255, ITEM, FOG_OF_WAR_MASKED)
    endfunction

    private function Peasant takes nothing returns nothing
        call ForceUICancel()
        call ClearSelection()
        call SelectUnit(peasant, true)
    endfunction

    private function Build takes nothing returns nothing
        call ForceUIKey("B")
    endfunction

    private function Learn takes nothing returns nothing
        call ForceUIKey("O")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-marks.txt")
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
        call At(5.0, function Later)
        call At(7.0, function Learn)
        call At(8.5, function Save)
        call At(9.0, function Peasant)
        call At(9.5, function Build)
        call At(11.0, function Barracks)
        call At(13.0, function Write)
        call At(16.0, function End)
    endfunction

endlibrary
