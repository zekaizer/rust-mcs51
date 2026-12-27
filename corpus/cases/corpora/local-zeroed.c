// RUN: => 00 07 00 00 00 00 07 00
#include "io.h"
/* memset of a local. The backend had no memory for its address. */
void run_tests(void)
{
    uint8_t a[16] = {0};
    a[(IN[6] & 1) + 1] = 7;
    for (uint8_t k = 0; k < 4; k++) put(a[k + (IN[14] & 0)]);
}
