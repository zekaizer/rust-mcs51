// Calls and jumps between functions on both sides of the edges of 2 KiB, where the linker chooses their size.
// Expected: what each step adds to its argument on the way from `first` to `last` and back, for three numbers of steps.
// RUN: => 00 0f 5e
#include "io.h"
typedef uint8_t u8;
#define GAP(n, size) __attribute__((used)) void gap##n(void) { asm(".space " #size); }

u8 first(u8 n), second(u8 n), third(u8 n), last(u8 n);
u8 (*volatile pointer)(u8) = second;

NOINLINE u8 first(u8 n) { return n ? pointer(n - 1) + 1 : 0; }
GAP(1, 1900)
NOINLINE u8 second(u8 n) { return n ? third(n - 1) + 2 : 0; }
NOINLINE u8 third(u8 n) { return n ? last(n - 1) + 4 : 0; }
GAP(2, 2040)
NOINLINE u8 last(u8 n) { if (n & 2) return third(n - 1); return n ? first(n - 1) + 8 : 0; }
GAP(3, 5000)

void run_tests(void) {
  put(first(0));
  put(first(4));
  put(first(26));
}
