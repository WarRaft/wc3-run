#!/usr/bin/env python3
"""unwind.py <game.dll> asm=<listing>: Game.dll's unwind funclets (what the C++ runtime
calls with the frame's EBP to destroy a local when an exception passes),
as src/game/unwind_sites.rs: (address, kind, d, k, d2, target). Their
code:

  mov ecx, [ebp+d] / lea ecx, [ebp+d]   (kind 0 / 1; disp8 or disp32)
  [add ecx, k]
  jmp T                                  (a destructor: its EAX, EDX)

  mov eax, [ebp+d]; push eax; mov ecx, [ebp+d2]; push ecx   (kind 2)
  call T; add esp, 8; ret                (T(*(ebp+d2), *(ebp+d)), cdecl)

Of any contract: the analysis's ENTRY and EXIT here are T's (the jump
followed into its body) and the tail jump itself, which ours makes too;
nothing may branch into the 5 bytes our jump takes but the start (the
branches read from the code by `objdump`'s listing, `asm=` the file).
Not replaced by other families."""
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


def ebp(b, k, op, reg):
    # op r, [ebp+disp8/32] (r: reg): (disp, length) or None
    if b[k] != op:
        return None
    m = b[k + 1]
    if (m >> 3) & 7 != reg or m & 7 != 5:
        return None
    if m >> 6 == 1:
        return struct.unpack_from('<b', b, k + 2)[0] & 0xFFFFFFFF, 3
    if m >> 6 == 2:
        return struct.unpack_from('<I', b, k + 2)[0], 6
    return None


def parse(at):
    b = code(at, 40)
    if b is None:
        return None
    for kind, op in ((0, 0x8B), (1, 0x8D)):
        e = ebp(b, 0, op, 1)
        if e is None:
            continue
        dd, k = e
        add = 0
        if b[k:k + 2] == b'\x83\xC1':
            add = struct.unpack_from('<b', b, k + 2)[0] & 0xFFFFFFFF
            k += 3
        elif b[k:k + 2] == b'\x81\xC1':
            add = struct.unpack_from('<I', b, k + 2)[0]
            k += 6
        if b[k] != 0xE9:
            return None
        t = (at + k + 5 + struct.unpack_from('<i', b, k + 1)[0]) & 0xFFFFFFFF
        return kind, dd, add, 0, t, k + 5
    e = ebp(b, 0, 0x8B, 0)
    if e is None:
        return None
    d1, k = e
    if b[k] != 0x50:
        return None
    k += 1
    e = ebp(b, k, 0x8B, 1)
    if e is None:
        return None
    d2, n2 = e
    k += n2
    if b[k] != 0x51 or b[k + 1] != 0xE8:
        return None
    t = (at + k + 6 + struct.unpack_from('<i', b, k + 2)[0]) & 0xFFFFFFFF
    k += 6
    if b[k:k + 4] != b'\x83\xC4\x08\xC3':
        return None
    return 2, d1, 0, d2, t, k + 4


import re
targets = set()
if len(sys.argv) > 2:
    for l in open(sys.argv[2].split('=', 1)[1]):
        m = re.search(r'\t(j[a-z]+|call[a-z]*)\s+0x([0-9a-f]{8})', l)
        if m:
            targets.add(int(m.group(2), 16))
else:
    sys.exit('unwind.py <game.dll> asm=<objdump listing>')
here = os.path.dirname(os.path.abspath(__file__))
out = []
for l in open(os.path.join(here, '..', 'inventory', 'game.dll', 'functions.tsv')):
    if l.startswith('#'):
        continue
    r = l.rstrip('\n').split('\t')
    if len(r) < 19 or r[13] not in ('', 'replaced'):
        continue
    at, size = int(r[0], 16), int(r[1])
    p = parse(at)
    if p is None or p[5] > size or p[5] < 5 or any(at + i in targets for i in range(1, 5)):
        continue
    out.append((at,) + p[:5])
out.sort()
print("//! The unwind funclets of `unwind.rs`: (address, kind, d, k, d2,")
print("//! target), read from the DLL's code by `tools/unwind.py <game.dll>`.")
print()
print("pub const SITES: &[(u32, u8, u32, u32, u32, u32)] = &[")
for at, kind, dd, add, d2, t in out:
    print(f"    (0x{at:08X}, {kind}, 0x{dd:X}, 0x{add:X}, 0x{d2:X}, 0x{t:08X}),")
print("];")
print(len(out), file=sys.stderr)
