# The CPU and exceptions

How the guest's 32-bit x86 code runs: the layers over it, the emulator every
system uses, the native reference it's checked against (`compat32`), and
Windows' exceptions. Each source file's `//!` comment has its own details.

## Layers

| Layer | What | Sees the guest through |
|---|---|---|
| `cpu` | runs the guest's x86 code | the trait `Cpu` |
| `mem` | the guest's memory: guest address `a` is host address `a` | `u32` addresses |
| `pe` | a PE image's headers | bytes |
| `loader` | the game's modules mapped, relocated, imports bound | `mem` |
| `win` | the Windows API the game imports, in Rust | thunks |
| `game` | the game's functions replaced | hooks |

**The rule:** everything above `cpu` talks to the processor only through
`Cpu`. It never jumps into guest code itself, never assumes the guest's
stack is its own, and reads guest memory through `mem`, so the backend can
be changed without touching the rest.

The one way around it is `cpu::emu::enter(address, registers)`: a call to a
place of the game's where a function of ours stands goes to it with no guest
code run (our jump and thunk are read, not run); any other is `run`. A site's
native function ([how](game-dll.md#native-functions)) takes the same
registers and the same guest stack.

- **The emulator is the backend everywhere** (`cpu::emu`): macOS, Windows
  and Linux, x86-64 and arm64 hosts alike, 64-bit throughout. compat32 isn't
  possible on Windows x64 (below), and Rosetta 2 goes after macOS 27.
- **compat32** (`WC3RUN_CPU=compat32`, Intel Macs) is only the reference the
  emulator is checked against, not a way to play.
- The game's OpenGL is macOS's alone too; elsewhere Direct3D 8 on wgpu.

## The emulator

- **Blocks** (`cpu/emu/mod.rs`): decoded by iced-x86 up to a jump, call or
  return and kept; a write to a page with code, the guest's or the host's,
  makes its blocks old.
- **The processor it is:** integer instructions with exact flags
  (`cpu/emu/exec.rs`); the x87 in software (`cpu/emu/fpu.rs`) with the precision and
  rounding of the control word, which the lockstep depends on; MMX
  (`cpu/emu/mmx.rs`). CPUID says no MMX and no SSE to the game, so what's behind
  its checks isn't taken.
- **SSE and SSE2** (`cpu/emu/sse.rs`) are for a mod's DLL built by a newer MSVC:
  only a module named by `emu::sse::sees_sse2(base, size)` before its first
  code runs is told of them. SSE3 and AVX aren't known to anyone.
- **`lock`ed instructions** are the host's atomics on the guest's word
  itself (`xchg` with memory locked, said or not). A global lock around a
  read and a write loses the plain stores other threads make meanwhile:
  Game.dll's locks, which wake their waiters by such words, hang for good.
- **The C runtime's variables** (`_acmdln`, `_adjust_fdiv`, `_HUGE`) are
  memory, not thunks.
- Known to differ from the processor: the x87's functions are the host's
  libm (`fsin`, `fptan`, `fyl2x` ...; Game.dll has none), `fprem` of far
  apart operands, 64-bit precision's last bits (a double holds 53; only the
  real Miles' mp3 decoder sets it), a value past a double's range; for SSE
  see `cpu/emu/sse.rs`.

## The JIT

`cpu/emu/jit.rs` (its comment is the reference; SSE: `cpu/emu/jit/sse.rs`): blocks
run 32 times are compiled by Cranelift, x86-64 and arm64 from one
translation, on up to four threads, the one run most first, and interpreted
till then. The results are the interpreter's, flag for flag. What makes it
fast, to be kept when it's changed:

- **Blocks are chained**, returns and indirect jumps looked up by the
  compiled code itself, thunks called by it: the run loop is returned to
  only for what isn't there. The handlers' table is read with no lock.
- **Regions:** a block's code goes on into the blocks its direct jumps and
  calls lead to, 32 instructions and 8 deep at most, a return in it compared
  with the address expected. Tried bigger (64, 160): slower, long to compile
  and more spilled.
- **Flags** are computed only where something reads them, in the blocks
  after too (decoded two deep).
- **The x87** runs in variables through a stretch of a block. A stretch
  must leave TOP and the empty bits written at its end even if TOP is where
  it began (`tests/x87_jit.rs`).
- **The state's pointer** has a register of its own (Cranelift's pinned one:
  r15, x21).
- **A store** looks at one byte (`NEAR_CODE`: its page or the next holds
  code; never cleared, `written` then telling); its rare call takes no
  length, a function a size, else the length is spilled around every store.
- **The code is packed** block after block on x86-64 (`Packed`): a page a
  block made thousands of hot pages.
- Replacements are counted only for `WC3RUN_COUNTS`.

| Variable | What |
|---|---|
| `WC3RUN_JIT=0` | interpreted only |
| `WC3RUN_JITSTATS=1` | what still goes to the run loop and the interpreter, the thunks by import, the blocks run |
| `WC3RUN_JITDUMP=<hex address>` | a block's IR and host code |
| `WC3RUN_JITMAP=<file>` | each block's host address, size, guest address, for a profiler (windows-api.md, "A map's loading") |

## compat32

An x86-64 host switches to a 32-bit code segment of its own (an LDT entry)
and the guest runs natively, FS based at its thread's TEB
(`cpu/compat32/mod.rs`, `macos.rs`).

- **Intel Mac:** natively. **Apple Silicon:** the same x86-64 program under
  Rosetta 2, which takes less than the kernel: no automatic LDT entries
  (`kLdtAutoAlloc`), FS only as Windows has it, the TEB's page with a byte
  limit.
- The program leaves the low 4 GB free: a small `__PAGEZERO`, the image at
  0x200000000, not position independent (`build.rs`).
- It has no exceptions: it stops at a `RaiseException`.
- **Windows x64 can't:** 32-bit code runs (a far jump to the GDT's 0x23 and
  back), but FS can't be had. No LDT (`NtSetLdtEntries`:
  `STATUS_NOT_IMPLEMENTED`); a 64-bit thread's FS (0x53) has its base at 0,
  so `fs:[0]` kills the process; user mode may set the base (`wrfsbase`),
  but the kernel puts it back to 0 at each switch of threads. The game reads
  FS in every function with an exception frame.
- Linux could, by `modify_ldt` as Wine does; it isn't built there.

## Exceptions

Windows' structured exceptions for the guest (`win/seh.rs`; the emulator
only). The game itself raises none; a mod's DLL with MSVC's runtime inside
(UjAPI, AngelScript) throws C++ exceptions through them:
`__CxxFrameHandler3` and `_except_handler4` are its own guest code;
`RaiseException`, `RtlUnwind`, the walk of `fs:[0]` and the unhandled
exceptions' filter ours.

- **No host frame is held while a handler runs.** A handler that catches
  never returns, so nothing in `seh.rs` calls the guest: its thunks write
  the dispatch on the guest's stack and say where the guest goes on
  (`emu::go_on`). (The walk as guest code would do the same, with its logic
  in machine code by hand.)
- **A handler of ours in the middle** (guest, a function of ours, its
  callback, a throw there caught by the first) lives till ESP is above it,
  as on Windows: `State::over` is the ESP it was called with; the first
  thunk called from at or above it, or a return to the host that's an outer
  run's, ends the inner run. Only the Rust frames between `Cpu::call` and
  the thunk are unwound (`Left`: locals dropped, locks let go; a std Mutex
  held is poisoned). So `longjmp` and hand-written frames that never call
  `RtlUnwind` work too, and thousands of throws in a loop take no more of
  the host's stack.
- **Faults** (bad accesses and calls 0xC0000005, division 0xC0000094/95, an
  instruction that's none 0xC000001D, `int3` 0x80000003) are given to the
  guest only when a handler in the chain, or the filter, is of neither the
  game's modules nor ours; else `crash.rs` reports. Once a module that isn't
  the game's is loaded (`emu::check_faults`) all code is made again with
  each access's page looked up first (ESP's and FS' left out), so the
  registers are exact with no signal caught. With the game alone the code is
  as it was.
- **Still the host's fault, and the report:** a bad pointer given to a
  function of ours, an access that only runs into an unmapped page (compiled
  code), the stack's overflow. Page protections aren't looked at.
- **Nobody's:** the exception's code, module and offset, registers and stack
  as `crash.rs` has them, a C++ one's type (and `what()`) from its ThrowInfo;
  exit code 4. Storm's own filter isn't called.
- **The game's frames passed:** msvcr80's `__CxxFrameHandler3` in Rust runs
  the destructors (Game.dll and Storm.dll have 7528 such functions and no
  `catch`). A function of theirs replaced in Rust whose frame was left out
  has none run: what it held leaks.

## Checks and speed

- **Every form of instruction:** `tests/forms.rs` (`cpu/forms.rs`), each
  form the code of Game.dll, Storm.dll, UjAPI.dll and its AngelScript.dll
  has, and all of MMX, SSE and SSE2, on random inputs natively and by the
  emulator. `WC3_FORMS_CASES=2048` for a long run; `WC3_FORMS_JIT=1` the
  compiled code (it panics at a difference). Run it after any change to
  `emu`.
- **The game itself:** `WC3RUN_CPU=compat32 WC3RUN_DIFF=<n>`
  (`cpu/diff.rs`): run natively, single-stepped from time to time, each
  instruction run again by the emulator. It checks the paths taken while
  sampled. (macOS gives a thread with LDT segments the full thread state:
  the float state is 32 bytes on.)
- **A whole game:** a replay with `WC3RUN_DESYNC=1` (windows-api.md).
- **Exceptions:** `tests/seh.rs` with a DLL of hand-written frames
  (`tests/seh/seh.c`, built by its `build.sh`, the DLL kept), compiled and
  interpreted. SSE2 for the modules told of it: `tests/sse.rs`.
- **CI** (`.github/workflows/test.yml`): Intel Mac, Windows, Linux, and Apple
  Silicon under Rosetta 2 (informational).
- **On Windows the game must run in the user's session** (a task,
  `schtasks /it`): over SSH (session 0) DXGI makes no swap chain. With no GPU
  (the VM) wgpu runs on the Basic Render Driver.
- **Speed:** a thunk's call is about 20 ns (4 of them the `State::over`
  compare); compiled, a replay ran at 60 frames a second against the
  processor's own 65. Loading times: windows-api.md; frames: performance.md.

## Left

- Exceptions: vectored handlers; the xmm registers in the CONTEXT
  (`put_xmm`, `take_xmm` in `seh.rs` are their place).
- The JIT: packed SSE arithmetic and shuffles are the interpreter's.
- The functions replaced in Rust to run natively, off the guest's hot paths,
  until there is no guest.
