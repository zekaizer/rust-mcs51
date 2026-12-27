// RUN: -DTEST=1 => 1f 30 30 30 07 32
// RUN: -DTEST=2 => 76 f3 74 26 17 1c 19 dc
// RUN: -DTEST=3 => b0 04 ec 5b 60 00 f2 8b ec 5b 80 3f 00 80 ff ff 00 80 00 80
// RUN: -DTEST=4 => e2 14 06 00 51 f0 fd ff 7b f7 3a c3 99 02 78 56 34 12 01 00 02 00 00 00 ff ff 56 d5 05 00 01 00 01 00 00 00
// RUN: -DTEST=5 => 78 56 34 12 b7 dc 72 10 f2 ff 07 00 02 00 00 08 01 00 00 90 ff ff 00 f0
// RUN: -DTEST=6 => 73 17 00 00 03 00 00 00 c2 0b 00 00 03 00 00 00
// RUN: -DTEST=7 => 82 12 8d 0a a4 04 ed 0f
// RUN: -DTEST=8 => 45 57 80 00
// RUN: -DTEST=9 => 03 03 61 03 0b 29 61 03
// RUN: -DTEST=10 => 0b 08 0a 05 09 08 0a 05
// RUN: -DTEST=11 => 4c 2d 35 12 81 7f 00 80
// RUN: -DTEST=12 => 34 00 52 00
// RUN: -DTEST=13 => 11 80 64 25
// RUN: -DTEST=14 => cc 6d a7 3b fe 7f ff ff
// RUN: -DTEST=15 => 04 06
// RUN: -DTEST=16 => b0 13 78 00
// RUN: -DTEST=17 => d0 80
// RUN: -DTEST=18 => 70 92 0b a8 fe 3b 39 dd 00 00 01 01 5b da 01 00
// RUN: -DTEST=19 => 4c 00 5b f2
/* Differential tests: clang(msp430) -> IR -> t51  vs  SDCC direct.
 * Build one test at a time with -DTEST=n so each image stays small. */
#include <stdint.h>

#ifdef __SDCC
#define XMEM __xdata
#define NOINLINE
#include <string.h>
#define MEMSET memset
#define REENT __reentrant
#else
#define REENT
#define XMEM __attribute__((address_space(4)))
#define NOINLINE __attribute__((noinline))
#define MEMSET __builtin_memset
#endif

#define IN ((volatile XMEM uint8_t *)0x7D00)
#define OUT ((volatile XMEM uint8_t *)0x7C00)

static uint8_t pos;
static void put8(uint8_t v) { OUT[pos++] = v; }
static void put16(uint16_t v) { put8(v); put8(v >> 8); }
static void put32(uint32_t v) { put16(v); put16(v >> 16); }
static uint8_t in8(uint8_t i) { return IN[i]; }
static uint16_t in16(uint8_t i) { return IN[i] | ((uint16_t)IN[i + 1] << 8); }
static uint32_t in32(uint8_t i) { return in16(i) | ((uint32_t)in16(i + 2) << 16); }

#if TEST == 1 /* signed/unsigned 8-bit compares, ashr */
NOINLINE static uint8_t t(int8_t a, int8_t b)
{
    uint8_t r = 0;
    if (a < b) r |= 1;
    if (a < 0) r |= 2;
    if ((uint8_t)a > (uint8_t)b) r |= 4;
    if ((a >> 2) == -4) r |= 8;
    if (a >= -16) r |= 16;
    if (b <= a) r |= 32;
    return r;
}
static void run(void) { put8(t(in8(0), in8(1))); put8(t(in8(1), in8(0))); put8(t(in8(2), in8(2))); }
#endif

#if TEST == 2 /* 16-bit signed add/sub/compare, ternary */
NOINLINE static int16_t t(int16_t a, int16_t b)
{
    int16_t s = a + b, d = a - b;
    return (s > d) ? s : d - 1000;
}
static void run(void)
{
    int16_t a = (int16_t)in16(2) >> 2, b = (int16_t)in16(4) >> 2; /* no int16 overflow */
    put16(t(a, b));
    put16(t(b, a));
}
#endif

#if TEST == 3 /* multiplication */
NOINLINE static uint16_t ta(uint8_t a, uint8_t b) { return (uint16_t)a * b; }
NOINLINE static uint16_t tb(uint16_t a, uint16_t b) { return a * b; }
NOINLINE static uint32_t tc(uint32_t a, uint16_t b) { return a * b; }
NOINLINE static int16_t td(int16_t a, int16_t b) { return a * b; }
static void run(void)
{
    put16(ta(in8(0), in8(1)));
    put16(tb(in16(2), in16(4)));
    put32(tc(in32(6), in16(2)));
    put16(td(in16(2), in16(4)));
}
#endif

#if TEST == 4 /* division and remainder */
NOINLINE static uint16_t ta(uint16_t a, uint16_t b) { return a / b; }
NOINLINE static uint16_t tb(uint16_t a, uint16_t b) { return a % b; }
NOINLINE static int16_t tc(int16_t a, int16_t b) { return a / b; }
NOINLINE static int16_t td(int16_t a, int16_t b) { return a % b; }
NOINLINE static uint32_t te(uint32_t a, uint32_t b) { return a / b + a % b; }
static void run(void)
{
    put16(ta(in16(2), in16(10)));
    put16(tb(in16(2), in16(10)));
    put16(tc(in16(2), in16(10)));
    put16(td(in16(2), in16(10)));
    put16(tc(in16(4), (int16_t)-in16(10)));
    put32(te(in32(6), in16(10)));
    put32(te(in32(6), 0x80000001UL));
}
#endif

#if TEST == 5 /* variable shifts */
NOINLINE static uint32_t ta(uint32_t x, uint8_t n) { return (x << (n & 31)) ^ (x >> ((n + 3) & 31)); }
NOINLINE static int16_t tb(int16_t x, uint8_t n) { return x >> (n & 15); }
static void run(void)
{
    put32(ta(in32(6), in8(12)));
    put32(ta(in32(6), 0));
    put16(tb(in16(2), in8(13)));
    put16(tb(in16(4), in8(13)));
}
#endif

#if TEST == 6 /* arrays of u16 and of structs, initialized globals */
static const uint16_t tab16[8] = {1000, 2000, 3000, 4000, 5000, 6000, 7000, 65535};
struct pt { int16_t x; uint8_t y; int32_t z; };
static struct pt pts[4] = {{1, 2, 3}, {-4, 5, -6}, {7, 8, 9}, {-10, 11, -12}};
NOINLINE static int32_t t(uint8_t i, uint8_t j)
{
    return tab16[i & 7] + pts[j & 3].x + pts[j & 3].y + pts[(j + 1) & 3].z;
}
static void run(void) { put32(t(in8(14), in8(15))); put32(t(7, 3)); }
#endif

#if TEST == 7 /* local array, nested loops, break/continue */
NOINLINE static uint16_t t(uint8_t n)
{
    uint8_t buf[10];
    uint8_t i, j;
    uint16_t acc = 0;
    for (i = 0; i < 10; i++)
        buf[i] = IN[i] ^ i;
    for (i = 0; i < 10; i++) {
        if (buf[i] == 0xFF)
            continue;
        for (j = 0; j < i; j++) {
            if (j > n)
                break;
            acc += buf[j] + i;
        }
    }
    return acc;
}
static void run(void) { put16(t(in8(1) & 7)); put16(t(2)); }
#endif

#if TEST == 8 /* struct copy, memset */
struct blk { uint8_t a[6]; uint16_t b; };
static struct blk gblk;
NOINLINE static uint16_t t(uint8_t s)
{
    struct blk l;
    uint8_t i;
    for (i = 0; i < 6; i++)
        l.a[i] = IN[i] + s;
    l.b = in16(6);
    gblk = l;
    MEMSET(&l, 0, sizeof l);
    return gblk.b + gblk.a[5] + l.a[3];
}
static void run(void) { put16(t(in8(3))); }
#endif

#if TEST == 9 /* dense switch (lookup table) */
NOINLINE static uint8_t t(uint8_t k)
{
    switch (k & 15) {
    case 0: return 11; case 1: return 23; case 2: return 37; case 3: return 41;
    case 4: return 59; case 5: return 61; case 6: return 73; case 7: return 89;
    case 8: return 97;
    default: return 3;
    }
}
static void run(void) { put8(t(in8(5))); put8(t(in8(13))); put8(t(8)); put8(t(15)); }
#endif

#if TEST == 10 /* short-circuit, ternary */
NOINLINE static uint8_t t(uint8_t a, uint8_t b)
{
    uint8_t r = 0;
    if (a && b > 3) r |= 1;
    if (a > 200 || !b) r |= 2;
    r |= (a == b) ? 4 : 8;
    return r;
}
static void run(void) { put8(t(in8(0), in8(1))); put8(t(0, in8(1))); put8(t(in8(1), 0)); put8(t(7, 7)); }
#endif

#if TEST == 11 /* many mixed-width args */
NOINLINE static uint32_t t(uint8_t a, uint16_t b, uint32_t c, int8_t d, int16_t e)
{
    return c + b - a + d * e;
}
static void run(void) { put32(t(in8(0), in16(2), in32(6), in8(0), in16(4))); }
#endif

#if TEST == 12 /* mutable global state across calls */
static uint16_t counter;
NOINLINE static void bump(uint8_t v)
{
    counter += v;
    if (counter > 300)
        counter -= 300;
}
static void run(void)
{
    uint8_t i;
    for (i = 0; i < 12; i++)
        bump(in8(i));
    put16(counter);
}
#endif

#if TEST == 13 /* bitfields */
struct bf { uint8_t a : 3; uint8_t b : 4; uint8_t c : 1; };
static struct bf gbf;
NOINLINE static uint8_t t(uint8_t v)
{
    gbf.a = v;
    gbf.b = v >> 3;
    gbf.c = v >> 7;
    return gbf.a + gbf.b * 2 + gbf.c * 100;
}
static void run(void) { put8(t(in8(5))); put8(t(in8(0))); }
#endif

#if TEST == 14 /* min / max / abs */
NOINLINE static int16_t t(int16_t a, int16_t b)
{
    int16_t m = a < b ? a : b;
    uint16_t M = (uint16_t)a > (uint16_t)b ? (uint16_t)a : (uint16_t)b;
    int16_t ab = a < 0 ? -a : a;
    return m ^ M ^ ab;
}
static void run(void) { put16(t(in16(2), in16(4))); put16(t(in16(4), in16(2))); }
#endif

#if TEST == 15 /* pointer walk, do-while */
NOINLINE static uint8_t t(void)
{
    volatile XMEM uint8_t *p = IN;
    uint8_t c = 0;
    do {
        c += (*p & 1);
        p++;
    } while (p != IN + 12);
    return c;
}
static void run(void) { put8(t()); }
#endif

#if TEST == 16 /* recursion (SDCC side needs __reentrant) */
NOINLINE static uint16_t fact(uint8_t n) REENT { return n <= 1 ? 1 : n * fact(n - 1); }
static void run(void) { put16(fact(in8(10) & 7)); }
#endif

#if TEST == 17 /* function pointer: expected to be rejected by t51 */
static uint8_t f1(uint8_t x) { return x + 1; }
static uint8_t f2(uint8_t x) { return x * 3; }
static uint8_t (*const ops[2])(uint8_t) = {f1, f2};
static void run(void) { put8(ops[in8(1) & 1](in8(0))); }
#endif

#if TEST == 18 /* function pointers: as argument, in a mutable table, 2 args + u16 ret */
typedef uint16_t (*op2)(uint16_t, uint8_t) REENT;
NOINLINE static uint16_t o_add(uint16_t a, uint8_t b) REENT { return a + b; }
NOINLINE static uint16_t o_shl(uint16_t a, uint8_t b) REENT { return a << (b & 15); }
NOINLINE static uint16_t o_mix(uint16_t a, uint8_t b) REENT { return (a ^ 0x5A5A) - b * 3; }
static op2 tbl[3] = {o_add, o_shl, o_mix};
NOINLINE static uint16_t apply(op2 f, uint16_t a, uint8_t b) { return f(a, b) + 1; }
static void run(void)
{
    uint8_t i;
    tbl[in8(1) % 3] = o_mix; /* table is written: stays in XDATA */
    for (i = 0; i < 3; i++)
        put16(apply(tbl[(in8(i) + i) % 3], in16(2 + i), in8(5 + i)));
    put16(apply(o_shl, in16(4), 3));
}
#endif

#if TEST == 19 /* mutual recursion: soft-stack frames in t51, __reentrant in SDCC */
NOINLINE static uint16_t odd(uint8_t n) REENT;
NOINLINE static uint16_t even(uint8_t n) REENT { return n == 0 ? 1 : odd(n - 1) + n; }
NOINLINE static uint16_t odd(uint8_t n) REENT { return n == 0 ? 0 : even(n - 1) * 3; }
static void run(void) { put16(even(in8(10) & 31)); }
#endif

void run_tests(void) { run(); }
