array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-order-handles.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1);
unit foot, pal, enemy, no; item it, noit; destructable tree, notree; orderhandle non; widget now; location noloc; handlelist li; int seen = 0;
void Make() {
    Jass::FogMaskEnable(false); Jass::FogEnable(false);
    foot = Jass::CreateUnit(me, 'hpea', 0.0f, 0.0f, 90.0f); pal = Jass::CreateUnit(me, 'Hpal', 300.0f, 0.0f, 90.0f); enemy = Jass::CreateUnit(foe, 'hfoo', 900.0f, 300.0f, 0.0f); Jass::PauseUnit(enemy, true);
    it = Jass::CreateItem('ratf', -900.0f, 0.0f); tree = Jass::CreateDestructable('LTlt', -1200.0f, 0.0f, 0.0f, 1.0f, 0);
}
void O(const string &in w, orderhandle o) { B("is", o != non); I("id", Jass::OrderGetId(o)); R("sx", Jass::OrderGetSourceX(o)); R("sy", Jass::OrderGetSourceY(o)); R("tx", Jass::OrderGetTargetX(o)); R("ty", Jass::OrderGetTargetY(o)); End(w);
  widget t = Jass::OrderGetTarget(o); B("any", t != now); B("tree", Jass::OrderGetTargetDestructable(o) == tree); B("item", Jass::OrderGetTargetItem(o) == it); B("unit", Jass::OrderGetTargetUnit(o) == enemy); B("nounit", Jass::OrderGetTargetUnit(o) == no); B("next", Jass::OrderGetNext(o) != non); End(w + " target"); }
void Queue() { Jass::IssuePointOrder(foot, "move", 2000.0f, 0.0f); Jass::BlzQueuePointOrderById(foot, 851990, 100.0f, 700.0f); Jass::BlzQueueTargetOrderById(foot, 851983, enemy); Jass::BlzQueueTargetOrderById(foot, 851971, it); Jass::BlzQueueTargetOrderById(foot, 852018, tree); Jass::BlzQueuePointOrderById(foot, 851986, -300.0f, 300.0f); Jass::BlzQueueImmediateOrderById(foot, 851993); I("n", Jass::BlzGetUnitOrderCount(foot)); End("queue"); }
void Each() { for (int k = 0; k < 5; k++) O("at " + k, Jass::GetUnitOrderByIndex(foot, k)); }
void Ends() { B("null", Jass::GetUnitOrderByIndex(no, 0) != non); B("idle", Jass::GetUnitOrderByIndex(pal, 0) != non); End("ends"); }
void NullA() { I("id", Jass::OrderGetId(non)); End("null id"); B("next", Jass::OrderGetNext(non) != non); End("null next"); R("x", Jass::OrderGetTargetX(non)); R("sx", Jass::OrderGetSourceX(non)); End("null x"); B("none", Jass::OrderGetTargetLoc(non) == noloc); End("null loc"); B("unit", Jass::OrderGetTargetUnit(non) == no); End("null unit"); B("any", Jass::OrderGetTarget(non) == now); End("null target"); }
void ById() { for (int k = 0; k < 2; k++) { orderhandle o = Jass::GetUnitOrderByOrderId(foot, 851986, k); B("is", o != non); if (o != non) O("move " + k, o); } B("none", Jass::GetUnitOrderByOrderId(foot, 852055, 0) != non); End("none id"); orderhandle a = Jass::GetUnitOrderByIndex(foot, 0); orderhandle b = Jass::GetUnitOrderByIndex(foot, 0); B("same", a == b); B("next", Jass::OrderGetNext(a) == Jass::GetUnitOrderByIndex(foot, 1)); B("id0", Jass::GetUnitOrderByOrderId(foot, 0, 0) != non); End("same"); }
void Locs() { orderhandle o = Jass::GetUnitOrderByIndex(foot, 1); location s = Jass::OrderGetSourceLoc(o); location t = Jass::OrderGetTargetLoc(o); R("sx", Jass::GetLocationX(s)); R("sy", Jass::GetLocationY(s)); R("tx", Jass::GetLocationX(t)); R("ty", Jass::GetLocationY(t)); End("locs"); }
boolexpr nof;
void Lists() { li = Jass::HandleListCreate(); Jass::HandleListEnumUnitOrders(li, foot, nof); I("n", Jass::HandleListGetOrderCount(li)); for (int k = 0; k < 8; k++) I("" + k, Jass::OrderGetId(Jass::HandleListGetOrderByIndex(li, k))); End("list"); handlelist l2 = Jass::HandleListCreate(); Jass::HandleListEnumUnitOrders(l2, no, nof); I("n", Jass::HandleListGetOrderCount(l2)); End("list null"); }
void Filter() { handlelist l = Jass::HandleListCreate(); Jass::HandleListEnumUnitOrders(l, foot, Jass::Filter(function() { I("f", Jass::OrderGetId(Jass::HandleListGetFilterOrder())); return Jass::OrderGetId(Jass::HandleListGetFilterOrder()) == 851986; })); I("n", Jass::HandleListGetOrderCount(l)); Jass::HandleListForEach(l, function() { I("e", Jass::OrderGetId(Jass::HandleListGetEnumOrder())); }); End("filter"); }
trigger tr;
void Event() { tr = Jass::CreateTrigger(); Jass::TriggerRegisterUnitEvent(tr, pal, Jass::EVENT_UNIT_ISSUED_ORDER); Jass::TriggerRegisterUnitEvent(tr, pal, Jass::EVENT_UNIT_ISSUED_POINT_ORDER); Jass::TriggerRegisterUnitEvent(tr, pal, Jass::EVENT_UNIT_ISSUED_TARGET_ORDER); Jass::TriggerAddAction(tr, function() { seen++; orderhandle o = Jass::GetTriggerOrder(); B("event " + Jass::GetIssuedOrderId(), o != non); End("an event"); if (o != non) O("event", o); }); Jass::IssuePointOrder(pal, "move", 600.0f, 600.0f); Jass::IssueTargetOrder(pal, "attack", enemy); Jass::IssueImmediateOrder(pal, "stop"); I("seen", seen); End("event"); B("outside", Jass::GetTriggerOrder() != non); End("outside"); }
orderhandle kept;
void Keep() { kept = Jass::GetUnitOrderByIndex(foot, 1); O("kept", kept); Jass::IssueImmediateOrder(foot, "stop"); O("kept, gone", kept); }
void Later() { O("kept later", kept); }
unit hero, mage, hurt; ability hb, ds, ff, inv, abnull, atk; 
void MakeSpells() { hero = Jass::CreateUnit(me, 'Hpal', 0.0f, -900.0f, 90.0f); mage = Jass::CreateUnit(me, 'hsor', 300.0f, -900.0f, 90.0f); hurt = Jass::CreateUnit(me, 'hfoo', 100.0f, -700.0f, 90.0f); Jass::SetHeroLevel(hero, 6, false); Jass::SelectHeroSkill(hero, 'AHhb'); Jass::SelectHeroSkill(hero, 'AHds'); Jass::SelectHeroSkill(hero, 'AHad'); Jass::SetWidgetLife(hurt, 100.0f);
  hb = Jass::BlzGetUnitAbility(hero, 'AHhb'); ds = Jass::BlzGetUnitAbility(hero, 'AHds'); ff = Jass::BlzGetUnitAbility(hero, 'AHad'); inv = Jass::BlzGetUnitAbility(hero, 'AInv'); atk = Jass::BlzGetUnitAbility(hero, 'Aatk'); }
void A(const string &in w, ability a) { I("id", Jass::GetAbilityOrderId(a)); B("on", Jass::IsAbilityOrderEnabled(a)); End(w); }
void Spells() { A("holybolt", hb); A("shield", ds); A("slow", Jass::BlzGetUnitAbility(mage, 'Aslo')); A("polymorph", Jass::BlzGetUnitAbility(mage, 'Aply')); A("invisibility", Jass::BlzGetUnitAbility(mage, 'Aivs')); }
void Null() { A("null", abnull); }
void Aura() { A("aura", ff); }
void Try(const string &in w, int order) { Jass::UnitResetCooldown(hero); Jass::SetUnitState(hero, Jass::UNIT_STATE_MANA, 200.0f); B("order", Jass::IssueTargetOrderById(hero, order, hurt)); I("now", Jass::GetUnitCurrentOrder(hero)); Jass::IssueImmediateOrder(hero, "stop"); End(w); }
void Off() { Try("before", 852092); Jass::SetAbilityOrderEnabled(hb, false); A("off", hb); Try("off order", 852092); Jass::SetAbilityOrderEnabled(hb, false); Jass::SetAbilityOrderEnabled(hb, true); A("on", hb); Try("on order", 852092); Jass::SetAbilityOrderEnabled(hb, true); A("on twice", hb); Jass::SetAbilityOrderEnabled(hb, false); A("off after on twice", hb); Jass::SetAbilityOrderEnabled(hb, true); }
void Another() { Jass::SetAbilityOrderId(hb, 852095); A("set", hb); Try("new", 852095); Try("old", 852092); Jass::ResetAbilityOrder(hb); A("reset", hb); Try("reset new", 852095); Try("reset old", 852092); }
void Same() { Jass::SetAbilityOrderId(hb, 852090); A("same as shield", hb); Try("the shield's", 852090); Jass::SetAbilityOrderId(hb, 0); A("zero", hb); Try("zero old", 852092); Jass::ResetAbilityOrder(hb); A("reset 2", hb); }
void Cast() { Jass::SetAbilityOrderId(hb, 852095); Jass::SetWidgetLife(hurt, 100.0f); Jass::SetUnitState(hero, Jass::UNIT_STATE_MANA, 200.0f); B("order", Jass::IssueTargetOrderById(hero, 852095, hurt)); End("cast"); }
void Casted() { R("life", Jass::GetWidgetLife(hurt)); I("now", Jass::GetUnitCurrentOrder(hero)); I("id", Jass::GetAbilityOrderId(hb)); End("cast then"); }
// Of other kinds: to a place, at once, with one that turns it off, by its data.
array<int> kinds = {'AHbz', 'AOwk', 'AEim', 'AHwe', 'ANcl', 'AInv', 'AHad', 'Aatk', 'Amov', 'AHtb'};
bool Give(int order) { Jass::UnitResetCooldown(mage); Jass::SetUnitState(mage, Jass::UNIT_STATE_MANA, 200.0f); bool given = Jass::IssueImmediateOrderById(mage, order) || Jass::IssuePointOrderById(mage, order, 400.0f, -600.0f) || Jass::IssueTargetOrderById(mage, order, hurt); Jass::IssueImmediateOrder(mage, "stop"); return given; }
void Kinds() { for (uint i = 0; i < kinds.length(); i++) { if (kinds[i] != 'Aatk' && kinds[i] != 'Amov') Jass::UnitAddAbility(mage, kinds[i]); ability b = Jass::BlzGetUnitAbility(mage, kinds[i]); int was = Jass::GetAbilityOrderId(b); I("id", was); B("on", Jass::IsAbilityOrderEnabled(b)); if (was != 0) { Jass::SetAbilityOrderEnabled(b, false); B("off", Give(was)); Jass::SetAbilityOrderEnabled(b, true); Jass::SetAbilityOrderId(b, 852700 + i); B("another", Give(852700 + i)); B("its", Give(was)); Jass::ResetAbilityOrder(b); B("reset", Give(was)); } End("kind " + Jass::Id2String(kinds[i])); } }
// What a save has to keep: a handle of an order, another order, one off.
void Kept() { Queue(); kept = Jass::GetUnitOrderByIndex(foot, 1); Jass::SetAbilityOrderId(hb, 852095); Jass::SetAbilityOrderEnabled(ds, false); Jass::SetAbilityOrderEnabled(ds, false); Again(); }
void Again() { O("kept", kept); Each(); A("holybolt kept", hb); A("shield kept", ds); Try("new kept", 852095); Try("old kept", 852092); Try("shield's kept", 852090); Jass::SetAbilityOrderEnabled(ds, true); A("shield once", ds); Jass::SetAbilityOrderEnabled(ds, false); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("order-handles.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Make, @MakeSpells, @Wait, @Queue, @Each, @ById, @Locs, @Lists, @Filter, @Ends, @NullA, @Event, @Keep, @Wait, @Later, @Spells, @Off, @Another, @Same, @Kinds, @Cast, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Casted, @Null, @Kept, @Saved, @Wait, @Wait, @Wait, @Again};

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
