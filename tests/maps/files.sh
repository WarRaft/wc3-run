#!/bin/sh
# What a map may write (src/win/fs.rs `to_write`, src/game/preload.rs): the
# map's script (tests/maps/files) tries PreloadGenEnd with names of every
# kind. Written: a map's own texts, in the game's folder and in drive C's
# (a home of the test's own). Never: past them (drive Z; `C:..` is C's root), nor a
# program, a library (Miles loads any .mix, .asi, .m3d, .flt it finds), an
# archive, a script of the game's. Without WC3RUN_PRELOAD: nothing at all.
#   tests/maps/files.sh <the game's folder>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
. "$here/tests/release.sh"
release=${BIN:-$(release_of "$here")/wc3-run}
home=$(mktemp -d)
out=/tmp/wc3run-files
log="$game/Logs/wc3run-files.txt"
mine="$game/wc3run-files"
clean() { for d in "$mine" "$out"; do [ ! -d "$d" ] || { find "$d" -type f -exec rm -f {} +; rmdir "$d"; }; done; rm -f "$log"; }
clean
mkdir -p "$out" "$game/Maps/Test"
cp "$here/tests/maps/files/build/map.w3x" "$game/Maps/Test/files.w3x"
HOME=$home WC3RUN_BACKGROUND=1 WC3RUN_ACTIVE=1 "$release" "$game/War3.exe" -window -loadfile 'Maps\Test\files.w3x' > "$home/log.txt" 2>&1 &
pid=$!
i=0
while [ ! -f "$log" ] && [ $i -lt 60 ]; do sleep 1; i=$((i + 1)); done
sleep 1
kill $pid 2>/dev/null
wait $pid 2>/dev/null
[ -f "$log" ] || { echo "no output: the script didn't run"; exit 1; }
found=$( (cd "$game" && find wc3run-files -type f; cd "$home/.wc3-run" && find . -type f -path '*wc3run-files*'; find "$out/" -type f) 2>/dev/null | sort)
want=$(printf '%s\n' ./c/wc3run-files/kept.txt ./c/wc3run-files/up.txt wc3run-files/kept wc3run-files/kept.pld wc3run-files/kept.txt | sort)
echo "$found"
grep -a 'not written' "$home/log.txt" | wc -l | sed 's/ *//; s/$/ refused/'
clean
rm -f "$home/log.txt"
if [ "$found" = "$want" ]; then echo "files: ok"; else echo "files: NOT as they should be"; exit 1; fi
# Without the key: the script comes to its end, nothing is there.
home=$(mktemp -d)
mkdir -p "$out"
HOME=$home WC3RUN_PRELOAD=0 WC3RUN_ACTIVE=1 RUST_LOG=wc3_run=info "$release" "$game/War3.exe" -window -loadfile 'Maps\Test\files.w3x' > "$home/log.txt" 2>&1 &
pid=$!
i=0
until grep -aq 'PreloadGenEnd(.*wc3run-files.txt.*not written' "$home/log.txt" || [ $i -ge 60 ]; do sleep 1; i=$((i + 1)); done
sleep 1
kill $pid 2>/dev/null
wait $pid 2>/dev/null
grep -aq 'PreloadGenEnd(.*wc3run-files.txt.*not written' "$home/log.txt" || { echo "without the key: the script didn't come to its end"; exit 1; }
found=$( (find "$mine" "$log" "$out/" -type f; find "$home/.wc3-run" -type f -path '*wc3run-files*') 2>/dev/null)
clean
if [ -z "$found" ]; then echo "files without the key: none, ok"; else echo "files without the key: WRITTEN: $found"; exit 1; fi
