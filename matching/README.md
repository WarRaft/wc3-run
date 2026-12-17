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
- **No link-time code generation**: an object compiled with `/GL` is
  listed in the Rich header as `Utc1400_LTCG_CPP` (id `0x72`; the test
  DLL's are), a plain one as `Utc1400_CPP` (`0x6e`): Game.dll lists 450 of
  `0x6e`, none of `0x71`-`0x76` (LTCG, profile-guided). Built with `/GL`,
  the linker sees every caller and gives a function a convention of its
  own (Floor's and Add's arguments in EAX, ECX) where the game's 1,300
  callers pass plain `__fastcall`. What `wc3-run contract` finds across
  functions (conventions of their own, ECX kept across a call) is then the
  compiler's within one file: see "One file is seen whole" below.
- The options found (Random_Next, the software floats): **`/O2 /GS-`** (no
  security cookie in these; others in Game.dll have `/GS`'s cookie, so it
  differs by file). Everything matched with `/GL` matches without it, and
  ToIntSaturated's helpers inline from the same file in any form (with
  `/GL` only from another file).

## The compiler

**Visual C++ 2005 SP1** (cl.exe **14.00.50727.762**): Game.dll's. The Rich
header gives only the build, 50727, the RTM's and SP1's both; Isqrt told
them apart: its loop counter `lea esi, [ecx+10h]` (a constant from a
register known to be 0) and the loop head's 7-byte `lea esp, [esp]` are
SP1's code generator, the RTM's (14.00.50727.42) gives `mov esi, 10h`
and `jmp short` + `lea ecx, [ecx]` for every form and option. Everything
matched with the RTM matches with SP1 too.

Builds after SP1 can't be had. The public updates of VS2005 SP1 (Microsoft
Update Catalog: KB937061, KB947738, KB971090, KB971023, KB2538218,
KB2548826, KB2938803, and the Vista update KB932232) change ATL, MFC, the
CRT, `pgort.lib` and the IDE; none has c1, c1xx, c2 or cl. The compiler's
hotfixes were given only through Microsoft's support: c2.dll
14.0.50727.881 (May 2007), .3080 (November 2008, `/Ot`: a compare after
`xor` dropped), .4025 (March 2009, C1063), .4029 (April 2009, LNK1103,
c1 and c1xx too); none found on archive.org or in archaic-msvc. The Rich
header's build (50727) can't tell them from SP1's .762.

[Drahsid/ffxiv_msvc8.0sp1](https://github.com/Drahsid/ffxiv_msvc8.0sp1)
(VC++ 2005 SP1 extracted unchanged from VS2005 Professional's discs and
KB926601, for the FFXIV 1.23b matching decompilation), cloned at `$MSVC8`
(default `/Volumes/TrascendSSD/Work/tools/msvc8.0sp1`). c1, c1xx and c2
carry no signature (VS2005 signed them only through its MSI): they're the
same bytes as an independent copy's,
[archaic-msvc/msvc800_sp1](https://github.com/archaic-msvc/msvc800_sp1)
(all 12 common binaries, SHA-256; the cross-check OpenSro's toolchain
script makes). cl.exe and link.exe are signed. The RTM,
[widberg/msvc8.0](https://github.com/widberg/msvc8.0) (`MSVC8=.../msvc8.0`),
was used first.
Run under Wine (`Wine Devel.app`): its **real** binary is
`Contents/Resources/wine/bin/wine` (`Contents/MacOS/wine` is a launcher that
can't open a relative path), and `WINEDLLOVERRIDES="mscoree,mshtml="` (else
the prefix's first run waits on Mono's and Gecko's install dialogs, for
ever). A compile takes ~5 s. `cl.sh`, `link.sh` set it up.

## The files

- `src/*.cpp`: functions written again; `src/zz_keep.cpp`: their addresses
  taken in an exported table (so the linker keeps them) and the data they
  read; `src/host.h`, `src/host.cpp`: the
  same sources built for the host by `build.rs` (`WC3RUN_HOST`: what MSVC
  has and clang hasn't, `_rotl`), called by `tests/matching.rs`.
- `functions.txt`: each function matched or being matched: the symbol the
  sources give it, its Game.dll address, its name in `symbols/`.
- `match.py <game.dll> [-v]`: every function at once (compiled, linked
  into a test DLL), each against the original: `THE
  SAME`, or how many bytes differ and how similar it is (reccmp's
  measure: difflib's ratio of the two instruction lists, relocated words
  masked, a call's target by its name; `-v`: the two disassemblies side by
  side). Written to `results.tsv` (name, address, bytes, bytes differing,
  similarity), which the inventory reads (`wc3-run inventory`: `similar`).
- `forms.py <dir> <Name> <forms.json>`: forms of a software float written
  as folders for `variants.py`, each with the real sources around it
  (as `match.py`'s build has them), only `SoftFloat_<Name>`
  replaced.
- `variants.py <game.dll> <address> <dir> [flags;...] [length]`: forms of
  one function (each a folder: its `.cpp` or `.c`, a `stub.cpp`, its `SYMBOL`) under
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
| SoftFloat_Reciprocal | +0x6ef100 | **the same** (98): the step between two entries an inlined helper (`Lerp`) |
| SoftFloat_Div | +0x6efe10 | **the same** (55): b a pointer, its reciprocal made in b's own argument slot |
| SoftFloat_ToIntSaturated | +0x6eec70 | **the same** (98): the shift and the sign `__fastcall` helpers, inlined |
| SoftFloat_ToInt | +0x6eec20 | **the same** (80, SP1): the bits copied into a second local for the sign, one expression |
| SoftFloat_Isqrt | +0x6eed10 | **the same** (57, SP1 only): the argument copied into a local |
| SoftFloat_Mul | +0x6eee20 | **the same** (203, SP1): the exponents declared before the mantissas, the result's exponent computed first in the branch |
| SoftFloat_Floor | +0x6ef170 | the first 0x34 bytes (the positive path and the copy sharing one store of `v`); left: the negative path's result in `v`'s register, not `e`'s |
| SoftFloat_Add | +0x6ef000 | near (7 of 256 bytes, SP1): shared exits by `goto`, the exponents' difference first, the mantissas' signs in one expression, `ea = eb` before the shift; left: one instruction scheduled one place off (`mov ecx, ebp`), and EAX/EDX swapped on the exit giving b |
| SoftFloat_Sub | +0x6eeef0 | near (6 of 262): Add's code with b's sign flipped as it's read (an inlined Add gives the same); left: a's and b's mantissas computed in the other order (their registers the original's only so) |
| SoftFloat_Frac | +0x6ef2d0 | **the same** (81): Sub of the integer part |
| SoftFloat_Round | +0x6ef330 | **the same** (32): Floor of Add's result, `out` returned |
| SoftFloat_Ceil | +0x6ef200 | the first 0x34 bytes (130): Floor's mirror (+0 gives 1); every path's result through `v` and one store gives the original's registers and pushes; left, as Floor's: the positive path's result in `e`'s register (ours in `v`'s), about 70 forms |

`tests/matching.rs` checks the Rust against the matched ones built for the
host (`host.cpp`: `__fastcall`, `__int64`, the `bsr` asm made portable by
`host.h`): Random_Next on 2,000,000 states; Reciprocal (Game.dll's own
table, read from the game's `game.dll` when it's there), FromInt, Trunc,
IntPow, Clz, ToInt, ToIntSaturated, Isqrt, Mul, Div, Add, Sub, Frac on 4,000,000 values and the edges (a constant changed in the
Rust fails it).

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
- **`/LTCG` renames conventions** of what it sees whole (with `/GL`, not
  Game.dll's): a function with one caller got `this` in EBX. Taking the
  address (`zz_keep.cpp`) kept the declared one.
- **A `__fastcall` helper inlined** keeps its argument registers: ToInt's
  end (`mov ecx, esi; sar ecx, 31; mov edx, eax; mov eax, ecx; xor eax, edx;
  sub eax, ecx`) is a sign applied by an inlined function whose arguments
  came in ECX, EDX — the form not found yet (a `static __fastcall`, a
  `__forceinline`, another file: not it).
- **A helper of its own stops the reassociation**: Reciprocal's
  `t0 - step - exponent + 0x7e800000` written in one function, MSVC folds
  the constants (`0x7e800000 - step - exponent`, then added) and computes
  the mantissa's spread before reading the table; the step as a small
  `static` function returning `t0 - step` (inlined) gives the original's
  order exactly.
- **A dead argument's slot is a local**: Div's reciprocal is written into
  b's own argument slot (`lea ecx, [esp+0Ch]`), b being a pointer that's
  dead by then: `SoftFloat_Reciprocal((CFloat *)&b, b)` gives it (a local
  `CFloat r` doesn't).
- **What's returned decides the registers**: Div returns `out` itself
  after Mul (`mov eax, esi`), not Mul's result: `Mul(...); return out;`.
- **A copy into a local changes the schedule and the registers** (SP1):
  Isqrt's argument used in place shifts rem first (`add ecx, ecx; mov
  edi, edx`); copied first (`unsigned int x = v;`) it takes x's top bits
  first, as the original. ToInt's sign from a second copy of the bits
  (`unsigned int w = v;`, `((int)w >> 31 ^ r) - ((int)w >> 31)`) gives
  the original's `mov ecx, esi; sar ecx, 31; mov edx, eax` (the helpers
  that matched ToIntSaturated don't, here). Found by sweeping grids of
  forms (types, copies, helpers) with `variants.py`.
- **Shared exits are gotos** (Add): the original's early returns of b's
  and a's bits are two blocks every path to them jumps to, registers
  pushed first; written as returns where they happen, MSVC shrink-wraps
  them (pushes after) and the registers all change. Two labels with
  `goto` give the original's layout.
- **Scoring by shape**: `variants.py` also ranks by the instructions with
  registers named by first appearance, the allocation aside: a form can
  be right in shape and wrong in registers, which the plain ranking
  hides.
- **Where a value is computed decides its register**: Mul's exponent sum
  computed first in its branch (before the product) lands in ea's
  register as the original's; after the product, MSVC gives it EAX. Add's
  exponents' difference likewise first.
- **Not found yet**: Floor. Its shape is 0.879 (registers aside): left,
  `v & mask` written into v's register (ours into mask's) and the tail
  `add; add; shl` on e's register (ours one `lea`), and ESI/EDI swapped
  throughout. Tried (about 200 forms): copies of v, e from a copy,
  `twice = v + v`, Trunc called (same file, another file), helpers of
  another file (mask, exponent, positive test, the step up, the result),
  tails in place or in one expression, `v &= mask`, `mask & v`, the types
  of v, mask and e (int, unsigned), how e is written.
- **Paths sharing a store decide the registers** (Floor): written with a
  return each, `e` gets EDI and the mask ESI (swapped throughout); the
  positive path as `v &= mask;` joining the copy's `out->bits = v;` (the
  compiler duplicates the store back into each) gives `e` ESI, the mask
  EDI, `v & mask` in `v`'s register and `push ebx` where the original
  has them: the first 0x34 bytes the same. Left: the original's negative
  path builds its result in `e`'s register (`add esi, ecx; add esi, 7Fh;
  shl esi, 17h`) with its own store, and the copy has an exit of its own;
  joined through `v` too, the result is `v`'s (EDX, the mantissa in ECX)
  and the copy shares its exit; with a return of its own, `ebx` is saved
  only around the test (the save region follows the if/else that joins).
  Tried with it (about 140 forms): the mantissa in `v` or apart, the
  result through `e`, a `CFloat` local or `out`, the store inside each
  branch with one `return`, the copy first or through a `goto`, the
  declarations' order and names, the options (`/Ox`, `/Og`, `/Oy-`,
  `/Ob0`, `/Ob1`, `/G6`, `/G7`, `/GA`, `/fp:strict`...): none moves it.
- **Floor is C++, not C**: compiled as C (the Rich header has 53 C
  objects), the struct ternary loads from the chosen global directly
  (`mov ecx, [g]`); the original selects the address, then loads, as C++
  does.
- **Add's two differences don't move** (about 80 more forms): `take_b`'s
  reload (the original's pointer in EDX, the value in EAX; ours the other
  way) and `xor eax, esi` before the exponents' difference: `take_b`
  written as `*out = *b`, a copy, a struct, an inlined `__fastcall`
  helper (same file or another, returning `out`, the bits, a `CFloat` or
  nothing), each exit as a `goto` or a return (16 mixes), the labels'
  order, `bv` declared or loaded at the top, the declarations at the top,
  the types, the signs subtracted as statements of their own around `d`,
  the same options: the same code, or further.
- **The callers don't decide it** (Floor, Add): Game.dll calls Add 1243
  times and Floor 74 (every one reads Floor's `out` back in EAX, mostly
  for ToInt; Round at +0x6ef330 is `Floor(out, Add(&t, x, &half))`), all
  as plain `__fastcall` (ECX, EDX, the third pushed), and nothing takes
  their addresses. Given callers in the `/GL` build instead of the
  addresses, `/LTCG` gives both its own convention (arguments in EAX and
  ECX) and inlines ToInt: the game's callers were outside `/LTCG`. Callers
  in an object without `/GL` give the same bytes as the taken addresses.
- **Sub is Add with b negated** (+0x6eeef0, 1074 callers): both read at
  the top, b's bits flipped (`xor esi, 80000000h`) and kept for the exits,
  which are shared (`goto`, as Add's). `static __forceinline` Add called
  with a negated copy of b gives the very same code as Add's body written
  in place. Left, as in Add, EAX and EDX the other way: the original
  computes a's mantissa first into EDX, b's into EAX; written a's first,
  MSVC gives a's EAX; written b's first, the registers are the original's,
  the order not (6 bytes). The same with `/GL` and without.
- **One file is seen whole** (without `/GL`): a call to a function defined
  in the same file, before or after the caller, knows which registers the
  callee touches. A callee leaving EDX alone gets the caller's value kept
  in EDX across the call (`call Leaf; mov ecx, edx`), where an external one
  makes it saved in ESI. A function of only `__asm` is looked into too
  (`mov eax, 1` alone: EDX kept). A `static` callee gets a convention of
  its own (its argument in EAX). So a caller matches only with its callees
  where the original's were: in its own file or in another.
- **The neighbours don't change a function's own code**: Add, Sub, Floor
  and Frac give the same bytes alone in the file (their callees, Clz and
  Sub, in another file) as with everything, and the file in Game.dll's
  order (Clz, ToInt, ToIntSaturated, IntPow, Isqrt, Mul, Sub, Add,
  Reciprocal, Floor, Trunc, Frac, Round, FromInt, ..., Div) gives the same
  bytes as ours. Add's and Sub's only callee, Clz, is `__asm` in the
  original too (its frame `push ebp; mov ebp, esp`, `bsr edx, [ebp-4]`);
  `_BitScanReverse` gives other code (and is inlined).
- A function's length: to its `int3` padding, else to the next known
  function (ToInt and ToIntSaturated touch).
- The test DLL's functions aren't padded with `int3`; compare as many bytes
  as the original's.
