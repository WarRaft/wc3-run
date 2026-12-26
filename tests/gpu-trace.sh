#!/bin/bash
# The GPU's time by our passes in a replay, by Metal's trace (macOS with
# Xcode; elsewhere WC3RUN_GPU_TIME logs it itself):
#   tests/gpu-trace.sh <the game's folder> <replay.w3g> [<seconds after the load, 25>]
#   WC3RUN_GPU_TIME=2: the picture cut by the world's stages.
# Any WC3RUN_* is passed on. The replay as tests/bench.sh plays it; the
# trace: target/bench/<replay>.trace (Instruments opens it).
game=$1 replay=$2 at=${3:-25}
[ -f "$game/War3.exe" ] && [ -f "$replay" ] || { sed -n 2,8p "$0"; exit 2; }
here=$(cd "$(dirname "$0")/.." && pwd)
out="$here/target/bench/$(basename "$replay" .w3g)"
"$here/tests/bench.sh" "$game" "$replay" $((at + 14)) &
bench=$!
sleep 2
until grep -q 'map loaded' "$out.log"; do
    kill -0 $bench 2>/dev/null || { echo "the map didn't load: $out.log"; exit 1; }
    sleep 1
done
sleep "$at"
rm -rf "$out.trace"
xcrun xctrace record --template 'Metal System Trace' --attach "$(pgrep -P $bench wc3-run)" --time-limit 3s --output "$out.trace" > /dev/null 2>&1 &
trace=$!
# (It waits for ever for a game that has ended.)
{ sleep 45; kill $trace; } > /dev/null 2>&1 &
disown
guard=$!
wait $trace
kill $guard 2>/dev/null
wait $bench
xcrun xctrace export --input "$out.trace" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-gpu-intervals"]' > "$out.gpu.xml" && python3 -I "$here/tools/gpu_trace.py" "$out.gpu.xml"
