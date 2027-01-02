array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-images.txt"); }
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); image noi = nil; image a; image b; bool its = false; void Fn() {}
string P = "ReplaceableTextures\\Selection\\SelectionCircleLarge.blp", Q = "ReplaceableTextures\\Selection\\SelectionCircleSmall.blp";
void Who() { CallbackFunc@ c = Jass::I2C(Jass::C2I(@Fn)); its = c is null; Jass::SetCameraPosition(0, 0); }
void All(image i) {
    I("type", Jass::GetImageType(i)); R("x", Jass::GetImageX(i)); R("y", Jass::GetImageY(i)); R("z", Jass::GetImageZ(i)); location l = Jass::GetImagePositionLoc(i); location nol = nil; if (l != nol) { R("loc", Jass::GetLocationX(l)); R("", Jass::GetLocationY(l)); Jass::RemoveLocation(l); } R("origin", Jass::GetImageOriginX(i)); R("", Jass::GetImageOriginY(i)); R("size", Jass::GetImageSizeX(i)); R("", Jass::GetImageSizeY(i));
}
void Rest(image i) { I("colour", Jass::GetImageColour(i)); B("always", Jass::IsImageRenderAlways(i)); B("above", Jass::IsImageRenderAboveWater(i)); B("visible", Jass::IsImageVisible(i)); R("height", Jass::GetImageConstantHeight(i)); T("texture", Jass::GetImageTexture(i)); }
void Made() { a = Jass::CreateImage(P, 256, 128, 0, 100, 50, 7, 64, 32, 0, 1); All(a); End("made"); Rest(a); End("  more"); b = Jass::CreateImageSimple(P, 200, 100, -300, 40, 5, 2); B("simple", b != noi); All(b); End("simple"); Rest(b); End("  more"); }
void Shown() { Jass::SetImageRenderAlways(a, true); Jass::SetImageColor(a, 255, 128, 64, 200); Jass::SetImageConstantHeight(a, true, 33); Jass::SetImageAboveWater(a, true, true); Jass::SetImageType(a, 3); Rest(a); I("type", Jass::GetImageType(a)); End("set"); Jass::SetImageRender(a, true); Jass::ShowImage(a, false); Jass::SetImageAboveWater(a, false, true); Jass::SetImageConstantHeight(a, false, 44); Rest(a); End("hidden"); Jass::ShowImage(a, true); }
void Places() { Jass::SetImageX(a, -20); Jass::SetImageY(a, 30); Jass::SetImageZ(a, 9); All(a); End("moved"); location l = Jass::Location(150, 250); Jass::SetImagePositionLoc(a, l); Jass::RemoveLocation(l); All(a); End("to a location"); }
void Sizes() { Jass::SetImageSizeX(a, 300); All(a); End("size x"); Jass::SetImageSizeY(a, 310); All(a); End("size y"); Jass::SetImageSize(a, 400); All(a); End("size"); Jass::SetImageSizeEx(a, 100, 200); All(a); End("size both"); Jass::SetImageOriginX(a, 11); All(a); End("origin x"); Jass::SetImageOriginY(a, 12); All(a); End("origin y"); Jass::SetImageOrigin(a, 13); All(a); End("origin"); Jass::SetImageOriginEx(a, 14, 15); All(a); End("origin both"); }
void Texture() { Jass::SetImageTexture(a, Q); T("texture", Jass::GetImageTexture(a)); End("texture"); Jass::SetImageTexture(a, "no\\such.blp"); T("none", Jass::GetImageTexture(a)); End("no texture"); Jass::SetImageTexture(a, Q); }
void Screen() { Jass::SetImagePosition(a, 0, 0, 0); R("x", Jass::GetImageScreenX(a)); R("y", Jass::GetImageScreenY(a)); Jass::SetImagePosition(a, 500, 300, 0); R("x", Jass::GetImageScreenX(a)); R("y", Jass::GetImageScreenY(a)); End("screen"); }
void Bad() {
    image c = Jass::CreateImage("no\\such.blp", 64, 64, 0, 0, 0, 0, 0, 0, 0, 1); B("none", c == noi); I("id", Jass::GetHandleId(c)); End("no file"); if (its) return;
    for (int k = 0; k < 2; k++) { image i = k == 0 ? noi : c; All(i); Rest(i); R("screen", Jass::GetImageScreenX(i)); Jass::SetImageX(i, 1); Jass::SetImageSize(i, 1); Jass::SetImageOrigin(i, 1); Jass::SetImageTexture(i, Q); Jass::SetImagePositionLoc(i, nil); End("none"); }
    image d = Jass::CreateImageSimple(P, 64, 64, 0, 0, 0, 1); Jass::DestroyImage(d); All(d); Jass::SetImageSize(d, 100); Jass::SetImageTexture(d, Q); End("gone");
    Jass::SetImageSize(a, 0); Jass::SetImageSize(a, -5); Jass::SetImageSize(a, 1.0e30); All(a); End("sizes that aren't");
}
void Later() { All(a); Rest(a); End("kept"); All(b); Rest(b); End("kept"); Jass::DestroyImage(a); Jass::DestroyImage(b); }
// (None is left by then: a save of 1.26a keeps no images.)
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("images.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Who, @Wait, @Made, @Shown, @Places, @Sizes, @Texture, @Screen, @Bad, @Later, @Wait, @Saved, @Wait, @Wait, @Wait};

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
