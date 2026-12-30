#!/bin/sh
# The map built, host/war3map.j put in beside its program (war3map.jvm, what's
# run): wc3-host reads the players' slots in a map's script.
#   [WC3=<wc3>] tests/maps/reforged-camera-net/build.sh
here=$(cd "$(dirname "$0")" && pwd)
wc3=${WC3:-wc3}
"$wc3" build --project "$here" || exit 1
printf '{"path":"%s","name":"war3map.j","file":"%s"}' "$here/build/map.w3x" "$here/host/war3map.j" | "$wc3" tool mpq_add
