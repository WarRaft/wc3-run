#!/bin/sh
# Sounds and music in formats the game's own Miles couldn't play
# (tests/maps/sounds): FLAC, Ogg Vorbis, 24-bit 48 kHz stereo and float
# WAVs, made by afconvert (macOS) from a system sound into the project's
# audio root (not in git), then the map built (the editor's Build Map or
# wc3-mcp's project_build on tests/maps/sounds) and run.
#   tests/maps/sounds.sh <the game's folder> <a .ogg file>   # makes the audio
#   tests/maps/sounds.sh <the game's folder>                 # runs the build
game=$1
here=$(cd "$(dirname "$0")/../.." && pwd)
dir="$here/tests/maps/sounds/audio/Sound/Test"
if [ -n "$2" ]; then
    mkdir -p "$dir"
    src=/System/Library/Sounds/Glass.aiff
    afconvert -f flac -d flac "$src" "$dir/glass.flac"
    afconvert -f WAVE -d LEI24@48000 -c 2 "$src" "$dir/glass24.wav"
    afconvert -f WAVE -d LEF32 "$src" "$dir/glassfloat.wav"
    afconvert -f flac -d flac /System/Library/Sounds/Submarine.aiff "$dir/music.flac"
    cp "$2" "$dir/ring.ogg"
    echo "made in $dir: now build tests/maps/sounds"
    exit 0
fi
out=$("$here/tests/maps/run-map.sh" "$game" "$here/tests/maps/sounds/build/map.w3x" 'Logs\wc3run-sounds.txt')
echo "$out"
[ "$(echo "$out" | grep -c ' duration [1-9][0-9]* ')" = 6 ] && echo "sounds: all read" || { echo "sounds: NOT all read"; exit 1; }
