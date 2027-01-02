array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-widget-damage.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1); unit nou; unit foot, grunt; destructable tree; item it; trigger tr, every;
string N(widget u) { return u == foot ? "foot" : u == grunt ? "grunt" : u == tree ? "tree" : u == it ? "item" : "none"; }
bool change = false;
void Ev()
{
    I("ev", Jass::GetHandleId(Jass::GetTriggerEventId())); T("w", N(Jass::GetTriggerWidget())); T("u", N(Jass::GetTriggerUnit()));
    // (Of a death the game reads a damage where there's none.)
    if (Jass::GetHandleId(Jass::GetTriggerEventId()) == 89) { End("  told"); return; }
    T("by", N(Jass::GetEventDamageSource())); R("dmg", Jass::GetEventDamage());
    I("att", Jass::GetHandleId(Jass::BlzGetEventAttackType())); I("type", Jass::GetHandleId(Jass::BlzGetEventDamageType()));
    B("attack", Jass::BlzGetEventIsAttack()); R("life", Jass::GetWidgetLife(Jass::GetTriggerWidget()));
    if (change) Jass::BlzSetEventDamage(Jass::GetEventDamage() * 0.5f);
    End("  told");
}
void Make()
{
    foot = Jass::CreateUnit(me, 'hfoo', 0.0f, 0.0f, 90.0f); grunt = Jass::CreateUnit(foe, 'ogru', 600.0f, 0.0f, 90.0f);
    Jass::PauseUnit(foot, true); Jass::PauseUnit(grunt, true); // (no fight while it's saved)
    tree = Jass::CreateDestructable('LTlt', 300.0f, 300.0f, 0.0f, 1.0f, 0); it = Jass::CreateItem('ratf', -200.0f, 0.0f);
    tr = Jass::CreateTrigger(); Jass::TriggerAddAction(tr, @Ev);
    array<widget> all = {grunt, tree, it};
    for (uint k = 0; k < all.length(); k++) { Jass::TriggerRegisterWidgetEvent(tr, all[k], Jass::EVENT_WIDGET_DAMAGING); Jass::TriggerRegisterWidgetEvent(tr, all[k], Jass::EVENT_WIDGET_DAMAGED); }
    Jass::TriggerRegisterWidgetEvent(tr, it, Jass::EVENT_WIDGET_DEATH);
    I("events", Jass::TriggerCountEvents(tr)); End("made");
}
void Hit(widget w, float d, const string &in n) { B("done", Jass::UnitDamageTarget(foot, w, d, true, false, Jass::ATTACK_TYPE_MELEE, Jass::DAMAGE_TYPE_NORMAL, Jass::WEAPON_TYPE_WHOKNOWS)); R("life", Jass::GetWidgetLife(w)); End(n); }
void All() { Hit(grunt, 20.0f, "the grunt"); Hit(tree, 5.0f, "the tree"); Hit(it, 10.0f, "the item"); Hit(foot, 7.0f, "the footman, not heard"); }
void Half() { change = true; Hit(grunt, 20.0f, "the grunt, a quarter"); Hit(tree, 8.0f, "the tree, a quarter"); Hit(it, 8.0f, "the item, a quarter"); change = false; }
void Every()
{
    every = Jass::CreateTrigger(); Jass::TriggerAddAction(every, @Ev); Jass::DisableTrigger(tr);
    Jass::TriggerRegisterGameEvent(every, Jass::EVENT_GAME_WIDGET_DAMAGING); Jass::TriggerRegisterGameEvent(every, Jass::EVENT_GAME_WIDGET_DAMAGED);
    All(); Jass::EnableTrigger(tr); Jass::DisableTrigger(every);
}
void Save() { Jass::TimerStart(Jass::CreateTimer(), 0.05f, false, function() { Jass::SaveGame("widget-damage.w3z"); }); }
void Wait() {}
void Gone() { Jass::TriggerRemoveEventId(tr, Jass::EVENT_WIDGET_DAMAGING, true); I("events", Jass::TriggerCountEvents(tr)); End("damaging taken off"); Hit(tree, 1.0f, "the tree"); }
void Kill() { Hit(it, 5000.0f, "the item dies"); Hit(tree, 5000.0f, "the tree dies"); Hit(grunt, 5000.0f, "the grunt dies"); }
// (Its blow with no roll: a game loaded has another seed.)
void Fight() { Jass::BlzSetUnitDiceSides(foot, 1, 0); Jass::PauseUnit(foot, false); grunt = Jass::CreateUnit(foe, 'ogru', 100.0f, 0.0f, 90.0f); Jass::SetUnitInvulnerable(foot, true); Jass::TriggerRegisterWidgetEvent(tr, grunt, Jass::EVENT_WIDGET_DAMAGED); Jass::IssueTargetOrder(foot, "attack", grunt); End("a fight"); }
void Still() { Jass::RemoveUnit(grunt); End("its end"); }
array<CallbackFunc@> all = {@Make, @All, @Half, @Every, @Save, @Wait, @Wait, @All, @Gone, @Kill, @Fight, @Wait, @Wait, @Wait, @Wait, @Still};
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
