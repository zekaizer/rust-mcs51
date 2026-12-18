/* Basic libm for t51 (IR target has 16-bit int: all widths are explicit).
 * sqrt/sqrtf: bit-by-bit square root, correctly rounded (round to nearest).
 * Rounding functions work on the IEEE representation. */
#include <stdint.h>

typedef union { float f; uint32_t u; } F32;
typedef union { double f; uint64_t u; } F64;

float __t51_sqrtf(float x)
{
    F32 v = {x};
    uint32_t ix = v.u, q = 0, s = 0, r, t;
    int16_t m;
    if ((ix << 1) == 0)
        return x; /* +-0 */
    if ((ix & 0x7f800000u) == 0x7f800000u && (ix & 0x007fffffu))
        return x; /* NaN */
    if (ix >> 31) {
        v.u = 0x7fc00000u; /* negative (incl. -inf) -> NaN */
        return v.f;
    }
    if (ix == 0x7f800000u)
        return x; /* +inf */
    m = (int16_t)(ix >> 23);
    ix &= 0x007fffffu;
    if (m == 0) { /* subnormal: normalize */
        while (!(ix & 0x00800000u)) {
            ix <<= 1;
            m--;
        }
        m++;
    } else {
        ix |= 0x00800000u;
    }
    m -= 127;
    if (m & 1)
        ix += ix;
    m >>= 1;
    ix += ix;
    for (r = 0x01000000u; r != 0; r >>= 1) {
        t = s + r;
        if (t <= ix) {
            s = t + r;
            ix -= t;
            q += r;
        }
        ix += ix;
    }
    if (ix != 0)
        q += (q & 1);
    v.u = (q >> 1) + 0x3f000000u + ((uint32_t)(int32_t)m << 23);
    return v.f;
}

double __t51_sqrt(double x)
{
    F64 v = {x};
    uint64_t ix = v.u, q = 0, s = 0, r, t;
    int16_t m;
    if ((ix << 1) == 0)
        return x;
    if ((ix & 0x7ff0000000000000ull) == 0x7ff0000000000000ull && (ix & 0x000fffffffffffffull))
        return x;
    if (ix >> 63) {
        v.u = 0x7ff8000000000000ull;
        return v.f;
    }
    if (ix == 0x7ff0000000000000ull)
        return x;
    m = (int16_t)(ix >> 52);
    ix &= 0x000fffffffffffffull;
    if (m == 0) {
        while (!(ix & 0x0010000000000000ull)) {
            ix <<= 1;
            m--;
        }
        m++;
    } else {
        ix |= 0x0010000000000000ull;
    }
    m -= 1023;
    if (m & 1)
        ix += ix;
    m >>= 1;
    ix += ix;
    for (r = 0x0020000000000000ull; r != 0; r >>= 1) {
        t = s + r;
        if (t <= ix) {
            s = t + r;
            ix -= t;
            q += r;
        }
        ix += ix;
    }
    if (ix != 0)
        q += (q & 1);
    v.u = (q >> 1) + 0x3fe0000000000000ull + ((uint64_t)(int64_t)m << 52);
    return v.f;
}

/* --- rounding to integral values --- */
#define DEF_ROUNDING(T, U, SUF, MANT, BIAS, EBITS)                                         \
    T __t51_trunc##SUF(T x)                                                                 \
    {                                                                                       \
        union { T f; U u; } v = {x};                                                        \
        int16_t e = (int16_t)((v.u >> MANT) & ((1u << EBITS) - 1)) - BIAS;                  \
        if (e >= MANT)                                                                      \
            return x; /* integral, inf or NaN */                                            \
        if (e < 0) {                                                                        \
            v.u &= (U)1 << (MANT + EBITS); /* +-0 */                                        \
            return v.f;                                                                     \
        }                                                                                   \
        v.u &= ~((((U)1 << MANT) - 1) >> e);                                                \
        return v.f;                                                                         \
    }                                                                                       \
    T __t51_floor##SUF(T x)                                                                 \
    {                                                                                       \
        T t = __t51_trunc##SUF(x);                                                          \
        union { T f; U u; } v = {x};                                                        \
        if (t != x && (v.u >> (MANT + EBITS)))                                              \
            return t - (T)1;                                                                \
        return t;                                                                           \
    }                                                                                       \
    T __t51_ceil##SUF(T x)                                                                  \
    {                                                                                       \
        T t = __t51_trunc##SUF(x);                                                          \
        union { T f; U u; } v = {x};                                                        \
        if (t != x && !(v.u >> (MANT + EBITS))) {                                           \
            return t + (T)1;                                                                \
        }                                                                                   \
        if (t == 0) { /* ceil(-0.5) = -0 */                                                 \
            union { T f; U u; } r = {t};                                                    \
            r.u |= v.u & ((U)1 << (MANT + EBITS));                                          \
            return r.f;                                                                     \
        }                                                                                   \
        return t;                                                                           \
    }                                                                                       \
    T __t51_round##SUF(T x) /* halfway away from zero */                                    \
    {                                                                                       \
        T t = __t51_trunc##SUF(x);                                                          \
        T d = x - t;                                                                        \
        if (d >= (T)0.5)                                                                    \
            return t + (T)1;                                                                \
        if (d <= (T)-0.5)                                                                   \
            return t - (T)1;                                                                \
        return t;                                                                           \
    }                                                                                       \
    T __t51_rint##SUF(T x) /* halfway to even, integer arithmetic only */                  \
    {                                                                                       \
        union { T f; U u; } v = {x};                                                        \
        int16_t e = (int16_t)((v.u >> MANT) & ((1u << EBITS) - 1)) - BIAS;                  \
        U sign = v.u & ((U)1 << (MANT + EBITS));                                            \
        U mask, half, r;                                                                    \
        if (e >= MANT)                                                                      \
            return x; /* integral, inf or NaN */                                            \
        if (e < -1) { /* |x| < 0.5 */                                                       \
            v.u = sign;                                                                     \
            return v.f;                                                                     \
        }                                                                                   \
        if (e == -1) { /* 0.5 <= |x| < 1: exactly 0.5 goes to 0 */                         \
            v.u = (v.u << 1 == (U)(BIAS - 1) << (MANT + 1)) ? sign                         \
                                                            : sign | (U)BIAS << MANT;       \
            return v.f;                                                                     \
        }                                                                                   \
        mask = (((U)1 << MANT) - 1) >> e; /* fraction bits */                               \
        if (!(v.u & mask))                                                                  \
            return x;                                                                       \
        half = (mask >> 1) + 1;                                                             \
        r = v.u & mask;                                                                     \
        if (r > half || (r == half && (v.u & (mask + 1))))                                  \
            v.u += mask + 1; /* may carry into the exponent: still correct */               \
        v.u &= ~mask;                                                                       \
        return v.f;                                                                         \
    }

DEF_ROUNDING(float, uint32_t, f, 23, 127, 8)
DEF_ROUNDING(double, uint64_t, , 52, 1023, 11)
