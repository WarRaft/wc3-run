array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-unit-events.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1); boolexpr nob; unit nou; ability noa; trigger tr;
unit pal, foot, mk, bm, grunt; widget now;
string N(unit u) { return u == nou ? "none" : u == pal ? "pal" : u == foot ? "foot" : u == mk ? "mk" : u == bm ? "bm" : u == grunt ? "grunt" : Jass::GetUnitName(u); }
string Ab(ability a) { return a == noa ? "none" : "" + Jass::GetAbilityTypeId(a); }
void Ev() { I("ev", Jass::GetHandleId(Jass::GetTriggerEventId())); T("u", N(Jass::GetTriggerUnit())); T("ab", Ab(Jass::GetTriggerAbility())); I("lv", Jass::GetTriggerAbilityPreviousLevel()); T("tg", N(Jass::GetEventTargetUnit())); B("owner", Jass::GetTriggerPlayer() == me); End("  told"); }
void Hear() { tr = Jass::CreateTrigger(); array<playerunitevent> p = {Jass::EVENT_PLAYER_UNIT_ACQUIRED_TARGET, Jass::EVENT_PLAYER_UNIT_TARGET_IN_RANGE, Jass::EVENT_PLAYER_UNIT_ATTACK_FINISHED, Jass::EVENT_PLAYER_UNIT_DECAY_FINISHED, Jass::EVENT_PLAYER_UNIT_REINCARNATION_START, Jass::EVENT_PLAYER_UNIT_REINCARNATION_END, Jass::EVENT_PLAYER_UNIT_REVIVED, Jass::EVENT_PLAYER_UNIT_ABILITY_ADDED, Jass::EVENT_PLAYER_UNIT_ABILITY_REMOVED, Jass::EVENT_PLAYER_UNIT_ABILITY_AUTOCAST_ON, Jass::EVENT_PLAYER_UNIT_ABILITY_AUTOCAST_OFF, Jass::EVENT_PLAYER_UNIT_ABILITY_LEVEL_CHANGED, Jass::EVENT_PLAYER_UNIT_ABILITY_COOLDOWN_FINISHED}; for (uint k = 0; k < p.length(); k++) { event e = Jass::TriggerRegisterPlayerUnitEvent(tr, me, p[k], nob); } Jass::TriggerAddAction(tr, @Ev); I("ev", Jass::TriggerCountEvents(tr)); End("hear"); }
void HearU() { array<unitevent> u = {Jass::EVENT_UNIT_ATTACK_FINISHED, Jass::EVENT_UNIT_DECAY_FINISHED, Jass::EVENT_UNIT_REINCARNATION_START, Jass::EVENT_UNIT_REINCARNATION_END, Jass::EVENT_UNIT_REVIVED, Jass::EVENT_UNIT_ABILITY_ADDED, Jass::EVENT_UNIT_ABILITY_REMOVED, Jass::EVENT_UNIT_ABILITY_AUTOCAST_ON, Jass::EVENT_UNIT_ABILITY_AUTOCAST_OFF, Jass::EVENT_UNIT_ABILITY_LEVEL_CHANGED, Jass::EVENT_UNIT_ABILITY_COOLDOWN_FINISHED}; for (uint k = 0; k < u.length(); k++) Jass::TriggerRegisterUnitEvent(tr, bm, u[k]); Jass::TriggerRegisterUnitEvent(tr, bm, Jass::EVENT_UNIT_ACQUIRED_TARGET); End("hear the unit"); }
void Make() { bm = Jass::CreateUnit(me, 'Obla', 0.0f, 0.0f, 90.0f); Hear(); HearU(); Jass::SetHeroLevel(bm, 10, false); Jass::SetUnitState(bm, Jass::UNIT_STATE_MANA, 1000.0f); }
void Abs() { Jass::UnitAddAbility(bm, 'Aslo'); End("added"); Jass::SetUnitAbilityLevel(bm, 'Aslo', 1); End("same level"); Jass::IssueImmediateOrder(bm, "slowon"); End("auto on"); Jass::IssueImmediateOrder(bm, "slowoff"); End("auto off"); Jass::UnitRemoveAbility(bm, 'Aslo'); End("removed"); }
void Lvl() { Jass::SelectHeroSkill(bm, 'AOwk'); End("learnt"); Jass::SelectHeroSkill(bm, 'AOwk'); End("learnt 2"); Jass::SetUnitAbilityLevel(bm, 'AOwk', 1); End("level 1"); Jass::IncUnitAbilityLevel(bm, 'AOwk'); End("inc"); Jass::DecUnitAbilityLevel(bm, 'AOwk'); End("dec"); }
void Cast() { Jass::IssueImmediateOrder(bm, "windwalk"); End("cast"); Jass::BlzEndUnitAbilityCooldown(bm, 'AOwk'); End("cooldown ended"); Jass::UnitRemoveAbility(bm, 'BOwk'); Jass::BlzSetUnitAbilityCooldown(bm, 'AOwk', 1, 0.5f); Jass::IssueImmediateOrder(bm, "windwalk"); }
void Cast2() { End("cast again"); }
void Itm() { Jass::UnitAddItemById(bm, 'phea'); End("item taken"); Jass::UnitRemoveItemFromSlot(bm, 0); End("item left"); }
unit priest;
void Auto() { priest = Jass::CreateUnit(me, 'hmpr', -400.0f, 0.0f, 90.0f); End("priest"); Jass::IssueImmediateOrder(priest, "healoff"); End("heal off"); Jass::IssueImmediateOrder(priest, "healoff"); End("heal off again"); Jass::IssueImmediateOrder(priest, "healon"); End("heal on"); Jass::RemoveUnit(priest); End("priest removed"); }
// An action that waits has the event's still.
trigger tw;
void Late() { Jass::TriggerSleepAction(0.1f); I("id", Jass::GetHandleId(Jass::GetTriggerEventId())); T("ab", Ab(Jass::GetTriggerAbility())); I("lv", Jass::GetTriggerAbilityPreviousLevel()); End("  after a wait"); }
void Waits() { tw = Jass::CreateTrigger(); Jass::TriggerRegisterPlayerUnitEvent(tw, me, Jass::ConvertPlayerUnitEvent(507), nob); Jass::TriggerAddAction(tw, @Late); Jass::SetUnitAbilityLevel(bm, 'AOwk', 3); Jass::SetUnitAbilityLevel(bm, 'AOwk', 2); End("waiting"); }
void WaitsEnd() { Jass::DestroyTrigger(tw); }
// Another trigger's told within the event.
void Save() { Jass::TimerStart(Jass::CreateTimer(), 0.05f, false, function() { Jass::SaveGame("unit-events.w3z"); }); }
void Still() { Jass::SetUnitAbilityLevel(bm, 'AOwk', 1); End("level after"); I("ev", Jass::TriggerCountEvents(tr)); End("events after"); Jass::TriggerRemoveEventId(tr, Jass::ConvertPlayerUnitEvent(507), true); Jass::SetUnitAbilityLevel(bm, 'AOwk', 2); I("ev", Jass::TriggerCountEvents(tr)); End("without the player's"); }
void Foe() { grunt = Jass::CreateUnit(foe, 'ogru', 150.0f, 0.0f, 90.0f); Jass::SetWidgetLife(grunt, 5000.0f); Jass::IssueTargetOrder(bm, "attack", grunt); End("attacks"); }
void Die() { Jass::RemoveUnit(grunt); Jass::SelectHeroSkill(bm, 'AOwk'); Jass::UnitAddAbility(bm, 'AOre'); End("ankh"); Jass::KillUnit(bm); End("killed"); }
void Rev() { foot = Jass::CreateUnit(me, 'Hpal', 400.0f, 400.0f, 90.0f); Jass::KillUnit(foot); End("pal killed"); }
void Rev2() { Jass::ReviveHero(foot, 300.0f, 300.0f, false); End("pal revived"); }
void Rev3() { mk = Jass::CreateUnit(me, 'hfoo', 600.0f, 400.0f, 90.0f); Jass::KillUnit(mk); End("footman killed"); B("rev", Jass::ReviveUnit(mk, 600.0f, 400.0f)); End("footman revived"); }
void Dec() { mk = Jass::CreateUnit(me, 'hfoo', 600.0f, 400.0f, 90.0f); Jass::SetUnitExploded(mk, false); Jass::KillUnit(mk); Jass::UnitSuspendDecay(mk, false); End("for decay"); }
void Gone() { Jass::RemoveUnit(foot); foot = nou; End("removed"); }
void Rot() { Jass::KillUnit(Jass::CreateUnit(me, 'hfoo', 800.0f, 400.0f, 90.0f)); End("to rot"); }
void Wait() {}
array<CallbackFunc@> all = {@Make, @Abs, @Lvl, @Waits, @Wait, @WaitsEnd, @Cast, @Cast2, @Wait, @Wait, @Wait, @Itm, @Auto, @Save, @Wait, @Wait, @Still, @Foe, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Die, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Rev, @Rev2, @Rev3, @Gone, @Rot, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait};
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
