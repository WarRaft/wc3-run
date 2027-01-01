array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-text-tags.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1);
texttag a, b, c, z;
void D(const string &in w, texttag t) {
    R("x", Jass::GetTextTagX(t)); R("y", Jass::GetTextTagY(t)); R("z", Jass::GetTextTagZ(t)); R("height", Jass::GetTextTagHeight(t)); R("vx", Jass::GetTextTagVelocityX(t)); R("vy", Jass::GetTextTagVelocityY(t)); R("vz", Jass::GetTextTagVelocityZ(t)); End(w);
    I("col", Jass::GetTextTagColour(t)); I("alpha", Jass::GetTextTagAlpha(t)); I("shadow", Jass::GetTextTagShadowColour(t)); I("salpha", Jass::GetTextTagShadowAlpha(t)); R("life", Jass::GetTextTagLifespan(t)); R("fade", Jass::GetTextTagFadepoint(t)); End(w + " look");
    B("vis", Jass::IsTextTagVisible(t)); B("susp", Jass::IsTextTagSuspended(t)); R("perm", Jass::IsTextTagPermanent(t)); T("text", Jass::GetTextTagText(t)); T("font", Jass::GetTextTagFont(t)); End(w + " more");
}
void Make() { I("limit", Jass::GetTextTagLimit()); T("base", Jass::GetBaseTextTagFont()); End("base"); a = Jass::CreateTextTag(); D("bare", a); Jass::SetTextTagText(a, "hello", 0.024f); D("text", a); Jass::SetTextTagPos(a, 100.0f, 200.0f, 30.0f); D("pos", a); b = Jass::CreateTextTag(); Jass::SetTextTagText(b, "|cffff0000red|r\nline", 0.05f); Jass::SetTextTagPos(b, -300.0f, -100.0f, 0.0f); D("b", b); I("num", Jass::GetHandleId(a)); I("num", Jass::GetHandleId(b)); End("numbers"); }
void Place() { Jass::SetTextTagX(a, 11.0f); D("x", a); Jass::SetTextTagY(a, 12.0f); D("y", a); Jass::SetTextTagZ(a, 13.0f); D("z", a); Jass::SetTextTagHeight(a, 50.0f); D("height", a); Jass::SetTextTagPositionLoc(a, Jass::Location(-900.0f, 700.0f)); D("loc", a); location l = Jass::GetTextTagPositionLoc(a); R("lx", Jass::GetLocationX(l)); R("ly", Jass::GetLocationY(l)); End("loc"); }
void Hgt() { Jass::SetTextTagHeight(a, 0.03f); D("height .03", a); Jass::SetTextTagPos(a, 100.0f, 200.0f, 30.0f); D("pos again", a); }
void Vel() { Jass::SetTextTagVelocity(a, 0.01f, 0.02f); D("vel", a); Jass::SetTextTagVelocityX(a, 0.03f); Jass::SetTextTagVelocityY(a, 0.04f); Jass::SetTextTagVelocityZ(a, 0.05f); D("vels", a); Jass::SetTextTagVelocity(a, 0.0f, 0.0f); D("vel 0", a); }
void Col() { Jass::SetTextTagColor(a, 1, 2, 3, 4); D("colour", a); Jass::SetTextTagAlpha(a, 200); D("alpha", a); Jass::SetTextTagAlpha(a, 300); D("alpha 300", a); Jass::SetTextTagShadowColour(a, 0x80102030); D("shadow", a); Jass::SetTextTagShadowAlpha(a, 64); D("salpha", a); Jass::SetTextTagShadowAlpha(a, -1); D("salpha -1", a); Jass::SetTextTagText(a, "again", 0.03f); D("text again", a); }
void Flags() { Jass::SetTextTagVisibility(a, false); D("hidden", a); Jass::SetTextTagVisibility(a, true); D("seen", a); Jass::SetTextTagSuspended(a, true); D("suspended", a); Jass::SetTextTagSuspended(a, false); Jass::SetTextTagPermanent(a, false); Jass::SetTextTagLifespan(a, 30.0f); Jass::SetTextTagFadepoint(a, 20.0f); Jass::SetTextTagAge(a, 2.0f); D("lived", a); }
void Font() { Jass::SetTextTagFont(a, "Fonts\\NIM_____.ttf", 0.04f, 0); D("font", a); Jass::SetTextTagText(a, "nim", 0.02f); D("font text", a); Jass::SetTextTagFont(b, "Fonts\\nothing.ttf", 0.04f, 0); D("no font", b); }
void FontF() { Jass::SetTextTagFont(b, "Fonts\\BLQ55Web.ttf", 0.06f, 1); D("font 1", b); T("base", Jass::GetBaseTextTagFont()); End("base then"); }
void Base() { Jass::SetBaseTextTagFont("Fonts\\NIM_____.ttf", 0.03f, 0); T("base", Jass::GetBaseTextTagFont()); End("base set"); D("a of base", a); D("b of base", b); c = Jass::CreateTextTag(); D("c", c); Jass::SetTextTagText(c, "ccc", 0.024f); D("c text", c); }
void Null() { D("null", z); }
void NullS() { Jass::SetTextTagX(z, 1.0f); Jass::SetTextTagAlpha(z, 1); Jass::SetTextTagShadowColour(z, 1); Jass::SetTextTagHeight(z, 1.0f); D("a then", a); }
void NullF() { Jass::SetTextTagFont(z, "Fonts\\NIM_____.ttf", 0.04f, 0); End("null font"); }
void Gone() { Jass::DestroyTextTag(b); D("gone", b); }
void GoneS() { Jass::SetTextTagX(b, 1.0f); Jass::SetTextTagAlpha(b, 1); texttag n = Jass::CreateTextTag(); I("num", Jass::GetHandleId(n)); D("new", n); }
texttag h1, h2;
void Hill() { Jass::TerrainDeformCrater(0.0f, 0.0f, 900.0f, -300.0f, 1, true); }
// (The game saves no deformed ground: 1.26's own code loads it flat.)
void Flat() { Jass::TerrainDeformCrater(0.0f, 0.0f, 900.0f, 300.0f, 1, true); }
void HillS() { location l = Jass::Location(0.0f, 0.0f); R("ground", Jass::GetLocationZ(l)); End("hill"); h1 = Jass::CreateTextTag(); Jass::SetTextTagText(h1, "hill", 0.024f); Jass::SetTextTagPos(h1, 0.0f, 0.0f, 30.0f); D("hill 30", h1); Jass::SetTextTagHeight(h1, 50.0f); D("hill h50", h1); Jass::SetTextTagZ(h1, 70.0f); D("hill z70", h1); Jass::SetTextTagX(h1, 2000.0f); D("off it", h1); Jass::SetTextTagPositionLoc(h1, l); D("hill loc", h1); }
// As many as there's room for, all but the first few destroyed.
array<texttag> made;
void Many() {
    int k = 0; for (; k < 1100; k++) { texttag t = Jass::CreateTextTag(); if (Jass::GetHandleId(t) == 0) break; made.insertLast(t); }
    B("past 100", k > 100); I("made", k); dictionary seen; bool twice = false; for (uint n = 0; n < made.length(); n++) { string h = "" + Jass::GetHandleId(made[n]); if (seen.exists(h)) twice = true; seen.set(h, true); } B("twice", twice); End("many");
}
// What a save has to keep: a font, a shadow, the base font, a number past 100.
texttag far;
void Keep() {
    uint at = made.length() > 500 ? 500 : 50; far = made[at]; B("far", Jass::GetHandleId(far) > 100); for (uint n = 0; n < made.length(); n++) if (n != at) Jass::DestroyTextTag(made[n]);
    Jass::SetTextTagText(far, "far", 0.03f); Jass::SetTextTagPos(far, 1500.0f, 100.0f, 20.0f); Jass::SetTextTagFont(far, "Fonts\\NIM_____.ttf", 0.05f, 0); Jass::SetTextTagShadowColour(far, 0xFF00FF00); Jass::SetTextTagVisibility(far, true); D("kept far", far); D("kept c", c);
}
void Later() { D("later far", far); D("later c", c); T("base", Jass::GetBaseTextTagFont()); End("later base"); }
void LaterT() { Jass::SetTextTagText(far, "further", 0.02f); D("later text", far); }
void More() { texttag n = Jass::CreateTextTag(); B("new", Jass::GetHandleId(n) != 0); B("another", n != far); Jass::SetTextTagText(n, "new", 0.02f); D("later new", n); Jass::DestroyTextTag(far); D("later gone", far); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("text-tags.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Make, @Place, @Hgt, @Vel, @Col, @Flags, @Font, @FontF, @Base, @Null, @NullS, @NullF, @Gone, @GoneS, @Hill, @HillS, @Flat, @Wait, @Many, @Keep, @Saved, @Wait, @Later, @LaterT, @More};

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
