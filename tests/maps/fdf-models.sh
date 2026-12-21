#!/bin/sh
# The models an FDF names (tests/maps/fdf-models): the map makes its
# frames, the window is a picture at two times and a frame's draws are
# logged, their matrices and lights; the inspector's tree (the frames'
# rectangles) is written too. What wc3-rs's Frames view is checked by.
# ALSO: more of WC3RUN_SCRIPT before the pictures ('18000ms:wheel x y 120;').
#   tests/maps/fdf-models.sh <the game's folder> <out folder> [map]
# map: fdf-models, or code-frames (frames made by code alone, their
# lights: FrameSetLight), or code-events (their triggers run, by
# BlzFrameClick and values), or code-timers (their timers), or
# code-hashtables (what their hashtables keep), or code-waits (what
# their triggers' waits do), or code-player (its keys, chat and dialog's
# button pressed here: what their triggers are told), or code-units
# (what it asks of the map's units, three of them clicked here), its frames named Code*, saved at 4 s: that save
# instead by LOAD='Save\Profile1\CustomSaves\code-frames\wc3run-code-frames.w3z'.
game=$1
out=$2
map=${3:-fdf-models}
if [ "$map" = code-units ] && [ -z "$ALSO" ]; then
	export ALSO="9000ms:move 1440 1330;9200ms:click 1440 1330;9800ms:move 1880 1300;10000ms:click 1880 1300;10600ms:click 1880 1300;11200ms:move 960 1290;11400ms:click 960 1290;"
fi
if [ "$map" = code-player ] && [ -z "$ALSO" ]; then
	ALSO="7500ms:key 25;7800ms:key 26;8100ms:key 1B;8500ms:key 1B;8800ms:key 1B;"
	t=9000
	for said in "-menu" "-MENU" "say -menu x" "hello" "say -m" "-m -menu"; do
		ALSO="$ALSO${t}ms:key 0D;$((t + 200))ms:type $said;$((t + 400))ms:key 0D;"
		t=$((t + 700))
	done
	export ALSO="${ALSO}18800ms:key 59;"
fi
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
mkdir -p "$game/Maps/Test" "$out"
cp "$here/tests/maps/$map/build/map.w3x" "$game/Maps/Test/$map.w3x"
exec python3 -I - "$game" "$out" "$release/wc3-run" "$map" <<'PY'
import json, os, socket, subprocess, sys, time
game, out, run, name = sys.argv[1:]
for f in ("1.bmp", "2.bmp", "3.bmp", "tree.json"):
    if os.path.exists(f"{out}/{f}"): os.remove(f"{out}/{f}")
listen = socket.create_server(("127.0.0.1", 0))
script = os.environ.get("ALSO", "") + f"20000ms:shot {out}/1.bmp;20500ms:dump;23000ms:shot {out}/2.bmp;26000ms:shot {out}/3.bmp"
env = dict(os.environ, WC3RUN_INSPECT=str(listen.getsockname()[1]), WC3RUN_ACTIVE="1", WC3RUN_SCRIPT=script)
p = subprocess.Popen([run, f"{game}/War3.exe", "-window", "-loadfile", os.environ.get('LOAD') or f"Maps\\Test\\{name}.w3x"], env=env, stdout=open(f"{out}/log.txt", "w"), stderr=subprocess.STDOUT)
tree, end, last = None, time.time() + 90, None
try:
    listen.settimeout(60)
    s, _ = listen.accept()
    s.settimeout(1)
    rest = b""
    while time.time() < end and p.poll() is None and (last is None or time.time() < last + 2):
        try:
            got = s.recv(1 << 20)
        except socket.timeout:
            got = None
        if got == b"": break
        rest += got or b""
        *lines, rest = rest.split(b"\n")
        for line in lines:
            v = json.loads(line)
            if v.get("event") == "tree": tree = v["frames"]
        if last is None and os.path.exists(f"{out}/3.bmp"): last = time.time()
finally:
    p.terminate()
ours = [f for f in tree or [] if (f.get("name") or "").startswith(("Models", "Code"))]
json.dump(tree or [], open(f"{out}/all.json", "w"))
json.dump(ours, open(f"{out}/tree.json", "w"), indent=1)
print(len(ours), "frames,", "the pictures taken" if last else "no pictures")
sys.exit(last is None)
PY
