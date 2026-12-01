// Helpers of SoftFloat_ToInt and ToIntSaturated in a file of their own:
// /LTCG inlines them across files, and so they keep the registers their
// __fastcall arguments had (the mantissa shifted in EAX, then into ECX for
// the sign: `mov ecx, eax; mov eax, esi; xor eax, ecx; sub eax, esi`);
// written in the same file (static, __forceinline, any form) MSVC
// allocates otherwise.
#ifdef WC3RUN_HOST
#include "host.h"
#endif

extern "C" {

// The mantissa m shifted right by s, or left by -s.
unsigned int __fastcall SoftFloat_ShiftBy(unsigned int m, int s) {
    if (s >= 0)
        return m >> s;
    return m << -s;
}

// x with the sign of the float v (ToIntSaturated's).
int __fastcall SoftFloat_WithSign(int x, unsigned int v) {
    int s = (int)v >> 31;
    return (s ^ x) - s;
}

// The same, v first (ToInt's: `mov ecx, esi; sar ecx, 31; mov edx, eax`).
int __fastcall SoftFloat_SignOf(unsigned int v, int x) {
    int s = (int)v >> 31;
    return (s ^ x) - s;
}

}
