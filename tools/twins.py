#!/usr/bin/env python3
"""twins.py NAME=<first>[:<callee first>@<offset>] ...: the sites of twin
families as Rust arrays (src/game/stpl_sites.rs), from
inventory/game.dll/functions.tsv's twins column (`<first>x<count>`): every
function of the same code as <first>. With a callee: only the sites whose
call at +offset goes to one of <callee first>'s twins (twins differ in the
functions they call: theirs read in the DLL, WC3RUN_GAME_DLL); several
callees joined by `,`; `=<address>@<offset>` a function itself (an
import's jump), not its twins.
  tools/twins.py UNLINK_TWO=6f003ab0 CLEAR=6f003c20:6f003990@3 > src/game/stpl_sites.rs"""
import os, struct, sys
here = os.path.dirname(os.path.abspath(__file__))
rows = [l.rstrip('\n').split('\t') for l in open(os.path.join(here, '..', 'inventory', 'game.dll', 'functions.tsv')) if not l.startswith('#')]
print('//! The sites of `stpl.rs`\'s families: every function of the same code as')
print('//! the first (`wc3-run inventory`\'s twins). Made by `tools/twins.py' + ''.join(' ' + a for a in sys.argv[1:]) + '`.')
def twins_of(first):
    return [int(r[0], 16) for r in rows if len(r) > 16 and r[16].split('x')[0] == first]

def reader():
    d = open(os.environ['WC3RUN_GAME_DLL'], 'rb').read()
    pe = struct.unpack_from('<I', d, 0x3c)[0]
    n = struct.unpack_from('<H', d, pe + 6)[0]
    opt = struct.unpack_from('<H', d, pe + 20)[0]
    base = struct.unpack_from('<I', d, pe + 52)[0]
    secs = [struct.unpack_from('<IIII', d, pe + 24 + opt + 40 * i + 8) for i in range(n)]
    def u32(at):
        a = at - base
        for vs, va, rs, raw in secs:
            if va <= a < va + vs:
                return struct.unpack_from('<I', d, raw + a - va)[0]
    return u32

for arg in sys.argv[1:]:
    name, spec = arg.split('=', 1)
    first, _, callee = spec.partition(':')
    sites = twins_of(first)
    if callee:
        n = len(sites)
        u32 = reader()
        for c in callee.split(','):
            target, off = c.split('@')
            targets = {int(target[1:], 16)} if target.startswith('=') else set(twins_of(target))
            at = lambda s: (s + int(off) + 5 + u32(s + int(off) + 1)) & 0xffffffff
            sites = [s for s in sites if at(s) in targets]
        print(f'// {name}: {n - len(sites)} of {first}\'s twins call another: left out', file=sys.stderr)
    print()
    print(f'pub const {name}: &[u32] = &[')
    for k in range(0, len(sites), 8):
        print('    ' + ' '.join(f'0x{s:08X},' for s in sites[k:k + 8]))
    print('];')
