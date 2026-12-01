// The software floats (game.dll 1.26a +0x6eec00 ...): IEEE single bits
// computed with integers, the same on any CPU. Written again to match the
// original byte for byte (see functions.txt for which do).
#ifdef WC3RUN_HOST
#include "host.h"
#endif

struct CFloat {
    unsigned int bits;
};

extern "C" {

extern CFloat g_RealZero, g_RealMinusOne, g_RealHalf, g_RealOne;
extern unsigned int SoftFloat_ReciprocalTable[];
// SoftFloat_ToIntSaturated's helpers, inlined: they keep the registers
// their __fastcall arguments had (the mantissa shifted in EAX, then into
// ECX for the sign: `mov ecx, eax; mov eax, esi; xor eax, ecx; sub eax,
// esi`). The mantissa m shifted right by s, or left by -s.
static unsigned int __fastcall SoftFloat_ShiftBy(unsigned int m, int s) {
    if (s >= 0)
        return m >> s;
    return m << -s;
}

// x with the sign of the float v.
static int __fastcall SoftFloat_WithSign(int x, unsigned int v) {
    int s = (int)v >> 31;
    return (s ^ x) - s;
}

// SoftFloat_Clz: leading zero bits (32 for 0), by bsr.
int __fastcall SoftFloat_Clz(unsigned int x) {
#ifdef WC3RUN_HOST
    return x ? __builtin_clz(x) : 32;
#else
    __asm {
        bsr edx, x
        je zero
        neg edx
        lea eax, [edx + 31]
        jmp done
    zero:
        mov eax, 32
    done:
    }
#endif
}

// SoftFloat_ToInt: towards zero. The bits copied into a second local (`w`)
// for the sign, written as one expression: MSVC then takes the sign from
// a copy (`mov ecx, esi; sar ecx, 31`) and the value in EDX, as the
// original (ToIntSaturated's helpers give other registers here).
int __fastcall SoftFloat_ToInt(const CFloat *f) {
    unsigned int v = f->bits;
    unsigned int w = v;
    unsigned int e = (v >> 23) & 0xff;
    if (e < 0x7f)
        return 0;
    unsigned int m = (v & 0x7fffff) | 0x800000;
    int s = 0x96 - (int)e;
    int r;
    if (s >= 0)
        r = m >> s;
    else
        r = m << -s;
    return ((int)w >> 31 ^ r) - ((int)w >> 31);
}

// SoftFloat_ToIntSaturated: from 2^31 the largest of its sign.
int __fastcall SoftFloat_ToIntSaturated(const CFloat *f) {
    unsigned int v = f->bits;
    unsigned int e = (v >> 23) & 0xff;
    if (e < 0x7f)
        return 0;
    if (e >= 0x9e)
        return 0x80000000 - (~v >> 31);
    unsigned int m = (v & 0x7fffff) | 0x800000;
    int s = 0x96 - (int)e;
    return SoftFloat_WithSign(SoftFloat_ShiftBy(m, s), v);
}

// SoftFloat_IntPow: b^e, wrapping.
int __fastcall SoftFloat_IntPow(int b, unsigned int e) {
    int r = 1;
    while (e) {
        if (e & 1)
            r *= b;
        b *= b;
        e >>= 1;
    }
    return r;
}

// SoftFloat_FromInt: an integer as a float, truncated.
CFloat *__fastcall SoftFloat_FromInt(CFloat *out, int v) {
    if (v == 0) {
        out->bits = 0;
        return out;
    }
    unsigned int sign = v & 0x80000000;
    if (v < 0)
        v = -v;
    int z = SoftFloat_Clz(v);
    int e = 31 - z;
    int s = z - 8;
    if (s >= 0)
        v <<= s;
    else
        v >>= -s;
    out->bits = ((e + 0x7f) << 23) | (v & 0x7fffff) | sign;
    return out;
}

// SoftFloat_Trunc: the integer part.
CFloat *__fastcall SoftFloat_Trunc(CFloat *out, const CFloat *a) {
    unsigned int v = a->bits;
    int e = (int)((v >> 23) & 0xff) - 0x7f;
    if (e < 0) {
        out->bits = 0;
        return out;
    }
    if (e < 23) {
        out->bits = v & ((int)0x80000000 >> (e + 8));
        return out;
    }
    out->bits = v;
    return out;
}


// SoftFloat_Floor: towards minus infinity.
CFloat *__fastcall SoftFloat_Floor(CFloat *out, const CFloat *a) {
    unsigned int v = a->bits;
    int e = (int)((v >> 23) & 0xff) - 0x7f;
    if (e < 0) {
        *out = ((v + v) & ((int)v >> 31)) ? g_RealMinusOne : g_RealZero;
        return out;
    }
    if (e < 23) {
        unsigned int mask = (int)0x80000000 >> (e + 8);
        if ((v + v) & ~((int)v >> 31)) {
            out->bits = v & mask;
            return out;
        }
        unsigned int m = ((v & 0x7fffff) + ~mask) & mask;
        e += m >> 23;
        out->bits = ((e + 0x7f) << 23) | (m & 0x7fffff) | 0x80000000;
        return out;
    }
    out->bits = v;
    return out;
}

// SoftFloat_Ceil: towards plus infinity, Floor's mirror (+0 gives 1, as
// the original). Every path's result through v and one store (MSVC copies
// it back into each): the registers and the pushes the original's up to
// the positive path's tail, whose result the original builds in e's
// register (ours in v's, as Floor's).
CFloat *__fastcall SoftFloat_Ceil(CFloat *out, const CFloat *a) {
    unsigned int v = a->bits;
    int e = (int)((v >> 23) & 0xff) - 0x7f;
    if (e < 0) {
        *out = ((v + v) & ((int)v >> 31)) ? g_RealZero : g_RealOne;
        return out;
    }
    if (e < 23) {
        unsigned int mask = (int)0x80000000 >> (e + 8);
        if ((v + v) & ((int)v >> 31)) {
            v &= mask;
        } else {
            unsigned int m = ((v & 0x7fffff) + ~mask) & mask;
            e += m >> 23;
            v = ((e + 0x7f) << 23) | (m & 0x7fffff);
        }
    }
    out->bits = v;
    return out;
}

// SoftFloat_Mul: the mantissas as Q1.31, the high word of the product.
CFloat *__fastcall SoftFloat_Mul(CFloat *out, const CFloat *a, const CFloat *b) {
    unsigned int av = a->bits;
    unsigned int bv = b->bits;
    unsigned int sign = (bv ^ av) & 0x80000000;
    // The exponents declared before the mantissas: MSVC then keeps copies
    // of a's and b's bits for them (EDI, EBX), as the original.
    unsigned int ea = av & 0x7f800000;
    unsigned int eb = bv & 0x7f800000;
    unsigned int fa = av & 0x7fffff;
    unsigned int fb = bv & 0x7fffff;
    if (fa && fb) {
        // The exponents' sum first (in ea's register, as the original).
        int e = eb + ea - 0x3f800000;
        unsigned int hi = (unsigned int)(((unsigned __int64)((fb | 0xff800000) << 8) * ((fa | 0xff800000) << 8)) >> 32);
        unsigned int top = hi >> 31;
        hi >>= top;
        out->bits = (((hi >> 7) & 0x7fffff) | ((top << 23) + e) | sign) & ~((e - 0x800000) >> 31);
        return out;
    }
    if (ea && eb) {
        int e = eb + ea - 0x3f800000;
        out->bits = (e | fb | fa | sign) & ~((e - 0x800000) >> 31);
        return out;
    }
    out->bits = 0;
    return out;
}

// SoftFloat_Add: aligned by an arithmetic shift, normalised by the leading
// zeros. The exits shared (a zero exponent and too far apart both give
// b's bits, read again; both other way a's: gotos, as MSVC's tail
// merging leaves them), the exponents' difference before the mantissas,
// each mantissa's sign in one expression.
CFloat *__fastcall SoftFloat_Add(CFloat *out, const CFloat *a, const CFloat *b) {
    unsigned int av = a->bits;
    unsigned int ea = av & 0x7f800000;
    if (!ea)
        goto take_b;
    {
        unsigned int bv = b->bits;
        unsigned int eb = bv & 0x7f800000;
        if (!eb)
            goto take_a;
        int d = eb - ea;
        int ma = ((((av & 0x7fffff) | 0x800000) * 2) ^ ((int)av >> 31)) - ((int)av >> 31);
        int mb = ((((bv & 0x7fffff) | 0x800000) * 2) ^ ((int)bv >> 31)) - ((int)bv >> 31);
        if ((int)d > 0) {
            if ((int)d >= 0xb800000)
                goto take_b;
            ea = eb;
            ma >>= (unsigned int)d >> 23;
        } else {
            if ((int)d <= (int)0xf4800000)
                goto take_a;
            mb >>= (ea - eb) >> 23;
        }
        int sum = mb + ma;
        if (!sum) {
            out->bits = sum;
            return out;
        }
        unsigned int sign = sum & 0x80000000;
        if (sum < 0)
            sum = -sum;
        int k = 8 - SoftFloat_Clz(sum);
        if (k >= 0)
            sum >>= k;
        else
            sum <<= -k;
        out->bits = ((k - 1) << 23) + ea | (sum & 0x7fffff) | sign;
        return out;
    }
take_a:
    out->bits = av;
    return out;
take_b:
    out->bits = b->bits;
    return out;
}

// SoftFloat_Sub: Add's own code with b's sign flipped as it's read (b's
// bits kept, not read again at the exits); b's mantissa computed before
// a's: the registers as the original's (a's in EDX), but for the order.
CFloat *__fastcall SoftFloat_Sub(CFloat *out, const CFloat *a, const CFloat *b) {
    unsigned int av = a->bits;
    unsigned int bv = b->bits ^ 0x80000000;
    unsigned int ea = av & 0x7f800000;
    if (!ea)
        goto take_b;
    {
        unsigned int eb = bv & 0x7f800000;
        if (!eb)
            goto take_a;
        int d = eb - ea;
        int mb = ((((bv & 0x7fffff) | 0x800000) * 2) ^ ((int)bv >> 31)) - ((int)bv >> 31);
        int ma = ((((av & 0x7fffff) | 0x800000) * 2) ^ ((int)av >> 31)) - ((int)av >> 31);
        if (d > 0) {
            if (d >= 0xb800000)
                goto take_b;
            ea = eb;
            ma >>= (unsigned int)d >> 23;
        } else {
            if (d <= (int)0xf4800000)
                goto take_a;
            mb >>= (ea - eb) >> 23;
        }
        int sum = mb + ma;
        if (!sum) {
            out->bits = sum;
            return out;
        }
        unsigned int sign = sum & 0x80000000;
        if (sum < 0)
            sum = -sum;
        int k = 8 - SoftFloat_Clz(sum);
        if (k >= 0)
            sum >>= k;
        else
            sum <<= -k;
        out->bits = ((k - 1) << 23) + ea | (sum & 0x7fffff) | sign;
        return out;
    }
take_a:
    out->bits = av;
    return out;
take_b:
    out->bits = bv;
    return out;
}

// SoftFloat_Frac: less the integer part (SoftFloat_Sub of the integer part).
CFloat *__fastcall SoftFloat_Frac(CFloat *out, const CFloat *a) {
    unsigned int v = a->bits;
    int e = (int)((v >> 23) & 0xff) - 0x7f;
    if (e < 0) {
        out->bits = v;
        return out;
    }
    if (e < 23) {
        CFloat t;
        t.bits = v & ((int)0x80000000 >> (e + 8));
        SoftFloat_Sub(out, a, &t);
        return out;
    }
    out->bits = 0;
    return out;
}

// SoftFloat_Round: floor(a + 0.5), out returned (not Floor's).
CFloat *__fastcall SoftFloat_Round(CFloat *out, const CFloat *a) {
    CFloat t;
    SoftFloat_Floor(out, SoftFloat_Add(&t, a, &g_RealHalf));
    return out;
}

// A table's entry t0 stepped toward the next, t1, by the mantissa's low 13
// bits (spread over 32): an inlined helper of its own (written in the
// function, MSVC computes the step in another order and folds the
// constants together).
static unsigned int Lerp(unsigned int t0, unsigned int t1, unsigned int f) {
    unsigned int low = f << 19;
    unsigned int x = (((low >> 13) | low) >> 13) | low;
    return t0 - (unsigned int)(((unsigned __int64)(t0 - t1) * x) >> 32);
}

// SoftFloat_Reciprocal: a table by the mantissa's top 10 bits, a step between two entries.
CFloat *__fastcall SoftFloat_Reciprocal(CFloat *out, const CFloat *a) {
    unsigned int v = a->bits;
    unsigned int f = v & 0x7fffff;
    unsigned int i = f >> 13;
    unsigned int t = Lerp(SoftFloat_ReciprocalTable[i], SoftFloat_ReciprocalTable[i + 1], f);
    t = t - (v & 0x7f800000) + 0x7e800000;
    out->bits = ((v & 0x80000000) | t) & ~((int)(t - 0x800000) >> 31);
    return out;
}

// SoftFloat_Isqrt: two bits a step, 16 steps. The argument copied into a
// local first (`x`): MSVC then takes x's top bits before shifting rem, as
// the original (used in place, the other order).
unsigned int __fastcall SoftFloat_Isqrt(unsigned int unused, unsigned int v) {
    unsigned int rem = 0;
    unsigned int root = 0;
    unsigned int x = v;
    int i = 16;
    do {
        rem = (rem << 2) | (x >> 30);
        x <<= 2;
        root <<= 1;
        if (root < rem) {
            rem -= root + 1;
            root += 2;
        }
    } while (--i);
    return root >> 1;
}

// SoftFloat_Div: 1.0 for the same bits, else a times b's reciprocal; the
// reciprocal made in b's own argument slot (the pointer dead by then: the
// original's `lea ecx, [esp+0Ch]`), the different case first, `out`
// returned itself (not Mul's).
CFloat *__fastcall SoftFloat_Div(CFloat *out, const CFloat *a, const CFloat *b) {
    if (a->bits != b->bits) {
        SoftFloat_Mul(out, a, SoftFloat_Reciprocal((CFloat *)&b, b));
        return out;
    }
    out->bits = 0x3f800000;
    return out;
}

}
