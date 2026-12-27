// RUN(xdata): => 05 03 05 03
// REJECT(idata): => stack
#include "io.h"
NOINLINE static uint8_t fill(uint8_t *a, uint8_t n) {
    for (uint8_t k = 0; k < n; k++) a[k] = k;
    return a[n - 1];
}
void run_tests(void) {
    uint8_t a[122], b[122];
    fill(a, 122);
    fill(b, 122);
    put(a[5]);
    put(b[3]);
}
