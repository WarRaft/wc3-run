// UjAPI's natives of what a unit is at: its states, its orders' target, its
// life's time, what it builds, trains, researches (src/game/unit_work.rs): the
// lines of Logs\\wc3run-unit-work.txt, ours and UjAPI's compared.
array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-unit-work.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
// On: where UjAPI falls is the last line.
bool careful = false;
void Doing(const string &in what) { if (!careful) return; lines.insertLast("doing " + what); Write(); lines.removeLast(); }

player me = Jass::Player(0);
player foe = Jass::Player(1);
unit footman, peasant, gryphon, tower, shop, barracks, hall, paladin, target, built, rising, summoned, none;
array<unit> units;
array<string> names = {"footman", "peasant", "gryphon", "tower", "shop", "barracks", "hall", "paladin", "null"};
array<int> types = {'hfoo', 'hpea', 'hgry', 'hgtw', 'hvlt', 'hbar', 'htow', 'Hpal', 0};

void State(const string &in w, unit u) {
    Doing(w + " idle"); B("idle", Jass::IsUnitIdle(u)); Doing(w + " moving"); B("moving", Jass::IsUnitMoving(u)); Doing(w + " stunned"); B("stunned", Jass::IsUnitStunned(u)); Doing(w + " snared"); B("snared", Jass::IsUnitSnared(u));
    Doing(w + " tower"); B("tower", Jass::IsUnitTower(u)); Doing(w + " shop"); B("shop", Jass::IsUnitShop(u)); Doing(w + " peon"); B("peon", Jass::IsUnitPeon(u)); Doing(w + " constructing"); B("constructing", Jass::IsUnitConstructing(u)); Doing(w + " flying"); B("flying", Jass::IsUnitFlying(u));
    Doing(w + " normal"); B("normal", Jass::IsUnitStateNormal(u, false)); B("and", Jass::IsUnitStateNormal(u, true)); Doing(w + " movable"); B("movable", Jass::IsUnitMovable(u, false, false)); B("hold", Jass::IsUnitMovable(u, true, false)); B("asleep", Jass::IsUnitMovable(u, false, true));
    Doing(w + " enabled"); B("moves", Jass::IsUnitMovementEnabled(u)); Doing(w + " attack enabled"); B("attacks", Jass::IsUnitAttackEnabled(u)); Doing(w + " bag enabled"); B("bag", Jass::IsUnitInventoryEnabled(u)); End("  " + w + " state");
    Doing(w + " gathers"); B("gathers", Jass::IsUnitGatherer(u)); Doing(w + " targetable"); B("targetable", Jass::IsUnitTargetable(u));
    Doing(w + " control"); for (int k = -1; k < 3; k++) I("control" + k, Jass::GetUnitControlCount(u, k)); Doing(w + " life"); R("life left", Jass::GetUnitRemainingTimedLife(u)); End("  " + w + " more");
}
void Target(const string &in w, unit u) {
    Doing(w + " target"); widget t = Jass::GetUnitTarget(u); I("target", Jass::GetWidgetTypeId(t)); B("unit", Jass::GetUnitTargetUnit(u) != nil); B("item", Jass::GetUnitTargetItem(u) != nil); B("tree", Jass::GetUnitTargetDestructable(u) != nil);
    Doing(w + " rally"); R("rally", Jass::GetUnitRallyPointX(u)); R("y", Jass::GetUnitRallyPointY(u)); Doing(w + " minimap"); R("map", Jass::GetUnitMinimapX(u)); R("y", Jass::GetUnitMinimapY(u)); End("  " + w + " target");
}
void Work(const string &in w, unit u) {
    Doing(w + " construction"); R("built", Jass::UnitGetConstructionProgress(u)); R("left", Jass::UnitGetConstructionRemainingTime(u)); Doing(w + " upgrade"); R("upgraded", Jass::UnitGetUpgradeProgress(u)); R("left", Jass::UnitGetUpgradeRemainingTime(u)); End("  " + w + " building");
    Doing(w + " training"); R("trained", Jass::UnitGetTrainingProgress(u)); R("left", Jass::UnitGetTrainingRemainingTime(u)); Doing(w + " training types"); for (int k = -1; k < 8; k++) I("" + k, Jass::UnitGetTrainingTypeIdAt(u, k)); End("  " + w + " training");
    Doing(w + " research"); R("researched", Jass::UnitGetResearchProgress(u)); R("left", Jass::UnitGetResearchRemainingTime(u)); Doing(w + " research types"); for (int k = -1; k < 8; k++) I("" + k, Jass::UnitGetResearchTypeIdAt(u, k)); End("  " + w + " research");
}
void Make() {
    Jass::FogEnable(false); Jass::FogMaskEnable(false);
    Jass::SetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_GOLD, 90000); for (int k = 0; k < 6; k++) Jass::CreateUnit(me, 'hhou', -1200.0f + 200.0f * k, 1500.0f, 270.0f); Jass::SetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_LUMBER, 90000);
    for (uint i = 0; i < types.length(); i++) units.insertLast(types[i] == 0 ? nil : Jass::CreateUnit(me, types[i], -1200.0f + 300.0f * i, i % 2 == 0 ? 0.0f : 400.0f, 270.0f));
    footman = units[0]; peasant = units[1]; gryphon = units[2]; barracks = units[5]; hall = units[6]; paladin = units[7];
    target = Jass::CreateUnit(foe, 'hfoo', -1200.0f, -900.0f, 90.0f); Jass::SetUnitInvulnerable(target, true); Jass::PauseUnit(target, true);
    summoned = Jass::CreateUnit(me, 'hwat', 600.0f, -900.0f, 90.0f); Jass::UnitApplyTimedLife(summoned, 'BTLF', 60.0f);
}
void Look() { for (uint i = 0; i < units.length(); i++) { State(names[i], units[i]); Target(names[i], units[i]); Work(names[i], units[i]); } State("summoned", summoned); }
void Orders() {
    B("move", Jass::IssuePointOrder(footman, "move", -1200.0f, 1200.0f)); B("attack", Jass::IssueTargetOrder(gryphon, "attack", target));
    End("orders");
}
void Trained() {
    B("one", Jass::IssueImmediateOrderById(barracks, 'hfoo')); B("two", Jass::IssueImmediateOrderById(barracks, 'hrif')); B("three", Jass::IssueImmediateOrderById(barracks, 'hfoo'));
    B("research", Jass::IssueImmediateOrderById(hall, 'Rhpm')); B("keep", Jass::IssueImmediateOrderById(hall, 'hkee'));
    B("rally", Jass::IssuePointOrder(barracks, "setrally", 100.0f, 200.0f)); B("build", Jass::IssueBuildOrderById(peasant, 'hhou', -900.0f, 900.0f)); End("work");
}
void Busy() { State("footman", footman); Target("footman", footman); State("gryphon", gryphon); Target("gryphon", gryphon); Work("barracks", barracks); Target("barracks", barracks); State("barracks", barracks); Work("hall", hall); State("hall", hall); State("peasant", peasant); Target("peasant", peasant); }
// A house begun, a tower made another, the hall a keep.
void Begin() {
    barracks = units[5]; built = Jass::CreateUnit(me, 'htow', 1500.0f, -1500.0f, 270.0f); tower = Jass::CreateUnit(me, 'hwtw', 1500.0f, 900.0f, 270.0f);
    B("keep", Jass::IssueImmediateOrderById(built, 'hkee')); B("guard", Jass::IssueImmediateOrderById(tower, 'hgtw')); End("begun");
}
void Built() { group g = Jass::CreateGroup(); Jass::GroupEnumUnitsInRange(g, -900.0f, 900.0f, 100.0f, nil); for (unit u = Jass::FirstOfGroup(g); u != nil; u = Jass::FirstOfGroup(g)) { Jass::GroupRemoveUnit(g, u); if (Jass::GetUnitTypeId(u) == 'hhou') rising = u; } Jass::DestroyGroup(g); }
void Rising(const string &in w) { State("house", rising); Work("house", rising); Work("tower", tower); State("tower", tower); Work("keep", built); Work("barracks", barracks); Work("hall", hall); End(w); }
void Rise1() { Built(); Rising("rising"); }
void Change() {
    Doing("set construction"); Jass::UnitSetConstructionRemainingTime(rising, 10.0f); Work("house set", rising);
    Doing("set upgrade"); Jass::UnitSetUpgradeRemainingTime(tower, 9.0f); Work("tower set", tower); Jass::UnitSetUpgradeRemainingTime(built, 500.0f); Work("keep set", built);
    Doing("set training"); Jass::UnitSetTrainingRemainingTime(barracks, 5.0f); Work("barracks left 5", barracks); Jass::UnitSetTrainingProgress(barracks, 40); Work("barracks at 40", barracks);
    Doing("set training type"); Jass::UnitSetTrainingTypeIdAt(barracks, 1, 'hkni'); Work("barracks a knight", barracks); Doing("cancel training"); Jass::UnitCancelTrainingAt(barracks, 1); Work("barracks but one", barracks);
    Doing("set research"); Jass::UnitSetResearchRemainingTime(hall, 5.0f); Work("hall left 5", hall); Jass::UnitSetResearchProgress(hall, 90); Work("hall at 90", hall);
    Doing("set research type"); Jass::UnitSetResearchTypeIdAt(hall, 0, 'Rhme'); Work("hall another", hall);
    Doing("none"); Jass::UnitSetTrainingRemainingTime(footman, 5.0f); Jass::UnitSetTrainingProgress(footman, 5); Jass::UnitCancelTrainingAt(footman, 0); Jass::UnitCancelTrainingAt(barracks, 5); Jass::UnitCancelTrainingAt(barracks, -1); Jass::UnitSetConstructionRemainingTime(footman, 1.0f); Jass::UnitSetUpgradeRemainingTime(footman, 1.0f); I("gold", Jass::GetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_GOLD)); End("changed");
}
void Changed() { Rising("a while after"); I("gold", Jass::GetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_GOLD)); Doing("cancel research"); Jass::UnitCancelResearchAt(hall, 0); I("gold", Jass::GetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_GOLD)); Work("hall no more", hall); }
void Twice(const string &in w, unit u) { State(w, u); }
void Kept() {
    unit u = paladin;
    Doing("stun"); Jass::SetUnitStunned(u, true); State("stunned", u); Jass::SetUnitStunned(u, true); Jass::SetUnitStunned(u, false); State("stunned once less", u); Jass::SetUnitStunned(u, false); State("stunned no more", u); Jass::SetUnitStunned(u, false); State("stunned less than none", u); Jass::SetUnitStunned(u, true); State("stunned again", u); Jass::SetUnitStunned(u, false);
    Doing("paused"); Jass::PauseUnit(u, true); State("paused", u); Jass::PauseUnit(u, false);
    Doing("no move"); Jass::UnitEnableMovement(u, false, false); State("no move", u); Jass::UnitEnableMovement(u, true, false); State("moves", u); Jass::UnitEnableMovement(u, false, true); State("no move nor turn", u); Jass::UnitEnableMovement(u, true, true); State("moves and turns", u);
    Doing("no attack"); Jass::UnitEnableAttack(u, false, false); State("no attack", u); Jass::UnitEnableAttack(u, true, false); State("attacks", u); Jass::UnitEnableAttack(u, false, true); State("no attack more", u); Jass::UnitEnableAttack(u, true, true); State("attacks more", u);
    Doing("no bag"); Jass::UnitEnableInventory(u, false, false); State("no bag", u); Jass::UnitEnableInventory(u, true, false); State("bag", u); Jass::UnitEnableInventory(u, false, true); State("no bag told", u); Jass::UnitEnableInventory(u, true, true); State("bag told", u);
    Doing("control"); for (int k = 0; k < 2; k++) { Jass::SetUnitControlCount(u, k, 3 + k); State("control", u); Jass::SetUnitControlCount(u, k, 0); }
    Doing("life"); Jass::SetUnitRemainingTimedLife(summoned, 20.0f); State("life 20", summoned); Jass::UnitRestartTimedLife(summoned); State("life again", summoned); Jass::SetUnitRemainingTimedLife(u, 20.0f); State("life of none", u); Jass::UnitRestartTimedLife(u);
}
void Silenced() {
    unit u = paladin; Jass::UnitAddAbility(u, 'AHhb'); Jass::SetUnitState(u, Jass::UNIT_STATE_LIFE, 100.0f); unit f = footman; Jass::SetUnitState(u, Jass::UNIT_STATE_MANA, 200.0f); Jass::SetWidgetLife(f, 50.0f);
    Doing("silence"); Jass::UnitApplySilence(u, true); B("cast", Jass::IssueTargetOrder(u, "holybolt", f)); Jass::UnitApplySilence(u, false); B("then", Jass::IssueTargetOrder(u, "holybolt", f)); Jass::IssueImmediateOrder(u, "stop");
    Doing("no abilities"); Jass::UnitDisableAbilities(u, true); B("cast", Jass::IssueTargetOrder(u, "holybolt", f)); Jass::UnitDisableAbilities(u, false); B("then", Jass::IssueTargetOrder(u, "holybolt", f)); Jass::IssueImmediateOrder(u, "stop"); End("silenced");
}
void Selected() {
    Jass::ClearSelection(); I("none", Jass::GetUnitSelectedCountByPlayer(me)); Jass::SelectUnit(footman, true); Jass::SelectUnit(paladin, true); End("select");
}
void SelectedThen() {
    Doing("selected"); I("count", Jass::GetUnitSelectedCountByPlayer(me)); I("first", Jass::GetUnitTypeId(Jass::GetFirstUnitInSelection(me))); I("last", Jass::GetUnitTypeId(Jass::GetLastUnitInSelection(me))); for (int k = -1; k < 3; k++) I("" + k, Jass::GetUnitTypeId(Jass::GetUnitInSelectionByIndex(me, k)));
    I("foe", Jass::GetUnitSelectedCountByPlayer(foe)); End("selected"); Doing("selected of null"); I("null", Jass::GetUnitSelectedCountByPlayer(nil)); B("first", Jass::GetFirstUnitInSelection(nil) != nil); End("selected of null");
}
// Whom an order's for: a unit, a mine, a tree; one that only strikes back.
unit foot, miner, chopper, prey, netted, struck;
void Aims() {
    // (A net and a bolt, real ones.)
    netted = Jass::CreateUnit(me, 'hkni', -1500.0f, 1700.0f, 0.0f); struck = Jass::CreateUnit(me, 'hkni', -700.0f, -1700.0f, 0.0f); unit raider = Jass::CreateUnit(foe, 'orai', -1700.0f, 1700.0f, 0.0f); unit king = Jass::CreateUnit(foe, 'Hmkg', -900.0f, -1700.0f, 0.0f);
    Jass::SetPlayerTechResearched(foe, 'Roen', 1); Jass::SelectHeroSkill(king, 'AHtb'); B("net", Jass::IssueTargetOrder(raider, "ensnare", netted)); B("bolt", Jass::IssueTargetOrder(king, "thunderbolt", struck)); End("cast");
    foot = Jass::CreateUnit(me, 'hfoo', -1600.0f, -1500.0f, 0.0f); prey = Jass::CreateUnit(foe, 'ogru', -1400.0f, -1500.0f, 0.0f); miner = Jass::CreateUnit(me, 'hpea', 0.0f, -1500.0f, 0.0f); chopper = Jass::CreateUnit(me, 'hpea', 600.0f, -1500.0f, 0.0f);
    unit mine = Jass::CreateUnit(Jass::Player(15), 'ngol', 300.0f, -1700.0f, 0.0f); destructable tree = Jass::CreateDestructable('LTlt', 900.0f, -1500.0f, 0.0f, 1.0f, 0);
    Jass::IssueTargetOrder(foot, "attack", prey); Jass::IssueTargetOrder(miner, "harvest", mine); Jass::IssueTargetOrder(chopper, "harvest", tree);
}
void Aimed() { State("netted", netted); State("struck", struck); Target("foot", foot); Target("prey", prey); Target("miner", miner); Target("chopper", chopper); }
unit killed; void Died() { I("dying", Jass::GetUnitTypeId(Jass::GetDyingUnit())); I("killer", Jass::GetUnitTypeId(Jass::GetKillingUnit())); }
void Killed() {
    trigger t = Jass::CreateTrigger(); Jass::TriggerRegisterPlayerUnitEvent(t, foe, Jass::EVENT_PLAYER_UNIT_DEATH, nil); Jass::TriggerAddAction(t, @Died);
    unit a = Jass::CreateUnit(foe, 'hpea', 1800.0f, 0.0f, 0.0f); unit b = Jass::CreateUnit(foe, 'hrif', 1900.0f, 0.0f, 0.0f); unit c = Jass::CreateUnit(foe, 'hkni', 2000.0f, 0.0f, 0.0f);
    int gold = Jass::GetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_GOLD);
    Doing("kill"); Jass::KillUnitEx(a, paladin); End("killed by the paladin"); Jass::KillUnitEx(b, nil); End("killed by none"); Doing("killer"); Jass::SetUnitKiller(c, paladin); End("its killer set"); Jass::KillUnit(c); End("killed then"); Jass::KillUnitEx(a, paladin); End("killed again"); I("gold", Jass::GetPlayerState(me, Jass::PLAYER_STATE_RESOURCE_GOLD) - gold); I("xp", Jass::GetHeroXP(paladin)); End("bounty");
}
// (By a timer of its own: one that saves runs its turn again once loaded. What's off, held and in work goes with the save.)
bool saved = false;
void Held() { Jass::KillUnit(foot); Jass::KillUnit(prey); Jass::UnitEnableMovement(paladin, false, true); Jass::UnitEnableAttack(paladin, false, false); Jass::SetUnitStunned(footman, true); Jass::UnitApplySilence(paladin, true); Jass::IssueImmediateOrderById(barracks, 'hfoo'); }
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("unit-work.w3z"); }); }
void After() {
    State("paladin", paladin); State("footman", footman); Work("barracks", barracks); State("summoned", summoned);
    Jass::UnitEnableMovement(paladin, true, true); Jass::UnitEnableAttack(paladin, true, false); Jass::SetUnitStunned(footman, false); Jass::UnitApplySilence(paladin, false); State("paladin", paladin); State("footman", footman);
}
void Wait() {}
int step = 0;
array<CallbackFunc@> all = {@Make, @Wait, @Look, @Orders, @Trained, @Wait, @Wait, @Wait, @Busy, @Begin, @Wait, @Wait, @Wait, @Rise1, @Change, @Wait, @Changed, @Kept, @Silenced, @Selected, @SelectedThen, @Aims, @Wait, @Wait, @Aimed, @Killed, @Held, @Wait, @Saved, @Wait, @Wait, @After};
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
