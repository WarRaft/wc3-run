#!/bin/sh
# A replay played in wc3-run, every replacement on, checked turn by turn:
#   [SHADOW=1] check.sh <game folder> <replay.w3g>
# Out of sight (WC3RUN_BACKGROUND=0 shows it). Prints the last desync line
# (and shadow's: each call of a pure one compared too); exits 1 on a
# difference. Its map must be where the replay says, else no turn comes:
# given up after 5 minutes and a second a turn.
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
log=$(mktemp)
mkdir -p "$game/Replay"
cp "$2" "$game/Replay/wc3run-check-$$.w3g"
turns=$("$release/wc3-run" replay "$2" 2>/dev/null | head -1 | sed -n 's/.* \([0-9]*\) turns,.*/\1/p')
[ -n "$SHADOW" ] && export WC3RUN_SHADOW=1
WC3RUN_BACKGROUND=${WC3RUN_BACKGROUND:-1} WC3RUN_REPLACE=1 WC3RUN_DESYNC=1 WC3RUN_SIZE=400x300 WC3RUN_ACTIVE=1 \
    "$release/wc3-run" "$game/War3.exe" -window -loadfile "Replay\\wc3run-check-$$.w3g" > "$log" 2>&1 &
pid=$!
i=0
while kill -0 $pid 2>/dev/null && [ $i -lt $((300 + ${turns:-0})) ]; do
    grep -qE "turns the same, [0-9]+ different|differs|shadow [A-Z]" "$log" && break
    sleep 2; i=$((i + 2))
done
sleep 1
kill $pid 2>/dev/null; wait $pid 2>/dev/null
d=$(grep "desync check" "$log" | grep -v "^ *$" | tail -1 | sed -E 's/^\[[^]]*\] *//; s/ \(no turn for 5 s\)//')
s=$(grep "shadow: " "$log" | tail -1 | sed -E 's/^\[[^]]*\] *//')
echo "$(basename "$2"): $turns turns; $d; $s"
grep -E "differs|shadow [A-Z]" "$log" | head -3 | sed -E 's/^\[[^]]*\] *//'
rm -f "$log" "$game/Replay/wc3run-check-$$.w3g"
echo "$d" | grep -q "$turns turns the same, 0 different" && { [ -z "$SHADOW" ] || echo "$s" | grep -q "differing: none"; }
