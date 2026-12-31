// UjAPI's natives of how a unit fights, goes, gathers, carries, and of its
// orders' list (src/game/unit_ways.rs): the lines of
// Logs\\wc3run-unit-ways.txt, ours and UjAPI's compared.
array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-unit-ways.txt");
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
unit footman, peasant, wisp, ghoul, paladin, gryphon, ship, elune, runic, hall, mine, prey, none;
array<unit> units;
array<string> names = {"footman", "peasant", "wisp", "ghoul", "paladin", "gryphon", "ship", "elune", "runic", "hall", "null"};
array<int> types = {'hfoo', 'hpea', 'ewsp', 'ugho', 'Hpal', 'hgry', 'hdes', 'edry', 'espv', 'htow', 0};

void Mark(unit u) { Jass::GetUnitCurrentOrder(u); }
void Ranges(const string &in w, unit u) { Doing(w + " ranges"); for (int k = -1; k < 5; k++) R("" + k, Jass::UnitInventoryGetRange(u, k)); End("  " + w + " ranges"); }
void Armour(const string &in w, unit u) {
    Doing(w + " armour"); R("base", Jass::GetUnitBaseDamageReduction(u)); R("bonus", Jass::GetUnitBonusDamageReduction(u));
    R("elune", Jass::GetUnitEluneMagicResist(u)); R("runic", Jass::GetUnitRunicMagicResist(u)); R("all", Jass::GetUnitTotalMagicResist(u)); End("  " + w + " armour");
}
void Gathers(const string &in w, unit u) {
    Doing(w + " gathers"); I("has", Jass::GetUnitResourceCurrent(u)); for (int k = -1; k < 3; k++) { I("holds" + k, Jass::GetUnitResourceCapacity(u, k)); I("a time" + k, Jass::GetUnitResourcePerGather(u, k)); } R("each", Jass::GetUnitResourceGatherInterval(u)); End("  " + w + " gathers");
}
void Goes(const string &in w, unit u) {
    Doing(w + " goes"); B("turns only", Jass::IsUnitTurningOnly(u)); for (int k = -1; k < 3; k++) I("limit" + k, Jass::GetUnitPathingLimit(u, k)); I("collision", Jass::GetHandleId(Jass::GetUnitCollisionType(u))); I("ai", Jass::GetHandleId(Jass::GetUnitPathingAIType(u))); I("path", Jass::GetHandleId(Jass::GetUnitPathingType(u)));
    R("over", Jass::GetUnitOverheadOffset(u)); End("  " + w + " goes");
}
void Orders(const string &in w, unit u) { I("count", Jass::GetUnitOrderCount(u)); for (int k = 0; k < Jass::GetUnitOrderCount(u); k++) I("" + k, Jass::GetUnitOrderIdByIndex(u, k)); End("  " + w + " orders"); }
void Timers(const string &in w, unit u) { for (int k = 0; k < 7; k++) { text += "[" + k; for (int t = 0; t < 4; t++) text += " " + Jass::R2SW(Jass::GetUnitAttackTimerTimeByIndex(u, k, t), 1, 2); text += "] "; } End("  " + w + " timers"); }
void Make() {
    Jass::FogEnable(false); Jass::FogMaskEnable(false);
    for (uint i = 0; i < types.length(); i++) units.insertLast(types[i] == 0 ? nil : Jass::CreateUnit(me, types[i], -1500.0f + 300.0f * i, 0.0f, 270.0f));
    footman = units[0]; peasant = units[1]; wisp = units[2]; ghoul = units[3]; paladin = units[4]; gryphon = units[5]; hall = units[9];
    mine = Jass::CreateUnit(Jass::Player(15), 'ngol', 1200.0f, 1100.0f, 270.0f); prey = Jass::CreateUnit(foe, 'hhou', -1500.0f, -700.0f, 270.0f);
    Jass::UnitAddAbility(footman, 'AIdf');
}
void Look() { for (uint i = 0; i < units.length(); i++) { Mark(units[i]); Ranges(names[i], units[i]); Armour(names[i], units[i]); Gathers(names[i], units[i]); Goes(names[i], units[i]); } }
void SetRanges() { for (int k = 0; k < 4; k++) { Doing("range " + k); Jass::UnitInventorySetRange(paladin, k, 300.0f + 100.0f * k); Mark(paladin); Ranges("set " + k, paladin); } Doing("no bag"); Jass::UnitInventorySetRange(peasant, 0, 300.0f); Jass::UnitInventorySetRange(paladin, 7, 300.0f); Ranges("no bag", peasant); }
void SetGathers() {
    array<unit> g = {peasant, wisp, ghoul, footman}; array<string> n = {"peasant", "wisp", "ghoul", "footman"};
    for (uint i = 0; i < g.length(); i++) { unit u = g[i];
        Doing(n[i] + " has"); Jass::SetUnitResourceCurrent(u, 7); Gathers(n[i] + " has 7", u); for (int k = 0; k < 2; k++) { Doing(n[i] + " holds"); Jass::SetUnitResourceCapacity(u, k, 33 + k); Gathers(n[i] + " holds more", u); Doing(n[i] + " a time"); Jass::SetUnitResourcePerGather(u, k, 3 + k); Gathers(n[i] + " a time", u); }
        Doing(n[i] + " each"); Jass::SetUnitResourceGatherInterval(u, 2.5f); Gathers(n[i] + " each", u); }
}
void SetGoes() {
    unit u = footman; Doing("turning only"); Jass::UnitAllowTurningOnly(u); Mark(u); Goes("turning", u); Jass::UnitAllowMove(u); Mark(u); Goes("moving", u);
    for (int k = 0; k < 2; k++) { Doing("limit"); Jass::SetUnitPathingLimit(u, k, 200 + k); Mark(u); Goes("limit " + k, u); Jass::SetUnitPathingLimit(u, k, -5); Goes("no limit " + k, u); Jass::SetUnitPathingLimit(u, k, 0); Goes("limit 0", u); Jass::SetUnitPathingLimit(u, k, -1); }
    Doing("collision"); Jass::SetUnitCollisionType(u, Jass::COLLISION_TYPE_AIR); Mark(u); Goes("collides in the air", u); Jass::SetUnitCollisionType(u, Jass::COLLISION_TYPE_FOOT); Goes("collides afoot", u);
    Doing("ai"); Jass::SetUnitPathingAIType(u, Jass::PATHING_AI_TYPE_FLY); Mark(u); Goes("ai flies", u); Jass::SetUnitPathingAIType(u, Jass::PATHING_AI_TYPE_FOOT); Goes("ai afoot", u);
    Doing("path"); Jass::SetUnitPathingType(u, Jass::PATHING_TYPE_FLYABILITY); Mark(u); Goes("path flies", u); Jass::SetUnitPathingType(u, Jass::PATHING_TYPE_WALKABILITY); Goes("path walks", u);
    for (int k = 0; k < 8; k++) { Jass::SetUnitPathingType(u, Jass::ConvertPathingType(k)); I("path" + k, Jass::GetHandleId(Jass::GetUnitPathingType(u))); } End("paths"); Jass::SetUnitPathingType(u, Jass::PATHING_TYPE_WALKABILITY); Doing("over"); Jass::SetUnitOverheadOffset(u, 50.0f); Mark(u); Goes("over 50", u);
}
void Place(const string &in w, unit u) { R("x", Jass::GetUnitX(u)); R("y", Jass::GetUnitY(u)); R("fly", Jass::GetUnitFlyHeight(u)); R("face", Jass::GetUnitFacing(u)); End("  " + w); }
void Placed() {
    unit u = ghoul; Jass::IssuePointOrder(u, "move", 0.0f, 1500.0f); Doing("place"); Jass::SetUnitPositionEx(u, false, true, 100.0f, 700.0f, 90.0f); Place("placed", u); I("order", Jass::GetUnitCurrentOrder(u)); Jass::SetUnitPositionEx(u, true, false, 200.0f, 700.0f, 0.0f); Place("placed again", u); I("order", Jass::GetUnitCurrentOrder(u));
    Jass::SetUnitPositionEx(u, true, true, 1200.0f, 1100.0f, 0.0f); Place("placed in a mine", u); Jass::SetUnitPositionEx(u, true, false, 1200.0f, 1100.0f, 0.0f); Place("placed in it all the same", u); Jass::SetUnitPosition(u, 0.0f, 700.0f);
    Doing("face"); Jass::SetUnitFacingEx(u, 30.0f, true); Place("faces 30", u); Jass::SetUnitFacingEx(u, 120.0f, false); Place("turns to 120", u);
}
void PlacedThen() { Place("turned", ghoul); }
void Queue() {
    unit u = gryphon; Jass::BlzQueuePointOrderById(u, 851986, 1000.0f, 300.0f); Jass::BlzQueuePointOrderById(u, 851983, -1000.0f, 300.0f); Jass::BlzQueuePointOrderById(u, 851986, 1000.0f, -300.0f); Jass::BlzQueuePointOrderById(u, 851983, 0.0f, -300.0f); Doing("orders"); Orders("four", u);
}
void Reversed() { unit u = gryphon; Doing("reversed"); Jass::UnitReverseOrders(u); Orders("reversed", u); }
void Queued() {
    unit u = gryphon; Doing("removed"); B("removed", Jass::UnitRemoveOrderByIndex(u, 1)); Orders("removed 1", u); Orders("removed none", u);
    B("removed", Jass::UnitRemoveOrderByOrderId(u, 851986, false)); Orders("removed a move", u); B("removed", Jass::UnitRemoveOrderByOrderId(u, 851986, true)); Orders("removed all moves", u); B("removed", Jass::UnitRemoveOrderByIndex(u, 0)); Orders("removed the first", u); B("null", Jass::UnitRemoveOrderByIndex(nil, 0)); Jass::UnitReverseOrders(nil); End("queued");
}
void Strike() {
    unit u = footman; Jass::SetUnitPosition(u, -1500.0f, -520.0f); Timers("before", u); Doing("attack"); Jass::UnitAttackTarget(u, prey, false, false); Mark(u); Timers("attacks", u); I("order", Jass::GetUnitCurrentOrder(u)); I("target", Jass::GetUnitTypeId(Jass::GetUnitTargetUnit(u))); End("strikes"); }
void Struck() {
    unit u = footman; Timers("struck", u); R("prey", Jass::GetWidgetLife(prey)); Mark(u); Doing("times"); Jass::SetUnitAttackRemainingCooldown(u, 5.0f); Timers("cooldown 5", u); Jass::SetUnitAttackRemainingDamagePoint(u, 4.0f); Timers("point 4", u); Jass::SetUnitAttackRemainingBackswing(u, 3.0f); Timers("backswing 3", u);
    for (int t = 0; t < 4; t++) { Doing("timer"); Jass::SetUnitAttackTimerTimeByIndex(u, 1, t, 2.0f + t); Timers("cooldown's " + t, u); } }
void Cut() { unit u = footman; Timers("later", u); R("prey", Jass::GetWidgetLife(prey)); Doing("restart"); B("restart", Jass::UnitAttackRestart(u)); Timers("restarted", u); Doing("finish"); B("finish", Jass::UnitAttackFinish(u)); Timers("finished", u); R("prey", Jass::GetWidgetLife(prey)); Doing("cancel"); B("cancel", Jass::UnitAttackCancel(u)); Timers("cancelled", u); I("order", Jass::GetUnitCurrentOrder(u)); B("null", Jass::UnitAttackCancel(nil)); B("none", Jass::UnitAttackCancel(peasant)); B("none", Jass::UnitAttackRestart(peasant)); B("none", Jass::UnitAttackFinish(peasant)); End("cut"); }
void Far() { unit u = gryphon; Doing("instant"); R("prey", Jass::GetWidgetLife(prey)); Jass::UnitAttackTarget(u, prey, true, true); R("prey", Jass::GetWidgetLife(prey)); Jass::UnitAttackTargetPoint(u, 0.0f, 0.0f, true, true); Jass::UnitAttackTargetPointZ(u, 0.0f, 0.0f, 100.0f, true, true); I("order", Jass::GetUnitCurrentOrder(u)); End("instant"); }
void FarThen() { R("prey", Jass::GetWidgetLife(prey)); End("instant then"); }
void Bag() {
    unit u = paladin; item it = Jass::CreateItem('rat9', 0.0f, 0.0f); Doing("slot"); B("to 3", Jass::UnitAddItemToSlot(u, it, 3)); for (int k = 0; k < 6; k++) I("" + k, Jass::GetItemTypeId(Jass::UnitItemInSlot(u, k))); item more = Jass::CreateItem('rde1', 0.0f, 0.0f); B("to 3 again", Jass::UnitAddItemToSlot(u, more, 3)); B("to 9", Jass::UnitAddItemToSlot(u, more, 9)); B("none", Jass::UnitAddItemToSlot(u, nil, 2)); B("to a peasant", Jass::UnitAddItemToSlot(peasant, more, 0)); B("the same to 0", Jass::UnitAddItemToSlot(u, it, 0)); for (int k = 0; k < 6; k++) I("" + k, Jass::GetItemTypeId(Jass::UnitItemInSlot(u, k))); End("slots");
}
void Morphed() {
    unit u = peasant; Jass::SetUnitState(u, Jass::UNIT_STATE_LIFE, 110.0f); I("was", Jass::GetUnitTypeId(u)); Doing("morph"); Jass::MorphUnitToTypeId(u, 'hkni'); I("is", Jass::GetUnitTypeId(u)); R("life", Jass::GetUnitState(u, Jass::UNIT_STATE_LIFE)); R("of", Jass::GetUnitState(u, Jass::UNIT_STATE_MAX_LIFE)); I("harvests", Jass::GetUnitAbilityLevel(u, 'Ahar')); text += Jass::GetUnitName(u); End("morphed");
    Doing("type"); Jass::SetUnitTypeId(ghoul, 'uabo'); I("is", Jass::GetUnitTypeId(ghoul)); R("of", Jass::GetUnitState(ghoul, Jass::UNIT_STATE_MAX_LIFE)); text += Jass::GetUnitName(ghoul); End("typed");
}
void Rest() {
    Doing("raise"); unit u = Jass::CreateUnit(me, 'hrif', 900.0f, -900.0f, 0.0f); Jass::KillUnit(u); location l = Jass::Location(700.0f, -900.0f); B("raised", Jass::ReviveUnitLoc(u, l)); Place("raised", u); Jass::RemoveLocation(l);
    Doing("upgrades"); Jass::SetPlayerTechResearched(me, 'Rhar', 2); R("armour", Jass::GetUnitArmour(footman)); Jass::UnitUnapplyUpgrades(footman); R("unapplied", Jass::GetUnitArmour(footman)); Jass::UnitApplyUpgrades(footman); R("applied", Jass::GetUnitArmour(footman)); Jass::UnitApplyUpgrades(footman); R("twice", Jass::GetUnitArmour(footman)); End("upgrades");
    Doing("cycle"); R("sight", Jass::GetUnitCurrentSight(footman)); Jass::ChangeUnitTimeCycle(footman, false); Jass::ChangeUnitTimeCycle(footman, true); Doing("contact"); Jass::UnitCallForHelp(footman, prey, false); Doing("flash"); Jass::UnitFlashFog(footman, 1, 2.0f); Doing("bar"); Jass::UpdateUnitInfoBar(footman); End("rest");
}
// What resists magic: Elune's grace, runed bracers, both, resistant skin.
void Resists() {
    unit u = gryphon; Jass::UnitAddAbility(u, 'Aegr'); Mark(u); Armour("grace", u); Jass::UnitAddAbility(u, 'AIsr'); Mark(u); Armour("grace and bracers", u); Jass::UnitRemoveAbility(u, 'Aegr'); Armour("bracers", u); Jass::UnitRemoveAbility(u, 'AIsr'); Jass::UnitAddAbility(u, 'ACrk'); Armour("skin", u); Jass::UnitRemoveAbility(u, 'ACrk');
    Jass::UnitAddAbility(footman, 'AId5'); Armour("ring of 5", footman); Jass::UnitRemoveAbility(footman, 'AId5'); Jass::BlzSetUnitArmor(footman, -5.0f); Armour("armour -5", footman); Jass::BlzSetUnitArmor(footman, 2.0f);
}
void Wait() {}
int step = 0;
unit porter; item far;
// An item 500 away, taken with no step by one that reaches 600.
void Reach() { porter = Jass::CreateUnit(me, 'Hpal', 1500.0f, 1500.0f, 0.0f); far = Jass::CreateItem('rde1', 1000.0f, 1500.0f); Jass::UnitInventorySetRange(porter, 0, 600.0f); Jass::UnitInventorySetRange(porter, 1, 700.0f); Jass::IssueTargetOrder(porter, "smart", far); }
void Reached() { B("has it", Jass::UnitHasItem(porter, far)); R("x", Jass::GetUnitX(porter)); R("drops from", Jass::UnitInventoryGetRange(porter, 1)); Jass::UnitDropItemPoint(porter, far, 1500.0f, 900.0f); End("reached"); }
void Dropped() { B("has it", Jass::UnitHasItem(porter, far)); R("y", Jass::GetUnitY(porter)); R("its y", Jass::GetItemY(far)); End("dropped"); }
array<unit> hits, preys;
// A mortar strikes the ground a house stands on: at once, then by an order; a footman can't.
unit mortar, house;
void Ground() {
    mortar = Jass::CreateUnit(me, 'hmtm', 1700.0f, -1700.0f, 180.0f); house = Jass::CreateUnit(foe, 'hhou', 1000.0f, -1700.0f, 0.0f); Jass::SetWidgetLife(house, 400.0f);
    Jass::UnitAttackTargetPoint(mortar, 1000.0f, -1700.0f, false, true); Jass::UnitAttackTargetPoint(hits[0], 1000.0f, -1700.0f, false, true); R("house", Jass::GetWidgetLife(house)); I("order", Jass::GetUnitCurrentOrder(mortar)); End("ground");
}
void Grounded() { B("hurt", Jass::GetWidgetLife(house) < 400.0f); I("order", Jass::GetUnitCurrentOrder(mortar)); Jass::SetWidgetLife(house, 400.0f); End("grounded"); }
// No fight on when the game's saved.
void Quiet() { for (int k = 0; k < 4; k++) { Jass::RemoveUnit(hits[k]); Jass::RemoveUnit(preys[k]); } Jass::RemoveUnit(mortar); Jass::RemoveUnit(gryphon); Jass::RemoveUnit(prey); Jass::IssueImmediateOrder(footman, "stop"); }
// (By a timer of its own: one that saves runs its turn again once loaded. The porter's ranges go with the save.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("unit-ways.w3z"); }); }
// A footman and a rifleman near their houses, both again far off.
void Range() {
    for (int k = 0; k < 4; k++) {
        preys.insertLast(Jass::CreateUnit(foe, 'hhou', 600.0f - 600.0f * k, -1700.0f, 0.0f));
        hits.insertLast(Jass::CreateUnit(me, k % 2 == 0 ? 'hfoo' : 'hrif', k == 0 ? 600.0f : k == 1 ? 0.0f : k == 2 ? -600.0f : -900.0f, k == 0 || k == 3 ? -1500.0f : 1500.0f, 0.0f));
        Jass::SetUnitBaseDamageByIndex(hits[k], 0, 39); Jass::SetUnitDamageDicesSideByIndex(hits[k], 0, 1); Jass::SetUnitDamageDicesByIndex(hits[k], 0, 1);
    }
}
void Shoot(bool far, bool now) {
    for (int k = 0; k < 4; k++) Jass::SetWidgetLife(preys[k], 400.0f);
    for (int k = 0; k < 4; k++) { Jass::UnitAttackTarget(hits[k], preys[k], far, now); R("" + k, Jass::GetWidgetLife(preys[k])); }
    End("shot " + (far ? "far " : "") + (now ? "now" : ""));
}
void Shot() { Shoot(true, true); }
void Shot2() { Shoot(false, true); }
void Shot3() { Shoot(false, false); }
void Hit() { for (int k = 0; k < 4; k++) R("" + k, Jass::GetWidgetLife(preys[k])); End("hit"); }
array<CallbackFunc@> all = {@Make, @Wait, @Look, @Resists, @SetRanges, @SetGathers, @SetGoes, @Placed, @Wait, @PlacedThen, @Queue, @Reversed, @Queued, @Strike, @Wait, @Struck, @Wait, @Wait, @Cut, @Far, @Wait, @Wait, @FarThen, @Wait, @Wait, @FarThen, @Bag, @Morphed, @Rest, @Range, @Wait, @Shot, @Shot2, @Shot3, @Wait, @Hit, @Ground, @Wait, @Wait, @Wait, @Grounded, @Wait, @Wait, @Wait, @Wait, @Grounded, @Quiet, @Wait, @Reach, @Wait, @Wait, @Saved, @Wait, @Reached, @Wait, @Wait, @Dropped};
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
