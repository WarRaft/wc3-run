// UjAPI's natives of numbers, bits and rawcodes (src/game/maths.rs): each
// asked with the numbers around its edges, a line of
// Logs\wc3run-maths.txt each: ours and UjAPI's compared.
array<string> lines;
string text = "";
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
// A real's own bits: what R2S rounds away is seen.
void R(float r) { text += formatInt(int(fpToIEEE(r)), "h") + " "; }
void I(int i) { text += "" + i + " "; }
void S(const string &in s) { text += "[" + s + "] "; }

array<int> ints = {0, 1, -1, 2, 7, -7, 32, 255, 1000, -1000, 0x12345678, 0x7FFFFFFF, int(0x80000000)};
array<float> reals = {0.0f, 1.0f, -1.0f, 0.5f, -0.5f, 1.5f, 2.5f, -2.5f, 0.49999997f, 45.0f, 90.0f, 180.0f, 270.0f, -30.0f, 3.7f, -3.7f, 1000.25f, 16777216.0f, 3000000000.0f, 0.001f};

void TBitwiseAND() {
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < ints.length(); k++) I(Jass::BitwiseAND(ints[i], ints[k])); End("BitwiseAND " + ints[i]); }
}

void TBitwiseOR() {
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < ints.length(); k++) I(Jass::BitwiseOR(ints[i], ints[k])); End("BitwiseOR " + ints[i]); }
}

void TBitwiseXOR() {
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < ints.length(); k++) I(Jass::BitwiseXOR(ints[i], ints[k])); End("BitwiseXOR " + ints[i]); }
}

void TMathIntegerMax() {
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < ints.length(); k++) I(Jass::MathIntegerMax(ints[i], ints[k])); End("MathIntegerMax " + ints[i]); }
}

void TMathIntegerMin() {
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < ints.length(); k++) I(Jass::MathIntegerMin(ints[i], ints[k])); End("MathIntegerMin " + ints[i]); }
}

void TMathIntegerModulo() {
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < ints.length(); k++) if (ints[k] != 0 && ints[k] != -1) I(Jass::MathIntegerModulo(ints[i], ints[k])); End("MathIntegerModulo " + ints[i]); }
}

void TBitwiseShiftLeft() {
    array<int> by = {0, 1, 2, 3, 4, 5, 8, 31, 32, 33, -1};
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < by.length(); k++) I(Jass::BitwiseShiftLeft(ints[i], by[k])); End("BitwiseShiftLeft " + ints[i]); }
}

void TBitwiseShiftLeftLogical() {
    array<int> by = {0, 1, 2, 3, 4, 5, 8, 31, 32, 33, -1};
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < by.length(); k++) I(Jass::BitwiseShiftLeftLogical(ints[i], by[k])); End("BitwiseShiftLeftLogical " + ints[i]); }
}

void TBitwiseShiftRight() {
    array<int> by = {0, 1, 2, 3, 4, 5, 8, 31, 32, 33, -1};
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < by.length(); k++) I(Jass::BitwiseShiftRight(ints[i], by[k])); End("BitwiseShiftRight " + ints[i]); }
}

void TBitwiseShiftRightLogical() {
    array<int> by = {0, 1, 2, 3, 4, 5, 8, 31, 32, 33, -1};
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < by.length(); k++) I(Jass::BitwiseShiftRightLogical(ints[i], by[k])); End("BitwiseShiftRightLogical " + ints[i]); }
}

void TBitwiseGetBit() {
    array<int> by = {0, 1, 2, 3, 4, 5, 8, 31, 32, 33, -1};
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < by.length(); k++) I(Jass::BitwiseGetBit(ints[i], by[k])); End("BitwiseGetBit " + ints[i]); }
}

void TBitwiseGetByte() {
    array<int> by = {0, 1, 2, 3, 4, 5, 8, 31, 32, 33, -1};
    for (uint i = 0; i < ints.length(); i++) { for (uint k = 0; k < by.length(); k++) I(Jass::BitwiseGetByte(ints[i], by[k])); End("BitwiseGetByte " + ints[i]); }
}

void TBitwiseSetBit() {
    array<int> by = {0, 1, 3, 4, 5, 31, 32, -1};
    array<int> to = {0, 1, 2, 255, 256, -1};
    for (uint k = 0; k < by.length(); k++) { for (uint v = 0; v < to.length(); v++) { I(Jass::BitwiseSetBit(0, by[k], to[v])); I(Jass::BitwiseSetBit(0x12345678, by[k], to[v])); } End("BitwiseSetBit " + by[k]); }
}

void TBitwiseSetByte() {
    array<int> by = {0, 1, 3, 4, 5, 31, 32, -1};
    array<int> to = {0, 1, 2, 255, 256, -1};
    for (uint k = 0; k < by.length(); k++) { for (uint v = 0; v < to.length(); v++) { I(Jass::BitwiseSetByte(0, by[k], to[v])); I(Jass::BitwiseSetByte(0x12345678, by[k], to[v])); } End("BitwiseSetByte " + by[k]); }
}

void TOne() {
    for (uint i = 0; i < ints.length(); i++) {
        int n = ints[i];
        I(Jass::BitwiseNOT(n)); I(Jass::MathIntegerAbs(n)); I(Jass::MathIntegerSign(n)); R(Jass::MathIntegerLn(n)); R(Jass::MathIntegerLog(n, 2)); R(Jass::MathIntegerLog(n, 10)); R(Jass::MathIntegerLog(n, 1)); R(Jass::MathIntegerLog(n, 0));
        S(Jass::IntToHex(n));
        End("int " + n);
    }
    array<int> small = {-1, 0, 1, 4, 9, 14, 40, 90, 400, 1994, 2026, 3999, 4000, 5000, 9, 10, 13, 32, 65, 97, 127, 128, 200, 255, 256, 321};
    for (uint i = 0; i < small.length(); i++) { S(Jass::IntToRoman(small[i])); if (small[i] >= 32 && small[i] < 127 || small[i] <= 0) S(Jass::IntToChar(small[i])); I(Jass::StringLength(Jass::IntToChar(small[i]))); End("small " + small[i]); }
    I(Jass::BitwiseToInteger(1, 2, 3, 4)); I(Jass::BitwiseToInteger(255, 256, -1, 0)); I(Jass::BitwiseToInteger(0x41, 0x48, 0x62, 0x7A)); End("bytes");
    I(Jass::MathIntegerClamp(5, 1, 3)); I(Jass::MathIntegerClamp(-5, 1, 3)); I(Jass::MathIntegerClamp(2, 1, 3)); I(Jass::MathIntegerClamp(2, 3, 1)); I(Jass::MathIntegerClamp(5, 3, 1)); I(Jass::MathIntegerClamp(0, 3, 1)); End("clamp");
}

void TCodes() {
    array<string> s = {"hfoo", "AHbz", "", "a", "ab", "abc", "abcde", "abcdefgh", "0000", "    "};
    for (uint i = 0; i < s.length(); i++) { I(Jass::String2Id(s[i])); End("String2Id " + s[i]); }
    array<int> n = {'hfoo', 'AHbz', 0, 97, 0x6162, 0x616263, 1};
    for (uint i = 0; i < n.length() - 1; i++) { S(Jass::Id2String(n[i])); End("Id2String " + n[i]); }
    array<string> h = {"0", "1F", "0x1F", "ff", "$FF", "0XfF", "FFFFFFFF", "80000000", "123456789", "", "zz", "1g", " 12", "-1", "0x"};
    for (uint i = 0; i < h.length(); i++) { I(Jass::HexToInt(h[i])); End("HexToInt " + h[i]); }
}

void TMathRealMax() {
    for (uint i = 0; i < reals.length(); i++) { for (uint k = 0; k < reals.length(); k++) R(Jass::MathRealMax(reals[i], reals[k])); End("MathRealMax " + reals[i]); }
}

void TMathRealMin() {
    for (uint i = 0; i < reals.length(); i++) { for (uint k = 0; k < reals.length(); k++) R(Jass::MathRealMin(reals[i], reals[k])); End("MathRealMin " + reals[i]); }
}

void TMathRealModulo() {
    for (uint i = 0; i < reals.length(); i++) { for (uint k = 0; k < reals.length(); k++) R(Jass::MathRealModulo(reals[i], reals[k])); End("MathRealModulo " + reals[i]); }
}

void TReal() {
    for (uint i = 0; i < reals.length(); i++) {
        float r = reals[i];
        R(Jass::MathSinDeg(r)); R(Jass::MathCosDeg(r)); R(Jass::MathTanDeg(r)); R(Jass::MathRealAbs(r)); R(Jass::MathRealCeil(r)); R(Jass::MathRealFloor(r)); R(Jass::MathRealRound(r)); I(Jass::MathRealSign(r));
        End("real " + r);
        R(Jass::MathRealLn(r)); R(Jass::MathRealLog(r, 2)); R(Jass::MathRealLog(r, 10)); R(Jass::MathRealLog(r, 0));
        End("log " + r);
        R(Jass::Sin(r * 0.01745329f)); R(Jass::Cos(r * 0.01745329f)); R(Jass::Tan(r * 0.01745329f));
        End("the game's " + r);
    }
    R(Jass::MathRealClamp(5, 1, 3)); R(Jass::MathRealClamp(-5, 1, 3)); R(Jass::MathRealClamp(2, 1, 3)); R(Jass::MathRealClamp(2, 3, 1)); R(Jass::MathRealClamp(5, 3, 1)); R(Jass::MathRealClamp(0, 3, 1)); End("clamp");
    R(Jass::MathRealLerp(1, 3, 0.25f)); R(Jass::MathRealLerp(1, 3, 2)); R(Jass::MathRealLerp(1, 3, -1)); R(Jass::MathRealLerp(0.1f, 0.7f, 0.3f)); End("lerp");
}

void TPoints() {
    array<float> p = {0, 0, 100, 0, -100, 50.5f, 0, -300, 1234.5f, 4321.25f, -0.001f, 0.002f};
    for (uint i = 0; i < p.length(); i += 2) {
        for (uint k = 0; k < p.length(); k += 2) {
            R(Jass::MathAngleBetweenPoints(p[i], p[i + 1], p[k], p[k + 1])); R(Jass::MathDistanceBetweenPoints(p[i], p[i + 1], p[k], p[k + 1]));
            location a = Jass::Location(p[i], p[i + 1]); location b = Jass::Location(p[k], p[k + 1]);
            R(Jass::MathAngleBetweenLocations(a, b)); R(Jass::MathDistanceBetweenLocations(a, b));
            Jass::RemoveLocation(a); Jass::RemoveLocation(b);
        }
        End("from " + p[i] + ", " + p[i + 1]);
    }
    for (uint i = 0; i < reals.length(); i++) { R(Jass::MathPointProjectionX(10, reals[i], 200)); R(Jass::MathPointProjectionY(10, reals[i], 200)); End("projected by " + reals[i]); }
    R(Jass::MathAngleBetweenLocations(nil, nil)); R(Jass::MathDistanceBetweenLocations(nil, nil)); End("no location");
}

void Write() {
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-maths.txt");
}
int step = 0;
array<CallbackFunc@> all = {@TBitwiseAND, @TBitwiseOR, @TBitwiseXOR, @TMathIntegerMax, @TMathIntegerMin, @TMathIntegerModulo, @TBitwiseShiftLeft, @TBitwiseShiftLeftLogical, @TBitwiseShiftRight, @TBitwiseShiftRightLogical, @TBitwiseGetBit, @TBitwiseGetByte, @TBitwiseSetBit, @TBitwiseSetByte, @TOne, @TCodes, @TMathRealMax, @TMathRealMin, @TMathRealModulo, @TReal, @TPoints};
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
