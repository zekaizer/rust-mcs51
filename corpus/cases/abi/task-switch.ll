; RUN: => fe 82 03 06
; Two tasks, each with its own stack in IDATA. Switching needs no calling convention of its own: the inline assembly
; around the call says that it destroys every register, so a task keeps on its stack only what it still needs. A task
; that never returns saves nothing for a caller. __switch really destroys them all, to show that nobody relies on one.
target triple = "mcs51"

module asm ".section .text.__switch,\22ax\22"
module asm "__switch:"
module asm "  mov r0, #__mcs51_registers_end-1"
module asm ".Lfill:"
module asm "  mov @r0, #0xee"
module asm "  dec r0"
module asm "  cjne r0, #__mcs51_registers-1, .Lfill"
module asm "  mov r0, #0xee"
module asm "  mov r1, #0xee"
module asm "  mov r2, #0xee"
module asm "  mov r3, #0xee"
module asm "  mov r4, #0xee"
module asm "  mov r5, #0xee"
module asm "  mov r6, #0xee"
module asm "  mov r7, #0xee"
module asm "  mov dptr, #0xeeee"
module asm "  mov 0xf0, #0xee"
module asm "  mov a, other"
module asm "  mov other, 0x81"
module asm "  mov 0x81, a"
module asm "  mov a, #0xee"
module asm "  setb c"
module asm "  ret"

@other = addrspace(1) global i8 0                 ; stack pointer of the task that waits
@stack = internal addrspace(2) global [64 x i8] zeroinitializer
@mail = internal global i8 0

define internal void @switch() alwaysinline nounwind {
  call void asm sideeffect "lcall __switch", "~{a},~{b},~{psw},~{dptr},~{r0},~{r1},~{r2},~{r3},~{r4},~{r5},~{r6},~{r7},~{im0},~{im1},~{im2},~{im3},~{im4},~{im5},~{im6},~{im7},~{im8},~{im9},~{im10},~{im11},~{im12},~{im13},~{im14},~{im15},~{im16},~{im17},~{im18},~{im19},~{im20},~{im21},~{im22},~{im23},~{memory}"()
  ret void
}

; Adds up what it gets and answers with the sum of the two bytes of the total.
define internal void @adder() noinline noreturn nounwind {
  br label %loop
loop:
  %total = phi i16 [ 0, %0 ], [ %next, %loop ]
  %got = load volatile i8, ptr @mail
  %wide = zext i8 %got to i16
  %next = add i16 %total, %wide
  %low = trunc i16 %next to i8
  %shifted = lshr i16 %next, 8
  %high = trunc i16 %shifted to i8
  %answer = add i8 %low, %high
  store volatile i8 %answer, ptr @mail
  call void @switch()
  br label %loop
}

; Sends IN[i] + i, writes the answer plus the same value, which it keeps over the switch.
define void @run_tests() nounwind {
  store volatile i16 ptrtoint (ptr @adder to i16), ptr addrspace(2) @stack
  %sp = ptrtoint ptr addrspace(2) @stack to i8
  %top = add i8 %sp, 1
  store volatile i8 %top, ptr addrspace(1) @other
  br label %loop
loop:
  %i = phi i16 [ 0, %0 ], [ %j, %loop ]
  %from = getelementptr i8, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4)), i16 %i
  %in = load volatile i8, ptr addrspace(4) %from
  %n = trunc i16 %i to i8
  %sent = add i8 %in, %n
  store volatile i8 %sent, ptr @mail
  call void @switch()
  %answer = load volatile i8, ptr @mail
  %sum = add i8 %answer, %sent
  %to = getelementptr i8, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), i16 %i
  store volatile i8 %sum, ptr addrspace(4) %to
  %j = add i16 %i, 1
  %end = icmp eq i16 %j, 4
  br i1 %end, label %exit, label %loop
exit:
  ret void
}
