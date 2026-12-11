#!/bin/sh
# jvm.j against warraft.org: what differs between the two (nothing said:
# the same). A declaration of jvm.j whose post isn't marked `jvm` (its
# `## jvm` part, `> [!PATCH] jvm <version>`) or says it otherwise; a post
# marked `jvm` that jvm.j hasn't (someone's mark: jvm.j is what jvm gives).
#   tools/jvm-site.sh [site]   (SITE: https://warraft.org)
here=$(cd "$(dirname "$0")/.." && pwd)
site=${1:-https://warraft.org}
curl -sf "$site/api/declarations/all" | python3 -I -c '
import json, re, sys
jvm = open(sys.argv[1]).read()
ours = {}
for line in jvm.splitlines():
    line = line.strip()
    m = re.match(r"(?:constant\s+)?(?:native\s+)?(?:type\s+)?(\w+)\s", line)
    if not line or line.startswith("//") or line in ("globals", "endglobals") or not m:
        continue
    words = line.split()
    name = words[words.index("native") + 1] if "native" in words else words[1] if words[0] == "type" else words[2] if words[0] == "constant" else words[1]
    ours[name] = " ".join(words)
site = {d["name"]: d for d in json.load(sys.stdin)}
marked = {n for n, d in site.items() if re.search(r"\[!PATCH\] jvm \S", d.get("text", ""))}
bad = 0
for n, decl in sorted(ours.items()):
    d = site.get(n)
    if d is None:
        print(f"{n}: no post"); bad += 1
    elif n not in marked:
        print(f"{n}: its post is not marked jvm"); bad += 1
    elif " ".join(d["declaration"].split()) != decl:
        said = d["declaration"]
        print(f"{n}: the post declares it otherwise: {said}"); bad += 1
for n in sorted(marked - set(ours)):
    print(f"{n}: marked jvm on the site, not in jvm.j"); bad += 1
sys.exit(1 if bad else 0)
' "$here/jvm.j"
