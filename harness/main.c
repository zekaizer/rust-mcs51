#include <stdint.h>
void rs_init(void);
void rs_hook(void);
static const uint8_t tbl[16] = {
    0x3C, 0xC3, 0xF9, 0xD6, 0x00, 0x80, 0x19, 0x0C,
    0x05, 0x0D, 0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC,
};
void halt(void) { while (1) ; }
void main(void)
{
    volatile __xdata uint8_t *in = (volatile __xdata uint8_t *)0x7D00;
    uint8_t i;
    rs_init();
    for (i = 0; i < 16; i++)
        in[i] = tbl[i];
    rs_hook();
    halt();
}
