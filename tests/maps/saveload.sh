#!/bin/sh
# Saving and loading (tests/maps/saveload): the map saves itself, writes
# its state at 3 s (Logs\wc3run-saveload-saved.txt), loads its save
# (LoadGame), and the same 3 s write the same again
# (Logs\wc3run-saveload-loaded.txt); the two must be the same. With
# Game.dll's own functions, then with ours (WC3RUN_REPLACE=1).
#   tests/maps/saveload.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
bin=$here/target/release/wc3-run
mkdir -p "$game/Maps/Test"
cp "$here/tests/maps/saveload/build/map.w3x" "$game/Maps/Test/saveload.w3x"
out=$(mktemp -d)
for mode in original ours; do
    if [ $mode = original ]; then unset WC3RUN_REPLACE; else export WC3RUN_REPLACE=1; fi
    rm -f "$game/Logs/wc3run-saveload-saved.txt" "$game/Logs/wc3run-saveload-loaded.txt"
    WC3RUN_ACTIVE=1 "$bin" "$game/War3.exe" -window -loadfile "Maps\\Test\\saveload.w3x" > "$out/$mode.log" 2>&1 &
    pid=$!
    i=0
    while [ ! -f "$game/Logs/wc3run-saveload-loaded.txt" ] && [ $i -lt 120 ]; do sleep 1; i=$((i + 1)); done
    sleep 2
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
    for f in saved loaded; do
        sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$game/Logs/wc3run-saveload-$f.txt" > "$out/$mode-$f.txt" 2>/dev/null
    done
    if [ ! -s "$out/$mode-saved.txt" ]; then
        echo "$mode: the map didn't get past its save"
    elif [ ! -s "$out/$mode-loaded.txt" ]; then
        echo "$mode: the save didn't load (log: $out/$mode.log)"
    elif diff "$out/$mode-saved.txt" "$out/$mode-loaded.txt"; then
        echo "$mode: the same after loading ($(wc -l < "$out/$mode-saved.txt" | tr -d ' ') lines)"
    else
        echo "$mode: DIFFERS after loading"
    fi
done
if [ -s "$out/original-saved.txt" ] && [ -s "$out/ours-saved.txt" ]; then
    diff -q "$out/original-saved.txt" "$out/ours-saved.txt" > /dev/null && echo "ours the same as the original's" || echo "ours DIFFERS from the original's"
fi
