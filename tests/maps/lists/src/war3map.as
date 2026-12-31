// UjAPI's lists of handles (src/game/handlelists.rs), its small natives of
// groups, units, items, timers: the lines of Logs\\wc3run-lists.txt, ours and
// UjAPI's compared.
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

handlelist list; array<unit> made; array<item> items; destructable tree; effect fx; group gr;

string Name(unit u) { return u == nil ? "nil" : Jass::Id2String(Jass::GetUnitTypeId(u)) + N(Jass::GetUnitX(u)); }
string NameI(item u) { return u == nil ? "nil" : Jass::Id2String(Jass::GetItemTypeId(u)) + N(Jass::GetItemX(u)); }
void Shown(const string &in what) {
    I("all", Jass::HandleListGetCount(list)); I("units", Jass::HandleListGetUnitCount(list)); I("items", Jass::HandleListGetItemCount(list));
    I("destructables", Jass::HandleListGetDestructableCount(list)); I("effects", Jass::HandleListGetEffectCount(list)); I("widgets", Jass::HandleListGetWidgetCount(list)); I("agents", Jass::HandleListGetAgentCount(list));
    I("+w3u", Jass::HandleListGetCountEx(list, '+w3u'));
    End(what);
    for (int i = 0; i < Jass::HandleListGetUnitCount(list); i++) text += Name(Jass::HandleListGetUnitByIndex(list, i)) + " ";
    text += "| ";
    for (int i = 0; i < Jass::HandleListGetItemCount(list); i++) text += NameI(Jass::HandleListGetItemByIndex(list, i)) + " ";
    End("  " + what);
}
bool Even() { I("asked", Jass::GetUnitTypeId(Jass::HandleListGetFilterUnit())); text += Name(Jass::GetFilterUnit()) + " "; return Jass::GetUnitTypeId(Jass::HandleListGetFilterUnit()) == 'hfoo'; }
bool ItemOnly() { text += NameI(Jass::HandleListGetFilterItem()) + "/" + NameI(Jass::GetFilterItem()) + " "; return true; }
void Each() { text += Name(Jass::HandleListGetEnumUnit()) + "/" + Name(Jass::GetEnumUnit()) + " "; }

void Make() { Doing("Make");
    list = Jass::HandleListCreate(); I("nil", list == nil ? 1 : 0); I("type", Jass::GetHandleBaseTypeId(list)); S("type", Jass::Id2String(Jass::GetHandleBaseTypeId(list)));
    End("made");
    for (int i = 0; i < 6; i++) made.insertLast(Jass::CreateUnit(Jass::Player(i % 2), i % 2 == 0 ? 'hfoo' : 'hpea', -600 + i * 100, 0, 0));
    for (int i = 0; i < 3; i++) items.insertLast(Jass::CreateItem('ratc', -600 + i * 100, 100));
    tree = Jass::CreateDestructable('LTlt', -640, 256, 270, 1, 0); fx = Jass::AddSpecialEffect("units\\human\\Footman\\Footman.mdl", -500, 0);
    Shown("empty");
}
void Kinds() { Doing("Kinds");
    S("unit", Jass::Id2String(Jass::GetHandleBaseTypeId(made[0]))); S("item", Jass::Id2String(Jass::GetHandleBaseTypeId(items[0]))); S("tree", Jass::Id2String(Jass::GetHandleBaseTypeId(tree)));
    S("effect", Jass::Id2String(Jass::GetHandleBaseTypeId(fx))); S("player", Jass::Id2String(Jass::GetHandleBaseTypeId(Jass::Player(0)))); S("group", Jass::Id2String(Jass::GetHandleBaseTypeId(Jass::CreateGroup())));
    S("timer", Jass::Id2String(Jass::GetHandleBaseTypeId(Jass::CreateTimer()))); S("trigger", Jass::Id2String(Jass::GetHandleBaseTypeId(Jass::CreateTrigger()))); S("location", Jass::Id2String(Jass::GetHandleBaseTypeId(Jass::Location(0, 0))));
    S("attached", Jass::Id2String(Jass::GetHandleBaseTypeId(Jass::AddSpecialEffectTarget("Abilities\\Spells\\Human\\DivineShield\\DivineShieldTarget.mdl", made[0], "origin")))); S("nil", Jass::Id2String(Jass::GetHandleBaseTypeId(nil))); S("rect", Jass::Id2String(Jass::GetHandleBaseTypeId(Jass::Rect(0, 0, 1, 1)))); S("hashtable", Jass::Id2String(Jass::GetHandleBaseTypeId(Jass::InitHashtable())));
    S("race", Jass::Id2String(Jass::GetHandleBaseTypeId(Jass::RACE_HUMAN)));
    End("kinds");
    S("unit", Jass::GetHandleBaseTypeName(made[0])); S("item", Jass::GetHandleBaseTypeName(items[0])); S("tree", Jass::GetHandleBaseTypeName(tree)); S("effect", Jass::GetHandleBaseTypeName(fx)); S("player", Jass::GetHandleBaseTypeName(Jass::Player(0))); S("nil", Jass::GetHandleBaseTypeName(nil)); S("race", Jass::GetHandleBaseTypeName(Jass::RACE_HUMAN));
    End("names");
}
void Added() { Doing("Added"); for (uint i = 0; i < made.length(); i++) Jass::HandleListAddHandle(list, made[i]); Shown("added"); }
void Twice() { Doing("Twice"); Jass::HandleListAddHandle(list, made[1]); Jass::HandleListAddHandle(list, nil); Jass::HandleListAddHandle(list, items[0]); Jass::HandleListAddHandle(list, tree); Jass::HandleListAddHandle(list, fx); Jass::HandleListAddHandle(list, Jass::Player(3)); Shown("one twice, a nil, others"); }
void Has() { Doing("Has"); B("unit", Jass::HandleListContainsHandle(list, made[0])); B("item 0", Jass::HandleListContainsHandle(list, items[0])); B("item 1", Jass::HandleListContainsHandle(list, items[1])); B("hfoo", Jass::HandleListContainsTypeId(list, 'hfoo')); B("hkni", Jass::HandleListContainsTypeId(list, 'hkni')); B("+w3u", Jass::HandleListContainsTypeId(list, '+w3u')); B("nil", Jass::HandleListContainsHandle(list, nil));
    B("-1", Jass::HandleListGetUnitByIndex(list, -1) == nil); B("99", Jass::HandleListGetUnitByIndex(list, 99) == nil); S("0", Jass::Id2String(Jass::GetHandleBaseTypeId(Jass::HandleListGetHandleByIndex(list, 0)))); S("+w3u 1", Name(Jass::HandleListGetUnitByIndex(list, 1))); End("has"); }
void Removed() { Doing("Removed"); Jass::HandleListRemoveHandle(list, made[1]); Shown("one removed"); }
void Gone() { Doing("Gone"); Jass::RemoveUnit(made[2]); Jass::KillUnit(made[3]); Shown("one gone, one dead, at once"); }
void GoneLater() { Doing("GoneLater"); Shown("a step after"); B("gone", Jass::IsHandleDestroyed(made[2])); B("dead", Jass::IsHandleDestroyed(made[3])); B("alive", Jass::IsHandleDestroyed(made[0])); B("nil", Jass::IsHandleDestroyed(nil)); End("destroyed"); }
void Emptied() { Doing("Emptied"); I("removed", Jass::HandleListRemoveEmpty(list)); Shown("the empty removed"); }
void Cleared() { Doing("Cleared"); Jass::HandleListClear(list); Shown("cleared"); }
void InRange() { Doing("InRange"); Jass::HandleListEnumUnitsInRange(list, -400, 0, 210, nil); Shown("units in range"); Jass::HandleListEnumUnitsInRange(list, -600, 0, 50, nil); Shown("and others"); }
void Filtered() { Doing("Filtered"); Jass::HandleListClear(list); Jass::HandleListEnumUnitsInRange(list, -400, 0, 1000, Jass::Filter(@Even)); End("asked of"); Shown("filtered"); }
void ItemsInRange() { Doing("ItemsInRange"); Jass::HandleListClear(list); Jass::HandleListEnumItemsInRange(list, -600, 100, 110, Jass::Filter(@ItemOnly)); End("asked of"); Shown("items in range"); Jass::HandleListEnumDestructablesInRange(list, -640, 256, 100, nil); Jass::HandleListEnumSpecialEffectsInRange(list, -500, 0, 100, nil); Shown("destructables, effects too"); }
void Widgets() { Doing("Widgets"); Jass::HandleListClear(list); Jass::HandleListEnumWidgetsInRange(list, -600, 50, 200, nil); Shown("widgets in range"); Jass::HandleListClear(list); Jass::HandleListEnumInRange(list, -600, 50, 200, nil); Shown("anything in range"); Jass::HandleListClear(list); rect r = Jass::Rect(-650, -50, -450, 150); Jass::HandleListEnumUnitsInRect(list, r, nil); Jass::HandleListEnumItemsInRect(list, r, nil); Shown("in a rect"); }
void ById() { Doing("ById"); Jass::HandleListClear(list); Jass::HandleListEnumById(list, '+w3u', nil); Shown("by +w3u"); Jass::HandleListClear(list); Jass::HandleListEnumByIdEx(list, '+w3u', 'hpea', nil); Shown("by hpea"); }
void ForEach() { Doing("ForEach"); Jass::HandleListForEach(list, @Each); End("each"); Jass::HandleListForEachByIdEx(list, '+w3u', 'hpea', @Each); End("each hpea"); }
void Lists() { Doing("Lists"); handlelist other = Jass::HandleListCreate(); Jass::HandleListAddHandle(other, made[0]); Jass::HandleListAddHandle(other, made[1]); I("added", Jass::HandleListAddList(list, other)); Shown("with another's"); I("removed", Jass::HandleListRemoveList(list, other)); Shown("without them"); Jass::HandleListDestroy(other); B("destroyed", Jass::IsHandleDestroyed(other)); I("its count", Jass::HandleListGetCount(other)); End("destroyed"); }
void Kept() { Doing("Kept"); hashtable h = Jass::InitHashtable(); B("saved", Jass::SaveHandleList(h, 1, 2, list)); B("the same", Jass::LoadHandleList(h, 1, 2) == list); B("none", Jass::LoadHandleList(h, 1, 3) == nil); End("in a hashtable"); }

void Nothing() {}
void Groups() { Doing("Groups");
    gr = Jass::CreateGroup(); for (uint i = 0; i < made.length(); i++) if (i != 2) Jass::GroupAddUnit(gr, made[i]);
    I("count", Jass::GroupGetCount(gr)); for (int i = -1; i < 7; i++) text += Name(Jass::GroupGetUnitByIndex(gr, i)) + " "; End("group");
    for (int i = 0; i < 9; i++) { unit u = Jass::GroupForEachUnit(gr); text += Name(u) + " "; } End("GroupForEachUnit"); I("count", Jass::GroupGetCount(gr)); I("nil", Jass::GroupGetCount(nil)); End("after");
}
void Units() { Doing("Units");
    for (uint i = 0; i < made.length(); i++) { if (i == 2) continue; unit u = made[i]; B("alive", Jass::IsUnitAlive(u)); B("dead", Jass::IsUnitDead(u)); B("hero", Jass::IsUnitHero(u)); R("life", Jass::GetUnitCurrentLife(u)); R("of", Jass::GetUnitMaxLife(u)); End("unit " + i); }
    B("nil alive", Jass::IsUnitAlive(nil)); B("nil dead", Jass::IsUnitDead(nil)); R("nil life", Jass::GetUnitCurrentLife(nil)); End("no unit");
    Jass::SetUnitCurrentLife(made[0], 100); R("100", Jass::GetUnitCurrentLife(made[0])); Jass::SetUnitCurrentLife(made[0], 9999); R("9999", Jass::GetUnitCurrentLife(made[0])); Jass::SetUnitCurrentLife(made[4], 0); R("0", Jass::GetUnitCurrentLife(made[4])); B("dead", Jass::IsUnitDead(made[4])); End("life set");
    unit u = made[0]; Jass::SetUnitFacingInstant(u, 77); R("facing", Jass::GetUnitFacing(u)); Jass::SetUnitFlyHeight(u, 150, 0); R("fly", Jass::GetUnitFlyHeight(u)); Jass::SetUnitFlyHeightEnabled(u, true); Jass::SetUnitFlyHeight(u, 150, 0); R("enabled", Jass::GetUnitFlyHeight(u)); Jass::SetUnitFlyHeightEnabled(u, false); Jass::SetUnitFlyHeight(u, 60, 0); R("disabled", Jass::GetUnitFlyHeight(u)); B("selected nil", Jass::GetUnitSelected(Jass::Player(0)) == nil); End("small");
    R("item", Jass::GetItemLife(items[0])); R("nil", Jass::GetItemLife(nil)); End("item's life");
    timer t = Jass::CreateTimer(); B("new", Jass::TimerIsPaused(t)); Jass::TimerStart(t, 5, false, @Nothing); B("started", Jass::TimerIsPaused(t)); Jass::PauseTimer(t); B("paused", Jass::TimerIsPaused(t)); Jass::ResumeTimer(t); B("resumed", Jass::TimerIsPaused(t)); B("nil", Jass::TimerIsPaused(nil)); End("timer");
}
timer once; timer again; int fired = 0; trigger taken;
void Fired() { fired++; }
void Taken() { S("item", NameI(Jass::GetTriggerItem())); S("manipulated", NameI(Jass::GetManipulatedItem())); }
void More() { Doing("More"); Doing("More 1");
    once = Jass::CreateTimer(); again = Jass::CreateTimer(); Jass::TimerStart(once, 0.05, false, @Fired); Jass::TimerStart(again, 0.05, true, @Fired); Doing("More 2");
    B("once", Jass::TimerIsPeriodic(once)); B("again", Jass::TimerIsPeriodic(again)); End("periodic"); Doing("More 3");
    unit f = made[0]; unit g = Jass::CreateUnit(Jass::Player(0), 'hgry', 300, 300, 0); unit h = Jass::CreateUnit(Jass::Player(0), 'Hpal', 400, 300, 0); Doing("More 4");
    B("footman", Jass::IsUnitFlyHeightEnabled(f)); B("gryphon", Jass::IsUnitFlyHeightEnabled(g)); B("nil", Jass::IsUnitFlyHeightEnabled(nil)); B("hero", Jass::IsUnitHero(h)); B("nil hero", Jass::IsUnitHero(nil)); End("flying"); Doing("More 5");
    unit n = Jass::CreateUnit(Jass::Player(0), 'hkni', 500, 300, 0); R("own", Jass::GetUnitFlyHeight(n)); Jass::SetUnitFlyHeight(n, 90, 0); R("without", Jass::GetUnitFlyHeight(n)); Jass::SetUnitFlyHeightEnabled(n, true); B("enabled", Jass::IsUnitFlyHeightEnabled(n)); Jass::SetUnitFlyHeight(n, 120, 0); R("with", Jass::GetUnitFlyHeight(n)); I("abilities", Jass::GetUnitAbilityLevel(n, 'Amrf')); Jass::SetUnitFlyHeightEnabled(n, false); B("off", Jass::IsUnitFlyHeightEnabled(n)); R("off", Jass::GetUnitFlyHeight(n)); End("a knight"); Doing("More 6");
    Jass::UnitAddAbility(n, 'Amrf'); B("with Amrf", Jass::IsUnitFlyHeightEnabled(n)); Jass::UnitRemoveAbility(n, 'Amrf'); B("without again", Jass::IsUnitFlyHeightEnabled(n)); End("Amrf"); Doing("More 7");
    Jass::SetUnitFlyHeightEnabled(g, false); B("gryphon off", Jass::IsUnitFlyHeightEnabled(g)); R("height", Jass::GetUnitFlyHeight(g)); Jass::SetUnitFlyHeight(g, 50, 0); R("height", Jass::GetUnitFlyHeight(g)); Jass::SetUnitFlyHeightEnabled(g, true); End("a gryphon"); Doing("More 8");
    Jass::SelectUnit(h, true); Jass::SelectUnit(g, true); Doing("More 9");
    unit l = Jass::CreateUnit(Jass::Player(0), 'hkni', 1500, 0, 0); Jass::UnitAddAbility(l, 'Aloc'); unit hid = Jass::CreateUnit(Jass::Player(0), 'hkni', 1500, 50, 0); Jass::ShowUnit(hid, false); unit d = Jass::CreateUnit(Jass::Player(0), 'hkni', 1500, 90, 0); Jass::KillUnit(d); Doing("More 10");
    Jass::HandleListClear(list); Jass::HandleListEnumUnitsInRange(list, 1500, 0, 100, nil); Shown("locust, hidden, dead"); Jass::HandleListClear(list); Jass::HandleListEnumById(list, 'item', nil); Shown("by item"); Jass::HandleListClear(list); Jass::HandleListEnumById(list, '+w3d', nil); Shown("by +w3d"); Jass::HandleListClear(list); Jass::HandleListEnumById(list, '+w3w', nil); Shown("by +w3w"); Doing("More 11");
    Jass::HandleListClear(list); Jass::HandleListEnumUnitAbilities(list, h, nil); I("abilities", Jass::HandleListGetAbilityCount(list)); for (int i = 0; i < Jass::HandleListGetAbilityCount(list); i++) text += Jass::Id2String(Jass::GetHandleBaseTypeId(Jass::HandleListGetAbilityByIndex(list, i))) + " "; End("a hero's"); Doing("More 12");
    taken = Jass::CreateTrigger(); Jass::TriggerRegisterUnitEvent(taken, h, Jass::EVENT_UNIT_PICKUP_ITEM); Jass::TriggerAddAction(taken, @Taken); Jass::UnitAddItem(h, items[2]); End("taken"); Doing("More 13");
    handlelist x = Jass::HandleListCreate(); Jass::HandleListAddHandle(x, made[0]); Jass::HandleListAddHandle(x, made[4]); Jass::HandleListAddHandle(x, made[5]); int n1 = 0; for (int i = 0; i < Jass::HandleListGetCount(x); i++) { handle a = Jass::HandleListGetHandleByIndex(x, i); Jass::HandleListRemoveHandle(x, a); n1++; } I("steps", n1); I("left", Jass::HandleListGetCount(x)); S("x", Name(Jass::HandleListGetUnitByIndex(x, 0))); End("removed while walked");
}
void Later() { Doing("Later");
    B("once", Jass::TimerIsPaused(once)); B("again", Jass::TimerIsPaused(again)); R("left", Jass::TimerGetRemaining(once)); I("fired", fired > 2 ? 1 : 0); Jass::PauseTimer(again); End("timers after");
    S("selected", Name(Jass::GetUnitSelected(Jass::Player(0)))); S("another's", Name(Jass::GetUnitSelected(Jass::Player(1)))); End("selected");
    Jass::TimerSetTimeout(again, 2); R("timeout", Jass::TimerGetTimeout(again)); Jass::TimerSetRemaining(again, 1); R("left", Jass::TimerGetRemaining(again)); Jass::TimerSetPeriodic(again, false); B("periodic", Jass::TimerIsPeriodic(again)); Jass::TimerRestart(again); R("restarted", Jass::TimerGetRemaining(again)); B("paused", Jass::TimerIsPaused(again)); Jass::PauseTimer(again); End("timer set");
    unit u = made[0]; Jass::SetUnitMaxLife(u, 500); R("max", Jass::GetUnitMaxLife(u)); R("life", Jass::GetUnitCurrentLife(u)); Jass::SetUnitMaxLife(u, 100); R("max", Jass::GetUnitMaxLife(u)); R("life", Jass::GetUnitCurrentLife(u)); R("mana", Jass::GetUnitCurrentMana(u)); R("max", Jass::GetUnitMaxMana(u)); Jass::SetUnitMaxMana(u, 200); R("max", Jass::GetUnitMaxMana(u)); Jass::SetUnitCurrentMana(u, 50); R("mana", Jass::GetUnitCurrentMana(u)); End("life and mana");
    item i0 = items[0]; R("max", Jass::GetItemMaxLife(i0)); Jass::SetItemLife(i0, 30); R("life", Jass::GetItemLife(i0)); Jass::SetItemMaxLife(i0, 200); R("max", Jass::GetItemMaxLife(i0)); R("life", Jass::GetItemLife(i0)); End("an item's");
    group a = Jass::CreateGroup(); group b = Jass::CreateGroup(); Jass::GroupAddUnit(a, made[0]); Jass::GroupAddUnit(b, made[0]); Jass::GroupAddUnit(b, made[5]); B("has", Jass::GroupContainsUnit(a, made[0])); B("not", Jass::GroupContainsUnit(a, made[5])); I("added", Jass::GroupAddGroupEx(a, b)); I("now", Jass::GroupGetCount(a)); I("removed", Jass::GroupRemoveGroupEx(a, b)); I("now", Jass::GroupGetCount(a)); End("groups with groups");
    unit v = Jass::GroupForEachUnit(b); text += Name(v) + " "; Jass::GroupRemoveUnit(b, v); text += Name(Jass::GroupForEachUnit(b)) + " "; text += Name(Jass::GroupForEachUnit(b)) + " "; End("removed while walked, a group");
}

hashtable kept; timer long;
/// Over a save: what a list holds, one in a hashtable, a walk left half way, a timer paused.
void Saved() {
    // (One that walks is a turn behind after a load: the game's own.)
    for (uint i = 0; i < made.length(); i++) if (i != 2) Jass::PauseUnit(made[i], true);
    Jass::HandleListClear(list); for (uint i = 0; i < made.length(); i++) Jass::HandleListAddHandle(list, made[i]); Jass::HandleListAddHandle(list, items[0]); Jass::HandleListAddHandle(list, fx);
    kept = Jass::InitHashtable(); Jass::SaveHandleList(kept, 1, 1, list);
    text += Name(Jass::GroupForEachUnit(gr)) + " " + Name(Jass::GroupForEachUnit(gr)) + " "; Jass::SetUnitFlyHeightEnabled(made[0], true);
    long = Jass::CreateTimer(); Jass::TimerStart(long, 100, false, @Nothing); Jass::TimerSetRemaining(long, 40); Jass::PauseTimer(long);
    Shown("before the save"); Jass::SaveGame("lists.w3z");
}
void Loaded() {
    Shown("after the save"); B("the same", Jass::LoadHandleList(kept, 1, 1) == list); text += Name(Jass::GroupForEachUnit(gr)) + " "; B("flies", Jass::IsUnitFlyHeightEnabled(made[0])); B("paused", Jass::TimerIsPaused(long)); R("left", Jass::TimerGetRemaining(long)); End("kept");
    Jass::RemoveUnit(made[0]); Jass::HandleListRemoveHandle(list, made[5]); Shown("less two"); End("");
}
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-lists.txt");
}
void Wait() {}
void LoadedLater() { Shown("a step after"); }
int step = 0;
array<CallbackFunc@> all = {@Make, @Kinds, @Added, @Twice, @Has, @Removed, @Gone, @GoneLater, @Emptied, @Cleared, @InRange, @Filtered, @ItemsInRange, @Widgets, @ById, @ForEach, @Lists, @Kept, @Groups, @Units, @More, @Later, @Saved, @Wait, @Wait, @Loaded, @LoadedLater};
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
