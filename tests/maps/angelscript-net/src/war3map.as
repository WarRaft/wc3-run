// Two players: threads, sleeps, closures, dictionaries and synced keys do the
// same in both games; what one's own (GetLocalPlayer) does stays apart.
array<string> lines;
dictionary kills;
array<unit> units;
trigger keys;

void Line(const string &in s) { lines.insertLast(Jass::R2SW(Jass::TimerGetElapsed(clock), 1, 1) + " " + s); }
timer clock;

// Of the game's state: the turns' checksums would tell.
void Hit(int n) {
    for (uint i = 0; i < units.length(); i++) {
        Jass::SetUnitPosition(units[i], Jass::GetRandomReal(-400, 400), Jass::GetRandomReal(-400, 400) + n);
        Jass::SetWidgetLife(units[i], 100 + Jass::GetRandomInt(0, 200));
    }
}

void Order(dictionary@ args) {
    int n = 0;
    args.get("n", n);
    for (int i = 0; i < 5; i++) {
        std::sleep_ms(300 + n * 100);
        Hit(n);
        string name = "n" + (n * i % 4);
        int had = 0;
        kills.get(name, had);
        kills.set(name, had + 1);
    }
    Line("thread " + n + " done");
}

// (A key is the player's own: what it does is sent, done by all.)
void Pressed() { Jass::BlzSendSyncData("key", "" + Jass::GetHandleId(Jass::BlzGetTriggerPlayerKey())); }
void Key() {
    player p = Jass::GetTriggerPlayer();
    Line("key " + Jass::BlzGetTriggerSyncData() + " by " + Jass::GetPlayerId(p));
    Jass::SetPlayerState(p, Jass::PLAYER_STATE_RESOURCE_GOLD, Jass::GetPlayerState(p, Jass::PLAYER_STATE_RESOURCE_GOLD) + 10);
    Jass::TriggerSleepAction(0.2f);
    Hit(Jass::GetPlayerId(Jass::GetTriggerPlayer()));
}

void End() {
    string all = "";
    array<string>@ names = kills.getKeys();
    for (uint i = 0; i < names.length(); i++) {
        int n = 0;
        kills.get(names[i], n);
        all += names[i] + "=" + n + " ";
    }
    Line("dictionary " + all);
    float x = 0;
    for (uint i = 0; i < units.length(); i++) x += Jass::GetUnitX(units[i]) + Jass::GetWidgetLife(units[i]);
    Line("units " + x + ", random " + Jass::GetRandomInt(0, 1000000));
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-angelscript-net-" + Jass::GetPlayerId(Jass::GetLocalPlayer()) + ".txt");
}

void main() {
    clock = Jass::CreateTimer();
    Jass::TimerStart(clock, 1000, false, null);
    for (int i = 0; i < 12; i++) units.insertLast(Jass::CreateUnit(Jass::Player(i % 2), 'hfoo', i * 60 - 360, 0, 0));
    // One's own: another amount of strings, objects and threads' time.
    if (Jass::GetLocalPlayer() == Jass::Player(1)) {
        array<string> own;
        for (int i = 0; i < 5000; i++) own.insertLast("own " + i);
    }
    keys = Jass::CreateTrigger();
    for (int p = 0; p < 2; p++) {
        Jass::BlzTriggerRegisterPlayerKeyEvent(keys, Jass::Player(p), Jass::ConvertOsKeyType(0x51), 0, true);
        Jass::BlzTriggerRegisterPlayerKeyEvent(keys, Jass::Player(p), Jass::ConvertOsKeyType(0x57), 0, true);
        Jass::BlzTriggerRegisterPlayerKeyEvent(keys, Jass::Player(p), Jass::ConvertOsKeyType(0x41), 0, true);
    }
    Jass::TriggerAddAction(keys, @Pressed);
    trigger came = Jass::CreateTrigger();
    for (int p = 0; p < 2; p++) Jass::BlzTriggerRegisterPlayerSyncEvent(came, Jass::Player(p), "key", false);
    Jass::TriggerAddAction(came, @Key);
    for (int n = 0; n < 4; n++) {
        dictionary args = {{"n", n}};
        createThread(@Order, args);
    }
    Jass::TimerStart(Jass::CreateTimer(), 16, false, function() { End(); });
}
