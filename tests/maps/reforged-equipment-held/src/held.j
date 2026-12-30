// What becomes of bagged and worn items, a line each, to
// Logs\wc3run-reforged-equipment-held.txt at 14.6 s: a backpack that gives the
// bag lost in every way, an item that becomes another where it is, pawned,
// given, dropped at death. At 13.6 s it saves itself, no hero turned (one
// that is, loaded, doesn't turn back in time); at 17 s the game ends.
library ReforgedHeld initializer Init

    globals
        private string events = ""
        private unit packed
        private unit pawner
        private unit giver
        private unit taker
        private unit mortal
        private unit turning
        private unit changer
        private unit saved
        private unit pawnAt
        private item array own
        private integer made = 0
        private item array all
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

    private function Has takes string what, unit u returns nothing
        local integer i = 0
        local string s = "slots"
        loop
            exitwhen i >= UnitInventorySize(u)
            set s = s + " " + Name(UnitItemInSlot(u, i))
            set i = i + 1
        endloop
        set s = s + " | bag of " + I2S(BlzUnitExtendedInventorySize(u)) + ":"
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
        if e == EVENT_PLAYER_UNIT_EQUIP_ITEM then
            set events = events + " +worn"
            set i = BlzGetEquippedItem()
        elseif e == EVENT_PLAYER_UNIT_UNEQUIP_ITEM then
            set events = events + " -worn"
            set i = BlzGetUnequippedItem()
        elseif e == EVENT_PLAYER_UNIT_PICKUP_ITEM then
            set events = events + " +"
        elseif e == EVENT_PLAYER_UNIT_DROP_ITEM then
            set events = events + " -"
        elseif e == EVENT_PLAYER_UNIT_PAWN_ITEM then
            set events = events + " pawned"
            set i = GetSoldItem()
        endif
        set events = events + "(" + Name(i) + ")"
        set e = null
        set i = null
    endfunction

    private function Told takes string what returns nothing
        call Say(what + ": told", events)
        set events = ""
    endfunction

    private function New takes integer id, unit u returns item
        set all[made] = CreateItem(id, GetUnitX(u), GetUnitY(u))
        set made = made + 1
        return all[made - 1]
    endfunction

    private function Hero takes integer id, real x, real y returns unit
        return CreateUnit(Player(0), id, x, y, 0.0)
    endfunction

    // Every item made: held by some unit, on the ground, or no more. None is
    // hidden and nobody's.
    private function Lost takes string what returns nothing
        local integer i = 0
        local integer held = 0
        local integer ground = 0
        local integer gone = 0
        local integer lost = 0
        loop
            exitwhen i == made
            if GetWidgetLife(all[i]) <= 0.0 or GetItemTypeId(all[i]) == 0 then
                set gone = gone + 1
            elseif IsItemOwned(all[i]) then
                set held = held + 1
            elseif IsItemVisible(all[i]) then
                set ground = ground + 1
            else
                set lost = lost + 1
            endif
            set i = i + 1
        endloop
        call Say(what + ": items", "held " + I2S(held) + ", on the ground " + I2S(ground) + ", gone " + I2S(gone) + ", lost " + I2S(lost))
    endfunction

    // A backpack in a usual slot, boots worn, two potions and a ring in it,
    // the usual slots full or not.
    private function Pack takes unit u, integer potions returns item
        local item pack = New('I009', u)
        local item ring = New('I002', u)
        local integer i = 0
        call UnitAddItem(u, pack)
        call BlzUnitEquipItem(u, New('I000', u))
        call BlzUnitEquipItem(u, ring)
        call BlzUnitUnequipItem(u, ring)
        loop
            exitwhen i == potions
            call UnitAddItem(u, New('I005', u))
            set i = i + 1
        endloop
        set ring = null
        return pack
    endfunction

    private function Packs takes nothing returns nothing
        local unit u = Hero('H003', -900.0, 900.0)
        local item pack
        call SayB("no backpack, not worn", BlzUnitEquipItem(u, New('I000', u)))
        set pack = Pack(u, 6)
        call Has("a backpack", u)
        call Stats("a backpack", u)
        call SayB("it may be worn", BlzUnitEquipItem(u, pack))
        call Has("the backpack worn", u)
        call BlzUnitUnequipItem(u, pack)
        call Has("off, not into itself", u)
        call UnitDropItemSlot(u, pack, 3)
        call Has("in another slot", u)
        call Told("a backpack")
        call UnitRemoveItem(u, pack)
        call Has("dropped, full", u)
        call Stats("dropped, full", u)
        call Lost("dropped, full")
        call Told("dropped, full")
        call RemoveUnit(u)
        set u = Hero('H003', -900.0, 600.0)
        set pack = Pack(u, 1)
        call RemoveItem(pack)
        call Has("removed, room", u)
        call Lost("removed, room")
        call Told("removed, room")
        set packed = u
        call UnitAddItem(u, New('I009', u))
        call BlzUnitEquipItem(u, UnitItemInSlot(u, 0))
        call Has("another", u)
        set u = null
        set pack = null
    endfunction

    // The abilities that give them taken, with things inside.
    private function Taken takes nothing returns nothing
        local unit u = Hero('H000', -600.0, 900.0)
        call BlzUnitEquipItem(u, New('I000', u))
        call BlzUnitEquipItem(u, New('I002', u))
        call UnitAddItem(u, New('I005', u))
        call BlzUnitEquipItem(u, New('I001', u))
        call BlzUnitEquipItem(u, New('I003', u))
        call Has("before", u)
        call UnitRemoveAbility(u, 'AEqu')
        call Has("no slots", u)
        call UnitAddAbility(u, 'AEqu')
        call BlzUnitEquipItem(u, New('I000', u))
        call UnitRemoveAbility(u, 'A000')
        call Has("no bag", u)
        call Stats("no bag", u)
        call Lost("no bag")
        call Told("no bag")
        call UnitAddAbility(u, 'AInx')
        call UnitAddItem(u, New('I005', u))
        call UnitAddItem(u, New('I005', u))
        call BlzUnitEquipItem(u, New('I004', u))
        call Has("a bag again", u)
        call UnitRemoveAbility(u, 'AInv')
        call Has("no inventory", u)
        call Lost("no inventory")
        call Told("no inventory")
        call SetUnitOwner(u, Player(1), true)
        call Has("another's", u)
        call Stats("another's", u)
        call SetUnitOwner(u, Player(0), true)
        call RemoveUnit(u)
        call Lost("the unit removed")
        call Told("the unit removed")
        set u = null
    endfunction

    // A wand makes an item another where it is: worn, bagged, in a slot, in
    // the bag the wand itself.
    private function Change takes nothing returns nothing
        set changer = Hero('H000', -300.0, 900.0)
        set own[9] = New('I00E', changer)
        call UnitAddItem(changer, own[9])
        set own[0] = New('I00A', changer)
        call BlzUnitEquipItem(changer, own[0])
        set own[1] = New('I00A', changer)
        call BlzUnitEquipItem(changer, own[1])
        set own[0] = own[1]
        set own[1] = BlzUnitItemInBagSlot(changer, 0)
        set own[2] = New('I00C', changer)
        call UnitAddItem(changer, own[2])
        call SayB("the ability of a worn one", BlzGetItemAbility(own[0], 'AIa3') != null)
        call SayB("none in a bag", BlzGetItemAbility(own[1], 'AIa3') == null and not BlzItemAddAbility(own[1], 'AIa3'))
        call SayB("one more, worn", BlzItemAddAbility(own[0], 'AId2'))
        call Stats("one more, worn", changer)
        call SayB("no more", BlzItemRemoveAbility(own[0], 'AId2'))
        call Has("eggs", changer)
        call Stats("eggs", changer)
        call SayB("the bagged", UnitUseItemTarget(changer, own[9], own[1]))
    endfunction

    private function Changed takes nothing returns nothing
        call Has("the bagged a bird", changer)
        call Stats("the bagged a bird", changer)
        call SayB("the worn", UnitUseItemTarget(changer, own[9], own[0]))
    endfunction

    private function Changed2 takes nothing returns nothing
        call Has("the worn a bird", changer)
        call Stats("the worn a bird", changer)
        call BlzUnitEquipItem(changer, own[1])
        call Stats("the other worn", changer)
        call BlzUnitEquipItem(changer, own[2])
        call Told("birds")
        call Has("a seed", changer)
        call Stats("a seed", changer)
        call SayB("the seed", UnitUseItemTarget(changer, own[9], own[2]))
    endfunction

    private function Changed3 takes nothing returns nothing
        call Has("a tree is bagged", changer)
        call Stats("a tree is bagged", changer)
        call SayB("a tree isn't worn", BlzUnitEquipItem(changer, own[2]))
        call Told("a tree")
        call Lost("changed")
        set own[2] = CreateItem('I00A', GetUnitX(changer), GetUnitY(changer))
        call SayB("one on the ground", UnitUseItemTarget(changer, own[9], own[2]))
    endfunction

    private function Changed4 takes nothing returns nothing
        call Say("one on the ground", Name(own[2]))
    endfunction

    // Pawned at a shop, given to another hero: bagged ones and worn ones.
    private function Trade takes nothing returns nothing
        local integer i = 0
        local unit shop = CreateUnit(Player(PLAYER_NEUTRAL_PASSIVE), 'ngme', 900.0, 900.0, 270.0)
        set pawner = Hero('H000', 900.0, 650.0)
        set giver = Hero('H000', 900.0, -300.0)
        set taker = Hero('H000', 900.0, -450.0)
        loop
            exitwhen i == 6
            call UnitAddItem(pawner, New('I006', pawner))
            call UnitAddItem(giver, New('I006', giver))
            set i = i + 1
        endloop
        set own[3] = New('I004', pawner)
        set own[4] = New('I000', pawner)
        call BlzUnitEquipItem(pawner, own[3])
        call UnitAddItem(pawner, own[4])
        set own[5] = New('I004', giver)
        set own[6] = New('I000', giver)
        call BlzUnitEquipItem(giver, own[5])
        call UnitAddItem(giver, own[6])
        call Has("the pawner", pawner)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD, 0)
        call Told("trade")
        call SayB("pawns the bagged", UnitDropItemTarget(pawner, own[4], shop))
        call SayB("gives the bagged", UnitDropItemTarget(giver, own[6], taker))
        set own[7] = null
        set pawnAt = shop
        set shop = null
    endfunction

    private function Trade2 takes nothing returns nothing
        call Has("pawned", pawner)
        call Say("pawned: gold", I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD)))
        call Has("given", giver)
        call Has("got", taker)
        call Told("the bagged traded")
        call SayB("pawns the worn", UnitDropItemTarget(pawner, own[3], pawnAt))
        call SayB("gives the worn", UnitDropItemTarget(giver, own[5], taker))
    endfunction

    private function Trade3 takes nothing returns nothing
        call Has("pawned", pawner)
        call Say("pawned: gold", I2S(GetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD)))
        call Has("given", giver)
        call Stats("given", giver)
        call Has("got", taker)
        call Told("the worn traded")
    endfunction

    // All falls of an inventory of that kind at death.
    private function Dies takes nothing returns nothing
        set mortal = Hero('H002', 0.0, -900.0)
        call BlzUnitEquipItem(mortal, New('I000', mortal))
        call BlzUnitEquipItem(mortal, New('I002', mortal))
        call BlzUnitUnequipItemFromSlot(mortal, EQUIPMENT_LOADOUT_SLOT_RING)
        call UnitAddItem(mortal, New('I005', mortal))
        call Has("to die", mortal)
        call Told("to die")
        call KillUnit(mortal)
        call Has("dead", mortal)
        call Lost("dead")
        call Told("dead")
        // A dead one that gave its bag by a backpack that falls at death.
        set mortal = Hero('H003', 0.0, -600.0)
        call Pack(mortal, 1)
        call SetItemDropOnDeath(UnitItemInSlot(mortal, 0), true)
        call KillUnit(mortal)
        call Has("a backpack's dead", mortal)
        call Lost("a backpack's dead")
        call Told("a backpack's dead")
    endfunction

    // (With so short a time the game turns it some 7 s after, for 5.5 s.)
    private function Turns takes nothing returns nothing
        set turning = Hero('H001', -900.0, -900.0)
        call UnitAddAbility(turning, 'A004')
        call BlzUnitEquipItem(turning, New('I000', turning))
        call BlzUnitEquipItem(turning, New('I002', turning))
        call BlzUnitUnequipItemFromSlot(turning, EQUIPMENT_LOADOUT_SLOT_RING)
        call BlzUnitEquipItem(turning, New('I00B', turning))
        call SetUnitState(turning, UNIT_STATE_MANA, 200.0)
        call Has("before it turns", turning)
        call Stats("before it turns", turning)
        call Told("before it turns")
        call SayB("it turns", IssueImmediateOrder(turning, "metamorphosis"))
    endfunction

    private function Turned takes string what returns nothing
        if GetUnitTypeId(turning) == 'H001' then
            call Say(what, "itself")
        else
            call Say(what, "another")
        endif
        call Has(what, turning)
        call Stats(what, turning)
    endfunction

    private function Turned1 takes nothing returns nothing
        call Turned("turned")
    endfunction

    private function Turned2 takes nothing returns nothing
        call Turned("back")
        call Told("turned and back")
    endfunction

    private function Save takes nothing returns nothing
        set saved = Hero('H003', -600.0, -900.0)
        set own[8] = Pack(saved, 6)
        call Has("before the save", saved)
        call SaveGame("reforged-equipment-held.w3z")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Has("after the save", saved)
        call Stats("after the save", saved)
        call Told("the save")
        call UnitRemoveItem(saved, own[8])
        call Has("then without", saved)
        call Told("then without")
        call Lost("at last")
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-equipment-held.txt")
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
        call FogEnable(false)
        call FogMaskEnable(false)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_EQUIP_ITEM, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_UNEQUIP_ITEM, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_PICKUP_ITEM, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_DROP_ITEM, null)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_PAWN_ITEM, null)
        call TriggerAddAction(t, function Event)
        call At(0.0, function Packs)
        call At(0.1, function Taken)
        call At(0.2, function Dies)
        call At(0.3, function Change)
        call At(1.0, function Changed)
        call At(1.6, function Changed2)
        call At(2.2, function Changed3)
        call At(2.4, function Trade)
        call At(3.0, function Changed4)
        call At(4.4, function Trade2)
        call At(6.4, function Trade3)
        call At(0.4, function Turns)
        call At(8.5, function Turned1)
        call At(13.4, function Turned2)
        call At(13.6, function Save)
        call At(14.6, function Write)
        call At(17.0, function End)
        set t = null
    endfunction

endlibrary
