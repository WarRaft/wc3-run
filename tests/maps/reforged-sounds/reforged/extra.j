// What UjAPI hasn't: its natives for the music out of focus and of an
// absolute volume, the cinematics' volume groups.
library ReforgedExtra

    function Absolute takes integer volume returns nothing
        call BlzSetThematicMusicAbsoluteVolume(volume)
    endfunction

    function PauseUnfocused takes boolean pause returns nothing
        call BlzPauseThematicMusicOnFocusLost(pause)
    endfunction

    function Groups takes real volume returns nothing
        call VolumeGroupSetVolume(SOUND_VOLUMEGROUP_CINEMATIC_GENERAL, volume)
        call VolumeGroupSetVolume(SOUND_VOLUMEGROUP_CINEMATIC_AMBIENT, volume)
        call VolumeGroupSetVolume(SOUND_VOLUMEGROUP_CINEMATIC_MUSIC, volume)
        call VolumeGroupSetVolume(SOUND_VOLUMEGROUP_CINEMATIC_DIALOGUE, volume)
        call VolumeGroupSetVolume(SOUND_VOLUMEGROUP_CINEMATIC_SOUND_EFFECTS_1, volume)
        call VolumeGroupSetVolume(SOUND_VOLUMEGROUP_CINEMATIC_SOUND_EFFECTS_2, volume)
        call VolumeGroupSetVolume(SOUND_VOLUMEGROUP_CINEMATIC_SOUND_EFFECTS_3, volume)
        call VolumeGroupSetVolume(ConvertVolumeGroup(15), volume)
        call VolumeGroupSetVolume(ConvertVolumeGroup(-1), volume)
    endfunction

endlibrary
