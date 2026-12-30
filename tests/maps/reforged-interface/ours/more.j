// What UjAPI hasn't: the window's pixels, the HUD's scale, a text area's way
// with lines added, five origin frames.
library ReforgedInterfaceMore requires ReforgedLines

    globals
        private framehandle area
        private framehandle follows
    endglobals

    private function SayR takes string what, real value returns nothing
        call Say(what, R2SW(value, 1, 3))
    endfunction

    private function Near takes string what, integer a, integer b returns nothing
        call SayB(what, a - b < 2 and b - a < 2)
    endfunction

    // (The frames by their numbers, as the common part's.)
    function MoreFrames takes nothing returns nothing
        local framehandle f = BlzGetOriginFrame(ConvertOriginFrameType(18), 0)
        local boolean chosen = BlzFrameIsVisible(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0))
        call SayB("the simple frames' parent", f != null)
        call SayB("the console by its name", f == BlzGetFrameByName("ConsoleUI", 0))
        // (None till somebody's in the portrait: nobody is in a replay.)
        call SayB("the portrait's health", BlzGetOriginFrame(ConvertOriginFrameType(19), 0) != null or not chosen)
        call SayB("the portrait's mana", BlzGetOriginFrame(ConvertOriginFrameType(20), 0) != null or not chosen)
        call SayB("the buffs' bar", BlzGetOriginFrame(ConvertOriginFrameType(21), 0) != null)
        call Say("the buffs' label", BlzFrameGetText(BlzGetOriginFrame(ConvertOriginFrameType(22), 0)))
        // Pixels.
        call Say("pixels of 0", I2S(BlzFrameToPixelX(0.0)) + " " + I2S(BlzFrameToPixelY(0.6)))
        call SayB("the whole width", BlzFrameToPixelX(0.8) == BlzGetLocalClientWidth())
        call SayB("the whole height", BlzFrameToPixelY(0.0) == BlzGetLocalClientHeight())
        call SayR("the middle there and back", BlzPixelToFrameX(BlzFrameToPixelX(0.4)))
        call SayR("the middle's height", BlzPixelToFrameY(BlzFrameToPixelY(0.3)))
        call Near("twice as far", BlzFrameToPixelX(0.8), 2 * BlzFrameToPixelX(0.4))
        call SayR("a pixel out of the window", BlzPixelToFrameX(-BlzFrameToPixelX(0.8)))
        call SayR("the HUD's scale", BlzGetHUDScale())
        set f = null
    endfunction

    // Before the save.
    function MoreSet takes nothing returns nothing
        local integer i = 0
        call BlzLoadTOCFile("UI\\Interface.toc")
        set area = BlzCreateFrameByType("TEXTAREA", "StaysArea", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "InterfaceAreaTemplate", 0)
        set follows = BlzCreateFrameByType("TEXTAREA", "FollowsArea", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "InterfaceAreaTemplate", 0)
        call BlzFrameSetAbsPoint(area, FRAMEPOINT_TOPLEFT, 0.1, 0.5)
        call BlzFrameSetSize(area, 0.2, 0.1)
        call BlzFrameSetAbsPoint(follows, FRAMEPOINT_TOPLEFT, 0.5, 0.5)
        call BlzFrameSetSize(follows, 0.2, 0.1)
        call BlzTextAreaFrameSetAutoScroll(area, false)
        call BlzTextAreaFrameSetAutoScroll(follows, true)
        call BlzTextAreaFrameSetAutoScroll(null, true)
        call BlzTextAreaFrameSetAutoScroll(BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), true)
        loop
            exitwhen i >= 20
            call BlzFrameAddText(area, "Line " + I2S(i))
            call BlzFrameAddText(follows, "Line " + I2S(i))
            set i = i + 1
        endloop
        call BlzFrameSetValue(follows, 5.0)
        call BlzSetHUDScale(75)
        call BlzLockHUDScale()
        call SayR("the HUD's scale set", BlzGetHUDScale())
        call BlzUnlockHUDScale()
    endfunction

    // After it: more lines, then where the areas are.
    function MoreAfter takes nothing returns nothing
        call SayR("the HUD's scale after", BlzGetHUDScale())
        call SayB("one that stays isn't at the last lines", BlzFrameGetValue(area) > 0.0)
        call SayR("one that follows is", BlzFrameGetValue(follows))
    endfunction

    function MoreLines takes nothing returns nothing
        call BlzFrameAddText(area, "One more")
        call BlzFrameAddText(follows, "One more")
    endfunction

endlibrary
