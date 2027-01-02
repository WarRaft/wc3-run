array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-frame-target.txt"); }
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
framehandle ui, noframe = nil, one, two, inner; trigger tr;
// (One of no name by its number: an origin frame's is 1 + its kind * 256 + its index.)
string N(framehandle f) { if (f == noframe) return "none"; string s = Jass::GetFrameName(f); return s != "" ? s : "" + Jass::GetHandleId(f); }
int drags = 0; string last = "";
void Ev() {
    int e = Jass::GetHandleId(Jass::GetTriggerFrameEvent());
    string s = N(Jass::GetTriggerFrame()) + " " + e + " on " + N(Jass::GetTriggerFrameTargetFrame()) + " [" + Jass::GetTriggerFrameString() + "]";
    // (How many drags are told goes by the computer.)
    if (e == 19) { if (s != last) Jass::BlzSendSyncData("line", "  " + s); last = s; return; }
    last = ""; Jass::BlzSendSyncData("line", "  " + s);
}
// (The player's own events, in no replay: what they gave is sent.)
void Came() { string s = Jass::BlzGetTriggerSyncData(); lines.insertLast(s); if (s.findFirst(" 19 on ") >= 0) drags++; }
framehandle Button(const string &in name, float x, float y) { framehandle f = Jass::CreateFrameByType("GLUETEXTBUTTON", name, ui, "ScriptDialogButton", 0); Jass::SetFrameAbsolutePoint(f, Jass::FRAMEPOINT_CENTER, x, y); Jass::SetFrameSize(f, 0.1f, 0.05f); return f; }
void On(framehandle f, int e) { Jass::TriggerRegisterFrameEvent(tr, f, Jass::ConvertFrameEventType(e)); }
void Made() {
    ui = Jass::GetOriginFrame(Jass::ORIGIN_FRAME_GAME_UI, 0); tr = Jass::CreateTrigger(); Jass::TriggerAddAction(tr, @Ev);
    trigger c = Jass::CreateTrigger(); Jass::BlzTriggerRegisterPlayerSyncEvent(c, Jass::Player(0), "line", false); Jass::TriggerAddAction(c, @Came);
    one = Button("One", 0.15f, 0.48f); two = Button("Two", 0.45f, 0.48f); On(one, 19); On(two, 4); On(two, 18); On(two, 1);
    T("outside", N(Jass::GetTriggerFrameTargetFrame())); End("made");
}
// Of a player's own frame and its event: no handle of the game's.
void Own() {
    unit u = Jass::CreateUnit(Jass::Player(0), 'hfoo', 0, 0, 0); int before = Jass::GetHandleId(u);
    framehandle a = Button("Three", 0.1f, 0.3f); localframe f = Jass::CreateLocalFrameByType("GLUETEXTBUTTON", "Three", ui, "ScriptDialogButton", 0); Jass::SetFrameAbsolutePoint(f, Jass::FRAMEPOINT_CENTER, 0.3f, 0.35f); framehandle b = Button("Three", 0.2f, 0.3f);
    I("its number", Jass::GetHandleId(f)); I("the others'", Jass::GetHandleId(a)); I("and", Jass::GetHandleId(b)); T("its name", N(f)); event e = Jass::TriggerRegisterFrameEvent(tr, f, Jass::FRAMEEVENT_CONTROL_CLICK); event none = nil;
    unit v = Jass::CreateUnit(Jass::Player(0), 'hfoo', 0, 0, 0);
    I("the next handle", Jass::GetHandleId(v) - before); B("an event", e != none); I("events", Jass::TriggerCountEvents(tr)); Jass::ClickFrame(f);
    event g = Jass::TriggerRegisterFrameEvent(tr, f, Jass::FRAMEEVENT_MOUSE_UP); I("events", Jass::TriggerCountEvents(tr)); Jass::TriggerRemoveEvent(tr, g); I("removed", Jass::TriggerCountEvents(tr));
    End("own");
}
void Told() { B("dragged", drags > 0); End("told"); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Save() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("frame-target.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Made, @Own, @Wait, @Save, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Told};

int step = 0;
void Next() {
    step++;
    if (step > int(all.length())) {
        lines.insertLast("the end: "); Write();
        Jass::DestroyTimer(Jass::GetExpiredTimer());
        // (The replay's written at the game's end.)
        Jass::TimerStart(Jass::CreateTimer(), 0.5f, false, function() { Jass::EndGame(false); });
        return;
    }
    all[step - 1]();
}
void main() { Jass::TimerStart(Jass::CreateTimer(), 0.5f, true, @Next); }
