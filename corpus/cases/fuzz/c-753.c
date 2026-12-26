// RUN: => 01 00 00 00 02 00 00 00 00 00 00 00 00 00 00 00 01 00 00 00 01 00 00 00 01 00 00 00 02 00 00 00 00 00 00 00 00 00 00 00 01 00 00 00 01 00 00 00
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
static uint16_t GA[8] = {(uint16_t)0xBE84UL, (uint16_t)0xAA5DUL, (uint16_t)0xEC4EUL, (uint16_t)0x7667UL, (uint16_t)0x8E0DUL, (uint16_t)0x456BUL, (uint16_t)0x145FUL, (uint16_t)0x42DBUL};
static const int16_t KT[8] = {(int16_t)0xFFFF99FAUL, (int16_t)0xFFFFDD7AUL, (int16_t)0x4DCUL, (int16_t)0x1AE4UL, (int16_t)0xFFFFCF1EUL, (int16_t)0x4040UL, (int16_t)0x414EUL, (int16_t)0x4BDBUL};
NOINLINE static int8_t f0(int16_t p0)
{
    uint8_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (uint8_t)KT[(uint8_t)(uint8_t)((int16_t)(int16_t)j % (int16_t)(((uint16_t)(int8_t)in32(5) & 0x7F) | 1)) & 7];
    { uint8_t *pp = &la[3]; pp[(uint8_t)(uint8_t)((int16_t)(int32_t)p0 >> ((uint8_t)(uint16_t)p0 & 15)) & 1] = (uint8_t)((int16_t)(uint32_t)in32(7) >> ((uint8_t)(uint8_t)((uint16_t)(int16_t)la[(uint8_t)(uint8_t)in32(12) % 6] - (uint16_t)(int8_t)GA[(uint8_t)(uint8_t)(~(uint16_t)(int8_t)p0) & 7]) & 15)); }
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)KT[(uint8_t)(uint8_t)2147483648UL & 7];
    st.b = (int16_t)((int16_t)7UL ? (int16_t)((uint16_t)p0 <= (uint16_t)2147483648UL) : (int16_t)((uint16_t)(int8_t)2UL >> ((uint8_t)(uint16_t)HF[(uint8_t)(uint8_t)p0 & 1]((uint16_t)(uint16_t)((int16_t)(uint8_t)p0 >> ((uint8_t)(int16_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in8(13) * (uint16_t)(uint16_t)in16(13)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint16_t)in32(8) & (uint16_t)(int32_t)HF[(uint8_t)(uint8_t)((uint16_t)(int32_t)256UL << ((uint8_t)(int32_t)3UL & 15)) & 1]((uint16_t)(uint16_t)((uint16_t)(int32_t)p0 / ((uint16_t)(int8_t)KT[(uint8_t)(uint8_t)((uint16_t)(int8_t)p0 % ((uint16_t)(uint16_t)p0 | 1)) & 7] | 1))))) & 15))) & 15)));
    st.c = (uint32_t)(((uint8_t)((int16_t)(int8_t)128UL % (int16_t)(((uint16_t)(int8_t)p0 & 0x7F) | 1)) && (uint16_t)((int16_t)(int8_t)GA[(uint8_t)(uint8_t)((int16_t)(int8_t)255UL % (int16_t)(((uint16_t)(int8_t)p0 & 0x7F) | 1)) & 7] >> ((uint8_t)(int32_t)p0 & 15))) || (uint8_t)(~(uint16_t)(uint32_t)p0));
    int8_t v0 = (int8_t)((uint32_t)((uint32_t)(uint16_t)(!(uint16_t)(uint16_t)p0) ^ (uint32_t)(int8_t)((uint16_t)(uint32_t)32767UL >> ((uint8_t)(uint16_t)p0 & 15))) != (uint32_t)(((uint8_t)((uint16_t)(uint16_t)p0 << ((uint8_t)(int8_t)p0 & 15)) && (uint16_t)((uint16_t)(int8_t)p0 * (uint16_t)(uint32_t)0UL)) || (uint8_t)((int16_t)(int32_t)in32(5) % (int16_t)(((uint16_t)(uint32_t)st.c & 0x7F) | 1))));
    uint16_t v1 = (uint16_t)((uint16_t)(int8_t)((uint16_t)(int8_t)((uint16_t)(int8_t)p0 >> ((uint8_t)(uint8_t)2UL & 15)) * (uint16_t)(uint16_t)((int16_t)(uint32_t)la[(uint8_t)(uint8_t)(~(uint16_t)(uint16_t)v0) % 6] / (int16_t)(((uint16_t)(uint8_t)v0 & 0x7F) | 1))) - (uint16_t)(uint32_t)((uint32_t)(uint16_t)((uint16_t)(int32_t)2067087647UL >> ((uint8_t)(uint8_t)la[(uint8_t)(uint8_t)((uint16_t)(int32_t)in32(5) % ((uint16_t)(uint32_t)1143706962UL | 1)) % 6] & 15)) >> ((uint8_t)(uint8_t)v0 & 31)));
    int32_t v2 = (int32_t)((uint32_t)(uint8_t)((uint16_t)(uint8_t)((uint8_t)st.c ? (uint8_t)HF[(uint8_t)(uint8_t)((uint32_t)in16(11) > (uint32_t)v1) & 1]((uint16_t)(uint16_t)((uint16_t)305419896UL ? (uint16_t)GA[(uint8_t)(uint8_t)v1 & 7] : (uint16_t)v0)) : (uint8_t)3209082366UL) << ((uint8_t)(int16_t)la[(uint8_t)(uint8_t)(((uint8_t)2147483648UL && (uint16_t)in8(11)) || (uint8_t)255UL) % 6] & 15)) - (uint32_t)(uint16_t)((uint16_t)(int16_t)in32(8) ^ (uint16_t)(int8_t)p0));
    return (int8_t)((uint16_t)(int8_t)v0 << ((uint8_t)(uint16_t)(((uint8_t)((int16_t)v0 >= (int16_t)p0) && (uint16_t)((uint16_t)(uint8_t)in16(13) & (uint16_t)(uint16_t)in8(15))) || (uint8_t)((uint16_t)(int8_t)1UL / ((uint16_t)(int8_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint32_t)v2 / ((uint16_t)(int32_t)v1 | 1)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint8_t)la[(uint8_t)(uint8_t)((uint16_t)(int32_t)in16(3) * (uint16_t)(int16_t)in16(3)) % 6] - (uint16_t)(int8_t)v0)) | 1))) & 15));
}

NOINLINE static int32_t f1(uint16_t p0)
{
    GA[(uint8_t)(uint8_t)((int16_t)(int32_t)p0 % (int16_t)(((uint16_t)(int32_t)p0 & 0x7F) | 1)) & 7] = (uint16_t)(!(uint16_t)(uint8_t)((int16_t)p0 <= (int16_t)KT[(uint8_t)(uint8_t)(~(uint16_t)(uint8_t)p0) & 7]));
    int16_t v0 = (int16_t)((uint16_t)(int16_t)((uint16_t)(int32_t)((uint32_t)(uint8_t)HF[(uint8_t)(uint8_t)((uint16_t)(int32_t)p0 << ((uint8_t)(uint16_t)p0 & 15)) & 1]((uint16_t)(uint16_t)((int16_t)(uint8_t)p0 % (int16_t)(((uint16_t)(int8_t)p0 & 0x7F) | 1))) >> ((uint8_t)(int16_t)p0 & 31)) % ((uint16_t)(int16_t)((int16_t)(int16_t)256UL % (int16_t)(((uint16_t)(uint16_t)HF[(uint8_t)(uint8_t)((uint16_t)(int16_t)p0 / ((uint16_t)(uint16_t)p0 | 1)) & 1]((uint16_t)(uint16_t)((uint16_t)(int16_t)p0 | (uint16_t)(uint32_t)GA[(uint8_t)(uint8_t)3UL & 7])) & 0x7F) | 1)) | 1)) / ((uint16_t)(uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(int16_t)2UL + (uint16_t)(int16_t)4294967295UL) & 7] | 1));
    int8_t v1 = (int8_t)((uint16_t)(int16_t)GA[(uint8_t)(uint8_t)((uint16_t)(int8_t)2043785878UL | (uint16_t)(int16_t)in32(9)) & 7] ^ (uint16_t)(int32_t)(~(uint32_t)(int16_t)((int16_t)(int32_t)in32(1) >> ((uint8_t)(int16_t)p0 & 15))));
    int32_t acc = (int32_t)((int8_t)KT[(uint8_t)(uint8_t)((uint16_t)(int32_t)p0 + (uint16_t)(uint8_t)v1) & 7] < (int8_t)in16(4));
    for (uint8_t i = 0; i < (in8(15) & 7); i++) {
        acc = (int32_t)KT[(uint8_t)(uint8_t)(!(uint16_t)(int8_t)128UL) & 7];
        if ((uint8_t)((uint16_t)(uint32_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint32_t)3UL << ((uint8_t)(int32_t)acc & 15)) & 7] / ((uint16_t)(int16_t)v0 | 1)) & 1) continue;
    }
    return (int32_t)((uint32_t)(uint32_t)((int32_t)(uint8_t)((uint16_t)(int32_t)in8(5) * (uint16_t)(uint16_t)KT[(uint8_t)(uint8_t)(!(uint16_t)(int16_t)in32(3)) & 7]) >> ((uint8_t)(int16_t)((uint16_t)(uint16_t)v1 % ((uint16_t)(int32_t)v0 | 1)) & 31)) % ((uint32_t)(int8_t)(((uint8_t)((uint16_t)(uint16_t)v0 >> ((uint8_t)(int8_t)p0 & 15)) && (uint16_t)((uint16_t)(uint16_t)acc * (uint16_t)(uint16_t)HF[(uint8_t)(uint8_t)65535UL & 1]((uint16_t)(uint16_t)((uint16_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in8(13) / ((uint16_t)(uint16_t)v1 | 1)) & 7] ? (uint16_t)in8(14) : (uint16_t)in16(0))))) || (uint8_t)((uint16_t)(int32_t)in16(3) - (uint16_t)(int8_t)v1)) | 1));
}

NOINLINE static uint16_t f2(void)
{
    int16_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (int16_t)(~(uint16_t)(int8_t)1UL);
    { int16_t *pp = &la[0]; pp[(uint8_t)(uint8_t)((int32_t)in16(10) == (int32_t)GA[(uint8_t)(uint8_t)((uint16_t)(int8_t)in16(12) - (uint16_t)(int32_t)128UL) & 7]) & 1] = (int16_t)((uint16_t)(uint32_t)in32(9) - (uint16_t)(uint32_t)((uint32_t)(uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in16(6) % ((uint16_t)(uint16_t)in8(14) | 1)) & 7] + (uint32_t)(int8_t)HF[(uint8_t)(uint8_t)in8(10) & 1]((uint16_t)(uint16_t)((uint16_t)(int32_t)in8(2) << ((uint8_t)(uint32_t)in8(2) & 15))))); }
    GA[(uint8_t)(uint8_t)3UL & 7] = (uint16_t)((uint16_t)(int32_t)GA[(uint8_t)(uint8_t)((int16_t)(uint32_t)in8(5) >> ((uint8_t)(int32_t)in16(11) & 15)) & 7] << ((uint8_t)(int8_t)(~(uint16_t)(int8_t)3UL) & 15));
    int16_t v0 = (int16_t)(((uint8_t)in8(9) && (uint16_t)((uint16_t)(int8_t)((uint16_t)(uint32_t)KT[(uint8_t)(uint8_t)((int16_t)(int16_t)32768UL >> ((uint8_t)(int8_t)in16(11) & 15)) & 7] - (uint16_t)(uint8_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in32(2) << ((uint8_t)(int8_t)2UL & 15)) & 7]) >> ((uint8_t)(uint8_t)((int16_t)(int8_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in8(9) - (uint16_t)(int32_t)in32(0)) & 1]((uint16_t)(uint16_t)((int8_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in8(5) - (uint16_t)(uint16_t)in8(8)) & 7] >= (int8_t)KT[(uint8_t)(uint8_t)in16(6) & 7])) % (int16_t)(((uint16_t)(int8_t)in16(0) & 0x7F) | 1)) & 15))) || (uint8_t)((int32_t)((uint32_t)(uint16_t)in16(12) << ((uint8_t)(uint8_t)32768UL & 31)) <= (int32_t)((uint32_t)(uint16_t)in16(2) << ((uint8_t)(uint32_t)in16(13) & 31))));
    uint16_t v1 = (uint16_t)(((uint8_t)((uint8_t)((uint16_t)(uint8_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in32(7) >> ((uint8_t)(int16_t)v0 & 15)) & 1]((uint16_t)(uint16_t)(!(uint16_t)(uint16_t)v0)) * (uint16_t)(uint32_t)v0) ? (uint8_t)(((uint8_t)KT[(uint8_t)(uint8_t)(!(uint16_t)(int16_t)1UL) & 7] && (uint16_t)in16(6)) || (uint8_t)v0) : (uint8_t)((int16_t)(uint8_t)v0 % (int16_t)(((uint16_t)(uint8_t)v0 & 0x7F) | 1))) && (uint16_t)((int16_t)(uint16_t)((uint16_t)(uint16_t)la[(uint8_t)(uint8_t)((uint16_t)(int32_t)v0 << ((uint8_t)(int32_t)v0 & 15)) % 6] & (uint16_t)(int32_t)in8(8)) >> ((uint8_t)(uint16_t)KT[(uint8_t)(uint8_t)((uint16_t)(int32_t)in32(8) / ((uint16_t)(int8_t)v0 | 1)) & 7] & 15))) || (uint8_t)((uint32_t)v0 == (uint32_t)((uint32_t)(uint32_t)KT[(uint8_t)(uint8_t)(!(uint16_t)(int16_t)v0) & 7] + (uint32_t)(int16_t)in16(2))));
    uint32_t acc = (uint32_t)(((uint8_t)v0 && (uint16_t)la[(uint8_t)(uint8_t)((uint16_t)(uint8_t)v0 >> ((uint8_t)(int8_t)305419896UL & 15)) % 6]) || (uint8_t)in8(14));
    for (uint8_t i = 0; i < (in8(15) & 7); i++) {
        acc = (uint32_t)(((uint8_t)(!(uint16_t)(uint16_t)i) && (uint16_t)((uint16_t)(uint32_t)v0 << ((uint8_t)(uint16_t)KT[(uint8_t)(uint8_t)(((uint8_t)v1 && (uint16_t)acc) || (uint8_t)32768UL) & 7] & 15))) || (uint8_t)((uint8_t)in32(2) ? (uint8_t)i : (uint8_t)in16(11)));
    }
    return (uint16_t)((uint16_t)(int8_t)((int16_t)(int32_t)((int32_t)(uint32_t)la[(uint8_t)(uint8_t)((int16_t)(uint32_t)1UL >> ((uint8_t)(int8_t)acc & 15)) % 6] >> ((uint8_t)(int32_t)in32(3) & 31)) >> ((uint8_t)(uint8_t)((int16_t)(uint16_t)HF[(uint8_t)(uint8_t)((uint8_t)acc ? (uint8_t)in32(3) : (uint8_t)acc) & 1]((uint16_t)(uint16_t)HF[(uint8_t)(uint8_t)((int16_t)(uint32_t)in16(7) / (int16_t)(((uint16_t)(int8_t)acc & 0x7F) | 1)) & 1]((uint16_t)(uint16_t)v0)) / (int16_t)(((uint16_t)(uint32_t)la[(uint8_t)(uint8_t)((uint8_t)v0 ? (uint8_t)3UL : (uint8_t)in8(11)) % 6] & 0x7F) | 1)) & 15)) - (uint16_t)(int8_t)((uint16_t)(int8_t)((uint16_t)(int8_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint8_t)v0 << ((uint8_t)(uint8_t)in32(4) & 15)) & 7] / ((uint16_t)(uint32_t)in16(5) | 1)) | (uint16_t)(int8_t)4294967295UL));
}

void run_tests(void)
{
    put32((uint32_t)f0((int16_t)((int16_t)(((uint8_t)in32(7) && (uint16_t)HF[(uint8_t)(uint8_t)((uint16_t)(int16_t)in32(0) << ((uint8_t)(uint16_t)in8(13) & 15)) & 1]((uint16_t)(uint16_t)((uint16_t)(int32_t)in8(9) >> ((uint8_t)(int8_t)in16(5) & 15)))) || (uint8_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in32(1) ^ (uint16_t)(int32_t)in32(12)) & 7]) ? (int16_t)((uint16_t)(uint16_t)in32(0) << ((uint8_t)(uint16_t)HF[(uint8_t)(uint8_t)((uint16_t)(int16_t)in32(9) * (uint16_t)(uint32_t)in16(1)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint32_t)in32(4) - (uint16_t)(uint8_t)in8(5))) & 15)) : (int16_t)in16(6))));
    put32((uint32_t)f0((int16_t)((int16_t)(uint8_t)(!(uint16_t)(uint16_t)in32(11)) % (int16_t)(((uint16_t)(uint8_t)((int16_t)(int16_t)in32(0) >> ((uint8_t)(int8_t)65535UL & 15)) & 0x7F) | 1))));
    put32((uint32_t)f1((uint16_t)in32(1)));
    put32((uint32_t)f1((uint16_t)in32(11)));
    put32((uint32_t)f2());
    put32((uint32_t)f2());
}

