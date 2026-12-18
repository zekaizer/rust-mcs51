/* sqrt and rounding functions vs host libm, incl. special values; one hash per function. */
#include <stdint.h>
#ifdef HOST
#include <math.h>
static uint8_t host_in[16], host_out[128];
#define IN host_in
#define OUT host_out
#else
#define IN ((volatile uint8_t *)0x7D00)
#define OUT ((volatile uint8_t *)0x7C00)
float sqrtf(float); double sqrt(double); float floorf(float); double floor(double);
float ceilf(float); double ceil(double); float truncf(float); double trunc(double);
float roundf(float); double round(double); float rintf(float); double rint(double);
float nearbyintf(float); double nearbyint(double);
#endif
#ifndef N
#define N 120
#endif
static uint8_t pos;
static void put32(uint32_t v) { int i; for (i = 0; i < 4; i++) OUT[pos++] = (uint8_t)(v >> (8 * i)); }
static uint32_t st;
static uint32_t rnd(void) { st = st * 1664525u + 1013904223u; return st; }
static uint32_t mix(uint32_t h, uint32_t v) { return (h ^ v) * 16777619u; }
typedef union { float f; uint32_t u; } F32;
typedef union { double f; uint64_t u; } F64;
static uint32_t canon32(float r) { F32 v = {r}; return (v.u & 0x7F800000u) == 0x7F800000u && (v.u & 0x7FFFFF) ? 0x7FC00000u : v.u; }
static uint32_t canon64(double r)
{
    F64 v = {r};
    if ((v.u & 0x7FF0000000000000ull) == 0x7FF0000000000000ull && (v.u & 0xFFFFFFFFFFFFFull)) return 0x7FF80000u;
    return (uint32_t)v.u ^ (uint32_t)(v.u >> 32);
}
static uint32_t pick32(void)
{
    uint32_t r = rnd();
    switch ((r >> 28) & 7) {
    case 0: return rnd();
    case 1: return rnd() & 0x807FFFFFu;                       /* zero / subnormal */
    case 2: return (rnd() & 0x80000000u) | 0x7F800000u | (rnd() & 1 ? rnd() & 0x7FFFFF : 0);
    case 3: return (rnd() & 0x80000000u) | (0x3F000000u + (rnd() & 0x00FFFFFFu)); /* around 0.5..2 */
    default: return (rnd() & 0x80FFFFFFu) | ((uint32_t)(120 + (rnd() & 15)) << 23); /* near integers */
    }
}
void run_tests(void)
{
    uint32_t h[14];
    uint8_t i;
    for (i = 0; i < 14; i++) h[i] = 2166136261u;
    st = (uint32_t)IN[0] | (uint32_t)IN[1] << 8 | (uint32_t)IN[2] << 16 | (uint32_t)IN[3] << 24;
    for (i = 0; i < N; i++) {
        F32 a; F64 d;
        a.u = pick32();
        d.u = (uint64_t)pick32() << 32 | rnd();
        if ((rnd() & 3) == 0) d.f = (double)a.f + 0.5;   /* exact halves */
#ifndef NOF
        h[0] = mix(h[0], canon32(sqrtf(a.f)));
        h[1] = mix(h[1], canon32(floorf(a.f)));
        h[2] = mix(h[2], canon32(ceilf(a.f)));
        h[3] = mix(h[3], canon32(truncf(a.f)));
        h[4] = mix(h[4], canon32(roundf(a.f)));
        h[5] = mix(h[5], canon32(rintf(a.f)));
        h[6] = mix(h[6], canon32(nearbyintf(a.f + 0.5f)));
#endif
#ifndef NOD
        h[7] = mix(h[7], canon64(sqrt(d.f)));
        h[8] = mix(h[8], canon64(floor(d.f)));
        h[9] = mix(h[9], canon64(ceil(d.f)));
        h[10] = mix(h[10], canon64(trunc(d.f)));
        h[11] = mix(h[11], canon64(round(d.f)));
        h[12] = mix(h[12], canon64(rint(d.f)));
        h[13] = mix(h[13], canon64(nearbyint(d.f)));
#endif
    }
    for (i = 0; i < 14; i++) put32(h[i]);
}
#ifdef HOST
#include <stdio.h>
static const uint8_t va[16] = {0xF0,0x05,0x34,0x92,0xA7,0x3B,0x78,0x56,0x34,0x12,0x07,0x00,0x1D,0x0B,0x05,0x02};
static const uint8_t vb[16] = {0x7F,0x80,0xFF,0xFF,0x00,0x80,0x01,0x00,0x00,0x80,0xFD,0xFF,0x21,0x03,0xFA,0x09};
int main(void)
{
    int i;
    for (i = 0; i < 16; i++) host_in[i] = va[i];
    run_tests();
    for (i = 0; i < 16; i++) host_in[i] = vb[i];
    run_tests();
    for (i = 0; i < pos; i++) printf("%s%02x", i ? " " : "", host_out[i]);
    printf("\n");
    return 0;
}
#endif
