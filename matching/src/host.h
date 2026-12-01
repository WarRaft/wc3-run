// The matched sources built on the host (clang, for wc3-run's tests): what
// MSVC has that clang hasn't.
#pragma once
static inline unsigned int _rotl(unsigned int x, int n) { return (x << n) | (x >> (32 - n)); }
#define __fastcall
#define __int64 long long
