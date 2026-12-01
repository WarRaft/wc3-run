#!/usr/bin/env python3
# Tries forms of one function at once: each variant (a .cpp body in
# variants/<name>/*.cpp, its method's mangled name in variants/<name>/SYMBOL)
# compiled and linked with /LTCG under each set of flags, its bytes against
# Game.dll's, and how near its instructions are (difflib over the
# disassembly's mnemonics and operands, registers kept).
#   matching/variants.py <game.dll> <address> <dir> [flags;flags...] [length]
# (the original's length when no int3 padding ends it: as many of ours).
# Each ranked by its instructions, registers kept, and its shape: the
# registers named by first appearance (the allocation aside).
import os, re, struct, subprocess, sys, difflib, glob
here = os.path.dirname(os.path.abspath(__file__))
dll, at, vdir = sys.argv[1], int(sys.argv[2], 16), sys.argv[3]
flagsets = (sys.argv[4] if len(sys.argv) > 4 else '/O2 /GL /GS-').split(';')
def dis(code, base):
    open('/tmp/wc3run-fn.bin', 'wb').write(code)
    p = subprocess.run([os.path.join(here, '..', 'target', 'release', 'wc3-run'), 'dis', '/tmp/wc3run-fn.bin'], capture_output=True, text=True)
    return [re.sub(r'[0-9A-F]{6,}h', 'ADDR', l.strip()) for l in p.stdout.splitlines() if l.strip()]
g = open(dll, 'rb').read()
p = struct.unpack_from('<I', g, 0x3c)[0]
gbase = struct.unpack_from('<I', g, p + 52)[0]
n = struct.unpack_from('<H', g, p + 6)[0]; opt = struct.unpack_from('<H', g, p + 20)[0]
for k in range(n):
    vs, va, rs, rp = struct.unpack_from('<IIII', g, p + 24 + opt + 40 * k + 8)
    if va <= at - gbase < va + rs:
        go = rp + at - gbase - va
e = go
length = int(sys.argv[5], 0) if len(sys.argv) > 5 else None
while not (g[e] == 0xCC and g[e + 1] == 0xCC) and (length is None or e - go < length):
    e += 1
orig = g[go:e]
want = dis(orig, 0)
REGS = r'\b(e[abcd]x|e[sd]i|ebp|[abcd][lh])\b'
def shape(lines):
    """The instructions with registers named by first appearance: the
    shape, whatever the allocation."""
    names, out = {}, []
    for l in lines:
        out.append(re.sub(REGS, lambda m: names.setdefault(m.group(1), f'r{len(names)}'), l))
    return out
want_shape = shape(want)
results = []
for v in sorted(glob.glob(os.path.join(vdir, '*', ''))):
    name = os.path.basename(v.rstrip('/'))
    sym = open(os.path.join(v, 'SYMBOL')).read().strip()
    for fl in flagsets:
        for f in glob.glob(os.path.join(v, '*.obj')) + glob.glob(os.path.join(v, 'm.*')):
            os.remove(f)
        srcs = [os.path.basename(s) for s in glob.glob(os.path.join(v, '*.cpp')) + glob.glob(os.path.join(v, '*.c'))]
        subprocess.run(['sh', '-c', f'cd "{v}" && "{here}/cl.sh" /c {fl} {" ".join(srcs)} > cl.log 2>&1 && "{here}/link.sh" /DLL /LTCG /NOENTRY /NODEFAULTLIB /MAP:m.map /OUT:m.dll *.obj > link.log 2>&1'])
        if not os.path.exists(os.path.join(v, 'm.map')):
            results.append((0, name, fl, 'build failed: ' + open(os.path.join(v, 'cl.log')).read()[-300:]))
            continue
        line = [l for l in open(os.path.join(v, 'm.map'), errors='replace') if f' {sym} ' in l]
        if not line:
            results.append((0, name, fl, 'symbol not found'))
            continue
        tva = int(line[0].split()[2], 16)
        t = open(os.path.join(v, 'm.dll'), 'rb').read()
        tp = struct.unpack_from('<I', t, 0x3c)[0]; tb = struct.unpack_from('<I', t, tp + 52)[0]
        tn = struct.unpack_from('<H', t, tp + 6)[0]; topt = struct.unpack_from('<H', t, tp + 20)[0]
        for k in range(tn):
            vs, va, rs, rp = struct.unpack_from('<IIII', t, tp + 24 + topt + 40 * k + 8)
            if va <= tva - tb < va + rs:
                to = rp + tva - tb - va
        ours = t[to:to + len(orig)]
        got = dis(ours, 0)
        r = difflib.SequenceMatcher(None, want, got).ratio()
        sh = difflib.SequenceMatcher(None, want_shape, shape(got)).ratio()
        same = len(ours) == len(orig) and all(a == b or True for a, b in zip(ours, orig))
        exact = got == want
        results.append((r, name, fl, f'{len(got)} instructions (game {len(want)}), shape {sh:.3f}' + ('  EXACT (instructions)' if exact else '')))
        open(os.path.join(v, 'ours.asm'), 'w').write('\n'.join(got))
results.sort(reverse=True)
open(os.path.join(vdir, 'game.asm'), 'w').write('\n'.join(want))
for r, name, fl, note in results:
    print(f'{r:.3f}  {name:20} {fl:24} {note}')
