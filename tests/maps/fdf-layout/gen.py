# src/names.j: every top-level frame of the FDF folder given (the game's
# in-game files extracted: UI/FrameDef/UI), for src/tests.j to make each of.
import re, sys, pathlib
# Those that need what a map hasn't (the game reads from null making them).
SKIP = set((pathlib.Path(__file__).parent / "skip.txt").read_text().split())
here = pathlib.Path(__file__).parent
out, seen = [], set()
for f in sorted(pathlib.Path(sys.argv[1]).rglob("*.fdf")):
    for m in re.finditer(r'^Frame\s+"(\w+)"\s+"([^"]+)"', f.read_text(errors="replace"), re.M):
        if m[2] not in seen and m[2] not in SKIP:
            seen.add(m[2])
            out.append((m[2], m[1].startswith("SIMPLE")))
lines = ["library FdfNames", "    globals", "        string array DefName", "        boolean array DefSimple", f"        constant integer DEFS = {len(out)}", "    endglobals"]
for at in range(0, len(out), 50):
    lines.append(f"    function FdfNames{at // 50} takes nothing returns nothing")
    for i, (n, s) in enumerate(out[at:at + 50], at):
        lines.append(f'        set DefName[{i}] = "{n}"')
        if s:
            lines.append(f"        set DefSimple[{i}] = true")
    lines.append("    endfunction")
lines.append("    function FdfNames takes nothing returns nothing")
lines += [f"        call FdfNames{i}()" for i in range((len(out) + 49) // 50)]
lines += ["    endfunction", "endlibrary", ""]
(here / "src/names.j").write_text("\n".join(lines))
