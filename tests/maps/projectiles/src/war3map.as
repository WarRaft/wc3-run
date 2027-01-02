// UjAPI's projectiles: made, set, launched at a widget and a point, moved and
// turned in flight, killed, their events, enumerated, over a save. Each step a
// line of Logs\\wc3run-projectiles.txt; the game saved with some in flight.
// (UjAPI's own tells its events only by its launcher, says no place, dies of
// a null one: what is ours alone is under `ours`.)

array<string> lines;
timer clock;
bool ours = false;
unit archer, mortar, king, foot, near;
projectile fly, still, watched;
int mode = 0;

void Line(const string &in s) { lines.insertLast(Jass::R2SW(Jass::TimerGetElapsed(clock), 1, 2) + " " + s); }
void At(float when, CallbackFunc@ f) { Jass::TimerStart(Jass::CreateTimer(), when, false, f); }
string R(float r) { return Jass::R2SW(r, 1, 1); }
int A(attacktype a) { return Jass::GetHandleId(a); }
int D(damagetype a) { return Jass::GetHandleId(a); }
string U(unit u) { return u == nil ? "none" : u == near ? "Near" : Jass::GetUnitName(u); }
string Id(projectile p) {
    int id = Jass::GetProjectileTypeId(p);
    string s = "", all = "+-ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    for (int i = 24; i >= 0; i -= 8) {
        int c = (id >> i) & 255, at = c == 43 ? 0 : c == 45 ? 1 : c >= 97 ? c - 97 + 28 : c >= 65 ? c - 65 + 2 : -1;
        s += at < 0 ? (id == 0 ? "" : "" + (c - 48)) : Jass::SubString(all, at, at + 1);
    }
    return s;
}

void Hit(const string &in n, projectile p) {
    Line(n + ": attack " + A(Jass::GetProjectileAttackType(p)) + ", damage " + R(Jass::GetProjectileDamage(p, 0)) + " of " + D(Jass::GetProjectileDamageType(p, 0)) + ", " + R(Jass::GetProjectileDamage(p, 1)) + " of " + D(Jass::GetProjectileDamageType(p, 1)) + ", flags " + Jass::GetProjectileDamageFlags(p));
    Line("  speed " + R(Jass::GetProjectileSpeed(p)) + ", arc " + Jass::R2S(Jass::GetProjectileArc(p)) + ", source " + U(Jass::GetProjectileSource(p)) + ", " + Jass::GetProjectileModel(p));
}
void Areas(projectile p) {
    Line("  areas " + R(Jass::GetProjectileAreaOfEffectFullDamage(p)) + " " + R(Jass::GetProjectileAreaOfEffectMediumDamage(p)) + " " + R(Jass::GetProjectileAreaOfEffectSmallDamage(p)) + ", parts " + R(Jass::GetProjectileAreaOfEffectMediumDamageFactor(p)) + " " + R(Jass::GetProjectileAreaOfEffectSmallDamageFactor(p)));
}
void Look(const string &in n, projectile p) {
    Line(n + ": scale " + R(Jass::GetProjectileScale(p)) + ", time " + R(Jass::GetProjectileTimeScale(p)) + ", player's " + Jass::GetHandleId(Jass::GetProjectilePlayerColour(p)) + ", seen " + Jass::IsProjectileVisible(p) + ", turned " + R(Jass::GetProjectileYaw(p)) + " " + R(Jass::GetProjectilePitch(p)));
}
void Where(const string &in n, projectile p) {
    if (ours) Line(n + ": at " + R(Jass::GetProjectileX(p)) + " " + R(Jass::GetProjectileY(p)) + " " + R(Jass::GetProjectileZ(p)) + ", over the ground " + R(Jass::GetProjectileHeight(p)) + ", alive " + Jass::IsProjectileAlive(p));
}
void Goes(const string &in n, projectile p) {
    Line(n + ": to " + R(Jass::GetProjectileTargetX(p)) + " " + R(Jass::GetProjectileTargetY(p)) + " " + R(Jass::GetProjectileTargetZ(p)) + " " + U(Jass::GetProjectileTargetUnit(p)));
}
projectile Make(int id, unit u) {
    projectile p = Jass::CreateProjectile(id, 0, 600, 100, 90);
    Jass::SetProjectileUnitData(p, u, 0);
    Jass::SetProjectileSpeed(p, 400);
    Jass::SetProjectileArc(p, 0);
    return p;
}

void Told() {
    int id = Jass::GetHandleId(Jass::GetTriggerEventId());
    projectile p = Jass::GetTriggerProjectile();
    widget w = Jass::GetTriggerProjectileTarget();
    Line("  EVENT " + id + " " + Id(p) + (p == watched ? " watched" : "") + ", " + U(Jass::GetTriggerUnit()) + ", source " + U(Jass::GetTriggerProjectileSource()) + ", target " + U(Jass::GetTriggerProjectileTargetUnit()) + (w == nil ? "" : " a widget") + (Jass::IsProjectileAlive(p) ? "" : ", dead"));
    if (id != 611) return;
    if (mode == 1) Jass::KillProjectile(p);
    if (mode == 2) Jass::RemoveProjectile(p);
    if (mode == 3) Jass::LaunchProjectileTarget(p, near);
    mode = 0;
}
void Waited() {
    projectile p = Jass::GetTriggerProjectile();
    Jass::TriggerSleepAction(0.3f);
    // (No time: a sleep's is the player's, not the game's.)
    if (p == watched) lines.insertLast("  after a wait: " + (Jass::GetTriggerProjectile() == p) + " " + U(Jass::GetTriggerProjectileSource()));
}

void Made() {
    projectile p = Jass::CreateProjectile('B-Mi', 0, 600, 100, 45);
    ours = Jass::GetProjectileX(p) == 0;
    Line("made: " + Id(p) + " " + Jass::IsProjectileAlive(p) + " " + Jass::IsProjectileType(p, Jass::PROJECTILE_TYPE_MISSILE) + Jass::IsProjectileType(p, Jass::PROJECTILE_TYPE_ARTILLERY) + Jass::IsProjectileType(p, Jass::PROJECTILE_TYPE_BULLET));
    Look("fresh", p); Goes("fresh", p); Where("fresh", p);
    Jass::SetProjectileUnitData(p, archer, 0); Hit("an archer's", p);
    Jass::SetProjectileUnitData(p, king, 0); Hit("a hero's", p);
    Jass::SetProjectileModelEx(p, "Abilities\\Weapons\\FireBallMissile\\FireBallMissile.mdl", 3); Hit("fire", p);
    Jass::SetProjectileScale(p, 2); Jass::SetProjectileTimeScale(p, 0.5f); Jass::SetProjectileYaw(p, 30); Look("set", p);
    Jass::SetProjectilePlayerColour(p, Jass::PLAYER_COLOR_GREEN); Jass::SetProjectileFacing(p, 100); Jass::SetProjectileVisible(p, false); Look("hidden", p);
    Jass::SetProjectileVisible(p, true); Look("shown", p);
    Jass::SetProjectileZ(p, 300); Where("raised", p);
    Jass::SetProjectilePositionWithZ(p, 100, 500, 50); Where("moved", p);
    Jass::SetProjectilePosition(p, 200, 400); Where("moved on", p);
    Jass::SetProjectileHeight(p, 70); Where("lowered", p);
    Jass::SetProjectileTargetPositionWithZ(p, 11, 22, 33); Goes("a point", p);
    Jass::SetProjectileTarget(p, foot); Goes("a unit", p);
    Jass::SetProjectileAttackType(p, Jass::ATTACK_TYPE_MAGIC); Jass::SetProjectileWeaponType(p, Jass::WEAPON_TYPE_ROCK_HEAVY_BASH);
    Jass::SetProjectileDamage(p, 0, 7); Jass::SetProjectileDamage(p, 1, 8); Jass::SetProjectileDamageType(p, 0, Jass::DAMAGE_TYPE_FIRE); Jass::SetProjectileDamageType(p, 1, Jass::DAMAGE_TYPE_COLD); Hit("numbers", p);
    Line("weapon " + Jass::GetHandleId(Jass::GetProjectileWeaponType(p)));
    Jass::SetProjectileAnimation(p, "stand"); Jass::QueueProjectileAnimation(p, "death"); Jass::SetProjectileAnimationByIndex(p, 0);
    projectile q = Jass::CopyProjectile(p); Line("a copy: " + (q == p) + " " + Id(q)); Hit("a copy", q); Where("a copy", q);
    hashtable h = Jass::InitHashtable();
    Jass::SaveProjectileHandle(h, 1, 2, q); Line("kept in a table: " + (Jass::LoadProjectileHandle(h, 1, 2) == q) + " " + (Jass::LoadProjectileHandle(h, 1, 3) == nil));
    Jass::KillProjectile(q); Line("killed: " + Jass::IsProjectileAlive(q) + " " + R(Jass::GetProjectileDamage(q, 0)));
    Jass::RemoveProjectile(p);
    if (!ours) return;
    projectile none = nil;
    Line("gone: " + Id(p) + Jass::IsProjectileAlive(p) + R(Jass::GetProjectileX(p)) + ", null: " + Id(none) + Jass::IsProjectileAlive(none) + R(Jass::GetProjectileX(none)) + (Jass::CopyProjectile(none) == nil) + (Jass::CreateProjectile('hfoo', 0, 0, 0, 0) == nil) + (Jass::CreateProjectile('B-Mp', 0, 0, 0, 0) == nil) + (Jass::CreateProjectile(0, 0, 0, 0, 0) == nil));
    Jass::KillProjectile(p); Jass::RemoveProjectile(p); Jass::KillProjectile(none); Jass::SetProjectileUnitData(none, archer, 0); Jass::SetProjectileUnitData(p, archer, 0);
    Jass::LaunchProjectile(p); Jass::LaunchProjectileTarget(p, foot); Jass::LaunchProjectileTarget(none, foot); Jass::LaunchProjectileAt(none, 0, 0, 0); Jass::SetProjectileModel(p, "x.mdl"); Jass::SetProjectileYaw(none, 1);
    Line("an event's, with none told: " + (Jass::GetTriggerProjectile() == nil) + (Jass::GetTriggerProjectileSource() == nil) + (Jass::GetTriggerProjectileTarget() == nil) + (Jass::GetFilterProjectile() == nil) + (Jass::GetEnumProjectile() == nil));
}
void Plays(const string &in w, projectile p) { Line(w + ": " + Jass::GetProjectileCurrentAnimationId(p) + " \"" + Jass::GetProjectileCurrentAnimationName(p) + "\" " + R(Jass::GetProjectileAnimationOffsetPercent(p)) + " " + Jass::IsProjectileAnimationFrozen(p)); }
projectile played;
void Animations() {
    projectile p = Jass::CreateProjectile('B-Mi', 0, 600, 100, 45);
    Plays("no model's", p); Jass::SetProjectileAnimationByIndex(p, 1); Jass::SetProjectileAnimationOffsetPercent(p, 0.5f); Jass::QueueProjectileAnimationByIndex(p, 1); Plays("no model's, set", p);
    Jass::SetProjectileModel(p, "Abilities\\Weapons\\FireBallMissile\\FireBallMissile.mdl"); Jass::SetProjectileAnimationFrozen(p, true);
    for (int i = 0; i < 4; i++) { Jass::SetProjectileAnimationByIndex(p, i); Plays("number " + i, p); }
    Jass::SetProjectileAnimationWithRarityByIndex(p, 1, Jass::RARITY_RARE); Plays("rare", p);
    Jass::QueueProjectileAnimationByIndex(p, 0); Plays("one after it", p);
    array<int> wrong = {-1, 999, 65536, 2147483647, -2147483647};
    for (uint i = 0; i < wrong.length(); i++) { Jass::SetProjectileAnimationByIndex(p, wrong[i]); Jass::QueueProjectileAnimationByIndex(p, wrong[i]); Jass::SetProjectileAnimationWithRarityByIndex(p, wrong[i], Jass::RARITY_FREQUENT); }
    Jass::SetProjectileAnimation(p, "death"); Plays("by name", p); Jass::SetProjectileAnimation(p, "stand");
    Jass::SetProjectileAnimationOffsetPercent(p, 7); Plays("past its end", p); Jass::SetProjectileAnimationOffsetPercent(p, -7); Plays("before it", p); Jass::SetProjectileAnimationOffsetPercent(p, 0.5f); Plays("half", p);
    played = p;
    projectile none = nil; Plays("null's", none); Jass::SetProjectileAnimationFrozen(none, true); Jass::SetProjectileAnimationByIndex(none, 1); Jass::QueueProjectileAnimationByIndex(none, 1); Jass::SetProjectileAnimationOffsetPercent(none, 1);
    projectile q = Jass::CreateProjectile('B-Mi', 0, 600, 100, 45); Jass::RemoveProjectile(q); Plays("gone", q); Jass::SetProjectileAnimationFrozen(q, true); Jass::SetProjectileAnimationByIndex(q, 1);
}
void Classes() {
    array<int> ids = {'B-Ms', 'B-Ar', 'B-Ml', 'B-Mb', 'B-Al', '+wbu', 'BfMi', 'MHtb'};
    for (uint i = 0; i < ids.length(); i++) {
        projectile p = Jass::CreateProjectile(ids[i], 0, 600, 100, 90);
        Jass::SetProjectileUnitData(p, mortar, 0);
        Line(Id(p) + " " + Jass::IsProjectileType(p, Jass::PROJECTILE_TYPE_MISSILE) + Jass::IsProjectileType(p, Jass::PROJECTILE_TYPE_ARTILLERY) + Jass::IsProjectileType(p, Jass::PROJECTILE_TYPE_BULLET)); Areas(p);
        Jass::SetProjectileAreaOfEffectFullDamage(p, 11); Jass::SetProjectileAreaOfEffectMediumDamage(p, 12); Jass::SetProjectileAreaOfEffectSmallDamage(p, 13); Jass::SetProjectileAreaOfEffectMediumDamageFactor(p, 0.7f); Jass::SetProjectileAreaOfEffectSmallDamageFactor(p, 0.3f); Areas(p);
        Jass::RemoveProjectile(p);
    }
}
void Count() {
    projectile a = Jass::CreateProjectile('B-Mi', 0, 600, 100, 90);
    projectile b = Jass::CreateProjectile('B-Ar', 100, 600, 100, 90);
    projectile c = Jass::CreateProjectile('B-Mi', 1000, 600, 100, 90);
    Jass::EnumProjectilesInRange(0, 600, 300, Jass::Filter(function() { Line("  filter " + Id(Jass::GetFilterProjectile())); return Jass::GetProjectileTypeId(Jass::GetFilterProjectile()) == 'B-Ar'; }), function() { Line("  enum " + Id(Jass::GetEnumProjectile())); });
    Jass::EnumProjectilesInRect(Jass::Rect(900, 500, 1100, 700), nil, function() { Line("  in a rect " + Id(Jass::GetEnumProjectile())); Jass::RemoveProjectile(Jass::GetEnumProjectile()); });
    Jass::RemoveProjectile(a); Jass::RemoveProjectile(b);
}
void Saved() {
    // (One alone to hurt: the game's order of those around is another after a load.)
    Line("saved in flight"); Jass::SetUnitX(near, 400); Jass::SetUnitY(near, 900);
    fly = Make('B-Mi', archer); watched = fly; Jass::SetProjectileDamage(fly, 0, 33); Jass::SetProjectileDamageType(fly, 0, Jass::DAMAGE_TYPE_MAGIC); Jass::SetProjectileSpeed(fly, 150); Jass::SetProjectileScale(fly, 1.5f); Jass::LaunchProjectileTarget(fly, foot);
    projectile p = Make('B-Ar', mortar); Jass::SetProjectileSpeed(p, 150); Jass::SetProjectileArc(p, 0.3f); Jass::LaunchProjectileAt(p, 400, 900, 0);
    p = Jass::CreateProjectile('+wbu', 0, 0, 100, 90); Jass::SetProjectileSource(p, archer); Jass::SetProjectileSpeed(p, 150); Jass::LaunchProjectileAt(p, 400, 0, 50);
    still = Jass::CreateProjectile('B-Mi', 50, 60, 70, 80); Jass::SetProjectileUnitData(still, archer, 0); Jass::SetProjectilePitch(still, 20); Jass::SetProjectileTargetPositionWithZ(still, 450, 60, 0);
    At(0.7f, function() { Jass::SaveGame("projectiles.w3z"); });
    At(1.5f, function() { Where("in flight", fly); Look("in flight", fly); Goes("in flight", fly); Where("standing", still); Look("standing", still); Goes("standing", still); Jass::LaunchProjectile(still); Jass::SetProjectileSpeed(fly, 300); });
}
void Done() {
    Line("done");
    Jass::PreloadGenClear(); Jass::PreloadGenStart();
    for (uint i = 0; i < lines.length(); i++) Jass::Preload(lines[i]);
    Jass::PreloadGenEnd("Logs\\wc3run-projectiles.txt");
    At(1, function() { Jass::EndGame(false); });
}

void main() {
    clock = Jass::CreateTimer();
    Jass::TimerStart(clock, 1000, false, null);
    Jass::FogEnable(false); Jass::FogMaskEnable(false);
    archer = Jass::CreateUnit(Jass::Player(0), 'earc', -400, 600, 0);
    mortar = Jass::CreateUnit(Jass::Player(0), 'hmtm', -400, 1200, 0);
    king = Jass::CreateUnit(Jass::Player(0), 'Hmkg', -700, 600, 180);
    foot = Jass::CreateUnit(Jass::Player(1), 'hfoo', 400, 600, 180);
    near = Jass::CreateUnit(Jass::Player(1), 'hfoo', 400, 700, 180);
    Jass::UnitAddItemById(king, 'rat9');
    array<unit> all = {archer, mortar, king, foot, near};
    trigger hurt = Jass::CreateTrigger();
    for (uint i = 0; i < all.length(); i++) {
        Jass::PauseUnit(all[i], true); Jass::SetUnitState(all[i], Jass::UNIT_STATE_LIFE, 400);
        Jass::TriggerRegisterUnitEvent(hurt, all[i], Jass::EVENT_UNIT_DAMAGED);
    }
    Jass::TriggerAddAction(hurt, function() { Line("  " + U(Jass::GetTriggerUnit()) + " hurt " + R(Jass::GetEventDamage()) + " by " + U(Jass::GetEventDamageSource())); });
    trigger t = Jass::CreateTrigger();
    Jass::TriggerRegisterPlayerUnitEvent(t, Jass::Player(0), Jass::EVENT_PLAYER_UNIT_PROJECTILE_LAUNCH, nil);
    Jass::TriggerRegisterPlayerUnitEvent(t, Jass::Player(0), Jass::EVENT_PLAYER_UNIT_PROJECTILE_HIT, nil);
    array<unit> ofThree = {archer, mortar, king};
    for (uint i = 0; i < 3; i++) { Jass::TriggerRegisterUnitEvent(t, ofThree[i], Jass::EVENT_UNIT_PROJECTILE_LAUNCH); Jass::TriggerRegisterUnitEvent(t, ofThree[i], Jass::EVENT_UNIT_PROJECTILE_HIT); }
    Jass::TriggerAddAction(t, @Told);
    trigger w = Jass::CreateTrigger();
    Jass::TriggerRegisterUnitEvent(w, archer, Jass::EVENT_UNIT_PROJECTILE_HIT);
    Jass::TriggerAddAction(w, @Waited);

    At(0.1f, @Made);
    At(0.15f, @Animations);
    At(0.2f, @Classes);
    At(0.3f, @Count);
    At(1, function() { Line("at a unit"); fly = Make('B-Mi', archer); watched = fly; Jass::LaunchProjectileTarget(fly, foot); Look("launched", fly); Goes("launched", fly); });
    At(1.5f, function() { Where("halfway", fly); });
    At(3, function() { Where("after", fly); Line("faster in flight"); fly = Make('B-Mi', archer); Jass::LaunchProjectileTarget(fly, foot); });
    At(3.5f, function() { Jass::SetProjectileSpeed(fly, 1600); });
    At(5, function() { Line("another target"); fly = Make('B-Mi', archer); Jass::LaunchProjectileTarget(fly, foot); });
    At(5.5f, function() { Jass::SetProjectileTarget(fly, near); Goes("turned", fly); });
    At(5.8f, function() { Look("aside", fly); Where("aside", fly); });
    At(5.9f, function() { projectile p = Jass::CreateProjectile('B-Mi', 0, 0, 0, 0); Jass::SetProjectileSpeed(p, 100); Jass::LaunchProjectileAt(p, -100, -100, 141.4f); At(0.3f, function() { Jass::EnumProjectilesInRange(0, 0, 100, nil, function() { Look("back and up", Jass::GetEnumProjectile()); Jass::RemoveProjectile(Jass::GetEnumProjectile()); }); }); });
    At(7, function() { Line("one that goes away"); fly = Make('B-Mi', mortar); Jass::LaunchProjectileTarget(fly, foot); });
    At(7.5f, function() { Jass::SetUnitX(foot, 0); Jass::SetUnitY(foot, 1000); });
    At(9, function() { Jass::SetUnitX(foot, 400); Jass::SetUnitY(foot, 600); Line("with no source"); fly = Jass::CreateProjectile('B-Mi', 0, 600, 100, 90); Jass::SetProjectileDamage(fly, 0, 20); Jass::SetProjectileSpeed(fly, 800); Jass::LaunchProjectileTarget(fly, foot); });
    At(10, function() { Line("a splash"); fly = Make('B-Ms', mortar); Jass::LaunchProjectileTarget(fly, foot); });
    At(12, function() { Line("artillery, at a point"); fly = Make('B-Ar', mortar); Jass::LaunchProjectileAt(fly, 400, 650, 0); });
    At(14, function() { Line("one's own, with no speed"); fly = Jass::CreateProjectile('B-Mi', 0, 600, 100, 90); Jass::SetProjectileDamage(fly, 0, 20); Jass::LaunchProjectileTarget(fly, archer); });
    At(15, function() { Line("at the target set"); fly = Make('B-Mi', archer); Jass::SetProjectileTarget(fly, foot); Jass::SetProjectileDamage(fly, 1, 8); Jass::SetProjectileDamageType(fly, 1, Jass::DAMAGE_TYPE_FIRE); Jass::LaunchProjectile(fly); });
    At(17, function() { Line("moved in flight"); fly = Make('B-Mi', archer); Jass::LaunchProjectileAt(fly, 400, 600, 0); });
    At(17.5f, function() { Jass::SetProjectilePosition(fly, 300, 600); Where("moved", fly); });
    At(19, function() { Line("killed in flight"); fly = Make('B-Mi', archer); Jass::LaunchProjectileTarget(fly, foot); });
    At(19.5f, function() { Jass::KillProjectile(fly); Line("killed: " + Jass::IsProjectileAlive(fly)); });
    At(21, function() { Line("killed by its hit"); mode = 1; fly = Make('B-Mi', archer); Jass::SetProjectileSpeed(fly, 1200); Jass::LaunchProjectileTarget(fly, foot); });
    At(22, function() { Line("removed by its hit"); mode = 2; fly = Make('B-Mi', archer); Jass::SetProjectileSpeed(fly, 1200); Jass::LaunchProjectileTarget(fly, foot); });
    At(23, function() { Line("launched again by its hit"); mode = 3; fly = Make('B-Mi', archer); Jass::SetProjectileSpeed(fly, 1200); Jass::LaunchProjectileTarget(fly, foot); });
    At(25, function() { Line("one of a spell's class"); fly = Make('MHtb', king); Jass::SetProjectileSpeed(fly, 1200); Jass::LaunchProjectileTarget(fly, foot); });
    At(27, function() { Line("the game's own"); mode = 0; Jass::PauseUnit(archer, false); Jass::IssueTargetOrder(archer, "attack", foot); Jass::SelectHeroSkill(king, 'AHtb'); Jass::PauseUnit(king, false); Jass::SetUnitX(king, 0); Jass::SetUnitState(king, Jass::UNIT_STATE_MANA, 200); Jass::IssueTargetOrder(king, "thunderbolt", near); });
    At(30, function() { Jass::PauseUnit(archer, true); Jass::PauseUnit(king, true); });
    At(32, function() { Plays("held all this time", played); });
    At(33, @Saved);
    At(37, function() { Plays("held, after the save", played); Jass::SetProjectileAnimationFrozen(played, false); Plays("let go", played); });
    At(37.9f, function() { Line("it goes on: " + (Jass::GetProjectileAnimationOffsetPercent(played) != 0.5f)); });
    At(38, @Done);
}
