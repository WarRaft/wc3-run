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
  Its checksums are of 2026-12-30, by the game's own VM (`WC3RUN_JASS=0`;
  ours gives the same): as recorded it had our VM's reals of before, not
  quite the game's, and differed from turn 175.
  `../tools` is in no repo: the files are only on the disk. The melee ones:
  `win-*-ai.w3g`, each needing its map in `Maps\Melee`.
- **A game of links to the install**, never the user's folder: tests write.
- **Runs differ by 5%** with nothing changed, more when the computer's busy:
  compare two builds in turns, several times, look at the load first, and take
  a part's share of the profile, not one frame rate. A sample's own share of a
  guest function is right; what it calls inside the JIT isn't seen under it.
- **How even it is**, with `WC3RUN_FPS=1` too: a frame's work with a step of
  the game's (25 ms) and between steps, and how many of a 60 Hz screen's
  pictures had nothing new (`shown:`, the render thread's: what's seen).
- A game out of focus is paused: `WC3RUN_BACKGROUND=1` or `WC3RUN_ACTIVE=1`.
- The fights of a melee replay: Auto Camera and speed 3X clicked by
  `WC3RUN_SCRIPT` (`2000:move 2563 1973;2002:click 2563 1973;2010:move 2405
  2074;2012:click 2405 2074;2020:click 2405 2074`, back buffer pixels at
  Retina).

## What holds the frame

In the dungeon's fight, at 2880x2160 (AMD Radeon Pro 5500 XT, 2026-12-27):
**the game's one thread**, about 15 ms a frame (67 frames a second): work it
doesn't do, or gives to the render thread, is what gives frames; two thirds of
it is the game's own code emulated, over a thousand functions. Fewer wgpu draws
alone give none. The GPU held it first till its pixels were made cheaper (46
frames a second, three runs of three); now it takes 9.7 ms. (A thread's sample
shows it busy, not that it's what holds the frame: the GPU's time is measured
by itself.)

**The game holds itself to 200 frames a second**: its option `maxfps`
(registry, `Video`; 200 when it isn't there), a frame no sooner than 1000 /
maxfps ms, whole, after the last (`Engine_Loop`, `Engine_SetFrameInterval`).
A quiet melee map gets to 180-190 so, its thread asleep a quarter of the time: to
measure one, `maxfps` in `WC3RUN_REGISTRY`'s file (`[hkcu\software\blizzard
entertainment\warcraft iii\video]`, `maxfps=4,1000`).

**The mouse moving counts**: macOS's events are taken on the game's thread, and
a measure with a still mouse doesn't see what they cost. winit's own turn took
13 ms with it moving, up to 60 times a second (the fight at 92 frames a second,
not 163); ours (`host::turn`) takes 0.3 (167). `WC3RUN_FPS=1` logs it
("pumping the host's events").

A frame with a step of the game's in it takes 5 ms more than one between, and
a busy computer makes all of them longer: then the screen has nothing new at
some of its refreshes. With the render thread's own beat
(`src/win/d3d8/between.rs`) that's 7-8% of them
where it was 26-28%, the game's thread at 47 frames a second both times; at 64
there's nothing to win on a 60 Hz screen. Filling the gaps alone, each frame of the
game's still drawn as it comes, was tried: 22% to 19%, the next frame comes
before a picture between is worth it. Whether the game's thread itself gets
faster isn't known: the runs differed more by the computer's load.

Its time by the world's stages is in the log with `WC3RUN_FPS=1` (`the game's
thread by stages`; `tests/bench.sh` has it on), ms a frame, before and after
`src/game/ground.rs` and `water.rs` (`WC3RUN_GROUND=0`: before):

| Stage | The dungeon's fight | Lost Temple | Plunder Isle |
|---|---|---|---|
| ground | 1.63 -> 0.45 | 0.47 -> 0.21 | 0.44 -> 0.17 |
| fog of war | 0.70 -> 0.46 | 0.42 -> 0.33 | 0.31 -> 0.22 |
| water | 0.02 | 0.13 | 0.21 -> 0.15 |
| frames a second | 60 -> 67 | 140 -> 149 | |

What was slow is the game's way to a draw, not the vertices: written again each
frame they're a small part, so they aren't kept in buffers of their own. What's
left of the fog of war is mostly its textures, other ones nearly every frame.

The same picture for half the GPU's time (`WC3RUN_SPARE=0`: as before, 19.9
ms; `=check`: a frame in a hundred both ways, no pixel other):

- **Shaders with no checks of wgpu's** (`create_shader_module_trusted`): a
  counter in every loop, a clamp at every index cost 2 ms; a loop isn't
  unrolled with it, the sun's 9 samples written out gave 1 more.
- **One texture's stage known to the shader** (`One`): nearly every draw has
  one, and the whole of D3D's stages with an array of 4 textures took the
  registers. With the next the picture went from 13.5 to 7.5 ms.
- **The sun's map in short** (`RANGE_WGSL`, 0.4 ms): the nearest and farthest
  depth around each 8x8 texels: a pixel all in the sun or all in the shade
  reads one texel, not 9 samples. Not on GL.
- **The alpha test before the light**, black by its texture without it: the
  fog of war's pass 2.5 to 0.4 ms.
- **The depth of what's whole first** (`First`, about 1 ms): what's behind it
  isn't lit. Where something seen through that writes its depth stands before
  it, nothing is spared (`First::Veil`, by the stencil): without that a wall
  between two layers of the ground took away the farther one, a few hundred
  pixels at the edges off by a few of 255.

The GPU's 9.7 ms: the picture 6.7 (doodads 1.9, ground 1.3, the depth first
1.0, units 0.7, the interface 0.4, sky 0.3, fog of war 0.2), the sun's map 0.9
and 0.4, occlusion with its blur 1.3, the camera's depth 0.3.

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
| the fog of war's bytes and the shadow map's added | `src/game/fog.rs` | the self-test | the emulator's MMX, 3.8% in the fight, 10.5 in a melee map, to 0.4 |
| what a draw takes from the device (`snap`) | `src/win/d3d8/gpu.rs` | `WC3RUN_SNAP=check` | 8 to 1.9%, all of `draw` 12.3 to 7.1 |

All of them checked in the game with nothing different, the turns too.

## Loading a map

The game's one thread, busy all the while. Seconds (2026-12-28, a Mac): the
dungeon's map 3.5, the game's `WorldEditTestMap` of 57 MB 5.7, a melee map
with many units of its own 2.4 (8.7, 11.7 and 5.6 before what's below).

| What | Where | Off, compared | Took |
|---|---|---|---|
| the strings: their list grew by 8 entries, copied whole each time, in each of some ten readings of `war3map.wts` | `src/game/trigger_strings.rs` | | up to 2.7 s |
| an object's fields by name: every field asked again for each name and unit | `src/game/meta.rs` | `WC3RUN_META=check` | 1.2-2.4 s |
| the textures' JPEG pictures: decoded on threads, waited for where they're drawn | `src/game/pictures.rs` | `WC3RUN_PICTURES=0` | 0.4-1.4 s |
| the wait for the menu's sounds: the mixer fades them itself | `src/game/silence.rs` | `WC3RUN_SILENCE=0` | 0.7 s |
| the cliffs' normals: each vertex compared with every one | `src/game/normals.rs` | `WC3RUN_NORMALS=0`, `=check` | up to 0.3 s |

- **Not the vsync**: every step of the bar shows a picture, but the window's
  surface doesn't wait for the screen (`Immediate`, else `AutoNoVsync`); the
  thread waits for the render thread 1% of the time.
- What's left is spread: the game's own functions, files unpacked, memory.

To measure: `WC3RUN_FPS=1`, `map loaded in`, on a quiet computer (while a build
ran, 24.6 s were read for 8.7); a map that waits for a key says it only after
it, unless `WC3RUN_SCRIPT` has a step by `+`.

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
