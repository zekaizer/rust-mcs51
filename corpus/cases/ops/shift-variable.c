// RUN: => 00 00 e6 57 a0 46 d1 9d a6 52 84 06 84 06 e8 cf 00 00 a5 ea c0 8c c0 8c a7 49 a6 2c a6 2c 53 f8
// RUN -O2: -O2 => 00 00 e6 57 a0 46 d1 9d a6 52 84 06 84 06 e8 cf 00 00 a5 ea c0 8c c0 8c a7 49 a6 2c a6 2c 53 f8
#include "io.h"
/* Shifts of a byte and a word by every amount that is allowed: 0, and for a byte that was widened to an int also 8 to 15,
   which leave zeros or signs. Value and amount are used again behind the shift. */
static uint16_t sum;
static void add(uint16_t v) { sum = (sum << 3 | sum >> 13) ^ v; }
NOINLINE static uint8_t bit(uint8_t n) { return 1 << (n & 7); }
NOINLINE static uint8_t high_bit(uint8_t n) { return 0x80 >> (n & 7); }
NOINLINE static uint8_t shl8(uint8_t x, uint8_t n) { return x << n; }
NOINLINE static uint8_t srl8(uint8_t x, uint8_t n) { return x >> n; }
NOINLINE static uint8_t sra8(uint8_t x, uint8_t n) { return (int8_t)x >> n; }
NOINLINE static uint16_t shl16(uint16_t x, uint8_t n) { return x << n; }
NOINLINE static uint16_t srl16(uint16_t x, uint8_t n) { return x >> n; }
NOINLINE static uint16_t sra16(uint16_t x, uint8_t n) { return (int16_t)x >> n; }
NOINLINE static uint16_t again(uint16_t x, uint8_t n) { return (uint16_t)(x << n) + (x >> n) + (uint8_t)(x << n) + x + n; }
#define ALL(F, T) \
    sum = 0; \
    for (uint8_t i = 0; i != 15; ++i) \
        for (uint8_t n = 0; n != 16; ++n) \
            add(F((T)in16(i), n)); \
    put16(sum);
void run_tests(void) {
    sum = 0;
    for (uint8_t n = 0; n != 16; ++n) { add(bit(n)); add(high_bit(n)); }
    put16(sum);
    ALL(shl8, uint8_t) ALL(srl8, uint8_t) ALL(sra8, uint8_t) ALL(shl16, uint16_t) ALL(srl16, uint16_t) ALL(sra16, uint16_t)
    ALL(again, uint16_t)
}
