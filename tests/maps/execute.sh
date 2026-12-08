#!/bin/sh
# How the game runs ExecuteFunc (tests/maps/execute): a thread of its own,
# waiting where it's called from main, a trigger's action or a timer's
# callback. The map's lines (Logs\wc3run-execute.txt; the game's own
# Preload lines of its loading, paths, left out), by the game's VM
# (WC3RUN_JASS=0), then by ours, then the map of its program alone (build
# jvm: war3map.jvm, no war3map.j) by ours: the same.
#   tests/maps/execute.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
map="$here/tests/maps/execute/build/map.w3x"
lines() { "$here/tests/maps/run-map.sh" "$game" "${1:-$map}" 'Logs\wc3run-execute.txt' | grep -v '\\'; }
theirs=$(WC3RUN_JASS=0 lines)
echo "the game's:"; echo "$theirs"
ours=$(WC3RUN_JASS=1 lines)
echo "ours:"; echo "$ours"
jvm=$(WC3RUN_JASS=1 lines "$here/tests/maps/execute/build/jvm.w3x")
echo "its program alone:"; echo "$jvm"
[ "$ours" = "$theirs" ] && [ "$jvm" = "$theirs" ] && echo "$ours" | grep -q '^done' && echo "the same" || { echo "NOT the same"; exit 1; }
