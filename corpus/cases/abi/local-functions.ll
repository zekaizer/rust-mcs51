; A local function that only direct calls reach saves no register: its callers keep their values where it changes nothing.
; Each function here leaves garbage in the registers that its assembly names. Behind each call come the values that must
; survive it: in a caller, in recursions of one and of two functions, and for a function that a pointer reaches as well.
; Expected: IN[0] + 1, IN[2] + 2, IN[0] + 4, IN[0], IN[2], IN[4] and IN[5]; the sums 6 + ... + 1 and 1 + 2 - 3 + 4 - 5 + 6;
; IN[1] + 1 from a direct and from an indirect call, IN[3].
; RUN: => 80 01 83 7f ff 00 80 15 05 81 81 ff
target triple = "mcs51"

@pointer = internal global ptr addrspace(5) addrspacecast (ptr @address to ptr addrspace(5))
@next = internal addrspace(4) global i8 0

define internal void @put(i8 %v) alwaysinline nounwind {
  %i = load i8, ptr addrspace(4) @next
  %j = add i8 %i, 1
  store i8 %j, ptr addrspace(4) @next
  %w = zext i8 %i to i16
  %p = getelementptr i8, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), i16 %w
  store volatile i8 %v, ptr addrspace(4) %p
  ret void
}

define internal i8 @low(i8 %x) noinline nounwind {
  %y = add i8 %x, 1
  call void asm sideeffect "mov r2, #165\0A\09mov r3, #165\0A\09mov r4, #165\0A\09mov r5, #165\0A\09mov r6, #165\0A\09mov r7, #165", "~{r2},~{r3},~{r4},~{r5},~{r6},~{r7}"()
  ret i8 %y
}

define internal i8 @arguments(i8 %x) noinline nounwind {
  %y = add i8 %x, 2
  call void asm sideeffect "mov __mcs51_registers+0, #165\0A\09mov __mcs51_registers+1, #165\0A\09mov __mcs51_registers+2, #165\0A\09mov __mcs51_registers+3, #165\0A\09mov __mcs51_registers+4, #165\0A\09mov __mcs51_registers+5, #165\0A\09mov __mcs51_registers+6, #165\0A\09mov __mcs51_registers+7, #165", "~{im0},~{im1},~{im2},~{im3},~{im4},~{im5},~{im6},~{im7}"()
  ret i8 %y
}

define internal i8 @both(i8 %x) noinline nounwind {
  %y = add i8 %x, 3
  call void asm sideeffect "mov r2, #165\0A\09mov r3, #165\0A\09mov r4, #165\0A\09mov r5, #165\0A\09mov r6, #165\0A\09mov r7, #165", "~{r2},~{r3},~{r4},~{r5},~{r6},~{r7}"()
  call void asm sideeffect "mov __mcs51_registers+0, #165\0A\09mov __mcs51_registers+1, #165\0A\09mov __mcs51_registers+2, #165\0A\09mov __mcs51_registers+3, #165\0A\09mov __mcs51_registers+4, #165\0A\09mov __mcs51_registers+5, #165\0A\09mov __mcs51_registers+6, #165\0A\09mov __mcs51_registers+7, #165", "~{im0},~{im1},~{im2},~{im3},~{im4},~{im5},~{im6},~{im7}"()
  ret i8 %y
}

define void @caller(i8 %a, i8 %b, i16 %c) noinline nounwind {
  %x = call i8 @low(i8 %a)
  %y = call i8 @arguments(i8 %b)
  %z = call i8 @both(i8 %x)
  %l = trunc i16 %c to i8
  %s = lshr i16 %c, 8
  %h = trunc i16 %s to i8
  call void @put(i8 %x)
  call void @put(i8 %y)
  call void @put(i8 %z)
  call void @put(i8 %a)
  call void @put(i8 %b)
  call void @put(i8 %l)
  call void @put(i8 %h)
  ret void
}

define internal i8 @sum(i8 %n) noinline nounwind {
  %e = icmp eq i8 %n, 0
  br i1 %e, label %end, label %more
more:
  %m = add i8 %n, -1
  %r = call i8 @sum(i8 %m)
  %s = add i8 %r, %n
  call void asm sideeffect "mov r2, #165\0A\09mov r3, #165\0A\09mov r4, #165\0A\09mov r5, #165\0A\09mov r6, #165\0A\09mov r7, #165", "~{r2},~{r3},~{r4},~{r5},~{r6},~{r7}"()
  ret i8 %s
end:
  ret i8 0
}

define internal i8 @plus(i8 %n) noinline nounwind {
  %e = icmp eq i8 %n, 1
  br i1 %e, label %end, label %more
more:
  %m = add i8 %n, -1
  %r = call i8 @minus(i8 %m)
  %s = add i8 %r, %n
  call void asm sideeffect "mov r2, #165\0A\09mov r3, #165\0A\09mov r4, #165\0A\09mov r5, #165\0A\09mov r6, #165\0A\09mov r7, #165", "~{r2},~{r3},~{r4},~{r5},~{r6},~{r7}"()
  ret i8 %s
end:
  ret i8 1
}

define internal i8 @minus(i8 %n) noinline nounwind {
  %e = icmp eq i8 %n, 1
  br i1 %e, label %end, label %more
more:
  %m = add i8 %n, -1
  %r = call i8 @plus(i8 %m)
  %s = sub i8 %r, %n
  call void asm sideeffect "mov __mcs51_registers+0, #165\0A\09mov __mcs51_registers+1, #165\0A\09mov __mcs51_registers+2, #165\0A\09mov __mcs51_registers+3, #165\0A\09mov __mcs51_registers+4, #165\0A\09mov __mcs51_registers+5, #165\0A\09mov __mcs51_registers+6, #165\0A\09mov __mcs51_registers+7, #165", "~{im0},~{im1},~{im2},~{im3},~{im4},~{im5},~{im6},~{im7}"()
  ret i8 %s
end:
  ret i8 1
}

define internal i8 @address(i8 %x) noinline nounwind {
  %y = add i8 %x, 1
  call void asm sideeffect "mov r2, #165\0A\09mov r3, #165\0A\09mov r4, #165\0A\09mov r5, #165\0A\09mov r6, #165\0A\09mov r7, #165", "~{r2},~{r3},~{r4},~{r5},~{r6},~{r7}"()
  call void asm sideeffect "mov __mcs51_registers+0, #165\0A\09mov __mcs51_registers+1, #165\0A\09mov __mcs51_registers+2, #165\0A\09mov __mcs51_registers+3, #165\0A\09mov __mcs51_registers+4, #165\0A\09mov __mcs51_registers+5, #165\0A\09mov __mcs51_registers+6, #165\0A\09mov __mcs51_registers+7, #165", "~{im0},~{im1},~{im2},~{im3},~{im4},~{im5},~{im6},~{im7}"()
  ret i8 %y
}

define void @run_tests() nounwind {
  store i8 0, ptr addrspace(4) @next
  %a = load volatile i8, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  %b = load volatile i8, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %c = load volatile i16, ptr addrspace(4) inttoptr (i16 32004 to ptr addrspace(4))
  call void @caller(i8 %a, i8 %b, i16 %c)
  %s = call i8 @sum(i8 6)
  call void @put(i8 %s)
  %p = call i8 @plus(i8 6)
  call void @put(i8 %p)
  %d = load volatile i8, ptr addrspace(4) inttoptr (i16 32001 to ptr addrspace(4))
  %e = load volatile i8, ptr addrspace(4) inttoptr (i16 32003 to ptr addrspace(4))
  %f = call i8 @address(i8 %d)
  %q = load volatile ptr addrspace(5), ptr @pointer
  %r = addrspacecast ptr addrspace(5) %q to ptr
  %g = call i8 %r(i8 %d)
  call void @put(i8 %f)
  call void @put(i8 %g)
  call void @put(i8 %e)
  ret void
}
