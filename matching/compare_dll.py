#!/usr/bin/env python3
# A function linked into a test DLL (link /LTCG) against Game.dll's at its
# address: the original's length (to its int3 padding), the test DLL's
# relocations taken as the same.
#   matching/compare_dll.py <game.dll> <test.dll> <test.map> <symbol> <address>
import struct, sys, re
dll, test, mapf, sym, at = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], int(sys.argv[5], 16)
def pe(b):
    p = struct.unpack_from('<I', b, 0x3c)[0]
    base = struct.unpack_from('<I', b, p + 52)[0]
    n = struct.unpack_from('<H', b, p + 6)[0]; opt = struct.unpack_from('<H', b, p + 20)[0]
    secs = [struct.unpack_from('<IIII', b, p + 24 + opt + 40 * k + 8) for k in range(n)]
    reloc = struct.unpack_from('<II', b, p + 24 + 96 + 8 * 5)
    return base, secs, reloc
def off(secs, rva):
    for vs, va, rs, rp in secs:
        if va <= rva < va + max(vs, rs):
            return rp + rva - va
g = open(dll, 'rb').read(); gb, gs, _ = pe(g)
t = open(test, 'rb').read(); tb, ts, (rrva, rsize) = pe(t)
m = [l for l in open(mapf, errors='replace') if f' {sym} ' in l]
if not m:
    sys.exit(f'{sym} not in {mapf}')
tva = int(m[0].split()[2], 16)
go = off(gs, at - gb)
end = go
while not (g[end] == 0xCC and g[end + 1] == 0xCC) and end - go < 0x4000:
    end += 1
orig = g[go:end]
# a function ends in ret: the original's length taken to its last byte before padding
to = off(ts, tva - tb)
ours = t[to:to + len(orig)]
masked = set()
p = off(ts, rrva)
q = p
while rrva and q < p + rsize:
    page, size = struct.unpack_from('<II', t, q)
    if size < 8: break
    for k in range((size - 8) // 2):
        e = struct.unpack_from('<H', t, q + 8 + 2 * k)[0]
        if e >> 12 == 3:
            r = tb + page + (e & 0xFFF) - tva
            if 0 <= r < len(orig):
                masked.update(range(r, r + 4))
    q += size
diff = [k for k in range(len(orig)) if k not in masked and ours[k] != orig[k]]
print(f"{sym}: {len(orig)} bytes, {len(masked) // 4} relocations, {'THE SAME' if not diff else f'{len(diff)} bytes differ, first at +{diff[0]:#x}'}")
if diff and '-v' in sys.argv:
    print('ours :', ours.hex(' ')); print('game :', orig.hex(' '))
