#!/bin/sh
# keys.exe from keys.c, by Visual C++ 2005 under Wine (matching/cl.sh).
cd "$(dirname "$0")"
M=${MSVC8:-/Volumes/TrascendSSD/Work/tools/msvc8.0}
../../matching/cl.sh /O1 /MT keys.c /link /LIBPATH:"Z:$M/lib" /LIBPATH:"Z:$M/PlatformSDK/lib" user32.lib
rm -f keys.obj
