// RUN: => 30 d0 62 6b b1 fb 8b 1d af aa cb 26 06 fc 38 0f
// RUN -O2: -O2 => 30 d0 62 6b b1 fb 8b 1d af aa cb 26 06 fc 38 0f
#include "io.h"
/* Every shift of a byte by a constant, alone and next to a mask. The way depends on the constant. */
static uint16_t sum;
static void add(uint8_t v) { sum = (sum << 3 | sum >> 13) ^ v; }
#define SHL(K) NOINLINE static uint8_t shl##K(uint8_t x) { return x << K; }
#define SRL(K) NOINLINE static uint8_t srl##K(uint8_t x) { return x >> K; }
#define SRA(K) NOINLINE static uint8_t sra##K(uint8_t x) { return (int8_t)x >> K; }
#define MASK(K) NOINLINE static uint8_t mask##K(uint8_t x) { return (x << K & 0x5a) | (x >> K & 0x25); }
#define EACH(F) F(1) F(2) F(3) F(4) F(5) F(6) F(7)
EACH(SHL) EACH(SRL) EACH(SRA) EACH(MASK)
#define ALL(F) \
    for (uint8_t i = 0; i != 16; ++i) { \
        uint8_t x = IN[i]; \
        add(F##1(x)); add(F##2(x)); add(F##3(x)); add(F##4(x)); add(F##5(x)); add(F##6(x)); add(F##7(x)); \
    } \
    put16(sum);
void run_tests(void) { ALL(shl) ALL(srl) ALL(sra) ALL(mask) }
