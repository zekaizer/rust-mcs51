// RUN: => 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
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
static uint16_t GA[8] = {(uint16_t)0xA508UL, (uint16_t)0xBA89UL, (uint16_t)0x716EUL, (uint16_t)0x6808UL, (uint16_t)0xE7BDUL, (uint16_t)0x7BCUL, (uint16_t)0xE299UL, (uint16_t)0x510FUL};
static const uint32_t KT[8] = {(uint32_t)0x5C044A30UL, (uint32_t)0x21A7E5A8UL, (uint32_t)0x60F4D3F2UL, (uint32_t)0x8217E0BUL, (uint32_t)0x2D2B5126UL, (uint32_t)0x844C421BUL, (uint32_t)0xA91FB812UL, (uint32_t)0xFCB957F1UL};
NOINLINE static int8_t f0(void)
{
    uint32_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (uint32_t)(((uint8_t)((int16_t)(int32_t)j % (int16_t)(((uint16_t)(uint16_t)in32(1) & 0x7F) | 1)) && (uint16_t)((uint16_t)(int8_t)j + (uint16_t)(int8_t)j)) || (uint8_t)((uint16_t)(uint8_t)in16(7) << ((uint8_t)(int8_t)GA[(uint8_t)(uint8_t)j & 7] & 15)));
    { uint32_t *pp = &la[1]; pp[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in16(9) % ((uint16_t)(uint16_t)in16(2) | 1)) & 1] = (uint32_t)(~(uint32_t)(uint16_t)((uint16_t)(uint32_t)in8(7) & (uint16_t)(uint16_t)in8(11))); }
    struct { uint8_t a; int16_t b; uint32_t c; } st;
    st.a = (uint8_t)in8(8);
    st.b = (int16_t)((uint16_t)(int32_t)((int32_t)(int32_t)in16(4) >> ((uint8_t)(uint32_t)la[(uint8_t)(uint8_t)in16(10) % 6] & 31)) << ((uint8_t)(uint32_t)((uint32_t)(int8_t)in8(6) >> ((uint8_t)(uint8_t)7UL & 31)) & 15));
    st.c = (uint32_t)((uint32_t)(int32_t)((int16_t)in8(6) != (int16_t)in8(5)) + (uint32_t)(int16_t)in8(4));
    GA[(uint8_t)(uint8_t)((uint16_t)(int16_t)in32(10) + (uint16_t)(int16_t)32768UL) & 7] = (uint16_t)((uint16_t)(uint8_t)((uint16_t)(uint8_t)in8(13) >> ((uint8_t)(uint8_t)in32(10) & 15)) << ((uint8_t)(int16_t)((uint8_t)in16(10) != (uint8_t)in32(12)) & 15));
    uint8_t v0 = (uint8_t)((uint16_t)(uint8_t)((int16_t)((uint16_t)(uint32_t)HF[(uint8_t)(uint8_t)(!(uint16_t)(int8_t)in8(5)) & 1]((uint16_t)(uint16_t)((uint16_t)(int32_t)in8(5) - (uint16_t)(int8_t)in8(10))) + (uint16_t)(uint32_t)1UL) == (int16_t)(((uint8_t)la[(uint8_t)(uint8_t)((uint16_t)(int8_t)in16(8) ^ (uint16_t)(uint32_t)in16(6)) % 6] && (uint16_t)in32(12)) || (uint8_t)in8(15))) / ((uint16_t)(uint8_t)((uint8_t)((uint8_t)la[(uint8_t)(uint8_t)((uint32_t)in16(9) > (uint32_t)2147483648UL) % 6] ? (uint8_t)st.b : (uint8_t)255UL) ? (uint8_t)((int16_t)(uint8_t)GA[(uint8_t)(uint8_t)((uint8_t)in16(0) ? (uint8_t)in32(11) : (uint8_t)in16(4)) & 7] >> ((uint8_t)(uint32_t)in16(14) & 15)) : (uint8_t)((uint16_t)(uint16_t)32767UL << ((uint8_t)(int32_t)in32(0) & 15))) | 1));
    return (int8_t)((int8_t)((uint16_t)(uint32_t)((uint32_t)(uint8_t)la[(uint8_t)(uint8_t)((uint16_t)(int8_t)in16(14) << ((uint8_t)(int32_t)in8(15) & 15)) % 6] - (uint32_t)(uint8_t)la[(uint8_t)(uint8_t)((uint16_t)(int16_t)v0 >> ((uint8_t)(int32_t)0UL & 15)) % 6]) >> ((uint8_t)(uint32_t)((int32_t)(uint8_t)in32(5) >> ((uint8_t)(uint32_t)GA[(uint8_t)(uint8_t)((uint16_t)(uint16_t)in32(4) >> ((uint8_t)(int16_t)v0 & 15)) & 7] & 31)) & 15)) ? (int8_t)(((uint8_t)la[(uint8_t)(uint8_t)((int16_t)(uint32_t)v0 / (int16_t)(((uint16_t)(uint32_t)in16(7) & 0x7F) | 1)) % 6] && (uint16_t)((int16_t)(uint8_t)HF[(uint8_t)(uint8_t)((int16_t)in16(8) != (int16_t)v0) & 1]((uint16_t)(uint16_t)((int16_t)(uint16_t)v0 / (int16_t)(((uint16_t)(int16_t)st.b & 0x7F) | 1))) >> ((uint8_t)(int32_t)305419896UL & 15))) || (uint8_t)((uint16_t)(int32_t)v0 >> ((uint8_t)(uint8_t)v0 & 15))) : (int8_t)((uint16_t)(uint8_t)in32(11) % ((uint16_t)(uint32_t)((int32_t)(uint32_t)v0 >> ((uint8_t)(int16_t)v0 & 31)) | 1)));
}

void run_tests(void)
{
    put32((uint32_t)f0());
    put32((uint32_t)f0());
}

