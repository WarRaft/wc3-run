#!/usr/bin/env python3
"""The map's objects (map/war3map.w3a, .w3t, .w3u): with Reforged's fields
`iequ`, `itag`, `inv6` and its ability `AInx`, that 1.26a's editor hasn't."""
import struct
from pathlib import Path

HERE = Path(__file__).parent / "map"


def write(name, customs, levels=False):
    b = struct.pack("<III", 2, 0, len(customs))
    for new, base, fields in customs:
        b += base.encode() + new.encode() + struct.pack("<I", len(fields))
        for field, value in fields:
            text = isinstance(value, str)
            b += field[:4].encode() + struct.pack("<I", 3 if text else 0)
            if levels:
                b += struct.pack("<II", 1, field[4:] and int(field[4:]) or 0)
            b += value.encode() + b"\0" if text else struct.pack("<i", value)
            b += new.encode()
    (HERE / name).write_bytes(b)


write("war3map.w3a", [("A000", "AInx", [("inv6" + "6", 4)]), ("A001", "AInx", [("anam", "Sack")])], levels=True)
write("war3map.w3t", [
    ("I000", "rag1", [("iequ", "Boots")]),
    ("I001", "rde1", [("iequ", "Ring"), ("itag", "Shop")]),
    ("I002", "rde2", [("iequ", "Ring")]),
    ("I003", "rde3", [("iequ", "Ring"), ("itag", "Quest Reward")]),
    ("I004", "ratc", [("iequ", "Primary"), ("itag", "Shop")]),
    ("I005", "phea", []),
    ("I006", "rag1", [("iequ", "Trinket"), ("idrp", 1)]),
    ("I007", "pinv", [("iequ", "Chest")]),
    ("I008", "wneg", [("iequ", "Offhand")]),
])
write("war3map.w3u", [
    ("H000", "Hpal", [("uabi", "AInv,A000,AEqu")]),
    ("H001", "Edem", [("uabi", "AInv,A000,AEqu")]),
    ("h002", "hfoo", [("uabi", "A000,AEqu")]),
])
