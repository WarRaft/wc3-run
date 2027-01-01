array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-lightnings.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1); boolexpr nof;
lightning a, b, z;
void D(const string &in w, lightning l) {
    R("SourceX", Jass::GetLightningSourceX(l)); R("SourceY", Jass::GetLightningSourceY(l)); R("SourceZ", Jass::GetLightningSourceZ(l)); R("TargetX", Jass::GetLightningTargetX(l)); R("TargetY", Jass::GetLightningTargetY(l)); R("TargetZ", Jass::GetLightningTargetZ(l)); End(w);
    R("Length", Jass::GetLightningLength(l)); R("Width", Jass::GetLightningWidth(l)); R("NoiseScaling", Jass::GetLightningNoiseScaling(l)); R("TextureCoordinates", Jass::GetLightningTextureCoordinates(l)); R("Duration", Jass::GetLightningDuration(l)); T("tex", Jass::GetLightningTexture(l)); End(w + " numbers");
    I("c", Jass::GetLightningColour(l)); I("ca", Jass::GetLightningColourA(l)); I("cr", Jass::GetLightningColourR(l)); I("cg", Jass::GetLightningColourG(l)); I("cb", Jass::GetLightningColourB(l)); End(w + " colour");
}
void Make() { Jass::FogMaskEnable(false); Jass::FogEnable(false); a = Jass::AddLightningEx("CLPB", false, 1.0f, 2.0f, 103.0f, 400.0f, 500.0f, 206.0f); b = Jass::AddLightning("DRAL", false, -300.0f, 0.0f, 300.0f, 10.0f); D("a", a); D("b", b); }
void Loc() { location l = Jass::GetLightningSourcePositionLoc(a); R("x", Jass::GetLocationX(l)); R("y", Jass::GetLocationY(l)); l = Jass::GetLightningTargetPositionLoc(a); R("x", Jass::GetLocationX(l)); R("y", Jass::GetLocationY(l)); End("loc"); }
void SetXs() { Jass::SetLightningSourceX(a, 11.0f); D("sx", a); Jass::SetLightningSourceY(a, 12.0f); Jass::SetLightningSourceZ(a, 13.0f); Jass::SetLightningTargetX(a, 21.0f); Jass::SetLightningTargetY(a, 22.0f); Jass::SetLightningTargetZ(a, 23.0f); D("set", a); }
void SetLoc() { Jass::SetLightningSourcePositionLoc(a, Jass::Location(31.0f, 32.0f)); Jass::SetLightningTargetPositionLoc(a, Jass::Location(41.0f, 42.0f)); D("loc set", a); }
void SetCol() { B("set", Jass::SetLightningColour(a, 10, 20, 30, 40)); D("coloured", a); B("set", Jass::SetLightningColour(a, 300, -1, 30, 40)); D("over", a); B("set", Jass::SetLightningColor(b, 0.5f, 0.25f, 1.0f, 0.75f)); D("colored", b); }
void SetNum() { Jass::SetLightningLength(a, 77.0f); Jass::SetLightningWidth(a, 33.0f); Jass::SetLightningNoiseScaling(a, 0.3f); Jass::SetLightningTextureCoordinates(a, 0.01f); Jass::SetLightningDuration(a, 0.5f); D("numbers", a); }
void SetNeg() { Jass::SetLightningLength(b, -5.0f); Jass::SetLightningWidth(b, -3.0f); Jass::SetLightningNoiseScaling(b, -1.0f); Jass::SetLightningDuration(b, 0.0f); D("negative", b); Jass::SetLightningLength(b, 50.0f); Jass::SetLightningWidth(b, 50.0f); }
void SetTex() { Jass::SetLightningTexture(a, "ReplaceableTextures\\Weather\\LightningForked.blp"); D("textured", a); }
void Null() { D("null", z); B("set", Jass::SetLightningColour(z, 1, 2, 3, 4)); Jass::SetLightningSourceX(z, 1.0f); End("null set"); }
void Ended() { Jass::DestroyLightning(a); D("gone", a); }
effect ea, eb, ec, ee;
int n = 0;
void Each() { effect x = Jass::GetEnumSpecialEffect(); n++; text += (x == ea ? "a " : x == eb ? "b " : x == ec ? "c " : "? "); }
bool Fil() { effect x = Jass::GetFilterSpecialEffect(); text += (x == ea ? "fa " : x == eb ? "fb " : x == ec ? "fc " : "f? "); return x != eb; }
void MakeE() { ea = Jass::AddSpecialEffect("units\\human\\Footman\\Footman.mdl", 0.0f, 0.0f); eb = Jass::AddSpecialEffect("units\\human\\Footman\\Footman.mdl", 100.0f, 0.0f); ec = Jass::AddSpecialEffect("units\\human\\Footman\\Footman.mdl", 300.0f, 0.0f); End("made"); }
void In(float r) { Jass::EnumSpecialEffectsInRange(0.0f, 0.0f, r, nof, @Each); End("range " + Jass::R2S(r)); }
void Rng() { In(0.0f); In(50.0f); In(99.0f); In(100.0f); In(101.0f); In(150.0f); In(200.0f); In(299.0f); In(301.0f); In(500.0f); In(601.0f); In(-5.0f); }
void Flt() { Jass::EnumSpecialEffectsInRange(0.0f, 0.0f, 1000.0f, Jass::Filter(@Fil), @Each); End("filter"); }
void Out() { B("enum", Jass::GetEnumSpecialEffect() == ee); B("filter", Jass::GetFilterSpecialEffect() == ee); B("trigger", Jass::GetTriggerSpecialEffect() == ee); End("out"); }
void Wid() { unit u = Jass::CreateUnit(me, 'hfoo', 20.0f, 0.0f, 0.0f); effect w = Jass::AddSpecialEffectTarget("units\\human\\Footman\\Footman.mdl", u, "origin"); Jass::EnumSpecialEffectsInRange(0.0f, 0.0f, 1000.0f, nof, @Each); B("w", w == ee); End("attached too"); }
void EndedE() { Jass::DestroyEffect(eb); Jass::EnumSpecialEffectsInRange(0.0f, 0.0f, 1000.0f, nof, @Each); End("one gone"); }
void Dup() { B("dup", Jass::IsBuffBarRenderDuplicates()); Jass::SetBuffBarRenderDuplicates(true); B("dup", Jass::IsBuffBarRenderDuplicates()); End("bar"); }
// What a save has to keep: a number between two gone, two to be had again.
lightning c, e, f, g;
void Keep() {
    c = Jass::AddLightningEx("CLPB", false, -500.0f, -300.0f, 50.0f, -100.0f, -300.0f, 50.0f); lightning x = Jass::AddLightningEx("DRAB", false, 0.0f, 0.0f, 0.0f, 1.0f, 1.0f, 1.0f); e = Jass::AddLightningEx("DRAM", false, 100.0f, -300.0f, 50.0f, 500.0f, -300.0f, 50.0f); f = Jass::AddLightningEx("HWPB", false, 0.0f, 0.0f, 0.0f, 1.0f, 1.0f, 1.0f);
    Jass::DestroyLightning(x); Jass::DestroyLightning(f); Jass::SetLightningColour(c, 255, 128, 0, 200); Jass::SetLightningWidth(c, 90.0f); Jass::SetLightningTexture(e, "ReplaceableTextures\\Weather\\LightningForked.blp"); D("kept c", c); D("kept e", e);
}
void Later() { D("later a", a); D("later b", b); D("later c", c); D("later e", e); D("later gone", f); }
void LaterE() { In(1000.0f); }
// (The last gone is had again first: a.)
void Add() { g = Jass::AddLightning("LEAS", false, 0.0f, 0.0f, 300.0f, 300.0f); B("is a", g == a); D("new", g); Jass::MoveLightningEx(c, false, 1.0f, 2.0f, 3.0f, 4.0f, 5.0f, 6.0f); D("moved", c); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("lightnings.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Make, @Loc, @SetXs, @SetLoc, @SetCol, @SetNum, @SetNeg, @SetTex, @Null, @MakeE, @Rng, @Flt, @Out, @Wid, @EndedE, @Keep, @Wait, @Saved, @Wait, @Later, @LaterE, @Ended, @Add};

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
