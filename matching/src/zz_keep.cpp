// The matched functions' addresses taken (an exported table): kept by the
// linker (else dropped unreferenced), with their data. Each source adds its
// own entries here.
unsigned char RandomTable[0x400];
struct CRandom {
    unsigned int m_value;
    unsigned int m_offsets;
    unsigned int Next();
};
typedef unsigned int (CRandom::*NextFn)();
extern "C" __declspec(dllexport) NextFn KeepRandom[] = {&CRandom::Next};

struct CFloat { unsigned int bits; };
extern "C" {
int __fastcall SoftFloat_Clz(unsigned int);
int __fastcall SoftFloat_ToInt(const CFloat *);
int __fastcall SoftFloat_ToIntSaturated(const CFloat *);
int __fastcall SoftFloat_IntPow(int, unsigned int);
CFloat *__fastcall SoftFloat_FromInt(CFloat *, int);
CFloat *__fastcall SoftFloat_Trunc(CFloat *, const CFloat *);
CFloat *__fastcall SoftFloat_Floor(CFloat *, const CFloat *);
CFloat *__fastcall SoftFloat_Mul(CFloat *, const CFloat *, const CFloat *);
CFloat *__fastcall SoftFloat_Add(CFloat *, const CFloat *, const CFloat *);
CFloat *__fastcall SoftFloat_Reciprocal(CFloat *, const CFloat *);
unsigned int __fastcall SoftFloat_Isqrt(unsigned int, unsigned int);
CFloat *__fastcall SoftFloat_Div(CFloat *, const CFloat *, const CFloat *);
CFloat *__fastcall SoftFloat_Sub(CFloat *, const CFloat *, const CFloat *);
CFloat *__fastcall SoftFloat_Frac(CFloat *, const CFloat *);
CFloat *__fastcall SoftFloat_Round(CFloat *, const CFloat *);
CFloat *__fastcall SoftFloat_Ceil(CFloat *, const CFloat *);
CFloat g_RealZero, g_RealMinusOne, g_RealHalf, g_RealOne;
unsigned int SoftFloat_ReciprocalTable[1025];
__declspec(dllexport) void *KeepSoftFloat[] = {(void *)SoftFloat_Floor, (void *)SoftFloat_Mul, (void *)SoftFloat_Add, (void *)SoftFloat_Reciprocal, (void *)SoftFloat_Isqrt, (void *)SoftFloat_Div, (void *)SoftFloat_Clz, (void *)SoftFloat_ToInt, (void *)SoftFloat_ToIntSaturated, (void *)SoftFloat_IntPow, (void *)SoftFloat_FromInt, (void *)SoftFloat_Trunc, (void *)SoftFloat_Sub, (void *)SoftFloat_Frac, (void *)SoftFloat_Round, (void *)SoftFloat_Ceil};
}
