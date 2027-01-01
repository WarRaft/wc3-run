array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-fog-modifiers.txt"); }
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1); player nop = nil; fogmodifier nof = nil; rect nor = nil; location nol = nil;
fogmodifier a, b, c;
string F(float r) { return Jass::R2SW(r, 1, 1); }
string P(player p) { return p == nop ? "nil" : "" + Jass::GetPlayerId(p); }
void Wait() {}

string States(fogmodifier m) { string s; for (int i = 1; i < 512; i *= 2) s += Jass::IsFogModifierFogState(m, Jass::ConvertFogState(i)) ? "1" : "0"; return s; }
string Edges(fogmodifier m) { rect r = Jass::GetFogModifierRect(m); if (r == nor) return "nil"; string s = F(Jass::GetRectMinX(r)) + "," + F(Jass::GetRectMinY(r)) + "," + F(Jass::GetRectMaxX(r)) + "," + F(Jass::GetRectMaxY(r)); Jass::RemoveRect(r); return s; }
void D(fogmodifier m, const string &in w) { T("state", States(m)); I("mask", Jass::GetFogModifierPlayerMask(m)); T("for", P(Jass::GetFogModifierForPlayer(m))); R("x", Jass::GetFogModifierX(m)); R("y", Jass::GetFogModifierY(m)); R("z", Jass::GetFogModifierZ(m)); R("r", Jass::GetFogModifierRadius(m)); T("rect", Edges(m)); End(w); }
// What a player sees along a line: visible, fogged, masked.
string Line(float y, player p) { string s; for (float x = -1536; x <= 1536; x += 256) s += Jass::IsVisibleToPlayer(x, y, p) ? "v" : Jass::IsFoggedToPlayer(x, y, p) ? "f" : Jass::IsMaskedToPlayer(x, y, p) ? "m" : "?"; return s; }
void M(const string &in w) { Jass::FogUpdate(); T("me", Line(256, me)); T("foe", Line(256, foe)); End("seen, " + w); }

// Whether it's UjAPI's own, which gives no rect, and crashes once one with a radius is saved or destroyed.
bool its = false;
void Mk() { Jass::FogMaskEnable(true); Jass::FogEnable(true); a = Jass::CreateFogModifierRect(me, Jass::FOG_OF_WAR_VISIBLE, Jass::Rect(-512, 0, 512, 768), false, false); b = Jass::CreateFogModifierRadius(me, Jass::FOG_OF_WAR_MASKED, 100, 200, 600, true, true); its = Jass::GetFogModifierRect(a) == nor; c = Jass::CreateFogModifierRadiusLoc(foe, Jass::FOG_OF_WAR_FOGGED, Jass::Location(-300, 400), 300, false, true); D(a, "a rect"); D(b, "a radius"); D(c, "a location"); D(nof, "nil"); }
void Players() { Jass::AddFogModifierPlayer(b, foe); D(b, "another too"); Jass::AddFogModifierPlayer(b, Jass::Player(15)); Jass::RemoveFogModifierPlayer(b, me); D(b, "not me"); Jass::SetFogModifierForPlayer(b, Jass::Player(3)); D(b, "for 3"); Jass::SetFogModifierPlayerMask(b, 5); D(b, "mask 5"); string s; for (int i = 0; i < 8; i++) s += Jass::IsFogModifierPlayerMask(b, i) ? "1" : "0"; T("is", s); End("masks"); Jass::AddFogModifierPlayer(b, nop); Jass::SetFogModifierForPlayer(b, nop); Jass::RemoveFogModifierPlayer(b, nop); D(b, "nil players"); Jass::SetFogModifierPlayerMask(b, 0); D(b, "no one's"); Jass::SetFogModifierPlayerMask(b, -1); D(b, "all's"); }
void States2() { Jass::SetFogModifierFogState(c, Jass::FOG_OF_WAR_VISIBLE, true); D(c, "visible too"); Jass::SetFogModifierFogState(c, Jass::FOG_OF_WAR_FOGGED, false); D(c, "not fogged"); Jass::SetFogModifierFogState(c, Jass::FOG_OF_WAR_USE_SHARED_VISION, true); Jass::SetFogModifierFogState(c, Jass::FOG_OF_WAR_AFTER_UNITS, false); D(c, "shared, before units"); Jass::SetFogModifierFogState(c, Jass::FOG_OF_WAR_STARTED, true); D(c, "started"); Jass::FogModifierStop(c); D(c, "stopped"); Jass::FogModifierStart(c); D(c, "started by its own"); Jass::FogModifierStop(c); B("any", Jass::IsFogModifierFogState(c, Jass::ConvertFogState(5))); B("none", Jass::IsFogModifierFogState(c, Jass::ConvertFogState(0))); End("both"); }
void Places() { Jass::SetFogModifierX(b, 321); Jass::SetFogModifierY(b, -50); Jass::SetFogModifierZ(b, 77); D(b, "x, y, z"); Jass::SetFogModifierRadius(b, 222); D(b, "radius"); Jass::SetFogModifierRadius(b, -5); D(b, "radius -5"); Jass::SetFogModifierRadiusEx(b, 1, 2, 300); D(b, "radius at a place"); Jass::SetFogModifierPosition(b, 10, 20); D(b, "position"); Jass::SetFogModifierPositionWithZ(b, 11, 21, 31); D(b, "position, z"); Jass::SetFogModifierPositionLoc(b, Jass::Location(40, 50)); D(b, "to a location"); Jass::SetFogModifierPositionLoc(b, nol); D(b, "to nil"); Jass::SetFogModifierRect(b, Jass::Rect(0, 0, 1, 1)); Jass::SetFogModifierRectEx(b, 0, 0, 1, 1); D(b, "a radius's rect"); }
void Rects() { Jass::SetFogModifierRect(a, Jass::Rect(-100, -200, 300, 400)); D(a, "rect set"); Jass::SetFogModifierRectEx(a, 0, 10, 100, 210); D(a, "by edges"); Jass::SetFogModifierRectEx(a, 300, 410, 100, 210); D(a, "the other way"); Jass::SetFogModifierRect(a, nor); D(a, "nil set"); Jass::SetFogModifierX(a, 0); D(a, "x"); Jass::SetFogModifierPosition(a, 1000, 500); D(a, "position"); Jass::SetFogModifierZ(a, 5); Jass::SetFogModifierRadius(a, 400); D(a, "z, radius"); Jass::SetFogModifierRadiusEx(a, 10, 20, 300); D(a, "radius at a place"); }
// The fog itself.
fogmodifier s, t;
void Seen() { s = Jass::CreateFogModifierRadius(me, Jass::FOG_OF_WAR_VISIBLE, 0, 256, 600, false, false); Jass::FogModifierStart(s); M("600"); Jass::SetFogModifierRadius(s, 1100); M("1100"); Jass::SetFogModifierRadius(s, 300); M("300"); Jass::SetFogModifierPosition(s, 1000, 256); M("moved"); Jass::AddFogModifierPlayer(s, foe); M("another's too"); Jass::RemoveFogModifierPlayer(s, me); M("another's only"); Jass::SetFogModifierPlayerMask(s, 3); Jass::SetFogModifierFogState(s, Jass::FOG_OF_WAR_VISIBLE, false); Jass::SetFogModifierFogState(s, Jass::FOG_OF_WAR_FOGGED, true); M("fogged"); Jass::SetFogModifierFogState(s, Jass::FOG_OF_WAR_FOGGED, false); Jass::SetFogModifierFogState(s, Jass::FOG_OF_WAR_MASKED, true); M("masked"); Jass::FogModifierStop(s); M("stopped"); }
void Seen2() { M("later"); t = Jass::CreateFogModifierRect(me, Jass::FOG_OF_WAR_VISIBLE, Jass::Rect(-1400, 0, -700, 512), false, false); Jass::FogModifierStart(t); M("a rect"); Jass::SetFogModifierRectEx(t, 200, 0, 900, 512); M("by edges"); Jass::SetFogModifierPosition(t, -400, 256); M("moved"); Jass::SetFogModifierFogState(t, Jass::FOG_OF_WAR_RECT, false); M("of no kind"); if (!its) { Jass::SetFogModifierFogState(t, Jass::ConvertFogState(32), true); M("no location"); } Jass::SetFogModifierFogState(t, Jass::FOG_OF_WAR_RADIUS, true); Jass::SetFogModifierRadiusEx(t, 800, 256, 500); M("a radius now"); D(t, "a radius now"); if (!its) { Jass::SetFogModifierRadius(t, 1000000000); D(t, "a great one"); M("a great one"); Jass::SetFogModifierPosition(t, -1000000, 1000000); M("far away"); } Jass::SetFogModifierRadiusEx(t, 800, 256, 500); }
// By a location: after it while it's moved, by a point of its own once it's set a place.
// (One whose location is removed isn't to be saved: the game falls of it once loaded.)
fogmodifier u; location l;
void Seen3() { if (its) return; l = Jass::Location(-1400, 256); u = Jass::CreateFogModifierRadiusLoc(foe, Jass::FOG_OF_WAR_VISIBLE, l, 300, false, false); Jass::FogModifierStart(u); M("by a location"); Jass::MoveLocation(l, 800, 256); M("it moved"); D(u, "it moved"); Jass::SetFogModifierX(u, 0); M("set x"); D(u, "set x"); R("x", Jass::GetLocationX(l)); End("the location"); Jass::DestroyFogModifier(u); u = Jass::CreateFogModifierRadiusLoc(foe, Jass::FOG_OF_WAR_VISIBLE, l, 300, false, false); Jass::FogModifierStart(u); Jass::RemoveLocation(l); M("it removed"); D(u, "it removed"); Jass::DestroyFogModifier(u); u = Jass::CreateFogModifierRadiusLoc(foe, Jass::FOG_OF_WAR_VISIBLE, Jass::Location(-800, 256), 300, false, false); Jass::FogModifierStart(u); }
// What a save has to keep.
void Later() { D(a, "kept a"); D(b, "kept b"); D(c, "kept c"); D(s, "kept s"); D(t, "kept t"); if (!its) D(u, "kept u"); M("kept"); }
void After() { Jass::FogModifierStart(s); Jass::SetFogModifierFogState(s, Jass::FOG_OF_WAR_MASKED, false); Jass::SetFogModifierFogState(s, Jass::FOG_OF_WAR_VISIBLE, true); M("after"); if (its) return; Jass::DestroyFogModifier(s); Jass::DestroyFogModifier(t); Jass::DestroyFogModifier(u); M("gone"); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved || its) return; saved = true; Jass::SaveGame("fog-modifiers.w3z"); }); }
array<CallbackFunc@> all = {@Mk, @Players, @States2, @Places, @Rects, @Wait, @Seen, @Wait, @Wait, @Seen2, @Wait, @Seen3, @Wait, @Later, @Saved, @Wait, @Wait, @Wait, @Later, @After, @Wait};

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
