// RUN(xdata) -O2: '-DMOV="movx"' => f1 f1 f1 f1 07 7f 80 80 0a 0b
// RUN(idata): '-DMOV="mov"' => f1 f1 f1 f1 07 7f 80 80 0a 0b
#include "io.h"
/* A memory operand of inline assembly ("m", "=m", "+m") is in the RAM that plain pointers mean. Where that is internal
   RAM, it was @dptr all the same, which is some place in XDATA. */
struct bytes { uint8_t b[3]; };
static uint8_t global[4];
static struct bytes *behind;
NOINLINE static uint8_t get(const uint8_t *p, uint8_t i)
{
    uint8_t v;
    __asm__ volatile("xch a, %0\n " MOV " a, %1\n xch a, %0" : "=&r"(v) : "m"(p[i]));
    return v;
}
NOINLINE static void set(uint8_t *p, uint8_t v)
{
    __asm__ volatile("xch a, %1\n " MOV " %0, a\n xch a, %1" : "=m"(*p) : "r"(v));
}
NOINLINE static void increment(uint8_t *p)
{
    uint8_t t;
    __asm__ volatile("xch a, %1\n " MOV " a, %0\n inc a\n " MOV " %0, a\n xch a, %1" : "+m"(*p), "=&r"(t));
}
void run_tests(void)
{
    uint8_t local = IN[0];
    struct bytes s = {{1, 2, 3}};
    global[3] = local;
    increment(&global[3]);
    put(global[3]);
    put(get(global, 3));
    increment(&local);
    put(local);
    put(get(&local, 0));
    set(&s.b[1], 7);
    put(s.b[1]);
    set(&global[1], 0x7f);
    put(get(global, 1));
    increment(&global[1]);
    put(global[1]);
    put(get(global, 1));
    behind = &s;
    set(behind->b, 10);
    put(s.b[0]);
    increment(behind->b);
    put(behind->b[0]);
}
