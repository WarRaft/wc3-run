array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-string-bytes.txt"); }
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); handle noh = nil;
// Whether it's UjAPI's own: its I2C gives none.
bool its = false; void Fn() { n++; } void Gn() { n += 10; } int n = 0;
void Who() { CallbackFunc@ c = Jass::I2C(Jass::C2I(@Fn)); its = c is null; }
void Find(const string &in s, const string &in w, bool cs) {
    // (UjAPI counts nothing for ever.)
    if (its && w == "") return;
    text = "\"" + s + "\" \"" + w + "\" " + (cs ? "as is" : "any case") + " "; B("in", Jass::StringContains(s, w, cs)); I("at", Jass::StringFind(s, w, cs)); I("first", Jass::StringFindFirstOf(s, w, cs)); I("not", Jass::StringFindFirstNotOf(s, w, cs)); I("last", Jass::StringFindLastOf(s, w, cs)); I("last not", Jass::StringFindLastNotOf(s, w, cs)); End("find");
}
void Finds() { for (int k = 0; k < 2; k++) { bool cs = k == 0; Find("Hello, hello World", "hello", cs); Find("Hello, hello World", "l", cs); Find("Hello", "xyz", cs); Find("Hello", "", cs); Find("", "a", cs); Find("", "", cs); Find("aaaa", "aa", cs); Find("Привет, мир", "привет", cs); Find("Привет, мир", "мир", cs); Find("ab", "abc", cs); } }
void Trim(const string &in s, bool cs) { T("of", s); T("left", Jass::StringTrimLeft(s, cs)); T("right", Jass::StringTrimRight(s, cs)); T("both", Jass::StringTrim(s, cs)); T("back", Jass::StringReverse(s, cs)); End(cs ? "trim" : "trim any"); }
void Trims() { for (int k = 0; k < 2; k++) { bool cs = k == 0; Trim("  Two Words  ", cs); Trim("none", cs); Trim("   ", cs); Trim("", cs); Trim("\t\n tab \n", cs); Trim("Мир", cs); } }
void Rep(const string &in s, const string &in a, const string &in b, bool cs) { T(s + "|" + a + "|" + b, Jass::StringReplace(s, a, b, cs)); }
void Reps() { for (int k = 0; k < 2; k++) { bool cs = k == 0; Rep("one Two one", "one", "1", cs); Rep("One one", "one", "ones", cs); Rep("aaaa", "aa", "a", cs); Rep("Keep Case", "x", "y", cs); Rep("Keep", "e", "", cs); if (!its) Rep("Keep", "", "-", cs); Rep("", "a", "b", cs); Rep("Мир", "и", "о", cs); End(cs ? "replace" : "replace any"); } }
void Ins(const string &in s, const string &in w, int at, bool cs) { T(s + "|" + w + "|" + at, Jass::StringInsert(s, w, at, cs)); }
void Inss() { for (int k = 0; k < 2; k++) { bool cs = k == 0; Ins("Hello", "XY", 0, cs); Ins("Hello", "XY", 2, cs); Ins("Hello", "XY", 5, cs); Ins("", "XY", 0, cs); Ins("Hello", "", 1, cs); End(cs ? "insert" : "insert any"); } Ins("Hello", "XY", 6, true); Ins("Hello", "XY", 100, true); Ins("Hello", "XY", -1, true); Ins("Hello", "XY", -100, true); End("insert off"); }
hashtable h; unit u; int kept = 0;
int Id(handle x) { return x == noh ? 0 : Jass::GetHandleId(x); }
void Tables() {
    h = Jass::InitHashtable(); u = Jass::CreateUnit(me, 'hfoo', 0, 0, 270); hashtable none = nil;
    B("unit", Jass::SaveHandle(h, 1, 1, u)); B("same", Jass::LoadHandle(h, 1, 1) == u); B("as a unit", Jass::LoadUnitHandle(h, 1, 1) == u); B("there", Jass::HaveSavedHandle(h, 1, 1)); End("a unit");
    B("null", Jass::SaveHandle(h, 1, 2, nil)); B("there", Jass::HaveSavedHandle(h, 1, 2)); I("read", Id(Jass::LoadHandle(h, 1, 2))); I("no key", Id(Jass::LoadHandle(h, 7, 7))); if (!its) { B("no table", Jass::SaveHandle(none, 1, 1, u)); I("of none", Id(Jass::LoadHandle(none, 1, 1))); } End("null");
    Jass::SaveUnitHandle(h, 2, 1, u); B("a unit's", Jass::LoadHandle(h, 2, 1) == u); Jass::SaveInteger(h, 2, 2, 77); I("an integer", Id(Jass::LoadHandle(h, 2, 2))); B("a race", Jass::SaveHandle(h, 2, 3, Jass::RACE_ORC)); I("race", Id(Jass::LoadHandle(h, 2, 3))); Jass::SaveFogStateHandle(h, 2, 4, Jass::FOG_OF_WAR_VISIBLE); I("fog", Id(Jass::LoadHandle(h, 2, 4))); End("others");
    B("attack", Jass::SaveAttackTypeHandle(h, 3, 1, Jass::ATTACK_TYPE_CHAOS)); B("damage", Jass::SaveDamageTypeHandle(h, 3, 2, Jass::DAMAGE_TYPE_FIRE)); B("weapon", Jass::SaveWeaponTypeHandle(h, 3, 3, Jass::WEAPON_TYPE_WOOD_HEAVY_BASH));
    I("attack", Jass::GetHandleId(Jass::LoadAttackTypeHandle(h, 3, 1))); I("damage", Jass::GetHandleId(Jass::LoadDamageTypeHandle(h, 3, 2))); I("weapon", Jass::GetHandleId(Jass::LoadWeaponTypeHandle(h, 3, 3))); I("none", Jass::GetHandleId(Jass::LoadWeaponTypeHandle(h, 3, 4))); B("there", Jass::HaveSavedHandle(h, 3, 1)); B("as an integer", Jass::HaveSavedInteger(h, 3, 1)); I("crossed", Jass::GetHandleId(Jass::LoadDamageTypeHandle(h, 3, 1))); End("types");
}
void Codes() { B("code", Jass::SaveCode(h, 4, 1, @Gn)); CallbackFunc@ c = Jass::LoadCode(h, 4, 1); B("read", !(c is null)); if (!(c is null) && !its) c(); I("n", n); B("handle", Jass::HaveSavedHandle(h, 4, 1)); B("integer", Jass::HaveSavedInteger(h, 4, 1)); if (!its) { B("null", Jass::SaveCode(h, 4, 2, null)); B("none", Jass::LoadCode(h, 4, 2) is null); B("no key", Jass::LoadCode(h, 9, 9) is null); Jass::SaveInteger(h, 4, 3, 123456); B("an integer", Jass::LoadCode(h, 4, 3) is null); Jass::TimerStart(Jass::CreateTimer(), 0.1f, false, Jass::LoadCode(h, 4, 1)); } End("codes"); }
void Codes2() { I("n", n); End("by a timer"); }
void Later() { B("unit", Jass::LoadHandle(h, 1, 1) == u); I("race", Id(Jass::LoadHandle(h, 2, 3))); I("attack", Jass::GetHandleId(Jass::LoadAttackTypeHandle(h, 3, 1))); if (!its) { n = 0; CallbackFunc@ c = Jass::LoadCode(h, 4, 1); if (!(c is null)) c(); I("n", n); } End("kept"); }
void Gone() { if (its) return; Jass::RemoveUnit(u); I("removed", Jass::GetUnitTypeId(Jass::LoadUnitHandle(h, 1, 1))); End("gone"); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("string-bytes.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Who, @Finds, @Trims, @Reps, @Inss, @Tables, @Codes, @Wait, @Codes2, @Saved, @Wait, @Wait, @Wait, @Later, @Gone, @Wait};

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
