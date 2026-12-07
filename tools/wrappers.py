#!/usr/bin/env python3
"""wrappers.py <game.dll>: Game.dll's calls of a static object's method
(the pools' `atexit` destructors ...), as src/game/wrappers_sites.rs:
(address, object, method, arguments). Their code:

  push a; ... push z            (constants: the method's arguments)
  call K                        (K: `mov eax, C; ret`, the object's base)
  add eax, d; mov ecx, eax      (the object: C + d)
  call Y; ret                   (Y: a thiscall, its EAX returned)

Contract clean, not replaced by other families."""
import os, struct, sys
d = open(sys.argv[1], 'rb').read()
pe = struct.unpack_from('<I', d, 0x3c)[0]
n = struct.unpack_from('<H', d, pe + 6)[0]
opt = struct.unpack_from('<H', d, pe + 20)[0]
base = struct.unpack_from('<I', d, pe + 52)[0]
secs = [struct.unpack_from('<IIII', d, pe + 24 + opt + 40 * i + 8) for i in range(n)]


def code(at, k):
    a = at - base
    for vs, va, rs, raw in secs:
        if va <= a < va + vs:
            return d[raw + a - va: raw + a - va + k]


def parse(at):
    b = code(at, 48)
    k, pushed = 0, []
    while b[k] in (0x6A, 0x68):
        if b[k] == 0x6A:
            pushed.append(struct.unpack_from('<b', b, k + 1)[0] & 0xFFFFFFFF)
            k += 2
        else:
            pushed.append(struct.unpack_from('<I', b, k + 1)[0])
            k += 5
    if b[k] != 0xE8:
        return None
    kf = (at + k + 5 + struct.unpack_from('<i', b, k + 1)[0]) & 0xFFFFFFFF
    k += 5
    kc = code(kf, 6)
    if kc is None or kc[0] != 0xB8 or kc[5] != 0xC3:
        return None
    c = struct.unpack_from('<I', kc, 1)[0]
    if b[k:k + 2] == b'\x83\xC0':
        c = (c + struct.unpack_from('<b', b, k + 2)[0]) & 0xFFFFFFFF
        k += 3
    elif b[k] == 0x05:
        c = (c + struct.unpack_from('<I', b, k + 1)[0]) & 0xFFFFFFFF
        k += 5
    if b[k:k + 3] != b'\x8B\xC8\xE8':
        return None
    y = (at + k + 7 + struct.unpack_from('<i', b, k + 3)[0]) & 0xFFFFFFFF
    k += 7
    if b[k] != 0xC3:
        return None
    return c, y, pushed[::-1], k + 1


here = os.path.dirname(os.path.abspath(__file__))
out = []
for l in open(os.path.join(here, '..', 'inventory', 'game.dll', 'functions.tsv')):
    if l.startswith('#'):
        continue
    r = l.rstrip('\n').split('\t')
    if len(r) < 19 or r[17] != '' or r[13] not in ('', 'replaced'):
        continue
    at, size = int(r[0], 16), int(r[1])
    p = parse(at)
    if p is None or p[3] > size:
        continue
    out.append((at,) + p[:3])
out.sort()
print("//! The calls of a static object's method of `wrappers.rs`: (address,")
print("//! the object, the method, its arguments), read from the DLL's code by")
print("//! `tools/wrappers.py <game.dll>`.")
print()
print("pub const SITES: &[(u32, u32, u32, &[u32])] = &[")
for at, c, y, args in out:
    print(f"    (0x{at:08X}, 0x{c:08X}, 0x{y:08X}, &[{', '.join(f'0x{x:X}' for x in args)}]),")
print("];")
print(len(out), file=sys.stderr)
