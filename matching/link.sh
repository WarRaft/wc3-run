#!/bin/sh
# link.exe 8.0 (Visual C++ 2005 SP1) under Wine: matching/link.sh <args...>
W="/Applications/Wine Devel.app/Contents/Resources/wine/bin/wine"
M=${MSVC8:-/Volumes/TrascendSSD/Work/tools/msvc8.0sp1}
export WINEPREFIX=${WINEPREFIX:-$HOME/.wine-msvc8} WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml="
export LIB="Z:$M/lib;Z:$M/PlatformSDK/lib"
"$W" "$M/bin/link.exe" /nologo "$@" 2>&1 | grep -v -E "mvk-info|VK_|Vulkan|^	"
