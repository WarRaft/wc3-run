#!/bin/sh
# The UI's frames (src/game/frames.rs): the map's script
# (tests/maps/frames) finds origin frames and one by name, sizes a
# command button and places the portrait, sets texts (read back), a
# backdrop's texture and a sprite's model, holds (FrameHold) the
# selected unit's name, a command button, the damage icon's picture and
# the armor icon's place and a command button's icon against the game,
# reads its TOC (map/UI/Made.toc) and makes its own frames of the FDF
# (a backdrop with a text, a simple frame; one destroyed), puts frames
# under others and reads parents, children and names,
# saves at 1 s and writes what it
# finds at 3 s (Logs\wc3run-frames-saved.txt); its save loaded
# (-loadfile), the same written again (...-loaded.txt): the frames as the
# script left them, ours put on the game's new UI.
#   tests/maps/frames.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
logs="$game/Logs"
mkdir -p "$game/Maps/Test"
cp "$here/tests/maps/frames/build/map.w3x" "$game/Maps/Test/frames.w3x"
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
saved=$(run wc3run-frames-saved.txt -loadfile 'Maps\Test\frames.w3x')
loaded=$(run wc3run-frames-loaded.txt -loadfile 'Save\Profile1\CustomSaves\frames\wc3run-frames.w3z')
echo "$saved"
[ -z "$saved" ] && { echo "saved: no output"; exit 1; }
[ "$saved" = "$loaded" ] && echo "loaded: the same" || { echo "loaded: DIFFERS:"; echo "$loaded"; exit 1; }
