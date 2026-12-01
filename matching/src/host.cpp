// The matched functions, callable from Rust on the host (tests/matching.rs).
#define WC3RUN_HOST
#include "random.cpp"
unsigned char RandomTable[0x400];
extern "C" unsigned int matched_random_next(unsigned int *state, const unsigned char *table) {
    for (int i = 0; i < 0x400; i++) RandomTable[i] = table[i];
    return ((CRandom *)state)->Next();
}

#include "softfloat.cpp"
CFloat g_RealZero = {0}, g_RealMinusOne = {0xbf800000}, g_RealHalf = {0x3f000000}, g_RealOne = {0x3f800000};
unsigned int SoftFloat_ReciprocalTable[1025];
extern "C" unsigned int matched_reciprocal(unsigned int a, const unsigned int *table) {
    for (int i = 0; i < 1025; i++) SoftFloat_ReciprocalTable[i] = table[i];
    CFloat in = {a}, out;
    return SoftFloat_Reciprocal(&out, &in)->bits;
}
extern "C" unsigned int matched_from_int(int v) {
    CFloat out;
    return SoftFloat_FromInt(&out, v)->bits;
}
extern "C" unsigned int matched_trunc(unsigned int a) {
    CFloat in = {a}, out;
    return SoftFloat_Trunc(&out, &in)->bits;
}
extern "C" int matched_int_pow(int b, unsigned int e) { return SoftFloat_IntPow(b, e); }
extern "C" int matched_clz(unsigned int x) { return SoftFloat_Clz(x); }
extern "C" int matched_to_int_saturated(unsigned int a) {
    CFloat in = {a};
    return SoftFloat_ToIntSaturated(&in);
}
extern "C" int matched_to_int(unsigned int a) {
    CFloat in = {a};
    return SoftFloat_ToInt(&in);
}
extern "C" unsigned int matched_isqrt(unsigned int v) { return SoftFloat_Isqrt(0, v); }
extern "C" unsigned int matched_mul(unsigned int a, unsigned int b) {
    CFloat x = {a}, y = {b}, out;
    return SoftFloat_Mul(&out, &x, &y)->bits;
}
extern "C" unsigned int matched_div(unsigned int a, unsigned int b, const unsigned int *table) {
    for (int i = 0; i < 1025; i++) SoftFloat_ReciprocalTable[i] = table[i];
    CFloat x = {a}, y = {b}, out;
    return SoftFloat_Div(&out, &x, &y)->bits;
}
extern "C" unsigned int matched_add(unsigned int a, unsigned int b) {
    CFloat x = {a}, y = {b}, out;
    return SoftFloat_Add(&out, &x, &y)->bits;
}
extern "C" unsigned int matched_sub(unsigned int a, unsigned int b) {
    CFloat x = {a}, y = {b}, out;
    return SoftFloat_Sub(&out, &x, &y)->bits;
}
extern "C" unsigned int matched_frac(unsigned int a) {
    CFloat in = {a}, out;
    return SoftFloat_Frac(&out, &in)->bits;
}
