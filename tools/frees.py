#!/usr/bin/env python3
"""frees.py <game.dll>: Game.dll's destructors that only free (Storm's
SMemFree, #403, through the import's jump at 0x6f6eb558) and store
constants, as src/game/frees_sites.rs: (address, pop, ops). Read from the
DLL's code by a decoder of the few instructions they are made of:

  [test byte [esp+4], 1;] push esi; mov esi, ecx   (this in ESI)
  mov dword [esi+o], c                            store
  mov eax, [esi+o]; test eax, eax; je over; FREE(eax)   a field freed
  mov esi, [esi+o]; test esi, esi; je over; FREE(esi)   the last one's
  test byte [esp+8], 1; [store;] je end; [test esi, esi; je end;] FREE(esi)
  mov eax, esi; pop esi; ret 4                    deleting: this back
  pop esi; ret

FREE(r): push flags; push line; push file; push r; call 0x6f6eb558. Also
`mov eax, [ecx+o]; test; je; FREE(eax); ret` with no ESI. Of any
kind (a called function, open or not, is called in the guest) whose
contract is clean, not replaced by other families.
Ops (src/game/frees.rs): (0, o, c) store; (1, o, file, line, flags) a
field freed, EAX its value or SMemFree's; (2, ...) the same into ESI
(EAX left); (3, file, line, flags, null) this freed when the argument's
bit 0 is set (and this isn't null): EAX this."""
import os, struct, sys
d = open(sys.argv[1], 'rb').read()
pe = struct.unpack_from('<I', d, 0x3c)[0]
n = struct.unpack_from('<H', d, pe + 6)[0]
opt = struct.unpack_from('<H', d, pe + 20)[0]
base = struct.unpack_from('<I', d, pe + 52)[0]
secs = [struct.unpack_from('<IIII', d, pe + 24 + opt + 40 * i + 8) for i in range(n)]
FREE = 0x6F6EB558


def code(at, k):
    a = at - base
    for vs, va, rs, raw in secs:
        if va <= a < va + vs:
            return d[raw + a - va: raw + a - va + k]


class No(Exception):
    pass


def parse(at, size):
    b = code(at, size + 8)
    k = 0

    def need(bs):
        nonlocal k
        if b[k:k + len(bs)] != bs:
            raise No
        k += len(bs)

    def imm():
        # push imm8 (sign-extended) or imm32
        nonlocal k
        if b[k] == 0x6A:
            v = struct.unpack_from('<b', b, k + 1)[0] & 0xFFFFFFFF
            k += 2
        elif b[k] == 0x68:
            v = struct.unpack_from('<I', b, k + 1)[0]
            k += 5
        else:
            raise No
        return v

    def free(reg):
        nonlocal k
        flags, line = imm(), imm()
        if b[k] != 0x68:
            raise No
        file = imm()
        need(bytes([reg]))
        need(b'\xE8')
        t = (at + k + 4 + struct.unpack_from('<i', b, k)[0]) & 0xFFFFFFFF
        k += 4
        if t != FREE:
            raise No
        return file, line, flags

    def disp(rm_want, reg_want=None):
        # a modrm [r+o] / [r] (reg field reg_want): the offset
        nonlocal k
        m = b[k]
        mod, reg, rm = m >> 6, (m >> 3) & 7, m & 7
        if rm != rm_want or rm == 4 or (reg_want is not None and reg != reg_want):
            raise No
        if mod == 0 and rm != 5:
            k += 1
            return 0
        if mod == 1:
            k += 2
            return b[k - 1]
        if mod == 2:
            k += 5
            return struct.unpack_from('<I', b, k - 4)[0]
        raise No

    def je():
        nonlocal k
        need(b'\x74')
        k += 1
        return k + struct.unpack_from('<b', b, k - 1)[0]

    def unlink_template(o):
        # TSLink::Unlink inlined on the link at edi+o (ESI, EAX, ECX, EDX
        # the temporaries): mov esi, [edi+o]; test esi, esi; lea eax,
        # [edi+o]; je end; mov edx, [eax+4]; test edx, edx; jg +4; not
        # edx; jmp +7; mov ecx, eax; sub ecx, [esi+4]; add edx, ecx; mov
        # [edx], esi; mov ecx, [eax]; mov edx, [eax+4]; mov [ecx+4], edx;
        # mov dword [eax], 0; mov dword [eax+4], 0; end:
        t = bytes([0x8B, 0x77, o, 0x85, 0xF6, 0x8D, 0x47, o, 0x74, 0x29, 0x8B, 0x50, 0x04, 0x85, 0xD2, 0x7F, 0x04, 0xF7, 0xD2, 0xEB, 0x07, 0x8B, 0xC8, 0x2B, 0x4E, 0x04, 0x03, 0xD1, 0x89, 0x32, 0x8B, 0x08, 0x8B, 0x50, 0x04, 0x89, 0x51, 0x04, 0xC7, 0x00, 0, 0, 0, 0, 0xC7, 0x40, 0x04, 0, 0, 0, 0])
        if o == 0 or o >= 0x80:
            return False
        return b[k:k + len(t)] == t

    ops = []
    # No ESI: `mov eax, [ecx+o]; test; je; FREE(eax); ret`.
    if b[0] == 0x8B and b[1] & 0xC7 in (0x41, 0x81) and b[1] & 0x38 == 0:
        k = 1
        o = disp(1)
        need(b'\x85\xC0')
        to = je()
        f = free(0x50)
        if to != k:
            raise No
        need(b'\xC3')
        return k, 0, [(1, o) + f]
    deleting = b[:5] == b'\xF6\x44\x24\x04\x01'
    if deleting:
        k = 5
    # This: ESI (push esi; mov esi, ecx), EDI (push esi; push edi; mov edi,
    # ecx: ESI a temporary), or ESI the stack's argument.
    if b[k:k + 5] == b'\x56\x8B\x74\x24\x08':
        k += 5
        ops.append((6,))
        ecx = False
        r, pops = 6, b'\x5E'
    elif b[k:k + 4] == b'\x56\x57\x8B\xF9' and not deleting:
        k += 4
        ecx = True
        r, pops = 7, b'\x5F\x5E'
    else:
        need(b'\x56\x8B\xF1')
        ecx = True
        r, pops = 6, b'\x5E'
    depth = len(pops)
    if deleting:
        # mov dword [esi], vt; je end; FREE(esi); end: mov eax, esi; pop; ret 4
        need(b'\xC7\x06')
        vt = struct.unpack_from('<I', b, k)[0]
        k += 4
        to = je()
        f = free(0x56)
        if to != k:
            raise No
        need(b'\x8B\xC6\x5E\xC2\x04\x00')
        return k, 4, [(0, 0, vt), (3,) + f + (0,)]
    push_r, mov_ecx, mov_eax = 0x50 + r, bytes([0x8B, 0xC8 + r]), bytes([0x8B, 0xC0 + r])
    while True:
        if b[k:k + depth + 1] == pops + b'\xC3' and (not ops or ops[0] != (6,)):
            k += depth + 1
            return k, 0, ops
        if b[k:k + depth + 3] == pops + b'\xC2\x04\x00' and ops and ops[0] == (6,):
            k += depth + 3
            return k, 4, ops
        if b[k:k + 2] == mov_ecx:
            k += 2
            ecx = True
            continue
        if b[k] == 0xE8:
            if not ecx:
                raise No
            t = (at + k + 5 + struct.unpack_from('<i', b, k + 1)[0]) & 0xFFFFFFFF
            if t == FREE:
                raise No
            k += 5
            ops.append((4, t))
            ecx = False
            continue
        if b[k:k + 2] == b'\x33\xC0':
            k += 2
            ops.append((5,))
            continue
        if b[k] == 0x89 and b[k + 1] & 0x38 == 0:  # mov [r+o], eax
            k += 1
            o = disp(r, 0)
            ops.append((7, o))
            continue
        if b[k] in (0x6A, 0x68):  # FREE(r): this, unconditionally
            ops.append((8,) + free(push_r))
            ecx = False
            continue
        if b[k] == 0xC7:
            k += 1
            o = disp(r, 0)
            c = struct.unpack_from('<I', b, k)[0]
            k += 4
            ops.append((0, o, c))
            continue
        if r == 7 and b[k:k + 2] == b'\x8B\x77' and unlink_template(b[k + 2]):
            ops.append((9, b[k + 2]))
            k += 51
            ecx = False
            continue
        if b[k] == 0x8B and b[k + 1] & 0x38 == 0:  # mov eax, [r+o]
            k += 1
            o = disp(r, 0)
            need(b'\x85\xC0')
            to = je()
            f = free(0x50)
            if to != k:
                raise No
            ops.append((1, o) + f)
            ecx = False
            continue
        if b[k] == 0x8B and b[k + 1] & 0x38 == 0x30:  # mov esi, [r+o]
            k += 1
            o = disp(r, 6)
            need(b'\x85\xF6')
            to = je()
            f = free(0x56)
            if to != k:
                raise No
            ops.append((2, o) + f)
            ecx = False
            if r == 6:
                # this lost: the last
                need(b'\x5E\xC3')
                return k, 0, ops
            continue
        if b[k:k + 5] == bytes([0xF6, 0x44, 0x24, 4 + 4 * depth, 0x01]):
            k += 5
            if b[k] == 0xC7:
                k += 1
                o = disp(r, 0)
                c = struct.unpack_from('<I', b, k)[0]
                k += 4
                ops.append((0, o, c))
            end = je()
            null = 0
            if b[k:k + 2] == bytes([0x85, 0xC0 + 9 * r]):
                k += 2
                if je() != end:
                    raise No
                null = 1
            f = free(push_r)
            if end != k:
                raise No
            need(mov_eax + pops + b'\xC2\x04\x00')
            ops.append((3,) + f + (null,))
            return k, 4, ops
        raise No


here = os.path.dirname(os.path.abspath(__file__))
out = []
for l in open(os.path.join(here, '..', 'inventory', 'game.dll', 'functions.tsv')):
    if l.startswith('#'):
        continue
    r = l.rstrip('\n').split('\t')
    if len(r) < 19 or r[17] != '' or r[13] not in ('', 'replaced'):
        continue
    at, size = int(r[0], 16), int(r[1])
    if size > 200:
        continue
    try:
        k, pop, ops = parse(at, size)
    except (No, IndexError, struct.error):
        continue
    # The whole function (int3 padding after it at most), each op a free
    # or a store, one free at least.
    # A ThisArg one frees this (else it isn't one of these).
    if k > size or not any(o[0] not in (0, 6) for o in ops) or (ops[0] == (6,) and not any(o[0] == 8 for o in ops)):
        continue
    out.append((at, pop, ops))
out.sort()
print("//! The destructors of `frees.rs`, read from the")
print("//! DLL's code by `tools/frees.py <game.dll>`.")
print()
print("use super::frees::Op::{self, *};")
print()
print("/// (address, pop, its first bytes, ops)")
print("pub const SITES: &[(u32, u16, &[u8], &[Op])] = &[")
for at, pop, ops in out:
    s = []
    for o in ops:
        if o[0] == 0:
            s.append(f"Store(0x{o[1]:X}, 0x{o[2]:X})")
        elif o[0] in (1, 2):
            s.append(f"{'Field' if o[0] == 1 else 'FieldEsi'}(0x{o[1]:X}, 0x{o[2]:X}, 0x{o[3]:X}, 0x{o[4]:X})")
        elif o[0] == 3:
            s.append(f"{'DeleteNonNull' if o[4] else 'Delete'}(0x{o[1]:X}, 0x{o[2]:X}, 0x{o[3]:X})")
        elif o[0] == 4:
            s.append(f"Call(0x{o[1]:08X})")
        elif o[0] == 5:
            s.append("Zero")
        elif o[0] == 6:
            s.append("ThisArg")
        elif o[0] == 7:
            s.append(f"StoreEax(0x{o[1]:X})")
        elif o[0] == 9:
            s.append(f"Unlink(0x{o[1]:X})")
        else:
            s.append(f"FreeThis(0x{o[1]:X}, 0x{o[2]:X}, 0x{o[3]:X})")
    first = code(at, 3)
    first = first[:1] if first[0] == 0x8B else first
    first = code(at, 5) if ops[0] == (6,) else first
    first = code(at, 4) if first[:2] == b'\x56\x57' else first
    print(f"    (0x{at:08X}, {pop}, &[{', '.join(f'0x{x:02X}' for x in first)}], &[{', '.join(s)}]),")
print("];")
import collections
print(len(out), dict(collections.Counter(tuple(o[0] for o in ops) for _, _, ops in out)), file=sys.stderr)
