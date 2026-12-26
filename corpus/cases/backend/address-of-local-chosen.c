// RUN: -DT=1 => f0 77 77 80
// RUN: -DT=2 => a8 3c 80 00
// RUN: -DT=3 => 0c 3a 89 87
// RUN: -DT=4 => f0 a8 fd a3
#include <stdint.h>
/* The address of a local chosen by a condition. Stays inside the function. */
#define IN ((volatile __attribute__((address_space(4))) uint8_t *)0x7D00)
#define OUT ((volatile __attribute__((address_space(4))) uint8_t *)0x7C00)
#ifdef __SDCC
#define NI
#else
#define NI __attribute__((noinline))
#endif
static uint8_t pos;
static void put(uint8_t v) { OUT[pos++] = v; }
#if T == 1 /* element of one local array */
NI static uint8_t f(uint8_t c, uint8_t k)
{
    uint8_t a[4];
    for (uint8_t j = 0; j < 4; j++) a[j] = IN[j];
    uint8_t *p = c ? &a[1] : &a[0];
    *p = 0x77;
    return a[k & 3];
}
void run_tests(void) { put(f(IN[1] & 1, 0)); put(f(IN[1] & 1, 1)); }
#elif T == 2 /* one of two locals, as Rust min/max and cmp::max_by do with references */
NI static uint8_t f(uint8_t i)
{
    uint8_t a[3], b[3];
    for (uint8_t j = 0; j < 3; j++) { a[j] = IN[j]; b[j] = IN[j + 3]; }
    uint8_t *p = IN[1] > IN[4] ? a : b;
    return p[i] + 1;
}
void run_tests(void) { put(f(IN[14] & 1)); put(f(2)); }
#elif T == 3 /* a local or a global */
static uint8_t g[3] = {9, 8, 7};
NI static uint8_t f(uint8_t i)
{
    uint8_t a[3];
    for (uint8_t j = 0; j < 3; j++) a[j] = IN[j];
    uint8_t *p = (IN[1] & 1) ? a : g;
    p[1]++;
    return p[i] + a[1];
}
void run_tests(void) { put(f(IN[14] & 1)); put(f(2)); }
#elif T == 4 /* a pointer that walks over a local (phi) */
NI static uint8_t f(uint8_t n)
{
    uint8_t a[5], s = 0;
    for (uint8_t j = 0; j < 5; j++) a[j] = IN[j];
    for (uint8_t *p = a, *e = a + n; p != e; p++) s = s * 3 + *p;
    return s;
}
void run_tests(void) { put(f(IN[14] & 3)); put(f(5)); }
#endif
