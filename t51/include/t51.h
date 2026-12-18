/* C side of the t51 contract for firmware harnesses; t51-ld puts this directory on the
 * harness's include path. */
#ifndef T51_H
#define T51_H

/* Initialises the Rust statics (XDATA); SDCC startup does not. Call before any other export. */
void rs_init(void);

/* ucsim simulator interface; t51/tests/firmware/sim.rs reads this line for s51 -I if=xram[...]. */
#define T51_SIMIF 0xFFFF

/* ucsim stops with "Program stopped itself" on 's'; on hardware this spins. */
static void halt(void)
{
    *(volatile __xdata unsigned char *)T51_SIMIF = 's';
    for (;;)
        ;
}

#endif
