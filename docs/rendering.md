# Rendering

Direct3D 8 is drawn with **wgpu** (Metal, Vulkan, DX12, GL). How each part
works is in its file's own comment; here: what there is, its switches, the
decisions and what the code doesn't say. Graphics are the player's choice
(`WC3RUN_*`, the launcher's settings) or the map's say; nothing here writes
the game's state, so replays play turn for turn the same.

## The parts

| Part | Where | Switch |
|---|---|---|
| the fixed-function pipeline as shaders, buffers, textures | `src/win/d3d8/gpu.rs`, `res.rs`, `device.rs` | `WC3RUN_RENDERER=gl`: the OpenGL one, a reference |
| the render thread: passes encoded, submitted, shown | `src/win/d3d8/render.rs` | `WC3RUN_RENDER_THREAD=0` |
| pictures at a beat of the render thread's own, what moves put farther between the game's frames; the camera a frame behind, the cursor where the system has it | `src/win/d3d8/between.rs` | `WC3RUN_BETWEEN=0`, a rate instead of the screen's (`host::refresh_rate`), `=check` (the moves at the frame's own time against its uniforms, what they foretell against the next frame; `<shot>.between.bmp` beside a shot) |
| copies of models: one drawn by the game, the rest by its draw | `src/game/scene.rs` | `WC3RUN_SCENE=0`, `=check` |
| the ground, its cliffs, the fog of war: the triangles of one texture in one draw | `src/game/ground.rs`, `draw_parts` in `src/win/d3d8/gpu.rs` | `WC3RUN_GROUND=0`, `=check` (every draw against the game's: triangles, texture, uniforms; the layers' order) |
| the water's vertices, the look a map gives it | `src/game/water.rs`, `src/win/d3d8/water_look.rs` | by `WC3RUN_GROUND` (the vertices) |
| copies next to one another in one instanced draw, up to 64 (their matrices where a skinned draw's bones are) | `draw_run` in `src/win/d3d8/gpu.rs`, gathered by `src/game/scene.rs` | `WC3RUN_INSTANCES=0`, `=check` (a frame in 100 drawn both ways, the pixels compared) |
| a pixel's light only where it's seen: the depth of what's whole first, the alpha test before the light ([performance](performance.md)) | `Spare`, `First` in `src/win/d3d8/gpu.rs`, `render.rs` | `WC3RUN_SPARE=0`, `=check` (a frame in 100 drawn both ways, the pixels compared) |
| bones by the GPU | `src/win/d3d8/skin.rs` | `WC3RUN_SKIN=0`, `=check` |
| models, selection circles and the ground's other pictures, health bars, particles, ribbons drawn smooth between the game's 25 ms steps | `src/game/smooth.rs`, `particles.rs` | `WC3RUN_SMOOTH=0`, `=log` (how even they go; whether a circle and its unit step in one frame) |
| which stage of the world a draw is of | `src/game/stages.rs` | |
| models at the screen's edges, their shadows kept | `src/game/view.rs` | |
| the lamps: every light of the world | `src/win/d3d8/lights.rs` | `WC3RUN_ALL_LIGHTS=0` |
| the screen's transitions | `src/win/d3d8/transition.rs` ([extensions](extensions.md)) | |
| the layers view, the frames' tree | `src/win/d3d8/layers.rs`, `src/game/drawers.rs`, `src/game/inspector.rs` | `WC3RUN_LAYERS=1`, `WC3RUN_INSPECT=<port>` |

What each costs, how it's measured, what was tried for speed:
[performance.md](performance.md).

The stages (+0x395620's first argument): 0 sky, 1 ground, 2 fog of war, 3 and
4 the ground's and water's shadows, 6 weather, 7 selection circles, 9
footprints, 10 doodads, 11 units, 13 destructibles, 14 water, 15 the
interface's bars, 18 buildings, 19 ubersplats, 20 lightning, 21 floating
text. Outside them: the interface, the portrait.

## Rules

- **Uploads** go through a staging belt (`uploads`), never
  `queue.write_buffer`/`write_texture`: those make a Metal buffer a call and
  free it. A texture or buffer written again after a draw used it ends the
  batch first.
- **Whatever else uses the queue or the picture** (a shot, the layers view,
  joining's words, the surface configured again) waits for the render thread
  first (`Handle::settle`).
- **The depth buffer is read as `texture_2d<f32>`**, unfilterable
  (`textureLoad(...).r`), never as `texture_depth_2d`: naga's GLSL makes that
  a `sampler2DShadow` with no `texelFetch`, and on GL every pipeline reading
  it is invalid (a black screen). Every backend is to give one picture
  (`WGPU_BACKEND=gl` etc. picks one; the Linux VM has virgl's GL and
  llvmpipe's Vulkan).
- **A copy's check compares data, not the picture**: vertices never written
  while the data was right were seen only on the screen. Look at a shot too
  (`WC3RUN_SHOT`, a script's `shot`).
- **Copies in one draw keep the order**: a piece of several layers is drawn
  layer by layer only if its first writes the depth of the whole mesh
  (`by_layers`); blended ones join only neighbours. Every position is
  `@invariant`: a layer drawn as copies lies on one drawn alone.
- **A pixels' check that says 0 proves nothing alone**: look for `ERROR` in the
  log (an invalid shader draws nothing both ways; `cargo test shaders` reads
  them all with no GPU) and that the way checked is in the GPU's time by
  stages.
- **The depth drawn first is `vs`'s to the bit** (`vs_first`, `@invariant`):
  what's changed in one's place is in the other's.
- What stands for a skinned mesh's vertices ends when a *vertex* buffer is
  locked again; the indices' is locked between them and the draw.

## The picture

- **Its size**: the window's pixels (Retina's 2880x2160 for 1440x1080
  points), not the game's. Multisampled (`WC3RUN_MSAA`, 4), textures
  anisotropic (`WC3RUN_ANISO`, 16; mipmaps linear then).
- **Sharper** (`WC3RUN_SHARPEN`, 0 to 1, 0.5; 0 off): the frame copied to the
  window through AMD's contrast adaptive sharpening (FidelityFX CAS): the
  game's textures are small (a ground tile 128 pixels) and spread smooth over
  the window's. Not in `WC3RUN_SHOT` (the back buffer's).
- **Textures in 32 bits** (`texcolordepth` 32 in the registry): left to
  itself the game uploads most in 16. `WC3RUN_TEXLOG=1` logs each upload;
  `WC3RUN_VIDEO=texquality=2,miplevel=0` gives any of the game's video
  options as if the user had set them.
- **Alpha to coverage** (`WC3RUN_A2C=0`: cut as the game does; off without
  MSAA): leaves, grass, fences, a unit's cape are cut by the alpha test,
  which MSAA can't smooth. A world draw tested at or above a high reference
  (the models' 192; the ground's 4 are left), not blended or blended by its
  alpha with depth written, gives its alpha as the pixel's coverage:
  `(a - ref) / fwidth(a) + 0.5`, an edge a pixel wide.

## Shadows

- **The sun's** (`WC3RUN_SHADOWS=0`: the game's): a map 4096x4096 over what
  the camera sees of the ground, casters up to 3000 above it, its pixels on a
  grid so it stays still as the camera moves. `WC3RUN_SHADOW_STRENGTH` (0.5)
  is how much of the sun a shadow takes: the game's ambient is weak, all of it
  makes them near black; half makes the ground about 60% as bright, as the
  game's own. The game's are off: the units' round ones by its option
  (`unitshadows` 0), the rest taken out of the fog of war's 16x16 textures,
  which hold both (0x0C0C18 at 0x82 alpha where whole). About 8% of the frame
  rate.
- **The lamps', where there's no sun** (`WC3RUN_LAMP_SHADOWS=0`: none): the
  sun is a light in the map's day and night models (`SetDayNightModels`); a
  map that sets them to "" (The Castle) or to ones without a light is lit by
  its lamps alone. The sun's map is then an atlas: the 8 lamps nearest to what
  the camera looks at, 6 faces of a cube each, tiles of 512; the farthest fade
  out before another takes their place. Not casters: a lamp's own model, big
  pieces of the ground. No sun is made up and neither the `.shd` nor the round
  shadows stand in: that would light a map meant to be dark (user,
  2026-12-24).
- **Contact shadows** (`WC3RUN_CONTACT=0` or the map's say off;
  `WC3RUN_CONTACT_LENGTH` 8 to 64 world units, 32): where the sun's map is too
  coarse: feet, grass, stones' bases. 8 steps towards the sun in the
  occlusion's blur pass (its green), the first point behind what's drawn by
  more than two depth texels and less than 32 units. The world's draws read
  both channels in one bilinear sample: four loads a fragment cost 1 ms (the
  leaves are many layers).
- **Models beside the picture** are kept for their shadows: the game culls by
  the current sequence's sphere, ours by every sequence's and the model's
  together, with the shadow's way (`view.rs`).

## Light

- **By the pixel** (`WC3RUN_PIXEL_LIGHTS=0`: by the vertex, as the game): a
  lamp near big triangles (a floor, a bridge) made a patch of their shape. The
  point and spot lights' diffuse and ambient are the pixel's, computed as
  D3D8 does; their specular stays the vertex's.
- **Every light of the world** (`WC3RUN_ALL_LIGHTS=0`: as many as the game
  sets; the launcher's "Every light source at once"): the game gives each
  piece the strongest few (8, 4 or 1 by the "Lights" option, +0x7b4400) at the
  middle of a cell 1024 a side, so near candles stay dark and light changes at
  the cells' edges. Ours: up to 255 point lights in two grids around the
  camera (256 a side, 64 lights a cell; 128 a side, those within 300, 32). The
  near part of a light is the pixel's, the rest, which changes slowly, the
  vertex's; the sum is the game's falloff (1 + 0.0005 d²), nothing below
  2/255. Only for a draw whose lamps are the world's list's (a portrait has
  its own); a sun the set ones left out is put back.
- **The same in a menu** (`WC3RUN_MENU_LIGHT=1`: the game's): paused, the game
  takes the sun away (preset 3, a grey ambient 0.37): a night map turns brown
  and loses its shadows. The stages are drawn as if not in a menu; the menu's
  darkening stays.
- **Ambient occlusion** (`WC3RUN_SSAO=0` or the map's say off;
  `WC3RUN_SSAO_RADIUS` 96, `WC3RUN_SSAO_STRENGTH` 3): the sky's light taken
  from where the ground, doodads, units, destructibles and buildings close a
  place in. From the casters' depth drawn again at half size; 12 samples at a
  quarter of the picture, blurred up to half by the distance. About 1.5 ms at
  Retina (3.4 at half size).

## Water's reflections

`WC3RUN_REFLECTIONS=0` or the map's say turns them off. The game's water (a
run of draws of one 128x128 texture, `Water00` to `44`, FVF 0x152, blended, no
depth written) is drawn as the game draws it, and over it (`fs_water`) what it
mirrors, found on the screen: along the reflected ray, the first place behind
what was drawn, but not further behind than a thing's thickness (else the ray
passed behind it: a ship smeared down the water). Its colour is the last
batch's with water (a frame late), its place the draw's viewport, not the
window's (else reflections slide and take the bar's text). Ripples are a tile
of sharp waves in two layers; Fresnel says how much. About 2 ms at Retina. The
game's camera looks down at 56 degrees, so only what's tall and near the edge
shows; a low camera shows it whole.

A map's look of the water (`water_look.rs`: Reforged's natives,
[extensions](extensions.md)) is another fragment shader (`fs_look`): the colour,
the opacity by the vertices' alpha (they've the depth: 10 at the shore, 219 to
250 in the deep, `TerrainArt\Water.slk`), a light of its own, then the same
reflections (`mirrored`) by their numbers. Its waves are put in the vertices
(`src/game/water.rs`). None asked, or World Editor's first values: the game's
draws and `fs_water` as they are. Mirroring 0: no depth or picture is taken for it.

Tried and dropped (a water of our own): soft noise for ripples reads as mist;
clear water shows the maps' bottoms, never made to be seen; refraction splits
the frame at the water (~6 ms with MSAA 4); reading the multisampled depth
costs a third of the frame on Metal, hence the casters drawn again.

## The layers view and the frames' tree

- `WC3RUN_LAYERS=1`: a second window with each draw of the interface a layer
  over the world, turned (drag), nearer (wheel), pulled apart (`[` `]`), as it
  was (R), frozen (F). A click picks the nearest layer's frame; the selected
  one (outlined, with handles) is dragged to move it, by a corner or a side to
  resize it, its edges snapping to other frames' and the screen's within 0.005.
  One not selected is never moved. With `WC3RUN_SHOT` its picture is written
  beside the game's (`<name>.layers.bmp`) and the frames drawn are logged.
- `WC3RUN_INSPECT=<port>`: every frame of the game to the editor (VS Code's
  "Edit UI") and changes back, made by the game's own functions (`SetPoint`,
  `SetAbsPoint`, `SetWidth`, `SetHeight`, Show and Hide, CTextFrame's SetText
  +0x611D40, CSimpleFontString's +0x60CA10, a CSimpleTexture's SetTexture
  +0x60E090, a CBackdropFrame's textures by +0x61F630 after the loader
  +0x4E3BE0, a CSpriteFrame's model by +0x60F360): a missing file is refused,
  not drawn green or left empty. Its messages: `inspector.rs`. A frame with no
  name is said as its nearest named ancestor's way down
  (`SinglePlayerButton > #0`); an origin frame has what `BlzGetOriginFrame`
  finds it by, a child what `BlzFrameGetChild` does.
- Tests click and drag there by the same connection
  (`{"cmd":"gesture","id":<frame>}`, `"by":[dx,dy]` a drag, `"handle":"RIGHT"`
  a resize), and press the game (`mouse`, `key`, `shot`), hidden too
  (`WC3RUN_BACKGROUND`).

## Closing

Quitting the app (Cmd+Q, the Dock's Quit) closes the game's window instead
(`applicationShouldTerminate:` cancelled, WM_CLOSE posted): AppKit's own quit
ends the process mid-frame with the game's threads running, and crashed. The
game asks as on Windows. `WC3RUN_SCRIPT`'s `close` does the same.

## Looking into it

`WC3RUN_FPS=1`: frames, draws, batches, bytes sent, the heights over
platforms; with `WC3RUN_GPU_TIME=1` the GPU's time by pass
(`src/win/d3d8/gpu_time.rs`).
`WC3RUN_DRAWDUMP=<frame>`: that frame's draws (states, textures, lights,
matrices, stage, the place in the game). `WC3RUN_WGSL=1`: the shaders.

## Left

- The layers view: the models of the portrait and the time of day not told.
