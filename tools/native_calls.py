#!/usr/bin/env python3
"""native_calls.py <game.dll> asm=<objdump listing> [--all]: Game.dll's JASS natives that are a chain of
calls (an argument's handle to its object, a method on it ...), as
src/game/native_calls_sites.rs: (address, pop, ops). Decoded from the
DLL's code (registers by their number: EAX 0, ECX 1, EDX 2, EBX 3, ESI 6,
EDI 7; the stack's depth followed for `[esp+k]`):

  mov r, [esp+k]          Arg(r, i)        the native's argument i
  mov r, imm / xor r, r   Imm(r, c)
  mov r, [g]              Global(r, g)
  mov r, [s+o]            Field(r, s, o)
  mov r, s                Move(r, s)
  lea r, [s+o] / add r,o  Lea(r, s, o)
  push r / push imm       Push(r) / PushImm(c)
  call T                  Call(T, n, pop)  n of the pushed its arguments,
                                           pop: 4n, or 0 when `add esp` after
                                           (T's every `ret` pops that)
  test r, r; je ret       ZeroOut(r, 0)    (the pops and a ret there: EAX as it is)
  test r, r; jne on; [xor eax, eax;] ret; on:   ZeroOut(r, 1 if the xor)
  jmp T                   Tail(T, pop)     the native's own arguments too;
                                           pop T's (its every `ret`'s, from
                                           the listing): the native's too
  jmp r                   TailReg(r)
  call r                  CallReg(r, n, pop)
  sub esp, n (first)      Frame(n)         locals: lea/mov of [esp+k] in
                                           them Local, LoadLocal,
                                           StoreLocal(Imm); add esp, n
                                           (all popped) their end
  cmp [esp+k], c ... sete r8   SetEq(r, 0 local / 1 argument, k, c)
  or r, -1; add/sub r, s  Imm(r, -1); Add/Sub(r, s)
  pop r (kept)            RestoreReg(r)
A call takes the pushes T pops (or an `add esp` right after says: T
pops none); those under them a later call's.
  add/sub r, imm          Lea(r, r, ±imm)
  push ebx/esi/edi        (not yet written: kept, popped before each ret)
  pop ...; jmp T          Restore, Tail    (EBX, ESI, EDI the caller's again)
  ret                     Ret

The pushes all a call's (its pops or the caller's `add esp`); natives are
cdecl (`ret`); the native's argument count from its registration's
signature.

--all: every other function of these (src/game/call_chains_sites.rs),
`ret n` too (RetN); its stack words: as many as its `[esp+k]` reach, a
tail call's as many as T pops (a cdecl T's: 8 copied); `jmp r` left out
(what it pops not known). Not replaced by other families, contract clean but for its
tail jumps (they're ours: `contract.rs`'s TAILS)."""
import bisect, os, re, struct, sys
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


def cstr(va):
    b = code(va, 256)
    return b[:b.index(0)].decode('latin1') if b and 0 in b else None


# The registrations: push sig; mov edx, name; mov ecx, func; call register.
sigs = {}
for vs, va, rs, raw in secs:
    blob = d[raw:raw + rs]
    for m in re.finditer(rb'\x68(....)\xBA(....)\xB9(....)\xE8', blob, re.S):
        sig, name, func = struct.unpack('<III', m.group(1) + m.group(2) + m.group(3))
        s, nm = cstr(sig), cstr(name)
        if s and nm and s.startswith('('):
            sigs.setdefault(func, (nm, s))


def argc(sig):
    inner = sig[1:sig.index(')')]
    k, n = 0, 0
    while k < len(inner):
        if inner[k] == 'H':
            k = inner.index(';', k) + 1
        else:
            k += 1
        n += 1
    return n


ALL = '--all' in sys.argv


class No(Exception):
    pass


REGS = {0: 'eax', 1: 'ecx', 2: 'edx', 3: 'ebx', 6: 'esi', 7: 'edi'}


def parse(at, nargs):
    ops, k = parse_ops(at, nargs)
    # The methods called: one stand-in in the check, so all of one pop and
    # count.
    if len({(o[2], o[3]) for o in ops if o[0] == 'CallReg'} | {(0, nargs) for o in ops if o[0] == 'TailReg'}) > 1:
        raise No
    return ops, k


def parse_ops(at, nargs):
    b = code(at, 200)
    k, depth, pushed, ops, saved = 0, 0, 0, [], []
    # The locals' bytes (`sub esp, n` first), a `cmp` the flags hold.
    frame, flags = 0, None
    # What each register holds is known (EAX unknown at the start: a
    # handler isn't given it; ECX after a call the callee's). EBX, ESI, EDI
    # the caller's until written (a push of one then a save).
    known = {1, 2, 3, 6, 7}
    written = set()

    def need(r):
        if r not in known:
            raise No
    # A push esi/edi kept (popped before each ret): depth only.
    def esp_at(k):
        """[esp+d] at b[k+1] (ModRM): ('arg', i) or ('local', offset), its
        length from the opcode; None if not [esp+d]."""
        m = b[k + 1]
        if m & 7 != 4 or b[k + 2] != 0x24 or m >> 6 not in (1, 2):
            return None
        if m >> 6 == 1:
            d, ln = struct.unpack_from('<b', b, k + 3)[0], 4
        else:
            d, ln = struct.unpack_from('<i', b, k + 3)[0], 7
        rel = d - 4 * depth
        if rel >= 4 and rel % 4 == 0 and (rel - 4) // 4 < nargs:
            return ('arg', (rel - 4) // 4), ln
        if -frame <= rel < 0 and rel % 4 == 0:
            return ('local', rel + frame), ln
        raise No

    while k < 190:
        o = b[k]
        m = b[k + 1]
        e = esp_at(k) if o in (0x8B, 0x8D, 0x89, 0xC7, 0x83) else None
        if k == 0 and o in (0x81, 0x83) and m == 0xEC:
            # sub esp, n: the locals.
            v, ln = (b[k + 2], 3) if o == 0x83 else (struct.unpack_from('<I', b, k + 2)[0], 6)
            if v % 4 or not 0 < v <= 0x400:
                raise No
            frame = v
            depth += v // 4
            ops.append(('Frame', v))
            k += ln
        elif e and o == 0x8B and (m >> 3) & 7 in REGS:
            (kind, x), ln = e
            ops.append(('Arg', (m >> 3) & 7, x) if kind == 'arg' else ('LoadLocal', (m >> 3) & 7, x))
            known.add((m >> 3) & 7)
            written.add((m >> 3) & 7)
            k += ln
        elif e and o == 0x8D and (m >> 3) & 7 in REGS and e[0][0] == 'local':
            ops.append(('Local', (m >> 3) & 7, e[0][1]))
            known.add((m >> 3) & 7)
            written.add((m >> 3) & 7)
            k += e[1]
        elif e and o == 0x89 and (m >> 3) & 7 in REGS and e[0][0] == 'local':
            need((m >> 3) & 7)
            ops.append(('StoreLocal', e[0][1], (m >> 3) & 7))
            k += e[1]
        elif e and o == 0xC7 and (m >> 3) & 7 == 0 and e[0][0] == 'local':
            ops.append(('StoreLocalImm', e[0][1], struct.unpack_from('<I', b, k + e[1])[0]))
            k += e[1] + 4
        elif e and o == 0x83 and (m >> 3) & 7 == 7:
            # cmp dword [esp+d], imm8: for a sete after.
            (kind, x), ln = e
            flags = (0 if kind == 'local' else 1, x, struct.unpack_from('<b', b, k + ln)[0] & 0xFFFFFFFF)
            k += ln + 1
            continue
        elif o == 0x0F and m == 0x94 and b[k + 2] >> 3 == 0x18 and b[k + 2] & 7 in (0, 1, 2, 3) and flags:
            # sete r8 (the low byte; the rest as it is).
            need(b[k + 2] & 7)
            ops.append(('SetEq', b[k + 2] & 7) + flags)
            written.add(b[k + 2] & 7)
            k += 3
        elif o == 0x83 and m >> 3 == 0x19 and m & 7 in REGS and b[k + 2] == 0xFF:
            # or r, -1
            ops.append(('Imm', m & 7, 0xFFFFFFFF))
            known.add(m & 7)
            written.add(m & 7)
            k += 3
        elif o in (0x03, 0x2B) and m >> 6 == 3 and (m >> 3) & 7 in REGS and m & 7 in REGS:
            # add/sub r, s
            need((m >> 3) & 7)
            need(m & 7)
            ops.append(('Add' if o == 0x03 else 'Sub', (m >> 3) & 7, m & 7))
            written.add((m >> 3) & 7)
            k += 2
        elif o in (0x01, 0x29) and m >> 6 == 3 and (m >> 3) & 7 in REGS and m & 7 in REGS:
            need((m >> 3) & 7)
            need(m & 7)
            ops.append(('Add' if o == 0x01 else 'Sub', m & 7, (m >> 3) & 7))
            written.add(m & 7)
            k += 2
        elif frame and not pushed and not saved and o in (0x81, 0x83) and m == 0xC4 and (b[k + 2] if o == 0x83 else struct.unpack_from('<I', b, k + 2)[0]) == frame:
            # add esp, n: the locals gone.
            depth -= frame // 4
            k += 3 if o == 0x83 else 6
            frame = 0
        elif 0xB8 <= o <= 0xBF and o - 0xB8 in REGS:
            ops.append(('Imm', o - 0xB8, struct.unpack_from('<I', b, k + 1)[0]))
            known.add(o - 0xB8)
            written.add(o - 0xB8)
            k += 5
        elif o == 0x33 and m >> 6 == 3 and m & 7 == (m >> 3) & 7 and m & 7 in REGS:
            ops.append(('Imm', m & 7, 0))
            known.add(m & 7)
            written.add(m & 7)
            k += 2
        elif o == 0xA1:
            ops.append(('Global', 0, struct.unpack_from('<I', b, k + 1)[0]))
            known.add(0)
            k += 5
        elif o == 0x8B and m >> 6 == 0 and m & 7 == 5 and (m >> 3) & 7 in REGS:
            ops.append(('Global', (m >> 3) & 7, struct.unpack_from('<I', b, k + 2)[0]))
            known.add((m >> 3) & 7)
            written.add((m >> 3) & 7)
            k += 6
        elif o in (0x53, 0x56, 0x57) and o - 0x50 not in written and not pushed:
            # A callee-saved register kept: popped before each ret.
            saved.append(o)
            depth += 1
            k += 1
        elif o == 0x8B and m >> 6 == 3 and (m >> 3) & 7 in REGS and m & 7 in REGS:
            need(m & 7)
            ops.append(('Move', (m >> 3) & 7, m & 7))
            known.add((m >> 3) & 7)
            written.add((m >> 3) & 7)
            k += 2
        elif o in (0x8B, 0x8D) and m >> 6 in (0, 1, 2) and (m >> 3) & 7 in REGS and m & 7 in REGS:
            if m >> 6 == 0:
                off, ln = 0, 2
            elif m >> 6 == 1:
                off, ln = struct.unpack_from('<b', b, k + 2)[0] & 0xFFFFFFFF, 3
            else:
                off, ln = struct.unpack_from('<I', b, k + 2)[0], 6
            need(m & 7)
            # Within 0x7000 either way (the check's object).
            if 0x7000 <= off <= 0xFFFF9000:
                raise No
            ops.append(('Field' if o == 0x8B else 'Lea', (m >> 3) & 7, m & 7, off))
            known.add((m >> 3) & 7)
            written.add((m >> 3) & 7)
            k += ln
        elif o in (0x81, 0x83) and m >> 3 in (0x18, 0x1D) and m & 7 in REGS:
            # add/sub r, imm (an adjustor thunk's this): r + k, as `lea`;
            # within 0x7000 either way (the check's object).
            need(m & 7)
            if o == 0x83:
                v, ln = struct.unpack_from('<b', b, k + 2)[0], 3
            else:
                v, ln = struct.unpack_from('<i', b, k + 2)[0], 6
            if m >> 3 == 0x1D:
                v = -v
            if not -0x7000 < v < 0x7000:
                raise No
            ops.append(('Lea', m & 7, m & 7, v & 0xFFFFFFFF))
            written.add(m & 7)
            k += ln
        elif o - 0x50 in REGS and 0x50 <= o <= 0x57:
            need(o - 0x50)
            ops.append(('Push', o - 0x50))
            depth += 1
            pushed += 1
            k += 1
        elif o == 0x6A:
            ops.append(('PushImm', struct.unpack_from('<b', b, k + 1)[0] & 0xFFFFFFFF))
            depth += 1
            pushed += 1
            k += 2
        elif o == 0x68:
            ops.append(('PushImm', struct.unpack_from('<I', b, k + 1)[0]))
            depth += 1
            pushed += 1
            k += 5
        elif o == 0xE8:
            t = (at + k + 5 + struct.unpack_from('<i', b, k + 1)[0]) & 0xFFFFFFFF
            k += 5
            p = pops(t)
            # cdecl: add esp, 4n right after (T pops none): n its; else
            # what T pops (the pushes under them a later call's).
            if b[k:k + 2] == b'\x83\xC4':
                n = b[k + 2] // 4
                if p != 0 or b[k + 2] % 4 or n > pushed:
                    raise No
                k += 3
                pop = 0
            else:
                if p is None or p % 4 or p // 4 > pushed:
                    raise No
                n, pop = p // 4, p
            ops.append(('Call', t, n, pop))
            known.update((0, 2))
            written.update((0, 1, 2))
            depth -= n
            pushed -= n
            flags = None
        elif o == 0xFF and m >> 6 == 3 and (m >> 3) & 7 == 2 and m & 7 in REGS:
            # call r: a method; pop as `call T`'s.
            need(m & 7)
            r = m & 7
            k += 2
            pop = 4 * pushed
            if b[k:k + 2] == b'\x83\xC4':
                if b[k + 2] != 4 * pushed:
                    raise No
                k += 3
                pop = 0
            ops.append(('CallReg', r, pushed, pop))
            known.update((0, 2))
            written.update((0, 1, 2))
            depth -= pushed
            pushed = 0
            flags = None
        elif o == 0x85 and m >> 6 == 3 and m & 7 == (m >> 3) & 7 and m & 7 in REGS and b[k + 2] == 0x75 and not pushed and not frame:
            # test r, r; jne on; [xor eax, eax;] ret; on: (the same)
            need(m & 7)
            on = k + 4 + struct.unpack_from('<b', b, k + 3)[0]
            fall = k + 4
            zero = 0
            if b[fall:fall + 2] == b'\x33\xC0':
                fall += 2
                zero = 1
            end = bytes(x + 8 for x in reversed(saved)) + b'\xC3'
            if b[fall:fall + len(end)] != end or on < fall + len(end):
                raise No
            if not zero:
                need(0)
            ops.append(('ZeroOut', m & 7, zero))
            k = on
        elif o == 0x85 and m >> 6 == 3 and m & 7 == (m >> 3) & 7 and m & 7 in REGS and b[k + 2] == 0x74 and not frame:
            # test r, r; je to the pops and a ret: out with EAX as it is.
            need(m & 7)
            need(0)
            to = k + 4 + struct.unpack_from('<b', b, k + 3)[0]
            if b[to:to + len(saved) + 1] != bytes(x + 8 for x in reversed(saved)) + b'\xC3' or pushed:
                raise No
            ops.append(('ZeroOut', m & 7, 0))
            k += 4
        elif saved and not pushed and not frame and b[k:k + len(saved) + 1] == bytes(x + 8 for x in reversed(saved)) + b'\xE9':
            # The kept registers popped before a tail jump: the caller's
            # again.
            ops.append(('Restore',))
            for x in saved:
                written.discard(x - 0x50)
            depth -= len(saved)
            k += len(saved)
            saved = []
        elif o == 0xE9:
            if pushed or saved or frame:
                raise No
            t = (at + k + 5 + struct.unpack_from('<i', b, k + 1)[0]) & 0xFFFFFFFF
            p = pops(t)
            if p is None:
                raise No
            ops.append(('Tail', t, p))
            return ops, k + 5
        elif o == 0xFF and m >> 6 == 3 and (m >> 3) & 7 == 4 and m & 7 in REGS:
            if pushed or saved or frame:
                raise No
            need(m & 7)
            ops.append(('TailReg', m & 7))
            return ops, k + 2
        elif ALL and not frame and b[k:k + len(saved) + 1] == bytes(x + 8 for x in reversed(saved)) + b'\xC2':
            if pushed:
                raise No
            ops.append(('RetN', struct.unpack_from('<H', b, k + len(saved) + 1)[0]))
            return ops, k + len(saved) + 3
        elif not frame and b[k:k + len(saved) + 1] == bytes(x + 8 for x in reversed(saved)) + b'\xC3':
            if pushed:
                raise No
            need(0)
            ops.append(('Ret',))
            return ops, k + len(saved) + 1
        elif saved and not pushed and o == saved[-1] + 8:
            # pop of the last kept register (before the locals go): as it came.
            ops.append(('RestoreReg', o - 0x58))
            written.discard(o - 0x58)
            saved.pop()
            depth -= 1
            k += 1
        else:
            raise No
        # Only a push, a mov or a lea keeps a cmp's flags for the sete.
        if not (0x50 <= o <= 0x57 or 0xB8 <= o <= 0xBF or o in (0x6A, 0x68, 0x8B, 0x89, 0x8D, 0xC7)):
            flags = None
    raise No


# Each function's `ret`s in the listing: its pop.
asm = [a.split('=', 1)[1] for a in sys.argv[2:] if a.startswith('asm=')]
if not asm:
    sys.exit('native_calls.py <game.dll> asm=<objdump listing>')
lines = {}
order = []
for l in open(asm[0]):
    m = re.match(r'^([0-9a-f]{8}):\s+\t(.*)', l)
    if m:
        a = int(m.group(1), 16)
        lines[a] = m.group(2)
        order.append(a)
index = {a: i for i, a in enumerate(order)}


ends = [a for a in order if lines[a].startswith(('ret', 'jmp'))]


def pops(t, depth=0):
    """What T pops: its every `ret`'s (within its size), the same; with
    none, the functions its `jmp`s out of it go to (all the same); None
    if they differ, a `jmp r`, or none at all."""
    r = fn.get(t)
    if r is None or depth > 8:
        return None
    found = set()
    i = bisect.bisect_left(ends, t)
    j = bisect.bisect_left(ends, t + int(r[1]))
    tails = []
    for a in ends[i:j]:
        x = lines[a]
        if x.startswith('ret'):
            m = re.search(r'\$0x([0-9a-f]+)', x)
            found.add(int(m.group(1), 16) if m else 0)
        elif '*' in x:
            tails.append(None)
        else:
            m = re.match(r'jmp\s+0x([0-9a-f]+)', x)
            u = int(m.group(1), 16) if m else None
            if u is None or not t <= u < t + int(r[1]):
                tails.append(u)
    if not found:
        found = {None if u is None else pops(u, depth + 1) for u in tails}
    return found.pop() if len(found) == 1 else None


here = os.path.dirname(os.path.abspath(__file__))
fn = {}
for l in open(os.path.join(here, '..', 'inventory', 'game.dll', 'functions.tsv')):
    if l.startswith('#'):
        continue
    r = l.rstrip('\n').split('\t')
    fn[int(r[0], 16)] = r
out = []
if ALL:
    for at, r in sorted(fn.items()):
        if at in sigs or r[17] not in ('', 'EXIT') or r[14].startswith('Unwind'):
            continue
        try:
            ops, k = parse(at, 16)
        except (No, IndexError, struct.error):
            continue
        if k > int(r[1]) or ops[-1][0] == 'TailReg':
            continue
        n = max([o[2] + 1 for o in ops if o[0] == 'Arg'] + [o[3] + 1 for o in ops if o[0] == 'SetEq' and o[2] == 1] + [0])
        if ops[-1][0] == 'Tail':
            n = max(n, ops[-1][2] // 4 if ops[-1][2] else 8)
        out.append((at, r[14], n, ops))
    print("//! The functions of `native_calls.rs`'s chains of calls that aren't")
    print("//! natives: (address, its stack words, the bytes it pops, the ops),")
    print("//! read from the DLL's code by `tools/native_calls.py <game.dll>")
    print("//! asm=<listing> --all`.")
    print()
    print("use super::native_calls::Op::{self, *};")
    print()
    print("pub const SITES: &[(u32, u32, u16, &[Op])] = &[")
    for at, name, nargs, ops in out:
        pop = ops[-1][2] if ops[-1][0] == 'Tail' else ops[-1][1] if ops[-1][0] == 'RetN' else 0

        def f(o):
            return o[0] + ('(' + ', '.join(f'0x{x:X}' for x in o[1:]) + ')' if len(o) > 1 else '')
        print(f"    (0x{at:08X}, {nargs}, {pop}, &[{', '.join(f(o) for o in ops)}]),")
    print("];")
    print(len(out), file=sys.stderr)
    sys.exit(0)
out = []
for at, (name, sig) in sorted(sigs.items()):
    r = fn.get(at)
    if r is None or r[17] not in ('', 'EXIT'):
        continue
    try:
        ops, k = parse(at, argc(sig))
    except (No, IndexError, struct.error):
        continue
    # Something besides moving arguments: a call at least.
    if not any(o[0] in ('Call', 'Tail', 'TailReg') for o in ops):
        continue
    out.append((at, name, argc(sig), ops))
print("//! The natives of `native_calls.rs`: (address, its argument count, the")
print("//! bytes it pops (a tail call's), the ops), read from the DLL's code by")
print("//! `tools/native_calls.py <game.dll> asm=<listing>`.")
print()
print("use super::native_calls::Op::{self, *};")
print()
print("pub const SITES: &[(u32, u32, u16, &[Op])] = &[")
for at, name, nargs, ops in out:
    pop = ops[-1][2] if ops[-1][0] == 'Tail' else 0
    def f(o):
        return o[0] + ('(' + ', '.join(f'0x{x:X}' for x in o[1:]) + ')' if len(o) > 1 else '')
    print(f"    // {name}")
    print(f"    (0x{at:08X}, {nargs}, {pop}, &[{', '.join(f(o) for o in ops)}]),")
print("];")
print(len(out), file=sys.stderr)
