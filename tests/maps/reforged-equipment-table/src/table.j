// What a map's own ItemData.slk says of the items, to
// Logs\wc3run-reforged-equipment-table.txt.
library ReforgedTable initializer Init

    private function Of takes integer id returns string
        local item i = CreateItem(id, 0.0, 0.0)
        return GetObjectName(id) + " " + I2S(GetHandleId(BlzGetItemEquipmentType(i))) + " " + I2S(GetHandleId(BlzGetItemTag(i)))
    endfunction

    private function Yes takes string what, boolean value returns string
        if value then
            return what + " yes"
        endif
        return what + " no"
    endfunction

    private function Run takes nothing returns nothing
        local unit u = CreateUnit(Player(0), 'Hpal', 0.0, 0.0, 0.0)
        call UnitAddAbility(u, 'AInx')
        call UnitAddAbility(u, 'AEqu')
        call PreloadGenClear()
        call PreloadGenStart()
        call Preload(Of('rag1'))
        call Preload(Of('rde1'))
        call Preload(Of('phea'))
        call Preload(Of('ratc'))
        call Preload(Yes("slippers worn", BlzUnitEquipItem(u, CreateItem('rag1', 0.0, 0.0))))
        call Preload(Yes("claws worn", BlzUnitEquipItem(u, CreateItem('ratc', 0.0, 0.0))))
        call Preload("agility " + I2S(GetHeroAgi(u, true)))
        call Preload("a random ring " + GetObjectName(ChooseRandomItemExWithFilter(ITEM_TYPE_ANY, -1, EQUIPMENT_TYPE_RING, ITEMTAG_TYPE_ANY)))
        call Preload("the bag " + I2S(BlzUnitExtendedInventorySize(u)))
        call PreloadGenEnd("Logs\\wc3run-reforged-equipment-table.txt")
        set u = null
    endfunction

    private function Init takes nothing returns nothing
        call TimerStart(CreateTimer(), 1.0, false, function Run)
    endfunction

endlibrary
