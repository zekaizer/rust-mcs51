/* Dynamic stack allocation tests; oracle = same file built for the host. */
#include <stdint.h>
#ifdef HOST
static uint8_t host_in[16], host_out[64];
#define IN host_in
#define OUT host_out
#define NOINLINE __attribute__((noinline))
#else
#define IN ((volatile uint8_t *)0x7D00)
#define OUT ((volatile uint8_t *)0x7C00)
#define NOINLINE __attribute__((noinline))
#endif

static uint8_t pos;
static void put8(uint8_t v) { OUT[pos++] = v; }
static void put16(uint16_t v) { put8((uint8_t)v); put8((uint8_t)(v >> 8)); }

/* VLA sized at run time */
NOINLINE static uint16_t vla_sum(uint8_t n)
{
    uint16_t a[n + 1];
    uint8_t i;
    for (i = 0; i <= n; i++)
        a[i] = (uint16_t)(IN[i & 15] * (uint16_t)(i + 1));
    uint16_t s = 0;
    for (i = n; i != 0xFF; i--)
        s = (uint16_t)(s * 3u + a[i]);
    return s;
}

/* VLA inside a loop: stacksave/stackrestore every iteration */
NOINLINE static uint16_t vla_loop(uint8_t rounds)
{
    uint16_t acc = 7;
    uint8_t r, k;
    for (r = 0; r < rounds; r++) {
        uint8_t len = (uint8_t)((IN[r & 15] & 7) + 1);
        uint8_t buf[len];
        for (k = 0; k < len; k++)
            buf[k] = (uint8_t)(IN[(r + k) & 15] ^ k);
        for (k = 0; k < len; k++)
            acc = (uint16_t)(acc + buf[k] * (uint16_t)(k + 1));
    }
    return acc;
}

/* __builtin_alloca, pointer passed to a callee */
NOINLINE static uint8_t fill(uint8_t *p, uint8_t n)
{
    uint8_t i, x = 0;
    for (i = 0; i < n; i++) {
        p[i] = (uint8_t)(IN[i & 15] + i);
        x ^= p[i];
    }
    return x;
}
NOINLINE static uint16_t use_alloca(uint8_t n)
{
    uint8_t *p = __builtin_alloca(n);
    uint8_t x = fill(p, n);
    uint16_t s = x;
    uint8_t i;
    for (i = 0; i < n; i++)
        s = (uint16_t)(s + p[i]);
    return s;
}

void run_tests(void)
{
    put16(vla_sum((uint8_t)(IN[0] & 15)));
    put16(vla_loop((uint8_t)(IN[1] & 7) + 3));
    put16(use_alloca((uint8_t)(IN[2] & 31) + 1));
    put16(vla_sum(0));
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
