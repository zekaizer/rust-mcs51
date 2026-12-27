// Every function of the f32 runtime on 2 * 150 pairs of operands: equal and distant exponents, subnormal numbers, zeros,
// infinities, NaNs, long runs of equal bits, and results at the edges of the format. Each four bytes are the checksum of one
// function; the expected ones come from the same code on a computer with IEEE arithmetic.
// RUN: => df 8c 15 1d 0f 5b ea 45 42 c2 a2 75 5f 30 2a 88 02 9d ea 88 cc b9 76 79 66 52 83 29 1d f7 f4 6c 86 cd 84 ce 71 b7 85 4d c3 b4 85 49 a1 f8 5c f4 a2 af 02 b2 fb 9b e0 05 1d 15 3c a0 1f ec 7a 4b 35 4d 14 7d d7 1b b6 c0 38 0d b9 77 05 db 76 2e 28 8a 79 c7 ab cf 8c 45 2c d6 48 0b 2f a9 a8 eb 80 63 ce 4f 3c 47 ff 80 1f 84 8a 54 20 a9 85 77 be 8d 7d 61 e8 f9 9e 90 a6 69 20 7b 2a 6a 20 7b a5 34 4a f3 e3 b9 ef 81 32 fd 6e a9 7a 5e 26 c1 c0 61 13 e7 f4 83 c3 09 55 3d 21 72 26 0b cd 5f e3 0c b8 ae 60 7b 41 85
#include "io.h"

typedef union { float f; uint32_t u; } Bits;

static uint32_t state;
static uint32_t next(void) {
  state ^= state << 13;
  state ^= state >> 17;
  state ^= state << 5;
  return state;
}

static uint32_t operand(uint32_t other) {
  static const uint32_t special[] = {0, 1, 0x7fffff, 0x800000, 0x3f800000, 0x3f7fffff, 0x7f7fffff, 0x7f800000, 0x7fc00000,
                                     0x4b000000, 0x3f000000, 0x4affffff, 0x7f800001, 0x4b7fffff, 0x3effffff, 2};
  uint32_t bits = next(), choice = next();
  uint8_t shift = choice >> 8 & 15;
  switch (choice & 15) {
  case 0:
    return special[shift] ^ (bits & 0x80000000);
  case 1:
    return bits & 0x81ffffff; // small exponents
  case 2:
    return bits | 0x7e000000; // large ones
  case 3:
    return bits & (0xff800000 | (uint32_t)0xff << shift);
  case 4:
    return bits | (uint32_t)0xffff >> shift;
  case 5:
  case 6:
  case 7:
  case 8: // an exponent near that of the other operand
    return (bits & 0x807fffff) | ((other + ((uint32_t)shift << 23) - (7ul << 23)) & 0x7f800000);
  case 9:
  case 10:
  case 11: // an exponent that brings a product or a quotient to the ends of the format
    return (bits & 0x807fffff) | (((shift & 1 ? 0x7f800000 : 0) - other + ((uint32_t)shift << 23)) & 0x7f800000);
  default: // numbers with few digits before the point
    return (bits & 0x807fffff) | ((120ul + (choice >> 8 & 31)) << 23);
  }
}

enum { SUMS = 21 };
static XDATA uint32_t sums[SUMS];
static uint8_t which;
NOINLINE static void add(uint32_t v) {
  sums[which] = (sums[which] << 5 | sums[which] >> 27) + v;
  which++;
}
NOINLINE static void single(float f) {
  Bits b;
  b.f = f;
  add(f != f ? 0x7fc00000 : b.u);
}

// A conversion of a number that does not fit is undefined in C.
NOINLINE static uint8_t below(float a, float limit) { return a > -limit && a < limit; }

void run_tests(void) {
  state = in16(0) | (uint32_t)in16(2) << 16 | 1;
  for (uint8_t i = 0; i < SUMS; i++)
    sums[i] = 0;
  for (uint8_t i = 0; i < 150; i++) {
    Bits a, b;
    a.u = operand(next());
    b.u = operand(a.u);
    which = 0;
    single(a.f + b.f);
    single(a.f - b.f);
    single(a.f * b.f);
    single(a.f / b.f);
    single(__builtin_fmodf(a.f, b.f));
    single(__builtin_sqrtf(a.f));
    single(__builtin_floorf(a.f));
    single(__builtin_ceilf(a.f));
    single(__builtin_truncf(a.f));
    single(__builtin_roundf(a.f));
    single(__builtin_rintf(a.f));
    single((float)(int32_t)a.u);
    single((float)b.u);
    single((float)(int16_t)a.u);
    single((float)(int64_t)((uint64_t)a.u << 32 | b.u));
    single((float)((uint64_t)a.u << (b.u & 31)));
    add(below(a.f, 0x1p31f) ? (uint32_t)(int32_t)a.f : 0);
    add(below(a.f, 0x1p32f) && a.f >= 0 ? (uint32_t)a.f : 0);
    add(below(a.f, 0x1p63f) ? (uint32_t)((int64_t)a.f >> 16) : 0);
    add(below(a.f, 32768) ? (uint32_t)(int16_t)a.f : 0);
    add((a.f < b.f) | (a.f <= b.f) << 1 | (a.f == b.f) << 2 | (a.f > b.f) << 3 | (a.f >= b.f) << 4 | (a.f != b.f) << 5);
  }
  for (uint8_t i = 0; i < SUMS; i++) {
    put16(sums[i]);
    put16(sums[i] >> 16);
  }
}
