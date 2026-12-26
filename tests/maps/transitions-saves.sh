#!/bin/sh
# The screen's transitions in saves and in a replay
# (tests/maps/transitions-saves: what it does when). The map played to its
# end (its replay written), saved with the screen frozen and in the middle
# of a transition; the replay played by a window of another size, where the
# transition of one player's alone isn't made: each turn's checksum the
# same; then each save loaded, and the one a loaded game made. A loaded
# game's screen isn't frozen, and its first transition is as set before
# the save (the red iris). Pictures in build/, to look at.
#   tests/maps/transitions-saves.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
shots="$here/tests/maps/transitions-saves/build"
saves="$game/Save/Profile1/CustomSaves/transitions-saves"
last="$game/Replay/LastReplay.w3g"
mkdir -p "$game/Maps/Test"
cp "$shots/map.w3x" "$game/Maps/Test/transitions-saves.w3x"
rm -f "$saves"/*.w3z "$shots"/*.bmp "$shots"/*.log "$game/Replay/transitions.w3g"
[ -f "$last" ] && mv "$last" "$shots/LastReplay.was"
# <name> <seconds at most> <picture from> <to> <file awaited, or -> <-loadfile> [VAR=..]
run() {
    name=$1 most=$2 i=$3 to=$4 want=$5 file=$6
    shift 6
    script=
    while [ "$i" -le "$to" ]; do script="$script;${i}000ms:shot $shots/$name-$i.bmp"; i=$((i + 1)); done
    env WC3RUN_BACKGROUND=1 WC3RUN_ACTIVE=1 WC3RUN_DESYNC=1 RUST_LOG=wc3_run=info WC3RUN_SCRIPT="${script#;}" "$@" "$release/wc3-run" "$game/War3.exe" -window -loadfile "$file" > "$shots/$name.log" 2>&1 &
    pid=$!
    i=0
    while kill -0 $pid 2>/dev/null && [ $i -lt "$most" ] && ! { [ "$want" != - ] && [ -s "$want" ]; }; do sleep 1; i=$((i + 1)); done
    sleep 2
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
}
run played 45 8 24 "$last" 'Maps\Test\transitions-saves.w3x' WC3RUN_SIZE=1200x900
if [ -s "$last" ]; then mv "$last" "$game/Replay/transitions.w3g"; else echo "no replay written"; fi
[ -f "$shots/LastReplay.was" ] && mv "$shots/LastReplay.was" "$last"
run replay 38 8 30 - 'Replay\transitions.w3g' WC3RUN_SIZE=800x600
run saving 25 1 0 "$saves/midway.w3z" 'Maps\Test\transitions-saves.w3x' WC3RUN_SIZE=640x480
for s in frozen midway again; do
    run $s 18 5 16 - "Save\\Profile1\\CustomSaves\\transitions-saves\\$s.w3z" WC3RUN_SIZE=800x600
done
bad=0
grep -ahE "ERROR|panicked" "$shots"/*.log && bad=1
grep -a "desync check" "$shots/replay.log" | tail -1 | grep -E " [1-9][0-9]* turns the same, 0 different|: [1-9][0-9]* turns the same$" || { echo "replay: not the same (see build/replay.log)"; bad=1; }
grep -aq "turn .* differs" "$shots/replay.log" && bad=1
python3 - "$shots" <<'PY' || bad=1
import glob, struct, sys
# How much of a picture is a colour (blue, green, red).
def share(name, want):
    b = open(name, "rb").read()
    at, = struct.unpack("<I", b[10:14])
    n = struct.unpack("<H", b[28:30])[0] // 8
    px = range(at, len(b) - n, n * 997)
    return sum(all(abs(b[i + k] - want[k]) < 8 for k in range(3)) for i in px) / len(px)
bad = False
for run in ("played", "replay", "frozen", "midway", "again"):
    most = max((share(f, (0, 0, 255)) for f in glob.glob(f"{sys.argv[1]}/{run}-*.bmp")), default=0)
    bad |= most < 0.2
    print(f"{run}: the iris over {most:.0%} of the screen{' (NOT SEEN)' if most < 0.2 else ''}")
sys.exit(bad)
PY
exit $bad
