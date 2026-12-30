// What Reforged's natives of items' texts and of skins give, a line each,
// to Logs\wc3run-reforged-items.txt at 14 s: run on ours and on UjAPI, the
// lines compared. At 10 s it saves itself: loaded, it writes the same
// lines, what's asked again after the save among them. At 17 s the game
// ends: its replay does it all once more (tests/maps/reforged.sh). To look
// at (shots, before the save and after its load): from 1 s a hero chosen
// with items of its own icons and texts, from 3 s a peasant in a
// footman's skin, from 5 s a building in another's, from 9 s many; the
// ground around them: items in colours, in skins.
library ReforgedItems initializer Init requires ReforgedColors

    globals
        private unit hero
        private unit other
        private unit skinned
        private unit plain
        private unit house
        private unit walker
        private unit walker2
        private unit fighter
        private unit fighter2
        private unit upgraded
        private unit druid
        private item carried
        private item ground
        private item dressed
        private item twin
        private item painted
    endglobals

    private function SayI takes string what, integer value returns nothing
        call Say(what, I2S(value))
    endfunction

    private function SayB takes string what, boolean value returns nothing
        if value then
            call Say(what, "true")
        else
            call Say(what, "false")
        endif
    endfunction

    private function Code takes integer id returns string
        if id == 0 then
            return "0"
        elseif id == 'hfoo' then
            return "hfoo"
        elseif id == 'hpea' then
            return "hpea"
        elseif id == 'Hpal' then
            return "Hpal"
        elseif id == 'Obla' then
            return "Obla"
        elseif id == 'hhou' then
            return "hhou"
        elseif id == 'hkee' then
            return "hkee"
        elseif id == 'htow' then
            return "htow"
        elseif id == 'hbar' then
            return "hbar"
        elseif id == 'ogru' then
            return "ogru"
        elseif id == 'ratc' then
            return "ratc"
        elseif id == 'edoc' then
            return "edoc"
        elseif id == 'edcm' then
            return "edcm"
        elseif id == 'bspd' then
            return "bspd"
        endif
        return I2S(id)
    endfunction

    private function Texts takes string what, item it returns nothing
        call Say(what, GetItemName(it))
        call Say(what + ": tooltip", BlzGetItemTooltip(it))
        call Say(what + ": extended", BlzGetItemExtendedTooltip(it))
        call Say(what + ": description", BlzGetItemDescription(it))
        call Say(what + ": icon", BlzGetItemIconPath(it))
    endfunction

    private function Items takes nothing returns nothing
        local item none = null
        set carried = UnitAddItemById(hero, 'ratc')
        set twin = UnitAddItemById(hero, 'ratc')
        set ground = CreateItem('bspd', -200.0, -300.0)
        call Texts("carried", carried)
        call Texts("on the ground", ground)
        call Texts("nothing", none)
        call BlzSetItemName(carried, "Own name")
        call Say("its name set", GetItemName(carried) + ", " + BlzGetItemTooltip(carried))
        call BlzSetItemTooltip(carried, "Own |cffff0000title|r")
        call BlzSetItemExtendedTooltip(carried, "Own text|nof two lines")
        call BlzSetItemDescription(carried, "Own description")
        call BlzSetItemIconPath(carried, "ReplaceableTextures\\CommandButtons\\BTNFrostmourne.blp")
        call Texts("carried, set", carried)
        call Texts("its twin", twin)
        call BlzSetItemName(ground, "Boots of my own")
        call BlzSetItemDescription(ground, "Lie on the ground")
        call Texts("on the ground, set", ground)
        call BlzSetItemName(none, "x")
        call BlzSetItemTooltip(none, "x")
        call BlzSetItemExtendedTooltip(none, "x")
        call BlzSetItemDescription(none, "x")
        call BlzSetItemIconPath(none, "x")
        call BlzSetItemIconPath(twin, "ReplaceableTextures\\CommandButtons\\BTNPeasant.blp")
        call BlzSetItemIconPath(twin, "")
        call BlzSetItemTooltip(twin, null)
        call Say("emptied", BlzGetItemTooltip(twin) + ", " + BlzGetItemIconPath(twin))
        call BlzSetItemTooltip(twin, "The twin")
        call SayI("an item's type", GetHandleId(GetItemType(carried)))
    endfunction

    private function Stacks takes nothing returns nothing
        call SayB("absorbing", BlzGetAbsorbingItem() == null)
        call SayB("stacking source", BlzGetStackingItemSource() == null)
        call SayB("stacking target", BlzGetStackingItemTarget() == null)
        call SayI("charges", BlzGetStackingItemTargetPreviousCharges())
        call SayB("absorbed", BlzGetManipulatedItemWasAbsorbed())
    endfunction

    private function Skins takes nothing returns nothing
        local unit none = null
        local item empty = null
        local unit u = BlzCreateUnitWithSkin(Player(0), 'hpea', -500.0, 300.0, 270.0, 'hfoo')
        call Say("made with a skin", GetUnitName(u) + ", " + Code(GetUnitTypeId(u)) + " as " + Code(BlzGetUnitSkin(u)))
        set u = BlzCreateUnitWithSkin(Player(0), 'hpea', -600.0, 300.0, 270.0, 'zzzz')
        call Say("with one unknown", Code(GetUnitTypeId(u)) + " as " + Code(BlzGetUnitSkin(u)))
        set u = BlzCreateUnitWithSkin(Player(0), 'hpea', -700.0, 300.0, 270.0, 0)
        call Say("with 0", Code(GetUnitTypeId(u)) + " as " + Code(BlzGetUnitSkin(u)))
        call SayB("of no type", BlzCreateUnitWithSkin(Player(0), 'zzzz', 0.0, 300.0, 270.0, 'hfoo') == null)
        call Say("a unit's own", Code(BlzGetUnitSkin(skinned)))
        call BlzSetUnitSkin(skinned, 'hfoo')
        call Say("a unit's set", Code(BlzGetUnitSkin(skinned)) + ", " + GetUnitName(skinned))
        call BlzSetUnitSkin(plain, 'hfoo')
        call BlzSetUnitSkin(plain, 'hpea')
        call Say("back to its own", Code(BlzGetUnitSkin(plain)))
        call Say("nobody's", Code(BlzGetUnitSkin(none)))
        call BlzSetUnitSkin(none, 'hfoo')
        set dressed = BlzCreateItemWithSkin('ratc', 0.0, -300.0, 'bspd')
        call Say("an item made with a skin", GetItemName(dressed) + ", " + Code(GetItemTypeId(dressed)) + " as " + Code(BlzGetItemSkin(dressed)) + ", " + BlzGetItemIconPath(dressed))
        call Say("an item's own", Code(BlzGetItemSkin(ground)))
        call BlzSetItemSkin(twin, 'bspd')
        call Say("carried, set", Code(BlzGetItemSkin(twin)))
        call Say("nothing's", Code(BlzGetItemSkin(empty)))
        call BlzSetItemSkin(empty, 'bspd')
        call SayB("no item", BlzCreateItemWithSkin('zzzz', 0.0, 0.0, 'bspd') == null)
        call SayB("a unit's code for an item", BlzCreateItemWithSkin('ratc', 300.0, -300.0, 'hfoo') != null)
        set u = null
    endfunction

    // Two of a kind do the same, one in a skin: walk, fight.
    private function Course takes nothing returns nothing
        set walker = BlzCreateUnitWithSkin(Player(0), 'hpea', -1500.0, 900.0, 0.0, 'ogru')
        set walker2 = CreateUnit(Player(0), 'hpea', -1500.0, 1200.0, 0.0)
        call IssuePointOrder(walker, "move", 1500.0, 900.0)
        call IssuePointOrder(walker2, "move", 1500.0, 1200.0)
        set fighter = BlzCreateUnitWithSkin(Player(0), 'hfoo', -1200.0, -1000.0, 0.0, 'ogru')
        set fighter2 = BlzCreateUnitWithSkin(Player(1), 'ogru', -1100.0, -1000.0, 180.0, 'hfoo')
        call SetUnitState(fighter2, UNIT_STATE_LIFE, 25.0)
        call IssueTargetOrder(fighter, "attack", fighter2)
        set upgraded = CreateUnit(Player(0), 'htow', 1500.0, -1500.0, 270.0)
        call BlzSetUnitSkin(upgraded, 'hbar')
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD, 5000)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_LUMBER, 5000)
        call SetPlayerTechMaxAllowed(Player(0), 'hkee', 9)
        call Say("a building in a skin", Code(BlzGetUnitSkin(upgraded)))
        call SetPlayerTechResearched(Player(0), 'Redc', 2)
        set druid = BlzCreateUnitWithSkin(Player(0), 'edoc', 0.0, -800.0, 270.0, 'hfoo')
        call SayB("a druid to be a bear", IssueImmediateOrder(druid, "bearform"))
    endfunction

    private function Went takes nothing returns nothing
        call Say("how far", R2S(GetUnitX(walker)) + ", " + R2S(GetUnitX(walker2)) + ", " + R2S(GetUnitX(fighter)) + ", " + R2S(GetUnitState(fighter, UNIT_STATE_LIFE)))
        call SayB("in a skin it died", IsUnitType(fighter2, UNIT_TYPE_DEAD))
        call Say("a druid, now", Code(GetUnitTypeId(druid)) + " as " + Code(BlzGetUnitSkin(druid)))
        call Say("still", Code(BlzGetUnitSkin(fighter)) + ", " + Code(BlzGetUnitSkin(fighter2)))
    endfunction

    // Carried, dropped, given, dropped again.
    private function Hands takes nothing returns nothing
        call UnitRemoveItem(hero, carried)
        call Texts("dropped", carried)
        call SetItemPosition(carried, 100.0, -300.0)
        call UnitAddItem(other, carried)
        call Texts("given", carried)
        call UnitRemoveItem(other, carried)
        call UnitAddItem(hero, carried)
        call UnitRemoveItem(hero, twin)
        call SetItemPosition(twin, 200.0, -300.0)
        call Say("dropped in its skin", Code(BlzGetItemSkin(twin)))
        call UnitAddItem(hero, dressed)
        call UnitAddItem(other, painted)
        call UnitRemoveItem(other, painted)
        call SetItemPosition(painted, -300.0, -500.0)
        call Say("taken in its skin", Code(BlzGetItemSkin(dressed)))
    endfunction

    private function Paths takes nothing returns nothing
        call Say("an interface's", SkinManagerGetLocalPath("GoldIcon"))
        call Say("a cursor's", SkinManagerGetLocalPath("Cursor"))
        call Say("an unknown key", SkinManagerGetLocalPath("NoSuchKey"))
        call Say("an empty key", SkinManagerGetLocalPath(""))
        call Say("no key", SkinManagerGetLocalPath(null))
    endfunction

    // Asked before the save's game is written and after it's loaded.
    private function Again takes string when returns nothing
        call Texts(when, carried)
        call Say(when, GetItemName(ground) + ", " + BlzGetItemDescription(ground))
        call Say(when, Code(BlzGetUnitSkin(skinned)) + ", " + Code(BlzGetUnitSkin(hero)) + ", " + Code(BlzGetUnitSkin(house)))
        call Say(when, Code(BlzGetItemSkin(dressed)) + ", " + Code(BlzGetItemSkin(twin)))
        call Say(when, SkinManagerGetLocalPath("GoldIcon"))
    endfunction

    private function Run takes nothing returns nothing
        set hero = CreateUnit(Player(0), 'Hpal', 0.0, 0.0, 270.0)
        set other = CreateUnit(Player(0), 'Hpal', 200.0, 0.0, 270.0)
        set skinned = CreateUnit(Player(0), 'hpea', -300.0, 0.0, 270.0)
        set plain = CreateUnit(Player(0), 'hpea', -400.0, 0.0, 270.0)
        set house = CreateUnit(Player(0), 'hhou', 500.0, 100.0, 270.0)
        call SetCameraPosition(0.0, -200.0)
        call Items()
        call Stacks()
        call Skins()
        call Course()
        call Paths()
        call BlzSetUnitSkin(house, 'hbar')
        call BlzSetUnitSkin(other, 'Obla')
        call SetUnitScale(plain, 2.0, 2.0, 2.0)
        call SetUnitVertexColor(plain, 0, 255, 0, 255)
        call BlzSetUnitSkin(plain, 'hfoo')
        call ReforgedColors_Item(ground, PLAYER_COLOR_YELLOW)
        call CreateItem('gold', -100.0, -500.0)
        set painted = CreateItem('flag', 0.0, -500.0)
        call ReforgedColors_Item(painted, PLAYER_COLOR_BLUE)
        call BlzSetItemSkin(CreateItem('flag', 300.0, -500.0), 'gold')
        call ReforgedColors_Item(BlzCreateItemWithSkin('gold', 400.0, -500.0, 'flag'), PLAYER_COLOR_PINK)
        call ReforgedColors_Item(CreateItem('flag', 100.0, -500.0), PLAYER_COLOR_GREEN)
        call CreateItem('flag', 200.0, -500.0)
        call ClearSelection()
        call SelectUnit(hero, true)
    endfunction

    private function Worker takes nothing returns nothing
        // On its way: it goes on.
        call BlzSetUnitSkin(walker2, 'ogru')
        call ClearSelection()
        call SelectUnit(skinned, true)
    endfunction

    private function House takes nothing returns nothing
        call IssueImmediateOrderById(upgraded, 'hkee')
        call Went()
        call ClearSelection()
        call SelectUnit(house, true)
    endfunction

    private function Chosen takes nothing returns nothing
        call ClearSelection()
        call SelectUnit(hero, true)
        call Hands()
    endfunction

    private function Many takes nothing returns nothing
        call SelectUnit(other, true)
        call SelectUnit(skinned, true)
        call SelectUnit(plain, true)
    endfunction

    private function Save takes nothing returns nothing
        call Again("before the save")
        call SaveGame("reforged-items.w3z")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Again("after the save")
        call BlzSetItemName(carried, "Another")
        call BlzSetUnitSkin(skinned, 'ogru')
        call BlzSetUnitSkin(hero, 'Obla')
        call Say("set after", GetItemName(carried) + ", " + Code(BlzGetUnitSkin(skinned)) + ", " + Code(BlzGetUnitSkin(hero)))
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-items.txt")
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
        call At(3.0, function Worker)
        call At(5.0, function House)
        call At(7.0, function Chosen)
        call At(9.0, function Many)
        call At(10.0, function Save)
        call At(14.0, function Write)
        call At(17.0, function End)
    endfunction

endlibrary
