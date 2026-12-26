// RUN: => 77 a3 71 07 f7 e9 3f de 94 ca 56 ae c1 28 a5 a1 b2 59 fb 37 a2 ea 92 49 6e 3f 0e 1b 00 00 0f 56 85 09 48 94 4b c5 3f de 2f 64 15 94 c9 01 bc db 82 0a 89 df 7e 11 92 49 6e 3f 0e 1b 00 00 ba b3
// Arrays and tables of every element size behind an index. The arrays are longer than a page, so the carry from the low
// byte of the address into the high one is needed for some elements and not for others. The expected bytes come from the
// same source built for the host.
#include "io.h"
#ifdef HOST
#define CODE
#else
#define CODE __attribute__((address_space(5)))
#endif
#define N 300
struct odd { uint8_t a; uint16_t b; uint8_t c, d; }; // 5 bytes
struct row { uint8_t v[8]; };

static XDATA uint8_t b8[N], other[N];
static XDATA uint16_t b16[256];
static XDATA uint32_t b32[256];
static XDATA struct odd odd[60];
static XDATA struct row row[40];
static uint8_t near[40];    // in the memory of plain pointers, which can be too small for the rest
static uint16_t near16[12];

#define T4(n) (uint8_t)((n) * 7 + 3), (uint8_t)((n) * 11 ^ 0x5a), (uint8_t)((n) + 0x80), (uint8_t)((n) >> 1 ^ 0xc3)
#define T16(n) T4(n), T4((n) + 1), T4((n) + 2), T4((n) + 3)
#define T64(n) T16(n), T16((n) + 4), T16((n) + 8), T16((n) + 12)
#define W4(n) (uint16_t)((n) * 4111u), (uint16_t)((n) * 257u ^ 0x1234), (uint16_t)((n) + 0x7f80), (uint16_t)~((n) * 3u)
#define W16(n) W4(n), W4((n) + 1), W4((n) + 2), W4((n) + 3)
#define W64(n) W16(n), W16((n) + 4), W16((n) + 8), W16((n) + 12)
#define L4(n) (n) * 0x01020304ul, (n) ^ 0xdeadbeeful, (n) + 0x00fffff0ul, ~((n) * 0x10101ul)
#define L16(n) L4(n + 0ul), L4(n + 1ul), L4(n + 2ul), L4(n + 3ul)
static const CODE uint8_t t8[320] = {T64(0), T64(16), T64(32), T64(48), T64(64)};
static const CODE uint16_t t16[256] = {W64(0), W64(16), W64(32), W64(48)};
static const CODE uint32_t t32[64] = {L16(0), L16(4), L16(8), L16(12)};

static uint16_t sum;
static void add(uint8_t v) { sum = (uint16_t)(sum << 1 | sum >> 15) ^ v; }
static void add16(uint16_t v) { add(v); add(v >> 8); }
static void add32(uint32_t v) { add16(v); add16(v >> 16); }
static void done(void) { put16(sum); sum = 0; }

NOINLINE static uint8_t rd8(uint8_t i) { return b8[i]; }
NOINLINE static uint8_t rd8_past(uint8_t i) { return b8[i + 40]; }
NOINLINE static uint8_t rd8_word(uint16_t i) { return b8[i]; }
NOINLINE static uint8_t rd8_signed(int8_t i) { return b8[i + 130]; }
NOINLINE static uint8_t rd8_mask(uint8_t i) { return b8[(i & 63) + 220]; }
NOINLINE static uint8_t rd8_mask_word(uint16_t i) { return b8[(i & 0x7f) + 150]; }
NOINLINE static uint8_t rd8_next(uint8_t i) { return b8[i] - b8[i + 1]; }
NOINLINE static uint8_t rd8_two(uint8_t i) { return b8[i] ^ other[i]; }
NOINLINE static uint8_t rd8_sum(uint8_t i, uint8_t j) { return b8[(uint8_t)(i + j)]; }
NOINLINE static uint8_t rd8_wide_sum(uint8_t i, uint8_t j) { return b8[(uint16_t)(i & 0x3f) + j]; }
NOINLINE static void wr8(uint8_t i, uint8_t v) { b8[i] = v; }
NOINLINE static void wr8_const(uint8_t i) { b8[i + 7] = 0x55; }
NOINLINE static void wr8_volatile(uint8_t i, uint8_t v) { ((volatile XDATA uint8_t *)b8)[i] = v; ((volatile XDATA uint8_t *)b8)[i] += 1; }
NOINLINE static void rmw8(uint8_t i, uint8_t v) { b8[i] ^= v; b8[i]++; }
NOINLINE static void copy8(uint8_t i) { other[i] = b8[i]; }
NOINLINE static uint8_t swap8(uint8_t i, uint8_t v) { uint8_t old = b8[i]; b8[i] = v; return old; }
NOINLINE static uint8_t through(const XDATA uint8_t *p, uint8_t i) { return p[i]; }
NOINLINE static uint8_t through_signed(const XDATA uint8_t *p, int8_t i) { return p[i]; }
NOINLINE static uint8_t through_back(const XDATA uint8_t *p, uint8_t i) { return p[-(int16_t)i]; }
NOINLINE static void store_through(XDATA uint8_t *p, uint8_t i, uint8_t v) { p[i] = v; }
NOINLINE static uint16_t rd16(uint8_t i) { return b16[i]; }
NOINLINE static uint16_t rd16_mask(uint8_t i) { return b16[i & 15]; }
NOINLINE static uint16_t rd16_word(uint16_t i) { return b16[i]; }
NOINLINE static uint16_t rd16_through(const XDATA uint16_t *p, uint8_t i) { return p[i]; }
NOINLINE static uint8_t rd16_high(uint8_t i) { return b16[i] >> 8; }
NOINLINE static void wr16(uint8_t i, uint16_t v) { b16[i] = v; }
NOINLINE static void rmw16(uint8_t i, uint16_t v) { b16[i] += v; }
NOINLINE static uint32_t rd32(uint8_t i) { return b32[i]; }
NOINLINE static void wr32(uint8_t i, uint32_t v) { b32[i] = v; }
NOINLINE static uint8_t rd_odd(uint8_t i) { return odd[i].a ^ odd[i].d; }
NOINLINE static uint16_t rd_odd16(uint8_t i) { return odd[i].b; }
NOINLINE static void wr_odd(uint8_t i, uint8_t v) { odd[i].c = v; odd[i].a = v + 1; }
NOINLINE static uint8_t rd_row(uint8_t i, uint8_t j) { return row[i].v[j & 7]; }
NOINLINE static uint8_t rd_row_const(uint8_t i) { return row[i].v[1] + row[i].v[2] + row[i].v[7]; }
NOINLINE static uint8_t rd_near(uint8_t i) { return near[i] + near[i & 31]; }
NOINLINE static void wr_near(uint8_t i, uint8_t v) { near[i] = v; }
NOINLINE static uint16_t rd_near16(uint8_t i) { return near16[i]; }
NOINLINE static void wr_near16(uint8_t i, uint16_t v) { near16[i] = v; }
NOINLINE static uint8_t rt8(uint8_t i) { return t8[i]; }
NOINLINE static uint8_t rt8_past(uint8_t i) { return t8[i + 60]; }
NOINLINE static uint8_t rt8_signed(int8_t i) { return t8[i + 128]; }
NOINLINE static uint8_t rt8_word(uint16_t i) { return t8[i]; }
NOINLINE static uint8_t rt8_mask(uint16_t i) { return t8[i & 0xff]; }
NOINLINE static uint8_t rt8_next(uint8_t i) { return t8[i] - t8[i + 1]; }
NOINLINE static uint8_t rt8_through(const CODE uint8_t *p, uint8_t i) { return p[i]; }
NOINLINE static uint8_t rt8_twice(uint8_t i) { return t8[t8[i]]; }
NOINLINE static uint8_t rt8_store(uint8_t i) { b8[i] = t8[i]; return t8[i] ^ 1; }
NOINLINE static uint16_t rt16(uint8_t i) { return t16[i]; }
NOINLINE static uint16_t rt16_mask(uint8_t i) { return t16[i & 127]; }
NOINLINE static uint16_t rt16_past(uint8_t i) { return t16[(i & 63) + 150]; }
NOINLINE static uint16_t rt16_through(const CODE uint16_t *p, uint8_t i) { return p[i]; }
NOINLINE static uint32_t rt32(uint8_t i) { return t32[i & 63]; }
NOINLINE static uint8_t loop(uint8_t n) {
    uint8_t r = 0;
    for (uint8_t i = 0; i != n; i++) { r = r * 3 + b8[i]; r ^= t8[i]; }
    return r;
}

void run_tests(void) {
    static const CODE uint8_t edges[] = {0, 1, 2, 63, 64, 126, 127, 128, 129, 254, 255};
    uint8_t a = IN[0], b = IN[1];
    uint16_t w = in16(2);
    uint32_t l = in16(4);
    XDATA uint8_t *p = b8, *q = other;
    for (uint16_t i = N; i; i--) { *p++ = a; *q++ = b; a += 5; b += 3; }
    XDATA uint16_t *p16 = b16;
    XDATA uint32_t *p32 = b32;
    for (uint16_t i = 256; i; i--) { *p16++ = w; *p32++ = l; w += 771; l += 0x01030507ul; }
    p = (XDATA uint8_t *)odd;
    for (uint16_t i = sizeof odd; i; i--) { *p++ = a; a += 7; }
    p = (XDATA uint8_t *)row;
    for (uint16_t i = sizeof row; i; i--) { *p++ = b; b += 11; }
    for (uint8_t i = 0; i < 40; i++) wr_near(i, i * 9 + IN[9]);
    for (uint8_t i = 0; i < 12; i++) wr_near16(i, i * 1000u + in16(10));
#define EACH for (uint8_t k = 0, i; k < sizeof edges && (i = edges[k], 1); k++)
    EACH { add(rd8(i)); add(rd8_past(i)); add(rd8_word(i + 44u)); add(rd8_signed(i)); } done();
    EACH { add(rd8_mask(i)); add(rd8_mask_word(i)); add(rd8_next(i)); add(rd8_two(i)); } done();
    EACH { add(rd8_sum(i, 3)); add(rd8_wide_sum(i, i / 2)); } done();
    EACH { wr8(i, k); wr8_const(i); add(swap8(i, k + 9)); wr8_volatile(i, k); rmw8(i, 0x18); copy8(i); add(other[i]); } done();
    EACH { add(through(b8, i)); add(through(b8 + 44, i)); add(through_signed(b8 + 128, i)); add(through_back(b8 + 299, i)); } done();
    EACH store_through(b8 + 33, i, i + 1);
    p = b8;
    for (uint16_t i = N; i; i--) add(*p++);
    done();
    EACH { add16(rd16(i)); add16(rd16_mask(i)); add16(rd16_word(i)); add16(rd16_through(b16, i)); add(rd16_high(i)); } done();
    EACH { wr16(i, i * 1027u); rmw16(i, 0x01ff); wr32(i, i * 0x10203ul); }
    p16 = b16;
    for (uint16_t i = 256; i; i--) add16(*p16++);
    EACH { add32(rd32(i)); add32(rd32(i ^ 85)); } done();
    for (uint8_t i = 0; i < 60; i += 7) { wr_odd(i, i * 3); add(rd_odd(i)); add16(rd_odd16(i)); add(odd[i].c); } done();
    for (uint8_t i = 0; i < 40; i += 3) { add(rd_row(i, i)); add(rd_row_const(i)); add(rd_near(i)); } done();
    for (uint8_t i = 0; i < 12; i++) add16(rd_near16(i));
    done();
    EACH { add(rt8(i)); add(rt8_past(i)); add(rt8_signed(i)); add(rt8_word(i + 64u)); add(rt8_mask(i + 0x300u)); } done();
    EACH { add(rt8_next(i)); add(rt8_through(t8 + 64, i)); add(rt8_twice(i)); add(rt8_store(i)); add(b8[i]); } done();
    EACH { add16(rt16(i)); add16(rt16_mask(i)); add16(rt16_past(i)); add16(rt16_through(t16, i)); add32(rt32(i)); } done();
    put(loop(0)); put(loop(1)); put(loop(200)); put(loop(255));
}
