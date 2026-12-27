// Bytes and words are in R0 to R7 or in virtual registers, and an instruction has another form for each. Steps, shifts by
// a variable, swapped bytes, masks, sums and comparisons of words that live across calls, with more of them than there are
// registers. `garble` leaves garbage in all registers that a function may change.
// RUN: => 08 01 f7 00 4f 1d 12 07 12 07 12 07 15 15 21 00 d0 d0 01 d0 01 d0 1d 0d 80 85 0a 00 0a 00 8e 85 a0 5d c6 64 2b 53 37 3e 36 3d a4 a4 d3 9b ca 86 49 a6 a7 93 46 34 13 00 01 ff 00 b6 6c 00 00 01 00 ff ff 80 fd 10 00 80 00 00 00 00 7f 21 00 03 fa 03 fa 03 fa f9 f9 30 ab 4d 58 53 d2 ff 27 f8 e1 2c 54 b3 2f b2 2a 12 ff 00 ff 80 00 80
// RUN -O2: -O2 => 08 01 f7 00 4f 1d 12 07 12 07 12 07 15 15 21 00 d0 d0 01 d0 01 d0 1d 0d 80 85 0a 00 0a 00 8e 85 a0 5d c6 64 2b 53 37 3e 36 3d a4 a4 d3 9b ca 86 49 a6 a7 93 46 34 13 00 01 ff 00 b6 6c 00 00 01 00 ff ff 80 fd 10 00 80 00 00 00 00 7f 21 00 03 fa 03 fa 03 fa f9 f9 30 ab 4d 58 53 d2 ff 27 f8 e1 2c 54 b3 2f b2 2a 12 ff 00 ff 80 00 80
// RUN -O2: -O2 -g => 08 01 f7 00 4f 1d 12 07 12 07 12 07 15 15 21 00 d0 d0 01 d0 01 d0 1d 0d 80 85 0a 00 0a 00 8e 85 a0 5d c6 64 2b 53 37 3e 36 3d a4 a4 d3 9b ca 86 49 a6 a7 93 46 34 13 00 01 ff 00 b6 6c 00 00 01 00 ff ff 80 fd 10 00 80 00 00 00 00 7f 21 00 03 fa 03 fa 03 fa f9 f9 30 ab 4d 58 53 d2 ff 27 f8 e1 2c 54 b3 2f b2 2a 12 ff 00 ff 80 00 80
#include "io.h"
typedef uint8_t u8;
typedef uint16_t u16;

void garble(void);
asm(".section .text.garble,\"ax\"\n"
    ".globl garble\n"
    "garble:\n"
    "  mov a, #0xa5\n"
    "  mov b, a\n"
    "  mov dptr, #0xa5a5\n"
    "  mov r0, a\n"
    "  mov r1, a\n"
    "  mov __mcs51_registers+0, a\n"
    "  mov __mcs51_registers+1, a\n"
    "  mov __mcs51_registers+2, a\n"
    "  mov __mcs51_registers+3, a\n"
    "  mov __mcs51_registers+4, a\n"
    "  mov __mcs51_registers+5, a\n"
    "  mov __mcs51_registers+6, a\n"
    "  mov __mcs51_registers+7, a\n"
    "  ret\n");

/* Over the borrow and the carry of the low byte. */
NOINLINE static void steps(u8 n) {
    u16 up = 0x00fd, down = 0x0102, sum = 0;
    do {
        garble();
        ++up;
        --down;
        sum = (sum << 1 | sum >> 15) ^ up ^ (down << 4);
    } while (--n);
    put16(up);
    put16(down);
    put16(sum);
}

NOINLINE static void shifts(u16 v, u8 n) {
    u16 left = v << n, right = v >> n;
    int16_t arithmetic = (int16_t)v >> n;
    garble();
    u16 swapped = left << 8 | left >> 8;
    u8 nibbles = (u8)(right << 4 | (right >> 4 & 15));
    put16(left);
    put16(right);
    put16((u16)arithmetic);
    put16(swapped ^ v);
    put(nibbles);
}

NOINLINE static u16 mix(u16 a, u16 b, u16 c, u8 d) {
    garble();
    return (a & b) + (b | c) - (c ^ d);
}

/* Twelve words: some of them are on the stack across the calls. */
NOINLINE static void many(u16 seed) {
    u16 a = seed + 1, b = a ^ 0x55aa, c = a + b, d = c - 3, e = d ^ a, f = e + b, g = f ^ c, h = g + d, i = h ^ e;
    u16 r = mix(a, b, c, (u8)d);
    r ^= mix(d, e, f, (u8)g);
    r += mix(g, h, i, (u8)a);
    put16(r);
    put16(a + b + c);
    put16(d ^ e ^ f);
    put16(g + h - i);
}

/* A word whose halves are bytes with a use of their own. */
NOINLINE static void halves(u8 low, u8 high) {
    u16 word = low | (u16)high << 8;
    garble();
    if (low < high)
        ++low;
    if (word > 0x7fff || (u8)word == high)
        word -= low;
    garble();
    put16(word + high);
    put(low);
}

void run_tests(void) {
    steps(IN[13] | 1);
    for (u8 i = 0; i != 6; i += 2)
        shifts(in16(i + 9), IN[i] & 15);
    many(in16(1));
    many(in16(12));
    halves(IN[3], IN[4]);
    halves(IN[9], IN[8]);
}
