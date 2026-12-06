#!/bin/bash
# functions.sh <game folder>/<dll> <addr>...: the function each address is in (<addr> <entry> <name>).
# The DLL is imported and analysed once (a project per DLL in
# ~/Library/Caches/wc3-ghidra, Game.dll's names from symbols/*.ghidra.txt put in).
# GHIDRA (the unpacked release) and JAVA_HOME (a JDK 25) from the
# environment, else ~/Tools.
set -e
DLL=$1; shift
HERE=$(cd "$(dirname "$0")" && pwd)
GHIDRA=${GHIDRA:-$(ls -d ~/Tools/ghidra_*_PUBLIC | tail -1)}
export JAVA_HOME=${JAVA_HOME:-$(ls -d ~/Tools/jdk-*/Contents/Home | tail -1)}
NAME=$(basename "$DLL" | tr 'A-Z' 'a-z')
PROJ=~/Library/Caches/wc3-ghidra; mkdir -p "$PROJ"
H="$GHIDRA/support/analyzeHeadless"
if [ ! -d "$PROJ/$NAME.rep" ]; then
    SYMS=$(ls "$HERE"/../../symbols/${NAME%.dll}.dll-*.ghidra.txt 2>/dev/null | head -1)
    POST=(); [ -n "$SYMS" ] && POST=(-scriptPath "$HERE" -postScript ImportNames.java "$SYMS")
    "$H" "$PROJ" "$NAME" -import "$DLL" "${POST[@]}" >&2
fi
"$H" "$PROJ" "$NAME" -process -noanalysis -readOnly -scriptPath "$HERE" -postScript FunctionsOf.java "$@" 2>&1 \
    | awk '/^INFO  FunctionsOf.java> /{on=1; sub(/^INFO  FunctionsOf.java> /,"")} /^(INFO|WARN|ERROR) /{if(!/FunctionsOf.java>/)on=0} on' \
    | sed 's/ (GhidraScript) *$//; /^(GhidraScript) *$/d'
