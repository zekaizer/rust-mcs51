#include <t51.h>

void run_tests(void);

/* Two calls so that state carried across calls (the MAILBOX offset) is covered: the test writes
 * the first input at 0x7D00 (xtcore::map::INBUF) and the second at 0x7D10. */
void main(void)
{
    volatile __xdata unsigned char *in = (volatile __xdata unsigned char *)0x7D00;
    unsigned char i;

    rs_init();
    run_tests();
    for (i = 0; i < 16; i++)
        in[i] = in[16 + i];
    run_tests();
    halt();
}
