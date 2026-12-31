// AngelScript in the game: handles, functions given as code (a function, an
// object's method, a closure), sleeps, objects over a save. Each step a line
// of Logs\wc3run-angelscript.txt; the game saved in the middle.
#include "lib\\list.as"

// (Kept, and written at the end: what the game loads meanwhile isn't in them.)
array<string> lines;
void Line(const string &in s) { lines.insertLast(s); }

interface Shape { float area() const; }
class Square : Shape { float a; Square(float a) { this.a = a; } float area() const { return a * a; } }
class Circle : Shape { float r; Circle(float r) { this.r = r; } float area() const { return 3.0f * r * r; } }

unit hero = nil;
int counted = 0;
array<Shape@> shapes = {Square(2), Circle(1.5f), Square(0.5f)};
Node@ ring = Rings::make(5);
dictionary named = {{"one", 1}, {"two", 2}};
string story = "begun";

class Watcher {
    string name;
    int seen;
    trigger t;
    Watcher(const string &in name, float each) {
        this.name = name;
        t = Jass::CreateTrigger();
        Jass::TriggerRegisterTimerEvent(t, each, true);
        Jass::TriggerAddAction(t, CallbackFunc(this.tick));
    }
    void tick() {
        seen++;
        if (seen <= 6) Line(name + ": tick " + seen + (Jass::GetTriggeringTrigger() == t ? ", its trigger" : ", ANOTHER trigger"));
        if (seen == 6) Jass::DisableTrigger(t);
    }
}
array<Watcher@> watchers;

void Units() {
    hero = Jass::CreateUnit(Jass::Player(0), 'Hpal', 0, 0, 270);
    unit foot = Jass::CreateUnit(Jass::Player(0), 'hfoo', 128, 0, 90);
    widget w = foot;
    unit none;
    Line("units: " + Jass::GetUnitName(hero) + ", " + Jass::GetUnitName(foot) + ", life " + Jass::R2S(Jass::GetWidgetLife(w)));
    Line("equal: " + (w == foot) + " " + (hero == foot) + " " + (none == nil) + " " + (hero == nil));
    Line("type: " + (Jass::GetUnitTypeId(foot) == 'hfoo') + ", race " + (Jass::GetUnitRace(hero) == Jass::RACE_HUMAN));
    group g = Jass::CreateGroup();
    Jass::GroupEnumUnitsOfPlayer(g, Jass::Player(0), Jass::Filter(function() { return Jass::GetUnitTypeId(Jass::GetFilterUnit()) == 'hfoo'; }));
    Jass::ForGroup(g, function() { counted++; });
    Line("footmen: " + counted);
    Jass::DestroyGroup(g);
}

void Sleeper() {
    Node@ kept = Rings::make(4);
    array<string> words = {"a", "b", "c"};
    for (uint i = 0; i < words.length(); i++) {
        Line("sleeper: " + words[i] + " " + Rings::sum(kept) + " " + story);
        Jass::TriggerSleepAction(2.0f);
        kept.n += 10;
    }
    Deeper(words, kept);
    Line("sleeper: done " + words.length() + " " + kept.n);
}

void Deeper(array<string> &inout words, Node@ kept) {
    string mine = "mine " + kept.n;
    Jass::TriggerSleepAction(2.0f);
    words.insertLast(mine);
    kept.n++;
    Line("deeper: " + mine);
}

// createThread's and its coroutines, asleep and in turn over the save; a
// sleep in a timer's function (by a timer of the game's: UjAPI's way).
void Beside(dictionary@ d) {
    for (int i = 0; i < 3; i++) {
        Line("coroutine " + string(d["name"]) + " " + i);
        yield();
        d["name"] = string(d["name"]) + "+";
    }
}
void Thread(dictionary@ d) {
    string name = string(d["name"]);
    createCoRoutine(Beside, dictionary = {{"name", name + "1"}});
    createCoRoutine(Beside, dictionary = {{"name", name + "2"}});
    Line("thread " + name);
    std::sleep(5.2f);
    Line("thread " + name + " slept");
}
void InTimer() {
    string mine = "in a timer, " + story;
    Jass::TriggerSleepAction(1.5f);
    Line(mine + ", slept: " + story);
}

void Faulty() {
    Node@ none = null;
    Line("faulty: before");
    none.n = 1;
    Line("faulty: NOT here");
}

void Objects(const string &in when) {
    float area = 0;
    for (uint i = 0; i < shapes.length(); i++) area += shapes[i].area();
    int two = 0;
    named.get("two", two);
    Line(when + ": area " + Jass::R2S(area) + ", ring " + Rings::sum(ring) + ", two " + two + " of " + named.getSize() + ", " + story + ", hero " + Jass::GetUnitName(hero));
}

void Saved() {
    story = "saved";
    named.set("three", 3);
    ring.n = 100;
    Line("saving");
    Jass::SaveGame("angelscript.w3z");
}

void After() {
    Objects("after");
    trigger t = Jass::CreateTrigger();
    Jass::TriggerAddAction(t, @Faulty);
    Jass::TriggerExecute(t);
    Line("after a fault");
}

void Done() {
    Objects("done");
    Line("done");
    Jass::PreloadGenClear();
    Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-angelscript.txt");
    At(0.5f, function() { Jass::EndGame(false); });
}

void At(float when, CallbackFunc@ f) { Jass::TimerStart(Jass::CreateTimer(), when, false, f); }

void main() {
    Line("main");
    Units();
    Objects("main");
    // (Away from the sleeps, which go by the clock: docs/saves.md.)
    watchers.insertLast(Watcher("first", 1.95f));
    watchers.insertLast(Watcher("second", 2.05f));
    trigger t = Jass::CreateTrigger();
    Jass::TriggerRegisterTimerEvent(t, 0.5f, false);
    Jass::TriggerAddAction(t, @Sleeper);
    Jass::TriggerAddCondition(t, Jass::Condition(function() { return counted == 1; }));
    createThread(Thread, dictionary = {{"name", "a"}});
    createThread(Thread, dictionary = {{"name", "b"}});
    At(4.3f, @InTimer);
    At(5.0f, @Saved);
    At(7.0f, @After);
    At(15.0f, @Done);
}
