// UjAPI's events of frames (src/game/frame_events.rs): what the player's mouse
// (keys) has the frames tell, by which button; the lines of
// Logs\\wc3run-panel-presses.txt.
array<string> lines;
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-panel-presses.txt");
}

// (Drags are many, how many by the frames drawn: only that there were.)
void Told() {
    frameeventtype e = Jass::GetTriggerFrameEvent();
    string s = Jass::GetFrameName(Jass::GetTriggerFrame()) + ": event " + Jass::GetHandleId(e) + " button " + Jass::GetHandleId(Jass::GetTriggerFrameMouseButton()) + " integer " + Jass::GetTriggerFrameInteger() + (Jass::GetTriggerFrameBoolean() ? " yes" : " no") + " by " + Jass::GetPlayerId(Jass::GetTriggerPlayer());
    // (The player's own event, in no replay: what it gave is sent.)
    Jass::BlzSendSyncData("line", s);
}
// (By what came, not by the time: a save loaded is later.)
bool off = false;
void Came() {
    string s = Jass::BlzGetTriggerSyncData();
    lines.insertLast(s);
    if (s.findFirst("TheSIMPLEBUTTON: event 1 button 3") == 0) Off();
    else if (off && s.findFirst("TheBUTTON: event 1 ") == 0) Jass::TimerStart(Jass::CreateTimer(), 0.5f, false, @Last);
}

framehandle first;
framehandle Make(const string &in kind, float x) {
    framehandle f = Jass::CreateFrameByType(kind, "The" + kind, Jass::GetOriginFrame(Jass::ORIGIN_FRAME_GAME_UI, 0), "", 0);
    Jass::SetFrameSize(f, 0.08f, 0.08f);
    Jass::ClearFrameAllPoints(f);
    Jass::SetFrameAbsolutePoint(f, Jass::FRAMEPOINT_CENTER, x, 0.3f);
    trigger t = Jass::CreateTrigger();
    Jass::TriggerRegisterFrameEvent(t, f, Jass::FRAMEEVENT_CONTROL_CLICK);
    Jass::TriggerRegisterFrameEvent(t, f, Jass::FRAMEEVENT_MOUSE_DOWN);
    Jass::TriggerRegisterFrameEvent(t, f, Jass::FRAMEEVENT_MOUSE_UP);
    Jass::TriggerRegisterFrameEvent(t, f, Jass::FRAMEEVENT_CONTROL_RELEASE);
    Jass::TriggerRegisterFrameEvent(t, f, Jass::FRAMEEVENT_CHECKBOX_CHANGED);
    Jass::TriggerAddAction(t, @Told);
    return f;
}
void Buttons(framehandle f, bool on) {
    Jass::RegisterFrameMouseButton(f, Jass::MOUSE_BUTTON_TYPE_MIDDLE, on);
    Jass::RegisterFrameMouseButton(f, Jass::MOUSE_BUTTON_TYPE_RIGHT, on);
}
void Off() { off = true; lines.insertLast("== the left button only"); Buttons(first, false); }
void Last() { Write(); Jass::EndGame(false); }
void main() {
    trigger t = Jass::CreateTrigger();
    Jass::BlzTriggerRegisterPlayerSyncEvent(t, Jass::Player(0), "line", false);
    Jass::TriggerAddAction(t, @Came);
    first = Make("BUTTON", 0.2f);
    Buttons(first, true);
    Make("CHECKBOX", 0.4f);
    Buttons(Make("SIMPLEBUTTON", 0.6f), true);
    Jass::TimerStart(Jass::CreateTimer(), 2.5f, false, function() { Jass::SaveGame("panel-presses.w3z"); });
}
