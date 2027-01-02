# Reforged's API in jvm

The aim: a map written on Reforged's `common.j` (its natives, types,
constants) runs on ours, UjAPI's coverage passed. Reforged 3.0.1 has 554
natives 1.26a hasn't: UjAPI has 384 of them, `jvm.j` 547 (all of UjAPI's
among them).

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
| UjAPI | its original DLLs in the emulator (`WC3RUN_MODS`, [host.md](host.md)); where it's in doubt, its own launcher in the VM (`tests/windows/ujapi.sh <map>`) | the 384 it has |
| Reforged | the user runs the same map; never disassembled | what UjAPI lacks, and where UjAPI is in doubt |

Then ours by itself, with every group of natives: its replay (the same lines,
every turn's checksum) and the save made in the middle, loaded (the same
lines). `tests/maps/reforged.sh` does all of it but Reforged.

## Rules

- **1.26a is the base** (the user, 2026-12-29): where Reforged moved
  something 1.26a has (a constant's number, a limit, how many players), 1.26a's
  stays; a constant that's new gets a number of ours if Reforged's is taken.
  What a map means is the constant's name, not the number.
- **They're jvm's**: declared only for a build for jvm (`[build] script=jvm`),
  and for AngelScript run by us (`script=as`, no UjAPI). Another map of 1.26a doesn't
  see them.
- **Lua** goes by Reforged, which has it (not a must); **AngelScript** is
  ours to support, as near UjAPI's as can be.
- Names and types are Reforged's, UjAPI's where Reforged has none. A matter in
  dispute is the map's choice (`war3map.bni`) or said here.
- UjAPI's behaviour isn't Reforged's by itself: its signature is the same for
  all 384, what it does is compared.
- A wrong argument (null, -1) never crashes: it does nothing, returns zero.
- Each native is in `jvm.j`, in `tests/maps/reforged` (a replay and a save
  too), in [extensions.md](extensions.md), and has its post on the site
  (`tools/jvm-site.sh` says which lack it).
- What changes the game's state is the same for every player and is saved with
  the game; what is the player's own (mouse, screen, camera) says `@async`.

## Found out by the comparison

- Types that UjAPI has and 1.26a lacks differ in 30 by what they extend
  (`abilityintegerfield` an `agentdatafield`; Reforged: a `handle`). Reforged's
  are taken: a map of either compiles, unless it relies on UjAPI's inheritance.
- `ITEM_TYPE_EQUIPMENT` is Reforged's 7, which moved `ITEM_TYPE_UNKNOWN` to 8
  and `ITEM_TYPE_ANY` to 9. Ours stay 1.26a's 7 and 8; the new one is 9
  (`ConvertItemType` gives back whatever number it's given).
  `JASS_MAX_ARRAY_SIZE` (Reforged 32768) stays 8192 unless the build says
  `array_size=32768`: then every array has as many, and the constant is it. UjAPI has 1.26a's of the
  first two; no other constant they both have differs.
- `GroupAddUnit`, `GroupRemoveUnit` return a boolean in Reforged, nothing in
  1.26a and UjAPI: the only natives of 1.26a declared otherwise. 1.26a's stay.
- `MathRound`: a half goes away from zero, in ours and in UjAPI. (Of the
  literal `0.49999997` it's 1: the game's lexer makes 0.5 of it, and our VM
  does too, [jass-vm.md](jass-vm.md).)
- `BlzGroupAddGroupFast(a, b)` adds b's units to a, `...RemoveGroupFast(a, b)`
  takes b's out of a: UjAPI's, and what the arguments' names say; the site's
  posts say it the other way round.
- Damage. **UjAPI's events of it come only by its own launcher on Windows**
  (`UjAPILauncher.exe -launch -gamepath <War3.exe> -window -loadfile <map>`):
  by `WC3RUN_MODS` and by ujapi-test's launcher DAMAGING and the player's
  DAMAGED are never told, and the types read are garbage. Why isn't known. Its
  lines are kept (`tests/maps/reforged-damage/ujapi/lines.txt`, 1.1.42.428).
  The events' order, amounts and types are the same as ours; what differs:
  - set to 0 or less in DAMAGING, UjAPI still tells DAMAGED, of 0, and heals
    nothing; Reforged (the post of `BlzSetEventDamage`) tells none, and a
    negative one heals. Ours goes by Reforged;
  - `BlzGetEventDamageTarget` is null in the player's events; ours is the unit;
  - after a damage within an event's action UjAPI's getters give the inner's
    amount and garbage types; ours the event's own;
  - after a wait UjAPI's give garbage types, and its set changes what's read;
    ours what the event left;
  - the player's events lost their data in UjAPI from some point of the test
    on (after types out of range were set); ours refuse such types;
  - `Get`/`SetPlayerHandicapDamage` did nothing in UjAPI (always 0).
- Queued orders (`tests/maps/reforged-orders`), UjAPI 1.1.42.428's against
  ours, which are the game's own Shift:
  - of three moves queued its unit does the first and stops; ours all;
  - a target order (`smart`) after a move, a hold between two moves aren't in
    its count, an item isn't given; its `BlzQueueBuildOrderById` answers
    false and nothing's built;
  - it answers true for an order the unit hasn't, a dead unit, a null target;
    ours what `Issue...` answers;
  - its order events come for each call, and again as an order begins; ours as
    one begins;
  - `BlzUnitForceStopOrder` leaves its unit standing with the order still
    counted; ours goes on to the next;
  - `BlzUnitInterruptAttack` cuts the swing in both; UjAPI's unit then stands,
    its order still the attack, ours swings again (jassdoc: "interrupts
    unit's current attack"; Reforged not tried).
- Command events: UjAPI's two natives return null, so nothing to compare with
  (`tests/maps/reforged-commands`). Ours by their use in Reforged's Blizzard.j
  (the ability `AHbu`, `Aque`, 0) and jassdoc's "button click". What Reforged
  gives for `GetTriggerEventId`, for a button that can't be paid for and for
  one shut isn't known.
- Units and players (`tests/maps/reforged-units`; UjAPI's lines the same by its
  own launcher). Ours by the site's posts, that say what Reforged does:
  - `BlzUnitCancelTimedLife` kills; UjAPI's unit lives on;
  - `BlzGetUnitZ` has the type's occluder's height; UjAPI's hasn't;
  - `BlzGetPlayerTownHallCount` counts by tiers; UjAPI gave 0 for a town
    hall and a castle.
  Ours by what the name says: `BlzSetUnitName` changes `GetUnitName` (not in
  UjAPI), a unit with `Aloc` or hidden isn't selectable (it is in UjAPI),
  `SetPlayerHandicapReviveTime` works (0 always in UjAPI).
- Abilities (`tests/maps/reforged-abilities`; UjAPI's lines the same by its own
  launcher). Costs
  and cooldowns, set, cast and across a change of shape, are the same. What
  differs:
  - `BlzGetUnitAbilityByIndex` in UjAPI leaves out buffs, `AHer`, `Aatk`,
    `Amov`; ours gives the whole list. Which Reforged gives isn't known;
  - a removed ability's handle still has its id in UjAPI, 0 in ours; for the id
    0 it finds an ability, ours none;
  - `BlzItemAddAbility` works on the ground in UjAPI, and what's added stays
    after a drop, but the item's own then didn't come with the unit; its fifth
    is answered true and isn't among the four. Ours needs the item
    carried, as the site's post says;
  - disabled and enabled again, an ability is still refused in UjAPI; in ours
    it works after as many enablings.
  UjAPI hasn't `...CooldownPercent`: 0 to 1 is by the defaults Reforged 3.0's
  own editor has for them (1.00, 0.50); that it's the share left, not the one
  gone by, is a guess. Not known of Reforged either: whether a hidden ability
  can be ordered, whether an item's added ability outlives a drop.
- Abilities' texts, icons, places (`tests/maps/reforged-texts`). Levels are
  counted from 0 in both, a set changes its own level. Ours against UjAPI's:
  - `""` for a level the type hasn't, no such type, none set; UjAPI's
    "Default String", and `BTNTemp.blp` for a missing activated icon;
  - a unit's, item's, upgrade's icon (the posts say the natives take them);
    UjAPI's "Default String";
  - the marks of an extended tooltip that's set (`<AHhb,DataA1>`) worked out
    for the getter too; UjAPI's gives them as written;
  - fewer texts than levels: the last one's for the rest, as the game shows;
    UjAPI's none until something's set;
  - activated texts of a type without any, set at one level: at every level;
    UjAPI's at that one;
  - the texts of learning set of an ability that has none (not a hero's) are
    kept; UjAPI's getter gives "Default String" still;
  - an activated icon or place set of a unit, an item, an upgrade, anything
    of no type: nothing; UjAPI's getter gives back what was set.
- Items and skins (`tests/maps/reforged-items`). Items' texts the same, but:
  - of a null item UjAPI gives "Default String", ours "";
  - `BlzSetItemTooltip(i, "")` leaves UjAPI's as it was; ours is then empty;
  - its eight natives of skins do nothing by `WC3RUN_MODS` (a null unit, a null
    item, 0; by its own launcher not tried), its `SkinManagerGetLocalPath` gives
    "" for every key.
  Reforged's `BlzSetItemName` and `BlzSetItemTooltip` "don't work" by the
  posts; ours do. The posts of skins name the model, scale and sound set, and
  that attached effects are lost; that the shadow, circle, tint, icon and
  portrait are the skin's too, and the missiles the type's, is ours, not known of
  Reforged. `SetPlayerRaceSkin`, `SetItemColor` UjAPI hasn't.
- An ability's fields (`tests/maps/reforged-fields`: 860 constants, each got,
  set, got; what some twenty do). What works in both works the same (heals,
  damage, areas, auras, bonuses). Ours against UjAPI's:
  - what 1.26a's metadata hasn't (139 constants): 0, false; UjAPI's give and
    set another column of the ability;
  - another ability's field, a real as a number, a level's field without a
    level: refused; UjAPI's read and write the cell;
  - texts and rawcodes of the data (`Ply2`, `Ncl6`, `Emeu`, buffs): work; UjAPI's
    "Default String" or 0, mostly not set;
  - what the ability took before: put right (the bag's size, Defend's speed,
    the hero's levels to learn, two of `Hwe2`'s elementals, a rocket's
    damage); in UjAPI the getter alone changes, and Defend slowed while raised
    leaves the unit slower;
  - levels added are as the last; UjAPI's are of zeros, and 0 or 1000 levels are
    taken;
  - `ABILITY_IF_CASTER_ATTACHMENTS`, `..._TARGET_ATTACHMENTS`: a set crashes UjAPI;
  - the type's texts set by `BlzSetAbilityTooltip`: seen in the fields; not in
    UjAPI's;
  - lists: UjAPI's `...ArrayField` give a field's one value at any index, add and
    remove nothing;
  - of a removed ability 0; UjAPI's old values.
- Fields of units, weapons, items (`tests/maps/reforged-unit-fields`). Where
  the two differ, by the lines:
  - UjAPI's set is the whole type's (the other unit of it gives the new value
    too) of levels, bounties, regeneration's type, targeted as,
    classification, cast point and backswing, death time, fog radius, priority,
    turn rate, formation, orientation, run speed, pitch, roll, elevation,
    scale, circle, shadow's sizes, the hidden marks, the building's flag, and
    items' level, priority, armour, cooldown group. Ours: the one's.
  - UjAPI answers false to sets it does (armour's sound, the hidden marks,
    fades, scale, circle, shadow's sizes) and true to `UNIT_SF_NAME`, which
    stays; `UNIT_SF_PROPER_NAMES` gives all the type's names, ours the hero's.
  - Areas of effect and `UNIT_RF_PRIORITY` come from UjAPI as an integer's
    bits, pitch and roll in radians, sight 650 whatever's set (what's seen
    does change), a second weapon's missile as nothing.
  - UjAPI sets classification with no effect on `IsUnitType`, takes 99 for a
    defence type, sets a footman's strength; ours don't.
  - `_WITH_BONUS` set 100 gives 106 there with a belt on, 100 here; an
    attribute a level changes nothing there at a level already had.
  - Of regeneration UjAPI gives the whole with the attributes' part (1.4 of an
    archmage), ours the unit's own (0.25).
  - A farm's weapon is set there with true and read 0; a unit not raisable is
    raised all the same; what can't be built on is 0 of a farm, ours 8.
  - The fade's rates can be set there (of the type); they do nothing after the
    unit's made: ours refuses.
  Reforged's posts say of the range, the missile's speed and the type of
  regeneration that a set does nothing, and that an item's flags change one
  another: ours work, each alone. UjAPI hasn't `UNIT_BF_FORCE_DISPLAY_HP`,
  `UNIT_BF_SHOW_AIR_TO_GROUND`, `UNIT_RF_FLY_MAX_HEIGHT`.
- Effects (`tests/maps/reforged-effects`). Places and scales read the same.
  Ours against UjAPI's:
  - angles are degrees there, radians in Reforged's posts and ours; its pitch
    and roll lean the other way than ours, which go by the right hand about
    the axes the posts name (Reforged not tried);
  - an attached one's place is a number there, 0 in ours (the posts); its scale and
    matrix aren't seen there, in ours they are;
  - a colour out of 0 to 255 is taken there, refused in ours (the posts); a
    colour set after the alpha makes it opaque there;
  - a death held at speed 0, its time set, isn't seen there; a tag added
    and removed, then a walk: it was dead there, walks in ours.
  Of Reforged's bugs by its posts ours has none: the matrix's reset leaves the
  turn, `...PositionLoc` the height, `...Height` of an attached one doesn't
  crash. UjAPI hasn't `BlzRemoveEffect`, `...AnimationBlendTime`, the glow's
  three. What those do has no post: ours is by the names.
- Icons on the minimap, effects on command buttons (`tests/maps/reforged-marks`):
  UjAPI's natives of both return null and show nothing by `WC3RUN_MODS` (its own
  launcher not tried), so nothing to compare with; the posts only declare them.
  Ours by the names and Reforged's Blizzard.j. Not known of Reforged: the
  picture of a button's effect, whether an icon's unit is gone as it dies or as
  it's removed (ours: dies), what an empty path shows.
- 18 of the natives UjAPI lacks are there twice (`BlzUnitEquipItem`,
  `UnitEquipItem`): one implementation.
- Bags and equipment (`tests/maps/reforged-equipment`): UjAPI has none; the
  posts only declare them. Ours by the names, Reforged's data and Blizzard.j,
  where those are silent as decided here (extensions.md "Bags and equipment").
  - Map makers say that in Reforged a hero with no bag can't pick up an item
    with an equipment type; ours takes it, as 1.26a does.
  - Not known of Reforged, ours chosen: where the worn item goes when another
    takes its slot, which of two rings goes, where one goes with no room, the
    order of the events, what `equ1` does.
- UjAPI has 4 of the 168 under another name, types the same
  (`IsKeyPressed`, `IsUnitAlive`, `SetSpecialEffectAnimation`,
  `QueueSpecialEffectAnimation`); a doodad's by its handle, Reforged's by its
  number.
- Sounds (`tests/maps/reforged-sounds`), UjAPI by `WC3RUN_MODS` only:
  - its setters of the dialogue's keys and the face's labels answer false for
    any sound, the getters ""; ours keep them;
  - its `StartSoundEx` plays nothing (`StartSound` there does); ours plays, with
    no fade, as the site's post says of Reforged;
  - its `SetThematicMusicVolume` changes nothing heard, of the music playing
    nor of the next; ours does.

- Keys, the mouse, synced data (`tests/maps/reforged-input`). By `WC3RUN_MODS`
  UjAPI tells no key, no button, no move, no synced data (its site's post calls
  `EVENT_PLAYER_SYNC_DATA` not active); by its own launcher not tried: the
  events themselves aren't compared. What its natives answer:
  - `BlzSendSyncData` with an empty or null prefix false, ours true and sent;
  - a key null or past 255 is registered there, null in ours;
  - `TriggerRegisterPlayerEvent` of `EVENT_PLAYER_SYNC_DATA` null there, any
    prefix's in ours;
  - `BlzGetTriggerPlayerMousePosition` out of an event a location there, null
    in ours.
  Ours by the posts of Reforged's: a held key repeated (1.32.10; 1.31.1 told
  one press), nothing under the bar at the top, the ground under the panel.
  The events of keys, the mouse, frames are the player's own in ours, there sent to all
  ([extensions.md](extensions.md#what-is-the-players-own)).
  Two things there aren't in ours: a move told as a button is let go with the
  mouse still (a bug, by the post), and the map's greatest x and y for a place
  past its edge (ours the nearest place in it). Not known of Reforged:
  whether a Shift's own press has Shift in the meta keys (it has, in ours),
  the number `EVENT_PLAYER_KEY` gives (that of down or up), keys in a dialog and
  without control (told).
- The camera (`tests/maps/reforged-camera`), UjAPI by `WC3RUN_MODS` only:
  - its fields 8 and 9 are the game's own two inside (the distance and the angle
    the wheel goes back to): 100 at least, nothing seen; 10 nothing (its post
    says so), 11 to 13 it hasn't. Ours are Reforged's;
  - its `BlzCameraSetupApplyForceDurationSmooth` moves nothing, whatever the
    eases, nor at once in no time; its labels are always "";
  - `BlzHideCinematicPanels` changes nothing there;
  - `BlzShowTerrain(false)` leaves there the dark past the map's edge and the
    marks under buildings; ours hides them. `BlzShowSkyBox(false)` is the same.

  By the names and the texts of Reforged's editor: the smooth factor's curve
  ("the ratio between the primary and quadratic coefficient in the velocity
  equation"), which way the local angles turn and in what order, `ZABSOLUTE`,
  which fields the input changes at first, the type (only kept), a blocker's
  edge. `BlzHideCinematicPanels` in Reforged 1.32.10 also shifts the view north
  (its post, a bug): not in ours.
- The interface (`tests/maps/reforged-interface`), UjAPI by `WC3RUN_MODS` only.
  The same: hiding and showing the origin frames, the selection, the arrows,
  hashtables, the chat's prefixes. Else:
  - `BlzChangeMinimapTerrainTex` answers false there and changes nothing, true
    and drawn in ours;
  - a hero button's light and the two tooltips are null there till the game makes
    them; ours makes the tooltips as they're asked for;
  - an animation there isn't: 11 is `alternate` there, "" in ours;
  - `BlzDisplayChatMessage` with a null player writes a line there, nothing in
    ours; its observers are `[Referees]` there, `[Observers]` in ours.
  - `BlzIsLocalClientActive` is false there with the window told it's active.
  It hasn't the HUD's scale, the pixels, a text area's scrolling. Not known of
  Reforged: the scale's least and whether the hero bar goes with it, which way a
  pixel's y goes (ours: the mouse's), the names for numbers past `portrait`.
- The fog, checkpoints, the rest (`tests/maps/reforged-world`; UjAPI's lines the
  same by its own launcher). It hasn't the fog's 12, `BlzIsTerrainPathableEx`,
  the talents, the cinematics' switch, the lamps' two. Else:
  - `ParseTags` there gives 0 for an ability's data and cost, a unit's tag as it's
    written, an unknown field as it's written; ours the numbers of a tooltip, 0 for
    an unknown field;
  - `SaveGameCheckpoint` writes no file there.

  By the names and the texts of Reforged's editor: the fog's styles 3 ("Volumetric",
  `HEIGHT`) to 5, the layer, the second linear fog and its most ("Max Opacity"),
  5 checkpoints at first (`bj_MAX_CHECKPOINTS`), pathing's true for off. Not
  known of Reforged: the fog's exact curves, what `ResetTerrainFog` leaves of the new
  values, `showWindow`'s window, what else `ParseTags` reads.

- Destructables, doodads (`tests/maps/reforged-objects`), UjAPI by its own
  launcher too: the same. The doodads' count, order, codes, places and scales
  agree. Else:
  - `BlzCreate...WithSkin` give null there for any skin; ours make one. The other
    26 it hasn't: pitch and roll are set there after, by natives of its own, and
    lean the other way (as with effects);
  - its tint puts the colour's parts in other places (255, 60, 60, 255 is drawn
    see-through);
  - it has no variation.
  Not known of Reforged: the unit of the yaw (ours: degrees, as there), and of the
  roll and pitch a destructable is made with (ours: degrees), which way they lean.
- Projectiles (`tests/maps/projectiles`) are UjAPI's alone (1.1.42.428). By
  `WC3RUN_MODS` it tells none of their events; by its launcher on Windows the
  order and what they tell are ours. Different:
  - `GetProjectileX`, `...Y` are always -99999 there, the colour's getter
    something else each time, a splash's (`'B-Ms'`) areas 0;
  - `IsProjectileType` answers for "visible" at 3, not at
    `PROJECTILE_TYPE_VISIBLE` (4);
  - each setter of an angle turns on from the last there; ours set the angle;
  - in flight its angles aren't where it goes: 234.7 and 330 of one flying at
    225 and 45 up, the old ones after a new target;
  - `SetProjectileHeight` sets z there; `SetProjectilePosition` zeroes z, ours
    keeps it; a place or a target set in
    flight doesn't change when it arrives there;
  - a weapon's sound is the kind of its missile there;
  - an artillery's launched at a point hurt nobody there, a splash its target
    alone; ours hurt those around;
  - in the player's events `GetTriggerUnit` is null there, the source in ours;
    `GetTriggerProjectileTarget` is null of the script's projectiles there;
  - `GetProjectileSourceAbility` of an attack is no ability, null in ours;
  - a null projectile, a class there's none of: a crash there, nothing in ours;
  - killed, removed, launched again within its HIT: not tried there.
  Not taken: those of `handlelist` and `sprite`; the flags, the textures, the
  model's parts, the current animation, its offset, freezing, a queue by index;
  `GetProjectileScreen...`; `SetProjectileOrientationEx`.
- The water (`tests/maps/reforged-water`): UjAPI has none of the 12; the posts
  only declare them. Ours by the names and World Editor's texts, its first values
  being 1.26a's picture. Not known of Reforged: whether the colour's override
  takes `SetWaterBaseColor`'s away (ours: multiplies), what each number looks
  like there.
- UjAPI's own natives of buffs, of abilities by its names, of illusions
  (`tests/maps/buffs`, AngelScript on both sides). The abilities' natives are
  Reforged's by other names (`GetUnitAbility` = `BlzGetUnitAbility`, `Get`/`Set...Field`
  = `Blz...`, levels from 0, `GetAbilityLevel` from 1); its fields' level types
  extend its fields' types, and so do ours (the test's `TYPES_OTHERWISE`). Its
  faults, done right in ours:
  - a buff taken off leaves the unit's speed and armor wrong, a second one of the
    kind and a reset too; `BHbn`, `BNeg`, `Bens` and 18 more crash it, a few get
    a time of garbage (`BNso`);
  - `PauseBuff` loses what's left; one ended by a time of 0 stays; `BPSE` given a
    time never ends; a buff taken off keeps its id; `IsBuffType` never says it's a
    buff; `HandleToBuff` answers any handle;
  - `SetBuffBase...FieldById` says true and changes nothing;
  - `Bfro` doesn't slow, `BUau` doesn't speed up (the game's own do);
  - a cooldown set to 0 stays on; `DisableAbility` with hiding only,
    `Disable`/`EnableUnitAbility` do nothing; lists of a type aren't read; a type
    is no hero's; a text past the levels is `Default String` ("" in ours);
  - `ItemAddAbilityByIdEx` takes a second one where asked not to;
  - `CreateIllusion` takes the facing in radians (degrees in ours); asked of a real
    unit's damage, it makes the unit an illusion's buff (nothing in ours).

## The plan

274 natives have UjAPI to compare with and come first; the 164 it lacks after,
from what the game already has to what it hasn't at all.

1. **The ground.** Done: the comparing map and its runner, the bits,
   `MathRound`, the players' numbers, the groups (14 natives); 43 types, 40
   `Convert...`s and 1367 constants, held to the tables by a test
   (`src/game/jvm.test.rs`). A build takes of `jvm.j` only what its code names.
   20 constants wait for their natives, being of 1.26a's own types, whose
   natives take them and don't know them: events (6), 13 players' colours,
   a race. 3 of the frames' events are left out: 1.26a's frames don't tell them.
2. **Units and events.** Done: units (30), players (11), damage events (8),
   triggers (9), queued orders.
3. **Abilities and items.** Done: a unit's ability by its handle, its cooldown,
   cost, hidden, disabled, its auras (24); its texts, icons and places (24);
   items' texts, skins, the interface's race (24). Items stack
   where a script gave them a most of charges ([ujapi](ujapi.md)).
4. **Fields.** Done: an ability's (32 natives, 860 constants, a copy of the
   type's data for the one ability), units', their weapons' and items' (24
   natives, 130 constants, one table). A constant of what 1.26a hasn't answers
   zero, false.
5. **Effects.** Done: effects (31), a hero's glow (3), icons on the minimap (6),
   effects on command buttons (4).
6. **Input and the rest:** keys, mouse, synced data done (19 natives, 7
   events); sounds done (11);
   the camera's done (18, its 7 fields); the interface done (24: HUD, tooltips,
   chosen units).
7. **What UjAPI lacks and the game has.** Done: doodads (17), destructables (30),
   the fog (12), checkpoints and the rest (17, 11 of them doing nothing here).
8. **What the game hasn't.** Done: bags and equipment (38 natives, 4 events, two
   abilities, two fields of an item), Reforged's water (12, on 1.26a's). Left:
   cinematics by a model. To be agreed on one by one; until then
   declared, doing nothing, said in the log once.

Not taken: Reforged's Blizzard.j (the user, 2026-12-30): functions, not natives.

## To be decided

- What isn't done yet: not declared, so the build says it (as now), or
  declared, doing nothing, with a warning of the build?
