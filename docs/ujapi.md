# UjAPI's own natives in jvm

UjAPI has 2408 natives neither 1.26a nor Reforged has. Ours are being made by
their names, so that a map written for UjAPI's AngelScript runs without it:
839 are here, and the author's AnimeCharacterFight runs on them (2026-12-31:
the same pictures, a hero's spells, its replay with no turn different).
Reforged's natives are by UjAPI's names too (`SAME` in `src/game/jvm.rs`).

## Rules

- UjAPI's behaviour is the measure, found by running it (its DLLs in the
  emulator, `WC3RUN_MODS`), its odd sides too. Ours differs only where its own
  crashes, throws, gives garbage (NaN, what was in memory) or plainly wrong
  numbers: each such place is said below.
- Its files are never disassembled; Game.dll's own functions do the work.
- A null or gone handle: nothing done, 0 given, never a crash.
- What isn't here isn't declared: the build says so.
- Checked as Reforged's: `MAP=<map> tests/maps/reforged.sh`, ours, a replay,
  a save, UjAPI's, and by `OTHER=` the other build of wc3-run.

## What's here

| Natives | Module | Map | More |
|---|---|---|---|
| numbers, angles, bits, rawcodes | `maths.rs` | `maths` | |
| places, turns, sizes, animations of a `war3image` (units, items, destructables, effects) | `war3images.rs` | `places` | |
| `handlelist` | `handlelists.rs` | `lists` | |
| handles, groups, a unit's life and flight, items, timers | `handles.rs` | `lists` | |
| buffs, abilities, illusions | `buffs.rs`, `illusions.rs` | `buffs` | [reforged-api](reforged-api.md), [extensions](extensions.md) |
| projectiles, their 4 events | `projectiles.rs` | `projectiles` | [extensions](extensions.md) |
| `EVENT_GAME_WIDGET_DEATH` | `deaths.rs` | `events` | below |
| hashtables synced | `reforged_input.rs` | `events` | below |
| a type's lists of abilities (`UNIT_SF_ABILITY_LIST`, `UNIT_SF_HERO_ABILITY_LIST`) | `reforged_unit_fields.rs` | `events` | below |

**`EVENT_GAME_WIDGET_DEATH`** (`TriggerRegisterGameEvent`): any widget's death,
an item's by `RemoveItem` too (the game tells it as a death). `GetTriggerWidget`
it; of a unit `GetTriggerUnit`, `GetDyingUnit`, `GetKillingUnit`,
`GetTriggerPlayer` (its owner) too. UjAPI's isn't registered in the emulator:
what it gives was taken from how its author's map uses it.

**`SyncSavedInteger`** and the rest: what this player's hashtable holds is sent,
put under the same keys in every player's, and
`TriggerRegisterPlayerHashtableDataSyncEvent`'s triggers run
(`GetTriggerEventId`: `EVENT_PLAYER_SYNC_DATA`). A string is cut at 255 bytes; a
handle is put only where there's one of that number.

## Where ours isn't UjAPI's

- **Numbers.** Modulo by zero: 0 (its: a crash). `HexToInt` of too long a
  text: no exception. `MathAngleBetweenLocations`: from the first to the second
  (its: the other way round). `BitwiseSetBit` out of the 32: 0. NaN and
  infinities: 0.
- **Places.** A height set isn't counted twice in what's read; what's attached
  is at 0, not -99999; the pitch and the roll don't drift as they're set again;
  the matrix's sizes are its sizes, not its diagonal. A unit's yaw, pitch and
  roll stay (its: one frame). The colour of an item, a destructable: no crash.
- **Lists.** Of those round a place the order is by place (its: the first made
  first); `HandleListContainsTypeId` says no where there's none (its: always
  yes); an index of -1 gives null; adding and removing a list loses none; a
  class there isn't gives nothing (its: a crash); all of a unit's abilities
  (its: one).
- **`GroupForEachUnit`**: the walk is kept by the group (its: one for all).
- **Fields' texts**: what isn't there is "" (its: "Default String"). A type's
  lists of abilities can't be set: false (its: the type's changed, for the units
  made after).
- **`CreateIllusion...`**: the facing in degrees, as everywhere (its: radians).

`GetUnitSelected` is what this computer has selected, as its: another for each
player until `SyncSelections`.

## Left

1569, by subject: frames 205, sprites 113, conversions and `HandleTo...` 92,
doodads 79, trackables 73, effects and lightnings 55, the camera 53, items 49,
triggers (`GetEventDamageExtra`, flags) 45, types' fields 40, text tags 37,
buffs' arrays 35, abilities made and cast 32, orders 29, destructables 25,
projectiles 20, text files 15, a variable synced by its name 12, units and
heroes 215, the rest 284. By what maps use first: `jvm.j` hasn't it, the build
names it.

Not to be made: what reaches the program's memory (`AddressToHandle`,
`HandleToAddress`): a map stays in its sandbox.
