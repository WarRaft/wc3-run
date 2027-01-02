array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-game-rules.txt"); }
void L(const string &in s) { lines.insertLast(s); }
string F(float r) { return Jass::R2SW(r, 1, 2); }
string B(bool b) { return b ? "yes" : "no"; }
player me = Jass::Player(0); player foe = Jass::Player(1);
unit hero; unit foot; unit enemy; unit house; unit slow; unit quick; unit seer; unit far; widget none = nil; unit noUnit = nil; destructable tree;

// The bounds.
void Bounds(const string &in w) { L(w + ": speed " + F(Jass::GetMoveSpeedMinAllowed()) + " to " + F(Jass::GetMoveSpeedMaxAllowed()) + ", attack " + F(Jass::GetAttackSpeedMinBonus()) + " to " + F(Jass::GetAttackSpeedMaxBonus()) + ", sight " + F(Jass::GetVisionMax())); }
void Speeds(const string &in w) { L(w + ": " + F(Jass::GetUnitMoveSpeed(quick)) + " and " + F(Jass::GetUnitMoveSpeed(slow)) + ", a house's " + F(Jass::GetUnitMoveSpeed(house))); }
void Move() {
    Bounds("at first"); Jass::SetUnitMoveSpeed(quick, 1000); Jass::SetUnitMoveSpeed(slow, 1); Speeds("asked 1000 and 1");
    Jass::SetMoveSpeedMaxAllowed(700); Speeds("to 700"); Jass::SetMoveSpeedMinAllowed(50); Speeds("from 50"); Jass::SetMoveSpeedMaxAllowed(200); Speeds("to 200");
    Jass::SetMoveSpeedMinAllowed(300); Speeds("from 300 over the most"); Jass::SetMoveSpeedMinAllowed(50); Jass::SetMoveSpeedMaxAllowed(800); Bounds("set"); Speeds("set");
}
void Bad() {
    float much = Jass::Pow(10.0f, 38.0f) * 100.0f;
    Jass::SetMoveSpeedMaxAllowed(-5); Jass::SetMoveSpeedMinAllowed(-5); Jass::SetAttackSpeedMinBonus(-5); Jass::SetAttackSpeedMaxBonus(0); Jass::SetVisionMax(-5); Bounds("below"); Speeds("below");
    Jass::SetMoveSpeedMaxAllowed(1.0e9f); Jass::SetMoveSpeedMinAllowed(1.0e9f); Jass::SetAttackSpeedMinBonus(1.0e9f); Jass::SetAttackSpeedMaxBonus(1.0e9f); Jass::SetVisionMax(1.0e9f); Bounds("over"); Speeds("over");
    Jass::SetMoveSpeedMaxAllowed(much); Jass::SetVisionMax(much - much); Bounds("no number");
}
// (Fast ones and far-seeing ones go about for a while.)
void Good() { Jass::SetMoveSpeedMinAllowed(50); Jass::SetMoveSpeedMaxAllowed(800); Jass::SetAttackSpeedMinBonus(0.1f); Jass::SetAttackSpeedMaxBonus(20); Jass::SetVisionMax(3000); Bounds("set"); Speeds("set"); }
void Run(float x) { Jass::IssuePointOrder(quick, "move", x, -2500); }
void Sees(const string &in w) { L(w + ": sees " + F(Jass::BlzGetUnitRealField(seer, Jass::UNIT_RF_SIGHT_RADIUS)) + ", one 2300 away " + B(Jass::IsUnitVisible(far, me))); }

// (What's been struck in the second before, by one ten times faster.)
unit striker; unit struck; int hits = 0;
void Fight() { striker = Jass::CreateUnit(me, 'hfoo', 2500, 2500, 0); struck = Jass::CreateUnit(foe, 'hfoo', 2590, 2500, 180); Jass::BlzSetUnitMaxHP(struck, 30000); Jass::SetWidgetLife(struck, 30000); Jass::PauseUnit(struck, true); Jass::SetUnitAttackSpeed(striker, 30); trigger t = Jass::CreateTrigger(); Jass::TriggerRegisterUnitEvent(t, struck, Jass::EVENT_UNIT_DAMAGED); Jass::TriggerAddAction(t, function() { hits++; }); Jass::IssueTargetOrder(striker, "attack", struck); }
void Hits(const string &in w) { L(w + ": struck " + hits + " times"); hits = 0; }

// Aims.
void Aim(const string &in w, widget who, targetflag f) { L(w + ": a hero " + B(Jass::IsWidgetTargetAllowed(who, hero, f)) + ", a footman " + B(Jass::IsWidgetTargetAllowed(who, foot, f)) + ", the enemy's " + B(Jass::IsWidgetTargetAllowed(who, enemy, f)) + ", a house " + B(Jass::IsWidgetTargetAllowed(who, house, f)) + ", a tree " + B(Jass::IsWidgetTargetAllowed(who, tree, f)) + ", none " + B(Jass::IsWidgetTargetAllowed(who, none, f))); }
void Aims() {
    Aim("ground", hero, Jass::TARGET_FLAG_GROUND); Aim("air", hero, Jass::TARGET_FLAG_AIR); Aim("structure", hero, Jass::TARGET_FLAG_STRUCTURE); Aim("tree", hero, Jass::TARGET_FLAG_TREE); Aim("self", hero, Jass::TARGET_FLAG_SELF); Aim("enemy", hero, Jass::TARGET_FLAG_ENEMY); Aim("the enemy's enemy", enemy, Jass::TARGET_FLAG_ENEMY); Aim("hero", hero, Jass::TARGET_FLAG_HERO); Aim("dead", hero, Jass::TARGET_FLAG_DEAD); Aim("ancient", hero, Jass::TARGET_FLAG_ANCIENT); Aim("none's", none, Jass::TARGET_FLAG_GROUND); Aim("a tree's", tree, Jass::TARGET_FLAG_ENEMY); Aim("all", hero, Jass::TARGET_FLAG_EMPTY); Aim("nothing", hero, Jass::ConvertTargetFlag(0));
}
void Told() { widget w = Jass::GetSpellTargetWidget(); L("cast at " + (w == nil ? "no widget" : w == enemy ? "the enemy" : w == tree ? "the tree" : "another")); }
void Cast() { trigger t = Jass::CreateTrigger(); Jass::TriggerRegisterUnitEvent(t, hero, Jass::EVENT_UNIT_SPELL_EFFECT); Jass::TriggerAddAction(t, @Told); Jass::SelectHeroSkill(hero, 'AHtb'); Jass::SetUnitState(hero, Jass::UNIT_STATE_MANA, 500); Jass::PauseUnit(hero, false); Jass::IssueTargetOrder(hero, "thunderbolt", enemy); L("outside " + B(Jass::GetSpellTargetWidget() != nil)); }

// Buildings begun.
array<unit> built; array<string> how; int done = 0;
void Begin(const string &in name, int who, bool a, bool s, float x, float y) { unit u = Jass::CreateBuildingEx(me, 'hhou', x, y, 270, a, s); built.insertLast(u); how.insertLast(name); string order = ""; if (who != 0) order = ", the order " + B(Jass::IssueTargetOrder(Jass::CreateUnit(me, who, x + 150, y, 180), "repair", u)); L(name + order); }
void Houses(const string &in w) { text = w + ":"; for (uint i = 0; i < built.length(); i++) text += " " + how[i] + " " + F(Jass::GetWidgetLife(built[i])) + ";"; L(text + " done " + done + ", food " + Jass::GetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_FOOD_CAP)); }
void Build() {
    Jass::SetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_GOLD, 5000); Jass::SetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_LUMBER, 5000);
    trigger t = Jass::CreateTrigger(); Jass::TriggerRegisterPlayerUnitEvent(t, me, Jass::EVENT_PLAYER_UNIT_CONSTRUCT_FINISH, Jass::Filter(function() { return true; })); Jass::TriggerAddAction(t, function() { done++; });
    Begin("both, a peasant", 'hpea', true, true, 0, 1000); Begin("itself, a peasant", 'hpea', true, false, 0, 1500); Begin("helped, a peasant", 'hpea', false, true, 500, 1000); Begin("neither, a peasant", 'hpea', false, false, 500, 1500); Begin("both, a peon", 'opeo', true, true, 1000, 1000); Begin("helped, alone", 0, false, true, 1000, 1500);
    unit u = Jass::CreateBuilding(me, 'hhou', 1500, 1510, 90); built.insertLast(u); how.insertLast("plain"); L("plain at " + F(Jass::GetUnitX(u)) + "," + F(Jass::GetUnitY(u)) + " facing " + F(Jass::GetUnitFacing(u))); Houses("begun");
    L("no building " + B(Jass::CreateBuilding(me, 'hfoo', 0, 0, 0) != nil) + ", a hero " + B(Jass::CreateBuilding(me, 'Hpal', 0, 0, 0) != nil) + ", no type " + B(Jass::CreateBuilding(me, 'zzzz', 0, 0, 0) != nil) + ", an item " + B(Jass::CreateBuilding(me, 'ratc', 0, 0, 0) != nil) + ", 0 " + B(Jass::CreateBuilding(me, 0, 0, 0, 0) != nil));
    u = Jass::CreateBuilding(me, 'hhou', 1.0e9f, -1.0e9f, 0); L("off the map " + B(u != nil)); Jass::RemoveUnit(u); u = Jass::CreateBuilding(me, 'hhou', Jass::Pow(10.0f, 38.0f) * 100.0f, 0, 0); L("no place " + B(u != nil));
    u = Jass::CreateBuilding(Jass::Player(15), 'ofor', 1500, 500, 0); L("a neutral's forge " + B(u != nil)); Jass::KillUnit(u); u = Jass::CreateBuilding(me, 'ogre', 1500, 0, 0); L("a great hall " + B(u != nil)); Jass::RemoveUnit(u); u = Jass::CreateBuilding(me, 'etol', -1500, 1500, 0); Jass::UnitSetConstructionProgress(u, 100); L("a tree of life made whole " + F(Jass::GetWidgetLife(u)));
    u = Jass::CreateBuilding(me, 'hhou', -1500, 800, 0); int gold = Jass::GetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_GOLD); Jass::IssueImmediateOrderById(u, 851976); L("cancelled, gold back " + (Jass::GetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_GOLD) - gold) + ", gone " + B(Jass::GetWidgetLife(u) <= 0));
}

// In the way.
void Place(const string &in w, widget a) { float x = Jass::GetWidgetX(a); float y = Jass::GetWidgetY(a); item it = Jass::CreateItem('ratc', x, y); unit p = Jass::CreateUnit(me, 'hfoo', x, y, 0); text += " " + w + " " + F(Jass::GetItemX(it) - x) + "," + F(Jass::GetItemY(it) - y) + " and " + F(Jass::GetUnitX(p) - x) + "," + F(Jass::GetUnitY(p) - y) + ";"; Jass::RemoveItem(it); Jass::RemoveUnit(p); }
void Way(const string &in w, widget a) { text = w + ":"; Place("there", a); Jass::DeactivateWidgetCollision(a, true, true); Place("off", a); Jass::DeactivateWidgetCollision(a, false, false); Place("twice", a); Jass::ActivateWidgetCollision(a, false, false, false); Place("dead", a); Jass::ActivateWidgetCollision(a, true, true, true); Place("on", a); Jass::ActivateWidgetCollision(a, true, true, true); Place("twice", a); L(text); }
void Ways() { Way("a house", house); Way("a footman", foot); Way("a tree", tree); item it = Jass::CreateItem('ratc', -1000, -1000); Way("an item", it); Jass::RemoveItem(it); Way("none", none); Jass::DeactivateWidgetCollision(house, true, true); destructable d = Jass::CreateDestructable('LTlt', -1200, -2000, 0, 1, 0); Jass::DeactivateWidgetCollision(d, true, true); Jass::KillDestructable(d); Jass::ActivateWidgetCollision(d, true, true, true); Jass::DestructableRestoreLife(d, 50, false); text = "a tree up again:"; Place("there", d); L(text); Jass::RemoveDestructable(d); unit u = Jass::CreateUnit(me, 'hhou', -2000, -2000, 0); Jass::DeactivateWidgetCollision(u, true, true); Jass::KillUnit(u); Jass::ActivateWidgetCollision(u, true, true, true); Jass::RemoveUnit(u); L("a dead house"); }
void Still(const string &in w) { text = w + ": the house"; Place("off", house); Place("a tree", tree); L(text); }

// The constants.
void C(const string &in a, const string &in b, int n) { text += " " + a + "." + b + "[" + n + "] '" + Jass::GetMiscDataString(a, b, n) + "';"; }
void Constants() { text = ""; C("Misc", "MaxUnitSpeed", 0); C("misc", "maxunitspeed", 0); C("Misc", "GrantHeroXP", 0); C("Misc", "GrantHeroXP", 2); C("Misc", "GrantHeroXP", 99); C("Misc", "GrantHeroXP", -1); C("Misc", "Nope", 0); C("Nope", "Nope", 0); C("", "", 0); C("Misc", "", 0); L(text); string big = "x"; for (int i = 0; i < 9; i++) big += big; text = ""; L("a long name '" + Jass::GetMiscDataString(big, big, 0) + "'"); }

void Start() {
    hero = Jass::CreateUnit(me, 'Hmkg', 0, 0, 0); foot = Jass::CreateUnit(me, 'hfoo', -300, 0, 0); enemy = Jass::CreateUnit(foe, 'hfoo', 100, 0, 0); house = Jass::CreateUnit(me, 'hhou', -1500, -500, 270); slow = Jass::CreateUnit(me, 'hfoo', -500, -2000, 0); quick = Jass::CreateUnit(me, 'hfoo', -1000, -2500, 0); tree = Jass::CreateDestructable('LTlt', -600, 600, 0, 1, 0);
    seer = Jass::CreateUnit(me, 'hfoo', -1800, -3300, 0); Jass::BlzSetUnitRealField(seer, Jass::UNIT_RF_SIGHT_RADIUS, 2500); far = Jass::CreateUnit(foe, 'hfoo', 500, -3300, 180); Jass::PauseUnit(seer, true); Jass::PauseUnit(far, true); Jass::SetFloatGameState(Jass::GAME_STATE_TIME_OF_DAY, 12);  Jass::PauseUnit(hero, true); Jass::PauseUnit(foot, true); Jass::PauseUnit(enemy, true);
}
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("game-rules.w3z"); }); }
void Wait() {}
void Kept() { Bounds("kept"); Speeds("kept"); Houses("kept"); Still("kept"); }
array<CallbackFunc@> all = {@Wait, @Start, @Wait, @Fight, @Wait, function() { Hits("begun"); }, @Wait, @Wait, function() { Hits("to 5"); Sees("to 1800"); }, @Move, @Bad, function() { Run(1000); }, @Wait, @Wait, @Good, @Aims, function() { hits = 0; }, @Wait, @Cast, function() { Hits("to 20"); Sees("to 3000"); Jass::RemoveUnit(striker); Jass::RemoveUnit(struck); }, function() { Run(-1000); }, @Constants, @Build, @Wait, @Wait, function() { Houses("later"); }, @Ways, @Wait, @Saved, @Wait, @Wait, @Kept, @Wait, @Wait, @Wait, @Wait, function() { Houses("at last"); Still("at last"); }, @Wait};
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
