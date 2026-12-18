/* Stack overflow detection: deep recursion (hardware stack) and a large VLA (soft stack). */
#include <stdint.h>
#define IN ((volatile uint8_t *)0x7D00)
#define OUT ((volatile uint8_t *)0x7C00)
#define NOINLINE __attribute__((noinline))
NOINLINE static uint16_t depth(uint8_t n) { return n ? (uint16_t)(depth((uint8_t)(n - 1)) * 3u + n) : 0; }
NOINLINE static uint16_t big(uint16_t n)
{
    uint8_t buf[n];
    uint16_t i, s = 0;
    for (i = 0; i < n; i++)
        buf[i] = (uint8_t)i;
    for (i = 0; i < n; i++)
        s = (uint16_t)(s + buf[i]);
    return s;
}
void run_tests(void)
{
    uint16_t r = IN[0] == 1 ? depth(IN[1]) : big((uint16_t)(IN[1] | IN[2] << 8));
    OUT[0] = (uint8_t)r;
    OUT[1] = (uint8_t)(r >> 8);
}
