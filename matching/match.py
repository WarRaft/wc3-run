#!/usr/bin/env python3
# Every matched function at once: matching/src/*.cpp (but host.cpp)
# compiled (/O2 /GS-, no /GL: Game.dll's) and linked into a test DLL, each line of
# matching/functions.txt (symbol, Game.dll address, name) compared with the
# original: the same bytes (relocations aside, a call's target the same
# function: the test DLL's symbol at that address the one listed for the
# game's), else how near the instructions are.
#   matching/match.py <game.dll> [flags]
import os, re, struct, subprocess, sys, difflib
here = os.path.dirname(os.path.abspath(__file__))
src = os.path.join(here, 'src')
dll = sys.argv[1]
flags = next((a for a in sys.argv[2:] if a != '-v'), '/O2 /GS-')
funcs = [l.split() for l in open(os.path.join(here, 'functions.txt')) if l.strip() and not l.startswith('#')]
build = os.path.join(here, 'build')
os.makedirs(build, exist_ok=True)
for f in os.listdir(build):
    os.remove(os.path.join(build, f))
srcs = [f for f in sorted(os.listdir(src)) if f.endswith('.cpp') and f != 'host.cpp']
cmd = f'cd "{build}" && "{here}/cl.sh" /c {flags} /I "Z:{src}" ' + ' '.join(f'"Z:{src}/{s}"' for s in srcs) + f' && "{here}/link.sh" /DLL /NOENTRY /NODEFAULTLIB /MAP:m.map /OUT:m.dll *.obj'
r = subprocess.run(['sh', '-c', cmd], capture_output=True, text=True)
if not os.path.exists(os.path.join(build, 'm.dll')):
    sys.exit(r.stdout[-2000:] + r.stderr[-2000:])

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
def relocs(b, base, secs, reloc):
    out = set()
    rrva, rsize = reloc
    p = off(secs, rrva) if rrva else None
    q = p
    while p is not None and q < p + rsize:
        page, size = struct.unpack_from('<II', b, q)
        if size < 8: break
        for k in range((size - 8) // 2):
            e = struct.unpack_from('<H', b, q + 8 + 2 * k)[0]
            if e >> 12 == 3:
                out.add(base + page + (e & 0xFFF))
        q += size
    return out
g = open(dll, 'rb').read(); gb, gs, gr = pe(g); grel = relocs(g, gb, gs, gr)
t = open(os.path.join(build, 'm.dll'), 'rb').read(); tb, ts, tr = pe(t); trel = relocs(t, tb, ts, tr)
syms = {}
for l in open(os.path.join(build, 'm.map'), errors='replace'):
    m = re.match(r'\s*[0-9a-f]{4}:[0-9a-f]{8}\s+(\S+)\s+([0-9a-f]{8})', l)
    if m:
        syms[m.group(1)] = int(m.group(2), 16)
game_of = {int(a, 16): s for s, a, *_ in funcs}
test_of = {}
for s, a, *_ in funcs:
    if s in syms:
        test_of[syms[s]] = s
def insns(b, base, secs, at, relset, names, limit):
    o = off(secs, at - base)
    raw = b[o:o + limit]
    open('/tmp/wc3run-fn.bin', 'wb').write(raw)
    lines = subprocess.run([os.path.join(here, '..', 'target', 'release', 'wc3-run'), 'dis', '/tmp/wc3run-fn.bin'], capture_output=True, text=True).stdout.splitlines()
    # lengths: decode again to know where each instruction is (dis prints
    # one a line from 0; their sizes from a second pass with offsets)
    return raw, lines
results = []
for s, a, *name in funcs:
    a = int(a, 16)
    if s not in syms:
        results.append((0, s, name, 'not built'))
        continue
    # The original's length: to its int3 padding.
    go = off(gs, a - gb); e = go
    nxt = min([int(x[1], 16) for x in funcs if int(x[1], 16) > a] + [a + 0x10000])
    while not (g[e] == 0xCC and g[e + 1] == 0xCC) and gb + e - go + (a - gb) < nxt: e += 1
    n = e - go
    to = off(ts, syms[s] - tb)
    ours, orig = t[to:to + n], g[go:go + n]
    # Bytes the same, but where an address goes: relocations (either), and
    # call/jmp rel32 whose targets are the same function on both sides.
    diff = []
    k = 0
    while k < n:
        if ours[k] == orig[k]:
            k += 1; continue
        diff.append(k); k += 1
    def masked(k):
        if (a + k) in grel or any(a + k - j in grel for j in range(4)): return True
        if (syms[s] + k) in trel or any(syms[s] + k - j in trel for j in range(4)): return True
        return False
    left = []
    for k in diff:
        if masked(k): continue
        # inside a rel32 of E8/E9 starting at j (k-4 < j+1 <= k)
        hit = False
        for j in range(max(0, k - 4), k + 1):
            if j + 5 <= n and orig[j] in (0xE8, 0xE9) and j + 1 <= k <= j + 4:
                gt = a + j + 5 + struct.unpack_from('<i', orig, j + 1)[0]
                tt = syms[s] + j + 5 + struct.unpack_from('<i', ours, j + 1)[0]
                if game_of.get(gt) is not None and game_of.get(gt) == test_of.get(tt):
                    hit = True
        if not hit: left.append(k)
    if not left:
        results.append((1, s, name, f'THE SAME ({n} bytes)'))
    else:
        results.append((len(left), s, name, f'{len(left)} bytes differ of {n}, first at +{left[0]:#x}'))
        if '-v' in sys.argv:
            def d(b):
                open('/tmp/wc3run-fn.bin', 'wb').write(b)
                return subprocess.run([os.path.join(here, '..', 'target', 'release', 'wc3-run'), 'dis', '/tmp/wc3run-fn.bin'], capture_output=True, text=True).stdout.splitlines()
            go_, ou_ = d(orig), d(ours)
            for x, y in zip(go_ + [''] * 99, ou_ + [''] * 99):
                if not x and not y: break
                print(f'    {x:40} {"  " if x == y else "| "}{y}')
for r, s, name, note in results:
    print(f'{" ".join(name) or s:28} {note}')
