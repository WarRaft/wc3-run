#!/usr/bin/env python3
"""pooldel.py <game.dll>: Game.dll's deletes into a static pool, as
src/game/pooldel_sites.rs: (address, the vtable's offset, its argument,
the pool, its Free, Free's two last arguments). Their code (stdcall, the
object on the stack):

  push esi; mov esi, [esp+8]
  mov eax, [esi]; mov edx, [eax+v]; push a; mov ecx, esi; call edx
                                (the object's destructor, EDX its address)
  push p1; push p2; push esi; call K   (K: `mov eax, C; ret`)
  mov ecx, eax; [add ecx, d;] call Y   (Y: the pool's Free, stdcall 3)
  pop esi; ret 4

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
    b = code(at, 64)
    if b is None or b[:9] != bytes.fromhex('568b7424088b068b50'):
        return None
    v = b[9]
    if b[10] != 0x6A or b[12:16] != bytes.fromhex('8bceffd2'):
        return None
    a = b[11]
    if b[16] != 0x6A or b[18] != 0x6A or b[20:22] != b'\x56\xE8':
        return None
    p1, p2 = b[17], b[19]
    kf = (at + 26 + struct.unpack_from('<i', b, 22)[0]) & 0xFFFFFFFF
    kc = code(kf, 6)
    if kc is None or kc[0] != 0xB8 or kc[5] != 0xC3:
        return None
    c = struct.unpack_from('<I', kc, 1)[0]
    k = 26
    if b[k:k + 2] != b'\x8B\xC8':
        return None
    k += 2
    if b[k:k + 2] == b'\x83\xC1':
        c = (c + struct.unpack_from('<b', b, k + 2)[0]) & 0xFFFFFFFF
        k += 3
    elif b[k:k + 2] == b'\x81\xC1':
        c = (c + struct.unpack_from('<I', b, k + 2)[0]) & 0xFFFFFFFF
        k += 6
    if b[k] != 0xE8:
        return None
    y = (at + k + 5 + struct.unpack_from('<i', b, k + 1)[0]) & 0xFFFFFFFF
    k += 5
    if b[k:k + 4] != b'\x5E\xC2\x04\x00':
        return None
    sx = lambda x: x - 256 if x >= 128 else x
    return v, sx(a) & 0xFFFFFFFF, c, y, sx(p2) & 0xFFFFFFFF, sx(p1) & 0xFFFFFFFF, k + 4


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
    if p is None or p[6] > size:
        continue
    out.append((at,) + p[:6])
out.sort()
print("//! The deletes into a static pool of `pooldel.rs`: (address, the")
print("//! destructor's offset in the vtable, its argument, the pool, its Free,")
print("//! Free's second and third arguments), read from the DLL's code by")
print("//! `tools/pooldel.py <game.dll>`.")
print()
print("pub const SITES: &[(u32, u32, u32, u32, u32, u32, u32)] = &[")
for at, v, a, c, y, p2, p1 in out:
    print(f"    (0x{at:08X}, 0x{v:X}, 0x{a:X}, 0x{c:08X}, 0x{y:08X}, 0x{p2:X}, 0x{p1:X}),")
print("];")
print(len(out), file=sys.stderr)
