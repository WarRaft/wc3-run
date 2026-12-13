#!/usr/bin/env python3
"""The table of the game's own frames, for the Console view of the editor
(wc3-rs editor/src/game-frames.txt), of what tests/maps/game-frames.sh and
the inspector's tree (fdf-models.sh <game> <tree> game-frames: all.json) found.

  python3 -I tests/maps/game-frames.py <game-frames.sh's out> <all.json> > game-frames.txt

A line a frame, its fields by `;`: its place (`0` the GameUI, `1` ConsoleUI;
`0.3` the fourth in it), its class, a simple frame's `S` or `F`, its level,
its origin frame (`SYSTEM_BUTTON 1`), name, context, width, height, shown,
enabled, alpha, value, text; `?` what changes with what's picked; a `+`
after the place: more may be put in it; a `!`: not there in the map's
initialization (nor any under it: their places are after it)."""
import json, os, re, sys

out, tree = sys.argv[1:3]
here = os.path.dirname(os.path.abspath(__file__))
jvm = os.path.join(here, '../../jvm.j')
kinds = {int(n): k for k, n in re.findall(r'ORIGIN_FRAME_(\w+)\s*=\s*ConvertOriginFrameType\((\d+)\)', open(jvm, encoding='utf-8').read())}
turns = {}
for t in ['init', 'start', 'none', 'unit', 'hero', 'building']:
    rows = [l.rstrip('\n').split(';', 11) for l in open(f'{out}/{t}.txt', encoding='utf-8')]
    turns[t] = {r[0]: r for r in rows if r[0] != 'parents'}
nodes = json.load(open(tree, encoding='utf-8'))
kids = {}
for n in nodes:
    if n['layer'] is None:
        kids.setdefault(n['parent'], []).append(n)
ids = {n['id'] for n in nodes}
found = {}

def walk(place, n):
    found[place] = n
    start = turns['start']
    # (A simple frame's are by its own, not among the other's.)
    mine = [k for k in kids.get(n['id'], []) if k['simple'] == n['simple']]
    rows = [start[at] for at in (f'{place}.{i}' for i in range(int(start[place][4])))]
    for i, r in enumerate(rows):
        def like(k):
            return (k['name'] or '') == r[2] and (not r[2] or str(k['context']) == r[3]) and abs(k['size'][0] - float(r[5])) < 1e-3 and abs(k['size'][1] - float(r[6])) < 1e-3
        if n['simple']:
            # (The tree has them as they're drawn: the class alone is asked.)
            k = next((k for k in mine if like(k)), None) or next(k for k in mine if not k['name'] and not r[2])
            mine.remove(k)
        else:
            k = mine[i]
            assert (k['name'] or '') == r[2], (r, k['name'])
        walk(f'{place}.{i}', k)

walk('0', next(n for n in nodes if n['class'] == 'CGameUI'))
walk('1', next(n for n in nodes if n['name'] == 'ConsoleUI'))
# What's in the bars changes with what's picked, with the heroes had.
bars = ('1.2.', '1.3.', '1.6.', '1.7.')
first = turns.pop('init')
def there(place):
    """Whether it's in the map's initialization already."""
    up = place
    while up and up in first and first[up][1:4] == turns['start'][up][1:4]:
        up = up.rpartition('.')[0]
    return not up
for place, r in turns['start'].items():
    all_ = [t[place] for t in turns.values()]
    def same(i):
        return r[i] if all(a[i] == r[i] for a in all_) else '?'
    n = found[place]
    number = int(r[1])
    origin = f'{kinds[(number - 1) // 256]} {(number - 1) % 256}' if number < 0x10000 else ''
    changes = place.startswith(bars)
    more = '+' if same(4) == '?' or place.startswith('1.2.') else ''
    if not there(place):
        more = '!'
    elif first[place][4] != r[4]:
        more = '+'
    print(';'.join([place + more, n['class'], 'S' if n['simple'] else 'F', str(n['level']), origin, r[2], r[3], same(5), same(6), '?' if changes else same(7), '?' if changes else same(8), same(9), '?' if changes else same(10), same(11)]))
