// RUN: -DT=1 => 24 7e
// RUN: -DT=2 => f0 0f 06 7f 80 01
// RUN: -DT=3 => 92 da 05 ff fb ff
// RUN: -DT=4 => 06 57 7a 7c
// RUN: -DT=5 => fa fe
// RUN: -DT=6 => f1 80
// RUN: -DT=7 => f0 05 7f 80
#include <stdint.h>
/* A local whose address leaves the function or is kept in memory. */
#ifdef __SDCC
#define NI
#else
#define NI __attribute__((noinline))
#endif
#define IN ((volatile __attribute__((address_space(4))) uint8_t *)0x7D00)
#define OUT ((volatile __attribute__((address_space(4))) uint8_t *)0x7C00)
static uint8_t pos;
static void put(uint8_t v) { OUT[pos++] = v; }
struct s { uint8_t a; uint16_t b; uint8_t c[5]; };
#if T == 1 /* &mut scalar to a function that is not inlined */
NI static void inc(uint8_t *p) { *p += IN[2]; }
void run_tests(void) { uint8_t x = IN[0]; inc(&x); put(x); }
#elif T == 2 /* &mut struct */
NI static void fill(struct s *p) { p->a = IN[0]; p->b = IN[1] * 3u; for (uint8_t i = 0; i < 5; i++) p->c[i] = IN[i] + i; }
void run_tests(void) { struct s x; fill(&x); put(x.a); put(x.b); put(x.c[IN[14] & 3]); }
#elif T == 3 /* struct returned by value (hidden result pointer) */
NI static struct s make(uint8_t v) { struct s x; x.a = v; x.b = v * 5u; for (uint8_t i = 0; i < 5; i++) x.c[i] = IN[i]; return x; }
void run_tests(void) { struct s x = make(IN[3]); put(x.a); put(x.b); put(x.c[IN[14] & 3]); }
#elif T == 4 /* slice: pointer + length to a function */
NI static uint8_t sum(const uint8_t *p, uint8_t n) { uint8_t s = 0; while (n--) s = s * 3 + *p++; return s; }
void run_tests(void) { uint8_t a[6]; for (uint8_t i = 0; i < 6; i++) a[i] = IN[i] ^ i; put(sum(a, 6)); put(sum(a + 1, 3)); }
#elif T == 5 /* struct passed by value (byval pointer) */
NI static uint8_t use(struct s x) { return x.a + x.b + x.c[IN[14] & 3]; }
void run_tests(void) { struct s x; x.a = IN[0]; x.b = IN[1]; for (uint8_t i = 0; i < 5; i++) x.c[i] = IN[i]; put(use(x)); }
#elif T == 6 /* address kept in a global */
static uint8_t *keep;
NI static void bump(void) { (*keep)++; }
void run_tests(void) { uint8_t x = IN[0]; keep = &x; bump(); put(x); }
#elif T == 7 /* reference inside a local struct (closure capture, slice iterator) */
struct it { uint8_t *p, *e; };
NI static uint8_t next(struct it *i) { return i->p == i->e ? 0 : *i->p++; }
void run_tests(void) { uint8_t a[4]; for (uint8_t i = 0; i < 4; i++) a[i] = IN[i]; struct it i = {a, a + 4}; put(next(&i)); put(next(&i)); }
#endif
