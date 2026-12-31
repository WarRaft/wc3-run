# Our JASS VM

Every map's script is run by our VM (`src/jass`, on the jass-vm crate), not
the game's, unless the map says `vm=0` in its project's `[jass]` (built into
`war3map.bni`, [extensions.md](extensions.md)): then the game's, untouched
(the interpreter's hook switched off). `WC3RUN_JASS=0` turns ours off
whatever the map says, `WC3RUN_JASS=1` on.

How it's put in the game (the functions hooked, addresses of ours for
functions and waiting threads, natives called, the save) is said in
`src/jass/game.rs`'s own comment and constants.

## The map's program

- **`war3map.jvm`**: a map built by wc3-rs with `[build] script=jvm` has it
  alone, with no `war3map.j`: its code (jass-vm, vJASS, Zinc ...; a map whose
  own script is kept, that script's) compiled by wc3-build to jass-vm's
  register bytecode. It's read with the map's `war3map.bni` when the game
  opens the map, and verified as it's taken (jass-vm's `Program::read`): one
  that doesn't verify is refused, said in the log, and the map runs on the
  game's VM.
- **The map's script not found** (`war3map.j`, then `Scripts\war3map.j`), the
  game's loading of a file (0x6F4C1550) is given the program's declarations
  in its place (`Program::script`: types, natives, globals, functions with no
  bodies). The game compiles them and checks the map by them (the map's
  checksum: the same for every player).
- **A map without one** (built otherwise) has its texts (`common.j`,
  `Blizzard.j`, `war3map.j`) compiled by us as it loads: wc3-build's
  `bytecode::strict`, the one compiler to jass-vm's bytecode, then the
  verifier. The game's own compiler (0x6F458900) is given their declarations
  only.
- **A computer player's AI** (`common.j`, `common.ai` and its script, a VM
  each) is ours when the map's script is, compiled the same way.
- **A script we can't compile** (vJASS left in; a memory hack: an array as a
  value, a function's name as one) runs on the game's VM, said in the log, an
  AI's too.
- **`Execute`** (`war3map.jvm`'s `ExecuteFunc("F")` and UjAPI's
  `ExecuteCode`) is the game's own `ExecuteFunc` of the function's name: a
  thread of its own, with what the game gives it.

## AngelScript

A map's `war3map.as` (else `Scripts\war3map.as`) and what it includes run by
AngelScript's own compiler and VM ([as-cpp](../../as-cpp)) beside the map's
JASS, UjAPI's way; how, in `src/jass/angelscript.rs`'s comment. With UjAPI
(`-mod`) it's UjAPI's to run.

- `Jass::` has the game's `common.j`, `common.ai`'s natives and `jvm.j`. A
  script calling UjAPI's own natives (`Jass::IsUnitAlive`) doesn't build.
- One that doesn't build: said in the log with its lines, the map runs with its
  JASS alone (an editor's build says it before).
- The game saves a `code` by its function's name, which ours haven't: a save
  keeps them by number (`own_codes`, `give_codes`), the jvm's own too.
- Sleeps in a trigger's action are the game's (by the clock); all others a
  timer's, the same on every machine and over a save.
- Checked by `MAP=angelscript tests/maps/reforged.sh`: the same map under UjAPI,
  the replay turn for turn, the save.
- Left: built twice as a game starts (`config`'s VM and the map's, ~0.15 s
  each); no debugger for it.

## What the game's interpreter does, kept

- Integers wrap; reals are the game's softfloat.
- A real's literal is what the game's lexer makes of it (`JassLex_Real`):
  the integer part + the fraction's digits / 10 to their count, in softfloat,
  so not the nearest float (`0.49999997` is 0.5). The program carries the
  digits, the VM works them out as it starts.
- `==` of reals is a difference under 0.001, `!=` their bits.
- A division by zero (an integer or a real) ends the thread; so does a
  variable read before it's set.
- `not` is "not above zero"; `and`/`or` stop early.
- Arrays of 8192, or of the build's `array_size=` (in the program; an array
  declared with more has its own): past them read as zero and not set.
- Handles are held by variables (set: the old let go, the new held, when they
  differ) and parameters, let go when a function returns.
- A global's change is told on (TriggerRegisterVariableEvent's callback).
- `debug` statements aren't run.
- `ExecuteFunc` is synchronous till its thread waits, then its caller goes on.
  It may wait wherever it's called from (`main`, a trigger's action, a
  timer's callback), though a timer's callback can't itself
  (`TriggerSleepAction` ends it). It has its caller's event responses, after
  its wait too.
- `TriggerExecuteWait` waits for none.

## Not the game's

- **No leak of locals' handles.** The game's VM lets go of a function's
  parameters' handles at its return, not its locals' (a local left set keeps
  its handle's id from ever being given again: the leak maps null their
  locals against). Ours lets go of every variable's, the local arrays' too,
  and of a thread's that won't go on (aborted, a fault, its operations'
  limit: jass-vm's `Vm::end`).
  - `WC3RUN_JASS_LEAK=1` keeps the game's leak (a map's handle ids as the
    game's VM gives them).
  - The game's checksum hasn't its handles' references, so replays stay the
    same; a script whose logic reads handle ids would go another way than on
    the game's VM.
- The operations' limit counts our operations (close to the game's: one a
  value moved or computed).
- `i32::MIN / -1` wraps (the game's `idiv` faults).
- A function ending without `return` gives its type's zero (the game's: what
  was last computed).
- Preload files (`common.j` and a `.pld`, 0x6F3B5310) run on the game's.

## Saving and loading

The game saves its JASS state with the program's bytecode, and a load doesn't
compile the script again. After the game's state ours is written in the same
stream: `WC3J`, a version (`VERSION`; read from `OLDEST` on), a length, then
each VM of ours (its id, its program's `war3map.jvm` or the script's texts,
the globals and arrays, the threads waiting that the game still has: frames
with their registers), then the UI's frames, the screen's transitions, the loading screen's key, the
damage's handicaps and events
([extensions.md](extensions.md)). A load makes the programs again and finds
each VM by its id.

- A save with ours is run by ours even under `WC3RUN_JASS=0` (the game's VM
  can't go on with our threads); the game itself can't load one.
- A save without ours is run by the game's VM.

## The debugger

`WC3RUN_DEBUG=<port>` connects to the editor's debug adapter at 127.0.0.1
(wc3-rs's Debug the Map): breakpoints by file and line, continue, next, step
in, step out, pause, each frame's variables. The protocol is in
`src/jass/debug.rs`. The VM waits up to 10 s for the breakpoints before it
runs the map's code; the editor gone, the game runs on. Checked:
`debug.test.rs`.

## The state a script leaves (`WC3RUN_STATE`)

`WC3RUN_STATE=<file.json>` (with `WC3RUN_JASS=1`, the map's `war3map.j` on
ours; `src/jass/record.rs`) writes what the map's script did in the game as
jass-state's `State` (its objects with their calls, the calls on nothing, the
globals' values, problems), the same file wc3-mcp's `jass_state` takes as
`recorded` / `with_recorded`, so the game's state and its host's compare.
`WC3RUN_STATE_SECONDS` (default 0): the game's time after `main`. Then the
process ends (0; 1 if the file couldn't be written). `tests/state.sh <game>
<map> <out.json> [seconds]` runs it in the background.

- Our compile of the map's `war3map.j` gets two functions more,
  `wc3run__state` (empty) and `wc3run__wait` (starts a timer of the seconds
  whose function is the first), run after `main` with recording paused; as
  the game runs `wc3run__state` the state is written.
- The game waits for no key after loading (as `press_key=0`): no one's there.
- A map of its program alone (`war3map.jvm`, no `war3map.j`) isn't recorded
  (a warning).
- The seconds are the game's: a dialog shown in single player stops its time
  (Diablo Tristram's mode choice), and no state is written.
- `-loadfile` takes a map outside the game's folder too (the game starts only
  maps in its own, and a path with spaces isn't one argument): the game is
  given `Maps\wc3run-loadfile.w3x` (or `.w3m`), which is that file
  (`win::fs::alias`); nothing is written in the game's folder.

## Checked

- jass-vm's tests (the VM and its verifier) and wc3-build's
  (`bytecode::tests::strict`: JASS compiled and run on a mock of the game).
- Real scripts compiled, in wc3-build: `JASS_SCRIPTS=<common.j, Blizzard.j
  and common.ai's folder> JASS_MAPS=<war3map.j or .ai files, :-separated>
  cargo test --release real_scripts -- --nocapture`. The game's 108 maps' and
  those of `../maps` compile, but Edemium's memory hack and NewKa's build; of
  the game's 206 `.ai` files 7 don't, old campaign and demo scripts with a
  call with too few arguments, a variable or native that isn't there
  (unchecked whether the game's compiler takes them).
- Against the game's VM, the same lines, from `war3map.j` and from
  `war3map.jvm`: `tests/maps/jass.sh <game>` and `tests/maps/execute.sh
  <game>` (its map has `uglify=1`, so its program's functions have addresses
  of ours; those of `tests/maps/jass` and `tests/maps/saveload` have a program
  too); `tests/maps/leak.sh`; `MODES="original jass"
  tests/maps/saveload.sh <game>` ([saves.md](saves.md)).
- The replay `../tools/replays/win-losttemple-ai.w3g` with `WC3RUN_JASS=1
  WC3RUN_DESYNC=1` (the map's script and four computers' AI: `human.ai`,
  `orc.ai`, `elf.ai`, `undead.ai`): every checksum the recorder's.
