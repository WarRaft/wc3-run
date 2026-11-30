// The string and real natives on many inputs, each result a line of
// Logs\wc3run-natives.txt (Preload's file): wc3-run runs the map once with
// Game.dll's own natives (WC3RUN_ORIGINAL=1) and once with its own, and
// the two files must be the same.
library NativeTests initializer Init

    globals
        private integer seed = 12345
        private integer lines = 0
        private string array texts
        private integer textCount = 0
    endglobals

    // A number of the test's own (the same in every run).
    private function Next takes nothing returns integer
        set seed = seed * 69069 + 1
        return seed
    endfunction

    private function Small takes integer n returns integer
        local integer v = Next()
        if v < 0 then
            set v = -v
        endif
        if v < 0 then
            return 0
        endif
        return ModuloInteger(v, n)
    endfunction

    // A real of a game's sizes: an integer over a power of ten, or wild.
    private function AnyReal takes nothing returns real
        local integer k = Small(4)
        if k == 0 then
            return I2R(Next())
        elseif k == 1 then
            return I2R(Next()) / 65536.0
        elseif k == 2 then
            return I2R(Small(20001) - 10000) / 100.0
        endif
        return I2R(Small(2001) - 1000) / 1000.0
    endfunction

    private function Out takes string tag, string value returns nothing
        set lines = lines + 1
        if value == null then
            call Preload(tag + " null")
        else
            call Preload(tag + " [" + value + "]")
        endif
    endfunction

    private function Text takes string s returns nothing
        set texts[textCount] = s
        set textCount = textCount + 1
    endfunction

    private function Texts takes nothing returns nothing
        call Text("123abc")
        call Text("abc123")
        call Text("  +42.5")
        call Text("\t7")
        call Text("-2147483648")
        call Text("2147483648")
        call Text("-2147483649")
        call Text("99999999999")
        call Text("0")
        call Text("-0")
        call Text("")
        call Text(null)
        call Text("1.5")
        call Text("-0.25")
        call Text(".5")
        call Text("5.")
        call Text("1e5")
        call Text("123456789012")
        call Text("0.000001")
        call Text("0.0000000001")
        call Text("00000000000012.5")
        call Text("12345.678901234")
        call Text(" 3")
        call Text(";3")
        call Text("3;4")
        call Text("1.2.3")
        call Text("--1")
        call Text("+-1")
        call Text("Hello, World!")
        call Text("hElLo/WoRlD\\path")
        call Text("units\\human\\Footman\\Footman.mdl")
        call Text("UNITS/HUMAN/FOOTMAN/FOOTMAN.MDL")
        call Text("TRIGSTR_001")
        call Text("Abc123XyZ!@#")
        call Text("a quite long string, longer than twelve bytes, for the hash's rounds")
    endfunction

    private function TestTexts takes nothing returns nothing
        local integer i = 0
        local string s
        loop
            exitwhen i >= textCount
            set s = texts[i]
            call Out("S2I " + I2S(i), I2S(S2I(s)))
            call Out("S2R " + I2S(i), R2SW(S2R(s), 1, 9))
            call Out("StringLength " + I2S(i), I2S(StringLength(s)))
            call Out("StringHash " + I2S(i), I2S(StringHash(s)))
            call Out("StringCase+ " + I2S(i), StringCase(s, true))
            call Out("StringCase- " + I2S(i), StringCase(s, false))
            set i = i + 1
        endloop
    endfunction

    private function TestSubString takes nothing returns nothing
        local integer i
        local integer j
        local integer t = 0
        local string s
        loop
            exitwhen t >= 4
            if t == 0 then
                set s = "Hello, World!"
            elseif t == 1 then
                set s = ""
            elseif t == 2 then
                set s = null
            else
                set s = "ab"
            endif
            set i = -2
            loop
                exitwhen i > 15
                set j = -2
                loop
                    exitwhen j > 15
                    if i >= 0 then
                        call Out("SubString " + I2S(t) + " " + I2S(i) + " " + I2S(j), SubString(s, i, j))
                    endif
                    set j = j + 1
                endloop
                set i = i + 1
            endloop
            set t = t + 1
        endloop
    endfunction

    private function TestIntegers takes nothing returns nothing
        local integer i = 0
        local integer v
        call Out("I2S min", I2S(-2147483647 - 1))
        call Out("I2S max", I2S(2147483647))
        loop
            exitwhen i >= 300
            set v = Next()
            call Out("I2S " + I2S(i), I2S(v))
            call Out("S2I(I2S) " + I2S(i), I2S(S2I(I2S(v))))
            call Out("I2R " + I2S(i), R2SW(I2R(v), 1, 9))
            set i = i + 1
        endloop
    endfunction

    private function TestReals takes nothing returns nothing
        local integer i = 0
        local real r
        loop
            exitwhen i >= 300
            set r = AnyReal()
            call Out("R2S " + I2S(i), R2S(r))
            call Out("R2SW " + I2S(i), R2SW(r, Small(30) - 5, Small(14) - 2))
            call Out("R2I " + I2S(i), I2S(R2I(r)))
            call Out("S2R(R2S) " + I2S(i), R2SW(S2R(R2SW(r, 1, Small(12))), 1, 9))
            set i = i + 1
        endloop
    endfunction

    private function TestMath takes nothing returns nothing
        local integer i = 0
        local real r
        local real q
        loop
            exitwhen i >= 200
            set r = AnyReal()
            set q = AnyReal()
            call Out("Sin " + I2S(i), R2SW(Sin(r), 1, 9))
            call Out("Cos " + I2S(i), R2SW(Cos(r), 1, 9))
            call Out("Tan " + I2S(i), R2SW(Tan(r), 1, 9))
            call Out("Asin " + I2S(i), R2SW(Asin(q / 1000.0), 1, 9))
            call Out("Acos " + I2S(i), R2SW(Acos(q / 1000.0), 1, 9))
            call Out("Atan " + I2S(i), R2SW(Atan(r), 1, 9))
            call Out("Atan2 " + I2S(i), R2SW(Atan2(r, q), 1, 9))
            call Out("SquareRoot " + I2S(i), R2SW(SquareRoot(r), 1, 9))
            call Out("Pow " + I2S(i), R2SW(Pow(r / 100.0, q / 1000.0), 1, 9))
            call Out("Pow int " + I2S(i), R2SW(Pow(r / 10000.0, I2R(Small(9))), 1, 9))
            call Out("Deg2Rad " + I2S(i), R2SW(Deg2Rad(r), 1, 9))
            call Out("Rad2Deg " + I2S(i), R2SW(Rad2Deg(r), 1, 9))
            call Out("GetRandomInt " + I2S(i), I2S(GetRandomInt(Small(100) - 50, Small(100) - 50)))
            call Out("GetRandomReal " + I2S(i), R2SW(GetRandomReal(r, q), 1, 9))
            set i = i + 1
        endloop
    endfunction

    private function Run takes nothing returns nothing
        call SetRandomSeed(7)
        call PreloadGenClear()
        call PreloadGenStart()
        call Texts()
        call TestTexts.evaluate()
        call TestSubString.evaluate()
        call TestIntegers.evaluate()
        call TestReals.evaluate()
        call TestMath.evaluate()
        call Preload("done " + I2S(lines))
        call PreloadGenEnd("Logs\\wc3run-natives.txt")
    endfunction

    private function Init takes nothing returns nothing
        call TimerStart(CreateTimer(), 0.0, false, function Run)
    endfunction

endlibrary
