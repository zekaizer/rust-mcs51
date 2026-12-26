// RUN: => 84 00 00 00 84 00 00 00 01 00 00 00 01 00 00 00 3e ff ff ff 3e ff ff ff ff 00 00 00 ff 00 00 00 04 02 00 00 b1 02 00 00 fe ff ff ff fe ff ff ff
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
static uint8_t GA[8] = {(uint8_t)0x66UL, (uint8_t)0x7DUL, (uint8_t)0x2CUL, (uint8_t)0xD5UL, (uint8_t)0xF7UL, (uint8_t)0x31UL, (uint8_t)0x60UL, (uint8_t)0x26UL};
static const int8_t KT[8] = {(int8_t)0xFFFFFF92UL, (int8_t)0xFFFFFFCAUL, (int8_t)0x4DUL, (int8_t)0x52UL, (int8_t)0xFFFFFFD3UL, (int8_t)0xFFFFFFA1UL, (int8_t)0xFFFFFFD4UL, (int8_t)0x20UL};
NOINLINE static uint8_t f0(uint32_t p0, uint16_t p1, uint8_t p2)
{
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)((uint16_t)(int8_t)((uint16_t)(int8_t)p2 * (uint16_t)(uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(int32_t)in16(2) >> ((uint8_t)(int32_t)p0 & 15)) & 7]) >> ((uint8_t)(int16_t)((uint8_t)p2 > (uint8_t)p0) & 15));
    st.b = (int16_t)((int16_t)(int16_t)p0 % (int16_t)(((uint16_t)(uint8_t)KT[(uint8_t)(uint8_t)p2 & 7] & 0x7F) | 1));
    st.c = (uint32_t)((uint32_t)(int16_t)p0 >> ((uint8_t)(uint32_t)((uint32_t)(uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(int8_t)in8(9) - (uint16_t)(uint32_t)p0) & 7] + (uint32_t)(uint32_t)p1) & 31));
    GA[(uint8_t)(uint8_t)((uint8_t)p0 ? (uint8_t)3UL : (uint8_t)2UL) & 7] = (uint8_t)((uint8_t)((uint16_t)(int32_t)p1 >> ((uint8_t)(uint8_t)in8(9) & 15)) ? (uint8_t)(((uint8_t)305419896UL && (uint16_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint32_t)p1 * (uint16_t)(uint8_t)p2) & 7]) || (uint8_t)HF[(uint8_t)(uint8_t)p2 & 1]((uint16_t)(uint16_t)((uint16_t)(int32_t)HF[(uint8_t)(uint8_t)1UL & 1]((uint16_t)(uint16_t)st.c) % ((uint16_t)(int8_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint8_t)p2 >> ((uint8_t)(int32_t)in8(0) & 15)) & 7] | 1)))) : (uint8_t)((int16_t)in8(0) >= (int16_t)p1));
    uint32_t v0 = (uint32_t)((uint32_t)(int16_t)((uint16_t)(int16_t)((uint16_t)(int16_t)p2 * (uint16_t)(int8_t)p1) * (uint16_t)(uint8_t)((int16_t)(uint32_t)in8(12) >> ((uint8_t)(uint8_t)4294967295UL & 15))) & (uint32_t)(uint8_t)((uint8_t)((uint16_t)(int16_t)p1 | (uint16_t)(int32_t)p0) ? (uint8_t)p0 : (uint8_t)((uint16_t)(uint16_t)65535UL >> ((uint8_t)(int32_t)in16(7) & 15))));
    int16_t v1 = (int16_t)((uint16_t)(uint8_t)((uint32_t)((uint32_t)(int8_t)in8(12) * (uint32_t)(int16_t)p0) < (uint32_t)((uint32_t)(uint8_t)HF[(uint8_t)(uint8_t)p1 & 1]((uint16_t)(uint16_t)((int16_t)(int8_t)in8(13) % (int16_t)(((uint16_t)(uint16_t)in8(3) & 0x7F) | 1))) >> ((uint8_t)(int32_t)in16(0) & 31))) + (uint16_t)(int16_t)((uint16_t)(int32_t)((int32_t)(int8_t)2UL % (int32_t)(((uint32_t)(int16_t)HF[(uint8_t)(uint8_t)((uint8_t)v0 > (uint8_t)p2) & 1]((uint16_t)(uint16_t)in16(14)) & 0x7F) | 1)) + (uint16_t)(int8_t)p1));
    int8_t v2 = (int8_t)((uint16_t)(uint8_t)((uint16_t)(uint8_t)(((uint8_t)v0 && (uint16_t)p0) || (uint8_t)in8(2)) >> ((uint8_t)(uint32_t)(((uint8_t)p1 && (uint16_t)612738639UL) || (uint8_t)p1) & 15)) / ((uint16_t)(uint8_t)((uint16_t)(int8_t)((uint16_t)(int32_t)st.c * (uint16_t)(uint16_t)GA[(uint8_t)(uint8_t)(((uint8_t)in8(2) && (uint16_t)v1) || (uint8_t)p2) & 7]) - (uint16_t)(int32_t)(~(uint32_t)(int16_t)p2)) | 1));
    return (uint8_t)((uint16_t)(int32_t)((int32_t)(int32_t)(~(uint32_t)(uint32_t)GA[(uint8_t)(uint8_t)((uint16_t)(int16_t)in16(8) >> ((uint8_t)(uint8_t)in16(4) & 15)) & 7]) >> ((uint8_t)(uint32_t)(!(uint32_t)(int8_t)128UL) & 31)) >> ((uint8_t)(uint16_t)((int32_t)in16(7) != (int32_t)(!(uint32_t)(int16_t)255UL)) & 15));
}

NOINLINE static int16_t f1(int16_t p0)
{
    int32_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (int32_t)(!(uint32_t)(int8_t)32767UL);
    { int32_t *pp = &la[2]; pp[(uint8_t)(uint8_t)((int16_t)(int32_t)256UL >> ((uint8_t)(uint8_t)p0 & 15)) & 1] = (int32_t)((uint32_t)(uint32_t)((int32_t)(uint8_t)GA[(uint8_t)(uint8_t)((uint8_t)p0 ? (uint8_t)0UL : (uint8_t)0UL) & 7] >> ((uint8_t)(int32_t)KT[(uint8_t)(uint8_t)((uint16_t)(int32_t)in32(4) / ((uint16_t)(int16_t)in8(9) | 1)) & 7] & 31)) >> ((uint8_t)(int32_t)(((uint8_t)4294967295UL && (uint16_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint32_t)65535UL << ((uint8_t)(int8_t)0UL & 15)) & 7]) || (uint8_t)p0) & 31)); }
    GA[(uint8_t)(uint8_t)(~(uint16_t)(uint32_t)in16(10)) & 7] = (uint8_t)((uint16_t)(int32_t)in16(10) << ((uint8_t)(uint8_t)((uint16_t)(uint8_t)p0 * (uint16_t)(uint16_t)65535UL) & 15));
    uint32_t v0 = (uint32_t)((uint32_t)(int8_t)((uint16_t)(uint8_t)p0 - (uint16_t)(int32_t)((int32_t)p0 ? (int32_t)la[(uint8_t)(uint8_t)((uint16_t)(uint8_t)p0 << ((uint8_t)(int8_t)p0 & 15)) % 6] : (int32_t)la[(uint8_t)(uint8_t)((uint16_t)(int32_t)127UL << ((uint8_t)(uint8_t)305419896UL & 15)) % 6])) * (uint32_t)(int8_t)((uint32_t)((uint32_t)(int32_t)p0 >> ((uint8_t)(int16_t)KT[(uint8_t)(uint8_t)p0 & 7] & 31)) != (uint32_t)(((uint8_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint32_t)p0 >> ((uint8_t)(uint8_t)p0 & 15)) & 7] && (uint16_t)in32(8)) || (uint8_t)127UL)));
    int32_t v1 = (int32_t)((uint32_t)((int32_t)(uint32_t)((uint32_t)7UL ? (uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(int16_t)v0 << ((uint8_t)(int8_t)v0 & 15)) & 7] : (uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint8_t)2147483648UL / ((uint16_t)(uint32_t)p0 | 1)) & 7]) >> ((uint8_t)(uint32_t)((uint32_t)(uint16_t)v0 << ((uint8_t)(uint8_t)HF[(uint8_t)(uint8_t)((uint16_t)(int32_t)v0 >> ((uint8_t)(int8_t)v0 & 15)) & 1]((uint16_t)(uint16_t)p0) & 31)) & 31)) >= (uint32_t)((int32_t)(int32_t)v0 >> ((uint8_t)(int16_t)((uint8_t)v0 < (uint8_t)p0) & 31)));
    return (int16_t)((uint16_t)(uint32_t)((int32_t)(uint16_t)((uint16_t)(int8_t)in16(9) + (uint16_t)(int16_t)v0) / (int32_t)(((uint32_t)(uint16_t)((uint16_t)(int8_t)p0 * (uint16_t)(uint8_t)v1) & 0x7F) | 1)) * (uint16_t)(int32_t)1UL);
}

NOINLINE static int32_t f2(int32_t p0, uint32_t p1, int16_t p2)
{
    uint8_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (uint8_t)(!(uint16_t)(int32_t)((int32_t)HF[(uint8_t)(uint8_t)((uint8_t)in8(13) ? (uint8_t)in32(12) : (uint8_t)p1) & 1]((uint16_t)(uint16_t)((uint16_t)(int16_t)p0 >> ((uint8_t)(uint32_t)305419896UL & 15))) ? (int32_t)in8(6) : (int32_t)KT[(uint8_t)(uint8_t)in8(9) & 7]));
    { uint8_t *pp = &la[4]; pp[(uint8_t)(uint8_t)((uint16_t)(int8_t)p2 / ((uint16_t)(uint32_t)in8(4) | 1)) & 1] = (uint8_t)((uint16_t)(uint32_t)((uint32_t)(int16_t)in16(14) ^ (uint32_t)(int16_t)KT[(uint8_t)(uint8_t)((int16_t)(uint8_t)3UL / (int16_t)(((uint16_t)(int32_t)p1 & 0x7F) | 1)) & 7]) >> ((uint8_t)(uint8_t)((uint8_t)KT[(uint8_t)(uint8_t)(((uint8_t)p0 && (uint16_t)p1) || (uint8_t)1UL) & 7] ? (uint8_t)in8(8) : (uint8_t)in32(9)) & 15)); }
    int32_t v0 = (int32_t)((uint32_t)(uint32_t)((uint32_t)(int16_t)((uint16_t)(int8_t)65535UL ^ (uint16_t)(uint16_t)GA[(uint8_t)(uint8_t)((uint16_t)(int8_t)p1 ^ (uint16_t)(int32_t)in32(1)) & 7]) << ((uint8_t)(int16_t)((int16_t)GA[(uint8_t)(uint8_t)in32(9) & 7] ? (int16_t)3UL : (int16_t)p0) & 31)) * (uint32_t)(int16_t)((uint16_t)(uint32_t)305419896UL << ((uint8_t)(int32_t)((uint32_t)(int32_t)in32(11) * (uint32_t)(int8_t)in32(10)) & 15)));
    int8_t v1 = (int8_t)in32(12);
    int16_t v2 = (int16_t)in16(14);
    return (int32_t)((uint32_t)(int16_t)((uint16_t)(int16_t)(((uint8_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint16_t)v2 * (uint16_t)(uint8_t)2UL) & 1]((uint16_t)(uint16_t)in32(4)) && (uint16_t)v2) || (uint8_t)p2) - (uint16_t)(uint8_t)3385548483UL) | (uint32_t)(int32_t)((uint32_t)(int8_t)((uint16_t)(int32_t)in8(10) + (uint16_t)(int16_t)v2) << ((uint8_t)(int32_t)(((uint8_t)in16(5) && (uint16_t)KT[(uint8_t)(uint8_t)v2 & 7]) || (uint8_t)v0) & 31)));
}

void run_tests(void)
{
    put32((uint32_t)f0((uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(int8_t)in32(10) - (uint16_t)(int16_t)0UL) & 7], (uint16_t)(((uint8_t)((uint16_t)(int8_t)65535UL % ((uint16_t)(uint32_t)in8(13) | 1)) && (uint16_t)((uint16_t)(uint8_t)in16(7) << ((uint8_t)(int16_t)in32(8) & 15))) || (uint8_t)((uint16_t)(uint32_t)in32(0) * (uint16_t)(uint8_t)in16(4))), (uint8_t)((uint8_t)((int16_t)(int32_t)in16(12) / (int16_t)(((uint16_t)(uint8_t)2147483648UL & 0x7F) | 1)) <= (uint8_t)(!(uint16_t)(int8_t)4294967295UL))));
    put32((uint32_t)f0((uint32_t)((uint32_t)(int32_t)((int32_t)in8(7) ? (int32_t)4294967295UL : (int32_t)in16(8)) >> ((uint8_t)(int16_t)((uint16_t)(int16_t)in16(9) / ((uint16_t)(uint16_t)in16(4) | 1)) & 31)), (uint16_t)((uint16_t)(int16_t)((uint16_t)(uint16_t)in32(0) >> ((uint8_t)(int8_t)in32(0) & 15)) << ((uint8_t)(uint16_t)(((uint8_t)GA[(uint8_t)(uint8_t)((uint32_t)in32(8) != (uint32_t)305419896UL) & 7] && (uint16_t)KT[(uint8_t)(uint8_t)((uint8_t)in16(5) ? (uint8_t)in16(4) : (uint8_t)in32(1)) & 7]) || (uint8_t)HF[(uint8_t)(uint8_t)(((uint8_t)in8(1) && (uint16_t)255UL) || (uint8_t)in16(7)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint8_t)in8(3) % ((uint16_t)(int32_t)KT[(uint8_t)(uint8_t)in8(11) & 7] | 1)))) & 15)), (uint8_t)((uint16_t)(int8_t)in32(8) >> ((uint8_t)(int16_t)((uint16_t)in32(2) < (uint16_t)in8(14)) & 15))));
    put32((uint32_t)f1((int16_t)((uint16_t)(int16_t)((uint16_t)(uint16_t)in8(0) - (uint16_t)(int8_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint16_t)127UL % ((uint16_t)(int32_t)65535UL | 1)) & 1]((uint16_t)(uint16_t)((uint16_t)(int16_t)in8(14) - (uint16_t)(int32_t)GA[(uint8_t)(uint8_t)(!(uint16_t)(uint16_t)in8(2)) & 7]))) | (uint16_t)(uint8_t)(((uint8_t)KT[(uint8_t)(uint8_t)((int16_t)(uint32_t)in32(6) >> ((uint8_t)(int32_t)in32(2) & 15)) & 7] && (uint16_t)in16(8)) || (uint8_t)2147483648UL))));
    put32((uint32_t)f1((int16_t)((uint16_t)(int32_t)((int32_t)KT[(uint8_t)(uint8_t)(((uint8_t)in32(1) && (uint16_t)2294319043UL) || (uint8_t)in8(2)) & 7] ? (int32_t)128UL : (int32_t)in32(1)) + (uint16_t)(uint16_t)((uint16_t)(uint16_t)in32(11) - (uint16_t)(int32_t)in32(12)))));
    put32((uint32_t)f2((int32_t)KT[(uint8_t)(uint8_t)in32(12) & 7], (uint32_t)((uint32_t)(uint32_t)32768UL >> ((uint8_t)(uint32_t)((uint32_t)(int8_t)in16(1) << ((uint8_t)(uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint32_t)in8(0) >> ((uint8_t)(int16_t)in16(3) & 15)) & 7] & 31)) & 31)), (int16_t)((uint16_t)(uint8_t)in8(9) - (uint16_t)(uint32_t)in8(15))));
    put32((uint32_t)f2((int32_t)(!(uint32_t)(int16_t)in32(5)), (uint32_t)((uint32_t)(uint16_t)((uint16_t)(uint16_t)GA[(uint8_t)(uint8_t)(~(uint16_t)(int8_t)in32(2)) & 7] / ((uint16_t)(uint16_t)in16(2) | 1)) * (uint32_t)(uint8_t)((uint16_t)(int32_t)GA[(uint8_t)(uint8_t)(((uint8_t)in32(9) && (uint16_t)in8(5)) || (uint8_t)in32(10)) & 7] | (uint16_t)(uint16_t)256UL)), (int16_t)((uint16_t)(int32_t)((uint32_t)(int8_t)32767UL & (uint32_t)(int8_t)KT[(uint8_t)(uint8_t)in8(10) & 7]) ^ (uint16_t)(uint8_t)(((uint8_t)in16(4) && (uint16_t)HF[(uint8_t)(uint8_t)((uint8_t)in8(6) ? (uint8_t)in16(1) : (uint8_t)in16(4)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint8_t)GA[(uint8_t)(uint8_t)(!(uint16_t)(int8_t)in16(14)) & 7] - (uint16_t)(int16_t)7UL))) || (uint8_t)in8(3)))));
}

