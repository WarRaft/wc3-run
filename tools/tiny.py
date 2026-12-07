#!/usr/bin/env python3
"""tiny.py <game.dll>: Game.dll's tiny functions of a few shapes (the
`shape` column of inventory/game.dll/functions.tsv, pure leaves, contract
clean), their numbers read from the DLL's code, as src/game/tiny_sites.rs:
(address, kind, a, b, pop). Kinds (src/game/tiny.rs):
  0 `mov eax, a; ret [pop]`
  1 `mov dword [ecx], a; ret`
  2 `mov dword [ecx+b], a; ret`
  3 `mov eax, [esp+a]; mov [ecx+b], eax; ret pop`
  4 `mov eax, [ecx+b]; ret` (b a dword's displacement: 5 bytes before the ret)
  5 `lea eax, [ecx+b]; ret` (the same)
  6 `mov eax, [a]; ret`, 7 `mov eax, [a]; add eax, b; ret` (a global's)
  8 `mov [a], ecx; ret`
  9 `mov eax, [esp+4]; mov ecx, [a]; mov [eax], ecx; ret 4`
 10 `mov eax, [a]; and eax, b; mov [a], eax; ret`
 11 `mov dword [a], b; ret`
 14 `mov eax, ecx; ret` (this)
 15 `mov eax, [ecx+o]; shr eax, s; and eax, a; ret` (b: o | s << 16),
 16 the same with `not eax` before the and
 17 `mov ecx, [ecx+b]; mov eax, [esp+4]; mov [eax], ecx; ret 4`
 18 `mov eax, [esp+4]; mov edx, [eax]; mov [ecx+b], edx; ret 4`
 19 `mov eax, [esp+a]; ret pop`
 20 `mov al, a; ret` (`xor al, al`: 0), 21 `or eax, a; ret [pop]`,
 22 `mov ax, [ecx+b]; ret`: the caller's EAX's other bits kept (its value
    the handler's first argument: `eax`)
 23 `xor eax, eax; cmp dword [esp+4], a; sete al; ret pop`
 24 `xor eax, eax; cmp [ecx+b], eax; setne al; ret` (25 sete, 26 setg)
 27 `test ecx, ecx; jne; xor eax, eax; ret; mov eax, [ecx+b]; ret`
 28 `mov eax, [esp+4]; mov dword [eax], a; ret 4`
 29 `mov eax, [ecx+b]; mov eax, [eax+a]; ret`
 17 with a word's displacement too
 4 and 5 with a byte's displacement too
 12 `ret [pop]` (nothing), 13 `xor eax, eax; ret [pop]`: shorter than
    the 5 bytes of the jump, so only with int3 padding after them
Pure leaves, and leaves (globals) for 0 and 6 on."""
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
here = os.path.dirname(os.path.abspath(__file__))
out = []
for l in open(os.path.join(here, '..', 'inventory', 'game.dll', 'functions.tsv')):
    if l.startswith('#'):
        continue
    r = l.rstrip('\n').split('\t')
    if len(r) < 19 or r[2] not in ('pure-leaf', 'leaf') or r[17] != '' or r[13] not in ('', 'replaced', 'native', 'native,replaced'):
        continue
    leaf = r[2] == 'leaf'
    at, shape, b = int(r[0], 16), r[18], code(int(r[0], 16), 16)
    u = lambda k: struct.unpack_from('<I', b, k)[0]
    pad = lambda k: all(x == 0xCC for x in code(at, 5)[k:5])
    if shape in ('ret', 'ret #', 'xor eax,eax;ret', 'xor eax,eax;ret #'):
        k = {'ret': 1, 'ret #': 3, 'xor eax,eax;ret': 3, 'xor eax,eax;ret #': 5}[shape]
        p = struct.unpack_from('<H', b, k - 2)[0] if shape.endswith('#') else 0
        if pad(k):
            out.append((at, 13 if shape.startswith('xor') else 12, 0, 0, p))
        continue
    if leaf and shape not in ('mov eax,#;ret', 'mov eax,#;ret #') and not shape.startswith(('mov eax,[#]', 'mov [#]', 'mov dword ptr [#]', 'mov eax,[esp+#];mov ecx,[#]')):
        continue
    if shape == 'mov eax,[#];ret' and b[0] == 0xA1 and b[5] == 0xC3:
        out.append((at, 6, u(1), 0, 0))
    elif shape == 'mov eax,[#];add eax,#;ret' and b[0] == 0xA1 and b[5] == 0x05 and b[10] == 0xC3:
        out.append((at, 7, u(1), u(6), 0))
    elif shape == 'mov eax,[#];add eax,#;ret' and b[0] == 0xA1 and b[5:7] == b'\x83\xC0' and b[8] == 0xC3:
        out.append((at, 7, u(1), struct.unpack_from('<b', b, 7)[0] & 0xffffffff, 0))
    elif shape == 'mov [#],ecx;ret' and b[:2] == b'\x89\x0D' and b[6] == 0xC3:
        out.append((at, 8, u(2), 0, 0))
    elif shape == 'mov eax,[esp+#];mov ecx,[#];mov [eax],ecx;ret #' and b[:6] == b'\x8B\x44\x24\x04\x8B\x0D' and b[10:15] == b'\x89\x08\xC2\x04\x00':
        out.append((at, 9, u(6), 0, 4))
    elif shape == 'mov eax,[#];and eax,#;mov [#],eax;ret' and b[0] == 0xA1 and b[5:7] == b'\x83\xE0' and b[8] == 0xA3 and u(9) == u(1) and b[13] == 0xC3:
        out.append((at, 10, u(1), struct.unpack_from('<b', b, 7)[0] & 0xffffffff, 0))
    elif shape == 'mov dword ptr [#],#;ret' and b[:2] == b'\xC7\x05' and b[10] == 0xC3:
        out.append((at, 11, u(2), u(6), 0))
    elif shape == 'mov eax,#;ret' and b[0] == 0xB8 and b[5] == 0xC3:
        out.append((at, 0, u(1), 0, 0))
    elif shape == 'mov eax,#;ret #' and b[0] == 0xB8 and b[5] == 0xC2:
        out.append((at, 0, u(1), 0, struct.unpack_from('<H', b, 6)[0]))
    elif shape == 'mov dword ptr [ecx],#;ret' and b[:2] == b'\xC7\x01' and b[6] == 0xC3:
        out.append((at, 1, u(2), 0, 0))
    elif shape == 'mov dword ptr [ecx+#],#;ret' and b[:2] == b'\xC7\x41' and b[7] == 0xC3:
        out.append((at, 2, u(3), b[2], 0))
    elif shape == 'mov dword ptr [ecx+#],#;ret' and b[:2] == b'\xC7\x81' and b[10] == 0xC3:
        out.append((at, 2, u(6), u(2), 0))
    elif shape == 'mov eax,[esp+#];mov [ecx+#],eax;ret #' and b[:3] == b'\x8B\x44\x24':
        if b[4:6] == b'\x89\x41' and b[7] == 0xC2:
            out.append((at, 3, b[3], b[6], struct.unpack_from('<H', b, 8)[0]))
        elif b[4:6] == b'\x89\x81' and b[10] == 0xC2:
            out.append((at, 3, b[3], u(6), struct.unpack_from('<H', b, 11)[0]))
    elif shape == 'mov eax,[ecx+#];ret' and b[:2] == b'\x8B\x41' and b[3] == 0xC3 and b[4] == 0xCC:
        out.append((at, 4, 0, b[2], 0))
    elif shape == 'lea eax,[ecx+#];ret' and b[:2] == b'\x8D\x41' and b[3] == 0xC3 and b[4] == 0xCC:
        out.append((at, 5, 0, b[2], 0))
    elif shape == 'mov eax,ecx;ret' and b[:3] == b'\x8B\xC1\xC3' and b[3:5] == b'\xCC\xCC':
        out.append((at, 14, 0, 0, 0))
    elif shape in ('mov eax,[ecx+#];shr eax,#;and eax,#;ret', 'mov eax,[ecx+#];shr eax,#;not eax;and eax,#;ret') and b[:2] in (b'\x8B\x41', b'\x8B\x81'):
        k = 3 if b[1] == 0x41 else 6
        o = b[2] if b[1] == 0x41 else u(2)
        neg = 'not' in shape
        if b[k:k + 2] != b'\xC1\xE8':
            continue
        sh, k = b[k + 2], k + 3
        if neg:
            if b[k:k + 2] != b'\xF7\xD0':
                continue
            k += 2
        if b[k:k + 2] == b'\x83\xE0':
            m, k = struct.unpack_from('<b', b, k + 2)[0] & 0xffffffff, k + 3
        elif b[k] == 0x25:
            m, k = u(k + 1), k + 5
        else:
            continue
        if b[k] == 0xC3:
            out.append((at, 16 if neg else 15, m, o | sh << 16, 0))
    elif shape == 'mov ecx,[ecx+#];mov eax,[esp+#];mov [eax],ecx;ret #' and b[:2] == b'\x8B\x49' and b[3:7] == b'\x8B\x44\x24\x04' and b[7:12] == b'\x89\x08\xC2\x04\x00':
        out.append((at, 17, 0, b[2], 4))
    elif shape == 'mov eax,[esp+#];mov edx,[eax];mov [ecx+#],edx;ret #' and b[:6] == b'\x8B\x44\x24\x04\x8B\x10':
        if b[6:8] == b'\x89\x51' and b[9:12] == b'\xC2\x04\x00':
            out.append((at, 18, 0, b[8], 4))
        elif b[6:8] == b'\x89\x91' and b[12:15] == b'\xC2\x04\x00':
            out.append((at, 18, 0, u(8), 4))
    elif shape == 'mov eax,[esp+#];ret #' and b[:3] == b'\x8B\x44\x24' and b[4] == 0xC2 and b[3] % 4 == 0 and b[3] >= 4:
        out.append((at, 19, b[3], 0, struct.unpack_from('<H', b, 5)[0]))
    elif shape == 'mov al,#;ret' and b[0] == 0xB0 and b[2] == 0xC3 and pad(3):
        out.append((at, 20, b[1], 0, 0))
    elif shape == 'xor al,al;ret' and b[:3] == b'\x32\xC0\xC3' and pad(3):
        out.append((at, 20, 0, 0, 0))
    elif shape in ('or eax,#;ret', 'or eax,#;ret #') and b[:2] == b'\x83\xC8':
        if b[3] == 0xC3 and pad(4):
            out.append((at, 21, struct.unpack_from('<b', b, 2)[0] & 0xffffffff, 0, 0))
        elif b[3] == 0xC2:
            out.append((at, 21, struct.unpack_from('<b', b, 2)[0] & 0xffffffff, 0, struct.unpack_from('<H', b, 4)[0]))
    elif shape in ('or eax,#;ret', 'or eax,#;ret #') and b[0] == 0x0D:
        if b[5] == 0xC3:
            out.append((at, 21, u(1), 0, 0))
        elif b[5] == 0xC2:
            out.append((at, 21, u(1), 0, struct.unpack_from('<H', b, 6)[0]))
    elif shape == 'mov ax,[ecx+#];ret' and b[:3] == b'\x66\x8B\x41' and b[4] == 0xC3:
        out.append((at, 22, 0, b[3], 0))
    elif shape == 'xor eax,eax;cmp dword ptr [esp+#],#;sete al;ret #' and b[:6] == b'\x33\xC0\x83\x7C\x24\x04' and b[7:10] == b'\x0F\x94\xC0' and b[10] == 0xC2:
        out.append((at, 23, struct.unpack_from('<b', b, 6)[0] & 0xffffffff, 0, struct.unpack_from('<H', b, 11)[0]))
    elif shape in ('xor eax,eax;cmp [ecx+#],eax;setne al;ret', 'xor eax,eax;cmp [ecx+#],eax;sete al;ret', 'xor eax,eax;cmp [ecx+#],eax;setg al;ret') and b[:4] == b'\x33\xC0\x39\x41' and b[5:7] in (b'\x0F\x95', b'\x0F\x94', b'\x0F\x9F') and b[7:9] == b'\xC0\xC3':
        out.append((at, {0x95: 24, 0x94: 25, 0x9F: 26}[b[6]], 0, b[4], 0))
    elif shape == 'test ecx,ecx;jne short #;xor eax,eax;ret;mov eax,[ecx+#];ret' and b[:7] == b'\x85\xC9\x75\x03\x33\xC0\xC3' and b[7:9] == b'\x8B\x41' and b[10] == 0xC3:
        out.append((at, 27, 0, b[9], 0))
    elif shape == 'mov eax,[esp+#];mov dword ptr [eax],#;ret #' and b[:6] == b'\x8B\x44\x24\x04\xC7\x00' and b[10:13] == b'\xC2\x04\x00':
        out.append((at, 28, u(6), 0, 4))
    elif shape == 'mov eax,[ecx+#];mov eax,[eax+#];ret' and b[:2] == b'\x8B\x41' and b[3:5] == b'\x8B\x40' and b[6] == 0xC3:
        out.append((at, 29, b[5], b[2], 0))
    elif shape == 'mov ecx,[ecx+#];mov eax,[esp+#];mov [eax],ecx;ret #' and b[:2] == b'\x8B\x89' and b[6:10] == b'\x8B\x44\x24\x04' and b[10:15] == b'\x89\x08\xC2\x04\x00':
        out.append((at, 17, 0, u(2), 4))
    elif shape == 'mov eax,[ecx+#];ret' and b[:2] == b'\x8B\x81' and b[6] == 0xC3:
        out.append((at, 4, 0, u(2), 0))
    elif shape == 'lea eax,[ecx+#];ret' and b[:2] == b'\x8D\x81' and b[6] == 0xC3:
        out.append((at, 5, 0, u(2), 0))
out.sort()
print("//! The tiny functions of `tiny.rs`: (address, kind, a, b, pop), their")
print("//! numbers from the DLL's code. Made by `tools/tiny.py <game.dll>`.")
print()
print("pub const SITES: &[(u32, u8, u32, u32, u16)] = &[")
for at, k, a, b2, p in out:
    print(f"    (0x{at:08X}, {k}, 0x{a:X}, 0x{b2:X}, {p}),")
print("];")
import collections
print(dict(collections.Counter(k for _, k, _, _, _ in out)), file=sys.stderr)
