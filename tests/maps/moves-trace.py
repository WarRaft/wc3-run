#!/usr/bin/env python3
"""What the game's units on their way do, tick by tick, of a run with probes:

    WC3RUN_PROBE=6f483303:7,6f49bbe8:5,6f49bc71:7,6f49b430:6,6f49de90:6,6f49e020:8 \\
    WC3RUN_PROBE_MEM=ebx+0:8 tests/maps/steps.sh <game> <out> code-formation
    python3 -I tests/maps/moves-trace.py <out>/log.txt [scene [from to] [-p]]

Without a scene: each scene's number, first tick, how long, how many units.
With one, a line a tick (from the scene's first search): a0 asks for a way,
S0:39 searched, 39 cells looked at, W0:4 waits 4 ticks (5 with this one; 20:
told to by another), R0 looks for another way (a try less), p0 its tick (-p).
Units are numbered as they come in the scene.
"""
import re
import sys

AT = {"49bbe8": "a", "49bc71": "S", "49b430": "W", "49de90": "R", "49e020": "p"}
LINE = re.compile(r"probe game.dll\+0x(\w+): eax=\w+ ecx=(\w+) edx=(\w+) .*esi=(\w+) .*\[esp\]=\w+ \w+ (\w+)")
# Scenes are apart by more ticks than this with nothing done.
APART = 25


def events(path):
    tick = 0
    for line in open(path, errors="replace"):
        m = LINE.match(line)
        if not m:
            continue
        at, ecx, edx, esi, arg = m.groups()
        if at == "483303":
            tick += 1
        elif at in AT:
            kind = AT[at]
            many = {"S": edx, "W": arg}.get(kind)
            yield tick, kind, esi if kind == "S" else ecx, many and int(many, 16)


def main():
    args = [a for a in sys.argv[1:] if a != "-p"]
    if not args:
        sys.exit(__doc__)
    scenes, last = [], None
    for e in events(args[0]):
        if last is None or e[0] - last > APART:
            scenes.append([])
        scenes[-1].append(e)
        last = e[0]
    if len(args) < 2:
        for i, s in enumerate(scenes):
            print(i, s[0][0], s[-1][0] - s[0][0], len({e[2] for e in s}))
        return
    scene = scenes[int(args[1])]
    start, end = (int(args[2]), int(args[3])) if len(args) > 3 else (0, 1 << 30)
    ids, ticks = {}, {}
    for tick, kind, who, many in scene:
        n = ids.setdefault(who, len(ids))
        if kind != "p" or "-p" in sys.argv:
            ticks.setdefault(tick - scene[0][0], []).append(f"{kind}{n}" + (f":{many}" if many is not None else ""))
    for t in sorted(ticks):
        if start <= t < end:
            print(t, *ticks[t])


main()
