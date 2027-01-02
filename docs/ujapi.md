# UjAPI's own natives in jvm

UjAPI has 2408 natives neither 1.26a nor Reforged has. Ours are being made by
their names, so that a map written for UjAPI's AngelScript runs without it:
2125 are here, and the author's AnimeCharacterFight runs on them (2026-12-31:
the same pictures, a hero's spells, its replay with no turn different).
Reforged's natives are by UjAPI's names too (`SAME`, `SAME_AS` in `src/game/jvm.rs`).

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
| places, turns, sizes, animations of a `war3image` (units, items, destructables, effects, trackables) | `war3images.rs` | `places`, `trackables` | below |
| `handlelist` | `handlelists.rs` | `lists` | |
| handles, groups, a unit's life and flight, items, timers | `handles.rs` | `lists` | |
| a buff's own texts, owner, copy, whether it's dispelled, its fields' lists, the bar's duplicates | `buffs.rs` | `buff-events` | below |
| a buff received, begun again, ended, removed, stolen: 10 events | `buff_events.rs` | `buff-events` | below |
| lightnings: places, colour, width, length, noise, texture | `lightnings.rs` | `lightnings` | below |
| effects round a place | `handlelists.rs` | `lightnings` | below |
| text tags: fonts, shadows, sizes, places, numbers past 100 | `text_tags.rs` | `text-tags` | below |
| an item's owner, abilities, cooldown, turned off; items round a place; `DestroyQuestItem` | `item_ways.rs` | `items` | below |
| items put one over another and moved between slots: 4 events | `item_stacks.rs` | `item-stacks` | below |
| an item's type's fields by its rawcode (`...BaseItem...FieldById`) | `type_fields.rs` | `items` | below |
| buffs, abilities, illusions | `buffs.rs`, `illusions.rs` | `buffs` | [reforged-api](reforged-api.md), [extensions](extensions.md) |
| projectiles, their 4 events | `projectiles.rs` | `projectiles` | [extensions](extensions.md) |
| a widget's damage and death: `TriggerRegisterWidgetEvent`, 3 events of the game | `widget_events.rs` | `widget-damage`, `events` | below |
| a trigger's events, conditions, actions counted and taken away, the event running; a timer's function | `triggers.rs` | `triggers` | below |
| units' and abilities' events: 26; `GetTriggerAbilityPreviousLevel` | `unit_events.rs` | `unit-events` | below |
| the mouse's moves: where in the world and on the screen, how often | `reforged_input.rs` | `mouse-events` | below |
| whose synced data is (`GetTriggerSyncPlayer`) | `reforged_input.rs` | `events` | [extensions](extensions.md) |
| a type's lists of abilities (`UNIT_SF_ABILITY_LIST`, `UNIT_SF_HERO_ABILITY_LIST`) | `reforged_unit_fields.rs` | `events` | below |
| frames: points read, names, styles, backdrops, highlights, lists' items, grids | `frame_more.rs` | `panels` | below |
| a unit's weapons by index, armour, speed, growth, items, hero's part; `ReviveUnit`; widgets; `IsUnitPlaceableAtById`; time stamps, the fog's and pathing's beats | `unit_stats.rs` | `unit-stats` | below |
| a unit's states, what it's kept from doing, its orders' target, timed life, rally point, killer; the selection; construction, upgrade, training, research | `unit_work.rs` | `unit-work` | below |
| how a unit takes and gives items, what resists magic, what it gathers, its attack's timers, attacks with no order, its way of going, its orders' list, its type changed | `unit_ways.rs` | `unit-ways` | below |
| sprites: a unit's, item's, destructable's, effect's, projectile's, frame's; made and attached ones; their flags; a projectile's animations | `sprites.rs` | `sprites` | below |
| a model's textures, materials, replaceables, its points' places (`Get...ModelObjectX`) | `model_parts.rs`, `bones.rs` | `sprites` | below |
| a unit's portrait, images on the ground, splat, standing by the slope; ghosted, revealed, hidden, not detected, selectable, targetable; what its attributes and items add; what's under the mouse | `unit_looks.rs` | `unit-looks` | below |
| a unit's type's fields by its rawcode (`...BaseFieldById`), its points | `type_fields.rs` | `unit-looks` | below |
| a unit's orders, each by a handle (`orderhandle`), a trigger's, a list of them | `order_handles.rs` | `order-handles` | below |
| a spell's order: another, its own again, taken away | `ability_orders.rs` | `order-handles` | below |
| an ability by itself: made, given, moved, copied, in a spell book, cast at once, whom it can be cast at, its cast point and backswing, passive, a text's marks | `ability_ways.rs` | `abilities` | below |
| players: bits of them and of a force's, the host, what one does a minute, how far their units look for a way, whose chat isn't shown, gold and lumber given (`EVENT_PLAYER_TRADE_RESOURCE`) | `player_ways.rs` | `players`, `players-net` | below |
| a destructable's variation, blight, a name and a model of its own, those round a place | `destructable_ways.rs` | `destructables` | below |
| what a frame's models are seen by (`camerahandle`) | `frame_cameras.rs` | `frame-cameras` | below |
| a handle as another type's (`HandleTo...`), a colour of its parts, a boolean, a number, a function, Base64 | `conversions.rs` | `frame-cameras`, `conversions` | below |
| a place of the world on the screen and the minimap, and back | `screen_places.rs` | `conversions` | below |
| strings searched, trimmed, changed | `texts.rs` | `string-bytes`, `string-characters` | below |
| a hashtable's any handle, attack's, damage's and weapon's types, functions | `table_values.rs` | `string-bytes` | below |
| the pictures on the ground (`image`) | `ground_images.rs` | `images` | below |
| the ground's height and its water at a place | `ground_places.rs` | `ground` | below; [extensions.md](extensions.md), "The ground and its water" |
| fog modifiers: whom for, what, where; the fog worked out at once | `fog_modifiers.rs` | `fog-modifiers` | below |
| doodads: made, removed, moved, turned, coloured, their models, textures, animations; round a place | `doodads.rs` | `doodads` | below |
| a damage's flags, types, the amount before the armour | `reforged_damage.rs` | `unit-stats` | below |
| the part of a damage an ability adds, whether it's critical | `reforged_damage.rs` | `damage-extra` | below |
| what a control is dragged onto | `frame_events.rs` | `frame-target` | below |

**Frames.** What's set is kept and put again on the UI a load makes (`Set`, in
the order it was set); an item, a name are among what the script made
(`frames.rs`, `Made`).

- A control's backdrops: 0 the one drawn now (set: the enabled's), 1 enabled's,
  2 pushed's, 3 disabled's, 4 disabled and pushed's; a check box's 5 its check,
  6 disabled. Highlights: 0 the keyboard's, 1 the mouse's. A simple button's
  pictures: 0 disabled, 1 enabled, 2 and 3 pushed.
- `GetFrameChildEx`'s lists of a simple frame: 0 its Strings and Textures, 1 to 5
  those of a layer, from 6 on its frames; a CFrame's: 0.
- Text's colours: 0 its own, 1 highlighted, 2 disabled, 3 its shadow. Its shifts
  (`GetFrameTextAlignmentValue`): 0, 1 the text's, 2, 3 the shadow's, 4 the
  lines after the first; a String's 0, 1 and 2, 3 the same.
- Events more than Reforged's: `FRAMEEVENT_MOUSE_DOWN`, `_CHECKBOX_CHANGED`,
  `_CONTROL_RELEASE`, `_CONTROL_DRAG` (20 a second at most); `RegisterFrameMouseButton` for the middle and right buttons,
  `GetTriggerFrameMouseButton`. `GetTriggerFrameTargetFrame`, of a drag and a
  release: what the mouse is over, as the frame the script made that it's in, or
  the nearest named one of the game's. The
  last drag is where the button's let go (`GetTriggerFrameMouseButton` tells it,
  none before), always told: the game tells no release of a dragged control.

**Cameras.** One of the script's, put on any number of frames
(`SetFrameCamera`); kept in a save, on the UI a load makes too. An angle
(`FieldOfView`, `Roll`, `Rotation`, `AngleOfAttack`) is three numbers as the
engine has them: x in radians, y its cosine, z its sine, all given by the script. Models seen by one are drawn over the world, whatever stands there.

**A spell's order.** Given another, it answers to that and no more to its
own; enabling and disabling count. It's of that ability alone, not of its type.

**An ability by itself.** `CreateAbility`'s is on no one till `SetAbilityOwner`
(null takes it off again, its handle the same); `ItemAddAbility` takes it too.
`CastAbility...` is the effect alone, at once: no order, mana, cooldown, range,
animation or event, by a paused or dead one too (a lasting one: its first wave;
one that loads, devours or calls: not by a unit with no hold); what an order is
casting meanwhile goes on. A spell book has 11 places; its own list comes back
as its level changes, what the script put in goes. The game fills every book
anew as a save is read, so handles of what's in one are gone; a book the script
changed is left as it was saved. 1.26a itself falls if `AHav` is removed while
its hero grows.

**Gold and lumber given** (`TradePlayerResources`, the allies' menu). The event
is told to the one's triggers who gives, before anything's moved and before the
map's own locks are asked: what the trigger sets is done. Not told when there's
nothing to give. At first the source's upkeep, tax and loss and the target's tax
and loss are ignored, the target's upkeep isn't (as the game does it). More than
there is: what there is. Over the map's locks by `IGNORE_TRADING_LOCK`,
`IGNORE_TRADING_ALLIES_ONLY`; among allies only, it's who it was to at first that's
asked about.

**How far a way is looked for** (`SetPlayerPathingLimit`): the looks a search may
take, of each of the player's four queues: 800, 300, 900, 1100.

**`EVENT_GAME_WIDGET_DEATH`** (`TriggerRegisterGameEvent`): any widget's death,
an item's by `RemoveItem` too (the game tells it as a death). `GetTriggerWidget`
it; of a unit `GetTriggerUnit`, `GetDyingUnit`, `GetKillingUnit`,
`GetTriggerPlayer` (its owner) too. UjAPI's isn't registered in the emulator:
what it gives was taken from how its author's map uses it.

**A widget's damage** (`EVENT_WIDGET_DAMAGING`, `_DAMAGED`, any's by
`EVENT_GAME_WIDGET_...`): a unit's with its own events, after them; an item's and
a destructable's too, one after the other, as they have no armour. What's asked
and changed of a unit's damage is of these too, while they're told (not after a
wait). UjAPI's never come in the emulator. `EVENT_GAME_HACK_DETECTED` is taken and
never told.

**Units' and abilities' events** (a unit's and a player's number each):

| told | when |
|---|---|
| attack finished | the swing's over, its target `GetEventTargetUnit` |
| decay finished | the bones are gone, the unit about to be |
| reincarnation begun, finished | by a hero's ability or an ankh; the end as it's alive again |
| revived | by a spell or `ReviveUnit`; not a hero's (it has its own) |
| ability added, removed | the unit's own: not a buff, not an item's, not as the unit's made or goes |
| autocast on, off | a spell that casts by itself; not a toggle (Immolation, Defend) |
| level | with the one before, `GetTriggerAbilityPreviousLevel` |
| cooldown finished | as it ends, by `BlzEndUnitAbilityCooldown` too |
| ability blocked | the unit's whose shield stopped a spell; the blocked spell is `GetSpellTargetAbility` |
| a player's: target acquired, in range | with the game's events of a unit |

`GetTriggerAbility` is the ability (of one blocked: what blocked it); both hold after a wait.

**A trigger's events.** Those counted are the ones the game keeps with the
trigger: not a timer's, a dialog's, a trackable's (as UjAPI's).

**The events of frames, keys, the mouse are the player's own**: told in their
game alone, nothing sent; what goes to all the map sends itself
([extensions.md](extensions.md#what-is-the-players-own)). Whether UjAPI sends
them isn't known.

**The mouse's moves** are told with the place on the screen at first, the
world's turned on by its native; with both off none are told. Clicks always say
both. The delay (ms, 10 at first) is between two moves; a picture has one at
most.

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
- **Triggers.** `TriggerRemoveEventId(..., true)` takes all of that number (its:
  the first). `GetTriggerEvent` of a timer's event gives it (its: null),
  `TimerGetCallback` the function in AngelScript too (its: null).
- **`GroupForEachUnit`**: the walk is kept by the group (its: one for all).
- **Frames.** The frame a point is by is that frame (its: a nameless one);
  `GetFrameScreenX`, `Y` are where it is (its: 0); a text's, a String's colour
  and a backdrop's blending are what they are (its: 0); an item's text is its
  own (its: ""); a pushed state reads as pushed, a disabled check box as
  disabled; a frame of no colour is of alpha 255 (its: 0 of a simple button).
  A dialog by its type, a backdrop's number a control hasn't, `CONTROL` by
  type: no crash. A text area not drawn yet is of value 0 (its: 1). What a frame has nothing to put on (a colour with no picture) isn't
  kept for later. `SHRINKINGBUTTON` isn't made by type (the game's FDF hasn't
  it). A grid has no styles in 1.26a: `IsFrameGridFlag` is always no.
- **Fields' texts**: what isn't there is "" (its: "Default String"). A type's
  lists of abilities can't be set: false (its: the type's changed, for the units
  made after).
- **A weapon by its index**: 0 and 1; another is 0 and sets nothing (its: the
  memory beside). `SetUnitBonusDamageByIndex` leaves the base (its: added to it
  too). `GetUnitAttacksEnabledIndex`: 1 the first, 2 the second, 3 both (its:
  always 3).
- **Growth off**: the unit's own part goes, a hero's attributes' stays, and one
  set meanwhile is ignored, as its; on again it's what it was (its: the type's).
  A unit of no mana has none.
  A house's life doesn't grow, and its flag says so (its: yes).
- **An inventory** has six places in 1.26a: more slots are six (its: past the
  array). An inventory's size is of those who can carry, as the game's.
- **`SetHeroPrimaryAttribute`** gives the damage the new one's (its: the old's
  stays).
- **`GetWidgetName`** of a destructable is its name (its: "Default String").
- **A damage's record** is the game's (its, under our emulator: the memory
  beside); outside a damage's event 0 and no (its: a crash). `GetEventPreDamage`
  is what the armour and the types were given; set in DAMAGING it's the damage,
  later only what's said.
- **A damage's extra** (`GetEventDamageExtra`) is the part an ability adds to
  an attack's damage: in the amount already, one at most, with a type of its
  own (its: the memory beside, under our emulator and by ujapi-test's launcher
  on Windows no event but `EVENT_UNIT_DAMAGED`; the life lost is the same).
  Another set, the damage is so much more or less; `...PreDamageExtra` is to it
  as `GetEventPreDamage` to the amount. `GetEventIsCritical`: there's such a
  part and its type is `DAMAGE_TYPE_FORCE`, which a critical strike gives it and
  a blow out of Wind Walk, the two with red numbers, and nothing else (its
  common.j names `DEMOLITION`). A critical strike's data C, a bash's damage are
  damages apart, told before the blow's own.
- **`GetTimeStamp`** is the player's own clock, as its: another for each, only
  to be shown. After a load `GetGameTimeStamp(true)` is when it was loaded.
- **`CreateIllusion...`**: the facing in degrees, as everywhere (its: radians).

- **`IsUnitStunned`, `IsUnitSnared`, `IsUnitGatherer`** tell what is (its: no
  always, under a storm bolt, in a net, of a peasant). Stunned: held by more
  than `PauseUnit`.
- **`UnitEnableMovement`, `..Attack`, `..Inventory`** are on or off: off twice is
  on by one call (its counts go below none, so a unit off once more may still
  be movable). The third argument has the ability's orders refused too.
  `UnitApplySilence`, `UnitDisableAbilities` count, as the game's spells do, and
  never below none.
- **`GetUnitTargetUnit`, `..Item`, `..Destructable`** give nothing for a target of
  another kind (its: the target as if it were one).
- **A percent of training or research** set is the progress then (its: 0, begun
  anew with what's left). Remaining time set begins the work anew with it, as
  its: progress from 0.
- **A queue's places** are 0 to 6: 7 holds nothing (its: 7), another cancels
  nothing (its: -1 takes gold). A place's type is changed for one of its kind.
- **`UnitGetTraining..` and `..Research..`** read one queue, as its: only
  `UnitGetResearchTypeIdAt` leaves units out.
- **Elune's Grace** takes off 0.2, as its data says (its: 0.8).
- **What a unit gathers** is what it does (its: 0 always); a wisp's too.
- **`UnitInventorySetRange`** holds for taking an item too (its: the unit stands
  in range and doesn't take it). A range is of that unit alone, saved with the game.
- **`UnitAddItemToSlot`** of an item it holds moves it (its: in both places).
- **`UnitAttackTarget`** isn't an order, as its: the target's attacked till it's
  gone, then the orders go on (its: one blow, if there are orders). At a
  point: by whoever strikes the ground, by an order to (its: the order's 0).
- **A queue of orders** is as given (its: put by the orders' numbers, some
  lost); reversed, removed from: as its list. `UnitRemoveOrderByIndex` 0 ends
  the current one (its falls under our emulator).

- **Sprites.** All of `SetSpriteOrientation`, `..Ex`, `ResetSpriteMatrix` work
  (its: nothing); angles set one by one don't drift; the matrix's sizes are its
  sizes; the colour is the colour (its: garbage). A place set of a unit's sprite
  holds till the game puts the unit itself: it moves, a load (its: one frame).
  One made has speed 1 and colour white at once (its: 0). One removed gives
  nothing, is not there (its: what was in memory); `RemoveSprite` is for the
  script's own, a unit's stays. Flags 0x10000, 0x400000, 0x800000 (whose it is,
  its kind) can't be set, `SPRITE_FLAG_UPDATED` is never told: it's of this
  player's screen. A thing's current animation is this player's too: which of
  the stands the game takes by itself is each machine's own.
- **Textures** are by the file's own numbers (its: only those its materials
  use, so another count), and set (its: hangs). A file there isn't: a line in
  the log, nothing changed.
- **`RevealUnit`** shows it to the players of the mask (its: a crash).
  `SetUnitVisibleByPlayer`, `SetUnitDetectableByPlayer` do what they say (its:
  nothing seen). `SelectUnit` doesn't take a unit that's not selectable (its:
  does). A ghost ended is the script's, not the unit's own ability's.
- **`GetUnitImage`, `GetUnitUbersplat`** give -1 for none, as its, after a null
  set too: 0 is the first image's number.
- **What's added to a unit** (`GetUnitBonus...Attribute`): six of the attributes,
  as its; the damage by the real one too; the integer one gives the number (its:
  the real's bits).
- **A type's fields**: angles in degrees (its: radians), the priority is what it
  is (its: the real's bits), a weapon's least and most damage, range's buffer,
  the way it moves are read (its: 0), spill's distance and radius aren't mixed
  up, who raises is by the data. A set says whether it was (its: no for some
  that were). A list of abilities can't be set.
- **A buff put on a second unit** is another such: the first keeps its own (its:
  one of both).
- **Buffs.** A copy has its level (its: 1) and its own texts. A name set is read
  back (its: "Default String"). A field a buff hasn't is not set, past the one
  value of a list there's nothing (its: yes, the same value at any index). One
  moved by `SetBuffOwner` keeps its time and goes with its effects.
  `SetBuffDispellable(false)` is for dispels and `UnitRemoveBuffs`.
- **Buffs' events** are ours: its don't come in the emulator, so they weren't
  compared. 500 to 502, 508, 520 a player's, 510 to 512, 518, 522 a unit's: put
  on, put on again, its time over, taken before it, stolen
  (`GetSpellTargetBuff`, `GetSpellTargetAbility` the spell steal's). A buff taken by
  the unit's death or removal is told too.
- **A buff's own icon and texts** are on the bar where that one is shown; with one
  place for a type (`SetBuffBarRenderDuplicates(false)`, as the game) it's that of
  the one shown there.
- **Lightnings**: a length is 1 at least (its: what was set, drawn as 1); on the
  screen it's where its middle is (its: half the difference of its ends). A part
  of the colour past 255 wraps, as its. One gone gives 0, its colour -1. A save
  keeps the script's with their numbers, a spell's are the spell's.
- **Effects round a place** are in the order they were made (its: another); those
  attached aren't there.
- **Where on the screen** a unit, a doodad, a sprite, a lightning is goes by the
  world's camera at any moment; 0 out of the world's rectangle or behind.
- **Text tags**: 1024 at once (1.26a: 100), numbered as the game numbers them;
  past them 0. `IsTextTagPermanent` is what was set (its: always 0). A font is
  the tag's own or `SetBaseTextTagFont`'s; of a file that isn't there nothing
  changes (its: texts are empty from then on). Z is
  the world's, a height is over the ground (its getter: z and the ground added).
  `GetTextTagAge` is this computer's: a tag ages as it's drawn. Their
  fonts and shadows are kept in a save; the hidden ones 1.26a itself leaves out.
  `GetTextTagColour`'s alpha is the one the script gave (a permanent tag's: the
  tag's own) and a new text's shadow goes by it; its: what the last frame
  drew, another at another player's.
- **Items turned off** (`DisableItem`): the flags are kept and say what goes:
  alone, hide and disable only mark the item. `BASIC` its abilities, with hide
  their buttons too; `ORDERS` its spells; `DIRECT_BONUSES` what it adds. It holds
  when the item is dropped and taken again. `EnableItem` gives all back whatever
  its flags.
- **`GetAbilityOwningItem`** is the item whose ability it is (its: none always),
  or the one the script said. `ItemAddAbility` takes an ability the item's
  carrier has, once (its: again each time). An item on the ground has no
  abilities, so no cooldown: 0 till it's set.
- **Items one over another**: only what the script gave a most of charges
  (`SetItemMaxCharges`) takes others of its type. The player's event, then the
  unit's, come before the charges go over, one for each slot; the charges before
  and added are right (its: not). One put over whole is then told as picked up,
  absorbed (`BlzGetManipulatedItemWasAbsorbed`), and `UnitAddItem` gives false.
  One made by `UnitAddItemById` is put over none: the script is given it. `SetTriggerItemAllowStack(false)`,
  `SetTriggerItemAllowMoveSlot(false)` are for the event told now.
- **`HandleToUnit`** and the rest, of what isn't one: null (its: the handle).
  Types that are numbers (a texttag, an image, a lightning) are given as they are.
  `UnitReportContact` isn't made: its does nothing seen.

- **`C2I`** is the function's number among those the script gave (its: an address
  in memory), the same after a load; `I2C` of it is the function (its: null
  always), of any other number null.
- **`StringFromBase64`** of what isn't Base64 is "" (its: what was in memory).
- **The world, the screen, the minimap** (`WorldToScreenX` ... `MinimapToWorldZ`)
  go by this player's camera and window: another's are others. The world's to the
  screen past its edges too, 0 behind the camera (its: a place); there and back is
  the same place (its: tens off). The minimap's (its: what was in memory) past its
  edges too, 0 from off it: where a click on it takes the camera. (The units'
  points on it are drawn in squares of 8 pixels, no measure.)
- **Strings** ([extensions.md](extensions.md#strings)) do what such functions do
  in common languages (Python, Go, Rust), not what UjAPI's do:
  - what's given keeps its letters' case. Its `caseSensitive` false makes the
    whole text small, in `StringTrim`, `StringInsert`, `StringReverse` too
    (where ours has nothing to do with it);
  - nothing found: -1, and `StringReplace` gives the text as it was (its: 0 in
    an empty text; ""). `StringInsert` at the end puts it there, at no place
    of the text leaves it (its: "" for both);
  - an empty one to look for is before each byte and at the end;
  - `StringCount` isn't there: it counts where a string is in another, and reads
    as its length. `StringOccurrences` does it (its hangs on an empty one); the
    length in bytes is the game's `StringLength`.
- **A hashtable**: `LoadCode` gives the function (its: none, in AngelScript);
  null isn't put, by any; `LoadHandle` gives any handle there, no integer.
- **Images**: a side set leaves the other, and the origin goes to its middle
  only (its `SetImageSizeX` makes the other side the origin's). The colour is
  ARGB, as the other getters' (its: BGRA's bytes turned round). A side is over 0,
  30000 at most, else nothing's done. By a location the height is 0, as its.
  A null image is the number 0: the ground's first picture, as the game's own
  natives take it.
- **The ground and its water**: of the ground as the map has it, no crater
  counted, and between its points (its: of the point nearest, with the craters
  there now, which differ between players; over a ground risen above the water it
  says "deep"). `GetAxisZ` is `GetSurfaceHeightAt`.
- **Order handles**: a filter of `HandleListEnumUnitOrders` is asked of the order
  (its: of one with the number 0); `OrderGetNext`'s is the same handle as by its
  index; an index out of them, a unit with no orders or null gives null (its: a
  crash). One carried out gives 0 for all.
- **`GetAbilityOrderId`** is the order that was set (its: the class's still). An
  aura, an inventory, the attack have none (its: a crash).
- **Abilities.** `CastAbility` says whether it was cast (its: no for those of no
  target, though they are); a spell that needs a target isn't cast without one
  (its: at what was in memory), one of no one isn't (its: a crash).
  `IsAbilityUsable` is no while it lacks mana, cools, is disabled or its unit
  paused, silenced, stunned (its: yes for any spell). `IsAbilityPassive`: one
  with no order, till the script says another (its: garbage for some auras);
  one passive takes no orders. Times of what's no spell: 0 (its: memory).
  `IsAbilityTargetAllowed` of null: no (its: yes); a tree only for what may be
  cast at trees. `CopyAbility`, `CopyAbilityStats` give the level and what was
  set of one of the same type (its: nothing). `SetAbilityOwningAbility` with null
  takes it out (its: nothing); a book removed takes what's in it, no more.
  `RemoveAbility` ends one that's on no one (its: nothing).
  `ParseAbilityTooltip` works out other types' marks too (its: left as they are);
  a level past the last is the last one's (its: the first's), no "Default String".
- **A camera's `...Z` set alone** is z (its: x). One destroyed is off its frames
  and gives 0 (its: a new one's numbers).
- **A model in a frame has no light** of its own, with a camera too: what light
  falls on is black till `FrameSetLight` (its: lit always). As the game does it
  ([extensions](extensions.md#light-framesetlight)).

- **Gold and lumber given.** `GetTrade...` outside of the event give null, 0, no,
  `SetTrade...` nothing (its: a crash, and when one's given after its trigger's
  events were taken away); after a wait they still tell. `IsTradeState`
  tells of 256 and 512 too (its: no always). With the source's upkeep or tax not
  ignored that part doesn't reach the target, and the tax goes to whom it's due
  (its: the source loses nothing, the target has it all).
- **`GetPlayerAPM`** is orders, selections, groups, Esc and menus a minute of the
  game's time, the same for all (its: 0 in our emulator, so not compared).
- **`GetHostPlayer`** is the first by the net's numbers as the game began who still
  plays. Alone: player 0.
- **A muted player's** chat and pings aren't shown; its triggers are told of them.
- **Destructables.** `GetDestructableVariation` is the one it has (its: the one it
  was made with), past the last is the last, as `CreateDestructable` has it (its: a
  model that isn't there). One that dies keeps it (its: the first again). A model
  set says yes (its: no, though it's set); null, an unknown field: "" (its:
  "Default String"). `EnumDestructablesInRange` goes by where they stand on the
  map, its own order is another.
- **Fog modifiers.** One made with a radius can be destroyed and saved (its: a
  crash), and its radius set (its: what was). By a location: made so, it stays so
  and goes after the location moved, as 1.26a has it; set a place, it's by a point
  of its own, the script's location left where it is (its: by a point at once). A
  rect's place is its middle, and moving it keeps its size; `GetFogModifierRect`
  is a new rect, the script's to remove (its: null, sets of a rect wrong by the
  middle taken for an edge); its z and radius are 0 and aren't set. One isn't
  painted after the units unless asked (its: a rect always). The mask is 16
  players (its: any number), the players of none: null (its: the first). Several
  states at once are the game's: what its fog does of them. A radius is 100000 at
  most: the game falls of one too great. The game itself falls once loaded of a
  save with one whose location is removed (`RemoveLocation`), ours or not.
- **Doodads** (its: a crash at most sets, at removal, at showing). A number stays
  its doodad's: one removed leaves it empty (`GetDoodadByIndex` null, the count
  whole). `GetDoodadScale` is over the doodad's own size, 1 till it's set (its: 0
  for the map's). One made stands on the game's cells for its type, its z its own
  by `CreateDoodadZ`; of a destructable's type or none: null. Not frozen till set
  (its: yes). Round a point by the radius (its: half of it), `nearestOnly` is the
  nearest the filter lets (its: nothing).
- **Trackables**: x, y are theirs (its: -99999), colours, flags, sizes what they
  are (its: what was in memory). `CreateTrackable`'s facing the game takes for
  radians: 90 is 116.62 degrees, as it's drawn and read; `SetTrackableFacing` is in
  degrees. Once loaded they keep their player's colour (the game's: white).
- **The game's rules** ([extensions.md](extensions.md)): `IsWidgetTargetAllowed` says yes
  for what's allowed (its: for what isn't), no for a null target (its: a crash).
  Bounds out of reason are brought within it (its: a speed of -5 is taken). A
  constant there isn't is "" (its: the text NULL). `CreateBuilding` of what's no
  building is null (its: a footman).

`GetUnitSelected` is what this computer has selected, as its: another for each
player until `SyncSelections`.

## Left

277 not here, 192 of them never to be made (below); the other 85:
frames and lists of them 6, the minimap's ping, the window and
the mouse, messages, sounds replaced, time, the rest. `jvm.j` hasn't them: the
linter shows each, the build names it. Nothing is a stub.

Of events: agents' 800-804, a widget's track and click,
the minimap's ping, frames' 11 and 12.

Of an ability's fields, UjAPI's own beyond the cast point and backswing: `ahky`,
`auhk`, `arhk`, `ahtk`, `asbx`, `asby`, `areq`, `arec`, `abip`, `bhip`, `bmip`,
`artm`, `Impr`, `Ihrp`.

Not to be made:

- What reaches the program's memory: `AddressToHandle`, `HandleToAddress`. A map
  stays in its sandbox.
- What takes the name of a function or a variable in a string, which no
  compiler checks nor a renaming finds: `CallFunction`, `CallNative`,
  `ExecuteFuncEx`, `GetCodeByName`, `RunJassScript...`, `GetJassGlobal...`,
  `SetJassGlobal...`, `GetJassLocal...`, `SetJassLocal...`; the variables synced
  by theirs (`SyncInteger` ... `SyncHandle`, `GetSynced...`,
  `TriggerRegisterPlayerVariableSyncEvent`). `ExecuteFunc` is as bad, but the
  game's own.
- A second way from a player to the game: a hashtable's values synced
  (`SyncSaved...`, `GetSyncSaved...`,
  `TriggerRegisterPlayerHashtableDataSyncEvent`). The one is `BlzSendSyncData`.
- What gives always 0 in it: `GetUnitMagicResistByType`.
- Text files (`TextFile...`, `SaveTextFileHandle`, `LoadTextFileHandle`): a map
  writes nothing to the disk; what it keeps between games is to be on the server.
- The guard against hacks (`AntiHack...`, `GetTriggerHack...`): the player's
  computer isn't the map's to look over, and a map is in its sandbox.
- The player's own pointer and settings: `SetMouseScreen...`,
  `SetMouseSpeedFactor`, `SetKeyboardSpeedFactor`.
- `StringEncrypt`, `StringDecrypt`: the key is in the map for all to read, so it
  hides nothing; made for saves in files. `ClearStrings`: empties strings still
  in use. `StringCount`: above.
- A developer's tools: `Console...`, `Benchmark...`. They are `wc3 run`'s, not a
  map's.
- The engine's insides: handles and strings counted (`GetHandleCount`,
  `GetHandleReferenceCount`, `GetNextHandleIndex`, `GetStringCount`), all handles
  gone through (`EnumHandlesOfType`, `GetEnumHandle`, `GetFilterHandle`), threads
  (`GetJassMainThread`, `GetJassCurrentThread`, `StopJassThread`), stages of
  drawing (`EnableRenderStage`, `IsRenderStage`), the models' cache
  (`CacheModel`, `RemoveModelFromCache`, `RemoveAllModelsFromCache`).
- The limit of operations (`SetOperationLimit`, `EnableOperationLimit`, their
  getters): without it a loop with no end hangs the game.
- The network and the game's closing (`SetCommandTime`, `GetCommandTime`,
  `GetConnectionType`, `SetCloseGameOnExit`): the host's and the launcher's.
- `GetUjAPIVersion`: this isn't UjAPI.
- What a better one is here for ([extensions.md](extensions.md), "The ground and
  its water"): `GetAxisZ`, `GetAxisZEx` (four ways by the numbers 0 to -3, two
  flags), `GetWaterLevelAt` (0, 1, 2: none, shallow, deep), `GetTerrainFlagsAt`
  (the game's own bits), `IsTerrainBordersWaterAt`.
- What differs between players by itself: `IsImageRendered` (the game takes the
  flag off as the frame is drawn).
- `IsReplay`: a map doing anything else by it breaks the replay, its turns no
  longer the game's.
- `SetMiscDataString`: most constants are read as the game begins, so nothing
  changes; of those read later its breaks some (`MaxHeroLevel` 15: a hero of level
  30 asked has 1; `GrantNormalXP`), and setting `DamageBonusSiege` crashes. What of
  the rules may change has natives of its own ([extensions.md](extensions.md),
  "The game's rules").
- What tells of UjAPI itself or does nothing seen: `GetJassArrayLimit`,
  `GetMappedTypeName`, `UnitReportContact`.
- What the game hasn't: `GetTriggerSpecialEffect` (no event is an effect's),
  `OrderGetSource...` (an order doesn't keep where it came from), a buff's
  fields as lists (`...Buff...ArrayField`, none of them is one), lists of reals
  and truths of an ability added to and taken from.
