// Wrong arguments, lists' parts, an ability changed otherwise.
library ReforgedOdd requires ReforgedLines, ReforgedTry

    globals
        private unit pal
        private unit king
    endglobals

    private function Wrong takes nothing returns nothing
        local ability none = null
        local ability a = BlzGetUnitAbility(pal, 'AHhb')
        call SayI("null: a number", BlzGetAbilityIntegerField(none, ABILITY_IF_LEVELS))
        call SayR("null: a real", BlzGetAbilityRealLevelField(none, ABILITY_RLF_COOLDOWN, 0))
        call SayB("null: set", BlzSetAbilityRealLevelField(none, ABILITY_RLF_COOLDOWN, 0, 1.0))
        call SayB("null: set text", BlzSetAbilityStringLevelField(none, ABILITY_SLF_TOOLTIP_NORMAL, 0, "x"))
        call SayI("no such field", BlzGetAbilityIntegerField(a, ConvertAbilityIntegerField('zzzz')))
        call SayB("no such field: set", BlzSetAbilityIntegerField(a, ConvertAbilityIntegerField('zzzz'), 1))
        call SayI("a field of 0", BlzGetAbilityIntegerField(a, ConvertAbilityIntegerField(0)))
        call SayR("level 3 of 3", BlzGetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Hhb1'), 3))
        call SayR("level -1", BlzGetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Hhb1'), -1))
        call SayB("level 3 of 3: set", BlzSetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Hhb1'), 3, 5.0))
        call SayB("level -1: set", BlzSetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Hhb1'), -1, 5.0))
        call SayR("another's field", BlzGetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Htc3'), 0))
        call SayB("another's field: set", BlzSetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Htc3'), 0, 5.0))
        call SayI("a real as a number", BlzGetAbilityIntegerLevelField(a, ConvertAbilityIntegerLevelField('Hhb1'), 0))
        call SayB("a real as a number: set", BlzSetAbilityIntegerLevelField(a, ConvertAbilityIntegerLevelField('Hhb1'), 0, 5))
        call SayR("a number as a real", BlzGetAbilityRealLevelField(a, ConvertAbilityRealLevelField('amcs'), 0))
        call SayB("a level's without a level", BlzSetAbilityRealField(a, ConvertAbilityRealField('acdn'), 5.0))
        call SayI("a one's with a level", BlzGetAbilityIntegerLevelField(a, ConvertAbilityIntegerLevelField('alev'), 0))
        call SayB("levels: none", BlzSetAbilityIntegerField(a, ABILITY_IF_LEVELS, 0))
        call SayB("levels: over all", BlzSetAbilityIntegerField(a, ABILITY_IF_LEVELS, 1000))
        call SayR("still heals", BlzGetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Hhb1'), 0))
        call BlzSetAbilityStringLevelField(a, ABILITY_SLF_TOOLTIP_NORMAL, 0, null)
        call Say("a tip of null", BlzGetAbilityStringLevelField(a, ABILITY_SLF_TOOLTIP_NORMAL, 0))
        set a = null
    endfunction

    private function List takes string when returns nothing
        local ability a = BlzGetUnitAbility(king, 'Aply')
        local abilitystringlevelarrayfield f = ConvertAbilityStringLevelArrayField('Ply2')
        local abilityintegerlevelarrayfield g = ConvertAbilityIntegerLevelArrayField('Ply2')
        call Say(when, BlzGetAbilityStringLevelArrayField(a, f, 0, 0) + "," + BlzGetAbilityStringLevelArrayField(a, f, 0, 1) + "," + BlzGetAbilityStringLevelArrayField(a, f, 0, 2) + "; " + Id(BlzGetAbilityIntegerLevelArrayField(a, g, 0, 0)) + "," + Id(BlzGetAbilityIntegerLevelArrayField(a, g, 0, 1)))
        set a = null
    endfunction

    private function Lists takes nothing returns nothing
        local ability a = BlzGetUnitAbility(king, 'Aply')
        local abilitystringlevelarrayfield f = ConvertAbilityStringLevelArrayField('Ply2')
        call List("a list")
        call SayB("a list: added", BlzAddAbilityStringLevelArrayField(a, f, 0, "nfro"))
        call SayB("a list: a number added", BlzAddAbilityIntegerLevelArrayField(a, ConvertAbilityIntegerLevelArrayField('Ply2'), 0, 'npig'))
        call List("a list: added")
        call SayB("a list: set", BlzSetAbilityStringLevelArrayField(a, f, 0, 0, "nrac"))
        call SayB("a list: set over it", BlzSetAbilityStringLevelArrayField(a, f, 0, 9, "nrac"))
        call SayB("a list: set at -1", BlzSetAbilityStringLevelArrayField(a, f, 0, -1, "nrac"))
        call List("a list: set")
        call SayB("a list: taken out", BlzRemoveAbilityStringLevelArrayField(a, f, 0, "nfro"))
        call SayB("a list: taken out, not there", BlzRemoveAbilityStringLevelArrayField(a, f, 0, "nfro"))
        call List("a list: taken out")
        call Say("a list as one", BlzGetAbilityStringLevelField(a, ConvertAbilityStringLevelField('Ply2'), 0))
        call SayR("one as a list", BlzGetAbilityRealLevelArrayField(a, ConvertAbilityRealLevelArrayField('acdn'), 0, 0))
        call SayR("one as a list: the second", BlzGetAbilityRealLevelArrayField(a, ConvertAbilityRealLevelArrayField('acdn'), 0, 1))
        call SayB("one as a list: set", BlzSetAbilityRealLevelArrayField(a, ConvertAbilityRealLevelArrayField('acdn'), 0, 0, 7.0))
        call SayB("one as a list: added", BlzAddAbilityRealLevelArrayField(a, ConvertAbilityRealLevelArrayField('acdn'), 0, 7.0))
        call SayB("null's list", BlzAddAbilityStringLevelArrayField(null, f, 0, "nfro"))
        set a = null
    endfunction

    // Whose is what's set: the ability's as it's levelled, its unit another
    // shape; gone as it's removed.
    private function Kept takes nothing returns nothing
        local ability a = BlzGetUnitAbility(king, 'AHtb')
        local unit friend = CreateUnit(Player(0), 'hfoo', 1500.0, -1500.0, 0.0)
        call SayB("at a friend", IssueTargetOrder(king, "thunderbolt", friend))
        call SayB("targets", BlzSetAbilityIntegerLevelField(a, ConvertAbilityIntegerLevelField('atar'), 0, BlzGetAbilityIntegerLevelField(BlzGetUnitAbility(pal, 'AHhb'), ConvertAbilityIntegerLevelField('atar'), 0)))
        call SayB("at a friend, allowed", IssueTargetOrder(king, "thunderbolt", friend))
        call IssueImmediateOrder(king, "stop")
        call BlzSetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Htb1'), 1, 77.0)
        call IncUnitAbilityLevel(king, 'AHtb')
        call SayR("a level up", BlzGetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Htb1'), 1))
        call SayB("a level up: at a friend", IssueTargetOrder(king, "thunderbolt", friend))
        call IssueImmediateOrder(king, "stop")
        call UnitAddAbility(king, 'Abrf')
        call UnitRemoveAbility(king, 'Abrf')
        call BlzSetAbilityTooltip('AHtb', "Of the type", 0)
        call BlzSetAbilityIcon('AHtb', "ReplaceableTextures\\CommandButtons\\BTNPeon.blp")
        call Say("the type's text", BlzGetAbilityStringLevelField(a, ABILITY_SLF_TOOLTIP_NORMAL, 0) + ", " + BlzGetAbilityStringLevelField(a, ABILITY_SLF_ICON_NORMAL, 0))
        call BlzSetAbilityStringLevelField(a, ABILITY_SLF_TOOLTIP_NORMAL, 0, "Its own")
        call Say("its own, the type's", BlzGetAbilityStringLevelField(a, ABILITY_SLF_TOOLTIP_NORMAL, 0) + ", " + BlzGetAbilityTooltip('AHtb', 0))
        call UnitRemoveAbility(king, 'AHtb')
        call SayR("removed", BlzGetAbilityRealLevelField(a, ConvertAbilityRealLevelField('Htb1'), 1))
        call UnitAddAbility(king, 'AHtb')
        call SayR("added again", BlzGetAbilityRealLevelField(BlzGetUnitAbility(king, 'AHtb'), ConvertAbilityRealLevelField('Htb1'), 1))
        call KillUnit(friend)
        set a = null
        set friend = null
    endfunction

    public function All takes nothing returns nothing
        set pal = CreateUnit(Player(0), 'Hpal', 1200.0, -1500.0, 0.0)
        call SelectHeroSkill(pal, 'AHhb')
        set king = CreateUnit(Player(0), 'Hmkg', 1200.0, -1700.0, 0.0)
        call SelectHeroSkill(king, 'AHtb')
        call UnitAddAbility(king, 'Aply')
        call Wrong()
        call Lists()
        call Kept()
    endfunction

endlibrary
