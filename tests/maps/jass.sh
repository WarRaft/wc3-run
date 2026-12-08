#!/bin/sh
# The map's script run by wc3-run's JASS VM (tests/maps/jass), then by
# the game's (WC3RUN_JASS=0), then the map of its program alone (build
# jvm: war3map.jvm, no war3map.j) by ours: the three write the same lines
# to Logs\wc3run-jass.txt.
#   tests/maps/jass.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
map="$here/tests/maps/jass/build/map.w3x"
ours=$("$here/tests/maps/run-map.sh" "$game" "$map" 'Logs\wc3run-jass.txt')
echo "ours:"; echo "$ours"
theirs=$(WC3RUN_JASS=0 "$here/tests/maps/run-map.sh" "$game" "$map" 'Logs\wc3run-jass.txt')
echo "the game's:"; echo "$theirs"
jvm=$("$here/tests/maps/run-map.sh" "$game" "$here/tests/maps/jass/build/jvm.w3x" 'Logs\wc3run-jass.txt')
echo "its program alone:"; echo "$jvm"
[ "$ours" = "$theirs" ] && [ "$jvm" = "$theirs" ] && echo "$ours" | grep -q '^slept' && echo "the same" || { echo "NOT the same"; exit 1; }
