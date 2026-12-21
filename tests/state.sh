#!/bin/sh
# The state a map's script leaves in the game (WC3RUN_STATE): its main
# and then <seconds> of the game's time (default 0), written as JSON
# (jass-state's State, wc3-mcp's jass_state `recorded`/`with_recorded`).
# The game runs in the background; it ends itself once it's written.
#   tests/state.sh <the game's folder> <map: a path, or the game's own Maps\...> <out.json> [seconds]
game=$1 map=$2 out=$3 seconds=${4:-0}
here=$(cd "$(dirname "$0")/.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
case $out in /*) ;; *) out="$PWD/$out" ;; esac
case $map in /*|*\\*) ;; *) map="$PWD/$map" ;; esac
rm -f "$out"
cd "$game" || exit 1
WC3RUN_BACKGROUND=1 WC3RUN_JASS=1 WC3RUN_STATE="$out" WC3RUN_STATE_SECONDS="$seconds" \
    "$release/wc3-run" "$game/War3.exe" -window -loadfile "$map" > "$out.log" 2>&1 &
pid=$!
# Loading and <seconds>: two minutes more at most.
limit=$(python3 -I -c "import sys; print(int(float(sys.argv[1])) + 120)" "$seconds")
i=0
while kill -0 $pid 2>/dev/null && [ $i -lt "$limit" ]; do sleep 1; i=$((i + 1)); done
kill $pid 2>/dev/null
wait $pid 2>/dev/null
if [ -f "$out" ]; then
    grep -o 'jass: the state.*' "$out.log"
    rm -f "$out.log"
else
    echo "no state written (the log: $out.log)"
    grep -i 'jass' "$out.log" | tail -5
    exit 1
fi
