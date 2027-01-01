array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-trackables.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in s) { text += w + " '" + s + "'; "; }
trackable none; trackable a; trackable b; trackable other;
void D(const string &in w, trackable d) {
    B("is", d != none); R("x", Jass::GetTrackableX(d)); R("y", Jass::GetTrackableY(d)); R("z", Jass::GetTrackableZ(d)); R("h", Jass::GetTrackableHeight(d)); R("s", Jass::GetTrackableScale(d)); R("ts", Jass::GetTrackableTimeScale(d)); I("c", Jass::GetTrackableColour(d)); I("pc", Jass::GetHandleId(Jass::GetTrackablePlayerColour(d))); End(w);
    R("mx", Jass::GetTrackableMatrixScaleX(d)); R("my", Jass::GetTrackableMatrixScaleY(d)); R("mz", Jass::GetTrackableMatrixScaleZ(d)); R("yaw", Jass::GetTrackableYaw(d)); R("face", Jass::GetTrackableFacing(d)); R("pitch", Jass::GetTrackablePitch(d)); R("roll", Jass::GetTrackableRoll(d)); B("vis", Jass::IsTrackableVisible(d)); B("frozen", Jass::IsTrackableAnimationFrozen(d)); End(w + " turn");
    T("model", Jass::GetTrackableModel(d)); for (int k = 0; k < 3; k++) T("t" + k, Jass::GetTrackableTexture(d, k)); T("m00", Jass::GetTrackableMaterialTexture(d, 0, 0)); I("an", Jass::GetTrackableCurrentAnimationId(d)); T("name", Jass::GetTrackableCurrentAnimationName(d)); R("px", Jass::GetTrackableModelObjectX(d, "origin")); R("pz", Jass::GetTrackableModelObjectZ(d, "origin")); End(w + " model");
}
void Make() { a = Jass::CreateTrackable("units\\human\\Footman\\Footman.mdl", 100.0f, 200.0f, 90.0f); b = Jass::CreateTrackable("units\\human\\Peasant\\Peasant.mdl", 300.0f, 200.0f, 45.0f); other = Jass::CreateTrackable("nothing.mdl", 700.0f, 200.0f, 0.0f); }
void Read() { D("a", a); D("b", b); D("no model", other); }
void Null() { D("null", none); }
void SetPlace() { Jass::SetTrackableX(a, -100.0f); D("x", a); Jass::SetTrackableY(a, -200.0f); D("y", a); Jass::SetTrackableZ(a, 77.0f); D("z", a); Jass::SetTrackableHeight(a, 33.0f); D("height", a); Jass::SetTrackablePosition(a, 50.0f, 60.0f); D("pos", a); Jass::SetTrackablePositionWithZ(a, 51.0f, 61.0f, 71.0f); D("posz", a); Jass::SetTrackablePositionLoc(a, Jass::Location(10.0f, 20.0f)); D("loc", a); }
void SetLook() { Jass::SetTrackableScale(a, 2.0f); D("scale", a); Jass::SetTrackableTimeScale(a, 0.5f); D("time", a); Jass::SetTrackableColour(a, 0x80402010); D("colour", a); Jass::SetTrackableAlpha(a, 99); D("alpha", a); Jass::SetTrackableVertexColour(a, 1, 2, 3, 300); D("vertex", a); Jass::SetTrackablePlayerColour(a, Jass::ConvertPlayerColor(3)); D("player", a); }
void SetTurn() { Jass::SetTrackableYaw(a, 45.0f); D("yaw", a); Jass::SetTrackablePitch(a, 30.0f); D("pitch", a); Jass::SetTrackableRoll(a, 20.0f); D("roll", a); Jass::SetTrackableFacing(a, 90.0f); D("facing", a); Jass::SetTrackableOrientation(a, 10.0f, 20.0f, 30.0f); D("orient", a); Jass::SetTrackableOrientationEx(a, 10.0f, 20.0f, 30.0f, 3); D("orient3", a); Jass::SetTrackableMatrixScale(a, 1.5f, 2.0f, 0.5f); D("sized", a); Jass::ResetTrackableMatrix(a); D("reset", a); }
void SetModel() { Jass::SetTrackableModel(a, "units\\human\\Peasant\\Peasant.mdl"); D("model", a); Jass::SetTrackableModelEx(b, "units\\human\\Footman\\Footman.mdl", 3); D("modelx", b); }
void SetTex() { Jass::SetTrackableReplaceableTexture(b, "Textures\\Knight.blp", 1); D("repl", b); Jass::SetTrackableMaterialTexture(b, "Textures\\Peasant.blp", 0, 0); D("mat", b); Jass::SetTrackableTexture(b, "Textures\\Knight.blp", 0); D("tex", b); }
void Anim() { Jass::SetTrackableAnimation(b, "attack"); D("attack", b); Jass::SetTrackableAnimationByIndex(b, 1); D("by 1", b); Jass::QueueTrackableAnimation(b, "death"); Jass::QueueTrackableAnimationByIndex(b, 0); Jass::SetTrackableAnimationWithRarity(b, "stand", Jass::RARITY_RARE); Jass::SetTrackableAnimationWithRarityByIndex(b, 0, Jass::RARITY_RARE); D("queued", b); Jass::SetTrackableAnimationOffsetPercent(b, 0.5f); R("half", Jass::GetTrackableAnimationOffsetPercent(b)); End("half"); Jass::SetTrackableAnimationFrozen(b, true); D("frozen", b); Jass::SetTrackableAnimationFrozen(b, false); D("thawed", b); }
void Show() { Jass::SetTrackableVisible(a, false); D("hidden", a); Jass::SetTrackableVisible(a, true); D("shown", a); spriteflag f = Jass::ConvertSpriteFlag(16); B("f16", Jass::IsTrackableSpriteFlag(a, f)); Jass::SetTrackableSpriteFlag(a, f, true); B("f16", Jass::IsTrackableSpriteFlag(a, f)); Jass::SetTrackableSpriteFlag(a, f, false); End("flag"); }
string Who(trackable t) { return t == a ? "a" : t == b ? "b" : t == other ? "other" : t == none ? "none" : "?"; }
void Each() { T("e", Who(Jass::GetEnumTrackable())); }
bool Fil() { T("f", Who(Jass::GetFilterTrackable())); return true; }
bool NotB() { return Jass::GetFilterTrackable() != b; }
boolexpr nof;
void Enum() { Jass::EnumTrackablesInRange(100.0f, 200.0f, 250.0f, nof, @Each); End("range"); Jass::EnumTrackablesInRange(100.0f, 200.0f, 4000.0f, Jass::Filter(@Fil), @Each); End("range all"); Jass::EnumTrackablesInRange(100.0f, 200.0f, 200.0f, Jass::Filter(@NotB), @Each); End("range 200 not b"); T("now", Who(Jass::GetEnumTrackable())); T("f", Who(Jass::GetFilterTrackable())); T("t", Who(Jass::GetTriggerTrackable())); End("outside"); }
void Near() { B("200", Jass::IsTrackableInRange(a, b, 200.0f)); B("199", Jass::IsTrackableInRange(a, b, 199.0f)); B("xy", Jass::IsTrackableInRangeXY(a, 150.0f, 200.0f, 50.0f)); B("loc", Jass::IsTrackableInRangeLoc(a, Jass::Location(150.0f, 200.0f), 40.0f)); B("null", Jass::IsTrackableInRange(a, none, 4000.0f)); End("near"); }
void AsImage() { war3image w = a; R("x", Jass::GetWar3ImageX(w)); T("m", Jass::GetWar3ImageModel(w)); R("yaw", Jass::GetWar3ImageYaw(w)); End("as image"); }
// (What a sprite gives; where on the screen's by its size.)
void Look() { location l = Jass::GetTrackablePositionLoc(a); R("lx", Jass::GetLocationX(l)); R("ly", Jass::GetLocationY(l)); sprite no; sprite s = Jass::GetTrackableSprite(a); B("sprite", s != no); R("its x", Jass::GetSpriteX(s)); End("sprite"); }
// What a save has to keep.
void Keep() { Jass::SetTrackablePositionWithZ(a, 150.0f, 250.0f, 90.0f); Jass::SetTrackableOrientation(a, 30.0f, 40.0f, 50.0f); Jass::SetTrackableColour(a, 0xFFFF8040); Jass::SetTrackableScale(a, 1.5f); Jass::SetTrackablePosition(b, 320.0f, 220.0f); Jass::SetTrackableFacing(b, 200.0f); Jass::SetTrackableVisible(other, false); D("kept", a); }
void Again() { D("later a", a); D("later b", b); D("later other", other); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("trackables.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Make, @Read, @Null, @Near, @AsImage, @Enum, @Look, @SetPlace, @SetLook, @SetTurn, @Show, @SetModel, @Wait, @SetTex, @Anim, @Keep, @Wait, @Saved, @Wait, @Again};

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
