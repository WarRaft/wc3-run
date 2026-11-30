#!/bin/sh
# cl.exe 14.00.50727.42 (Visual C++ 2005, Game.dll's) under Wine:
#   matching/cl.sh <flags...> <file.cpp>   → the .obj beside it
W="/Applications/Wine Devel.app/Contents/Resources/wine/bin/wine"
M=${MSVC8:-/Volumes/TrascendSSD/Work/tools/msvc8.0}
export WINEPREFIX=${WINEPREFIX:-$HOME/.wine-msvc8} WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml="
export INCLUDE="Z:$M/include;Z:$M/PlatformSDK/include" PATH="$M/bin:$PATH"
"$W" "$M/bin/cl.exe" /nologo "$@" 2>&1 | grep -v -E "mvk-info|VK_|Vulkan|^	" 
