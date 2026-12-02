// Sounds and music in formats the game's Miles couldn't play, played by
// wc3-run's (win/mss32.rs, game/sounds.rs): FLAC, Ogg Vorbis, WAVs of 24
// bits at 48 kHz in stereo (as a 3D sound) and of 32-bit floats. Each is
// made and started, then a second later its duration and whether it
// plays are written to Logs\wc3run-sounds.txt (tests/maps/sounds.sh).

library SoundTests initializer Init

    globals
        private string array names
        private sound array sounds
        private integer count = 0
    endglobals

    private function Play takes string name, boolean positional returns nothing
        local sound s = CreateSound(name, false, positional, false, 10, 10, "")
        if positional then
            call SetSoundDistances(s, 600.0, 10000.0)
            call SetSoundPosition(s, GetCameraTargetPositionX(), GetCameraTargetPositionY(), 0.0)
        endif
        call StartSound(s)
        set names[count] = name
        set sounds[count] = s
        set count = count + 1
    endfunction

    private function Report takes nothing returns nothing
        local integer i = 0
        local string playing
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i == count
            set playing = "no"
            if GetSoundIsPlaying(sounds[i]) then
                set playing = "yes"
            endif
            call Preload(names[i] + " duration " + I2S(GetSoundFileDuration(names[i])) + " playing " + playing)
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-sounds.txt")
    endfunction

    private function Run takes nothing returns nothing
        call Play("Units\\Human\\Footman\\FootmanYes1.wav", true)
        call Play("Sound\\Interface\\MouseClick1.wav", false)
        call Play("Sound\\Test\\glass.flac", false)
        call Play("Sound\\Test\\glass24.wav", true)
        call Play("Sound\\Test\\glassfloat.wav", false)
        call Play("Sound\\Test\\ring.ogg", true)
        call PlayMusic("Sound\\Test\\music.flac")
        call TimerStart(CreateTimer(), 0.5, false, function Report)
    endfunction

    private function Init takes nothing returns nothing
        call TimerStart(CreateTimer(), 0.0, false, function Run)
    endfunction

endlibrary
