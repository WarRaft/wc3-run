array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-conversions.txt"); }
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); handle noh = nil;
string F(float r) { return Jass::R2SW(r, 1, 1); }
void Wait() {}

int Id(handle h) { return h == noh ? 0 : Jass::GetHandleId(h); }
// Whether it's UjAPI's own: its I2C gives none, its minimap what was in memory.
bool its = false;
void Fn() { n++; }
void Gn() { n += 10; }
int n = 0, kept = 0;
void Types() { I("field", Id(Jass::MAPPED_FIELD_BONE)); I("chest", Id(Jass::ATTACHMENT_TYPE_CHEST)); I("turret", Id(Jass::BONE_TYPE_TURRET)); I("cursor", Id(Jass::CURSORANIM_TYPE_DOWN)); I("damage", Id(Jass::DAMAGE_FLAG_ACTUAL_ATTACK)); I("time", Id(Jass::TIME_TYPE_MILLISECOND)); I("stage", Id(Jass::RENDER_STAGE_TEXTTAG)); I("connection", Id(Jass::CONNECTION_TYPE_REPLAY)); I("made", Id(Jass::ConvertTimeType(77))); End("types"); I("yes", Jass::B2I(true)); I("no", Jass::B2I(false)); T("yes", Jass::B2S(true)); T("no", Jass::B2S(false)); End("booleans"); }
void Handles() { unit u = Jass::CreateUnit(me, 'hfoo', 0, 0, 270); int i = Jass::GetHandleId(u); handle h = Jass::IntegerToHandle(i); B("same", h == u); I("id", Jass::GetHandleId(h) - i); T("name", Jass::GetUnitName(Jass::HandleToUnit(h))); End("a unit"); array<int> all = {0, 1, 5, -1, 1048575, 2000000, 2147483647}; for (uint k = 0; k < all.length(); k++) I("" + all[k], Id(Jass::IntegerToHandle(all[k]))); End("numbers"); }
void Codes() { int a = Jass::C2I(@Fn), b = Jass::C2I(@Gn); B("none", a == 0); B("same", a == Jass::C2I(@Fn)); B("differ", a != b); I("nil", Jass::C2I(null)); CallbackFunc@ c = Jass::I2C(a); its = c is null; if (!its) { c(); I("n", n); Jass::TimerStart(Jass::CreateTimer(), 0.1f, false, Jass::I2C(b)); kept = b; } End("codes"); }
void Codes2() { I("n", n); array<int> bad = {0, -1, 100000, 2147483647, -2147483647}; for (uint i = 0; i < bad.length(); i++) { CallbackFunc@ c = Jass::I2C(bad[i]); B("" + bad[i], c is null); } End("codes that aren't"); }
void E(const string &in s) { string b = Jass::StringToBase64(s); T(s, b); T("back", Jass::StringFromBase64(b)); End("base64"); }
// (Under 1024 characters: the game itself falls once loaded of a save with a longer string.)
void Base64() { E(""); E("a"); E("ab"); E("abc"); E("Hello, World!"); E("Привет"); string s; for (int i = 0; i < 60; i++) s += "0123456789"; I("length", Jass::StringLength(Jass::StringToBase64(s))); B("back", Jass::StringFromBase64(Jass::StringToBase64(s)) == s); End("long"); T("YQ", Jass::StringFromBase64("YQ")); T("YWI", Jass::StringFromBase64("YWI")); End("without ="); if (its) return; array<string> bad = {"Y", "!!!!", "YW-_", "====", "YQ==YQ==", "YWJj YWJj"}; for (uint i = 0; i < bad.length(); i++) T(bad[i], Jass::StringFromBase64(bad[i])); End("what isn't"); }
// Text files do nothing, and none is made.
void Files() { if (its) return; textfilehandle nof = nil; textfilehandle f = Jass::TextFileOpen("wc3run-text-file.txt"); B("none", f == nof); Jass::TextFileWriteLine(f, "a line"); I("lines", Jass::TextFileCountLines(f)); T("line", Jass::TextFileReadLine(f, 1)); T("all", Jass::TextFileReadAllLines(f) + Jass::TextFileRead(f)); T("path", Jass::TextFileGetPath(f)); I("size", Jass::TextFileGetSize(f) + Jass::TextFileGetSizeByPath("wc3run-text-file.txt")); hashtable h = Jass::InitHashtable(); B("saved", Jass::SaveTextFileHandle(h, 1, 1, f)); B("loaded none", Jass::LoadTextFileHandle(h, 1, 1) == nof); Jass::TextFileClear(f); Jass::TextFileClose(f); Jass::TextFileDelete(f); B("there", Jass::TextFileExists("wc3run-text-file.txt")); End("files"); }
string X(float x, float y, float z) { return Jass::R2SW(Jass::WorldToScreenX(x, y, z), 1, 3) + "," + Jass::R2SW(Jass::WorldToScreenY(x, y, z), 1, 3); }
string W(float x, float y) { return F(Jass::ScreenToWorldX(x, y)) + "," + F(Jass::ScreenToWorldY(x, y)) + "," + F(Jass::ScreenToWorldZ(x, y)); }
string M(float x, float y) { return Jass::R2SW(Jass::WorldToMinimapX(x, y, 0), 1, 4) + "," + Jass::R2SW(Jass::WorldToMinimapY(x, y, 0), 1, 4); }
string Q(float x, float y) { return F(Jass::MinimapToWorldX(x, y)) + "," + F(Jass::MinimapToWorldY(x, y)) + "," + F(Jass::MinimapToWorldZ(x, y)); }
void Camera() { Jass::SetCameraPosition(0, 0); }
void Screen() { T("0", X(0, 0, 0)); T("z 200", X(0, 0, 200)); T("x 500", X(500, 0, 0)); T("y 500", X(0, 500, 0)); T("far", X(90000, 0, 0)); if (!its) T("behind", X(0, -5000, 0)); End("to the screen"); T("middle", W(0.4, 0.3)); T("low", W(0.2, 0.2)); T("top", W(0.6, 0.5)); T("off", W(-1, 2)); End("from the screen"); T("300,200", W(Jass::WorldToScreenX(300, 200, 0), Jass::WorldToScreenY(300, 200, 0))); T("-400,-100", W(Jass::WorldToScreenX(-400, -100, 0), Jass::WorldToScreenY(-400, -100, 0))); End("there and back"); }
void Minimap() { if (its) return; T("0", M(0, 0)); T("x 500", M(500, 0)); T("y 500", M(0, 500)); T("far", M(90000, 0)); End("to the minimap"); T("0", Q(0, 0)); T("off", Q(0.4, 0.3)); T("300,200", Q(Jass::WorldToMinimapX(300, 200, 0), Jass::WorldToMinimapY(300, 200, 0))); T("-900,-700", Q(Jass::WorldToMinimapX(-900, -700, 0), Jass::WorldToMinimapY(-900, -700, 0))); rect r = Jass::GetWorldBounds(); T("least", M(Jass::GetRectMinX(r), Jass::GetRectMinY(r))); T("most", M(Jass::GetRectMaxX(r), Jass::GetRectMaxY(r))); End("from the minimap"); }
// A function's number is kept by a save.
void Later() { if (its) return; B("same", kept == Jass::C2I(@Gn)); n = 0; CallbackFunc@ c = Jass::I2C(kept); if (!(c is null)) c(); I("n", n); End("kept"); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("conversions.w3z"); }); }
array<CallbackFunc@> all = {@Types, @Handles, @Codes, @Wait, @Codes2, @Base64, @Files, @Camera, @Wait, @Wait, @Screen, @Minimap, @Saved, @Wait, @Wait, @Wait, @Later, @Screen, @Minimap, @Wait};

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
