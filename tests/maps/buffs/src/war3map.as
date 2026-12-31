// UjAPI's natives of buffs, of abilities and of illusions: each step a line
// of Logs\wc3run-buffs.txt; the game saved in the middle, with buffs on
// units, fields set and an illusion about (MAP=buffs tests/maps/reforged.sh).

// (Kept, and written at the end: what the game loads meanwhile isn't in them.)
array<string> lines;
void Line(const string &in s) { lines.insertLast(s); }
void At(float when, CallbackFunc@ f) { Jass::TimerStart(Jass::CreateTimer(), when, false, f); }
string B(bool b) { return b ? "1" : "0"; }
string R(float r) { return Jass::R2SW(r, 1, 2); }
const string ABC = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
string C(int id) {
    if (id == 0) return "0";
    string s;
    for (int i = 24; i >= 0; i -= 8) { int c = (id >> i) & 255; s += c < 32 || c > 126 ? "." : ABC.substr(c - 32, 1); }
    return s;
}

unit hero = nil;
unit foot = nil;
unit other = nil;
buff slow = nil;
buff poison = nil;
ability bolt = nil;
unit twin = nil;

string S(buff b) {
    if (b == nil) return "nil";
    return C(Jass::GetBuffTypeId(b)) + "/" + C(Jass::GetBuffBaseTypeId(b)) + " left " + R(Jass::GetBuffRemainingDuration(b)) + ", level " + Jass::GetBuffLevel(b) + ", of " + R(Jass::GetBuffRealField(b, Jass::ABILITY_RLF_DURATION_NORMAL)) + ", A " + R(Jass::GetBuffRealField(b, Jass::ABILITY_RLF_DATA_FIELD_A));
}
string Kinds(buff b) {
    string s;
    for (int i = 0; i < 8; i++) s += B(Jass::IsBuffType(b, Jass::ConvertAbilityType(i)));
    return s;
}
string Buffs(unit u) {
    string s = "" + Jass::CountUnitBuffs(u) + ":";
    for (int i = 0; i < Jass::CountUnitBuffs(u); i++) s += " " + C(Jass::GetBuffTypeId(Jass::GetUnitBuffByIndex(u, i)));
    return s;
}
string Speed(unit u) { return ", speed " + R(Jass::GetUnitMoveSpeed(u)); }

unit Foot(float x, float y) { return Jass::CreateUnit(Jass::Player(0), 'hfoo', x, y, 270); }

void Types() {
    array<int> ids = {'Bslo', 'Bpoi', 'BUau', 'Bbsk', 'Broa', 'BIcb', 'BNsi', 'Bspe', 'Bhea', 'B000', 'B001', 'B002'};
    for (uint i = 0; i < ids.length(); i++)
        Line(C(ids[i]) + ": " + R(Jass::GetBuffBaseRealFieldById(ids[i], Jass::ABILITY_RLF_DURATION_NORMAL)) + " " + R(Jass::GetBuffBaseRealFieldById(ids[i], Jass::ABILITY_RLF_DURATION_HERO)) + " " + R(Jass::GetBuffBaseRealFieldById(ids[i], Jass::ABILITY_RLF_DATA_FIELD_A)) + " " + R(Jass::GetBuffBaseRealFieldById(ids[i], Jass::ABILITY_RLF_DATA_FIELD_B)));
    Line("text: " + Jass::GetBuffBaseStringFieldById('B000', Jass::BUFF_SF_TOOLTIP_NORMAL) + ", " + Jass::GetBuffBaseStringFieldById('Bslo', Jass::BUFF_SF_TOOLTIP_NORMAL));
}

// Each put on a footman of its own: what it is, how fast the footman goes, what's there when it's off.
void Every() {
    array<int> ids = {'Bslo', 'Bspe', 'BOeq', 'BNsi', 'BNdh', 'Bblo', 'Bfzy', 'Bbsk', 'Bcri', 'BNso', 'Bfro', 'Bpoi', 'Bspo', 'BEer', 'BSTN', 'Bfrz', 'Bfre', 'BPSE', 'Binf', 'Broa', 'BNht', 'Bena', 'Beng', 'Bweb', 'Binv', 'BUsl', 'Bhea', 'Bams', 'BIcb', 'BIpv', 'BHab', 'BHad', 'BOac', 'BEar', 'Bakb', 'BUav', 'Babr', 'Barm', 'Boar', 'BOae', 'Basl', 'BUau', 'BTLF', 'Bvul', 'BOvd', 'BHds', 'BIsv', 'BNss', 'Bpoc', 'BEfn', 'BHwe', 'Bdcb', 'Bdcl', 'Bdcm', 'Bdtb', 'Bdtl', 'Bdtm'};
    unit u = nil;
    for (uint i = 0; i < ids.length(); i++) {
        u = Foot(-1000 + 64 * (i % 10), -1000 - 64 * int(i / 10));
        buff b = Jass::UnitAddBuffById(u, ids[i]);
        string s = S(b) + ", " + Kinds(b) + Speed(u) + ", armor " + R(Jass::BlzGetUnitArmor(u)) + ", paused " + B(Jass::IsUnitPaused(u)) + ", seen " + B(Jass::IsUnitVisible(u, Jass::Player(1)));
        Jass::RemoveBuff(b);
        Line(s + " -> " + Jass::GetUnitBuffLevel(u, ids[i]) + Speed(u) + ", armor " + R(Jass::BlzGetUnitArmor(u)));
        Jass::RemoveUnit(u);
    }
}

void Buffed() {
    foot = Foot(0, 0);
    slow = Jass::UnitAddBuffById(foot, 'Bslo');
    Line("slow: " + S(slow) + Speed(foot) + ", again " + B(Jass::UnitAddBuffById(foot, 'Bslo') != nil) + ", its owner " + B(Jass::GetBuffOwner(slow) == foot));
    buff second = Jass::UnitAddBuffByIdEx(foot, 'Bslo', false);
    Line("two: " + B(second != nil) + ", " + Jass::CountUnitBuffsWithTypeId(foot, 'Bslo') + ", the last first " + B(Jass::GetUnitBuff(foot, 'Bslo') == second) + B(Jass::GetUnitBuffEx(foot, 'Bslo', 1) == slow) + B(Jass::GetUnitBuffEx(foot, 'Bslo', 2) == nil));
    Jass::RemoveBuff(second);
    Line("one: " + Jass::CountUnitBuffsWithTypeId(foot, 'Bslo') + Speed(foot));
    Line("a field set: " + B(Jass::SetBuffRealField(slow, Jass::ABILITY_RLF_DATA_FIELD_A, .1f)) + Speed(foot) + ", " + R(Jass::GetBuffRealField(slow, Jass::ABILITY_RLF_MOVEMENT_SPEED_FACTOR_SLO1)));
    Jass::SetBuffRealField(slow, Jass::ABILITY_RLF_DURATION_NORMAL, 33);
    Line("time: " + S(slow));
    Jass::RefreshBuff(slow);
    Line("refreshed: " + S(slow));
    Jass::SetBuffRemainingDuration(slow, 20);
    Jass::SetBuffLevel(slow, 3);
    Line("level: " + S(slow) + ", " + Jass::GetUnitBuffLevel(foot, 'Bslo'));
    Line("drawn: " + B(Jass::IsBuffDrawEnabled(slow)));
    Jass::SetBuffDrawEnabled(slow, false);
    Line("not: " + B(Jass::IsBuffDrawEnabled(slow)));
    hashtable h = Jass::InitHashtable();
    Jass::SaveBuffHandle(h, 1, 2, slow);
    Line("table: " + B(Jass::LoadBuffHandle(h, 1, 2) == slow) + ", as a buff " + B(Jass::HandleToBuff(slow) == slow));
    Line("types: " + B(Jass::SetBuffBaseRealFieldById('Bpoi', Jass::ABILITY_RLF_DAMAGE_PER_SECOND_POI1, 0)) + " " + R(Jass::GetBuffBaseRealFieldById('Bpoi', Jass::ABILITY_RLF_DATA_FIELD_A)) + " " + B(Jass::SetBuffBaseRealFieldById('Bpoi', Jass::ABILITY_RLF_DURATION_NORMAL, 8)));
    poison = Jass::UnitAddBuffById(foot, 'Bpoi');
    Line("poison: " + S(poison) + ", " + Buffs(foot));
    Line("own: " + S(Jass::UnitAddBuffById(foot, 'B000')) + ", " + Jass::GetBuffStringField(Jass::GetUnitBuff(foot, 'B000'), Jass::BUFF_SF_TOOLTIP_NORMAL));
    Line("hero's: " + S(Jass::UnitAddBuffById(hero, 'Bslo')));
    other = Foot(0, 300);
    buff stop = Jass::UnitAddBuffById(other, 'BPSE');
    Jass::IssuePointOrder(other, "move", 900, 300);
    Jass::SetBuffRemainingDuration(stop, 6);
    Line("stopped: " + S(stop));
    Line("none: " + S(Jass::UnitAddBuffById(nil, 'Bslo')) + S(Jass::UnitAddBuffById(foot, 0)) + S(Jass::GetUnitBuff(nil, 'Bslo')) + R(Jass::GetBuffRemainingDuration(nil)) + Jass::GetBuffLevel(nil) + Jass::GetUnitBuffLevel(nil, 'Bslo'));
}

string A(ability a) { return "level " + Jass::GetAbilityLevel(a) + ", cooldown " + R(Jass::GetAbilityRemainingCooldown(a)) + " of " + R(Jass::GetAbilityCooldown(a)) + " " + B(Jass::IsAbilityOnCooldown(a)) + ", seen " + B(Jass::IsAbilityVisible(a)) + ", on " + B(Jass::IsAbilityEnabled(a)); }

void Abilities() {
    hero = Jass::CreateUnit(Jass::Player(0), 'Hmkg', 0, -300, 270);
    Jass::SetHeroLevel(hero, 10, false);
    Jass::SelectHeroSkill(hero, 'AHtb');
    Jass::SelectHeroSkill(hero, 'AHtb');
    bolt = Jass::GetUnitAbility(hero, 'AHtb');
    Line("bolt: " + C(Jass::GetAbilityTypeId(bolt)) + "/" + C(Jass::GetAbilityBaseTypeId(bolt)) + ", " + A(bolt) + ", Blz's " + B(bolt == Jass::BlzGetUnitAbility(hero, 'AHtb')) + ", the hero's " + B(Jass::GetAbilityOwner(bolt) == hero) + ", another " + B(Jass::GetUnitAbility(hero, 'AHhb') != nil));
    for (int i = 0; i < 4; i++) Line("its level " + i + ": " + Jass::GetAbilityIntegerLevelField(bolt, Jass::ABILITY_ILF_MANA_COST, i) + " " + R(Jass::GetAbilityRealLevelField(bolt, Jass::ABILITY_RLF_COOLDOWN, i)) + " " + R(Jass::GetAbilityRealLevelField(bolt, Jass::ABILITY_RLF_DATA_FIELD_A, i)) + ", its type's " + Jass::GetAbilityBaseIntegerLevelFieldById('AHtb', Jass::ABILITY_ILF_MANA_COST, i) + " " + R(Jass::GetAbilityBaseRealLevelFieldById('AHtb', Jass::ABILITY_RLF_DURATION_NORMAL, i)));
    Line("the type: " + Jass::GetAbilityBaseIntegerFieldById('AHtb', Jass::ABILITY_IF_REQUIRED_LEVEL) + " " + Jass::GetAbilityBaseIntegerFieldById('AHre', Jass::ABILITY_IF_REQUIRED_LEVEL) + " " + Jass::GetAbilityBaseIntegerFieldById('AHtb', Jass::ABILITY_IF_LEVELS) + " " + B(Jass::GetAbilityBaseBooleanFieldById('AHtb', Jass::ABILITY_BF_HERO_ABILITY)) + " " + Jass::GetAbilityBaseStringFieldById('AHtb', Jass::ABILITY_SF_NAME) + ", none's " + Jass::GetAbilityBaseIntegerFieldById('XXXX', Jass::ABILITY_IF_LEVELS));
    Line("text: " + Jass::GetAbilityStringField(bolt, Jass::ABILITY_SF_NAME) + ", " + Jass::GetAbilityStringField(bolt, Jass::ABILITY_SF_ICON_NORMAL) + ", " + Jass::GetAbilityStringLevelField(bolt, Jass::ABILITY_SLF_TOOLTIP_NORMAL, 1));
    Jass::SetAbilityLevel(bolt, 3);
    Line("3: " + A(bolt));
    Jass::SetAbilityLevel(bolt, 9);
    Line("9: " + A(bolt));
    Jass::SetAbilityLevel(bolt, 2);
    Line("2: " + A(bolt));
    Jass::StartAbilityCooldown(bolt, 5);
    Line("begun: " + A(bolt));
    Jass::SetAbilityRemainingCooldown(bolt, 3);
    Line("less: " + A(bolt));
    Jass::SetAbilityRemainingCooldown(bolt, 0);
    Line("over: " + A(bolt));
    Jass::SetAbilityCooldown(bolt, 20);
    Line("20: " + A(bolt) + ", " + R(Jass::GetAbilityRealLevelField(bolt, Jass::ABILITY_RLF_COOLDOWN, 1)) + " " + R(Jass::GetAbilityRealLevelField(bolt, Jass::ABILITY_RLF_COOLDOWN, 0)));
    Jass::SetAbilityCastTime(bolt, 1);
    Line("cast time: " + R(Jass::GetAbilityCastTime(bolt)) + " " + R(Jass::GetAbilityRealLevelField(bolt, Jass::ABILITY_RLF_CASTING_TIME, 1)));
    Jass::ShowAbility(bolt, false);
    Jass::ShowUnitAbility(hero, 'AHtb', false);
    Jass::ShowAbility(bolt, true);
    Line("hidden twice, shown once: " + A(bolt));
    Jass::ShowUnitAbility(hero, 'AHtb', true);
    Line("shown: " + A(bolt) + " " + B(Jass::IsUnitAbilityVisible(hero, 'AHtb')));
    Jass::SetAbilityEnabled(bolt, false);
    Jass::SetAbilityEnabled(bolt, false);
    Line("off: " + A(bolt));
    Jass::SetAbilityEnabled(bolt, true);
    Line("on: " + A(bolt));
    Jass::DisableAbility(bolt, true, true);
    Line("both: " + A(bolt));
    Jass::EnableAbility(bolt, true, true);
    Line("neither: " + A(bolt));

    unit u = Foot(200, -300);
    ability x = Jass::UnitAddAbilityEx(u, 'ACcr', true);
    ability y = Jass::UnitAddAbilityEx(u, 'ACcr', false);
    Line("two of one: " + B(x != nil) + B(y != nil) + B(x != y) + ", a third " + B(Jass::UnitAddAbilityEx(u, 'ACcr', true) != nil) + ", " + Jass::CountUnitAbilitiesWithTypeId(u, false, 'ACcr') + " of " + Jass::CountUnitAbilities(u, false) + ", the last first " + B(Jass::GetUnitAbility(u, 'ACcr') == y) + B(Jass::GetUnitAbilityEx(u, 'ACcr', 0) == y) + B(Jass::GetUnitAbilityEx(u, 'ACcr', 1) == x) + B(Jass::GetUnitAbilityEx(u, 'ACcr', 2) == nil) + ", no type " + B(Jass::UnitAddAbilityEx(u, 'XXXX', false) != nil));
    string s;
    for (int i = 0; i < Jass::CountUnitAbilities(u, false); i++) s += " " + C(Jass::GetAbilityTypeId(Jass::GetUnitAbilityByIndex(u, i)));
    Line("all:" + s);
    Jass::ShowUnitAbilityEx(u, 'ACcr', false, true);
    Line("both hidden: " + B(Jass::IsAbilityVisible(x)) + B(Jass::IsAbilityVisible(y)));
    Jass::ShowUnitAbilityEx(u, 'ACcr', true, false);
    Line("the last shown: " + B(Jass::IsAbilityVisible(x)) + B(Jass::IsAbilityVisible(y)));
    Line("one off: " + B(Jass::UnitRemoveAbilityEx(u, 'ACcr', false)) + " " + Jass::CountUnitAbilitiesWithTypeId(u, false, 'ACcr'));
    Jass::RemoveAbility(x);
    Line("the other: " + Jass::GetUnitAbilityLevel(u, 'ACcr') + " " + Jass::GetAbilityLevel(x) + B(Jass::UnitRemoveAbilityEx(u, 'ACcr', true)));

    item i = Jass::CreateItem('rin1', 100, -300);
    Line("an item's: " + C(Jass::GetAbilityTypeId(Jass::GetItemAbilityByIndex(i, 0))));
    Jass::UnitAddItem(hero, i);
    ability q = Jass::GetItemAbilityByIndex(i, 0);
    Line("carried: " + C(Jass::GetAbilityTypeId(q)) + B(Jass::GetItemAbilityById(i, Jass::GetAbilityTypeId(q)) == q));
    Line("given: " + B(Jass::ItemAddAbilityById(i, 'AIl1') != nil) + B(Jass::ItemAddAbilityByIdEx(i, 'AIl1', false) != nil) + B(Jass::GetItemAbilityByIdEx(i, 'AIl1', 1) != nil) + B(Jass::GetItemAbilityByIdEx(i, 'AIl1', 2) != nil));
    Line("taken: " + B(Jass::ItemRemoveAbilityById(i, 'AIl1')) + B(Jass::ItemRemoveAbilityByIdEx(i, 'AIl1', true)));

    Line("a type set: " + B(Jass::SetAbilityBaseIntegerFieldById('AHhb', Jass::ABILITY_IF_REQUIRED_LEVEL, 4)) + B(Jass::SetAbilityBaseRealLevelFieldById('AHhb', Jass::ABILITY_RLF_CAST_RANGE, 0, 333)) + B(Jass::SetAbilityBaseStringFieldById('AHhb', Jass::ABILITY_SF_NAME, "Light")));
    Types2("set");
    Line("none: " + Jass::GetAbilityLevel(nil) + C(Jass::GetAbilityTypeId(nil)) + R(Jass::GetAbilityRemainingCooldown(nil)) + B(Jass::IsAbilityVisible(nil)) + B(Jass::IsAbilityEnabled(nil)) + B(Jass::GetUnitAbility(nil, 'AHtb') != nil));
}

void Types2(const string &in when) {
    unit h = Jass::CreateUnit(Jass::Player(0), 'Hpal', 0, 600, 270);
    Jass::SetHeroLevel(h, 10, false);
    Jass::SelectHeroSkill(h, 'AHhb');
    ability hb = Jass::GetUnitAbility(h, 'AHhb');
    Line(when + ", a new one: " + R(Jass::GetAbilityRealLevelField(hb, Jass::ABILITY_RLF_CAST_RANGE, 0)) + " " + Jass::GetAbilityIntegerField(hb, Jass::ABILITY_IF_REQUIRED_LEVEL) + " " + Jass::GetAbilityStringField(hb, Jass::ABILITY_SF_NAME));
    Jass::SetAbilityRealLevelField(hb, Jass::ABILITY_RLF_CAST_RANGE, 0, 222);
    string s = R(Jass::GetAbilityRealLevelField(hb, Jass::ABILITY_RLF_CAST_RANGE, 0)) + " " + R(Jass::GetAbilityBaseRealLevelFieldById('AHhb', Jass::ABILITY_RLF_CAST_RANGE, 0));
    Line("its own: " + s + ", reset " + B(Jass::ResetAbilityFieldData(hb)) + " " + R(Jass::GetAbilityRealLevelField(hb, Jass::ABILITY_RLF_CAST_RANGE, 0)) + " " + B(Jass::ResetAbilityFieldData(hb)));
    Jass::RemoveUnit(h);
}

string I(unit i) {
    if (i == nil) return "nil";
    return C(Jass::GetUnitTypeId(i)) + " " + B(Jass::IsUnitIllusion(i)) + ", deals " + R(Jass::GetIllusionDamageDealt(i)) + ", takes " + R(Jass::GetIllusionDamageReceived(i)) + ", player " + Jass::GetPlayerId(Jass::GetOwningPlayer(i)) + ", life " + R(Jass::GetWidgetLife(i)) + ", mana " + R(Jass::GetUnitState(i, Jass::UNIT_STATE_MANA)) + ", level " + Jass::GetHeroLevel(i) + ", strength " + Jass::GetHeroStr(i, true) + ", bolt " + Jass::GetUnitAbilityLevel(i, 'AHtb') + ", item " + C(Jass::GetItemTypeId(Jass::UnitItemInSlot(i, 0))) + ", " + Buffs(i);
}
string Hurt(unit by, unit u, float n) {
    float was = Jass::GetWidgetLife(u);
    Jass::UnitDamageTarget(by, u, n, true, false, Jass::ATTACK_TYPE_CHAOS, Jass::DAMAGE_TYPE_UNIVERSAL, nil);
    return R(was - Jass::GetWidgetLife(u));
}

void Illusions() {
    unit u = Jass::CreateUnit(Jass::Player(0), 'Hmkg', -500, 600, 90);
    Jass::SetHeroLevel(u, 6, false);
    Jass::SelectHeroSkill(u, 'AHtb');
    Jass::UnitAddItemById(u, 'bgst');
    Jass::SetWidgetLife(u, 300);
    Jass::SetUnitState(u, Jass::UNIT_STATE_MANA, 77);
    Line("a hero: " + I(u));
    twin = Jass::CreateIllusionFromUnitEx(u, true);
    Line("its twin: " + I(twin));
    Line("near: " + B(Jass::IsUnitInRange(twin, u, 200)));
    Line("another: " + I(Jass::CreateIllusionFromUnit(u)));
    Line("the twin's: " + I(Jass::CreateIllusionFromUnit(twin)));
    unit t = Jass::CreateIllusion(Jass::Player(1), 'hfoo', 700, 600, 45);
    Line("of a type: " + I(t) + " at " + R(Jass::GetUnitX(t)) + " " + R(Jass::GetUnitY(t)) + " " + R(Jass::GetUnitFacing(t)));
    Line("at a place: " + I(Jass::CreateIllusionAtLoc(Jass::Player(1), 'Hpal', Jass::Location(900, 600), 45)));
    Line("none: " + I(Jass::CreateIllusion(Jass::Player(1), 'XXXX', 0, 0, 0)) + I(Jass::CreateIllusionFromUnit(nil)) + R(Jass::GetIllusionDamageDealt(nil)));
    Line("hurt: " + Hurt(u, twin, 20));
    Jass::SetIllusionDamageDealt(twin, .5f);
    Jass::SetIllusionDamageReceived(twin, 3);
    Line("set: " + I(twin));
    Line("hurt: " + Hurt(u, twin, 20));
}

void Left(const string &in when) {
    Line(when + ": " + S(slow) + Speed(foot) + ", drawn " + B(Jass::IsBuffDrawEnabled(slow)) + ", " + Buffs(foot) + ", life " + R(Jass::GetWidgetLife(foot)));
    Line(when + ", poison: " + S(poison));
    Line(when + ", stopped: " + Buffs(other) + ", at " + R(Jass::GetUnitX(other)));
    Line(when + ", bolt: " + A(bolt) + ", cast time " + R(Jass::GetAbilityCastTime(bolt)));
    Line(when + ", twin: " + I(twin));
}

void main() {
    At(0.5f, function() { Abilities(); });
    At(0.7f, function() { Every(); });
    At(0.9f, function() { Types(); Buffed(); });
    At(1.1f, function() { Illusions(); });
    At(2.f, function() {
        Left("before");
        Jass::PauseBuff(slow, true);
        Line("paused: " + S(slow) + " " + B(Jass::IsBuffPaused(slow)));
        Jass::SetAbilityRemainingCooldown(bolt, 15);
        Jass::SaveGame("buffs.w3z");
    });
    At(4.f, function() {
        Left("saved");
        Jass::PauseBuff(slow, false);
        Line("goes on: " + S(slow) + " " + B(Jass::IsBuffPaused(slow)));
        Types2("still");
        buff p = Jass::UnitAddBuffById(other, 'Bpoi');
        Line("a poison: " + S(p));
        Line("a field undone: " + B(Jass::ResetBuffFieldData(slow)) + " " + S(slow) + Speed(foot) + " " + B(Jass::ResetBuffFieldData(slow)));
        Jass::SetBuffRemainingDuration(slow, 0);
        Line("ended: " + Buffs(foot));
    });
    At(9.f, function() {
        Left("later");
        Line("twin hurt: " + Hurt(foot, twin, 20));
        Line("done");
        Jass::PreloadGenClear();
        Jass::PreloadGenStart();
        for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
        Jass::PreloadGenEnd("Logs\\wc3run-buffs.txt");
        At(0.5f, function() { Jass::EndGame(false); });
    });
}
