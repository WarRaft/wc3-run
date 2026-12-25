#!/usr/bin/env python3
"""What ours still use of Storm.dll's file, as Rust: src/game/storm_image.rs.

  tools/storm_image.py <Storm.dll 1.26a> [src/game/storm_image.rs]

With it Storm.dll's file isn't read (`game/sstart.rs`). Its .data
is taken whole; of its .rdata, what src/game's constants name (0x1504_1000
on): an import's slot, a string (to its 0), or what TABLES says is there.
Run it again after a new constant of Storm's (`cargo test storm_image` says
so).
"""
import glob
import os
import re
import struct
import sys

BASE = 0x15000000
RDATA, DATA = 0x15041000, 0x15049000

# Not strings: how many words, and whether they point at strings (each
# taken too).
TABLES = {
    0x15041BA4: (172, False),  # SBigIsPrime's primes, 2 first
    0x15041F90: (3, True),  # SCmd's messages
    0x150432E8: (16, True),  # SErr's texts
    0x15043630: (64, False),  # the strong signature's modulus
    0x15043730: (1, False),  # its exponent
    0x15043734: (1, True),  # the weak one's key: its resource's name
    0x15043738: (1, False),  # what SFileAuthenticateArchive gives for it
    0x150438F8: (4, False),  # vtables: SFile's table, SRgn's, SReg's
    0x15043E6C: (4, False),
    0x15044758: (4, False),
    0x15043E38: (1, False),  # SRgn's bounds
    0x15043E64: (1, False),
    0x15043EB8: (16, False),  # SStrHash's table
    0x15043EF8: (32, False),  # SStrHash64's
    0x15043F88: (2, False),  # doubles: 10, 2^32, 0.5
    0x15043F90: (2, False),
    0x15043F98: (2, False),
}
# In src/game, but not a place of what's in the file: the Huffman weights
# past the nine types there are (bad data only).
NOT = {0x15042140}


def main():
    dll = open(sys.argv[1], "rb").read()
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
    out = sys.argv[2] if len(sys.argv) > 2 else os.path.join(root, "src/game/storm_image.rs")
    pe = struct.unpack_from("<I", dll, 0x3C)[0]
    u16 = lambda at: struct.unpack_from("<H", dll, at)[0]
    u32 = lambda at: struct.unpack_from("<I", dll, at)[0]
    if u32(pe + 52) != BASE or u32(pe + 80) != 0x61000:
        sys.exit("not 1.26a's Storm.dll")
    sections = []
    for i in range(u16(pe + 6)):
        s = pe + 24 + u16(pe + 20) + 40 * i
        size, va, raw_size, raw = struct.unpack_from("<IIII", dll, s + 8)
        sections.append((dll[s:s + 8].rstrip(b"\0").decode(), va, size, raw_size, raw))

    def at(a):
        for _, va, size, raw_size, raw in sections:
            if va <= a - BASE < va + raw_size:
                return raw + a - BASE - va
        return None

    def string(a):
        p = at(a)
        return dll[p:dll.index(b"\0", p) + 1]

    ordinals = []
    e = at(BASE + u32(pe + 0x78))
    for i in range(u32(e + 20)):
        f = u32(at(BASE + u32(e + 28)) + 4 * i)
        if f:
            ordinals.append((u32(e + 16) + i, f + BASE))

    imports = {}
    d = at(BASE + u32(pe + 0x80))
    while u32(d + 12):
        name = string(BASE + u32(d + 12))[:-1].decode()
        look, slot = at(BASE + u32(d)), BASE + u32(d + 16)
        while u32(look):
            v = u32(look)
            imports[slot] = (name, f"#{v & 0xFFFF}" if v >> 31 else string(BASE + v + 2)[:-1].decode())
            look, slot = look + 4, slot + 4
        d += 20

    used = set()
    for f in glob.glob(os.path.join(root, "src/**/*.rs"), recursive=True):
        if f.endswith("storm_image.rs"):
            continue
        for line in open(f):
            for m in re.finditer(r"0x(150[45]_?[0-9A-Fa-f]{4})\b", line.split("//")[0]):
                used.add(int(m[1].replace("_", ""), 16))
    used = {a for a in used if RDATA <= a < DATA} - NOT

    slots, parts = [], {}
    for a in sorted(used):
        if any(t < a < t + 4 * n for t, (n, _) in TABLES.items()):
            continue
        if a in imports:
            slots.append((a, *imports[a]))
        elif a in TABLES:
            n, points = TABLES[a]
            b = dll[at(a):at(a) + 4 * n]
            parts[a] = b
            if points:
                for p in struct.unpack(f"<{n}I", b):
                    parts[p] = string(p)
        else:
            s = string(a)
            if not all(c in b"\t\n\r\x1a" or 32 <= c < 127 for c in s[:-1]):
                sys.exit(f"{a:#x}: neither a string nor in TABLES: {dll[at(a):at(a) + 16].hex()}")
            parts[a] = s

    # .data as the file has it, where it isn't 0 (runs of words that aren't,
    # two 0 between them at most).
    words = [u32(at(DATA) + k) for k in range(0, sections[2][3], 4)]
    k = 0
    while k < len(words):
        if words[k] == 0:
            k += 1
            continue
        end = k + 1
        while any(words[end:end + 3]):
            end += next(i for i, w in enumerate(words[end:end + 3]) if w) + 1
        parts[DATA + 4 * k] = dll[at(DATA) + 4 * k:at(DATA) + 4 * end]
        k = end

    # The weak signature's key: a resource of type 256 by its name.
    want = string(u32(at(0x15043734)))[:-1].decode()
    root_ = at(BASE + u32(pe + 0x88))
    key = None

    def walk(o, path):
        nonlocal key
        for i in range(u16(root_ + o + 12) + u16(root_ + o + 14)):
            n, to = u32(root_ + o + 16 + 8 * i), u32(root_ + o + 20 + 8 * i)
            if n >> 31:
                s = root_ + (n & 0x7FFFFFFF)
                n = dll[s + 2:s + 2 + 2 * u16(s)].decode("utf-16le")
            if to >> 31:
                walk(to & 0x7FFFFFFF, path + [n])
            elif path[:2] == [256, want]:
                p = at(BASE + u32(root_ + to))
                key = dll[p:p + u32(root_ + to + 4)]

    walk(0, [])

    # A part inside another one (a string's end) isn't said twice.
    kept, end = [], 0
    for a in sorted(parts):
        if a + len(parts[a]) <= end:
            continue
        if a < end:
            sys.exit(f"{a:#x}: runs over the one before")
        kept.append((a, parts[a]))
        end = a + len(parts[a])

    h = lambda a: f"0x{a >> 16:04X}_{a & 0xFFFF:04X}"

    def lit(b):
        if b and b[-1] == 0 and all(c in b"\t\n\r\x1a" or 32 <= c < 127 for c in b[:-1]):
            esc = {9: "\\t", 10: "\\n", 13: "\\r", 34: '\\"', 92: "\\\\", 26: "\\x1a"}
            return 'b"' + "".join(esc.get(c, chr(c)) for c in b[:-1]) + '\\0"'
        return 'b"' + "".join(f"\\x{c:02x}" for c in b) + '"'

    rows = lambda items: "".join(f"    {i}\n" for i in items)
    text = f"""//! What ours use of Storm.dll's file (1.26a): its exports' places, the
//! imports they call through, its strings and tables, its data as it
//! starts, the weak signature's key. Made by `tools/storm_image.py`;
//! mapped by `sstart::image` in place of the file.

/// (ordinal, address).
pub const EXPORTS: &[(u16, u32)] = &[
{rows(f"({o}, {h(a)})," for o, a in ordinals)}];

/// (slot, DLL, function).
pub const IMPORTS: &[(u32, &str, &str)] = &[
{rows(f'({h(a)}, "{m.lower()}", "{n}"),' for a, m, n in slots)}];

/// (address, bytes).
pub const PARTS: &[(u32, &[u8])] = &[
{rows(f"({h(a)}, {lit(b)})," for a, b in kept)}];

/// The key's resource, of type 256 (a PUBLICKEYBLOB).
pub const KEY_NAME: &str = "{want}";
pub const KEY: &[u8] = {lit(key)};

/// (name, address, size) of the file's sections.
pub const SECTIONS: &[(&str, u32, u32)] = &[
{rows(f'("{n}", {h(BASE + va)}, {size:#x}),' for n, va, size, _, _ in sections)}];
"""
    open(out, "w").write(text)
    print(f"{len(ordinals)} exports, {len(slots)} imports of {len(imports)}, {len(kept)} parts, {sum(len(b) for _, b in kept)} bytes; key {want}, {len(key)} bytes")


main()
