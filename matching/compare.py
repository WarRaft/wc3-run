#!/usr/bin/env python3
# A function of an .obj (COFF, cl.exe /Gy: one section a function) against
# Game.dll's bytes at its address, a relocation's four bytes taken as the
# same (they're where the linker puts addresses).
#   matching/compare.py <game.dll> <file.obj> <symbol> <address>
import struct, sys
dll, obj, sym, at = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4], 16)
o = open(obj, 'rb').read()
nsec, _, symoff, nsym = struct.unpack_from('<HHIII', o, 2)[0], 0, *struct.unpack_from('<II', o, 8)
nsec = struct.unpack_from('<H', o, 2)[0]
secs = []
for i in range(nsec):
    s = 20 + 40 * i
    name = o[s:s + 8].rstrip(b'\0')
    size, raw, rel, _, nrel = struct.unpack_from('<IIIIH', o, s + 16)
    secs.append((name, size, raw, rel, nrel))
strtab = symoff + 18 * nsym
def symname(i):
    e = o[symoff + 18 * i: symoff + 18 * i + 18]
    if e[:4] == b'\0\0\0\0':
        p = strtab + struct.unpack_from('<I', e, 4)[0]
        return o[p:o.index(b'\0', p)].decode()
    return e[:8].rstrip(b'\0').decode()
i = 0
found = None
names = []
while i < nsym:
    e = o[symoff + 18 * i: symoff + 18 * i + 18]
    n = symname(i)
    value, secno, typ, cls, aux = struct.unpack_from('<IhHBB', e, 8)
    if typ == 0x20 and secno > 0:
        names.append(n)
    if n == sym and secno > 0:
        found = (secno, value)
    i += 1 + aux
if not found:
    sys.exit(f"{sym} not in {obj}: {names}")
name, size, raw, rel, nrel = secs[found[0] - 1]
code = o[raw:raw + size][found[1]:]
masked = set()
for k in range(nrel):
    va = struct.unpack_from('<I', o, rel + 10 * k)[0] - found[1]
    masked.update(range(va, va + 4))
b = open(dll, 'rb').read()
pe = struct.unpack_from('<I', b, 0x3c)[0]
base = struct.unpack_from('<I', b, pe + 52)[0]
nsec2 = struct.unpack_from('<H', b, pe + 6)[0]; opt = struct.unpack_from('<H', b, pe + 20)[0]
off = None
for k in range(nsec2):
    vs, va, rs, rp = struct.unpack_from('<IIII', b, pe + 24 + opt + 40 * k + 8)
    if va <= at - base < va + rs:
        off = rp + at - base - va
orig = b[off:off + len(code)]
diff = [k for k in range(len(code)) if k not in masked and code[k] != orig[k]]
print(f"{sym}: {len(code)} bytes, {len(masked) // 4} relocations, {'THE SAME' if not diff else f'{len(diff)} bytes differ, first at +{diff[0]:#x}'}")
if diff:
    print('ours :', code.hex(' '))
    print('game :', orig.hex(' '))
