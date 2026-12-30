// A field of an ability got, set, got again.
library ReforgedTry requires ReforgedLines, ReforgedSkip

    function SayI takes string what, integer value returns nothing
        call Say(what, I2S(value))
    endfunction

    function SayR takes string what, real value returns nothing
        call Say(what, R2SW(value, 1, 2))
    endfunction

    function YesNo takes boolean value returns string
        if value then
            return "yes"
        endif
        return "no"
    endfunction

    function SayB takes string what, boolean value returns nothing
        call Say(what, YesNo(value))
    endfunction

    // A rawcode as it's written.
    function Id takes integer id returns string
        local string all = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~"
        local string s = ""
        local integer c
        if id < 0x20202020 then
            return I2S(id)
        endif
        loop
            exitwhen id <= 0
            set c = id - id / 256 * 256 - 32
            set s = SubString(all, c, c + 1) + s
            set id = id / 256
        endloop
        return s
    endfunction

    globals
        private unit u
    endglobals


    private function Of takes integer id returns ability
        set u = CreateUnit(Player(0), 'Hpal', -3000.0, -3000.0, 0.0)
        call UnitAddAbility(u, id)
        return BlzGetUnitAbility(u, id)
    endfunction

    private function Done takes string name, integer id, string was, boolean done, string now returns nothing
        call Say(name + " " + Id(id), was + " | " + YesNo(done) + " | " + now)
        call RemoveUnit(u)
    endfunction

    function TryBoolean takes string name, integer id, integer raw returns nothing
        local abilitybooleanfield f = ConvertAbilityBooleanField(raw)
        local ability a = Of(id)
        local boolean was
        local boolean done
        if ReforgedSkip_Is(name) == 2 then
            call Say(name + " " + Id(id), "crashes")
            call RemoveUnit(u)
            return
        endif
        set was = BlzGetAbilityBooleanField(a, f)
        if ReforgedSkip_Is(name) == 1 then
            call Say(name + " " + Id(id), YesNo(was) + " | set: crashes")
            call RemoveUnit(u)
            return
        endif
        set done = BlzSetAbilityBooleanField(a, f, not was)
        call Done(name, id, YesNo(was), done, YesNo(BlzGetAbilityBooleanField(a, f)))
        set a = null
    endfunction

    function TryBooleanLevel takes string name, integer id, integer raw returns nothing
        local abilitybooleanlevelfield f = ConvertAbilityBooleanLevelField(raw)
        local ability a = Of(id)
        local boolean was
        local boolean done
        if ReforgedSkip_Is(name) == 2 then
            call Say(name + " " + Id(id), "crashes")
            call RemoveUnit(u)
            return
        endif
        set was = BlzGetAbilityBooleanLevelField(a, f, 0)
        if ReforgedSkip_Is(name) == 1 then
            call Say(name + " " + Id(id), YesNo(was) + " | set: crashes")
            call RemoveUnit(u)
            return
        endif
        set done = BlzSetAbilityBooleanLevelField(a, f, 0, not was)
        call Done(name, id, YesNo(was), done, YesNo(BlzGetAbilityBooleanLevelField(a, f, 0)))
        set a = null
    endfunction

    // `to` 0: one more than it was.
    function TryInteger takes string name, integer id, integer raw, integer to returns nothing
        local abilityintegerfield f = ConvertAbilityIntegerField(raw)
        local ability a = Of(id)
        local integer was
        local boolean done
        if ReforgedSkip_Is(name) == 2 then
            call Say(name + " " + Id(id), "crashes")
            call RemoveUnit(u)
            return
        endif
        set was = BlzGetAbilityIntegerField(a, f)
        if ReforgedSkip_Is(name) == 1 then
            call Say(name + " " + Id(id), Id(was) + " | set: crashes")
            call RemoveUnit(u)
            return
        endif
        if to == 0 then
            set to = was + 1
        endif
        set done = BlzSetAbilityIntegerField(a, f, to)
        call Done(name, id, Id(was), done, Id(BlzGetAbilityIntegerField(a, f)))
        set a = null
    endfunction

    function TryIntegerLevel takes string name, integer id, integer raw, integer to returns nothing
        local abilityintegerlevelfield f = ConvertAbilityIntegerLevelField(raw)
        local ability a = Of(id)
        local integer was
        local boolean done
        if ReforgedSkip_Is(name) == 2 then
            call Say(name + " " + Id(id), "crashes")
            call RemoveUnit(u)
            return
        endif
        set was = BlzGetAbilityIntegerLevelField(a, f, 0)
        if ReforgedSkip_Is(name) == 1 then
            call Say(name + " " + Id(id), Id(was) + " | set: crashes")
            call RemoveUnit(u)
            return
        endif
        if to == 0 then
            set to = was + 1
        endif
        set done = BlzSetAbilityIntegerLevelField(a, f, 0, to)
        call Done(name, id, Id(was), done, Id(BlzGetAbilityIntegerLevelField(a, f, 0)))
        set a = null
    endfunction

    function TryReal takes string name, integer id, integer raw returns nothing
        local abilityrealfield f = ConvertAbilityRealField(raw)
        local ability a = Of(id)
        local real was
        local boolean done
        if ReforgedSkip_Is(name) == 2 then
            call Say(name + " " + Id(id), "crashes")
            call RemoveUnit(u)
            return
        endif
        set was = BlzGetAbilityRealField(a, f)
        if ReforgedSkip_Is(name) == 1 then
            call Say(name + " " + Id(id), R2SW(was, 1, 2) + " | set: crashes")
            call RemoveUnit(u)
            return
        endif
        set done = BlzSetAbilityRealField(a, f, was + 0.5)
        call Done(name, id, R2SW(was, 1, 2), done, R2SW(BlzGetAbilityRealField(a, f), 1, 2))
        set a = null
    endfunction

    function TryRealLevel takes string name, integer id, integer raw returns nothing
        local abilityreallevelfield f = ConvertAbilityRealLevelField(raw)
        local ability a = Of(id)
        local real was
        local boolean done
        if ReforgedSkip_Is(name) == 2 then
            call Say(name + " " + Id(id), "crashes")
            call RemoveUnit(u)
            return
        endif
        set was = BlzGetAbilityRealLevelField(a, f, 0)
        if ReforgedSkip_Is(name) == 1 then
            call Say(name + " " + Id(id), R2SW(was, 1, 2) + " | set: crashes")
            call RemoveUnit(u)
            return
        endif
        set done = BlzSetAbilityRealLevelField(a, f, 0, was + 0.5)
        call Done(name, id, R2SW(was, 1, 2), done, R2SW(BlzGetAbilityRealLevelField(a, f, 0), 1, 2))
        set a = null
    endfunction

    function TryString takes string name, integer id, integer raw, string to returns nothing
        local abilitystringfield f = ConvertAbilityStringField(raw)
        local ability a = Of(id)
        local string was
        local boolean done
        if ReforgedSkip_Is(name) == 2 then
            call Say(name + " " + Id(id), "crashes")
            call RemoveUnit(u)
            return
        endif
        set was = BlzGetAbilityStringField(a, f)
        if ReforgedSkip_Is(name) == 1 then
            call Say(name + " " + Id(id), SubString(was, 0, 60) + " | set: crashes")
            call RemoveUnit(u)
            return
        endif
        set done = BlzSetAbilityStringField(a, f, to)
        call Done(name, id, SubString(was, 0, 60), done, SubString(BlzGetAbilityStringField(a, f), 0, 60))
        set a = null
    endfunction

    function TryStringLevel takes string name, integer id, integer raw, string to returns nothing
        local abilitystringlevelfield f = ConvertAbilityStringLevelField(raw)
        local ability a = Of(id)
        local string was
        local boolean done
        if ReforgedSkip_Is(name) == 2 then
            call Say(name + " " + Id(id), "crashes")
            call RemoveUnit(u)
            return
        endif
        set was = BlzGetAbilityStringLevelField(a, f, 0)
        if ReforgedSkip_Is(name) == 1 then
            call Say(name + " " + Id(id), SubString(was, 0, 60) + " | set: crashes")
            call RemoveUnit(u)
            return
        endif
        set done = BlzSetAbilityStringLevelField(a, f, 0, to)
        call Done(name, id, SubString(was, 0, 60), done, SubString(BlzGetAbilityStringLevelField(a, f, 0), 0, 60))
        set a = null
    endfunction

endlibrary
