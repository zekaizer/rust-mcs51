/* Vectors, atomics and inline asm (asm has a C twin for the host oracle). */
#include <stdint.h>
#include <stdatomic.h>
#ifdef HOST
static uint8_t host_in[16], host_out[64];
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

typedef uint8_t v4 __attribute__((vector_size(4)));
typedef uint16_t v2 __attribute__((vector_size(4)));
NOINLINE static v4 vops(v4 a, v4 b) { return (a + b) ^ (v4){1, 2, 3, 4}; }
NOINLINE static v2 vmul(v2 a, v2 b) { return a * b - (v2){7, 9}; }
NOINLINE static uint8_t vshuf(v4 a)
{
    v4 s = __builtin_shufflevector(a, a, 3, 2, 1, 0);
    return (uint8_t)(s[0] + s[3] * 2);
}
NOINLINE static v4 vcmp(v4 a, v4 b) { return (v4)(a > b) & 1; }

static _Atomic uint16_t c16;
static _Atomic uint8_t c8;
NOINLINE static uint16_t at_inc(void) { return c16++; }
NOINLINE static uint8_t at_xchg(uint8_t v) { return atomic_exchange_explicit(&c8, v, memory_order_seq_cst); }
NOINLINE static uint8_t at_cas(uint16_t e, uint16_t n) { return (uint8_t)atomic_compare_exchange_strong_explicit(&c16, &e, n, memory_order_seq_cst, memory_order_seq_cst); }
NOINLINE static uint16_t at_or(uint16_t m) { return atomic_fetch_or_explicit(&c16, m, memory_order_seq_cst); }

NOINLINE static uint8_t asm_inc(uint8_t x)
{
    uint8_t r;
#ifdef HOST
    r = (uint8_t)(x + 1 + 5);
#else
    __asm__ volatile("mov a,%1\n\tinc a\n\tadd a,%2\n\tmov %0,a" : "=r"(r) : "r"(x), "i"(5));
#endif
    return r;
}
NOINLINE static uint8_t asm_bytes(uint16_t x)
{
    uint8_t r;
#ifdef HOST
    r = (uint8_t)((x & 0xFF) + (x >> 8));
#else
    __asm__ volatile("mov a,%1\n\tadd a,(%1+1)\n\tmov %0,a" : "=r"(r) : "r"(x));
#endif
    return r;
}
NOINLINE static void asm_nop(void)
{
#ifndef HOST
    __asm__ volatile("nop\n\tnop");
#endif
}

void run_tests(void)
{
    v4 a = {IN[0], IN[1], IN[2], IN[3]}, b = {IN[4], IN[5], IN[6], IN[7]};
    v2 p = {(uint16_t)(IN[8] | IN[9] << 8), (uint16_t)(IN[10] | IN[11] << 8)};
    v4 r = vops(a, b), c = vcmp(a, b);
    v2 m = vmul(p, (v2){3, (uint16_t)IN[12]});
    uint8_t i;
    for (i = 0; i < 4; i++) put8(r[i]);
    for (i = 0; i < 4; i++) put8(c[i]);
    put16(m[0]);
    put16(m[1]);
    put8(vshuf(a));
    c16 = (uint16_t)(IN[13] | IN[14] << 8);
    put16(at_inc());
    put16(at_inc());
    c8 = IN[15];
    put8(at_xchg(IN[0]));
    put8(c8);
    put8(at_cas((uint16_t)(c16 + 0), 0x1234));
    put8(at_cas(0x5555, 0x4321));
    put16(at_or(0x0F00));
    put16(c16);
    asm_nop();
    put8(asm_inc(IN[3]));
    put8(asm_bytes((uint16_t)(IN[4] | IN[5] << 8)));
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
