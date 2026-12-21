#!/bin/sh
# A test map run twice, Game.dll's own functions (WC3RUN_ORIGINAL=1) and
# ours: the lines it writes (Preload's file) must be the same.
#   tests/maps/compare.sh <the game's folder> <map.w3x> <Logs\name.txt>
# The map is built first (wc3's project_build of tests/maps/<name>); it's
# copied to the game's Maps\Test.
set -e
game=$1 map=$2 log=$3
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
bin=$release/wc3-run
name=$(basename "$map")
mkdir -p "$game/Maps/Test"
cp "$map" "$game/Maps/Test/$name"
out=$(mktemp -d)
logfile="$game/$(printf '%s' "$log" | tr '\\' /)"
for mode in original ours; do
    rm -f "$logfile"
    if [ $mode = original ]; then o=; else o=1; fi
    WC3RUN_REPLACE=$o WC3RUN_ACTIVE=1 "$bin" "$game/War3.exe" -window -loadfile "Maps\\Test\\$name" > "$out/$mode.log" 2>&1 &
    pid=$!
    i=0
    while [ ! -f "$logfile" ] && [ $i -lt 120 ]; do sleep 1; i=$((i + 1)); done
    sleep 3
    kill $pid 2>/dev/null || true
    # PreloadEnd's argument is the time it took.
    grep -v PreloadEnd "$logfile" > "$out/$mode.txt"
done
if diff "$out/original.txt" "$out/ours.txt"; then
    echo "the same: $(grep -c Preload "$out/ours.txt") lines"
else
    exit 1
fi
