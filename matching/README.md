# Matching Game.dll's functions byte for byte

A function of Game.dll written again in C++ and compiled by the compiler
that built Game.dll, with its options, to the same bytes as the original's
(relocations aside, a call's target the same function) **is** the original:
its control flow, hidden paths, registers and stack as they are. The Rust
replacement is then checked against that C++ built for the host, on
millions of inputs in a fraction of a second (`tests/matching.rs`), not in
the game. This is how decompilation projects that must be exact work (the
LEGO Island, FUEL, Touhou decompilations; their tool:
[reccmp](https://github.com/isledecomp/reccmp)).

## What built Game.dll 1.26a

- Its Rich header: **Visual C++ 2005**, cl.exe and link.exe build 50727
  (`8.0.50727`), 450 C++ objects, 53 C ones, MASM 8 objects, and some
  Visual C++ 6 objects (build 9044, 8447: third-party libraries).
- **Link-time code generation** (`/GL` at compile, `/LTCG` at link): the
  linker, seeing every caller, gives functions conventions of its own
  (Game.dll's vectors in ESI and EBX, a loop's counter kept in ECX across a
  call it knows leaves ECX alone: `wc3-run contract`). A function whose
  address is taken (a native's, a vtable's, an exported table's) keeps its
  declared convention.
- The options found (Random_Next, the software floats): **`/O2 /GL /GS-`**
  (no security cookie in these; others in Game.dll have `/GS`'s cookie, so
  it differs by file).

## The compiler

[widberg/msvc8.0](https://github.com/widberg/msvc8.0): Visual Studio 2005
Professional's VC, portable (cl.exe **14.00.50727.42**, the RTM build),
cloned at `$MSVC8` (default `/Volumes/TrascendSSD/Work/tools/msvc8.0`).
Run under Wine (`Wine Devel.app`): its **real** binary is
`Contents/Resources/wine/bin/wine` (`Contents/MacOS/wine` is a launcher that
can't open a relative path), and `WINEDLLOVERRIDES="mscoree,mshtml="` (else
the prefix's first run waits on Mono's and Gecko's install dialogs, for
ever). A compile takes ~5 s. `cl.sh`, `link.sh` set it up.

## The files

- `src/*.cpp`: functions written again; `src/zz_keep.cpp`: their addresses
  taken in an exported table (so `/LTCG` keeps the conventions the game's
  callers have) and the data they read; `src/host.h`, `src/host.cpp`: the
  same sources built for the host by `build.rs` (`WC3RUN_HOST`: what MSVC
  has and clang hasn't, `_rotl`), called by `tests/matching.rs`.
- `functions.txt`: each function matched or being matched: the symbol the
  sources give it, its Game.dll address, its name in `symbols/`.
- `match.py <game.dll> [-v]`: every function at once (compiled with `/GL`,
  linked with `/LTCG` into a test DLL), each against the original: `THE
  SAME`, or how many bytes differ (`-v`: the two disassemblies side by
  side).
- `variants.py <game.dll> <address> <dir> [flags;...] [length]`: forms of
  one function (each a folder: its `.cpp`, a `stub.cpp`, its `SYMBOL`) under
  sets of options, ranked by how near their instructions are (registers
  and all) — for finding a form; `EXACT` when the instructions are.
- `compare.py`, `compare_dll.py`: one function of an `.obj` or a test DLL.
- `wc3-run dis <file>`: 32-bit code disassembled (iced-x86), for these.

## Status

| Function | At | |
|---|---|---|
| Random_Next | +0x11390 | **the same** (173 bytes); its Rust the same as it on 2,000,000 states (`tests/matching.rs`) |
| SoftFloat_Clz | +0x6eec00 | **the same** (29): inline `__asm` (`bsr`), which gives the frame (`push ebp`) |
| SoftFloat_IntPow | +0x6eece0 | **the same** (35) |
| SoftFloat_FromInt | +0x6ef350 | **the same** (85) |
| SoftFloat_Trunc | +0x6ef290 | **the same** (52) |
| SoftFloat_ToInt, ToIntSaturated | +0x6eec20, +0x6eec70 | the shape; not the registers of the end (see below) |
| SoftFloat_Isqrt | +0x6eed10 | near (18 of 57 bytes) |
| SoftFloat_Floor, Mul, Add, Reciprocal, Div | | drafts |

## What makes the bytes the same (learnt)

- **The order of declarations** decides MSVC's registers: Random_Next's
  four offsets declared `b, a, d, c` (6 orders of the 24 match), not in the
  order they're used.
- **Statements apart** stay apart: `b -= 24;` as a statement of its own,
  where the original subtracts late, not in the initializer.
- **Branch order**: `if (s >= 0) m >>= s; else m <<= -s;` (the original's
  fall-through is the `>>`): MSVC keeps the source's order.
- **Expressions keep their grouping**: `t - hi - (v & 0x7f800000) +
  0x7e800000` as one expression in that order, not split.
- **Loops**: `do { } while (--i)` gives `sub; jne` at the end; MSVC aligns
  a loop's head with filler (`lea esp, [esp]`, `lea ecx, [ecx]`).
- **`/LTCG` renames conventions** of what it sees whole: a function with
  one caller got `this` in EBX. Take the address (`zz_keep.cpp`) to keep
  the declared one.
- **A `__fastcall` helper inlined** keeps its argument registers: ToInt's
  end (`mov ecx, esi; sar ecx, 31; mov edx, eax; mov eax, ecx; xor eax, edx;
  sub eax, ecx`) is a sign applied by an inlined function whose arguments
  came in ECX, EDX — the form not found yet (a `static __fastcall`, a
  `__forceinline`, another file: not it).
- A function's length: to its `int3` padding, else to the next known
  function (ToInt and ToIntSaturated touch).
- The test DLL's functions aren't padded with `int3`; compare as many bytes
  as the original's.
