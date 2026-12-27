/* The tag of a `__generic` pointer that is made of a plain one: the memory that the plain one leads to, which can be behind
   an argument, in a variable, one of two that a condition chooses, or not known. */
// RUN: => 12 22 14 24 14 12 7e 99 32 42 01 00 13 23 12 22 14 24 14 12 7e 99 32 42 01 00 13 23
#include "io.h"
typedef unsigned char u8;
#define GENERIC __attribute__((address_space(8)))
typedef const GENERIC u8 *any;

static volatile u8 zero, one = 1, seven = 7;
static u8 ram[4] = {0x11, 0x12, 0x13, 0x14};
static const u8 rom[4] = {0x21, 0x22, 0x23, 0x24};
static __attribute__((address_space(2))) u8 internal[4];
static __attribute__((address_space(4))) u8 external[4];

NOINLINE static u8 read(any p) { return *p; }
NOINLINE static void write(GENERIC u8 *p, u8 v) { *p = v; }

/* The origin is not in this function. */
NOINLINE static u8 through(const u8 *p) { return read((any)(p + 1)); }
NOINLINE static void put_through(u8 *p, u8 v) { write((GENERIC u8 *)p, v); }

/* Nor is it in this one, and only the condition knows it. */
NOINLINE static u8 chosen(u8 which, u8 at) { return read((any)((which ? rom : ram) + at)); }

/* Out of memory. */
static const u8 *volatile held;
NOINLINE static u8 loaded(void) { return read((any)held); }

/* Out of a number. */
NOINLINE static u8 numbered(uintptr_t address) { return read((any)(const u8 *)address); }

NOINLINE static u8 local(u8 v) {
    u8 here[3];
    for (u8 k = 0; k < 3; k++) here[k] = v + k;
    put_through(here + 1, 0x77);
    return through(here) ^ through(here + 1);
}

NOINLINE static u8 is_null(const u8 *p) { return (any)p == 0; }

/* No array: the compiler that makes the IR takes these pointers for smaller ones. */
static const GENERIC u8 *volatile to_ram = (any)&ram[2];
static const GENERIC u8 *volatile to_rom = (any)&rom[2];

void run_tests(void) {
    ram[0] = 0x11;
    put(through(ram));
    put(through(rom));
    put(chosen(zero, 3));
    put(chosen(one, 3));
    held = ram + 3;
    put(loaded());
    put(numbered((uintptr_t)&ram[1]));
    put(local(seven));
    put_through(ram, 0x99);
    put(ram[0]);
    for (u8 k = 0; k < 4; k++) { internal[k] = 0x30 + k; external[k] = 0x40 + k; }
    put(read((any)&internal[2]));
    put(read((any)&external[2]));
    put(is_null(0));
    put(is_null(ram));
    put(read(to_ram));
    put(read(to_rom));
}
