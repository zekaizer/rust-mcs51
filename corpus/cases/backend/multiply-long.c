// Products of 32 bits from factors of 8, 16 and 32 bits, signed and unsigned: functions for speed call other routines of the
// runtime than those for size. The factors are random, with zero bytes, runs of equal bits and the ends of their types. Each
// four bytes are the checksum of one kind of product.
// RUN: => 2f 09 e3 28 17 b0 a9 2f 57 93 38 42 17 0f 36 42 8f 33 ab 02 e7 bc 22 6d 77 bf 90 eb 5b 38 71 ac 9c a0 da 1a 84 7a 17 96 ca 15 fd b3 d5 d4 05 b8 06 fe 08 73 f9 15 a5 b9 4a 0f e4 24 0f e4 23 8d e8 c6 5e 47 53 f2 81 31
// RUN: -Oz => 2f 09 e3 28 17 b0 a9 2f 57 93 38 42 17 0f 36 42 8f 33 ab 02 e7 bc 22 6d 77 bf 90 eb 5b 38 71 ac 9c a0 da 1a 84 7a 17 96 ca 15 fd b3 d5 d4 05 b8 06 fe 08 73 f9 15 a5 b9 4a 0f e4 24 0f e4 23 8d e8 c6 5e 47 53 f2 81 31
#include "io.h"

static uint32_t state;
static uint32_t next(void) {
  state ^= state << 13;
  state ^= state >> 17;
  state ^= state << 5;
  return state;
}

static uint32_t factor(void) {
  uint32_t v = next();
  uint8_t kind = next() >> 8;
  if (kind & 1)
    v &= 0xffff00ff;
  if (kind & 2)
    v &= 0xffffff00;
  if ((kind & 12) == 12)
    v = (int32_t)(v & 0x80008000) >> (kind >> 4 & 15);
  if ((kind & 12) == 8)
    v = (v | 0x7fff7fff) + (kind >> 4 & 1);
  if ((kind & 12) == 4)
    v >>= kind >> 4 << 1;
  return v;
}

enum { SUMS = 9 };
static XDATA uint32_t sums[SUMS];
static uint8_t which;
NOINLINE static void add(uint32_t v) {
  sums[which] = (sums[which] << 5 | sums[which] >> 27) + v;
  which++;
}
NOINLINE static uint32_t longs(uint32_t a, uint32_t b) { return a * b; }
NOINLINE static int32_t words(int16_t a, int16_t b) { return (int32_t)a * b; }
NOINLINE static uint32_t unsigned_words(uint16_t a, uint16_t b) { return (uint32_t)a * b; }
NOINLINE static uint32_t mixed_words(int16_t a, uint16_t b) { return (int32_t)a * b; }
NOINLINE static int32_t word_byte(int16_t a, uint8_t b) { return (int32_t)a * b; }
NOINLINE static uint32_t long_word(uint32_t a, int16_t b) { return a * b; }
NOINLINE static uint32_t square(int16_t a) { return (int32_t)a * a; }
NOINLINE static uint32_t constants(int16_t a, uint16_t b) { return (int32_t)a * -32768 ^ b * 40000ul; }
NOINLINE static uint32_t digits(uint32_t a, uint8_t b) { return a * 10 + b; }

void run_tests(void) {
  state = in16(0) | (uint32_t)in16(2) << 16 | 1;
  for (uint8_t i = 0; i < SUMS; i++)
    sums[i] = 0;
  for (uint8_t i = 0; i < 40; i++) {
    uint32_t a = factor(), b = factor();
    which = 0;
    add(longs(a, b));
    add(words(a, b));
    add(unsigned_words(a, b));
    add(mixed_words(a, b));
    add(word_byte(a, b));
    add(long_word(a, b));
    add(square(a));
    add(constants(a, b));
    add(digits(a, b));
  }
  for (uint8_t i = 0; i < SUMS; i++) {
    put16(sums[i]);
    put16(sums[i] >> 16);
  }
}
