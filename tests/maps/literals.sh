#!/bin/sh
# What the game reads one way or refuses (tests/maps/literals/
# variants.txt): each put in the built test map's war3map.j in place of
# `risky`'s `= 0` (`<CR>` a carriage return, `<LF>` a line feed), the map
# run, what it gives compared with what the game gave when the line was
# written; then the whole script with lone carriage returns for its line
# feeds. (The editor's lexer, jass-rs and parser-rs, has the same cases in
# its tests.)
#   tests/maps/literals.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
map=$here/tests/maps/literals/build/map.w3x
bin=$release/wc3-run
tmp=$(mktemp -d)
tab=$(printf '\t')
report() {
    got=$("$here/tests/maps/run-map.sh" "$game" "$tmp/lit.w3x" 'Logs\wc3run-literals.txt' | sed -n 's/^risky \[\(.*\)\]$/\1/p')
    [ -z "$got" ] && got=refused
    if [ "$got" = "$2" ]; then mark=ok; else mark=DIFFERS; fi
    printf '%-40s game %-12s written %-12s %s\n' "$1" "$got" "$2" "$mark"
}
grep -v '^#' "$here/tests/maps/literals/variants.txt" | while IFS="$tab" read -r literal want; do
    "$bin" map-script "$map" "local integer risky = 0" "local integer risky = $literal" "$tmp/lit.w3x" || exit 1
    report "$literal" "$want"
done
"$bin" map-script "$map" "<LF>" "<CR>" "$tmp/lit.w3x" all && report "(every line feed a carriage return)" 0
