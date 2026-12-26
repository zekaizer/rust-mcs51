// RUN: => f0 7f
#include "io.h"
/* A pointer that comes out of inline assembly, as from core::hint::black_box, can mean every object whose address is
   known outside, functions too: it was refused because of two memories, although nothing reads a function as data. */
NOINLINE static void other(void) { put(0); }
void run_tests(void)
{
    uint8_t v = IN[0], *p = &v;
    void (*f)(void) = other;
    __asm__ volatile("" : "+r"(f));
    __asm__ volatile("" : "+r"(p));
    put(*p);
}
