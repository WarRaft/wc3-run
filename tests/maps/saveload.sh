#!/bin/sh
# Saving and loading (tests/maps/saveload), checked against the game under
# Wine. The map saves itself and writes its state at 3 s
# (Logs\wc3run-saveload-saved.txt); the save loaded (wc3-run: `-loadfile`
# of it where the map made it, Save\Profile1\CustomSaves\saveload\,
# src/game/load_save.rs; Wine, the game itself not loading a save so:
# copied to Save\Profile1 and from the menu, S, L, L: Single Player, Load
# Saved Game, Load Game, its first save), the same 3 s write it again
# (...-loaded.txt). Run with Game.dll's own functions, with
# ours (WC3RUN_REPLACE=1), with our JASS VM (WC3RUN_JASS=1), and under Wine (`Wine Devel.app`; keys sent by
# tests/wine/keys.exe): each file the same in the three, the random numbers
# after a load aside (the game draws a new seed when it loads: under Wine
# too, a run's differ from the next's).
#   [MODES="original jass"] tests/maps/saveload.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
bin=$here/target/release/wc3-run
wine="/Applications/Wine Devel.app/Contents/Resources/wine/bin/wine"
out=$(mktemp -d)
logs="$game/Logs"
mkdir -p "$game/Maps/Test"
cp "$here/tests/maps/saveload/build/map.w3x" "$game/Maps/Test/saveload.w3x"
save="$game/Save/Profile1/wc3run-saveload.w3z"
others=$(ls "$game/Save/Profile1/"*.w3z 2>/dev/null | grep -v wc3run-saveload)
[ -n "$others" ] && echo "other saves in Save/Profile1 (the first in the list is loaded): $others"

# <mode> <file the run waits for> <game arguments...>
run() {
    mode=$1 want=$2
    shift 2
    rm -f "$logs/$want"
    if [ "$mode" = wine ]; then
        (cd "$game" && WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml=" "$wine" "$game/War3.exe" -window "$@" > "$out/wine.log" 2>&1 &)
        if [ $# -eq 0 ]; then
            sleep 25
            WINEDEBUG=-all "$wine" "$here/tests/wine/keys.exe" 6000 S L L
        fi
    else
        # The save where the map made it: -loadfile (no menu gone through).
        [ $# -eq 0 ] && set -- -loadfile "Save\\Profile1\\CustomSaves\\saveload\\wc3run-saveload.w3z"
        if [ "$mode" = ours ]; then r=1; else r=; fi
        if [ "$mode" = jass ]; then j=1; else j=0; fi
        WC3RUN_JASS=$j WC3RUN_REPLACE=$r WC3RUN_ACTIVE=1 "$bin" "$game/War3.exe" -window "$@" > "$out/$mode.log" 2>&1 &
        pid=$!
    fi
    i=0
    while [ ! -f "$logs/$want" ] && [ $i -lt 120 ]; do sleep 1; i=$((i + 1)); done
    sleep 2
    if [ "$mode" = wine ]; then
        pkill -f "War3.exe"
        pkill -f wineserver
        # The next run's Wine only when this one's has gone.
        j=0
        while pgrep -f "wineserver|War3.exe" > /dev/null && [ $j -lt 30 ]; do sleep 1; j=$((j + 1)); done
    else
        kill $pid 2>/dev/null
        wait $pid 2>/dev/null
    fi
    sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$logs/$want" 2>/dev/null
}

[ -f "$here/tests/wine/keys.exe" ] || "$here/tests/wine/build.sh" > /dev/null
modes="original ours jass"
[ -x "$wine" ] && [ -f "$here/tests/wine/keys.exe" ] && modes="$modes wine"
[ -n "$MODES" ] && modes=$MODES
made="$game/Save/Profile1/CustomSaves/saveload/wc3run-saveload.w3z"
for mode in $modes; do
    rm -f "$save" "$made"
    run $mode wc3run-saveload-saved.txt -loadfile "Maps\\Test\\saveload.w3x" > "$out/$mode-saved.txt"
    # The menu's list (Wine's) has only Save\Profile1's.
    [ $mode = wine ] && [ -f "$made" ] && cp "$made" "$save"
    run $mode wc3run-saveload-loaded.txt | grep -v '^random ' > "$out/$mode-loaded.txt"
    if [ ! -s "$out/$mode-saved.txt" ]; then
        echo "$mode: the map didn't get past its save"
    elif [ ! -s "$out/$mode-loaded.txt" ]; then
        echo "$mode: the save didn't load"
    else
        echo "$mode: saved and loaded ($(wc -l < "$out/$mode-saved.txt" | tr -d ' ') lines)"
    fi
done
rm -f "$save"
ref=wine
echo "$modes" | grep -q wine || ref=original
fail=0
for mode in $modes; do
    [ $mode = $ref ] && continue
    for f in saved loaded; do
        if diff "$out/$ref-$f.txt" "$out/$mode-$f.txt" > "$out/$mode-$f.diff"; then
            echo "$mode $f: the same as $ref's"
        else
            echo "$mode $f: DIFFERS from $ref's ($out/$mode-$f.diff)"
            fail=1
        fi
    done
done
exit $fail
