#!/usr/bin/env python3
"""wc3-rs's editor/src/ability-orders.txt, of what the map code-abilities
tells in the game:
  tests/maps/steps.sh <the game's folder> <out> code-abilities
  python3 -I tests/maps/abilities.py <out>/all.json ... > ../wc3-rs/editor/src/ability-orders.txt
The game falls at some as they're cast: the map built again with FROM= the
next batch's, its all.json given after the first.
"""
import json, re, sys
code = lambda n: int(n).to_bytes(4, "big").decode("latin1")
# Nothing the map has is their target, or the game falls at them given to a
# hero (Amil, Arav), or it's too near (AEbl): as they're played.
BY_HAND = dict(Amil="I", AEbl="P", **{c: "T" for c in "ACdv AUdp AUdr AHfa ANdc ANsl Acor Acmg Adec Adev Aeat Aesn Afrz Agra Aloa Amls Asac Asps Auco Auns Aweb Aaha".split()})
out = {}
for f in json.load(open(sys.argv[1])):
    if not (f.get("name") or "").startswith("CodeTold"): continue
    for said in f["text"].split(";"):
        m = re.match(r"\s*(\d+) \d+ \S+(.*)", said)
        if not m: continue
        took = re.findall(r" ([A-Z])\d*\[(.*?)\]", m[2])
        by = {k: v for k, v in took}
        # (One for a target is taken with nothing too, and nothing's done.)
        # (A unit given to one for a place is its place.)
        placed = re.search(r" T\d+\[.*?\]p", m[2])
        to = ("P" if "P" in by else "") + ("T" if set(by) & set("TSDM") and not placed else "")
        if to: out[code(m[1])] = to
        elif "I" in by: out[code(m[1])] = "I" if by["I"] else "I!"
out.update(BY_HAND)
# How a cast ends, where it's not a while after its effect (the caster's
# castbsw): by what of its data it's held (what was measured agrees, the
# longest were let go at 16 s).
HELD = dict(AHbz="dataa*cast", ANrf="dataa*cast", AHfs="cast", AHmt="datab", AUds="datab", ANcl="dataa", ANmo="dur", AEtq="dur", AEsf="dur", ANef="dur", ANst="dur",
            ANto="dur", ANvc="datab*datac", AOeq="dur", AOvd="dur", AUdd="dur", Amfl="dur", Aps2="dur", ANcr="0.35")
how = {"ANcr": ["now", "unfinished"]}
for path in sys.argv[1:]:
    for f in json.load(open(path)):
        if not (f.get("name") or "").startswith("CodeCast"): continue
        works, _, told = f["text"].split(" ", 2)
        works, (before, after) = code(works), told.split("|")
        if after.startswith("no") or works not in out: continue
        events = [(int(m[1]), float(m[2]), m[3]) for m in re.finditer(r"(\d)@([\d.]+)(\S*)", told)]
        if not events:
            if out[works][0] == after[0] or after[0] == "D": how[works] = ["quiet"]
            continue
        # (Healing goes on by itself: the first.)
        first = {}
        for e, at, to in events: first.setdefault(e, (at, to))
        if 2 not in first: continue
        effect, end, words = first[2][0], first.get(4, (None,))[0], []
        if effect - first[0][0] < 0.05 and "!" not in out[works]: words.append("now")
        if 3 not in first and end is not None and end < 15: words.append("unfinished")
        if "S" in first[0][1]: words.append("self")
        if works not in HELD and end is not None and "!" not in out[works] and abs(end - effect - 2.4) > 0.15: words.append(f"+{end - effect:.2f}")
        how[works] = words
how["AUdd"] = []
for c in "Amil Arep Aren Arst Aaha Aloa".split(): how[c] = ["quiet"]
for c, e in HELD.items(): how.setdefault(c, []).append("+" + e)
print("""// What an ability's order is given with, by the code it works by: I nothing,
// P a point (a unit's its place), T a unit (a tree, an item); ! done at once, what the unit's at
// goes on. Then how it's cast, if not as most are: quiet (no spell event is
// told), now (its effect as it begins), self (GetSpellTargetUnit is the
// caster), unfinished (SPELL_FINISH isn't told), +time from its effect to
// its end (seconds, or its data's fields), else the caster's castbsw.
// Measured in 1.26a: wc3-run's tests/maps/abilities.py.""")
for c in sorted(out): print(c, out[c], *how.get(c, []))
