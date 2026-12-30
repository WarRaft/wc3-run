#!/bin/sh
# What's played by Reforged's natives of sounds and music: the map's game
# out of sight and silent, what the mixer was told read of its log.
#   tests/maps/reforged-sounds/played.sh <the game's folder>
# Build the map first (wc3 build --project tests/maps/reforged-sounds).
game=$1
here=$(cd "$(dirname "$0")/../../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
out="$here/tests/maps/reforged-sounds/build"
mkdir -p "$game/Maps/Test"
cp "$out/reforged-sounds.w3x" "$game/Maps/Test/"
rm -f "$game/Logs/wc3run-reforged-sounds.txt"
cd "$out" || exit 1
WC3RUN_BACKGROUND=1 WC3RUN_ACTIVE=1 WC3RUN_SCRIPT='+7500ms:focus 0;+8500ms:focus 1' RUST_LOG=wc3_run=warn,wc3_run::win::mss32=debug \
    "$release/wc3-run" "$game/War3.exe" -window -loadfile 'Maps\Test\reforged-sounds.w3x' > played.log 2>&1 &
pid=$!
i=0
while kill -0 $pid 2>/dev/null && [ $i -lt 60 ] && [ ! -s "$game/Logs/wc3run-reforged-sounds.txt" ]; do sleep 1; i=$((i + 1)); done
sleep 1
kill $pid 2>/dev/null
wait $pid 2>/dev/null
python3 -I - played.log <<'P'
import re, sys
voices, bad = [], 0
now = {}
for line in open(sys.argv[1], encoding='utf-8', errors='replace'):
    if m := re.search(r'voice (0x\w+): (?:the stream|the file) (.*)', line):
        now[m[1]] = [m[2].strip(), [], []]
        voices.append(now[m[1]])
    elif (m := re.search(r'voice (0x\w+): volume (\d+)', line)) and m[1] in now:
        now[m[1]][1].append(int(m[2]))
    elif (m := re.search(r'voice (0x\w+): (held|goes on) at (\d+)', line)) and m[1] in now:
        now[m[1]][2].append((m[2], int(m[3])))
def check(what, ok, seen):
    global bad
    print(('ok: ' if ok else 'WRONG: ') + what, seen)
    bad |= not ok
fade, whole = [v[1] for v in voices if v[0].endswith('QuestNew.wav')][:2]
check('faded in', fade[0] == 0 and fade[-1] == 127 and len(fade) > 5 and fade == sorted(fade), fade)
check('not faded in', whole[0] == 127, whole)
first, second = [v for v in voices if v[0].endswith('ArthasTheme.mp3')][:2]
v = first[1]
# 127 as it's made, 100 at once; 40; the music's group to a half; 60
# whatever the group is (the last ones: its end, fading out).
full, hundred, forty = v[:3]
half = min(v[3:v.index(max(v[3:]), 3)])
sixty = max(v[3:])
check('100, 40, 40 by half, 60 whole', full > hundred > sixty > forty > half > 0, (full, hundred, forty, half, sixty))
check('the next as loud', second[1][1] == sixty, second[1][:3])
check('below 0', second[1][-1] == 0, second[1][-1])
held = first[2]
check('held out of focus', [h[0] for h in held] == ['held', 'goes on'] and held[0][1] == held[1][1] > 0, held)
sys.exit(bad)
P
