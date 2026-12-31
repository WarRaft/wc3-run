#!/bin/sh
# A game quit from its menu (F10, End Game, Quit Mission): the score screen
# made, left (Esc) for the main menu, which is quit too, the end clean; as on
# Windows. By the game's VM and ours, the replacements off and on.
#   tests/maps/quit.sh <the game's folder> [<-loadfile>]
game=$1
map=${2:-'Maps\Melee\(2)BootyBay.w3m'}
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
log=$(mktemp)
bad=0
# F10, E, Q; Esc; the menu's Quit (Q). (CScoreScreen's constructor, its
# destructor told by probes: one more hook over those there.)
keys='+4000ms:key 79;+6000ms:key 45;+8000ms:key 51;+14000ms:key 1B;+20000ms:key 51'
for how in "WC3RUN_JASS=0 WC3RUN_REPLACE=0" "WC3RUN_JASS=1 WC3RUN_REPLACE=0" "WC3RUN_JASS=0 WC3RUN_REPLACE=1" "WC3RUN_JASS=1 WC3RUN_REPLACE=1"; do
    env WC3RUN_ACTIVE=1 WC3RUN_PROBE=6f57e750:7,6f57e790:6 RUST_LOG=wc3_run=info WC3RUN_SCRIPT="$keys" $how "$release/wc3-run" "$game/War3.exe" -window -loadfile "$map" > "$log" 2>&1 < /dev/null &
    pid=$!
    i=0
    while kill -0 $pid 2>/dev/null && [ $i -lt 90 ]; do sleep 1; i=$((i + 1)); done
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
    code=$?
    made=$(grep -ac 'probe game.dll+0x57e750' "$log")
    gone=$(grep -ac 'probe game.dll+0x57e790' "$log")
    if [ $code = 0 ] && [ "$made" = 1 ] && [ "$gone" = 1 ] && grep -aq 'GameMain returned 0x0' "$log"; then
        echo "$how: the score screen, the menu, the end clean"
    else
        echo "$how: BAD: exit $code after $i s, the score screen made $made, gone $gone"
        grep -a 'guest at' "$log" | cut -c1-200
        bad=1
    fi
done
rm -f "$log"
exit $bad
