// UjAPI has neither BlzTriggerIsRunning nor BlzTriggerInterrupt.
library Running

    function IsRunning takes trigger t returns string
        return "-"
    endfunction

    function Interrupt takes trigger t returns nothing
    endfunction

endlibrary
