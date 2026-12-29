#!/usr/bin/env python3
"""The scripts' API side by side: 1.26a's, Reforged's, UjAPI's and ours
(`jvm.j`), into inventory/api/*.tsv, the sums on the screen.

    tools/api.py [--reforged <install>] [--ujapi <common.j>]

- 1.26a's: ../War3.mpq/extract/Scripts (common.j, Blizzard.j).
- Reforged's: read out of its install's storage by `wc3 tool casc_read`
  (its scripts are data; its program is never looked into), kept in
  target/api/<build>/, which isn't in git.
- UjAPI's: ../ujapi-test's release (`release/current`).

natives.tsv has every native Reforged has and 1.26a hasn't, or declares
otherwise: `ujapi` and `jvm` are `same` (name, types), `other` (the name, not
the types), `near` (only one of other words, in `near`: to be looked at, not
trusted) or empty; `calls`: how many of Reforged's Blizzard.j's functions
call it. types.tsv, globals.tsv, functions.tsv (Blizzard.j's) alike.
"""
import argparse, collections, json, pathlib, re, subprocess

HERE = pathlib.Path(__file__).resolve().parent.parent
WORK = HERE.parent
OUT = HERE / 'inventory/api'
Api = collections.namedtuple('Api', 'natives types globals functions')

# A native's subject, the first that fits: what's made together.
THEMES = [
    ('equipment and bags', r'Equip|Bag(ged)?(Slot)?$|Loadout|ExtendedInventory|ItemTag'),
    ('water', r'HDWater'), ('fog', r'TerrainFog|FogStyle'),
    ('doodads', r'Doodad'), ('destructables', r'Destructable'),
    ('camera', r'Camera|Cinematic(Game|Enabled)'),
    ('frames', r'Frame|HUDScale|Cursor|Tooltip'),
    ('input', r'Key|Mouse'), ('fields', r'(Boolean|Integer|Real|String)(Level)?(Array)?Field|Convert\w+Field'),
    ('skins', r'Skin'), ('effects', r'SpecialEffect|RemoveEffect|HeroGlow'),
    ('abilities', r'Abilit|Cooldown|Mana|Talent'), ('damage events', r'Damage'),
    ('sounds', r'Sound|Music|Dialogue'), ('sync and saving', r'Sync|Save|Load'),
    ('triggers', r'Trigger|Event'), ('items', r'Item'), ('groups', r'Group'),
    ('units', r'Unit|Hero'), ('players', r'Player|Race'), ('conversions', r'^Convert'),
]


def theme(name):
    return next((t for t, r in THEMES if re.search(r, name)), 'other')


def value(text):
    """A global's value, one way of writing it for all: numbers in decimal."""
    text = re.sub(r'\s+', '', text)
    text = re.sub(r'(?:\$|\b0[xX])([0-9a-fA-F]+)', lambda m: str(int(m[1], 16)), text)
    return re.sub(r'(\d\.\d*?)0+\b', r'\1', text)


def parse(*texts):
    a = Api({}, {}, {}, {})
    for text in texts:
        text = re.sub(r'/\*.*?\*/', '', text, flags=re.S)
        in_globals, body = False, None
        for line in text.splitlines():
            line = re.sub(r'"(?:\\.|[^"\\])*"', lambda m: m[0].replace('//', '/\0/'), line)
            line = line.split('//')[0].replace('/\0/', '//').strip()
            if m := re.match(r'(?:constant\s+)?(native|function)\s+(\w+)\s+takes\s+(.*?)\s+returns\s+(\w+)', line):
                args = () if m[3] == 'nothing' else tuple(x.split()[0] for x in m[3].split(','))
                if m[1] == 'native':
                    a.natives[m[2]] = (args, m[4])
                else:
                    a.functions[m[2]] = (args, m[4], body := set())
            elif line == 'endfunction':
                body = None
            elif body is not None:
                body.update(re.findall(r'\b([A-Za-z]\w*)\s*\(', line) + re.findall(r'\bfunction\s+(\w+)', line))
            elif m := re.match(r'type\s+(\w+)\s+extends\s+(\w+)', line):
                a.types[m[1]] = m[2]
            elif line in ('globals', 'endglobals'):
                in_globals = line == 'globals'
            elif in_globals and (m := re.match(r'(?:constant\s+)?(\w+)\s+(?:array\s+)?(\w+)\s*(?:=\s*(.*))?$', line)):
                a.globals[m[2]] = (m[1], value(m[3] or ''))
    return a


def read(p):
    return pathlib.Path(p).read_text(encoding='utf-8', errors='replace')


def reforged(install):
    info = [l.split('|') for l in read(install / '.build.info').splitlines()]
    build = info[1][[h.split('!')[0] for h in info[0]].index('Version')]
    to = WORK / 'target/api' / build
    to.mkdir(parents=True, exist_ok=True)
    for f in ('common.j', 'Blizzard.j', 'common.ai'):
        if not (to / f).exists():
            args = {'game': str(install), 'name': f'War3.w3mod:Scripts/{f}', 'to': str(to / f)}
            subprocess.run([WORK / 'target/debug/wc3', 'tool', 'casc_read'], input=json.dumps(args), text=True, check=True, stdout=subprocess.DEVNULL)
    return build, to


def words(name):
    return frozenset(w.lower() for w in re.findall(r'[A-Z]+(?![a-z])|[A-Z]?[a-z]+|\d+', name.removeprefix('Blz')) if w not in ('Ex', 'By', 'With', 'Of', 'Is'))


def near(name, others):
    """The native of nearly the same words, if any."""
    w = words(name)
    score = lambda o: len(w & words(o)) / len(w | words(o))
    best = max(others, key=lambda o: (score(o), -len(o)), default=None)
    return best if best and score(best) >= 0.7 else ''


def signature(s):
    return f'({", ".join(s[0])}) {s[1]}'


def has(theirs, ours):
    return '' if ours is None else 'same' if theirs == ours else 'other'


def write(name, head, rows):
    (OUT / name).write_text('\n'.join('\t'.join(map(str, r)) for r in [head, *rows]) + '\n')


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--reforged', type=pathlib.Path, default=WORK.parent / 'Warcraft III')
    ap.add_argument('--ujapi', type=pathlib.Path)
    opt = ap.parse_args()
    test = WORK / 'ujapi-test'
    tag = read(test / 'release/current').strip()
    uj_path = opt.ujapi or test / 'release' / tag / 'mpq/Scripts/common.j'
    old_dir = WORK / 'War3.mpq/extract/Scripts'
    build, new_dir = reforged(opt.reforged)
    old, new = (parse(read(d / 'common.j'), read(d / 'Blizzard.j')) for d in (old_dir, new_dir))
    uj, jvm = parse(read(uj_path)), parse(read(HERE / 'jvm.j'))
    OUT.mkdir(parents=True, exist_ok=True)

    calls = collections.Counter(c for f in new.functions.values() for c in f[2])
    rows = []
    for n, s in new.natives.items():
        if old.natives.get(n) == s:
            continue
        row = [theme(n), n, signature(s), signature(old.natives[n]) if n in old.natives else '']
        alike = []
        for a in (uj, jvm):
            h = has(s, a.natives.get(n))
            if not h and (o := near(n, a.natives.keys() - new.natives.keys())):
                h, _ = 'near', alike.append(f'{o} {signature(a.natives[o])}')
            row.append(h)
        rows.append(row + ['; '.join(dict.fromkeys(alike)), calls[n]])
    rows.sort(key=lambda r: (r[0], r[1]))
    write('natives.tsv', ['theme', 'native', 'reforged', '1.26a', 'ujapi', 'jvm', 'near', 'calls'], rows)

    write('types.tsv', ['type', 'reforged', 'ujapi', 'jvm'],
          [[t, b, uj.types.get(t, ''), jvm.types.get(t, '')] for t, b in sorted(new.types.items()) if old.types.get(t) != b])
    show = lambda g: '' if g is None else f'{g[0]} {g[1]}'
    rows_g = [[n, show(g), show(old.globals.get(n)), show(uj.globals.get(n)), show(jvm.globals.get(n))]
              for n, g in sorted(new.globals.items()) if old.globals.get(n) != g]
    write('globals.tsv', ['global', 'reforged', '1.26a', 'ujapi', 'jvm'], rows_g)
    lacks = lambda f: sorted(c for c in f[2] if c in new.natives and c not in old.natives)
    rows_f = [[n, signature(f), 'new' if n not in old.functions else 'types' if old.functions[n][:2] != f[:2] else 'calls',
               ' '.join(lacks(f)), ' '.join(c for c in lacks(f) if c not in jvm.natives)]
              for n, f in sorted(new.functions.items()) if n not in old.functions or old.functions[n] != f]
    write('functions.tsv', ['function', 'reforged', 'what', 'new natives', 'jvm lacks'], rows_f)

    print(f'1.26a, Reforged {build}, UjAPI {tag}, jvm: natives {len(old.natives)}, {len(new.natives)}, {len(uj.natives)}, {len(jvm.natives)}')
    print(f'{"":24}all ujapi  jvm both neither')
    table = collections.defaultdict(list)
    for r in rows:
        table[r[0]].append(r)
    for t, rs in [*sorted(table.items(), key=lambda x: -len(x[1])), ('all', rows)]:
        u, j = ({r[1] for r in rs if r[i] == 'same'} for i in (4, 5))
        print(f'{t:24}{len(rs):3} {len(u):5} {len(j):4} {len(u & j):4} {len(rs) - len(u | j):7}')
    print('near by words in UjAPI, to be looked at:', sum(r[4] == 'near' for r in rows), '| in types:', sum(r[4] == 'other' for r in rows))
    print('jvm natives Reforged has not:', ' '.join(sorted(jvm.natives.keys() - new.natives.keys())))
    print('jvm natives of other types than Reforged:', [n for n in jvm.natives if n in new.natives and jvm.natives[n] != new.natives[n]])
    clash = lambda a: [r[0] for r in rows_g if a.globals.get(r[0]) and a.globals[r[0]] != new.globals[r[0]]]
    print(f'globals: {len(rows_g)} new or changed; UjAPI has {sum(bool(r[3]) for r in rows_g)}, otherwise {len(clash(uj))}; jvm {sum(bool(r[4]) for r in rows_g)}, otherwise {len(clash(jvm))} {clash(jvm)}')
    print(f'Blizzard.j functions: {len(rows_f)} new or changed, {sum(bool(r[4]) for r in rows_f)} of them on natives jvm lacks')


if __name__ == '__main__':
    main()
