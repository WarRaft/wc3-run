array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-abilities.txt"); }
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
const string ABC = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
string C(int id) { if (id == 0) return "0"; string s; for (int i = 24; i >= 0; i -= 8) { int c = (id >> i) & 255; s += c < 32 || c > 126 ? "." : ABC.substr(c - 32, 1); } return s; }
string Y(bool b) { return b ? "1" : "0"; }
string F(float r) { return Jass::R2SW(r, 1, 2); }
player me = Jass::Player(0); player foe = Jass::Player(1); ability noa = nil; unit nou = nil; widget now = nil;
unit U(player p, int id, float x, float y) { return Jass::CreateUnit(p, id, x, y, 270.0f); }
string O(unit u) { return u == nou ? "none" : Jass::GetUnitName(u); }
string A(ability a) { if (a == noa) return "nil"; return C(Jass::GetAbilityTypeId(a)) + "/" + C(Jass::GetAbilityBaseTypeId(a)) + " lv" + Jass::GetAbilityLevel(a) + " of " + O(Jass::GetAbilityOwner(a)) + " seen" + Y(Jass::IsAbilityVisible(a)) + " on" + Y(Jass::IsAbilityEnabled(a)) + " cd" + F(Jass::GetAbilityCooldown(a)) + " left" + F(Jass::GetAbilityRemainingCooldown(a)); }
unit Hero(int id, float x, float y) { unit h = U(me, id, x, y); Jass::SetHeroLevel(h, 10, false); Jass::SetUnitState(h, Jass::UNIT_STATE_MANA, 1000.0f); return h; }
void Wait() {}

// Whether it's UjAPI's own: what makes it crash isn't asked of it.
bool its = false;
unit foot, other, mk, grunt, shielded, far; ability made, bolt, copied, book, inbook, clap, bliz, ranged; trigger tr; item ring; ability rings;
unit Still(player p, int id, float x, float y) { unit u = U(p, id, x, y); Jass::PauseUnit(u, true); Jass::SetUnitMaxLife(u, 5000); Jass::SetWidgetLife(u, 4000); return u; }
void Mk() { Jass::FogMaskEnable(false); Jass::FogEnable(false); foot = U(me, 'hfoo', 0, 600); other = U(me, 'hmpr', 200, 600); mk = Hero('Hmkg', 0, 0); Jass::SelectHeroSkill(mk, 'AHtb'); Jass::SelectHeroSkill(mk, 'AHtb'); bolt = Jass::GetUnitAbility(mk, 'AHtb'); grunt = Still(foe, 'ogru', 300, 0); far = Still(foe, 'ogru', 0, -1500); ring = Jass::CreateItem('rin1', 0, 0);
  Jass::SetUnitState(mk, Jass::UNIT_STATE_MANA, 0); its = Jass::IsAbilityUsable(bolt); Jass::SetUnitState(mk, Jass::UNIT_STATE_MANA, 1000); Jass::PauseUnit(mk, true); }
void Create() { array<int> ids = {'AHbz', 'Aslo', 'AEev', 'ACcr', 'AHad', 'AIs6', 'AInv', 'Aspb', 0, 'XXXX', 'Bslo'}; for (uint i = 0; i < ids.length(); i++) { T("is", A(Jass::CreateAbility(ids[i]))); End("new " + C(ids[i])); } }
void Given() { made = Jass::CreateAbility('ACtc'); Jass::SetAbilityOwner(made, foot); T("is", A(made)); B("same", Jass::GetUnitAbility(foot, 'ACtc') == made); End("given"); Jass::SetAbilityOwner(made, other); T("is", A(made)); I("first", Jass::GetUnitAbilityLevel(foot, 'ACtc')); I("second", Jass::GetUnitAbilityLevel(other, 'ACtc')); End("moved"); Jass::SetAbilityOwner(made, nil); T("is", A(made)); I("second", Jass::GetUnitAbilityLevel(other, 'ACtc')); End("to none");
  I("level", Jass::SetAbilityLevel(made, 2)); Jass::SetAbilityOwner(made, foot); T("is", A(made)); End("given again"); ability au = Jass::CreateAbility('AIs6'); int was = Jass::GetHeroStr(mk, true); Jass::SetAbilityOwner(au, mk); I("str", Jass::GetHeroStr(mk, true) - was); Jass::SetAbilityOwner(au, nil); I("after", Jass::GetHeroStr(mk, true) - was); End("a bonus"); }
void Off() { ability a = Jass::CreateAbility('AHbz'); Jass::SetAbilityEnabled(a, false); T("is", A(a)); Jass::SetAbilityOwner(a, mk); T("on", A(a)); Jass::SetAbilityEnabled(a, true); T("enabled", A(a)); Jass::RemoveAbility(a); End("disabled on none"); }
void Copy() { Jass::SetAbilityCooldown(bolt, 33); Jass::StartAbilityCooldown(bolt, 5); copied = Jass::CopyAbility(bolt); T("is", A(copied)); B("same", copied == bolt); Jass::SetAbilityOwner(copied, other); T("on", A(copied)); End("copy"); ability d = Jass::UnitAddAbilityEx(foot, 'AHtb', true); Jass::CopyAbilityStats(d, bolt); T("is", A(d)); End("stats"); ability e = Jass::UnitAddAbilityEx(foot, 'Aslo', true); Jass::CopyAbilityStats(e, bolt); T("is", A(e)); End("another's stats"); T("nil", A(Jass::CopyAbility(nil))); End("copy nil"); Jass::SetAbilityRemainingCooldown(bolt, 0); }
void Items() { Jass::UnitAddItem(mk, ring); rings = Jass::CreateAbility('AIs6'); int was = Jass::GetHeroStr(mk, true); B("add", Jass::ItemAddAbility(ring, rings)); T("is", A(rings)); I("str", Jass::GetHeroStr(mk, true) - was); B("its", Jass::GetAbilityOwningItem(rings) == ring); End("an item's"); Jass::UnitRemoveItem(mk, ring); I("str", Jass::GetHeroStr(mk, true) - was); T("is", A(rings)); End("dropped"); }
void One(int id) { ability a = Jass::GetUnitAbility(mk, id); if (a == noa) a = Jass::UnitAddAbilityEx(mk, id, true); string s; for (int i = 0; i < 7; i++) if (i != 4) s += Y(Jass::IsAbilityType(a, Jass::ConvertAbilityType(i))); T("kinds", s); B("passive", Jass::IsAbilityPassive(a)); B("usable", Jass::IsAbilityUsable(a)); B("auto", Jass::IsAbilityAutocastEnabled(a)); if (Jass::IsAbilityType(a, Jass::ABILITY_TYPE_MAGICAL)) { R("point", Jass::GetAbilityCastPoint(a)); R("back", Jass::GetAbilityBackswing(a)); } End("of " + C(id)); if (id != 'AHtb') Jass::UnitRemoveAbility(mk, id); }
void Kinds() { Jass::PauseUnit(mk, false); array<int> ids = {'AHbz', 'AHwe', 'AHab', 'AHtb', 'AHhb', 'AEev', 'Aslo', 'Aroc', 'Adef', 'AHfa', 'AOwk', 'Ahar', 'AIs6'}; for (uint i = 0; i < ids.length(); i++) One(ids[i]); }
void Usable() { ability a = bolt; B("now", Jass::IsAbilityUsable(a)); Jass::SetUnitState(mk, Jass::UNIT_STATE_MANA, 0); B("no mana", Jass::IsAbilityUsable(a)); Jass::SetUnitState(mk, Jass::UNIT_STATE_MANA, 1000); Jass::StartAbilityCooldown(a, 5); B("cooling", Jass::IsAbilityUsable(a)); Jass::SetAbilityRemainingCooldown(a, 0); Jass::SetAbilityEnabled(a, false); B("off", Jass::IsAbilityUsable(a)); Jass::SetAbilityEnabled(a, true); Jass::PauseUnit(mk, true); B("paused", Jass::IsAbilityUsable(a)); Jass::PauseUnit(mk, false); Jass::SetUnitStunned(mk, true); B("stunned", Jass::IsAbilityUsable(a)); Jass::SetUnitStunned(mk, false); B("fine", Jass::IsAbilityUsable(a)); End("usable"); }
void Auto() { ability a = Jass::UnitAddAbilityEx(mk, 'Aslo', true); Jass::IssueImmediateOrder(mk, "slowon"); B("on", Jass::IsAbilityAutocastEnabled(a)); Jass::IssueImmediateOrder(mk, "slowoff"); B("off", Jass::IsAbilityAutocastEnabled(a)); Jass::UnitRemoveAbility(mk, 'Aslo'); End("autocast"); }
void Points() { Jass::SetAbilityCastPoint(bolt, 1.5f); Jass::SetAbilityBackswing(bolt, 2.5f); R("point", Jass::GetAbilityCastPoint(bolt)); R("back", Jass::GetAbilityBackswing(bolt)); R("field", Jass::GetAbilityRealLevelField(bolt, Jass::ABILITY_RLF_CAST_POINT, 0)); R("field", Jass::GetAbilityRealLevelField(bolt, Jass::ABILITY_RLF_CAST_BACK_SWING, 1)); B("set", Jass::SetAbilityRealLevelField(bolt, Jass::ABILITY_RLF_CAST_POINT, 0, 0.75f)); R("by it", Jass::GetAbilityCastPoint(bolt)); R("null", Jass::GetAbilityCastPoint(nil)); End("points"); }
// An order's cast point as set: 0.75 from the order to the mana's going.
int begun = -1;
void Order() { begun = step; B("order", Jass::IssueTargetOrder(mk, "thunderbolt", grunt)); End("order"); }
void Cost() { R("cooling", Jass::GetAbilityRemainingCooldown(bolt)); End("after " + (step - begun)); }
void Passive() { Jass::IssueImmediateOrder(mk, "stop"); Jass::SetAbilityRemainingCooldown(bolt, 0); Jass::SetAbilityPassive(bolt, true); B("passive", Jass::IsAbilityPassive(bolt)); B("order", Jass::IssueTargetOrder(mk, "thunderbolt", grunt)); Jass::SetAbilityPassive(bolt, false); B("passive", Jass::IsAbilityPassive(bolt)); if (!its) B("order", Jass::IssueTargetOrder(mk, "thunderbolt", grunt)); Jass::IssueImmediateOrder(mk, "stop"); End("passive"); Jass::PauseUnit(mk, true); }
array<widget> ws; array<string> ns;
void Ad(const string &in n, widget w) { ws.insertLast(w); ns.insertLast(n); }
void Widgets() { Ad("self", mk); Ad("foot", foot); Ad("grunt", grunt); Ad("farm", U(me, 'hhou', 500, 900)); Ad("foefarm", U(foe, 'hhou', 800, 900)); Ad("griffon", Still(foe, 'hgry', 100, 300)); unit d = U(foe, 'ogru', -300, 0); Jass::KillUnit(d); Ad("dead", d); unit v = Still(foe, 'ogru', -200, 200); Jass::SetUnitInvulnerable(v, true); Ad("invul", v); Ad("hero", Still(foe, 'Obla', -300, -300)); Ad("item", ring); Ad("barrel", Jass::CreateDestructable('LTbr', 200, 1200, 0, 1, 0)); Ad("mech", Still(foe, 'hmtm', -600, 300)); Ad("far", far); }
void Targets() { array<int> ids = {'AHtb', 'AHhb', 'Aslo', 'AHbz', 'AHab', 'ACdv', 'Ahrp', 'Ahea', 'ANcl'}; for (uint i = 0; i < ids.length(); i++) { ability a = Jass::GetUnitAbility(mk, ids[i]); bool had = a != noa; if (!had) a = Jass::UnitAddAbilityEx(mk, ids[i], true); string s; for (uint k = 0; k < ws.length(); k++) s += ns[k] + Y(Jass::IsAbilityTargetAllowed(a, ws[k])) + " "; T("at", s); if (!had) Jass::UnitRemoveAbility(mk, ids[i]); End("targets of " + C(ids[i])); } B("foot", Jass::IsAbilityBaseTargetAllowed('AHtb', mk, foot)); B("grunt", Jass::IsAbilityBaseTargetAllowed('AHtb', mk, grunt)); B("of none", Jass::IsAbilityBaseTargetAllowed('AHtb', nil, grunt)); End("a type's"); }
string W() { return F(Jass::GetWidgetLife(grunt)) + " mana " + F(Jass::GetUnitState(mk, Jass::UNIT_STATE_MANA)) + " left " + F(Jass::GetAbilityRemainingCooldown(bolt)) + " order " + Jass::GetUnitCurrentOrder(mk); }
void S() { T("grunt", W()); End("now"); }
void Casts() { clap = Jass::UnitAddAbilityEx(mk, 'AHtc', true); bliz = Jass::UnitAddAbilityEx(mk, 'AHbz', true); Jass::SetWidgetLife(grunt, 4000); Jass::SetUnitState(mk, Jass::UNIT_STATE_MANA, 0); B("bolt", Jass::CastAbilityTarget(bolt, grunt)); B("nil", Jass::CastAbilityTarget(bolt, nil)); B("no one", Jass::CastAbility(nil)); if (!its) { B("bolt at none", Jass::CastAbility(bolt)); B("bolt at a place", Jass::CastAbilityGround(bolt, 0, 0)); B("of no one", Jass::CastAbilityTarget(Jass::CreateAbility('AHtb'), grunt)); } End("cast at a unit"); S(); }
void Ground() { B("blizzard", Jass::CastAbilityGround(bliz, 300, 0)); End("cast at a place"); S(); }
void Clap() { B("clap", Jass::CastAbility(clap)); End("cast"); S(); I("slow", Jass::GetUnitAbilityLevel(grunt, 'BHtc')); End("slowed"); }
int Count() { int n = 0; group q = Jass::CreateGroup(); Jass::GroupEnumUnitsInRange(q, 0, 0, 600, nil); while (Jass::FirstOfGroup(q) != nil) { n++; Jass::GroupRemoveUnit(q, Jass::FirstOfGroup(q)); } Jass::DestroyGroup(q); return n; }
void Others() { ability x = Jass::UnitAddAbilityEx(mk, 'AHwe', true); int was = Count(); Jass::CastAbility(x); I("more", Count() - was); End("elemental"); x = Jass::UnitAddAbilityEx(mk, 'AOwk', true); Jass::CastAbility(x); I("walks", Jass::GetUnitAbilityLevel(mk, 'BOwk')); End("wind walk"); x = Jass::UnitAddAbilityEx(mk, 'AEbl', true); B("blink", Jass::CastAbilityGround(x, 100, -200)); R("x", Jass::GetUnitX(mk)); End("blink"); x = Jass::UnitAddAbilityEx(mk, 'AHbn', true); B("banish", Jass::CastAbilityTarget(x, grunt)); I("is", Jass::GetUnitAbilityLevel(grunt, 'BHbn')); End("banish"); Jass::UnitRemoveAbility(mk, 'BOwk'); Jass::UnitRemoveAbility(grunt, 'BHbn'); }
// Cast at once while the same is being cast by an order: that goes on.
void Both() { Jass::PauseUnit(mk, false); Jass::SetUnitState(mk, Jass::UNIT_STATE_MANA, 1000); Jass::SetAbilityRemainingCooldown(bolt, 0); Jass::SetWidgetLife(grunt, 4000); Jass::SetWidgetLife(far, 4000); B("order", Jass::IssueTargetOrder(mk, "thunderbolt", grunt)); End("both"); }
void Both2() { B("at once", Jass::CastAbilityTarget(bolt, far)); End("both, another"); S(); R("far", Jass::GetWidgetLife(far)); End("far"); }
void Both3() { Jass::IssueImmediateOrder(mk, "stop"); Jass::PauseUnit(mk, true); S(); R("far", Jass::GetWidgetLife(far)); End("far"); }
string L() { string s; for (int i = 0; i < Jass::CountUnitAbilities(mk, false); i++) { ability x = Jass::GetUnitAbilityByIndex(mk, i); ability o = Jass::GetAbilityOwningAbility(x); if (o != noa || x == book || x == inbook) s += C(Jass::GetAbilityTypeId(x)) + "<" + C(Jass::GetAbilityTypeId(o)) + " "; } return s; }
void Book() { Jass::UnitRemoveAbility(mk, 'AHbz'); Jass::UnitRemoveAbility(mk, 'AHtc'); book = Jass::UnitAddAbilityEx(mk, 'A0SB', true); T("all", L()); End("book"); inbook = Jass::UnitAddAbilityEx(mk, 'AHhb', true); Jass::SetAbilityOwningAbility(inbook, book); T("all", L()); End("in the book"); ability n = Jass::CreateAbility('AHfs'); Jass::SetAbilityOwningAbility(n, book); B("book", Jass::GetAbilityOwningAbility(n) == book); Jass::SetAbilityOwner(n, mk); T("all", L()); End("a new one in it"); Jass::SetAbilityOwningAbility(inbook, nil); T("all", L()); End("out of it"); Jass::SetAbilityOwningAbility(inbook, bolt); T("all", L()); Jass::SetAbilityOwningAbility(nil, book); End("not a book"); Jass::SetAbilityOwningAbility(inbook, book); T("all", L()); End("in again"); }
void P(const string &in t, int lv) { T("is", Jass::ParseAbilityTooltip(bliz, t, lv)); End(t + " at " + lv); }
void Texts() { bliz = Jass::GetUnitAbility(mk, 'AHbz'); P("plain", 1); P("<AHbz,DataA1> <AHbz,DataB2>", 1); P("<AHbz,DataB>", 1); P("<AHbz,DataB>", 2); P("a <DataB> b <Cool1>", 1); P("<AHbz,DataA1,%>", 1); P("<AHtb,Dur1>", 1); P("<hfoo,mindmg1>", 1); P("<,DataB1> <this,DataB1>", 1); P("|cffffcc00x|r|nline", 1); P("<AHbz,DataB1", 1); for (int i = -1; i < 4; i++) { T("tip", Jass::ParseAbilityTooltipByField(bliz, Jass::ConvertAbilityStringField('atp1'), i)); T("name", Jass::ParseAbilityTooltipByField(bliz, Jass::ABILITY_SF_NAME, i)); End("field " + i); } T("nil", Jass::ParseAbilityTooltip(nil, "<AHbz,DataB1>", 1)); End("of nothing"); }
// What blocks a spell: a shield's buff, an item's, one at once and one by an order.
void Shield() { shielded = Still(foe, 'Hpal', 300, 300); Jass::UnitAddAbility(shielded, 'ANss'); tr = Jass::CreateTrigger(); Jass::TriggerRegisterPlayerUnitEvent(tr, foe, Jass::EVENT_PLAYER_UNIT_ABILITY_BLOCKED, nil); Jass::TriggerRegisterUnitEvent(tr, shielded, Jass::EVENT_UNIT_ABILITY_BLOCKED); Jass::TriggerAddAction(tr, @Blocked); ability s = Jass::GetUnitAbility(shielded, 'ANss'); Jass::CastAbility(s); I("buff", Jass::GetUnitAbilityLevel(shielded, 'BNss')); End("shielded"); }
void Blocked() { I("event", Jass::GetHandleId(Jass::GetTriggerEventId())); T("unit", O(Jass::GetTriggerUnit())); T("by", C(Jass::GetAbilityTypeId(Jass::GetTriggerAbility()))); T("spell", C(Jass::GetAbilityTypeId(Jass::GetSpellTargetAbility()))); T("of", O(Jass::GetAbilityOwner(Jass::GetSpellTargetAbility()))); End("  blocked"); }
void Block() { Jass::CastAbilityTarget(bolt, shielded); I("buff", Jass::GetUnitAbilityLevel(shielded, 'BNss')); End("bolt at the shield"); }
void Block2() { R("life", Jass::GetWidgetLife(shielded)); I("buff", Jass::GetUnitAbilityLevel(shielded, 'BNss')); End("blocked"); Jass::CastAbilityTarget(bolt, shielded); }
void Block3() { R("life", Jass::GetWidgetLife(shielded)); End("not blocked"); }
// What a save has to keep: one on no one, one moved, one in a book, a cast point, one passive.
ability loose;
void Keep() { loose = Jass::CreateAbility('AHbz'); Jass::SetAbilityLevel(loose, 2); Jass::SetAbilityCooldown(loose, 44); Jass::SetAbilityOwner(copied, foot); Jass::SetAbilityCastPoint(bolt, 1.25f); Jass::SetAbilityPassive(bolt, true); Again(); }
void Again() { T("loose", A(loose)); T("moved", A(copied)); End("kept"); T("all", L()); R("point", Jass::GetAbilityCastPoint(bolt)); B("passive", Jass::IsAbilityPassive(bolt)); End("kept too"); }
void Later() { Again(); Jass::SetAbilityOwner(loose, other); T("loose", A(loose)); Jass::SetAbilityOwningAbility(inbook, nil); T("all", L()); Jass::RemoveAbility(book); T("gone", L()); End("after"); Jass::RemoveAbility(Jass::CreateAbility('AHbz')); Jass::SetAbilityOwner(nil, mk); End("nil"); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("abilities.w3z"); }); }
array<CallbackFunc@> all = {@Mk, @Create, @Given, @Off, @Copy, @Items, @Kinds, @Usable, @Auto, @Points, @Order, @Cost, @Cost, @Cost, @Cost, @Cost, @Cost, @Cost, @Passive, @Widgets, @Wait, @Wait, @Targets, @Casts, @S, @S, @S, @S, @Ground, @S, @S, @S, @S, @S, @S, @Clap, @S, @Others, @Wait, @Both, @Both2, @S, @S, @S, @S, @S, @S, @S, @S, @Both3, @Book, @Texts, @Shield, @Wait, @Block, @Wait, @Wait, @Block2, @Wait, @Wait, @Wait, @Block3, @Keep, @Saved, @Wait, @Wait, @Wait, @Later, @Wait};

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
