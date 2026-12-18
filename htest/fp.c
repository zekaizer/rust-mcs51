/* float/double: arithmetic, fmod, NaN/inf compares, conversions, copysign. Host oracle. */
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

static uint8_t pos;
static void put8(uint8_t v) { OUT[pos++] = v; }
static void put32(uint32_t v) { int i; for (i = 0; i < 4; i++) put8((uint8_t)(v >> (8 * i))); }
static void putf(float f) { union { float f; uint32_t u; } x; x.f = f; put32(x.u); }
static void putd(double d) { union { double d; uint64_t u; } x; x.d = d; put32((uint32_t)x.u); put32((uint32_t)(x.u >> 32)); }
static uint32_t in32(int k) { return (uint32_t)IN[k] | (uint32_t)IN[k + 1] << 8 | (uint32_t)IN[k + 2] << 16 | (uint32_t)IN[k + 3] << 24; }

NOINLINE static float mkf(uint32_t bits) { union { float f; uint32_t u; } x; x.u = bits; return x.f; }

NOINLINE static void fp32(void)
{
    float a = (float)(int32_t)in32(0) / 1024.0f, b = (float)(in32(4) & 0xFFFFF) * 0.01f + 1.0f;
    float nan = mkf(0x7FC00000u), inf = mkf(0x7F800000u);
    putf(a - b);
    putf(__builtin_fmodf(a, b));
    putf(__builtin_fmodf(-b * 7.5f, 2.25f));
    putf(__builtin_copysignf(b, a));
    put8((uint8_t)((a < nan) | (a != nan) << 1 | (nan == nan) << 2 | (inf > b) << 3 |
                   !(a >= nan) << 4 | (-inf < a) << 5 | (b <= b) << 6));
    put32((uint32_t)(int32_t)(a * 3.0f));
    put32((uint32_t)(b * 1000.0f));
    putf((float)(uint32_t)in32(8) + (float)(int8_t)IN[12]);
}

NOINLINE static void fp64(void)
{
    double a = (double)(int32_t)in32(0) * 1.0e-3, b = (double)in32(8) / 7.0 + 0.5;
    putd(a * b - 1.0 / 3.0);
    putd(__builtin_fmod(b, a + 0.25));
    putd((double)(float)b);
    put32((uint32_t)(int32_t)(a * 100.0));
    put8((uint8_t)((a < b) | (a == a) << 1 | (b > 1e9) << 2));
    putd((double)(int64_t)((uint64_t)in32(4) << 20) / 3.0);
}

void run_tests(void)
{
#ifndef NO32
    fp32();
#endif
#ifndef NO64
    fp64();
#endif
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
