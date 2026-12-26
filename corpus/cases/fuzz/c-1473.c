// RUN: => 2d 00 00 00 2d 00 00 00 00 00 00 00 00 00 00 00 78 56 00 00 78 56 00 00 56 00 00 00 56 00 00 00 00 00 00 00 00 00 00 00 01 00 00 00 01 00 00 00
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
static uint8_t GA[8] = {(uint8_t)0x77UL, (uint8_t)0xF4UL, (uint8_t)0xC8UL, (uint8_t)0xDDUL, (uint8_t)0xD0UL, (uint8_t)0xC4UL, (uint8_t)0x10UL, (uint8_t)0x61UL};
static const int16_t KT[8] = {(int16_t)0xFFFFE3DFUL, (int16_t)0x5B0DUL, (int16_t)0x24E6UL, (int16_t)0xFFFFEAC5UL, (int16_t)0xFFFFFD34UL, (int16_t)0x2DEAUL, (int16_t)0x2942UL, (int16_t)0x6490UL};
NOINLINE static uint16_t f0(void)
{
    int8_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (int8_t)in32(6);
    { int8_t *pp = &la[4]; pp[(uint8_t)(uint8_t)((uint16_t)(int16_t)in16(12) - (uint16_t)(uint32_t)in8(0)) & 1] = (int8_t)la[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in32(1) ^ (uint16_t)(int8_t)in8(12)) % 6]; }
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)in16(12);
    st.b = (int16_t)KT[(uint8_t)(uint8_t)((uint8_t)in16(3) ? (uint8_t)in16(11) : (uint8_t)in32(2)) & 7];
    st.c = (uint32_t)((uint32_t)in32(12) ? (uint32_t)((uint32_t)(int16_t)in32(3) / ((uint32_t)(uint8_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint32_t)in32(1) << ((uint8_t)(int16_t)in32(10) & 15)) & 7] | 1)) : (uint32_t)((int32_t)(uint32_t)in16(2) >> ((uint8_t)(int32_t)in32(12) & 31)));
    GA[(uint8_t)(uint8_t)(((uint8_t)0UL && (uint16_t)KT[(uint8_t)(uint8_t)((uint16_t)(int32_t)in8(9) - (uint16_t)(uint32_t)in32(1)) & 7]) || (uint8_t)in8(11)) & 7] = (uint8_t)((int16_t)(int16_t)((uint16_t)(int16_t)in16(0) * (uint16_t)(int8_t)in32(0)) / (int16_t)(((uint16_t)(int16_t)((uint16_t)(int32_t)in8(8) - (uint16_t)(int16_t)in16(10)) & 0x7F) | 1));
    int16_t v0 = (int16_t)((int16_t)(uint32_t)(((uint8_t)((uint16_t)in32(9) <= (uint16_t)in32(10)) && (uint16_t)((uint16_t)(uint8_t)in16(0) / ((uint16_t)(uint16_t)in16(2) | 1))) || (uint8_t)((uint16_t)(int16_t)2147483648UL * (uint16_t)(uint8_t)in16(11))) / (int16_t)(((uint16_t)(uint16_t)(((uint8_t)((uint16_t)(int16_t)in16(1) / ((uint16_t)(int8_t)in8(0) | 1)) && (uint16_t)((uint16_t)(int32_t)in8(9) % ((uint16_t)(int8_t)3UL | 1))) || (uint8_t)(((uint8_t)in16(13) && (uint16_t)in8(1)) || (uint8_t)in16(0))) & 0x7F) | 1));
    uint16_t acc = (uint16_t)((uint16_t)(int8_t)v0 << ((uint8_t)(int8_t)in8(14) & 15));
    for (uint8_t i = 0; i < (in8(10) & 7); i++) {
        acc = (uint16_t)((uint16_t)(uint16_t)((uint16_t)(uint8_t)acc - (uint16_t)(uint8_t)in32(12)) - (uint16_t)(int16_t)((int32_t)acc > (int32_t)v0));
    }
    return (uint16_t)((uint16_t)(uint8_t)((int16_t)(uint8_t)((uint16_t)(uint32_t)in32(6) / ((uint16_t)(int8_t)in8(7) | 1)) / (int16_t)(((uint16_t)(uint32_t)((uint32_t)(uint8_t)v0 ^ (uint32_t)(uint16_t)la[(uint8_t)(uint8_t)v0 % 6]) & 0x7F) | 1)) ^ (uint16_t)(int32_t)acc);
}

NOINLINE static int8_t f1(uint16_t p0)
{
    int32_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (int32_t)in16(7);
    { int32_t *pp = &la[4]; pp[(uint8_t)(uint8_t)((uint16_t)(int8_t)HF[(uint8_t)(uint8_t)((uint16_t)(int32_t)in16(10) - (uint16_t)(int32_t)p0) & 1]((uint16_t)(uint16_t)((int16_t)(uint16_t)in8(14) % (int16_t)(((uint16_t)(uint32_t)in16(10) & 0x7F) | 1))) << ((uint8_t)(int16_t)la[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in8(3) << ((uint8_t)(int8_t)2052069924UL & 15)) % 6] & 15)) & 1] = (int32_t)((uint32_t)(int8_t)1318135848UL - (uint32_t)(uint16_t)in8(9)); }
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)((uint16_t)(uint16_t)p0 + (uint16_t)(uint8_t)((uint16_t)(uint8_t)p0 << ((uint8_t)(uint8_t)p0 & 15)));
    st.b = (int16_t)((int16_t)(uint8_t)((uint16_t)(int32_t)p0 - (uint16_t)(int32_t)la[(uint8_t)(uint8_t)(~(uint16_t)(uint8_t)p0) % 6]) / (int16_t)(((uint16_t)(uint8_t)((int16_t)(uint16_t)p0 >> ((uint8_t)(int8_t)la[(uint8_t)(uint8_t)((uint16_t)(uint16_t)305419896UL % ((uint16_t)(int8_t)p0 | 1)) % 6] & 15)) & 0x7F) | 1));
    st.c = (uint32_t)(((uint8_t)((int16_t)(uint8_t)in16(7) >> ((uint8_t)(int32_t)p0 & 15)) && (uint16_t)((uint16_t)(int8_t)p0 / ((uint16_t)(int16_t)HF[(uint8_t)(uint8_t)((uint16_t)(int8_t)65535UL / ((uint16_t)(uint8_t)in32(12) | 1)) & 1]((uint16_t)(uint16_t)GA[(uint8_t)(uint8_t)(!(uint16_t)(uint32_t)p0) & 7]) | 1))) || (uint8_t)(!(uint16_t)(uint16_t)HF[(uint8_t)(uint8_t)((uint16_t)(int16_t)in32(0) ^ (uint16_t)(uint32_t)256UL) & 1]((uint16_t)(uint16_t)in32(6))));
    int16_t v0 = (int16_t)((uint16_t)(int8_t)((uint16_t)(uint32_t)((int32_t)p0 <= (int32_t)p0) - (uint16_t)(int32_t)p0) & (uint16_t)(uint8_t)((int16_t)(uint32_t)((int32_t)(int8_t)p0 % (int32_t)(((uint32_t)(int32_t)in16(7) & 0x7F) | 1)) >> ((uint8_t)(int8_t)(((uint8_t)KT[(uint8_t)(uint8_t)((uint16_t)(int16_t)in16(9) + (uint16_t)(int8_t)in32(1)) & 7] && (uint16_t)KT[(uint8_t)(uint8_t)((int16_t)(int32_t)p0 >> ((uint8_t)(uint32_t)p0 & 15)) & 7]) || (uint8_t)p0) & 15)));
    uint32_t v1 = (uint32_t)((uint32_t)(uint16_t)v0 & (uint32_t)(uint16_t)(((uint8_t)((int16_t)(uint32_t)HF[(uint8_t)(uint8_t)in32(6) & 1]((uint16_t)(uint16_t)((int16_t)(int16_t)HF[(uint8_t)(uint8_t)((uint16_t)v0 == (uint16_t)65535UL) & 1]((uint16_t)(uint16_t)((int16_t)(int8_t)v0 % (int16_t)(((uint16_t)(int16_t)HF[(uint8_t)(uint8_t)((uint8_t)in8(10) ? (uint8_t)in32(3) : (uint8_t)p0) & 1]((uint16_t)(uint16_t)in16(8)) & 0x7F) | 1))) >> ((uint8_t)(int32_t)p0 & 15))) >> ((uint8_t)(uint16_t)in16(12) & 15)) && (uint16_t)((uint16_t)(int16_t)p0 * (uint16_t)(int32_t)in32(8))) || (uint8_t)((uint16_t)(uint8_t)la[(uint8_t)(uint8_t)((uint16_t)(uint32_t)v0 + (uint16_t)(uint8_t)in16(5)) % 6] >> ((uint8_t)(uint16_t)p0 & 15))));
    uint16_t v2 = (uint16_t)((uint16_t)(uint16_t)((uint16_t)(int32_t)((uint32_t)(int32_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint16_t)v0 + (uint16_t)(int16_t)p0) & 7] - (uint32_t)(int8_t)v1) * (uint16_t)(int16_t)(((uint8_t)v1 && (uint16_t)la[(uint8_t)(uint8_t)((uint16_t)(int8_t)v0 >> ((uint8_t)(uint8_t)in16(4) & 15)) % 6]) || (uint8_t)v1)) % ((uint16_t)(uint8_t)((uint16_t)(int16_t)((uint16_t)(int8_t)v1 * (uint16_t)(uint32_t)0UL) >> ((uint8_t)(uint8_t)((int16_t)(uint16_t)v1 >> ((uint8_t)(int8_t)v0 & 15)) & 15)) | 1));
    return (int8_t)((int16_t)(uint16_t)((int16_t)(int16_t)((int16_t)(uint8_t)la[(uint8_t)(uint8_t)((int8_t)v0 >= (int8_t)305419896UL) % 6] / (int16_t)(((uint16_t)(uint32_t)v1 & 0x7F) | 1)) % (int16_t)(((uint16_t)(uint16_t)(((uint8_t)v1 && (uint16_t)4294967295UL) || (uint8_t)p0) & 0x7F) | 1)) >> ((uint8_t)(uint32_t)KT[(uint8_t)(uint8_t)v0 & 7] & 15));
}

NOINLINE static int16_t f2(void)
{
    uint8_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (uint8_t)(((uint8_t)((uint8_t)in32(8) ? (uint8_t)KT[(uint8_t)(uint8_t)1UL & 7] : (uint8_t)j) && (uint16_t)((uint16_t)(int8_t)256UL << ((uint8_t)(uint16_t)in32(11) & 15))) || (uint8_t)(((uint8_t)j && (uint16_t)3UL) || (uint8_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint32_t)j << ((uint8_t)(uint32_t)127UL & 15)) & 7]));
    { uint8_t *pp = &la[1]; pp[(uint8_t)(uint8_t)in32(5) & 1] = (uint8_t)(((uint8_t)(((uint8_t)in8(9) && (uint16_t)in8(8)) || (uint8_t)in16(13)) && (uint16_t)((uint16_t)(int8_t)3UL % ((uint16_t)(uint8_t)2147483648UL | 1))) || (uint8_t)in32(1)); }
    GA[(uint8_t)(uint8_t)in16(13) & 7] = (uint8_t)in8(1);
    uint16_t v0 = (uint16_t)((uint16_t)(int8_t)((uint16_t)(int16_t)(((uint8_t)HF[(uint8_t)(uint8_t)((int32_t)in8(15) < (int32_t)in32(6)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint32_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint32_t)in16(1) / ((uint16_t)(int32_t)in16(11) | 1)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint32_t)in32(2) << ((uint8_t)(uint32_t)HF[(uint8_t)(uint8_t)((uint16_t)(int32_t)in32(6) << ((uint8_t)(int16_t)4294967295UL & 15)) & 1]((uint16_t)(uint16_t)((int32_t)la[(uint8_t)(uint8_t)((uint16_t)(uint16_t)2UL * (uint16_t)(uint32_t)in8(5)) % 6] != (int32_t)in8(12))) & 15))) * (uint16_t)(uint8_t)in16(9))) && (uint16_t)in16(8)) || (uint8_t)in32(3)) << ((uint8_t)(int16_t)((int16_t)HF[(uint8_t)(uint8_t)((int16_t)(uint8_t)in16(8) / (int16_t)(((uint16_t)(uint32_t)in32(4) & 0x7F) | 1)) & 1]((uint16_t)(uint16_t)((uint8_t)2UL > (uint8_t)in16(11))) ? (int16_t)in16(13) : (int16_t)in8(14)) & 15)) + (uint16_t)(uint8_t)((uint16_t)(int32_t)((uint32_t)(int32_t)in16(8) >> ((uint8_t)(uint32_t)HF[(uint8_t)(uint8_t)(((uint8_t)in32(7) && (uint16_t)in32(9)) || (uint8_t)in32(0)) & 1]((uint16_t)(uint16_t)((int16_t)(uint16_t)256UL >> ((uint8_t)(uint8_t)128UL & 15))) & 31)) - (uint16_t)(int32_t)((int32_t)(uint16_t)in16(2) >> ((uint8_t)(int32_t)in8(0) & 31))));
    uint32_t v1 = (uint32_t)((uint32_t)(uint8_t)((uint16_t)(uint32_t)((uint32_t)(int32_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint8_t)v0 / ((uint16_t)(int32_t)in16(4) | 1)) & 7] >> ((uint8_t)(int16_t)1UL & 31)) - (uint16_t)(uint16_t)((uint16_t)(uint8_t)v0 + (uint16_t)(uint16_t)65535UL)) * (uint32_t)(uint32_t)((uint32_t)(int32_t)((uint32_t)(int16_t)in32(9) % ((uint32_t)(uint32_t)la[(uint8_t)(uint8_t)(!(uint16_t)(int32_t)v0) % 6] | 1)) + (uint32_t)(uint8_t)(((uint8_t)v0 && (uint16_t)in32(3)) || (uint8_t)KT[(uint8_t)(uint8_t)((uint16_t)(int32_t)in32(5) + (uint16_t)(int32_t)in8(15)) & 7])));
    int8_t v2 = (int8_t)in8(4);
    uint8_t acc = (uint8_t)((uint16_t)(uint16_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint32_t)v1 + (uint16_t)(int8_t)v1) & 1]((uint16_t)(uint16_t)(((uint8_t)HF[(uint8_t)(uint8_t)3UL & 1]((uint16_t)(uint16_t)((uint16_t)(int8_t)4294967295UL - (uint16_t)(uint8_t)in8(5))) && (uint16_t)v2) || (uint8_t)v2)) - (uint16_t)(int8_t)v0);
    for (uint8_t i = 0; i < (in8(11) & 7); i++) {
        acc = (uint8_t)(((uint8_t)(((uint8_t)i && (uint16_t)acc) || (uint8_t)acc) && (uint16_t)((uint16_t)(uint16_t)in8(6) - (uint16_t)(int32_t)in32(7))) || (uint8_t)((int32_t)KT[(uint8_t)(uint8_t)(((uint8_t)in8(6) && (uint16_t)in16(7)) || (uint8_t)v0) & 7] <= (int32_t)v2));
    }
    return (int16_t)in16(6);
}

void run_tests(void)
{
    put32((uint32_t)f0());
    put32((uint32_t)f0());
    put32((uint32_t)f1((uint16_t)(((uint8_t)((int16_t)(uint8_t)2175611713UL / (int16_t)(((uint16_t)(uint16_t)in32(2) & 0x7F) | 1)) && (uint16_t)((uint16_t)(int16_t)in8(3) & (uint16_t)(int16_t)HF[(uint8_t)(uint8_t)((int8_t)in8(5) <= (int8_t)in8(2)) & 1]((uint16_t)(uint16_t)((int16_t)(int8_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in16(2) + (uint16_t)(int32_t)in8(4)) & 1]((uint16_t)(uint16_t)KT[(uint8_t)(uint8_t)2694079785UL & 7]) >> ((uint8_t)(uint8_t)2UL & 15))))) || (uint8_t)((uint8_t)in8(2) ? (uint8_t)255UL : (uint8_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in32(4) + (uint16_t)(int32_t)in16(14)) & 7]))));
    put32((uint32_t)f1((uint16_t)((uint16_t)(int32_t)in32(11) * (uint16_t)(uint16_t)((uint16_t)(int32_t)7UL / ((uint16_t)(int16_t)in16(5) | 1)))));
    put32((uint32_t)f2());
    put32((uint32_t)f2());
}

