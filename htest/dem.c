/* Constructs compiled with every frame demoted to XDATA (-data-limit very low). */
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
static void put16(uint16_t v) { put8((uint8_t)v); put8((uint8_t)(v >> 8)); }
static uint16_t in16(int k) { return (uint16_t)(IN[k] | IN[k + 1] << 8); }

NOINLINE static uint16_t t_arith(uint16_t a, uint16_t b) { return (uint16_t)((a + b) ^ (uint16_t)(a - b) ^ (uint16_t)(a << 3)); }
NOINLINE static uint8_t t_cmp(int16_t a, int16_t b) { return (uint8_t)((a < b) | (a == b) << 1 | ((uint16_t)a > (uint16_t)b) << 2); }
NOINLINE static uint16_t t_sel(uint8_t c, uint16_t a, uint16_t b) { return c & 1 ? a : b; }
NOINLINE static uint16_t t_loop(uint8_t n) { uint16_t s = 1; uint8_t i; for (i = 0; i < n; i++) s = (uint16_t)(s * 3u + i); return s; }
NOINLINE static uint16_t t_div(uint16_t a, uint16_t b) { return (uint16_t)(a / (b | 1) + a % (b | 1)); }
NOINLINE static int16_t t_sdiv(int16_t a, int16_t b) { return (int16_t)(a / ((b & 0x7F) | 1)); }
NOINLINE static uint16_t t_shv(uint16_t a, uint8_t s) { return (uint16_t)((a >> (s & 15)) | (uint16_t)(a << (s & 7))); }
static uint16_t tab[8] = {1, 2, 3, 4, 5, 6, 7, 8};
NOINLINE static uint16_t t_mem(uint8_t i, uint16_t v) { tab[i & 7] = v; return tab[(i + 1) & 7] + tab[i & 7]; }
NOINLINE static uint8_t t_sw(uint8_t k) { switch (k & 7) { case 0: return 9; case 3: return 17; case 5: return 33; default: return 1; } }
NOINLINE static uint8_t t_bool(uint16_t a) { return (uint8_t)(!a) + (uint8_t)(a != 0); }
NOINLINE static uint32_t t_w32(uint32_t a, uint32_t b) { return (a >> 5) + (b << 3) - (a ^ b); }

NOINLINE static uint16_t h0(uint16_t x) { return (uint16_t)(x * 3u) ^ 0x55; }
NOINLINE static uint16_t h1(uint16_t x) { return (uint16_t)(x + 7u); }
static uint16_t (*const HF[2])(uint16_t) = {h0, h1};
NOINLINE static uint16_t t_fp(uint8_t k, uint16_t x) { return (uint16_t)(HF[k & 1](x) + HF[(k >> 1) & 1]((uint16_t)(x ^ 0xFF))); }
NOINLINE static uint32_t t_st(uint16_t p)
{
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)(p * 3u);
    st.b = (int16_t)p;
    st.c = (uint32_t)p << 9 | IN[3];
    return st.c + (uint32_t)st.b + st.a;
}
NOINLINE static uint8_t t_logic(uint8_t a, uint16_t b, uint8_t c) { return (uint8_t)((a && b) || c); }

void run_tests(void)
{
    put16(t_fp(IN[10], in16(11)));
    { uint32_t r = t_st(in16(12)); put16((uint16_t)r); put16((uint16_t)(r >> 16)); }
    put8(t_logic(IN[0] & 1, in16(1) & 0x100, IN[2] & 2));
    uint16_t a = in16(0), b = in16(2);
    put16(t_arith(a, b));
    put8(t_cmp((int16_t)a, (int16_t)b));
    put8(t_cmp((int16_t)b, (int16_t)a));
    put16(t_sel(IN[4], a, b));
    put16(t_loop(IN[5] & 15));
    put16(t_div(a, b));
    put16((uint16_t)t_sdiv((int16_t)a, (int16_t)b));
    put16(t_shv(a, IN[6]));
    put16(t_mem(IN[7], b));
    put8(t_sw(IN[8]));
    put8(t_bool(a & 0xFF00));
    put8(t_bool(0));
    { uint32_t r = t_w32((uint32_t)a << 16 | b, (uint32_t)b << 8 | IN[9]); put16((uint16_t)r); put16((uint16_t)(r >> 16)); }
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
