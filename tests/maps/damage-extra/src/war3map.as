array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-damage-extra.txt"); }
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1);
unit a, b; trigger tr; int mode = 0, told = 0;
string F(float r) { return Jass::R2SW(r, 1, 3); }
string Said() { return "dmg " + F(Jass::GetEventDamage()) + " of " + F(Jass::GetEventPreDamage()) + ", extra " + F(Jass::GetEventDamageExtra()) + " of " + F(Jass::GetEventPreDamageExtra()) + " type " + Jass::GetHandleId(Jass::GetEventDamageTypeExtra()) + (Jass::GetEventIsCritical() ? " critical" : ""); }
void Ev() {
    if (told > 3) return;
    told++;
    int id = Jass::GetHandleId(Jass::GetTriggerEventId());
    bool first = id == 314;
    lines.insertLast("  " + id + ": " + Said());
    if (first && mode == 1) { Jass::SetEventDamageExtra(50); T("set 50", Said()); }
    if (first && mode == 2) { Jass::SetEventPreDamageExtra(40); T("set 40 before", Said()); }
    if (!first && mode == 3) { Jass::SetEventDamageExtra(30); T("set 30", Said()); Jass::SetEventPreDamageExtra(7); T("said 7", Said()); }
    if (first && mode == 4) { Jass::SetEventDamageExtra(0); T("set 0", Said()); }
    if (first && mode == 5) { B("type", Jass::SetEventDamageTypeExtra(Jass::DAMAGE_TYPE_DEMOLITION)); T("demolition", Said()); B("type", Jass::SetEventDamageTypeExtra(Jass::DAMAGE_TYPE_FORCE)); T("force", Said()); }
    if (!first && mode == 6) { Jass::TriggerSleepAction(1.5f); T("after a wait", Said()); Jass::SetEventDamageExtra(99); T("set", Said()); }
    if (text != "") End("   ");
}
// A hit of `of`'s with the ability: its dice of one side, the same once loaded.
void Hit(const string &in what, int of, int abil, int m) {
    Jass::RemoveUnit(a); Jass::RemoveUnit(b); mode = m; told = 0;
    b = Jass::CreateUnit(foe, 'hkni', 0, 0, 0); Jass::SetUnitState(b, Jass::UNIT_STATE_LIFE, 800); Jass::UnitAddAbility(b, 'Abun'); Jass::BlzSetUnitRealField(b, Jass::UNIT_RF_HIT_POINTS_REGENERATION_RATE, 0);
    Jass::TriggerRegisterUnitEvent(tr, b, Jass::EVENT_UNIT_DAMAGED); Jass::TriggerRegisterUnitEvent(tr, b, Jass::EVENT_UNIT_DAMAGING);
    a = Jass::CreateUnit(me, of, of == 'earc' ? -400 : -90, 0, 0);
    Jass::BlzSetUnitDiceSides(a, 1, 0); if (abil != 0) Jass::UnitAddAbility(a, abil);
    Jass::IssueTargetOrder(a, "attack", b); End(what);
}
void Life() { R("lost", 800 - Jass::GetWidgetLife(b)); End("after"); Jass::RemoveUnit(a); }
void Made() { Jass::FogEnable(false); tr = Jass::CreateTrigger(); Jass::TriggerAddAction(tr, @Ev); T("outside", Said()); Jass::SetEventDamageExtra(5); Jass::SetEventPreDamageExtra(5); B("type", Jass::SetEventDamageTypeExtra(Jass::DAMAGE_TYPE_FORCE)); T("set outside", Said()); End("made"); }
void Plain() { Hit("plain", 'hfoo', 0, 0); }
void Crit() { Hit("critical, 3 times", 'hfoo', 'A0CR', 0); }
void Ranged() { Hit("critical, an arrow's", 'earc', 'A0CR', 0); }
void Bash() { Hit("bash: another damage", 'hfoo', 'A0BH', 0); }
void Wound() { Hit("a plain one given 50", 'hfoo', 0, 1); }
void Before() { Hit("a plain one given 40 before", 'hfoo', 0, 2); }
void After() { Hit("critical, 30 after the armour", 'hfoo', 'A0CR', 3); }
void None() { Hit("critical, none of it left", 'hfoo', 'A0CR', 4); }
void Type() { Hit("critical, its type", 'hfoo', 'A0CR', 5); }
void Kept() { Hit("critical, a wait and a save", 'hfoo', 'A0CR', 6); }
void Handicap() { Jass::SetPlayerHandicapDamage(me, 0.5f); Hit("critical, a handicap of half", 'hfoo', 'A0CR', 0); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Save() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("damage-extra.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Made, @Plain, @Life, @Crit, @Life, @Ranged, @Life, @Bash, @Life, @Wound, @Life, @Before, @Life, @After, @Life, @None, @Life, @Type, @Life, @Kept, @Life, @Save, @Wait, @Handicap, @Life};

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
void main() { Jass::TimerStart(Jass::CreateTimer(), 1.25f, true, @Next); }
