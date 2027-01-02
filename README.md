# wc3-run

Runs the original Warcraft III 1.26a (`Game.dll`, 32-bit x86 Windows
code) in a Rust host — its own x86 emulator, PE loader and the Windows API
the game calls — and replaces it a function at a time until nothing of the
original is left (as OpenRCT2 went, but the host is ours from the start).
No Wine; macOS, Windows and Linux. The game's files come from the user's
install; nothing of Blizzard's is in this repository. wc3-launcher runs it
in its own window (macOS) or as a process.

## At a glance

- **Code (`src/`):** `cpu/` (`emu`: the x86 emulator; `compat32`: native
  32-bit as a test reference only; `diff.rs`, `forms.rs`), `mem.rs`,
  `pe.rs`, `loader.rs`, `win/` (the Windows API in Rust: `kernel32`,
  `user32`, `gdi32`, `d3d8/` on wgpu, `opengl32`, `mss32`, `wsock32`,
  `net`, `sound`, `midi`, `x87` …; for a mod's DLLs `files`, `nls`,
  `process`, `slim`, `tls`, `virtual_mem`, `version`; `host/`: running in a host's window),
  `game/` (replaced functions: `softfloat`, `softmath`, `view`, `glyphs`,
  `stages`, `load_save`, `join`, `stpl` …), `inventory.rs`, `jass/` (our JASS VM's host), `hook.rs`,
  `storm.rs`, `contract.rs`, `symbols.rs`, `fonts.rs`, `crash.rs`.
  `matching/` (byte-matched sources), `symbols/`, `inventory/`,
  `tools/` (replays, ghidra), `examples/`.
  Another program's host (`../wc3-we`: World Editor with no window) gives
  functions of its own, asked before ours: `win::provide`.
- **In other programs:** the launcher and VS Code's `wc3` have this library
  in them and run the game by `user::run`, with the player's settings; this
  binary is a developer's, with none.
- **Run:** `wc3-run <the game's folder, or its War3.exe> [args]` (needed in
  it: `Game.dll`, the archives); maps, saves and replays by
  `-loadfile` (never menu clicks in tests). Other commands: `storm`,
  `storm-diff`, `storm-diff-one` (Storm.dll as the reference MPQ reader),
  `replay`, `map-script`, `dis`, `ini` (the game's BNI parser on a file),
  `contract [all]`, `symbols`, `inventory` (Game.dll and Storm.dll marked). Env: `WC3RUN_*` (CPU, JASS, SHADOW,
  DESYNC, FPS, SCRIPT, RENDERER, JOIN, UDP_PORT, SIZE, SHOT …), each
  explained in `docs/`.
- **Test:** `cargo test` (`tests/matching.rs`, `x87.rs`, `fonts.rs`,
  `forms.rs`, `sse.rs`, `winsock.rs`, `kernel32.rs`, `ujapi.rs`, `compat32.rs`,
  `seh.rs`); in-game maps
  `tests/maps/*.sh` (`assets`, `literals`, `jass`, `execute`, `features`, `leak`,
  `saveload`, `sounds`, `strings`; `run-map.sh`, `compare.sh`); Windows
  VM `tests/windows/` (`record.sh`, `check.sh`; ssh `wc3vm`); our binary in the
  Windows and Linux VMs `tests/vm-maps.sh` (before a release); Wine as a
  reference `tests/wine/`; replays `../tools/replays`; a replay's frames a
  second and profile `tests/bench.sh`, `tools/profile.py`;
  a player's random input on a map `tests/player.sh` (before a release: the
  interface's code is reached by nothing else).
- **Related:** jass-vm (the VM), bni-rs (the game's BNI reading), blp-rs
  (ijl JPEG), w3g-rs (replays), storm-rs, wc3-launcher, wc3-host,
  ujapi-cpp (ports of this renderer), Waric (`../Waric`: the same game
  reversed; check how it uses data).

## Rules

- **Verification by determinism:** the game is lockstep, so a replay
  played with the original function and with ours must give the same
  state every tick (`WC3RUN_DESYNC`); every recorded replay turn for turn
  the same.
- **Faithful vs extensions, kept apart** ([extensions](docs/extensions.md)): a
  faithful replacement changes nothing a game can see and is proved (bytes matched, Rust checked against the matched source,
  its contract, the game's tests); an extension is a feature a map asks
  for.
- **No map's code can crash the game** (JASS, AngelScript; 1.26a's natives,
  Reforged's, UjAPI's; saves and loads too). The original's quirks are kept
  only while they don't crash it: where it would fall, the call does nothing
  (or gives 0) and the log says why. Such a crash is ours to close even if the
  original falls the same ([those known](docs/game-dll.md#crashes-to-close)).
- **The emulator everywhere,** the same choices on every OS; native 32-bit
  (`compat32`) only as a test reference.
- **Claims about the game are checked in the game** (test maps, Windows
  VM, Wine as a reference), not taken from docs.
- **Only 1.26a.**
- **Documentation:** this file is the map, the rules and the plan; the rest is
  in `docs/` by topic, a file's own way in its `//!` comment. No reports: what
  was done and measured goes where it's needed (a rule, a gotcha, a table's
  number, "tried" with its reason) or nowhere: git has the rest.

## Plan

What's next, in order. What a topic still lacks, with no turn yet, is at the end
of its file in `docs/` (`## Left`). Done: the line goes, what stays true is
written in `docs/`.

**Now: the game's drawing in Rust, the GPU to the full** (the user's aim,
2026-12-25). In a busy fight the game's one thread holds the frame, the GPU
half idle ([performance](docs/performance.md)), so in order:

1. **The scene drawn from a snapshot in a thread of its own**, at its own rate:
   what frees the frame from the game's thread. There and on
   (`src/win/d3d8/between.rs`). Left: Linux's cursor from the system (as the
   game has it now); a look at a quick screen (over 60 Hz), and at Linux and
   Windows with a real GPU.
2. Smaller, by share: an emitter's step (`Particles_Update`, +0x4f4020) 0.9%;
   a search in grid cells (+0x4a8240) 1.5%, the game's state, to the bit;
   the camera's natives a map calls 50 times a second 1.2%; the device not told its 8
   lights where every light is ours (most of `Lights_Near`'s 1.7%); the
   lights' block made anew where the game sets other ones (half of `snap`'s
   1.9%); a grid over the platforms' list 1%.

**With it:**

- The frame rate measured again on an idle computer, the last released build
  against ours: the bones, the particles, the lamps, `snap` and the heights
  came after 0.0.57 (the extension) and 0.0.33 (the launcher) and aren't
  released.

- A release of both when the user says so.

**Then**, by topic:

- **Game.dll's rewrite**: 290 functions stay the original's, no native among them
  ([what stops them](docs/game-dll.md#left)). The rest run as Rust functions
  with no emulator between (`--features native`,
  [how](docs/game-dll.md#native-functions)), faster than the original under the
  JIT. On in the releases of the extension and the launcher. The guest's
  own code still run is 4-5% of a frame, no function of it 1%.
- **A map's loading**: the data's tables ours whole instead of the lookups one
  by one ([windows-api](docs/windows-api.md#left)).
- **Reforged's API**: its 552 natives over 1.26a's, UjAPI's coverage (384) passed; 177
  are here. The comparison (`tools/api.py`), the order and what's to be decided:
  [reforged-api](docs/reforged-api.md#the-plan).
- **UjAPI's own natives**: 2102 of 2408; the author's AnimeCharacterFight runs
  without UjAPI ([ujapi](docs/ujapi.md#left)).
- **A map's say in the drawing** as natives (`MapGraphics`), and what of the
  frames and transitions isn't checked in the game or on Windows and Linux
  ([extensions](docs/extensions.md#left)).
- **A lobby game against a real Windows client** on another machine: not
  tried.
- A mod's DLLs with our replacements back one at a time
  ([host](docs/host.md#left)).

**The order the user set (2027-01-02):** the natives all over (Reforged's,
UjAPI's), a release, Lua, and only then the crashes a map can cause closed
([those known](docs/game-dll.md#crashes-to-close)) and looked for: every native
called with wrong, gone and extreme arguments. Till then a crash met goes on
that list.

**Later:** our own script language on jass-vm; what a map uploaded to the site
may do (no memory hacks: a sandbox's escape closes the game with a clear
error).

## How it works

The host is a native program. It loads `Game.dll` itself (a PE loader: its
sections at their addresses in the low 4 GB, relocations, imports) and runs
its code as the **guest**:

- **Imports** (`kernel32`, `user32`, `gdi32`, `d3d8`, `ws2_32`, `winmm`,
  `Storm.dll`, `mss32.dll` ...) are thunks into Rust: only the API this one
  game calls, not Windows.
- **Hooks** are the same thunks put at the start of the game's own
  functions: a function replaced in Rust.
- **Verification**: the game is deterministic (lockstep), so a replay
  (`.w3g`) played with the original function and with ours must give the
  same state at every tick.

## Reference

| | |
|---|---|
| [docs/rendering.md](docs/rendering.md) | the picture: wgpu, shadows, lamps, water, the layers view; its switches |
| [docs/performance.md](docs/performance.md) | measuring, where a frame goes, what's ours, what was tried |
| [docs/cpu.md](docs/cpu.md) | the layers, the emulator and its JIT, exceptions |
| [docs/windows-api.md](docs/windows-api.md) | the Windows API in Rust, the loader, replays and the desync check, Ghidra |
| [docs/game-dll.md](docs/game-dll.md) | Game.dll's inventory, the families of replacements, their generator and checks |
| [docs/storm-dll.md](docs/storm-dll.md) | the game without Storm.dll, each of its modules, Storm as the reference MPQ reader |
| [docs/extensions.md](docs/extensions.md) | what the original never did: natives, frames, transitions, a map's features; the game's reading of tables, FDF, JPEG |
| [docs/reforged-api.md](docs/reforged-api.md) | Reforged's natives in jvm: the comparison with UjAPI, the plan |
| [docs/ujapi.md](docs/ujapi.md) | UjAPI's own natives in jvm: what's here, where ours differs, what's left |
| [docs/jass-vm.md](docs/jass-vm.md) | our JASS VM in the game, a map's AngelScript, the debugger, a script's state |
| [docs/saves.md](docs/saves.md) | saving and loading |
| [docs/host.md](docs/host.md) | in another program's window, a mod's DLLs, the display |
