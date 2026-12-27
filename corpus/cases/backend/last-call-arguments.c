// A function whose last call has arguments on the stack. The callee looks for them below its return address, so a jump
// instead of the call loses them. The routines for 64 bits take theirs off the stack, `show` leaves that to its caller,
// and `leave` never returns: `attempt` calls it and gets the registers and SP back from `escape`.
// RUN: => db e1 1e 37 df c7 07 00 c0 14 8c 84 ed e1 08 70 51 c4 17 33 92 ba 30 7d 54 52 44 0c d3 6d 75 cf 8c ab 15 bc 53 ba 7a 00 00 00 00 80 c2 3e df 0d 74 31 51 7f 00 02 00 21 83 fb 09 52 81 ff fd ff 20 83 f8 09
#include "io.h"
#define NEVER __attribute__((noreturn))
typedef uint8_t u8;
typedef uint64_t u64;

XDATA u8 saved_sp;
extern void attempt(u8 i);
extern NEVER void escape(void);
asm(".section .text.attempt,\"ax\"\n"
    ".globl attempt\n"
    "attempt:\n"
    "  mov r0, #2\n"
    "1: mov a, @r0\n"
    "  push 0xe0\n"
    "  inc r0\n"
    "  cjne r0, #8, 1b\n"
    "  mov r0, #__mcs51_registers+7\n" /* not preserved, but there are no others if there are 8 */
    "2: mov a, @r0\n"
    "  push 0xe0\n"
    "  inc r0\n"
    "  cjne r0, #__mcs51_registers_end, 2b\n"
    "  mov dptr, #saved_sp\n"
    "  mov a, 0x81\n"
    "  movx @dptr, a\n"
    "  lcall last\n"
    ".globl escape\n"
    "escape:\n"
    "  mov dptr, #saved_sp\n"
    "  movx a, @dptr\n"
    "  mov 0x81, a\n"
    "  mov r0, #__mcs51_registers_end-1\n"
    "3: pop 0xe0\n"
    "  mov @r0, a\n"
    "  dec r0\n"
    "  cjne r0, #__mcs51_registers+6, 3b\n"
    "  mov r0, #7\n"
    "4: pop 0xe0\n"
    "  mov @r0, a\n"
    "  dec r0\n"
    "  cjne r0, #1, 4b\n"
    "  ret\n"
    ".text\n");

static u64 in64(u8 i) { return (u64)in16(i + 6) << 48 | (u64)in16(i + 4) << 32 | (uint32_t)in16(i + 2) << 16 | in16(i); }
static void put64(u64 v) { for (u8 i = 0; i < 8; i++) put(v >> 8 * i); }

NOINLINE u64 divide(u64 a, u64 b) { return a / b; }
NOINLINE u64 multiply(u64 a, u64 b) { return a * b; }
NOINLINE void show(u8 n, u64 a, u64 b) { put(n); put64(a ^ b); }
NOINLINE void show_last(u8 n) { show(n, in64(0), in64(8)); }
NOINLINE NEVER void leave(u8 n, u64 a, u64 b) { put(n); put64(a - b); escape(); }
NOINLINE void last(u8 n) { leave(n, in64(8), in64(0)); }

void run_tests(void) {
    put64(divide(in64(0), in16(12)));
    put64(multiply(in64(0), in64(8)));
    show_last(0x51);
    attempt(0x52);
}
