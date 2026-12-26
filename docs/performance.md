# Frames a second

Where a busy frame's time goes, how to measure it, what's ours already and
what was tried. What's to do next is the [README](../README.md)'s plan alone.

## Measuring

- **The bench**: `tests/bench.sh <the game's folder> <replay> [seconds]`, out
  of sight; `PROFILE=<seconds in>` samples 20 s (macOS), then
  `tools/profile.py` says where the time goes and `tools/share.py` a part's
  share (by our function's name or a range of the game's addresses). It also
  says whether every turn was the recorder's.
- **The GPU**: `WC3RUN_GPU_TIME=1` logs each pass's time by its own clock,
  `=2` the picture's by the world's stages; on a Mac with an AMD GPU
  `tests/gpu-trace.sh <the game's folder> <replay>` does it by Metal's trace.
  It counts what others take of the GPU apart: an IDE beside took 28% of it
  once, and the frame rate with it.
- **The map's scripts**: `WC3RUN_SCRIPTS=1` logs every 20 s what the game runs
  (triggers, callbacks) and the natives, each with its share, its calls, µs a
  call, and which natives a function pays for; `=2` statements too, slower.
- **The busy fight**: `../tools/replays/ours-diablo-dungeon.w3g` (Diablo III
  beta: 164 walkable models, hundreds of lamps). Its map,
  `ours-diablo-dungeon.w3x` beside it, goes into the game's folder as
  `Maps\Test\WorldEditTestMap.w3x` first: another build isn't the replay's.
  `../tools` is in no repo: the files are only on the disk. The melee ones:
  `win-*-ai.w3g`, each needing its map in `Maps\Melee`.
- **A game of links to the install**, never the user's folder: tests write.
- **Runs differ by 5%** with nothing changed, more when the computer's busy:
  compare two builds in turns, several times, look at the load first, and take
  a part's share of the profile, not one frame rate. A sample's own share of a
  guest function is right; what it calls inside the JIT isn't seen under it.
- A game out of focus is paused: `WC3RUN_BACKGROUND=1` or `WC3RUN_ACTIVE=1`.
- The fights of a melee replay: Auto Camera and speed 3X clicked by
  `WC3RUN_SCRIPT` (`2000:move 2563 1973;2002:click 2563 1973;2010:move 2405
  2074;2012:click 2405 2074;2020:click 2405 2074`, back buffer pixels at
  Retina).

## What holds the frame

In the dungeon's fight, at 2880x2160: **the GPU first**, 20 ms a frame (about
47 frames a second, 2026-12-26); with 6 ms of it taken away (the lamps lit by
the vertex) 56, three runs of three. Then the game's one thread, about 17 ms:
work it doesn't do, or gives to the render thread; two thirds of it is the
game's own code emulated, over a thousand functions. Fewer wgpu draws alone
give no frames. (A thread's sample shows it busy, not that it's what holds the
frame: the GPU's time is measured by itself.)

The GPU's 20 ms (AMD Radeon Pro 5500 XT), all but 2.5 the picture's pixels:

| What | ms | Known by |
|---|---|---|
| the lamps lit by the pixel (`world_lights`, `lamp_lights`) | 5.9 | `WC3RUN_PIXEL_LIGHTS=0` |
| the sun's shadows: read 9 times a pixel 4.4, their map 0.9 | 5.3 | `WC3RUN_SHADOWS=0` |
| occlusion, contact shadows, the camera's depth | 1.6 | their passes |
| 4 textures read a pixel, bound or not | 1.0 | only those bound read: a trial |
| multisampling | 0.9 | `WC3RUN_MSAA=1` |
| anisotropic textures | 0.1 | `WC3RUN_ANISO=1` |
| the rest of the picture | about 5 | |

By stages the picture is: doodads 6.1, ground 5.0, fog of war 2.5, the
interface 1.6, units 1.5, sky 1.0 (all of it drawn, though the ground covers
most), the rest under 1.

| Ours | Where | The game's own; compared | Share of the frame, before to now |
|---|---|---|---|
| the bones' animation | `src/game/bones.rs` | `WC3RUN_BONES=0`, `=check` | 8 to 2% |
| the particles' quads | `src/game/particles.rs` | `WC3RUN_PARTICLES=0`, `=check` | 6 to 0.6% |
| the lights near a thing | `src/game/near.rs` | `WC3RUN_NEAR=0`, `=check` | 2.9 to 1.7% |
| heights over platforms | `src/game/platforms.rs` | `WC3RUN_PLATFORMS=0`, `=check` | 40% in a hall of 164, 7.1 to 2.1 in the fight |
| a model's triangles (heights, the cursor) | `src/game/triangles.rs` | `WC3RUN_TRIANGLES=0`, `=check` | 2 to 0.1% |
| a JASS thread's registers | `src/game/registers.rs` | `WC3RUN_REGISTERS=0` | 10% to none |
| a player's units put in a group | `src/game/enumerate.rs` | `WC3RUN_ENUMERATE=0`, `=check` | with the next, 5.8 to 0.8% |
| a filter or condition that only looks, with no thread of the game's | `src/jass/plain.rs`, `on_evaluate` | `WC3RUN_LOOKS=0`, `=check` | |
| what a draw sets, its vertices | `src/game/device.rs` | `WC3RUN_DEVICE=0` | |
| what a draw takes from the device (`snap`) | `src/win/d3d8/gpu.rs` | `WC3RUN_SNAP=check` | 8 to 1.9%, all of `draw` 12.3 to 7.1 |

All of them checked in the game with nothing different, the turns too.

## Rules

- **To the bit** for what the game's state reads (bones, heights, triangles);
  the picture alone may differ in a last bit.
- **The game's FPU is at 53 bits**, not 24 (`D3DCREATE_FPU_PRESERVE`): `f64`
  between, `f32` only where the game stores one.
- **A check that never logged never ran**: look for its count, not only for no
  differences.
- **The game places a platform's model for the first height of each frame**
  (`Platforms_Unplace` takes the mark off): its animation's step, its bones.
  Ours leaves those far from the segment unplaced; what draws them or asks of
  them places them.

- **A function "only looks" by a list of natives** (`LOOKS`): one goes in when
  nothing it calls reads the running thread or the trigger's stack.

## Tried, or not worth it

- **Draws merged**: a copy's vertices are its own, so the second's indices
  must be rebased, which costs more than the draw it saves; nothing simply
  follows.
- **Particles' quads in the vertex shader**: under 0.6% to win, for a second
  way through every pass (shadows, reflections).
- **Ribbons**: 0.02%.
- **The bones by worker threads**: 2% at most, and what's attached and the
  heights would wait for them.
- **Waiting for less at a present**: the game's thread hardly waits there.
- **More triangle or sphere work for heights**: what's left is reading each
  sphere; a grid over the list would win 1%.

## Counted

A frame of the dungeon's fight, ~1040 draws (2026-12-25): 76 to 101 have
bones; the opaque still ones are 353 draws of 40 different (mesh, textures,
states); the 485 blended ones must keep their order, only neighbours join.
Lost Temple: ~385 draws, 130 opaque still of 47 to 53 different.

Its scripts (2026-12-26): 3.4% of the time, the VM itself 0.6%. Blizzard.j's
`GetUnitsOfTypeIdAll` asks for the units of each of 16 players, so a mana
trigger of the map is 1.4 ms at once (6 before ours); the inventory's camera
1.5%, 50 times a second: `PanCameraToTimed` 96 µs, `GetLocationZ` 38,
`GetUnitLoc` 26, `SetCameraField` 22 a call.

Copies in one instanced draw (2026-12-26): ~1040 draws are 710, Lost Temple's
371 are 287; a quarter less of uniforms sent (980 to 740 KB), recording 1.64 to
1.54 ms a frame. The render thread, the GPU's time and the frame rate stay as
they were (the GPU's is the pixels').
