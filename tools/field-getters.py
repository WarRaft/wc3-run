#!/usr/bin/env python3
"""field-getters.py <game.dll>: Game.dll's getters of an object's data
field by id (src/game/object_fields.rs's shape): `push ecx; lea eax,[esp];
mov [esp],ecx; push eax; mov ecx,eax; call FourCC_Hash; push eax; mov ecx,
TABLE; call <a TSHashTable_PtrKey>; test eax,eax; je; mov eax,[eax+off];
pop ecx; ret`. Prints `address table offset` for each (the PtrKey callee
one of inventory/game.dll's 6f264d50 twins); with --rust, as
src/game/object_fields_sites.rs (the sites by table)."""
import os, struct, sys
rust = '--rust' in sys.argv
d = open([a for a in sys.argv[1:] if a != '--rust'][0], 'rb').read()
found = []
pe = struct.unpack_from('<I', d, 0x3c)[0]
n = struct.unpack_from('<H', d, pe + 6)[0]
opt = struct.unpack_from('<H', d, pe + 20)[0]
base = struct.unpack_from('<I', d, pe + 52)[0]
here = os.path.dirname(os.path.abspath(__file__))
rows = [l.rstrip('\n').split('\t') for l in open(os.path.join(here, '..', 'inventory', 'game.dll', 'functions.tsv')) if not l.startswith('#')]
ptrkey = {int(r[0], 16) for r in rows if len(r) > 16 and r[16].split('x')[0] == '6f264d50'}
starts = {int(r[0], 16) for r in rows}
for i in range(n):
    vs, va, rs, raw = struct.unpack_from('<IIII', d, pe + 24 + opt + 40 * i + 8)
    if struct.unpack_from('<I', d, pe + 24 + opt + 40 * i + 36)[0] & 0x20 == 0:
        continue
    sec = d[raw:raw + rs]
    pre = bytes([0x51, 0x8D, 0x04, 0x24, 0x89, 0x0C, 0x24, 0x50, 0x8B, 0xC8, 0xE8])
    k = sec.find(pre)
    while k >= 0:
        at = base + va + k
        b = sec[k:k + 48]
        call1 = (at + 0xF + struct.unpack_from('<i', b, 0xB)[0]) & 0xffffffff
        ok = at in starts and call1 == 0x6F4C8520 and b[0xF] == 0x50 and b[0x10] == 0xB9 and b[0x15] == 0xE8
        if ok:
            table = struct.unpack_from('<I', b, 0x11)[0]
            call2 = (at + 0x1A + struct.unpack_from('<i', b, 0x16)[0]) & 0xffffffff
            # test eax,eax; je short; mov eax,[eax+disp8|disp32]; pop ecx; ret; xor eax,eax; pop ecx; ret
            tail = b[0x1A:]
            if call2 in ptrkey and tail[:3] == b'\x85\xC0\x74':
                if tail[4:6] == b'\x8B\x40' and tail[7:9] == b'\x59\xC3' and tail[9:13] == b'\x33\xC0\x59\xC3':
                    found.append((at, table, tail[6]))
                elif tail[4:6] == b'\x8B\x80' and tail[10:12] == b'\x59\xC3' and tail[12:16] == b'\x33\xC0\x59\xC3':
                    found.append((at, table, struct.unpack_from("<I", tail, 6)[0]))
        k = sec.find(pre, k + 1)

if not rust:
    for at, table, off in found:
        print(f'{at:08x} {table:08x} {off:x}')
else:
    print("//! The getters of `object_fields.rs` by table (each site's table and")
    print("//! field read in its code). Made by `tools/field-getters.py --rust <game.dll>`.")
    for table in sorted({t for _, t, _ in found}):
        sites = [a for a, t, _ in found if t == table]
        print()
        print(f'pub const T{table:08X}: &[u32] = &[')
        for k in range(0, len(sites), 8):
            print('    ' + ' '.join(f'0x{x:08X},' for x in sites[k:k + 8]))
        print('];')
