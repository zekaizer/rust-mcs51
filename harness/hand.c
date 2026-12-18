#include <stdint.h>
#define MB ((volatile __xdata uint8_t *)0x7C00)
#define IN ((volatile __xdata uint8_t *)0x7D00)
static const uint8_t LUT[8] = {1, 2, 4, 8, 16, 32, 64, 128};
static uint16_t sum16(void) { uint16_t a = 0; uint8_t i; for (i = 0; i < 16; i++) a += IN[i]; return a; }
static uint8_t classify(uint8_t x) {
    if (x == 0) return 0xA0;
    if (x >= 1 && x <= 9) return 0xA1;
    if (x == 0x3C || x == 0xC3) return 0xA2;
    return 0xAF;
}
static uint32_t mix32(uint16_t a) { uint32_t v = ((uint32_t)a << 16) | 0xBEEF; return ((v << 5) | (v >> 27)) ^ 0x12345678UL; }
void rs_hook(void) {
    uint16_t s = sum16(); uint32_t m;
    MB[0] = s >> 8; MB[1] = s;
    MB[2] = classify(IN[0]); MB[3] = classify(IN[8]);
    m = mix32(s);
    MB[4] = m >> 24; MB[5] = m >> 16; MB[6] = m >> 8; MB[7] = m;
    MB[8] = LUT[IN[1] & 7];
}
