array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-unit-looks.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1);
unit foot, pal, hall, shade, enemy, no; image img, noim; ubersplat spl, nospl; buff nob;
void Make() {
    Jass::FogMaskEnable(false);
    foot = Jass::CreateUnit(me, 'hfoo', 0.0f, 0.0f, 90.0f); pal = Jass::CreateUnit(me, 'Hpal', 300.0f, 0.0f, 90.0f); hall = Jass::CreateUnit(me, 'htow', 900.0f, 600.0f, 270.0f); shade = Jass::CreateUnit(foe, 'ushd', 200.0f, 300.0f, 0.0f); enemy = Jass::CreateUnit(foe, 'hfoo', 100.0f, 300.0f, 0.0f); Jass::PauseUnit(enemy, true); Jass::PauseUnit(foot, true); Jass::PauseUnit(pal, true);
}
void Q(const string &in w, unit u) { B("ghost", Jass::IsUnitGhosted(u)); B("revealed", Jass::IsUnitRevealed(u)); I("to", Jass::GetUnitRevealedTo(u)); B("immune", Jass::IsUnitTruesightImmune(u)); B("sel", Jass::IsUnitSelectable(u)); B("target", Jass::IsUnitTargetable(u)); B("invisible", Jass::IsUnitInvisible(u, foe)); B("seen", Jass::IsUnitVisible(u, foe)); B("detected", Jass::IsUnitDetected(u, foe)); I("alpha", Jass::GetUnitVertexColour(u)); I("Agho", Jass::GetUnitAbilityLevel(u, 'Agho')); I("Apiv", Jass::GetUnitAbilityLevel(u, 'Apiv')); I("Aloc", Jass::GetUnitAbilityLevel(u, 'Aloc')); B("oriented", Jass::IsUnitAutoOrientationEnabled(u)); End(w); }
void Look() { Q("foot", foot); Q("shade", shade); Q("hall", hall); Q("null", no); }
void Ghost() { Jass::SetUnitGhosted(foot, true, 1.0f); Q("foot ghosted", foot); Jass::SetUnitGhosted(pal, true, 0.0f); Q("pal ghosted", pal); }
void Ghost2() { Q("foot ghosted later", foot); Q("pal ghosted later", pal); Jass::SetUnitGhosted(foot, false, 0.0f); Jass::SetUnitGhosted(pal, false, 1.0f); Q("foot not ghosted", foot); }
void Ghost3() { Q("foot not ghosted later", foot); Q("pal not ghosted later", pal); }
void Reveal() { Jass::RevealUnit(foot, 6); Q("foot revealed", foot); }
void Immune() { Jass::SetUnitTruesightImmuneState(shade, true); Q("shade immune", shade); Jass::SetUnitTruesightImmuneState(shade, false); Q("shade not immune", shade); }
void Reveal2() { Q("foot revealed later", foot); Jass::UnrevealUnit(foot); Jass::UnrevealUnit(foot); Q("foot unrevealed", foot); }
void Select() { Jass::SetUnitSelectable(foot, false); Q("foot unselectable", foot); Jass::SelectUnit(foot, true); B("selected", Jass::IsUnitSelected(foot, me)); End("select"); Jass::SetUnitSelectable(foot, true); Jass::SelectUnit(foot, true); Q("foot selectable", foot); B("selected", Jass::IsUnitSelected(foot, me)); End("select 2"); Jass::SetUnitTargetable(foot, false); Q("foot untargetable", foot); B("smart", Jass::IssueTargetOrder(pal, "holybolt", foot)); End("aim"); Jass::SetUnitTargetable(foot, true); Q("foot targetable", foot); }
void See() { Jass::SetUnitVisibleByPlayer(foot, foe, false); Q("foot not visible", foot); Jass::SetUnitVisibleByPlayer(foot, foe, true); Q("foot visible", foot); Jass::SetUnitDetectableByPlayer(foot, foe, false); Q("foot not detectable", foot); Jass::SetUnitDetectableByPlayer(foot, foe, true); Q("foot detectable", foot); }
void See2() { Q("foot later", foot); Jass::UpdateUnitInvisibilityAlpha(foot); Jass::UpdateUnitInvisibilityAlpha(shade); Q("shade alpha", shade); }
void Images() { for (int k = -1; k < 6; k++) B("" + k, Jass::GetUnitImage(foot, k) != noim); End("images"); for (int k = -1; k < 6; k++) B("" + k, Jass::GetUnitImage(hall, k) != noim); End("hall images"); img = Jass::CreateImage("ReplaceableTextures\\Shadows\\Shadow.blp", 200.0f, 200.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 1); Jass::SetUnitImage(foot, 0, img); B("0 it", Jass::GetUnitImage(foot, 0) == img); Jass::SetUnitImage(foot, 1, noim); B("1", Jass::GetUnitImage(foot, 1) != noim); End("set image");
}
void Splats() { B("foot", Jass::GetUnitUbersplat(foot) != nospl); B("hall", Jass::GetUnitUbersplat(hall) != nospl); spl = Jass::CreateUbersplat(0.0f, 0.0f, "HMED", 255, 255, 255, 255, false, false); Jass::SetUnitUbersplat(foot, spl); B("it", Jass::GetUnitUbersplat(foot) == spl); Jass::SetUnitUbersplat(hall, nospl); B("hall's", Jass::GetUnitUbersplat(hall) != nospl); End("ubersplats"); }
void Portrait() { T("foot", Jass::GetUnitPortrait(foot)); T("pal", Jass::GetUnitPortrait(pal)); T("null", Jass::GetUnitPortrait(no)); Jass::SetUnitPortrait(foot, "units\\human\\Peasant\\Peasant_portrait.mdl"); T("set", Jass::GetUnitPortrait(foot)); T("other", Jass::GetUnitPortrait(enemy)); End("portrait"); }
void Turn() { for (int k = 0; k < 7; k++) { Jass::SetUnitOrientationEx(foot, 10.0f, 20.0f, 30.0f, k); R("yaw" + k, Jass::GetUnitYaw(foot)); R("pitch", Jass::GetUnitPitch(foot)); R("roll", Jass::GetUnitRoll(foot)); } End("orientation"); }
void Auto() { Jass::UnitEnableAutoOrientation(foot, false); B("off", Jass::IsUnitAutoOrientationEnabled(foot)); Jass::UnitEnableAutoOrientation(foot, true); B("on", Jass::IsUnitAutoOrientationEnabled(foot)); B("hall", Jass::IsUnitAutoOrientationEnabled(hall)); End("auto"); }
void Cursor() { B("unit", Jass::GetUnitUnderCursor() != no); End("cursor"); }
void Fields() { I("hp", Jass::GetUnitBaseIntegerFieldById('hfoo', Jass::ConvertUnitIntegerField('uhpm'))); I("level", Jass::GetUnitBaseIntegerFieldById('hfoo', Jass::UNIT_IF_LEVEL)); R("scale", Jass::GetUnitBaseRealFieldById('hfoo', Jass::UNIT_RF_SCALING_VALUE)); T("name", Jass::GetUnitBaseStringFieldById('hfoo', Jass::UNIT_SF_NAME)); B("building", Jass::GetUnitBaseBooleanFieldById('htow', Jass::UNIT_BF_IS_A_BUILDING)); I("damage", Jass::GetUnitBaseWeaponIntegerFieldById('hfoo', Jass::UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0)); R("cooldown", Jass::GetUnitBaseWeaponRealFieldById('hfoo', Jass::UNIT_WEAPON_RF_ATTACK_BASE_COOLDOWN, 0)); I("none", Jass::GetUnitBaseIntegerFieldById('zzzz', Jass::UNIT_IF_LEVEL)); End("fields");
}
void SetFields() { B("level", Jass::SetUnitBaseIntegerFieldById('hfoo', Jass::UNIT_IF_LEVEL, 7)); I("now", Jass::GetUnitBaseIntegerFieldById('hfoo', Jass::UNIT_IF_LEVEL)); I("one's", Jass::GetUnitLevel(foot)); I("a new one's", Jass::GetUnitLevel(Jass::CreateUnit(me, 'hfoo', 0.0f, -500.0f, 0.0f))); B("name", Jass::SetUnitBaseStringFieldById('hfoo', Jass::UNIT_SF_NAME, "Guard")); T("now", Jass::GetUnitBaseStringFieldById('hfoo', Jass::UNIT_SF_NAME)); T("one's", Jass::GetUnitName(foot)); B("scale", Jass::SetUnitBaseRealFieldById('hfoo', Jass::UNIT_RF_SCALING_VALUE, 2.0f)); R("now", Jass::GetUnitBaseRealFieldById('hfoo', Jass::UNIT_RF_SCALING_VALUE)); B("damage", Jass::SetUnitBaseWeaponIntegerFieldById('hfoo', Jass::UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0, 50)); I("now", Jass::GetUnitBaseWeaponIntegerFieldById('hfoo', Jass::UNIT_WEAPON_IF_ATTACK_DAMAGE_BASE, 0)); I("one's", Jass::BlzGetUnitBaseDamage(foot, 0)); End("set fields"); }
boolexpr nof; buff bf; int n = 0;
void Buffs() { bf = Jass::CreateBuff('Binf'); B("made", bf != nob); B("add", Jass::UnitAddBuff(foot, bf)); I("level", Jass::GetUnitAbilityLevel(foot, 'Binf')); B("again", Jass::UnitAddBuff(foot, bf)); B("other", Jass::UnitAddBuff(pal, bf)); I("other's", Jass::GetUnitAbilityLevel(pal, 'Binf')); I("level", Jass::GetUnitAbilityLevel(foot, 'Binf')); B("null", Jass::UnitAddBuff(foot, nob)); B("of null", Jass::UnitAddBuff(no, bf)); End("buffs");
 buff b2 = Jass::CreateBuff('Binf'); B("dup checked", Jass::UnitAddBuffEx(foot, b2, true)); buff b3 = Jass::CreateBuff('Binf'); B("dup", Jass::UnitAddBuffEx(foot, b3, false)); I("level", Jass::GetUnitAbilityLevel(foot, 'Binf')); End("buffs ex"); }
void Points() { I("foot", Jass::GetUnitPointValue(foot)); Jass::SetUnitPointValueByType('hfoo', 77); I("set", Jass::GetUnitPointValue(foot)); I("by type", Jass::GetUnitPointValueByType('hfoo')); End("points"); }
void Enum() { n = 0; B("abilities", Jass::EnumUnitAbilities(pal, nof, function() { n++; lines.insertLast("  ability " + Jass::Id2String(Jass::GetAbilityTypeId(Jass::GetEnumAbility()))); })); I("n", n); n = 0; B("buffs", Jass::EnumUnitBuffs(foot, nof, function() { n++; })); I("n", n); n = 0; B("null", Jass::EnumUnitAbilities(no, nof, function() { n++; })); I("n", n); End("enum"); }
void Handles() { B("unit", Jass::HandleToUnit(foot) == foot); B("item as unit", Jass::HandleToUnit(me) != no);  End("handles"); }
void Gear() { Jass::UnitAddItemById(pal, 'rat9'); Jass::UnitAddItemById(pal, 'rde2'); Jass::UnitAddItemById(pal, 'bgst'); Jass::UnitAddItemById(pal, 'gcel'); Jass::UnitAddItemById(pal, 'prvt'); Jass::UnitAddItemById(pal, 'rst1'); }
void Bon(const string &in w, unit u) { for (int a = 0; a < 9; a++) R("" + a, Jass::GetUnitBonusRealAttribute(u, Jass::ConvertBonusAttribute(a), false, 0)); I("damage", Jass::GetUnitBonusIntegerAttribute(u, Jass::BONUS_ATTRIBUTE_ATTACK_DAMAGE, false, 0)); End(w + " bonus"); }
void Bons() { Bon("pal", pal); Bon("foot", foot); Bon("null", no); }
// What a save has to keep: by the unit, by the type.
void Keep() {
    Jass::RevealUnit(pal, 6); Jass::SetUnitTruesightImmuneState(pal, true); Jass::SetUnitVisibleByPlayer(foot, foe, false); Jass::SetUnitTargetable(enemy, false); Jass::UnitEnableAutoOrientation(foot, false); Jass::SetUnitPortrait(foot, "units\\human\\Peasant\\Peasant_portrait.mdl"); Jass::SetUnitGhosted(hall, true, 0.0f);
    Jass::SetUnitBaseIntegerFieldById('hpea', Jass::UNIT_IF_LEVEL, 9); Jass::SetUnitBaseStringFieldById('hpea', Jass::UNIT_SF_NAME, "Digger"); Jass::SetUnitBaseWeaponRealFieldById('hpea', Jass::UNIT_WEAPON_RF_ATTACK_BASE_COOLDOWN, 0, 0.5f);
    Again();
}
void Again() {
    Q("foot kept", foot); Q("pal kept", pal); Q("hall kept", hall); Q("enemy kept", enemy); T("foot", Jass::GetUnitPortrait(foot)); End("portraits kept");
    unit u = Jass::CreateUnit(me, 'hpea', 0.0f, -900.0f, 0.0f); I("level", Jass::GetUnitLevel(u)); T("name", Jass::GetUnitName(u)); T("type's", Jass::GetUnitBaseStringFieldById('hpea', Jass::UNIT_SF_NAME)); R("cooldown", Jass::GetUnitBaseWeaponRealFieldById('hpea', Jass::UNIT_WEAPON_RF_ATTACK_BASE_COOLDOWN, 0)); Jass::RemoveUnit(u); End("type kept");
}
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("unit-looks.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Make, @Gear, @Wait, @Look, @Ghost, @Wait, @Ghost2, @Wait, @Wait, @Wait, @Ghost3, @Reveal, @Wait, @Reveal2, @Immune, @Select, @See, @Wait, @See2, @Images, @Splats, @Portrait, @Auto, @Cursor, @Fields, @SetFields, @Bons, @Points, @Handles, @Enum, @Buffs, @Keep, @Wait, @Saved, @Wait, @Again};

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
