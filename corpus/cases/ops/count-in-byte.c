// RUN: => ab ea f2 be a8 32 1a e2 59 37 1b e2 8a 8a 6f d1 36 85 c2 94 00 00 00 01 34 00 cb 43 08 00 89 26 c2 a3 07 9b 19 30 5e 1e b3 ed f0 38 af 60 71 bc 00 00 00 01 34 00 69 8f 8b 00 27 b1
// RUN -O2: -O2 => ab ea f2 be a8 32 1a e2 59 37 1b e2 8a 8a 6f d1 36 85 c2 94 00 00 00 01 34 00 cb 43 08 00 89 26 c2 a3 07 9b 19 30 5e 1e b3 ed f0 38 af 60 71 bc 00 00 00 01 34 00 69 8f 8b 00 27 b1
#include "io.h"
/* Loops whose counters are words with about 256 values, which the backend may count in a byte: up, down, over 0, across a
   page, with steps, in 32 bits, with the value used in the loop, behind it and as the start of another loop. */
static uint16_t sum;
NOINLINE static void add(uint16_t v) { sum = (sum << 3 | sum >> 13) ^ v; }
#define UP(NAME, T, FIRST, STEP, END) \
    NOINLINE static void NAME(void) { for (T i = FIRST; i != END; i += STEP) add((uint16_t)(i + (i >> 5))); }
UP(up255, uint16_t, 0, 1, 255)
UP(up256, uint16_t, 0, 1, 256)
UP(up257, uint16_t, 0, 1, 257)
UP(over0, int16_t, -100, 1, 100)
UP(over0_256, int16_t, -128, 1, 128)
UP(over0_257, int16_t, -128, 1, 129)
UP(to0, int16_t, -256, 1, 0)
UP(down, int16_t, 255, -1, -1)
UP(down1, int16_t, 256, -1, 0)
UP(page, uint16_t, 0x7cf0, 1, 0x7d10)
UP(in_page, uint16_t, 0x7c00, 1, 0x7d00)
UP(step3, uint16_t, 3, 3, 255)
UP(step5, int16_t, -30, 5, 230)
UP(up32, uint32_t, 0, 1, 256)
UP(high32, uint32_t, 0x12ff00, 1, 0x130000)
UP(over0_32, int32_t, -20, 1, 30)
UP(wrap, uint16_t, 0xfff0, 1, 16)
/* The test at the top: the value behind the last round is compared as well. */
NOINLINE static void at_top(uint8_t n) {
    for (uint16_t i = 0; i < n; ++i) add(i * 7);
    for (uint16_t i = n; i-- > 0;) add(i ^ 0x155);
}
static uint8_t XDATA table[300];
NOINLINE static uint16_t find(uint8_t v) {
    uint16_t i;
    for (i = 0; i != 256; ++i)
        if (table[i] == v) break;
    return i;                       /* 256 if there is none */
}
NOINLINE static void triangle(void) {
    for (uint16_t i = 1; i != 20; ++i)
        for (uint16_t j = i; j != 0; --j) add(table[j - 1] + i);
}
NOINLINE static uint16_t two_ways_out(void) {
    uint16_t i;
    for (i = 0; i != 200; ++i) {
        uint8_t v = table[i + 40];
        if (v == IN[0] || v == IN[4]) return i;
        add(v);
    }
    return i + 1000;
}
/* Half of the loops in each of the two calls, because `run.py --interrupts` takes its time. */
static uint8_t second;
void run_tests(void) {
    sum = 0;
#define EACH(F) F(); put16(sum);
    if (!second) {
        EACH(up255) EACH(up256) EACH(over0) EACH(over0_256) EACH(to0) EACH(down1) EACH(page) EACH(step3) EACH(up32)
        at_top(0); at_top(1); at_top(255); put16(sum);
    } else {
        EACH(up257) EACH(over0_257) EACH(down) EACH(in_page) EACH(step5) EACH(high32) EACH(over0_32) EACH(wrap)
    }
    second = 1;
    for (uint16_t i = 0; i != 300; ++i) table[i] = i * 5 + (i >> 8);
    table[255] = 0; table[256] = 251;
    put16(find(0)); put16(find(251)); put16(find(4));
    EACH(triangle)
    put16(two_ways_out()); put16(sum);
}
