// An interrupt whose entry and exit are assembly, which calls a function of the program. The locals of what it reaches
// must not share a place with those of the code it interrupts (R4). Only the name in .mcs51.interrupt.tick tells the
// compiler that an interrupt calls the function, and keeps it in the image.
// Expected: 01 when the program got what it gets without interrupts, 01 when the interrupt came at least 255 times.
// RUN: => 01 01
#include "io.h"
typedef unsigned char u8;

asm(".section .mcs51.vector.1,\"ax\"\n"
    "  ljmp enter\n"
    ".section .text.enter,\"ax\"\n"
    "enter:\n"
    "  push psw\n"
    "  push 0xe0\n"
    "  push 0xf0\n"
    "  push dpl\n"
    "  push dph\n"
    "  push 0\n"
    "  push 1\n"
    "  mov r0, #__mcs51_registers\n"
    "1: mov a, @r0\n"
    "  push 0xe0\n"
    "  inc r0\n"
    "  cjne r0, #__mcs51_registers+8, 1b\n"
    "  lcall on_tick\n"
    "  mov r0, #__mcs51_registers+8\n"
    "2: dec r0\n"
    "  pop 0xe0\n"
    "  mov @r0, a\n"
    "  cjne r0, #__mcs51_registers, 2b\n"
    "  pop 1\n"
    "  pop 0\n"
    "  pop dph\n"
    "  pop dpl\n"
    "  pop 0xf0\n"
    "  pop 0xe0\n"
    "  pop psw\n"
    "  reti\n");
extern void start_timer(u8 reload), stop_timer(void);

static volatile u8 ticks;

static __attribute__((noinline)) u8 sum(u8 seed) {
  volatile u8 t[6];
  for (u8 i = 0; i != 6; ++i) t[i] = seed + i;
  u8 s = 0;
  for (u8 i = 0; i != 6; ++i) s = (s << 1 | s >> 7) ^ t[i];
  return s;
}

void on_tick(void) {
  if (sum(0x5c) && ticks != 255) ++ticks;
}

__attribute__((used, section(".mcs51.interrupt.tick"))) static void (*const tick)(void) = on_tick;

void run_tests(void) {
  u8 want = sum(IN[0]), same = 1;
  ticks = 0;
  start_timer(0x20);
  do same &= sum(IN[0]) == want;
  while (ticks != 255);
  stop_timer();
  put(same);
  put(ticks == 255);
}
