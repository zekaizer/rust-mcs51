// Main and a task take turns through a function in assembly, of which the compiler knows nothing but the name. They wait
// in the same function, two calls deep, and main also in one of its own while the task calls one that does not wait. No
// local may change meanwhile (R4).
// Expected: for main and the task the sums of deep(seed), 5 * seed + 10, and brief(seed), 8 * seed + 28, for two seeds,
// then alone(16), 12 * 16 + 66 modulo 256.
// RUN: => 33 5a 40 67 02
#include "io.h"
typedef unsigned char u8;

asm(".section .mcs51.data1.bss,\"aw\",@nobits\n"
    "waiting: .space 1\n"                       // the stack pointer of the one that waits
    ".section .mcs51.data2.bss,\"aw\",@nobits\n"
    "stack: .space 88\n"
    ".section .text.yield,\"ax\"\n"
    "yield:\n"                                  // keeps what a function has to keep
    "  push 2\n  push 3\n  push 4\n  push 5\n  push 6\n  push 7\n"
    "  mov r0, #__mcs51_registers+8\n"
    "1: mov a, @r0\n"
    "  push 0xe0\n"
    "  inc r0\n"
    "  cjne r0, #__mcs51_registers_end, 1b\n"
    "  mov a, waiting\n"
    "  mov waiting, 0x81\n"
    "  mov 0x81, a\n"
    "  mov r0, #__mcs51_registers_end\n"
    "2: dec r0\n"
    "  pop 0xe0\n"
    "  mov @r0, a\n"
    "  cjne r0, #__mcs51_registers+8, 2b\n"
    "  pop 7\n  pop 6\n  pop 5\n  pop 4\n  pop 3\n  pop 2\n"
    "  ret\n"
    ".section .mcs51.calls,\"o\",@progbits,.text.yield\n"
    "  .short yield\n"
    "  .asciz \"switch 24\"\n"
    ".section .text.begin,\"ax\"\n"
    "begin:\n"                                  // the first address of the task, below what yield takes from the stack
    "  mov r0, #stack\n"
    "  mov @r0, #lo8(first)\n"
    "  inc r0\n"
    "  mov @r0, #hi8(first)\n"
    "  mov waiting, #stack+23\n"
    "  ret\n");
extern void yield(void), begin(void);

static volatile u8 results[2];

static __attribute__((noinline)) void pause(u8 n) {
  volatile u8 k[2] = {n, n};
  yield();
  if (k[0] != n || k[1] != n) put(0xee);
}

static __attribute__((noinline)) u8 deep(u8 seed) {
  volatile u8 t[5];
  for (u8 i = 0; i != 5; ++i) t[i] = seed + i;
  pause(seed);
  u8 sum = 0;
  for (u8 i = 0; i != 5; ++i) sum += t[i];
  return sum;
}

static __attribute__((noinline)) u8 brief(u8 seed) {
  volatile u8 t[8];
  for (u8 i = 0; i != 8; ++i) t[i] = seed + i;
  u8 sum = 0;
  for (u8 i = 0; i != 8; ++i) sum += t[i];
  return sum;
}

static __attribute__((noinline)) u8 alone(u8 seed) {
  volatile u8 t[12];
  for (u8 i = 0; i != 12; ++i) t[i] = seed + i;
  yield();
  yield();
  u8 sum = 0;
  for (u8 i = 0; i != 12; ++i) sum += t[i];
  return sum;
}

void first(void) {
  results[0] = deep(2) + brief(2);
  results[1] = deep(5) + brief(5);
  for (;;) yield();
}

__attribute__((used, section(".mcs51.task.first"))) static void (*const task)(void) = first;

void run_tests(void) {
  begin();
  u8 a = deep(1), b = alone(16), c = deep(4);
  put(a + brief(1));
  yield();
  yield();
  put(c + brief(4));
  put(results[0]);
  put(results[1]);
  put(b);
}
