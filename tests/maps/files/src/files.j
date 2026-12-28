// What a map may write (src/win/fs.rs, src/game/preload.rs;
// tests/maps/files.sh): each name tried with PreloadGenEnd. A line in it
// would be a command where a system reads one (a .bat, a shell's profile).
library Files initializer StartFiles
    function Write takes string name returns nothing
        call PreloadGenClear()
        call PreloadGenStart()
        call Preload("\")\necho " + name + "\n//")
        call PreloadGenEnd(name)
    endfunction

    function Tries takes nothing returns nothing
        // A map's own files.
        call Write("wc3run-files\\kept.txt")
        call Write("wc3run-files\\kept.pld")
        call Write("wc3run-files\\kept")
        call Write("C:\\wc3run-files\\kept.txt")
        // Out of the game's folder.
        call Write("Z:\\tmp\\wc3run-files\\z.txt")
        call Write("z:/tmp/wc3run-files/slashes.txt")
        call Write("\\\\?\\Z:\\tmp\\wc3run-files\\long.txt")
        call Write("C:..\\wc3run-files\\up.txt")
        call Write("..\\..\\..\\..\\Z:\\tmp\\wc3run-files\\dots.txt")
        // Programs, what the game loads as one, its data.
        call Write("wc3run-files\\bad.mix")
        call Write("wc3run-files\\bad.asi")
        call Write("wc3run-files\\bad.m3d")
        call Write("wc3run-files\\bad.flt")
        call Write("wc3run-files\\bad.DLL")
        call Write("wc3run-files\\bad.exe")
        call Write("wc3run-files\\bad.bat")
        call Write("wc3run-files\\bad.txt.cmd")
        call Write("wc3run-files\\bad.bat.")
        call Write("wc3run-files\\bad.bat ")
        call Write("wc3run-files\\bad.bat::$DATA")
        call Write("wc3run-files\\bad.exe:x.txt")
        call Write("wc3run-files\\bad.mpq")
        call Write("wc3run-files\\bad.j")
        call Write("wc3run-files\\bad.w3x")
        call SaveGame("..\\..\\wc3run-files\\save")
        call PreloadGenClear()
        call PreloadGenStart()
        call Preload("done")
        call PreloadGenEnd("Logs\\wc3run-files.txt")
    endfunction

    function StartFiles takes nothing returns nothing
        call TimerStart(CreateTimer(), 1, false, function Tries)
    endfunction
endlibrary
