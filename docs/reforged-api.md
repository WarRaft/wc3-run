# Reforged's API in jvm

The aim: a map written on Reforged's `common.j` (its natives, types,
constants) runs on ours, UjAPI's coverage passed. Reforged 3.0.1 has 552
natives 1.26a hasn't: UjAPI has 384 of them, `jvm.j` 60 (all of them UjAPI's
too).

## The stand

`tools/api.py`: 1.26a's, Reforged's, UjAPI's scripts and `jvm.j` side by side,
into `inventory/api/` (`natives.tsv`, `types.tsv`, `globals.tsv`,
`functions.tsv`: Blizzard.j's), the sums by subject on the screen. Run again
after a new Reforged, UjAPI or natives of ours; `git diff` of the tables is
what it brought. Reforged's scripts are read out of its install
(`wc3 tool casc_read`) into `Work/target/api/<build>/`, not in git.

What a native does is checked by one map run on each side, its results
written by `Preload` files and compared:

| Side | How | For |
|---|---|---|
| ours | wc3-run | every native |
| UjAPI | its original DLLs in the emulator (`WC3RUN_MODS`, [host.md](host.md)), or `../ujapi-test` in the VM | the 384 it has |
| Reforged | the user runs the same map; never disassembled | what UjAPI lacks, and where UjAPI is in doubt |

## Rules

- Reforged's name, types, constants' numbers are taken as they are; UjAPI's
  where Reforged has none. A matter in dispute is the map's choice
  (`war3map.bni`) or said here.
- UjAPI's behaviour isn't Reforged's by itself: its signature is the same for
  all 384, what it does is compared.
- A wrong argument (null, -1) never crashes: it does nothing, returns zero.
- In `jvm.j` with its test and `docs/extensions.md` in the same commit; since
  which jvm on the site's post (`tools/jvm-site.sh`).
- What changes the game's state is the same for every player and is saved with
  the game; what is the player's own (mouse, screen, camera) says `@async`.

## Found out by the comparison

- Types that UjAPI has and 1.26a lacks differ in 30 by what they extend
  (`abilityintegerfield` an `agentdatafield`; Reforged: a `handle`). Reforged's
  are taken: a map of either compiles, unless it relies on UjAPI's inheritance.
- Of the constants UjAPI and Reforged both have, 3 differ in value:
  `ITEM_TYPE_UNKNOWN` (8; 1.26a and UjAPI 7) and `ITEM_TYPE_ANY` (9; 8), moved
  by `ITEM_TYPE_EQUIPMENT`, and `JASS_MAX_ARRAY_SIZE` (32768; 1.26a 8192).
- `GroupAddUnit`, `GroupRemoveUnit` return a boolean in Reforged (UjAPI:
  nothing, as 1.26a): the only natives of 1.26a declared otherwise.
- 18 of the natives UjAPI lacks are there twice (`BlzUnitEquipItem`,
  `UnitEquipItem`): one implementation.
- UjAPI has 4 of the 168 under another name, types the same
  (`IsKeyPressed`, `IsUnitAlive`, `SetSpecialEffectAnimation`,
  `QueueSpecialEffectAnimation`); a doodad's by its handle, Reforged's by its
  number.

## The plan

324 natives have UjAPI to compare with and come first; the 168 it lacks after,
from what the game already has to what it hasn't at all.

1. **The ground.** `jvm.j`'s types and constants from the tables (43 types,
   1410 globals; Blizzard.j's come with 9), the `Convert...`s, the 9 `GetBJ...`, `GetPlayerNeutral...`,
   bits and maths. The two `Group...Unit`. A test that `jvm.j` disagrees with
   Reforged's tables nowhere. The comparing map and its runner on both sides.
2. **Units and events:** units (26), damage events (8), groups (4),
   players (the rest), triggers (7), queued orders (9).
3. **Abilities and items:** a unit's ability by its handle, its cooldown, cost
   (34); items (10), tooltips, icons and their places; skins (7).
4. **Fields** (80 natives, some 1000 constants): one table of a field's code,
   its place in the object and type, as `inventory` has it, not a function
   each. A constant of an ability 1.26a hasn't answers zero, false.
5. **Effects** (27), minimap icons, command buttons' effects.
6. **Input and the rest:** keys and mouse (16), synced data (7), sounds (5),
   the camera's (5), what stays of the frames (HUD, tooltips).
7. **What UjAPI lacks and the game has:** doodads (17), destructables with
   colour and turned (26), fog (13), the camera (16), effects (7),
   abilities (6), units (6), input (5), frames (9), triggers (2).
8. **What the game hasn't:** equipment and bags (33 and 10 of the items: a
   system of its own, state saved, an interface), Reforged's water (12: on our
   water), cinematics by a model. To be agreed on one by one; until then
   declared, doing nothing, said in the log once.
9. **Reforged's Blizzard.j** (150 functions new or changed, 130 of them on
   natives jvm lacks): each as its natives come.

## To be decided

- `ConvertItemType(8)`: any type (1.26a, UjAPI) or unknown (Reforged)? By the
  names nothing is lost; only a bare number differs. Proposed: Reforged's for a
  map built for its `common.j`, 1.26a's otherwise.
- Arrays of 32768: for every map on our VM, or by the map's setting? A map may
  count on 8192. Proposed: the setting, on in new projects.
- A native declared and doing nothing (8.), or not declared, so the build
  says it? Proposed: declared, with a warning of the build.
