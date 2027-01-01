array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-destructables.txt"); }
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); destructable nod = nil; destructable tree, other, dead, barrel;
string F(float r) { return Jass::R2SW(r, 1, 2); }
void Wait() {}

destructable D(int id, float x, float y, int v) { return Jass::CreateDestructable(id, x, y, 90, 1.5f, v); }
void Mk() { Jass::FogMaskEnable(false); Jass::FogEnable(false); tree = D('LTlt', 0, 300, 3); other = D('LTlt', 200, 300, 1); dead = Jass::CreateDeadDestructable('LTlt', 400, 300, 90, 1.5f, 2); barrel = D('LTbr', 0, 500, 0); }
void Vs(const string &in w) { I("tree", Jass::GetDestructableVariation(tree)); T("model", Jass::GetDestructableModel(tree)); T("dead", Jass::GetDestructableModel(dead)); T("barrel", Jass::GetDestructableModel(barrel)); R("life", Jass::GetDestructableLife(tree)); End("variation " + w); }
void V(int v) { Jass::SetDestructableVariation(tree, v); Jass::SetDestructableVariation(dead, v); Jass::SetDestructableVariation(barrel, v); }
void Variations() { Vs("made"); I("nil", Jass::GetDestructableVariation(nod)); End("nil"); for (int i = 0; i < 10; i += 4) { V(i); Vs("" + i); } V(99); Vs("99"); V(-1); Vs("-1"); Jass::SetDestructableVariationEx(tree, 5, true); Jass::SetDestructableVariationEx(dead, 5, true); Jass::SetDestructableVariationEx(barrel, 5, true); Vs("5 that moves"); Jass::SetDestructableVariationEx(tree, 6, false); Jass::SetDestructableVariationEx(dead, 6, false); Vs("6"); Jass::SetDestructableVariation(nod, 1); Jass::SetDestructableVariationEx(nod, 1, true); }
void Fell() { Jass::KillDestructable(tree); Vs("killed"); }
void Up() { Jass::DestructableRestoreLife(tree, 50, false); Vs("up again"); }
void Bs(const string &in w) { B("tree", Jass::IsDestructableBlighted(tree)); B("other", Jass::IsDestructableBlighted(other)); B("dead", Jass::IsDestructableBlighted(dead)); B("barrel", Jass::IsDestructableBlighted(barrel)); B("nil", Jass::IsDestructableBlighted(nod)); End("blighted " + w); }
void Blight() { Bs("at first"); Jass::SetDestructableBlighted(tree, true); Jass::SetDestructableBlighted(barrel, true); Jass::SetDestructableBlighted(nod, true); Bs("two"); Jass::SetDestructableBlighted(tree, false); Bs("one"); Jass::SetBlight(me, 0, 300, 600, true); Bs("the ground"); }
void Blight2() { Bs("later"); Jass::SetDestructableBlighted(tree, false); Bs("off on it"); }
void Blight3() { Bs("off later"); Jass::SetBlight(me, 0, 300, 700, false); Bs("the ground off"); Jass::SetDestructableBlighted(other, true); }
void N(destructable d, const string &in w) { T("name", Jass::GetDestructableStringField(d, Jass::DESTRUCTABLE_SF_NAME)); T("by it", Jass::GetDestructableName(d)); T("model", Jass::GetDestructableStringField(d, Jass::DESTRUCTABLE_SF_MODEL)); End(w); }
void Names() { N(tree, "tree"); N(barrel, "barrel"); B("set", Jass::SetDestructableStringField(tree, Jass::DESTRUCTABLE_SF_NAME, "Oak")); N(tree, "named"); N(other, "another"); B("set", Jass::SetDestructableStringField(tree, Jass::DESTRUCTABLE_SF_NAME, "")); N(tree, "no name"); Jass::SetDestructableStringField(barrel, Jass::DESTRUCTABLE_SF_MODEL, "units\\human\\Footman\\Footman"); N(barrel, "model"); Jass::SetDestructableVariation(barrel, 0); N(barrel, "its type's again"); B("nil", Jass::SetDestructableStringField(nod, Jass::DESTRUCTABLE_SF_NAME, "a")); B("unknown", Jass::SetDestructableStringField(tree, Jass::ConvertDestructableStringField('XXXX'), "a")); End("not set"); }
int n = 0; string got;
void Each() { n++; destructable d = Jass::GetEnumDestructable(); got += F(Jass::GetDestructableX(d)) + "," + F(Jass::GetDestructableY(d)) + " "; }
bool West() { n += 100; return Jass::GetDestructableX(Jass::GetFilterDestructable()) < 250; }
void E(float x, float y, float r, boolexpr f, const string &in w) { Jass::EnumDestructablesInRange(x, y, r, f, @Each); I("n", n); T("at", got); n = 0; got = ""; End(w); }
void Enum() { for (int i = 0; i < 6; i++) D('LTbr', 1000 + 128 * i, 1024, 0); Jass::KillDestructable(D('LTlt', 1024, 1216, 0)); E(1024, 1024, 128, nil, "round 128"); E(1024, 1024, 260, nil, "round 260"); E(1024, 1024, 0, nil, "round 0"); E(1024, 1024, -5, nil, "round -5"); E(0, 300, 420, Jass::Condition(@West), "of the west"); E(99000, 0, 900, nil, "nowhere"); Jass::EnumDestructablesInRange(0, 0, 900, nil, null); Jass::EnumDestructablesInRange(0, 300, 420, Jass::Condition(@West), null); I("n", n); n = 0; End("no code"); }
// What a save has to keep.
void Keep() { Jass::SetDestructableStringField(tree, Jass::DESTRUCTABLE_SF_NAME, "Oak"); Jass::SetDestructableVariation(tree, 7); Jass::SetDestructableVariationEx(other, 4, true); Jass::SetDestructableStringField(barrel, Jass::DESTRUCTABLE_SF_MODEL, "units\\human\\Footman\\Footman"); Later(); }
void Later() { N(tree, "kept"); N(other, "kept other"); N(barrel, "kept barrel"); Vs("kept"); Bs("kept"); I("other", Jass::GetDestructableVariation(other)); End("kept"); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("destructables.w3z"); }); }

array<CallbackFunc@> all = {@Mk, @Wait, @Variations, @Wait, @Fell, @Wait, @Up, @Wait, @Blight, @Wait, @Blight2, @Wait, @Blight3, @Wait, @Names, @Enum, @Wait, @Keep, @Saved, @Wait, @Wait, @Wait, @Later, @Wait};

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
