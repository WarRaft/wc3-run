#!/bin/sh
# The game's frames (WC3RUN_INSPECT's tree) at each step of a map that says
# which it's at by its frame CodeStep's text: <out>/<step>.json, a second
# and a half after it says so, with <out>/<step>.bmp. What wc3-rs's
# Console is checked by.
#   tests/maps/steps.sh <the game's folder> <out folder> code-panel|code-dialog|code-group|code-resources
# code-group: several units selected; code-resources: gold, lumber, food;
# code-panel: units changed by the code, as the console shows them;
# code-dialog: dialogs (each let go by its button's key, pressed here), in
# a window small enough for the game to draw their texts at their size (no
# glyph of its is taller than 32 pixels).
game=$1
out=$2
map=$3
here=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$game/Maps/Test" "$out"
cp "$here/tests/maps/$map/build/map.w3x" "$game/Maps/Test/$map.w3x"
[ "$map" = code-dialog ] && export WC3RUN_SIZE="${WC3RUN_SIZE:-640x480}"
exec python3 -I - "$game" "$out" "$here/target/release/wc3-run" "$map" <<'PY'
import glob, json, os, socket, subprocess, sys, time
game, out, run, name = sys.argv[1:]
for f in glob.glob(f"{out}/*.json") + glob.glob(f"{out}/*.bmp"): os.remove(f)
listen = socket.create_server(("127.0.0.1", 0))
script = "".join(f"{t}ms:shot {out}/at-{t}.bmp;{t + 300}ms:key 59;" for t in range(9000, 96000, 3000)) if name == "code-dialog" else "".join(f"{t}ms:shot {out}/at-{t}.bmp;" for t in range(8000, 65000, 3000))
if name == "code-group":
    # The sorceress' button in the panel twice, Tab twice, the last footman's twice.
    for at, do in ((66600, "move 1280 1872"), (66800, "click 1280 1872"), (70600, "click 1280 1872"), (74600, "key 9"), (78600, "key 9"), (82000, "move 1503 1872"), (82200, "click 1503 1872"), (83500, "click 1503 1872")):
        script += f"{at}ms:{do};"
    script += "".join(f"{t}ms:shot {out}/at-{t}.bmp;" for t in (66400, 68000, 72000, 76000, 80000, 83000, 84000, *range(88000, 122000, 1000)))
env = dict(os.environ, WC3RUN_INSPECT=str(listen.getsockname()[1]), WC3RUN_ACTIVE="1", WC3RUN_SCRIPT=script)
p = subprocess.Popen([run, f"{game}/War3.exe", "-window", "-loadfile", f"Maps\\Test\\{name}.w3x"], env=env, stdout=open(f"{out}/log.txt", "w"), stderr=subprocess.STDOUT)
began, last = time.time(), []
tree, step, since, saved, end = [], None, 0, None, time.time() + 140
try:
    listen.settimeout(60)
    s, _ = listen.accept()
    s.settimeout(0.5)
    rest = b""
    while time.time() < end and p.poll() is None and step != "end":
        try:
            got = s.recv(1 << 20)
            if got == b"": break
            rest += got
        except socket.timeout:
            pass
        *lines, rest = rest.split(b"\n")
        for line in lines:
            v = json.loads(line)
            if v.get("event") != "tree": continue
            tree = v["frames"]
            now = next((f.get("text") for f in tree if f.get("name") == "CodeStep"), None)
            if now != step:
                # (Of what's done in a step, the end.)
                if step and name == "code-group": json.dump(last, open(f"{out}/{step}.json", "w"), indent=1)
                step, since = now, time.time()
                print(now, round(since - began, 1), "s")
            last = tree
        # (A tree's sent as it changes.)
        if step and step != "end" and step != saved and time.time() > since + 1.5:
            json.dump(tree, open(f"{out}/{step}.json", "w"), indent=1)
            saved = step
finally:
    p.terminate()
sys.exit(step != "end")
PY
