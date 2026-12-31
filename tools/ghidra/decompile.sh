#!/bin/bash
# decompile.sh <game folder>/<dll> <addr>...: Ghidra's C of those functions.
# The DLL is imported and analysed once (a project per DLL in
# ~/Library/Caches/wc3-ghidra, Game.dll's names from symbols/*.ghidra.txt put in).
# GHIDRA (the unpacked release) and JAVA_HOME (a JDK 25) from the
# environment, else ~/Tools. WC3_GHIDRA: another folder of projects (two at
# work at once: a project opens once).
set -e
DLL=$1; shift
HERE=$(cd "$(dirname "$0")" && pwd)
GHIDRA=${GHIDRA:-$(ls -d ~/Tools/ghidra_*_PUBLIC | tail -1)}
export JAVA_HOME=${JAVA_HOME:-$(ls -d ~/Tools/jdk-*/Contents/Home | tail -1)}
NAME=$(basename "$DLL" | tr 'A-Z' 'a-z')
PROJ=${WC3_GHIDRA:-~/Library/Caches/wc3-ghidra}; mkdir -p "$PROJ"
H="$GHIDRA/support/analyzeHeadless"
if [ ! -d "$PROJ/$NAME.rep" ]; then
    SYMS=$(ls "$HERE"/../../symbols/${NAME%.dll}.dll-*.ghidra.txt 2>/dev/null | head -1)
    POST=(); [ -n "$SYMS" ] && POST=(-scriptPath "$HERE" -postScript ImportNames.java "$SYMS")
    "$H" "$PROJ" "$NAME" -import "$DLL" "${POST[@]}" >&2
fi
"$H" "$PROJ" "$NAME" -process -noanalysis -readOnly -scriptPath "$HERE" -postScript Decompile.java "$@" 2>&1 \
    | awk '/^INFO  Decompile.java> /{on=1; sub(/^INFO  Decompile.java> /,"")} /^(INFO|WARN|ERROR) /{if(!/Decompile.java>/)on=0} on' \
    | sed 's/ (GhidraScript) *$//; /^(GhidraScript) *$/d'
