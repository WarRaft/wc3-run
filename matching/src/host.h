// The matched sources built on the host (for wc3-run's tests): clang or
// GCC lack what MSVC has; MSVC (Windows) has it all but clang's builtins.
#pragma once
#ifdef _MSC_VER
#include <intrin.h>
#include <stdlib.h>
static inline int host_clz(unsigned int x) {
    unsigned long i;
    return _BitScanReverse(&i, x) ? 31 - (int)i : 32;
}
#else
static inline unsigned int _rotl(unsigned int x, int n) { return (x << n) | (x >> (32 - n)); }
#define __fastcall
#define __int64 long long
static inline int host_clz(unsigned int x) { return x ? __builtin_clz(x) : 32; }
#endif
