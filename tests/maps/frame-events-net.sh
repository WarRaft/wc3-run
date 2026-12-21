#!/bin/sh
# The frames' events in a game of two (src/game/frame_events.rs): two
# games on this machine join wc3-host's (../wc3-host, built) with no
# menu; each player clicks their own frames and one both do (the map's
# script, tests/maps/frame-events-net). Both games must be told the same
# in the same order, and stay in step (the host compares each turn's
# checksums).
#   tests/maps/frame-events-net.sh <the game's folder> [a folder with common.j, blizzard.j]
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
host="$(release_of "$here/../wc3-host")/wc3-host"
scripts=${2:-$here/../website-rs/target/run/game}
logs="$game/Logs"
map="$here/tests/maps/frame-events-net/build/map.w3x"
named="$game/Maps/Download/frame-events-net.w3x"
mkdir -p "$game/Maps/Download"
cp "$map" "$named"
rm -f "$logs"/wc3run-frame-events-net-*.txt
said=$(mktemp)
WC3HOST_AUTOSTART=2 WC3HOST_UDP_PORTS=6112,6114 "$host" "$named" "$scripts" > "$said" 2>&1 &
pids=$!
start() {
    RUST_LOG=${RUST_LOG:-wc3_run=info} WC3RUN_ACTIVE=1 WC3RUN_JOIN=$1 WC3RUN_UDP_PORT=$2 WC3RUN_SCRIPT=$3 \
        "$release/wc3-run" "$game/War3.exe" -window > "$logs/wc3run-frame-events-net-$1.log" 2>&1 &
    pids="$pids $!"
}
start One 6112 "$SCRIPT1"
start Two 6114 "$SCRIPT2"
i=0
while [ $i -lt 90 ]; do
    [ -f "$logs/wc3run-frame-events-net-0.txt" ] && [ -f "$logs/wc3run-frame-events-net-1.txt" ] && break
    sleep 1
    i=$((i + 1))
done
sleep 4
kill $pids 2>/dev/null
wait $pids 2>/dev/null
told() { sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$logs/wc3run-frame-events-net-$1.txt" 2>/dev/null; }
first=$(told 0)
second=$(told 1)
desyncs=$(sed -n 's/.*desyncs: \([0-9]*\).*/\1/p' "$said" | tail -1)
rm -f "$said" "$named"
echo "$first"
[ -z "$first" ] && { echo "no output"; exit 1; }
[ "$desyncs" = 0 ] || echo "DESYNC: $desyncs turns"
[ "$first" = "$second" ] || { echo "the second player's DIFFERS:"; echo "$second"; exit 1; }
[ "$desyncs" = 0 ] || exit 1
echo "both the same, in step"
