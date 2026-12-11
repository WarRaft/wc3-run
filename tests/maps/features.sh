#!/bin/sh
# Features (WC3RUN_FEATURES=wc3run,replacements; never a map's): the
# map's script (tests/maps/features) calls WC3RunVersion (1 when the
# feature is the game's) and a few math natives (the replacements on).
#   tests/maps/features.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
out=$(WC3RUN_FEATURES=wc3run,replacements "$here/tests/maps/run-map.sh" "$game" "$here/tests/maps/features/build/map.w3x" 'Logs\wc3run-features.txt')
echo "$out"
echo "$out" | grep -q '^version \[1\]$' && echo "the map's features: on" || { echo "the map's features: NOT on"; exit 1; }
