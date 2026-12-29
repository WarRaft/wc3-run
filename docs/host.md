# In a host's window, a mod's DLLs, the display

The game run inside another program (the launcher), UjAPI's original DLLs
loaded into it, and the pixels it draws.

## In a host's window

A program may run the game in its own process: `wc3_run::play` (what `wc3-run
<folder>` does) on its main thread, `cpu::new()` called before AppKit maps
into the low 4 GB and the binary linked as wc3-run is (`build.rs`). The game
then has no window of winit's, or one that's the host's child:

- **macOS** (`src/win/host/embed.rs`): `win::host::embed(view)` before
  `play`: the game draws in the host's `NSView`, its pixels the game's
  resolution. Views the host lays over the game's work on. Keys are the
  game's while its view is the window's first responder: a text field of the
  host's clicked takes them, the game clicked takes them back.
- **Linux** (`src/win/host/embed_linux.rs`): `win::host::embed(EmbedParent {
  kind, at, size, scale, screen, pump })`: the host's window's surface
  (Wayland: `wl_display*`, `wl_surface*`; X11: `Display*`, the XID), the
  game's place in it and size (logical pixels), the scale, the screen, and
  `pump` (the host's events taken, none waited for: GTK's main context
  iterated).
  - The game draws in a Wayland subsurface or an X11 child window, neither
    taking input. The subsurface's place is the host surface's state: wc3-run
    commits that surface after placing it (GTK commits only when it draws
    something new).
  - The host's widget gives the game its events: `embed_mouse(x, y)` (the
    widget's logical pixels), `embed_left`, `embed_button`, `embed_wheel`,
    `embed_key(vk, pressed, text)` (Windows' virtual keys), `embed_focused`;
    `embed_move(x, y)` when the widget moves in its surface.
  - The host draws without OpenGL (GTK: `GSK_RENDERER=cairo`): X11's EGL
    refuses wgpu's GL context while GTK's is current on the thread
    (BadAccess).
- **Windows**: `win::host::embed_in(hwnd, at, size)`: the game's window of
  winit's a child of the host's (`with_parent_window`), at `at` in its client
  area, `size` its pixels; its events its own. The game is active while the
  host's window is the foreground one (a child's focus goes to the host's
  fields: its `Focused` events are ignored).

For all of them:

- `win::host::ask_close()` is the window's close.
- `win::host::set_muted(true)`: the game unheard (it plays on: a host hiding
  it till its map loads).
- `win::on_exit(f)`: what the game's `ExitProcess` does instead of ending the
  process.
- **The host's window made larger or smaller**: `embed_resize(at, size)`
  (Windows: pixels; Linux: logical; macOS: the view's own size, followed at
  each pump). The game keeps the resolution it started with: its picture is
  scaled into the new size, its shape kept (black beside it), the mouse the
  same way back.
- **Alt+Enter** (macOS: Ctrl+Cmd+F too) isn't the game's:
  `on_fullscreen_key(f)`, called from inside a pump: post, don't act there.
  The game's own window goes borderless on its monitor itself.

## A mod's DLLs

**UjAPI's original DLLs run in the emulator** (`src/mods.rs`; off unless
asked):
`WC3RUN_MODS=<.../UjAPIFiles/UjAPI.dll>[:<.../Modules/AngelScript.dll>...]`
(`;` between on Windows), or `-mod <path>` in the arguments; whole paths, the
files anywhere.

- There is no launcher: they're loaded before `GameMain`, and UjAPI.dll's
  pipe (`\\.\pipe\UjAPI_Warcraft_Server`) has our message waiting in it, the
  one that starts its natives (`startnatives`: it opens the `UjAPI.mpq`
  beside it, whose common.j declares them; without the message it loads and
  does nothing).
- With a mod the game's code is its own: no replacement of ours, the game's
  JASS VM, none of our natives (`mods::on`). A map with UjAPI's natives isn't
  in our VM's sandbox.
- UjAPI makes a folder `UjAPI` in the game's.

**AngelScript maps** (`Modules/AngelScript.dll` after UjAPI.dll): it makes its
own pipe (`\\.\pipe\UjAPI_AngelScript_Client`) and waits there for our
`UjAPIstartAngelScript`, then sets its natives up by a timer of the game's
window (a timer runs on the window's thread, whoever sets it), and runs a
map's `war3map.as`: the root's, else `Scripts\war3map.as`; no `war3map.j`
needed. Such a map loads in 10 to 15 s here (the JIT meeting the compiler).

Tried: the menu; a map calling its natives (units, effects, frames, text); a
common map's script, the same lines as without it; a map of ours (`[build]
script=as`) against the same one in JASS; its author's Anime Character Fight
v3.1d_Rework into the game (the hero picker, a hero picked by
`WC3RUN_SCRIPT`, not played on).

### Fixes to UjAPI's DLLs

`src/ujapi_fixes.rs`, all of them there. Its author tests on the original
game; compatibility with ours is ours to see to. We ship one certain version
(UjAPI 1.1.41.415, AngelScript.dll 2.1.0.90) and write over it in memory as
it loads, their files unchanged; no switch of their own, UjAPI's presence is
the one.

- Each knows the bytes it replaces: another version's run without it, with a
  warning ("not fixed"). **With a new version, look each up again.**
- A map that needs one doesn't run with UjAPI elsewhere until its author has
  it too. (So wc3-build writes no names in `config`, though that's fixed
  here.)

What's fixed:

- the script run: the root's `war3map.as` before `Scripts\`'s (theirs is the
  other way; Anime Character Fight has both, `Scripts\`'s with no `config`
  nor `main`);
- `#include`: beside its file, then from the map's root (theirs: the first
  only);
- a native's `bool` is 0 or 1 (`B2S(a == b)` of handles was `false`);
- `TriggerSleepAction` in a function the game calls (a trigger's action) was
  never woken; after it what the game answers of the event
  (`GetTriggerUnit()`) is as before it;
- a string given to a native in `config` closed the game.

### What `win/` has for them

A DLL built with today's MSVC (UjAPI's, its C runtime in it) asks Windows for
more than the game does. Each part is a file of its own in `src/win/`, said in
its comment: `files` (by wide names and by handle; paths are `fs`'s alone; a
device's name, `\\.\pipe\...`, `CONOUT$`, is no file), `nls`, `slim`, `tls`,
`virtual_mem` (pages' protections are notes, nothing enforces them),
`process`, `version`, `resource`.

- Refused, with Windows' error: other processes, consoles, others' named
  pipes, a running thread suspended, another thread's registers. A loaded
  mod's own pipes are ours (`mods::pipe`). The environment is the guest's own,
  empty as it starts.
- `ExitThread`: its thread's first call is made to return; in a callback the
  thread sleeps for good.
- A name the C runtime asks for and does without (`api-ms-win-*`,
  `GetTempPath2W`, `AppPolicy*`) is NULL.

Checked: `tests/ujapi.rs`: every import of UjAPI's DLLs is there
(`WC3_UJAPI`, else `../UjAPI/UjAPIFiles`; exceptions apart).

## The display

The game draws the display's own pixels: on a Retina display (scale 2) a
window of 1440x1080 points is 2880x2160 pixels, and the game is told that
size (the registry's `Video\reswidth`, `resheight`, its display modes, the
size Windows gives a window made with `CW_USEDEFAULT`, which is what it
renders at in a window), so its text is drawn at that size, sharp, not drawn
at 800x600 and stretched.

- With `-window` the window is 4:3, three quarters of the display's height;
  `-windowsize W,H` sets it in points (`WC3RUN_SIZE=WxH` over it, a
  test's), `-windowpos X,Y` its top left corner from the main screen's
  (points, less than 0 on a screen to the left; Wayland lets no program
  place its window). Ours, taken out of what the game is given.
- Without it, as the game: the whole screen (borderless), the game at the
  screen's pixels (not in a host's window, nor with `WC3RUN_BACKGROUND`);
  Alt+Enter goes to the window asked for.
- A window made larger or smaller (maximized) keeps drawing: the surface
  follows it, the back buffer drawn in its middle, its proportions kept
  (`host::view`), the mouse mapped back. The mouse comes in the game's
  pixels.

## Left

- With a mod: our replacements back one at a time.
