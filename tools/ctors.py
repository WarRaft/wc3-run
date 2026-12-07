#!/usr/bin/env python3
"""ctors.py <game.dll>: Game.dll's constructors that call their base's and
store constants (the vtable ...), as src/game/ctors_sites.rs: (address,
the base's constructor, the stores). Their code:

  push esi; mov esi, ecx; call B      (B: the base's, a thiscall)
  then any number of (o 0, disp8, disp32; r EAX, ECX, EDX):
    mov dword [esi+o], c     Store(o, c)
    mov r, [g]               Load(r, g)
    mov [esi+o], r           StoreReg(o, r) (r set since the call)
    xor r, r / mov r, c      Set(r, c)
  mov eax, esi; pop esi; ret          (or pop esi; ret: EAX as left)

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


REG = {0: 'eax', 1: 'ecx', 2: 'edx'}


def parse(at):
    b = code(at, 256)
    if b is None or b[:4] != b'\x56\x8B\xF1\xE8':
        return None
    f = (at + 8 + struct.unpack_from('<i', b, 4)[0]) & 0xFFFFFFFF
    k, ops = 8, []
    # Registers defined since the call (EAX, ECX, EDX: 0, 1, 2).
    known = set()

    def disp(m):
        # [esi], [esi+disp8], [esi+disp32]: (offset, length)
        mod, rm = m >> 6, m & 7
        if rm != 6:
            return None
        if mod == 0:
            return 0, 1
        if mod == 1:
            return b[k + 2], 2
        if mod == 2:
            return struct.unpack_from('<I', b, k + 2)[0], 5
        return None
    while True:
        op = b[k]
        if op == 0xC7 and (b[k + 1] >> 3) & 7 == 0:
            dd = disp(b[k + 1])
            if dd is None:
                return None
            o, n = dd
            ops.append((0, o, struct.unpack_from('<I', b, k + 1 + n)[0]))
            k += 1 + n + 4
        elif op == 0x89 and (b[k + 1] >> 3) & 7 in known:
            dd = disp(b[k + 1])
            if dd is None:
                return None
            o, n = dd
            ops.append((2, o, (b[k + 1] >> 3) & 7))
            k += 1 + n
        elif op == 0x33 and b[k + 1] >> 6 == 3 and b[k + 1] & 7 == (b[k + 1] >> 3) & 7 and b[k + 1] & 7 in REG:
            r = b[k + 1] & 7
            ops.append((3, r, 0))
            known.add(r)
            k += 2
        elif op in (0xB8, 0xB9, 0xBA):
            r = op - 0xB8
            ops.append((3, r, struct.unpack_from('<I', b, k + 1)[0]))
            known.add(r)
            k += 5
        elif op == 0xA1 or (op == 0x8B and b[k + 1] in (0x0D, 0x15)):
            r = 0 if op == 0xA1 else (b[k + 1] >> 3) & 7
            n = 1 if op == 0xA1 else 2
            ops.append((1, r, struct.unpack_from('<I', b, k + n)[0]))
            known.add(r)
            k += n + 4
        else:
            break
    if any(o[0] in (0, 2) and o[1] >= 0x1000 for o in ops):
        return None
    if b[k:k + 4] == b'\x8B\xC6\x5E\xC3':
        return f, ops, k + 4, 1
    if b[k:k + 2] == b'\x5E\xC3':
        return f, ops, k + 2, 0
    return None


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
    out.append((at, p[0], p[1], p[3]))
out.sort()
print("//! The constructors of `ctors.rs`: (address, the base's constructor,")
print("//! the ops, this back in EAX), read from the DLL's code by")
print("//! `tools/ctors.py <game.dll>`.")
print()
print("use super::ctors::Op::{self, *};")
print()
print("pub const SITES: &[(u32, u32, &[Op], bool)] = &[")
names = {0: 'Store', 1: 'Load', 2: 'StoreReg', 3: 'Set'}
for at, f, ops, this in out:
    print(f"    (0x{at:08X}, 0x{f:08X}, &[{', '.join(f'{names[o[0]]}(0x{o[1]:X}, 0x{o[2]:X})' for o in ops)}], {'true' if this else 'false'}),")
print("];")
print(len(out), file=sys.stderr)
