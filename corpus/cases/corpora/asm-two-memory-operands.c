// REJECT(xdata): => operands 0 and 1 of inline assembly both need DPTR
// REJECT(idata): => operands 0 and 1 of inline assembly both need R0
#include "io.h"
/* DPTR is the only pointer to XDATA and R0 the only one to internal RAM. In XDATA both operands were @dptr with the
   address of the second. */
static uint8_t from, to;
void run_tests(void)
{
    from = IN[0];
    __asm__ volatile("; %0 = %1" : "=m"(to) : "m"(from));
    put(to);
}
