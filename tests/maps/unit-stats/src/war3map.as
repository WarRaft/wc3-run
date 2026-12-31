// UjAPI's natives of a unit's attacks, armour, speed, growth, items, of a
// damage's record, of widgets and time (src/game/unit_stats.rs): the lines of
// Logs\\wc3run-unit-stats.txt, ours and UjAPI's compared.
array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-unit-stats.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void S(const string &in w, const string &in s) { text += w + " [" + s + "]; "; }
// On: where UjAPI falls is the last line (ujapi/lines.txt is so made: it
// falls as a damage's record is changed).
bool careful = false;
void Doing(const string &in what) { if (!careful) return; lines.insertLast("doing " + what); Write(); lines.removeLast(); }

array<string> names = {"footman", "archer", "paladin", "house", "peasant", "gryphon", "null"};
array<int> types = {'hfoo', 'earc', 'Hpal', 'hhou', 'hpea', 'hgry', 0};
array<unit> units;
player me = Jass::Player(0);
player foe = Jass::Player(1);

void Attack(const string &in w, unit u) {
    for (int k = -1; k < 3; k++) {
        Doing(w + " attack " + k);
        I("type", Jass::GetHandleId(Jass::GetUnitAttackTypeByIndex(u, k))); I("weapon", Jass::GetHandleId(Jass::GetUnitWeaponTypeByIndex(u, k))); I("sound", Jass::GetUnitWeaponSoundByIndex(u, k));
        I("base", Jass::GetUnitBaseDamageByIndex(u, k)); I("bonus", Jass::GetUnitBonusDamageByIndex(u, k)); I("sides", Jass::GetUnitDamageDicesSideByIndex(u, k)); I("dices", Jass::GetUnitDamageDicesByIndex(u, k));
        I("least", Jass::GetUnitMinimumDamageByIndex(u, k)); I("most", Jass::GetUnitMaximumDamageByIndex(u, k));
        R("range", Jass::GetUnitAttackRangeByIndex(u, k)); R("cooldown", Jass::GetUnitAttackCooldownByIndex(u, k)); R("backswing", Jass::GetUnitBackswingPointByIndex(u, k)); R("point", Jass::GetUnitDamagePointByIndex(u, k));
        End("  attack " + k);
    }
    Doing(w + " attacks"); R("speed", Jass::GetUnitAttackSpeed(u)); I("enabled", Jass::GetUnitAttacksEnabledIndex(u));
    R("cooldown", Jass::GetUnitAttackRemainingCooldown(u)); R("point", Jass::GetUnitAttackRemainingDamagePoint(u)); R("backswing", Jass::GetUnitAttackRemainingBackswing(u)); End("  attacks");
}
void Body(const string &in w, unit u) {
    Doing(w + " armour"); I("type", Jass::GetHandleId(Jass::GetUnitArmourType(u))); R("armour", Jass::GetUnitArmour(u)); R("total", Jass::GetUnitTotalDamageReduction(u)); End("  armour");
    Doing(w + " speed"); R("base", Jass::GetUnitBaseMoveSpeed(u)); R("bonus", Jass::GetUnitBonusMoveSpeed(u)); R("percent", Jass::GetUnitBonusMoveSpeedPercent(u)); R("total", Jass::GetUnitTotalMoveSpeed(u)); R("turn", Jass::GetUnitTurnRate(u)); R("sight", Jass::GetUnitCurrentSight(u)); End("  speed");
    Doing(w + " growth"); R("life", Jass::GetUnitLifeRegen(u)); B("on", Jass::IsUnitLifeRegenEnabled(u)); R("mana", Jass::GetUnitManaRegen(u)); B("on", Jass::IsUnitManaRegenEnabled(u)); R("has", Jass::GetUnitState(u, Jass::UNIT_STATE_MANA)); End("  growth");
    Doing(w + " items"); I("slots", Jass::GetUnitItemSlots(u)); I("size", Jass::UnitInventorySize(u)); End("  items");
    Doing(w + " hero"); I("primary", Jass::GetHandleId(Jass::GetHeroPrimaryAttribute(u))); I("xp", Jass::GetHeroExperienceCurrent(u)); for (int k = -1; k < 13; k += 2) I("" + k, Jass::GetHeroExperienceRequiredAt(u, k)); End("  hero");
}
void Look() {
    for (uint i = 0; i < units.length(); i++) {
        string w = names[i]; unit u = units[i];
        Doing(w); I("type", Jass::GetWidgetTypeId(u)); S("name", Jass::GetWidgetName(u)); End(w);
        Attack(w, u); Body(w, u);
    }
}
void Make() {
    Jass::FogEnable(false); Jass::FogMaskEnable(false);
    for (uint i = 0; i < types.length(); i++) units.insertLast(types[i] == 0 ? nil : Jass::CreateUnit(me, types[i], -600.0f + 200.0f * i, 0.0f, 90.0f));
    Jass::SetHeroLevel(units[2], 3, false);
}
void Widgets() {
    item it = Jass::CreateItem('rat9', 0.0f, -300.0f); destructable d = Jass::CreateDestructable('LTlt', 0.0f, 600.0f, 0.0f, 1.0f, 0);
    Doing("item"); I("type", Jass::GetWidgetTypeId(it)); S("name", Jass::GetWidgetName(it)); End("item");
    Doing("tree"); I("type", Jass::GetWidgetTypeId(d)); S("name", Jass::GetWidgetName(d)); End("tree");
    unit u = units[2]; Jass::UnitAddItem(u, it); item two = Jass::CreateItem('rat9', 0.0f, 0.0f); Jass::UnitAddItem(u, two);
    Doing("carried"); B("first", Jass::GetUnitItem(u, 'rat9') == it); B("none", Jass::GetUnitItem(u, 'rat6') == nil); B("any", Jass::GetUnitItem(u, 0) == nil); B("null", Jass::GetUnitItem(nil, 'rat9') == nil);
    for (int k = -1; k < 3; k++) { item g = Jass::GetUnitItemEx(u, 'rat9', k); S("" + k, g == nil ? "nil" : g == it ? "it" : "two"); } End("carried");
}
void Sets() {
    unit u = units[0];
    Doing("set attack"); Jass::SetUnitBaseDamageByIndex(u, 0, 50); Jass::SetUnitBonusDamageByIndex(u, 0, 7); Jass::SetUnitDamageDicesByIndex(u, 0, 3); Jass::SetUnitDamageDicesSideByIndex(u, 0, 5); Jass::SetUnitAttackRangeByIndex(u, 0, 321.0f); Jass::SetUnitAttackCooldownByIndex(u, 0, 0.9f); Jass::SetUnitBackswingPointByIndex(u, 0, 0.4f); Jass::SetUnitDamagePointByIndex(u, 0, 0.3f);
    Jass::SetUnitAttackTypeByIndex(u, 0, Jass::ATTACK_TYPE_CHAOS); Jass::SetUnitWeaponTypeByIndex(u, 0, Jass::ConvertWeaponType(3)); Jass::SetUnitWeaponSoundByIndex(u, 0, 5); Attack("footman set", u);
    Doing("set the other"); Jass::SetUnitBaseDamageByIndex(u, 1, 60); Jass::SetUnitBaseDamageByIndex(u, 2, 70); Jass::SetUnitBaseDamageByIndex(u, -1, 80); Jass::SetUnitAttackRangeByIndex(u, 1, 55.0f); Attack("footman set 1", u);
    Doing("set odd"); Jass::SetUnitBaseDamageByIndex(u, 0, -9); Jass::SetUnitDamageDicesByIndex(u, 0, -2); Jass::SetUnitAttackCooldownByIndex(u, 0, -1.0f); Jass::SetUnitAttackSpeed(u, 2.5f); Attack("footman odd", u); Jass::SetUnitAttackSpeed(u, -1.0f); R("speed", Jass::GetUnitAttackSpeed(u)); Jass::SetUnitAttackSpeed(u, 9.0f); R("speed", Jass::GetUnitAttackSpeed(u)); Jass::SetUnitAttackSpeed(u, 1.0f); R("speed", Jass::GetUnitAttackSpeed(u)); End("odd speeds");
    u = units[2]; Doing("set hero"); Jass::SetUnitBaseDamageByIndex(u, 0, 50); Attack("paladin set", u); Jass::SetUnitBonusDamageByIndex(u, 0, 11); Jass::SetHeroStr(u, 40, true); Attack("paladin stronger", u);
    Doing("primary"); Jass::SetHeroPrimaryAttribute(u, Jass::HERO_ATTRIBUTE_AGI); Attack("paladin agile", u); Body("paladin agile", u); Jass::SetHeroPrimaryAttribute(u, Jass::HERO_ATTRIBUTE_STR); Attack("paladin strong", u);
    u = units[1]; Doing("set body"); Jass::SetUnitArmourType(u, Jass::DEFENSE_TYPE_DIVINE); Jass::SetUnitArmour(u, 12.5f); Jass::SetUnitBaseMoveSpeed(u, 400.0f); Body("archer set", u); Jass::SetUnitBonusMoveSpeedPercent(u, 0.25f); Jass::SetUnitCurrentSight(u, 700.0f); Jass::SetUnitTurnRate(u, 0.2f); Body("archer faster", u); Jass::SetUnitArmour(u, -5.0f); Jass::SetUnitBaseMoveSpeed(u, 9000.0f); Body("archer odd", u);
    u = units[2]; Doing("set growth"); Jass::SetUnitState(u, Jass::UNIT_STATE_LIFE, 100.0f); Jass::SetUnitState(u, Jass::UNIT_STATE_MANA, 10.0f); Jass::SetUnitLifeRegen(u, 20.0f); Jass::SetUnitManaRegen(u, 10.0f); Body("paladin grows", u);
    u = units[0]; Jass::SetUnitState(u, Jass::UNIT_STATE_LIFE, 100.0f); Jass::SetUnitLifeRegen(u, 30.0f); Jass::SetUnitLifeRegenEnabled(u, false); Jass::SetUnitManaRegen(u, 4.0f); Body("footman grows", u);
    Doing("set items"); u = units[2]; Jass::UnitInventorySetSize(u, 3); Body("paladin 3", u); Jass::UnitInventorySetSize(u, 12); Body("paladin 12", u); Jass::SetUnitItemSlots(u, 4); Body("paladin 4", u); Jass::SetUnitItemSlots(units[0], 2); Body("footman 2", units[0]); Jass::UnitInventorySetSize(u, -1); I("less", Jass::UnitInventorySize(u)); Jass::UnitInventorySetSize(u, 6); I("six", Jass::UnitInventorySize(u)); End("sizes");
}
// Between the steps: a timer that saves the game runs again as it's loaded
// (docs/saves.md). The fight over: the game's random numbers after a load are
// others each time.
void Peace() { Jass::RemoveUnit(struck); }
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("unit-stats.w3z"); }); }
void Kept() { Attack("paladin kept", units[2]); Body("paladin kept", units[2]); Attack("footman kept", units[0]); Body("footman kept", units[0]); Body("archer kept", units[1]); }
void Grown() {
    Jass::StartFogHeartbeat(true, 0.45f); Jass::StartPathingHeartbeat(true, 0.05f);
    unit u = units[2]; R("life", Jass::GetUnitState(u, Jass::UNIT_STATE_LIFE)); R("mana", Jass::GetUnitState(u, Jass::UNIT_STATE_MANA)); u = units[0]; R("footman", Jass::GetUnitState(u, Jass::UNIT_STATE_LIFE)); End("after 3 s");
    Jass::SetUnitLifeRegenEnabled(units[0], true); Jass::SetUnitLifeRegenEnabled(units[2], false); Jass::SetUnitManaRegenEnabled(units[2], false); Body("paladin stopped", units[2]); Body("footman again", units[0]);
}

unit struck; unit striker; int hits = 0; bool changing = false;
void Hurt() {
    if (++hits > 16) return;
    Doing("hit " + hits); R("damage", Jass::GetEventDamage()); I("flags", Jass::GetEventDamageFlags()); for (int k = 1; k < 2048; k *= 2) if (Jass::GetEventDamageIsFlag(k)) I("is", k); B("none", Jass::GetEventDamageIsFlag(0)); B("actual", Jass::GetEventDamageIsFlag(1073741824));
    I("type flags", Jass::GetEventDamageTypeFlags()); B("attack", Jass::GetEventIsAttack()); B("asked", Jass::GetEventIsAttackEx(false)); B("actual", Jass::GetEventIsAttackEx(true)); B("ranged", Jass::GetEventIsRanged());
    R("pre", Jass::GetEventPreDamage()); End("hit " + hits);
    if (!changing) return;
    B("set flag", Jass::SetEventDamageFlag(4, true)); I("flags", Jass::GetEventDamageFlags()); B("off", Jass::SetEventDamageFlag(4, false)); I("flags", Jass::GetEventDamageFlags()); I("type flags", Jass::GetEventDamageTypeFlags());
    B("type flags", Jass::SetEventDamageTypeFlags(16)); I("", Jass::GetEventDamageTypeFlags()); I("type", Jass::GetHandleId(Jass::GetEventDamageType())); Jass::SetEventPreDamage(33.0f); R("pre", Jass::GetEventPreDamage()); R("damage", Jass::GetEventDamage()); End("  changed");
}
void Hits() {
    striker = Jass::CreateUnit(foe, 'hfoo', 900.0f, 900.0f, 0.0f); struck = Jass::CreateUnit(me, 'ogru', 1000.0f, 900.0f, 180.0f);
    trigger t = Jass::CreateTrigger(); Jass::TriggerRegisterUnitEvent(t, struck, Jass::EVENT_UNIT_DAMAGED); Jass::TriggerAddAction(t, @Hurt);
    for (int k = 0; k < 4; k++) { float was = Jass::GetUnitState(struck, Jass::UNIT_STATE_LIFE); Jass::UnitDamageTarget(striker, struck, 40.0f, (k & 1) != 0, (k & 2) != 0, Jass::ATTACK_TYPE_MELEE, Jass::DAMAGE_TYPE_NORMAL, nil); R("lost", was - Jass::GetUnitState(struck, Jass::UNIT_STATE_LIFE)); }
    changing = true; float was = Jass::GetUnitState(struck, Jass::UNIT_STATE_LIFE); Jass::UnitDamageTarget(striker, struck, 40.0f, true, false, Jass::ATTACK_TYPE_MELEE, Jass::DAMAGE_TYPE_NORMAL, nil); R("changed: lost", was - Jass::GetUnitState(struck, Jass::UNIT_STATE_LIFE)); changing = false; End("hits");
    Jass::IssueTargetOrder(striker, "attack", struck); Jass::IssueTargetOrder(Jass::CreateUnit(foe, 'earc', 900.0f, 1300.0f, 0.0f), "attack", struck);
}
void Fighting() { R("cooldown", Jass::GetUnitAttackRemainingCooldown(striker)); R("point", Jass::GetUnitAttackRemainingDamagePoint(striker)); R("backswing", Jass::GetUnitAttackRemainingBackswing(striker)); for (int k = 0; k < 7; k++) for (int n = 0; n < 4; n++) R("" + k + "," + n, Jass::GetUnitAttackTimerTimeByIndex(striker, k, n)); End("fighting"); }

unit dead;
void Kill() { dead = Jass::CreateUnit(me, 'hfoo', -900.0f, 900.0f, 0.0f); B("alive", Jass::ReviveUnit(dead, 0.0f, 0.0f)); R("x", Jass::GetUnitX(dead)); Jass::KillUnit(dead); End("killed"); }
void Revive() {
    unit u = dead; Doing("revive"); B("corpse", Jass::IsUnitType(u, Jass::UNIT_TYPE_DEAD)); B("revived", Jass::ReviveUnit(u, -800.0f, 700.0f)); B("dead", Jass::IsUnitType(u, Jass::UNIT_TYPE_DEAD)); R("life", Jass::GetUnitState(u, Jass::UNIT_STATE_LIFE)); R("x", Jass::GetUnitX(u)); R("y", Jass::GetUnitY(u)); End("revived");
    B("moves", Jass::IssuePointOrder(u, "move", -600.0f, 700.0f)); B("null", Jass::ReviveUnit(nil, 0.0f, 0.0f)); Jass::KillUnit(units[2]); B("hero", Jass::ReviveUnit(units[2], -700.0f, -700.0f)); B("dead", Jass::IsUnitType(units[2], Jass::UNIT_TYPE_DEAD)); End("others");
}
void Revived() { R("x", Jass::GetUnitX(dead)); R("life", Jass::GetUnitState(dead, Jass::UNIT_STATE_LIFE)); I("order", Jass::GetUnitCurrentOrder(dead)); B("dead", Jass::IsUnitType(dead, Jass::UNIT_TYPE_DEAD)); End("a second after"); }

bool At(int t, float x, float y, int a, int b, int c, int d, int f) { return Jass::IsUnitPlaceableAtById(t, me, x, y, a, b, c, d, (f & 1) != 0, (f & 2) != 0, (f & 4) != 0, (f & 8) != 0, (f & 16) != 0, (f & 32) != 0); }
void Places() {
    Doing("places"); for (int f = 0; f < 64; f = f == 0 ? 1 : f * 2) { B("" + f + " free", At('hhou', -1000.0f, -1000.0f, 0, 0, 0, 0, f)); B("on the house", At('hhou', Jass::GetUnitX(units[3]), Jass::GetUnitY(units[3]), 0, 0, 0, 0, f)); B("on the footman", At('hhou', Jass::GetUnitX(units[0]), Jass::GetUnitY(units[0]), 0, 0, 0, 0, f)); B("away", At('hhou', 90000.0f, 0.0f, 0, 0, 0, 0, f)); End("place"); }
    for (int m = 1; m < 512; m *= 2) { B("" + m, At('hhou', -1000.0f, -1000.0f, 0, m, 0, 0, 1)); B("requires", At('hhou', -1000.0f, -1000.0f, 0, 0, 0, m, 1)); } End("masks"); B("mine", At('ngol', -1000.0f, -1000.0f, 0, 0, 0, 0, 1)); B("footman", At('hfoo', -1000.0f, -1000.0f, 0, 0, 0, 0, 1)); B("undead", At('uzig', -1000.0f, -1000.0f, 0, 0, 0, 0, 1)); B("nothing", At(0, -1000.0f, -1000.0f, 0, 0, 0, 0, 1)); End("kinds");
}
string Shape(const string &in s) { string o = ""; for (uint i = 0; i < s.length(); i++) { uint8 c = s[i]; o += c >= 48 && c <= 57 ? "0" : s.substr(i, 1); } return o; }
void Times() {
    for (int m = -1; m < 6; m++) { Doing("time " + m); S("local", Shape(Jass::GetTimeStamp(true, m))); S("utc", Shape(Jass::GetTimeStamp(false, m))); S("game", Shape(Jass::GetGameTimeStamp(false, m))); S("start", Shape(Jass::GetGameTimeStamp(true, m))); End("mode " + m); }
    Doing("heartbeats"); R("fog", Jass::GetFogHeartbeat()); R("pathing", Jass::GetPathingHeartbeat()); Jass::StartFogHeartbeat(true, 0.5f); Jass::StartPathingHeartbeat(true, 0.25f); R("fog", Jass::GetFogHeartbeat()); R("pathing", Jass::GetPathingHeartbeat()); Jass::StartFogHeartbeat(false, 0.0f); Jass::StartPathingHeartbeat(false, 0.0f); R("fog", Jass::GetFogHeartbeat()); R("pathing", Jass::GetPathingHeartbeat()); Jass::StartFogHeartbeat(true, 0.0f); Jass::StartPathingHeartbeat(true, 0.0f); R("fog", Jass::GetFogHeartbeat()); R("pathing", Jass::GetPathingHeartbeat()); End("heartbeats");
}
void Wait() {}
void Last() {
    // (UjAPI falls here.)
    Doing("no event"); I("flags", Jass::GetEventDamageFlags()); B("ranged", Jass::GetEventIsRanged()); R("pre", Jass::GetEventPreDamage()); B("set", Jass::SetEventDamageFlag(4, true)); End("no event");
    End("the end");
}

int step = 0;
array<CallbackFunc@> all = {@Make, @Look, @Widgets, @Sets, @Wait, @Wait, @Wait, @Wait, @Wait, @Wait, @Grown, @Hits, @Wait, @Wait, @Fighting, @Kill, @Wait, @Wait, @Wait, @Revive, @Wait, @Wait, @Revived, @Peace, @Saved, @Kept, @Places, @Times, @Last};
void Next() {
    step++;
    text = "";
    if (step <= int(all.length())) all[step - 1]();
    else {
        Write();
        Jass::DestroyTimer(Jass::GetExpiredTimer());
        // (The replay's written at the game's end.)
        Jass::TimerStart(Jass::CreateTimer(), 0.5f, false, function() { Jass::EndGame(false); });
    }
}
void main() { Jass::TimerStart(Jass::CreateTimer(), 0.5f, true, @Next); }
