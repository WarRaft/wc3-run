#!/bin/bash
# A player's random input on a map (clicks, orders, keys, the wheel), out
# of sight: the game must still run at the end. The interface's code is
# reached so, which no replay and no self-test does.
#   tests/player.sh <the game's folder> <map as -loadfile takes it> [<seed> ...]
# The seeds (1 2 3 5) four at once, SECONDS_EACH (60) each; a seed gives
# the same input every time. BIN: another program (`wc3 run`'s way: BIN="wc3
# run"). Logs: target/player/<seed>.log. Any WC3RUN_* is passed on
# (WC3RUN_NATIVE_OFF=<file> ...: docs/game-dll.md, Finding a fault).
game=$1 map=$2
[ -f "$game/War3.exe" ] && [ -n "$map" ] || { sed -n 2,11p "$0"; exit 2; }
shift 2
[ $# -gt 0 ] || set -- 1 2 3 5
here=$(cd "$(dirname "$0")/.." && pwd)
if [ -z "$BIN" ]; then
    . "$here/tests/release.sh"
    BIN="$(release_of "$here")/wc3-run"
fi
each=${SECONDS_EACH:-60}
out="$here/target/player"
mkdir -p "$out"

input() {
    python3 -I - "$1" "$each" <<'P'
import random, sys
r, end = random.Random(int(sys.argv[1])), int(sys.argv[2]) * 1000
keys = "41 53 44 46 51 57 45 52 5A 58 43 56 48 4D 50 42 54 47 20 31 32 33 70 71 09 1B 0D 60 62 64 67".split()
at = lambda x=(.02, .98), y=(.03, .97): "%.3f %.3f" % (r.uniform(*x), r.uniform(*y))
t, out = 300, []
while t < end:
    a = r.random()
    if a < .33: do = "rclick " + at()
    elif a < .55: do = "click " + at()
    elif a < .62: do = "click " + at((.72, .99), (.78, .98))  # the command card
    elif a < .75: do = "move " + at()
    elif a < .95: do = "key " + r.choice(keys)
    elif a < .98: do = "wheel %s %d" % (at(), r.choice([120, -120]))
    else: do = "dclick " + at()
    out.append("+%dms:%s" % (t, do))
    t += r.randint(40, 260)
print(";".join(out))
P
}

one() {
    local seed=$1 log="$out/$1.log" i=0 end="still running"
    # (exec: the game itself is what's ended, not a shell around it.)
    (cd "$game" && WC3RUN_SCRIPT=$(input "$seed") WC3RUN_BACKGROUND=1 RUST_BACKTRACE=1 RUST_LOG=${RUST_LOG:-wc3_run=info} exec $BIN "$game/War3.exe" -window -loadfile "$map") > "$log" 2>&1 &
    local pid=$!
    while [ $i -lt "$each" ]; do
        sleep 1
        i=$((i + 1))
        kill -0 $pid 2>/dev/null || { end="GONE after $i s"; break; }
    done
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
    local n
    n=$(grep -ac 'script at' "$log")
    [ "$n" -gt 0 ] || end="$end, NO INPUT reached the map"
    echo "seed $seed: $end, $n actions ($log)"
    grep -aE 'panicked at|^emu: |SIGSEGV|SIGBUS' "$log" | head -3 | cut -c1-300
    [ "$end" = "still running" ]
}

failed=0
while [ $# -gt 0 ]; do
    pids=()
    for seed in "${@:1:4}"; do
        one "$seed" &
        pids+=($!)
    done
    for p in "${pids[@]}"; do wait "$p" || failed=1; done
    [ $# -gt 4 ] && shift 4 || shift $#
done
[ $failed = 0 ] && echo "all still running" || { echo "NOT all"; exit 1; }
