# The Windows API, replays, replaced functions

What Game.dll sees of Windows, in Rust (`src/win`, a module per DLL): only
what this one game calls. Then the tools to look into a run, the replay
check, and how a function of the game's is replaced (`src/game`). Each
source file's `//!` comment has its own details; here is what spans them.

## Thunks and host calls

- **What the game calls:** `inventory/imports.tsv`: 1.26a under Wine with
  `WINEDEBUG=+relay` (menu, a melee map, quit), each system function with
  the module that called it and how often: 210 of the ~900 in the import
  tables. COM methods (D3D8, DirectSound) go through vtables, unseen by
  relay.
- **A thunk** (`Cpu::thunk`) is an address of the guest's that runs a Rust
  handler with the guest's ESP (the arguments), ECX and EDX (`thiscall`,
  `fastcall`); EDX:EAX goes back, `stdcall`'s arguments are popped, EBX,
  ESI, EDI, EBP kept. A handler may call guest code back (a window
  procedure, `qsort`'s comparison), nested as deep as needed. What a switch
  costs: `examples/switch_cost.rs`.
- **Not written yet:** an import of it stops the game when it's called:
  `missing: kernel32.dll!InitializeCriticalSection(...) called from
  storm.dll+0x23823`. `GetProcAddress` gives NULL for it. A COM method not
  written says so and stops too.
- **A system DLL is always ours** (`kernel32::is_system`), never a file of
  its name beside the game: repacks carry msvcr80.dll and d3d8.dll
  (wrappers), and the real msvcr80 wants functions of kernel32 the game
  never does.

## The loader and memory

- **Memory** (`src/mem.rs`, `src/os.rs`): the guest's range (0x100000..0xFFF00000)
  is reserved at start, before the host's malloc can land in it, and handed
  out as `VirtualAlloc` does. On Windows it's reserved in pieces, committed
  64 KB at a time; no call may cross a reservation.
- **Modules** (`loader.rs`): found in the game's folder, mapped at their
  bases (relocated if taken), imports bound to each other's exports and to
  `win`'s thunks; `DllMain`s run, then `GameMain`, on a TEB/PEB of ours.
- **War3.exe isn't run, nor needed**: `play` (`lib.rs`) does what it did;
  only its headers are at 0x400000 (`loader::program`), its name is what
  `GetModuleFileName(NULL)` gives.
- **Storm.dll isn't loaded** unless something needs its code (a module of
  ours is at its place: storm-dll.md, "Without Storm.dll"). When it is, it
  must be loaded as at the process's start (`lpReserved` not NULL): else it
  builds its MPQ crypt table from another seed and finds no file in any
  archive ("Warcraft III was unable to initialize").

## The C runtime

- msvcr80 (`win/msvcr80.rs`) has everything Game.dll and Storm.dll import,
  the files too (`FILE *`: `stdio` there); its exceptions
  (`_except_handler4_common`, `__CxxFrameHandler3`) are in `win/seh.rs`
  (cpu.md, "Exceptions").
- It's called millions of times in a loading (`toupper`, `strncmp`,
  `_vsnprintf`, `memcpy` ...), so it reads strings in place and formats into
  a buffer of the thread's: a heap copy a call was once most of the host's
  malloc. Compiled code calls its thunks itself (cpu.md).
- **The FPU** (`win/x87.rs`): a guest thread starts with Windows' control
  word 0x27F (53-bit precision). The game makes its device with
  `D3DCREATE_FPU_PRESERVE`, so Direct3D doesn't set single precision. The
  math isn't bit-exact with msvcr80 where Windows takes its SSE2 way; the
  simulation doesn't rest on those bits (its floats are software ones:
  `src/game/softfloat.rs`), and replays recorded on Windows play the same.

## Threads and waits

- A guest thread is a host thread with a TEB of its own. Events, mutexes,
  semaphores and waits are over one lock (`win/sync.rs`).
- **Two kinds don't wait on that lock's condvar**, since waking every
  waiting thread (about 15) each time took a third to a half of the main
  thread: critical sections (in the guest's own RTL_CRITICAL_SECTION, a
  condvar a section, one sleeper woken a leave; the C runtime's `_lock`s
  too) and completion ports (Storm's pool of 16 threads in
  `GetQueuedCompletionStatus`; one waiter woken a completion).
- Multimedia timers run on threads of their own (`win/winmm.rs`).
- In the background the game sleeps 50 ms a frame (`Sleep(50)`, back at
  Game.dll +0x6c68e8); that sleep is skipped while a map loads (from its
  file opened to the first frame drawing a world in perspective), so a
  loading takes the same time in front and behind.

## Files and registry

- **Paths** (`win/fs.rs`): the game's folder is `C:\Warcraft III`, other
  paths go under `~/.wc3-run/c`, `Z:` is the host's; names without case.
- **What may be written** (`fs::to_write`, the one gate of every function
  that makes, moves or deletes a file): only in the game's folder and in
  drive C's, never on `Z:`, never a program, a library or an archive (by
  the extension). A map names files too. `PreloadGenEnd`
  (`game/preload.rs`) writes only with `WC3RUN_PRELOAD=1`: without it the map
  goes on, no file is made. With it it's narrower: texts only (`.txt`, `.pld`, `.ini`,
  `.log`, `.sav`, `.dat`, `.csv`, `.json`, none). In the original it writes
  any name, and Miles loads every `.mix`, `.asi`, `.m3d`, `.flt` in the
  game's folder: a map's own code at the next start. Our Miles loads none.
  A refused name is a warning in the log. Checked: `tests/maps/files.sh`.
- `GetFileAttributes` says `redist\miles` is there: the game looks for it
  before any sound.
- **The registry** is in memory; `WC3RUN_REGISTRY=<file>` keeps the game's
  own key in that BNI file (`win/advapi32.rs`). The launcher's is `game.bni`
  in its settings folder; the host's video values are put over it each
  start.

## Windows and input

- user32's classes, window procedures, a queue per thread, timers
  (`win/window.rs`); the host's window is winit's (`win/host.rs`), its
  events pumped into the guest's queues on the main thread. Drawing:
  rendering.md.
- **The pump is rare on purpose:** at a frame, 16 ms at least from the last
  turn's end, else 50 (`pump_frame`, `pump`). AppKit's loop pumped every
  frame blocks till the display's next refresh (12 ms a turn).
- **Active or not:** a new window is brought to the front and the game told
  (`WM_ACTIVATEAPP`). macOS may say a new window lost the focus as it got
  it, so the system is asked each turn too (`App::focus_check`); a click or
  a key in a window the game thinks is in the background makes it active.
- **The cursor** starts in the window's middle (at 0,0 the game scrolls the
  camera to the map's corner) and is kept 32 pixels off the edges when the
  mouse leaves (at an edge or outside, the game scrolls toward it). The
  system's is hidden over the window: the game draws its own.
- **Text** is typed in any language (`game/typing.rs`; the check:
  `../tools/replays/ours-harrow-chat-cyrillic.w3g`), pasted and copied as
  UTF-8 (`win/clipboard.rs`: asked on a thread of its own with the window's
  events taken meanwhile, since on X11 and Wayland the text copied may be
  the launcher's own, answered by its window's loop), and drawn whatever
  font has it (`game/glyphs.rs`, `fonts.rs`). No shaping or direction:
  Arabic letters stand alone, Hebrew goes left to right.
- The system's fonts are one way on all three systems, not Core Text;
  `tests/fonts.rs` checks them (`WC3RUN_FONTS_TGA=<file>` to look).

## Sound

- Miles (6.1d) is ours: `win/mss32.rs` (streams, 2D and 3D samples, the
  mixer), `win/midi.rs` (the tilesets' ambient sounds). A map's sounds and
  music may also be `.ogg`, `.flac` and WAVs the game's Miles refused
  (`game/sounds.rs`); the check: `tests/maps/sounds` (`sounds.sh`).
- `WC3RUN_MILES=1` loads the real one, played through waveOut
  (`win/sound.rs`; DirectSound says there's none). It names its threads by
  MSVC's debugger exception (`RaiseException(0x406D1388)`), which with no
  debugger just returns.

## Network

- Winsock 1.1 on the host's sockets (`win/wsock32.rs`, `win/net.rs`), and
  what the game hosts by: `AcceptEx` (mswsock), `WSARecv`/`WSASend` with
  OVERLAPPED and a completion port, each pending operation a host thread
  waiting for its socket. A non-blocking connect says WSAEWOULDBLOCK, as
  Windows does. `SO_UPDATE_ACCEPT_CONTEXT` and `SIO_UDP_CONNRESET` do
  nothing. Checks: `tests/winsock.rs`; two clients on one Mac, one hosting a
  LAN game, the other finding and joining it.
- **Two clients on one machine** share UDP 6112, but a reply to it reaches
  one of them: `WC3RUN_UDP_PORT=6113` puts the second's elsewhere.
- **Joining with no menu** (`game/join.rs`, `WC3RUN_JOIN=<player name>`):
  the first game the launcher announces is joined. Hidden till the loading
  screen, the black shows `WC3RUN_WAITING`'s lines (the launcher's words;
  `\n` between lines) and the time since the start: the bot waits up to a
  minute for a slow player's game. The score screen left, the game closes
  (`score_left`) and the launcher comes back; the screen's own end is no
  call to hook: OK hides it (`CScoreScreen_Show(0)`, 0x6f58caa0, also called
  once as it's made by `CScoreScreen_Ctor`, 0x6f57e750), its destructor
  runs only as the game closes.
- To try it: `wc3-host` with `WC3HOST_AUTOSTART=1`; two on one machine:
  `WC3HOST_AUTOSTART=2`, `WC3HOST_UDP_PORTS=6112,6114`, the second game
  `WC3RUN_UDP_PORT=6114`.

## Looking into a run

| Variable | What |
|---|---|
| `WC3RUN_TRACE=1` | every call to the system's functions; `=CreateFile,_fullpath` only names having one of these |
| `WC3RUN_STRINGS=1` | with the trace: the strings on the guest's stack |
| `WC3RUN_STOP=<addr>` | stops there with the registers |
| `WC3RUN_PROBE=<addr>:<len>` | prints the registers each time and goes on (`len`: the bytes of whole, non-relative instructions moved out) |
| `WC3RUN_DUMP=<ptr>:<n>` | with a probe: the words a pointer points to |
| `WC3RUN_PROBE_MEM=ebx+c:180,esp+0:20` | with a probe: the bytes at a register plus an offset (hex); `esi+1ec>20:40` at 0x20 of what the word there points to |
| `WC3RUN_SHOT=<file.bmp>` | frame 100 (`WC3RUN_SHOT_FRAME`) written there |
| `WC3RUN_SCRIPT=<when>:<action>;...` | input as the host window gives it (below) |
| `WC3RUN_ACTIVE=1` | the game never told it's in the background (a terminal keeps the focus) |
| `WC3RUN_BACKGROUND=1` | out of sight: no window, Dock icon or sound, focus and mouse left alone, `WC3RUN_ACTIVE` with it; `shot` works |
| `WC3RUN_PRELOAD=1` | `PreloadGenEnd` writes its file (our tests' maps tell by it); without it a map writes none |
| `WC3RUN_WATER_STILL=1` | the water's picture and ripples held: two runs' pictures compared to the byte (`tests/maps/reforged-water/shots.sh`) |
| `WC3RUN_FPS=1` | frames a second, and the main thread's `Sleep`s (asked, slept) |
| `WC3RUN_GLCHECK=1`, `WC3RUN_TEXLOG=1`, `WC3RUN_DRAWLOG=<texture>` | the OpenGL reference (`WC3RUN_RENDERER=gl`): errors after draws, texture uploads, the whole state when that texture is drawn |

- **`WC3RUN_SCRIPT`** (`script` in `win/host.rs`): *when* is a frame,
  `<n>ms` after the first frame (for menus: the frame rate is the
  machine's), or `+<n>ms` after the map is seen (no key is waited for
  then). Actions: `move`, `click`, `rclick`, `dclick`, `drag`, `wheel`,
  `key`, `chord 11 56` (keys held together: Ctrl+V), `type <text>`, `shot`,
  `dump` (the next frame's draws as `WC3RUN_DRAWDUMP`'s), `focus 0`
  and `focus 1` (the window to the background, to the front), `close`. Places are
  logical pixels of the client area, or parts of it (`click 0.5 0.25`). A
  press comes 3 frames after the cursor, its release 3 later: a button
  takes it only once the cursor's over it. A `drag x1 y1 x2 y2` moves a frame
  at a time, as a hand does. A launcher gives steps as the
  game goes by `host::act`.
- **A fault in guest code** is told by `crash.rs`: the place, the registers,
  the return addresses scanned from the stack (the game keeps no frame
  pointers).
- **Units on their way**, tick by tick (searches, waits, tries):
  `tests/maps/moves-trace.py`, its probes at its top.
- The log says how long a map took: `map loaded in` (its file opened to its
  first frame of a world).

## Replays and the desync check

- `wc3-run replay <file>` reads a `.w3g` (with [w3g-rs](../../w3g-rs)). It
  holds each turn's actions and the checksum of the game's state its
  recorder computed (block 0x22).
- **`WC3RUN_DESYNC=1`** with `-loadfile Replay\\X.w3g`: the game's own
  checksum is computed each turn and compared; the first turn that differs
  is where this game went another way. 5 s without a turn (the replay's end)
  and the game is left, status 1 if a turn differed. How, with the
  addresses: `desync_check_once` in `src/hook.rs`. The game itself compares them
  only in some modes, and does nothing on a mismatch.
- **Run it with `WC3RUN_ACTIVE=1`:** the game pauses single-player games and
  replays when its window loses the focus, and a paused replay looks like a
  stall.
- The replays are in `../tools/replays`; recorded on Windows by
  `tests/windows/record.sh`, checked by `check.sh` (`tests/windows/README.md`
  has the maps and their turns). Every one plays the same.

## Replaced functions and their checks

A replacement (`game/mod.rs`) is a jump to a thunk put at the original's
start, only if the bytes there are the ones known (another build is left
alone). Names, addresses and what each does: `symbols/*.toml`; what's
replaced and what's next: game-dll.md, storm-dll.md.

- **On or off.** Each call is a switch out of the guest and back, slower
  than the original's code for a small function, so most are off: they're
  for checking and porting. On by default (`ON_BY_DEFAULT`) are those that
  win: Storm's, the loading's. A map's features: `WC3RUN_FEATURES`
  (extensions.md).

| Variable | What |
|---|---|
| `WC3RUN_REPLACE=1` | every one in; `=<names>` those (a comma between) |
| `WC3RUN_SKIP=<names>` | those left off, the default ones too |
| `WC3RUN_ORIGINAL=1` | the original's everywhere |
| `WC3RUN_SELFTEST=1` | each first run against the original on the same inputs; `=<names>` those only |
| `WC3RUN_SHADOW=1` | each call of a pure one also run by the original, the results and the memory compared |
| `WC3RUN_DESYNC=1` | with a replay: the whole game checked; `=2`: ours of each turn said, to compare two runs |
| `WC3RUN_COUNTS=<s>` | each one's calls logged every that many seconds (one calling another in Rust isn't counted) |
| `WC3RUN_CALLERS=SoftFloat_Mul,...` | where those are called from, the most first: how to find what to replace next |

- **Constants Game.dll computes as it starts** (pi / 180, the epsilons) are
  read where it keeps them, so replacements are put in after its DllMain;
  the sine's scale comes later still, so its self-tests put it there.
- **Contracts** (`contract.rs`): a function promises more than its
  arguments (entries in its middle, exits by a jump, ECX and EDX kept for
  its callers). `wc3-run contract <game.dll>` says so for each one replaced,
  `contract <game.dll> all` for every function. With `WC3RUN_SELFTEST=1` one
  whose contract has a problem isn't put in.
- **A replacement that leaves a call to the original** says so
  (`game::decline`) and doesn't call it: under `WC3RUN_SHADOW` the
  original's writes aren't undone, so it would act twice.
- **Calls back into the guest** (`hook::call_fast`) use one stub for each
  depth, written once, the values in a page of data: a stub written anew
  each time is code changed under the JIT, compiled again for each call.
- **Not pure** (an answer kept, a string made in the JASS machine): not
  shadowed. Checked by a trace of every call's arguments and answers over a
  whole loading, under the original and under ours; or by a map.

### Checked by a map

The JASS machine isn't there when Game.dll starts, so what needs it is
checked in the game. The maps are made with the editor's MCP tools.

- `tests/maps/strings`: each string and math native on hundreds of inputs
  (edge numbers, signs, spaces, TRIGSTR_, null, slashes, cuts past the
  ends), written to a Preload file; `tests/maps/compare.sh` runs a map with
  the game's own functions and with ours and compares the files.
- `tests/maps/literals` (`tests/maps/literals.sh`, `tests/maps/literals/variants.txt`,
  through `wc3-run map-script`): what the game makes of every kind of
  literal, for the editor's lexer (jass-rs, parser-rs). Integers wrap at 32
  bits (`2147483648` is -2147483648); a real's integer part, its fraction's
  digits and 10 to their count wrap too (`3.14159265358979` is -1.492);
  `'\n'`, `'\''`, `'\\'` are rawcodes of one character, a string's `\'` a
  quote; `08`, `'ab'`, `'\u0041'`, `"\q"`, `1e5` are refused. A lone
  carriage return ends a line between statements but not a `//` comment
  (it goes on to a line feed), and is a byte in a string or a rawcode.
- `tests/maps/booleans` (`booleans.sh`, `expected.txt`, `variants.txt`; the
  answers from Windows, `tests/windows`): `IsUnitType`'s true (a bit of the
  unit's types, not 1) is the same with and without `== true`, `!= false`,
  `not not`, as a condition's and a filter's answer; a boolean against
  `null` is against `false` (`b != null` is `b`); `b == 1` is refused; `not`
  binds tighter than `and` and `or`. jass-rs's `boolean-compare` rests on it.

### A map's loading

Made faster by replacing what a profile finds, one function at a time, each
optional and checked as above. Last Guards is the map it's measured on: 40 s
to its first frames at first, 9.6 after these.

- **Where:** files read by storm-rs (`game/mpq.rs`), Storm's strings and
  numbers (`game/storm.rs`), names and SLK cells (`game/names.rs`), an
  object's fields (`game/objects.rs`), their metadata (`game/meta.rs`),
  JPEG textures (`game/jpeg.rs`).
- **What wins:** a chain of the guest's small functions done in one call of
  ours, since each jump between the guest and us costs. A replacement that
  does only the easy cases can lose: the original does the rest over again
  (`Object_ListHas`: 87% of calls find nothing, so the whole of it is ours).
- **The script isn't parsed by the game** where ours runs it (`src/jass`,
  `[jass] vm=1` or `WC3RUN_JASS=1`): ours is compiled first, once for the
  same texts, then the game's compiler is given the declarations only
  (`bytecode::declarations` of wc3-build), of `Blizzard.j` those the
  program has. Checks: `tests/maps/jass.sh`, `execute.sh`, `saveload.sh`
  (`MODES="original jass"`), the replay `win-losttemple-ai.w3g`.
- **To profile:** `sample <pid>` or perf with `WC3RUN_JITMAP=<file>` (each
  compiled block's host address, size and guest address: else guest code is
  bare addresses), summed by function with `tools/ghidra/functions.sh`.

## Ghidra

`tools/ghidra/decompile.sh <dll> <address>...` gives a function's C,
`functions.sh` the function an address is in, `tools/ghidra/refs.sh` what
refers to it.
The DLL is imported and analysed once into `~/Library/Caches/wc3-ghidra`
with the names of `symbols/*.ghidra.txt` (`ImportNames.java`). Needed:
Ghidra's release from GitHub unpacked in `~/Tools` and a JDK 25 (Homebrew's
formula doesn't build on an Intel Mac with this macOS); on a Mac its
decompiler is built once (`support/gradle/gradlew buildNatives`).

## Left

- Sound: EAX and Doppler.
- Network: a LAN game against a client on Windows (or Wine) on another
  machine isn't tried.
- Loading: the data's tables ours whole (the game's SLKs and profiles with
  the map's object data over them, as wc3-rs's `obj_values` has them)
  instead of the lookups one by one; the rest is the guest's code, spread
  thin, and the run loop between blocks.
