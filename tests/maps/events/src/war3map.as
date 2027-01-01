// UjAPI's EVENT_GAME_WIDGET_DEATH (src/game/widget_events.rs), its hashtables synced
// (src/game/reforged_input.rs), a unit's texts: the lines of
// Logs\\wc3run-events.txt, ours and UjAPI's compared.
array<string> lines;
string text = "";
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
string N(float r) { return Jass::R2SW(r, 1, 2); }
void R(const string &in w, float r) { text += w + " " + N(r) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void S(const string &in w, const string &in s) { text += w + " [" + s + "]; "; }
// (Where UjAPI falls: `lines.insertLast("doing: " + what); Write(); lines.removeLast();`.)
void Doing(const string &in what) {}


array<unit> made; hashtable kept; trigger told;

void Of(const string &in what, unit u) {
    S("uhab", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('uhab')));
    S("uabi", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('uabi')));
    S("uico", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('uico')));
    S("ussi", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('ussi')));
    S("umdl", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('umdl')));
    S("upor", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('upor')));
    End(what);
    S("ushu", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('ushu')));
    S("uubs", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('uubs')));
    S("uspa", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('uspa')));
    S("unam", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('unam')));
    S("upro", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('upro')));
    S("uprn", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('uprn')));
    S("uawt", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('uawt')));
    End(what);
    S("utip", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('utip')));
    End(what);
    S("utub", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('utub')));
    S("utpr", Jass::GetUnitStringField(u, Jass::ConvertUnitStringField('utpr')));
    End(what);
}
void Abilities(const string &in what, unit u) { S("uabi", Jass::GetUnitStringField(u, Jass::UNIT_SF_ABILITY_LIST)); S("uhab", Jass::GetUnitStringField(u, Jass::UNIT_SF_HERO_ABILITY_LIST)); End(what); }
void Make() {
    made.insertLast(Jass::CreateUnit(Jass::Player(0), 'hfoo', 0, 0, 0)); made.insertLast(Jass::CreateUnit(Jass::Player(0), 'Hpal', 200, 0, 0)); made.insertLast(Jass::CreateUnit(Jass::Player(1), 'hpea', 400, 0, 0)); made.insertLast(Jass::CreateUnit(Jass::Player(0), 'hkni', 600, 0, 0));
    for (uint i = 0; i < made.length(); i++) Jass::PauseUnit(made[i], true);
}
void Texts() { for (uint i = 0; i < made.length(); i++) Of(Jass::GetUnitName(made[i]), made[i]); Of("nil", nil); }
void AbilityLists() {
    Jass::UnitAddAbility(made[0], 'AHhb'); Jass::UnitRemoveAbility(made[0], 'Adef'); Abilities("one given, one taken", made[0]);
    Jass::SelectHeroSkill(made[1], 'AHhb'); Abilities("a skill learnt", made[1]);
    B("set", Jass::SetUnitStringField(made[3], Jass::UNIT_SF_ABILITY_LIST, "AHhb,Adef")); Abilities("set", made[3]); I("its", Jass::GetUnitAbilityLevel(made[3], 'AHhb')); Abilities("another of the type", Jass::CreateUnit(Jass::Player(0), 'hkni', 800, 0, 0)); End("the levels");
}
string W(widget w) { return w == nil ? "nil" : Jass::Id2String(Jass::GetHandleBaseTypeId(w)); }
string U(unit u) { return u == nil ? "nil" : Jass::GetUnitName(u); }
void Died() {
    S("widget", W(Jass::GetTriggerWidget())); S("unit", U(Jass::GetTriggerUnit())); S("dying", U(Jass::GetDyingUnit())); S("killer", U(Jass::GetKillingUnit())); I("player", Jass::GetTriggerPlayer() == nil ? -1 : Jass::GetPlayerId(Jass::GetTriggerPlayer()));
    I("event", Jass::GetHandleId(Jass::GetTriggerEventId())); S("item", Jass::GetItemName(Jass::GetTriggerItem())); B("destructable", Jass::GetTriggerDestructable() != nil); B("trigger", Jass::GetTriggeringTrigger() == told); I("life", int(Jass::GetWidgetLife(Jass::GetTriggerWidget()))); End("  died");
}
item it; destructable tree;
void Deaths() {
    told = Jass::CreateTrigger(); B("event", Jass::TriggerRegisterGameEvent(told, Jass::EVENT_GAME_WIDGET_DEATH) != nil); B("no trigger", Jass::TriggerRegisterGameEvent(nil, Jass::EVENT_GAME_WIDGET_DEATH) != nil); Jass::TriggerAddAction(told, @Died); End("registered");
    it = Jass::CreateItem('ratc', 0, 200); tree = Jass::CreateDestructable('LTlt', -640, 256, 270, 1, 0);
    unit x = Jass::CreateUnit(Jass::Player(1), 'hfoo', 0, 300, 0); Jass::KillUnit(x); End("killed");
    x = Jass::CreateUnit(Jass::Player(1), 'hfoo', 0, 300, 0); Jass::UnitDamageTarget(made[0], x, 9999, true, false, Jass::ATTACK_TYPE_CHAOS, Jass::DAMAGE_TYPE_NORMAL, Jass::WEAPON_TYPE_WHOKNOWS); End("by a footman");
    x = Jass::CreateUnit(Jass::Player(1), 'hhou', 0, 700, 0); Jass::KillUnit(x); End("a building");
    x = Jass::CreateUnit(Jass::Player(1), 'Hamg', 0, 300, 0); Jass::SetWidgetLife(x, 0); End("a hero");
    x = Jass::CreateUnit(Jass::Player(1), 'hfoo', 0, 300, 0); Jass::RemoveUnit(x); End("removed");
}
void Others() {
    Jass::UnitDamageTarget(made[0], it, 9999, true, false, Jass::ATTACK_TYPE_CHAOS, Jass::DAMAGE_TYPE_NORMAL, Jass::WEAPON_TYPE_WHOKNOWS); End("an item");
    Jass::KillDestructable(tree); End("a tree"); item o = Jass::CreateItem('ratc', 0, 200); Jass::SetWidgetLife(o, 0); End("an item by its life"); Jass::RemoveItem(Jass::CreateItem('ratc', 0, 200)); End("an item removed");
}
void Off() { Jass::DisableTrigger(told); Jass::KillUnit(Jass::CreateUnit(Jass::Player(1), 'hfoo', 0, 300, 0)); End("off"); Jass::EnableTrigger(told); }
void Came() {
    came++;
    hashtable h = Jass::GetSyncSavedHashtable(); int a = Jass::GetSyncSavedParentKey(); int b = Jass::GetSyncSavedChildKey();
    B("the table", h == kept); I("type", Jass::GetHandleId(Jass::GetSyncSavedVariableType())); I("a", a); I("b", b); I("player", Jass::GetTriggerPlayer() == nil ? -1 : Jass::GetPlayerId(Jass::GetTriggerPlayer())); I("sent by", Jass::GetTriggerSyncPlayer() == nil ? -1 : Jass::GetPlayerId(Jass::GetTriggerSyncPlayer())); I("event", Jass::GetHandleId(Jass::GetTriggerEventId())); S("prefix", Jass::GetTriggerSyncPrefix());
    I("integer", Jass::LoadInteger(kept, a, b)); R("real", Jass::LoadReal(kept, a, b)); S("string", Jass::LoadStr(kept, a, b)); B("boolean", Jass::LoadBoolean(kept, a, b)); S("unit", U(Jass::LoadUnitHandle(kept, a, b))); End("  came");
}
void Sync() {
    kept = Jass::InitHashtable(); hashtable other = Jass::InitHashtable(); trigger t = Jass::CreateTrigger(); B("event", Jass::TriggerRegisterPlayerHashtableDataSyncEvent(t, Jass::Player(0), kept) != nil); B("no table", Jass::TriggerRegisterPlayerHashtableDataSyncEvent(t, Jass::Player(0), nil) != nil); Jass::TriggerAddAction(t, @Came); End("registered");
    Jass::SaveInteger(kept, 1, -2, -77); Jass::SaveReal(kept, 1, 3, 1.25f); Jass::SaveStr(kept, 1, 4, "words, of any kind"); Jass::SaveBoolean(kept, 1, 5, true); Jass::SaveUnitHandle(kept, 1, 6, made[1]); Jass::SaveInteger(other, 1, 1, 5);
    Jass::SyncSavedInteger(kept, 1, -2); Jass::SyncSavedReal(kept, 1, 3); Jass::SyncSavedString(kept, 1, 4); Jass::SyncSavedBoolean(kept, 1, 5); Jass::SyncSavedHandle(kept, 1, 6); Jass::SyncSavedInteger(other, 1, 1); Jass::SyncSavedInteger(kept, 9, 9); Jass::SyncSavedInteger(nil, 1, 1);
    Jass::SaveInteger(kept, 1, -2, 5); want = 6; End("sent");
}
void Wait() {}
// What's sent comes by the net's turns, not by the map's clock: waited for (5 s
// at the most: UjAPI's don't come in the emulator).
int came = 0, want = 0, tries = 0;
void Arrive() { if (came < want && ++tries < 100) step--; }
void Synced() { I("integer", Jass::LoadInteger(kept, 1, -2)); End("after"); }
void Saved() { Jass::SaveGame("events.w3z"); }
void Loaded() { Jass::KillUnit(made[2]); Jass::SyncSavedReal(kept, 1, 3); want = 7; End("after the save"); }
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-events.txt");
}
int step = 0;
array<CallbackFunc@> all = {@Make, @Texts, @AbilityLists, @Deaths, @Others, @Off, @Sync, @Arrive, @Synced, @Saved, @Wait, @Wait, @Loaded, @Arrive, @Wait};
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
void main() { Jass::TimerStart(Jass::CreateTimer(), 0.05f, true, @Next); }
