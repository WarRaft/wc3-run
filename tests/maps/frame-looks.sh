#!/bin/sh
# How the frames look (src/game/frame_looks.rs): the map's script
# (tests/maps/frame-looks) scales frames, colours them and their texts,
# sets fonts, alignments, levels and tooltips; its save loaded, the window
# is the same picture (tests/maps/frame-looks/build/saved.bmp, loaded.bmp:
# to look at), and the mouse over a button shows its tooltip in both; the
# button clicked keeps the mouse in it (moved away, its tooltip stays),
# clicked again lets it out.
#   tests/maps/frame-looks.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
logs="$game/Logs"
shots="$here/tests/maps/frame-looks/build"
mkdir -p "$game/Maps/Test"
cp "$here/tests/maps/frame-looks/build/map.w3x" "$game/Maps/Test/frame-looks.w3x"
run() {
    want=$1
    shift
    rm -f "$logs/wc3run-frame-looks-$want.txt" "$shots/$want.bmp" "$shots/$want-tip.bmp" "$shots/$want-simple-tip.bmp" "$shots/$want-caged.bmp" "$shots/$want-free.bmp"
    WC3RUN_ACTIVE=1 WC3RUN_SCRIPT="24000ms:move 1500 2050;25000ms:shot $shots/$want.bmp;26000ms:move 300 1310;27000ms:shot $shots/$want-tip.bmp;28000ms:move 1150 1330;29000ms:shot $shots/$want-simple-tip.bmp;29500ms:move 300 1310;30000ms:click 300 1310;31000ms:move 1500 2050;32000ms:shot $shots/$want-caged.bmp;33000ms:click 300 1310;34000ms:move 1500 2050;35000ms:shot $shots/$want-free.bmp" \
        "$release/wc3-run" "$game/War3.exe" -window "$@" > /dev/null 2>&1 &
    pid=$!
    i=0
    while [ ! -f "$shots/$want-free.bmp" ] && [ $i -lt 90 ]; do sleep 1; i=$((i + 1)); done
    sleep 2
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
    sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' "$logs/wc3run-frame-looks-$want.txt" 2>/dev/null
}
saved=$(run saved -loadfile 'Maps\Test\frame-looks.w3x')
loaded=$(run loaded -loadfile 'Save\Profile1\CustomSaves\frame-looks\wc3run-frame-looks.w3z')
echo "$saved"
[ -z "$saved" ] && { echo "saved: no output"; exit 1; }
[ "$saved" = "$loaded" ] && echo "loaded: the same" || { echo "loaded: DIFFERS:"; echo "$loaded"; exit 1; }
# The pictures over the console (its top 70%, the resource bar's clock and
# all but it): the pixels that differ.
python3 - "$shots" <<'PY'
import struct, sys
def rows(name):
    b = open(f"{sys.argv[1]}/{name}.bmp", "rb").read()
    at, = struct.unpack("<I", b[10:14])
    w, h = struct.unpack("<ii", b[18:26])
    n, = struct.unpack("<H", b[28:30])
    step = (w * n // 8 + 3) & ~3
    up = h > 0
    h = abs(h)
    return w, n // 8, [b[at + step * (h - 1 - y if up else y):][:w * n // 8] for y in range(h * 5 // 100, h * 72 // 100)]
def differ(a, b):
    (w, n, x), (_, _, y) = rows(a), rows(b)
    if len(x) != len(y): return 1.0
    return sum(any(abs(p[i + k] - q[i + k]) > 24 for k in range(3)) for p, q in zip(x, y) if p != q for i in range(0, w * n, n)) / (w * len(x))
bad = False
for name in ("", "-tip", "-simple-tip", "-caged", "-free"):
    d = differ("saved" + name, "loaded" + name)
    ok = d < 0.0005
    bad |= not ok
    print(f"loaded{name}: {'the same picture' if ok else 'another picture'} ({d:.4%})")
for name in ("-tip", "-simple-tip", "-caged"):
    d = differ("saved", "saved" + name)
    ok = 0.001 < d < 0.05
    bad |= not ok
    print(f"saved{name}: {'a tooltip' if ok else 'no tooltip'} ({d:.4%})")
d = differ("saved", "saved-free")
bad |= d > 0.001
print(f"saved-free: {'a tooltip still' if d > 0.001 else 'the mouse let out'} ({d:.4%})")
sys.exit(bad)
PY
