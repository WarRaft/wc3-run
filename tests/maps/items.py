#!/usr/bin/env python3
"""What each item's ability is used with: the map code-item-abilities, and
wc3-rs's editor/src/item-orders.txt of what it tells in the game:
  python3 -I tests/maps/items.py make <the game's Units folder, extracted>
  (build it) tests/maps/steps.sh <the game's folder> <out> code-item-abilities
  python3 -I tests/maps/items.py read <out>/all.json <the Units folder> > ../wc3-rs/editor/src/item-orders.txt
"""
import json, re, sys, os
here = os.path.dirname(os.path.abspath(__file__))

def slk(p):
    rows, x, y = {}, 0, 0
    for l in open(p, encoding="latin1"):
        if not l.startswith("C;"): continue
        for k, v in re.findall(r";([XY])(\d+)", l):
            if k == "X": x = int(v)
            else: y = int(v)
        m = re.search(r';K(.*)$', l.strip())
        if m: rows.setdefault(y, {})[x] = m[1].split(";")[0].strip('"')
    head = rows.pop(1)
    return {r[1]: {head.get(k, "?"): v for k, v in r.items()} for r in rows.values() if 1 in r}

if sys.argv[1] == "make":
    items, abilities = slk(sys.argv[2] + "/ItemData.slk"), slk(sys.argv[2] + "/AbilityData.slk")
    seen, adds = set(), ""
    for i, r in items.items():
        if r.get("usable") != "1": continue
        codes = [abilities[a.strip()].get("code") for a in (r.get("abilList") or "").split(",") if a.strip() in abilities]
        # (A town's portal takes 5 s: code-items has it.)
        if not codes or tuple(codes) in seen or codes[0] == "AItp": continue
        seen.add(tuple(codes))
        adds += f"        call Add('{i}') // {' '.join(map(str, codes))}\n"
    p = here + "/code-item-abilities/src/tests.j"
    t = open(p).read()
    a, b = t.index("        // <items>\n") + len("        // <items>\n"), t.index("        // </items>")
    open(p, "w").write(t[:a] + adds + t[b:])
else:
    abilities, items = slk(sys.argv[3] + "/AbilityData.slk"), slk(sys.argv[3] + "/ItemData.slk")
    code = lambda n: int(n).to_bytes(4, "big").decode("latin1")
    out, none = {}, []
    for f in json.load(open(sys.argv[2])):
        if not (f.get("name") or "").startswith("CodeTold"): continue
        item, *ways = re.split(r" (?=[IPTEBH]\[)", f["text"])
        item, cast = code(item), re.search(r"a(\d+)", f["text"])
        if not cast:
            # (A powerup in the hands of no one's done nothing: it's used as it's taken.)
            if items[item]["powerup"] != "1": none.append(f"{item} {items[item]['abilList']}")
            continue
        told = {w[0]: w for w in ways if "272@" in w}
        with_ = ("I" if "I" in told else "") + ("P" if "P" in told else "") + ("T" if set(told) & set("TEBH") else "")
        out[abilities[code(cast[1])]["code"]] = with_ + (" self" if "272@0.00S" in told.get("I", "") else "")
    # Nothing the map has is their target (a buff to take off, a unit's
    # flier), by their data; a town portal is code-items'.
    out.update({c: "T" for c in "AIdc AItp AIwb Acmg AUdp".split()})
    print("""// What an item's ability is used with, by the code it works by: I
// nothing, P a point, T a unit; then self: GetSpellTargetUnit is the one
// that uses it. (As ability-orders.txt, which has those units cast too.)
// Measured in 1.26a: wc3-run's tests/maps/items.py.""")
    for c in sorted(out): print(c, out[c])
    print("not seen used:", "; ".join(none), file=sys.stderr)
