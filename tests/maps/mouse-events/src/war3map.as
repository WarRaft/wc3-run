array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-mouse-events.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); trigger t; int clicks = 0; int moves = 0;
void Set(const string &in w) { B("screen", Jass::GetMouseMoveEventScreenAxisEnabled()); B("world", Jass::GetMouseMoveEventWorldAxisEnabled()); I("delay", Jass::GetMouseMoveEventDelay()); End(w); }
void S6(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void Act() {
    int id = Jass::GetHandleId(Jass::GetTriggerEventId());
    bool move = id == 307;
    if (move && clicks == 5) { moves++; return; }
    I("id", id); R("x", Jass::BlzGetTriggerPlayerMouseX()); R("y", Jass::BlzGetTriggerPlayerMouseY());
    R("wx", Jass::GetTriggerPlayerMouseWorldX()); R("wy", Jass::GetTriggerPlayerMouseWorldY()); R("wz", Jass::GetTriggerPlayerMouseWorldZ());
    R("sx", Jass::GetTriggerPlayerMouseScreenX()); R("sy", Jass::GetTriggerPlayerMouseScreenY()); End("  told");
    if (move) return;
    // (By the clicks, not by the time: a save loaded is later.)
    clicks++;
    if (clicks == 1) { Jass::SetMouseMoveEventWorldAxisEnabled(true); Set("world on"); }
    if (clicks == 2) { Jass::SetMouseMoveEventScreenAxisEnabled(false); Set("screen off"); }
    if (clicks == 3) { Jass::SetMouseMoveEventWorldAxisEnabled(false); Set("both off"); }
    if (clicks == 4) { Jass::SetMouseMoveEventScreenAxisEnabled(true); Jass::SetMouseMoveEventDelay(-5); Set("delay -5"); }
    if (clicks == 5) { Jass::SetMouseMoveEventDelay(5000); Set("delay 5000"); }
    if (clicks == 6) { B("few moves", moves <= 2); End("slowed"); Done(); }
}
void Done() { lines.insertLast("the end: "); Write(); Jass::TimerStart(Jass::CreateTimer(), 0.5f, false, function() { Jass::EndGame(false); }); }
void main() {
    t = Jass::CreateTrigger(); Jass::TriggerRegisterPlayerEvent(t, me, Jass::EVENT_PLAYER_MOUSE_DOWN); Jass::TriggerRegisterPlayerEvent(t, me, Jass::EVENT_PLAYER_MOUSE_MOVE); Jass::TriggerAddAction(t, @Act);
    Set("first"); R("x", Jass::GetTriggerPlayerMouseWorldX()); R("sx", Jass::GetTriggerPlayerMouseScreenX()); End("outside");
    Jass::SetMouseMoveEventDelay(20);
    Jass::TimerStart(Jass::CreateTimer(), 1.5f, false, function() { Jass::SaveGame("mouse-events.w3z"); });
}
