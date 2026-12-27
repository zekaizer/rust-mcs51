// RUN: => f0 6a f0 6a c7 cd 1a cf 96 87 c9 60 2e 77 81 db 20 fc
// All comparisons of 9 floats with each other: both zeros, the smallest number, 1, -1, 250, both infinities, and NaN.
// The runtime library called itself without end: LLVM took the test for NaN in __unordsf2 for a comparison of floats
// and called __unordsf2 for it.
// Expected: for each number, the masks of the 9 results as a number of base 7, modulo 2^16.
#include "io.h"

static const uint32_t bits[] = {0x00000000, 0x80000000, 0x00000001, 0x3f800000, 0xbf800000,
                                0x437a0000, 0x7f800000, 0xff800000, 0x7fc00000};

NOINLINE static float number(uint8_t i) { union { uint32_t bits; float f; } u = {bits[i]}; return u.f; }
NOINLINE static uint8_t compare(float a, float b) {
    return (a < b) | (a <= b) << 1 | (a > b) << 2 | (a >= b) << 3 | (a == b) << 4 | (a != b) << 5;
}

void run_tests(void) {
    for (uint8_t i = 0; i < 9; i++) {
        uint16_t row = 0;
        for (uint8_t k = 0; k < 9; k++) row = row * 7 + compare(number(i), number(k));
        put16(row);
    }
}
