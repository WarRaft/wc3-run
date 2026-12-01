// Random_Next (game.dll 1.26a +0x11390): the same bytes as the original
// (cl.exe 14.00.50727.762, VC2005 SP1, /O2 /GL /GS-, link /LTCG; the RTM
// .42 gives the same; relocations aside).
// The declarations in the order b, a, d, c and the subtractions of b and a
// as statements of their own are what made the registers the same.
// Built for the host too (host.h): the Rust replacement checked against it.
#ifdef WC3RUN_HOST
#include "host.h"
#else
#include <stdlib.h>
#pragma intrinsic(_rotl)
#endif
extern unsigned char RandomTable[];
#define T(o) (*(unsigned int *)(RandomTable + (o)))
#define ROL(x, n) (((x) << (n)) | ((x) >> (32 - (n))))
struct CRandom {
    unsigned int m_value;
    unsigned int m_offsets;
    unsigned int Next();
};
unsigned int CRandom::Next() {
    unsigned int v = m_value;
    unsigned int o = m_offsets;
    int b = (o >> 8) & 0xff;
    int a = o & 0xff;
    int d = (o >> 24) - 4;
    int c = ((o >> 16) & 0xff) - 12;
    if (d < 0) d += 188;
    b -= 24;
    if (c < 0) c += 212;
    unsigned int td = T(d);
    a -= 28;
    if (b < 0) b += 236;
    unsigned int tc = T(c);
    td = _rotl(td, 1);
    if (a < 0) a += 244;
    unsigned int tb = _rotl(T(b), 3);
    v += tb ^ _rotl(tc, 2) ^ T(a) ^ td;
    m_offsets = (((d << 8 | c) << 8 | b) << 8) | a;
    m_value = v;
    return v;
}
