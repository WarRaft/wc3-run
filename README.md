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
  `process`, `slim`, `tls`, `virtual_mem`, `version`: below; `host/`: running in a host's window),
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
  `contract [all]`, `symbols`, `inventory` (Game.dll and Storm.dll marked: below). Env: `WC3RUN_*` (CPU, JASS, SHADOW,
  DESYNC, FPS, SCRIPT, RENDERER, JOIN, UDP_PORT, SIZE, SHOT …), each
  explained where it's used below.
- **Test:** `cargo test` (`tests/matching.rs`, `x87.rs`, `fonts.rs`,
  `forms.rs`, `sse.rs`, `winsock.rs`, `kernel32.rs`, `ujapi.rs`, `compat32.rs`,
  `seh.rs`); in-game maps
  `tests/maps/*.sh` (`assets`, `literals`, `jass`, `execute`, `features`, `leak`,
  `saveload`, `sounds`, `strings`; `run-map.sh`, `compare.sh`); Windows
  VM `tests/windows/` (`record.sh`, `check.sh`; ssh `wc3vm`); Wine as a
  reference `tests/wine/`; replays `../tools/replays`; a replay's frames a
  second and profile `tests/bench.sh`, `tools/profile.py`.
- **Related:** jass-vm (the VM), bni-rs (the game's BNI reading), blp-rs
  (ijl JPEG), w3g-rs (replays), storm-rs, wc3-launcher, wc3-host,
  ujapi-cpp (ports of this renderer), Waric (`../Waric`: the same game
  reversed; check how it uses data).

## Rules

- **Verification by determinism:** the game is lockstep, so a replay
  played with the original function and with ours must give the same
  state every tick (`WC3RUN_DESYNC`); every recorded replay turn for turn
  the same.
- **Faithful vs extensions, kept apart** (below, "The original's behaviour
  and extensions"): a faithful replacement changes nothing a game can see
  and is proved (bytes matched, Rust checked against the matched source,
  its contract, the game's tests); an extension is a feature a map asks
  for.
- **The emulator everywhere,** the same choices on every OS; native 32-bit
  (`compat32`) only as a test reference.
- **Claims about the game are checked in the game** (test maps, Windows
  VM, Wine as a reference), not taken from docs.
- **Only 1.26a.**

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

### In a host's window

A program may run the game in its own process (the launcher):
`wc3_run::play` (what `wc3-run <folder>` does) on its main thread,
`cpu::new()` called before AppKit maps into the low 4 GB and the binary
linked as wc3-run is (`build.rs`). `win::host::embed(view)` before it: the
game draws in the host's `NSView` (its pixels: the game's resolution),
no window of winit's; at each pump the events of AppKit's queue are taken
(`host/embed.rs`), those over the view given to the game as winit's are
(the same input functions), the others passed on, so the host's window
and the views it lays over the game's (or beside it) work on. Keys are the
game's while its view is the window's first responder: a text field of
the host's clicked takes them (the launcher's chat beside the game), the
game clicked takes them back. `win::host::ask_close()`
is the window's close; `win::host::set_muted(true)` the game unheard (it
plays on: a host hiding it till its map loads); `win::on_exit(f)` what the game's `ExitProcess`
does instead of ending the process.

- **Linux** (`host/embed_linux.rs`): `win::host::embed(EmbedParent { kind,
  at, size, scale, screen, pump })` — the host's window's surface (Wayland:
  `wl_display*`, `wl_surface*`; X11: `Display*`, the XID), the game's place
  in it and size (logical pixels), the scale, the screen, and `pump` (the
  host's events taken, none waited for: GTK's main context iterated). The
  game draws in a Wayland subsurface (on the host's connection, a queue of
  its own; desynchronized; input region empty, so the pointer is the
  host's; sized by `wp_viewporter`) or an X11 child window (no events
  selected: they go on to the host's window). The subsurface's place is
  the host surface's state: wc3-run commits that surface after placing it
  (GTK commits only when it draws something new). The host's widget gives
  the game its events: `embed_mouse(x, y)` (the widget's logical pixels),
  `embed_left`, `embed_button`, `embed_wheel`, `embed_key(vk, pressed,
  text)` (Windows' virtual keys), `embed_focused`; `embed_move(x, y)` when
  the widget moves in its surface. The host draws without OpenGL (GTK:
  `GSK_RENDERER=cairo`): X11's EGL refuses wgpu's GL context while GTK's
  is current on the thread (BadAccess).
- **Windows**: `win::host::embed_in(hwnd, at, size)` — the game's window
  of winit's a child of the host's (`with_parent_window`), at `at` in its
  client area, `size` its pixels; its events its own. The game active
  while the host's window is the foreground one (a child's focus goes to
  the host's fields: its `Focused` events ignored).
- **The host's window made larger or smaller** (its whole screen):
  `embed_resize(at, size)` (Windows: pixels; Linux: logical; macOS: the
  view's own size, followed at each pump). The game keeps the resolution
  it started with: its picture is scaled into the new size, its shape kept
  (black beside it), the mouse the same way back. Alt+Enter (macOS:
  Ctrl+Cmd+F too) isn't the game's: `on_fullscreen_key(f)`, called from
  inside a pump: post, don't act there. The game's own window goes
  borderless on its monitor itself.

### A mod's DLLs

**UjAPI's original DLLs run in the emulator** (`src/mods.rs`; off unless
asked): `WC3RUN_MODS=<.../UjAPIFiles/UjAPI.dll>[:<.../Modules/AngelScript.dll>...]`
(`;` between on Windows), or `-mod <path>` in the arguments, whole paths,
the files anywhere. No launcher:
they're loaded before `GameMain`, and UjAPI.dll's pipe
(`\\.\pipe\UjAPI_Warcraft_Server`) has our message waiting in it, the one
that starts its natives (`startnatives`: it opens the `UjAPI.mpq` beside it,
whose common.j declares them; without the message it loads and does
nothing). With a mod the game's code is its own: no replacement of ours, the
game's JASS VM, none of our natives (`mods::on`). A map with UjAPI's natives
isn't in our VM's sandbox. UjAPI makes a folder `UjAPI` in the game's.
Tried: the menu, a map calling its natives (units, effects, frames, text),
a common map's script the same lines as without it. Next: our replacements
back one at a time.

**AngelScript maps** (`Modules/AngelScript.dll` after UjAPI.dll): it makes
its own pipe (`\\.\pipe\UjAPI_AngelScript_Client`) and waits there for our
`UjAPIstartAngelScript`, then sets its natives up by a timer of the game's
window (a timer runs on the window's thread, whoever sets it), and runs a
map's `war3map.as` (the root's or `Scripts\`'s; no `war3map.j` needed).
Tried: a map of ours (`[build] script=as`) against the same one in JASS, and
its author's Anime Character Fight v3.1d_Rework into the game (the hero
picker, a hero picked by `WC3RUN_SCRIPT`, not played on); such a map loads in
10 to 15 s here (the JIT meeting the compiler). The script run is
the root's `war3map.as`, else `Scripts\war3map.as`.

**Fixes to UjAPI's DLLs** (`src/ujapi_fixes.rs`, all of them there): its
author tests on the original game, compatibility with ours is ours to see
to. We ship one certain version (UjAPI 1.1.41.415, AngelScript.dll
2.1.0.90) and write over it in memory as it loads, their files unchanged;
no switch of their own, UjAPI's presence is the one. Each knows the bytes it
replaces: another version's run without it, with a warning ("not fixed").
With a new version, look each up again. A map that needs one doesn't run
with UjAPI elsewhere until its author has it too. Fixed:

- the script run: theirs is `Scripts\war3map.as` before the root's; the
  root's first, as the game has `war3map.j` (Anime Character Fight
  v3.1d_Rework has both, `Scripts\`'s with no `config` nor `main`);
- `#include`: theirs looks beside its file only; then from the map's root;
- a native's `bool` is 0 or 1: its upper bytes went on to the next native,
  and `B2S(a == b)` of handles, its word compared with 1, was `false`;
- `TriggerSleepAction` in a function the game calls (a trigger's action):
  only `createThread`'s threads were woken; the function is made one, and what
  the game answers of the event (`GetTriggerUnit()`) is after the sleep as
  it was before, by the game's own functions for a sleeping JASS thread;
- a string given to a native in `config` closed the game: `Jass_MakeString`
  needs the JASS machine's number, kept only once `config` was done.
  (wc3-build still writes no names in `config`, for UjAPI elsewhere.)

A DLL built with today's MSVC (UjAPI's, its C runtime in it) asks Windows
for more than the game does; `win/` has it, each part in a file of its own:

- `files`: files by wide names and by handle, and opening one whichever way
  it's named (paths are `fs`'s alone; a device's name, `\\.\pipe\...`,
  `CONOUT$`, is no file). `nls`: code pages 1252 (the system's), 437, UTF-8,
  Latin-1, ASCII, no other; the one locale, en-US.
- `slim`: SRW locks (their state in the guest's word), condition variables,
  interlocked lists. `tls`: fiber-local slots, and a module's
  `__declspec(thread)` variables (`fs:[0x2C]`: an array of the TEB's own,
  apart from TlsAlloc's slots).
- `virtual_mem`: VirtualAlloc and the rest. Pages' protections are notes:
  `VirtualQuery` and VirtualProtect's old one tell them truly (a module's
  sections as its headers say), nothing enforces them.
- `process`: modules, the environment (the guest's own, empty as it
  starts), its own memory, `ExitThread` (its thread's first call made to
  return; in a callback the thread sleeps for good). Refused, with Windows'
  error: other processes, consoles, others' named pipes, a running thread
  suspended, another thread's registers. A loaded mod's own pipes are ours
  (`mods::pipe`).
- `version`: a file's version resource (Game.dll's 1.26.0.6401).
- `resource`: shared memory by name (CreateFileMapping of no file) is the
  process' own: a mod's DLLs find each other by it.

A name the C runtime asks for and does without (`api-ms-win-*`,
`GetTempPath2W`, `AppPolicy*`) is NULL. `tests/ujapi.rs`: every import of
UjAPI's DLLs is there (`WC3_UJAPI`, else `../UjAPI/UjAPIFiles`; exceptions
apart).

### Exceptions

Windows' structured exceptions for the guest (`win/seh.rs`; the emulator
only: compat32 stops at a `RaiseException` as before). The game itself
raises none; a mod's DLL with MSVC's runtime inside (UjAPI, AngelScript)
throws C++ exceptions through them: `__CxxFrameHandler3` and
`_except_handler4` are its own guest code, `RaiseException`, `RtlUnwind`,
the walk of `fs:[0]` and the unhandled exceptions' filter ours.

- **No host frame is held while a handler runs.** A handler that catches
  doesn't return: it calls `RtlUnwind` and jumps into the catch with
  another ESP. Called from Rust, each throw would leave a run of the
  emulator on the host's stack. So the thunks only write the
  EXCEPTION_RECORD, the CONTEXT and the dispatch's few words on the guest's
  stack and say where the guest goes on (`emu::go_on`); the handler's
  return address is a thunk too, which makes the next step. (The other way,
  the walk written as guest code, would be the same with its logic in
  machine code by hand.)
- **A handler of ours in the middle** (guest, a function of ours, its
  callback, a throw there caught by the first): its frame lives as long as
  it would on Windows, till ESP is above it. `State::over` is the ESP it was
  called with; the first thunk the guest calls from at or above it, or a
  return to the host that's an outer run's, ends the inner run: compiled
  code and the interpreter's loop return, and the Rust frames between
  `Cpu::call` and the thunk alone are unwound (`Left`: no panic's message;
  locals dropped, locks let go; a std Mutex it held is poisoned). So
  `longjmp` and hand-written frames that never call `RtlUnwind` work too,
  and thousands of throws in a loop take no more of the host's stack. The
  compare costs a thunk's call about 4 ns with the rest (16 → 20).
- **Faults** (bad reads, writes and calls 0xC0000005, division
  0xC0000094/95, an instruction that's none 0xC000001D, `int3` 0x80000003)
  are given to the guest only when the chain has a handler, or the filter
  is, of neither the game's modules nor ours; else nothing changes and
  `crash.rs` reports as ever. Once a module that isn't the game's is loaded
  (`emu::check_faults`) all code is made again with each access's page
  looked up first (a byte's load and a branch; ESP's and FS' left out), so
  the registers are exact with no signal caught, on every system. With the
  game alone the code is as it was. Still the host's fault, and the report:
  a bad pointer given to a function of ours, an access that only runs into
  an unmapped page (compiled code), the stack's overflow; page protections
  aren't looked at.
- **Nobody's**: the exception's code, module and offset, registers and
  stack as `crash.rs` has them, a C++ one's type (and `what()`) from its
  ThrowInfo; exit code 4. Storm's own filter isn't called.
- **The game's frames passed**: `__CxxFrameHandler3` of msvcr80 in Rust runs
  the destructors (Game.dll and Storm.dll have 7528 such functions and no
  `catch`). A function of theirs replaced in Rust whose frame was left out
  has none run: what it held leaks.
- **Not there**: vectored handlers; the xmm registers in the CONTEXT
  (`put_xmm`, `take_xmm` in `seh.rs` are their place).

`tests/seh.rs` with a DLL of hand-written frames (`tests/seh/seh.c`, built
by its `build.sh`, the DLL kept), all of it compiled and interpreted.

## Layers

| Layer | What | Sees the guest through |
|---|---|---|
| `cpu` | runs the guest's x86 code | the trait `Cpu` |
| `mem` | the guest's memory: guest address `a` is host address `a` | `u32` addresses |
| `pe` | a PE image's headers | bytes |
| `loader` | `Storm.dll`, `Game.dll` mapped, relocated, imports bound | `mem` |
| `win` | the Windows API the game imports, in Rust | thunks |
| `game` | the game's functions replaced | hooks |

### The CPU layer

Everything above `cpu` talks to the processor only through `Cpu`: it never
jumps into guest code itself, never assumes the guest's stack is its own,
and reads guest memory through `mem`. So the backend can be changed
without touching the rest.

- **`compat32`** (now): an x86-64 host switches to a 32-bit code segment
  of its own, an LDT entry (`i386_set_ldt` on macOS, which allows it for a
  64-bit process; the GDT's 32-bit selector 0x1B faults), and the guest
  runs natively. FS is a data segment based at the guest thread's TEB.
  - Intel Mac: natively (tested: macOS 26, Intel i7).
  - Apple Silicon: the same x86-64 program under Rosetta 2, which emulates
    32-bit segments for Wine/CrossOver (tested in CI, macOS 15 on Apple
    Silicon: `.github/workflows/test.yml`; the job informational while the
    work is done on Intel). Rosetta takes less than the kernel: no
    automatic LDT entries (`kLdtAutoAlloc`), so their numbers are ours; FS
    only as Windows has it, the TEB's page with a byte limit.
  - The program leaves the low 4 GB free: a small `__PAGEZERO`, the image
    at 0x200000000, not position independent (`build.rs`).
- **Linux x86-64**: the same as macOS by its own calls (`modify_ldt` for
  the LDT entries, as Wine does); not tested (nothing to test it on).
- **Windows x64 can't** (tested: Windows 11 in Parallels, a 64-bit
  program of mingw's): 32-bit code runs (a far jump to the GDT's 0x23 and
  back), but FS can't be had. No LDT (`NtSetLdtEntries`:
  `STATUS_NOT_IMPLEMENTED`); a 64-bit thread's FS (0x53) has its base at
  0, so `fs:[0]` kills the process (no exception reaches a handler); user
  mode may set the base (`wrfsbase`: CR4.FSGSBASE is on), but the kernel
  puts it back to 0 at a switch of threads (75 times in 3 s, and at every
  `Sleep`). The game reads FS in every function with an exception frame.
- **Emulator: the backend everywhere** (decided; under way). One way on
  macOS, Windows and Linux, x86-64 and arm64 hosts alike (compat32 isn't
  possible on Windows x64, above; Rosetta 2 goes after macOS 27), and a
  host that is 64-bit throughout, the same as the game will be when it's
  all Rust. compat32 stays, on Intel Macs, as the reference the emulator
  is checked against, not a way to play. In stages:
  1. **An interpreter** (`cpu::emu`; the default now, compat32 by
     `WC3RUN_CPU=compat32`): the main menu runs, drawn as with compat32, about 10
     frames a second (a crash says the guest's place and the last 16
     instructions run). The C runtime's variables (`_acmdln`,
     `_adjust_fdiv`, `_HUGE`) are memory now, not thunks (whose bytes
     compat32's `_acmdln` was read as by luck). The rest of this stage: instructions decoded by iced-x86
     (already a dependency), the integer ones with their flags exact, the
     x87 in software (80 bits, the precision and rounding the control word
     says: D3D sets 24 bits, the lockstep depends on it), the 224 kinds of
     instruction Game.dll has. CPUID says no MMX, no SSE: the game's few
     (about 300, behind its CPUID checks) aren't taken. A thunk is an
     address the interpreter knows: it calls the handler instead. A guest
     thread is a host thread with registers of its own; `lock`ed
     instructions as the host's atomics (a compare-and-swap on the guest's
     word itself: a global lock around a read and a write lost the plain
     stores other threads made meanwhile, and Game.dll's locks, which wake
     their waiters by such words, hung both threads for good; `xchg` with
     memory locked as on x86, said or not). Guest memory where it is now
     (guest address `a` the host's `a`, the low 4 GB reserved at start on
     every system), so `mem`, `hook` and everything above don't change.
  2. **Checked against compat32** (Intel Mac; `WC3RUN_CPU=compat32 WC3RUN_DIFF=<n>`,
     `cpu/diff.rs`): the game runs natively, and on a profiling tick that
     lands in guest code that thread is single-stepped (the trap flag)
     for `n` instructions, each run again by the emulator from the same
     registers, x87 and memory, the registers, the flags it defines, the
     x87 and the memory written compared. Found so far: `emms` (the tags);
     `f2xm1` of -0; macOS gives a thread with LDT segments the full thread
     state (the float state 32 bytes on). Three replays (two AI games, a
     chat one), about 50 million instructions, up to 33,000 addresses a run:
     nothing differs but Miles' mp3 decoder's thread (Miles now ours, not
     emulated), which ran the x87
     with 64-bit precision (its last bits: doubles hold 53; sound only,
     no lockstep). It checks the paths the game takes while sampled, not
     every branch; `tests/forms.rs` (`cpu/forms.rs`) checks every form of
     instruction Game.dll's and Storm.dll's code has (392; iced's `Code`),
     a few of its instructions as the code has them, each on random inputs
     (registers and memory with edge values, flags, the x87's values with
     NaNs, infinities, denormals, empty registers, any rounding, 24 or 53
     bits; MMX), run natively in a stub and by the emulator: 2.28 million
     cases the same (`WC3_FORMS_CASES=2048`, 46 s). Found and fixed by it:
     the x87's rounding control (down, up, to zero) in arithmetic and in
     stores to floats (the double's result and its exact error, TwoSum and
     `fma`, give the x87's rounding; no double rounding at 24 bits, the
     exponent's range kept), the stack's faults (an empty register read, a
     full one pushed to: the indefinite NaN; `fcmov` whatever its
     condition), `fldcw`'s reserved bits, `emms` leaving TOP 0, NaN
     payloads kept, a signaling NaN stored quiet, the decimal adjustments
     (`daa`, `das`, `aaa`, `aas`, `aam`, `aad`). Not done: `fbld`, `fbstp`
     (five in the code, read from data: not run); a value past a double's
     range (the x87's is wider) isn't checked. The chat replay under the
     emulator after it: 169 turns the same.
     **SSE and SSE2** (`cpu/emu/sse.rs`), for a DLL that isn't the game's
     (a mod's, built by a newer MSVC, which has no way without them): the
     XMM registers and MXCSR in the guest thread's state, every
     instruction of the two (and of MMX), the arithmetic in integers with
     MXCSR's rounding, flushing and flags exact, so the same on x86-64 and
     arm64. CPUID still says none of it to the game: only code in a module
     the loader names by `emu::sse::sees_sse2(base, size)` (before its
     first code runs) is told of MMX, SSE and SSE2; nobody is of SSE3 or
     AVX, which aren't known. Checked as the rest by `tests/forms.rs`:
     every form of MMX, SSE and SSE2, and every one UjAPI.dll and its
     AngelScript.dll have (but what's behind their CPUID checks: SSSE3,
     SSE4.2, AVX). Known to differ, and only said there: the x87's
     functions by the host's libm (`fsin`, `fptan`, `fyl2x` ...; Game.dll
     has none), `fprem` of far apart operands. Not as the processor: an
     unmasked exception isn't raised, `movaps` of an unaligned address
     doesn't fault, `rcpps` and `rsqrtps` are the rounded value.
     Compiled (`cpu/emu/jit/sse.rs`): the moves, the bitwise ones, the
     scalar arithmetic, compares and conversions, by the host's own
     operation where it surely gives the same bits and flags; packed
     arithmetic and shuffles are the interpreter's.
  3. **Fast**: decoded blocks kept (done: `cpu/emu/mod.rs`; a block from
     an address to its first jump, call or return; a page code was
     decoded from is marked, a write to it, the guest's or the host's,
     makes its blocks old; the menu 11 → 15 frames a second), then compiled for the host
     (begun: `cpu/emu/jit.rs`, Cranelift; a block run 32 times compiled
     on the compiler's own thread, interpreted till its code is made
     (a game's start: its first seconds 1 → 30 frames a second sooner):
     the usual integer instructions translated with their flags, a flag
     computed only where it's read before written again, registers in
     variables while the block runs; any other instruction the
     interpreter's, the x87's and MMX's called directly; the usual x87
     instructions (loads, stores, arithmetic, comparisons, `fxch`,
     `fnstsw ax`) done by the compiled code on the x87's registers in the
     state when they can't fault and round to nearest, else `fpu.rs`'s
     operation called (the interpreter's too); compiled blocks found
     first by a table by address; every translated form checked against
     the processor, `WC3_FORMS_JIT=1` (the compiled code panicking a
     difference); rounding to nearest, the x87's arithmetic without its
     exact error where it isn't needed (53 bits; 24 with operands of 24
     bits); the menu 15 → 92 frames a second, a game's replay 60 (the
     processor's 65), the chat replay 169 turns the same; `WC3RUN_JIT=0`
     interprets only; shifts by CL, `shld`/`shrd`, `rol`/`ror`, `mul`,
     `bsf`/`bsr`, `rep ret` translated too, the loading's decompression:
     a replay's first turn 23 → 19 s (the processor's 5); compiled on
     four threads, of the blocks waiting the one run most first (a
     loading's queue was thousands, its hot loops interpreted the while:
     15.5 → 12.5 s); the code packed block after block on x86-64 (the
     system's provider gave each a page: thousands of hot pages), blocks
     chained (a known jump's cell given its block's code by the run loop,
     gone on to by a tail call; each block's code checking its pages
     first, 1 returned if old), a block jumping to its start looping in
     its code: 12.5 → 10 s); the flags computed where a block is left
     only those the blocks after it read (decoded two deep, their pages
     checked too): 10 → 9.2 s; the x87's registers in variables through
     a stretch of a block (its registers' fullness and the rounding
     checked once at its start, else the interpreter from there; the
     state written at its end, TOP and the empty bits always: an
     arithmetic's slow way, at 24 bits with operands past them, writes
     them in the middle, and a stretch ending at its start's TOP left
     those, a register more each run: Storm's SStrToFloat gave NaN at the
     game's precision once compiled; `tests/x87_jit.rs`): the menu 103 →
     112 frames a second; a
     return's or an indirect jump's code looked up by the compiled code
     itself in the run loop's table (the run loop returned to only if it
     isn't there): a loading 26 → 24 s; a thunk (the C library's,
     Windows' functions in Rust) called by compiled code itself, its
     handlers' table read with no lock (a loading calls them millions of
     times a second: strncmp, _vsnprintf, _strnicmp, strstr; each was two
     turns of the run loop): 25 → 22 s; `WC3RUN_JITSTATS=1` logs what
     still goes to the run loop and the interpreter, and the thunks by
     import, and the compiled blocks run; regions: a block's code goes on
     into the blocks its direct jumps lead to (known code, a tree of 32
     instructions at most, 8 deep; their pages checked once at its start;
     a jump to its start anywhere in it runs it again), and into the
     functions its direct calls call, a return there compared with the
     address expected (the same: on after the call; else a return as
     always), the compiled code entered half as often: 22.6 → 22 s (the
     transitions between blocks weren't most of it: the code inside them
     is; regions of 160 instructions were slower than 32: long to compile,
     more spilled). The state's pointer in a register of its own
     (Cranelift's pinned register: r15, x21), never spilled; one-operand
     `imul` (MSVC's division by a constant), `div`, `idiv` compiled (a
     divisor of 0 or a quotient too big: the interpreter's, its error);
     a compiled store looks at one byte (its page holds code or the next
     does: `NEAR_CODE`, never cleared, `written` then telling) not two,
     and its rare call takes no length (a function a size: the length was
     kept at hand, spilled, around every store); the thunks' handlers in
     a table of atomic pointers (no thread-local copy), the replacements
     counted only for `WC3RUN_COUNTS`: 17.9 → 14.8 s. `WC3RUN_JITDUMP=<hex
     address>` prints a block's IR and host code (Cranelift:
     x86-64 and arm64 from one translation). Next: the functions
     replaced in Rust run natively and leave the guest's hot paths, until
     there is no guest.
  4. **Windows and Linux builds**: wgpu by Vulkan or DirectX 12; the
     window by winit alone (AppKit's calls of `win/host.rs` replaced);
     `mem`, `crash`, `wsock32` by each system's calls; the system's fonts
     in Rust, one way for all (their folders read, cmaps for the fallback,
     a rasterizer with color: COLR, CBDT, sbix), not Core Text. Linux
     isn't tested (nothing to test it on); Windows in Parallels.

     Done (2026-12-03): every system builds (Linux checked only);
     `compat32` and the game's OpenGL are macOS's alone (elsewhere the
     emulator and Direct3D 8 on wgpu). `src/os.rs`: memory by `mmap` or
     `VirtualAlloc` (on Windows committed 64 KB at a time: the guest's
     range is reserved in pieces there, below it the system's, and no
     call crosses a reservation). `crash.rs`: one report, the fault taken
     by signals or the unhandled exceptions' filter. `win/net.rs`: the
     host's sockets (BSD's or Winsock's) behind one face; a guest SOCKET
     is a number of ours, `select` is poll, Windows' socket options
     turned into Linux's. The screen by winit outside macOS (one turn of
     its loop), the surface on the window's own display handle.

     Tested in the VM (Windows 11, no GPU: wgpu on the Basic Render
     Driver): `win-harrow-ai` played in the window, 2159 turns the same,
     none different. The game must run in the user's session (a task,
     `schtasks /it`): over SSH (session 0) DXGI makes no swap chain.

     The system's fonts (`fonts.rs`), one way on all three, Core Text
     gone: the system's font folders read once (each file mapped, 788
     faces on macOS, 166 on Windows, in 0.2 s), the font for a character
     the first with it in the cmap, the system's own text and fallback
     fonts first (SF, PingFang ...; Segoe UI, Microsoft YaHei ...; Noto,
     DejaVu ...) and the color ones first for an emoji; drawn by swash
     (outlines; COLR, CBDT, sbix). `tests/fonts.rs` (Cyrillic, CJK,
     Korean, emoji in colour; `WC3RUN_FONTS_TGA` to look); in the game's
     chat on macOS (Apple Color Emoji) and Windows (Segoe UI Emoji).
     Next: CI for the three.

Known for later in `compat32`: one guest thread (the host's stack pointer is
kept in one place); the x87 control word and MXCSR the guest changes (D3D
sets the FPU's precision) to be saved and restored on each switch.

## Storm as the reference MPQ reader

`wc3-run storm <Storm.dll or the game's folder> <archive> [names]` reads
files with the game's own `Storm.dll`, run alone (no game, no window):
exactly as the game reads them, protected maps included (size and CRC32
of each; `WC3RUN_SAVE=<dir>` writes the bytes). `wc3-run storm-diff
<Storm.dll> <archive>...` checks storm-rs against it, file by file: the
names every map has and those storm-rs knows; each archive in a process
of its own, as Storm stops the process on what it takes for a fatal
error. Host paths reach the guest as drive Z (`Z:\Users\...`).

Storm is told what the game tells it: loaded at the process's start
(`lpReserved`), and the locale the game sets (0x409, `WC3RUN_LOCALE`).
The locale decides which of a name's entries Storm takes: one of that
locale at once, else the *last* neutral one; with locale 0 a neutral one
is an exact match and the *first* is taken. Protected maps add a name
twice; read with locale 0, two BLPs of LastGuards came out other than
the game's.

First run (2026-11-30, the 19 maps of `../maps` and the game's 108):
11,225 files the same. Found:
- storm-rs's PKWARE explode wrong when a repetition 4097 bytes back (one
  more than a 4 KB dictionary) crosses an output flush: a protected map's
  `(attributes)` (GodWorld, Diablo Tristram) wrong from byte 4106 on.
  Fixed in storm-rs, that sector its test.
- The game's Storm stops on Castle Revival's `(listfile)` (error 131, a
  negative seek): the game never reads it; storm-rs does.



1. **CPU layer** — done: guest code called with arguments, FS at a TEB.
   Both on Intel and under Rosetta 2 (CI).
2. **Inventory** — done (`inventory/imports.tsv`): 1.26a under Wine with
   `WINEDEBUG=+relay` (menu, a melee map played, quit), each function of
   the system with the module that called it and how often. 210 distinct
   functions: kernel32 89, msvcr80 58, user32 38, advapi32 10, ntdll 4,
   ws2_32 4, imm32 2, gdi32 2, winmm, dsound, d3d8 one each. Of ~900 in
   the import tables (comctl32, shell32, wsock32 ... never called) the rest
   can stay stubs that say they were called. Not in it: D3D8 and
   DirectSound are COM (methods through vtables, unseen by relay), to be
   listed when the host has them; the calls between the game's own modules
   (Game.dll → Storm.dll, mss32.dll), which go with those modules.
   The hottest are the C runtime's: `toupper` 6.4 M (Storm), `GetLastError`
   1.5 M, `atoi` 1 M, `memmove`, `_strnicmp`, `memcpy`, `_CIsqrt`. A switch
   to the host on each would cost; so the C runtime (msvcr80) is guest code
   of ours: Rust built for i686 as a PE DLL the loader maps like the game's.
   A system DLL is always ours (`kernel32::is_system`), never a file of
   its name beside the game: repacks carry msvcr80.dll, d3d8.dll
   (wrappers); the real msvcr80 wants functions of kernel32 the game never
   does. msvcr80 (`win/msvcr80.rs`): everything Game.dll and Storm.dll
   import, the files too (`FILE *`: `stdio` there);
   `_except_handler4_common` and `__CxxFrameHandler3` in `win/seh.rs`
   (above, "Exceptions"). `GetProcAddress` gives
   NULL for a function there's none of; an import of one stops the game
   when it's called (`missing:`).
3. **Guest to host** — done: a thunk (`Cpu::thunk`) is guest code that
   calls a Rust handler with the guest's ESP (the arguments), ECX and EDX
   (`thiscall`, `fastcall`); EDX:EAX back, `stdcall`'s arguments popped,
   EBX, ESI, EDI, EBP kept. A handler may call guest code back (callbacks:
   a window procedure, `qsort`'s comparison), nested as deep as needed.
   A call to the host costs ~90 ns on the Intel i7 (an empty guest function
   ~1 ns; `examples/switch_cost.rs`, also run in CI under Rosetta 2).
4. **Loader** — done: `wc3-run <folder>`. The guest's range
   (0x100000..0xFFF00000) is reserved at start, before the host's malloc
   can land in it, and handed out by `mem` as `VirtualAlloc` does. The
   game's modules (`loader`, found in the game's folder) are mapped at their
   bases (relocated if taken), their imports bound: the game's to each
   other's exports, the system's to `win`'s thunks; `DllMain`s run, then
   `GameMain`, on a TEB/PEB of ours. **War3.exe isn't run, nor needed**
   (`play`, `loader::program`): all it does (1.26a, +0x11e0) is write its
   folder to the registry (`GamePath`, `InstallPath`: nothing of the game's
   reads them), register the movies' codec (`blizzard.ax`, by its SHA-1)
   and call `Game.dll`'s `GameMain` with its handle; only its headers are at
   0x400000, its name is what `GetModuleFileName(NULL)` gives. Storm is
   loaded as at the process's start, Game.dll as by `LoadLibrary`, as it
   had them. A system function not written
   yet says so and stops:
   `missing: kernel32.dll!InitializeCriticalSection(...) called from
   storm.dll+0x23823` (Storm.dll at its base;
   Storm's `DllMain` the first guest code to run). `WC3RUN_TRACE=1` logs
   every call to the ones written; `WC3RUN_TRACE=CreateFile,_fullpath`
   only those whose names have one of these.
   **A fault in guest code** (a null pointer read ...) stops the process
   with SIGSEGV, and macOS's report has the registers alone: `crash.rs`
   says first where (`game.dll+0x4de1e0`), the guest's registers and the
   places on its stack (return addresses, mostly: scanned, the game keeps
   no frame pointers), then the process stops as it would. Found so (the
   e2e tests' Diablo map, 2026-12-01): a texture loader returning NULL
   for `ReplaceableTextures\\CameraMasks\\White_mask.blp`, two
   backslashes, which the map built by wc3-rs had and World Editor's
   doesn't: wtg-rs escaped TriggerData's backquoted presets, already
   JASS, again (fixed there). The game on Windows runs it.
5. **The API** — under way (`win`, a module per DLL). Threads are host
   threads with a TEB of their own (`compat32` keeps the host's stack in
   the page past the TEB); events, mutexes, semaphores, critical sections
   and waits over one lock; files (the game's folder is
   `C:\Warcraft III`, other paths under `~/.wc3-run/c`, names without
   case); the heap; the registry in memory (`WC3RUN_REGISTRY=<file>`:
   the game's own key, `HKCU\Software\Blizzard Entertainment\Warcraft
   III`, read from that BNI file at the start, written to it as the game
   sets a value: options, sound, video kept between runs, the launcher's
   `game.bni` in its settings folder; the host's video values put over it
   each start); windows and messages as
   user32 has them (classes, the game's window procedures, a queue per
   thread, timers), no host window yet; multimedia timers on threads of
   their own; the C runtime (`printf`'s formatting, `qsort` with the
   guest's comparison, the `_CI*` functions through the x87's stack).
   Now: **the main menu is drawn** (`-window -opengl`): a host window
   (winit) for the game's, its events pumped into the guest's queues on
   the main thread (at most every 4 ms), an `NSOpenGLContext` of the
   legacy profile (glutin makes only core ones), `opengl32` passed to
   `OpenGL.framework` by each function's signature (the guest's pointers
   are host pointers), the viewport scaled for Retina. **Direct3D 8**
   (the game's default, no `-opengl`; `win/d3d8`): on the same GL, as
   Wine's wined3d does. COM objects in guest memory (a vtable of thunks,
   `this` the first argument; a method not written says so and stops);
   the fixed-function state kept as D3D has it and put into GL before
   each draw: transforms (D3D's row-major matrices are GL's column-major
   ones; the projection's z fixed from 0..1 to -1..1), render states,
   texture stages as GL's combiners, lights and material, the FVF's
   arrays read in guest memory, textures uploaded when unlocked (16-bit
   packed formats, A8R8G8B8, DXT). Caps: a fixed-function device with no
   shaders, so the game skins on the CPU. Winding is the same to both
   (what's clockwise on the screen), not flipped. Debugging: `WC3RUN_GLCHECK=1` (GL errors after draws),
   `WC3RUN_TEXLOG=1` (texture uploads), `WC3RUN_DRAWLOG=<texture>` (the
   whole state when that texture is drawn). Now the reference only
   (`WC3RUN_RENDERER=gl`): Direct3D 8 is drawn with wgpu (see
   "Rendering").
   **Loading speed** (a melee map from a `.wgc`, sampled with macOS's
   `sample`): 16 s to the game, then 4 s. Two causes. Critical sections
   were one table under one lock, every leave waking every waiting
   thread of the process through one condvar (about 15 threads, woken
   thousands of times a second): the main thread spent a third of the
   load in Enter/LeaveCriticalSection. Now they're in the guest's own
   RTL_CRITICAL_SECTION as Windows keeps them (OwningThread taken by a
   compare-and-swap, RecursionCount, LockCount -1 when free, our sleepers'
   count in LockSemaphore), uncontended without any lock of ours, a
   contended one sleeping on its section's own condvar, one sleeper woken
   by a leave (as Windows' does); the C runtime's `_lock`s are such
   sections too. The completion ports (Storm's pool of 16 threads in
   `GetQueuedCompletionStatus`) wait on a condvar of their own, one woken
   a completion: on the one every event's set woke, the pool and the
   leaves' wake-ups took half of the main thread in a busy map (Diablo, 12
   frames a second; two Windows replays play the same after). And AppKit's loop pumped at every frame blocks till the
   display's next refresh (12 ms a turn): a loading screen presents after
   each step, each step waited for it. Pumped at most every 16 ms from the
   last turn's end, a turn costs 0.4 ms and the game runs at what the
   machine gives (190 frames a second here, uncapped as the game is on
   Windows). Scripts (`WC3RUN_SCRIPT`) take times as well as frames
   (`7000ms:key 53`): menus come after seconds, not after a frame count.
   **Sound**: Miles (6.1d) is ours (`win/mss32.rs`): the 110 functions
   Game.dll imports, as it uses them (traced through the real one): music
   and ambient loops as streams read by the game's file callbacks (Storm's)
   and decoded as they play, 2D samples as file images, 3D samples as the
   game's PCM, volume by distance and pan by direction from the listener,
   mixed to the host's output (cpal) with the ends' callbacks from a guest
   thread of ours. Decoding is symphonia's (mp3, wav with IMA ADPCM, ogg
   vorbis, flac). Sequences are MIDI played by DLS banks (`win/midi.rs`):
   the tilesets' ambient day and night sounds (`UI\SoundInfo\MIDISounds.slk`),
   by a sampler of DLS level 1 (a region's sample by key and velocity, its
   loop, EG1, pitch bend, volume, expression, pan; 40 s rendered in
   0.2 s). A map's sounds and music may be any of these, not only the
   game's `.wav` and `.mp3` (`game/sounds.rs`): `.ogg` and `.flac` made
   the mp3's kind by name, WAVs the game's Miles refused (24 or 32 bits,
   float, extensible) Miles' compressed kind by `AIL_file_type`, their
   durations right (the duration's MPEG header read only from MPEG
   files); tested by `tests/maps/sounds` (`sounds.sh`, its audio made by
   afconvert). Not yet: EAX, Doppler. Under the emulator the
   menu runs a fifth faster without Miles' mixing and mp3 decoding.
   (`redist\miles`, which the game looks for before any sound, needn't be
   there: `GetFileAttributes` says it is.)
   `WC3RUN_MILES=1` loads the real one, which plays through waveOut
   (`win/sound.rs`, DirectSound saying there's none): its PCM buffers
   queued and read where they are by cpal, handed back as Windows does
   (WHDR_DONE, then `WOM_DONE` from a guest thread of its own); it names
   its threads with MSVC's debugger exception (`RaiseException(0x406D1388)`):
   with no debugger the raiser's own `__except` takes it, so it just
   returns. Inactive, the game sleeps 50 ms a frame
   (`Sleep(50)`: 12 to 19 frames a second; its message pump's, back at
   Game.dll +0x6c68e8), but not while a map loads (from its file opened to
   the first frame drawing a world in perspective): a melee map took 12 s
   in the background, 4 to 6 s in front, and does now either way; macOS may say a new window
   lost the focus as it got it, so whether the window has the keyboard is
   asked of the system each turn of the events too (`App::focus_check`),
   and a click or a key in a window the game thinks is in the background
   makes it active (WM_ACTIVATEAPP), as on Windows. The system's cursor is hidden over the window (the game
   draws its own; its class's, BlizzardCursor.cur, shows nothing).
   Text is typed in any language (`game/typing.rs`): the game's window
   is ANSI, and its procedure (+0x6c6aa0) makes a `WM_CHAR`'s byte a
   character itself (above 0x7F by `GetACP` and its own tables of 874,
   1250, 1251, 1252, 1254); ours says 1252, which has no Cyrillic. So the
   host sends the character's code, whole (an emoji past 16 bits too), and
   two probes in that procedure hand it on as it is; the game makes UTF-8
   of any code. A message typed in Russian or with emoji is in the replay
   as typed (`../tools/replays/ours-harrow-chat-cyrillic.w3g`).
   **Any character is drawn** (`game/glyphs.rs`, `fonts.rs`): the game's
   FreeType drew nothing, not even a gap, for what the text's font
   (`Fonts\FRIZQT__.TTF`, 277 characters: no Ё, ґ, і, €) has no glyph
   for. Now the game's other fonts are tried (`Fonts\*.ttf` in its
   archives, the smallest first: NIM has Ё, ґ, €; DFHei and the others
   CJK), rendered by the game's own FreeType at the same size, then the
   system's (`fonts.rs`: Korean, Hebrew, Arabic, Thai, symbols, the
   system's color emoji), its bitmap and metrics put in FreeType's slot so
   the game lays it on the baseline as its own; an emoji's colors are
   written onto the font's page (A8R8G8B8, a glyph white with its alpha).
   No shaping or direction: Arabic letters stand alone, Hebrew goes left
   to right.
   `WC3RUN_FPS=1` also logs the main thread's `Sleep`s (asked, slept).
   **A map runs** (`-loadfile "Maps\\Melee\\(2)BootyBay.w3m"`):
   units selected with a box and sent to mine by the scripted input, the
   gold counting up. A new host window is brought to the front and the
   game told it's active (`WM_ACTIVATEAPP`, as Windows does); the cursor
   starts in the window's middle (at 0,0 the game scrolls the camera to
   the map's corner) and is kept 32 pixels off the edges when the mouse
   leaves (outside or at an edge, the game scrolls toward it).

   Found on the way: Storm's `DllMain` looks at `lpReserved`; NULL
   (loaded by `LoadLibrary`) makes it build its MPQ crypt table from
   another seed, and no file is found in any archive ("Warcraft III was
   unable to initialize"). The loader passes it as Windows does.

   Debugging (`hook.rs`): `WC3RUN_STOP=<addr>` stops there with the
   registers; `WC3RUN_PROBE=<addr>:<len>` prints them each time and goes
   on (the `len` bytes of whole, non-relative instructions moved out);
   `WC3RUN_DUMP=<ptr>:<n>` with a probe, the words a pointer points to;
   `WC3RUN_PROBE_MEM=ebx+c:180,esp+0:20` with a probe, the bytes at a
   register plus an offset (hex);
   (units on their way so, tick by tick: searches, waits, tries:
   `tests/maps/moves-trace.py`, the probes at its top);
   `WC3RUN_STRINGS=1` with the trace, the strings on the guest's stack;
   `WC3RUN_SHOT=<file.bmp>`, frame 100 (`WC3RUN_SHOT_FRAME`) written
   there; `WC3RUN_SCRIPT=<frame>:<action>;...` input as the host window
   gives it (`move`, `click`, `rclick`, `drag`, `wheel`, `key`, `shot`, `close`:
   the window's close button; `dump`: the next frame's draws as
   `WC3RUN_DRAWDUMP`'s; logical
   pixels of the client area; a press's release comes 3 frames later,
   as a hand's, the press 3 after the cursor came: a button takes it only
   once the cursor's over it; numbers with a point are parts of the
   window, `click 0.5 0.25`; `<n>ms:` instead of a frame: after the first
   frame, `+<n>ms:` after the map is seen, its loading over (no key is
   waited for then); a launcher gives steps as it goes,
   `host::act`; `type <text>`, `dclick`, `chord 11 56`: keys held together,
   Ctrl+V); `WC3RUN_ACTIVE=1`
   never tells the game
   it's in the background (runs from a terminal that keeps the focus);
   `WC3RUN_BACKGROUND=1` runs it out of sight (measurements and tests while
   the computer is in use): no window, no Dock icon, the focus and the
   mouse left alone, no sound, `WC3RUN_ACTIVE` with it; `shot` still works.
   **The clipboard** (`win/clipboard.rs`, arboard): Ctrl+V, Ctrl+C, Ctrl+X in
   an edit box, text as UTF-8 (what the game's own text is: Cyrillic
   pasted right, unlike on Windows). Asked on a thread of its own, the
   window's events taken meanwhile: on X11 and Wayland the text copied
   may be the launcher's own, answered by its window's loop.
   **The FPU as Windows players have it** (`win/x87.rs`): a guest thread
   starts with the control word 0x27F (53-bit precision; a host thread
   has 0x37F, 64-bit), `_controlfp`/`_control87` set the real one (MSVC's
   abstract word), the C runtime's math is the x87's own instructions on
   the guest's stack in its precision (`fsin` with msvcr80's 2π reduction,
   `fyl2x`/`f2xm1` for log, exp and pow, `fprem` for fmod, `fisttp` for
   `_ftol`), `rand` per thread. Direct3D's single precision would be set
   making a device, but the game asks to keep its own
   (`D3DCREATE_FPU_PRESERVE`). Not bit-exact with msvcr80 where Windows
   uses its SSE2 math instead; classic Warcraft III played between PC and
   Mac (PowerPC), so its simulation doesn't rest on those bits: to be
   checked with replays (step 6).
   **The network** (`win/wsock32.rs`): Winsock 1.1 on the host's
   sockets (`sockaddr_in` without BSD's length byte, Windows' `fd_set` of
   a count and an array, `WSAE*` errors, a non-blocking connect saying
   WSAEWOULDBLOCK as Windows does), and the host's side the way the game
   does it: `AcceptEx` (mswsock), `WSARecv`/`WSASend` with OVERLAPPED and
   an I/O completion port, each pending operation a host thread waiting
   for its socket (non-blocking or not, as Windows' overlapped I/O),
   its end in the OVERLAPPED and on the port with the socket's key.
   Windows-only options (`SO_UPDATE_ACCEPT_CONTEXT`, `SIO_UDP_CONNRESET`)
   are nothing to do here. Tested: two clients on one Mac, one hosting a
   LAN game, the other finding it, joining, and both playing it. On one
   machine they share UDP 6112 (`SO_REUSEPORT`, set on every UDP socket),
   but a reply to that port reaches one of them: `WC3RUN_UDP_PORT=6113`
   puts the second client's elsewhere. Next: against a client on Windows
   (or Wine) on another machine.
   **Joining with no menu** (`game/join.rs`, `WC3RUN_JOIN=<player name>`):
   the lobby is the launcher's, the game is only started to play. As
   `-loadfile` starts a map from the main menu's code as it shows, the
   main menu, once shown, turns the LAN provider on (as its button),
   sizes the provider's list of games and starts its search (as the LAN
   screen), and joins the first game the launcher announces (as the Join
   Game button). The menu stays drawn; the host's countdown then takes
   the game to loading and play, as from the chat room. Tried with
   `wc3-host` (`WC3HOST_AUTOSTART=1`): no click from start to the map.
   Two on one machine: `WC3HOST_AUTOSTART=2`,
   `WC3HOST_UDP_PORTS=6112,6114`, the second `WC3RUN_UDP_PORT=6114`.
   Hidden till the loading screen, the black says what it waits for
   (`join::waiting`, drawn by `gpu.rs`'s `waiting_words` with the system's
   fonts): `WC3RUN_WAITING`'s lines (the launcher's words, its language;
   `\n` between lines) and the time since the start: the host's bot
   waits up to a minute for a slow player's game.
   After the game: its score screen left (OK), the game shows the main
   menu it had, never shown here (its +0x5d0 set: black, the cursor
   alone; none of the menu's functions runs again). So the score screen
   made (`CScoreScreen_Ctor`, 0x6f57e750) and then 1.5 s of frames with
   nothing drawn but the cursor, the game closes as its window would
   (`host::ask_close`: GameMain returns 0) and the launcher comes back.
   The score screen's own end isn't a call to hook: its OK hides it
   (`CScoreScreen_Show(0)`, 0x6f58caa0, also called once as it's made);
   its destructor runs only as the game closes.
6. **Replays** — done: the desync check. A replay (`.w3g`, `wc3-run
   replay <file>` reads it with [w3g-rs](../w3g-rs)) holds each turn's actions and the
   checksum of the game's state its recorder computed after it (block
   0x22). Played back here with `WC3RUN_DESYNC=1` (`-loadfile
   Replay\\X.w3g`), the game's own checksum is computed each turn and
   compared: the first turn that differs is where this game went another
   way than the recorder's; 5 s without a turn (the replay's end) and
   the game is left, status 1 if a turn differed. In game.dll 1.26a: the checksum is the game's
   method at +0x545840 (state mixed with xor and `rol 3`, into
   [game+0x1c64]); the turn computes it at +0x551818 only when time went
   by in it (a turn of actions only keeps the last one), and not at all
   viewing a replay, so the check computes it there itself (a probe just
   after, `hook::call_this`); the handler of message 0x22 (+0x552c9b) has
   the replay's (`[esp+0x51]`). The game compares them only in some modes,
   and does nothing on a mismatch.

   First run: a game of 1591 turns recorded under Wine (Intel, Wine's C
   runtime) played back here: every turn checked the same (1500+ in the
   time the run had). Next: replays recorded on Windows (and, once there's
   an Apple Silicon Mac, under Rosetta 2).
7. **The game** — under way (`src/game`): Game.dll's functions in Rust,
   one at a time. Each replaces the original at its address (a jump to a
   thunk) only if the bytes there are the ones known (another build is
   left alone); `WC3RUN_SELFTEST=1` first runs it against the original
   on the same inputs (a differential check; `WC3RUN_SELFTEST=<names>`,
   a comma between: those only), `WC3RUN_ORIGINAL=1` keeps the
   original, and a replay with `WC3RUN_DESYNC=1` checks the whole game.
   They're off unless `WC3RUN_REPLACE=1`: each call of one is a switch out
   of the guest and back (millions a game for the software floats), slower
   than the original's code; they're for checking and porting.

   | Function | At (1.26a) | Checked |
   |---|---|---|
   | The random numbers (a generator's step: everything the game and its simulation draw) | +0x11390 | 100,000 states the same as the original; the Wine replay's 1500+ turns the same |
   | `GetRandomInt` (natives: cdecl, reals as pointers to floats, a real back as its bits in EAX) | +0x3b3560 | 20,000 calls (ranges either way, equal) from the same generator state; the replay |

   | The software floats (`SoftFloat_*`: add, sub, mul, div, reciprocal, from and to integers; ~5000 callers) | +0x6eec20 … +0x6efe10 | 1,000,000 pairs each (any bits, and near ones) the same as the original; the replay |

   | Trigonometry and roots (`SoftFloat_Sin`, `Cos`, `SinCos`, `Tan`, `Sqrt`, `Isqrt`, `ToIntSaturated`) | +0x6eec70 … +0x6f0140 | 1,000,000 inputs each; the replay |
   | Natives of reals: `Deg2Rad`, `Rad2Deg`, `Sin`, `Cos`, `Tan`, `SquareRoot`, `I2R`, `R2I`, `GetRandomReal` | +0x3b29d0 … +0x3b35a0 | 200,000 calls each (GetRandomReal from the same generator state); the replay |

   Constants Game.dll computes as it starts (pi / 180, the epsilons) are
   read where it keeps them, so the replacements are put in after its
   DllMain; the sine's scale comes later still, so its checks put the value
   there meanwhile.

   | Inverse trigonometry, logarithm, exponent, powers (`SoftFloat_Atan`, `Atan2`, `Asin`, `Acos`, `Ln`, `Exp`, `Pow`, `PowInt`, `Trunc`) and the natives `Atan`, `Atan2`, `Asin`, `Acos`, `Pow` | +0x6efb00 … +0x6f0810, +0x3b2a70 … +0x3b2c00 | 250,000 inputs each (in place too: the result over the argument, which some read again), 100,000 native calls; the replay |

   | Strings: `S2I`, `S2R`, `I2S`, `R2S`, `R2SW`, `SubString`, `StringLength`, `StringCase`, `StringHash`; the software floats' `Parse`, `Format`, `Floor`, `Frac`, `Round`, `IntPow` | +0x3b2d10 … +0x3bac40, +0x6eece0 … +0x6f0520 | the floats' 200,000 inputs each; Storm.dll's SStrHashHT (Bob Jenkins' lookup2 of the upper-cased string), SStrLen, SStrUpper, SStrLower against ours on 100,000 strings; the natives by a map: 6,270 results the same; the replay |

   The string natives make strings in the JASS machine, which isn't there
   when Game.dll starts, so they're checked by a map instead
   (`tests/maps/strings`, made with the editor's MCP tools): it writes each
   native's results on hundreds of inputs (edge numbers, signs, spaces,
   TRIGSTR_, null, slashes, cuts past the ends; and the math natives) to a
   Preload file, and `tests/maps/compare.sh` runs it with Game.dll's own
   functions and with ours and compares the files.

   | Vectors: a point along a ray, a position's grid cell, a 4-vector's product, a 2D vector's length (made at most 1) | +0x38b0b0, +0x192620, +0x47d5d0, +0x49b050 | 100,000 states of memory each (results over operands too; registers of the game's own choosing: `hook::call_regs`); the replay (they're called 240,000, 164,000, 47,000, 3,900 times in it) |

   **Contracts.** A function promises more than its arguments: the
   compiler (link-time code generation) jumps into a function's middle
   (shared tails, a switch's cases), leaves one by a jump (a tail call), and
   keeps a value in ECX or EDX across a call to a function it knows leaves
   them alone. `wc3-run contract <game.dll>` decodes the whole code and
   gathers every reference (direct jumps and calls, and every address the
   relocations name: function pointers, vtables, switch tables), and for
   each replaced function says: entries other than its start, exits from
   its body, and the registers its callers read after the call before
   writing them (MSVC's idioms that read nothing aside: `or ecx, -1`, `push
   ecx` making room). `contract <game.dll> all` does it for every function:
   of 15,664, 116 are entered in their middle, 674 leave by a jump, the
   callers of 163 read a register the function leaves alone (a loop's
   counter kept in ECX across the call), of 221 one it writes. With
   `WC3RUN_SELFTEST=1` a replacement whose contract has a problem isn't
   put in; the 58 have none.

   `WC3RUN_CALLERS=SoftFloat_Mul,...` logs where those are called from,
   the most first: how the vector functions were found (the most called
   callers of the arithmetic).

   The game's own reading of scripts is checked the same way, for the
   editor's lexer and linter (jass-rs, parser-rs) to read them as it does:
   `tests/maps/literals` prints what the game made of every kind of
   literal, and `tests/maps/literals.sh` puts one literal at a time in its
   script (`wc3-run map-script`), the ones the editor may call errors,
   and says whether the game reads it and as what
   (`tests/maps/literals/variants.txt`). What it found: integers wrap at
   32 bits (`2147483648` is -2147483648); a real's integer part, its
   fraction's digits and 10 to their count wrap too (`3.14159265358979` is
   -1.492); `'\n'`, `'\''`, `'\\'` are rawcodes of one character, and a
   string's `\'` a quote; `08`, `'ab'`, `'\u0041'`, `"\q"`, `1e5` are refused;
   a lone carriage return breaks a line between statements (a whole
   script of them loads) but not a `//` comment, which goes on to a line
   feed (as pjass reads it), and in a string or a rawcode it's a byte.

   `tests/maps/booleans` (`booleans.sh`, `expected.txt`, `variants.txt`)
   does the same for how the VM compares booleans, settled on Windows
   (`tests/windows`): `IsUnitType`'s true (a bit of the unit's types, not
   1) is the same with and without `== true`, `!= false`, `not not`, as a
   condition's and a filter's answer; a boolean against `null` is
   against `false` (`b != null` is `b`); `b == 1` is refused; `not` binds
   tighter than `and` and `or`. jass-rs's `boolean-compare` (its lint and
   fix: `x == true` written `x`, `x == false` `not x`) rests on it.

   `WC3RUN_COUNTS=<s>` logs each replacement's calls every that many
   seconds (from the game, not the checks; a replacement calling another
   in Rust doesn't count it). The Wine replay's 1500 turns: Mul 4.2
   million, Add 4.8, Sub 3.4, ToInt 2.4; Acos 38,000, Pow 3,200; the
   natives Sin, Cos, Atan2 5 each.

   The simulation's floats are software floats: IEEE single bits computed
   with integers (the same on any CPU, how the game played between PC and
   PowerPC Macs), truncated rather than rounded, with no subnormals,
   infinities or NaNs. In Rust they're written word for word as the
   original computes them (`src/game/softfloat.rs`), which is what a
   replacement of the simulation will build on.

   **A map's loading** is made faster the same way: what a profile of it
   finds, one function at a time, checked over a whole loading with
   `WC3RUN_SHADOW=1`. The host's profiler (`sample <pid>`, perf) sees
   compiled guest code as bare addresses: `WC3RUN_JITMAP=<file>` writes
   each block's code as it's made (`<host address> <size> <guest
   address>`), so a sample is told by the guest's. Last Guards (the
   `-loadfile` to the game's first frames): 40 s; Fields_Find (Game.dll's
   linear lookup of an object's field by id, a million calls) 30 s; Storm's
   SStrHashHT and msvcr80's string functions reading strings in place (a
   heap copy each call was most of the host's malloc/free) 24 s; the
   compiled code calling thunks itself, regions (above) 22 s; Storm's
   SStrCmp, SStrCmpI, SStrCopy, SStrLen, SStrPrintf in Rust (`game/storm.rs`:
   checks of their pointers around the C library's, the null ones left to
   Storm; 30 million calls shadowed, none differing; since then
   SStrToInt and SStrToFloat, Storm's own number reading, the float's
   every x87 step rounded as the control word says; SStrPack, its word
   scan step by step with the mask it leaves at 0x150577cc, and
   SStrTokenize, quotes and all), strncmp's kind
   comparing no more than they must 20.3 s; printf's formatting into a
   buffer of the thread's (no heap: hundreds of thousands of names a
   second), Game.dll's lookup of a name in its hash tables and its reading
   of an SLK cell as a value in Rust (`game/names.rs`: around Storm's hash
   and comparison, now calls between Rust functions; 30 million calls
   shadowed, none differing) 17.9 s; the JIT's code (above) 14.8 s.
   `WC3RUN_SKIP=<names>` leaves
   replacements off, the default ones too.

   **Our own loading** (under way): the loading's functions replaced one
   by one with our crates' (storm-rs, slk-rs, w3abdhqtu-rs, jass-vm),
   each optional as every replacement is (`WC3RUN_REPLACE`,
   `WC3RUN_SKIP`, `WC3RUN_FEATURES`) and checked with `WC3RUN_SHADOW`
   (the game's memory after ours the same as after the original's). Where
   its time goes (Last Guards, the main thread sampled 16 s from the
   start, `sample` and `WC3RUN_JITMAP`, summed by function with
   `tools/ghidra/functions.sh`): the guest's code half of it; Storm.dll
   (the map's files read and unpacked) 15% of that; the data's lookups
   (a field by name and level, `"%s_%d"`: Game.dll 0x6f711520, its text
   0x6f711770, a section's twelve `Profile` names 0x6f6f3ab0, an SLK
   cell checked 0x6f4cb3f0 around Slk_Value) about a quarter; war3map.j
   parsed (`Jass2/Nodes.h`: 0x6f464460, 0x6f45ff30) 7%.
   **Done: the files' reading** (`game/mpq.rs`, `SFileReadFileEx`, on by
   default, `WC3RUN_SKIP=SFileReadFileEx` the original's): Storm's
   reading under SFileReadFile and SFileLoadFile (#291) by storm-rs. Storm
   still finds the file (its archives' priorities, the locale) and keeps
   its handle; its block's bytes are storm-rs's (`read_block_keyed`: the
   block by its entry, the key the handle has), the archive opened once, a
   file unpacked once while it's read. An overlapped read, which Storm
   queues for its own thread (`AUREQUEST`), is done at once and its event
   set. Read as Storm does to the byte: its buffer (a small read fills it
   with the rest of the sector, at most 0x1000) and its check against
   `(attributes)` as it reads (the CRC so far, given up on a read out of
   order, compared at the end) kept as Storm keeps them, as its
   ReadSectors (0x15018340) does it: a part up to a sector's end and the
   tail by the archive's one sector kept unpacked (+0x11c the file,
   +0x120 its place, +0x12c its size: a packed file's last one kept as a
   whole sector, +0x128 its buffer; kept by ours too), whole sectors
   unpacked; a sector unpacked whose methods are ADPCM's (0x40, 0x80,
   storm-rs `block_sector_methods`) gives the check up (they lose: why
   War3X.mpq's (attributes) has 27 sounds "wrong"); an archive read by
   requests read a request of [0x150495fc] bytes at a time. A CRC not
   (attributes)'s at the end: the read done, then Storm's fatal error
   0x85100083 (SErrDisplayError, the file, line -4), not after an
   overlapped read of an archive read by requests (its thread gives it
   only to a read with a callback). Archives in
   another's file (War3.mpq's War3_low.mpq, War3X.mpq's War3X_low.mpq and
   C.mpq) opened where Storm found them (storm-rs `open_at`). Left to
   Storm: a file on disk, flags
   1.26a's Storm doesn't read (in one unit: it reads none). Checked: its
   selftest (an archive of every kind made by storm-rs and a sound packed
   as Blizzard's, its first and sixth sectors by zlib and the rest by
   ADPCM, through `add_raw`; read whole, in parts and overlapped by Storm
   and by ours, in a row on one handle each, the archive's kept sector
   too; a CRC made wrong, whole, in two parts, overlapped, SErrDisplayError
   quieted (`serr::quietly`): 150 the same; mutants: no fatal error, none
   after an overlapped read, no ADPCM rule, the kept sector never found
   again, a packed last sector kept by its size, all caught), a whole
   loading shadowed (none differing). Last Guards: 2519
   reads of 2723 ours; to its first frames 15 → 13 s. Found on the way: storm-rs's
   builder wrote a file asked in one unit in sectors (fixed there); the
   contracts' check read only Game.dll's code (Storm's and ijl15's
   replacements all taken as broken under `WC3RUN_SELFTEST`: each module's
   own code now), and took a padding `lea ecx, [ecx]` for a read of ECX; a
   shadowed replacement that leaves a call to the original says so
   (`game::decline`) rather than calling it (the original's writes aren't
   undone: a read's place moved twice). `tools/ghidra/refs.sh`: what
   refers to an address.
   **Done: an object's kept values** (`game/names.rs`, `LevelValue`,
   Game.dll +0x711520, on by default): a field's value at a level, kept
   in the object's table by the name `"<id>_<level>"`: found, ours (the
   name made in Rust, looked up as `Names_Find` does, nothing written in
   the guest); not found, the original's (it works it out and keeps it).
   8.3 million calls in Last Guards' loading; its first frames 13.3 →
   12.6 s (three runs each; the log's times are in milliseconds now).
   **Done: an object's fields** (`game/objects.rs`: `Slk_Cell` +0x4cb3f0,
   `Object_Text` +0x711770, `Object_Int` +0x7117d0, on by default): a
   field's text or integer at a level read from the object's SLK row in
   one call of ours, where the guest went through five (`LevelValue`, a
   virtual `Slk_Cell` and its two virtual counts, `Slk_Value`, SStrCopy),
   each a jump between the guest and us; `WESTRING_` texts still made the
   editor's by the game's own. Checked on an object of our making (rows
   of the game's SLK kind, cells of every kind, in and out of bounds) and
   a loading shadowed. Last Guards 12.7 → 11.6 s. `Profile_Index`
   (+0x6f3ab0): which of the twelve tables (`Profile`, `UnitData` ...
   `UpgradeData`) a field's metadata names, its name got by the game's own
   and compared here (twelve SStrCmp calls were twelve jumps): 11.9 →
   11.2 s. `Object_IndexId` (+0x711720): the id a row kept by index
   (`"INDEX_%04d"`) has in the object's id field: 11.2 → 10.9 s. Found on
   the way: a call back into the guest from ours
   (`hook::call_fast`) wrote its stub anew each time, the values in its
   code: code changed under the JIT, compiled again for each call, slower
   than the guest's own; now one stub for each depth, written once, the
   registers and the function in a page of data. Under `WC3RUN_SHADOW` the
   writes of ours' own (stubs, a stack below the caller's) aren't compared
   as the game's. `Object_TextAt` (+0x711890), `Object_IntAt`
   (+0x7118c0): a field by its index in the object's list given to those
   (3.4 and 1.1 million calls), and `Profile_Index` reading its field's
   text itself when the object's +0x14 is `Object_TextAt` (no call back
   into the guest): 10.9 → 10.3 s. **A field's metadata by a name**
   (`game/meta.rs`: `Meta_Data` +0x7127a0, an SLK column's; `Meta_Profile`
   +0x712430, a profile key's; on by default): the answer kept in the
   object's table under `"%c_%s_%d_%d"`; one not kept yet looked for
   through every field the object has, each `Object_IndexId` and
   `Profile_Index` (2.4 million of each, two jumps into ours each) now
   in Rust, the game's small functions (a field's name, type, the table's
   new entry) called as they were. Not pure (the answer kept), so checked
   by a trace instead: each call's arguments and answer under the original
   and under ours over a whole loading, the two the same (132 thousand
   calls). 10.0 → 9.8 s. `Object_ListHas` (+0x6fec10): whether a field's
   list (at 0x17) has an id's four characters (or one of the two it is
   through a layer of ids, +0x6fdc80, the game's own called): 1.3
   million calls, 87% not there, so the whole of it ours (only the empty
   and found cases ours at first was slower: the original redid them);
   shadowed, the layer's way the original's; traced the same as the
   original's: 9.7 → 9.6 s. Last Guards now 9.6 s to its first frames
   (15 s before our own loading). **The script not parsed by the game**
   where ours runs it (`src/jass`, `[jass] vm=1` or `WC3RUN_JASS=1`):
   ours compiled first (once for the same texts: the game compiles a
   map's twice as it loads), then the game's compiler given each text's
   declarations only (wc3-build's `bytecode::declarations`: types,
   natives, globals' names, functions with no bodies; its program's names
   and addresses are what the game uses; of `Blizzard.j` only those the
   program has: wc3-build leaves out what the map doesn't use, the
   game's compiling 184 + 67 → 149 + 51 ms). Last Guards (now ours: a
   literal in parentheses, `("1|r")`, was typed by its text with them,
   an integer: fixed in wc3-build): the game's compiling 525 + 410 →
   184 + 67 ms, ours 2 × 220 → 214 ms; its first frames 10.3 → 9.7 s
   on ours. Checked: `tests/maps/jass.sh`, `execute.sh`, `saveload.sh`
   (`MODES="original jass"`) the same; the replay
   `win-losttemple-ai.w3g` (the map's script and four AIs on ours, each
   compiled by the game as declarations) 2151 turns, every checksum the
   recorder's. In that order:
   the map's files read by storm-rs, the data's tables ours (the game's
   SLKs and profiles with the map's object data over them, as wc3-rs's
   `obj_values` has them), the script compiled (jass-vm's program, no
   parse). The log says how long a map took (`map loaded in`: its file
   opened to its first frame of a world). A replay checked with
   `WC3RUN_DESYNC=1` is run with `WC3RUN_ACTIVE=1`: the game pauses its
   single-player games and replays when its window loses the focus, and a
   paused replay looks like a stall. What's
   left is the guest's code itself, spread thin (no one place), and the
   run loop between blocks.

   **Ghidra** (`tools/ghidra/decompile.sh <dll> <address>...`) gives a
   function's C: the DLL imported and analysed once into
   `~/Library/Caches/wc3-ghidra` with `symbols/*.ghidra.txt`'s names
   (`ImportNames.java`). Ghidra's release from GitHub unpacked in
   `~/Tools` with a JDK 25 (Homebrew's formula doesn't build on an Intel
   Mac with this macOS); on a Mac its decompiler is built once
   (`support/gradle/gradlew buildNatives`).

## Game.dll marked: what can be rewritten whole

`wc3-run inventory <game.dll or storm.dll> <listing.tsv>`
(`src/inventory.rs`) marks every
function of the DLL by what it reaches, so whole pieces can be picked to
write in Rust. The listing is Ghidra's (`tools/ghidra/inventory.sh
<the dll> <out.tsv>`, `Inventory.java`: each function's size, direct
callees (tail jumps too), indirect calls and jumps, imports, reads and
writes of writable memory, x87 instructions, the source files its strings
name); the DLL's code gives the twins and the contracts; its names are
`symbols/<dll>-1.26a.json`'s. Written to `inventory/<dll>/`
(Storm.dll's below):

- `functions.tsv`: each function's **kind**, what it reaches (functions,
  bytes), callers, source file (`~`: between two of the same file),
  status (native, replaced, matched), what blocks it, its twins' group,
  its contract's problems if replaced (ENTRY, EXIT, REGISTER; READ: a
  caller reads ECX or EDX it writes), a short
  one's shape (its code, numbers `#`), and **how a replacement is
  checked** (`check`, words a comma between): `self N` its self-test the
  same as the original on N inputs (`differs`: left off; `self`: no log
  given), `family N` one name for N sites (its check run once for all),
  `shadow` pure (`WC3RUN_SHADOW=1` runs it beside the original on every
  call), `loading` on by default (shadowed over whole loadings),
  `contract` its contract not kept (a self-test leaves it out), `replay`
  none of these (only replays and the maps' tests; none left since the
  string natives got theirs), `matched` byte for byte (`matching/`); and `similar`, a
  function written in C++ to match: how near its instructions are, in
  percent (`matching/results.tsv`; status `matched` at 100, `matching`
  below). The
  self-test's numbers come from its log: `WC3RUN_SELFTEST_LOG=<log>` (of
  `WC3RUN_SELFTEST=1 WC3RUN_REPLACE=1`, below); without one, `self`.
- `files.tsv`: by source file, how much of each kind; `natives.tsv`: the
  JASS natives so; `twins.tsv`: the twins' groups; `summary.txt` (the
  `check` words counted; the self-tests, a family's once: 270 of
  Game.dll's, 31,795,708 inputs, none differing on 2026-12-17).

Kinds, of a function and all it calls:

| kind | means |
|---|---|
| `pure-leaf` | no calls, no globals: arguments and the memory they point to |
| `leaf` | no calls, globals read or written |
| `pure-tree` / `tree` | only calls inside Game.dll, closed (without / with globals) |
| `runtime-tree` | closed but for the runtime (`inventory::RUNTIME`: Storm's SMem/SStr, `memset`, `memcpy`, `_ftol2` …) and the imports replaced in this build (Storm's in Rust, each ordinal at a replacement's address or a jump to one; not one around the original, `game::AROUND_ORIGINAL`: `SFileOpenArchive`, `SErrDisplayError`) |
| `open` | reaches an indirect call, another import, or a jump into a middle (`blocks` names them) |

1.26a: 9502 pure leaves, 1435 leaves, 5121 pure trees, 1591 trees, 9850
runtime trees, 44748 open (the most by indirect calls: virtual methods,
41503). **Twins**: functions of the same instructions but for the globals
and the functions they name (masked in a hash of each one's code), the
compiler's copies of a template in each object: 2799 groups of 37465
functions, 1008 groups (19279) closed. One Rust function replaces a group.

**Families** (`src/game/stpl.rs`, Storm's `stpl.h` templates): a
replacement listed at each site (`src/game/stpl_sites.rs`, made by
`tools/stpl-sites.sh`, `tools/twins.py` over `functions.tsv`; a family whose code calls another
keeps the sites whose call goes to that one's twins), one name for all,
its check run once (each site shadowed). A handler reads its site's own
constants (a vtable's address in its code) at `game::site()`, the
replaced function being run. In now (3398 sites):

| name | sites | what |
|---|---|---|
| TSList_Clear | 384 | an intrusive list's every link unlinked, then its terminator |
| TSList_UnlinkAll | 185 | an intrusive list's every link unlinked (its offset read) |
| TSList_UnlinkAll0 | 68 | the same, the link at an object's start |
| TSList_Clear0 | 74 | `TSList_Clear` over `UnlinkAll0` |
| TSList_Delete | 156 | a list's deleting destructor: `UnlinkAll`, its terminator unlinked, with flags bit 0 the list freed (SMemFree, the file from the site's code; checked with SMemFree's import a stand-in, the frees compared; not shadowed) |
| TSList_ArrayFree | 156 | an array of lists freed: each list's objects and terminator unlinked, then the data freed (SMemFree's stand-in in the check) |
| TSHashTable_MonitorFullness | 155 | a bucket's chain counted into the table's fullness; past 0xd the site's own `InternalResize` called (a stand-in in the check: its calls compared) |
| TSHashTable_InitBuckets | 126 | a table's buckets made anew: mask 3, the site's own `SetCount(4)` (a stand-in in the check), each bucket not of offset 4 unlinked and emptied |
| TSGrowableArray_Reallocate4 / 8 / 12 / 16 / 20 / 24 | 98 / 36 / 9 / 13 / 11 / 7 | an array's new max (its elements of that size): SMemReAlloc in place (flag 0x10), else SMemAlloc, the elements copied, the old block freed (Storm's three a stand-in each in the check, `frees::ImportSeen`: its calls compared; one site left by its contract, a caller reads ECX) |
| TSGrowableArray_New4 / New8 | 64 / 16 | one more element: past the max, the granularity (0: the site's own `Pow2Capped` call) rounded up to and the site's own `Reallocate` called; EAX the new element (stand-ins for both calls in the check) |
| TSGrowableArray_SetCountPod | 33 | the count set; more than the count and the max: room made as `New`'s |
| TSGrowableArray_ListsReallocate | 155 | an array of lists' new max: the lists past it emptied, grown in place or a new block whose lists start empty (the old ones' offsets) while the old ones are emptied, the old freed (Storm's stand-ins in the check) |
| TSGrowableArray_ListsSetCount | 155 | an array of lists' count: more, room made (the site's own Pow2Capped and Reallocate) and new empty lists (offset 0xdddddddd); fewer, the lists past it emptied |
| TSHashTable_InternalResize | 126 | a table's buckets resized: every node into a list of its own (the original's on its stack, ours in a block of its own: none left pointing at it), the site's own `ListsSetCount`, the buckets emptied with offset 4, the mask set, each node linked last in its new bucket |
| TSHashTable_InternalClear | 156 | the count 0, the list of all emptied, each bucket's nodes unlinked (warn) or given to the table's virtual `delete` (a stand-in that unlinks in the check) |
| TSHashTable_Destroy | 156 | the site's own InternalClear(1), count 0, mask -1, the site's own lists' free on the buckets, which are zeroed |
| TSHashTable_Dtor | 156 | the vtable, the site's own InternalClear(1), lists' free and UnlinkAll, the list of all's terminator unlinked; EAX this + 8 |
| TSHashTable_Insert | 139 | `New(hash, a, b)`: the site's own InitBuckets on a mask of -1, the bucket `hash & mask` (again after the site's own MonitorFullness says it grew), the node made by the table's `vtable[1](bucket, a, b)`, its link in the list of all put last |
| TSLink_DeletingDtor | 36 | the vtable written (the site's), the link at +4 unlinked, flag 1: this freed (SMemFree's stand-in in the check) |
| TSFixedArray_SetMax4 | 19 | the max set; data or a max: the data reallocated to max * 4 (SMemReAlloc) |
| TSFixedArray_Set4 | 18 | the max set, the data reallocated (as SetMax4), the source's words copied, the count set |
| TSFixedArray_CopyCtor / TSGrowableArray_CopyCtor | 73 / 58 | three words 0, the site's own `Set` given the source's count and data (a stand-in in the check); the growable's granularity copied too |
| Frees_Field0 | 18 | the pointer at 0 freed (SMemFree) and zeroed when set |
| TRefCntPtr_AssignTyped | 1009 | `operator=(T* p)` with a type check: p kept if IsA(p's GetTypeId (vtable +0x1c), the class's id (the site's own call)), else null; the old one's count one less (at 0 its vtable +0 called), the new one's one more (stand-ins for the calls and methods in the check) |
| TRefCntPtr_CtorTyped | 1010 | null, then the site's own `operator=` given p (the original's exception frame left out: nothing throws through it) |
| Pool_New | 359 | a pool's `New(size)`: the site's own `Alloc(size, file, -2)` on the pool, then on a block the site's own constructor (the exception frame left out) |
| Pool_NewVt | 320 | Pool_New with the vtable written after the constructor |
| TSList_LinkNode | 31 | an object's link moved: before a relative (none: last), or after it (how 1; none: first) |
| TSList_LinkNode0 | 22 | the same, the object its own link (offset 0) |
| TSGrowableArray_Fill8 / Fill4 | 11 / 11 | elements first .. first + count (at most the count) set to a value (read again for each) |
| TSLink_Unlink | 49 | a link out of its list |
| TSLink_UnlinkTwo | 76 | an object's two links (+0xc, +4) unlinked |
| TSLink_UnlinkTwoIf | 60 | the same (+4, +0xc), if the first has a next |
| TRefCnt_Release | 2064 | a count one less; at 0 the object's delete (its vtable's first) called back in the guest, its EAX returned (not shadowed: the delete isn't undone) |
| TSHashTable_New / New10 | 127 / 17 | a hash table's constructor: its vtable (each site's own), its list empty (link offset 0xc / 0x10), mask -1 |
| LinkedObject_Delete | 17 | a destructor: its vtable (the site's), its link at +4 unlinked |
| TSHashTable_Ptr | 28 | a hash table's node of a hash, along its bucket's chain |
| TSHashTable_PtrKey | 20 | the same, of a hash and a key (+0x14) |
| TSHashTable_PtrKey4 | 5 | the same, the hash at +4, the key at +0x18 |
| TSHashTable_PtrName / PtrNameCase | 34 / 18 | the same, by a name: its hash Storm's (SStrHashHT: ours), the node's name at +0x14 compared (SStrCmpI / SStrCmp: ours, a null pointer the original's); the sites whose calls go to those imports (`twins.py`'s `=<address>@<offset>`) |
| Pow2Capped8 / 10 / 12 / 16 / 21 / 32 / 64 | 81 / 12 / 16 / 25 / 167 / 30 / 108 | a size's highest power of two, capped (the cap also written at +0xc) |
| Pow2Capped8NoWrite / 64NoWrite | 24 / 13 | the same, the cap not written |

Each the same as the original on 100,000 lists or sizes built in guest
memory (memory and EAX compared; EAX not where the original leaves the
caller's); shadowed on a map's load, about 530,000 calls (the hash
lookups the most), none different. With every replacement on, the
Windows replay `(2)HillsOfGlory` (`WC3RUN_DESYNC=1`): 698 turns the same. `TSList_UnlinkAll`'s loop jumps back to +2, into
the jump a switch puts there: `hook::trampoline` moves such a function
whole (`moved_whole`: its body read linearly, re-encoded elsewhere, its
branches within it following; none with an indirect jump). The contract (`WC3RUN_SELFTEST`)
leaves out a site entered in its middle (one TSLink_UnlinkTwo).

**Natives of a line or two** (`src/game/natives_simple.rs`, 71): the
44 `Convert*` (`mov eax, [esp+4]; ret`, the whole function their
`starts`: one check), `GetHandleId`, `IsHeroUnitId`, `VersionGet`, and the
game setup's getters and setters through `[0x6FAB65F4]` (players, teams,
game types, map flags, speed, placement, difficulty, densities, start
locations and their priorities, fog). The empty natives (`DebugBreak`,
`DisplayText*`, `SetTerrainFog`, ...) are among the tiny functions. Checked on two copies of a made-up setup the global
pointed at in turn (memory and EAX), 20,000 inputs each; shadowed, and
`tests/maps/jass.sh`, `execute.sh` the same with every replacement on.

**Single leaves** (`src/game/leaves.rs`, 26): the most called
`pure-leaf` functions whose contract is clean (`functions.tsv`'s
`contract` column empty): FourCC_Hash (a code's Storm hash, 2133
callers), FreeList_Push (1238), FourCC_FromText / ToTextTrim / Signed,
IdList_Take / Add, Get3, Ends_Equal, IndirectIf, setters that mark a
dirty flag, two constructors, TSList_Init, Push4, Zero6, IsHeroId,
Stack_Top, Bits16 …; each on 100,000 inputs in two copies of a page,
shadowed (about 250,000 calls, none different), the replay the same. Left
out: four whose callers read ECX or EDX after them, which the original
keeps and compat32's thunk doesn't (`wc3-run contract`); `__aullshr`,
which takes CL and EAX: a switch passing EAX takes ECX for its return
address (the replay differed at turn 2; the check, calling ours directly,
couldn't see it).

**An object's data field by its id** (`src/game/object_fields.rs`, 87:
ItemData_Field 19, UnitData_Field 53, Data4218_Field 15, found by
`tools/field-getters.py`, each site's table and field read in its code):
the id's Storm hash (FourCC_Hash), its node in the game's items' or units'
table (TSHashTable_PtrKey), a field: behind IsItemIdPowerup, Sellable,
Pawnable, GetFoodMade, GetFoodUsed, GetUnitPointValueByType (natives that
`jmp` there; their own entries fail the contract: ENTRY, EXIT) and their
other callers: Rust calling Rust, the whole tree. Checked with the game's
table object swapped for a made-up one (8 buckets, 24 nodes, ids asked
and not, a key off by one), 2,000 inputs a site.

**Class numbers** (`src/game/chains.rs`, 458 sites): a root `xor eax,
eax; ret 4` (78) and each subclass's "its parent's plus N" (380): one
handler walks the site's chain in the code to its root (the roots by
list: a replaced one's first bytes are a jump), found by
`tools/class-chains.py` (chains ending at a root, contracts clean). Each
site's original against ours; shadowed (about 40,000 calls), the replay
the same.

**Tiny functions by shape** (`src/game/tiny.rs`, 7581 sites): the
`shape` column of `functions.tsv` (a short function's code, its numbers
`#`) grouped, leaves whose contract is clean: `mov eax, a; ret [n]`
(5674 constants), a constant stored at this (+b) (264), a field set from
an argument (59), a field read (143), a field's address (21), this (83),
a bit field (35), a field copied out through the argument or in from it
(32), an argument returned (11), a field 0 / not 0 / positive (5), a
field or 0 on a null this (6), a pointer's pointer's field (3), a
constant stored through the argument (3); AL or AX set, EAX or-ed (36:
the caller's EAX the handler's first argument, `eax: true`, not
shadowed: the shadow's original gets no EAX); a global's
read (37), plus N (29), set from ECX (25), to a constant (4), and-ed
(13), stored through the argument (24); `ret [n]` doing nothing (475) and
`xor eax, eax; ret [n]` (589), shorter than the 5-byte jump: taken when
int3 padding follows (`hook::trampoline` moves such a one whole). A
global's check: the original and ours from the same word, it put back
after; EDX compared too (`hook::call_regs_edx`). The contract counts EAX too when the original never writes it: a
caller at 0x6f6831b2 compares the EAX of the call before past a store's
call (LTCG's), so that store is left. Their numbers
in `tiny_sites.rs` from the DLL's code (`tools/tiny.py`; a replaced one's
first bytes are a jump), one handler for all. Every site's original
against ours; shadowed (about 490,000 calls, none different), the replay
the same. It found a fault of the shadow itself: the game got EDX 0 from a
shadowed call (only EAX came back from the original; a virtual call's
caller read EDX): `call_stub` keeps what the function leaves in EDX now
(`hook::call_regs_edx`), the shadow returns both.

**Destructors that only free** (`src/game/frees.rs`, 4046 sites; 156 of them TSList_Delete's first): of any
kind but for Storm's SMemFree (#403, through the import's jump at
0x6f6eb558) and the functions they call (called in the guest: open ones
too, most deleting destructors' own), their code a few ops: a field's
block freed if not null (EAX its value or SMemFree's answer), constants
stored (a vtable, cleared fields, EAX's 0), a `thiscall` function of no
arguments called on this (2955 sites), the deleting ones' `if (flags & 1)
SMemFree(this)` (some not on a null this), this back (`ret 4`),
`stdcall` ones' `f(p); SMemFree(p)`, and links unlinked (`TSLink::Unlink`
inlined, its 51 bytes matched whole; this in EDI, ESI a temporary). The ops, offsets, the function
called and the file and line given to Storm read from the DLL's code by
`tools/frees.py` (a decoder of the dozen instructions they're made of;
each free's call must be SMemFree's) into `frees_sites.rs`. Checked with
the import's slot pointed at a stand-in and the called function's first
bytes a jump to another, one for each function (put back after;
`mem::write` tells the JIT),
each noting its calls (`cpu.thunk`): two copies of a page, the freed
fields null or not, each unlinked link in a list of its own or not
linked, the flags 0 to 3; the pages (pointers into a page moved back),
the calls and EAX compared. Not shadowed (they free: `NOT_PURE`); the replay the same. One
is left by its contract (a caller at 0x6f67012c reads the EDX SMemFree
left).

**A static object's method called** (`src/game/wrappers.rs`, 2150
sites, the pools' `atexit` destructors): `push` constants, `call K`
(`mov eax, C; ret`, the object's base), `add eax, d; mov ecx, eax; call
Y; ret`: ours calls Y on C + d with the constants (`tools/wrappers.py`
into `wrappers_sites.rs`). Checked with Y's first bytes a jump to a
stand-in popping what Y pops (its first `ret`, decoded: the pushes must
match), noting ECX, EDX and the arguments; the objects are the game's
own, so never called in a check. Not shadowed (`NOT_PURE`).

**Constructors: the base's, then fields set** (`src/game/ctors.rs`, 957
sites): `push esi; mov esi, ecx; call B`, then stores of constants (the
vtable, mostly), globals' values (`mov r, [g]`) and registers set since
(`xor r, r`, `mov r, c`), then `mov eax, esi; pop esi; ret` or `pop esi;
ret` (`tools/ctors.py` into `ctors_sites.rs`, any B: most are open). Ours
calls B (ECX and ESI this) and runs the ops; EAX this or as left, EDX as
left. Checked on every site with B's first bytes a jump to a stand-in
noting ECX, EDX, ESI (B may be another family's: its jump overwritten and
put back), two pages compared. Not shadowed (`NOT_PURE`).

**Deletes into a static pool** (`src/game/pooldel.rs`, 1075 sites, a
pooled class's `delete`): `obj->vtable[1](0)` (its destructor; EDX its
address, as the original's `call edx`), then the pool's `Free(obj, 0, 0)`
on C + d (`K`: `mov eax, C; ret`), stdcall (`tools/pooldel.py` into
`pooldel_sites.rs`). Checked on every site with an object whose vtable
slot is a stand-in and Free's first bytes a jump to another, each noting
ECX, EDX and its arguments. Not shadowed (`NOT_PURE`).

**Unwind funclets** (`src/game/unwind.rs`, 10744 sites: what the C++
runtime calls with a frame's EBP to destroy its locals as an exception
passes): `mov ecx, [ebp+d]` or `lea ecx, [ebp+d]`, `add ecx, k`, `jmp T`;
or `T(*(ebp+d2), *(ebp+d))`, cdecl (`tools/unwind.py <game.dll>
asm=<objdump listing>` into `unwind_sites.rs`; nothing may branch into
the 5 bytes our jump takes but the start). Ours reads the frame through
the caller's EBP and calls T. The contract analysis follows a `jmp` into
T's body (its ENTRY and EXIT problems T's): for the replacements that
make that tail jump themselves (`contract.rs`'s `TAILS`) it's a call
(the natives' too).
Checked on every site on a made-up frame of 64 KB (frames go 22 KB below
EBP), the original through a trampoline that sets EBP, T a stand-in
(once for all its sites). Not shadowed (`NOT_PURE`).

**Functions of straight x86** (`src/game/native_calls.rs`: Native_Calls,
1182 JASS natives, and Call_Chain, 58378 other functions not taken by an
earlier family): decoded by `tools/native_calls.py <game.dll>
asm=<listing> [--all]` into `native_calls_sites.rs` and
`call_chains_sites.rs`, ops on EAX, ECX, EDX, EBX, EBP, ESI, EDI (EBP a
register like EBX: the callees ours calls get the caller's, as no
function reads it as it came; a scaled index's address into register 4
first, ours only). The
decoder follows every way from the start (within the function's size,
forward only: no loops yet), each instruction's state (the stack's
depth, the pushes not yet a call's, the locals, the kept registers, the
cookie) the same however it's reached, a register read only where every
way there wrote it (EBP not at the start; EAX as the caller left it:
`Call`'s, compat32's thunk keeping it in the TEB's
ArbitraryUserPointer); the ops in address
order, a jump an op's index. What it reads: `mov`/`movzx`/`lea` of
registers, constants, globals, fields, the arguments (`[esp+k]`, the
depth followed: read where they are each time, written to, their
addresses taken) and locals; stores of them (fields, bytes, globals,
locals, arguments); a byte into a register's low byte;
`add`/`or`/`and`/`sub`/`xor`, shifts, `inc`/`dec`/`neg`/`not`, `imul`
of a register, `sbb r, r` and `sbb r8, r8` (the carry), `rol`/`ror r, c`
(flags not known after), `movzx`/`movsx` of a register's low or
second byte or its word (`movsx r, m8` too), `test r/m8, r8`, `op [g], r`
of a global (`AluGlobalReg`), `add`/`or`/... of a constant
(`81`/`83` and eax's short forms `05`/`0D`/`25`/`2D`/`35`) or
a register into memory; `cmp`/`test` (dwords, bytes) and the branches
and `setcc` on them (the conditions the flags say: after `cmp`, `sub`,
`add` and the logic ops all but parity, ours working carry and overflow
out as x86 does; `neg` those of `0 - r`, so `neg; sbb r, r` is
`-(r != 0)`; after `inc`, `dec` and shifts zero and sign);
a switch, `jmp [T + r*4]` with r bounded just before (`cmp r, n-1;
ja`, stores to memory, loads of other registers and kept registers'
pushes between them; a byte table `movzx r2, [B + r]`
between too, r2 then below its greatest and one): `Switch(r, n)` and
the table's n jumps read from the DLL (targets within the function,
none back);
loops (jumps back: the ways' states met till none changes);
`div`/`idiv r` and `cdq` (by 0 or a quotient past 32 bits: the
original's #DE, so the check's input left out, the game's a panic);
`[rep] movsd/movsb`, `[rep] stosd/stosb` (forward; the check's count
cut at `STEPS`); `mov dword [g], imm` (`StoreGlobalImm`); `sub esp, n`
mid-way (n/4 pushes of 0: a call's room, `fstp [esp]` into it); the
x87 (`FLd` ... `FStcw`: loads, stores, arithmetic of memory and
registers, compares, `fxch`, `fchs`/`fabs`, `fnstsw ax`, `fldcw`/`fnstcw`)
done on the guest's own FPU by `emu::fpu`'s operations, as its `exec`
does each, so ours does the original's x87 work in its order (ST0 out of
a replacement as the original leaves it; the stack's depth not
followed); shifts by `cl` (flags not known after); `movzx r, r8/r16`
(`Movzx`, no flags); `cmp r8, c` (`80 /7`, `3C`); `sub esp, n` as the
locals after a first instruction or two (nothing pushed yet); `call
[g]` of a pointer in a global not an import's (`CallGlobal`, a method's
way: the check's object in g); a method given the pushes and leaving
them (`n | KEEP`, popping none) when its taking them won't decode (a
later call pops them: `push p; call [vt+o]; mov ecx, eax; call f`);
`add esp, 4n` of words calls left pushed (`Drop`: cdecl calls popped
together later; one right after a stdcall call isn't the callee's); `add`/`sub`/... and byte `test`/`cmp` of a local's or
an argument's word (its address in register 4); a global only in a section of the image (`mov edx, [0x10]` in code
never run once had the check's saving of its globals read the host's
0x10); a virtual call given more words than the same call elsewhere in the
function (the same vtable offset, ECX from the same register: `call
[vt+0xec]` with none, then `push ecx; call [vt+0xec]; push eax; call
[edx]`): the fewest taken, the rest left for a later call (`FEWEST`, a
last round of tries; vtables over the whole DLL agree on 109 offsets of
293 only, no use); a call of a virtual call's thunk (straight on, no branch, call, push
or pop or ESP, to a `jmp r` or `jmp [m]`, or a `jmp` to such a
function: `mov eax, [ecx]; mov edx, [eax+o]; jmp edx`, `vthunk`): a method's call, all the pushes, as
`call [vt+o]`; imports' pops beyond `src/win`'s: wsock32's ordinals by
`wsock32.rs`'s names, MSS's `@N` decoration, and `WIN_ARGS` (the
stdcall imports the game calls as they are: GDI, user32, OpenGL, COM
..., their declared arguments); `seto r8` right after a `mul`/`imul` (new[]'s size check: `SetO`, the
byte 1 when the high half isn't 0, or isn't the low's sign); a jump
into the code after the inventory's end (another function's start
there, a tail they share): the function decoded again on to the first
`int3`/`nop` after a `ret` or `jmp` (`extent_far`, at most 0x1000
bytes); an aligned frame (`push ebp; mov ebp, esp; and esp, -A; sub esp, N`:
`AlignFrame(A, N)`, the locals below the aligned base, ours's own there
too; the caller's EBP written where the original's push puts it; the
calls' `Esp` counted from the base, `exec` adding the base's distance
from the return address; arguments only as `[ebp+8+4i]` while EBP is
the frame's, none through ESP; EBP kept and popped again the frame's,
`EspAddr(5, -4)`; its end `mov esp, ebp; pop ebp` or `leave`); `mul r` and `imul r` (`Mul`: EDX:EAX, flags not known after); `op
[g], c` of a global (`AluGlobal`, the check's object there); byte ops of AL, CL, DL, BL (`AluB`: `op r8, r/m8`, `op r/m8, r8` of
registers, `op al, c`, `op r8, c`, `neg`, `not`; `cmp` of bytes both
ways; the rest of the register kept, the flags 8 bits wide); a byte
stored to or compared in an argument too; a `ret` with EAX not known (`EaxUndef`: the cookie's `xor eax, esp`
left in it on a way skipping the body; garbage to the callers): the
check doesn't compare EAX on an input ending there; `or r, -1` and `and r, 0` as constants (r not read); 16 bits (the `66` prefix: `MovW`, `StoreW`, `StoreWImm`, `AluW`,
`CmpW`, `TestW`, the flags 16 bits wide; memory read through a register,
a local's or an argument's address in register 4, a global read only);
`[esp + r*s + d]`, a local array (or the arguments) indexed (its start
into register 4, then `Scaled`); `movzx` of an argument's byte or word;
`mov eax, n; call __alloca_probe` first as the locals (`Frame(n)`, up
to 0xF000: the check fills 0x10000 below; EAX not known after); a
method leaving its pushes for a call after it (movs and pushes
between, `mov ecx, eax` either encoding; then `call T`, T popping those
and every word pushed before the method, exactly: T popping fewer may
be a method taking its own and T words pushed earlier, and the check
can't tell, its methods' stub popping as ours says; one such made the
replay call 0) chosen for that call alone (the try
giving every method of the function that broke the others); `jmp [g]` of a pointer in a global (`TailGlobal`, the check's object
there) and `jmp [slot]` of an import (`TailImport`, popping as the
import does; not a function that is only that, an import's thunk: the
families' checks and hooks find Storm's functions by those, and
replacing them made `TSGrowableArray_Reallocate*` differ); a tail jump through a pointer (`jmp r`, `jmp [g]`) pops
as the function's other exits do (its callers clean up as they say;
the check's methods' stub then pops as their `ret n`); `test ah, c` (`TestHigh`) and the parity flag (`jp` after
`test ah, 0x44`); x87 sites only on the emulator (compat32 has none).
The check puts the FPU back before each run and compares it after (TOP,
empty registers, status and control words, the registers' bits);
padding (`nop`, `lea r, [r]`);
`push` and `call T`/`call r`/`call [s+o]`/`call [import]`; `jmp T`/`jmp r` tail
calls given the function's own arguments; `ret`/`ret n`. EBX, ESI, EDI
pushed before they're written are kept (popped before each way out:
RestoreReg); when the function won't decode so, after a call or a
jump such a push is an argument (`push edi; push ebx; call f` mid-way).
Locals: `sub esp, n` (first): Frame, below the return
address where the original has them (`Cpu::reserve` keeps them from the
guest calls ours makes; a byte of them, read or written, by its
address in register 4: `Local(4, o)` then the byte op on `[4+0]`, as a
global's byte read; a global's byte written not: the check finds the
globals written by their ops); or, when the function won't decode with it as
an argument, a first `push eax/ecx/edx` (the compiler's `sub esp, 4`):
a word with the register's value, `pop eax/ecx/edx` at the end its
`add esp, 4`. A call given no pushes right over the locals (`push ecx;
call f; pop ecx`, `mov [esp], eax; call f`) may take them for its
arguments: left out unless its callee decodes and reads no stack word.
The CRT's helpers moving their caller's ESP (`__alloca_probe*`,
`__SEH_prolog4`/`epilog4`) are never called or replaced (the replay
found `__alloca_probe_16` once it decoded). An SEH frame (`push -1; push handler; mov eax,
fs:[0]; push eax`, `mov fs:[0]` of its record, put back at the end) and
the `/GS` cookie (`xor r, esp` of `__security_cookie`, pushed or kept in
a local, `__security_check_cookie` at the end): no ops, their words
locals (the game raises no exception and a fault of its own is the crash
report; a mod's exception passing such a function finds no frame of it
and runs none of its destructors: "Exceptions"). A call takes
the pushes its callee pops (every `ret` of it the same; none: the
functions its jumps out of it go to; an import's, or its jump stub's
`jmp [slot]`: Storm's by its export's first `ret` in Storm.dll's
listing, `storm=<Storm.dll> stormasm=<listing>`, or the import of
Storm's it jumps to before one (`SErrSetLastError`'s `SetLastError`),
MSVCR80's none, the rest as `src/win` declares them, `"Name" =>
stdcall(n` (each name of an arm `"A" | "B" =>`: the critical
sections' were missed); the callee's `ret`s up to its last instruction, past the
inventory's size when that stops short of it), or an `add
esp` right after says it pops none and how many were its; the pushes
under them a later call's (the compiler pushes early), all taken by
each way out; a method (`call r`) all of them. A cdecl call with pushes
waiting and no `add esp` right after (the compiler pops two calls'
words at once later, `push a; call f; push b; call g; add esp, 8`): all
of them passed and left (`KEEP` in its count), the later call taking
them; a callee given more than it reads doesn't see the rest. The
pushes are written where the original's are (`Push(r, d)`: d bytes
below the return address, an aligned frame's base) and a call is made
in place over them (`hook::call_in_place`: its return address the word
right under its arguments, nothing copied), so their address can be
taken: `mov r, esp` and `lea r, [esp+k]` over them, `[esp+k]` of one,
`sub esp, n; mov eax, esp` (a vector passed by value), `fst [esp+k]`
into one. A call to
itself: not this family (the check's stand-in would be its own start). ECX and EDX after a call are the callee's
(`hook::call_regs_out`), as the original reads them. Natives: the
argument count from the registration's signature, cdecl. The others:
the stack words as far as `[esp+k]` reaches (a cdecl tail call's: 8);
the inventory's contract anything but ENTRY; with READ (callers read ECX
or EDX it writes), or EXIT and REGISTER both (the inventory's contract
stops at a tail jump, what it calls "left as it came" the tail's callee
may write), a `Call_Chain_Regs`, leaving ECX too as the original does. `contract.rs`'s
KEEPS: REGISTER isn't a problem for these (ours leaves ECX, EDX, EAX as
the original does); its tails followed, it still finds one (a store's
`jmp` within the function taken for a tail) and selftest leaves that
one out.

Checked on every site, each function it calls a stand-in popping what
that one pops (leaving ECX and EDX as they came) that notes what it's
given and answers a pointer into the object (a thunk for each place in a
site's list of functions, pop and count: the function it stands for the
site's, `SLOTS`; 262144 thunks at most, the trampolines' too: 65536 ran out at 60,000 replacements). The object: 128 KB at
0x90900000 of 0x90 bytes, so every field read is 0x90909090, every
vtable word too; a method called at 0x90909090 goes on to its stand-in
at once (the emulator's `trap`: the object's bytes are written to and
read as data, a NOP slide over them would run them), elsewhere it
slides into a jump to it (methods of one pop and count a site: one
stand-in). The arguments, ECX, EDX, EBX, ESI, EDI point into it, the
globals it reads or writes hold it for the while, the stack below is
0x90 bytes too (a local a stand-in was to make: the object). Ours runs
first, through a thunk called as the original is (its locals at the
same addresses, its calls to the same stand-ins), noting the calls it
makes; where it reads or writes where nothing is, or calls a method
not the object's (a vtable it wrote itself: the game's code on these
inputs), the original faults or runs the game's code too: that input
left out. Then the original; each call's function, ECX, EDX, EBX, ESI,
EDI, arguments, EAX, the object's 128 KB and the globals after
compared, each call's arguments as many as the op ours made it by
says (not the fewest its function is given in the site: that hid a
cdecl call given none). Then again with each call whose answer is
compared before anything reads through it (`tested`, jumps followed)
answered 0, one at a time, counted by the calls ours made. Then 24
rounds of a mixed object (its first 16 KB of words the object, 0, 1,
small, 16 bits or a word of it, seeded by the site and round), so the
ways 0x90909090 never takes are taken too; a site none of them reached
goes on to 128 rounds; one mixed round of each 4 gives the arguments
small numbers (0..15: an index, a count), another ECX and EDX (the
sites none was compared on 2034 to 1172) (`ROUNDS_MOST`: some 250 sites more compared, the
Call_Chain check 4 minutes to 6.5; 512 reached ~120 more in 14). Ours may write only in the
object, the globals put back after, the stack below its return address
and its arguments (`fine_w`; not the frames above, which a loop's
writes once wiped): anywhere else and the input's left out (the
original not run on it), so no round writes the game's memory or leaves
ours's writes for the original to read. Loops: ours runs at most
100,000 ops on an input (`STEPS`), past that the input's left out too
(a list of the object's words, a count of 0x90909090 never ends; the
original's would hang the check, so it isn't run). A site the check
compared on no input at all isn't put in: its address goes in
`tools/native_calls_unchecked.txt` (from the selftest's debug log, "no
input compared"), which the generator leaves out (but those the live
check compared, `native_calls_live.txt`); about 1720 so, 820
of them with no loop (every input faulting ours). An import's slot
holds a stand-in for the while (and isn't made the object as a global
read is: a slot both called and read, `mov esi, [slot]; call esi`, once
had the original call the methods' stub, popping none). A run of ours making more than 256 calls of the
stand-ins is left out as a loop not ending: a count from the 0x90 fill
loops long, and the answers it writes into the object become the
methods' NOP slide's bytes (an `enter` once ran the stack into its
guard). Methods (`call r`/`call [s+o]` to the
object, a native's `jmp r`): the object's NOPs slide to a stub at its
end, `pop [ret]; call method; add esp, [n]; jmp [ret]` (its two words
on a page apart), `method` popping none and noting the k-th call by
ours's k-th (`METHODS`: the bytes it pops, its words), so a function's
methods may pop and take each their own. A function's size is the
inventory's or on to its last `ret` (`extent()`: the inventory stops
after a call it takes for one never returning). `mem::readable` knows a thread stack's
guard page (`mem::guard`): a loop read into it.

Calls are made at the original's ESP: `Op::Esp` before each (the depth
there less the call's arguments), the stub (`hook::call_stub`) keeping
nothing of its own on the stack (registers and arguments in its data
page) and giving EBP as the function has it (`CALL_EBP`); with no word
between the locals and the arguments, below the locals. `WC3RUN_DESYNC`
leaves `hook::DESYNC_IN` (game+0x5516e0, the function its turn probe is
in) the original's: replaced, the probe's never reached and every turn
looks different. `WC3RUN_SITES_OFF=<file>` leaves the sites at its
addresses off (bisecting a replay); the trace target
`wc3_run::game::native_calls::ops` logs each op run with the registers. Not shadowed (`NOT_PURE`); their
tail jumps are ours (`contract.rs`'s `TAILS`). `WC3RUN_CHECK_FROM=<hex>`
(and `WC3RUN_CHECK_TO`, the same for one) checks the sites from there on (a crash in the check: its trace log
`wc3_run::game::native_calls=trace` names the site and the input).

**Calls back into the guest nest**: a replacement calling a guest
function that calls a replaced one ... is one host frame of about 1.7 KB
each time (`hook::call_fast` and `call_stub`, 2048 deep at most each: a tree of objects each
deleting its children goes past 60). The game's thread is the main one
(AppKit's), 8 MB by default, which a replay's deep frees went past (a
host SIGSEGV just under the stack, `frees_h`, HillsOfGlory): 64 MB, by
the program's header on macOS (`-stack_size`) and Windows (`--stack`,
`/STACK`: build.rs, the binaries'; a program running the game in its own
main thread, the launcher, does the same), on Linux by the limit raised
and the process started again once (`os::process_ready`,
`WC3RUN_BIG_STACK`). Guest and host threads are given 64 MB.

**Storm.dll and Game.dll at their own addresses, always** (0x15000000,
0x6F000000). The loader can relocate a module, but the replacements and
their tables name the game's places by whole addresses (some 363,000 of
them), so a moved Game.dll crashes at once: the launcher 0.0.30 did on a
Windows where something had that place before `main` (`game.dll at
0x1410000 (relocated)`). On Windows `os::process_ready` (first in `main`)
looks at the places; one taken, the program starts itself again suspended,
takes them in the child before any code of it runs, waits and exits with
its code (`WC3RUN_ROOM`; one job: the parent killed, the child goes too).
Not to be had even so: `play()` says it instead of running. Tested by
wc3-launcher's `tests/taken.ps1` (`TAKEN=6F000000`).

### What's left, and the next families

`inventory/game.dll/summary.txt` after the straight x86 functions'
contracts let in, the unwinding funclets, the unchecked sites and the live check (2026-12-25; 1.26a; replaced
counts a function whatever family took it):

| kind | functions | replaced | left |
|---|---:|---:|---:|
| `pure-leaf` | 9502 | 9489 | 13 |
| `leaf` | 1435 | 1429 | 6 |
| `pure-tree` | 5121 | 5117 | 4 |
| `tree` | 1591 | 1586 | 5 |
| `runtime-tree` | 10191 | 10074 | 117 |
| `open` | 44408 | 44242 | 166 |
| all | 72248 | 71937 | 311 |
| JASS natives (`natives.tsv`) | 1291 | 1289 | 2 |

The next families: what stops `native_calls.py` on the functions with a
clean contract not replaced yet (most first, counted before 2026-12-24,
whose own count is right below; a scratch script running
`site()` on each and counting the `No`s by where they're raised; of
`site()`'s tries the one that got farthest):

| what stops it | left | what it needs |
|---|---:|---|
| sites compared on no input (`native_calls_unchecked.txt`) | ~476 | inputs that reach them; why each input's left out is `fault(n)`'s number (below) |
| the pushed words as a place: pushes past `KEEP` (the pushes' own: in the guest's stack since 2026-12-09, 153 sites more; `[esp+k]` anywhere in the locals and arguments: 70 more) | ~120 | look first: no `[esp+k]` of a kept register's word was left (counted 2026-12-09) |
| an import's own thunk (`jmp [slot]` alone) | ~140 | left as it is: hooks and checks find imports by them |
| a callee's pops not known (2026-12-09: `__alloca_probe` after an SEH record and 24 imports in `WIN_ARGS` done, 29 sites; left: callees with both `ret` and `ret n`, `TAIL_ONLY` callees, single ones) | ~110 | a long tail: 1 to 6 sites a callee |
| a method given pushes a later call takes (`call pops more than pushed`; where a run reached it, `native_calls_methods.txt` gives its pops, and most `pop edi`/`pop esi`/`push ebp` rejections behind it; 2026-12-09: `later_part`, a direct call a few loads, pushes and direct calls after it taking some, the method the rest: 22 sites) | ~180 | the rest stop later for other reasons, or the words aren't a method's (pushes kept over cdecl calls) |
| EBP read as it came (a funclet's); `push ebp` mid-way | ~150 | `unwind.rs`'s for funclets |
| a method's call right over the locals, none pushed (its arguments may be the locals; a direct call's and an import's done 2026-12-09: the check notes up to 4 words over the return address, not the locals' top one, the cookie's, `seen_words`: 43 sites and 5 natives) | ~5 | the methods' stand-in to note them too |
| switches not bounded; `ret n` where the rest pop otherwise | ~130 | look first |

Then (2026-12-24): the contracts that kept functions out. ENTRY is only a
jump into the 5 bytes ours's switch overwrites (one past them runs the
original's code as it is, with what its source has): 184 functions had
the word, 6 have it now. READ (callers read ECX, EDX or EAX it wrote) and
EXIT with REGISTER: a family of its own, `Call_Chain_Regs`
(`contract::EXACT`, the sites files' `REGS`), its thunk leaving ECX as
the ops do (`emu::leave_ecx`; the emulator only), the check comparing
ECX and EDX too; the decoder takes one only where all three are known at
each `ret`. 336 functions and 15 natives more (209 of them
`Call_Chain_Regs`), none different. And the tool runs `--all` in
processes (2 minutes, not 25), each piece's a new one, its output the
same whatever the order; its listings' form is in its docstring (Intel's
syntax loses 36,000 sites without a word).

Found on the way (2026-12-24): `Tiny_Ax` (`mov ax, [ecx+n]; ret`, 4
sites, since 2026-12-07) read its field from the code at its return
address: `hook::switchable_eax` puts that in ECX. Its self-test ran
`tiny::run`, not the switch's way in, and hog.w3g never minded;
win-losttemple-ai.w3g with `WC3RUN_REPLACE=1` ended in a SIGBUS (a sprite's
pointer) at frame 300. The caller's EAX is now `Call::eax`'s, and these
kinds are checked through a thunk, as the game calls them. So: a stage is
checked on every `../tools/replays/win-*.w3g`, not hog.w3g alone (four at
once, 5 minutes; each needs its map in the game's Maps\Melee: without it
the menu stays, and that looks like a pass, so look for "turns the
same").

The same day: the unwinding funclets `unwind.rs` doesn't know (260 of
277). `native_calls.py` finds them all by the functions' unwind maps
(`FUNCLETS`: the FuncInfo's magic), takes EBP as known at their start, and
the check gives both sides a made-up EBP (`hook::CALL_EBP`). And 55
functions more: an `add esp` taking the pushed words and the locals at
once, or words a method before left (`Leave`); `pop ecx` of a pushed word
(the last tries only: first it's the locals').

SRgn's check (`block_state`) called a made-up word that happened to be an
address in one block a difference (seen once): each word is compared by
itself too now.

Then (2026-12-24): the unchecked sites, 479 to 177 (302 more, none
different; 283 of them in the inventory's list of functions). A site none of the first 128 rounds compared (`PLAIN`) gets 256
more, until 8 inputs are compared (`ENOUGH`), in which the check gives the
code what it stops at and runs the same round again:
- memory made where it reads or writes and nothing is (`make_at`: an index
  of a pointer's size), the same for both sides, compared and unmapped
  after; a page of Game.dll's `.data` it writes is kept and given back;
- a stand-in at a method of Game.dll's reached through a table the function
  itself wrote (`PATCHED`: constructors, `mov [esi], vtable; ... call
  [eax+0x18]`), as at a direct call's;
- answers of every kind (`MIXED_ANSWERS`: 0 in 7 of 16, a list's end), words
  mostly the object or mostly small numbers.
More than 256 calls are fine where the function has more ops than that.
The rounds up to 128 stay as they were: some sites are compared only there.
`native_calls.py --unchecked` puts the listed ones in to try them anew; for
a quick build, put only those into `call_chains_sites.rs` (43 s, their check
75 s). Call_Chain's check in 4 processes by `WC3RUN_CHECK_FROM`/`_TO` (a
quarter of the sites each): 2 minutes, not 5. The 177 left: a null or small
pointer read (~70), writes into the game's memory (~37), loops that don't
end (~60).

Then (2026-12-24): 133 sites more, none different (and six taken out, below).
- Rare instructions (77): `Interlocked*`'s (`lock xadd`, `cmpxchg`,
  `cmpxchg8b`, `add`/`adc`; by the emulator's own `atomic`, so other
  threads' writes aren't lost), `shld`/`shrd`, `bswap`, `mul r8`, `movsw`,
  `shr r16, cl`, `adc [m]`, ah..bh stored, bytes and words into globals
  (`StoreByte` through register 4; compared once the page is the check's
  own), `neg r16`'s carry.
- The methods' real pops where no try balanced (`solve`, 56 with the next
  item): each method's call may pop what the methods at its offset do in
  any of Game.dll's vtables (`vtables`, a set too large rather than too
  small), every combination is decoded, and one is taken only if no other
  decodes. That's not the guess that faulted hog.w3g. On 1200 random sites
  already in place it gave the same decode for 1106 and refused 94 (several
  ways, or none).
- `pops_of`: a callee whose exits are tail jumps to different places pops
  what its own decode ends with; 33 imports' arguments declared.
- A replacement over a hook of ours hides it, and no self-test sees that
  (the function itself is right): with 0x6F5A3EF0 (the main menu shown)
  ours, `-loadfile` of a save stopped at the menu, `load_save`'s hook,
  put in before, being "the original". So `install_once` leaves alone what
  has a hook already (`hook::jumps`, the probes' too), and the tool's
  `HOOKED` reads the probes' addresses (`stages`, `drawers`): five
  functions with one in their body were ours and are the original's again.
- After a slow load the game catches up (2 s of its time in 0.1 s), and
  `TriggerSleepAction`, by the real clock, isn't over by the 3rd second:
  tests/maps/saveload writes its sleeping thread's line once it's over
  (2026-12-25; before, a busy machine gave `asleep [0]`, whatever the
  replacements).

Then (2026-12-24): 88 sites more (87 functions: 0x6F012CF0 was `stpl`'s
already, `all` keeps one), none different.
- ECX as a function with a cookie leaves it, for callers that read it
  (47): checked by `__security_check_cookie`, it's the cookie itself (the
  stored word xor'd back); popped with an SEH frame's cookie, the cookie
  xor'd with the ESP it was pushed at, which is ours too. Compared.
- Flags where two ways meet (`both_flags`): what holds of both kinds
  (`and` on one, `inc` on the other: zero and sign), not nothing.
- `mov [esp+k], esp` into an argument's slot; `imul r16`.
- 0x6F2AF6A0 left the original's: it calls a method over three words made
  by `sub esp, 12` and not written yet: old return addresses there, zeros
  in ours. Nobody should read them, but no check can say so.

Then (2026-12-25): 45 sites more, 12 of them natives, none different.
- `ARGS_ROOM`, a function's last tries: a `sub esp, n` past the first
  instruction with nothing on the stack is a call's arguments' room
  (`sub esp, 8; fstp [esp+4]; fstp [esp]; call T` in a function without
  locals), not the locals. Not one a call leaves and the end drops: those
  are the locals (0x6F525F90: the check saw it).
- `HOOKED` no longer counts a function our hooks only call
  (`hook::call_fast(cpu, X, ...)`): 20 of the JASS VM's and the glyphs'.
- The check's `FAULTED` could stay set after its last input, and the game
  going on after a self-test (never a player's) had every replacement stop
  at its first call: 0x6F4C34D0, the thread's tables, gave 0 and the game
  crashed as it started. `run` looks at it only within the check now.

What's left by what stops it (2026-12-24, 811 of Game.dll's before the
133 above, 551 now): compared
on no input ~175; an import's thunk 149 (left as they are); other hooks'
own code 38; `call pops more than pushed` 40; a register its callers read
not known at its end (the cookie's, mostly) 28; a callee's pops not known
28; a stack address read back 20; `mov [m], esp` 19; a `pop` of a kept
register where words pushed are thought left ~70; flags not known at a
`jcc` or `sbb` (`neg r16`, flags as the caller's) ~20; the frame's cookie
in a kept EBP or an SEH frame ~20; the rest under 10 each.

Then (2026-12-17): a method's words taken by several direct calls
after it: `later_part` adds up what each pops past what was pushed
since (`push 0; push 1; ...; push edi; push 0; call [vt+0xEC]; mov edx,
eax; mov ecx, n; call T (pops 24); push eax; call U (pops 12)`: T and U
take all 8, the getter none, 0x6F025510). Only in a function's last
tries (`LATER_ALL`, after every other has failed): a function the first
call alone decoded stays as it was checked (taking the sum there moved
two checked functions' methods' words, 0x6F152D60, which selftest can't
see). 56 sites more. And switches: a constant index (`xor eax, eax; jmp
switch`, `mov edx, 7; cmp ecx, edx; ja`: `('imm', r, v)` until the next
instruction, carried by a `jmp`; where ways meet the greater of one
register's bounds), `jbe` back to a switch (a loop's next index: its
taken way bounded), and a kept register's `pop` or a scaled `lea`
between the `cmp` and its `ja`: 21 sites more.

Then (2026-12-11): a callee's pops where the inventory has no function:
a tail jump to code after `int3` padding (a lone `ret` the compiler
shared, `jmp 0x6F26D580`) pops what its `ret`s on to the next padding
say, when no jump leaves it; and a switch's bound kept over x87 ops
and byte loads between the `cmp` and its `ja` (`cmp eax, 3; fidiv;
fstp; ja`). 29 sites more.

Then (2026-12-11): a callee's pops past its switches: `jmp [T + r*4]`
whose table goes into the function is a switch, not an exit through a
pointer (`switch_in`, in `pops` and `tail_only`): 14 sites more. Left
of "a callee's pops not known": tail jumps into code Ghidra made no
function of (0x6F4A2EA0's `jmp 0x6F4A2E00`).

Then (2026-12-11): the locals gone right after a cdecl call (`sub esp,
8; mov [esp], a; mov [esp+4], b; call f; add esp, 8`: f's arguments the
locals, read over its return address, which the check notes): the call
takes none, the `add esp` is the locals' end: 23 sites more, 4 of them
JASS natives.

Then (2026-12-11): a method's pops where the original's run showed what
it reaches: `WC3RUN_CALLS=<file>` notes each call through a register or
memory and where it went (`emu::note_call`, the JIT's and the
interpreter's `call r/m`), over hog.w3g and the test maps (jass,
execute, saveload) without replacements: 4516 of Game.dll's call sites
(`tools/native_calls_methods.txt`). Every callee seen at a site popping
the same (a virtual call's overrides alike), the method's call is taken
as a direct one (`take`: stdcall its last pushed, the rest left for a
later call; cdecl an `add esp` after, or all left): 22 sites more, and
4 decoded before as a getter taking the next method's word now leave it
(0x6F061AA0's among them; the same in the game either way, each call
made at its own ESP). Sites no run reached keep the guesses. Then the
replays of `../tools/replays` (win-*.w3g, 8 AI games on other maps, each
to its end, none different): 5913 sites, 13 sites more. Little more to
get so: of the 72 functions still stopping on `call pops more than
pushed`, 6 have a method's call any run reached (code the games don't
run: the editor's, the campaign's, rare dialogs).

Then (2026-12-11): AL..BL written alone with EAX not known (`xor al,
al`, `mov al, [m]`, `setcc al` after the cookie's `xor eax, esp`): EAX
known after, its upper bits not the original's (register 9 in the
decoder's `known`, kept where ways meet if either has it, dropped by a
whole write; a `ret` with it `EaxUndef`): 11 sites more.

Then (2026-12-11): the SEH record after EBP's frame, aligned or not
(`push ebp; mov ebp, esp; [and esp, -8;] push -1; push handler; mov
eax, fs:[0]; push eax; sub esp, n`: 12 bytes of the locals, as one first
is), and `fnstsw ax` with EAX not known (the cookie's `xor eax, esp` in
it: AX alone known after, register 8 in the decoder's `known`, which
`test ah, c` reads and every loss of EAX drops): 23 sites more. Left: the
SEH4 record (`push -2; push scope; push _except_handler4`, its cookie
`xor [ebp-8], eax`).

Then (2026-12-11): `adc`/`sbb` into a register (`r, r/m`, `r/m, r` of
registers, `r, imm8`: `Alu` 24/25, the carry in from the flags before,
known as a `cmp`'s, an `add`'s or a logic op's; the flags after not
known): 9 sites more.

Then (2026-12-11): `shl`/`shr`/`sar dword [m], c` (`AluMem` of the
shift; a local's or an argument's word through register 4) and `mov al,
[g]` (`SetLow` of the byte): 15 sites more. Left as they are: `lock
xadd`/`cmpxchg` (the game's threads share them; ours isn't atomic).

Then (2026-12-11): the globals' small round in three ways in turn: all
of them, those at even words, those at odd ones (an array's base a
pointer and its count beside it small: `[g] + [g+4]*4`, a push onto a
global array): 14 sites more. Left unchecked (470, by the first fault
most of a site's inputs had, logged for the while): a read at a small
address 210 (mostly a pointer a stand-in was to make: a constructor
zeroing a field then writing through it after a call that fills it in
the game, 0x6F36D9F0), a read elsewhere 81, a write at a small address
56, elsewhere 31, into the game's data through a register (`mov edi,
offset table`) 15, no fault logged (a loop, `CALLS_MOST`) 67.

Then (2026-12-11): a site whose first run is left out too (a loop on
till a call answers 0, `while ((x = next()) != 0)`, past `CALLS_MOST`,
`fault(7)`) still has the first 8 calls a 0 is compared after answer 0
in turn: 40 sites more.

Then (2026-12-11): small numbers where an index comes from: in the
last of each 4 mixed rounds the stand-ins answer them (`SMALL_ANSWERS`,
each call its own: `call f; mov edx, [t + eax*4]`; not in the globals'
round, `t` may be a global), and EAX is one in the round ECX and EDX
are (`lea eax, [eax + ecx*2]`): 236 sites more (most unchecked sites
stopped on a read where nothing is, `fault(1)`, an index of a pointer's
size). Native_Calls compares fewer inputs (27745 to 25293: the small
answers' rounds fault more), every site still on some.

Then (2026-12-11): the x87's stores into a global (`fstp [g]`, a
double's two words) among the globals the check sets and compares (they
were a write outside the object, `fault(2)`), and in one of each 4 mixed
rounds the globals small numbers (`mov eax, [g]; mov eax, [t +
eax*4]`), not the /GS cookie (`COOKIE`: a small one's zero bytes ended a
string read past a buffer a stand-in never wrote, 0x6F7E2B50, at the
cookie's word the original's frame has and ours's not): 51 sites more.

Then (2026-12-11): the unchecked sites listed anew, from none (the
list only grew before), and a method called through a pointer of 0 or
a small number (a vtable's word of a mixed round, a stand-in's answer)
sent to the methods' stand-in as one in the object is: the emulator's
trap takes jumps into the first 64 KB too (nothing is mapped there).
The stand-in now notes the method's own address (`emu::trapped`, where
the trap's jump went), not its stub's: two methods of different words
called differ. Most unchecked sites stopped so (248 of 840, `fault(6)`)
were left out for other faults too: 33 sites more.

Then (2026-12-11): a virtual call's fewest words (`FEWEST`) and what it
took (`TOOK`) kept by the call's address, a call compared only with its
other calls in the function, never with itself in another try. A
method that took a word in one try (`push eax; call [vt+0x368]; push
eax; call [vt+0x2FC]`, 0x6F037580: the getter takes none) made the next
method leave its own word when fewest was tried: 0x6F037580 decodes
(0x2FC 2 words, 0x300 3, 0x304 1); 9 decodes that stood only on it
(0x6F153A00's vtable+0x130 given another call's word) gone, and one
native (0x6F3D2090, the same so): 20 sites more, one native less.

Tried and dropped (2026-12-11): `Leave` over several methods in a row
(two getters before a call popping 12, 0x6F044670), a method keeping
only its last words and leaving the first (`push eax; push ecx; call
[vt+0x3CC]; push eax; call f; add esp, 8`, 0x6F3D2090), and a later `add
esp` showing it: 59 functions more, and hog.w3g faulted at its first
turn. Which methods leave the words is a guess (any of them balances the
stack, and selftest's stand-ins pop what ours says): it needs the
methods' real pops.

Then (2026-12-11): a method's words left when a later call shows it
(`Leave`): a direct call popping more than pushed since (its pops known)
after a method's call that took as many: that call leaves them, decoded
again (`push 1; push a; call [vt+0xA0]; push eax; call [vt+0xEC]; call
f(pops 4); push eax; call g(pops 12)`: both methods none). And a decode
where the same virtual call of the same object (vtable offset, ECX's
register) takes its words once and is given fewer elsewhere in the
function is not taken (`TOOK` over `FEWEST`; 0x6F061AA0, decoded wrong
so, faulted hog.w3g): 86 sites more, one native less.

Then (2026-12-11): two kept registers' pushes decided the other way at
once (of a function's first 6), the single ones all failing: 7 sites
more. A method call's words (its own or left for a later call) are not
decided so: a method taking words that a later call takes decodes as
well, and selftest can't tell (it doesn't see what the callee pops):
0x6F061AA0's vtable+0xEC leaves its word for +0x300, decoded as taking
it, hog.w3g faulted.

Then (2026-12-11): a kept register's push decided at each place, not
for the whole function: once every try fails, `site()` tries each push
of EBX/EBP/ESI/EDI not yet written (`CHOICES`, the first 8) the other
way than the try says (`FLIP`: kept / an argument), one at a time. A
function may keep ESI on one way (`push esi; call f; mov esi, eax`) and
pass EBX to a method on another (`push ebx; push ebp; push ecx; call
[m]`): 47 sites more.

Then: more 16-bit forms (`op word [m], r16` as `AluMemWR`, `op r16,
r16`, `op ax, imm16`, `neg`/`not r16`, `movzx r16, r/m8`, `mov ax, [g]`)
and EBP's frame without the alignment (`push ebp; mov ebp, esp; sub esp,
n`: `AlignFrame(4, n)`, `[ebp-d]` a local): 40 sites more. Array_Current's
check now keeps its random words away from its own pages (one landed in
them and was moved a page when compared).

Then: `op word [m], c` (`AluMemW`) and `op byte [m], r8` (`AluMemBR`;
not a global's): 49 sites more. Left of "call pops more than pushed"
(~210): mostly two methods in a row before a direct call that takes a
word one of them left, and either one leaving it balances the stack (the
check can't tell them apart: the stand-ins pop what ours says).

Then (2026-12-10): locals up to a page (`sub esp, n` under 0x1000, was
0x800: the check's stack is 0x10000, more is `__alloca_probe`'s), `mov
byte [esp+k], c` of an argument's byte, and `call [esp+k]` (a function's
pointer in a local or an argument: its address in register 4, then
`CallMem(4, 0)`, a method's call): 71 sites more.

More of the decoder's unknown instructions (2026-12-10; a scratch
count of where `site()` stops, the farthest of its tries: 430 functions
on an instruction it doesn't know, most `pop` behind a callee's pops not
known, then `mov [esp+k], esp` 86, writes of AH..BH 60, `movsx r, m16`
42, byte shifts 42, `div`/`idiv` of memory 25): `movsx r, word [m]`
(`FieldW` and its sign), `mov ah..bh, r8/m8/imm8` (`SetHigh`), `shl`/
`shr`/`sar r8` (`AluB`; a byte's `sar` its sign), `div`/`idiv [m]` (the
divisor read into register 4), and `mov [esp+k], esp` (an argument object
built in its pushed place, its address kept in a local for the
unwinding: `Local(4, ..)`, `StoreLocal`; a function that reads that
local back itself is left: a pointer into stack its later calls reuse,
to the check their leavings). A `sub esp, n` mid-way is `Room` words
now, not pushes of 0: the original has the stack's leavings there (an
object its constructor builds: `sub esp, 16; mov ecx, esp; call ctor`),
so the check notes a call's words only up to the first room word no op
stored since (`room_written`).

Byte ops and rotates: done 2026-12-10 (`rol`/`ror`, `movzx`/`movsx`
of AH..BH and of words, `movsx r, m8`, `test r/m8, r8`, `sbb r8, r8`,
`op [g], r`: 300 sites more). With them, `__alloca_probe`'s leavings
(`Probe`: the caller's ECX and the probe's return address in the
locals' top two words, as its `push ecx` and call leave them): a
function read the first as a local a callee writes (0x6F5C25C0, its
stand-in writing none). FourCC_ToTextTrim's check drew a text whose
word, with the page's own bytes around it, looked like a pointer into
the copies once the pages moved: its words are now checked with those
bytes.

A call or a tail jump to a function whose exits are all tail jumps
through pointers (`tail_only`: `jmp r`, `jmp [m]`, or `jmp`s to such
functions; ESP at them as it came, so what it pops is its target's):
done 2026-12-10. A call is a method's (all the pushes, as a virtual
thunk's); a tail jump is `Tail(T, TAIL_ONLY)`, exit `any` (a site whose
exits are all such goes on to T with ESP as it came, as `jmp r`; in the
check T's stand-in pops as the site's other exits). 115 sites more.
That stage's saveload: Wine didn't get past its save twice (its files
empty, a fault of the reference); ours and the original the same but
for the random lines, which differ from run to run.

Where to go on (2026-12-09):

1. **The pushed words in the guest's stack**: done 2026-12-09 (`Push`
   writes at the original's place, calls made in place: 153 sites
   more). Then `[esp+k]` at any byte (2026-12-09, 70 sites more: an
   argument's byte, a word's 2 bytes under the return address, `lea`
   of the return address's place, an argument past the 16th word): the
   place itself, a local past the locals (the locals' start + offset is
   the original's ESP + d), its words the check's inputs (`REACH`). A
   kept register's word read with `[esp+k]`: none in 1.26a.
2. **The unchecked sites** (753; 2026-12-09: a method anywhere in the
   object, not only at its word, is the stand-in's, 132 sites more; a
   site none compares with the object at 0x90909090 tried again with
   one at 0x50505050, its words positive: Storm's `TSList` takes a
   negative link for its list's end, `not` of it the owner, 293 more). Why each input's left out
   (`fault(n)`, `native_calls=debug` logs `no input compared (why:
   [..])`, counted per site; the most per site, 2026-12-08, before the
   small-number rounds): 3 a loop past `STEPS` 508, 2 a write outside
   the object and stack 464, 1 a read where nothing is 445, 6 a method
   not the object's 436, 7 past `CALLS_MOST` 219. Tried and dropped:
   `CALLS_MOST` 4096 (7 down to 72 sites, but 0x6f7291d0's nested loop
   writes the methods' answers into the object, which is the methods'
   NOP slide: an `enter` among their bytes ran the stack into the
   host's guard, SIGBUS at 0xcec80000; the answers' bytes would have to
   be safe opcodes first); rounds of mostly small object words (1181
   unchecked, not fewer). 512 rounds reached ~120 sites more than 128
   in 3x the time.
3. Smaller: a method's call over the locals.

Recursion: done 2026-12-09, 58 sites. The check runs the original from
a copy (`hook::moved_whole_calling`: its own first bytes, kept by the
switch that overwrote them, `OVERWRITTEN`) whose calls of its start go
to a stand-in (slot `SELF_SLOT`), as ours's do in the check
(`SELF_TO`); in the game ours's call of its start is the site again.

A function whose exits are all tail jumps through pointers (`jmp r`
of a vtable's, `jmp [g]`): done 2026-12-09, 223 sites. Its pop is
`TAIL_ONLY` (0xFFFF): its thunk pops none, and its stand-in ends with
a real tail jump (`emu::tail`: the emulator's thunk goes on to the
target with the ops' registers, ESP as it came, so the target pops
what it pops). The emulator only (not compat32); the check's runs
call the target and return, as before.

Tried and dropped (2026-12-09): `mov [esp+k], esp` as an op (the
place ESP is, into a local: 56 sites decoded). Every one is a vector
passed by value (`sub esp, 16; mov ecx, esp; mov [esp+k], esp; call
ctor; call f`): the words `sub esp` makes are the ctor's to write, and
in the check the ctor is a stand-in writing none, so what f is given is
what earlier calls left there (the original's return addresses, ours's
not): three sites differed, the rest the same by chance. It needs the
check to run such a ctor (or compare those words as not known).
`seen_words` notes only the words the function writes (the rest are
what earlier calls left).

Tried and reverted: a `later_takes` skipping movs and pushes made the
replay call address 0 (site 0x6F061AA0: a method given a word the next
virtual call takes); vtables over the whole DLL agree on 109 offsets
of 293, no use for methods' pops.

The long `jcc` (`0F 8x`) was read wrong until 2026-12-07 (its condition
taken from the opcode's 0x0F): every site with one was left out, none
went wrong.

How a stage is checked (all of these, then commit and push): build;
`selftest.sh` (`WC3RUN_SELFTEST=1 WC3RUN_REPLACE=1` on
`tests/maps/execute`'s map: "the same as the original on N inputs", no
panic, no SIGSEGV; every family's, not only the new one's: grep the
log for "differs" and "isn't kept", as a new family's mappings move the
other checks' pages and a random value or a hash can land on one); the HillsOfGlory replay with `WC3RUN_DESYNC=1
WC3RUN_REPLACE=1` (698 turns the same); `WC3RUN_REPLACE=1
tests/maps/jass.sh`, `execute.sh`, `saveload.sh` (the same); then
`WC3RUN_SELFTEST_LOG=<the self-test's log> wc3-run inventory <game.dll>
<listing.tsv>` again (and Storm.dll's) and
`inventory/` committed. A script running these must not `pkill -f` a
pattern its own parent shell's command line holds (it kills itself). A
crash in the game with a new family: bisect its sites (a temporary
range variable over the sites' list) and read the culprit's listing.

The live check (2026-12-25; `WC3RUN_LIVE`, under "Shadow checks"): 84 of
the 181 sites no self-test compares on any input, compared on the game's
own calls, over 6 whole replays and 51 test maps, a save and its load,
none different; they're in `tools/native_calls_live.txt`, which the
generator takes out of the unchecked. 95 more were never called there,
and 0x6F2AF6A0 (a word left on the stack differs) and 0x6F38DBE0 (never
compared whole) stay the original's. The same runs compared 7,403 functions
already in: no difference that wasn't the check's own.

Then (2026-12-25): 114 functions more, a native among them, none different.
- Rare instructions (54): ah..bh stored, compared and or'd (operand kind
  9), `mov r16, c`, `shl`/`shr r16, c`, `setcc [m]`, `mov [g], al`, `mul
  [m]`, `shl [m], cl`, `push esp`, `adc`/`sbb` of globals and locals,
  `[esp + r*s - 1]`; `sbb r, r` leaves its carry (`sbb ecx, ecx; sbb ecx,
  -1`: strcmp's end); a cookie xor'd with EBP; frames aligned to 32 and
  64; a method called right over the locals (the last tries: the `add esp`
  after it says it popped none).
- The self-test's wide rounds (`WIDE`; 640 more, only for a site compared
  on none): 34 of the unchecked left out now, not 97.
  Each register, argument, local and nearly every word of the object is a
  small number, -1 or the object by itself, and the stand-ins write as
  callees do (`fill_out`: a word at a pointer to a local they're given, the
  zeros of an object). The choice must not be linear (xorshift alone gave
  ECX and EDX kinds that always differed the same way), and `fill_out`
  looks only at the words every call of the function is given (`least`:
  what's past them is the frame's, ours not the original's; it made one
  false difference and 8 false comparisons).
- Quick while working: `--only=<file>` decodes just the functions listed
  (seconds to 2 minutes, not 4), only those in `call_chains_sites.rs` (a
  build of 50 s), `WC3RUN_SELFTEST=Call_Chain` in 4 processes (20 s). Then
  everything once (the whole self-test 11 minutes beside the replays, 4
  in 4 processes).

Left of the unchecked: three recursions whose copy can't be made
(0x6F60B930, 0x6F7D5CD0, 0x6F7E0880), a decoder fed by a table
(0x6F6563A0), the rest long functions reading many tables.

Then (2026-12-25): 51 functions more, none different, and the methods'
pops looked at by their objects' vtables, which found old ones wrong.
- `a_class`: the methods called of one object (its register written once
  in the function: `one_object`) must all be of one vtable, each popping
  what that vtable's does; the function's own object's of a vtable it's
  in. The self-test can't see it: its stand-ins pop what ours says. Of
  the 60,000 in place, 22 had a method popping what no vtable's does (a
  getter given its own argument and the next one's: `call [vt+0x12C]`
  taking both words of X's and Y's, the second's address a word off,
  0x6F153A00): 13 decode right now, 9 are the original's again until
  something says which way. `solve` keeps the rule too, and so finds one
  way where it had several.
- `virtual`: a virtual call is one seen whole (`mov v, [obj]; mov f,
  [v+o]; mov ecx, obj; call f`): a structure's pointer to a function
  (FreeType's tables) has no vtable's pops. A table's run goes on over
  functions the inventory hasn't (their pops not known).
- An `add esp` two ways come to isn't taken with the call before it
  (`JUMPED`); a tail call whose callee's pops aren't known pops as the
  function's other exits; `mov [esp+k], esp` is refused only where that
  very word is read back (`read_back`); `mov edi, edi` writes nothing.
- A switch's bound kept into its cases, or on a local's or argument's
  word; EAX with the cookie left in it computed where callers read it.
- A build in a copied target folder may keep the other tree's library (its
  sources older than the copy): `touch src/lib.rs`, or the control run is
  the same program.

### Storm.dll: its ordinals named

Storm.dll exports by ordinal only (459). `symbols/storm.dll-1.26a.toml`
names each, with where the name is from (`source`): `checked` the code or
a test settles it (a string such as `SMemAlloc()`, the signature, the
instructions, a replacement's self-test), `lists` the community's lists
say it (BWAPI's `storm.h` comments, devilution's `storm.def`) and
nothing here says otherwise, `devilution` only devilution's guess (a
commented line there), `ours` named here from the code, `export` no name
anywhere; `imported` marks Game.dll's 112. Of those: 27 checked, 5 ours,
36 lists, 44 devilution's guesses (each read: its module and signature
fit). Two ordinals at one address are one function (#569 and #571
`SStrChr`, #570/#572 `SStrChrR`, #588/#596 `SStrStr`, #589/#597
`SStrStrI`). The lists are wrong for 1.26a's Storm in places: #578 is
`SStrPrintf` (it passes its variable arguments' address, `lea eax,
[esp+18h]`; our replacement's self-test agrees) and #581 `SStrVPrintf`
(it passes the `va_list`, `mov eax, [esp+14h]`), both lists the other
way; devilution's `SStrStr`/`SStrStrI` at #584-#587 are #588/#589:
#584 is `SRegDeleteKey` (Software\\Blizzard Entertainment\\<key> deleted
in HKCU and HKLM), #585, #586 the logs' folder set and read, #595 a CRC-32
(`SCrc32`). `wc3-run symbols <storm.dll>` writes its .json, .idc,
.ghidra.txt. Game.dll's inventory names Storm's imports in `blocks` by
them: what stood most between Game.dll's functions and a closed tree was
`SStrToFloat` (3149), `SFileCloseArchive` (2194), `SStrToInt` (1840),
`SStrTokenize` (1805), `SStrPack` (1159), all five since replaced: the
imports replaced aren't what blocks (counted as the runtime), which
moved 38 functions from `open` to `runtime-tree` (the rest have other
blockers, the first four of which `blocks` shows); then
`SFileOpenFileAsArchive` (2682) and `SFileLoadFile` (1058), replaced too;
then `SLogVWrite` (459) and `SStrChrR` (333), which moved 99 more;
`SFileUnloadFile` (225) and `SStrChr` (174), 24 more;
`SFileGetArchiveName` (174) and `SStrToInt64` (151), 13 more;
`SFileLoadFileEx` (152) and `SFileFileExists` (109), 3 more (the rest
blocked by others too); `SFileCloseFile` (105) and `SErrGetErrorStr`
(104), 10 more; `SErrGetLastError` (105) and `SBigDel` (97), 10 more;
`SFileOpenFile` (172) and `SBigNew` (103), 4 more (the rest blocked by
`SFileReadFile` too); `SFileReadFile` (181) and `SFileFileExistsEx`
(36), 3 more (the rest blocked by `SFileOpenArchive` too); `Storm406`
(37) and `SFileGetFileSize` (31), 5 more; `SRegLoadValue` (29) and
`SStrLower` (28), 8 more; `SLogCreate` (23) and `SLogClose` (21), 13
more; `SLogFlush` (19) and `SLog543` (19), 10 more; `SRegLoadString`
(20) and `SErrIsDisplayingError` (19), 4 more; `SFileOpenFileEx` (18)
and `SStrHash64` (16), 2 more (the rest blocked by `SFileOpenArchive`
too); `SRegSaveString` (10) and `SLog587` (10), 2 more (the rest
blocked by others too); `SFileSetFilePointer` (9) and `SStrStr` (8), 6
more; `SBigMul` (8) and `SBigCompare` (8), 5 more; `SBigAdd` (8) and
`SFileGetFileArchive` (7), 5 more; `SRegSaveValue` (6) and
`SRegSaveData` (6), 2 more (the rest blocked by others too); `SBigSub`
(5), 2 more; `SErrDisplayError` (6) replaced in a first stage (its
dumps Storm's own: around the original), whole since 2026-12-23 (its
dumps ours, `game/sdump.rs`);
`SFileOpenPathAsArchive` (6) and `SFileEnableDirectAccess` (6), 3 more
(the rest blocked by others too); `SStrHash` (5) and
`SFileRegisterLoadNotifyProc` (5), 4 more; `SStrVPrintf` (4) and
`SRgnDeleteRegion` (4), 4 more; `SLogGetDirectory` (4) and
`SFileAuthenticateArchive` (4), 2 more (the rest blocked by others too);
`SErrUnregisterHandler` (4) and `SCmdGetString` (4), 3 more (the rest
blocked by others too); `SBigMod` (4) and `SRgnCreateRegion` (3), 4
more (the rest blocked by others too); `SRegLoadData` (3) and
`SRegDeleteKey` (3), 2 more (the rest blocked by others too);
`SMemFindNextHeap` (3) and `SMem496` (3), 2 more (the rest blocked by
others too); `SErrRegisterHandler` (3) and `SCrc32` (3), 2 more (the
rest blocked by others too); `SCmdGetBool` (3) and `SStrStrI` (2), 3
more (the rest blocked by others too); `SRgn537f` and `SRgn534` (2
each), 2 more; `SRegDeleteValue` and `SLogSetDirectory` (2 each), 3
more; `SFileSetLocale` and `SFileSetBasePath` (2 each), 2 more;
`SFileGetLocale` and `SErrSetLogTitleString` (2 each), 4 more (the
rest wait on `SFileOpenArchive` too); `SErrCatchUnhandledExceptions` and
`SCompDecompress` (2 each), none more yet (theirs wait on
`SFileOpenArchive` too); `SStrToUnsigned` (1), `SCmdRegisterArgList`
and `SCmdProcessCommandLine` (2 each), 4 more; `SCompCompress` (2),
1 more; `Storm460`, `Storm568` and `StormGetInstance` (1 each), 3 more;
`Storm471` (1), 1 more; `SErrSetLastError`, `SStrDup`, `Storm151`,
`SBigDiv`, `SBigShl`, 2 more (the rest of theirs wait on others);
`SLogDump`, `SBigIsPrime`; `SMemAlloc`, `SMemFree`, `SMemReAlloc`
(the heap); `SFileOpenArchive` whole (2026-12-22). Storm's that block
most now: (1 each) Shell32's folder dialog and ShellExecuteA.

`inventory/storm.dll/` (1.26a): 1084 functions, 231 KB; 93 pure leaves,
45 leaves, 40 pure trees, 8 trees, 16 runtime trees, 883 open (Storm's
locks, `SetLastError`, `ExitProcess` as much as indirect calls); 47
twins' groups of 124 functions. Replaced: 117 (`SStrHashHT`, `SStrCmp`,
`SStrCmpI`, `SStrCopy`, `SStrLen`, `SStrPrintf`, `SStrToInt`,
`SStrToInt64`, `SStrToFloat`, `SStrPack`, `SStrTokenize`, `SStrChr`,
`SStrChrR`, `SStrLower`, `SStrHash64`, `SStrStr`, `SFileOpenFile`, `SFileOpenFileEx`, `SFileReadFile`, `SFileReadFileEx`,
`SFileCloseFile`, `SFileFileExistsEx`, `SFileGetFileSize`, `SFileSetFilePointer`, `SFileGetFileArchive`, `SFileOpenPathAsArchive`, `SFileEnableDirectAccess`, `SFileRegisterLoadNotifyProc`, `SStrHash`, `SStrVPrintf`, `SRgnDeleteRegion`, `SLogGetDirectory`, `SFileAuthenticateArchive`, `SErrUnregisterHandler`, `SCmdGetString`, `SBigMod`, `SRgnCreateRegion`, `SRegLoadData`, `SRegDeleteKey`, `SMemFindNextHeap`, `SMem496`, `SErrRegisterHandler`, `SCrc32`, `SCmdGetBool`, `SStrStrI`, `SRgn537f`, `SRgn534`, `SRegDeleteValue`, `SLogSetDirectory`, `SFileSetLocale`,
`SFileSetBasePath`, `SFileGetLocale`, `SErrSetLogTitleString`,
`SErrCatchUnhandledExceptions`, `SCompDecompress`, `SStrToUnsigned`,
`SCmdRegisterArgList`, `SCmdProcessCommandLine`, `SCmdRegisterArgument`, `SCmdProcess`, `SCompCompress`,
`Storm460`, `Storm568`, `StormGetInstance`, `Storm471`,
`SErrSetLastError`, `SStrDup`, `Storm151`, `SBigDiv`, `SBigShl`,
`SLogDump`, `SBigIsPrime`, `SMemAlloc`, `SMemFree`, `SMemReAlloc`,
`SFileAuthenticateArchiveEx`, `SFileCloseArchive`,
`SFileLoadFile`, `SFileLoadFileEx`, `SFileUnloadFile`,
`SFileFileExists`, `SFileOpenFileAsArchive`, `SFileGetArchiveName`,
`SLogVWrite`, `SLogWrite`, `SLogCreate`, `SLogClose`, `SLogFlush`, `SLog543`,
`SErrGetErrorStr`, `SErrGetLastError`, `SErrIsDisplayingError`, `SBigNew`,
`SBigDel`, `SBigFromUnsigned`, `SBigFromBinary`, `SBigToBinaryBuffer`, `SBigPowMod`, `SBigMul`, `SBigCompare`, `SBigAdd`, `SBigSub`, `SStrUpper`, `SRegSaveString`, `SRegSaveData`, `SRegSaveValue`, `SLog587`,
`Storm406`, `SRegLoadValue`, `SRegLoadString`, `SFileOpenArchive`, and
`SErrDisplayError` with its dumps), all on by default; 110 self-tests, 2,712,469 inputs (the comparisons' and copy's
only 1152 each; `SStrToInt` 100,000, `SStrToFloat` 100,000 in four
control words: 24 and 53 bits, to nearest, down, to zero; `SStrPack`
100,000 at every alignment, the page and the mask compared;
`SStrTokenize` 412,917 calls, token after token; `SFileCloseArchive`
20,000 archives made up in a page). `SFileCloseArchive` (`game/sfile.rs`,
under `assets`' handler): Storm's steps in Rust, SFileCloseFile's for an
archive in another's file too: references, links in Storm's lists, the
system's lock and `CloseHandle` through Storm's imports, its memory freed
by its SMemFree (Storm's heap), each in Storm's order; checked with
stand-ins noting those calls (the calls and the page the same; a line
number changed in one free is caught at the first case); a null handle
the original's. `SFileCloseFile` (#253) the same steps for a file
(SFileCloseArchive's self-test closing the file made up: 20,000 cases);
a null file (Storm takes its list's own link out) the original's; 877
calls in a HillsOfGlory replay. `SErrGetErrorStr` (#462,
`game/serr.rs`): its locks made at the first use as Storm makes them
(InterlockedIncrement from -1, InitializeCriticalSection), Storm's
facilities (0x510, 0x876, 0x878) registered the first time (HeapAlloc
nodes at the list's end, Storm's instance), the facility (code >> 16 &
0xfff) looked up, the buffer's first byte 0, FormatMessageA from that
module (0x800) or the system (0x1000); no buffer or size, error 0x57;
checked with stand-ins for every system call (20,000 codes, lists made
up, registered or not; a facility's mask changed caught at the 5th);
735 calls in the replay. `SErrGetLastError` (#463, `game/serr.rs`):
Storm's last error (0x1504c008), 1000 values; 735 calls. `SBigDel`
(#606, `game/sbig.rs`): a big number's destructor (+0x160, its 16
temporaries from the last, +8, each by SMemFree with SBig's file and
line -2), then the number deleted (C++'s delete's SMemFree), EAX that
last free's (a null number: EAX as it was); 10,000 numbers made up with
an SMemFree stand-in (the temporaries freed from the first caught); 4
calls in the replay. `SBigNew` (#624): 0x168 bytes by SMemAlloc (SBig's
file, line 0x52b), all 0 (its constructor's), given and in EAX; 1000
cases with an SMemAlloc stand-in (failing too); 4 calls. `SFileOpenFile`
(#267, `game/sfile.rs`): SFileOpenFileEx (0x15019b60) with
SFileLoadFile's flags, its record made as Storm makes it: found as
SFileLoadFile finds (archives, disk); an archive's file: its key, its
sectors, their table when packed or encrypted (line 0x122e), Storm's
node (TSList_NewFile, by its address), the name (SStrCopy), its buffer
(0x1000, line 0x1239), the CRC check (+0x14c) when (attributes) has
one, the archive's references one more, 1; on disk: `CreateFileA`, the
node, the path (SStrDup, line 0x11f4), the handle, 2; Storm's callback;
SFileLoadFile's self-test (4000 cases), the record's fields, name and
path compared and the file read through it whole (SFileReadFileEx), the
archives' references after closing it (the CRC check set always,
caught); 1394 calls in the replay. `SFileReadFile` (#269): SFileReadFileEx's
with no callback (`mpq::read_ex`), which now also reads what isn't an
archive's file as Storm does (`sfile::read_plain`): `read` 0, no buffer
error 0x57, nothing asked for (size 0) the OVERLAPPED's event set and 1,
a file on disk not overlapped by `ReadFile` and the I/O error mode (not
all read, 0x26), under Storm's lock; not shadowed (a place on disk
moves); a null file (Storm reads its +0x110 and faults) and one on disk
overlapped the original's. Its self-test: each file of SFileLoadFile's
opened twice by Storm's SFileOpenFile, read in the same pieces (none, a
few bytes, past the end, no buffer) by Storm's own SFileReadFileEx and
ours: what's returned, the bytes, how many, the error, the record's
places (0x26 left out, caught; reads of one in one unit are still the
original's inside `read_at`; past an archive file's end ours: what's
there read, ReadSectors stopping at the end, the place, buffer and
`*read` moved by it, Storm's error 0x26 and 0, the check's end not
looked at; the place moved by what was asked, caught); 788 calls in the replay, one read left to Storm (a CRC not
(attributes)'). `SFileFileExistsEx` (#289): SFileFileExists' search with
its archive and flags (flags & 4: a packed or encrypted one not found,
0x3ee; a null name read, a fault; the crypt table made first when it
isn't); SFileLoadFileEx's self-test cases (4000); 2 calls in the replay.
`SFileGetFileSize` (#265): the high word 0 (when given), under Storm's
lock a file on disk's handle (`GetFileSize` through Storm's import, the
high word its) or an archive's file's block's size (high 0); a null file
(Storm reads it) the original's; the self-test SFileReadFile's files
opened by Storm's SFileOpenFile, the high word's pointer given and not
(4000 cases, the high word not cleared caught); 230 calls in the replay.
`Storm406` (#406, `game/smem.rs`): SMem's bytes given out (0x1505535c:
SMemAlloc adds a block's size, SMemFree takes it) into each of its three
pointers given, and returned; not shadowed (other threads move it); 1000
values, each pointer given or not (the third not written, caught); 1450
calls in the replay. `SStrLower` (#579, `game/storm.rs`): the C
library's `_strlwr` in place (the C locale's, as `win/msvcr80.rs`' is:
A-Z alone), the string returned; a null one the original's; 100,000
strings at every alignment, the page compared (0xc0-0xde lowered too,
caught); none in the replay. `SRegLoadValue` (#423, `game/sreg.rs`):
no key, name or value* (an empty one), error 0x57 and 0; the path
(`Software\Blizzard Entertainment\` or for flag 2
`Software\Battle.net\`, flag 0x10 none, then the key: 0x103 at most),
type 4, size 0, HKCU's key (unless flag 4) opened, the size 0x100, the
value queried, closed, then on any failure HKLM's (unless flag 1); none:
the system's last error that one's (0x3f3 when neither tried) and 0; a
string (1) by the C library's strtoul (base 0), a DWORD (4) as it is,
into value*, another type untouched, 1; ADVAPI32's calls and strtoul
through Storm's imports; a null key or name (Storm reads it) the
original's. Its self-test: values put in the registry (HKCU and HKLM,
both prefixes: DWORDs, strings, binary, one too long for 0x100 bytes,
in one root or both), keys missing, empty, cased otherwise, by a full
path, too long, flags each and together, value* given or not (4000
cases: what's returned, value*, Storm's error and the system's; HKLM
not tried after HKCU's too long, flag 1 not heeded, caught); 74 calls in
the replay. `SLogCreate` (#542, `game/slog.rs`): no log* or an empty
name, error 0x57 and 0 (log* 0 first); flag 2 no name and flag 1 off
(Storm's `and ecx, -2`), flag 1 the file opened now (as SLogVWrite
opens it; failing: 0); the next handle (0x15055174), its record made at
its list's end (VirtualAlloc 0x10124, as 0x15022f00 makes it), the
file's handle, the name (SStrCopy), the flags, the time on, no indent;
1; a null name read first, as Storm does (a fault). `SLogClose` (#541): the
logs' locks not made (0x15055170: SLog_Init's), nothing; its record
found, its buffer written and file closed (when opened), out of its
list and freed (VirtualFree), the lock let go. One self-test for both:
2000 cases each made and closed by Storm's both and one of three
others (ours both, one of each), the last handle the same before each;
names in the logs' folder, absolute with folders to make, empty; flags
1, 2, 4 and others; log* given or not; a buffer held at the close; the
locks not made; a handle of no log: what's returned, log*, the record
(its place, its fields, its name), the errors, the lists after, the
file's bytes (the buffer not written at the close, the time off, the
locks not looked at: caught); 2 and 1 calls in the replay.
`SLogFlush` (#545): its buffer written to its file when opened
(SLog_Flush), the lock let go; `SLog543` (#543): its time before each
line on or off (+0x120); EAX of both 0 for no log, else what letting
the lock go gave. One self-test: two logs made by Storm (opened at
their creation or not, appended to), 500 steps each, each done to one
by Storm's and to the other by ours (a buffer held flushed, the time
set, a handle of no log): what's returned, the records, the buffers,
the files at the end (2000 cases; the buffer not written, the word next
to the time's set: caught); none in the replay. `SRegLoadString`
(#422, `game/sreg.rs`): no key, name, buffer or size (an empty one),
error 0x57 and 0; read as SRegLoadValue reads (its SReg_Load) straight
into the buffer, `size` bytes at most (the buffer not touched first,
unlike SRegLoadValue's); a string ended at the smaller of size - 1 and
its size, a DWORD printed over it by SStrPrintf's `%u`, another type
as it came (not ended); 1. Its self-test SRegLoadValue's (more values:
0, the largest DWORD, a string not ended), sizes 0 to 0x140, the buffer
given or not, its bytes and past them compared (4000 cases; the DWORD
not printed, the string ended at size: caught); 12 calls in the replay.
`SErrIsDisplayingError` (#563, `game/serr.rs`): whether SErrDisplayError
is showing one (0x1504bfd4); 1000 values; 16,259 calls.
`SFileOpenFileEx` (#268, `game/sfile.rs`): SFileOpenFile's
`open_file_ex` with its archive and flags (flags & 4: the system's
handle in `*file`, not a record: on disk the file, 2; in an archive the
archive's file opened again and moved to the block's place, 1; a null
name a fault; the crypt table made first when it isn't);
SFileOpenFile's self-test with SFileLoadFileEx's archives and flags
(4300, flags & 4's handle's place compared; the archive ignored, the
move dropped: caught); 265 calls in the replay. `SStrHash64` (#580,
`game/storm.rs`): Storm's hash of 64 bits by its table (16 words at
0x15043ef8): the seed 0x7fed7fed7fed7fed when 0, a second
0xeeeeeeeeeeeeeeee, for each character (flags & 1: as it is, else a-z
upper and '/' '\\') the table's words of its halves added, xored with
the seeds' sum, the second ×0x21 + it + the seed + 3; 0 made 1; a null
string the original's; 100,000 strings at every alignment, flags and
seeds of each kind (the '/' kept, caught); 43 calls. `SLogWrite`
(#548, `game/slog.rs`, cdecl): SLogVWrite with the arguments after the
format; SLogVWrite's self-test, Storm's SLogWrite and ours (through a
stand-in, as the game calls it) given the arguments themselves (2800
lines; the arguments read from one word too low, caught); 2 calls in
the replay. `SBigFromUnsigned` (#612, `game/sbig.rs`): a number's
digits (+0 room, +4 how many, +8 them, +0xc the step it grows by,
+0x10 where the lowest is): the lowest reached (0x150035d0: room made
for it, a multiple of the step: 0x40 at 0x40 and past, kept, else the
largest power of two not above it; SMemReAlloc in place (0x10), else
SMemAlloc, the digits copied and the old freed, SBig's file, line -2;
the new digits 0), the value in it, the digits as many as up to it;
EAX where the lowest is, EDX the value. 10,000 numbers made up in a
page with SMemReAlloc (failing, in place, elsewhere), SMemAlloc and
SMemFree stand-ins (SMemReAlloc's flags caught; the step 0x40 not
kept with the copy by the room, together, caught); none in the replay.
`SBigToBinaryBuffer` (#638, `game/sbig.rs`): the number's buffer
(+0x158, an array as the digits but of bytes: the step 0x100 at most,
the buffer's file) emptied and the digits' bytes from the lowest put in
(0x150049a0: the highest digit's high zeros left out), as many as the
size copied out, how many in the last argument if given; EAX that
argument. 10,000 numbers (up to 20 digits) with the SMem stand-ins (all
the bytes kept, the step 0x40: caught); 1 call in the replay.
`SBigFromBinary` (#609, by 0x15004810): the digits as many as up to the
lowest (room made if more, the new ones left as they were), each byte
added in at its place past the lowest, a digit reached for each; EAX
as it falls, not compared. 10,000 numbers and 0-24 bytes with the
stand-ins (the digits' count not set: caught; a digit's first byte
added to what's there is the same, it's always just made 0); 3 calls.
`SStrUpper` (#510, `game/storm.rs`): `_strupr` in place, as
SStrLower; 100,000 strings; 1 call. `SBigPowMod` (#628, `game/sbig.rs`,
by 0x15006910 on the result's temporaries: 16 at +0x14, how many in
use at +0x154): base^exp % mod two bits of exp at a time from the top
(the top digit's high zero pairs left out), each two squared then
multiplied by base, base² or base³ (% mod); 1 for an exp of none; in a
temporary when the result is one of the others. SBig's arithmetic under
it as Storm's, each array read and written when Storm's code does:
multiplying, squaring (each product once, doubled in a 64-bit carry),
Knuth's long division (both shifted for the divisor's top bit, each
digit guessed by the top two over the divisor's top + 1 and made right
by subtracting; one digit apart), shifts, a digit's product, the
difference (a signed 64-bit borrow), comparing, the top bit, the high
zeros left out, the digits copied in (SMemReAlloc, flags 0). 2000
cases (temporaries with digits or none, 0-2 in use; base 0-8 digits, at
times a multiple of mod; exp 0-3; mod 1-6; the result one of them) with
SMem stand-ins giving from a heap of their own, the same each run
(the doubling, the borrow, the carry, the copy's flags, the shifts'
carried bits, the table, the guess made right on an equal remainder,
the zeros left out, the result's digits set first, the zero pairs:
caught, the borrow and the carry by never ending); 1 call.
`SRegSaveString` (#425, `game/sreg.rs`): no key, name (empty ones) or
string, error 0x57 and 0; else written as a string (1) with its 0
(0x1502f7e0: the path as for reading, RegCreateKeyExA in HKCU or with
flag 4 HKLM, RegSetValueExA, with flag 8 RegFlushKey, RegCloseKey; any
failing: closed, again when closing failed, the system's last error,
0). 2000 cases written into the test's keys from nothing each time
(keys, names, strings, flags; the size without the 0, flag 4 not
heeded: caught; flushing can't fail in ours, so it isn't seen);
`win/advapi32.rs` has RegFlushKey now. None in the replay. `SLog587`
(#587, `game/slog.rs`): the logs' locks made (0x15055170); 1000 values;
none in the replay. `SFileSetFilePointer` (#271, `game/sfile.rs`): a
high word given and not 0, error 0x57 and -1; a file on disk, the
system's SetFilePointer of its handle (no high word); one in an
archive, its place (+0x120) the distance as it is (method 0, even
negative), from where it is (1) or its block's size (2), there one
before the start 0, another method none; +0x13c and +0x140 0, the place
returned. Files opened by Storm's, read a little, then moved by every
method (before the start, past the end, high words) and read again
(not past an archive's file's end: Storm's read seeks the archive
there, its fatal error 131; no CRC made wrong either, the same error):
4000 cases (method 0 clamped like the others, the buffer not
forgotten, the high word passed on: caught); 397 calls in the replay.
`SStrStr` (#588, #596, `game/storm.rs`; fastcall): the first place
where the other string starts (strncmp of its length at each place
before the end: an empty one at the first, none in an empty string);
a null one Storm's (error 0x57). 100,000 strings at every alignment,
what's looked for taken out of them, changed a little, made up, empty
(one more place, one less: caught); none in the replay. `SBigMul`
(#622, `game/sbig.rs`): SBig_Mul (as SBigPowMod's) with `d`'s
temporaries. `SBigCompare` (#603): a jump to SBig_Compare, replaced
there (as SBigPowMod's compare; Storm's own callers get it too; a
function that leaves by a jump isn't a replacement's, by its contract),
and the inventory follows such a jump to say the ordinal is replaced.
Both on SBigPowMod's region, heap and SMem stand-ins, 20,000 cases each:
SBigMul's `d`, `a`, `b` 0-8 digits (`d` sometimes one of them, `a`
sometimes `b`), SBigCompare's 0-6 (often the same digits at another
lowest or with high 0 digits, one digit off, the same number); the
wrong temporaries (a crash), the last carry lost, the lowest differing
digit deciding, `b`'s higher digits not seen: caught. None in the
replay. `SBigAdd` (#601): SBig_Add (0x15003880, `d` in ESI): digit by
digit with the carry while either has one or a carry is left, `d`'s
reached for each, its digits then as many as were made (fewer too);
20,000 cases as SBigMul's, all of a number's digits 0xffffffff at
times (the carry dropped, the last one lost, `d` not made shorter:
caught); none in the replay. `SFileGetFileArchive` (#264,
`game/sfile.rs`): no place, error 0x57 and 0; else 0 there, the file's
archive (+0x114) under Storm's lock, 1; files opened by Storm's, the
place given or not, 4000 cases (the error not set, another field read:
caught); none in the replay. `SRegSaveData` (#424, `game/sreg.rs`):
no key or name (empty ones), error 0x57 and 0; else `size` bytes at
`data` (none given: Storm's empty data, 0x150415ff) through SReg_Save
as binary (3), with flag 0x80 as strings (7). `SRegSaveValue` (#426):
the same checks, the 4 bytes at its argument's place on the stack as a
number (4). SRegSaveString's test made theirs too, 2000 cases each
(SRegSaveData's: the strings' bytes with their 0 or not, fewer, none,
no data and 0-4 bytes of Storm's, flag 0x80; SRegSaveValue's: numbers;
flag 0x80 not heeded, no data not Storm's, the value's size and type
wrong: caught); none in the replay. `SBigSub` (#636, `game/sbig.rs`):
SBig_Sub (0x15004450, `d` in EDI; as SBigPowMod's), 20,000 cases as
SBigAdd's (`b` above `a` too, all of a number's digits 0 or 0xffffffff
at times; the borrow shifted logically, `b`'s higher digits not seen,
`d`'s count not set: caught, in a copy only SBigSub's wrapper calls, as
SBigPowMod's division would hang on them first); none in the replay.
`SErrDisplayError` (#461, `game/serr.rs`): none while Storm
is ending or showing one; the logs flushed, the program's name, the
error's text, a class's name for lines -2 and -3, the line to the
debugger, the message (Storm's texts by the line, the code, a debugger
there and recoverable); unless 0x15057710 the dumps (CrashSummaries.bin's
0x30 bytes, Crash/Error.txt and its dumps, a minidump); the handlers,
else the message box; break (Storm's: an empty `__try` in 1.26a, nothing
done), keep running, or TerminateProcess. The dumps (2026-12-23,
`game/sdump.rs`, Storm's steps one by one, named SErr_* in the symbols):
Errors\ under the program's folder (made, or left out of the path when
it can't be and isn't there), Error.txt or Crash.txt with the time
first: the header (78 '=', the log's title, Exe:, Time: on a 12 hour
clock, User:, Computer:, 78 '-'), the message (its lines ended "\r\n"),
the more text Storm's callback gives (0x1504c00c), then the dumps:
with the exception's context its x86 registers and the code at EIP in
hex; the frames by EBP (Stack Trace (Manual): address, frame, section
and offset by the module's section headers, the module's file); by
dbghelp.dll (LoadLibraryA: the game's folder has none, so "Couldn't
load DBGHELP.DLL, error: 126"; with one, StackWalk's frames, their
symbols and lines, the modules loaded by base, their symbols with
0x800000); the stack in hex (0x400 bytes, ESP marked); Storm's heap's
blocks when it tracks them (0x15055358, through SMem399, ours). The minidump (MiniDumpWriteDump 0x40, the log's title a
user stream) written by a thread of its own as Storm's (its start ours).
Each line through a writer: Storm's (0x15014e60) ours, a line into the
file; another's called as Storm calls it. Without the exception's
context Storm walks from its own frame (frames of Storm's code first,
skipped by a count one more): ours from where SErrDisplayError was
called (its return address, the caller's EBP and ESP), the count one
less, which comes to the same frames as SErrDisplayError keeps the
caller's EBP; the stack's hex dump starts at the caller's ESP (Storm's
at its own, its locals first). Its self-test: the
system's calls (by their import slots) and Storm's steps (at their
addresses), window and debugger stand-ins noting them, 3000 cases (codes, files, lines -6 to
2 and more, descriptions, recoverable; ending, showing, no dumps, an
exception record or none, handlers answering; the files made or not,
the box's answers, NT or not, exited or not): what's returned, the
calls with their strings, the globals (the keep button wrong, always
terminated, a handler's answer always OK, no class name at -3, the
exception's address not in the summary, the window's visibility not
asked, -4's text: caught); then the steps, 2000 cases, each Storm's
and ours with the system's calls and a dbghelp.dll made up of
stand-ins (found or not, one missing, StackWalk's frames, symbols,
lines, modules, the minidump's streams, its thread run at once): the
header, a path under Errors\, Error.txt, the dumps with a context
(every part's flags, Storm's writer and a guest's, busy), the return
addresses of a context's frames, the minidump, whether one can be
made, a debugger, Storm's texts: what's returned, the calls, what's
written, Storm's globals (a hex dump's bytes shifted: caught). The
stack walks without a context start from our frames, not its. None in
the replay. `WC3RUN_SELFTEST=<names>` checks those only.
`SFileOpenPathAsArchive` (#300, `game/sfile.rs`): no place or an empty
path, error 0x57 and 0; under Storm's lock, the crypt table made first
(SFile_InitCryptTable in Rust too: 0x500 words of seed * 125 + 3 mod
0x2aaaab); no archive, 0x57 and 0; else a record of 0x25c bytes with
the other's name and file, the other at +0x150 (one more reference),
the priority, the path at +0x154 (a prefix), one reference, put in the
list before the first of a priority not above its; 1. 400 cases on an
archive opened by Storm's (paths, priorities, none, no place, the crypt
table not made yet), then a file read through the new one and both
closed by Storm's (an equal priority after, the reference not added,
the file not copied, the seed wrong, an empty path taken: caught); 4
calls in the replay. `SFileEnableDirectAccess` (#263): the flags at
0x1504c2f0, 1; 1000 values (1 call). `SStrHash` (#502,
`game/storm.rs`): SStrHash64's of 32 bits, by its own table at
0x15043eb8 and a high half's word less a low half's (not added); 100000
strings at every alignment, flags, seeds (the sum, no default seed, ×32,
'/' kept: caught); 119424 calls in the replay.
`SFileRegisterLoadNotifyProc` (#295): the function and its argument at
0x1504c418/c41c, the first returned; 1000 pairs (the argument not kept:
caught); none in the replay.
`SStrVPrintf` (#581, `game/storm.rs`): SStrPrintf's with the arguments
given (Storm's 0x150340f0 under both). Its self-test checks SStrPrintf
too (which had none of its own): 20000 formats of the game's kinds with
arguments, sizes around the result's length (0, 1, cut, exact,
0x7fffffff), a null destination or format: returned, error, buffer (cut
at max, 1 for max 0, the arguments a word off: caught). The C library
under Storm's is wc3-run's own, so this checks Storm's part (the sizes,
the cut, the errors), not the formatting. None in the replay
(SStrPrintf 27116). `SRgnDeleteRegion` (#525, `game/srgn.rs`): a null
handle, error 0x57; else under the region table's lock (0x15057720) the
handle's record found by its hash, its links out, given to the table's
delete (its vtable's first: to the free list); a handle not there,
Storm's (which reads the null record). Its self-test: 400 runs of up to
40 regions made by Storm's SRgnCreateRegion, some deleted (Storm's, then
ours) in either order, a null handle among them: which are still found
(by Storm's lookup), the hash's records, the table's records and free
ones, the records' links, which deleted records the next ones take (the
delete skipped, no error for null: caught; a lookup taking a bucket's
first: caught by a crash; the unlink before the delete is the delete's
own again here: the table's links are at +0xc and +4). Its jump out
made ours (contract TAILS). 4907 calls in the replay.
`SFileAuthenticateArchive` (#251, `game/sfile.rs`): SFileAuthenticateArchiveEx
(the strong signature, Storm's as it is) first; else no "(signature)",
1 and error 0x4dc; the weak one (Storm's by CryptoAPI and the file
mapped, ours by the file's bytes): stored as it is and over 8 bytes else
2, its first word 0 else 3, the key Storm's resource BLIZZARDKEY (a
PUBLICKEYBLOB), MD5 from the archive's start (+0x130) to its header's
end with the signature's bytes zeros, RSA PKCS #1 v1.5: 0x15043738's
and 1, else 2 and 0x4dc. Before it the emulator had neither CryptoAPI
nor file mappings, so Storm's weak check always failed (at
GetProcAddress) where Windows' checks: `win/crypt.rs` now has the
CryptoAPI Storm asks for (a context, MD5, a PUBLICKEYBLOB imported, a
signature verified; signing NTE_NO_KEY) and `win/resource.rs`
FindResource and the rest and read-only CreateFileMapping /
MapViewOfFile (the view a copy). Checked against Windows' own on the
VM: a 512-bit key's signature, a changed byte of it or of the message
(`crypt::tests::as_windows_verifies`, the vectors Windows gave). None
of the game's 255 maps and archives has a weak signature (163 a strong
one), so the self-test puts a test key's public key in BLIZZARDKEY for
its time and signs archives with it (Storm's must say 1 for each, or
the check fails): weak at 0 and after 0x200 bytes, the signature first
or last, packed, of 8 bytes, of 136, none, and copies of 3 strongly
signed melee maps; each as made, a data byte, the last byte, the
signature, its first word changed, bytes after the archive: result,
what's put (and a null place), error; 116 cases (the signature's bytes
hashed, the first word not checked, the archive's start taken as 0, the
hash to the file's end, a packed one taken: caught). None in the
replay. `SLogGetDirectory` (#586, `game/slog.rs`): the logs' folder
copied out as SStrCopy copies under its lock; 72 cases (the NUL's room
not kept: caught); none in the replay.
`SErrUnregisterHandler` (#470, `game/serr.rs`): under SErr's lock (made
at the first use as Storm makes it) each node of the handlers' list
(0x150495b4) with this handler unlinked and freed (HeapFree, as
`SErr_DeleteHandler` 0x15015d00 does); the system's calls stand-ins
that note them, lists of up to 8 nodes made up, handlers matching none,
one or more: 5000 cases (the match turned, HeapFree skipped, stopping
at the first: caught); none in the replay. `SCmdGetString` (#474,
`game/scmd.rs`): the buffer's first byte 0, no buffer or size error
0x57, else the first argument with this id in Storm's two lists, its
string (when it has one) by SStrCopy, 1; the game's lists and lists
made up, ids in none, one or both: 4000 cases (the first byte not
cleared, the second list not searched, no string taken as not found,
size 0 let through: caught); 4 calls in the replay.
`SBigMod` (#621, `game/sbig.rs`): SBig_Div (ours) with the quotient in
one of `d`'s temporaries, taken and given back; checked as SBigMul's
(20,000 numbers in a region, the SMem stand-ins), the divisor 1-6
digits not 0, the dividend at times a multiple of it (the quotient's
temporary not taken, not given back, quotient and remainder swapped:
caught); none in the replay. `SRgnCreateRegion` (#524,
`game/srgn.rs`): the place 0 first, flags not 0 or no place error 0x57,
else under the table's lock the next handle (SRgnTable_NextHandle in
Rust: the counter up, past 0 marked gone round, once round past handles
in use) and its record by Storm's SRgnTable_New (handle, no rectangles,
bounds FLT_MAX); runs of up to 30 calls from the counter as it is, just
under regions in use, about to go round: the places, error, counter,
each record's fields by Storm's lookup; 400 cases (the place not
cleared, going round not marked, handles in use not passed, the bounds
0: caught); 4405 calls in the replay. The table's records taken and grown
(SRgnTable_TakeRecord, GrowRecords, RecordStep, CopyRecord, its arrays
copied and freed as Storm's) in Rust too: `check_records`, 2000 blocks
made twice (counts, rooms, steps, linked or not, arrays of 0-4) against
Storm's 0x15032070 (the step not stored, an element's last word not
copied: caught).
`SRegLoadData` (#421, `game/sreg.rs`): as SRegLoadValue reads (HKCU,
then HKLM), into the buffer, its size in bytes* (none: a word of
Storm's), its type where Storm keeps it (the name's place on the
stack); checked on SRegLoadValue's values, the buffer and bytes* each
given or not: 4000 cases (bytes* not written, an empty name taken, the
size one short: caught); 2 calls in the replay. `SRegDeleteKey` (#584,
`game/sreg.rs`): an empty key error 0x57; else its path deleted under
HKCU (unless flag 4) and HKLM (unless flag 1), each root opened with no
subkey, RegDeleteKeyA: 1 when either, else the system's error HKCU's
first. The emulator had no RegDeleteKeyA, and its RegOpenKeyExA refused
the roots and keys kept only through those under them, so Storm's
deleted nothing: now RegDeleteKeyA answers as Windows did on the VM
(`advapi32::tests::delete_key_as_windows`: not there 2, keys under it
or none given 5, a leading backslash 161, doubled and last ones
dropped, the parent kept) and such keys open. Keys made in both roots
under both prefixes, one with a key under it, keys cased otherwise,
doubled, last and first backslashes, a full path, too long: 3000 cases,
Storm's must delete some (HKLM tried with flag 1, HKLM's error first,
HKCU's deletion not counted, an empty key taken: caught); none in the
replay. The registry checks now also clear the keys flag 0x10 makes
(no prefix): SRegSave*'s were left behind.
`SMemFindNextHeap` (#482, `game/smem.rs`): SMem not set up, error
0x8510007d (SErrDisplayError when its errors are shown); no id* or the
info's size not 0x128, 0x57; else the info zeroed past its size
(memset), the heap after `prev` (SMem_NextHeap in Rust: from list
`prev & 0xff` on, each under its lock, the first heap in use with
another id met after one with `prev`; its list's lock kept), its id,
name, +0x68, 0x7fffffff, the counts summed over it and the heaps after
it in its list with that id, the lock let go. Only 2 heaps are there
when the self-test runs, so after 1000 cases on them come 3000 on
made-up lists (every list's lock held meanwhile so other threads' SMem
waits, the lists put back after); EnterCriticalSection and
LeaveCriticalSection noted, SErrDisplayError a stand-in (heaps not in
use taken, the heap after any id, one heap summed, the lock kept, no
error shown, the walk from list 0: caught); none in the replay.
`SMem496` (#496): SMem's four flags from the value's bits the mask's
low byte names, EAX as Storm leaves it; 4000 cases (flags 4 and 8
swapped: caught); none in the replay.
`SErrRegisterHandler` (#469, `game/serr.rs`): under SErr's lock (made
at the first use) a node of 12 bytes (HeapAlloc, zeroed) linked first
in the handlers' list as Storm's TSList links, its handler at +8;
checked with SErrUnregisterHandler's stand-ins and lists, 1-3 handlers
put in one after another: 5000 cases (the handler not stored, the lock
kept, the list's head not moved: caught; the old head's link wrong:
caught by a crash); 2 calls in the replay. `SCrc32` (#595,
`game/storm.rs`): CRC-32 by Storm's table (0x15049000) from *crc (none:
0), flag 1 from 0xffffffff, flag 2 the data, flag 4 inverted, into *crc
and returned; data up to 0x2000 bytes, *crc given or not, any flags and
runs carrying the crc in pieces: 20,000 cases, Storm's 1|2|4 zlib's
CRC-32 (the guard) (flag 1 or 4 not taken, *crc not written: caught);
none in the replay. `SCmdGetBool` (#472, `game/scmd.rs`): SCmdGetNum's
(the first argument with the id's +0x3c, the first list first) not 0;
the game's lists and made-up ones: 4000 cases (the second list not
searched, found taken as 1, the last match taken: caught); 6 calls in
the replay. `SStrStrI` (#589, #597, `game/storm.rs`): SStrStr's with
`_strnicmp` (the emulator's, as Storm calls it) at each place; checked
as SStrStr's, what's looked for with cases turned and characters around
the letters: 100,000 cases (case kept, the last place not tried, an
empty one not found: caught); none in the replay. `SRgn537f` (#537,
Storm's SRgnGetBoundingRectf, `game/srgn.rs`): the least left and top,
the most right and bottom over a region's rectangles not flagged
0x10000, through the FPU (signalling NaNs made quiet, NaNs taken as
Storm's compares take them), no room: all 0; regions with rectangles by
Storm's SRgn534 or made up (holes, infinities, NaNs): 3000 cases (no
quieting, a NaN not taken, holes counted, no room kept: caught); 6564
calls in the replay. `SRgn534` (#534, SRgnCombineRectf): modes 2 and 6
a rectangle with room added (6 flagged 0x10000) with the next sequence,
the other modes through three steps, the bounds forgotten. The steps
and the array are ours (2026-12-22): a rectangle's place (the room the
next multiple of the step: the size's highest bit under 9, else 9 kept;
SMemReAlloc in place, else a new block, copied, the old freed), step 1
(`combine1`: the new rectangle against those there before, one the same
flagged 2, one overlapped cut in five pieces of the two through the FPU,
those in the new one cut again further on, those in the old one added
with its parameter, sequence and flags, the old one gone; none
overlapped: added, flags 1 or 3), step 2 (`apply_mode`: and, diff, xor,
the fifth by the flags 1 and 2; flags 0 after), step 3 (`drop_empty`:
rectangles with no room taken out, the last put in their place). A
region deleted keeps its array in the table's free records, so a new
region starts with the old room: the check gives both regions new,
empty arrays. Two regions made alike, the next rectangle combined by
Storm's in one and ours in the other, the bounds and mark made up
before, the array's room and step compared too: 3000 cases (an empty one
added, the sequence kept, the bounds kept, mode 7 taken, step 2's xor,
step 3's look past the one put in, a piece's edge, a piece's flag for
the cut again: caught; not seen: the step from 8 instead of 9, as the
room goes 4 to 8 and never misses 8; a piece's NaNs not made quiet, as
a piece with a NaN is never kept; an old piece's flag 1, as step 2
clears flags); 13128 calls in the replay.
The regions' table is ours too (2026-12-22; Storm's generic
TSExportTableSync code read for it): a record made (0x15033380: the
buckets made at first, 4; the chains' count down 3 and up one for each
record in the bucket, past 13 the buckets doubled, under 0x1fff: the
records moved to a list on Storm's stack, the bucket array made bigger,
SMemReAlloc in place or a new block with the lists made again, each
record put at its bucket's end; the record the first free one, else the
first block's next with +4..+0x10 and +0x18..+0x44 cleared, else a new
block of 0x18 bytes first in the blocks' list with room for 16, 32, 64
... records; first in its bucket, last in the table's list), a record
freed (0x15031e60: out of the table's list, first in the free ones, its
arrays kept), the delete by handle (0x15032ff0). Their rehash's list is
where Storm's stack has it (0x48 under SRgnCreateRegion's ESP, the
frames kept from the calls made meanwhile). Checked on two tables made
new as Storm's static one (its constructor, vtable, lock): runs of up to
300 records made (any handles, alike in their low bits, many in one
bucket) and deleted, by Storm's code in one and ours in the other, after
each the two tables' every word, their buckets', blocks' and records'
as what they point at (a record by its block and place): 60 runs (masks
3 to 0x7ff, up to 3 blocks); mutants caught (13 as 14, a record last in
its bucket, the block size tripled); not seen: a record's +0x44 not
cleared (SMem's new blocks are zero), the old buckets not emptied when
the array moves (they're empty by then).
`SRegDeleteValue` (#428, `game/sreg.rs`): the key's path opened under
HKCU and HKLM (flags 4 and 1 leave one out) with KEY_READ,
RegDeleteValueA, closed, the last error HKCU's failure first. KEY_READ
has no KEY_SET_VALUE, so on Windows it always fails with
ERROR_ACCESS_DENIED and deletes nothing (checked on the VM); the
emulator now keeps each handle's rights and its RegDeleteValueA answers
as Windows (no right 5, missing 2, the name's case aside). Values set
in test keys under both prefixes, keys, names and flags: 3000 cases,
and a handle with KEY_SET_VALUE must delete (opened with it, an empty
name taken, flag 4 or 1 not heeded, HKLM's error first: caught); none
in the replay. `SLogSetDirectory` (#585, `game/slog.rs`): the path
copied in under the folder's lock (0x103 characters at most), shorter
than 0x103 and not ending in a backslash: one put after (the byte
before the folder read for an empty one; a null one SStrCopy's error
0x57, nothing copied); paths around 0x103 (now and then a null one), the
folder and the byte before made up: 2000 cases (0x103 given a
backslash, every one given one, 0x104 copied: caught); 1 call in the
replay. `SFileSetLocale` (#272, `game/sfile.rs`): the argument's low
word the locale (the platform's byte after it kept), EAX's low word it
over the caller's high word; over made-up bytes: 2000 cases (EAX
another, the whole word written: caught); 1 call in the replay.
`SFileSetBasePath` (#270): the program's folder (0x1504c310) under the
files' lock, a backslash put after with SStrPack's NUL at the folder's
last byte; an empty path empties it with no lock; with its backslash
and NUL over 0x104 bytes error 0xa1; paths around 0x104, the folder
made up before: 3000 cases (0x105 allowed, the last NUL not put, every
path taken as ending in a backslash, an empty one not emptying, error
0x57: caught); none in the replay. `SFileGetLocale` (#294): the
locale's word in AX (EAX's high word the caller's); 2000 cases (the
platform's byte read, the high byte lost: caught); none in the replay.
`SErrSetLogTitleString` (#565, `game/serr.rs`): SErr's locks made the
first time, under the first the title copied to 0x1504c010 (0x7f
characters at most); titles around 0x80 and none (SStrCopy's error
0x57) over made-up bytes: 2000 cases (0x80 copied, no NUL, none not
erring, the once-count kept up: caught); 1 call in the replay.
`SErrCatchUnhandledExceptions` (#567): Storm's filter set with
SetUnhandledExceptionFilter, the one before returned; the emulator's
SetUnhandledExceptionFilter now keeps the filter and gives the one
before back (as Windows; Storm's still not called: `win/seh.rs`); 200
cases (another filter: caught); 1 call in the replay.
Storm's filter itself ours since 2026-12-23 (0x15016880, a thunk set
in its place): the exception's name (Storm's table of 22, else ntdll's
FormatMessageA, else "unknown exception"), "0x<code> (<name>) at
<cs>:<address>" as the file, an access violation of two parameters
Storm's text 0xf (where, what, read or written) as the description, the
exception's pointers kept for the dumps unless some are,
SErrDisplayError(0x85100084, file, -5, text, 0, 1); 1000 cases against
Storm's (every code it names, others, ntdll's message or none, the
pointers kept or there, the locks made or not; SErrDisplayError a
stand-in at its address). SErrDisplayError's first step, every log
flushed (0x15023740), and the default window (SMsgGetDefaultWindow,
0x15026410: Storm's word 0x150573a0) ours too.
`SCompDecompress` (#552, `game/scomp.rs`): the way through a sector's
methods in Rust (its checks, the copy when nothing's compressed, the
first byte's flags, 0x34 refused, the work buffer kept between calls
and made bigger or a new one when in use, the output and the work
buffer by turns with the overlap rules, the size); the methods still
Storm's: PKWARE DCL 8, zlib 2, Huffman 1, IMA ADPCM stereo 0x80 and
mono 0x40 (sounds: ADPCM with Huffman), named in symbols. Sectors
compressed by Storm's SCompCompress with each method and runs of two to
four, made-up ones, room around the sizes, in place and overlapping,
the work buffer free, in use, smaller: 3000 cases (what Storm stores
uncompressed only copied: its first byte as flags gives the methods
bad input, whose output then hangs on memory) (the order turned,
the turns flipped (a crash), the overlap's choice, no last copy, no
size, the work buffer kept in use, 0x34 taken, the room per step:
caught); none in the replay (our MPQ reading decompresses in Rust).
`SStrToUnsigned` (#576, `game/storm.rs`): SStrToInt's without the sign
(the digits, wrapping at 32 bits; none 0; a null pointer the
original's): SStrToInt's 100,000 strings, a seventh of them with their
`-` taken out: 100,000 cases (a `-` skipped: caught). `SCmdRegisterArgList`
(#476, `game/scmd.rs`): each 16-byte entry (flags, id, name, the
variable) given to Storm's SCmdRegisterArgument (#477, named: 8 words,
a node in one of the two lists by flags & 0x3000000), the first failing
ending it with 0; no list, error 0x57. The lists put back before each run
(their 12 bytes, the last link's 8, the flag at 0x1504bb00) and compared
node by node after: entries of the flags SCmdRegisterArgument tells
apart, names of 0 to 20 characters (16 and more refused), counts 0 to
all: 3000 cases (going on past a failure: caught).
`SCmdProcessCommandLine` (#479): `SCmdProcess(GetCommandLineA(), 1, a,
b)` (SCmdProcess #475 named: 4 words); on the lists made empty, nothing
shown (`b` 0; an argument's callback isn't run twice): 4 cases.
`SCmdRegisterArgument` (#477): refused (0x57) for a name of 16
characters or more, a size without a variable, a required one after an
optional one, a switch without a name, a flag's variable not of 4 bytes;
else the node (0x40 bytes, SMemAlloc) linked last, its fields as Storm
lays them: 3000 cases of every kind, type, name, variable and size on
empty lists, the nodes compared field by field (none required after an
optional one, a flag's set ignored: caught). `SCmdProcess` (#475) with
all its helpers (the setters, the longest name's lookup, the waiting
switch, a response file, the error's message): on Storm's
SCmdRegisterArgument's 1 to 8 arguments, 3000 lines of switches ('-'
'/', '=' ':', flags run together, '+' '-'), numbers, quoted words,
response files there and not, a callback that refuses, extra and error
functions logging what they get: the result, Storm's error, the lists,
the variables and the log the same (case ignored, the value not passed
on to the same id, a required one let through: caught). Storm's own
faults left out: a message of 256 characters or more runs over its
256-byte buffer onto its stack's cookie, which ends the process (ours
has room, then ends it as Storm's cookie check does:
`game::stack_overrun`, the exception filter cleared and
TerminateProcess with 0xc0000409; words capped at 237 in the test), and a
switch's word with a flag's rest matched again goes past the word's end
by the whole name into its stack's leftovers (ours stops at the end; 2
of the 3000 lines, counted and not compared).
`SCompCompress` (#551, `game/scomp.rs`): SCompDecompress's way back in
Rust (its checks: no buffer or less room than input 0x57, a method not
known 0 with no error; a work buffer of the input's size for two
methods or one overlapping; the methods in Storm's table's order, ADPCM
mono 0x40 (0x1500d8f0), stereo 0x80 (0x1500d980), Huffman 1
(0x1500eb10), zlib 2 (0x1500d790), PKWARE 8 (0x1500d4c0), named in
symbols, by turns into the work buffer and the output's second byte,
the other when it would overlap what it reads, room one less than its
input, a method that doesn't make it smaller dropped from the flags;
the flags' byte first, or what's left copied as it is; the type's place
one cell for all); the methods still Storm's. Data of 0 to 4 KB (text,
runs, noise, a wave), each method, pairs and runs of up to five, methods
not known, room less and more, the output apart, the same as the input,
a byte before or after it, overlapping, the work buffer free, in use,
smaller, types 0 to 2: 3000 cases (a method not helping kept, the turns
flipped, a bigger work buffer: caught).
`Storm460` (#460, `game/serr.rs`): the build number an error's record
takes (0x1504c198) set, the argument left in EAX (as Storm's: the first
copy returning 0 was caught). `Storm568` (#568): SErr's locks made the
first time, a word of SErr's (0x1504c00c) set under the first.
`StormGetInstance` (#302): Storm's module. Each on 1000 words, the
globals they write and SErr's counter compared. `Storm471` (#471):
Errors\CrashSummaries.bin (SErrDisplayError's, by its path maker) read
back into a buffer of `max` 0x30-byte records, one the same past its
first word counting that one up (the first word a count), a short or
failed read ending it, the file deleted after when asked; checked with
CreateFileA, ReadFile, CloseHandle and DeleteFileA standing in (nothing
written in the game's folder; the calls noted), files of 0 to 40 records
of a few kinds, some a bit off, a short tail, a read failing, room 0 to
20, no buffer: 2000 cases (the first word compared too, one record past
the room: caught).
`SErrSetLastError` (#465, `game/serr.rs`): Storm's last error and
SetLastError's; 1000 codes, both errors after compared (Storm's not
written: caught). `SStrDup` (#507, `game/storm.rs`): no string 0x57;
else SMemAlloc of its length and the NUL with the caller's file and
line, the string copied: 2000 strings of 0 to 300 bytes, the copy and
SMem's block header before it compared (its heap: the file and line
choose it; the line one off: caught). `Storm151` (#151, `game/sfile.rs`,
named so here): an archive's references (+0x258) one more (release 0)
or one less under SFile's lock: 1000 cases (the sign turned: caught).
`SBigDiv` (#607, `game/sbig.rs`): SBig_Div's quotient, the remainder in
one of the quotient's temporaries; `SBigShl` (#633): SBig_Shl; check_big's
numbers (SBigMod's for SBigDiv, shifts 0-99 for SBigShl): 20,000 cases
each (the temporary not given back, the shift one off: caught).
`SLogDump` (#544, `game/slog.rs`): the bytes as lines of 8 ("%04x: ",
"%02x " each, the characters, '.' for others, ' ' for 0 and past the
end) after the time's room and indent; SLogVWrite's check given bytes
of any value, 0 to 200, instead of lines: 2800 dumps, the records and
files compared (the characters' gap moved, 0 shown as '.': caught).
`SBigIsPrime` (#619, `game/sbig.rs`): odd and no odd prime to 1021 (the
table at 0x15041ba8) dividing it unless it's that prime; n - 1 = 2^s * b
made whatever came; Miller-Rabin's rounds with 3, 5, 7, 11, 13, 17 while
below n; Fermat's with 2. check_big's on 3000 numbers: primes and
composites known (Carmichael's, strong pseudoprimes to 2-7 and to 2-17,
2^61-1, 2^89-1, a product of two 32-bit primes) and made up (0-4 digits,
most odd), what's returned too (a round more, the Fermat left out:
caught).
`SMemAlloc` (#401), `SMemFree` (#403), `SMemReAlloc` (#405)
(`game/smem.rs`): Storm's heap whole, laid out as Storm's (the heaps'
records and blocks as `smem.rs` describes them: Storm's other SMem code
and the game's `SMemFindNextHeap` read them): a caller's heap by its
key (SStrHash of file and line, cached), made on first use (64 KiB
reserved, committed by 4 KiB) and put before the first of its key; a
block the best fit from its size's list or the next nonempty one, else
from the top (past the reserve a heap of twice it, the old one no
longer carved from); big ones (past 0xfe7b or with SMem's flag 4) with
their bytes VirtualAlloc'd apart; frees to the top or the lists, the
lists made again when 4 or more blocks are beside free ones; emptied
heaps released by the next caller of another; reallocation shrinking
or growing in place (over free blocks and the top), else moved (flag
0x10: none). Only the three exports are replaced: Storm's own callers
of the insides (`SMemHeapAlloc` ...) still run Storm's, on the same
data. One check for the three (500 cases of 20-160 steps by three
callers, two in one list; sizes from 0 to big, frees in any order,
freed twice right after, inside a block, none; reallocations of every
kind; SMem's flags 1, 4, 8, no-in-place, its errors shown or not):
VirtualAlloc and VirtualFree stand-ins giving out one region the same
each run (the checking thread's calls only), SErrDisplayError's noting;
each step's result, Storm's error and the calls, at the end the region
byte for byte, the lists' heads, the emptied marks, the key's cache and
the counts' changes: the same (the best fit's threshold growing by 8,
the lists' joining limit, the count of blocks beside free ones, no
growing in place, always first in the list, the same size kept in
place: each caught). A block freed twice later, or a big one's twice,
breaks Storm's heap as ours (the check found it in Storm's first).
`SFileOpenArchive` (#266, `game/sfile.rs` `open_archive`; `assets.rs`
puts a map's `assets.bni` archive under it): the name a path as Storm
makes it (as it is when it's a file, else as it is from the root, a
drive's or a share's, or in the program's folder), flags & 1 only from
the game's CD (Storm's test of the drive, its volume's flags and free
space folded to 16 bits, called through its imports), CreateFileA, the
record loaded as `SFileOpenFileAsArchive`'s (`load_archive`). Checked
on storm-rs's MPQs, a map, the game's own by their names, junk, short,
empty, a folder, missing, an empty name, no `out`, flags 0-7 and
priorities 0-9 (400): what's returned, the error, `*out`, the record,
its place and tables the same (+0x114's bit, CD only ignored, `*out`
not cleared: caught; the program's folder in place of the name as it
is isn't seen here, the game's current folder being its program's).
SComp's methods (`game/scomp.rs`, `game/implode.rs`): undoing by
storm-rs (PKWARE explode, Huffman, ADPCM) and flate2 (zlib), checked one
by one on what Storm's own packing made (2000: text, runs, noise, waves;
each type and level; room the size and more; the bytes and the size the
same); Storm's method on input ours refuses (bad data). The check found
storm-rs's Huffman type 3 table shifted (Storm's packing of ADPCM data
read back wrong): fixed there, every table now storm.dll's. Packing:
ADPCM as Storm's steps (`adpcm_pack`: its 0x81s bounded by the samples
left over the start, the first samples read past a short input as
Storm reads them), Huffman by storm-rs (no input: the type and the end's
code, as Storm's), PKWARE by Storm's implode in Rust (`implode`: its
state SMemAlloc'd as Storm's and not zeroed, its work buffer and the
places' table one piece read past the data as Storm reads it: the same
bytes from the same memory), zlib by zlib 1.1.4's deflate in Rust
(`game/deflate.rs`: deflate.c's fast and lazy matchers, trees.c's trees
and stored blocks; the header's level bits 1.1.4's; written as far as the
room goes, `*size` kept when it didn't all fit, as Storm's one
deflate(Z_FINISH)). Classic zlib 1.2 makes the same bytes as 1.1.4
(269 of Storm's outputs: Python's zlib 1.2.12), so the port was checked
outside the game too: 1769 inputs (Storm's, and up to 200 KB at every
level: the window slid, blocks by the literal buffer) the same, mutants
caught (TOO_FAR, good_match, the stored block's bound, send_tree's
repeat). Checked one by one (1420: every ADPCM and zlib case whatever it
made, over the whole output area; the others where Storm's packed
smaller) and through SCompCompress's own check (3000); mutants caught
(implode's far-pair limit, its look one byte on, ADPCM's bound on 0x81s,
zlib's level 2, its `*size` on a stream over the room).
`SFileAuthenticateArchiveEx` (`game/sfile.rs` `authenticate_ex`; Storm's
SSig, #648-653, inside it): no key, Blizzard's (0x15043630, 0x100 bytes;
0x15043730, 4); the archive's bytes and n_len + 4 more read through
Storm's imports 0x10000 at a time, the file's pointer put back; the last
n_len + 4 "NGIS" and a signature, the rest SHA-1's; the signature ^ e
mod n (little-endian, our own `pow_mod_bytes`) the digest, 0xbb to the
last byte, 0x0b: result 5 and 1, else 1 and 0. Checked on Blizzard's
maps and storm-rs's archives signed by a key of exponent 1 (as made, a
byte of the data or the signature, "NGIX", short, more after, none; at
0 and 0x200), five keys, a null result (160): the same (no "NGIS" test,
the padding's last byte, the pointer not put back, the exponent
ignored: caught). TSList_NewFile (0x15019890, as SFile calls it:
`new_file`, a file's record first in Storm's list) checked under
SFileOpenFileEx's (300 records: the bytes and the links the same; its
+0x110 and the back link: caught).
`SFileLoadFile` (`game/sfile.rs`): the file found as
SFileOpenFileEx finds it (the archives in priority order, a disabled one
skipped, an archive opened again by the one it shares, a prefix, Storm's
hash of the name through its crypt table, the hash table from the first
hash's place to an empty entry, a deleted one skipped, the locale's
language and platform at once, else the last neutral or partly matching
one), the key of the name after its last `:` and `\` (adjusted by the
place and size when the block says so), the bytes storm-rs's (`mpq`),
the CRC against `(attributes)` when Storm checks, Storm's callback for a
file opened, the buffer by its SMemAlloc with Storm's file and line, the
zeros after it, Storm's errors (0x57, 2, 0x3ee) by SErrSetLastError's
way, the archive's sector cache (+0x11c) forgotten as Storm's
SFileCloseFile does; the file's own handle, its sector table and buffer
(allocated and freed by Storm) not made. Overlapped (the game loads
almost every file so: Storm's thread reads it and sets the event) done
at once, the event set. Files on disk (Storm's direct access, flags 1
and 2; with no archive and none, 1): for each archive considered (none:
once), unless its shared one's +0x114 says not, the name under its
prefix looked for on disk before in it (0x15017b50: for 2 its file's
name in the program's folder, then for 1 the name as it is when it
starts at a root, else in the program's folder, that folder made once
at 0x1504c310 as Storm makes it; `wsprintfA`, `_fullpath`,
`GetFileAttributesA` through its imports: a file, not a folder), then
opened by `CreateFileA`, the callback, `GetFileSize`, the buffer, read
as SFileReadFileEx reads a file on disk (`ReadFile`, its I/O error mode
on failing: its callback asked, Storm's fatal error, tried again; not
all read, error 0x26), closed by `CloseHandle`; the file's record and
its path's copy not made. `SFileLoadFileEx` (#281) the same with its
archive (only it looked in; one not among them, error 2) and flags;
`SFileFileExists` (#288) the same search, 1 an archive's, 2 on disk.
The rest (no crypt table, flags & 4, a file on disk overlapped, an
overlapped read from elsewhere than 0, a block storm-rs doesn't read as
Storm, a CRC not `(attributes)`') by Storm's own steps (0x1501b7e0)
with ours: SFileOpenFileEx, the size under the lock, SMemAlloc of it
and `extra` (line 0xfe8), SFileReadFileEx, the zeros, SMemFree on a
failed read (0xffe), SFileCloseFile (`load_steps`); flags & 4's handle
read as a record is a fault there (Windows maps nothing in the first 64
KB). Not run in the self-test: a CRC wrong with the check on (Storm's
fatal error 0x85100083 may end it), flags & 4 found (the fault), a file
on disk overlapped (Storm's requests' thread reads it: seconds a case,
still Storm's code: `read_at`'s "a file on disk"). Its self-test: 4000
cases on two archives made by storm-rs (every kind of file, locales, a
prefix, a disabled archive, a CRC wrong, overlapped, the callback),
Storm's first (a locale rule changed is caught); a HillsOfGlory replay: 1186 calls, none left to
Storm, 698 turns the same. The same self-test for `SFileLoadFileEx`
(the archive 0, either, one not among them; flags 0, 1-3, 4, 5 and
unused bits) and `SFileFileExists` (4000 each), files on disk among the
names (by full paths, `War3.exe` in the program's folder and under a
folder for 2, a folder, an empty file, a missing one), the archive's
+0x114 changed (a folder taken for a file, or the archive given ignored,
caught); in the replay: 1 call of `SFileLoadFileEx` (the map, from
disk, flags 1), 2233 of `SFileFileExists`, none left to Storm.
`SFileOpenFileAsArchive` (`game/sfile.rs`):
its own code in Rust (0x1501d600, the archive's loading 0x1501cfc0, its
(attributes) 0x1501b970, the blocks spread 0x15018600, the tables'
reading 0x15017770 and decryption 0x15017570), what it calls of Storm's
called as it calls them (SFileOpenFileEx for the file, SFileCloseFile,
SFileReadFileEx for (attributes), SFileCloseArchive, SMemAlloc/SMemFree
with Storm's names and lines) and of the system through Storm's imports
(SetFilePointer and ReadFile on the other's file, the requests' thread
when one is needed), in its order: the header found every 0x200 bytes
from the file's place (0x1000 read at a time), the record put before the
first archive of a priority not above its, Storm's quirks kept (1
returned when the file isn't an archive, the file then left open; flag 1
without requests: closed again, error 0xf). Opened with SFileLoadFile's
flags (direct access): one on disk closed, its path looked for again
(Storm doesn't use it) and the name opened by SFileOpenArchive with the
priority and flags. Its self-test: 600 cases on an archive of
archives made by storm-rs (with and without (attributes), a header after
0x600 bytes, one packed, bytes that aren't one, a file too short, a name
missing; MPQs on disk by full paths; priorities around two archives,
flags 1 and 4, direct access 0-3, the callback):
the archive made compared whole (place, header, tables, blocks, the file
it keeps), the references and errors (a priority compared `>=` is
caught; the priority of one on disk changed, caught). In the game: War3X_low.mpq, War3_low.mpq, a map, L.mpq (5
calls in a HillsOfGlory replay, none left to Storm, 698 turns the
same). `SStrChr` and `SStrChrR` (`game/storm.rs`, fastcall: ECX the
string, DL the character; EDX given back as it came): the first and the
last of it before the end; 100,000 strings each at every alignment,
characters above 0x7f, NUL looked for (0); a null string the original's;
195 and 3266 calls in a HillsOfGlory replay. `SFileUnloadFile`
(`game/sfile.rs`): SFileLoadFile's buffer freed by SMemFree with Storm's
file and line (0x1404), 1; a null one Storm's error 0x57, 0; checked
with SMemFree and SetLastError stand-ins (1000 buffers, a line changed
caught at once); 848 calls in the replay. `SStrToInt64`
(`game/storm.rs`, EDX:EAX): a '-', digits 32 bits at a time (a part of
0x19999999 or more joined to the whole: the whole times 10 to the digits
since, that power on the x87 with 0.5 added and truncated as `_ftol2`
does, 64 bits wrapping); 200,000 strings (SStrToFloat's and runs of up to
60 digits) in four control words; a power one too big caught; 22 calls
in the replay. `SFileGetArchiveName` (`game/sfile.rs`): the buffer
emptied, the archive's name (+8) copied by SStrCopy under Storm's lock,
1; a null buffer error 0x57, 0; a null archive the original's; 20,000
names, sizes and buffers against the lock's and SetLastError's
stand-ins; 11 calls in the replay. `SLogVWrite` (`game/slog.rs`): the log found in its list (handle
& 3) under its lock, its file opened at the first line (the path: the
name with a drive or `\`, else in the logs' folder or the program's; its
folders made, `/` made `\`; created, or appended to), the time before
the line (made once a tick, `wsprintfA`), the indent (at most 0x80),
`vsprintf`, `\r\n`, the debugger given it when Storm does, the buffer
written and flushed at 0xc000; the system's and the C library's calls
through Storm's imports, its string functions by their addresses. Its
self-test: 2800 lines into pairs of logs made by Storm (in the logs'
folder, absolute with folders to make, opened at creation, appended
to), the tick, the time and the debugger stand-ins; the records, what
the debugger got and the files the same (an indent's limit changed is
caught at the 17th line); 2 calls in a HillsOfGlory replay. Storm's functions read for these named in
`symbols/storm.dll-1.26a.toml` (`SFile_*`, `SLog_*`, at its end). `SStrToFloat` isn't
shadowed: its result is on the x87's stack, which the shadow doesn't
undo. A melee replay (HillsOfGlory) calls `SStrTokenize` 41,611 times,
`SStrPack` 12,282, `SStrToInt` 7982, `SStrToFloat` 5925.

### Without Storm.dll: the steps

**Done (2026-12-25): the game, War3.exe's start and World Editor
(`wc3-we`) run with no Storm.dll**: its file isn't read and needn't be in the
folder. `game/sstart.rs` puts a module of ours at its place (`image`,
0x1500_0000):
- its exports at Storm's addresses (459), a jump into ours at each of the 114
  functions replaced, int3 else. Every export those three import is ours;
  another one called stops the game at the int3, the stack's first words
  named;
- what ours read of the file, in `game/storm_image.rs` (made by
  `tools/storm_image.py <Storm.dll>`): the 94 imports they call through, the
  strings and tables of its .rdata by the constants in `src/game`, its .data as
  it starts, the weak signature's key (its one resource looked for). The rest
  of its .rdata is 0xCC. A new constant of Storm's: run the tool again (`cargo
  test storm_image` fails till then);
- its DllMain ours (`attach`): SLog's locks, its objects' constructors, the
  filter of exceptions, "No Minidumps" of the registry.

Ours keep Storm's state at its addresses (0x1504_9000 on): the self-tests
compare it with the original's.

The file is loaded where something needs its code, the log says why
("Storm.dll's file is used: ..."): `WC3RUN_STORM=1`, `WC3RUN_SELFTEST`,
`WC3RUN_SHADOW`, `WC3RUN_ORIGINAL`, a function of its in `WC3RUN_SKIP`, a mod's
DLLs (UjAPI imports what it likes of it), `wc3-run storm`/`storm-diff` (the
reference reader), a Game.dll that isn't 1.26a's (its TimeDateStamp).
`WC3RUN_SELFTEST` checks the image against the file (parts, exports, imports,
the key) and our DllMain against Storm's, word by word.

Differs: Huffman weights of types 9-255 (bad data only) were Storm's memory
at 0x15042140 + type*0x102, of which the image has only what's used.

What follows is how it was got to, by steps; the numbers are of their dates.

The goal was: Storm.dll not loaded at all (its code nowhere; Game.dll's,
War3.exe's and worldedit.exe's imports of it all ours). Counted on
2026-12-20 from the import tables and `ON_BY_DEFAULT`: Game.dll imports
112 of Storm's functions, 94 replaced; War3.exe 51, 40; worldedit.exe
76, 65. Two parts are left, and the second is the bigger:

- **Exports not replaced** (20 on 2026-12-20; none since 2026-12-24:
  `SMem399`, `SMsgSetDefaultWindow` the last).
- **Storm inside replaced functions**: replacements still call Storm's
  code by its address (57 `const` addresses in `game/{sbig,scmd,scomp,
  serr,sfile,slog,smem,sreg,srgn}.rs`, some the same): `SErrDisplayError`
  21 (dumps, dbghelp, the stack, the minidump; ours since 2026-12-23,
  left: the steps' addresses
  where its self-test puts stand-ins), `sfile` 14
  (`SFileOpenArchive`, TSList_NewFile, `SFileAuthenticateArchiveEx`
  ours since 2026-12-22; the requests' thread since 2026-12-24;
  the rest replaced ones called by address; not done: Dda's streams, made
  by ordinals 255-261, 283, 287, 290, which no program of the game's
  imports), `srgn` (the table's
  records, their vtable's two, taking and growing them ours since
  2026-12-23; left: `DELETE` for a handle not in the table, the rest
  only the self-tests' reference), `scomp` (its self-tests' reference), and everywhere `SMemAlloc`/`SMemFree`
  and replaced ones called by address (`SStrCopy`, `SStrPack`,
  `SStrPrintf`: only pointed at ours). And Storm's data: every
  replacement reads and writes Storm's globals (locks, heaps, tables,
  buffers at 0x1504xxxx).

The steps, in this order (the risky ones first); each step as the
replacements so far (a self-test against the original, mutants, the
HillsOfGlory replay, `tests/maps` `jass`, `execute`, `saveload`, `cargo
test`; symbols, Ghidra, inventories, this README), two to four
functions a commit. The hours are guesses from 2026-12-20's pace (a
pair 1-1.5 h, half of it the full runs); 30-45 h in all.

1. **SMem** (6-10 h; the three done 2026-12-22, the layout kept:
   `SMem399` on 2026-12-24): `SMemAlloc`, `SMemFree`, `SMemReAlloc`, `SMem399`,
   then the heap's own functions they call. First find who walks
   Storm's heaps besides these (`SMemFindNextHeap` is ours; the blocks'
   headers read elsewhere?): if anything does, the blocks' layout kept
   exactly (this could double the time).
2. **SFileOpenArchive whole** (6-10 h; done 2026-12-22 with
   SFileAuthenticateArchiveEx and TSList_NewFile; the requests' thread
   2026-12-24): no call to the original; the
   archive's record as Storm's other code reads it (hash and block
   tables, the crypt table at 0x1504c2e4, signatures through
   `SFileAuthenticateArchive`'s Rust). Then `sfile`'s other addresses
   (`NEW_FILE`, `OPEN_FILE_EX`, `READ_FILE_EX`, `REQUESTS_START` …).
3. **Small exports** (done 2026-12-22: `SBigIsPrime`, `SLogDump`, `SStrToUnsigned`, `StormGetInstance`, `SStrDup`,
   `SErrSetLastError`, `SBigDiv`, `SBigShl`, #151, #460, #471, #568
   done).
4. **SCmd** (2-3 h; done 2026-12-22): `SCmdRegisterArgList`, `SCmdProcessCommandLine`,
   `SCmdRegisterArgument`, `SCmdProcess` (and their helpers).
5. **SComp** (done 2026-12-24: every method ours both ways, on bad data
   too: `game/unpack.rs` (explode, zlib 1.1.4's inflate, ADPCM),
   `game/huff.rs`, `game/deflate.rs`, `game/implode.rs`; Storm's called by
   the self-tests only). A bad input's output is what was made till it went
   wrong; zlib leaves `*size` as it was; Huffman reads on past its input; a
   Huffman tree with no room for one more byte faults as Storm's. Differs:
   a zlib distance from before the start gives 0, where Storm copies its
   stack's memory. Huffman types 9-255 (bad input only) read Storm's data
   at 0x15042140 + type*0x102, as Storm does.
6. **SErrDisplayError's dumps** (done 2026-12-23, `game/sdump.rs`):
   `ERROR_TXT`, `DUMPS`, `STACK_WALK`, `MINIDUMP`, dbghelp's loading.
   Only on a crash. Written as Storm's (Error.txt in its format, the
   Errors folder, a minidump when dbghelp.dll is there), not our own
   report instead; wc3-run's crash report stays on the console as it is.
7. **SRgn's insides** (done 2026-12-22): `SRgn_AddRect`,
   `SRgn_CombineStep1-3`, the region table (`FIND`, `NEW`, `DELETE`,
   the vtable's two, the buckets, the blocks) ours.
8. **No Storm.dll** (done 2026-12-25; begun 2026-12-22): addresses of Storm's code no replacement
   needs any more (grep the `const`s above: none left); Storm's data
   section mapped at its addresses with no code (or the state moved
   into Rust); the loader giving the imports ours alone; then everything
   run (self-tests have no original to compare with then: they move to
   a run with Storm.dll, as a reference only). Hidden uses show here:
   pointers into Storm's code kept in its data (callbacks, tables), an
   archive's structures the game reads.
   What of Storm's code still runs, measured: `WC3RUN_STORM_REACHED=<file>`
   (after the replacements are in, Storm's .text watched: its code made
   old, each block of it decoded again written down with the instruction
   before it and [esp]; `cpu::emu::watch`). On the HillsOfGlory replay
   and `tests/maps` (2026-12-22), the replacements' own jumps aside: the
   one read ours left to Storm (War3XMainGlueScreen.wav, its CRC not
   (attributes)'s) and all it ran (ReadSectors, SComp's unpacking, zlib's
   inflate, SCrc32, the requests' thread's reading) — ours since (above);
   `SCmdRegisterArgument` and `SCmdProcess` with their helpers (once, at
   the start) — ours since; the requests' thread (0x1501abd0, waiting:
   nothing comes to it now) and `memcpy` called by its address — ours
   since: the thread's start is ours (`requests_thread`: its event waited
   for 250 ms a turn till the stop flag 0x1504c300, cleared then; the queued
   requests served since 2026-12-24, below), `mem::copy` for memcpy (MSVC's memcpy is its memmove: the
   two may overlap).
   Then fenced (its .text int3 but for our jumps; since 2026-12-24 how
   it always runs, above). First found (2026-12-22):
   the string functions' null pointers left to the originals (SStrCmp,
   SStrCmpI: error 0x57 and the pointers' difference; SStrCopy, SStrLen,
   SStrPack, SStrToInt, SStrToUnsigned: error 0x57 and 0; SStrToFloat:
   0.0 loaded; SStrLower/SStrUpper: the C library's given the null;
   SStrPrintf/SStrVPrintf: error 0x57 and 0; SStrTokenize's null `*s`,
   whitespace or buffer with a size: error 0x57) — ours since, 22 null
   cases in SStrCmp's self-test (Storm's error and result; the
   tokenizer's error dropped: caught). Storm's own formatter (0x15057718)
   isn't ported: only StormSetOption (#304) turns it on, which nothing
   imports.
   Null handles: where Storm reads through one it faults, and a fault
   must be the guest's (the crash report), not Rust's (a host SIGBUS):
   `game::fault_read` reads the address by a guest stub (`mov eax,[ecx];
   ret`). So SFileGetFileSize, SFileSetFilePointer, SFileGetFileArchive,
   SFileGetArchiveName, SFileAuthenticateArchiveEx with a null handle,
   SFileOpenPathAsArchive with a null path and SCompDecompress or
   SCompCompress with a null size (Storm writes what it can first: the
   high word 0, `*out` 0, the name's first byte, under the lock); a null
   file or archive closed takes its list's link out (Storm's own unlink:
   the link at 0, nothing in its list) and returns 1;
   SFileAuthenticateArchive reads its file as Storm's view (rounded up to
   a page, zeros after): a signature past that view, after the archive
   is found unsigned, a fault — ours since (all the same in the
   self-tests).
   Then SFileOpenFileEx, SFileOpenFile, SFileFileExists(Ex) and
   SFileLoadFile(Ex) without the originals: Storm's lookup (0x15018e20)
   total (under a prefix the name put together as Storm's buffer of
   0x104 takes it: the prefix and the name each cut at 0x103, a longer
   whole written down, as Storm then writes over it looking on disk);
   flags & 4 (the system's handle; packed or encrypted ones not found);
   the crypt table made when it isn't; null names faults; the loads'
   rest by Storm's own steps over ours (`load_steps`); SCmdProcess's
   message past Storm's buffer ends the process as Storm's cookie check
   (`stack_overrun`). Then the rest of the null pointers: SStrToInt64,
   SStrChr(R), SStrStr(I), SStrHash, SStrHash64 (error 0x57, 0: 13 more
   null cases in SStrCmp's self-test, the fastcall ones through ECX and
   EDX); SMemFindNextHeap's null info, SLogCreate's null name, the
   SReg functions' null key or name, SFileReadFileEx's null file with
   something to read (each read first by Storm: a fault);
   SLogSetDirectory's null path (SStrCopy's error, nothing copied);
   SFileOpenFileAsArchive with direct access (above). A file on disk read
   overlapped (`sfile::read_disk_overlapped`): Storm's steps with its
   requests' thread's done at once: `*read` 0 and left so, the thread
   made when there's none (SFile_StartRequests 0x1501af30, its start
   ours), the read cut in requests of [0x150495fc] bytes (each an
   AUREQUEST SMemAlloc'd under the lock, GetTickCount, the file's
   references one more; the last with the OVERLAPPED's event, the
   thread's event set), then each read as the thread takes them (a file
   on disk has no archive: by their places, the first first) by
   SFile_ReadAt (SetFilePointer, ReadFile; a short one error 0x26 in
   Storm's copy only, the system's being the thread's), freed (references
   one less, SMemFree "delete" -1), the last's event set. Checked in
   SFileReadFileEx's self-test against Storm's thread (8 cases: one
   request, one exactly, one over by a byte, three, the last short, from
   past the end, no `read`: the result, the event, the bytes, `*read`,
   the error's copy, the handle's place after, references, the
   OVERLAPPED the same; the requests read last first: caught). SFileReadFileEx's
   reads `read_at` leaves are ours since 2026-12-24 (`sfile::read_steps`:
   Storm's steps on the archive's own file: ReadSectors, the kept sector,
   whole sectors decrypted and unpacked): a block in one unit (1.26a has
   no such flag: its bytes read as a table of sectors, mostly out of
   order: nothing read, error 0x26), with sectors' CRCs (no harm), spoilt,
   past the end by requests, a completion (the seventh argument, a pointer
   to a function (buffer, bytes, itself); only a queued read calls it, on
   the requests' thread; the sixth isn't looked at). By requests they are
   queued as Storm's and our `requests_thread` serves them
   (`take_request`: the nearest on disk, one waited for first; the rate
   0x1504c30c); a Dda stream there: an error in the log. Checked in
   SFileReadFileEx's self-test against Storm's code on Storm's thread
   (about 17,700 reads: 13 files and one on disk, at once, by requests,
   with a rate, the block's entry spoilt 8 ways, 60 queues' order); the
   HillsOfGlory replay the same with every archive read forced through the
   steps, and through the thread. Differs: an overlapped read with no
   completion is done at once, its event set as it returns; an imploded
   sector of bad data unpacking past the read's end is cut there, where
   Storm overruns the caller's memory.

Recount at each step: the import tables (a few lines of Python over
the PE files, as on 2026-12-20) and `grep -E "const [A-Z_0-9]+: u32 =
0x150[0-3]_?[0-9A-F]{3,4};" src/game/*.rs`.

## The display

The game draws the display's own pixels: on a Retina display (scale 2) a
window of 1440x1080 points is 2880x2160 pixels, and the game is told that
size (the registry's `Video\\reswidth`, `resheight`, its display modes, the
size Windows gives a window made with `CW_USEDEFAULT`, which is what it
renders at in a window), so its text is drawn at that size, sharp, not
drawn at 800x600 and stretched. With `-window` the window is 4:3, three
quarters of the display's height; `WC3RUN_SIZE=WxH` sets it in points.
Without it, as the game: the whole screen (borderless), the game at the
screen's pixels (not in a host's window, nor with `WC3RUN_BACKGROUND`).
A window made larger or smaller (maximized) keeps drawing: the surface
follows it, the back buffer drawn in its middle, its proportions kept
(`host::view`), the mouse mapped back. The mouse comes in the game's
pixels.

## The original's behaviour and extensions

The game will be extended (new natives, fixes, features), and the
original's behaviour must stay: for every map that doesn't ask for more,
for replays, for playing with original clients. Two kinds of replacement,
kept apart:

- **Faithful** (`src/game` today): the original's behaviour exactly, never
  more. Each is proved: its bytes matched (`matching/`), its Rust checked
  against the matched source on the host (`tests/matching.rs`), its
  contract with the rest of the code (`wc3-run contract`), the game's tests
  (replays, `tests/maps/*`, against Wine). They're there for speed and to
  leave Game.dll behind one function at a time; turning one on changes
  nothing a game can see.
- **Extensions**: what the original never did. Each is a feature with a
  name; a game has the features its map asks for, and none other.

The switch is per game, at its start, from the map:

- A map asks in its own files (a file of the map's archive, read when the
  game loads it, `war3map.bni`: the features, a version each), so
  every client of the game reads the same, before the game's first turn.
- A game's features are part of its state: written into its saves and its
  replays (a replay plays with the features it was recorded with), and
  into what the clients agree on in a lobby (the map's checksum already
  is; the features with it). A client that hasn't a feature can't join a
  game that uses it; a game whose map asks for none is the original's, and
  plays with original clients.
- In the code, a hook point has its handlers by mode: the original (the
  guest's own code, called through a trampoline: the bytes the jump
  overwrote, moved and their relative jumps fixed, iced-x86), the faithful
  replacement, an extension's. Which runs is read from the game's features
  at each call (an atomic word: nothing a call notices), set when a game
  starts and cleared when it ends. An extension's handler can call the
  original or the faithful one for what it doesn't change.
- New natives (an extension's JASS API) are registered only for a game
  that has the feature (Jass_RegisterNative, +0x455110, called with the
  game's natives before its script is compiled), so a map using one without
  asking fails to load, as with any unknown native.
- Determinism is an extension's duty too: what it computes goes into the
  game's checksum like anything else; it must give the same on every
  client (no host floats where the game uses its software ones).

Built: **switches**. Every replaced function's start jumps to a stub of
guest code, `cmp byte [flag], 0; je original; jmp thunk`: the flag 0 runs
the original's own code through its **trampoline** (its first
instructions, at least the 5 bytes the jump overwrote, moved by iced-x86's
BlockEncoder, their relative jumps and calls fixed, then a jump back:
nothing of the call touched, a compare and two jumps the cost), 1 runs the
replacement. A flag is a byte of guest memory, written at any time from any
thread (`game::set_enabled(name, on)`); `game::original_of(name)` is the
trampoline, callable whatever the flag says. All 58 are switchable, off by
default (`WC3RUN_REPLACE=1` or `all`, or names with commas, turns them on;
`WC3RUN_ORIGINAL=1` none). The self-test (`WC3RUN_SELFTEST=1`) checks each
replacement against its original reached through its trampoline (50 with
checks: the same), so the trampolines are checked with them; the replay's
1500 turns are the same with every switch off and with every one on. A
trampoline is refused (the function left as it is) when the function
returns or jumps away within its first 5 bytes (but a return followed by
int3 padding: moved whole), or jumps back into them and can't be moved
whole.

**Shadow checks** (`WC3RUN_SHADOW=1`, with `WC3RUN_REPLACE`): on the live
game, every call of a pure replacement (one with a check: 50; not the
string natives, which make strings in the JASS machine) runs ours with its
writes to the guest's memory journaled (`mem::journal_begin`/`end`: what
each write overwrote, frames nesting) and undone, then the original
through its trampoline on the same registers and stack, whose result the
game keeps; the value returned and every byte ours wrote are compared, a
difference logged with the call's registers, arguments and caller, counted
by function. The Wine replay: 30,000,000 calls, none different, its 1500
turns the same. (It found two replacements returning in EAX what the
original doesn't, where no caller reads it: Grid_CellOf leaves b's clamped
cell, SinCos the cosine's bits; ours do too now.) Unlike a replay's
checksum, a difference here is the call that made it.

**The live check** (`WC3RUN_LIVE=1`, with `WC3RUN_REPLACE`; or a file of
addresses: only those): the same for any function made of ops
(`native_calls.py`), pure or not. The original runs once, interpreted, on
the game's own call, and is recorded (`emu::tape`: every call it makes,
with its registers and words, what came back, every byte written, by
others too); the game keeps its result. Ours then runs on a view of
memory as it was (`game/live.rs`), its calls answered from the tape, and
is compared: each call's target, registers and words, the memory
written, EAX, EDX and the x87 stack. The first 16 calls of each function
and every 2^n-th after; one too long for the tape is left out and
counted. Two sites spoiled on purpose were each caught at the first call.
The log has a line a function (`live 0x...: calls, compared, differ,
left`).

**The reference on Windows** (`tests/windows/`): a Windows VM runs the
original game over SSH (its desktop session through scheduled tasks); a
game of computers (a `.wgc`) recorded there, its replay played here turn
by turn with every replacement on and shadowed: `(2)HillsOfGlory` 698
turns, `(2)PlunderIsle` 1101, and six more maps of 2, 3 and 4 computers
of every race (2147 to 2169 turns each), the same, no call different. A `.wgc`'s
speed above 100% makes a replay that doesn't play back (in the game's
own code too): recorded at 1.

**A map's assets** (`src/game/assets.rs`): as the game opens a map's
archive (SFileOpenArchive, 0x1501d3b0), what its `assets.bni` makes
(wc3-build `assets`: the store's models and textures from the user's
`assets` folder, the game's models in other textures) is written as an
archive of its own (the system's temporary folder, by what it's made of:
once) and opened a priority under the map's, over the game's; closed with
it (SFileCloseArchive, 0x1501a230). So every way the game reads a file
finds `bundle:<hash>.mdx`. The game opens a unit's model and an icon
without an extension; an effect's only with one, its own too.
What the map lacks of the store's files is downloaded by the host
(`fetch_by`: the launcher's; plain wc3-run asks no network): begun in the
background as the menus open the map, waited for when it loads (the
loading screen's state 0, `loading.rs`); an archive isn't made while
they're coming, nor kept as the one with them. One made but unused two
weeks is removed. `tests/maps/assets.sh`; `WC3RUN_SKIP=SFileOpenArchive`
without it.

**What a map asks, and features** (`src/game/features.rs`): the map's
own file `war3map.bni`, technical only: what every player must run the
map with alike or they desync (user, 2026-12-11). wc3-rs's build writes
it from the project's `wc3.bni` (`[jass] vm=1|0`, its build's `vm`;
`[loading] press_key=0`, its build's `press_key`: the game begun once
loaded, `LOADING_PRESS_A_KEY` not waited on; `src/game/loading.rs`: the
loading screen's state 1, +0x58a410, then in the next frame +0x58a640
as a key or a click calls it, +0x58a910/+0x58a940/+0x58a960; not
+0x593b10, the screen closed for a save not loaded). The
drawing (shadows, their strength, reflections, SSAO, contact shadows) is
the player's (`WC3RUN_*`, the launcher's); a map's say in it will be
natives (shadows off with the camera in a building ...), over the
player's, reset as a map opens (`MapGraphics`). It's read as the game reads
its `.txt` tables (`bni_rs::game`: the one reading, checked against
Game.dll's own parser by `wc3-run ini`, below), with storm-rs, when the
game opens the map's file (our CreateFileA, a `.w3x`/`.w3m` read:
the menus open maps to list them and run no script; a game opens its map as
it starts, the last opened). Features are ours to test, never a map's
(a map has no say in them: user, 2026-12-11): `WC3RUN_FEATURES=wc3run,replacements`;
as a map opens, their replacements switched on (on top of
`WC3RUN_REPLACE`, the rest reset), the game's feature set kept
(`features::has`). Natives can't wait for a map: the game registers them
once, as it starts (common.j's at +0x3d4020, hooked: the original's, then
every feature's through Jass_RegisterNative, +0x455110: fastcall, ECX the
function, EDX the name, the stack its signature); a feature's native in a
game without the feature does nothing (0, null). A map declares one in
its script (`native WC3RunVersion takes nothing returns integer`); on an
original client its script doesn't load (no such native). Features now:
`wc3run` (`WC3RunVersion`: 1), `replacements` (every faithful replacement
on). Tested by `tests/maps/features` (`features.sh`). Our shadows off
for a map (its say, later) give back the game's of buildings and trees
(`.shd`), not the units' round ones (an option read at the start).

**The UI's frames** (`src/game/frames.rs`, jvm's natives, registered for
every map with common.j's): Reforged's API (`BlzGetOriginFrame`,
`BlzGetFrameByName`, `BlzFrameSetPoint`, `SetAbsPoint`,
`ClearAllPoints`, `SetAllPoints`, `SetSize`, `GetWidth`, `GetHeight`,
`SetVisible`, `BlzGetLocalClientWidth`/`Height`, `ConvertOriginFrameType`,
`ConvertFramePointType`), UjAPI's origin frames where Reforged has none
(from 23 on: the time of day, the info, command, resource and upper
button bars, the peon bar; where the two give a number different
meanings, Reforged's), on Game.dll's own frame functions (CLayoutFrame's
at +0x606770 ..., a CFrame's layout at +0xB4).
- **`BlzGetLocalClientWidth`/`Height` are the window's size in the
  system's pixels** (points: 1440, not 2880, for a window of 1440 points
  on a display of a scale of 2), as a map lays its interface out by
  them; the game itself is told the display's own (`frames::window`).
- **`jvm.j`, the one list of what jvm gives** (types, natives,
  constants: the frames', `BlzEnableCursor`, `WC3RunVersion`): its
  natives and wc3-run's registered ones the same, with their signatures,
  and its `ORIGIN_FRAME_*` the kinds `frames::origin` finds
  (`frames::ORIGIN_KINDS`: any other none), held by
  `src/game/jvm.test.rs`. wc3-rs's editor and its build for jvm read it
  (a map's code declares none of it); warraft.org's posts describe it,
  `tools/jvm-site.sh` says where the two differ (one in `jvm.j` without a
  post or its `jvm` mark, a post marked `jvm` that `jvm.j` hasn't: a
  mark anyone may put changes nothing). A native added is added here.
- **Ours, not the game's.** A `framehandle` is a number below the game's
  handles (0x100000), whose references the game doesn't count
  (+0x428080, +0x42DD40 leave such ids alone) and never syncs: a frame
  may be asked for and changed in one player's game alone
  (`GetLocalPlayer()`), the game's handle ids not shifted. Its number
  is what it is, not when it was asked for: an origin frame's 1 + kind ×
  256 + index (read back from the number), a named one's a hash of its
  name and context (the next free on a clash): the same for every
  player whatever each asked first.
- **What the script made is kept** (each frame's points, size,
  visibility) and put on the game's frame as it's set; put on the UI
  again whenever the game makes another (a load: looked at as the script
  runs, `Interpret`). In a save after our VMs (`WC3J` 6), so a loaded
  game has the frames as the script left them.
- **Text, textures, models** (`BlzFrameSetText`, `BlzFrameGetText`,
  `BlzFrameSetTexture`, `BlzFrameSetModel`): as Edit UI sets them
  (`src/game/inspector.rs`: a CTextFrame's and a CSimpleFontString's
  SetText; a CSimpleTexture's File, a CBackdropFrame's background, a
  simple button's (a command button's) icon (its normal state's,
  CSimpleButton's +0x603220 with state 1: its states' textures at +0x158,
  0 disabled, 1 normal, 3 pushed the normal's own; the disabled icon the
  game's),
  a CSimpleStatusBar's BarTexture by its own setter (+0x60e610, its
  layer 2; a bar made with neither is 50 of 0 to 100: half of it drawn),
  `blend` its blending, Reforged's tiling `flag` not had; a CSpriteFrame's
  model by the camera `cameraIndex`), a missing texture or model refused
  (said in the log, nothing changed). A simple frame's String or Texture
  is found by its FDF name and its frame's context too (its own name,
  +0x84: not in the game's tables of names; `InfoPanelIconValue` 2 the
  armor's; a CSimpleTexture's there too: InfoPanelIconBackdrop ...), by
  the frame tree, kept while the UI is the same. Kept and
  put again as the rest. `BlzFrameIsVisible`: a CFrame's own (+0xB0 bit
  0: hidden), a CSimpleFrame's (+0x94).
- **Put on the UI as it's made** (a load's): after CGameUI's constructor
  (+0x2fe9f0: its frames) and again after its vtable's +0x70
  (+0x2f6530, as it's first shown: its dialogs made, their texts by
  their FDF; Alliances' title), before the game draws or changes them;
  and as the script runs, if the UI's another.
- **`FrameSetLight(frame, x, y, z, color, ambient)`**, `FrameClearLight`
  (jvm's own; `src/game/frame_light.rs`): the light on the models in a
  frame. Every CFrame has a list of lights (+0x150, its first node
  +0x158, its count +0x15c; a node's light +8) its drawing turns on
  before it and off after (+0x608100, +0x6081c0; not with `NOSHADING`,
  its style's bit 4); the game gives them to its own alone (the portrait
  +0x36f8d0, cinematics, the score screen), so what light falls on in a
  map's frame is black. The light: the way it goes (the portrait's: -1,
  0.8, -1), its colour and the ambient one's (0xAARRGGBB, the alpha not
  read; the portrait's: 0xFFFFFFFF, 0xFF545454). On the frame and every
  frame in it, the nearest one's: a frame's own over its parent's, over
  the game's too (the portrait's, given back by `FrameClearLight`).
  Kept in a save as the rest (checked: code-frames' save loaded, the
  same picture). UjAPI has none: its own code lights every
  model alike. The game's lights: +0x4eafe0 one made, +0x4c40a0 let go,
  +0x4e8380 a strength (EDX 2 the ambient's, 3 its own), +0x4e82c0 a
  colour (EDX 0 the ambient's, 1 its own: blue, green, red), +0x4e82d0
  its direction.
- **The screen's transitions** (jvm's own; `src/game/screen.rs`, the
  drawing `src/win/d3d8/transition.rs`): `ScreenFreeze` keeps the last
  picture on the screen while the game goes on beneath,
  `ScreenTransitionStart` goes from it to the live game by one of
  https://gl-transitions.com's 501 (the `gl-transitions` crate's WGSL),
  set before by `ScreenTransitionName`, `Time`, `RealParam` (a float, an
  int, a bool), `VectorParam`, `ColorParam`, `TextureParam`.
  - Only the picture: nothing of the game's state, so it may be one
    player's; the mouse and the keys are the game's all the while. What a
    native returns is by the names alone, the same for every player.
  - `Name` puts every parameter to its default. A name not there: false,
    and `Start` is a plain `Fade`. `Start` with no `Freeze` takes the last
    frame. A picture nobody takes away goes after 30 s.
  - A parameter's `@range` holds (clamped, said in the log): a shader's
    loops are bounded by it, so a map can't stop a player's GPU.
    ColorPhase's `fromStep`, `toStep` (a vec4, no colour) can't be set.
  - The cursor (CCursorFrame's draw, its vtable's +0x30) is recorded
    apart and drawn over it all, only for a map whose script calls these;
    so it isn't in the picture. Its cost: none measured (Lost Temple's
    replay, twice each).
  - The shader is compiled on a thread from `Name` on (0.15 to 0.45 s the
    first time on Metal); the frozen picture stays till it's ready.
  - A save keeps the name, the time and the parameters, not a frozen
    picture. The time is the real clock's.
  - Checked: `tests/maps/transitions.sh` (what the natives return, the
    cursor over the picture, the iris seen, a save's), the unit tests
    (all 501 compiled, their start the one picture and their end the
    other); 400 and 300 turns of replays the same.
    `tests/maps/transitions-saves.sh <game folder>` (2 minutes): a replay
    where one player has a transition the other hasn't goes on the same;
    saves made with the picture frozen, in a transition's middle and by a
    loaded game load, and go on to the next transition. On a Mac only: for
    Windows it's compiled, not run; Linux not at all. Not checked: the 30 s
    end in the game.
  - Licences: MIT, two BSD (`licenses/gl-transitions.md`, in every
    binary; `wc3-run licenses`).
- **`FrameHold(frame, what, hold)`** (jvm's own; `FRAME_HOLD_TEXT` 1,
  `_TEXTURE` 2, `_MODEL` 4, `_POINTS` 8, `_VISIBLE` 16): what the script
  set held against the game's own changes (`src/game/holds.rs`). The
  game changes them by the setters: CTextFrame's and CSimpleFontString's
  SetText (called directly), a frame's Show and Hide (its vtable's: a
  CFrame's +0xD4 and +0xD0, a CSimpleFrame's +0x68 and +0x64; a
  CCommandButton is one), CSimpleTexture's SetTexture (+0x60e090: the
  info panel's icons), CSimpleButton's texture of a state (+0x603220: a
  command button's icons, each state's last kept), CBackdropFrame's setter (+0x61f630,
  as it's made), CSpriteFrame's model (+0x60f360, as it's made),
  CLayoutFrame's SetPoint, SetAbsPoint, ClearAllPoints, SetAllPoints,
  SetWidth, SetHeight (a CFrame's layout, +0xB4). Each hooked once a
  frame's held by it (`WC3RUN_HOLD_TRACE=n`: all from the start, the
  game's first n calls in the log); the game's call on a held frame not
  made, what it wanted kept (the last text, visibility, texture, model,
  size; its points from its last ClearAllPoints or SetAllPoints, a
  backdrop's textures by a reference), put when the hold ends (the
  script's state of it the game's again). Ours (the script's, Edit UI's) go through; a
  simple frame's Show and Hide of its children (+0x609bea, +0x609b40)
  too, but one held hidden stays hidden as its parent's shown. Kept in a
  save, held again on the loaded game's UI.
- **The map's own frames** (`BlzLoadTOCFile`, `BlzCreateFrame`,
  `BlzCreateSimpleFrame`, `BlzCreateFrameByType`, `BlzDestroyFrame`;
  `src/game/fdf.rs`, `src/game/frames.rs`): a TOC's FDF files read
  into the game's tables of definitions as the engine's start reads
  FrameDef.toc (+0x5d8de0: the file, the strings' table +0xacd214; the
  frames' +0xacd264, a status), the tables kept (the start's +0x5c8510
  clears them first); the map's archive is open, so its files are read.
  What the game says (FramedefErrors.log's) goes to wc3-run's log
  (`frames::fdf_status`, `wc3-run fdf`'s too): an error stops the rest
  of the file. A TOC's file inherits from its own frames and those of the
  files it names by `IncludeFile` alone, not from the TOC's others or the
  game's (`IncludeFile "UI\FrameDef\UI\EscMenuTemplates.fdf",`: the
  game's own do so); `BlzCreateFrameByType` from what TOCs read (a TOC
  with EscMenuTemplates.fdf for its templates), null if it isn't there. A TOC is read once a run (the
  tables are the process's). A frame made by its definition's name as
  the game makes its own: a CFrame's (+0x5c9560: the name, the parent;
  unused, the priority, the context), a CSimpleFrame's (+0x5c9610: the
  name, the parent; the context). Its framehandle is its own: two of one
  name and context (nameless ones in context 0 ...) are two frames, as in
  Reforged (`Ref::Made`: the name, the context, how many of them were
  made before), one its definition made in it is found in it
  (`Ref::In`), so a handle stays its frame's whatever is made after, on
  a load too. `BlzGetFrameByName` gives the last made of a name there is
  (the same number; its children too, their names in the FDF, and a
  simple frame's Strings and Textures): the game's own table forgets the
  name as any of the name is destroyed, ours doesn't. The game's own
  frame of a name the map takes keeps its number. The game's own tree, as
  the script finds it: `tests/maps/game-frames.sh`. A frame's owner a
  frame; a simple frame's a simple frame or the GameUI (its simple
  frames' root, its +0x428). Destroyed by its deleting destructor (a
  CFrame's vtable +0xD8, a CSimpleFrame's +0x08, with 1: as a frame
  failed to be made is): no longer found by name; a String or Texture
  refused (not a frame of its own). Made in the map's initialization
  too (before the UI is made: made as it's made). `DecorateFileNames`
  makes a file's name a key of the skin (`war3skins.txt`): a path with
  it is no texture. `BlzCreateFrameByType`: a definition of ours,
  `Frame "TYPE" "wc3run:TYPE:INHERITS" INHERITS WITHCHILDREN
  "INHERITS" {}` (Reforged's inherits the template's children: a
  ScriptDialogButton's text), read once a run by the game's reader of
  one file (+0x5d8ca0: a TOC's line; its +0xacd2f0 set, else it clears
  the tables) from memory (Storm's SFileLoadFile, #279, hooked when
  first needed: our names given in an SMemAlloc buffer, as Storm's,
  freed by SFileUnloadFile); a CFrame's or CSimpleFrame's by its flags
  (+0x48: 2, 0x8000000); made of it, then named as asked (its name's
  setter, the game's: +0x6068a0 a CFrame's, +0x608570 a CSimpleFrame's,
  the name and context: the last unregistered). A type it hasn't:
  `unrecognized frametype`, null. A text button's (TEXTBUTTON,
  GLUETEXTBUTTON) text is its ButtonText's (a CTextFrame at its +0x1E4):
  `BlzFrameSetText`, `BlzFrameGetText`, Edit UI. What the script made is kept, in order, made again
  on the UI made again (a load) before the rest is put, and saved.
- **Parents, children, names** (`BlzFrameGetParent`,
  `BlzFrameSetParent`, `BlzFrameGetChildrenCount`, `BlzFrameGetChild`,
  `BlzFrameGetName`): a CFrame's parent at +0x20, its children's list at
  +0x1C (a node's next +8, the child +0xC), its name and context at
  +0x160, +0x164; a CSimpleFrame's +0x6C, +0x120 (+4, +8), +0x7C, +0x80;
  in the order they were put there. A simple frame's Strings and Textures
  aren't children (no parent given either), but have their names. Put
  under another of its kind by the game's own (+0x5ff6d0: the parent, 0,
  1; a simple frame's +0x609980): the old parent's list holds a CFrame by
  a count (+4), often the only one, and the game takes it out of there
  first, so it's counted once more meanwhile (else it dies in the call).
  A frame under itself or a child of its refused. Kept among the frames
  made, in order (a child taken out of a frame destroyed after lives
  after a load too). A frame got so has the number it has any other way:
  an origin frame's, the one it was made by, its name's, else (no name, or the name finds
  another) its parent's number and its place there, the place it was
  first seen at (a sibling moved or destroyed doesn't shift it).
- **Events** (`BlzTriggerRegisterFrameEvent`, `BlzGetTriggerFrame`,
  `BlzGetTriggerFrameEvent`, `BlzGetTriggerFrameValue`,
  `BlzGetTriggerFrameText`, `BlzFrameClick`; `src/game/frame_events.rs`):
  a frame tells its events to who asks (CObserver: its vtable's +0x08,
  the event, the number it's told by, the listener, whose vtable's +0x0C
  is called with the event: the number at +8, the frame at +0xC): our
  listener, an object of the guest's. The game's events: 0x40090064 a
  click, 65 a release (the control's style 4: +0x601d60), 66 the mouse
  over (+0x10: 1) or away, 6B the wheel (+0x2C: 120 a notch; 6A comes
  with a single click too: no double click's), 0x400B0064 an edit box's
  Enter, 65 its text changed, 0x400C0064 a check box (+0x10), 0x40100064
  a slider's value (+0x10), 0x40120064 a dialog's Cancel, 65 its OK,
  0x40130064 a menu's item. A CSimpleButton has one listener for its
  click (+0x124, its number +0x128), one for the mouse (+0x12C, +0x130
  over, +0x134 away): ours there, the game's told after. What's told is
  sent to every player as the game's SyncStoredInteger sends a missing
  value (CNetCommandSyncClearInteger, 0x70: +0x43fef0; a cache, a mission
  and a key: `wc3run\frame`, the frame's number, event and value, the
  text, 255 bytes at most); not in a replay (+0x53f160), which has it. It
  comes back in a turn (+0x53c510, the player's slot at +0x15) in every
  game, and the triggers registered run there, conditions and all,
  `GetTriggerPlayer` the player (the game's event responses' stack:
  +0x430db0, +0x42dee0). The original game does nothing at the command.
  The event's data is there till the trigger waits (as
  `GetClickedButton`). Registered for a frame till it's destroyed; saved.
  Null: a frame that tells no such event (a BACKDROP, a STATUSBAR; any
  control takes any control's event, a TEXT too, told or not; a DIALOG
  only its OK and Cancel, a simple button a click, over and away),
  `FRAMEEVENT_MOUSE_DOWN`, `_DOUBLECLICK`, `_SPRITE_ANIM_UPDATE` (the
  game's frames have none).
  The mouse's, in order: over, released, clicked, away; a disabled
  control's all but the click; a check box tells its check, no click. A
  TEXT over a button takes the mouse from it, a BACKDROP doesn't. A
  slider's value put in by a new range is told.
  Checked: `tests/maps/code-events` (by `fdf-models.sh`: what triggers
  do to frames, one after another, against wc3-rs's Console);
  `tests/maps/frame-events.sh` (clicks by `BlzFrameClick`: a
  button, a check box, a simple button, one registered for in the map's
  initialization, one destroyed and made again; a trigger turned off,
  destroyed, its condition false not run; saved and loaded, the same);
  by `WC3RUN_SCRIPT`'s mouse and keys: over, away, released, the wheel, a
  slider, an edit box, a popup menu; its replay the same, nothing sent in
  it. Two
  players: `tests/maps/frame-events-net.sh` (two games on this machine
  joined to `wc3-host`: each one's clicks and both's told the same, in
  the same order, a frame destroyed by a click, gold given; no turn's
  checksum differs; by hand, the text typed by one, Cyrillic). Not
  checked: a dialog's OK and Cancel (by the code alone).
  A button clicked keeps the keyboard (the game's own focus): Enter
  clicks it again, till `BlzFrameSetFocus(button, false)`.
- **Values and state** (`BlzFrameSetValue`, `BlzFrameGetValue`,
  `BlzFrameSetMinMaxValue`, `BlzFrameSetStepSize`, `BlzFrameSetEnable`,
  `BlzFrameGetEnable`, `BlzFrameSetFocus`, `BlzFrameSetAlpha`,
  `BlzFrameGetAlpha`, `BlzFrameSetTextSizeLimit`,
  `BlzFrameGetTextSizeLimit`; `src/game/frame_values.rs`, the fields and
  functions at its top): kept with the rest of a frame's state, put again
  on the UI made again (a load), saved; the keyboard isn't (the
  player's). A value is kept as the frame took it (within its range; an
  item out of a menu refused). A slider's, a popup menu's value and an
  edit box's text (`BlzFrameSetText`) set by the script tell their event
  as the player's would, if they're others than before: set in every
  game, one event from each player. A step clears the slider's style
  0x200 (dragged to any value: what its constructor sets), 0 sets it.
  Disabled: no click, `BlzFrameClick`'s neither, the keyboard taken, its
  thumb too for a slider. Alpha: the frame and all its children. No text
  limit: 0 (the game's 0xFFFFFF00).
  Checked: `tests/maps/frame-values.sh` (a slider, a popup menu, an edit
  box, a simple status bar, buttons and simple buttons; saved and loaded,
  the same); by `WC3RUN_SCRIPT`'s mouse: dragged by steps, the disabled
  not clicked nor dragged, the keyboard given back. Not checked: a
  STATUSBAR (a model's; by the code alone).
- **Looks and tooltips** (`BlzFrameSetScale`, `BlzFrameSetTextColor`,
  `BlzFrameSetVertexColor`, `BlzConvertColor`, `BlzFrameSetFont`,
  `BlzFrameSetTextAlignment`, `BlzFrameSetLevel`, `BlzFrameSetTooltip`;
  `src/game/frame_looks.rs`, the fields and functions at its top): kept,
  saved, put again as the rest. Scale and alpha are the children's too,
  alpha and colour one field of a String and Texture: those four are
  kept with when they were set and put again in that order over every
  frame (`State::looks`), so the last set wins after a load as before it.
  - Scale: absolute, each child's set to it too; over 0.
  - Vertex colour: a model's (a SPRITE, its alpha beside it), a simple
    frame's Strings and Textures; a BACKDROP has none (refused, said in
    the log).
  - Font: a file there isn't is refused. A font's picture is 32 pixels
    high at most, and a text of the FIXEDSIZE style is drawn by it: a
    frame given a font loses the style, so it's of the height asked for
    at any resolution. A text's height (+0x34) isn't scaled by the game:
    `set_scale` does.
  - Level: a frame's priority (+0xA8), put under its parent again (its
    alpha kept: Reforged loses it). A simple frame's list of CSimpleTop's
    ten, 0 to 9 (beyond, the nearest; Reforged crashes), its children
    moved with it.
  - A model is no team's: its team glow (replaceable 2: a portrait's
    background, a hero's glow) would be a white rectangle, coloured by
    what lights it. `no_team_glow` gives it `Textures\Black32.blp`, as a
    model is set and as a frame is made (the sprite's +0x4d32e0: the
    texture, its number).
  - Tooltips are ours, not CFrame's own (+0x38, +0x5ff800): that one
    moves the tooltip under another parent in the game of the player
    whose mouse it is alone, and destroys it when another is set. Shown
    and hidden as the game tells a CFrame or a CSimpleButton the mouse
    is over it and away (hooks); whether it's visible is so each
    player's own. Any kind for any kind, null takes it off; one frame's
    at once.
  Checked: `tests/maps/frame-looks.sh` (all of them on one screen over
  black; the save loaded gives the same picture, the mouse over a button
  and a simple button shows each's tooltip). Not checked: a SIMPLEBUTTON's
  own texts, the second font flag.
- **Animations, text areas, the mouse's cage**
  (`BlzFrameSetSpriteAnimate`, `BlzFrameAddText`: `frame_looks.rs`;
  `BlzFrameCageMouse`: `src/game/frame_cage.rs`).
  - Animations: the game's own function (0x6F4D7E50), its flags and its
    26 words (birth, death, stand ...) Reforged's. Kept since the one
    that took the others' place, 64 at most, and played from the first
    again after a load; another model forgets them.
  - A text area scrolled (`src/game/frame_scroll.rs`): its value
    (`BlzFrameSetValue` of it, ours: elsewhere only its nameless bar has
    one, `BlzFrameGetChild`) is how many lines are under those seen: 0
    the last ones, as many as there are the first. The game counts the
    lines as it draws the area and puts its bar at the last ones then: a
    value said before waits for that. Lines added later don't move a
    scrolled one (its value grows). Saved as it is, scrolled by the
    player too, once the script has set it; its setting tells no event.
  - A text area's lines: as many kept as it shows (TextAreaMaxLines,
    1024 at most), put again after a load. `BlzFrameSetText` empties it
    first; `BlzFrameGetText` gives what was set, the lines joined by
    `\n`. An FDF that inherits the game's `EscMenuTextAreaTemplate` says
    `IncludeFile "UI\FrameDef\UI\EscMenuTemplates.fdf",`.
  - The cage: the frame's rectangle looked at each frame presented, the
    cursor clamped to it by the host (`host::cage`), the system's put
    back while the window has the keyboard. Let out by `false` on the
    same frame, and while the frame is hidden or gone. The player's own.
  Checked: `tests/maps/frame-looks.sh` too (a button clicked cages the
  mouse, clicked again lets it out: by `WC3RUN_SCRIPT`'s mouse). Not
  checked: the system's cursor put back (a hand's mouse; in the
  launcher's view, on Windows and Linux), the flags but 0 and 2.
- **The cursor** (Reforged's `BlzEnableCursor`): the GameUI's cursor
  (CScreenFrame +0x60a6e0 makes it, at +0x16C) shown or hidden as
  `EnableUserControl` does it (its vtable's +0xD4, +0xD0), kept and put
  again as the frames are; the game may hide or show it after
  (`EnableUserControl`, a cinematic). The game's own: in cinematic mode
  a dialog's buttons answer the mouse but no cursor is drawn (the
  Windows VM's game the same); a map shows it with this.
- Checked: `tests/maps/frames.sh` (numbers, a name found and one not,
  a button's size, the window's, a TEXT's text read back, the selected
  unit's name and a command button held against the game as a unit's
  selected (the next button, not held, shown by it), then released: the
  unit's name, the button shown; the damage icon's picture and the
  armor icon's place, held as the game sets them (seen in the frame tree:
  BTNGrunt, at 0.3, 0.4; released: the game's); a command button's icon
  (BTNFootman held, released: the game's BTNHoldPosition), a backdrop's texture and a sprite's model (seen in the frame
  tree), a missing texture refused; the map's TOC read, a BACKDROP with
  a TEXT child and a SIMPLEFRAME with a Texture and a String made of its
  FDF (their sizes, the child's text, the String's set; on the screen),
  one destroyed not found, one of no definition null; by a type: a
  BACKDROP, a GLUETEXTBUTTON inheriting ScriptDialogButton (its text
  set, read back; on the screen), a type the game hasn't null; parents, children and names, a
  frame put under another, under its own child refused, a nameless
  child's number after its sibling moved, a text taken out of a box
  destroyed; saved and loaded,
  the same: put on the loaded game's UI, the map's frames made again). Edemium (`../Edemium`, its memory hack's UI made
  these natives) runs on them: its console hidden, its bars and buttons
  laid out.

**The game's reading of `.txt` tables** (`wc3-run ini <game> <file>
[section:key ...]`): Game.dll alone, a table made (+0x4d18d0), the file
parsed into it (+0x4d26d0 → +0x4d23e0, a state machine of six states;
its values split by +0x4d2360), each key asked for read back (+0x4d1eb0:
ECX the table, EAX the key, ESI the index, the stack the section). What
it gives is bni-rs's reference (`bni-rs/test/game`, `make.py`): the line's
first character decides (no indentation), `//` only starts a line, nothing
trimmed, `[` without `]` no header, a key's first character never its `=`,
names in any case, a repeated key's fields added (the first wins), an
empty value no setting.

**The game's reading of FDF** (`wc3-run fdf <game> <file.toc> [frame
...]`): Game.dll alone, its archives opened (`WC3RUN_FDF_MPQ=<mpq>` over
them: test files), the glue's 7 frame types registered as the engine's
start does (+0x5d84b0, the table at +0x875bf0), then the toc read as the
engine reads FrameDef.toc (+0x5c8510: its tables of strings +0xacd214,
+0xacd23c and of frames +0xacd264 emptied, +0x5d8de0 reading the toc and
each file), with a status of ours (its vtable's +0xC the log the game
writes to `FramedefErrors.log`); each frame named then looked up
(+0x5c7920, `thiscall` on +0xacd264). The game's FrameDef.toc loads with
no error. What it does (the UI project's README has the rest): keywords
in their case only (a file starting `frame` gives nothing and says
nothing), frame types in any case; an error stops the rest of its file
(the frame it was in kept); `INHERITS` only of a frame above; only a
toc's files' top-level frames in the table (an `IncludeFile`'s and
children aren't). `WC3RUN_FDF_DUMP=1` writes what it reads again as FDF,
from its tokenizer's tokens (+0x5f0b1f) and the top-level words its
dispatcher is given (+0x5d44e5, after wc3-run's switch's jump), each
file between `// file` and `// end of file` (+0x5d4527, +0x5d4631), each
frame's block from its parser (+0x5f0490) to its exits, the log in
place: fdf-rs reads the game's 76 files the same. A frame named is said
with its type's number and the types whose statements it takes (+0x48,
fdf-rs's `types.txt`). **The game's layout of its own frames**
(`tests/maps/fdf-layout.sh <game> <out.json>`): a map makes every in-game
frame its FDF files define (`src/names.j`, made by `gen.py`; `skip.txt`:
QuestDialog, whose class the game crashes making twice), each in a context
of its own, and the inspector's tree is written: fdf-rs's `layout.rs` is
checked against it. **The models an FDF names**
(`tests/maps/fdf-models.sh <game> <out folder>`, its map built first: `wc3
build --project tests/maps/fdf-models`): a frame for each way to say one
(scale, camera, viewport, status bars, `ControlArt` ...), the frames' tree,
three pictures and a dump of the drawing: what wc3-rs's Frames view is
checked against (UI's README, "Models in an FDF"). **Frames made by code**
(the same script, `code-frames` its third argument): types, definitions,
contexts, scales, bars, texts, lights: what wc3-rs's Console view of a
function that makes frames is checked against. (A `String` whose `Font`
isn't a file crashes the game as it's measured, +0x60cfb0: its simple
frame's `DecorateFileNames` is what makes a skin's name one.)

**The game reads its tables with ours** (`src/game/tables.rs`,
`Table_Parse`, on by default; `WC3RUN_ORIGINAL=1` keeps the game's): the
parser at +0x4d23e0 replaced (it takes the text's length in EAX:
`hook::switchable_eax` puts it on the stack first), the text read by
bni-rs (`bni_rs::game`) and each field put in the game's table by the
game's own +0x4d2230, in the order its parser would (a text not UTF-8 is
left to the original). Its check (`WC3RUN_SELFTEST`): both on texts of
every rule, every key in either case, the same (74); not shadowed (it
fills a table: the undoing of `WC3RUN_SHADOW` knows writes, not a heap).
A Windows replay (`win-harrow-ai`, 2159 turns) plays the same with it.
`wc3-run contract` follows a switch's table now (MSVC's `jmp
[reg*4+table]`, the table after the function's code).

**The game's JPEG textures decoded by ours** (`src/game/jpeg.rs`):
ijl15.dll isn't loaded, nor needed: the three functions Game.dll imports
(`ijlInit` #2, `ijlFree` #3, `ijlRead` #4) are ours. The game asks
`ijlRead` the same each time (a BLP1 mip: the shared header and the mip's data,
`IJL_JBUFF_READWHOLEIMAGE`, four channels, `IJL_OTHER` both sides, no
padding); blp-rs's `ijl` decodes it as the library does
(blp-rs reads BLPs so too): the
Huffman codes, its dequantization (16-bit products), its integer IDCT
(+0x27900, the one it picks on every processor: rows at 12 bits, columns
at 21, plus 128, held to 0..255; Chen–Wang's constants at 15 bits), the
channels stored as they are, rows from the top; any Huffman JPEG of 8
bits (one to four channels, subsampled, several scans, progressive,
restarts): the channels it has not are left as they were in the bitmap.
One with no end (EOI) or broken is refused, as the library does: the game
has no such texture. `WC3RUN_IJL=1` loads the library from the game's
folder, its `ijlRead` replaced by the same code (`WC3RUN_ORIGINAL=1`:
not); with `WC3RUN_SHADOW=1` the library decodes, ours too, compared:
every image of the menu and a replay (2048+) the same to the byte; any
JPEGs: `examples/ijl.rs` (every kind the same; only a progressive one
asked for in a bitmap over a block larger than itself differs, past the
picture's edge). Under the
emulator it was most of a map's loading: the replay's first turn
18.7 → 14.4 s.

Not built yet: the features in saves, replays and the lobby (a replay
opens its map, so has its features; a client without one isn't refused
yet).

Planned, a feature a map asks for: **the script run by a VM of ours**
(JASS first, proven by replays keeping their checksums; then vJASS and
Zinc as they are, structs real objects; its state in saves), later a
language of our own on it. The plan and what's decided: wc3-rs's README,
"Running the script ourselves".

## Our JASS VM

Every map's script is run by our VM (`src/jass`), not the game's,
unless the map says `vm=0` in its project's `[jass]` (built into
`war3map.bni`): then the game's, untouched (the interpreter's hook
switched off). `WC3RUN_JASS=0` turns ours off whatever the map says,
`WC3RUN_JASS=1` on.

- **No leak of locals' handles.** The game's VM lets go of a function's
  parameters' handles at its return, not its locals' (a local left set
  keeps its handle's id from ever being given again: the leak maps null
  their locals against). Ours lets go of every variable's, the local
  arrays' too, and of a thread's that won't go on (aborted, a fault, its
  operations' limit: jass-vm's `Vm::end`). `WC3RUN_JASS_LEAK=1` keeps the
  game's leak (a map's handle ids as the game's VM gives them). Checked:
  `tests/maps/leak.sh` (a location's id, its local left set, given again
  later on ours, not on the game's VM nor with the leak kept; a nulled
  local's on all three); the replay `win-losttemple-ai.w3g` on ours
  without the leak 2151 turns, every checksum the recorder's (the
  game's checksum hasn't its handles' references; a script whose logic
  reads handle ids would go another way than on the game's VM).

- **The map's program.** A map built by wc3-rs with `[build]
  script=jvm` has `war3map.jvm` alone: its code (jass-vm, vJASS, Zinc
  ...) compiled by wc3-build to jass-vm's register bytecode (a map whose
  own script is kept, that script's as the game reads it), and no
  `war3map.j`. The game's loading of a file (0x6F4C1550: ECX the name,
  EDX where its buffer goes, then its size's place and a flag) is
  hooked: the map's script not found (`war3map.j`, then
  `Scripts\war3map.j`, 0x6F3B1970), `war3map.jvm` is read through it from
  the map open and its declarations (`Program::script`: types, natives,
  globals, functions with no bodies) given in its place, in a buffer of
  Storm's (`SMemAlloc`; the game lets it go by 0x6F4BC6B0). The game
  compiles them and checks the map by them (the map's checksum: the same
  for every player). `tests/maps/jass.sh` and `execute.sh` run their
  `build/jvm.w3x` too: the same lines. Last Guards
  built so: its program read and verified in 7 ms, not compiled in 214. Read with
  the map's `war3map.bni` when the game opens the map, and verified as
  it's taken (jass-vm's `Program::read`): one that doesn't verify is
  refused, said in the log, and the map runs on the game's VM. A map
  asking for our VM without one (built otherwise) has its `war3map.j`
  compiled by us, as below.
- **Where it goes in** (Game.dll 1.26a). The game still compiles the
  script; its compiler (0x6F458900: `common.j`, `Blizzard.j`, the map's
  `war3map.j` as name and text pairs) is hooked: the map's program is
  `war3map.jvm` if it has one, else the texts are compiled by us too
  (wc3-build's `bytecode::strict`, the one compiler to
  jass-vm's register bytecode, then jass-vm's verifier: a program that
  doesn't pass is the game's VM's). A VM the
  game makes of that program (0x6F455760, giving its id) is ours. A
  computer player's AI is compiled by the game of `common.j`,
  `common.ai` and its script (0x6F2DB0F0, a VM each): when the map's
  script is ours, so is the AI's, compiled by us the same way. Every
  run of the script goes through `Interpret` (0x6F45E9D0, thiscall: the
  thread, a bytecode address, where the value goes, the operations'
  limit): run by name (`config`, `main`, `ExecuteFunc`), a `code` value
  (timers, trigger actions, conditions, `ForGroup`), a global's
  initializer, a sleeping thread going on. Ours takes the address as the
  function whose bytecode starts there (the game's own table of
  functions, 0x6F45AE80; a function the game's program hasn't, by its
  name, as `war3map.jvm`'s with `war3map.j` uglified or a class's
  method, has an address of ours: the bytecode's base less
  4 × (2^24 + its index), never run by the game, kept by its saves as
  any), runs it, and does around it what the game's
  does: the thread current (TLS slot 5) and not, the caller's frame
  let go (or, from a run with arguments, the value written), the codes
  (1 done, 2 limit, 3 slept, 4 aborted, 6 a variable unset, 7 division
  by zero). Arguments come from the frame before the caller's, as the
  game's `FUNCARG` takes them.
- **A debugger** (`src/jass/debug.rs`): `WC3RUN_DEBUG=<port>` connects
  to the editor's debug adapter at 127.0.0.1 (wc3-rs's Debug the Map),
  one JSON object a line each way: breakpoints by file and line (a
  function's file, as the build names it, matched by the end of the
  editor's path), continue, next, step in, step out, pause; stopped, it
  sends each frame's function, file, line and variables (jass-vm's
  `Host::line`, `Thread::frames`), and the game's thread waits till told
  to go on. The VM waits up to 10 s for the breakpoints before it runs
  the map's code; the editor gone, the game runs on. Checked:
  `debug.test.rs` (a breakpoint, a step, the rest run, over TCP).
- **`Execute`** (`war3map.jvm`'s `ExecuteFunc("F")` and UjAPI's
  `ExecuteCode`) is the game's own `ExecuteFunc` (0x6F3D3F30) of the
  function's name: its lookup by name (0x6F45E8C0, a thread's table)
  finds a VM of ours' function first, so the function runs as the game
  runs one, a thread of its own with what the game gives it.
- **Natives** are called as `CALLNATIVE` calls them: the function the
  game registered (0x6F44EA00), cdecl, a real a pointer to it, a string
  its object in the thread's table (interned once, held), `code` made by
  the game's own of the function's bytecode address; a real back as its
  bits in EAX. After a native the thread's sleep (+0x34) and abort
  (+0x3C) flags decide: a thread that sleeps is kept whole (its frames,
  its stack) and goes on when the game runs it again. Its game thread is
  given an address before the program's bytecode to go on from (the
  base less 4 × the thread's number of ours), so no function starts
  there and a save keeps it.
- **Saving and loading.** The game saves its JASS state (0x6F44B400)
  with the program's bytecode, and a load (0x6F455250) doesn't compile
  the script again; a thread's address is saved as its distance from the
  bytecode's base (in 4-byte steps). After the game's state ours is
  written, in the same stream: `WC3J`, a version (7; 6, without the
  screen's transitions, is read too: `OLDEST`), a length, then each VM
  of ours (its id, its program's `war3map.jvm` or the script's texts, the globals and arrays, the
  threads waiting that the game still has: frames with their
  registers). A load reads it after the game's (no `WC3J` there: a save
  without ours, run by the game's VM), compiles the texts again and
  finds each VM by its id (`war3map.jvm` read and verified again). A save with ours is run by ours even under
  `WC3RUN_JASS=0` (the game's VM can't go on with our threads); the
  game itself can't load one.
- **What the game's interpreter does, kept** (its handlers read one by
  one): integers wrap; reals the game's softfloat; `==` of reals a
  difference under 0.001, `!=` their bits; a division by zero (an integer
  or a real) ends the thread; a variable read before it's set ends it;
  `not` is "not above zero"; `and`/`or` stop early; arrays of 8192, past
  them read as zero and not set; handles held by variables (set: the old
  let go, the new held, when they differ) and parameters let go when a
  function returns, locals not (the game's leak). A global's change is
  told on (TriggerRegisterVariableEvent's callback). `debug` statements
  aren't run.
- **Not the game's, on purpose or not yet**: the operations' limit
  counts our operations (close to the game's: one a value moved or
  computed); `i32::MIN / -1` wraps (the game's `idiv` faults);
  a function ending without `return` gives its type's zero (the game's
  what was last computed); a script we can't compile (vJASS left in, a
  memory hack: an array as a value, a function's name as one) runs on
  the game's VM, said in the log (an AI script too); Preload files
  (`common.j` and a `.pld`, 0x6F3B5310) run on the game's.
- **Checked**: jass-vm's tests (the VM and its verifier on programs
  made by hand) and wc3-build's (`bytecode::tests::strict`: JASS
  compiled and run, a mock of the game); in wc3-build `JASS_SCRIPTS=<common.j,
  Blizzard.j and common.ai's folder> JASS_MAPS=<war3map.j or .ai files,
  :-separated> cargo test --release real_scripts -- --nocapture` (183 maps' scripts compile: the game's
  108 and `../maps`; Edemium's memory hack and NewKa's build refused;
  `.ai` files among them compiled after `common.ai`: 199 of the game's
  206, the 7 left old campaign and demo scripts (unchecked whether the game's compiler
  takes them): a call with too few arguments, a variable or native that
  isn't there);
  `tests/maps/jass.sh <game>` (a map's script on ours and the game's
  writes the same: calls, reals, `ForGroup`, `TriggerEvaluate`,
  `ExecuteFunc`, sleeps: in a trigger's actions, an expression, a
  condition, a timer's function, `TriggerExecuteWait`, which waits for
  none); the replay `../tools/replays/win-losttemple-ai.w3g`
  with `WC3RUN_JASS=1 WC3RUN_DESYNC=1` (the map's script and four
  computers' AI, `human.ai`, `orc.ai`, `elf.ai`, `undead.ai`, on ours):
  2151 turns, every checksum the recorder's; `MODES="original jass" tests/maps/saveload.sh <game>`
  (the saveload map below on ours: saved with a thread asleep and an
  AI's, loaded from the menu, the same as the game's VM before and
  after);
  `tests/maps/execute.sh <game>` (how the game runs `ExecuteFunc`, the
  same on ours: a thread of its own, synchronous till it waits, then
  its caller goes on; it may wait wherever it's called from, `main`, a
  trigger's action, a timer's callback, though a timer's callback can't
  itself (`TriggerSleepAction` ends it); it has its caller's event
  responses, after its wait too. Its map has `[jass] vm=1` and
  `uglify=1`: ours runs its `war3map.jvm`, whose functions' names aren't
  the uglified `war3map.j`'s: `Execute`, code given to the game and run
  by it, on addresses of ours). `tests/maps/jass` and
  `tests/maps/saveload` ask for it too: their `war3map.jvm` run, and
  saved and loaded.

### The state a script leaves (`WC3RUN_STATE`)

`WC3RUN_STATE=<file.json>` (with `WC3RUN_JASS=1`, the map's `war3map.j`
on ours) writes what the map's script did in the game as jass-state's
`State` (its objects with their calls, the calls on nothing, the
globals' values, problems), the same file wc3-mcp's `jass_state` takes
as `recorded` / `with_recorded`, so the game's state and its host's
compare. `WC3RUN_STATE_SECONDS` (default 0): the game's time after
`main`. `tests/state.sh <game> <map> <out.json> [seconds]` runs it in the
background.

- How ([`src/jass/record.rs`](src/jass/record.rs), `game.rs`): our
  compile of the map's `war3map.j` gets two functions more,
  `wc3run__state` (empty) and `wc3run__wait` (`TimerStart(CreateTimer(),
  <seconds>, false, function wc3run__state)`); after `main` ours runs
  `wc3run__wait` with recording paused, and when the game runs
  `wc3run__state` the state is written and the process ends (0; 1 if the
  file couldn't be written). Each native our VM asks the game for, and
  each `ExecuteFunc`, goes to jass-state's `Recorder`, given the texts'
  declarations.
- The game waits for no key after loading (as `press_key=0`): no one's
  there.
- A map of its program alone (`war3map.jvm`, no `war3map.j`) isn't
  recorded (a warning).
- The seconds are the game's: a dialog shown in single player stops its
  time (Diablo Tristram's mode choice), and no state is written.
- `-loadfile` of a map outside the game's folder (a host's absolute
  path; the game starts only maps in its own folder, and a path with
  spaces isn't one argument): the game is given
  `Maps\wc3run-loadfile.w3x` (or `.w3m`), which is that file
  (`win::fs::alias`, as a save's long path); nothing written in the
  game's folder.

## Saving and loading

Saving and loading a game is checked against the game on Windows (the
VM of `tests/windows`, when `ssh wc3vm` answers; `tests/maps/saveload.sh`): the map `tests/maps/saveload` saves itself and
writes its state at 3 s (globals, a hashtable, an array, a unit walking, a
timer, a thread asleep across the save, the generator's next numbers,
Player 2's AI counting into its gold: `map/wc3run-saveload.ai`, the map
melee in `war3map.w3i` so a computer gets an AI);
its save loaded (in wc3-run by `-loadfile Save\\Profile1\\X.w3z`, below;
on Windows from the menu: Single Player, Load Saved Game, Load Game, the
keys S, L, L sent by `tests/windows/keys.sh`), the same 3 s write it again. Game.dll's own functions,
ours, our JASS VM (`WC3RUN_JASS=1`) and the game on Windows give the same
files (2026-12-10). What the game itself does (on Windows too): the random numbers after a load are a new seed's, a run's not the
next's; a walking unit is a ten-thousandth off where it was; `LoadGame` from
a map started by `-loadfile`, and `-loadfile` of a save, don't load.

**`-loadfile` of a save** (`src/game/load_save.rs`): the game itself
starts maps and replays (`.w3g`) from `-loadfile`, a save (`.w3z`) it
takes for a map. In wc3-run a save given so loads as from the menu,
nothing clicked: the main menu not shown (as for a map), its screens
switched to Load Saved Game (0x6f5934f0, its row 0xe), and that screen's
Load Game asked as its button asks it (its request at +0x1bc, 0x6f580d00,
a saved game, 0x200, by the path); the local provider's answer starts the
game, the screen goes on to the loading. Any save, a map's own too
(`Save\\Profile1\\CustomSaves\\<map>\\X.w3z`, its `SaveGame`'s): the game's
description of a game holds 53 characters of the path (0x36 bytes), and
a longer one is cut and not found (the menu lists only
`Save\\Profile1\\X.w3z`); such a save is given the game by a short name,
`Save\\wc3run-loadfile.w3z`, that our files take for it
(`win::fs::alias`), nothing copied. Tests load saves this way
(`saveload.sh`: where the map made it), not by keys.

The game writes only the first `SaveGame` of a game (its flag at the
JASS VM +0x3E4, set by the native, 0x6F3BBEE0): a map calling it twice has
the first file alone, on Windows too (checked on the VM, with the game's
VM and with ours). A game loaded from a save writes one again.

The game's `S2I` is MSVCR80's `atoi`: Visual C++ 2005's CRT saturates
(`2147483648`, `99999999999` are 2147483647; `-2147483649` is
-2147483648; `\v` is a space), checked by `tests/wine/atoi.c` built with
VC8's static CRT (`/MT`: the same CRT code as MSVCR80, Wine's own msvcr80
not in the way) and run under Wine; our MSVCR80 does the same.

What it found in our Windows: ReadFile and WriteFile with an OVERLAPPED
(the save is written by overlapped writes on a completion port) read and
wrote at the file pointer and told no one they were done; the game hung
after saving.



## Rendering

Direct3D 8 is drawn with **wgpu** (Metal on macOS; `win/d3d8/gpu.rs`), the
OpenGL one kept as the reference (`WC3RUN_RENDERER=gl`):

- **The fixed-function pipeline as shaders** (WGSL): one per vertex
  format (pretransformed or not, normal, colours, texture coordinate
  sets: its inputs and vertex stage generated), the states uniforms they
  branch on: D3D's lighting in view space (directional, point and spot
  lights, attenuation, range, the material's colours or the vertex's by
  `*MATERIALSOURCE`, specular with or without a local viewer), the
  texture stages' operations and arguments (the 26 of D3D8: modulate,
  blends by an alpha, dot3, multiply-add, lerp; complement and alpha
  replicate), texture transforms and coordinate generation, fog (table
  and vertex: linear, exp, exp2; else the specular's alpha), the alpha
  test as D3D's (on the 8-bit alpha).
- **Pipelines**: what wgpu fixes in one (blending, depth test and write,
  culling, colour mask, depth bias, topology, the vertex layout and
  stride) made the first time a draw needs it, then kept (18 by a game's
  first minute). Fans become lists (wgpu has none).
- **Resources on the GPU**: textures uploaded at the first draw after an
  unlock (DXT as BC, the rest as BGRA8: 16-bit, A8, L8, A8L8 converted;
  DXT decoded when the size isn't of whole blocks); static vertex and
  index buffers copied after a Lock; dynamic ones' vertices a draw uses
  streamed (the game's buffers are all dynamic: it skins on the CPU).
- **A frame is one render pass** into a texture of the window's pixels
  (the back buffer; read back for `WC3RUN_SHOT`), copied to the window
  at Present (no vsync, as before). A texture or buffer written again
  after a draw used it ends the pass first (writes are done before the
  pass's commands). Clear is a draw over its rectangles.
- **Uploads through a staging belt** (`wgpu::util::StagingBelt`): the
  stream, the uniforms and the textures' levels copied by an encoder
  submitted before the batch, from staging buffers used again;
  `queue.write_buffer`/`write_texture` made a Metal buffer a call and
  freed it (a sixth of a busy frame, with the copies into fresh pages).
  `WC3RUN_FPS=1` logs the bytes sent a present. Diablo's fights: 12 to
  30-50 frames a second with the synchronization above; what's left is
  the game's own code (a third), encoding ~1500 draws (a third) and our
  Direct3D layer (a fifth).
- **The render thread** (`win/d3d8/render.rs`; `WC3RUN_RENDER_THREAD=0`:
  all in the game's thread): the game's thread records a frame's draws
  (`gpu::draw`: their state, vertices, uniforms copied), the passes are
  encoded, submitted and shown in a thread of their own while the game
  works on its next frame. At most one frame waits: a present waits for
  the one before. Whatever else uses the queue or the picture (a shot, the
  layers view, joining's words, the surface configured again) waits for
  the thread first (`Handle::settle`); a write into a buffer or texture a
  batch may use goes with the next batch's copies (`uploads`), never by
  `queue.write_buffer`. The dungeon's bench: 22-24.6 to 26-29.3 frames a
  second in the fight, 35 to 44 before it, every turn the same.
- **Copies of models** (`game/scene.rs`, `WC3RUN_SCENE`): the scene's
  opaque and translucent lists (`Scene_DrawOpaque`,
  `Scene_DrawTranslucent`) are walked by ours, in the game's order. The
  first piece of a kind (its vertices, material, colours, layers' alphas,
  moving coordinates, stage) in a flush is drawn by the game and its draw
  kept (`d3d8::Drawn`); the rest of the kind are that draw with their own
  matrix, nothing asked of the game's device. No material is read into
  states by us, so none can be read wrong. A piece with bones is a copy
  with its bones' matrices (below). The translucent list's particles and
  others stay the game's.
  `=check`: the game draws all, each copy ours would make compared with
  it (pipeline, textures, uniforms, lights, every vertex), and the
  translucent's order with its `qsort`'s: 486,000 opaque copies and 96,000
  translucent ones on the dungeon, Lost Temple and Harrow, then those with
  bones (527,000 and 91,000 with them), all the same (a
  matrix put wrong on purpose: every one caught). Copies are 51 to 84% of
  the opaque pieces, half of the translucent ones; the dungeon's fight 27
  to 30.5 frames a second, 1.2 MB of vertices a present less.
- **Bones by the GPU** (`win/d3d8/skin.rs`, `WC3RUN_SKIN`): the game
  multiplies each vertex by its bone's matrix on the CPU every frame
  (`GxD3d_FillVertices`; one bone a vertex, a group's bones mixed in one
  matrix before). Ours copies the mesh as the model has it to the GPU
  once, the bone's number after each vertex, and a draw brings the
  matrices alone: a uniform block of 256 at most (12 KB: GL has room for
  it too), moved in the vertex shader, in the shadows' too. A mesh is
  known by its contents (hashed once a frame), so a model unloaded and
  another in its memory can't be mixed up. The vertices aren't written in
  the game's buffer at all: what stands for them ends when a *vertex*
  buffer is locked again (the indices' is locked between the vertices and
  the draw: ending it there drew what was never written, seen only in the
  picture, the data's check all right). The layers view keeps the CPU's.
  `=check`: every vertex the shader would make compared with the CPU's:
  12.9 million on the dungeon, Lost Temple and Harrow, all the same. By
  itself it's little: 28.3 to 29.4 frames a second in the dungeon's fight
  (three runs each, near their spread), 250 KB of vertices a present less.
  What it's for: a unit's pose is now its matrices alone (*Smooth between
  the game's steps*, below).
- **Smooth between the game's steps** (`game/smooth.rs`,
  `WC3RUN_SMOOTH=0` off): the game moves its models in steps of 25 ms
  (its clock, `Clock_Of`'s, at [0x6FAB73D8]+0x54, and every pose with it),
  the camera by the real time. Each piece of the world is drawn between
  its last two steps, a step late; the time shown goes with the real one,
  held between those two (nothing guessed), at a replay's speed too. The
  matrices are put in the scene's table for the flush and taken out after:
  the game reads that table too (what's under the cursor, the platforms).
  `=log`, of what moves, how often it stood still from one frame to the
  next: Lost Temple and Harrow at ~120 frames a second 65% and 65 to 67%,
  now 1% and none; the dungeon at 35 to 55, 2.5 to 12%, now 0.2%. The
  frame rate the same, the replays' turns the same.
- **One picture on every backend** (Metal, Vulkan, DX12, GL/GLES:
  `WGPU_BACKEND=gl` etc. picks one): the depth buffer is read by the
  occlusion, its blur and the water's reflections as an unfilterable
  float texture (`texture_2d<f32>`, `textureLoad(...).r`), never as a
  `texture_depth_2d`: naga's GLSL makes that a `sampler2DShadow`, no
  `texelFetch` (on GL a black screen: every pipeline reading it invalid).
  Checked on the Linux VM's GL (virgl) and Vulkan (llvmpipe).
- **Better than the game asked**: the back buffer multisampled
  (`WC3RUN_MSAA`, 4 by default; resolved at each pass's end), textures
  filtered linearly anisotropic (`WC3RUN_ANISO`, 16 by default; their
  mipmaps linear then). The picture is the window's pixels (Retina's
  2880x2160 for 1440x1080 points), not the game's.
- **Shadows of the sun** (`WC3RUN_SHADOWS=0`: the game's): a frame's
  draws are recorded, then a shadow map (4096x4096) drawn first from the
  sun, the game's first directional light, over what the world's camera
  sees of the ground (its frustum cut at the ground's lowest and highest
  heights, the casters up to 3000 above; its pixels on a grid so it stays
  still as the camera moves). What the world's camera draws lit receives
  (the sun's part of its vertex lighting kept apart and taken away where
  the map, compared at 9 filtered places, says so), what writes depth
  casts (leaves' alpha test kept): buildings, trees, units, the ground's
  hills. `WC3RUN_SHADOW_STRENGTH` (0.5 by default) is how much of the
  sun a shadow takes: the game's ambient light is weak, all of it makes
  them near black; half makes the ground about 60% as bright, as the
  game's own. Those are off: the units' round ones by the game's option
  (`unitshadows` 0), the buildings', trees' and the map's `.shd` taken
  out of the fog of war's textures (16x16 over the ground, both in one: a
  texel the fog's black plus the shadows' blue-black, 0x0C0C18 at 0x82
  alpha where whole; the alpha that goes with its blue removed). ~8% of
  the frame rate (Lost Temple: 144 to 133).
- **Shadows of the lamps, where there's no sun** (`WC3RUN_LAMP_SHADOWS=0`:
  none): the sun is a light in the map's day and night models
  (`SetDayNightModels`), so a map that sets them to "" (The Castle) or to
  ones without a light has none, and is lit by its point lights alone. The
  sun's shadow map, unused then, is an atlas: the 8 lamps nearest to what
  the camera looks at (`lights.rs`), the 6 faces of a cube each, tiles of
  512, drawn from the casters each lamp reaches (by their balls: a
  draw's vertices' box; not the lamp's own model, around it, nor big
  pieces of the ground, on which lamps stand). Those lamps' light is
  all the pixel's (`lamp_lights`), a shadow's strength 1.7 times the
  sun's; the farthest fade out before another takes their place. Not the
  `.shd` nor the units' round ones instead, and no sun made up: it would
  light a map meant to be dark (user, 2026-12-24).
- **The same light in a menu** (`WC3RUN_MENU_LIGHT=1`: the game's): a
  paused game (a menu open, the window without the focus: the world's
  frame +0x31c) has its sun taken away by the game, light preset 3 (grey
  ambient 0.37, no sun) for every stage (`World_DrawStage`'s last
  argument): a night map turns brown and loses its shadows. The stages
  are drawn as if not in a menu (`src/game/stages.rs`); the menu's
  darkening stays.
- **Sharper** (`WC3RUN_SHARPEN`, 0 to 1, 0.5 by default; 0 off): the
  frame copied to the window through AMD's contrast adaptive sharpening
  (FidelityFX CAS): the game's textures are small (a ground tile 128
  pixels) and drawn at the window's pixels, each texel over several,
  filtered smooth; CAS gives the low-contrast edges back and leaves the
  high ones (no rings). Not in `WC3RUN_SHOT` (the back buffer's).
- **Textures in 32 bits** (`texcolordepth` 32 in the registry): left to
  itself the game uploads most in 16 (R5G6B5, A1R5G5B5, A4R4G4B4),
  their sizes the same either way (`WC3RUN_TEXLOG=1`: each upload).
  `WC3RUN_VIDEO=texquality=2,miplevel=0`: any of the game's video options
  as if the user had set them.
- **D3D's pixel centres**: on integers, wgpu's on halves: pretransformed
  vertices half a pixel right and down, transformed ones too (by their
  clip position, Wine's `posFixup`), so text and the UI fall on pixels
  as on Windows.

Checked: the menus, a game's loading screen and a replay look the same
as with OpenGL (a building's crop the same to the eye; frames a second
the same, ~185); a Windows replay plays the same turn by turn with every
replacement shadowed. `WC3RUN_FPS=1` also logs draws and batches a frame,
`WC3RUN_WGSL=1` the shaders.

`WC3RUN_DRAWDUMP=<frame>` logs that frame's draws (their states,
textures, lights, material, matrices).

**The layers view** (`WC3RUN_LAYERS=1`, `win/d3d8/layers.rs`): a second
window where each frame's interface is taken apart, as a browser's 3D
view of a page was. From the interface's first draw (pretransformed
vertices, or an orthographic projection: the game's frames and text are
drawn so; its glue's animated parts and the cursor are models by a
perspective) every draw is a layer in the order drawn, its triangles in
the game's pixels (read from the game's memory, transformed by the
draw's matrices and viewport on the CPU), its texture the renderer's own
on the GPU, its blending the game's; under them the world as it was
before the first (the back buffer copied there). The game's window is
drawn as before. The camera turns round the world's picture's middle
(the base, fixed: the layers stacked over it, however many there are,
don't move it). Drag on the selected frame (the editor there,
`WC3RUN_INSPECT`, the frame with points; one not selected is never
moved: a click selects it first) moves it in its layer's plane, the point under
the pointer staying under it: each of its points moved as much (what
it's set to kept), made at each present, the editor told when it's let
go (`dragged`, its points before and after). The selected
frame (laid out, with points) is outlined, handles at its corners and
its sides' middles, on its topmost layer: a corner dragged resizes it,
the corner across kept (a side or its edge dragged: that edge alone;
each edge moved snapping to the other shown frames' edges and middles
and the screen's within 0.005, the line shown while it's held): each point moved
as much as its place on the frame did, its size (where it has one of its
own, not 0) the new rectangle's. Drag
elsewhere turns it, the wheel comes nearer, `[` `]` the
layers' spacing, R as it was, F frozen (the last frame stays while the
game goes on). Its window taking the focus doesn't put the game in the
background. With `WC3RUN_SHOT` its picture is written beside the game's
(`<name>.layers.bmp`). The main menu: 108 layers; a melee game's start:
51.

Each layer knows the game's frame that drew it (`src/game/drawers.rs`,
probes on Game.dll's own drawing): a simple frame's regions and strings
(the CSimpleTop's batches: what each frame adds to a batch as it's filled
again, known by the regions' vertices and the strings, since the batch is
sorted after; the drawn item or string then says whose), a CFrame's
models (its Render's own calls, before its children). All 108 of the
menu's draws and 51 of a game's are a frame's. A click in the window
picks the nearest layer under it: its frame's draws lit, its name in the
window's title and the log, from the game's tables of named frames (what
`BlzGetFrameByName` finds); one with no name by its nearest named
ancestor and the way down (`SinglePlayerButton > #0`). Tests click and
drag there through the editor's connection (`inspector::Gesture`:
`{"cmd":"gesture","id":<frame>}` a click, `"by":[dx,dy]` a drag,
`"handle":"RIGHT"` a resize by it once the frame's selected): the place
in the window is found by the frame, hidden too (`WC3RUN_BACKGROUND`).
The game itself is pressed and seen the same way: `{"cmd":"mouse","do":
"click","at":[x,y]}`, `{"cmd":"key","key":"0x1B"}`, `{"cmd":"shot",
"path"}` (what `WC3RUN_SCRIPT`'s steps do). The editor's told where the
game is as it changes (`{"event":"state"}`: `menu`, `loading`, `game`).
With `WC3RUN_SHOT` the frames drawn are logged.

The frame tree (`src/game/inspector.rs`): every frame the game has, a
parent before its children: the named ones, each CFrame's parent (+0x20)
up to the top and children (+0x1C) down, each CSimpleTop's frames
(+0x194, by stratum) and a simple frame's parent (+0x6C); each one's
class by its RTTI (`CGlueTextButtonWar3`), rectangle (its CLayoutFrame's
+0x44..+0x50: bottom, left, top, right, in 0.8 × 0.6) and whether it's
shown. The origin frames and every simple frame's children (+0x120) are
in it too, shown or not (the command card's and the items' buttons have
no names), an origin frame with what `BlzGetOriginFrame` finds it by
(`origin`: the kind's constant, the index), and each child with the
number `BlzFrameGetChild` finds it by (`child`; a region has none). A frame with no name is said
as its nearest named ancestor's way down. `WC3RUN_INSPECT=<port>` gives it to the editor (VS Code's "WC3
Frames", listening on 127.0.0.1 at that port, as `WC3RUN_DEBUG`): the
tree when it changed (looked at twice a second), a frame clicked in the
layers view; from the editor, a frame selected, lit in the layers view
with its children's draws, and changes (`set`: the points cleared and
set again, the size, shown or hidden, the text) made at the next present
by the game's own functions (`SetPoint`, `SetAbsPoint`, `SetWidth`,
`SetHeight`, CLayer's and CSimpleFrame's Show and Hide, CTextFrame's
SetText +0x611D40, CSimpleFontString's +0x60CA10; the text in a buffer
of ours, copied by them; a CSimpleTexture's SetTexture +0x60E090, a
CBackdropFrame's textures set by +0x61F630 after the game's loader
+0x4E3BE0 (with a CStatus of ours) found the file: a missing one
refused, not drawn green; a CSpriteFrame's model by its +0x60F360 (the
file, -1, 0, as the game calls it) after Storm's SFileOpenFileEx found it
or its .mdx: a missing one refused, not left empty), answered, the tree sent again then and after
the next frame (laid out). Each frame's points (`SetPoint`: its
CLayoutFrame's +8, a CFramePointRelative or CFramePointAbsolute each),
a simple frame's regions as its children (its lists by draw layer at
+0xDC: CSimpleTexture, CSimpleFontString, their points too), the
textures (a CSimpleTexture's +0x8C, a CBackdropFrame's background
+0x178 and edge +0x17C; a CBlpTexture's file at +0x20). The main menu:
86 frames; a melee game: about 1080 (with the dialogs and regions), the
console's tiles (`HumanUITile01.blp` ...) with FDF's points. The text
(a CTextFrame's +0x1E8, a CSimpleFontString's +0x9C and its FDF name
+0x84; UTF-8, the game's `|c` colours kept) and a CSpriteFrame's model
(its handle's entry at +0x178, the CSpriteUber there, its model +0x30,
the file at +0x14): the menu's buttons' text, `MainMenu3D_exp.mdl`,
`WarCraftIIILogo_exp.mdl`; a game's gold, `Alliances`, `HeroLevel.mdl`.
Not yet: the models of the other classes (the portrait, the time of
day).

### Next

**The whole drawing in Rust, on the GPU** (the user's aim, 2026-12-25).
Where the bridge's fight goes now (2026-12-25, `PROFILE=50`, of the
game's thread before the render thread): the game's code 62% (drawing the
world: 15%; bones, heights, orders, the rest: 38%; scripts: 7%), our
recording 9.6% (4.4 ms, ~1000 draws), encoding and showing 11.7% (5.7 ms).
Measured there, a frame of ~1040 draws (counted 2026-12-25, one in 200):

- 76 to 101 have bones; ~850 of the world's are still meshes, each
  written again every frame though 1 or 2 a frame are new to the GPU:
  skinning by itself is little (0.6%), meshes kept on the GPU are nearly
  all of what's streamed;
- the opaque still ones are 353 draws of 40 different (mesh, coordinates,
  textures, states): instanced, a ninth. The blended ones (485) must keep
  their order: only neighbours join (of all the still ones 342 are the
  same as the one before);
- on Lost Temple: ~385 draws, 130 opaque still of 47 to 53 different.

Fewer wgpu draws alone give no frames now: encoding them is the render
thread's (5 ms of a frame's 35), the GPU isn't what's waited for. The
game's thread gains only where the game's own walk over each draw (its
states, `settle`, `fill`, `gpu::draw`: a quarter of the frame) isn't made.
So in order:

1. done: the render thread (above);
2. done: `gpu::draw` cheaper: with every light on, `snap` 8% of a busy
   frame to 1.9, all of `draw` 12.3 to 7.1 ("What a draw takes" below).
   Left of `snap`: half is the lights' block made anew where the game sets
   other lights (a cell of its own a thing);
3. `Scene_DrawOpaque` ours: done for copies, with bones and without
   (above). Left: the copies one instanced draw (for the GPU and the
   render thread);
4. `Scene_DrawTranslucent` the same: done for its models' pieces. They are
   only a fifth to a third of it: the rest is particles and ribbons, so
   the next gain there is 5;
5. done: the particles' quads ("The particles" below), 6 to 7% of the
   frame to 0.6. Not made in the vertex shader: what's left to win is under
   that 0.6%, for a second way through every pass (shadows, reflections).
   Ribbons need nothing: 0.02%;
6. done: `Lights_Near` ("The lights near a thing" below), 2.9% to 1.7.
   What's left of it is mostly telling the device its 8 lights: not told
   where every light is ours already would win that;
7. done: the bones' animation (8% of the frame to about 2: "The bones"
   below). Worker threads for it aren't worth it any more: 2% at most to
   win, and what's attached and the heights must wait for it;
8. the ground, its water and the fog of war as buffers of our own.

**Smoother than the game's steps**: the models are (above). Left:

- the health bars (stage 15, the interface's: `CPreselectUI`,
  `CStatBar`), selection circles, particles are where the game has them,
  at most a step ahead of their unit, so over a smooth one they tremble:
  to be moved by as much as their unit is (where the bars are put isn't
  found yet: not in `CStatBar`'s own functions +0x3647a0, +0x364a50);
- the scene drawn from a snapshot in a thread of its own, at a rate of its
  own. Nothing of it is written back: the game's state can't tell.

What isn't drawing (scripts, orders, paths) stays the frame's floor.

**A busy dungeon's frames (Diablo III beta), where it stands on
2026-12-15.** The bench: `tests/bench.sh <the game's folder>
../tools/replays/ours-diablo-dungeon.w3g` (out of sight; `PROFILE=50`:
where the time goes, by `tools/profile.py`). Its map,
`ours-diablo-dungeon.w3x` beside the replay, is put in the game's folder
as `Maps\Test\WorldEditTestMap.w3x` first: another build isn't the
replay's. `../tools` is in no repo: both files are only on the disk.

Done, the fight on the bridge (its end, the window shown), every one of
the 1631 turns the recorder's each time:

| | frames a second |
|---|---|
| before | 23.5 |
| heights over platforms (hero choice 18 to 40) | 26 |
| a JASS thread's registers | 28 |
| `movsd`, `stosd` compiled by the JIT | 29 |
| what a draw sets, and its vertices | 33.5 |

Left, by its share of the frame now (no single thing is big any more; the
game's own code emulated is 67 to 69% of it, over a thousand functions):

1. done: the bones' animation, some 8% ("The bones" below);
2. the scripts, some 10 to 13% with the natives they call: which of the
   map's triggers cost the most isn't known yet;
3. our drawing: the present 8 to 10%, recording the draws 7 to 8%
   ("Fewer state changes a draw" below);
4. the heights over platforms, 7% to 2 (below); what's left is the
   spheres' reads, model by model: a grid over the list would win 1%;
5. done: the lights near a thing, the particles' quads (below);
6. a search in grid cells (+0x4a8240) 1.5%, a group's enumeration
   (+0x3e7610) 1%: the game's state, to the bit.

- **Heights over platforms** (`src/game/platforms.rs`;
  `WC3RUN_PLATFORMS=0`: the game's own; `=check`: both, what differs
  logged). Each height the game asks for with bridges (+0x0126f0) tries
  every walkable model of the map, one list with no grid. Diablo III
  beta's floors are such models: 164 of them, 318 heights a frame on its
  hero choice, 52,000 spheres tried, 40% of the frame in x87 code. The
  sphere's test is ours now, the game's triangles' only for a model met:
  18 to 40 frames a second there; 160,000 walks checked, none differ (510
  met a model), and a fight on a bridge (the bench below) every turn the
  same. `WC3RUN_FPS=1` logs the heights and the models tried a
  frame. Then (2026-12-26) the first height of each frame was found to
  place all of them anew (the game takes the mark off once a frame,
  `Platforms_Unplace`), those out of sight too, 1 ms a frame: a model the
  segment is far from is left unplaced now, as on a map where nothing
  asks. And the triangles are ours (`src/game/triangles.rs`;
  `WC3RUN_TRIANGLES=0`, `=check`), for what's under the cursor too. 7.1%
  of a busy frame to 2.1; the placing didn't move elsewhere (the
  animation's functions fell by as much). Checked in the dungeon: 140,000
  walks (25,000 met a model) and 310,000 models' triangles (89,000 met),
  then 130,000 more, half of them as the cursor asks, none differ; every
  turn the same. Frames a second: within the runs' noise (5%). A map that
  still has too many: a grid over the list is next.
- **The bones** (`src/game/bones.rs`; `WC3RUN_BONES=0`: the game's own;
  `=check`: each node by both, compared): a model's tree of nodes
  (`Model_AnimateBones`), its tracks, quaternions and matrices. To the
  bit, since the heights over platforms and what's attached read them. The
  game's FPU is at 53 bits, not 24 (`D3DCREATE_FPU_PRESERVE`): `f64`
  between, `f32` only where the game stores one; taken for 24 bits first,
  ours never ran (it asks the control word, else the game's code). Still
  the game's, called on the same stack of matrices: billboards, turns a
  script gives, what lights, emitters and attachments do with their
  matrix. Checked 2026-12-26: 4.8 million nodes of the dungeon, 2.8 to 3.2
  million of each of four melee replays (Lost Temple, Harrow, Duskwood,
  Plunder Isle), none differ, every turn the recorder's. 8% of the frame
  to 2 to 2.5%; frames a second in the dungeon by turns with the game's
  own, the computer not idle: 32 to 37 against 30 to 35.
- **The particles** (`src/game/particles.rs`; `WC3RUN_PARTICLES=0`: the
  game's own; `=check`: both, compared): `Particles_Fill`, an emitter's
  quads written where the game locked its vertices, sorted by the game's own
  heap. Checked 2026-12-26: 3.9 million particles of the dungeon, 0.16 and
  0.22 million of Lost Temple and Booty Bay, 5000 emitters made up (turning
  ones, which no replay had): every vertex the same. `tools/share.py` gives
  a part's share of a profile.
- **What a draw takes** (`snap` in `src/win/d3d8/gpu.rs`;
  `WC3RUN_SNAP=check`: what's kept compared with it made again): what
  lights it (`Lit`) kept till a light, the view or the batch is another
  (`Dev::lit_by`); the unlit ones between ask nothing. The grid of the
  world's lights (3.6% of the frame) is made by the render thread, which
  has the time (`lights::Around`), with no vector a cell. 2026-12-26: 300,000
  draws of the dungeon, 0 differ; two pictures of the same fight look the
  same. Four pairs of runs in turn: 0 to 13% more frames a second, about 5
  on average; melee maps no different. The game's thread is still what
  holds the frame (96% busy, 0.2% waiting for the render thread, itself a
  fifth busy): moving work to that thread pays.
- **The lights near a thing** (`src/game/near.rs`; `WC3RUN_NEAR=0`: the
  game's own; `=check`: both, compared): `Lights_Near`, the choice of a
  cell's strongest, once a frame each; the cells' table and lists stay the
  game's. 60,000 cells of the dungeon, up to 57 lights each: the same
  lights in the same order, the same strengths.
- **A JASS thread's registers** (`src/game/registers.rs`;
  `WC3RUN_REGISTERS=0`: the game's own): each run of a script's code made
  and ended 256 registers one by one (+0x4549e0, by the C runtime's
  vector loops), which our VM never uses. Made in one go now, ended with
  the game's code only where something was put in: a fight in Diablo III
  beta 25 to 27 frames a second. (Measure with `WC3RUN_BACKGROUND=1` or
  `WC3RUN_ACTIVE=1`: else a game out of focus is paused, and its profile
  isn't the game's.)
- **What a draw sets, and its vertices** (`src/game/device.rs`;
  `WC3RUN_DEVICE=0`: the game's code): some thirty states looked up a draw
  in the game's own tables, the vertices written one by one with their
  bones' matrices. Both ours now: the dungeon bench 29 to 33.5 frames a
  second, every turn the same. With it `movsd` and `stosd` (`rep` too)
  are compiled by the JIT, not handed to the interpreter (`tests/forms.rs`
  with `WC3_FORMS_JIT=1`: as the processor), 28 to 29.
- **Fewer state changes a draw** (a third of a busy frame is encoding
  ~1500 draws: Diablo's fights). In order, measured on the same fight
  after each. The bench: the Lost Temple replay
  (`tools/replays/win-losttemple-ai.w3g`) with Auto Camera on and the
  speed at 3X by `WC3RUN_SCRIPT` (`2000:move 2563 1973;2002:click 2563
  1973;2010:move 2405 2074;2012:click 2405 2074;2020:click 2405 2074`:
  back buffer pixels at Retina), `WC3RUN_FPS=1 WC3RUN_DESYNC=1`, 160 s:
  the fights at the middle, 300 to 520 draws a frame; `WC3RUN_FPS` logs
  the milliseconds a present spends recording draws (`draw`) and
  encoding and submitting them (`submit`). Before: 3.09 µs a draw
  recording, 4.60 encoding (61 frames a second). Where it goes (macOS's
  `sample`): wgpu's `CommandEncoder::finish` and `Queue::submit` (its
  validation and the Metal encoding are there, not in `set_*`), and in
  recording the device's state taken (`snap`: render states read ~60
  times a draw) and the objects found by their address.
  1. done: nothing set again that's set already (`Bound`: a pass's
     pipeline, bind groups and their offsets, vertex and index buffers,
     viewport set only when they change); the stream bound once at 0, a
     draw's vertices put at a multiple of their stride (`put_vertices`)
     and found by its first or base vertex, its streamed indices by its
     first index: encoding 4.60 to 3.68 µs a draw;
  2. done: bind groups kept (a texture, its sampler, the uniforms'
     layout: made once, found by key), not made again a draw; nothing
     hashed by SipHash a draw: the objects, textures, buffers, pipelines
     and bind groups by FxHash (`FastMap`), the render states an array
     of 256 with their defaults, the lights ordered (no sort a draw):
     recording 3.53 to 2.36 µs a draw. Together 7.7 to 6.0 µs a draw, 61
     to 64 frames a second, every turn the same;
  3. tried, not kept: draws merged. The game skins its models on the
     CPU, so a model's copies in a row have the same state, uniforms
     too (the world matrix: identity); a quarter of the bench's draws
     (~100 of ~420) could join the one before. But each copy's vertices
     are its own, streamed apart: one draw of two needs the second's
     indices rebased (read, the base added, written 32-bit), and that
     costs more than the draw it saves: 5.6 to 5.9 µs a draw. Merged
     without rebasing (vertices or indices that simply follow): none.
     After the steps: 5.5 µs a draw (recording 1.9, encoding 3.6; no
     allocation a draw: the vertex layout an array, the last uniform
     block compared where it was put, the settings read once), 61 to 66
     frames a second. Most of what's left is wgpu's own (`finish`,
     `submit`: its validation, Metal's encoding).
- **Cmd+Q in a game crashed** (done; SIGSEGV at 0x6bf on the main
  thread, in the guest; crash.rs printed nothing). AppKit's quit
  (`terminate:`, winit's default menu) `exit`s the process at once,
  mid-frame, the game's threads running: not seen again in 4 tries, but
  never clean. Now quitting the app (Cmd+Q, the Dock's Quit, a quit Apple
  event) closes the game's window instead (winit's delegate given
  `applicationShouldTerminate:`, cancelling; WM_CLOSE posted): the game
  does as on Windows, in a game asking "Are you sure you want to exit?",
  in the menus leaving (`exit(0)`). Closing the window in a game had
  stopped the run: `GetWindowPlacement` (asked as it leaves) was
  missing. `WC3RUN_SCRIPT`'s `close` closes the window.
- **Each draw's stage** (done; `game::stages`, `WC3RUN_DRAWDUMP` says
  it): the game draws the world a stage at a time (+0x395620, the stage
  its first argument, as RenderEdge found: 0 sky, 1 ground, 2 fog of war,
  3 and 4 the ground's and water's shadows, 6 weather, 7 selection
  circles, 9 footprints, 10 doodads, 11 units, 13 destructibles, 14
  water, 18 buildings, 19 ubersplats, 20 lightning, 21 floating text).
  Only the sky, the ground and the fog of war are drawn there; the rest
  put models in the scene's two lists (opaque, translucent), drawn when
  it's flushed (+0x50b570, twice a frame: after 0, 1, 13 and after the
  rest). Each stage's entries are known by their places in the lists
  (what it added), the flush's two loops probed for the entry they draw.
  Outside the stages: the interface, the portrait.
- **Ambient occlusion** (done; `WC3RUN_SSAO=0` or the map's say
  off; `WC3RUN_SSAO_RADIUS`, 96 world units, and
  `WC3RUN_SSAO_STRENGTH`, 3, to try others). The sky's light (all but
  the sun's: the colour the shadows already have without it, `dn`)
  taken from where the world's things close a place in: the ground, the
  doodads, units, destructibles and buildings (their stages, opaque)
  read it. Made from the camera's depth the reflections have (the frame's
  casters drawn again, half size, before the batch; now also when no
  water is there), each place in the world again by the camera's inverse,
  its normal from its nearer neighbours, 12 samples on a disc of the
  reach around it turned by a noise, how much of the half space over it
  they close; at a quarter of the picture, then blurred 3x3 up to half
  weighted by the distance from the camera (edges kept). About 1.5 ms a
  frame at Retina (Wild Forest's lake: 77 FPS without, 69 with; at half
  the picture it was 3.4 ms). RenderEdge's (a D3D8-to-9 renderer for
  1.26a) is the same idea.
- **Models at the screen's edges** (done; `src/game/view.rs`): the game
  drops a model, and its shadow, by its sphere against the picture's six
  planes (+0x7b7510, the sphere +0x509260: its current sequence's, from
  the model's extents). So the shadows of trees beside the picture weren't
  in it (seen on HillsOfGlory's start: the left edge's), and a model whose
  sequence's extents are too small popped (Hive's answer: recalculate the
  model's extents; ours: never change models). Ours: the sphere of every
  sequence's and the model's together, and with our shadows a capsule
  from it along the sun (the last frame's) as far as a shadow its height
  reaches the ground. The same picture as nothing culled, the same frames
  a second. The widgets' rectangle of the ground seen (+0x38e920) is wide:
  widened by 2000, nothing more drawn. The camera is each player's own:
  nothing of the game's state.
- **Point and spot lights by the pixel** (done; `WC3RUN_PIXEL_LIGHTS=0`
  lights them by the vertex, as the game does). The game lights by the
  vertex (D3D8's fixed function): a light near big triangles (a floor, a
  bridge) made a patch of their shape, not a pool. Diablo's hero's red
  light and its lanterns are point lights (3 or 4 a draw, `SetLight`
  type 1); a scene of a melee map's lit buildings (the orcs' halls, the
  gnolls' huts, whose models have `LITE`) has none set, only the sun or
  moon. For a world draw lit with a point or spot light, the vertex
  leaves them out of its sum (their specular kept) and hands on its
  place, normal and material's diffuse and ambient colours; the pixel
  adds their diffuse and ambient as D3D8 computes them (range,
  attenuation, the spot's cone), to the colours with and without the sun
  (the shadows, the occlusion after it as before). Adding to what was
  clamped is the same as clamping the sum: every term is positive.
- **Every light of the world** (done; `src/win/d3d8/lights.rs`;
  `WC3RUN_ALL_LIGHTS=0`: as many as the game sets; the launcher's "Every
  light source at once"). The game lights each piece of the ground and
  each model by a few lights only: `Lights_Near` (+0x7b5f20) takes the
  strongest at the middle of a cell 1024 a side, the sun one of them, 8,
  4 or 1 by the "Lights" option (+0x7b4400; 4 with nothing kept in the
  registry). Diablo's coffin room has 38 lights: each thing had 3 of
  them, the candles nearer than a crystal were dark, and what's lit
  changed at the cells' edges. Ours: the game's list (+0xadbf58 how
  many, +0xadbf5c them) read once a batch, its point lights put in two
  grids around the camera (a texture of their numbers, a uniform buffer
  of them; 255 in all, the strongest there first): cells 256 a side with
  all that reach them (64 at most), cells 128 with those within 300 (32).
  Each light is split smoothly by the distance: the near part is the
  pixel's, the rest, which changes slowly, the vertex's; the sum is the
  game's falloff (1 + 0.0005 d²), fading to nothing where the light is
  under 2/255, so nothing shows at a cell's edge. Only for a draw whose
  point lights set are the list's (a portrait has its own), and with the
  lights by the pixel on; the specular is still the set ones', by the
  vertex. If the set ones left the sun out, it's put back. The game's
  list is only read: nothing of its state changes (the dungeon's replay:
  every turn the same). The GPU's time (`WC3RUN_GPU_TIME=1` with
  `WC3RUN_FPS=1`: each batch waited for; a Radeon 5500 XT, 2880x2160,
  MSAA 4): the coffin room 12 ms, 16.5 with every light (30 with all by
  the pixel), the bridge's fight 17.2 and 20.9.
- **Alpha to coverage** (done; `WC3RUN_A2C=0` cuts as the game does,
  off without MSAA). The alpha test cuts leaves, grass, fences, a
  unit's cape at a pixel's centre, and MSAA, which smooths a triangle's
  edges, can't smooth that cut: trees had stairs where they meet the
  ground. A world draw tested to pass alpha at or above a high
  reference (the models' layers: 192; the ground's 4 are left), not
  blended or blended by its alpha with depth written, gets its alpha as
  the pixel's coverage instead (`alpha_to_coverage`, its blending off):
  the shader makes it `(a - ref) / fwidth(a) + 0.5`, the edge a pixel
  wide, so the inside stays solid and the edge covers 0 to 4 samples.
  No pass of its own; the pipeline key has it (`a2c`, `u.ex.x & 16`).
- **Contact shadows** (done; with our shadows; `WC3RUN_CONTACT=0` or the
  map's say off; how far they look, 8 to 64 world units, 32 by
  default, `WC3RUN_CONTACT_LENGTH`): the sun's light (what the shadow map
  left) taken where a short way towards the sun is closed: a unit's feet,
  the grass, the stones' bases, what the shadow map is too coarse for. In
  the occlusion's blur pass (half the picture: its green): from the place
  lifted 3 units off its surface (its normal from its neighbours; faces
  turned from the sun skipped), 8 steps towards the sun begun at a noise,
  the clip's coordinates interpolated between the ray's projected ends
  (no matrix a step); the first point behind what's drawn by more than
  two of the depth's texels and less than 32 units shades it, less the
  further; by the shadows' strength. The world's draws read both
  channels in one bilinear sample (four loads a fragment cost 1 ms: the
  trees' leaves are many layers). About 0.9 ms a frame at Retina; little
  at night (the moon's light is little of it), most around a day's units.
- **Reflections on the game's water** (done; `WC3RUN_REFLECTIONS=0` or
  the map's say turn them off). The game's water
  (1.26a; `WC3RUN_DRAWDUMP=<frame>` names each draw's place): a run of
  draws of one 128x128 texture (`Water00` to `44`), FVF 0x152, blended
  (its alpha over what's there), no depth written, the water stage's
  (`game::stages`). It's drawn as the game draws it (`ffp`),
  and over it (`fs_water`) what it mirrors, found on the screen: from the
  water along the reflected ray, steps growing, the first place behind
  what was drawn (the depth from the camera: the frame's casters drawn
  again, half size, with the shadows' pipelines, before the batch), its
  colour from the last batch with water (`scene`, copied at its end: one
  frame late, unseen; the world's place in it the draw's viewport, above
  the interface's bar, not the whole window: without it the reflections
  slid down from what they mirror and took the bar's text). A hit is no
  further behind what was drawn than a thing's thickness (else the ray
  passed behind it, a ship smeared down the water, and goes on).
  Ripples bend the ray (a seamless tile of sharp
  waves made once, two layers moving apart); Fresnel says how much.
  About 2 ms a frame at Retina (Wild Forest: 95 FPS without, 75 to 82
  with). The game's camera looks down at 56 degrees: the reflected rays
  rise as steeply, and the water mirrors only what's tall and near its
  edge; a low camera (cinematics) shows them whole.
  Tried and dropped (a water of our own instead of the game's): soft
  noise for ripples reads as mist; clear water shows the maps' bottoms,
  never made to be seen; refraction needs the frame split at the water,
  ~6 ms with 4x MSAA (the multisampled picture stored and loaded again);
  reading the multisampled depth costs a third of the frame (Metal
  unpacks it), hence the casters drawn again for the depth.

## Status: plan

In order:

1. **Replays recorded on Windows** under the emulator — done: every one
   of `tools/replays` turn for turn the same (eight Windows AI games of
   698 to 2169 turns, the Wine game's 1591, ours 169; 16,502 turns, none
   different).
2. **The emulator by default** (no `WC3RUN_CPU=emu`): it's near the game's
   own speed now (the menu 112 frames a second).
3. **Windows and Linux builds** (the CPU layer's stage 4): what the
   emulator was made for; Windows tested in the VM. Under way: both
   build, a Windows replay plays turn for turn the same on Windows, the
   system's fonts are read in Rust on every system; next CI.
4. **wc3-launcher** (a repository of its own): a program with each
   system's own interface (AppKit, Win32, GTK) where the game's folder
   is set, wc3-run started, and the game's lobby is: the games hosted
   on the WarRaft site (website-rs) listed and joined, a game hosted
   there. The lobby is the site's; the launcher shows it and starts the
   game for it.
   Under way ([WarRaft/wc3-launcher](https://github.com/WarRaft/wc3-launcher)):
   the game's folder chosen and checked (1.26a), Play starting wc3-run,
   AppKit, Win32 and GTK 4; the lobby: the site's games listed, joined
   and hosted, the host bot ([wc3-host](https://github.com/WarRaft/wc3-host))
   in the site's binary, the game's TCP carried by the launcher over a
   WebSocket. Two games of wc3-run played one through warraft.org;
   next between machines.
5. **Fewer state changes a draw** (Rendering, Next): busy fights.
6. Then the JASS VM in wc3-run (a sandbox against memory hacks) and our
   own host bot; later our own language on it.
7. **Without Storm.dll**: the steps in "Without Storm.dll: the steps"
   (SMem first, then SFileOpenArchive whole).

