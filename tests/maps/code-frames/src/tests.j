// Frames made by code alone and the lights on their models
// (tests/maps/fdf-models.sh <game> <out> code-frames).
library CodeFramesTests initializer Init

    globals
        private constant string FOOTMAN = "Units\\Human\\Footman\\Footman.mdl"
        private constant string FACE = "Units\\Human\\Footman\\Footman_portrait.mdl"
        private constant integer WHITE = 0xFFFFFFFF
        private constant integer DIM = 0xFF545454
    endglobals

    private function Model takes string name, framehandle owner, string inherits, string file, real x, real y returns framehandle
        local framehandle f = BlzCreateFrameByType("SPRITE", name, owner, inherits, 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_BOTTOMLEFT, x, y)
        call BlzFrameSetSize(f, 0.06, 0.08)
        call BlzFrameSetModel(f, file, 0)
        return f
    endfunction

    private function MakePanel takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle panel = BlzCreateFrameByType("BACKDROP", "CodePanel", ui, "", 0)
        local framehandle title = BlzCreateFrameByType("TEXT", "CodeTitle", panel, "", 0)
        local framehandle lit = BlzCreateFrameByType("FRAME", "CodeLit", ui, "", 0)
        local framehandle f
        local integer i = 0
        call BlzFrameSetAbsPoint(panel, FRAMEPOINT_TOPLEFT, 0.02, 0.56)
        call BlzFrameSetSize(panel, 0.2, 0.14)
        call BlzFrameSetTexture(panel, "UI\\Widgets\\ToolTips\\Human\\human-tooltip-background.blp", 0, true)
        call BlzFrameSetPoint(title, FRAMEPOINT_TOP, panel, FRAMEPOINT_TOP, 0.0, -0.01)
        call BlzFrameSetFont(title, "Fonts\\FRIZQT__.TTF", 0.013, 0)
        call BlzFrameSetText(title, "|cffffcc00Made by code|r")
        // A row for each, of one definition, in contexts of their own.
        loop
            exitwhen i == 3
            set f = BlzCreateFrame("CodeRow", panel, 0, i)
            call BlzFrameSetPoint(f, FRAMEPOINT_TOPLEFT, panel, FRAMEPOINT_TOPLEFT, 0.02, -0.04 - i * 0.025)
            call BlzFrameSetText(BlzGetFrameByName("CodeRowName", i), "Row " + I2S(i + 1))
            set i = i + 1
        endloop
        // Nothing lights it; the portrait's light; a red one.
        call Model("CodeDark", ui, "CodeView", FACE, 0.26, 0.47)
        set f = Model("CodeFace", ui, "CodeView", FACE, 0.33, 0.47)
        call FrameSetLight(f, -1.0, 0.8, -1.0, WHITE, DIM)
        set f = Model("CodeRed", ui, "CodeView", FACE, 0.40, 0.47)
        call FrameSetLight(f, -1.0, 0.8, -1.0, 0xFFFF0000, 0)
        // A frame's light on all in it, but what has its own.
        call BlzFrameSetAbsPoint(lit, FRAMEPOINT_BOTTOMLEFT, 0.26, 0.37)
        call BlzFrameSetSize(lit, 0.2, 0.08)
        call FrameSetLight(lit, -1.0, 0.8, -1.0, WHITE, DIM)
        call Model("CodeIn", lit, "CodeView", FACE, 0.26, 0.37)
        set f = Model("CodeInOwn", lit, "CodeView", FACE, 0.33, 0.37)
        call FrameSetLight(f, -1.0, 0.8, -1.0, 0xFF00FF00, 0)
        call Model("CodeInNoShading", lit, "CodeNoShading", "UI\\Buttons\\HeroLevel\\HeroLevel.mdl", 0.40, 0.37)
        // Lit no more.
        set f = Model("CodeCleared", ui, "CodeView", FACE, 0.47, 0.47)
        call FrameSetLight(f, -1.0, 0.8, -1.0, WHITE, DIM)
        call FrameClearLight(f)
        // From above, small: no camera, the frame's scale.
        set f = BlzCreateFrameByType("SPRITE", "CodeSmall", lit, "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_BOTTOMLEFT, 0.6, 0.47)
        call BlzFrameSetModel(f, FOOTMAN, -1)
        call BlzFrameSetScale(f, 0.0007)
        set f = null
        set lit = null
        set title = null
        set panel = null
        set ui = null
    endfunction

    // What a frame's scale does to it, its points, its text, its children,
    // made before and after.
    private function MakeScaled takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f = BlzCreateFrameByType("BACKDROP", "CodeScaled", ui, "", 0)
        local framehandle g = BlzCreateFrameByType("TEXT", "CodeScaledText", f, "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.02, 0.40)
        call BlzFrameSetSize(f, 0.08, 0.04)
        call BlzFrameSetTexture(f, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, true)
        call BlzFrameSetFont(g, "Fonts\\FRIZQT__.TTF", 0.01, 0)
        call BlzFrameSetText(g, "Scaled")
        call BlzFrameSetPoint(g, FRAMEPOINT_TOPLEFT, f, FRAMEPOINT_TOPLEFT, 0.01, -0.01)
        call BlzFrameSetScale(f, 1.5)
        // Made under a scaled one.
        set g = BlzCreateFrameByType("FRAME", "CodeScaledLater", f, "", 0)
        call BlzFrameSetSize(g, 0.02, 0.01)
        call BlzFrameSetPoint(g, FRAMEPOINT_BOTTOMLEFT, f, FRAMEPOINT_BOTTOMLEFT, 0.01, 0.01)
        // Its size and its place said once it's scaled.
        set f = BlzCreateFrameByType("BACKDROP", "CodeScaledFirst", ui, "", 0)
        call BlzFrameSetScale(f, 0.5)
        call BlzFrameSetSize(f, 0.08, 0.04)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.16, 0.40)
        call BlzFrameSetTexture(f, "ReplaceableTextures\\CommandButtons\\BTNPeasant.blp", 0, true)
        // Its edge too.
        set f = BlzCreateFrameByType("BACKDROP", "CodeScaledEdge", ui, "EscMenuBackdrop", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.55, 0.40)
        call BlzFrameSetSize(f, 0.3, 0.2)
        call BlzFrameSetScale(f, 0.5)
        set f = null
        set g = null
        set ui = null
    endfunction

    // Controls, simple frames, what's set of them.
    private function MakeControls takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f = BlzCreateFrameByType("GLUETEXTBUTTON", "CodeButton", ui, "EscMenuButtonTemplate", 0)
        local framehandle g
        local integer i = 0
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.02, 0.32)
        call BlzFrameSetSize(f, 0.1, 0.03)
        call BlzFrameSetText(f, "Press")
        set f = BlzCreateFrameByType("GLUETEXTBUTTON", "CodeButtonOff", ui, "EscMenuButtonTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.13, 0.32)
        call BlzFrameSetSize(f, 0.1, 0.03)
        call BlzFrameSetText(f, "Not now")
        call BlzFrameSetEnable(f, false)
        loop
            exitwhen i == 2
            set f = BlzCreateFrame("CodeCell", ui, 0, i)
            call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.02, 0.28 - i * 0.02)
            call BlzFrameSetText(BlzGetFrameByName("CodeCellName", i), "Cell " + I2S(i + 1))
            set i = i + 1
        endloop
        // A bar of an FDF's, one of code's alone.
        set f = BlzCreateSimpleFrame("CodeBar", ui, 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.13, 0.28)
        call BlzFrameSetMinMaxValue(f, 0.0, 200.0)
        call BlzFrameSetValue(f, 50.0)
        call BlzFrameSetText(BlzGetFrameByName("CodeBarText", 0), "50 / 200")
        // Made of nothing it's over all of its parent: that gone first.
        set f = BlzCreateFrameByType("SIMPLESTATUSBAR", "CodeOwnBar", ui, "", 0)
        call BlzFrameClearAllPoints(f)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.13, 0.26)
        call BlzFrameSetSize(f, 0.08, 0.01)
        call BlzFrameSetTexture(f, "ReplaceableTextures\\TeamColor\\TeamColor01.blp", 0, true)
        call BlzFrameSetMinMaxValue(f, 0.0, 100.0)
        call BlzFrameSetValue(f, 75.0)
        set f = BlzCreateFrameByType("SIMPLESTATUSBAR", "CodeOverBar", BlzGetFrameByName("CodeBar", 0), "", 0)
        call BlzFrameSetPoint(f, FRAMEPOINT_TOPLEFT, BlzGetFrameByName("CodeBar", 0), FRAMEPOINT_TOPLEFT, 0.06, 0.0)
        call BlzFrameSetSize(f, 0.01, 0.01)
        call BlzFrameSetTexture(f, "ReplaceableTextures\\TeamColor\\TeamColor02.blp", 0, true)
        // A text of a width, its lines broken; its colour; half seen.
        set f = BlzCreateFrameByType("TEXT", "CodeWrapped", ui, "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.02, 0.23)
        call BlzFrameSetSize(f, 0.08, 0.0)
        call BlzFrameSetText(f, "A text longer than its frame is wide: three lines")
        call BlzFrameSetTextColor(f, 0xFF80FF80)
        set f = BlzCreateFrameByType("TEXT", "CodeAligned", ui, "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.13, 0.24)
        call BlzFrameSetSize(f, 0.08, 0.04)
        call BlzFrameSetText(f, "Right, at the bottom")
        call BlzFrameSetTextAlignment(f, TEXT_JUSTIFY_BOTTOM, TEXT_JUSTIFY_RIGHT)
        set f = BlzCreateFrameByType("BACKDROP", "CodeHalf", ui, "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.22, 0.28)
        call BlzFrameSetSize(f, 0.03, 0.03)
        call BlzFrameSetTexture(f, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, true)
        call BlzFrameSetAlpha(f, 128)
        set f = BlzCreateFrameByType("BACKDROP", "CodeTinted", ui, "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.22, 0.24)
        call BlzFrameSetSize(f, 0.03, 0.03)
        call BlzFrameSetTexture(f, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, true)
        // Shown only with the mouse over the one before.
        set g = BlzCreateFrameByType("TEXT", "CodeTip", f, "", 0)
        call BlzFrameSetPoint(g, FRAMEPOINT_LEFT, f, FRAMEPOINT_RIGHT, 0.005, 0.0)
        call BlzFrameSetText(g, "a tip")
        call BlzFrameSetTooltip(f, g)
        // Under the panel, where its points say; gone.
        set g = BlzCreateFrameByType("BACKDROP", "CodeMoved", ui, "", 0)
        call BlzFrameSetTexture(g, "ReplaceableTextures\\CommandButtons\\BTNPeasant.blp", 0, true)
        call BlzFrameSetParent(g, BlzGetFrameByName("CodePanel", 0))
        call BlzFrameSetSize(g, 0.02, 0.02)
        call BlzFrameSetPoint(g, FRAMEPOINT_TOPRIGHT, BlzGetFrameByName("CodePanel", 0), FRAMEPOINT_TOPRIGHT, -0.01, -0.01)
        set g = BlzCreateFrameByType("BACKDROP", "CodeGone", ui, "", 0)
        call BlzFrameSetAllPoints(g, ui)
        call BlzDestroyFrame(g)
        set f = null
        set g = null
        set ui = null
    endfunction

    // What's over what (levels), a slider's thumb, a text area's lines.
    private function Square takes string name, string file, real x, real y returns framehandle
        local framehandle f = BlzCreateFrameByType("BACKDROP", name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, x, y)
        call BlzFrameSetSize(f, 0.03, 0.03)
        call BlzFrameSetTexture(f, "ReplaceableTextures\\CommandButtons\\" + file, 0, true)
        return f
    endfunction

    private function MakeMore takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f = BlzCreateFrameByType("SLIDER", "CodeSlider", ui, "EscMenuSliderTemplate", 0)
        local framehandle g
        local integer i = 0
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.28, 0.34)
        call BlzFrameSetMinMaxValue(f, 0.0, 10.0)
        call BlzFrameSetValue(f, 7.0)
        // Nothing said of its values.
        set f = BlzCreateFrameByType("SLIDER", "CodeSliderRest", ui, "EscMenuSliderTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.28, 0.32)
        // By steps.
        set f = BlzCreateFrameByType("SLIDER", "CodeSliderSteps", ui, "EscMenuSliderTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.28, 0.304)
        call BlzFrameSetMinMaxValue(f, 0.0, 10.0)
        call BlzFrameSetStepSize(f, 4.0)
        call BlzFrameSetValue(f, 4.0)
        // By FDF's.
        call BlzFrameSetAbsPoint(BlzCreateFrame("CodeStepThree", ui, 0, 0), FRAMEPOINT_TOPLEFT, 0.28, 0.365)
        call BlzFrameSetAbsPoint(BlzCreateFrame("CodeStepMinus", ui, 0, 0), FRAMEPOINT_TOPLEFT, 0.28, 0.19)
        call BlzFrameSetAbsPoint(BlzCreateFrame("CodeStepNone", ui, 0, 0), FRAMEPOINT_TOPLEFT, 0.46, 0.19)
        call BlzFrameSetAbsPoint(BlzCreateFrame("CodeStepUpright", ui, 0, 0), FRAMEPOINT_TOPLEFT, 0.605, 0.29)
        // Upright.
        set f = BlzCreateFrameByType("SCROLLBAR", "CodeScroll", ui, "EscMenuScrollBarTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.44, 0.34)
        call BlzFrameSetSize(f, 0.012, 0.08)
        call BlzFrameSetMinMaxValue(f, 0.0, 10.0)
        call BlzFrameSetValue(f, 3.0)
        // The first made over the next: a higher level.
        set f = Square("CodeOver", "BTNFootman.blp", 0.28, 0.29)
        call Square("CodeUnder", "BTNPeasant.blp", 0.295, 0.28)
        call BlzFrameSetLevel(f, 2)
        // One level for both: the last set.
        set f = Square("CodeLevelFirst", "BTNFootman.blp", 0.34, 0.29)
        set g = Square("CodeLevelLast", "BTNPeasant.blp", 0.355, 0.28)
        call BlzFrameSetLevel(g, 3)
        call BlzFrameSetLevel(f, 3)
        // Under those with none.
        call Square("CodeNone", "BTNFootman.blp", 0.40, 0.29)
        set f = Square("CodeLow", "BTNPeasant.blp", 0.415, 0.28)
        call BlzFrameSetLevel(f, -1)
        // All its lines shown; more than it holds; one too long.
        set f = BlzCreateFrameByType("TEXTAREA", "CodeArea", ui, "EscMenuTextAreaTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.46, 0.35)
        call BlzFrameSetSize(f, 0.14, 0.08)
        call BlzFrameAddText(f, "First")
        call BlzFrameAddText(f, "|cff00ff00The second|r, longer than the area is wide")
        set f = BlzCreateFrameByType("TEXTAREA", "CodeAreaFull", ui, "EscMenuTextAreaTemplate", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.62, 0.29)
        call BlzFrameSetSize(f, 0.14, 0.08)
        loop
            exitwhen i == 9
            set i = i + 1
            call BlzFrameAddText(f, "Line " + I2S(i))
        endloop
        set f = null
        set g = null
        set ui = null
    endfunction

    // By structs: a child's made by its parent's, a module's method, an
    // operator, a static array, a field's default.
    private module Squared
        static integer count = 0
        method square takes real size returns nothing
            set count = count + 1
            call BlzFrameSetSize(.frame, size, size)
        endmethod
    endmodule

    private struct Icon
        framehandle frame
        real across = 0.62
        implement Squared

        static method create takes string name, string file, real y returns thistype
            local thistype this = thistype.allocate()
            set .frame = BlzCreateFrameByType("BACKDROP", name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
            call BlzFrameSetAbsPoint(.frame, FRAMEPOINT_TOPLEFT, .across, y)
            call .square(0.03)
            set .texture = file
            return this
        endmethod

        method operator texture= takes string file returns nothing
            call BlzFrameSetTexture(.frame, "ReplaceableTextures\\CommandButtons\\" + file, 0, true)
        endmethod

        stub method title takes string text returns nothing
        endmethod
    endstruct

    private struct Titled extends Icon
        private framehandle text

        static method create takes string name, string file returns thistype
            local thistype this = thistype.allocate(name, file, 0.36)
            set .text = BlzCreateFrameByType("TEXT", name + "Text", .frame, "", 0)
            return this
        endmethod

        method title takes string text returns nothing
            call BlzFrameSetPoint(.text, FRAMEPOINT_LEFT, .frame, FRAMEPOINT_RIGHT, 0.005, 0.0)
            call BlzFrameSetText(.text, text + " " + I2S(Icon.count))
        endmethod
    endstruct

    private struct Icons extends array
        private static Icon array all[2]

        static method make takes nothing returns nothing
            local Icon icon = Icon.create("CodeIcon", "BTNFootman.blp", 0.40)
            local integer i = 0
            set all[0] = icon
            set all[1] = Titled.create("CodeTitled", "BTNPeasant.blp")
            loop
                exitwhen i == 2
                call all[i].title("Titled")
                set i = i + 1
            endloop
            call BlzFrameSetPoint(all[0].frame, FRAMEPOINT_TOPLEFT, all[1].frame, FRAMEPOINT_TOPLEFT, 0.08, 0.0)
        endmethod
    endstruct

    // Simple frames over each other: by their levels, all the game's UI's
    // together, whosever children they are.
    private function Tile takes string name, framehandle owner, string file, real x, real y returns framehandle
        local framehandle f = BlzCreateFrameByType("SIMPLESTATUSBAR", name, owner, "", 0)
        call BlzFrameClearAllPoints(f)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, x, y)
        call BlzFrameSetSize(f, 0.025, 0.025)
        call BlzFrameSetTexture(f, "ReplaceableTextures\\CommandButtons\\" + file, 0, true)
        call BlzFrameSetValue(f, 100.0)
        return f
    endfunction

    private function MakeLevels takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f
        local framehandle g
        // One level, either texture first.
        call Tile("CodeSimpleFirst", ui, "BTNFootman.blp", 0.28, 0.24)
        call Tile("CodeSimpleSecond", ui, "BTNPeasant.blp", 0.292, 0.228)
        call Tile("CodeSimpleThird", ui, "BTNPeasant.blp", 0.325, 0.24)
        call Tile("CodeSimpleFourth", ui, "BTNFootman.blp", 0.337, 0.228)
        // The first over.
        set f = Tile("CodeSimpleOver", ui, "BTNFootman.blp", 0.37, 0.24)
        set g = Tile("CodeSimpleUnder", ui, "BTNPeasant.blp", 0.382, 0.228)
        call BlzFrameSetLevel(g, 1)
        call BlzFrameSetLevel(f, 3)
        // A child over what's beside its parent, made after.
        set f = Tile("CodeSimpleParent", ui, "BTNFootman.blp", 0.415, 0.24)
        call Tile("CodeSimpleChild", f, "BTNPeasant.blp", 0.427, 0.234)
        call Tile("CodeSimpleBeside", ui, "BTNKnight.blp", 0.433, 0.222)
        // Moved with its parent's, as one made later is over it.
        set f = Tile("CodeSimpleMoved", ui, "BTNFootman.blp", 0.47, 0.24)
        call Tile("CodeSimpleWith", f, "BTNPeasant.blp", 0.482, 0.234)
        call BlzFrameSetLevel(f, 4)
        call Tile("CodeSimpleLater", f, "BTNPeasant.blp", 0.464, 0.222)
        set g = Tile("CodeSimpleTwo", ui, "BTNKnight.blp", 0.477, 0.222)
        call BlzFrameSetLevel(g, 2)
        // Under a frame that isn't simple, however high.
        set f = BlzCreateFrameByType("BACKDROP", "CodeNotSimple", ui, "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.52, 0.24)
        call BlzFrameSetSize(f, 0.025, 0.025)
        call BlzFrameSetTexture(f, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, true)
        set f = Tile("CodeSimpleHighest", ui, "BTNPeasant.blp", 0.532, 0.228)
        call BlzFrameSetLevel(f, 12)
        // No less than 0.
        set f = Tile("CodeSimpleLeast", ui, "BTNFootman.blp", 0.565, 0.24)
        call BlzFrameSetLevel(f, -5)
        set g = Tile("CodeSimpleMore", ui, "BTNPeasant.blp", 0.577, 0.228)
        call BlzFrameSetLevel(g, 1)
        // Texts over the textures of their level, under those of the next.
        call BlzFrameSetLevel(Tile("CodeSimpleAtText", ui, "BTNKnight.blp", 0.14, 0.283), 3)
        call BlzFrameSetLevel(Tile("CodeSimpleOnText", ui, "BTNKnight.blp", 0.17, 0.283), 4)
        set f = null
        set g = null
        set ui = null
    endfunction

    // Text areas scrolled: their values are how many lines are under those
    // seen; lines added later leave one scrolled where it was.
    private function Area takes string name, integer context, real x, real y, integer lines returns nothing
        local framehandle f = BlzCreateFrameByType("TEXTAREA", name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "EscMenuTextAreaTemplate", context)
        local integer i = 0
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, x, y)
        call BlzFrameSetSize(f, 0.08, 0.07)
        loop
            exitwhen i == lines
            set i = i + 1
            call BlzFrameAddText(f, "Line " + I2S(i))
        endloop
        set f = null
    endfunction

    // Made by what others say of themselves.
    private function MakeByOthers takes nothing returns nothing
        local framehandle f = Square("CodeAsked", "BTNFootman.blp", 0.545, 0.55)
        local framehandle g = BlzCreateFrameByType("BACKDROP", "CodeHalfAsked", BlzFrameGetParent(f), "", 0)
        call BlzFrameSetPoint(g, FRAMEPOINT_LEFT, f, FRAMEPOINT_RIGHT, 0.005, 0.0)
        call BlzFrameSetSize(g, BlzFrameGetWidth(f) / 2.0, BlzFrameGetHeight(f) / 2.0)
        if BlzFrameIsVisible(f) and BlzFrameGetEnable(BlzGetFrameByName("CodeSlider", 0)) then
            call BlzFrameSetTexture(g, "ReplaceableTextures\\CommandButtons\\BTNPeasant.blp", 0, true)
        endif
        // As clear as its parent was made after it: 102 of 255.
        set g = BlzCreateFrameByType("BACKDROP", "CodeClearAsked", f, "", 0)
        call BlzFrameSetAlpha(f, 102)
        call BlzFrameSetPoint(g, FRAMEPOINT_TOPLEFT, f, FRAMEPOINT_BOTTOMLEFT, 0.0, -0.005)
        call BlzFrameSetSize(g, 0.05 * BlzFrameGetAlpha(g) / 255.0, 0.005 * BlzFrameGetValue(BlzGetFrameByName("CodeSlider", 0)))
        call BlzFrameSetTexture(g, "ReplaceableTextures\\CommandButtons\\BTNKnight.blp", 0, true)
        set g = BlzCreateFrameByType("TEXT", "CodeTextAsked", BlzFrameGetParent(f), "", 0)
        call BlzFrameSetPoint(g, FRAMEPOINT_TOPLEFT, f, FRAMEPOINT_BOTTOMLEFT, 0.0, -0.045)
        call BlzFrameSetText(g, BlzFrameGetName(f))
        call BlzFrameSetText(g, BlzFrameGetText(g) + "!")
        set f = null
        set g = null
    endfunction

    // What's asked of what FDF files say, told by a hidden text each.
    private function Told takes string name, string text returns nothing
        local framehandle f = BlzCreateFrameByType("TEXT", name, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.0, 0.6)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_BOTTOMRIGHT, 0.8, 0.0)
        call BlzFrameSetText(f, text)
        call BlzFrameSetVisible(f, false)
        set f = null
    endfunction

    private function B2S takes boolean b returns string
        if b then
            return "true"
        endif
        return "false"
    endfunction

    private function Sides takes framehandle f returns string
        return R2S(BlzFrameGetWidth(f) * 10.0) + " " + R2S(BlzFrameGetHeight(f) * 10.0)
    endfunction

    private function AskDefinitions takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f = BlzCreateFrame("CodeRow", ui, 0, 9)
        local framehandle g = BlzGetFrameByName("CodeRowName", 9)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.0, 0.6)
        call Told("CodeToldSides", Sides(f) + ", " + Sides(g))
        call Told("CodeToldText", BlzFrameGetText(g) + "." + BlzFrameGetText(f) + ".")
        call Told("CodeToldParent", BlzFrameGetName(BlzFrameGetParent(g)))
        call BlzFrameSetAlpha(f, 51)
        call Told("CodeToldShown", B2S(BlzFrameIsVisible(g)) + " " + B2S(BlzFrameGetEnable(g)) + " " + I2S(BlzFrameGetAlpha(g)))
        call BlzFrameSetText(g, "else")
        call BlzFrameSetSize(g, 0.05, 0.01)
        call Told("CodeToldSet", BlzFrameGetText(g) + " " + Sides(g))
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldHidden", B2S(BlzFrameIsVisible(f)) + " " + B2S(BlzFrameIsVisible(g)))
        // Values: an FDF's, kept between its least and most; by type alone.
        set f = BlzCreateFrame("CodeStepThree", ui, 0, 9)
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldValue", R2S(BlzFrameGetValue(f)) + " " + Sides(f))
        call BlzFrameSetValue(f, 20.0)
        call Told("CodeToldMost", R2S(BlzFrameGetValue(f)))
        call BlzFrameSetMinMaxValue(f, 0.0, 4.0)
        call Told("CodeToldRange", R2S(BlzFrameGetValue(f)))
        set f = BlzCreateFrameByType("SLIDER", "CodeToldSlider", ui, "EscMenuSliderTemplate", 9)
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldPlain", R2S(BlzFrameGetValue(f)) + " " + Sides(f))
        set f = BlzCreateSimpleFrame("CodeBar", ui, 9)
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldBar", R2S(BlzFrameGetValue(f)) + " " + Sides(f))
        // (A simple frame in a hidden one is hidden, a String isn't.)
        set g = BlzGetFrameByName("CodeBarOver", 9)
        call Told("CodeToldUnder", B2S(BlzFrameIsVisible(g)))
        call BlzFrameSetVisible(f, true)
        call Told("CodeToldOver", B2S(BlzFrameIsVisible(g)))
        call BlzFrameSetVisible(g, false)
        call BlzFrameSetVisible(f, false)
        call BlzFrameSetVisible(f, true)
        call Told("CodeToldOwn", B2S(BlzFrameIsVisible(g)))
        call BlzFrameSetVisible(f, false)
        set g = BlzGetFrameByName("CodeBarText", 9)
        call Told("CodeToldString", BlzFrameGetText(g) + " " + BlzFrameGetName(BlzFrameGetParent(g)) + " " + B2S(BlzFrameIsVisible(g)) + " " + BlzFrameGetName(BlzFrameGetParent(BlzGetFrameByName("CodeBarOver", 9))))
        set f = BlzCreateFrameByType("GLUETEXTBUTTON", "CodeToldButton", ui, "EscMenuButtonTemplate", 9)
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldButtonText", BlzFrameGetText(f) + "." + Sides(f))
        call BlzFrameSetText(f, "pressed")
        call Told("CodeToldPressed", BlzFrameGetText(f))
        set f = null
        set g = null
        set ui = null
    endfunction

    // A frame's children: their names, the nameless by how many are in
    // them and their sides.
    private function Children takes framehandle f returns string
        local string s = I2S(BlzFrameGetChildrenCount(f)) + ":"
        local framehandle g
        local integer i = 0
        loop
            exitwhen i == BlzFrameGetChildrenCount(f)
            set g = BlzFrameGetChild(f, i)
            if BlzFrameGetName(g) == "" then
                set s = s + " (" + I2S(BlzFrameGetChildrenCount(g)) + " " + Sides(g) + " " + B2S(BlzFrameIsVisible(g)) + " " + BlzFrameGetName(BlzFrameGetParent(g)) + ")"
            else
                set s = s + " " + BlzFrameGetName(g)
            endif
            set i = i + 1
        endloop
        set g = null
        return s
    endfunction

    private function Child takes string kind, string name, framehandle parent returns framehandle
        local framehandle f = BlzCreateFrameByType(kind, name, parent, "", 9)
        call BlzFrameSetSize(f, 0.01, 0.01)
        return f
    endfunction

    private function Plain takes string kind returns nothing
        local framehandle f = Child(kind, "CodeOf" + kind, BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0))
        call Told("CodeToldOf" + kind, Children(f))
        call BlzFrameSetVisible(f, false)
        set f = null
    endfunction

    private function AskChildren takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f = Child("FRAME", "CodeKids", ui)
        local framehandle g
        local framehandle h
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldNoKids", Children(f))
        set g = Child("FRAME", "CodeKidA", f)
        set h = Child("BACKDROP", "CodeKidB", f)
        call Child("TEXT", "CodeKidC", f)
        call Child("FRAME", "CodeKidD", f)
        call Child("FRAME", "CodeKidInA", g)
        call Told("CodeToldKids", Children(f))
        call BlzFrameSetLevel(g, 0)
        call Told("CodeToldKidsStill", Children(f))
        call BlzFrameSetLevel(g, 2)
        call Told("CodeToldKidsLevel", Children(f))
        call BlzFrameSetLevel(h, 1)
        call Told("CodeToldKidsLevels", Children(f))
        call Child("FRAME", "CodeKidE", f)
        call Told("CodeToldKidsMore", Children(f))
        call BlzFrameSetLevel(g, 0)
        call Told("CodeToldKidsBack", Children(f))
        call BlzFrameSetLevel(h, -1)
        call Told("CodeToldKidsUnder", Children(f))
        call BlzFrameSetParent(BlzGetFrameByName("CodeKidInA", 9), f)
        call Told("CodeToldKidsIn", Children(f) + " / " + Children(g))
        call BlzFrameSetParent(g, f)
        call Told("CodeToldKidsSame", Children(f))
        call BlzDestroyFrame(h)
        call Told("CodeToldKidsLess", Children(f))
        call Told("CodeToldKidsNone", B2S(BlzFrameGetChild(f, 99) == null) + " " + B2S(BlzFrameGetChild(f, -1) == null) + " " + I2S(BlzFrameGetChildrenCount(null)))
        // Simple ones: the frames, not the Strings and Textures.
        set f = Child("SIMPLEFRAME", "CodePlain", ui)
        set g = Child("SIMPLEFRAME", "CodePlainA", f)
        call Child("SIMPLESTATUSBAR", "CodePlainB", f)
        call Child("SIMPLEFRAME", "CodePlainC", f)
        call Told("CodeToldPlains", Children(f))
        call BlzFrameSetLevel(g, 5)
        call Told("CodeToldPlainsLevel", Children(f))
        call BlzFrameSetParent(g, f)
        call Told("CodeToldPlainsSame", Children(f))
        call BlzFrameSetParent(BlzGetFrameByName("CodePlainC", 9), g)
        call Told("CodeToldPlainsIn", Children(f) + " / " + Children(g))
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldBars", Children(BlzGetFrameByName("CodeBar", 9)) + " / " + Children(BlzGetFrameByName("CodeBarOver", 9)) + " / " + Children(BlzGetFrameByName("CodeBarText", 9)))
        // Definitions' parts.
        call Told("CodeToldRowKids", Children(BlzGetFrameByName("CodeRow", 9)))
        call Told("CodeToldSliderKids", Children(BlzGetFrameByName("CodeToldSlider", 9)))
        call Told("CodeToldButtonKids", Children(BlzGetFrameByName("CodeToldButton", 9)))
        call Told("CodeToldScrollKids", Children(BlzGetFrameByName("CodeStepUpright", 0)))
        call Told("CodeToldAreaKids", Children(BlzGetFrameByName("CodeAreaFull", 0)))
        set f = BlzCreateFrameByType("POPUPMENU", "CodePopup", ui, "EscMenuPopupMenuTemplate", 9)
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldPopupKids", Children(f))
        set f = BlzCreateFrameByType("EDITBOX", "CodeEdit", ui, "EscMenuEditBoxTemplate", 9)
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldEditKids", Children(f))
        set f = BlzCreateFrameByType("GLUECHECKBOX", "CodeCheck", ui, "EscMenuCheckBoxTemplate", 9)
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldCheckKids", Children(f))
        // A definition's own children with its parts; a level it has already;
        // of either family in the other; plain ones, by type alone.
        set f = BlzCreateFrame("CodeParts", ui, 0, 9)
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldParts", Children(f))
        call BlzFrameSetLevel(BlzFrameGetChild(f, 1), 0)
        call Told("CodeToldPartsLevel", Children(f))
        set f = Child("SIMPLEFRAME", "CodeMixed", ui)
        call Child("FRAME", "CodeMixedIn", f)
        call Child("SIMPLEFRAME", "CodeMixedPlain", f)
        call Told("CodeToldMixed", Children(f))
        call BlzFrameSetVisible(f, false)
        set f = Child("FRAME", "CodeMixedOver", ui)
        call Child("SIMPLEFRAME", "CodeMixedUnder", f)
        call Child("FRAME", "CodeMixedBeside", f)
        call Told("CodeToldMixedOver", Children(f))
        call BlzFrameSetVisible(f, false)
        call Plain("BUTTON")
        call Plain("TEXTBUTTON")
        call Plain("GLUEBUTTON")
        call Plain("GLUETEXTBUTTON")
        call Plain("CHECKBOX")
        call Plain("GLUECHECKBOX")
        call Plain("SLIDER")
        call Plain("SCROLLBAR")
        call Plain("TEXTAREA")
        call Plain("EDITBOX")
        call Plain("DIALOG")
        call Plain("SPRITE")
        call Plain("POPUPMENU")
        call Plain("LISTBOX")
        call Plain("HIGHLIGHT")
        call Plain("SIMPLEBUTTON")
        // The last made of a name, in a context.
        set f = Child("FRAME", "CodeTwice", ui)
        call Child("FRAME", "CodeTwiceIn", f)
        set g = Child("FRAME", "CodeTwice", ui)
        call Told("CodeToldTwice", Children(BlzGetFrameByName("CodeTwice", 9)) + " / " + Children(f))
        call Told("CodeToldControl", B2S(BlzCreateFrameByType("CONTROL", "CodeControl", ui, "", 9) == null))
        set f = null
        set g = null
        set h = null
        set ui = null
    endfunction

    // Frames of one name and context are each their own; the name finds the
    // last made.
    private function AskTwice takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle f = BlzCreateFrameByType("TEXT", "", ui, "", 0)
        local framehandle g = BlzCreateFrameByType("TEXT", "", ui, "", 0)
        local framehandle h
        local framehandle i
        call BlzFrameSetText(f, "one")
        call BlzFrameSetText(g, "two")
        call BlzFrameSetVisible(f, false)
        call Told("CodeToldNameless", BlzFrameGetText(f) + " " + BlzFrameGetText(g) + " " + B2S(f == g) + " " + B2S(BlzFrameIsVisible(g)) + " " + B2S(BlzGetFrameByName("", 0) == null))
        call BlzFrameSetVisible(g, false)
        set f = BlzCreateFrame("CodeRow", ui, 0, 11)
        set h = BlzGetFrameByName("CodeRowName", 11)
        call BlzFrameSetText(h, "first")
        call Told("CodeToldSame", B2S(f == BlzGetFrameByName("CodeRow", 11)) + " " + B2S(h == BlzFrameGetChild(f, 0)) + " " + B2S(BlzFrameGetParent(h) == f))
        set g = BlzCreateFrame("CodeRow", ui, 0, 11)
        set i = BlzGetFrameByName("CodeRowName", 11)
        call BlzFrameSetSize(f, 0.02, 0.01)
        call Told("CodeToldTwo", Sides(f) + " " + Sides(g) + " " + B2S(BlzGetFrameByName("CodeRow", 11) == g) + " " + B2S(BlzGetFrameByName("CodeRow", 11) == f))
        call Told("CodeToldTwoIn", BlzFrameGetText(h) + " " + BlzFrameGetText(i) + " " + B2S(BlzFrameGetParent(h) == f) + " " + B2S(BlzFrameGetParent(i) == g) + " " + B2S(BlzFrameGetChild(f, 0) == h))
        call BlzFrameSetVisible(f, false)
        call BlzDestroyFrame(g)
        call Told("CodeToldLeft", Sides(f) + " " + BlzFrameGetText(h) + " " + B2S(BlzGetFrameByName("CodeRow", 11) == f) + " " + B2S(BlzGetFrameByName("CodeRowName", 11) == h))
        set g = BlzCreateFrame("CodeRow", ui, 0, 11)
        call BlzFrameSetVisible(g, false)
        call BlzDestroyFrame(f)
        call Told("CodeToldLast", Sides(g) + " " + B2S(BlzGetFrameByName("CodeRow", 11) == g) + " " + BlzFrameGetText(BlzGetFrameByName("CodeRowName", 11)))
        // Strings the same.
        set f = BlzCreateSimpleFrame("CodeBar", ui, 11)
        set h = BlzGetFrameByName("CodeBarText", 11)
        call BlzFrameSetText(h, "first")
        set g = BlzCreateSimpleFrame("CodeBar", ui, 11)
        set i = BlzGetFrameByName("CodeBarText", 11)
        call Told("CodeToldStrings", BlzFrameGetText(h) + " " + BlzFrameGetText(i) + " " + B2S(h == i) + " " + BlzFrameGetName(f) + " " + BlzFrameGetName(g) + " " + B2S(BlzGetFrameByName("CodeBar", 11) == g))
        call BlzDestroyFrame(g)
        call Told("CodeToldStringsLeft", BlzFrameGetText(h) + " " + B2S(BlzGetFrameByName("CodeBarText", 11) == h) + " " + B2S(BlzGetFrameByName("CodeBar", 11) == f) + " " + BlzFrameGetName(f))
        call BlzFrameSetVisible(f, false)
        set f = null
        set g = null
        set h = null
        set i = null
        set ui = null
    endfunction

    // The game's own frames.
    private function AskOwn takes nothing returns nothing
        local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
        local framehandle console = BlzGetFrameByName("ConsoleUI", 0)
        local framehandle f = BlzGetOriginFrame(ORIGIN_FRAME_SYSTEM_BUTTON, 1)
        local framehandle g
        local framehandle h
        call Told("CodeToldOwnSame", B2S(f == BlzGetFrameByName("UpperButtonBarMenuButton", 0)) + " " + B2S(BlzFrameGetChild(console, 5) == BlzFrameGetParent(f)) + " " + B2S(BlzFrameGetParent(BlzFrameGetParent(f)) == console) + " " + B2S(BlzFrameGetParent(console) == null) + " " + B2S(BlzFrameGetParent(ui) == null))
        call Told("CodeToldOwnNames", BlzFrameGetName(f) + " " + BlzFrameGetName(BlzFrameGetParent(f)) + " " + BlzFrameGetName(console) + "." + BlzFrameGetName(ui) + ".")
        call Told("CodeToldOwnSides", Sides(f) + " " + Sides(console) + " " + Sides(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 3)) + " " + Sides(BlzFrameGetChild(console, 1)))
        call Told("CodeToldOwnBar", Children(BlzGetFrameByName("ResourceBarFrame", 0)))
        call Told("CodeToldOwnButtons", Children(BlzGetOriginFrame(ORIGIN_FRAME_UPPERBUTTON_BAR, 0)))
        call Told("CodeToldOwnMap", Children(BlzFrameGetChild(console, 0)) + " " + B2S(BlzFrameGetChild(BlzFrameGetChild(console, 0), 2) == BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP_BUTTON, 2)))
        call Told("CodeToldOwnPanel", Children(BlzGetFrameByName("CinematicPanel", 0)) + " " + Sides(BlzGetFrameByName("CinematicBottomBorder", 0)) + " " + B2S(BlzFrameIsVisible(BlzGetFrameByName("CinematicPanel", 0))) + " " + I2S(BlzFrameGetAlpha(BlzGetFrameByName("CinematicPanel", 0))))
        call Told("CodeToldOwnStates", B2S(BlzFrameIsVisible(f)) + " " + B2S(BlzFrameGetEnable(f)) + " " + I2S(BlzFrameGetAlpha(f)) + " " + R2S(BlzFrameGetValue(f)) + " " + BlzFrameGetText(f) + "." + B2S(BlzFrameIsVisible(BlzGetOriginFrame(ORIGIN_FRAME_PORTRAIT, 0))))
        call Told("CodeToldOwnString", BlzFrameGetName(BlzGetFrameByName("ResourceBarGoldText", 0)) + " " + B2S(BlzFrameGetParent(BlzGetFrameByName("ResourceBarGoldText", 0)) == null) + " " + I2S(BlzFrameGetChildrenCount(BlzGetFrameByName("ResourceBarGoldText", 0))))
        // Changed by the code, put back; frames of the code's put in them.
        set g = BlzGetOriginFrame(ORIGIN_FRAME_UPPERBUTTON_BAR, 0)
        call BlzFrameSetVisible(g, false)
        call Told("CodeToldOwnHidden", B2S(BlzFrameIsVisible(f)) + " " + B2S(BlzFrameIsVisible(g)))
        call BlzFrameSetVisible(g, true)
        call BlzFrameSetAlpha(g, 100)
        call Told("CodeToldOwnShown", B2S(BlzFrameIsVisible(f)) + " " + I2S(BlzFrameGetAlpha(f)))
        call BlzFrameSetAlpha(g, 255)
        set h = Child("SIMPLEFRAME", "CodeOwnIn", g)
        call Told("CodeToldOwnIn", Children(g) + " " + BlzFrameGetName(BlzFrameGetParent(h)))
        call BlzFrameSetParent(h, ui)
        call Told("CodeToldOwnOut", Children(g) + " " + BlzFrameGetName(BlzFrameGetParent(h)))
        call BlzDestroyFrame(h)
        set h = Child("FRAME", "CodeOwnOver", ui)
        call Told("CodeToldOwnPlace", B2S(BlzFrameGetChild(ui, 5) == BlzGetFrameByName("CinematicPanel", 0)) + " " + B2S(BlzFrameGetChild(ui, 4) == BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0)) + " " + B2S(BlzFrameGetParent(h) == ui))
        call BlzFrameSetParent(h, BlzGetFrameByName("CinematicPanel", 0))
        call Told("CodeToldOwnPanelIn", Children(BlzGetFrameByName("CinematicPanel", 0)))
        call BlzDestroyFrame(h)
        set ui = null
        set console = null
        set f = null
        set g = null
        set h = null
    endfunction

    private function MakeAreas takes nothing returns nothing
        call Area("CodeAreaEarly", 0, 0.62, 0.55, 8)
        call BlzFrameSetValue(BlzGetFrameByName("CodeAreaEarly", 0), 1.0)
        call Area("CodeAreaLate", 0, 0.71, 0.55, 8)
        call Area("CodeAreaAdded", 0, 0.62, 0.475, 8)
        call BlzFrameSetValue(BlzGetFrameByName("CodeAreaAdded", 0), 2.0)
        call Area("CodeAreaFirst", 0, 0.71, 0.475, 8)
        call BlzFrameSetValue(BlzGetFrameByName("CodeAreaFirst", 0), 100.0)
    endfunction

    // By its bar: the child that has a value.
    private function ScrollLate takes nothing returns nothing
        local framehandle area = BlzGetFrameByName("CodeAreaLate", 0)
        local integer i = 0
        loop
            exitwhen i == BlzFrameGetChildrenCount(area)
            call BlzFrameSetValue(BlzFrameGetChild(area, i), 2.0)
            set i = i + 1
        endloop
        set area = null
    endfunction

    private function AddLine takes nothing returns nothing
        call BlzFrameAddText(BlzGetFrameByName("CodeAreaAdded", 0), "Line 9")
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("wc3run-code-frames.w3z")
    endfunction

    // The game's own portrait: blue, then the game's light again.
    private function Blue takes nothing returns nothing
        call FrameSetLight(BlzGetOriginFrame(ORIGIN_FRAME_PORTRAIT, 0), -1.0, 0.8, -1.0, 0xFF0000FF, 0xFF202020)
    endfunction

    private function NotBlue takes nothing returns nothing
        call FrameClearLight(BlzGetOriginFrame(ORIGIN_FRAME_PORTRAIT, 0))
    endfunction

    private function Init takes nothing returns nothing
        local unit u = CreateUnit(Player(0), 'hfoo', 0.0, 0.0, 270.0)
        call FogEnable(false)
        call FogMaskEnable(false)
        call SelectUnit(u, true)
        call BlzLoadTOCFile("UI\\Code.toc")
        call MakePanel()
        call MakeScaled()
        call MakeControls()
        call MakeMore()
        call Icons.make()
        call MakeLevels()
        call MakeAreas()
        call MakeByOthers()
        call AskDefinitions()
        call AskChildren()
        call AskTwice()
        call AskOwn()
        call TimerStart(CreateTimer(), 2.0, false, function ScrollLate)
        call TimerStart(CreateTimer(), 3.0, false, function AddLine)
        call TimerStart(CreateTimer(), 4.0, false, function Save)
        call TimerStart(CreateTimer(), 1.0, false, function Blue)
        call TimerStart(CreateTimer(), 16.0, false, function NotBlue)
        set u = null
    endfunction

endlibrary
