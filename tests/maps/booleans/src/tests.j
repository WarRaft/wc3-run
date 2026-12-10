// How the game's VM compares booleans (Game.dll 1.26a): a native's
// boolean that isn't 0 or 1 (IsUnitType: a bit of the unit's types),
// `== true`, `!= false`, `not`, a boolean against null, a condition and a
// filter returning one as it is. Each a line of Logs\wc3run-booleans.txt
// (`tag [1]` true, `[0]` false). `Risky`'s `= false` is replaced by
// tests/maps/booleans.sh with what the editor may call an error, the game
// then reading it or not.
library BooleanTests initializer Init

    globals
        private unit hero
        private unit footman
        private integer seen = 0
    endglobals

    private function B takes string tag, boolean v returns nothing
        if v then
            call Preload(tag + " [1]")
        else
            call Preload(tag + " [0]")
        endif
    endfunction

    private function HeroOfTrigger takes nothing returns boolean
        return IsUnitType(hero, UNIT_TYPE_HERO)
    endfunction

    private function HeroOfTriggerTrue takes nothing returns boolean
        return IsUnitType(hero, UNIT_TYPE_HERO) == true
    endfunction

    private function NotHero takes nothing returns boolean
        return not IsUnitType(hero, UNIT_TYPE_HERO)
    endfunction

    private function FilterHero takes nothing returns boolean
        return IsUnitType(GetFilterUnit(), UNIT_TYPE_HERO)
    endfunction

    private function FilterHeroTrue takes nothing returns boolean
        return IsUnitType(GetFilterUnit(), UNIT_TYPE_HERO) == true
    endfunction

    private function Count takes nothing returns nothing
        set seen = seen + 1
    endfunction

    private function Native takes nothing returns nothing
        local boolean h = IsUnitType(hero, UNIT_TYPE_HERO)
        local boolean f = IsUnitType(footman, UNIT_TYPE_HERO)
        local boolean t = true
        call B("hero", IsUnitType(hero, UNIT_TYPE_HERO))
        call B("footman", IsUnitType(footman, UNIT_TYPE_HERO))
        call B("hero == true", IsUnitType(hero, UNIT_TYPE_HERO) == true)
        call B("hero != false", IsUnitType(hero, UNIT_TYPE_HERO) != false)
        call B("hero != true", IsUnitType(hero, UNIT_TYPE_HERO) != true)
        call B("hero == false", IsUnitType(hero, UNIT_TYPE_HERO) == false)
        call B("not hero", not IsUnitType(hero, UNIT_TYPE_HERO))
        call B("not not hero", not (not IsUnitType(hero, UNIT_TYPE_HERO)))
        call B("hero == structure", IsUnitType(hero, UNIT_TYPE_HERO) == IsUnitType(hero, UNIT_TYPE_GROUND))
        call B("h (local)", h)
        call B("h == true", h == true)
        call B("h == t", h == t)
        call B("h != t", h != t)
        call B("f == false", f == false)
        call B("hero and true", IsUnitType(hero, UNIT_TYPE_HERO) and true)
        call B("hero or false", IsUnitType(hero, UNIT_TYPE_HERO) or false)
        call B("(hero and true) == true", (IsUnitType(hero, UNIT_TYPE_HERO) and true) == true)
        call B("(hero or false) == true", (IsUnitType(hero, UNIT_TYPE_HERO) or false) == true)
    endfunction

    private function Conditions takes nothing returns nothing
        local trigger tr = CreateTrigger()
        local group g = CreateGroup()
        call TriggerAddCondition(tr, Condition(function HeroOfTrigger))
        call B("condition hero", TriggerEvaluate(tr))
        call DestroyTrigger(tr)
        set tr = CreateTrigger()
        call TriggerAddCondition(tr, Condition(function HeroOfTriggerTrue))
        call B("condition hero == true", TriggerEvaluate(tr))
        call DestroyTrigger(tr)
        set tr = CreateTrigger()
        call TriggerAddCondition(tr, Condition(function NotHero))
        call B("condition not hero", TriggerEvaluate(tr))
        call DestroyTrigger(tr)
        set seen = 0
        call GroupEnumUnitsInRange(g, 0, 0, 2000, Filter(function FilterHero))
        call ForGroup(g, function Count)
        call Preload("filter hero [" + I2S(seen) + "]")
        call GroupClear(g)
        set seen = 0
        call GroupEnumUnitsInRange(g, 0, 0, 2000, Filter(function FilterHeroTrue))
        call ForGroup(g, function Count)
        call Preload("filter hero == true [" + I2S(seen) + "]")
        call DestroyGroup(g)
    endfunction

    private function Risky takes nothing returns nothing
        local boolean h = IsUnitType(hero, UNIT_TYPE_HERO)
        local boolean f = IsUnitType(footman, UNIT_TYPE_HERO)
        local boolean risky = false
        call B("risky", risky)
    endfunction

    private function Run takes nothing returns nothing
        set hero = CreateUnit(Player(0), 'Hpal', 0, 0, 0)
        set footman = CreateUnit(Player(0), 'hfoo', 100, 0, 0)
        call PreloadGenClear()
        call PreloadGenStart()
        call Native.evaluate()
        call Conditions.evaluate()
        call Risky.evaluate()
        call Preload("done")
        call PreloadGenEnd("Logs\\wc3run-booleans.txt")
    endfunction

    private function Init takes nothing returns nothing
        call TimerStart(CreateTimer(), 0.0, false, function Run)
    endfunction

endlibrary
