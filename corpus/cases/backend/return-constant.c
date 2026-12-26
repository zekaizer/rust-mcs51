// RUN: => 00 05 80 80 00 00 ff
#include <stdint.h>
#define IN ((volatile __attribute__((address_space(4))) uint8_t *)0x7D00)
#define OUT ((volatile __attribute__((address_space(4))) uint8_t *)0x7C00)
#define NI __attribute__((noinline))
#define FILL uint8_t b[8]; for (uint8_t j = 0; j < 8; j++) b[j] = IN[j]; OUT[15] = b[IN[8] & 7];
NI uint8_t ret0(void) { FILL return 0; }
NI uint8_t ret5(void) { FILL return 5; }
NI uint8_t retv(void) { FILL return IN[9]; }
NI uint8_t retb(void) { FILL return b[IN[10] & 7]; }
NI uint8_t retcmp(void) { FILL return b[1] == b[2]; }
NI uint16_t ret16(void) { FILL return 0; }
NI uint8_t retif(void) { FILL if (b[1] == 5) return 0; return b[2]; }
void run_tests(void) { OUT[0] = ret0(); OUT[1] = ret5(); OUT[2] = retv(); OUT[3] = retb(); OUT[4] = retcmp(); OUT[5] = ret16(); OUT[6] = retif(); }
