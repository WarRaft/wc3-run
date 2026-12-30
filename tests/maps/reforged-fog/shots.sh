#!/bin/sh
# Pictures of tests/maps/reforged-fog's ways, one a second, into a folder:
#   tests/maps/reforged-fog/shots.sh <the game's folder> <to>
# Build the map first (wc3 build --project tests/maps/reforged-fog).
game=$1 to=$2
here=$(cd "$(dirname "$0")/../../.." && pwd)
. "$here/tests/release.sh"
mkdir -p "$game/Maps/Test" "$to"
cp "$here/tests/maps/reforged-fog/build/reforged-fog.w3x" "$game/Maps/Test/"
to=$(cd "$to" && pwd)
script= i=0
while [ $i -lt 14 ]; do script="$script+$((i + 1))600ms:shot $to/fog-$i.bmp;"; i=$((i + 1)); done
WC3RUN_ACTIVE=1 RUST_LOG=${RUST_LOG:-wc3_run=info} WC3RUN_SCRIPT="$script" "$(release_of "$here")/wc3-run" "$game/War3.exe" -window -loadfile 'Maps\Test\reforged-fog.w3x' > "$to/fog.log" 2>&1 &
pid=$!
i=0
while kill -0 $pid 2>/dev/null && [ $i -lt 60 ] && [ ! -f "$to/fog-13.bmp" ]; do sleep 1; i=$((i + 1)); done
sleep 1
kill $pid 2>/dev/null
wait $pid 2>/dev/null
ls "$to" | grep -c 'fog-.*bmp'
