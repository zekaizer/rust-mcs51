/* What support/crt0.s does, for an image of t51: two calls of run_tests with the input vectors at XDATA 0x7D00. */
#include <t51.h>

void run_tests(void);

static const unsigned char vectors[2][16] = {
    {0xF0, 0x05, 0x34, 0x92, 0xA7, 0x3B, 0x78, 0x56, 0x34, 0x12, 0x07, 0x00, 0x1D, 0x0B, 0x05, 0x02},
    {0x7F, 0x80, 0xFF, 0xFF, 0x00, 0x80, 0x01, 0x00, 0x00, 0x80, 0xFD, 0xFF, 0x21, 0x03, 0xFA, 0x09}};

void main(void)
{
    volatile __xdata unsigned char *in = (volatile __xdata unsigned char *)0x7D00;
    unsigned char v, i;

    rs_init();
    for (v = 0; v < 2; v++) {
        for (i = 0; i < 16; i++)
            in[i] = vectors[v][i];
        run_tests();
    }
    halt();
}
