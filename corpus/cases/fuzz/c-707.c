// RUN: => 00 00 00 00 00 00 00 00 9e 5f 02 00 68 d6 00 00 00 00 00 00 00 00 00 00 00 00 0b 00 00 00 00 00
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
static uint8_t GA[8] = {(uint8_t)0xDBUL, (uint8_t)0x10UL, (uint8_t)0x2BUL, (uint8_t)0xABUL, (uint8_t)0xEUL, (uint8_t)0xBCUL, (uint8_t)0x88UL, (uint8_t)0xC6UL};
static const int32_t KT[8] = {(int32_t)0x704ECB16UL, (int32_t)0x755CA70CUL, (int32_t)0xF7B38B80UL, (int32_t)0x479A961AUL, (int32_t)0x71BEF7AEUL, (int32_t)0xD3EAE442UL, (int32_t)0x14E05136UL, (int32_t)0x2DE1BA7DUL};
NOINLINE static int32_t f0(uint16_t p0, uint32_t p1)
{
    uint16_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (uint16_t)((uint16_t)(int16_t)j >> ((uint8_t)(int8_t)((uint16_t)(int16_t)31933929UL ^ (uint16_t)(int32_t)p0) & 15));
    { uint16_t *pp = &la[0]; pp[(uint8_t)(uint8_t)(!(uint16_t)(uint32_t)HF[(uint8_t)(uint8_t)((int16_t)(uint32_t)p1 / (int16_t)(((uint16_t)(int8_t)p1 & 0x7F) | 1)) & 1]((uint16_t)(uint16_t)((int16_t)(uint16_t)GA[(uint8_t)(uint8_t)p1 & 7] / (int16_t)(((uint16_t)(uint8_t)la[(uint8_t)(uint8_t)in16(4) % 6] & 0x7F) | 1)))) & 1] = (uint16_t)p0; }
    GA[(uint8_t)(uint8_t)((uint16_t)(int16_t)in16(4) - (uint16_t)(uint8_t)p0) & 7] = (uint8_t)((int16_t)(int16_t)((uint16_t)(uint8_t)p1 + (uint16_t)(int16_t)GA[(uint8_t)(uint8_t)((uint8_t)69245543UL ? (uint8_t)p1 : (uint8_t)p1) & 7]) % (int16_t)(((uint16_t)(int8_t)in16(7) & 0x7F) | 1));
    uint16_t v0 = (uint16_t)((uint16_t)(uint16_t)((uint16_t)(uint16_t)GA[(uint8_t)(uint8_t)((uint8_t)in32(1) ? (uint8_t)in16(13) : (uint8_t)0UL) & 7] - (uint16_t)(int16_t)p1) * (uint16_t)(int16_t)(((uint8_t)(!(uint16_t)(uint16_t)la[(uint8_t)(uint8_t)((int32_t)32768UL >= (int32_t)in16(6)) % 6]) && (uint16_t)HF[(uint8_t)(uint8_t)p1 & 1]((uint16_t)(uint16_t)((uint16_t)(uint32_t)1UL - (uint16_t)(uint16_t)p0))) || (uint8_t)((uint16_t)(int32_t)in16(10) - (uint16_t)(int32_t)3377802098UL)));
    return (int32_t)(!(uint32_t)(int16_t)((int16_t)((int16_t)(uint8_t)KT[(uint8_t)(uint8_t)(((uint8_t)p0 && (uint16_t)v0) || (uint8_t)2147483648UL) & 7] % (int16_t)(((uint16_t)(uint16_t)in16(10) & 0x7F) | 1)) ? (int16_t)((uint16_t)(int16_t)p1 >> ((uint8_t)(uint32_t)la[(uint8_t)(uint8_t)v0 % 6] & 15)) : (int16_t)KT[(uint8_t)(uint8_t)((uint16_t)(uint16_t)65535UL * (uint16_t)(uint32_t)p1) & 7]));
}

NOINLINE static uint32_t f1(int16_t p0, uint8_t p1, uint32_t p2)
{
    int32_t la[6];
    for (uint8_t j = 0; j < 6; j++)
        la[j] = (int32_t)((uint16_t)(((uint8_t)KT[(uint8_t)(uint8_t)((int32_t)j < (int32_t)j) & 7] && (uint16_t)in8(9)) || (uint8_t)HF[(uint8_t)(uint8_t)((uint8_t)j ? (uint8_t)j : (uint8_t)2147483648UL) & 1]((uint16_t)(uint16_t)(((uint8_t)in16(11) && (uint16_t)KT[(uint8_t)(uint8_t)65535UL & 7]) || (uint8_t)j))) != (uint16_t)((int8_t)p0 != (int8_t)KT[(uint8_t)(uint8_t)((int16_t)(int8_t)in8(8) / (int16_t)(((uint16_t)(int16_t)in16(6) & 0x7F) | 1)) & 7]));
    { int32_t *pp = &la[1]; pp[(uint8_t)(uint8_t)(((uint8_t)in16(8) && (uint16_t)p1) || (uint8_t)p2) & 1] = (int32_t)((uint32_t)in8(0) >= (uint32_t)p2); }
    uint16_t v0 = (uint16_t)((uint16_t)(uint8_t)((int16_t)(int32_t)((uint32_t)(int32_t)in32(4) & (uint32_t)(uint32_t)1393488813UL) % (int16_t)(((uint16_t)(int16_t)((int16_t)(int16_t)p0 >> ((uint8_t)(uint8_t)in16(11) & 15)) & 0x7F) | 1)) >> ((uint8_t)(int8_t)in16(5) & 15));
    int8_t v1 = (int8_t)((uint16_t)(int32_t)((uint32_t)(uint32_t)p0 + (uint32_t)(int16_t)p1) * (uint16_t)(uint16_t)((uint16_t)(uint32_t)((uint32_t)(uint8_t)0UL * (uint32_t)(int32_t)GA[(uint8_t)(uint8_t)65535UL & 7]) >> ((uint8_t)(int8_t)2147483648UL & 15)));
    int32_t v2 = (int32_t)la[(uint8_t)(uint8_t)((uint16_t)0UL == (uint16_t)p0) % 6];
    uint32_t acc = (uint32_t)((uint32_t)(int8_t)in16(13) * (uint32_t)(int32_t)p2);
    for (uint8_t i = 0; i < (in8(11) & 7); i++) {
        acc = (uint32_t)((int32_t)(int8_t)((uint16_t)(uint16_t)in32(7) + (uint16_t)(int16_t)v2) >> ((uint8_t)(uint8_t)((int16_t)(uint8_t)p2 / (int16_t)(((uint16_t)(int32_t)HF[(uint8_t)(uint8_t)((uint16_t)(uint8_t)in16(12) | (uint16_t)(int16_t)in8(0)) & 1]((uint16_t)(uint16_t)((uint16_t)GA[(uint8_t)(uint8_t)32768UL & 7] ? (uint16_t)p2 : (uint16_t)v0)) & 0x7F) | 1)) & 31));
        if ((uint8_t)((uint16_t)(uint32_t)GA[(uint8_t)(uint8_t)((uint8_t)0UL ? (uint8_t)in8(14) : (uint8_t)acc) & 7] ^ (uint16_t)(int32_t)in8(11)) & 1) continue;
    }
    return (uint32_t)((uint32_t)(uint16_t)((uint16_t)(uint8_t)((uint16_t)(int32_t)acc + (uint16_t)(uint16_t)in16(3)) | (uint16_t)(int32_t)((uint32_t)(uint32_t)in32(8) - (uint32_t)(int8_t)in16(7))) * (uint32_t)(uint16_t)((int16_t)(uint8_t)((int16_t)(uint32_t)KT[(uint8_t)(uint8_t)((int16_t)(uint32_t)2UL / (int16_t)(((uint16_t)(int8_t)p1 & 0x7F) | 1)) & 7] >> ((uint8_t)(int16_t)p0 & 15)) % (int16_t)(((uint16_t)(uint16_t)((int16_t)(int16_t)in16(1) >> ((uint8_t)(int8_t)HF[(uint8_t)(uint8_t)((int16_t)(int32_t)255UL / (int16_t)(((uint16_t)(uint16_t)v0 & 0x7F) | 1)) & 1]((uint16_t)(uint16_t)((int16_t)(int8_t)p0 >> ((uint8_t)(int16_t)p1 & 15))) & 15)) & 0x7F) | 1)));
}

void run_tests(void)
{
    put32((uint32_t)f0((uint16_t)(((uint8_t)((int16_t)(int16_t)847544604UL >> ((uint8_t)(int8_t)in32(3) & 15)) && (uint16_t)((uint16_t)255UL ? (uint16_t)GA[(uint8_t)(uint8_t)65535UL & 7] : (uint16_t)in32(8))) || (uint8_t)((uint32_t)in16(3) == (uint32_t)GA[(uint8_t)(uint8_t)in8(7) & 7])), (uint32_t)((uint32_t)(uint16_t)in8(3) - (uint32_t)(uint32_t)in16(1))));
    put32((uint32_t)f0((uint16_t)in8(13), (uint32_t)((uint32_t)(int8_t)KT[(uint8_t)(uint8_t)((uint16_t)(int32_t)in32(12) / ((uint16_t)(int8_t)in16(7) | 1)) & 7] * (uint32_t)(uint32_t)(((uint8_t)in32(8) && (uint16_t)GA[(uint8_t)(uint8_t)((uint16_t)3783376054UL != (uint16_t)7UL) & 7]) || (uint8_t)HF[(uint8_t)(uint8_t)((int16_t)(int32_t)in16(13) % (int16_t)(((uint16_t)(int16_t)in16(8) & 0x7F) | 1)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint8_t)HF[(uint8_t)(uint8_t)in8(2) & 1]((uint16_t)(uint16_t)(((uint8_t)GA[(uint8_t)(uint8_t)((int16_t)in8(6) < (int16_t)127UL) & 7] && (uint16_t)3UL) || (uint8_t)in8(15))) ^ (uint16_t)(int16_t)in32(7)))))));
    put32((uint32_t)f1((int16_t)(!(uint16_t)(int8_t)((uint16_t)(uint32_t)KT[(uint8_t)(uint8_t)((int16_t)(int16_t)in32(7) >> ((uint8_t)(uint8_t)3UL & 15)) & 7] << ((uint8_t)(uint16_t)in16(1) & 15))), (uint8_t)((uint16_t)(int8_t)((uint16_t)(int8_t)3360624578UL + (uint16_t)(uint16_t)in32(7)) >> ((uint8_t)(int8_t)((uint16_t)(uint8_t)in16(7) / ((uint16_t)(int32_t)255UL | 1)) & 15)), (uint32_t)((int32_t)(uint32_t)(((uint8_t)32768UL && (uint16_t)in16(0)) || (uint8_t)in16(7)) % (int32_t)(((uint32_t)(uint32_t)HF[(uint8_t)(uint8_t)((uint16_t)(int16_t)in16(13) >> ((uint8_t)(int16_t)128UL & 15)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint32_t)in8(4) << ((uint8_t)(int32_t)in32(6) & 15))) & 0x7F) | 1))));
    put32((uint32_t)f1((int16_t)(~(uint16_t)(int16_t)(!(uint16_t)(uint8_t)in32(4))), (uint8_t)((int16_t)((uint16_t)(int32_t)HF[(uint8_t)(uint8_t)((uint8_t)in32(3) ? (uint8_t)in8(15) : (uint8_t)in16(9)) & 1]((uint16_t)(uint16_t)((uint16_t)(uint16_t)HF[(uint8_t)(uint8_t)(((uint8_t)in8(7) && (uint16_t)in32(11)) || (uint8_t)127UL) & 1]((uint16_t)(uint16_t)((uint16_t)0UL ? (uint16_t)305419896UL : (uint16_t)in8(10))) - (uint16_t)(int16_t)KT[(uint8_t)(uint8_t)0UL & 7])) - (uint16_t)(int8_t)in32(11)) < (int16_t)in16(5)), (uint32_t)((uint32_t)(uint32_t)((uint32_t)(int16_t)KT[(uint8_t)(uint8_t)in8(15) & 7] << ((uint8_t)(uint32_t)in16(8) & 31)) << ((uint8_t)(uint8_t)HF[(uint8_t)(uint8_t)((uint16_t)(int16_t)in16(2) << ((uint8_t)(uint16_t)in16(2) & 15)) & 1]((uint16_t)(uint16_t)7UL) & 31))));
}

