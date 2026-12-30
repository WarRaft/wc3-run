// What Reforged's natives of sounds, music and dialogue give, a line each, to
// Logs\wc3run-reforged-sounds.txt at 12 s: run on ours and on UjAPI, the lines
// compared. At 7 s it saves itself: loaded, it writes the same lines, what's
// asked again after the save among them. At 14 s the game ends: its replay
// does it all once more (tests/maps/reforged.sh). What's played, how loud, is
// read of the mixer's log (tests/maps/reforged-sounds/played.sh).
library ReforgedSounds initializer Init requires ReforgedLines, ReforgedExtra

    globals
        private constant string FILE = "Sound\\Interface\\QuestNew.wav"
        private constant string MUSIC = "Sound\\Music\\mp3Music\\ArthasTheme.mp3"
        private sound first
        private sound second
        private sound killed
        private sound faded
    endglobals

    private function Text takes string what, string value returns nothing
        if value == null then
            call Say(what, "null")
        elseif StringLength(value) > 90 then
            call Say(what, I2S(StringLength(value)) + ": " + SubString(value, 0, 90))
        else
            call Say(what, value)
        endif
    endfunction

    private function Truth takes string what, boolean value returns nothing
        if value then
            call Say(what, "true")
        else
            call Say(what, "false")
        endif
    endfunction

    private function Make takes nothing returns sound
        return CreateSound(FILE, false, false, false, 10, 10, "DefaultEAXON")
    endfunction

    private function Keys takes string what, sound s returns nothing
        call Text(what + ", speaker", GetDialogueSpeakerNameKey(s))
        call Text(what + ", text", GetDialogueTextKey(s))
    endfunction

    private function Set takes string what, sound s, string speaker, string text returns nothing
        call Truth(what + ", set speaker", SetDialogueSpeakerNameKey(s, speaker))
        call Truth(what + ", set text", SetDialogueTextKey(s, text))
        call Keys(what, s)
    endfunction

    private function Faces takes string what, sound s, string label returns nothing
        call Truth(what + ", face", SetSoundFacialAnimationLabel(s, label))
        call Truth(what + ", face's group", SetSoundFacialAnimationGroupLabel(s, label))
        call Truth(what + ", face's file", SetSoundFacialAnimationSetFilepath(s, label))
    endfunction

    // (640: a save with a string of 1280 in the script doesn't load, the
    // game's own: docs/saves.md.)
    private function Long takes nothing returns string
        local string s = "0123456789"
        local integer i = 0
        loop
            exitwhen i >= 6
            set s = s + s
            set i = i + 1
        endloop
        return s
    endfunction

    private function Run takes nothing returns nothing
        set first = Make()
        set second = Make()
        set killed = Make()
        call Truth("a sound there is", first != null)
        call Text("a key of the map's text", "TRIGSTR_002")
        call Keys("none set", first)
        call Set("set", first, "NAME_ARTHAS", "Stand down, Uther!")
        call Keys("another", second)
        call Set("set again", first, "Артас", "TRIGSTR_002")
        call Set("another", second, "", null)
        call Set("a long one", second, "NAME", Long())
        call Set("null", null, "a", "b")
        call Faces("a face", first, "FootmanWhat1")
        call Faces("no label", first, "")
        call Faces("null label", second, null)
        call Faces("null", null, "FootmanWhat1")
        call Set("before the kill", killed, "a", "b")
        call StopSound(killed, true, false)
        call Set("killed", killed, "c", "d")
        call StartSoundEx(null, true)
        call SetThematicMusicVolume(100)
        call Groups(0.5)
    endfunction

    // Both start whole: what the mixer's told.
    private function Fade takes nothing returns nothing
        set faded = Make()
        call StartSoundEx(faded, true)
    endfunction

    private function NoFade takes nothing returns nothing
        set faded = Make()
        call StartSoundEx(faded, false)
    endfunction

    private function Music takes nothing returns nothing
        call PlayThematicMusic(MUSIC)
    endfunction

    private function Quieter takes nothing returns nothing
        call SetThematicMusicVolume(40)
    endfunction

    private function Grouped takes nothing returns nothing
        call VolumeGroupSetVolume(SOUND_VOLUMEGROUP_MUSIC, 0.5)
    endfunction

    private function Whole takes nothing returns nothing
        call Absolute(60)
        call PauseUnfocused(true)
    endfunction

    private function Save takes nothing returns nothing
        call Keys("before the save", first)
        call SaveGame("reforged-sounds.w3z")
    endfunction

    private function MusicAgain takes nothing returns nothing
        call EndThematicMusic()
        call PlayThematicMusicEx(MUSIC, 2000)
    endfunction

    private function Wrong takes nothing returns nothing
        call SetThematicMusicVolume(1000)
    endfunction

    private function Below takes nothing returns nothing
        call SetThematicMusicVolume(-1)
        call Groups(1.0)
        call VolumeGroupReset()
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call Keys("after the save", first)
        call Keys("another after the save", second)
        call Set("set after the save", second, "NAME_UTHER", "Boy!")
        call Faces("a face after the save", first, "FootmanWhat2")
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-sounds.txt")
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
        call At(0.5, function Fade)
        call At(2.0, function NoFade)
        call At(3.0, function Music)
        call At(4.0, function Quieter)
        call At(4.5, function Grouped)
        call At(6.0, function Whole)
        call At(7.0, function Save)
        call At(9.0, function MusicAgain)
        call At(10.0, function Wrong)
        call At(11.0, function Below)
        call At(12.0, function Write)
        call At(14.0, function End)
    endfunction

endlibrary
