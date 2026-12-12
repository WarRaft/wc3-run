// How the frames look (src/game/frame_looks.rs): Reforged's natives on
// 1.26a (tests/maps/frame-looks.sh).
type framehandle extends handle
type originframetype extends handle
type framepointtype extends handle
type textaligntype extends handle
type frameeventtype extends handle
native ConvertFrameEventType takes integer i returns frameeventtype
native BlzTriggerRegisterFrameEvent takes trigger whichTrigger, framehandle frame, frameeventtype eventId returns event
native BlzFrameGetText takes framehandle frame returns string
native BlzFrameSetSpriteAnimate takes framehandle frame, integer primaryProp, integer flags returns nothing
native BlzFrameAddText takes framehandle frame, string text returns nothing
native BlzFrameCageMouse takes framehandle frame, boolean enable returns nothing
native ConvertOriginFrameType takes integer i returns originframetype
native ConvertFramePointType takes integer i returns framepointtype
native BlzGetOriginFrame takes originframetype frameType, integer index returns framehandle
native BlzGetFrameByName takes string name, integer createContext returns framehandle
native BlzFrameSetPoint takes framehandle frame, framepointtype point, framehandle relative, framepointtype relativePoint, real x, real y returns nothing
native BlzFrameSetAbsPoint takes framehandle frame, framepointtype point, real x, real y returns nothing
native BlzFrameSetSize takes framehandle frame, real width, real height returns nothing
native BlzFrameSetText takes framehandle frame, string text returns nothing
native BlzLoadTOCFile takes string TOCFile returns boolean
native BlzCreateFrame takes string name, framehandle owner, integer priority, integer createContext returns framehandle
native BlzCreateSimpleFrame takes string name, framehandle owner, integer createContext returns framehandle
native BlzCreateFrameByType takes string typeName, string name, framehandle owner, string inherits, integer createContext returns framehandle
native BlzDestroyFrame takes framehandle frame returns nothing
native BlzFrameGetName takes framehandle frame returns string
native BlzFrameSetTexture takes framehandle frame, string texFile, integer flag, boolean blend returns nothing
native BlzFrameSetModel takes framehandle frame, string modelFile, integer cameraIndex returns nothing
native BlzFrameSetMinMaxValue takes framehandle frame, real minValue, real maxValue returns nothing
native BlzFrameSetValue takes framehandle frame, real value returns nothing
native BlzFrameIsVisible takes framehandle frame returns boolean
native BlzFrameSetAlpha takes framehandle frame, integer alpha returns nothing
native BlzFrameGetAlpha takes framehandle frame returns integer
native BlzFrameSetScale takes framehandle frame, real scale returns nothing
native BlzConvertColor takes integer a, integer r, integer g, integer b returns integer
native BlzFrameSetTextColor takes framehandle frame, integer color returns nothing
native BlzFrameSetVertexColor takes framehandle frame, integer color returns nothing
native BlzFrameSetFont takes framehandle frame, string fileName, real height, integer flags returns nothing
native ConvertTextAlignType takes integer i returns textaligntype
native BlzFrameSetTextAlignment takes framehandle frame, textaligntype vert, textaligntype horz returns nothing
native BlzFrameSetLevel takes framehandle frame, integer level returns nothing
native BlzFrameSetTooltip takes framehandle frame, framehandle tooltip returns nothing
globals
    constant originframetype ORIGIN_FRAME_GAME_UI = ConvertOriginFrameType(0)
    constant framepointtype FRAMEPOINT_TOPLEFT = ConvertFramePointType(0)
endglobals

library FrameLookTests initializer Init

    globals
        private string array lines
        private integer count = 0
        private boolean loaded = false
        private boolean caged = false
        private framehandle ui
        private constant string WHITE = "Textures\\white.blp"
        private constant string FONT = "Fonts\\FRIZQT__.TTF"
        private constant integer RED = 0xFFFF0000
        private constant integer GREEN = 0xFF00FF00
        private constant integer BLUE = 0xFF4080FF
    endglobals

    private function Say takes string s returns nothing
        set lines[count] = s
        set count = count + 1
    endfunction

    private function B2S takes boolean b returns string
        if b then
            return "on"
        endif
        return "off"
    endfunction

    private function Named takes string name returns framehandle
        return BlzGetFrameByName(name, 0)
    endfunction

    private function Put takes framehandle f, real x, real y, real w, real h returns framehandle
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, x, y)
        if w > 0 then
            call BlzFrameSetSize(f, w, h)
        endif
        return f
    endfunction

    private function Box takes string name, framehandle parent, string file, real x, real y, real w, real h returns framehandle
        local framehandle f = BlzCreateFrameByType("BACKDROP", name, parent, "", 0)
        call BlzFrameSetTexture(f, file, 0, false)
        return Put(f, x, y, w, h)
    endfunction

    private function Words takes string name, framehandle parent, string s, real x, real y, real w, real h returns framehandle
        local framehandle f = BlzCreateFrameByType("TEXT", name, parent, "", 0)
        call BlzFrameSetText(f, s)
        return Put(f, x, y, w, h)
    endfunction

    private function Button takes string name, string s, real x, real y returns framehandle
        local framehandle f = BlzCreateFrameByType("GLUETEXTBUTTON", name, ui, "ScriptDialogButton", 0)
        call BlzFrameSetText(f, s)
        return Put(f, x, y, 0.1, 0.03)
    endfunction

    // The button clicked: the mouse kept in it; again: let out.
    private function OnCage takes nothing returns boolean
        set caged = not caged
        call BlzFrameCageMouse(Named("LookTipped"), caged)
        return false
    endfunction

    private function Make takes nothing returns nothing
        local trigger t = CreateTrigger()
        local framehandle f
        local framehandle g
        local integer i = 0
        set ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        // All over black.
        call Box("LookBack", ui, "Textures\\Black32.blp", 0.0, 0.58, 0.8, 0.28)
        call Put(BlzCreateSimpleFrame("LookBlack", ui, 0), 0.0, 0.3, 0.8, 0.14)
        call BlzFrameSetLevel(Named("LookBlack"), 0)
        // Nine places of a text in its frame.
        loop
            exitwhen i == 9
            call Box("LookBox" + I2S(i), ui, "ReplaceableTextures\\CommandButtons\\BTNSelectHeroOn.blp", 0.02 + 0.06 * ModuloInteger(i, 3), 0.56 - 0.06 * (i / 3), 0.055, 0.055)
            set f = Words("LookAlign" + I2S(i), ui, I2S(i), 0.02 + 0.06 * ModuloInteger(i, 3), 0.56 - 0.06 * (i / 3), 0.055, 0.055)
            call BlzFrameSetTextAlignment(f, ConvertTextAlignType(i / 3), ConvertTextAlignType(3 + ModuloInteger(i, 3)))
            set i = i + 1
        endloop
        // Colours and fonts.
        call BlzFrameSetTextColor(Words("LookRed", ui, "Red text", 0.22, 0.56, 0.1, 0.02), RED)
        set f = Words("LookBig", ui, "Big green", 0.22, 0.53, 0.2, 0.04)
        call BlzFrameSetFont(f, FONT, 0.025, 0)
        call BlzFrameSetTextColor(f, BlzConvertColor(255, 0, 255, 0))
        call BlzFrameSetTextColor(Button("LookButtonRed", "Red button", 0.22, 0.49), RED)
        set f = Button("LookButtonFont", "Font", 0.22, 0.45)
        call BlzFrameSetFont(f, FONT, 0.02, 0)
        call BlzFrameSetTextAlignment(f, ConvertTextAlignType(1), ConvertTextAlignType(3))
        set f = Put(BlzCreateFrameByType("EDITBOX", "LookEdit", ui, "EscMenuEditBoxTemplate", 0), 0.22, 0.41, 0.15, 0.03)
        call BlzFrameSetText(f, "Edit")
        call BlzFrameSetTextColor(f, BLUE)
        call BlzFrameSetFont(f, FONT, 0.015, 0)
        // Scales: a frame's, its children's; a font's with it.
        set f = Button("LookSmall", "Small", 0.44, 0.56)
        call BlzFrameSetScale(f, 0.6)
        set f = Button("LookLarge", "Large", 0.52, 0.56)
        call BlzFrameSetScale(f, 1.5)
        set f = Words("LookScaledBefore", ui, "Same", 0.44, 0.5, 0.1, 0.03)
        call BlzFrameSetScale(f, 2)
        call BlzFrameSetFont(f, FONT, 0.012, 0)
        set f = Words("LookScaledAfter", ui, "Same", 0.54, 0.5, 0.1, 0.03)
        call BlzFrameSetFont(f, FONT, 0.012, 0)
        call BlzFrameSetScale(f, 2)
        // A child's scale set, then its parent's: the parent's the child's.
        set f = Box("LookParent", ui, WHITE, 0.66, 0.5, 0.02, 0.02)
        set g = Box("LookChild", f, "ReplaceableTextures\\CommandButtons\\BTNPeasant.blp", 0.7, 0.5, 0.02, 0.02)
        call BlzFrameSetScale(g, 3)
        call BlzFrameSetScale(f, 1.5)
        set f = Box("LookParent2", ui, WHITE, 0.66, 0.46, 0.02, 0.02)
        set g = Box("LookChild2", f, "ReplaceableTextures\\CommandButtons\\BTNPeasant.blp", 0.7, 0.46, 0.02, 0.02)
        call BlzFrameSetScale(f, 1.5)
        call BlzFrameSetScale(g, 2)
        // Models: as it is, coloured, half seen, both.
        set i = 0
        loop
            exitwhen i == 4
            set f = Put(BlzCreateFrameByType("SPRITE", "LookModel" + I2S(i), ui, "", 0), 0.05 + 0.06 * i, 0.34, 0.05, 0.05)
            call BlzFrameSetModel(f, "Abilities\\Spells\\Other\\TalkToMe\\TalkToMe.mdl", 0)
            call BlzFrameSetScale(f, 0.0008)
            if i == 1 or i == 3 then
                call BlzFrameSetVertexColor(f, RED)
            endif
            if i > 1 then
                call BlzFrameSetAlpha(f, 100)
            endif
            set i = i + 1
        endloop
        // Their animations: its Death alone (nothing of it left), then
        // its Stand after it.
        set i = 0
        loop
            exitwhen i == 2
            set f = Put(BlzCreateFrameByType("SPRITE", "LookAnimated" + I2S(i), ui, "", 0), 0.29 + 0.05 * i, 0.34, 0.05, 0.05)
            call BlzFrameSetModel(f, "Abilities\\Spells\\Other\\TalkToMe\\TalkToMe.mdl", 0)
            call BlzFrameSetScale(f, 0.0008)
            call BlzFrameSetSpriteAnimate(f, 2, 0)
            call BlzFrameSetSpriteAnimate(f, 1, 0)
            if i == 1 then
                call BlzFrameSetSpriteAnimate(f, 2, 2)
            endif
            set i = i + 1
        endloop
        // A text area: its text, lines after it, one broken in two, more
        // than fit.
        set f = Put(BlzCreateFrameByType("TEXTAREA", "LookArea", ui, "LookAreaTemplate", 0), 0.62, 0.42, 0.16, 0.1)
        call BlzFrameAddText(f, "gone")
        call BlzFrameSetText(f, "Text")
        set i = 1
        loop
            exitwhen i == 8
            call BlzFrameAddText(f, "Line " + I2S(i))
            set i = i + 1
        endloop
        call BlzFrameAddText(f, "|cff00ff00Длинная строка|r, которая не помещается в ширину")
        // Simple frames: a String and a Texture, by themselves and by
        // their frame; a status bar; scaled.
        set f = Put(BlzCreateSimpleFrame("LookSimple", ui, 0), 0.45, 0.28, 0, 0)
        call BlzFrameSetVertexColor(Named("LookSimpleTexture"), 0xFF800080)
        call BlzFrameSetSize(Named("LookSimpleString"), 0.1, 0.03)
        call BlzFrameSetTextColor(Named("LookSimpleString"), GREEN)
        call BlzFrameSetFont(Named("LookSimpleString"), FONT, 0.02, 0)
        call BlzFrameSetTextAlignment(Named("LookSimpleString"), ConvertTextAlignType(2), ConvertTextAlignType(5))
        set f = Put(BlzCreateSimpleFrame("LookSimple", ui, 1), 0.45, 0.24, 0, 0)
        call BlzFrameSetScale(f, 1.5)
        call BlzFrameSetVertexColor(f, 0xFF808000)
        set f = Put(BlzCreateSimpleFrame("LookBar", ui, 0), 0.65, 0.28, 0, 0)
        call BlzFrameSetMinMaxValue(f, 0, 10)
        call BlzFrameSetValue(f, 5)
        call BlzFrameSetVertexColor(f, RED)
        // Levels: the first of two over the second.
        set f = Box("LookLow", ui, "ReplaceableTextures\\CommandButtons\\BTNPeasant.blp", 0.4, 0.34, 0.04, 0.04)
        call BlzFrameSetAlpha(f, 200)
        call Box("LookHigh", ui, WHITE, 0.42, 0.33, 0.04, 0.04)
        call BlzFrameSetLevel(f, 2)
        set f = Put(BlzCreateSimpleFrame("LookButton", ui, 1), 0.65, 0.25, 0, 0)
        set g = Put(BlzCreateSimpleFrame("LookSimple", ui, 2), 0.67, 0.24, 0, 0)
        call BlzFrameSetLevel(f, 5)
        // Tooltips: hidden till the mouse is over.
        set f = Button("LookTipped", "Tipped", 0.05, 0.25)
        set g = Box("LookTooltip", ui, "ReplaceableTextures\\CommandButtons\\BTNPeasant.blp", 0.05, 0.22, 0.04, 0.04)
        call Words("LookTooltipText", g, "Tip", 0.1, 0.22, 0.05, 0.02)
        call BlzFrameSetTooltip(f, g)
        call BlzTriggerRegisterFrameEvent(t, f, ConvertFrameEventType(1))
        call TriggerAddCondition(t, Condition(function OnCage))
        set f = Put(BlzCreateSimpleFrame("LookButton", ui, 0), 0.3, 0.25, 0, 0)
        call BlzFrameSetTooltip(f, Put(BlzCreateSimpleFrame("LookTip", ui, 0), 0.36, 0.25, 0, 0))
        // Refused, said in the log: nothing changed.
        call BlzFrameSetVertexColor(Named("LookLow"), RED)
        call BlzFrameSetFont(Named("LookRed"), "Fonts\\NoSuch.ttf", 0.02, 0)
        call BlzFrameSetScale(Named("LookRed"), 0)
        call BlzFrameSetTextColor(Named("LookLow"), RED)
        call BlzFrameAddText(Named("LookRed"), "more")
        call BlzFrameSetSpriteAnimate(Named("LookLow"), 1, 0)
        call BlzFrameSetSpriteAnimate(Named("LookModel0"), 26, 0)
        set t = null
        set f = null
        set g = null
    endfunction

    private function Dump takes nothing returns nothing
        call Say("alpha [" + I2S(BlzFrameGetAlpha(Named("LookLow"))) + " " + I2S(BlzFrameGetAlpha(Named("LookHigh"))) + "]")
        call Say("area [" + I2S(StringLength(BlzFrameGetText(Named("LookArea")))) + " " + SubString(BlzFrameGetText(Named("LookArea")), 0, 4) + "]")
        call Say("tips [" + B2S(BlzFrameIsVisible(Named("LookTooltip"))) + " " + B2S(BlzFrameIsVisible(Named("LookTip"))) + "]")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i == count
            call Preload(lines[i])
            set i = i + 1
        endloop
        if loaded then
            call PreloadGenEnd("Logs\\wc3run-frame-looks-loaded.txt")
        else
            call PreloadGenEnd("Logs\\wc3run-frame-looks-saved.txt")
        endif
    endfunction

    private function WriteSaved takes nothing returns nothing
        if not loaded then
            call Write()
        endif
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("wc3run-frame-looks.w3z")
    endfunction

    // Loaded: the same again.
    private function OnLoad takes nothing returns boolean
        set loaded = true
        set count = 0
        call TimerStart(CreateTimer(), 0.5, false, function Dump)
        call TimerStart(CreateTimer(), 1.5, false, function Write)
        return false
    endfunction

    private function Init takes nothing returns nothing
        local trigger t = CreateTrigger()
        call BlzLoadTOCFile("UI\\Templates.toc")
        call BlzLoadTOCFile("UI\\Looks.toc")
        call TriggerRegisterGameEvent(t, EVENT_GAME_LOADED)
        call TriggerAddCondition(t, Condition(function OnLoad))
        call TimerStart(CreateTimer(), 0.0, false, function Make)
        call TimerStart(CreateTimer(), 0.5, false, function Dump)
        call TimerStart(CreateTimer(), 1.5, false, function Save)
        call TimerStart(CreateTimer(), 3.0, false, function WriteSaved)
    endfunction

endlibrary
