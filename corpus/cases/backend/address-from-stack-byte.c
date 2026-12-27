// RUN: => f0 f0 05 05 34 34 92 92 a7 a7 3b 3b 7f 7f 80 80 ff ff ff ff 00 00 80 80
#include <stdint.h>
/* An address with one byte that is computed and one that the caller left on the stack. The second one became DPL or DPH
   in the instruction that loads it, which has a place for R0 to R7 only: the compiler stopped with "a half of DPTR in
   the place of a working register". Expected: each of the first six input bytes twice, read at 0x7D00 + i. */
#define IN ((volatile __attribute__((address_space(4))) uint8_t *)0x7D00)
#define OUT ((volatile __attribute__((address_space(4))) uint8_t *)0x7C00)
#define AT(high, low) (*(volatile __attribute__((address_space(4))) uint8_t *)((uint16_t)(uint8_t)(high) << 8 | (uint8_t)(low)))
#define NI __attribute__((noinline))
static volatile uint8_t page = 0x7D;
static uint8_t pos;
static void put(uint8_t v) { OUT[pos++] = v; }

NI static uint8_t low(uint8_t a, uint8_t b, uint8_t c, uint8_t d, uint8_t e, uint8_t f, uint8_t g, uint8_t h, uint8_t i,
                      uint8_t byte)
{
    return AT(a ^ b, byte) + (c ^ d ^ e ^ f ^ g ^ h ^ i);
}

NI static uint8_t high(uint8_t a, uint8_t b, uint8_t c, uint8_t d, uint8_t e, uint8_t f, uint8_t g, uint8_t h, uint8_t i,
                       uint8_t byte)
{
    return AT(byte, a ^ b) + (c ^ d ^ e ^ f ^ g ^ h ^ i);
}

void run_tests(void)
{
    for (uint8_t i = 0; i < 6; i++) {
        uint8_t x = IN[8], y = IN[9], z = IN[10], w = IN[11]; /* Each twice, so that their sum is 0. */
        put(low(x, x ^ page, x, x, y, y, z, z, 0, i));
        put(high(w, w ^ i, x, y, z, w, x, y, z ^ w, page));
    }
}
