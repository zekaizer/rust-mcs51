/* The library functions for blocks in XDATA on random places and lengths: none, some bytes, whole pages and more, across
   the ends of pages, and overlapping in both directions. After each round a checksum of all bytes and of the results. */
// RUN: => 82 ac c2 fb 99 5c c7 61 30 3a 0e 33 77 b4 4f 7e 98 4f 55 22 1f 49 43 37 65 fd dd 2a 10 70 90 fd 36 23 b1 56 4b 89 07 7b 9e f9 b6 12 c1 d5 de 85 75 38 8f 21 3d 3f 57 e0 5b d8 61 cb 8a 10 fb 3d
#include "io.h"

enum { SIZE = 1400 };
static XDATA uint8_t bytes[SIZE];
static uint32_t state;
static uint16_t next(void) {
  state ^= state << 13;
  state ^= state >> 17;
  state ^= state << 5;
  return state >> 7;
}

static uint16_t length(void) {
  uint16_t v = next();
  switch (v >> 13) {
  case 0:
    return 0;
  case 1:
    return 254 + (v & 3);
  case 2:
    return 256 << (v & 1);
  case 3:
    return v & 511;
  default:
    return v & 15;
  }
}

NOINLINE static uint8_t compare(const XDATA uint8_t *a, const XDATA uint8_t *b, uint16_t n) {
  int result = __builtin_memcmp(a, b, n);
  return result < 0 ? 1 : result > 0 ? 2 : 0;
}

void run_tests(void) {
  uint16_t sum = 0;
  state = in16(0) | (uint32_t)in16(2) << 16 | 1;
  for (uint16_t i = 0; i < SIZE; i++)
    bytes[i] = next();
  for (uint8_t round = 0; round < 16; round++) {
    for (uint8_t i = 0; i < 4; i++) {
      uint16_t n = length(), to = next() % (SIZE - 512), from = next() % (SIZE - 512);
      __builtin_memmove(bytes + to, bytes + from, n);
      n = length();
      from = to + (next() & 7);
      __builtin_memmove(bytes + from, bytes + to, n);
      n = length();
      to = next() % (SIZE / 2 - 512);
      __builtin_memcpy(bytes + to, bytes + SIZE / 2, n);
      sum = sum * 3 + compare(bytes + to, bytes + SIZE / 2, n);
      sum = sum * 3 + compare(bytes + to, bytes + SIZE / 2, n + 1);
      n = length() >> 2;
      __builtin_memset(bytes + from, (uint8_t)next(), n);
    }
    for (uint16_t i = 0; i < SIZE; i++)
      sum = (sum << 3 | sum >> 13) + bytes[i];
    put16(sum);
  }
}
