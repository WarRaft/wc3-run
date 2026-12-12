// The UI's frames (src/game/frames.rs): Reforged's natives and UjAPI's
// origin frames on 1.26a, wc3-run's own (tests/maps/frames.sh).
type framehandle extends handle
type originframetype extends handle
type framepointtype extends handle
native ConvertOriginFrameType takes integer i returns originframetype
native ConvertFramePointType takes integer i returns framepointtype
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
native FrameHold takes framehandle frame, integer what, boolean hold returns nothing
native BlzFrameSetText takes framehandle frame, string text returns nothing
native BlzFrameGetText takes framehandle frame returns string
native BlzFrameSetTexture takes framehandle frame, string texFile, integer flag, boolean blend returns nothing
native BlzFrameSetModel takes framehandle frame, string modelFile, integer cameraIndex returns nothing
native BlzLoadTOCFile takes string TOCFile returns boolean
native BlzCreateFrame takes string name, framehandle owner, integer priority, integer createContext returns framehandle
native BlzCreateSimpleFrame takes string name, framehandle owner, integer createContext returns framehandle
native BlzCreateFrameByType takes string typeName, string name, framehandle owner, string inherits, integer createContext returns framehandle
native BlzFrameGetParent takes framehandle frame returns framehandle
native BlzFrameSetParent takes framehandle frame, framehandle parent returns nothing
native BlzFrameGetChildrenCount takes framehandle frame returns integer
native BlzFrameGetChild takes framehandle frame, integer index returns framehandle
native BlzFrameGetName takes framehandle frame returns string
native BlzDestroyFrame takes framehandle frame returns nothing
native BlzGetLocalClientWidth takes nothing returns integer
native BlzGetLocalClientHeight takes nothing returns integer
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
constant originframetype ORIGIN_FRAME_RESOURCE_BAR = ConvertOriginFrameType(28)
constant originframetype ORIGIN_FRAME_UPPERBUTTON_BAR = ConvertOriginFrameType(31)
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
constant integer FRAME_HOLD_TEXT = 1
constant integer FRAME_HOLD_TEXTURE = 2
constant integer FRAME_HOLD_MODEL = 4
constant integer FRAME_HOLD_POINTS = 8
constant integer FRAME_HOLD_VISIBLE = 16

library FrameTests initializer Init

    globals
        private boolean loaded = false
        private boolean toc = false
        private framehandle second = null
    endglobals

    // The map's own frames (its UI\Made.toc's FDF): a backdrop with a
    // text, a simple frame with a texture and a string; one made in
    // another context and destroyed, one of no definition.
    private function Make takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle box
        local framehandle simple
        set toc = BlzLoadTOCFile("UI\\Made.toc")
        set box = BlzCreateFrame("MadeBox", ui, 0, 0)
        call BlzFrameSetAbsPoint(box, FRAMEPOINT_CENTER, 0.4, 0.35)
        set simple = BlzCreateSimpleFrame("MadeSimple", ui, 0)
        call BlzFrameSetAbsPoint(simple, FRAMEPOINT_TOPLEFT, 0.05, 0.5)
        call BlzFrameSetText(BlzGetFrameByName("MadeSimpleString", 0), "Simple, set")
        call BlzCreateFrame("MadeBox", ui, 0, 1)
        call BlzDestroyFrame(BlzGetFrameByName("MadeBox", 1))
        call BlzCreateFrame("NoSuchFrame", ui, 0, 0)
        // By a type: a backdrop of none, a button inheriting the game's.
        set box = BlzCreateFrameByType("BACKDROP", "ByTypeBox", ui, "", 0)
        call BlzFrameSetSize(box, 0.06, 0.06)
        call BlzFrameSetAbsPoint(box, FRAMEPOINT_TOPRIGHT, 0.78, 0.5)
        call BlzFrameSetTexture(box, "ReplaceableTextures\\CommandButtons\\BTNKnight.blp", 0, true)
        set box = BlzCreateFrameByType("GLUETEXTBUTTON", "ByTypeButton", ui, "ScriptDialogButton", 0)
        call BlzFrameSetAbsPoint(box, FRAMEPOINT_TOPRIGHT, 0.78, 0.4)
        call BlzFrameSetText(box, "По виду")
        call BlzCreateFrameByType("NOSUCHTYPE", "ByTypeNone", ui, "", 0)
        // The backdrop by type put under the map's box.
        call BlzFrameSetParent(BlzGetFrameByName("ByTypeBox", 0), BlzGetFrameByName("MadeBox", 0))
        // Under its own child: refused.
        call BlzFrameSetParent(BlzGetFrameByName("MadeBox", 0), BlzGetFrameByName("ByTypeBox", 0))
        // A button's first child moved: the second's number still its own.
        set box = BlzGetFrameByName("ByTypeButton", 0)
        set second = BlzFrameGetChild(box, 1)
        call BlzFrameSetParent(BlzFrameGetChild(box, 0), BlzGetFrameByName("MadeBox", 0))
        // A text taken out of a box destroyed after.
        call BlzCreateFrame("MadeBox", ui, 0, 3)
        call BlzFrameSetParent(BlzGetFrameByName("MadeBoxText", 3), ui)
        call BlzDestroyFrame(BlzGetFrameByName("MadeBox", 3))
        call BlzFrameSetVisible(BlzGetFrameByName("MadeBoxText", 3), false)
        // A simple frame under another.
        call BlzCreateSimpleFrame("MadeSimple", ui, 1)
        call BlzFrameSetParent(BlzGetFrameByName("MadeSimple", 1), BlzGetFrameByName("MadeSimple", 0))
    endfunction

    private function Same takes framehandle a, framehandle b returns string
        if a == b and a != null then
            return "same"
        endif
        return "not " + I2S(GetHandleId(a)) + " " + I2S(GetHandleId(b))
    endfunction

    // Parents, children, names.
    private function Family takes nothing returns nothing
        local framehandle box = BlzGetFrameByName("MadeBox", 0)
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle first = BlzFrameGetChild(ui, 0)
        call Preload("text's parent [" + Same(BlzFrameGetParent(BlzGetFrameByName("MadeBoxText", 0)), box) + "]")
        call Preload("box's children [" + I2S(BlzFrameGetChildrenCount(box)) + " " + BlzFrameGetName(BlzFrameGetChild(box, 0)) + " " + BlzFrameGetName(BlzFrameGetChild(box, 1)) + "]")
        call Preload("moved's parent [" + Same(BlzFrameGetParent(BlzGetFrameByName("ByTypeBox", 0)), box) + "]")
        call Preload("names [" + BlzFrameGetName(BlzGetFrameByName("ConsoleUI", 0)) + " " + BlzFrameGetName(BlzGetFrameByName("MadeSimpleString", 0)) + " " + BlzFrameGetName(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0)) + "]")
        call Preload("button's children [" + I2S(BlzFrameGetChildrenCount(BlzGetFrameByName("ByTypeButton", 0))) + "]")
        call Preload("the UI's first [" + I2S(BlzFrameGetChildrenCount(ui)) + " " + BlzFrameGetName(first) + " " + Same(BlzFrameGetParent(first), ui) + " " + Same(BlzFrameGetChild(ui, 0), first) + "]")
        call Preload("the second [" + Same(BlzFrameGetChild(BlzGetFrameByName("ByTypeButton", 0), 0), second) + " " + BlzFrameGetName(second) + " " + Same(BlzFrameGetParent(second), BlzGetFrameByName("ByTypeButton", 0)) + "]")
        call Preload("not Latin [" + BlzFrameGetText(BlzGetFrameByName("ByTypeButton", 0)) + " " + I2S(StringLength(BlzFrameGetText(BlzGetFrameByName("ByTypeButton", 0)))) + "]")
        call Preload("taken out [" + Same(BlzFrameGetParent(BlzGetFrameByName("MadeBoxText", 3)), ui) + " " + I2S(GetHandleId(BlzGetFrameByName("MadeBox", 3))) + "]")
        call Preload("simple's child [" + Same(BlzFrameGetChild(BlzGetFrameByName("MadeSimple", 0), 0), BlzGetFrameByName("MadeSimple", 1)) + "]")
        call Preload("simple's parent [" + BlzFrameGetName(BlzFrameGetParent(BlzGetFrameByName("MadeSimple", 0))) + " " + I2S(BlzFrameGetChildrenCount(BlzFrameGetParent(BlzGetFrameByName("MadeSimple", 0)))) + "]")
    endfunction

    // What the script set, then: saved at 1 s, written at 3 s (the
    // loaded game too: ours put on its UI again).
    private function Set takes nothing returns nothing
        local framehandle button = BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 5)
        call BlzFrameSetSize(button, 0.05, 0.04)
        call BlzFrameSetPoint(BlzGetOriginFrame(ORIGIN_FRAME_PORTRAIT, 0), FRAMEPOINT_BOTTOMLEFT, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), FRAMEPOINT_BOTTOMLEFT, 0.1, 0.1)
        // Text (a TEXT's, a simple frame's String), a backdrop's texture,
        // a sprite's model.
        call BlzFrameSetText(BlzGetFrameByName("AllianceTitle", 0), "Set by |cffffcc00BlzFrameSetText|r")
        call BlzFrameSetTexture(BlzGetFrameByName("CinematicBottomBorder", 0), "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, true)
        call BlzFrameSetModel(BlzGetFrameByName("CinematicPortrait", 0), "UI\\Glues\\MainMenu\\WarCraftIIILogo\\WarCraftIIILogo.mdl", 0)
        // A missing one: nothing (said in wc3-run's log).
        call BlzFrameSetTexture(BlzGetFrameByName("CinematicTopBorder", 0), "No\\Such\\File.blp", 0, true)
        // Held against the game: the selected unit's name, a command
        // button hidden (the next not held: the game shows it).
        call BlzFrameSetText(BlzGetFrameByName("SimpleNameValue", 0), "Held name")
        call FrameHold(BlzGetFrameByName("SimpleNameValue", 0), FRAME_HOLD_TEXT, true)
        call BlzFrameSetVisible(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0), false)
        call FrameHold(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0), FRAME_HOLD_VISIBLE, true)
        call BlzFrameSetVisible(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 1), false)
        // The damage icon's picture, the armor icon's place, the
        // cinematic portrait's model: the game sets them as a unit's
        // selected and a scene's played.
        call BlzFrameSetTexture(BlzGetFrameByName("InfoPanelIconBackdrop", 0), "ReplaceableTextures\\CommandButtons\\BTNGrunt.blp", 0, true)
        call FrameHold(BlzGetFrameByName("InfoPanelIconBackdrop", 0), FRAME_HOLD_TEXTURE, true)
        call BlzFrameClearAllPoints(BlzGetFrameByName("SimpleInfoPanelIconArmor", 2))
        call BlzFrameSetAbsPoint(BlzGetFrameByName("SimpleInfoPanelIconArmor", 2), FRAMEPOINT_TOPLEFT, 0.3, 0.4)
        call FrameHold(BlzGetFrameByName("SimpleInfoPanelIconArmor", 2), FRAME_HOLD_POINTS, true)
        call FrameHold(BlzGetFrameByName("CinematicPortrait", 0), FRAME_HOLD_MODEL, true)
        // A command button's icon: the game's (Patrol) as the unit's
        // selected not put.
        call BlzFrameSetTexture(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 2), "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, true)
        call FrameHold(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 2), FRAME_HOLD_TEXTURE, true)
        call SelectUnit(CreateUnit(Player(0), 'hfoo', 0, 0, 270), true)
        call SetCinematicScene('hpea', PLAYER_COLOR_BLUE, "Peasant", "A scene", 2, 2)
        call Make()
    endfunction

    private function B2S takes boolean b returns string
        if b then
            return "shown"
        endif
        return "hidden"
    endfunction

    private function Dump takes nothing returns nothing
        local framehandle portrait = BlzGetOriginFrame(ORIGIN_FRAME_PORTRAIT, 0)
        local framehandle button = BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 5)
        call PreloadGenClear()
        call PreloadGenStart()
        call Preload("portrait [" + I2S(GetHandleId(portrait)) + "]")
        call Preload("button [" + I2S(GetHandleId(button)) + "]")
        call Preload("again [" + I2S(GetHandleId(BlzGetOriginFrame(ORIGIN_FRAME_PORTRAIT, 0))) + "]")
        call Preload("console [" + I2S(GetHandleId(BlzGetFrameByName("ConsoleUI", 0))) + "]")
        call Preload("nothing [" + I2S(GetHandleId(BlzGetFrameByName("NoSuchFrame", 0))) + "]")
        call Preload("button size [" + R2SW(BlzFrameGetWidth(button), 1, 3) + " " + R2SW(BlzFrameGetHeight(button), 1, 3) + "]")
        call Preload("window [" + I2S(BlzGetLocalClientWidth()) + " " + I2S(BlzGetLocalClientHeight()) + "]")
        call Preload("alliance title [" + BlzFrameGetText(BlzGetFrameByName("AllianceTitle", 0)) + "]")
        call Preload("held name [" + BlzFrameGetText(BlzGetFrameByName("SimpleNameValue", 0)) + "]")
        call Preload("held button [" + B2S(BlzFrameIsVisible(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0))) + "], not held [" + B2S(BlzFrameIsVisible(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 1))) + "]")
        // Held no more: what the game wanted meanwhile.
        call FrameHold(BlzGetFrameByName("SimpleNameValue", 0), FRAME_HOLD_TEXT, false)
        call FrameHold(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0), FRAME_HOLD_VISIBLE, false)
        call FrameHold(BlzGetFrameByName("InfoPanelIconBackdrop", 0), FRAME_HOLD_TEXTURE, false)
        call FrameHold(BlzGetFrameByName("SimpleInfoPanelIconArmor", 2), FRAME_HOLD_POINTS, false)
        call FrameHold(BlzGetFrameByName("CinematicPortrait", 0), FRAME_HOLD_MODEL, false)
        call FrameHold(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 2), FRAME_HOLD_TEXTURE, false)
        call Preload("released name [" + BlzFrameGetText(BlzGetFrameByName("SimpleNameValue", 0)) + "]")
        call Preload("released button [" + B2S(BlzFrameIsVisible(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0))) + "]")
        call Preload("no text [" + BlzFrameGetText(BlzGetFrameByName("CinematicBottomBorder", 0)) + "]")
        // The map's own.
        if toc then
            call Preload("toc [read]")
        else
            call Preload("toc [not read]")
        endif
        call Preload("made box [" + I2S(GetHandleId(BlzGetFrameByName("MadeBox", 0))) + " " + R2SW(BlzFrameGetWidth(BlzGetFrameByName("MadeBox", 0)), 1, 3) + " " + B2S(BlzFrameIsVisible(BlzGetFrameByName("MadeBox", 0))) + "]")
        call Preload("made text [" + BlzFrameGetText(BlzGetFrameByName("MadeBoxText", 0)) + "]")
        call Preload("made simple [" + R2SW(BlzFrameGetWidth(BlzGetFrameByName("MadeSimple", 0)), 1, 3) + " " + BlzFrameGetText(BlzGetFrameByName("MadeSimpleString", 0)) + "]")
        call Preload("made at init [" + R2SW(BlzFrameGetWidth(BlzGetFrameByName("MadeBox", 2)), 1, 3) + "]")
        call Preload("by type [" + R2SW(BlzFrameGetWidth(BlzGetFrameByName("ByTypeBox", 0)), 1, 3) + " " + R2SW(BlzFrameGetWidth(BlzGetFrameByName("ByTypeButton", 0)), 1, 3) + " " + BlzFrameGetText(BlzGetFrameByName("ByTypeButton", 0)) + "], none [" + I2S(GetHandleId(BlzGetFrameByName("ByTypeNone", 0))) + "]")
        call Family()
        call Preload("destroyed [" + I2S(GetHandleId(BlzGetFrameByName("MadeBox", 1))) + "], none [" + I2S(GetHandleId(BlzCreateFrame("NoSuchFrame", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), 0, 0))) + "]")
        if loaded then
            call PreloadGenEnd("Logs\\wc3run-frames-loaded.txt")
        else
            call PreloadGenEnd("Logs\\wc3run-frames-saved.txt")
        endif
    endfunction

    // The saved game's (its timer is in the save: not the loaded's).
    private function DumpSaved takes nothing returns nothing
        if not loaded then
            call Dump()
        endif
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("wc3run-frames.w3z")
    endfunction

    private function OnLoad takes nothing returns boolean
        set loaded = true
        call TimerStart(CreateTimer(), 2.0, false, function Dump)
        return false
    endfunction

    private function Init takes nothing returns nothing
        local trigger t = CreateTrigger()
        // Made in the map's initialization (as the UI's made, if it isn't).
        call BlzLoadTOCFile("UI\\Made.toc")
        call BlzFrameSetAbsPoint(BlzCreateFrame("MadeBox", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), 0, 2), FRAMEPOINT_TOP, 0.4, 0.55)
        call TriggerRegisterGameEvent(t, EVENT_GAME_LOADED)
        call TriggerAddCondition(t, Condition(function OnLoad))
        call TimerStart(CreateTimer(), 0.0, false, function Set)
        call TimerStart(CreateTimer(), 1.0, false, function Save)
        call TimerStart(CreateTimer(), 3.0, false, function DumpSaved)
    endfunction

endlibrary
