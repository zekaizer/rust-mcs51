// RUN: => a3 8b 70 18 00 00 37 00 ca 57 00 58 c7 00 78 19 55 86 bd 06 00 10 02 53 be 53 be 6a a9 8a ee d1 4d bc 9f 49 89 28 f9 c8 25 0e 8c 00 00 a4 6c ea 10 01 38 c7 01 fa 2d 6c 3a c0 08 00 10 02 85 3a 85 3a 38 83 1d 1e 85 35 98 82 8d 4a b8 5d
// RUN -O2: -O2 => a3 8b 70 18 00 00 37 00 ca 57 00 58 c7 00 78 19 55 86 bd 06 00 10 02 53 be 53 be 6a a9 8a ee d1 4d bc 9f 49 89 28 f9 c8 25 0e 8c 00 00 a4 6c ea 10 01 38 c7 01 fa 2d 6c 3a c0 08 00 10 02 85 3a 85 3a 38 83 1d 1e 85 35 98 82 8d 4a b8 5d
// RUN -O2: -Oz => a3 8b 70 18 00 00 37 00 ca 57 00 58 c7 00 78 19 55 86 bd 06 00 10 02 53 be 53 be 6a a9 8a ee d1 4d bc 9f 49 89 28 f9 c8 25 0e 8c 00 00 a4 6c ea 10 01 38 c7 01 fa 2d 6c 3a c0 08 00 10 02 85 3a 85 3a 38 83 1d 1e 85 35 98 82 8d 4a b8 5d
#include "io.h"
/* Loops that count rounds and nothing else: down to 0 from every kind of start, with more than one block, with the test
   where the first round is sure to run, and with values that go from round to round and are used behind the loop. */
static uint16_t sum;
NOINLINE static void add(uint8_t v) { sum = (sum << 3 | sum >> 13) + v; }
/* 0 stands for 256 rounds. */
NOINLINE static void down(uint8_t n) {
    uint8_t v = IN[2];
    do {
        if (v & 4) add(v);
        v += 3;
    } while (--n);
}
NOINLINE static uint8_t down_and_use(uint8_t n) {
    uint8_t v = IN[3];
    do {
        if (v & 1) add(n);
        v = v * 5 + 1;
        --n;
        if (v == 0x33) break;
    } while (n);
    return n;
}
NOINLINE static uint8_t down_two(uint8_t n, uint8_t m) {
    do {
        if (IN[n & 15] & 1) --m;
        --n;
    } while (n && m);
    return n ^ m;
}
NOINLINE static uint8_t in_turn(void) {
    uint8_t a = IN[0], b = IN[1], c = IN[2], d = IN[3];
    for (uint8_t i = 0; i != 60; ++i) {
        uint8_t t = a + (b ^ (c << 1)) + d + i;
        d = c; c = b; b = a; a = t;
    }
    return a ^ (b << 1) ^ (c << 2) ^ d;
}
NOINLINE static uint32_t crc(uint32_t v) {
    for (uint8_t i = 0; i < 8; ++i) v = (v >> 1) ^ (v & 1 ? 0xedb88320UL : 0);
    return v;
}
NOINLINE static uint8_t bits(uint16_t v) {
    uint8_t n = 0;
    for (int8_t i = 15; i >= 0; --i) if (v >> i & 1) ++n;
    return n;
}
#define ROUNDS(NAME, T, FIRST, TEST, STEP) \
    NOINLINE static void NAME(void) { for (T i = FIRST; TEST; STEP) { if (IN[i & 7] & 2) add(i); add(1); } }
ROUNDS(one, uint8_t, 0, i != 1, ++i)
ROUNDS(none, uint8_t, 5, i < 5, ++i)
ROUNDS(all_but_one, uint8_t, 0, i != 255, ++i)
ROUNDS(all_but_one_down, uint8_t, 255, i != 0, --i)
ROUNDS(by_two, uint8_t, 0, i < 254, i += 2)
ROUNDS(sign, int8_t, -128, i < 127, ++i)
ROUNDS(past_end, uint8_t, 250, i >= 250, ++i)
NOINLINE static void nested(void) {
    for (uint8_t i = 0; i != 5; ++i)
        for (uint8_t j = 4; j != 0; --j) {
            for (uint8_t k = 0; k != 3; ++k) if (IN[j + k] & 1 << i) add(k);
            add(j + i);
        }
}
void run_tests(void) {
    sum = 0;
    down(1); down(2); down(255); put16(sum);
    down(0); put16(sum);
    put(down_and_use(1)); put(down_and_use(2)); put(down_and_use(0)); put(down_and_use(200)); put16(sum);
    put(down_two(1, 1)); put(down_two(0, 200)); put(down_two(200, 0)); put(down_two(9, 3));
    put(in_turn());
    uint32_t c = crc(in16(0) | (uint32_t)in16(4) << 16);
    put16(c); put16(c >> 16);
    put(bits(in16(0))); put(bits(0)); put(bits(0xffff)); put(bits(0x8001));
#define EACH(F) F(); put16(sum);
    EACH(one) EACH(none) EACH(all_but_one) EACH(all_but_one_down) EACH(by_two) EACH(sign) EACH(past_end) EACH(nested)
}
