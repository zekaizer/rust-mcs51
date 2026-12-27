// RUN: => cc ff ff ff cc ff ff ff 00 00 00 00 00 00 00 00
#include <stdint.h>
#ifdef __SDCC
#define XMEM __xdata
#define NOINLINE
#else
#define XMEM __attribute__((address_space(4)))
#define NOINLINE __attribute__((noinline))
#endif
#define IN ((volatile XMEM uint8_t *)0x7D00)
#define OUT ((volatile XMEM uint8_t *)0x7C00)
static uint8_t pos;
static void put8(uint8_t v) { OUT[pos++] = v; }
static void put16(uint16_t v) { put8(v); put8(v >> 8); }
static void put32(uint32_t v) { put16(v); put16(v >> 16); }
static uint8_t in8(uint8_t i) { return IN[i]; }
static uint16_t in16(uint8_t i) { return IN[i] | ((uint16_t)IN[i + 1] << 8); }
static uint32_t in32(uint8_t i) { return in16(i) | ((uint32_t)in16(i + 2) << 16); }
NOINLINE static uint16_t h0(uint16_t x) { return (uint16_t)(x * 3u) ^ 0x55; }
NOINLINE static uint16_t h1(uint16_t x) { return (uint16_t)(x + 7u); }
static uint16_t (*const HF[2])(uint16_t) = {h0, h1};
static uint8_t GA[8] = {(uint8_t)0x10UL, (uint8_t)0xA0UL, (uint8_t)0x89UL, (uint8_t)0x2EUL, (uint8_t)0x1UL, (uint8_t)0xF4UL, (uint8_t)0xCCUL, (uint8_t)0x95UL};
static const uint8_t KT[8] = {(uint8_t)0x77UL, (uint8_t)0x8EUL, (uint8_t)0x1UL, (uint8_t)0xA8UL, (uint8_t)0xF0UL, (uint8_t)0x97UL, (uint8_t)0x85UL, (uint8_t)0x27UL};
NOINLINE static int8_t f0(void)
{
    uint32_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (uint32_t)((int32_t)(int32_t)((uint32_t)(int32_t)in8(5) >> ((uint8_t)(int32_t)j & 31)) >> ((uint8_t)(uint16_t)j & 31));
    { uint32_t *pp = &la[3]; pp[(uint8_t)(uint8_t)(!(uint16_t)(uint16_t)in16(2)) & 1] = (uint32_t)(((uint8_t)((uint16_t)(int16_t)la[(uint8_t)(uint8_t)((uint16_t)(int32_t)in32(4) << ((uint8_t)(uint32_t)in16(14) & 15)) % 6] << ((uint8_t)(uint32_t)in8(14) & 15)) && (uint16_t)in8(4)) || (uint8_t)((uint8_t)127UL ? (uint8_t)HF[(uint8_t)(uint8_t)((uint16_t)(int32_t)7UL << ((uint8_t)(int8_t)in32(3) & 15)) & 1]((uint16_t)(uint16_t)((uint16_t)(int8_t)GA[(uint8_t)(uint8_t)(!(uint16_t)(uint8_t)in16(0)) & 7] - (uint16_t)(int32_t)GA[(uint8_t)(uint8_t)in32(9) & 7])) : (uint8_t)la[(uint8_t)(uint8_t)((uint16_t)(uint32_t)in16(14) * (uint16_t)(uint8_t)in8(15)) % 6])); }
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)in32(5);
    st.b = (int16_t)((uint16_t)(int32_t)((uint32_t)(int16_t)in8(0) << ((uint8_t)(uint32_t)in32(6) & 31)) * (uint16_t)(int8_t)((uint16_t)(int16_t)in16(7) << ((uint8_t)(uint8_t)in16(12) & 15)));
    st.c = (uint32_t)((uint32_t)(int8_t)((uint16_t)(int8_t)in32(0) >> ((uint8_t)(uint8_t)la[(uint8_t)(uint8_t)in32(1) % 6] & 15)) + (uint32_t)(int32_t)(~(uint32_t)(int32_t)HF[(uint8_t)(uint8_t)((int32_t)in8(9) <= (int32_t)in32(9)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(int16_t)7UL >> ((uint8_t)(uint8_t)65535UL & 15)) & 7] - (uint16_t)(uint16_t)1UL))));
    int32_t v0 = (int32_t)((int32_t)(uint16_t)((uint16_t)(int8_t)((int32_t)la[(uint8_t)(uint8_t)((uint16_t)(uint32_t)3UL / ((uint16_t)(int8_t)256UL | 1)) % 6] == (int32_t)1UL) % ((uint16_t)(uint16_t)((int16_t)(int16_t)in8(12) >> ((uint8_t)(uint8_t)in16(9) & 15)) | 1)) / (int32_t)(((uint32_t)(int16_t)(((uint8_t)(!(uint16_t)(uint32_t)st.c) && (uint16_t)((uint16_t)in16(4) ? (uint16_t)HF[(uint8_t)(uint8_t)(!(uint16_t)(uint8_t)in8(5)) & 1]((uint16_t)(uint16_t)((int16_t)(int16_t)in8(4) >> ((uint8_t)(uint8_t)in16(4) & 15))) : (uint16_t)in16(13))) || (uint8_t)((int16_t)(int8_t)in32(0) % (int16_t)(((uint16_t)(uint32_t)in8(5) & 0x7F) | 1))) & 0x7F) | 1));
    uint32_t v1 = (uint32_t)((uint32_t)(int8_t)((uint16_t)(int32_t)3332569500UL * (uint16_t)(uint32_t)((uint32_t)(uint8_t)in16(9) | (uint32_t)(uint16_t)la[(uint8_t)(uint8_t)((int16_t)(int8_t)65535UL >> ((uint8_t)(int16_t)v0 & 15)) % 6])) >> ((uint8_t)(int8_t)(!(uint16_t)(int16_t)((uint16_t)(uint32_t)v0 << ((uint8_t)(uint8_t)v0 & 15))) & 31));
    int32_t acc = (int32_t)((uint32_t)(uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint32_t)v1 >> ((uint8_t)(int8_t)in8(15) & 15)) & 7] >> ((uint8_t)(int32_t)v0 & 31));
    for (uint8_t i = 0; i < (in8(2) & 7); i++) {
        acc = (int32_t)((uint32_t)(uint8_t)in16(7) * (uint32_t)(int8_t)((uint16_t)(uint32_t)v0 >> ((uint8_t)(int32_t)v0 & 15)));
    }
    return (int8_t)((uint16_t)(int16_t)((int8_t)((int16_t)241921333UL > (int16_t)0UL) < (int8_t)(~(uint16_t)(uint32_t)127UL)) - (uint16_t)(uint16_t)((uint16_t)(int8_t)((uint16_t)(uint32_t)in16(8) | (uint16_t)(int16_t)v0) - (uint16_t)(int32_t)1UL));
}

void run_tests(void)
{
    put32((uint32_t)f0());
    put32((uint32_t)f0());
}

