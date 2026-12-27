; Access to the memories of the 8051 for the crate `mcs51`, whose compiler knows neither their address spaces nor asm!.
; Every image gets this module as bitcode from the runtime library. Everything here is inlined at link time, so a call
; with constant arguments is one instruction. Arguments marked "constant" are part of an instruction: any other value
; stops the link.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"

declare i1 @llvm.is.constant.i8(i8)

; Special function registers. The address is constant.

define i8 @__mcs51_sfr_read(i8 %a) alwaysinline nounwind {
  %p = inttoptr i8 %a to ptr addrspace(7)
  %v = load volatile i8, ptr addrspace(7) %p
  ret i8 %v
}

define void @__mcs51_sfr_write(i8 %a, i8 %v) alwaysinline nounwind {
  %p = inttoptr i8 %a to ptr addrspace(7)
  store volatile i8 %v, ptr addrspace(7) %p
  ret void
}

; The three below must stay one instruction, because no interrupt can come in between, and because on a port they read
; the latch and not the pins. A load, an operation and a store in IR promise neither.

define void @__mcs51_sfr_or(i8 %a, i8 %v) alwaysinline nounwind {
  %c = call i1 @llvm.is.constant.i8(i8 %v)
  br i1 %c, label %imm, label %acc
imm:
  call void asm sideeffect "orl $0, #$1", "i,i"(i8 %a, i8 %v)
  ret void
acc:
  call void asm sideeffect "orl $0, a", "i,a"(i8 %a, i8 %v)
  ret void
}

define void @__mcs51_sfr_and(i8 %a, i8 %v) alwaysinline nounwind {
  %c = call i1 @llvm.is.constant.i8(i8 %v)
  br i1 %c, label %imm, label %acc
imm:
  call void asm sideeffect "anl $0, #$1", "i,i"(i8 %a, i8 %v)
  ret void
acc:
  call void asm sideeffect "anl $0, a", "i,a"(i8 %a, i8 %v)
  ret void
}

define void @__mcs51_sfr_xor(i8 %a, i8 %v) alwaysinline nounwind {
  %c = call i1 @llvm.is.constant.i8(i8 %v)
  br i1 %c, label %imm, label %acc
imm:
  call void asm sideeffect "xrl $0, #$1", "i,i"(i8 %a, i8 %v)
  ret void
acc:
  call void asm sideeffect "xrl $0, a", "i,a"(i8 %a, i8 %v)
  ret void
}

; Bits, by bit address. The address is constant.

define zeroext i1 @__mcs51_bit_read(i8 %a) alwaysinline nounwind {
  %p = inttoptr i8 %a to ptr addrspace(6)
  %v = load volatile i8, ptr addrspace(6) %p, !range !0
  %r = icmp ne i8 %v, 0
  ret i1 %r
}

define void @__mcs51_bit_write(i8 %a, i1 zeroext %v) alwaysinline nounwind {
  %p = inttoptr i8 %a to ptr addrspace(6)
  %z = zext i1 %v to i8
  store volatile i8 %z, ptr addrspace(6) %p
  ret void
}

define void @__mcs51_bit_cpl(i8 %a) alwaysinline nounwind {
  call void asm sideeffect "cpl $0", "i"(i8 %a)
  ret void
}

; Clears a bit and tells whether it was set, in one instruction.
define zeroext i1 @__mcs51_bit_take(i8 %a) alwaysinline nounwind {
  %v = call range(i8 0, 2) i8 asm sideeffect "mov a, #1\0Ajbc $1, .Ltake${:uid}\0Aclr a\0A.Ltake${:uid}:", "={a},i"(i8 %a)
  %r = icmp ne i8 %v, 0
  ret i1 %r
}

; Interrupts. No access to memory moves across these.

define void @__mcs51_irq_disable() alwaysinline nounwind {
  call void asm sideeffect "clr 0xaf", "~{memory}"()
  ret void
}

define void @__mcs51_irq_enable() alwaysinline nounwind {
  call void asm sideeffect "setb 0xaf", "~{memory}"()
  ret void
}

; Disables the interrupts and tells whether they were enabled.
define zeroext i1 @__mcs51_irq_save() alwaysinline nounwind {
  %v = call range(i8 0, 2) i8 asm sideeffect "mov a, #1\0Ajbc 0xaf, .Lsave${:uid}\0Aclr a\0A.Lsave${:uid}:", "={a},~{memory}"()
  %r = icmp ne i8 %v, 0
  ret i1 %r
}

define void @__mcs51_irq_restore(i1 zeroext %on) alwaysinline nounwind {
  br i1 %on, label %enable, label %keep
enable:
  call void asm sideeffect "setb 0xaf", "~{memory}"()
  ret void
keep:
  call void asm sideeffect "", "~{memory}"()
  ret void
}

; Enables the interrupts and enters idle mode, without a gap: after a write to IE the processor does one more instruction
; before any interrupt. So one that was pending comes when the processor sleeps already, and wakes it.
define void @__mcs51_irq_enable_idle() alwaysinline nounwind {
  call void asm sideeffect "setb 0xaf\0Aorl 0x87, #1", "~{memory}"()
  ret void
}

; Tasks, see docs/contexts.md.

; Puts A into SP and returns on that stack, with the old SP in A for a call to __mcs51_task_switch and in R7, where a
; function has its first argument, for the beginning of a task.
module asm ".section .text.__mcs51_task_swap,\22ax\22,@progbits"
module asm "__mcs51_task_swap:"
module asm "  xch a, 0x81"
module asm "  mov r7, a"
module asm "  ret"
module asm ".section .mcs51.calls,\22o\22,@progbits,.text.__mcs51_task_swap"
module asm "  .short __mcs51_task_swap"
module asm "  .asciz \22switch 2\22"

; Prepares the stack that starts at %stack for a task that begins with %first, and puts its SP into %slot. All three are
; constant. The stack is a function here: the compiler takes the address of any other symbol for one in the RAM of the
; profile.
define void @__mcs51_task_start(ptr %slot, ptr %stack, ptr %first) alwaysinline nounwind {
  %a = addrspacecast ptr %slot to ptr addrspace(2)
  call void asm sideeffect "mov r0, #lo8($1)\0Amov @r0, #lo8($2)\0Ainc r0\0Amov @r0, #hi8($2)\0Amov $0, r0", "i,i,i,~{r0},~{memory}"(ptr addrspace(2) %a, ptr %stack, ptr %first)
  ret void
}

; Goes on with the task that waits on the stack at %sp. Returns when another one goes on with this one, with the SP of
; that. The compiler knows the call as a point where other tasks run by its attribute, which inlining keeps. The list has
; every register that a program can have; those above the number in the profile do not count.
define i8 @__mcs51_task_switch(i8 %sp) alwaysinline nounwind {
  %old = call i8 asm sideeffect "lcall __mcs51_task_swap", "={a},{a},~{b},~{psw},~{dptr},~{r0},~{r1},~{r2},~{r3},~{r4},~{r5},~{r6},~{r7},~{im0},~{im1},~{im2},~{im3},~{im4},~{im5},~{im6},~{im7},~{im8},~{im9},~{im10},~{im11},~{im12},~{im13},~{im14},~{im15},~{im16},~{im17},~{im18},~{im19},~{im20},~{im21},~{im22},~{im23},~{memory}"(i8 %sp) "mcs51-task-switch"
  ret i8 %old
}

; A byte of internal RAM by direct address. %p is a constant, a variable in .mcs51.data1.

define i8 @__mcs51_direct_read(ptr %p) alwaysinline nounwind {
  %a = addrspacecast ptr %p to ptr addrspace(2)
  %v = call i8 asm sideeffect "mov a, $1", "={a},i"(ptr addrspace(2) %a)
  ret i8 %v
}

define void @__mcs51_direct_write(ptr %p, i8 %v) alwaysinline nounwind {
  %a = addrspacecast ptr %p to ptr addrspace(2)
  call void asm sideeffect "mov $0, a", "i,{a}"(ptr addrspace(2) %a, i8 %v)
  ret void
}

; Internal RAM, by address.

define i8 @__mcs51_idata_read(i8 %a) alwaysinline nounwind {
  %p = inttoptr i8 %a to ptr addrspace(2)
  %v = load volatile i8, ptr addrspace(2) %p
  ret i8 %v
}

define void @__mcs51_idata_write(i8 %a, i8 %v) alwaysinline nounwind {
  %p = inttoptr i8 %a to ptr addrspace(2)
  store volatile i8 %v, ptr addrspace(2) %p
  ret void
}

; External RAM. The functions for 16 bits access the lower address first, each byte once.

define i8 @__mcs51_xdata_read(i16 %a) alwaysinline nounwind {
  %p = inttoptr i16 %a to ptr addrspace(4)
  %v = load volatile i8, ptr addrspace(4) %p
  ret i8 %v
}

define void @__mcs51_xdata_write(i16 %a, i8 %v) alwaysinline nounwind {
  %p = inttoptr i16 %a to ptr addrspace(4)
  store volatile i8 %v, ptr addrspace(4) %p
  ret void
}

define i16 @__mcs51_xdata_read16(i16 %a) alwaysinline nounwind {
  %p = inttoptr i16 %a to ptr addrspace(4)
  %v = load volatile i16, ptr addrspace(4) %p
  ret i16 %v
}

define void @__mcs51_xdata_write16(i16 %a, i16 %v) alwaysinline nounwind {
  %p = inttoptr i16 %a to ptr addrspace(4)
  store volatile i16 %v, ptr addrspace(4) %p
  ret void
}

; Program memory. Not volatile: it never changes, so reads may be merged or evaluated when compiling.

define i8 @__mcs51_code_read(ptr %a) alwaysinline nounwind {
  %p = addrspacecast ptr %a to ptr addrspace(5)
  %v = load i8, ptr addrspace(5) %p
  ret i8 %v
}

; Instructions with a time of their own.

define void @__mcs51_nop() alwaysinline nounwind {
  call void asm sideeffect "nop", ""()
  ret void
}

; 1 + 2n machine cycles. n is constant, 0 stands for 256.
define void @__mcs51_delay8(i8 %n) alwaysinline nounwind {
  call void asm sideeffect "mov r0, #$0\0Adjnz r0, .", "i,~{r0}"(i8 %n)
  ret void
}

; 2 + 2m + 2hi machine cycles for m = lo + 256(hi - 1). Both are constant, 0 stands for 256.
define void @__mcs51_delay16(i8 %lo, i8 %hi) alwaysinline nounwind {
  call void asm sideeffect "mov r0, #$0\0Amov r1, #$1\0A.Ldelay${:uid}:\0Adjnz r0, .Ldelay${:uid}\0Adjnz r1, .Ldelay${:uid}", "i,i,~{r0},~{r1}"(i8 %lo, i8 %hi)
  ret void
}

; 3 + 2m + 2 ceil(m / 256) + 3 ceil(m / 65536) machine cycles for m = lo + 256(mid - 1) + 65536(hi - 1). All are
; constant, 0 stands for 256.
define void @__mcs51_delay24(i8 %lo, i8 %mid, i8 %hi) alwaysinline nounwind {
  call void asm sideeffect "mov r0, #$0\0Amov r1, #$1\0Amov a, #$2\0A.Ldelay${:uid}:\0Adjnz r0, .Ldelay${:uid}\0Adjnz r1, .Ldelay${:uid}\0Adec a\0Ajnz .Ldelay${:uid}", "i,i,i,~{r0},~{r1},~{a}"(i8 %lo, i8 %mid, i8 %hi)
  ret void
}

; Calls of functions that take their arguments in registers of their own choice.

; DPTR, A, B, R0 and R2 to R7.
%registers = type { i16, i8, i8, i8, i8, i8, i8, i8, i8, i8 }

; Calls the function at %at, which is constant, with %values in the registers, and stores in %returned what it leaves
; there. A value that is not set takes no instruction, nor does one that nobody reads afterwards. The function keeps the
; virtual registers, the bank and the stack pointer.
; R1 gets %r1 if %has_r1. The instructions that reach the stack use R1, and one of them can come before the call. So the
; value waits in another register, and what the function leaves in R1 is lost.
define void @__mcs51_call(ptr %returned, i16 %at, ptr %values, i1 zeroext %has_r1, i8 %r1) alwaysinline nounwind {
  %in = load %registers, ptr %values
  %dptr = extractvalue %registers %in, 0
  %a = extractvalue %registers %in, 1
  %b = extractvalue %registers %in, 2
  %r0 = extractvalue %registers %in, 3
  %r2 = extractvalue %registers %in, 4
  %r3 = extractvalue %registers %in, 5
  %r4 = extractvalue %registers %in, 6
  %r5 = extractvalue %registers %in, 7
  %r6 = extractvalue %registers %in, 8
  %r7 = extractvalue %registers %in, 9
  br i1 %has_r1, label %with, label %without
with:
  %constant = call i1 @llvm.is.constant.i8(i8 %r1)
  br i1 %constant, label %imm, label %reg
without:
  %x = call %registers asm sideeffect "lcall $10", "={dptr},={a},={b},={r0},={r2},={r3},={r4},={r5},={r6},={r7},i,{dptr},{a},{b},{r0},{r2},{r3},{r4},{r5},{r6},{r7},~{r1},~{psw},~{c},~{memory}"(i16 %at, i16 %dptr, i8 %a, i8 %b, i8 %r0, i8 %r2, i8 %r3, i8 %r4, i8 %r5, i8 %r6, i8 %r7)
  store %registers %x, ptr %returned
  ret void
imm:
  %y = call %registers asm sideeffect "mov r1, #$21\0Alcall $10", "={dptr},={a},={b},={r0},={r2},={r3},={r4},={r5},={r6},={r7},i,{dptr},{a},{b},{r0},{r2},{r3},{r4},{r5},{r6},{r7},i,~{r1},~{psw},~{c},~{memory}"(i16 %at, i16 %dptr, i8 %a, i8 %b, i8 %r0, i8 %r2, i8 %r3, i8 %r4, i8 %r5, i8 %r6, i8 %r7, i8 %r1)
  store %registers %y, ptr %returned
  ret void
reg:
  %z = call %registers asm sideeffect "mov r1, $21\0Alcall $10", "={dptr},={a},={b},={r0},={r2},={r3},={r4},={r5},={r6},={r7},i,{dptr},{a},{b},{r0},{r2},{r3},{r4},{r5},{r6},{r7},{im0},~{r1},~{psw},~{c},~{memory}"(i16 %at, i16 %dptr, i8 %a, i8 %b, i8 %r0, i8 %r2, i8 %r3, i8 %r4, i8 %r5, i8 %r6, i8 %r7, i8 %r1)
  store %registers %z, ptr %returned
  ret void
}

!0 = !{i8 0, i8 2}
