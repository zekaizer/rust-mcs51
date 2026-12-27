// RUN: => f0 7f
#include "io.h"
/* An operand of inline assembly that may be in memory ("g"), often used to keep a value. */
void run_tests(void) { uint8_t v = IN[0]; __asm__ volatile("" : : "g"(v)); put(v); }
