library ReforgedBags initializer Init
    private function Start takes nothing returns nothing
        local unit u = CreateUnit(Player(0), 'Hpal', 0., 0., 270.)
        call SetHeroLevel(u, 5, false)
        call UnitAddItemById(u, 'rat6')
        call UnitAddItemById(u, 'phea')
        call UnitAddItemById(u, 'bspd')
        call UnitAddItemById(u, 'pman')
        call CreateUnit(Player(0), 'hfoo', 200., 0., 270.)
        call ClearSelection()
        call SelectUnit(u, true)
        call FogMaskEnable(false)
        call FogEnable(false)
        set u = null
    endfunction
    private function Init takes nothing returns nothing
        call TimerStart(CreateTimer(), 0.1, false, function Start)
    endfunction
endlibrary
