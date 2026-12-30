#!/usr/bin/env python3
"""The map's objects (map/war3map.w3a, .w3t, .w3u), written as those of
../reforged-equipment (its objects.py)."""
import importlib.util
import sys
from pathlib import Path

HERE = Path(__file__).parent
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("objects", HERE.parent / "reforged-equipment" / "objects.py")
made = importlib.util.module_from_spec(spec)
spec.loader.exec_module(made)
made.HERE = HERE / "map"

made.write("war3map.w3a", [("A000", "AInx", [("inv6" + "6", 14)]),
    # (Of ../reforged-bags-life: a backpack's, a hero's other shape and back.)
    ("A002", "AIni", [("inv6" + "6", 3)]), ("A004", "AEme", [("ahdu", 4.0)])], levels=True)
made.write("war3map.w3t", [
    ("I000", "bspd", [("iequ", "Boots")]),
    ("I001", "rde1", [("iequ", "Ring")]),
    ("I002", "rde2", [("iequ", "Ring")]),
    ("I003", "wneg", [("iequ", "Offhand")]),
    ("I004", "ratc", [("iequ", "Primary")]),
    ("I005", "phea", [("iequ", "Trinket")]),
    ("I009", "rag1", [("unam", "Backpack"), ("iabi", "A002")]),
])
made.write("war3map.w3u", [
    ("H000", "Hpal", [("uabi", "AInv,AHhb,A000,AEqu")]),
    ("H001", "Edem", [("uabi", "AInv,A000,AEqu")]),
    ("H003", "Hpal", [("uabi", "AInv,AEqu")]),
])
