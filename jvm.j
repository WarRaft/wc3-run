// jvm: what wc3-run gives a map besides the game's common.j. The one
// list of it: wc3-run's natives are checked against it (src/game/jvm.rs),
// the editor and a build for jvm (wc3-rs, [build] script=jvm) read it,
// warraft.org's posts describe it (tools/jvm-site.sh: which differ).

type framehandle extends agent
type localframe extends framehandle
type orderhandle extends agent
type camerahandle extends agent
type originframetype extends handle
type framepointtype extends handle
type frameeventtype extends handle
type textaligntype extends handle
type minimapicon extends handle
type mousebuttontype extends handle
type animtype extends handle
type subanimtype extends handle
type oskeytype extends handle
type metakeytype extends handle
type abilityintegerfield extends handle
type abilityrealfield extends handle
type abilitybooleanfield extends handle
type abilitystringfield extends handle
type abilityintegerlevelfield extends abilityintegerfield
type abilityreallevelfield extends abilityrealfield
type abilitybooleanlevelfield extends abilitybooleanfield
type abilitystringlevelfield extends abilitystringfield
type abilityintegerlevelarrayfield extends handle
type abilityreallevelarrayfield extends handle
type abilitybooleanlevelarrayfield extends handle
type abilitystringlevelarrayfield extends handle
// UjAPI's.
type buff extends ability
type itemdisableflag extends handle
type abilitytype extends handle
type tradestate extends handle
type destructablestringfield extends handle
type mappedfield extends handle
type mappedtype extends handle
type attachmenttype extends mappedtype
type bonetype extends attachmenttype
type cursoranimtype extends mappedtype
type flagtype extends handle
type damageflag extends flagtype
type timetype extends handle
type renderstage extends handle
type connectiontype extends handle
type unitintegerfield extends handle
type unitrealfield extends handle
type unitbooleanfield extends handle
type unitstringfield extends handle
type unitweaponintegerfield extends handle
type unitweaponrealfield extends handle
type unitweaponbooleanfield extends handle
type unitweaponstringfield extends handle
type itemintegerfield extends handle
type itemrealfield extends handle
type itembooleanfield extends handle
type itemstringfield extends handle
type movetype extends handle
type targetflag extends handle
type armortype extends handle
type heroattribute extends handle
type defensetype extends handle
type collisiontype extends handle
type pathingaitype extends handle
type regentype extends handle
type unitcategory extends handle
type pathingflag extends handle
type commandbuttoneffect extends handle
type fogstyle extends handle
type equipmentType extends handle
type itemTag extends handle
type loadoutslot extends handle
// UjAPI's: what has a place in the world. The game's own go between it and
// an agent (the editor, AngelScript know it: wc3-rs's jvm.rs).
type war3image extends agent
type widget extends war3image
type effect extends war3image
type trackable extends war3image
type doodad extends war3image
type variabletype extends handle
type projectile extends war3image
type sprite extends war3image
type spriteflag extends handle
type bonusattribute extends handle
type handlelist extends agent
// A missile in flight, or made by the script and not launched yet; its class.
type projectiletype extends handle

constant native ConvertOriginFrameType takes integer i returns originframetype
constant native ConvertFramePointType takes integer i returns framepointtype
native BlzGetOriginFrame takes originframetype frameType, integer index returns framehandle
native BlzGetFrameByName takes string name, integer createContext returns framehandle
native BlzFrameSetPoint takes framehandle frame, framepointtype point, framehandle relative, framepointtype relativePoint, real x, real y returns nothing
native BlzFrameSetAbsPoint takes framehandle frame, framepointtype point, real x, real y returns nothing
native BlzFrameClearAllPoints takes framehandle frame returns nothing
native BlzFrameSetAllPoints takes framehandle frame, framehandle relative returns nothing
native BlzFrameSetSize takes framehandle frame, real width, real height returns nothing
native BlzFrameGetWidth takes framehandle frame returns real
native BlzFrameGetHeight takes framehandle frame returns real
native BlzFrameSetVisible takes framehandle frame, boolean visible returns nothing
native BlzFrameIsVisible takes framehandle frame returns boolean
native BlzFrameSetText takes framehandle frame, string text returns nothing
native BlzFrameGetText takes framehandle frame returns string
native BlzFrameSetTextSizeLimit takes framehandle frame, integer size returns nothing
native BlzFrameGetTextSizeLimit takes framehandle frame returns integer
native BlzFrameSetFocus takes framehandle frame, boolean flag returns nothing
native BlzFrameSetEnable takes framehandle frame, boolean enabled returns nothing
native BlzFrameGetEnable takes framehandle frame returns boolean
native BlzFrameSetAlpha takes framehandle frame, integer alpha returns nothing
native BlzFrameGetAlpha takes framehandle frame returns integer
native BlzFrameSetScale takes framehandle frame, real scale returns nothing
native BlzConvertColor takes integer a, integer r, integer g, integer b returns integer
native BlzFrameSetTextColor takes framehandle frame, integer color returns nothing
native BlzFrameSetVertexColor takes framehandle frame, integer color returns nothing
native BlzFrameSetFont takes framehandle frame, string fileName, real height, integer flags returns nothing
constant native ConvertTextAlignType takes integer i returns textaligntype
native BlzFrameSetTextAlignment takes framehandle frame, textaligntype vert, textaligntype horz returns nothing
native BlzFrameSetLevel takes framehandle frame, integer level returns nothing
native BlzFrameSetTooltip takes framehandle frame, framehandle tooltip returns nothing
native BlzFrameSetValue takes framehandle frame, real value returns nothing
native BlzFrameGetValue takes framehandle frame returns real
native BlzFrameSetMinMaxValue takes framehandle frame, real minValue, real maxValue returns nothing
native BlzFrameSetStepSize takes framehandle frame, real stepSize returns nothing
native BlzFrameSetTexture takes framehandle frame, string texFile, integer flag, boolean blend returns nothing
native BlzFrameSetSpriteAnimate takes framehandle frame, integer primaryProp, integer flags returns nothing
native BlzFrameAddText takes framehandle frame, string text returns nothing
native BlzFrameCageMouse takes framehandle frame, boolean enable returns nothing
native BlzFrameSetModel takes framehandle frame, string modelFile, integer cameraIndex returns nothing
native BlzLoadTOCFile takes string TOCFile returns boolean
native BlzCreateFrame takes string name, framehandle owner, integer priority, integer createContext returns framehandle
native BlzCreateSimpleFrame takes string name, framehandle owner, integer createContext returns framehandle
native BlzCreateFrameByType takes string typeName, string name, framehandle owner, string inherits, integer createContext returns framehandle
native CreateLocalFrame takes string name, framehandle owner, integer priority, integer createContext returns localframe
native CreateLocalSimpleFrame takes string name, framehandle owner, integer createContext returns localframe
native CreateLocalFrameByType takes string typeName, string name, framehandle owner, string inherits, integer createContext returns localframe
native BlzDestroyFrame takes framehandle frame returns nothing
native BlzFrameGetParent takes framehandle frame returns framehandle
native BlzFrameSetParent takes framehandle frame, framehandle parent returns nothing
native BlzFrameGetChildrenCount takes framehandle frame returns integer
native BlzFrameGetChild takes framehandle frame, integer index returns framehandle
native BlzFrameGetName takes framehandle frame returns string
constant native ConvertFrameEventType takes integer i returns frameeventtype
native BlzTriggerRegisterFrameEvent takes trigger whichTrigger, framehandle frame, frameeventtype eventId returns event
native BlzGetTriggerFrame takes nothing returns framehandle
native BlzGetTriggerFrameEvent takes nothing returns frameeventtype
native BlzGetTriggerFrameValue takes nothing returns real
native BlzGetTriggerFrameText takes nothing returns string
native BlzFrameClick takes framehandle frame returns nothing
native BlzEnableCursor takes boolean enable returns nothing
// The window's size in the system's own pixels (a display of a scale of 2: half its pixels).
native BlzGetLocalClientWidth takes nothing returns integer
native BlzGetLocalClientHeight takes nothing returns integer
native WC3RunVersion takes nothing returns integer
native FrameSetLight takes framehandle frame, real x, real y, real z, integer color, integer ambient returns nothing
native FrameClearLight takes framehandle frame returns nothing
native FrameHold takes framehandle frame, integer what, boolean hold returns nothing
// The screen frozen and brought back by a transition (https://gl-transitions.com): ScreenTransitionName first, it sets the parameters to their defaults.
// Called in main, while the map loads, ScreenFreeze and ScreenTransitionStart wait for the loading screen's end: from it to the game.
native ScreenFreeze takes nothing returns nothing
native ScreenTransitionName takes string name returns boolean
native ScreenTransitionTime takes real seconds returns nothing
native ScreenTransitionRealParam takes string param, real value returns boolean
native ScreenTransitionVectorParam takes string param, real x, real y returns boolean
native ScreenTransitionColorParam takes string param, integer red, integer green, integer blue, integer alpha returns boolean
native ScreenTransitionTextureParam takes string param, string path returns boolean
native ScreenTransitionStart takes nothing returns nothing
// Called in main: whether the loaded map waits for a key or a click to begin (single player; it does by default if it has a loading screen of its own).
native EnableLoadingPressAKey takes boolean enable returns nothing

// Reforged's, as 1.26a has it: 12 players, 16 slots, the neutral ones 12 to 15.
native BlzBitAnd takes integer x, integer y returns integer
native BlzBitOr takes integer x, integer y returns integer
native BlzBitXor takes integer x, integer y returns integer
constant native MathRound takes real r returns integer
constant native GetBJMaxPlayers takes nothing returns integer
constant native GetBJMaxPlayerSlots takes nothing returns integer
constant native GetBJPlayerNeutralVictim takes nothing returns integer
constant native GetBJPlayerNeutralExtra takes nothing returns integer
constant native GetPlayerNeutralPassive takes nothing returns integer
constant native GetPlayerNeutralAggressive takes nothing returns integer
native BlzGroupGetSize takes group whichGroup returns integer
native BlzGroupUnitAt takes group whichGroup, integer index returns unit
native BlzGroupAddGroupFast takes group whichGroup, group addGroup returns integer
native BlzGroupRemoveGroupFast takes group whichGroup, group removeGroup returns integer

// Reforged's: units.
native BlzGetLocalUnitZ takes unit whichUnit returns real
native BlzGetUnitZ takes unit whichUnit returns real
native BlzGetUnitArmor takes unit whichUnit returns real
native BlzSetUnitArmor takes unit whichUnit, real armorAmount returns nothing
native BlzGetUnitCollisionSize takes unit whichUnit returns real
native BlzGetUnitDiceNumber takes unit whichUnit, integer weaponIndex returns integer
native BlzSetUnitDiceNumber takes unit whichUnit, integer diceNumber, integer weaponIndex returns nothing
native BlzGetUnitDiceSides takes unit whichUnit, integer weaponIndex returns integer
native BlzSetUnitDiceSides takes unit whichUnit, integer diceSides, integer weaponIndex returns nothing
native BlzGetUnitBaseDamage takes unit whichUnit, integer weaponIndex returns integer
native BlzSetUnitBaseDamage takes unit whichUnit, integer baseDamage, integer weaponIndex returns nothing
native BlzGetUnitAttackCooldown takes unit whichUnit, integer weaponIndex returns real
native BlzSetUnitAttackCooldown takes unit whichUnit, real cooldown, integer weaponIndex returns nothing
native BlzGetUnitMaxHP takes unit whichUnit returns integer
native BlzSetUnitMaxHP takes unit whichUnit, integer hp returns nothing
native BlzGetUnitMaxMana takes unit whichUnit returns integer
native BlzSetUnitMaxMana takes unit whichUnit, integer mana returns nothing
native BlzIsUnitInvulnerable takes unit whichUnit returns boolean
native BlzIsUnitSelectable takes unit whichUnit returns boolean
native BlzPauseUnitEx takes unit whichUnit, boolean flag returns nothing
native BlzResetUnitAttack takes unit whichUnit, integer weaponIndex returns nothing
native BlzSetHeroProperName takes unit whichUnit, string heroProperName returns nothing
native BlzSetUnitName takes unit whichUnit, string name returns nothing
native BlzSetUnitFacingEx takes unit whichUnit, real facingAngle returns nothing
native BlzShowUnitTeamGlow takes unit whichUnit, boolean show returns nothing
native BlzUnitCancelTimedLife takes unit whichUnit returns nothing
native BlzUnitIsAlive takes unit whichUnit returns boolean
native BlzGetUnitAnimationDuration takes unit whichUnit, string whichAnimation returns real
native BlzGetUnitAnimationDurationByIndex takes unit whichUnit, integer index returns real

// Reforged's: players.
native BlzDecPlayerTechResearched takes player whichPlayer, integer techid, integer levels returns nothing
native BlzForceHasPlayer takes force whichForce, player whichPlayer returns boolean
native BlzGetPlayerTownHallCount takes player whichPlayer returns integer
constant native GetPlayerHandicapReviveTime takes player whichPlayer returns real
constant native SetPlayerHandicapReviveTime takes player whichPlayer, real handicap returns nothing

// Reforged's: damage's events.
constant native GetPlayerHandicapDamage takes player whichPlayer returns real
constant native SetPlayerHandicapDamage takes player whichPlayer, real handicap returns nothing
native BlzGetEventDamageTarget takes nothing returns unit
native BlzGetEventDamageType takes nothing returns damagetype
native BlzSetEventDamage takes real damage returns nothing
native BlzSetEventDamageType takes damagetype damageType returns boolean
native BlzGetEventAttackType takes nothing returns attacktype
native BlzSetEventAttackType takes attacktype attackType returns boolean
native BlzGetEventWeaponType takes nothing returns weapontype
native BlzSetEventWeaponType takes weapontype weaponType returns boolean
native BlzGetEventIsAttack takes nothing returns boolean
native BlzUnitHeal takes unit whichUnit, unit source, real life, boolean isItem, boolean applyStatBonuses returns real

// Reforged's: orders and triggers.
native BlzGetUnitOrderCount takes unit whichUnit returns integer
native BlzUnitClearOrders takes unit whichUnit, boolean onlyQueued returns nothing
native BlzUnitForceStopOrder takes unit whichUnit, boolean clearQueue returns nothing
native BlzUnitInterruptAttack takes unit whichUnit returns nothing
native BlzQueueImmediateOrderById takes unit whichUnit, integer order returns boolean
native BlzQueuePointOrderById takes unit whichUnit, integer order, real x, real y returns boolean
native BlzQueueTargetOrderById takes unit whichUnit, integer order, widget targetWidget returns boolean
native BlzQueueInstantPointOrderById takes unit whichUnit, integer order, real x, real y, widget instantTargetWidget returns boolean
native BlzQueueInstantTargetOrderById takes unit whichUnit, integer order, widget targetWidget, widget instantTargetWidget returns boolean
native BlzQueueBuildOrderById takes unit whichPeon, integer unitId, real x, real y returns boolean
native BlzQueueNeutralImmediateOrderById takes player forWhichPlayer,unit neutralStructure, integer unitId returns boolean
native BlzQueueNeutralPointOrderById takes player forWhichPlayer,unit neutralStructure, integer unitId, real x, real y returns boolean
native BlzQueueNeutralTargetOrderById takes player forWhichPlayer,unit neutralStructure, integer unitId, widget target returns boolean
native TriggerRegisterCommandEvent takes trigger whichTrigger, integer whichAbility, string order returns event
native TriggerRegisterUpgradeCommandEvent takes trigger whichTrigger, integer whichUpgrade returns event
native BlzTriggerInterrupt takes trigger whichTrigger returns nothing
native BlzTriggerIsRunning takes trigger whichTrigger returns boolean

// Reforged's: abilities.
native BlzGetUnitAbility takes unit whichUnit, integer abilId returns ability
native BlzGetUnitAbilityByIndex takes unit whichUnit, integer index returns ability
native BlzGetAbilityId takes ability whichAbility returns integer
native BlzGetItemAbility takes item whichItem, integer abilCode returns ability
native BlzGetItemAbilityByIndex takes item whichItem, integer index returns ability
native BlzItemAddAbility takes item whichItem, integer abilCode returns boolean
native BlzItemRemoveAbility takes item whichItem, integer abilCode returns boolean
native BlzGetAbilityCooldown takes integer abilId, integer level returns real
native BlzGetAbilityManaCost takes integer abilId, integer level returns integer
native BlzGetUnitAbilityCooldown takes unit whichUnit, integer abilId, integer level returns real
native BlzSetUnitAbilityCooldown takes unit whichUnit, integer abilId, integer level, real cooldown returns nothing
native BlzGetUnitAbilityCooldownRemaining takes unit whichUnit, integer abilId returns real
native BlzSetUnitAbilityCooldownRemaining takes unit whichUnit, integer abilId, real duration returns nothing
native BlzAdjustUnitAbilityCooldownRemaining takes unit whichUnit, integer abilId, real duration returns nothing
native BlzGetUnitAbilityCooldownPercent takes unit whichUnit, integer abilId returns real
native BlzSetUnitAbilityCooldownPercent takes unit whichUnit, integer abilId, real percent returns nothing
native BlzAdjustUnitAbilityCooldownPercent takes unit whichUnit, integer abilId, real percent returns nothing
native BlzStartUnitAbilityCooldown takes unit whichUnit, integer abilCode, real cooldown returns nothing
native BlzEndUnitAbilityCooldown takes unit whichUnit, integer abilCode returns nothing
native BlzGetUnitAbilityManaCost takes unit whichUnit, integer abilId, integer level returns integer
native BlzSetUnitAbilityManaCost takes unit whichUnit, integer abilId, integer level, integer manaCost returns nothing
native BlzUnitDisableAbility takes unit whichUnit, integer abilId, boolean flag, boolean hideUI returns nothing
native BlzUnitHideAbility takes unit whichUnit, integer abilId, boolean flag returns nothing
native BlzUnitEnableAuras takes unit whichUnit, boolean enable, boolean affectsUI returns nothing

// Reforged's: abilities' texts, icons, places.
native BlzGetAbilityActivatedIcon takes integer abilCode returns string
native BlzGetAbilityActivatedPosX takes integer abilCode returns integer
native BlzGetAbilityActivatedPosY takes integer abilCode returns integer
native BlzGetAbilityIcon takes integer abilCode returns string
native BlzGetAbilityPosX takes integer abilCode returns integer
native BlzGetAbilityPosY takes integer abilCode returns integer
native BlzSetAbilityActivatedIcon takes integer abilCode, string iconPath returns nothing
native BlzSetAbilityActivatedPosX takes integer abilCode, integer x returns nothing
native BlzSetAbilityActivatedPosY takes integer abilCode, integer y returns nothing
native BlzSetAbilityIcon takes integer abilCode, string iconPath returns nothing
native BlzSetAbilityPosX takes integer abilCode, integer x returns nothing
native BlzSetAbilityPosY takes integer abilCode, integer y returns nothing
native BlzGetAbilityActivatedExtendedTooltip takes integer abilCode, integer level returns string
native BlzGetAbilityActivatedTooltip takes integer abilCode, integer level returns string
native BlzGetAbilityExtendedTooltip takes integer abilCode, integer level returns string
native BlzGetAbilityResearchExtendedTooltip takes integer abilCode, integer level returns string
native BlzGetAbilityResearchTooltip takes integer abilCode, integer level returns string
native BlzGetAbilityTooltip takes integer abilCode, integer level returns string
native BlzSetAbilityActivatedExtendedTooltip takes integer abilCode, string extendedTooltip, integer level returns nothing
native BlzSetAbilityActivatedTooltip takes integer abilCode, string tooltip, integer level returns nothing
native BlzSetAbilityExtendedTooltip takes integer abilCode, string extendedTooltip, integer level returns nothing
native BlzSetAbilityResearchExtendedTooltip takes integer abilCode, string researchExtendedTooltip, integer level returns nothing
native BlzSetAbilityResearchTooltip takes integer abilCode, string researchTooltip, integer level returns nothing
native BlzSetAbilityTooltip takes integer abilCode, string tooltip, integer level returns nothing

// Reforged's: items and skins.
native BlzGetItemExtendedTooltip takes item whichItem returns string
native BlzGetItemTooltip takes item whichItem returns string
native BlzSetItemExtendedTooltip takes item whichItem, string extendedTooltip returns nothing
native BlzSetItemTooltip takes item whichItem, string tooltip returns nothing
constant native BlzGetAbsorbingItem takes nothing returns item
native BlzGetItemDescription takes item whichItem returns string
native BlzGetItemIconPath takes item whichItem returns string
constant native BlzGetManipulatedItemWasAbsorbed takes nothing returns boolean
constant native BlzGetStackingItemSource takes nothing returns item
constant native BlzGetStackingItemTarget takes nothing returns item
constant native BlzGetStackingItemTargetPreviousCharges takes nothing returns integer
native BlzSetItemColor takes item whichItem, playercolor whichColor returns nothing
native BlzSetItemDescription takes item whichItem, string description returns nothing
native BlzSetItemIconPath takes item whichItem, string iconPath returns nothing
native BlzSetItemName takes item whichItem, string name returns nothing
native SetItemColor takes item whichItem, playercolor whichColor returns nothing
native BlzCreateItemWithSkin takes integer itemid, real x, real y, integer skinId returns item
native BlzCreateUnitWithSkin takes player id, integer unitid, real x, real y, real face, integer skinId returns unit
native BlzGetItemSkin takes item whichItem returns integer
native BlzGetUnitSkin takes unit whichUnit returns integer
native BlzSetItemSkin takes item whichItem, integer skinId returns nothing
native BlzSetUnitSkin takes unit whichUnit, integer skinId returns nothing
native SetPlayerRaceSkin takes player whichPlayer, racepreference whichRacePreference returns nothing
native SkinManagerGetLocalPath takes string key returns string

// Reforged's: an ability's fields.
native BlzAddAbilityIntegerLevelArrayField takes ability whichAbility, abilityintegerlevelarrayfield whichField, integer level, integer value returns boolean
native BlzAddAbilityStringLevelArrayField takes ability whichAbility, abilitystringlevelarrayfield whichField, integer level, string value returns boolean
native BlzGetAbilityBooleanField takes ability whichAbility, abilitybooleanfield whichField returns boolean
native BlzGetAbilityBooleanLevelArrayField takes ability whichAbility, abilitybooleanlevelarrayfield whichField, integer level, integer index returns boolean
native BlzGetAbilityBooleanLevelField takes ability whichAbility, abilitybooleanlevelfield whichField, integer level returns boolean
native BlzGetAbilityIntegerField takes ability whichAbility, abilityintegerfield whichField returns integer
native BlzGetAbilityIntegerLevelArrayField takes ability whichAbility, abilityintegerlevelarrayfield whichField, integer level, integer index returns integer
native BlzGetAbilityIntegerLevelField takes ability whichAbility, abilityintegerlevelfield whichField, integer level returns integer
native BlzGetAbilityRealField takes ability whichAbility, abilityrealfield whichField returns real
native BlzGetAbilityRealLevelArrayField takes ability whichAbility, abilityreallevelarrayfield whichField, integer level, integer index returns real
native BlzGetAbilityRealLevelField takes ability whichAbility, abilityreallevelfield whichField, integer level returns real
native BlzGetAbilityStringField takes ability whichAbility, abilitystringfield whichField returns string
native BlzGetAbilityStringLevelArrayField takes ability whichAbility, abilitystringlevelarrayfield whichField, integer level, integer index returns string
native BlzGetAbilityStringLevelField takes ability whichAbility, abilitystringlevelfield whichField, integer level returns string
native BlzRemoveAbilityIntegerLevelArrayField takes ability whichAbility, abilityintegerlevelarrayfield whichField, integer level, integer value returns boolean
native BlzRemoveAbilityStringLevelArrayField takes ability whichAbility, abilitystringlevelarrayfield whichField, integer level, string value returns boolean
native BlzSetAbilityBooleanField takes ability whichAbility, abilitybooleanfield whichField, boolean value returns boolean
native BlzSetAbilityBooleanLevelArrayField takes ability whichAbility, abilitybooleanlevelarrayfield whichField, integer level, integer index, boolean value returns boolean
native BlzSetAbilityBooleanLevelField takes ability whichAbility, abilitybooleanlevelfield whichField, integer level, boolean value returns boolean
native BlzSetAbilityIntegerField takes ability whichAbility, abilityintegerfield whichField, integer value returns boolean
native BlzSetAbilityIntegerLevelArrayField takes ability whichAbility, abilityintegerlevelarrayfield whichField, integer level, integer index, integer value returns boolean
native BlzSetAbilityIntegerLevelField takes ability whichAbility, abilityintegerlevelfield whichField, integer level, integer value returns boolean
native BlzSetAbilityRealField takes ability whichAbility, abilityrealfield whichField, real value returns boolean
native BlzSetAbilityRealLevelArrayField takes ability whichAbility, abilityreallevelarrayfield whichField, integer level, integer index, real value returns boolean
native BlzSetAbilityRealLevelField takes ability whichAbility, abilityreallevelfield whichField, integer level, real value returns boolean
native BlzSetAbilityStringField takes ability whichAbility, abilitystringfield whichField, string value returns boolean
native BlzSetAbilityStringLevelArrayField takes ability whichAbility, abilitystringlevelarrayfield whichField, integer level, integer index, string value returns boolean
native BlzSetAbilityStringLevelField takes ability whichAbility, abilitystringlevelfield whichField, integer level, string value returns boolean

// Reforged's: fields of units, their weapons, items.
native BlzGetItemBooleanField takes item whichItem, itembooleanfield whichField returns boolean
native BlzGetItemIntegerField takes item whichItem, itemintegerfield whichField returns integer
native BlzGetItemRealField takes item whichItem, itemrealfield whichField returns real
native BlzGetItemStringField takes item whichItem, itemstringfield whichField returns string
native BlzGetUnitBooleanField takes unit whichUnit, unitbooleanfield whichField returns boolean
native BlzGetUnitIntegerField takes unit whichUnit, unitintegerfield whichField returns integer
native BlzGetUnitRealField takes unit whichUnit, unitrealfield whichField returns real
native BlzGetUnitStringField takes unit whichUnit, unitstringfield whichField returns string
native BlzGetUnitWeaponBooleanField takes unit whichUnit, unitweaponbooleanfield whichField, integer index returns boolean
native BlzGetUnitWeaponIntegerField takes unit whichUnit, unitweaponintegerfield whichField, integer index returns integer
native BlzGetUnitWeaponRealField takes unit whichUnit, unitweaponrealfield whichField, integer index returns real
native BlzGetUnitWeaponStringField takes unit whichUnit, unitweaponstringfield whichField, integer index returns string
native BlzSetItemBooleanField takes item whichItem, itembooleanfield whichField, boolean value returns boolean
native BlzSetItemIntegerField takes item whichItem, itemintegerfield whichField, integer value returns boolean
native BlzSetItemRealField takes item whichItem, itemrealfield whichField, real value returns boolean
native BlzSetItemStringField takes item whichItem, itemstringfield whichField, string value returns boolean
native BlzSetUnitBooleanField takes unit whichUnit, unitbooleanfield whichField, boolean value returns boolean
native BlzSetUnitIntegerField takes unit whichUnit, unitintegerfield whichField, integer value returns boolean
native BlzSetUnitRealField takes unit whichUnit, unitrealfield whichField, real value returns boolean
native BlzSetUnitStringField takes unit whichUnit, unitstringfield whichField, string value returns boolean
native BlzSetUnitWeaponBooleanField takes unit whichUnit, unitweaponbooleanfield whichField, integer index, boolean value returns boolean
native BlzSetUnitWeaponIntegerField takes unit whichUnit, unitweaponintegerfield whichField, integer index, integer value returns boolean
native BlzSetUnitWeaponRealField takes unit whichUnit, unitweaponrealfield whichField, integer index, real value returns boolean
native BlzSetUnitWeaponStringField takes unit whichUnit, unitweaponstringfield whichField, integer index, string value returns boolean

// Reforged's types' values: a number (or a field's code) as it is.
constant native ConvertMouseButtonType takes integer i returns mousebuttontype
constant native ConvertMappedField takes integer i returns mappedfield
constant native ConvertAttachmentType takes integer i returns attachmenttype
constant native ConvertBoneType takes integer i returns bonetype
constant native ConvertCursorAnimType takes integer i returns cursoranimtype
constant native ConvertDamageFlag takes integer i returns damageflag
constant native ConvertTimeType takes integer i returns timetype
constant native ConvertRenderStage takes integer i returns renderstage
constant native ConvertConnectionType takes integer i returns connectiontype
constant native ConvertAnimType takes integer i returns animtype
constant native ConvertSubAnimType takes integer i returns subanimtype
constant native ConvertOsKeyType takes integer i returns oskeytype
constant native ConvertAbilityIntegerField takes integer i returns abilityintegerfield
constant native ConvertAbilityRealField takes integer i returns abilityrealfield
constant native ConvertAbilityBooleanField takes integer i returns abilitybooleanfield
constant native ConvertAbilityStringField takes integer i returns abilitystringfield
constant native ConvertAbilityIntegerLevelField takes integer i returns abilityintegerlevelfield
constant native ConvertAbilityRealLevelField takes integer i returns abilityreallevelfield
constant native ConvertAbilityBooleanLevelField takes integer i returns abilitybooleanlevelfield
constant native ConvertAbilityStringLevelField takes integer i returns abilitystringlevelfield
constant native ConvertAbilityIntegerLevelArrayField takes integer i returns abilityintegerlevelarrayfield
constant native ConvertAbilityRealLevelArrayField takes integer i returns abilityreallevelarrayfield
constant native ConvertAbilityBooleanLevelArrayField takes integer i returns abilitybooleanlevelarrayfield
constant native ConvertAbilityStringLevelArrayField takes integer i returns abilitystringlevelarrayfield
constant native ConvertUnitIntegerField takes integer i returns unitintegerfield
constant native ConvertUnitRealField takes integer i returns unitrealfield
constant native ConvertUnitBooleanField takes integer i returns unitbooleanfield
constant native ConvertUnitStringField takes integer i returns unitstringfield
constant native ConvertUnitWeaponIntegerField takes integer i returns unitweaponintegerfield
constant native ConvertUnitWeaponRealField takes integer i returns unitweaponrealfield
constant native ConvertUnitWeaponBooleanField takes integer i returns unitweaponbooleanfield
constant native ConvertUnitWeaponStringField takes integer i returns unitweaponstringfield
constant native ConvertItemIntegerField takes integer i returns itemintegerfield
constant native ConvertItemRealField takes integer i returns itemrealfield
constant native ConvertItemBooleanField takes integer i returns itembooleanfield
constant native ConvertItemStringField takes integer i returns itemstringfield
constant native ConvertMoveType takes integer i returns movetype
constant native ConvertTargetFlag takes integer i returns targetflag
constant native ConvertArmorType takes integer i returns armortype
constant native ConvertHeroAttribute takes integer i returns heroattribute
constant native ConvertDefenseType takes integer i returns defensetype
constant native ConvertCollisionType takes integer i returns collisiontype
constant native ConvertPathingAIType takes integer i returns pathingaitype
constant native ConvertRegenType takes integer i returns regentype
constant native ConvertUnitCategory takes integer i returns unitcategory
constant native ConvertPathingFlag takes integer i returns pathingflag
constant native ConvertFogStyle takes integer i returns fogstyle
constant native ConvertEquipmentType takes integer i returns equipmentType
constant native ConvertItemTag takes integer i returns itemTag
constant native ConvertLoadoutSlot takes integer i returns loadoutslot

// Reforged's: special effects, a hero's glow.
native AllowHeroGlowOnUnit takes unit whichUnit returns nothing
native BlzGetLocalSpecialEffectX takes effect whichEffect returns real
native BlzGetLocalSpecialEffectY takes effect whichEffect returns real
native BlzGetLocalSpecialEffectZ takes effect whichEffect returns real
native BlzGetSpecialEffectScale takes effect whichEffect returns real
native BlzPlaySpecialEffect takes effect whichEffect, animtype whichAnim returns nothing
native BlzPlaySpecialEffectWithTimeScale takes effect whichEffect, animtype whichAnim, real timeScale returns nothing
native BlzQueueSpecialEffectAnimation takes effect whichEffect, string whichAnimation returns nothing
native BlzRemoveEffect takes effect whichEffect returns nothing
native BlzResetSpecialEffectMatrix takes effect whichEffect returns nothing
native BlzSetSpecialEffectAlpha takes effect whichEffect, integer alpha returns nothing
native BlzSetSpecialEffectAnimation takes effect whichEffect, string whichAnimation returns nothing
native BlzSetSpecialEffectAnimationBlendTime takes effect whichEffect, real blendTime returns nothing
native BlzSetSpecialEffectColor takes effect whichEffect, integer r, integer g, integer b returns nothing
native BlzSetSpecialEffectColorByPlayer takes effect whichEffect, player whichPlayer returns nothing
native BlzSetSpecialEffectHeight takes effect whichEffect, real height returns nothing
native BlzSetSpecialEffectMatrixScale takes effect whichEffect, real x, real y, real z returns nothing
native BlzSetSpecialEffectOrientation takes effect whichEffect, real yaw, real pitch, real roll returns nothing
native BlzSetSpecialEffectPitch takes effect whichEffect, real pitch returns nothing
native BlzSetSpecialEffectPosition takes effect whichEffect, real x, real y, real z returns nothing
native BlzSetSpecialEffectPositionLoc takes effect whichEffect, location loc returns nothing
native BlzSetSpecialEffectRoll takes effect whichEffect, real roll returns nothing
native BlzSetSpecialEffectScale takes effect whichEffect, real scale returns nothing
native BlzSetSpecialEffectTime takes effect whichEffect, real time returns nothing
native BlzSetSpecialEffectTimeScale takes effect whichEffect, real timeScale returns nothing
native BlzSetSpecialEffectX takes effect whichEffect, real x returns nothing
native BlzSetSpecialEffectY takes effect whichEffect, real y returns nothing
native BlzSetSpecialEffectYaw takes effect whichEffect, real yaw returns nothing
native BlzSetSpecialEffectZ takes effect whichEffect, real z returns nothing
native BlzSpecialEffectAddSubAnimation takes effect whichEffect, subanimtype whichSubAnim returns nothing
native BlzSpecialEffectClearSubAnimations takes effect whichEffect returns nothing
native BlzSpecialEffectRemoveSubAnimation takes effect whichEffect, subanimtype whichSubAnim returns nothing
native DisallowHeroGlowOnUnit takes unit whichUnit returns nothing
native HeroGlowIsAllowedOnUnit takes unit whichUnit returns boolean

// Reforged's: icons on the minimap, effects on command buttons.
native CreateCommandButtonEffect takes integer abilityId, string order returns commandbuttoneffect
native CreateLearnCommandButtonEffect takes integer abilityId returns commandbuttoneffect
native CreateMinimapIcon takes real x, real y, integer red, integer green, integer blue, string pingPath, fogstate fogVisibility returns minimapicon
native CreateMinimapIconAtLoc takes location where, integer red, integer green, integer blue, string pingPath, fogstate fogVisibility returns minimapicon
native CreateMinimapIconOnUnit takes unit whichUnit, integer red, integer green, integer blue, string pingPath, fogstate fogVisibility returns minimapicon
native CreateUpgradeCommandButtonEffect takes integer whichUprgade returns commandbuttoneffect
native DestroyCommandButtonEffect takes commandbuttoneffect whichEffect returns nothing
native DestroyMinimapIcon takes minimapicon pingId returns nothing
native SetMinimapIconOrphanDestroy takes minimapicon whichMinimapIcon, boolean doDestroy returns nothing
native SetMinimapIconVisible takes minimapicon whichMinimapIcon, boolean visible returns nothing

// Reforged's: keys, the mouse, synced data.
native BlzGetMouseFocusUnit takes nothing returns unit
native BlzGetMouseScreenPosX takes nothing returns integer
native BlzGetMouseScreenPosY takes nothing returns integer
native BlzGetTriggerPlayerIsKeyDown takes nothing returns boolean
native BlzGetTriggerPlayerKey takes nothing returns oskeytype
native BlzGetTriggerPlayerMetaKey takes nothing returns integer
native BlzGetTriggerPlayerMouseButton takes nothing returns mousebuttontype
native BlzGetTriggerPlayerMousePosition takes nothing returns location
native BlzGetTriggerPlayerMouseX takes nothing returns real
native BlzGetTriggerPlayerMouseY takes nothing returns real
native BlzGetTriggerSyncData takes nothing returns string
native BlzGetTriggerSyncPrefix takes nothing returns string
native BlzIsKeyPressed takes oskeytype key returns boolean
native BlzIsMetaKeyPressed takes integer metakey returns boolean
native BlzIsMouseButtonPressed takes mousebuttontype mouseButtonType returns boolean
native BlzSendSyncData takes string prefix, string data returns boolean
native BlzSetMousePos takes integer x, integer y returns nothing
native BlzTriggerRegisterPlayerKeyEvent takes trigger whichTrigger, player whichPlayer, oskeytype key, integer metaKey, boolean keyDown returns event
native BlzTriggerRegisterPlayerSyncEvent takes trigger whichTrigger, player whichPlayer, string prefix, boolean fromServer returns event

// Reforged's: sounds, music, dialogue.
native BlzPauseThematicMusicOnFocusLost takes boolean pause returns nothing
native BlzSetThematicMusicAbsoluteVolume takes integer volume returns nothing
native GetDialogueSpeakerNameKey takes sound soundHandle returns string
native GetDialogueTextKey takes sound soundHandle returns string
native SetDialogueSpeakerNameKey takes sound soundHandle, string speakerName returns boolean
native SetDialogueTextKey takes sound soundHandle, string dialogueText returns boolean
native SetSoundFacialAnimationGroupLabel takes sound soundHandle, string groupLabel returns boolean
native SetSoundFacialAnimationLabel takes sound soundHandle, string animationLabel returns boolean
native SetSoundFacialAnimationSetFilepath takes sound soundHandle, string animationSetFilepath returns boolean
native SetThematicMusicVolume takes integer volume returns nothing
native StartSoundEx takes sound soundHandle, boolean fadeIn returns nothing

// Reforged's: the camera, what's drawn of the world.
native AddCameraBlocker takes rect where returns nothing
native BlzCameraGetCameraType takes nothing returns integer
native BlzCameraSetCameraType takes integer cameraType returns nothing
native BlzCameraSetupApplyForceDurationSmooth takes camerasetup whichSetup, boolean doPan, real forcedDuration, real easeInDuration, real easeOutDuration, real smoothFactor returns nothing
native BlzCameraSetupGetCameraType takes camerasetup whichSetup returns integer
native BlzCameraSetupGetLabel takes camerasetup whichSetup returns string
native BlzCameraSetupSetCameraType takes camerasetup whichSetup, integer cameraType returns nothing
native BlzCameraSetupSetLabel takes camerasetup whichSetup, string label returns nothing
native BlzGetCameraAllowsHotkeyTargetLock takes nothing returns boolean
native BlzHideCinematicPanels takes boolean enable returns nothing
native BlzSetCameraAllowsHotkeyTargetLock takes boolean allows returns nothing
native BlzShowSkyBox takes boolean show returns nothing
native BlzShowTerrain takes boolean show returns nothing
native CameraSetDepthOfFieldScale takes real scale returns nothing
native CameraSetFocalDistance takes real distance returns nothing
native EnableCameraBlocker takes rect r, boolean flag returns nothing
native GetCameraFieldControlledByInput takes camerafield whichField returns boolean
native SetCameraFieldControlledByInput takes camerafield whichField, boolean controlled returns nothing

// Reforged's: the interface.
native BlzChangeMinimapTerrainTex takes string texFile returns boolean
native BlzDisplayChatMessage takes player whichPlayer, integer recipient, string message returns nothing
native BlzEnableSelections takes boolean enableSelection, boolean enableSelectionCircle returns nothing
native BlzEnableTargetIndicator takes boolean enable returns nothing
native BlzEnableUIAutoPosition takes boolean enable returns nothing
native BlzFrameToPixelX takes real frameX returns integer
native BlzFrameToPixelY takes real frameY returns integer
native BlzGetAnimName takes animtype whichAnim returns string
native BlzGetHUDScale takes nothing returns real
native BlzGetLocale takes nothing returns string
native BlzHideOriginFrames takes boolean enable returns nothing
native BlzIsLocalClientActive takes nothing returns boolean
native BlzIsSelectionCircleEnabled takes nothing returns boolean
native BlzIsSelectionEnabled takes nothing returns boolean
native BlzIsTargetIndicatorEnabled takes nothing returns boolean
native BlzPixelToFrameX takes integer pixelX returns real
native BlzPixelToFrameY takes integer pixelY returns real
native BlzSetHUDScale takes integer percentage returns nothing
native BlzTextAreaFrameSetAutoScroll takes framehandle frame, boolean value returns nothing
native LoadFrameHandle takes hashtable table, integer parentKey, integer childKey returns framehandle
native SaveFrameHandle takes hashtable table, integer parentKey, integer childKey, framehandle whichFrameHandle returns boolean
native SetPortraitLight takes string portraitDNCFile returns nothing

// Reforged's: destructables, doodads.
native BlzCreateDeadDestructablePitchRoll takes integer objectid, real x, real y, real face, real roll, real pitch, real scale, integer variation returns destructable
native BlzCreateDeadDestructablePitchRollWithColor takes integer objectid, real x, real y, real face, real roll, real pitch, real scale, integer variation, playercolor color returns destructable
native BlzCreateDeadDestructableWithColor takes integer objectid, real x, real y, real face, real scale, integer variation, playercolor color returns destructable
native BlzCreateDeadDestructableWithSkin takes integer objectid, real x, real y, real face, real scale, integer variation, integer skinId returns destructable
native BlzCreateDeadDestructableWithSkinColor takes integer objectid, real x, real y, real face, real scale, integer variation, integer skinId, playercolor color returns destructable
native BlzCreateDeadDestructableWithSkinPitchRoll takes integer objectid, real x, real y, real face, real roll, real pitch, real scale, integer variation, integer skinId returns destructable
native BlzCreateDeadDestructableWithSkinPitchRollColor takes integer objectid, real x, real y, real face, real roll, real pitch, real scale, integer variation, integer skinId, playercolor color returns destructable
native BlzCreateDeadDestructableZPitchRoll takes integer objectid, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation returns destructable
native BlzCreateDeadDestructableZPitchRollWithColor takes integer objectid, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, playercolor color returns destructable
native BlzCreateDeadDestructableZWithColor takes integer objectid, real x, real y, real z, real face, real scale, integer variation, playercolor color returns destructable
native BlzCreateDeadDestructableZWithSkin takes integer objectid, real x, real y, real z, real face, real scale, integer variation, integer skinId returns destructable
native BlzCreateDeadDestructableZWithSkinColor takes integer objectid, real x, real y, real z, real face, real scale, integer variation, integer skinId, playercolor color returns destructable
native BlzCreateDeadDestructableZWithSkinPitchRoll takes integer objectid, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, integer skinId returns destructable
native BlzCreateDeadDestructableZWithSkinPitchRollColor takes integer objectid, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, integer skinId, playercolor color returns destructable
native BlzCreateDestructablePitchRoll takes integer objectid, real x, real y, real face, real roll, real pitch, real scale, integer variation returns destructable
native BlzCreateDestructablePitchRollWithColor takes integer objectid, real x, real y, real face, real roll, real pitch, real scale, integer variation, playercolor color returns destructable
native BlzCreateDestructableWithColor takes integer objectid, real x, real y, real face, real scale, integer variation, playercolor color returns destructable
native BlzCreateDestructableWithSkin takes integer objectid, real x, real y, real face, real scale, integer variation, integer skinId returns destructable
native BlzCreateDestructableWithSkinColor takes integer objectid, real x, real y, real face, real scale, integer variation, integer skinId, playercolor color returns destructable
native BlzCreateDestructableWithSkinPitchRoll takes integer objectid, real x, real y, real face, real roll, real pitch, real scale, integer variation, integer skinId returns destructable
native BlzCreateDestructableWithSkinPitchRollColor takes integer objectid, real x, real y, real face, real roll, real pitch, real scale, integer variation, integer skinId, playercolor color returns destructable
native BlzCreateDestructableZPitchRoll takes integer objectid, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation returns destructable
native BlzCreateDestructableZPitchRollWithColor takes integer objectid, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, playercolor color returns destructable
native BlzCreateDestructableZWithColor takes integer objectid, real x, real y, real z, real face, real scale, integer variation, playercolor color returns destructable
native BlzCreateDestructableZWithSkin takes integer objectid, real x, real y, real z, real face, real scale, integer variation, integer skinId returns destructable
native BlzCreateDestructableZWithSkinColor takes integer objectid, real x, real y, real z, real face, real scale, integer variation, integer skinId, playercolor color returns destructable
native BlzCreateDestructableZWithSkinPitchRoll takes integer objectid, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, integer skinId returns destructable
native BlzCreateDestructableZWithSkinPitchRollColor takes integer objectid, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, integer skinId, playercolor color returns destructable
native BlzGetDoodadId takes integer index returns integer
native BlzGetDoodadIsUsingModelAxes takes integer index returns boolean
native BlzGetDoodadPitch takes integer index returns real
native BlzGetDoodadRoll takes integer index returns real
native BlzGetDoodadScaleX takes integer index returns real
native BlzGetDoodadScaleY takes integer index returns real
native BlzGetDoodadScaleZ takes integer index returns real
native BlzGetDoodadVariation takes integer index returns integer
native BlzGetDoodadX takes integer index returns real
native BlzGetDoodadY takes integer index returns real
native BlzGetDoodadYaw takes integer index returns real
native BlzGetDoodadZ takes integer index returns real
native BlzGetNumDoodads takes nothing returns integer
native BlzSetSingleDoodadAnimation takes integer index, string animName, boolean animRandom returns nothing
native BlzSetSingleDoodadColor takes integer index, playercolor whichColor returns nothing
native SetDestructableColor takes destructable d, playercolor color returns nothing
native SetDestructableVertexColor takes destructable whichDestructable, integer red, integer green, integer blue, integer alpha returns nothing
native SetDoodadColor takes real x, real y, real radius, integer doodadID, boolean nearestOnly, playercolor whichColor returns nothing
native SetDoodadColorRect takes rect r, integer doodadID, playercolor whichColor returns nothing

// Reforged's: the fog, saving, the rest.
native BlzIsTerrainPathableEx takes real x, real y, pathingtype t returns boolean
native BlzSetTerrainFogColor takes real red, real green, real blue returns nothing
native BlzSetTerrainFogDensity takes real density returns nothing
native BlzSetTerrainFogDrawOverSky takes boolean drawOverSky returns nothing
native BlzSetTerrainFogHeightEnd takes real heightEnd returns nothing
native BlzSetTerrainFogHeightStart takes real heightStart returns nothing
native BlzSetTerrainFogLinearEnd takes real linearEnd returns nothing
native BlzSetTerrainFogLinearStart takes real linearStart returns nothing
native BlzSetTerrainFogMaxLinearDensity takes real maxLinearDensity returns nothing
native BlzSetTerrainFogStyle takes fogstyle style returns nothing
native BlzSetTerrainFogZEnd takes real ZEnd returns nothing
native BlzSetTerrainFogZStart takes real zStart returns nothing
constant native ParseTags takes string taggedString returns string
native SaveGameCheckpoint takes string saveFileName, boolean showWindow returns nothing
native SetMaxCheckpointSaves takes integer maxCheckpointSaves returns nothing
native SetTerrainFogExV takes integer style, real zstart, real zend, real density, real heightStart, real heightEnd, real linearStart, real linearEnd, real red, real green, real blue returns nothing

// Reforged's: bags, equipment.
constant native BlzGetEquippedItem takes nothing returns item
native BlzGetItemEquipmentType takes item whichItem returns equipmentType
native BlzGetItemTag takes item whichItem returns itemTag
constant native BlzGetUnequippedItem takes nothing returns item
native BlzIsItemEquipped takes item whichItem returns boolean
native BlzIsItemInBag takes item whichItem returns boolean
native BlzUnitCanEquipItemOfEquipmentType takes unit whichUnit, equipmentType equipmentId returns boolean
native BlzUnitEquipItem takes unit whichUnit, item whichItem returns boolean
native BlzUnitExtendedInventorySize takes unit whichUnit returns integer
native BlzUnitHasAnyItemEquipped takes unit whichUnit returns boolean
native BlzUnitHasItemBagged takes unit whichUnit, item whichItem returns boolean
native BlzUnitHasItemEquipmentOfType takes unit whichUnit, equipmentType equipmentId returns boolean
native BlzUnitHasItemEquipped takes unit whichUnit, item whichItem returns boolean
native BlzUnitHasLoadoutSlotEmpty takes unit whichUnit, loadoutslot itemSlot returns boolean
native BlzUnitItemInBagSlot takes unit whichUnit, integer itemSlot returns item
native BlzUnitItemInEquipmentSlot takes unit whichUnit, loadoutslot itemSlot returns item
native BlzUnitUnequipItem takes unit whichUnit, item whichItem returns nothing
native BlzUnitUnequipItemFromSlot takes unit whichUnit, loadoutslot slot returns item
native ChooseRandomItemExWithFilter takes itemtype whichType, integer level, equipmentType whichEquipmentType, itemTag whichTag returns integer
native ChooseRandomItemExWithFilterAndIncludes takes itemtype whichType, integer level, equipmentType whichEquipmentType, itemTag whichTag, boolean includeInvalidMorphs, boolean includeNonPickRandom returns integer
constant native GetEquippedItem takes nothing returns item
native GetItemEquipmentType takes item whichItem returns equipmentType
native GetItemTag takes item whichItem returns itemTag
constant native GetUnequippedItem takes nothing returns item
native IsItemEquipped takes item whichItem returns boolean
native IsItemInBag takes item whichItem returns boolean
native UnitCanEquipItemOfEquipmentType takes unit whichUnit, equipmentType equipmentId returns boolean
native UnitEquipItem takes unit whichUnit, item whichItem returns boolean
native UnitExtendedInventorySize takes unit whichUnit returns integer
native UnitHasAnyItemEquiped takes unit whichUnit returns boolean
native UnitHasItemBagged takes unit whichUnit, item whichItem returns boolean
native UnitHasItemEquipmentOfType takes unit whichUnit, equipmentType equipmentId returns boolean
native UnitHasItemEquipped takes unit whichUnit, item whichItem returns boolean
native UnitHasLoadoutSlotEmpty takes unit whichUnit, loadoutslot itemSlot returns boolean
native UnitItemInBagSlot takes unit whichUnit, integer itemSlot returns item
native UnitItemInEquipmentSlot takes unit whichUnit, loadoutslot itemSlot returns item
native UnitUnequipItem takes unit whichUnit, item whichItem returns nothing
native UnitUnequipItemFromSlot takes unit whichUnit, loadoutslot slot returns item

// Reforged's: the water.
native BlzSetHDWaterColor takes integer red, integer green, integer blue returns nothing
native BlzSetHDWaterColorOverride takes boolean override returns nothing
native BlzSetHDWaterEdgeSoftness takes integer edgeSoftness returns nothing
native BlzSetHDWaterEmissivity takes integer emissivity returns nothing
native BlzSetHDWaterEnvMapStrength takes integer envMapStrengthy returns nothing
native BlzSetHDWaterMaxOpacity takes integer maxOpacity returns nothing
native BlzSetHDWaterMinOpacity takes integer minOpacity returns nothing
native BlzSetHDWaterReflectivity takes integer reflectivity returns nothing
native BlzSetHDWaterVertexDisplacement takes integer vertexDisplacement returns nothing
native BlzSetHDWaterWaveStrength takes integer waveStrength returns nothing
native SetHDWaterParams takes integer red, integer green, integer blue, boolean useColor, integer vertexDisplacement, integer minOpacity, integer maxOpacity, integer reflectivity, integer emissivity, integer edgeSoftness, integer waveStrength returns nothing
native SetHDWaterParamsEx takes integer red, integer green, integer blue, boolean override, integer vertexDisplacement, integer minOpacity, integer maxOpacity, integer reflectivity, integer emissivity, integer edgeSoftness, integer waveStrength, integer envMapStrength returns nothing

// UjAPI's: numbers, bits, rawcodes.
native BitwiseAND takes integer a, integer b returns integer
native BitwiseGetBit takes integer i, integer bitIndex returns integer
native BitwiseGetByte takes integer i, integer byteIndex returns integer
native BitwiseNOT takes integer i returns integer
native BitwiseOR takes integer a, integer b returns integer
native BitwiseSetBit takes integer i, integer bitIndex, integer bitValue returns integer
native BitwiseSetByte takes integer i, integer byteIndex, integer byteValue returns integer
native BitwiseShiftLeft takes integer i, integer bitsToShift returns integer
native BitwiseShiftLeftLogical takes integer i, integer bitsToShift returns integer
native BitwiseShiftRight takes integer i, integer bitsToShift returns integer
native BitwiseShiftRightLogical takes integer i, integer bitsToShift returns integer
native BitwiseToInteger takes integer byte1, integer byte2, integer byte3, integer byte4 returns integer
native BitwiseXOR takes integer a, integer b returns integer
native HexToInt takes string hex returns integer
native Id2String takes integer i returns string
native IntToChar takes integer i returns string
native IntToHex takes integer i returns string
native IntToRoman takes integer i returns string
native MathAngleBetweenLocations takes location fromLoc, location toLoc returns real
native MathAngleBetweenPoints takes real fromX, real fromY, real toX, real toY returns real
native MathCosDeg takes real r returns real
native MathDistanceBetweenLocations takes location fromLoc, location toLoc returns real
native MathDistanceBetweenPoints takes real fromX, real fromY, real toX, real toY returns real
native MathIntegerAbs takes integer i returns integer
native MathIntegerClamp takes integer value, integer min, integer max returns integer
native MathIntegerLn takes integer i returns real
native MathIntegerLog takes integer i, integer base returns real
native MathIntegerMax takes integer a, integer b returns integer
native MathIntegerMin takes integer a, integer b returns integer
native MathIntegerModulo takes integer dividend, integer divisor returns integer
native MathIntegerSign takes integer i returns integer
native MathPointProjectionX takes real x, real angle, real distance returns real
native MathPointProjectionY takes real y, real angle, real distance returns real
native MathRealAbs takes real r returns real
native MathRealCeil takes real r returns real
native MathRealClamp takes real value, real min, real max returns real
native MathRealFloor takes real r returns real
native MathRealLerp takes real a, real b, real t returns real
native MathRealLn takes real r returns real
native MathRealLog takes real r, integer base returns real
native MathRealMax takes real a, real b returns real
native MathRealMin takes real a, real b returns real
native MathRealModulo takes real dividend, real divisor returns real
native MathRealRound takes real r returns real
native MathRealSign takes real r returns integer
native MathSinDeg takes real r returns real
native MathTanDeg takes real r returns real
native String2Id takes string idString returns integer

// UjAPI's: what has a place in the world.
native GetDestructableAnimationOffsetPercent takes destructable whichDestructable returns real
native GetDestructableCurrentAnimationId takes destructable whichDestructable returns integer
native GetDestructableCurrentAnimationName takes destructable whichDestructable returns string
native GetDestructableFacing takes destructable whichDestructable returns real
native GetDestructableHeight takes destructable whichDestructable returns real
native GetDestructableMatrixScaleX takes destructable whichDestructable returns real
native GetDestructableMatrixScaleY takes destructable whichDestructable returns real
native GetDestructableMatrixScaleZ takes destructable whichDestructable returns real
native GetDestructableModel takes destructable whichDestructable returns string
native GetDestructablePitch takes destructable whichDestructable returns real
native GetDestructablePlayerColour takes destructable whichDestructable returns playercolor
native GetDestructablePositionLoc takes destructable whichDestructable returns location
native GetDestructableRoll takes destructable whichDestructable returns real
native GetDestructableScale takes destructable whichDestructable returns real
native GetDestructableTimeScale takes destructable whichDestructable returns real
native GetDestructableVertexColour takes destructable whichDestructable returns integer
native GetDestructableYaw takes destructable whichDestructable returns real
native GetDestructableZ takes destructable whichDestructable returns real
native GetItemAnimationOffsetPercent takes item whichItem returns real
native GetItemCurrentAnimationId takes item whichItem returns integer
native GetItemCurrentAnimationName takes item whichItem returns string
native GetItemFacing takes item whichItem returns real
native GetItemHeight takes item whichItem returns real
native GetItemMatrixScaleX takes item whichItem returns real
native GetItemMatrixScaleY takes item whichItem returns real
native GetItemMatrixScaleZ takes item whichItem returns real
native GetItemModel takes item whichItem returns string
native GetItemPitch takes item whichItem returns real
native GetItemPlayerColour takes item whichItem returns playercolor
native GetItemRoll takes item whichItem returns real
native GetItemScale takes item whichItem returns real
native GetItemTimeScale takes item whichItem returns real
native GetItemVertexColour takes item whichItem returns integer
native GetItemYaw takes item whichItem returns real
native GetItemZ takes item whichItem returns real
native GetSpecialEffectAnimationOffsetPercent takes effect whichEffect returns real
native GetSpecialEffectColour takes effect whichEffect returns integer
native GetSpecialEffectCurrentAnimationId takes effect whichEffect returns integer
native GetSpecialEffectCurrentAnimationName takes effect whichEffect returns string
native GetSpecialEffectFacing takes effect whichEffect returns real
native GetSpecialEffectHeight takes effect whichEffect returns real
native GetSpecialEffectMatrixScaleX takes effect whichEffect returns real
native GetSpecialEffectMatrixScaleY takes effect whichEffect returns real
native GetSpecialEffectMatrixScaleZ takes effect whichEffect returns real
native GetSpecialEffectModel takes effect whichEffect returns string
native GetSpecialEffectPitch takes effect whichEffect returns real
native GetSpecialEffectPlayerColour takes effect whichEffect returns playercolor
native GetSpecialEffectPositionLoc takes effect whichEffect returns location
native GetSpecialEffectRoll takes effect whichEffect returns real
native GetSpecialEffectScale takes effect whichEffect returns real
native GetSpecialEffectTimeScale takes effect whichEffect returns real
native GetSpecialEffectX takes effect whichEffect returns real
native GetSpecialEffectY takes effect whichEffect returns real
native GetSpecialEffectYaw takes effect whichEffect returns real
native GetSpecialEffectZ takes effect whichEffect returns real
native GetUnitAnimationOffsetPercent takes unit whichUnit returns real
native GetUnitCurrentAnimationId takes unit whichUnit returns integer
native GetUnitCurrentAnimationName takes unit whichUnit returns string
native GetUnitHeight takes unit whichUnit returns real
native GetUnitMatrixScaleX takes unit whichUnit returns real
native GetUnitMatrixScaleY takes unit whichUnit returns real
native GetUnitMatrixScaleZ takes unit whichUnit returns real
native GetUnitModel takes unit whichUnit returns string
native GetUnitPitch takes unit whichUnit returns real
native GetUnitPlayerColour takes unit whichUnit returns playercolor
native GetUnitRoll takes unit whichUnit returns real
native GetUnitScale takes unit whichUnit returns real
native GetUnitTimeScale takes unit whichUnit returns real
native GetUnitVertexColour takes unit whichUnit returns integer
native GetUnitYaw takes unit whichUnit returns real
native GetUnitZ takes unit whichUnit returns real
native GetWar3ImageAnimationOffsetPercent takes war3image whichWar3Image returns real
native GetWar3ImageCurrentAnimationId takes war3image whichWar3Image returns integer
native GetWar3ImageCurrentAnimationName takes war3image whichWar3Image returns string
native GetWar3ImageFacing takes war3image whichWar3Image returns real
native GetWar3ImageHeight takes war3image whichWar3Image returns real
native GetWar3ImageMatrixScaleX takes war3image whichWar3Image returns real
native GetWar3ImageMatrixScaleY takes war3image whichWar3Image returns real
native GetWar3ImageMatrixScaleZ takes war3image whichWar3Image returns real
native GetWar3ImageModel takes war3image whichWar3Image returns string
native GetWar3ImagePitch takes war3image whichWar3Image returns real
native GetWar3ImagePlayerColour takes war3image whichWar3Image returns playercolor
native GetWar3ImagePositionLoc takes war3image whichWar3Image returns location
native GetWar3ImageRoll takes war3image whichWar3Image returns real
native GetWar3ImageScale takes war3image whichWar3Image returns real
native GetWar3ImageTimeScale takes war3image whichWar3Image returns real
native GetWar3ImageVertexColour takes war3image whichWar3Image returns integer
native GetWar3ImageX takes war3image whichWar3Image returns real
native GetWar3ImageY takes war3image whichWar3Image returns real
native GetWar3ImageYaw takes war3image whichWar3Image returns real
native GetWar3ImageZ takes war3image whichWar3Image returns real
native GetWidgetAnimationOffsetPercent takes widget whichWidget returns real
native GetWidgetCurrentAnimationId takes widget whichWidget returns integer
native GetWidgetCurrentAnimationName takes widget whichWidget returns string
native GetWidgetFacing takes widget whichWidget returns real
native GetWidgetHeight takes widget whichWidget returns real
native GetWidgetMatrixScaleX takes widget whichWidget returns real
native GetWidgetMatrixScaleY takes widget whichWidget returns real
native GetWidgetMatrixScaleZ takes widget whichWidget returns real
native GetWidgetModel takes widget whichWidget returns string
native GetWidgetPitch takes widget whichWidget returns real
native GetWidgetPlayerColour takes widget whichWidget returns playercolor
native GetWidgetPositionLoc takes widget whichWidget returns location
native GetWidgetRoll takes widget whichWidget returns real
native GetWidgetScale takes widget whichWidget returns real
native GetWidgetTimeScale takes widget whichWidget returns real
native GetWidgetVertexColour takes widget whichWidget returns integer
native GetWidgetYaw takes widget whichWidget returns real
native GetWidgetZ takes widget whichWidget returns real
native IsDestructableAnimationFrozen takes destructable whichDestructable returns boolean
native IsDestructableInRange takes destructable whichDestructable, destructable otherDestructable, real distance returns boolean
native IsDestructableInRangeLoc takes destructable whichDestructable, location whichLocation, real distance returns boolean
native IsDestructableInRangeXY takes destructable whichDestructable, real x, real y, real distance returns boolean
native IsItemAnimationFrozen takes item whichItem returns boolean
native IsItemInRange takes item whichItem, item otherItem, real distance returns boolean
native IsItemInRangeLoc takes item whichItem, location whichLocation, real distance returns boolean
native IsItemInRangeXY takes item whichItem, real x, real y, real distance returns boolean
native IsSpecialEffectAnimationFrozen takes effect whichEffect returns boolean
native IsSpecialEffectInRange takes effect whichEffect, effect otherEffect, real distance returns boolean
native IsSpecialEffectInRangeLoc takes effect whichEffect, location whichLocation, real distance returns boolean
native IsSpecialEffectInRangeXY takes effect whichEffect, real x, real y, real distance returns boolean
native IsSpecialEffectVisible takes effect whichEffect returns boolean
native IsUnitAnimationFrozen takes unit whichUnit returns boolean
native IsUnitInvulnerable takes unit whichUnit returns boolean
native IsWar3ImageAnimationFrozen takes war3image whichWar3Image returns boolean
native IsWar3ImageInRange takes war3image whichWar3Image, war3image otherWar3Image, real distance returns boolean
native IsWar3ImageInRangeLoc takes war3image whichWar3Image, location whichLocation, real distance returns boolean
native IsWar3ImageInRangeXY takes war3image whichWar3Image, real x, real y, real distance returns boolean
native IsWar3ImageInvulnerable takes war3image whichWar3Image returns boolean
native IsWar3ImageVisible takes war3image whichWar3Image returns boolean
native IsWidgetAnimationFrozen takes widget whichWidget returns boolean
native IsWidgetInRange takes widget whichWidget, widget otherWidget, real distance returns boolean
native IsWidgetInRangeLoc takes widget whichWidget, location whichLocation, real distance returns boolean
native IsWidgetInRangeXY takes widget whichWidget, real x, real y, real distance returns boolean
native IsWidgetInvulnerable takes widget whichWidget returns boolean
native IsWidgetVisible takes widget whichWidget returns boolean
native LoadWar3ImageHandle takes hashtable whichHashtable, integer parentKey, integer childKey returns war3image
native QueueDestructableAnimationByIndex takes destructable whichDestructable, integer animIndex returns nothing
native QueueItemAnimation takes item whichItem, string animationName returns nothing
native QueueItemAnimationByIndex takes item whichItem, integer animIndex returns nothing
native QueueSpecialEffectAnimation takes effect whichEffect, string animationName returns nothing
native QueueSpecialEffectAnimationByIndex takes effect whichEffect, integer animIndex returns nothing
native QueueUnitAnimationByIndex takes unit whichUnit, integer animIndex returns nothing
native QueueWar3ImageAnimation takes war3image whichWar3Image, string animationName returns nothing
native QueueWar3ImageAnimationByIndex takes war3image whichWar3Image, integer animIndex returns nothing
native QueueWidgetAnimation takes widget whichWidget, string animationName returns nothing
native QueueWidgetAnimationByIndex takes widget whichWidget, integer animIndex returns nothing
native ResetDestructableMatrix takes destructable whichDestructable returns nothing
native ResetDestructableZ takes destructable whichDestructable returns nothing
native ResetItemMatrix takes item whichItem returns nothing
native ResetItemZ takes item whichItem returns nothing
native ResetSpecialEffectMatrix takes effect whichEffect returns nothing
native ResetUnitMatrix takes unit whichUnit returns nothing
native ResetUnitZ takes unit whichUnit returns nothing
native ResetWar3ImageMatrix takes war3image whichWar3Image returns nothing
native ResetWar3ImageZ takes war3image whichWar3Image returns nothing
native ResetWidgetMatrix takes widget whichWidget returns nothing
native ResetWidgetZ takes widget whichWidget returns nothing
native SaveWar3ImageHandle takes hashtable whichHashtable, integer parentKey, integer childKey, war3image whichWar3Image returns boolean
native SetDestructableAnimationByIndex takes destructable whichDestructable, integer animIndex returns nothing
native SetDestructableAnimationFrozen takes destructable whichDestructable, boolean isFreeze returns nothing
native SetDestructableAnimationOffsetPercent takes destructable whichDestructable, real percent returns nothing
native SetDestructableAnimationWithRarity takes destructable whichDestructable, string animationName, raritycontrol rarity returns nothing
native SetDestructableAnimationWithRarityByIndex takes destructable whichDestructable, integer animIndex, raritycontrol rarity returns nothing
native SetDestructableFacing takes destructable whichDestructable, real facing, boolean isInstant returns nothing
native SetDestructableHeight takes destructable whichDestructable, real height returns nothing
native SetDestructableMatrixScale takes destructable whichDestructable, real x, real y, real z returns nothing
native SetDestructableModel takes destructable whichDestructable, string modelFile returns nothing
native SetDestructableModelEx takes destructable whichDestructable, string modelFile, integer playerId returns nothing
native SetDestructableOrientation takes destructable whichDestructable, real yaw, real pitch, real roll returns nothing
native SetDestructablePitch takes destructable whichDestructable, real pitch returns nothing
native SetDestructablePlayerColour takes destructable whichDestructable, playercolor color returns nothing
native SetDestructablePosition takes destructable whichDestructable, real x, real y returns nothing
native SetDestructablePositionLoc takes destructable whichDestructable, location whichLocation returns nothing
native SetDestructablePositionWithZ takes destructable whichDestructable, real x, real y, real z returns nothing
native SetDestructableRoll takes destructable whichDestructable, real roll returns nothing
native SetDestructableScale takes destructable whichDestructable, real scale returns nothing
native SetDestructableTimeScale takes destructable whichDestructable, real timeScale returns nothing
native SetDestructableVertexColour takes destructable whichDestructable, integer red, integer green, integer blue, integer alpha returns nothing
native SetDestructableX takes destructable whichDestructable, real x returns nothing
native SetDestructableY takes destructable whichDestructable, real y returns nothing
native SetDestructableYaw takes destructable whichDestructable, real yaw returns nothing
native SetDestructableZ takes destructable whichDestructable, real z returns nothing
native SetItemAnimation takes item whichItem, string animationName returns nothing
native SetItemAnimationByIndex takes item whichItem, integer animIndex returns nothing
native SetItemAnimationFrozen takes item whichItem, boolean isFreeze returns nothing
native SetItemAnimationOffsetPercent takes item whichItem, real percent returns nothing
native SetItemAnimationWithRarity takes item whichItem, string animationName, raritycontrol rarity returns nothing
native SetItemAnimationWithRarityByIndex takes item whichItem, integer animIndex, raritycontrol rarity returns nothing
native SetItemFacing takes item whichItem, real facing, boolean isInstant returns nothing
native SetItemHeight takes item whichItem, real height returns nothing
native SetItemMatrixScale takes item whichItem, real x, real y, real z returns nothing
native SetItemModel takes item whichItem, string modelFile returns nothing
native SetItemModelEx takes item whichItem, string modelFile, integer playerColourId returns nothing
native SetItemOrientation takes item whichItem, real yaw, real pitch, real roll returns nothing
native SetItemPitch takes item whichItem, real pitch returns nothing
native SetItemPlayerColour takes item whichItem, playercolor color returns nothing
native SetItemPositionWithZ takes item whichItem, real x, real y, real z returns nothing
native SetItemRoll takes item whichItem, real roll returns nothing
native SetItemScale takes item whichItem, real scale returns nothing
native SetItemTimeScale takes item whichItem, real timeScale returns nothing
native SetItemVertexColour takes item whichItem, integer red, integer green, integer blue, integer alpha returns nothing
native SetItemX takes item whichItem, real x returns nothing
native SetItemY takes item whichItem, real y returns nothing
native SetItemYaw takes item whichItem, real yaw returns nothing
native SetItemZ takes item whichItem, real z returns nothing
native SetSpecialEffectAlpha takes effect whichEffect, integer alpha returns nothing
native SetSpecialEffectAnimation takes effect whichEffect, string animationName returns nothing
native SetSpecialEffectAnimationByIndex takes effect whichEffect, integer animIndex returns nothing
native SetSpecialEffectAnimationFrozen takes effect whichEffect, boolean isFreeze returns nothing
native SetSpecialEffectAnimationOffsetPercent takes effect whichEffect, real percent returns nothing
native SetSpecialEffectAnimationWithRarity takes effect whichEffect, string animationName, raritycontrol rarity returns nothing
native SetSpecialEffectAnimationWithRarityByIndex takes effect whichEffect, integer animIndex, raritycontrol rarity returns nothing
native SetSpecialEffectColour takes effect whichEffect, integer colour returns nothing
native SetSpecialEffectFacing takes effect whichEffect, real facing returns nothing
native SetSpecialEffectHeight takes effect whichEffect, real height returns nothing
native SetSpecialEffectMatrixScale takes effect whichEffect, real x, real y, real z returns nothing
native SetSpecialEffectModel takes effect whichEffect, string modelName returns nothing
native SetSpecialEffectModelEx takes effect whichEffect, string modelName, integer playerColour returns nothing
native SetSpecialEffectOrientation takes effect whichEffect, real yaw, real pitch, real roll returns nothing
native SetSpecialEffectPitch takes effect whichEffect, real pitch returns nothing
native SetSpecialEffectPlayerColour takes effect whichEffect, playercolor color returns nothing
native SetSpecialEffectPosition takes effect whichEffect, real x, real y returns nothing
native SetSpecialEffectPositionLoc takes effect whichEffect, location loc returns nothing
native SetSpecialEffectPositionWithZ takes effect whichEffect, real x, real y, real z returns nothing
native SetSpecialEffectRoll takes effect whichEffect, real roll returns nothing
native SetSpecialEffectScale takes effect whichEffect, real scale returns nothing
native SetSpecialEffectTimeScale takes effect whichEffect, real timescale returns nothing
native SetSpecialEffectVertexColour takes effect whichEffect, integer red, integer green, integer blue, integer alpha returns nothing
native SetSpecialEffectVisible takes effect whichEffect, boolean visibility returns nothing
native SetSpecialEffectX takes effect whichEffect, real x returns nothing
native SetSpecialEffectY takes effect whichEffect, real y returns nothing
native SetSpecialEffectYaw takes effect whichEffect, real yaw returns nothing
native SetSpecialEffectZ takes effect whichEffect, real z returns nothing
native SetUnitAnimationFrozen takes unit whichUnit, boolean isFreeze returns nothing
native SetUnitAnimationOffsetPercent takes unit whichUnit, real percent returns nothing
native SetUnitAnimationWithRarityByIndex takes unit whichUnit, integer animIndex, raritycontrol rarity returns nothing
native SetUnitHeight takes unit whichUnit, real height returns nothing
native SetUnitMatrixScale takes unit whichUnit, real x, real y, real z returns nothing
native SetUnitModel takes unit whichUnit, string modelName returns nothing
native SetUnitModelEx takes unit whichUnit, string modelName, integer playercolourId returns nothing
native SetUnitOrientation takes unit whichUnit, real yaw, real pitch, real roll returns nothing
native SetUnitPitch takes unit whichUnit, real pitch returns nothing
native SetUnitPlayerColour takes unit whichUnit, playercolor color returns nothing
native SetUnitPositionWithZ takes unit whichUnit, real x, real y, real z returns nothing
native SetUnitRoll takes unit whichUnit, real roll returns nothing
native SetUnitYaw takes unit whichUnit, real yaw returns nothing
native SetUnitZ takes unit whichUnit, real z returns nothing
native SetWar3ImageAnimation takes war3image whichWar3Image, string animationName returns nothing
native SetWar3ImageAnimationByIndex takes war3image whichWar3Image, integer animIndex returns nothing
native SetWar3ImageAnimationFrozen takes war3image whichWar3Image, boolean isFreeze returns nothing
native SetWar3ImageAnimationOffsetPercent takes war3image whichWar3Image, real percent returns nothing
native SetWar3ImageAnimationWithRarity takes war3image whichWar3Image, string animationName, raritycontrol rarity returns nothing
native SetWar3ImageAnimationWithRarityByIndex takes war3image whichWar3Image, integer animIndex, raritycontrol rarity returns nothing
native SetWar3ImageFacing takes war3image whichWar3Image, real facing, boolean isInstant returns nothing
native SetWar3ImageHeight takes war3image whichWar3Image, real height returns nothing
native SetWar3ImageInvulnerable takes war3image whichWar3Image, boolean invulnerable returns nothing
native SetWar3ImageMatrixScale takes war3image whichWar3Image, real x, real y, real z returns nothing
native SetWar3ImageModel takes war3image whichWar3Image, string modelFile returns nothing
native SetWar3ImageModelEx takes war3image whichWar3Image, string modelFile, integer playerId returns nothing
native SetWar3ImageOrientation takes war3image whichWar3Image, real yaw, real pitch, real roll returns nothing
native SetWar3ImagePitch takes war3image whichWar3Image, real pitch returns nothing
native SetWar3ImagePlayerColour takes war3image whichWar3Image, playercolor color returns nothing
native SetWar3ImagePosition takes war3image whichWar3Image, real x, real y returns nothing
native SetWar3ImagePositionLoc takes war3image whichWar3Image, location whichLocation returns nothing
native SetWar3ImagePositionWithZ takes war3image whichWar3Image, real x, real y, real z returns nothing
native SetWar3ImageRoll takes war3image whichWar3Image, real roll returns nothing
native SetWar3ImageScale takes war3image whichWar3Image, real scale returns nothing
native SetWar3ImageTimeScale takes war3image whichWar3Image, real timeScale returns nothing
native SetWar3ImageVertexColour takes war3image whichWar3Image, integer red, integer green, integer blue, integer alpha returns nothing
native SetWar3ImageVisible takes war3image whichWar3Image, boolean visible returns nothing
native SetWar3ImageX takes war3image whichWar3Image, real x returns nothing
native SetWar3ImageY takes war3image whichWar3Image, real y returns nothing
native SetWar3ImageYaw takes war3image whichWar3Image, real yaw returns nothing
native SetWar3ImageZ takes war3image whichWar3Image, real z returns nothing
native SetWidgetAnimation takes widget whichWidget, string animationName returns nothing
native SetWidgetAnimationByIndex takes widget whichWidget, integer animIndex returns nothing
native SetWidgetAnimationFrozen takes widget whichWidget, boolean isFreeze returns nothing
native SetWidgetAnimationOffsetPercent takes widget whichWidget, real percent returns nothing
native SetWidgetAnimationWithRarity takes widget whichWidget, string animationName, raritycontrol rarity returns nothing
native SetWidgetAnimationWithRarityByIndex takes widget whichWidget, integer animIndex, raritycontrol rarity returns nothing
native SetWidgetFacing takes widget whichWidget, real facing, boolean isInstant returns nothing
native SetWidgetHeight takes widget whichWidget, real height returns nothing
native SetWidgetInvulnerable takes widget whichWidget, boolean invulnerable returns nothing
native SetWidgetMatrixScale takes widget whichWidget, real x, real y, real z returns nothing
native SetWidgetModel takes widget whichWidget, string modelFile returns nothing
native SetWidgetModelEx takes widget whichWidget, string modelFile, integer playerId returns nothing
native SetWidgetOrientation takes widget whichWidget, real yaw, real pitch, real roll returns nothing
native SetWidgetPitch takes widget whichWidget, real pitch returns nothing
native SetWidgetPlayerColour takes widget whichWidget, playercolor color returns nothing
native SetWidgetPosition takes widget whichWidget, real x, real y returns nothing
native SetWidgetPositionLoc takes widget whichWidget, location whichLocation returns nothing
native SetWidgetPositionWithZ takes widget whichWidget, real x, real y, real z returns nothing
native SetWidgetRoll takes widget whichWidget, real roll returns nothing
native SetWidgetScale takes widget whichWidget, real scale returns nothing
native SetWidgetTimeScale takes widget whichWidget, real timeScale returns nothing
native SetWidgetVertexColour takes widget whichWidget, integer red, integer green, integer blue, integer alpha returns nothing
native SetWidgetVisible takes widget whichWidget, boolean visible returns nothing
native SetWidgetX takes widget whichWidget, real x returns nothing
native SetWidgetY takes widget whichWidget, real y returns nothing
native SetWidgetYaw takes widget whichWidget, real yaw returns nothing
native SetWidgetZ takes widget whichWidget, real z returns nothing

// UjAPI's: lists of handles.
native HandleListAddHandle takes handlelist whichHandleList, handle whichHandle returns nothing
native HandleListAddList takes handlelist destHandleList, handlelist sourceHandleList returns integer
native HandleListClear takes handlelist whichHandleList returns nothing
native HandleListContainsHandle takes handlelist whichHandleList, handle whichHandle returns boolean
native HandleListContainsTypeId takes handlelist whichHandleList, integer typeId returns boolean
native HandleListCreate takes nothing returns handlelist
native HandleListDestroy takes handlelist whichHandleList returns nothing
native HandleListEnumAgentsInRange takes handlelist whichHandleList, real x, real y, real radius, boolexpr filter returns nothing
native HandleListEnumAgentsInRangeOfLoc takes handlelist whichHandleList, location whichLocation, real radius, boolexpr filter returns nothing
native HandleListEnumAgentsInRect takes handlelist whichHandleList, rect whichRect, boolexpr filter returns nothing
native HandleListEnumById takes handlelist whichHandleList, integer handleTypeId, boolexpr filter returns nothing
native HandleListEnumByIdEx takes handlelist whichHandleList, integer handleTypeId, integer typeId, boolexpr filter returns nothing
native HandleListEnumDestructablesInRange takes handlelist whichHandleList, real x, real y, real radius, boolexpr filter returns nothing
native HandleListEnumDestructablesInRangeOfLoc takes handlelist whichHandleList, location whichLocation, real radius, boolexpr filter returns nothing
native HandleListEnumDestructablesInRect takes handlelist whichHandleList, rect whichRect, boolexpr filter returns nothing
native HandleListEnumInRange takes handlelist whichHandleList, real x, real y, real radius, boolexpr filter returns nothing
native HandleListEnumInRangeEx takes handlelist whichHandleList, real x, real y, real radius, integer handleTypeId, boolexpr filter returns nothing
native HandleListEnumInRangeOfLoc takes handlelist whichHandleList, location whichLocation, real radius, boolexpr filter returns nothing
native HandleListEnumInRangeOfLocEx takes handlelist whichHandleList, location whichLocation, real radius, integer handleTypeId, boolexpr filter returns nothing
native HandleListEnumInRect takes handlelist whichHandleList, rect whichRect, boolexpr filter returns nothing
native HandleListEnumInRectEx takes handlelist whichHandleList, rect whichRect, integer handleTypeId, boolexpr filter returns nothing
native HandleListEnumItemsInRange takes handlelist whichHandleList, real x, real y, real radius, boolexpr filter returns nothing
native HandleListEnumItemsInRangeOfLoc takes handlelist whichHandleList, location whichLocation, real radius, boolexpr filter returns nothing
native HandleListEnumItemsInRect takes handlelist whichHandleList, rect whichRect, boolexpr filter returns nothing
native HandleListEnumProjectilesInRange takes handlelist whichHandleList, real x, real y, real radius, boolexpr filter returns nothing
native HandleListEnumProjectilesInRangeOfLoc takes handlelist whichHandleList, location whichLocation, real radius, boolexpr filter returns nothing
native HandleListEnumProjectilesInRect takes handlelist whichHandleList, rect whichRect, boolexpr filter returns nothing
native HandleListEnumSpecialEffectsInRange takes handlelist whichHandleList, real x, real y, real radius, boolexpr filter returns nothing
native HandleListEnumSpecialEffectsInRangeOfLoc takes handlelist whichHandleList, location whichLocation, real radius, boolexpr filter returns nothing
native HandleListEnumSpecialEffectsInRect takes handlelist whichHandleList, rect whichRect, boolexpr filter returns nothing
native HandleListEnumUnitAbilities takes handlelist whichHandleList, unit whichUnit, boolexpr filter returns nothing
native HandleListEnumUnitBuffs takes handlelist whichHandleList, unit whichUnit, boolexpr filter returns nothing
native HandleListEnumUnitsInRange takes handlelist whichHandleList, real x, real y, real radius, boolexpr filter returns nothing
native HandleListEnumUnitsInRangeOfLoc takes handlelist whichHandleList, location whichLocation, real radius, boolexpr filter returns nothing
native HandleListEnumUnitsInRect takes handlelist whichHandleList, rect whichRect, boolexpr filter returns nothing
native HandleListEnumWidgetsInRange takes handlelist whichHandleList, real x, real y, real radius, boolexpr filter returns nothing
native HandleListEnumWidgetsInRangeOfLoc takes handlelist whichHandleList, location whichLocation, real radius, boolexpr filter returns nothing
native HandleListEnumWidgetsInRect takes handlelist whichHandleList, rect whichRect, boolexpr filter returns nothing
native HandleListForEach takes handlelist whichHandleList, code c returns nothing
native HandleListForEachById takes handlelist whichHandleList, integer handleTypeId, code c returns nothing
native HandleListForEachByIdEx takes handlelist whichHandleList, integer handleTypeId, integer typeId, code c returns nothing
native HandleListGetAbilityByIndex takes handlelist whichHandleList, integer index returns ability
native HandleListGetAbilityCount takes handlelist whichHandleList returns integer
native HandleListGetAgentByIndex takes handlelist whichHandleList, integer index returns agent
native HandleListGetAgentCount takes handlelist whichHandleList returns integer
native HandleListGetBuffByIndex takes handlelist whichHandleList, integer index returns buff
native HandleListGetBuffCount takes handlelist whichHandleList returns integer
native HandleListGetCount takes handlelist whichHandleList returns integer
native HandleListGetCountEx takes handlelist whichHandleList, integer handleTypeId returns integer
native HandleListGetDestructableByIndex takes handlelist whichHandleList, integer index returns destructable
native HandleListGetDestructableCount takes handlelist whichHandleList returns integer
native HandleListGetEffectByIndex takes handlelist whichHandleList, integer index returns effect
native HandleListGetEffectCount takes handlelist whichHandleList returns integer
native HandleListGetEnumAbility takes nothing returns ability
native HandleListGetEnumAgent takes nothing returns agent
native HandleListGetEnumBuff takes nothing returns buff
native HandleListGetEnumDestructable takes nothing returns destructable
native HandleListGetEnumEffect takes nothing returns effect
native HandleListGetEnumHandle takes nothing returns handle
native HandleListGetEnumItem takes nothing returns item
native HandleListGetEnumProjectile takes nothing returns projectile
native HandleListGetEnumUnit takes nothing returns unit
native HandleListGetEnumWidget takes nothing returns widget
native HandleListGetFilterAbility takes nothing returns ability
native HandleListGetFilterAgent takes nothing returns agent
native HandleListGetFilterBuff takes nothing returns buff
native HandleListGetFilterDestructable takes nothing returns destructable
native HandleListGetFilterEffect takes nothing returns effect
native HandleListGetFilterHandle takes nothing returns handle
native HandleListGetFilterItem takes nothing returns item
native HandleListGetFilterProjectile takes nothing returns projectile
native HandleListGetFilterUnit takes nothing returns unit
native HandleListGetFilterWidget takes nothing returns widget
native HandleListGetHandleById takes handlelist whichHandleList, integer typeId, integer index returns handle
native HandleListGetHandleByIndex takes handlelist whichHandleList, integer index returns handle
native HandleListGetHandleByIndexEx takes handlelist whichHandleList, integer handleTypeId, integer index returns handle
native HandleListGetItemByIndex takes handlelist whichHandleList, integer index returns item
native HandleListGetItemCount takes handlelist whichHandleList returns integer
native HandleListGetProjectileByIndex takes handlelist whichHandleList, integer index returns projectile
native HandleListGetProjectileCount takes handlelist whichHandleList returns integer
native HandleListGetUnitByIndex takes handlelist whichHandleList, integer index returns unit
native HandleListGetUnitCount takes handlelist whichHandleList returns integer
native HandleListGetWidgetByIndex takes handlelist whichHandleList, integer index returns widget
native HandleListGetWidgetCount takes handlelist whichHandleList returns integer
native HandleListRemoveEmpty takes handlelist whichHandleList returns integer
native HandleListRemoveHandle takes handlelist whichHandleList, handle whichHandle returns nothing
native HandleListRemoveList takes handlelist destHandleList, handlelist sourceHandleList returns integer
native LoadHandleList takes hashtable whichHashtable, integer parentKey, integer childKey returns handlelist
native SaveHandleList takes hashtable whichHashtable, integer parentKey, integer childKey, handlelist whichHandleList returns boolean

// UjAPI's: small ones, of handles, groups, units, items, timers.
constant native GetTriggerItem takes nothing returns item
native GetHandleBaseTypeId takes handle whichHandle returns integer
native GetHandleBaseTypeName takes handle whichHandle returns string
native GetItemLife takes item whichItem returns real
native GetItemMaxLife takes item whichItem returns real
native GetUnitCurrentLife takes unit whichUnit returns real
native GetUnitCurrentMana takes unit whichUnit returns real
native GetUnitMaxLife takes unit whichUnit returns real
native GetUnitMaxMana takes unit whichUnit returns real
native GetUnitSelected takes player whichPlayer returns unit
native GroupAddGroupEx takes group destGroup, group sourceGroup returns integer
native GroupContainsUnit takes group whichGroup, unit whichUnit returns boolean
native GroupForEachUnit takes group whichGroup returns unit
native GroupGetCount takes group whichGroup returns integer
native GroupGetUnitByIndex takes group whichGroup, integer index returns unit
native GroupRemoveGroupEx takes group destGroup, group sourceGroup returns integer
native IsHandleDestroyed takes handle whichHandle returns boolean
native IsUnitAlive takes unit whichUnit returns boolean
native IsUnitDead takes unit whichUnit returns boolean
native IsUnitFlyHeightEnabled takes unit whichUnit returns boolean
native IsUnitHero takes unit whichUnit returns boolean
native RemoveSound takes sound whichSound returns nothing
native SetItemLife takes item whichItem, real life returns nothing
native SetItemMaxLife takes item whichItem, real maxLife returns nothing
native SetUnitCurrentLife takes unit whichUnit, real life returns nothing
native SetUnitCurrentMana takes unit whichUnit, real mana returns nothing
native SetUnitFacingInstant takes unit whichUnit, real facing returns nothing
native SetUnitFlyHeightEnabled takes unit whichUnit, boolean enable returns nothing
native SetUnitMaxLife takes unit whichUnit, real maxLife returns nothing
native SetUnitMaxMana takes unit whichUnit, real maxMana returns nothing
native TimerIsPaused takes timer whichTimer returns boolean
native TimerIsPeriodic takes timer whichTimer returns boolean
native TimerRestart takes timer whichTimer returns nothing
native TimerSetPeriodic takes timer whichTimer, boolean isPeriodic returns nothing
native TimerSetRemaining takes timer whichTimer, real remaining returns nothing
native TimerSetTimeout takes timer whichTimer, real timeout returns nothing

// Reforged's by UjAPI's names.
constant native DecPlayerTechResearched takes player whichPlayer, integer techid, integer levels returns nothing
constant native GetAbsorbingItem takes nothing returns item
constant native GetStackingItemSource takes nothing returns item
constant native GetStackingItemTarget takes nothing returns item
constant native GetStackingItemTargetPreviousCharges takes nothing returns integer
// UjAPI's: abilities.
native GetUnitAbilityEx takes unit whichUnit, integer abilityTypeId, integer id returns ability
native CountUnitAbilities takes unit whichUnit, boolean alsoCountBuffs returns integer
native CountUnitAbilitiesWithTypeId takes unit whichUnit, boolean alsoCountBuffs, integer abilityTypeId returns integer
native UnitAddAbilityEx takes unit whichUnit, integer abilityTypeId, boolean checkForDuplicates returns ability
native UnitRemoveAbilityEx takes unit whichUnit, integer abilityTypeId, boolean removeDuplicates returns boolean
native IsUnitAbilityVisible takes unit whichUnit, integer abilityTypeId returns boolean
native ShowUnitAbility takes unit whichUnit, integer abilityTypeId, boolean show returns nothing
native ShowUnitAbilityEx takes unit whichUnit, integer abilityTypeId, boolean show, boolean checkDuplicates returns nothing
native DisableUnitAbility takes unit whichUnit, integer abilityTypeId, boolean hide, boolean disable returns nothing
native DisableUnitAbilityEx takes unit whichUnit, integer abilityTypeId, boolean hide, boolean disable, boolean checkDuplicates returns nothing
native EnableUnitAbility takes unit whichUnit, integer abilityTypeId, boolean show, boolean enable returns nothing
native EnableUnitAbilityEx takes unit whichUnit, integer abilityTypeId, boolean show, boolean enable, boolean checkDuplicates returns nothing
native HandleToAbility takes handle whichHandle returns ability
native GetTriggerAbility takes nothing returns ability
native GetAbilityTypeId takes ability whichAbility returns integer
native GetAbilityBaseTypeId takes ability whichAbility returns integer
native GetAbilityOwner takes ability whichAbility returns unit
native GetAbilityLevel takes ability whichAbility returns integer
native SetAbilityLevel takes ability whichAbility, integer level returns integer
native GetAbilityCooldown takes ability whichAbility returns real
native SetAbilityCooldown takes ability whichAbility, real cooldown returns nothing
native GetAbilityRemainingCooldown takes ability whichAbility returns real
native SetAbilityRemainingCooldown takes ability whichAbility, real cooldown returns nothing
native StartAbilityCooldown takes ability whichAbility, real cooldown returns nothing
native IsAbilityOnCooldown takes ability whichAbility returns boolean
native IsAbilityEnabled takes ability whichAbility returns boolean
native SetAbilityEnabled takes ability whichAbility, boolean enable returns nothing
native IsAbilityVisible takes ability whichAbility returns boolean
native ShowAbility takes ability whichAbility, boolean show returns nothing
native DisableAbility takes ability whichAbility, boolean hide, boolean disable returns nothing
native EnableAbility takes ability whichAbility, boolean show, boolean enable returns nothing
native RemoveAbility takes ability whichAbility returns nothing
native GetItemAbilityById takes item whichItem, integer abilityTypeId returns ability
native GetItemAbilityByIdEx takes item whichItem, integer abilityTypeId, integer index returns ability
native ItemAddAbilityById takes item whichItem, integer abilityTypeId returns ability
native ItemAddAbilityByIdEx takes item whichItem, integer abilityTypeId, boolean checkDuplicates returns ability
native ItemRemoveAbilityById takes item whichItem, integer abilityTypeId returns boolean
native ItemRemoveAbilityByIdEx takes item whichItem, integer abilityTypeId, boolean checkDuplicates returns boolean

// UjAPI's: the fields of an ability, of a type.
native AddAbilityIntegerLevelArrayField takes ability whichAbility, abilityintegerlevelarrayfield whichField, integer level, integer value returns boolean
native AddAbilityStringLevelArrayField takes ability whichAbility, abilitystringlevelarrayfield whichField, integer level, string value returns boolean
native CreateFrame takes string templateName, framehandle whichParent, integer priority, integer createContext returns framehandle
native CreateFrameByType takes string frameType, string contextName, framehandle whichParent, string templateName, integer createContext returns framehandle
native CreateSimpleFrame takes string templateName, framehandle whichParent, integer createContext returns framehandle
native DestroyFrame takes framehandle whichFrame returns nothing
native DisplayChatMessage takes player whichPlayer, integer recipient, string message returns nothing
native EnableTargetIndicator takes boolean enable returns nothing
native ForceHasPlayer takes force whichForce, player whichPlayer returns boolean
native GetAbilityBooleanField takes ability whichAbility, abilitybooleanfield whichField returns boolean
native GetAbilityBooleanLevelArrayField takes ability whichAbility, abilitybooleanlevelarrayfield whichField, integer level, integer index returns boolean
native GetAbilityBooleanLevelField takes ability whichAbility, abilitybooleanlevelfield whichField, integer level returns boolean
native GetAbilityIntegerField takes ability whichAbility, abilityintegerfield whichField returns integer
native GetAbilityIntegerLevelArrayField takes ability whichAbility, abilityintegerlevelarrayfield whichField, integer level, integer index returns integer
native GetAbilityIntegerLevelField takes ability whichAbility, abilityintegerlevelfield whichField, integer level returns integer
native GetAbilityRealField takes ability whichAbility, abilityrealfield whichField returns real
native GetAbilityRealLevelArrayField takes ability whichAbility, abilityreallevelarrayfield whichField, integer level, integer index returns real
native GetAbilityRealLevelField takes ability whichAbility, abilityreallevelfield whichField, integer level returns real
native GetAbilityStringField takes ability whichAbility, abilitystringfield whichField returns string
native GetAbilityStringLevelArrayField takes ability whichAbility, abilitystringlevelarrayfield whichField, integer level, integer index returns string
native GetAbilityStringLevelField takes ability whichAbility, abilitystringlevelfield whichField, integer level returns string
native GetEventAttackType takes nothing returns attacktype
native GetEventDamageTarget takes nothing returns unit
native GetEventDamageType takes nothing returns damagetype
native GetEventIsAttack takes nothing returns boolean
native GetEventWeaponType takes nothing returns weapontype
native GetFrameByName takes string frameName, integer createContext returns framehandle
native GetItemAbilityByIndex takes item whichItem, integer index returns ability
native GetItemBooleanField takes item whichItem, itembooleanfield whichField returns boolean
native GetItemIntegerField takes item whichItem, itemintegerfield whichField returns integer
native GetItemRealField takes item whichItem, itemrealfield whichField returns real
native GetItemStringField takes item whichItem, itemstringfield whichField returns string
native GetLocale takes nothing returns string
native GetOriginFrame takes originframetype whichType, integer index returns framehandle
native GetTriggerFrame takes nothing returns framehandle
native GetTriggerFrameEvent takes nothing returns frameeventtype
native GetTriggerPlayerIsKeyDown takes nothing returns boolean
native GetTriggerPlayerKey takes nothing returns oskeytype
native GetTriggerPlayerMetaKey takes nothing returns integer
native GetTriggerPlayerMouseButton takes nothing returns mousebuttontype
native GetTriggerSyncData takes nothing returns string
native GetTriggerSyncPrefix takes nothing returns string
native GetUnitAbility takes unit whichUnit, integer abilityTypeId returns ability
native GetUnitAbilityByIndex takes unit whichUnit, integer index returns ability
native GetUnitBooleanField takes unit whichUnit, unitbooleanfield whichField returns boolean
native GetUnitIntegerField takes unit whichUnit, unitintegerfield whichField returns integer
native GetUnitOrderCount takes unit whichUnit returns integer
native GetUnitRealField takes unit whichUnit, unitrealfield whichField returns real
native GetUnitStringField takes unit whichUnit, unitstringfield whichField returns string
native GetUnitWeaponBooleanField takes unit whichUnit, unitweaponbooleanfield whichField, integer index returns boolean
native GetUnitWeaponIntegerField takes unit whichUnit, unitweaponintegerfield whichField, integer index returns integer
native GetUnitWeaponRealField takes unit whichUnit, unitweaponrealfield whichField, integer index returns real
native GetUnitWeaponStringField takes unit whichUnit, unitweaponstringfield whichField, integer index returns string
native HideOriginFrames takes boolean flag returns nothing
native IsKeyPressed takes oskeytype whichKey returns boolean
native IsSelectionCircleEnabled takes nothing returns boolean
native IsSelectionEnabled takes nothing returns boolean
native IsTargetIndicatorEnabled takes nothing returns boolean
native IsUnitSelectable takes unit whichUnit returns boolean
native LoadTOCFile takes string TOCFile returns boolean
native PauseUnitEx takes unit whichUnit, boolean pause returns nothing
native QueueBuildOrderById takes unit whichPeon, integer unitTypeId, real x, real y returns boolean
native QueueImmediateOrderById takes unit whichUnit, integer orderId returns boolean
native QueueInstantPointOrderById takes unit whichUnit, integer orderId, real x, real y, widget instantTargetWidget returns boolean
native QueueInstantTargetOrderById takes unit whichUnit, integer orderId, widget targetWidget, widget instantTargetWidget returns boolean
native QueueNeutralImmediateOrderById takes player whichPlayer, unit neutralStructure, integer unitTypeId returns boolean
native QueueNeutralPointOrderById takes player whichPlayer, unit neutralStructure, integer unitTypeId, real x, real y returns boolean
native QueueNeutralTargetOrderById takes player whichPlayer, unit neutralStructure, integer unitTypeId, widget target returns boolean
native QueuePointOrderById takes unit whichUnit, integer orderId, real x, real y returns boolean
native QueueTargetOrderById takes unit whichUnit, integer orderId, widget targetWidget returns boolean
native RemoveAbilityIntegerLevelArrayField takes ability whichAbility, abilityintegerlevelarrayfield whichField, integer level, integer value returns boolean
native RemoveAbilityStringLevelArrayField takes ability whichAbility, abilitystringlevelarrayfield whichField, integer level, string value returns boolean
native SendSyncData takes string prefix, string data returns boolean
native SetAbilityBooleanField takes ability whichAbility, abilitybooleanfield whichField, boolean value returns boolean
native SetAbilityBooleanLevelArrayField takes ability whichAbility, abilitybooleanlevelarrayfield whichField, integer level, integer index, boolean value returns boolean
native SetAbilityBooleanLevelField takes ability whichAbility, abilitybooleanlevelfield whichField, integer level, boolean value returns boolean
native SetAbilityIntegerField takes ability whichAbility, abilityintegerfield whichField, integer value returns boolean
native SetAbilityIntegerLevelArrayField takes ability whichAbility, abilityintegerlevelarrayfield whichField, integer level, integer index, integer value returns boolean
native SetAbilityIntegerLevelField takes ability whichAbility, abilityintegerlevelfield whichField, integer level, integer value returns boolean
native SetAbilityRealField takes ability whichAbility, abilityrealfield whichField, real value returns boolean
native SetAbilityRealLevelArrayField takes ability whichAbility, abilityreallevelarrayfield whichField, integer level, integer index, real value returns boolean
native SetAbilityRealLevelField takes ability whichAbility, abilityreallevelfield whichField, integer level, real value returns boolean
native SetAbilityStringField takes ability whichAbility, abilitystringfield whichField, string value returns boolean
native SetAbilityStringLevelArrayField takes ability whichAbility, abilitystringlevelarrayfield whichField, integer level, integer index, string value returns boolean
native SetAbilityStringLevelField takes ability whichAbility, abilitystringlevelfield whichField, integer level, string value returns boolean
native SetEventAttackType takes attacktype attackType returns boolean
native SetEventDamage takes real damage returns nothing
native SetEventDamageType takes damagetype whichDamageType returns boolean
native SetEventWeaponType takes weapontype weaponType returns boolean
native SetItemBooleanField takes item whichItem, itembooleanfield whichField, boolean value returns boolean
native SetItemIntegerField takes item whichItem, itemintegerfield whichField, integer value returns boolean
native SetItemRealField takes item whichItem, itemrealfield whichField, real value returns boolean
native SetItemStringField takes item whichItem, itemstringfield whichField, string value returns boolean
native SetUnitBooleanField takes unit whichUnit, unitbooleanfield whichField, boolean value returns boolean
native SetUnitIntegerField takes unit whichUnit, unitintegerfield whichField, integer value returns boolean
native SetUnitRealField takes unit whichUnit, unitrealfield whichField, real value returns boolean
native SetUnitStringField takes unit whichUnit, unitstringfield whichField, string value returns boolean
native SetUnitWeaponBooleanField takes unit whichUnit, unitweaponbooleanfield whichField, integer index, boolean value returns boolean
native SetUnitWeaponIntegerField takes unit whichUnit, unitweaponintegerfield whichField, integer index, integer value returns boolean
native SetUnitWeaponRealField takes unit whichUnit, unitweaponrealfield whichField, integer index, real value returns boolean
native SetUnitWeaponStringField takes unit whichUnit, unitweaponstringfield whichField, integer index, string value returns boolean
native TriggerRegisterFrameEvent takes trigger whichTrigger, framehandle whichFrame, frameeventtype eventId returns event
native TriggerRegisterPlayerKeyEvent takes trigger whichTrigger, player whichPlayer, oskeytype whichKey, integer whichMetaKey, boolean isKeyDown returns event
native TriggerRegisterPlayerSyncEvent takes trigger whichTrigger, player whichPlayer, string prefix, boolean fromServer returns event
native UnitCancelTimedLife takes unit whichUnit returns nothing
native UnitClearOrders takes unit whichUnit, boolean onlyQueued returns nothing
native UnitForceStopOrder takes unit whichUnit, boolean clearQueue returns nothing
native GetAbilityBaseBooleanFieldById takes integer abilityTypeId, abilitybooleanfield whichField returns boolean
native GetAbilityBaseIntegerFieldById takes integer abilityTypeId, abilityintegerfield whichField returns integer
native GetAbilityBaseRealFieldById takes integer abilityTypeId, abilityrealfield whichField returns real
native GetAbilityBaseStringFieldById takes integer abilityTypeId, abilitystringfield whichField returns string
native GetAbilityBaseBooleanLevelFieldById takes integer abilityTypeId, abilitybooleanlevelfield whichField, integer level returns boolean
native GetAbilityBaseIntegerLevelFieldById takes integer abilityTypeId, abilityintegerlevelfield whichField, integer level returns integer
native GetAbilityBaseRealLevelFieldById takes integer abilityTypeId, abilityreallevelfield whichField, integer level returns real
native GetAbilityBaseStringLevelFieldById takes integer abilityTypeId, abilitystringlevelfield whichField, integer level returns string
native GetAbilityBaseBooleanLevelArrayFieldById takes integer abilityTypeId, abilitybooleanlevelarrayfield whichField, integer level, integer index returns boolean
native GetAbilityBaseIntegerLevelArrayFieldById takes integer abilityTypeId, abilityintegerlevelarrayfield whichField, integer level, integer index returns integer
native GetAbilityBaseRealLevelArrayFieldById takes integer abilityTypeId, abilityreallevelarrayfield whichField, integer level, integer index returns real
native GetAbilityBaseStringLevelArrayFieldById takes integer abilityTypeId, abilitystringlevelarrayfield whichField, integer level, integer index returns string
native SetAbilityBaseBooleanFieldById takes integer abilityTypeId, abilitybooleanfield whichField, boolean value returns boolean
native SetAbilityBaseIntegerFieldById takes integer abilityTypeId, abilityintegerfield whichField, integer value returns boolean
native SetAbilityBaseRealFieldById takes integer abilityTypeId, abilityrealfield whichField, real value returns boolean
native SetAbilityBaseStringFieldById takes integer abilityTypeId, abilitystringfield whichField, string value returns boolean
native SetAbilityBaseBooleanLevelFieldById takes integer abilityTypeId, abilitybooleanlevelfield whichField, integer level, boolean value returns boolean
native SetAbilityBaseIntegerLevelFieldById takes integer abilityTypeId, abilityintegerlevelfield whichField, integer level, integer value returns boolean
native SetAbilityBaseRealLevelFieldById takes integer abilityTypeId, abilityreallevelfield whichField, integer level, real value returns boolean
native SetAbilityBaseStringLevelFieldById takes integer abilityTypeId, abilitystringlevelfield whichField, integer level, string value returns boolean
native SetAbilityBaseBooleanLevelArrayFieldById takes integer abilityTypeId, abilitybooleanlevelarrayfield whichField, integer level, integer index, boolean value returns boolean
native SetAbilityBaseIntegerLevelArrayFieldById takes integer abilityTypeId, abilityintegerlevelarrayfield whichField, integer level, integer index, integer value returns boolean
native SetAbilityBaseRealLevelArrayFieldById takes integer abilityTypeId, abilityreallevelarrayfield whichField, integer level, integer index, real value returns boolean
native SetAbilityBaseStringLevelArrayFieldById takes integer abilityTypeId, abilitystringlevelarrayfield whichField, integer level, integer index, string value returns boolean
native AddAbilityBaseIntegerLevelArrayFieldById takes integer abilityTypeId, abilityintegerlevelarrayfield whichField, integer level, integer value returns boolean
native AddAbilityBaseStringLevelArrayFieldById takes integer abilityTypeId, abilitystringlevelarrayfield whichField, integer level, string value returns boolean
native RemoveAbilityBaseIntegerLevelArrayFieldById takes integer abilityTypeId, abilityintegerlevelarrayfield whichField, integer level, integer value returns boolean
native RemoveAbilityBaseStringLevelArrayFieldById takes integer abilityTypeId, abilitystringlevelarrayfield whichField, integer level, string value returns boolean
native ResetAbilityFieldData takes ability whichAbility returns boolean
native GetAbilityCastTime takes ability whichAbility returns real
native SetAbilityCastTime takes ability whichAbility, real castTime returns nothing

// UjAPI's: buffs.
constant native ConvertAbilityType takes integer i returns abilitytype
native HandleToBuff takes handle whichHandle returns buff
native SaveBuffHandle takes hashtable whichHashtable, integer parentKey, integer childKey, buff whichBuff returns boolean
native LoadBuffHandle takes hashtable whichHashtable, integer parentKey, integer childKey returns buff
native UnitAddBuffById takes unit whichUnit, integer buffTypeId returns buff
native UnitAddBuffByIdEx takes unit whichUnit, integer buffTypeId, boolean checkForDuplicates returns buff
native GetUnitBuff takes unit whichUnit, integer buffTypeId returns buff
native GetUnitBuffEx takes unit whichUnit, integer buffTypeId, integer id returns buff
native GetUnitBuffByIndex takes unit whichUnit, integer index returns buff
native GetUnitBuffLevel takes unit whichUnit, integer buffTypeId returns integer
native CountUnitBuffs takes unit whichUnit returns integer
native CountUnitBuffsWithTypeId takes unit whichUnit, integer buffTypeId returns integer
native RemoveBuff takes buff whichBuff returns nothing
native GetBuffTypeId takes buff whichBuff returns integer
native GetBuffBaseTypeId takes buff whichBuff returns integer
native GetBuffOwner takes buff whichbuff returns unit
native IsBuffType takes buff whichBuff, abilitytype whichAbilityType returns boolean
native GetBuffLevel takes buff whichBuff returns integer
native SetBuffLevel takes buff whichBuff, integer level returns nothing
native IsBuffDrawEnabled takes buff whichBuff returns boolean
native SetBuffDrawEnabled takes buff whichBuff, boolean isSet returns nothing
native GetBuffRemainingDuration takes buff whichBuff returns real
native SetBuffRemainingDuration takes buff whichBuff, real duration returns nothing
native RefreshBuff takes buff whichBuff returns nothing
native IsBuffPaused takes buff whichBuff returns boolean
native PauseBuff takes buff whichBuff, boolean pause returns nothing
native GetBuffRealField takes buff whichBuff, abilityrealfield whichField returns real
native SetBuffRealField takes buff whichBuff, abilityrealfield whichField, real value returns boolean
native GetBuffIntegerField takes buff whichBuff, abilityintegerfield whichField returns integer
native SetBuffIntegerField takes buff whichBuff, abilityintegerfield whichField, integer value returns boolean
native GetBuffBooleanField takes buff whichBuff, abilitybooleanfield whichField returns boolean
native SetBuffBooleanField takes buff whichBuff, abilitybooleanfield whichField, boolean value returns boolean
native GetBuffStringField takes buff whichBuff, abilitystringfield whichField returns string
native ResetBuffFieldData takes buff whichBuff returns boolean
native GetBuffBaseRealFieldById takes integer buffTypeId, abilityrealfield whichField returns real
native SetBuffBaseRealFieldById takes integer buffTypeId, abilityrealfield whichField, real value returns boolean
native GetBuffBaseIntegerFieldById takes integer buffTypeId, abilityintegerfield whichField returns integer
native SetBuffBaseIntegerFieldById takes integer buffTypeId, abilityintegerfield whichField, integer value returns boolean
native GetBuffBaseBooleanFieldById takes integer buffTypeId, abilitybooleanfield whichField returns boolean
native SetBuffBaseBooleanFieldById takes integer buffTypeId, abilitybooleanfield whichField, boolean value returns boolean
native GetBuffBaseStringFieldById takes integer buffTypeId, abilitystringfield whichField returns string
native SetBuffBaseStringFieldById takes integer buffTypeId, abilitystringfield whichField, string value returns boolean
native SetBuffStringField takes buff whichBuff, abilitystringfield whichField, string value returns boolean
native CopyBuff takes buff whichBuff returns buff
native CopyBuffStats takes buff toBuff, buff fromBuff returns nothing
native SetBuffOwner takes buff whichBuff, unit whichUnit returns nothing
native GetBuffOwningAbility takes buff whichbuff returns ability
native SetBuffOwningAbility takes buff whichBuff, ability whichAbility returns nothing
native IsBuffDispellable takes buff whichBuff returns boolean
native SetBuffDispellable takes buff whichBuff, boolean isSet returns nothing
native IsBuffBarRenderDuplicates takes nothing returns boolean
native SetBuffBarRenderDuplicates takes boolean allow returns nothing
native GetTriggerBuff takes nothing returns buff
native GetTriggerBuffTarget takes nothing returns unit
native GetSpellTargetBuff takes nothing returns buff
native GetSpellTargetAbility takes nothing returns ability

// UjAPI's: lightnings, effects round a place.

native GetLightningSourceX takes lightning whichBolt returns real
native SetLightningSourceX takes lightning whichBolt, real value returns nothing
native GetLightningSourceY takes lightning whichBolt returns real
native SetLightningSourceY takes lightning whichBolt, real value returns nothing
native GetLightningSourceZ takes lightning whichBolt returns real
native SetLightningSourceZ takes lightning whichBolt, real value returns nothing
native GetLightningSourcePositionLoc takes lightning whichBolt returns location
native SetLightningSourcePositionLoc takes lightning whichBolt, location whichLocation returns nothing
native GetLightningTargetX takes lightning whichBolt returns real
native SetLightningTargetX takes lightning whichBolt, real value returns nothing
native GetLightningTargetY takes lightning whichBolt returns real
native SetLightningTargetY takes lightning whichBolt, real value returns nothing
native GetLightningTargetZ takes lightning whichBolt returns real
native SetLightningTargetZ takes lightning whichBolt, real value returns nothing
native GetLightningTargetPositionLoc takes lightning whichBolt returns location
native SetLightningTargetPositionLoc takes lightning whichBolt, location whichLocation returns nothing
native GetLightningScreenX takes lightning whichBolt returns real
native GetLightningScreenY takes lightning whichBolt returns real
native GetLightningColour takes lightning whichBolt returns integer
native GetLightningColourA takes lightning whichBolt returns integer
native GetLightningColourR takes lightning whichBolt returns integer
native GetLightningColourG takes lightning whichBolt returns integer
native GetLightningColourB takes lightning whichBolt returns integer
native SetLightningColour takes lightning whichBolt, integer red, integer green, integer blue, integer alpha returns boolean
native GetLightningLength takes lightning whichBolt returns real
native SetLightningLength takes lightning whichBolt, real value returns nothing
native GetLightningWidth takes lightning whichBolt returns real
native SetLightningWidth takes lightning whichBolt, real value returns nothing
native GetLightningNoiseScaling takes lightning whichBolt returns real
native SetLightningNoiseScaling takes lightning whichBolt, real value returns nothing
native GetLightningTextureCoordinates takes lightning whichBolt returns real
native SetLightningTextureCoordinates takes lightning whichBolt, real value returns nothing
native GetLightningDuration takes lightning whichBolt returns real
native SetLightningDuration takes lightning whichBolt, real value returns nothing
native GetLightningTexture takes lightning whichBolt returns string
native SetLightningTexture takes lightning whichBolt, string textureName returns nothing
// UjAPI's: text tags.
constant native GetTextTagLimit takes nothing returns integer
native GetBaseTextTagFont takes nothing returns string
native SetBaseTextTagFont takes string fontName, real size, integer flags returns nothing
native IsTextTagVisible takes texttag whichTextTag returns boolean
native IsTextTagSuspended takes texttag whichTextTag returns boolean
native IsTextTagPermanent takes texttag whichTextTag returns real
native GetTextTagX takes texttag whichTextTag returns real
native SetTextTagX takes texttag whichTextTag, real x returns nothing
native GetTextTagY takes texttag whichTextTag returns real
native SetTextTagY takes texttag whichTextTag, real y returns nothing
native GetTextTagZ takes texttag whichTextTag returns real
native SetTextTagZ takes texttag whichTextTag, real z returns nothing
native GetTextTagScreenX takes texttag whichTextTag returns real
native GetTextTagScreenY takes texttag whichTextTag returns real
native GetTextTagHeight takes texttag whichTextTag returns real
native SetTextTagHeight takes texttag whichTextTag, real height returns nothing
native GetTextTagPositionLoc takes texttag whichTextTag returns location
native SetTextTagPositionLoc takes texttag whichTextTag, location whichLocation returns nothing
native GetTextTagColour takes texttag whichTextTag returns integer
native GetTextTagAlpha takes texttag whichTextTag returns integer
native SetTextTagAlpha takes texttag whichTextTag, integer alpha returns nothing
native GetTextTagVelocityX takes texttag whichTextTag returns real
native SetTextTagVelocityX takes texttag whichTextTag, real velX returns nothing
native GetTextTagVelocityY takes texttag whichTextTag returns real
native SetTextTagVelocityY takes texttag whichTextTag, real velY returns nothing
native GetTextTagVelocityZ takes texttag whichTextTag returns real
native SetTextTagVelocityZ takes texttag whichTextTag, real velZ returns nothing
native GetTextTagAge takes texttag whichTextTag returns real
native GetTextTagLifespan takes texttag whichTextTag returns real
native GetTextTagFadepoint takes texttag whichTextTag returns real
native GetTextTagShadowColour takes texttag whichTextTag returns integer
native SetTextTagShadowColour takes texttag whichTextTag, integer colour returns nothing
native GetTextTagShadowAlpha takes texttag whichTextTag returns integer
native SetTextTagShadowAlpha takes texttag whichTextTag, integer alpha returns nothing
native GetTextTagText takes texttag whichTextTag returns string
native GetTextTagFont takes texttag whichTextTag returns string
native SetTextTagFont takes texttag whichTextTag, string fontName, real size, integer flags returns nothing
// UjAPI's: items, one put over another, their types' fields.
constant native ConvertItemDisableFlag takes integer i returns itemdisableflag
native DestroyQuestItem takes questitem whichQuestItem returns nothing
native GetAbilityOwningItem takes ability whichAbility returns item
native SetAbilityOwningItem takes ability whichAbility, item whichItem returns nothing
native GetBaseItemIntegerFieldById takes integer itemTypeId, itemintegerfield whichField returns integer
native SetBaseItemIntegerFieldById takes integer itemTypeId, itemintegerfield whichField, integer value returns boolean
native GetBaseItemBooleanFieldById takes integer itemTypeId, itembooleanfield whichField returns boolean
native SetBaseItemBooleanFieldById takes integer itemTypeId, itembooleanfield whichField, boolean value returns boolean
native GetBaseItemRealFieldById takes integer itemTypeId, itemrealfield whichField returns real
native SetBaseItemRealFieldById takes integer itemTypeId, itemrealfield whichField, real value returns boolean
native GetBaseItemStringFieldById takes integer itemTypeId, itemstringfield whichField returns string
native SetBaseItemStringFieldById takes integer itemTypeId, itemstringfield whichField, string value returns boolean
native GetItemOwner takes item whichItem returns unit
native IsItemDroppable takes item whichItem returns boolean
native GetItemMaxCharges takes item whichItem returns integer
native SetItemMaxCharges takes item whichItem, integer charges returns nothing
native ItemAddAbility takes item whichItem, ability whichAbility returns boolean
native ItemRemoveAbility takes item whichItem, ability whichAbility returns boolean
native IsItemDisabled takes item whichItem returns boolean
native GetItemDisableFlags takes item whichItem returns integer
native DisableItem takes item whichItem, boolean hideUI, boolean disable, integer extraFlags returns nothing
native EnableItem takes item whichItem, boolean showUI, boolean enable, integer extraFlags returns nothing
native GetItemCooldown takes item whichItem returns real
native SetItemCooldown takes item whichItem, real cooldown returns nothing
native StartItemCooldown takes item whichItem, real cooldown returns nothing
native GetItemRemainingCooldown takes item whichItem returns real
native SetItemRemainingCooldown takes item whichItem, real cooldown returns nothing
native EnumItemsInRange takes real x, real y, real radius, boolexpr filter, code handlerFunc returns nothing
constant native GetTriggerItemTargetItem takes nothing returns item
constant native GetTriggerItemSourceSlot takes nothing returns integer
constant native GetTriggerItemTargetSlot takes nothing returns integer
constant native GetAbsorbedItem takes nothing returns item
constant native GetAbsorbedItemWasAbsorbed takes nothing returns boolean
constant native GetStackingItemSourcePreviousCharges takes nothing returns integer
constant native GetStackingItemTargetAddedCharges takes nothing returns integer
native SetTriggerItemAllowMoveSlot takes boolean isMove returns nothing
native SetTriggerItemAllowStack takes boolean isStack returns nothing
native GetFilterSpecialEffect takes nothing returns effect
native GetEnumSpecialEffect takes nothing returns effect
native EnumSpecialEffectsInRange takes real x, real y, real radius, boolexpr filter, code handlerFunc returns nothing

// UjAPI's: illusions.
native CreateIllusion takes player whichPlayer, integer unitTypeId, real x, real y, real facing returns unit
native CreateIllusionAtLoc takes player whichPlayer, integer unitTypeId, location whichLocation, real facing returns unit
native CreateIllusionFromUnit takes unit whichUnit returns unit
native CreateIllusionFromUnitEx takes unit whichUnit, boolean copyPassives returns unit
native GetIllusionDamageDealt takes unit whichUnit returns real
native SetIllusionDamageDealt takes unit whichUnit, real multiplier returns nothing
native GetIllusionDamageReceived takes unit whichUnit returns real
native SetIllusionDamageReceived takes unit whichUnit, real multiplier returns nothing
// UjAPI's: projectiles (angles in degrees, colours ARGB).
native CreateProjectile takes integer projectileTypeId, real x, real y, real z, real facing returns projectile
native CopyProjectile takes projectile whichProjectile returns projectile
native CopyProjectileStats takes projectile toProjectile, projectile fromProjectile returns nothing
native SetProjectileUnitData takes projectile whichProjectile, unit owner, integer attackIndex returns nothing
native KillProjectile takes projectile whichProjectile returns nothing
native RemoveProjectile takes projectile whichProjectile returns nothing
native LaunchProjectile takes projectile whichProjectile returns nothing
native LaunchProjectileTarget takes projectile whichProjectile, widget whichWidget returns nothing
native LaunchProjectileAt takes projectile whichProjectile, real x, real y, real z returns nothing
native GetProjectileTypeId takes projectile whichProjectile returns integer
native IsProjectileType takes projectile whichProjectile, projectiletype whichType returns boolean
native IsProjectileAlive takes projectile whichProjectile returns boolean
native IsProjectileVisible takes projectile whichProjectile returns boolean
native SetProjectileVisible takes projectile whichProjectile, boolean visibility returns nothing
native GetProjectileX takes projectile whichProjectile returns real
native SetProjectileX takes projectile whichProjectile, real x returns nothing
native GetProjectileY takes projectile whichProjectile returns real
native SetProjectileY takes projectile whichProjectile, real y returns nothing
native GetProjectileZ takes projectile whichProjectile returns real
native SetProjectileZ takes projectile whichProjectile, real z returns nothing
native GetProjectileHeight takes projectile whichProjectile returns real
native SetProjectileHeight takes projectile whichProjectile, real height returns nothing
native GetProjectilePositionLoc takes projectile whichProjectile returns location
native SetProjectilePosition takes projectile whichProjectile, real x, real y returns nothing
native SetProjectilePositionWithZ takes projectile whichProjectile, real x, real y, real z returns nothing
native SetProjectilePositionLoc takes projectile whichProjectile, location loc returns nothing
native GetProjectileScale takes projectile whichProjectile returns real
native SetProjectileScale takes projectile whichProjectile, real scale returns nothing
native GetProjectileTimeScale takes projectile whichProjectile returns real
native SetProjectileTimeScale takes projectile whichProjectile, real timescale returns nothing
native GetProjectilePlayerColour takes projectile whichProjectile returns playercolor
native SetProjectilePlayerColour takes projectile whichProjectile, playercolor color returns nothing
native GetProjectileColour takes projectile whichProjectile returns integer
native SetProjectileColour takes projectile whichProjectile, integer colour returns nothing
native SetProjectileAlpha takes projectile whichProjectile, integer alpha returns nothing
native SetProjectileVertexColour takes projectile whichProjectile, integer red, integer green, integer blue, integer alpha returns nothing
native GetProjectileMatrixScaleX takes projectile whichProjectile returns real
native GetProjectileMatrixScaleY takes projectile whichProjectile returns real
native GetProjectileMatrixScaleZ takes projectile whichProjectile returns real
native SetProjectileMatrixScale takes projectile whichProjectile, real x, real y, real z returns nothing
native ResetProjectileMatrix takes projectile whichProjectile returns nothing
native GetProjectileYaw takes projectile whichProjectile returns real
native SetProjectileYaw takes projectile whichProjectile, real yaw returns nothing
native GetProjectileFacing takes projectile whichProjectile returns real
native SetProjectileFacing takes projectile whichProjectile, real facing returns nothing
native GetProjectilePitch takes projectile whichProjectile returns real
native SetProjectilePitch takes projectile whichProjectile, real pitch returns nothing
native GetProjectileRoll takes projectile whichProjectile returns real
native SetProjectileRoll takes projectile whichProjectile, real roll returns nothing
native SetProjectileOrientation takes projectile whichProjectile, real yaw, real pitch, real roll returns nothing
native GetProjectileModel takes projectile whichProjectile returns string
native SetProjectileModel takes projectile whichProjectile, string modelName returns nothing
native SetProjectileModelEx takes projectile whichProjectile, string modelName, integer playerColour returns nothing
native SetProjectileAnimationWithRarity takes projectile whichProjectile, string animationName, raritycontrol rarity returns nothing
native SetProjectileAnimationByIndex takes projectile whichProjectile, integer animIndex returns nothing
native SetProjectileAnimation takes projectile whichProjectile, string animationName returns nothing
native QueueProjectileAnimation takes projectile whichProjectile, string animationName returns nothing
native QueueProjectileAnimationByIndex takes projectile whichProjectile, integer animIndex returns nothing
native SetProjectileAnimationWithRarityByIndex takes projectile whichProjectile, integer animIndex, raritycontrol rarity returns nothing
// What it plays and how far that is (0 to 1): this player's screen's, not the same for all.
native GetProjectileCurrentAnimationId takes projectile whichProjectile returns integer
native GetProjectileCurrentAnimationName takes projectile whichProjectile returns string
native GetProjectileAnimationOffsetPercent takes projectile whichProjectile returns real
native SetProjectileAnimationOffsetPercent takes projectile whichProjectile, real percent returns nothing
native IsProjectileAnimationFrozen takes projectile whichProjectile returns boolean
native SetProjectileAnimationFrozen takes projectile whichProjectile, boolean isFreeze returns nothing
native GetProjectileSource takes projectile whichProjectile returns unit
native SetProjectileSource takes projectile whichProjectile, unit whichUnit returns nothing
native GetProjectileSourceAbility takes projectile whichProjectile returns ability
native SetProjectileSourceAbility takes projectile whichProjectile, ability whichAbility returns nothing
native GetProjectileTargetX takes projectile whichProjectile returns real
native SetProjectileTargetX takes projectile whichProjectile, real x returns nothing
native GetProjectileTargetY takes projectile whichProjectile returns real
native SetProjectileTargetY takes projectile whichProjectile, real y returns nothing
native GetProjectileTargetZ takes projectile whichProjectile returns real
native SetProjectileTargetZ takes projectile whichProjectile, real z returns nothing
native GetProjectileTargetPositionLoc takes projectile whichProjectile returns location
native SetProjectileTargetPositionLoc takes projectile whichProjectile, location loc returns nothing
native SetProjectileTargetPosition takes projectile whichProjectile, real x, real y returns nothing
native SetProjectileTargetPositionWithZ takes projectile whichProjectile, real x, real y, real z returns nothing
native GetProjectileTarget takes projectile whichProjectile returns widget
native GetProjectileTargetUnit takes projectile whichProjectile returns unit
native GetProjectileTargetItem takes projectile whichProjectile returns item
native GetProjectileTargetDestructable takes projectile whichProjectile returns destructable
native SetProjectileTarget takes projectile whichProjectile, widget whichWidget returns nothing
native GetProjectileAttackType takes projectile whichProjectile returns attacktype
native SetProjectileAttackType takes projectile whichProjectile, attacktype whichAttackType returns nothing
native GetProjectileDamage takes projectile whichProjectile, integer index returns real
native SetProjectileDamage takes projectile whichProjectile, integer index, real damage returns nothing
native GetProjectileAreaOfEffectFullDamage takes projectile whichProjectile returns real
native SetProjectileAreaOfEffectFullDamage takes projectile whichProjectile, real area returns nothing
native GetProjectileAreaOfEffectMediumDamage takes projectile whichProjectile returns real
native SetProjectileAreaOfEffectMediumDamage takes projectile whichProjectile, real area returns nothing
native GetProjectileAreaOfEffectSmallDamage takes projectile whichProjectile returns real
native SetProjectileAreaOfEffectSmallDamage takes projectile whichProjectile, real area returns nothing
native GetProjectileAreaOfEffectMediumDamageFactor takes projectile whichProjectile returns real
native SetProjectileAreaOfEffectMediumDamageFactor takes projectile whichProjectile, real factor returns nothing
native GetProjectileAreaOfEffectSmallDamageFactor takes projectile whichProjectile returns real
native SetProjectileAreaOfEffectSmallDamageFactor takes projectile whichProjectile, real factor returns nothing
native GetProjectileSpeed takes projectile whichProjectile returns real
native SetProjectileSpeed takes projectile whichProjectile, real speed returns nothing
native GetProjectileArc takes projectile whichProjectile returns real
native SetProjectileArc takes projectile whichProjectile, real arc returns nothing
native GetProjectileWeaponType takes projectile whichProjectile returns weapontype
native SetProjectileWeaponType takes projectile whichProjectile, weapontype whichWeaponType returns nothing
native GetProjectileDamageType takes projectile whichProjectile, integer index returns damagetype
native SetProjectileDamageType takes projectile whichProjectile, integer index, damagetype whichDamageType returns nothing
native GetProjectileDamageFlags takes projectile whichProjectile returns integer
native SetProjectileDamageFlags takes projectile whichProjectile, integer flags returns nothing
native GetTriggerProjectile takes nothing returns projectile
native GetFilterProjectile takes nothing returns projectile
native GetEnumProjectile takes nothing returns projectile
native GetTriggerProjectileSource takes nothing returns unit
native GetTriggerProjectileTarget takes nothing returns widget
native GetTriggerProjectileTargetUnit takes nothing returns unit
native GetTriggerProjectileTargetItem takes nothing returns item
native GetTriggerProjectileTargetDestructable takes nothing returns destructable
native EnumProjectilesInRange takes real x, real y, real radius, boolexpr filter, code handlerFunc returns nothing
native EnumProjectilesInRect takes rect whichRect, boolexpr filter, code handlerFunc returns nothing
native SaveProjectileHandle takes hashtable whichHashtable, integer parentKey, integer childKey, projectile whichProjectile returns boolean
native LoadProjectileHandle takes hashtable whichHashtable, integer parentKey, integer childKey returns projectile
constant native ConvertProjectileType takes integer i returns projectiletype

// UjAPI's: frames.
type layoutstyleflag extends handle
type gridstyleflag extends handle
type layerstyleflag extends handle
type controlstyleflag extends handle
type framestate extends handle
constant native ConvertLayoutStyleFlag takes integer i returns layoutstyleflag
constant native ConvertGridStyleFlag takes integer i returns gridstyleflag
constant native ConvertLayerStyleFlag takes integer i returns layerstyleflag
constant native ConvertControlStyleFlag takes integer i returns controlstyleflag
constant native ConvertFrameState takes integer i returns framestate
native IsFrameRegion takes framehandle whichFrame returns boolean
native IsFrameSimple takes framehandle whichFrame returns boolean
native IsFrameComplex takes framehandle whichFrame returns boolean
native GetFrameTypeName takes framehandle whichFrame returns string
native GetFrameContext takes framehandle whichFrame returns integer
native SetFrameName takes framehandle whichFrame, string contextName returns nothing
native SetFrameContext takes framehandle whichFrame, integer createContext returns nothing
native SetFrameContextName takes framehandle whichFrame, string contextName, integer createContext returns nothing
native GetCFrameByName takes string frameName, integer createContext returns framehandle
native GetCSimpleFrameByName takes string frameName, integer createContext returns framehandle
native GetCSimpleFontStringByName takes string frameName, integer createContext returns framehandle
native GetCSimpleTextureByName takes string frameName, integer createContext returns framehandle
native GetFrameUnderCursor takes nothing returns framehandle
native GetFrameParent takes framehandle whichFrame returns framehandle
native GetFrameChildrenCountEx takes framehandle whichFrame, integer listId returns integer
native GetFrameChildEx takes framehandle whichFrame, integer listId, integer index returns framehandle
native GetFramePriority takes framehandle whichFrame returns integer
native GetFrameScreenX takes framehandle whichFrame returns real
native GetFrameScreenY takes framehandle whichFrame returns real
native GetFrameRelativePointParent takes framehandle whichFrame, framepointtype point returns framehandle
native GetFrameRelativePointType takes framehandle whichFrame, framepointtype point returns framepointtype
native GetFrameRelativePointX takes framehandle whichFrame, framepointtype point returns real
native GetFrameRelativePointY takes framehandle whichFrame, framepointtype point returns real
native GetFrameAbsolutePointX takes framehandle whichFrame, framepointtype point returns real
native GetFrameAbsolutePointY takes framehandle whichFrame, framepointtype point returns real
native SetFrameAllPoints takes framehandle whichFrame, framehandle relativeFrame returns boolean
native SetFrameWidth takes framehandle whichFrame, real width returns nothing
native SetFrameHeight takes framehandle whichFrame, real height returns nothing
native IsFrameEnabled takes framehandle whichFrame returns boolean
native IsFrameFocused takes framehandle whichFrame returns boolean
native SetFrameFocus takes framehandle whichFrame, boolean isFocus returns boolean
native GetFrameState takes framehandle whichFrame returns framestate
native SetFrameState takes framehandle whichFrame, framestate whichFrameState returns nothing
native GetFrameCheckState takes framehandle whichFrame returns boolean
native SetFrameCheckState takes framehandle whichFrame, boolean isCheck returns nothing
native IsFrameControlFlag takes framehandle whichFrame, controlstyleflag whichControlStyle returns boolean
native SetFrameControlFlag takes framehandle whichFrame, controlstyleflag whichControlStyle, boolean isSet returns nothing
native IsFrameLayerFlag takes framehandle whichFrame, layerstyleflag whichLayerStyle returns boolean
native SetFrameLayerFlag takes framehandle whichFrame, layerstyleflag whichLayerStyle, boolean isSet returns nothing
native IsFrameLayoutFlag takes framehandle whichFrame, layoutstyleflag whichLayoutStyle returns boolean
native SetFrameLayoutFlag takes framehandle whichFrame, layoutstyleflag whichLayoutStyle, boolean isSet returns nothing
native IsFrameGridFlag takes framehandle whichFrame, gridstyleflag whichGridStyle returns boolean
native SetFrameGridFlag takes framehandle whichFrame, gridstyleflag whichGridStyle, boolean isSet returns nothing
native GetFrameTexture takes framehandle whichFrame, integer textureId returns string
native SetFrameTexture takes framehandle whichFrame, string textureFile, integer textureId, boolean blend returns nothing
native SetFrameTextureEx takes framehandle whichFrame, integer textureId, string backgroundTextureFile, boolean blend, string borderTextureFile, integer borderFlags returns nothing
native SetFrameBackdropTexture takes framehandle whichFrame, integer textureId, string backgroundTextureFile, boolean tileBackground, boolean blend, string borderTextureFile, integer borderFlags, boolean isControlBackdrop returns nothing
native GetFrameBlendMode takes framehandle whichFrame, integer textureId returns blendmode
native SetFrameBlendMode takes framehandle whichFrame, integer textureId, blendmode whichMode returns nothing
native GetFrameBackdrop takes framehandle whichFrame, integer backdropId returns framehandle
native IsFrameBorderEnabled takes framehandle whichFrame, integer backdropId returns boolean
native SetFrameBorderEnabled takes framehandle whichFrame, integer backdropId, boolean isEnable returns nothing
native GetFrameBorderFlags takes framehandle whichFrame, integer backdropId returns integer
native SetFrameBorderFlags takes framehandle whichFrame, integer backdropId, integer borderFlag returns nothing
native GetFrameBorderSize takes framehandle whichFrame, integer backdropId returns real
native SetFrameBorderSize takes framehandle whichFrame, integer backdropId, real value returns nothing
native GetFrameBackgroundSize takes framehandle whichFrame, integer backdropId returns real
native SetFrameBackgroundSize takes framehandle whichFrame, integer backdropId, real value returns nothing
native GetFrameBackgroundInsetById takes framehandle whichFrame, integer backdropId, integer insetId returns real
native SetFrameBackgroundInsetById takes framehandle whichFrame, integer backdropId, integer insetId, real value returns nothing
native SetFrameBackgroundInsets takes framehandle whichFrame, integer backdropId, real minX, real minY, real maxX, real maxY returns nothing
native GetFrameHighlight takes framehandle whichFrame, integer highlightId returns framehandle
native GetFrameHighlightTexture takes framehandle whichFrame, integer highlightId returns string
native SetFrameHighlightTexture takes framehandle whichFrame, integer highlightId, string texturePath, blendmode blendMode returns nothing
native GetFrameModel takes framehandle whichFrame returns string
native GetFrameTextColour takes framehandle whichFrame returns integer
native GetFrameTextColourEx takes framehandle whichFrame, integer stateId returns integer
native SetFrameTextColourEx takes framehandle whichFrame, integer stateId, integer colour returns nothing
native GetFrameColour takes framehandle whichFrame returns integer
native GetFrameColourEx takes framehandle whichFrame, integer textureId returns integer
native SetFrameColourEx takes framehandle whichFrame, integer textureId, integer colour returns nothing
native SetFrameVertexColour takes framehandle whichFrame, integer alpha, integer red, integer green, integer blue returns nothing
native SetFrameVertexColourEx takes framehandle whichFrame, integer textureId, integer alpha, integer red, integer green, integer blue returns nothing
native GetFrameAlphaEx takes framehandle whichFrame, integer textureId returns integer
native SetFrameAlphaEx takes framehandle whichFrame, integer textureId, integer alpha returns nothing
native SetFrameValueEx takes framehandle whichFrame, real value, boolean isFireEvent returns nothing
native GetFrameMinMaxValues takes framehandle whichFrame, integer valueId returns real
native GetFrameStepSize takes framehandle whichFrame returns real
native GetFrameTextAlignmentValue takes framehandle whichFrame, integer id returns real
native SetFrameTextAlignmentValue takes framehandle whichFrame, integer id, real offset returns nothing
native SetFrameTextVerticalAlignment takes framehandle whichFrame, textaligntype verticalAlign returns nothing
native SetFrameTextHorizontalAlignment takes framehandle whichFrame, textaligntype horizontalAlign returns nothing
native GetFrameSlider takes framehandle whichFrame returns framehandle
native AddFrameSlider takes framehandle whichFrame returns framehandle
native GetFrameMenu takes framehandle whichFrame returns framehandle
native GetFrameItemsBorder takes framehandle whichFrame returns real
native SetFrameItemsBorder takes framehandle whichFrame, real value returns nothing
native GetFrameItemsHeight takes framehandle whichFrame returns real
native SetFrameItemsHeight takes framehandle whichFrame, real value returns nothing
native AddFrameListItem takes framehandle whichFrame, string text, framehandle frameToAdd returns framehandle
native GetFrameListItemCount takes framehandle whichFrame returns integer
native GetFrameListItemById takes framehandle whichFrame, integer id returns framehandle
native SetFrameListItemById takes framehandle whichFrame, integer id, framehandle listBoxItem returns nothing
native GetFrameListItemByFrame takes framehandle whichFrame, framehandle frameToFind returns framehandle
native SetFrameListItemByFrame takes framehandle whichFrame, framehandle frameToFind, framehandle listBoxItem returns nothing
native RemoveFrameListItem takes framehandle whichFrame, framehandle listBoxItem returns nothing
native RemoveFrameListItemById takes framehandle whichFrame, integer id returns nothing
native RemoveFrameListItemByFrame takes framehandle whichFrame, framehandle listBoxItem returns nothing
native GetFrameItemOwner takes framehandle listBoxItem returns framehandle
native SetFrameItemOwner takes framehandle listBoxItem, framehandle whichFrame returns nothing
native GetFrameGridRows takes framehandle grid returns integer
native GetFrameGridColumns takes framehandle grid returns integer
native SetFrameGridSize takes framehandle grid, integer row, integer column returns nothing
native GetFrameGridFrame takes framehandle grid, integer row, integer column returns framehandle
native GetFrameGridFrameById takes framehandle grid, integer id returns framehandle
native SetFrameGridFrame takes framehandle grid, integer row, integer column, framehandle whichFrame returns nothing
native GetFrameGridFrameRow takes framehandle grid, framehandle whichFrame returns integer
native GetFrameGridFrameColumn takes framehandle grid, framehandle whichFrame returns integer
native RegisterFrameMouseButton takes framehandle whichFrame, mousebuttontype whichMouseButton, boolean isAdd returns nothing
native ClickFrameEx takes framehandle whichFrame, mousebuttontype whichMouseButton returns nothing
native GetTriggerFrameMouseButton takes nothing returns mousebuttontype
native GetTriggerFrameTargetFrame takes nothing returns framehandle
native GetTriggerFrameInteger takes nothing returns integer
native GetTriggerFrameBoolean takes nothing returns boolean
native GetTriggerFrameVariableType takes nothing returns variabletype

// UjAPI's: a damage's record, a unit's numbers, widgets, places, time.
native GetEventDamageFlags takes nothing returns integer
native GetEventDamageIsFlag takes integer flag returns boolean
native SetEventDamageFlag takes integer flag, boolean isSet returns boolean
native GetEventDamageTypeFlags takes nothing returns integer
native SetEventDamageTypeFlags takes integer damageFlags returns boolean
native GetEventIsAttackEx takes boolean checkActual returns boolean
native GetEventIsRanged takes nothing returns boolean
native GetEventPreDamage takes nothing returns real
native SetEventPreDamage takes real damage returns nothing
native GetEventDamageExtra takes nothing returns real
native SetEventDamageExtra takes real damage returns nothing
native GetEventPreDamageExtra takes nothing returns real
native SetEventPreDamageExtra takes real damage returns nothing
native GetEventDamageTypeExtra takes nothing returns damagetype
native SetEventDamageTypeExtra takes damagetype whichDamageType returns boolean
native GetEventIsCritical takes nothing returns boolean
native UnitInventorySetSize takes unit whichUnit, integer size returns nothing
native GetUnitItemSlots takes unit whichUnit returns integer
native SetUnitItemSlots takes unit whichUnit, integer itemSlots returns nothing
native GetUnitItem takes unit whichUnit, integer itemTypeId returns item
native GetUnitItemEx takes unit whichUnit, integer itemTypeId, integer index returns item
native GetUnitTotalDamageReduction takes unit whichUnit returns real
native GetUnitCurrentSight takes unit whichUnit returns real
native SetUnitCurrentSight takes unit whichUnit, real realValue returns nothing
native GetUnitAttackRemainingCooldown takes unit whichUnit returns real
native GetUnitAttackRemainingDamagePoint takes unit whichUnit returns real
native GetUnitAttackRemainingBackswing takes unit whichUnit returns real
native GetUnitAttackTypeByIndex takes unit whichUnit, integer attackIndex returns attacktype
native SetUnitAttackTypeByIndex takes unit whichUnit, integer attackIndex, attacktype whichAttackType returns nothing
native GetUnitWeaponTypeByIndex takes unit whichUnit, integer attackIndex returns weapontype
native SetUnitWeaponTypeByIndex takes unit whichUnit, integer attackIndex, weapontype whichWeaponType returns nothing
native GetUnitWeaponSoundByIndex takes unit whichUnit, integer attackIndex returns integer
native SetUnitWeaponSoundByIndex takes unit whichUnit, integer attackIndex, integer weaponSound returns nothing
native GetUnitBaseDamageByIndex takes unit whichUnit, integer attackIndex returns integer
native SetUnitBaseDamageByIndex takes unit whichUnit, integer attackIndex, integer damage returns nothing
native GetUnitBonusDamageByIndex takes unit whichUnit, integer attackIndex returns integer
native SetUnitBonusDamageByIndex takes unit whichUnit, integer attackIndex, integer bonusDamage returns nothing
native GetUnitDamageDicesSideByIndex takes unit whichUnit, integer attackIndex returns integer
native SetUnitDamageDicesSideByIndex takes unit whichUnit, integer attackIndex, integer dicesSides returns nothing
native GetUnitDamageDicesByIndex takes unit whichUnit, integer attackIndex returns integer
native SetUnitDamageDicesByIndex takes unit whichUnit, integer attackIndex, integer dices returns nothing
native GetUnitMinimumDamageByIndex takes unit whichUnit, integer attackIndex returns integer
native GetUnitMaximumDamageByIndex takes unit whichUnit, integer attackIndex returns integer
native GetUnitAttackRangeByIndex takes unit whichUnit, integer attackIndex returns real
native SetUnitAttackRangeByIndex takes unit whichUnit, integer attackIndex, real range returns nothing
native GetUnitAttackSpeed takes unit whichUnit returns real
native SetUnitAttackSpeed takes unit whichUnit, real attackSpeed returns nothing
native GetUnitAttackCooldownByIndex takes unit whichUnit, integer attackIndex returns real
native SetUnitAttackCooldownByIndex takes unit whichUnit, integer attackIndex, real attackCooldown returns nothing
native GetUnitBackswingPointByIndex takes unit whichUnit, integer attackIndex returns real
native SetUnitBackswingPointByIndex takes unit whichUnit, integer attackIndex, real backswing returns nothing
native GetUnitDamagePointByIndex takes unit whichUnit, integer attackIndex returns real
native SetUnitDamagePointByIndex takes unit whichUnit, integer attackIndex, real damagePoint returns nothing
native GetUnitAttackTimerTimeByIndex takes unit whichUnit, integer timerIndex, integer timeType returns real
native GetUnitAttacksEnabledIndex takes unit whichUnit returns integer
native GetUnitArmourType takes unit whichUnit returns defensetype
native SetUnitArmourType takes unit whichUnit, defensetype whichArmour returns nothing
native GetUnitArmour takes unit whichUnit returns real
native SetUnitArmour takes unit whichUnit, real armour returns nothing
native GetUnitBonusMoveSpeed takes unit whichUnit returns real
native GetUnitTotalMoveSpeed takes unit whichUnit returns real
native GetUnitBaseMoveSpeed takes unit whichUnit returns real
native SetUnitBaseMoveSpeed takes unit whichUnit, real baseMoveSpeed returns nothing
native GetUnitBonusMoveSpeedPercent takes unit whichUnit returns real
native SetUnitBonusMoveSpeedPercent takes unit whichUnit, real bonusMoveSpeedPercent returns nothing
native GetUnitTurnRate takes unit whichUnit returns real
native SetUnitTurnRate takes unit whichUnit, real turnRate returns nothing
native ReviveUnit takes unit whichUnit, real x, real y returns boolean
native GetUnitLifeRegen takes unit whichUnit returns real
native SetUnitLifeRegen takes unit whichUnit, real lifeRegen returns nothing
native IsUnitLifeRegenEnabled takes unit whichUnit returns boolean
native SetUnitLifeRegenEnabled takes unit whichUnit, boolean enable returns nothing
native GetUnitManaRegen takes unit whichUnit returns real
native SetUnitManaRegen takes unit whichUnit, real manaRegen returns nothing
native IsUnitManaRegenEnabled takes unit whichUnit returns boolean
native SetUnitManaRegenEnabled takes unit whichUnit, boolean enable returns nothing
native GetHeroPrimaryAttribute takes unit whichUnit returns heroattribute
native SetHeroPrimaryAttribute takes unit whichUnit, heroattribute whichHeroAttribute returns nothing
native GetHeroExperienceCurrent takes unit whichUnit returns integer
native GetHeroExperienceRequiredAt takes unit whichUnit, integer level returns integer
native GetWidgetTypeId takes widget whichWidget returns integer
native GetWidgetName takes widget whichWidget returns string
native IsUnitPlaceableAtById takes integer unitTypeId, player whichPlayer, real x, real y, integer ignorePreventMask, integer extraPreventMask, integer ignoreRequiresMask, integer extraRequiresMask, boolean syncTest, boolean testFog, boolean ignoreInvisWidget, boolean ignoreOwnUnits, boolean moveBlockingUnits, boolean createFakeFootprint returns boolean
native GetTimeStamp takes boolean isLocalTime, integer mode returns string
native GetGameTimeStamp takes boolean isStart, integer mode returns string
native GetFogHeartbeat takes nothing returns real
native StartFogHeartbeat takes boolean isStart, real time returns nothing
native GetPathingHeartbeat takes nothing returns real
native StartPathingHeartbeat takes boolean isStart, real time returns nothing

// UjAPI's: what a unit is at (src/game/unit_work.rs).
native IsUnitIdle takes unit whichUnit returns boolean
native IsUnitMoving takes unit whichUnit returns boolean
native IsUnitStunned takes unit whichUnit returns boolean
native SetUnitStunned takes unit whichUnit, boolean state returns nothing
native IsUnitSnared takes unit whichUnit returns boolean
native IsUnitTower takes unit whichUnit returns boolean
native IsUnitShop takes unit whichUnit returns boolean
native IsUnitPeon takes unit whichUnit returns boolean
native IsUnitGatherer takes unit whichUnit returns boolean
native IsUnitConstructing takes unit whichUnit returns boolean
native IsUnitFlying takes unit whichUnit returns boolean
native IsUnitStateNormal takes unit whichUnit, boolean additionalCheck returns boolean
native IsUnitTargetable takes unit whichUnit returns boolean
native GetUnitControlCount takes unit whichUnit, integer index returns integer
native SetUnitControlCount takes unit whichUnit, integer index, integer count returns nothing
native IsUnitMovable takes unit whichUnit, boolean checkHoldPosition, boolean checkSleeping returns boolean
native IsUnitMovementEnabled takes unit whichUnit returns boolean
native UnitEnableMovement takes unit whichUnit, boolean enable, boolean fullDisable returns nothing
native IsUnitAttackEnabled takes unit whichUnit returns boolean
native UnitEnableAttack takes unit whichUnit, boolean enable, boolean extraFlag returns nothing
native IsUnitInventoryEnabled takes unit whichUnit returns boolean
native UnitEnableInventory takes unit whichUnit, boolean enable, boolean ignoreErrorMessages returns nothing
native UnitApplySilence takes unit whichUnit, boolean state returns nothing
native UnitDisableAbilities takes unit whichUnit, boolean state returns nothing
native GetUnitRemainingTimedLife takes unit whichUnit returns real
native SetUnitRemainingTimedLife takes unit whichUnit, real duration returns nothing
native UnitRestartTimedLife takes unit whichUnit returns nothing
native SetUnitKiller takes unit whichUnit, unit killer returns nothing
native KillUnitEx takes unit whichUnit, unit killer returns nothing
native GetUnitTarget takes unit whichUnit returns widget
native GetUnitTargetUnit takes unit whichUnit returns unit
native GetUnitTargetItem takes unit whichUnit returns item
native GetUnitTargetDestructable takes unit whichUnit returns destructable
native GetUnitRallyPointX takes unit whichUnit returns real
native GetUnitRallyPointY takes unit whichUnit returns real
native GetUnitMinimapX takes unit whichUnit returns real
native GetUnitMinimapY takes unit whichUnit returns real
native GetUnitSelectedCountByPlayer takes player whichPlayer returns integer
native GetUnitInSelectionByIndex takes player whichPlayer, integer index returns unit
native GetFirstUnitInSelection takes player whichPlayer returns unit
native GetLastUnitInSelection takes player whichPlayer returns unit
native UnitGetConstructionProgress takes unit whichUnit returns real
native UnitGetConstructionRemainingTime takes unit whichUnit returns real
native UnitSetConstructionRemainingTime takes unit whichUnit, real time returns nothing
native UnitGetUpgradeProgress takes unit whichUnit returns real
native UnitGetUpgradeRemainingTime takes unit whichUnit returns real
native UnitSetUpgradeRemainingTime takes unit whichUnit, real time returns nothing
native UnitGetTrainingProgress takes unit whichUnit returns real
native UnitSetTrainingProgress takes unit whichUnit, integer trainingPercentage returns nothing
native UnitGetTrainingRemainingTime takes unit whichUnit returns real
native UnitSetTrainingRemainingTime takes unit whichUnit, real time returns nothing
native UnitGetTrainingTypeIdAt takes unit whichUnit, integer index returns integer
native UnitCancelTrainingAt takes unit whichUnit, integer index returns nothing
native UnitSetTrainingTypeIdAt takes unit whichUnit, integer index, integer typeId returns nothing
native UnitGetResearchProgress takes unit whichUnit returns real
native UnitSetResearchProgress takes unit whichUnit, integer trainingPercentage returns nothing
native UnitGetResearchRemainingTime takes unit whichUnit returns real
native UnitSetResearchRemainingTime takes unit whichUnit, real time returns nothing
native UnitGetResearchTypeIdAt takes unit whichUnit, integer index returns integer
native UnitCancelResearchAt takes unit whichUnit, integer index returns nothing
native UnitSetResearchTypeIdAt takes unit whichUnit, integer index, integer typeId returns nothing
native ClearFrameAllPoints takes framehandle whichFrame returns nothing
native SetFrameRelativePoint takes framehandle whichFrame, framepointtype point, framehandle relativeFrame, framepointtype relativePoint, real x, real y returns nothing
native SetFrameAbsolutePoint takes framehandle whichFrame, framepointtype point, real x, real y returns nothing
native ShowFrame takes framehandle whichFrame, boolean isShow returns nothing
native IsFrameVisible takes framehandle whichFrame returns boolean
native GetFrameChildrenCount takes framehandle whichFrame returns integer
native GetFrameChild takes framehandle whichFrame, integer index returns framehandle
native GetFrameName takes framehandle whichFrame returns string
native ClickFrame takes framehandle whichFrame returns nothing
native SetFrameText takes framehandle whichFrame, string text returns nothing
native GetFrameText takes framehandle whichFrame returns string
native AddFrameText takes framehandle whichFrame, string text returns nothing
native SetFrameTextSizeLimit takes framehandle whichFrame, integer textSize returns nothing
native GetFrameTextSizeLimit takes framehandle whichFrame returns integer
native SetFrameTextColour takes framehandle whichFrame, integer colour returns nothing
native SetFrameModel takes framehandle whichFrame, string model, integer cameraIndex returns nothing
native SetFrameEnabled takes framehandle whichFrame, boolean enabled returns nothing
native SetFrameColour takes framehandle whichFrame, integer colour returns nothing
native SetFrameAlpha takes framehandle whichFrame, integer alpha returns nothing
native GetFrameAlpha takes framehandle whichFrame returns integer
native SetFrameTooltip takes framehandle whichFrame, framehandle tooltipFrame returns nothing
native SetFrameMouseCaged takes framehandle whichFrame, boolean enable returns nothing
native SetFrameValue takes framehandle whichFrame, real value returns nothing
native GetFrameValue takes framehandle whichFrame returns real
native SetFrameMinMaxValues takes framehandle whichFrame, real minVal, real maxVal returns nothing
native SetFrameStepSize takes framehandle whichFrame, real stepSize returns nothing
native SetFrameSize takes framehandle whichFrame, real width, real height returns nothing
native GetFrameWidth takes framehandle whichFrame returns real
native GetFrameHeight takes framehandle whichFrame returns real
native SetFrameScale takes framehandle whichFrame, real scale returns nothing
native SetFramePriority takes framehandle whichFrame, integer priority returns nothing
native SetFrameParent takes framehandle whichFrame, framehandle whichParent returns nothing
native SetFrameFont takes framehandle whichFrame, string fontName, real size, integer flags returns nothing
native SetFrameTextAlignment takes framehandle whichFrame, textaligntype verticalAlign, textaligntype horizontalAlign returns nothing
native GetTriggerFrameReal takes nothing returns real
native GetTriggerFrameString takes nothing returns string

// UjAPI's: how a unit fights, goes, gathers, its orders' list
// (src/game/unit_ways.rs).
native UnitInventoryGetRange takes unit whichUnit, integer rangeType returns real
native UnitInventorySetRange takes unit whichUnit, integer rangeType, real range returns nothing
native UnitAddItemToSlot takes unit whichUnit, item whichItem, integer itemSlot returns boolean
native GetUnitBaseDamageReduction takes unit whichUnit returns real
native GetUnitBonusDamageReduction takes unit whichUnit returns real
native GetUnitEluneMagicResist takes unit whichUnit returns real
native GetUnitRunicMagicResist takes unit whichUnit returns real
native GetUnitTotalMagicResist takes unit whichUnit returns real
native GetUnitResourceCurrent takes unit whichUnit returns integer
native SetUnitResourceCurrent takes unit whichUnit, integer amount returns nothing
native GetUnitResourceCapacity takes unit whichUnit, integer resourceType returns integer
native SetUnitResourceCapacity takes unit whichUnit, integer resourceType, integer amount returns nothing
native GetUnitResourcePerGather takes unit whichUnit, integer resourceType returns integer
native SetUnitResourcePerGather takes unit whichUnit, integer resourceType, integer amount returns nothing
native GetUnitResourceGatherInterval takes unit whichUnit returns real
native SetUnitResourceGatherInterval takes unit whichUnit, real interval returns nothing
native SetUnitAttackRemainingCooldown takes unit whichUnit, real time returns nothing
native SetUnitAttackRemainingDamagePoint takes unit whichUnit, real time returns nothing
native SetUnitAttackRemainingBackswing takes unit whichUnit, real time returns nothing
native SetUnitAttackTimerTimeByIndex takes unit whichUnit, integer timerIndex, integer timeType, real time returns nothing
native UnitAttackTarget takes unit whichUnit, widget whichTarget, boolean ignoreDistance, boolean isInstant returns nothing
native UnitAttackTargetPoint takes unit whichUnit, real x, real y, boolean ignoreDistance, boolean isInstant returns nothing
native UnitAttackTargetPointZ takes unit whichUnit, real x, real y, real z, boolean ignoreDistance, boolean isInstant returns nothing
native UnitAttackTargetPointLoc takes unit whichUnit, location whichLocation, boolean ignoreDistance, boolean isInstant returns nothing
native UnitAttackCancel takes unit whichUnit returns boolean
native UnitAttackRestart takes unit whichUnit returns boolean
native UnitAttackFinish takes unit whichUnit returns boolean
native IsUnitTurningOnly takes unit whichUnit returns boolean
native UnitAllowMove takes unit whichUnit returns nothing
native UnitAllowTurningOnly takes unit whichUnit returns nothing
native GetUnitPathingLimit takes unit whichUnit, integer level returns integer
native SetUnitPathingLimit takes unit whichUnit, integer level, integer limit returns nothing
native GetUnitCollisionType takes unit whichUnit returns collisiontype
native SetUnitCollisionType takes unit whichUnit, collisiontype collisionType returns nothing
native GetUnitPathingAIType takes unit whichUnit returns pathingaitype
native SetUnitPathingAIType takes unit whichUnit, pathingaitype pathingAIType returns nothing
native GetUnitPathingType takes unit whichUnit returns pathingtype
native SetUnitPathingType takes unit whichUnit, pathingtype pathingType returns nothing
native GetUnitOverheadOffset takes unit whichUnit returns real
native SetUnitOverheadOffset takes unit whichUnit, real height returns nothing
native SetUnitFacingEx takes unit whichUnit, real facing, boolean isInstant returns nothing
native SetUnitPositionEx takes unit whichUnit, boolean breakOrder, boolean checkPathing, real x, real y, real z returns nothing
native ReviveUnitLoc takes unit whichUnit, location loc returns boolean
native GetUnitScreenX takes unit whichUnit returns real
native GetUnitScreenY takes unit whichUnit returns real
native GetUnitOrderIdByIndex takes unit whichUnit, integer index returns integer
native UnitRemoveOrderByIndex takes unit whichUnit, integer index returns boolean
native UnitRemoveOrderByOrderId takes unit whichUnit, integer orderId, boolean eraseAllSimilar returns boolean
native UnitReverseOrders takes unit whichUnit returns nothing
native MorphUnitToTypeId takes unit whichUnit, integer unitTypeId returns nothing
native MorphUnitToTypeIdEx takes unit whichUnit, integer unitTypeId, integer unitFlags, boolean updateHealthState, boolean updateManaState, integer healthStateId, integer manaStateId, boolean updateScale, boolean replaceAbilities, ability whichAbility, boolean resetBuildingAnimation returns nothing
native SetUnitTypeId takes unit whichUnit, integer newId returns nothing
native UnitApplyUpgrades takes unit whichUnit returns nothing
native UnitUnapplyUpgrades takes unit whichUnit returns nothing
native ChangeUnitTimeCycle takes unit whichUnit, boolean isDayTime returns nothing
native UnitCallForHelp takes unit whichUnit, unit attacker, boolean updateNotification returns nothing
native UnitFlashFog takes unit whichUnit, integer playerMask, real minDuration returns nothing
native UpdateUnitInfoBar takes unit whichUnit returns nothing

// A value's type, whose the synced data is
constant native ConvertVariableType takes integer i returns variabletype
native GetTriggerSyncPlayer takes nothing returns player

// UjAPI's: a unit's orders by handles (src/game/order_handles.rs), those
// abilities answer to (src/game/ability_orders.rs).
native HandleListGetOrderCount takes handlelist whichHandleList returns integer
native HandleListGetOrderByIndex takes handlelist whichHandleList, integer index returns orderhandle
native HandleListGetFilterOrder takes nothing returns orderhandle
native HandleListGetEnumOrder takes nothing returns orderhandle
native HandleListEnumUnitOrders takes handlelist whichHandleList, unit whichUnit, boolexpr filter returns nothing
native CreateAbility takes integer abilityTypeId returns ability
native CopyAbility takes ability whichAbility returns ability
native CopyAbilityStats takes ability toAbility, ability fromAbility returns nothing
native SetAbilityOwner takes ability whichAbility, unit whichUnit returns nothing
native GetAbilityOwningAbility takes ability whichAbility returns ability
native SetAbilityOwningAbility takes ability whichAbility, ability whichSpellbook returns nothing
native IsAbilityType takes ability whichAbility, abilitytype whichAbilityType returns boolean
native IsAbilityPassive takes ability whichAbility returns boolean
native SetAbilityPassive takes ability whichAbility, boolean enable returns nothing
native IsAbilityUsable takes ability whichAbility returns boolean
native IsAbilityAutocastEnabled takes ability whichAbility returns boolean
native GetAbilityCastPoint takes ability whichAbility returns real
native SetAbilityCastPoint takes ability whichAbility, real castPoint returns nothing
native GetAbilityBackswing takes ability whichAbility returns real
native SetAbilityBackswing takes ability whichAbility, real backswing returns nothing
native IsAbilityTargetAllowed takes ability whichAbility, widget whichWidget returns boolean
native IsAbilityBaseTargetAllowed takes integer abilityTypeId, widget source, widget target returns boolean
native CastAbility takes ability whichAbility returns boolean
native CastAbilityGround takes ability whichAbility, real targX, real targY returns boolean
native CastAbilityTarget takes ability whichAbility, widget target returns boolean
native ParseAbilityTooltip takes ability whichAbility, string text, integer level returns string
native ParseAbilityTooltipByField takes ability whichAbility, abilitystringfield whichField, integer level returns string
native GetAbilityOrderId takes ability whichAbility returns integer
native SetAbilityOrderId takes ability whichAbility, integer orderId returns nothing
native ResetAbilityOrder takes ability whichAbility returns nothing
native IsAbilityOrderEnabled takes ability whichAbility returns boolean
native SetAbilityOrderEnabled takes ability whichAbility, boolean enable returns nothing
native GetUnitOrderByIndex takes unit whichUnit, integer index returns orderhandle
native GetUnitOrderByOrderId takes unit whichUnit, integer orderId, integer index returns orderhandle
native GetTriggerOrder takes nothing returns orderhandle
native OrderGetNext takes orderhandle whichOrder returns orderhandle
native OrderGetId takes orderhandle whichOrder returns integer
native OrderGetTargetX takes orderhandle whichOrder returns real
native OrderGetTargetY takes orderhandle whichOrder returns real
native OrderGetTargetLoc takes orderhandle whichOrder returns location
native OrderGetTarget takes orderhandle whichOrder returns widget
native OrderGetTargetDestructable takes orderhandle whichOrder returns destructable
native OrderGetTargetItem takes orderhandle whichOrder returns item
native OrderGetTargetUnit takes orderhandle whichOrder returns unit

// UjAPI's: what a frame's models are seen by (src/game/frame_cameras.rs).
native CameraCreate takes nothing returns camerahandle
native CameraDestroy takes camerahandle whichCameraHandle returns nothing
native CameraGetPositionX takes camerahandle whichCameraHandle returns real
native CameraSetPositionX takes camerahandle whichCameraHandle, real x returns nothing
native CameraGetPositionY takes camerahandle whichCameraHandle returns real
native CameraSetPositionY takes camerahandle whichCameraHandle, real y returns nothing
native CameraGetPositionZ takes camerahandle whichCameraHandle returns real
native CameraSetPositionZ takes camerahandle whichCameraHandle, real z returns nothing
native CameraSetPosition takes camerahandle whichCameraHandle, real x, real y, real z returns nothing
native CameraGetTargetPositionX takes camerahandle whichCameraHandle returns real
native CameraSetTargetPositionX takes camerahandle whichCameraHandle, real x returns nothing
native CameraGetTargetPositionY takes camerahandle whichCameraHandle returns real
native CameraSetTargetPositionY takes camerahandle whichCameraHandle, real y returns nothing
native CameraGetTargetPositionZ takes camerahandle whichCameraHandle returns real
native CameraSetTargetPositionZ takes camerahandle whichCameraHandle, real z returns nothing
native CameraSetTargetPosition takes camerahandle whichCameraHandle, real x, real y, real z returns nothing
native CameraGetDistance takes camerahandle whichCameraHandle returns real
native CameraSetDistance takes camerahandle whichCameraHandle, real x returns nothing
native CameraGetFarZ takes camerahandle whichCameraHandle returns real
native CameraSetFarZ takes camerahandle whichCameraHandle, real y returns nothing
native CameraGetNearZ takes camerahandle whichCameraHandle returns real
native CameraSetNearZ takes camerahandle whichCameraHandle, real z returns nothing
native CameraGetAngleOfAttackX takes camerahandle whichCameraHandle returns real
native CameraSetAngleOfAttackX takes camerahandle whichCameraHandle, real x returns nothing
native CameraGetAngleOfAttackY takes camerahandle whichCameraHandle returns real
native CameraSetAngleOfAttackY takes camerahandle whichCameraHandle, real y returns nothing
native CameraGetAngleOfAttackZ takes camerahandle whichCameraHandle returns real
native CameraSetAngleOfAttackZ takes camerahandle whichCameraHandle, real z returns nothing
native CameraSetAngleOfAttack takes camerahandle whichCameraHandle, real x, real y, real z returns nothing
native CameraGetFieldOfViewX takes camerahandle whichCameraHandle returns real
native CameraSetFieldOfViewX takes camerahandle whichCameraHandle, real x returns nothing
native CameraGetFieldOfViewY takes camerahandle whichCameraHandle returns real
native CameraSetFieldOfViewY takes camerahandle whichCameraHandle, real y returns nothing
native CameraGetFieldOfViewZ takes camerahandle whichCameraHandle returns real
native CameraSetFieldOfViewZ takes camerahandle whichCameraHandle, real z returns nothing
native CameraSetFieldOfView takes camerahandle whichCameraHandle, real x, real y, real z returns nothing
native CameraGetRollX takes camerahandle whichCameraHandle returns real
native CameraSetRollX takes camerahandle whichCameraHandle, real x returns nothing
native CameraGetRollY takes camerahandle whichCameraHandle returns real
native CameraSetRollY takes camerahandle whichCameraHandle, real y returns nothing
native CameraGetRollZ takes camerahandle whichCameraHandle returns real
native CameraSetRollZ takes camerahandle whichCameraHandle, real z returns nothing
native CameraSetRoll takes camerahandle whichCameraHandle, real x, real y, real z returns nothing
native CameraGetRotationX takes camerahandle whichCameraHandle returns real
native CameraSetRotationX takes camerahandle whichCameraHandle, real x returns nothing
native CameraGetRotationY takes camerahandle whichCameraHandle returns real
native CameraSetRotationY takes camerahandle whichCameraHandle, real y returns nothing
native CameraGetRotationZ takes camerahandle whichCameraHandle returns real
native CameraSetRotationZ takes camerahandle whichCameraHandle, real z returns nothing
native CameraSetRotation takes camerahandle whichCameraHandle, real x, real y, real z returns nothing
native GetFrameCamera takes framehandle whichFrame returns camerahandle
native SetFrameCamera takes framehandle whichFrame, camerahandle whichCameraHandle returns nothing

// UjAPI's: a handle as another type's (src/game/conversions.rs).
native ConvertColour takes integer alpha, integer red, integer green, integer blue returns integer
native HandleToHandle takes handle whichHandle returns handle
native HandleToAgent takes handle whichHandle returns agent
native HandleToEvent takes handle whichHandle returns event
native HandleToWidget takes handle whichHandle returns widget
native HandleToDestructable takes handle whichHandle returns destructable
native HandleToItem takes handle whichHandle returns item
native HandleToForce takes handle whichHandle returns force
native HandleToGroup takes handle whichHandle returns group
native HandleToTrigger takes handle whichHandle returns trigger
native HandleToTriggercondition takes handle whichHandle returns triggercondition
native HandleToTriggeraction takes handle whichHandle returns triggeraction
native HandleToTimer takes handle whichHandle returns timer
native HandleToLocation takes handle whichHandle returns location
native HandleToRegion takes handle whichHandle returns region
native HandleToRect takes handle whichHandle returns rect
native HandleToBoolexpr takes handle whichHandle returns boolexpr
native HandleToSound takes handle whichHandle returns sound
native HandleToConditionfunc takes handle whichHandle returns conditionfunc
native HandleToFilterfunc takes handle whichHandle returns filterfunc
native HandleToUnitpool takes handle whichHandle returns unitpool
native HandleToItempool takes handle whichHandle returns itempool
native HandleToRace takes handle whichHandle returns race
native HandleToAlliancetype takes handle whichHandle returns alliancetype
native HandleToRacepreference takes handle whichHandle returns racepreference
native HandleToGamestate takes handle whichHandle returns gamestate
native HandleToIGamestate takes handle whichHandle returns igamestate
native HandleToFGamestate takes handle whichHandle returns fgamestate
native HandleToPlayerstate takes handle whichHandle returns playerstate
native HandleToPlayerscore takes handle whichHandle returns playerscore
native HandleToPlayergameresult takes handle whichHandle returns playergameresult
native HandleToAIDifficulty takes handle whichHandle returns aidifficulty
native HandleToEventid takes handle whichHandle returns eventid
native HandleToGameevent takes handle whichHandle returns gameevent
native HandleToPlayerevent takes handle whichHandle returns playerevent
native HandleToPlayerunitevent takes handle whichHandle returns playerunitevent
native HandleToLimitop takes handle whichHandle returns limitop
native HandleToWidgetevent takes handle whichHandle returns widgetevent
native HandleToDialogevent takes handle whichHandle returns dialogevent
native HandleToGamespeed takes handle whichHandle returns gamespeed
native HandleToGamedifficulty takes handle whichHandle returns gamedifficulty
native HandleToGametype takes handle whichHandle returns gametype
native HandleToMapflag takes handle whichHandle returns mapflag
native HandleToMapvisibility takes handle whichHandle returns mapvisibility
native HandleToMapsetting takes handle whichHandle returns mapsetting
native HandleToMapdensity takes handle whichHandle returns mapdensity
native HandleToMapcontrol takes handle whichHandle returns mapcontrol
native HandleToPlayerslotstate takes handle whichHandle returns playerslotstate
native HandleToVolumegroup takes handle whichHandle returns volumegroup
native HandleToCamerafield takes handle whichHandle returns camerafield
native HandleToCamerasetup takes handle whichHandle returns camerasetup
native HandleToPlayercolor takes handle whichHandle returns playercolor
native HandleToPlacement takes handle whichHandle returns placement
native HandleToStartlocprio takes handle whichHandle returns startlocprio
native HandleToRaritycontrol takes handle whichHandle returns raritycontrol
native HandleToBlendmode takes handle whichHandle returns blendmode
native HandleToTexmapflags takes handle whichHandle returns texmapflags
native HandleToEffect takes handle whichHandle returns effect
native HandleToEffecttype takes handle whichHandle returns effecttype
native HandleToWeathereffect takes handle whichHandle returns weathereffect
native HandleToTerraindeformation takes handle whichHandle returns terraindeformation
native HandleToFogstate takes handle whichHandle returns fogstate
native HandleToFogmodifier takes handle whichHandle returns fogmodifier
native HandleToDialog takes handle whichHandle returns dialog
native HandleToButton takes handle whichHandle returns button
native HandleToQuest takes handle whichHandle returns quest
native HandleToQuestitem takes handle whichHandle returns questitem
native HandleToDefeatcondition takes handle whichHandle returns defeatcondition
native HandleToTimerdialog takes handle whichHandle returns timerdialog
native HandleToLeaderboard takes handle whichHandle returns leaderboard
native HandleToMultiboard takes handle whichHandle returns multiboard
native HandleToMultiboarditem takes handle whichHandle returns multiboarditem
native HandleToTrackable takes handle whichHandle returns trackable
native HandleToGamecache takes handle whichHandle returns gamecache
native HandleToVersion takes handle whichHandle returns version
native HandleToItemtype takes handle whichHandle returns itemtype
native HandleToTexttag takes handle whichHandle returns texttag
native HandleToAttacktype takes handle whichHandle returns attacktype
native HandleToDamagetype takes handle whichHandle returns damagetype
native HandleToWeapontype takes handle whichHandle returns weapontype
native HandleToSoundtype takes handle whichHandle returns soundtype
native HandleToLightning takes handle whichHandle returns lightning
native HandleToPathingtype takes handle whichHandle returns pathingtype
native HandleToImage takes handle whichHandle returns image
native HandleToUbersplat takes handle whichHandle returns ubersplat
native HandleToHashtable takes handle whichHandle returns hashtable
native HandleToAnimType takes handle whichHandle returns animtype
native HandleToSubAnimType takes handle whichHandle returns subanimtype
native HandleToCameraHandle takes handle whichHandle returns camerahandle

// UjAPI's: sprites, what a model draws and has (src/game/sprites.rs).
constant native ConvertSpriteFlag takes integer i returns spriteflag
native SaveSpriteHandle takes hashtable whichHashtable, integer parentKey, integer childKey, sprite whichsprite returns boolean
native LoadSpriteHandle takes hashtable whichHashtable, integer parentKey, integer childKey returns sprite
native HandleListGetSpriteCount takes handlelist whichHandleList returns integer
native HandleListGetSpriteByIndex takes handlelist whichHandleList, integer index returns sprite
native HandleListGetFilterSprite takes nothing returns sprite
native HandleListGetEnumSprite takes nothing returns sprite
native CreateSprite takes boolean isUber returns sprite
native AttachSpriteToTarget takes sprite whichSprite, sprite targetSprite, string attachPointName returns sprite
native AddSpriteToTarget takes string modelName, sprite targetSprite, string attachPointName returns sprite
native GetSpriteChildrenCount takes sprite whichSprite returns integer
native GetSpriteChildById takes sprite whichSprite, integer index returns sprite
native GetSpriteFlag takes sprite whichSprite returns spriteflag
native SetSpriteFlag takes sprite whichSprite, spriteflag whichDrawFlag, boolean isSet returns nothing
native IsSpriteFlag takes sprite whichSprite, spriteflag whichDrawFlag returns boolean
native DetachSprite takes sprite whichSprite returns nothing
native RemoveSprite takes sprite whichSprite returns nothing
native IsSpriteUber takes sprite whichSprite returns boolean
native GetSpriteX takes sprite whichSprite returns real
native GetSpriteY takes sprite whichSprite returns real
native GetSpriteZ takes sprite whichSprite returns real
native GetSpriteHeight takes sprite whichSprite returns real
native GetSpritePositionLoc takes sprite whichSprite returns location
native SetSpritePosition takes sprite whichSprite, real x, real y returns nothing
native SetSpritePositionWithZ takes sprite whichSprite, real x, real y, real z returns nothing
native SetSpritePositionLoc takes sprite whichSprite, location loc returns nothing
native SetSpriteX takes sprite whichSprite, real x returns nothing
native SetSpriteY takes sprite whichSprite, real y returns nothing
native SetSpriteZ takes sprite whichSprite, real z returns nothing
native SetSpriteHeight takes sprite whichSprite, real height returns nothing
native GetSpriteScreenX takes sprite whichSprite returns real
native GetSpriteScreenY takes sprite whichSprite returns real
native GetSpriteScale takes sprite whichSprite returns real
native SetSpriteScale takes sprite whichSprite, real scale returns nothing
native GetSpriteTimeScale takes sprite whichSprite returns real
native SetSpriteTimeScale takes sprite whichSprite, real timescale returns nothing
native GetSpritePlayerColour takes sprite whichSprite returns playercolor
native SetSpritePlayerColour takes sprite whichSprite, playercolor color returns nothing
native GetSpriteColour takes sprite whichSprite returns integer
native SetSpriteColour takes sprite whichSprite, integer colour returns nothing
native SetSpriteAlpha takes sprite whichSprite, integer alpha returns nothing
native SetSpriteVertexColour takes sprite whichSprite, integer red, integer green, integer blue, integer alpha returns nothing
native GetSpriteMatrixScaleX takes sprite whichSprite returns real
native GetSpriteMatrixScaleY takes sprite whichSprite returns real
native GetSpriteMatrixScaleZ takes sprite whichSprite returns real
native SetSpriteMatrixScale takes sprite whichSprite, real x, real y, real z returns nothing
native ResetSpriteMatrix takes sprite whichSprite returns nothing
native SetSpriteOrientationEx takes sprite whichSprite, real yaw, real pitch, real roll, integer eulerOrder returns nothing
native GetSpriteYaw takes sprite whichSprite returns real
native SetSpriteYaw takes sprite whichSprite, real yaw returns nothing
native GetSpriteFacing takes sprite whichSprite returns real
native SetSpriteFacing takes sprite whichSprite, real facing returns nothing
native GetSpritePitch takes sprite whichSprite returns real
native SetSpritePitch takes sprite whichSprite, real pitch returns nothing
native GetSpriteRoll takes sprite whichSprite returns real
native SetSpriteRoll takes sprite whichSprite, real roll returns nothing
native SetSpriteOrientation takes sprite whichSprite, real yaw, real pitch, real roll returns nothing
native GetSpriteMaterialTexture takes sprite whichSprite, integer materialId, integer textureIndex returns string
native SetSpriteMaterialTexture takes sprite whichSprite, string textureName, integer materialId, integer textureIndex returns nothing
native GetSpriteTexture takes sprite whichSprite, integer textureIndex returns string
native SetSpriteTexture takes sprite whichSprite, string textureName, integer textureIndex returns nothing
native SetSpriteReplaceableTexture takes sprite whichSprite, string textureName, integer textureIndex returns nothing
native GetSpriteModel takes sprite whichSprite returns string
native SetSpriteModel takes sprite whichSprite, string modelName returns nothing
native SetSpriteModelEx takes sprite whichSprite, string modelName, integer playerColour returns nothing
native GetSpriteModelObjectX takes sprite whichSprite, string whichObject returns real
native GetSpriteModelObjectY takes sprite whichSprite, string whichObject returns real
native GetSpriteModelObjectZ takes sprite whichSprite, string whichObject returns real
native GetSpriteModelObjectPositionLoc takes sprite whichSprite, string whichObject returns location
native GetSpriteCurrentAnimationId takes sprite whichSprite returns integer
native GetSpriteCurrentAnimationName takes sprite whichSprite returns string
native SetSpriteAnimationWithRarityByIndex takes sprite whichSprite, integer animIndex, raritycontrol rarity returns nothing
native SetSpriteAnimationWithRarity takes sprite whichSprite, string animationName, raritycontrol rarity returns nothing
native SetSpriteAnimationByIndex takes sprite whichSprite, integer animIndex returns nothing
native SetSpriteAnimation takes sprite whichSprite, string animationName returns nothing
native QueueSpriteAnimationByIndex takes sprite whichSprite, integer animIndex returns nothing
native QueueSpriteAnimation takes sprite whichSprite, string animationName returns nothing
native GetSpriteAnimationOffsetPercent takes sprite whichSprite returns real
native SetSpriteAnimationOffsetPercent takes sprite whichSprite, real percent returns nothing
native IsSpriteAnimationFrozen takes sprite whichSprite returns boolean
native SetSpriteAnimationFrozen takes sprite whichSprite, boolean isFreeze returns nothing
native GetWar3ImageSprite takes war3image whichWar3Image returns sprite
native GetWar3ImageSpriteFlag takes war3image whichWar3Image returns spriteflag
native SetWar3ImageSpriteFlag takes war3image whichWar3Image, spriteflag whichDrawFlag, boolean isSet returns nothing
native IsWar3ImageSpriteFlag takes war3image whichWar3Image, spriteflag whichDrawFlag returns boolean
native GetWar3ImageScreenX takes war3image whichWar3Image returns real
native GetWar3ImageScreenY takes war3image whichWar3Image returns real
native SetWar3ImageOrientationEx takes war3image whichWar3Image, real yaw, real pitch, real roll, integer eulerOrder returns nothing
native GetWar3ImageMaterialTexture takes war3image whichWar3Image, integer materialId, integer textureIndex returns string
native SetWar3ImageMaterialTexture takes war3image whichWar3Image, string textureName, integer materialId, integer textureIndex returns nothing
native GetWar3ImageTexture takes war3image whichWar3Image, integer textureIndex returns string
native SetWar3ImageTexture takes war3image whichWar3Image, string textureName, integer textureIndex returns nothing
native SetWar3ImageReplaceableTexture takes war3image whichWar3Image, string textureName, integer textureIndex returns nothing
native GetWar3ImageModelObjectX takes war3image whichWar3Image, string whichObject returns real
native GetWar3ImageModelObjectY takes war3image whichWar3Image, string whichObject returns real
native GetWar3ImageModelObjectZ takes war3image whichWar3Image, string whichObject returns real
native GetWar3ImageModelObjectPositionLoc takes war3image whichWar3Image, string whichObject returns location
native GetSpecialEffectSprite takes effect whichEffect returns sprite
native GetSpecialEffectSpriteFlag takes effect whichEffect returns spriteflag
native SetSpecialEffectSpriteFlag takes effect whichEffect, spriteflag whichDrawFlag, boolean isSet returns nothing
native IsSpecialEffectSpriteFlag takes effect whichEffect, spriteflag whichDrawFlag returns boolean
native GetSpecialEffectScreenX takes effect whichEffect returns real
native GetSpecialEffectScreenY takes effect whichEffect returns real
native SetSpecialEffectOrientationEx takes effect whichEffect, real yaw, real pitch, real roll, integer eulerOrder returns nothing
native GetSpecialEffectMaterialTexture takes effect whichEffect, integer materialId, integer textureIndex returns string
native SetSpecialEffectMaterialTexture takes effect whichEffect, string textureName, integer materialId, integer textureIndex returns nothing
native GetSpecialEffectTexture takes effect whichEffect, integer textureIndex returns string
native SetSpecialEffectTexture takes effect whichEffect, string textureName, integer textureIndex returns nothing
native SetSpecialEffectReplaceableTexture takes effect whichEffect, string textureName, integer textureIndex returns nothing
native GetSpecialEffectModelObjectX takes effect whichEffect, string whichObject returns real
native GetSpecialEffectModelObjectY takes effect whichEffect, string whichObject returns real
native GetSpecialEffectModelObjectZ takes effect whichEffect, string whichObject returns real
native GetSpecialEffectModelObjectPositionLoc takes effect whichEffect, string whichObject returns location
native GetWidgetSprite takes widget whichWidget returns sprite
native GetWidgetSpriteFlag takes widget whichWidget returns spriteflag
native SetWidgetSpriteFlag takes widget whichWidget, spriteflag whichDrawFlag, boolean isSet returns nothing
native IsWidgetSpriteFlag takes widget whichWidget, spriteflag whichDrawFlag returns boolean
native GetWidgetScreenX takes widget whichWidget returns real
native GetWidgetScreenY takes widget whichWidget returns real
native SetWidgetOrientationEx takes widget whichWidget, real yaw, real pitch, real roll, integer eulerOrder returns nothing
native GetWidgetMaterialTexture takes widget whichWidget, integer materialId, integer textureIndex returns string
native SetWidgetMaterialTexture takes widget whichWidget, string textureName, integer materialId, integer textureIndex returns nothing
native GetWidgetTexture takes widget whichWidget, integer textureIndex returns string
native SetWidgetTexture takes widget whichWidget, string textureName, integer textureIndex returns nothing
native SetWidgetReplaceableTexture takes widget whichWidget, string textureName, integer textureIndex returns nothing
native GetWidgetModelObjectX takes widget whichWidget, string whichObject returns real
native GetWidgetModelObjectY takes widget whichWidget, string whichObject returns real
native GetWidgetModelObjectZ takes widget whichWidget, string whichObject returns real
native GetWidgetModelObjectPositionLoc takes widget whichWidget, string whichObject returns location
native GetDestructableSprite takes destructable whichDestructable returns sprite
native GetDestructableSpriteFlag takes destructable whichDestructable returns spriteflag
native SetDestructableSpriteFlag takes destructable whichDestructable, spriteflag whichDrawFlag, boolean isSet returns nothing
native IsDestructableSpriteFlag takes destructable whichDestructable, spriteflag whichDrawFlag returns boolean
native GetDestructableScreenX takes destructable whichDestructable returns real
native GetDestructableScreenY takes destructable whichDestructable returns real
native SetDestructableOrientationEx takes destructable whichDestructable, real yaw, real pitch, real roll, integer eulerOrder returns nothing
native GetDestructableMaterialTexture takes destructable whichDestructable, integer materialId, integer textureIndex returns string
native SetDestructableMaterialTexture takes destructable whichDestructable, string textureName, integer materialId, integer textureIndex returns nothing
native GetDestructableTexture takes destructable whichDestructable, integer textureIndex returns string
native SetDestructableTexture takes destructable whichDestructable, string textureName, integer textureIndex returns nothing
native SetDestructableReplaceableTexture takes destructable whichDestructable, string textureName, integer textureIndex returns nothing
native GetDestructableModelObjectX takes destructable whichDestructable, string whichObject returns real
native GetDestructableModelObjectY takes destructable whichDestructable, string whichObject returns real
native GetDestructableModelObjectZ takes destructable whichDestructable, string whichObject returns real
native GetDestructableModelObjectPositionLoc takes destructable whichDestructable, string whichObject returns location
native GetItemSprite takes item whichItem returns sprite
native GetItemSpriteFlag takes item whichItem returns spriteflag
native SetItemSpriteFlag takes item whichItem, spriteflag whichDrawFlag, boolean isSet returns nothing
native IsItemSpriteFlag takes item whichItem, spriteflag whichDrawFlag returns boolean
native GetItemScreenX takes item whichItem returns real
native GetItemScreenY takes item whichItem returns real
native SetItemOrientationEx takes item whichItem, real yaw, real pitch, real roll, integer eulerOrder returns nothing
native GetItemMaterialTexture takes item whichItem, integer materialId, integer textureIndex returns string
native SetItemMaterialTexture takes item whichItem, string textureName, integer materialId, integer textureIndex returns nothing
native GetItemTexture takes item whichItem, integer textureIndex returns string
native SetItemTexture takes item whichItem, string textureName, integer textureIndex returns nothing
native SetItemReplaceableTexture takes item whichItem, string textureName, integer textureIndex returns nothing
native GetItemModelObjectX takes item whichItem, string whichObject returns real
native GetItemModelObjectY takes item whichItem, string whichObject returns real
native GetItemModelObjectZ takes item whichItem, string whichObject returns real
native GetItemModelObjectPositionLoc takes item whichItem, string whichObject returns location
native GetUnitSprite takes unit whichUnit returns sprite
native GetUnitSpriteFlag takes unit whichUnit returns spriteflag
native SetUnitSpriteFlag takes unit whichUnit, spriteflag whichDrawFlag, boolean isSet returns nothing
native IsUnitSpriteFlag takes unit whichUnit, spriteflag whichDrawFlag returns boolean
native GetUnitMaterialTexture takes unit whichUnit, integer materialId, integer textureIndex returns string
native SetUnitMaterialTexture takes unit whichUnit, string textureName, integer materialId, integer textureIndex returns nothing
native GetUnitTexture takes unit whichUnit, integer textureIndex returns string
native SetUnitTexture takes unit whichUnit, string textureName, integer textureIndex returns nothing
native SetUnitReplaceableTexture takes unit whichUnit, string textureName, integer textureIndex returns nothing
native GetUnitModelObjectX takes unit whichUnit, string whichObject returns real
native GetUnitModelObjectY takes unit whichUnit, string whichObject returns real
native GetUnitModelObjectZ takes unit whichUnit, string whichObject returns real
native GetUnitModelObjectPositionLoc takes unit whichUnit, string whichObject returns location
native SetUnitOrientationEx takes unit whichUnit, real yaw, real pitch, real roll, integer eulerOrder returns nothing
native GetProjectileSprite takes projectile whichProjectile returns sprite
native GetProjectileSpriteFlag takes projectile whichProjectile returns spriteflag
native SetProjectileSpriteFlag takes projectile whichProjectile, spriteflag whichDrawFlag, boolean isSet returns nothing
native IsProjectileSpriteFlag takes projectile whichProjectile, spriteflag whichDrawFlag returns boolean
native GetProjectileScreenX takes projectile whichProjectile returns real
native GetProjectileScreenY takes projectile whichProjectile returns real
native SetProjectileOrientationEx takes projectile whichProjectile, real yaw, real pitch, real roll, integer eulerOrder returns nothing
native GetProjectileMaterialTexture takes projectile whichProjectile, integer materialId, integer textureIndex returns string
native SetProjectileMaterialTexture takes projectile whichProjectile, string textureName, integer materialId, integer textureIndex returns nothing
native GetProjectileTexture takes projectile whichProjectile, integer textureIndex returns string
native SetProjectileTexture takes projectile whichProjectile, string textureName, integer textureIndex returns nothing
native SetProjectileReplaceableTexture takes projectile whichProjectile, string textureName, integer textureIndex returns nothing
native GetProjectileModelObjectX takes projectile whichProjectile, string whichObject returns real
native GetProjectileModelObjectY takes projectile whichProjectile, string whichObject returns real
native GetProjectileModelObjectZ takes projectile whichProjectile, string whichObject returns real
native GetProjectileModelObjectPositionLoc takes projectile whichProjectile, string whichObject returns location
native GetFrameSprite takes framehandle whichFrame returns sprite
native GetFrameSpriteScale takes framehandle whichFrame returns real
native SetFrameSpriteScale takes framehandle whichFrame, real scale returns nothing
native GetFrameSpriteTimeScale takes framehandle whichFrame returns real
native SetFrameSpriteTimeScale takes framehandle whichFrame, real timescale returns nothing
native GetFrameSpritePlayerColour takes framehandle whichFrame returns playercolor
native SetFrameSpritePlayerColour takes framehandle whichFrame, playercolor color returns nothing
native GetFrameSpriteAlpha takes framehandle whichFrame returns integer
native SetFrameSpriteAlpha takes framehandle whichFrame, integer alpha returns nothing
native GetFrameSpriteColour takes framehandle whichFrame returns integer
native SetFrameSpriteColour takes framehandle whichFrame, integer colour returns nothing
native SetFrameSpriteVertexColour takes framehandle whichFrame, integer red, integer green, integer blue, integer alpha returns nothing
native SetFrameSpriteOrientationEx takes framehandle whichFrame, real yaw, real pitch, real roll, integer eulerOrder returns nothing
native GetFrameSpriteYaw takes framehandle whichFrame returns real
native SetFrameSpriteYaw takes framehandle whichFrame, real yaw returns nothing
native GetFrameSpriteFacing takes framehandle whichFrame returns real
native SetFrameSpriteFacing takes framehandle whichFrame, real facing returns nothing
native GetFrameSpritePitch takes framehandle whichFrame returns real
native SetFrameSpritePitch takes framehandle whichFrame, real pitch returns nothing
native GetFrameSpriteRoll takes framehandle whichFrame returns real
native SetFrameSpriteRoll takes framehandle whichFrame, real roll returns nothing
native SetFrameSpriteOrientation takes framehandle whichFrame, real yaw, real pitch, real roll returns nothing
native GetFrameSpriteMatrixScaleX takes framehandle whichFrame returns real
native GetFrameSpriteMatrixScaleY takes framehandle whichFrame returns real
native GetFrameSpriteMatrixScaleZ takes framehandle whichFrame returns real
native SetFrameSpriteMatrixScale takes framehandle whichFrame, real sizeX, real sizeY, real sizeZ returns nothing
native ResetFrameSpriteMatrix takes framehandle whichFrame returns nothing
native GetFrameSpriteMaterialTexture takes framehandle whichFrame, integer materialId, integer textureIndex returns string
native SetFrameSpriteMaterialTexture takes framehandle whichFrame, string textureName, integer materialId, integer textureIndex returns nothing
native GetFrameSpriteTexture takes framehandle whichFrame, integer textureIndex returns string
native SetFrameSpriteTexture takes framehandle whichFrame, string textureName, integer textureIndex returns nothing
native SetFrameSpriteReplaceableTexture takes framehandle whichFrame, string textureName, integer textureIndex returns nothing
native GetFrameSpriteModel takes framehandle whichFrame returns string
native SetFrameSpriteModel takes framehandle whichFrame, string modelName returns nothing
native SetFrameSpriteModelEx takes framehandle whichFrame, string modelName, integer playerColour returns nothing
native GetFrameSpriteCurrentAnimationId takes framehandle whichFrame returns integer
native GetFrameSpriteCurrentAnimationName takes framehandle whichFrame returns string
native SetFrameSpriteAnimationWithRarityByIndex takes framehandle whichFrame, integer animIndex, raritycontrol rarity returns nothing
native SetFrameSpriteAnimationByIndex takes framehandle whichFrame, integer animIndex returns nothing
native QueueFrameSpriteAnimationByIndex takes framehandle whichFrame, integer animIndex returns nothing
native SetFrameSpriteAnimationWithRarity takes framehandle whichFrame, string animationName, raritycontrol rarity returns nothing
native SetFrameSpriteAnimation takes framehandle whichFrame, string animationName returns nothing
native QueueFrameSpriteAnimation takes framehandle whichFrame, string animationName returns nothing
native GetFrameSpriteAnimationOffsetPercent takes framehandle whichFrame returns real
native SetFrameSpriteAnimationOffsetPercent takes framehandle whichFrame, real percent returns nothing
native IsFrameSpriteAnimationFrozen takes framehandle whichFrame returns boolean
native SetFrameSpriteAnimationFrozen takes framehandle whichFrame, boolean isFreeze returns nothing

// UjAPI's: how a unit's shown and to whom, what's under the mouse
// (src/game/unit_looks.rs), a type's fields (src/game/type_fields.rs).
constant native ConvertBonusAttribute takes integer i returns bonusattribute
native SetUnitPointValueByType takes integer unitTypeId, integer newPointValue returns nothing
native HandleToUnit takes handle whichHandle returns unit
native HandleToUnitstate takes handle whichHandle returns unitstate
native HandleToUnitevent takes handle whichHandle returns unitevent
native HandleToUnittype takes handle whichHandle returns unittype
native GetFilterAbility takes nothing returns ability
native GetEnumAbility takes nothing returns ability
native CreateBuff takes integer buffTypeId returns buff
native UnitAddBuff takes unit whichUnit, buff whichBuff returns boolean
native UnitAddBuffEx takes unit whichUnit, buff whichBuff, boolean checkForDuplicates returns boolean
native EnumUnitAbilities takes unit whichUnit, boolexpr whichBoolexpr, code whichCode returns boolean
native GetFilterBuff takes nothing returns buff
native GetEnumBuff takes nothing returns buff
native EnumUnitBuffs takes unit whichUnit, boolexpr whichBoolexpr, code whichCode returns boolean
native GetWidgetUnderCursor takes nothing returns widget
native GetWidgetPortrait takes widget whichWidget returns string
native SetWidgetPortrait takes widget whichWidget, string modelName returns nothing
native GetDestructableUnderCursor takes nothing returns destructable
native GetDestructablePortrait takes destructable whichDestructable returns string
native SetDestructablePortrait takes destructable whichDestructable, string modelName returns nothing
native GetItemUnderCursor takes nothing returns item
native GetItemPortrait takes item whichItem returns string
native SetItemPortrait takes item whichItem, string modelName returns nothing
native GetUnitBaseIntegerFieldById takes integer unitTypeId, unitintegerfield whichField returns integer
native SetUnitBaseIntegerFieldById takes integer unitTypeId, unitintegerfield whichField, integer value returns boolean
native GetUnitBaseBooleanFieldById takes integer unitTypeId, unitbooleanfield whichField returns boolean
native SetUnitBaseBooleanFieldById takes integer unitTypeId, unitbooleanfield whichField, boolean value returns boolean
native GetUnitBaseRealFieldById takes integer unitTypeId, unitrealfield whichField returns real
native SetUnitBaseRealFieldById takes integer unitTypeId, unitrealfield whichField, real value returns boolean
native GetUnitBaseStringFieldById takes integer unitTypeId, unitstringfield whichField returns string
native SetUnitBaseStringFieldById takes integer unitTypeId, unitstringfield whichField, string value returns boolean
native GetUnitBaseWeaponIntegerFieldById takes integer unitTypeId, unitweaponintegerfield whichField, integer index returns integer
native SetUnitBaseWeaponIntegerFieldById takes integer unitTypeId, unitweaponintegerfield whichField, integer index, integer value returns boolean
native GetUnitBaseWeaponBooleanFieldById takes integer unitTypeId, unitweaponbooleanfield whichField, integer index returns boolean
native SetUnitBaseWeaponBooleanFieldById takes integer unitTypeId, unitweaponbooleanfield whichField, integer index, boolean value returns boolean
native GetUnitBaseWeaponRealFieldById takes integer unitTypeId, unitweaponrealfield whichField, integer index returns real
native SetUnitBaseWeaponRealFieldById takes integer unitTypeId, unitweaponrealfield whichField, integer index, real value returns boolean
native GetUnitBaseWeaponStringFieldById takes integer unitTypeId, unitweaponstringfield whichField, integer index returns string
native SetUnitBaseWeaponStringFieldById takes integer unitTypeId, unitweaponstringfield whichField, integer index, string value returns boolean
native GetUnitUnderCursor takes nothing returns unit
native GetUnitImage takes unit whichUnit, integer index returns image
native SetUnitImage takes unit whichUnit, integer index, image whichImage returns nothing
native GetUnitUbersplat takes unit whichUnit returns ubersplat
native SetUnitUbersplat takes unit whichUnit, ubersplat whichUbersplat returns nothing
native UpdateUnitInvisibilityAlpha takes unit whichUnit returns nothing
native IsUnitGhosted takes unit whichUnit returns boolean
native SetUnitGhosted takes unit whichUnit, boolean state, real transitionTime returns nothing
native SetUnitSelectable takes unit whichUnit, boolean selectable returns nothing
native SetUnitTargetable takes unit whichUnit, boolean targetable returns nothing
native IsUnitRevealed takes unit whichUnit returns boolean
native GetUnitRevealedTo takes unit whichUnit returns integer
native RevealUnit takes unit whichUnit, integer playerMask returns nothing
native UnrevealUnit takes unit whichUnit returns nothing
native IsUnitTruesightImmune takes unit whichUnit returns boolean
native SetUnitTruesightImmuneState takes unit whichUnit, boolean state returns nothing
native SetUnitVisibleByPlayer takes unit whichUnit, player whichPlayer, boolean flag returns nothing
native SetUnitDetectableByPlayer takes unit whichUnit, player whichPlayer, boolean flag returns nothing
native GetUnitBonusRealAttribute takes unit whichUnit, bonusattribute whichBonusAttribute, boolean checkFake, integer index returns real
native GetUnitBonusIntegerAttribute takes unit whichUnit, bonusattribute whichBonusAttribute, boolean checkFake, integer index returns integer
native GetUnitPortrait takes unit whichUnit returns string
native SetUnitPortrait takes unit whichUnit, string modelName returns nothing
native IsUnitAutoOrientationEnabled takes unit whichUnit returns boolean
native UnitEnableAutoOrientation takes unit whichUnit, boolean enable returns nothing

globals
    constant originframetype ORIGIN_FRAME_GAME_UI = ConvertOriginFrameType(0)
    constant originframetype ORIGIN_FRAME_COMMAND_BUTTON = ConvertOriginFrameType(1)
    constant originframetype ORIGIN_FRAME_HERO_BAR = ConvertOriginFrameType(2)
    constant originframetype ORIGIN_FRAME_HERO_BUTTON = ConvertOriginFrameType(3)
    constant originframetype ORIGIN_FRAME_HERO_HP_BAR = ConvertOriginFrameType(4)
    constant originframetype ORIGIN_FRAME_HERO_MANA_BAR = ConvertOriginFrameType(5)
    constant originframetype ORIGIN_FRAME_HERO_BUTTON_INDICATOR = ConvertOriginFrameType(6)
    constant originframetype ORIGIN_FRAME_ITEM_BUTTON = ConvertOriginFrameType(7)
    constant originframetype ORIGIN_FRAME_MINIMAP = ConvertOriginFrameType(8)
    constant originframetype ORIGIN_FRAME_MINIMAP_BUTTON = ConvertOriginFrameType(9)
    constant originframetype ORIGIN_FRAME_SYSTEM_BUTTON = ConvertOriginFrameType(10)
    constant originframetype ORIGIN_FRAME_TOOLTIP = ConvertOriginFrameType(11)
    constant originframetype ORIGIN_FRAME_UBERTOOLTIP = ConvertOriginFrameType(12)
    constant originframetype ORIGIN_FRAME_CHAT_MSG = ConvertOriginFrameType(13)
    constant originframetype ORIGIN_FRAME_UNIT_MSG = ConvertOriginFrameType(14)
    constant originframetype ORIGIN_FRAME_TOP_MSG = ConvertOriginFrameType(15)
    constant originframetype ORIGIN_FRAME_PORTRAIT = ConvertOriginFrameType(16)
    constant originframetype ORIGIN_FRAME_WORLD_FRAME = ConvertOriginFrameType(17)
    constant originframetype ORIGIN_FRAME_SIMPLE_UI_PARENT = ConvertOriginFrameType(18)
    constant originframetype ORIGIN_FRAME_PORTRAIT_HP_TEXT = ConvertOriginFrameType(19)
    constant originframetype ORIGIN_FRAME_PORTRAIT_MANA_TEXT = ConvertOriginFrameType(20)
    constant originframetype ORIGIN_FRAME_UNIT_PANEL_BUFF_BAR = ConvertOriginFrameType(21)
    constant originframetype ORIGIN_FRAME_UNIT_PANEL_BUFF_BAR_LABEL = ConvertOriginFrameType(22)
    constant originframetype ORIGIN_FRAME_TIME_OF_DAY_INDICATOR = ConvertOriginFrameType(23)
    constant originframetype ORIGIN_FRAME_INFO_BAR = ConvertOriginFrameType(26)
    constant originframetype ORIGIN_FRAME_COMMAND_BAR = ConvertOriginFrameType(27)
    constant originframetype ORIGIN_FRAME_RESOURCE_BAR = ConvertOriginFrameType(28)
    constant originframetype ORIGIN_FRAME_UPPERBUTTON_BAR = ConvertOriginFrameType(31)
    constant originframetype ORIGIN_FRAME_UPPERBUTTON_BAR_BUTTON = ConvertOriginFrameType(32)
    constant originframetype ORIGIN_FRAME_PEON_BAR = ConvertOriginFrameType(33)
    constant framepointtype FRAMEPOINT_TOPLEFT = ConvertFramePointType(0)
    constant framepointtype FRAMEPOINT_TOP = ConvertFramePointType(1)
    constant framepointtype FRAMEPOINT_TOPRIGHT = ConvertFramePointType(2)
    constant framepointtype FRAMEPOINT_LEFT = ConvertFramePointType(3)
    constant framepointtype FRAMEPOINT_CENTER = ConvertFramePointType(4)
    constant framepointtype FRAMEPOINT_RIGHT = ConvertFramePointType(5)
    constant framepointtype FRAMEPOINT_BOTTOMLEFT = ConvertFramePointType(6)
    constant framepointtype FRAMEPOINT_BOTTOM = ConvertFramePointType(7)
    constant framepointtype FRAMEPOINT_BOTTOMRIGHT = ConvertFramePointType(8)
    constant frameeventtype FRAMEEVENT_CONTROL_CLICK = ConvertFrameEventType(1)
    constant frameeventtype FRAMEEVENT_MOUSE_ENTER = ConvertFrameEventType(2)
    constant frameeventtype FRAMEEVENT_MOUSE_LEAVE = ConvertFrameEventType(3)
    constant frameeventtype FRAMEEVENT_MOUSE_UP = ConvertFrameEventType(4)
    constant frameeventtype FRAMEEVENT_MOUSE_WHEEL = ConvertFrameEventType(6)
    constant frameeventtype FRAMEEVENT_CHECKBOX_CHECKED = ConvertFrameEventType(7)
    constant frameeventtype FRAMEEVENT_CHECKBOX_UNCHECKED = ConvertFrameEventType(8)
    constant frameeventtype FRAMEEVENT_EDITBOX_TEXT_CHANGED = ConvertFrameEventType(9)
    constant frameeventtype FRAMEEVENT_POPUPMENU_ITEM_CHANGED = ConvertFrameEventType(10)
    constant frameeventtype FRAMEEVENT_SLIDER_VALUE_CHANGED = ConvertFrameEventType(13)
    constant frameeventtype FRAMEEVENT_DIALOG_CANCEL = ConvertFrameEventType(14)
    constant frameeventtype FRAMEEVENT_DIALOG_ACCEPT = ConvertFrameEventType(15)
    constant frameeventtype FRAMEEVENT_EDITBOX_ENTER = ConvertFrameEventType(16)
    // UjAPI's.
    constant frameeventtype FRAMEEVENT_MOUSE_DOWN = ConvertFrameEventType(5)
    constant frameeventtype FRAMEEVENT_FRAME_ITEM_CHANGED = ConvertFrameEventType(10)
    constant frameeventtype FRAMEEVENT_CHECKBOX_CHANGED = ConvertFrameEventType(17)
    constant frameeventtype FRAMEEVENT_CONTROL_RELEASE = ConvertFrameEventType(18)
    constant frameeventtype FRAMEEVENT_CONTROL_DRAG = ConvertFrameEventType(19)
    constant textaligntype TEXT_JUSTIFY_TOP = ConvertTextAlignType(0)
    constant textaligntype TEXT_JUSTIFY_MIDDLE = ConvertTextAlignType(1)
    constant textaligntype TEXT_JUSTIFY_BOTTOM = ConvertTextAlignType(2)
    constant textaligntype TEXT_JUSTIFY_LEFT = ConvertTextAlignType(3)
    constant textaligntype TEXT_JUSTIFY_CENTER = ConvertTextAlignType(4)
    constant textaligntype TEXT_JUSTIFY_RIGHT = ConvertTextAlignType(5)
    constant integer FRAME_HOLD_TEXT = 1
    constant integer FRAME_HOLD_TEXTURE = 2
    constant integer FRAME_HOLD_MODEL = 4
    constant integer FRAME_HOLD_POINTS = 8
    constant integer FRAME_HOLD_VISIBLE = 16
    // Reforged's 7: 1.26a has 7 and 8 for ITEM_TYPE_UNKNOWN and ITEM_TYPE_ANY.
    constant itemtype ITEM_TYPE_EQUIPMENT = ConvertItemType(9)
    constant playerunitevent EVENT_PLAYER_UNIT_DAMAGED = ConvertPlayerUnitEvent(308)
    constant playerunitevent EVENT_PLAYER_UNIT_DAMAGING = ConvertPlayerUnitEvent(315)
    constant unitevent EVENT_UNIT_DAMAGING = ConvertUnitEvent(314)
    constant unitevent EVENT_UNIT_EQUIP_ITEM = ConvertUnitEvent(320)
    constant playerunitevent EVENT_PLAYER_UNIT_EQUIP_ITEM = ConvertPlayerUnitEvent(321)
    constant unitevent EVENT_UNIT_UNEQUIP_ITEM = ConvertUnitEvent(322)
    constant playerunitevent EVENT_PLAYER_UNIT_MOVE_ITEM_SLOT = ConvertPlayerUnitEvent(280)
    constant playerunitevent EVENT_PLAYER_UNIT_STACK_ITEM = ConvertPlayerUnitEvent(319)
    constant unitevent EVENT_UNIT_MOVE_ITEM_SLOT = ConvertUnitEvent(297)
    constant unitevent EVENT_UNIT_STACK_ITEM = ConvertUnitEvent(318)
    constant playerunitevent EVENT_PLAYER_UNIT_UNEQUIP_ITEM = ConvertPlayerUnitEvent(323)
    constant playerunitevent EVENT_PLAYER_UNIT_PROJECTILE_LAUNCH = ConvertPlayerUnitEvent(600)
    constant playerunitevent EVENT_PLAYER_UNIT_PROJECTILE_HIT = ConvertPlayerUnitEvent(601)
    constant unitevent EVENT_UNIT_PROJECTILE_LAUNCH = ConvertUnitEvent(610)
    constant unitevent EVENT_UNIT_PROJECTILE_HIT = ConvertUnitEvent(611)
    constant playerunitevent EVENT_PLAYER_UNIT_BUFF_RECEIVED = ConvertPlayerUnitEvent(500)
    constant playerunitevent EVENT_PLAYER_UNIT_BUFF_REFRESHED = ConvertPlayerUnitEvent(501)
    constant playerunitevent EVENT_PLAYER_UNIT_BUFF_ENDED = ConvertPlayerUnitEvent(502)
    constant playerunitevent EVENT_PLAYER_UNIT_BUFF_REMOVED = ConvertPlayerUnitEvent(508)
    constant playerunitevent EVENT_PLAYER_UNIT_BUFF_STOLEN = ConvertPlayerUnitEvent(520)
    constant playerunitevent EVENT_PLAYER_UNIT_ABILITY_BLOCKED = ConvertPlayerUnitEvent(521)
    constant unitevent EVENT_UNIT_BUFF_RECEIVED = ConvertUnitEvent(510)
    constant unitevent EVENT_UNIT_BUFF_REFRESHED = ConvertUnitEvent(511)
    constant unitevent EVENT_UNIT_BUFF_ENDED = ConvertUnitEvent(512)
    constant unitevent EVENT_UNIT_BUFF_REMOVED = ConvertUnitEvent(518)
    constant unitevent EVENT_UNIT_BUFF_STOLEN = ConvertUnitEvent(522)
    constant unitevent EVENT_UNIT_ABILITY_BLOCKED = ConvertUnitEvent(523)
    constant projectiletype PROJECTILE_TYPE_BULLET = ConvertProjectileType(0)
    constant projectiletype PROJECTILE_TYPE_MISSILE = ConvertProjectileType(1)
    constant projectiletype PROJECTILE_TYPE_ARTILLERY = ConvertProjectileType(2)
    constant projectiletype PROJECTILE_TYPE_VISIBLE = ConvertProjectileType(4)
    constant projectiletype PROJECTILE_TYPE_DEAD = ConvertProjectileType(5)
    // Reforged's of its types.
    constant mousebuttontype MOUSE_BUTTON_TYPE_LEFT = ConvertMouseButtonType(1)
    constant mousebuttontype MOUSE_BUTTON_TYPE_MIDDLE = ConvertMouseButtonType(2)
    constant mousebuttontype MOUSE_BUTTON_TYPE_RIGHT = ConvertMouseButtonType(3)
    constant animtype ANIM_TYPE_BIRTH = ConvertAnimType(0)
    constant animtype ANIM_TYPE_DEATH = ConvertAnimType(1)
    constant animtype ANIM_TYPE_DECAY = ConvertAnimType(2)
    constant animtype ANIM_TYPE_DISSIPATE = ConvertAnimType(3)
    constant animtype ANIM_TYPE_STAND = ConvertAnimType(4)
    constant animtype ANIM_TYPE_WALK = ConvertAnimType(5)
    constant animtype ANIM_TYPE_ATTACK = ConvertAnimType(6)
    constant animtype ANIM_TYPE_MORPH = ConvertAnimType(7)
    constant animtype ANIM_TYPE_SLEEP = ConvertAnimType(8)
    constant animtype ANIM_TYPE_SPELL = ConvertAnimType(9)
    constant animtype ANIM_TYPE_PORTRAIT = ConvertAnimType(10)
    constant subanimtype SUBANIM_TYPE_ROOTED = ConvertSubAnimType(11)
    constant subanimtype SUBANIM_TYPE_ALTERNATE_EX = ConvertSubAnimType(12)
    constant subanimtype SUBANIM_TYPE_LOOPING = ConvertSubAnimType(13)
    constant subanimtype SUBANIM_TYPE_SLAM = ConvertSubAnimType(14)
    constant subanimtype SUBANIM_TYPE_THROW = ConvertSubAnimType(15)
    constant subanimtype SUBANIM_TYPE_SPIKED = ConvertSubAnimType(16)
    constant subanimtype SUBANIM_TYPE_FAST = ConvertSubAnimType(17)
    constant subanimtype SUBANIM_TYPE_SPIN = ConvertSubAnimType(18)
    constant subanimtype SUBANIM_TYPE_READY = ConvertSubAnimType(19)
    constant subanimtype SUBANIM_TYPE_CHANNEL = ConvertSubAnimType(20)
    constant subanimtype SUBANIM_TYPE_DEFEND = ConvertSubAnimType(21)
    constant subanimtype SUBANIM_TYPE_VICTORY = ConvertSubAnimType(22)
    constant subanimtype SUBANIM_TYPE_TURN = ConvertSubAnimType(23)
    constant subanimtype SUBANIM_TYPE_LEFT = ConvertSubAnimType(24)
    constant subanimtype SUBANIM_TYPE_RIGHT = ConvertSubAnimType(25)
    constant subanimtype SUBANIM_TYPE_FIRE = ConvertSubAnimType(26)
    constant subanimtype SUBANIM_TYPE_FLESH = ConvertSubAnimType(27)
    constant subanimtype SUBANIM_TYPE_HIT = ConvertSubAnimType(28)
    constant subanimtype SUBANIM_TYPE_WOUNDED = ConvertSubAnimType(29)
    constant subanimtype SUBANIM_TYPE_LIGHT = ConvertSubAnimType(30)
    constant subanimtype SUBANIM_TYPE_MODERATE = ConvertSubAnimType(31)
    constant subanimtype SUBANIM_TYPE_SEVERE = ConvertSubAnimType(32)
    constant subanimtype SUBANIM_TYPE_CRITICAL = ConvertSubAnimType(33)
    constant subanimtype SUBANIM_TYPE_COMPLETE = ConvertSubAnimType(34)
    constant subanimtype SUBANIM_TYPE_GOLD = ConvertSubAnimType(35)
    constant subanimtype SUBANIM_TYPE_LUMBER = ConvertSubAnimType(36)
    constant subanimtype SUBANIM_TYPE_WORK = ConvertSubAnimType(37)
    constant subanimtype SUBANIM_TYPE_TALK = ConvertSubAnimType(38)
    constant subanimtype SUBANIM_TYPE_FIRST = ConvertSubAnimType(39)
    constant subanimtype SUBANIM_TYPE_SECOND = ConvertSubAnimType(40)
    constant subanimtype SUBANIM_TYPE_THIRD = ConvertSubAnimType(41)
    constant subanimtype SUBANIM_TYPE_FOURTH = ConvertSubAnimType(42)
    constant subanimtype SUBANIM_TYPE_FIFTH = ConvertSubAnimType(43)
    constant subanimtype SUBANIM_TYPE_ONE = ConvertSubAnimType(44)
    constant subanimtype SUBANIM_TYPE_TWO = ConvertSubAnimType(45)
    constant subanimtype SUBANIM_TYPE_THREE = ConvertSubAnimType(46)
    constant subanimtype SUBANIM_TYPE_FOUR = ConvertSubAnimType(47)
    constant subanimtype SUBANIM_TYPE_FIVE = ConvertSubAnimType(48)
    constant subanimtype SUBANIM_TYPE_SMALL = ConvertSubAnimType(49)
    constant subanimtype SUBANIM_TYPE_MEDIUM = ConvertSubAnimType(50)
    constant subanimtype SUBANIM_TYPE_LARGE = ConvertSubAnimType(51)
    constant subanimtype SUBANIM_TYPE_UPGRADE = ConvertSubAnimType(52)
    constant subanimtype SUBANIM_TYPE_DRAIN = ConvertSubAnimType(53)
    constant subanimtype SUBANIM_TYPE_FILL = ConvertSubAnimType(54)
    constant subanimtype SUBANIM_TYPE_CHAINLIGHTNING = ConvertSubAnimType(55)
    constant subanimtype SUBANIM_TYPE_EATTREE = ConvertSubAnimType(56)
    constant subanimtype SUBANIM_TYPE_PUKE = ConvertSubAnimType(57)
    constant subanimtype SUBANIM_TYPE_FLAIL = ConvertSubAnimType(58)
    constant subanimtype SUBANIM_TYPE_OFF = ConvertSubAnimType(59)
    constant subanimtype SUBANIM_TYPE_SWIM = ConvertSubAnimType(60)
    constant subanimtype SUBANIM_TYPE_ENTANGLE = ConvertSubAnimType(61)
    constant subanimtype SUBANIM_TYPE_BERSERK = ConvertSubAnimType(62)
    constant fogstyle FOG_STYLE_LINEAR = ConvertFogStyle(0)
    constant fogstyle FOG_STYLE_EXP = ConvertFogStyle(1)
    constant fogstyle FOG_STYLE_EXP2 = ConvertFogStyle(2)
    constant fogstyle FOG_STYLE_HEIGHT = ConvertFogStyle(3)
    constant fogstyle FOG_STYLE_NEW_EXP = ConvertFogStyle(4)
    constant fogstyle FOG_STYLE_NEW_EXP_2 = ConvertFogStyle(5)
    constant equipmentType EQUIPMENT_TYPE_NONE = ConvertEquipmentType(0)
    constant equipmentType EQUIPMENT_TYPE_HEAD = ConvertEquipmentType(1)
    constant equipmentType EQUIPMENT_TYPE_CHEST = ConvertEquipmentType(2)
    constant equipmentType EQUIPMENT_TYPE_GLOVES = ConvertEquipmentType(3)
    constant equipmentType EQUIPMENT_TYPE_BOOTS = ConvertEquipmentType(4)
    constant equipmentType EQUIPMENT_TYPE_RING = ConvertEquipmentType(5)
    constant equipmentType EQUIPMENT_TYPE_PRIMARY = ConvertEquipmentType(6)
    constant equipmentType EQUIPMENT_TYPE_OFFHAND = ConvertEquipmentType(7)
    constant equipmentType EQUIPMENT_TYPE_TRINKET = ConvertEquipmentType(8)
    constant equipmentType EQUIPMENT_TYPE_ANY = ConvertEquipmentType(9)
    constant itemTag ITEMTAG_TYPE_UNDEFINED = ConvertItemTag(0)
    constant itemTag ITEMTAG_TYPE_DROPPABLE = ConvertItemTag(1)
    constant itemTag ITEMTAG_TYPE_QUESTREWARD = ConvertItemTag(2)
    constant itemTag ITEMTAG_TYPE_BOSSDROP = ConvertItemTag(3)
    constant itemTag ITEMTAG_TYPE_SECRET = ConvertItemTag(4)
    constant itemTag ITEMTAG_TYPE_PUZZLE = ConvertItemTag(5)
    constant itemTag ITEMTAG_TYPE_WORLD = ConvertItemTag(6)
    constant itemTag ITEMTAG_TYPE_SHOP = ConvertItemTag(7)
    constant itemTag ITEMTAG_TYPE_ANY = ConvertItemTag(8)
    constant loadoutslot EQUIPMENT_LOADOUT_SLOT_HEAD = ConvertLoadoutSlot(0)
    constant loadoutslot EQUIPMENT_LOADOUT_SLOT_CHEST = ConvertLoadoutSlot(1)
    constant loadoutslot EQUIPMENT_LOADOUT_SLOT_GLOVES = ConvertLoadoutSlot(2)
    constant loadoutslot EQUIPMENT_LOADOUT_SLOT_BOOTS = ConvertLoadoutSlot(3)
    constant loadoutslot EQUIPMENT_LOADOUT_SLOT_RING = ConvertLoadoutSlot(4)
    constant loadoutslot EQUIPMENT_LOADOUT_SLOT_RINGALT = ConvertLoadoutSlot(5)
    constant loadoutslot EQUIPMENT_LOADOUT_SLOT_PRIMARY = ConvertLoadoutSlot(6)
    constant loadoutslot EQUIPMENT_LOADOUT_SLOT_OFFHAND = ConvertLoadoutSlot(7)
    constant loadoutslot EQUIPMENT_LOADOUT_SLOT_TRINKET = ConvertLoadoutSlot(8)
    constant oskeytype OSKEY_BACKSPACE = ConvertOsKeyType($08)
    constant oskeytype OSKEY_TAB = ConvertOsKeyType($09)
    constant oskeytype OSKEY_CLEAR = ConvertOsKeyType($0C)
    constant oskeytype OSKEY_RETURN = ConvertOsKeyType($0D)
    constant oskeytype OSKEY_SHIFT = ConvertOsKeyType($10)
    constant oskeytype OSKEY_CONTROL = ConvertOsKeyType($11)
    constant oskeytype OSKEY_ALT = ConvertOsKeyType($12)
    constant oskeytype OSKEY_PAUSE = ConvertOsKeyType($13)
    constant oskeytype OSKEY_CAPSLOCK = ConvertOsKeyType($14)
    constant oskeytype OSKEY_KANA = ConvertOsKeyType($15)
    constant oskeytype OSKEY_HANGUL = ConvertOsKeyType($15)
    constant oskeytype OSKEY_JUNJA = ConvertOsKeyType($17)
    constant oskeytype OSKEY_FINAL = ConvertOsKeyType($18)
    constant oskeytype OSKEY_HANJA = ConvertOsKeyType($19)
    constant oskeytype OSKEY_KANJI = ConvertOsKeyType($19)
    constant oskeytype OSKEY_ESCAPE = ConvertOsKeyType($1B)
    constant oskeytype OSKEY_CONVERT = ConvertOsKeyType($1C)
    constant oskeytype OSKEY_NONCONVERT = ConvertOsKeyType($1D)
    constant oskeytype OSKEY_ACCEPT = ConvertOsKeyType($1E)
    constant oskeytype OSKEY_MODECHANGE = ConvertOsKeyType($1F)
    constant oskeytype OSKEY_SPACE = ConvertOsKeyType($20)
    constant oskeytype OSKEY_PAGEUP = ConvertOsKeyType($21)
    constant oskeytype OSKEY_PAGEDOWN = ConvertOsKeyType($22)
    constant oskeytype OSKEY_END = ConvertOsKeyType($23)
    constant oskeytype OSKEY_HOME = ConvertOsKeyType($24)
    constant oskeytype OSKEY_LEFT = ConvertOsKeyType($25)
    constant oskeytype OSKEY_UP = ConvertOsKeyType($26)
    constant oskeytype OSKEY_RIGHT = ConvertOsKeyType($27)
    constant oskeytype OSKEY_DOWN = ConvertOsKeyType($28)
    constant oskeytype OSKEY_SELECT = ConvertOsKeyType($29)
    constant oskeytype OSKEY_PRINT = ConvertOsKeyType($2A)
    constant oskeytype OSKEY_EXECUTE = ConvertOsKeyType($2B)
    constant oskeytype OSKEY_PRINTSCREEN = ConvertOsKeyType($2C)
    constant oskeytype OSKEY_INSERT = ConvertOsKeyType($2D)
    constant oskeytype OSKEY_DELETE = ConvertOsKeyType($2E)
    constant oskeytype OSKEY_HELP = ConvertOsKeyType($2F)
    constant oskeytype OSKEY_0 = ConvertOsKeyType($30)
    constant oskeytype OSKEY_1 = ConvertOsKeyType($31)
    constant oskeytype OSKEY_2 = ConvertOsKeyType($32)
    constant oskeytype OSKEY_3 = ConvertOsKeyType($33)
    constant oskeytype OSKEY_4 = ConvertOsKeyType($34)
    constant oskeytype OSKEY_5 = ConvertOsKeyType($35)
    constant oskeytype OSKEY_6 = ConvertOsKeyType($36)
    constant oskeytype OSKEY_7 = ConvertOsKeyType($37)
    constant oskeytype OSKEY_8 = ConvertOsKeyType($38)
    constant oskeytype OSKEY_9 = ConvertOsKeyType($39)
    constant oskeytype OSKEY_A = ConvertOsKeyType($41)
    constant oskeytype OSKEY_B = ConvertOsKeyType($42)
    constant oskeytype OSKEY_C = ConvertOsKeyType($43)
    constant oskeytype OSKEY_D = ConvertOsKeyType($44)
    constant oskeytype OSKEY_E = ConvertOsKeyType($45)
    constant oskeytype OSKEY_F = ConvertOsKeyType($46)
    constant oskeytype OSKEY_G = ConvertOsKeyType($47)
    constant oskeytype OSKEY_H = ConvertOsKeyType($48)
    constant oskeytype OSKEY_I = ConvertOsKeyType($49)
    constant oskeytype OSKEY_J = ConvertOsKeyType($4A)
    constant oskeytype OSKEY_K = ConvertOsKeyType($4B)
    constant oskeytype OSKEY_L = ConvertOsKeyType($4C)
    constant oskeytype OSKEY_M = ConvertOsKeyType($4D)
    constant oskeytype OSKEY_N = ConvertOsKeyType($4E)
    constant oskeytype OSKEY_O = ConvertOsKeyType($4F)
    constant oskeytype OSKEY_P = ConvertOsKeyType($50)
    constant oskeytype OSKEY_Q = ConvertOsKeyType($51)
    constant oskeytype OSKEY_R = ConvertOsKeyType($52)
    constant oskeytype OSKEY_S = ConvertOsKeyType($53)
    constant oskeytype OSKEY_T = ConvertOsKeyType($54)
    constant oskeytype OSKEY_U = ConvertOsKeyType($55)
    constant oskeytype OSKEY_V = ConvertOsKeyType($56)
    constant oskeytype OSKEY_W = ConvertOsKeyType($57)
    constant oskeytype OSKEY_X = ConvertOsKeyType($58)
    constant oskeytype OSKEY_Y = ConvertOsKeyType($59)
    constant oskeytype OSKEY_Z = ConvertOsKeyType($5A)
    constant oskeytype OSKEY_LMETA = ConvertOsKeyType($5B)
    constant oskeytype OSKEY_RMETA = ConvertOsKeyType($5C)
    constant oskeytype OSKEY_APPS = ConvertOsKeyType($5D)
    constant oskeytype OSKEY_SLEEP = ConvertOsKeyType($5F)
    constant oskeytype OSKEY_NUMPAD0 = ConvertOsKeyType($60)
    constant oskeytype OSKEY_NUMPAD1 = ConvertOsKeyType($61)
    constant oskeytype OSKEY_NUMPAD2 = ConvertOsKeyType($62)
    constant oskeytype OSKEY_NUMPAD3 = ConvertOsKeyType($63)
    constant oskeytype OSKEY_NUMPAD4 = ConvertOsKeyType($64)
    constant oskeytype OSKEY_NUMPAD5 = ConvertOsKeyType($65)
    constant oskeytype OSKEY_NUMPAD6 = ConvertOsKeyType($66)
    constant oskeytype OSKEY_NUMPAD7 = ConvertOsKeyType($67)
    constant oskeytype OSKEY_NUMPAD8 = ConvertOsKeyType($68)
    constant oskeytype OSKEY_NUMPAD9 = ConvertOsKeyType($69)
    constant oskeytype OSKEY_MULTIPLY = ConvertOsKeyType($6A)
    constant oskeytype OSKEY_ADD = ConvertOsKeyType($6B)
    constant oskeytype OSKEY_SEPARATOR = ConvertOsKeyType($6C)
    constant oskeytype OSKEY_SUBTRACT = ConvertOsKeyType($6D)
    constant oskeytype OSKEY_DECIMAL = ConvertOsKeyType($6E)
    constant oskeytype OSKEY_DIVIDE = ConvertOsKeyType($6F)
    constant oskeytype OSKEY_F1 = ConvertOsKeyType($70)
    constant oskeytype OSKEY_F2 = ConvertOsKeyType($71)
    constant oskeytype OSKEY_F3 = ConvertOsKeyType($72)
    constant oskeytype OSKEY_F4 = ConvertOsKeyType($73)
    constant oskeytype OSKEY_F5 = ConvertOsKeyType($74)
    constant oskeytype OSKEY_F6 = ConvertOsKeyType($75)
    constant oskeytype OSKEY_F7 = ConvertOsKeyType($76)
    constant oskeytype OSKEY_F8 = ConvertOsKeyType($77)
    constant oskeytype OSKEY_F9 = ConvertOsKeyType($78)
    constant oskeytype OSKEY_F10 = ConvertOsKeyType($79)
    constant oskeytype OSKEY_F11 = ConvertOsKeyType($7A)
    constant oskeytype OSKEY_F12 = ConvertOsKeyType($7B)
    constant oskeytype OSKEY_F13 = ConvertOsKeyType($7C)
    constant oskeytype OSKEY_F14 = ConvertOsKeyType($7D)
    constant oskeytype OSKEY_F15 = ConvertOsKeyType($7E)
    constant oskeytype OSKEY_F16 = ConvertOsKeyType($7F)
    constant oskeytype OSKEY_F17 = ConvertOsKeyType($80)
    constant oskeytype OSKEY_F18 = ConvertOsKeyType($81)
    constant oskeytype OSKEY_F19 = ConvertOsKeyType($82)
    constant oskeytype OSKEY_F20 = ConvertOsKeyType($83)
    constant oskeytype OSKEY_F21 = ConvertOsKeyType($84)
    constant oskeytype OSKEY_F22 = ConvertOsKeyType($85)
    constant oskeytype OSKEY_F23 = ConvertOsKeyType($86)
    constant oskeytype OSKEY_F24 = ConvertOsKeyType($87)
    constant oskeytype OSKEY_NUMLOCK = ConvertOsKeyType($90)
    constant oskeytype OSKEY_SCROLLLOCK = ConvertOsKeyType($91)
    constant oskeytype OSKEY_OEM_NEC_EQUAL = ConvertOsKeyType($92)
    constant oskeytype OSKEY_OEM_FJ_JISHO = ConvertOsKeyType($92)
    constant oskeytype OSKEY_OEM_FJ_MASSHOU = ConvertOsKeyType($93)
    constant oskeytype OSKEY_OEM_FJ_TOUROKU = ConvertOsKeyType($94)
    constant oskeytype OSKEY_OEM_FJ_LOYA = ConvertOsKeyType($95)
    constant oskeytype OSKEY_OEM_FJ_ROYA = ConvertOsKeyType($96)
    constant oskeytype OSKEY_LSHIFT = ConvertOsKeyType($A0)
    constant oskeytype OSKEY_RSHIFT = ConvertOsKeyType($A1)
    constant oskeytype OSKEY_LCONTROL = ConvertOsKeyType($A2)
    constant oskeytype OSKEY_RCONTROL = ConvertOsKeyType($A3)
    constant oskeytype OSKEY_LALT = ConvertOsKeyType($A4)
    constant oskeytype OSKEY_RALT = ConvertOsKeyType($A5)
    constant oskeytype OSKEY_BROWSER_BACK = ConvertOsKeyType($A6)
    constant oskeytype OSKEY_BROWSER_FORWARD = ConvertOsKeyType($A7)
    constant oskeytype OSKEY_BROWSER_REFRESH = ConvertOsKeyType($A8)
    constant oskeytype OSKEY_BROWSER_STOP = ConvertOsKeyType($A9)
    constant oskeytype OSKEY_BROWSER_SEARCH = ConvertOsKeyType($AA)
    constant oskeytype OSKEY_BROWSER_FAVORITES = ConvertOsKeyType($AB)
    constant oskeytype OSKEY_BROWSER_HOME = ConvertOsKeyType($AC)
    constant oskeytype OSKEY_VOLUME_MUTE = ConvertOsKeyType($AD)
    constant oskeytype OSKEY_VOLUME_DOWN = ConvertOsKeyType($AE)
    constant oskeytype OSKEY_VOLUME_UP = ConvertOsKeyType($AF)
    constant oskeytype OSKEY_MEDIA_NEXT_TRACK = ConvertOsKeyType($B0)
    constant oskeytype OSKEY_MEDIA_PREV_TRACK = ConvertOsKeyType($B1)
    constant oskeytype OSKEY_MEDIA_STOP = ConvertOsKeyType($B2)
    constant oskeytype OSKEY_MEDIA_PLAY_PAUSE = ConvertOsKeyType($B3)
    constant oskeytype OSKEY_LAUNCH_MAIL = ConvertOsKeyType($B4)
    constant oskeytype OSKEY_LAUNCH_MEDIA_SELECT = ConvertOsKeyType($B5)
    constant oskeytype OSKEY_LAUNCH_APP1 = ConvertOsKeyType($B6)
    constant oskeytype OSKEY_LAUNCH_APP2 = ConvertOsKeyType($B7)
    constant oskeytype OSKEY_OEM_1 = ConvertOsKeyType($BA)
    constant oskeytype OSKEY_OEM_PLUS = ConvertOsKeyType($BB)
    constant oskeytype OSKEY_OEM_COMMA = ConvertOsKeyType($BC)
    constant oskeytype OSKEY_OEM_MINUS = ConvertOsKeyType($BD)
    constant oskeytype OSKEY_OEM_PERIOD = ConvertOsKeyType($BE)
    constant oskeytype OSKEY_OEM_2 = ConvertOsKeyType($BF)
    constant oskeytype OSKEY_OEM_3 = ConvertOsKeyType($C0)
    constant oskeytype OSKEY_OEM_4 = ConvertOsKeyType($DB)
    constant oskeytype OSKEY_OEM_5 = ConvertOsKeyType($DC)
    constant oskeytype OSKEY_OEM_6 = ConvertOsKeyType($DD)
    constant oskeytype OSKEY_OEM_7 = ConvertOsKeyType($DE)
    constant oskeytype OSKEY_OEM_8 = ConvertOsKeyType($DF)
    constant oskeytype OSKEY_OEM_AX = ConvertOsKeyType($E1)
    constant oskeytype OSKEY_OEM_102 = ConvertOsKeyType($E2)
    constant oskeytype OSKEY_ICO_HELP = ConvertOsKeyType($E3)
    constant oskeytype OSKEY_ICO_00 = ConvertOsKeyType($E4)
    constant oskeytype OSKEY_PROCESSKEY = ConvertOsKeyType($E5)
    constant oskeytype OSKEY_ICO_CLEAR = ConvertOsKeyType($E6)
    constant oskeytype OSKEY_PACKET = ConvertOsKeyType($E7)
    constant oskeytype OSKEY_OEM_RESET = ConvertOsKeyType($E9)
    constant oskeytype OSKEY_OEM_JUMP = ConvertOsKeyType($EA)
    constant oskeytype OSKEY_OEM_PA1 = ConvertOsKeyType($EB)
    constant oskeytype OSKEY_OEM_PA2 = ConvertOsKeyType($EC)
    constant oskeytype OSKEY_OEM_PA3 = ConvertOsKeyType($ED)
    constant oskeytype OSKEY_OEM_WSCTRL = ConvertOsKeyType($EE)
    constant oskeytype OSKEY_OEM_CUSEL = ConvertOsKeyType($EF)
    constant oskeytype OSKEY_OEM_ATTN = ConvertOsKeyType($F0)
    constant oskeytype OSKEY_OEM_FINISH = ConvertOsKeyType($F1)
    constant oskeytype OSKEY_OEM_COPY = ConvertOsKeyType($F2)
    constant oskeytype OSKEY_OEM_AUTO = ConvertOsKeyType($F3)
    constant oskeytype OSKEY_OEM_ENLW = ConvertOsKeyType($F4)
    constant oskeytype OSKEY_OEM_BACKTAB = ConvertOsKeyType($F5)
    constant oskeytype OSKEY_ATTN = ConvertOsKeyType($F6)
    constant oskeytype OSKEY_CRSEL = ConvertOsKeyType($F7)
    constant oskeytype OSKEY_EXSEL = ConvertOsKeyType($F8)
    constant oskeytype OSKEY_EREOF = ConvertOsKeyType($F9)
    constant oskeytype OSKEY_PLAY = ConvertOsKeyType($FA)
    constant oskeytype OSKEY_ZOOM = ConvertOsKeyType($FB)
    constant oskeytype OSKEY_NONAME = ConvertOsKeyType($FC)
    constant oskeytype OSKEY_PA1 = ConvertOsKeyType($FD)
    constant oskeytype OSKEY_OEM_CLEAR = ConvertOsKeyType($FE)
    constant integer METAKEY_NONE = 0
    constant integer METAKEY_SHIFT = 1
    constant integer METAKEY_CTRL = 2
    constant integer METAKEY_ALT = 4
    constant integer METAKEY_WINKEYS = 8
    constant abilityintegerfield ABILITY_IF_BUTTON_POSITION_NORMAL_X = ConvertAbilityIntegerField('abpx')
    constant abilityintegerfield ABILITY_IF_BUTTON_POSITION_NORMAL_Y = ConvertAbilityIntegerField('abpy')
    constant abilityintegerfield ABILITY_IF_BUTTON_POSITION_ACTIVATED_X = ConvertAbilityIntegerField('aubx')
    constant abilityintegerfield ABILITY_IF_BUTTON_POSITION_ACTIVATED_Y = ConvertAbilityIntegerField('auby')
    constant abilityintegerfield ABILITY_IF_BUTTON_POSITION_RESEARCH_X = ConvertAbilityIntegerField('arpx')
    constant abilityintegerfield ABILITY_IF_BUTTON_POSITION_RESEARCH_Y = ConvertAbilityIntegerField('arpy')
    constant abilityintegerfield ABILITY_IF_MISSILE_SPEED = ConvertAbilityIntegerField('amsp')
    constant abilityintegerfield ABILITY_IF_TARGET_ATTACHMENTS = ConvertAbilityIntegerField('atac')
    constant abilityintegerfield ABILITY_IF_CASTER_ATTACHMENTS = ConvertAbilityIntegerField('acac')
    constant abilityintegerfield ABILITY_IF_PRIORITY = ConvertAbilityIntegerField('apri')
    constant abilityintegerfield ABILITY_IF_LEVELS = ConvertAbilityIntegerField('alev')
    constant abilityintegerfield ABILITY_IF_REQUIRED_LEVEL = ConvertAbilityIntegerField('arlv')
    constant abilityintegerfield ABILITY_IF_LEVEL_SKIP_REQUIREMENT = ConvertAbilityIntegerField('alsk')
    constant abilitybooleanfield ABILITY_BF_HERO_ABILITY = ConvertAbilityBooleanField('aher')
    constant abilitybooleanfield ABILITY_BF_ITEM_ABILITY = ConvertAbilityBooleanField('aite')
    constant abilitybooleanfield ABILITY_BF_CHECK_DEPENDENCIES = ConvertAbilityBooleanField('achd')
    constant abilityrealfield ABILITY_RF_ARF_MISSILE_ARC = ConvertAbilityRealField('amac')
    constant abilitystringfield ABILITY_SF_NAME = ConvertAbilityStringField('anam')
    constant abilitystringfield ABILITY_SF_ICON_ACTIVATED = ConvertAbilityStringField('auar')
    constant abilitystringfield ABILITY_SF_ICON_RESEARCH = ConvertAbilityStringField('arar')
    constant abilitystringfield ABILITY_SF_EFFECT_SOUND = ConvertAbilityStringField('aefs')
    constant abilitystringfield ABILITY_SF_EFFECT_SOUND_LOOPING = ConvertAbilityStringField('aefl')
    constant abilityintegerlevelfield ABILITY_ILF_MANA_COST = ConvertAbilityIntegerLevelField('amcs')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_WAVES = ConvertAbilityIntegerLevelField('Hbz1')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_SHARDS = ConvertAbilityIntegerLevelField('Hbz3')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_UNITS_TELEPORTED = ConvertAbilityIntegerLevelField('Hmt1')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMONED_UNIT_COUNT_HWE2 = ConvertAbilityIntegerLevelField('Hwe2')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_IMAGES = ConvertAbilityIntegerLevelField('Omi1')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_CORPSES_RAISED_UAN1 = ConvertAbilityIntegerLevelField('Uan1')
    constant abilityintegerlevelfield ABILITY_ILF_MORPHING_FLAGS = ConvertAbilityIntegerLevelField('Eme2')
    constant abilityintegerlevelfield ABILITY_ILF_STRENGTH_BONUS_NRG5 = ConvertAbilityIntegerLevelField('Nrg5')
    constant abilityintegerlevelfield ABILITY_ILF_DEFENSE_BONUS_NRG6 = ConvertAbilityIntegerLevelField('Nrg6')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_TARGETS_HIT = ConvertAbilityIntegerLevelField('Ocl2')
    constant abilityintegerlevelfield ABILITY_ILF_DETECTION_TYPE_OFS1 = ConvertAbilityIntegerLevelField('Ofs1')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_SUMMONED_UNITS_OSF2 = ConvertAbilityIntegerLevelField('Osf2')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_SUMMONED_UNITS_EFN1 = ConvertAbilityIntegerLevelField('Efn1')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_CORPSES_RAISED_HRE1 = ConvertAbilityIntegerLevelField('Hre1')
    constant abilityintegerlevelfield ABILITY_ILF_STACK_FLAGS = ConvertAbilityIntegerLevelField('Hca4')
    constant abilityintegerlevelfield ABILITY_ILF_MINIMUM_NUMBER_OF_UNITS = ConvertAbilityIntegerLevelField('Ndp2')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_NUMBER_OF_UNITS_NDP3 = ConvertAbilityIntegerLevelField('Ndp3')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_UNITS_CREATED_NRC2 = ConvertAbilityIntegerLevelField('Nrc2')
    constant abilityintegerlevelfield ABILITY_ILF_SHIELD_LIFE = ConvertAbilityIntegerLevelField('Ams3')
    constant abilityintegerlevelfield ABILITY_ILF_MANA_LOSS_AMS4 = ConvertAbilityIntegerLevelField('Ams4')
    constant abilityintegerlevelfield ABILITY_ILF_GOLD_PER_INTERVAL_BGM1 = ConvertAbilityIntegerLevelField('Bgm1')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_NUMBER_OF_MINERS = ConvertAbilityIntegerLevelField('Bgm3')
    constant abilityintegerlevelfield ABILITY_ILF_CARGO_CAPACITY = ConvertAbilityIntegerLevelField('Car1')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_CREEP_LEVEL_DEV3 = ConvertAbilityIntegerLevelField('Dev3')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_CREEP_LEVEL_DEV1 = ConvertAbilityIntegerLevelField('Dev1')
    constant abilityintegerlevelfield ABILITY_ILF_GOLD_PER_INTERVAL_EGM1 = ConvertAbilityIntegerLevelField('Egm1')
    constant abilityintegerlevelfield ABILITY_ILF_DEFENSE_REDUCTION = ConvertAbilityIntegerLevelField('Fae1')
    constant abilityintegerlevelfield ABILITY_ILF_DETECTION_TYPE_FLA1 = ConvertAbilityIntegerLevelField('Fla1')
    constant abilityintegerlevelfield ABILITY_ILF_FLARE_COUNT = ConvertAbilityIntegerLevelField('Fla3')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_GOLD = ConvertAbilityIntegerLevelField('Gld1')
    constant abilityintegerlevelfield ABILITY_ILF_MINING_CAPACITY = ConvertAbilityIntegerLevelField('Gld3')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_NUMBER_OF_CORPSES_GYD1 = ConvertAbilityIntegerLevelField('Gyd1')
    constant abilityintegerlevelfield ABILITY_ILF_DAMAGE_TO_TREE = ConvertAbilityIntegerLevelField('Har1')
    constant abilityintegerlevelfield ABILITY_ILF_LUMBER_CAPACITY = ConvertAbilityIntegerLevelField('Har2')
    constant abilityintegerlevelfield ABILITY_ILF_GOLD_CAPACITY = ConvertAbilityIntegerLevelField('Har3')
    constant abilityintegerlevelfield ABILITY_ILF_DEFENSE_INCREASE_INF2 = ConvertAbilityIntegerLevelField('Inf2')
    constant abilityintegerlevelfield ABILITY_ILF_INTERACTION_TYPE = ConvertAbilityIntegerLevelField('Neu2')
    constant abilityintegerlevelfield ABILITY_ILF_GOLD_COST_NDT1 = ConvertAbilityIntegerLevelField('Ndt1')
    constant abilityintegerlevelfield ABILITY_ILF_LUMBER_COST_NDT2 = ConvertAbilityIntegerLevelField('Ndt2')
    constant abilityintegerlevelfield ABILITY_ILF_DETECTION_TYPE_NDT3 = ConvertAbilityIntegerLevelField('Ndt3')
    constant abilityintegerlevelfield ABILITY_ILF_STACKING_TYPE_POI4 = ConvertAbilityIntegerLevelField('Poi4')
    constant abilityintegerlevelfield ABILITY_ILF_STACKING_TYPE_POA5 = ConvertAbilityIntegerLevelField('Poa5')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_CREEP_LEVEL_PLY1 = ConvertAbilityIntegerLevelField('Ply1')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_CREEP_LEVEL_POS1 = ConvertAbilityIntegerLevelField('Pos1')
    constant abilityintegerlevelfield ABILITY_ILF_MOVEMENT_UPDATE_FREQUENCY_PRG1 = ConvertAbilityIntegerLevelField('Prg1')
    constant abilityintegerlevelfield ABILITY_ILF_ATTACK_UPDATE_FREQUENCY_PRG2 = ConvertAbilityIntegerLevelField('Prg2')
    constant abilityintegerlevelfield ABILITY_ILF_MANA_LOSS_PRG6 = ConvertAbilityIntegerLevelField('Prg6')
    constant abilityintegerlevelfield ABILITY_ILF_UNITS_SUMMONED_TYPE_ONE = ConvertAbilityIntegerLevelField('Rai1')
    constant abilityintegerlevelfield ABILITY_ILF_UNITS_SUMMONED_TYPE_TWO = ConvertAbilityIntegerLevelField('Rai2')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_UNITS_SUMMONED = ConvertAbilityIntegerLevelField('Ucb5')
    constant abilityintegerlevelfield ABILITY_ILF_ALLOW_WHEN_FULL_REJ3 = ConvertAbilityIntegerLevelField('Rej3')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_UNITS_CHARGED_TO_CASTER = ConvertAbilityIntegerLevelField('Rpb5')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_UNITS_AFFECTED = ConvertAbilityIntegerLevelField('Rpb6')
    constant abilityintegerlevelfield ABILITY_ILF_DEFENSE_INCREASE_ROA2 = ConvertAbilityIntegerLevelField('Roa2')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_UNITS_ROA7 = ConvertAbilityIntegerLevelField('Roa7')
    constant abilityintegerlevelfield ABILITY_ILF_ROOTED_WEAPONS = ConvertAbilityIntegerLevelField('Roo1')
    constant abilityintegerlevelfield ABILITY_ILF_UPROOTED_WEAPONS = ConvertAbilityIntegerLevelField('Roo2')
    constant abilityintegerlevelfield ABILITY_ILF_UPROOTED_DEFENSE_TYPE = ConvertAbilityIntegerLevelField('Roo4')
    constant abilityintegerlevelfield ABILITY_ILF_ACCUMULATION_STEP = ConvertAbilityIntegerLevelField('Sal2')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_OWLS = ConvertAbilityIntegerLevelField('Esn4')
    constant abilityintegerlevelfield ABILITY_ILF_STACKING_TYPE_SPO4 = ConvertAbilityIntegerLevelField('Spo4')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_UNITS = ConvertAbilityIntegerLevelField('Sod1')
    constant abilityintegerlevelfield ABILITY_ILF_SPIDER_CAPACITY = ConvertAbilityIntegerLevelField('Spa1')
    constant abilityintegerlevelfield ABILITY_ILF_INTERVALS_BEFORE_CHANGING_TREES = ConvertAbilityIntegerLevelField('Wha2')
    constant abilityintegerlevelfield ABILITY_ILF_AGILITY_BONUS = ConvertAbilityIntegerLevelField('Iagi')
    constant abilityintegerlevelfield ABILITY_ILF_INTELLIGENCE_BONUS = ConvertAbilityIntegerLevelField('Iint')
    constant abilityintegerlevelfield ABILITY_ILF_STRENGTH_BONUS_ISTR = ConvertAbilityIntegerLevelField('Istr')
    constant abilityintegerlevelfield ABILITY_ILF_ATTACK_BONUS = ConvertAbilityIntegerLevelField('Iatt')
    constant abilityintegerlevelfield ABILITY_ILF_DEFENSE_BONUS_IDEF = ConvertAbilityIntegerLevelField('Idef')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMON_1_AMOUNT = ConvertAbilityIntegerLevelField('Isn1')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMON_2_AMOUNT = ConvertAbilityIntegerLevelField('Isn2')
    constant abilityintegerlevelfield ABILITY_ILF_EXPERIENCE_GAINED = ConvertAbilityIntegerLevelField('Ixpg')
    constant abilityintegerlevelfield ABILITY_ILF_HIT_POINTS_GAINED_IHPG = ConvertAbilityIntegerLevelField('Ihpg')
    constant abilityintegerlevelfield ABILITY_ILF_MANA_POINTS_GAINED_IMPG = ConvertAbilityIntegerLevelField('Impg')
    constant abilityintegerlevelfield ABILITY_ILF_HIT_POINTS_GAINED_IHP2 = ConvertAbilityIntegerLevelField('Ihp2')
    constant abilityintegerlevelfield ABILITY_ILF_MANA_POINTS_GAINED_IMP2 = ConvertAbilityIntegerLevelField('Imp2')
    constant abilityintegerlevelfield ABILITY_ILF_DAMAGE_BONUS_DICE = ConvertAbilityIntegerLevelField('Idic')
    constant abilityintegerlevelfield ABILITY_ILF_ARMOR_PENALTY_IARP = ConvertAbilityIntegerLevelField('Iarp')
    constant abilityintegerlevelfield ABILITY_ILF_ENABLED_ATTACK_INDEX_IOB5 = ConvertAbilityIntegerLevelField('Iob5')
    constant abilityintegerlevelfield ABILITY_ILF_LEVELS_GAINED = ConvertAbilityIntegerLevelField('Ilev')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_LIFE_GAINED = ConvertAbilityIntegerLevelField('Ilif')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_MANA_GAINED = ConvertAbilityIntegerLevelField('Iman')
    constant abilityintegerlevelfield ABILITY_ILF_GOLD_GIVEN = ConvertAbilityIntegerLevelField('Igol')
    constant abilityintegerlevelfield ABILITY_ILF_LUMBER_GIVEN = ConvertAbilityIntegerLevelField('Ilum')
    constant abilityintegerlevelfield ABILITY_ILF_DETECTION_TYPE_IFA1 = ConvertAbilityIntegerLevelField('Ifa1')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_CREEP_LEVEL_ICRE = ConvertAbilityIntegerLevelField('Icre')
    constant abilityintegerlevelfield ABILITY_ILF_MOVEMENT_SPEED_BONUS = ConvertAbilityIntegerLevelField('Imvb')
    constant abilityintegerlevelfield ABILITY_ILF_HIT_POINTS_REGENERATED_PER_SECOND = ConvertAbilityIntegerLevelField('Ihpr')
    constant abilityintegerlevelfield ABILITY_ILF_SIGHT_RANGE_BONUS = ConvertAbilityIntegerLevelField('Isib')
    constant abilityintegerlevelfield ABILITY_ILF_DAMAGE_PER_DURATION = ConvertAbilityIntegerLevelField('Icfd')
    constant abilityintegerlevelfield ABILITY_ILF_MANA_USED_PER_SECOND = ConvertAbilityIntegerLevelField('Icfm')
    constant abilityintegerlevelfield ABILITY_ILF_EXTRA_MANA_REQUIRED = ConvertAbilityIntegerLevelField('Icfx')
    constant abilityintegerlevelfield ABILITY_ILF_DETECTION_RADIUS_IDET = ConvertAbilityIntegerLevelField('Idet')
    constant abilityintegerlevelfield ABILITY_ILF_MANA_LOSS_PER_UNIT_IDIM = ConvertAbilityIntegerLevelField('Idim')
    constant abilityintegerlevelfield ABILITY_ILF_DAMAGE_TO_SUMMONED_UNITS_IDID = ConvertAbilityIntegerLevelField('Idid')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_NUMBER_OF_UNITS_IREC = ConvertAbilityIntegerLevelField('Irec')
    constant abilityintegerlevelfield ABILITY_ILF_DELAY_AFTER_DEATH_SECONDS = ConvertAbilityIntegerLevelField('Ircd')
    constant abilityintegerlevelfield ABILITY_ILF_RESTORED_LIFE = ConvertAbilityIntegerLevelField('irc2')
    constant abilityintegerlevelfield ABILITY_ILF_RESTORED_MANA__1_FOR_CURRENT = ConvertAbilityIntegerLevelField('irc3')
    constant abilityintegerlevelfield ABILITY_ILF_HIT_POINTS_RESTORED = ConvertAbilityIntegerLevelField('Ihps')
    constant abilityintegerlevelfield ABILITY_ILF_MANA_POINTS_RESTORED = ConvertAbilityIntegerLevelField('Imps')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_NUMBER_OF_UNITS_ITPM = ConvertAbilityIntegerLevelField('Itpm')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_CORPSES_RAISED_CAD1 = ConvertAbilityIntegerLevelField('Cad1')
    constant abilityintegerlevelfield ABILITY_ILF_TERRAIN_DEFORMATION_DURATION_MS = ConvertAbilityIntegerLevelField('Wrs3')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_UNITS = ConvertAbilityIntegerLevelField('Uds1')
    constant abilityintegerlevelfield ABILITY_ILF_DETECTION_TYPE_DET1 = ConvertAbilityIntegerLevelField('Det1')
    constant abilityintegerlevelfield ABILITY_ILF_GOLD_COST_PER_STRUCTURE = ConvertAbilityIntegerLevelField('Nsp1')
    constant abilityintegerlevelfield ABILITY_ILF_LUMBER_COST_PER_USE = ConvertAbilityIntegerLevelField('Nsp2')
    constant abilityintegerlevelfield ABILITY_ILF_DETECTION_TYPE_NSP3 = ConvertAbilityIntegerLevelField('Nsp3')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_SWARM_UNITS = ConvertAbilityIntegerLevelField('Uls1')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_SWARM_UNITS_PER_TARGET = ConvertAbilityIntegerLevelField('Uls3')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_SUMMONED_UNITS_NBA2 = ConvertAbilityIntegerLevelField('Nba2')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_CREEP_LEVEL_NCH1 = ConvertAbilityIntegerLevelField('Nch1')
    constant abilityintegerlevelfield ABILITY_ILF_ATTACKS_PREVENTED = ConvertAbilityIntegerLevelField('Nsi1')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_NUMBER_OF_TARGETS_EFK3 = ConvertAbilityIntegerLevelField('Efk3')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_SUMMONED_UNITS_ESV1 = ConvertAbilityIntegerLevelField('Esv1')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_NUMBER_OF_CORPSES_EXH1 = ConvertAbilityIntegerLevelField('exh1')
    constant abilityintegerlevelfield ABILITY_ILF_ITEM_CAPACITY = ConvertAbilityIntegerLevelField('inv1')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_NUMBER_OF_TARGETS_SPL2 = ConvertAbilityIntegerLevelField('spl2')
    constant abilityintegerlevelfield ABILITY_ILF_ALLOW_WHEN_FULL_IRL3 = ConvertAbilityIntegerLevelField('irl3')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_DISPELLED_UNITS = ConvertAbilityIntegerLevelField('idc3')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_LURES = ConvertAbilityIntegerLevelField('imo1')
    constant abilityintegerlevelfield ABILITY_ILF_NEW_TIME_OF_DAY_HOUR = ConvertAbilityIntegerLevelField('ict1')
    constant abilityintegerlevelfield ABILITY_ILF_NEW_TIME_OF_DAY_MINUTE = ConvertAbilityIntegerLevelField('ict2')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_UNITS_CREATED_MEC1 = ConvertAbilityIntegerLevelField('mec1')
    constant abilityintegerlevelfield ABILITY_ILF_MINIMUM_SPELLS = ConvertAbilityIntegerLevelField('spb3')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_SPELLS = ConvertAbilityIntegerLevelField('spb4')
    constant abilityintegerlevelfield ABILITY_ILF_DISABLED_ATTACK_INDEX = ConvertAbilityIntegerLevelField('gra3')
    constant abilityintegerlevelfield ABILITY_ILF_ENABLED_ATTACK_INDEX_GRA4 = ConvertAbilityIntegerLevelField('gra4')
    constant abilityintegerlevelfield ABILITY_ILF_MAXIMUM_ATTACKS = ConvertAbilityIntegerLevelField('gra5')
    constant abilityintegerlevelfield ABILITY_ILF_BUILDING_TYPES_ALLOWED_NPR1 = ConvertAbilityIntegerLevelField('Npr1')
    constant abilityintegerlevelfield ABILITY_ILF_BUILDING_TYPES_ALLOWED_NSA1 = ConvertAbilityIntegerLevelField('Nsa1')
    constant abilityintegerlevelfield ABILITY_ILF_ATTACK_MODIFICATION = ConvertAbilityIntegerLevelField('Iaa1')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMONED_UNIT_COUNT_NPA5 = ConvertAbilityIntegerLevelField('Npa5')
    constant abilityintegerlevelfield ABILITY_ILF_UPGRADE_LEVELS = ConvertAbilityIntegerLevelField('Igl1')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_SUMMONED_UNITS_NDO2 = ConvertAbilityIntegerLevelField('Ndo2')
    constant abilityintegerlevelfield ABILITY_ILF_BEASTS_PER_SECOND = ConvertAbilityIntegerLevelField('Nst1')
    constant abilityintegerlevelfield ABILITY_ILF_TARGET_TYPE = ConvertAbilityIntegerLevelField('Ncl2')
    constant abilityintegerlevelfield ABILITY_ILF_OPTIONS = ConvertAbilityIntegerLevelField('Ncl3')
    constant abilityintegerlevelfield ABILITY_ILF_ARMOR_PENALTY_NAB3 = ConvertAbilityIntegerLevelField('Nab3')
    constant abilityintegerlevelfield ABILITY_ILF_WAVE_COUNT_NHS6 = ConvertAbilityIntegerLevelField('Nhs6')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_CREEP_LEVEL_NTM3 = ConvertAbilityIntegerLevelField('Ntm3')
    constant abilityintegerlevelfield ABILITY_ILF_MISSILE_COUNT = ConvertAbilityIntegerLevelField('Ncs3')
    constant abilityintegerlevelfield ABILITY_ILF_SPLIT_ATTACK_COUNT = ConvertAbilityIntegerLevelField('Nlm3')
    constant abilityintegerlevelfield ABILITY_ILF_GENERATION_COUNT = ConvertAbilityIntegerLevelField('Nlm6')
    constant abilityintegerlevelfield ABILITY_ILF_ROCK_RING_COUNT = ConvertAbilityIntegerLevelField('Nvc1')
    constant abilityintegerlevelfield ABILITY_ILF_WAVE_COUNT_NVC2 = ConvertAbilityIntegerLevelField('Nvc2')
    constant abilityintegerlevelfield ABILITY_ILF_PREFER_HOSTILES_TAU1 = ConvertAbilityIntegerLevelField('Tau1')
    constant abilityintegerlevelfield ABILITY_ILF_PREFER_FRIENDLIES_TAU2 = ConvertAbilityIntegerLevelField('Tau2')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_UNITS_TAU3 = ConvertAbilityIntegerLevelField('Tau3')
    constant abilityintegerlevelfield ABILITY_ILF_NUMBER_OF_PULSES = ConvertAbilityIntegerLevelField('Tau4')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMONED_UNIT_TYPE_HWE1 = ConvertAbilityIntegerLevelField('Hwe1')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMONED_UNIT_UIN4 = ConvertAbilityIntegerLevelField('Uin4')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMONED_UNIT_OSF1 = ConvertAbilityIntegerLevelField('Osf1')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMONED_UNIT_TYPE_EFNU = ConvertAbilityIntegerLevelField('Efnu')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMONED_UNIT_TYPE_NBAU = ConvertAbilityIntegerLevelField('Nbau')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMONED_UNIT_TYPE_NTOU = ConvertAbilityIntegerLevelField('Ntou')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMONED_UNIT_TYPE_ESVU = ConvertAbilityIntegerLevelField('Esvu')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMONED_UNIT_TYPES = ConvertAbilityIntegerLevelField('Nef1')
    constant abilityintegerlevelfield ABILITY_ILF_SUMMONED_UNIT_TYPE_NDOU = ConvertAbilityIntegerLevelField('Ndou')
    constant abilityintegerlevelfield ABILITY_ILF_ALTERNATE_FORM_UNIT_EMEU = ConvertAbilityIntegerLevelField('Emeu')
    constant abilityintegerlevelfield ABILITY_ILF_PLAGUE_WARD_UNIT_TYPE = ConvertAbilityIntegerLevelField('Aplu')
    constant abilityintegerlevelfield ABILITY_ILF_ALLOWED_UNIT_TYPE_BTL1 = ConvertAbilityIntegerLevelField('Btl1')
    constant abilityintegerlevelfield ABILITY_ILF_NEW_UNIT_TYPE = ConvertAbilityIntegerLevelField('Cha1')
    constant abilityintegerlevelfield ABILITY_ILF_RESULTING_UNIT_TYPE_ENT1 = ConvertAbilityIntegerLevelField('ent1')
    constant abilityintegerlevelfield ABILITY_ILF_CORPSE_UNIT_TYPE = ConvertAbilityIntegerLevelField('Gydu')
    constant abilityintegerlevelfield ABILITY_ILF_ALLOWED_UNIT_TYPE_LOA1 = ConvertAbilityIntegerLevelField('Loa1')
    constant abilityintegerlevelfield ABILITY_ILF_UNIT_TYPE_FOR_LIMIT_CHECK = ConvertAbilityIntegerLevelField('Raiu')
    constant abilityintegerlevelfield ABILITY_ILF_WARD_UNIT_TYPE_STAU = ConvertAbilityIntegerLevelField('Stau')
    constant abilityintegerlevelfield ABILITY_ILF_EFFECT_ABILITY = ConvertAbilityIntegerLevelField('Iobu')
    constant abilityintegerlevelfield ABILITY_ILF_CONVERSION_UNIT = ConvertAbilityIntegerLevelField('Ndc2')
    constant abilityintegerlevelfield ABILITY_ILF_UNIT_TO_PRESERVE = ConvertAbilityIntegerLevelField('Nsl1')
    constant abilityintegerlevelfield ABILITY_ILF_UNIT_TYPE_ALLOWED = ConvertAbilityIntegerLevelField('Chl1')
    constant abilityintegerlevelfield ABILITY_ILF_SWARM_UNIT_TYPE = ConvertAbilityIntegerLevelField('Ulsu')
    constant abilityintegerlevelfield ABILITY_ILF_RESULTING_UNIT_TYPE_COAU = ConvertAbilityIntegerLevelField('coau')
    constant abilityintegerlevelfield ABILITY_ILF_UNIT_TYPE_EXHU = ConvertAbilityIntegerLevelField('exhu')
    constant abilityintegerlevelfield ABILITY_ILF_WARD_UNIT_TYPE_HWDU = ConvertAbilityIntegerLevelField('hwdu')
    constant abilityintegerlevelfield ABILITY_ILF_LURE_UNIT_TYPE = ConvertAbilityIntegerLevelField('imou')
    constant abilityintegerlevelfield ABILITY_ILF_UNIT_TYPE_IPMU = ConvertAbilityIntegerLevelField('ipmu')
    constant abilityintegerlevelfield ABILITY_ILF_FACTORY_UNIT_ID = ConvertAbilityIntegerLevelField('Nsyu')
    constant abilityintegerlevelfield ABILITY_ILF_SPAWN_UNIT_ID_NFYU = ConvertAbilityIntegerLevelField('Nfyu')
    constant abilityintegerlevelfield ABILITY_ILF_DESTRUCTIBLE_ID = ConvertAbilityIntegerLevelField('Nvcu')
    constant abilityintegerlevelfield ABILITY_ILF_UPGRADE_TYPE = ConvertAbilityIntegerLevelField('Iglu')
    constant abilityintegerlevelfield ABILITY_ILF_MIND_CONTROLLED_UNIT_LIMIT = ConvertAbilityIntegerLevelField('hmc3')
    constant abilityintegerlevelfield ABILITY_ILF_DAMAGE_STRENGTH_MODIFIER_PERCENT = ConvertAbilityIntegerLevelField('swp5')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_TARGETS_HIT = ConvertAbilityIntegerLevelField('swp7')
    constant abilityintegerlevelfield ABILITY_ILF_ATTACK_SPEED_REDUCTION_PERCENT_SWP9 = ConvertAbilityIntegerLevelField('swp9')
    constant abilityintegerlevelfield ABILITY_ILF_ALLY_PASSIVE_STAT_AMPLIFY_PERCENT = ConvertAbilityIntegerLevelField('sol6')
    constant abilityintegerlevelfield ABILITY_ILF_ATTACK_SPEED_GAIN_PERCENT = ConvertAbilityIntegerLevelField('sol7')
    constant abilityintegerlevelfield ABILITY_ILF_MOVEMENT_SPEED_GAIN_PERCENT = ConvertAbilityIntegerLevelField('sol8')
    constant abilityintegerlevelfield ABILITY_ILF_HEALTH_COST_PERCENT = ConvertAbilityIntegerLevelField('uvg1')
    constant abilityintegerlevelfield ABILITY_ILF_BONUS_STRENGTH_UVG2 = ConvertAbilityIntegerLevelField('uvg2')
    constant abilityintegerlevelfield ABILITY_ILF_BONUS_RESOLVE_PERCENT = ConvertAbilityIntegerLevelField('uvg3')
    constant abilityintegerlevelfield ABILITY_ILF_BONUS_LIFE_STEAL_PERCENT = ConvertAbilityIntegerLevelField('uvg4')
    constant abilityintegerlevelfield ABILITY_ILF_BONUS_SPELL_VAMP_PERCENT = ConvertAbilityIntegerLevelField('uvg5')
    constant abilityintegerlevelfield ABILITY_ILF_DOUBLE_BONUS_BELOW_HEALTH_PERCENT = ConvertAbilityIntegerLevelField('uvg6')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_CHARGES_UBR3 = ConvertAbilityIntegerLevelField('ubr3')
    constant abilityintegerlevelfield ABILITY_ILF_STACKS_REQUIRED = ConvertAbilityIntegerLevelField('udb3')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_ATTACK_SPEED_STACKS = ConvertAbilityIntegerLevelField('udb5')
    constant abilityintegerlevelfield ABILITY_ILF_MAX_CHARGES_UWF1 = ConvertAbilityIntegerLevelField('uwf1')
    constant abilityintegerlevelfield ABILITY_ILF_TARGET_ARMOR_REDUCTION = ConvertAbilityIntegerLevelField('uwf4')
    constant abilityreallevelfield ABILITY_RLF_CASTING_TIME = ConvertAbilityRealLevelField('acas')
    constant abilityreallevelfield ABILITY_RLF_CAST_POINT = ConvertAbilityRealLevelField('acpt')
    constant abilityreallevelfield ABILITY_RLF_CAST_BACK_SWING = ConvertAbilityRealLevelField('acbs')
    constant abilityreallevelfield ABILITY_RLF_DURATION_NORMAL = ConvertAbilityRealLevelField('adur')
    constant abilityreallevelfield ABILITY_RLF_DURATION_HERO = ConvertAbilityRealLevelField('ahdu')
    constant abilityreallevelfield ABILITY_RLF_COOLDOWN = ConvertAbilityRealLevelField('acdn')
    constant abilityreallevelfield ABILITY_RLF_AREA_OF_EFFECT = ConvertAbilityRealLevelField('aare')
    constant abilityreallevelfield ABILITY_RLF_CAST_RANGE = ConvertAbilityRealLevelField('aran')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_HBZ2 = ConvertAbilityRealLevelField('Hbz2')
    constant abilityreallevelfield ABILITY_RLF_BUILDING_REDUCTION_HBZ4 = ConvertAbilityRealLevelField('Hbz4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_HBZ5 = ConvertAbilityRealLevelField('Hbz5')
    constant abilityreallevelfield ABILITY_RLF_MAXIMUM_DAMAGE_PER_WAVE = ConvertAbilityRealLevelField('Hbz6')
    constant abilityreallevelfield ABILITY_RLF_MANA_REGENERATION_INCREASE = ConvertAbilityRealLevelField('Hab1')
    constant abilityreallevelfield ABILITY_RLF_CASTING_DELAY = ConvertAbilityRealLevelField('Hmt2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_OWW1 = ConvertAbilityRealLevelField('Oww1')
    constant abilityreallevelfield ABILITY_RLF_MAGIC_DAMAGE_REDUCTION_OWW2 = ConvertAbilityRealLevelField('Oww2')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_CRITICAL_STRIKE = ConvertAbilityRealLevelField('Ocr1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_MULTIPLIER_OCR2 = ConvertAbilityRealLevelField('Ocr2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_OCR3 = ConvertAbilityRealLevelField('Ocr3')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_EVADE_OCR4 = ConvertAbilityRealLevelField('Ocr4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_DEALT_PERCENT_OMI2 = ConvertAbilityRealLevelField('Omi2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_TAKEN_PERCENT_OMI3 = ConvertAbilityRealLevelField('Omi3')
    constant abilityreallevelfield ABILITY_RLF_ANIMATION_DELAY = ConvertAbilityRealLevelField('Omi4')
    constant abilityreallevelfield ABILITY_RLF_TRANSITION_TIME = ConvertAbilityRealLevelField('Owk1')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_INCREASE_PERCENT_OWK2 = ConvertAbilityRealLevelField('Owk2')
    constant abilityreallevelfield ABILITY_RLF_BACKSTAB_DAMAGE = ConvertAbilityRealLevelField('Owk3')
    constant abilityreallevelfield ABILITY_RLF_AMOUNT_HEALED_DAMAGED_UDC1 = ConvertAbilityRealLevelField('Udc1')
    constant abilityreallevelfield ABILITY_RLF_LIFE_CONVERTED_TO_MANA = ConvertAbilityRealLevelField('Udp1')
    constant abilityreallevelfield ABILITY_RLF_LIFE_CONVERTED_TO_LIFE = ConvertAbilityRealLevelField('Udp2')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_INCREASE_PERCENT_UAU1 = ConvertAbilityRealLevelField('Uau1')
    constant abilityreallevelfield ABILITY_RLF_LIFE_REGENERATION_INCREASE_PERCENT = ConvertAbilityRealLevelField('Uau2')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_EVADE_EEV1 = ConvertAbilityRealLevelField('Eev1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_INTERVAL = ConvertAbilityRealLevelField('Eim1')
    constant abilityreallevelfield ABILITY_RLF_MANA_DRAINED_PER_SECOND_EIM2 = ConvertAbilityRealLevelField('Eim2')
    constant abilityreallevelfield ABILITY_RLF_BUFFER_MANA_REQUIRED = ConvertAbilityRealLevelField('Eim3')
    constant abilityreallevelfield ABILITY_RLF_MAX_MANA_DRAINED = ConvertAbilityRealLevelField('Emb1')
    constant abilityreallevelfield ABILITY_RLF_BOLT_DELAY = ConvertAbilityRealLevelField('Emb2')
    constant abilityreallevelfield ABILITY_RLF_BOLT_LIFETIME = ConvertAbilityRealLevelField('Emb3')
    constant abilityreallevelfield ABILITY_RLF_ALTITUDE_ADJUSTMENT_DURATION = ConvertAbilityRealLevelField('Eme3')
    constant abilityreallevelfield ABILITY_RLF_LANDING_DELAY_TIME = ConvertAbilityRealLevelField('Eme4')
    constant abilityreallevelfield ABILITY_RLF_ALTERNATE_FORM_HIT_POINT_BONUS = ConvertAbilityRealLevelField('Eme5')
    constant abilityreallevelfield ABILITY_RLF_MOVE_SPEED_BONUS_INFO_PANEL_ONLY = ConvertAbilityRealLevelField('Ncr5')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_BONUS_INFO_PANEL_ONLY = ConvertAbilityRealLevelField('Ncr6')
    constant abilityreallevelfield ABILITY_RLF_LIFE_REGENERATION_RATE_PER_SECOND = ConvertAbilityRealLevelField('ave5')
    constant abilityreallevelfield ABILITY_RLF_STUN_DURATION_USL1 = ConvertAbilityRealLevelField('Usl1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_DAMAGE_STOLEN_PERCENT = ConvertAbilityRealLevelField('Uav1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_UCS1 = ConvertAbilityRealLevelField('Ucs1')
    constant abilityreallevelfield ABILITY_RLF_MAX_DAMAGE_UCS2 = ConvertAbilityRealLevelField('Ucs2')
    constant abilityreallevelfield ABILITY_RLF_DISTANCE_UCS3 = ConvertAbilityRealLevelField('Ucs3')
    constant abilityreallevelfield ABILITY_RLF_FINAL_AREA_UCS4 = ConvertAbilityRealLevelField('Ucs4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_UIN1 = ConvertAbilityRealLevelField('Uin1')
    constant abilityreallevelfield ABILITY_RLF_DURATION = ConvertAbilityRealLevelField('Uin2')
    constant abilityreallevelfield ABILITY_RLF_IMPACT_DELAY = ConvertAbilityRealLevelField('Uin3')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_TARGET_OCL1 = ConvertAbilityRealLevelField('Ocl1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_REDUCTION_PER_TARGET = ConvertAbilityRealLevelField('Ocl3')
    constant abilityreallevelfield ABILITY_RLF_EFFECT_DELAY_OEQ1 = ConvertAbilityRealLevelField('Oeq1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_TO_BUILDINGS = ConvertAbilityRealLevelField('Oeq2')
    constant abilityreallevelfield ABILITY_RLF_UNITS_SLOWED_PERCENT = ConvertAbilityRealLevelField('Oeq3')
    constant abilityreallevelfield ABILITY_RLF_FINAL_AREA_OEQ4 = ConvertAbilityRealLevelField('Oeq4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_EER1 = ConvertAbilityRealLevelField('Eer1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_DEALT_TO_ATTACKERS = ConvertAbilityRealLevelField('Eah1')
    constant abilityreallevelfield ABILITY_RLF_LIFE_HEALED = ConvertAbilityRealLevelField('Etq1')
    constant abilityreallevelfield ABILITY_RLF_HEAL_INTERVAL = ConvertAbilityRealLevelField('Etq2')
    constant abilityreallevelfield ABILITY_RLF_BUILDING_REDUCTION_ETQ3 = ConvertAbilityRealLevelField('Etq3')
    constant abilityreallevelfield ABILITY_RLF_INITIAL_IMMUNITY_DURATION = ConvertAbilityRealLevelField('Etq4')
    constant abilityreallevelfield ABILITY_RLF_MAX_LIFE_DRAINED_PER_SECOND_PERCENT = ConvertAbilityRealLevelField('Udd1')
    constant abilityreallevelfield ABILITY_RLF_BUILDING_REDUCTION_UDD2 = ConvertAbilityRealLevelField('Udd2')
    constant abilityreallevelfield ABILITY_RLF_ARMOR_DURATION = ConvertAbilityRealLevelField('Ufa1')
    constant abilityreallevelfield ABILITY_RLF_ARMOR_BONUS_UFA2 = ConvertAbilityRealLevelField('Ufa2')
    constant abilityreallevelfield ABILITY_RLF_AREA_OF_EFFECT_DAMAGE = ConvertAbilityRealLevelField('Ufn1')
    constant abilityreallevelfield ABILITY_RLF_SPECIFIC_TARGET_DAMAGE_UFN2 = ConvertAbilityRealLevelField('Ufn2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_HFA1 = ConvertAbilityRealLevelField('Hfa1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_DEALT_ESF1 = ConvertAbilityRealLevelField('Esf1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_INTERVAL_ESF2 = ConvertAbilityRealLevelField('Esf2')
    constant abilityreallevelfield ABILITY_RLF_BUILDING_REDUCTION_ESF3 = ConvertAbilityRealLevelField('Esf3')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_PERCENT = ConvertAbilityRealLevelField('Ear1')
    constant abilityreallevelfield ABILITY_RLF_DEFENSE_BONUS_HAV1 = ConvertAbilityRealLevelField('Hav1')
    constant abilityreallevelfield ABILITY_RLF_HIT_POINT_BONUS = ConvertAbilityRealLevelField('Hav2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_HAV3 = ConvertAbilityRealLevelField('Hav3')
    constant abilityreallevelfield ABILITY_RLF_MAGIC_DAMAGE_REDUCTION_HAV4 = ConvertAbilityRealLevelField('Hav4')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_BASH = ConvertAbilityRealLevelField('Hbh1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_MULTIPLIER_HBH2 = ConvertAbilityRealLevelField('Hbh2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_HBH3 = ConvertAbilityRealLevelField('Hbh3')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_MISS_HBH4 = ConvertAbilityRealLevelField('Hbh4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_HTB1 = ConvertAbilityRealLevelField('Htb1')
    constant abilityreallevelfield ABILITY_RLF_AOE_DAMAGE = ConvertAbilityRealLevelField('Htc1')
    constant abilityreallevelfield ABILITY_RLF_SPECIFIC_TARGET_DAMAGE_HTC2 = ConvertAbilityRealLevelField('Htc2')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_REDUCTION_PERCENT_HTC3 = ConvertAbilityRealLevelField('Htc3')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_REDUCTION_PERCENT_HTC4 = ConvertAbilityRealLevelField('Htc4')
    constant abilityreallevelfield ABILITY_RLF_ARMOR_BONUS_HAD1 = ConvertAbilityRealLevelField('Had1')
    constant abilityreallevelfield ABILITY_RLF_AMOUNT_HEALED_DAMAGED_HHB1 = ConvertAbilityRealLevelField('Hhb1')
    constant abilityreallevelfield ABILITY_RLF_EXTRA_DAMAGE_HCA1 = ConvertAbilityRealLevelField('Hca1')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_FACTOR_HCA2 = ConvertAbilityRealLevelField('Hca2')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_FACTOR_HCA3 = ConvertAbilityRealLevelField('Hca3')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_INCREASE_PERCENT_OAE1 = ConvertAbilityRealLevelField('Oae1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_INCREASE_PERCENT_OAE2 = ConvertAbilityRealLevelField('Oae2')
    constant abilityreallevelfield ABILITY_RLF_REINCARNATION_DELAY = ConvertAbilityRealLevelField('Ore1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_OSH1 = ConvertAbilityRealLevelField('Osh1')
    constant abilityreallevelfield ABILITY_RLF_MAXIMUM_DAMAGE_OSH2 = ConvertAbilityRealLevelField('Osh2')
    constant abilityreallevelfield ABILITY_RLF_DISTANCE_OSH3 = ConvertAbilityRealLevelField('Osh3')
    constant abilityreallevelfield ABILITY_RLF_FINAL_AREA_OSH4 = ConvertAbilityRealLevelField('Osh4')
    constant abilityreallevelfield ABILITY_RLF_GRAPHIC_DELAY_NFD1 = ConvertAbilityRealLevelField('Nfd1')
    constant abilityreallevelfield ABILITY_RLF_GRAPHIC_DURATION_NFD2 = ConvertAbilityRealLevelField('Nfd2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_NFD3 = ConvertAbilityRealLevelField('Nfd3')
    constant abilityreallevelfield ABILITY_RLF_SUMMONED_UNIT_DAMAGE_AMS1 = ConvertAbilityRealLevelField('Ams1')
    constant abilityreallevelfield ABILITY_RLF_MAGIC_DAMAGE_REDUCTION_AMS2 = ConvertAbilityRealLevelField('Ams2')
    constant abilityreallevelfield ABILITY_RLF_AURA_DURATION = ConvertAbilityRealLevelField('Apl1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_APL2 = ConvertAbilityRealLevelField('Apl2')
    constant abilityreallevelfield ABILITY_RLF_DURATION_OF_PLAGUE_WARD = ConvertAbilityRealLevelField('Apl3')
    constant abilityreallevelfield ABILITY_RLF_AMOUNT_OF_HIT_POINTS_REGENERATED = ConvertAbilityRealLevelField('Oar1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_DAMAGE_INCREASE_AKB1 = ConvertAbilityRealLevelField('Akb1')
    constant abilityreallevelfield ABILITY_RLF_MANA_LOSS_ADM1 = ConvertAbilityRealLevelField('Adm1')
    constant abilityreallevelfield ABILITY_RLF_SUMMONED_UNIT_DAMAGE_ADM2 = ConvertAbilityRealLevelField('Adm2')
    constant abilityreallevelfield ABILITY_RLF_EXPANSION_AMOUNT = ConvertAbilityRealLevelField('Bli1')
    constant abilityreallevelfield ABILITY_RLF_INTERVAL_DURATION_BGM2 = ConvertAbilityRealLevelField('Bgm2')
    constant abilityreallevelfield ABILITY_RLF_RADIUS_OF_MINING_RING = ConvertAbilityRealLevelField('Bgm4')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_INCREASE_PERCENT_BLO1 = ConvertAbilityRealLevelField('Blo1')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_INCREASE_PERCENT_BLO2 = ConvertAbilityRealLevelField('Blo2')
    constant abilityreallevelfield ABILITY_RLF_SCALING_FACTOR = ConvertAbilityRealLevelField('Blo3')
    constant abilityreallevelfield ABILITY_RLF_HIT_POINTS_PER_SECOND_CAN1 = ConvertAbilityRealLevelField('Can1')
    constant abilityreallevelfield ABILITY_RLF_MAX_HIT_POINTS = ConvertAbilityRealLevelField('Can2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_DEV2 = ConvertAbilityRealLevelField('Dev2')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_UPDATE_FREQUENCY_CHD1 = ConvertAbilityRealLevelField('Chd1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_UPDATE_FREQUENCY_CHD2 = ConvertAbilityRealLevelField('Chd2')
    constant abilityreallevelfield ABILITY_RLF_SUMMONED_UNIT_DAMAGE_CHD3 = ConvertAbilityRealLevelField('Chd3')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_REDUCTION_PERCENT_CRI1 = ConvertAbilityRealLevelField('Cri1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_REDUCTION_PERCENT_CRI2 = ConvertAbilityRealLevelField('Cri2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_REDUCTION_CRI3 = ConvertAbilityRealLevelField('Cri3')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_MISS_CRS = ConvertAbilityRealLevelField('Crs1')
    constant abilityreallevelfield ABILITY_RLF_FULL_DAMAGE_RADIUS_DDA1 = ConvertAbilityRealLevelField('Dda1')
    constant abilityreallevelfield ABILITY_RLF_FULL_DAMAGE_AMOUNT_DDA2 = ConvertAbilityRealLevelField('Dda2')
    constant abilityreallevelfield ABILITY_RLF_PARTIAL_DAMAGE_RADIUS = ConvertAbilityRealLevelField('Dda3')
    constant abilityreallevelfield ABILITY_RLF_PARTIAL_DAMAGE_AMOUNT = ConvertAbilityRealLevelField('Dda4')
    constant abilityreallevelfield ABILITY_RLF_BUILDING_DAMAGE_FACTOR_SDS1 = ConvertAbilityRealLevelField('Sds1')
    constant abilityreallevelfield ABILITY_RLF_MAX_DAMAGE_UCO5 = ConvertAbilityRealLevelField('Uco5')
    constant abilityreallevelfield ABILITY_RLF_MOVE_SPEED_BONUS_UCO6 = ConvertAbilityRealLevelField('Uco6')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_TAKEN_PERCENT_DEF1 = ConvertAbilityRealLevelField('Def1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_DEALT_PERCENT_DEF2 = ConvertAbilityRealLevelField('Def2')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_FACTOR_DEF3 = ConvertAbilityRealLevelField('Def3')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_FACTOR_DEF4 = ConvertAbilityRealLevelField('Def4')
    constant abilityreallevelfield ABILITY_RLF_MAGIC_DAMAGE_REDUCTION_DEF5 = ConvertAbilityRealLevelField('Def5')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_DEFLECT = ConvertAbilityRealLevelField('Def6')
    constant abilityreallevelfield ABILITY_RLF_DEFLECT_DAMAGE_TAKEN_PIERCING = ConvertAbilityRealLevelField('Def7')
    constant abilityreallevelfield ABILITY_RLF_DEFLECT_DAMAGE_TAKEN_SPELLS = ConvertAbilityRealLevelField('Def8')
    constant abilityreallevelfield ABILITY_RLF_RIP_DELAY = ConvertAbilityRealLevelField('Eat1')
    constant abilityreallevelfield ABILITY_RLF_EAT_DELAY = ConvertAbilityRealLevelField('Eat2')
    constant abilityreallevelfield ABILITY_RLF_HIT_POINTS_GAINED_EAT3 = ConvertAbilityRealLevelField('Eat3')
    constant abilityreallevelfield ABILITY_RLF_AIR_UNIT_LOWER_DURATION = ConvertAbilityRealLevelField('Ens1')
    constant abilityreallevelfield ABILITY_RLF_AIR_UNIT_HEIGHT = ConvertAbilityRealLevelField('Ens2')
    constant abilityreallevelfield ABILITY_RLF_MELEE_ATTACK_RANGE = ConvertAbilityRealLevelField('Ens3')
    constant abilityreallevelfield ABILITY_RLF_INTERVAL_DURATION_EGM2 = ConvertAbilityRealLevelField('Egm2')
    constant abilityreallevelfield ABILITY_RLF_EFFECT_DELAY_FLA2 = ConvertAbilityRealLevelField('Fla2')
    constant abilityreallevelfield ABILITY_RLF_MINING_DURATION = ConvertAbilityRealLevelField('Gld2')
    constant abilityreallevelfield ABILITY_RLF_RADIUS_OF_GRAVESTONES = ConvertAbilityRealLevelField('Gyd2')
    constant abilityreallevelfield ABILITY_RLF_RADIUS_OF_CORPSES = ConvertAbilityRealLevelField('Gyd3')
    constant abilityreallevelfield ABILITY_RLF_HIT_POINTS_GAINED_HEA1 = ConvertAbilityRealLevelField('Hea1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_INCREASE_PERCENT_INF1 = ConvertAbilityRealLevelField('Inf1')
    constant abilityreallevelfield ABILITY_RLF_AUTOCAST_RANGE = ConvertAbilityRealLevelField('Inf3')
    constant abilityreallevelfield ABILITY_RLF_LIFE_REGEN_RATE = ConvertAbilityRealLevelField('Inf4')
    constant abilityreallevelfield ABILITY_RLF_GRAPHIC_DELAY_LIT1 = ConvertAbilityRealLevelField('Lit1')
    constant abilityreallevelfield ABILITY_RLF_GRAPHIC_DURATION_LIT2 = ConvertAbilityRealLevelField('Lit2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_LSH1 = ConvertAbilityRealLevelField('Lsh1')
    constant abilityreallevelfield ABILITY_RLF_MANA_GAINED = ConvertAbilityRealLevelField('Mbt1')
    constant abilityreallevelfield ABILITY_RLF_HIT_POINTS_GAINED_MBT2 = ConvertAbilityRealLevelField('Mbt2')
    constant abilityreallevelfield ABILITY_RLF_AUTOCAST_REQUIREMENT = ConvertAbilityRealLevelField('Mbt3')
    constant abilityreallevelfield ABILITY_RLF_WATER_HEIGHT = ConvertAbilityRealLevelField('Mbt4')
    constant abilityreallevelfield ABILITY_RLF_ACTIVATION_DELAY_MIN1 = ConvertAbilityRealLevelField('Min1')
    constant abilityreallevelfield ABILITY_RLF_INVISIBILITY_TRANSITION_TIME = ConvertAbilityRealLevelField('Min2')
    constant abilityreallevelfield ABILITY_RLF_ACTIVATION_RADIUS = ConvertAbilityRealLevelField('Neu1')
    constant abilityreallevelfield ABILITY_RLF_AMOUNT_REGENERATED = ConvertAbilityRealLevelField('Arm1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_POI1 = ConvertAbilityRealLevelField('Poi1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_FACTOR_POI2 = ConvertAbilityRealLevelField('Poi2')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_FACTOR_POI3 = ConvertAbilityRealLevelField('Poi3')
    constant abilityreallevelfield ABILITY_RLF_EXTRA_DAMAGE_POA1 = ConvertAbilityRealLevelField('Poa1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_POA2 = ConvertAbilityRealLevelField('Poa2')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_FACTOR_POA3 = ConvertAbilityRealLevelField('Poa3')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_FACTOR_POA4 = ConvertAbilityRealLevelField('Poa4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_AMPLIFICATION = ConvertAbilityRealLevelField('Pos2')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_STOMP_PERCENT = ConvertAbilityRealLevelField('War1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_DEALT_WAR2 = ConvertAbilityRealLevelField('War2')
    constant abilityreallevelfield ABILITY_RLF_FULL_DAMAGE_RADIUS_WAR3 = ConvertAbilityRealLevelField('War3')
    constant abilityreallevelfield ABILITY_RLF_HALF_DAMAGE_RADIUS_WAR4 = ConvertAbilityRealLevelField('War4')
    constant abilityreallevelfield ABILITY_RLF_SUMMONED_UNIT_DAMAGE_PRG3 = ConvertAbilityRealLevelField('Prg3')
    constant abilityreallevelfield ABILITY_RLF_UNIT_PAUSE_DURATION = ConvertAbilityRealLevelField('Prg4')
    constant abilityreallevelfield ABILITY_RLF_HERO_PAUSE_DURATION = ConvertAbilityRealLevelField('Prg5')
    constant abilityreallevelfield ABILITY_RLF_HIT_POINTS_GAINED_REJ1 = ConvertAbilityRealLevelField('Rej1')
    constant abilityreallevelfield ABILITY_RLF_MANA_POINTS_GAINED_REJ2 = ConvertAbilityRealLevelField('Rej2')
    constant abilityreallevelfield ABILITY_RLF_MINIMUM_LIFE_REQUIRED = ConvertAbilityRealLevelField('Rpb3')
    constant abilityreallevelfield ABILITY_RLF_MINIMUM_MANA_REQUIRED = ConvertAbilityRealLevelField('Rpb4')
    constant abilityreallevelfield ABILITY_RLF_REPAIR_COST_RATIO = ConvertAbilityRealLevelField('Rep1')
    constant abilityreallevelfield ABILITY_RLF_REPAIR_TIME_RATIO = ConvertAbilityRealLevelField('Rep2')
    constant abilityreallevelfield ABILITY_RLF_POWERBUILD_COST = ConvertAbilityRealLevelField('Rep3')
    constant abilityreallevelfield ABILITY_RLF_POWERBUILD_RATE = ConvertAbilityRealLevelField('Rep4')
    constant abilityreallevelfield ABILITY_RLF_NAVAL_RANGE_BONUS = ConvertAbilityRealLevelField('Rep5')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_INCREASE_PERCENT_ROA1 = ConvertAbilityRealLevelField('Roa1')
    constant abilityreallevelfield ABILITY_RLF_LIFE_REGENERATION_RATE = ConvertAbilityRealLevelField('Roa3')
    constant abilityreallevelfield ABILITY_RLF_MANA_REGEN = ConvertAbilityRealLevelField('Roa4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_INCREASE = ConvertAbilityRealLevelField('Nbr1')
    constant abilityreallevelfield ABILITY_RLF_SALVAGE_COST_RATIO = ConvertAbilityRealLevelField('Sal1')
    constant abilityreallevelfield ABILITY_RLF_IN_FLIGHT_SIGHT_RADIUS = ConvertAbilityRealLevelField('Esn1')
    constant abilityreallevelfield ABILITY_RLF_HOVERING_SIGHT_RADIUS = ConvertAbilityRealLevelField('Esn2')
    constant abilityreallevelfield ABILITY_RLF_HOVERING_HEIGHT = ConvertAbilityRealLevelField('Esn3')
    constant abilityreallevelfield ABILITY_RLF_DURATION_OF_OWLS = ConvertAbilityRealLevelField('Esn5')
    constant abilityreallevelfield ABILITY_RLF_FADE_DURATION = ConvertAbilityRealLevelField('Shm1')
    constant abilityreallevelfield ABILITY_RLF_DAY_NIGHT_DURATION = ConvertAbilityRealLevelField('Shm2')
    constant abilityreallevelfield ABILITY_RLF_ACTION_DURATION = ConvertAbilityRealLevelField('Shm3')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_FACTOR_SLO1 = ConvertAbilityRealLevelField('Slo1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_FACTOR_SLO2 = ConvertAbilityRealLevelField('Slo2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_SPO1 = ConvertAbilityRealLevelField('Spo1')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_FACTOR_SPO2 = ConvertAbilityRealLevelField('Spo2')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_FACTOR_SPO3 = ConvertAbilityRealLevelField('Spo3')
    constant abilityreallevelfield ABILITY_RLF_ACTIVATION_DELAY_STA1 = ConvertAbilityRealLevelField('Sta1')
    constant abilityreallevelfield ABILITY_RLF_DETECTION_RADIUS_STA2 = ConvertAbilityRealLevelField('Sta2')
    constant abilityreallevelfield ABILITY_RLF_DETONATION_RADIUS = ConvertAbilityRealLevelField('Sta3')
    constant abilityreallevelfield ABILITY_RLF_STUN_DURATION_STA4 = ConvertAbilityRealLevelField('Sta4')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_BONUS_PERCENT = ConvertAbilityRealLevelField('Uhf1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_UHF2 = ConvertAbilityRealLevelField('Uhf2')
    constant abilityreallevelfield ABILITY_RLF_LUMBER_PER_INTERVAL = ConvertAbilityRealLevelField('Wha1')
    constant abilityreallevelfield ABILITY_RLF_ART_ATTACHMENT_HEIGHT = ConvertAbilityRealLevelField('Wha3')
    constant abilityreallevelfield ABILITY_RLF_TELEPORT_AREA_WIDTH = ConvertAbilityRealLevelField('Wrp1')
    constant abilityreallevelfield ABILITY_RLF_TELEPORT_AREA_HEIGHT = ConvertAbilityRealLevelField('Wrp2')
    constant abilityreallevelfield ABILITY_RLF_LIFE_STOLEN_PER_ATTACK = ConvertAbilityRealLevelField('Ivam')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_IDAM = ConvertAbilityRealLevelField('Idam')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_HIT_UNITS_PERCENT = ConvertAbilityRealLevelField('Iob2')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_HIT_HEROS_PERCENT = ConvertAbilityRealLevelField('Iob3')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_HIT_SUMMONS_PERCENT = ConvertAbilityRealLevelField('Iob4')
    constant abilityreallevelfield ABILITY_RLF_DELAY_FOR_TARGET_EFFECT = ConvertAbilityRealLevelField('Idel')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_DEALT_PERCENT_OF_NORMAL = ConvertAbilityRealLevelField('Iild')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_RECEIVED_MULTIPLIER = ConvertAbilityRealLevelField('Iilw')
    constant abilityreallevelfield ABILITY_RLF_MANA_REGENERATION_BONUS_AS_FRACTION_OF_NORMAL = ConvertAbilityRealLevelField('Imrp')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_INCREASE_ISPI = ConvertAbilityRealLevelField('Ispi')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_IDPS = ConvertAbilityRealLevelField('Idps')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_DAMAGE_INCREASE_CAC1 = ConvertAbilityRealLevelField('Cac1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_COR1 = ConvertAbilityRealLevelField('Cor1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_INCREASE_ISX1 = ConvertAbilityRealLevelField('Isx1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_WRS1 = ConvertAbilityRealLevelField('Wrs1')
    constant abilityreallevelfield ABILITY_RLF_TERRAIN_DEFORMATION_AMPLITUDE = ConvertAbilityRealLevelField('Wrs2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_CTC1 = ConvertAbilityRealLevelField('Ctc1')
    constant abilityreallevelfield ABILITY_RLF_EXTRA_DAMAGE_TO_TARGET = ConvertAbilityRealLevelField('Ctc2')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_REDUCTION_CTC3 = ConvertAbilityRealLevelField('Ctc3')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_REDUCTION_CTC4 = ConvertAbilityRealLevelField('Ctc4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_CTB1 = ConvertAbilityRealLevelField('Ctb1')
    constant abilityreallevelfield ABILITY_RLF_CASTING_DELAY_SECONDS = ConvertAbilityRealLevelField('Uds2')
    constant abilityreallevelfield ABILITY_RLF_MANA_LOSS_PER_UNIT_DTN1 = ConvertAbilityRealLevelField('Dtn1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_TO_SUMMONED_UNITS_DTN2 = ConvertAbilityRealLevelField('Dtn2')
    constant abilityreallevelfield ABILITY_RLF_TRANSITION_TIME_SECONDS = ConvertAbilityRealLevelField('Ivs1')
    constant abilityreallevelfield ABILITY_RLF_MANA_DRAINED_PER_SECOND_NMR1 = ConvertAbilityRealLevelField('Nmr1')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_REDUCE_DAMAGE_PERCENT = ConvertAbilityRealLevelField('Ssk1')
    constant abilityreallevelfield ABILITY_RLF_MINIMUM_DAMAGE = ConvertAbilityRealLevelField('Ssk2')
    constant abilityreallevelfield ABILITY_RLF_IGNORED_DAMAGE = ConvertAbilityRealLevelField('Ssk3')
    constant abilityreallevelfield ABILITY_RLF_FULL_DAMAGE_DEALT = ConvertAbilityRealLevelField('Hfs1')
    constant abilityreallevelfield ABILITY_RLF_FULL_DAMAGE_INTERVAL = ConvertAbilityRealLevelField('Hfs2')
    constant abilityreallevelfield ABILITY_RLF_HALF_DAMAGE_DEALT = ConvertAbilityRealLevelField('Hfs3')
    constant abilityreallevelfield ABILITY_RLF_HALF_DAMAGE_INTERVAL = ConvertAbilityRealLevelField('Hfs4')
    constant abilityreallevelfield ABILITY_RLF_BUILDING_REDUCTION_HFS5 = ConvertAbilityRealLevelField('Hfs5')
    constant abilityreallevelfield ABILITY_RLF_MAXIMUM_DAMAGE_HFS6 = ConvertAbilityRealLevelField('Hfs6')
    constant abilityreallevelfield ABILITY_RLF_MANA_PER_HIT_POINT = ConvertAbilityRealLevelField('Nms1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_ABSORBED_PERCENT = ConvertAbilityRealLevelField('Nms2')
    constant abilityreallevelfield ABILITY_RLF_WAVE_DISTANCE = ConvertAbilityRealLevelField('Uim1')
    constant abilityreallevelfield ABILITY_RLF_WAVE_TIME_SECONDS = ConvertAbilityRealLevelField('Uim2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_DEALT_UIM3 = ConvertAbilityRealLevelField('Uim3')
    constant abilityreallevelfield ABILITY_RLF_AIR_TIME_SECONDS_UIM4 = ConvertAbilityRealLevelField('Uim4')
    constant abilityreallevelfield ABILITY_RLF_UNIT_RELEASE_INTERVAL_SECONDS = ConvertAbilityRealLevelField('Uls2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_RETURN_FACTOR = ConvertAbilityRealLevelField('Uls4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_RETURN_THRESHOLD = ConvertAbilityRealLevelField('Uls5')
    constant abilityreallevelfield ABILITY_RLF_RETURNED_DAMAGE_FACTOR = ConvertAbilityRealLevelField('Uts1')
    constant abilityreallevelfield ABILITY_RLF_RECEIVED_DAMAGE_FACTOR = ConvertAbilityRealLevelField('Uts2')
    constant abilityreallevelfield ABILITY_RLF_DEFENSE_BONUS_UTS3 = ConvertAbilityRealLevelField('Uts3')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_NBA1 = ConvertAbilityRealLevelField('Nba1')
    constant abilityreallevelfield ABILITY_RLF_SUMMONED_UNIT_DURATION_SECONDS_NBA3 = ConvertAbilityRealLevelField('Nba3')
    constant abilityreallevelfield ABILITY_RLF_MANA_PER_SUMMONED_HITPOINT = ConvertAbilityRealLevelField('Cmg2')
    constant abilityreallevelfield ABILITY_RLF_CHARGE_FOR_CURRENT_LIFE = ConvertAbilityRealLevelField('Cmg3')
    constant abilityreallevelfield ABILITY_RLF_HIT_POINTS_DRAINED = ConvertAbilityRealLevelField('Ndr1')
    constant abilityreallevelfield ABILITY_RLF_MANA_POINTS_DRAINED = ConvertAbilityRealLevelField('Ndr2')
    constant abilityreallevelfield ABILITY_RLF_DRAIN_INTERVAL_SECONDS = ConvertAbilityRealLevelField('Ndr3')
    constant abilityreallevelfield ABILITY_RLF_LIFE_TRANSFERRED_PER_SECOND = ConvertAbilityRealLevelField('Ndr4')
    constant abilityreallevelfield ABILITY_RLF_MANA_TRANSFERRED_PER_SECOND = ConvertAbilityRealLevelField('Ndr5')
    constant abilityreallevelfield ABILITY_RLF_BONUS_LIFE_FACTOR = ConvertAbilityRealLevelField('Ndr6')
    constant abilityreallevelfield ABILITY_RLF_BONUS_LIFE_DECAY = ConvertAbilityRealLevelField('Ndr7')
    constant abilityreallevelfield ABILITY_RLF_BONUS_MANA_FACTOR = ConvertAbilityRealLevelField('Ndr8')
    constant abilityreallevelfield ABILITY_RLF_BONUS_MANA_DECAY = ConvertAbilityRealLevelField('Ndr9')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_MISS_PERCENT = ConvertAbilityRealLevelField('Nsi2')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_MODIFIER = ConvertAbilityRealLevelField('Nsi3')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_MODIFIER = ConvertAbilityRealLevelField('Nsi4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_TDG1 = ConvertAbilityRealLevelField('Tdg1')
    constant abilityreallevelfield ABILITY_RLF_MEDIUM_DAMAGE_RADIUS_TDG2 = ConvertAbilityRealLevelField('Tdg2')
    constant abilityreallevelfield ABILITY_RLF_MEDIUM_DAMAGE_PER_SECOND = ConvertAbilityRealLevelField('Tdg3')
    constant abilityreallevelfield ABILITY_RLF_SMALL_DAMAGE_RADIUS_TDG4 = ConvertAbilityRealLevelField('Tdg4')
    constant abilityreallevelfield ABILITY_RLF_SMALL_DAMAGE_PER_SECOND = ConvertAbilityRealLevelField('Tdg5')
    constant abilityreallevelfield ABILITY_RLF_AIR_TIME_SECONDS_TSP1 = ConvertAbilityRealLevelField('Tsp1')
    constant abilityreallevelfield ABILITY_RLF_MINIMUM_HIT_INTERVAL_SECONDS = ConvertAbilityRealLevelField('Tsp2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_NBF5 = ConvertAbilityRealLevelField('Nbf5')
    constant abilityreallevelfield ABILITY_RLF_MAXIMUM_RANGE = ConvertAbilityRealLevelField('Ebl1')
    constant abilityreallevelfield ABILITY_RLF_MINIMUM_RANGE = ConvertAbilityRealLevelField('Ebl2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_TARGET_EFK1 = ConvertAbilityRealLevelField('Efk1')
    constant abilityreallevelfield ABILITY_RLF_MAXIMUM_TOTAL_DAMAGE = ConvertAbilityRealLevelField('Efk2')
    constant abilityreallevelfield ABILITY_RLF_MAXIMUM_SPEED_ADJUSTMENT = ConvertAbilityRealLevelField('Efk4')
    constant abilityreallevelfield ABILITY_RLF_DECAYING_DAMAGE = ConvertAbilityRealLevelField('Esh1')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_FACTOR_ESH2 = ConvertAbilityRealLevelField('Esh2')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_FACTOR_ESH3 = ConvertAbilityRealLevelField('Esh3')
    constant abilityreallevelfield ABILITY_RLF_DECAY_POWER = ConvertAbilityRealLevelField('Esh4')
    constant abilityreallevelfield ABILITY_RLF_INITIAL_DAMAGE_ESH5 = ConvertAbilityRealLevelField('Esh5')
    constant abilityreallevelfield ABILITY_RLF_MAXIMUM_LIFE_ABSORBED = ConvertAbilityRealLevelField('abs1')
    constant abilityreallevelfield ABILITY_RLF_MAXIMUM_MANA_ABSORBED = ConvertAbilityRealLevelField('abs2')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_INCREASE_BSK1 = ConvertAbilityRealLevelField('bsk1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_INCREASE_BSK2 = ConvertAbilityRealLevelField('bsk2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_TAKEN_INCREASE = ConvertAbilityRealLevelField('bsk3')
    constant abilityreallevelfield ABILITY_RLF_LIFE_PER_UNIT = ConvertAbilityRealLevelField('dvm1')
    constant abilityreallevelfield ABILITY_RLF_MANA_PER_UNIT = ConvertAbilityRealLevelField('dvm2')
    constant abilityreallevelfield ABILITY_RLF_LIFE_PER_BUFF = ConvertAbilityRealLevelField('dvm3')
    constant abilityreallevelfield ABILITY_RLF_MANA_PER_BUFF = ConvertAbilityRealLevelField('dvm4')
    constant abilityreallevelfield ABILITY_RLF_SUMMONED_UNIT_DAMAGE_DVM5 = ConvertAbilityRealLevelField('dvm5')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_FAK1 = ConvertAbilityRealLevelField('fak1')
    constant abilityreallevelfield ABILITY_RLF_MEDIUM_DAMAGE_FACTOR_FAK2 = ConvertAbilityRealLevelField('fak2')
    constant abilityreallevelfield ABILITY_RLF_SMALL_DAMAGE_FACTOR_FAK3 = ConvertAbilityRealLevelField('fak3')
    constant abilityreallevelfield ABILITY_RLF_FULL_DAMAGE_RADIUS_FAK4 = ConvertAbilityRealLevelField('fak4')
    constant abilityreallevelfield ABILITY_RLF_HALF_DAMAGE_RADIUS_FAK5 = ConvertAbilityRealLevelField('fak5')
    constant abilityreallevelfield ABILITY_RLF_EXTRA_DAMAGE_PER_SECOND = ConvertAbilityRealLevelField('liq1')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_REDUCTION_LIQ2 = ConvertAbilityRealLevelField('liq2')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_REDUCTION_LIQ3 = ConvertAbilityRealLevelField('liq3')
    constant abilityreallevelfield ABILITY_RLF_MAGIC_DAMAGE_FACTOR = ConvertAbilityRealLevelField('mim1')
    constant abilityreallevelfield ABILITY_RLF_UNIT_DAMAGE_PER_MANA_POINT = ConvertAbilityRealLevelField('mfl1')
    constant abilityreallevelfield ABILITY_RLF_HERO_DAMAGE_PER_MANA_POINT = ConvertAbilityRealLevelField('mfl2')
    constant abilityreallevelfield ABILITY_RLF_UNIT_MAXIMUM_DAMAGE = ConvertAbilityRealLevelField('mfl3')
    constant abilityreallevelfield ABILITY_RLF_HERO_MAXIMUM_DAMAGE = ConvertAbilityRealLevelField('mfl4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_COOLDOWN = ConvertAbilityRealLevelField('mfl5')
    constant abilityreallevelfield ABILITY_RLF_DISTRIBUTED_DAMAGE_FACTOR_SPL1 = ConvertAbilityRealLevelField('spl1')
    constant abilityreallevelfield ABILITY_RLF_LIFE_REGENERATED = ConvertAbilityRealLevelField('irl1')
    constant abilityreallevelfield ABILITY_RLF_MANA_REGENERATED = ConvertAbilityRealLevelField('irl2')
    constant abilityreallevelfield ABILITY_RLF_MANA_LOSS_PER_UNIT_IDC1 = ConvertAbilityRealLevelField('idc1')
    constant abilityreallevelfield ABILITY_RLF_SUMMONED_UNIT_DAMAGE_IDC2 = ConvertAbilityRealLevelField('idc2')
    constant abilityreallevelfield ABILITY_RLF_ACTIVATION_DELAY_IMO2 = ConvertAbilityRealLevelField('imo2')
    constant abilityreallevelfield ABILITY_RLF_LURE_INTERVAL_SECONDS = ConvertAbilityRealLevelField('imo3')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_ISR1 = ConvertAbilityRealLevelField('isr1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_REDUCTION_ISR2 = ConvertAbilityRealLevelField('isr2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_IPV1 = ConvertAbilityRealLevelField('ipv1')
    constant abilityreallevelfield ABILITY_RLF_LIFE_STEAL_AMOUNT = ConvertAbilityRealLevelField('ipv2')
    constant abilityreallevelfield ABILITY_RLF_LIFE_RESTORED_FACTOR = ConvertAbilityRealLevelField('ast1')
    constant abilityreallevelfield ABILITY_RLF_MANA_RESTORED_FACTOR = ConvertAbilityRealLevelField('ast2')
    constant abilityreallevelfield ABILITY_RLF_ATTACH_DELAY = ConvertAbilityRealLevelField('gra1')
    constant abilityreallevelfield ABILITY_RLF_REMOVE_DELAY = ConvertAbilityRealLevelField('gra2')
    constant abilityreallevelfield ABILITY_RLF_HERO_REGENERATION_DELAY = ConvertAbilityRealLevelField('Nsa2')
    constant abilityreallevelfield ABILITY_RLF_UNIT_REGENERATION_DELAY = ConvertAbilityRealLevelField('Nsa3')
    constant abilityreallevelfield ABILITY_RLF_MAGIC_DAMAGE_REDUCTION_NSA4 = ConvertAbilityRealLevelField('Nsa4')
    constant abilityreallevelfield ABILITY_RLF_HIT_POINTS_PER_SECOND_NSA5 = ConvertAbilityRealLevelField('Nsa5')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_TO_SUMMONED_UNITS_IXS1 = ConvertAbilityRealLevelField('Ixs1')
    constant abilityreallevelfield ABILITY_RLF_MAGIC_DAMAGE_REDUCTION_IXS2 = ConvertAbilityRealLevelField('Ixs2')
    constant abilityreallevelfield ABILITY_RLF_SUMMONED_UNIT_DURATION = ConvertAbilityRealLevelField('Npa6')
    constant abilityreallevelfield ABILITY_RLF_SHIELD_COOLDOWN_TIME = ConvertAbilityRealLevelField('Nse1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_NDO1 = ConvertAbilityRealLevelField('Ndo1')
    constant abilityreallevelfield ABILITY_RLF_SUMMONED_UNIT_DURATION_SECONDS_NDO3 = ConvertAbilityRealLevelField('Ndo3')
    constant abilityreallevelfield ABILITY_RLF_MEDIUM_DAMAGE_RADIUS_FLK1 = ConvertAbilityRealLevelField('flk1')
    constant abilityreallevelfield ABILITY_RLF_SMALL_DAMAGE_RADIUS_FLK2 = ConvertAbilityRealLevelField('flk2')
    constant abilityreallevelfield ABILITY_RLF_FULL_DAMAGE_AMOUNT_FLK3 = ConvertAbilityRealLevelField('flk3')
    constant abilityreallevelfield ABILITY_RLF_MEDIUM_DAMAGE_AMOUNT = ConvertAbilityRealLevelField('flk4')
    constant abilityreallevelfield ABILITY_RLF_SMALL_DAMAGE_AMOUNT = ConvertAbilityRealLevelField('flk5')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_REDUCTION_PERCENT_HBN1 = ConvertAbilityRealLevelField('Hbn1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_REDUCTION_PERCENT_HBN2 = ConvertAbilityRealLevelField('Hbn2')
    constant abilityreallevelfield ABILITY_RLF_MAX_MANA_DRAINED_UNITS = ConvertAbilityRealLevelField('fbk1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_RATIO_UNITS_PERCENT = ConvertAbilityRealLevelField('fbk2')
    constant abilityreallevelfield ABILITY_RLF_MAX_MANA_DRAINED_HEROS = ConvertAbilityRealLevelField('fbk3')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_RATIO_HEROS_PERCENT = ConvertAbilityRealLevelField('fbk4')
    constant abilityreallevelfield ABILITY_RLF_SUMMONED_DAMAGE = ConvertAbilityRealLevelField('fbk5')
    constant abilityreallevelfield ABILITY_RLF_DISTRIBUTED_DAMAGE_FACTOR_NCA1 = ConvertAbilityRealLevelField('nca1')
    constant abilityreallevelfield ABILITY_RLF_INITIAL_DAMAGE_PXF1 = ConvertAbilityRealLevelField('pxf1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_PXF2 = ConvertAbilityRealLevelField('pxf2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PER_SECOND_MLS1 = ConvertAbilityRealLevelField('mls1')
    constant abilityreallevelfield ABILITY_RLF_BEAST_COLLISION_RADIUS = ConvertAbilityRealLevelField('Nst2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_AMOUNT_NST3 = ConvertAbilityRealLevelField('Nst3')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_RADIUS = ConvertAbilityRealLevelField('Nst4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_DELAY = ConvertAbilityRealLevelField('Nst5')
    constant abilityreallevelfield ABILITY_RLF_FOLLOW_THROUGH_TIME = ConvertAbilityRealLevelField('Ncl1')
    constant abilityreallevelfield ABILITY_RLF_ART_DURATION = ConvertAbilityRealLevelField('Ncl4')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_REDUCTION_PERCENT_NAB1 = ConvertAbilityRealLevelField('Nab1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_REDUCTION_PERCENT_NAB2 = ConvertAbilityRealLevelField('Nab2')
    constant abilityreallevelfield ABILITY_RLF_PRIMARY_DAMAGE = ConvertAbilityRealLevelField('Nab4')
    constant abilityreallevelfield ABILITY_RLF_SECONDARY_DAMAGE = ConvertAbilityRealLevelField('Nab5')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_INTERVAL_NAB6 = ConvertAbilityRealLevelField('Nab6')
    constant abilityreallevelfield ABILITY_RLF_GOLD_COST_FACTOR = ConvertAbilityRealLevelField('Ntm1')
    constant abilityreallevelfield ABILITY_RLF_LUMBER_COST_FACTOR = ConvertAbilityRealLevelField('Ntm2')
    constant abilityreallevelfield ABILITY_RLF_MOVE_SPEED_BONUS_NEG1 = ConvertAbilityRealLevelField('Neg1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_NEG2 = ConvertAbilityRealLevelField('Neg2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_AMOUNT_NCS1 = ConvertAbilityRealLevelField('Ncs1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_INTERVAL_NCS2 = ConvertAbilityRealLevelField('Ncs2')
    constant abilityreallevelfield ABILITY_RLF_MAX_DAMAGE_NCS4 = ConvertAbilityRealLevelField('Ncs4')
    constant abilityreallevelfield ABILITY_RLF_BUILDING_DAMAGE_FACTOR_NCS5 = ConvertAbilityRealLevelField('Ncs5')
    constant abilityreallevelfield ABILITY_RLF_EFFECT_DURATION = ConvertAbilityRealLevelField('Ncs6')
    constant abilityreallevelfield ABILITY_RLF_SPAWN_INTERVAL_NSY1 = ConvertAbilityRealLevelField('Nsy1')
    constant abilityreallevelfield ABILITY_RLF_SPAWN_UNIT_DURATION = ConvertAbilityRealLevelField('Nsy3')
    constant abilityreallevelfield ABILITY_RLF_SPAWN_UNIT_OFFSET = ConvertAbilityRealLevelField('Nsy4')
    constant abilityreallevelfield ABILITY_RLF_LEASH_RANGE_NSY5 = ConvertAbilityRealLevelField('Nsy5')
    constant abilityreallevelfield ABILITY_RLF_SPAWN_INTERVAL_NFY1 = ConvertAbilityRealLevelField('Nfy1')
    constant abilityreallevelfield ABILITY_RLF_LEASH_RANGE_NFY2 = ConvertAbilityRealLevelField('Nfy2')
    constant abilityreallevelfield ABILITY_RLF_CHANCE_TO_DEMOLISH = ConvertAbilityRealLevelField('Nde1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_MULTIPLIER_BUILDINGS = ConvertAbilityRealLevelField('Nde2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_MULTIPLIER_UNITS = ConvertAbilityRealLevelField('Nde3')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_MULTIPLIER_HEROES = ConvertAbilityRealLevelField('Nde4')
    constant abilityreallevelfield ABILITY_RLF_BONUS_DAMAGE_MULTIPLIER = ConvertAbilityRealLevelField('Nic1')
    constant abilityreallevelfield ABILITY_RLF_DEATH_DAMAGE_FULL_AMOUNT = ConvertAbilityRealLevelField('Nic2')
    constant abilityreallevelfield ABILITY_RLF_DEATH_DAMAGE_FULL_AREA = ConvertAbilityRealLevelField('Nic3')
    constant abilityreallevelfield ABILITY_RLF_DEATH_DAMAGE_HALF_AMOUNT = ConvertAbilityRealLevelField('Nic4')
    constant abilityreallevelfield ABILITY_RLF_DEATH_DAMAGE_HALF_AREA = ConvertAbilityRealLevelField('Nic5')
    constant abilityreallevelfield ABILITY_RLF_DEATH_DAMAGE_DELAY = ConvertAbilityRealLevelField('Nic6')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_AMOUNT_NSO1 = ConvertAbilityRealLevelField('Nso1')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PERIOD = ConvertAbilityRealLevelField('Nso2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PENALTY = ConvertAbilityRealLevelField('Nso3')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_REDUCTION_PERCENT_NSO4 = ConvertAbilityRealLevelField('Nso4')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_REDUCTION_PERCENT_NSO5 = ConvertAbilityRealLevelField('Nso5')
    constant abilityreallevelfield ABILITY_RLF_SPLIT_DELAY = ConvertAbilityRealLevelField('Nlm2')
    constant abilityreallevelfield ABILITY_RLF_MAX_HITPOINT_FACTOR = ConvertAbilityRealLevelField('Nlm4')
    constant abilityreallevelfield ABILITY_RLF_LIFE_DURATION_SPLIT_BONUS = ConvertAbilityRealLevelField('Nlm5')
    constant abilityreallevelfield ABILITY_RLF_WAVE_INTERVAL = ConvertAbilityRealLevelField('Nvc3')
    constant abilityreallevelfield ABILITY_RLF_BUILDING_DAMAGE_FACTOR_NVC4 = ConvertAbilityRealLevelField('Nvc4')
    constant abilityreallevelfield ABILITY_RLF_FULL_DAMAGE_AMOUNT_NVC5 = ConvertAbilityRealLevelField('Nvc5')
    constant abilityreallevelfield ABILITY_RLF_HALF_DAMAGE_FACTOR = ConvertAbilityRealLevelField('Nvc6')
    constant abilityreallevelfield ABILITY_RLF_INTERVAL_BETWEEN_PULSES = ConvertAbilityRealLevelField('Tau5')
    constant abilityreallevelfield ABILITY_RLF_ALLY_HEALING_PER_SECOND = ConvertAbilityRealLevelField('hcr1')
    constant abilityreallevelfield ABILITY_RLF_ENEMY_DAMAGE_PER_SECOND = ConvertAbilityRealLevelField('hcr2')
    constant abilityreallevelfield ABILITY_RLF_ENEMY_HEALING_REDUCTION_PERCENT = ConvertAbilityRealLevelField('hcr3')
    constant abilityreallevelfield ABILITY_RLF_ALLY_HEALING_BASE = ConvertAbilityRealLevelField('hcl1')
    constant abilityreallevelfield ABILITY_RLF_HEALING_PER_DEBUFF_REMOVED = ConvertAbilityRealLevelField('hcl2')
    constant abilityreallevelfield ABILITY_RLF_ALLY_BUFF_DURATION = ConvertAbilityRealLevelField('hcl3')
    constant abilityreallevelfield ABILITY_RLF_ALLY_DAMAGE_BONUS_PERCENT_BASE = ConvertAbilityRealLevelField('hcl4')
    constant abilityreallevelfield ABILITY_RLF_ALLY_DAMAGE_BONUS_PERCENT_PER_DEBUFF_REMOVED = ConvertAbilityRealLevelField('hcl5')
    constant abilityreallevelfield ABILITY_RLF_ENEMY_STUN_DURATION = ConvertAbilityRealLevelField('hcl6')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_TO_SUMMONS = ConvertAbilityRealLevelField('hcl7')
    constant abilityreallevelfield ABILITY_RLF_ALLY_PERCENT_MAGIC_RESIST_INCREASE = ConvertAbilityRealLevelField('hsa1')
    constant abilityreallevelfield ABILITY_RLF_ALLY_PERCENT_HEALING_INCREASE = ConvertAbilityRealLevelField('hsa2')
    constant abilityreallevelfield ABILITY_RLF_ALLY_PERCENT_COOLDOWN_DECREASE = ConvertAbilityRealLevelField('hsa3')
    constant abilityreallevelfield ABILITY_RLF_ENEMY_PERCENT_MAGIC_RESIST_DECREASE = ConvertAbilityRealLevelField('hsa4')
    constant abilityreallevelfield ABILITY_RLF_ENEMY_PERCENT_HEALING_DECREASE = ConvertAbilityRealLevelField('hsa5')
    constant abilityreallevelfield ABILITY_RLF_ENEMY_PERCENT_COOLDOWN_INCREASE = ConvertAbilityRealLevelField('hsa6')
    constant abilityreallevelfield ABILITY_RLF_ALLY_FLAT_MANA_REGEN = ConvertAbilityRealLevelField('hsa7')
    constant abilityreallevelfield ABILITY_RLF_DASH_SPEED = ConvertAbilityRealLevelField('chr1')
    constant abilityreallevelfield ABILITY_RLF_DASH_DAMAGE = ConvertAbilityRealLevelField('chr2')
    constant abilityreallevelfield ABILITY_RLF_BONUS_CRITICAL_STRIKE = ConvertAbilityRealLevelField('chr3')
    constant abilityreallevelfield ABILITY_RLF_NORMAL_BONUS_CRITICAL_STRIKE_DURATION = ConvertAbilityRealLevelField('chr4')
    constant abilityreallevelfield ABILITY_RLF_HERO_BONUS_CRITICAL_STRIKE_DURATION = ConvertAbilityRealLevelField('chr5')
    constant abilityreallevelfield ABILITY_RLF_STUN_DURATION_ENS4 = ConvertAbilityRealLevelField('Ens4')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_REDUCTION_PERCENT_ENS5 = ConvertAbilityRealLevelField('Ens5')
    constant abilityreallevelfield ABILITY_RLF_BONUS_DAMAGE_TAKEN_PERCENT_ENS6 = ConvertAbilityRealLevelField('Ens6')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_SWP1 = ConvertAbilityRealLevelField('swp1')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_DISTANCE_SWP2 = ConvertAbilityRealLevelField('swp2')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_ANGLE_SWP3 = ConvertAbilityRealLevelField('swp3')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_DELAY_SWP4 = ConvertAbilityRealLevelField('swp4')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_HSL1 = ConvertAbilityRealLevelField('hsl1')
    constant abilityreallevelfield ABILITY_RLF_BONUS_DAMAGE_PERCENT_AGAINST_DEBUFFED = ConvertAbilityRealLevelField('hsl2')
    constant abilityreallevelfield ABILITY_RLF_HEAL_PERCENT_ON_DAMAGE_DEALT = ConvertAbilityRealLevelField('hsl4')
    constant abilityreallevelfield ABILITY_RLF_TARGET_INTERSECT_RADIUS = ConvertAbilityRealLevelField('chra')
    constant abilityreallevelfield ABILITY_RLF_BURN_DAMAGE = ConvertAbilityRealLevelField('hsf1')
    constant abilityreallevelfield ABILITY_RLF_BURN_DAMAGE_PULSE_FREQUENCY = ConvertAbilityRealLevelField('hsf2')
    constant abilityreallevelfield ABILITY_RLF_BONUS_DAMAGE_TO_SUMMONS = ConvertAbilityRealLevelField('hsf3')
    constant abilityreallevelfield ABILITY_RLF_HEAL_AMOUNT_TO_ALLY_UNITS = ConvertAbilityRealLevelField('hsf4')
    constant abilityreallevelfield ABILITY_RLF_DEFENSE_HIC1 = ConvertAbilityRealLevelField('hic1')
    constant abilityreallevelfield ABILITY_RLF_SPELL_DAMAGE_RESISTANCE = ConvertAbilityRealLevelField('hic2')
    constant abilityreallevelfield ABILITY_RLF_HEALING_HIC4 = ConvertAbilityRealLevelField('hic4')
    constant abilityreallevelfield ABILITY_RLF_EXPLOSION_DAMAGE = ConvertAbilityRealLevelField('hmc2')
    constant abilityreallevelfield ABILITY_RLF_HEALING_PER_TARGET_HIT = ConvertAbilityRealLevelField('swp6')
    constant abilityreallevelfield ABILITY_RLF_ARMOR_REDUCTION_SWP8 = ConvertAbilityRealLevelField('swp8')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_PERCENT_OF_TARGET_MAX_HEALTH = ConvertAbilityRealLevelField('swpa')
    constant abilityreallevelfield ABILITY_RLF_COOLDOWN_REDUCTION_ON_HIT = ConvertAbilityRealLevelField('swpb')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BONUS_HHR1 = ConvertAbilityRealLevelField('hhr1')
    constant abilityreallevelfield ABILITY_RLF_STUN_DURATION_NORMAL = ConvertAbilityRealLevelField('hhr2')
    constant abilityreallevelfield ABILITY_RLF_STUN_DURATION_HERO = ConvertAbilityRealLevelField('hhr3')
    constant abilityreallevelfield ABILITY_RLF_BONUS_DAMAGE_DEBUFF_DURATION_NORMAL = ConvertAbilityRealLevelField('hhr4')
    constant abilityreallevelfield ABILITY_RLF_BONUS_DAMAGE_DEBUFF_DURATION_HERO = ConvertAbilityRealLevelField('hhr5')
    constant abilityreallevelfield ABILITY_RLF_DEBUFF_BONUS_DAMAGE_RECEIVED_PERCENT = ConvertAbilityRealLevelField('hhr6')
    constant abilityreallevelfield ABILITY_RLF_DEFENSE_INCREASE = ConvertAbilityRealLevelField('hgr1')
    constant abilityreallevelfield ABILITY_RLF_DEFENSE_CAP = ConvertAbilityRealLevelField('hgr2')
    constant abilityreallevelfield ABILITY_RLF_MAGIC_RESISTANCE_AT_CAP = ConvertAbilityRealLevelField('hgr3')
    constant abilityreallevelfield ABILITY_RLF_BONUS_ATTACK_DAMAGE_PERCENT_AT_CAP = ConvertAbilityRealLevelField('hgr4')
    constant abilityreallevelfield ABILITY_RLF_ARMOR_REDUCTION_DURATION_NORMAL = ConvertAbilityRealLevelField('swpc')
    constant abilityreallevelfield ABILITY_RLF_ARMOR_REDUCTION_DURATION_HERO = ConvertAbilityRealLevelField('swpd')
    constant abilityreallevelfield ABILITY_RLF_ALLY_INSTANT_HEAL = ConvertAbilityRealLevelField('sol1')
    constant abilityreallevelfield ABILITY_RLF_ALLY_HEAL_PER_SECOND = ConvertAbilityRealLevelField('sol2')
    constant abilityreallevelfield ABILITY_RLF_ALLY_MANA_RESTORE = ConvertAbilityRealLevelField('sol3')
    constant abilityreallevelfield ABILITY_RLF_ALLY_PASSIVE_COOLDOWN = ConvertAbilityRealLevelField('sol4')
    constant abilityreallevelfield ABILITY_RLF_ALLY_PASSIVE_DURATION = ConvertAbilityRealLevelField('sol5')
    constant abilityreallevelfield ABILITY_RLF_PASSIVE_RADIUS = ConvertAbilityRealLevelField('slrd')
    constant abilityreallevelfield ABILITY_RLF_MIND_CONTROL_DURATION_NORMAL = ConvertAbilityRealLevelField('mcdr')
    constant abilityreallevelfield ABILITY_RLF_EXPLOSION_RADIUS_MCRD = ConvertAbilityRealLevelField('mcrd')
    constant abilityreallevelfield ABILITY_RLF_EXPLOSION_RADIUS_SFRD = ConvertAbilityRealLevelField('sfrd')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_REDUCTION_PERCENT_BLD1 = ConvertAbilityRealLevelField('bld1')
    constant abilityreallevelfield ABILITY_RLF_MOVEMENT_SPEED_REDUCTION_PERCENT_BLD2 = ConvertAbilityRealLevelField('bld2')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_INCREASE_PERCENT_BLD3 = ConvertAbilityRealLevelField('bld3')
    constant abilityreallevelfield ABILITY_RLF_ON_DAMAGE_TAKEN_BONUS_DURATION = ConvertAbilityRealLevelField('bld4')
    constant abilityreallevelfield ABILITY_RLF_SWEEP_COOLDOWN_REDUCTION_ON_HIT = ConvertAbilityRealLevelField('bld5')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_REFLECTION_PERCENT = ConvertAbilityRealLevelField('bld6')
    constant abilityreallevelfield ABILITY_RLF_FLAT_DAMAGE_REFLECTION = ConvertAbilityRealLevelField('bld7')
    constant abilityreallevelfield ABILITY_RLF_ABILITY_SPEED_INCREASE_PERCENT = ConvertAbilityRealLevelField('bld8')
    constant abilityreallevelfield ABILITY_RLF_SHIELD_HEALTH = ConvertAbilityRealLevelField('hhc1')
    constant abilityreallevelfield ABILITY_RLF_SHIELD_REFLECT_PERCENT = ConvertAbilityRealLevelField('hhc2')
    constant abilityreallevelfield ABILITY_RLF_SHIELD_DURATION = ConvertAbilityRealLevelField('hhc3')
    constant abilityreallevelfield ABILITY_RLF_TAUNTED_DEFENSE_REDUCTION = ConvertAbilityRealLevelField('hhc4')
    constant abilityreallevelfield ABILITY_RLF_BONUS_ATTACK_SPEED_PERCENT_HGH1 = ConvertAbilityRealLevelField('hgh1')
    constant abilityreallevelfield ABILITY_RLF_BONUS_MOVE_SPEED_PERCENT_HGH2 = ConvertAbilityRealLevelField('hgh2')
    constant abilityreallevelfield ABILITY_RLF_BONUS_CRITICAL_HIT_PERCENT = ConvertAbilityRealLevelField('hgh3')
    constant abilityreallevelfield ABILITY_RLF_BONUS_CRITICAL_DAMAGE_PERCENT = ConvertAbilityRealLevelField('hgh4')
    constant abilityreallevelfield ABILITY_RLF_MANA_PER_SECOND_HGH6 = ConvertAbilityRealLevelField('hgh6')
    constant abilityreallevelfield ABILITY_RLF_BONUS_COOLDOWN_REDUCTION_PERCENT = ConvertAbilityRealLevelField('hgh7')
    constant abilityreallevelfield ABILITY_RLF_BONUS_DAMAGE_UBR1 = ConvertAbilityRealLevelField('ubr1')
    constant abilityreallevelfield ABILITY_RLF_BONUS_DAMAGE_DURATION_UBR2 = ConvertAbilityRealLevelField('ubr2')
    constant abilityreallevelfield ABILITY_RLF_CHARGE_REGEN_TIME_UBR4 = ConvertAbilityRealLevelField('ubr4')
    constant abilityreallevelfield ABILITY_RLF_ALLY_MANA_PER_SECOND = ConvertAbilityRealLevelField('ula1')
    constant abilityreallevelfield ABILITY_RLF_ALLY_HEALING_PER_SECOND_ULA2 = ConvertAbilityRealLevelField('ula2')
    constant abilityreallevelfield ABILITY_RLF_ALLY_SPELL_RESIST_PERCENT = ConvertAbilityRealLevelField('ula3')
    constant abilityreallevelfield ABILITY_RLF_ALLY_SPELL_AMP_PERCENT = ConvertAbilityRealLevelField('ula4')
    constant abilityreallevelfield ABILITY_RLF_ALLY_SPELL_CRIT_HIT_PERCENT = ConvertAbilityRealLevelField('ula5')
    constant abilityreallevelfield ABILITY_RLF_ALLY_MOVEMENT_SPEED_PERCENT = ConvertAbilityRealLevelField('ula6')
    constant abilityreallevelfield ABILITY_RLF_ENEMY_MANA_PER_SECOND = ConvertAbilityRealLevelField('ula7')
    constant abilityreallevelfield ABILITY_RLF_ENEMY_DAMAGE_PER_SECOND_ULA8 = ConvertAbilityRealLevelField('ula8')
    constant abilityreallevelfield ABILITY_RLF_FLAT_MANA_GAIN = ConvertAbilityRealLevelField('bns6')
    constant abilityreallevelfield ABILITY_RLF_HEALING_RADIUS = ConvertAbilityRealLevelField('bns7')
    constant abilityreallevelfield ABILITY_RLF_FLAT_DAMAGE_UDB1 = ConvertAbilityRealLevelField('udb1')
    constant abilityreallevelfield ABILITY_RLF_PERCENT_DAMAGE_UDB2 = ConvertAbilityRealLevelField('udb2')
    constant abilityreallevelfield ABILITY_RLF_BONUS_ATTACK_SPEED_PER_ATTACK = ConvertAbilityRealLevelField('udb4')
    constant abilityreallevelfield ABILITY_RLF_CHARGE_REGEN_TIME_UWF2 = ConvertAbilityRealLevelField('uwf2')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_UWF3 = ConvertAbilityRealLevelField('uwf3')
    constant abilityreallevelfield ABILITY_RLF_COOLDOWN_REDUCTION_ON_AUTO_ATTACK = ConvertAbilityRealLevelField('uwf5')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_REDUCTION_DURATION_NORMAL = ConvertAbilityRealLevelField('swpe')
    constant abilityreallevelfield ABILITY_RLF_ATTACK_SPEED_REDUCTION_DURATION_HERO = ConvertAbilityRealLevelField('swpf')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BY_TARGET_MAX_HEALTH_DURATION_NORMAL = ConvertAbilityRealLevelField('swpg')
    constant abilityreallevelfield ABILITY_RLF_DAMAGE_BY_TARGET_MAX_HEALTH_DURATION_HERO = ConvertAbilityRealLevelField('swph')
    constant abilitybooleanlevelfield ABILITY_BLF_PERCENT_BONUS_HAB2 = ConvertAbilityBooleanLevelField('Hab2')
    constant abilitybooleanlevelfield ABILITY_BLF_USE_TELEPORT_CLUSTERING_HMT3 = ConvertAbilityBooleanLevelField('Hmt3')
    constant abilitybooleanlevelfield ABILITY_BLF_NEVER_MISS_OCR5 = ConvertAbilityBooleanLevelField('Ocr5')
    constant abilitybooleanlevelfield ABILITY_BLF_EXCLUDE_ITEM_DAMAGE = ConvertAbilityBooleanLevelField('Ocr6')
    constant abilitybooleanlevelfield ABILITY_BLF_BACKSTAB_DAMAGE = ConvertAbilityBooleanLevelField('Owk4')
    constant abilitybooleanlevelfield ABILITY_BLF_INHERIT_UPGRADES_UAN3 = ConvertAbilityBooleanLevelField('Uan3')
    constant abilitybooleanlevelfield ABILITY_BLF_MANA_CONVERSION_AS_PERCENT = ConvertAbilityBooleanLevelField('Udp3')
    constant abilitybooleanlevelfield ABILITY_BLF_LIFE_CONVERSION_AS_PERCENT = ConvertAbilityBooleanLevelField('Udp4')
    constant abilitybooleanlevelfield ABILITY_BLF_LEAVE_TARGET_ALIVE = ConvertAbilityBooleanLevelField('Udp5')
    constant abilitybooleanlevelfield ABILITY_BLF_PERCENT_BONUS_UAU3 = ConvertAbilityBooleanLevelField('Uau3')
    constant abilitybooleanlevelfield ABILITY_BLF_DAMAGE_IS_PERCENT_RECEIVED = ConvertAbilityBooleanLevelField('Eah2')
    constant abilitybooleanlevelfield ABILITY_BLF_MELEE_BONUS = ConvertAbilityBooleanLevelField('Ear2')
    constant abilitybooleanlevelfield ABILITY_BLF_RANGED_BONUS = ConvertAbilityBooleanLevelField('Ear3')
    constant abilitybooleanlevelfield ABILITY_BLF_FLAT_BONUS = ConvertAbilityBooleanLevelField('Ear4')
    constant abilitybooleanlevelfield ABILITY_BLF_NEVER_MISS_HBH5 = ConvertAbilityBooleanLevelField('Hbh5')
    constant abilitybooleanlevelfield ABILITY_BLF_PERCENT_BONUS_HAD2 = ConvertAbilityBooleanLevelField('Had2')
    constant abilitybooleanlevelfield ABILITY_BLF_CAN_DEACTIVATE = ConvertAbilityBooleanLevelField('Hds1')
    constant abilitybooleanlevelfield ABILITY_BLF_RAISED_UNITS_ARE_INVULNERABLE = ConvertAbilityBooleanLevelField('Hre2')
    constant abilitybooleanlevelfield ABILITY_BLF_PERCENTAGE_OAR2 = ConvertAbilityBooleanLevelField('Oar2')
    constant abilitybooleanlevelfield ABILITY_BLF_SUMMON_BUSY_UNITS = ConvertAbilityBooleanLevelField('Btl2')
    constant abilitybooleanlevelfield ABILITY_BLF_CREATES_BLIGHT = ConvertAbilityBooleanLevelField('Bli2')
    constant abilitybooleanlevelfield ABILITY_BLF_EXPLODES_ON_DEATH = ConvertAbilityBooleanLevelField('Sds6')
    constant abilitybooleanlevelfield ABILITY_BLF_ALWAYS_AUTOCAST_FAE2 = ConvertAbilityBooleanLevelField('Fae2')
    constant abilitybooleanlevelfield ABILITY_BLF_REGENERATE_ONLY_AT_NIGHT = ConvertAbilityBooleanLevelField('Mbt5')
    constant abilitybooleanlevelfield ABILITY_BLF_SHOW_SELECT_UNIT_BUTTON = ConvertAbilityBooleanLevelField('Neu3')
    constant abilitybooleanlevelfield ABILITY_BLF_SHOW_UNIT_INDICATOR = ConvertAbilityBooleanLevelField('Neu4')
    constant abilitybooleanlevelfield ABILITY_BLF_CHARGE_OWNING_PLAYER = ConvertAbilityBooleanLevelField('Ans6')
    constant abilitybooleanlevelfield ABILITY_BLF_PERCENTAGE_ARM2 = ConvertAbilityBooleanLevelField('Arm2')
    constant abilitybooleanlevelfield ABILITY_BLF_TARGET_IS_INVULNERABLE = ConvertAbilityBooleanLevelField('Pos3')
    constant abilitybooleanlevelfield ABILITY_BLF_TARGET_IS_MAGIC_IMMUNE = ConvertAbilityBooleanLevelField('Pos4')
    constant abilitybooleanlevelfield ABILITY_BLF_KILL_ON_CASTER_DEATH = ConvertAbilityBooleanLevelField('Ucb6')
    constant abilitybooleanlevelfield ABILITY_BLF_NO_TARGET_REQUIRED_REJ4 = ConvertAbilityBooleanLevelField('Rej4')
    constant abilitybooleanlevelfield ABILITY_BLF_ACCEPTS_GOLD = ConvertAbilityBooleanLevelField('Rtn1')
    constant abilitybooleanlevelfield ABILITY_BLF_ACCEPTS_LUMBER = ConvertAbilityBooleanLevelField('Rtn2')
    constant abilitybooleanlevelfield ABILITY_BLF_PREFER_HOSTILES_ROA5 = ConvertAbilityBooleanLevelField('Roa5')
    constant abilitybooleanlevelfield ABILITY_BLF_PREFER_FRIENDLIES_ROA6 = ConvertAbilityBooleanLevelField('Roa6')
    constant abilitybooleanlevelfield ABILITY_BLF_ROOTED_TURNING = ConvertAbilityBooleanLevelField('Roo3')
    constant abilitybooleanlevelfield ABILITY_BLF_ALWAYS_AUTOCAST_SLO3 = ConvertAbilityBooleanLevelField('Slo3')
    constant abilitybooleanlevelfield ABILITY_BLF_HIDE_BUTTON = ConvertAbilityBooleanLevelField('Ihid')
    constant abilitybooleanlevelfield ABILITY_BLF_USE_TELEPORT_CLUSTERING_ITP2 = ConvertAbilityBooleanLevelField('Itp2')
    constant abilitybooleanlevelfield ABILITY_BLF_IMMUNE_TO_MORPH_EFFECTS = ConvertAbilityBooleanLevelField('Eth1')
    constant abilitybooleanlevelfield ABILITY_BLF_DOES_NOT_BLOCK_BUILDINGS = ConvertAbilityBooleanLevelField('Eth2')
    constant abilitybooleanlevelfield ABILITY_BLF_AUTO_ACQUIRE_ATTACK_TARGETS = ConvertAbilityBooleanLevelField('Gho1')
    constant abilitybooleanlevelfield ABILITY_BLF_IMMUNE_TO_MORPH_EFFECTS_GHO2 = ConvertAbilityBooleanLevelField('Gho2')
    constant abilitybooleanlevelfield ABILITY_BLF_DO_NOT_BLOCK_BUILDINGS = ConvertAbilityBooleanLevelField('Gho3')
    constant abilitybooleanlevelfield ABILITY_BLF_INCLUDE_RANGED_DAMAGE = ConvertAbilityBooleanLevelField('Ssk4')
    constant abilitybooleanlevelfield ABILITY_BLF_INCLUDE_MELEE_DAMAGE = ConvertAbilityBooleanLevelField('Ssk5')
    constant abilitybooleanlevelfield ABILITY_BLF_MOVE_TO_PARTNER = ConvertAbilityBooleanLevelField('coa2')
    constant abilitybooleanlevelfield ABILITY_BLF_CAN_BE_DISPELLED = ConvertAbilityBooleanLevelField('cyc1')
    constant abilitybooleanlevelfield ABILITY_BLF_IGNORE_FRIENDLY_BUFFS = ConvertAbilityBooleanLevelField('dvm6')
    constant abilitybooleanlevelfield ABILITY_BLF_DROP_ITEMS_ON_DEATH = ConvertAbilityBooleanLevelField('inv2')
    constant abilitybooleanlevelfield ABILITY_BLF_CAN_USE_ITEMS = ConvertAbilityBooleanLevelField('inv3')
    constant abilitybooleanlevelfield ABILITY_BLF_CAN_GET_ITEMS = ConvertAbilityBooleanLevelField('inv4')
    constant abilitybooleanlevelfield ABILITY_BLF_CAN_DROP_ITEMS = ConvertAbilityBooleanLevelField('inv5')
    constant abilitybooleanlevelfield ABILITY_BLF_REPAIRS_ALLOWED = ConvertAbilityBooleanLevelField('liq4')
    constant abilitybooleanlevelfield ABILITY_BLF_CASTER_ONLY_SPLASH = ConvertAbilityBooleanLevelField('mfl6')
    constant abilitybooleanlevelfield ABILITY_BLF_NO_TARGET_REQUIRED_IRL4 = ConvertAbilityBooleanLevelField('irl4')
    constant abilitybooleanlevelfield ABILITY_BLF_DISPEL_ON_ATTACK = ConvertAbilityBooleanLevelField('irl5')
    constant abilitybooleanlevelfield ABILITY_BLF_AMOUNT_IS_RAW_VALUE = ConvertAbilityBooleanLevelField('ipv3')
    constant abilitybooleanlevelfield ABILITY_BLF_SHARED_SPELL_COOLDOWN = ConvertAbilityBooleanLevelField('spb2')
    constant abilitybooleanlevelfield ABILITY_BLF_SLEEP_ONCE = ConvertAbilityBooleanLevelField('sla1')
    constant abilitybooleanlevelfield ABILITY_BLF_ALLOW_ON_ANY_PLAYER_SLOT = ConvertAbilityBooleanLevelField('sla2')
    constant abilitybooleanlevelfield ABILITY_BLF_DISABLE_OTHER_ABILITIES = ConvertAbilityBooleanLevelField('Ncl5')
    constant abilitybooleanlevelfield ABILITY_BLF_ALLOW_BOUNTY = ConvertAbilityBooleanLevelField('Ntm4')
    constant abilitybooleanlevelfield ABILITY_BLF_REMOVE_BUFFS_ON_ABILITY_START = ConvertAbilityBooleanLevelField('chr6')
    constant abilitybooleanlevelfield ABILITY_BLF_SILENCES_WHEN_ENSNARED = ConvertAbilityBooleanLevelField('Ens7')
    constant abilitybooleanlevelfield ABILITY_BLF_REFRESH_COOLDOWN_ON_KILL_HSL3 = ConvertAbilityBooleanLevelField('hsl3')
    constant abilitybooleanlevelfield ABILITY_BLF_ENABLE_CHAIN_EXPLOSION = ConvertAbilityBooleanLevelField('hsf5')
    constant abilitybooleanlevelfield ABILITY_BLF_DISPEL_MAGIC_BONUS_DAMAGE_TO_SUMMONS = ConvertAbilityBooleanLevelField('hsf6')
    constant abilitybooleanlevelfield ABILITY_BLF_REMOVES_NEGATIVE_DEBUFFS = ConvertAbilityBooleanLevelField('hic3')
    constant abilitybooleanlevelfield ABILITY_BLF_REFRESH_COOLDOWN_ON_KILL_HHR7 = ConvertAbilityBooleanLevelField('hhr7')
    constant abilitybooleanlevelfield ABILITY_BLF_MAKES_UNITS_UNDYING = ConvertAbilityBooleanLevelField('hgh5')
    constant abilitystringlevelfield ABILITY_SLF_ICON_NORMAL = ConvertAbilityStringLevelField('aart')
    constant abilitystringlevelfield ABILITY_SLF_CASTER = ConvertAbilityStringLevelField('acat')
    constant abilitystringlevelfield ABILITY_SLF_TARGET = ConvertAbilityStringLevelField('atat')
    constant abilitystringlevelfield ABILITY_SLF_SPECIAL = ConvertAbilityStringLevelField('asat')
    constant abilitystringlevelfield ABILITY_SLF_EFFECT = ConvertAbilityStringLevelField('aeat')
    constant abilitystringlevelfield ABILITY_SLF_AREA_EFFECT = ConvertAbilityStringLevelField('aaea')
    constant abilitystringlevelfield ABILITY_SLF_LIGHTNING_EFFECTS = ConvertAbilityStringLevelField('alig')
    constant abilitystringlevelfield ABILITY_SLF_MISSILE_ART = ConvertAbilityStringLevelField('amat')
    constant abilitystringlevelfield ABILITY_SLF_TOOLTIP_LEARN = ConvertAbilityStringLevelField('aret')
    constant abilitystringlevelfield ABILITY_SLF_TOOLTIP_LEARN_EXTENDED = ConvertAbilityStringLevelField('arut')
    constant abilitystringlevelfield ABILITY_SLF_TOOLTIP_NORMAL = ConvertAbilityStringLevelField('atp1')
    constant abilitystringlevelfield ABILITY_SLF_TOOLTIP_TURN_OFF = ConvertAbilityStringLevelField('aut1')
    constant abilitystringlevelfield ABILITY_SLF_TOOLTIP_NORMAL_EXTENDED = ConvertAbilityStringLevelField('aub1')
    constant abilitystringlevelfield ABILITY_SLF_TOOLTIP_TURN_OFF_EXTENDED = ConvertAbilityStringLevelField('auu1')
    constant abilitystringlevelfield ABILITY_SLF_NORMAL_FORM_UNIT_EME1 = ConvertAbilityStringLevelField('Eme1')
    constant abilitystringlevelfield ABILITY_SLF_SPAWNED_UNITS = ConvertAbilityStringLevelField('Ndp1')
    constant abilitystringlevelfield ABILITY_SLF_ABILITY_FOR_UNIT_CREATION = ConvertAbilityStringLevelField('Nrc1')
    constant abilitystringlevelfield ABILITY_SLF_NORMAL_FORM_UNIT_MIL1 = ConvertAbilityStringLevelField('Mil1')
    constant abilitystringlevelfield ABILITY_SLF_ALTERNATE_FORM_UNIT_MIL2 = ConvertAbilityStringLevelField('Mil2')
    constant abilitystringlevelfield ABILITY_SLF_BASE_ORDER_ID_ANS5 = ConvertAbilityStringLevelField('Ans5')
    constant abilitystringlevelfield ABILITY_SLF_MORPH_UNITS_GROUND = ConvertAbilityStringLevelField('Ply2')
    constant abilitystringlevelfield ABILITY_SLF_MORPH_UNITS_AIR = ConvertAbilityStringLevelField('Ply3')
    constant abilitystringlevelfield ABILITY_SLF_MORPH_UNITS_AMPHIBIOUS = ConvertAbilityStringLevelField('Ply4')
    constant abilitystringlevelfield ABILITY_SLF_MORPH_UNITS_WATER = ConvertAbilityStringLevelField('Ply5')
    constant abilitystringlevelfield ABILITY_SLF_UNIT_TYPE_ONE = ConvertAbilityStringLevelField('Rai3')
    constant abilitystringlevelfield ABILITY_SLF_UNIT_TYPE_TWO = ConvertAbilityStringLevelField('Rai4')
    constant abilitystringlevelfield ABILITY_SLF_UNIT_TYPE_SOD2 = ConvertAbilityStringLevelField('Sod2')
    constant abilitystringlevelfield ABILITY_SLF_SUMMON_1_UNIT_TYPE = ConvertAbilityStringLevelField('Ist1')
    constant abilitystringlevelfield ABILITY_SLF_SUMMON_2_UNIT_TYPE = ConvertAbilityStringLevelField('Ist2')
    constant abilitystringlevelfield ABILITY_SLF_RACE_TO_CONVERT = ConvertAbilityStringLevelField('Ndc1')
    constant abilitystringlevelfield ABILITY_SLF_PARTNER_UNIT_TYPE = ConvertAbilityStringLevelField('coa1')
    constant abilitystringlevelfield ABILITY_SLF_PARTNER_UNIT_TYPE_ONE = ConvertAbilityStringLevelField('dcp1')
    constant abilitystringlevelfield ABILITY_SLF_PARTNER_UNIT_TYPE_TWO = ConvertAbilityStringLevelField('dcp2')
    constant abilitystringlevelfield ABILITY_SLF_REQUIRED_UNIT_TYPE = ConvertAbilityStringLevelField('tpi1')
    constant abilitystringlevelfield ABILITY_SLF_CONVERTED_UNIT_TYPE = ConvertAbilityStringLevelField('tpi2')
    constant abilitystringlevelfield ABILITY_SLF_SPELL_LIST = ConvertAbilityStringLevelField('spb1')
    constant abilitystringlevelfield ABILITY_SLF_BASE_ORDER_ID_SPB5 = ConvertAbilityStringLevelField('spb5')
    constant abilitystringlevelfield ABILITY_SLF_BASE_ORDER_ID_NCL6 = ConvertAbilityStringLevelField('Ncl6')
    constant abilitystringlevelfield ABILITY_SLF_ABILITY_UPGRADE_1 = ConvertAbilityStringLevelField('Neg3')
    constant abilitystringlevelfield ABILITY_SLF_ABILITY_UPGRADE_2 = ConvertAbilityStringLevelField('Neg4')
    constant abilitystringlevelfield ABILITY_SLF_ABILITY_UPGRADE_3 = ConvertAbilityStringLevelField('Neg5')
    constant abilitystringlevelfield ABILITY_SLF_ABILITY_UPGRADE_4 = ConvertAbilityStringLevelField('Neg6')
    constant abilitystringlevelfield ABILITY_SLF_SPAWN_UNIT_ID_NSY2 = ConvertAbilityStringLevelField('Nsy2')
    constant itemintegerfield ITEM_IF_LEVEL = ConvertItemIntegerField('ilev')
    constant itemintegerfield ITEM_IF_NUMBER_OF_CHARGES = ConvertItemIntegerField('iuse')
    constant itemintegerfield ITEM_IF_COOLDOWN_GROUP = ConvertItemIntegerField('icid')
    constant itemintegerfield ITEM_IF_MAX_HIT_POINTS = ConvertItemIntegerField('ihtp')
    constant itemintegerfield ITEM_IF_HIT_POINTS = ConvertItemIntegerField('ihpc')
    constant itemintegerfield ITEM_IF_PRIORITY = ConvertItemIntegerField('ipri')
    constant itemintegerfield ITEM_IF_ARMOR_TYPE = ConvertItemIntegerField('iarm')
    constant itemintegerfield ITEM_IF_TINTING_COLOR_RED = ConvertItemIntegerField('iclr')
    constant itemintegerfield ITEM_IF_TINTING_COLOR_GREEN = ConvertItemIntegerField('iclg')
    constant itemintegerfield ITEM_IF_TINTING_COLOR_BLUE = ConvertItemIntegerField('iclb')
    constant itemintegerfield ITEM_IF_TINTING_COLOR_ALPHA = ConvertItemIntegerField('ical')
    constant itemrealfield ITEM_RF_SCALING_VALUE = ConvertItemRealField('isca')
    constant itembooleanfield ITEM_BF_DROPPED_WHEN_CARRIER_DIES = ConvertItemBooleanField('idrp')
    constant itembooleanfield ITEM_BF_CAN_BE_DROPPED = ConvertItemBooleanField('idro')
    constant itembooleanfield ITEM_BF_PERISHABLE = ConvertItemBooleanField('iper')
    constant itembooleanfield ITEM_BF_INCLUDE_AS_RANDOM_CHOICE = ConvertItemBooleanField('iprn')
    constant itembooleanfield ITEM_BF_USE_AUTOMATICALLY_WHEN_ACQUIRED = ConvertItemBooleanField('ipow')
    constant itembooleanfield ITEM_BF_CAN_BE_SOLD_TO_MERCHANTS = ConvertItemBooleanField('ipaw')
    constant itembooleanfield ITEM_BF_ACTIVELY_USED = ConvertItemBooleanField('iusa')
    constant itemstringfield ITEM_SF_MODEL_USED = ConvertItemStringField('ifil')
    constant unitintegerfield UNIT_IF_DEFENSE_TYPE = ConvertUnitIntegerField('udty')
    constant unitintegerfield UNIT_IF_ARMOR_TYPE = ConvertUnitIntegerField('uarm')
    constant unitintegerfield UNIT_IF_LOOPING_FADE_IN_RATE = ConvertUnitIntegerField('ulfi')
    constant unitintegerfield UNIT_IF_LOOPING_FADE_OUT_RATE = ConvertUnitIntegerField('ulfo')
    constant unitintegerfield UNIT_IF_AGILITY = ConvertUnitIntegerField('uagc')
    constant unitintegerfield UNIT_IF_INTELLIGENCE = ConvertUnitIntegerField('uinc')
    constant unitintegerfield UNIT_IF_STRENGTH = ConvertUnitIntegerField('ustc')
    constant unitintegerfield UNIT_IF_AGILITY_PERMANENT = ConvertUnitIntegerField('uagm')
    constant unitintegerfield UNIT_IF_INTELLIGENCE_PERMANENT = ConvertUnitIntegerField('uinm')
    constant unitintegerfield UNIT_IF_STRENGTH_PERMANENT = ConvertUnitIntegerField('ustm')
    constant unitintegerfield UNIT_IF_AGILITY_WITH_BONUS = ConvertUnitIntegerField('uagb')
    constant unitintegerfield UNIT_IF_INTELLIGENCE_WITH_BONUS = ConvertUnitIntegerField('uinb')
    constant unitintegerfield UNIT_IF_STRENGTH_WITH_BONUS = ConvertUnitIntegerField('ustb')
    constant unitintegerfield UNIT_IF_GOLD_BOUNTY_AWARDED_NUMBER_OF_DICE = ConvertUnitIntegerField('ubdi')
    constant unitintegerfield UNIT_IF_GOLD_BOUNTY_AWARDED_BASE = ConvertUnitIntegerField('ubba')
    constant unitintegerfield UNIT_IF_GOLD_BOUNTY_AWARDED_SIDES_PER_DIE = ConvertUnitIntegerField('ubsi')
    constant unitintegerfield UNIT_IF_LUMBER_BOUNTY_AWARDED_NUMBER_OF_DICE = ConvertUnitIntegerField('ulbd')
    constant unitintegerfield UNIT_IF_LUMBER_BOUNTY_AWARDED_BASE = ConvertUnitIntegerField('ulba')
    constant unitintegerfield UNIT_IF_LUMBER_BOUNTY_AWARDED_SIDES_PER_DIE = ConvertUnitIntegerField('ulbs')
    constant unitintegerfield UNIT_IF_LEVEL = ConvertUnitIntegerField('ulev')
    constant unitintegerfield UNIT_IF_FORMATION_RANK = ConvertUnitIntegerField('ufor')
    constant unitintegerfield UNIT_IF_ORIENTATION_INTERPOLATION = ConvertUnitIntegerField('uori')
    constant unitintegerfield UNIT_IF_ELEVATION_SAMPLE_POINTS = ConvertUnitIntegerField('uept')
    constant unitintegerfield UNIT_IF_TINTING_COLOR_RED = ConvertUnitIntegerField('uclr')
    constant unitintegerfield UNIT_IF_TINTING_COLOR_GREEN = ConvertUnitIntegerField('uclg')
    constant unitintegerfield UNIT_IF_TINTING_COLOR_BLUE = ConvertUnitIntegerField('uclb')
    constant unitintegerfield UNIT_IF_TINTING_COLOR_ALPHA = ConvertUnitIntegerField('ucal')
    constant unitintegerfield UNIT_IF_MOVE_TYPE = ConvertUnitIntegerField('umvt')
    constant unitintegerfield UNIT_IF_TARGETED_AS = ConvertUnitIntegerField('utar')
    constant unitintegerfield UNIT_IF_UNIT_CLASSIFICATION = ConvertUnitIntegerField('utyp')
    constant unitintegerfield UNIT_IF_HIT_POINTS_REGENERATION_TYPE = ConvertUnitIntegerField('uhrt')
    constant unitintegerfield UNIT_IF_PLACEMENT_PREVENTED_BY = ConvertUnitIntegerField('upar')
    constant unitintegerfield UNIT_IF_PRIMARY_ATTRIBUTE = ConvertUnitIntegerField('upra')
    constant unitrealfield UNIT_RF_STRENGTH_PER_LEVEL = ConvertUnitRealField('ustp')
    constant unitrealfield UNIT_RF_AGILITY_PER_LEVEL = ConvertUnitRealField('uagp')
    constant unitrealfield UNIT_RF_INTELLIGENCE_PER_LEVEL = ConvertUnitRealField('uinp')
    constant unitrealfield UNIT_RF_HIT_POINTS_REGENERATION_RATE = ConvertUnitRealField('uhpr')
    constant unitrealfield UNIT_RF_MANA_REGENERATION = ConvertUnitRealField('umpr')
    constant unitrealfield UNIT_RF_DEATH_TIME = ConvertUnitRealField('udtm')
    constant unitrealfield UNIT_RF_FLY_HEIGHT = ConvertUnitRealField('ufyh')
    constant unitrealfield UNIT_RF_FLY_MAX_HEIGHT = ConvertUnitRealField('ufmh')
    constant unitrealfield UNIT_RF_TURN_RATE = ConvertUnitRealField('umvr')
    constant unitrealfield UNIT_RF_ELEVATION_SAMPLE_RADIUS = ConvertUnitRealField('uerd')
    constant unitrealfield UNIT_RF_FOG_OF_WAR_SAMPLE_RADIUS = ConvertUnitRealField('ufrd')
    constant unitrealfield UNIT_RF_MAXIMUM_PITCH_ANGLE_DEGREES = ConvertUnitRealField('umxp')
    constant unitrealfield UNIT_RF_MAXIMUM_ROLL_ANGLE_DEGREES = ConvertUnitRealField('umxr')
    constant unitrealfield UNIT_RF_SCALING_VALUE = ConvertUnitRealField('usca')
    constant unitrealfield UNIT_RF_ANIMATION_RUN_SPEED = ConvertUnitRealField('urun')
    constant unitrealfield UNIT_RF_SELECTION_SCALE = ConvertUnitRealField('ussc')
    constant unitrealfield UNIT_RF_SELECTION_CIRCLE_HEIGHT = ConvertUnitRealField('uslz')
    constant unitrealfield UNIT_RF_SHADOW_IMAGE_HEIGHT = ConvertUnitRealField('ushh')
    constant unitrealfield UNIT_RF_SHADOW_IMAGE_WIDTH = ConvertUnitRealField('ushw')
    constant unitrealfield UNIT_RF_SHADOW_IMAGE_CENTER_X = ConvertUnitRealField('ushx')
    constant unitrealfield UNIT_RF_SHADOW_IMAGE_CENTER_Y = ConvertUnitRealField('ushy')
    constant unitrealfield UNIT_RF_ANIMATION_WALK_SPEED = ConvertUnitRealField('uwal')
    constant unitrealfield UNIT_RF_DEFENSE = ConvertUnitRealField('udfc')
    constant unitrealfield UNIT_RF_SIGHT_RADIUS = ConvertUnitRealField('usir')
    constant unitrealfield UNIT_RF_PRIORITY = ConvertUnitRealField('upri')
    constant unitrealfield UNIT_RF_SPEED = ConvertUnitRealField('umvc')
    constant unitrealfield UNIT_RF_OCCLUDER_HEIGHT = ConvertUnitRealField('uocc')
    constant unitrealfield UNIT_RF_HP = ConvertUnitRealField('uhpc')
    constant unitrealfield UNIT_RF_MANA = ConvertUnitRealField('umpc')
    constant unitrealfield UNIT_RF_ACQUISITION_RANGE = ConvertUnitRealField('uacq')
    constant unitrealfield UNIT_RF_CAST_BACK_SWING = ConvertUnitRealField('ucbs')
    constant unitrealfield UNIT_RF_CAST_POINT = ConvertUnitRealField('ucpt')
    constant unitrealfield UNIT_RF_MINIMUM_ATTACK_RANGE = ConvertUnitRealField('uamn')
    constant unitbooleanfield UNIT_BF_RAISABLE = ConvertUnitBooleanField('urai')
    constant unitbooleanfield UNIT_BF_DECAYABLE = ConvertUnitBooleanField('udec')
    constant unitbooleanfield UNIT_BF_IS_A_BUILDING = ConvertUnitBooleanField('ubdg')
    constant unitbooleanfield UNIT_BF_USE_EXTENDED_LINE_OF_SIGHT = ConvertUnitBooleanField('ulos')
    constant unitbooleanfield UNIT_BF_NEUTRAL_BUILDING_SHOWS_MINIMAP_ICON = ConvertUnitBooleanField('unbm')
    constant unitbooleanfield UNIT_BF_HERO_HIDE_HERO_INTERFACE_ICON = ConvertUnitBooleanField('uhhb')
    constant unitbooleanfield UNIT_BF_HERO_HIDE_HERO_MINIMAP_DISPLAY = ConvertUnitBooleanField('uhhm')
    constant unitbooleanfield UNIT_BF_HERO_HIDE_HERO_DEATH_MESSAGE = ConvertUnitBooleanField('uhhd')
    constant unitbooleanfield UNIT_BF_HIDE_MINIMAP_DISPLAY = ConvertUnitBooleanField('uhom')
    constant unitbooleanfield UNIT_BF_SCALE_PROJECTILES = ConvertUnitBooleanField('uscb')
    constant unitbooleanfield UNIT_BF_SELECTION_CIRCLE_ON_WATER = ConvertUnitBooleanField('usew')
    constant unitbooleanfield UNIT_BF_HAS_WATER_SHADOW = ConvertUnitBooleanField('ushr')
    constant unitbooleanfield UNIT_BF_SHOW_AIR_TO_GROUND = ConvertUnitBooleanField('uatg')
    constant unitbooleanfield UNIT_BF_FORCE_DISPLAY_HP = ConvertUnitBooleanField('ufhp')
    constant unitstringfield UNIT_SF_ABILITY_LIST = ConvertUnitStringField('uabi')
    constant unitstringfield UNIT_SF_HERO_ABILITY_LIST = ConvertUnitStringField('uhab')
    constant unitstringfield UNIT_SF_NAME = ConvertUnitStringField('unam')
    constant unitstringfield UNIT_SF_PROPER_NAMES = ConvertUnitStringField('upro')
    constant unitstringfield UNIT_SF_GROUND_TEXTURE = ConvertUnitStringField('uubs')
    constant unitstringfield UNIT_SF_SHADOW_IMAGE_UNIT = ConvertUnitStringField('ushu')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACK_DAMAGE_NUMBER_OF_DICE = ConvertUnitWeaponIntegerField('ua1d')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE = ConvertUnitWeaponIntegerField('ua1b')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACK_DAMAGE_SIDES_PER_DIE = ConvertUnitWeaponIntegerField('ua1s')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACK_MAXIMUM_NUMBER_OF_TARGETS = ConvertUnitWeaponIntegerField('utc1')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACK_ATTACK_TYPE = ConvertUnitWeaponIntegerField('ua1t')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACK_WEAPON_SOUND = ConvertUnitWeaponIntegerField('ucs1')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACK_AREA_OF_EFFECT_TARGETS = ConvertUnitWeaponIntegerField('ua1p')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACK_TARGETS_ALLOWED = ConvertUnitWeaponIntegerField('ua1g')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_BACKSWING_POINT = ConvertUnitWeaponRealField('ubs1')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_DAMAGE_POINT = ConvertUnitWeaponRealField('udp1')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_BASE_COOLDOWN = ConvertUnitWeaponRealField('ua1c')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_DAMAGE_LOSS_FACTOR = ConvertUnitWeaponRealField('udl1')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_DAMAGE_FACTOR_MEDIUM = ConvertUnitWeaponRealField('uhd1')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_DAMAGE_FACTOR_SMALL = ConvertUnitWeaponRealField('uqd1')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_DAMAGE_SPILL_DISTANCE = ConvertUnitWeaponRealField('usd1')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_DAMAGE_SPILL_RADIUS = ConvertUnitWeaponRealField('usr1')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_PROJECTILE_SPEED = ConvertUnitWeaponRealField('ua1z')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_PROJECTILE_ARC = ConvertUnitWeaponRealField('uma1')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_FULL_DAMAGE = ConvertUnitWeaponRealField('ua1f')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_MEDIUM_DAMAGE = ConvertUnitWeaponRealField('ua1h')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_AREA_OF_EFFECT_SMALL_DAMAGE = ConvertUnitWeaponRealField('ua1q')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_RANGE = ConvertUnitWeaponRealField('ua1r')
    constant unitweaponbooleanfield UNIT_WEAPON_BF_ATTACK_SHOW_UI = ConvertUnitWeaponBooleanField('uwu1')
    constant unitweaponbooleanfield UNIT_WEAPON_BF_ATTACKS_ENABLED = ConvertUnitWeaponBooleanField('uaen')
    constant unitweaponbooleanfield UNIT_WEAPON_BF_ATTACK_PROJECTILE_HOMING_ENABLED = ConvertUnitWeaponBooleanField('umh1')
    constant unitweaponstringfield UNIT_WEAPON_SF_ATTACK_PROJECTILE_ART = ConvertUnitWeaponStringField('ua1m')
    constant movetype MOVE_TYPE_UNKNOWN = ConvertMoveType(0)
    constant movetype MOVE_TYPE_FOOT = ConvertMoveType(1)
    constant movetype MOVE_TYPE_FLY = ConvertMoveType(2)
    constant movetype MOVE_TYPE_HORSE = ConvertMoveType(4)
    constant movetype MOVE_TYPE_HOVER = ConvertMoveType(8)
    constant movetype MOVE_TYPE_FLOAT = ConvertMoveType(16)
    constant movetype MOVE_TYPE_AMPHIBIOUS = ConvertMoveType(32)
    constant movetype MOVE_TYPE_UNBUILDABLE = ConvertMoveType(64)
    constant targetflag TARGET_FLAG_NONE = ConvertTargetFlag(1)
    constant targetflag TARGET_FLAG_GROUND = ConvertTargetFlag(2)
    constant targetflag TARGET_FLAG_AIR = ConvertTargetFlag(4)
    constant targetflag TARGET_FLAG_STRUCTURE = ConvertTargetFlag(8)
    constant targetflag TARGET_FLAG_WARD = ConvertTargetFlag(16)
    constant targetflag TARGET_FLAG_ITEM = ConvertTargetFlag(32)
    constant targetflag TARGET_FLAG_TREE = ConvertTargetFlag(64)
    constant targetflag TARGET_FLAG_WALL = ConvertTargetFlag(128)
    constant targetflag TARGET_FLAG_DEBRIS = ConvertTargetFlag(256)
    constant targetflag TARGET_FLAG_DECORATION = ConvertTargetFlag(512)
    constant targetflag TARGET_FLAG_BRIDGE = ConvertTargetFlag(1024)
    // UjAPI's.
    constant targetflag TARGET_FLAG_SELF = ConvertTargetFlag(4096)
    constant targetflag TARGET_FLAG_PLAYER_UNITS = ConvertTargetFlag(8192)
    constant targetflag TARGET_FLAG_ALLIED = ConvertTargetFlag(16384)
    constant targetflag TARGET_FLAG_FRIEND = ConvertTargetFlag(24576)
    constant targetflag TARGET_FLAG_NEUTRAL = ConvertTargetFlag(32768)
    constant targetflag TARGET_FLAG_ENEMY = ConvertTargetFlag(65536)
    constant targetflag TARGET_FLAG_NOT_SELF = ConvertTargetFlag(122880)
    constant targetflag TARGET_FLAG_VULNERABLE = ConvertTargetFlag(1048576)
    constant targetflag TARGET_FLAG_INVULNERABLE = ConvertTargetFlag(2097152)
    constant targetflag TARGET_FLAG_HERO = ConvertTargetFlag(4194304)
    constant targetflag TARGET_FLAG_NON_HERO = ConvertTargetFlag(8388608)
    constant targetflag TARGET_FLAG_ALIVE = ConvertTargetFlag(16777216)
    constant targetflag TARGET_FLAG_DEAD = ConvertTargetFlag(33554432)
    constant targetflag TARGET_FLAG_ORGANIC = ConvertTargetFlag(67108864)
    constant targetflag TARGET_FLAG_MECHANICAL = ConvertTargetFlag(134217728)
    constant targetflag TARGET_FLAG_NON_SUICIDAL = ConvertTargetFlag(268435456)
    constant targetflag TARGET_FLAG_SUICIDAL = ConvertTargetFlag(536870912)
    constant targetflag TARGET_FLAG_NON_ANCIENT = ConvertTargetFlag(1073741824)
    constant targetflag TARGET_FLAG_ANCIENT = ConvertTargetFlag($80000000)
    constant targetflag TARGET_FLAG_EMPTY = ConvertTargetFlag($FFFFFFFF)
    constant pathingaitype PATHING_AI_TYPE_FOOT = ConvertPathingAIType(0)
    constant pathingaitype PATHING_AI_TYPE_AMPHIBIOUS = ConvertPathingAIType(64)
    constant pathingaitype PATHING_AI_TYPE_FLOAT = ConvertPathingAIType(128)
    constant pathingaitype PATHING_AI_TYPE_FLY = ConvertPathingAIType(192)
    constant collisiontype COLLISION_TYPE_NONE = ConvertCollisionType(0)
    constant collisiontype COLLISION_TYPE_ANY = ConvertCollisionType(1)
    constant collisiontype COLLISION_TYPE_FOOT = ConvertCollisionType(2)
    constant collisiontype COLLISION_TYPE_AIR = ConvertCollisionType(4)
    constant collisiontype COLLISION_TYPE_BUILDING = ConvertCollisionType(8)
    constant collisiontype COLLISION_TYPE_HARVESTER = ConvertCollisionType(16)
    constant collisiontype COLLISION_TYPE_BLIGHTED = ConvertCollisionType(32)
    constant collisiontype COLLISION_TYPE_FLOAT = ConvertCollisionType(64)
    constant collisiontype COLLISION_TYPE_AMPHIBIOUS = ConvertCollisionType(128)
    constant collisiontype COLLISION_TYPE_GROUND = ConvertCollisionType(202)
    constant defensetype DEFENSE_TYPE_LIGHT = ConvertDefenseType(0)
    constant defensetype DEFENSE_TYPE_MEDIUM = ConvertDefenseType(1)
    constant defensetype DEFENSE_TYPE_LARGE = ConvertDefenseType(2)
    constant defensetype DEFENSE_TYPE_FORT = ConvertDefenseType(3)
    constant defensetype DEFENSE_TYPE_NORMAL = ConvertDefenseType(4)
    constant defensetype DEFENSE_TYPE_HERO = ConvertDefenseType(5)
    constant defensetype DEFENSE_TYPE_DIVINE = ConvertDefenseType(6)
    constant defensetype DEFENSE_TYPE_NONE = ConvertDefenseType(7)
    constant heroattribute HERO_ATTRIBUTE_STR = ConvertHeroAttribute(1)
    constant heroattribute HERO_ATTRIBUTE_INT = ConvertHeroAttribute(2)
    constant heroattribute HERO_ATTRIBUTE_AGI = ConvertHeroAttribute(3)
    constant armortype ARMOR_TYPE_WHOKNOWS = ConvertArmorType(0)
    constant armortype ARMOR_TYPE_FLESH = ConvertArmorType(1)
    constant armortype ARMOR_TYPE_METAL = ConvertArmorType(2)
    constant armortype ARMOR_TYPE_WOOD = ConvertArmorType(3)
    constant armortype ARMOR_TYPE_ETHREAL = ConvertArmorType(4)
    constant armortype ARMOR_TYPE_STONE = ConvertArmorType(5)
    constant regentype REGENERATION_TYPE_NONE = ConvertRegenType(0)
    constant regentype REGENERATION_TYPE_ALWAYS = ConvertRegenType(1)
    constant regentype REGENERATION_TYPE_BLIGHT = ConvertRegenType(2)
    constant regentype REGENERATION_TYPE_DAY = ConvertRegenType(3)
    constant regentype REGENERATION_TYPE_NIGHT = ConvertRegenType(4)
    constant unitcategory UNIT_CATEGORY_GIANT = ConvertUnitCategory(1)
    constant unitcategory UNIT_CATEGORY_UNDEAD = ConvertUnitCategory(2)
    constant unitcategory UNIT_CATEGORY_SUMMONED = ConvertUnitCategory(4)
    constant unitcategory UNIT_CATEGORY_MECHANICAL = ConvertUnitCategory(8)
    constant unitcategory UNIT_CATEGORY_PEON = ConvertUnitCategory(16)
    constant unitcategory UNIT_CATEGORY_SAPPER = ConvertUnitCategory(32)
    constant unitcategory UNIT_CATEGORY_TOWNHALL = ConvertUnitCategory(64)
    constant unitcategory UNIT_CATEGORY_ANCIENT = ConvertUnitCategory(128)
    constant unitcategory UNIT_CATEGORY_NEUTRAL = ConvertUnitCategory(256)
    constant unitcategory UNIT_CATEGORY_WARD = ConvertUnitCategory(512)
    constant unitcategory UNIT_CATEGORY_STANDON = ConvertUnitCategory(1024)
    constant unitcategory UNIT_CATEGORY_TAUREN = ConvertUnitCategory(2048)
    constant pathingflag PATHING_FLAG_UNWALKABLE = ConvertPathingFlag(2)
    constant pathingflag PATHING_FLAG_UNFLYABLE = ConvertPathingFlag(4)
    constant pathingflag PATHING_FLAG_UNBUILDABLE = ConvertPathingFlag(8)
    constant pathingflag PATHING_FLAG_UNPEONHARVEST = ConvertPathingFlag(16)
    constant pathingflag PATHING_FLAG_BLIGHTED = ConvertPathingFlag(32)
    constant pathingflag PATHING_FLAG_UNFLOATABLE = ConvertPathingFlag(64)
    constant pathingflag PATHING_FLAG_UNAMPHIBIOUS = ConvertPathingFlag(128)
    constant pathingflag PATHING_FLAG_UNITEMPLACABLE = ConvertPathingFlag(256)
    constant gameevent EVENT_GAME_WIDGET_DEATH = ConvertGameEvent(807)
    constant playerunitevent EVENT_PLAYER_UNIT_ATTACK_FINISHED = ConvertPlayerUnitEvent(317)
    constant playerunitevent EVENT_PLAYER_UNIT_DECAY_FINISHED = ConvertPlayerUnitEvent(332)
    constant playerunitevent EVENT_PLAYER_UNIT_REINCARNATION_START = ConvertPlayerUnitEvent(325)
    constant playerunitevent EVENT_PLAYER_UNIT_REINCARNATION_END = ConvertPlayerUnitEvent(327)
    constant playerunitevent EVENT_PLAYER_UNIT_REVIVED = ConvertPlayerUnitEvent(329)
    constant unitevent EVENT_UNIT_ATTACK_FINISHED = ConvertUnitEvent(316)
    constant unitevent EVENT_UNIT_DECAY_FINISHED = ConvertUnitEvent(331)
    constant unitevent EVENT_UNIT_REINCARNATION_START = ConvertUnitEvent(326)
    constant unitevent EVENT_UNIT_REINCARNATION_END = ConvertUnitEvent(328)
    constant unitevent EVENT_UNIT_REVIVED = ConvertUnitEvent(330)
    constant widgetevent EVENT_WIDGET_DAMAGING = ConvertWidgetEvent(400)
    constant widgetevent EVENT_WIDGET_DAMAGED = ConvertWidgetEvent(401)
    constant gameevent EVENT_GAME_WIDGET_DAMAGING = ConvertGameEvent(805)
    constant gameevent EVENT_GAME_WIDGET_DAMAGED = ConvertGameEvent(806)
    constant gameevent EVENT_GAME_HACK_DETECTED = ConvertGameEvent(850)
    constant playerunitevent EVENT_PLAYER_UNIT_ACQUIRED_TARGET = ConvertPlayerUnitEvent(278)
    constant playerunitevent EVENT_PLAYER_UNIT_TARGET_IN_RANGE = ConvertPlayerUnitEvent(279)
    constant playerunitevent EVENT_PLAYER_UNIT_ABILITY_ADDED = ConvertPlayerUnitEvent(503)
    constant playerunitevent EVENT_PLAYER_UNIT_ABILITY_REMOVED = ConvertPlayerUnitEvent(504)
    constant playerunitevent EVENT_PLAYER_UNIT_ABILITY_AUTOCAST_ON = ConvertPlayerUnitEvent(505)
    constant playerunitevent EVENT_PLAYER_UNIT_ABILITY_AUTOCAST_OFF = ConvertPlayerUnitEvent(506)
    constant playerunitevent EVENT_PLAYER_UNIT_ABILITY_LEVEL_CHANGED = ConvertPlayerUnitEvent(507)
    constant playerunitevent EVENT_PLAYER_UNIT_ABILITY_COOLDOWN_FINISHED = ConvertPlayerUnitEvent(509)
    constant unitevent EVENT_UNIT_ABILITY_ADDED = ConvertUnitEvent(513)
    constant unitevent EVENT_UNIT_ABILITY_REMOVED = ConvertUnitEvent(514)
    constant unitevent EVENT_UNIT_ABILITY_AUTOCAST_ON = ConvertUnitEvent(515)
    constant unitevent EVENT_UNIT_ABILITY_AUTOCAST_OFF = ConvertUnitEvent(516)
    constant unitevent EVENT_UNIT_ABILITY_LEVEL_CHANGED = ConvertUnitEvent(517)
    constant unitevent EVENT_UNIT_ABILITY_COOLDOWN_FINISHED = ConvertUnitEvent(519)
    constant variabletype VARIABLE_TYPE_NOTHING = ConvertVariableType(0)
    constant variabletype VARIABLE_TYPE_UNKNOWN = ConvertVariableType(1)
    constant variabletype VARIABLE_TYPE_NULL = ConvertVariableType(2)
    constant variabletype VARIABLE_TYPE_CODE = ConvertVariableType(3)
    constant variabletype VARIABLE_TYPE_INTEGER = ConvertVariableType(4)
    constant variabletype VARIABLE_TYPE_REAL = ConvertVariableType(5)
    constant variabletype VARIABLE_TYPE_STRING = ConvertVariableType(6)
    constant variabletype VARIABLE_TYPE_HANDLE = ConvertVariableType(7)
    constant variabletype VARIABLE_TYPE_BOOLEAN = ConvertVariableType(8)
    constant variabletype VARIABLE_TYPE_INTEGER_ARRAY = ConvertVariableType(9)
    constant variabletype VARIABLE_TYPE_REAL_ARRAY = ConvertVariableType(10)
    constant variabletype VARIABLE_TYPE_STRING_ARRAY = ConvertVariableType(11)
    constant variabletype VARIABLE_TYPE_HANDLE_ARRAY = ConvertVariableType(12)
    constant variabletype VARIABLE_TYPE_BOOLEAN_ARRAY = ConvertVariableType(13)
    constant playerevent EVENT_PLAYER_MOUSE_DOWN = ConvertPlayerEvent(305)
    constant playerevent EVENT_PLAYER_MOUSE_UP = ConvertPlayerEvent(306)
    constant playerevent EVENT_PLAYER_MOUSE_MOVE = ConvertPlayerEvent(307)
    constant playerevent EVENT_PLAYER_SYNC_DATA = ConvertPlayerEvent(309)
    constant playerevent EVENT_PLAYER_KEY = ConvertPlayerEvent(311)
    constant playerevent EVENT_PLAYER_KEY_DOWN = ConvertPlayerEvent(312)
    constant playerevent EVENT_PLAYER_KEY_UP = ConvertPlayerEvent(313)
    constant volumegroup SOUND_VOLUMEGROUP_CINEMATIC_GENERAL = ConvertVolumeGroup(8)
    constant volumegroup SOUND_VOLUMEGROUP_CINEMATIC_AMBIENT = ConvertVolumeGroup(9)
    constant volumegroup SOUND_VOLUMEGROUP_CINEMATIC_MUSIC = ConvertVolumeGroup(10)
    constant volumegroup SOUND_VOLUMEGROUP_CINEMATIC_DIALOGUE = ConvertVolumeGroup(11)
    constant volumegroup SOUND_VOLUMEGROUP_CINEMATIC_SOUND_EFFECTS_1 = ConvertVolumeGroup(12)
    constant volumegroup SOUND_VOLUMEGROUP_CINEMATIC_SOUND_EFFECTS_2 = ConvertVolumeGroup(13)
    constant volumegroup SOUND_VOLUMEGROUP_CINEMATIC_SOUND_EFFECTS_3 = ConvertVolumeGroup(14)
    constant camerafield CAMERA_FIELD_NEARZ = ConvertCameraField(7)
    constant camerafield CAMERA_FIELD_LOCAL_PITCH = ConvertCameraField(8)
    constant camerafield CAMERA_FIELD_LOCAL_YAW = ConvertCameraField(9)
    constant camerafield CAMERA_FIELD_LOCAL_ROLL = ConvertCameraField(10)
    constant camerafield CAMERA_FIELD_DEPTH_OF_FIELD_DISTANCE = ConvertCameraField(11)
    constant camerafield CAMERA_FIELD_DEPTH_OF_FIELD_SCALE = ConvertCameraField(12)
    constant camerafield CAMERA_FIELD_ZABSOLUTE = ConvertCameraField(13)

    // UjAPI's: frames' styles and states.
    constant integer BORDER_FLAG_UPPER_LEFT = 1
    constant integer BORDER_FLAG_UPPER_RIGHT = 2
    constant integer BORDER_FLAG_BOTTOM_LEFT = 4
    constant integer BORDER_FLAG_BOTTOM_RIGHT = 8
    constant integer BORDER_FLAG_TOP = 16
    constant integer BORDER_FLAG_LEFT = 32
    constant integer BORDER_FLAG_BOTTOM = 64
    constant integer BORDER_FLAG_RIGHT = 128
    constant integer BORDER_FLAG_ALL = 255
    constant layoutstyleflag LAYOUT_STYLE_BOUNDING_FRAME_POSITION = ConvertLayoutStyleFlag(1)
    constant layoutstyleflag LAYOUT_STYLE_ALWAYS_TRACK = ConvertLayoutStyleFlag(2)
    constant layoutstyleflag LAYOUT_STYLE_NO_ENV = ConvertLayoutStyleFlag(4)
    constant gridstyleflag GRID_STYLE_JUSTIFY_LEFT = ConvertGridStyleFlag(8)
    constant gridstyleflag GRID_STYLE_JUSTIFY_RIGHT = ConvertGridStyleFlag(16)
    constant gridstyleflag GRID_STYLE_JUSTIFY_TOP = ConvertGridStyleFlag(32)
    constant gridstyleflag GRID_STYLE_JUSTIFY_BOTTOM = ConvertGridStyleFlag(64)
    constant gridstyleflag GRID_STYLE_JUSTIFY_MIDDLE = ConvertGridStyleFlag(128)
    constant gridstyleflag GRID_STYLE_JUSTIFY_CENTER = ConvertGridStyleFlag(256)
    constant gridstyleflag GRID_STYLE_PACK_ITEMS = ConvertGridStyleFlag(512)
    constant layerstyleflag LAYER_STYLE_SVIEWPOINT = ConvertLayerStyleFlag(1)
    constant layerstyleflag LAYER_STYLE_IGNORE_TRACK_EVENTS = ConvertLayerStyleFlag(2)
    constant layerstyleflag LAYER_STYLE_SHADING = ConvertLayerStyleFlag(4)
    constant layerstyleflag LAYER_STYLE_SCROLL = ConvertLayerStyleFlag(8)
    constant layerstyleflag LAYER_STYLE_NO_DEPTH_SET = ConvertLayerStyleFlag(16)
    constant layerstyleflag LAYER_STYLE_NO_DEPTH_TEST = ConvertLayerStyleFlag(32)
    constant controlstyleflag CONTROL_STYLE_AUTOTRACK = ConvertControlStyleFlag(1)
    constant controlstyleflag CONTROL_STYLE_CLICK_MOUSE_DOWN = ConvertControlStyleFlag(2)
    constant controlstyleflag CONTROL_STYLE_RELEASE_NOTIFY = ConvertControlStyleFlag(4)
    constant controlstyleflag CONTROL_STYLE_DRAG = ConvertControlStyleFlag(8)
    constant controlstyleflag CONTROL_STYLE_HIGHLIGHT_ON_FOCUS = ConvertControlStyleFlag(16)
    constant controlstyleflag CONTROL_STYLE_DRAW = ConvertControlStyleFlag(32)
    constant controlstyleflag CONTROL_STYLE_HIGHLIGHT_FOCUS = ConvertControlStyleFlag(32)
    constant controlstyleflag CONTROL_STYLE_HIGHLIGHT_ON_MOUSE_OVER = ConvertControlStyleFlag(64)
    constant controlstyleflag CONTROL_STYLE_SLIDER_STEP = ConvertControlStyleFlag(128)
    constant controlstyleflag CONTROL_STYLE_HIGHLIGHT = ConvertControlStyleFlag(256)
    constant controlstyleflag CONTROL_STYLE_EXCLUSIVE = ConvertControlStyleFlag(512)
    constant controlstyleflag CONTROL_STYLE_AT_LEAST_ONE = ConvertControlStyleFlag(1024)
    constant framestate FRAME_STATE_SIMPLE_BUTTON_DISABLED = ConvertFrameState(0)
    constant framestate FRAME_STATE_SIMPLE_BUTTON_ENABLED = ConvertFrameState(1)
    constant framestate FRAME_STATE_SIMPLE_BUTTON_PUSHED = ConvertFrameState(2)
    constant framestate FRAME_STATE_SIMPLE_BUTTON_CURRENT = ConvertFrameState(3)
    constant framestate FRAME_STATE_CONTROL_CURRENT = ConvertFrameState(0)
    constant framestate FRAME_STATE_CONTROL_ENABLED = ConvertFrameState(1)
    constant framestate FRAME_STATE_CONTROL_PUSHED = ConvertFrameState(2)
    constant framestate FRAME_STATE_CONTROL_DISABLED = ConvertFrameState(3)
    constant framestate FRAME_STATE_CONTROL_CHECK_ENABLED = ConvertFrameState(5)
    constant framestate FRAME_STATE_CONTROL_CHECK_DISABLED = ConvertFrameState(6)

    // UjAPI's: abilities, buffs.
    constant abilitybooleanfield ABILITY_BF_HOMING = ConvertAbilityBooleanField('amho')
    constant abilitystringfield ABILITY_SF_ICON_NORMAL = ConvertAbilityStringField('aart')
    constant abilityintegerlevelfield ABILITY_ILF_TARGETS_ALLOWED = ConvertAbilityIntegerLevelField('atar')
    constant abilityintegerlevelfield ABILITY_ILF_RESTORED_MANA_1_FOR_CURRENT = ConvertAbilityIntegerLevelField('irc3')
    constant abilityreallevelfield ABILITY_RLF_DATA_FIELD_A = ConvertAbilityRealLevelField('adfA')
    constant abilityreallevelfield ABILITY_RLF_DATA_FIELD_B = ConvertAbilityRealLevelField('adfB')
    constant abilityreallevelfield ABILITY_RLF_DATA_FIELD_C = ConvertAbilityRealLevelField('adfC')
    constant abilityreallevelfield ABILITY_RLF_DATA_FIELD_D = ConvertAbilityRealLevelField('adfD')
    constant abilityreallevelfield ABILITY_RLF_DATA_FIELD_E = ConvertAbilityRealLevelField('adfE')
    constant abilityreallevelfield ABILITY_RLF_DATA_FIELD_F = ConvertAbilityRealLevelField('adfF')
    constant abilityreallevelfield ABILITY_RLF_DATA_FIELD_G = ConvertAbilityRealLevelField('adfG')
    constant abilityreallevelfield ABILITY_RLF_DATA_FIELD_H = ConvertAbilityRealLevelField('adfH')
    constant abilityreallevelfield ABILITY_RLF_DATA_FIELD_I = ConvertAbilityRealLevelField('adfI')
    constant abilitystringfield BUFF_SF_ICON_NORMAL = ConvertAbilityStringField('fart')
    constant abilitystringfield BUFF_SF_TOOLTIP_NORMAL = ConvertAbilityStringField('ftip')
    constant abilitystringfield BUFF_SF_TOOLTIP_NORMAL_EXTENDED = ConvertAbilityStringField('fube')
    constant mappedfield MAPPED_FIELD_ATTACHMENT = ConvertMappedField(0)
    constant mappedfield MAPPED_FIELD_BONE = ConvertMappedField(1)
    constant mappedfield MAPPED_FIELD_ANIMATION = ConvertMappedField(2)
    constant mappedfield MAPPED_FIELD_SUB_ANIMATION = ConvertMappedField(3)
    constant mappedfield MAPPED_CURSOR_SUB_ANIMATION = ConvertMappedField(4)
    constant attachmenttype ATTACHMENT_TYPE_CHEST = ConvertAttachmentType('ches')
    constant attachmenttype ATTACHMENT_TYPE_FEET = ConvertAttachmentType('feet')
    constant attachmenttype ATTACHMENT_TYPE_FOOT = ConvertAttachmentType('foot')
    constant attachmenttype ATTACHMENT_TYPE_HAND = ConvertAttachmentType('hand')
    constant attachmenttype ATTACHMENT_TYPE_HEAD = ConvertAttachmentType('head')
    constant attachmenttype ATTACHMENT_TYPE_ORIGIN = ConvertAttachmentType('orig')
    constant attachmenttype ATTACHMENT_TYPE_OVERHEAD = ConvertAttachmentType('over')
    constant attachmenttype ATTACHMENT_TYPE_SPRITE = ConvertAttachmentType('spri')
    constant attachmenttype ATTACHMENT_TYPE_WEAPON = ConvertAttachmentType('weap')
    constant attachmenttype ATTACHMENT_TYPE_ALTERNATE = ConvertAttachmentType('alte')
    constant attachmenttype ATTACHMENT_TYPE_LEFT = ConvertAttachmentType('left')
    constant attachmenttype ATTACHMENT_TYPE_RIGHT = ConvertAttachmentType('righ')
    constant attachmenttype ATTACHMENT_TYPE_MOUNT = ConvertAttachmentType('moun')
    constant attachmenttype ATTACHMENT_TYPE_REAR = ConvertAttachmentType('rear')
    constant attachmenttype ATTACHMENT_TYPE_SMART = ConvertAttachmentType('smar')
    constant attachmenttype ATTACHMENT_TYPE_FIRST = ConvertAttachmentType('firs')
    constant attachmenttype ATTACHMENT_TYPE_SECOND = ConvertAttachmentType('seco')
    constant attachmenttype ATTACHMENT_TYPE_THIRD = ConvertAttachmentType('thir')
    constant attachmenttype ATTACHMENT_TYPE_FOURTH = ConvertAttachmentType('four')
    constant attachmenttype ATTACHMENT_TYPE_FIFTH = ConvertAttachmentType('fift')
    constant attachmenttype ATTACHMENT_TYPE_SIXTH = ConvertAttachmentType('sixt')
    constant attachmenttype ATTACHMENT_TYPE_SMALL = ConvertAttachmentType('smal')
    constant attachmenttype ATTACHMENT_TYPE_MEDIUM = ConvertAttachmentType('medi')
    constant attachmenttype ATTACHMENT_TYPE_LARGE = ConvertAttachmentType('larg')
    constant attachmenttype ATTACHMENT_TYPE_GOLD = ConvertAttachmentType('gold')
    constant attachmenttype ATTACHMENT_TYPE_RALLYPOINT = ConvertAttachmentType('rall')
    constant attachmenttype ATTACHMENT_TYPE_EAT_TREE = ConvertAttachmentType('eatt')
    constant bonetype BONE_TYPE_CHEST = ConvertBoneType('ches')
    constant bonetype BONE_TYPE_FOOT = ConvertBoneType('foot')
    constant bonetype BONE_TYPE_HAND = ConvertBoneType('hand')
    constant bonetype BONE_TYPE_HEAD = ConvertBoneType('head')
    constant bonetype BONE_TYPE_TURRET = ConvertBoneType('turr')
    constant bonetype BONE_TYPE_ALTERNATE = ConvertBoneType('alte')
    constant bonetype BONE_TYPE_LEFT = ConvertBoneType('left')
    constant bonetype BONE_TYPE_RIGHT = ConvertBoneType('righ')
    constant bonetype BONE_TYPE_MOUNT = ConvertBoneType('moun')
    constant bonetype BONE_TYPE_SMART = ConvertBoneType('smar')
    constant cursoranimtype CURSORANIM_TYPE_NORMAL = ConvertCursorAnimType(0)
    constant cursoranimtype CURSORANIM_TYPE_SELECT = ConvertCursorAnimType(1)
    constant cursoranimtype CURSORANIM_TYPE_TARGET = ConvertCursorAnimType(2)
    constant cursoranimtype CURSORANIM_TYPE_TARGET_SELECT = ConvertCursorAnimType(3)
    constant cursoranimtype CURSORANIM_TYPE_INVALID_TARGET = ConvertCursorAnimType(4)
    constant cursoranimtype CURSORANIM_TYPE_HOLD_ITEM = ConvertCursorAnimType(5)
    constant cursoranimtype CURSORANIM_TYPE_SCROLL = ConvertCursorAnimType(6)
    constant cursoranimtype CURSORANIM_TYPE_LEFT = ConvertCursorAnimType(7)
    constant cursoranimtype CURSORANIM_TYPE_RIGHT = ConvertCursorAnimType(8)
    constant cursoranimtype CURSORANIM_TYPE_UP = ConvertCursorAnimType(9)
    constant cursoranimtype CURSORANIM_TYPE_DOWN = ConvertCursorAnimType(10)
    constant damageflag DAMAGE_FLAG_MELEE = ConvertDamageFlag(0)
    constant damageflag DAMAGE_FLAG_RANGED = ConvertDamageFlag(1)
    constant damageflag DAMAGE_FLAG_IGNORE_SOURCE = ConvertDamageFlag(2)
    constant damageflag DAMAGE_FLAG_CALL_FOR_HELP = ConvertDamageFlag(4)
    constant damageflag DAMAGE_FLAG_EXPLOSION = ConvertDamageFlag(8)
    constant damageflag DAMAGE_FLAG_NOTIFY_ONLY = ConvertDamageFlag(16)
    constant damageflag DAMAGE_FLAG_INVULNERABLE = ConvertDamageFlag(32)
    constant damageflag DAMAGE_FLAG_DONT_CALL_FOR_HELP = ConvertDamageFlag(64)
    constant damageflag DAMAGE_FLAG_ATTACK_ONCE = ConvertDamageFlag(128)
    constant damageflag DAMAGE_FLAG_ATTACK = ConvertDamageFlag(256)
    constant damageflag DAMAGE_FLAG_NO_PLAYER_MESSAGE = ConvertDamageFlag(512)
    constant damageflag DAMAGE_FLAG_NEVER_MISS = ConvertDamageFlag(1024)
    constant damageflag DAMAGE_FLAG_ACTUAL_ATTACK = ConvertDamageFlag(1073741824)
    constant timetype TIME_TYPE_YEAR = ConvertTimeType(0)
    constant timetype TIME_TYPE_MONTH = ConvertTimeType(1)
    constant timetype TIME_TYPE_DAY_OF_WEEK = ConvertTimeType(2)
    constant timetype TIME_TYPE_DAY = ConvertTimeType(3)
    constant timetype TIME_TYPE_HOUR = ConvertTimeType(4)
    constant timetype TIME_TYPE_MINUTE = ConvertTimeType(5)
    constant timetype TIME_TYPE_SECOND = ConvertTimeType(6)
    constant timetype TIME_TYPE_MILLISECOND = ConvertTimeType(7)
    constant renderstage RENDER_STAGE_SKYBOX = ConvertRenderStage(0)
    constant renderstage RENDER_STAGE_TERRAIN = ConvertRenderStage(1)
    constant renderstage RENDER_STAGE_FOG_OF_WAR = ConvertRenderStage(2)
    constant renderstage RENDER_STAGE_TERRAIN_SHADOW = ConvertRenderStage(3)
    constant renderstage RENDER_STAGE_WATER_SHADOW = ConvertRenderStage(4)
    constant renderstage RENDER_STAGE_BLIGHT = ConvertRenderStage(5)
    constant renderstage RENDER_STAGE_WEATHER = ConvertRenderStage(6)
    constant renderstage RENDER_STAGE_SELECTION_CIRCLE = ConvertRenderStage(7)
    constant renderstage RENDER_STAGE_INDICATOR = ConvertRenderStage(8)
    constant renderstage RENDER_STAGE_FOOTPRINT = ConvertRenderStage(9)
    constant renderstage RENDER_STAGE_DOODAD = ConvertRenderStage(10)
    constant renderstage RENDER_STAGE_SPRITE = ConvertRenderStage(11)
    constant renderstage RENDER_STAGE_SELECTION_SPRITE = ConvertRenderStage(12)
    constant renderstage RENDER_STAGE_DECORATION = ConvertRenderStage(13)
    constant renderstage RENDER_STAGE_WATER = ConvertRenderStage(14)
    constant renderstage RENDER_STAGE_SELECTION_BOX = ConvertRenderStage(15)
    constant renderstage RENDER_STAGE_TEXTURE = ConvertRenderStage(16)
    constant renderstage RENDER_STAGE_OCCLUSION_MASK = ConvertRenderStage(17)
    constant renderstage RENDER_STAGE_BUILDING = ConvertRenderStage(18)
    constant renderstage RENDER_STAGE_UBERSPLAT = ConvertRenderStage(19)
    constant renderstage RENDER_STAGE_LIGHTNING = ConvertRenderStage(20)
    constant renderstage RENDER_STAGE_TEXTTAG = ConvertRenderStage(21)
    constant connectiontype CONNECTION_TYPE_SINGLE_PLAYER = ConvertConnectionType(0)
    constant connectiontype CONNECTION_TYPE_LOCAL_GAME = ConvertConnectionType(1)
    constant connectiontype CONNECTION_TYPE_BATTLE_NET = ConvertConnectionType(2)
    constant connectiontype CONNECTION_TYPE_REPLAY = ConvertConnectionType(3)
    constant fogstate FOG_OF_WAR_RECT = ConvertFogState(8)
    constant fogstate FOG_OF_WAR_RADIUS = ConvertFogState(16)
    constant fogstate FOG_OF_WAR_RADIUS_LOCATION = ConvertFogState(32)
    constant fogstate FOG_OF_WAR_STARTED = ConvertFogState(64)
    constant fogstate FOG_OF_WAR_USE_SHARED_VISION = ConvertFogState(128)
    constant fogstate FOG_OF_WAR_AFTER_UNITS = ConvertFogState(256)
    constant playerevent EVENT_PLAYER_TRADE_RESOURCE = ConvertPlayerEvent(350)
    constant destructablestringfield DESTRUCTABLE_SF_NAME = ConvertDestructableStringField('bnam')
    constant destructablestringfield DESTRUCTABLE_SF_MODEL = ConvertDestructableStringField('bfil')
    constant tradestate TRADE_STATE_CANCELLED = ConvertTradeState(1)
    constant tradestate TRADE_STATE_IGNORE_TRADING_LOCK = ConvertTradeState(2)
    constant tradestate TRADE_STATE_IGNORE_TRADING_ALLIES_ONLY = ConvertTradeState(4)
    constant tradestate TRADE_STATE_IGNORE_SOURCE_UPKEEP = ConvertTradeState(8)
    constant tradestate TRADE_STATE_IGNORE_SOURCE_TAX = ConvertTradeState(16)
    constant tradestate TRADE_STATE_IGNORE_SOURCE_LOSS = ConvertTradeState(32)
    constant tradestate TRADE_STATE_IGNORE_TARGET_UPKEEP = ConvertTradeState(64)
    constant tradestate TRADE_STATE_IGNORE_TARGET_TAX = ConvertTradeState(128)
    constant tradestate TRADE_STATE_IGNORE_TARGET_LOSS = ConvertTradeState(256)
    constant tradestate TRADE_STATE_IGNORE_NOTIFICATION = ConvertTradeState(512)
    constant abilitytype ABILITY_TYPE_POSITIVE = ConvertAbilityType(0)
    constant abilitytype ABILITY_TYPE_NEGATIVE = ConvertAbilityType(1)
    constant abilitytype ABILITY_TYPE_AURA = ConvertAbilityType(2)
    constant abilitytype ABILITY_TYPE_BUFF = ConvertAbilityType(3)
    constant abilitytype ABILITY_TYPE_TIMED_LIFE = ConvertAbilityType(4)
    constant abilitytype ABILITY_TYPE_PHYSICAL = ConvertAbilityType(5)
    constant abilitytype ABILITY_TYPE_MAGICAL = ConvertAbilityType(6)
    constant abilitytype ABILITY_TYPE_AUTODISPEL = ConvertAbilityType(7)

    // UjAPI's: what a sprite's drawn by.
    constant spriteflag SPRITE_FLAG_NO_TRACK = ConvertSpriteFlag(1)
    constant spriteflag SPRITE_FLAG_NO_CLICK = ConvertSpriteFlag(2)
    constant spriteflag SPRITE_FLAG_NO_SELECT = ConvertSpriteFlag(4)
    constant spriteflag SPRITE_FLAG_UNSELECTABLE = ConvertSpriteFlag(7)
    constant spriteflag SPRITE_FLAG_STRUCTURE = ConvertSpriteFlag(8)
    constant spriteflag SPRITE_FLAG_FLYER = ConvertSpriteFlag(128)
    constant spriteflag SPRITE_FLAG_LINKED_MODEL = ConvertSpriteFlag(65536)
    constant spriteflag SPRITE_FLAG_MANAGED_TIME = ConvertSpriteFlag(131072)
    constant spriteflag SPRITE_FLAG_ABSOLUTE_TIME = ConvertSpriteFlag(262144)
    constant spriteflag SPRITE_FLAG_PAUSED_TIME = ConvertSpriteFlag(524288)
    constant spriteflag SPRITE_FLAG_IGNORE_FOG = ConvertSpriteFlag(1048576)
    constant spriteflag SPRITE_FLAG_UPDATED = ConvertSpriteFlag(2097152)
    constant spriteflag SPRITE_FLAG_UBER = ConvertSpriteFlag(4194304)
    constant spriteflag SPRITE_FLAG_MINI = ConvertSpriteFlag(8388608)
    constant spriteflag SPRITE_FLAG_VERTEX_COLOR_LINKED = ConvertSpriteFlag(16777216)
    constant spriteflag SPRITE_FLAG_VERTEX_ALPHA_LINKED = ConvertSpriteFlag(33554432)
    constant spriteflag SPRITE_FLAG_RESET_SEQ_TIME = ConvertSpriteFlag(67108864)
    constant spriteflag SPRITE_FLAG_LOOKAT_CONSTRAIN_X = ConvertSpriteFlag(268435456)
    constant spriteflag SPRITE_FLAG_LOOKAT_CONSTRAIN_Y = ConvertSpriteFlag(536870912)
    constant spriteflag SPRITE_FLAG_LOOKAT_CONSTRAIN_Z = ConvertSpriteFlag(1073741824)
    constant spriteflag SPRITE_FLAG_MAT_PROP_LINKED = ConvertSpriteFlag(0x80000000)

    // UjAPI's: a unit's type's fields, what's added to a unit.
    constant unitintegerfield UNIT_IF_STRENGTH_BASE = ConvertUnitIntegerField('ustr')
    constant unitintegerfield UNIT_IF_AGILITY_BASE = ConvertUnitIntegerField('uagi')
    constant unitintegerfield UNIT_IF_INTELLIGENCE_BASE = ConvertUnitIntegerField('uint')
    constant unitintegerfield UNIT_IF_FOOD_USED = ConvertUnitIntegerField('ufoo')
    constant unitintegerfield UNIT_IF_FOOD_PRODUCED = ConvertUnitIntegerField('ufma')
    constant unitintegerfield UNIT_IF_GOLD_COST = ConvertUnitIntegerField('ugol')
    constant unitintegerfield UNIT_IF_LUMBER_COST = ConvertUnitIntegerField('ulum')
    constant unitintegerfield UNIT_IF_PROPER_NAMES_COUNT = ConvertUnitIntegerField('upru')
    constant unitintegerfield UNIT_IF_HOTKEY = ConvertUnitIntegerField('uhot')
    constant unitintegerfield UNIT_IF_TINTING_COLOR = ConvertUnitIntegerField('uclt')
    constant unitintegerfield UNIT_IF_SEPARATION_GROUP_NUMBER = ConvertUnitIntegerField('urpg')
    constant unitintegerfield UNIT_IF_SEPARATION_PARAMETER = ConvertUnitIntegerField('urpp')
    constant unitintegerfield UNIT_IF_SEPARATION_PRIORITY = ConvertUnitIntegerField('urpr')
    constant unitrealfield UNIT_RF_SIGHT_RADIUS_DAY = ConvertUnitRealField('usid')
    constant unitrealfield UNIT_RF_SIGHT_RADIUS_NIGHT = ConvertUnitRealField('usin')
    constant unitrealfield UNIT_RF_COLLISION_SIZE = ConvertUnitRealField('ucol')
    constant unitrealfield UNIT_RF_HEIGHT = ConvertUnitRealField('umvh')
    constant unitrealfield UNIT_RF_HEIGHT_MINIMUM = ConvertUnitRealField('umvf')
    constant unitrealfield UNIT_RF_SPEED_BASE = ConvertUnitRealField('umvs')
    constant unitrealfield UNIT_RF_SPEED_MINIMUM = ConvertUnitRealField('umis')
    constant unitrealfield UNIT_RF_SPEED_MAXIMUM = ConvertUnitRealField('umas')
    constant unitrealfield UNIT_RF_DEFENSE_BASE = ConvertUnitRealField('udfb')
    constant unitbooleanfield UNIT_BF_SEPARATION_ENABLED = ConvertUnitBooleanField('urpo')
    constant unitstringfield UNIT_SF_ICON_NORMAL = ConvertUnitStringField('uico')
    constant unitstringfield UNIT_SF_MODEL = ConvertUnitStringField('umdl')
    constant unitstringfield UNIT_SF_PORTRAIT = ConvertUnitStringField('upor')
    constant unitstringfield UNIT_SF_SPECIAL = ConvertUnitStringField('uspa')
    constant unitstringfield UNIT_SF_TOOLTIP_AWAKEN = ConvertUnitStringField('uawt')
    constant unitstringfield UNIT_SF_TOOLTIP_NORMAL = ConvertUnitStringField('utip')
    constant unitstringfield UNIT_SF_TOOLTIP_EXTENDED = ConvertUnitStringField('utub')
    constant unitstringfield UNIT_SF_TOOLTIP_REVIVE = ConvertUnitStringField('utpr')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACKS_ENABLED = ConvertUnitWeaponIntegerField('uaen')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACK_WEAPON_TYPE = ConvertUnitWeaponIntegerField('ua1w')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE_MINIMUM = ConvertUnitWeaponIntegerField('udm1')
    constant unitweaponintegerfield UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE_MAXIMUM = ConvertUnitWeaponIntegerField('udh1')
    constant unitweaponrealfield UNIT_WEAPON_RF_ATTACK_RANGE_BUFFER = ConvertUnitWeaponRealField('urb1')
    constant bonusattribute BONUS_ATTRIBUTE_ATTACK_DAMAGE = ConvertBonusAttribute(1)
    constant bonusattribute BONUS_ATTRIBUTE_ATTACK_SPEED = ConvertBonusAttribute(3)
    constant bonusattribute BONUS_ATTRIBUTE_ARMOUR = ConvertBonusAttribute(4)
    constant bonusattribute BONUS_ATTRIBUTE_MOVE_SPEED = ConvertBonusAttribute(5)
    constant bonusattribute BONUS_ATTRIBUTE_LIFE_FROM_STRENGTH = ConvertBonusAttribute(7)
    constant bonusattribute BONUS_ATTRIBUTE_MANA_FROM_INTELLIGENCE = ConvertBonusAttribute(8)
    constant itemintegerfield ITEM_IF_TINTING_COLOR = ConvertItemIntegerField('iclt')
    constant itemintegerfield ITEM_IF_GOLD_COST = ConvertItemIntegerField('igol')
    constant itemintegerfield ITEM_IF_LEVEL_UNCLASSIFIED = ConvertItemIntegerField('ilvo')
    constant itemintegerfield ITEM_IF_LUMBER_COST = ConvertItemIntegerField('ilum')
    constant itemintegerfield ITEM_IF_STOCK_MAXIMUM = ConvertItemIntegerField('isto')
    constant itemintegerfield ITEM_IF_STOCK_REPLENISH_INTERVAL = ConvertItemIntegerField('istr')
    constant itemintegerfield ITEM_IF_STOCK_START_DELAY = ConvertItemIntegerField('isst')
    constant itemintegerfield ITEM_IF_HOTKEY = ConvertItemIntegerField('ihot')
    constant itemrealfield ITEM_RF_SELECTION_SIZE = ConvertItemRealField('issc')
    constant itembooleanfield ITEM_BF_IGNORE_COOLDOWN = ConvertItemBooleanField('iicd')
    constant itembooleanfield ITEM_BF_VALID_FOR_TRANSFORMATION = ConvertItemBooleanField('imor')
    constant itemstringfield ITEM_SF_ABILITY_LIST = ConvertItemStringField('iabi')
    constant itemstringfield ITEM_SF_ICON = ConvertItemStringField('iico')
    constant itemstringfield ITEM_SF_DESCRIPTION = ConvertItemStringField('ides')
    constant itemstringfield ITEM_SF_NAME = ConvertItemStringField('unam')
    constant itemstringfield ITEM_SF_TOOLTIP_NORMAL = ConvertItemStringField('utip')
    constant itemstringfield ITEM_SF_TOOLTIP_EXTENDED = ConvertItemStringField('utub')
    constant itemdisableflag ITEM_DISABLE_FLAG_BASIC = ConvertItemDisableFlag(1)
    constant itemdisableflag ITEM_DISABLE_FLAG_SPELLBOOK = ConvertItemDisableFlag(2)
    constant itemdisableflag ITEM_DISABLE_FLAG_BONUSES = ConvertItemDisableFlag(4)
    constant itemdisableflag ITEM_DISABLE_FLAG_ORDERS = ConvertItemDisableFlag(8)
    constant itemdisableflag ITEM_DISABLE_FLAG_DIRECT_BONUSES = ConvertItemDisableFlag(16)
    constant itemdisableflag ITEM_DISABLE_FLAG_AFFECT_UI = ConvertItemDisableFlag(32)
    constant itemdisableflag ITEM_DISABLE_FLAG_COUNT = ConvertItemDisableFlag(64)
    constant integer TEXT_TAG_MAX_SIZE = 1024
endglobals

// UjAPI's: doodads.
native HandleToDoodad takes handle whichHandle returns doodad
native SaveDoodadHandle takes hashtable whichHashtable, integer parentKey, integer childKey, doodad whichDoodad returns boolean
native LoadDoodadHandle takes hashtable whichHashtable, integer parentKey, integer childKey returns doodad
native HandleListGetDoodadCount takes handlelist whichHandleList returns integer
native HandleListGetDoodadByIndex takes handlelist whichHandleList, integer index returns doodad
native HandleListGetFilterDoodad takes nothing returns doodad
native HandleListGetEnumDoodad takes nothing returns doodad
native HandleListEnumDoodadsInRange takes handlelist whichHandleList, real x, real y, real radius, boolexpr filter returns nothing
native HandleListEnumDoodadsInRangeOfLoc takes handlelist whichHandleList, location whichLocation, real radius, boolexpr filter returns nothing
native HandleListEnumDoodadsInRect takes handlelist whichHandleList, rect whichRect, boolexpr filter returns nothing
native CreateDoodad takes integer objectTypeId, real x, real y, real facing, real scale, integer variation returns doodad
native CreateDoodadZ takes integer objectTypeId, real x, real y, real z, real facing, real scale, integer variation returns doodad
native RemoveDoodad takes doodad whichDoodad returns nothing
native GetDoodadCount takes nothing returns integer
native GetDoodadByIndex takes integer index returns doodad
native GetDoodadIndex takes doodad whichDoodad returns integer
native GetDoodadTypeId takes doodad whichDoodad returns integer
native GetDoodadColour takes doodad whichDoodad returns integer
native SetDoodadColour takes doodad whichDoodad, integer colour returns nothing
native SetDoodadVertexColour takes doodad whichDoodad, integer red, integer green, integer blue, integer alpha returns nothing
native GetDoodadScale takes doodad whichDoodad returns real
native SetDoodadScale takes doodad whichDoodad, real scale returns nothing
native GetDoodadTimeScale takes doodad whichDoodad returns real
native SetDoodadTimeScale takes doodad whichDoodad, real timeScale returns nothing
native GetDoodadX takes doodad whichDoodad returns real
native SetDoodadX takes doodad whichDoodad, real x returns nothing
native GetDoodadY takes doodad whichDoodad returns real
native SetDoodadY takes doodad whichDoodad, real y returns nothing
native GetDoodadZ takes doodad whichDoodad returns real
native SetDoodadZ takes doodad whichDoodad, real z returns nothing
native SetDoodadPosition takes doodad whichDoodad, real x, real y returns nothing
native SetDoodadPositionWithZ takes doodad whichDoodad, real x, real y, real z returns nothing
native GetDoodadPositionLoc takes doodad whichDoodad returns location
native SetDoodadPositionLoc takes doodad whichDoodad, location whichLocation returns nothing
native GetDoodadScreenX takes doodad whichDoodad returns real
native GetDoodadScreenY takes doodad whichDoodad returns real
native GetDoodadMatrixScaleX takes doodad whichDoodad returns real
native GetDoodadMatrixScaleY takes doodad whichDoodad returns real
native GetDoodadMatrixScaleZ takes doodad whichDoodad returns real
native SetDoodadMatrixScale takes doodad whichDoodad, real x, real y, real z returns nothing
native ResetDoodadMatrix takes doodad whichDoodad returns nothing
native SetDoodadOrientationEx takes doodad whichDoodad, real yaw, real pitch, real roll, integer eulerOrder returns nothing
native GetDoodadYaw takes doodad whichDoodad returns real
native SetDoodadYaw takes doodad whichDoodad, real yaw returns nothing
native GetDoodadFacing takes doodad whichDoodad returns real
native SetDoodadFacing takes doodad whichDoodad, real facing returns nothing
native GetDoodadPitch takes doodad whichDoodad returns real
native SetDoodadPitch takes doodad whichDoodad, real pitch returns nothing
native GetDoodadRoll takes doodad whichDoodad returns real
native SetDoodadRoll takes doodad whichDoodad, real roll returns nothing
native SetDoodadOrientation takes doodad whichDoodad, real yaw, real pitch, real roll returns nothing
native GetDoodadPlayerColour takes doodad whichDoodad returns playercolor
native SetDoodadPlayerColour takes doodad whichDoodad, playercolor color returns nothing
native GetDoodadModel takes doodad whichDoodad returns string
native SetDoodadModel takes doodad whichDoodad, string modelFile returns nothing
native SetDoodadModelEx takes doodad whichDoodad, string modelFile, integer playerId returns nothing
native GetDoodadMaterialTexture takes doodad whichDoodad, integer materialId, integer textureIndex returns string
native SetDoodadMaterialTexture takes doodad whichDoodad, string textureName, integer materialId, integer textureIndex returns nothing
native GetDoodadTexture takes doodad whichDoodad, integer textureIndex returns string
native SetDoodadTexture takes doodad whichDoodad, string textureName, integer textureIndex returns nothing
native SetDoodadReplaceableTexture takes doodad whichDoodad, string textureName, integer textureIndex returns nothing
native IsDoodadVisible takes doodad whichDoodad returns boolean
native ShowDoodad takes doodad whichDoodad, boolean isShow returns nothing
native SetDoodadAnimationWithRarityByIndex takes doodad whichDoodad, integer animIndex, raritycontrol rarity returns nothing
native SetDoodadAnimationWithRarity takes doodad whichDoodad, string animationName, raritycontrol rarity returns nothing
native SetDoodadAnimationByIndex takes doodad whichDoodad, integer animIndex returns nothing
native SetDoodadAnimationEx takes doodad whichDoodad, string animationName returns nothing
native QueueDoodadAnimationByIndex takes doodad whichDoodad, integer animIndex returns nothing
native QueueDoodadAnimation takes doodad whichDoodad, string animationName returns nothing
native GetDoodadAnimationOffsetPercent takes doodad whichDoodad returns real
native SetDoodadAnimationOffsetPercent takes doodad whichDoodad, real percent returns nothing
native IsDoodadAnimationFrozen takes doodad whichDoodad returns boolean
native SetDoodadAnimationFrozen takes doodad whichDoodad, boolean isFreeze returns nothing
native GetFilterDoodad takes nothing returns doodad
native GetEnumDoodad takes nothing returns doodad
native EnumDoodadsInRange takes real x, real y, real radius, boolexpr filter, code handlerFunc returns nothing
native EnumDoodadsInRangeEx takes real x, real y, real radius, integer typeId, boolean nearestOnly, boolexpr filter, code handlerFunc returns nothing
native EnumDoodadsInRect takes rect whichRect, boolexpr filter, code handlerFunc returns nothing
native EnumDoodadsInRectEx takes rect whichRect, integer typeId, boolean nearestOnly, boolexpr filter, code handlerFunc returns nothing

// UjAPI's: trackables.
native GetTrackableSprite takes trackable whichTrackable returns sprite
native GetTrackableSpriteFlag takes trackable whichTrackable returns spriteflag
native SetTrackableSpriteFlag takes trackable whichTrackable, spriteflag whichDrawFlag, boolean isSet returns nothing
native IsTrackableSpriteFlag takes trackable whichTrackable, spriteflag whichDrawFlag returns boolean
native IsTrackableVisible takes trackable whichTrackable returns boolean
native SetTrackableVisible takes trackable whichTrackable, boolean visibility returns nothing
native GetTrackableX takes trackable whichTrackable returns real
native GetTrackableY takes trackable whichTrackable returns real
native GetTrackableZ takes trackable whichTrackable returns real
native GetTrackableHeight takes trackable whichTrackable returns real
native GetTrackablePositionLoc takes trackable whichTrackable returns location
native SetTrackablePosition takes trackable whichTrackable, real x, real y returns nothing
native SetTrackablePositionWithZ takes trackable whichTrackable, real x, real y, real z returns nothing
native SetTrackablePositionLoc takes trackable whichTrackable, location loc returns nothing
native SetTrackableX takes trackable whichTrackable, real x returns nothing
native SetTrackableY takes trackable whichTrackable, real y returns nothing
native SetTrackableZ takes trackable whichTrackable, real z returns nothing
native SetTrackableHeight takes trackable whichTrackable, real height returns nothing
native GetTrackableScreenX takes trackable whichTrackable returns real
native GetTrackableScreenY takes trackable whichTrackable returns real
native GetTrackableScale takes trackable whichTrackable returns real
native SetTrackableScale takes trackable whichTrackable, real scale returns nothing
native GetTrackableTimeScale takes trackable whichTrackable returns real
native SetTrackableTimeScale takes trackable whichTrackable, real timescale returns nothing
native GetTrackablePlayerColour takes trackable whichTrackable returns playercolor
native SetTrackablePlayerColour takes trackable whichTrackable, playercolor color returns nothing
native GetTrackableColour takes trackable whichTrackable returns integer
native SetTrackableColour takes trackable whichTrackable, integer colour returns nothing
native SetTrackableAlpha takes trackable whichTrackable, integer alpha returns nothing
native SetTrackableVertexColour takes trackable whichTrackable, integer red, integer green, integer blue, integer alpha returns nothing
native GetTrackableMatrixScaleX takes trackable whichTrackable returns real
native GetTrackableMatrixScaleY takes trackable whichTrackable returns real
native GetTrackableMatrixScaleZ takes trackable whichTrackable returns real
native SetTrackableMatrixScale takes trackable whichTrackable, real x, real y, real z returns nothing
native ResetTrackableMatrix takes trackable whichTrackable returns nothing
native SetTrackableOrientationEx takes trackable whichTrackable, real yaw, real pitch, real roll, integer eulerOrder returns nothing
native GetTrackableYaw takes trackable whichTrackable returns real
native SetTrackableYaw takes trackable whichTrackable, real yaw returns nothing
native GetTrackableFacing takes trackable whichTrackable returns real
native SetTrackableFacing takes trackable whichTrackable, real facing returns nothing
native GetTrackablePitch takes trackable whichTrackable returns real
native SetTrackablePitch takes trackable whichTrackable, real pitch returns nothing
native GetTrackableRoll takes trackable whichTrackable returns real
native SetTrackableRoll takes trackable whichTrackable, real roll returns nothing
native SetTrackableOrientation takes trackable whichTrackable, real yaw, real pitch, real roll returns nothing
native GetTrackableMaterialTexture takes trackable whichTrackable, integer materialId, integer textureIndex returns string
native SetTrackableMaterialTexture takes trackable whichTrackable, string textureName, integer materialId, integer textureIndex returns nothing
native GetTrackableTexture takes trackable whichTrackable, integer textureIndex returns string
native SetTrackableTexture takes trackable whichTrackable, string textureName, integer textureIndex returns nothing
native SetTrackableReplaceableTexture takes trackable whichTrackable, string textureName, integer textureIndex returns nothing
native GetTrackableModel takes trackable whichTrackable returns string
native SetTrackableModel takes trackable whichTrackable, string modelName returns nothing
native SetTrackableModelEx takes trackable whichTrackable, string modelName, integer playerColour returns nothing
native GetTrackableModelObjectX takes trackable whichTrackable, string whichObject returns real
native GetTrackableModelObjectY takes trackable whichTrackable, string whichObject returns real
native GetTrackableModelObjectZ takes trackable whichTrackable, string whichObject returns real
native GetTrackableModelObjectPositionLoc takes trackable whichTrackable, string whichObject returns location
native GetTrackableCurrentAnimationId takes trackable whichTrackable returns integer
native GetTrackableCurrentAnimationName takes trackable whichTrackable returns string
native SetTrackableAnimationWithRarityByIndex takes trackable whichTrackable, integer animIndex, raritycontrol rarity returns nothing
native SetTrackableAnimationWithRarity takes trackable whichTrackable, string animationName, raritycontrol rarity returns nothing
native SetTrackableAnimationByIndex takes trackable whichTrackable, integer animIndex returns nothing
native SetTrackableAnimation takes trackable whichTrackable, string animationName returns nothing
native QueueTrackableAnimationByIndex takes trackable whichTrackable, integer animIndex returns nothing
native QueueTrackableAnimation takes trackable whichTrackable, string animationName returns nothing
native GetTrackableAnimationOffsetPercent takes trackable whichTrackable returns real
native SetTrackableAnimationOffsetPercent takes trackable whichTrackable, real percent returns nothing
native IsTrackableAnimationFrozen takes trackable whichTrackable returns boolean
native SetTrackableAnimationFrozen takes trackable whichTrackable, boolean isFreeze returns nothing
native GetTriggerTrackable takes nothing returns trackable
native GetFilterTrackable takes nothing returns trackable
native GetEnumTrackable takes nothing returns trackable
native EnumTrackablesInRange takes real x, real y, real radius, boolexpr filter, code handlerFunc returns nothing
native IsTrackableInRange takes trackable whichtrackable, trackable otherTrackable, real distance returns boolean
native IsTrackableInRangeXY takes trackable whichtrackable, real x, real y, real distance returns boolean
native IsTrackableInRangeLoc takes trackable whichtrackable, location whichLocation, real distance returns boolean

// UjAPI's natives of triggers and timers (src/game/triggers.rs).
native TriggerCountEvents takes trigger whichTrigger returns integer
native TriggerCountConditions takes trigger whichTrigger returns integer
native TriggerCountActions takes trigger whichTrigger returns integer
native GetTriggerEvent takes nothing returns event
native TriggerRemoveEventId takes trigger whichTrigger, eventid whichEventId, boolean removeAllOccurences returns nothing
native TriggerRemoveEvent takes trigger whichTrigger, event whichEvent returns nothing
native TriggerClearEvents takes trigger whichTrigger returns nothing
native TriggerClear takes trigger whichTrigger returns nothing
native TimerGetCallback takes timer whichTimer returns code
native TimerSetCallback takes timer whichTimer, code whichFunction returns nothing

// UjAPI's of the mouse's events (src/game/reforged_input.rs).
native GetMouseMoveEventScreenAxisEnabled takes nothing returns boolean
native SetMouseMoveEventScreenAxisEnabled takes boolean enable returns nothing
native GetMouseMoveEventWorldAxisEnabled takes nothing returns boolean
native SetMouseMoveEventWorldAxisEnabled takes boolean enable returns nothing
native GetMouseMoveEventDelay takes nothing returns integer
native SetMouseMoveEventDelay takes integer delay returns nothing
native GetTriggerPlayerMouseWorldX takes nothing returns real
native GetTriggerPlayerMouseWorldY takes nothing returns real
native GetTriggerPlayerMouseWorldZ takes nothing returns real
native GetTriggerPlayerMouseScreenX takes nothing returns real
native GetTriggerPlayerMouseScreenY takes nothing returns real

// UjAPI's of units' and abilities' events (src/game/unit_events.rs).
native GetTriggerAbilityPreviousLevel takes nothing returns integer

// UjAPI's events of widgets (src/game/widget_events.rs).
native TriggerRegisterWidgetEvent takes trigger whichTrigger, widget whichWidget, widgetevent whichWidgetEvent returns event

// UjAPI's of players (src/game/player_ways.rs).
constant native ConvertTradeState takes integer i returns tradestate
native GetPlayerMask takes player whichPlayer returns integer
native ForceGetPlayerMask takes force whichForce returns integer
native ForceCountPlayers takes force whichForce returns integer
native GetHostPlayer takes nothing returns player
native GetPlayerAPM takes player whichPlayer returns real
native GetPlayerPathingLimit takes player whichPlayer, integer queueType returns integer
native SetPlayerPathingLimit takes player whichPlayer, integer value returns nothing
native SetPlayerPathingLimitEx takes player whichPlayer, integer queueType, integer value returns nothing
native IsPlayerMuted takes player whichPlayer returns boolean
native SetPlayerMuted takes player whichPlayer, boolean isMute returns nothing
native IsPlayerMutedForPlayer takes player whichPlayer, player toPlayer returns boolean
native SetPlayerMutedForPlayer takes player whichPlayer, player toPlayer, boolean isMute returns nothing
native TradePlayerResources takes player fromPlayer, player toPlayer, integer gold, integer lumber returns nothing
native GetTradeSource takes nothing returns player
native SetTradeSource takes player whichPlayer returns nothing
native GetTradeTarget takes nothing returns player
native SetTradeTarget takes player whichPlayer returns nothing
native GetTradeGold takes nothing returns integer
native SetTradeGold takes integer amount returns nothing
native GetTradeLumber takes nothing returns integer
native SetTradeLumber takes integer amount returns nothing
native IsTradeState takes tradestate whichTradeState returns boolean
native SetTradeState takes tradestate whichTradeState, boolean isSet returns nothing

// UjAPI's of destructables (src/game/destructable_ways.rs).
constant native ConvertDestructableStringField takes integer i returns destructablestringfield
native GetDestructableVariation takes destructable whichDestructable returns integer
native SetDestructableVariation takes destructable whichDestructable, integer variation returns nothing
native SetDestructableVariationEx takes destructable whichDestructable, integer variation, boolean ignoreStateCheck returns nothing
native IsDestructableBlighted takes destructable whichDestructable returns boolean
native SetDestructableBlighted takes destructable whichDestructable, boolean flag returns nothing
native GetDestructableStringField takes destructable whichDestructable, destructablestringfield whichField returns string
native SetDestructableStringField takes destructable whichDestructable, destructablestringfield whichField, string value returns boolean
native EnumDestructablesInRange takes real x, real y, real radius, boolexpr filter, code handlerFunc returns nothing

// UjAPI's of strings, by bytes as StringLength and SubString (src/game/texts.rs).
native StringContains takes string s, string whichString, boolean caseSensitive returns boolean
native StringFind takes string s, string whichString, boolean caseSensitive returns integer
native StringFindFirstOf takes string s, string whichString, boolean caseSensitive returns integer
native StringFindFirstNotOf takes string s, string whichString, boolean caseSensitive returns integer
native StringFindLastOf takes string s, string whichString, boolean caseSensitive returns integer
native StringFindLastNotOf takes string s, string whichString, boolean caseSensitive returns integer
native StringOccurrences takes string s, string whichString, boolean caseSensitive returns integer
native StringTrimLeft takes string s, boolean caseSensitive returns string
native StringTrimRight takes string s, boolean caseSensitive returns string
native StringTrim takes string s, boolean caseSensitive returns string
native StringReverse takes string s, boolean caseSensitive returns string
native StringReplace takes string s, string whichString, string replaceWith, boolean caseSensitive returns string
native StringInsert takes string s, string whichString, integer whichPosition, boolean caseSensitive returns string

// Strings by characters: places are characters', the case any alphabet's (src/game/texts.rs).
native StringCharLength takes string s returns integer
native StringCharAt takes string s, integer charIndex returns string
native StringCharSubstring takes string s, integer charStart, integer charEnd returns string
native StringCharContains takes string s, string whichString, boolean caseSensitive returns boolean
native StringCharFind takes string s, string whichString, boolean caseSensitive returns integer
native StringCharFindFirstOf takes string s, string whichChars, boolean caseSensitive returns integer
native StringCharFindFirstNotOf takes string s, string whichChars, boolean caseSensitive returns integer
native StringCharFindLastOf takes string s, string whichChars, boolean caseSensitive returns integer
native StringCharFindLastNotOf takes string s, string whichChars, boolean caseSensitive returns integer
native StringCharOccurrences takes string s, string whichString, boolean caseSensitive returns integer
native StringCharTrimLeft takes string s returns string
native StringCharTrimRight takes string s returns string
native StringCharTrim takes string s returns string
native StringCharReverse takes string s returns string
native StringCharReplace takes string s, string whichString, string replaceWith, boolean caseSensitive returns string
native StringCharInsert takes string s, string whichString, integer charIndex returns string
native StringCharCase takes string s, boolean upper returns string
native StringCharCodeAt takes string s, integer charIndex returns integer
native StringFromCharCode takes integer charCode returns string
native StringCharToByte takes string s, integer charIndex returns integer
native StringByteToChar takes string s, integer byteIndex returns integer

// UjAPI's: a hashtable's other values (src/game/table_values.rs).
native SaveHandle takes hashtable whichHashtable, integer parentKey, integer childKey, handle whichHandle returns boolean
native LoadHandle takes hashtable whichHashtable, integer parentKey, integer childKey returns handle
native SaveAttackTypeHandle takes hashtable whichHashtable, integer parentKey, integer childKey, attacktype whichAttackType returns boolean
native LoadAttackTypeHandle takes hashtable whichHashtable, integer parentKey, integer childKey returns attacktype
native SaveDamageTypeHandle takes hashtable whichHashtable, integer parentKey, integer childKey, damagetype whichDamageType returns boolean
native LoadDamageTypeHandle takes hashtable whichHashtable, integer parentKey, integer childKey returns damagetype
native SaveWeaponTypeHandle takes hashtable whichHashtable, integer parentKey, integer childKey, weapontype whichWeaponType returns boolean
native LoadWeaponTypeHandle takes hashtable whichHashtable, integer parentKey, integer childKey returns weapontype
native SaveCode takes hashtable whichHashtable, integer parentKey, integer childKey, code whichCode returns boolean
native LoadCode takes hashtable whichHashtable, integer parentKey, integer childKey returns code

// UjAPI's: the pictures on the ground (src/game/ground_images.rs).
native CreateImageSimple takes string file, real sizeX, real sizeY, real posX, real posY, real posZ, integer imageType returns image
native GetImageType takes image whichImage returns integer
native GetImageX takes image whichImage returns real
native SetImageX takes image whichImage, real sizeX returns nothing
native GetImageY takes image whichImage returns real
native SetImageY takes image whichImage, real sizeY returns nothing
native GetImageZ takes image whichImage returns real
native SetImageZ takes image whichImage, real sizeZ returns nothing
native GetImagePositionLoc takes image whichImage returns location
native SetImagePositionLoc takes image whichImage, location whichLocation returns nothing
native GetImageScreenX takes image whichImage returns real
native GetImageScreenY takes image whichImage returns real
native GetImageOriginX takes image whichImage returns real
native SetImageOriginX takes image whichImage, real originX returns nothing
native GetImageOriginY takes image whichImage returns real
native SetImageOriginY takes image whichImage, real originY returns nothing
native SetImageOrigin takes image whichImage, real origin returns nothing
native SetImageOriginEx takes image whichImage, real originX, real originY returns nothing
native GetImageSizeX takes image whichImage returns real
native SetImageSizeX takes image whichImage, real sizeX returns nothing
native GetImageSizeY takes image whichImage returns real
native SetImageSizeY takes image whichImage, real sizeY returns nothing
native SetImageSize takes image whichImage, real size returns nothing
native SetImageSizeEx takes image whichImage, real sizeX, real sizeY returns nothing
native GetImageColour takes image whichImage returns integer
native IsImageRenderAlways takes image whichImage returns boolean
native IsImageRenderAboveWater takes image whichImage returns boolean
native IsImageVisible takes image whichImage returns boolean
native GetImageConstantHeight takes image whichImage returns real
native GetImageTexture takes image whichImage returns string
native SetImageTexture takes image whichImage, string imagePath returns nothing

// UjAPI's of fog modifiers (src/game/fog_modifiers.rs).
native FogUpdate takes nothing returns nothing
native IsFogModifierPlayerMask takes fogmodifier whichFogModifier, integer playerMask returns boolean
native GetFogModifierPlayerMask takes fogmodifier whichFogModifier returns integer
native SetFogModifierPlayerMask takes fogmodifier whichFogModifier, integer playerMask returns nothing
native GetFogModifierForPlayer takes fogmodifier whichFogModifier returns player
native SetFogModifierForPlayer takes fogmodifier whichFogModifier, player whichPlayer returns nothing
native AddFogModifierPlayer takes fogmodifier whichFogModifier, player whichPlayer returns nothing
native RemoveFogModifierPlayer takes fogmodifier whichFogModifier, player whichPlayer returns nothing
native IsFogModifierFogState takes fogmodifier whichFogModifier, fogstate whichState returns boolean
native SetFogModifierFogState takes fogmodifier whichFogModifier, fogstate whichState, boolean isSet returns nothing
native GetFogModifierX takes fogmodifier whichFogModifier returns real
native SetFogModifierX takes fogmodifier whichFogModifier, real x returns nothing
native GetFogModifierY takes fogmodifier whichFogModifier returns real
native SetFogModifierY takes fogmodifier whichFogModifier, real y returns nothing
native GetFogModifierZ takes fogmodifier whichFogModifier returns real
native SetFogModifierZ takes fogmodifier whichFogModifier, real z returns nothing
native GetFogModifierRadius takes fogmodifier whichFogModifier returns real
native SetFogModifierRadius takes fogmodifier whichFogModifier, real radius returns nothing
native SetFogModifierRadiusEx takes fogmodifier whichFogModifier, real x, real y, real radius returns nothing
native SetFogModifierPosition takes fogmodifier whichFogModifier, real x, real y returns nothing
native SetFogModifierPositionWithZ takes fogmodifier whichFogModifier, real x, real y, real z returns nothing
native SetFogModifierPositionLoc takes fogmodifier whichFogModifier, location whichLocation returns nothing
native GetFogModifierRect takes fogmodifier whichFogModifier returns rect
native SetFogModifierRect takes fogmodifier whichFogModifier, rect whichRect returns nothing
native SetFogModifierRectEx takes fogmodifier whichFogModifier, real minX, real minY, real maxX, real maxY returns nothing

// UjAPI's: one thing as another (src/game/conversions.rs), the world, the screen and the minimap (screen_places.rs).
native B2I takes boolean b returns integer
native B2S takes boolean b returns string
native IntegerToHandle takes integer i returns handle
native I2C takes integer i returns code
native C2I takes code c returns integer
native StringToBase64 takes string s returns string
native StringFromBase64 takes string s returns string
native WorldToScreenX takes real x, real y, real z returns real
native WorldToScreenY takes real x, real y, real z returns real
native ScreenToWorldX takes real x, real y returns real
native ScreenToWorldY takes real x, real y returns real
native ScreenToWorldZ takes real x, real y returns real
native WorldToMinimapX takes real x, real y, real z returns real
native WorldToMinimapY takes real x, real y, real z returns real
native MinimapToWorldX takes real x, real y returns real
native MinimapToWorldY takes real x, real y returns real
native MinimapToWorldZ takes real x, real y returns real

// The ground's height and its water at a place (src/game/ground_places.rs). As the
// map has it, the same for all players: craters and waves aren't counted.
native GetTerrainHeightAt takes real x, real y returns real
native GetWaterHeightAt takes real x, real y returns real
native GetWaterDepthAt takes real x, real y returns real
native IsWaterAt takes real x, real y returns boolean
native IsWaterDeepAt takes real x, real y returns boolean
native IsShoreAt takes real x, real y returns boolean
// What's seen now, as GetLocationZ: with craters and waves, each player's own.
// For what is only looked at.
native GetSurfaceHeightAt takes real x, real y returns real

// The game's rules (src/game/game_rules.rs): the same for all players. The
// bounds of a unit's speed whose type sets none of its own, every unit's worked
// out again at once.
native GetMoveSpeedMinAllowed takes nothing returns real
native SetMoveSpeedMinAllowed takes real value returns nothing
native GetMoveSpeedMaxAllowed takes nothing returns real
native SetMoveSpeedMaxAllowed takes real value returns nothing
// How many times faster attacks may get: 0.2 and 5 in the game.
native GetAttackSpeedMinBonus takes nothing returns real
native SetAttackSpeedMinBonus takes real value returns nothing
native GetAttackSpeedMaxBonus takes nothing returns real
native SetAttackSpeedMaxBonus takes real value returns nothing
// How far anyone sees at most: 1800 in the game.
native GetVisionMax takes nothing returns real
native SetVisionMax takes real value returns nothing
// What the spell of the event is cast at: a unit, an item or a destructable.
constant native GetSpellTargetWidget takes nothing returns widget
// Whether target may be aimed at by these flags; whichWidget is who aims, null for no one.
native IsWidgetTargetAllowed takes widget whichWidget, widget target, targetflag whichFlags returns boolean
// A building begun with no builder: it goes up by itself, workers may help.
native CreateBuilding takes player whichPlayer, integer unitTypeId, real x, real y, real facing returns unit
native CreateBuildingEx takes player whichPlayer, integer unitTypeId, real x, real y, real facing, boolean isAutoBuild, boolean workersCanAssist returns unit
// A widget in others' way again, out of it.
native ActivateWidgetCollision takes widget whichWidget, boolean causeInterferenceEvents, boolean isPathingObstacle, boolean liveFootprint returns nothing
native DeactivateWidgetCollision takes widget whichWidget, boolean causeInterferenceEvents, boolean liveFootprint returns nothing
// A constant of the game's as a text, the map's own first (MiscData.txt, MiscGame.txt).
native GetMiscDataString takes string sectionName, string optionName, integer index returns string
