library Running

    function IsRunning takes trigger t returns string
        if BlzTriggerIsRunning(t) then
            return "running"
        endif
        return "not running"
    endfunction

    function Interrupt takes trigger t returns nothing
        call BlzTriggerInterrupt(t)
    endfunction

endlibrary
