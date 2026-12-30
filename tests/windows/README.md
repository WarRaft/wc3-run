# The game on Windows: the reference

A Windows VM (Parallels, Windows 11 x64; any will do) runs the original
game for what neither wc3-run nor Wine can settle: replays recorded on
Windows, played in wc3-run turn by turn (`WC3RUN_DESYNC=1`, with
`WC3RUN_REPLACE=1`; `SHADOW=1 check.sh`: shadowed too).

Set up once (PowerShell as administrator in the VM): OpenSSH's server
(`Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0`, the
service automatic), the Mac's key in
`C:\ProgramData\ssh\administrators_authorized_keys` (only the
administrators and SYSTEM may read it), a firewall rule for port 22, no
sleep. The Mac's `~/.ssh/config` names it `wc3vm`. The game copied to
`C:\Games\WC3` (`tar -cf - . | ssh wc3vm "tar -xf - -C C:/Games/WC3"`, a
few seconds), these files to `C:\Games`.

A program run over SSH has no desktop: the game, the keys and the screen
shots run in the user's session as a scheduled task (`schtasks /create
... /it`, then `/run`), the user logged in.

- `run.cmd [file]`: the game in a window, `-loadfile <file>` (a map, a
  `.wgc`, a replay).
- `keys.sh <delay ms> <key>...`: keys to the game's window
  (`tests/wine/keys.exe`, copied to `C:\Games`).
- `shot.sh <png>`: the VM's screen (`shot.ps1`).
- `record.sh <wgc> <seconds> <out.w3g>`: a game of a `.wgc` played that
  long, ended from the menu (F10, End Game, Exit Program, Exit: the
  replay is written as the game ends), its replay fetched.
- `wgc.py <out> <speed> <map>`: a `.wgc` of two computers (human, orc)
  and an observer (the plugin's `[test] player<N>=` writes the same).

Found (2026-12-01):
- A replay of a game at a `.wgc`'s speed above 100% (`speed=4`) doesn't
  play as it was played: its checksums differ from the second turn, in
  wc3-run with the game's own functions, the same for one recorded on
  Windows (the game's settings in a replay hold the lobby's speeds only).
  At `speed=1` they're the same: replays for checks are recorded at 1.
- `(2)HillsOfGlory`, two computers and an observer at 100%, recorded on
  Windows: 698 turns the same in wc3-run with every replacement on and
  shadowed (65,000,000 calls, none different). `(2)PlunderIsle` the
  same way (`record.sh`, 2 minutes): 1101 turns the same, 80,000,000
  shadowed calls, none different.
- Six more, 4 minutes each at 100% (`record.sh`, `check.sh` three at a
  time), every turn the same in wc3-run with every replacement on and
  shadowed, no call different:

  | Map | Computers | Turns |
  |---|---|---|
  | (2)BootyBay | undead, night elf | 2147 |
  | (2)Harrow | human, undead | 2159 |
  | (2)OgreMound | night elf, orc | 2167 |
  | (3)Nighthaven | human, orc, night elf | 2169 |
  | (4)LostTemple | human, orc, undead, night elf | 2151 |
  | (4)Duskwood | undead, night elf, human, orc | 2150 |

  The shadow checks caught a replacement built wrong at once (a constant
  changed to see a test fail, and the binary rebuilt with it by `cargo
  test`): `SoftFloat_Reciprocal`, `SoftFloat_Div` differing, the call and
  its caller logged.
- Replays are kept out of the repository (the game's data): in
  `../tools/replays` (`win-*.w3g` recorded on Windows).
