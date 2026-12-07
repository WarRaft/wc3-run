#!/usr/bin/env python3
"""class-chains.py <game.dll>: Game.dll's chains of `mov eax,[esp+4]; push
eax; call parent; add eax, N; ret 4` (a class's number: its parent's plus
N) down to a root `xor eax, eax; ret 4`, as src/game/chains_sites.rs:
every function of one whose chain ends at a root, its contract clean
(inventory/game.dll/functions.tsv)."""
import os, struct, sys
d = open(sys.argv[1], 'rb').read()
pe = struct.unpack_from('<I', d, 0x3c)[0]
n = struct.unpack_from('<H', d, pe + 6)[0]
opt = struct.unpack_from('<H', d, pe + 20)[0]
base = struct.unpack_from('<I', d, pe + 52)[0]
secs = [struct.unpack_from('<IIII', d, pe + 24 + opt + 40 * i + 8) for i in range(n)]
here = os.path.dirname(os.path.abspath(__file__))
rows = {int(r[0], 16): r for r in (l.rstrip('\n').split('\t') for l in open(os.path.join(here, '..', 'inventory', 'game.dll', 'functions.tsv')) if not l.startswith('#'))}
def code(at, k):
    a = at - base
    for vs, va, rs, raw in secs:
        if va <= a < va + vs:
            return d[raw + a - va: raw + a - va + k]
    return b''
ROOT = bytes([0x33, 0xC0, 0xC2, 0x04, 0x00])
def link(at):
    b = code(at, 16)
    if b[:6] == bytes([0x8B, 0x44, 0x24, 0x04, 0x50, 0xE8]) and b[10:12] == bytes([0x83, 0xC0]) and b[13:16] == bytes([0xC2, 0x04, 0x00]):
        return (at + 10 + struct.unpack_from('<i', b, 6)[0]) & 0xffffffff, b[12]
    return None
def value(at, seen=0):
    if seen > 64:
        return None
    if code(at, 5) == ROOT:
        return 0
    l = link(at)
    if not l:
        return None
    v = value(l[0], seen + 1)
    return None if v is None else v + l[1]
clean = lambda a: a in rows and len(rows[a]) > 17 and rows[a][17] == ''
roots, links = [], []
for a in sorted(rows):
    if not clean(a):
        continue
    if code(a, 5) == ROOT:
        roots.append(a)
    elif link(a) and value(a) is not None:
        links.append(a)
print("//! The class-number chains of `chains.rs`: their roots (`xor eax, eax;")
print("//! ret 4`) and links (a parent's plus N). Made by `tools/class-chains.py`.")
for name, v in (('ROOTS', roots), ('LINKS', links)):
    print()
    print(f'pub const {name}: &[u32] = &[')
    for k in range(0, len(v), 8):
        print('    ' + ' '.join(f'0x{x:08X},' for x in v[k:k + 8]))
    print('];')
print(f'// roots {len(roots)}, links {len(links)}', file=sys.stderr)
