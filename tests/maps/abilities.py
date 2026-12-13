#!/usr/bin/env python3
"""wc3-rs's editor/src/ability-orders.txt, of what the map code-abilities
tells in the game:
  tests/maps/steps.sh <the game's folder> <out> code-abilities
  python3 -I tests/maps/abilities.py <out>/all.json > ../wc3-rs/editor/src/ability-orders.txt
"""
import json, re, sys
code = lambda n: int(n).to_bytes(4, "big").decode("latin1")
# Nothing the map has is their target, or the game falls at them given to a
# hero (Amil, Arav): as they're played.
BY_HAND = dict(Amil="I", **{c: "T" for c in "ACdv AUdp AUdr AHfa ANdc ANsl Acor Acmg Adec Adev Aeat Aesn Afrz Agra Aloa Amls Asac Asps Auco Auns Aweb Aaha".split()})
out = {}
for f in json.load(open(sys.argv[1])):
    if not (f.get("name") or "").startswith("CodeTold"): continue
    for said in f["text"].split(";"):
        m = re.match(r"\s*(\d+) \d+ \S+(.*)", said)
        if not m: continue
        took = re.findall(r" ([A-Z])\d*\[(.*?)\]", m[2])
        by = {k: v for k, v in took}
        # (One for a target is taken with nothing too, and nothing's done.)
        to = ("P" if "P" in by else "") + ("T" if set(by) & set("TSDM") else "")
        if to: out[code(m[1])] = to
        elif "I" in by: out[code(m[1])] = "I" if by["I"] else "I!"
out.update(BY_HAND)
print("// What an ability's order is given with, by the code it works by: I nothing,\n// P a point, T a unit (a tree, an item); ! done at once, what the unit's at\n// goes on. Measured in 1.26a: wc3-run's tests/maps/abilities.py.")
for c in sorted(out): print(c, out[c])
