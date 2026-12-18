/* Constants in CODE reached through escaping pointers (needs -code-window). Host oracle. */
#include <stdint.h>
#ifdef HOST
static uint8_t host_in[16], host_out[64];
#define IN host_in
#define OUT host_out
#else
#define IN ((volatile uint8_t *)0x7D00)
#define OUT ((volatile uint8_t *)0x7C00)
#endif
#define NOINLINE __attribute__((noinline))
static uint8_t pos;
static void put8(uint8_t v) { OUT[pos++] = v; }
static void put16(uint16_t v) { put8((uint8_t)v); put8((uint8_t)(v >> 8)); }
static void put32(uint32_t v) { put16((uint16_t)v); put16((uint16_t)(v >> 16)); }

static const uint16_t TAB[8] = {1000, 2000, 3000, 4000, 5000, 6000, 7000, 65535};
static const char MSG[] = "hello, 8051";
static uint16_t ram[8];
static char rams[8];
struct cfg { uint8_t a; uint16_t b; uint32_t c; };
static const struct cfg DEF = {1, 0x2233, 0x44556677};

NOINLINE static const uint16_t *pick(uint8_t k) { return (k & 1) ? TAB : ram; }
NOINLINE static uint16_t sum(const uint16_t *p, uint8_t n)
{
    uint16_t s = 0;
    while (n--)
        s = (uint16_t)(s + *p++);
    return s;
}
NOINLINE static uint8_t slen(const char *s)
{
    uint8_t n = 0;
    while (*s++)
        n++;
    return n;
}
NOINLINE static uint32_t copycfg(uint8_t k, const struct cfg *src)
{
    struct cfg c = *src; /* memcpy from CODE or XDATA, decided at run time */
    c.a = (uint8_t)(c.a + k);
    return c.a + c.b + c.c;
}
static struct cfg ramcfg;

void run_tests(void)
{
    uint8_t i;
    for (i = 0; i < 8; i++) {
        ram[i] = (uint16_t)(IN[i] * 7u);
        rams[i] = (char)((IN[i + 8] & 0x3F) | 0x40);
    }
    rams[IN[0] & 7] = 0;
    ramcfg.a = IN[1];
    ramcfg.b = (uint16_t)(IN[2] | IN[3] << 8);
    ramcfg.c = 0x01020304u ^ IN[4];
    put16(sum(pick(IN[0]), 8));
    put16(sum(pick((uint8_t)(IN[0] + 1)), 8));
    put16(sum(TAB + (IN[1] & 3), 4));
    put8(slen(MSG));
    put8(slen((IN[2] & 1) ? MSG + 3 : rams));
    put32(copycfg(IN[1], &DEF));
    put32(copycfg(IN[1], &ramcfg));
}

#ifdef HOST
#include <stdio.h>
static const uint8_t va[16] = {0xF0,0x05,0x34,0x92,0xA7,0x3B,0x78,0x56,0x34,0x12,0x07,0x00,0x1D,0x0B,0x05,0x02};
static const uint8_t vb[16] = {0x7F,0x80,0xFF,0xFF,0x00,0x80,0x01,0x00,0x00,0x80,0xFD,0xFF,0x21,0x03,0xFA,0x09};
int main(void)
{
    int i;
    for (i = 0; i < 16; i++) host_in[i] = va[i];
    run_tests();
    for (i = 0; i < 16; i++) host_in[i] = vb[i];
    run_tests();
    for (i = 0; i < pos; i++) printf("%s%02x", i ? " " : "", host_out[i]);
    printf("\n");
    return 0;
}
#endif
