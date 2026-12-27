// An interrupt handler keeps every register of the code it interrupts. The handler is an ordinary function; its address
// in the section .mcs51.vector.0 makes it one. `sample` gives every register a value, requests the interrupt and stores
// the registers in SAMPLE. Expected: 0, the number of registers that changed (after it, their addresses), and 6a, which
// the handler leaves in DONE.
// RUN: -DBODY=0 => 00 6a
// RUN: -DBODY=1 => 00 6a
// RUN: -DBODY=2 => 00 6a
// RUN: -DBODY=3 => 00 6a
// RUN: -DBODY=4 => 00 6a
// RUN: -DBODY=5 => 00 6a
// RUN: -DBODY=6 => 00 6a
// RUN: -DBODY=7 => 00 6a
// RUN: -DBODY=8 => 00 6a
// RUN: -DBODY=9 => 00 6a
// RUN: -DBODY=9 -g => 00 6a
// RUN: -DBODY=10 => 00 6a
// RUN: -DBODY=11 => 00 6a
#include "io.h"
typedef unsigned char u8;
typedef unsigned int u16;
typedef unsigned long u32;
#define SAMPLE ((volatile XDATA u8 *)0x7e00)

extern u8 __attribute__((address_space(2))) __mcs51_registers[], __mcs51_registers_end[]; /* the virtual registers */
#define FIRST ((u8)(u16)__mcs51_registers)
#define COUNT ((u8)((u16)__mcs51_registers_end - (u16)__mcs51_registers))

/* SAMPLE: PSW A B DPL DPH R0-R7 and the virtual registers. Bit 0 of PSW is the parity of A. */
asm(".section .text.sample,\"ax\"\n"
    ".globl sample\n"
    "sample:\n"
    "  mov dptr, #0x7e80\n" /* what the caller expects to keep */
    "  mov r0, #2\n"
    "1: mov a, @r0\n"
    "  movx @dptr, a\n"
    "  inc dptr\n"
    "  inc r0\n"
    "  cjne r0, #__mcs51_registers_end, 1b\n"
    "  mov r0, #__mcs51_registers_end-1\n"
    "2: mov a, r0\n"
    "  xrl a, #0xa5\n"
    "  mov @r0, a\n"
    "  dec r0\n"
    "  cjne r0, #__mcs51_registers-1, 2b\n"
    "  mov r0, #7\n"
    "3: mov a, r0\n"
    "  xrl a, #0xa5\n"
    "  mov @r0, a\n"
    "  dec r0\n"
    "  cjne r0, #0, 3b\n"
    "  mov r0, #0xa5\n"
    "  mov dptr, #0x2627\n"
    "  mov 0xf0, #0x55\n"
    "  mov a, #0x45\n"
    "  mov psw, #0xe7\n"
    "  orl 0xa8, #0x81\n" /* EA, EX0 */
    "  orl 0x88, #0x03\n" /* IT0, IE0: the interrupt comes after this or the next instruction */
    "  nop\n"
    "  nop\n"
    "  anl 0xa8, #0x7e\n"
    "  push dph\n"
    "  push dpl\n"
    "  push 0xf0\n"
    "  push 0xe0\n"
    "  push psw\n"
    "  mov dptr, #0x7e05\n"
    "  mov a, r0\n"
    "  movx @dptr, a\n"
    "  mov r0, #1\n"
    "4: inc dptr\n"
    "  mov a, @r0\n"
    "  movx @dptr, a\n"
    "  inc r0\n"
    "  cjne r0, #8, 4b\n"
    "  mov r0, #__mcs51_registers\n"
    "5: inc dptr\n"
    "  mov a, @r0\n"
    "  movx @dptr, a\n"
    "  inc r0\n"
    "  cjne r0, #__mcs51_registers_end, 5b\n"
    "  mov dptr, #0x7e00\n"
    "  mov r0, #5\n"
    "6: pop 0xe0\n"
    "  movx @dptr, a\n"
    "  inc dptr\n"
    "  djnz r0, 6b\n"
    "  mov dptr, #0x7e80\n"
    "  mov r0, #2\n"
    "7: movx a, @dptr\n"
    "  mov @r0, a\n"
    "  inc dptr\n"
    "  inc r0\n"
    "  cjne r0, #__mcs51_registers_end, 7b\n"
    "  ret\n");
extern void sample(void);

static u8 DONE;

#if BODY == 0 /* one byte */
static void body(void) { DONE = 0x6a; }
#elif BODY == 1 /* nothing but an output port */
static void body(void) { *(__attribute__((address_space(7))) volatile u8 *)0x90 = 0x6a; }
#elif BODY == 2 /* words, and a call of the runtime library */
static volatile u32 a = 0x12345, b = 0x89, p;
static void body(void) {
  p = a * b;
  DONE = p == 0x9bdfedul ? 0x6a : 1;
}
#elif BODY == 3 /* a function that changes registers which its caller expects to keep */
static volatile u16 v[6];
static __attribute__((noinline)) u16 mix(u16 a, u16 b, u16 c, u16 d) {
  u16 s = 0;
  for (u8 i = 0; i != 5; ++i) {
    s += a ^ b;
    a += c;
    b -= d;
    c ^= s;
    d += i;
    v[i] = a;
  }
  return s ^ a ^ b ^ c ^ d;
}
static void body(void) {
  u16 x = mix(1, 2, 3, 4), y = mix(5, 6, 7, 8);
  DONE = mix(1, 2, 3, 4) == x && mix(5, 6, 7, 8) == y && x != y ? 0x6a : 1;
}
#elif BODY == 4 /* a call through a pointer */
static __attribute__((noinline)) void one(void) { DONE = 1; }
static __attribute__((noinline)) void two(void) { DONE = 0x6a; }
static void (*volatile f)(void) = two;
static void body(void) { f(); }
#elif BODY == 5 /* locals: a large frame */
static void body(void) {
  volatile u8 t[20];
  u8 s = 0;
  for (u8 i = 0; i != 20; ++i) t[i] = i;
  for (u8 i = 0; i != 20; ++i) s += t[i];
  DONE = s ^ 190 ^ 0x6a;
}
#elif BODY == 6 /* 32-bit shifts by a variable amount */
static volatile u32 a = 0x80000001ul;
static volatile u8 n = 7;
static void body(void) {
  u32 x = a >> n, y = a << n, z = (u32)((long)a >> n);
  DONE = x == 0x1000000ul && y == 0x80 && z == 0xff000000ul ? 0x6a : 1;
}
#elif BODY == 7 /* a byte counter in internal RAM: INC changes no register */
static volatile u8 __attribute__((address_space(1))) ticks;
static void body(void) { ++ticks; }
#elif BODY == 8 /* a constant table and a word counter */
static const u8 table[8] = {3, 1, 4, 0x6a, 5, 9, 2, 6};
static volatile u16 count = 2;
static void body(void) {
  ++count;
  DONE = table[count & 7];
}
#elif BODY == 9 /* a multiplication and a division of bytes, which use B */
static volatile u8 x = 53, y = 7;
static void body(void) { DONE = (u8)(x * y) == 0x73 && x / y == 7 && x % y == 4 ? 0x6a : 1; }
#elif BODY == 10 /* functions that come after the one that calls them */
static volatile u16 sum;
static void outer(void), inner(u16);
static void body(void) { outer(); }
static __attribute__((noinline)) void outer(void) {
  sum = 0;
  for (u8 i = 0; i != 4; ++i) inner(i * 0x101);
  DONE = sum == 0x606 ? 0x6a : 1;
}
static __attribute__((noinline)) void inner(u16 x) { sum += x; }
#elif BODY == 11 /* two functions that call each other */
static volatile u16 sum;
static void odd(u8);
static __attribute__((noinline)) void even(u8 n) {
  sum += n * 0x101;
  if (n) odd(n - 1);
}
static __attribute__((noinline)) void odd(u8 n) {
  sum ^= 0x1234;
  if (n) even(n - 1);
}
static void body(void) {
  sum = 0;
  even(6);
  DONE = sum == 0x1e30 ? 0x6a : 1;
}
#endif
__attribute__((section(".mcs51.vector.0"), used)) static void (*const vector)(void) = body;

void run_tests(void) {
#if BODY == 8
  count = 2;
#endif
#if BODY == 7
  ticks = 0x69;
#endif
  sample();
  static const u8 want[5] = {0xe7, 0x45, 0x55, 0x27, 0x26};
  u8 changed = 0;
  for (u8 i = 0; i != 13 + COUNT; ++i) {
    u8 at = i < 13 ? i - 5 : i - 13 + FIRST;
    if (SAMPLE[i] != (i < 5 ? want[i] : (u8)(at ^ 0xa5))) ++changed;
  }
  put(changed);
#if BODY == 1
  DONE = *(__attribute__((address_space(7))) volatile u8 *)0x90;
#elif BODY == 7
  DONE = ticks;
#endif
  put(DONE);
  if (changed)
    for (u8 i = 0; i != 13 + COUNT; ++i) {
      u8 at = i < 13 ? i - 5 : i - 13 + FIRST;
      if (SAMPLE[i] != (i < 5 ? want[i] : (u8)(at ^ 0xa5))) put(i < 5 ? 0xf0 + i : at);
    }
}
