// RUN: => 01 00 00 00 01 00 00 00 6c 00 00 00 6c 00 00 00 0f 00 00 00 0f 00 00 00 01 00 00 00 01 00 00 00 00 00 00 00 00 00 00 00 18 00 00 00 18 00 00 00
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
static int8_t GA[8] = {(int8_t)0x45UL, (int8_t)0xFFFFFF90UL, (int8_t)0x15UL, (int8_t)0xFFFFFFEFUL, (int8_t)0x53UL, (int8_t)0xFFFFFFA1UL, (int8_t)0x34UL, (int8_t)0xFFFFFFE2UL};
static const uint32_t KT[8] = {(uint32_t)0x41C79E5CUL, (uint32_t)0x3471053CUL, (uint32_t)0xD3A10F90UL, (uint32_t)0xEFA2BB22UL, (uint32_t)0xEEA16C44UL, (uint32_t)0x480B1711UL, (uint32_t)0x1BEF70D6UL, (uint32_t)0xF0C80425UL};
NOINLINE static uint8_t f0(void)
{
    uint8_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (uint8_t)j;
    { uint8_t *pp = &la[4]; pp[(uint8_t)(uint8_t)in16(10) & 1] = (uint8_t)((int16_t)(int32_t)in32(12) % (int16_t)(((uint16_t)(uint16_t)((uint16_t)(int16_t)in16(1) & (uint16_t)(uint8_t)in8(15)) & 0x7F) | 1)); }
    GA[(uint8_t)(uint8_t)((uint16_t)(int16_t)la[(uint8_t)(uint8_t)((uint16_t)(int8_t)in32(4) >> ((uint8_t)(uint8_t)in32(12) & 15)) % 6] | (uint16_t)(uint8_t)KT[(uint8_t)(uint8_t)in32(7) & 7]) & 7] = (int8_t)((int8_t)((uint16_t)(uint8_t)KT[(uint8_t)(uint8_t)((int8_t)in8(10) >= (int8_t)in8(14)) & 7] + (uint16_t)(int8_t)in16(12)) ? (int8_t)((int8_t)in32(2) ? (int8_t)in16(11) : (int8_t)in16(12)) : (int8_t)in8(9));
    uint32_t v0 = (uint32_t)(((uint8_t)((uint16_t)(uint32_t)2UL / ((uint16_t)(int32_t)(((uint8_t)in32(3) && (uint16_t)HF[(uint8_t)(uint8_t)in8(10) & 1]((uint16_t)(uint16_t)((uint16_t)(int32_t)in8(12) + (uint16_t)(uint8_t)in32(3)))) || (uint8_t)305419896UL) | 1)) && (uint16_t)(~(uint16_t)(int16_t)((uint16_t)(int32_t)32767UL + (uint16_t)(int16_t)in32(4)))) || (uint8_t)((uint16_t)(int16_t)((uint16_t)(uint32_t)in8(6) - (uint16_t)(uint16_t)in8(8)) - (uint16_t)(int16_t)(~(uint16_t)(int32_t)in8(14))));
    uint16_t v1 = (uint16_t)((uint16_t)(int8_t)((int16_t)(uint8_t)((uint16_t)(uint32_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint8_t)v0 & (uint16_t)(int16_t)v0) & 7] << ((uint8_t)(uint32_t)0UL & 15)) % (int16_t)(((uint16_t)(uint16_t)KT[(uint8_t)(uint8_t)(((uint8_t)in8(0) && (uint16_t)in8(4)) || (uint8_t)v0) & 7] & 0x7F) | 1)) * (uint16_t)(uint16_t)((int16_t)(uint32_t)((uint32_t)v0 ? (uint32_t)in32(5) : (uint32_t)KT[(uint8_t)(uint8_t)((int16_t)(uint16_t)v0 / (int16_t)(((uint16_t)(int8_t)v0 & 0x7F) | 1)) & 7]) >> ((uint8_t)(uint16_t)((uint16_t)v0 ? (uint16_t)1UL : (uint16_t)in32(2)) & 15)));
    int16_t v2 = (int16_t)((int16_t)(int16_t)(!(uint16_t)(int32_t)((uint32_t)(int8_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint16_t)v0 | (uint16_t)(int32_t)v1) & 1]((uint16_t)(uint16_t)((uint16_t)(int32_t)256UL % ((uint16_t)(uint8_t)2UL | 1))) & (uint32_t)(uint16_t)v0)) % (int16_t)(((uint16_t)(uint8_t)((uint16_t)(int8_t)((uint16_t)(uint16_t)v0 % ((uint16_t)(uint32_t)in8(15) | 1)) | (uint16_t)(uint32_t)((uint32_t)(int8_t)in8(13) - (uint32_t)(int16_t)7UL)) & 0x7F) | 1));
    uint32_t acc = (uint32_t)((uint32_t)(uint32_t)v1 + (uint32_t)(int8_t)252208931UL);
    for (uint8_t i = 0; i < (in8(4) & 7); i++) {
        acc = (uint32_t)v0;
    }
    return (uint8_t)((uint16_t)(uint8_t)((uint16_t)(int16_t)((uint16_t)(int32_t)GA[(uint8_t)(uint8_t)((uint8_t)2147483648UL ? (uint8_t)v1 : (uint8_t)acc) & 7] | (uint16_t)(uint32_t)v2) << ((uint8_t)(int8_t)((uint16_t)(int8_t)in8(2) >> ((uint8_t)(int32_t)in16(9) & 15)) & 15)) | (uint16_t)(int16_t)((uint16_t)(uint8_t)((int16_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint8_t)v2 / ((uint16_t)(int16_t)v0 | 1)) & 7] != (int16_t)GA[(uint8_t)(uint8_t)v1 & 7]) * (uint16_t)(uint16_t)v2));
}

NOINLINE static int32_t f1(void)
{
    uint8_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (uint8_t)((int16_t)(uint16_t)((uint32_t)in16(6) >= (uint32_t)256UL) >> ((uint8_t)(int32_t)((int16_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint16_t)j >> ((uint8_t)(uint16_t)j & 15)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint16_t)HF[(uint8_t)(uint8_t)((uint8_t)j ? (uint8_t)j : (uint8_t)in32(2)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint32_t)in32(12) << ((uint8_t)(int16_t)32768UL & 15))) * (uint16_t)(uint32_t)in16(7))) == (int16_t)in8(14)) & 15));
    { uint8_t *pp = &la[1]; pp[(uint8_t)(uint8_t)((uint8_t)la[(uint8_t)(uint8_t)in16(6) % 6] == (uint8_t)in8(8)) & 1] = (uint8_t)in32(10); }
    GA[(uint8_t)(uint8_t)HF[(uint8_t)(uint8_t)((uint8_t)2147483648UL ? (uint8_t)in8(14) : (uint8_t)in32(11)) & 1]((uint16_t)(uint16_t)((int16_t)(int16_t)4294967295UL / (int16_t)(((uint16_t)(uint32_t)KT[(uint8_t)(uint8_t)in8(6) & 7] & 0x7F) | 1))) & 7] = (int8_t)((uint16_t)(int32_t)((uint32_t)(int8_t)KT[(uint8_t)(uint8_t)((uint16_t)(int32_t)in16(1) + (uint16_t)(uint8_t)in32(7)) & 7] - (uint32_t)(int8_t)in8(3)) | (uint16_t)(int32_t)((uint32_t)(int16_t)in32(4) << ((uint8_t)(uint32_t)in16(13) & 31)));
    int16_t v0 = (int16_t)((uint16_t)(uint32_t)(~(uint32_t)(uint16_t)((uint16_t)(uint8_t)in16(10) + (uint16_t)(uint16_t)4294967295UL)) * (uint16_t)(uint32_t)in16(6));
    uint8_t v1 = (uint8_t)((uint16_t)(uint8_t)((uint16_t)(uint8_t)((uint16_t)(int16_t)v0 - (uint16_t)(int32_t)1UL) * (uint16_t)(int32_t)in16(7)) * (uint16_t)(int16_t)in8(9));
    int16_t v2 = (int16_t)((uint16_t)(uint32_t)(((uint8_t)1UL && (uint16_t)((uint16_t)(uint32_t)in8(0) * (uint16_t)(int8_t)2147483648UL)) || (uint8_t)((uint8_t)0UL != (uint8_t)3UL)) >> ((uint8_t)(int8_t)((uint16_t)(int8_t)((int16_t)(int16_t)v0 >> ((uint8_t)(int16_t)32767UL & 15)) >> ((uint8_t)(uint8_t)((uint16_t)(uint32_t)in8(15) - (uint16_t)(int32_t)la[(uint8_t)(uint8_t)((int16_t)(int32_t)v1 / (int16_t)(((uint16_t)(uint16_t)2147483648UL & 0x7F) | 1)) % 6]) & 15)) & 15));
    int8_t v3 = (int8_t)((uint16_t)(int32_t)((uint32_t)(uint8_t)(((uint8_t)GA[(uint8_t)(uint8_t)in8(7) & 7] && (uint16_t)v1) || (uint8_t)2UL) * (uint32_t)(uint8_t)(~(uint16_t)(int8_t)v0)) & (uint16_t)(uint8_t)((uint16_t)(int32_t)((uint32_t)(uint16_t)128UL / ((uint32_t)(uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(int16_t)in32(0) >> ((uint8_t)(int32_t)v1 & 15)) & 7] | 1)) * (uint16_t)(uint8_t)((uint16_t)(uint8_t)128UL | (uint16_t)(uint16_t)v1)));
    int32_t acc = (int32_t)((int32_t)v1 ? (int32_t)1391988364UL : (int32_t)in32(10));
    for (uint8_t i = 0; i < (in8(6) & 7); i++) {
        acc = (int32_t)((uint32_t)(uint32_t)((uint32_t)(int32_t)i << ((uint8_t)(int32_t)v3 & 31)) % ((uint32_t)(uint16_t)la[(uint8_t)(uint8_t)1UL % 6] | 1));
    }
    return (int32_t)((uint32_t)(uint8_t)((uint8_t)in16(12) ? (uint8_t)((uint16_t)(uint16_t)in16(2) * (uint16_t)(int8_t)la[(uint8_t)(uint8_t)((uint16_t)v0 >= (uint16_t)v1) % 6]) : (uint8_t)v3) >> ((uint8_t)(uint8_t)((uint16_t)(int8_t)((int16_t)(uint8_t)v1 >> ((uint8_t)(uint32_t)KT[(uint8_t)(uint8_t)((int32_t)v1 <= (int32_t)v1) & 7] & 15)) >> ((uint8_t)(int8_t)(!(uint16_t)(int16_t)in32(9)) & 15)) & 31));
}

NOINLINE static int32_t f2(void)
{
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)((uint16_t)(uint16_t)((uint16_t)(int16_t)in32(6) << ((uint8_t)(int8_t)HF[(uint8_t)(uint8_t)((uint16_t)(int8_t)in16(11) % ((uint16_t)(int16_t)in8(9) | 1)) & 1]((uint16_t)(uint16_t)((uint16_t)(int32_t)in8(12) >> ((uint8_t)(uint32_t)32767UL & 15))) & 15)) + (uint16_t)(int8_t)((uint16_t)(int32_t)in32(12) >> ((uint8_t)(uint16_t)GA[(uint8_t)(uint8_t)in8(9) & 7] & 15)));
    st.b = (int16_t)((int16_t)(~(uint16_t)(int8_t)in8(13)) ? (int16_t)((uint16_t)(int32_t)HF[(uint8_t)(uint8_t)in8(0) & 1]((uint16_t)(uint16_t)7UL) & (uint16_t)(uint32_t)1UL) : (int16_t)((uint16_t)(uint8_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in32(6) << ((uint8_t)(int8_t)2UL & 15)) & 7] << ((uint8_t)(uint8_t)in32(5) & 15)));
    st.c = (uint32_t)((uint32_t)(uint32_t)32767UL % ((uint32_t)(uint8_t)((uint16_t)(int32_t)in8(0) / ((uint16_t)(uint32_t)KT[(uint8_t)(uint8_t)(!(uint16_t)(uint16_t)255UL) & 7] | 1)) | 1));
    int32_t v0 = (int32_t)((int32_t)(int16_t)((int16_t)(int8_t)((int8_t)in8(1) ? (int8_t)GA[(uint8_t)(uint8_t)((uint8_t)in32(3) ? (uint8_t)in32(0) : (uint8_t)in32(4)) & 7] : (int8_t)in16(1)) % (int16_t)(((uint16_t)(int8_t)((uint16_t)(uint32_t)in32(7) + (uint16_t)(int16_t)GA[(uint8_t)(uint8_t)((int8_t)in8(15) == (int8_t)in8(1)) & 7]) & 0x7F) | 1)) % (int32_t)(((uint32_t)(uint32_t)(~(uint32_t)(int32_t)((int32_t)HF[(uint8_t)(uint8_t)(((uint8_t)in16(13) && (uint16_t)in16(12)) || (uint8_t)in32(8)) & 1]((uint16_t)(uint16_t)((uint16_t)(int16_t)st.a / ((uint16_t)(int8_t)in8(6) | 1))) ? (int32_t)GA[(uint8_t)(uint8_t)((int16_t)(int32_t)in16(12) >> ((uint8_t)(int16_t)in32(10) & 15)) & 7] : (int32_t)HF[(uint8_t)(uint8_t)((uint8_t)in8(8) < (uint8_t)in32(5)) & 1]((uint16_t)(uint16_t)((int8_t)in16(14) == (int8_t)in8(1))))) & 0x7F) | 1));
    return (int32_t)((int32_t)((uint32_t)(int16_t)(~(uint16_t)(int8_t)0UL) << ((uint8_t)(uint8_t)v0 & 31)) ? (int32_t)v0 : (int32_t)in16(4));
}

void run_tests(void)
{
    put32((uint32_t)f0());
    put32((uint32_t)f0());
    put32((uint32_t)f1());
    put32((uint32_t)f1());
    put32((uint32_t)f2());
    put32((uint32_t)f2());
}

