// RUN: => f0 05 34 7f 80 ff
#include "io.h"
void run_tests(void) { put(IN[0]); put16(in16(1) ^ in16(4) ^ in16(4)); }
