array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-sprites.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0);
unit foot, pal, hall; item it; destructable tree; effect fx; sprite noSprite, uf, ui, ut, ux, made, mini, added;
void Make() {
    Jass::FogEnable(false); Jass::FogMaskEnable(false);
    foot = Jass::CreateUnit(me, 'hfoo', 0.0f, 0.0f, 90.0f); pal = Jass::CreateUnit(me, 'Hpal', 300.0f, 0.0f, 90.0f); hall = Jass::CreateUnit(me, 'htow', 900.0f, 600.0f, 270.0f);
    it = Jass::CreateItem('ratf', -300.0f, 0.0f); tree = Jass::CreateDestructable('LTlt', -600.0f, 0.0f, 0.0f, 1.0f, 0); fx = Jass::AddSpecialEffect("Abilities\\Spells\\Human\\HolyBolt\\HolyBoltSpecialArt.mdl", 0.0f, 300.0f);
}
void Flags() {
    I("foot", Jass::GetHandleId(Jass::GetUnitSpriteFlag(foot))); I("hall", Jass::GetHandleId(Jass::GetUnitSpriteFlag(hall))); I("item", Jass::GetHandleId(Jass::GetItemSpriteFlag(it))); I("tree", Jass::GetHandleId(Jass::GetDestructableSpriteFlag(tree))); I("fx", Jass::GetHandleId(Jass::GetSpecialEffectSpriteFlag(fx))); I("image", Jass::GetHandleId(Jass::GetWar3ImageSpriteFlag(foot))); I("null", Jass::GetHandleId(Jass::GetUnitSpriteFlag(noSprite == noSprite ? null_unit : foot))); End("flags");
    for (int k = 0; k < 28; k++) { spriteflag f = Jass::ConvertSpriteFlag(1 << k); bool was = Jass::IsUnitSpriteFlag(foot, f); Jass::SetUnitSpriteFlag(foot, f, !was); bool now = Jass::IsUnitSpriteFlag(foot, f); Jass::SetUnitSpriteFlag(foot, f, was); text += "" + k + (was ? "+" : "-") + (now ? "+" : "-") + " "; } I("then", Jass::GetHandleId(Jass::GetUnitSpriteFlag(foot))); End("set flags");
}
unit null_unit;
void Tex(const string &in w, unit u) { for (int k = -1; k < 5; k++) T("" + k, Jass::GetUnitTexture(u, k)); End(w + " textures"); for (int m = 0; m < 4; m++) for (int k = 0; k < 2; k++) T("" + m + "." + k, Jass::GetUnitMaterialTexture(u, m, k)); End(w + " materials"); }
void Textures() {
    Tex("foot", foot); Tex("pal", pal); Tex("null", null_unit); for (int k = 0; k < 3; k++) { T("item" + k, Jass::GetItemTexture(it, k)); T("tree" + k, Jass::GetDestructableTexture(tree, k)); T("fx" + k, Jass::GetSpecialEffectTexture(fx, k)); T("im" + k, Jass::GetWar3ImageTexture(foot, k)); } End("others textures");
}
void SetTex() { Jass::SetUnitTexture(foot, "Textures\\Knight.blp", 0); Tex("foot set 0", foot); Tex("pal after", pal); }
void SetTex9() { Jass::SetUnitTexture(foot, "Textures\\Knight.blp", 9); Tex("foot set 9", foot); }
void SetTexNone() { Jass::SetUnitTexture(foot, "nothing.blp", 1); Tex("foot set 1", foot); }
void SetMat() { Jass::SetUnitMaterialTexture(pal, "Textures\\Knight.blp", 0, 0); Tex("pal material", pal); }
void SetRepl() { Jass::SetUnitReplaceableTexture(pal, "Textures\\Knight.blp", 1); Tex("pal replaceable", pal); Jass::SetUnitReplaceableTexture(pal, "Textures\\Knight.blp", 99); }
void SetTree() { Jass::SetDestructableReplaceableTexture(tree, "Textures\\Knight.blp", 31); T("tree", Jass::GetDestructableTexture(tree, 0)); End("tree");
}
void P(const string &in w, unit u, const string &in o) { text += w + "/" + o + " " + Jass::R2SW(Jass::GetUnitModelObjectX(u, o), 1, 2) + " " + Jass::R2SW(Jass::GetUnitModelObjectY(u, o), 1, 2) + " " + Jass::R2SW(Jass::GetUnitModelObjectZ(u, o), 1, 2) + "; "; }
void Points(const string &in w, unit u) { P("", u, "origin"); P("", u, "head"); P("", u, "hand right"); P("", u, "right hand"); P("", u, "overhead"); P("", u, "Head Ref"); P("", u, "Bone_Head"); P("", u, "nothing"); P("", u, ""); End(w + " points"); }
void Objects() {
    Points("foot", foot); Points("hall", hall); Points("null", null_unit); location l = Jass::GetUnitModelObjectPositionLoc(foot, "head"); R("lx", Jass::GetLocationX(l)); R("ly", Jass::GetLocationY(l)); location n = Jass::GetUnitModelObjectPositionLoc(foot, "nothing"); B("none", n == no_loc); End("points loc");
    R("item", Jass::GetItemModelObjectZ(it, "origin")); R("tree", Jass::GetDestructableModelObjectZ(tree, "origin")); R("fx", Jass::GetSpecialEffectModelObjectZ(fx, "origin")); End("others points");
}
location no_loc;
void S(const string &in w, sprite s) {
    B("is", s != noSprite); B("uber", Jass::IsSpriteUber(s)); I("flag", Jass::GetHandleId(Jass::GetSpriteFlag(s))); R("x", Jass::GetSpriteX(s)); R("y", Jass::GetSpriteY(s)); R("z", Jass::GetSpriteZ(s)); R("h", Jass::GetSpriteHeight(s)); R("scale", Jass::GetSpriteScale(s)); R("speed", Jass::GetSpriteTimeScale(s)); I("player", Jass::GetHandleId(Jass::GetSpritePlayerColour(s))); I("colour", Jass::GetSpriteColour(s)); End(w);
    R("mx", Jass::GetSpriteMatrixScaleX(s)); R("my", Jass::GetSpriteMatrixScaleY(s)); R("mz", Jass::GetSpriteMatrixScaleZ(s)); R("yaw", Jass::GetSpriteYaw(s)); R("face", Jass::GetSpriteFacing(s)); R("pitch", Jass::GetSpritePitch(s)); R("roll", Jass::GetSpriteRoll(s)); T("model", Jass::GetSpriteModel(s)); I("anim", Jass::GetSpriteCurrentAnimationId(s)); T("anim", Jass::GetSpriteCurrentAnimationName(s)); B("frozen", Jass::IsSpriteAnimationFrozen(s)); I("kids", Jass::GetSpriteChildrenCount(s)); T("tex", Jass::GetSpriteTexture(s, 0)); End(w + " turn");
}
void Sprites() {
    uf = Jass::GetUnitSprite(foot); ui = Jass::GetItemSprite(it); ut = Jass::GetDestructableSprite(tree); ux = Jass::GetSpecialEffectSprite(fx); B("same", Jass::GetUnitSprite(foot) == uf); B("widget's", Jass::GetWidgetSprite(foot) == uf); B("none", Jass::GetUnitSprite(null_unit) == noSprite); End("sprites");
    S("foot sprite", uf); S("fx sprite", ux); S("null sprite", noSprite);
}
void Minis() { B("item", Jass::IsSpriteUber(ui)); I("item", Jass::GetHandleId(Jass::GetSpriteFlag(ui))); R("x", Jass::GetSpriteX(ui)); R("scale", Jass::GetSpriteScale(ui)); R("speed", Jass::GetSpriteTimeScale(ui)); T("model", Jass::GetSpriteModel(ui)); R("yaw", Jass::GetSpriteYaw(ui)); R("m", Jass::GetSpriteMatrixScaleX(ui)); I("kids", Jass::GetSpriteChildrenCount(ui)); I("colour", Jass::GetSpriteColour(ui)); I("player", Jass::GetHandleId(Jass::GetSpritePlayerColour(ui))); End("minis"); }
void Set() {
    Jass::SetSpriteScale(uf, 2.0f); Jass::SetSpriteTimeScale(uf, 0.5f); Jass::SetSpriteColour(uf, 0x80402010); S("foot set", uf); Jass::SetSpriteAlpha(uf, 99); Jass::SetSpritePlayerColour(uf, Jass::ConvertPlayerColor(3)); S("foot set more", uf); I("unit's", Jass::GetUnitVertexColour(foot)); R("unit's scale", Jass::GetUnitScale(foot)); I("unit's player", Jass::GetHandleId(Jass::GetUnitPlayerColour(foot))); End("the unit's");
}
void Turned() { Jass::SetSpriteYaw(ux, 45.0f); Jass::SetSpritePitch(ux, 30.0f); Jass::SetSpriteRoll(ux, 20.0f); S("fx turned one by one", ux); Jass::SetSpriteOrientation(ux, 10.0f, 20.0f, 30.0f); S("fx turned", ux); for (int k = 0; k < 7; k++) { Jass::SetSpriteOrientationEx(ux, 10.0f, 20.0f, 30.0f, k); R("yaw" + k, Jass::GetSpriteYaw(ux)); R("pitch", Jass::GetSpritePitch(ux)); R("roll", Jass::GetSpriteRoll(ux)); } End("orders of angles");
}
void Sized() { Jass::SetSpriteMatrixScale(ux, 1.5f, 2.0f, 0.5f); S("fx sized", ux); Jass::ResetSpriteMatrix(ux); S("fx reset", ux); Jass::SetSpritePositionWithZ(ux, 100.0f, 200.0f, 300.0f); S("fx put", ux); Jass::SetSpriteX(ux, -350.0f); Jass::SetSpriteHeight(ux, 70.0f); S("fx put 2", ux); R("fx's x", Jass::GetSpecialEffectX(fx)); R("z", Jass::GetSpecialEffectZ(fx)); Jass::SetSpriteX(uf, 50.0f); R("foot's x", Jass::GetUnitX(foot)); R("sprite", Jass::GetSpriteX(uf)); End("fx's x"); }
void Moved() {
    S("foot put", uf);
    // (The game's own again: it places what's its own once more on a load.)
    Jass::SetSpriteX(uf, -16.0f);
}
void Model() { Jass::SetSpriteModel(ux, "units\\human\\Peasant\\Peasant.mdl"); S("fx model", ux); T("fx's", Jass::GetSpecialEffectModel(fx)); End("fx's model"); Jass::SetSpriteAnimation(uf, "attack"); S("foot attack", uf); Jass::SetSpriteAnimationByIndex(uf, 3); Jass::SetSpriteAnimationFrozen(uf, true); S("foot 3", uf);
}
void Kids(const string &in w, sprite s) { int n = Jass::GetSpriteChildrenCount(s); I("kids", n); for (int k = -1; k <= n; k++) { sprite c = Jass::GetSpriteChildById(s, k); T("" + k + (c == noSprite ? "none" : ""), Jass::GetSpriteModel(c)); } End(w); }
void Children() {
    made = Jass::CreateSprite(true); mini = Jass::CreateSprite(false); S("made", made); S("made mini", mini); Jass::SetSpriteModel(made, "Abilities\\Weapons\\FireBallMissile\\FireBallMissile.mdl"); S("made modelled", made);
}
void Attach() { sprite r = Jass::AttachSpriteToTarget(made, uf, "hand right"); B("itself", r == made); End("attached"); Kids("foot's kids", uf); added = Jass::AddSpriteToTarget("Abilities\\Spells\\Human\\HolyBolt\\HolyBoltSpecialArt.mdl", uf, "overhead"); S("added", added); Kids("foot's kids 2", uf);
}
void Odd() { B("null", Jass::AddSpriteToTarget("x", noSprite, "head") == noSprite); B("no point", Jass::AddSpriteToTarget("Abilities\\Spells\\Human\\HolyBolt\\HolyBoltSpecialArt.mdl", uf, "nowhere") == noSprite); End("odd"); Kids("foot's kids 3", uf);
}
void Detach() { Jass::DetachSprite(made); Kids("foot's kids 4", uf); S("detached", made); Jass::RemoveSprite(made); Jass::RemoveSprite(added); Kids("foot's kids 5", uf); S("removed", made);
}
void Fx() { effect e = Jass::AddSpecialEffectTarget("Abilities\\Spells\\Human\\HolyBolt\\HolyBoltSpecialArt.mdl", foot, "origin"); Kids("with an effect", uf); Jass::RemoveUnit(foot); S("of one removed", uf);
}
void Late() { S("later", uf); }
void Frames() {
    framehandle f = Jass::CreateFrameByType("SPRITE", "Ours", Jass::GetOriginFrame(Jass::ORIGIN_FRAME_GAME_UI, 0), "", 0); framehandle none;
    Jass::SetFrameModel(f, "Abilities\\Weapons\\FireBallMissile\\FireBallMissile.mdl", 0);
    sprite of = Jass::GetFrameSprite(f); B("is", of != noSprite); B("none", Jass::GetFrameSprite(none) == noSprite); Jass::SetSpriteScale(of, 2.0f); R("scale", Jass::GetSpriteScale(of)); End("frame's sprite");
    hashtable t = Jass::InitHashtable(); Jass::SaveSpriteHandle(t, 1, 2, uf); B("table", Jass::LoadSpriteHandle(t, 1, 2) == uf); B("nothing", Jass::LoadSpriteHandle(t, 1, 3) == noSprite); End("table");
}
// What a save has to keep: a texture, one made on another's hand.
sprite kept;
void Keep() {
    kept = Jass::CreateSprite(true); Jass::SetSpriteModel(kept, "Abilities\\Weapons\\FireBallMissile\\FireBallMissile.mdl"); Jass::AttachSpriteToTarget(kept, Jass::GetUnitSprite(pal), "hand right"); Jass::SetSpriteScale(kept, 3.0f);
    Jass::SetUnitReplaceableTexture(pal, "Textures\\Knight.blp", 1); Again();
}
void Again() { Kids("pal's kids", Jass::GetUnitSprite(pal)); R("scale", Jass::GetSpriteScale(kept)); T("model", Jass::GetSpriteModel(kept)); End("kept"); Tex("pal kept", pal); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("sprites.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Make, @Wait, @Flags, @Textures, @Objects, @Sprites, @Minis, @Set, @Turned, @Sized, @Moved, @Wait, @Model, @Children, @Attach, @Odd, @Detach, @SetMat, @SetRepl, @SetTree, @SetTexNone, @Frames, @Keep, @Wait, @Saved, @Wait, @Again, @Fx, @Late};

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
