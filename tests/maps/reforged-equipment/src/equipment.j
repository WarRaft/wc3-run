// Reforged's bags and equipment, a line each, to
// Logs\wc3run-reforged-equipment.txt at 14 s. At 9 s it saves itself: loaded,
// it writes the same lines, what's asked again after the save among them. At
// 17 s the game ends: its replay does it all once more.
library ReforgedEquipment initializer Init

    globals
        private unit hero
        private trigger told
        private unit other
        private unit foot
        private unit dying
        private unit kept
        private unit shaped
        private unit alone
        private item array own
        private item potion
        private item far
        private string events = ""
        private playerunitevent onWorn = ConvertPlayerUnitEvent(321)
        private playerunitevent onOff = ConvertPlayerUnitEvent(323)
        private unitevent onUnitWorn = ConvertUnitEvent(320)
        private unitevent onUnitOff = ConvertUnitEvent(322)
    endglobals

    private function SayB takes string what, boolean value returns nothing
        if value then
            call Say(what, "true")
        else
            call Say(what, "false")
        endif
    endfunction

    private function Name takes item i returns string
        if i == null then
            return "-"
        endif
        return GetItemName(i)
    endfunction

    // Everything a unit has: its slots, its bag, what it wears.
    private function Has takes string what, unit u returns nothing
        local integer i = 0
        local string s = "slots"
        loop
            exitwhen i >= UnitInventorySize(u)
            set s = s + " " + Name(UnitItemInSlot(u, i))
            set i = i + 1
        endloop
        set s = s + " | bag"
        set i = 0
        loop
            exitwhen i >= BlzUnitExtendedInventorySize(u)
            if i < 6 then
                set s = s + " " + Name(BlzUnitItemInBagSlot(u, i))
            endif
            set i = i + 1
        endloop
        set s = s + " | worn"
        set i = 0
        loop
            exitwhen i >= 9
            set s = s + " " + Name(BlzUnitItemInEquipmentSlot(u, ConvertLoadoutSlot(i)))
            set i = i + 1
        endloop
        call Say(what, s)
    endfunction

    private function Stats takes string what, unit u returns nothing
        call Say(what, "agility " + I2S(GetHeroAgi(u, true)) + ", armor " + R2S(BlzGetUnitArmor(u)))
    endfunction

    private function Event takes nothing returns nothing
        local eventid e = GetTriggerEventId()
        local item i = GetManipulatedItem()
        if e == onWorn then
            set events = events + " +worn"
            set i = BlzGetEquippedItem()
        elseif e == onOff then
            set events = events + " -worn"
            set i = BlzGetUnequippedItem()
        elseif e == EVENT_PLAYER_UNIT_PICKUP_ITEM then
            set events = events + " +"
        elseif e == EVENT_PLAYER_UNIT_DROP_ITEM then
            set events = events + " -"
        elseif e == onUnitWorn then
            set events = events + " +unit"
            set i = GetEquippedItem()
        elseif e == onUnitOff then
            set events = events + " -unit"
            set i = GetUnequippedItem()
        elseif e == EVENT_PLAYER_UNIT_USE_ITEM then
            set events = events + " used"
        endif
        set events = events + "(" + Name(i) + "," + GetUnitName(GetTriggerUnit()) + ")"
        set e = null
        set i = null
    endfunction

    private function Told takes string what returns nothing
        call Say(what + ": told", events)
        set events = ""
    endfunction

    private function Fields takes nothing returns nothing
        local item i = CreateItem('I003', 900.0, 0.0)
        local item plain = CreateItem('phea', 900.0, 0.0)
        call SayB("a ring", BlzGetItemEquipmentType(i) == EQUIPMENT_TYPE_RING and GetItemTag(i) == ITEMTAG_TYPE_QUESTREWARD)
        call SayB("a potion", GetItemEquipmentType(plain) == EQUIPMENT_TYPE_NONE and BlzGetItemTag(plain) == ITEMTAG_TYPE_UNDEFINED)
        call SayB("no item", BlzGetItemEquipmentType(null) == EQUIPMENT_TYPE_NONE and BlzGetItemTag(null) == ITEMTAG_TYPE_UNDEFINED and not BlzIsItemEquipped(null) and not BlzIsItemInBag(null))
        call SayB("no unit", BlzUnitExtendedInventorySize(null) == 0 and not BlzUnitEquipItem(null, i) and BlzUnitItemInBagSlot(null, 0) == null and not BlzUnitHasAnyItemEquipped(null))
        call RemoveItem(i)
        call RemoveItem(plain)
        set i = null
        set plain = null
    endfunction

    private function Random takes nothing returns nothing
        local integer i = 0
        local boolean rings = true
        local boolean tags = true
        local boolean same = true
        local integer a
        local integer b
        loop
            exitwhen i == 50
            set a = ChooseRandomItemExWithFilter(ITEM_TYPE_ANY, -1, EQUIPMENT_TYPE_RING, ITEMTAG_TYPE_ANY)
            set rings = rings and (a == 'I001' or a == 'I002' or a == 'I003')
            set a = ChooseRandomItemExWithFilterAndIncludes(ITEM_TYPE_ANY, -1, EQUIPMENT_TYPE_ANY, ITEMTAG_TYPE_SHOP, true, true)
            set tags = tags and (a == 'I001' or a == 'I004')
            call SetRandomSeed(i)
            set a = ChooseRandomItemEx(ITEM_TYPE_PERMANENT, 2)
            call SetRandomSeed(i)
            set b = ChooseRandomItemExWithFilter(ITEM_TYPE_PERMANENT, 2, EQUIPMENT_TYPE_ANY, ITEMTAG_TYPE_ANY)
            set same = same and a == b and a != 0
            set i = i + 1
        endloop
        call SayB("a random ring", rings)
        call SayB("a random one of a shop", tags)
        call SayB("a random one as the game's", same)
        call Say("none such", I2S(ChooseRandomItemExWithFilter(ITEM_TYPE_ANY, -1, EQUIPMENT_TYPE_HEAD, ITEMTAG_TYPE_ANY)))
        set a = ChooseRandomItemExWithFilter(ITEM_TYPE_EQUIPMENT, -1, EQUIPMENT_TYPE_ANY, ITEMTAG_TYPE_ANY)
        call SayB("of equipment", a >= 'I000' and a <= 'I00Z' and a != 'I005')
    endfunction

    private function Wears takes nothing returns nothing
        local integer i = 0
        call Has("at first", hero)
        call SayB("may wear a ring", BlzUnitCanEquipItemOfEquipmentType(hero, EQUIPMENT_TYPE_RING))
        call SayB("the ring's slot is empty", BlzUnitHasLoadoutSlotEmpty(hero, EQUIPMENT_LOADOUT_SLOT_RING))
        loop
            exitwhen i == 9
            set own[i] = CreateItem('I000' + i, 500.0, 0.0)
            set i = i + 1
        endloop
        call Stats("nothing worn", hero)
        call SayB("boots from the ground", BlzUnitEquipItem(hero, own[0]))
        call Stats("boots", hero)
        call Told("boots")
        call SayB("a potion isn't worn", BlzUnitEquipItem(hero, own[5]))
        call SayB("ring 1", UnitEquipItem(hero, own[1]))
        call SayB("ring 2", BlzUnitEquipItem(hero, own[2]))
        call Stats("two rings", hero)
        call SayB("ring 3", BlzUnitEquipItem(hero, own[3]))
        call Stats("the first ring changed", hero)
        call Told("rings")
        call Has("rings", hero)
        call SayB("worn", BlzIsItemEquipped(own[3]) and not BlzIsItemInBag(own[3]) and BlzUnitHasItemEquipped(hero, own[3]) and BlzUnitHasItemEquipmentOfType(hero, EQUIPMENT_TYPE_RING) and UnitHasAnyItemEquiped(hero) and UnitHasItem(hero, own[3]) and IsItemOwned(own[3]))
        call SayB("bagged", BlzIsItemInBag(own[1]) and not BlzIsItemEquipped(own[1]) and BlzUnitHasItemBagged(hero, own[1]) and UnitHasItem(hero, own[1]) and IsItemOwned(own[1]))
        call SayB("its place", BlzUnitEquipItem(hero, own[1]))
        call Has("changed back from the bag", hero)
        call BlzUnitUnequipItem(hero, own[0])
        call Stats("boots off", hero)
        call SayB("the slot's item", BlzUnitUnequipItemFromSlot(hero, EQUIPMENT_LOADOUT_SLOT_RINGALT) == own[2])
        call Has("off", hero)
        call Told("off")
        call SayB("dropped of a bag", UnitDropItemSlot(hero, own[0], 2))
        call UnitRemoveItem(hero, own[2])
        call Has("removed", hero)
        call SayB("on the ground", not IsItemOwned(own[2]) and IsItemVisible(own[2]) and not BlzIsItemInBag(own[2]))
        call Told("removed")
        call RemoveItem(own[1])
        call Told("destroyed")
        call Has("destroyed", hero)
    endfunction

    private function Full takes nothing returns nothing
        local integer i = 0
        local integer took = 0
        loop
            exitwhen i == 12
            if UnitAddItem(hero, CreateItem('I005', 500.0, 0.0)) then
                set took = took + 1
            endif
            set i = i + 1
        endloop
        call Say("potions taken", I2S(took))
        call Has("full", hero)
        call SayB("no place for the ring worn", BlzUnitEquipItem(hero, own[2]))
        call Has("the second ring", hero)
        call BlzUnitEquipItem(hero, CreateItem('I001', 500.0, 0.0))
        call SayB("no room, not changed", BlzUnitEquipItem(hero, CreateItem('I001', 500.0, 0.0)))
        call BlzUnitUnequipItem(hero, own[2])
        call SayB("off to the ground", IsItemVisible(own[2]))
        call Told("full")
    endfunction

    private function Alone takes nothing returns nothing
        call Say("the bag alone", I2S(UnitInventorySize(foot)) + " " + I2S(BlzUnitExtendedInventorySize(foot)))
        call SayB("takes", UnitAddItem(foot, CreateItem('I000', 0.0, 500.0)))
        call SayB("wears", BlzUnitEquipItem(foot, BlzUnitItemInBagSlot(foot, 0)))
        call UnitAddItem(foot, CreateItem('I005', 0.0, 500.0))
        call Has("the bag alone", foot)
        call SayB("an inventory more", UnitAddAbility(foot, 'AInv'))
        call Has("with it", foot)
        call Say("one at once", I2S(GetUnitAbilityLevel(foot, 'AInv')))
        call SayB("and less", UnitRemoveAbility(foot, 'AInv'))
        call Has("without it", foot)
        call SayB("the slots off", UnitRemoveAbility(foot, 'AEqu'))
        call Has("no slots", foot)
        call SayB("the bag off", UnitRemoveAbility(foot, 'A000'))
        call Has("no bag", foot)
        call Say("an inventory left", I2S(GetUnitAbilityLevel(foot, 'AInv')) + " " + I2S(UnitInventorySize(foot)) + " " + I2S(GetUnitAbilityLevel(foot, 'AInw')))
        call Told("the bag alone")
    endfunction

    private function Given takes nothing returns nothing
        call SayB("given a bag", UnitAddAbility(other, 'AInx') and UnitAddAbility(other, 'AEqu') and not UnitAddAbility(other, 'AInx'))
        call Say("its size", I2S(BlzUnitExtendedInventorySize(other)) + ", level " + I2S(GetUnitAbilityLevel(other, 'AInx')) + I2S(GetUnitAbilityLevel(other, 'AEqu')))
        call SayB("another's isn't worn", BlzUnitEquipItem(other, UnitItemInSlot(hero, 0)))
        call BlzUnitEquipItem(other, CreateItem('I004', 0.0, 0.0))
        call SetUnitOwner(other, Player(1), true)
        call Has("the owner changed", other)
        call SetUnitOwner(other, Player(0), true)
        call UnitAddItem(other, CreateItem('I000', 0.0, 0.0))
        call UnitDropItemTarget(other, BlzUnitItemInEquipmentSlot(other, EQUIPMENT_LOADOUT_SLOT_PRIMARY), foot)
    endfunction

    private function Dies takes nothing returns nothing
        set dying = CreateUnit(Player(0), 'H000', 0.0, -900.0, 0.0)
        call BlzUnitEquipItem(dying, CreateItem('I000', 0.0, -900.0))
        call BlzUnitEquipItem(dying, CreateItem('I006', 0.0, -900.0))
        call Told("before the death")
        call KillUnit(dying)
        call Has("dead", dying)
        call SayB("the dead don't dress", BlzUnitEquipItem(dying, own[2]))
        call Told("the death")
        call ReviveHero(dying, 0.0, -900.0, false)
        call Has("alive", dying)
        call Stats("alive", dying)
        set own[7] = BlzUnitItemInEquipmentSlot(dying, EQUIPMENT_LOADOUT_SLOT_BOOTS)
        set own[8] = CreateItem('I005', 0.0, -900.0)
        call UnitAddItem(dying, own[8])
        call RemoveUnit(dying)
    endfunction

    private function Run takes nothing returns nothing
        set hero = CreateUnit(Player(0), 'H000', 0.0, 0.0, 0.0)
        set other = CreateUnit(Player(0), 'Hpal', 200.0, 0.0, 0.0)
        set foot = CreateUnit(Player(0), 'h002', 0.0, 500.0, 0.0)
        call TriggerRegisterUnitEvent(told, foot, onUnitWorn)
        call TriggerRegisterUnitEvent(told, foot, onUnitOff)
        call UnitAddItem(other, CreateItem('I005', 0.0, 0.0))
        set events = ""
        call Fields()
        call Random()
        call Wears()
        call Full()
        call Alone()
        call Given()
        call Told("given")
        call Dies()
    endfunction

    // The game's own orders: used from the bag, dropped, picked up; a hero's
    // other shape.
    private function Orders takes nothing returns nothing
        call Told("two seconds")
        call Say("with the unit", Name(own[7]) + R2S(GetWidgetLife(own[7])) + ", " + Name(own[8]) + R2S(GetWidgetLife(own[8])))
        call SetUnitState(hero, UNIT_STATE_LIFE, 100.0)
        set potion = BlzUnitItemInBagSlot(hero, 2)
        call SayB("used from the bag", UnitUseItem(hero, potion))
    endfunction

    private function Used takes nothing returns nothing
        call Say("life", R2S(GetUnitState(hero, UNIT_STATE_LIFE)))
        call Has("a potion less", hero)
        call SayB("the next cools down", UnitUseItem(hero, BlzUnitItemInBagSlot(hero, 3)))
        call Told("used")
        call SayB("dropped at a point", UnitDropItemPoint(hero, BlzUnitItemInBagSlot(hero, 0), 100.0, 100.0))
    endfunction

    private function Dropped takes nothing returns nothing
        call Has("dropped at a point", hero)
        call Told("dropped")
        call UnitRemoveItem(hero, UnitItemInSlot(hero, 3))
        call UnitAddItem(hero, CreateItem('I000', 0.0, 0.0))
        call UnitAddItem(hero, CreateItem('I002', 0.0, 0.0))
        call Has("before its shape", hero)
        call BlzUnitEquipItem(hero, UnitItemInSlot(hero, 3))
        set shaped = CreateUnit(Player(0), 'H001', -900.0, 0.0, 0.0)
        call UnitAddAbility(shaped, 'AEme')
        call BlzUnitEquipItem(shaped, CreateItem('I000', -900.0, 0.0))
        call UnitAddItem(shaped, CreateItem('I002', -900.0, 0.0))
        call BlzUnitEquipItem(shaped, CreateItem('I002', -900.0, 0.0))
        call BlzUnitEquipItem(shaped, UnitItemInSlot(shaped, 0))
        call BlzUnitUnequipItemFromSlot(shaped, EQUIPMENT_LOADOUT_SLOT_RING)
        call Has("before its shape", shaped)
        call SetUnitState(shaped, UNIT_STATE_MANA, 200.0)
        call IssueImmediateOrder(shaped, "metamorphosis")
        call SayB("a worn one to a slot", UnitDropItemSlot(hero, BlzUnitItemInEquipmentSlot(hero, EQUIPMENT_LOADOUT_SLOT_BOOTS), 1))
        set far = CreateItem('I004', 300.0, 0.0)
    endfunction

    private function Shape takes nothing returns nothing
        call Say("its shape", I2S(GetUnitTypeId(shaped) - 'Edmm') + " " + I2S(GetUnitAbilityLevel(shaped, 'A000')))
        call Has("its shape", shaped)
        call Stats("its shape", shaped)
        call Has("to a slot", hero)
        call Told("its shape")
        call SayB("sent for the claws", IssueTargetOrder(hero, "smart", far))
    endfunction

    private function Again takes string when returns nothing
        call Has(when, kept)
        call Stats(when, kept)
        call SayB(when + ": boots", UnitHasItem(kept, own[0]) and BlzIsItemEquipped(own[0]))
        call Has(when + ": the bag alone", alone)
    endfunction

    private function Save takes nothing returns nothing
        call Has("the claws", hero)
        call Told("the claws")
        set kept = CreateUnit(Player(0), 'H000', 300.0, 900.0, 0.0)
        set own[0] = CreateItem('I000', 300.0, 900.0)
        call BlzUnitEquipItem(kept, own[0])
        call BlzUnitEquipItem(kept, CreateItem('I004', 300.0, 900.0))
        call BlzUnitEquipItem(kept, CreateItem('I002', 300.0, 900.0))
        call BlzUnitUnequipItemFromSlot(kept, EQUIPMENT_LOADOUT_SLOT_RING)
        set alone = CreateUnit(Player(0), 'h002', 500.0, 900.0, 0.0)
        call UnitAddItem(alone, CreateItem('I005', 500.0, 900.0))
        call BlzUnitEquipItem(alone, CreateItem('I004', 500.0, 900.0))
        call Told("kept")
        call Again("before the save")
        call SaveGame("reforged-equipment.w3z")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Again("after the save")
        call BlzUnitUnequipItem(kept, own[0])
        call Again("then off")
        call BlzUnitEquipItem(kept, BlzUnitItemInBagSlot(kept, 0))
        call Again("a ring on")
        call RemoveUnit(kept)
        call Told("after the save")
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-equipment.txt")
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
        local trigger t = CreateTrigger()
        set told = t
        call TriggerRegisterPlayerUnitEvent(t, Player(0), onWorn, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), onOff, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_PICKUP_ITEM, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_DROP_ITEM, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_USE_ITEM, null)
        call TriggerAddAction(t, function Event)
        call At(0.0, function Run)
        call At(2.0, function Orders)
        call At(3.5, function Used)
        call At(5.0, function Dropped)
        call At(7.5, function Shape)
        call At(9.0, function Save)
        call At(14.0, function Write)
        call At(17.0, function End)
    endfunction

endlibrary
