// A map run with features (WC3RUN_FEATURES=wc3run,replacements, tests/maps/features.sh): wc3run's native, and the
// faithful replacements. It writes WC3RunVersion() and a few reals to
// Logs\wc3run-features.txt (tests/maps/features.sh). Without the file its
// script wouldn't load (WC3RunVersion is no native of the game's).
native WC3RunVersion takes nothing returns integer

library FeatureTests initializer Init

    private function Run takes nothing returns nothing
        call PreloadGenClear()
        call PreloadGenStart()
        call Preload("version [" + I2S(WC3RunVersion()) + "]")
        call Preload("sin [" + R2SW(Sin(1.0), 1, 9) + "]")
        call Preload("pow [" + R2SW(Pow(2.0, 0.5), 1, 9) + "]")
        call PreloadGenEnd("Logs\\wc3run-features.txt")
    endfunction

    private function Init takes nothing returns nothing
        call TimerStart(CreateTimer(), 0.0, false, function Run)
    endfunction

endlibrary
