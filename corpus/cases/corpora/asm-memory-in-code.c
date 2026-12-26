// REJECT: => constant 'table' ("abcdefg\00") in CODE to code outside the program
// REJECT: -DEXPLICIT => operand 0 of inline assembly is in CODE, but @r0 and @dptr lead to RAM
#include "io.h"
/* A memory operand is @r0 or @dptr, which read RAM. With the address of a constant, @dptr was some place in XDATA. */
#ifdef EXPLICIT
__attribute__((address_space(5)))
#endif
static const char table[8] = "abcdefg";
void run_tests(void)
{
    __asm__ volatile("; %0" : : "m"(table[IN[0] & 1]));
    put(IN[0]);
}
