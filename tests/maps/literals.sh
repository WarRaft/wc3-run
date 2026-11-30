#!/bin/sh
# The literals the game reads one way or refuses (tests/maps/literals/
# variants.txt): each put in the built test map's war3map.j in place of
# `risky`'s 0, the map run, what it gives compared with what the game gave
# when the line was written. (The editor's lexer, jass-rs and parser-rs,
# has the same cases in its tests.)
#   tests/maps/literals.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
map=$here/tests/maps/literals/build/map.w3x
tmp=$(mktemp -d)
tab=$(printf '\t')
grep -v '^#' "$here/tests/maps/literals/variants.txt" | while IFS="$tab" read -r literal want; do
    "$here/target/release/wc3-run" map-script "$map" "local integer risky = 0" "local integer risky = $literal" "$tmp/lit.w3x" || exit 1
    got=$("$here/tests/maps/run-map.sh" "$game" "$tmp/lit.w3x" 'Logs\wc3run-literals.txt' | sed -n 's/^risky \[\(.*\)\]$/\1/p')
    [ -z "$got" ] && got=refused
    if [ "$got" = "$want" ]; then mark=ok; else mark=DIFFERS; fi
    printf '%-24s game %-12s written %-12s %s\n' "$literal" "$got" "$want" "$mark"
done
