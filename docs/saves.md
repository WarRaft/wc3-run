# Saving and loading

How the game's saves behave here and on Windows. What our VM and the frames
put in a save: [jass-vm.md](jass-vm.md), [extensions.md](extensions.md).

## `-loadfile` of a save

The game itself starts maps and replays (`.w3g`) from `-loadfile`; a save
(`.w3z`) it takes for a map. In wc3-run a save given so loads as from the
menu, nothing clicked (`src/game/load_save.rs`): any save, a map's own too
(`Save\Profile1\CustomSaves\<map>\X.w3z`, its `SaveGame`'s). The game's
description of a game holds 53 characters of the path and the menu lists only
`Save\Profile1\X.w3z`, so such a save is given by a short name,
`Save\wc3run-loadfile.w3z`, that our files take for it (`win::fs::alias`),
nothing copied. Tests load saves this way, not by keys.

## What the game itself does (on Windows too)

- The random numbers after a load are a new seed's: a run's not the next's.
- A walking unit is a ten-thousandth off where it was.
- `LoadGame` from a map started by `-loadfile`, and `-loadfile` of a save,
  don't load.
- Only the first `SaveGame` of a game is written (its flag at the JASS VM
  +0x3E4, set by the native, 0x6F3BBEE0): a map calling it twice has the first
  file alone, with the game's VM and with ours. A game loaded from a save
  writes one again.
- A save with a string of 1280 characters in the script doesn't load: the
  game reads on from the wrong place, its memory grows and it hangs or falls.
  One of 640 loads; where between is the limit isn't looked for.
- The save is written by overlapped writes on a completion port: with
  ReadFile and WriteFile not telling it they're done, the game hangs after
  saving.

## `S2I`

The game's `S2I` is MSVCR80's `atoi`. Visual C++ 2005's CRT saturates
(`2147483648`, `99999999999` are 2147483647; `-2147483649` is -2147483648;
`\v` is a space), and our MSVCR80 does the same. The reference is
`tests/wine/atoi.c`, built with VC8's static CRT (`/MT`: the same code as
MSVCR80, Wine's own msvcr80 not in the way) and run under Wine.

## A sleep that ends at the save

A thread's sleep is timed by the clock, not the game's time, and its timer
doesn't wake it: a command of the player (0x62, 0x6F43F620: the execution's
two ids and its count of wakes, +0x90) does, a turn later (0x6F447700). A
save made between the two has neither, and the thread, loaded, sleeps for
good: the game on Windows lost 4 of 200 sleeps ending 1.9-2.7 s with a save
at 2 s. With the computer busy the game's time falls behind the clock and the
sleeps catch up at once: all 200 lost then. So the tests with a sleep across
a save (`reforged.sh`, `execute.sh`) are run one at a time.

## Not the same after a load

The game's own, found so with its own code (`WC3RUN_REPLACE=0`) as with ours:

- The game draws a new seed when it loads: `GetRandomInt` and an attack's dice
  give others each time, and an attack begun after it lands up to 0.15 s later.
- A periodic timer whose function calls `SaveGame` runs that turn again: its
  function is called once more at once. So a test saves by a timer of its own,
  once, between its steps, with no fight on.

## Checked

`tests/maps/saveload.sh`: the map `tests/maps/saveload` saves itself and
writes its state at 3 s, its save loaded writes it again: globals, a
hashtable, an array, a unit walking, a timer, a thread asleep across the
save, Player 2's AI counting into its gold
(`map/wc3run-saveload.ai`; the map is melee in `war3map.w3i` so a computer
gets an AI). Game.dll's own functions, ours, our JASS VM (`WC3RUN_JASS=1`)
and the game on Windows give the same files (the VM of `tests/windows`, when
`ssh wc3vm` answers; there loaded from the menu by keys,
`tests/windows/keys.sh`).
