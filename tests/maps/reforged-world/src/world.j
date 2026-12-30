// Reforged's natives of the fog, saving, the rest. At 9 s it saves itself:
// loaded, the lines must be the same, and the fog set before it looks the
// same (by pictures at 8.7 s, at 10.5 s and in the loaded game). Checkpoints
// A, B, C at 5, 6, 7 s, two kept: tests/maps/checkpoints.sh looks at the files.
library ReforgedWorld initializer Init requires ReforgedLines, ReforgedWorldMore

    globals
        private unit hero
    endglobals

    private function Tags takes nothing returns nothing
        call Say("tags: none", ParseTags("no tags"))
        call Say("tags: empty", ParseTags(""))
        call SayB("tags: null", ParseTags(null) == null)
        call Say("tags: a spell's", ParseTags("Heals <AHhb,DataA1> for <AHhb,Cost1>."))
        call Say("tags: a share", ParseTags("<AHad,DataA1,%>"))
        call Say("tags: a unit's", ParseTags("<hfoo,realHP>"))
        call Say("tags: no such ability", ParseTags("a <Zzzz,DataA1> b"))
        call Say("tags: no such field", ParseTags("a <AHhb,Nothing> b"))
        call Say("tags: not a tag", ParseTags("a <b> c < d"))
        call Say("tags: colours", ParseTags("|cffff0000red|r"))
    endfunction

    // By their numbers: where each player starts, 1.26a's priorities kept.
    private function Starts takes nothing returns nothing
        local integer p = 0
        loop
            exitwhen p == 2
            call Say("start of " + I2S(p), I2S(GetPlayerStartLocation(Player(p))) + " at " + R2S(GetStartLocationX(GetPlayerStartLocation(Player(p)))) + " " + R2S(GetStartLocationY(GetPlayerStartLocation(Player(p)))) + ", prio " + I2S(GetStartLocPrioSlot(p, 0)) + " " + I2S(GetHandleId(GetStartLocPrio(p, 0))))
            set p = p + 1
        endloop
    endfunction

    // Nothing on 1.26a: called, nothing happens.
    private function Nothings takes nothing returns nothing
        local integer level = GetHeroSkillPoints(hero)
        call AutomationSetTestType("type")
        call AutomationSetTestType(null)
        call AutomationTestStart("a test")
        call AutomationTestStart(null)
        call AutomationTestEnd()
        call AutomationTestingFinished()
        call BlzStartRecording(30)
        call BlzEndRecording()
        call SetCinematicAudio(true)
        call SetCinematicAudio(false)
        call SetStartLocPrioCount(0, 1)
        call SetStartLocPrio(0, 0, 1, MAP_LOC_PRIO_HIGH)
        call SetEnemyStartLocPrioCount(0, 1)
        call SetEnemyStartLocPrio(0, 0, 1, MAP_LOC_PRIO_LOW)
        call SetEnemyStartLocPrioCount(-1, -1)
        call SetEnemyStartLocPrio(99, 99, 99, null)
        call Say("a start's own priority stays", I2S(GetStartLocPrioSlot(0, 0)))
        call SayB("a start's own priority, high", GetStartLocPrio(0, 0) == MAP_LOC_PRIO_HIGH)
        call SayB("skill points stay", GetHeroSkillPoints(hero) == level)
    endfunction

    private function Run takes nothing returns nothing
        call SetTimeOfDay(12.0)
        call SuspendTimeOfDay(true)
        set hero = CreateUnit(Player(0), 'Hamg', 0.0, 0.0, 270.0)
        call SetHeroLevel(hero, 3, false)
        call SelectHeroSkill(hero, 'AHbz')
        call MoreRun()
    endfunction

    private function Lines takes nothing returns nothing
        call Starts()
        call Tags()
        call Nothings()
    endfunction

    private function CheckpointA takes nothing returns nothing
        call SetMaxCheckpointSaves(2)
        call SaveGameCheckpoint("reforged-world-a.w3z", true)
    endfunction

    private function CheckpointB takes nothing returns nothing
        call SaveGameCheckpoint("reforged-world-b", false)
    endfunction

    private function CheckpointC takes nothing returns nothing
        call SaveGameCheckpoint(null, true)
        call SaveGameCheckpoint("", true)
        call SaveGameCheckpoint("..\\reforged-world-d.w3z", false)
        call SaveGameCheckpoint("reforged-world-c.w3z", false)
    endfunction

    private function Save takes nothing returns nothing
        call SaveGame("reforged-world.w3z")
    endfunction

    private function Write takes nothing returns nothing
        local integer i = 0
        call PreloadGenClear()
        call PreloadGenStart()
        loop
            exitwhen i >= ReforgedLines_count
            call Preload(ReforgedLines_lines[i])
            set i = i + 1
        endloop
        call PreloadGenEnd("Logs\\wc3run-reforged-world.txt")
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
        call At(2.0, function MoreLines)
        call At(3.0, function MoreSet)
        call At(5.0, function CheckpointA)
        call At(6.0, function CheckpointB)
        call At(7.0, function CheckpointC)
        call At(9.0, function Save)
        call At(10.0, function MoreAfter)
        call At(12.0, function Write)
        call At(15.0, function End)
    endfunction

endlibrary
