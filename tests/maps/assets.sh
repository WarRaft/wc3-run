#!/bin/sh
# A map's assets.bni (src/game/assets.rs): the map (tests/maps/assets) has
# the game's footman in its knight's texture, as a unit's model and an
# effect's, with its portrait, and an icon; nothing of it is in the map.
# The picture at 400 frames, to be looked at: two dark footmen, the game's
# own beside, the first's icon Jaina's. Nothing is downloaded: they're the
# game's files.
#   tests/maps/assets.sh <the game's folder> <picture.bmp>
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
export WC3RUN_SHOT=$2 WC3RUN_SHOT_FRAME=400 WC3RUN_BACKGROUND=1
rm -f "$2"
"$here/tests/maps/run-map.sh" "$game" "$here/tests/maps/assets/build/map.w3x" 'Logs\wc3run-assets.txt'
[ -f "$2" ] && echo "the picture: $2" || { echo "no picture"; exit 1; }
