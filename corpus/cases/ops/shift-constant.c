// RUN: => 75 b1 f7 e9 cb 44 09 5c 3f b5 68 40 fb 6b 4c 36 0b 04 b1 49 4f a5 96 c3 35 e3 95 6d 0f 54 8f c6 db 1c 17 99 47 95 db f6 72 5b 23 b2 06 15 97 41 94 46 c5 af e0 08 71 5c 6e f2 f2 23 e6 bc 33 2b
// RUN -O2: -O2 => 75 b1 f7 e9 cb 44 09 5c 3f b5 68 40 fb 6b 4c 36 0b 04 b1 49 4f a5 96 c3 35 e3 95 6d 0f 54 8f c6 db 1c 17 99 47 95 db f6 72 5b 23 b2 06 15 97 41 94 46 c5 af e0 08 71 5c 6e f2 f2 23 e6 bc 33 2b
#include "io.h"
/* Every shift and rotation of 32 bits by a constant. The way depends on the constant, and on whether the size counts. */
typedef uint32_t word;
static uint16_t sum;
static void add(word v) { for (uint8_t i = 0; i != 4; ++i) { sum = (sum << 3 | sum >> 13) ^ (uint8_t)v; v >>= 8; } }
#define SHL(K) NOINLINE static word shl##K(word x) { return x << K; }
#define SRL(K) NOINLINE static word srl##K(word x) { return x >> K; }
#define SRA(K) NOINLINE static word sra##K(word x) { return (uint32_t)((int32_t)x >> K); }
#define ROL(K) NOINLINE static word rol##K(word x) { return x << K | x >> (32 - K); }
#define EACH(F) \
    F(1) F(2) F(3) F(4) F(5) F(6) F(7) F(8) \
    F(9) F(10) F(11) F(12) F(13) F(14) F(15) F(16) \
    F(17) F(18) F(19) F(20) F(21) F(22) F(23) F(24) \
    F(25) F(26) F(27) F(28) F(29) F(30) F(31)
EACH(SHL) EACH(SRL) EACH(SRA) EACH(ROL)
#define FROM_1(F) add(F##1(x)); add(F##2(x)); add(F##3(x)); add(F##4(x)); add(F##5(x)); add(F##6(x)); add(F##7(x));
#define FROM_8(F) add(F##8(x)); add(F##9(x)); add(F##10(x)); add(F##11(x)); add(F##12(x)); add(F##13(x)); add(F##14(x)); add(F##15(x));
#define FROM_16(F) add(F##16(x)); add(F##17(x)); add(F##18(x)); add(F##19(x)); add(F##20(x)); add(F##21(x)); add(F##22(x)); add(F##23(x));
#define FROM_24(F) add(F##24(x)); add(F##25(x)); add(F##26(x)); add(F##27(x)); add(F##28(x)); add(F##29(x)); add(F##30(x)); add(F##31(x));
#define CHECK(F, PART) \
    for (uint8_t i = 0; i != 4; ++i) { \
        word x = in16(3 * i) | (word)in16(3 * i + 2) << 16; \
        PART(F) \
    } \
    put16(sum);
#define ALL(F) CHECK(F, FROM_1) CHECK(F, FROM_8) CHECK(F, FROM_16) CHECK(F, FROM_24)
void run_tests(void) { ALL(shl) ALL(srl) ALL(sra) ALL(rol) }
