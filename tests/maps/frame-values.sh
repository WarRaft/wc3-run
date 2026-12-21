#!/bin/sh
# The frames' values and state (src/game/frame_values.rs): the map's
# script (tests/maps/frame-values) sets a slider, a popup menu, an edit
# box, status bars, frames disabled and half seen, reads them back and
# writes it with what its triggers were told
# (Logs\wc3run-frame-values-saved.txt); its save loaded, the same read,
# the values set not told again (...-loaded.txt).
#   tests/maps/frame-values.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
logs="$game/Logs"
mkdir -p "$game/Maps/Test"
cp "$here/tests/maps/frame-values/build/map.w3x" "$game/Maps/Test/frame-values.w3x"
run() {
    want=$1
    shift
    rm -f "$logs/$want"
    WC3RUN_ACTIVE=1 "$release/wc3-run" "$game/War3.exe" -window "$@" > /dev/null 2>&1 &
    pid=$!
    i=0
    while [ ! -f "$logs/$want" ] && [ $i -lt 90 ]; do sleep 1; i=$((i + 1)); done
    sleep 2
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
    sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$logs/$want" 2>/dev/null
}
saved=$(run wc3run-frame-values-saved.txt -loadfile 'Maps\Test\frame-values.w3x')
loaded=$(run wc3run-frame-values-loaded.txt -loadfile 'Save\Profile1\CustomSaves\frame-values\wc3run-frame-values.w3z')
echo "$saved"
[ -z "$saved" ] && { echo "saved: no output"; exit 1; }
# What was set in the map's start was told then, in the saved game alone.
[ "$(echo "$saved" | sed -n '/^button/,$p')" = "$loaded" ] && echo "loaded: the same" || { echo "loaded: DIFFERS:"; echo "$loaded"; exit 1; }
