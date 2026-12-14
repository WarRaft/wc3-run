// The panel of a building at work: units trained, an upgrade researched,
// a hero revived, a building made another, one being built. For wc3-rs's
// Console (editor/src/console.test.rs: CODE_QUEUE_TREES). Taken by
// tests/maps/steps.sh <game> <out> code-queue: a step for each selected.

library CodeQueue initializer Start

    globals
        private framehandle step = null
        private integer at = 0
        private unit array u
        private string array names
    endglobals

    private function Built takes nothing returns nothing
        set u[5] = GetTriggerUnit()
    endfunction

    private function Pick takes nothing returns nothing
        set at = at + 1
        if at > 6 then
            call BlzFrameSetText(step, "end")
            return
        endif
        call ClearSelection()
        call SelectUnit(u[at], true)
        call BlzFrameSetText(step, names[at])
        call TimerStart(CreateTimer(), 4, false, function Pick)
    endfunction

    private function Make takes nothing returns nothing
        local trigger t = CreateTrigger()
        local unit w
        set step = BlzCreateFrameByType("TEXT", "CodeStep", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), "", 0)
        call BlzFrameSetAbsPoint(step, FRAMEPOINT_TOPLEFT, 0.06, 0.56)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_GOLD, 5000)
        call SetPlayerState(Player(0), PLAYER_STATE_RESOURCE_LUMBER, 5000)
        call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_CONSTRUCT_START, null)
        call TriggerAddAction(t, function Built)
        set names[1] = "trains"
        set names[2] = "researches"
        set names[3] = "into"
        set names[4] = "many"
        set names[5] = "site"
        set names[6] = "idle"
        set u[1] = CreateUnit(Player(0), 'hbar', -500, 700, 270)
        set u[2] = CreateUnit(Player(0), 'hbla', 500, 700, 270)
        set u[3] = CreateUnit(Player(0), 'htow', -500, -500, 270)
        set u[4] = CreateUnit(Player(0), 'hbar', 500, 100, 270)
        set u[6] = CreateUnit(Player(0), 'hbar', 500, -500, 270)
        call IssueImmediateOrderById(u[1], 'hfoo')
        call IssueImmediateOrderById(u[2], 'Rhme')
        call IssueImmediateOrderById(u[2], 'Rhar')
        call IssueImmediateOrderById(u[3], 'hkee')
        set at = 0
        loop
            exitwhen at == 7
            call IssueImmediateOrderById(u[4], 'hfoo')
            set at = at + 1
        endloop
        set at = 0
        set w = CreateUnit(Player(0), 'hpea', 0, 300, 270)
        call IssueBuildOrderById(w, 'hhou', 0, 200)
        call TimerStart(CreateTimer(), 4, false, function Pick)
    endfunction

    private function Start takes nothing returns nothing
        call TimerStart(CreateTimer(), 0, false, function Make)
    endfunction

endlibrary
