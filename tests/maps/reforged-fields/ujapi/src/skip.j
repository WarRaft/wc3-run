// What crashes UjAPI: 1 the set, 2 the get.
library ReforgedSkip

    public function Is takes string name returns integer
        if name == "ABILITY_IF_CASTER_ATTACHMENTS" then
            return 1
        endif
        if name == "ABILITY_IF_TARGET_ATTACHMENTS" then
            return 1
        endif
        return 0
    endfunction

endlibrary
