#!/bin/sh
# seh.dll from seh.c, by mingw's 32-bit compiler (brew install mingw-w64).
cd "$(dirname "$0")" || exit 1
set -e
T=$(mktemp -d)
trap 'rm -r "$T"' EXIT
printf 'LIBRARY sehhost.dll\nEXPORTS\nHostCall@8\nHostMark@0\n' > "$T/host.def"
printf 'LIBRARY msvcr80.dll\nEXPORTS\n__CxxFrameHandler3\n' > "$T/crt.def"
i686-w64-mingw32-dlltool -k -d "$T/host.def" -l "$T/libhost.a"
i686-w64-mingw32-dlltool -d "$T/crt.def" -l "$T/libcrt80.a"
i686-w64-mingw32-gcc -O1 -fno-omit-frame-pointer -fno-asynchronous-unwind-tables -mno-sse -Wall -Wno-unused \
	-nostdlib -shared -s -Wl,--entry,_DllMain@12 -Wl,--no-insert-timestamp -o seh.dll seh.c -L"$T" -lhost -lcrt80 -lkernel32
