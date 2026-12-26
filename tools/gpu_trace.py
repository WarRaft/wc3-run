#!/usr/bin/env python3
"""Where the GPU's time goes, from Metal's trace (tests/gpu-trace.sh):
  gpu_trace.py <metal-gpu-intervals.xml>
Of a frame of wc3-run's: the milliseconds the GPU was at each pass (its
stages overlap: counted once), and who else had the GPU meanwhile."""
import collections
import re
import sys
import xml.etree.ElementTree as ET

root = ET.parse(sys.argv[1]).getroot()
ids = {e.attrib["id"]: e for e in root.iter() if "id" in e.attrib}
cols = [c.find("mnemonic").text for c in root.iter("col")]


def union(spans):
    total = last = 0
    for a, b in sorted(spans):
        if b > last:
            total += b - max(a, last)
            last = b
    return total


rows = []
for row in root.iter("row"):
    d = {c: ids.get(x.attrib["ref"]) if "ref" in x.attrib else x for c, x in zip(cols, row)}
    said = lambda k: d[k].attrib.get("fmt", "") if d.get(k) is not None else ""
    if said("channel-name") != "GFX":
        continue
    a = int(d["start"].text)
    label = re.sub(r"^\(wgpu internal\) Signal:|^batch:|^upload:", "", said("event-label").split(" ( ")[0].strip()).split(":")[0]
    rows.append((a, a + int(d["duration"].text), said("process").split(" (")[0], label, said("encoder-id")))
if not rows:
    sys.exit("nothing of the GPU's in it")
# The trace's own beginning and end aside.
lo, hi = min(r[0] for r in rows) + 3e8, max(r[1] for r in rows) - 3e8
rows = [r for r in rows if lo <= r[0] < hi]
ours = [r for r in rows if r[2] == "wc3-run"]
if not ours:
    sys.exit("nothing of wc3-run's in it")
seen, who, by = collections.defaultdict(set), collections.defaultdict(list), collections.defaultdict(list)
for a, b, process, label, encoder in rows:
    who[process].append((a, b))
    if process == "wc3-run":
        seen[label].add(encoder)
        by[label].append((a, b))
# What's once a frame.
frames = max([1] + [len(seen[k]) for k in ("the picture", "sky", "the sun's shadows", "fog of war")])
print(f"{(hi - lo) / 1e9:.2f} s, {frames} frames; the GPU busy {100 * union([r[:2] for r in rows]) / (hi - lo):.0f}%: " + ", ".join(f"{k or '?'} {100 * union(v) / (hi - lo):.0f}%" for k, v in sorted(who.items(), key=lambda x: -union(x[1]))[:4]))
print(f"wc3-run: {union([r[:2] for r in ours]) / frames / 1e6:.2f} ms of the GPU a frame")
for k, v in sorted(by.items(), key=lambda x: -union(x[1]))[:20]:
    print(f"  {union(v) / frames / 1e6:6.2f} ms  {k}")
