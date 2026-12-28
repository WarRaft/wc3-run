#!/usr/bin/env python3
"""native_calls.py <game.dll> asm=<objdump listing> [storm=<Storm.dll>
stormasm=<its listing>] [--all] [--why=<file>]: Game.dll's
functions of x86 the decoder knows, as ops for `src/game/native_calls.rs`
to run: the JASS natives (src/game/native_calls_sites.rs; the argument
count from the registration's signature) and, with --all, every other
function (src/game/call_chains_sites.rs; its stack words as far as
`[esp+k]` reaches, a tail call's as many as T pops, a cdecl T's 8).

The listings are `objdump -d --no-show-raw-insn <dll>`'s, in AT&T syntax
(Intel's gives far fewer sites: the cookie's check isn't seen).

Each site: (address, its stack words, the bytes it pops, the ops). The
function's instructions are followed from its start over its branches
(within its size), each one's state (the stack's depth, the pushes not
yet a call's, the locals' bytes, the kept registers, the cookie) the same
however it's reached, a register read only where every way there wrote
it; the ops in address order, a jump an op's index. Registers by number:
EAX 0, ECX 1, EDX 2, EBX 3, EBP 5, ESI 6, EDI 7. An operand (kind, x, y): 0
register x, 1 the constant x, 2 the dword at register x + y, 3 the byte
there, 4 the local at y, 5 the argument y, 6 the dword at x (a global).

  mov r, [esp+k]          Arg(r, i) / LoadLocal(r, o)
  lea r, [esp+k]          Local(r, o)
  mov [esp+k], r / imm    StoreLocal(o, r) / StoreLocalImm(o, c)
  mov r, imm; xor r, r    Imm(r, c)
  mov r, [g] / [g], r     Global(r, g) / StoreGlobal(g, r)
  mov r, [s+o]            Field(r, s, o); movzx byte/word: FieldB/FieldW
  mov [s+o], r / imm      StoreField(s, o, r) / StoreFieldImm(s, o, c);
                          bytes: StoreByte(s, o, r) / StoreByteImm(s, o, c)
  mov r, s; lea r, [s+o]  Move(r, s); Lea(r, s, o)
  add/or/and/sub/xor r, operand; shl/shr/sar r, c; inc/dec/neg/not r
                          Alu(kind, r, operand)  (kinds: x86's /digit,
                          shl 10, shr 11, sar 12, inc 13, dec 14, neg 15,
                          not 16)
  add/or/and/sub/xor/inc/dec [s+o], c   AluMem(kind, s, o, c)
  add/or/and/sub/xor [g], r             AluGlobalReg(kind, g, r)
  rol/ror r, c            Alu(19 / 20, r, c)
  movzx/movsx r, r8/r16   Movzx(d, s, bits | shift << 8 | signed << 16)
  add/or/and/sub/xor byte [s+o], c      AluMemB(kind, s, o, c)
  add/or/and/sub/xor word [s+o], c      AluMemW(kind, s, o, c)
  add/or/and/sub/xor byte [s+o], r8     AluMemBR(kind, s, o, r)
  cmp a, b; test a, b     Cmp(a, b) / Test(a, b); bytes CmpB / TestB
  setcc r8; jcc; jmp      SetCC(r, cc) / Jcc(cc, op) / Jmp(op)
  jmp [T+r*4] (bounded)   Switch(r, n) then n Jmp(op)
  div/idiv r; cdq         Div(signed, r); Cdq
  [rep] movs/stos d/b     Movs(size, rep) / Stos(size, rep)
  x87 (D8..DF)            FLd FILd FLdSt FConst FArith FArithSt FSt FISt
                          FStSt FCom FComSt FTst FXch FChs FStsw FLdcw FStcw
  test ah..bh, imm        TestHigh(r, imm)
  push r / imm / operand  Push(r, d) / PushImm(c, d) / PushVal(operand, d)
                          (written where the original's is: d bytes below
                          the return address; a call's arguments in place)
  call T / r / [s+o]      Call(T, n, pop) / CallReg(r, n, pop) /
                          CallMem(s, o, n, pop)
  jmp T / r / [g]         Tail(T, pop) / TailReg(r) / TailGlobal(g)
  jmp [slot]              TailImport(slot, pop)
  sub esp, n              Frame(n)  (first; with an SEH record's 12 bytes)
  call __alloca_probe     Frame(n), Probe(d, ret)  (ECX and ret d bytes
                          under the return address, as the probe leaves)
  pop r (kept)            RestoreReg(r)
  ret / ret n             Ret / RetN(n)

A call takes the pushes its callee pops (every `ret` of it the same;
none: the functions its tail jumps go to), or an `add esp` right after
says it pops none; the pushes under them a later call's, all taken by an
exit. A method's (`call r`, `call [s+o]`) all the pushes, or an `add esp`
after. Flags: `cmp` (and `sub`) every condition but parity and overflow,
the rest zero and sign; a branch's on flags it knows only.

An SEH frame (`push -1; push handler; mov eax, fs:[0]; push eax` then
`sub esp, n`; `mov fs:[0]` of its record, put back at the end) and the
/GS cookie (`xor r, esp` of `__security_cookie`, pushed or kept in a
local, checked by `__security_check_cookie` at the end): no ops, their
words locals: wc3-run delivers no exception (RaiseException stops the
process, a fault is its crash report), so nothing reads them.

Only functions whose contract is clean (inventory's contract column
empty or EXIT: their tail jumps are ours, `contract.rs`'s TAILS)."""
import bisect, multiprocessing, os, re, struct, sys
d = open(sys.argv[1], 'rb').read()
pe = struct.unpack_from('<I', d, 0x3c)[0]
nsec = struct.unpack_from('<H', d, pe + 6)[0]
opt = struct.unpack_from('<H', d, pe + 20)[0]
base = struct.unpack_from('<I', d, pe + 52)[0]
secs = [struct.unpack_from('<IIII', d, pe + 24 + opt + 40 * i + 8) for i in range(nsec)]


def code(at, k):
    a = at - base
    for vs, va, rs, raw in secs:
        if va <= a < va + vs:
            return d[raw + a - va: raw + a - va + k]


def in_image(g):
    """g in a section of the image, or No (`mov edx, [0x10]` in code never
    run had the check's saving of globals read the host's 0x10)."""
    if not any(base + va <= g < base + va + vs for vs, va, rs, raw in secs):
        raise No('a global out of the image')
    return g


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
for _a in sys.argv[2:]:
    if _a.startswith(('asm=', 'stormasm=')) and 'dword ptr' in open(_a.split('=', 1)[1]).read(1 << 20):
        sys.exit(f"{_a}: in Intel's syntax; objdump -d --no-show-raw-insn's AT&T is needed")


class No(Exception):
    pass


class Leave(No):
    """A direct call popping more than pushed since (its pops known) after
    a method's call that took as many: the method's call at `at` leaves
    them (`push p; call [vt+0xEC]; push eax; call f` with f popping 8)."""

    def __init__(self, at):
        super().__init__('call pops more than pushed')
        self.at = at


# The methods' calls (by address) that leave their words for a later
# call, the function's (`Leave`).
LEAVE = set()
# The words a virtual call (function, vtable offset, the register ECX
# came from) took as its own in the decode, by the call's address: more
# than it's given at another of its calls in the function (`FEWEST`) and
# the decode's not taken, the same method of the same object taking
# different words (0x6F061AA0's vtable+0xEC: none at first, then its
# word taken, the word a later call's; hog.w3g faulted).
TOOK = {}


REGS = {0, 1, 2, 3, 5, 6, 7}

asm = [a.split('=', 1)[1] for a in sys.argv[2:] if a.startswith('asm=')]
if not asm:
    sys.exit('native_calls.py <game.dll> asm=<objdump listing> [--all]')
lines = {}
order = []
for l in open(asm[0]):
    m = re.match(r'^([0-9a-f]{8}):\s+\t(.*)', l)
    if m:
        a = int(m.group(1), 16)
        lines[a] = m.group(2)
        order.append(a)
ends = [a for a in order if lines[a].startswith(('ret', 'jmp'))]

here = os.path.dirname(os.path.abspath(__file__))
fn = {}
for l in open(os.path.join(here, '..', 'inventory', 'game.dll', 'functions.tsv')):
    if l.startswith('#'):
        continue
    r = l.rstrip('\n').split('\t')
    fn[int(r[0], 16)] = r
# The unwind funclets: what the C++ runtime calls with the frame's EBP to
# destroy a local as an exception passes, from the functions' unwind maps
# (FuncInfo: 0x19930520.., the states, the map's address; each state's
# funclet in the map). EBP is their argument. The common ones are
# `unwind.rs`'s.
FUNCLETS = set()
for vs, va, rs, raw in secs:
    for m in re.finditer(rb'[\x20-\x22]\x05\x93\x19', d[raw:raw + rs], re.S):
        if m.start() % 4:
            continue
        n, p = struct.unpack_from('<II', d, raw + m.start() + 4)
        e = code(p, 8 * n) if 0 < n < 0x1000 else None
        if e is not None and len(e) == 8 * n:
            FUNCLETS |= {struct.unpack_from('<I', e, 8 * i + 4)[0] for i in range(n)} & set(fn)
# The CRT's helpers moving their caller's ESP (`__alloca_probe` is
# `_chkstk`; the SEH prolog/epilog): not a call ours can make.
STACK = {a for a, r in fn.items() if r[14].startswith(('__alloca_probe', '__chkstk', '__SEH_prolog', '__SEH_epilog', '__EH_prolog'))}


def u32(b, k):
    return struct.unpack_from('<I', b, k)[0]


def rva_off(d, secs, rva):
    for vs, va, rs, raw in secs:
        if va <= rva < va + max(vs, rs):
            return raw + rva - va


def pe_of(d):
    pe = struct.unpack_from('<I', d, 0x3c)[0]
    n = struct.unpack_from('<H', d, pe + 6)[0]
    opt = struct.unpack_from('<H', d, pe + 20)[0]
    base = struct.unpack_from('<I', d, pe + 52)[0]
    secs = [struct.unpack_from('<IIII', d, pe + 24 + opt + 40 * i + 8) for i in range(n)]
    dirs = [struct.unpack_from('<II', d, pe + 24 + 96 + 8 * i) for i in range(16)]
    return base, secs, dirs


# The imports: each IAT slot's (dll, name or '#ordinal'); the jump stubs
# (`jmp [slot]`) to them.
def imports_of(d):
    out = {}
    base, secs, dirs = pe_of(d)
    k = rva_off(d, secs, dirs[1][0])
    while k is not None:
        ilt, _, _, name, iat = struct.unpack_from('<IIIII', d, k)
        if name == 0:
            break
        dll = d[rva_off(d, secs, name):].split(b'\0')[0].decode().lower()
        j = 0
        while True:
            e = struct.unpack_from('<I', d, rva_off(d, secs, ilt or iat) + 4 * j)[0]
            if e == 0:
                break
            nm = '#%d' % (e & 0xFFFF) if e & 0x80000000 else d[rva_off(d, secs, e) + 2:].split(b'\0')[0].decode()
            out[base + iat + 4 * j] = (dll, nm)
            j += 1
        k += 20
    return out


IMPORTS = imports_of(d)

# What an import pops: Storm's by its export's code (its first `ret`),
# MSVCR80's 0 (cdecl), the rest as wc3-run's src/win declares them
# (`"Name" => stdcall(n`).
STORM = {}
STORM_TAIL = {}
_storm = [a.split('=', 1)[1] for a in sys.argv[2:] if a.startswith('storm=')]
_stormasm = [a.split('=', 1)[1] for a in sys.argv[2:] if a.startswith('stormasm=')]
if _storm and _stormasm:
    sd = open(_storm[0], 'rb').read()
    sbase, ssecs, sdirs = pe_of(sd)
    k = rva_off(sd, ssecs, sdirs[0][0])
    ordbase, nfun = struct.unpack_from('<II', sd, k + 16)
    funcs = rva_off(sd, ssecs, struct.unpack_from('<I', sd, k + 28)[0])
    sl = []
    for l in open(_stormasm[0]):
        m = re.match(r'^([0-9a-f]{8}):\s+(?:[0-9a-f]{2} )*\s*\t(.*)', l)
        if m:
            sl.append((int(m.group(1), 16), m.group(2)))
    saddr = [a for a, _ in sl]
    SIMPORTS = imports_of(sd)
    STORM_TAIL = {}
    for i in range(nfun):
        rva = struct.unpack_from('<I', sd, funcs + 4 * i)[0]
        if not rva:
            continue
        j = bisect.bisect_left(saddr, sbase + rva)
        for a, x in sl[j:j + 4000]:
            if x.startswith('int3'):
                break
            if x.startswith('ret'):
                m = re.search(r'\$0x([0-9a-f]+)', x)
                STORM[ordbase + i] = int(m.group(1), 16) if m else 0
                break
            # A tail jump to one of Storm's imports before any `ret`:
            # that import's (as src/win declares it, below).
            m = re.match(r'jmpl\s+\*0x([0-9a-f]+)$', x.strip())
            if m:
                STORM_TAIL[ordbase + i] = SIMPORTS.get(int(m.group(1), 16), ('', ''))[1]
                break
WIN = {}
for f in os.listdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src', 'win')):
    if f.endswith('.rs'):
        # `"A" | "B" => stdcall(n` (every name of an arm)
        for m in re.finditer(r'((?:"[A-Za-z_0-9]+"\s*\|\s*)*"[A-Za-z_0-9]+")\s*=> stdcall\((\d+)', open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src', 'win', f)).read()):
            for nm in re.findall(r'"([A-Za-z_0-9]+)"', m.group(1)):
                WIN[nm] = 4 * int(m.group(2))


# wsock32's ordinals, as src/win/wsock32.rs names them.
WSOCK = {int(o): nm for o, nm in re.findall(r'(\d+) => "(\w+)"', open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src', 'win', 'wsock32.rs')).read())}
# Arms src/win's pattern doesn't see (`"bind" | "connect" => { ...;
# stdcall(3`), and the stdcall imports it doesn't have (the game calls
# them as they are): their arguments, from their declarations
# (WINAPI/APIENTRY).
WIN_ARGS = {
    'glLightf': 3, 'glMaterialfv': 3, 'glTexParameteri': 3, 'glPixelStorei': 2, 'glTexImage2D': 9,
    'glTexSubImage2D': 9, 'glTexEnvi': 3, 'glBlendFunc': 2, 'glAlphaFunc': 2, 'glFogf': 2, 'glTexGeni': 3,
    'glColorMaterial': 2, 'glPolygonOffset': 2, 'wglSwapLayerBuffers': 2, 'glScissor': 4, 'glNormal3fv': 1,
    'GetSysColorBrush': 1, 'DrawTextA': 5, 'CreateAcceleratorTableA': 2, 'IsDialogMessageA': 2, 'DrawFocusRect': 2,
    'CreatePen': 3, 'SetTextAlign': 2, 'SetBkMode': 2, 'ImageList_BeginDrag': 4, 'ImageList_DragEnter': 3,
    'GetTimeFormatA': 6, 'SHGetPathFromIDListA': 2, 'ImmGetCompositionStringA': 4, 'ImmNotifyIME': 4,
    'ImmGetCandidateListA': 4, 'ImmGetConversionStatus': 3, 'ImmGetOpenStatus': 1,
    'glLoadMatrixf': 1, 'glEnable': 1, 'glClear': 1, 'glReadPixels': 7, 'glDepthRange': 4, 'glFinish': 0,
    'glColorPointer': 4, 'glNormalPointer': 3, 'glGetIntegerv': 2, 'glBindTexture': 2, 'glFogfv': 2,
    'glDrawBuffer': 1, 'wglDeleteContext': 1, 'GetClipboardData': 1, 'CloseClipboard': 0,
    'CreateSolidBrush': 1, 'SetTextColor': 2, 'SetScrollPos': 4, 'UpdateWindow': 1,
    'CreateDialogIndirectParamA': 5, 'GetOpenFileNameA': 1, 'SHBrowseForFolderA': 1,
    'ImageList_Add': 3, 'ImageList_DragLeave': 1,
    'bind': 3, 'connect': 3, 'getsockname': 3, 'getpeername': 3, 'recv': 4, 'recvfrom': 6, 'select': 5,
    'send': 4, 'sendto': 6, 'setsockopt': 5, 'getsockopt': 5, 'ioctlsocket': 3,
    'ImageList_Create': 5, 'ImageList_Destroy': 1, 'ImageList_DragMove': 2, 'ImageList_EndDrag': 0,
    'ImageList_GetImageCount': 1, 'ImageList_Replace': 4, 'InitCommonControlsEx': 1, '_TrackMouseEvent': 1,
    'GetSaveFileNameA': 1, 'CreateDIBitmap': 6, 'CreateFontA': 14, 'CreateRectRgnIndirect': 1,
    'GetBkColor': 1, 'SetBkColor': 2, 'CompareFileTime': 2, 'CreateProcessA': 10, 'GetDateFormatA': 6,
    'GlobalLock': 1, 'LoadLibraryA': 1, 'OpenMutexA': 3, 'ResetEvent': 1, 'SetEvent': 1, 'SetFileTime': 4,
    'SuspendThread': 1, 'CoCreateInstance': 5, 'CoInitialize': 1, 'CoUninitialize': 0,
    'glClearColor': 4, 'glDeleteTextures': 2, 'glDepthFunc': 1, 'glDepthMask': 1, 'glDisable': 1,
    'glDisableClientState': 1, 'glDrawElements': 4, 'glEnableClientState': 1, 'glFogi': 2,
    'glGenTextures': 2, 'glGetString': 1, 'glLightModelfv': 2, 'glLightfv': 3, 'glMatrixMode': 1,
    'glReadBuffer': 1, 'glTexCoordPointer': 4, 'glVertexPointer': 4, 'glViewport': 4, 'wglMakeCurrent': 2,
    'DragQueryFileA': 4, 'FindExecutableA': 3, 'SHGetMalloc': 1, 'ChangeDisplaySettingsExA': 5,
    'ClientToScreen': 2, 'CreateMenu': 0, 'DeleteMenu': 3, 'DestroyAcceleratorTable': 1, 'DestroyMenu': 1,
    'GetClassLongA': 2, 'GetMenu': 1, 'GetMenuItemCount': 1, 'GetMenuItemInfoA': 4, 'GetPropA': 2,
    'GetScrollInfo': 3, 'GetSysColor': 1, 'GetWindowInfo': 2, 'GetWindowTextLengthA': 1,
    'InsertMenuItemA': 4, 'InvalidateRect': 3, 'MapWindowPoints': 4, 'MessageBeep': 1, 'OpenClipboard': 1,
    'RegisterClassA': 1, 'RegisterClassExA': 1, 'RemovePropA': 2, 'ScreenToClient': 2, 'SetClassLongA': 3,
    'SetMenuItemInfoA': 4, 'SetParent': 2, 'SetPropA': 3, 'SetScrollInfo': 4, 'SetWindowPlacement': 2,
    'TrackPopupMenu': 7, 'TranslateAcceleratorA': 3, 'WindowFromPoint': 2, 'InternetCanonicalizeUrlA': 4,
}


def import_pops(slot):
    dll, nm = IMPORTS.get(slot, ('', ''))
    if dll == 'wsock32.dll' and nm.startswith('#'):
        nm = WSOCK.get(int(nm[1:]), nm)
    if dll == 'mss32.dll' and re.search(r'@\d+$', nm):
        # stdcall's decoration: the bytes it pops.
        return int(nm.rsplit('@', 1)[1])
    if nm not in WIN and nm in WIN_ARGS:
        return 4 * WIN_ARGS[nm]
    if dll == 'storm.dll' and nm.startswith('#'):
        o = int(nm[1:])
        if o in STORM:
            return STORM[o]
        return WIN.get(STORM_TAIL.get(o, ''))
    if dll == 'msvcr80.dll':
        return 0
    return WIN.get(nm)


STARTS = sorted(fn)


def extent(t):
    """T's size: the inventory's, which may stop short of the last `ret`
    (a call it took for one never returning last): its last instruction
    not a `ret` or `jmp`, on to the first one (before padding or the next
    function)."""
    e = t + int(fn[t][1])
    k = bisect.bisect_left(STARTS, t + 1)
    nxt = STARTS[k] if k < len(STARTS) else e
    x = bisect.bisect_left(order, e)
    while 0 < x < len(order) and not lines[order[x - 1]].startswith(('ret', 'jmp')) and order[x] < nxt and not lines[order[x]].startswith('int3'):
        x += 1
    if x < len(order):
        e = max(e, order[x])
    return e - t


def extent_far(t):
    """T's size over the starts after it: on to the first `int3` or
    `nop` after a `ret` or `jmp` (at most 0x1000 bytes)."""
    e = t + extent(t)
    x = bisect.bisect_left(order, e)
    while x < len(order) and order[x] < t + 0x1000:
        if lines[order[x]].startswith(('int3', 'nop')) and lines[order[x - 1]].startswith(('ret', 'jmp')):
            return order[x] - t
        x += 1
    return e - t


def vthunk(t, depth=0):
    """T only a virtual call: straight on (no branch, call, push or pop,
    nothing of ESP) to a `jmp r` or `jmp [m]`, or a `jmp` to such a
    function (`mov eax, [ecx]; mov edx, [eax+o]; jmp edx`)."""
    i = bisect.bisect_left(order, t)
    if depth > 4 or i >= len(order) or order[i] != t:
        return False
    for j in range(12):
        if i + j >= len(order):
            return False
        x = lines[order[i + j]].split('#')[0].strip()
        if x.startswith('jmpl\t*'):
            return True
        if x.startswith('jmp\t'):
            m = re.match(r'jmp\s+0x([0-9a-f]+)', x)
            return bool(m) and vthunk(int(m.group(1), 16), depth + 1)
        if x.split('\t')[0] not in ('movl', 'leal', 'addl', 'subl', 'andl', 'orl', 'xorl', 'movzbl', 'movzwl') or 'esp' in x or 'ebp' in x:
            return False
    return False


def switch_in(x, t, e):
    """`jmp [T + r*4]` whose table's first target is in t..e: a switch,
    not an exit."""
    m = re.match(r'jmpl\s+\*0x([0-9a-f]+)\(,%\w+,4\)', x)
    if not m:
        return False
    tb = code(int(m.group(1), 16), 4)
    return bool(tb) and len(tb) == 4 and t <= u32(tb, 0) < e


def rets_in(f):
    """Whether F's exits are `ret`s alone (no tail jump out)."""
    e = f + extent(f)
    for a in ends[bisect.bisect_left(ends, f):bisect.bisect_left(ends, e)]:
        x = lines[a]
        if x.startswith('ret') or switch_in(x, f, e):
            continue
        m = re.match(r'jmp\s+0x([0-9a-f]+)', x)
        if not m or not f <= int(m.group(1), 16) < e:
            return False
    return True


def pops(t, depth=0):
    """What T pops: its every `ret`'s (within its size), the same; with
    none, the functions its `jmp`s out of it go to (all the same); None
    if they differ, a `jmp r`, or none at all. An import's jump stub:
    the import's."""
    if t in STACK:
        return None
    c = code(t, 6)
    if c and c[:2] == b'\xFF\x25':
        return import_pops(u32(c, 2))
    r = fn.get(t)
    if r is None and depth <= 8:
        # Inside a function (a tail jump into another's shared end, code
        # the inventory made no function of): its every `ret` the same,
        # what any way from here pops.
        k = bisect.bisect_right(STARTS, t) - 1
        f = STARTS[k] if k >= 0 else None
        if f is not None and f in fn and f < t < f + extent(f):
            p = pops(f, depth + 1)
            return p if p is not None and rets_in(f) else None
    if r is None and depth <= 8:
        # A function the inventory hasn't (after `int3` padding: a tail
        # jump's `ret` alone): its `ret`s on to the next padding.
        x = bisect.bisect_left(order, t)
        if 0 < x < len(order) and order[x] == t and lines[order[x - 1]].startswith('int3'):
            found = set()
            while x < len(order) and not lines[order[x]].startswith('int3') and order[x] < t + 0x400:
                y = lines[order[x]]
                if y.startswith('ret'):
                    m = re.search(r'\$0x([0-9a-f]+)', y)
                    found.add(int(m.group(1), 16) if m else 0)
                elif y.startswith('j'):
                    # A jump (a jcc too) out of it: not known.
                    m = re.match(r'j\w+\s+0x([0-9a-f]+)', y)
                    if not m or not t <= int(m.group(1), 16) < t + 0x400:
                        return None
                x += 1
            return found.pop() if len(found) == 1 else None
    if r is None or depth > 8:
        return None
    found = set()
    e = t + extent(t)
    i = bisect.bisect_left(ends, t)
    j = bisect.bisect_left(ends, e)
    tails = []
    for a in ends[i:j]:
        x = lines[a]
        if x.startswith('ret'):
            m = re.search(r'\$0x([0-9a-f]+)', x)
            found.add(int(m.group(1), 16) if m else 0)
        elif switch_in(x, t, e):
            continue
        elif '*' in x:
            tails.append(None)
        else:
            m = re.match(r'jmp\s+0x([0-9a-f]+)', x)
            u = int(m.group(1), 16) if m else None
            if u is None or not t <= u < e:
                tails.append(u)
    if not found:
        found = {None if u is None else pops(u, depth + 1) for u in tails}
    return found.pop() if len(found) == 1 else None


def tail_only(t, depth=0):
    """T's exits all tail jumps through pointers (`jmp r`, `jmp [m]`), or
    `jmp`s to such functions: no `ret`. What it pops is its target's, ESP
    at the jump as it came."""
    if t in STACK or fn.get(t) is None or depth > 8:
        return False
    e = t + extent(t)
    i = bisect.bisect_left(ends, t)
    j = bisect.bisect_left(ends, e)
    exits = 0
    for a in ends[i:j]:
        x = lines[a]
        if x.startswith('ret'):
            return False
        if switch_in(x, t, e):
            continue
        if '*' in x:
            exits += 1
            continue
        m = re.match(r'jmp\s+0x([0-9a-f]+)', x)
        u = int(m.group(1), 16) if m else None
        if u is None:
            return False
        if not t <= u < e:
            if not tail_only(u, depth + 1):
                return False
            exits += 1
    return exits > 0


# __security_check_cookie: `cmp ecx, [__security_cookie]; jne ...; rep
# ret`, found by its code.
COOKIE_CHECK = None
for i, a in enumerate(order):
    x = lines[a].split('#')[0].strip()
    if a in fn and re.match(r'cmpl\s+0x6f[0-9a-f]{6}, %ecx$', x) and i + 2 < len(order) and lines[order[i + 1]].startswith('jne') and 'ret' in lines[order[i + 2]]:
        COOKIE_CHECK = a
        COOKIE = int(x.split()[1].rstrip(','), 16)
        break

# The conditions a flag state allows (x86's cc numbers): after `cmp`,
# `sub`, `add` and the logic ops (`and`, `or`, `xor`, `test`: carry and
# overflow 0) all but parity; after `inc`, `dec`, `neg`, shifts zero and
# sign.
ALL_CCS = set(range(16))
CCS = {'z': {4, 5}, 'cmp': ALL_CCS, 'add': ALL_CCS, 'logic': ALL_CCS, 'zs': {4, 5, 8, 9}}


def both_flags(a, b):
    """The flags where two ways meet: what holds of both (ours keeps the
    values themselves, so each way's are right for the conditions both
    allow)."""
    if a == b:
        return a
    if a is None or b is None:
        return None
    return 'z' if 'z' in (a, b) else 'zs' if 'zs' in (a, b) else 'cmp'


def alu_flags(kind):
    return {0: 'add', 5: 'cmp', 1: 'logic', 4: 'logic', 6: 'logic'}.get(kind, 'zs')


def s8(b, k):
    return struct.unpack_from('<b', b, k)[0]


def u32(b, k):
    return struct.unpack_from('<I', b, k)[0]


def s32(b, k):
    return struct.unpack_from('<i', b, k)[0]


class St:
    """The state at an instruction (cookie: 1 made, 2 pushed)."""
    __slots__ = ('lim', 'body', 'depth', 'pushed', 'frame', 'saved', 'cookie', 'known', 'written', 'flags', 'fp', 'took')

    def __init__(self):
        self.depth, self.pushed, self.frame, self.saved, self.cookie = 0, 0, 0, (), 0
        self.body = False
        # An aligned frame (`push ebp; mov ebp, esp; and esp, -A; sub esp,
        # N`): A (EBP the frame's while 5 isn't written; depth counted from
        # the aligned base); -1 after `mov esp, ebp`, its `pop ebp` next.
        self.fp = 0
        # A switch's bound: ('cmp', r, v, end) after `cmp r, v`; ('n', r,
        # n, end) once r < n (`ja` past it, a byte table read by it);
        # good only at `end`, the next instruction's start.
        self.lim = None
        self.known = frozenset({0, 1, 2, 3, 6, 7})
        self.written = frozenset()
        self.flags = None
        # The last method's call that took its words: (its address, how
        # many), for `Leave`.
        self.took = None

    def copy(self):
        s = St()
        for a in St.__slots__:
            setattr(s, a, getattr(self, a))
        return s

    def shape(self):
        return (self.depth, self.pushed, self.frame, self.saved, self.cookie, self.fp)


def bound(lim):
    """A constant (`('imm', r, v, end)`) as a switch's bound: r below v
    and one."""
    if lim and lim[0] == 'imm':
        return ('n', lim[1], lim[2] + 1, lim[3])
    return lim


def bounds(a, c):
    """Two ways' bounds where they meet: the same register's, the greater
    (a switch's table read so far, `xor eax, eax; jmp switch` meeting
    `cmp eax, 3; ja`); None if not both bounds of one."""
    a, c = bound(a), bound(c)
    if a and c and a[0] == c[0] == 'n' and a[1] == c[1] and a[3] == c[3]:
        return ('n', a[1], max(a[2], c[2]), a[3])
    return None


# What the methods' calls of the last decode pop, by their address.
POPPED = {}


# Where the tries of a function stopped: {(the instruction, the line here,
# what it said): how many}.
STOPS = {}


def decode(at, nargs, size):
    b = code(at, size + 16)
    states = {0: St()}
    if at in FUNCLETS:
        states[0].known |= {5}
    instrs = {}
    work = [0]
    exits = set()
    while work:
        k = work.pop()
        st = states[k].copy()
        try:
            ops, nxt, ln, ex = step(at, b, k, st, nargs, size)
        except (No, IndexError, struct.error, KeyError, TypeError) as e:
            # (For --why: where the tries stopped, how many at each.)
            line = e.__traceback__
            while line.tb_next:
                line = line.tb_next
            where = STOPS.setdefault(at, {})
            key = (at + k, line.tb_lineno, f"{e} {st.shape()}")
            where[key] = where.get(key, 0) + 1
            raise
        if any(o[0] in ('Call', 'CallReg', 'CallMem', 'CallGlobal', 'CallImport', 'Jcc', 'Jmp') for o in ops):
            for _, s2 in nxt:
                s2.body = True
        instrs[k] = (ops, [k2 for k2, _ in nxt], ln)
        if ex is not None:
            exits.add(ex)
        for k2, s2 in nxt:
            if not 0 <= k2 < size:
                raise No('runs past its end')
            old = states.get(k2)
            if old is None:
                states[k2] = s2
                work.append(k2)
                continue
            if old.shape() != s2.shape():
                where = STOPS.setdefault(at, {})
                where[at + k2, 0, f'{old.shape()} {s2.shape()}'] = where.get((at + k2, 0, f'{old.shape()} {s2.shape()}'), 0) + 1
                raise No('the stack differs where ways meet')
            # 9 (EAX's upper bits not ours) if either way's.
            known = (old.known & s2.known) | ((old.known | s2.known) & {9})
            flags = both_flags(old.flags, s2.flags)
            written = old.written | s2.written
            lim = old.lim if old.lim == s2.lim else bounds(old.lim, s2.lim)
            if known != old.known or flags != old.flags or written != old.written or lim != old.lim:
                old.known, old.flags, old.written, old.lim = known, flags, written, lim
                work.append(k2)
    # A tail jump through a pointer (`jmp r`, `jmp [g]`) pops as the
    # function's other exits (its callers clean up as they say; the
    # methods' stub then pops as the function's `ret n`).
    if ('pop', 'tail') in exits:
        exits.discard(('pop', 'tail'))
        if len(exits) != 1 or ('pop', 'any') in exits:
            raise No('a tail call whose pops are not known')
        (_, p), = exits
        instrs = {k: ([o[:2] + (p,) if o[0] == 'Tail' and o[2] is None else o for o in i[0]],) + i[1:] for k, i in instrs.items()}
    if ('pop', 'any') in exits:
        exits.discard(('pop', 'any'))
        if not exits:
            exits.add(('pop', 0 if not ALL else None))
        elif len(exits) != 1 or None in [e[1] for e in exits]:
            raise No('exits pop differently')
    if len(exits) != 1:
        raise No('exits pop differently')
    POPPED.clear()
    POPPED.update({at + k: o[-1] for k, i in instrs.items() for o in i[0] if o[0] in ('CallReg', 'CallMem')})
    keys = sorted(instrs)
    for i in range(len(keys) - 1):
        if keys[i] + instrs[keys[i]][2] > keys[i + 1]:
            raise No  # a jump into an instruction
    # Address order; a jump's target an op's index; one Frame (the most)
    # first.
    frame = max([o[1] for k in keys for o in instrs[k][0] if o[0] == 'Frame'] + [0])
    al = [o for k in keys for o in instrs[k][0] if o[0] == 'AlignFrame']
    if al:
        # An aligned frame's locals made by a `sub esp` after a first
        # instruction (`and esp, -8; mov eax, [ebp+8]; sub esp, n`): one
        # AlignFrame of them all.
        out = [('AlignFrame', al[0][1], max(al[0][2], frame))]
    else:
        out = [('Frame', frame)] if frame else []
    label = {}
    for i, k in enumerate(keys):
        label[k] = len(out)
        ops, nxt, ln = instrs[k]
        out.extend(o for o in ops if o[0] not in ('Frame', 'AlignFrame'))
        jumps = any(o[0] == 'Jmp' for o in ops)
        ft = k + ln if k + ln in nxt and not jumps else None
        if ft is not None and (i + 1 >= len(keys) or keys[i + 1] != ft):
            out.append(('Jmp', ('label', ft)))
    res = [tuple(label[x[1]] if isinstance(x, tuple) else x for x in o) for o in out]
    return res, exits.pop()


KEEP = 0x100
# Ops writing only their first operand, a register (not the flags).
LOADS = ('Move', 'LoadLocal', 'Arg', 'Field', 'FieldB', 'FieldW', 'Imm', 'Global', 'Lea', 'Local', 'ArgAddr', 'Movzx')
# The x87's ops that change neither EFLAGS nor a general register.
X87_QUIET = ('FLd', 'FILd', 'FLdSt', 'FConst', 'FArith', 'FArithSt', 'FSt', 'FISt', 'FStSt', 'FCom', 'FComSt', 'FXch', 'FChs', 'FLdcw', 'FStcw')
STORES = ('StoreGlobalImm', 'StoreLocal', 'StoreLocalImm', 'StoreArg', 'StoreArgImm', 'StoreField', 'StoreFieldImm', 'StoreGlobal', 'StoreByte', 'StoreByteImm', 'StoreW', 'StoreWImm', 'StoreByteHigh', 'StoreCC')
PUSH_LOCAL = False
BODY_ARGS = False
# A push of EBX/EBP/ESI/EDI not yet written decided the other way than
# the try's (kept / an argument), by its address: one function keeps a
# register on one way and passes it on another (`push esi; call f; mov
# esi, eax` there, `push ebx; push ebp; push ecx; call [m]` here). Tried
# one at a time once every try failed (`site`); CHOICES the addresses
# where a run decided.
FLIP = set()
CHOICES = []
# A `sub esp, n` past the first instruction, nothing on the stack yet, is a
# call's arguments' room (`sub esp, 8; fstp [esp+4]; fstp [esp]; call T`
# in a function without locals), not the locals: a function's last tries.
ARGS_ROOM = False
REG_KEEP = False
# The fewest words pushed for a virtual call (function, vtable offset,
# object's register), by the call's address, and whether a method is
# given only those of its other calls (a later try's). Not its own call's
# in another try: a method that took a word there (`push eax; call
# [vt+0x368]; push eax; call [vt+0x2FC]`, the first taking none, seen
# so in a try) would make the next one leave its word (0x6F037580).
FEWEST = {}
USE_FEWEST = False


def fewest(key, but):
    """The fewest words the virtual call `key` is given at a call of it
    other than at `but`; None if none."""
    seen = [n for a, n in FEWEST.get(key, {}).items() if a != but]
    return min(seen) if seen else None


def method_key(a):
    """The virtual call at a: (vtable offset, the register ECX came
    from); None if not seen in the few instructions before it."""
    i = bisect.bisect_left(order, a)
    x = lines[a].split('#')[0].strip()
    m = re.match(r'calll\s+\*(0x[0-9a-f]+)?\(%e[a-z]{2}\)$', x)
    off = int(m.group(1) or '0', 16) if m else None
    r = re.match(r'calll\s+\*%(e[a-z]{2})$', x)
    obj = None
    for j in range(1, 10):
        if i - j < 0:
            break
        y = lines[order[i - j]].split('#')[0].strip()
        if y.startswith(('call', 'ret', 'jmp', 'j')) or order[i - j] in fn:
            break
        if off is None and r:
            mm = re.match(r'movl\s+(0x[0-9a-f]+)?\(%e[a-z]{2}\), %' + r.group(1) + '$', y)
            if mm:
                off = int(mm.group(1) or '0', 16)
        if obj is None:
            mm = re.match(r'movl\s+%(e[a-z]{2}), %ecx$', y)
            if mm:
                obj = mm.group(1)
    if off is None or obj is None:
        return None
    return (off, obj)


NOARGS = {}
# The bytes popped of a function whose exits are all tail jumps through
# pointers (`jmp r`, `jmp [g]`): none known, the stand-in's a real tail jump.
TAIL_ONLY = 0xFFFF
# The stack words a function reaches with `[esp+k]` as a local past its
# locals (an argument's byte, one past `nargs`): `words`'s too.
REACH = {}
ARG_REACH = 64


def noargs(t):
    """T reads no stack word of its caller's (its ops say: decoded, none
    read, none popped); None of a function not decoded."""
    global PUSH_LOCAL, ASSIGN
    if t not in NOARGS:
        NOARGS[t] = False  # while it's decoded: a recursion's not known
        keep, assign = PUSH_LOCAL, ASSIGN
        ASSIGN = None
        try:
            ops, pop = site(t, 16)
            NOARGS[t] = pop != TAIL_ONLY and words(ops, pop, t) == 0
        except (No, IndexError, struct.error, KeyError, TypeError):
            pass
        finally:
            PUSH_LOCAL, ASSIGN = keep, assign
    return NOARGS[t]


# Whose `ret`s differ by a part of its own it calls (a `__finally`'s).
POPS = {0x6F4F44D0: 12}


def pops_of(t):
    """`pops`; not known by its `ret`s alone (its exits tail jumps to
    different places): what its decode ends with."""
    global PUSH_LOCAL, ASSIGN, BODY_ARGS, REG_KEEP, USE_FEWEST, LATER_ALL
    p = pops(t)
    if p is None and t not in POPS and t in fn and t not in STACK and not vthunk(t) and not tail_only(t):
        POPS[t] = None  # while it's decoded
        keep = (PUSH_LOCAL, ASSIGN, BODY_ARGS, REG_KEEP, USE_FEWEST, LATER_ALL, list(CHOICES), set(FLIP))
        PUSH_LOCAL = BODY_ARGS = REG_KEEP = USE_FEWEST = LATER_ALL = False
        ASSIGN = None
        try:
            q = site(t, 16)[1]
            POPS[t] = q if q != TAIL_ONLY else None
        except (No, IndexError, struct.error, KeyError, TypeError):
            pass
        finally:
            PUSH_LOCAL, ASSIGN, BODY_ARGS, REG_KEEP, USE_FEWEST, LATER_ALL, c, f = keep
            CHOICES[:] = c
            FLIP.clear()
            FLIP.update(f)
    return POPS.get(t) if p is None else p


def under(st, p, t=None):
    """A call given no pushes (or a method its pushes, p None) right over
    the locals (no kept register between): its arguments may be them (`push
    ecx; call f; pop ecx`, `mov [esp], eax; call f`): what it reads there
    not known, unless T is decoded and reads none."""
    if t is not None and noargs(t):
        return
    # A direct call's (or an import's) are noted by the check (its
    # stand-in the words over its return address: `seen_words`); a
    # method's aren't. (The last tries take it: the locals end right where
    # the function's own `add esp` says only if the method popped none, and
    # what it reads there is the original's place, ours the same.)
    if LATER_ALL and not st.fp:
        return
    if p is None and not st.pushed and st.frame and 4 * st.depth == st.frame and not st.saved and not st.cookie:
        raise No('a call over the locals')


# Where the listing's jumps go: an `add esp` there isn't taken with the
# call before it (`call a; jmp L; ...; call b; L: add esp, 24`: both ways'
# words dropped by the one instruction).
JUMPED = {int(m[1], 16) for x in lines.values() for m in [re.match(r'j[a-z]+\s+(?:0x)?([0-9a-f]+)', x)] if m}


def modrm_len(b, j):
    """The length of the ModRM at b[j] with its SIB and displacement."""
    mm = b[j]
    md, rm = mm >> 6, mm & 7
    if md == 3:
        return 1
    ln = 1
    if rm == 4:
        ln += 1
        if md == 0 and b[j + 1] & 7 == 5:
            return ln + 4
    elif md == 0 and rm == 5:
        return ln + 4
    return ln + {0: 0, 1: 1, 2: 4}[md]


# later_part's later calls past the first T (site's last tries).
LATER_ALL = False


def later_part(at, b, j, n):
    """After a method's call given n words (b[j] the instruction after
    it): the words of them a direct call T a few loads and pushes later
    takes (T popping more than pushed since: `push a; push b; call [m];
    mov edx, eax; lea ecx, [esp+k]; call T` with T popping 4), the
    method the rest (the pushed last); 0 if none or not seen. Direct
    calls taking only what was pushed since passed over; a later one
    popping more than pushed since T takes more of them (`push a; push
    b; call [m]; mov edx, eax; call T; push eax; call U`, T popping 4, U
    8: a and b theirs, the method's none): only with LATER_ALL, a
    function's last tries (the methods' pops the check can't see: the
    functions T alone decoded stay as they were checked).
    """
    m = 0
    w = 0
    for _ in range(10):
        if j + 2 > len(b):
            break
        o = b[j]
        if o in (0x8B, 0x8D) and (b[j + 1] >> 3) & 7 != 4:
            j += 1 + modrm_len(b, j + 1)
        elif 0xB8 <= o <= 0xBF and o != 0xBC:
            j += 5
        elif 0x50 <= o <= 0x57 and o != 0x54:
            j, m = j + 1, m + 1
        elif o == 0x6A:
            j, m = j + 2, m + 1
        elif o == 0x68:
            j, m = j + 5, m + 1
        elif o == 0xE8:
            t = (at + j + 5 + s32(b, j + 1)) & 0xFFFFFFFF
            p = pops(t) if t in fn else None
            if p is None or p % 4:
                break
            if p // 4 <= m:
                # Its own pushes since: on to the next.
                m -= p // 4
                j += 5
                continue
            w += p // 4 - m
            if not LATER_ALL:
                return w if w < n else 0
            m = 0
            j += 5
        else:
            break
    return w if w <= n else 0


def later_takes(at, b, j, n):
    """After a method's call (b[j] the instruction after it): `[mov ecx,
    eax;] call T` with T popping all the n pushed before: the n are T's,
    the method's none."""
    # Only `[mov ecx, eax;] call T` right after it: with movs and pushes
    # between, a site (+0x61aa0) the check passed made the replay call 0.
    m = 0
    if b[j:j + 2] in (b'\x8B\xC8', b'\x89\xC1'):
        j += 2
    for _ in range(1):
        if j + 2 > len(b):
            return False
        o = b[j]
        if o in (0x8B, 0x89) and (b[j + 1] >> 3) & 7 != 4 and not (o == 0x89 and b[j + 1] >> 6 == 3 and b[j + 1] & 7 == 4):
            j += 1 + modrm_len(b, j + 1)
        elif 0x50 <= o <= 0x57 and o != 0x54:
            j, m = j + 1, m + 1
        elif o == 0x6A:
            j, m = j + 2, m + 1
        elif o == 0x68:
            j, m = j + 5, m + 1
        elif o == 0xE8:
            t = (at + j + 5 + s32(b, j + 1)) & 0xFFFFFFFF
            p = pops(t) if t in fn else None
            # All of them: a method taking some of its own, T the rest
            # (pushed before it: `push a; push b; call [m]; push eax; call
            # T`) has T pop fewer. The check can't tell (the methods' stub
            # pops as ours says): a T popping fewer made the game call 0.
            return p is not None and p == 4 * (m + n)
        else:
            return False
    return False


def gone_with(st, v):
    """Whether `add esp, v` takes the pushed words and all the locals."""
    return st.pushed < KEEP and st.frame and v == 4 * st.pushed + st.frame and not st.saved and not st.cookie and not st.fp


def take(at, st, p, b, j, t=None):
    """A call (b[j] the instruction after it) of a callee popping p:
    its pushes (n), the bytes it pops, the length of an `add esp` after
    it taken with it. Stdcall: the p / 4 pushed last. Cdecl (p 0) with an
    `add esp, 4m` after: the m pushed last. Cdecl without (the compiler
    pops them with a later call's, `push a; call f; push b; call g; add
    esp, 8`: f's may be none, a g's): every push passed and all left
    (n | KEEP), as on the original's stack; the later call takes them.
    A callee given more than it reads doesn't see the rest; one reading
    its own (cdecl, then not the later's) sees them as the original's.
    """
    if p is None or p % 4:
        raise No('call pops')
    under(st, p, t)
    # An `add esp` after a stdcall callee isn't its: earlier calls' words
    # (`Drop`) or the locals, decoded on its own.
    if b[j:j + 2] == b'\x83\xC4' and p == 0 and at + j not in JUMPED:
        if b[j + 2] % 4:
            raise No
        m = b[j + 2] // 4
        if m > st.pushed and not st.pushed and 4 * m == st.frame and not st.saved and not st.cookie:
            # The locals gone right after it (`sub esp, 8; mov [esp], a;
            # mov [esp+4], b; call f; add esp, 8`: its arguments the
            # locals, read over its return address): none its, the `add
            # esp` decoded on its own.
            return 0, 0, 0
        if m > st.pushed:
            if st.took and st.took[1] == m - st.pushed:
                raise Leave(st.took[0])
            if st.pushed and gone_with(st, 4 * m):
                # Its words and the locals at once: the `add esp`'s own.
                return st.pushed | KEEP, 0, 0
            raise No('add esp after a call: not its pushes')
        st.depth -= m
        st.pushed -= m
        return m, 0, 3
    if p:
        if p // 4 > st.pushed:
            if st.took and st.took[1] == p // 4 - st.pushed:
                raise Leave(st.took[0])
            raise No('call pops more than pushed')
        st.depth -= p // 4
        st.pushed -= p // 4
        return p // 4, p, 0
    if st.pushed >= KEEP:
        raise No
    return st.pushed | (KEEP if st.pushed else 0), 0, 0


def step(at, b, k, st, nargs, size):
    """One instruction at k: (ops, [(next k, state)], its length, an
    exit's ('pop', bytes) or None)."""
    o = b[k]
    m = b[k + 1]
    ops = []

    def need(r):
        if r not in st.known:
            raise No

    def wrote(r):
        st.known = st.known | {r}
        if r == 0:
            st.known = st.known - {9}
        st.written = st.written | {r}

    def low(r):
        """AL..BL written alone (the rest kept): EAX not known (the
        cookie's `xor eax, esp` in it) known after, its upper bits not the
        original's (9: not compared when returned)."""
        if r == 0 and 0 not in st.known:
            st.known = st.known | {0, 9}
        else:
            need(r)

    def constant(r, v, ln):
        """r given the constant v (no bound being kept): ('imm', r, v,
        end), a switch's index (`xor eax, eax; jmp switch`) or a cmp's
        bound (`mov edx, 7; cmp ecx, edx`)."""
        if v < 0x400 and not (st.lim and st.lim[3] == k):
            st.lim = ('imm', r, v, k + ln)

    def go(ln, flags='keep'):
        if flags != 'keep':
            st.flags = flags
        elif st.lim and st.lim[3] == k and ((ops and all(o[0] in STORES or o[0] in X87_QUIET or (o[0] in LOADS + ('SetLow', 'SetHigh', 'Scaled', 'RestoreReg') and o[1] != st.lim[1]) for o in ops)) or (not ops and 0x50 <= b[k] <= 0x57)):
            # A store, a load of another register (a byte's too, a scaled
            # `lea`'s), a kept register's pop or an x87 op between the
            # bound and its use (`cmp eax, n; mov esi, ecx; mov cl, -1;
            # fild [m]; pop edi; ja`), or a kept register's push: the
            # bound's register and the flags not changed.
            st.lim = st.lim[:3] + (k + ln,)
        return ops, [(k + ln, st)], ln, None

    def method(op, ln):
        """A method's call: all the pushes (or an `add esp` after)."""
        if at + k in METHOD_POPS:
            # Its callee's pops known (the original's run): taken as a
            # direct call's (stdcall the last pushed, the rest left for a
            # later call; cdecl an `add esp` after, or all left).
            d0 = st.depth
            n, pop, l2 = take(at, st, METHOD_POPS[at + k], b, k + ln)
            ops.append(('Esp', 4 * (d0 - (n & ~KEEP))))
            ops.append(op + (n, pop))
            wrote(0)
            wrote(1)
            wrote(2)
            return go(ln + l2, None)
        if ASSIGN is not None and st.pushed < KEEP:
            if st.pushed and at + k not in ASSIGN:
                raise Choice(at + k, st.pushed)
            d0 = st.depth
            under(st, None)
            n, pop, l2 = take(at, st, ASSIGN.get(at + k, 0), b, k + ln)
            ops.append(('Esp', 4 * (d0 - (n & ~KEEP))))
            ops.append(op + (n, pop))
            wrote(0)
            wrote(1)
            wrote(2)
            return go(ln + l2, None)
        under(st, None)
        n = st.pushed
        pop = 4 * n
        key = method_key(at + k) if op[0] in ('CallReg', 'CallMem') else None
        if key is not None:
            calls = FEWEST.setdefault((at,) + key, {})
            calls[at + k] = min(n, calls.get(at + k, n))
        f = fewest((at,) + key, at + k) if key is not None else None
        if n and n < KEEP and at + k in LEAVE and b[k + ln:k + ln + 2] != b'\x83\xC4':
            # Its words left, a later call's (known by its pops, `Leave`).
            ops.append(('Esp', 4 * (st.depth - n)))
            ops.append(op + (n | KEEP, 0))
            wrote(0)
            wrote(1)
            wrote(2)
            return go(ln, None)
        if USE_FEWEST and f is not None and f < n and b[k + ln:k + ln + 2] != b'\x83\xC4':
            # The same virtual call given fewer words elsewhere in the
            # function (`call [vt+o]` with none, then `push a; call
            # [vt+o]; push b; call g`): those taken, the rest left for a
            # later call.
            ops.append(('Esp', 4 * (st.depth - f)))
            ops.append(op + (f, 4 * f))
            st.depth -= f
            st.pushed -= f
            wrote(0)
            wrote(1)
            wrote(2)
            return go(ln, None)
        if n and b[k + ln:k + ln + 2] == b'\x83\xC4' and at + k + ln in JUMPED and b[k + ln + 2] == 4 * n:
            # An `add esp` another way comes to as well: decoded on its own.
            ops.append(('Esp', 4 * (st.depth - n)))
            ops.append(op + (n | KEEP, 0))
            wrote(0)
            wrote(1)
            wrote(2)
            return go(ln, None)
        if b[k + ln:k + ln + 2] == b'\x83\xC4':
            v = b[k + ln + 2]
            if v == 4 * n:
                ln += 3
                pop = 0
            elif not (n and v == st.frame and not st.saved and not st.cookie and not st.fp):
                raise No
            # (Else the method pops its words, the locals gone after it.)
        elif n and n < KEEP and 0 < later_part(at, b, k + ln, n) < n:
            # A direct call a few loads and pushes later pops more than
            # pushed since: those of the n are its, the method the rest.
            f = n - later_part(at, b, k + ln, n)
            ops.append(('Esp', 4 * (st.depth - f)))
            ops.append(op + (f, 4 * f))
            st.depth -= f
            st.pushed -= f
            wrote(0)
            wrote(1)
            wrote(2)
            return go(ln, None)
        elif n and n < KEEP and (REG_KEEP or later_takes(at, b, k + ln, n) or later_part(at, b, k + ln, n) == n):
            # A method given the words pushed and leaving them (it reads
            # none, or as cdecl): a later call pops them (`push p; call
            # [vt+o]; mov ecx, eax; call f`), or later ones all of them
            # (`later_part`).
            ops.append(('Esp', 4 * (st.depth - n)))
            ops.append(op + (n | KEEP, 0))
            wrote(0)
            wrote(1)
            wrote(2)
            return go(ln, None)
        ops.append(('Esp', 4 * (st.depth - n)))
        ops.append(op + (n, pop))
        st.depth -= n
        st.took = (at + k, n) if n and pop else None
        if key is not None and n and pop:
            calls = TOOK.setdefault((at,) + key, {})
            calls[at + k] = max(n, calls.get(at + k, 0))
        st.pushed = 0
        wrote(0)
        wrote(1)
        wrote(2)
        return go(ln, None)

    def esp_at(j):
        """[esp+d] at ModRM b[j]: ((4 local / 5 argument, y), its length
        with SIB and displacement); None if not [esp+d]."""
        mm = b[j]
        if mm & 7 != 4 or mm >> 6 == 3 or b[j + 1] != 0x24:
            return None
        if mm >> 6 == 0:
            dd, ln = 0, 2
        elif mm >> 6 == 1:
            dd, ln = s8(b, j + 2), 3
        else:
            dd, ln = s32(b, j + 2), 6
        rel = dd - 4 * st.depth
        if rel >= 4 and rel % 4 == 0 and (rel - 4) // 4 < nargs and not st.fp:
            return (5, (rel - 4) // 4), ln
        # A local: any byte of them (a word's within them: at most -4;
        # a byte's or a word's up to -1: what's read past it the original
        # reads too).
        if -st.frame <= rel <= -1:
            return (4, rel + st.frame), ln
        # A word pushed (a call's argument not yet passed, its address
        # taken): where the original's is, below the locals (the offset
        # from the locals' start below 0).
        if st.pushed < KEEP and 0 <= dd < 4 * st.pushed:
            return (4, rel + st.frame), ln
        # The return address's word and the arguments' at any byte (a
        # bool argument's byte, `lea` of the return address's place, an
        # argument past `nargs`): the place itself, as a local past the
        # locals (they're where the original's are: the locals' start +
        # its offset is ESP + d). Its words: the checks' inputs.
        if 0 <= rel < 4 * ARG_REACH and not st.fp:
            REACH[at] = max(REACH.get(at, 0), (rel + 3) // 4)
            return (4, rel + st.frame), ln
        raise No

    def mem_at(j):
        """The memory at ModRM b[j]: ((kind, x, y), its length); kinds 2
        ([r+d]), 4/5 ([esp+d]), 6 ([g]). A scaled index: its address's
        register part into register 4 first (Scaled), then [4+d]."""
        mm = b[j]
        md, rm = mm >> 6, mm & 7
        if md == 3:
            raise No
        if rm == 4:
            e = esp_at(j)
            if e is not None:
                (kind, y), ln = e
                return (kind, 0, y), ln
            sib = b[j + 1]
            sc, ix, bs = sib >> 6, (sib >> 3) & 7, sib & 7
            if bs == 4:
                # [esp + r*s + d]: a local array (or the arguments')
                # indexed: its start's address into register 4, then r*s.
                if ix in (4,) or ix not in REGS:
                    raise No('[esp+r*s]')
                need(ix)
                dd, ln = {0: (0, 2), 1: (s8(b, j + 2), 3), 2: (s32(b, j + 2), 6)}[md]
                rel = dd - 4 * st.depth
                if -st.frame <= rel < 0:
                    ops.append(('Local', 4, rel + st.frame))
                elif rel >= 4 and rel % 4 == 0 and (rel - 4) // 4 < nargs:
                    ops.append(('ArgAddr', 4, (rel - 4) // 4))
                elif -st.frame - (0x40 if LATER_ALL else 0x20) <= rel < -st.frame and st.frame and not st.pushed:
                    # An index from 1 up (`[esp+eax-1]`, a string's last
                    # byte): the place from the locals' start all the same.
                    ops.append(('Local', 4, rel + st.frame))
                else:
                    raise No('[esp+r*s]')
                ops.append(('Scaled', 4, 4, ix, sc))
                return (2, 4, 0), ln
            if md == 0 and bs == 5:
                bs, dd, ln = 8, u32(b, j + 2), 6
            elif md == 0:
                dd, ln = 0, 2
            elif md == 1:
                dd, ln = s8(b, j + 2) & 0xFFFFFFFF, 3
            else:
                dd, ln = u32(b, j + 2), 6
            if ix == 4:
                ix = 8
            for x in (bs, ix):
                if x != 8:
                    if x not in REGS:
                        raise No
                    need(x)
            ops.append(('Scaled', 4, bs, ix, sc))
            return (2, 4, dd), ln
        if rm == 5 and md in (1, 2) and st.fp > 0 and 5 not in st.written:
            # [ebp+8+4i]: argument i (EBP the frame's).
            dd, ln = (s8(b, j + 1), 2) if md == 1 else (s32(b, j + 1), 5)
            if dd >= 8 and dd % 4 == 0 and (dd - 8) // 4 < nargs:
                return (5, 0, (dd - 8) // 4), ln
            # [ebp-d] of EBP's frame (not aligned): a local, the locals'
            # top right under EBP's word.
            if st.fp == 4 and -st.frame <= dd < 0:
                return (4, 0, st.frame + dd), ln
            if LATER_ALL and dd >= 8 and (dd - 8) // 4 < nargs:
                # An argument's byte: its place in register 4.
                ops.append(('ArgAddr', 4, (dd - 8) // 4))
                return (2, 4, (dd - 8) % 4), ln
            raise No('[ebp+d]')
        if md == 0 and rm == 5:
            g = u32(b, j + 1)
            # A global in a section of the image (`mov edx, [0x10]` once:
            # code never run, the check's saving it read the host's 0x10).
            if LATER_ALL and g < 0x10000:
                # (There, a pointer's as any other: a fault on both sides.)
                ops.append(('Imm', 4, g))
                return (2, 4, 0), 5
            in_image(g)
            return (6, g, 0), 5
        if rm not in REGS:
            raise No
        need(rm)
        if md == 0:
            return (2, rm, 0), 1
        if md == 1:
            return (2, rm, s8(b, j + 1) & 0xFFFFFFFF), 2
        return (2, rm, u32(b, j + 1)), 5

    def operand(j, byte=False):
        """ModRM's r/m as an operand: (operand, its length)."""
        mm = b[j]
        if mm >> 6 == 3:
            if mm & 7 not in REGS or byte:
                raise No
            need(mm & 7)
            return (0, mm & 7, 0), 1
        (kind, x, y), ln = mem_at(j)
        if byte:
            if kind in (4, 5, 6):
                # A byte of a local, an argument or a global, read: its
                # address in register 4.
                ops.append(('Local', 4, y) if kind == 4 else ('ArgAddr', 4, y) if kind == 5 else ('Imm', 4, x))
                kind, x, y = 2, 4, 0
            if kind != 2:
                raise No
            kind = 3
        return (kind, x, y), ln

    def place(j):
        """The memory at ModRM b[j] as (register, offset, its length): a
        local's, an argument's or a global's address in register 4."""
        (kind, x, y), ln = mem_at(j)
        if kind != 2:
            ops.append(('Local', 4, y) if kind == 4 else ('ArgAddr', 4, y) if kind == 5 else ('Imm', 4, x))
            x, y = 4, 0
        return x, y, ln

    def low16(r):
        """r's low word written alone: EAX as in `low`; a kept register its
        push has just freed, its upper half the caller's, as the original
        has it."""
        if r == 0:
            low(0)
        elif r in st.saved and (r not in st.written or LATER_ALL):
            wrote(r)
        else:
            need(r)

    # Padding (before a loop's head): nop; lea r, [r] (r ESP too: no
    # index, no displacement but zeros).
    if o == 0x90:
        return go(1)
    if o == 0x8D and m >> 6 != 3:
        md, rm, rg = m >> 6, m & 7, (m >> 3) & 7
        j = k + 2
        if rm == 4:
            sb = b[k + 2]
            base, ix = sb & 7, (sb >> 3) & 7
            j += 1
        else:
            base, ix = rm, 4
        dl = {0: 0, 1: 1, 2: 4}[md]
        if ix == 4 and base == rg and not (md == 0 and base == 5) and not any(b[j:j + dl]):
            if st.lim and st.lim[3] == k:
                st.lim = st.lim[:3] + (j + dl,)
            return go(j + dl - k)
    # An aligned frame: push ebp; mov ebp, esp; and esp, -A; sub esp, N.
    # Without the `and`: EBP's frame, A 4 (the locals right under EBP's
    # word, [ebp-d] theirs).
    if k == 0 and b[0:3] == b'\x55\x8B\xEC':
        if b[3:5] == b'\x83\xE4' and b[5] in (0xF8, 0xF0, 0xE0, 0xC0):
            a, j = 256 - b[5], 6
        else:
            a, j = 4, 3
        # The SEH record after it (push -1; push handler; mov eax, fs:[0];
        # push eax): 12 bytes of the locals, as one first is.
        seh = 0
        if b[j:j + 2] == b'\x6A\xFF' and b[j + 2] == 0x68 and b[j + 7:j + 13] == b'\x64\xA1\x00\x00\x00\x00' and b[j + 13] == 0x50:
            seh, j = 12, j + 14
            st.known = st.known - {0, 8}
        if b[j:j + 2] == b'\x83\xEC':
            v, ln = b[j + 2], j + 3
        elif b[j:j + 2] == b'\x81\xEC':
            v, ln = u32(b, j + 2), j + 6
        else:
            v, ln = 0, j
        if v % 4 or not 0 <= v < 0x1000:
            raise No
        v += seh
        st.fp = a
        st.frame = v
        st.depth = v // 4
        ops.append(('AlignFrame', a, v))
        return go(ln, None)
    # Its end: mov esp, ebp (the kept registers popped), then pop ebp; or
    # leave.
    if st.fp > 0 and 5 not in st.written and not st.pushed and not st.saved and not st.cookie and (b[k:k + 2] in (b'\x8B\xE5', b'\x89\xEC') or o == 0xC9):
        st.frame = 0
        if o == 0xC9:
            st.fp = 0
            st.depth = 0
            ops.append(('RestoreReg', 5))
            return go(1)
        st.fp = -1
        st.depth = 1
        return go(2)
    if st.fp == -1 and o == 0x5D:
        st.fp = 0
        st.depth = 0
        ops.append(('RestoreReg', 5))
        return go(1)
    # SEH prologue: push -1; push handler; mov eax, fs:[0]; push eax.
    if k == 0 and b[0:2] == b'\x6A\xFF' and b[2] == 0x68 and b[7:13] == b'\x64\xA1\x00\x00\x00\x00' and b[13] == 0x50:
        st.frame, st.depth = 12, 3
        st.known = st.known - {0, 8}
        ops.append(('Frame', 12))
        return go(14, None)
    # sub esp, n: the locals (first, or after the SEH record); under a
    # page (more is `__alloca_probe`'s; the check's stack is 0x10000).
    if o in (0x81, 0x83) and m == 0xEC and (k == 0 or (k == 14 and st.frame == 12 and st.depth == 3) or (st.frame == 0 and st.depth == 0 and not st.saved and not st.cookie and not ARGS_ROOM)):
        v, ln = (b[k + 2], 3) if o == 0x83 else (u32(b, k + 2), 6)
        if v % 4 or not 0 < v < 0x1000:
            raise No
        st.frame += v
        st.depth += v // 4
        ops.append(('Frame', st.frame))
        return go(ln, None)
    # push eax/ecx/edx first (or after the SEH record): the locals' one
    # word (the compiler's `sub esp, 4`), r its first value. Once: a
    # second's would move the first's offset.
    if PUSH_LOCAL and 0x50 <= o <= 0x52 and st.frame in (0, 12) and st.frame == 4 * st.depth and not st.saved and not st.cookie and (k == 0 or (k == 14 and st.frame == 12)):
        need(o - 0x50)
        st.frame += 4
        st.depth += 1
        ops.append(('Frame', st.frame))
        ops.append(('StoreLocal', 0, o - 0x50))
        return go(1)
    # push ebx/ebp/esi/edi not yet written: kept (or, FLIP, the other way).
    if o in (0x53, 0x55, 0x56, 0x57) and (o - 0x50) not in st.written and not st.pushed and not st.cookie:
        kept = not (BODY_ARGS and st.body)
        if at + k not in CHOICES:
            CHOICES.append(at + k)
        if at + k in FLIP:
            kept = not kept
        if kept:
            st.saved = st.saved + (o - 0x50,)
            st.depth += 1
            return go(1)
    # The cookie: xor r, esp (its value not ours), then pushed or kept.
    if o == 0x33 and m in (0xC4, 0xCC, 0xD4) and not st.cookie:
        r = (m >> 3) & 7
        if exact(at):
            # Left in the register to the end on some way: what its callers
            # get, ESP ours too.
            ops.append(('Local', r, st.frame - 4 * st.depth))
            ops.append(('Global', 4, COOKIE))
            ops.append(('Alu', 6, r, 0, 4, 0))
            wrote(r)
            st.cookie = 1
            return go(2, None)
        st.known = st.known - ({r, 8} if r == 0 else {r})
        st.written = st.written | {r}
        st.cookie = 1
        return go(2, None)
    # The same with EBP, the frame's (`xor eax, ebp; mov [ebp-4], eax`).
    if o == 0x33 and m in (0xC5, 0xCD, 0xD5) and st.fp > 0 and 5 not in st.written and not st.cookie:
        r = (m >> 3) & 7
        st.known = st.known - ({r, 8} if r == 0 else {r})
        st.written = st.written | {r}
        st.cookie = 1
        return go(2, None)
    if st.cookie == 1 and o == 0x89 and st.fp == 4 and m & 0xC7 == 0x45 and -st.frame <= s8(b, k + 2) < 0:
        st.cookie = 0
        return go(3)
    if st.cookie == 1 and 0x50 <= o <= 0x57 and not st.pushed:
        st.cookie = 2
        st.depth += 1
        return go(1)
    if st.cookie == 1 and o == 0x89 and esp_at(k + 1) and esp_at(k + 1)[0][0] == 4:
        st.cookie = 0
        return go(1 + esp_at(k + 1)[1])
    # mov fs:[0], r / mov r, fs:[0]: the SEH record linked, unlinked.
    if o == 0x64 and m == 0xA3 and u32(b, k + 2) == 0:
        return go(6)
    if o == 0x64 and m == 0x89 and b[k + 2] in (0x0D, 0x15, 0x05) and u32(b, k + 3) == 0:
        return go(7)
    if o == 0x64 and m == 0xA1 and u32(b, k + 2) == 0:
        st.known = st.known - {0, 8}
        return go(6)
    # call __security_check_cookie (after `xor ecx, esp`): nothing.
    if o == 0xE8 and COOKIE_CHECK and (at + k + 5 + s32(b, k + 1)) & 0xFFFFFFFF == COOKIE_CHECK:
        if st.cookie != 1:
            raise No
        st.cookie = 0
        if exact(at):
            # Checked, ECX is the cookie itself (the stored word xor'd back,
            # the check leaves it): its callers get it so.
            ops.append(('Global', 1, COOKIE))
            wrote(1)
        return go(5, None)
    # mov r, r/m
    if o == 0x8B and (m >> 3) & 7 in REGS:
        r = (m >> 3) & 7
        if m == 0xC4 | r << 3 and st.pushed and st.pushed < KEEP:
            # mov r, esp over words pushed (`sub esp, 16; mov eax, esp`: a
            # vector passed by value): their address, the original's.
            ops.append(('Local', r, st.frame - 4 * st.depth))
            wrote(r)
            return go(2)
        if m >> 6 == 3:
            if m & 7 not in REGS:
                raise No
            if r != m & 7:
                need(m & 7)
            ops.append(('Move', r, m & 7))
            if r != m & 7:
                wrote(r)
            # (`mov edi, edi`, a loop's padding, writes nothing.)
            return go(2)
        (kind, x, y), ln = mem_at(k + 1)
        ops.append({5: ('Arg', r, y), 4: ('LoadLocal', r, y), 6: ('Global', r, x), 2: ('Field', r, x, y)}[kind])
        wrote(r)
        if st.lim and st.lim[0] == 'n' and st.lim[3] == k and st.lim[1] == (kind, y):
            st.lim = ('n', r, st.lim[2], k + 1 + ln)
            return go(1 + ln)
        return go(1 + ln)
    if o == 0xA1:
        ops.append(('Global', 0, in_image(u32(b, k + 1))))
        wrote(0)
        return go(5)
    if o == 0xA3:
        need(0)
        ops.append(('StoreGlobal', in_image(u32(b, k + 1)), 0))
        return go(5)
    # mov [g], al
    if o == 0xA2:
        need(0)
        ops.append(('Imm', 4, in_image(u32(b, k + 1))))
        ops.append(('StoreByte', 4, 0, 0))
        return go(5)
    # mov al, [g]: the low byte only (its address in register 4)
    if o == 0xA0:
        need(0)
        ops.append(('Imm', 4, in_image(u32(b, k + 1))))
        ops.append(('SetLow', 0, 3, 4, 0))
        return go(5)
    # movzx r, byte/word [s+o]; movsx r, word [s+o]: the word, then its sign
    if o == 0x0F and m in (0xB6, 0xB7, 0xBF) and (b[k + 2] >> 3) & 7 in REGS and b[k + 2] >> 6 != 3:
        r = (b[k + 2] >> 3) & 7
        (kind, x, y), ln = mem_at(k + 2)
        if kind in (4, 5, 6):
            ops.append(('Local', 4, y) if kind == 4 else ('ArgAddr', 4, y) if kind == 5 else ('Imm', 4, x))
            kind, x, y = 2, 4, 0
        if kind != 2:
            raise No
        ops.append(('FieldB' if m == 0xB6 else 'FieldW', r, x, y))
        if m == 0xBF:
            ops.append(('Movzx', r, r, 16 | 1 << 16))
        wrote(r)
        lim = st.lim
        st.lim = None
        if m == 0xB6 and lim and lim[0] == 'n' and lim[3] == k and kind == 2 and x == lim[1] and code(y, lim[2]) and len(code(y, lim[2])) == lim[2]:
            # A switch's byte table: r below its greatest and one.
            st.lim = ('n', r, max(code(y, lim[2])) + 1, k + 2 + ln)
        return go(2 + ln)
    # lea r, [..]
    if o == 0x8D and (m >> 3) & 7 in REGS and m >> 6 != 3:
        r = (m >> 3) & 7
        (kind, x, y), ln = mem_at(k + 1)
        if kind == 4:
            ops.append(('Local', r, y))
        elif kind == 2:
            ops.append(('Lea', r, x, y))
        elif kind == 5:
            ops.append(('ArgAddr', r, y))
        else:
            ops.append(('Imm', r, x))
        wrote(r)
        return go(1 + ln)
    # mov r/m, r
    if o == 0x89 and m >> 6 == 3 and (m >> 3) & 7 == 4 and m & 7 in REGS and st.pushed and st.pushed < KEEP:
        # mov r, esp (the other encoding)
        ops.append(('Local', m & 7, st.frame - 4 * st.depth))
        wrote(m & 7)
        return go(2)
    # mov [esp+k], esp: a local gets the pushed words' address (an
    # argument object built in its pushed place, `push ecx; mov [esp+k],
    # esp; mov ecx, esp`: kept for its destructor if the call throws)
    if o == 0x89 and m >> 6 != 3 and (m >> 3) & 7 == 4 and st.pushed and st.pushed < KEEP:
        n0 = len(ops)
        (kind, x, y), ln = mem_at(k + 1)
        if kind not in (4, 5) or len(ops) != n0:
            raise No
        ops.append(('Local', 4, st.frame - 4 * st.depth))
        # (Or an argument's slot, the caller's word no longer wanted.)
        ops.append(('StoreLocal' if kind == 4 else 'StoreArg', y, 4))
        return go(1 + ln)
    # mov [m], ah..bh
    if o == 0x88 and m >> 6 != 3 and (m >> 3) & 7 >= 4:
        r = (m >> 3) & 3
        need(r)
        x, y, ln = place(k + 1)
        ops.append(('StoreByteHigh', x, y, r))
        return go(1 + ln)
    if o in (0x89, 0x88) and (m >> 3) & 7 in REGS:
        r = (m >> 3) & 7
        need(r)
        if m >> 6 == 3:
            if o == 0x88 or m & 7 not in REGS:
                raise No
            ops.append(('Move', m & 7, r))
            if r != m & 7:
                wrote(m & 7)
            return go(2)
        (kind, x, y), ln = mem_at(k + 1)
        if o == 0x88 and kind == 6:
            # A global's byte: its address in register 4 (its page made the
            # check's own once it's written, `make_at`).
            ops.append(('Imm', 4, x))
            kind, x, y = 2, 4, 0
        if o == 0x88 and kind in (4, 5):
            # A byte of a local or an argument: its address in register 4
            # (a global's not: the check finds the globals written by
            # their ops).
            ops.append(('Local', 4, y) if kind == 4 else ('ArgAddr', 4, y))
            kind, x, y = 2, 4, 0
        if o == 0x88 and kind != 2:
            raise No
        if kind == 4:
            ops.append(('StoreLocal', y, r))
        elif kind == 5:
            ops.append(('StoreArg', y, r))
        elif kind == 6:
            ops.append(('StoreGlobal', x, r))
        else:
            ops.append(('StoreByte' if o == 0x88 else 'StoreField', x, y, r))
        return go(1 + ln)
    # 16 bits (the 66 prefix): mov, add/or/and/sub/xor, cmp, test of a
    # register's low word and a register, a constant or memory (its
    # address in a register: kind 2; a local's or an argument's in
    # register 4; a global's, read only, too).
    if o == 0x66:
        o2, m2 = b[k + 1], b[k + 2]
        ALU16 = {0x03: 0, 0x0B: 1, 0x23: 4, 0x2B: 5, 0x33: 6}

        def w16(j, write):
            if b[j] >> 6 == 3:
                rr = b[j] & 7
                if rr not in REGS:
                    raise No
                need(rr)
                return (0, rr, 0), 1
            (kind, x, y), ln = mem_at(j)
            if kind == 4:
                ops.append(('Local', 4, y))
            elif kind == 5:
                ops.append(('ArgAddr', 4, y))
            elif kind == 6:
                ops.append(('Imm', 4, x))
            elif kind != 2:
                raise No
            if kind != 2:
                x, y = 4, 0
            return (2, x, y), ln

        if o2 == 0x90:
            return go(2)  # xchg ax, ax: padding
        rg = (m2 >> 3) & 7
        # mov r16, imm16
        if 0xB8 <= o2 <= 0xBF and o2 - 0xB8 in REGS:
            low16(o2 - 0xB8)
            ops.append(('MovW', o2 - 0xB8, 1, struct.unpack_from('<H', b, k + 2)[0], 0))
            return go(4)
        # shl/shr r/m16, imm (C1) or 1 (D1)
        if o2 in (0xC1, 0xD1) and rg in (4, 5):
            (kk, x, y), ln = w16(k + 2, True)
            v, il = (b[k + 2 + ln] & 31, 1) if o2 == 0xC1 else (1, 0)
            if v == 0:
                raise No
            kind = 10 if rg == 4 else 11
            ops.append(('AluW', kind, x, 1, v, 0) if kk == 0 else ('AluMemW', kind, x, y, v))
            return go(2 + ln + il, 'zs')
        # mov r16, r/m16
        if o2 == 0x8B and rg in REGS:
            (kk, x, y), ln = w16(k + 2, False)
            low16(rg)
            ops.append(('MovW', rg, kk, x, y))
            return go(2 + ln)
        # mov r/m16, r16
        if o2 == 0x89 and rg in REGS:
            need(rg)
            if m2 >> 6 == 3:
                d = m2 & 7
                if d not in REGS:
                    raise No
                low16(d)
                ops.append(('MovW', d, 0, rg, 0))
                return go(2 + 1)
            (kk, x, y), ln = w16(k + 2, True)
            ops.append(('StoreW', x, y, rg))
            return go(2 + ln)
        # mov m16, imm16
        if o2 == 0xC7 and rg == 0 and m2 >> 6 != 3:
            (kk, x, y), ln = w16(k + 2, True)
            ops.append(('StoreWImm', x, y, struct.unpack_from('<H', b, k + 2 + ln)[0]))
            return go(2 + ln + 2)
        # op r16, r/m16
        if o2 in ALU16 and rg in REGS:
            need(rg)
            (kk, x, y), ln = w16(k + 2, False)
            ops.append(('AluW', ALU16[o2], rg, kk, x, y))
            wrote(rg)
            return go(2 + ln, 'logic' if ALU16[o2] in (1, 4, 6) else 'add' if ALU16[o2] == 0 else 'cmp')
        # cmp r16, r/m16 / r/m16, r16; test r/m16, r16
        if o2 in (0x3B, 0x39, 0x85) and rg in REGS:
            need(rg)
            (kk, x, y), ln = w16(k + 2, False)
            if o2 == 0x3B:
                ops.append(('CmpW', 0, rg, 0, kk, x, y))
            else:
                ops.append(('CmpW' if o2 == 0x39 else 'TestW', kk, x, y, 0, rg, 0))
            return go(2 + ln, 'cmp' if o2 != 0x85 else 'logic')
        # op r/m16, imm (81 /k imm16, 83 /k imm8): cmp of memory or a
        # register, the rest of a register
        if o2 in (0x81, 0x83) and rg in (0, 1, 4, 5, 6, 7):
            (kk, x, y), ln = w16(k + 2, rg != 7)
            il = 2 if o2 == 0x81 else 1
            v = (struct.unpack_from('<H', b, k + 2 + ln)[0] if o2 == 0x81 else s8(b, k + 2 + ln) & 0xFFFF)
            if rg == 7:
                ops.append(('CmpW', kk, x, y, 1, v, 0))
                return go(2 + ln + il, 'cmp')
            if kk != 0:
                # add/or/and/sub/xor word [m], c
                ops.append(('AluMemW', rg, x, y, v))
                return go(2 + ln + il, 'logic' if rg in (1, 4, 6) else 'add' if rg == 0 else 'cmp')
            ops.append(('AluW', rg, x, 1, v, 0))
            wrote(x)
            return go(2 + ln + il, 'logic' if rg in (1, 4, 6) else 'add' if rg == 0 else 'cmp')
        # test r/m16, imm16
        if o2 == 0xF7 and rg == 0:
            (kk, x, y), ln = w16(k + 2, False)
            ops.append(('TestW', kk, x, y, 1, struct.unpack_from('<H', b, k + 2 + ln)[0], 0))
            return go(2 + ln + 2, 'logic')
        # cmp ax, imm16
        if o2 == 0x3D:
            need(0)
            ops.append(('CmpW', 0, 0, 0, 1, struct.unpack_from('<H', b, k + 2)[0], 0))
            return go(4, 'cmp')
        # add/or/and/sub/xor r/m16, r16: a register's AluW, memory's
        # AluMemWR
        ALU16M = {0x01: 0, 0x09: 1, 0x21: 4, 0x29: 5, 0x31: 6}
        if o2 in ALU16M and rg in REGS:
            need(rg)
            if m2 >> 6 == 3:
                d = m2 & 7
                if d not in REGS:
                    raise No
                need(d)
                ops.append(('AluW', ALU16M[o2], d, 0, rg, 0))
                wrote(d)
                return go(3, alu_flags(ALU16M[o2]))
            (kk, x, y), ln = w16(k + 2, True)
            ops.append(('AluMemWR', ALU16M[o2], x, y, rg))
            return go(2 + ln, alu_flags(ALU16M[o2]))
        # add/or/and/sub/xor ax, imm16
        SHORT16 = {0x05: 0, 0x0D: 1, 0x25: 4, 0x2D: 5, 0x35: 6}
        if o2 in SHORT16:
            need(0)
            ops.append(('AluW', SHORT16[o2], 0, 1, struct.unpack_from('<H', b, k + 2)[0], 0))
            wrote(0)
            return go(4, alu_flags(SHORT16[o2]))
        # neg/not r16: flags not known after
        if o2 == 0xF7 and m2 >> 6 == 3 and rg in (2, 3) and m2 & 7 in REGS:
            need(m2 & 7)
            ops.append(('AluW', 15 if rg == 3 else 16, m2 & 7, 1, 0, 0))
            wrote(m2 & 7)
            # neg's: `cmp 0, r`'s.
            return go(3, 'cmp' if rg == 3 else None)
        # shl/shr r16, cl
        if o2 == 0xD3 and m2 >> 6 == 3 and rg in (4, 5) and m2 & 7 in REGS:
            need(m2 & 7)
            need(1)
            ops.append(('AluW', 10 if rg == 4 else 11, m2 & 7, 0, 1, 0))
            wrote(m2 & 7)
            return go(3, None)
        # movsw, stosw
        if o2 in (0xA5, 0xAB):
            for r in ((6,) if o2 == 0xA5 else (0,)) + (7,):
                need(r)
            ops.append(('Movs' if o2 == 0xA5 else 'Stos', 2, 0))
            for r in ((6,) if o2 == 0xA5 else ()) + (7,):
                wrote(r)
            return go(2)
        # mov word [g], ax
        if o2 == 0xA3:
            need(0)
            ops.append(('Imm', 4, in_image(u32(b, k + 2))))
            ops.append(('StoreW', 4, 0, 0))
            return go(6)
        # imul r16, r16 / imul r16, r16, imm (its flags not known)
        if (o2 == 0x0F and m2 == 0xAF and b[k + 3] >> 6 == 3 or o2 in (0x69, 0x6B) and m2 >> 6 == 3):
            m3 = b[k + 3] if o2 == 0x0F else m2
            d, r = (m3 >> 3) & 7, m3 & 7
            if d not in REGS or r not in REGS:
                raise No
            need(d)
            need(r)
            if o2 == 0x0F:
                ops.append(('AluW', 17, d, 0, r, 0))
                ln = 4
            else:
                if d != r:
                    ops.append(('MovW', d, 0, r, 0))
                v = struct.unpack_from('<H', b, k + 3)[0] if o2 == 0x69 else s8(b, k + 3) & 0xFFFF
                ops.append(('AluW', 17, d, 1, v, 0))
                ln = 5 if o2 == 0x69 else 4
            wrote(d)
            return go(ln, None)
        # movzx r16, r8 / m8: the byte into register 4, then the word
        if o2 == 0x0F and m2 == 0xB6 and (b[k + 3] >> 3) & 7 in REGS:
            m3 = b[k + 3]
            d = (m3 >> 3) & 7
            if m3 >> 6 == 3:
                s = m3 & 7
                need(s & 3)
                ops.append(('Movzx', 4, s & 3, 8 if s < 4 else 8 | 8 << 8))
                ln = 1
            else:
                src, ln = operand(k + 3, True)
                ops.append(('FieldB', 4, src[1], src[2]))
            low16(d)
            ops.append(('MovW', d, 0, 4, 0))
            return go(3 + ln)
        # mov ax, word [g]
        if o2 == 0xA1:
            need(0)
            ops.append(('Imm', 4, in_image(u32(b, k + 2))))
            ops.append(('MovW', 0, 2, 4, 0))
            return go(6)
        raise No
    # mov r/m, imm
    if o in (0xC7, 0xC6) and (m >> 3) & 7 == 0 and m >> 6 != 3:
        (kind, x, y), ln = mem_at(k + 1)
        if o == 0xC6:
            if kind in (4, 5):
                ops.append(('Local', 4, y) if kind == 4 else ('ArgAddr', 4, y))
                kind, x, y = 2, 4, 0
            if kind == 6:
                ops.append(('Imm', 4, x))
                kind, x, y = 2, 4, 0
            if kind != 2:
                raise No
            ops.append(('StoreByteImm', x, y, b[k + 1 + ln]))
            return go(2 + ln)
        v = u32(b, k + 1 + ln)
        if kind == 4:
            ops.append(('StoreLocalImm', y, v))
        elif kind == 5:
            ops.append(('StoreArgImm', y, v))
        elif kind == 2:
            ops.append(('StoreFieldImm', x, y, v))
        elif kind == 6:
            ops.append(('StoreGlobalImm', x, v))
        else:
            raise No
        return go(5 + ln)
    # mov r, imm
    if 0xB8 <= o <= 0xBF and o - 0xB8 in REGS:
        ops.append(('Imm', o - 0xB8, u32(b, k + 1)))
        wrote(o - 0xB8)
        constant(o - 0xB8, u32(b, k + 1), 5)
        return go(5)
    # xor r, r: 0 (flags: zero)
    if o in (0x33, 0x31) and m >> 6 == 3 and m & 7 == (m >> 3) & 7 and m & 7 in REGS:
        ops.append(('Imm', m & 7, 0))
        ops.append(('Test', 0, m & 7, 0, 0, m & 7, 0))
        wrote(m & 7)
        constant(m & 7, 0, 2)
        return go(2, 'logic')
    # or r, -1 / and r, 0: -1 / 0 whatever r held (flags: logic's)
    if o == 0x83 and m >> 6 == 3 and m & 7 in REGS and (((m >> 3) & 7, b[k + 2]) in ((1, 0xFF), (4, 0))):
        ops.append(('Imm', m & 7, 0xFFFFFFFF if b[k + 2] else 0))
        ops.append(('Test', 0, m & 7, 0, 0, m & 7, 0))
        wrote(m & 7)
        return go(3, 'logic')
    # ALU r, r/m (03 add, 0B or, 23 and, 2B sub, 33 xor) and r/m, r (01, 09, 21, 29, 31)
    alu = {0x01: 0, 0x03: 0, 0x09: 1, 0x0B: 1, 0x21: 4, 0x23: 4, 0x29: 5, 0x2B: 5, 0x31: 6, 0x33: 6}
    if o in alu and (m >> 3) & 7 in REGS:
        kind = alu[o]
        r = (m >> 3) & 7
        need(r)
        if o & 2:
            src, ln = operand(k + 1)
            ops.append(('Alu', kind, r) + src)
            wrote(r)
        elif m >> 6 != 3:
            dst, ln = mem_at(k + 1)
            if dst[0] in (4, 5):
                # A local's or an argument's word: its address in register 4.
                ops.append(('Local', 4, dst[2]) if dst[0] == 4 else ('ArgAddr', 4, dst[2]))
                dst = (2, 4, 0)
            if dst[0] == 6:
                # A global's word (the check's object there).
                ops.append(('AluGlobalReg', kind, dst[1], r))
                return go(1 + ln, alu_flags(kind))
            if dst[0] != 2:
                raise No('alu [g], r')
            ops.append(('AluMemReg', kind, dst[1], dst[2], r))
        else:
            if m & 7 not in REGS:
                raise No
            need(m & 7)
            ops.append(('Alu', kind, m & 7, 0, r, 0))
            wrote(m & 7)
            ln = 1
        return go(1 + ln, alu_flags(kind))
    # cmp r8, imm (al..bl)
    # op r8, c (80 /n) of AL, CL, DL, BL
    if o == 0x80 and m >> 6 == 3 and (m >> 3) & 7 in (0, 1, 4, 5, 6) and m & 7 in (0, 1, 2, 3):
        need(m & 7)
        sub = (m >> 3) & 7
        ops.append(('AluB', sub, m & 7, 1, b[k + 2], 0))
        return go(3, alu_flags(sub))
    if o == 0x80 and m >> 6 == 3 and (m >> 3) & 7 == 7 and m & 7 in (0, 1, 2, 3):
        need(m & 7)
        ops.append(('CmpB', 0, m & 7, 0, 1, b[k + 2], 0))
        return go(3, 'cmp')
    # cmp ah..bh, imm
    if o == 0x80 and m >= 0xFC:
        need(m & 3)
        ops.append(('CmpB', 9, m & 3, 0, 1, b[k + 2], 0))
        return go(3, 'cmp')
    # ALU/cmp r/m, imm (81 imm32, 83 imm8, 80 byte: cmp only)
    if o in (0x81, 0x83, 0x80) and (m >> 3) & 7 in (0, 1, 4, 5, 6, 7):
        sub = (m >> 3) & 7
        if o == 0x80 and m >> 6 != 3 and sub != 7:
            # add/or/and/sub/xor byte [m], c (flags: the byte's)
            dst, ln = mem_at(k + 1)
            if dst[0] != 2:
                ops.append(('Local', 4, dst[2]) if dst[0] == 4 else ('ArgAddr', 4, dst[2]) if dst[0] == 5 else ('Imm', 4, dst[1]))
                dst = (2, 4, 0)
            ops.append(('AluMemB', sub, dst[1], dst[2], b[k + 1 + ln]))
            return go(2 + ln, alu_flags(sub))
        if o == 0x80 and (m >> 6 == 3 or sub != 7):
            raise No
        if m >> 6 == 3:
            r = m & 7
            if r == 4 and sub == 5 and k != 0 and st.pushed < KEEP:
                # sub esp, n mid-way: room for a call's arguments (a
                # double's, a float's: `fstp [esp]` after; an object its
                # constructor builds there), n/4 words: Room (0 written; to
                # the check, words not compared until the ops store them).
                v = b[k + 2] if o == 0x83 else u32(b, k + 2)
                if v % 4 or not 0 < v <= 0x40:
                    raise No
                for i in range(v // 4):
                    ops.append(('Room', 4 * (st.depth + i + 1)))
                st.depth += v // 4
                st.pushed += v // 4
                return go(3 if o == 0x83 else 6, None)
            if r == 4 and sub == 0 and st.pushed:
                # add esp, n of words pushed (calls' that left them: cdecl,
                # popped later together).
                v = b[k + 2] if o == 0x83 else u32(b, k + 2)
                if v % 4 == 0 and 0 < v // 4 <= st.pushed:
                    ops.append(('Drop', v // 4))
                    st.depth -= v // 4
                    st.pushed -= v // 4
                    return go(3 if o == 0x83 else 6, None)
                if gone_with(st, v):
                    ops.append(('Drop', st.pushed))
                    st.depth -= v // 4
                    st.pushed = st.frame = 0
                    return go(3 if o == 0x83 else 6, None)
                if st.took and v % 4 == 0 and st.took[1] == v // 4 - st.pushed:
                    raise Leave(st.took[0])
            if r == 4:
                # add esp, n: the locals gone (all else popped).
                if sub == 0 and st.frame and not st.pushed and not st.saved and not st.cookie:
                    v = b[k + 2] if o == 0x83 else u32(b, k + 2)
                    if v != st.frame:
                        raise No
                    st.depth -= st.frame // 4
                    st.frame = 0
                    return go(3 if o == 0x83 else 6, None)
                raise No
            if r not in REGS:
                raise No
            need(r)
            v, ln = (s8(b, k + 2) & 0xFFFFFFFF, 3) if o == 0x83 else (u32(b, k + 2), 6)
            if sub == 7:
                ops.append(('Cmp', 0, r, 0, 1, v, 0))
                st.lim = ('cmp', r, v, k + ln)
                return go(ln, 'cmp')
            ops.append(('Alu', sub, r, 1, v, 0))
            wrote(r)
            return go(ln, alu_flags(sub))
        dst, ln = mem_at(k + 1)
        if o == 0x80 and sub == 7 and dst[0] in (4, 5, 6):
            # cmp of a local's, an argument's or a global's byte: its
            # address in register 4.
            ops.append(('Local', 4, dst[2]) if dst[0] == 4 else ('ArgAddr', 4, dst[2]) if dst[0] == 5 else ('Imm', 4, dst[1]))
            dst = (2, 4, 0)
        if o == 0x80:
            if dst[0] != 2:
                raise No
            dst = (3,) + dst[1:]
            v, il = b[k + 1 + ln], 1
        elif o == 0x83:
            v, il = s8(b, k + 1 + ln) & 0xFFFFFFFF, 1
        else:
            v, il = u32(b, k + 1 + ln), 4
        if sub == 7:
            ops.append(('CmpB' if o == 0x80 else 'Cmp',) + dst + (1, v, 0))
            if LATER_ALL and o != 0x80 and dst[0] in (4, 5):
                # A local's or an argument's bound: the register's it's
                # loaded in next (`cmp [esp+k], n; ja; mov ecx, [esp+k];
                # jmp [T + ecx*4]`).
                st.lim = ('cmp', (dst[0], dst[2]), v, k + 1 + ln + il)
            return go(1 + ln + il, 'cmp')
        if dst[0] in (4, 5):
            # A local's or an argument's word: its address in register 4.
            ops.append(('Local', 4, dst[2]) if dst[0] == 4 else ('ArgAddr', 4, dst[2]))
            dst = (2, 4, 0)
        if dst[0] == 6:
            # A global's word (the check's object there, as reads and
            # writes of globals).
            ops.append(('AluGlobal', sub, dst[1], v))
            return go(1 + ln + il, alu_flags(sub))
        if dst[0] != 2:
            raise No
        ops.append(('AluMem', sub, dst[1], dst[2], v))
        return go(1 + ln + il, alu_flags(sub))
    # cmp r, r/m (3B) / r/m, r (39)
    if o in (0x3B, 0x39) and (m >> 3) & 7 in REGS:
        r = (m >> 3) & 7
        need(r)
        lim = st.lim
        src, ln = operand(k + 1)
        ops.append(('Cmp', 0, r, 0) + src if o == 0x3B else ('Cmp',) + src + (0, r, 0))
        st.lim = None
        if m >> 6 == 3 and lim and lim[0] == 'imm' and lim[3] == k:
            # cmp r, r2 with r2 the constant v: r's bound
            # (`mov edx, 7; cmp ecx, edx; ja`).
            x, c = (r, m & 7) if o == 0x3B else (m & 7, r)
            if c == lim[1] and x != c:
                st.lim = ('cmp', x, lim[2], k + 1 + ln)
        return go(1 + ln, 'cmp')
    # add/or/and/sub/xor eax, imm32 (the short forms of 81 /n)
    if o in (0x05, 0x0D, 0x25, 0x2D, 0x35):
        need(0)
        sub = o >> 3
        ops.append(('Alu', sub, 0, 1, u32(b, k + 1), 0))
        wrote(0)
        return go(5, alu_flags(sub))
    # Bytes of AL, CL, DL, BL: op r8, r/m8 (02 add, 0A or, 22 and, 2A
    # sub, 32 xor; 3A cmp) and r/m8, r8 with a register (00, 08, 20, 28,
    # 30; 38 cmp), op al, c (04, 0C, 24, 2C, 34), op r8, c (80 /n), neg
    # and not r8 (F6 /3, /2): `AluB`, the rest of the register kept.
    if o in (0x38, 0x3A, 0x84) + (0x02, 0x0A, 0x22, 0x2A, 0x32, 0x00, 0x08, 0x20, 0x28, 0x30) and m >> 6 == 3 and (m & 4 or m & 0x20):
        # ah..bh among them (kind 9), read only: written by none of
        # 1.26a's left.
        def half(r):
            need(r & 3)
            return (0, r, 0) if r < 4 else (9, r - 4, 0)
        d, src = half((m >> 3) & 7), half(m & 7)
        if o in (0x38, 0x84) or not o & 2:
            d, src = src, d
        if o in (0x38, 0x3A, 0x84):
            ops.append(('TestB' if o == 0x84 else 'CmpB',) + d + src)
            return go(2, 'logic' if o == 0x84 else 'cmp')
        if d[0] != 0:
            raise No
        sub = o >> 3
        ops.append(('AluB', sub, d[1]) + src)
        return go(2, alu_flags(sub))
    B8 = {0x00: 0, 0x02: 0, 0x08: 1, 0x0A: 1, 0x20: 4, 0x22: 4, 0x28: 5, 0x2A: 5, 0x30: 6, 0x32: 6}
    if o in B8 or o in (0x38, 0x3A):
        r = (m >> 3) & 7
        if r not in (0, 1, 2, 3):
            raise No
        if o & 2 or m >> 6 == 3:
            if o & 2:
                d = r
                if m >> 6 == 3:
                    if m & 7 not in (0, 1, 2, 3):
                        raise No
                    if not (o == 0x32 and m & 7 == r):
                        need(m & 7)
                    src, ln = (0, m & 7, 0), 1
                else:
                    src, ln = operand(k + 1, True)
            else:
                d = m & 7
                if d not in (0, 1, 2, 3):
                    raise No
                src, ln = (0, r, 0), 1
            if o in (0x30, 0x32) and src == (0, d, 0):
                low(d)
                ops.append(('AluB', 6, d, 0, d, 0))
                return go(1 + ln, 'logic')
            need(d)
            if o in (0x38, 0x3A):
                ops.append(('CmpB', 0, d, 0) + src if o == 0x3A else ('CmpB', 0, d, 0) + src)
                return go(1 + ln, 'cmp')
            ops.append(('AluB', B8[o], d) + src)
            return go(1 + ln, alu_flags(B8[o]))
        if o in B8 and not o & 2 and m >> 6 != 3:
            # add/or/and/sub/xor byte [m], r8 (not a global's: the check
            # finds the globals written by their ops)
            need(r)
            n0 = len(ops)
            dst, ln = operand(k + 1, True)
            if any(op[0] == 'Imm' for op in ops[n0:]):
                raise No
            ops.append(('AluMemBR', B8[o], dst[1], dst[2], r))
            return go(1 + ln, alu_flags(B8[o]))
        if o == 0x38 and m >> 6 != 3:
            # cmp m8, r8
            need(r)
            src, ln = operand(k + 1, True)
            ops.append(('CmpB',) + src + (0, r, 0))
            return go(1 + ln, 'cmp')
        raise No
    if o in (0x04, 0x0C, 0x24, 0x2C, 0x34):
        need(0)
        sub = o >> 3
        ops.append(('AluB', sub, 0, 1, b[k + 1], 0))
        return go(2, alu_flags(sub))
    if o == 0xF6 and m >> 6 == 3 and (m >> 3) & 7 in (2, 3) and m & 7 in (0, 1, 2, 3):
        need(m & 7)
        if (m >> 3) & 7 == 3:
            ops.append(('AluB', 15, m & 7, 0, 0, 0))
            return go(2, 'cmp')
        ops.append(('AluB', 16, m & 7, 0, 0, 0))
        return go(2)
    if o == 0x3C:
        need(0)
        ops.append(('CmpB', 0, 0, 0, 1, b[k + 1], 0))
        return go(2, 'cmp')
    if o == 0x3D:
        need(0)
        ops.append(('Cmp', 0, 0, 0, 1, u32(b, k + 1), 0))
        st.lim = ('cmp', 0, u32(b, k + 1), k + 5)
        return go(5, 'cmp')
    # test ah/ch/dh/bh, imm8
    if o == 0xF6 and 0xC4 <= m <= 0xC7:
        if not (m == 0xC4 and 8 in st.known):
            need(m - 0xC4)
        ops.append(('TestHigh', m - 0xC4, b[k + 2]))
        return go(3, 'logic')
    # test r/m, r (85); test r8, r8 (84, the same register); test r/m, imm (F7 /0, F6 /0 byte); test eax/al, imm (A9, A8)
    if o == 0x85 and (m >> 3) & 7 in REGS:
        r = (m >> 3) & 7
        need(r)
        src, ln = operand(k + 1)
        ops.append(('Test',) + src + (0, r, 0))
        return go(1 + ln, 'logic')
    if o == 0x84 and m >> 6 == 3 and m & 7 == (m >> 3) & 7 and m & 7 in (0, 1, 2, 3):
        need(m & 7)
        ops.append(('TestB', 0, m & 7, 0, 1, 0xFF, 0))
        return go(2, 'logic')
    # test r/m8, r8 (84): another register's low byte, or a byte of memory
    if o == 0x84 and (m >> 3) & 7 in (0, 1, 2, 3):
        r = (m >> 3) & 7
        need(r)
        if m >> 6 == 3:
            if m & 7 not in (0, 1, 2, 3):
                raise No
            need(m & 7)
            src, ln = (0, m & 7, 0), 1
        else:
            src, ln = operand(k + 1, True)
        ops.append(('TestB',) + src + (0, r, 0))
        return go(1 + ln, 'logic')
    if o in (0xF7, 0xF6) and (m >> 3) & 7 == 0:
        if m >> 6 == 3:
            if m & 7 not in REGS or (o == 0xF6 and m & 7 not in (0, 1, 2, 3)):
                raise No
            need(m & 7)
            src, ln = (0, m & 7, 0), 1
        else:
            src, ln = operand(k + 1, byte=(o == 0xF6))
        v, il = (b[k + 1 + ln], 1) if o == 0xF6 else (u32(b, k + 1 + ln), 4)
        if o == 0xF6 and src[0] == 0:
            v &= 0xFF
        ops.append(('TestB' if o == 0xF6 else 'Test',) + src + (1, v, 0))
        return go(1 + ln + il, 'logic')
    if o in (0xA9, 0xA8):
        need(0)
        ops.append(('Test' if o == 0xA9 else 'TestB', 0, 0, 0, 1, u32(b, k + 1) if o == 0xA9 else b[k + 1], 0))
        return go(5 if o == 0xA9 else 2, 'logic')
    # shl/shr/sar r, imm (C1) or 1 (D1)
    if o in (0xC1, 0xD1) and m >> 6 == 3 and (m >> 3) & 7 in (4, 5, 7) and m & 7 in REGS:
        need(m & 7)
        v, ln = (b[k + 2] & 31, 3) if o == 0xC1 else (1, 2)
        if v == 0:
            raise No
        ops.append(('Alu', {4: 10, 5: 11, 7: 12}[(m >> 3) & 7], m & 7, 1, v, 0))
        wrote(m & 7)
        return go(ln, 'zs')
    # shl/shr/sar dword [m], imm (C1) or 1 (D1): AluMem of the shift (a
    # local's or an argument's word: its address in register 4).
    if o in (0xC1, 0xD1) and m >> 6 != 3 and (m >> 3) & 7 in (4, 5, 7):
        dst, ln = mem_at(k + 1)
        v, il = (b[k + 1 + ln] & 31, 1) if o == 0xC1 else (1, 0)
        if v == 0:
            raise No
        if dst[0] in (4, 5):
            ops.append(('Local', 4, dst[2]) if dst[0] == 4 else ('ArgAddr', 4, dst[2]))
            dst = (2, 4, 0)
        if dst[0] != 2:
            raise No
        ops.append(('AluMem', {4: 10, 5: 11, 7: 12}[(m >> 3) & 7], dst[1], dst[2], v))
        return go(1 + ln + il, 'zs')
    # shl/shr/sar dword [m], cl: flags not known after
    if o == 0xD3 and m >> 6 != 3 and (m >> 3) & 7 in (4, 5, 7):
        need(1)
        x, y, ln = place(k + 1)
        ops.append(('AluMemReg', {4: 10, 5: 11, 7: 12}[(m >> 3) & 7], x, y, 1))
        return go(1 + ln, None)
    # rol/ror r, imm (C1 /0, /1) or 1 (D1): flags not known after (x86
    # keeps ZF and SF, sets CF and OF; ours changes none)
    if o in (0xC1, 0xD1) and m >> 6 == 3 and (m >> 3) & 7 in (0, 1) and m & 7 in REGS:
        need(m & 7)
        v, ln = (b[k + 2] & 31, 3) if o == 0xC1 else (1, 2)
        ops.append(('Alu', 19 + ((m >> 3) & 7), m & 7, 1, v, 0))
        wrote(m & 7)
        return go(ln, None)
    # shl/shr/sar r8 (al..bl), imm (C0) or 1 (D0): AluB; cl (D2): flags
    # not known after
    if o in (0xC0, 0xD0, 0xD2) and m >> 6 == 3 and (m >> 3) & 7 in (4, 5, 7) and m & 7 in (0, 1, 2, 3):
        need(m & 7)
        kind = {4: 10, 5: 11, 7: 12}[(m >> 3) & 7]
        if o == 0xD2:
            need(1)
            ops.append(('AluB', kind, m & 7, 0, 1, 0))
            return go(2, None)
        v, ln = (b[k + 2] & 31, 3) if o == 0xC0 else (1, 2)
        if v == 0:
            raise No
        ops.append(('AluB', kind, m & 7, 1, v, 0))
        return go(ln, 'zs')
    # shl/shr/sar r, cl (D3): flags not known after (none changed by 0)
    if o == 0xD3 and m >> 6 == 3 and (m >> 3) & 7 in (4, 5, 7) and m & 7 in REGS:
        need(m & 7)
        need(1)
        ops.append(('Alu', {4: 10, 5: 11, 7: 12}[(m >> 3) & 7], m & 7, 0, 1, 0))
        wrote(m & 7)
        return go(2, None)
    # movzx / movsx r, r8 (al..bl; ah..bh: bits 8 to 16) / r16 (ax..di):
    # Movzx(d, s, bits | shift << 8 | signed << 16)
    if o == 0x0F and m in (0xB6, 0xB7, 0xBE, 0xBF) and b[k + 2] >> 6 == 3 and (b[k + 2] >> 3) & 7 in REGS:
        d, r = (b[k + 2] >> 3) & 7, b[k + 2] & 7
        signed = 1 << 16 if m in (0xBE, 0xBF) else 0
        if m in (0xB6, 0xBE):
            how = 8 if r < 4 else 8 | 8 << 8
            r &= 3
        elif r in REGS:
            how = 16
        else:
            raise No
        need(r)
        ops.append(('Movzx', d, r, how | signed))
        wrote(d)
        return go(3)
    # movsx r, m8: the byte, then its sign
    if o == 0x0F and m == 0xBE and b[k + 2] >> 6 != 3 and (b[k + 2] >> 3) & 7 in REGS:
        d = (b[k + 2] >> 3) & 7
        src, ln = operand(k + 2, True)
        ops.append(('Load', d) + src)
        ops.append(('Movzx', d, d, 8 | 1 << 16))
        wrote(d)
        return go(2 + ln)
    # inc/dec r
    if 0x40 <= o <= 0x4F and (o & 7) in REGS:
        need(o & 7)
        ops.append(('Alu', 13 if o < 0x48 else 14, o & 7, 1, 1, 0))
        wrote(o & 7)
        return go(1, 'zs')
    # [rep] movsd/movsb (ESI to EDI, ECX of them), [rep] stosd/stosb (EAX
    # to EDI): forward (the direction flag clear, as MSVC keeps it)
    rp = o == 0xF3 and m in (0xA4, 0xA5, 0xAA, 0xAB)
    so = m if rp else o
    if so in (0xA4, 0xA5, 0xAA, 0xAB) and (rp or o == so):
        sz = 4 if so & 1 else 1
        movs = so < 0xAA
        for r in ((1,) if rp else ()) + ((6,) if movs else (0,)) + (7,):
            need(r)
        ops.append(('Movs' if movs else 'Stos', sz, int(rp)))
        for r in ((1,) if rp else ()) + ((6,) if movs else ()) + (7,):
            wrote(r)
        return go(2 if rp else 1)
    # x87 (D8..DF), on the guest's own FPU: the same operations as the
    # original's, in its order (the stack's depth not followed: ours does
    # what it does). Memory operands: (kind, x, y) as `mem_at` gives
    # them; a size 4/8 (float/double), 0x100 | 2/4/8 an integer's.
    if 0xD8 <= o <= 0xDF:
        reg, i = (m >> 3) & 7, m & 7
        # D8/DC (DA/DE integers) r/m: add, mul, com, comp, sub, subr, div, divr.
        ar = {0: 0, 1: 3, 4: 1, 5: 2, 6: 4, 7: 5}
        if m >> 6 != 3 and o in (0xD9, 0xDD) and reg in (2, 3) and m & 7 == 4 and b[k + 2] == 0x24 and st.pushed < KEEP:
            # fst/fstp [esp+d] into the words pushed (a call's argument):
            # kind 7, the word d/4 from the top.
            dd, ln = {0: (0, 2), 1: (s8(b, k + 3), 3), 2: (s32(b, k + 3), 6)}[m >> 6]
            sz = 4 if o == 0xD9 else 8
            if dd % 4 == 0 and 0 <= dd and dd + sz <= 4 * st.pushed:
                # Kind 8: the word d bytes below the return address.
                ops.append(('FSt', 8, 0, 4 * st.depth - dd, sz, reg - 2))
                return go(1 + ln)
        if m >> 6 != 3:
            (kind, x, y), ln = mem_at(k + 1)
            if kind not in (2, 4, 5, 6):
                raise No
            mo = (kind, x, y)
            fc = {0xD8: 4, 0xDC: 8, 0xDA: 0x104}.get(o)
            if fc is not None and reg in ar:
                ops.append(('FArith', ar[reg]) + mo + (fc,))
            elif fc is not None and reg in (2, 3):
                ops.append(('FCom',) + mo + (fc, reg - 2))
            elif o in (0xD9, 0xDD) and reg == 0:
                ops.append(('FLd',) + mo + (4 if o == 0xD9 else 8,))
            elif o in (0xD9, 0xDD) and reg in (2, 3):
                ops.append(('FSt',) + mo + (4 if o == 0xD9 else 8, reg - 2))
            elif o == 0xD9 and reg == 5:
                ops.append(('FLdcw',) + mo)
            elif o == 0xD9 and reg == 7:
                ops.append(('FStcw',) + mo)
            elif (o, reg) in ((0xDB, 0), (0xDF, 0), (0xDF, 5)):
                ops.append(('FILd',) + mo + ({0xDB: 4}.get(o, 2 if reg == 0 else 8),))
            elif (o, reg) in ((0xDB, 2), (0xDB, 3), (0xDF, 2), (0xDF, 3), (0xDF, 7)):
                ops.append(('FISt',) + mo + (4 if o == 0xDB else (8 if reg == 7 else 2), 0 if reg == 2 else 1))
            else:
                raise No
            return go(1 + ln)
        if o == 0xD8:
            if reg in (2, 3):
                ops.append(('FComSt', i, reg - 2))
            else:
                ops.append(('FArithSt', ar[reg], 0, i, 0))
        elif o in (0xDC, 0xDE) and reg in ar:
            # ST(i) = ST(i) op ST0: sub/subr, div/divr the other way round.
            ops.append(('FArithSt', {0: 0, 1: 3, 4: 2, 5: 1, 6: 5, 7: 4}[reg], i, 0, int(o == 0xDE)))
        elif o == 0xD9 and reg == 0:
            ops.append(('FLdSt', i))
        elif o == 0xD9 and reg == 1:
            ops.append(('FXch', i))
        elif o == 0xD9 and m in (0xE0, 0xE1):
            ops.append(('FChs', m - 0xE0))
        elif o == 0xD9 and m == 0xE4:
            ops.append(('FTst',))
        elif o == 0xD9 and m in (0xE8, 0xEE):
            ops.append(('FConst', int(m == 0xE8)))
        elif o == 0xDD and reg in (2, 3):
            ops.append(('FStSt', i, reg - 2))
        elif o == 0xDD and reg in (4, 5):
            ops.append(('FComSt', i, reg - 4))
        elif (o == 0xDE and m == 0xD9) or (o == 0xDA and m == 0xE9):
            ops.append(('FComSt', 1, 2))
        elif o == 0xDF and m == 0xE0:
            # fnstsw ax: with EAX not known (the cookie's `xor eax, esp`
            # left in it) AX alone known after (8: `test ah, c` reads it).
            ops.append(('FStsw',))
            if 0 in st.known:
                wrote(0)
            else:
                st.known = st.known | {8}
        else:
            raise No
        return go(2)
    # mul/imul r: EDX:EAX EAX times r (flags not known)
    if o == 0xF7 and m >> 6 != 3 and (m >> 3) & 7 in (4, 5):
        # (Of memory: read into register 4 first.)
        need(0)
        src, ln = operand(k + 1)
        ops.append(('Load', 4) + src)
        ops.append(('Mul', int((m >> 3) & 7 == 5), 4))
        wrote(0)
        wrote(2)
        return go(1 + ln, None)
    if o == 0xF7 and m >> 6 == 3 and (m >> 3) & 7 in (4, 5) and m & 7 in REGS:
        need(0)
        need(m & 7)
        ops.append(('Mul', int((m >> 3) & 7 == 5), m & 7))
        wrote(0)
        wrote(2)
        # seto r8 after it (new[]'s size check): the byte 1 if the high
        # half's more than the low's sign (signed) or not 0.
        if b[k + 2:k + 4] == b'\x0F\x90' and 0xC0 <= b[k + 4] <= 0xC3:
            d = b[k + 4] - 0xC0
            need(d)
            ops.append(('SetO', d))
            wrote(d)
            return go(5, None)
        return go(2, None)
    # div/idiv r: EDX:EAX by r, EAX the quotient, EDX the remainder
    # (flags not known)
    if o == 0xF7 and m >> 6 == 3 and (m >> 3) & 7 in (6, 7) and m & 7 in REGS:
        need(0)
        need(2)
        need(m & 7)
        ops.append(('Div', int((m >> 3) & 7 == 7), m & 7))
        wrote(0)
        wrote(2)
        return go(2, None)
    # div/idiv dword [m]: the divisor read into register 4 first
    if o == 0xF7 and m >> 6 != 3 and (m >> 3) & 7 in (6, 7):
        need(0)
        need(2)
        src, ln = operand(k + 1)
        ops.append(('Load', 4) + src)
        ops.append(('Div', int((m >> 3) & 7 == 7), 4))
        wrote(0)
        wrote(2)
        return go(1 + ln, None)
    # cdq: EDX EAX's sign
    if o == 0x99:
        need(0)
        ops.append(('Cdq',))
        wrote(2)
        return go(1)
    # neg/not r
    if o == 0xF7 and m >> 6 == 3 and (m >> 3) & 7 in (2, 3) and m & 7 in REGS:
        need(m & 7)
        neg = (m >> 3) & 7 == 3
        ops.append(('Alu', 15 if neg else 16, m & 7, 1, 0, 0))
        wrote(m & 7)
        # neg: the flags of `0 - r`
        return go(2, 'cmp' if neg else 'keep')
    # inc/dec [s+o]
    if o == 0xFF and (m >> 3) & 7 in (0, 1) and m >> 6 != 3:
        dst, ln = mem_at(k + 1)
        if dst[0] in (4, 5):
            ops.append(('Local', 4, dst[2]) if dst[0] == 4 else ('ArgAddr', 4, dst[2]))
            dst = (2, 4, 0)
        if dst[0] == 6:
            ops.append(('AluGlobal', 0, dst[1], 1 if (m >> 3) & 7 == 0 else 0xFFFFFFFF))
            return go(1 + ln, 'zs')
        ops.append(('AluMem', 0, dst[1], dst[2], 1 if (m >> 3) & 7 == 0 else 0xFFFFFFFF))
        return go(1 + ln, 'zs')
    # imul r, r/m, imm (69 imm32, 6B imm8); imul r, r/m (0F AF)
    if o in (0x69, 0x6B) and (m >> 3) & 7 in REGS:
        r = (m >> 3) & 7
        src, ln = operand(k + 1)
        v, il = (u32(b, k + 1 + ln), 4) if o == 0x69 else (s8(b, k + 1 + ln) & 0xFFFFFFFF, 1)
        if src[0] == 0:
            ops.append(('Move', r, src[1]))
        else:
            ops.append(('Load', r) + src)
        ops.append(('Alu', 17, r, 1, v, 0))
        wrote(r)
        return go(1 + ln + il, None)
    if o == 0x0F and m == 0xAF and (b[k + 2] >> 3) & 7 in REGS:
        r = (b[k + 2] >> 3) & 7
        need(r)
        src, ln = operand(k + 2)
        ops.append(('Alu', 17, r) + src)
        wrote(r)
        return go(2 + ln, None)
    # adc/sbb [m], imm8
    if o == 0x83 and m >> 6 != 3 and (m >> 3) & 7 in (2, 3):
        if st.flags not in ('cmp', 'add', 'logic'):
            raise No('adc/sbb on flags not known')
        (kk, x, y), ln = mem_at(k + 1)
        if kk in (4, 5):
            ops.append(('Local', 4, y) if kk == 4 else ('ArgAddr', 4, y))
            kk, x, y = 2, 4, 0
        if kk != 2:
            raise No
        ops.append(('AluMemAt', 24 if (m >> 3) & 7 == 2 else 25, x, y, 1, s8(b, k + 1 + ln) & 0xFFFFFFFF))
        return go(2 + ln, 'zs')
    # lock ...: other threads' too, so each done at once (Interlocked*'s)
    if o == 0xF0:
        o2, m2 = b[k + 1], b[k + 2]
        if o2 in (0x83, 0x87) and m2 >> 6 != 3:
            rg = (m2 >> 3) & 7
            if o2 == 0x83 and rg in (2, 3) and st.flags not in ('cmp', 'add', 'logic'):
                raise No('adc/sbb on flags not known')
            if o2 == 0x83 and rg == 7:
                raise No
            (kk, x, y), ln = mem_at(k + 2)
            if kk != 2:
                raise No
            if o2 == 0x87:
                need(rg)
                ops.append(('Xchg', x, y, rg))
                wrote(rg)
                return go(2 + ln)
            ops.append(('AluMemAt', {2: 24, 3: 25}.get(rg, rg), x, y, 1, s8(b, k + 2 + ln) & 0xFFFFFFFF))
            return go(3 + ln, None if rg in (2, 3) else alu_flags(rg))
        if o2 == 0x0F and m2 in (0xC1, 0xB1, 0xC7) and b[k + 3] >> 6 != 3:
            rg = (b[k + 3] >> 3) & 7
            (kk, x, y), ln = mem_at(k + 3)
            if kk != 2 or (m2 == 0xC7 and rg != 1) or (m2 != 0xC7 and rg not in REGS):
                raise No
            for r in {0xC1: (rg,), 0xB1: (0, rg), 0xC7: (0, 1, 2, 3)}[m2]:
                need(r)
            ops.append({0xC1: ('Xadd', x, y, rg), 0xB1: ('Cmpxchg', x, y, rg), 0xC7: ('Cmpxchg8b', x, y)}[m2])
            for r in {0xC1: (rg,), 0xB1: (0,), 0xC7: (0, 2)}[m2]:
                wrote(r)
            return go(3 + ln, {0xC1: 'add', 0xB1: 'cmp', 0xC7: 'z'}[m2])
        raise No
    # shld/shrd r, r, imm8 / cl
    if o == 0x0F and m in (0xA4, 0xA5, 0xAC, 0xAD) and b[k + 2] >> 6 == 3:
        d, r = b[k + 2] & 7, (b[k + 2] >> 3) & 7
        if d not in REGS or r not in REGS:
            raise No
        need(d)
        need(r)
        if m & 1:
            need(1)
        ops.append(('Shd', int(m >= 0xAC), d, r, 0x100 if m & 1 else b[k + 3]))
        wrote(d)
        return go(3 if m & 1 else 4, None)
    # bswap r
    if o == 0x0F and 0xC8 <= m <= 0xCF and m - 0xC8 in REGS:
        need(m - 0xC8)
        ops.append(('Bswap', m - 0xC8))
        wrote(m - 0xC8)
        return go(2)
    # mul/imul r8: AX
    if o == 0xF6 and m >> 6 == 3 and (m >> 3) & 7 in (4, 5) and m & 7 in (0, 1, 2, 3):
        need(0)
        need(m & 7)
        ops.append(('Mul8', int((m >> 3) & 7 == 5), m & 7))
        return go(2, None)
    # sbb r8, r8: 0 or 0xFF by the carry (the rest kept)
    if o in (0x1A, 0x18) and m >> 6 == 3 and m & 7 == (m >> 3) & 7 and m & 7 in (0, 1, 2, 3):
        if st.flags not in ('cmp', 'add', 'logic'):
            raise No('sbb on flags not known')
        need(m & 7)
        ops.append(('AluB', 18, m & 7, 0, m & 7, 0))
        return go(2, 'cmp')
    # sbb r, r: 0 or -1 by the carry
    if o in (0x1B, 0x19) and m >> 6 == 3 and m & 7 == (m >> 3) & 7 and m & 7 in REGS:
        if st.flags not in ('cmp', 'add', 'logic'):
            raise No('sbb on flags not known')
        ops.append(('Alu', 18, m & 7, 0, m & 7, 0))
        wrote(m & 7)
        # The flags of `0 - the carry`: the carry again (`sbb ecx, ecx; sbb
        # ecx, -1`, strcmp's end).
        return go(2, 'cmp')
    # adc/sbb r, r/m (13/1B), r/m, r of registers (11/19), r, imm (83 /2,
    # /3): Alu 24/25, the carry in from the flags before (known: a cmp's,
    # an add's, a logic op's); the flags after not known.
    if o in (0x11, 0x13, 0x19, 0x1B, 0x83) and (o != 0x83 or (m >> 6 == 3 and (m >> 3) & 7 in (2, 3) and m & 7 in REGS)):
        if o == 0x83:
            d, src, ln = m & 7, (1, s8(b, k + 2) & 0xFFFFFFFF, 0), 2
            kind = 24 if (m >> 3) & 7 == 2 else 25
        elif o in (0x13, 0x1B):
            d = (m >> 3) & 7
            if d not in REGS:
                raise No
            src, ln = operand(k + 1)
            kind = 24 if o == 0x13 else 25
        elif m >> 6 != 3 and (m >> 3) & 7 in REGS:
            # adc/sbb [m], r
            if st.flags not in ('cmp', 'add', 'logic'):
                raise No('adc/sbb on flags not known')
            need((m >> 3) & 7)
            x, y, ln = place(k + 1)
            ops.append(('AluMemAt', 24 if o == 0x11 else 25, x, y, 0, (m >> 3) & 7))
            return go(1 + ln, 'zs')
        else:
            if m >> 6 != 3 or m & 7 not in REGS or (m >> 3) & 7 not in REGS:
                raise No
            need((m >> 3) & 7)
            d, src, ln = m & 7, (0, (m >> 3) & 7, 0), 1
            kind = 24 if o == 0x11 else 25
        if st.flags not in ('cmp', 'add', 'logic'):
            raise No('adc/sbb on flags not known')
        need(d)
        ops.append(('Alu', kind, d) + src)
        wrote(d)
        return go(1 + ln, 'zs')
    # mov ah..bh, r/m8 / imm8 (B4+r): bits 8 to 16 (SetHigh; a source of
    # al..bl, memory or a constant)
    if (o == 0x8A and (m >> 3) & 7 in (4, 5, 6, 7)) or 0xB4 <= o <= 0xB7:
        if o == 0x8A:
            r = ((m >> 3) & 7) - 4
            if m >> 6 == 3:
                if m & 7 not in (0, 1, 2, 3):
                    raise No
                need(m & 7)
                src, ln = (0, m & 7, 0), 1
            else:
                src, ln = operand(k + 1, byte=True)
        else:
            r, src, ln = o - 0xB4, (1, m, 0), 1
        need(r)
        ops.append(('SetHigh', r) + src)
        return go(1 + ln)
    # mov r8, r/m8 (8A) / mov r8, imm8 (B0+r): the low byte only
    if o == 0x8A and (m >> 3) & 7 in (0, 1, 2, 3):
        r = (m >> 3) & 7
        low(r)
        if m >> 6 == 3:
            if m & 7 not in (0, 1, 2, 3):
                # ah..bh
                need(m & 3)
                ops.append(('Movzx', 4, m & 3, 8 | 8 << 8))
                src, ln = (0, 4, 0), 1
            else:
                need(m & 7)
                src, ln = (0, m & 7, 0), 1
        else:
            src, ln = operand(k + 1, byte=True)
        ops.append(('SetLow', r) + src)
        return go(1 + ln)
    if 0xB0 <= o <= 0xB3:
        low(o - 0xB0)
        ops.append(('SetLow', o - 0xB0, 1, m, 0))
        return go(2)
    # setcc r8
    if o == 0x0F and 0x90 <= m <= 0x9F and b[k + 2] >> 3 == 0x18 and b[k + 2] & 7 in (0, 1, 2, 3):
        cc = m - 0x90
        if cc not in CCS.get(st.flags, ()):
            raise No
        low(b[k + 2] & 7)
        ops.append(('SetCC', b[k + 2] & 7, cc))
        st.written = st.written | {b[k + 2] & 7}
        return go(3)
    # setcc [m]
    if o == 0x0F and 0x90 <= m <= 0x9F and b[k + 2] >> 6 != 3:
        if m - 0x90 not in CCS.get(st.flags, ()):
            raise No
        x, y, ln = place(k + 2)
        ops.append(('StoreCC', x, y, m - 0x90))
        return go(2 + ln)
    # jcc
    if 0x70 <= o <= 0x7F or (o == 0x0F and 0x80 <= m <= 0x8F):
        cc, ln, t = (o - 0x70, 2, k + 2 + s8(b, k + 1)) if o != 0x0F else (m - 0x80, 6, k + 6 + s32(b, k + 2))
        if cc not in CCS.get(st.flags, ()):
            raise No
        if not 0 <= t < size:
            raise No('runs past its end')
        ops.append(('Jcc', cc, ('label', t)))
        taken = st.copy()
        taken.lim = None
        lim = st.lim
        st.lim = None
        if cc == 7 and lim and lim[0] == 'cmp' and lim[3] == k and lim[2] < 0x400:
            st.lim = ('n', lim[1], lim[2] + 1, k + ln)
        if cc == 6 and lim and lim[0] == 'cmp' and lim[3] == k and lim[2] < 0x400:
            # jbe back to a switch (a loop's next index: `cmp ecx, n;
            # jbe switch`): the way taken bounded.
            taken.lim = ('n', lim[1], lim[2] + 1, t)
        return ops, [(t, taken), (k + ln, st)], ln, None
    # jmp (within: a jump; out: a tail call)
    if o in (0xEB, 0xE9):
        ln, t = (2, k + 2 + s8(b, k + 1)) if o == 0xEB else (5, k + 5 + s32(b, k + 1))
        if 0 <= t < size:
            ops.append(('Jmp', ('label', t)))
            if st.lim and st.lim[3] == k:
                # A bound or a constant jumped with (`xor eax, eax; jmp
                # switch`).
                st.lim = st.lim[:3] + (t,)
            return ops, [(t, st)], ln, None
        if st.pushed or st.saved or st.frame or st.cookie:
            raise No
        tt = (at + t) & 0xFFFFFFFF
        if tt == at:
            raise No('recursion')
        p = pops_of(tt)
        if p is None and tail_only(tt):
            # A function whose exits are all tail jumps through pointers:
            # pops as they (TAIL_ONLY), as a `jmp r` of ours.
            ops.append(('Tail', tt, TAIL_ONLY))
            return ops, [], ln, ('pop', 'any')
        if p is None:
            # Its own exits not known (not decoded): it pops as this
            # function's others, whose callers clean up one way (`decode`
            # puts it in).
            ops.append(('Tail', tt, None))
            return ops, [], ln, ('pop', 'tail')
        ops.append(('Tail', tt, p))
        return ops, [], ln, ('pop', p)
    # jmp [T + r*4]: a switch (r bounded just before), its table's
    # targets within; Switch(r, n) then the n jumps.
    if o == 0xFF and m == 0x24 and b[k + 2] & 0xC7 == 0x85:
        r = (b[k + 2] >> 3) & 7
        lim = bound(st.lim)
        if not (lim and lim[0] == 'n' and lim[3] == k and lim[1] == r):
            raise No('a switch not bounded')
        tb = code(u32(b, k + 3), 4 * lim[2])
        if not tb or len(tb) != 4 * lim[2]:
            raise No('a switch not bounded')
        ts = [struct.unpack_from('<I', tb, 4 * i)[0] - at for i in range(lim[2])]
        if any(not 0 <= t < size for t in ts):
            raise No('a switch out of the function')
        st.lim = None
        ops.append(('Switch', r, lim[2]))
        ops.extend(('Jmp', ('label', t)) for t in ts)
        nx = []
        for t in sorted(set(ts)):
            to = st.copy()
            if LATER_ALL:
                # Its index still bounded there (`switch: mov ecx, c; jmp
                # switch2`, the same register's).
                to.lim = lim[:3] + (t,)
            nx.append((t, to))
        return ops, nx, 7, None
    # jmp r
    if o == 0xFF and m >> 6 == 3 and (m >> 3) & 7 == 4 and m & 7 in REGS:
        if st.pushed or st.saved or st.frame or st.cookie:
            raise No
        need(m & 7)
        ops.append(('TailReg', m & 7))
        return ops, [], 2, ('pop', 'any')  # a native's: cdecl
    # jmp [slot]: an import's tail call (not a function that is only that:
    # an import's thunk, which hooks and the checks find the import by)
    if o == 0xFF and m == 0x25 and u32(b, k + 2) in IMPORTS:
        if k == 0:
            raise No('an import thunk')
        if st.pushed or st.saved or st.frame or st.cookie:
            raise No
        p = import_pops(u32(b, k + 2))
        if p is None:
            raise No('call pops')
        ops.append(('TailImport', u32(b, k + 2), p))
        return ops, [], 6, ('pop', p)
    # jmp [g]: a function's pointer in a global (not an import's slot)
    if o == 0xFF and m == 0x25 and u32(b, k + 2) not in IMPORTS:
        if st.pushed or st.saved or st.frame or st.cookie:
            raise No
        ops.append(('TailGlobal', in_image(u32(b, k + 2))))
        return ops, [], 6, ('pop', 'any')
    # push r / imm / r/m
    if 0x50 <= o <= 0x57 and o - 0x50 in REGS:
        need(o - 0x50)
        st.depth += 1
        ops.append(('Push', o - 0x50, 4 * st.depth))
        st.pushed += 1
        return go(1)
    if o == 0x54 and st.pushed < KEEP:
        # push esp: the address of the word over it (an object built in
        # its pushed place).
        ops.append(('Local', 4, st.frame - 4 * st.depth))
        st.depth += 1
        ops.append(('Push', 4, 4 * st.depth))
        st.pushed += 1
        return go(1)
    if o in (0x6A, 0x68):
        st.depth += 1
        ops.append(('PushImm', s8(b, k + 1) & 0xFFFFFFFF if o == 0x6A else u32(b, k + 1), 4 * st.depth))
        st.pushed += 1
        return go(2 if o == 0x6A else 5)
    if o == 0xFF and (m >> 3) & 7 == 6 and m >> 6 != 3:
        src, ln = mem_at(k + 1)
        st.depth += 1
        ops.append(('PushVal',) + src + (4 * st.depth,))
        st.pushed += 1
        return go(1 + ln)
    # pop eax/ecx/edx of a word pushed (`push a; call f; pop ecx`): as the
    # callee left it there. The last tries' only: `push ecx` first is mostly
    # the locals' word, popped below.
    if LATER_ALL and 0x58 <= o <= 0x5A and 0 < st.pushed < KEEP:
        ops.append(('LoadLocal', o - 0x58, st.frame - 4 * st.depth))
        ops.append(('Drop', 1))
        st.depth -= 1
        st.pushed -= 1
        wrote(o - 0x58)
        return go(1, None)
    # pop: the cookie's word, or the last kept register
    if 0x58 <= o <= 0x5F and not st.pushed:
        r = o - 0x58
        if st.cookie == 2 and r in REGS:
            st.cookie = 0
            st.depth -= 1
            st.known = st.known - ({r, 8} if r == 0 else {r})
            st.written = st.written | {r}
            if exact(at) and r == 1:
                # What its callers get: the cookie xor'd with the ESP it was
                # pushed at.
                ops.append(('Local', 1, st.frame - 4 * st.depth))
                ops.append(('Global', 4, COOKIE))
                ops.append(('Alu', 6, 1, 0, 4, 0))
                wrote(1)
                return go(1, None)
            return go(1)
        if st.saved and st.saved[-1] == r and not st.cookie and r == 5 and st.fp > 0:
            # EBP kept in an aligned frame: the frame's again.
            ops.append(('EspAddr', 5, 0xFFFFFFFC))
            st.saved = st.saved[:-1]
            st.written = st.written - {5}
            st.depth -= 1
            return go(1)
        if st.saved and st.saved[-1] == r and not st.cookie:
            ops.append(('RestoreReg', r))
            st.saved = st.saved[:-1]
            st.written = st.written - {r}
            st.known = st.known | {r} if r in REGS else st.known
            st.depth -= 1
            return go(1)
        # pop eax/ecx/edx: the locals' one word (`add esp, 4`) into r, the
        # locals gone (none read after).
        if r <= 2 and st.frame == 4 and st.depth == 1 and not st.saved and not st.cookie:
            ops.append(('LoadLocal', r, 0))
            st.frame = 0
            st.depth = 0
            wrote(r)
            return go(1, None)
        raise No
    # mov eax, n; call __alloca_probe first, or after an SEH record's
    # 14 bytes: the locals, n bytes (its pages touched; EAX left not
    # known). Up to 0x38000: the check's stack below (`DEEP`).
    first = k == 5 and b[0] == 0xB8 and st.depth == 0 and not st.frame
    seh = k == 19 and b[14] == 0xB8 and st.frame == 12 and st.depth == 3
    if o == 0xE8 and (first or seh) and not st.saved and not st.cookie:
        t = (at + k + 5 + s32(b, k + 1)) & 0xFFFFFFFF
        if t in fn and fn[t][14].startswith('__alloca_probe'):
            v = u32(b, k - 4)
            if v % 4 or not 0 < v <= 0x38000:
                raise No('locals too many')
            d0 = st.depth
            st.frame += v
            st.depth += v // 4
            st.known = st.known - {0, 8}
            ops.append(('Frame', st.frame))
            # What the probe leaves at the locals' top: ECX (its `push
            # ecx`) and its return address, under the words pushed
            # before it.
            ops.append(('Probe', 4 * d0, (at + k + 5) & 0xFFFFFFFF))
            return go(5, None)
    # call T
    if o == 0xE8:
        t = (at + k + 5 + s32(b, k + 1)) & 0xFFFFFFFF
        d0 = st.depth
        if pops(t) is None and (vthunk(t) or tail_only(t)):
            # A virtual call's thunk (`mov eax, [ecx]; jmp [eax+o]`), or a
            # function whose exits are all such jumps (ESP there as it
            # came): a method's call (all the pushes, as `call [vt+o]`).
            return method(('Call', t), 5)
        n, pop, ln = take(at, st, pops_of(t), b, k + 5, t)
        ln += 5
        ops.append(('Esp', 4 * (d0 - (n & ~KEEP))))
        ops.append(('Call', t, n, pop))
        wrote(0)
        wrote(1)
        wrote(2)
        return go(ln, None)
    # call r / call [s+o]: a method: all the pushes (or an `add esp` after)
    if o == 0xFF and (m >> 3) & 7 == 2:
        if m >> 6 == 3:
            if m & 7 not in REGS:
                raise No
            need(m & 7)
            op, ln = ('CallReg', m & 7), 2
        else:
            src, l2 = mem_at(k + 1)
            if src[0] == 6 and src[1] in IMPORTS:
                d0 = st.depth
                n, pop, ln = take(at, st, import_pops(src[1]), b, k + 1 + l2)
                ln += 1 + l2
                ops.append(('Esp', 4 * (d0 - (n & ~KEEP))))
                ops.append(('CallImport', src[1], n, pop))
                wrote(0)
                wrote(1)
                wrote(2)
                return go(ln, None)
            if src[0] == 6:
                # call [g]: a function's pointer in a global (not an
                # import's slot): as a method.
                op, ln = ('CallGlobal', src[1]), 1 + l2
            elif src[0] in (4, 5):
                # call [esp+k]: a function's pointer in a local or an
                # argument, its address in register 4.
                ops.append(('Local', 4, src[2]) if src[0] == 4 else ('ArgAddr', 4, src[2]))
                op, ln = ('CallMem', 4, 0), 1 + l2
            elif src[0] != 2:
                raise No
            else:
                op, ln = ('CallMem', src[1], src[2]), 1 + l2
        return method(op, ln)
    # int3 right after `call [exit]`: never come to.
    if o == 0xCC and k >= 6 and b[k - 6:k - 4] == b'\xFF\x15' and IMPORTS.get(u32(b, k - 4), ('',))[-1] == 'exit':
        ops.append(('Never',))
        return ops, [], 1, None
    # rep ret: a ret.
    if o == 0xF3 and m == 0xC3:
        ops, nxt, _, ex = step(at, b, k + 1, st, nargs, size)
        return ops, nxt, 2, ex
    # ret / ret n
    if o in (0xC3, 0xC2):
        if st.pushed or st.saved or st.frame or st.cookie:
            raise No
        if exact(at) and (not {0, 1, 2} <= st.known or 9 in st.known):
            raise No('a register its callers read not known at its end')
        if 0 not in st.known or 9 in st.known:
            # EAX not known here (the cookie's `xor eax, esp` left in it,
            # `__alloca_probe`'s): what's returned is nothing to the
            # callers; the check doesn't compare it on such an input.
            ops.append(('EaxUndef',))
        if o == 0xC3:
            ops.append(('Ret',))
            return ops, [], 1, ('pop', 0)
        v = struct.unpack_from('<H', b, k + 1)[0]
        ops.append(('RetN', v))
        return ops, [], 3, ('pop', v)
    raise No(k)


class Choice(Exception):
    """A method's call (`at`) whose pops aren't assigned yet (`solve`)."""

    def __init__(self, at, words):
        self.at, self.words = at, words


# `solve`'s: the methods' calls' pops tried now, by their address; None:
# not solving.
ASSIGN = None
# The most decodes of one function `solve` makes.
SOLVE_MOST = 600


def in_text(a):
    """a in the image's code (its first section)."""
    vs, va, _, _ = secs[0]
    return base + va <= a < base + va + vs


def virtual(a):
    """The virtual call at a, seen whole: (its vtable offset, the object's
    register): `mov v, [obj]; [mov f, [v+o];] mov ecx, obj; call f / [v+o]`
    in the instructions before it, in any order. None if not so: a
    structure's pointer to a function isn't (FreeType's tables)."""
    i = bisect.bisect_left(order, a)
    text = lambda j: lines[order[j]].split('#')[0].strip()
    m = re.match(r'calll\s+\*(0x[0-9a-f]+)?\(%(e[a-z]{2})\)$', text(i))
    r = re.match(r'calll\s+\*%(e[a-z]{2})$', text(i))
    off, table, f, obj, holder = None, None, None, None, None
    if m:
        off, table = int(m[1] or '0', 16), m[2]
    elif r:
        f = r[1]
    else:
        return None
    for j in range(1, 14):
        if i - j < 0 or order[i - j] in fn and j > 1 and order[i - j + 1] in fn:
            break
        y = text(i - j)
        if y.startswith(('ret', 'j')) or y.startswith('call') and (obj is None or table is not None or f is None):
            break
        w = re.search(r'%(e?[a-d][xlh]|e?[sd]i|e?bp)$', y)
        w = None if w is None or y.startswith(('push', 'cmp', 'test')) else w[1]
        if w is None:
            continue
        if f is not None and w == f:
            mm = re.match(r'movl\s+(0x[0-9a-f]+)?\(%(e[a-z]{2})\), ', y)
            if not mm:
                return None
            off, table, f = int(mm[1] or '0', 16), mm[2], None
        elif table is not None and w == table:
            mm = re.match(r'movl\s+\(%(e[a-z]{2})\), ', y)
            if not mm:
                return None
            holder, table = mm[1], ''
            if holder == 'ecx' and obj is None:
                return (off, 'ecx')
        elif obj is None and w == 'ecx':
            mm = re.match(r'movl\s+%(e[a-z]{2}), %ecx$', y)
            if not mm:
                return None
            obj = mm[1]
        if holder and obj:
            return (off, obj) if holder == obj else None
    return None


def vtables():
    """What the methods at each offset of Game.dll's vtables may pop: runs
    of functions' addresses in .rdata, each from an address the code (or
    data) names, on to the first word that isn't code's (two side by side
    are taken for one longer, so an offset's set is only the larger; a
    function the inventory hasn't pops who knows what)."""
    vs, va, rs, raw = next(s for s in secs if s[1] <= 0x86d000 < s[1] + s[0])
    lo, blob = base + va, d[raw:raw + rs]
    w = struct.unpack(f'<{len(blob) // 4}I', blob[:len(blob) // 4 * 4])
    named = {int(x, 16) for y in lines.values() for x in re.findall(r'\$0x([0-9a-f]{8})', y)}
    sets = {}
    TABLES.clear()
    for i in range(len(w)):
        if lo + 4 * i not in named or w[i] not in fn:
            continue
        j = i
        TABLES.append((set(), []))
        while j < len(w) and in_text(w[j]):
            p = pops_of(w[j]) if w[j] in fn else None
            TABLES[-1][0].add(w[j])
            TABLES[-1][1].append(p)
            sets.setdefault(4 * (j - i), set()).add(p)
            j += 1
    return sets


VTABLES = None
# Each vtable (`vtables`): its methods, and what they pop.
TABLES = []


def one_object(at):
    """{a method's call: (its vtable offset, the object's name)} of the
    calls whose object's in EBX, EBP, ESI or EDI, written once in the
    function (pops aside): the calls of one name are the same object's, so
    one vtable's. The name's 'this' for the function's own (`mov esi, ecx`
    with ECX as it came), if nothing calls the function but by a vtable."""
    i, e = bisect.bisect_left(order, at), at + extent(at)
    writes, src, calls, ecx = {}, {}, {}, True
    while i < len(order) and order[i] < e:
        x = lines[order[i]].split('#')[0].split('<')[0].strip()
        m = re.search(r'%(e?(?:bx|bp|si|di)|b[lh])$', x)
        if m and not x.startswith(('cmp', 'test', 'push', 'pop')):
            r = {'b': 'ebx', 's': 'esi', 'd': 'edi'}.get(m[1].replace('e', '')[0]) if 'bp' not in m[1] else 'ebp'
            writes[r] = writes.get(r, 0) + 1
            y = re.match(r'movl\s+%ecx, %(e..)$', x)
            src[r] = 'this' if y and ecx else r
        if x.startswith(('xchg', 'cmpxchg', 'stos', 'movs', 'rep', 'lods', 'scas', 'cmps')):
            for r in ('ebx', 'ebp', 'esi', 'edi'):
                writes[r] = writes.get(r, 0) + 2
        if x.startswith('call') or re.search(r'%(ecx|cx|cl|ch)$', x) and not x.startswith(('cmp', 'test', 'push')):
            ecx = False
        if x.startswith('call'):
            calls[order[i]] = virtual(order[i])
        i += 1
    here = int(fn[at][5]) == 0 and any(at in t[0] for t in TABLES)
    out = {}
    for a, k in calls.items():
        if k is not None and writes.get(k[1]) == 1:
            out[a] = (k[0], ('this', at) if src[k[1]] == 'this' and here else k[1])
    return out


def a_class(assign, objects):
    """Whether, for each object, a vtable has methods popping what `assign`
    says at every offset called. (0x6F153A00: a getter given its own argument
    and the next one's, the second's address a word off, passed the self-test.)"""
    want = {}
    for a, p in assign.items():
        if a in objects:
            off, name = objects[a]
            want.setdefault(name, []).append((off // 4, p))
    return all(any((not isinstance(name, tuple) or name[1] in fs) and all(i < len(ps) and ps[i] in (p, None) for i, p in w) for fs, ps in TABLES) for name, w in want.items())


def may_pop(a, words):
    """What the method called at a may pop of the words pushed."""
    global VTABLES
    if VTABLES is None:
        VTABLES = vtables()
    v = virtual(a)
    off = v[0] if v else None
    all_ = [4 * n for n in range(words, -1, -1)]
    s = VTABLES.get(off) if off is not None else None
    if s is None or None in s:
        return all_
    return [p for p in all_ if p in s]


def read_back(ops):
    """Whether a `LoadLocal` reads a word `mov [esp+k], esp` stored, not
    one stored there since, but into a register nothing reads after it (a
    `pop ecx` before the `ret`)."""
    from_ = [j for j, o in enumerate(ops) if o[0] == 'StoreLocal' and o[2] == 4 and j and ops[j - 1][0] == 'Local' and ops[j - 1][1] == 4]
    for j in from_:
        slot, seen, work = ops[j][1], set(), [j + 1]
        while work:
            i = work.pop()
            if i in seen or i >= len(ops):
                continue
            seen.add(i)
            o = ops[i]
            if o[0] in ('StoreLocal', 'StoreLocalImm') and o[1] == slot:
                continue
            if o[0] == 'LoadLocal' and o[2] == slot and not (i + 1 < len(ops) and ops[i + 1][0] in ('Ret', 'RetN')):
                return True
            if o[0] in ('Ret', 'RetN', 'Tail', 'TailReg', 'TailGlobal', 'TailImport'):
                continue
            if o[0] == 'Switch':
                work.extend(range(i + 1, i + 1 + o[2]))
                continue
            work.extend(o[1:][-1:] if o[0] == 'Jmp' else [i + 1, o[-1]] if o[0] == 'Jcc' else [i + 1])
    return False


def solve(at, nargs):
    """A function whose methods' words no try balanced: every way its
    methods may pop (`may_pop`) tried; taken if one alone decodes, whatever
    the other choices (a push kept or an argument). The stack balances
    then in no other way, so it isn't a guess (one of several is:
    0x6F061AA0's vtable+0xEC, hog.w3g faulted)."""
    global ASSIGN, PUSH_LOCAL, BODY_ARGS, LATER_ALL
    keep = (ASSIGN, PUSH_LOCAL, BODY_ARGS, LATER_ALL)
    found, n = {}, 0
    objects = one_object(at)
    outer = set(LEAVE)
    LEAVE.clear()
    try:
        for LATER_ALL, PUSH_LOCAL, BODY_ARGS in [(x, p, a) for x in (False, True) for p, a in ((False, False), (True, False), (False, True), (True, True))]:
            if LATER_ALL and found:
                break
            work = [{}]
            while work:
                ASSIGN = work.pop()
                n += 1
                if n > SOLVE_MOST:
                    raise No('too many ways its methods may pop')
                REACH.pop(at, None)
                try:
                    ops, ex = decode(at, nargs, extent(at))
                except Choice as c:
                    a = ASSIGN
                    work.extend(x for x in ({**a, c.at: p} for p in may_pop(c.at, c.words)) if a_class(x, objects))
                    continue
                except No:
                    continue
                if read_back(ops) or not a_class(POPPED, objects):
                    continue
                key = tuple(sorted(ASSIGN.items()))
                if key not in found:
                    found[key] = (ops, ex, REACH.get(at))
                if len(found) > 1:
                    raise No('its methods may pop in several ways')
        if not found:
            raise No('no way its methods may pop')
        (ops, ex, reach), = found.values()
        if reach is None:
            REACH.pop(at, None)
        else:
            REACH[at] = reach
        if ex[1] is None:
            raise No('no way its methods may pop')
        return ops, ex[1]
    finally:
        ASSIGN, PUSH_LOCAL, BODY_ARGS, LATER_ALL = keep
        LEAVE.clear()
        LEAVE.update(outer)


def ways(at, nargs):
    """Every way the methods the function calls may pop with which it
    decodes and its objects have vtables, those reading back a stack address
    too (0x6F407570: the true one, refused for it, and a wrong one, taken: a
    map with a destructable that blocks sight crashed). [{call: bytes}]; None:
    too many to try."""
    global ASSIGN, PUSH_LOCAL, BODY_ARGS, LATER_ALL
    keep = (ASSIGN, PUSH_LOCAL, BODY_ARGS, LATER_ALL)
    found, n = [], 0
    objects = one_object(at)
    outer, reach = set(LEAVE), REACH.get(at)
    LEAVE.clear()
    try:
        for LATER_ALL, PUSH_LOCAL, BODY_ARGS in [(x, p, a) for x in (False, True) for p, a in ((False, False), (True, False), (False, True), (True, True))]:
            work = [{}]
            while work:
                ASSIGN = work.pop()
                n += 1
                if n > SOLVE_MOST:
                    return None
                try:
                    decode(at, nargs, extent(at))
                except Choice as c:
                    a = ASSIGN
                    work.extend(x for x in ({**a, c.at: p} for p in may_pop(c.at, c.words)) if a_class(x, objects))
                    continue
                except (No, IndexError, struct.error, KeyError, TypeError):
                    continue
                if a_class(POPPED, objects) and ASSIGN not in found:
                    found.append(dict(ASSIGN))
        return found
    finally:
        ASSIGN, PUSH_LOCAL, BODY_ARGS, LATER_ALL = keep
        LEAVE.clear()
        LEAVE.update(outer)
        REACH.pop(at, None)
        if reach is not None:
            REACH[at] = reach


def site(at, nargs):
    """Every try (`decode_site`); all failed, again with LATER_ALL; then
    the ways its methods may pop (`solve`)."""
    try:
        return site_as(at, nargs)
    except No as e:
        if at in STACK or ASSIGN is not None:
            raise
        try:
            return solve(at, nargs)
        except No as e2:
            raise e2 if e2.args and 'several' in str(e2.args[0]) else e


def site_as(at, nargs):
    """Every try (`decode_site`); all failed, again with LATER_ALL."""
    global LATER_ALL, ARGS_ROOM
    keep = LATER_ALL, ARGS_ROOM
    try:
        LATER_ALL = ARGS_ROOM = False
        try:
            return decode_site(at, nargs)
        except No as e:
            for LATER_ALL, ARGS_ROOM in ((True, False), (False, True), (True, True)):
                try:
                    return decode_site(at, nargs)
                except No:
                    pass
            raise e
    finally:
        LATER_ALL, ARGS_ROOM = keep


def decode_site(at, nargs):
    if at in STACK:
        raise No('moves its caller\'s stack')
    # A push of eax/ecx/edx first: an argument; if that won't do, the
    # locals' word.
    # A push of EBX/EBP/ESI/EDI not yet written: a kept register; if that
    # won't do, after a call or a jump an argument (`push edi; push ebx;
    # call f`).
    # A method's pushes: its own (stdcall); if that won't do, passed and
    # left for a later call.
    global PUSH_LOCAL, BODY_ARGS, REG_KEEP, USE_FEWEST, FLIP
    keep = (PUSH_LOCAL, BODY_ARGS, REG_KEEP)
    first = None
    outer = set(LEAVE)  # a caller's own, `noargs` deciding this one in it
    LEAVE.clear()
    plain = [(p, a, r, u) for u in (False, True) for r in (False, True) for p, a in ((False, False), (True, False), (False, True), (True, True))]
    CHOICES.clear()
    FLIP = set()

    def all_tries():
        # Each try as it is; then, every one failed, each kept register's
        # push decided the other way (one at a time, the first 8 seen);
        # then two at once (of the first 6). A method call's words are
        # never decided so: a method taking words a later call takes
        # decodes as well and selftest can't tell (it doesn't see what the
        # callee pops; 0x6F061AA0's vtable+0xEC left its word for +0x300,
        # taken, hog.w3g faulted).
        yield from plain
        for c in list(CHOICES)[:8]:
            FLIP.clear()
            FLIP.add(c)
            yield from plain
        first = list(CHOICES)[:6]
        for i, c in enumerate(first):
            for d in first[i + 1:]:
                FLIP.clear()
                FLIP.update((c, d))
                yield from plain
    tries = all_tries()
    try:
        for PUSH_LOCAL, BODY_ARGS, REG_KEEP, USE_FEWEST in tries:
            REACH.pop(at, None)
            try:
                try:
                    while True:
                        try:
                            for t in [t for t in TOOK if t[0] == at]:
                                del TOOK[t]
                            ops, ex = decode(at, nargs, extent(at))
                            if any(n > (fewest(t, a) if fewest(t, a) is not None else n) for t, calls in TOOK.items() if t[0] == at for a, n in calls.items()):
                                raise No('a method given different words')
                            if VTABLES is not None and not a_class(POPPED, one_object(at)):
                                # (The check can't see it: its stand-ins pop
                                # what ours says.)
                                raise No('a method popping as no vtable of its object says')
                            break
                        except Leave as e:
                            # Known by the later call's pops, not tried:
                            # kept for the other tries too.
                            if e.at in LEAVE:
                                raise No('call pops more than pushed')
                            LEAVE.add(e.at)
                except No as e:
                    # A jump into the code after it (another function's
                    # start the inventory gives, the tail they share): on
                    # to the padding.
                    if e.args != ('runs past its end',) or extent_far(at) == extent(at):
                        raise
                    ops, ex = decode(at, nargs, extent_far(at))
                    if VTABLES is not None and not a_class(POPPED, one_object(at)):
                        raise No('a method popping as no vtable of its object says')
                break
            except No as e:
                if first is None or (e.args and isinstance(e.args[0], int) and not (first.args and isinstance(first.args[0], int) and first.args[0] >= e.args[0])):
                    first = e
        else:
            raise first
    finally:
        PUSH_LOCAL, BODY_ARGS, REG_KEEP = keep
        USE_FEWEST = False
        FLIP = set()
        LEAVE.clear()
        LEAVE.update(outer)
    # A local given the pushed words' address (`mov [esp+k], esp`): for the
    # unwinding's code; read back by the function itself, it's a pointer
    # into the stack its later calls reuse (to the check, their leavings).
    if read_back(ops):
        raise No('a stack address read back')
    if ARGS_ROOM and any(o[0] == 'Drop' for o in ops) and any(o[0] == 'Call' and o[2] & KEEP for o in ops):
        # Words made by `sub esp` a call was given and left, dropped at the
        # end: the locals after all (0x6F525F90, a method's words not known).
        raise No('the locals taken for arguments')
    if ex[1] is None:
        if ALL:
            # Its exits all tail jumps through pointers: what it pops is
            # theirs; the stand-in jumps there as the original does
            # (`TAIL_ONLY`: the emulator's thunk, ESP as it came).
            return ops, TAIL_ONLY
        return ops, 0  # a native's: cdecl
    return ops, ex[1]


def sure(at, nargs, ops):
    """The methods' pops of `ops` told: none, or one way alone (`ways`). A
    function that decodes in several is left the original's (one in 80; no
    run reached them whole, or `METHOD_POPS` would say)."""
    if not any(o[0] in ('CallReg', 'CallMem') for o in ops):
        return True
    w = ways(at, nargs)
    return w is not None and len(w) == 1


def clean(r):
    """The contract: its tail jumps (EXIT) ours, callers reading what it
    leaves as it came (REGISTER) or wrote (READ) ours too (`exact`); not
    ENTRY (a jump into the bytes ours's switch overwrites).
    """
    return 'ENTRY' not in r[17].split(',')


def exact(at):
    """A function its callers read ECX, EDX or EAX of as it wrote them
    (READ), or as it left them with a tail jump out (EXIT and REGISTER:
    the inventory's contract stops there, its tail's may write them): ours
    leaves each as the original does (`REGS`), the others' thunk puts the
    caller's ECX back.
    """
    k = set(fn[at][17].split(',')) if at in fn else set()
    return 'READ' in k or {'EXIT', 'REGISTER'} <= k


def fmt(o):
    return o[0] + ('(' + ', '.join(f'0x{x & 0xFFFFFFFF:X}' for x in o[1:]) + ')' if len(o) > 1 else '')


def words(ops, pop, at):
    n = [REACH.get(at, 0)]
    n += [o[2] + 1 for o in ops if o[0] in ('Arg', 'ArgAddr')]
    n += [o[1] + 1 for o in ops if o[0] in ('StoreArg', 'StoreArgImm')]
    n += [o[3] + 1 for o in ops if o[0] in ('Cmp', 'Test', 'CmpB', 'TestB', 'PushVal') and o[1] == 5]
    n += [o[4] + 1 for o in ops if o[0] in ('Load', 'SetLow', 'SetHigh') and o[2] == 5]
    n += [o[6] + 1 for o in ops if o[0] in ('Cmp', 'Test', 'CmpB', 'TestB') and o[4] == 5]
    n += [o[5] + 1 for o in ops if o[0] == 'Alu' and o[3] == 5]
    n += [o[2] // 4 if o[2] and o[2] != TAIL_ONLY else 8 for o in ops if o[0] == 'Tail']
    if pop == TAIL_ONLY:
        pop = 0
    # x87's memory operands: the words a double or a quad takes too.
    sz = lambda c: max(1, (c & 0xFF) // 4)
    n += [o[4] + sz(o[5]) for o in ops if o[0] == 'FArith' and o[2] == 5]
    n += [o[3] + sz(o[4]) for o in ops if o[0] in ('FLd', 'FILd', 'FSt', 'FISt', 'FCom') and o[1] == 5]
    n += [o[3] + 1 for o in ops if o[0] in ('FLdcw', 'FStcw') and o[1] == 5]
    return max(n + [pop // 4, 0])


# Sites the check compared on no input (each one's ours faulting, or its
# loop not ending, on every input): not put in, never checked
# (`native_calls_unchecked.txt`, from the selftest's debug log).
UNCHECKED = set()
_u = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'native_calls_unchecked.txt')
# (`--unchecked`: put in all the same, to list them anew.)
if os.path.exists(_u) and '--unchecked' not in sys.argv:
    UNCHECKED = {int(x, 16) for x in open(_u).read().split() if not x.startswith('#')}
    # But those the live check compared (`native_calls_live.txt`, from
    # WC3RUN_LIVE's log: ours against the original on the game's own
    # calls): put in.
    _v = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'native_calls_live.txt')
    if os.path.exists(_v):
        UNCHECKED -= {int(l.split()[0], 16) for l in open(_v) if l.strip() and not l.startswith('#')}

# What a method's call pops where the original's run showed what it
# reaches (`native_calls_methods.txt`, from WC3RUN_CALLS): every callee
# seen there popping the same (a virtual call's overrides alike).
METHOD_POPS = {}
_m = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'native_calls_methods.txt')
if os.path.exists(_m):
    _seen = {}
    for _l in open(_m):
        if _l.startswith('#') or not _l.strip():
            continue
        _s, _t = (int(x, 16) for x in _l.split())
        _seen.setdefault(_s, set()).add(pops(_t))
    METHOD_POPS = {_s: next(iter(_p)) for _s, _p in _seen.items() if len(_p) == 1 and None not in _p}

# Addresses wc3-run's other hooks patch or read (`const X: u32 =
# 0x6F...` in their modules: view, glyphs, sounds, stages, typing,
# features, drawers, the JASS VM's; a probe's as `(u32, bytes)`): a function holding one is left as it is (a
# switch over its first bytes, even off, is what they'd find there, and
# ours on skips a hook in its body: 0x6F5A3EF0, the main menu shown, once
# hid `load_save`'s, and `-loadfile` of a save stopped at the menu).
_root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HOOKED = set()
for _m in ('game/view.rs', 'game/glyphs.rs', 'game/sounds.rs', 'game/stages.rs', 'game/typing.rs', 'game/features.rs', 'game/drawers.rs', 'jass/game.rs'):
    _f = os.path.join(_root, 'src', _m)
    if os.path.exists(_f):
        _t = '\n'.join(x.split('//')[0] for x in open(_f).read().split('\n'))
        for _n, _a in re.findall(r'const ([A-Z0-9_]+): (?:u32 = |\(u32, [^=]*= \()(0x6F[0-9A-Fa-f_]+)[;,]', _t):
            # One only called (`hook::call_fast(cpu, X, ...)`) isn't patched
            # or read: ours is called as well.
            if len(re.findall(rf'\b{_n}\b', _t)) - 1 != len(re.findall(rf'hook::call_\w+\([^,()]*, {_n},', _t)) or f'pub const {_n}:' in _t:
                HOOKED.add(int(_a.replace('_', ''), 16))


def hooked(at):
    return any(at <= h < at + extent(at) for h in HOOKED)


VTABLES = vtables()
out = []
if ALL:
    def some(ats):
        part = []
        for at in ats:
            try:
                ops, pop = site(at, 16)
            except (No, IndexError, struct.error, KeyError, TypeError):
                continue
            if not sure(at, 16, ops):
                continue
            part.append((at, fn[at][14], words(ops, pop, at), pop, ops))
        return part
    todo = [at for at, r in sorted(fn.items()) if not (at in sigs or at in UNCHECKED or not clean(r) or r[14] == 'Unwind_Funclet' or hooked(at))]
    # --only=<file>: only the functions listed there (the rest taken from
    # the sites file as they are: a new instruction's a few functions).
    only = [a.split('=', 1)[1] for a in sys.argv[2:] if a.startswith('--only=')]
    if only:
        want = {int(x.split()[0], 16) for x in open(only[0]) if x.strip()}
        todo = [at for at in todo if at in want]
    # --why=<file>: of the functions listed there, what keeps each the
    # original's; no sites written.
    why = [a.split('=', 1)[1] for a in sys.argv[2:] if a.startswith('--why=')]
    if why:
        for at in (int(x.split()[0], 16) for x in open(why[0]) if x.strip()):
            r = fn.get(at)
            if r is None: said = 'not in the listing'
            elif not clean(r): said = f'contract {r[17]}'
            elif hooked(at): said = 'names an address our hooks take'
            else:
                try:
                    site(at, 16)
                    said = 'compared on no input' if at in UNCHECKED else 'decodes' if sure(at, 16, site(at, 16)[0]) else 'its methods may pop in several ways'
                except (No, IndexError, struct.error, KeyError, TypeError) as e:
                    said = f'{type(e).__name__}: {e}'
                    for (k, line, what), n in sorted(STOPS.get(at, {}).items(), key=lambda x: -x[1])[:8]:
                        said += f'\t{k:08x} line {line} {what} x{n}'
            print(f"{at:08x}\t{r[1] if r else ''}\t{r[14] if r else ''}\t{said}", flush=True)
        sys.exit()
    # --ways: of each function decoded with methods' calls nothing says the
    # pops of, the ways they may pop (`ways`); no sites written.
    if '--ways' in sys.argv:
        def count(ats):
            said = []
            for at in ats:
                try:
                    ops, pop = site(at, 16)
                except (No, IndexError, struct.error, KeyError, TypeError):
                    continue
                if sure(at, 16, ops):
                    continue
                w = ways(at, 16)
                said.append(f"{at:08x}\t{'many' if w is None else len(w)}\t{w[:6] if w else ''}")
            return said
        with multiprocessing.get_context('fork').Pool(max(1, (os.cpu_count() or 2) - 2), maxtasksperchild=8) as pool:
            for said in pool.imap_unordered(count, [todo[i:i + 100] for i in range(0, len(todo), 100)], 1):
                for l in said:
                    print(l, flush=True)
        sys.exit()
    # In processes, each piece's a new one (what a piece keeps, NOARGS and
    # the like, never depends on which came before it).
    step_ = 20 if only else 500
    with multiprocessing.get_context('fork').Pool(max(1, (os.cpu_count() or 2) - 2), maxtasksperchild=1) as pool:
        for part in pool.imap(some, [todo[i:i + step_] for i in range(0, len(todo), step_)], 1):
            out += part
else:
    for at, (name, sig) in sorted(sigs.items()):
        r = fn.get(at)
        if r is None or at in UNCHECKED or not clean(r) or hooked(at):
            continue
        try:
            ops, pop = site(at, argc(sig))
        except (No, IndexError, struct.error, KeyError, TypeError):
            continue
        if not sure(at, argc(sig), ops):
            continue
        # cdecl: none popped but a tail call's; a call at least.
        if pop != 0 and not any(o[0] == 'Tail' for o in ops):
            continue
        if not any(o[0] in ('Call', 'Tail', 'CallReg', 'CallMem') for o in ops):
            continue
        out.append((at, name, argc(sig), pop, ops))
if ALL:
    print("//! The functions of `native_calls.rs`'s ops that aren't natives:")
    print("//! (address, its stack words, the bytes it pops, the ops), read from")
    print("//! the DLL's code by `tools/native_calls.py <game.dll> asm=<listing>")
    print("//! --all`.")
else:
    print("//! The natives of `native_calls.rs`: (address, its argument count, the")
    print("//! bytes it pops (a tail call's), the ops), read from the DLL's code by")
    print("//! `tools/native_calls.py <game.dll> asm=<listing>`.")
print()
print("use super::native_calls::Op::{self, *};")
print()
print("pub const SITES: &[(u32, u32, u16, &[Op])] = &[")
for at, name, nargs, pop, ops in out:
    if not ALL:
        print(f"    // {name}")
    print(f"    (0x{at:08X}, {nargs}, {pop}, &[{', '.join(fmt(o) for o in ops)}]),")
print("];")
print()
print("/// Those leaving ECX as the original does, not the caller's (their callers")
print("/// read it, or their tail's callee may write it).")
print(f"pub const REGS: &[u32] = &[{', '.join(f'0x{at:08X}' for at, *_ in out if exact(at))}];")
print(len(out), sum(exact(at) for at, *_ in out), file=sys.stderr)
