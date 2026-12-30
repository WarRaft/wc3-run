// Reforged's natives of the interface. What's seen is by pictures (all of it
// at 3 s; the origin frames hidden at 5 s, shown again at 7 s; what's set
// before the save at 11 s: the arrows off, the minimap's picture, the
// portrait's light). At 9 s it saves itself: loaded, the lines and what's seen
// must be the same.
library ReforgedInterface initializer Init requires ReforgedLines, ReforgedInterfaceMore

    globals
        private hashtable table
        private unit hero
        private framehandle made
        private framehandle moved
    endglobals

    private function Origin takes string what, integer kind returns nothing
        local framehandle f = BlzGetOriginFrame(ConvertOriginFrameType(kind), 0)
        call SayB(what, f != null)
        call SayB(what + ", the same asked again", f == BlzGetOriginFrame(ConvertOriginFrameType(kind), 0))
        call Say(what + ", its text", BlzFrameGetText(f))
        call SayB(what + ", shown", BlzFrameIsVisible(f))
        set f = null
    endfunction

    private function Selections takes string what returns nothing
        call SayB(what + ": chosen", BlzIsSelectionEnabled())
        call SayB(what + ": circles", BlzIsSelectionCircleEnabled())
    endfunction

    private function Frames takes nothing returns nothing
        call Origin("a hero's light", 6)
        call Origin("the tooltip", 11)
        call Origin("the big tooltip", 12)
        call Origin("the chat", 13)
        call Origin("the messages", 14)
        call Origin("the message above", 15)
        call SayB("a kind there isn't", BlzGetOriginFrame(ConvertOriginFrameType(99), 0) != null)
    endfunction

    private function Tables takes nothing returns nothing
        set table = InitHashtable()
        set made = BlzCreateFrameByType("TEXT", "KeptText", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(made, FRAMEPOINT_CENTER, 0.4, 0.4)
        call BlzFrameSetText(made, "A frame from a hashtable")
        call SayB("a frame saved", SaveFrameHandle(table, 1, 2, made))
        call SayB("an origin frame saved", SaveFrameHandle(table, 1, 3, BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0)))
        call SayB("no frame saved", SaveFrameHandle(table, 1, 4, null))
        call SayB("in no table", SaveFrameHandle(null, 1, 4, made))
        call SayB("loaded, it's the same", LoadFrameHandle(table, 1, 2) == made)
        call SayB("an origin frame loaded", LoadFrameHandle(table, 1, 3) == BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0))
        call SayB("nothing where nothing is", LoadFrameHandle(table, 1, 4) == null)
        call SayB("nothing of no table", LoadFrameHandle(null, 1, 2) == null)
        call SayB("there is one", HaveSavedHandle(table, 1, 2))
        call SayB("there is none", HaveSavedHandle(table, 1, 4))
    endfunction

    private function Names takes nothing returns nothing
        local integer i = 0
        loop
            exitwhen i > 11
            call Say("animation " + I2S(i), BlzGetAnimName(ConvertAnimType(i)))
            set i = i + 1
        endloop
        call Say("no animation", BlzGetAnimName(null))
        call Say("the locale", BlzGetLocale())
        call SayB("the window active", BlzIsLocalClientActive())
    endfunction

    private function Chosen takes nothing returns nothing
        call Selections("at first")
        call BlzEnableSelections(false, true)
        call Selections("none, circles")
        call BlzEnableSelections(true, false)
        call Selections("some, no circles")
        call EnableSelect(false, false)
        call Selections("the game's own, off")
        call EnableSelect(true, true)
        call Selections("the game's own, on")
        call SayB("arrows at first", BlzIsTargetIndicatorEnabled())
        call BlzEnableTargetIndicator(false)
        call SayB("arrows off", BlzIsTargetIndicatorEnabled())
        call BlzEnableTargetIndicator(true)
        call SayB("arrows on", BlzIsTargetIndicatorEnabled())
    endfunction

    private function Pictures takes nothing returns nothing
        call SayB("the minimap's picture", BlzChangeMinimapTerrainTex("ReplaceableTextures\\CommandButtons\\BTNFootman.blp"))
        call SayB("no such picture", BlzChangeMinimapTerrainTex("none.blp"))
        call SayB("no path", BlzChangeMinimapTerrainTex(""))
        call SayB("null", BlzChangeMinimapTerrainTex(null))
        call BlzDisplayChatMessage(Player(0), 0, "to all")
        call BlzDisplayChatMessage(Player(1), 1, "to allies")
        call BlzDisplayChatMessage(Player(2), 2, "to observers")
        call BlzDisplayChatMessage(Player(3), 3, "to one")
        call BlzDisplayChatMessage(Player(0), 4, "to four")
        call BlzDisplayChatMessage(null, 0, "nobody's")
        call BlzDisplayChatMessage(Player(0), 0, null)
        call DisplayTextToPlayer(GetLocalPlayer(), 0.0, 0.0, "A message of the game's")
    endfunction

    private function Run takes nothing returns nothing
        call SetTimeOfDay(12.0)
        call SuspendTimeOfDay(true)
        set hero = CreateUnit(Player(0), 'Hamg', 0.0, 0.0, 270.0)
        call SelectUnit(hero, true)
        call Chosen()
    endfunction

    private function Lines takes nothing returns nothing
        call SelectUnit(hero, true)
        call Tables()
        call Names()
        call Pictures()
    endfunction

    private function Look takes nothing returns nothing
        call Frames()
        call MoreFrames()
    endfunction

    private function Hide takes nothing returns nothing
        // (None is, with nobody chosen: in a replay.)
        local boolean was = BlzFrameIsVisible(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0))
        call BlzHideOriginFrames(true)
        call SayB("hidden, the minimap shown", BlzFrameIsVisible(BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0)))
        call SayB("a button shown as it was", BlzFrameIsVisible(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0)) == was)
    endfunction

    // (What's chosen changes: nothing hidden comes back.)
    private function Choose takes nothing returns nothing
        call SetHeroLevel(hero, 3, false)
        call ClearSelection()
        call SelectUnit(hero, true)
    endfunction

    private function Show takes nothing returns nothing
        call BlzHideOriginFrames(false)
        call SayB("shown again, the minimap", BlzFrameIsVisible(BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0)))
    endfunction

    private function Before takes nothing returns nothing
        call BlzEnableTargetIndicator(false)
        call BlzEnableSelections(true, false)
        call SetPortraitLight("Environment\\DNC\\DNCUnderground\\DNCUndergroundUnit\\DNCUndergroundUnit.mdl")
        call BlzEnableUIAutoPosition(false)
        call MoreSet()
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("reforged-interface.w3z")
    endfunction

    private function After takes nothing returns nothing
        call Selections("after")
        call SayB("arrows after", BlzIsTargetIndicatorEnabled())
        call SayB("a frame loaded after", LoadFrameHandle(table, 1, 2) == made)
        call Say("its text", BlzFrameGetText(LoadFrameHandle(table, 1, 2)))
        call BlzFrameSetText(LoadFrameHandle(table, 1, 2), "Changed after")
        call Say("its text changed", BlzFrameGetText(made))
        call SayB("the minimap's of the table", LoadFrameHandle(table, 1, 3) == BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0))
        call MoreLines()
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call MoreAfter()
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-interface.txt")
    endfunction

    private function End takes nothing returns nothing
        call EndGame(false)
    endfunction

    private function At takes real time, code f returns nothing
        local trigger t = CreateTrigger()
        call TriggerRegisterTimerEvent(t, time, false)
        call TriggerAddAction(t, f)
        set t = null
    endfunction

    private function Init takes nothing returns nothing
        call At(0.0, function Run)
        call At(1.0, function Lines)
        call At(2.0, function Look)
        call At(4.0, function Hide)
        call At(4.3, function Choose)
        call At(6.0, function Show)
        call At(8.0, function Before)
        call At(9.0, function Save)
        call At(10.0, function After)
        call At(12.0, function Write)
        call At(15.0, function End)
    endfunction

endlibrary
