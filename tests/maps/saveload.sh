#!/bin/sh
# Saving and loading (tests/maps/saveload), checked against the game on
# Windows (the VM of tests/windows, `ssh wc3vm`). The map saves itself and writes its state at 3 s
# (Logs\wc3run-saveload-saved.txt); the save loaded (wc3-run: `-loadfile`
# of it where the map made it, Save\Profile1\CustomSaves\saveload\,
# src/game/load_save.rs; on Windows, the game itself not loading a save
# so: copied to Save\Profile1 and from the menu, S, L, L: Single Player,
# Load Saved Game, Load Game, its first save; tests/windows/keys.sh), the
# same 3 s write it again (...-loaded.txt). Run with Game.dll's own
# functions, with ours (WC3RUN_REPLACE=1), with our JASS VM
# (WC3RUN_JASS=1), and on Windows (when `ssh wc3vm` answers): each file
# the same in all, the random numbers after a load aside (the game draws a
# new seed when it loads: on Windows too, a run's differ from the next's).
#   [MODES="original jass windows"] tests/maps/saveload.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
bin=$release/wc3-run
ssh="ssh -n -o BatchMode=yes -o LogLevel=ERROR -o ConnectTimeout=5 wc3vm"
vm='C:\Games\WC3'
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
    if [ "$mode" = windows ]; then
        $ssh "del $vm\\Logs\\$want 2>nul & schtasks /create /tn wc3 /tr \"C:\\Games\\run.cmd $*\" /sc once /st 00:00 /it /f >nul 2>&1 & schtasks /run /tn wc3 >nul"
        if [ $# -eq 0 ]; then
            sleep 25
            "$here/tests/windows/keys.sh" 6000 S L L
        fi
        i=0
        until $ssh "if exist $vm\\Logs\\$want echo y" | grep -q y || [ $i -ge 120 ]; do sleep 1; i=$((i + 1)); done
        sleep 2
        $ssh 'taskkill /im war3.exe /f >nul 2>&1'
        j=0
        while $ssh 'tasklist | findstr /i war3.exe' > /dev/null && [ $j -lt 30 ]; do sleep 1; j=$((j + 1)); done
        scp -q -o BatchMode=yes -o LogLevel=ERROR "wc3vm:C:/Games/WC3/Logs/$want" "$out/windows-$want" 2>/dev/null
        sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$out/windows-$want" 2>/dev/null
        return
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
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
    sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$logs/$want" 2>/dev/null
}

modes="original ours jass"
$ssh 'exit' 2>/dev/null && modes="$modes windows"
[ -n "$MODES" ] && modes=$MODES
made="$game/Save/Profile1/CustomSaves/saveload/wc3run-saveload.w3z"
if echo "$modes" | grep -q windows; then
    $ssh "mkdir $vm\\Maps\\Test 2>nul"
    scp -q -o BatchMode=yes -o LogLevel=ERROR "$here/tests/maps/saveload/build/map.w3x" wc3vm:C:/Games/WC3/Maps/Test/saveload.w3x
    vmothers=$($ssh "dir /b $vm\\Save\\Profile1\\*.w3z 2>nul" | grep -v wc3run-saveload)
    [ -n "$vmothers" ] && echo "other saves in the VM's Save/Profile1 (the first in the list is loaded): $vmothers"
fi
for mode in $modes; do
    rm -f "$save" "$made"
    [ $mode = windows ] && $ssh "del $vm\\Save\\Profile1\\wc3run-saveload.w3z $vm\\Save\\Profile1\\CustomSaves\\saveload\\wc3run-saveload.w3z 2>nul"
    if [ $mode = windows ]; then
        run $mode wc3run-saveload-saved.txt "Maps\\Test\\saveload.w3x" > "$out/$mode-saved.txt"
        # The menu's list has only Save\Profile1's.
        $ssh "copy /y $vm\\Save\\Profile1\\CustomSaves\\saveload\\wc3run-saveload.w3z $vm\\Save\\Profile1\\ >nul"
    else
        run $mode wc3run-saveload-saved.txt -loadfile "Maps\\Test\\saveload.w3x" > "$out/$mode-saved.txt"
    fi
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
ref=windows
echo "$modes" | grep -q windows || ref=original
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
