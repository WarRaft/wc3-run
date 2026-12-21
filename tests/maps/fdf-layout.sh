#!/bin/sh
# The game's own layout of every frame its FDF files define: the map's
# script (tests/maps/fdf-layout) makes each, in a context of its own
# (1000 + its place in src/names.j), and the tree the game has of them
# (WC3RUN_INSPECT) is written to <out>: what fdf-rs's layout is checked
# against (its tests/layout.rs, FDF_GAME_TREE).
#   tests/maps/fdf-layout.sh <the game's folder> <out.json>
game=$1
out=$2
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
mkdir -p "$game/Maps/Test"
cp "$here/tests/maps/fdf-layout/build/map.w3x" "$game/Maps/Test/fdf-layout.w3x"
rm -f "$game/Logs/wc3run-fdf-layout.txt" "$out"
exec python3 -I - "$game" "$out" "$release/wc3-run" <<'PY'
import json, os, socket, subprocess, sys, time
game, out, run = sys.argv[1:]
listen = socket.create_server(("127.0.0.1", 0))
env = dict(os.environ, WC3RUN_INSPECT=str(listen.getsockname()[1]))
p = subprocess.Popen([run, f"{game}/War3.exe", "-window", "-loadfile", "Maps\\Test\\fdf-layout.w3x"], env=env, stdout=open(out + ".log", "w"), stderr=subprocess.STDOUT)
said = f"{game}/Logs/wc3run-fdf-layout.txt"
tree, made, end = None, None, time.time() + 120
try:
    listen.settimeout(60)
    s, _ = listen.accept()
    s.settimeout(2)
    rest = b""
    while time.time() < end and p.poll() is None and (made is None or time.time() < made + 5):
        try:
            got = s.recv(1 << 20)
        except socket.timeout:
            got = None
        if got == b"":
            break
        rest += got or b""
        *lines, rest = rest.split(b"\n")
        for line in lines:
            v = json.loads(line)
            if v.get("event") == "tree":
                tree = v["frames"]
        if made is None and os.path.exists(said) and "made all" in open(said, errors="replace").read():
            made = time.time()
finally:
    p.terminate()
if made is None:
    print("not made all:", open(said, errors="replace").read() if os.path.exists(said) else "the map didn't start")
    sys.exit(1)
json.dump(tree, open(out, "w"), indent=1)
ours = [f for f in tree if f["context"] >= 1000]
print(len(tree), "frames,", len(ours), "of the map's,", len({f["context"] for f in ours}), "definitions")
PY
