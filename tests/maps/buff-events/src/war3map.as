array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-buff-events.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1); boolexpr nof;
unit foot, foot2, sorc, priest, breaker, no; buff slo, blo, nob; ability noa; unit pal;
array<string> told; trigger tr;
string Name(unit u) { return u == foot ? "foot" : u == foot2 ? "foot2" : u == sorc ? "sorc" : u == priest ? "priest" : u == breaker ? "breaker" : u == no ? "none" : "?"; }
string Num(eventid e) { int i = Jass::GetHandleId(e); return "" + i; }
void Told() {
    buff b = Jass::GetTriggerBuff();
    told.insertLast(Num(Jass::GetTriggerEventId()) + " unit " + Name(Jass::GetTriggerUnit()) + " buff " + Jass::GetBuffTypeId(b) + " lv " + Jass::GetBuffLevel(b) + " owner " + Name(Jass::GetBuffOwner(b)) + " target " + Name(Jass::GetTriggerBuffTarget()) + " left " + Jass::R2SW(Jass::GetBuffRemainingDuration(b), 1, 1) + " st " + Jass::GetBuffTypeId(Jass::GetSpellTargetBuff()) + " sa " + Jass::GetAbilityTypeId(Jass::GetSpellTargetAbility()));
}
void Say(const string &in w) { for (uint i = 0; i < told.length(); i++) { text += told[i]; End(w); } told.resize(0); End(w); }
void MakeV() {
    Jass::FogMaskEnable(false); foot = Jass::CreateUnit(me, 'hfoo', 0.0f, 0.0f, 90.0f); foot2 = Jass::CreateUnit(me, 'hfoo', 150.0f, 0.0f, 90.0f);
    sorc = Jass::CreateUnit(foe, 'hsor', 300.0f, 300.0f, 270.0f); priest = Jass::CreateUnit(me, 'hmpr', -300.0f, 300.0f, 270.0f); 
    Jass::SetPlayerTechResearched(foe, 'Rhst', 2); Jass::SetPlayerTechResearched(me, 'Rhpt', 2); Jass::SetPlayerTechResearched(me, 'Rhss', 1);
    Jass::SetPlayerAlliance(me, foe, Jass::ALLIANCE_PASSIVE, true); Jass::SetPlayerAlliance(foe, me, Jass::ALLIANCE_PASSIVE, true);
    tr = Jass::CreateTrigger();
    Jass::SetUnitState(sorc, Jass::UNIT_STATE_MANA, 200.0f); Jass::SetUnitState(priest, Jass::UNIT_STATE_MANA, 200.0f);
    Jass::SetPlayerAlliance(me, foe, Jass::ALLIANCE_PASSIVE, false); Jass::SetPlayerAlliance(foe, me, Jass::ALLIANCE_PASSIVE, false);
    array<playerunitevent> p = {Jass::EVENT_PLAYER_UNIT_BUFF_RECEIVED, Jass::EVENT_PLAYER_UNIT_BUFF_REFRESHED, Jass::EVENT_PLAYER_UNIT_BUFF_ENDED, Jass::EVENT_PLAYER_UNIT_BUFF_REMOVED, Jass::EVENT_PLAYER_UNIT_BUFF_STOLEN};
    for (uint i = 0; i < p.length(); i++) Jass::TriggerRegisterPlayerUnitEvent(tr, me, p[i], nof);
    array<unitevent> u = {Jass::EVENT_UNIT_BUFF_RECEIVED, Jass::EVENT_UNIT_BUFF_REFRESHED, Jass::EVENT_UNIT_BUFF_ENDED, Jass::EVENT_UNIT_BUFF_REMOVED, Jass::EVENT_UNIT_BUFF_STOLEN};
    for (uint i = 0; i < u.length(); i++) Jass::TriggerRegisterUnitEvent(tr, foot, u[i]);
    Jass::TriggerAddAction(tr, @Told);
    End("made");
}
void AddS() { slo = Jass::UnitAddBuffById(foot, 'Bslo'); Say("added by script"); }
void EndS() { Jass::SetBuffRemainingDuration(slo, 0.1f); Say("short"); }
void Sayw() { Say("then"); }
void RemS() { slo = Jass::UnitAddBuffById(foot, 'Bblo'); Jass::RemoveBuff(slo); slo = Jass::UnitAddBuffById(foot, 'Bblo'); Jass::UnitRemoveAbility(foot, 'Bblo'); slo = Jass::UnitAddBuffById(foot, 'Bblo'); Jass::UnitRemoveBuffs(foot, true, true); Say("removed by script"); }
void Cast() { B("slow", Jass::IssueTargetOrder(sorc, "slow", foot)); End("ordered"); }
void Cast2() { Say("cast"); B("slow", Jass::IssueTargetOrder(sorc, "slow", foot)); End("ordered again"); }
void Brk() { Say("cast again"); breaker = Jass::CreateUnit(me, 'hspt', 0.0f, -300.0f, 90.0f); Jass::SetUnitState(breaker, Jass::UNIT_STATE_MANA, 200.0f); End("breaker"); }
void Steal() { B("steal", Jass::IssueTargetOrder(breaker, "spellsteal", foot)); End("ordered to steal"); }
void Disp() { Say("stolen"); Jass::UnitAddBuffById(foot, 'Bslo'); Jass::UnitAddBuffById(foot2, 'Bslo'); Say("more"); B("dispel", Jass::IssuePointOrder(priest, "dispel", 50.0f, 0.0f)); End("ordered to dispel"); }
void RemU() { Say("killed then"); Jass::UnitAddBuffById(foot2, 'Bslo'); Jass::UnitAddBuffById(foot2, 'Bblo'); Jass::RemoveUnit(foot2); Say("unit removed"); }
void Kill() { Say("dispelled"); Jass::UnitAddBuffById(foot, 'Bslo'); told.resize(0); Jass::KillUnit(foot); Say("killed"); }
void D(const string &in w, buff b) { I("type", Jass::GetBuffTypeId(b)); I("lv", Jass::GetBuffLevel(b)); R("left", Jass::GetBuffRemainingDuration(b)); B("disp", Jass::IsBuffDispellable(b)); unit u = Jass::GetBuffOwner(b); B("foot's", u == foot); B("pal's", u == pal); B("nobody's", u == no); End(w); ability o = Jass::GetBuffOwningAbility(b); B("no ab", o == noa); I("ab", Jass::GetAbilityTypeId(o)); End("ab of " + w); }
void Str() { T("was", Jass::GetBuffStringField(slo, Jass::BUFF_SF_TOOLTIP_NORMAL)); B("set", Jass::SetBuffStringField(slo, Jass::BUFF_SF_TOOLTIP_NORMAL, "one")); T("its", Jass::GetBuffStringField(slo, Jass::BUFF_SF_TOOLTIP_NORMAL)); T("type's", Jass::GetBuffBaseStringFieldById('Bslo', Jass::BUFF_SF_TOOLTIP_NORMAL)); buff x = Jass::UnitAddBuffById(pal, 'Bslo'); T("another's", Jass::GetBuffStringField(x, Jass::BUFF_SF_TOOLTIP_NORMAL)); B("other", Jass::SetBuffStringField(slo, Jass::ABILITY_SF_NAME, "two")); T("name", Jass::GetBuffStringField(slo, Jass::ABILITY_SF_NAME)); End("string"); }
void Dis() { D("before", slo); Jass::SetBuffDispellable(slo, false); D("not", slo); Jass::UnitRemoveBuffs(foot, true, true); I("left", Jass::CountUnitBuffs(foot)); End("removed"); }
void DisY() { Jass::SetBuffDispellable(slo, true); D("yes", slo); Jass::UnitRemoveBuffs(foot, true, true); I("left", Jass::CountUnitBuffs(foot)); End("removed 2"); }
void Own() { Jass::SetBuffOwner(blo, pal); D("owner set", blo); I("foot's", Jass::CountUnitBuffs(foot)); I("pal's", Jass::CountUnitBuffs(pal)); End("counts"); }
void OwnAb() { ability x = Jass::GetUnitAbility(pal, 'AHhb'); if (x == noa) { Jass::UnitAddAbility(pal, 'Aslo'); x = Jass::GetUnitAbility(pal, 'Aslo'); } Jass::SetBuffOwningAbility(slo, x); D("ab set", slo); }
void Cpy() { Jass::SetBuffLevel(blo, 2); Jass::SetBuffRemainingDuration(blo, 7.0f); buff x = Jass::CopyBuff(blo); B("none", x == nob); B("same", x == blo); D("copy", x); B("put", Jass::UnitAddBuff(pal, x)); D("copy put", x); }
void CpyS() { buff x = Jass::UnitAddBuffById(pal, 'BUsl'); D("to", x); Jass::CopyBuffStats(x, blo); D("stats", x); Jass::CopyBuffStats(x, nob); End("from none"); }
void OutB() { B("b", Jass::GetTriggerBuff() == nob); B("t", Jass::GetTriggerBuffTarget() == no); B("sb", Jass::GetSpellTargetBuff() == nob); B("sa", Jass::GetSpellTargetAbility() == noa); End("out"); }
void Nul() { D("null", nob); }
void NulS() { Jass::SetBuffDispellable(nob, true); Jass::SetBuffOwner(nob, foot); Jass::SetBuffOwner(slo, no); B("c", Jass::CopyBuff(nob) == nob); Jass::CopyBuffStats(nob, slo); Jass::SetBuffOwningAbility(slo, noa); End("null set"); }
void MakeB() { foot = Jass::CreateUnit(me, 'hfoo', -700.0f, -500.0f, 90.0f); pal = Jass::CreateUnit(me, 'Hpal', -500.0f, -500.0f, 90.0f); slo = Jass::UnitAddBuffById(foot, 'Bslo'); blo = Jass::UnitAddBuffById(foot, 'Bblo'); D("slow", slo); D("lust", blo); }
void Dup() { B("dup", Jass::IsBuffBarRenderDuplicates()); Jass::SetBuffBarRenderDuplicates(true); B("dup", Jass::IsBuffBarRenderDuplicates()); End("bar"); }
// What a save has to keep.
buff kept, other;
void KeepB() {
    Jass::RemoveUnit(sorc); Jass::RemoveUnit(breaker); Jass::RemoveUnit(priest); foot = Jass::CreateUnit(me, 'hfoo', 0.0f, 0.0f, 90.0f); foot2 = Jass::CreateUnit(me, 'hfoo', 200.0f, 0.0f, 90.0f); Jass::TriggerRegisterUnitEvent(tr, foot, Jass::EVENT_UNIT_BUFF_REMOVED);
    kept = Jass::UnitAddBuffById(foot, 'Bslo'); other = Jass::UnitAddBuffById(foot, 'Bblo'); Jass::SetBuffDispellable(kept, false); Jass::SetBuffStringField(kept, Jass::BUFF_SF_TOOLTIP_NORMAL, "kept"); Jass::UnitAddAbility(pal, 'Aslo'); Jass::SetBuffOwningAbility(kept, Jass::GetUnitAbility(pal, 'Aslo')); Jass::SetBuffOwner(other, foot2); Say("keep"); D("kept", kept); D("other", other);
}
void LaterB() { D("later", kept); D("later other", other); T("its", Jass::GetBuffStringField(kept, Jass::BUFF_SF_TOOLTIP_NORMAL)); T("type's", Jass::GetBuffBaseStringFieldById('Bslo', Jass::BUFF_SF_TOOLTIP_NORMAL)); B("dup", Jass::IsBuffBarRenderDuplicates()); Jass::UnitRemoveBuffs(foot, true, true); Jass::UnitRemoveBuffs(foot2, true, true); I("left", Jass::CountUnitBuffs(foot)); I("left", Jass::CountUnitBuffs(foot2)); End("later removed"); Say("later told"); Jass::SetBuffOwner(kept, foot2); Say("moved later"); Jass::UnitAddBuffById(foot, 'Bblo'); Say("added later"); }
void LaterB2() { Jass::RemoveBuff(kept); Jass::UnitRemoveBuffs(foot, true, true); Say("ended later"); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("buff-events.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@MakeB, @Str, @Dis, @DisY, @MakeB, @Own, @OwnAb, @MakeB, @Cpy, @CpyS, @OutB, @Nul, @NulS, @Dup, @MakeV, @AddS, @EndS, @Wait, @Sayw, @RemS, @Cast, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Cast2, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Brk, @Steal, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Disp, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Kill, @Wait, @Wait, @Sayw, @RemU, @Wait, @Sayw, @KeepB, @Wait, @Saved, @Wait, @LaterB, @Wait, @LaterB2};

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
