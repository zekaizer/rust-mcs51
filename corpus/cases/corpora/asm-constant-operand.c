// RUN: => 05 85 07
#include "io.h"
/* A constant for an operand that may be an immediate or a register ("ri", "g") is in a register, as an instruction writes
   these in two ways. It was the number alone, which is an address in internal RAM. */
#define GET(CONSTRAINT, VALUE) \
    ({ uint8_t v; __asm__ volatile("xch a, %0\n mov a, %1\n xch a, %0" : "=&r"(v) : CONSTRAINT((uint8_t)(VALUE))); v; })
void run_tests(void)
{
    put(GET("ri", 5));
    put(GET("g", 0x85));
    put(GET("X", 7));
}
