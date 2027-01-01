array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-triggers.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1); event noe; trigger nt; boolexpr nob; timer notm;
trigger t, t2; event e1, e2, e3; triggercondition c1; triggeraction a1; unit foot; int ran = 0;
void C(const string &in w, trigger x) { I("ev", Jass::TriggerCountEvents(x)); I("co", Jass::TriggerCountConditions(x)); I("ac", Jass::TriggerCountActions(x)); End(w); }
string E(event e) { return e == e1 ? "timer" : e == e2 ? "chat" : e == e3 ? "death" : e == noe ? "none" : "?"; }
bool Cond() { T("cond", E(Jass::GetTriggerEvent())); return true; }
void Act() { ran++; T("act", E(Jass::GetTriggerEvent())); End("  ran"); }
void Act2() { ran++; End("  ran 2"); }
void Make() { foot = Jass::CreateUnit(me, 'hfoo', 0.0f, 0.0f, 90.0f); t = Jass::CreateTrigger(); C("bare", t); e1 = Jass::TriggerRegisterTimerEvent(t, 0.1f, true); C("timer", t); e2 = Jass::TriggerRegisterPlayerChatEvent(t, me, "x", false); e3 = Jass::TriggerRegisterPlayerUnitEvent(t, me, Jass::EVENT_PLAYER_UNIT_DEATH, nob); C("three", t); c1 = Jass::TriggerAddCondition(t, Jass::Condition(@Cond)); a1 = Jass::TriggerAddAction(t, @Act); Jass::TriggerAddAction(t, @Act2); C("all", t); C("null", nt); T("out", E(Jass::GetTriggerEvent())); End("outside"); }
void Exec() { Jass::TriggerExecute(t); B("eval", Jass::TriggerEvaluate(t)); End("executed"); }
void Rem1() { I("ran", ran); Jass::TriggerRemoveEvent(t, e1); C("timer removed", t); ran = 0; }
void Rem2() { I("ran", ran); End("since"); Jass::TriggerRemoveEvent(t, e1); C("again", t); Jass::TriggerRemoveEvent(t, noe); C("null event", t); Jass::TriggerRemoveEvent(nt, e2); }
void Kill() { Jass::KillUnit(foot); End("killed"); }
void RemId() { for (int k = 0; k < 3; k++) Jass::TriggerRegisterPlayerUnitEvent(t, me, Jass::EVENT_PLAYER_UNIT_DEATH, nob); C("more deaths", t); Jass::TriggerRemoveEventId(t, Jass::EVENT_PLAYER_UNIT_DEATH, false); C("one by id", t); Jass::TriggerRemoveEventId(t, Jass::EVENT_PLAYER_UNIT_DEATH, true); C("all by id", t); Jass::TriggerRemoveEventId(t, Jass::EVENT_PLAYER_UNIT_DEATH, true); C("none by id", t); }
void Kill2() { ran = 0; foot = Jass::CreateUnit(me, 'hfoo', 0.0f, 0.0f, 90.0f); Jass::KillUnit(foot); I("ran", ran); End("killed 2"); }
void Clr() { Jass::TriggerRegisterTimerEvent(t, 0.1f, true); Jass::TriggerRegisterUnitEvent(t, foot, Jass::EVENT_UNIT_DEATH); C("before clear", t); Jass::TriggerClearEvents(t); C("events cleared", t); ran = 0; }
void Clr2() { I("ran", ran); End("cleared ran"); Jass::TriggerRegisterTimerEvent(t, 0.1f, true); Jass::TriggerClear(t); C("cleared", t); Jass::TriggerRegisterTimerEvent(t, 0.1f, false); Jass::TriggerAddAction(t, @Act); C("anew", t); ran = 0; }
void Clr3() { I("ran", ran); End("anew ran"); Jass::TriggerClear(nt); Jass::TriggerClearEvents(nt); }
timer tm; string told = "";
void A1() { told += "A"; } void B1() { told += "B"; }
void Tm() { tm = Jass::CreateTimer(); CallbackFunc@ f = Jass::TimerGetCallback(tm); B("none", f is null); End("bare timer"); Jass::TimerStart(tm, 0.1f, true, @A1); @f = Jass::TimerGetCallback(tm); B("null", f is null); B("A", f is @A1); if (f !is null) f(); T("told", told); End("its callback"); told = ""; }
void Tm2() { T("told", told); End("by A"); told = ""; Jass::TimerSetCallback(tm, @B1); CallbackFunc@ f = Jass::TimerGetCallback(tm); B("B", f is @B1); R("left", Jass::TimerGetTimeout(tm)); End("set B"); }
void Tm3() { T("told", told); End("by B"); told = ""; Jass::TimerSetCallback(tm, null); CallbackFunc@ f = Jass::TimerGetCallback(tm); B("null", f is null); End("set null"); }
void Tm4() { T("told", told); End("by none"); told = ""; Jass::PauseTimer(tm); Jass::TimerSetCallback(tm, @A1); }
void Tm5() { T("told", told); End("paused"); Jass::TimerStart(tm, 0.1f, false, @B1); Jass::TimerSetCallback(tm, @A1); }
void Tm6() { T("told", told); End("once"); CallbackFunc@ f = Jass::TimerGetCallback(notm); B("null", f is null); Jass::TimerSetCallback(notm, @A1); End("null timer"); }
trigger kinds;
void Kinds() {  kinds = Jass::CreateTrigger(); rect r = Jass::Rect(0.0f,0.0f,9.0f,9.0f); region g = Jass::CreateRegion(); Jass::TriggerRegisterTimerEvent(kinds, 9.0f, false); timer z = Jass::CreateTimer(); Jass::TriggerRegisterTimerExpireEvent(kinds, z); Jass::TriggerRegisterPlayerChatEvent(kinds, me, "x", false); Jass::TriggerRegisterPlayerUnitEvent(kinds, foe, Jass::EVENT_PLAYER_UNIT_DEATH, nob); Jass::TriggerRegisterPlayerEvent(kinds, foe, Jass::EVENT_PLAYER_LEAVE); Jass::TriggerRegisterUnitEvent(kinds, foot, Jass::EVENT_UNIT_DEATH); Jass::TriggerRegisterDeathEvent(kinds, foot); Jass::TriggerRegisterGameEvent(kinds, Jass::EVENT_GAME_VICTORY); Jass::TriggerRegisterEnterRegion(kinds, g, nob); Jass::TriggerRegisterUnitInRange(kinds, foot, 100.0f, nob); Jass::TriggerRegisterUnitStateEvent(kinds, foot, Jass::UNIT_STATE_LIFE, Jass::LESS_THAN, 10.0f); Jass::TriggerRegisterPlayerStateEvent(kinds, foe, Jass::PLAYER_STATE_RESOURCE_GOLD, Jass::EQUAL, 10.0f); Jass::TriggerRegisterLeaveRegion(kinds, g, nob); dialog dd = Jass::DialogCreate(); Jass::TriggerRegisterDialogEvent(kinds, dd); Jass::TriggerRegisterDialogButtonEvent(kinds, Jass::DialogAddButton(dd, "a", 0)); Jass::TriggerRegisterGameStateEvent(kinds, Jass::GAME_STATE_TIME_OF_DAY, Jass::EQUAL, 3.0f); trackable tt = Jass::CreateTrackable("units\\human\\Footman\\Footman.mdl", 0.0f, 0.0f, 0.0f); Jass::TriggerRegisterTrackableHitEvent(kinds, tt); Jass::TriggerRegisterTrackableTrackEvent(kinds, tt); Jass::TimerStart(z, 9.0f, false, null); Jass::TriggerRegisterTimerExpireEvent(kinds, z); Jass::TriggerRegisterFilterUnitEvent(kinds, foot, Jass::EVENT_UNIT_ACQUIRED_TARGET, nob); C("kinds", kinds); }
void KindsId() { array<eventid> ids = {Jass::EVENT_GAME_TIMER_EXPIRED, Jass::EVENT_PLAYER_CHAT, Jass::EVENT_PLAYER_UNIT_DEATH, Jass::EVENT_PLAYER_LEAVE, Jass::EVENT_UNIT_DEATH, Jass::EVENT_WIDGET_DEATH, Jass::EVENT_GAME_VICTORY, Jass::EVENT_GAME_ENTER_REGION, Jass::EVENT_GAME_LEAVE_REGION, Jass::EVENT_UNIT_STATE_LIMIT, Jass::EVENT_PLAYER_STATE_LIMIT, Jass::EVENT_GAME_STATE_LIMIT, Jass::EVENT_UNIT_ACQUIRED_TARGET}; for (uint n = 0; n < ids.length(); n++) { Jass::TriggerRemoveEventId(kinds, ids[n], false); I("" + n, Jass::TriggerCountEvents(kinds)); } End("kinds by id"); }
// Ours told by no agent of the game's: a key's, a command's, a widget's death.
int heard = 0; trigger own; event k1, k2;
void Heard() { heard++; }
void Own() { own = Jass::CreateTrigger(); Jass::TriggerAddAction(own, @Heard); k1 = Jass::TriggerRegisterGameEvent(own, Jass::EVENT_GAME_WIDGET_DEATH); k2 = Jass::BlzTriggerRegisterPlayerKeyEvent(own, me, Jass::OSKEY_Q, 0, true); Jass::TriggerRegisterPlayerEvent(own, me, Jass::EVENT_PLAYER_MOUSE_DOWN); C("own", own); Jass::KillUnit(Jass::CreateUnit(me, 'hfoo', 0.0f, 0.0f, 90.0f)); I("heard", heard); Jass::TriggerRemoveEvent(own, k1); C("own death removed", own); Jass::KillUnit(Jass::CreateUnit(me, 'hfoo', 0.0f, 0.0f, 90.0f)); I("heard", heard); Jass::TriggerRemoveEventId(own, Jass::EVENT_PLAYER_MOUSE_DOWN, true); C("own mouse removed", own); Jass::TriggerRegisterGameEvent(own, Jass::EVENT_GAME_WIDGET_DEATH); Jass::TriggerRemoveEventId(own, Jass::EVENT_GAME_WIDGET_DEATH, true); C("own death by id", own); Jass::TriggerClearEvents(own); C("own cleared", own); }
// One and its event live through the save.
event kept;
void Keep() { ran = 0; t2 = Jass::CreateTrigger(); kept = Jass::TriggerRegisterGameEvent(t2, Jass::EVENT_GAME_WIDGET_DEATH); Jass::TriggerAddAction(t2, @Kept); Jass::TimerStart(tm, 0.1f, true, @A1); Jass::TimerSetCallback(tm, @B1); told = ""; }
void Kept() { ran++; B("kept", Jass::GetTriggerEvent() == kept); End("  told"); }
void Save() { Jass::TimerStart(Jass::CreateTimer(), 0.05f, false, function() { Jass::SaveGame("triggers.w3z"); }); }
void Kept2() { Jass::PauseTimer(tm); B("by B", told.length() > 0); B("A", told.findFirst("A") >= 0); End("the timer after"); Jass::KillUnit(Jass::CreateUnit(me, 'hfoo', 0.0f, 0.0f, 90.0f)); I("ran", ran); Jass::TriggerRemoveEvent(t2, kept); Jass::KillUnit(Jass::CreateUnit(me, 'hfoo', 0.0f, 0.0f, 90.0f)); I("ran", ran); C("removed after", t2); }
void Hack() { I("id", Jass::GetTriggerHackId()); I("type", Jass::GetTriggerHackType()); I("line", Jass::GetTriggerHackLine()); End("hack"); }
void Wait() {}
array<CallbackFunc@> all = {@Make, @Exec, @Wait, @Rem1, @Wait, @Rem2, @Kill, @RemId, @Kill2, @Clr, @Wait, @Clr2, @Wait, @Clr3, @Tm, @Wait, @Tm2, @Wait, @Tm3, @Wait, @Tm4, @Wait, @Tm5, @Wait, @Tm6, @Kinds, @KindsId, @Own, @Hack, @Keep, @Wait, @Save, @Wait, @Wait, @Kept2};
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
void main() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, true, @Next); }
