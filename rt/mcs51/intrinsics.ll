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

!0 = !{i8 0, i8 2}
