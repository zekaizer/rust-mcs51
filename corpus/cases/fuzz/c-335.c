// RUN: => 00 00 00 00 00 00 00 00 f0 ff 00 00 00 00 00 00 02 00 00 00 02 00 00 00 00 00 00 00 00 00 00 00 ff ff 00 00 ff ff 00 00 2a 00 00 00 2a 00 00 00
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
static int8_t GA[8] = {(int8_t)0xFFFFFFC4UL, (int8_t)0x70UL, (int8_t)0x55UL, (int8_t)0xFFFFFFF4UL, (int8_t)0x1BUL, (int8_t)0x5AUL, (int8_t)0xFFFFFFBCUL, (int8_t)0x24UL};
static const int16_t KT[8] = {(int16_t)0x771FUL, (int16_t)0x786FUL, (int16_t)0x22AUL, (int16_t)0xFFFF9A9DUL, (int16_t)0x5138UL, (int16_t)0x355UL, (int16_t)0x877UL, (int16_t)0x47AAUL};
NOINLINE static int8_t f0(void)
{
    uint16_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (uint16_t)((uint16_t)((uint16_t)(uint32_t)j ^ (uint16_t)(uint32_t)HF[(uint8_t)(uint8_t)2UL & 1]((uint16_t)(uint16_t)(!(uint16_t)(int32_t)j))) != (uint16_t)((uint32_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint32_t)in8(0) - (uint16_t)(uint16_t)j) & 7] >= (uint32_t)j));
    { uint16_t *pp = &la[1]; pp[(uint8_t)(uint8_t)((uint16_t)(int16_t)2147483648UL >> ((uint8_t)(int8_t)KT[(uint8_t)(uint8_t)((uint16_t)(int16_t)in32(5) + (uint16_t)(uint16_t)in16(7)) & 7] & 15)) & 1] = (uint16_t)la[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in16(0) % ((uint16_t)(uint16_t)2601907134UL | 1)) % 6]; }
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)((int16_t)(uint16_t)((uint16_t)(uint16_t)2UL - (uint16_t)(int32_t)2147483648UL) >> ((uint8_t)(uint16_t)in16(10) & 15));
    st.b = (int16_t)in8(14);
    st.c = (uint32_t)(~(uint32_t)(int8_t)((uint16_t)(uint32_t)3UL >> ((uint8_t)(int32_t)3484829353UL & 15)));
    uint16_t v0 = (uint16_t)((uint16_t)((uint16_t)(uint32_t)((uint16_t)in32(9) != (uint16_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in8(10) << ((uint8_t)(int16_t)in16(3) & 15)) & 7]) % ((uint16_t)(uint8_t)(((uint8_t)in16(11) && (uint16_t)4294967295UL) || (uint8_t)32767UL) | 1)) ? (uint16_t)((uint16_t)(uint32_t)((uint32_t)la[(uint8_t)(uint8_t)(~(uint16_t)(int32_t)in32(7)) % 6] ? (uint32_t)4294967295UL : (uint32_t)in32(5)) | (uint16_t)(uint8_t)((uint16_t)(uint8_t)HF[(uint8_t)(uint8_t)(((uint8_t)in32(8) && (uint16_t)in8(1)) || (uint8_t)in16(8)) & 1]((uint16_t)(uint16_t)((int16_t)(int16_t)in16(10) / (int16_t)(((uint16_t)(uint32_t)4294967295UL & 0x7F) | 1))) >> ((uint8_t)(int8_t)KT[(uint8_t)(uint8_t)((uint16_t)(int16_t)in16(10) << ((uint8_t)(uint32_t)in8(2) & 15)) & 7] & 15))) : (uint16_t)(((uint8_t)((int16_t)(uint8_t)32768UL >> ((uint8_t)(uint16_t)HF[(uint8_t)(uint8_t)((uint16_t)(int16_t)127UL << ((uint8_t)(uint16_t)in8(15) & 15)) & 1]((uint16_t)(uint16_t)la[(uint8_t)(uint8_t)(((uint8_t)in8(3) && (uint16_t)in8(10)) || (uint8_t)128UL) % 6]) & 15)) && (uint16_t)((uint16_t)(uint32_t)2UL >> ((uint8_t)(int8_t)2147483648UL & 15))) || (uint8_t)((uint16_t)(int32_t)in16(1) + (uint16_t)(uint32_t)st.c)));
    int16_t v1 = (int16_t)((uint16_t)(uint8_t)((uint16_t)(int32_t)((uint32_t)(int8_t)v0 - (uint32_t)(int32_t)65535UL) >> ((uint8_t)(uint16_t)32768UL & 15)) >> ((uint8_t)(int32_t)v0 & 15));
    int8_t v2 = (int8_t)3218331554UL;
    return (int8_t)((int16_t)(int32_t)v0 >> ((uint8_t)(uint32_t)v0 & 15));
}

NOINLINE static uint16_t f1(int16_t p0)
{
    int32_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (int32_t)((uint32_t)(int8_t)p0 + (uint32_t)(int32_t)((int32_t)(int32_t)in16(6) >> ((uint8_t)(int32_t)HF[(uint8_t)(uint8_t)(!(uint16_t)(uint32_t)p0) & 1]((uint16_t)(uint16_t)((uint16_t)(int8_t)HF[(uint8_t)(uint8_t)in32(11) & 1]((uint16_t)(uint16_t)((uint8_t)p0 > (uint8_t)HF[(uint8_t)(uint8_t)in16(12) & 1]((uint16_t)(uint16_t)((uint16_t)(uint16_t)in32(11) - (uint16_t)(uint32_t)HF[(uint8_t)(uint8_t)p0 & 1]((uint16_t)(uint16_t)GA[(uint8_t)(uint8_t)(~(uint16_t)(uint16_t)305419896UL) & 7]))))) >> ((uint8_t)(int8_t)65535UL & 15))) & 31)));
    { int32_t *pp = &la[0]; pp[(uint8_t)(uint8_t)((uint16_t)(int32_t)p0 - (uint16_t)(int32_t)GA[(uint8_t)(uint8_t)((int16_t)in32(3) < (int16_t)in8(8)) & 7]) & 1] = (int32_t)((uint32_t)(uint16_t)((uint16_t)(uint32_t)p0 * (uint16_t)(int16_t)p0) * (uint32_t)(int32_t)((uint32_t)(int32_t)p0 ^ (uint32_t)(uint32_t)7UL)); }
    GA[(uint8_t)(uint8_t)((int16_t)(uint8_t)in32(11) % (int16_t)(((uint16_t)(int8_t)p0 & 0x7F) | 1)) & 7] = (int8_t)((int32_t)((uint32_t)(uint16_t)2UL & (uint32_t)(int32_t)p0) >= (int32_t)((uint32_t)(int32_t)7UL * (uint32_t)(int32_t)HF[(uint8_t)(uint8_t)((uint16_t)in32(12) == (uint16_t)305419896UL) & 1]((uint16_t)(uint16_t)p0)));
    uint16_t v0 = (uint16_t)((int16_t)(int16_t)la[(uint8_t)(uint8_t)((uint16_t)(int8_t)p0 * (uint16_t)(int16_t)p0) % 6] >> ((uint8_t)(uint16_t)((uint16_t)(uint16_t)((uint8_t)in16(14) <= (uint8_t)2020502708UL) >> ((uint8_t)(uint16_t)((uint16_t)(int8_t)in16(3) << ((uint8_t)(int8_t)KT[(uint8_t)(uint8_t)((int16_t)(uint32_t)p0 / (int16_t)(((uint16_t)(int16_t)p0 & 0x7F) | 1)) & 7] & 15)) & 15)) & 15));
    uint32_t v1 = (uint32_t)((uint32_t)(int8_t)((uint16_t)(uint16_t)in32(8) + (uint16_t)(int16_t)((uint16_t)(uint32_t)v0 * (uint16_t)(int8_t)in16(6))) * (uint32_t)(uint32_t)((uint32_t)(uint8_t)((int16_t)(uint32_t)p0 >> ((uint8_t)(int32_t)GA[(uint8_t)(uint8_t)(((uint8_t)in8(10) && (uint16_t)v0) || (uint8_t)v0) & 7] & 15)) - (uint32_t)(int16_t)((uint32_t)32768UL == (uint32_t)in16(12))));
    int8_t acc = (int8_t)((int8_t)v1 ? (int8_t)GA[(uint8_t)(uint8_t)p0 & 7] : (int8_t)v0);
    for (uint8_t i = 0; i < (in8(7) & 7); i++) {
        acc = (int8_t)((int16_t)(uint8_t)((uint16_t)(int16_t)in16(4) >> ((uint8_t)(uint32_t)i & 15)) % (int16_t)(((uint16_t)(int32_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint32_t)p0 & (uint16_t)(int32_t)in16(8)) & 7] & 0x7F) | 1));
    }
    return (uint16_t)((uint16_t)((int16_t)(int16_t)4294967295UL >> ((uint8_t)(uint32_t)256UL & 15)) ? (uint16_t)((uint16_t)(int8_t)((uint16_t)(uint8_t)65535UL << ((uint8_t)(uint16_t)la[(uint8_t)(uint8_t)in32(5) % 6] & 15)) << ((uint8_t)(int32_t)((uint32_t)(uint16_t)v1 & (uint32_t)(uint32_t)7UL) & 15)) : (uint16_t)((uint16_t)(uint32_t)p0 + (uint16_t)(int8_t)((uint16_t)(int8_t)in16(12) % ((uint16_t)(int32_t)acc | 1))));
}

NOINLINE static int16_t f2(void)
{
    GA[(uint8_t)(uint8_t)((uint16_t)(int8_t)in32(1) & (uint16_t)(uint32_t)1UL) & 7] = (int8_t)(((uint8_t)(!(uint16_t)(uint8_t)in8(6)) && (uint16_t)in32(2)) || (uint8_t)((int16_t)(int32_t)in8(3) % (int16_t)(((uint16_t)(int16_t)in32(10) & 0x7F) | 1)));
    uint8_t v0 = (uint8_t)in32(7);
    return (int16_t)((uint16_t)(int16_t)HF[(uint8_t)(uint8_t)v0 & 1]((uint16_t)(uint16_t)((uint16_t)(uint8_t)v0 / ((uint16_t)(uint16_t)32767UL | 1))) >> ((uint8_t)(uint32_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in32(4) >> ((uint8_t)(int16_t)v0 & 15)) & 7] & 15));
}

void run_tests(void)
{
    put32((uint32_t)f0());
    put32((uint32_t)f0());
    put32((uint32_t)f1((int16_t)in8(8)));
    put32((uint32_t)f1((int16_t)((uint16_t)(int8_t)((uint32_t)3UL > (uint32_t)in32(7)) * (uint16_t)(int16_t)((uint16_t)(uint16_t)GA[(uint8_t)(uint8_t)((int16_t)(int32_t)2UL / (int16_t)(((uint16_t)(uint32_t)128UL & 0x7F) | 1)) & 7] << ((uint8_t)(int16_t)in16(14) & 15)))));
    put32((uint32_t)f2());
    put32((uint32_t)f2());
}

