"""The cache's key, and cargo's shim: setup.py <action> <project> <target>.

The key is the compiler and the dependencies locked (their checksums and
commits), not the whole Cargo.lock: a version of our own raised isn't a
new cache. The shim (`cargo` first on the PATH) keeps what `build` and
`test` say of the units they used, for prune.py.
"""
import hashlib, os, re, shutil, subprocess, sys

action, project, target = sys.argv[1:]
rustc = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout
# (Not in git: the dependencies' newest now.)
if not os.path.exists(os.path.join(project, "Cargo.lock")):
    subprocess.run(["cargo", "generate-lockfile"], cwd=project, check=True)
lock = open(os.path.join(project, "Cargo.lock"), encoding="utf-8").read()
locked = "\n".join(re.findall(r'^(?:checksum = .*|source = "git.*)$', lock, re.M))
sha = lambda s: hashlib.sha256(s.encode()).hexdigest()[:12]

temp = os.environ["RUNNER_TEMP"]
shims, used = os.path.join(temp, "cargo-shim"), os.path.join(temp, "cargo-used.jsonl")
os.makedirs(shims, exist_ok=True)
posix = lambda p: p.replace("\\", "/")
shim = os.path.join(shims, "cargo")
with open(shim, "w", newline="\n") as f:
    f.write(f'''#!/usr/bin/env bash
real="{posix(shutil.which("cargo"))}"
case "${{1:-}}" in
    build|test)
        sub=$1; shift
        set -o pipefail
        "$real" "$sub" --message-format json-render-diagnostics "$@" | python3 "{posix(action)}/units.py" "{posix(used)}" ;;
    *) exec "$real" "$@" ;;
esac
''')
os.chmod(shim, 0o755)


def say(file, *lines):
    with open(os.environ[file], "a", encoding="utf-8") as f:
        f.writelines(line + "\n" for line in lines)


say("GITHUB_OUTPUT", f"rustc={sha(rustc)}", f"lock={sha(locked)}")
say("GITHUB_PATH", shims)
say("GITHUB_ENV", "CARGO_INCREMENTAL=0", f"CARGO_CACHE_ACTION={posix(action)}", f"CARGO_CACHE_USED={posix(used)}",
    f"CARGO_CACHE_TARGET={posix(os.path.abspath(target))}", f"CARGO_CACHE_LOCK={posix(os.path.abspath(os.path.join(project, 'Cargo.lock')))}")
