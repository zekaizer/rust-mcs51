// RUN: => 02 00 00 00 02 00 00 00 22 00 00 00 22 00 00 00 00 00 00 00 00 00 00 00 01 00 00 00 01 00 00 00 24 00 00 00 24 00 00 00 00 00 00 00 00 00 00 00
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
static uint16_t GA[8] = {(uint16_t)0xA632UL, (uint16_t)0x56D4UL, (uint16_t)0x3EB7UL, (uint16_t)0xA167UL, (uint16_t)0x8807UL, (uint16_t)0x45BBUL, (uint16_t)0xD51UL, (uint16_t)0x6B5CUL};
static const uint8_t KT[8] = {(uint8_t)0x34UL, (uint8_t)0x55UL, (uint8_t)0xF3UL, (uint8_t)0xB5UL, (uint8_t)0xB7UL, (uint8_t)0xC9UL, (uint8_t)0xDCUL, (uint8_t)0xD8UL};
NOINLINE static int8_t f0(int8_t p0, int32_t p1)
{
    int8_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (int8_t)((uint16_t)(uint16_t)((uint16_t)(int32_t)j >> ((uint8_t)(uint8_t)in32(7) & 15)) * (uint16_t)(int16_t)KT[(uint8_t)(uint8_t)p1 & 7]);
    { int8_t *pp = &la[2]; pp[(uint8_t)(uint8_t)256UL & 1] = (int8_t)((uint16_t)(uint8_t)((uint16_t)(int32_t)2147483648UL % ((uint16_t)(uint32_t)in16(4) | 1)) / ((uint16_t)(uint16_t)((uint8_t)p1 < (uint8_t)HF[(uint8_t)(uint8_t)p0 & 1]((uint16_t)(uint16_t)p1)) | 1)); }
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)((uint8_t)((uint16_t)(int8_t)127UL * (uint16_t)(int16_t)p0) ? (uint8_t)((uint16_t)(int32_t)p1 | (uint16_t)(uint16_t)32768UL) : (uint8_t)((uint16_t)(uint16_t)in32(8) - (uint16_t)(int8_t)p1));
    st.b = (int16_t)((uint16_t)(int8_t)((int16_t)(uint32_t)HF[(uint8_t)(uint8_t)(~(uint16_t)(uint16_t)3UL) & 1]((uint16_t)(uint16_t)((uint16_t)(uint16_t)p1 * (uint16_t)(uint32_t)la[(uint8_t)(uint8_t)((uint16_t)(int8_t)p1 / ((uint16_t)(uint16_t)p0 | 1)) % 6])) >> ((uint8_t)(uint8_t)in16(3) & 15)) ^ (uint16_t)(uint16_t)((uint16_t)(int32_t)in32(2) / ((uint16_t)(uint16_t)la[(uint8_t)(uint8_t)in8(12) % 6] | 1)));
    st.c = (uint32_t)((uint32_t)(uint16_t)(!(uint16_t)(int8_t)p0) / ((uint32_t)(uint16_t)((uint16_t)(int32_t)p1 - (uint16_t)(int32_t)in8(7)) | 1));
    GA[(uint8_t)(uint8_t)p1 & 7] = (uint16_t)in32(10);
    uint32_t v0 = (uint32_t)((uint32_t)(uint16_t)st.a - (uint32_t)(uint16_t)((uint16_t)(int8_t)((uint16_t)(uint8_t)4294967295UL + (uint16_t)(int8_t)in16(14)) - (uint16_t)(uint32_t)((int32_t)(uint16_t)p0 / (int32_t)(((uint32_t)(int16_t)256UL & 0x7F) | 1))));
    uint32_t v1 = (uint32_t)((uint32_t)(int16_t)256UL << ((uint8_t)(int16_t)((int16_t)(int16_t)((uint16_t)(uint32_t)in32(8) * (uint16_t)(uint32_t)1UL) / (int16_t)(((uint16_t)(int16_t)(((uint8_t)p0 && (uint16_t)v0) || (uint8_t)v0) & 0x7F) | 1)) & 31));
    int16_t v2 = (int16_t)((uint16_t)(uint8_t)((uint16_t)(int16_t)st.a + (uint16_t)(uint8_t)((uint16_t)(int8_t)KT[(uint8_t)(uint8_t)(((uint8_t)in32(12) && (uint16_t)in8(7)) || (uint8_t)v0) & 7] + (uint16_t)(uint32_t)v0)) % ((uint16_t)(uint8_t)in32(6) | 1));
    int8_t v3 = (int8_t)((int8_t)((int8_t)((uint16_t)(int32_t)in32(0) / ((uint16_t)(int32_t)255UL | 1)) ? (int8_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint16_t)2UL - (uint16_t)(int8_t)v0) & 7] : (int8_t)(((uint8_t)p0 && (uint16_t)255UL) || (uint8_t)1UL)) ? (int8_t)((uint16_t)(int16_t)((int16_t)(uint16_t)GA[(uint8_t)(uint8_t)((uint16_t)(int32_t)p1 & (uint16_t)(int32_t)in32(2)) & 7] >> ((uint8_t)(uint32_t)GA[(uint8_t)(uint8_t)((uint8_t)4009414854UL ? (uint8_t)2147483648UL : (uint8_t)p1) & 7] & 15)) + (uint16_t)(uint16_t)(~(uint16_t)(int8_t)st.a)) : (int8_t)(((uint8_t)((uint8_t)in8(2) ? (uint8_t)st.a : (uint8_t)v2) && (uint16_t)((uint16_t)(int8_t)in8(6) + (uint16_t)(uint32_t)v1)) || (uint8_t)((uint16_t)(int32_t)KT[(uint8_t)(uint8_t)(((uint8_t)in8(12) && (uint16_t)p1) || (uint8_t)127UL) & 7] << ((uint8_t)(int8_t)256UL & 15))));
    return (int8_t)((uint16_t)(uint32_t)((uint32_t)((uint32_t)(int8_t)2UL / ((uint32_t)(int8_t)in16(3) | 1)) != (uint32_t)((uint32_t)(uint32_t)la[(uint8_t)(uint8_t)(((uint8_t)in8(3) && (uint16_t)v2) || (uint8_t)32768UL) % 6] - (uint32_t)(uint32_t)p0)) + (uint16_t)(int32_t)((int32_t)(int16_t)((uint32_t)32767UL > (uint32_t)p0) >> ((uint8_t)(uint8_t)(!(uint16_t)(uint16_t)3UL) & 31)));
}

NOINLINE static uint32_t f1(void)
{
    uint8_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (uint8_t)((int16_t)(int16_t)((uint16_t)(uint8_t)in16(13) * (uint16_t)(int32_t)65535UL) >> ((uint8_t)(int16_t)((int32_t)in32(5) == (int32_t)4294967295UL) & 15));
    { uint8_t *pp = &la[1]; pp[(uint8_t)(uint8_t)((int16_t)HF[(uint8_t)(uint8_t)((int16_t)(int32_t)256UL >> ((uint8_t)(int16_t)in16(6) & 15)) & 1]((uint16_t)(uint16_t)((uint16_t)in32(1) ? (uint16_t)in16(8) : (uint16_t)in16(12))) <= (int16_t)GA[(uint8_t)(uint8_t)((uint16_t)in16(2) == (uint16_t)32767UL) & 7]) & 1] = (uint8_t)((uint16_t)(int8_t)in8(6) - (uint16_t)(uint32_t)((uint32_t)(int8_t)GA[(uint8_t)(uint8_t)((int16_t)(int32_t)in32(9) >> ((uint8_t)(int16_t)in8(5) & 15)) & 7] * (uint32_t)(int8_t)in8(3))); }
    GA[(uint8_t)(uint8_t)in32(8) & 7] = (uint16_t)((int16_t)(int8_t)((uint16_t)(int8_t)in8(14) * (uint16_t)(uint32_t)in32(8)) % (int16_t)(((uint16_t)(uint16_t)((uint16_t)(uint8_t)HF[(uint8_t)(uint8_t)(!(uint16_t)(int32_t)in16(0)) & 1]((uint16_t)(uint16_t)in32(3)) + (uint16_t)(int16_t)in8(0)) & 0x7F) | 1));
    int8_t v0 = (int8_t)((uint16_t)(int32_t)((uint32_t)(uint8_t)((uint16_t)(uint16_t)in8(15) + (uint16_t)(uint16_t)in8(15)) << ((uint8_t)(int8_t)(((uint8_t)in16(7) && (uint16_t)in32(1)) || (uint8_t)65535UL) & 31)) + (uint16_t)(int16_t)la[(uint8_t)(uint8_t)((uint16_t)(int8_t)in16(3) % ((uint16_t)(int16_t)in8(9) | 1)) % 6]);
    uint8_t v1 = (uint8_t)la[(uint8_t)(uint8_t)((uint16_t)(int8_t)v0 ^ (uint16_t)(int16_t)v0) % 6];
    uint16_t v2 = (uint16_t)((uint16_t)(int32_t)v1 << ((uint8_t)(uint8_t)in32(10) & 15));
    uint32_t v3 = (uint32_t)((uint32_t)(int16_t)65535UL % ((uint32_t)(int16_t)(!(uint16_t)(uint32_t)((uint32_t)la[(uint8_t)(uint8_t)((uint32_t)v0 <= (uint32_t)v2) % 6] ? (uint32_t)in16(4) : (uint32_t)v0)) | 1));
    return (uint32_t)((uint32_t)(uint16_t)((uint16_t)(((uint8_t)v2 && (uint16_t)v2) || (uint8_t)7UL) ? (uint16_t)((int16_t)(uint16_t)la[(uint8_t)(uint8_t)(((uint8_t)2147483648UL && (uint16_t)v1) || (uint8_t)v2) % 6] / (int16_t)(((uint16_t)(uint32_t)GA[(uint8_t)(uint8_t)((uint16_t)(int32_t)v3 + (uint16_t)(int32_t)v1) & 7] & 0x7F) | 1)) : (uint16_t)((uint16_t)(int8_t)in8(1) >> ((uint8_t)(uint8_t)in16(9) & 15))) - (uint32_t)(uint8_t)((uint16_t)(uint8_t)v2 * (uint16_t)(uint8_t)((uint16_t)(uint16_t)in32(11) << ((uint8_t)(int8_t)2147483648UL & 15))));
}

NOINLINE static uint16_t f2(void)
{
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)((uint8_t)((uint16_t)(uint32_t)in8(7) >> ((uint8_t)(uint32_t)2UL & 15)) ? (uint8_t)((uint16_t)(uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(int16_t)in8(0) - (uint16_t)(uint8_t)in8(0)) & 7] + (uint16_t)(int16_t)KT[(uint8_t)(uint8_t)in8(13) & 7]) : (uint8_t)(~(uint16_t)(uint8_t)in16(11)));
    st.b = (int16_t)KT[(uint8_t)(uint8_t)((int16_t)(int16_t)in32(10) >> ((uint8_t)(int16_t)2UL & 15)) & 7];
    st.c = (uint32_t)((int32_t)(uint8_t)((uint16_t)(uint16_t)in32(8) | (uint16_t)(int16_t)in16(12)) >> ((uint8_t)(int8_t)((uint8_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in16(1) >> ((uint8_t)(int32_t)in32(4) & 15)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint8_t)KT[(uint8_t)(uint8_t)in32(2) & 7] % ((uint16_t)(int16_t)127UL | 1))) >= (uint8_t)in16(6)) & 31));
    uint16_t v0 = (uint16_t)((uint16_t)(uint8_t)in32(8) + (uint16_t)(uint8_t)((uint16_t)(uint16_t)((int16_t)(uint16_t)in16(7) >> ((uint8_t)(int32_t)in8(3) & 15)) << ((uint8_t)(uint16_t)((uint16_t)(uint8_t)128UL >> ((uint8_t)(int32_t)in8(8) & 15)) & 15)));
    int8_t v1 = (int8_t)((uint16_t)(int8_t)((int32_t)KT[(uint8_t)(uint8_t)(~(uint16_t)(uint32_t)128UL) & 7] == (int32_t)((uint32_t)(uint8_t)v0 + (uint32_t)(int16_t)0UL)) >> ((uint8_t)(int32_t)((uint32_t)(int8_t)((uint16_t)(uint8_t)v0 * (uint16_t)(uint16_t)in8(7)) - (uint32_t)(uint16_t)((uint16_t)(int16_t)3UL + (uint16_t)(int8_t)GA[(uint8_t)(uint8_t)v0 & 7])) & 15));
    int16_t v2 = (int16_t)((int16_t)((int16_t)(uint8_t)((int16_t)(int16_t)v1 / (int16_t)(((uint16_t)(int16_t)in16(9) & 0x7F) | 1)) >> ((uint8_t)(int16_t)(~(uint16_t)(int32_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint32_t)in8(3) * (uint16_t)(int16_t)v1) & 7]) & 15)) ? (int16_t)((uint8_t)((uint16_t)(uint8_t)st.c >> ((uint8_t)(uint8_t)2524713326UL & 15)) > (uint8_t)((uint16_t)(uint32_t)v1 - (uint16_t)(int8_t)HF[(uint8_t)(uint8_t)(!(uint16_t)(int16_t)v1) & 1]((uint16_t)(uint16_t)((uint16_t)(uint16_t)HF[(uint8_t)(uint8_t)((uint8_t)v0 ? (uint8_t)in32(3) : (uint8_t)v0) & 1]((uint16_t)(uint16_t)((uint16_t)v0 ? (uint16_t)v1 : (uint16_t)v0)) >> ((uint8_t)(int32_t)in16(13) & 15))))) : (int16_t)(!(uint16_t)(int32_t)(((uint8_t)GA[(uint8_t)(uint8_t)((uint16_t)(int16_t)v1 + (uint16_t)(int32_t)32767UL) & 7] && (uint16_t)KT[(uint8_t)(uint8_t)in8(2) & 7]) || (uint8_t)HF[(uint8_t)(uint8_t)((int16_t)(uint16_t)in32(10) >> ((uint8_t)(uint32_t)v1 & 15)) & 1]((uint16_t)(uint16_t)((int16_t)(uint16_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint32_t)in32(11) / ((uint16_t)(int32_t)2UL | 1)) & 7] >> ((uint8_t)(uint8_t)4270709192UL & 15))))));
    uint16_t acc = (uint16_t)((int16_t)(uint8_t)in16(12) % (int16_t)(((uint16_t)(int16_t)KT[(uint8_t)(uint8_t)((int16_t)(uint16_t)v2 >> ((uint8_t)(int16_t)v0 & 15)) & 7] & 0x7F) | 1));
    for (uint8_t i = 0; i < (in8(10) & 7); i++) {
        acc = (uint16_t)((uint16_t)(uint32_t)in16(12) % ((uint16_t)(uint8_t)((int16_t)(int8_t)4294967295UL % (int16_t)(((uint16_t)(int16_t)128UL & 0x7F) | 1)) | 1));
    }
    return (uint16_t)((uint8_t)((uint16_t)(uint8_t)((uint16_t)(uint32_t)v0 >> ((uint8_t)(uint32_t)GA[(uint8_t)(uint8_t)((uint16_t)(int16_t)acc << ((uint8_t)(int8_t)in8(7) & 15)) & 7] & 15)) & (uint16_t)(uint8_t)1UL) < (uint8_t)((uint16_t)(uint16_t)((uint16_t)(uint16_t)GA[(uint8_t)(uint8_t)(((uint8_t)v0 && (uint16_t)v2) || (uint8_t)v2) & 7] % ((uint16_t)(uint32_t)st.b | 1)) % ((uint16_t)(uint8_t)((uint16_t)(int8_t)acc ^ (uint16_t)(uint8_t)2UL) | 1)));
}

void run_tests(void)
{
    put32((uint32_t)f0((int8_t)((int8_t)((uint16_t)(int32_t)GA[(uint8_t)(uint8_t)((uint32_t)in32(12) != (uint32_t)in32(4)) & 7] + (uint16_t)(uint32_t)GA[(uint8_t)(uint8_t)in8(2) & 7]) ? (int8_t)((uint16_t)(uint8_t)2147483648UL + (uint16_t)(int32_t)in16(14)) : (int8_t)((int8_t)in16(2) >= (int8_t)KT[(uint8_t)(uint8_t)((uint16_t)(int32_t)in8(12) >> ((uint8_t)(uint8_t)255UL & 15)) & 7])), (int32_t)((int32_t)(uint32_t)((uint32_t)(int8_t)in8(12) - (uint32_t)(uint16_t)in8(11)) / (int32_t)(((uint32_t)(uint8_t)((uint16_t)(int8_t)in16(14) << ((uint8_t)(uint8_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint32_t)in16(0) % ((uint16_t)(int16_t)2UL | 1)) & 7] & 15)) & 0x7F) | 1))));
    put32((uint32_t)f0((int8_t)in32(9), (int32_t)((uint32_t)(int32_t)((int32_t)(uint16_t)in32(11) >> ((uint8_t)(int16_t)GA[(uint8_t)(uint8_t)(((uint8_t)1UL && (uint16_t)in32(1)) || (uint8_t)in8(4)) & 7] & 31)) - (uint32_t)(uint16_t)in8(2))));
    put32((uint32_t)f1());
    put32((uint32_t)f1());
    put32((uint32_t)f2());
    put32((uint32_t)f2());
}

