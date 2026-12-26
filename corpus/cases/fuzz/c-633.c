// RUN: => 57 00 00 00 57 00 00 00 40 00 00 00 42 00 00 00 00 00 00 00 00 00 00 00 01 00 00 00 01 00 00 00 30 00 00 00 f4 ff ff ff 00 00 00 00 00 00 00 00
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
static uint8_t GA[8] = {(uint8_t)0x3BUL, (uint8_t)0x3AUL, (uint8_t)0xB5UL, (uint8_t)0x4BUL, (uint8_t)0xE3UL, (uint8_t)0x86UL, (uint8_t)0x88UL, (uint8_t)0x78UL};
static const uint8_t KT[8] = {(uint8_t)0x8DUL, (uint8_t)0xE8UL, (uint8_t)0xA2UL, (uint8_t)0x9DUL, (uint8_t)0xE0UL, (uint8_t)0x99UL, (uint8_t)0x82UL, (uint8_t)0x11UL};
NOINLINE static int16_t f0(int32_t p0, uint32_t p1)
{
    int16_t v0 = (int16_t)((uint16_t)(int16_t)((uint16_t)(uint32_t)((uint32_t)(uint16_t)HF[(uint8_t)(uint8_t)((uint16_t)(int32_t)p1 >> ((uint8_t)(int32_t)p1 & 15)) & 1]((uint16_t)(uint16_t)((uint16_t)in16(13) < (uint16_t)in8(6))) * (uint32_t)(int8_t)p0) * (uint16_t)(uint16_t)((int16_t)(uint8_t)p1 % (int16_t)(((uint16_t)(uint32_t)2147483648UL & 0x7F) | 1))) % ((uint16_t)(uint8_t)((uint16_t)(uint32_t)((uint32_t)(int8_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint8_t)p0 >> ((uint8_t)(int8_t)p1 & 15)) & 7] + (uint32_t)(uint8_t)p0) | (uint16_t)(int8_t)((uint16_t)(int32_t)in8(7) * (uint16_t)(int32_t)p0)) | 1));
    int32_t v1 = (int32_t)((int32_t)((int32_t)((int32_t)(int32_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint16_t)255UL | (uint16_t)(uint32_t)v0) & 1]((uint16_t)(uint16_t)((uint16_t)(int8_t)v0 << ((uint8_t)(uint16_t)p0 & 15))) >> ((uint8_t)(uint8_t)KT[(uint8_t)(uint8_t)((uint16_t)(int8_t)7UL + (uint16_t)(uint8_t)v0) & 7] & 31)) ? (int32_t)(~(uint32_t)(uint16_t)2UL) : (int32_t)((uint32_t)(int32_t)305419896UL * (uint32_t)(uint8_t)in32(4))) ? (int32_t)((uint32_t)(int16_t)((int16_t)(uint8_t)p0 >> ((uint8_t)(int32_t)305419896UL & 15)) - (uint32_t)(uint16_t)255UL) : (int32_t)((uint32_t)(int8_t)(((uint8_t)v0 && (uint16_t)v0) || (uint8_t)in32(6)) % ((uint32_t)(uint8_t)GA[(uint8_t)(uint8_t)in8(14) & 7] | 1)));
    uint32_t v2 = (uint32_t)((uint32_t)(int32_t)((uint32_t)(uint8_t)((uint16_t)(uint8_t)p1 * (uint16_t)(uint16_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint8_t)128UL - (uint16_t)(int8_t)p1) & 1]((uint16_t)(uint16_t)((uint16_t)(uint32_t)2UL * (uint16_t)(uint32_t)v0))) % ((uint32_t)(uint32_t)in8(12) | 1)) - (uint32_t)(int16_t)((int16_t)(int32_t)((uint32_t)(int16_t)KT[(uint8_t)(uint8_t)2147483648UL & 7] + (uint32_t)(int32_t)p0) / (int16_t)(((uint16_t)(uint8_t)((uint8_t)v0 ? (uint8_t)v1 : (uint8_t)v0) & 0x7F) | 1)));
    int16_t v3 = (int16_t)((int16_t)((uint8_t)(((uint8_t)p1 && (uint16_t)HF[(uint8_t)(uint8_t)((int16_t)(int8_t)in8(5) >> ((uint8_t)(uint8_t)v2 & 15)) & 1]((uint16_t)(uint16_t)((uint16_t)GA[(uint8_t)(uint8_t)((int16_t)(int32_t)65535UL / (int16_t)(((uint16_t)(int16_t)v0 & 0x7F) | 1)) & 7] ? (uint16_t)2147483648UL : (uint16_t)v1))) || (uint8_t)v1) != (uint8_t)(!(uint16_t)(uint32_t)in32(5))) ? (int16_t)((uint16_t)(int32_t)((uint32_t)(int16_t)v2 - (uint32_t)(int32_t)in16(10)) * (uint16_t)(uint32_t)(!(uint32_t)(int16_t)KT[(uint8_t)(uint8_t)((int16_t)(uint16_t)127UL / (int16_t)(((uint16_t)(int8_t)p0 & 0x7F) | 1)) & 7])) : (int16_t)(((uint8_t)((int16_t)(uint16_t)1UL >> ((uint8_t)(int32_t)in16(14) & 15)) && (uint16_t)v1) || (uint8_t)(~(uint16_t)(int32_t)in32(9))));
    uint32_t acc = (uint32_t)GA[(uint8_t)(uint8_t)((uint16_t)(int32_t)in32(10) >> ((uint8_t)(uint32_t)in32(11) & 15)) & 7];
    for (uint8_t i = 0; i < (in8(7) & 7); i++) {
        acc = (uint32_t)((uint32_t)(uint16_t)(((uint8_t)in8(9) && (uint16_t)2147483648UL) || (uint8_t)v3) >> ((uint8_t)(uint32_t)in32(1) & 31));
    }
    return (int16_t)((uint16_t)(uint8_t)32768UL + (uint16_t)(int32_t)((uint32_t)(uint32_t)((uint32_t)(uint16_t)in8(7) << ((uint8_t)(int16_t)v0 & 31)) | (uint32_t)(uint8_t)((uint16_t)(int8_t)1UL % ((uint16_t)(int8_t)in16(5) | 1))));
}

NOINLINE static uint32_t f1(int32_t p0, uint8_t p1)
{
    int8_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (int8_t)in16(6);
    { int8_t *pp = &la[4]; pp[(uint8_t)(uint8_t)((uint16_t)(uint32_t)p1 + (uint16_t)(uint16_t)la[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in8(2) - (uint16_t)(uint8_t)p0) % 6]) & 1] = (int8_t)((uint16_t)(uint16_t)((uint16_t)(int16_t)564230858UL * (uint16_t)(uint8_t)in16(10)) / ((uint16_t)(uint8_t)((uint16_t)(uint16_t)in32(2) >> ((uint8_t)(uint8_t)la[(uint8_t)(uint8_t)(~(uint16_t)(uint16_t)1UL) % 6] & 15)) | 1)); }
    GA[(uint8_t)(uint8_t)((uint16_t)(uint8_t)p1 >> ((uint8_t)(int8_t)la[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in8(0) >> ((uint8_t)(uint8_t)p0 & 15)) % 6] & 15)) & 7] = (uint8_t)((uint16_t)(uint8_t)p1 | (uint16_t)(uint16_t)((uint16_t)(int32_t)in16(4) + (uint16_t)(uint16_t)in32(6)));
    uint16_t v0 = (uint16_t)HF[(uint8_t)(uint8_t)in8(10) & 1]((uint16_t)(uint16_t)((int16_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in16(0) >> ((uint8_t)(uint16_t)p1 & 15)) & 1]((uint16_t)(uint16_t)GA[(uint8_t)(uint8_t)in16(6) & 7]) == (int16_t)4294967295UL));
    uint8_t v1 = (uint8_t)((uint16_t)(int16_t)((uint16_t)(uint16_t)((uint16_t)GA[(uint8_t)(uint8_t)(((uint8_t)in8(6) && (uint16_t)p0) || (uint8_t)4294967295UL) & 7] ? (uint16_t)in8(14) : (uint16_t)256UL) * (uint16_t)(int16_t)((uint16_t)(int16_t)p0 + (uint16_t)(uint16_t)in8(2))) % ((uint16_t)(int16_t)((int16_t)p0 ? (int16_t)((int16_t)(int16_t)in8(13) % (int16_t)(((uint16_t)(uint32_t)HF[(uint8_t)(uint8_t)((int16_t)(int32_t)127UL / (int16_t)(((uint16_t)(uint8_t)127UL & 0x7F) | 1)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint8_t)in8(2) - (uint16_t)(uint32_t)p0)) & 0x7F) | 1)) : (int16_t)((int16_t)v0 ? (int16_t)in32(10) : (int16_t)2UL)) | 1));
    return (uint32_t)((uint32_t)(int16_t)((uint16_t)(int16_t)((uint16_t)(int8_t)p1 * (uint16_t)(int8_t)in32(10)) - (uint16_t)(int32_t)p0) << ((uint8_t)(int16_t)((int16_t)(int16_t)((uint16_t)(uint8_t)p0 - (uint16_t)(uint8_t)p0) / (int16_t)(((uint16_t)(int16_t)((uint16_t)(int32_t)HF[(uint8_t)(uint8_t)((int32_t)in8(7) == (int32_t)in32(12)) & 1]((uint16_t)(uint16_t)((int16_t)(int32_t)4294967295UL >> ((uint8_t)(int32_t)GA[(uint8_t)(uint8_t)((int16_t)(uint8_t)p1 % (int16_t)(((uint16_t)(int16_t)v1 & 0x7F) | 1)) & 7] & 15))) * (uint16_t)(int8_t)HF[(uint8_t)(uint8_t)((uint8_t)in8(13) ? (uint8_t)in8(0) : (uint8_t)in8(7)) & 1]((uint16_t)(uint16_t)((int16_t)(int8_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in16(3) ^ (uint16_t)(int16_t)v0) & 1]((uint16_t)(uint16_t)((uint16_t)(int8_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint16_t)p1 * (uint16_t)(uint8_t)3UL) & 7] % ((uint16_t)(uint16_t)in8(3) | 1))) >> ((uint8_t)(uint16_t)v0 & 15)))) & 0x7F) | 1)) & 31));
}

NOINLINE static uint8_t f2(int32_t p0)
{
    int16_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (int16_t)2147483648UL;
    { int16_t *pp = &la[1]; pp[(uint8_t)(uint8_t)((uint16_t)(int16_t)p0 >> ((uint8_t)(uint8_t)KT[(uint8_t)(uint8_t)((int16_t)(int16_t)in16(9) >> ((uint8_t)(uint16_t)p0 & 15)) & 7] & 15)) & 1] = (int16_t)((uint16_t)(uint16_t)((uint8_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint8_t)0UL + (uint16_t)(uint16_t)256UL) & 1]((uint16_t)(uint16_t)((int16_t)(uint16_t)p0 >> ((uint8_t)(uint16_t)la[(uint8_t)(uint8_t)((uint16_t)(uint16_t)127UL - (uint16_t)(uint16_t)in16(14)) % 6] & 15))) <= (uint8_t)in8(12)) + (uint16_t)(uint32_t)((uint32_t)(uint16_t)2UL & (uint32_t)(int16_t)la[(uint8_t)(uint8_t)p0 % 6])); }
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)((int16_t)(uint32_t)((uint32_t)(uint32_t)GA[(uint8_t)(uint8_t)((uint16_t)(int8_t)p0 ^ (uint16_t)(int8_t)p0) & 7] * (uint32_t)(int32_t)in32(3)) >> ((uint8_t)(int32_t)((uint32_t)(uint8_t)p0 | (uint32_t)(uint32_t)p0) & 15));
    st.b = (int16_t)(((uint8_t)((uint16_t)(uint16_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint32_t)p0 + (uint16_t)(int32_t)p0) & 7] | (uint16_t)(uint8_t)p0) && (uint16_t)((uint16_t)p0 ? (uint16_t)GA[(uint8_t)(uint8_t)p0 & 7] : (uint16_t)p0)) || (uint8_t)p0);
    st.c = (uint32_t)1UL;
    uint16_t v0 = (uint16_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint16_t)p0 * (uint16_t)(uint32_t)in16(1)) & 7];
    int16_t v1 = (int16_t)(!(uint16_t)(int16_t)v0);
    uint8_t v2 = (uint8_t)((uint16_t)(int32_t)(!(uint32_t)(int8_t)((uint16_t)(int32_t)la[(uint8_t)(uint8_t)((uint16_t)(uint16_t)v1 ^ (uint16_t)(uint16_t)32767UL) % 6] + (uint16_t)(int16_t)HF[(uint8_t)(uint8_t)(((uint8_t)in16(4) && (uint16_t)p0) || (uint8_t)v1) & 1]((uint16_t)(uint16_t)st.b))) << ((uint8_t)(int32_t)in32(11) & 15));
    uint32_t v3 = (uint32_t)(((uint8_t)((uint16_t)(uint16_t)((int16_t)(int8_t)v1 / (int16_t)(((uint16_t)(uint32_t)v2 & 0x7F) | 1)) << ((uint8_t)(int16_t)((uint16_t)(uint16_t)v2 + (uint16_t)(int32_t)KT[(uint8_t)(uint8_t)((uint8_t)32767UL ? (uint8_t)v2 : (uint8_t)p0) & 7]) & 15)) && (uint16_t)((uint16_t)(uint16_t)((int16_t)(int16_t)p0 >> ((uint8_t)(int8_t)in8(12) & 15)) * (uint16_t)(uint32_t)((uint32_t)(uint8_t)p0 - (uint32_t)(uint8_t)st.b))) || (uint8_t)st.a);
    uint16_t acc = (uint16_t)((uint16_t)(uint32_t)v1 >> ((uint8_t)(uint32_t)p0 & 15));
    for (uint8_t i = 0; i < (in8(6) & 7); i++) {
        acc = (uint16_t)((uint16_t)(uint8_t)((uint8_t)GA[(uint8_t)(uint8_t)((uint16_t)(int8_t)7UL % ((uint16_t)(uint16_t)v1 | 1)) & 7] ? (uint8_t)v1 : (uint8_t)in16(3)) & (uint16_t)(uint8_t)(((uint8_t)GA[(uint8_t)(uint8_t)((uint16_t)(int16_t)v0 * (uint16_t)(uint32_t)in32(9)) & 7] && (uint16_t)in16(10)) || (uint8_t)256UL));
        if ((uint8_t)(((uint8_t)255UL && (uint16_t)HF[(uint8_t)(uint8_t)((int16_t)(int32_t)in32(4) >> ((uint8_t)(int32_t)in16(11) & 15)) & 1]((uint16_t)(uint16_t)((uint16_t)(int32_t)4294967295UL >> ((uint8_t)(int16_t)p0 & 15)))) || (uint8_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint8_t)i << ((uint8_t)(uint8_t)v2 & 15)) & 1]((uint16_t)(uint16_t)(~(uint16_t)(int32_t)GA[(uint8_t)(uint8_t)(((uint8_t)acc && (uint16_t)in32(3)) || (uint8_t)p0) & 7]))) & 1) continue;
    }
    return (uint8_t)((uint16_t)(int16_t)((uint16_t)(int8_t)((uint16_t)(uint8_t)in32(4) / ((uint16_t)(uint8_t)la[(uint8_t)(uint8_t)(((uint8_t)p0 && (uint16_t)acc) || (uint8_t)2UL) % 6] | 1)) * (uint16_t)(uint16_t)256UL) * (uint16_t)(uint32_t)((uint32_t)(uint8_t)((uint16_t)(uint8_t)in8(8) & (uint16_t)(uint32_t)GA[(uint8_t)(uint8_t)(((uint8_t)7UL && (uint16_t)in8(4)) || (uint8_t)7UL) & 7]) - (uint32_t)(int16_t)32767UL));
}

void run_tests(void)
{
    put32((uint32_t)f0((int32_t)((int32_t)(uint16_t)(((uint8_t)in32(3) && (uint16_t)GA[(uint8_t)(uint8_t)((int8_t)in16(12) != (int8_t)0UL) & 7]) || (uint8_t)in16(8)) >> ((uint8_t)(uint8_t)((uint16_t)(int8_t)in8(11) * (uint16_t)(uint16_t)65535UL) & 31)), (uint32_t)((uint32_t)(uint16_t)GA[(uint8_t)(uint8_t)((uint16_t)(int16_t)in8(2) % ((uint16_t)(int8_t)in32(7) | 1)) & 7] / ((uint32_t)(uint32_t)in8(6) | 1))));
    put32((uint32_t)f0((int32_t)((uint32_t)(uint8_t)((uint8_t)in16(7) ? (uint8_t)in16(9) : (uint8_t)0UL) << ((uint8_t)(int32_t)GA[(uint8_t)(uint8_t)in16(2) & 7] & 31)), (uint32_t)((int16_t)(((uint8_t)in16(4) && (uint16_t)in16(10)) || (uint8_t)305419896UL) > (int16_t)in16(8))));
    put32((uint32_t)f1((int32_t)((int32_t)((int32_t)in16(1) ? (int32_t)GA[(uint8_t)(uint8_t)in8(3) & 7] : (int32_t)0UL) ? (int32_t)((uint32_t)(uint8_t)in32(4) & (uint32_t)(int8_t)32767UL) : (int32_t)((int32_t)in8(1) ? (int32_t)in16(5) : (int32_t)in8(12))), (uint8_t)((uint16_t)(int16_t)((uint16_t)(uint8_t)GA[(uint8_t)(uint8_t)((uint16_t)(int32_t)in16(2) << ((uint8_t)(int32_t)in16(4) & 15)) & 7] % ((uint16_t)(uint8_t)GA[(uint8_t)(uint8_t)in32(0) & 7] | 1)) + (uint16_t)(int8_t)((uint16_t)(int8_t)in16(4) - (uint16_t)(int32_t)GA[(uint8_t)(uint8_t)((int16_t)(int32_t)in32(8) % (int16_t)(((uint16_t)(int16_t)in32(3) & 0x7F) | 1)) & 7]))));
    put32((uint32_t)f1((int32_t)in8(13), (uint8_t)in8(13)));
    put32((uint32_t)f2((int32_t)3UL));
    put32((uint32_t)f2((int32_t)((int32_t)(uint16_t)in8(5) >> ((uint8_t)(uint16_t)((int16_t)in16(2) == (int16_t)HF[(uint8_t)(uint8_t)in8(0) & 1]((uint16_t)(uint16_t)((int16_t)(int8_t)65535UL % (int16_t)(((uint16_t)(int8_t)2147483648UL & 0x7F) | 1)))) & 31))));
}

