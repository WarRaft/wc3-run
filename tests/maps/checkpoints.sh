#!/bin/sh
# SaveGameCheckpoint's files (src/game/reforged_world.rs), of the map
# tests/maps/reforged-world: three written, two kept, the oldest gone; saves
# that aren't checkpoints untouched, one of them changed after it was one; the
# last checkpoint loaded, its game goes on to the same lines.
#   tests/maps/checkpoints.sh <the game's folder>
# Build the map first (wc3 build --project tests/maps/reforged-world).
game=$1
map=reforged-world
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
out="$here/tests/maps/$map/build"
lines="$game/Logs/wc3run-$map.txt"
saves="$game/Save/Profile1/CustomSaves/$map"
mkdir -p "$game/Maps/Test" "$saves"
cp "$out/$map.w3x" "$game/Maps/Test/"
for f in $map.w3z $map-a.w3z $map-b.w3z $map-c.w3z checkpoints.txt; do rm -f "$saves/$f"; done
echo "the player's" > "$saves/theirs.w3z"
# (On the list, but not as it was written: another's by now.)
echo "changed" > "$saves/changed.w3z"
echo "3 100 changed.w3z" > "$saves/checkpoints.txt"
bad=0
run() {
    rm -f "$lines"
    WC3RUN_BACKGROUND=1 WC3RUN_ACTIVE=1 RUST_LOG=wc3_run=info "$release/wc3-run" "$game/War3.exe" -window -loadfile "$2" > "$out/$1.log" 2>&1 &
    pid=$!
    i=0
    while kill -0 $pid 2>/dev/null && [ $i -lt 60 ] && [ ! -s "$lines" ]; do sleep 1; i=$((i + 1)); done
    sleep 2
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
    sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$lines" > "$out/$1.txt" 2>/dev/null
    [ -s "$out/$1.txt" ] || { echo "$1: no lines"; bad=1; }
}
run checkpoints "Maps\\Test\\$map.w3x"
there() { [ -f "$saves/$1" ] || { echo "$1: not there"; bad=1; }; }
there $map-b.w3z; there $map-c.w3z; there $map.w3z; there theirs.w3z; there changed.w3z
[ -f "$saves/$map-a.w3z" ] && { echo "$map-a.w3z: still there"; bad=1; }
[ -f "$saves/../$map-d.w3z" ] && { echo "$map-d.w3z: written outside"; bad=1; }
[ "$(cat "$saves/checkpoints.txt" | cut -d' ' -f3 | tr '\n' ' ')" = "$map-b.w3z $map-c.w3z " ] || { echo "the list:"; cat "$saves/checkpoints.txt"; bad=1; }
run checkpoint-loaded "Save\\Profile1\\CustomSaves\\$map\\$map-c.w3z"
diff "$out/checkpoints.txt" "$out/checkpoint-loaded.txt" || { echo "loaded: NOT the same"; bad=1; }
rm -f "$saves/theirs.w3z" "$saves/changed.w3z"
grep -ahE "ERROR|panicked|SIGSEGV" "$out/checkpoints.log" "$out/checkpoint-loaded.log" && bad=1
[ $bad = 0 ] && echo "checkpoints: as they should be"
exit $bad
