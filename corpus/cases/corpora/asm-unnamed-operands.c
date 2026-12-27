// RUN: => f0 05
#include "io.h"
/* Operands that the text does not name only say which variables change. They need no pointer, so there may be several. */
static uint8_t first, second;
void run_tests(void)
{
    first = IN[0];
    second = 5;
    __asm__ volatile("" : "+m"(first), "+m"(second));
    put(first);
    put(second);
}
