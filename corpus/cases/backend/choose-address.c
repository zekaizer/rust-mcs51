// RUN: -DT=1 => 0a 1b 2c 3d 4e  0a 1b 2c 3d 4e
// RUN: -DT=2 => 0b 0b 1b 1b 2b 2b 2b 35  0b 0b 1b 1b 2b 2b 2b 35
// RUN: -DT=3 => 01 04 10 40  00 a5 80  01 04 10 40  00 a5 80
// RUN: -DT=4 => 12 34 16  12 34 16
// RUN: -DT=5 => 15 26 35 b7 11 13 11 13  15 26 35 b7 11 13 11 13
// The address of a register or a bit is part of the instruction. The optimizer joins accesses to several of them into
// one behind a phi or a select, and the program can choose one itself.
#include "io.h"
typedef unsigned char u8;
typedef volatile __attribute__((address_space(7))) u8 sfr;
typedef volatile __attribute__((address_space(6))) u8 bit;
typedef __attribute__((address_space(1))) u8 data;
#define SFR(address) (*(sfr *)(address))
#define BIT(address) (*(bit *)(address))
#define T2L SFR(0xCA) /* four registers in a row that hold any value: the reload and the count of timer 2 */
#define T2H SFR(0xCB)
#define C2L SFR(0xCC)
#define C2H SFR(0xCD)
#define P1 SFR(0x90)
#define P1_(n) BIT(0x90 + (n))
#if T == 1 /* an access in each branch */
NOINLINE static void set(u8 n, u8 v)
{
    switch (n) {
    case 0: T2L = v; break;
    case 1: T2H = v; break;
    case 2: C2L = v; break;
    case 3: C2H = v; break;
    default: P1 = v;
    }
}
NOINLINE static u8 get(u8 n)
{
    switch (n) {
    case 0: return T2L;
    case 1: return T2H;
    case 2: return C2L;
    case 3: return C2H;
    default: return P1;
    }
}
void run_tests(void)
{
    for (u8 n = 0; n < 5; n++) set(n, n * 0x11 + 0x0a);
    for (u8 n = 0; n < 5; n++) put(get(n));
}
#elif T == 2 /* a pointer that the program chooses, behind other work and in a loop */
NOINLINE static void both(u8 n, u8 v)
{
    sfr *r = n == 0 ? &T2L : n == 1 ? &C2L : &P1;
    *r = v | 1;
    *r |= 2;
    put(*r ^ (n & 0));
}
NOINLINE static u8 count(u8 n, u8 turns)
{
    sfr *r = n == 0 ? &T2L : n == 1 ? &C2L : &P1;
    while (turns--) *r = *r + 1;
    return *r - 3;
}
/* Another register from the second turn on. */
NOINLINE static u8 sum(u8 turns)
{
    sfr *r = &T2L;
    u8 s = 0;
    do {
        s += *r;
        r = &T2H;
    } while (--turns);
    return s;
}
void run_tests(void)
{
    for (u8 n = 0; n < 3; n++) {
        both(n, n * 0x10 + 8);
        put(count(n, 3));
    }
    put(P1 - 3);
    T2L = 0x05;
    T2H = 0x10;
    put(sum(4));
}
#elif T == 3 /* bits */
NOINLINE static void raise(u8 n)
{
    switch (n) {
    case 0: P1_(0) = 1; break;
    case 1: P1_(2) = 1; break;
    case 2: P1_(4) = 1; break;
    default: P1_(6) = 1;
    }
}
NOINLINE static u8 low(u8 n) { return n ? P1_(1) : P1_(3); }
/* The bits of `v` one after the other to one of two pins, as a driver of a bus does. */
NOINLINE static u8 shift(u8 n, u8 v)
{
    bit *pin = n ? &P1_(5) : &P1_(7);
    u8 seen = 0;
    for (u8 i = 0; i < 8; i++) {
        *pin = v & 1;
        v >>= 1;
        seen = seen >> 1 | (n ? P1_(5) : P1_(7)) << 7;
    }
    return seen;
}
void run_tests(void)
{
    for (u8 n = 0; n < 4; n++) {
        P1 = 0;
        raise(n);
        put(P1);
    }
    put(low(0) | low(1));
    put(shift(1, 0xa5));
    put(shift(0, 0xa5) & 0x80);
}
#elif T == 4 /* a function that the compiler puts into its callers, or not */
static u8 read(u8 which) { return which ? C2L : C2H; }
void run_tests(void)
{
    C2L = 0x12;
    C2H = 0x34;
    put(read(1));
    put(read(0));
    C2L = 0x16;
    put(read(IN[0] | 1));
}
#elif T == 5 /* lower internal RAM, where an address at run time is possible */
static data one, two, some[4];
NOINLINE static void store(data *at, u8 v) { *at = v; }
NOINLINE static u8 load(u8 n) { return some[n]; }
NOINLINE static void either(u8 n, u8 v) { *(n ? &one : &two) = v; }
NOINLINE static u8 pick(u8 n) { return n ? one : two; }
void run_tests(void)
{
    store(&one, 0x15);
    store(&two, 0x26);
    for (u8 n = 0; n < 4; n++) store(&some[n], 0x35 + n * 0x82);
    put(one);
    put(two);
    put(load(0));
    put(load(1));
    either(1, 0x11);
    either(0, 0x13);
    put(one);
    put(two);
    put(pick(1));
    put(pick(0));
}
#endif
