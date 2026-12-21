#!/bin/sh
# The game's frames (WC3RUN_INSPECT's tree) at each step of a map that says
# which it's at by its frame CodeStep's text: <out>/<step>.json, a second
# and a half after it says so, with <out>/<step>.bmp. What wc3-rs's
# Console is checked by.
#   tests/maps/steps.sh <the game's folder> <out folder> code-panel|code-dialog|code-group|code-resources|code-orders|code-abilities|code-spells|code-places|code-regions|code-items|code-healing|code-damage|code-fights|code-making|code-queue|code-casts|code-buffs|code-powers|code-shops|code-sight|code-trees|code-ways|code-crowds|code-turns|code-formation|code-item-abilities
# code-group: several units selected; code-resources: gold, lumber, food;
# code-orders: orders, by the code and by hand; code-abilities: what each
# ability is ordered with (all.json, for abilities.py);
# code-spells: what's told of spells;
# code-places: locations, rects, regions;
# code-regions: units entering and leaving them, in range;
# code-items: items taken, dropped, used;
# code-healing: life and mana coming back;
# code-damage: damage done by the code, deaths, experience, bounty;
# code-fights: units attacking;
# code-making: units trained, buildings built and upgraded, research, heroes revived;
# code-queue: the panel of a building at work;
# code-casts: what abilities do;
# code-sight: what players see, fog modifiers, the camera;
# code-trees: what is in the way of sight;
# code-ways: how units go round what stands, where they are put by it;
# code-crowds: how those who go round each other;
# code-turns: how one turns, sets off, stops, each 0.03 s;
# code-formation: a group told to go;
# code-shops: shops, a town portal, items for the dead;
# code-powers: the rest of what abilities do;
# code-buffs: units under spells, what they still do, their panel;
# code-item-abilities: what each is used with (items.py);
# code-panel: units changed by the code, as the console shows them;
# code-dialog: dialogs (each let go by its button's key, pressed here), in
# a window small enough for the game to draw their texts at their size (no
# glyph of its is taller than 32 pixels).
game=$1
out=$2
map=$3
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=$(release_of "$here")
mkdir -p "$game/Maps/Test" "$out"
cp "$here/tests/maps/$map/build/map.w3x" "$game/Maps/Test/$map.w3x"
[ "$map" = code-dialog ] && export WC3RUN_SIZE="${WC3RUN_SIZE:-640x480}"
exec python3 -I - "$game" "$out" "$release/wc3-run" "$map" <<'PY'
import glob, json, os, socket, subprocess, sys, time
game, out, run, name = sys.argv[1:]
for f in glob.glob(f"{out}/*.json") + glob.glob(f"{out}/*.bmp"): os.remove(f)
listen = socket.create_server(("127.0.0.1", 0))
script = "" if name == "code-orders" else "".join(f"{t}ms:shot {out}/at-{t}.bmp;{t + 300}ms:key 59;" for t in range(9000, 96000, 3000)) if name == "code-dialog" else "".join(f"{t}ms:shot {out}/at-{t}.bmp;" for t in range(8000, 65000, 3000))
if name == "code-group":
    # The sorceress' button in the panel twice, Tab twice, the last footman's twice.
    for at, do in ((66600, "move 1280 1872"), (66800, "click 1280 1872"), (70600, "click 1280 1872"), (74600, "key 9"), (78600, "key 9"), (82000, "move 1503 1872"), (82200, "click 1503 1872"), (83500, "click 1503 1872")):
        script += f"{at}ms:{do};"
    script += "".join(f"{t}ms:shot {out}/at-{t}.bmp;" for t in (66400, 68000, 72000, 76000, 80000, 83000, 84000, *range(88000, 122000, 1000)))
if name == "code-items":
    # A potion; wards, put; a shield, let go, then on one; an item moved, dropped.
    slot = [f"{1915 + 144 * (i % 2)} {1813 + 137 * (i // 2)}" for i in range(6)]
    by = [[f"click {slot[0]}"], [f"click {slot[1]}", "click 1280 1000"], [f"click {slot[2]}", "key 1B"], [f"click {slot[2]}", "click 80 165"], [f"rclick {slot[3]}", f"click {slot[4]}"], [f"rclick {slot[4]}", "move 1500 1440", "move 1510 1440", "click 1510 1440", "move 1300 1400", "click 1300 1400"]]
    for i, does in enumerate(by):
        for k, do in enumerate(does): script += f"{87600 + 1800 * i + 500 * k}ms:{do};"
    script += "".join(f"{t}ms:shot {out}/at-{t}.bmp;" for t in range(87300, 106000, 600))
if name == "code-orders":
    # Hold, stop, move, attack, patrol, a right click, defend and not, two
    # right clicks, Slow cast by itself, Slow let go, a peasant, its rally, let go.
    ground = "click 1440 1080"
    by = [["key 48"], ["key 53"], ["key 4D", ground], ["key 41", "click 1240 1080"], ["key 50", ground], ["rclick 1240 1000"], ["key 44"], ["key 44"], ["rclick 1440 1080", "rclick 1240 1080"],
          ["rclick 2293 2066"], ["click 2293 2066", "key 1B"], ["key 50"], ["key 59", ground], ["key 1B"]]
    for i, does in enumerate(by):
        for k, do in enumerate(does):
            script += f"{221500 + 4050 * i + 500 * k}ms:{do};"
env = dict(os.environ, WC3RUN_INSPECT=str(listen.getsockname()[1]), WC3RUN_ACTIVE="1", WC3RUN_SCRIPT=script)
p = subprocess.Popen([run, f"{game}/War3.exe", "-window", "-loadfile", f"Maps\\Test\\{name}.w3x"], env=env, stdout=open(f"{out}/log.txt", "w"), stderr=subprocess.STDOUT)
began, last = time.time(), []
tree, step, since, saved, end = [], None, 0, None, time.time() + (900 if name in ("code-abilities", "code-item-abilities", "code-casts", "code-powers") else 400)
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
                if step and name in ("code-group", "code-orders", "code-spells", "code-places", "code-regions", "code-items", "code-healing", "code-damage", "code-fights", "code-making", "code-casts", "code-buffs", "code-powers", "code-shops", "code-sight", "code-trees", "code-ways", "code-crowds", "code-turns", "code-formation"): json.dump(last, open(f"{out}/{step}.json", "w"), indent=1)
                step, since = now, time.time()
                print(now, round(since - began, 1), "s")
            last = tree
            if name in ("code-abilities", "code-item-abilities"): json.dump(tree, open(f"{out}/all.json", "w"))
        # (A tree's sent as it changes.)
        if step and step != "end" and step != saved and time.time() > since + 1.5:
            json.dump(tree, open(f"{out}/{step}.json", "w"), indent=1)
            saved = step
finally:
    p.terminate()
    # (As far as it got, the game having fallen.)
    if step and step != "end" and last: json.dump(last, open(f"{out}/{step}.json", "w"), indent=1)
sys.exit(step != "end")
PY
