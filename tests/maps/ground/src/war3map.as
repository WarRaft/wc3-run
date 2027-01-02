array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-ground.txt"); }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 2) + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
float Seen(float x, float y) { location l = Jass::Location(x, y); float z = Jass::GetLocationZ(l); Jass::RemoveLocation(l); return z; }
bool Near(float a, float b) { return a - b < 0.01f && b - a < 0.01f; }
// (What's seen goes by the frames: only with nothing dug.)
void At(const string &in w, float x, float y, bool still) {
    text = w + " " + int(x) + "," + int(y) + ": ";
    R("ground", Jass::GetTerrainHeightAt(x, y)); B("water", Jass::IsWaterAt(x, y)); B("deep", Jass::IsWaterDeepAt(x, y)); B("shore", Jass::IsShoreAt(x, y)); R("its height", Jass::GetWaterHeightAt(x, y)); R("depth", Jass::GetWaterDepthAt(x, y));
    if (still) B("seen as the game's", Near(Jass::GetSurfaceHeightAt(x, y), Seen(x, y))); if (still && !Jass::IsWaterAt(x, y)) B("the ground too", Near(Jass::GetTerrainHeightAt(x, y), Seen(x, y)));
    lines.insertLast(text);
}
void All(const string &in w, bool still) {
    for (int k = 0; k < 9; k++) At(w, -1536.0f + k * 40.0f, 1000.0f, still);
    At(w, -800, 1000, still); At(w, -330, 1000, still); for (int k = 0; k < 5; k++) At(w, 256.0f + k * 50.0f, 1030.0f, still); At(w, 900, 1000, still); At(w, -2500, 0, still); At(w, -3300, -2000, still); At(w, 4096, 4096, still); At(w, -4096, -4096, still);
}
void Off() { At("off", 5000, 0, true); At("off", 0, -4200, true); At("off", 1.0e30f, 0, true); At("off", Jass::Pow(10.0f, 38.0f) * 100.0f, 0, true); }
void Dig() { Jass::TerrainDeformCrater(-1000, 1000, 400, 200, 400, true); Jass::TerrainDeformCrater(900, 1000, 400, -400, 400, true); Jass::TerrainDeformCrater(-2500, 0, 400, 100, 400, true); Jass::TerrainDeformCrater(-3300, -2000, 400, 90, 8000, false); }
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("ground.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Wait, function() { All("still", true); }, @Off, @Dig, function() { All("dug", false); }, function() { All("dug", false); }, @Wait, @Wait, @Saved, @Wait, @Wait, function() { All("kept", false); }, @Wait};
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
