// jvm: what wc3-run gives a map besides the game's common.j. The one
// list of it: wc3-run's natives are checked against it (src/game/jvm.rs),
// the editor and a build for jvm (wc3-rs, [build] script=jvm) read it,
// warraft.org's posts describe it (tools/jvm-site.sh: which differ).

type framehandle extends agent
type originframetype extends handle
type framepointtype extends handle
type frameeventtype extends handle
type textaligntype extends handle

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

globals
    constant originframetype ORIGIN_FRAME_GAME_UI = ConvertOriginFrameType(0)
    constant originframetype ORIGIN_FRAME_COMMAND_BUTTON = ConvertOriginFrameType(1)
    constant originframetype ORIGIN_FRAME_HERO_BAR = ConvertOriginFrameType(2)
    constant originframetype ORIGIN_FRAME_HERO_BUTTON = ConvertOriginFrameType(3)
    constant originframetype ORIGIN_FRAME_HERO_HP_BAR = ConvertOriginFrameType(4)
    constant originframetype ORIGIN_FRAME_HERO_MANA_BAR = ConvertOriginFrameType(5)
    constant originframetype ORIGIN_FRAME_ITEM_BUTTON = ConvertOriginFrameType(7)
    constant originframetype ORIGIN_FRAME_MINIMAP = ConvertOriginFrameType(8)
    constant originframetype ORIGIN_FRAME_MINIMAP_BUTTON = ConvertOriginFrameType(9)
    constant originframetype ORIGIN_FRAME_SYSTEM_BUTTON = ConvertOriginFrameType(10)
    constant originframetype ORIGIN_FRAME_PORTRAIT = ConvertOriginFrameType(16)
    constant originframetype ORIGIN_FRAME_WORLD_FRAME = ConvertOriginFrameType(17)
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
endglobals
