// A map's assets.bni (src/game/assets.rs): the object data names the
// footman's model and icon by what they are (tests/maps/assets.sh).
library AssetTests initializer Init

    private function Run takes nothing returns nothing
        local unit u = CreateUnit(Player(0), 'h000', 0.0, 0.0, 270.0)
        call SelectUnit(CreateUnit(Player(0), 'hfoo', 200.0, 0.0, 270.0), true)
        call AddSpecialEffect("bundle:22beb7e6088e3a6f4f548d1f24d027c44c0c03493c63d61339c8f566a18f713f.mdx", -400.0, 0.0)
        call SetCameraPosition(0.0, 0.0)
        call SelectUnit(u, true)
        call PreloadGenClear()
        call PreloadGenStart()
        call Preload("made")
        call PreloadGenEnd("Logs\\wc3run-assets.txt")
    endfunction

    private function Init takes nothing returns nothing
        call TimerStart(CreateTimer(), 0.5, false, function Run)
    endfunction

endlibrary
