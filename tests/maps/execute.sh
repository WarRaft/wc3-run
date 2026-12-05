#!/bin/sh
# How the game runs ExecuteFunc (tests/maps/execute): a thread of its own,
# waiting where it's called from main, a trigger's action or a timer's
# callback. The map's lines (Logs\wc3run-execute.txt; the game's own
# Preload lines of its loading, paths, left out), by the game's VM
# (WC3RUN_JASS=0), then by ours when the map asks for it: the same.
#   tests/maps/execute.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
map="$here/tests/maps/execute/build/map.w3x"
lines() { "$here/tests/maps/run-map.sh" "$game" "$map" 'Logs\wc3run-execute.txt' | grep -v '\\'; }
theirs=$(WC3RUN_JASS=0 lines)
echo "the game's:"; echo "$theirs"
ours=$(WC3RUN_JASS=1 lines)
echo "ours:"; echo "$ours"
[ "$ours" = "$theirs" ] && echo "$ours" | grep -q '^done' && echo "the same" || { echo "NOT the same"; exit 1; }
