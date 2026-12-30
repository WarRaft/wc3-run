#!/bin/sh
# Runs a map in the game till it writes its Preload file (or a minute
# goes by: its script didn't load), the file's lines on stdout.
#   tests/maps/run-map.sh <the game's folder> <map.w3x> <Logs\name.txt>
game=$1 map=$2 log=$3
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
name=$(basename "$map")
mkdir -p "$game/Maps/Test"
cp "$map" "$game/Maps/Test/$name"
logfile="$game/$(printf '%s' "$log" | tr '\\' /)"
rm -f "$logfile"
WC3RUN_BACKGROUND=${WC3RUN_BACKGROUND:-1} WC3RUN_ACTIVE=1 "$release/wc3-run" "$game/War3.exe" -window -loadfile "Maps\\Test\\$name" > /dev/null 2>&1 &
pid=$!
i=0
while [ ! -f "$logfile" ] && [ $i -lt 60 ]; do sleep 1; i=$((i + 1)); done
sleep 2
# A picture asked for: till it's there.
i=0
while [ -n "$WC3RUN_SHOT" ] && [ ! -f "$WC3RUN_SHOT" ] && [ $i -lt 60 ]; do sleep 1; i=$((i + 1)); done
kill $pid 2>/dev/null
wait $pid 2>/dev/null
if [ -f "$logfile" ]; then
    sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$logfile"
else
    echo "no output: the script didn't run"
fi
