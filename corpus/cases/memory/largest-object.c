// RUN: => 40 20 80 01 01 01 00 00 7f 80 ff
// An object of 128 bytes, the most that internal RAM holds, up to its end. The offset of the end is negative in an index
// of eight bits, but an address inside is still below it.
#include "io.h"

static struct { uint8_t bytes[126]; uint16_t last; } all;
#define END ((uint8_t *)&all + sizeof all)

NOINLINE static void fill(uint8_t *end, uint8_t v) { for (uint8_t *p = all.bytes; p < end; ++p) *p = v++; }
NOINLINE static uint16_t sum(void) { uint16_t s = 0; for (uint8_t *p = all.bytes; p != END; ++p) s += *p; return s; }
NOINLINE static uint8_t length(uint8_t *from) { uint8_t n = 0; while (from < END) ++from, ++n; return n; }
NOINLINE static uint8_t below(uint8_t i) { return (uint8_t *)&all + i < END; }
NOINLINE static uint8_t inside(uint8_t *p) { return p >= all.bytes && p < END; }
NOINLINE static uint16_t last(void) { return all.last; }

void run_tests(void) {
    uint8_t zero = IN[0] ^ IN[0];
    fill(END, zero + 1);
    put16(sum());
    put(length(all.bytes + zero));
    put(below(zero)); put(below(zero + 127)); put(inside(all.bytes + zero)); put(inside(END + zero)); put(below(zero + 128));
    put16(last());
    fill(all.bytes + 1, 0xff);
    put(all.bytes[zero]);
}
