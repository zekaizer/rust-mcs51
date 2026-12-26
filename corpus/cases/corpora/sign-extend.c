// RUN: => f0 ff 34 00 7f 00 ff ff
#include "io.h"
/* The sign extension of the low byte of a wider value, as a bit-field or a pair of casts gives it. The backend could not
   select it. */
NOINLINE static int32_t low(int32_t x) { return (int32_t)((uint32_t)x << 24) >> 24; }
void run_tests(void) { put16(low(IN[0] | 0x100)); put16(low(IN[2])); }
