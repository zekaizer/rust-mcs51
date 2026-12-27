/* Plain pointers that are made of `__generic` ones and walk: the place where two of them meet gets a
   converted pointer. The compiler knows which memory each came from, so one of them can be in CODE. */
// RUN: => 4a 14 13 24 ca 34 77 78 4a 14 13 24 ca 34 77 78
#include "io.h"
typedef unsigned char u8;
#define GENERIC __attribute__((address_space(8)))

static u8 ram[4], other[4];
static const u8 rom[4] = {0x31, 0x32, 0x33, 0x34};
static volatile u8 zero, one = 1, four = 4;
static GENERIC u8 *volatile first;
static GENERIC u8 *volatile second;
static GENERIC u8 *volatile text = (GENERIC u8 *)rom;

NOINLINE static u8 sum(GENERIC u8 *g, u8 n) {
    u8 s = 0;
    for (const u8 *p = (const u8 *)g; n; n--) s += *p++;
    return s;
}

NOINLINE static u8 last(GENERIC u8 *g, u8 n) {
    const u8 *p = (const u8 *)g, *q = p;
    while (--n) if (*++p) q = p;
    return *q;
}

NOINLINE static u8 pick(GENERIC u8 *g, GENERIC u8 *h, u8 which, u8 at) {
    const u8 *p = which ? (const u8 *)g + at : (const u8 *)h + 2;
    return p[one];
}

NOINLINE static void fill(GENERIC u8 *g, u8 v, u8 n) {
    u8 *p = (u8 *)g;
    do *p++ = v++; while (--n);
}

void run_tests(void) {
    for (u8 k = 0; k < 4; k++) { ram[k] = 0x11 + k; other[k] = 0x21 + k; }
    first = (GENERIC u8 *)ram;
    second = (GENERIC u8 *)other;
    put(sum(first, four));
    put(last(first, four));
    put(pick(first, second, one, one));
    put(pick(first, second, zero, one));
    put(sum(text, four));
    put(last(text, four));
    fill(first, 0x77, 2);
    put(ram[0]);
    put(ram[1]);
}
