"""Before the cache is saved: only what this job's builds used is kept, so
it doesn't grow with every dependency updated. Our own crates (by path)
go too: checked out anew, they're built anew whatever is kept."""
import glob, json, os, re, shutil

UNIT = re.compile(r"[\\/]build[\\/][^\\/]+[\\/]([0-9a-f]{16})[\\/]")
used, ours = set(), set()
try:
    messages = open(os.environ["CARGO_CACHE_USED"], encoding="utf-8")
except FileNotFoundError:
    raise SystemExit("prune: cargo built nothing here; all kept")
for line in messages:
    m = json.loads(line)
    paths = m.get("filenames", []) + ([m["out_dir"] + "/"] if "out_dir" in m else [])
    units = {u for p in paths for u in UNIT.findall(p)}
    (ours if m.get("package_id", "").startswith("path+") else used).update(units)
if not used:
    raise SystemExit("prune: no unit known (cargo's build folder is laid out otherwise?); all kept")

target = os.environ["CARGO_CACHE_TARGET"]
kept = gone = 0
for unit in glob.glob(f"{target}/*/build/*/*") + glob.glob(f"{target}/*/*/build/*/*"):
    if not re.fullmatch("[0-9a-f]{16}", os.path.basename(unit)):
        continue
    if os.path.basename(unit) in used - ours:
        kept += 1
    else:
        shutil.rmtree(unit, ignore_errors=True)
        gone += 1

# Crates downloaded that Cargo.lock no longer names.
lock = open(os.environ["CARGO_CACHE_LOCK"], encoding="utf-8").read()
names = {f"{n}-{v}" for n, v in re.findall(r'name = "(.*)"\nversion = "(.*)"', lock)}
crates = 0
home = os.environ.get("CARGO_HOME") or os.path.expanduser("~/.cargo")
for path in glob.glob(f"{home}/registry/cache/*/*") + glob.glob(f"{home}/registry/src/*/*"):
    if os.path.basename(path).removesuffix(".crate") not in names:
        shutil.rmtree(path, ignore_errors=True) if os.path.isdir(path) else os.remove(path)
        crates += 1
print(f"prune: {kept} units kept, {gone} gone; {crates} crates gone")
