/* A `__generic` pointer that the program did not make becomes a plain one. That leads to the RAM of plain pointers, with
   and without a step before the access. */
// RUN: => 11 13 12 14 4a 12 5a 5b 11 13 12 14 4a 12 5a 5b
#include "io.h"
typedef unsigned char u8;
#define GENERIC __attribute__((address_space(8)))
#define IDATA __attribute__((address_space(2)))

/* No variable, as the compiler knows where these lead to: free addresses in XDATA and in internal RAM. */
#define BYTES ((volatile u8 *)0xF0)
#define POINTER ((volatile u8 *)0xF8)
#define OUTSIDE (*(GENERIC u8 *volatile *)0xF8)

static volatile u8 one = 1;

/* The third byte of a pointer that names the memory of plain pointers. */
static u8 tag(void) {
    for (u8 k = 1; k < 3; k++) {
        BYTES[0] = k;
        if (*(volatile IDATA u8 *)0xF0 != k) return 0x00;
    }
    return 0x40;
}

NOINLINE static u8 direct(GENERIC u8 *g) { return *(u8 *)g; }
NOINLINE static u8 behind(GENERIC u8 *g) { return ((u8 *)g)[2]; }
NOINLINE static u8 at(GENERIC u8 *g, u8 i) { return ((u8 *)g)[i]; }
NOINLINE static void put_at(GENERIC u8 *g, u8 i, u8 v) { ((u8 *)g)[i] = v; }
NOINLINE static u8 plain(const u8 *p) { return *p; }

NOINLINE static u8 sum(GENERIC u8 *g, u8 n) {
    u8 s = 0;
    for (const u8 *p = (const u8 *)g; n; n--) s += *p++;
    return s;
}

void run_tests(void) {
    POINTER[2] = tag();
    POINTER[0] = 0xF0;
    POINTER[1] = POINTER[3] = 0;
    for (u8 k = 0; k < 4; k++) BYTES[k] = 0x11 + k;
    put(direct(OUTSIDE));
    put(behind(OUTSIDE));
    put(at(OUTSIDE, one));
    put(at(OUTSIDE, one + 2));
    put(sum(OUTSIDE, one + 3));
    put(plain((u8 *)OUTSIDE + one));
    *(u8 *)OUTSIDE = 0x5A;
    put_at(OUTSIDE, one, 0x5B);
    put(BYTES[0]);
    put(BYTES[1]);
}
