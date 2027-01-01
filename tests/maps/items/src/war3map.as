array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-items.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1); item none; unit nou; ability noa;
item pot, claws, tome, wand, ground; unit pal, foot;
string Id(int i) { return "" + i; }
void D(const string &in w, item t) {
    B("owner pal", Jass::GetItemOwner(t) == pal); B("none", Jass::GetItemOwner(t) == nou); B("drop", Jass::IsItemDroppable(t)); I("ch", Jass::GetItemCharges(t)); I("max", Jass::GetItemMaxCharges(t)); B("dis", Jass::IsItemDisabled(t)); I("fl", Jass::GetItemDisableFlags(t)); R("cd", Jass::GetItemCooldown(t)); R("left", Jass::GetItemRemainingCooldown(t)); End(w);
}
void Make() { pal = Jass::CreateUnit(me, 'Hpal', 0.0f, 0.0f, 90.0f); foot = Jass::CreateUnit(me, 'hfoo', 300.0f, 0.0f, 90.0f); pot = Jass::CreateItem('phea', 0.0f, 50.0f); claws = Jass::CreateItem('ratc', 50.0f, 50.0f); tome = Jass::CreateItem('tkno', 900.0f, 900.0f); wand = Jass::CreateItem('wild', 0.0f, 100.0f); ground = Jass::CreateItem('phea', 500.0f, 500.0f); D("pot on the ground", pot); D("claws", claws); D("tome", tome); D("wand", wand); }
void Take() { Jass::UnitAddItem(pal, pot); Jass::UnitAddItem(pal, claws); Jass::UnitAddItem(pal, wand); D("pot taken", pot); D("claws taken", claws); D("wand taken", wand); }
void Drop() { Jass::SetItemDroppable(pot, false); D("not droppable", pot); Jass::SetItemDroppable(pot, true); D("droppable", pot); Jass::SetItemDropOnDeath(pot, true); D("on death", pot); }
void Max() { Jass::SetItemMaxCharges(pot, 5); D("max 5", pot); Jass::SetItemCharges(pot, 9); D("charges 9", pot); Jass::SetItemMaxCharges(pot, -1); D("max -1", pot); Jass::SetItemMaxCharges(pot, 3); D("max 3", pot); }
void Dis() { Jass::DisableItem(claws, false, true, 0); D("claws off", claws); Jass::DisableItem(claws, false, true, 0); D("claws off 2", claws); Jass::EnableItem(claws, false, true, 0); D("claws on 1", claws); Jass::EnableItem(claws, false, true, 0); D("claws on 2", claws); Jass::EnableItem(claws, false, true, 0); D("claws on 3", claws); }
void DisU() { Jass::DisableItem(pot, true, true, 0); D("pot hid", pot); B("use", Jass::UnitUseItem(pal, pot)); End("use hid"); Jass::EnableItem(pot, true, true, 0); D("pot shown", pot); Jass::DisableItem(pot, true, false, 0); D("pot hid only", pot); Jass::EnableItem(pot, true, false, 0); D("pot shown only", pot); }
void DisF() { for (int k = 1; k <= 64; k *= 2) { Jass::DisableItem(claws, false, false, k); D("flag " + k, claws); Jass::EnableItem(claws, false, false, k); D("flag " + k + " on", claws); } Jass::DisableItem(claws, false, true, 127); D("all", claws); Jass::EnableItem(claws, false, true, 127); D("all on", claws); }
void DisG() { Jass::DisableItem(ground, false, true, 0); D("ground off", ground); Jass::EnableItem(ground, false, true, 0); D("ground on", ground); }
void Cd() { Jass::SetItemCooldown(pot, 7.0f); D("cd 7", pot); Jass::StartItemCooldown(pot, 12.0f); D("started 12", pot); Jass::SetItemRemainingCooldown(pot, 5.0f); D("left 5", pot); Jass::SetItemRemainingCooldown(pot, 0.0f); D("left 0", pot); Jass::StartItemCooldown(wand, 20.0f); D("wand 20", wand); D("pot then", pot); }
void CdG() { D("ground cd", ground); Jass::SetItemCooldown(ground, 7.0f); D("ground cd 7", ground); Jass::StartItemCooldown(ground, 12.0f); D("ground started", ground); Jass::SetItemRemainingCooldown(ground, 3.0f); D("ground left 3", ground); }
string N(item t) { return t == pot ? "pot" : t == claws ? "claws" : t == tome ? "tome" : t == wand ? "wand" : t == ground ? "ground" : t == none ? "none" : "?"; }
void Ab() { ability x = Jass::GetItemAbilityByIndex(claws, 0); I("id", Jass::GetAbilityTypeId(x)); T("its", N(Jass::GetAbilityOwningItem(x))); ability h = Jass::GetUnitAbility(foot, 'Adef'); T("hero's", N(Jass::GetAbilityOwningItem(h))); T("null's", N(Jass::GetAbilityOwningItem(noa))); End("owning"); Jass::SetAbilityOwningItem(h, pot); T("set", N(Jass::GetAbilityOwningItem(h))); Jass::SetAbilityOwningItem(h, none); T("unset", N(Jass::GetAbilityOwningItem(h))); End("owning set"); }
string L(item t) { string s = ""; for (int k = 0; k < 6; k++) { ability x = Jass::GetItemAbilityByIndex(t, k); s += x == noa ? "- " : (Jass::GetAbilityTypeId(x) + " "); } return s; }
void Each() { T("e", N(Jass::GetEnumItem())); }
bool Fil() { T("f", N(Jass::GetFilterItem())); return Jass::GetFilterItem() != tome; }
boolexpr nof;
void Rng() { Jass::EnumItemsInRange(500.0f, 500.0f, 100.0f, nof, @Each); End("range 100"); Jass::EnumItemsInRange(500.0f, 500.0f, 600.0f, nof, @Each); End("range 600"); Jass::EnumItemsInRange(500.0f, 500.0f, 565.0f, nof, @Each); End("range 565"); Jass::EnumItemsInRange(500.0f, 500.0f, 3000.0f, Jass::Filter(@Fil), @Each); End("range filter"); }
void TI(const string &in w, int f) { I(w, Jass::GetBaseItemIntegerFieldById('phea', Jass::ConvertItemIntegerField(f))); I("claws", Jass::GetBaseItemIntegerFieldById('ratc', Jass::ConvertItemIntegerField(f))); End(w); }
void TyI() { TI("iclt", 'iclt'); TI("iclr", 'iclr'); TI("iclg", 'iclg'); TI("iclb", 'iclb'); TI("ical", 'ical'); TI("iarm", 'iarm'); TI("icid", 'icid'); TI("igol", 'igol'); TI("ihpc", 'ihpc'); TI("ilvo", 'ilvo'); TI("ilev", 'ilev'); TI("ilum", 'ilum'); TI("iuse", 'iuse'); TI("ipri", 'ipri'); TI("isto", 'isto'); TI("istr", 'istr'); TI("isst", 'isst'); TI("ihtp", 'ihtp'); TI("ihot", 'ihot'); }
void TyB() { array<int> f = {'iusa', 'idro', 'ipaw', 'idrp', 'iicd', 'iprn', 'iper', 'ipow', 'imor'}; for (uint k = 0; k < f.length(); k++) { B("b" + k, Jass::GetBaseItemBooleanFieldById('phea', Jass::ConvertItemBooleanField(f[k]))); B("c" + k, Jass::GetBaseItemBooleanFieldById('ratc', Jass::ConvertItemBooleanField(f[k]))); } End("booleans"); R("sca", Jass::GetBaseItemRealFieldById('phea', Jass::ITEM_RF_SCALING_VALUE)); R("sel", Jass::GetBaseItemRealFieldById('phea', Jass::ConvertItemRealField('issc'))); End("reals"); }
void TyS() { array<int> f = {'iabi', 'iico', 'ifil', 'ides', 'unam', 'utip', 'utub'}; for (uint k = 0; k < f.length(); k++) { T("p", Jass::GetBaseItemStringFieldById('phea', Jass::ConvertItemStringField(f[k]))); End("text " + k); } }
void TySet() { B("set", Jass::SetBaseItemIntegerFieldById('phea', Jass::ConvertItemIntegerField('igol'), 77)); B("use", Jass::SetBaseItemIntegerFieldById('phea', Jass::ITEM_IF_NUMBER_OF_CHARGES, 4)); B("lev", Jass::SetBaseItemIntegerFieldById('phea', Jass::ITEM_IF_LEVEL, 6)); I("gold", Jass::GetBaseItemIntegerFieldById('phea', Jass::ConvertItemIntegerField('igol'))); I("use", Jass::GetBaseItemIntegerFieldById('phea', Jass::ITEM_IF_NUMBER_OF_CHARGES)); I("ilev", Jass::GetItemLevel(pot)); item n = Jass::CreateItem('phea', 1000.0f, 0.0f); I("new ch", Jass::GetItemCharges(n)); I("lev", Jass::GetItemLevel(n)); End("type set"); B("name", Jass::SetBaseItemStringFieldById('phea', Jass::ConvertItemStringField('unam'), "Flask")); T("its", Jass::GetItemName(pot)); T("type's", Jass::GetBaseItemStringFieldById('phea', Jass::ConvertItemStringField('unam'))); B("sca", Jass::SetBaseItemRealFieldById('phea', Jass::ITEM_RF_SCALING_VALUE, 2.5f)); R("sca", Jass::GetBaseItemRealFieldById('phea', Jass::ITEM_RF_SCALING_VALUE)); B("drop", Jass::SetBaseItemBooleanFieldById('phea', Jass::ITEM_BF_CAN_BE_DROPPED, false)); B("drop", Jass::GetBaseItemBooleanFieldById('phea', Jass::ITEM_BF_CAN_BE_DROPPED)); End("type set more"); }
void TyN() { I("i", Jass::GetBaseItemIntegerFieldById('zzzz', Jass::ITEM_IF_LEVEL)); B("b", Jass::GetBaseItemBooleanFieldById('zzzz', Jass::ITEM_BF_CAN_BE_DROPPED)); R("r", Jass::GetBaseItemRealFieldById('zzzz', Jass::ITEM_RF_SCALING_VALUE)); T("s", Jass::GetBaseItemStringFieldById('zzzz', Jass::ITEM_SF_MODEL_USED)); End("no type"); }
void Null() { D("null", none); }
void NullS() { Jass::SetItemMaxCharges(none, 1); Jass::DisableItem(none, true, true, 0); Jass::SetItemCooldown(none, 1.0f); Jass::StartItemCooldown(none, 1.0f); B("a", Jass::ItemAddAbility(none, noa)); End("null set"); }
trigger tr;
void Ev() { T("ev", "" + Jass::GetHandleId(Jass::GetTriggerEventId())); T("man", N(Jass::GetManipulatedItem())); T("tgt", N(Jass::GetTriggerItemTargetItem())); I("from", Jass::GetTriggerItemSourceSlot()); I("to", Jass::GetTriggerItemTargetSlot()); T("abs", N(Jass::GetAbsorbedItem())); B("was", Jass::GetAbsorbedItemWasAbsorbed()); T("src", N(Jass::BlzGetStackingItemSource())); T("tg", N(Jass::BlzGetStackingItemTarget())); I("sp", Jass::GetStackingItemSourcePreviousCharges()); I("tp", Jass::BlzGetStackingItemTargetPreviousCharges()); I("add", Jass::GetStackingItemTargetAddedCharges()); End("  told"); }
void Hear() { tr = Jass::CreateTrigger(); array<int> e = {48, 49, 50, 280, 319}; for (uint k = 0; k < e.length(); k++) Jass::TriggerRegisterPlayerUnitEvent(tr, me, Jass::ConvertPlayerUnitEvent(e[k]), nof); array<int> u = {85, 86, 87, 297, 318}; for (uint k = 0; k < u.length(); k++) Jass::TriggerRegisterUnitEvent(tr, pal, Jass::ConvertUnitEvent(u[k])); Jass::TriggerAddAction(tr, @Ev); End("hear"); }
void Slots(const string &in w) { for (int k = 0; k < 6; k++) { item t = Jass::UnitItemInSlot(pal, k); T("" + k, N(t) + " " + Jass::GetItemCharges(t)); } End(w); }
void Mv() { Slots("slots"); B("drop", Jass::UnitDropItemSlot(pal, pot, 4)); Slots("moved"); B("drop", Jass::UnitDropItemSlot(pal, pot, 1)); Slots("swapped"); }
void Stk() { Jass::SetItemMaxCharges(pot, 5); Jass::SetItemCharges(pot, 1); Jass::SetItemMaxCharges(ground, 5); Jass::SetItemCharges(ground, 2); B("add", Jass::UnitAddItem(pal, ground)); Slots("stacked"); item n = Jass::CreateItem('phea', 0.0f, 0.0f); Jass::SetItemMaxCharges(n, 5); Jass::SetItemCharges(n, 4); B("add", Jass::UnitAddItem(pal, n)); I("n", Jass::GetItemCharges(n)); Slots("stacked over"); }
void Stk2() { item n = Jass::UnitItemInSlot(pal, 3); B("drop", Jass::UnitDropItemSlot(pal, pot, 3)); Slots("put on"); }
void Ord() { B("ord", Jass::IssueTargetOrder(pal, "smart", Jass::CreateItem('phea', 60.0f, 0.0f))); End("order"); }
void Qst() { quest q = Jass::CreateQuest(); questitem i = Jass::QuestCreateItem(q); Jass::QuestItemSetDescription(i, "one"); questitem j = Jass::QuestCreateItem(q); Jass::DestroyQuestItem(i); End("quest item"); questitem nq; Jass::DestroyQuestItem(nq); End("null quest item"); }
item ring; item pam;
void MakeR() { ring = Jass::CreateItem('rde2', 0.0f, 0.0f); Jass::UnitAddItem(pal, ring); pam = Jass::CreateItem('pams', 0.0f, 0.0f); Jass::UnitAddItem(pal, pam); R("arm", Jass::BlzGetUnitArmor(pal)); End("ring"); }
void Arm(const string &in w) { R("arm", Jass::BlzGetUnitArmor(pal)); ability x = Jass::GetItemAbilityByIndex(ring, 0); ability y = Jass::GetItemAbilityByIndex(pot, 0); ability p = Jass::GetItemAbilityByIndex(pam, 0); B("ring ab", Jass::IsAbilityEnabled(x)); B("vis", Jass::IsAbilityVisible(x)); B("pot ab", Jass::IsAbilityEnabled(y)); B("vis", Jass::IsAbilityVisible(y)); End(w); }
void DisA() { Jass::DisableItem(ring, false, true, 0); Jass::DisableItem(pot, false, true, 0); Arm("off"); Jass::EnableItem(ring, false, true, 0); Jass::EnableItem(pot, false, true, 0); Arm("on"); for (int k = 1; k <= 64; k *= 2) { Jass::DisableItem(ring, false, false, k); Jass::DisableItem(pot, false, false, k); Arm("flag " + k); B("use", Jass::UnitUseItem(pal, pot)); I("ch", Jass::GetItemCharges(pot)); End("use " + k); Jass::EnableItem(ring, false, false, k); Jass::EnableItem(pot, false, false, k); Arm("flag on " + k); } }
void DisB() { Jass::DisableItem(pot, false, true, 0); B("use", Jass::UnitUseItem(pal, pot)); Jass::DisableItem(pot, false, true, 0); Jass::EnableItem(pot, false, true, 0); Arm("off twice on once"); Jass::EnableItem(pot, false, true, 0); Arm("on twice"); Jass::DisableItem(ring, true, true, 31); Arm("whole"); Jass::UnitRemoveItem(pal, ring); B("dis", Jass::IsItemDisabled(ring)); Arm("dropped"); Jass::UnitAddItem(pal, ring); B("dis", Jass::IsItemDisabled(ring)); Arm("taken"); Jass::EnableItem(ring, true, true, 31); Arm("whole on"); }
void HurtP() { Jass::SetWidgetLife(pal, 50.0f); }
void Use() { B("use", Jass::UnitUseItem(pal, pot)); R("hp", Jass::GetWidgetLife(pal)); I("ch", Jass::GetItemCharges(pot)); R("left", Jass::GetItemRemainingCooldown(pot)); End("used"); }
void UseR() { R("hp", Jass::GetWidgetLife(pal)); I("ch", Jass::GetItemCharges(pot)); R("left", Jass::GetItemRemainingCooldown(pot)); End("used then"); }
void Wards() { item w = Jass::CreateItem('whwd', 0.0f, 0.0f); I("ch", Jass::GetItemCharges(w)); I("max", Jass::GetItemMaxCharges(w)); Jass::UnitRemoveItem(pal, wand); Jass::UnitRemoveItem(pal, claws); Jass::SetItemCharges(w, 1); B("add", Jass::UnitAddItem(pal, w)); item v = Jass::CreateItem('whwd', 0.0f, 0.0f); B("add", Jass::UnitAddItem(pal, v)); I("w", Jass::GetItemCharges(w)); I("v", Jass::GetItemCharges(v)); End("wards"); item u = Jass::CreateItem('whwd', 0.0f, 0.0f); Jass::SetItemCharges(u, 1); Jass::SetItemMaxCharges(u, 9); B("add", Jass::UnitAddItem(pal, u)); I("w", Jass::GetItemCharges(w)); I("v", Jass::GetItemCharges(v)); I("u", Jass::GetItemCharges(u)); End("wards max on the new"); Jass::SetItemMaxCharges(w, 20); item x = Jass::CreateItem('whwd', 0.0f, 0.0f); B("add", Jass::UnitAddItem(pal, x)); I("w", Jass::GetItemCharges(w)); I("x", Jass::GetItemCharges(x)); End("wards max on the old"); }
trigger no;
void NoStack() { Jass::SetTriggerItemAllowStack(false); }
void NoMove() { Jass::SetTriggerItemAllowMoveSlot(false); }
void Forbid() { no = Jass::CreateTrigger(); Jass::TriggerRegisterPlayerUnitEvent(no, me, Jass::ConvertPlayerUnitEvent(319), nof); Jass::TriggerAddAction(no, @NoStack); Jass::SetItemMaxCharges(pot, 9); item n = Jass::CreateItem('phea', 0.0f, 0.0f); B("add", Jass::UnitAddItem(pal, n)); I("pot", Jass::GetItemCharges(pot)); I("n", Jass::GetItemCharges(n)); End("forbidden"); Jass::DestroyTrigger(no); }
void Full() { for (int k = 0; k < 6; k++) Jass::UnitAddItem(pal, Jass::CreateItem('ratc', 0.0f, 0.0f)); Slots("full"); item n = Jass::CreateItem('phea', 0.0f, 0.0f); B("add", Jass::UnitAddItem(pal, n)); I("pot", Jass::GetItemCharges(pot)); I("n", Jass::GetItemCharges(n)); End("full takes"); Jass::SetItemMaxCharges(pot, 11); item m = Jass::CreateItem('phea', 0.0f, 0.0f); Jass::SetItemCharges(m, 5); B("add", Jass::UnitAddItem(pal, m)); I("pot", Jass::GetItemCharges(pot)); I("m", Jass::GetItemCharges(m)); End("full takes a part"); }
void Smart() { Jass::UnitRemoveItem(pal, pot); Jass::UnitAddItem(pal, pot); Slots("before"); B("ord", Jass::IssueTargetOrderById(pal, 852003, pot)); End("to slot"); }
void SmartS() { Slots("after"); }
void Order2() { Jass::SetItemMaxCharges(pot, 30); item n = Jass::UnitAddItemById(pal, 'phea'); I("pot", Jass::GetItemCharges(pot)); B("none", n == none); I("n", Jass::GetItemCharges(n)); End("by id"); B("slot", Jass::UnitAddItemToSlotById(pal, 'phea', 5)); Slots("by id to slot"); }
item scr; 
void Kit() { ring = Jass::CreateItem('rde2', 0.0f, 0.0f); Jass::UnitAddItem(pal, ring); scr = Jass::CreateItem('spro', 0.0f, 0.0f); Jass::UnitAddItem(pal, scr); Jass::SetItemCharges(scr, 50); Jass::SetWidgetLife(pal, 50.0f); pam = Jass::CreateItem('belv', 0.0f, 0.0f); Jass::UnitAddItem(pal, pam); I("agi", Jass::GetHeroAgi(pal, true)); }
int fi = 0; array<int> fs = {1, 8, 16, 127};
void F1(int f, bool h, bool d) { string w = (h ? "h" : "-") + (d ? "d" : "-") + f; Jass::DisableItem(ring, h, d, f); Jass::DisableItem(scr, h, d, f); Jass::DisableItem(pam, h, d, f); R("arm", Jass::BlzGetUnitArmor(pal)); I("agi", Jass::GetHeroAgi(pal, true)); ability x = Jass::GetItemAbilityByIndex(ring, 0); ability y = Jass::GetItemAbilityByIndex(scr, 0); B("r en", Jass::IsAbilityEnabled(x)); B("vis", Jass::IsAbilityVisible(x)); B("s en", Jass::IsAbilityEnabled(y)); B("vis", Jass::IsAbilityVisible(y)); I("fl", Jass::GetItemDisableFlags(ring)); B("use", Jass::UnitUseItem(pal, scr)); End(w); }
void F2() { I("ch", Jass::GetItemCharges(scr)); R("left", Jass::GetItemRemainingCooldown(scr)); Jass::SetItemRemainingCooldown(scr, 0.0f); Jass::IssueImmediateOrder(pal, "stop"); End("then"); }
void F3(int f, bool h, bool d) { Jass::EnableItem(ring, h, d, f); Jass::EnableItem(scr, h, d, f); Jass::EnableItem(pam, h, d, f); R("arm", Jass::BlzGetUnitArmor(pal)); I("agi", Jass::GetHeroAgi(pal, true)); ability x = Jass::GetItemAbilityByIndex(ring, 0); B("r en", Jass::IsAbilityEnabled(x)); B("vis", Jass::IsAbilityVisible(x)); End("on"); }
void UseF() { B("use", Jass::UnitUseItem(pal, scr)); End("free use"); }
int ph = 0; bool hh = false; bool dd = true;
void Fl() { if (fi >= int(fs.length())) return; if (ph == 0) F1(fs[fi], hh, dd); else if (ph == 2) { F2(); F3(fs[fi], hh, dd); } ph++; if (ph == 3) { ph = 0; fi++; } }
void Hh() { fi = 0; ph = 0; hh = true; dd = false; }
void Nn() { fi = 0; ph = 0; hh = false; dd = false; }
// One of its carrier's own given to an item, taken with it.
void AbU() {
    Jass::UnitAddAbility(pal, 'AIs6'); ability x = Jass::GetUnitAbility(pal, 'AIs6'); B("has", x != noa); B("add", Jass::ItemAddAbility(claws, x)); T("its", N(Jass::GetAbilityOwningItem(x))); T("now", L(claws)); B("again", Jass::ItemAddAbility(claws, x)); B("another's", Jass::ItemAddAbility(pot, x)); End("ability given");
    B("left", Jass::ItemRemoveAbility(claws, x)); T("now", L(claws)); I("level", Jass::GetUnitAbilityLevel(pal, 'AIs6')); B("again", Jass::ItemRemoveAbility(claws, x)); B("null", Jass::ItemAddAbility(claws, noa)); End("ability taken");
    Jass::UnitAddAbility(pal, 'AIs6'); B("add", Jass::ItemAddAbility(claws, Jass::GetUnitAbility(pal, 'AIs6'))); Jass::UnitRemoveItem(pal, claws); I("level", Jass::GetUnitAbilityLevel(pal, 'AIs6')); End("gone with it"); Jass::UnitAddItem(pal, claws); T("now", L(claws)); End("its own");
}
void Hid() { hh = true; dd = false; fi = 0; }
// What a save has to keep: what's off, an item's cooldown, whose an ability is.
void St(const string &in w) { R("arm", Jass::BlzGetUnitArmor(pal)); I("agi", Jass::GetHeroAgi(pal, true)); B("ring off", Jass::IsItemDisabled(ring)); I("fl", Jass::GetItemDisableFlags(ring)); B("scr off", Jass::IsItemDisabled(scr)); I("fl", Jass::GetItemDisableFlags(scr)); B("scr en", Jass::IsAbilityEnabled(Jass::GetItemAbilityByIndex(scr, 0))); R("cd", Jass::GetItemCooldown(scr)); End(w); }
void Keep() { Jass::DisableItem(ring, false, true, 16); Jass::DisableItem(pam, false, false, 16); Jass::DisableItem(scr, true, true, 1); Jass::SetItemCooldown(scr, 9.0f); Jass::SetAbilityOwningItem(Jass::GetUnitAbility(pal, 'AInv'), tome); St("kept"); }
void Later() { St("later"); T("its", N(Jass::GetAbilityOwningItem(Jass::GetUnitAbility(pal, 'AInv')))); End("later whose"); }
void LaterD() { Jass::UnitRemoveItem(pal, ring); Jass::UnitRemoveItem(pal, pam); Jass::UnitRemoveItem(pal, scr); St("dropped"); Jass::UnitAddItem(pal, ring); Jass::UnitAddItem(pal, pam); Jass::UnitAddItem(pal, scr); St("taken again"); }
void LaterO() { Jass::EnableItem(ring, true, true, 0); Jass::EnableItem(pam, true, true, 0); Jass::EnableItem(scr, true, true, 0); St("on again"); Jass::UnitRemoveItem(pal, ring); Jass::UnitRemoveItem(pal, pam); St("without them"); }
void LaterT() { I("gold", Jass::GetBaseItemIntegerFieldById('phea', Jass::ConvertItemIntegerField('igol'))); T("name", Jass::GetBaseItemStringFieldById('phea', Jass::ConvertItemStringField('unam'))); item n = Jass::CreateItem('phea', 1100.0f, 0.0f); I("ch", Jass::GetItemCharges(n)); T("name", Jass::GetItemName(n)); End("later type"); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("items.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Make, @Take, @Drop, @Max, @Dis, @DisU, @DisF, @DisG, @Cd, @CdG, @Ab, @AbU, @Rng, @TyI, @TyB, @TyS, @TySet, @TyN, @Null, @NullS, @Kit, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Hid, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Fl, @Keep, @Wait, @Saved, @Wait, @Later, @LaterD, @LaterO, @LaterT};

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
