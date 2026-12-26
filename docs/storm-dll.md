# Storm.dll

The game, War3.exe's start and World Editor (`wc3-we`) run with no
Storm.dll: every function they import of it is Rust. The original is loaded
only as a reference. How each function works, its data's layout and what its
self-test covers is in its source file (`//!` and `///`); here is what
spans files. Paths `game/` and `win/` are in `src/`.

## Running without the file

The file isn't read and needn't be in the game's folder.
`game/sstart.rs` puts a module of ours at its place (0x1500_0000):

- its exports at Storm's addresses, a jump into ours at each of the 114
  functions replaced, int3 else. A call of one that isn't ours stops the
  game there, the crash report naming the place and the caller;
- what ours read of the file in `game/storm_image.rs`: the imports they
  call through, strings and tables of .rdata, .data as it starts, the weak
  signature's key. The rest of .rdata is 0xCC;
- its DllMain ours (`attach`).

Ours keep Storm's state at Storm's addresses (0x1504_9000 on), laid out as
Storm's: the self-tests compare it with the original's.

`storm_image.rs` is made by `tools/storm_image.py <Storm.dll>`, which takes
the addresses from the constants in `src/game/*.rs`. **After a new constant of
Storm's run it again**; `cargo test storm_image` fails till then.

The file is loaded where something needs its code; the log says why
("Storm.dll's file is used: ..."):

- `WC3RUN_STORM=1`; `WC3RUN_SELFTEST`, `WC3RUN_SHADOW`, `WC3RUN_ORIGINAL`;
  one of its functions in `WC3RUN_SKIP`;
- a mod's DLLs (UjAPI imports what it likes of it);
- `wc3-run storm` and `storm-diff`;
- a Game.dll that isn't 1.26a's (its TimeDateStamp);
- its place in memory taken.

## Checking a replacement

- `WC3RUN_SELFTEST=1` runs every self-test against the original, and checks
  the image against the file (parts, exports, imports, the key) and our
  DllMain against Storm's, word by word. `WC3RUN_SELFTEST=<names>` runs
  those only.
- `WC3RUN_STORM_REACHED=<file>` (with the file loaded) writes down each
  block of Storm's code that still runs once the replacements are in, with
  the instruction before it and [esp] (`cpu::emu::watch`).
- A self-test is trusted once mutants of ours (a flag dropped, a bound one
  off) are caught by it. Then a replay and `tests/maps` (`jass`, `execute`,
  `saveload`).

Rules:

- The system and the C library are called through Storm's import slots,
  Storm's functions by their addresses (jumps into ours), in Storm's order:
  the self-tests put stand-ins there and compare the calls.
- Where Storm reads through a bad pointer it faults, and the fault must be
  the guest's (the crash report), not Rust's (a host SIGBUS):
  `game::fault_read`. What Storm writes before the fault is written first.
- Where Storm overruns its own stack's buffer and its cookie check ends the
  process: `game::stack_overrun`.
- A function that leaves by a jump can't be replaced itself
  (`src/contract.rs`; exceptions in its `TAILS`): `SBigCompare` (#603) is
  replaced at the function it jumps to.
- `SStrToFloat` can't be shadowed: its result is on the x87's stack, which
  the shadow doesn't undo. Others that can't be: `NOT_PURE` in
  `game/mod.rs`.

## Ordinals named

Storm.dll exports by ordinal only (459). `symbols/storm.dll-1.26a.toml`
names each, and at its end the inner functions read; its header explains
`source`, how sure a name is. `wc3-run symbols <storm.dll>` writes .json,
.idc and .ghidra.txt from it. `inventory/storm.dll/` (`summary.txt`) has its
functions by kind.

Two ordinals at one address are one function: #569/#571 `SStrChr`,
#570/#572 `SStrChrR`, #588/#596 `SStrStr`, #589/#597 `SStrStrI`.

The community's lists (BWAPI's `storm.h`, devilution's `storm.def`) are
wrong for 1.26a in places:

- #578 is `SStrPrintf` and #581 `SStrVPrintf`: both lists the other way;
- `SStrStr`/`SStrStrI` are #588/#589, not devilution's #584-#587: #584 is
  `SRegDeleteKey`, #585 `SLogSetDirectory`, #586 `SLogGetDirectory`, #587
  `SLog587` (the logs' locks made);
- #595 is `SCrc32`.

## SMem: the heap

`game/smem.rs`. `SMemAlloc` (#401), `SMemFree` (#403), `SMemReAlloc`
(#405), `SMem399`, `Storm406`, `SMemFindNextHeap` (#482), `SMem496`.

- Blocks and heaps keep Storm's layout: the game reads them through
  `SMemFindNextHeap`.
- A heap is the caller's, chosen by the file and line given: ours pass
  Storm's own file and line, or the block lands in another heap.
- A block freed twice later, or a big one freed twice, breaks the heap, as
  Storm's.

## SFile: archives and files

`game/sfile.rs`; reading in `game/mpq.rs` (storm-rs's bytes under
Storm's handles). `game/assets.rs` puts a map's `assets.bni` archive
under the map's.

- **Finding a file**: archives by priority; in one, Storm's hash of the
  name; of a name's entries the one of the locale at once, else the last
  neutral or partly matching one. With direct access on (#263
  `SFileEnableDirectAccess`), the disk is looked in first.
- **Overlapped reads** (the game loads almost every file so) are done at
  once, the event set. What storm-rs doesn't give goes by Storm's own steps
  (`read_steps`), by requests through our `requests_thread`: a completion's
  callback, reads past the end by requests, bad blocks, flags 1.26a doesn't
  know. 1.26a has no "one unit" flag: such a block's bytes are read as a
  table of sectors, which mostly gives error 0x26.
- A CRC that isn't `(attributes)`' is Storm's fatal error 0x85100083.
- **Quirk kept**: `SFileOpenFileAsArchive` returns 1 when the file isn't an
  archive, and leaves the file open.
- **Signatures**: `SFileAuthenticateArchive` (#251) tries the strong one
  (`SFileAuthenticateArchiveEx`: SHA-1, Blizzard's key), then the weak one
  (MD5 and RSA, the key Storm's resource BLIZZARDKEY). Of the game's 255
  maps and archives 163 have a strong one, none a weak one: the self-test
  signs its own with a test key. `win/crypt.rs` (CryptoAPI) and
  `win/resource.rs` (resources, read-only file mappings) are for
  Storm's weak check, checked against Windows on the VM.

Differs: an overlapped read with no completion is done as it returns; an
imploded sector of bad data unpacking past the read's end is cut there,
where Storm overruns the caller's memory; Dda's streams aren't done (see
Left).

## SComp: compression

`game/scomp.rs` (`SCompCompress` #551, `SCompDecompress` #552: the
order of methods, the buffers), its methods in `game/unpack.rs`
(explode, inflate, ADPCM), `game/huff.rs`, `game/deflate.rs`,
`game/implode.rs`.

- Packing gives Storm's bytes exactly: a zlib 1.1.4 deflate of our own
  (classic zlib 1.2 makes the same bytes but for the header's level bits at
  levels 2, 3 and 5; miniz and zlib-ng don't), and an
  implode that reads past the data as Storm's does.
- Bad input too: what was made till it went wrong is the output; zlib
  leaves `*size` as it was.

Differs, on bad data only: a zlib distance from before the start gives 0,
where Storm copies its stack's memory; Huffman types 9-255 take their
weights from Storm's memory at 0x15042140 + type*0x102, of which the image
has only what's used.

## SErr: errors and the crash report

`game/serr.rs`; the report and dumps in `game/sdump.rs`:
`Errors\` under the program's folder, with Error.txt or Crash.txt, a
minidump, CrashSummaries.bin (read back by `Storm471`).

- It is written in Storm's format, not one of ours; wc3-run's own crash
  report stays on the console.
- The game's folder has no dbghelp.dll, so the text says "Couldn't load
  DBGHELP.DLL, error: 126" and has only the manual stack trace.
- `SErrDisplayError`'s "break" does nothing: it's an empty `__try` in
  1.26a.
- Without an exception's context the stack trace starts where
  `SErrDisplayError` was called from, not in Storm's own frames; the
  stack's hex dump starts at the caller's ESP.
- Storm's filter of unhandled exceptions (0x15016880) is ours too; the
  emulator keeps the filter set and doesn't call it (`win/seh.rs`).
- `SMsgSetDefaultWindow` (#517) is here as well: the message box's window.

## SReg: the registry

`game/sreg.rs`; the system's side `win/advapi32.rs`, answering as
Windows did on the VM.

- `SRegDeleteValue` (#428) never deletes anything, on Windows neither: it
  opens the key with KEY_READ, so RegDeleteValueA fails with
  ERROR_ACCESS_DENIED.

## SLog, SCmd, SStr

- `game/slog.rs`: the logs (`SLogCreate`, `SLogVWrite`, `SLogDump` ...).
- `game/scmd.rs`: the command line. `SCmdProcess`'s error message of 256
  characters or more ends the process, as Storm's. A switch's word with a
  flag's rest matched again runs past the word's end into the stack's
  leftovers in Storm; ours stops at the end.
- `game/storm.rs`: strings, hashes, `SCrc32`. The C library under them
  is `win/msvcr80.rs`, in the self-tests too: they check Storm's part
  (sizes, the cut, errors), not the formatting. Storm's own formatter
  (0x15057718 set) isn't ported: only StormSetOption (#304) turns it on,
  which nothing imports.

## SBig and SRgn

- `game/sbig.rs`: big numbers, Storm's arithmetic step by step (which
  temporary is used and how arrays grow shows in memory).
- `game/srgn.rs`: regions and their table (Storm's generic hash table).
  A deleted region's record keeps its array, so a new region may start with
  the old room: a check needs both regions given new, empty arrays.

## Storm as the reference MPQ reader

The original run alone (no game, no window; `src/storm.rs`), reading
exactly as the game does, protected maps included:

- `wc3-run storm <Storm.dll or the game's folder> <archive> [names]`: size
  and CRC32 of each file; `WC3RUN_SAVE=<dir>` writes the bytes.
- `wc3-run storm-diff <Storm.dll> <archive>...`: storm-rs checked against
  it file by file, by the names every map has and those storm-rs knows.
  Each archive is in a process of its own, as Storm ends the process on
  what it takes for a fatal error.

Host paths reach the guest as drive Z (`Z:\Users\...`).

- Storm must be loaded as at the process's start (`lpReserved` not NULL):
  loaded later it builds its crypt table from another seed and finds
  nothing.
- The locale decides which of a name's entries is taken: with the game's
  (0x409; `WC3RUN_LOCALE`) one of that locale at once, else the *last*
  neutral one; with locale 0 the *first* neutral one. Protected maps add a
  name twice, so the wrong locale gives other files than the game's.
- storm-rs read all 11,225 files of `../maps` and the game's 108 maps as
  Storm does. Its errors found so are fixed there: PKWARE explode's
  repetition 4097 bytes back across an output flush, Huffman's type 3
  table.
- Storm stops on Castle Revival's `(listfile)` (error 131, a negative seek):
  the game never reads it; storm-rs does.

## Left

- Dda's streams (ordinals 255-261, 283, 287, 290): not done; no program of
  the game's imports them, and one in the requests' thread is an error in
  the log.
