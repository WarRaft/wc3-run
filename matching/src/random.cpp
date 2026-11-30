// Random_Next (game.dll 1.26a +0x11390): the game's random generator's step.
#include <stdlib.h>
#pragma intrinsic(_rotl)

extern unsigned char RandomTable[];

#define WORD_AT(o) (*(unsigned int *)(RandomTable + (o)))

struct CRandom {
    unsigned int m_value;
    unsigned int m_offsets;
    unsigned int Next();
};

unsigned int CRandom::Next() {
    unsigned int v = m_value;
    unsigned int o = m_offsets;
    int d = (o >> 24) - 4;
    int c = ((o >> 16) & 0xff) - 12;
    int b = ((o >> 8) & 0xff) - 24;
    int a = (o & 0xff) - 28;
    if (d < 0) d += 188;
    if (c < 0) c += 212;
    if (b < 0) b += 236;
    if (a < 0) a += 244;
    v += _rotl(WORD_AT(d), 1) ^ _rotl(WORD_AT(c), 2) ^ _rotl(WORD_AT(b), 3) ^ WORD_AT(a);
    m_offsets = (((d << 8 | c) << 8 | b) << 8) | a;
    m_value = v;
    return v;
}
