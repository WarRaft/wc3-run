// The matched functions, callable from Rust on the host (tests/matching.rs).
#define WC3RUN_HOST
#include "random.cpp"
unsigned char RandomTable[0x400];
extern "C" unsigned int matched_random_next(unsigned int *state, const unsigned char *table) {
    for (int i = 0; i < 0x400; i++) RandomTable[i] = table[i];
    return ((CRandom *)state)->Next();
}
