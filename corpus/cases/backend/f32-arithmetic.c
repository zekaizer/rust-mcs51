// RUN: -DOP=0 => 00 c0 d8 43 00 06 f7 c5
// RUN: -DOP=1 => 00 40 a3 43 00 7f 03 c6
// RUN: -DOP=2 => 00 d4 9e 46 7f 82 fe c9
// RUN: -DOP=3 => 2b 4a e3 40 c1 81 ff c1
#include <stdint.h>
#ifdef __SDCC
#define NI
#else
#define NI __attribute__((noinline))
#endif
#define IN ((volatile __attribute__((address_space(4))) uint8_t *)0x7D00)
#define OUT ((volatile __attribute__((address_space(4))) uint8_t *)0x7C00)
static uint8_t pos;
static void put(float v) { union { float f; uint8_t b[4]; } x; x.f = v; for (uint8_t i = 0; i < 4; i++) OUT[pos++] = x.b[i]; }
NI static float op(uint8_t k, float a, float b) { switch (k) { case 0: return a + b; case 1: return a - b; case 2: return a * b; default: return a / b; } }
void run_tests(void) { float a = (float)(int16_t)(IN[0] | IN[1] << 8) * 0.25f, b = (float)(IN[2] | 1) + 0.5f; put(op(OP, a, b)); }
