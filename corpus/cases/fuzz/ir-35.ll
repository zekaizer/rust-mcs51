; RUN: => 00
; Failed because the combine to SHL8 kept an amount of i8 where the node takes i16; it came from a funnel shift of fewer than 8 bits.
target triple = "mcs51"

define void @put(i8 %v) {
  store i8 0, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), align 1
  ret void
}

declare i4 @llvm.fshl.i4(i4, i4, i4) #0

define void @run_tests() {
entry:
  %v15 = load i8, ptr addrspace(4) inttoptr (i16 32003 to ptr addrspace(4)), align 1
  %v16 = trunc i8 %v15 to i4
  %v4 = load i16, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4)), align 1
  %v17 = trunc i16 %v4 to i4
  %v18 = call i4 @llvm.fshl.i4(i4 0, i4 %v16, i4 %v17)
  %v41 = sext i4 %v18 to i8
  call void @put(i8 %v41)
  ret void
}

attributes #0 = { nocallback nocreateundeforpoison nofree nosync nounwind speculatable willreturn memory(none) }
