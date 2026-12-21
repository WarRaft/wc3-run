#!/bin/sh
# How the game's VM compares booleans (tests/maps/booleans): the built
# map's lines against expected.txt (what Game.dll 1.26a gave on Windows),
# then each of variants.txt put in place of `risky`'s `false`, its value
# against the game's. jass-rs's `boolean-compare` (a boolean against
# true, false, null written as itself or `not` it) rests on these.
#   tests/maps/booleans.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
map=$here/tests/maps/booleans/build/map.w3x
bin=$release/wc3-run
tmp=$(mktemp -d)
tab=$(printf '\t')
"$here/tests/maps/run-map.sh" "$game" "$map" 'Logs\wc3run-booleans.txt' > "$tmp/all.txt"
if diff "$here/tests/maps/booleans/expected.txt" "$tmp/all.txt" > "$tmp/all.diff"; then echo "the map: the same"; else echo "the map: DIFFERS ($tmp/all.diff)"; fi
grep -v '^#' "$here/tests/maps/booleans/variants.txt" | while IFS="$tab" read -r expr want; do
    "$bin" map-script "$map" "local boolean risky = false" "local boolean risky = $expr" "$tmp/b.w3x" || exit 1
    got=$("$here/tests/maps/run-map.sh" "$game" "$tmp/b.w3x" 'Logs\wc3run-booleans.txt' | sed -n 's/^risky \[\(.*\)\]$/\1/p')
    [ -z "$got" ] && got=refused
    if [ "$got" = "$want" ]; then mark=ok; else mark=DIFFERS; fi
    printf '%-28s game %-8s written %-8s %s\n' "$expr" "$got" "$want" "$mark"
done
