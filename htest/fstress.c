/* f32 stress: many operand pairs incl. NaN/inf/denormal/edge values; one hash per op kind. */
#include <stdint.h>
#ifdef HOST
static uint8_t host_in[16], host_out[128];
#define IN host_in
#define OUT host_out
#else
#define IN ((volatile uint8_t *)0x7D00)
#define OUT ((volatile uint8_t *)0x7C00)
#endif
#define NOINLINE __attribute__((noinline))
#ifndef N
#define N 300
#endif
static uint8_t pos;
static void put32(uint32_t v) { int i; for (i = 0; i < 4; i++) OUT[pos++] = (uint8_t)(v >> (8 * i)); }
static uint32_t st;
static uint32_t rnd(void) { st = st * 1664525u + 1013904223u; return st; }
static float f(uint32_t u) { union { float f; uint32_t u; } x; x.u = u; return x.f; }
static uint32_t u(float v) { union { float f; uint32_t u; } x; x.f = v; return x.u; }
static uint32_t mix(uint32_t h, uint32_t v) { return (h ^ v) * 16777619u; }
static uint32_t pick(void)
{
    uint32_t r = rnd();
#ifdef CASE
    r = (r & 0x8FFFFFFFu) | ((uint32_t)CASE << 28);
#endif
    switch ((r >> 28) & 7) {
    case 0: return rnd();                                   /* any bit pattern */
    case 1: return (rnd() & 0x807FFFFFu);                   /* zero / denormal */
    case 2: return (rnd() & 0x80000000u) | 0x7F800000u | (rnd() & 1 ? rnd() & 0x7FFFFF : 0); /* inf/NaN */
    default: return (rnd() & 0x8FFFFFFFu) | 0x30000000u;     /* ordinary magnitudes */
    }
}
static const uint8_t ops[] = {0, 1, 2, 3};
NOINLINE static float op(uint8_t k, float a, float b)
{
    switch (k) { case 0: return a + b; case 1: return a - b; case 2: return a * b; default: return a / b; }
}
void run_tests(void)
{
    uint32_t h[6] = {2166136261u, 2166136261u, 2166136261u, 2166136261u, 2166136261u, 2166136261u};
    uint16_t i;
    st = (uint32_t)IN[0] | (uint32_t)IN[1] << 8 | (uint32_t)IN[2] << 16 | (uint32_t)IN[3] << 24;
    for (i = 0; i < N; i++) {
        float a = f(pick()), b = f(pick());
        uint8_t k;
        for (k = 0; k < 4; k++) {
            uint32_t r = u(op(ops[k], a, b));
            if ((r & 0x7F800000u) == 0x7F800000u && (r & 0x7FFFFF)) r = 0x7FC00000u; /* any NaN */
            h[k] = mix(h[k], r);
        }
        if (a > -2.0e9f && a < 2.0e9f && a == a)
            h[4] = mix(h[4], (uint32_t)(int32_t)a);
        h[5] = mix(h[5], u((float)(int32_t)rnd()));
    }
    for (i = 0; i < 6; i++) put32(h[i]);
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
