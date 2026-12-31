#!/bin/sh
# Pictures of tests/maps/reforged-water's ways, one a second, into a folder:
#   tests/maps/reforged-water/shots.sh <the game's folder> <to> [<a wc3-run>]
# <view>-<way>.bmp: low, above, night, and deep, shallow (near, no shore: its
# waves move). The water is held, so that these are the same to the byte where
# a way changes nothing, which is checked, and in another build's pictures (the
# last argument). MAP=<file.w3x>: another map of the same steps.
# Then the save it made, with a look set, loaded: saved.bmp.
# Build the map first (wc3 build --project tests/maps/reforged-water).
game=$1 to=$2
here=$(cd "$(dirname "$0")/../../.." && pwd)
. "$here/tests/release.sh"
run=${3:-$(release_of "$here")/wc3-run}
map=${MAP:-$here/tests/maps/reforged-water/build/reforged-water.w3x}
ways="own defaults colour colour-off least70 least100 most40 most0 mirror0 mirror40 mirror100 environment0 glow50 glow100 edge0 edge100 mirror100-waves0 waves0 height0 height60 height100 all base-colour fog"
saves="$game/Save/Profile1/CustomSaves/reforged-water"
mkdir -p "$game/Maps/Test" "$to"
cp "$map" "$game/Maps/Test/reforged-water.w3x"
to=$(cd "$to" && pwd)
rm -f "$saves/reforged-water.w3z" "$to"/*.bmp
# <log> <-loadfile> <steps> <the last picture>
play() {
    WC3RUN_WATER_STILL=1 RUST_LOG=${RUST_LOG:-wc3_run=info} WC3RUN_SCRIPT="$3" "$run" "$game/War3.exe" -window -loadfile "$2" > "$to/$1.log" 2>&1 &
    pid=$!
    i=0
    while kill -0 $pid 2>/dev/null && [ $i -lt 150 ] && [ ! -f "$4" ]; do sleep 1; i=$((i + 1)); done
    sleep 1
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
}
script= at=3700
for view in low above night deep shallow; do
    of=$ways
    case $view in deep | shallow) of="own defaults colour-off height0" ;; esac
    for way in $of; do
        script="$script+${at}ms:shot $to/$view-$way.bmp;" at=$((at + 1000)) last=$to/$view-$way.bmp
    done
done
play water 'Maps\Test\reforged-water.w3x' "$script" "$last"
play saved 'Save\Profile1\CustomSaves\reforged-water\reforged-water.w3z' "+300ms:shot $to/saved.bmp" "$to/saved.bmp"
bad=0
[ -f "$to/saved.bmp" ] || { echo "no picture of the save"; bad=1; }
grep -ahE "ERROR|panicked" "$to/water.log" "$to/saved.log" && bad=1
for view in deep shallow; do
    for way in defaults colour-off height0; do
        cmp "$to/$view-own.bmp" "$to/$view-$way.bmp" && echo "$view, $way: the game's own to the byte" || bad=1
    done
done
exit $bad
