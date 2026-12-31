// UjAPI's natives of frames (src/game/frame_more.rs): the lines of
// Logs\\wc3run-panels.txt, ours and UjAPI's (ujapi/lines.txt: kept, for its
// game falls as the dialog's drawn) compared.
array<string> lines;
string text = "";
void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-panels.txt");
}
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
string N(float r) { return Jass::R2SW(r, 1, 3); }
void R(const string &in w, float r) { text += w + " " + N(r) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void S(const string &in w, const string &in s) { text += w + " [" + s + "]; "; }
// Where UjAPI falls is the last line.
bool careful = false;
void Doing(const string &in what) { if (!careful) return; lines.insertLast("doing " + what); Write(); lines.removeLast(); }

framehandle ui;
array<string> kinds = {"BACKDROP", "BUTTON", "TEXT", "LISTBOX", "SLIDER", "SCROLLBAR", "MENU", "POPUPMENU", "EDITBOX", "TEXTAREA", "CHECKBOX", "HIGHLIGHT", "SPRITE", "SIMPLEFRAME", "SIMPLEBUTTON", "SIMPLESTATUSBAR", "SHRINKINGBUTTON", "FRAME", "DIALOG", "RADIOGROUP", "TIMERTEXT", "STATUSBAR", "GLUETEXTBUTTON"};
array<framehandle> made;

string Name(framehandle f) { return f == nil ? "nil" : Jass::GetFrameTypeName(f) + " " + Jass::GetFrameName(f); }
void Of(uint i) {
    framehandle f = made[i]; string k = kinds[i];
    Doing(k); S("type", Jass::GetFrameTypeName(f)); S("name", Jass::GetFrameName(f)); I("context", Jass::GetFrameContext(f)); B("region", Jass::IsFrameRegion(f)); B("simple", Jass::IsFrameSimple(f)); B("complex", Jass::IsFrameComplex(f)); I("priority", Jass::GetFramePriority(f)); End(k);
    if (f == nil) return;
    Doing(k + " children"); I("children", Jass::GetFrameChildrenCount(f)); for (int n = 0; n < 4; n++) S("" + n, Name(Jass::GetFrameChild(f, n))); S("parent", Name(Jass::GetFrameParent(f))); End("  children");
    Doing(k + " lists"); for (int l = 0; l < 3; l++) I("list " + l, Jass::GetFrameChildrenCountEx(f, l)); End("  lists");
    Doing(k + " state"); B("shown", Jass::IsFrameVisible(f)); B("enabled", Jass::IsFrameEnabled(f)); B("focused", Jass::IsFrameFocused(f)); I("state", Jass::GetHandleId(Jass::GetFrameState(f))); B("check", Jass::GetFrameCheckState(f)); End("  state");
    Doing(k + " flags"); string s = ""; for (int b = 1; b <= 1024; b *= 2) s += Jass::IsFrameControlFlag(f, Jass::ConvertControlStyleFlag(b)) ? "1" : "0"; S("control", s); s = ""; for (int b = 1; b <= 32; b *= 2) s += Jass::IsFrameLayerFlag(f, Jass::ConvertLayerStyleFlag(b)) ? "1" : "0"; S("layer", s); s = ""; for (int b = 1; b <= 4; b *= 2) s += Jass::IsFrameLayoutFlag(f, Jass::ConvertLayoutStyleFlag(b)) ? "1" : "0"; S("layout", s); End("  flags");
    Doing(k + " size"); R("wide", Jass::GetFrameWidth(f)); R("high", Jass::GetFrameHeight(f)); R("screen", Jass::GetFrameScreenX(f)); R("", Jass::GetFrameScreenY(f)); R("abs", Jass::GetFrameAbsolutePointX(f, Jass::FRAMEPOINT_CENTER)); R("", Jass::GetFrameAbsolutePointY(f, Jass::FRAMEPOINT_CENTER)); R("abs tl", Jass::GetFrameAbsolutePointX(f, Jass::FRAMEPOINT_TOPLEFT)); End("  size");
    Doing(k + " colours"); I("alpha", Jass::GetFrameAlpha(f)); I("colour", Jass::GetFrameColour(f)); I("text", Jass::GetFrameTextColour(f)); I("limit", Jass::GetFrameTextSizeLimit(f)); S("words", Jass::GetFrameText(f)); End("  colours");
    Doing(k + " values"); R("value", Jass::GetFrameValue(f)); R("least", Jass::GetFrameMinMaxValues(f, 0)); R("most", Jass::GetFrameMinMaxValues(f, 1)); R("step", Jass::GetFrameStepSize(f)); End("  values");
    Doing(k + " textures"); for (int n = 0; n < 4; n++) S("" + n, Jass::GetFrameTexture(f, n)); S("model", Jass::GetFrameModel(f)); End("  textures");
    Doing(k + " backdrops"); for (int n = 0; n < 7; n++) S("" + n, Name(Jass::GetFrameBackdrop(f, n))); S("highlight", Name(Jass::GetFrameHighlight(f, 0))); S("", Name(Jass::GetFrameHighlight(f, 1))); End("  backdrops");
    Doing(k + " items"); R("border", Jass::GetFrameItemsBorder(f)); R("height", Jass::GetFrameItemsHeight(f)); I("items", Jass::GetFrameListItemCount(f)); S("slider", Name(Jass::GetFrameSlider(f))); S("menu", Name(Jass::GetFrameMenu(f))); End("  items");
    Doing(k + " aligned"); for (int n = 0; n < 5; n++) R("" + n, Jass::GetFrameTextAlignmentValue(f, n)); End("  aligned");
}
framehandle Made(const string &in kind, float x) {
    Doing("make " + kind);
    framehandle f = Jass::CreateFrameByType(kind, "The" + kind, ui, "", 7);
    if (f != nil) { Jass::ClearFrameAllPoints(f); Jass::SetFrameSize(f, 0.05f, 0.03f); Jass::SetFrameAbsolutePoint(f, Jass::FRAMEPOINT_CENTER, x, 0.4f); }
    return f;
}
void Make() { ui = Jass::GetOriginFrame(Jass::ORIGIN_FRAME_GAME_UI, 0); for (uint i = 0; i < kinds.length(); i++) made.insertLast(Made(kinds[i], 0.05f + 0.02f * i)); End("made"); }
void Look() { for (uint i = 0; i < kinds.length(); i++) Of(i); }
framehandle Of(const string &in kind) { return made[uint(kinds.find(kind))]; }
void Border(const string &in what, framehandle f, int id) {
    Doing(what); B("border", Jass::IsFrameBorderEnabled(f, id)); I("flags", Jass::GetFrameBorderFlags(f, id)); R("size", Jass::GetFrameBorderSize(f, id)); R("background", Jass::GetFrameBackgroundSize(f, id));
    for (int n = 0; n < 5; n++) R("" + n, Jass::GetFrameBackgroundInsetById(f, id, n));
    I("blend", Jass::GetHandleId(Jass::GetFrameBlendMode(f, id))); S("texture", Jass::GetFrameTexture(f, id)); End(what);
}
void Backdrops() {
    framehandle f = Of("BACKDROP");
    Border("as made", f, 0);
    Doing("backdrop texture"); Jass::SetFrameBackdropTexture(f, 0, "UI\\Widgets\\ToolTips\\Human\\human-tooltip-background.blp", true, true, "UI\\Widgets\\ToolTips\\Human\\human-tooltip-border.blp", Jass::BORDER_FLAG_ALL, false); Border("backdrop texture", f, 0);
    Doing("sizes"); Jass::SetFrameBorderSize(f, 0, 0.0125f); Jass::SetFrameBackgroundSize(f, 0, 0.128f); Border("sizes", f, 0);
    Doing("insets"); Jass::SetFrameBackgroundInsets(f, 0, 0.001f, 0.002f, 0.003f, 0.004f); Border("insets", f, 0);
    Doing("one inset"); Jass::SetFrameBackgroundInsetById(f, 0, 2, 0.007f); Border("one inset", f, 0);
    Doing("flags"); Jass::SetFrameBorderFlags(f, 0, 0x33); Border("flags", f, 0);
    Doing("disabled"); Jass::SetFrameBorderEnabled(f, 0, false); Border("disabled", f, 0);
    Doing("enabled"); Jass::SetFrameBorderEnabled(f, 0, true); Border("enabled", f, 0);
    Doing("blend"); Jass::SetFrameBlendMode(f, 0, Jass::ConvertBlendMode(3)); Border("blend", f, 0);
    Doing("texture"); Jass::SetFrameTexture(f, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", 0, false); Border("texture", f, 0);
    Doing("texture ex"); Jass::SetFrameTextureEx(f, 0, "ReplaceableTextures\\CommandButtons\\BTNPeasant.blp", true, "", 0); Border("texture ex", f, 0);
    Doing("missing"); Jass::SetFrameTexture(f, "none\\such.blp", 0, false); Border("missing", f, 0);
    f = Of("BUTTON");
    Border("a button", f, 0);
    Doing("a button's 0"); Jass::SetFrameBackdropTexture(f, 0, "UI\\Widgets\\ToolTips\\Human\\human-tooltip-background.blp", true, true, "UI\\Widgets\\ToolTips\\Human\\human-tooltip-border.blp", Jass::BORDER_FLAG_ALL, true);
    for (int n = 0; n < 6; n++) S("" + n, Name(Jass::GetFrameBackdrop(f, n))); I("children", Jass::GetFrameChildrenCount(f)); End("a button's 0"); Border("a button's 0", f, 0);
    for (int n = 1; n < 6; n++) { Doing("a button's " + n); Jass::SetFrameTexture(f, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", n, true); }
    for (int n = 0; n < 6; n++) { S("" + n, Name(Jass::GetFrameBackdrop(f, n))); S("", Jass::GetFrameTexture(f, n)); } I("children", Jass::GetFrameChildrenCount(f)); End("a button's all");
    Doing("highlight"); Jass::SetFrameHighlightTexture(f, 0, "UI\\Widgets\\Glues\\GlueScreen-Button-KeyboardHighlight.blp", Jass::ConvertBlendMode(3)); Jass::SetFrameHighlightTexture(f, 1, "UI\\Widgets\\Glues\\GlueScreen-Button-KeyboardHighlight.blp", Jass::ConvertBlendMode(4));
    for (int n = 0; n < 3; n++) { S("" + n, Name(Jass::GetFrameHighlight(f, n))); S("", Jass::GetFrameHighlightTexture(f, n)); } End("highlight");
    f = Of("SIMPLEBUTTON"); Doing("simple button"); for (int n = 0; n < 5; n++) { Jass::SetFrameTexture(f, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp", n, true); S("" + n, Jass::GetFrameTexture(f, n)); } I("children", Jass::GetFrameChildrenCount(f)); End("simple button"); Border("simple button", f, 0);
    f = Of("SIMPLEFRAME"); Doing("simple frame"); Jass::SetFrameBackdropTexture(f, 0, "UI\\Widgets\\ToolTips\\Human\\human-tooltip-background.blp", true, true, "UI\\Widgets\\ToolTips\\Human\\human-tooltip-border.blp", Jass::BORDER_FLAG_ALL, false); Border("simple frame", f, 0); I("children", Jass::GetFrameChildrenCount(f)); End("simple frame");
    Jass::SetFrameBorderSize(f, 0, 0.01f); Jass::SetFrameBackgroundSize(f, 0, 0.02f); Jass::SetFrameBackgroundInsets(f, 0, 0.001f, 0.002f, 0.003f, 0.004f); Border("simple frame sized", f, 0);
}
void Flags() {
    framehandle f = Of("BUTTON");
    for (int b = 1; b <= 1024; b *= 2) { Doing("control flag " + b); Jass::SetFrameControlFlag(f, Jass::ConvertControlStyleFlag(b), true); B("" + b, Jass::IsFrameControlFlag(f, Jass::ConvertControlStyleFlag(b))); Jass::SetFrameControlFlag(f, Jass::ConvertControlStyleFlag(b), false); B("", Jass::IsFrameControlFlag(f, Jass::ConvertControlStyleFlag(b))); } End("control flags");
    for (int b = 1; b <= 32; b *= 2) { Doing("layer flag " + b); Jass::SetFrameLayerFlag(f, Jass::ConvertLayerStyleFlag(b), true); B("" + b, Jass::IsFrameLayerFlag(f, Jass::ConvertLayerStyleFlag(b))); Jass::SetFrameLayerFlag(f, Jass::ConvertLayerStyleFlag(b), false); B("", Jass::IsFrameLayerFlag(f, Jass::ConvertLayerStyleFlag(b))); } End("layer flags");
    for (int b = 1; b <= 4; b *= 2) { Doing("layout flag " + b); Jass::SetFrameLayoutFlag(f, Jass::ConvertLayoutStyleFlag(b), true); B("" + b, Jass::IsFrameLayoutFlag(f, Jass::ConvertLayoutStyleFlag(b))); Jass::SetFrameLayoutFlag(f, Jass::ConvertLayoutStyleFlag(b), false); B("", Jass::IsFrameLayoutFlag(f, Jass::ConvertLayoutStyleFlag(b))); } End("layout flags");
    array<string> of = {"BUTTON", "SIMPLEBUTTON", "CHECKBOX", "TEXT"};
    for (uint k = 0; k < of.length(); k++) { f = Of(of[k]); for (int n = 0; n < 5; n++) { Doing(of[k] + " state " + n); Jass::SetFrameState(f, Jass::ConvertFrameState(n)); I("" + n, Jass::GetHandleId(Jass::GetFrameState(f))); B("", Jass::IsFrameEnabled(f)); } End(of[k] + " states"); }
    f = Of("CHECKBOX"); Doing("check"); Jass::SetFrameCheckState(f, true); B("checked", Jass::GetFrameCheckState(f)); Jass::SetFrameCheckState(f, false); B("unchecked", Jass::GetFrameCheckState(f)); End("check");
    Doing("enabled"); f = Of("BUTTON"); Jass::SetFrameEnabled(f, false); B("off", Jass::IsFrameEnabled(f)); I("state", Jass::GetHandleId(Jass::GetFrameState(f))); Jass::SetFrameEnabled(f, true); B("on", Jass::IsFrameEnabled(f)); End("enabled");
    Doing("focus"); f = Of("EDITBOX"); B("set", Jass::SetFrameFocus(f, true)); B("focused", Jass::IsFrameFocused(f)); B("let go", Jass::SetFrameFocus(f, false)); B("focused", Jass::IsFrameFocused(f)); f = Of("BACKDROP"); B("a backdrop", Jass::SetFrameFocus(f, true)); B("", Jass::IsFrameFocused(f)); End("focus");
}
void Point(const string &in what, framehandle f, framepointtype p) { Doing(what); S("by", Name(Jass::GetFrameRelativePointParent(f, p))); I("point", Jass::GetHandleId(Jass::GetFrameRelativePointType(f, p))); R("x", Jass::GetFrameRelativePointX(f, p)); R("y", Jass::GetFrameRelativePointY(f, p)); R("abs", Jass::GetFrameAbsolutePointX(f, p)); R("", Jass::GetFrameAbsolutePointY(f, p)); R("screen", Jass::GetFrameScreenX(f)); R("", Jass::GetFrameScreenY(f)); End(what); }
void Points() {
    framehandle f = Of("BUTTON"), by = Of("BACKDROP");
    Point("the centre", f, Jass::FRAMEPOINT_CENTER); Point("none there", f, Jass::FRAMEPOINT_TOP);
    Jass::ClearFrameAllPoints(f); Point("cleared", f, Jass::FRAMEPOINT_CENTER);
    Jass::SetFrameRelativePoint(f, Jass::FRAMEPOINT_TOPLEFT, by, Jass::FRAMEPOINT_BOTTOMRIGHT, 0.01f, -0.02f); Point("by another", f, Jass::FRAMEPOINT_TOPLEFT);
    B("all", Jass::SetFrameAllPoints(f, by)); End("all"); Point("all, top left", f, Jass::FRAMEPOINT_TOPLEFT); Point("all, bottom right", f, Jass::FRAMEPOINT_BOTTOMRIGHT); Point("all, centre", f, Jass::FRAMEPOINT_CENTER);
    B("all by none", Jass::SetFrameAllPoints(f, nil)); End("all by none");
    f = Of("SIMPLEFRAME"); Point("simple", f, Jass::FRAMEPOINT_CENTER); Jass::SetFrameWidth(f, 0.07f); Jass::SetFrameHeight(f, 0.08f); R("w", Jass::GetFrameWidth(f)); R("h", Jass::GetFrameHeight(f)); End("width, height");
}
void Lists() {
    array<string> of = {"LISTBOX", "MENU", "POPUPMENU", "RADIOGROUP"};
    for (uint k = 0; k < of.length(); k++) {
        framehandle f = Of(of[k]); string s = of[k];
        Doing(s + " add"); framehandle a = Jass::AddFrameListItem(f, "first", nil), b = Jass::AddFrameListItem(f, "second", nil), c = Jass::AddFrameListItem(f, "third", nil);
        S("a", Name(a)); S("b", Name(b)); I("items", Jass::GetFrameListItemCount(f)); I("children", Jass::GetFrameChildrenCount(f)); S("0", Name(Jass::GetFrameListItemById(f, 0))); S("text", Jass::GetFrameText(Jass::GetFrameListItemById(f, 0))); S("text", Jass::GetFrameText(Jass::GetFrameListItemById(f, 1))); S("3", Name(Jass::GetFrameListItemById(f, 3))); B("found", Jass::GetFrameListItemById(f, 1) == b); End(s + " added");
        if (a == nil) continue;
        Doing(s + " sizes"); Jass::SetFrameItemsHeight(f, 0.025f); Jass::SetFrameItemsBorder(f, 0.006f); R("height", Jass::GetFrameItemsHeight(f)); R("border", Jass::GetFrameItemsBorder(f)); R("item wide", Jass::GetFrameWidth(a)); R("high", Jass::GetFrameHeight(a)); S("owner", Name(Jass::GetFrameItemOwner(a))); R("list high", Jass::GetFrameHeight(f)); End(s + " sizes");
        Doing(s + " by frame"); S("", Name(Jass::GetFrameListItemByFrame(f, b))); End(s + " by frame");
        Doing(s + " remove by id"); Jass::RemoveFrameListItemById(f, 0); I("items", Jass::GetFrameListItemCount(f)); S("0", Jass::GetFrameText(Jass::GetFrameListItemById(f, 0))); End(s + " removed by id");
        Doing(s + " remove"); Jass::RemoveFrameListItem(f, b); I("items", Jass::GetFrameListItemCount(f)); S("0", Jass::GetFrameText(Jass::GetFrameListItemById(f, 0))); End(s + " removed");
        Doing(s + " a frame"); framehandle own = Jass::CreateFrameByType("BUTTON", "Own" + s, f, "", 0); framehandle d = Jass::AddFrameListItem(f, "own", own); S("", Name(d)); I("items", Jass::GetFrameListItemCount(f)); S("text", Jass::GetFrameText(d)); S("by frame", Name(Jass::GetFrameListItemByFrame(f, own))); S("child", Name(Jass::GetFrameChild(d, 0))); S("own's parent", Name(Jass::GetFrameParent(own))); End(s + " a frame");
        Doing(s + " slider"); S("slider", Name(Jass::GetFrameSlider(f))); S("added", Name(Jass::AddFrameSlider(f))); S("slider", Name(Jass::GetFrameSlider(f))); I("children", Jass::GetFrameChildrenCount(f)); End(s + " slider");
    }
}
void Values() {
    framehandle f = Of("SLIDER"); Doing("slider"); Jass::SetFrameMinMaxValues(f, 0.f, 10.f); Jass::SetFrameStepSize(f, 2.f); Jass::SetFrameValue(f, 5.f); R("5", Jass::GetFrameValue(f)); Jass::SetFrameValueEx(f, 20.f, false); R("20", Jass::GetFrameValue(f)); R("least", Jass::GetFrameMinMaxValues(f, 0)); R("most", Jass::GetFrameMinMaxValues(f, 1)); R("2", Jass::GetFrameMinMaxValues(f, 2)); R("step", Jass::GetFrameStepSize(f)); End("slider");
    f = Of("SIMPLESTATUSBAR"); Doing("bar"); Jass::SetFrameMinMaxValues(f, 0.f, 10.f); Jass::SetFrameValue(f, 5.f); R("5", Jass::GetFrameValue(f)); Jass::SetFrameValueEx(f, 20.f, false); R("20", Jass::GetFrameValue(f)); R("most", Jass::GetFrameMinMaxValues(f, 1)); End("bar");
    f = Of("TEXT"); Doing("text"); Jass::SetFrameText(f, "abc"); Jass::AddFrameText(f, "def"); S("", Jass::GetFrameText(f)); Jass::SetFrameTextColour(f, 0xFF102030); I("colour", Jass::GetFrameTextColour(f)); for (int n = 0; n < 5; n++) I("" + n, Jass::GetFrameTextColourEx(f, n)); Jass::SetFrameTextColourEx(f, 1, 0xFF405060); Jass::SetFrameTextColourEx(f, 3, 0xFF708090); for (int n = 0; n < 5; n++) I("" + n, Jass::GetFrameTextColourEx(f, n)); End("text");
    for (int n = 0; n < 5; n++) { Doing("aligned " + n); Jass::SetFrameTextAlignmentValue(f, n, 0.01f * (n + 1)); } for (int n = 0; n < 5; n++) R("" + n, Jass::GetFrameTextAlignmentValue(f, n)); Jass::SetFrameTextAlignment(f, Jass::TEXT_JUSTIFY_TOP, Jass::TEXT_JUSTIFY_RIGHT); Jass::SetFrameTextVerticalAlignment(f, Jass::TEXT_JUSTIFY_BOTTOM); Jass::SetFrameTextHorizontalAlignment(f, Jass::TEXT_JUSTIFY_LEFT); for (int n = 0; n < 5; n++) R("" + n, Jass::GetFrameTextAlignmentValue(f, n)); End("aligned");
    f = Of("EDITBOX"); Doing("edit"); Jass::SetFrameTextSizeLimit(f, 4); I("limit", Jass::GetFrameTextSizeLimit(f)); Jass::SetFrameText(f, "abcdefg"); S("", Jass::GetFrameText(f)); Jass::SetFrameTextSizeLimit(f, 0); I("limit", Jass::GetFrameTextSizeLimit(f)); for (int n = 0; n < 4; n++) R("" + n, Jass::GetFrameTextAlignmentValue(f, n)); End("edit");
    f = Of("GLUETEXTBUTTON"); Doing("text button"); Jass::SetFrameText(f, "push"); S("", Jass::GetFrameText(f)); I("colour", Jass::GetFrameTextColour(f)); End("text button");
    f = Of("TEXTAREA"); Doing("area"); Jass::SetFrameText(f, "one"); Jass::AddFrameText(f, "two"); S("", Jass::GetFrameText(f)); End("area");
    f = Of("BACKDROP"); Doing("colours"); Jass::SetFrameColour(f, 0x80102030); I("", Jass::GetFrameColour(f)); I("alpha", Jass::GetFrameAlpha(f)); Jass::SetFrameVertexColour(f, 100, 50, 60, 70); I("", Jass::GetFrameColour(f)); Jass::SetFrameAlpha(f, 77); I("alpha", Jass::GetFrameAlpha(f)); I("", Jass::GetFrameColour(f)); for (int n = 0; n < 3; n++) { I("ex " + n, Jass::GetFrameColourEx(f, n)); I("", Jass::GetFrameAlphaEx(f, n)); } Jass::SetFrameColourEx(f, 1, 0x40112233); Jass::SetFrameAlphaEx(f, 0, 33); for (int n = 0; n < 3; n++) { I("ex " + n, Jass::GetFrameColourEx(f, n)); I("", Jass::GetFrameAlphaEx(f, n)); } End("colours");
    f = Of("SIMPLEBUTTON"); Doing("simple colours"); Jass::SetFrameColour(f, 0x80102030); I("", Jass::GetFrameColour(f)); I("alpha", Jass::GetFrameAlpha(f)); for (int n = 0; n < 4; n++) { I("ex " + n, Jass::GetFrameColourEx(f, n)); I("", Jass::GetFrameAlphaEx(f, n)); } Jass::SetFrameAlpha(f, 77); I("alpha", Jass::GetFrameAlpha(f)); End("simple colours");
    f = Of("SPRITE"); Doing("model"); Jass::SetFrameModel(f, "Units\\Human\\Footman\\Footman.mdl", 0); S("", Jass::GetFrameModel(f)); End("model");
    f = Of("BUTTON"); Doing("priority"); Jass::SetFramePriority(f, 5); I("", Jass::GetFramePriority(f)); f = Of("SIMPLEFRAME"); Jass::SetFramePriority(f, 3); I("simple", Jass::GetFramePriority(f)); End("priority");
}
void Names() {
    framehandle f = Of("BUTTON"); Doing("names"); B("by name", Jass::GetFrameByName("TheBUTTON", 7) == f); B("C", Jass::GetCFrameByName("TheBUTTON", 7) == f); S("another context", Name(Jass::GetFrameByName("TheBUTTON", 0))); S("simple", Name(Jass::GetCSimpleFrameByName("TheBUTTON", 7))); Jass::SetFrameName(f, "Another"); S("", Jass::GetFrameName(f)); I("", Jass::GetFrameContext(f)); B("found", Jass::GetFrameByName("Another", 7) == f); S("the old", Name(Jass::GetFrameByName("TheBUTTON", 7))); Jass::SetFrameContext(f, 3); I("", Jass::GetFrameContext(f)); B("found", Jass::GetFrameByName("Another", 3) == f); Jass::SetFrameContextName(f, "Third", 4); S("", Jass::GetFrameName(f)); I("", Jass::GetFrameContext(f)); B("found", Jass::GetFrameByName("Third", 4) == f); End("names");
    f = Of("SIMPLEFRAME"); Doing("simple names"); B("C", Jass::GetCSimpleFrameByName("TheSIMPLEFRAME", 7) == f); Jass::SetFrameContextName(f, "Simply", 4); S("", Jass::GetFrameName(f)); I("", Jass::GetFrameContext(f)); End("simple names");
    Doing("regions"); f = Jass::GetCSimpleFontStringByName("ResourceBarGoldText", 0); S("gold", Name(f)); B("region", Jass::IsFrameRegion(f)); B("simple", Jass::IsFrameSimple(f)); S("parent", Name(Jass::GetFrameParent(f))); I("priority", Jass::GetFramePriority(f)); S("text", Jass::GetFrameText(f)); I("colour", Jass::GetFrameTextColour(f)); for (int n = 0; n < 5; n++) R("" + n, Jass::GetFrameTextAlignmentValue(f, n)); End("regions");
    Doing("a texture"); f = Jass::GetCSimpleTextureByName("SimpleInfoPanelIconBackdrop", 0); S("", Name(f)); B("region", Jass::IsFrameRegion(f)); S("texture", Jass::GetFrameTexture(f, 0)); I("colour", Jass::GetFrameColour(f)); I("alpha", Jass::GetFrameAlpha(f)); I("blend", Jass::GetHandleId(Jass::GetFrameBlendMode(f, 0))); End("a texture");
    Doing("parents"); Jass::SetFrameParent(Of("TEXT"), Of("BUTTON")); S("", Name(Jass::GetFrameParent(Of("TEXT")))); I("children", Jass::GetFrameChildrenCount(Of("BUTTON"))); End("parents");
    Doing("cursor"); framehandle c = Jass::GetFrameUnderCursor(); End("cursor");
    Doing("null"); B("region", Jass::IsFrameRegion(nil)); S("type", Jass::GetFrameTypeName(nil)); S("name", Jass::GetFrameName(nil)); R("w", Jass::GetFrameWidth(nil)); B("all", Jass::SetFrameAllPoints(nil, nil)); B("shown", Jass::IsFrameVisible(nil)); B("enabled", Jass::IsFrameEnabled(nil)); I("alpha", Jass::GetFrameAlpha(nil)); End("null");
}
void Grids() {
    framehandle f = Jass::GetOriginFrame(Jass::ORIGIN_FRAME_COMMAND_BUTTON, 0); framehandle g = Jass::GetFrameParent(f); Doing("grid"); S("of", Name(g)); I("rows", Jass::GetFrameGridRows(g)); I("columns", Jass::GetFrameGridColumns(g)); S("0 0", Name(Jass::GetFrameGridFrame(g, 0, 0))); B("first", Jass::GetFrameGridFrame(g, 0, 0) == f); B("by id", Jass::GetFrameGridFrameById(g, 0) == f); framehandle o = Jass::GetFrameGridFrame(g, 1, 2); I("row", Jass::GetFrameGridFrameRow(g, o)); I("column", Jass::GetFrameGridFrameColumn(g, o)); for (int b = 1; b <= 8; b *= 2) B("flag " + b, Jass::IsFrameGridFlag(g, Jass::ConvertGridStyleFlag(b))); End("grid");
}
// The save this map makes of itself, loaded: all of it as it was.
void Wait() {}
void Saved() { Jass::SaveGame("panels.w3z"); }
void After() {
    lines.insertLast("== after");
    Look();
    for (int n = 0; n < 3; n++) Border("backdrop " + n, Of("BUTTON"), n);
    Border("backdrop", Of("BACKDROP"), 0); Border("simple frame", Of("SIMPLEFRAME"), 0);
    framehandle f = Of("TEXT"); for (int n = 0; n < 5; n++) I("" + n, Jass::GetFrameTextColourEx(f, n)); End("text's colours");
    f = Of("BUTTON"); B("found", Jass::GetFrameByName("Third", 4) == f); B("simple", Jass::GetFrameByName("Simply", 4) == Of("SIMPLEFRAME")); for (int n = 0; n < 2; n++) S("" + n, Jass::GetFrameHighlightTexture(f, n)); End("names, highlights");
    array<string> of = {"LISTBOX", "MENU", "POPUPMENU", "RADIOGROUP"};
    for (uint k = 0; k < of.length(); k++) { f = Of(of[k]); framehandle own = Jass::GetFrameByName("Own" + of[k], 0); for (int n = 0; n < 3; n++) { framehandle i = Jass::GetFrameListItemById(f, n); S("" + n, Name(i)); S("", Jass::GetFrameText(i)); S("owner", Name(Jass::GetFrameItemOwner(i))); } S("by its own", Jass::GetFrameText(Jass::GetFrameListItemByFrame(f, own))); End(of[k] + "'s items"); }
}
void Last() { End("the end"); }

int step = 0;
array<CallbackFunc@> all = {@Make, @Look, @Points, @Names, @Flags, @Values, @Lists, @Grids, @Backdrops, @Saved, @Wait, @After, @Last};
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
