#!/bin/bash
# A replay played out of sight (WC3RUN_BACKGROUND), its frames a second
# and whether its turns are the recorder's.
#   tests/bench.sh <the game's folder> <replay.w3g> [<seconds after the load, 110>]
#   PROFILE=<seconds in, 50>: sampled for 20 s from there (macOS), where
#   the time goes by tools/profile.py.
# The replay's map must be in the game's folder already, where the replay
# says. Its log and profile: target/bench/. Any WC3RUN_* is passed on
# (WC3RUN_DEVICE=0 ...: the game's own code to compare with).
game=$1 replay=$2 seconds=${3:-110}
[ -f "$game/War3.exe" ] && [ -f "$replay" ] || { sed -n 2,10p "$0"; exit 2; }
here=$(cd "$(dirname "$0")/.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
name=$(basename "$replay" .w3g)
out="$here/target/bench/$name"
mkdir -p "$here/target/bench" "$game/Replay"
cp "$replay" "$game/Replay/bench-$name.w3g"
: > "$out.log"
[ -n "$PROFILE" ] && export WC3RUN_JITMAP="$out.jit"
cd "$game" || exit 1
WC3RUN_BACKGROUND=1 WC3RUN_FPS=1 WC3RUN_DESYNC=1 RUST_LOG=wc3_run=info "$release/wc3-run" "$game/War3.exe" -loadfile "Replay\\bench-$name.w3g" -window > "$out.log" 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null' EXIT
i=0
until grep -q 'map loaded' "$out.log"; do
    i=$((i + 1))
    if [ $i -gt 120 ] || ! kill -0 $pid 2>/dev/null; then echo "the map didn't load: $out.log"; exit 1; fi
    sleep 1
done
i=0
while [ $i -lt "$seconds" ] && kill -0 $pid 2>/dev/null; do
    if [ "$i" = "${PROFILE:-none}" ]; then
        sample $pid 20 -file "$out.sample" > /dev/null 2>&1
        i=$((i + 20))
    fi
    sleep 1
    i=$((i + 1))
done
echo "frames a second: $(sed -n '/map loaded/,$p' "$out.log" | grep -oE '[0-9.]+ frames a second' | cut -d' ' -f1 | tr '\n' ' ')"
echo "turns: $(grep -oE '[0-9]+ turns the same.*' "$out.log" | tail -1)"
[ -n "$PROFILE" ] && python3 -I "$here/tools/profile.py" "$out" "$game/Game.dll"
exit 0
