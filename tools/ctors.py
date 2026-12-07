#!/usr/bin/env python3
"""ctors.py <game.dll>: Game.dll's constructors that call their base's and
store constants (the vtable ...), as src/game/ctors_sites.rs: (address,
the base's constructor, the stores). Their code:

  push esi; mov esi, ecx; call B      (B: the base's, a thiscall)
  mov dword [esi+o], c                (any number: o 0, disp8, disp32)
  mov eax, esi; pop esi; ret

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
    b = code(at, 256)
    if b is None or b[:4] != b'\x56\x8B\xF1\xE8':
        return None
    f = (at + 8 + struct.unpack_from('<i', b, 4)[0]) & 0xFFFFFFFF
    k, stores = 8, []
    while True:
        if b[k:k + 2] == b'\xC7\x06':
            stores.append((0, struct.unpack_from('<I', b, k + 2)[0]))
            k += 6
        elif b[k:k + 2] == b'\xC7\x46':
            stores.append((b[k + 2], struct.unpack_from('<I', b, k + 3)[0]))
            k += 7
        elif b[k:k + 2] == b'\xC7\x86':
            stores.append((struct.unpack_from('<I', b, k + 2)[0], struct.unpack_from('<I', b, k + 6)[0]))
            k += 10
        else:
            break
    if not stores or b[k:k + 4] != b'\x8B\xC6\x5E\xC3':
        return None
    if any(o >= 0x1000 for o, _ in stores):
        return None
    return f, stores, k + 4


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
    if p is None or p[2] > size:
        continue
    out.append((at,) + p[:2])
out.sort()
print("//! The constructors of `ctors.rs`: (address, the base's constructor,")
print("//! the stores (offset, constant)), read from the DLL's code by")
print("//! `tools/ctors.py <game.dll>`.")
print()
print("pub const SITES: &[(u32, u32, &[(u32, u32)])] = &[")
for at, f, st in out:
    print(f"    (0x{at:08X}, 0x{f:08X}, &[{', '.join(f'(0x{o:X}, 0x{c:08X})' for o, c in st)}]),")
print("];")
print(len(out), file=sys.stderr)
