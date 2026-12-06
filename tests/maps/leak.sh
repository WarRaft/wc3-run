#!/bin/sh
# Locals' handles let go: a location's id, its local left set at a return,
# given again later on ours, not on the game's VM (WC3RUN_JASS=0) nor
# with its leak kept (WC3RUN_JASS_LEAK=1); a nulled local's on all three.
#   tests/maps/leak.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
map="$here/tests/maps/leak/build/map.w3x"
run() { "$here/tests/maps/run-map.sh" "$game" "$map" 'Logs\wc3run-leak.txt' | tr '\n' ' '; }
ours=$(run)
leak=$(WC3RUN_JASS_LEAK=1 run)
theirs=$(WC3RUN_JASS=0 run)
echo "ours: $ours"; echo "ours with the game's leak: $leak"; echo "the game's: $theirs"
[ "$ours" = "left set reused 1 nulled reused 1 " ] && [ "$leak" = "left set reused 0 nulled reused 1 " ] && [ "$theirs" = "$leak" ] && echo "as expected" || { echo "NOT as expected"; exit 1; }
