#!/bin/sh
# The screen's transitions (src/game/screen.rs): the map's script
# (tests/maps/transitions) checks what the natives return, saves, freezes
# the screen, takes the camera away beneath, brings the screen back by a
# red CircleIris, then by a Fade (a name that isn't there). Pictures each
# second in tests/maps/transitions/build (to look at: frozen, the cursor
# moves over it and leaves none of itself in it); the save loaded has the
# same red iris, as it was set before the save. From the loading screen to
# the game: a blue iris, asked for in the map's main (begun-*.bmp); with no
# key waited for, turned off there too (`made` has no step by `+`).
#   tests/maps/transitions.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
shots="$here/tests/maps/transitions/build"
log="$game/Logs/wc3run-transitions.txt"
mkdir -p "$game/Maps/Test"
cp "$shots/map.w3x" "$game/Maps/Test/transitions.w3x"
rm -f "$log" "$shots"/*.bmp
# <name> <from the second> <to> <-loadfile>
run() {
    script="7600ms:move 700 500;9000ms:move 1000 300"
    i=$2
    while [ "$i" -le "$3" ]; do script="$script;${i}300ms:shot $shots/$1-$i.bmp"; i=$((i + 1)); done
    play "$1" "$3" "$4"
}
# <name> <its last shot's> <-loadfile>, by $script
play() {
    WC3RUN_BACKGROUND=1 WC3RUN_SCRIPT="$script" "$release/wc3-run" "$game/War3.exe" -window -loadfile "$3" > /dev/null 2>&1 &
    pid=$!
    i=0
    while [ ! -f "$shots/$1-$2.bmp" ] && [ $i -lt 60 ]; do sleep 1; i=$((i + 1)); done
    sleep 1
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
}
# (By the game's first picture: `+`.)
script="1:move 700 500"
for i in 1 3 5 7 9 11 13 15 30; do script="$script;+${i}00ms:shot $shots/begun-$i.bmp"; done
play begun 30 'Maps\Test\transitions.w3x'
run made 7 19 'Maps\Test\transitions.w3x'
run loaded 5 18 'Save\Profile1\CustomSaves\transitions\wc3run-transitions.w3z'
sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$log"
/usr/bin/grep -q ', 0 failed' "$log" || exit 1
python3 - "$shots" <<'PY'
import glob, struct, sys
# How much of a picture is the iris's red (blue).
def red(name, blue=False):
    b = open(name, "rb").read()
    at, = struct.unpack("<I", b[10:14])
    n = struct.unpack("<H", b[28:30])[0] // 8
    px = range(at, len(b) - n, n * 997)
    return sum(b[i + 1] < 8 and (b[i + 2], b[i])[blue] > 247 and (b[i], b[i + 2])[blue] < 8 for i in px) / len(px)
bad = False
for run in ("made", "loaded"):
    most = max(map(red, glob.glob(f"{sys.argv[1]}/{run}-*.bmp")), default=0)
    bad |= most < 0.2
    print(f"{run}: the iris over {most:.0%} of the screen{' (NOT SEEN)' if most < 0.2 else ''}")
most = max((red(n, True) for n in glob.glob(f"{sys.argv[1]}/begun-*.bmp")), default=0)
print(f"from the loading screen: the iris over {most:.0%} of the screen{' (NOT SEEN)' if most < 0.2 else ''}")
# Its first picture still the loading screen, not the game's first (black).
b = open(f"{sys.argv[1]}/begun-1.bmp", "rb").read()
light = sum(b[len(b) // 2 - 3000:len(b) // 2 + 3000]) / 6000
print(f"its first picture: {light:.0f} light{' (THE GAME, not the loading screen)' if light < 30 else ''}")
sys.exit(bad or most < 0.2 or light < 30)
PY
