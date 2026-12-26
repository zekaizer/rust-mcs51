// XFAIL: => 07 0a 07 0a
#include "io.h"
/* A jump to a label whose address was taken. The backend cannot select brind. */
NOINLINE static uint8_t f(uint8_t n)
{
    static const void *const to[] = {&&a, &&b};
    uint8_t r = 0;
    goto *to[n];
a:  r += 3;
b:  r += 7;
    return r;
}
void run_tests(void) { put(f(IN[0] >= 1)); put(f(IN[0] < 1)); }
