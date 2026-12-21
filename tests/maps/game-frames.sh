#!/bin/sh
# The game's own frames as the script finds them (tests/maps/game-frames):
# the tree under the GameUI and ConsoleUI, what BlzFrameGet... says of
# each, in its initialization, at its start and with nothing, a footman, a hero, a building
# picked: each into <out>/<init|start|none|unit|hero|building>.txt.
#   tests/maps/game-frames.sh <the game's folder> <out>
game=$1
out=$2
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
logs="$game/Logs"
mkdir -p "$game/Maps/Test" "$out"
cp "$here/tests/maps/game-frames/build/map.w3x" "$game/Maps/Test/game-frames.w3x"
rm -f "$logs"/wc3run-game-frames-*.txt
WC3RUN_ACTIVE=1 "$release/wc3-run" "$game/War3.exe" -window -loadfile 'Maps\Test\game-frames.w3x' > "$out/log.txt" 2>&1 &
pid=$!
i=0
while [ ! -f "$logs/wc3run-game-frames-building.txt" ] && [ $i -lt 90 ]; do sleep 1; i=$((i + 1)); done
sleep 2
kill $pid 2>/dev/null
wait $pid 2>/dev/null
for t in init start none unit hero building; do
    sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$logs/wc3run-game-frames-$t.txt" > "$out/$t.txt" || exit 1
    echo "$t: $(wc -l < "$out/$t.txt") frames"
done
