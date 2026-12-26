// RUN: => 00 ff 00 00 00 00 ff 00
#include "io.h"
/* The comparison of two vectors (GNU C, core::simd). The backend could not select it. */
typedef uint8_t v4 __attribute__((vector_size(4)));
NOINLINE static v4 same(v4 a, v4 b) { return a == b; }
void run_tests(void)
{
    v4 a = {IN[0], IN[1], IN[2], IN[3]}, b = {1, 5, 0xff, 0}, r = same(a, b);
    for (uint8_t k = 0; k < 4; k++) put(r[k]);
}
