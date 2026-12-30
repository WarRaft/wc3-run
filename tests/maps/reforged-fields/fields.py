#!/usr/bin/env python3
"""src/table.j: a line of the test for each of an ability's fields that
Reforged or UjAPI has a constant of, by an ability that has it.
  fields.py <a folder with the game's Units/AbilityMetaData.slk, AbilityData.slk>"""
import os, re, sys

here = os.path.dirname(os.path.abspath(__file__))

def slk(path):
    rows, x, y = {}, 0, 0
    for line in open(path, encoding='utf-8', errors='replace'):
        if line.startswith('C;'):
            k = None
            for f in re.findall(r'(?:"(?:[^"])*"|[^;])+', line.rstrip('\r\n')[2:]):
                if f[0] == 'X': x = int(f[1:])
                elif f[0] == 'Y': y = int(f[1:])
                elif f[0] == 'K': k = f[1:].strip('"')
            if k is not None: rows.setdefault(y, {})[x] = k
    head = rows[1]
    return [{head[c]: v for c, v in r.items() if c in head} for y, r in sorted(rows.items()) if y > 1]

units = os.path.join(sys.argv[1], 'Units')
meta = {m['ID']: m for m in slk(os.path.join(units, 'AbilityMetaData.slk')) if 'ID' in m}
data = {a.get('alias'): a for a in slk(os.path.join(units, 'AbilityData.slk'))}
bases = {}
for a in data.values(): bases.setdefault(a.get('code'), a.get('alias'))
# An ability the game itself doesn't let be given so, or that takes the unit.
NOT = {'Agld', 'Abgm', 'Aegm', 'Abli', 'Amin', 'Aloc'}
out, fields = [], []
for l in open(os.path.join(here, '../../../inventory/api/globals.tsv')):
    f = l.rstrip('\n').split('\t')
    m = re.match(r"ability(boolean|integer|real|string)(level|)field Convert\w+\('(.{4})'\)", f[4]) if len(f) > 4 else None
    if m: fields.append((f[0], m[1], m[2] != '', m[3]))
for i, (name, kind, level, code) in enumerate(fields):
    m = meta.get(code)
    of = [c for c in (m or {}).get('useSpecific', '').split(',') if c]
    ability = next((c for c in of if c in data and c not in NOT), None) or next((bases[c] for c in of if c in bases and c not in NOT), None) or (of[0] if of else 'AHbz')
    if code in ('aub1', 'auu1', 'aut1', 'auar', 'aubx', 'auby'): ability = 'AEim'
    what = (m or {}).get('type', '')
    text = {'unitCode': 'hpea', 'unitList': 'hpea,hfoo', 'abilCode': 'AHhb', 'abilityList': 'AHhb,AHtc', 'heroAbilityList': 'AHhb,AHtc', 'orderString': 'holybolt', 'unitRace': 'orc', 'icon': 'ReplaceableTextures\\\\\\\\CommandButtons\\\\\\\\BTNFootman.blp', 'modelList': 'Abilities\\\\\\\\Spells\\\\\\\\Human\\\\\\\\Heal\\\\\\\\HealTarget.mdl', 'lightningList': 'CLPB', 'soundLabel': 'HolyBolt'}.get(what, 'a text').replace('\\\\\\\\', '\\\\')
    call = f"Try{kind.capitalize()}{'Level' if level else ''}"
    more = f', "{text}"' if kind == 'string' else ", 'hpea'" if what in ('unitCode', 'unitList') else ", 'AHhb'" if what == 'abilCode' else ', 0' if kind == 'integer' else ''
    out.append(f"        call {call}(\"{name}\", '{ability}', '{code}'{more})")
with open(os.path.join(here, 'src/table.j'), 'w') as t:
    t.write('// Made by fields.py: each constant of an ability\'s fields, got, set, got.\nlibrary ReforgedTable requires ReforgedTry\n')
    n = 0
    for i in range(0, len(out), 30):
        t.write(f'\n    public function F{n} takes nothing returns nothing\n' + '\n'.join(out[i:i + 30]) + '\n    endfunction\n')
        n += 1
    t.write('\n    // A part a tick of a timer: all at once is some seconds of one turn.\n    globals\n        private integer part = 0\n    endglobals\n\n    public function Next takes nothing returns nothing\n        set part = part + 1\n')
    for i in range(n): t.write(f'        if part == {i + 1} then\n            call F{i}()\n        endif\n')
    t.write('    endfunction\n\nendlibrary\n')
