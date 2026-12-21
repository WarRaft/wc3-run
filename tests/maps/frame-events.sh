#!/bin/sh
# The frames' events (src/game/frame_events.rs): the map's script
# (tests/maps/frame-events) makes a button, a check box, a slider, an
# edit box, a simple button, registers their events, clicks them
# (BlzFrameClick) and writes what its triggers were told
# (Logs\wc3run-frame-events-saved.txt); its save loaded, clicked again,
# the same (...-loaded.txt). The mouse's own (over, away, released, the
# wheel, the slider, the typing): by hand, WC3RUN_SCRIPT's.
#   tests/maps/frame-events.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
logs="$game/Logs"
mkdir -p "$game/Maps/Test"
cp "$here/tests/maps/frame-events/build/map.w3x" "$game/Maps/Test/frame-events.w3x"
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
saved=$(run wc3run-frame-events-saved.txt -loadfile 'Maps\Test\frame-events.w3x')
loaded=$(run wc3run-frame-events-loaded.txt -loadfile 'Save\Profile1\CustomSaves\frame-events\wc3run-frame-events.w3z')
echo "$saved"
[ -z "$saved" ] && { echo "saved: no output"; exit 1; }
[ "$saved" = "$loaded" ] && echo "loaded: the same" || { echo "loaded: DIFFERS:"; echo "$loaded"; exit 1; }
