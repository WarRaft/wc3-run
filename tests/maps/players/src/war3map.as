array<string> lines; string text = "";
void Write() { Jass::PreloadGenClear(); Jass::PreloadGenStart(); for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]); Jass::PreloadGenEnd("Logs\\wc3run-players.txt"); }
void End(const string &in what) { lines.insertLast(what + ": " + text); text = ""; }
void R(const string &in w, float r) { text += w + " " + Jass::R2SW(r, 1, 3) + "; "; }
void I(const string &in w, int i) { text += w + " " + i + "; "; }
void B(const string &in w, bool b) { text += w + (b ? " yes; " : " no; "); }
void T(const string &in w, const string &in t) { text += w + " \"" + t + "\"; "; }
player me = Jass::Player(0); player foe = Jass::Player(1); player al = Jass::Player(2); player x3 = Jass::Player(3); player nop = nil; force nof = nil;
string P(player p) { return p == nop ? "nil" : "" + Jass::GetPlayerId(p); }
void Wait() {}

void Masks() { for (int i = 0; i < 16; i++) I("" + i, Jass::GetPlayerMask(Jass::Player(i))); I("nil", Jass::GetPlayerMask(nop)); T("host", P(Jass::GetHostPlayer())); R("apm", Jass::GetPlayerAPM(me)); R("nil", Jass::GetPlayerAPM(nop)); End("masks"); }
void Count(force f, const string &in w) { I("count", Jass::ForceCountPlayers(f)); I("mask", Jass::ForceGetPlayerMask(f)); End(w); }
void Forces() { force f = Jass::CreateForce(); Count(f, "empty"); Jass::ForceAddPlayer(f, me); Jass::ForceAddPlayer(f, x3); Jass::ForceAddPlayer(f, Jass::Player(15)); Count(f, "three"); Jass::ForceRemovePlayer(f, x3); Count(f, "two"); Count(nof, "nil"); }
void L(player p, const string &in w) { for (int q = -1; q < 5; q++) I("" + q, Jass::GetPlayerPathingLimit(p, q)); End("limits " + w); }
void Limits() { L(me, "at first"); L(Jass::Player(15), "of a neutral"); Jass::SetPlayerPathingLimitEx(me, 1, 77); L(me, "one"); Jass::SetPlayerPathingLimitEx(me, 4, 5); Jass::SetPlayerPathingLimitEx(me, 9, 5); L(me, "none"); Jass::SetPlayerPathingLimitEx(me, -1, 60); L(me, "by -1"); Jass::SetPlayerPathingLimit(me, -5); L(me, "negative"); L(foe, "of another"); Jass::SetPlayerPathingLimit(nop, 9); I("nil", Jass::GetPlayerPathingLimit(nop, 0)); End("limits of nil"); Jass::SetPlayerPathingLimit(me, 1500); Jass::SetPlayerPathingLimitEx(me, 2, 321); L(me, "kept"); }
void M(const string &in w) { B("me", Jass::IsPlayerMuted(me)); B("foe", Jass::IsPlayerMuted(foe)); B("foe for me", Jass::IsPlayerMutedForPlayer(foe, me)); B("me for foe", Jass::IsPlayerMutedForPlayer(me, foe)); B("foe for al", Jass::IsPlayerMutedForPlayer(foe, al)); B("15", Jass::IsPlayerMuted(Jass::Player(15))); End("muted " + w); }
void Mutes() { M("at first"); Jass::SetPlayerMutedForPlayer(foe, me, true); M("for me"); Jass::SetPlayerMuted(foe, true); M("for all"); Jass::SetPlayerMutedForPlayer(foe, me, false); M("still for all"); Jass::SetPlayerMuted(foe, false); M("no more"); Jass::SetPlayerMuted(nop, true); Jass::SetPlayerMutedForPlayer(nop, me, true); B("nil", Jass::IsPlayerMuted(nop)); B("for nil", Jass::IsPlayerMutedForPlayer(me, nop)); End("mute nil"); Jass::SetPlayerMuted(Jass::Player(15), true); Jass::SetPlayerMutedForPlayer(foe, al, true); M("kept"); }

// Gold and lumber given.
trigger tr; int how = 0;
// Whether it's UjAPI's own: one given after its trigger's events were taken away makes it crash.
bool its = false;
int G(player p, playerstate s) { return Jass::GetPlayerState(p, s); }
string Has(player p) { return G(p, Jass::PLAYER_STATE_RESOURCE_GOLD) + "/" + G(p, Jass::PLAYER_STATE_RESOURCE_LUMBER); }
string Score(player p) { return Jass::GetPlayerScore(p, Jass::PLAYER_SCORE_GOLD_GIVEN) + "/" + Jass::GetPlayerScore(p, Jass::PLAYER_SCORE_LUMBER_GIVEN) + " " + Jass::GetPlayerScore(p, Jass::PLAYER_SCORE_GOLD_RECEIVED) + "/" + Jass::GetPlayerScore(p, Jass::PLAYER_SCORE_LUMBER_RECEIVED); }
void Set0() { array<player> ps = {me, foe, al, x3}; for (uint i = 0; i < ps.length(); i++) { Jass::SetPlayerState(ps[i], Jass::PLAYER_STATE_RESOURCE_GOLD, 1000); Jass::SetPlayerState(ps[i], Jass::PLAYER_STATE_RESOURCE_LUMBER, 1000); } }
void S(tradestate s, bool on) { Jass::SetTradeState(s, on); }
void Tell() {
    if (how == 1) Jass::SetTradeGold(300); if (how == 2) Jass::SetTradeLumber(-40); if (how == 3) Jass::SetTradeSource(foe); if (how == 4) Jass::SetTradeTarget(x3); if (how == 5) Jass::SetTradeGold(5000);
    if (how == 6) Jass::SetTradeSource(nop); if (how == 7) Jass::SetTradeTarget(nop); if (how == 8) S(Jass::TRADE_STATE_CANCELLED, true); if (how == 9) S(Jass::TRADE_STATE_IGNORE_TRADING_LOCK, true); if (how == 10) S(Jass::TRADE_STATE_IGNORE_TRADING_ALLIES_ONLY, true);
    if (how == 11) S(Jass::TRADE_STATE_IGNORE_TARGET_UPKEEP, true); if (how == 12) S(Jass::TRADE_STATE_IGNORE_TARGET_TAX, false); if (how == 13) S(Jass::TRADE_STATE_IGNORE_SOURCE_UPKEEP, false); if (how == 14) S(Jass::TRADE_STATE_IGNORE_SOURCE_TAX, false); if (how == 15) S(Jass::TRADE_STATE_IGNORE_NOTIFICATION, true);
    its = !Jass::IsTradeState(Jass::TRADE_STATE_IGNORE_TARGET_LOSS);
    string s; for (int i = 1; i < 256; i *= 2) s += Jass::IsTradeState(Jass::ConvertTradeState(i)) ? "1" : "0";
    T("of", P(Jass::GetTriggerPlayer())); I("event", Jass::GetHandleId(Jass::GetTriggerEventId())); T("from", P(Jass::GetTradeSource())); T("to", P(Jass::GetTradeTarget())); I("gold", Jass::GetTradeGold()); I("lumber", Jass::GetTradeLumber()); T("state", s); T("has", Has(me)); End("  told");
}
void Give(player a, player b, int g, int l, const string &in w) { Jass::TradePlayerResources(a, b, g, l); T("me", Has(me)); T("foe", Has(foe)); T("al", Has(al)); T("x3", Has(x3)); End(w); Set0(); }
void Do(int h) { how = h; Give(me, al, 100, 50, "how " + h); how = 0; }
void Trade() { Jass::SetPlayerAlliance(me, al, Jass::ALLIANCE_PASSIVE, true); Jass::SetPlayerAlliance(al, me, Jass::ALLIANCE_PASSIVE, true); Set0(); Give(me, al, 10, 20, "with no trigger"); tr = Jass::CreateTrigger(); for (int i = 0; i < 16; i++) if (i != 1) Jass::TriggerRegisterPlayerEvent(tr, Jass::Player(i), Jass::EVENT_PLAYER_TRADE_RESOURCE); Jass::TriggerAddAction(tr, @Tell); Give(me, al, 100, 50, "to an ally"); Give(me, foe, 100, 50, "to a foe"); Give(foe, me, 100, 50, "from one not heard"); Give(me, me, 100, 50, "to self"); Give(me, al, -100, 50, "negative"); Give(me, al, 0, 0, "nothing"); Give(me, al, 5000, 10, "too much"); Give(Jass::Player(15), me, 10, 10, "from a neutral"); Give(nop, me, 10, 10, "from nil"); Give(me, nop, 10, 10, "to nil"); }
void Changed() { for (int i = 1; i < 9; i++) Do(i); Do(15); T("score", Score(me)); T("al", Score(al)); End("score"); }
void Locked() { Jass::SetMapFlag(Jass::MAP_LOCK_RESOURCE_TRADING, true); Do(0); Do(9); Jass::SetMapFlag(Jass::MAP_LOCK_RESOURCE_TRADING, false); Jass::SetMapFlag(Jass::MAP_RESOURCE_TRADING_ALLIES_ONLY, true); Do(0); Do(4); Do(10); Give(me, foe, 100, 50, "a foe, allies only"); Jass::SetMapFlag(Jass::MAP_RESOURCE_TRADING_ALLIES_ONLY, false); }
// Of one that gives: ours takes the source's upkeep and taxes of what's on its way (UjAPI's leaves it all to both).
void Taxed() { Jass::SetPlayerState(al, Jass::PLAYER_STATE_GOLD_UPKEEP_RATE, 30); Do(0); Do(11); Jass::SetPlayerState(al, Jass::PLAYER_STATE_GOLD_UPKEEP_RATE, 0); Jass::SetPlayerTaxRate(al, x3, Jass::PLAYER_STATE_RESOURCE_GOLD, 20); Do(0); Do(12); Jass::SetPlayerTaxRate(al, x3, Jass::PLAYER_STATE_RESOURCE_GOLD, 0); Jass::SetPlayerState(me, Jass::PLAYER_STATE_GOLD_UPKEEP_RATE, 30); Do(0); Do(13); Jass::SetPlayerState(me, Jass::PLAYER_STATE_GOLD_UPKEEP_RATE, 0); Jass::SetPlayerTaxRate(me, x3, Jass::PLAYER_STATE_RESOURCE_GOLD, 20); Do(0); Do(14); Jass::SetPlayerTaxRate(me, x3, Jass::PLAYER_STATE_RESOURCE_GOLD, 0); }
// What a save has to keep: the limits, who's muted, the trigger.
void Later() { L(me, "loaded"); L(foe, "of another"); M("loaded"); T("host", P(Jass::GetHostPlayer())); End("loaded"); Do(0); if (its) return; Jass::TriggerClearEvents(tr); Give(me, al, 100, 50, "no more told"); }
// (By a timer of its own: one that saves runs its turn again once loaded.)
bool saved = false;
void Saved() { Jass::TimerStart(Jass::CreateTimer(), 0.25f, false, function() { if (saved) return; saved = true; Jass::SaveGame("players.w3z"); }); }

array<CallbackFunc@> all = {@Masks, @Forces, @Limits, @Mutes, @Trade, @Changed, @Locked, @Taxed, @Saved, @Wait, @Wait, @Wait, @Later, @Wait};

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
