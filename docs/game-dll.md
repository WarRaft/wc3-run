# Game.dll in Rust

How the functions of 1.26a's Game.dll are marked, replaced by Rust and
checked against the original. Each source file's `//!` comment (each tool's
docstring) says what its own functions do; here is what goes across them.
The switches, `WC3RUN_REPLACE`, the shadow and live checks are in
[extensions.md](extensions.md), "Checks against the original"; Storm.dll in
[storm-dll.md](storm-dll.md).

## The inventory

`wc3-run inventory <game.dll or storm.dll> <listing.tsv>`
(`src/inventory.rs`: the kinds, twins and files explained) marks every
function by what it and all it calls reach, to pick whole pieces to write
in Rust. The listing is Ghidra's: `tools/ghidra/inventory.sh <the dll>
<out.tsv>` (`Inventory.java`). The names are `symbols/<dll>-1.26a.json`'s.
Written to `inventory/<dll>/`:

- `functions.tsv`: a line a function (its first line names the columns);
- `files.tsv`: by source file, how much of each kind;
- `natives.tsv`: the JASS natives; `twins.tsv`: the twins' groups;
- `summary.txt`: the totals.

Columns of `functions.tsv` that need a word:

- `file`: `~` before it: between two functions of the same file.
- `blocks`: what makes it `open`.
- `twins`: its group (`<first>x<count>`): the same instructions but for the
  globals and functions they name. One Rust function replaces a group.
- `contract`: its problems if replaced (`src/contract.rs`; `wc3-run
  contract <game.dll>`): ENTRY (a jump into the 5 bytes our switch
  overwrites; one past them runs the original's code), EXIT (it leaves by a
  jump), REGISTER (callers read a register it leaves alone), READ (callers
  read ECX or EDX it writes).
- `shape`: a short function's code, its numbers `#`.
- `similar`: of a function written in C++ to match (`matching/`): how near
  its instructions are, percent (`matching/results.tsv`; status `matched`
  at 100, `matching` below).
- `check`: how a replacement is checked, words with a comma between:

| word | means |
|---|---|
| `self N` | its self-test: the same as the original on N inputs (`differs`: left off; `self`: no log given) |
| `family N` | one name for N sites, the check run once for all |
| `shadow` | pure: `WC3RUN_SHADOW=1` runs it beside the original on every call |
| `loading` | on by default (shadowed over whole loadings) |
| `contract` | its contract isn't kept: a self-test leaves it out |
| `replay` | none of these: only replays and the maps' tests (none are so now) |
| `matched` | byte for byte (`matching/`) |

The self-test's numbers come from its log, `WC3RUN_SELFTEST_LOG=<log>`.

`runtime-tree` counts as closed what `inventory::RUNTIME` lists and the
imports replaced in this build, but not a replacement around the original
(`game::AROUND_ORIGINAL`, empty now).

### Totals

`inventory/game.dll/summary.txt`, 1.26a, 2026-12-28 (replaced: by whatever
family):

| kind | functions | replaced | left |
|---|---:|---:|---:|
| `pure-leaf` | 9503 | 9494 | 9 |
| `leaf` | 1435 | 1427 | 8 |
| `pure-tree` | 5121 | 5118 | 3 |
| `tree` | 1591 | 1586 | 5 |
| `runtime-tree` | 10191 | 10076 | 115 |
| `open` | 44408 | 43501 | 907 |
| all | 72249 | 71202 | 1047 |
| JASS natives (`natives.tsv`) | 1291 | 1291 | 0 |

Twins: 2799 groups of 37465 functions, 1028 (19509) closed. Self-tests: 275
(a family's once), 32,119,616 inputs, none different.

## Families

A family is one handler listed at many sites: one name, its check run once
(each site shadowed, if pure). `game::site()` is the replaced function being
run, so a handler can read its site's own constants in the code (past the
first 5 bytes: a replaced one's are a jump). The sites files
(`src/game/*_sites.rs`) are made by the tools from the DLL; a tool leaves
out what an earlier family has.

| family | file | sites | by |
|---|---|---:|---|
| Storm's templates (`TSList`, `TSLink`, `TSHashTable`, `TSGrowableArray`, `TSFixedArray`, `TRefCntPtr`, pools' `New`, `Pow2Capped`) | `src/game/stpl.rs` | 8622 | `tools/stpl-sites.sh` (`tools/twins.py`; `src/game/stpl_sites.rs`) |
| natives of a line or two | `src/game/natives_simple.rs` | 71 | by hand |
| single leaves, the most called | `src/game/leaves.rs` | 26 | by hand |
| an object's data field by its id | `src/game/object_fields.rs` | 87 | `tools/field-getters.py` |
| class numbers (a parent's plus N) | `src/game/chains.rs` | 458 | `tools/class-chains.py` |
| tiny functions by shape | `src/game/tiny.rs` | 7583 | `tools/tiny.py` (`tiny_sites.rs`) |
| destructors that only free | `src/game/frees.rs` | 4045 | `tools/frees.py` (`frees_sites.rs`) |
| a static object's method called | `src/game/wrappers.rs` | 2150 | `tools/wrappers.py` (`wrappers_sites.rs`) |
| constructors: the base's, then fields | `src/game/ctors.rs` | 957 | `tools/ctors.py` (`ctors_sites.rs`) |
| deletes into a static pool | `src/game/pooldel.rs` | 1075 | `tools/pooldel.py` (`pooldel_sites.rs`) |
| unwind funclets of the common shapes | `src/game/unwind.rs` | 10744 | `tools/unwind.py` (`unwind_sites.rs`) |
| straight x86: natives (`Native_Calls`) | `src/game/native_calls.rs` | 1211 | `tools/native_calls.py` (`native_calls_sites.rs`) |
| straight x86: the rest (`Call_Chain`, `Call_Chain_Regs`) | `src/game/native_calls.rs` | 59156 | the same with `--all` (`call_chains_sites.rs`) |

Rules for a replacement:

- A function shorter than the 5-byte jump is taken when int3 padding
  follows, and one whose loop jumps back into those bytes too:
  `hook::trampoline` moves it whole (`moved_whole`; not with an indirect
  jump).
- What isn't pure (frees, calls into the guest) goes in `NOT_PURE`
  (`src/game/mod.rs`): not shadowed.
- One that takes EAX (`eax: true`) has it as the handler's first argument,
  through `hook::switchable_eax`, which leaves the return address in ECX:
  not for a function that reads ECX or CL (`__aullshr`). `Call::eax` gives
  EAX without that. Its check must go through a thunk, as the game calls it:
  called directly it can't see the fault.
- Callers may read what a function leaves in EDX, ECX or an EAX it never
  wrote (link-time code generation): the contract finds them, and EDX is
  compared (`hook::call_regs_edx`).
- A function with a hook of ours already is left the original's
  (`install_once`, `hook::jumps`): a replacement over a hook hides it, and no
  self-test sees that.
- With `WC3RUN_DESYNC` the function of its turn probe (`hook::DESYNC_IN`,
  game+0x5516e0) stays the original's: replaced, every turn looks different.

**Calls back into the guest nest**: each is a host frame of about 1.7 KB
(`hook::call_fast`, `call_stub`, 2048 deep at most each), and deep frees go
past an 8 MB stack. So the game's thread, the main one, has 64 MB: by the
program's header on macOS (`-stack_size`) and Windows (`--stack`, `/STACK`;
`build.rs`), on Linux by `os::process_ready` (`WC3RUN_BIG_STACK`). A program
running the game in its own main thread (the launcher) must do the same.
Guest and host threads are given 64 MB.

**Storm.dll and Game.dll are always at their own addresses** (0x15000000,
0x6F000000): the replacements name some 363,000 places by whole addresses,
so a relocated Game.dll crashes at once. On Windows `os::process_ready`
(first in `main`) starts the program again with the places kept when
something has taken one (`WC3RUN_ROOM`; in one job, so killing the parent
ends the child). Not to be had even so: `play()` says it instead of running.
Test: wc3-launcher's `tests/taken.ps1` (`TAKEN=6F000000`).

## The generator: `tools/native_calls.py`

`tools/native_calls.py <game.dll> asm=<listing> [storm=<Storm.dll>
stormasm=<listing>] [--all]` decodes a function's x86 into ops that
`src/game/native_calls.rs` runs on the registers and the guest's memory. Its
docstring has the listing's form (AT&T syntax: Intel's loses 36,000 sites
without a word) and the ops; the `Op` enum says each.

How it decodes: every way from the start is followed; each instruction's
state (the stack's depth, the pushes not yet a call's, locals, kept
registers, cookie, flags, bounds of a switch's index) must be the same
however it's reached, or what holds of both. What the words on the stack
are (a kept register or an argument, a local or an argument, whose pops
they are) isn't always plain, so `site()` makes tries in turn, the surer
ones first; the looser rules (`LATER_ALL`, `ARGS_ROOM`) only once all others
failed, so that what decoded before stays as it was checked.

It takes nearly all the compiler makes: loops, bounded switches, x87 (on the
guest's own FPU, by `emu::fpu`), 8 and 16 bits, `lock` ops, aligned frames,
`__alloca_probe`, SEH records and `/GS` cookies (no ops: their words are
locals), tail jumps, recursion, funclets. Ours writes its pushes and locals
where the original has them and calls in place over them
(`hook::call_in_place`), so their addresses can be taken.

What it refuses:

- a function with ENTRY in its contract;
- an import's own thunk (`jmp [slot]` alone): hooks and checks find the
  imports by them, and replacing them made `TSGrowableArray_Reallocate*`
  differ;
- a function holding an address our other hooks patch or read (`HOOKED`,
  read from their sources; one they only call is fine);
- the CRT's helpers that move their caller's ESP (`__alloca_probe*`,
  `__SEH_prolog4`/`epilog4`): never replaced, never called;
- flags, a register or EAX, ECX, EDX its callers read (`Call_Chain_Regs`,
  the sites files' `REGS`) that aren't known;
- a stack address it reads back (`mov [esp+k], esp`: a pointer into a stack
  its later calls reuse);
- a callee or method whose pops can't be told.

Emulator only (not compat32): the sites with x87, `Call_Chain_Regs`, and
those whose exits are all tail jumps through pointers (`TAIL_ONLY`).

An exception passing a replaced function finds no frame of it and runs none
of its destructors ([cpu.md](cpu.md), "Exceptions").

### A method's pops

How many words a virtual call pops isn't in the code, a wrong guess balances
the stack as well, and **the self-test can't see it** (its stand-ins pop
what ours says). Wrong ones faulted hog.w3g at its first turn (0x6F061AA0)
or passed it unseen. So:

- where a run reached the call, `tools/native_calls_methods.txt` says what it
  went to: made with `WC3RUN_CALLS=<file>` (each call through a register or
  memory and its target), over the test maps and `../tools/replays`, without
  replacements;
- the methods called of one object must all be of one vtable of Game.dll's,
  each popping what that vtable's does (`a_class`);
- when no try balances, every combination the vtables allow is decoded and
  one is taken only if it's the only one (`solve`);
- the same virtual call of the same object must take the same words
  everywhere in the function (`FEWEST`, `TOOK`);
- whatever decoded, every combination is then tried (`ways`, `sure`), those
  refused for reading a stack address back too: a function with several, or
  none, is the original's (767; `--all --ways` lists them). Such a one
  crashed maps with a destructable that blocks sight (0x6F407570: the word
  pushed was a later call's). A run over new maps with `WC3RUN_ORIGINAL=1
  WC3RUN_CALLS=<file>` and `tests/player.sh`'s input tells more of them.

### Working on it

- `--only=<file>` decodes just the functions listed (seconds to 2 minutes;
  all of `--all` 5).
- Only those in `call_chains_sites.rs`: a build of 50 s (without `native`). Then their check
  alone, `WC3RUN_SELFTEST=Call_Chain`. Then everything once.
- `asm=` and `stormasm=` want `objdump -d --no-show-raw-insn`'s AT&T syntax
  (Intel's is refused: the pops read from it would all be 0).
- `--all --why=<file>`: of each function listed there, what keeps it the
  original's, and where its tries stopped (the instruction, the line of the
  tool that refused, the stack's state, how many tries). A minute for 40.
- `--unchecked` puts in the sites of `tools/native_calls_unchecked.txt`, to
  try them anew.
- A build in a copied target folder may keep the other tree's library (its
  sources older than the copy): `touch src/lib.rs`, or the control run is
  the same program.

## Native functions

`--features native`: each site of straight x86 is a Rust function of the
host's too, made of the same op tables as wc3-run is built
(`native/build.rs`: its comment says how), and runs in place of its ops. One
calls another with no emulator between; the emulator runs what's left of the
original's code alone.

- **`guest/`** (`wc3-guest`): what they and the emulator share: the x87, the
  stores' look at pages with code, the way of a call (`F`), the table of the
  sites' functions (`TABLE`). `native/parts/0..7`: an eighth of them each
  (15 GB and 6 minutes for the compiler as one crate); `CARGO_BUILD_JOBS` for a
  machine with little memory. `WC3_NATIVE_MOST=6000`: so many alone, spread
  over the DLL, to try the generator.
- **The same stack**: arguments, locals and pushes where the original has
  them. Not so: the return address's word, left as it is. A hook that asks
  where it was called from (`rd(c.esp)`) has its callers in `KNOWN_CALLERS`
  (`src/game/mod.rs`), which stay the original's.
- **Calls**: a site calls another through `TABLE`: its function while its
  switch is on and nothing else is hooked there (`hook::set_switch`,
  `hook::hooked`), else `go`, `emu::enter`, which follows our jumps from any
  address (an import's `jmp [slot]` too) to a handler or a native function and
  only then runs the guest. The other families' handlers call by the same way.
  A call by a pointer (a method's) finds its function by the address
  (`guest`'s `way`: a flat table, a pointer for each 16 bytes of the code).
- **The families made from the DLL's code** (`tiny`, `ctors`, `frees`,
  `wrappers`, `pooldel`, `stpl`, ...) have nearly all their sites in the op
  tables too: there the native one is put in, not the family's handler. The
  self-test puts in the families' (their own checks). What's written by hand
  stays first.
- **From the guest**: the switch's thunk runs it (`emu::native`).
- Not made: the few sites with `lock`ed ops, and, called by the guest, those
  whose pops are their target's (`TAIL_ONLY`). The guest comes to such a
  one by its ops (a thunk pops a number of its own, and the guest's ESP
  would be left short of the method's arguments); without the tables it's
  the original's.
- **The self-test** runs the native one on each input the ops were compared
  on, against the original too (its log's count of "the native functions'").
- `WC3RUN_NATIVE=0`: the ops interpreted; so too with `WC3RUN_COUNTS`,
  `_CALLERS`, `_SHADOW` and `_LIVE`.
- `--no-default-features --features native`: without the ops' tables (62 MB
  of the program), so without their self-test: how the extension's and the
  launcher's releases are built (their own feature `native`). There all the
  replacements are on (`WC3RUN_REPLACE=0`: not), a mod's DLLs aside.
- **A function whose code ours changes** (a limit raised for new events, a
  call to another: `reforged_damage.rs`) isn't its native or its ops, which
  are of the game's own: once everything's installed the code is compared
  with what it was before, and these are left to the original
  (`leave_patched`).
- **The x87 in variables** through a stretch of a block with no call in it
  (`guest`'s `fast`), where the registers are full and empty as it needs and
  the control word is the game's: **53 bits**, to nearest (0x27F: its device
  is made with `D3DCREATE_FPU_PRESERVE`, so Direct3D doesn't set 24). An
  operation is then the host's on doubles. Else, and in the rare `slow`, one
  by one on the registers.
- **LLVM loses bits** (rustc 1.100, x86-64): `d & !0xFF | [d]` becomes a
  `movzbl` over `d`. What goes into a register's low part goes through
  `guest`'s `low8`, `low16`. No replay showed it; the self-test did
  (0x6F683070).

Frames a second with everything replaced (`WC3RUN_REPLACE=1`), 2026-12-28:

| | the original, JIT | ours, ops | ours, native |
|---|---:|---:|---:|
| Lost Temple's replay | 153 | 18 | 190 |
| the dungeon's fight | 65-94 | | 90-138 |

Since then, means of two programs run in turn: the dungeon 104 -> 126 by the
x87 in variables, 127 -> 145 by the calls past `emu::enter`; Lost Temple about
180 all along (something other than the game's code holds it).

## The self-test

`WC3RUN_SELFTEST=1 WC3RUN_REPLACE=1` runs each replacement and its original
(through its trampoline) on the same made-up inputs before the game goes on,
and compares; one that differs is left off, one whose contract isn't kept
isn't put in. `WC3RUN_SELFTEST=<names>`: only those. What a check calls is a
stand-in that notes its arguments: an import's slot pointed at it, a
function's first bytes a jump to it, both put back after. Each file's
`check` says its inputs.

### Of the straight x86

`native_calls.rs`'s check, on every site. The object: 128 KB at 0x90900000
of 0x90 bytes, so any field is 0x90909090, a pointer into it, and any method
called there slides or traps into a stand-in. Arguments, registers and the
globals used point into it; the stack below is the same bytes. Ours runs
first, through a thunk called as the original is; an input where it faults
is left out (the original not run on it), as is one where it writes outside
the object, its globals and its stack. Then the original, and each call (its
function, registers and words), EAX, EDX, the FPU, the object and the globals
are compared. EAX isn't, where the original leaves garbage in it
(`EaxUndef`).

The rounds of a site:

1. The object as it is; then each call whose answer is tested answered 0, one
   at a time.
2. 24 rounds (`ROUNDS`) of a mixed object: words the object, 0, 1, small;
   some with small arguments, registers, globals and answers.
3. Compared on none: up to round 128 (`PLAIN`) the same; on to 384
   (`ROUNDS_MOST`) until 8 inputs are compared (`ENOUGH`), now with memory
   made where it reads and nothing is (`make_at`), stand-ins at Game.dll's
   methods it reached (`PATCHED`), answers of every kind (`MIXED_ANSWERS`).
4. Still none: 640 wide rounds (`WIDE`): everything a small number, -1 or
   the object by itself, the stand-ins writing as callees do (`fill_out`).
5. Still none: all of it again with an object of 0x50 bytes (positive words).

Limits: 100,000 ops a run (`STEPS`), 256 calls (`CALLS_MOST`; 4096 in the
wide rounds). The choice of a wide round's words must not be linear
(xorshift alone gave two registers kinds that always went together).

A site compared on no input isn't put in: its address goes from the log
(`native_calls=debug`: `no input compared (why: [..])`, counted by
`fault(n)`'s number) into `tools/native_calls_unchecked.txt`, which the
generator leaves out, but for those the live check compared,
`tools/native_calls_live.txt` (`WC3RUN_LIVE`'s log, `src/game/live.rs`: the
game's own calls over whole replays, test maps, a save and its load).

What it can't see: methods' pops (above); words of room a function gives a
callee unwritten (the original has old return addresses there, ours zeros:
compared only once an op stores them); a hook covered; the way in of a
switch, where a check calls ours directly.

### Finding a fault

- A crash in the check: the trace log `wc3_run::game::native_calls=trace`
  names the site and the input. `WC3RUN_CHECK_FROM=<hex>` and
  `WC3RUN_CHECK_TO` check the sites between (one: both the same).
- A crash or a desync in the game: `WC3RUN_SITES_OFF=<file>` leaves the
  sites at its addresses off, to bisect them; then read the culprit's
  listing. Another family's: a temporary range over its sites' list.
- The native functions or their ops: `WC3RUN_NATIVE=0` first; if that's
  well, `WC3RUN_NATIVE_OFF=<file>` has the sites at its addresses done by
  their ops, to bisect. More than one may have to be off at once.
- A fault only a player's input reaches: `tests/player.sh` (one seed, the
  same input each time) with either file.
- The trace target `wc3_run::game::native_calls::ops` logs each op run with
  the registers.

## Checking a stage

All of these, then commit and push:

1. Build; the self-test (`WC3RUN_SELFTEST=1 WC3RUN_REPLACE=1`) on
   `tests/maps/execute`'s map: no panic, no SIGSEGV. Every family's, not only
   the new one's: grep the log for "differs" and "isn't kept" (a new family's
   mappings move the other checks' pages, and a random value can land on
   one). 11 minutes beside the replays; 4 with Call_Chain's in 4 processes, a
   quarter of the sites each by `WC3RUN_CHECK_FROM`/`WC3RUN_CHECK_TO`.
2. Every `../tools/replays/win-*.w3g` with `WC3RUN_DESYNC=1
   WC3RUN_REPLACE=1`, not one alone (a fault may show in one map only); four
   at once take 5 minutes. Each needs its map in the game's Maps\Melee:
   without it the menu stays, which looks like a pass, so look for "turns the
   same" (HillsOfGlory: 698).
3. `WC3RUN_REPLACE=1` with `tests/maps/jass.sh`, `execute.sh`,
   `saveload.sh`: the same; `quit.sh` (a game quit to the score screen, the
   menu, the end clean). Saveload's random lines differ from run to run,
   and Wine as the reference may fail its save (its files empty).
4. `tests/player.sh` on several maps, not one alone (the dungeon's, one with
   an interface of its own, one with destructables that block sight), for the
   build with the tables and for the one without (the releases'): a
   minute for four seeds.
5. `WC3RUN_SELFTEST_LOG=<the self-test's log> wc3-run inventory <game.dll>
   <listing.tsv>` again (and Storm.dll's), `inventory/` committed.

**Before a release** the same on what it ships, not on `cargo build
--release` alone: built `--no-default-features --features native` (other code
is replaced, the memory lies otherwise: a read past a page's end crashed
there at once, 2026-12-31, and nowhere else), the maps, replays, `quit.sh`,
`player.sh`; then `tests/vm-maps.sh windows|linux <the shipped binary> quit
<map>...` in both virtual machines.

A script running these must not `pkill -f` a pattern its own parent shell's
command line holds (it kills itself).

## The game's own faults

The same on Windows and here, by either JASS VM. What doesn't crash is left as
it is; what does is to be closed (below).

- A copy of Metamorphosis (a map's ability made of `AEme`) given to a hero by
  `UnitAddAbility` and ordered. `AEme` itself, its duration (`ahdu`) changed
  too, has none of the three (2026-12-31, a copy of 4 s):
  - the hero turns late, by the duration and 1.5 s more (7.5 s after the
    order; `AEme`: 2 s), stays turned as long as it should and turns back;
  - `RemoveUnit` of it after the duration (at 5 s: not yet turned) crashes the
    game: 0x6F495ED0 reads `+0xAC` of the null that `Agent_ByHandle` gave its
    caller 0x6F474CF0. Our host falls by the same read;
  - a game saved while it is turned and loaded: it hadn't turned back 7 s
    after it should have, when the map ended the watch.

## Crashes to close

A map's code must not crash the game (README, Rules). Written down here as
they're met, closed after Lua (README, Plan). Known of the original's
own, met by the test maps; each to be seen again first, as some may only leave
a wrong state:

- `RemoveUnit` of a hero turned by a copy of `AEme` (above).
- `AHav` removed while the hero grows; `AHer` removed from a hero; `ANeg`
  given to what isn't a hero; `AIrb` cast directly.
- A save with a fog modifier whose location is removed.
- A save with a string of 1024 characters or more.
- `DestroyImage` of an image made before a save, once it's loaded: a save keeps
  no images, and the game doesn't look whether there's one by that number
  (0x6F741760).

## Tried and dropped

- Guessing which of several methods in a row leaves its words for a later
  call: 59 functions more, and hog.w3g faulted. Any of them balances the
  stack; the methods' real pops are needed.
- Methods' pops by vtable offset alone: the vtables agree on 109 offsets of
  293 only.
- More of the check: `CALLS_MOST` 4096 in the usual rounds (a loop writes the
  answers into the object, which is the methods' slide: an `enter` among the
  bytes ran the stack into the guard); 512 plain rounds (some 120 sites more
  in 3 times the time); rounds of mostly small object words (no fewer
  unchecked).

## Left

290 functions stay the original's, 149 of them imports' thunks, on purpose.
The rest, by what stops them (`--why` says it of each):

- 0x6F2AF6A0: a method given words of the stack not written yet, so the
  self-test tells it apart (the game's own calls went the same).
- 22 sites compared on no input, which none of the replays, test maps, saves
  or the menu calls either (`WC3RUN_LIVE`): three recursions whose copy can't
  be made (0x6F60B930, 0x6F7D5CD0, 0x6F7E0880), a decoder fed by a table
  (0x6F6563A0), OpenGL's drawing (0x6F5328A0), a kind of FDF block
  the game's own files don't use (Fdf_ParseBlockC), the sound's end (0x6F6CBC80), long functions reading many
  tables. A game that calls one is what's needed.
- Methods whose pops nothing tells (`call pops more than pushed`, several
  ways): 9 of them were in, wrongly, and wait for something that says which.
- Callees whose pops aren't known: both `ret` and `ret n`, tail jumps into
  code Ghidra made no function of.
- A register callers read not known at the end; flags not known at a `jcc`;
  a stack address read back.
- The SEH4 record (`push -2; push scope; push _except_handler4`).
- Functions our other hooks patch. (Contracts: none has an ENTRY; the few it
  named were switches' tables read as code.)
