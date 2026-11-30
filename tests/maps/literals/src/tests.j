// How the game reads the script's literals (its lexer: integers, hex,
// octal, rawcodes, reals, strings and their escapes), each value a line of
// Logs\wc3run-literals.txt, against what the editor's lexer and linter say
// of the same text. `Risky` holds one literal the editor may call an
// error: wc3-run's tests put other text in its place in the built
// war3map.j (tests/maps/literals.sh), the game then reading it or not.
library LiteralTests initializer Init

    private function I takes string tag, integer v returns nothing
        call Preload(tag + " [" + I2S(v) + "]")
    endfunction

    private function R takes string tag, real v returns nothing
        call Preload(tag + " [" + R2SW(v, 1, 9) + "] [" + I2S(R2I(v)) + "]")
    endfunction

    private function S takes string tag, string v returns nothing
        call Preload(tag + " [" + I2S(StringLength(v)) + " " + I2S(StringHash(v)) + "]")
    endfunction

    private function Integers takes nothing returns nothing
        call I("0", 0)
        call I("7", 7)
        call I("2147483647", 2147483647)
        call I("2147483648", 2147483648)
        call I("-2147483648", -2147483648)
        call I("4294967295", 4294967295)
        call I("4294967296", 4294967296)
        call I("4294967297", 4294967297)
        call I("99999999999", 99999999999)
        call I("0x7FFFFFFF", 0x7FFFFFFF)
        call I("0x80000000", 0x80000000)
        call I("0xFFFFFFFF", 0xFFFFFFFF)
        call I("0x100000000", 0x100000000)
        call I("0x123456789", 0x123456789)
        call I("0xabcdef", 0xabcdef)
        call I("0XAB", 0XAB)
        call I("$FF", $FF)
        call I("$ffffffff", $ffffffff)
        call I("010", 010)
        call I("0777", 0777)
        call I("00", 00)
        call I("'A'", 'A')
        call I("'hfoo'", 'hfoo')
        call I("'Ab1!'", 'Ab1!')
        call I("' '", ' ')
    endfunction

    private function Reals takes nothing returns nothing
        call R("0.5", 0.5)
        call R(".5", .5)
        call R("5.", 5.)
        call R("1.0", 1.0)
        call R("0.1", 0.1)
        call R("3.14159265358979", 3.14159265358979)
        call R("123456789.0", 123456789.0)
        call R("2147483647.0", 2147483647.0)
        call R("2147483648.0", 2147483648.0)
        call R("4294967296.0", 4294967296.0)
        call R("4294967297.5", 4294967297.5)
        call R("9999999999.0", 9999999999.0)
        call R("0.123456789", 0.123456789)
        call R("0.1234567891", 0.1234567891)
        call R("0.12345678901", 0.12345678901)
        call R("0.0000000001", 0.0000000001)
        call R("1.00000000000000000001", 1.00000000000000000001)
        call R("100000.5", 100000.5)
        call R("-0.25", -0.25)
        call R("7", 7)
    endfunction

    private function Strings takes nothing returns nothing
        call S("empty", "")
        call S("quote", "a\"b")
        call S("backslash", "\\")
        call S("escapes", "\n\t\r\b\f")
        call S("n is 10", "\n")
        call S("slash", "a/b")
    endfunction

    private function Risky takes nothing returns nothing
        local integer risky = 0
        call I("risky", risky)
    endfunction

    private function Run takes nothing returns nothing
        call PreloadGenClear()
        call PreloadGenStart()
        call Integers.evaluate()
        call Reals.evaluate()
        call Strings.evaluate()
        call Risky.evaluate()
        call Preload("done")
        call PreloadGenEnd("Logs\\wc3run-literals.txt")
    endfunction

    private function Init takes nothing returns nothing
        call TimerStart(CreateTimer(), 0.0, false, function Run)
    endfunction

endlibrary
