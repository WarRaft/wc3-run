#!/bin/sh
# Saving and loading (tests/maps/saveload): the map run till it has saved
# itself and written what it has at 3 seconds (Logs\wc3run-saveload-saved.txt),
# then its save loaded and the same written again
# (Logs\wc3run-saveload-loaded.txt); the two must be the same. Then the
# same with Game.dll's own functions (WC3RUN_ORIGINAL=1).
#   tests/maps/saveload.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
bin=$here/target/release/wc3-run
mkdir -p "$game/Maps/Test"
cp "$here/tests/maps/saveload/build/map.w3x" "$game/Maps/Test/saveload.w3x"
save="Save\\Profile1\\CustomSaves\\saveload\\wc3run-saveload"
run() { # <args> <log>
    rm -f "$game/Logs/$2"
    WC3RUN_ACTIVE=1 "$bin" "$game/War3.exe" -window -loadfile "$1" > /dev/null 2>&1 &
    pid=$!
    i=0
    while [ ! -f "$game/Logs/$2" ] && [ $i -lt 90 ]; do sleep 1; i=$((i + 1)); done
    sleep 2
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
    sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$game/Logs/$2" 2>/dev/null
}
for mode in ours original; do
    if [ $mode = original ]; then export WC3RUN_ORIGINAL=1; else unset WC3RUN_ORIGINAL; fi
    run "Maps\\Test\\saveload.w3x" wc3run-saveload-saved.txt > /tmp/wc3run-saved.txt
    run "$save" wc3run-saveload-loaded.txt > /tmp/wc3run-loaded.txt
    if [ ! -s /tmp/wc3run-saved.txt ]; then
        echo "$mode: the map didn't get past its save"
    elif [ ! -s /tmp/wc3run-loaded.txt ]; then
        echo "$mode: the save didn't load"
    elif diff /tmp/wc3run-saved.txt /tmp/wc3run-loaded.txt; then
        echo "$mode: the same after loading ($(wc -l < /tmp/wc3run-saved.txt) lines)"
    fi
done
