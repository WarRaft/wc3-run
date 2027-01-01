array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-doodads.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in s) { text += w + " '" + s + "'; "; }
string C4(int v) { return Jass::Id2String(v); }
doodad none; doodad a; doodad b; doodad made; doodad high;
void D(const string &in w, doodad d) {
    B("is", d != none); I("i", Jass::GetDoodadIndex(d)); T("id", C4(Jass::GetDoodadTypeId(d))); R("x", Jass::GetDoodadX(d)); R("y", Jass::GetDoodadY(d)); R("z", Jass::GetDoodadZ(d)); R("s", Jass::GetDoodadScale(d)); R("ts", Jass::GetDoodadTimeScale(d)); I("c", Jass::GetDoodadColour(d)); I("pc", Jass::GetHandleId(Jass::GetDoodadPlayerColour(d))); End(w);
    R("mx", Jass::GetDoodadMatrixScaleX(d)); R("my", Jass::GetDoodadMatrixScaleY(d)); R("mz", Jass::GetDoodadMatrixScaleZ(d)); R("yaw", Jass::GetDoodadYaw(d)); R("face", Jass::GetDoodadFacing(d)); R("pitch", Jass::GetDoodadPitch(d)); R("roll", Jass::GetDoodadRoll(d)); B("vis", Jass::IsDoodadVisible(d)); B("frozen", Jass::IsDoodadAnimationFrozen(d)); R("off", Jass::GetDoodadAnimationOffsetPercent(d)); End(w + " turn");
    T("model", Jass::GetDoodadModel(d)); for (int k = 0; k < 3; k++) T("t" + k, Jass::GetDoodadTexture(d, k)); T("m00", Jass::GetDoodadMaterialTexture(d, 0, 0)); End(w + " model");
}
void Make() { I("count", Jass::GetDoodadCount()); for (int k = 0; k < Jass::GetDoodadCount(); k++) { doodad d = Jass::GetDoodadByIndex(k); I("h" + k, Jass::GetHandleId(d)); T("", C4(Jass::GetDoodadTypeId(d))); } End("all"); a = Jass::GetDoodadByIndex(0); b = Jass::GetDoodadByIndex(1); B("same", a == Jass::GetDoodadByIndex(0)); End("same"); }
void Read() { for (int k = 0; k < 4; k++) D("d" + k, Jass::GetDoodadByIndex(k)); }
void Null() { D("null", none); }
void Out() { B("-1", Jass::GetDoodadByIndex(-1) == none); B("99", Jass::GetDoodadByIndex(99) == none); End("out"); }
void Screen() { location l = Jass::GetDoodadPositionLoc(a); R("lx", Jass::GetLocationX(l)); R("ly", Jass::GetLocationY(l)); End("screen"); }
void SetPlace() { Jass::SetDoodadX(a, -100.0f); D("x", a); Jass::SetDoodadY(a, -200.0f); D("y", a); Jass::SetDoodadZ(a, 77.0f); D("z", a); Jass::SetDoodadPosition(a, 50.0f, 60.0f); D("pos", a); Jass::SetDoodadPositionWithZ(a, 51.0f, 61.0f, 71.0f); D("posz", a); Jass::SetDoodadPositionLoc(a, Jass::Location(10.0f, 20.0f)); D("loc", a); }
void SetLook() { Jass::SetDoodadScale(a, 2.0f); D("scale", a); Jass::SetDoodadTimeScale(a, 0.5f); D("time", a); Jass::SetDoodadColour(a, 0x80402010); D("colour", a); Jass::SetDoodadVertexColour(a, 1, 2, 3, 300); D("vertex", a); Jass::SetDoodadPlayerColour(a, Jass::ConvertPlayerColor(3)); D("player", a); }
void SetTurn() { Jass::SetDoodadYaw(a, 45.0f); D("yaw", a); Jass::SetDoodadPitch(a, 30.0f); D("pitch", a); Jass::SetDoodadRoll(a, 20.0f); D("roll", a); Jass::SetDoodadFacing(a, 90.0f); D("facing", a); Jass::SetDoodadOrientation(a, 10.0f, 20.0f, 30.0f); D("orient", a); Jass::SetDoodadOrientationEx(a, 10.0f, 20.0f, 30.0f, 3); D("orient3", a); Jass::SetDoodadMatrixScale(a, 1.5f, 2.0f, 0.5f); D("sized", a); Jass::ResetDoodadMatrix(a); D("reset", a); }
void SetModel() { Jass::SetDoodadModel(a, "units\\human\\Peasant\\Peasant.mdl"); D("model", a); }
void SetModelX() { Jass::SetDoodadModelEx(b, "units\\human\\Footman\\Footman.mdl", 3); D("modelx", b); }
void SetTex() { Jass::SetDoodadTexture(b, "Textures\\Knight.blp", 0); D("tex", b); }
void SetMat() { Jass::SetDoodadMaterialTexture(b, "Textures\\Peasant.blp", 0, 0); D("mat", b); }
void SetRepl() { Jass::SetDoodadReplaceableTexture(b, "Textures\\Knight.blp", 1); D("repl", b); }
void Anim() { Jass::SetDoodadAnimationEx(b, "stand"); D("stand", b); Jass::SetDoodadAnimationByIndex(b, 1); D("by 1", b); Jass::QueueDoodadAnimation(b, "death"); Jass::QueueDoodadAnimationByIndex(b, 0); Jass::SetDoodadAnimationWithRarity(b, "stand", Jass::RARITY_RARE); Jass::SetDoodadAnimationWithRarityByIndex(b, 0, Jass::RARITY_RARE); D("queued", b); Jass::SetDoodadAnimationOffsetPercent(b, 0.5f); D("half", b); Jass::SetDoodadAnimationFrozen(b, true); D("frozen", b); Jass::SetDoodadAnimationFrozen(b, false); D("thawed", b); }
void Show() { Jass::ShowDoodad(a, false); D("hidden", a); Jass::ShowDoodad(a, true); D("shown", a); }
void Create() { made = Jass::CreateDoodad('D000', 100.0f, 200.0f, 90.0f, 1.5f, 0); I("count", Jass::GetDoodadCount()); D("made", made); high = Jass::CreateDoodadZ('D000', 300.0f, 200.0f, 55.0f, 45.0f, 2.0f, 2); I("count", Jass::GetDoodadCount()); D("high", high); B("a still", Jass::GetDoodadByIndex(0) == a); End("a"); D("a", a); }
void CreateOdd() { doodad t = Jass::CreateDoodad('LTlt', 400.0f, 200.0f, 90.0f, 1.0f, 0); D("tree", t); I("count", Jass::GetDoodadCount()); End("tree"); doodad u = Jass::CreateDoodad('D000', 500.0f, 200.0f, 90.0f, 0.0f, 99); D("var 99", u); }
void CreateNo() { doodad n = Jass::CreateDoodad('XXXX', 400.0f, 200.0f, 90.0f, 1.0f, 0); B("is", n != none); I("count", Jass::GetDoodadCount()); End("XXXX"); }
void Remove() { doodad two = Jass::GetDoodadByIndex(2); Jass::RemoveDoodad(two); I("count", Jass::GetDoodadCount()); B("same", Jass::GetDoodadByIndex(2) == two); D("2 now", Jass::GetDoodadByIndex(2)); D("made", made); }
void Twice() { Jass::RemoveDoodad(made); Jass::RemoveDoodad(made); I("count", Jass::GetDoodadCount()); End("twice"); }
int n = 0;
void Each() { doodad d = Jass::GetEnumDoodad(); n++; I("e", Jass::GetDoodadIndex(d)); }
bool Fil() { I("f", Jass::GetDoodadIndex(Jass::GetFilterDoodad())); return true; }
bool Odd1() { return Jass::GetDoodadIndex(Jass::GetFilterDoodad()) % 2 == 1; }
boolexpr nof;
void Enum() {
    Jass::EnumDoodadsInRange(-300.0f, -700.0f, 450.0f, nof, @Each); End("range"); Jass::EnumDoodadsInRange(-300.0f, -700.0f, 400.0f, Jass::Filter(@Fil), @Each); End("range 400 filter"); Jass::EnumDoodadsInRange(-300.0f, -700.0f, 4000.0f, Jass::Filter(@Odd1), @Each); End("odd");
    Jass::EnumDoodadsInRangeEx(-300.0f, -700.0f, 4000.0f, 'D000', false, nof, @Each); End("ex D000"); Jass::EnumDoodadsInRangeEx(-300.0f, -700.0f, 4000.0f, 0, false, nof, @Each); End("ex 0"); Jass::EnumDoodadsInRangeEx(-300.0f, -700.0f, 4000.0f, -1, false, nof, @Each); End("ex -1"); Jass::EnumDoodadsInRangeEx(-300.0f, -700.0f, 4000.0f, 'D000', true, nof, @Each); End("ex nearest"); Jass::EnumDoodadsInRangeEx(-300.0f, -700.0f, 4000.0f, 'D000', true, Jass::Filter(@Odd1), @Each); End("ex nearest odd");
}
void EnumR() { rect r = Jass::Rect(-800.0f, -800.0f, -300.0f, -600.0f); Jass::EnumDoodadsInRect(r, nof, @Each); End("rect"); Jass::EnumDoodadsInRectEx(r, 'D000', false, nof, @Each); End("rect ex"); Jass::EnumDoodadsInRectEx(r, 'D000', true, nof, @Each); End("rect nearest"); B("none now", Jass::GetEnumDoodad() == none); B("filter none", Jass::GetFilterDoodad() == none); End("outside"); }
void Lists() { handlelist l = Jass::HandleListCreate(); Jass::HandleListEnumDoodadsInRange(l, -300.0f, -700.0f, 4000.0f, nof); I("n", Jass::HandleListGetDoodadCount(l)); I("all", Jass::HandleListGetCount(l)); for (int k = 0; k < 4; k++) I("", Jass::GetDoodadIndex(Jass::HandleListGetDoodadByIndex(l, k))); End("list"); Jass::HandleListClear(l); Jass::HandleListEnumDoodadsInRect(l, Jass::Rect(-800.0f, -800.0f, -300.0f, -600.0f), Jass::Filter(function() { I("f", Jass::GetDoodadIndex(Jass::HandleListGetFilterDoodad())); return true; })); I("n", Jass::HandleListGetDoodadCount(l)); Jass::HandleListForEach(l, function() { I("e", Jass::GetDoodadIndex(Jass::HandleListGetEnumDoodad())); }); End("list rect"); }
void Table() { hashtable t = Jass::InitHashtable(); B("saved", Jass::SaveDoodadHandle(t, 1, 2, a)); B("same", Jass::LoadDoodadHandle(t, 1, 2) == a); B("nothing", Jass::LoadDoodadHandle(t, 1, 3) == none); B("to", Jass::HandleToDoodad(a) == a); End("table"); }
void AsImage() { war3image w = a; R("x", Jass::GetWar3ImageX(w)); T("m", Jass::GetWar3ImageModel(w)); End("as image"); }
// A war3image's natives, of a doodad.
void AsOther() {
    war3image w = b; war3image one = Jass::CreateUnit(Jass::Player(0), 'hfoo', -480.0f, -600.0f, 0.0f);
    Jass::SetWar3ImageHeight(w, 40.0f); R("height", Jass::GetWar3ImageHeight(w)); R("z", Jass::GetDoodadZ(b)); Jass::ResetWar3ImageZ(w); R("z", Jass::GetDoodadZ(b));
    Jass::SetWar3ImageVisible(w, false); B("seen", Jass::IsDoodadVisible(b)); Jass::SetWar3ImageVisible(w, true); B("seen", Jass::IsWar3ImageVisible(w));
    B("near", Jass::IsWar3ImageInRange(one, w, 100.0f)); B("nearer", Jass::IsWar3ImageInRange(w, one, 50.0f));
    hashtable t = Jass::InitHashtable(); Jass::SaveWar3ImageHandle(t, 1, 2, w); B("table", Jass::LoadWar3ImageHandle(t, 1, 2) == w); End("as another");
}
// What a save has to keep.
void Keep() {
    Jass::SetDoodadPositionWithZ(high, 350.0f, 250.0f, 90.0f); Jass::SetDoodadOrientation(high, 30.0f, 40.0f, 50.0f); Jass::SetDoodadColour(high, 0xFFFF8040); Jass::SetDoodadAnimationByIndex(high, 2);
    Jass::SetDoodadPitch(a, 15.0f); Jass::SetDoodadAnimationFrozen(b, true); Jass::ShowDoodad(Jass::GetDoodadByIndex(4), false); D("high kept", high);
}
void Again() { for (int k = 0; k < Jass::GetDoodadCount(); k++) D("later " + k, Jass::GetDoodadByIndex(k)); D("its", high); I("count", Jass::GetDoodadCount()); End("later"); }
// More of them, once loaded too.
void Late() { doodad d = Jass::CreateDoodad('D000', 0.0f, 400.0f, 180.0f, 1.0f, 1); I("new", Jass::GetDoodadIndex(d)); Jass::RemoveDoodad(Jass::GetDoodadByIndex(5)); Jass::SetDoodadAnimationFrozen(b, false); Jass::ShowDoodad(Jass::GetDoodadByIndex(4), true); End("late"); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("doodads.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Make, @Read, @Null, @Out, @Screen, @Create, @CreateOdd, @CreateNo, @Wait, @Enum, @EnumR, @Lists, @Table, @AsImage, @AsOther, @SetPlace, @SetLook, @SetTurn, @Show, @Wait, @Anim, @SetModelX, @Wait, @SetModel, @SetRepl, @SetTex, @SetMat, @Remove, @Twice, @Keep, @Wait, @Saved, @Wait, @Again, @Wait, @Late, @Wait, @Again};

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
