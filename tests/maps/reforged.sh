#!/bin/sh
# Reforged's natives (docs/reforged-api.md). The same code run on ours
# (tests/maps/reforged, a jvm map) and on UjAPI's original DLL in the
# emulator (tests/maps/reforged/ujapi): the lines side by side. Then ours
# again: the game's replay (its lines, each turn's checksum) and the save the
# map made of itself, loaded (its lines). A difference from UjAPI is looked
# at, not an error by itself; the replay's and the save's are.
# Where UjAPI's lines are at hand (ujapi/lines.txt: what it gives only by its
# own launcher, on Windows), they're taken in place of its run.
# Another map of the same make by MAP=reforged-units ... (its lines in
# Logs\wc3run-<map>.txt, its save <map>.w3z).
# A map with a file `keys` has the player's: a step of WC3RUN_SCRIPT a line,
# pressed in every run but the replay's, in a window of 1024x768 pixels (the
# virtual machines' too, tests/vm-maps.sh: what the mouse is on is by its size;
# SIZE=512x384 points, a Retina screen's).
# OTHER=<another build's wc3-run>: the replay by it too, the same lines and
# turns: the release's kind (`--features native`) and the plain one.
#   [MAP=<map>] tests/maps/reforged.sh <the game's folder> [<UjAPI.dll>]
# Build both maps first (wc3 build --project ...).
# One at a time: the computer busy, a sleep across the save may be lost
# (docs/saves.md).
game=$1
map=${MAP:-reforged}
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
ujapi=${2:-$here/../ujapi-test/release/$(cat "$here/../ujapi-test/release/current")/UjAPIFiles/UjAPI.dll}
out="$here/tests/maps/$map/build"
lines="$game/Logs/wc3run-$map.txt"
last="$game/Replay/LastReplay.w3g"
replay="$game/Replay/wc3run-$map.w3g"
saves="$game/Save/Profile1/CustomSaves/$map"
mkdir -p "$game/Maps/Test"
cp "$out/$map.w3x" "$out/$map-ujapi.w3x" "$game/Maps/Test/"
rm -f "$out"/*.txt "$out"/*.log "$replay" "$saves/$map.w3z"
[ -f "$last" ] && mv "$last" "$out/LastReplay.was"
keys=
[ -f "$here/tests/maps/$map/keys" ] && keys=$(grep -v '^#' "$here/tests/maps/$map/keys" | tr '\n' ';')
# <name> <-loadfile> <file awaited after the lines, or -> [VAR=..]
run() {
    name=$1 file=$2 want=$3
    shift 3
    rm -f "$lines"
    [ -n "$keys" ] && [ "$name" != replayed ] && [ "$name" != other ] && set -- "$@" WC3RUN_SIZE="${SIZE:-512x384}" WC3RUN_SCRIPT="$keys"
    env WC3RUN_BACKGROUND=1 WC3RUN_ACTIVE=1 WC3RUN_DESYNC=1 RUST_LOG=wc3_run=info "$@" "${binary:-$release/wc3-run}" "$game/War3.exe" -window -loadfile "$file" > "$out/$name.log" 2>&1 &
    pid=$!
    i=0
    while kill -0 $pid 2>/dev/null && [ $i -lt 60 ] && ! { [ -s "$lines" ] && { [ "$want" = - ] || [ -s "$want" ]; }; }; do sleep 1; i=$((i + 1)); done
    # (A replay to its end: its turns checked.)
    case $name in replayed | other) sleep 10 ;; esac
    sleep 2
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
    # (Bytes: a string cut inside a character isn't UTF-8.)
    LC_ALL=C sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$lines" > "$out/$name.txt" 2>/dev/null || echo "$name: no lines"
}
run ours "Maps\\Test\\$map.w3x" "$last"
if [ -s "$last" ]; then mv "$last" "$replay"; else echo "no replay written"; fi
[ -s "$saves/$map.w3z" ] || echo "no save written"
run replayed "Replay\\wc3run-$map.w3g" -
[ -n "$OTHER" ] && binary=$OTHER run other "Replay\\wc3run-$map.w3g" -
binary=
run loaded "Save\\Profile1\\CustomSaves\\$map\\$map.w3z" -
if [ -f "$out/../ujapi/lines.txt" ]; then cp "$out/../ujapi/lines.txt" "$out/ujapi.txt"; else run ujapi "Maps\\Test\\$map-ujapi.w3x" - WC3RUN_MODS="$ujapi"; fi
[ -f "$out/LastReplay.was" ] && mv "$out/LastReplay.was" "$last"
bad=0
cat "$out/ours.txt"
[ -s "$out/ours.txt" ] || bad=1
# (A fall after the lines are written, at the game's end, too.)
for s in ours replayed loaded ${OTHER:+other}; do
    if grep -a -m1 -E 'wc3-run: (SIG|EXCEPTION)|panicked at' "$out/$s.log"; then echo "$s: fell"; bad=1; fi
done
for s in replayed loaded ${OTHER:+other}; do
    if diff "$out/ours.txt" "$out/$s.txt" > "$out/$s.diff"; then echo "$s: the same lines"; else echo "$s: NOT the same"; cat "$out/$s.diff"; bad=1; fi
done
for s in replayed ${OTHER:+other}; do
    grep -a "desync check" "$out/$s.log" | tail -1 | grep -E " [1-9][0-9]* turns the same, 0 different|: [1-9][0-9]* turns the same$" || { echo "the replay's turns: not the same (see its build/$s.log)"; bad=1; }
done
grep -ahE "ERROR|panicked|turn .* differs" "$out"/ours.log "$out"/replayed.log "$out"/loaded.log && bad=1
echo "== ours (<) and UjAPI's (>)"
diff "$out/ours.txt" "$out/ujapi.txt" && echo "the same"
exit $bad
