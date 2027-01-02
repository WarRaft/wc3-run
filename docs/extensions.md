# The original's behaviour and extensions

What wc3-run replaces of the game's and how that's checked, what it gives a
map beyond the original (a map's assets, the frames' and the screen's
natives), and the game's own reading of its files. A source file's own
comment (`//!`) says how it works inside and isn't repeated here.

## Faithful and extensions

The original's behaviour must stay: for every map that doesn't ask for
more, for replays, for playing with original clients. Two kinds of
replacement, kept apart:

- **Faithful** (`src/game`): the original's behaviour exactly, never more.
  Each is proved: its bytes matched (`matching/`), its Rust checked against
  the matched source on the host (`tests/matching.rs`), its contract with
  the rest of the code (`wc3-run contract`), the game's tests (replays,
  `tests/maps/*`, against Wine). They're there for speed and to leave
  Game.dll behind one function at a time; turning one on changes nothing a
  game can see.
- **Extensions**: what the original never did: our natives, and named
  features (below).

Rules for an extension:

- What every player must have alike is read from the map by every client
  before the game's first turn (`war3map.bni`, below).
- Determinism: what it computes goes into the game's checksum like anything
  else, so it must be the same on every client (no host floats where the
  game uses its software ones).
- An extension's handler can call the original or the faithful replacement
  for what it doesn't change.

### Switches

Every replaced function's start jumps to a stub of guest code, `cmp byte
[flag], 0; je original; jmp thunk`:

- The flag 0 runs the original's own code through its **trampoline**: its
  first instructions, at least the 5 bytes the jump overwrote, moved by
  iced-x86's BlockEncoder (relative jumps and calls fixed), then a jump
  back. Nothing of the call is touched. 1 runs the replacement.
- A flag is a byte of guest memory, written at any time from any thread
  (`game::set_enabled(name, on)`). `game::original_of(name)` is the
  trampoline, callable whatever the flag says.
- A trampoline is refused (the function left as it is) when the function
  returns or jumps away within its first 5 bytes (but a return followed by
  int3 padding is moved whole), or jumps back into them and can't be moved
  whole.

What's on (`src/game/mod.rs`): `ON_BY_DEFAULT`'s, those that make loading
faster or that the game needs; the others too in a program with the
[native functions](game-dll.md#native-functions) (the releases of the
extension and the launcher), which are faster than the original's code.
Without them they're off, being slower.

- `WC3RUN_REPLACE=1` (or `all`, or names with commas) turns the others on,
  `WC3RUN_REPLACE=0` off.
- `WC3RUN_ORIGINAL=1`: none at all.
- `WC3RUN_SKIP=<names>`: those left off, the defaults too.

## Checks against the original

- **The self-test** (`WC3RUN_SELFTEST=1`, or names): each replacement that
  has a check against its original on the same inputs, the original reached
  through its trampoline, so the trampolines are checked too. One that
  differs stays off.
- **Shadow** (`WC3RUN_SHADOW=1`, with `WC3RUN_REPLACE`): on the live game,
  every call of a pure replacement (one with a check; not those of
  `NOT_PURE`, as the string natives, which make strings in the JASS
  machine, nor one taking EAX, nor Storm's: files, the registry, a heap).
  - Ours runs with its writes to the guest's memory journaled
    (`mem::journal_begin`/`end`: what each write overwrote, frames nesting)
    and undone, then the original on the same registers and stack, whose
    result the game keeps. The value returned and every byte ours wrote are
    compared; a difference is logged with the call's registers, arguments
    and caller, and counted by function.
  - Unlike a replay's checksum, a difference here is the call that made it.
    It also catches what no caller reads: what the original leaves in EAX.
  - The undoing knows writes, not a heap's state or the x87's.
  - Behind the replacements now: seen to again before it's relied on.
    `Normals_Compute`'s EAX (no result, never read) differs on each call.
- **Live** (`WC3RUN_LIVE=1`, or a file of addresses: only those; with
  `WC3RUN_REPLACE`; `src/game/live.rs`): the same for any function made of
  ops (`native_calls.py`), pure or not. The original runs once, recorded
  (`emu::tape`), ours on a view of memory as it was, its calls answered from
  the tape. Compared: each call's target, registers and words, the memory
  written, EAX, EDX and the x87 stack. One too long for the tape is left out
  and counted. A line a function in the log: `live 0x...: calls, compared,
  differ, left`.
- **The reference on Windows** (`tests/windows/`): a Windows VM runs the
  original game over SSH (its desktop session through scheduled tasks). A
  game of computers (a `.wgc`) is recorded there and its replay played here
  turn by turn with every replacement on and shadowed: `(2)HillsOfGlory`,
  `(2)PlunderIsle` and six more maps of 2 to 4 computers of every race, the
  same. A `.wgc`'s speed above 100% makes a replay that doesn't play back
  (in the game's own code too): record at 1.

## What a map asks: `war3map.bni`

The map's own file, technical only: what every player must run the map with
alike or they desync (user, 2026-12-11). wc3-rs's build writes it from the
project's `wc3.bni`; `src/game/features.rs` reads it, as the game reads its
`.txt` tables, when the game opens the map's file (the last map opened is
the one played: the menus open maps to list them, and run no script).

- `[jass] vm=1|0` (the build's `vm`): the script run by our VM or the
  game's ([jass-vm.md](jass-vm.md)).
- `[loading] press_key=0` (the build's `press_key`): the game begun once
  loaded, `LOADING_PRESS_A_KEY` not waited on (`src/game/loading.rs`). The
  script says it too, `EnableLoadingPressAKey(false)` in `main` (jvm's
  native), over the file's; a save keeps it. Only a single-player map with a
  loading screen of its own waits at all.

The drawing (shadows, their strength, reflections, SSAO, contact shadows)
is the player's (`WC3RUN_*`, the launcher's), never this file's. Our shadows
off for a map give back the game's of buildings and trees (`.shd`), not the
units' round ones (an option read at the start).

## Features

`WC3RUN_FEATURES=wc3run,replacements` (`src/game/features.rs`): ours to
test, never a map's: a map has no say in them (user, 2026-12-11). As a map
opens, their replacements are switched on (on top of `WC3RUN_REPLACE`, the
rest reset) and the game's set is kept (`features::has`).

- `wc3run`: the native `WC3RunVersion` returns 1.
- `replacements`: every faithful replacement on.

**Natives can't wait for a map**: the game registers them once, as it starts
(after common.j's: `src/game/features.rs`). So a feature's native is always
registered, and in a game without the feature does nothing (0, null). A map
declares one in its script (`native WC3RunVersion takes nothing returns
integer`); on an original client its script doesn't load (no such native).

Checked: `tests/maps/features.sh` (the map `tests/maps/features`).

## A map's assets

`src/game/assets.rs`: what a map's `assets.bni` makes (wc3-build `assets`:
the store's models and textures from the user's `assets` folder, the game's
models in other textures) is put in an archive of its own, opened as the
map's is, a priority under it and over the game's. So every way the game
reads a file finds `bundle:<hash>.mdx`.

- The game opens a unit's model and an icon without an extension; an
  effect's only with one, its own too.
- What's missing of the store's files is downloaded by the host
  (`fetch_by`: the launcher's; plain wc3-run asks no network) and waited for
  in the loading screen's state 0 (`src/game/loading.rs`). An archive isn't
  made while they're coming, nor kept as the one with them.
- `WC3RUN_SKIP=SFileOpenArchive` runs without it.

Checked: `tests/maps/assets.sh`.

## The UI's frames

jvm's natives (`src/game/frames.rs`), registered for every map with
common.j's, on Game.dll's own frame functions: Reforged's API, and UjAPI's
origin frames where Reforged has none (from 23 on: the time of day, the
info, command, resource and upper button bars, the peon bar; where the two
give a number different meanings, Reforged's).

### `jvm.j`

The one list of what jvm gives: types, natives, constants (the frames',
`BlzEnableCursor`, `WC3RunVersion`). **A native added is added here.**

- `src/game/jvm.test.rs` holds wc3-run to it: the same natives with the
  same signatures, its `ORIGIN_FRAME_*` the kinds `frames::origin` finds
  (`frames::ORIGIN_KINDS`: any other none).
- wc3-rs's editor and its build for jvm read it (a map's code declares none
  of it).
- warraft.org's posts describe it. `tools/jvm-site.sh` says where the two
  differ: one in `jvm.j` without a post or its `jvm` mark, a post marked
  `jvm` that `jvm.j` hasn't (a mark anyone may put changes nothing).

### Handles, and what's kept

- **A `framehandle` is ours**: a number below the game's handles
  (0x100000), whose references the game doesn't count and never syncs. So a
  frame may be asked for and changed in one player's game alone
  (`GetLocalPlayer()`), the game's handle ids not shifted.
- **Its number is what it is**, not when it was asked for, so it's the same
  for every player whatever each asked first. A frame got another way has
  the same number:
  - an origin frame's is 1 + kind × 256 + index (read back from the number);
  - a named one's a hash of its name and context (the next free on a clash);
  - one the map made is its own (`Ref::Made`: the name, the context, the
    place in the script it's made at with the calls to it, how many were made
    there before): two of one name and context are two frames, as in
    Reforged, and one made for one player shifts only those made by the same
    line, called the same way (a `localframe` shifts none). One its definition made in it is found in it
    (`Ref::In`);
  - else (no name, or the name finds another) its parent's number and the
    place there it was first seen at (a sibling moved or destroyed doesn't
    shift it).
- **What the script made and set is kept**, and put on the UI again whenever
  the game makes another (a load), before the game draws or changes it: after
  CGameUI's constructor (its frames), again as it's first shown (its dialogs
  made, their texts by their FDF; Alliances' title), and as the script runs
  (`Interpret`) if the UI's another. The frames made come first, in order,
  then the rest.
- It's in a save, after our VMs ([jass-vm.md](jass-vm.md)), so a loaded game
  has the frames as the script left them.

### Finding, placing, showing

`BlzGetOriginFrame`, `BlzGetFrameByName`, `BlzFrameSetPoint`,
`SetAbsPoint`, `ClearAllPoints`, `SetAllPoints`, `SetSize`, `GetWidth`,
`GetHeight`, `SetVisible` (each `BlzFrame...`), `BlzFrameIsVisible`,
`ConvertOriginFrameType`, `ConvertFramePointType`,
`BlzGetLocalClientWidth`/`Height`.

- `BlzGetLocalClientWidth`/`Height` are the window's size in the system's
  pixels, points (`frames::client`; the author's choice: an interface laid out
  by them comes out as big as it's meant): 1440, not 2880, for a window of 1440
  points on a display of a scale of 2. All a map is told or gives in pixels is in
  the same: `BlzGetMouseScreenPosX`, `BlzSetMousePos`, `BlzFrameToPixelX`. The
  game itself has the display's (`frames::window`).

### Text, textures, models

`BlzFrameSetText`, `BlzFrameGetText`, `BlzFrameSetTexture`,
`BlzFrameSetModel`: as Edit UI sets them (`src/game/inspector.rs`).

- **Text**: a text frame's, a simple frame's String's. A text button's
  (TEXTBUTTON, GLUETEXTBUTTON) is its ButtonText's.
- **Texture**: a simple frame's Texture's file, a backdrop's background, a
  status bar's BarTexture (a bar given no value is 50 of 0 to 100: half of it
  drawn), a simple button's icon: its normal state's, the pushed one following
  it, the disabled one the game's.
- `blend` is its blending; Reforged's tiling `flag` isn't had.
- **Model**: a sprite frame's, by the camera `cameraIndex`.
- A missing texture or model is refused (said in the log, nothing changed).
- A simple frame's String or Texture is found by its FDF name and its
  frame's context too, by the frame tree (their names aren't in the
  game's tables): `InfoPanelIconValue` 2 is the armor's,
  `InfoPanelIconBackdrop` its icon.

### The map's own frames

`BlzLoadTOCFile`, `BlzCreateFrame`, `BlzCreateSimpleFrame`,
`BlzCreateFrameByType`, `BlzDestroyFrame` (`src/game/fdf.rs`,
`src/game/frames.rs`).

- **A TOC** is read into the game's own tables of definitions, the game's
  kept, once a run (the tables are the process's). The map's archive is
  open, so its files are read. What the game says of it
  (FramedefErrors.log's) goes to wc3-run's log (`frames::fdf_status`): an
  error stops the rest of the file.
- **Inheriting**: a TOC's file inherits from its own frames and those of the
  files it names by `IncludeFile` alone, not from the TOC's others or the
  game's. For the game's templates it says `IncludeFile
  "UI\FrameDef\UI\EscMenuTemplates.fdf",`, as the game's own files do.
- **`DecorateFileNames`** makes a file's name a key of the skin
  (`war3skins.txt`): a path with it is no texture.
- **By a name**: made as the game makes its own. A frame's owner is a frame; a
  simple frame's a simple frame or the GameUI. Null if there is no such
  definition.
- **By a type**: a definition of ours inheriting the template asked for, from
  what TOCs have read (a TOC with EscMenuTemplates.fdf for its templates),
  null if it isn't there. As Reforged's, it inherits the template's children
  (a ScriptDialogButton's text). A type the game hasn't: `unrecognized
  frametype` in the log, null.
- **`BlzGetFrameByName`** gives the last made of a name that's there, its
  children too (their names in the FDF, a simple frame's Strings and
  Textures). The game's own table forgets a name as any frame of it is
  destroyed; ours doesn't. The game's own frame of a name the map takes
  keeps its number.
- **Destroyed** as the game does a frame that failed to be made (its
  deleting destructor): no longer found by name. A String or Texture is
  refused (not a frame of its own).
- In the map's initialization, before there is a UI, a frame is made as the
  UI is.

### Parents, children, names

`BlzFrameGetParent`, `BlzFrameSetParent`, `BlzFrameGetChildrenCount`,
`BlzFrameGetChild`, `BlzFrameGetName`.

- Children are in the order they were put there. A simple frame's Strings
  and Textures aren't children (no parent given either), but have names.
- A frame goes under another of its kind only (a simple frame under the
  GameUI too); under itself or a child of its own it's refused.
- The change is kept among the frames made, in order: a child taken out of a
  frame destroyed after lives after a load too.

### What is the player's own

The interface and the input are the player's side, the play is the game's, and
there's one way from the first to the second: `BlzSendSyncData`. The map sends
what it needs, when it needs it.

- **Told in the player's own game only**: the frames' events
  (`BlzTriggerRegisterFrameEvent`, UjAPI's `TriggerRegisterFrameEvent`), the keys
  (`EVENT_PLAYER_KEY...`, `BlzTriggerRegisterPlayerKeyEvent`) and the mouse
  (`EVENT_PLAYER_MOUSE_...`). Reforged sends each to all: a mouse moved would
  fill the net, and the game doesn't need it, but what came of it. 1.26's own
  (arrows, the chat, dialogs) are the game's, sent as ever.
- They're told at the picture's end. A replay has none of the player's; it has
  what was sent, and its viewer's own.
- **The deed is sent**: a cast at a point is the handler's
  `BlzSendSyncData("cast", <x y>)`, and `BlzTriggerRegisterPlayerSyncEvent`'s
  trigger, run by all, orders it. In the player's own handler nothing of the
  game's state is changed, no handle made (a unit, a location: so not
  `BlzGetTriggerPlayerMousePosition`, but `...MouseX`, `...MouseY`), no random
  number taken. Nor a wait: the handler ends there, with a warning in the log
  (its actions run as a condition does, with no execution of the game's made:
  that one has a number in the turn's checksum, and the other games have none).
- **Registered for one player alone** (`GetLocalPlayer()`) they shift nothing:
  the event returned is a number of ours, no handle of the game's. The trigger
  itself is a handle: made for all.
- **`localframe`** (`extends framehandle`: all its natives take it) is a frame
  for one player: `CreateLocalFrame`, `CreateLocalSimpleFrame`,
  `CreateLocalFrameByType`. Its number (0x8000-0xFFFF) and those of what's in it
  are that game's alone and shift no other's. A usual frame may be made for one
  player too: see its number above.

Checked by two players: `MAP=local-frames-net tests/maps/frame-events-net.sh`.

### Events

`BlzTriggerRegisterFrameEvent`, `BlzGetTriggerFrame`,
`BlzGetTriggerFrameEvent`, `BlzGetTriggerFrameValue`,
`BlzGetTriggerFrameText`, `BlzFrameClick` (`src/game/frame_events.rs`: how
they're heard, sent and run).

- [The player's own](#what-is-the-players-own): the triggers registered run in
  that game, conditions and all, `GetTriggerPlayer` the player.
- An event's data is there while its trigger runs.
- Registered till the frame's destroyed; saved.
- **Null** for a frame that tells no such event: a BACKDROP, a STATUSBAR; a
  DIALOG has only its OK and Cancel, a simple button a click, over and away.
  Any control takes any control's event, a TEXT too, told or not. Null too:
  `FRAMEEVENT_MOUSE_DOWN`, `_DOUBLECLICK`, `_SPRITE_ANIM_UPDATE` (the game's
  frames have none).
- **The mouse's order**: over, released, clicked, away. A disabled control
  tells all but the click; a check box its check, no click.
- A TEXT over a button takes the mouse from it, a BACKDROP doesn't.
- A slider's value put in by a new range is told.
- A button clicked keeps the keyboard (the game's own focus): Enter clicks
  it again, till `BlzFrameSetFocus(button, false)`.

### Values and state

`BlzFrameSetValue`, `BlzFrameGetValue`, `BlzFrameSetMinMaxValue`,
`BlzFrameSetStepSize`, `BlzFrameSetEnable`, `BlzFrameGetEnable`,
`BlzFrameSetFocus`, `BlzFrameSetAlpha`, `BlzFrameGetAlpha`,
`BlzFrameSetTextSizeLimit`, `BlzFrameGetTextSizeLimit`
(`src/game/frame_values.rs`).

- Kept and saved, but the keyboard's focus (the player's).
- A value is kept as the frame took it (within its range; an item out of a
  menu refused).
- A slider's, a popup menu's value and an edit box's text
  (`BlzFrameSetText`) set by the script tell their event as the player's
  would, if they're others than before: set in every game, one event from
  each player.
- A slider with no step, or a step of 0, is dragged to any value.
- Disabled: no click, `BlzFrameClick`'s neither, the keyboard taken; a
  slider's thumb too.
- Alpha: the frame and all its children.
- No text limit: 0 (the game's 0xFFFFFF00).

### Looks

`BlzFrameSetScale`, `BlzFrameSetTextColor`, `BlzFrameSetVertexColor`,
`BlzConvertColor`, `BlzFrameSetFont`, `BlzFrameSetTextAlignment`,
`BlzFrameSetLevel` (`src/game/frame_looks.rs`).

- **The last set wins, after a load too**: scale and alpha are the
  children's as well, and alpha and colour are one field of a String and a
  Texture, so those four are kept with when they were set and put again in
  that order over every frame (`State::looks`).
- **Scale**: absolute, each child's set to it too; over 0; a text's height
  scaled with it (the game itself doesn't).
- **Vertex colour**: a model's (a SPRITE, its alpha beside it), a simple
  frame's Strings and Textures; a BACKDROP has none (refused, said in the
  log).
- **Font**: a file there isn't is refused. A frame given a font loses the
  FIXEDSIZE style, so its text is of the height asked for at any resolution.
- **Level**: a frame's priority (its alpha kept: Reforged loses it). A simple
  frame's is 0 to 9, one of CSimpleTop's ten lists (beyond, the nearest;
  Reforged crashes), its children moved with it.
- **A model is no team's**: its team glow (replaceable 2: a portrait's
  background, a hero's glow) would be a white rectangle coloured by what
  lights it. `no_team_glow` (`src/game/inspector.rs`) gives it
  `Textures\Black32.blp`.

### Tooltips

`BlzFrameSetTooltip` (`src/game/frame_looks.rs`): any kind of frame as the
tooltip of a frame or a simple button; null takes it off; one frame's at
once. Whether it's visible is each player's own.

Ours, not CFrame's own: that one changes the frames' tree in one player's
game alone.

### Animations and text areas

- **`BlzFrameSetSpriteAnimate`**: the game's own function (0x6F4D7E50), its
  flags and its 26 words (birth, death, stand ...) Reforged's. Kept since
  the one that took the others' place, 64 at most, and played from the first
  again after a load; another model forgets them.
- **`BlzFrameAddText`**: a text area keeps as many lines as it shows
  (TextAreaMaxLines, 1024 at most), put again after a load.
  `BlzFrameSetText` empties it first; `BlzFrameGetText` gives what was set,
  the lines joined by `\n`. The game's template is
  `EscMenuTextAreaTemplate`.
- **Scrolled** (`src/game/frame_scroll.rs`): an area's value
  (`BlzFrameSetValue`; elsewhere only its nameless bar has one,
  `BlzFrameGetChild`) is how many lines are under those seen: 0 the last
  ones. The value waits till the game has drawn the area. Lines added later
  don't move a scrolled one (its value grows). Saved as it is, scrolled by
  the player too, once the script has set it; its setting tells no event.

### The mouse: the cage, the cursor

- **`BlzFrameCageMouse`** (`src/game/frame_cage.rs`): the cursor held in the
  frame's rectangle by the host (`host::cage`), the system's put back while
  the window has the keyboard. Let out by `false` on the same frame, and
  while the frame is hidden or gone. The player's own.
- **`BlzEnableCursor`** (Reforged's): the GameUI's cursor shown or hidden as
  `EnableUserControl` does it, kept and put again as the frames are. The game
  may hide or show it after (`EnableUserControl`, a cinematic). In cinematic
  mode a dialog's buttons answer the mouse but no cursor is drawn (on Windows
  the same): a map shows it with this.

### Light: `FrameSetLight`

`FrameSetLight(frame, x, y, z, color, ambient)`, `FrameClearLight` (jvm's
own; `src/game/frame_light.rs`): the light on the models in a frame. The
game lights only its own (the portrait, cinematics, the score screen), so
without it what light falls on in a map's frame is black. UjAPI has none: its
own code lights every model alike.

- The way it goes (the portrait's: -1, 0.8, -1), its colour and the ambient
  one's (0xAARRGGBB, the alpha not read; the portrait's: 0xFFFFFFFF,
  0xFF545454).
- On the frame and every frame in it, the nearest one's: a frame's own over
  its parent's, over the game's too (the portrait's, given back by
  `FrameClearLight`). Not with `NOSHADING`. Kept in a save.

### Held: `FrameHold`

`FrameHold(frame, what, hold)` (jvm's own; `src/game/holds.rs`;
`FRAME_HOLD_TEXT` 1, `_TEXTURE` 2, `_MODEL` 4, `_POINTS` 8, `_VISIBLE` 16):
what the script set held against the game's own changes.

- The game's call on a held frame isn't made; what it wanted is kept, and put
  when the hold ends (the script's state of it the game's again). The
  script's own and Edit UI's go through.
- One held hidden stays hidden as its parent's shown.
- Kept in a save, held again on the loaded game's UI.
- `WC3RUN_HOLD_TRACE=n`: the game's first n calls of the setters in the log
  (which it changes a frame by).

### Checked

Each script's own comment says what it does; a save loaded gives the same in
all of them.

- `tests/maps/frames.sh`: finding, texts, textures, models, holds, a TOC's
  frames and those by a type, parents and children.
- `tests/maps/game-frames.sh`: the game's own tree as the script finds it.
- `tests/maps/frame-events.sh`; two players:
  `tests/maps/frame-events-net.sh` (joined to `wc3-host`, no turn's checksum
  differs). What triggers do to frames, against wc3-rs's Console:
  `tests/maps/code-events` (by `fdf-models.sh`).
- `tests/maps/frame-values.sh`, `tests/maps/frame-looks.sh` (tooltips and
  the cage too; its two pictures are to be looked at).
- The mouse's own events, by `WC3RUN_SCRIPT`'s mouse and keys: over, away,
  released, the wheel, a slider dragged by steps, an edit box, a popup menu.
- Edemium (`../Edemium`, whose memory hack's UI made these natives) runs on
  them.

## The screen's transitions

jvm's own (`src/game/screen.rs`, the drawing `src/win/d3d8/transition.rs`):
`ScreenFreeze` keeps the last picture on the screen while the game goes on
beneath, `ScreenTransitionStart` goes from it to the live game by one of
https://gl-transitions.com's 501 (the `gl-transitions` crate's WGSL), set
before by `ScreenTransitionName`, `Time`, `RealParam` (a float, an int, a
bool), `VectorParam`, `ColorParam`, `TextureParam`.

- Only the picture, nothing of the game's state: it may be one player's. What
  a native returns is by the names alone, the same for every player.
- `Name` puts every parameter to its default. A name not there: false, and
  `Start` is a plain `Fade`. `Start` with no `Freeze` takes the last frame. A
  picture nobody takes away goes after 30 s. The time is the real clock's, a
  frame at most 0.1 s of it: a long one doesn't take it over the whole length.
- **From the loading screen to the game**: asked in `main` (the map still
  loads), both wait for the loading screen's end, after the key if one is
  waited for. `ScreenTransitionName`, `Time`, `Start` there is all it takes;
  `ScreenFreeze` alone keeps the loading screen till a later `Start`. A saved
  game loaded runs no `main`: nothing there.
- A parameter's `@range` holds (clamped, said in the log): a shader's loops
  are bounded by it, so a map can't stop a player's GPU. ColorPhase's
  `fromStep`, `toStep` (a vec4, no colour) can't be set.
- The cursor is drawn over it all, recorded apart only for a map whose script
  calls these; so it isn't in the picture.
- The shader is compiled on a thread from `Name` on (0.15 to 0.45 s the first
  time on Metal); the frozen picture stays till it's ready.
- A save keeps the name, the time and the parameters, not a frozen picture.
- Licences: MIT, two BSD (`licenses/gl-transitions.md`, in every binary;
  `wc3-run licenses`).

Checked: `tests/maps/transitions.sh`; `tests/maps/transitions-saves.sh <game
folder>` (2 minutes: a replay with one player's transition, saves made in
the middle of one); unit tests (all 501 compiled, their start the one
picture and their end the other).

## Reforged's other natives

`src/game/reforged.rs`, on the game's own functions; what's taken and in what
order, [reforged-api.md](reforged-api.md). A null or a bad index does nothing
(0, null).

- `BlzBitAnd`, `BlzBitOr`, `BlzBitXor`; `MathRound` (a half away from zero).
- The players' numbers are 1.26a's: `GetBJMaxPlayers` 12, `GetBJMaxPlayerSlots`
  16, `GetPlayerNeutralAggressive` 12, `GetBJPlayerNeutralVictim` 13,
  `GetBJPlayerNeutralExtra` 14, `GetPlayerNeutralPassive` 15.
- A group's list: `BlzGroupGetSize`, `BlzGroupUnitAt` (the game's order,
  not the one they were added in; a unit removed from the game still counts
  after it's gone, null at its place). `BlzGroupAddGroupFast(a, b)` puts
  b's units in a, `BlzGroupRemoveGroupFast(a, b)` takes b's out of a; how many
  went in or out. A group with itself: adds none, removes all.
- Queued orders (`src/game/reforged_orders.rs`): `BlzQueueImmediateOrderById`,
  `...Point...`, `...Target...`, `...InstantPoint...`, `...InstantTarget...`,
  `...Build...`, `...NeutralImmediate...`, `...NeutralPoint...`,
  `...NeutralTarget...` give the order as their `Issue...` does, its checks
  and answer (false: not given), but at the end of the unit's orders, as a
  player's with Shift: begun at once if the unit does nothing. At most 501; a
  unit paused takes none, as with `Issue...`. A shop sells and a barracks trains
  at once. The instant ones are the inventory's alone in 1.26a (`dropitem`,
  852001: an item put down, given).
- `BlzGetUnitOrderCount`: the current one too. `BlzUnitClearOrders(u, true)`
  drops all after the current one, `(u, false)` all. `BlzUnitForceStopOrder(u,
  clearQueue)` ends the current one: the next begins, or with `true` none.
  What holds a unit paused stays. `BlzUnitInterruptAttack`: a swing cut
  before it strikes; the unit swings again, its order kept.
- `TriggerRegisterCommandEvent(t, ability, order)`: a player pressed a button of
  the command card by the mouse or its key, before the order's given (nor needs
  it be: a target not chosen, no gold). The ability is the button's: `AHbu` ...
  with a building's name (`UnitId2String`), `Aque` with a unit's, a spell's with
  its order; 0 any button of that order (`move`, `stop`: the game's have no
  ability). `TriggerRegisterUpgradeCommandEvent(t, upgrade)`: an upgrade's
  button. `GetTriggerPlayer`, `GetTriggerUnit` (the one shown, of many
  selected); `GetTriggerEventId` 0. In every player's game, in a replay; what's
  registered is saved.
- `BlzTriggerIsRunning`: an execution of the trigger's actions runs or waits.
  `BlzTriggerInterrupt` ends each: one waiting at once, one running (the
  trigger's own thread) as the native returns; no other action is run. A trigger
  waiting for it (`TriggerExecuteWait`) goes on; one it waits for isn't touched.
- `ITEM_TYPE_EQUIPMENT`: a type of ours, 9; no item of the game's is of it,
  `GetItemType` never gives it ("Bags and equipment").
- Damage (`src/game/reforged_damage.rs`): `EVENT_UNIT_DAMAGING`,
  `EVENT_PLAYER_UNIT_DAMAGING` before the armour and all else,
  `EVENT_PLAYER_UNIT_DAMAGED` with 1.26a's `EVENT_UNIT_DAMAGED` after it,
  before the life is taken; the player's first. In all four:
  `BlzGetEventDamageTarget`, `BlzGet...` and `BlzSetEventDamage`,
  `...DamageType`, `...AttackType`, `...WeaponType`, `BlzGetEventIsAttack` (no
  for `UnitDamageTarget`). Types set in DAMAGED change nothing more. A damage
  a DAMAGING's action sets to 0 or less is told by no DAMAGED; below 0, in
  either, heals. A damage within an event's action is its own. After a wait
  the getters answer as the event left it, the setters do nothing.
- `SetPlayerHandicapDamage`: how many times the damage of the player's units
  is, before DAMAGING tells it; 1 at first.
- `BlzUnitHeal`: life added, at most to the whole; how much it was. The dead
  aren't healed. The source, `isItem`, `applyStatBonuses` do nothing: 1.26a has
  no bonuses of healing.

### Units and players

`src/game/reforged_units.rs`; checked by `MAP=reforged-units
tests/maps/reforged.sh`. A unit removed or null: nothing done, 0. What the game
has no place for (a name, a hidden glow, the handicap of revival) is ours, by
the unit's numbers that a save keeps, and saved.

- **Life, mana**: `BlzSetUnitMaxHP`, `BlzSetUnitMaxMana` set the most, a
  value over it cut; what strength or intellect adds later is added to it.
- **Armour, attack**: `BlzGetUnitArmor` the whole, `BlzSetUnitArmor` the
  whole made that; the dice, their sides, the base damage and the cooldown by
  the weapon, 0 or 1, without what's added in green.
- **`BlzGetUnitZ`**, `BlzGetLocalUnitZ`: the ground's height (water, what's
  walked on) and the type's occluder's, as Reforged's; UjAPI's hasn't the
  latter. How high it flies isn't in it.
- **`BlzPauseUnitEx`**: a count, as a stun's; `IsUnitPaused` doesn't tell it.
- **`BlzIsUnitSelectable`**: the game's own mark: no for a locust and one
  hidden (UjAPI's: yes). **`BlzIsUnitInvulnerable`**: a divine shield too.
- **`BlzUnitCancelTimedLife`** kills, as Reforged's (UjAPI's lets it live).
- **`BlzSetUnitName`**, `BlzSetHeroProperName`: that unit's, at once: in
  `GetUnitName`, its panel, its icon among many, the hint over it.
- **`BlzShowUnitTeamGlow`**: the glow's texture black; a change of the
  colour or owner keeps it so.
- **`BlzDecPlayerTechResearched`** takes an upgrade's effects off the units
  too; a number below 1 does nothing.
- **`BlzGetPlayerTownHallCount`**: a hall of the second tier counts 2, of the
  third 3.
- **`SetPlayerHandicapReviveTime`** multiplies the time of a hero's revival
  begun after it (1 at first).
- `BlzGetUnitAnimationDuration`: the first animation the words suit.

### Abilities

`src/game/reforged_abilities.rs`; checked by `MAP=reforged-abilities
tests/maps/reforged.sh`. Null, an id there isn't, a level out of range: nothing
done, 0. A level is counted from 0. What's set is one ability's of one unit: it
stays as the ability levels up, as the unit takes another shape, in a save; it
goes with the ability.

- **By the handle**: `BlzGetUnitAbility` finds as `GetUnitAbilityLevel` does.
  `BlzGetUnitAbilityByIndex` gives all the game keeps in the unit's list, the
  last added at 0: `Amov`, `Aatk`, `AInv`, buffs too, so an index moves as they
  come and go. `BlzGetAbilityId` of a removed one is 0.
- **An item's** abilities are only while a unit carries it: `BlzItemAddAbility`
  is false on the ground and over 4 of them. Dropped and taken again the item
  has its type's.
- **Cost, cooldown**: the game asks two functions for them, `Ability_Cost` and
  `Ability_Cooldown`, hooked once one is set: the cast, the button and the
  autocast see what's set. A cooldown under 0 is 0, a cost
  under 0 gives mana. A cooldown that goes on isn't
  changed by `BlzSetUnitAbilityCooldown`.
- **The cooldown now**: `...Remaining` in seconds, `...Percent` the share left
  of the whole, 0 to 1. Set over the whole, the whole grows to it. With none
  going on, a share is of the cooldown its level has. A passive has none.
- **`BlzUnitDisableAbility`**, `BlzUnitHideAbility`: two counts, one of the
  disabling, one of the hiding: true adds 1, false takes 1 off, not under 0 nor
  what the game itself disabled. A hidden one can't be ordered, as the game has
  it; a cooldown goes on while disabled.
- **`BlzUnitEnableAuras`** isn't counted; it's of the auras the unit has then.
  `affectsUI` hides their buttons too.

### Abilities' texts, icons, places

`src/game/reforged_texts.rs`; checked by `MAP=reforged-texts
tests/maps/reforged.sh`. By a type's rawcode: an ability's, and for the icon,
the place, the tooltip and the extended one a unit's, item's or upgrade's too.
The game reads a type's profile once into a record that all of the interface
reads (`Ability_UI`, `Object_UI` in the symbols); what's set is written there,
seen at once, for every unit of the type. The command card makes a button once
a game, of the type's icon and place then (`CommandCard_Register`): a set
changes the buttons made too. The record is the player's own: a set
under `GetLocalPlayer` is safe. What's set is kept in the save, of the player
who saves.

- **Levels** are counted from 0: 0 is the first. One the type hasn't: `""`,
  nothing set. Fewer texts than levels: the last one is the rest's; a set
  changes its own level alone.
- **An icon and the texts of learning** are one for all levels: the game shows
  the first at any.
- **`<AHhb,DataA1>`** in an extended tooltip is worked out as it's set, so the
  getter gives the number; what isn't such a mark stays as written.
- **The activated tooltip** of an ability of several levels: the game shows the
  first level's always; once something is set, the ability's own level's.
- **A place** outside the card's 4 by 3 (0, -11) hides the button; two at one
  place: the later takes the next free one, as in the game.
- **The learn menu** has its own icon (`Researchart`) and place, which these
  natives don't set.
- `null` is `""`: an empty text, a button with no picture. No such type,
  none for it (a unit's activated icon): `""`, 0, nothing set.

### Items, skins, the interface's race

`src/game/reforged_items.rs`; checked by `MAP=reforged-items
tests/maps/reforged.sh`, its scenes looked at. What's kept is by the item's or
unit's numbers, and saved.

- **An item's own texts**: that item's alone, at once in the inventory, over the
  item on the ground, in its panel; kept when dropped, given. `BlzSetItemName`
  is the name, in `GetItemName` too; `BlzSetItemTooltip` the title of the hint in
  the inventory (without it the name), `BlzSetItemExtendedTooltip` its text,
  `BlzSetItemDescription` the panel's, `BlzSetItemIconPath` the icon ("": the
  type's again). They may differ between players. The getter of the tooltip
  gives till then the type's "Purchase ...", which the shop has. The hint takes
  63 bytes of a title, 511 of a text: the game's own room.
- **Stacking**: 1.26a's items don't stack by themselves; those given a most of
  charges do (`SetItemMaxCharges`, `item_stacks.rs`, [ujapi](ujapi.md)).
  `BlzGetAbsorbingItem`, `BlzGetStackingItemSource` and the rest tell of those,
  in the stacking's events and in the picking up of an item absorbed.
- **`SetItemColor`**, `BlzSetItemColor`: the team's colour in the model of the
  item on the ground (`flag`); a colour out of 0 to 15 does nothing.
- **`BlzSetUnitSkin`**, `BlzCreateUnitWithSkin`: another type's model, scale,
  tint, shadow, circle, mark on the ground, words of animations, sounds, icon and
  portrait. The name, the missiles and all that counts (collision, attack, speed)
  stay the type's: the game goes the same, to the last digit. A scale or a tint
  the script gave stays. Effects attached are lost; the animation begins anew.
  Its own type's code takes the skin off; an unknown one does nothing. A unit
  that morphs or upgrades takes the new type's look, and `BlzGetUnitSkin` gives
  that type.
- **`BlzSetItemSkin`**, `BlzCreateItemWithSkin`: another item's model, scale, tint
  and icon; a unit's code does nothing.
- **`SetPlayerRaceSkin`**: the interface of a race for that player, before it's
  made: in `config` (in the map's own, or a `function config` of the project's
  code); later nothing. Human, orc, night elf, undead, demon; another
  preference: the player's own.
- **`SkinManagerGetLocalPath`**: what the local player's interface has for a key
  of `war3skins.txt` (`"Cursor"`), "" for one it hasn't.

### An ability's fields

`src/game/reforged_fields.rs`; checked by `MAP=reforged-fields
tests/maps/reforged.sh`, its scenes looked at. What a field is (column, type,
whose) is read from the game's `Units\AbilityMetaData.slk`. What's set is one
ability's of one unit, the same for every player: kept as it levels up, as the
unit takes another shape, in a save; gone with the ability.

- **How**: an ability has its type's data by a pointer of its own; with a field
  set it's given a copy, and of the interface's record too. So nearly all of
  the game sees what's set. What an ability takes once (a bonus on the unit, an
  aura's range, Defend's speeds, Channel's order) is taken off and put on anew
  as its present level's field is set. A few parts of the game ask by the type:
  hooked (`AROUND`, `ROWS`), on once a field is set.
- **Levels** are counted from 0. A level it hasn't, null, a field unknown, of
  other abilities, of 1.26a's none (139 constants of Reforged's own): 0,
  false, "", nothing set.
- **The type is the field's**: a real asked as a number is 0. A rawcode is
  taken as a number (`'hfoo'`) and as a text (`"hfoo"`).
- **Cost and cooldown** are those of `BlzSetUnitAbilityManaCost`,
  `...Cooldown`: one value.
- **The type's texts** (`BlzSetAbilityTooltip` ...) are seen in every field not
  set; one set is the ability's own.
- **Name, icon, texts of learning**: one for all levels. **Models and
  lightnings**: the whole list, parted by commas, at any level.
- **Lists** (`...ArrayField`): rawcodes' lists (units, buffs `'abuf'`, effects
  `'aeff'`) and models by their places from 0; `Add` at the end, `Remove` the
  first such one, false if there's none. Another field is a list of one: `Get`,
  `Set` at 0. Neither Reforged nor UjAPI has a constant of these types.
- **`ABILITY_IF_LEVELS`**: from the level it has to 100; the new ones are as the
  last, a hero learns them. `ABILITY_IF_REQUIRED_LEVEL`,
  `ABILITY_IF_LEVEL_SKIP_REQUIREMENT` are what learning asks.
- **Not set** (false): whether it's a hero's, an item's (the game never reads
  the columns again); an orb's ability at its present level, a ward's duration:
  taken as it's added, before a script has the ability.

### Abilities by UjAPI's names

In `reforged_abilities.rs` and `reforged_fields.rs` beside their Reforged twins;
checked by `MAP=buffs tests/maps/reforged.sh`. The same handles, the same values:
one set by a name is read by the other.

- **Found**: `GetUnitAbility` is the last added, `...Ex` the one so many before it.
  `GetUnitAbilityByIndex`, `CountUnitAbilities` leave out buffs (unless asked for)
  and what every unit has: `Amov`, `Aatk`, `AHer`, `A?bu`.
- `UnitAddAbilityEx`, `ItemAddAbilityByIdEx` with `true`: null where there's one
  already. `GetAbilityLevel` is from 1, `SetAbilityLevel` answers the level after.
- **Shown, enabled**: `ShowAbility`, `ShowUnitAbility`, `Disable`..., `Enable`... are
  the counts of `BlzUnitHideAbility`, `BlzUnitDisableAbility`. `SetAbilityEnabled`
  isn't counted.
- **A type's fields** (`...AbilityBase...FieldById`): what every ability of the type
  has where nothing is set of its own, those there are and those to come; for the
  whole game, saved. `ABILITY_IF_LEVELS`, how many models: not set (false).
- `ResetAbilityFieldData` takes away all that's set of one ability.
- `ABILITY_RLF_DATA_FIELD_A` to `I`: a column by its letter, whatever ability.

### Buffs

`src/game/buffs.rs`; `buff` is an `ability`: its natives take it too. Checked by
`MAP=buffs tests/maps/reforged.sh`.

- **Put on**: `UnitAddBuffById` begins the buff as the game does, by its class's own
  method, with the first level's numbers of the ability it's named after (`Bslo` of
  `Aslo`; one of the map's by the buff it's made of); a hero has the hero's time. Null
  if the unit has one; `UnitAddBuffByIdEx(..., false)` puts on another. An aura's
  goes in 4 seconds. `BPSE`, `BSTN`, `Bfro`, `Bfre`, `Binv`, `Bvul` have no end till
  given a time. Null for a class not in the table (`STARTS`): those that are but a
  mark of something else (a transformation, a carried unit).
- **Found**: the last put on is 0. `GetUnitBuffLevel` is 0 without one.
- **Time**: `SetBuffRemainingDuration` with 0 ends it. `RefreshBuff` begins the time
  anew from its field. Paused, it keeps what's left, in a save too.
- **Fields** are the ability's constants. A slower or a faster walk and attack follow
  data A and B at once; the rest is taken as the buff is put on. `...BuffBase...ById`
  is for all put on after.
- **`SetBuffDrawEnabled`**: whether its picture is among the unit's.

### Illusions

`src/game/illusions.rs`. `CreateIllusionFromUnit` is the game's own of the wand: life,
mana, skills, items; `CreateIllusion` one of a type, the facing in degrees. They
deal and take nothing of damage until `SetIllusionDamageDealt`, `...Received` (1: as
the unit). Not an illusion: 0, nothing set.

### Fields of units, their weapons and items

`src/game/reforged_unit_fields.rs`, one table of the 130 fields; checked by
`MAP=reforged-unit-fields tests/maps/reforged.sh`, its looks by pictures.
`BlzGetUnitIntegerField` and the like give what that unit, weapon (from 0) or
item has now; the setters change it alone, not its type. What's kept is saved.

- A value 1.26a has a native for is that native's: life, mana, speed, turn,
  height, acquisition, attributes, names, charges, damage, dice, cooldown,
  armour. Both getters agree.
- A value the game asks the type for each time (level, bounty, cast point,
  death time, sight by day, missiles, circle, shadow, marks on the minimap) is
  kept for the one object, and the game's question answered with it. The hooks
  are off till such a field is set.
- **False, nothing done**: null, a code of no field or of another kind, a
  weapon there isn't, a hero's field of another unit, a value out of its
  range; and the fields that can't change, or that 1.26a hasn't:
  `UNIT_BF_IS_A_BUILDING`, `UNIT_IF_PLACEMENT_PREVENTED_BY` (asked of the type
  before there's a building), `UNIT_IF_LOOPING_FADE_IN_RATE`, `_OUT_RATE`,
  `ITEM_BF_INCLUDE_AS_RANDOM_CHOICE`, `UNIT_BF_FORCE_DISPLAY_HP`,
  `UNIT_BF_SHOW_AIR_TO_GROUND`, `UNIT_RF_FLY_MAX_HEIGHT` (these three 0, false).
- **Another type** (a morph, an upgrade): what was set goes, the new type's is
  there; the name stays, as of `BlzSetUnitName`, so do an attribute a level and
  what armour was set over the type's. `BlzSetItemSkin` takes off an item's
  model, scale and tint.
- `UNIT_IF_MOVE_TYPE`: 1 foot, 2 fly, 4 horse, 8 hover, 16 float, 32 amphibious,
  64 unbuildable. A unit on the ground isn't seen higher by
  `UNIT_RF_FLY_HEIGHT` till it flies.
- `UNIT_IF_HIT_POINTS_REGENERATION_TYPE`: 0 never, 1 always, 2 on blight, 3 by
  day, 4 by night: at once. The rates are the unit's own, without what
  attributes add.
- `UNIT_RF_SIGHT_RADIUS`: by day, at once; by night the type's.
- An attribute `_WITH_BONUS` set is the whole: the items' part taken off it. An
  attribute a level (`UNIT_RF_STRENGTH_PER_LEVEL`) counts for the levels there
  are too.
- `UNIT_WEAPON_RF_ATTACK_RANGE`, `_PROJECTILE_SPEED` work. A model of the
  missile, of an item is a file, `.mdl` or `.mdx`.
- `ITEM_IF_COOLDOWN_GROUP`: an item cooling down goes on.
- The game draws `UNIT_SF_SHADOW_IMAGE_UNIT` and its sizes; our shadows are of
  the model, with no image. Pitch and roll are in degrees.

### Bags and equipment

`src/game/reforged_equipment.rs`, the tables `src/game/equipment_data.rs`;
checked by `MAP=reforged-equipment tests/maps/reforged.sh` (the lines, a
replay, a save loaded), what becomes of the items by
`MAP=reforged-equipment-held`, a map's own table by `reforged-equipment-table`,
a game of two by `MAP=reforged-equipment-net tests/maps/frame-events-net.sh`.
1.26a has neither: UjAPI has none of it to compare with, so how it acts is ours,
by the names and Reforged's data. On only for a map whose script or objects name
what's below; the game's tables are untouched for any other. No cost seen: 240
units fighting, about 24 ms a step with a hundred bags as with none.

- **The abilities**: `AInx` a bag (`AIni` the same, of an item), `AEqu` the
  slots; those codes themselves (a unit's abilities, `UnitAddAbility`) or
  objects made of them. Real abilities: found, taken off, saved. An item with
  `AIni` (a backpack) gives the bag while it's in the inventory or worn; it
  can't be put in the bag it gives. Of two bags the largest counts.
  `inv6`: how many places the bag has, 1 to 30; not set, the data A of its level
  (30). `equ1` isn't used: nothing tells what it does.
- **An item's fields** (object data, or the columns of a map's own
  `Units\ItemData.slk`): `iequ` (`equipment`), its type: None, Head, Chest,
  Gloves, Boots, Ring, Primary, Offhand, Trinket; `itag` (`tag`): Undefined,
  Droppable, Quest Reward, Boss Drop, Secret, Puzzle, World, Shop.
- **What an item gives**: worn, what it does in the inventory, its passive
  abilities and bonuses; in a bag nothing, but it can be used from there
  (`UnitUseItem`). Its charges and cooldown stay its own. `BlzGetItemAbility`
  is null there, `BlzItemAddAbility` false.
- **An item that becomes another where it is** (the ability `AIri`): a bagged
  one still gives nothing; a worn one what its new type does, and if that's not
  of the slot it's taken off.
- **9 slots**, two of them rings. They work only with a bag. The bag works with
  no inventory too; `UnitInventorySize` is then 0.
- **`BlzUnitEquipItem`** takes an item from the ground, the inventory or the
  bag. The one worn there goes to the bag, or to a free slot of the inventory. A
  ring takes the free slot, else the first. False, nothing moved: no slots or no
  bag, an item with no type, another unit's, a dead unit, no room for the one
  worn.
- **Taken off** (`BlzUnitUnequipItem`, `...FromSlot`): to the bag, else to the
  inventory, else to the ground at the unit's feet.
- **An item taken** (`UnitAddItem`, picked up) goes to the inventory, when it's
  full to the bag. None is put on by itself.
- The game's natives know them all: `UnitHasItem`, `UnitRemoveItem`, the drops,
  `RemoveItem`. `UnitItemInSlot`, `UnitInventorySize`: the inventory only.
  `UnitDropItemSlot` moves one from a bag or off the unit to that slot.
- **Events**: `EVENT_UNIT_EQUIP_ITEM`, `EVENT_PLAYER_UNIT_EQUIP_ITEM`,
  `EVENT_UNIT_UNEQUIP_ITEM`, `EVENT_PLAYER_UNIT_UNEQUIP_ITEM`, with
  `GetTriggerUnit`, `BlzGetEquippedItem`, `BlzGetUnequippedItem`. An item picked
  up or dropped is told only when it comes to the unit or leaves it.
- **Given, pawned**: `UnitDropItemTarget` to a hero or a shop, from any place.
- **Death**: a hero keeps all but what drops at death (all, by the inventory's
  `inv2`). Another type (metamorphosis) and back, another owner: all is kept. A
  unit removed takes them with it.
- **The bag gone** (its ability taken off, the backpack dropped, given, sold,
  destroyed): what was worn, then what was in it, goes to the free slots of the
  inventory, the rest to the ground at the unit. The slots alone taken off: what
  was worn goes to the bag.
- `ChooseRandomItemExWithFilter`, `...AndIncludes`: the game's own choice among
  those of the type and the tag, 0 for none. `ITEM_TYPE_EQUIPMENT` there: any
  item with a type.

### The bag's panel

`src/game/equipment_panel.rs`; checked by `MAP=reforged-bags
tests/maps/reforged.sh` (clicks, their replay, a save loaded); games of two by
`MAP=reforged-bags-net tests/maps/frame-events-net.sh`, `reforged-bags-control`
(an ally, an observer), `reforged-bags-life` (its unit dies, is another's,
turns, loses its bag; items given, pawned); its looks by pictures.
Reforged's own panel is told of only in words, so the layout and the clicks are
ours, the art is 1.26a's of the player's race. Its three hooks are off till a
unit with a bag is chosen. A frame costs 17 µs with a bag, 51 with the panel
open and 30 places full, nothing in a map with no bags.

- **Opened** by the bag's button on the unit's card or by the one by the
  inventory's title (left of the word by its width as drawn, smaller by a
  longer one, above one too long: "Gegenstandsliste"); closed by them, by Esc, by another unit chosen. The 9 slots (only
  of a unit with `AEqu`), an empty one with a dim picture of its kind, around
  the name, the class and the level; under them the bag's places, 6 a row: 30
  fit, so nothing scrolls.
- **Left click** uses an item, puts on one with a type, takes off a worn one (a
  worn one that can be used is used). An item that wants a target asks for it as
  from the inventory.
- **Right click** picks an item up, as in the inventory, from there too; the
  next click puts it in a place of the bag, on the unit, in the inventory, on
  the ground, gives it to a hero or pawns it at a shop (the unit goes there).
  Two items change places. Esc puts it back, the panel stays. One that's gone,
  or whose unit is, leaves the mouse.
- The tooltip is the item's with its kind; charges and the cooldown's clock as
  in the inventory.
- **Who**: the unit's owner and an ally with full control. Others look at it
  where the game shows them the inventory, their clicks do nothing.
- Each deed is a command of the game, done by all in the same turn: a replay
  repeats it. The panel itself is the player's own, not saved, in no checksum.
  `BlzHideOriginFrames`, `ShowInterface` hide it, `BlzSetHUDScale` scales it.

### Destructables, doodads

`src/game/reforged_objects.rs`; checked by `MAP=reforged-objects
tests/maps/reforged.sh`, its rows by pictures (dead, raised, loaded too); a game
of two, one player's looks changed and no desync: `MAP=reforged-objects-net
tests/maps/frame-events-net.sh`; on a slope and in the fog of war, by pictures:
`tests/maps/reforged-objects-fog`. The hooks are off till a look is given (but
one that notes what's just made).

- **`BlzCreate[Dead]Destructable...`** (28): the game's own creation, then the
  looks. They're kept as it dies, is raised, is loaded.
- **A skin**: another destructable's model, texture, tint, shadow, animations
  and the name in the hint under the mouse, as Reforged's post says. The
  portrait, the life, the pathing, the sounds, `GetDestructableTypeId`,
  `GetDestructableName` are the first type's: the same for all players when the
  skins aren't. The variation is the skin's, the last one it has if there are fewer. A
  code of no destructable: nothing is seen, all the rest is there.
- **Roll, pitch** in degrees, as the facing: drawn, with the shadow, the mouse
  finds it as it's seen; the pathing and the circle under it don't turn. On a
  slope it leans from how its look stands there (the skin's `maxPitch`,
  `maxRoll`).
- **In the fog of war** a colour or a tint changed is seen once the place is:
  till then it's as it was last seen, killed or removed there too, and in a save.
  One changed at the very moment it's made is as it's made.
- **`SetDestructableColor`** the team's colour in the model (0 to 15, else
  nothing), **`SetDestructableVertexColor`** in place of the type's tint, alpha
  drawn; each part is brought into 0 to 255.
- **A doodad's number** is its place in the map's `war3map.doo` with the
  destructables of it left out, from 0; one there isn't: 0. The place is the
  game's, which may be a little off the file's. `BlzGetDoodadYaw` is in degrees, 0 to
  360, as UjAPI's. 1.26a's file has no pitch, roll or model's axes: 0, false.
- **`BlzSetSingleDoodadAnimation`** is `SetDoodadAnimation` for one; `SetDoodadColor`,
  `SetDoodadColorRect` find theirs as `SetDoodadAnimation`, `...Rect` do. The
  colour is kept for the model made anew, and saved.
- **Local**: colours, tints, doodads' animations, and the skin, lean and colour
  a destructable is made with may differ between players, if all of them make
  it.

### The interface: hidden, scaled, chosen units

`src/game/reforged_interface.rs`, `frame_hud.rs` (hidden, points, the scale),
`frame_light.rs` (the portrait), `frame_scroll.rs` (text areas). Checked by
`tests/maps/reforged-interface`; a game of two, one player's interface changed
and no desync: `MAP=reforged-interface-net tests/maps/frame-events-net.sh`.
Each is the player's own: nothing of the game's state, so `GetLocalPlayer()` is
safe. What's set is saved.

- **`BlzHideOriginFrames(true)`** hides the minimap and its buttons, the
  portrait, the clock, the hero bar, the info and resource bars, the upper
  buttons, the idle workers, the console's pictures. The command buttons, the
  chat and the messages stay, as in UjAPI; where the console was it's black (the
  world's frame isn't made bigger). A frame shown by the script while hidden is
  shown. `false`: all as it was. Hiding also
  keeps the script's places, as `BlzEnableUIAutoPosition(false)` does.
- **`BlzEnableUIAutoPosition(false)`**: the game's frames the script has placed
  aren't moved back by the game. In 1.26a that's the multiboard, the leaderboard
  and the timer dialog: each time one is shown the game puts it at the top right
  again. Their size stays the game's (a leaderboard grows with its rows). A
  script reaches them as children of `ORIGIN_FRAME_GAME_UI`, by
  `BlzFrameGetName`. The buttons, the portrait and the minimap the game doesn't
  place again on a new choice, so there it changes nothing.
- **`BlzSetHUDScale(n)`**: hundredths, 50 to 100 (others the nearest);
  `BlzGetHUDScale` 0.5 to 1. The console, the bars at the top, the minimap, the
  portrait and the clock are smaller and nearer the middle, the world has the
  whole window. The hero bar and the idle workers stay at the left edge. A frame
  the script has placed stays where it is. Black pictures (`BACKING`) are behind
  the console's holes, the portrait's only with nobody in it.
- `BlzEnableSelections(select, circles)` is 1.26a's `EnableSelect`; the two
  getters see that one's too. For one player only it's safe, as in 1.26a: what's
  let go is told to all games. `BlzEnableTargetIndicator(false)`: no arrows where
  units are sent.
- The minimap placed by the script is drawn where it's placed: 1.26a makes its
  picture's place once, `frame_hud.rs` makes it again.
- `BlzFrameSetScale` of a simple frame keeps its texts' size right: the game's
  own function (`0x6F60DCD0`) makes the font 0.6 of itself each time, also of a
  text made in a frame already scaled.
- `BlzChangeMinimapTerrainTex(path)`: any size, made 256 by 256; true if there
  is such a file.
- `BlzDisplayChatMessage(player, to, text)`: 0 all, 1 allies, 2 observers, 3
  one; any other no prefix. 159 bytes with the prefix and the name. No player or
  a null text: nothing.
- `SetPortraitLight(model)`: the portrait lit by a light model, as the
  `DNC...Unit` ones, by the time of the day; `""` the game's own again.
- `SaveFrameHandle`, `LoadFrameHandle`: the game's hashtable, in the place of a
  text tag's (`HaveSavedHandle` sees it).
- `BlzFrameToPixelX`/`Y`, `BlzPixelToFrameX`/`Y`: pixels as
  `BlzGetLocalClientWidth`'s and the mouse's, from the window's top left. The
  whole width is 0.8, a wide window's too. A frame's y goes up: 0.6 is pixel 0.
- `BlzTextAreaFrameSetAutoScroll(f, false)`: a text added leaves the area where
  it is.
- `BlzGetLocale`: `enUS`, `ruRU` ..., by the language of the game's texts
  (`UI\TipStrings.txt`). `BlzIsLocalClientActive`: the window has the
  keyboard. The two differ from player to player.
- `BlzGetAnimName`: `birth`, `stand` ..., small letters; `""` for one there
  isn't.
- **Origin frames** new here: a hero button's light (6), the two tooltips (11,
  12), the chat (13), the messages (14), the message above the panel (15), the
  simple frames' parent (18), the portrait's texts (19, 20: null until this
  player has had a unit in the portrait, so not the same for every player), the
  buffs' bar and its label (21, 22).

### Keys, the mouse, synced data

`src/game/reforged_input.rs`: the window's messages; keys and the mouse are
[the player's own](#what-is-the-players-own). Synced data goes to every player at
the same turn, a replay too, as the game's SyncStoredInteger sends a missing
value (the original game does nothing at that command). Checked by
`MAP=reforged-input tests/maps/reforged.sh` and, of two players,
`MAP=reforged-input-net tests/maps/frame-events-net.sh`.

- Of the mouse's moves the last is told, once a picture, and before a button or
  key after it.
- **Keys**: the meta keys are to be exactly those asked (Shift 1, Ctrl 2, Alt
  4; Cmd is Ctrl; the Windows key never comes). Shift's own press has 1. A held
  key repeats. `OSKEY_LSHIFT` and the like tell the side; an event of any key
  gives `OSKEY_SHIFT`. `EVENT_PLAYER_KEY` is both down and up
  (`BlzGetTriggerPlayerIsKeyDown` tells which); `BlzTriggerRegisterPlayerKeyEvent`'s
  `GetTriggerEventId` is `EVENT_PLAYER_KEY_DOWN` or `_UP`.
- What's typed in a chat or a map's field isn't an event; the release of a key
  pressed before it is. In a dialog and with `EnableUserControl(false)` keys and
  buttons are. The window left, all held is let go.
- **The mouse's place**: the ground under it, by the camera of the player who
  moved it; under the panel too; 0, 0 at the bar at the top.
- **Synced data**: prefix and data 255 bytes each, the rest cut; bytes, so a
  character split between two is whole again when joined. In the order sent.
  Sent but not come yet when a game is saved: not in the save.
- A synced event's data stays through waits, and in a save.
- The player's own, never for the game's state: `BlzIsKeyPressed`,
  `...MetaKeyPressed` (all of those asked), `...MouseButtonPressed`,
  `BlzGetMouseScreenPosX`, `Y` (pixels as `BlzGetLocalClientWidth`'s, from the top left),
  `BlzGetMouseFocusUnit`. `BlzSetMousePos` moves the system's pointer only of an
  active window.

### Special effects, a hero's glow

`src/game/reforged_effects.rs`; checked by
`MAP=reforged-effects tests/maps/reforged.sh`, its looks by pictures (rows
before the camera, the first of each unchanged). What's set holds from the
moment the effect is made, and is saved. A null effect or one gone: nothing, 0.

- **Local**: the setters may be called for one player (`GetLocalPlayer`):
  an effect's place and looks aren't in the game's checksum. Making,
  destroying and removing one may not.
- **Place**: absolute. `BlzSetSpecialEffectHeight` is `...Z`; X, Y, Z and
  `...PositionLoc` keep the other coordinates.
- **Turn**: radians, by the right hand: the roll about the effect's x first,
  the pitch about y, the yaw about z. A positive pitch leans it forward.
- **Size**: `...Scale` times `...MatrixScale`; a negative scale mirrors it.
  `BlzResetSpecialEffectMatrix` resets the matrix alone, not the turn.
- **Colours**: each 0 to 255, else nothing's done. The alpha stays when the
  colour is set.
- **Animations**: `BlzPlaySpecialEffect` plays the kind with the tags added;
  the ones by name take a text of words, as `SetUnitAnimation`, without the
  tags. Speed 0 holds a frame, a negative one goes back to the animation's
  start. `...Time` is seconds into the animation, `...AnimationBlendTime` 0 to 1.
- **Attached to something**: its place and turn aren't changed (the getters
  0), nor its colour and alpha, which are what it's on's. Scale, matrix,
  speed, time, animations and the player's colour are its own.
- `BlzRemoveEffect`: gone at once, without the animation of death.
- **The glow** (`AllowHeroGlowOnUnit`, `DisallowHeroGlowOnUnit`) is the team
  glow's texture, `BlzShowUnitTeamGlow`'s: seen only when both let it.
- An attached effect recoloured with its unit (`SetUnitColor`) has its own
  colour again in a loaded game: the game's own save, with no native of these too.

### Icons on the minimap, effects on buttons

`src/game/reforged_marks.rs`; checked by `MAP=reforged-marks
tests/maps/reforged.sh`, its looks by pictures. Only pictures, nothing of the
game's state: they may be made, hidden, destroyed for one player. Their handles
are numbers of ours; saved.

- **An icon** is a model as the game's pings are, over them and the camps'
  marks. It takes no clicks. Off the map it's held at the edge, as a ping.
- **`pingPath`**: a model (its `Stand` played), `.mdl` or `.mdx`, or a texture
  (drawn 0.012 by 0.012, as the game's own marks). Null or `""`: the game's
  ping, so Reforged's `CampaignMinimapIcon...BJ` show one (1.26a hasn't the marks
  they ask `SkinManagerGetLocalPath` for). A file there isn't: a handle, nothing
  seen, said in the log.
- **The colour** multiplies the picture's: a white one takes it whole. A part's
  lowest byte is taken, as `PingMinimapEx`.
- **`fogVisibility`**: the least the player must know of the place:
  `FOG_OF_WAR_MASKED` always seen, `_FOGGED` once explored, `_VISIBLE` while seen.
  By the place, on a unit too: an invisible one's icon is seen.
- **On a unit**: goes with it, hidden or not. Dead or removed: gone with
  `SetMinimapIconOrphanDestroy(icon, true)`, else it stays (at first).
- **`CreateCommandButtonEffect(id, order)`**: the light round a button whose
  autocast is on (the skin's `CommandButtonAutocast`), on every button of that
  ability and order while it's on the card, for whichever unit's selected. The
  two are named as in `TriggerRegisterCommandEvent`; 0 any ability. With the
  autocast on too, nothing more is seen. No such order: null.
- **`CreateLearnCommandButtonEffect`** is on a skill's button in the hero's menu
  of learning, `CreateUpgradeCommandButtonEffect` on an upgrade's.

### Sounds, music, dialogue

`src/game/reforged_sounds.rs`; checked by `MAP=reforged-sounds
tests/maps/reforged.sh`, what's played by the mixer's log
(`tests/maps/reforged-sounds/played.sh`, no sound made).

- `StartSoundEx` is `StartSound`: `fadeIn` does nothing, as in Reforged (its
  post). A sound's own fade is asked of `CreateSound`.
- **A sound's dialogue and face** (`SetDialogueSpeakerNameKey`,
  `SetDialogueTextKey`, the three `SetSoundFacialAnimation...`): kept with the
  sound and saved, nothing shown: 1.26a has no such talk nor faces. True for a
  sound, false for null. The getters give the text as it was set, a `TRIGSTR_`
  one too; none set, "".
- `SetThematicMusicVolume`: 0 to 127 (past them the nearest), for the thematic
  music playing and each one after; saved.
- `BlzSetThematicMusicAbsoluteVolume`: the same, but the volume groups don't
  change it; the player's own volume of music does. A later
  `SetThematicMusicVolume` ends that. Reforged's post says nothing of it: this
  is by the name.
- `BlzPauseThematicMusicOnFocusLost(true)`: the thematic music stands still
  while the game's window is in the background, and goes on from there. Not
  asked, it plays on, as in 1.26a. By the name too.
- **Volume groups 8 to 14** (`SOUND_VOLUMEGROUP_CINEMATIC_...`): their volumes
  are kept and saved, and nothing's heard of them: no channel of 1.26a is of
  these groups. A cinematic's sounds are made quieter by the groups of their
  channels, 0 to 7. A number past 14 does nothing (1.26a's own native writes
  past its table for any from 8).

### The camera, what's drawn of the world

`src/game/reforged_camera.rs`; checked by `MAP=reforged-camera
tests/maps/reforged.sh`, its looks by pictures; two players, a camera each, by
`tests/maps/reforged-camera-net/build.sh`, then `MAP=reforged-camera-net
tests/maps/frame-events-net.sh`. The camera is each player's own: all of this
may be done for one player, whose clicks go by their own view. Saved, what's on
its way too. Its hooks are on only as a map uses them: 0.15 ms a frame with all
of it, the game's own code in them counted.

- **`CAMERA_FIELD_NEARZ`** is 1.26a's own field. The next six are ours, by the
  same natives (`SetCameraField`, `AdjustCameraField`, `GetCameraField`,
  `CameraSetupSetField` ...), in time too. A setup applied sets them all: 0 when
  it says nothing of them. `ResetToGameCamera` puts them to 0.
- **`LOCAL_PITCH`, `LOCAL_YAW`, `LOCAL_ROLL`** turn the camera where it stands,
  after its own angles: up, to its left, and as `CAMERA_FIELD_ROLL` leans. What's
  under the pointer goes with the picture. Degrees in, radians by
  `GetCameraField`, as the other angles.
- **`ZABSOLUTE`**: the target's height itself in place of the ground's;
  `CAMERA_FIELD_ZOFFSET` is added. 0: off.
- **`DEPTH_OF_FIELD_DISTANCE`, `_SCALE`** (`CameraSetFocalDistance`,
  `CameraSetDepthOfFieldScale`; not under 0) and **the camera's type** (a
  setup's too) are kept, nothing drawn by them. The renderer has no blur to use:
  the ambient occlusion's (`fs_blur`, `src/win/d3d8/gpu.rs`) is 3x3, of the
  occlusion alone; depth of field needs passes of its own over the world's
  picture, before the interface.
- **`BlzCameraSetupApplyForceDurationSmooth`**: the fields and the target gain
  speed for the ease in, lose it for the ease out, both cut to fit the
  duration; without them it's even. Speed over an ease, 0 to 1:
  `(1 + f) u - f u²`, `f` the smooth factor, not under -1. A field set on the way,
  a pan, `StopCamera` end it, for that field or for all.
- **`SetCameraFieldControlledByInput`**: whether the wheel, Insert and Delete
  change the field. True at first for 0 to 6; one of ours made true goes to 0
  with them. `NEARZ` they never change.
- **`BlzSetCameraAllowsHotkeyTargetLock(false)`**: a group's, a hero's key
  pressed twice, an idle worker's pressed once, and clicks on the icons of the
  two, don't bring the camera to the unit.
- **`AddCameraBlocker(rect)`**: the camera's target is put out of the rect at its
  nearest edge within the bounds, by whatever moves it. The rect moved, the
  blocker moves; removed, it's gone. `EnableCameraBlocker` turns one off and on, and
  adds one there isn't.
- **`BlzShowTerrain(false)`**: no ground, water, shadows on them, tracks, nor the
  marks under buildings. **`BlzShowSkyBox(false)`**: black in the sky's place.
- **`BlzHideCinematicPanels(true)`**: the frame of the cinematic mode (its bars,
  portrait, text) isn't shown; the world isn't drawn wider.

### The fog, checkpoints, the rest

`src/game/reforged_world.rs`; checked by `MAP=reforged-world
tests/maps/reforged.sh`, the checkpoints' files by `tests/maps/checkpoints.sh`,
the fog's looks by pictures (`tests/maps/reforged-fog/shots.sh`), a game of two
by `tests/maps/reforged-world-net/build.sh`, then `MAP=reforged-world-net
tests/maps/frame-events-net.sh`.

- **`BlzSetTerrainFogStyle`, `...ZStart`, `...ZEnd`, `...Density`, `...Color`**
  each change one value of the game's own fog, that of `SetTerrainFogEx`. A
  density under 0 is 0, a colour's part is cut to 0..1.
- Ours over it, by our shaders alone (`src/win/d3d8/terrain_fog.rs`; the OpenGL
  renderer draws the game's five values, the new styles as style 1):
  - **`...HeightStart`, `...HeightEnd`**: a layer, whole up to the first height
    of the world, none from the second on. Not above the first (0 and 0 at
    first): everywhere.
  - **`...LinearStart`, `...LinearEnd`, `...MaxLinearDensity`**: a second linear
    fog over any style, of the same colour, not more than the last (0 at first:
    none; 1 hides all).
  - **`...DrawOverSky(true)`**: the sky under the fog as if far off. A layer
    fogs it up to about the horizon.
  - Styles 3 (`HEIGHT`: the fog between the eye and the place is summed up
    through the layer, so a layer is seen from above and inside), 4 and 5 (as 1
    and 2, from the start's distance on). `SetTerrainFogEx` takes them too.
  Water is fogged as the ground beside it, its reflections and what's seen
  through it (the sky past the map's edge) too. Units, trees and effects the
  same, but for what 1.26a never fogs, by any fog: particles that add
  light (`Additive`: a fire) and what its model says is `Unfogged` (a fire's
  smoke, the waves at a shore).
- **`SetTerrainFogExV`** sets all but the second fog's most and the sky.
- `SetTerrainFogEx` leaves the layer, the second fog and the sky as they are;
  **`ResetTerrainFog`** takes all away: the game's own fog is back, not the
  map's.
- The fog is a player's own: it may be set for one. Saved. All of ours costs
  0.2 to 0.4 ms of the GPU a picture (8.2 to 8.5 without; 2880x2160, all ground,
  a Radeon Pro 5500 XT); a map with none of it, nothing measured.
- **`BlzIsTerrainPathableEx`** is `IsTerrainPathable` that sees buildings, units
  and destructables too: like it, true where one can **not** go.
- **`SaveGameCheckpoint(name, show)`** is `SaveGame` as often as wanted
  (1.26a's saves once a game): a game of one only, not in a replay. `.w3z` is
  added when it isn't there; `show` writes the game's "Saving Game..." among the
  messages. Loaded, the game goes on after the call. The next checkpoint past
  **`SetMaxCheckpointSaves`** (5 at first, not under 1) deletes the oldest.
  Which files are checkpoints is in `checkpoints.txt` beside them (their size
  and time): only those are ever deleted, none changed since.
- **`ParseTags`** gives a text with its `<AHhb,DataA1>` worked out, as in a
  tooltip.
- Not there, 1.26a having nothing for them (no native is a stub: the linter
  shows what isn't supported): `SetEnemyStartLocPrio`,
  `SetEnemyStartLocPrioCount`, `BlzResetUnitTalents`, `SetCinematicAudio`,
  `BlzSetCinematicEnabledDE`, `BlzStartRecording`, `BlzEndRecording`,
  `Automation...`, `BlzLockHUDScale`, `BlzUnlockHUDScale`, a list of reals or
  truths added to or taken from (`Blz[Add|Remove]Ability[Real|Boolean]Level...`),
  `Blz[Set|Get]MinShadowCastingPointLightCount` (whose lamps cast shadows is the
  player's settings).

### The ground and its water

`src/game/ground_places.rs`; checked by `tests/maps/ground`.

| | |
|---|---|
| `GetTerrainHeightAt(x, y)` | the ground's height |
| `IsWaterAt`, `IsWaterDeepAt` | water over it; as deep as the game calls deep |
| `GetWaterHeightAt`, `GetWaterDepthAt` | where the water's top is, how far under it the ground; 0 without water |
| `IsShoreAt` | dry, with water at a corner of its cell |
| `GetSurfaceHeightAt(x, y)` | what's seen now: `GetLocationZ` with no location |

- **All but the last are the same for all players**, for what the game goes by:
  of the ground as the map has it. Craters and waves go by each player's frames,
  and a permanent crater is put into the ground by them too, so none is counted;
  a point's height before the first is kept (in a save too).
- **`GetSurfaceHeightAt`** has craters, waves, bridges and the water over them,
  each player's own: for what's only looked at (an effect's height), never for
  what units do.
- Off the map: 0, no.

### The game's rules

`src/game/game_rules.rs`; checked by `tests/maps/game-rules`. The game's side: the
same for all players, kept in a save, the game's own again for the next map.

| | First | Within |
|---|---|---|
| `Get/SetMoveSpeedMinAllowed`, `-MaxAllowed` | the map's constants (150, 400) | 1 to 5000 |
| `Get/SetAttackSpeedMinBonus`, `-MaxBonus` | 0.2, 5: times faster, not what's added | 0.01 to 100 |
| `Get/SetVisionMax` | 1800 | 0 to 10000 |

- **Bounds**: one out of reason is brought within it, one that's no number changes
  nothing. Those of speed are for units whose type sets none; over 522 too; every
  unit's speed is worked out again at once. The least over the most: the most wins.
- **`IsWidgetTargetAllowed(who, target, flags)`**: as an ability with these targets
  allowed asks; what the flags say nothing of is as in the object data (alive,
  no matter whose ...). `who` may be null. The flags: `TARGET_FLAG_...`.
- **`GetSpellTargetWidget`**: of a spell's event, a unit, an item or a destructable.
- **`CreateBuilding`**: a building just begun, no builder, nothing paid, nothing
  given back if it's cancelled. By `Ex` it goes up by itself or not, workers
  may help or not (who builds so, a peasant: `repair`). With neither it stands
  till `UnitSetConstructionProgress`. What's no building: null.
- **`DeactivateWidgetCollision`, `ActivateWidgetCollision`**: a unit, a building, a
  tree out of others' way and back. `isPathingObstacle`: whether ways go round what
  has no footprint (a unit); `liveFootprint` false: the dead one's (most have none);
  `causeInterferenceEvents`: whether it's told of what bumps into it.
- **`GetMiscDataString(section, key, index)`**: a constant's text (`MiscData.txt`,
  `MiscGame.txt`, the map's own first), "" for none.

### The water

`src/game/reforged_water.rs`, drawn by `src/win/d3d8/water_look.rs`; checked by
pictures (`tests/maps/reforged-water/shots.sh`: what changes nothing is compared
to the byte, the save loaded).

Reforged's 12 natives of its HD water work on 1.26a's. World Editor writes
`SetHDWaterParamsEx` in every map's `main`: with its first values (white, on,
20, 0, 100, 10, 0, 50, 100, 100) the picture is the game's to the byte, and costs
nothing. All but the colour are 0 to 100, cut to it.

| What | First | Does |
|---|---|---|
| `...Color`, `...ColorOverride` | white, on | multiplies the water's colour, with `SetWaterBaseColor`'s: white changes nothing, the water's own blue by depth stays under it; off: not used |
| `...MinOpacity`, `...MaxOpacity` | 0, 100 | the opacity of the shallowest and of the deepest, what's between as the game's depth has it; the greatest wins over a least above it. `SetWaterBaseColor`'s alpha is over both |
| `...EdgeSoftness` | 50 | the shore's fade: less, the water is dense nearer the shore; more, later. By the depth the game keeps at the ground's points, 128 apart: a wide shallow changes whole |
| `...Reflectivity` | 10 | 0 nothing mirrored, 100 a mirror from any angle |
| `...EnvMapStrength` | 100 | how much of the same: ours mirrors what's on the screen, not the sky, so it can only weaken it |
| `...WaveStrength` | 100 | how much the ripples bend what's mirrored, 0 smooth. The water's own moving picture stays |
| `...Emissivity` | 0 | the water's own light, day and night; darkened by the fog of war |
| `...VertexDisplacement` | 20 | 1.26a's water is flat: to 20 it stays so, above long waves, up to 28 up and down, lower where it's shallow |

- The picture alone, a player's own: may be set for one. The water's height for
  units, depth and pathing stays. Saved; a new game begins with the first values.
- A shore's foam is models of the game's: none of it changes them, nor what's
  under the water.
- The player's reflections off (`WC3RUN_REFLECTIONS=0`): those three do nothing.
- All of it at once costs no more of the GPU than was measured without (about 12
  ms a picture either way, runs differing by 1 to 3; 2880x2160, a view over water).
- The OpenGL renderer has what the vertices can: the colour, the opacity, the
  fade (coarser), the waves (with no light on them).

### Projectiles

UjAPI's (`src/game/projectiles.rs`), on the game's own missiles: `projectile`
(a `war3image`), 121 natives, four events. Checked by
`MAP=projectiles tests/maps/reforged.sh`. A null projectile or one gone:
nothing, 0. Everything but what it plays now is every player's the same, and
saved.

- **Made**: `CreateProjectile(class, x, y, z, facing)` stands at its place,
  seen, till it's launched. Its class is the game's: `'B-Mi'` hits its target,
  `'B-Ms'` with a splash, `'B-Ar'` where it falls (artillery), a spell's
  (`'MHtb'`), a line's, a bouncing one as `'B-Mi'` or `'B-Ar'`, with nothing more; `'+wbu'`
  (`PROJECTILE_TYPE_BULLET`) only flies. Those along the ground (`'+wbp'`'s: a
  shockwave) can't be made: null; ones of the game's are told of and read.
- **Of a weapon**: `SetProjectileUnitData(p, unit, 0 or 1)` gives the unit as the
  source, its damage (the most, with no green bonus), types, speed, arc, model,
  areas. Each has a setter.
- **Launched** at a widget it follows, at a point, or (`LaunchProjectile`) at what
  was set. `SetProjectileTarget`, `...TargetPosition...`, speed, arc, place in
  flight: it flies on by that from where it is. At speed 0 it's there at once.
  What it does then is the game's: damage with the source's events, armour, the
  death's animation. At a point a `'B-Mi'` hits nobody.
- `KillProjectile`: dies where it is, hits nobody, no event. `RemoveProjectile`:
  gone at once.
- **Place**: z is absolute, `...Height` over the ground. **Turn**: degrees, a
  pitch over 0 nose up; in flight by where it goes. Colours are ARGB.
- **Animations**: by words as `SetUnitAnimation`, by number (one the model hasn't:
  nothing), held (`SetProjectileAnimationFrozen`). `...CurrentAnimation...`,
  `...OffsetPercent` (0 to 1) are this player's screen's: nothing of the game's
  is to go by them.
- **Events**: `EVENT_PLAYER_UNIT_PROJECTILE_LAUNCH`, `..._HIT`,
  `EVENT_UNIT_PROJECTILE_...`, of the source's owner and the source, the
  player's first; of attacks and spells too. HIT is before the damage: killed,
  removed or launched again in it, the projectile does none. One with no source
  is told to nobody. After a wait `GetTriggerProjectile...` answer as before it.
- `EnumProjectilesInRange`, `...InRect`: the filter, then the code, for each, in
  the order made; those standing and flying, the game's too.

## Strings

Two sets (`src/game/texts.rs`), never mixed; `string-bytes`, `string-characters` in
`tests/maps`:

| | by bytes | by characters |
|---|---|---|
| how long | `StringLength` (1.26a) | `StringCharLength` |
| a part | `SubString` (1.26a) | `StringCharSubstring`, `StringCharAt` |
| searched | `StringContains`, `StringFind`, `StringFindFirstOf`, `...FirstNotOf`, `...LastOf`, `...LastNotOf` | the same with `StringChar...` |
| how many times | `StringOccurrences` | `StringCharOccurrences` |
| changed | `StringReplace`, `StringInsert`, `StringReverse`, `StringTrim`, `...Left`, `...Right` | the same with `StringChar...` |
| the case | `StringCase` (1.26a) | `StringCharCase` |
| a character's number | | `StringCharCodeAt`, `StringFromCharCode` |
| from one to the other | `StringByteToChar` | `StringCharToByte` |

- Places are from 0, in the set's own unit, -1 for none; a part's end isn't in
  it. A place off the string: a part is what there is of it, `StringInsert`
  leaves the string, a number is -1.
- A character is a code point of UTF-8 (an accent put over a letter is one of
  its own). `StringReverse`, `StringFindFirstOf` of bytes break what isn't Latin.
- `caseSensitive` false: the Latin letters' case by bytes, any alphabet's by
  characters. What's given keeps its own.

## The game's reading of its files

### `.txt` tables (BNI)

`wc3-run ini <game> <file> [section:key ...]`: Game.dll's own parser alone
(+0x4d18d0 a table made, +0x4d26d0 → +0x4d23e0 the file parsed, +0x4d2360
its values split, +0x4d1eb0 a key read back: ECX the table, EAX the key, ESI
the index, the stack the section). What it gives is bni-rs's reference
(`bni-rs/test/game`, `make.py`):

- the line's first character decides (no indentation), `//` only starts a
  line, nothing trimmed;
- `[` without `]` is no header; a key's first character is never its `=`;
  names in any case;
- a repeated key's fields are added (the first wins); an empty value is no
  setting.

**The game reads its tables with ours** (`src/game/tables.rs`,
`Table_Parse`, on by default; `WC3RUN_ORIGINAL=1` keeps the game's). A text
not UTF-8 is left to the original. Checked by `WC3RUN_SELFTEST` on texts of
every rule; not shadowed (it fills a table).

### FDF

`wc3-run fdf <game> <file.toc> [frame ...]`: Game.dll alone, its archives
opened (`WC3RUN_FDF_MPQ=<mpq>` over them: test files), the glue's 7 frame
types registered as the engine's start does (+0x5d84b0, the table at
+0x875bf0), the toc read as the engine reads FrameDef.toc (+0x5c8510: its
tables of strings +0xacd214, +0xacd23c and of frames +0xacd264 emptied, then
+0x5d8de0), what it says given; each frame named is then looked up
(+0x5c7920) and said with its type's number and the types whose statements it
takes (+0x48, fdf-rs's `types.txt`).

How it reads (the UI project's README has the rest):

- keywords in their case only (a file starting `frame` gives nothing and
  says nothing), frame types in any case;
- an error stops the rest of its file (the frame it was in kept);
- `INHERITS` only of a frame above;
- only a toc's files' top-level frames are in the table (an `IncludeFile`'s
  and children aren't);
- a `String` whose `Font` isn't a file crashes the game as it's measured
  (+0x60cfb0): its simple frame's `DecorateFileNames` is what makes a skin's
  name one.

What the game gives, for fdf-rs and wc3-rs to be checked against:

- **What it reads, written again**: `WC3RUN_FDF_DUMP=1`, as FDF, from its
  tokenizer's tokens (+0x5f0b1f), its dispatcher's top-level words
  (+0x5d44e5) and its frames' parser (+0x5f0490), each file between `//
  file` and `// end of file` (+0x5d4527, +0x5d4631), the log in place:
  fdf-rs reads the game's files the same.
- **The layout of its own frames**: `tests/maps/fdf-layout.sh <game>
  <out.json>`: every in-game frame its FDF files define (`src/names.j`, made
  by `gen.py`; `skip.txt`: QuestDialog, whose class the game crashes making
  twice), for fdf-rs's `layout.rs`.
- **The models an FDF names**: `tests/maps/fdf-models.sh <game> <out
  folder>` (its map built first: `wc3 build --project
  tests/maps/fdf-models`): a frame for each way to say one, the tree,
  pictures and a dump of the drawing, for wc3-rs's Frames view (UI's README,
  "Models in an FDF").
- **Frames made by code**: the same script, `code-frames` its third
  argument, for wc3-rs's Console view of a function that makes frames.

### JPEG textures

`src/game/jpeg.rs`: ijl15.dll isn't loaded, nor needed; its three functions
Game.dll imports (`ijlInit`, `ijlFree`, `ijlRead`) are ours, decoded by
blp-rs's `ijl` as the library does, to the byte (emulated, the library was
most of a map's loading).

- Any Huffman JPEG of 8 bits (one to four channels, subsampled, several
  scans, progressive, restarts); the channels it has not are left as they
  were in the bitmap. One with no end (EOI) or broken is refused, as the
  library does.
- Known difference: a progressive one asked for in a bitmap over a block
  larger than itself, past the picture's edge.
- `WC3RUN_IJL=1` loads the library from the game's folder, its `ijlRead`
  replaced (`WC3RUN_ORIGINAL=1`: not); with `WC3RUN_SHADOW=1` the library
  decodes, ours too, compared. Any JPEGs: `examples/ijl.rs`.

## Left

- The features in saves, replays and the lobby: a replay opens its map, so
  has its features; a client without one isn't refused yet.
- A map's say in the drawing: natives (shadows off with the camera in a
  building ...), over the player's, reset as a map opens (`MapGraphics`).
- A language of our own on our VM, later (wc3-rs's `docs/our-vm.md`).
- Transitions: on Windows compiled, not run; Linux not at all; the 30 s end
  not checked in the game.
- Not checked in the game: a dialog's OK and Cancel; a STATUSBAR's value (a
  model's); a SIMPLEBUTTON's own texts; a font's second flag; an animation's
  flags but 0 and 2; the system's cursor put back by the cage (a hand's
  mouse, the launcher's view, Windows and Linux).
