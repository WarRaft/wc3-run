// UjAPI's natives of what has a place in the world (src/game/war3images.rs):
// a unit, a flying one, an item, a destructable, effects at a point and on a
// unit, each asked and changed: the lines of Logs\\wc3run-places.txt, ours and
// UjAPI's compared.
array<string> lines;
string text = "";
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
string N(float r) { return Jass::R2SW(r, 1, 2); }
void R(const string &in w, float r) { text += w + " " + N(r) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void S(const string &in w, const string &in s) { text += w + " [" + s + "]; "; }

array<war3image> things(6);
array<string> names = {"unit", "flying", "item", "tree", "effect", "attached"};
unit hero, flyer; effect fx, on;

void Asked(war3image w, const string &in at) {
    R("X", Jass::GetWar3ImageX(w));
    R("Y", Jass::GetWar3ImageY(w));
    R("Z", Jass::GetWar3ImageZ(w));
    R("Height", Jass::GetWar3ImageHeight(w));
    R("Facing", Jass::GetWar3ImageFacing(w));
    R("Yaw", Jass::GetWar3ImageYaw(w));
    R("Pitch", Jass::GetWar3ImagePitch(w));
    R("Roll", Jass::GetWar3ImageRoll(w));
    R("Scale", Jass::GetWar3ImageScale(w));
    R("MatrixScaleX", Jass::GetWar3ImageMatrixScaleX(w));
    R("MatrixScaleY", Jass::GetWar3ImageMatrixScaleY(w));
    R("MatrixScaleZ", Jass::GetWar3ImageMatrixScaleZ(w));
    R("TimeScale", Jass::GetWar3ImageTimeScale(w));
    if (SCREEN) R("AnimationOffsetPercent", Jass::GetWar3ImageAnimationOffsetPercent(w));
    End(at); // (a line of Preload's is 259 characters)
    if (SCREEN) I("CurrentAnimationId", Jass::GetWar3ImageCurrentAnimationId(w));
    if (SCREEN) S("CurrentAnimationName", Jass::GetWar3ImageCurrentAnimationName(w));
    S("Model", Jass::GetWar3ImageModel(w));
    I("PlayerColour", Jass::GetHandleId(Jass::GetWar3ImagePlayerColour(w)));
    B("frozen", Jass::IsWar3ImageAnimationFrozen(w)); B("visible", Jass::IsWar3ImageVisible(w)); B("invulnerable", Jass::IsWar3ImageInvulnerable(w));
}
// (UjAPI falls on an item's and a destructable's.)
void Colour(uint i) { if (i != 2 && i != 3) I("colour", Jass::GetWar3ImageVertexColour(things[i])); }
// Written before what it's of: where UjAPI falls is seen.
// (Where UjAPI falls: `lines.insertLast("doing: " + what); Write(); lines.removeLast();`.)
void Doing(const string &in what) {}
// What the screen has now (which animation, how far): another in a replay.
const bool SCREEN = false;
void All(const string &in what) { for (uint i = 0; i < things.length(); i++) { Doing(what + ", asked of " + names[i]); Asked(things[i], what + ", " + names[i]); Colour(i); End("  " + what + ", " + names[i]); } }

void Make() {
    hero = Jass::CreateUnit(Jass::Player(0), 'Hpal', 100, 200, 30);
    flyer = Jass::CreateUnit(Jass::Player(1), 'hgry', -300, 400, 90);
    fx = Jass::AddSpecialEffect("units\\human\\Footman\\Footman.mdl", 500, 500);
    on = Jass::AddSpecialEffectTarget("Abilities\\Spells\\Human\\InnerFire\\InnerFireTarget.mdl", hero, "overhead");
    things[0] = hero; things[1] = flyer;
    things[2] = Jass::CreateItem('ratc', -100, -200);
    things[3] = Jass::CreateDestructable('LTlt', 640, -640, 270, 1.25f, 0);
    things[4] = fx; things[5] = on;
    All("made");
}
void Moved() {
    for (uint i = 0; i < things.length(); i++) { Doing("Moved " + names[i]); war3image w = things[i]; Jass::SetWar3ImagePosition(w, 150 + i * 100, 50); }
    All("Moved");
}
void MovedX() {
    for (uint i = 0; i < things.length(); i++) { Doing("MovedX " + names[i]); war3image w = things[i]; Jass::SetWar3ImageX(w, 170 + i * 100); }
    All("MovedX");
}
void MovedY() {
    for (uint i = 0; i < things.length(); i++) { Doing("MovedY " + names[i]); war3image w = things[i]; Jass::SetWar3ImageY(w, -70); }
    All("MovedY");
}
void Height() {
    for (uint i = 0; i < things.length(); i++) { Doing("Height " + names[i]); war3image w = things[i]; Jass::SetWar3ImageHeight(w, 77); }
    All("Height");
}
void Z() {
    for (uint i = 0; i < things.length(); i++) { Doing("Z " + names[i]); war3image w = things[i]; Jass::SetWar3ImageZ(w, 333); }
    All("Z");
}
void MovedAfterZ() {
    for (uint i = 0; i < things.length(); i++) { Doing("MovedAfterZ " + names[i]); war3image w = things[i]; Jass::SetWar3ImagePosition(w, 180 + i * 100, 60); }
    All("MovedAfterZ");
}
void ResetZ() {
    for (uint i = 0; i < things.length(); i++) { Doing("ResetZ " + names[i]); war3image w = things[i]; Jass::ResetWar3ImageZ(w); }
    All("ResetZ");
}
void WithZ() {
    for (uint i = 0; i < things.length(); i++) { Doing("WithZ " + names[i]); war3image w = things[i]; Jass::SetWar3ImagePositionWithZ(w, 200 + i * 100, 100, 444); }
    All("WithZ");
}
void ResetZAgain() {
    for (uint i = 0; i < things.length(); i++) { Doing("ResetZAgain " + names[i]); war3image w = things[i]; Jass::ResetWar3ImageZ(w); }
    All("ResetZAgain");
}
void FacingAtOnce() {
    for (uint i = 0; i < things.length(); i++) { Doing("FacingAtOnce " + names[i]); war3image w = things[i]; Jass::SetWar3ImageFacing(w, 135, true); }
    All("FacingAtOnce");
}
void Facing() {
    for (uint i = 0; i < things.length(); i++) { Doing("Facing " + names[i]); war3image w = things[i]; Jass::SetWar3ImageFacing(w, 200, false); }
    All("Facing");
}
void Yaw() {
    for (uint i = 0; i < things.length(); i++) { Doing("Yaw " + names[i]); war3image w = things[i]; Jass::SetWar3ImageYaw(w, 45); }
    All("Yaw");
}
void Pitch() {
    for (uint i = 0; i < things.length(); i++) { Doing("Pitch " + names[i]); war3image w = things[i]; Jass::SetWar3ImagePitch(w, 20); }
    All("Pitch");
}
void Roll() {
    for (uint i = 0; i < things.length(); i++) { Doing("Roll " + names[i]); war3image w = things[i]; Jass::SetWar3ImageRoll(w, 10); }
    All("Roll");
}
void Orientation() {
    for (uint i = 0; i < things.length(); i++) { Doing("Orientation " + names[i]); war3image w = things[i]; Jass::SetWar3ImageOrientation(w, 60, 5, 15); }
    All("Orientation");
}
void Scale() {
    for (uint i = 0; i < things.length(); i++) { Doing("Scale " + names[i]); war3image w = things[i]; Jass::SetWar3ImageScale(w, 1.5f); }
    All("Scale");
}
void Matrix() {
    for (uint i = 0; i < things.length(); i++) { Doing("Matrix " + names[i]); war3image w = things[i]; Jass::SetWar3ImageMatrixScale(w, 2, 3, 0.5f); }
    All("Matrix");
}
void ResetMatrix() {
    for (uint i = 0; i < things.length(); i++) { Doing("ResetMatrix " + names[i]); war3image w = things[i]; Jass::ResetWar3ImageMatrix(w); }
    All("ResetMatrix");
}
void Speed() {
    for (uint i = 0; i < things.length(); i++) { Doing("Speed " + names[i]); war3image w = things[i]; Jass::SetWar3ImageTimeScale(w, 0.5f); }
    All("Speed");
}
void Vertex() {
    for (uint i = 0; i < things.length(); i++) { Doing("Vertex " + names[i]); war3image w = things[i]; if (i != 2 && i != 3) Jass::SetWar3ImageVertexColour(w, 10, 20, 30, 40); }
    All("Vertex");
}
void Player() {
    for (uint i = 0; i < things.length(); i++) { Doing("Player " + names[i]); war3image w = things[i]; Jass::SetWar3ImagePlayerColour(w, Jass::PLAYER_COLOR_PINK); }
    All("Player");
}
void Hidden() {
    for (uint i = 0; i < things.length(); i++) { Doing("Hidden " + names[i]); war3image w = things[i]; Jass::SetWar3ImageVisible(w, false); }
    All("Hidden");
}
void Shown() {
    for (uint i = 0; i < things.length(); i++) { Doing("Shown " + names[i]); war3image w = things[i]; Jass::SetWar3ImageVisible(w, true); }
    All("Shown");
}
void Invulnerable() {
    for (uint i = 0; i < things.length(); i++) { Doing("Invulnerable " + names[i]); war3image w = things[i]; Jass::SetWar3ImageInvulnerable(w, true); }
    All("Invulnerable");
}
void Vulnerable() {
    for (uint i = 0; i < things.length(); i++) { Doing("Vulnerable " + names[i]); war3image w = things[i]; Jass::SetWar3ImageInvulnerable(w, false); }
    All("Vulnerable");
}
void Animation() {
    for (uint i = 0; i < things.length(); i++) { Doing("Animation " + names[i]); war3image w = things[i]; Jass::SetWar3ImageAnimation(w, "attack"); }
    All("Animation");
}
void AnimationByIndex() {
    for (uint i = 0; i < things.length(); i++) { Doing("AnimationByIndex " + names[i]); war3image w = things[i]; Jass::SetWar3ImageAnimationByIndex(w, 1); }
    All("AnimationByIndex");
}
void Offset() {
    for (uint i = 0; i < things.length(); i++) { Doing("Offset " + names[i]); war3image w = things[i]; Jass::SetWar3ImageAnimationOffsetPercent(w, 0.5f); }
    All("Offset");
}
void Frozen() {
    for (uint i = 0; i < things.length(); i++) { Doing("Frozen " + names[i]); war3image w = things[i]; Jass::SetWar3ImageAnimationFrozen(w, true); }
    All("Frozen");
}
void Thawed() {
    for (uint i = 0; i < things.length(); i++) { Doing("Thawed " + names[i]); war3image w = things[i]; Jass::SetWar3ImageAnimationFrozen(w, false); }
    All("Thawed");
}
void Model() {
    for (uint i = 0; i < things.length(); i++) { Doing("Model " + names[i]); war3image w = things[i]; if (i != 5) Jass::SetWar3ImageModel(w, "units\\human\\Peasant\\Peasant.mdl"); }
    All("Model");
}
// On ground that's 200 up: which heights are over it.
void Raised() {
    // (How deep the ground is now is the screen's in the game too.)
    if (SCREEN) Jass::TerrainDeformCrater(300, 300, 1024, -200, 0, true);
    for (uint i = 0; i < things.length(); i++) if (i != 5) { Doing("raised " + names[i]); Jass::SetWar3ImagePosition(things[i], 300, 300); }
    All("raised");
}
void RaisedHeight() {
    for (uint i = 0; i < things.length(); i++) if (i != 5) { Jass::SetWar3ImageHeight(things[i], 50); }
    All("raised, height 50");
}
void RaisedZ() {
    for (uint i = 0; i < things.length(); i++) if (i != 5) { Jass::SetWar3ImageZ(things[i], 500); }
    All("raised, z 500");
}
void Still() { All("a step after"); }
void Ranges() {
    for (uint i = 0; i < things.length(); i++) {
        for (uint k = 0; k < things.length(); k++) B("", Jass::IsWar3ImageInRange(things[i], things[k], 150));
        B("xy", Jass::IsWar3ImageInRangeXY(things[i], 200, 100, 100));
        location l = Jass::Location(200, 100); B("loc", Jass::IsWar3ImageInRangeLoc(things[i], l, 100)); B("no loc", Jass::IsWar3ImageInRangeLoc(things[i], nil, 100)); Jass::RemoveLocation(l);
        location p = Jass::GetWar3ImagePositionLoc(things[i]); R("x", Jass::GetLocationX(p)); R("y", Jass::GetLocationY(p)); R("z", Jass::GetLocationZ(p)); Jass::RemoveLocation(p);
        hashtable h = Jass::InitHashtable(); B("kept", Jass::SaveWar3ImageHandle(h, 1, 2, things[i])); B("the same", Jass::LoadWar3ImageHandle(h, 1, 2) == things[i]);
        End("range, " + names[i]);
    }
}
void Saved() { Jass::SaveGame("places.w3z"); }
void Wait() {}
void Loaded() { All("after the save"); for (uint i = 0; i < things.length(); i++) if (i != 5) Jass::SetWar3ImageX(things[i], 100); All("moved after it"); }
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-places.txt");
}
int step = 0;
array<CallbackFunc@> all = {@Make, @Moved, @MovedX, @MovedY, @Height, @Z, @MovedAfterZ, @ResetZ, @WithZ, @ResetZAgain, @FacingAtOnce, @Facing, @Yaw, @Pitch, @Roll, @Orientation, @Scale, @Matrix, @ResetMatrix, @Speed, @Vertex, @Player, @Hidden, @Shown, @Invulnerable, @Vulnerable, @Animation, @AnimationByIndex, @Offset, @Frozen, @Thawed, @Model, @Raised, @Still, @RaisedHeight, @Still, @RaisedZ, @Still, @Ranges, @Saved, @Wait, @Wait, @Loaded};
void Next() {
    step++;
    text = "";
    if (step <= int(all.length())) all[step - 1]();
    else {
        Write();
        Jass::DestroyTimer(Jass::GetExpiredTimer());
        // (The replay's written at the game's end.)
        Jass::TimerStart(Jass::CreateTimer(), 0.5f, false, function() { Jass::EndGame(false); });
    }
}
void main() { Jass::TimerStart(Jass::CreateTimer(), 0.05f, true, @Next); }
