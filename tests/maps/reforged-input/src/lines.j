// The lines written at the end.
library ReforgedLines

    globals
        public string array lines
        public integer count = 0
    endglobals

    function Say takes string what, string value returns nothing
        set ReforgedLines_lines[ReforgedLines_count] = what + " [" + value + "]"
        set ReforgedLines_count = ReforgedLines_count + 1
    endfunction

endlibrary
