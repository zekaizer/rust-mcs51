// RUN: => a2 e7 2c 69 15 8b 68 9c 2f a8 94 13 6a cc a2 e7 2c 69 15 8b 68 9c 2f a8 94 13 6a cc
// RUN -O2: -O2 => a2 e7 2c 69 15 8b 68 9c 2f a8 94 13 6a cc a2 e7 2c 69 15 8b 68 9c 2f a8 94 13 6a cc
#include "io.h"
/* Branches on every comparison with a constant, each for the values around the constant, with one of its bytes changed and
   with the other sign, and on every single bit. The code depends on which bytes of the constant are 0 and whether only the
   sign counts. */
static uint16_t sum;
NOINLINE static void add(uint8_t v) { sum = (sum << 3 | sum >> 13) ^ v; }
NOINLINE static void set(uint32_t x);
NOINLINE static uint32_t around(uint32_t c, uint8_t i) {
    return i < 3 ? c - 1 + i : i == 3 ? -c : i == 4 ? c ^ 0x80 : i == 5 ? c + 0x100 : i == 6 ? c ^ 0x8000 : c ^ 0x80000000;
}
#define ORDER(T, C) for (uint8_t i = 0; i != 8; ++i) { \
    set(around(C, i)); \
    if ((T)v < (T)(C)) add(1); \
    if ((T)v <= (T)(C)) add(2); \
    if ((T)v > (T)(C)) add(3); \
    if ((T)v >= (T)(C)) add(4); \
    if ((T)v == (T)(C)) add(5); else add(6); \
}
#define BYTES(F, T) F(T, 0) F(T, 1) F(T, 2) F(T, 100) F(T, 0x7e) F(T, 0x7f) F(T, 0x80) F(T, 0x81) F(T, 0xfe) F(T, 0xff)
#define WORDS(F, T) F(T, 0x100) F(T, 300) F(T, 0x7f00) F(T, 0x7fff) F(T, 0x8000) F(T, 0x8001) F(T, 0xfed4) F(T, 0xff00) \
                    F(T, 0xffff)
#define LONGS(F, T) F(T, 0x10000) F(T, 0x12c0000) F(T, 0x7fffffff) F(T, 0x80000000) F(T, 0xffff0000) F(T, 0xfffffed4) \
                    F(T, 0xffffffff)
#define BIT(T, K) if (v & (T)1 << K) add(K); if (!(v & (T)1 << (K ^ 5))) add(0x40 | K);
#define EACH_BIT(F, T) F(T, 0) F(T, 1) F(T, 2) F(T, 3) F(T, 4) F(T, 5) F(T, 6) F(T, 7)
static volatile uint8_t byte;
static volatile uint16_t word;
static volatile uint32_t dword;
#define v byte
NOINLINE static void unsigned_byte(void) { BYTES(ORDER, uint8_t) }
NOINLINE static void signed_byte(void) { BYTES(ORDER, int8_t) }
NOINLINE static void bits(void) {
    EACH_BIT(BIT, uint8_t)
    uint8_t masked = v & 16;    /* the byte is needed behind the branch */
    if (masked) add(masked);
}
#undef v
#define v word
NOINLINE static void unsigned_word(void) { BYTES(ORDER, uint16_t) WORDS(ORDER, uint16_t) }
NOINLINE static void signed_word(void) { BYTES(ORDER, int16_t) WORDS(ORDER, int16_t) }
#undef v
#define v dword
NOINLINE static void unsigned_long(void) { BYTES(ORDER, uint32_t) WORDS(ORDER, uint32_t) LONGS(ORDER, uint32_t) }
NOINLINE static void signed_long(void) { BYTES(ORDER, int32_t) WORDS(ORDER, int32_t) LONGS(ORDER, int32_t) }
#undef v
static void set(uint32_t x) { byte = x; word = x; dword = x; }
#define CHECK(F) sum = 0; F(); put16(sum);
void run_tests(void) {
    CHECK(unsigned_byte) CHECK(signed_byte) CHECK(unsigned_word) CHECK(signed_word) CHECK(unsigned_long) CHECK(signed_long)
    sum = 0;
    for (uint8_t i = 1; i; i <<= 1) { byte = i; bits(); byte = ~i; bits(); }
    put16(sum);
}
