array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-string-characters.txt"); }
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
string P = "Привет, мир! a€😀";
void Both() { I("bytes", Jass::StringLength(P)); I("characters", Jass::StringCharLength(P)); I("byte", Jass::StringFind(P, "мир", true)); I("character", Jass::StringCharFind(P, "мир", true)); I("to a byte", Jass::StringCharToByte(P, 8)); I("to a character", Jass::StringByteToChar(P, 14)); T("by bytes", Jass::SubString(P, 14, 20)); T("by characters", Jass::StringCharSubstring(P, 8, 11)); End("both"); }
void Parts() { string s; for (int i = 0; i < Jass::StringCharLength(P); i++) s += Jass::StringCharAt(P, i) + "."; T("each", s); T("off", Jass::StringCharAt(P, -1) + Jass::StringCharAt(P, 99)); End("parts"); for (int i = 11; i < 17; i++) I("", Jass::StringCharCodeAt(P, i)); T("made", Jass::StringFromCharCode(1078) + Jass::StringFromCharCode(128512)); T("none", Jass::StringFromCharCode(0) + Jass::StringFromCharCode(-1) + Jass::StringFromCharCode(55296)); End("codes"); }
void Found() { B("in", Jass::StringCharContains(P, "ПРИВЕТ", false)); B("as is", Jass::StringCharContains(P, "ПРИВЕТ", true)); I("first", Jass::StringCharFindFirstOf(P, "вм", true)); I("not", Jass::StringCharFindFirstNotOf(P, "прив", false)); I("last", Jass::StringCharFindLastOf(P, "иИ", true)); I("last not", Jass::StringCharFindLastNotOf(P, "😀€", true)); I("times", Jass::StringCharOccurrences(P, "И", false)); I("by bytes", Jass::StringOccurrences("one Two one", "ONE", false)); I("nothing", Jass::StringCharOccurrences("мир", "", true)); End("found"); }
void Changed() { T("case", Jass::StringCharCase(P, true)); T("small", Jass::StringCharCase("МИР", false)); T("1.26's", Jass::StringCase("Мир abc", true)); T("back", Jass::StringCharReverse(P)); T("replaced", Jass::StringCharReplace(P, "ПРИ", "от", false)); T("put in", Jass::StringCharInsert("мир", "-", 1)); T("end", Jass::StringCharInsert("мир", "-", 3)); T("off", Jass::StringCharInsert("мир", "-", 4)); T("trim", Jass::StringCharTrim("  мир ")); T("left", Jass::StringCharTrimLeft("  мир ")); T("right", Jass::StringCharTrimRight("  мир ")); End("changed"); }
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("string-characters.w3z"); }); }
void Wait() {}
array<CallbackFunc@> all = {@Both, @Parts, @Found, @Changed, @Saved, @Wait, @Wait, @Wait, @Both, @Wait};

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
